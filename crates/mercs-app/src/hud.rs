//! The mapping from a `MechState` to what the HUD draws.
//!
//! **It lives here because it is the one place both sides are visible.**
//! [ADR 0006](../../../docs/decisions/0006-in-repository-rendering.md) keeps
//! `mercs-render` from depending on `mercs-sim`, so `HudState` is plain
//! presentation data and somebody has to fill it in. That somebody was two
//! somebodies: the client and the cockpit render test each wrote their own copy,
//! the client's copy left the damage silhouette at a permanent full, and the
//! difference was invisible because each read correct on its own.
//!
//! A quantity two subsystems both convert wants one conversion. This is it.

use crate::input::ActionState;
use mercs_maths::Maths;
use mercs_render::hud::{
    CONTACTS, Contact, HudState, IDENTIFY_MARKS, INCOMING, IdentifyCount, IdentifyMark, Incoming,
    Inspection, Lifecycle, ObjectiveText, Relation, ReticleKind, SHOT_MARKS, SectionState,
    SpeedNeedle, TARGET_NAME, TargetKind, TargetState, WEAPON_NAME, WEAPON_SLOTS, WeaponPhase,
    WeaponState,
};
use mercs_sim::ai::{ActorAllegiance, TargetFamily, TargetHandle};
use mercs_sim::mech::MechState;
use mercs_sim::mission::{self, Status};
use mercs_sim::mission_runtime::{MissionRuntime, ThrottleLatch};
use mercs_sim::movement::{self, Vector3};
use mercs_sim::sensors::ContactFlags;
use mercs_sim::weapons::SlotPhase;

/// What the client knows that the runtime does not, for the original's HUD.
pub struct HudSources<'a> {
    /// The mission scene flown (`tra3scn1`), which says how its things to
    /// identify are marked ([`crate::identify`]). Empty where none is known.
    pub scene: &'a str,
    /// Each placed actor's chassis name, by actor index, for the target
    /// readout; the original prints the object's own name at `+0x126`.
    pub actor_names: &'a [String],
    /// **Who is flying each placed actor**: the spawn record's `+0x4C`, the
    /// actor's `+0x126`, parallel to [`Self::actor_names`]. The readout shows
    /// it for two seconds in place of the name when the actor is inspected;
    /// see [`readout_line`].
    pub actor_pilots: &'a [String],
    /// The player's own chassis, for the Enhanced HUD's lance list.
    pub player_chassis: &'a str,
    /// The placed statics, for a static target's name (`+0x14`) and its
    /// contents (`+0x2A`), matched by handle.
    pub statics: &'a [mercs_assets::mission_runtime::PlacedStatic],
    /// Whether the objectives pane is up (`[0x100B18FC]`, a key toggle).
    pub objectives_shown: bool,
    /// Authored objective descriptions, joined by group ID and record index.
    pub objective_tables: &'a [mercs_formats::mtbl::MissionTable],
    /// The radar's mode: 0 off, 1 small, 2 large, 4 the full-screen map.
    pub radar_mode: u8,
    /// The mode's current range across its pane, from the caller's
    /// `hud_original::RadarZoom` — the zoom keys move it, so it is not a
    /// function of the mode alone.
    pub radar_range: f32,
    /// Each pane's content mode, cycled and toggled by the client's keys.
    pub pane_modes: [u8; mercs_render::hud::PANE_COUNT],
    /// **The tracked actor**, by actor index, while the ending's viewpoint
    /// hold is up (`[0x100A6E54]` under `[0x100A70B4] = 1`); `None`
    /// otherwise. See [`tracking_line`].
    pub tracking: Option<usize>,
    /// **Each group's team**, the `STAR` record's `+0x00`, by group index:
    /// what tells a missile of another team's from one of the player's own
    /// for the incoming-missile warning (see [`incoming`]). Empty where the
    /// caller has none, and then no missile reads as incoming.
    pub group_teams: &'a [Option<u32>],
}

/// Everything the original's HUD draws, read off the runtime.
///
/// The target's screen position is the client's to fill, since only it has
/// the camera; everything else is here. See `docs/behavior/hud.md`.
#[must_use]
pub fn state_from_runtime(
    runtime: &MissionRuntime,
    selected: Option<usize>,
    sources: &HudSources<'_>,
) -> HudState {
    let mech = &runtime.pilots[0].mech;
    let mut state = state_from_mech(mech, selected);
    let falls = runtime.range_falloff == mercs_sim::range_falloff::RangeFalloff::Falls;
    state.weapons = weapon_columns(mech, selected, runtime.mek_join, falls);
    // **Each group's fire mode** under `RULE` 135 (ADR 0267), for the
    // Enhanced HUD's group squares; none under the whole Mech's toggle.
    state.group_fire_by_group = runtime
        .group_keys
        .per_group()
        .then_some(runtime.pilots[0].group_fire_by_group);
    // **Each weapon's groups and the grid cursor's cell** under `RULE` 142
    // (item 29, ADR 0282), for the Enhanced HUD's GROUP column.
    if runtime.group_keys.shared() {
        let mut sets = [0u8; mercs_render::hud::WEAPON_SLOTS];
        for (set, slot) in sets.iter_mut().zip(&mech.slots) {
            *set = slot.groups;
        }
        state.weapon_groups = Some(sets);
        let cursor = mech.grid_cursor;
        state.group_cell = cursor
            .row
            .and_then(|row| u8::try_from(row).ok())
            .map(|row| (row, cursor.column));
    }

    let articulation = mech.torso_articulation();
    state.heading_degrees = mech.heading_degrees;
    state.torso_twist_degrees = articulation.yaw;
    state.pitch_degrees = articulation.pitch;

    // `0x100696CB`: the velocity's magnitude through the display conversion,
    // negated when the signed chassis speed is below zero.
    let kph = movement::classic_displayed_speed(Vector3 {
        x: mech.motion_x.velocity,
        y: mech.motion_y.velocity,
        z: mech.motion_z.velocity,
    });
    state.reverse = mech.reverse_direction && mech.throttle_ramp.current > 0.0;
    state.speed_kph = if state.reverse { -kph } else { kph };
    // Full throttle's command at the chassis's capacity under this world's
    // gravity, through the same conversion: the Enhanced HUD's scale
    // (spa3's pace, R17: the gravity the Mech's capacity is divided by). An
    // active MASC's top is its own (`RULE` 148, the owner: "the max speed
    // indicator on the HUD increase to the MASC limit while it's active").
    state.top_speed_kph = movement::classic_displayed_speed(Vector3 {
        x: 0.0,
        y: 0.0,
        z: mech.top_speed(),
    });
    // `0x10069CE2`: `(y − +0xE00) * 1000 / 65536`, the chassis's own offset
    // unread and taken as the ground under the Mech.
    let ground = runtime
        .support
        .height_at(mech.position.x, mech.position.z, mech.position.y);
    state.altitude_m = (mech.position.y - ground) * 1000.0 / 65536.0;
    // Item 11: the water's share of the dissipation with the rest.
    state.heat_rate = mech.heat.input - mech.heat.dissipation_per_tick * (1.0 + mech.water_cooling);
    state.water_cooling = mech.water_cooling;
    state.heat_sinks_lost = heat_sinks_lost(mech);
    // `0x100698A6`: the word while the MASC is engaged (`RULE` 147).
    state.masc = mech.masc.is_some_and(|masc| masc.engaged);
    state.masc_fitted = mech.masc.is_some();
    // Lost only where it can be (`RULE` 148).
    state.masc_lost = mech.masc.is_none()
        && runtime.masc == mercs_sim::masc::Masc::Online
        && mercs_sim::masc::fitted(&mech.spec.critical_slots);
    state.masc_charge = mech.masc.map_or(0.0, |masc| masc.charge_share());
    state.masc_over = mech.masc.is_some_and(|masc| masc.over_threshold());
    // `0x100695DF`: `AUTOPILOT` while `+0xDF0` is 1 (or 2, which nothing
    // here writes).
    state.autopilot = runtime.pilots[0].autopilot;
    // The draw set by the lifecycle word (`0x1001799E`): every state but 1,
    // 2, 4 and 5 takes the shutdown's.
    state.lifecycle = if mech.destroyed {
        Lifecycle::Dead
    } else {
        match crate::hud_transitions::DrawSet::of(mech.power.state) {
            crate::hud_transitions::DrawSet::Running => Lifecycle::Running,
            crate::hud_transitions::DrawSet::StartUp => Lifecycle::Starting,
            crate::hud_transitions::DrawSet::Shutdown => Lifecycle::Shutdown,
            crate::hud_transitions::DrawSet::Dead => Lifecycle::Dead,
        }
    };

    let target = runtime.hud_target();
    let held = target.and_then(|handle| target_state(runtime, handle, sources));
    state.target = held.map(|(target, _)| target);
    state.inspection = held.map(|(_, inspection)| inspection);
    // The reticle reads the slot the lock reads: the selection, else the
    // group cursor (the original's one cursor, `mech+0xDE0`).
    state.reticle_kind = reticle_kind(
        mech,
        selected.or(mech.group_cursor),
        state.target.as_ref(),
        runtime.pilots[0].missile_lock,
    );
    let lock = runtime.pilots[0].missile_lock;
    // **Under the any-launcher rule (ADR 0051) the lock is drawn whatever is
    // selected**: while it is being earned or held, the reticle is the lock's,
    // as the guided branch draws it; otherwise the selected slot's, as above.
    if runtime.stand_ins().lock_with_any_launcher {
        if lock.locked {
            state.reticle_kind = ReticleKind::GroupLock;
        } else if lock.in_cone {
            state.reticle_kind = ReticleKind::PartialLock;
        }
    }
    state.lock_progress = if lock.locked {
        1.0
    } else if lock.acquiring {
        let dwell = mercs_sim::target_lock::LOCK_DWELL_TICKS as f32;
        (1.0 - lock.dwell_ticks as f32 / dwell).clamp(0.0, 1.0)
    } else {
        0.0
    };
    // The latch shuts the Mech down once held past its gate, counted on the
    // Mech's own clock (`heat::update` takes `MechState::ticks`).
    state.shutdown_in_s = (state.heat_warning == mercs_render::hud::HeatWarning::Imminent)
        .then_some(mech.heat.overheat_since)
        .flatten()
        .map(|since| {
            let due = since + mercs_sim::heat::SHUTDOWN_GATE_TICKS - mech.ticks;
            due.max(0) as f32 / TICKS_PER_SECOND
        });
    // **A net game's radar option** (the match options' `+9`): off, the
    // whole radar is gone, set-up, step, draw and shrink (`0x10016F32` to
    // `0x10017B6A`); single player's record always has it on.
    let radar = radar_runs(runtime);
    if radar {
        state.contacts = contacts(runtime, target, sources.radar_mode == 4);
    }
    state.locked_on = locked_on(runtime);
    state.incoming = incoming(runtime, sources.group_teams);
    if radar {
        state.nav_points = nav_points(runtime, target, sources.radar_mode == 4);
        (state.radar_nav_points, state.radar_nav_target) =
            radar_nav(runtime, target, sources.radar_mode == 4);
    }
    state.radar_mode = if radar { sources.radar_mode } else { 0 };
    state.radar_range = sources.radar_range;
    state.pane_modes = sources.pane_modes;
    state.tracking = sources
        .tracking
        .and_then(|index| tracking_line(runtime, index, sources.actor_names));
    state.objectives = sources
        .objectives_shown
        .then(|| objectives_text(&runtime.mission, runtime.tick, sources.objective_tables));
    state.lance = lance_state(runtime, sources);
    for (into, byte) in state
        .player_chassis
        .iter_mut()
        .zip(sources.player_chassis.bytes())
    {
        *into = byte;
    }
    let identify = if identify_mark_on() {
        identify_groups(runtime, sources.scene, sources.objective_tables)
    } else {
        Identify::default()
    };
    state.objective_rows = objective_rows(&runtime.mission, sources.objective_tables, &identify);
    state.identify_marks = identify.marks;
    state.identify_held = target.and_then(|handle| {
        identify
            .marks
            .iter()
            .flatten()
            .find(|mark| mark.id == handle.0)
            .copied()
    });
    state.mission_seconds = mission::mission_seconds(runtime.tick);
    state.deadline_seconds = runtime
        .mission
        .player_star()
        .map(|star| runtime.mission.spec.stars[star].deadline_seconds)
        .filter(|&deadline| deadline > 0);
    // The message bar's two lines, straight off the runtime's own slots.
    for (slot, line) in runtime.message_bar.lines().iter().enumerate() {
        if let Some(text) = line {
            state.messages.set(slot, text);
        }
    }
    state
}

/// The two weapon columns as `0x10016803` fills them from the slots'
/// locations, zero-based over head, left torso, centre torso, right torso,
/// left arm, right arm, left leg, right leg: locations 5, 3 and 7 take the
/// first column (elements 3 to 9) in slot order, 4, 1 and 6 the second
/// (10 to 16), and 2 and 0 alternate between what is left, each column
/// spilling into the other's free part when it fills.
///
/// **The slot's location is its join's** (`RULE` version 98,
/// `mercs_sim::mek_join`), as the original's slot holds it: a leg weapon
/// there is its side torso, which is in the leg's own column, and each of
/// the archive's weapons whose code sits in two locations pairs a torso
/// with the arm on its side, in one column too, so no shipped weapon
/// changes column between the joins.
///
/// **A recycle is counted on the Mech's own clock** (`MechState::ticks`),
/// the one `weapons::update_slot` stamps `recycle_started` on, not the
/// match's tick: a net game's regeneration seats the pilot again from his
/// first pass's copy, so his Mech's clock starts again near nought while
/// the match's goes on, and against the match's tick every recycle after a
/// respawn read 0.0 (the owner's checklist 9, block 14). In single player
/// the two are equal at every step, both started at nought and both
/// stepped once a tick.
fn weapon_columns(
    mech: &MechState,
    selected: Option<usize>,
    join: mercs_sim::mek_join::MekJoin,
    falls: bool,
) -> [WeaponState; WEAPON_SLOTS] {
    let now = mech.ticks;
    const FIRST: [u8; 3] = [5, 3, 7];
    const SECOND: [u8; 3] = [4, 1, 6];
    let mut columns = [WeaponState::default(); WEAPON_SLOTS];
    let mut assigned: [Option<usize>; WEAPON_SLOTS] = [None; WEAPON_SLOTS];
    let location = |slot: usize| mech.slots[slot].mount.location_under(join).unwrap_or(2);
    let second_count = (0..mech.slots.len())
        .filter(|&slot| SECOND.contains(&location(slot)))
        .count();
    // The first column's cursor starts at its head; on filling, it
    // continues after the second column's own occupants.
    let mut first = 0;
    let mut second = 7;
    for slot in 0..mech.slots.len() {
        if FIRST.contains(&location(slot)) {
            assigned[first.min(WEAPON_SLOTS - 1)] = Some(slot);
            first += 1;
            if first == 7 {
                first = 7 + second_count;
            }
        }
    }
    for slot in 0..mech.slots.len() {
        if SECOND.contains(&location(slot)) {
            assigned[second.min(WEAPON_SLOTS - 1)] = Some(slot);
            second += 1;
            if second > 13 {
                second = first;
            }
        }
    }
    let mut toggle = true;
    for slot in 0..mech.slots.len() {
        if FIRST.contains(&location(slot)) || SECOND.contains(&location(slot)) {
            continue;
        }
        let place = if toggle && second > first {
            if second == 14 {
                let at = first;
                first += 1;
                at
            } else {
                let at = second;
                second += 1;
                at
            }
        } else if first == 7 {
            let at = second;
            second += 1;
            at
        } else {
            let at = first;
            first += 1;
            at
        };
        toggle = !toggle;
        if place < WEAPON_SLOTS && assigned[place].is_none() {
            assigned[place] = Some(slot);
        }
    }
    for (element, slot) in assigned.iter().enumerate() {
        let Some(slot) = *slot else {
            continue;
        };
        let weapon = &mech.slots[slot];
        let phase = if weapon.destroyed {
            WeaponPhase::Absent
        } else {
            match weapon.phase {
                SlotPhase::Ready => WeaponPhase::Ready,
                SlotPhase::Firing => WeaponPhase::Firing,
                SlotPhase::Recycling => WeaponPhase::Recycling,
            }
        };
        let class = &weapon.mount.class;
        // The recycle's held phase runs from `recycle_started` for the
        // class's `recycle_ticks`.
        let (recycle_left_s, recycle_spent) = if weapon.phase == SlotPhase::Recycling {
            let spent = (now - weapon.recycle_started).max(0) as f32;
            let length = class.recycle_ticks.max(1) as f32;
            (
                (length - spent).max(0.0) / TICKS_PER_SECOND,
                (spent / length).clamp(0.0, 1.0),
            )
        } else {
            (0.0, 0.0)
        };
        columns[element] = WeaponState {
            present: true,
            ready: weapon.phase == SlotPhase::Ready && !weapon.destroyed,
            selected: selected == Some(slot),
            rounds: rounds_for(mech, weapon),
            name: weapon
                .mount
                .catalog_index
                .and_then(mercs_sim::weapon_catalog::entry_at)
                .map_or([0; WEAPON_NAME], |record| name_bytes(record.name)),
            group: weapon.mount.group,
            phase,
            slot: u8::try_from(slot).unwrap_or(u8::MAX),
            band_m: [
                class.minimum_range_units / UNITS_PER_METRE,
                class.maximum_range_units / UNITS_PER_METRE,
            ],
            nothing_m: if falls {
                mercs_sim::range_falloff::nothing_past(class.maximum_range_units)
                    .min(class.range_units())
                    / UNITS_PER_METRE
            } else {
                0.0
            },
            recycle_left_s,
            recycle_spent,
            destroyed: weapon.destroyed,
        };
    }
    columns
}

/// **Element 20's line** for the tracked actor (`0x10068F04`): its name
/// from the actor's `+0x110` — the same label the target readout draws —
/// `(dead)` when its flags carry `6`, and its relation for the colour.
#[must_use]
pub fn tracking_line(
    runtime: &MissionRuntime,
    index: usize,
    names: &[String],
) -> Option<mercs_render::hud::TrackingLine> {
    let handle = runtime.actor_handles.get(index).copied().flatten()?;
    let actor = runtime.world.actors.get(i32::from(handle.slot()))?;
    let mut name = [0; mercs_render::hud::TARGET_NAME];
    let label = names.get(index).map_or("", String::as_str);
    for (slot, byte) in name.iter_mut().zip(label.bytes()) {
        *slot = byte;
    }
    Some(mercs_render::hud::TrackingLine {
        name,
        dead: actor.flags.intersects(ContactFlags::ACTOR_LIFECYCLE_REJECT),
        // As the app's pilot, 0, sees it (phase 2's D1).
        relation: relation_of(runtime.relation_to(0, handle.slot())),
    })
}

/// **The viewpoint walk's next actor** (`0x1002351E(1, 0)`): the next index,
/// wrapping to the first, and on past any actor whose flags carry `0x4800` —
/// excluded from the local player, or a multiplayer slot — as the stepper
/// recurses (`0x100235C1`). An actor with no world record is passed over too.
/// Bounded at one lap, where the original would recurse for ever over a
/// table of nothing else; `None` for an empty table.
#[must_use]
pub fn next_viewpoint(flags: &[Option<ContactFlags>], from: usize) -> Option<usize> {
    let count = flags.len();
    if count == 0 {
        return None;
    }
    let skip = ContactFlags::LOCAL_PLAYER_EXCLUDED.union(ContactFlags::ACTOR_MULTIPLAYER_SLOT);
    let mut index = from;
    for _ in 0..count {
        index = (index + 1) % count;
        if flags[index].is_some_and(|flags| !flags.intersects(skip)) {
            return Some(index);
        }
    }
    Some(index)
}

/// The relation the original draws an actor in (`0x1002A7C1`).
fn relation_of(allegiance: Option<ActorAllegiance>) -> Relation {
    match allegiance {
        Some(ActorAllegiance::PlayerAligned) => Relation::Friendly,
        Some(ActorAllegiance::Neutral) => Relation::Neutral,
        _ => Relation::Enemy,
    }
}

/// The player's target as the readout, the box and the pane draw it, with
/// its screen position left for the client; and what inspecting it has
/// found, for the Enhanced cockpit's scratchpad.
fn target_state(
    runtime: &MissionRuntime,
    handle: TargetHandle,
    sources: &HudSources<'_>,
) -> Option<(TargetState, Inspection)> {
    let position = runtime.world.position(handle)?;
    let slot = handle.slot();
    // **The family first.** The handle is one field in the original and the
    // nav-point keys put a *marker* in it, so reading the actor table by slot
    // whatever the family names would describe an unrelated Mech.
    let family = handle.family()?;
    let kind = match family {
        TargetFamily::Actor => TargetKind::Actor,
        TargetFamily::StaticWorldObject => TargetKind::Static,
        TargetFamily::NavigationMarker => TargetKind::NavPoint,
    };
    let object = (family == TargetFamily::Actor)
        .then(|| runtime.world.actors.get(i32::from(slot)))
        .flatten();
    // A static object's side is its own, `0x1002A7DC`, and so is its wreck.
    let installation = (family == TargetFamily::StaticWorldObject)
        .then(|| runtime.world.statics.get(i32::from(slot)))
        .flatten();
    // An actor as the app's pilot, 0, sees it (phase 2's D1).
    let relation = relation_of(
        object
            .and_then(|_| runtime.relation_to(0, slot))
            .or_else(|| installation.and_then(|object| object.allegiance)),
    );
    let destroyed = object.is_some_and(|actor| {
        actor
            .flags
            .intersects(ContactFlags::DESTRUCTION_A | ContactFlags::DESTRUCTION_B)
    }) || installation
        .is_some_and(|object| object.flags.contains(ContactFlags::DESTRUCTION_B));
    let actor_index = runtime
        .actor_handles
        .iter()
        .position(|candidate| *candidate == Some(handle));
    let text = |table: &[String]| actor_index.and_then(|index| table.get(index)).cloned();
    let placed = || {
        sources
            .statics
            .iter()
            .find(|placed| placed.handle == handle)
    };
    let labels = ReadoutLabels {
        name: match family {
            TargetFamily::Actor => text(sources.actor_names),
            TargetFamily::StaticWorldObject => placed().map(|placed| placed.name.clone()),
            TargetFamily::NavigationMarker => None,
        },
        contents: match family {
            TargetFamily::Actor => text(sources.actor_pilots),
            TargetFamily::StaticWorldObject => placed().map(|placed| placed.contents.clone()),
            TargetFamily::NavigationMarker => None,
        },
    };
    let swap = runtime.pilots[0]
        .inspection_readout
        .filter(|swap| swap.shows(handle, runtime.tick));
    let name = readout_line(&runtime.world, handle, &labels, swap);
    // Nothing that draws has what an inspection finds before there was one.
    let identified = runtime
        .world
        .flags(handle)
        .is_some_and(|flags| flags.contains(ContactFlags::IDENTIFIED));
    let mut contents = [0; TARGET_NAME];
    let authored = labels
        .contents
        .as_deref()
        .filter(|_| identified)
        .map_or("", str::trim);
    for (into, byte) in contents.iter_mut().zip(authored.bytes()) {
        *into = byte;
    }
    let inspection = Inspection {
        name: readout_line(&runtime.world, handle, &labels, None),
        contents,
        out_of_range: swap.is_some_and(|swap| swap.out_of_range),
    };
    // An AI actor's, or in a net game another pilot's
    // (`MissionRuntime::others_mech`; ADR 0120: on a MercNet map the others
    // are pilots, and the pane had no damage to show).
    let sections = actor_index.and_then(|index| {
        runtime
            .others_mech(index)
            .map(|mech| std::array::from_fn(|section| section_of(mech, section)))
    });
    let me = runtime.pilots[0].mech.position;
    let distance = ((position.x - me.x).squared()
        + (position.y - me.y).squared()
        + (position.z - me.z).squared())
    .sqrt();
    let target = TargetState {
        relation,
        kind,
        name,
        distance_units: distance,
        screen: None,
        sections,
        destroyed,
        // The `0x20` bit on whichever family the handle names; for a marker
        // it is *reached*, and the target pane draws a different shape by it.
        identified,
    };
    Some((target, inspection))
}

/// A target's two authored strings, as the client has them: the name line
/// and the contents an inspection shows.
struct ReadoutLabels {
    name: Option<String>,
    contents: Option<String>,
}

/// `0x100A0588`, `0x100A05A0` and `0x100A0574`: what the readout draws for a
/// static, an actor or a nav point whose own name is empty.
/// Ticks a second, from the simulation's step, for a recycle's seconds.
const TICKS_PER_SECOND: f32 = 1_000_000.0 / crate::SIMULATION_STEP_MICROSECONDS as f32;
use mercs_sim::audio::UNITS_PER_METRE;

const EMPTY_STATIC_NAME: &str = "Installation";
const EMPTY_ACTOR_NAME: &str = "Mech";
const EMPTY_MARKER_NAME: &str = "Nav Point";

/// **The one line of text the target readout draws**, `0x10065990`.
///
/// The readout's text is a single buffer (`+0x10`, written by one `strncpy`
/// at `0x10014991`), so every arm below *replaces* it and the last write is
/// what shows, above the range line:
///
/// ```text
/// if the held target is not the one last drawn:  [0x100B18B0] = 0
/// if [0x100B18C8] == 2:   swap for 362 ticks: "Out of range"
/// elif [0x100B18C8]:      swap for 362 ticks: marker +0x1A | static +0x2A
///                         | actor +0x126, or "Contents unknown" when empty
/// if no swap is running:
///     concealed (+0x100 without +0x20)          -> "Unknown"
///     nav point  +0x04  or "Nav Point"
///     static     +0x14  or "Installation"
///     actor      +0x110 or "Mech"
/// ```
///
/// So **a static is named by its own record**, which this project drew as
/// `MECH` until 2026-09-18 because every non-marker family went through the
/// actor's arm; and **an actor's pilot is not a standing second line** — it
/// is what inspecting the actor shows, for two seconds, in place of its name.
/// The swap is [`mercs_sim::mission_runtime::InspectionReadout`]; the
/// runtime clears it when the held target changes.
///
/// Every string is drawn **as authored**: the loader copies each with
/// `strncpy` (`0x100733EB`, `0x10072B4C`) and nothing between there and the
/// draw changes its case.
fn readout_line(
    world: &mercs_sim::world::World,
    handle: TargetHandle,
    labels: &ReadoutLabels,
    swap: Option<mercs_sim::mission_runtime::InspectionReadout>,
) -> [u8; TARGET_NAME] {
    let authored = |text: &Option<String>| {
        text.as_deref()
            .map(str::trim)
            .filter(|text| !text.is_empty())
            .map(str::to_owned)
    };
    let text: String = if let Some(swap) = swap {
        if swap.out_of_range {
            "Out of range".to_owned()
        } else {
            authored(&labels.contents).unwrap_or_else(|| "Contents unknown".to_owned())
        }
    } else if world.flags(handle).is_some_and(|flags| {
        flags.contains(ContactFlags::IDENTITY_CONCEALED)
            && !flags.contains(ContactFlags::IDENTIFIED)
    }) {
        "Unknown".to_owned()
    } else {
        match handle.family() {
            Some(TargetFamily::NavigationMarker) => world
                .markers
                .get(i32::from(handle.slot()))
                .map(|marker| {
                    let end = marker.name.iter().position(|&byte| byte == 0);
                    String::from_utf8_lossy(&marker.name[..end.unwrap_or(marker.name.len())])
                        .into_owned()
                })
                .filter(|name| !name.trim().is_empty())
                .unwrap_or_else(|| EMPTY_MARKER_NAME.to_owned()),
            Some(TargetFamily::StaticWorldObject) => {
                authored(&labels.name).unwrap_or_else(|| EMPTY_STATIC_NAME.to_owned())
            }
            Some(TargetFamily::Actor) | None => {
                authored(&labels.name).unwrap_or_else(|| EMPTY_ACTOR_NAME.to_owned())
            }
        }
    };
    let mut line = [0; TARGET_NAME];
    for (into, byte) in line.iter_mut().zip(text.bytes()) {
        *into = byte;
    }
    line
}

/// `0x100333E1`: the reticle's shape from the selected slot and the target.
fn reticle_kind(
    mech: &MechState,
    selected: Option<usize>,
    target: Option<&TargetState>,
    lock: mercs_sim::target_lock::TargetLock,
) -> ReticleKind {
    let Some(slot) = selected.and_then(|index| mech.slots.get(index)) else {
        return ReticleKind::Plain;
    };
    if slot.phase != SlotPhase::Ready || slot.destroyed {
        return ReticleKind::Inoperative;
    }
    // **A guided weapon draws the lock, not the band.** The recovered branch
    // reads the Mech's `+0xE40`: `RCLGLOC` with `0x80`, `RCLPLOC` with
    // `0x8000`, else `RCLNOLK` — and those three bits are three different
    // quantities rather than degrees of one, so `RCLPLOC` is an aim on the
    // target with the dwell still to run. See `mercs_sim::target_lock` and
    // `docs/behavior/weapons-and-projectiles.md`, *The lock's lifecycle*.
    if slot.mount.class.guided {
        return if lock.locked {
            ReticleKind::GroupLock
        } else if lock.in_cone {
            ReticleKind::PartialLock
        } else {
            ReticleKind::NoLock
        };
    }
    // A direct-fire class shows its band instead. The class-3 pair the
    // reading also names is left as it was: it is a different branch of the
    // same dispatch and nothing here has moved it.
    let in_band = target.is_some_and(|target| {
        !target.destroyed && slot.mount.class.offers_at(target.distance_units)
    });
    if in_band {
        ReticleKind::Target
    } else {
        ReticleKind::Plain
    }
}

/// **Whether the radar runs at all**: in single player always, and in a net
/// game only with the match's radar option (`+9`, `0x10016F32` to
/// `0x10017B6A`; `mercs_sim::match_options::MatchOptions::radar`).
#[must_use]
pub fn radar_runs(runtime: &MissionRuntime) -> bool {
    !runtime.world.multiplayer || runtime.match_options.radar
}

/// The radar's contacts: every live AI actor, every other live pilot in a
/// net game (phase 2's D6) and every eligible static object, in the player's
/// own frame — or, for the map, in the world's, north up. Pilot 0's radar,
/// the app's view.
///
/// **The frame is the radar camera's.** The original projects every
/// contact through the plan's own view (`0x1004CA17`), the same camera
/// that renders the world into the pane, so a blip lands exactly on the
/// body it marks. The plan's right is the camera's right, which is the
/// pilot's right: `(−fz, 0, fx)` for a forward `(fx, 0, fz)`, the vector
/// the movement kernel's strafe table names the pilot's right and the
/// renderer's `view_convention` test pins as world `−X` when facing `+Z`.
/// An earlier build took `(fz, 0, −fx)`, the pilot's *left*, and drew
/// every blip mirrored against the world under it.
#[must_use]
pub fn contacts(
    runtime: &MissionRuntime,
    target: Option<TargetHandle>,
    north_up: bool,
) -> [Option<Contact>; CONTACTS] {
    let mut contacts = [None; CONTACTS];
    let me = runtime.pilots[0].mech.position;
    let basis = runtime.pilots[0].mech.forward();
    let forward = if north_up {
        Vector3 {
            x: 0.0,
            y: 0.0,
            z: 1.0,
        }
    } else {
        Vector3 {
            x: basis.x,
            y: 0.0,
            z: basis.z,
        }
    };
    // The heading the radar's up stands for: north's on the map.
    let up_heading = if north_up {
        0.0
    } else {
        runtime.pilots[0].mech.heading_degrees
    };
    let mut next = 0;
    // **Every actor but the local one** (the team radar `0x1004FF5A`): the AI
    // actors, then every other pilot (phase 2's D6), each by the same flags
    // and drawn by the relation pilot 0 sees. Single player has no other
    // pilot, and a MercNet map no AI actor.
    let others = runtime
        .pilots
        .iter()
        .skip(1)
        .map(|pilot| (&pilot.mech, pilot.actor_index));
    let actors = runtime
        .ai
        .iter()
        .map(|actor| (&actor.mech, Some(actor.actor_index)))
        .chain(others);
    for (mech, actor_index) in actors {
        if next == CONTACTS {
            break;
        }
        let Some(handle) =
            actor_index.and_then(|index| runtime.actor_handles.get(index).copied().flatten())
        else {
            continue;
        };
        let object = runtime.world.actors.get(i32::from(handle.slot()));
        // **The pass's actor loop** (`0x1004FF76`–`0x1004FFE0`): a contact
        // whose flags carry `0x1400` and none of `0x0800`, `0x4000` or
        // `0x0016` — so not excluded, not a multiplayer slot, not destroyed
        // and not dormant. Every shipped spawn authors `0x0400`; the nineteen
        // that author `0x0C00` are never drawn.
        if mech.destroyed
            || object.is_none_or(|object| {
                !object
                    .flags
                    .intersects(ContactFlags::LOCAL_PLAYER_VISIBILITY_BYPASS)
                    || object.flags.intersects(ContactFlags(0x4816))
            })
        {
            continue;
        }
        let dx = mech.position.x - me.x;
        let dz = mech.position.z - me.z;
        // Into the camera's frame: a contact dead ahead has `north`
        // positive and `east` zero, one on the pilot's right `east`
        // positive.
        let (east, north) = radar_frame(forward, dx, dz);
        // Headings rise to the pilot's left, so a contact turned further left
        // than the radar's up turns its mark anticlockwise.
        contacts[next] = Some(Contact {
            east,
            north,
            // As the app's pilot, 0, sees it (phase 2's D1).
            relation: relation_of(object.and_then(|_| runtime.relation_to(0, handle.slot()))),
            is_target: target == Some(handle),
            kind: TargetKind::Actor,
            facing_degrees: Some(up_heading - mech.heading_degrees),
            id: handle.0,
        });
        next += 1;
    }
    // **Then the static objects**, the pass's second loop (`0x10050041`):
    // one whose flags carry `0x1400` and none of `0x001E` — not destroyed,
    // not dormant — is drawn where its node stands, by its own side. The
    // eligibility is authored (`GT +0x1C`), so a building that authors none
    // is not on the radar; `tra2scn1`'s parked fighters author `0x0400`.
    for slot in 0..runtime.world.statics.len() {
        if next == CONTACTS {
            break;
        }
        let (Ok(slot), Ok(index)) = (u8::try_from(slot), i32::try_from(slot)) else {
            break;
        };
        let Some(object) = runtime.world.statics.get(index) else {
            continue;
        };
        if !object
            .flags
            .intersects(ContactFlags::LOCAL_PLAYER_VISIBILITY_BYPASS)
            || object.flags.intersects(ContactFlags(0x001E))
        {
            continue;
        }
        let handle = TargetHandle::new(TargetFamily::StaticWorldObject, slot);
        let (east, north) =
            radar_frame(forward, object.position.x - me.x, object.position.z - me.z);
        contacts[next] = Some(Contact {
            east,
            north,
            relation: relation_of(object.allegiance),
            is_target: target == Some(handle),
            kind: TargetKind::Static,
            facing_degrees: None,
            id: handle.0,
        });
        next += 1;
    }
    contacts
}

/// Player-visible mission descriptions and their live status. AI groups and
/// the current work-record index are not player-facing objectives.
#[must_use]
pub fn objectives_text(
    mission: &mission::MissionState,
    tick: i32,
    tables: &[mercs_formats::mtbl::MissionTable],
) -> ObjectiveText {
    let mut text = ObjectiveText::default();
    let Some(star) = mission.player_star() else {
        text.push("Mission objectives unavailable");
        return text;
    };
    let spec = &mission.spec.stars[star];
    let table = tables
        .iter()
        .find(|table| table.group_index == spec.group_index);
    let label = |status| match status {
        Status::Pending => "Not started",
        Status::Active => "In progress",
        Status::Succeeded => "Complete",
        Status::Failed => "Failed",
        Status::TimedOut => "Out of time",
    };
    text.push(&format!("Primary: {}", label(mission.stars[star].status)));
    for (index, state) in mission.objectives[star].iter().enumerate() {
        if !state.visible {
            continue;
        }
        let Some(record) = table.and_then(|table| table.records.get(index)) else {
            continue;
        };
        // Proofread for display (tester feedback item 18).
        let description = mercs_formats::proofread::objective(record.description.trim());
        if description.is_empty() {
            continue;
        }
        let optional = if spec.objectives[index].requirement == mission::Requirement::Optional {
            " (optional)"
        } else {
            ""
        };
        text.push(&format!("{description}{optional}: {}", label(state.status)));
    }
    if table.is_none() {
        text.push("Objective descriptions unavailable");
    }
    let elapsed = mission::mission_seconds(tick);
    let clock = |seconds: i32| format!("{:02}:{:02}", seconds / 60, seconds.rem_euclid(60));
    let deadline = spec.deadline_seconds;
    if deadline > 0 {
        text.push(&format!(
            "Time Remaining: {}",
            clock((deadline - elapsed).max(0))
        ));
    } else {
        text.push(&format!("Elapsed Time: {}", clock(elapsed)));
    }
    text
}

/// **The player's nav points, for the Enhanced HUD**: the markers in use
/// that the player's group owns, the ownership the targeting's marker gate
/// applies (`mercs_sim::sensors::validate_marker_contact`), each in the
/// radar's frame as [`contacts`] places its contacts, named, reached by the
/// marker's `0x20`, and whether it is the target.
fn nav_points(
    runtime: &MissionRuntime,
    target: Option<TargetHandle>,
    north_up: bool,
) -> [Option<mercs_render::hud::NavMark>; mercs_render::hud::NAV_POINTS] {
    let mut marks = [None; mercs_render::hud::NAV_POINTS];
    let me = runtime.pilots[0].mech.position;
    let basis = runtime.pilots[0].mech.forward();
    let forward = if north_up {
        Vector3 {
            x: 0.0,
            y: 0.0,
            z: 1.0,
        }
    } else {
        Vector3 {
            x: basis.x,
            y: 0.0,
            z: basis.z,
        }
    };
    let owned = (0..runtime.world.markers.len()).filter_map(|slot| {
        let marker = runtime.world.markers.get(i32::try_from(slot).ok()?)?;
        (marker.in_use && marker.owning_group == u32::from(runtime.pilots[0].group))
            .then_some((slot, marker))
    });
    for (mark, (slot, marker)) in marks.iter_mut().zip(owned) {
        let (east, north) =
            radar_frame(forward, marker.position.x - me.x, marker.position.z - me.z);
        let handle = u8::try_from(slot)
            .ok()
            .map(|slot| TargetHandle::new(TargetFamily::NavigationMarker, slot));
        *mark = Some(mercs_render::hud::NavMark {
            east,
            north,
            name: marker.name,
            reached: marker.flags.intersects(ContactFlags(0x20)),
            is_target: handle.is_some() && target == handle,
        });
    }
    marks
}

/// **The nav points the recovered radar draws** (`0x100504B4`), and the
/// held one its target draw marks (`0x10050131`), in the radar's frame as
/// [`contacts`] places its contacts. See [`radar_nav_in`].
fn radar_nav(
    runtime: &MissionRuntime,
    target: Option<TargetHandle>,
    north_up: bool,
) -> (
    [Option<mercs_render::hud::RadarNav>; mercs_render::hud::RADAR_NAV_POINTS],
    Option<mercs_render::hud::RadarNav>,
) {
    let basis = runtime.pilots[0].mech.forward();
    let forward = if north_up {
        Vector3 {
            x: 0.0,
            y: 0.0,
            z: 1.0,
        }
    } else {
        Vector3 {
            x: basis.x,
            y: 0.0,
            z: basis.z,
        }
    };
    radar_nav_in(
        &runtime.world,
        u32::from(runtime.pilots[0].group),
        runtime.pilots[0].mech.position,
        forward,
        target,
    )
}

/// [`radar_nav`] over a world, for the player's `group`, standing at `me`
/// with the radar's up along `forward`.
///
/// **The marker loop** (`0x100504B4`, which the radar's overlay calls before
/// anything else, in every mode, the map's too) walks the marker table to
/// its live count and keeps a marker whose group (`+0xC`) is the local
/// player's (`[0x10090698]`), which is in use (`+0`), and whose flag word
/// (`+0x24`) has **bit 0 clear**: an actor's temporary marker (a patrol's
/// return point, which `0x1000A68E` plants) is not drawn, though the player's group may
/// own it. **The target draw's marker arm** (`0x10050131`) takes the held
/// marker as the targeting record has it, with no test of group or bit.
/// Both say *reached* by the flag word's `0x20` (`0x100500F1`; its second
/// test ORs a set bit in and never fails).
fn radar_nav_in(
    world: &mercs_sim::world::World,
    group: u32,
    me: Vector3,
    forward: Vector3,
    target: Option<TargetHandle>,
) -> (
    [Option<mercs_render::hud::RadarNav>; mercs_render::hud::RADAR_NAV_POINTS],
    Option<mercs_render::hud::RadarNav>,
) {
    use mercs_render::hud::{RADAR_NAV_POINTS, RadarNav};
    let place = |marker: &mercs_sim::world::MarkerObject| {
        let (east, north) =
            radar_frame(forward, marker.position.x - me.x, marker.position.z - me.z);
        RadarNav {
            east,
            north,
            reached: marker.flags.intersects(ContactFlags(0x20)),
        }
    };
    let mut points = [None; RADAR_NAV_POINTS];
    let drawn = (0..world.markers.len()).filter_map(|slot| {
        let marker = world.markers.get(i32::try_from(slot).ok()?)?;
        (marker.in_use
            && marker.owning_group == group
            && !marker.flags.intersects(ContactFlags(0x1)))
        .then_some(marker)
    });
    for (point, marker) in points.iter_mut().zip(drawn) {
        *point = Some(place(marker));
    }
    let held = target
        .filter(|handle| handle.family() == Some(TargetFamily::NavigationMarker))
        .and_then(|handle| world.markers.get(i32::from(handle.slot())))
        .map(place);
    (points, held)
}

/// **The lancemates, for the Enhanced HUD**: the player group's actors in
/// formation slots 1 to 4 (the menu's Points 2 to 5), each with its
/// chassis and pilot as the client knows them, its health, and its order
/// as the Command Computer records it.
fn lance_state(
    runtime: &MissionRuntime,
    sources: &HudSources<'_>,
) -> [Option<mercs_render::hud::Lancemate>; mercs_render::hud::LANCEMATES] {
    use mercs_render::hud::{LANCE_NAME, LanceOrder, Lancemate, SECTIONS};
    use mercs_sim::command_computer::{LEADER_SLOT, ORDERS, point_number};
    let bytes = |text: &str| {
        let mut out = [0u8; LANCE_NAME];
        for (into, byte) in out.iter_mut().zip(text.bytes()) {
            *into = byte;
        }
        out
    };
    let mut lance = [None; mercs_render::hud::LANCEMATES];
    for (place, slot) in (1..=LEADER_SLOT).enumerate() {
        let point = runtime.lance_point(slot);
        let Some(actor) = runtime
            .ai
            .iter()
            .find(|ai| ai.group == runtime.pilots[0].group && ai.formation_slot == slot)
        else {
            continue;
        };
        let health = (0..SECTIONS)
            .map(|index| {
                let section = section(&actor.mech, index);
                if section.destroyed {
                    0.0
                } else {
                    (section.armour + section.internal) / 2.0
                }
            })
            .sum::<f32>()
            / SECTIONS as f32;
        let order = match point.command {
            c if c == ORDERS[1].label => LanceOrder::Attack,
            c if c == ORDERS[2].label => LanceOrder::Formation,
            c if c == ORDERS[3].label => LanceOrder::Defend,
            c if c == ORDERS[4].label => LanceOrder::Disengage,
            c if c == ORDERS[5].label => LanceOrder::Shutdown,
            _ => LanceOrder::None,
        };
        let name = |names: &[String]| {
            names
                .get(actor.actor_index)
                .map_or([0; LANCE_NAME], |n| bytes(n))
        };
        if let Some(entry) = lance.get_mut(place) {
            *entry = Some(Lancemate {
                point: u8::try_from(point_number(slot)).unwrap_or(0),
                chassis: name(sources.actor_names),
                pilot: name(sources.actor_pilots),
                health: health.clamp(0.0, 1.0),
                order,
                engage_at_will: point.engage_at_will,
                destroyed: actor.mech.destroyed,
            });
        }
    }
    lance
}

/// **The Enhanced HUD's mark for what an identification objective names**
/// (ADR 0250): `MERCS_IDENTIFY_MARK=off` (or `0`, `false`, `none`) puts
/// today's HUD back.
pub const IDENTIFY_MARK_LEVER: &str = "MERCS_IDENTIFY_MARK";

/// Whether the lever's word leaves the mark out.
#[must_use]
pub fn identify_mark_lever_off(word: Option<&str>) -> bool {
    word.is_some_and(|v| {
        matches!(
            v.trim().to_ascii_lowercase().as_str(),
            "off" | "0" | "false" | "none"
        )
    })
}

/// Whether the mark is on: by default, read once from the environment.
#[must_use]
pub fn identify_mark_on() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| !identify_mark_lever_off(std::env::var(IDENTIFY_MARK_LEVER).ok().as_deref()))
}

/// **One record's links**, what the owner search of [`identify_owners`]
/// reads: whether it asks for things to be identified, whether it has a line
/// of its own in the objectives list (a description), the records it
/// depends on and the record it controls; and whether finding its things is
/// the task ([`crate::identify::finding`]).
#[derive(Debug, Clone, Default)]
pub struct RecordLinks {
    pub identifies: bool,
    pub search: bool,
    pub listed: bool,
    pub depends_on: Vec<usize>,
    pub controls: Option<usize>,
}

/// **Whose count an identification record's things belong to.**
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Owner {
    /// The listed record that counts them: itself where it has a line, else
    /// the listed record a control carries its completion to (rec2scn1's four
    /// DropShips, hidden records, complete "Recon all enemy Dropships"
    /// through the record that waits for all four).
    Listed(usize),
    /// No line anywhere: the star's unlisted identifications are one count.
    Unlisted,
}

/// The owner of each record: `None` for a record that identifies nothing.
#[must_use]
pub fn identify_owners(records: &[RecordLinks]) -> Vec<Option<Owner>> {
    // The identification records `from` stands on: itself, and the ones
    // under the records it depends on.
    let sources = |from: usize| {
        let mut seen = vec![false; records.len()];
        let mut stack = vec![from];
        let mut found = Vec::new();
        while let Some(at) = stack.pop() {
            if std::mem::replace(&mut seen[at], true) {
                continue;
            }
            if records[at].identifies {
                found.push(at);
            }
            stack.extend(
                records[at]
                    .depends_on
                    .iter()
                    .copied()
                    .filter(|d| *d < records.len()),
            );
        }
        found
    };
    (0..records.len())
        .map(|record| {
            if !records[record].identifies {
                return None;
            }
            if records[record].listed {
                return Some(Owner::Listed(record));
            }
            let carried = records.iter().enumerate().find_map(|(feeder, links)| {
                let owner = links.controls.filter(|c| *c < records.len())?;
                (records[owner].listed && sources(feeder).contains(&record)).then_some(owner)
            });
            Some(carried.map_or(Owner::Unlisted, Owner::Listed))
        })
        .collect()
}

/// **What the player's identification objectives name**: every thing bound to
/// an identification record of the player's star, once, with its state and the
/// count of the objective it belongs to; and each listed record's own count.
/// A thing whose finding is the task is named only once it is identified, and
/// its line counts nothing before the first.
#[derive(Debug, Clone, Copy, Default)]
pub struct Identify {
    pub marks: [Option<IdentifyMark>; IDENTIFY_MARKS],
    pub counts: [Option<(u8, IdentifyCount)>; IDENTIFY_MARKS],
}

/// **The identification marks of the player's star**, read from the records'
/// links and the world: each thing answered by the objective's own predicate
/// ([`mercs_sim::objectives::answer`], the player's group). Reads the
/// simulation, changes nothing.
#[must_use]
pub fn identify_groups(
    runtime: &MissionRuntime,
    scene: &str,
    tables: &[mercs_formats::mtbl::MissionTable],
) -> Identify {
    use mercs_sim::mission::kind;
    let Some(star) = runtime.mission.player_star() else {
        return Identify::default();
    };
    let spec = &runtime.mission.spec.stars[star];
    let table = tables
        .iter()
        .find(|table| table.group_index == spec.group_index);
    let here = |reference: mission::Reference| {
        (i32::from(reference.group) == spec.group_index).then_some(usize::from(reference.record))
    };
    let links: Vec<RecordLinks> = spec
        .objectives
        .iter()
        .enumerate()
        .map(|(record, objective)| RecordLinks {
            identifies: objective.kind_mask & (kind::TARGETS_DISCOVERED | kind::GROUP_DISCOVERY)
                != 0,
            search: crate::identify::finding(scene, record) == crate::identify::Finding::Search,
            listed: table
                .and_then(|table| table.records.get(record))
                .is_some_and(|record| !record.description.trim().is_empty()),
            depends_on: objective
                .dependencies
                .iter()
                .filter_map(|d| here(d.reference))
                .collect(),
            controls: objective.control_target.and_then(here),
        })
        .collect();
    // **A record with no binding identifies nothing.** The bindings are made
    // at assembly, one a record as authored; a record a repair appends
    // afterwards (gra3scn1's group 0 record 20, `RULE` 68's closer) has none,
    // and the simulation reads its missing binding as nothing bound. Indexing
    // past the bindings panicked the first frame of every gra3scn1 flight.
    let bindings = runtime.bound.get(star).map_or(&[][..], Vec::as_slice);
    let things: Vec<Vec<TargetHandle>> = (0..links.len())
        .map(|record| {
            bindings
                .get(record)
                .map_or_else(Vec::new, |bound| bound.handles().to_vec())
        })
        .collect();
    identify_from(&runtime.world, runtime.pilots[0].group, &links, &things)
}

/// [`identify_groups`] from the records' links and what each binds.
#[must_use]
pub fn identify_from(
    world: &mercs_sim::world::World,
    group: u8,
    links: &[RecordLinks],
    bound: &[Vec<TargetHandle>],
) -> Identify {
    use mercs_sim::objectives::{Observer, Question, answer};
    let observer = Observer {
        group,
        anchor: None,
    };
    let owners = identify_owners(links);
    // Each owner's distinct things, in record order, each with whether finding
    // it is the task; a nav point is none of them (reaching one is the nav
    // point's own mark).
    let mut groups: Vec<(Owner, Vec<(TargetHandle, bool)>)> = Vec::new();
    for (record, owner) in owners.iter().enumerate() {
        let Some(owner) = *owner else { continue };
        let at = groups
            .iter()
            .position(|(o, _)| *o == owner)
            .unwrap_or_else(|| {
                groups.push((owner, Vec::new()));
                groups.len() - 1
            });
        for &handle in bound.get(record).map_or(&[][..], Vec::as_slice) {
            if handle.family() != Some(TargetFamily::NavigationMarker)
                && !groups
                    .iter()
                    .any(|(_, things)| things.iter().any(|(thing, _)| *thing == handle))
            {
                groups[at].1.push((handle, links[record].search));
            }
        }
    }
    let mut out = Identify::default();
    let (mut next_mark, mut next_count) = (0, 0);
    for (owner, things) in &groups {
        let state: Vec<bool> = things
            .iter()
            .map(|(handle, _)| answer(world, Question::Identified, *handle, observer))
            .collect();
        let count = IdentifyCount {
            done: u8::try_from(state.iter().filter(|s| **s).count()).unwrap_or(u8::MAX),
            total: u8::try_from(things.len()).unwrap_or(u8::MAX),
        };
        // A line whose things are searched for counts from the first found.
        let counted = count.done > 0 || things.iter().any(|(_, search)| !search);
        if let (Owner::Listed(record), Some(slot), true) =
            (*owner, out.counts.get_mut(next_count), counted)
        {
            *slot = Some((u8::try_from(record).unwrap_or(u8::MAX), count));
            next_count += 1;
        }
        for ((handle, search), identified) in things.iter().zip(state) {
            if *search && !identified {
                continue;
            }
            if let Some(slot) = out.marks.get_mut(next_mark) {
                *slot = Some(IdentifyMark {
                    id: handle.0,
                    identified,
                    count,
                });
                next_mark += 1;
            }
        }
    }
    out
}

/// **The objectives, for the Enhanced HUD**: the player star's visible
/// objectives with a description, as [`objectives_text`] lists them, each
/// with whether it is required and its state.
fn objective_rows(
    mission: &mission::MissionState,
    tables: &[mercs_formats::mtbl::MissionTable],
    identify: &Identify,
) -> [Option<mercs_render::hud::Objective>; mercs_render::hud::OBJECTIVE_ROWS] {
    use mercs_render::hud::{OBJECTIVE_LINE, Objective, ObjectiveStatus};
    let mut rows = [None; mercs_render::hud::OBJECTIVE_ROWS];
    let Some(star) = mission.player_star() else {
        return rows;
    };
    let spec = &mission.spec.stars[star];
    let Some(table) = tables
        .iter()
        .find(|table| table.group_index == spec.group_index)
    else {
        return rows;
    };
    let listed = mission.objectives[star]
        .iter()
        .enumerate()
        .filter(|(_, state)| state.visible)
        .filter_map(|(index, state)| {
            let description =
                mercs_formats::proofread::objective(table.records.get(index)?.description.trim());
            (!description.is_empty()).then_some((index, state, description))
        });
    for (row, (index, state, description)) in rows.iter_mut().zip(listed) {
        let mut text = [0u8; OBJECTIVE_LINE];
        for (into, byte) in text.iter_mut().zip(description.bytes()) {
            *into = byte;
        }
        *row = Some(Objective {
            text,
            primary: spec.objectives[index].requirement != mission::Requirement::Optional,
            identify: identify
                .counts
                .iter()
                .flatten()
                .find(|(record, _)| usize::from(*record) == index)
                .map(|(_, count)| *count),
            status: match state.status {
                Status::Pending => ObjectiveStatus::NotStarted,
                Status::Active => ObjectiveStatus::InProgress,
                Status::Succeeded => ObjectiveStatus::Complete,
                Status::Failed => ObjectiveStatus::Failed,
                Status::TimedOut => ObjectiveStatus::OutOfTime,
            },
        });
    }
    rows
}

fn section_of(mech: &MechState, index: usize) -> SectionState {
    section(mech, index)
}

/// Every body location's state for a Mech, in the dispatcher's order.
///
/// The HUD's own displays take it through [`state_from_mech`]; the target
/// pane needs it for a Mech that is **not** the player, to shade the
/// target's geometry by the damage each part has taken.
#[must_use]
pub fn sections_of(mech: &MechState) -> [SectionState; mercs_render::hud::SECTIONS] {
    std::array::from_fn(|index| section(mech, index))
}

/// Where a world offset lands on the radar's frame for a camera facing
/// `forward`: `(east, north)`, east being the camera's right, `(−fz, 0,
/// fx)`. See [`contacts`].
#[must_use]
pub fn radar_frame(forward: Vector3, dx: f32, dz: f32) -> (f32, f32) {
    (
        -dx * forward.z + dz * forward.x,
        dx * forward.x + dz * forward.z,
    )
}

/// **A point in the legs' frame**, the radar's own when it is not the map:
/// world units to the player's right and ahead of its legs.
fn legs_frame(runtime: &MissionRuntime, at: Vector3) -> (f32, f32) {
    let basis = runtime.pilots[0].mech.forward();
    let forward = Vector3 {
        x: basis.x,
        y: 0.0,
        z: basis.z,
    };
    let me = runtime.pilots[0].mech.position;
    radar_frame(forward, at.x - me.x, at.z - me.z)
}

/// **The AI actor holding a missile lock on the player**, the nearest
/// (`MissionRuntime::ai_locked_on_player`), in the legs' frame.
fn locked_on(runtime: &MissionRuntime) -> Option<[f32; 2]> {
    runtime
        .ai_locked_on_player()
        .map(|index| legs_frame(runtime, runtime.ai[index].mech.position))
        .min_by(|a, b| (a.0.hypotenuse(a.1)).total_cmp(&b.0.hypotenuse(b.1)))
        .map(|(east, north)| [east, north])
}

/// How near a missile must be to count as coming at the player: `50,000`
/// units, `[0x100870FC]`, the AI's own reach for the test.
pub const INCOMING_REACH: f32 = 50_000.0;

/// **How much wider than the player's hit sphere** a missile that steers at
/// nothing may pass and still warn, in world units: what his own motion
/// and the HUD's frame-old reading add to a path that strikes him.
///
/// **Measured as none** (ADR 0119, `tests/integration/incoming_alert.rs`,
/// four scenes, standing and walking): of the 49 missiles that struck the
/// player carrying no target on a closing tick, the one whose path ran
/// nearest his sphere's edge on any such tick still ran 153 units inside
/// it (his sphere's radius 760). The sphere alone keeps every such warning up from its first
/// closing tick to the strike.
pub const INCOMING_MARGIN: f32 = 0.0;

/// The most ticks ahead [`closest_approach`] carries a path, whatever the
/// missile's remaining life: a torpedo's ten units a tick takes 5,000 to
/// cross [`INCOMING_REACH`], and nothing that flies longer is coming.
pub const INCOMING_HORIZON_TICKS: i32 = 6_000;

/// **The nearest a missile's own path comes to `centre`**, in world units:
/// the path carried forward from where it is with its velocity and its
/// constant acceleration (the projectile update's own law,
/// `movement::integrate_classic_axis`, exact for a constant acceleration;
/// gravity for the classes that fall), over the ticks it has left to live
/// (at most [`INCOMING_HORIZON_TICKS`]). A seeker's steering is not
/// foreseen: a missile carrying a target is judged by the target instead
/// ([`targets_player`]).
#[must_use]
pub fn closest_approach(shot: &mercs_sim::projectiles::Projectile, centre: Vector3) -> f32 {
    let horizon = shot.remaining_ticks.clamp(0, INCOMING_HORIZON_TICKS) as f32;
    let (p, v, a) = (shot.position, shot.velocity, shot.acceleration);
    let at = |t: f32| Vector3 {
        x: p.x + (v.x + 0.5 * a.x * t) * t,
        y: p.y + (v.y + 0.5 * a.y * t) * t,
        z: p.z + (v.z + 0.5 * a.z * t) * t,
    };
    let nearest_on = |from: Vector3, to: Vector3| nearest_on_chord(from, to, centre);
    if a.x == 0.0 && a.y == 0.0 && a.z == 0.0 {
        return nearest_on(p, at(horizon));
    }
    // **A falling path in chords** of at most 16 ticks, at most 512 of
    // them: a chord of `s` ticks strays `a s^2 / 8` from the curve, a unit
    // at sixteen under the classic gravity's 0.0296 a tick squared.
    let chords = ((horizon / 16.0).ceil() as usize).clamp(1, 512);
    let step = horizon / chords as f32;
    (0..chords)
        .map(|i| nearest_on(at(i as f32 * step), at((i + 1) as f32 * step)))
        .fold(f32::INFINITY, f32::min)
}

/// The nearest point of the chord `from`..`to` to `centre`, its distance.
fn nearest_on_chord(from: Vector3, to: Vector3, centre: Vector3) -> f32 {
    let d = Vector3 {
        x: to.x - from.x,
        y: to.y - from.y,
        z: to.z - from.z,
    };
    let f = Vector3 {
        x: centre.x - from.x,
        y: centre.y - from.y,
        z: centre.z - from.z,
    };
    let length = d.x * d.x + d.y * d.y + d.z * d.z;
    let along = if length > 0.0 {
        ((f.x * d.x + f.y * d.y + f.z * d.z) / length).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let (x, y, z) = (f.x - d.x * along, f.y - d.y * along, f.z - d.z * along);
    (x * x + y * y + z * z).sqrt()
}

/// **The nearest a missile's course comes to `centre`** (ADR 0123): a
/// guided missile whose seeker has a point to steer at (`steering_at`,
/// `MissionRuntime::seek_point` of its target) along the line from where
/// it is to that point, where the seeker takes it; any other along its own
/// path ([`closest_approach`]).
///
/// **Not the guided missile's own path**: carried straight on from its
/// velocity of the moment, a missile whose seeker is still turning it
/// toward a lancemate 186 m from the player pointed through his sphere on
/// some ticks though it passed him 180 m off (`incoming_alert.rs`,
/// `lut1scn1`), and would have flashed the warning.
#[must_use]
pub fn course_approach(
    shot: &mercs_sim::projectiles::Projectile,
    centre: Vector3,
    steering_at: Option<Vector3>,
) -> f32 {
    match (shot.target, steering_at) {
        (Some(_), Some(at)) => nearest_on_chord(shot.position, at, centre),
        _ => closest_approach(shot, centre),
    }
}

/// **Whether one missile targets the player** (ADR 0119): one carrying a
/// target (a guided class fired under a lock, [`Projectile::target`], the
/// same id a net game's `FireEvent::target` carries) when that target is
/// `player`, wherever it flies; one carrying none (a plain SRM, a volley
/// fired without a lock, a missile whose target died) when its own path
/// ([`closest_approach`]) passes within `radius` and [`INCOMING_MARGIN`] of
/// `centre`, the player's hit sphere.
///
/// [`Projectile::target`]: mercs_sim::projectiles::Projectile::target
#[must_use]
pub fn targets_player(
    shot: &mercs_sim::projectiles::Projectile,
    player: u32,
    centre: Vector3,
    radius: f32,
) -> bool {
    match shot.target {
        Some(target) => target == player,
        None => closest_approach(shot, centre) <= radius + INCOMING_MARGIN,
    }
}

/// The lever that sets **how near a missile's path must pass to warn**
/// (ADR 0123): `MERCS_INCOMING_NEAR=<units>` beyond his hit sphere's edge
/// (100 units a metre); any negative value gives ADR 0119's rule instead
/// ([`IncomingRule::TargetsHim`]). Unset, [`INCOMING_NEAR`].
pub const INCOMING_NEAR_LEVER: &str = "MERCS_INCOMING_NEAR";

/// **How far beyond the player's hit sphere a hostile missile's course may
/// pass and still warn**, in world units, by default: 10 m, so a course
/// within 17.6 m of his centre (his sphere's radius is 760) warns.
///
/// **Measured** (ADR 0123, `tests/integration/incoming_alert.rs`, four
/// scenes, standing and walking): no margin up to 2,000 adds a warning in
/// those fights, and none takes one away; the first a wider margin adds
/// are false (at 3,000 an unguided miss whose path ran 2,573 beyond his
/// sphere's edge and which, stopped by cover, came no nearer than 99 m
/// beyond it; at 5,000 four such, and two guided missiles at a lancemate
/// 186 m away that passed 179 m beyond it). Strikes on a target fell 671 to 701 units from
/// its feet, within its own sphere. So: wide enough for a Mech's width
/// beside his own sphere, short of the first false alarm at 2,500.
pub const INCOMING_NEAR: f32 = 1_000.0;

/// **Which missiles the incoming-missile warning shows**, among those
/// [`closing_missiles`] keeps.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum IncomingRule {
    /// ADR 0119's: one carrying a target when that target is him, one
    /// carrying none when its path passes through his hit sphere
    /// ([`targets_player`]). A guided missile at anyone else never warns.
    TargetsHim,
    /// ADR 0123's, the owner's (2026-11-02, both presets): one aimed at
    /// him, and **any** hostile missile, guided or not, whose course
    /// ([`course_approach`]) passes within his hit sphere and this many
    /// units beyond its edge.
    PassesNear(f32),
}

/// The rule [`INCOMING_NEAR_LEVER`] reads as: a number at or above zero
/// is [`IncomingRule::PassesNear`] that many units, a negative one
/// [`IncomingRule::TargetsHim`]; unset, empty or unreadable, the default
/// [`INCOMING_NEAR`].
#[must_use]
pub fn incoming_rule_from(lever: Option<&str>) -> IncomingRule {
    match lever.map(str::trim).map(str::parse::<f32>) {
        Some(Ok(near)) if near.is_finite() && near >= 0.0 => IncomingRule::PassesNear(near),
        Some(Ok(near)) if near < 0.0 => IncomingRule::TargetsHim,
        _ => IncomingRule::PassesNear(INCOMING_NEAR),
    }
}

/// The rule this process warns by, [`INCOMING_NEAR_LEVER`] read once
/// (and echoed when it is set, so a misspelt value shows as the default).
#[must_use]
pub fn incoming_rule() -> IncomingRule {
    static RULE: std::sync::OnceLock<IncomingRule> = std::sync::OnceLock::new();
    *RULE.get_or_init(|| {
        let lever = std::env::var(INCOMING_NEAR_LEVER).ok();
        let rule = incoming_rule_from(lever.as_deref());
        if let Some(value) = lever {
            eprintln!("{INCOMING_NEAR_LEVER}={value}: the incoming-missile warning is {rule:?}");
        }
        rule
    })
}

/// **Whether one closing missile warns** under `rule`: see
/// [`IncomingRule`]. Under [`IncomingRule::PassesNear`] a missile aimed at
/// him warns wherever it flies, as before; any other warns when its course
/// ([`course_approach`]: a guided one's line to `steering_at`, the point
/// its seeker steers at, else its own path) passes near him.
#[must_use]
pub fn warns_of(
    shot: &mercs_sim::projectiles::Projectile,
    player: u32,
    centre: Vector3,
    radius: f32,
    rule: IncomingRule,
    steering_at: Option<Vector3>,
) -> bool {
    match rule {
        IncomingRule::TargetsHim => targets_player(shot, player, centre, radius),
        IncomingRule::PassesNear(near) => {
            shot.target == Some(player)
                || course_approach(shot, centre, steering_at) <= radius + near
        }
    }
}

/// Where a missile's seeker steers: its target's
/// `MissionRuntime::seek_point`, `None` for a missile carrying none.
#[must_use]
pub fn steering_at(
    runtime: &MissionRuntime,
    shot: &mercs_sim::projectiles::Projectile,
) -> Option<Vector3> {
    shot.target.and_then(|id| runtime.seek_point(id))
}

/// **The missiles coming at the player**, nearest first: the closing
/// missiles of [`closing_missiles`] that [`warns_of`] keeps under
/// [`incoming_rule`].
///
/// **Until ADR 0119 the closing test was the whole of it**, borrowed from
/// the test the original's AI makes of every projectile for itself
/// (`0x1000CC95`), which asks nothing of where a missile is going; so a
/// volley at a lancemate beside him, or at an enemy ahead of him, raised
/// the warning. The original draws no such warning (its only cue is
/// `ENEMYFIR`, as an AI makes a missile lock whose target is the player);
/// this is the Enhanced HUD's E7, chosen here once for every preset.
/// ADR 0123 widened ADR 0119's "targets him" to "aimed at him or passing
/// near him".
fn incoming(runtime: &MissionRuntime, teams: &[Option<u32>]) -> [Option<Incoming>; INCOMING] {
    let mut found: Vec<Incoming> = incoming_indicators(runtime, teams).collect();
    found.sort_by(|a, b| a.distance.total_cmp(&b.distance));
    std::array::from_fn(|index| found.get(index).copied())
}

/// The audio host needs only the first active indicator, even with the HUD hidden.
#[must_use]
pub fn incoming_active(runtime: &MissionRuntime, teams: &[Option<u32>]) -> bool {
    incoming_indicators(runtime, teams).next().is_some()
}

fn incoming_indicators<'a>(
    runtime: &'a MissionRuntime,
    teams: &'a [Option<u32>],
) -> impl Iterator<Item = Incoming> + 'a {
    let player = runtime.player_shot_source();
    let (centre, radius) = player_sphere(runtime);
    let rule = incoming_rule();
    closing_missiles(runtime, teams)
        .filter(move |(shot, _)| {
            warns_of(
                shot,
                player,
                centre,
                radius,
                rule,
                steering_at(runtime, shot),
            )
        })
        .map(move |(shot, distance)| {
            let (east, north) = legs_frame(runtime, shot.position);
            Incoming {
                east,
                north,
                distance,
            }
        })
}

/// **The player's hit sphere**, centre and radius: the broad-phase sphere
/// of the volume a shot is swept through ([`MissionRuntime::pilot_target`],
/// his chassis' own, to its furthest vertex), or his chassis'
/// `collision_radius` about his feet while he has none.
fn player_sphere(runtime: &MissionRuntime) -> (Vector3, f32) {
    runtime.pilot_target(0).map_or_else(
        || {
            let mech = &runtime.pilots[0].mech;
            (mech.position, mech.spec.collision_radius.max(0.0))
        },
        |target| (target.sphere_centre, target.sphere_radius),
    )
}

/// One frame's count of the hostile missiles closing on the player
/// ([`incoming_census`]).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct IncomingCensus {
    /// Closing on him ([`closing_missiles`]): the test before ADR 0119.
    pub closing: usize,
    /// Of them, those that warn ([`warns_of`] under [`incoming_rule`]).
    pub warned: usize,
    /// Of those, the ones that warn only by passing near him: neither
    /// aimed at him nor, carrying no target, on a path through his sphere
    /// (ADR 0119's [`targets_player`] says no).
    pub near_only: usize,
}

/// **How many missiles are closing on the player, how many of them warn,
/// and how many warn only by passing near him**: the self-test's reading
/// of the rule (ADR 0123) against the tests before it.
#[must_use]
pub fn incoming_census(runtime: &MissionRuntime, teams: &[Option<u32>]) -> IncomingCensus {
    let player = runtime.player_shot_source();
    let (centre, radius) = player_sphere(runtime);
    let rule = incoming_rule();
    closing_missiles(runtime, teams).fold(IncomingCensus::default(), |census, (shot, _)| {
        let warned = warns_of(
            shot,
            player,
            centre,
            radius,
            rule,
            steering_at(runtime, shot),
        );
        let near_only = warned && !targets_player(shot, player, centre, radius);
        IncomingCensus {
            closing: census.closing + 1,
            warned: census.warned + usize::from(warned),
            near_only: census.near_only + usize::from(near_only),
        }
    })
}

/// **The missiles closing on the player**, each with its distance, by the
/// test the original's AI makes of every projectile for itself
/// (`0x1000CC95`, and the anti-missile pass `0x1000D08B` beside it): live,
/// of the missile families (the types that shed a trail, `3`, `4`, `9`,
/// `10` and `12`), fired by another team than the player's (`0x1002A7C1`,
/// the firer's group's team), within [`INCOMING_REACH`] of the player, and
/// **closing**, its velocity running toward the player (`[0x10087100]`,
/// `0.0`, against the dot product). Whether one is his is
/// [`targets_player`]'s.
pub fn closing_missiles<'r>(
    runtime: &'r MissionRuntime,
    teams: &'r [Option<u32>],
) -> impl Iterator<Item = (&'r mercs_sim::projectiles::Projectile, f32)> + 'r {
    let team_of_group = move |group: u8| teams.get(usize::from(group)).copied().flatten();
    let mine = team_of_group(runtime.pilots[0].group);
    let player = runtime.player_shot_source();
    let team_of = move |source: u32| {
        if source == player {
            return mine;
        }
        let index = runtime
            .actor_handles
            .iter()
            .position(|handle| handle.map(|h| u32::from(h.0)) == Some(source))?;
        let actor = runtime.ai.iter().find(|ai| ai.actor_index == index)?;
        team_of_group(actor.group)
    };
    let me = runtime.pilots[0].mech.position;
    runtime
        .projectiles
        .iter()
        .filter(|shot| mercs_sim::projectiles::sheds_trail(shot.weapon_type))
        .filter(move |_| mine.is_some())
        .filter(move |shot| team_of(shot.source) != mine)
        .filter_map(move |shot| {
            let to = Vector3 {
                x: me.x - shot.position.x,
                y: me.y - shot.position.y,
                z: me.z - shot.position.z,
            };
            let distance = (to.x * to.x + to.y * to.y + to.z * to.z).sqrt();
            let closing =
                shot.velocity.x * to.x + shot.velocity.y * to.y + shot.velocity.z * to.z > 0.0;
            (distance <= INCOMING_REACH && closing).then_some((shot, distance))
        })
}

/// **Heat sinks lost to critical hits**: the chassis's authored cooling less
/// what its dissipation gives now, whole. A heat-sink critical is the only
/// thing that lowers the dissipation (`MissionRuntime::critical_hit`, one
/// sink's worth a hit, floored at none). **The spawn's cooling is the
/// authored times the difficulty's factor** (the player's x1.4 on EASY, x0.9
/// on HARD; `mercs_sim::difficulty`), and a critical takes one unscaled
/// sink's worth from it, so the count is measured against that.
#[must_use]
pub fn heat_sinks_lost(mech: &MechState) -> i32 {
    let now = mercs_sim::heat::base_cooling_from_dissipation(mech.heat.dissipation_per_tick);
    let at_spawn = mech.spec.base_cooling as f32 * mech.heat.dissipation_factor;
    (at_spawn - now).round().max(0.0) as i32
}

/// Everything the HUD draws, read off a Mech and the slot its trigger is wired to.
///
/// The selection is a **caller's** state, not the Mech's: the simulation is told
/// which slot to fire each tick and remembers nothing between ticks, so the thing
/// that holds the choice is whatever is driving the input.
#[must_use]
pub fn state_from_mech(mech: &MechState, selected: Option<usize>) -> HudState {
    HudState {
        throttle: mech.throttle_ramp.current,
        heat: mech.heat.current,
        // **The latch, not the shutdown** — `+0xE40 & 4` then `& 8`; see
        // `HeatWarning`. The override wins where both are set, because it is
        // the later news.
        heat_warning: if mech.heat.shutdown_inhibited {
            mercs_render::hud::HeatWarning::Overridden
        } else if mech.heat.overheat_since.is_some() {
            mercs_render::hud::HeatWarning::Imminent
        } else {
            mercs_render::hud::HeatWarning::None
        },
        // `None` rather than zero for a chassis with no jets at all: a zero bar
        // reads as jets that have been spent.
        jump_fuel: mech.jump_capable().then(|| {
            (mech.jump_fuel as f32 / mercs_sim::movement::JUMP_FUEL_CAPACITY as f32).clamp(0.0, 1.0)
        }),
        sections: std::array::from_fn(|index| section(mech, index)),
        group_fire_by_group: None,
        weapon_groups: None,
        group_cell: None,
        weapons: std::array::from_fn(|index| WeaponState {
            present: index < mech.slots.len(),
            // Firing counts as not ready: the row is answering "can I pull the
            // trigger on this", and mid-cycle the answer is no.
            ready: mech
                .slots
                .get(index)
                .is_some_and(|slot| slot.phase == SlotPhase::Ready),
            selected: selected == Some(index),
            rounds: mech
                .slots
                .get(index)
                .and_then(|slot| rounds_for(mech, slot)),
            ..WeaponState::default()
        }),
        selected_name: selected
            .and_then(|index| mech.slots.get(index))
            .and_then(|slot| slot.mount.catalog_index)
            .and_then(mercs_sim::weapon_catalog::entry_at)
            .map_or([0; WEAPON_NAME], |record| name_bytes(record.name)),
        // The aim's projection is the frame's, which the client fills in.
        reticle: None,
        shot_marks: [None; SHOT_MARKS],
        // **The pilot's lever is the caller's** ([`speed_needle_lever`]):
        // the simulation keeps no copy of it. Until a caller hands it in,
        // the drive ramp's value stands, settled, as the gauge read it
        // before round fifteen.
        speed_needle: SpeedNeedle::settled(
            mech.throttle_ramp.current,
            mech.reverse_direction && mech.throttle_ramp.current > 0.0,
        ),
        ..HudState::default()
    }
}

/// **The pilot's throttle lever, as Classic's speed gauge reads it**
/// (`0x10029B8A`: the command block's throttle `+0x08` and its reverse byte
/// `+0x30`; round fifteen, the owner: "from the lever, as the original").
///
/// The throttle and reverse the pilot's last step took, before the drive
/// ramp and before the legs' impairment, or, while it stands, the throttle
/// the autopilot wrote with `throttle_set` ([`ThrottleLatch`], substituted
/// as `MissionRuntime::step_autopilot` does). Settled: the caller eases it
/// (`mercs_render::hud_original::NeedleEase`).
///
/// **The simulation keeps no copy of the lever**: the drive ramp's target
/// is the lever times the impairment, and a powered-down Mech's is zero. So
/// the caller hands in the actions the step took (`mercs_session::Session`'s
/// `actions`, a replay's in a replay; in a net game, whose copy is not
/// stepped, the pilot's own). The autopilot's avoidance pass writes the
/// lever for its update alone, inside the step, and is not shown.
#[must_use]
pub fn speed_needle_lever(actions: &ActionState, latch: Option<ThrottleLatch>) -> SpeedNeedle {
    let actions = actions.sanitised();
    let lever = match latch {
        Some(latch) if latch.pilot == actions.throttle => latch.value,
        _ => actions.throttle,
    };
    SpeedNeedle::settled(lever, actions.reverse)
}

/// A catalog name as a fixed buffer, truncated rather than wrapped.
///
/// The identifiers are eight bytes in the record, so nothing shipped truncates;
/// the bound is here because the buffer has one and silently writing past it
/// would be worse than a short name.
fn name_bytes(name: &str) -> [u8; WEAPON_NAME] {
    let mut bytes = [0; WEAPON_NAME];
    for (slot, byte) in bytes.iter_mut().zip(name.bytes()) {
        *slot = byte;
    }
    bytes
}

/// Rounds left for a slot, or `None` for a weapon that draws none.
///
/// **`None` means "does not apply", not "empty".** A laser has no bin and a
/// launcher with an exhausted one has zero, and a readout that showed both the
/// same would hide the one a pilot needs to see.
fn rounds_for(mech: &MechState, slot: &mercs_sim::weapons::WeaponSlot) -> Option<i32> {
    let class = slot
        .mount
        .catalog_index
        .filter(|class| mercs_sim::ammunition::needs_a_bin(*class))?;
    let units = mech
        .ammunition
        .iter()
        .find(|bin| bin.class_index == class)
        .map_or(0, |bin| bin.rounds);
    if (mech.unlimited_ammunition || units == mercs_sim::ammunition::UNLIMITED)
        && mercs_sim::machine_gun_rounds::is_machine_gun(class)
    {
        return None;
    }
    static UNITS: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    if slot.rounds_a_unit <= 1
        || *UNITS.get_or_init(|| {
            std::env::var("MERCS_MG_COUNTER").is_ok_and(|v| v.trim().eq_ignore_ascii_case("units"))
        })
    {
        return Some(units);
    }
    // A cycle reserves an entire unit when the first round leaves. Count
    // the pending rounds across all mounts sharing this bin, even when
    // the last unit has already been reserved.
    let pending = mech
        .slots
        .iter()
        .filter(|other| other.mount.catalog_index == Some(class) && !other.destroyed)
        .map(|other| other.rounds_owed)
        .sum::<i32>();
    Some(
        units
            .saturating_mul(slot.rounds_a_unit)
            .saturating_add(pending),
    )
}

/// How many weapon slots the readout can show.
///
/// Re-exported so a caller clamping a selection does not have to reach into
/// `mercs-render` for a number the simulation also bounds.
pub const MAX_WEAPON_SLOTS: usize = WEAPON_SLOTS;

/// One body location's remaining armour and structure, against what it was built
/// with.
///
/// **Front and rear armour are summed.** A section carries both and the
/// silhouette has one figure per section, so reporting the front alone would
/// leave a rear hit invisible — and a rear hit is the one this project computes a
/// facing for, because rear armour is the thin side. A silhouette that does not
/// move when somebody gets behind you is the HUD failing at the exact moment it
/// matters most.
fn section(mech: &MechState, index: usize) -> SectionState {
    // Against the section undamaged, so a Mech launched damaged reads its
    // damage (`MechState::undamaged`).
    let built = &mech.undamaged[index];
    let now = &mech.sections[index];
    SectionState {
        armour: fraction(
            now.front_armor + now.rear_armor,
            built.front_armor + built.rear_armor,
        ),
        internal: fraction(now.internal, built.internal),
        // The points themselves, for the HTAL bars: their heights are a
        // share of the whole Mech's largest section, and the torsos show
        // their rear armour separately. See [`SectionState`].
        front_armour: now.front_armor.max(0.0),
        front_built: built.front_armor.max(0.0),
        rear_armour: now.rear_armor.max(0.0),
        rear_built: built.rear_armor.max(0.0),
        // **The structure reaching zero is what this project has** for the
        // original's `+0x26 & 0x2000`; the bit itself is set by the
        // critical handler, which is not recovered.
        destroyed: now.internal <= 0.0,
        // The recovered four-bit level, which the wireframe's overlays, the
        // target pane and the Mech's own parts all read.
        damage_level: mech.damage_appearance_level(index),
    }
}

/// A remaining quantity as a fraction of what it started as.
///
/// A section built with no armour at all reads as gone rather than as a division
/// by zero, and the head of some chassis genuinely is built that way.
fn fraction(remaining: f32, built: f32) -> f32 {
    if built <= 0.0 {
        0.0
    } else {
        (remaining / built).clamp(0.0, 1.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mercs_sim::damage::{ArmorFacing, BodyLocation, SectionDurability};
    use mercs_sim::mech::{ChassisSpec, MechInput, SECTION_COUNT as MECH_SECTIONS};
    use mercs_sim::movement::ClassicGravity;

    /// **The walk steps on, wraps, and passes over the flagged and the
    /// missing**, and stops after one lap of nothing to show.
    #[test]
    fn the_viewpoint_walk_skips_excluded_actors() {
        let live = Some(ContactFlags::NONE);
        let excluded = Some(ContactFlags::LOCAL_PLAYER_EXCLUDED);
        let slot = Some(ContactFlags::ACTOR_MULTIPLAYER_SLOT);
        let dead = Some(ContactFlags::DESTRUCTION_B);
        let table = [live, excluded, None, slot, dead];
        assert_eq!(next_viewpoint(&table, 0), Some(4), "a wreck is still shown");
        assert_eq!(next_viewpoint(&table, 4), Some(0), "wrapping to the first");
        assert_eq!(next_viewpoint(&[excluded, excluded], 0), Some(0), "one lap");
        assert_eq!(next_viewpoint(&[], 0), None);
    }

    fn spec() -> ChassisSpec {
        ChassisSpec {
            ammunition: Vec::new(),
            tonnage: 70,
            movement: 5,
            jump: 5,
            base_cooling: 32,
            actor_class: 1,
            torso_pan_limit_degrees: 90.0,
            collision_radius: 750.0,
            vertical_extent: 760.0,
            rest_height: 0.0,
            model_floor: 0.0,
            wreck_floor: 0.0,
            sections: [SectionDurability {
                front_armor: 100.0,
                rear_armor: 30.0,
                internal: 50.0,
            }; MECH_SECTIONS],
            critical_slots: Default::default(),
            section_metadata: [0; MECH_SECTIONS],
            durability_scale: 1.0,
            armour_multiplier: 1.0,
            weapons: Vec::new(),
        }
    }

    fn mech() -> MechState {
        MechState::new(spec(), ClassicGravity::default())
    }

    /// **Classic's speed needle reads the pilot's lever, a limping Mech's
    /// too** (round fifteen; the owner: "from the lever, as the original").
    /// Legs impaired to two fifths, a full lever drives the ramp to two
    /// fifths, which the Enhanced HUD's throttle still reads; the needle's
    /// lever is full, and `hud_original`'s gauge fills on it (its test
    /// `a_full_throttle_fills_the_speed_gauge` draws it over such a ramp).
    #[test]
    fn the_speed_needle_reads_the_lever_not_the_limp() {
        let mut limping = mech();
        limping.impairment = 0.4;
        let full = MechInput {
            throttle: 1.0,
            ..MechInput::default()
        };
        for _ in 0..2_000 {
            limping.step(&full, 1);
        }
        let state = state_from_mech(&limping, None);
        assert!(
            (state.throttle - 0.4).abs() < 1e-3,
            "the ramp limps: {}",
            state.throttle
        );
        let lever = |throttle: f32, reverse: bool| ActionState {
            throttle,
            reverse,
            ..ActionState::default()
        };
        let needle = speed_needle_lever(&lever(1.0, false), None);
        assert_eq!(
            needle,
            SpeedNeedle::settled(1.0, false),
            "full, not two fifths"
        );
        // Reverse is the pilot's byte; the needle goes half the lever down.
        assert_eq!(speed_needle_lever(&lever(1.0, true), None).target(), -0.5);
        // The autopilot's write stands while the pilot's lever is where it
        // was, and goes when he moves it, as the step decides.
        let latch = ThrottleLatch {
            value: 1.0,
            pilot: 0.25,
        };
        assert_eq!(
            speed_needle_lever(&lever(0.25, false), Some(latch)).lever,
            1.0
        );
        assert_eq!(
            speed_needle_lever(&lever(0.5, false), Some(latch)).lever,
            0.5
        );
        // Out of range or not a number, as the controller hands it on.
        assert_eq!(speed_needle_lever(&lever(f32::NAN, false), None).lever, 0.0);
        assert_eq!(speed_needle_lever(&lever(3.0, false), None).lever, 1.0);
    }

    /// **Heat sinks lost read off the dissipation**: none on a whole Mech,
    /// two where two sinks' cooling has gone, every one with none left.
    #[test]
    fn heat_sinks_lost_read_off_the_dissipation() {
        let mut mech = mech();
        assert_eq!(heat_sinks_lost(&mech), 0);
        mech.heat.dissipation_per_tick -= mercs_sim::heat::dissipation_per_tick(2);
        assert_eq!(heat_sinks_lost(&mech), 2);
        mech.heat.dissipation_per_tick = 0.0;
        assert_eq!(heat_sinks_lost(&mech), mech.spec.base_cooling.max(0));
        // EASY's player cools 1.4 times as fast and loses none by it; a
        // critical still takes one unscaled sink.
        let mut easy = self::mech();
        easy.heat.scale_dissipation(1.4);
        assert_eq!(heat_sinks_lost(&easy), 0);
        easy.heat.dissipation_per_tick -= mercs_sim::heat::dissipation_per_tick(1);
        assert_eq!(heat_sinks_lost(&easy), 1);
    }

    /// An undamaged Mech reads as whole. The baseline the rest is measured from.
    #[test]
    fn an_undamaged_mech_reads_as_whole() {
        let state = state_from_mech(&mech(), None);
        for section in &state.sections {
            assert_eq!(section.armour, 1.0);
            assert_eq!(section.internal, 1.0);
        }
    }

    /// **The regression this module exists for.** The client filled the
    /// silhouette with `SectionState::default()`, so a Mech being shot to pieces
    /// showed a HUD at full armour and the damage path looked dead from the
    /// cockpit. A hit has to move the figure it is drawn from.
    #[test]
    fn damage_moves_the_section_it_landed_on_and_no_other() {
        let mut mech = mech();
        let hit = mercs_sim::damage::resolve_classic_hit(BodyLocation::LeftArm as u16 + 1, Some(1))
            .expect("the left arm is a resolvable location");
        let resolution = mech.receive_impact(0.0, 40.0, hit);
        assert!(resolution.applied, "the impact must have landed");
        assert_eq!(resolution.facing, ArmorFacing::Front);

        let state = state_from_mech(&mech, None);
        let index = hit.location.section_index();
        assert!(
            state.sections[index].armour < 1.0,
            "the struck section still reads as whole: {:?}",
            state.sections[index]
        );
        for (other, section) in state.sections.iter().enumerate() {
            if other != index {
                assert_eq!(section.armour, 1.0, "section {other} moved as well");
            }
        }
    }

    /// A rear hit has to move the silhouette too. Front-only would leave the one
    /// facing this project went to the trouble of computing invisible.
    #[test]
    fn a_rear_hit_moves_the_silhouette_as_well() {
        let mut mech = mech();
        let hit = mercs_sim::damage::resolve_classic_hit(
            (BodyLocation::CenterTorso as u16 + 1) | mercs_sim::damage::REAR_HIT_FLAG,
            Some(1),
        )
        .expect("the centre torso is a resolvable location");
        let resolution = mech.receive_impact(0.0, 20.0, hit);
        assert_eq!(resolution.facing, ArmorFacing::Rear);

        let index = hit.location.section_index();
        let state = state_from_mech(&mech, None);
        assert!(
            state.sections[index].armour < 1.0,
            "a rear hit left the silhouette untouched: {:?}",
            state.sections[index]
        );
    }

    /// A section built with no armour reads as gone, not as a division by zero.
    #[test]
    fn a_section_built_with_no_armour_reads_as_gone() {
        let mut spec = spec();
        spec.sections[0] = SectionDurability {
            front_armor: 0.0,
            rear_armor: 0.0,
            internal: 50.0,
        };
        let state = state_from_mech(&MechState::new(spec, ClassicGravity::default()), None);
        assert_eq!(state.sections[0].armour, 0.0);
        assert_eq!(state.sections[0].internal, 1.0);
    }
    /// A chassis with one ballistic weapon and one energy weapon.
    fn armed_spec(rounds: i32) -> ChassisSpec {
        let mount = |name: &str| {
            let index = mercs_sim::weapon_catalog::index_of(name).expect("a named record");
            mercs_sim::weapons::WeaponMount {
                catalog_index: Some(index),
                group: 0,
                location: None,
                original_location: None,
                class: mercs_sim::weapon_catalog::CATALOG[index as usize].class,
                equipment_code: 0,
            }
        };
        ChassisSpec {
            ammunition: vec![mercs_sim::ammunition::Bin {
                class_index: mercs_sim::weapon_catalog::index_of("AC20").unwrap(),
                rounds,
            }],
            weapons: vec![mount("AC20"), mount("MLAS")],
            ..spec()
        }
    }

    fn name_of(state: &HudState) -> String {
        let end = state
            .selected_name
            .iter()
            .position(|byte| *byte == 0)
            .unwrap_or(state.selected_name.len());
        String::from_utf8_lossy(&state.selected_name[..end]).into_owned()
    }

    /// Audit step: 3 tests folded into one; each block is one of them, named in its
    /// assertion messages.
    #[test]
    fn the_armed_spec_fixture_holds() {
        // the_selected_weapon_reports_its_catalog_name
        // **The selected weapon is named**, which the mount's catalog index is what
        // makes possible: a `WeaponClass` alone does not identify its record.
        {
            let mech = MechState::new(armed_spec(10), ClassicGravity::default());
            assert_eq!(
                name_of(&state_from_mech(&mech, Some(0))),
                "AC20",
                "the_selected_weapon_reports_its_catalog_name"
            );
            assert_eq!(
                name_of(&state_from_mech(&mech, Some(1))),
                "MLAS",
                "the_selected_weapon_reports_its_catalog_name"
            );
            assert_eq!(
                name_of(&state_from_mech(&mech, None)),
                "",
                "the_selected_weapon_reports_its_catalog_name"
            );
        }
        // only_a_weapon_that_draws_rounds_reports_them
        // **Rounds where they apply, and nothing where they do not.** A laser has no
        // bin at all, and reporting it as zero would read as a weapon out of ammunition.
        {
            let mech = MechState::new(armed_spec(10), ClassicGravity::default());
            let state = state_from_mech(&mech, Some(0));
            assert_eq!(
                state.weapons[0].rounds,
                Some(10),
                "only_a_weapon_that_draws_rounds_reports_them: the autocannon"
            );
            assert_eq!(
                state.weapons[1].rounds, None,
                "only_a_weapon_that_draws_rounds_reports_them: the laser draws none"
            );
        }
        // Checklist 11 E2. Two mounts share one bin. The last unit has
        // been reserved but the counter still steps down one at a time.
        {
            let mut spec = armed_spec(2);
            let gun = mercs_sim::weapon_catalog::index_of("cMGun").unwrap();
            spec.ammunition[0].class_index = gun;
            let mut mount = spec.weapons[0];
            mount.catalog_index = Some(gun);
            mount.class = mercs_sim::weapon_catalog::CATALOG[gun as usize].class;
            spec.weapons = vec![mount, mount];
            let mut mech = MechState::new(spec, ClassicGravity::default());
            use mercs_sim::machine_gun_rounds::MachineGunRounds;
            mech.set_machine_gun_rounds(MachineGunRounds::One);
            for units in [2, 1, 0, mercs_sim::ammunition::UNLIMITED] {
                mech.ammunition[0].rounds = units;
                for slot in &mech.slots {
                    assert_eq!(rounds_for(&mech, slot), (units >= 0).then_some(units));
                }
            }
            mech.ammunition[0].rounds = 2;
            mech.unlimited_ammunition = true;
            assert_eq!(rounds_for(&mech, &mech.slots[0]), None);
            mech.unlimited_ammunition = false;
            mech.set_machine_gun_rounds(MachineGunRounds::Three);
            for (units, a, b, expected) in [
                (2, 0, 0, 6),
                (1, 2, 0, 5),
                (0, 2, 2, 4),
                (0, 1, 2, 3),
                (0, 1, 1, 2),
                (0, 0, 1, 1),
                (0, 0, 0, 0),
            ] {
                mech.ammunition[0].rounds = units;
                mech.slots[0].rounds_owed = a;
                mech.slots[1].rounds_owed = b;
                let state = state_from_mech(&mech, Some(0));
                for slot in &state.weapons[..2] {
                    assert_eq!(slot.rounds, Some(expected));
                }
            }
            mech.slots[0].rounds_owed = 2;
            mech.unlimited_ammunition = true;
            assert_eq!(rounds_for(&mech, &mech.slots[0]), None);
            mech.unlimited_ammunition = false;
            mech.ammunition[0].rounds = mercs_sim::ammunition::UNLIMITED;
            assert_eq!(rounds_for(&mech, &mech.slots[0]), None);
        }
        // a_weapon_whose_bin_is_missing_reads_as_empty
        // A class that needs a bin and has none reads as zero rather than as exempt,
        // which is the same distinction the firing path makes.
        {
            let mut spec = armed_spec(10);
            spec.ammunition.clear();
            let mech = MechState::new(spec, ClassicGravity::default());
            let state = state_from_mech(&mech, Some(0));
            assert_eq!(
                state.weapons[0].rounds,
                Some(0),
                "a_weapon_whose_bin_is_missing_reads_as_empty"
            );
        }
    }

    /// **`RULE` 98 moves no weapon between the HUD's columns** on the
    /// archive's shapes: the Assassin's two leg lasers to their side torsos,
    /// the Naga Prime's two Arrow IVs and the `CPLT-C3`'s from a torso to the
    /// arm on its side. Each pair is in one column, so the columns read the
    /// same under both joins; a centre-torso weapon between them keeps its
    /// place too.
    #[test]
    fn the_original_join_moves_no_weapon_between_the_columns() {
        use mercs_sim::mek_join::MekJoin;
        let index = mercs_sim::weapon_catalog::index_of("MLAS").expect("a named record");
        let mount = |first: u8, original: u8| mercs_sim::weapons::WeaponMount {
            catalog_index: Some(index),
            group: 0,
            location: Some(first),
            original_location: Some(original),
            class: mercs_sim::weapon_catalog::CATALOG[index as usize].class,
            equipment_code: 0,
        };
        let shapes = ChassisSpec {
            weapons: vec![
                mount(6, 1),
                mount(2, 2),
                mount(7, 3),
                mount(1, 4),
                mount(3, 5),
                mount(5, 5),
            ],
            ..spec()
        };
        let mech = MechState::new(shapes, ClassicGravity::default());
        let before = weapon_columns(&mech, Some(0), MekJoin::FirstMatch, false);
        let original = weapon_columns(&mech, Some(0), MekJoin::Original, false);
        assert_eq!(before, original);
        assert_eq!(before.iter().filter(|w| w.present).count(), 6);
        // The control: a code in the head and an arm, which the archive
        // never authors, would move between the columns.
        let unshipped = MechState::new(
            ChassisSpec {
                weapons: vec![mount(0, 0), mount(0, 4)],
                ..spec()
            },
            ClassicGravity::default(),
        );
        assert_ne!(
            weapon_columns(&unshipped, Some(0), MekJoin::FirstMatch, false),
            weapon_columns(&unshipped, Some(0), MekJoin::Original, false)
        );
    }

    /// **A blip on the pane's right is a body on the screen's right.** The
    /// radar's frame is the camera's, so a contact that the cockpit view
    /// projects to the right half of the frame must have positive `east`
    /// for every heading, and the earlier mirrored frame fails this at
    /// every one.
    #[test]
    fn a_contact_on_the_screens_right_has_positive_east() {
        use mercs_render::math::{Mat4, Vec3};
        for heading in [0.0f32, 30.0, 90.0, 135.0, 200.0, 300.0] {
            let radians = heading.to_radians();
            let forward = Vector3 {
                x: radians.sin(),
                y: 0.0,
                z: radians.cos(),
            };
            let eye = Vec3::new(0.0, 0.0, 0.0);
            let view = Mat4::look_at(
                eye,
                Vec3::new(forward.x, 0.0, forward.z),
                Vec3::new(0.0, 1.0, 0.0),
            );
            let projection = Mat4::perspective(60f32.to_radians(), 1.0, 1.0, 100_000.0);
            for bearing in [-60.0f32, -20.0, 20.0, 60.0] {
                let world = (heading + bearing).to_radians();
                let (dx, dz) = (world.sin() * 1000.0, world.cos() * 1000.0);
                let clip = projection
                    .multiply(view)
                    .transform_point(Vec3::new(dx, 0.0, dz));
                let screen_x = clip[0] / clip[3];
                let (east, north) = radar_frame(forward, dx, dz);
                assert!(north > 0.0, "ahead at heading {heading} bearing {bearing}");
                assert_eq!(
                    east > 0.0,
                    screen_x > 0.0,
                    "heading {heading} bearing {bearing}: east {east}, screen x {screen_x}"
                );
            }
        }
    }

    /// **The identification mark follows the objective's own question**
    /// (ADR 0250). The records are rec2scn1's: four hidden identifications
    /// (2 to 5) that a hidden record (1) waits on and controls the listed
    /// "Recon all enemy Dropships" (6) by, a listed nav record (8) that waits
    /// on 1, and a listed identification of its own (9). Each thing is *still
    /// to identify* until the player's group has it (the flag bit **and** the
    /// group's own bit, as the predicate asks; another group's finding counts
    /// for nothing); the count is the things identified of those the line
    /// counts, a line that only waits on them carries none, and a nav point
    /// is no thing; and the lever's words are `off`, `0`, `false`, `none`.
    #[test]
    fn the_identify_mark_follows_the_objectives_question() {
        use mercs_sim::world::{StaticObject, World};
        let mut world = World::new();
        let mut thing = || {
            world
                .push_static(StaticObject {
                    position: Vector3::default(),
                    flags: ContactFlags::NONE,
                    extent: 7416,
                    hit_points: 0,
                    present: true,
                    discovered_by: 0,
                    allegiance: None,
                })
                .unwrap()
        };
        let ships: Vec<TargetHandle> = (0..4).map(|_| thing()).collect();
        let cache = thing();
        let nav = TargetHandle::new(TargetFamily::NavigationMarker, 0);
        let link = |identifies, listed, depends_on: &[usize], controls| RecordLinks {
            identifies,
            search: false,
            listed,
            depends_on: depends_on.to_vec(),
            controls,
        };
        let mut links = vec![link(false, false, &[], None); 10];
        for ship in &mut links[2..=5] {
            *ship = link(true, false, &[0], None);
        }
        links[1] = link(false, false, &[2, 3, 4, 5], Some(6));
        links[6] = link(false, true, &[6], None);
        links[8] = link(false, true, &[1], None);
        links[9] = link(true, true, &[], None);
        let mut bound = vec![Vec::new(); 10];
        for (record, ship) in (2..=5).zip(&ships) {
            bound[record] = vec![*ship];
        }
        bound[9] = vec![cache, nav];
        assert_eq!(
            identify_owners(&links)[2..=9],
            [
                Some(Owner::Listed(6)),
                Some(Owner::Listed(6)),
                Some(Owner::Listed(6)),
                Some(Owner::Listed(6)),
                None,
                None,
                None,
                Some(Owner::Listed(9)),
            ]
        );
        let read = |world: &World| {
            let found = identify_from(world, 0, &links, &bound);
            let marks: Vec<_> = found
                .marks
                .iter()
                .flatten()
                .map(|m| (m.id, m.identified, m.count.done, m.count.total))
                .collect();
            let lines: Vec<_> = found
                .counts
                .iter()
                .flatten()
                .map(|(record, c)| (*record, c.done, c.total))
                .collect();
            (marks, lines)
        };
        let (marks, lines) = read(&world);
        assert_eq!(marks.len(), 5, "four ships and the cache, no nav point");
        assert!(marks.iter().all(|m| !m.1));
        assert_eq!(lines, vec![(6, 0, 4), (9, 0, 1)], "no line for 1 or 8");
        // The flag alone, or another group's bit, is not the group's.
        world.set_flags(ships[0], ContactFlags::IDENTIFIED);
        world.mark_discovered(ships[1], 3);
        world.set_flags(ships[1], ContactFlags::IDENTIFIED);
        assert_eq!(read(&world).1[0], (6, 0, 4));
        world.mark_discovered(ships[0], 0);
        world.mark_discovered(ships[1], 0);
        world.mark_discovered(cache, 0);
        world.set_flags(cache, ContactFlags::IDENTIFIED);
        let (marks, lines) = read(&world);
        assert_eq!(lines, vec![(6, 2, 4), (9, 1, 1)]);
        assert_eq!(
            marks.iter().filter(|m| m.1).count(),
            3,
            "the first two ships and the cache; each carries its line's count"
        );
        assert_eq!(marks[0], (ships[0].0, true, 2, 4));
        assert_eq!(marks[4], (cache.0, true, 1, 1));
        // **Where finding them is the task** only the found are named, and a
        // line with none found counts nothing.
        for link in &mut links[2..=5] {
            link.search = true;
        }
        links[9].search = true;
        world.set_flags(cache, ContactFlags::NONE);
        let found = identify_from(&world, 0, &links, &bound);
        let ids: Vec<_> = found.marks.iter().flatten().map(|m| m.id).collect();
        assert_eq!(ids, vec![ships[0].0, ships[1].0]);
        assert!(found.marks.iter().flatten().all(|m| m.identified));
        let counts: Vec<_> = found.counts.iter().flatten().collect();
        assert_eq!(counts.len(), 1, "the ships' line, not the cache's");
        assert_eq!((counts[0].0, counts[0].1.done), (6, 2));
        assert!(identify_mark_lever_off(Some("off")) && identify_mark_lever_off(Some(" 0 ")));
        assert!(!identify_mark_lever_off(None) && !identify_mark_lever_off(Some("on")));
    }

    fn line(text: [u8; TARGET_NAME]) -> String {
        String::from_utf8_lossy(&text)
            .trim_end_matches('\0')
            .to_owned()
    }

    fn labels(name: &str, contents: &str) -> ReadoutLabels {
        ReadoutLabels {
            name: Some(name.to_owned()),
            contents: Some(contents.to_owned()),
        }
    }

    fn swap(
        handle: TargetHandle,
        out_of_range: bool,
    ) -> Option<mercs_sim::mission_runtime::InspectionReadout> {
        Some(mercs_sim::mission_runtime::InspectionReadout {
            handle,
            out_of_range,
            until_tick: 0,
        })
    }

    /// **A nav point is named by its own record**, not by the actor list, and
    /// an empty one reads `Nav Point` (`0x100A0574`).
    #[test]
    fn a_nav_point_is_named_from_the_marker_it_holds() {
        use mercs_sim::world::{MARKER_NAME, MarkerObject, World};

        let mut world = World::new();
        let marker = |name: &[u8]| {
            let mut marker = MarkerObject {
                position: mercs_sim::movement::Vector3::default(),
                radius: 500.0,
                flags: ContactFlags::NONE,
                owner_handle: 0,
                owning_group: 0,
                in_use: true,
                discovered_by: 0,
                name: [0; MARKER_NAME],
            };
            marker.name[..name.len()].copy_from_slice(name);
            marker
        };
        let alpha = world.push_marker(marker(b"Nav Alpha")).unwrap();
        let blank = world.push_marker(marker(b"")).unwrap();
        let unrelated = labels("SJ Mad Cat", "");
        assert_eq!(
            line(readout_line(&world, alpha, &unrelated, None)),
            "Nav Alpha"
        );
        assert_eq!(
            line(readout_line(&world, blank, &unrelated, None)),
            "Nav Point"
        );
    }

    /// **The recovered radar's nav points** (`0x100504B4`): the player's
    /// group's markers in use, less an actor's temporary one (bit 0), each in
    /// the radar's frame and reached by `0x20`; and the held marker for the
    /// target draw, whoever owns it.
    #[test]
    fn the_radar_lists_the_groups_nav_points_and_the_held_one() {
        use mercs_sim::movement::Vector3;
        use mercs_sim::world::{MARKER_NAME, MarkerObject, World};

        let mut world = World::new();
        let marker = |x: f32, z: f32, flags: u16, group: u32, in_use: bool| MarkerObject {
            position: Vector3 { x, y: 0.0, z },
            radius: 500.0,
            flags: ContactFlags(flags),
            owner_handle: 0,
            owning_group: group,
            in_use,
            discovered_by: 0,
            name: [0; MARKER_NAME],
        };
        let alpha = world
            .push_marker(marker(0.0, 50_000.0, 0, 0, true))
            .unwrap();
        let beta = world
            .push_marker(marker(-30_000.0, 0.0, 0x20, 0, true))
            .unwrap();
        let temporary = world
            .push_marker(marker(0.0, -1000.0, 0x1, 0, true))
            .unwrap();
        let theirs = world.push_marker(marker(10.0, 10.0, 0, 1, true)).unwrap();
        world.push_marker(marker(20.0, 20.0, 0, 0, false)).unwrap();
        let me = Vector3 {
            x: 0.0,
            y: 0.0,
            z: 0.0,
        };
        let north = Vector3 {
            x: 0.0,
            y: 0.0,
            z: 1.0,
        };
        let (points, held) = radar_nav_in(&world, 0, me, north, Some(alpha));
        let listed: Vec<_> = points.iter().flatten().collect();
        assert_eq!(listed.len(), 2, "alpha and beta only: {listed:?}");
        assert_eq!((listed[0].east, listed[0].north), (0.0, 50_000.0));
        assert!(!listed[0].reached);
        // World `-X` is the pilot's right facing `+Z` (`radar_frame`).
        assert_eq!((listed[1].east, listed[1].north), (30_000.0, 0.0));
        assert!(listed[1].reached);
        assert_eq!(held, Some(*listed[0]));
        let (_, held) = radar_nav_in(&world, 0, me, north, Some(beta));
        assert!(held.is_some_and(|nav| nav.reached));
        // The target draw takes the held marker without the loop's tests.
        let (_, held) = radar_nav_in(&world, 0, me, north, Some(temporary));
        assert!(held.is_some());
        let (_, held) = radar_nav_in(&world, 0, me, north, Some(theirs));
        assert!(held.is_some());
        let actor = TargetHandle::new(TargetFamily::Actor, 0);
        assert_eq!(radar_nav_in(&world, 0, me, north, Some(actor)).1, None);
        assert_eq!(radar_nav_in(&world, 0, me, north, None).1, None);
    }

    /// **A static is named by its own record, and never `MECH`.** The owner
    /// flew `tra2scn1` and `tra3scn1` and saw a parked fighter and a hover
    /// truck labelled `MECH`: every non-marker family went through the actor's
    /// fallback. `0x10065CD2` reads the static's `+0x14` and pushes
    /// `Installation` (`0x100A0588`) for an empty one.
    #[test]
    fn a_static_is_named_by_its_record_and_falls_back_to_installation() {
        let handle = TargetHandle::new(TargetFamily::StaticWorldObject, 0);
        let world = mercs_sim::world::World::new();
        assert_eq!(
            line(readout_line(
                &world,
                handle,
                &labels("Hover Truck", "Supplies"),
                None
            )),
            "Hover Truck"
        );
        assert_eq!(
            line(readout_line(&world, handle, &labels(" ", ""), None)),
            "Installation"
        );
    }

    /// **An actor is named by its label, and an unnamed one is `Mech`**, as
    /// authored: nothing between the loader's `strncpy` and the draw changes
    /// the case. A campaign lance mate with no entry at all reads `Mech` too,
    /// which is the original's answer and not a fault in itself.
    #[test]
    fn an_actor_is_named_as_authored_and_falls_back_to_mech() {
        let handle = TargetHandle::new(TargetFamily::Actor, 0);
        let world = mercs_sim::world::World::new();
        assert_eq!(
            line(readout_line(
                &world,
                handle,
                &labels("COM-7X Commando", "Tank Leader"),
                None
            )),
            "COM-7X Commando"
        );
        let missing = ReadoutLabels {
            name: None,
            contents: None,
        };
        assert_eq!(line(readout_line(&world, handle, &missing, None)), "Mech");
    }

    /// **An inspection replaces the name for two seconds**; it does not add a
    /// line. The readout's text is one `strncpy`'d buffer, so the pilot the
    /// owner remembered seeing on a lance mate is what `I` shows (`+0x126`),
    /// a truck's cargo likewise (`+0x2A`), and `Contents unknown` where the
    /// record authored none.
    #[test]
    fn an_inspection_swaps_in_the_contents_or_out_of_range() {
        let world = mercs_sim::world::World::new();
        let truck = TargetHandle::new(TargetFamily::StaticWorldObject, 3);
        let mech = TargetHandle::new(TargetFamily::Actor, 1);

        let cargo = labels("Hover Truck", "Medical Supplies");
        assert_eq!(
            line(readout_line(&world, truck, &cargo, swap(truck, false))),
            "Medical Supplies"
        );
        let empty = labels("Hover Truck", "");
        assert_eq!(
            line(readout_line(&world, truck, &empty, swap(truck, false))),
            "Contents unknown"
        );
        assert_eq!(
            line(readout_line(&world, truck, &cargo, swap(truck, true))),
            "Out of range"
        );
        let flown = labels("SJ Mad Cat", "Star Commander Lane");
        assert_eq!(
            line(readout_line(&world, mech, &flown, swap(mech, false))),
            "Star Commander Lane"
        );
    }

    /// **A concealed contact reads `Unknown` until it is identified**
    /// (`+0x100` without `+0x20`, `0x10065C6A` and its siblings).
    #[test]
    fn a_concealed_contact_is_unknown_until_identified() {
        use mercs_sim::world::{StaticObject, World};
        let mut world = World::new();
        let object = |flags| StaticObject {
            position: mercs_sim::movement::Vector3::default(),
            flags,
            extent: 0,
            hit_points: 0,
            present: true,
            discovered_by: 0,
            allegiance: None,
        };
        let concealed = world
            .push_static(object(ContactFlags::IDENTITY_CONCEALED))
            .unwrap();
        let identified = world
            .push_static(object(ContactFlags(
                ContactFlags::IDENTITY_CONCEALED.0 | ContactFlags::IDENTIFIED.0,
            )))
            .unwrap();
        let names = labels("Radar Dish", "");
        assert_eq!(
            line(readout_line(&world, concealed, &names, None)),
            "Unknown"
        );
        assert_eq!(
            line(readout_line(&world, identified, &names, None)),
            "Radar Dish"
        );
    }

    /// The player's id in the incoming tests, and his neighbour's.
    const PLAYER: u32 = 1;
    const NEIGHBOUR: u32 = 2;
    /// The player's hit sphere: a Mech's, centred above his feet.
    const HIM: Vector3 = Vector3 {
        x: 0.0,
        y: 600.0,
        z: 0.0,
    };
    const RADIUS: f32 = 900.0;
    /// His neighbour, 3,000 units to his side.
    const BESIDE: Vector3 = Vector3 {
        x: 3_000.0,
        y: 600.0,
        z: 0.0,
    };
    /// Where the volleys are fired from: 300 m ahead of him.
    const LAUNCHER: Vector3 = Vector3 {
        x: 0.0,
        y: 900.0,
        z: 30_000.0,
    };

    /// A missile at `from` flying at `speed` a tick toward `at`, its
    /// spawn scattered by `k` (`projectiles::scatter_offset`, -100..100).
    fn missile(from: Vector3, at: Vector3, speed: f32, k: f32, target: Option<u32>) -> Projectile {
        let (dx, dy, dz) = (at.x - from.x, at.y - from.y, at.z - from.z);
        let length = (dx * dx + dy * dy + dz * dz).sqrt();
        let direction = Vector3 {
            x: dx / length,
            y: dy / length,
            z: dz / length,
        };
        let offset = mercs_sim::projectiles::scatter_offset(direction, k);
        let position = Vector3 {
            x: from.x + offset.x,
            y: from.y + offset.y,
            z: from.z + offset.z,
        };
        Projectile {
            position,
            velocity: Vector3 {
                x: direction.x * speed,
                y: direction.y * speed,
                z: direction.z * speed,
            },
            acceleration: Vector3::default(),
            elapsed_ticks: 0,
            remaining_ticks: 1_000,
            damage: 2.0,
            heat_payload: 0.0,
            source: 9,
            target,
            impact_effect: -1,
            weapon_type: 3,
            streak: false,
            carries_light: false,
            moved: Vector3::default(),
            trail_ticks: 0,
            trail_start: position,
            ordnance_camera: false,
            arrived: None,
        }
    }

    /// An SRM 6's spread: six draws across the scatter.
    const VOLLEY: [f32; 6] = [-100.0, -60.0, -20.0, 20.0, 60.0, 99.0];

    use mercs_sim::projectiles::Projectile;

    /// **A guided volley at his neighbour never warns**, even one steered
    /// at a neighbour standing right behind him, so that it flies through
    /// him on its way; **the same volley at him always warns**, even while
    /// its seeker has it pointing away.
    #[test]
    fn a_guided_missile_warns_only_when_its_target_is_him() {
        for k in VOLLEY {
            let at_neighbour = missile(LAUNCHER, BESIDE, 100.0, k, Some(NEIGHBOUR));
            assert!(!targets_player(&at_neighbour, PLAYER, HIM, RADIUS));
            let behind = Vector3 { z: -3_000.0, ..HIM };
            let through_him = missile(LAUNCHER, behind, 100.0, k, Some(NEIGHBOUR));
            assert!(
                closest_approach(&through_him, HIM) < RADIUS,
                "it crosses him"
            );
            assert!(!targets_player(&through_him, PLAYER, HIM, RADIUS));

            let at_him = missile(LAUNCHER, HIM, 100.0, k, Some(PLAYER));
            assert!(targets_player(&at_him, PLAYER, HIM, RADIUS));
            let turning = missile(LAUNCHER, BESIDE, 100.0, k, Some(PLAYER));
            assert!(targets_player(&turning, PLAYER, HIM, RADIUS));
        }
    }

    /// **An unguided SRM 6 warns by its path**: every missile of a volley
    /// aimed at him, none of one aimed at his neighbour 30 m to his side.
    #[test]
    fn an_unguided_volley_warns_by_its_path() {
        for k in VOLLEY {
            let at_him = missile(LAUNCHER, HIM, 70.0, k, None);
            assert!(targets_player(&at_him, PLAYER, HIM, RADIUS), "k {k}");
            let at_neighbour = missile(LAUNCHER, BESIDE, 70.0, k, None);
            assert!(!targets_player(&at_neighbour, PLAYER, HIM, RADIUS), "k {k}");
        }
    }

    /// **A missile whose target died flies on ballistically** and is judged
    /// by its path: one passing 30 m behind him does not warn, one whose
    /// path still crosses him does.
    #[test]
    fn a_missile_whose_target_died_is_judged_by_its_path() {
        // Its seeker had it running across his front toward a target now
        // gone: the path passes 3,000 units behind him.
        let from = Vector3 {
            x: -20_000.0,
            y: 600.0,
            z: -3_000.0,
        };
        let away = Vector3 {
            x: 20_000.0,
            ..from
        };
        let released = missile(from, away, 100.0, 0.0, None);
        assert!((closest_approach(&released, HIM) - 3_000.0).abs() < 1.0);
        assert!(!targets_player(&released, PLAYER, HIM, RADIUS));
        let across_him = missile(from, Vector3 { z: 3_000.0, ..away }, 100.0, 0.0, None);
        assert!(targets_player(&across_him, PLAYER, HIM, RADIUS));
    }

    /// **A falling path is carried with its gravity**: an unlocked Streak
    /// lobbed so that it falls onto him warns, though its straight line
    /// passes far over his head; and a path that ends before it reaches him
    /// does not.
    #[test]
    fn a_falling_path_is_carried_with_its_gravity() {
        let gravity = mercs_sim::movement::ClassicGravity::MULTIPLIER_ONE.signed();
        let speed = 70.0;
        // Launched level from LAUNCHER's height toward him, with the rise
        // that brings it down on his sphere's centre after `ticks`.
        let ticks = (LAUNCHER.z - HIM.z) / speed;
        let rise = (HIM.y - LAUNCHER.y - 0.5 * gravity * ticks * ticks) / ticks;
        let mut lobbed = missile(LAUNCHER, HIM, speed, 0.0, None);
        lobbed.velocity = Vector3 {
            x: 0.0,
            y: rise,
            z: -speed,
        };
        lobbed.acceleration.y = gravity;
        assert!(closest_approach(&lobbed, HIM) < 10.0, "it falls on him");
        assert!(targets_player(&lobbed, PLAYER, HIM, RADIUS));
        let straight = Projectile {
            acceleration: Vector3::default(),
            ..lobbed
        };
        assert!(
            closest_approach(&straight, HIM) > 2.0 * RADIUS,
            "over his head"
        );
        // Its life ends a hundred ticks short of him.
        let short = Projectile {
            remaining_ticks: ticks as i32 - 100,
            ..lobbed
        };
        assert!(!targets_player(&short, PLAYER, HIM, RADIUS));
        let near = IncomingRule::PassesNear(1_000.0);
        assert!(
            !warns_of(&short, PLAYER, HIM, RADIUS, near, None),
            "nor near"
        );
    }

    /// ADR 0123's margin in these tests, 10 m beyond his sphere's edge.
    const NEAR: IncomingRule = IncomingRule::PassesNear(1_000.0);

    /// A point `side` units to his right, level with his sphere's centre.
    fn beside(side: f32) -> Vector3 {
        Vector3 { x: side, ..HIM }
    }

    /// **An unguided volley warns by passing near** (ADR 0123): aimed 15 m
    /// to his side, its paths run about 600 beyond his sphere's edge and
    /// warn within a 1,000 margin, though ADR 0119's rule says no; aimed
    /// 40 m to his side (3,100 beyond) none warns; at him, all warn.
    #[test]
    fn an_unguided_near_miss_warns_and_a_far_one_does_not() {
        for k in VOLLEY {
            let near_miss = missile(LAUNCHER, beside(1_500.0), 70.0, k, None);
            let excess = closest_approach(&near_miss, HIM) - RADIUS;
            assert!((400.0..800.0).contains(&excess), "k {k}: {excess}");
            assert!(
                warns_of(&near_miss, PLAYER, HIM, RADIUS, NEAR, None),
                "k {k}"
            );
            assert!(!targets_player(&near_miss, PLAYER, HIM, RADIUS), "k {k}");
            let far_miss = missile(LAUNCHER, beside(4_000.0), 70.0, k, None);
            assert!(
                !warns_of(&far_miss, PLAYER, HIM, RADIUS, NEAR, None),
                "k {k}"
            );
            let at_him = missile(LAUNCHER, HIM, 70.0, k, None);
            assert!(warns_of(&at_him, PLAYER, HIM, RADIUS, NEAR, None), "k {k}");
        }
    }

    /// **A guided volley at a neighbour warns when its course passes near
    /// him** (ADR 0123), its course the line to where its seeker steers:
    /// at a neighbour 15 m to his side it warns, at one 30 m to his side
    /// (2,100 beyond his sphere's edge) it does not, and at a neighbour
    /// right behind him, its course through him, it warns. Under ADR
    /// 0119's rule none of them warns; at him, all do under both.
    #[test]
    fn a_guided_missile_at_a_neighbour_warns_when_it_passes_near() {
        let old = IncomingRule::TargetsHim;
        let behind = Vector3 { z: -3_000.0, ..HIM };
        for k in VOLLEY {
            let near = missile(LAUNCHER, beside(1_500.0), 100.0, k, Some(NEIGHBOUR));
            let at = Some(beside(1_500.0));
            assert!(warns_of(&near, PLAYER, HIM, RADIUS, NEAR, at), "k {k}");
            assert!(!warns_of(&near, PLAYER, HIM, RADIUS, old, at), "k {k}");
            let far = missile(LAUNCHER, BESIDE, 100.0, k, Some(NEIGHBOUR));
            assert!(!warns_of(&far, PLAYER, HIM, RADIUS, NEAR, Some(BESIDE)));
            assert!(!warns_of(&far, PLAYER, HIM, RADIUS, old, Some(BESIDE)));
            let through = missile(LAUNCHER, behind, 100.0, k, Some(NEIGHBOUR));
            assert!(warns_of(&through, PLAYER, HIM, RADIUS, NEAR, Some(behind)));
            assert!(!warns_of(&through, PLAYER, HIM, RADIUS, old, Some(behind)));
            let turning = missile(LAUNCHER, BESIDE, 100.0, k, Some(PLAYER));
            assert!(warns_of(&turning, PLAYER, HIM, RADIUS, NEAR, Some(HIM)));
            assert!(warns_of(&turning, PLAYER, HIM, RADIUS, old, Some(HIM)));
        }
    }

    /// **A seeker still turning does not warn by where it points**: a
    /// missile at a neighbour 186 m to his side whose velocity of the
    /// moment runs straight at him (as some of `lut1scn1`'s did) passes him
    /// 158 m off on its course and does not warn; with no point to steer at
    /// (a target the HUD cannot place) it is judged by its own path, and
    /// does.
    #[test]
    fn a_turning_seeker_is_judged_by_its_course() {
        let neighbour = beside(18_600.0);
        let pointing_at_him = missile(LAUNCHER, HIM, 100.0, 0.0, Some(NEIGHBOUR));
        assert!(closest_approach(&pointing_at_him, HIM) < RADIUS);
        let course = course_approach(&pointing_at_him, HIM, Some(neighbour));
        assert!((15_500.0..16_100.0).contains(&course), "{course}");
        let shot = &pointing_at_him;
        assert!(!warns_of(shot, PLAYER, HIM, RADIUS, NEAR, Some(neighbour)));
        assert!(warns_of(shot, PLAYER, HIM, RADIUS, NEAR, None));
    }

    /// **The lever**: a number at or above zero is the margin, a negative
    /// one ADR 0119's rule, anything else the default; and ADR 0119's rule
    /// through [`warns_of`] is [`targets_player`] itself.
    #[test]
    fn the_near_lever_reads_a_margin_or_the_old_rule() {
        let default = IncomingRule::PassesNear(INCOMING_NEAR);
        assert_eq!(incoming_rule_from(None), default);
        assert_eq!(incoming_rule_from(Some("")), default);
        assert_eq!(incoming_rule_from(Some("near")), default);
        assert_eq!(incoming_rule_from(Some("inf")), default);
        assert_eq!(
            incoming_rule_from(Some(" 2500 ")),
            IncomingRule::PassesNear(2_500.0)
        );
        assert_eq!(incoming_rule_from(Some("0")), IncomingRule::PassesNear(0.0));
        assert_eq!(incoming_rule_from(Some("-1")), IncomingRule::TargetsHim);
        for target in [None, Some(PLAYER), Some(NEIGHBOUR)] {
            for side in [0.0, 500.0, 1_500.0, 3_000.0] {
                let shot = missile(LAUNCHER, beside(side), 70.0, 0.0, target);
                assert_eq!(
                    warns_of(&shot, PLAYER, HIM, RADIUS, IncomingRule::TargetsHim, None),
                    targets_player(&shot, PLAYER, HIM, RADIUS)
                );
            }
        }
    }
}
