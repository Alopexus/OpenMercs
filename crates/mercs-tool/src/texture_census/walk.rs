//! The archive walk: every `CEL` record, every frame set each resource
//! authors, and every face each mission scene draws.
//!
//! The scene walk reproduces what the client binds rather than reading the
//! records in isolation: the registry is resolved over the scene's whole
//! closure (`face_images::registry_from_closure`), the backdrop is the one
//! `mercs_app::world::assemble` marks by name, actors' faces take the
//! camouflage remap per team, and an identifier's every frame counts. See
//! [`super::model::Use`] for the placement kinds it separates.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use mercs_assets::chassis_model::{self, ChassisModel};
use mercs_assets::face_images::{self, ImageBindings};
use mercs_assets::mission_runtime as assembly;
use mercs_assets::{camouflage, effects, groups, mesh, scene, texture};
use mercs_formats::bwd_scene::{PlacementSpace, ResolvedPlacement};
use mercs_formats::cel::{self, CelClass};
use mercs_formats::image_registry::{self, RegistryAuthoring};
use mercs_formats::{bwd, poly, prj_directory};
use mercs_render::texture::ANIMATED_SKY_CHANNEL;

use super::model::{self, AlphaMode, ImageRecord, Usage, Use};

/// One frame set, as one resource's own authoring produces it.
#[derive(Debug, Clone, PartialEq)]
pub struct FrameSetRecord {
    /// The resource, by its folded name.
    pub resource: String,
    /// The set's index within that resource's own registry.
    pub index: usize,
    /// Each frame's archived image identifier, `-1` for a name request.
    pub image_ids: Vec<i16>,
    /// The names of the frames that request one, in order.
    pub names: Vec<String>,
    /// The identifiers the resource binds to the set.
    pub registry_ids: Vec<u16>,
    /// The largest period those identifiers carry, in simulation ticks.
    pub period: u16,
    /// Scenes in which a face reaches a set with these frames.
    pub scenes: usize,
    /// Faces, summed over those scenes, that reach it.
    pub faces: u64,
}

impl FrameSetRecord {
    #[must_use]
    pub fn animated(&self) -> bool {
        self.image_ids.len() > 1
    }
}

/// One mission scene's part in the census.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SceneRecord {
    pub name: String,
    /// The closure resource carrying the `PLNT`, or empty.
    pub map: String,
    /// `drawn`, `suppressed` or `no-plnt`.
    pub ground: &'static str,
    pub backdrop_resources: Vec<String>,
    pub chassis: Vec<String>,
    pub teams: Vec<u32>,
    /// Distinct images bound by the scene's registry.
    pub bound_images: usize,
    /// Distinct images some face reaches.
    pub used_images: usize,
    pub faces: u64,
    /// Textured faces whose identifier resolved to no image, by reason.
    pub unbound_faces: BTreeMap<String, u64>,
}

/// The whole census, before it is written out.
#[derive(Debug, Clone, Default)]
pub struct Census {
    pub images: BTreeMap<u16, ImageRecord>,
    /// Decoded RGBA of every class B record, for the sheets.
    pub pixels: HashMap<u16, Vec<u8>>,
    pub frame_sets: Vec<FrameSetRecord>,
    /// Resources whose own authoring produced at least one frame set.
    pub registry_resources: usize,
    /// `BMPJ` chunks over every resource: frames in all sets.
    pub frames: usize,
    pub name_frames: usize,
    pub multi_frame_ids: usize,
    pub scenes: Vec<SceneRecord>,
}

/// Every `CEL` record by identifier, and the decoded RGBA of the class B ones.
pub type Images = (BTreeMap<u16, ImageRecord>, HashMap<u16, Vec<u8>>);

/// Read every `CEL` record: its class, size, alpha and key.
///
/// # Errors
///
/// The archive has no readable `CEL` group.
pub fn images(archive: &[u8]) -> Result<Images, String> {
    let group = prj_directory::parse_group(archive, face_images::IMAGE_GROUP)
        .map_err(|error| format!("the archive's CEL group is unreadable: {error:?}"))?;
    let mut names: BTreeMap<u16, Vec<String>> = BTreeMap::new();
    for symbol in &group.symbols {
        names
            .entry(symbol.resource_id)
            .or_default()
            .push(symbol.name.clone());
    }
    let mut images = BTreeMap::new();
    let mut pixels = HashMap::new();
    for entry in &group.resources {
        let mut record = ImageRecord {
            id: entry.id,
            names: names.remove(&entry.id).unwrap_or_default(),
            class: '?',
            width: 0,
            height: 0,
            passes_dimension_gate: false,
            mode_word: None,
            alpha: AlphaMode::NotApplicable,
            clear_fraction: 0.0,
            reserved_index_texels: 0,
            key: None,
            scan_error: None,
            frame_sets: 0,
            bound_scenes: 0,
            usage: Usage::default(),
        };
        let scanned = prj_directory::resource_content(archive, entry)
            .map_err(|error| format!("{error:?}"))
            .and_then(|content| {
                cel::scan(content)
                    .map(|scan| (content, scan))
                    .map_err(|error| format!("{error:?}"))
            });
        match scanned {
            Ok((content, scan)) => {
                record.width = scan.width;
                record.height = scan.height;
                record.passes_dimension_gate = scan.dimension_gate.passes();
                match scan.class {
                    CelClass::A => {
                        record.class = 'A';
                        record.reserved_index_texels = scan.pixels_at_index_255;
                    }
                    CelClass::B => {
                        record.class = 'B';
                        match texture::decode(content, None) {
                            Ok(decoded) => {
                                let mode = decoded.mode_word.unwrap_or(0);
                                record.mode_word = decoded.mode_word;
                                let rgba = decoded.image.pixels;
                                (record.alpha, record.clear_fraction) =
                                    model::alpha_mode(mode, &rgba);
                                record.key =
                                    mercs_texgen::pixel_key(scan.width, scan.height, &rgba).ok();
                                pixels.insert(entry.id, rgba);
                            }
                            Err(error) => record.scan_error = Some(error.to_string()),
                        }
                    }
                }
            }
            Err(error) => record.scan_error = Some(error),
        }
        images.insert(entry.id, record);
    }
    Ok((images, pixels))
}

/// Every frame set every resource authors, each resource resolved on its own
/// from a clean registry, as `docs/formats/bwd-image-registry.md` counts them.
pub fn frame_sets(resources: &BTreeMap<String, Vec<u8>>, census: &mut Census) {
    for (name, content) in resources {
        let Ok(file) = bwd::parse(content) else {
            continue;
        };
        let Ok(registry) = image_registry::resolve_file(content, &file) else {
            continue;
        };
        if registry.frame_sets.is_empty() {
            continue;
        }
        census.registry_resources += 1;
        census.multi_frame_ids += registry.multi_frame_ids();
        for set in &registry.frame_sets {
            let bound: Vec<_> = registry
                .ids
                .iter()
                .filter(|state| state.frame_set == Some(set.index) && state.state >= 0)
                .collect();
            census.frames += set.frames.len();
            let mut distinct = BTreeSet::new();
            let mut names = Vec::new();
            for frame in &set.frames {
                if frame.image_id < 0 {
                    census.name_frames += 1;
                    names.push(frame.name.clone());
                } else if let Ok(id) = u16::try_from(frame.image_id) {
                    distinct.insert(id);
                }
            }
            for id in distinct {
                if let Some(record) = census.images.get_mut(&id) {
                    record.frame_sets += 1;
                }
            }
            census.frame_sets.push(FrameSetRecord {
                resource: name.clone(),
                index: set.index,
                image_ids: set.frames.iter().map(|frame| frame.image_id).collect(),
                names,
                registry_ids: bound.iter().map(|state| state.registry_id).collect(),
                period: bound.iter().map(|state| state.period).max().unwrap_or(0),
                scenes: 0,
                faces: 0,
            });
        }
    }
}

/// What a scene's faces reach, gathered before it is folded into the images.
#[derive(Default)]
struct SceneTally {
    /// Per image: faces and tiling faces per use, and flags.
    usage: BTreeMap<u16, Usage>,
    /// Faces per registry identifier reached, for the frame-set join.
    by_registry: BTreeMap<u16, u64>,
    unbound: BTreeMap<String, u64>,
    faces: u64,
}

impl SceneTally {
    /// Count one face, for every image it can show, under `use_`.
    ///
    /// `words` are the surface words the face can carry — one, or one per
    /// team's camouflage for an actor — and `texels` its corners' absolute
    /// texel counts.
    #[allow(clippy::too_many_arguments)]
    fn face(
        &mut self,
        bindings: &ImageBindings,
        images: &BTreeMap<u16, ImageRecord>,
        words: &[u16],
        texels: &[[f32; 2]],
        use_: Use,
        scene: &str,
        map: &str,
    ) {
        // Every image this face can show, with whether it tiles there.
        let mut shown: BTreeMap<u16, (bool, bool, bool)> = BTreeMap::new();
        for &surface_word in words {
            let registry_id = match face_images::textured_registry_id(surface_word) {
                Ok(id) => id,
                Err(face_images::Unbound::UntexturedClass) => continue,
                Err(reason) => {
                    *self
                        .unbound
                        .entry(format!("{}:{reason:?}", use_.label()))
                        .or_default() += 1;
                    continue;
                }
            };
            let word = poly::SurfaceWord::new(surface_word);
            let sprite = word.class() == poly::SurfaceClass::Class3;
            let channel = word.biased_channel();
            let slots: Vec<usize> = match bindings.frame_count(registry_id) {
                0 => bindings
                    .resolve_registry_id(registry_id)
                    .map(|slot| vec![slot])
                    .unwrap_or_default(),
                count => (0..count)
                    .filter_map(|frame| bindings.resolve_frame(registry_id, frame).ok())
                    .collect(),
            };
            if slots.is_empty() {
                let reason = bindings
                    .resolve_registry_id(registry_id)
                    .err()
                    .map_or_else(|| "NoFrame".to_owned(), |reason| format!("{reason:?}"));
                *self
                    .unbound
                    .entry(format!("{}:{reason}", use_.label()))
                    .or_default() += 1;
                continue;
            }
            *self.by_registry.entry(registry_id).or_default() += 1;
            let animated = slots.len() > 1;
            for slot in slots {
                let Some(image) = bindings.images().get(slot) else {
                    continue;
                };
                let tiles = !sprite
                    && images.get(&image.image_id).is_some_and(|record| {
                        model::face_tiles(
                            record.width,
                            record.height,
                            record.mode_word.unwrap_or(0),
                            channel,
                            texels,
                        )
                    });
                let entry = shown.entry(image.image_id).or_default();
                entry.0 |= tiles;
                entry.1 |= animated;
                entry.2 |= !sprite && channel == ANIMATED_SKY_CHANNEL;
                self.usage
                    .entry(image.image_id)
                    .or_default()
                    .registry_ids
                    .insert(registry_id);
            }
        }
        if !shown.is_empty() {
            self.faces += 1;
        }
        for (image_id, (tiles, animated, sky_channel)) in shown {
            let usage = self.usage.entry(image_id).or_default();
            usage.add_face(use_, tiles, scene, map);
            usage.animated |= animated;
            usage.sky_channel |= sky_channel;
        }
    }
}

/// Caches that hold across scenes: decoded geometry is a property of the
/// archive, not of the scene that places it.
#[derive(Default)]
pub struct Caches {
    meshes: HashMap<u16, Option<mesh::Mesh>>,
    chassis: HashMap<(String, u8), ChassisModel>,
}

/// Walk every mission scene and fold what its faces reach into `census`.
pub fn scenes(
    archive: &[u8],
    resources: &BTreeMap<String, Vec<u8>>,
    census: &mut Census,
    caches: &mut Caches,
    progress: &mut dyn FnMut(&str),
) {
    let Ok(poly_group) = prj_directory::parse_group(archive, "POLY") else {
        return;
    };
    let poly_by_id: HashMap<u16, &prj_directory::PrjResourceEntry> =
        poly_group.resources.iter().map(|e| (e.id, e)).collect();
    // Faces per frame-set signature, and the scenes reaching it.
    let mut by_signature: HashMap<Vec<i16>, (BTreeSet<String>, u64)> = HashMap::new();

    for scene_name in assembly::mission_scenes(resources) {
        progress(&scene_name);
        let closure = assembly::closure_of(resources, &scene_name);
        if closure.is_empty() {
            continue;
        }
        // **The client's own assembly** decides which resource is the
        // backdrop, by the names it binds the sky by, and its bindings are the
        // registry the faces below resolve against.
        let world = mercs_app::world::assemble(archive, &closure);
        let bindings = &world.bindings;
        let backdrop: BTreeSet<String> = world
            .resources
            .iter()
            .filter(|resource| resource.backdrop)
            .map(|resource| resource.name.to_ascii_lowercase())
            .collect();
        let planet = closure
            .iter()
            .find_map(|(name, bytes)| bwd::parse_planet(bytes).map(|planet| (name, planet)));
        // Empty for a scene with no `PLNT`, which has no map to count.
        let map = planet
            .as_ref()
            .map(|(name, _)| name.to_ascii_lowercase())
            .unwrap_or_default();
        let mut record = SceneRecord {
            name: scene_name.clone(),
            map: map.clone(),
            ground: match &planet {
                Some((_, planet)) if planet.draws_ground_quad() => "drawn",
                Some(_) => "suppressed",
                None => "no-plnt",
            },
            backdrop_resources: backdrop.iter().cloned().collect(),
            bound_images: bindings
                .images()
                .iter()
                .map(|image| image.image_id)
                .collect::<BTreeSet<_>>()
                .len(),
            ..SceneRecord::default()
        };
        for image in bindings
            .images()
            .iter()
            .map(|image| image.image_id)
            .collect::<BTreeSet<_>>()
        {
            if let Some(entry) = census.images.get_mut(&image) {
                entry.bound_scenes += 1;
            }
        }

        let mut tally = SceneTally::default();

        // The floor: one quad, its image repeating by construction.
        if record.ground == "drawn" {
            let frames = bindings.frame_count(face_images::GROUND_REGISTRY_ID);
            let slots: Vec<usize> = match frames {
                0 => bindings
                    .resolve_registry_id(face_images::GROUND_REGISTRY_ID)
                    .map(|slot| vec![slot])
                    .unwrap_or_default(),
                count => (0..count)
                    .filter_map(|frame| {
                        bindings
                            .resolve_frame(face_images::GROUND_REGISTRY_ID, frame)
                            .ok()
                    })
                    .collect(),
            };
            if !slots.is_empty() {
                tally.faces += 1;
                *tally
                    .by_registry
                    .entry(face_images::GROUND_REGISTRY_ID)
                    .or_default() += 1;
            }
            let animated = slots.len() > 1;
            for slot in slots {
                if let Some(image) = bindings.images().get(slot) {
                    let usage = tally.usage.entry(image.image_id).or_default();
                    usage.add_face(Use::Ground, true, &scene_name, &map);
                    usage.animated |= animated;
                    usage.registry_ids.insert(face_images::GROUND_REGISTRY_ID);
                }
            }
        }

        // The pools' models, by geometry identifier.
        let effect_library = effects::effect_library(&closure);
        let projectile_library = effects::projectile_library(&closure);
        let effect_geometry: BTreeSet<u16> = effect_library
            .slots
            .iter()
            .filter_map(|slot| slot.geometry_id)
            .collect();
        let projectile_geometry: BTreeSet<u16> = projectile_library
            .slots
            .iter()
            .filter_map(|slot| slot.geometry_id)
            .collect();
        // Pool models a world placement also draws, so they are not counted
        // twice below.
        let mut placed_pool_geometry: BTreeSet<u16> = BTreeSet::new();

        // The world's placements. `resolve_closure` keeps its entries
        // parallel to the closure, so each one's bytes are at the same index.
        for (resource, (_, resource_bytes)) in scene::resolve_closure(&closure).iter().zip(&closure)
        {
            let Some(resolved) = resource.resolution.as_ref() else {
                continue;
            };
            if resolved.blocks.is_empty() {
                continue;
            }
            let is_backdrop = backdrop.contains(&resource.name.to_ascii_lowercase());
            // **A destroyed form's stub**: the second placement a static's
            // `GT\0\0` names, which the loader hides at load and reveals when
            // the object dies, with the wreck hanging off it.
            let stubs: BTreeSet<i16> = bwd::parse(resource_bytes)
                .ok()
                .and_then(|file| bwd::static_object_records(resource_bytes, &file).ok())
                .map(|records| {
                    records
                        .iter()
                        .map(|record| record.secondary_placement_key)
                        .filter(|key| *key >= 0)
                        .collect()
                })
                .unwrap_or_default();
            let assembled = scene::assemble(resolved, scene::SCENE_BASIS, |id| {
                let key = u16::try_from(id).ok()?;
                caches
                    .meshes
                    .entry(key)
                    .or_insert_with(|| {
                        let entry = poly_by_id.get(&key)?;
                        let content = prj_directory::resource_content(archive, entry).ok()?;
                        let parsed = poly::parse(content).ok()?;
                        Some(mesh::build(&parsed, scene::SCENE_BASIS))
                    })
                    .clone()
            });
            for instance in &assembled.instances {
                let Some(placement) = resolved.placements.get(instance.placement) else {
                    continue;
                };
                let geometry = u16::try_from(instance.geometry_id).ok();
                if let Some(id) = geometry
                    && (effect_geometry.contains(&id) || projectile_geometry.contains(&id))
                {
                    placed_pool_geometry.insert(id);
                }
                let use_ = if is_backdrop {
                    Use::Sky
                } else if geometry.is_some_and(|id| effect_geometry.contains(&id)) {
                    Use::Effect
                } else if geometry.is_some_and(|id| projectile_geometry.contains(&id)) {
                    Use::Projectile
                } else if destroyed(&resolved.placements, instance.placement, &stubs) {
                    Use::Destroyed
                } else {
                    Use::of_node_kind(placement.node_kind)
                };
                for face in &instance.faces {
                    let texels: Vec<[f32; 2]> = face
                        .live_indices()
                        .iter()
                        .filter_map(|index| instance.vertices.get(*index as usize))
                        .map(|vertex| [f32::from(vertex.texel_u), f32::from(vertex.texel_v)])
                        .collect();
                    tally.face(
                        bindings,
                        &census.images,
                        &[face.surface_word],
                        &texels,
                        use_,
                        &scene_name,
                        &map,
                    );
                }
            }
        }

        // The pools' own models, as the client builds them for a spawn: each
        // distinct model once a scene, sprite tags included.
        for (library, use_) in [
            (&effect_library, Use::Effect),
            (&projectile_library, Use::Projectile),
        ] {
            let models = mercs_app::effects::assemble(archive, library);
            for model in &models.models {
                if placed_pool_geometry.contains(&model.geometry_id) {
                    continue;
                }
                for face in &model.faces {
                    let texels: Vec<[f32; 2]> = face.corners[..face.corner_count]
                        .iter()
                        .map(|vertex| [f32::from(vertex.texel_u), f32::from(vertex.texel_v)])
                        .collect();
                    tally.face(
                        bindings,
                        &census.images,
                        &[face.surface_word],
                        &texels,
                        use_,
                        &scene_name,
                        &map,
                    );
                }
            }
        }

        // The actors the scene spawns, every class, with their wrecks and
        // their cockpits, through each team's camouflage.
        let group_assembly = groups::assemble(&closure, |_| None);
        let teams: BTreeSet<u32> = group_assembly
            .groups
            .iter()
            .filter_map(|group| group.team_identity)
            .collect();
        let player_team = group_assembly.player_group.and_then(|index| {
            group_assembly
                .groups
                .get(usize::from(index))
                .and_then(|group| group.team_identity)
        });
        let camo = camouflage::table(&closure);
        let chassis: BTreeSet<String> = group_assembly
            .members
            .iter()
            .map(|member| member.chassis_resource.to_ascii_lowercase())
            .filter(|name| !name.is_empty())
            .collect();
        for name in &chassis {
            for (level, use_) in [
                (chassis_model::NEAREST_DETAIL_LEVEL, Use::Actor),
                (2, Use::ActorWreck),
                (chassis_model::COCKPIT_DETAIL_LEVEL, Use::Cockpit),
            ] {
                let model = caches
                    .chassis
                    .entry((name.clone(), level))
                    .or_insert_with(|| chassis_model::geometry(archive, name, level));
                // The cockpit is the player's, so it wears the player's team.
                let face_teams: Vec<u32> = if use_ == Use::Cockpit {
                    player_team.into_iter().collect()
                } else {
                    teams.iter().copied().collect()
                };
                for face in &model.faces {
                    let mut words = vec![face.surface_word];
                    for team in &face_teams {
                        let word = camouflage::actor_word(face.surface_word, &camo, *team);
                        if !words.contains(&word) {
                            words.push(word);
                        }
                    }
                    let texels: Vec<[f32; 2]> = face.corners[..face.corner_count]
                        .iter()
                        .map(|vertex| [f32::from(vertex.texel_u), f32::from(vertex.texel_v)])
                        .collect();
                    tally.face(
                        bindings,
                        &census.images,
                        &words,
                        &texels,
                        use_,
                        &scene_name,
                        &map,
                    );
                }
            }
        }
        record.chassis = chassis.into_iter().collect();
        record.teams = teams.into_iter().collect();

        // Fold the scene in.
        record.used_images = tally.usage.len();
        record.faces = tally.faces;
        record.unbound_faces = tally.unbound;
        for (image_id, usage) in tally.usage {
            if let Some(entry) = census.images.get_mut(&image_id) {
                merge(&mut entry.usage, usage);
            }
        }
        for (registry_id, faces) in tally.by_registry {
            if let Some(signature) = signature(&world.registry, registry_id) {
                let entry = by_signature.entry(signature).or_default();
                entry.0.insert(scene_name.clone());
                entry.1 += faces;
            }
        }
        census.scenes.push(record);
    }

    for set in &mut census.frame_sets {
        if let Some((scenes, faces)) = by_signature.get(&set.image_ids) {
            set.scenes = scenes.len();
            set.faces = *faces;
        }
    }
}

/// The frames of the set an identifier is bound to, as image identifiers:
/// what joins a scene's closure-wide registry back to the per-resource sets.
fn signature(registry: &RegistryAuthoring, registry_id: u16) -> Option<Vec<i16>> {
    let state = registry.id(registry_id)?;
    let set = registry.frame_set(state.frame_set?)?;
    Some(set.frames.iter().map(|frame| frame.image_id).collect())
}

/// Whether a placement, or one it hangs off, is hidden when the world loads:
/// a destroyed form's stub (`stubs`, the keys the resource's `GT\0\0` records
/// name second), or the category the load-time scan takes out of the world,
/// `flags & 0xF0 == HIDDEN_AT_LOAD`.
pub(super) fn destroyed(
    placements: &[ResolvedPlacement],
    mut index: usize,
    stubs: &BTreeSet<i16>,
) -> bool {
    for _ in 0..=placements.len() {
        let Some(placement) = placements.get(index) else {
            return false;
        };
        if stubs.contains(&placement.record.authored_instance_key)
            || placement.record.flags & 0xF0 == u32::from(mercs_app::world::HIDDEN_AT_LOAD)
        {
            return true;
        }
        match placement.space {
            PlacementSpace::ParentInstance { placement: parent } => index = parent,
            _ => return false,
        }
    }
    false
}

/// Add one scene's usage of an image to the census's.
fn merge(into: &mut Usage, from: Usage) {
    into.faces += from.faces;
    into.tiling_faces += from.tiling_faces;
    for (use_, faces) in from.by_use {
        *into.by_use.entry(use_).or_default() += faces;
    }
    into.scenes.extend(from.scenes);
    into.maps.extend(from.maps);
    into.animated |= from.animated;
    into.sky_channel |= from.sky_channel;
    into.registry_ids.extend(from.registry_ids);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn merging_adds_counts_and_unions_sets() {
        let mut a = Usage::default();
        a.add_face(Use::Terrain, true, "s1", "m1");
        let mut b = Usage::default();
        b.add_face(Use::Terrain, false, "s2", "m1");
        b.add_face(Use::Actor, false, "s2", "m1");
        b.animated = true;
        merge(&mut a, b);
        assert_eq!(a.faces, 3);
        assert_eq!(a.tiling_faces, 1);
        assert_eq!(a.by_use.get(&Use::Terrain), Some(&2));
        assert_eq!(a.scenes.len(), 2);
        assert_eq!(a.maps.len(), 1);
        assert!(a.animated);
    }
}
