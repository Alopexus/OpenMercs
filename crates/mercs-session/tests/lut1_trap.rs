//! **Luthien's first trap, flown** (`lut1scn1`, `RULE` version 146, ADR
//! 0309; `mercs_sim::trap_markers`): the dummy Atlases die to the Smoke
//! Jaguars, and 13 seconds in the two hidden "Boom" groups fire their
//! scripted nukes. Under 146 (both columns) the Boom groups stand on the
//! bait, where the DOS release puts them, and the nukes' 100 m sweep takes
//! the Jaguars round it, while the nuke effect's spreading fire, which
//! would destroy the player at his start, damages nobody; under the rule
//! before, both Windows releases' placement, it lands 1,300 m east and hurts
//! no Jaguar. `TrapMarkers::DosFull` is the DOS release's whole effect, a
//! lever's. Every recording made before 146 replays the rule before; every
//! other scene's nuke keeps its fire (`med1scn1`, the control).
//!
//! Flown headless through the session's own assembly, as a launch builds
//! it, the player at his start unless a case moves him. Needs `MERCS_PRJ`.

// A test may measure by the system's own functions; the crates may not (ADR 0317).
#![allow(clippy::disallowed_methods)]

use mercs_campaign::ruleset::Ruleset;
use mercs_session::{assembly, rules::FlightRules, world_repair};
use mercs_sim::mech::{MechInput, MechState};
use mercs_sim::mission_runtime::MissionRuntime;
use mercs_sim::movement::Vector3;
use mercs_sim::trap_markers::TrapMarkers;

const SCENE: &str = "lut1scn1";
const PRESETS: [(&str, Ruleset); 2] = [
    ("Classic", Ruleset::CLASSIC),
    ("Enhanced", Ruleset::ENHANCED),
];
/// The tick the two nukes fire on, 13.0 s in (both presets, both rules).
const FIRE_TICK: u32 = 2_353;
/// Two seconds after the fire: the sweep has reached its 10,000-unit cap
/// 50 ticks in and the Jaguars round the bait are dead or untouched.
const READ_TICK: u32 = FIRE_TICK + 2 * 181;

fn archive() -> Vec<u8> {
    let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ names the archive");
    std::fs::read(&path).unwrap_or_else(|e| panic!("{path} could not be read: {e}"))
}

fn health(mech: &MechState) -> f32 {
    mech.sections
        .iter()
        .map(|s| s.front_armor.max(0.0) + s.rear_armor.max(0.0) + s.internal.max(0.0))
        .sum()
}

fn distance_m(a: Vector3, b: Vector3) -> f32 {
    ((a.x - b.x).powi(2) + (a.z - b.z).powi(2)).sqrt() / 100.0
}

/// One Jaguar Mech of the opening (groups 3 and 4: the Masakari and the
/// Gladiator by the bait, the Loki beyond).
#[derive(Debug, Clone)]
struct Jaguar {
    label: String,
    at_fire: f32,
    at_read: f32,
    destroyed: bool,
    /// Its distance from the nearer blast centre at the fire, metres.
    from_blast: f32,
}

#[derive(Debug)]
struct Flown {
    fired_at: Option<u32>,
    centres: Vec<Vector3>,
    /// The two bait Atlases' positions.
    bait: Vec<Vector3>,
    jaguars: Vec<Jaguar>,
}

fn fly(bytes: &[u8], rules: &FlightRules) -> Flown {
    let assembled = assembly::assemble(
        bytes,
        &[SCENE.to_owned()],
        None,
        None,
        rules,
        world_repair::options(rules),
    )
    .expect("lut1scn1 assembles");
    let labels = assembled.report.actor_labels.clone();
    let mut runtime: MissionRuntime = assembled.session.runtime;
    let jaguar_slots: Vec<usize> = (0..runtime.ai.len())
        .filter(|&i| matches!(runtime.ai[i].group, 3 | 4))
        .collect();
    let bait: Vec<Vector3> = runtime
        .ai
        .iter()
        .filter(|a| matches!(a.group, 1 | 2))
        .map(|a| a.mech.position)
        .collect();
    let mut flown = Flown {
        fired_at: None,
        centres: Vec::new(),
        bait,
        jaguars: Vec::new(),
    };
    let mut at_fire = vec![0.0; jaguar_slots.len()];
    let mut from_blast = vec![f32::MAX; jaguar_slots.len()];
    let idle = MechInput::default();
    for tick in 0..=READ_TICK {
        let step = runtime.step(&idle);
        if step.nukes_fired > 0 && flown.fired_at.is_none() {
            flown.fired_at = Some(tick);
            flown.centres = runtime.scripted_nukes.iter().map(|n| n.position).collect();
            for (k, &i) in jaguar_slots.iter().enumerate() {
                at_fire[k] = health(&runtime.ai[i].mech);
                from_blast[k] = flown
                    .centres
                    .iter()
                    .map(|c| distance_m(runtime.ai[i].mech.position, *c))
                    .fold(f32::MAX, f32::min);
            }
        }
    }
    flown.jaguars = jaguar_slots
        .iter()
        .enumerate()
        .map(|(k, &i)| Jaguar {
            label: labels[runtime.ai[i].actor_index].clone(),
            at_fire: at_fire[k],
            at_read: health(&runtime.ai[i].mech),
            destroyed: runtime.ai[i].mech.destroyed,
            from_blast: from_blast[k],
        })
        .collect();
    println!("{SCENE}: {flown:?}");
    flown
}

/// **Under 146 the trap goes off on the bait and takes the Jaguars round
/// it**, in both presets: the nukes fire at 13.0 s from the Boom groups'
/// second members, (144, 85) and (271, 85) m as in the DOS data, each 120 m
/// from its dummy Atlas, and the Masakari and the Gladiator, alive and whole at the fire,
/// are destroyed two seconds later.
#[test]
#[ignore = "needs MERCS_PRJ"]
fn the_trap_takes_the_jaguars_round_the_bait_in_both_presets() {
    let bytes = archive();
    for (name, preset) in PRESETS {
        let flown = fly(&bytes, &FlightRules::of(preset));
        assert_eq!(flown.fired_at, Some(FIRE_TICK), "{name}: the timer");
        assert_eq!(flown.centres.len(), 2, "{name}: two nukes");
        for centre in &flown.centres {
            let bait = flown
                .bait
                .iter()
                .map(|b| distance_m(*b, *centre))
                .fold(f32::MAX, f32::min);
            assert!(
                bait < 125.0,
                "{name}: a blast {bait:.0} m from the nearer dummy"
            );
        }
        for label in ["SJ Masakari", "SJ Gladiator"] {
            let jaguar = flown
                .jaguars
                .iter()
                .find(|j| j.label == label)
                .unwrap_or_else(|| panic!("{name}: no {label}"));
            assert!(
                jaguar.at_fire > 800.0,
                "{name}: {jaguar:?} whole at the fire"
            );
            assert!(
                jaguar.destroyed,
                "{name}: {jaguar:?} destroyed by the blast"
            );
        }
    }
}

/// **Under the rule before, both Windows releases' markers, the trap lands
/// 1,300 m east and hurts no Jaguar**, in both presets: what every
/// recording made before 146 replays, and the tester's report.
#[test]
#[ignore = "needs MERCS_PRJ"]
fn under_the_rule_before_the_trap_lands_east_and_hurts_no_jaguar() {
    let bytes = archive();
    for (name, preset) in PRESETS {
        let mut rules = FlightRules::of(preset);
        rules.trap_markers = TrapMarkers::Windows;
        let flown = fly(&bytes, &rules);
        assert_eq!(flown.fired_at, Some(FIRE_TICK), "{name}: the timer");
        for centre in &flown.centres {
            for bait in &flown.bait {
                let metres = distance_m(*bait, *centre);
                assert!(
                    metres > 1_200.0,
                    "{name}: a blast {metres:.0} m from a dummy"
                );
            }
        }
        for jaguar in &flown.jaguars {
            assert!(jaguar.from_blast > 1_000.0, "{name}: {jaguar:?}");
        }
        for label in ["SJ Masakari", "SJ Gladiator"] {
            let jaguar = flown.jaguars.iter().find(|j| j.label == label).unwrap();
            assert!(!jaguar.destroyed, "{name}: {jaguar:?}");
            assert_eq!(
                jaguar.at_read, jaguar.at_fire,
                "{name}: {jaguar:?} untouched"
            );
        }
    }
}

/// A second of the simulation.
const HZ: u32 = 181;

/// What the trap's two damages and everything else took from one Mech, by
/// the ticks they could have: a tick on which it stood inside a sweeping
/// nuke's reach (its radius plus the Mech's collision radius, from the
/// centre the splash measures from) counts to `sweep`; one inside a live
/// effect 22's growing reach whose splash is not withheld, to `fire`;
/// every other tick's loss, to `other` (the Jaguars' weapons, falls).
#[derive(Debug, Clone, Default)]
struct Losses {
    sweep: f32,
    fire: f32,
    other: f32,
    /// The sweep's and the fire's loss, by section (front, rear, internal
    /// summed), in the sections' own order.
    by_section: Vec<f32>,
    /// The first tick a sweep or a damaging fire took anything.
    first_trap_tick: Option<u32>,
}

fn section_points(mech: &MechState) -> Vec<f32> {
    mech.sections
        .iter()
        .map(|s| s.front_armor.max(0.0) + s.rear_armor.max(0.0) + s.internal.max(0.0))
        .collect()
}

fn distance3(a: Vector3, b: Vector3) -> f32 {
    ((a.x - b.x).powi(2) + (a.y - b.y).powi(2) + (a.z - b.z).powi(2)).sqrt()
}

/// Whether `mech` stands inside a live sweep's reach, and inside a live
/// effect 22's reach whose splash still damages, after a step.
fn in_reach(runtime: &MissionRuntime, mech: &MechState) -> (bool, bool) {
    let at = runtime.splash_centre.of(mech);
    let r = mech.spec.collision_radius;
    let sweep = runtime
        .scripted_nukes
        .iter()
        .any(|n| distance3(at, n.position) < n.radius + r);
    let fire = runtime.effects.live().any(|e| {
        e.index == 22
            && !e.splash_withheld
            && distance3(at, e.position)
                < mercs_sim::effects::splash_radius(22, e.elapsed_ticks(), 0.0) + r
    });
    (sweep, fire)
}

impl Losses {
    fn add(&mut self, tick: u32, before: &[f32], after: &[f32], reach: (bool, bool)) {
        if self.by_section.is_empty() {
            self.by_section = vec![0.0; before.len()];
        }
        let lost: Vec<f32> = before
            .iter()
            .zip(after)
            .map(|(b, a)| (b - a).max(0.0))
            .collect();
        let total: f32 = lost.iter().sum();
        if total <= 0.0 {
            return;
        }
        match reach {
            (true, _) => self.sweep += total,
            (false, true) => self.fire += total,
            _ => self.other += total,
        }
        if reach.0 || reach.1 {
            self.first_trap_tick.get_or_insert(tick);
            for (k, l) in lost.iter().enumerate() {
                self.by_section[k] += l;
            }
        }
    }

    fn trap(&self) -> f32 {
        self.sweep + self.fire
    }
}

fn assemble_scene(bytes: &[u8], scene: &str, rules: &FlightRules) -> assembly::Assembled {
    assembly::assemble(
        bytes,
        &[scene.to_owned()],
        None,
        None,
        rules,
        world_repair::options(rules),
    )
    .unwrap_or_else(|| panic!("{scene} assembles"))
}

/// The player's flight under `rules`, `input` held from the first tick,
/// for `seconds`: what he lost and to what, and when he was destroyed.
#[derive(Debug)]
struct PlayerFlight {
    fired_at: Option<u32>,
    from_centres_m: Vec<f32>,
    losses: Losses,
    destroyed_at: Option<u32>,
    points_at_start: f32,
    points_at_end: f32,
    /// Every live effect 22 seen had its splash withheld.
    every_fire_withheld: Option<bool>,
}

fn fly_player(
    bytes: &[u8],
    scene: &str,
    rules: &FlightRules,
    input: &MechInput,
    seconds: u32,
    place: impl Fn(&MissionRuntime) -> Option<Vector3>,
) -> PlayerFlight {
    let mut runtime: MissionRuntime = assemble_scene(bytes, scene, rules).session.runtime;
    let handle = runtime.actor_handles[runtime.pilots[0].actor_index.unwrap()].unwrap();
    if let Some(at) = place(&runtime) {
        assert!(runtime.place_actor(handle, at));
    }
    let points_at_start = health(&runtime.pilots[0].mech);
    let mut flight = PlayerFlight {
        fired_at: None,
        from_centres_m: Vec::new(),
        losses: Losses::default(),
        destroyed_at: None,
        points_at_start,
        points_at_end: points_at_start,
        every_fire_withheld: None,
    };
    for tick in 0..seconds * HZ {
        let before = section_points(&runtime.pilots[0].mech);
        let step = runtime.step(input);
        let mech = &runtime.pilots[0].mech;
        if step.nukes_fired > 0 && flight.fired_at.is_none() {
            flight.fired_at = Some(tick);
            flight.from_centres_m = runtime
                .scripted_nukes
                .iter()
                .map(|n| distance_m(mech.position, n.position))
                .collect();
        }
        for e in runtime.effects.live().filter(|e| e.index == 22) {
            let all = flight.every_fire_withheld.unwrap_or(true);
            flight.every_fire_withheld = Some(all && e.splash_withheld);
        }
        if flight.destroyed_at.is_none() {
            let after = section_points(mech);
            flight
                .losses
                .add(tick, &before, &after, in_reach(&runtime, mech));
            if mech.destroyed {
                flight.destroyed_at = Some(tick);
            }
        }
    }
    flight.points_at_end = health(&runtime.pilots[0].mech);
    flight
}

/// **A player standing at his start takes nothing from the trap**, in both
/// presets (the owner, 20 December: "Trap on the dummies, short blast
/// only"): the blasts land 180 and 211 m from him, past the sweep's 100 m,
/// and the nuke effect's spreading fire, which would reach him 3.4 s after
/// the fire and destroy him (18.3 s, the DOS release's full effect), damages
/// nobody under this rule. He is alive a minute in.
#[test]
#[ignore = "needs MERCS_PRJ"]
fn a_player_standing_at_his_start_takes_nothing_from_the_trap() {
    let bytes = archive();
    for (name, preset) in PRESETS {
        let flight = fly_player(
            &bytes,
            SCENE,
            &FlightRules::of(preset),
            &MechInput::default(),
            60,
            |_| None,
        );
        println!("{name}: {flight:?}");
        assert_eq!(flight.fired_at, Some(FIRE_TICK), "{name}: the timer");
        assert!(
            flight.from_centres_m.iter().all(|m| *m > 150.0),
            "{name}: {flight:?} at his start"
        );
        assert_eq!(flight.losses.trap(), 0.0, "{name}: {flight:?}");
        assert_eq!(flight.destroyed_at, None, "{name}: {flight:?} alive");
    }
}

/// One actor's minute: where it stood at the fire, when it was destroyed,
/// by whom and inside what.
#[derive(Debug, Clone, Default)]
struct ActorLine {
    label: String,
    group: u8,
    from_blast_m: f32,
    collision_m: f32,
    points_at_fire: f32,
    points_at_end: f32,
    destroyed_at: Option<u32>,
    killer: String,
    reach_at_death: &'static str,
}

fn killer_label(runtime: &MissionRuntime, labels: &[String], index: usize) -> String {
    let actor = runtime.ai[index].actor_index;
    let Some(handle) = runtime.actor_handles[actor] else {
        return "no handle".into();
    };
    match runtime.killer_of(handle) {
        None => "not recorded".into(),
        Some(None) => "nobody named (the trap, a fall or a wreck)".into(),
        Some(Some(by)) => runtime
            .actor_handles
            .iter()
            .position(|h| h.is_some_and(|h| u32::from(h.0) == by))
            .map_or(format!("handle {by}"), |i| {
                if runtime.pilots[0].actor_index == Some(i) {
                    "the player".into()
                } else {
                    labels[i].clone()
                }
            }),
    }
}

/// Fly `scene` under `rules` for `seconds` with `input`, recording every AI
/// actor's line and the player's flight.
fn fly_census(
    bytes: &[u8],
    scene: &str,
    rules: &FlightRules,
    input: &MechInput,
    seconds: u32,
    place: impl Fn(&MissionRuntime) -> Option<Vector3>,
) -> (PlayerFlight, Vec<ActorLine>, u8) {
    let assembled = assemble_scene(bytes, scene, rules);
    let labels = assembled.report.actor_labels.clone();
    let player_group = assembled.report.player_group;
    let mut runtime: MissionRuntime = assembled.session.runtime;
    let handle = runtime.actor_handles[runtime.pilots[0].actor_index.unwrap()].unwrap();
    if let Some(at) = place(&runtime) {
        assert!(runtime.place_actor(handle, at));
    }
    let mut lines: Vec<ActorLine> = (0..runtime.ai.len())
        .map(|i| ActorLine {
            label: labels[runtime.ai[i].actor_index].clone(),
            group: runtime.ai[i].group,
            collision_m: runtime.ai[i].mech.spec.collision_radius / 100.0,
            from_blast_m: f32::NAN,
            ..ActorLine::default()
        })
        .collect();
    let start = health(&runtime.pilots[0].mech);
    let mut flight = PlayerFlight {
        fired_at: None,
        from_centres_m: Vec::new(),
        losses: Losses::default(),
        destroyed_at: None,
        points_at_start: start,
        points_at_end: start,
        every_fire_withheld: None,
    };
    for tick in 0..seconds * HZ {
        let before = section_points(&runtime.pilots[0].mech);
        let step = runtime.step(input);
        if step.nukes_fired > 0 && flight.fired_at.is_none() {
            flight.fired_at = Some(tick);
            let p = runtime.pilots[0].mech.position;
            flight.from_centres_m = runtime
                .scripted_nukes
                .iter()
                .map(|n| distance_m(p, n.position))
                .collect();
            for (i, line) in lines.iter_mut().enumerate() {
                let m = &runtime.ai[i].mech;
                line.points_at_fire = health(m);
                line.from_blast_m = runtime
                    .scripted_nukes
                    .iter()
                    .map(|n| distance_m(m.position, n.position))
                    .fold(f32::MAX, f32::min);
            }
        }
        for e in runtime.effects.live().filter(|e| e.index == 22) {
            let all = flight.every_fire_withheld.unwrap_or(true);
            flight.every_fire_withheld = Some(all && e.splash_withheld);
        }
        let mech = &runtime.pilots[0].mech;
        if flight.destroyed_at.is_none() {
            let after = section_points(mech);
            flight
                .losses
                .add(tick, &before, &after, in_reach(&runtime, mech));
            if mech.destroyed {
                flight.destroyed_at = Some(tick);
            }
        }
        for (i, line) in lines.iter_mut().enumerate() {
            if line.destroyed_at.is_none() && runtime.ai[i].mech.destroyed {
                line.destroyed_at = Some(tick);
                line.killer = killer_label(&runtime, &labels, i);
                line.reach_at_death = match in_reach(&runtime, &runtime.ai[i].mech) {
                    (true, _) => "inside the sweep",
                    (false, true) => "inside the fire",
                    _ => "outside both",
                };
            }
        }
    }
    flight.points_at_end = health(&runtime.pilots[0].mech);
    for (i, line) in lines.iter_mut().enumerate() {
        line.points_at_end = health(&runtime.ai[i].mech);
    }
    (flight, lines, player_group)
}

fn seconds(tick: Option<u32>) -> String {
    tick.map_or("-".into(), |t| format!("{:.2} s", t as f32 / HZ as f32))
}

fn player_row(case: &str, flight: &PlayerFlight) -> String {
    let l = &flight.losses;
    let sections: Vec<String> = l.by_section.iter().map(|v| format!("{v:.0}")).collect();
    format!(
        "{case}: from the centres at the fire {} m; trap {:.0} (sweep {:.0}, fire {:.0}; by section [{}]; first {}), other {:.0}; {} of {:.0} left; {}",
        flight
            .from_centres_m
            .iter()
            .map(|m| format!("{m:.0}"))
            .collect::<Vec<_>>()
            .join(" / "),
        l.trap(),
        l.sweep,
        l.fire,
        sections.join(" "),
        seconds(l.first_trap_tick),
        l.other,
        flight.points_at_end,
        flight.points_at_start,
        match flight.destroyed_at {
            Some(t) => format!("DESTROYED at {}", seconds(Some(t))),
            None => "alive".into(),
        }
    )
}

const RULES: [(&str, TrapMarkers); 3] = [
    ("146 short blast", TrapMarkers::Dos),
    ("DOS full effect", TrapMarkers::DosFull),
    ("Windows markers", TrapMarkers::Windows),
];

/// **The table the owner reads** (a diagnostic): under the columns' rule,
/// the DOS release's whole effect and the Windows markers, both presets, the
/// first minute: every AI actor's fate, and the player's damage from the
/// trap in each case (idle at his start, full throttle forward, full
/// throttle reverse, half throttle forward, standing beside each dummy).
#[test]
#[ignore = "needs MERCS_PRJ; a diagnostic"]
fn diagnostic_the_trap_table() {
    let bytes = archive();
    for (rule_name, rule) in RULES {
        for (name, preset) in PRESETS {
            let mut rules = FlightRules::of(preset);
            rules.trap_markers = rule;
            let cases: [(&str, f32, bool, Option<u8>); 6] = [
                ("standing at his start", 0.0, false, None),
                ("full throttle forward", 1.0, false, None),
                ("full throttle reverse", 1.0, true, None),
                ("half throttle forward", 0.5, false, None),
                ("beside the group 1 dummy", 0.0, false, Some(1)),
                ("beside the group 2 dummy", 0.0, false, Some(2)),
            ];
            for (case, throttle, reverse, beside) in cases {
                let input = MechInput {
                    throttle,
                    reverse,
                    ..MechInput::default()
                };
                let place = |runtime: &MissionRuntime| {
                    let group = beside?;
                    let d = runtime.ai.iter().find(|a| a.group == group)?.mech.position;
                    Some(Vector3 {
                        z: d.z + 2_000.0,
                        ..d
                    })
                };
                let (flight, lines, player_group) =
                    fly_census(&bytes, SCENE, &rules, &input, 60, place);
                assert!(flight.fired_at.is_some(), "the trap fires");
                println!("TABLE {rule_name} | {name} | {}", player_row(case, &flight));
                if case != "standing at his start" {
                    continue;
                }
                for line in &lines {
                    let side = if line.group == player_group {
                        "lancemate"
                    } else {
                        ""
                    };
                    println!(
                        "ACTOR {rule_name} | {name} | group {} {} {side} | {:.0} m from the nearer blast, radius {:.1} m | {:.0} points at the fire, {:.0} at 60 s | destroyed {} by {} ({})",
                        line.group,
                        line.label,
                        line.from_blast_m,
                        line.collision_m,
                        line.points_at_fire,
                        line.points_at_end,
                        seconds(line.destroyed_at),
                        if line.destroyed_at.is_some() {
                            line.killer.as_str()
                        } else {
                            "-"
                        },
                        if line.destroyed_at.is_some() {
                            line.reach_at_death
                        } else {
                            "-"
                        },
                    );
                }
            }
        }
    }
}

/// **How far the sweep reaches**, a diagnostic: 10,000 units plus the
/// target's collision radius, measured from the centre the splash measures
/// from, against the player's Mech and every Jaguar's.
#[test]
#[ignore = "needs MERCS_PRJ; a diagnostic"]
fn diagnostic_the_sweeps_reach() {
    let bytes = archive();
    for (name, preset) in PRESETS {
        let rules = FlightRules::of(preset);
        let assembled = assemble_scene(&bytes, SCENE, &rules);
        let labels = assembled.report.actor_labels.clone();
        let runtime = assembled.session.runtime;
        let p = &runtime.pilots[0].mech;
        let lift = |m: &MechState| (runtime.splash_centre.of(m).y - m.position.y) / 100.0;
        println!(
            "REACH {name} | the player's {} | collision radius {:.2} m, centre {:.2} m above his feet | sweep reach {:.2} m",
            assembled.report.player_chassis,
            p.spec.collision_radius / 100.0,
            lift(p),
            (mercs_sim::mission_runtime::SCRIPTED_NUKE_RADIUS_CAP + p.spec.collision_radius)
                / 100.0
        );
        for a in runtime.ai.iter().filter(|a| matches!(a.group, 3..=7)) {
            println!(
                "REACH {name} | group {} {} | collision radius {:.2} m, centre {:.2} m above its feet | sweep reach {:.2} m",
                a.group,
                labels[a.actor_index],
                a.mech.spec.collision_radius / 100.0,
                lift(&a.mech),
                (mercs_sim::mission_runtime::SCRIPTED_NUKE_RADIUS_CAP
                    + a.mech.spec.collision_radius)
                    / 100.0
            );
        }
    }
}

/// **The mission as a whole, the player idle** (a diagnostic): five minutes
/// or the mission's end, under the columns' rule and the Windows markers,
/// both presets: every 30 s the actors standing in each group and the
/// player's points; at the end every actor's fate.
#[test]
#[ignore = "needs MERCS_PRJ; a diagnostic"]
fn diagnostic_the_mission_with_the_player_idle() {
    let bytes = archive();
    for (rule_name, rule) in [RULES[0], RULES[2]] {
        for (name, preset) in PRESETS {
            let mut rules = FlightRules::of(preset);
            rules.trap_markers = rule;
            let assembled = assemble_scene(&bytes, SCENE, &rules);
            let labels = assembled.report.actor_labels.clone();
            let player_group = assembled.report.player_group;
            let mut runtime: MissionRuntime = assembled.session.runtime;
            let mut died: Vec<Option<(u32, String)>> = vec![None; runtime.ai.len()];
            let starts: Vec<Vector3> = runtime.ai.iter().map(|a| a.mech.position).collect();
            let mut player_dead = None;
            let mut ended = None;
            let idle = MechInput::default();
            for tick in 0..300 * HZ {
                runtime.step(&idle);
                for (i, fate) in died.iter_mut().enumerate() {
                    if fate.is_none() && runtime.ai[i].mech.destroyed {
                        *fate = Some((tick, killer_label(&runtime, &labels, i)));
                    }
                }
                if player_dead.is_none() && runtime.pilots[0].mech.destroyed {
                    player_dead = Some(tick);
                }
                if (tick + 1) % (30 * HZ) == 0 || runtime.mission.outcome().is_some() {
                    let mut groups: std::collections::BTreeMap<u8, (usize, usize)> =
                        Default::default();
                    for a in &runtime.ai {
                        let g = groups.entry(a.group).or_default();
                        g.1 += 1;
                        g.0 += usize::from(!a.mech.destroyed);
                    }
                    let standing: Vec<String> = groups
                        .iter()
                        .map(|(g, (alive, all))| format!("g{g} {alive}/{all}"))
                        .collect();
                    println!(
                        "MISSION {rule_name} | {name} | {:.0} s | player {:.0} points{} | standing {}",
                        (tick + 1) as f32 / HZ as f32,
                        health(&runtime.pilots[0].mech),
                        if runtime.pilots[0].mech.destroyed {
                            " DESTROYED"
                        } else {
                            ""
                        },
                        standing.join(", ")
                    );
                }
                if let Some(outcome) = runtime.mission.outcome() {
                    ended = Some((tick, outcome));
                    break;
                }
            }
            println!(
                "MISSION {rule_name} | {name} | ended {:?}; player destroyed {}",
                ended.map(|(t, o)| (seconds(Some(t)), o)),
                seconds(player_dead)
            );
            let p = runtime.pilots[0].mech.position;
            for (i, a) in runtime.ai.iter().enumerate() {
                println!(
                    "MISSION {rule_name} | {name} | group {}{} {} | moved {:.0} m, {:.0} m from the player, {:.0} points | {}",
                    a.group,
                    if a.group == player_group {
                        " (lancemate)"
                    } else {
                        ""
                    },
                    labels[a.actor_index],
                    distance_m(starts[i], a.mech.position),
                    distance_m(p, a.mech.position),
                    health(&a.mech),
                    match &died[i] {
                        Some((t, by)) => format!("destroyed {} by {by}", seconds(Some(*t))),
                        None => "standing".into(),
                    }
                );
            }
        }
    }
}

/// When each of the five scenes' scripted nukes first fires with the
/// player idle at his start (a diagnostic, to choose the control).
#[test]
#[ignore = "needs MERCS_PRJ; a diagnostic"]
fn diagnostic_when_each_scenes_nuke_fires() {
    let bytes = archive();
    for scene in ["lut1scn1", "med1scn1", "sig2scn1", "spa3scn1", "wol1scn1"] {
        let rules = FlightRules::of(Ruleset::ENHANCED);
        let mut runtime: MissionRuntime = assemble_scene(&bytes, scene, &rules).session.runtime;
        let idle = MechInput::default();
        let mut fired = None;
        for tick in 0..300 * HZ {
            if runtime.step(&idle).nukes_fired > 0 {
                let p = runtime.pilots[0].mech.position;
                let from: Vec<String> = runtime
                    .scripted_nukes
                    .iter()
                    .map(|n| format!("{:.0}", distance_m(p, n.position)))
                    .collect();
                fired = Some((tick, from.join(" / ")));
                break;
            }
        }
        println!(
            "FIRES {scene}: {:?}, sweep-only groups {:?}",
            fired.map(|(t, f)| (seconds(Some(t)), f)),
            runtime.sweep_only_nuke_groups
        );
    }
}

/// **Another scene's nuke keeps its spreading fire, as before** (the
/// control), both presets: `med1scn1`'s scripted nuke fires 176 s into a
/// flight with the player idle at his start, 230 m from him, past its sweep,
/// and its effect 22's own splash reaches him and takes his points, its
/// splash never withheld. Under the columns' rule, the Windows markers and
/// the DOS release's whole effect his flight is the same to the point: the
/// rule names no group of that scene.
#[test]
#[ignore = "needs MERCS_PRJ"]
fn another_scenes_nuke_keeps_its_spreading_fire() {
    let bytes = archive();
    for (name, preset) in PRESETS {
        let flown: Vec<PlayerFlight> =
            [TrapMarkers::Dos, TrapMarkers::Windows, TrapMarkers::DosFull]
                .into_iter()
                .map(|rule| {
                    let mut rules = FlightRules::of(preset);
                    rules.trap_markers = rule;
                    fly_player(
                        &bytes,
                        "med1scn1",
                        &rules,
                        &MechInput::default(),
                        200,
                        |_| None,
                    )
                })
                .collect();
        let columns = &flown[0];
        println!("{name}: {columns:?}");
        assert!(columns.fired_at.is_some(), "{name}: med1's nuke fires");
        assert!(
            columns.from_centres_m.iter().all(|m| *m > 150.0),
            "{name}: {columns:?} past the sweep"
        );
        assert_eq!(
            columns.every_fire_withheld,
            Some(false),
            "{name}: its splash kept"
        );
        assert!(
            columns.losses.fire > 100.0,
            "{name}: {columns:?} burnt by the fire"
        );
        for other in &flown[1..] {
            assert_eq!(
                (
                    other.fired_at,
                    other.destroyed_at,
                    other.points_at_end,
                    other.losses.fire
                ),
                (
                    columns.fired_at,
                    columns.destroyed_at,
                    columns.points_at_end,
                    columns.losses.fire
                ),
                "{name}: the same flight under every trap rule"
            );
        }
    }
}

/// **The DOS release's whole effect stays a lever's**
/// (`MERCS_TRAP_MARKERS=full`), both presets: with the nuke effect's
/// splash kept, the spreading fire reaches the player standing at his start
/// 3.4 s after the fire and destroys him, as the trap on its bait did
/// before the short blast.
#[test]
#[ignore = "needs MERCS_PRJ"]
fn the_dos_releases_whole_effect_destroys_a_player_at_his_start() {
    let bytes = archive();
    for (name, preset) in PRESETS {
        let mut rules = FlightRules::of(preset);
        rules.trap_markers = TrapMarkers::DosFull;
        let flight = fly_player(&bytes, SCENE, &rules, &MechInput::default(), 30, |_| None);
        println!("{name}: {flight:?}");
        assert_eq!(flight.fired_at, Some(FIRE_TICK), "{name}: the timer");
        assert_eq!(
            flight.every_fire_withheld,
            Some(false),
            "{name}: its splash kept"
        );
        assert_eq!(flight.losses.sweep, 0.0, "{name}: past the sweep");
        assert!(flight.losses.fire > 0.0, "{name}: {flight:?}");
        assert!(
            flight.destroyed_at.is_some(),
            "{name}: {flight:?} destroyed"
        );
    }
}
