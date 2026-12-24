//! **spa2scn1's two fighters and the room between them** (a tester: "the
//! two mercenary fighters do not respect each other's space"). The scene
//! built as the client builds a flight, in both presets, the player idle
//! at his spawn. The two fighters (the scene's only aircraft, `SPA2ENS4`)
//! are traced from the start: each one's place, heading, rule state,
//! manoeuvre and target, and the distance between them, seconds apart and
//! at every close pass.

use mercs_app::input::ActionState;
use mercs_app::runner::Simulation;
use mercs_sim::mission_runtime::MissionRuntime;

const SCENE: &str = "spa2scn1";

/// The raw class of an aircraft (`MechSpec::actor_class`).
const AIRCRAFT: i32 = 2;

fn archive() -> mercs_shell::Archive {
    mercs_shell::Archive::open(std::fs::read(std::env::var("MERCS_PRJ").unwrap()).unwrap()).unwrap()
}

/// The scene built as the client builds a flight, under `preset`.
pub(crate) fn build(
    bytes: &[u8],
    scene: &str,
    preset: mercs_campaign::ruleset::Ruleset,
) -> crate::Client {
    let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ");
    let arguments = vec![scene.to_owned(), "--mech".to_owned(), "catapult".to_owned()];
    let sound = crate::audio::SoundHost::null(bytes);
    crate::campaign::pin_ruleset(Some(preset));
    let built = crate::build_mission(
        bytes,
        &path,
        &arguments,
        Some("catapult".to_owned()),
        None,
        sound,
    );
    crate::campaign::pin_ruleset(None);
    let mut built = built.unwrap_or_else(|| panic!("{scene} builds"));
    built.client.flight_recording = None;
    built.client.flight_playback = None;
    built.client
}

/// The AI slots of the scene's aircraft, by group.
fn aircraft(runtime: &MissionRuntime) -> Vec<(u8, usize)> {
    runtime
        .ai
        .iter()
        .enumerate()
        .filter(|(_, a)| a.mech.spec.actor_class == AIRCRAFT)
        .map(|(slot, a)| (a.group, slot))
        .collect()
}

fn distance(runtime: &MissionRuntime, a: usize, b: usize) -> f32 {
    let p = runtime.ai[a].mech.position;
    let q = runtime.ai[b].mech.position;
    ((p.x - q.x).powi(2) + (p.y - q.y).powi(2) + (p.z - q.z).powi(2)).sqrt()
}

fn line(runtime: &MissionRuntime, slot: usize) -> String {
    let a = &runtime.ai[slot];
    let target = a.manoeuvre.target.map(|t| {
        let at = runtime.world.position(t);
        format!(
            "0x{:04x} at {:?}",
            t.0,
            at.map(|p| (p.x as i32, p.y as i32, p.z as i32))
        )
    });
    format!(
        "slot {slot} state {} manoeuvre {} target {} pos ({:.0}, {:.0}, {:.0}) heading {:.1} throttle {:.2} turn {:.2} supported {} gives way {:?}{}",
        a.rules.state,
        a.manoeuvre.current,
        target.unwrap_or_else(|| "none".to_owned()),
        a.mech.position.x,
        a.mech.position.y,
        a.mech.position.z,
        a.mech.heading_degrees,
        a.input.throttle,
        a.input.turn,
        a.mech.supported,
        runtime.craft_giving_way.get(slot).copied().flatten(),
        if a.mech.destroyed { " DESTROYED" } else { "" },
    )
}

/// What one flight showed of the pair.
#[derive(Debug, Default, Clone, Copy)]
pub(crate) struct Spacing {
    /// The least distance between the two while both lived, and its tick.
    pub minimum: f32,
    pub minimum_at: i32,
    /// Ticks the two spent under 30 m, 60 m and 100 m (both alive).
    pub under_3000: i32,
    pub under_6000: i32,
    pub under_10000: i32,
    /// Ticks either was in contact with the other.
    pub contacts: i32,
    /// The ticks each died, if it did.
    pub died: [Option<i32>; 2],
    /// The manoeuvres each ran (bits 0 to 15).
    pub manoeuvres: [u16; 2],
    /// The tick their group's record 1, `spa2are1` destroyed, succeeded.
    pub station_destroyed: Option<i32>,
    /// FNV-1a over every actor's place and heading, the player's and every
    /// AI actor's, and every record's status, each second of the flight:
    /// two flights that differ anywhere differ here.
    pub fingerprint: u64,
}

/// Folds the flight's state into `hash`.
fn fold_state(hash: &mut u64, runtime: &MissionRuntime) {
    let mut fold = |value: u64| {
        for byte in value.to_le_bytes() {
            *hash ^= u64::from(byte);
            *hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
        }
    };
    let mechs = runtime
        .pilots
        .iter()
        .map(|p| &p.mech)
        .chain(runtime.ai.iter().map(|a| &a.mech));
    for mech in mechs {
        for v in [
            mech.position.x,
            mech.position.y,
            mech.position.z,
            mech.heading_degrees,
        ] {
            fold(u64::from(v.to_bits()));
        }
        fold(u64::from(mech.destroyed));
    }
    for group in &runtime.mission.objectives {
        for o in group {
            fold(o.status as u64);
        }
    }
    fold(runtime.tick as u64);
}

/// Flies `ticks` with the player idle, printing the pair every `period`
/// ticks and at each close pass (under `close`).
pub(crate) fn fly(
    label: &str,
    client: &mut crate::Client,
    ticks: i32,
    period: i32,
    close: f32,
) -> Spacing {
    let craft = aircraft(&client.runtime);
    println!("{label}: aircraft (group, slot) {craft:?}");
    assert_eq!(craft.len(), 2, "{label}: spa2's two fighters");
    let (a, b) = (craft[0].1, craft[1].1);
    let idle = ActionState::default();
    let start = client.runtime.tick;
    let mut seen = Spacing {
        minimum: f32::MAX,
        fingerprint: 0xcbf2_9ce4_8422_2325,
        ..Spacing::default()
    };
    let mut was_close = false;
    while client.runtime.tick - start < ticks {
        Simulation::step(client, &idle);
        let tick = client.runtime.tick - start;
        let runtime = &client.runtime;
        let alive = !runtime.ai[a].mech.destroyed && !runtime.ai[b].mech.destroyed;
        let d = distance(runtime, a, b);
        if tick % 181 == 0 {
            fold_state(&mut seen.fingerprint, runtime);
        }
        for (n, slot) in [a, b].into_iter().enumerate() {
            let m = runtime.ai[slot].manoeuvre.current;
            if (0..16).contains(&m) && !runtime.ai[slot].mech.destroyed {
                seen.manoeuvres[n] |= 1 << m;
            }
            if runtime.ai[slot].mech.destroyed && seen.died[n].is_none() {
                seen.died[n] = Some(tick);
                println!("{label} tick {tick:>6} slot {slot} destroyed");
            }
        }
        if alive {
            if d < seen.minimum {
                seen.minimum = d;
                seen.minimum_at = tick;
            }
            seen.under_3000 += i32::from(d < 3_000.0);
            seen.under_6000 += i32::from(d < 6_000.0);
            seen.under_10000 += i32::from(d < 10_000.0);
            let touching = runtime.ai[a].collision.collided()
                && runtime.ai[a].collision.partner == Some(runtime.ai[b].actor_index)
                || runtime.ai[b].collision.collided()
                    && runtime.ai[b].collision.partner == Some(runtime.ai[a].actor_index);
            seen.contacts += i32::from(touching);
        }
        if seen.station_destroyed.is_none()
            && runtime.ai[a].group == 4
            && runtime
                .mission
                .objectives
                .get(4)
                .and_then(|g| g.get(1))
                .is_some_and(|o| o.status == mercs_sim::mission::Status::Succeeded)
        {
            seen.station_destroyed = Some(tick);
            println!("{label} tick {tick:>6} the station destroyed");
        }
        let now_close = alive && d < close;
        if tick % period == 0 || now_close != was_close {
            println!(
                "{label} tick {tick:>6} ({:>5.1} s) separation {d:>7.0}{}\n  a {}\n  b {}",
                f64::from(tick) / 181.0,
                if now_close { " CLOSE" } else { "" },
                line(runtime, a),
                line(runtime, b),
            );
        }
        was_close = now_close;
    }
    println!("{label}: {seen:?} fingerprint 0x{:016x}", seen.fingerprint);
    seen
}

/// The diagnostic: both presets, the player idle, `MERCS_TICKS` (60,000)
/// ticks, printed every `MERCS_SPA2_PERIOD` (905) and under
/// `MERCS_SPA2_CLOSE` (6,000 units).
#[test]
#[ignore = "needs original MW2.PRJ; a diagnostic"]
fn spa2_fighters_spacing_diagnostic() {
    use mercs_campaign::ruleset::Ruleset;
    let archive = archive();
    let env = |name: &str, default: i32| {
        std::env::var(name)
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(default)
    };
    let ticks = env("MERCS_TICKS", 60_000);
    let period = env("MERCS_SPA2_PERIOD", 905);
    let close = env("MERCS_SPA2_CLOSE", 6_000) as f32;
    for (name, preset) in [
        ("Classic", Ruleset::CLASSIC),
        ("Enhanced", Ruleset::ENHANCED),
    ] {
        let mut client = build(archive.bytes(), SCENE, preset);
        fly(name, &mut client, ticks, period, close);
    }
}

/// Every same-group pair of fighters (raw class 2 or 8, smaller than a
/// DropShip) in a built scene, as AI slots.
fn flights(runtime: &MissionRuntime) -> Vec<(usize, usize)> {
    let fighter = |slot: usize| {
        let spec = &runtime.ai[slot].mech.spec;
        mercs_sim::craft_patrol::is_fighter(spec.actor_class, spec.collision_radius)
    };
    let mut pairs = Vec::new();
    for a in 0..runtime.ai.len() {
        for b in a + 1..runtime.ai.len() {
            if fighter(a) && fighter(b) && runtime.ai[a].group == runtime.ai[b].group {
                pairs.push((a, b));
            }
        }
    }
    pairs
}

/// One scene flown idle for `ticks`: the least distance any pair of one
/// flight came to while both lived, the ticks any pair spent under 60 m,
/// and the flight's fingerprint.
fn census_flight(client: &mut crate::Client, ticks: i32) -> (f32, i32, u64, String) {
    let pairs = flights(&client.runtime);
    let idle = ActionState::default();
    let start = client.runtime.tick;
    let mut minimum = f32::MAX;
    let mut under = 0;
    let mut hash = 0xcbf2_9ce4_8422_2325;
    let mut at_minimum = String::new();
    while client.runtime.tick - start < ticks {
        Simulation::step(client, &idle);
        let tick = client.runtime.tick - start;
        let runtime = &client.runtime;
        let mut close = false;
        for &(a, b) in &pairs {
            if runtime.ai[a].mech.destroyed || runtime.ai[b].mech.destroyed {
                continue;
            }
            let d = distance(runtime, a, b);
            if d < minimum {
                minimum = d;
                at_minimum = format!("tick {tick}: {} | {}", line(runtime, a), line(runtime, b));
            }
            close |= d < 6_000.0;
        }
        under += i32::from(close);
        if tick % 181 == 0 {
            fold_state(&mut hash, runtime);
        }
    }
    (minimum, under, hash, at_minimum)
}

/// **Every scene with two or more fighters in one group**, each flown idle
/// in both presets for `MERCS_TICKS` (40,000): the pairs, the least
/// distance, the ticks under 60 m and the flight's fingerprint. One line a
/// scene and preset; a diagnostic, run before and after a rule that
/// reaches them.
#[test]
#[ignore = "needs original MW2.PRJ; a diagnostic"]
fn allied_craft_census() {
    use mercs_campaign::ruleset::Ruleset;
    let archive = archive();
    let bytes = archive.bytes();
    let ticks: i32 = std::env::var("MERCS_TICKS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(40_000);
    let scenes: Vec<String> =
        crate::assembly::mission_scenes(&crate::assembly::bwd_resources(bytes))
            .into_iter()
            .filter(|s| !s.to_ascii_lowercase().starts_with("mis"))
            .collect();
    for scene in &scenes {
        for (name, preset) in [
            ("Classic", Ruleset::CLASSIC),
            ("Enhanced", Ruleset::ENHANCED),
        ] {
            let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ");
            let arguments = vec![scene.clone(), "--mech".to_owned(), "catapult".to_owned()];
            let sound = crate::audio::SoundHost::null(bytes);
            crate::campaign::pin_ruleset(Some(preset));
            let built = crate::build_mission(
                bytes,
                &path,
                &arguments,
                Some("catapult".to_owned()),
                None,
                sound,
            );
            crate::campaign::pin_ruleset(None);
            let Some(mut built) = built.filter(|b| b.scene.eq_ignore_ascii_case(scene)) else {
                println!("craft-census\t{scene}\t{name}\tdoes not build");
                continue;
            };
            let pairs = flights(&built.client.runtime);
            if pairs.is_empty() {
                break;
            }
            built.client.flight_recording = None;
            built.client.flight_playback = None;
            let groups: Vec<u8> = pairs
                .iter()
                .map(|&(a, _)| built.client.runtime.ai[a].group)
                .collect();
            let (minimum, under, hash, at_minimum) = census_flight(&mut built.client, ticks);
            println!(
                "craft-census\t{scene}\t{name}\tpairs {pairs:?} groups {groups:?}\tminimum {minimum:.0}\tunder 60 m {under}\tfingerprint 0x{hash:016x}"
            );
            println!("craft-census-least\t{scene}\t{name}\t{at_minimum}");
        }
    }
}

/// The manoeuvres of an aircraft's attack table (`manoeuvre::table_for`).
const ATTACKS: u16 = 1 << 2 | 1 << 3 | 1 << 7 | 1 << 13;

/// **spa2's two fighters keep their distance under Enhanced** (`RULE`
/// 145): flown 60,000 ticks with the player idle at his spawn, the two
/// come within the spacing distance of each other for no more than a second
/// and never within 55 m while both live (the rule steers them apart, it
/// does not hold them: 64.5 m at the least when it was made, 57.9 m for 0.6 s
/// since the scene's Mechs find their way out, `RULE` 157), both still fly their attack table at the station and destroy it, and
/// neither dies. **Classic flies as both builds**: the two close to their
/// spheres' touching (30 m between centres) and run into each other.
#[test]
#[ignore = "needs original MW2.PRJ"]
fn spa2_s_fighters_keep_their_distance_in_enhanced_alone() {
    use mercs_campaign::ruleset::Ruleset;
    let archive = archive();
    let distance = mercs_sim::craft_spacing::DISTANCE;

    let mut enhanced = build(archive.bytes(), SCENE, Ruleset::ENHANCED);
    let kept = fly("Enhanced", &mut enhanced, 60_000, 905, distance);
    assert!(
        kept.minimum >= 5_500.0 && kept.under_6000 <= 181,
        "Enhanced: the least distance {:.0} at tick {}, {} ticks under {distance:.0}",
        kept.minimum,
        kept.minimum_at,
        kept.under_6000
    );
    assert_eq!(kept.contacts, 0, "Enhanced: no contact between them");
    for n in 0..2 {
        assert_ne!(
            kept.manoeuvres[n] & ATTACKS,
            0,
            "Enhanced: fighter {n} attacks"
        );
        assert_eq!(kept.died[n], None, "Enhanced: fighter {n} lives");
    }
    assert!(
        kept.station_destroyed.is_some(),
        "Enhanced: they destroy their target"
    );

    let mut classic = build(archive.bytes(), SCENE, Ruleset::CLASSIC);
    let original = fly("Classic", &mut classic, 60_000, 905, distance);
    assert!(
        original.minimum < 3_100.0 && original.contacts > 0,
        "Classic: they touch, as both builds: {original:?}"
    );
}
