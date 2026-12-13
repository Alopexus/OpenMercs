//! Turning a mission's authored records into an instantiated
//! [`mercs_sim::world::World`].
//!
//! This is the layer the target binder defers to. `mission::bind_star_targets`
//! can know a registration's **family** but not its **slot**, because the slot
//! is creation order and creation order is a property of what a mission
//! includes. That is decided here, and nowhere else.
//!
//! The rule it implements is one sentence long — objects take slots in the
//! order they are registered — and everything else in this module is the
//! bookkeeping that makes the rule usable.

use std::collections::BTreeMap;

use mercs_formats::bwd::{self, BwdFile, NavigationMarkerRecord};
use mercs_sim::ai::ActorAllegiance;
use mercs_sim::movement::Vector3;
use mercs_sim::sensors::ContactFlags;
use mercs_sim::world::{
    ActorObject, MARKER_NAME, MarkerObject, NamespaceFull, StaticObject, World,
};
use mercs_sim::{ai::TargetFamily, ai::TargetHandle};

use crate::mission::Registration;

/// The factor a marker's authored radius reaches the runtime with.
///
/// `NAVP` alone applies it. The `NAVO` family carries its radius unscaled, so a
/// shared helper across the two would be wrong for one of them.
pub const MARKER_RADIUS_SCALE: f32 = 100.0;

/// What instantiating produced, alongside the world itself.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct InstantiationReport {
    /// Registrations refused because their namespace was full.
    ///
    /// Reported rather than silently dropped: a mission that overflows a
    /// namespace binds fewer targets than it authored, and an objective
    /// depending on a refused one can never complete.
    pub refused: Vec<NamespaceFull>,
    /// Registrations whose family this bridge cannot place.
    ///
    /// Only the navigation family can be built from its own record. An actor or a
    /// static object arrives already placed by the caller, so this counts entries
    /// that asked for a family with no placement — which after the placement
    /// recovery means none of them, and the counter stays as the check that says so.
    pub unplaced: usize,
}

impl InstantiationReport {
    #[must_use]
    pub fn is_clean(&self) -> bool {
        self.refused.is_empty() && self.unplaced == 0
    }
}

/// Where a registration ended up.
///
/// Keyed the same way `mission::bind_star_targets` keys its registrations, so
/// a caller can replace that function's placeholder handles positionally.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct HandleMap {
    /// Per key, the handles the key's registrations received, in registration
    /// order.
    pub by_key: BTreeMap<String, Vec<TargetHandle>>,
}

impl HandleMap {
    /// The handles a key received.
    #[must_use]
    pub fn get(&self, key: &str) -> &[TargetHandle] {
        self.by_key
            .get(&key.to_ascii_uppercase())
            .map_or(&[], Vec::as_slice)
    }
}

/// Convert one `NAVP` record into a runtime marker.
///
/// Four of the five conversions are the record's own documented ones and the
/// fifth is a rename: the radius is multiplied by a hundred, the flag word is
/// copied **verbatim** with no normalisation, the owner handle and owning group
/// are sign-extended, and a zero slot kind leaves the slot permanently failing
/// the validator's in-use gate rather than being an error here.
///
/// **The position is taken into the scene's frame**, [`marker_position`]:
/// the world and its static contacts are assembled under
/// [`crate::scene::SCENE_BASIS`], which negates `Z`, and a marker read raw
/// stood on the mirror side of the map from the ground it was authored on.
/// A marker record's position in the frame the scene is assembled in.
///
/// Authored positions are in the archive's own frame; the scene converter
/// negates `Z` for every vertex and conjugates every placement transform to
/// match, so a static contact and the ground stand in the negated frame.
/// The markers, and every spawn and navigation point derived from them, were
/// read raw. The first campaign flight found the training mission's whole
/// lance spawned on the empty side of the map: its sixteen markers stand a
/// mean of 176,000 units from the nearest placed body as authored and
/// 11,000 with `Z` mirrored, while the four other scenes measured cannot
/// tell the two apart, which is how it went unseen. Read 2026-09-12.
#[must_use]
pub fn marker_position(record: &NavigationMarkerRecord) -> [f32; 3] {
    let mut position = [
        record.position_x as f32,
        record.position_y as f32,
        record.position_z as f32,
    ];
    if crate::scene::SCENE_BASIS == crate::mesh::Basis::RightHandedNegatedZ {
        position[2] = -position[2];
    }
    position
}

/// A marker record's heading in the same frame: a mirror in `Z` turns a
/// heading `h`, measured from `+Z` towards `+X`, into `180 - h`.
#[must_use]
pub fn marker_heading_degrees(record: &NavigationMarkerRecord) -> f32 {
    let authored = record.scalar_16_16 as f32 / 65_536.0;
    if crate::scene::SCENE_BASIS == crate::mesh::Basis::RightHandedNegatedZ {
        (180.0 - authored).rem_euclid(360.0)
    } else {
        authored
    }
}

/// **A formation slot in the same frame** (wave 5's R14, `RULE` version
/// 64, a placeholder): its `X` negated and its heading `h` turned to
/// `180 - h`, `Z` kept.
///
/// Both builds turn a slot in the archive's frame by its group's marker
/// heading there, `x' = x cos h + z sin h`, `z' = -x sin h + z cos h`, and
/// face the member the slot's own heading
/// ([`mercs_sim::formation::classic_member_placement`], read in both: 16-bit
/// `0x1002A57C` and `0x10031EC9`, 8-bit `0x1001E0E0` and `0x100240B0`).
/// Mirrored in `Z`, that point is the same arithmetic on the marker's
/// converted heading `180 - h` with the slot's `X` negated (the mirror is a
/// reflection and a half-turn), and the member's facing `s` reads `180 - s`
/// as any heading does. From `3383afee` (2026-09-12) to version 64 the
/// marker went into this frame and the slot did not: every member with a
/// slot `X` stood mirrored across its group's facing, `2 |x|` from where
/// both builds put it (137 in 51 scenes; gra3's DL Flashman 1,200 m, outside
/// the wreck's other half it stands in), and faced `s` where both builds'
/// face `180 - s` here (142 in 49 scenes).
#[must_use]
pub fn slot_in_scene_frame(
    slot: mercs_sim::formation::SlotOffset,
) -> mercs_sim::formation::SlotOffset {
    if crate::scene::SCENE_BASIS == crate::mesh::Basis::RightHandedNegatedZ {
        mercs_sim::formation::SlotOffset {
            offset_x: -slot.offset_x,
            offset_z: slot.offset_z,
            heading_degrees: (180.0 - slot.heading_degrees).rem_euclid(360.0),
        }
    } else {
        slot
    }
}

#[must_use]
pub fn marker_from_record(record: &NavigationMarkerRecord) -> MarkerObject {
    let [x, y, z] = marker_position(record);
    MarkerObject {
        position: Vector3 { x, y, z },
        radius: f32::from(record.authored_radius) * MARKER_RADIUS_SCALE,
        flags: ContactFlags(record.authored_flags),
        owner_handle: record.owner_handle as u16,
        owning_group: record.owning_group_index as u32,
        in_use: record.slot_in_use(),
        // Discovery is runtime state: no group has found it at instantiation.
        discovered_by: 0,
        // The name, `0x10072B4C`: `0x15` bytes of the record's `+0x24` with a
        // terminator forced past them. The record's reader has already
        // bounded and terminated it, so this only pads.
        name: marker_name(&record.name),
    }
}

/// The record's name in the marker's fixed field, NUL-padded, and short
/// enough to leave the terminator the loader forces.
fn marker_name(name: &str) -> [u8; MARKER_NAME] {
    let mut out = [0; MARKER_NAME];
    for (slot, byte) in out[..MARKER_NAME - 1].iter_mut().zip(name.bytes()) {
        *slot = byte;
    }
    out
}

/// Read every `NAVP` record of a resource as runtime markers, in chunk order.
///
/// Chunk order is registration order, which is what makes the result directly
/// usable as slot order.
#[must_use]
pub fn markers_from_bwd(bytes: &[u8]) -> Vec<MarkerObject> {
    let Ok(file) = bwd::parse(bytes) else {
        return Vec::new();
    };
    markers_from_file(bytes, &file)
}

/// As [`markers_from_bwd`], for a caller that has already parsed the file.
#[must_use]
pub fn markers_from_file(bytes: &[u8], file: &BwdFile) -> Vec<MarkerObject> {
    bwd::navigation_markers(bytes, file)
        .map(|records| records.iter().map(marker_from_record).collect())
        .unwrap_or_default()
}

/// One registration together with the object it names.
///
/// The **caller** supplies the object, and that is deliberate. A marker is
/// fully recovered from its own `NAVP` record and [`marker_from_record`] builds
/// one; an actor's spawn record has no recovered position, so where an actor
/// stands is the scene's answer rather than this bridge's. Taking the object as
/// a parameter is what keeps this module from inventing one.
#[derive(Debug, Clone, PartialEq)]
pub enum PlacedTarget {
    Marker(MarkerObject),
    /// An actor or static object the caller has placed.
    ///
    /// Accepted since the placement question was answered: an actor's position is
    /// its group's placement composed with its formation slot, which the caller
    /// computes because it is a mission property rather than a record's. See
    /// `docs/behavior/group-placement-and-formations.md`.
    Placed {
        family: TargetFamily,
        position: Vector3,
        /// The contact flag word the object starts with.
        flags: ContactFlags,
        /// The group it belongs to, which the static allegiance query and the
        /// camouflage lookup both reach through.
        group: u32,
        /// The side it is on, from its group's `STAR` record.
        ///
        /// `None` is **not** neutral to the relationship predicates — they treat it
        /// as *not a candidate at all* — so an actor that arrives without one is
        /// invisible to every AI search. A caller that has the group's record should
        /// supply it; one that does not should know what it is giving up.
        allegiance: Option<ActorAllegiance>,
        /// A static object's hit points, `GT +0x18`; zero for an actor, whose
        /// durability is its sections'.
        hit_points: i32,
    },
}

/// Instantiate a world from registrations and the objects they name.
///
/// `entries` are in **registration order**, which becomes slot order. Handles
/// are returned under the same keys `mission::bind_star_targets` uses, so a
/// caller can substitute them for that function's placeholders.
///
/// Markers are built from their own records; actors and statics arrive placed,
/// because where an actor stands is a property of the mission rather than of any
/// record. Nothing here invents a coordinate.
///
/// The fourth return value is **one entry per input entry**, in order, carrying
/// the handle that entry received or `None` where it was refused. That is what
/// lets a caller join a registration to its handle exactly, instead of assuming
/// two walks produced the same order.
pub fn instantiate(
    entries: &[(String, Registration, PlacedTarget)],
) -> (
    World,
    HandleMap,
    InstantiationReport,
    Vec<Option<TargetHandle>>,
) {
    let mut world = World::new();
    let mut map = HandleMap::default();
    let mut report = InstantiationReport::default();
    let mut per_entry = Vec::with_capacity(entries.len());

    for (key, _registration, target) in entries {
        let pushed = match target {
            PlacedTarget::Marker(marker) => world.push_marker(*marker),
            PlacedTarget::Placed {
                family: TargetFamily::Actor,
                position,
                flags,
                group,
                allegiance,
                ..
            } => world.push_actor(ActorObject {
                position: *position,
                flags: *flags,
                group: *group,
                // An allegiance needs the group's `STAR` record, which this bridge
                // does not read — so the caller supplies it. `None` is not neutral
                // to the relationship predicates: they treat it as *not* a
                // candidate, and an actor without one is invisible to every AI
                // search. Defaulting to a side here would be the worse error.
                allegiance: *allegiance,
                group_leader_is_player: false,
                is_player: false,
                chassis_extent: 0.0,
                ai_state: 0,
                working_target: 0,
                heading_degrees: 0.0,
                present: true,
                discovered_by: 0,
            }),
            PlacedTarget::Placed {
                family: TargetFamily::StaticWorldObject,
                position,
                flags,
                allegiance,
                hit_points,
                ..
            } => world.push_static(StaticObject {
                position: *position,
                flags: *flags,
                extent: 0,
                hit_points: *hit_points,
                present: true,
                discovered_by: 0,
                allegiance: *allegiance,
            }),
            PlacedTarget::Placed {
                family: TargetFamily::NavigationMarker,
                ..
            } => {
                // A marker has its own record and is built from it. Asking for one
                // through the placed path means the caller lost the record, which is
                // worth reporting rather than filling in.
                report.unplaced += 1;
                per_entry.push(None);
                continue;
            }
        };
        match pushed {
            Ok(handle) => {
                map.by_key
                    .entry(key.to_ascii_uppercase())
                    .or_default()
                    .push(handle);
                per_entry.push(Some(handle));
            }
            Err(full) => {
                report.refused.push(full);
                per_entry.push(None);
            }
        }
    }

    (world, map, report, per_entry)
}

#[cfg(test)]
mod tests {
    use super::*;
    use mercs_sim::sensors::MARKER_TABLE_CAPACITY;

    /// **A marker carries its authored name.** The readout draws it for a held
    /// nav point, so it has to survive the bridge; the shipped records read
    /// *Nav Alpha*, *Nav Beta* and so on.
    #[test]
    fn a_markers_name_reaches_the_object_padded_and_terminated() {
        let name = marker_name("Nav Alpha");
        assert_eq!(&name[..9], b"Nav Alpha");
        assert!(name[9..].iter().all(|byte| *byte == 0));
        // Longer than the field: the loader's forced terminator survives.
        let long = marker_name("ABCDEFGHIJKLMNOPQRSTUVWXYZ");
        assert_eq!(&long[..20], b"ABCDEFGHIJKLMNOPQRST");
        assert_eq!(long[20], 0);
    }

    fn record(radius: u16, slot_kind: i16) -> NavigationMarkerRecord {
        NavigationMarkerRecord {
            chunk_offset: 0,
            position_x: 100,
            position_y: 200,
            position_z: 300,
            scalar_16_16: 0,
            slot_kind,
            authored_flags: 0x0401,
            owner_handle: 0x0203,
            owning_group_index: 2,
            authored_radius: radius,
            authored_kind_mask: 0x0002,
            name: "NAV1".into(),
            name_unterminated: false,
            unread_tail_all_zero: true,
        }
    }

    fn registration(family: TargetFamily) -> Registration {
        Registration {
            family,
            chunk_offset: 0,
            normalized_kind_mask: 0x0002,
        }
    }

    #[test]
    fn a_marker_record_converts_with_its_radius_scaled_and_its_flags_verbatim() {
        let marker = marker_from_record(&record(7, 1));
        assert_eq!(
            marker.position,
            Vector3 {
                x: 100.0,
                y: 200.0,
                // The authored 300, mirrored into the scene's frame.
                z: -300.0
            }
        );
        assert_eq!(marker.radius, 700.0, "a hundred times the authored value");
        assert_eq!(
            marker.flags,
            ContactFlags(0x0401),
            "copied with no normalisation"
        );
        assert_eq!(marker.owner_handle, 0x0203);
        assert_eq!(marker.owning_group, 2);
        assert!(marker.in_use);
    }

    /// A zero slot kind is carried rather than rejected. It makes the slot fail
    /// the validator's in-use gate for the whole mission, which is a fact about
    /// the data and not a parse error.
    #[test]
    fn a_zero_slot_kind_produces_a_marker_that_never_validates() {
        let marker = marker_from_record(&record(7, 0));
        assert!(!marker.in_use);
    }

    #[test]
    fn slots_are_assigned_in_registration_order() {
        let entries: Vec<_> = (0..3)
            .map(|index| {
                (
                    "SCN1".to_string(),
                    registration(TargetFamily::NavigationMarker),
                    PlacedTarget::Marker(marker_from_record(&record(index + 1, 1))),
                )
            })
            .collect();
        let (world, map, report, _) = instantiate(&entries);
        assert!(report.is_clean());
        assert_eq!(world.markers.len(), 3);
        assert_eq!(
            map.get("SCN1"),
            &[
                TargetHandle::new(TargetFamily::NavigationMarker, 0),
                TargetHandle::new(TargetFamily::NavigationMarker, 1),
                TargetHandle::new(TargetFamily::NavigationMarker, 2),
            ]
        );
        // The slot really does name the object registered at that position.
        assert_eq!(world.markers.get(1).unwrap().radius, 200.0);
    }

    #[test]
    fn keys_are_matched_case_insensitively() {
        let entries = vec![(
            "scn1".to_string(),
            registration(TargetFamily::NavigationMarker),
            PlacedTarget::Marker(marker_from_record(&record(1, 1))),
        )];
        let (_, map, _, _) = instantiate(&entries);
        assert_eq!(map.get("SCN1").len(), 1);
        assert_eq!(map.get("scn1").len(), 1);
    }

    /// A full namespace is reported, not silently dropped: an objective
    /// depending on a refused target can never complete, and a caller needs to
    /// know that before it wonders why.
    #[test]
    fn an_overflowing_namespace_is_reported() {
        let entries: Vec<_> = (0..MARKER_TABLE_CAPACITY + 2)
            .map(|_| {
                (
                    "SCN1".to_string(),
                    registration(TargetFamily::NavigationMarker),
                    PlacedTarget::Marker(marker_from_record(&record(1, 1))),
                )
            })
            .collect();
        let (world, map, report, _) = instantiate(&entries);
        assert_eq!(world.markers.len(), MARKER_TABLE_CAPACITY);
        assert_eq!(map.get("SCN1").len(), MARKER_TABLE_CAPACITY);
        assert_eq!(report.refused.len(), 2);
        assert!(!report.is_clean());
    }

    /// An actor arrives placed, and the caller's coordinate is what it gets.
    #[test]
    fn a_placed_actor_enters_the_world_where_the_caller_put_it() {
        let entries = vec![(
            "SCN1".to_string(),
            registration(TargetFamily::Actor),
            PlacedTarget::Placed {
                family: TargetFamily::Actor,
                position: Vector3 {
                    x: 1_500.0,
                    y: 20.0,
                    z: -900.0,
                },
                flags: ContactFlags(0x0c00),
                group: 3,
                allegiance: None,
                hit_points: 0,
            },
        )];
        let (world, map, report, per_entry) = instantiate(&entries);
        assert_eq!(world.live_count(TargetFamily::Actor), 1);
        assert_eq!(report.unplaced, 0);
        let handle = per_entry[0].expect("the actor should have a handle");
        assert_eq!(map.get("SCN1"), &[handle]);
        assert_eq!(handle.family(), Some(TargetFamily::Actor));
        assert_eq!(
            world.position(handle),
            Some(Vector3 {
                x: 1_500.0,
                y: 20.0,
                z: -900.0
            })
        );
        assert_eq!(world.flags(handle), Some(ContactFlags(0x0c00)));
    }

    /// A marker asked for through the placed path means the caller lost its
    /// record, which is reported rather than filled in — a marker's radius and
    /// flag word come from `NAVP` and cannot be reconstructed from a position.
    #[test]
    fn a_marker_asked_for_as_placed_is_reported_rather_than_invented() {
        let entries = vec![(
            "SCN1".to_string(),
            registration(TargetFamily::NavigationMarker),
            PlacedTarget::Placed {
                family: TargetFamily::NavigationMarker,
                position: Vector3 {
                    x: 0.0,
                    y: 0.0,
                    z: 0.0,
                },
                flags: ContactFlags::NONE,
                group: 0,
                allegiance: None,
                hit_points: 0,
            },
        )];
        let (world, map, report, per_entry) = instantiate(&entries);
        assert_eq!(world.live_count(TargetFamily::NavigationMarker), 0);
        assert_eq!(report.unplaced, 1);
        assert!(map.get("SCN1").is_empty());
        assert_eq!(per_entry, vec![None]);
    }

    /// The per-entry handles align with the input entries, including where one was
    /// refused. That alignment is the whole point of returning them: a caller
    /// joining by position across two separate walks would silently mis-pair.
    #[test]
    fn per_entry_handles_align_with_the_entries_including_refusals() {
        let entries = vec![
            (
                "A".to_string(),
                registration(TargetFamily::NavigationMarker),
                PlacedTarget::Marker(marker_from_record(&record(7, 1))),
            ),
            (
                "B".to_string(),
                registration(TargetFamily::NavigationMarker),
                PlacedTarget::Placed {
                    family: TargetFamily::NavigationMarker,
                    position: Vector3 {
                        x: 0.0,
                        y: 0.0,
                        z: 0.0,
                    },
                    flags: ContactFlags::NONE,
                    group: 0,
                    allegiance: None,
                    hit_points: 0,
                },
            ),
            (
                "C".to_string(),
                registration(TargetFamily::Actor),
                PlacedTarget::Placed {
                    family: TargetFamily::Actor,
                    position: Vector3 {
                        x: 5.0,
                        y: 0.0,
                        z: 5.0,
                    },
                    flags: ContactFlags::NONE,
                    group: 0,
                    allegiance: None,
                    hit_points: 0,
                },
            ),
        ];
        let (_, _, report, per_entry) = instantiate(&entries);
        assert_eq!(per_entry.len(), 3);
        assert!(per_entry[0].is_some());
        assert_eq!(per_entry[1], None, "the refused entry keeps its position");
        assert!(per_entry[2].is_some());
        assert_eq!(report.unplaced, 1);
    }
}
