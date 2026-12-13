//! The effect library a scene includes, and the pool it binds.
//!
//! An effect's appearance is not in the compiled effect table. It is authored:
//! an `XPLO` chunk names an `OBJ\0` placement and the effect index that
//! placement serves, and the loader stores the placement's scene node in the
//! next free slot of the 255-entry effect pool. What looks like a shared pool is
//! really a set of per-index pools whose sizes an author chose, and an index
//! nothing bound can never spawn.
//!
//! This module turns a scene's resource closure into that binding. It is the
//! bridge `mercs-sim` cannot build for itself, on the same terms as
//! [`crate::mission_runtime`]: the simulation crate depends on nothing and
//! cannot read an archive.
//!
//! **The geometry and frame-set identifiers are carried but not yet used.** The
//! pool needs only the indices; the other two are what a renderer will need, and
//! reading them here rather than later keeps one walk over the closure.
//!
//! Specified by `docs/formats/bwd-effect-bindings.md`.

use mercs_formats::{bwd, bwd_scene};
use mercs_sim::effects::{EffectPool, TABLE_LEN};

/// One slot the world binds, in the order the loader fills them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EffectSlot {
    /// Which record of the compiled effect table this slot serves.
    pub effect_index: usize,
    /// The `POLY` resource the slot's model comes from.
    ///
    /// `None` where the placement authored the `-1` that asks for the model to
    /// be found by name instead; no shipped effect placement does.
    pub geometry_id: Option<u16>,
    /// The authored image-registry frame set the effect animates.
    ///
    /// `None` for a slot that animates nothing — debris geometry with a still
    /// texture, which is 32 of the shipped library's 226 slots.
    pub image_registry_id: Option<u16>,
    /// The placement's per-axis build scale, `OBJ\0 +0x0E`, which the loader
    /// applies to the model's vertices when it builds the placed object — for
    /// an effect exactly as for a rock. Stored `1` means unit.
    pub build_scale: [i32; 3],
}

/// Why a binding in the closure produced no slot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BindingIssue {
    /// The chunk did not read as an `XPLO`.
    Unreadable { resource: String, chunk_offset: u64 },
    /// No placement in the same resource carries the key the binding names.
    ///
    /// The original resolves the key through a global object table that spans
    /// the whole closure, so a cross-resource binding would land here; no
    /// shipped binding does, because every one names the placement immediately
    /// before it.
    UnresolvedKey {
        resource: String,
        chunk_offset: u64,
        authored_key: i16,
    },
    /// The authored index was outside `0..36`, which the loader replaces rather
    /// than rejects. Reported so the substitution is visible.
    IndexSubstituted {
        resource: String,
        chunk_offset: u64,
        authored_index: i16,
    },
    /// The closure authored more bindings than the pool holds. The loader stops
    /// at the capacity, so these were dropped.
    CapacityExhausted { resource: String, chunk_offset: u64 },
}

/// Everything one closure binds into the effect pool.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct EffectLibrary {
    /// The bound slots, in loader order. Never longer than the pool's capacity.
    pub slots: Vec<EffectSlot>,
    /// What was reported rather than reproduced.
    pub issues: Vec<BindingIssue>,
}

impl EffectLibrary {
    /// How many slots serve one effect index — that index's concurrency limit.
    #[must_use]
    pub fn slots_for(&self, effect_index: usize) -> usize {
        self.slots
            .iter()
            .filter(|slot| slot.effect_index == effect_index)
            .count()
    }

    /// The effect indices this library binds nothing to, in ascending order.
    ///
    /// These can never spawn. The shipped library leaves nine of them, eight of
    /// which are muzzle records.
    #[must_use]
    pub fn unbound_indices(&self) -> Vec<usize> {
        (0..TABLE_LEN)
            .filter(|index| self.slots_for(*index) == 0)
            .collect()
    }

    /// The pool this library binds.
    #[must_use]
    pub fn pool(&self) -> EffectPool {
        EffectPool::bind(self.slots.iter().map(|slot| slot.effect_index))
    }
}

/// Read the effect bindings of one scene's resource closure.
///
/// The closure is walked in ingest order and the pool's slot counter runs across
/// the whole of it, because the original's counter does: it is a module global
/// that the world load advances and never rewinds.
#[must_use]
pub fn effect_library(closure: &crate::mission_runtime::Closure) -> EffectLibrary {
    read_library(closure, Binding::Effect)
}

/// Read the projectile bindings of one scene's resource closure: the `BTHG`
/// chunks, which bind a placement to the projectile pool the same way an
/// `XPLO` binds one to the effect pool.
///
/// The result is an [`EffectLibrary`] whose `effect_index` is the **weapon
/// type** — the record's `+0x10`, `0..=12` — because that is what the
/// binding's halfword is: the projectile creator at `0x1006C7FC` takes the
/// first dead slot whose `+0x00` equals the firing class's `+0x10` and whose
/// node is set, so a weapon type nothing bound fires nothing, exactly as an
/// unbound effect index spawns nothing. The shipped library binds 207 slots
/// over the thirteen types. No frame set is authored for a projectile; the
/// slot's `image_registry_id` is always `None`.
#[must_use]
pub fn projectile_library(closure: &crate::mission_runtime::Closure) -> EffectLibrary {
    read_library(closure, Binding::Projectile)
}

/// Which of the two binding families a walk collects.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Binding {
    Effect,
    Projectile,
}

fn read_library(closure: &crate::mission_runtime::Closure, binding: Binding) -> EffectLibrary {
    let mut library = EffectLibrary::default();
    for (name, bytes) in closure {
        let Ok(file) = bwd::parse(bytes) else {
            continue;
        };
        read_resource(name, bytes, &file, binding, &mut library);
    }
    library
}

fn read_resource(
    name: &str,
    bytes: &[u8],
    file: &bwd::BwdFile,
    which: Binding,
    library: &mut EffectLibrary,
) {
    // The placements of this resource, by the key they register under. The
    // original resolves through a global table biased per resource; within one
    // resource that is the same lookup, and every shipped binding resolves here.
    let mut placements: Vec<(i16, Option<u16>, [i32; 3])> = Vec::new();

    for chunk in &file.chunks {
        let Ok(chunk_bytes) = bwd::chunk_bytes(bytes, chunk) else {
            continue;
        };
        let scene = bwd_scene::SceneChunk::new(chunk.offset, chunk_bytes);
        match chunk.tag.as_str() {
            bwd_scene::PLACEMENT_TAG => {
                if let Ok(placement) = bwd_scene::read_placement(scene) {
                    placements.push((
                        placement.authored_instance_key,
                        u16::try_from(placement.geometry_id).ok(),
                        placement.build_scale,
                    ));
                }
            }
            bwd_scene::PROJECTILE_BINDING_TAG if which == Binding::Projectile => {
                let Ok(binding) = bwd_scene::read_projectile_binding(scene) else {
                    library.issues.push(BindingIssue::Unreadable {
                        resource: name.to_owned(),
                        chunk_offset: chunk.offset,
                    });
                    continue;
                };
                let Some((_, geometry_id, build_scale)) = placements
                    .iter()
                    .rev()
                    .find(|(key, _, _)| *key == binding.authored_instance_key)
                else {
                    library.issues.push(BindingIssue::UnresolvedKey {
                        resource: name.to_owned(),
                        chunk_offset: chunk.offset,
                        authored_key: binding.authored_instance_key,
                    });
                    continue;
                };
                if library.slots.len() >= mercs_sim::projectiles::POOL_CAPACITY {
                    library.issues.push(BindingIssue::CapacityExhausted {
                        resource: name.to_owned(),
                        chunk_offset: chunk.offset,
                    });
                    continue;
                }
                // A negative payload indexes nothing; it becomes the first
                // effect, and says so as the effect arm's substitution does.
                let effect_index = usize::try_from(binding.authored_payload).unwrap_or_else(|_| {
                    library.issues.push(BindingIssue::IndexSubstituted {
                        resource: name.to_owned(),
                        chunk_offset: chunk.offset,
                        authored_index: binding.authored_payload,
                    });
                    0
                });
                library.slots.push(EffectSlot {
                    effect_index,
                    geometry_id: *geometry_id,
                    image_registry_id: None,
                    build_scale: *build_scale,
                });
            }
            bwd_scene::EFFECT_BINDING_TAG if which == Binding::Effect => {
                let Ok(binding) = bwd_scene::read_effect_binding(scene) else {
                    library.issues.push(BindingIssue::Unreadable {
                        resource: name.to_owned(),
                        chunk_offset: chunk.offset,
                    });
                    continue;
                };
                let (effect_index, substituted) = binding.effect_index();
                if substituted {
                    library.issues.push(BindingIssue::IndexSubstituted {
                        resource: name.to_owned(),
                        chunk_offset: chunk.offset,
                        authored_index: binding.authored_effect_index,
                    });
                }
                let Some((_, geometry_id, build_scale)) = placements
                    .iter()
                    .rev()
                    .find(|(key, _, _)| *key == binding.authored_instance_key)
                else {
                    library.issues.push(BindingIssue::UnresolvedKey {
                        resource: name.to_owned(),
                        chunk_offset: chunk.offset,
                        authored_key: binding.authored_instance_key,
                    });
                    continue;
                };
                if library.slots.len() >= mercs_sim::effects::POOL_CAPACITY {
                    library.issues.push(BindingIssue::CapacityExhausted {
                        resource: name.to_owned(),
                        chunk_offset: chunk.offset,
                    });
                    continue;
                }
                library.slots.push(EffectSlot {
                    effect_index: usize::try_from(effect_index).unwrap_or_default(),
                    geometry_id: *geometry_id,
                    image_registry_id: binding
                        .image_registry_id()
                        .and_then(|id| u16::try_from(id).ok()),
                    build_scale: *build_scale,
                });
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Runs every row of a table whatever the rows before it did, and fails
    /// once, naming every row that failed (each failing row's own assertion
    /// message is printed above that line).
    fn run_rows(rows: &[(&str, fn())]) {
        let mut failed = Vec::new();
        for &(name, row) in rows {
            if std::panic::catch_unwind(row).is_err() {
                failed.push(name);
            }
        }
        assert!(failed.is_empty(), "rows failed: {failed:?}");
    }

    fn header(tag: &str, len: usize) -> Vec<u8> {
        let mut bytes = vec![0u8; len];
        bytes[..4].copy_from_slice(tag.as_bytes());
        bytes[4..8].copy_from_slice(&(len as u32).to_le_bytes());
        bytes
    }

    fn placement(key: i16, geometry: i16) -> Vec<u8> {
        let mut bytes = header(bwd_scene::PLACEMENT_TAG, bwd_scene::PLACEMENT_CHUNK_LEN);
        bytes[0x08..0x0a].copy_from_slice(&key.to_le_bytes());
        // A unit build scale on every axis, as every shipped placement that is
        // not deliberately scaled authors.
        for axis in 0..3 {
            let at = 0x0e + axis * 4;
            bytes[at..at + 4].copy_from_slice(&1i32.to_le_bytes());
        }
        bytes[0x38..0x3a].copy_from_slice(&geometry.to_le_bytes());
        bytes
    }

    fn binding(key: i16, registry: i16, index: i16) -> Vec<u8> {
        let mut bytes = header(
            bwd_scene::EFFECT_BINDING_TAG,
            bwd_scene::EFFECT_BINDING_CHUNK_LEN,
        );
        bytes[0x08..0x0a].copy_from_slice(&key.to_le_bytes());
        bytes[0x0a..0x0c].copy_from_slice(&registry.to_le_bytes());
        bytes[0x0c..0x0e].copy_from_slice(&index.to_le_bytes());
        bytes
    }

    fn world(chunks: &[Vec<u8>]) -> Vec<u8> {
        let content: Vec<u8> = chunks.concat();
        let mut bytes = b"BWD\0".to_vec();
        bytes.extend_from_slice(&((content.len() + 12) as u32).to_le_bytes());
        let largest = chunks.iter().map(Vec::len).max().unwrap_or_default() as u32;
        bytes.extend_from_slice(&largest.to_le_bytes());
        bytes.extend_from_slice(&content);
        bytes
    }

    fn closure(chunks: &[Vec<u8>]) -> Vec<(String, Vec<u8>)> {
        vec![("LIB".to_owned(), world(chunks))]
    }

    fn a_binding_takes_the_model_of_the_placement_it_names() {
        let library = effect_library(&closure(&[
            placement(0, 8958),
            binding(0, 186, 35),
            placement(1, 8892),
            binding(1, -1, 11),
        ]));
        assert!(library.issues.is_empty(), "{:?}", library.issues);
        assert_eq!(
            library.slots,
            vec![
                EffectSlot {
                    effect_index: 35,
                    geometry_id: Some(8958),
                    image_registry_id: Some(186),
                    build_scale: [1, 1, 1],
                },
                EffectSlot {
                    effect_index: 11,
                    geometry_id: Some(8892),
                    image_registry_id: None,
                    build_scale: [1, 1, 1],
                },
            ]
        );
    }

    fn the_pool_it_binds_can_spawn_only_what_it_names() {
        let library = effect_library(&closure(&[
            placement(0, 100),
            binding(0, -1, 22),
            placement(1, 101),
            binding(1, -1, 22),
        ]));
        assert_eq!(library.slots_for(22), 2);
        assert_eq!(library.slots_for(35), 0);
        assert!(library.unbound_indices().contains(&35));
        assert!(!library.unbound_indices().contains(&22));

        let pool = library.pool();
        assert_eq!(pool.bound_slots(22), 2);
        assert!(pool.can_spawn(22));
        assert!(!pool.can_spawn(35));
    }

    fn a_binding_naming_no_placement_is_reported_and_takes_no_slot() {
        let library = effect_library(&closure(&[placement(0, 100), binding(7, -1, 3)]));
        assert!(library.slots.is_empty());
        assert!(matches!(
            library.issues.as_slice(),
            [BindingIssue::UnresolvedKey {
                authored_key: 7,
                ..
            }]
        ));
    }

    fn an_out_of_range_index_is_substituted_and_reported() {
        let library = effect_library(&closure(&[placement(0, 100), binding(0, -1, 400)]));
        assert_eq!(library.slots.len(), 1);
        assert_eq!(library.slots[0].effect_index, 3, "the missile impact");
        assert!(matches!(
            library.issues.as_slice(),
            [BindingIssue::IndexSubstituted {
                authored_index: 400,
                ..
            }]
        ));
    }

    fn the_slot_counter_runs_across_the_closure_and_stops_at_the_capacity() {
        let mut chunks = Vec::new();
        for key in 0..(mercs_sim::effects::POOL_CAPACITY as i16 + 3) {
            chunks.push(placement(key, 100 + key));
            chunks.push(binding(key, -1, 5));
        }
        let library = effect_library(&closure(&chunks));
        assert_eq!(library.slots.len(), mercs_sim::effects::POOL_CAPACITY);
        assert_eq!(library.slots_for(5), mercs_sim::effects::POOL_CAPACITY);
        assert_eq!(
            library
                .issues
                .iter()
                .filter(|issue| matches!(issue, BindingIssue::CapacityExhausted { .. }))
                .count(),
            3
        );
    }

    fn two_resources_share_one_counter() {
        let first = world(&[placement(0, 100), binding(0, -1, 22)]);
        let second = world(&[placement(0, 200), binding(0, -1, 35)]);
        let library = effect_library(&[("A".to_owned(), first), ("B".to_owned(), second)]);
        assert_eq!(library.slots.len(), 2);
        assert_eq!(library.slots[0].effect_index, 22);
        assert_eq!(library.slots[1].effect_index, 35);
        assert_eq!(library.slots[1].geometry_id, Some(200));
    }

    fn a_closure_with_no_effect_library_binds_nothing() {
        let library = effect_library(&closure(&[placement(0, 100), placement(1, 101)]));
        assert!(library.slots.is_empty());
        assert!(library.issues.is_empty());
        assert_eq!(library.unbound_indices().len(), TABLE_LEN);
        let mut pool = library.pool();
        assert!(!pool.can_spawn(3));
        assert_eq!(
            pool.spawn(3, mercs_sim::movement::Vector3::default(), None),
            mercs_sim::effects::SpawnOutcome::Unbound
        );
    }

    /// **The tests' audit, 2026-12-09: 7 tests folded into one table** of
    /// independent rows (the facts of `effect_library` over a closure). Every row runs whatever an earlier row did, and a
    /// failure names each failing row (its own assertion's message is printed
    /// above).
    #[test]
    fn an_effect_library_binds_as_these_rows_say() {
        run_rows(&[
            (
                "a_binding_takes_the_model_of_the_placement_it_names",
                a_binding_takes_the_model_of_the_placement_it_names,
            ),
            (
                "the_pool_it_binds_can_spawn_only_what_it_names",
                the_pool_it_binds_can_spawn_only_what_it_names,
            ),
            (
                "a_binding_naming_no_placement_is_reported_and_takes_no_slot",
                a_binding_naming_no_placement_is_reported_and_takes_no_slot,
            ),
            (
                "an_out_of_range_index_is_substituted_and_reported",
                an_out_of_range_index_is_substituted_and_reported,
            ),
            (
                "the_slot_counter_runs_across_the_closure_and_stops_at_the_capacity",
                the_slot_counter_runs_across_the_closure_and_stops_at_the_capacity,
            ),
            (
                "two_resources_share_one_counter",
                two_resources_share_one_counter,
            ),
            (
                "a_closure_with_no_effect_library_binds_nothing",
                a_closure_with_no_effect_library_binds_nothing,
            ),
        ]);
    }
}
