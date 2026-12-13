// R17: spa3's pace (the owner's Q2 of stage 11: "the absurd speed that
// everything moves at on spa3 in particular, it also affects spa1 and
// spa2"). A measurement, printed: no window, the client's own mission build.
//
// R17_MODE chooses what:
// - `table` (default): for each scene of R17_SCENES (default spa1scn1,
//   spa2scn1, spa3scn1, sig2scn1, lut4scn1) under both presets, at both
//   builds' pace (`original`) and the column's: the map's gravity, its
//   multiplier and climb divisor, the gravity movement is divided by, and
//   the Catapult the flight builds, stepped alone on flat ground, its top
//   speed, the ticks to 90% of it, its turn at rest and at speed, a
//   one-second and a full-charge jump from rest (top, time in the air,
//   landing speed), a one-second jump at a run (its range) and a fall from
//   30 m; then every AI actor's chassis, class, movement and top speed at
//   full throttle (stepped alone the same way) and jet top speed in plan;
//   then every weapon aboard, its projectile speed and whether it falls.
// - `flight`: each recording of R17_FLIGHTS (`;`-separated) replayed as
//   `--replay-check` does, R17_RULE=asflown (default)|original|ground|<2..99>
//   laid over it (a trial: the replay then parts from its checkpoints;
//   where it parts is printed), with the player's and every AI actor's
//   speeds over the ground: the fastest, the median and mean while moving,
//   the share of moving time over 20 m/s, the distance covered, and the
//   player's airborne spells (count, highest rise, longest range and
//   time), every hostile's death tick and the mission's end.
// - `ending`: spa3scn1 under both presets at R17_RULE (default ground),
//   the player idle at his start: when each AI first comes within 100 m and
//   first hits him, then the three hostile Mechs (the player's records 1, 3
//   and 4) destroyed from tick R17_KILL_FROM (default 400) as G13's script does, and the mission's
//   end.
use super::*;
use mercs_app::input::ActionState;
use mercs_app::runner::Simulation;
use mercs_sim::mech::{MechInput, MechState};
use mercs_sim::mission::Status;
use mercs_sim::movement::{
    CLASSIC_THROTTLE_FULL_SCALE, ClassicGravity, Vector3 as V3, classic_movement_capacity,
};
use mercs_sim::spa3_pace::Spa3Pace;

/// The original's clock, ticks a second (`docs/behavior/simulation-clock.md`).
const TICKS_PER_SECOND: f32 = 182.016_75;

/// Units a tick to metres a second (a unit is a centimetre).
fn ms(units_per_tick: f32) -> f32 {
    units_per_tick * TICKS_PER_SECOND / 100.0
}

fn seconds(ticks: i32) -> f32 {
    ticks as f32 / TICKS_PER_SECOND
}

fn rule_of(word: &str) -> Option<mercs_campaign::ruleset::Spa3Pace> {
    use mercs_campaign::ruleset::Spa3Pace as P;
    match word {
        "original" => Some(P::Original),
        "ground" => Some(P::Ground),
        "asflown" | "column" => None,
        p => p.parse::<u8>().ok().map(P::Percent),
    }
}

fn sim_rule(rule: mercs_campaign::ruleset::Spa3Pace) -> Spa3Pace {
    use mercs_campaign::ruleset::Spa3Pace as P;
    match rule {
        P::Original => Spa3Pace::Original,
        P::Ground => Spa3Pace::Ground,
        P::Percent(p) => Spa3Pace::Percent(p),
    }
}

/// The scene under a preset, the Catapult flown, with `pace` laid over the
/// column's (none: the column's).
fn build(
    bytes: &[u8],
    scene: &str,
    classic: bool,
    pace: Option<mercs_campaign::ruleset::Spa3Pace>,
) -> crate::Client {
    use mercs_campaign::ruleset::Ruleset;
    let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ");
    let mut ruleset = if classic {
        Ruleset::CLASSIC
    } else {
        Ruleset::ENHANCED
    };
    if let Some(pace) = pace {
        ruleset.rules.spa3_pace = pace;
    }
    crate::campaign::pin_ruleset(Some(ruleset));
    let arguments = [scene, "--mech", "catapult"].map(String::from);
    let sound = crate::audio::SoundHost::null(bytes);
    let built = crate::build_mission(
        bytes,
        &path,
        &arguments,
        Some("catapult".into()),
        None,
        sound,
    );
    crate::campaign::pin_ruleset(None);
    built.unwrap_or_else(|| panic!("{scene} builds")).client
}

/// A fresh copy of `like`'s chassis on `like`'s map, at rest at the origin
/// on flat ground, its capacity divided by `pace` (none: the map's).
fn alone(like: &MechState, map: ClassicGravity, pace: Option<ClassicGravity>) -> MechState {
    let mut m = MechState::new(like.spec.clone(), map);
    m.climb_divisor = like.climb_divisor;
    m.pace = pace;
    m
}

fn plan_speed(m: &MechState) -> f32 {
    m.motion_x.velocity.hypot(m.motion_z.velocity)
}

/// Top speed in plan at full throttle (units a tick) and the ticks to 90%.
fn drive(mut m: MechState) -> (f32, i32) {
    let full = MechInput {
        throttle: 1.0,
        ..MechInput::default()
    };
    let mut speeds = Vec::with_capacity(4_000);
    for _ in 0..4_000 {
        m.step(&full, 1);
        speeds.push(plan_speed(&m));
    }
    let top = speeds.iter().copied().fold(0.0, f32::max);
    let t90 = speeds
        .iter()
        .position(|&s| s >= 0.9 * top)
        .map_or(-1, |t| t as i32 + 1);
    (top, t90)
}

fn wrapped(d: f32) -> f32 {
    let mut d = d % 360.0;
    if d > 180.0 {
        d -= 360.0;
    }
    if d < -180.0 {
        d += 360.0;
    }
    d
}

/// Degrees a second turned over the last second of five at full turn,
/// after `run` ticks at `throttle`.
fn turn(mut m: MechState, throttle: f32, run: i32) -> f32 {
    let drive = MechInput {
        throttle,
        ..MechInput::default()
    };
    for _ in 0..run {
        m.step(&drive, 1);
    }
    let turning = MechInput {
        throttle,
        turn: 1.0,
        ..MechInput::default()
    };
    let mut turned = 0.0;
    for t in 0..910 {
        let before = m.heading_degrees;
        m.step(&turning, 1);
        if t >= 728 {
            turned += wrapped(m.heading_degrees - before);
        }
    }
    turned.abs() * TICKS_PER_SECOND / 182.0
}

/// A jump: `run` ticks at full throttle first, then the jets held `hold`
/// ticks (the throttle held too), then released: (highest rise, ticks in
/// the air, range in plan from take-off to landing, landing speed, units).
fn jump(mut m: MechState, run: i32, hold: i32) -> (f32, i32, f32, f32) {
    let throttle = if run > 0 { 1.0 } else { 0.0 };
    let drive = MechInput {
        throttle,
        ..MechInput::default()
    };
    for _ in 0..run {
        m.step(&drive, 1);
    }
    let start = m.position;
    let (mut top, mut air, mut landing) = (0.0f32, 0, 0.0f32);
    for t in 0..20_000 {
        let input = MechInput {
            throttle,
            jump: t < hold,
            ..MechInput::default()
        };
        let vy = m.motion_y.velocity;
        m.step(&input, 1);
        top = top.max(m.position.y - start.y);
        if m.position.y > start.y + 1.0 {
            air = t + 1;
            landing = vy;
        } else if t > hold.max(5) && air > 0 {
            break;
        }
    }
    let range = (m.position.x - start.x).hypot(m.position.z - start.z);
    (top, air, range, landing)
}

/// A fall from rest `height` units up: (ticks, landing speed).
fn fall(mut m: MechState, height: f32) -> (i32, f32) {
    m.position.y = height;
    m.motion_y.position = height;
    let mut last = 0.0;
    for t in 0..20_000 {
        last = m.motion_y.velocity;
        m.step(&MechInput::default(), 1);
        if m.position.y <= 0.5 {
            return (t + 1, last);
        }
    }
    (-1, last)
}

fn chassis_of(client: &crate::Client, index: usize) -> String {
    client
        .actor_chassis
        .get(index)
        .cloned()
        .unwrap_or_else(|| "?".to_owned())
}

fn table(bytes: &[u8]) {
    let scenes = std::env::var("R17_SCENES")
        .unwrap_or_else(|_| "spa1scn1,spa2scn1,spa3scn1,sig2scn1,lut4scn1".into());
    for scene in scenes.split(',').map(str::trim).filter(|s| !s.is_empty()) {
        for classic in [false, true] {
            let preset = if classic { "Classic" } else { "Enhanced" };
            for (label, pace) in [
                (
                    "original",
                    Some(mercs_campaign::ruleset::Spa3Pace::Original),
                ),
                ("column", None),
            ] {
                let client = build(bytes, scene, classic, pace);
                let rt = &client.runtime;
                let head = format!("R17 {scene} {preset} {label}");
                let divided = rt.pace_gravity.unwrap_or(rt.gravity);
                println!(
                    "{head}: gravity {:.6} a tick2 ({:.3} m/s2), multiplier {:.6}, climb divisor {:.0} (terminal climb {:.2} m/s), movement over {:.6} g ({:?})",
                    rt.gravity.magnitude(),
                    rt.gravity.magnitude() * TICKS_PER_SECOND * TICKS_PER_SECOND / 100.0,
                    rt.gravity.multiplier(),
                    rt.climb_divisor,
                    ms(rt.climb_divisor / 3_620.0),
                    divided.multiplier(),
                    rt.pace_gravity.map(|g| g.multiplier()),
                );
                let player = &rt.pilots[0].mech;
                let me = alone(player, rt.gravity, rt.pace_gravity);
                let capacity = classic_movement_capacity(player.spec.movement, divided);
                let (top, t90) = drive(me.clone());
                let rest = turn(me.clone(), 0.0, 0);
                let moving = turn(me.clone(), 1.0, 2_000);
                let (h1, a1, _, l1) = jump(me.clone(), 0, 181);
                let (hf, af, _, lf) = jump(me.clone(), 0, 1_810);
                let (hr, ar, rr, lr) = jump(me.clone(), 2_000, 181);
                let (ft, fv) = fall(me.clone(), 3_000.0);
                println!(
                    "{head}: player {} movement {} jump {}: full throttle {:.3} u/t ({:.2} m/s, capacity/64 {:.2} m/s), 90% in {} ticks ({:.2} s, {:.2} m/s2); turn {:.1} deg/s at rest, {:.1} at speed; jump 1 s from rest: up {:.1} m, {:.2} s in the air, lands at {:.1} m/s; full charge: up {:.1} m, {:.2} s, lands at {:.1} m/s; 1 s at a run: up {:.1} m, {:.2} s, range {:.1} m, lands at {:.1} m/s; fall from 30 m: {:.2} s, lands at {:.1} m/s",
                    client.actor_chassis.first().map_or("?", |_| "catapult"),
                    player.spec.movement,
                    player.spec.jump,
                    top,
                    ms(top),
                    ms(capacity * CLASSIC_THROTTLE_FULL_SCALE),
                    t90,
                    seconds(t90),
                    ms(0.9 * top) / seconds(t90),
                    rest,
                    moving,
                    h1 / 100.0,
                    seconds(a1),
                    ms(l1),
                    hf / 100.0,
                    seconds(af),
                    ms(lf),
                    hr / 100.0,
                    seconds(ar),
                    rr / 100.0,
                    ms(lr),
                    seconds(ft),
                    ms(fv),
                );
                let mut weapons: Vec<(String, f32, bool)> = Vec::new();
                let mut note = |m: &MechState| {
                    for w in &m.spec.weapons {
                        let name = w
                            .catalog_index
                            .and_then(mercs_sim::weapon_catalog::entry_at)
                            .map_or_else(
                                || format!("{:#06x}", w.equipment_code),
                                |e| e.name.to_owned(),
                            );
                        if !weapons.iter().any(|(n, _, _)| *n == name) {
                            weapons.push((
                                name,
                                w.class.projectile_speed,
                                w.class.falls_under_gravity,
                            ));
                        }
                    }
                };
                note(player);
                for (slot, actor) in rt.ai.iter().enumerate() {
                    let m = &actor.mech;
                    note(m);
                    let pace = rt.pace_gravity;
                    let cap =
                        classic_movement_capacity(m.spec.movement, pace.unwrap_or(rt.gravity));
                    let (atop, at90) = drive(alone(m, rt.gravity, pace));
                    println!(
                        "{head}: AI {slot} {} group {} class {} movement {} jump {}: full throttle {:.2} m/s alone (capacity/64 {:.2}), 90% in {:.2} s; jets in plan at most {:.2} m/s",
                        chassis_of(&client, actor.actor_index),
                        actor.group,
                        m.spec.actor_class,
                        m.spec.movement,
                        m.spec.jump,
                        ms(atop),
                        ms(cap * CLASSIC_THROTTLE_FULL_SCALE),
                        seconds(at90),
                        ms(cap * 0.015_625 * 2.5),
                    );
                }
                weapons.sort_by(|a, b| a.0.cmp(&b.0));
                let list: Vec<String> = weapons
                    .iter()
                    .map(|(n, s, f)| {
                        format!("{n} {:.0} m/s{}", ms(*s), if *f { " (falls)" } else { "" })
                    })
                    .collect();
                println!("{head}: projectiles {}", list.join(", "));
            }
        }
    }
}

/// Speeds over the ground of one actor over a run, metres a second each tick.
#[derive(Default)]
struct Track {
    speeds: Vec<f32>,
    distance: f32,
}

impl Track {
    fn push(&mut self, speed: f32) {
        self.speeds.push(speed);
        self.distance += speed / TICKS_PER_SECOND;
    }

    fn summary(&self) -> String {
        let mut moving: Vec<f32> = self.speeds.iter().copied().filter(|&s| s > 0.5).collect();
        if moving.is_empty() {
            return "never moved".to_owned();
        }
        moving.sort_by(f32::total_cmp);
        let mean = moving.iter().sum::<f32>() / moving.len() as f32;
        let fast = moving.iter().filter(|&&s| s > 20.0).count();
        format!(
            "fastest {:.1} m/s, median {:.1} and mean {:.1} while moving ({:.0} s of {:.0}), {:.0}% of it over 20 m/s, {:.0} m covered",
            moving[moving.len() - 1],
            moving[moving.len() / 2],
            mean,
            moving.len() as f32 / TICKS_PER_SECOND,
            self.speeds.len() as f32 / TICKS_PER_SECOND,
            100.0 * fast as f32 / moving.len() as f32,
            self.distance
        )
    }
}

fn flights(bytes: &[u8]) {
    let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ");
    let files = std::env::var("R17_FLIGHTS").expect("R17_FLIGHTS names the recordings");
    let rule = std::env::var("R17_RULE").unwrap_or_else(|_| "asflown".into());
    for file in files.split(';').map(str::trim).filter(|s| !s.is_empty()) {
        let flight = crate::flight_record::Flight::load(std::path::Path::new(file))
            .expect("the flight loads");
        let end = flight.end_tick;
        let checkpoints = flight.checkpoints.len();
        let sound = crate::audio::SoundHost::null(bytes);
        let mut client = crate::replay_mission(bytes, &path, flight, sound)
            .expect("the replay builds")
            .client;
        let scene = client
            .flight_playback
            .as_ref()
            .map_or_else(String::new, |p| {
                p.flight
                    .header
                    .arguments
                    .first()
                    .cloned()
                    .unwrap_or_default()
            });
        if let Some(trial) = rule_of(&rule) {
            let map = client.runtime.gravity;
            client.runtime.pace_gravity = sim_rule(trial).pace_gravity(&scene, map);
        }
        let name = std::path::Path::new(file)
            .file_name()
            .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
        let head = format!("R17 flight {name} {rule}");
        println!(
            "{head}: {scene}, {end} ticks ({:.0} s), movement over {:?} g, gravity multiplier {:.3}",
            seconds(end),
            client.runtime.pace_gravity.map(|g| g.multiplier()),
            client.runtime.gravity.multiplier()
        );
        let mut player = Track::default();
        let mut ai: Vec<Track> = client.runtime.ai.iter().map(|_| Track::default()).collect();
        let mut dead: Vec<Option<i32>> = vec![None; ai.len()];
        let (mut spells, mut airborne, mut take_off, mut rise, mut top_rise) =
            (0, 0, V3::default(), 0.0f32, 0.0f32);
        let (mut longest_air, mut longest_range) = (0, 0.0f32);
        let mut ended: Option<(i32, Status)> = None;
        let idle = ActionState::default();
        while client.runtime.tick < end {
            client.step(&idle);
            let rt = &client.runtime;
            let m = &rt.pilots[0].mech;
            player.push(ms(plan_speed(m)));
            if !m.supported {
                if airborne == 0 {
                    take_off = m.position;
                    rise = 0.0;
                }
                airborne += 1;
                rise = rise.max(m.position.y - take_off.y);
            } else if airborne > 0 {
                if airborne > 30 {
                    spells += 1;
                    top_rise = top_rise.max(rise);
                    longest_air = longest_air.max(airborne);
                    longest_range = longest_range
                        .max((m.position.x - take_off.x).hypot(m.position.z - take_off.z));
                }
                airborne = 0;
            }
            for (slot, actor) in rt.ai.iter().enumerate() {
                if let Some(track) = ai.get_mut(slot) {
                    if actor.mech.destroyed {
                        dead[slot].get_or_insert(rt.tick);
                    } else {
                        track.push(ms(plan_speed(&actor.mech)));
                    }
                }
            }
            if ended.is_none()
                && let Some(star) = rt.mission.player_star()
                && rt.mission.stars[star].status.is_terminal()
            {
                ended = Some((rt.tick, rt.mission.stars[star].status));
            }
        }
        let (matched, parted) = client
            .flight_playback
            .as_ref()
            .map_or((0, None), |p| (p.matched, p.diverged_at));
        println!(
            "{head}: checkpoints {matched} of {checkpoints} matched, parts at {parted:?} ({:?} s); ended {ended:?}",
            parted.map(seconds)
        );
        println!(
            "{head}: player {}; {spells} airborne spells over 30 ticks, highest rise {:.1} m, longest {:.2} s and {:.1} m in plan",
            player.summary(),
            top_rise / 100.0,
            seconds(longest_air),
            longest_range / 100.0
        );
        for (slot, track) in ai.iter().enumerate() {
            let actor = &client.runtime.ai[slot];
            println!(
                "{head}: AI {slot} {} group {} class {} movement {}: {}; destroyed at {:?}",
                chassis_of(&client, actor.actor_index),
                actor.group,
                actor.mech.spec.actor_class,
                actor.mech.spec.movement,
                track.summary(),
                dead[slot].map(seconds)
            );
        }
    }
}

fn ending(bytes: &[u8]) {
    let rule = std::env::var("R17_RULE").unwrap_or_else(|_| "ground".into());
    let kill_from: i32 = std::env::var("R17_KILL_FROM")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(400);
    for classic in [false, true] {
        let preset = if classic { "Classic" } else { "Enhanced" };
        let mut client = build(bytes, "spa3scn1", classic, rule_of(&rule));
        let head = format!("R17 ending spa3scn1 {preset} {rule}");
        println!(
            "{head}: movement over {:?} g",
            client.runtime.pace_gravity.map(|g| g.multiplier())
        );
        let star = client.runtime.mission.player_star().unwrap_or(0);
        let mut near: Vec<Option<i32>> = vec![None; client.runtime.ai.len()];
        let mut first_hit: Option<i32> = None;
        let mut killed = [false; 3];
        let mut ended: Option<(i32, Status)> = None;
        let idle = ActionState::default();
        let whole = client.runtime.pilots[0].mech.sections;
        let start = client.runtime.tick;
        while client.runtime.tick - start < 60_000 && ended.is_none() {
            let tick = client.runtime.tick - start;
            if tick >= kill_from {
                for (n, record) in [1usize, 3, 4].into_iter().enumerate() {
                    let active = client.runtime.mission.objectives[star]
                        .get(record)
                        .is_some_and(|o| o.status == Status::Active);
                    if !killed[n] && active {
                        // As G13's script: the bound AI actors' centre
                        // torso structure to nothing.
                        let rt = &mut client.runtime;
                        let handles: Vec<_> = rt.bound[star][record].handles().to_vec();
                        let centre = mercs_sim::damage::BodyLocation::CenterTorso.section_index();
                        let mut count = 0;
                        for slot in 0..rt.ai.len() {
                            let index = rt.ai[slot].actor_index;
                            let own = rt.actor_handles.get(index).copied().flatten();
                            if own.is_some_and(|h| handles.contains(&h))
                                && !rt.ai[slot].mech.destroyed
                            {
                                rt.ai[slot].mech.sections[centre].internal = 0.0;
                                count += 1;
                            }
                        }
                        println!("{head}: tick {tick} destroyed {count} bound to record {record}");
                        killed[n] = true;
                    }
                }
            }
            client.step(&idle);
            let rt = &mut client.runtime;
            if !rt.pilots[0].hits.is_empty() {
                first_hit.get_or_insert(rt.tick - start);
            }
            rt.pilots[0].mech.sections = whole;
            let p = rt.pilots[0].mech.position;
            for (slot, actor) in rt.ai.iter().enumerate() {
                let a = actor.mech.position;
                if (a.x - p.x).hypot(a.z - p.z) < 10_000.0 {
                    near[slot].get_or_insert(rt.tick - start);
                }
            }
            let status = rt.mission.stars[star].status;
            if status.is_terminal() {
                ended = Some((rt.tick - start, status));
            }
        }
        println!(
            "{head}: first within 100 m {:?} s, first hit {:?} s, ended {:?} ({:?} s)",
            near.iter().map(|t| t.map(seconds)).collect::<Vec<_>>(),
            first_hit.map(seconds),
            ended,
            ended.map(|(t, _)| seconds(t))
        );
    }
}

#[cfg(feature = "instruments")]
#[test]
#[ignore = "R17 measurement; set MERCS_PRJ (and R17_FLIGHTS for flight); run alone"]
fn r17_the_space_maps_pace() {
    let mut env = crate::test_switches::Environment::hold();
    env.set("MERCS_DRESSING", "off");
    env.set("MERCS_TEXTURES", "original");
    env.set("MERCS_SKY", "original");
    env.set("MERCS_VR", "off");
    let bytes = archive();
    match std::env::var("R17_MODE").as_deref().unwrap_or("table") {
        "flight" => flights(&bytes),
        "ending" => ending(&bytes),
        _ => table(&bytes),
    }
}
