//! Construct a separate, in-memory map. Keep the mission table's original
//! resource keys and alias the public scene/start names for the map reader.
use super::MercNetMap;
use mercs_formats::{bwd, mwm::MwmMember};

impl MercNetMap {
    /// Check the closure after supplying all the star files that will be
    /// written at seating. The archive wins over derived resources, so a
    /// collision in a generated name is also a hard failure.
    pub fn check_arena_resources(&self, archive: &[u8]) -> Result<(), String> {
        let mut resources = crate::mission_runtime::bwd_resources(archive);
        let template = if self.free_for_all() { "fre2" } else { "bas1" };
        for name in self.layer_under(&mut resources).shadowed {
            if name.starts_with(template) || name == self.scene() {
                return Err(format!("{}: archive shadows {name}", self.id));
            }
        }
        for group in 0..super::STAR_FILES {
            resources.insert(super::star_name(group), super::star_file(&[]));
        }
        let graph =
            mercs_formats::bwd_graph::build(&self.scene(), |key| resources.get(key).cloned());
        if let Some(missing) = graph.unresolved.first() {
            return Err(format!(
                "{}: unresolved resource {} ({:?})",
                self.id, missing.authored_name, missing.reason
            ));
        }
        if !graph.cycles.is_empty() || graph.limit_reached {
            return Err(format!("{}: cycle or incomplete resource walk", self.id));
        }
        Ok(())
    }

    pub fn arena(
        mut self,
        id: &str,
        title: &str,
        world: Vec<u8>,
        starts: &[[i32; 3]],
        objectives: &[[i32; 2]],
    ) -> Result<Self, String> {
        let base = self.id.to_ascii_lowercase();
        let prefix = id.to_ascii_lowercase();
        let free = self.free_for_all();
        if !matches!(
            (base.as_str(), free, starts.len(), objectives.len()),
            ("fre2", true, 8, 1) | ("bas1", false, 2, 2)
        ) || self.starts().len() != starts.len()
        {
            return Err(format!("invalid arena template {base}"));
        }
        let members = &mut self.archive.members;
        let member = |suffix: &str| {
            let name = format!("{base}{suffix}");
            let mut indices = members
                .iter()
                .enumerate()
                .filter(|(_, m)| m.name.eq_ignore_ascii_case(&name));
            let (index, _) = indices.next().ok_or_else(|| format!("missing {name}"))?;
            if indices.next().is_some() {
                return Err(format!("duplicate {name}"));
            }
            Ok(index)
        };
        let world_at = member("wld1.bwd")?;
        let scene_at = member("scn1.bwd")?;
        if !free {
            member("are2.bwd")?;
            member("are3.bwd")?;
        }
        let mut points = Vec::new();
        for (group, &[x, z, h]) in starts.iter().enumerate() {
            let suffix = format!("st{group}1.bwd");
            let start = member(&suffix)?;
            let nav = member(&format!("nav{}.bwd", group + usize::from(!free)))?;
            points.push((start, nav, suffix, x, z, h));
        }
        members[world_at].bytes = world;
        members[scene_at].name = format!("{prefix}scn1.bwd");
        // A new scene has no fixed floor row. Bind the archive planet
        // with the same floor texture so generated-world relief resolves.
        let scene = &mut members[scene_at].bytes;
        let references = bwd::parse(scene)
            .and_then(|file| bwd::resource_references(scene, &file))
            .map_err(|e| e.to_string())?;
        let planet = references
            .iter()
            .find(|r| {
                r.kind == bwd::ReferenceKind::Include
                    && r.name.eq_ignore_ascii_case(&format!("{base}plt1"))
            })
            .ok_or("missing template planet")?;
        let at = planet.chunk_offset as usize + 8;
        scene[at..at + 2].copy_from_slice(&(-1i16).to_le_bytes());
        scene[at + 2..at + 10].copy_from_slice(if free { b"mcc1plt1" } else { b"sig1plt1" });
        for (group, (start, nav, suffix, x, z, h)) in points.into_iter().enumerate() {
            place(&mut members[start], x, z, h, Some(group))?;
            let [nx, nz] = objectives[if free { 0 } else { group }];
            place(&mut members[nav], nx, nz, 0, None)?;
            members.push(MwmMember {
                name: format!("{prefix}{suffix}"),
                bytes: members[start].bytes.clone(),
            });
        }
        for (suffix, value) in [
            ("name", title),
            ("lim0", if free { "FREE" } else { "TEAM" }),
        ] {
            members.push(MwmMember {
                name: format!("{prefix}{suffix}.txt"),
                bytes: value.as_bytes().to_vec(),
            });
        }
        self.id = id.to_ascii_uppercase();
        Ok(self)
    }
}

fn place(
    member: &mut MwmMember,
    x: i32,
    z: i32,
    heading: i32,
    group: Option<usize>,
) -> Result<(), String> {
    let bytes = &mut member.bytes;
    let markers = bwd::parse(bytes)
        .and_then(|file| bwd::navigation_markers(bytes, &file))
        .map_err(|e| e.to_string())?;
    let [point] = markers.as_slice() else {
        return Err(format!("expected one point in {}", member.name));
    };
    // BAS1 stores the squad in the owner field. The mission table names
    // each start by file. Also set the group for consumers of the marker.
    if let Some(group) = group {
        let at = point.chunk_offset as usize + 0x1e;
        bytes[at..at + 2].copy_from_slice(&(group as i16).to_le_bytes());
    }
    let at = point.chunk_offset as usize + 8;
    for (out, (value, scale)) in
        bytes[at..at + 16]
            .chunks_exact_mut(4)
            .zip([(x, 100), (0, 1), (z, 100), (heading, 65536)])
    {
        out.copy_from_slice(
            &value
                .checked_mul(scale)
                .ok_or("point outside map range")?
                .to_le_bytes(),
        );
    }
    Ok(())
}
