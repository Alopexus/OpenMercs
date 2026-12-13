#![cfg_attr(not(feature = "instruments"), allow(dead_code, unused_imports))]
//! Where a Mech's hitboxes actually are, and what a shot from each bearing
//! lands on: the instrument for the owner's report of rear-torso damage while
//! turned to face the shooter.
//!
//! Two runs, both over a real chassis in a real scene.
//!
//! ```text
//! MERCS_PRJ=".../MW2.PRJ" cargo test --release -p mercs-app --test integration hitbox_diagnostic:: -- --ignored --nocapture
//! ```
//!
//! `MERCS_TARGET` names the chassis (default `TIMBRWLF`) and `MERCS_SCENE` the
//! scene it is drawn from (default `lut4scn1`).

use std::collections::HashMap;

use crate::common::archive;
use mercs_app::geometry::measure_actors;
use mercs_assets::chassis_model::ChassisModel;
use mercs_assets::mission_runtime as assembly;
use mercs_sim::damage::{ArmorFacing, BodyLocation, ResolvedHit};
use mercs_sim::mission_runtime::{MissionRuntime, PartThrow, SectionThrows, StandIns};
use mercs_sim::movement::Vector3;
use mercs_sim::projectiles::{ActorVolume, segment_hit};
use mercs_sim::weapons::WeaponClass;

fn catalog(class: u32) -> Option<WeaponClass> {
    mercs_sim::weapon_catalog::class(class)
}

fn stand_ins() -> StandIns {
    StandIns {
        place_player_at_spawn: false,
        ..crate::common::stand_ins()
    }
}

/// The client's own throw lists, which are what the resolver sweeps.
pub(crate) fn section_throws_of(model: &ChassisModel) -> SectionThrows {
    let lift = model.feet_offset();
    let mut throws = SectionThrows::default();
    for (section, slot) in throws.iter_mut().enumerate() {
        *slot = model
            .section_part_throws(section as u8)
            .iter()
            .filter(|t| t.flies)
            .map(|t| PartThrow {
                node: t.node,
                part: t.part,
                section: model
                    .node_sections
                    .get(&t.node)
                    .copied()
                    .unwrap_or(section as u8),
                offset: Vector3 {
                    x: t.centre[0],
                    y: t.centre[1] + lift,
                    z: t.centre[2],
                },
                radius: t.radius,
                turns_with_torso: model.turns_with_torso(t.node),
                tilts_with_mount: false,
                half_extents: Vector3 {
                    x: t.half_extents[0],
                    y: t.half_extents[1],
                    z: t.half_extents[2],
                },
            })
            .collect();
    }
    throws
}

const SECTION_NAMES: [&str; 8] = [
    "head", "l torso", "c torso", "r torso", "l arm", "r arm", "l leg", "r leg",
];

fn section_name(location: BodyLocation) -> &'static str {
    SECTION_NAMES[location.section_index()]
}

struct Subject {
    runtime: MissionRuntime,
    models: HashMap<String, ChassisModel>,
    chassis: String,
    /// The AI slot, and the placed-actor index that slot occupies.
    ai_slot: usize,
    actor_index: usize,
    volume: ActorVolume,
}

/// One target Mech, parked, with its measured volume and its section boxes.
fn subject() -> Subject {
    let bytes = archive();
    let resources = assembly::bwd_resources(&bytes);
    let scene = std::env::var("MERCS_SCENE").unwrap_or_else(|_| "lut4scn1".to_string());
    let wanted = std::env::var("MERCS_TARGET").unwrap_or_else(|_| "TIMBRWLF".to_string());
    let closure = assembly::closure_of(&resources, &scene);
    let groups = mercs_assets::groups::assemble(&closure, |_| None);
    let (mut runtime, report) =
        assembly::assemble(&bytes, &closure, &groups, &catalog, stand_ins()).expect("assembles");
    let models: HashMap<String, ChassisModel> = measure_actors(&bytes, &mut runtime, &report);
    for (index, name) in report.actor_chassis.iter().enumerate() {
        if let (Some(slot), Some(model)) = (runtime.section_throws.get_mut(index), models.get(name))
        {
            *slot = section_throws_of(model);
        }
    }
    if let Some(model) = models.get(&report.player_chassis) {
        runtime.pilots[0].section_throws = section_throws_of(model);
    }
    // The pivot the twist turns about, as the client installs it: lifted onto
    // the feet exactly as a part box is.
    let pivot_of = |model: &ChassisModel| -> Option<Vector3> {
        let lift = model.feet_offset();
        let pivot = model.torso_pivot()?;
        Some(Vector3 {
            x: pivot[0],
            y: pivot[1] + lift,
            z: pivot[2],
        })
    };
    for (index, name) in report.actor_chassis.iter().enumerate() {
        if let (Some(slot), Some(model)) = (runtime.torso_pivots.get_mut(index), models.get(name)) {
            *slot = pivot_of(model);
        }
    }
    runtime.pilots[0].torso_pivot = models.get(&report.player_chassis).and_then(pivot_of);
    let ai_slot = runtime
        .ai
        .iter()
        .position(|actor| {
            report
                .actor_chassis
                .get(actor.actor_index)
                .is_some_and(|name| name.eq_ignore_ascii_case(&wanted))
        })
        .unwrap_or_else(|| {
            panic!(
                "no {wanted} on {scene}; the scene flies {:?}",
                report.actor_chassis
            )
        });
    let actor_index = runtime.ai[ai_slot].actor_index;
    let volume = runtime.actor_volumes[actor_index].expect("a measured volume");
    let chassis = report.actor_chassis[actor_index].clone();
    Subject {
        runtime,
        models,
        chassis,
        ai_slot,
        actor_index,
        volume,
    }
}

/// **The map: where every hitbox sits on the chassis, in its own frame.**
///
/// The whole-Mech box the projectile sweep tests first, then every tagged part
/// box the section resolver sweeps inside it. `+Z` is the Mech's forward and
/// `+X` its right, and `Y` is measured from the feet.
#[cfg(feature = "instruments")]
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn where_the_hitboxes_are() {
    let subject = subject();
    let volume = subject.volume;
    let model = &subject.models[&subject.chassis];
    println!("chassis {}", subject.chassis);
    println!(
        "  whole-Mech box   centre ({:>7.0},{:>7.0},{:>7.0})  half ({:>6.0},{:>6.0},{:>6.0})",
        volume.centre.x,
        volume.centre.y,
        volume.centre.z,
        volume.half_extents.x,
        volume.half_extents.y,
        volume.half_extents.z,
    );
    println!(
        "  broad sphere     centre ({:>7.0},{:>7.0},{:>7.0})  radius {:.0}",
        volume.sphere_centre.x,
        volume.sphere_centre.y,
        volume.sphere_centre.z,
        volume.sphere_radius
    );
    // The forward span the box covers, which is what the entry point of a shot
    // is measured against: a box whose centre is not on the origin puts the
    // Mech's own centre line somewhere other than the middle of its footprint.
    println!(
        "  torso pivot      {:?}, which the head, torso and arms turn about",
        subject.runtime.torso_pivots[subject.actor_index].map(|p| [
            p.x.round(),
            p.y.round(),
            p.z.round()
        ])
    );
    println!(
        "  forward span     z from {:.0} to {:.0}; the origin sits {:.0}% along it",
        volume.centre.z - volume.half_extents.z,
        volume.centre.z + volume.half_extents.z,
        100.0 * (volume.half_extents.z - volume.centre.z) / (2.0 * volume.half_extents.z),
    );

    let throws = subject.runtime.section_throws[subject.actor_index].clone();
    let mut boxed = 0usize;
    for (section, list) in throws.iter().enumerate() {
        for throw in list {
            let Some(part) = throw.part else { continue };
            if throw.radius <= 0.0 {
                continue;
            }
            boxed += 1;
            println!(
                "  {:<8} {:<14} node {:>4} {:<6} centre ({:>7.0},{:>7.0},{:>7.0})  half ({:>6.0},{:>6.0},{:>6.0})  r {:>5.0}",
                SECTION_NAMES[usize::from(throw.section)],
                model.part_names[part],
                throw.node,
                if throw.turns_with_torso {
                    "twists"
                } else {
                    "fixed"
                },
                throw.offset.x,
                throw.offset.y,
                throw.offset.z,
                throw.half_extents.x,
                throw.half_extents.y,
                throw.half_extents.z,
                throw.radius,
            );
            let _ = section;
        }
    }
    println!("  {boxed} part boxes across the eight sections");
    assert!(
        boxed > 0,
        "a chassis with no part boxes resolves every hit by the salt"
    );
}

/// One cast: the entry point the pool would record, and what the resolver makes
/// of it. `from` and `at` are world points; the segment runs well past `at` so a
/// shot aimed at the far side still crosses the box.
#[expect(
    clippy::too_many_arguments,
    reason = "the target, where it stands and where the shot goes, each named"
)]
fn cast(
    runtime: &MissionRuntime,
    actor_index: usize,
    volume: &ActorVolume,
    position: Vector3,
    heading: f32,
    from: Vector3,
    at: Vector3,
    salt: u64,
) -> Option<(ResolvedHit, Vector3, Vector3)> {
    let target = volume.in_world(0, position, heading, 0.0);
    let span = Vector3 {
        x: at.x - from.x,
        y: at.y - from.y,
        z: at.z - from.z,
    };
    let length = (span.x * span.x + span.y * span.y + span.z * span.z).sqrt();
    if length <= 0.0 {
        return None;
    }
    let direction = Vector3 {
        x: span.x / length,
        y: span.y / length,
        z: span.z / length,
    };
    // Twice the aim distance, so the segment leaves the box on the far side.
    let to = Vector3 {
        x: from.x + span.x * 2.0,
        y: from.y + span.y * 2.0,
        z: from.z + span.z * 2.0,
    };
    let hit = segment_hit(from, to, &target, &[])?;
    let along = (hit.distance / (length * 2.0)).clamp(0.0, 1.0);
    let entry = Vector3 {
        x: from.x + (to.x - from.x) * along,
        y: from.y + (to.y - from.y) * along,
        z: from.z + (to.z - from.z) * along,
    };
    let resolved = runtime.probe_impact(actor_index, entry, direction, salt)?;
    Some((resolved, entry, direction))
}

/// **What a shot from each bearing lands on**, over the whole circle and at
/// several target headings, through the pool's own sweep and the runtime's own
/// resolver.
///
/// Bearing zero is the shooter standing on the Mech's nose; bearing 180 is
/// dead astern. The table reports, per bearing, how many casts crossed the
/// Mech at all, what share met rear armour, and where they landed.
///
/// **Two rules are reported side by side.** The course rule is the recovered
/// one — `damage::classic_rear_facing`, the shot's heading against the
/// target's — and the entry rule is the one this project carried before it,
/// the sign of the entry point along the target's forward vector. Their
/// disagreement is the fault the owner reported.
#[cfg(feature = "instruments")]
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn what_a_shot_from_each_bearing_lands_on() {
    let mut subject = subject();
    let volume = subject.volume;
    let actor_index = subject.actor_index;
    let position = subject.runtime.ai[subject.ai_slot].mech.position;
    subject.runtime.ai[subject.ai_slot].mech.pitch_degrees = 0.0;

    // Off-axis headings as well as the cardinals, because the swept box is
    // world-axis-aligned and inflates as the Mech turns: if the answer depends
    // on the heading and not only on the bearing, that inflation is why.
    let headings = [0.0f32, 37.0, 90.0, 143.0, 180.0, 233.0, 270.0, 323.0];
    // A ring at brawling range, which is where a rear hit is worth arguing
    // about.
    let range = 2_500.0f32;
    // The aim spread: a grid across the shot, sized to the Mech, standing in
    // for where a burst actually goes.
    let lateral = [-0.7f32, -0.47, -0.23, 0.0, 0.23, 0.47, 0.7];
    // Eight rows rather than five: a cockpit is a narrow band of a Mech's
    // height and a coarse grid steps straight over it, which read as "the head
    // is unreachable" on chassis where it is only unsampled.
    let vertical = [0.10f32, 0.22, 0.34, 0.46, 0.58, 0.70, 0.82, 0.94];

    println!(
        "chassis {} at ({:.0},{:.0},{:.0}); box half ({:.0},{:.0},{:.0}) centre z {:.0}",
        subject.chassis,
        position.x,
        position.y,
        position.z,
        volume.half_extents.x,
        volume.half_extents.y,
        volume.half_extents.z,
        volume.centre.z,
    );
    // Rear armour exists on the three torsos alone, so the share that matters
    // is rear hits over **torso** hits: a bearing whose shots mostly meet limbs
    // reads as mostly-front against every hit and tells you nothing.
    println!("\n bearing  hits  torso   rear(course)  rear(entry)  disagree   where they landed");

    let mut total_disagreements = 0usize;
    let mut total_hits = 0usize;
    let mut total_casts = 0usize;
    let mut all_sections = [0usize; 8];
    let mut worst_front_arc_entry_rear = 0.0f32;
    // Whether the answer ever depends on the target's heading rather than only
    // on the bearing to it.
    let mut heading_spread: Vec<(i32, usize, usize)> = Vec::new();

    for bearing in (0..360).step_by(10) {
        let mut casts = 0usize;
        let mut hits = 0usize;
        let mut rear_course = 0usize;
        let mut rear_entry = 0usize;
        let mut sections = [0usize; 8];
        let mut per_heading_rear: Vec<usize> = Vec::new();

        for &heading in &headings {
            subject.runtime.ai[subject.ai_slot].mech.heading_degrees = heading;
            let mut rear_here = 0usize;
            // The shooter's world bearing: the target's nose turned by the
            // bearing, so bearing zero always faces the Mech's front.
            let world = (heading + bearing as f32).to_radians();
            let (bx, bz) = world.sin_cos();
            let (nose_x, nose_z) = heading.to_radians().sin_cos();
            // Across the shot, on the ground plane.
            let (right_x, right_z) = (bz, -bx);
            let from = Vector3 {
                x: position.x + bx * range,
                y: position.y + volume.centre.y,
                z: position.z + bz * range,
            };
            for &across in &lateral {
                for &up in &vertical {
                    casts += 1;
                    let at = Vector3 {
                        x: position.x + right_x * across * volume.half_extents.x * 2.0,
                        y: position.y + up * volume.half_extents.y * 2.0,
                        z: position.z + right_z * across * volume.half_extents.x * 2.0,
                    };
                    let salt = (casts as u64).wrapping_mul(2_654_435_761);
                    let Some((resolved, entry, _)) = cast(
                        &subject.runtime,
                        actor_index,
                        &volume,
                        position,
                        heading,
                        from,
                        at,
                        salt,
                    ) else {
                        continue;
                    };
                    hits += 1;
                    sections[resolved.location.section_index()] += 1;
                    if resolved.facing == ArmorFacing::Rear {
                        rear_course += 1;
                        rear_here += 1;
                    }
                    // The rule this project used to carry, recomputed here so
                    // the two can be compared on the same cast.
                    let along = (entry.x - position.x) * nose_x + (entry.z - position.z) * nose_z;
                    let entry_says_rear = along < 0.0 && resolved.location.supports_rear_armor();
                    if entry_says_rear {
                        rear_entry += 1;
                    }
                    if entry_says_rear != (resolved.facing == ArmorFacing::Rear) {
                        total_disagreements += 1;
                    }
                }
            }
            per_heading_rear.push(rear_here);
        }
        total_hits += hits;
        total_casts += casts;
        for (slot, count) in all_sections.iter_mut().zip(sections) {
            *slot += count;
        }
        let low = per_heading_rear.iter().copied().min().unwrap_or(0);
        let high = per_heading_rear.iter().copied().max().unwrap_or(0);
        heading_spread.push((bearing, low, high));

        let torso: usize = sections[1] + sections[2] + sections[3];
        let share = |n: usize| {
            if hits == 0 {
                0.0
            } else {
                100.0 * n as f32 / hits as f32
            }
        };
        let of_torso = |n: usize| {
            if torso == 0 {
                0.0
            } else {
                100.0 * n as f32 / torso as f32
            }
        };
        // The front arc is the half circle centred on the nose.
        let front_arc = !(90..=270).contains(&bearing);
        if front_arc {
            worst_front_arc_entry_rear = worst_front_arc_entry_rear.max(of_torso(rear_entry));
        }
        let mut landed: Vec<String> = sections
            .iter()
            .enumerate()
            .filter(|(_, n)| **n > 0)
            .map(|(i, n)| format!("{} {:.0}%", SECTION_NAMES[i], share(*n)))
            .collect();
        landed.sort();
        println!(
            "   {bearing:>4} {hits:>5}  {torso:>5}      {:>6.1}%      {:>6.1}%     {:>5.0}   {}",
            of_torso(rear_course),
            of_torso(rear_entry),
            (of_torso(rear_course) - of_torso(rear_entry)).abs().round(),
            landed.join("  "),
        );
        let _ = casts;
    }

    println!(
        "\n{total_hits} of {total_casts} casts crossed the Mech at all; where they all landed:"
    );
    for (index, count) in all_sections.iter().enumerate() {
        println!(
            "   {:<8} {count:>6}  {:>5.1}%",
            SECTION_NAMES[index],
            100.0 * *count as f32 / total_hits.max(1) as f32
        );
    }
    println!(
        "\n{total_disagreements} of {total_hits} hits are judged differently by the two rules"
    );
    println!(
        "the entry rule sends up to {worst_front_arc_entry_rear:.1}% of front-arc hits to rear armour"
    );
    let wandering: Vec<_> = heading_spread
        .iter()
        .filter(|(_, low, high)| high > low)
        .collect();
    println!(
        "{} of 36 bearings answer differently at different target headings",
        wandering.len()
    );
    for (bearing, low, high) in wandering.iter().take(8) {
        println!("   bearing {bearing:>4}: rear hits range {low} to {high} across the headings");
    }

    // The recovered rule is a half-plane on the shot's course, so a shooter in
    // the Mech's front arc can never reach its rear armour however it aims.
    assert!(
        total_hits > 0,
        "nothing crossed the Mech; the range or the volume is wrong"
    );
}

/// **The front arc cannot reach rear armour, and the back arc always does.**
///
/// The recovered rule is a half-plane on the shot's own course, so this holds
/// for every aim point, every target heading and every chassis — which is the
/// property the owner's report was about.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn a_shooter_in_the_front_arc_never_reaches_rear_armour() {
    let mut subject = subject();
    let volume = subject.volume;
    let actor_index = subject.actor_index;
    let position = subject.runtime.ai[subject.ai_slot].mech.position;
    subject.runtime.ai[subject.ai_slot].mech.pitch_degrees = 0.0;

    let mut front_rear = 0usize;
    let mut back_front = 0usize;
    let mut checked = 0usize;
    for heading in [0.0f32, 37.0, 143.0, 233.0, 323.0] {
        subject.runtime.ai[subject.ai_slot].mech.heading_degrees = heading;
        for bearing in (0..360).step_by(5) {
            let world = (heading + bearing as f32).to_radians();
            let (bx, bz) = world.sin_cos();
            let (right_x, right_z) = (bz, -bx);
            let from = Vector3 {
                x: position.x + bx * 2_500.0,
                y: position.y + volume.centre.y,
                z: position.z + bz * 2_500.0,
            };
            for across in [-0.6f32, 0.0, 0.6] {
                for up in [0.2f32, 0.5, 0.9] {
                    let at = Vector3 {
                        x: position.x + right_x * across * volume.half_extents.x * 2.0,
                        y: position.y + up * volume.half_extents.y * 2.0,
                        z: position.z + right_z * across * volume.half_extents.x * 2.0,
                    };
                    let Some((resolved, _, _)) = cast(
                        &subject.runtime,
                        actor_index,
                        &volume,
                        position,
                        heading,
                        from,
                        at,
                        checked as u64,
                    ) else {
                        continue;
                    };
                    checked += 1;
                    if !resolved.location.supports_rear_armor() {
                        continue;
                    }
                    // A cast aimed across the Mech leaves on a course of its
                    // own, so only the bearings well inside each arc are
                    // claimed; the boundary is where the two meet.
                    let rear = resolved.facing == ArmorFacing::Rear;
                    if (0..70).contains(&bearing) || (290..360).contains(&bearing) {
                        if rear {
                            front_rear += 1;
                            println!(
                                "  front arc {bearing} at heading {heading} met rear armour on the {}",
                                section_name(resolved.location)
                            );
                        }
                    } else if (110..250).contains(&bearing) && !rear {
                        back_front += 1;
                        println!(
                            "  back arc {bearing} at heading {heading} met front armour on the {}",
                            section_name(resolved.location)
                        );
                    }
                }
            }
        }
    }
    println!("{checked} casts crossed the Mech");
    assert!(checked > 0, "nothing crossed the Mech");
    assert_eq!(front_rear, 0, "a shooter on the nose reached rear armour");
    assert_eq!(back_front, 0, "a shooter astern met front armour");
}

/// **Whether a part box nests inside another, over every chassis the archive
/// spawns.** The audit behind the containment rule the section resolver uses
/// to reach the head: if the only systematic nesting is the head node inside
/// the torso body's, the rule changes the head and nothing else.
///
/// Prints one line per nested pair and a tally by the two sections involved.
#[cfg(feature = "instruments")]
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn nested_part_boxes_across_the_chassis_corpus() {
    let bytes = archive();
    let roster = assembly::spawnable_mechs(&bytes);
    let mut chassis: Vec<String> = roster.iter().map(|m| m.chassis.clone()).collect();
    chassis.sort();
    chassis.dedup();
    println!("{} distinct chassis the archive spawns", chassis.len());

    let mut pairs: std::collections::BTreeMap<(usize, usize), usize> =
        std::collections::BTreeMap::new();
    let mut with_a_nested_head = 0usize;
    let mut without = Vec::new();
    let mut nested_total = 0usize;
    for name in &chassis {
        let model = mercs_assets::chassis_model::geometry(
            &bytes,
            name,
            mercs_assets::chassis_model::NEAREST_DETAIL_LEVEL,
        );
        if model.is_empty() {
            println!("  {name}: no geometry");
            continue;
        }
        let throws = section_throws_of(&model);
        // One entry per node: a node in two sections' subtrees is one box.
        let mut boxes: Vec<(i32, u8, usize, Vector3, Vector3)> = Vec::new();
        let mut seen = std::collections::BTreeSet::new();
        for throw in throws.iter().flatten() {
            let Some(part) = throw.part else { continue };
            if throw.radius <= 0.0 || !seen.insert(throw.node) {
                continue;
            }
            boxes.push((
                throw.node,
                throw.section,
                part,
                throw.offset,
                throw.half_extents,
            ));
        }
        let mut head_nested = false;
        for (index, outer) in boxes.iter().enumerate() {
            for (other, inner) in boxes.iter().enumerate() {
                if index == other {
                    continue;
                }
                if !contains(outer.3, outer.4, inner.3, inner.4) {
                    continue;
                }
                nested_total += 1;
                *pairs
                    .entry((usize::from(outer.1), usize::from(inner.1)))
                    .or_default() += 1;
                if usize::from(inner.1) == 0 {
                    head_nested = true;
                }
                if usize::from(outer.1) != 2 || usize::from(inner.1) != 0 {
                    println!(
                        "  {name}: {} ({}) holds {} ({})",
                        model.part_names[outer.2],
                        SECTION_NAMES[usize::from(outer.1).min(7)],
                        model.part_names[inner.2],
                        SECTION_NAMES[usize::from(inner.1).min(7)],
                    );
                }
            }
        }
        if head_nested {
            with_a_nested_head += 1;
        } else {
            without.push(name.clone());
        }
    }
    println!("\n{nested_total} nested pairs in all; by section (outer -> inner):");
    for ((outer, inner), count) in &pairs {
        println!(
            "  {:<8} holds {:<8} {count:>4}",
            SECTION_NAMES[*outer], SECTION_NAMES[*inner]
        );
    }
    println!(
        "\n{with_a_nested_head} of {} chassis nest their head box inside another; \
         the rest: {without:?}",
        chassis.len()
    );
}

/// Whether the first box holds the second whole, sharing a face allowed, and
/// is the larger of the two — the test the section resolver uses to tell a
/// parent node's box from the detail sitting on its surface.
fn contains(
    outer_centre: Vector3,
    outer_half: Vector3,
    inner_centre: Vector3,
    inner_half: Vector3,
) -> bool {
    let span = |half: Vector3| half.x * half.y * half.z;
    if span(outer_half) <= span(inner_half) {
        return false;
    }
    let axis = |oc: f32, oh: f32, ic: f32, ih: f32| oc - oh <= ic - ih && oc + oh >= ic + ih;
    axis(outer_centre.x, outer_half.x, inner_centre.x, inner_half.x)
        && axis(outer_centre.y, outer_half.y, inner_centre.y, inner_half.y)
        && axis(outer_centre.z, outer_half.z, inner_centre.z, inner_half.z)
}

/// **A shot into the cockpit from the front reaches the head, on every chassis
/// that tags one but the Savanna Master.** The regression the containment rule
/// exists for: the head node is the windshield and its box lies inside the
/// torso body's on 44 of the 52 spawnable chassis, so before the rule no line
/// could reach it and the head took no hit anywhere in the game.
///
/// **From the flanks the arm is the right answer** and this does not ask for
/// the head there: a round arriving at cockpit height from a Mech's right goes
/// through its right arm and shoulder first, which is what the resolver says
/// and what the original's surface descent would say. The quarters are
/// reported so the shape stays visible.
///
/// The Savanna Master is the exception and it is a chassis fact, not a rule
/// fault: it is a hovercraft, its head tag is not a cockpit standing above a
/// torso, and its head box is one of the eight in the archive that nests
/// inside nothing — so a line to it crosses a hull section first from every
/// quarter, the front included.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn a_shot_into_the_cockpit_reaches_the_head_on_every_chassis() {
    let bytes = archive();
    let mut subject = subject();
    let actor_index = subject.actor_index;
    let position = subject.runtime.ai[subject.ai_slot].mech.position;
    subject.runtime.ai[subject.ai_slot].mech.pitch_degrees = 0.0;
    subject.runtime.ai[subject.ai_slot].mech.heading_degrees = 0.0;

    let roster = assembly::spawnable_mechs(&bytes);
    let mut chassis: Vec<String> = roster.iter().map(|m| m.chassis.clone()).collect();
    chassis.sort();
    chassis.dedup();

    let mut tagged = 0usize;
    let mut reached = 0usize;
    let mut missed = Vec::new();
    for name in &chassis {
        let model = mercs_assets::chassis_model::geometry(
            &bytes,
            name,
            mercs_assets::chassis_model::NEAREST_DETAIL_LEVEL,
        );
        if model.is_empty() {
            continue;
        }
        let throws = section_throws_of(&model);
        let Some(head) = throws
            .iter()
            .flatten()
            .find(|t| t.section == 0 && t.part.is_some() && t.radius > 0.0)
            .copied()
        else {
            continue;
        };
        tagged += 1;
        subject.runtime.section_throws[actor_index] = throws;
        // Straight at the cockpit from each quarter, from outside anything.
        let mut hit_from = 0usize;
        let mut from_the_front = false;
        let mut instead: Vec<(i32, &'static str)> = Vec::new();
        for bearing in (0..360).step_by(45) {
            let radians = (bearing as f32).to_radians();
            let (sin, cos) = radians.sin_cos();
            let at = Vector3 {
                x: position.x + head.offset.x,
                y: position.y + head.offset.y,
                z: position.z + head.offset.z,
            };
            let from = Vector3 {
                x: at.x + sin * 8_000.0,
                y: at.y,
                z: at.z + cos * 8_000.0,
            };
            let direction = Vector3 {
                x: -sin,
                y: 0.0,
                z: -cos,
            };
            match subject
                .runtime
                .probe_impact(actor_index, from, direction, bearing as u64)
            {
                Some(hit) if hit.location == BodyLocation::Head => {
                    hit_from += 1;
                    from_the_front |= bearing == 0;
                }
                Some(hit) => instead.push((bearing, section_name(hit.location))),
                None => instead.push((bearing, "nothing")),
            }
        }
        if from_the_front {
            reached += 1;
        } else {
            missed.push((name.clone(), hit_from, instead));
        }
    }
    println!(
        "{reached} of {tagged} chassis with a head tag take a frontal cockpit shot on the head"
    );
    for (name, from, instead) in &missed {
        println!("  {name}: head from {from} of 8 quarters; elsewhere {instead:?}");
    }
    assert!(tagged > 0, "no chassis tagged a head");
    let names: Vec<&str> = missed.iter().map(|(name, _, _)| name.as_str()).collect();
    assert_eq!(
        names,
        ["savanna"],
        "a line down the cockpit's own centre must find the head"
    );
}

/// **What the twist carries, over every chassis the archive spawns.**
///
/// The membership is read off the model's own hierarchy rather than off the
/// section tags, and the two do not agree: the hips are tagged centre torso
/// and must **not** turn, or a Mech's waist would swing its legs. So the claim
/// worth asserting is the one the hierarchy makes — the cockpit and the arms
/// turn, the legs do not — and the tally shows the rest.
///
/// **Except where the registration is not that torso.** Since 2026-09-18
/// the torso is the first `THNG` registration, at the owner's word, as the
/// original turns it, and the hierarchy's name rule, which these claims
/// were written for, picks another node on five chassis
/// (`docs/behavior/non-mech-movement-classes.md`): `CICADA`'s and
/// `DUMBFUCK`'s registration is the root, so the Cicada's legs turn with
/// its body, and `SAVANNA`'s and `VEHICLEI`'s is not over the cockpit, which
/// stays put. Those are counted apart, pinned against the document, and the
/// rule holds for the rest. This test went stale on that commit (`d1396b1`)
/// and was found in the twentieth session.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn the_twist_carries_the_cockpit_and_the_arms_and_leaves_the_legs() {
    let bytes = archive();
    let roster = assembly::spawnable_mechs(&bytes);
    let mut chassis: Vec<String> = roster.iter().map(|m| m.chassis.clone()).collect();
    chassis.sort();
    chassis.dedup();

    let mut turning = [0usize; 8];
    let mut fixed = [0usize; 8];
    let mut legs_that_turn = Vec::new();
    let mut registered_apart = Vec::new();
    let mut heads_that_do_not = Vec::new();
    let mut with_a_pivot = 0usize;
    for name in &chassis {
        let model = mercs_assets::chassis_model::geometry(
            &bytes,
            name,
            mercs_assets::chassis_model::NEAREST_DETAIL_LEVEL,
        );
        if model.is_empty() {
            continue;
        }
        if model.torso_pivot().is_some() {
            with_a_pivot += 1;
        }
        let apart = model.torso_node() != model.named_torso_node();
        if apart {
            registered_apart.push(name.clone());
        }
        let mut seen = std::collections::BTreeSet::new();
        for throw in section_throws_of(&model).iter().flatten() {
            if throw.part.is_none() || throw.radius <= 0.0 || !seen.insert(throw.node) {
                continue;
            }
            let section = usize::from(throw.section).min(7);
            if throw.turns_with_torso {
                turning[section] += 1;
                if section >= 6 && !apart {
                    legs_that_turn.push((name.clone(), section));
                }
            } else {
                fixed[section] += 1;
                if section == 0 && model.torso_pivot().is_some() && !apart {
                    heads_that_do_not.push(name.clone());
                }
            }
        }
    }
    println!(
        "{with_a_pivot} of {} chassis have a torso to twist",
        chassis.len()
    );
    println!("  section    turns   fixed");
    for section in 0..8 {
        println!(
            "  {:<8}  {:>5}   {:>5}",
            SECTION_NAMES[section], turning[section], fixed[section]
        );
    }
    println!("whose torso is the registration, not the name rule's: {registered_apart:?}");
    assert!(with_a_pivot > 0, "no chassis has a torso pivot");
    // The document's five, less any the archive does not spawn.
    let documented = ["cicada", "dumbfuck", "pegasus", "savanna", "vehiclei"];
    assert!(
        !registered_apart.is_empty()
            && registered_apart
                .iter()
                .all(|name| documented.contains(&name.as_str())),
        "the registration departs from the name rule on {registered_apart:?}"
    );
    assert!(
        legs_that_turn.is_empty(),
        "a leg turns with the torso: {legs_that_turn:?}"
    );
    assert!(
        heads_that_do_not.is_empty(),
        "a cockpit does not turn with the torso it sits on: {heads_that_do_not:?}"
    );
}
