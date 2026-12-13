#![cfg_attr(not(feature = "instruments"), allow(dead_code, unused_imports))]
//! **Every formation member where both builds put it** (wave 5, R14; the
//! owner, told that since 2026-09-12 every formation member stood on the
//! mirrored side of its group and faced its slot heading as the archive's
//! frame reads it: "I agree. Lets fix it now as it's own lane before the
//! flight build.").
//!
//! ```text
//! MERCS_PRJ=".../MW2.PRJ" cargo test -p mercs-app --release --test integration formation_frame:: -- --ignored --nocapture
//! ```
//!
//! Both builds place a group at its marker in the archive's one frame and
//! every other member at its slot turned by the marker's heading, facing
//! the slot's own heading: 16-bit `0x10040733` -> `0x1002A44B`, the slot
//! read at `0x1002A57C` from the group's copy (`+0x10`, `+0x30`, `+0x50`)
//! and turned by the anchor's matrix at `0x10031730`, the rotation
//! `0x10031EC9`'s (its yaw-only arm: `m0 = m8 = cos`, `m2 = sin`,
//! `m6 = -sin`, MSVCRT's `cos` and `sin` of the heading times `pi / 180`),
//! in floats; 8-bit `0x1002E5C0` -> `0x1001DFE0`, the slot read at
//! `0x1001E0E0` and turned at `0x10023A20` by `0x100240B0`'s rotation (the
//! same arm, `0x100206ED`'s cosine and `0x10020680`'s sine of the 16.16
//! heading, 2.29 fixed point, each product's sum shifted 29 with its last
//! bit carried in). This project's scene is that frame mirrored in `Z`.
//! The test assembles a handful of scenes as the client does and puts every
//! formation member, and the campaign's two wingmen in the player's group,
//! against both builds' arithmetic on the archive's own records, mirrored
//! into the scene's frame.

use crate::common::archive;
use mercs_assets::groups::GroupAssembly;
use mercs_assets::mission_runtime as assembly;
use mercs_sim::formation::{FormationFrame, GroupPlacement, MemberPlacement, SlotOffset};
use mercs_sim::mission_runtime::{MissionRuntime, StandIns};
use mercs_sim::weapons::WeaponClass;

fn catalog(class: u32) -> Option<WeaponClass> {
    mercs_sim::weapon_catalog::class(class)
}

fn stand_ins() -> StandIns {
    StandIns {
        spawn_fall_is_harmless: true,
        ..crate::common::stand_ins()
    }
}

fn assemble(
    bytes: &[u8],
    scene: &str,
    frame: FormationFrame,
) -> Option<(MissionRuntime, assembly::AssemblyReport, GroupAssembly)> {
    let resources = assembly::bwd_resources(bytes);
    let closure = assembly::closure_of(&resources, scene);
    if closure.is_empty() {
        return None;
    }
    let mut groups = mercs_assets::groups::assemble(&closure, |_| None);
    groups.formation_frame = frame;
    let (runtime, report) = assembly::assemble(bytes, &closure, &groups, &catalog, stand_ins())?;
    Some((runtime, report, groups))
}

/// The 16-bit build's point in the archive's frame (floats; the matrix's
/// entries MSVCRT's `cos` and `sin` stored as floats).
fn sixteen_bit(marker: (f32, f32, f32), heading: f32, slot: SlotOffset) -> (f32, f32) {
    let radians = f64::from(heading) * std::f64::consts::PI / 180.0;
    let (sin, cos) = (radians.sin() as f32, radians.cos() as f32);
    (
        cos * slot.offset_x + sin * slot.offset_z + marker.0,
        -sin * slot.offset_x + cos * slot.offset_z + marker.2,
    )
}

/// The 8-bit build's point in the archive's frame: integer world units, the
/// rotation's entries 2.29 fixed point, each row's sum shifted 29 with the
/// last bit out carried in (`shrd eax, edx, 0x1d; adc eax, t`). The sine is
/// taken exactly here; the build's own comes from a table, interpolated.
fn eight_bit(marker: (f32, f32, f32), heading: f32, slot: SlotOffset) -> (f32, f32) {
    let radians = f64::from(heading) * std::f64::consts::PI / 180.0;
    let fixed = |v: f64| (v * f64::from(1u32 << 29)).round() as i64;
    let (sin, cos) = (fixed(radians.sin()), fixed(radians.cos()));
    let (x, z) = (slot.offset_x as i64, slot.offset_z as i64);
    let row = |a: i64, b: i64, t: f32| {
        let sum = a * x + b * z;
        ((sum >> 29) + ((sum >> 28) & 1)) as f32 + t
    };
    (row(cos, sin, marker.0), row(-sin, cos, marker.2))
}

/// **A handful of openings against both builds' arithmetic**: gra3's DL
/// Flashman in the wreck's other half, sig2's vehicle in the player's group,
/// med1's, bet1's, mcc1's and wol1's formations, and the campaign's two
/// wingmen in each. `MERCS_R14_SCENES` names others. Run it on Titanium's
/// archive and on the 1997 8-bit one.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn a_handful_of_openings_against_both_builds_arithmetic() {
    let bytes = archive();
    let scenes: Vec<String> = std::env::var("MERCS_R14_SCENES").map_or_else(
        |_| {
            [
                "gra3scn1", "sig2scn1", "med1scn1", "bet1scn1", "mcc1scn1", "wol1scn1",
            ]
            .iter()
            .map(|s| (*s).to_owned())
            .collect()
        },
        |v| v.split(',').map(str::to_owned).collect(),
    );
    let mut compared = 0;
    let mut apart = Vec::new();
    for scene in &scenes {
        let Some((runtime, report, groups)) = assemble(&bytes, scene, FormationFrame::Scene) else {
            println!("{scene}: does not assemble from this archive");
            continue;
        };
        let (before, _, _) =
            assemble(&bytes, scene, FormationFrame::Unconverted).expect("assembles");
        // The runtime's actors in the assembler's order: group by group,
        // member by member.
        let order: Vec<(u8, usize)> = groups
            .groups
            .iter()
            .filter(|g| !g.members.is_empty())
            .flat_map(|g| g.members.iter().map(move |m| (g.index, *m)))
            .collect();
        assert_eq!(
            order.len(),
            runtime.actors.len(),
            "{scene}: one placement each"
        );
        let at = |member: usize| {
            order
                .iter()
                .position(|(_, m)| *m == member)
                .expect("placed")
        };
        let m = |p: &MemberPlacement| {
            format!(
                "({:.1}, {:.1}) m facing {:.0}",
                p.x / 100.0,
                p.z / 100.0,
                p.heading_degrees
            )
        };
        let mut check = |what: String,
                         scene_anchor: MemberPlacement,
                         slot: SlotOffset,
                         here: MemberPlacement,
                         was: Option<MemberPlacement>| {
            // The marker back in the archive's frame.
            let marker = (scene_anchor.x, scene_anchor.y, -scene_anchor.z);
            let heading = (180.0 - scene_anchor.heading_degrees).rem_euclid(360.0);
            let faces = (180.0 - slot.heading_degrees).rem_euclid(360.0);
            let a = sixteen_bit(marker, heading, slot);
            let b = eight_bit(marker, heading, slot);
            let off16 = (here.x - a.0).hypot(here.z + a.1);
            let off8 = (here.x - b.0).hypot(here.z + b.1);
            let d = (here.heading_degrees - faces).rem_euclid(360.0);
            let turned = d.min(360.0 - d);
            println!(
                "{scene} {what}: slot ({:.1}, {:.1}) m {:.0}; here {} (before R14 {}); 16-bit ({:.1}, {:.1}) m, 8-bit ({:.1}, {:.1}) m, mirrored; off {:.2} / {:.2} cm, facing off {turned:.3}",
                slot.offset_x / 100.0,
                slot.offset_z / 100.0,
                slot.heading_degrees,
                m(&here),
                was.as_ref().map_or("-".to_owned(), m),
                a.0 / 100.0,
                -a.1 / 100.0,
                b.0 / 100.0,
                -b.1 / 100.0,
                off16,
                off8,
            );
            compared += 1;
            if off16 > 1.0 || off8 > 2.0 || turned > 0.01 {
                apart.push(format!("{scene} {what}"));
            }
        };
        for group in groups.groups.iter().filter(|g| !g.members.is_empty()) {
            let (Some(anchor), Some(formation)) = (group.anchor, group.formation.as_ref()) else {
                continue;
            };
            let scene_anchor = runtime.actors[at(anchor)];
            for member in &group.members {
                let Some(slot) = groups.members[*member].slot else {
                    continue;
                };
                if *member == anchor {
                    continue;
                }
                let label = report
                    .actor_labels
                    .get(at(*member))
                    .cloned()
                    .unwrap_or_default();
                check(
                    format!(
                        "group {} {label} ({})",
                        group.index, groups.members[*member].chassis_resource
                    ),
                    scene_anchor,
                    formation.slots[slot],
                    runtime.actors[at(*member)],
                    Some(before.actors[at(*member)]),
                );
            }
        }
        // The campaign's two wingmen, seated in the player's group.
        if let Some(joining) = report.player_formation
            && let Some(formation) = joining.formation
        {
            let anchor = MemberPlacement {
                x: joining.placement.x,
                y: joining.placement.y,
                z: joining.placement.z,
                heading_degrees: joining.placement.heading_degrees,
            };
            let unconverted = mercs_assets::groups::JoiningFormation {
                formation_frame: FormationFrame::Unconverted,
                ..joining
            };
            for nth in 0..2 {
                let Some((slot, here)) = joining.seat(nth) else {
                    continue;
                };
                let was = unconverted.seat(nth).map(|(_, p)| p);
                check(
                    format!("wingman {} (slot {slot})", nth + 1),
                    anchor,
                    formation.slots[slot],
                    here,
                    was,
                );
            }
            let _: GroupPlacement = joining.placement;
        }
    }
    println!(
        "{compared} placements compared; {} apart from both builds: {apart:?}",
        apart.len()
    );
    assert!(compared > 0);
    assert!(apart.is_empty(), "{apart:?}");
}

/// One actor's place in plan for [`openings_in_plan`]: metres and degrees.
fn plan_place(p: mercs_sim::movement::Vector3, heading: f32) -> String {
    format!(
        "[{:.2}, {:.2}, {:.2}, {:.1}]",
        p.x / 100.0,
        p.y / 100.0,
        p.z / 100.0,
        heading
    )
}

/// **The openings in plan** (R14's frames from above): for each scene of
/// `MERCS_R14_SCENES` (gra3, med1, bet1, mcc1, wol1 by default), every AI
/// actor's and the player's place and heading as assembled and after the
/// first step's start rules (R11's and R12's, both presets' columns, and
/// the settle), under the misread and corrected, the campaign's two
/// wingmen's seats under each, and the scenery standing more than a metre
/// over the floor round them (boxes, and polygons' faces in plan), written
/// as JSON to `MERCS_R14_PLAN_OUT` (a folder) for a plan drawn from it.
#[cfg(feature = "instruments")]
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ and MERCS_R14_PLAN_OUT"]
fn openings_in_plan() {
    use mercs_sim::spawn_beside::SpawnPlacement;
    use mercs_sim::spawn_clear::SpawnClear;
    // An instrument, not a check: the archive run names no folder for it, so
    // it says which one it needs and returns, as L11's cave test does.
    let Ok(out) = std::env::var("MERCS_R14_PLAN_OUT") else {
        println!(
            "R14 openings in plan: MERCS_R14_PLAN_OUT names no folder; \
             name one to write the plan's JSON from the openings"
        );
        return;
    };
    let out = std::path::PathBuf::from(out);
    let bytes = archive();
    std::fs::create_dir_all(&out).expect("the folder");
    let scenes: Vec<String> = std::env::var("MERCS_R14_SCENES").map_or_else(
        |_| {
            ["gra3scn1", "med1scn1", "bet1scn1", "mcc1scn1", "wol1scn1"]
                .iter()
                .map(|s| (*s).to_owned())
                .collect()
        },
        |v| v.split(',').map(str::to_owned).collect(),
    );
    let resources = assembly::bwd_resources(&bytes);
    for scene in &scenes {
        let closure = assembly::closure_of(&resources, scene);
        let mut json = format!("{{\"scene\": \"{scene}\", \"frames\": {{");
        let mut region = (
            f32::INFINITY,
            f32::INFINITY,
            f32::NEG_INFINITY,
            f32::NEG_INFINITY,
        );
        let mut kept = None;
        for (n, frame) in [FormationFrame::Unconverted, FormationFrame::Scene]
            .into_iter()
            .enumerate()
        {
            let (mut runtime, report, _) = assemble(&bytes, scene, frame).expect("assembles");
            mercs_app::geometry::measure_actors(&bytes, &mut runtime, &report);
            mercs_app::world::assemble(&bytes, &closure).install(&mut runtime, &report.statics);
            runtime.spawn_placement = SpawnPlacement::Beside;
            runtime.spawn_clear = SpawnClear::Geometry;
            let places = |runtime: &MissionRuntime| -> Vec<String> {
                std::iter::once(&runtime.pilots[0].mech)
                    .chain(runtime.ai.iter().map(|a| &a.mech))
                    .map(|m| plan_place(m.position, m.heading_degrees))
                    .collect()
            };
            let authored = places(&runtime);
            let seats: Vec<String> = report
                .player_formation
                .map(|joining| {
                    (0..2)
                        .filter_map(|nth| joining.seat(nth))
                        .map(|(_, p)| {
                            plan_place(
                                mercs_sim::movement::Vector3 {
                                    x: p.x,
                                    y: p.y,
                                    z: p.z,
                                },
                                p.heading_degrees,
                            )
                        })
                        .collect()
                })
                .unwrap_or_default();
            runtime.step(&mercs_sim::mech::MechInput::default());
            let started = places(&runtime);
            for m in
                std::iter::once(&runtime.pilots[0].mech).chain(runtime.ai.iter().map(|a| &a.mech))
            {
                region.0 = region.0.min(m.position.x);
                region.1 = region.1.min(m.position.z);
                region.2 = region.2.max(m.position.x);
                region.3 = region.3.max(m.position.z);
            }
            let labels: Vec<String> = std::iter::once("player".to_owned())
                .chain(runtime.ai.iter().map(|a| {
                    let label = report
                        .actor_labels
                        .get(a.actor_index)
                        .cloned()
                        .unwrap_or_default();
                    let chassis = report
                        .actor_chassis
                        .get(a.actor_index)
                        .cloned()
                        .unwrap_or_default();
                    format!("{} ({chassis}) g{}", label.trim(), a.group).replace('"', "")
                }))
                .collect();
            json += &format!(
                "{}\"{frame:?}\": {{\"labels\": [{}], \"authored\": [{}], \"started\": [{}], \"seats\": [{}]}}",
                if n > 0 { ", " } else { "" },
                labels
                    .iter()
                    .map(|l| format!("\"{l}\""))
                    .collect::<Vec<_>>()
                    .join(", "),
                authored.join(", "),
                started.join(", "),
                seats.join(", ")
            );
            kept = Some(runtime);
        }
        let runtime = kept.expect("assembled");
        // Scenery about the actors, 150 m round, standing over the floor.
        let margin = 15_000.0;
        let (x0, z0, x1, z1) = (
            region.0 - margin,
            region.1 - margin,
            region.2 + margin,
            region.3 + margin,
        );
        let near = |t: &mercs_sim::projectiles::Target| {
            t.max.x >= x0 && t.min.x <= x1 && t.max.z >= z0 && t.min.z <= z1 && t.max.y > 100.0
        };
        let boxes: Vec<String> = runtime
            .scenery
            .iter()
            .filter(|t| t.polygons.is_none() && near(t))
            .map(|t| {
                format!(
                    "[{:.1}, {:.1}, {:.1}, {:.1}, {:.1}]",
                    t.min.x / 100.0,
                    t.min.z / 100.0,
                    t.max.x / 100.0,
                    t.max.z / 100.0,
                    t.max.y / 100.0
                )
            })
            .collect();
        let mut faces = Vec::new();
        for t in runtime.scenery.iter().filter(|t| near(t)) {
            let Some(range) = t.polygons else { continue };
            for [a, b, c] in runtime
                .scenery_polygons
                .iter()
                .skip(range.start as usize)
                .take(range.count as usize)
            {
                let top = a.y.max(b.y).max(c.y);
                if top < 100.0 {
                    continue;
                }
                faces.push(format!(
                    "[{:.1}, {:.1}, {:.1}, {:.1}, {:.1}, {:.1}, {:.1}]",
                    a.x / 100.0,
                    a.z / 100.0,
                    b.x / 100.0,
                    b.z / 100.0,
                    c.x / 100.0,
                    c.z / 100.0,
                    top / 100.0
                ));
            }
        }
        json += &format!(
            "}}, \"boxes\": [{}], \"faces\": [{}]}}",
            boxes.join(", "),
            faces.join(", ")
        );
        std::fs::write(out.join(format!("{scene}.json")), json).expect("written");
        println!("{scene}: plan written");
    }
}
