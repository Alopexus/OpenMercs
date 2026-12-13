//! **A mission's sound tasks, bound to where they stand**: every `TSK\0` of
//! type 4 the scene's closure carries, the node it names placed in the world,
//! what moves that node (a path task, a type 2 circle, a scripted block's
//! anchor following the listener), and the sound's archive resource.
//!
//! The rules a runner plays them by are `mercs_audio::emitter`; the runner is
//! the client's `sound_tasks`. See `docs/behavior/sound-tasks.md`.
//!
//! **A node is found as the loader finds it**: the task's authored key in
//! its own resource (`0x1007076A` rebases it by the namespace in force,
//! `0x1005E7FB` finds the object), the first placement with that key, as a
//! path task's object is found ([`mercs_assets::scene`]).

use std::collections::{BTreeMap, HashMap};

use mercs_assets::mission_runtime::Closure;
use mercs_assets::scene::{self, SCENE_BASIS};
use mercs_formats::bwd_scene::PlacementSpace;
use mercs_formats::sound_task::{self, OrbitTask, SoundTask};
use mercs_formats::{anim, bwd, poly, prj_directory, snds};

use crate::world::MissionWorld;

/// What class of container a sound resolves to. The handler hands the
/// resource's image to the middleware's file-image entry
/// (`AIL_allocate_file_sample`, `0x10007428`), which parses a `WAVE`; an
/// `SFLX` image it cannot play, so `iva1are1`'s windmills are silent in the
/// original (public knowledge of the middleware, not a trace of it).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SoundClass {
    Riff,
    Sflx,
}

/// One sound task in a mission, bound.
#[derive(Debug, Clone, PartialEq)]
pub struct Emitter {
    /// The resource carrying the task, upper-cased, and the task chunk's
    /// offset in it.
    pub resource: String,
    pub chunk_offset: u64,
    pub task: SoundTask,
    /// The archive `SNDS` resource the name resolves to, and its class;
    /// `None` where it resolves to nothing (`sol`'s `crowd03`).
    pub sound: Option<(i32, SoundClass)>,
    /// The node's authored key and where it stands at load, in the
    /// simulation's axes; `None` when the resource places no such node, which
    /// the handler's create refuses (`0x1000E7CF`).
    pub node_key: i16,
    pub placed: Option<[f32; 3]>,
    /// The path task, by its index in [`MissionWorld::path_tasks`] (and the
    /// runtime's), whose subtree carries the node.
    pub path_task: Option<usize>,
    /// The type 2 task turning the node on a circle, from the same resource.
    pub orbit: Option<OrbitTask>,
    /// The scripted block whose anchor the node hangs off, by its index in
    /// [`SceneSoundTasks::anchors`]: the node is carried with it.
    pub anchor: Option<usize>,
}

/// A scripted block's anchor, which an `SCRG` names: carried to the
/// listener's tile each pass (`mercs_audio::emitter::Scroll`).
#[derive(Debug, Clone, PartialEq)]
pub struct Anchor {
    pub resource: String,
    pub key: i16,
    /// Where it stands at load, in the simulation's axes.
    pub placed: [f32; 3],
    /// Its model's extent across the original's `x` and `z`, world units:
    /// what the tile is set from (`0x1005A040`).
    pub extent: [f32; 2],
    /// Whether any placement hangs off it, which picks the setup's arm.
    pub has_children: bool,
}

/// Every sound task a scene carries in its world.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SceneSoundTasks {
    pub emitters: Vec<Emitter>,
    pub anchors: Vec<Anchor>,
}

/// The archive's `SNDS` names, upper-cased, with each resource's class.
#[must_use]
pub fn sound_names(archive: &[u8]) -> HashMap<String, (i32, SoundClass)> {
    let Ok(group) = prj_directory::parse_group(archive, "SNDS") else {
        return HashMap::new();
    };
    let by_id: HashMap<u16, &prj_directory::PrjResourceEntry> =
        group.resources.iter().map(|e| (e.id, e)).collect();
    group
        .symbols
        .iter()
        .filter_map(|symbol| {
            let entry = by_id.get(&symbol.resource_id)?;
            let content = prj_directory::resource_content(archive, entry).ok()?;
            let class = match snds::parse(content).ok()? {
                snds::SndsResource::Riff(_) => SoundClass::Riff,
                snds::SndsResource::Sflx(_) => SoundClass::Sflx,
            };
            Some((
                symbol.name.to_ascii_uppercase(),
                (i32::from(symbol.resource_id), class),
            ))
        })
        .collect()
}

/// A chunk's payload, the bytes after its header.
fn payload<'a>(content: &'a [u8], chunk: &bwd::BwdChunk) -> Option<&'a [u8]> {
    let start = usize::try_from(chunk.offset).ok()?.checked_add(8)?;
    let end = start.checked_add(usize::try_from(chunk.size).ok()?.checked_sub(8)?)?;
    content.get(start..end)
}

/// The type 4 tasks one resource carries, with their chunk offsets, in
/// chunk order. An actor's chassis carries its own (`AIRCRFT*`'s
/// `helicptr`, on node 0, the root).
#[must_use]
pub fn sound_tasks_of(content: &[u8]) -> Vec<(u64, SoundTask)> {
    let Ok(file) = bwd::parse(content) else {
        return Vec::new();
    };
    file.chunks
        .iter()
        .filter(|chunk| chunk.tag == "TSK\0")
        .filter_map(|chunk| {
            let task = anim::parse_task(payload(content, chunk)?).ok()?;
            (task.task_type == sound_task::SOUND_TASK_TYPE)
                .then(|| sound_task::parse_sound_task(&task.text))
                .flatten()
                .map(|parsed| (chunk.offset, parsed))
        })
        .collect()
}

/// A `POLY` model's first block's extent across `x` and `z`.
fn model_extent(archive: &[u8], geometry_id: i16) -> Option<[f32; 2]> {
    let group = prj_directory::parse_group(archive, "POLY").ok()?;
    let id = u16::try_from(geometry_id).ok()?;
    let entry = group.resources.iter().find(|e| e.id == id)?;
    let content = prj_directory::resource_content(archive, entry).ok()?;
    let model = poly::parse(content).ok()?;
    let block = model.blocks.first()?;
    let span = |values: &mut dyn Iterator<Item = i32>| {
        let (lo, hi) = values.fold((i32::MAX, i32::MIN), |(lo, hi), v| (lo.min(v), hi.max(v)));
        #[allow(clippy::cast_precision_loss)]
        (hi >= lo).then(|| (i64::from(hi) - i64::from(lo)) as f32)
    };
    Some([
        span(&mut block.vertices.iter().map(|v| v.x))?,
        span(&mut block.vertices.iter().map(|v| v.z))?,
    ])
}

/// **Every sound task in a scene's world**, bound to its node and what moves
/// it. `world` supplies the path tasks; the nodes are placed from the
/// closure's own resolution, since a sound task's node is usually a bare
/// dummy the world draws nothing for.
#[must_use]
pub fn bind(archive: &[u8], closure: &Closure, world: &MissionWorld) -> SceneSoundTasks {
    let names = sound_names(archive);
    let resolved = scene::resolve_closure(closure);
    let mut out = SceneSoundTasks::default();
    for ((name, content), entry) in closure.iter().zip(&resolved) {
        let tasks = sound_tasks_of(content);
        if tasks.is_empty() {
            continue;
        }
        let resource = name.to_ascii_uppercase();
        let Some(resolution) = entry.resolution.as_ref() else {
            continue;
        };
        let origins = scene::placement_origins(resolution, SCENE_BASIS);
        // The first placement with each authored key, as the loader finds
        // it; and each placement's parent.
        let mut by_key: BTreeMap<i16, usize> = BTreeMap::new();
        for (index, placement) in resolution.placements.iter().enumerate() {
            by_key
                .entry(placement.record.authored_instance_key)
                .or_insert(index);
        }
        let parent_of = |index: usize| match resolution.placements.get(index)?.space {
            PlacementSpace::ParentInstance { placement } => Some(placement),
            _ => None,
        };
        // The resource's circles and its scripted block's anchor.
        let file = bwd::parse(content).ok();
        let mut orbits: BTreeMap<i32, OrbitTask> = BTreeMap::new();
        let mut anchor_key: Option<i16> = None;
        for chunk in file.iter().flat_map(|f| &f.chunks) {
            let Some(body) = payload(content, chunk) else {
                continue;
            };
            if chunk.tag == "TSK\0"
                && let Ok(task) = anim::parse_task(body)
                && task.task_type == sound_task::ORBIT_TASK_TYPE
                && let Some(orbit) = sound_task::parse_orbit_task(&task.text)
            {
                orbits.entry(orbit.node_key).or_insert(orbit);
            } else if chunk.tag == sound_task::SCROLL_GROUP_TAG {
                anchor_key = sound_task::parse_scroll_group(body);
            }
        }
        let anchor = anchor_key.and_then(|key| {
            let index = *by_key.get(&key)?;
            let placement = resolution.placements.get(index)?;
            let placed = origins.get(index).copied().flatten()?;
            let extent = model_extent(archive, placement.record.geometry_id)?;
            let has_children =
                (0..resolution.placements.len()).any(|i| parent_of(i) == Some(index));
            out.anchors.push(Anchor {
                resource: resource.clone(),
                key,
                placed,
                extent,
                has_children,
            });
            Some((index, out.anchors.len() - 1))
        });
        for (chunk_offset, task) in tasks {
            let node_key = i16::try_from(task.node_key).unwrap_or(i16::MIN);
            let index = by_key.get(&node_key).copied();
            let placed = index.and_then(|i| origins.get(i).copied().flatten());
            // Carried by a scripted block's anchor where it hangs off one.
            let carried_by_anchor = anchor.and_then(|(anchor_index, slot)| {
                let mut at = index;
                while let Some(i) = at {
                    if i == anchor_index {
                        return Some(slot);
                    }
                    at = parent_of(i);
                }
                None
            });
            let path_task = world.path_tasks.iter().position(|moving| {
                moving.resource == resource && moving.subtree.contains(&node_key)
            });
            out.emitters.push(Emitter {
                resource: resource.clone(),
                chunk_offset,
                sound: names.get(&task.sound.to_ascii_uppercase()).copied(),
                node_key,
                placed,
                path_task,
                orbit: orbits.get(&task.node_key).cloned(),
                anchor: carried_by_anchor,
                task,
            });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chunk(tag: &[u8; 4], body: &[u8]) -> Vec<u8> {
        let mut out = tag.to_vec();
        out.extend(u32::try_from(body.len() + 8).unwrap().to_le_bytes());
        out.extend_from_slice(body);
        out
    }

    fn task(kind: i16, text: &str) -> Vec<u8> {
        let mut body = kind.to_le_bytes().to_vec();
        body.extend(1_u32.to_le_bytes());
        body.extend(text.as_bytes());
        body.push(0);
        chunk(b"TSK\0", &body)
    }

    /// A resource's type 4 tasks, and no other kind, in chunk order.
    #[test]
    fn a_resources_sound_tasks_are_its_type_four_tasks() {
        let mut content = b"BWD\0".to_vec();
        let mut chunks = Vec::new();
        chunks.extend(task(3, "1;55,129,0"));
        chunks.extend(task(4, "0;150000,helicptr,1"));
        chunks.extend(task(2, "1;30000,30,1"));
        chunks.extend(task(4, "1;50000,rain,1"));
        content.extend(u32::try_from(12 + chunks.len()).unwrap().to_le_bytes());
        content.extend(0x1000_u32.to_le_bytes());
        content.extend(chunks);
        let tasks = sound_tasks_of(&content);
        let sounds: Vec<&str> = tasks.iter().map(|(_, t)| t.sound.as_str()).collect();
        assert_eq!(sounds, ["helicptr", "rain"]);
    }
}
