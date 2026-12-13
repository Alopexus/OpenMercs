//! **The player's group keys, `;` and the promoted trigger in an Atlas**
//! (`RULE` 129, ADR 0241's amendment of 2026-12-08): what opens at the
//! press, at each recycle while the key is held, after the release and a
//! second press, and the heat, under Classic (the sweep) and Classic with
//! `group_keys` set to the walk (the rule before, a Custom ruleset).
//!
//! Archive test: `MERCS_PRJ` names the archive; `MERCS_GROUP_KEYS_SCENE`
//! picks the scene (the first mission scene by default).
//!
//! ```text
//! cargo test --release -p mercs-session --test group_keys -- --ignored --nocapture
//! ```

use mercs_campaign::ruleset::{GroupKeys, Rules, Ruleset};
use mercs_session::assembly;
use mercs_session::rules::FlightRules;
use mercs_sim::mech::MechInput;
use mercs_sim::mission_runtime::MissionRuntime;

/// Ticks a second.
const SECOND: i32 = 181;

fn archive() -> Vec<u8> {
    let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ names the archive");
    std::fs::read(&path).expect("the archive")
}

/// `scene` as a flight under `ruleset` starts it, the player in an Atlas.
fn mission(bytes: &[u8], scene: &str, ruleset: Ruleset) -> MissionRuntime {
    let rules = FlightRules::of(ruleset);
    let repairs = mercs_session::world_repair::options(&rules);
    let arguments = vec![scene.to_owned(), "--mech".to_owned(), "atl01std".to_owned()];
    let assembly::Started {
        mut runtime,
        mut report,
        world,
        scene,
        closure,
        ..
    } = assembly::start(bytes, &arguments, None, &rules, repairs, &mut ()).expect("scene");
    let effects = assembly::bind_effects(bytes, &closure, &world);
    let _ = assembly::configure(
        bytes,
        &mut runtime,
        &mut report,
        &closure,
        &scene,
        &None,
        &rules,
        &effects,
    );
    let _ = assembly::install_world(&world, &mut runtime, &report, &closure, &scene, &rules);
    let _ = assembly::install_roof_tiers(&scene, &world, &mut runtime, &rules);
    assembly::review_levers(&mut runtime);
    // Nothing shoots the player in the window, and nothing moves him.
    for actor in &mut runtime.ai {
        actor.mech.slots.clear();
    }
    runtime
}

fn name(runtime: &MissionRuntime, slot: usize) -> String {
    let mount = &runtime.pilots[0].mech.slots[slot].mount;
    mount
        .catalog_index
        .and_then(mercs_sim::weapon_catalog::entry_at)
        .map_or_else(|| "?".to_owned(), |e| e.name.trim().to_owned())
}

/// One way of firing: what the input holds while the key is down.
#[derive(Clone, Copy)]
enum Way {
    Key(u8),
    Semicolon,
    Trigger,
}

/// Fly the press, the hold, the release and a second press; print each
/// cycle's opening (a cycle's first shot) by tick and slot, and the heat.
fn fly(runtime: &mut MissionRuntime, way: Way, label: &str) -> (Vec<(i32, usize)>, f32) {
    let held = |down: bool| {
        let mut input = MechInput::default();
        if down {
            match way {
                Way::Key(g) => input.fire_group = Some(g),
                Way::Semicolon => input.fire_current_group = true,
                Way::Trigger => input.fire = true,
            }
        }
        input
    };
    runtime.pilots[0].chain_fire = !matches!(way, Way::Trigger);
    // Settle: every weapon ready, the heat down.
    for _ in 0..30 * SECOND {
        runtime.step(&held(false));
    }
    let heat_before = runtime.pilots[0].mech.heat.current;
    let mut opened = Vec::new();
    let mut peak = heat_before;
    println!("{label}: cursor {:?}", runtime.pilots[0].mech.group_cursor);
    // A tap (one tick) and 4 s up; held 3 s; up 3 s; pressed 0.5 s; up 2 s.
    // Each phase's cycles counted by slot (a cycle by its first shot, which
    // leaves at the class's cadence, so a cycle opened in a phase's last
    // ticks counts in the next).
    let script = [
        ("tap", true, 1),
        ("up", false, 4 * SECOND),
        ("held 3 s", true, 3 * SECOND),
        ("up", false, 3 * SECOND),
        ("press 0.5 s", true, SECOND / 2),
        ("up", false, 2 * SECOND),
    ];
    let mut tick = 0;
    for (phase, down, ticks) in script {
        let mut counts = std::collections::BTreeMap::<usize, usize>::new();
        let start = runtime.pilots[0].mech.heat.current;
        let mut top = start;
        for _ in 0..ticks {
            runtime.step(&held(down));
            for shot in &runtime.pilots[0].mech.last_shots {
                if shot.first_of_cycle {
                    opened.push((tick, shot.slot));
                    *counts.entry(shot.slot).or_default() += 1;
                }
            }
            top = top.max(runtime.pilots[0].mech.heat.current);
            tick += 1;
        }
        peak = peak.max(top);
        println!(
            "  {phase:>11}: cycles {:?}; heat {start:.1} -> top {top:.1}; shut down {}; cursor {:?}",
            counts
                .iter()
                .map(|(s, n)| format!("{s}:{}x{n}", name(runtime, *s)))
                .collect::<Vec<_>>(),
            runtime.pilots[0].mech.heat.shut_down,
            runtime.pilots[0].mech.group_cursor
        );
    }
    (opened, peak - heat_before)
}

#[test]
#[ignore = "archive measure"]
fn an_atlas_group_under_both_rules() {
    let bytes = archive();
    let scene = std::env::var("MERCS_GROUP_KEYS_SCENE").unwrap_or_else(|_| {
        let resources = mercs_assets::mission_runtime::bwd_resources(&bytes);
        let mut scenes = mercs_assets::mission_runtime::mission_scenes(&resources);
        scenes.sort();
        scenes[0].clone()
    });
    let walk = Ruleset {
        rules: Rules {
            group_keys: GroupKeys::Walk,
            ..Rules::CLASSIC
        },
        ..Ruleset::CLASSIC
    };
    // 129's own row pinned by the field: Classic's column was 133's cursor
    // and is 134's toggle (ADR 0260, 0266), whose group key under chain
    // fire fires one weapon a press; 129's sweep is `MERCS_GROUP_KEYS=sweep`.
    let sweep = Ruleset {
        rules: Rules {
            group_keys: GroupKeys::Sweep,
            ..Rules::CLASSIC
        },
        ..Ruleset::CLASSIC
    };
    for (label, ruleset) in [
        ("Classic, sweep (129)", sweep),
        ("Classic, walk (before)", walk),
    ] {
        let runtime = mission(&bytes, &scene, ruleset);
        println!(
            "== {scene}, {label}: runtime.group_keys {:?}",
            runtime.group_keys
        );
        let slots = runtime.pilots[0].mech.slots.len();
        for slot in 0..slots {
            let s = &runtime.pilots[0].mech.slots[slot];
            println!(
                "  slot {slot}: {} group {} repeats {} recycle {} cycle {}x{} heat/shot {:.1} selectable {}",
                name(&runtime, slot),
                s.mount.group,
                s.mount.class.repeats_on_hold,
                s.mount.class.recycle_ticks,
                s.mount.class.projectiles_per_cycle,
                s.mount.class.cadence_ticks,
                s.mount.class.heat_per_shot,
                s.mount.class.player_selectable
            );
        }
        let mut groups: Vec<u8> = runtime.pilots[0]
            .mech
            .slots
            .iter()
            .map(|s| s.mount.group)
            .collect();
        groups.sort_unstable();
        groups.dedup();
        for group in groups {
            let mut runtime = mission(&bytes, &scene, ruleset);
            fly(
                &mut runtime,
                Way::Key(group),
                &format!("{label}, group key {}", group + 1),
            );
        }
        // `;` and the promoted trigger with the cursor in the largest group.
        let largest = {
            let mech = &runtime.pilots[0].mech;
            (0..3u8)
                .max_by_key(|g| mech.slots.iter().filter(|s| s.mount.group == *g).count())
                .unwrap_or(0)
        };
        for (way, what) in [
            (Way::Semicolon, "`;`"),
            (Way::Trigger, "the trigger, group fire"),
        ] {
            let mut runtime = mission(&bytes, &scene, ruleset);
            runtime.pilots[0].mech.group_cursor =
                runtime.pilots[0].mech.first_selectable_in(largest);
            fly(
                &mut runtime,
                way,
                &format!("{label}, {what}, cursor in group {}", largest + 1),
            );
        }
    }
}
