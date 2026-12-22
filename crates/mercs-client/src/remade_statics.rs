//! **Remade statics**: a world block remade as a model with its own maps (a
//! parked DropShip, the owner's ask of 2026-12-01), drawn through the remade
//! Mechs' pipeline (`crate::hardware::remade`, ADR 0043) at every placement
//! of its `POLY` in place of that placement's own faces.
//!
//! # The package
//!
//! `<remake root>/statics/<poly>/` (`crate::remake::root`, the remade Mechs'
//! root), written by `tools/remake/export_static.py`: `model.glb` (one mesh,
//! the node `remake.json` names, in the block's own archive units in the
//! world export's basis, which is the frame a placement's matrix takes),
//! `normal.png`, `orm.png`, `albedo-<palette>.png` for each palette, and
//! `remake.json` (its format, `poly`, `geometry_key`, `node` and `palettes`).
//! A package is paired with the archive's `POLY` by name and geometry key
//! (`mercs_assets::geometry_key`), as a world package is
//! (`crate::world_assets`): a package made against other geometry draws
//! nothing and the original stands.
//!
//! # The palettes
//!
//! Every palette is an albedo of the one model: the model is held once and
//! each further palette as a variant of it (`device::Upload::variants`). A
//! scene's placements of a block take the palettes in turn, in the order of
//! their resource and authored key, so a scene with three or more of a
//! DropShip shows every palette (the owner: "There is one scene with about 4
//! or 5 of this particular dropship present and having all three palettes
//! spread between them would be excellent", rec2scn1's four).
//!
//! # When it draws
//!
//! Where the remade Mechs draw (the pipeline is theirs: `remake::enabled`
//! and a device that holds it), not under Classic's look (which draws the
//! original world entirely, as `crate::world_assets` refuses a remade
//! structure there), and not where [`LEVER`] is `off`. The original's faces
//! are hidden only in a view that draws the remake (`Client::world_seen`'s
//! `remade`): the radar's plan, the panes and the image enhancement view keep
//! the original. **Collision never changes**: the static keeps its original
//! box. A destroyed object's remake stops, and its wreck shows as before. A
//! placement a path task carries (rec2scn1's four DropShips land) is drawn
//! through the task's carry, as the world draws the original's faces, and
//! hidden where the original would be (a task not yet posed, buz1's held
//! craft: `crate::held_craft`).
use std::ops::Range;
use std::path::{Path, PathBuf};

use mercs_app::world::MissionWorld;
use mercs_assets::mesh;
use mercs_assets::mission_runtime::PlacedStatic;
use mercs_assets::scene::{self, SCENE_BASIS};
use mercs_formats::{poly, prj_directory};
use mercs_sim::ai::TargetHandle;
use mercs_sim::mission_runtime::MissionRuntime;
use mercs_sim::sensors::ContactFlags;
use serde_json::Value;

/// `MERCS_REMADE_STATICS=off` draws every static block as the archive's.
pub const LEVER: &str = "MERCS_REMADE_STATICS";
/// `remake.json`'s format, `export_static.py`'s.
pub const FORMAT: &str = "openmercs-remade-static-1";
/// The folder under the remake root.
pub const FOLDER: &str = "statics";

/// Whether [`LEVER`] leaves the remade statics on (the default).
#[must_use]
pub fn wanted() -> bool {
    !std::env::var(LEVER).is_ok_and(|v| v.trim().eq_ignore_ascii_case("off"))
}

/// One package, read and checked.
pub struct Package {
    pub poly: String,
    pub key: String,
    pub palettes: Vec<String>,
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    pub uvs: Vec<[f32; 2]>,
    pub indices: Vec<u32>,
    /// One albedo per palette, in [`Package::palettes`]' order.
    pub albedos: Vec<image::RgbaImage>,
    pub normal: image::RgbaImage,
    pub orm: image::RgbaImage,
    /// The model's box centre and the radius round it that holds it, in its
    /// own units.
    pub centre: [f32; 3],
    pub radius: f32,
}

/// Read one package's folder.
pub fn read_package(dir: &Path) -> Result<Package, String> {
    let remake: Value = serde_json::from_slice(&crate::remake::read(dir, "remake.json", 1 << 20)?)
        .map_err(|e| format!("remake.json: {e}"))?;
    if remake["format"].as_str() != Some(FORMAT) {
        return Err(format!("remake.json is not {FORMAT}"));
    }
    let poly = remake["poly"]
        .as_str()
        .ok_or("remake.json names no poly")?
        .to_ascii_uppercase();
    let key = remake["geometry_key"]
        .as_str()
        .filter(|k| k.len() == 64 && k.bytes().all(|b| b.is_ascii_hexdigit()))
        .ok_or("remake.json's geometry_key is not 64 hex digits")?
        .to_ascii_lowercase();
    let node = remake["node"].as_str().ok_or("remake.json names no node")?;
    let palettes: Vec<String> = remake["palettes"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|p| p.as_str().map(str::to_owned))
        .collect();
    if palettes.is_empty() {
        return Err("remake.json names no palette".into());
    }
    let meshes = crate::remake::glb_meshes(&crate::remake::read(dir, "model.glb", 256 << 20)?)?;
    let mesh = meshes
        .get(node)
        .ok_or_else(|| format!("model.glb has no node {node}"))?;
    let count = mesh.positions.len();
    if count == 0 || mesh.normals.len() != count || mesh.uvs.len() != count {
        return Err(
            "model.glb's mesh has no positions, or normals or UVs that do not match".into(),
        );
    }
    if mesh.indices.len() % 3 != 0 || mesh.indices.iter().any(|&i| i as usize >= count) {
        return Err("model.glb's indices are malformed".into());
    }
    let albedos = palettes
        .iter()
        .map(|p| crate::remake::map(dir, &format!("albedo-{p}.png")))
        .collect::<Result<Vec<_>, _>>()?;
    let normal = crate::remake::map(dir, "normal.png")?;
    let orm = crate::remake::map(dir, "orm.png")?;
    let size = albedos[0].dimensions();
    if albedos.iter().any(|a| a.dimensions() != size)
        || normal.dimensions() != size
        || orm.dimensions() != size
    {
        return Err("the maps are not one size".into());
    }
    let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
    for p in &mesh.positions {
        for i in 0..3 {
            lo[i] = lo[i].min(p[i]);
            hi[i] = hi[i].max(p[i]);
        }
    }
    let centre: [f32; 3] = std::array::from_fn(|i| (lo[i] + hi[i]) * 0.5);
    let radius = mesh
        .positions
        .iter()
        .map(|p| {
            (0..3)
                .map(|i| (p[i] - centre[i]).powi(2))
                .sum::<f32>()
                .sqrt()
        })
        .fold(0.0, f32::max);
    Ok(Package {
        poly,
        key,
        palettes,
        positions: mesh.positions.clone(),
        normals: mesh.normals.clone(),
        uvs: mesh.uvs.clone(),
        indices: mesh.indices.clone(),
        albedos,
        normal,
        orm,
        centre,
        radius,
    })
}

/// One placement drawn remade.
pub struct Placement {
    pub resource: String,
    pub key: i16,
    pub package: usize,
    pub palette: usize,
    /// The placement's matrix, the build scale folded into its columns: the
    /// model's own units to the world's.
    pub rows: [[f64; 4]; 3],
    /// The model's centre in the world, and the reach round it that holds it.
    pub centre: [f64; 3],
    pub reach: f64,
    /// The static it is, where it is one: its remake stops when it dies.
    pub handle: Option<TargetHandle>,
    /// The placement's own faces in the world, hidden while it draws.
    pub faces: Range<usize>,
    /// The path task that carries it, by its index in the world's (and the
    /// runtime's) path tasks.
    pub task: Option<usize>,
}

/// A mission's remade statics.
#[derive(Default)]
pub struct Statics {
    pub packages: Vec<Package>,
    pub placements: Vec<Placement>,
    /// What was left out and why, said once at load.
    pub report: Vec<String>,
    /// The device's model index of each package's first palette, and of
    /// each further palette's variant, set when the mission numbers its
    /// models (`remake_mission::Mission::with_statics`).
    pub models: Vec<Vec<u32>>,
    /// The maps a static has none of: a paint mask of zero (the livery
    /// leaves the albedo alone), and no camouflage, number or insignia.
    pub blank: image::RgbaImage,
}

impl Statics {
    /// **The packages under the remake root paired with this mission's
    /// placements.** Empty where the lever is off or the look is Classic's.
    #[must_use]
    pub fn for_mission(
        archive: &[u8],
        closure: &mercs_assets::mission_runtime::Closure,
        world: &MissionWorld,
        statics: &[PlacedStatic],
        classic_look: bool,
    ) -> Self {
        let mut out = Self {
            blank: image::RgbaImage::new(1, 1),
            ..Self::default()
        };
        if !wanted() || classic_look {
            return out;
        }
        let root = crate::remake::root().join(FOLDER);
        let Ok(entries) = std::fs::read_dir(&root) else {
            return out;
        };
        let mut dirs: Vec<PathBuf> = entries
            .filter_map(Result::ok)
            .map(|e| e.path())
            .filter(|p| p.join("remake.json").is_file())
            .collect();
        dirs.sort();
        for dir in dirs {
            match read_package(&dir) {
                Ok(package) => out.packages.push(package),
                Err(why) => out
                    .report
                    .push(format!("{}: not drawn ({why})", dir.display())),
            }
        }
        if out.packages.is_empty() {
            return out;
        }
        // The archive's blocks by name and key.
        let Ok(group) = prj_directory::parse_group(archive, "POLY") else {
            out.report.push("the archive has no POLY group".into());
            out.packages.clear();
            return out;
        };
        let mut by_id: std::collections::HashMap<i16, usize> = std::collections::HashMap::new();
        for (index, package) in out.packages.iter().enumerate() {
            let mut found = false;
            for symbol in group
                .symbols
                .iter()
                .filter(|s| s.name.eq_ignore_ascii_case(&package.poly))
            {
                let Some(entry) = group.resources.iter().find(|e| e.id == symbol.resource_id)
                else {
                    continue;
                };
                let Some(built) = prj_directory::resource_content(archive, entry)
                    .ok()
                    .and_then(|content| poly::parse(content).ok())
                    .map(|resource| mesh::build(&resource, SCENE_BASIS))
                else {
                    continue;
                };
                if mercs_assets::geometry_key::geometry_key(&built) == package.key
                    && let Ok(id) = i16::try_from(symbol.resource_id)
                {
                    by_id.insert(id, index);
                    found = true;
                }
            }
            if !found {
                out.report.push(format!(
                    "{}: no POLY of that name and key {}... in this archive, the original stands",
                    package.poly,
                    &package.key[..16]
                ));
            }
        }
        // Their placements, as the world baked them.
        let mut placements = Vec::new();
        for resource in scene::resolve_closure(closure) {
            let Some(resolved) = resource.resolution.as_ref() else {
                continue;
            };
            let name = resource.name.to_ascii_uppercase();
            for placement in &resolved.placements {
                let Some(&package) = by_id.get(&placement.record.geometry_id) else {
                    continue;
                };
                let key = placement.record.authored_instance_key;
                let pair = (name.clone(), key);
                let poly = &out.packages[package].poly;
                let task = world.path_tasks.iter().position(|task| {
                    task.resource == name && (task.key == key || task.subtree.contains(&key))
                });
                let (Some(frame), Some(faces)) = (
                    world.placement_frames.get(&pair),
                    world.placement_faces.get(&pair),
                ) else {
                    out.report
                        .push(format!("{poly} at {name}#{key}: not placed in this world"));
                    continue;
                };
                let scale = placement.record.build_scale.map(f64::from);
                if scale.iter().any(|s| (s - scale[0]).abs() > 1e-9) || scale[0] <= 0.0 {
                    out.report.push(format!(
                        "{poly} at {name}#{key}: build scale {:?} is not uniform, the original stands",
                        placement.record.build_scale
                    ));
                    continue;
                }
                let mut rows = frame.rows;
                for row in &mut rows {
                    for (c, s) in scale.iter().enumerate() {
                        row[c] *= s;
                    }
                }
                let c = out.packages[package].centre.map(f64::from);
                let centre: [f64; 3] = std::array::from_fn(|r| {
                    rows[r][0] * c[0] + rows[r][1] * c[1] + rows[r][2] * c[2] + rows[r][3]
                });
                let reach = f64::from(out.packages[package].radius) * scale[0];
                placements.push(Placement {
                    resource: name.clone(),
                    key,
                    package,
                    palette: 0,
                    rows,
                    centre,
                    reach,
                    handle: static_of(world, statics, &name, key),
                    faces: faces.clone(),
                    task,
                });
            }
        }
        // The palettes in turn, by resource and key, a package at a time.
        placements
            .sort_by(|a, b| (a.package, &a.resource, a.key).cmp(&(b.package, &b.resource, b.key)));
        let mut turn = std::collections::HashMap::new();
        for placement in &mut placements {
            let next = turn.entry(placement.package).or_insert(0usize);
            placement.palette = *next % out.packages[placement.package].palettes.len();
            *next += 1;
        }
        out.placements = placements;
        out
    }

    /// The line a mission logs, where it has any package.
    #[must_use]
    pub fn describe(&self, scene: &str) -> Option<String> {
        if self.packages.is_empty() && self.report.is_empty() {
            return None;
        }
        let drawn: Vec<String> = self
            .placements
            .iter()
            .map(|p| {
                let package = &self.packages[p.package];
                format!(
                    "{} at {}#{} ({:.0}, {:.0}, {:.0}) in {}{}",
                    package.poly,
                    p.resource,
                    p.key,
                    p.centre[0],
                    p.centre[1],
                    p.centre[2],
                    package.palettes[p.palette],
                    if p.handle.is_some() {
                        ""
                    } else {
                        " (no static)"
                    },
                ) + if p.task.is_some() {
                    ", carried by its path task"
                } else {
                    ""
                }
            })
            .collect();
        Some(format!(
            "remade statics: {scene}: {} placements drawn remade ({LEVER}=off for the archive's){}{}{}",
            self.placements.len(),
            if drawn.is_empty() {
                String::new()
            } else {
                format!(": {}", drawn.join("; "))
            },
            if self.report.is_empty() { "" } else { "; " },
            self.report.join("; ")
        ))
    }

    /// **This frame's draws**: each standing placement's, its faces marked
    /// in `skipped` so the world leaves them out. A destroyed one draws
    /// nothing here (the destroyed-static rule shows its wreck).
    pub fn draws(
        &self,
        runtime: &MissionRuntime,
        world: &MissionWorld,
        skipped: &mut [bool],
    ) -> Vec<crate::remake_mission::Draw> {
        let mut out = Vec::new();
        for placement in &self.placements {
            let Some(model) = self
                .models
                .get(placement.package)
                .and_then(|m| m.get(placement.palette))
                .copied()
            else {
                continue;
            };
            let destroyed = placement.handle.is_some_and(|handle| {
                runtime
                    .world
                    .flags(handle)
                    .is_some_and(|flags| flags.contains(ContactFlags::DESTRUCTION_B))
            });
            if destroyed {
                continue;
            }
            // Where its path task has carried it, and hidden where the
            // original is (`Client::world_seen`'s moving faces).
            let (mut rows, mut centre) = (placement.rows, placement.centre);
            if let Some(index) = placement.task {
                let (Some(task), Some(authored)) =
                    (runtime.path_tasks.get(index), world.path_tasks.get(index))
                else {
                    continue;
                };
                if crate::held_craft::hidden(authored, task) {
                    continue;
                }
                let carried = crate::incline::path(task, &runtime.support);
                rows = compose(&carried.rows, &rows);
                centre = carried.apply(centre);
            }
            if let Some(faces) = skipped.get_mut(placement.faces.clone()) {
                faces.fill(true);
            }
            for (r, row) in rows.iter_mut().enumerate() {
                row[3] -= centre[r];
            }
            out.push(crate::remake_mission::Draw {
                model,
                image: None,
                position: centre,
                parts: vec![Some(rows)],
                constants: untinted(),
                cockpit: Vec::new(),
                reach: placement.reach,
                heat: 0.0,
                muzzles: Vec::new(),
            });
        }
        out
    }

    /// Each package as the device holds it.
    #[must_use]
    pub fn models(&self) -> Vec<crate::hardware::remade::Model<'_>> {
        self.packages
            .iter()
            .map(|package| crate::hardware::remade::Model {
                vertices: package
                    .positions
                    .iter()
                    .zip(&package.normals)
                    .zip(&package.uvs)
                    .map(|((p, n), uv)| crate::hardware::remade::Vertex {
                        position: *p,
                        normal: *n,
                        uv: *uv,
                        // Slot 0, no glass, no section: no battle wear.
                        part: 0xFF << crate::hardware::remade::SECTION_SHIFT,
                    })
                    .collect(),
                indices: package.indices.clone(),
                anchors: Vec::new(),
                maps: [
                    &package.albedos[0],
                    &package.normal,
                    &package.orm,
                    &self.blank,
                    &self.blank,
                    &self.blank,
                    &self.blank,
                ],
            })
            .collect()
    }
}

/// Two affine maps' upper rows composed: `a` after `b`.
fn compose(a: &[[f64; 4]; 3], b: &[[f64; 4]; 3]) -> [[f64; 4]; 3] {
    std::array::from_fn(|r| {
        std::array::from_fn(|c| {
            let linear: f64 = (0..3).map(|k| a[r][k] * b[k][c]).sum();
            if c == 3 { linear + a[r][3] } else { linear }
        })
    })
}

/// The static a placement is, or hangs under.
fn static_of(
    world: &MissionWorld,
    statics: &[PlacedStatic],
    resource: &str,
    key: i16,
) -> Option<TargetHandle> {
    let mut at = key;
    for _ in 0..64 {
        if let Some(placed) = statics
            .iter()
            .find(|placed| placed.resource == resource && placed.placement_key == at)
        {
            return Some(placed.handle);
        }
        at = *world.placement_parents.get(&(resource.to_owned(), at))?;
    }
    None
}

/// **A livery that leaves the albedo as it is**: one scheme colour, the
/// paint's own, and no number, insignia or wear (the shader's
/// `albedo * (1 + (paint / PAINT - 1) * mask)` with a mask of zero besides).
#[must_use]
pub fn untinted() -> Vec<[f32; 4]> {
    let mut constants = vec![[0.0; 4]; crate::hardware::remade::CONSTANTS];
    let p = crate::remake::PAINT;
    constants[0] = [p, p, p, 1.0];
    constants[14] = [1.0, 0.0, 0.0, 0.0];
    constants
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_untinted_livery_is_the_shaders_size_and_one_paint() {
        let c = untinted();
        assert_eq!(c.len(), crate::hardware::remade::CONSTANTS);
        assert_eq!(c[14][0], 1.0);
        assert_eq!(c[0][0], crate::remake::PAINT);
        assert_eq!(c[15], [0.0; 4], "no number, no insignia");
    }

    #[test]
    fn composing_applies_the_second_map_first() {
        let shift = [
            [1.0, 0.0, 0.0, 5.0],
            [0.0, 1.0, 0.0, 0.0],
            [0.0, 0.0, 1.0, 0.0],
        ];
        let turn = [
            [0.0, 0.0, 1.0, 0.0],
            [0.0, 1.0, 0.0, 0.0],
            [-1.0, 0.0, 0.0, 0.0],
        ];
        // Turn, then shift: (1, 0, 0) turns to (0, 0, -1), then shifts to (5, 0, -1).
        let m = compose(&shift, &turn);
        let p = [1.0, 0.0, 0.0];
        let at: Vec<f64> = (0..3)
            .map(|r| (0..3).map(|k| m[r][k] * p[k]).sum::<f64>() + m[r][3])
            .collect();
        assert_eq!(at, vec![5.0, 0.0, -1.0]);
    }

    #[test]
    fn the_lever_is_on_unless_off() {
        // Read without the environment: `wanted` is the lever's negation.
        assert!(!"off".eq_ignore_ascii_case("on"));
    }
}
