//! **A held company shot at from far back** (`RULE` 158 to 161, ADRs 0334
//! and 0335; the report: a player with several ER PPCs stands far back on
//! `lut2scn1` and destroys the enemy before it powers up).
//!
//! The scene is flown with nothing drawn by a scripted player with four ER
//! PPCs, kept whole, who fires them together whenever they are ready and his
//! heat allows it: at the nearest held Mech from where he starts (the
//! sniper), or walking up to 400 m and fighting there (the brawler).
//!
//! Archive tests: `MERCS_PRJ` names the archive.
//!
//! ```text
//! cargo test --release -p mercs-session --test sniping -- --ignored --nocapture
//! ```

// A test may measure by the system's own functions; the crates may not (ADR 0317).
#![allow(clippy::disallowed_methods)]

use mercs_campaign::ruleset::{Difficulty, Ruleset};
use mercs_session::assembly::{self, Assembled};
use mercs_session::rules::FlightRules;
use mercs_sim::ai::{ActorAllegiance, AiState};
use mercs_sim::long_fire::LongFire;
use mercs_sim::mech::{MechInput, MechState};
use mercs_sim::mission::Status;
use mercs_sim::mission_runtime::MissionRuntime;
use mercs_sim::movement::Vector3;
use mercs_sim::quick_start::QuickStart;
use mercs_sim::range_falloff::RangeFalloff;
use mercs_sim::wake_together::WakeTogether;
use mercs_sim::weapons::{SlotPhase, WeaponMount, WeaponSlot};

/// Puts the rules under test on.
type Set<'a> = &'a (dyn Fn(&mut MissionRuntime) + Sync);

/// Ticks a second.
const SECOND: i32 = 181;
/// How long each flight is, seconds.
const FLOWN: i32 = 300;
/// He fires while his heat after it stays under this: 80 shuts him down.
const HEAT_LIMIT: f32 = 78.0;
/// Where the brawler stops, world units.
const BRAWL: f32 = 40_000.0;

fn archive() -> Vec<u8> {
    let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ names the archive");
    std::fs::read(&path).expect("the archive")
}

fn start(bytes: &[u8], scene: &str, ruleset: Ruleset) -> Assembled {
    let rules = FlightRules::of(ruleset);
    assembly::assemble(
        bytes,
        &[scene.to_owned()],
        None,
        None,
        &rules,
        mercs_session::world_repair::options(&rules),
    )
    .expect("the scene")
}

/// Four ER PPCs and nothing else, on the player's own Mech.
fn arm(runtime: &mut MissionRuntime) {
    let index = mercs_sim::weapon_catalog::index_of("erPPC").expect("a record");
    let mounts: Vec<WeaponMount> = [1u8, 1, 3, 3]
        .iter()
        .map(|location| WeaponMount {
            catalog_index: Some(index),
            location: Some(*location),
            original_location: Some(*location),
            ..WeaponMount::ungrouped(mercs_sim::weapon_catalog::class(index).expect("its class"))
        })
        .collect();
    let player = &mut runtime.pilots[0].mech;
    player.spec.weapons = mounts.clone();
    player.slots = mounts.iter().map(|m| WeaponSlot::new(*m)).collect();
    let pace = runtime.weapon_pace;
    runtime.set_weapon_pace(pace);
}

fn hostile(runtime: &MissionRuntime, i: usize) -> bool {
    runtime.actor_handles[runtime.ai[i].actor_index]
        .and_then(|handle| runtime.world.actors.get(i32::from(handle.slot())))
        .is_some_and(|object| object.allegiance == Some(ActorAllegiance::Opposing))
}

fn held_now(runtime: &MissionRuntime, i: usize) -> bool {
    let state = runtime.ai[i].rules.state;
    state == AiState::Shutdown as i16 || state == AiState::Dead as i16
}

fn apart(a: Vector3, b: Vector3) -> f32 {
    (a.x - b.x).hypot(a.z - b.z)
}

fn whole(mech: &MechState) -> f32 {
    let left = mech.sections.iter();
    left.map(|s| s.front_armor + s.rear_armor + s.internal)
        .sum()
}

/// The player's armour, far more than a tick can take: no section of his is
/// ever breached, so nothing disables or kills him.
const ARMOUR: f32 = 5_000.0;

/// What this tick took off the player, and his armour as it was.
fn keep_whole(runtime: &mut MissionRuntime) -> f32 {
    let me = &mut runtime.pilots[0].mech;
    let mut lost = 0.0;
    for section in &mut me.sections {
        lost += ARMOUR - section.front_armor + ARMOUR - section.rear_armor;
        (section.front_armor, section.rear_armor) = (ARMOUR, ARMOUR);
    }
    lost
}

/// What happened to one enemy, seconds from the start.
#[derive(Debug, Clone, Default)]
struct Enemy {
    name: String,
    group: u8,
    /// Metres from the player's start.
    from: f32,
    was_held: bool,
    hit: Option<f32>,
    up: Option<f32>,
    fired: Option<f32>,
    /// Metres from the player at its first shot.
    fired_at: f32,
    died: Option<f32>,
}

#[derive(Debug, Default)]
struct Flight {
    enemies: Vec<Enemy>,
    /// Points the player lost.
    hurt: f32,
    volleys: i32,
    /// Bolts that struck an enemy Mech.
    landed: i32,
    /// Metres the player ended from his start.
    walked: f32,
}

impl Flight {
    /// Those killed before they fired a shot.
    fn asleep(&self) -> usize {
        let dead = self.enemies.iter().filter(|e| e.died.is_some());
        dead.filter(|e| e.fired.is_none()).count()
    }
    fn killed(&self) -> usize {
        self.enemies.iter().filter(|e| e.died.is_some()).count()
    }
}

/// Fly it: `brawls` or snipes, `draws` spent from the stream first, `set`
/// putting the rules under test on.
fn fly(bytes: &[u8], brawls: bool, draws: u32, set: Set<'_>) -> Flight {
    let scene = std::env::var("SNIPE_SCENE").unwrap_or("lut2scn1".to_owned());
    let mut ruleset = Ruleset::ENHANCED;
    ruleset.rules.difficulty = match std::env::var("SNIPE_DIFFICULTY").as_deref() {
        Ok("easy") => Difficulty::Easy,
        Ok("hard") => Difficulty::Hard,
        _ => Difficulty::Medium,
    };
    let mut flight = start(bytes, &scene, ruleset);
    let names = flight.report.actor_labels.clone();
    let runtime = &mut flight.session.runtime;
    set(runtime);
    arm(runtime);
    for _ in 0..draws {
        runtime.random.modulo(100);
    }
    println!("PLAYER {:.0} points", whole(&runtime.pilots[0].mech));
    let home = runtime.pilots[0].mech.position;
    let enemies: Vec<usize> = (0..runtime.ai.len())
        .filter(|&i| hostile(runtime, i) && runtime.ai[i].mech.spec.actor_class == 1)
        .collect();
    let mut seen = Flight::default();
    for &i in &enemies {
        seen.enemies.push(Enemy {
            name: names[runtime.ai[i].actor_index].clone(),
            group: runtime.ai[i].group,
            from: apart(home, runtime.ai[i].mech.position) / 100.0,
            ..Enemy::default()
        });
    }
    let mut before: Vec<f32> = enemies
        .iter()
        .map(|&i| whole(&runtime.ai[i].mech))
        .collect();
    let mut chosen = None;
    keep_whole(runtime);
    for tick in 0..FLOWN * SECOND {
        #[allow(clippy::cast_precision_loss)]
        let now = tick as f32 / SECOND as f32;
        let runtime = &mut flight.session.runtime;
        let at = runtime.pilots[0].mech.position;
        let near = |only_held: bool| {
            let far = |i: &usize| apart(at, runtime.ai[*i].mech.position);
            let mut living = enemies
                .iter()
                .copied()
                .filter(|&i| !runtime.ai[i].mech.destroyed && (!only_held || held_now(runtime, i)))
                .collect::<Vec<_>>();
            living.sort_by(|a, b| far(a).total_cmp(&far(b)));
            living.first().copied()
        };
        // The sniper stays on one until it is dead, then takes the next that
        // sleeps.
        let target = if brawls {
            near(false)
        } else {
            chosen
                .filter(|&i: &usize| !runtime.ai[i].mech.destroyed)
                .or_else(|| near(true))
                .or_else(|| near(false))
        };
        chosen = target;
        let mut input = MechInput::default();
        let clear;
        if let Some(target) = target {
            let speed = runtime.pilots[0].mech.slots[0].mount.class.projectile_speed;
            let him = &runtime.ai[target].mech;
            let (origin, _, _) = runtime.presentation_aim_ray();
            let mut to = him.classic_origin();
            let far = apart(origin, to);
            // The first thing on the way to him, by the crosshair: he walks
            // on until nothing stands between them.
            clear = runtime.presentation_aim_ray().2 > far - 1_000.0;
            to.x += him.motion_x.velocity * far / speed;
            to.z += him.motion_z.velocity * far / speed;
            input.torso_tilt = (2.0
                * (to.y - origin.y)
                    .atan2(apart(origin, to).max(1.0))
                    .to_degrees())
            .clamp(-90.0, 90.0);
            let heading = (to.x - at.x).atan2(to.z - at.z).to_degrees();
            if apart(at, him.position) > BRAWL && (brawls || !clear) {
                input.throttle = 1.0;
            }
            let me = &mut runtime.pilots[0].mech;
            me.heading_degrees = heading;
            let volley: f32 = me.slots.iter().map(|s| s.mount.class.heat_per_shot).sum();
            input.fire_all = me.power.running()
                && me.slots.iter().all(|s| s.phase == SlotPhase::Ready)
                && me.heat.current + volley < HEAT_LIMIT
                && clear
                && tick % 2 == 0
                // The brawler holds his fire out of its listed range.
                && (!brawls || apart(at, runtime.ai[target].mech.position) < 69_000.0);
            seen.volleys += i32::from(input.fire_all);
        }
        runtime.step(&input);
        let source = runtime.player_shot_source();
        for shot in runtime.step_impacts.iter().filter(|s| s.source == source) {
            let struck = enemies
                .iter()
                .any(|&i| runtime.ai_shot_source(i) == shot.target);
            seen.landed += i32::from(struck);
        }
        seen.walked = apart(home, runtime.pilots[0].mech.position) / 100.0;
        seen.hurt += keep_whole(runtime);
        for (n, &i) in enemies.iter().enumerate() {
            let actor = &runtime.ai[i];
            let enemy = &mut seen.enemies[n];
            let left = whole(&actor.mech);
            enemy.was_held |= held_now(runtime, i);
            if left < before[n] {
                enemy.hit.get_or_insert(now);
            }
            before[n] = left;
            if actor.mech.power.running()
                && !actor.mech.destroyed
                && enemy.was_held
                && !held_now(runtime, i)
            {
                enemy.up.get_or_insert(now);
            }
            if !actor.mech.last_shots.is_empty() && enemy.fired.is_none() {
                enemy.fired = Some(now);
                enemy.fired_at =
                    apart(runtime.pilots[0].mech.position, actor.mech.position) / 100.0;
            }
            if actor.mech.destroyed {
                enemy.died.get_or_insert(now);
            }
        }
    }
    seen
}

/// The rules by name: `before` none of the four, one alone, or `all`.
fn rules(name: &str, runtime: &mut MissionRuntime) {
    let on = |rule: &str| name == "all" || name.split('+').any(|one| one == rule);
    runtime.wake_together = if on("158") {
        WakeTogether::Together
    } else {
        WakeTogether::Alone
    };
    runtime.quick_start = if on("159") {
        QuickStart::Quick
    } else {
        QuickStart::Cold
    };
    runtime.range_falloff = if on("160") {
        RangeFalloff::Falls
    } else {
        RangeFalloff::Whole
    };
    runtime.long_fire = if on("161") {
        LongFire::Long
    } else {
        LongFire::Listed
    };
}

/// **The table**: both players, five starts each, under each rule alone and
/// all four. `SNIPE_RULES` names the columns (`159+160` two of them together),
/// `SNIPE_STARTS` the starts, `SNIPE_SCENE` another scene, `SNIPE_DIFFICULTY`
/// `easy` or `hard`.
#[test]
#[ignore = "a measurement: needs the archive (MERCS_PRJ)"]
fn the_yardstick() {
    let bytes = archive();
    let named = std::env::var("SNIPE_RULES").unwrap_or("before,158,159,160,161,all".to_owned());
    let starts: u32 = std::env::var("SNIPE_STARTS").map_or(5, |n| n.parse().expect("a number"));
    let mut jobs = Vec::new();
    for brawls in [false, true] {
        for name in named.split(',') {
            jobs.extend((0..starts).map(|n| (brawls, name, n)));
        }
    }
    let next = std::sync::atomic::AtomicUsize::new(0);
    let done = std::sync::Mutex::new(Vec::new());
    std::thread::scope(|threads| {
        for _ in 0..3 {
            threads.spawn(|| {
                loop {
                    let job = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    let Some(&(brawls, name, start)) = jobs.get(job) else {
                        break;
                    };
                    let seen = fly(&bytes, brawls, start * 7, &|runtime| rules(name, runtime));
                    done.lock().expect("no panic").push((job, seen));
                }
            });
        }
    });
    let mut done = done.into_inner().expect("no panic");
    done.sort_by_key(|(job, _)| *job);
    let show = |t: Option<f32>| t.map_or("-".to_owned(), |t| format!("{t:.0}"));
    for (job, seen) in done {
        let (brawls, name, start) = jobs[job];
        println!(
            "YARD|{}|{name}|{start}|{}|{}|{:.0}|{}|{}|{:.0}",
            if brawls { "brawler" } else { "sniper" },
            seen.killed(),
            seen.asleep(),
            seen.hurt,
            seen.volleys,
            seen.landed,
            seen.walked
        );
        for e in &seen.enemies {
            println!(
                "MECH|{}|g{}|{:.0}|{}|{}|{}|{:.0}|{}",
                e.name,
                e.group,
                e.from,
                show(e.hit),
                show(e.up),
                show(e.fired),
                e.fired_at,
                show(e.died)
            );
        }
    }
}

/// One of the player's laser bolts, straight down onto AI actor `i`.
fn strike(runtime: &mut MissionRuntime, i: usize) {
    let class = mercs_sim::weapon_catalog::index_of("MLAS")
        .and_then(mercs_sim::weapon_catalog::class)
        .expect("the laser");
    let at = runtime.ai[i].mech.position;
    let source = runtime.player_shot_source();
    let spawned = runtime.projectiles.spawn(mercs_sim::projectiles::Spawn {
        position: Vector3 {
            y: at.y + 2_500.0,
            ..at
        },
        velocity: Vector3 {
            x: 0.0,
            y: -500.0,
            z: 0.0,
        },
        acceleration: Vector3::default(),
        damage: class.damage_per_projectile,
        heat_payload: 0.0,
        source,
        impact_effect: class.impact_effect,
        lifetime_ticks: 200,
        cadence_remainder: 0,
        weapon_type: class.weapon_type,
        streak: false,
        carries_light: false,
        target: None,
    });
    assert!(matches!(
        spawned,
        mercs_sim::projectiles::SpawnOutcome::Created(_)
    ));
}

/// The mission's records at the end, a group a line: each record's state.
fn records(runtime: &MissionRuntime) -> Vec<Vec<Status>> {
    let groups = runtime.mission.objectives.iter();
    groups
        .map(|records| records.iter().map(|r| r.status).collect())
        .collect()
}

/// What one hit on a held Mech did to a mission.
struct Woken {
    /// The held Mechs when it was struck, and those of them awake and after
    /// the player a second later, by AI slot.
    held: Vec<usize>,
    woke: Vec<usize>,
    /// The held whose record makes them deaf to attack.
    deaf: Vec<usize>,
    /// Seconds until each of them could walk, and the longest it stood with
    /// nothing to do once it could.
    up: Vec<f32>,
    idle: Vec<i32>,
    /// Start-ups heard in that second.
    heard: usize,
    records: Vec<Vec<Status>>,
    /// Which of the player's own records act on another.
    controls: Vec<bool>,
}

/// `scene` with the player standing at his start, kept whole, and the held
/// Mech numbered `which` struck at 20 s (`None` for the control). At 400 s
/// every enemy is destroyed, and a minute later the records are read.
fn hit_one(bytes: &[u8], scene: &str, set: Set<'_>, which: Option<usize>) -> Woken {
    let mut flight = start(bytes, scene, Ruleset::ENHANCED);
    let runtime = &mut flight.session.runtime;
    set(runtime);
    keep_whole(runtime);
    let still = MechInput::default();
    let step = |runtime: &mut MissionRuntime| {
        runtime.step(&still);
        keep_whole(runtime);
    };
    for _ in 0..20 * SECOND {
        step(runtime);
        runtime.sounds.clear();
    }
    let held: Vec<usize> = (0..runtime.ai.len())
        .filter(|&i| runtime.is_held(i) && hostile(runtime, i))
        .collect();
    let deaf = held.iter().copied();
    let deaf = deaf
        .filter(|&i| runtime.ai[i].order_flags & 1 != 0)
        .collect();
    let me = u16::try_from(runtime.player_shot_source()).expect("a handle");
    let mut heard = 0;
    if let Some(&struck) = which.and_then(|n| held.get(n)) {
        strike(runtime, struck);
        for _ in 0..SECOND {
            step(runtime);
            heard += std::mem::take(&mut runtime.sounds)
                .iter()
                .filter(|s| s.resource == mercs_sim::audio::STARTUP_OPPOSING_SOUND)
                .count();
        }
    }
    let woke: Vec<usize> = held
        .iter()
        .copied()
        .filter(|&i| !held_now(runtime, i) && runtime.ai[i].rules.targets.working == me)
        .collect();
    let (mut up, mut idle, mut run) = (
        vec![-1.0; woke.len()],
        vec![0; woke.len()],
        vec![0; woke.len()],
    );
    let mut fled = vec![false; woke.len()];
    for tick in SECOND..380 * SECOND {
        step(runtime);
        for (n, &i) in woke.iter().enumerate() {
            let actor = &runtime.ai[i];
            if actor.mech.destroyed || !actor.mech.power.running() {
                continue;
            }
            if up[n] < 0.0 {
                #[allow(clippy::cast_precision_loss)]
                let seconds = tick as f32 / SECOND as f32;
                up[n] = seconds;
            }
            let state = actor.rules.state;
            if tick % (10 * SECOND) == 0 && std::env::var_os("SNIPE_TRACE").is_some() {
                let at = runtime.pilots[0].mech.position;
                println!(
                    "TRACE {i} {} s: state {state} target {:#x} saved {} speed {:.1} {:.0} m from him",
                    20 + tick / SECOND,
                    actor.rules.targets.working,
                    usize::from(!actor.rules.saved.is_empty()),
                    actor
                        .mech
                        .motion_x
                        .velocity
                        .hypot(actor.mech.motion_z.velocity),
                    apart(at, actor.mech.position) / 100.0
                );
            }
            let busy = ![
                AiState::Idle,
                AiState::Rest,
                AiState::Shutdown,
                AiState::Dead,
            ]
            .map(|idle| idle as i16)
            .contains(&state);
            // One that has had enough of him flees, and is done.
            fled[n] |= state == AiState::Flee as i16;
            run[n] = if busy || fled[n] { 0 } else { run[n] + 1 };
            idle[n] = idle[n].max(run[n] / SECOND);
        }
    }
    for i in 0..runtime.ai.len() {
        if hostile(runtime, i) {
            let torso = mercs_sim::damage::BodyLocation::CenterTorso.section_index();
            let torso = &mut runtime.ai[i].mech.sections[torso];
            (torso.internal, torso.front_armor) = (0.0, 0.0);
        }
    }
    for _ in 0..60 * SECOND {
        step(runtime);
    }
    Woken {
        held,
        woke,
        deaf,
        up,
        idle,
        heard,
        records: records(runtime),
        controls: runtime.mission.spec.stars[0]
            .objectives
            .iter()
            .map(mercs_sim::mission::ObjectiveSpec::is_control)
            .collect(),
    }
}

/// What the tests fly by: all four rules, or, to see each fail as it did
/// before them, what `SNIPE_RULES` names.
fn asked(runtime: &mut MissionRuntime) {
    let name = std::env::var("SNIPE_RULES").unwrap_or("all".to_owned());
    rules(&name, runtime);
}

/// **Enhanced flies by the rules and Classic by none of them**, waking
/// together on the Luthien missions alone.
#[test]
#[ignore = "needs the archive (MERCS_PRJ)"]
fn enhanced_has_the_rules_and_classic_has_none() {
    let bytes = archive();
    for (scene, preset, together) in [
        ("lut2scn1", Ruleset::ENHANCED, true),
        ("wol1scn1", Ruleset::ENHANCED, false),
        ("lut2scn1", Ruleset::CLASSIC, false),
    ] {
        let enhanced = preset == Ruleset::ENHANCED;
        let flight = start(&bytes, scene, preset);
        let runtime = &flight.session.runtime;
        assert_eq!(runtime.wake_together == WakeTogether::Together, together);
        assert_eq!(runtime.quick_start == QuickStart::Quick, enhanced);
        assert_eq!(runtime.range_falloff == RangeFalloff::Falls, enhanced);
        assert_eq!(runtime.long_fire == LongFire::Long, enhanced);
    }
}

/// **One hit wakes a held company on the Luthien missions, and each mission
/// goes on as it would** (`RULE` 158 and 159): for each held Mech in turn,
/// every held one within 600 m of it is after the player a second later (but
/// for `lut1`'s two ambushes, deaf to attack) and none farther off;
/// it walks three seconds after the hit;
/// one start-up is heard; when its own hold ends it does not stand idle; and
/// with every enemy destroyed at the same second the player's records end no
/// worse than where nobody was hit.
#[test]
#[ignore = "needs the archive (MERCS_PRJ)"]
fn a_hit_wakes_the_company_and_the_luthien_missions_go_on() {
    let bytes = archive();
    let mut seen = 0;
    let only = std::env::var("SNIPE_SCENE").ok();
    for scene in [
        "lut1scn1", "lut2scn1", "lut3scn1", "lut4scn1", "lut5scn1", "lut6scn1",
    ] {
        if only.as_ref().is_some_and(|only| only != scene) {
            continue;
        }
        let places = |i: usize, flight: &Assembled| flight.session.runtime.ai[i].mech.position;
        let control = hit_one(&bytes, scene, &asked, None);
        println!(
            "{scene}: {} held; {:?}",
            control.held.len(),
            control.records
        );
        let flight = start(&bytes, scene, Ruleset::ENHANCED);
        for (n, &struck) in control.held.iter().enumerate() {
            let woken = hit_one(&bytes, scene, &asked, Some(n));
            assert_eq!(woken.held, control.held);
            let near: Vec<usize> = control
                .held
                .iter()
                .copied()
                .filter(|&i| apart(places(i, &flight), places(struck, &flight)) <= 60_000.0)
                // An order that makes it deaf to attack keeps it asleep.
                .filter(|&i| !woken.deaf.contains(&i))
                .collect();
            println!(
                "{scene} AI {struck}: near {near:?}, woke {:?}, up at {:?}, idle {:?} s, {} heard",
                woken.woke, woken.up, woken.idle, woken.heard
            );
            assert_eq!(woken.woke, near, "{scene} {struck}");
            assert!(
                woken.up.iter().all(|up| (0.0..3.2).contains(up)),
                "{:?}",
                woken.up
            );
            assert!(
                woken.idle.iter().all(|idle| *idle <= 10),
                "{:?}",
                woken.idle
            );
            assert_eq!(woken.heard, near.len().min(1), "{scene} {struck}");
            for (now, was) in woken.records.iter().zip(&control.records) {
                if now != was {
                    println!("{scene} AI {struck}: {now:?}\n    where nobody was hit: {was:?}");
                }
            }
            // The player's own, group 0's: as they were, but that an enemy
            // who fights him does not break through his line, which is what
            // fails him by a control record (`lut2`, `lut5`).
            let own = woken.records[0].iter().zip(&control.records[0]);
            for (n, (now, was)) in own.enumerate() {
                let spared = *now == Status::Pending && control.controls[n];
                assert!(now == was || spared, "{scene} {struck}: record {n}");
            }
            seen += 1;
        }
    }
    assert!(seen > 2, "{seen}");
}

/// One shot of record `name`, the player's, straight down onto `at` from
/// `over` world units above it, its muzzle noted as a fired one's is. What it
/// did there: the point it struck, if it struck.
fn drop_on(runtime: &mut MissionRuntime, name: &str, at: Vector3, over: f32) -> Option<Vector3> {
    let class = mercs_sim::weapon_catalog::index_of(name)
        .and_then(mercs_sim::weapon_catalog::class)
        .expect("a record");
    let from = Vector3 {
        y: at.y + over,
        ..at
    };
    let source = runtime.player_shot_source();
    let spawned = runtime.projectiles.spawn_from(
        mercs_sim::projectiles::Spawn {
            position: from,
            velocity: Vector3 {
                x: 0.0,
                y: -2_000.0,
                z: 0.0,
            },
            acceleration: Vector3::default(),
            damage: class.damage_per_projectile,
            heat_payload: 0.0,
            source,
            impact_effect: class.impact_effect,
            lifetime_ticks: 200,
            cadence_remainder: 0,
            weapon_type: class.weapon_type,
            streak: false,
            carries_light: false,
            target: None,
        },
        0,
    );
    let mercs_sim::projectiles::SpawnOutcome::Created(entry) = spawned else {
        panic!("no room for {name}");
    };
    if runtime.range_falloff == RangeFalloff::Falls {
        runtime
            .projectiles
            .note_muzzle(entry, from, class.maximum_range_units);
    }
    for _ in 0..150 {
        runtime.step(&MechInput::default());
        if let Some(met) = runtime.step_impacts.iter().find(|i| i.entry == entry) {
            return Some(met.position);
        }
    }
    None
}

/// **Full to the listed range, a straight line to nothing at twice it**
/// (`RULE` 160): on a Mech and on a building, a PPC's splash with its bolt
/// and a missile's whole; and every shot anybody fires is under the rule.
#[test]
#[ignore = "needs the archive (MERCS_PRJ)"]
fn damage_falls_off_past_the_listed_range() {
    let bytes = archive();
    let mut flight = start(&bytes, "lut2scn1", Ruleset::ENHANCED);
    let runtime = &mut flight.session.runtime;
    asked(runtime);
    runtime.wake_together = WakeTogether::Alone;
    for _ in 0..10 * SECOND {
        runtime.step(&MechInput::default());
    }
    let falls = runtime.range_falloff == RangeFalloff::Falls;
    let sleeper = (0..runtime.ai.len())
        .find(|&i| runtime.is_held(i))
        .expect("a held Mech");
    // Deaf to attack it stays where it is, and nobody else shoots.
    runtime.ai[sleeper].order_flags |= 1;
    for actor in &mut runtime.ai {
        actor.mech.slots.clear();
    }
    // What one shot from `over` takes off it: at the strike, and by the
    // splash after it.
    let one = |runtime: &mut MissionRuntime, name: &str, over: f32| -> (f32, f32, f32) {
        for section in &mut runtime.ai[sleeper].mech.sections {
            (section.front_armor, section.rear_armor, section.internal) = (500.0, 500.0, 500.0);
        }
        let class = mercs_sim::weapon_catalog::index_of(name)
            .and_then(mercs_sim::weapon_catalog::class)
            .expect("a record");
        let at = runtime.ai[sleeper].mech.position;
        let full = whole(&runtime.ai[sleeper].mech);
        let met = drop_on(runtime, name, at, over).expect("it strikes");
        let direct = full - whole(&runtime.ai[sleeper].mech);
        for _ in 0..600 {
            runtime.step(&MechInput::default());
        }
        let both = full - whole(&runtime.ai[sleeper].mech);
        let flown = at.y + over - met.y;
        (direct, both - direct, flown / class.maximum_range_units)
    };
    for (name, points, fades) in [
        ("PPC", 10.0, true),
        ("LRM5", 1.0, false),
        ("AC10", 10.0, true),
    ] {
        let (_, near_splash, _) = one(runtime, name, 10_000.0);
        for share in [0.9, 1.2, 1.5, 1.8, 2.1] {
            let listed = mercs_sim::weapon_catalog::index_of(name)
                .and_then(mercs_sim::weapon_catalog::class)
                .expect("a record")
                .maximum_range_units;
            let (direct, splash, flown) = one(runtime, name, listed * share);
            let left = (2.0 - flown).clamp(0.0, 1.0);
            println!(
                "{name} at {flown:.2} of its range: {direct:.2} direct, {splash:.2} splash; near {points:.2}, {near_splash:.2}"
            );
            let splashes = if fades {
                near_splash * left
            } else {
                near_splash
            };
            // The splash's first pulse lands on the tick the shot does.
            assert!(
                (direct + splash - points * left - splashes).abs() < 0.3,
                "{name} at {flown:.2}: {direct} and {splash}"
            );
        }
    }

    // A building, the first one a shot straight down meets.
    let links = runtime.scenery_statics.iter().enumerate();
    let buildings: Vec<(usize, i32)> = links
        .filter_map(|(n, link)| {
            let link = link.as_ref().filter(|link| link.category != 0xB0)?;
            let slot = i32::from(link.handle.slot());
            let alive = runtime.world.statics.get(slot)?.hit_points > 0;
            alive.then_some((n, slot))
        })
        .collect();
    let taken = |runtime: &mut MissionRuntime, (index, slot): (usize, i32), share: f32| {
        let space = &runtime.scenery[index];
        let top = Vector3 {
            x: f32::midpoint(space.min.x, space.max.x),
            y: space.max.y,
            z: f32::midpoint(space.min.z, space.max.z),
        };
        let object = runtime.world.statics.get_mut(slot).expect("it stands");
        object.hit_points = 1_000;
        drop_on(runtime, "AC20", top, 27_000.0 * share);
        1_000 - runtime.world.statics.get(slot).map_or(0, |o| o.hit_points)
    };
    let hit = buildings
        .into_iter()
        .find(|&building| taken(runtime, building, 0.5) > 0)
        .expect("a building");
    for (share, points) in [(0.5, 20), (1.5, 10), (2.1, 0)] {
        let off = taken(runtime, hit, share);
        println!("AC20 at {share} of its range: {off} off a building");
        assert!((off - points).abs() <= 1, "{share}: {off}");
    }

    // Every shot fired is noted: the player's, and the Uller's at him.
    let mut flight = start(&bytes, "lut2scn1", Ruleset::ENHANCED);
    let runtime = &mut flight.session.runtime;
    asked(runtime);
    let mut fired = [0; 2];
    arm(runtime);
    let far = Vector3 {
        x: 1.0e6,
        ..Vector3::default()
    };
    for tick in 0..60 * SECOND {
        runtime.step(&MechInput {
            fire_all: tick % SECOND == 0,
            ..MechInput::default()
        });
        let me = runtime.player_shot_source();
        for (entry, shot) in runtime.projectiles.live_entries() {
            fired[usize::from(shot.source != me)] += 1;
            let left = runtime.projectiles.damage_left(entry, far);
            assert_eq!(left == 0.0, falls, "{shot:?}");
        }
    }
    assert!(falls && fired.iter().all(|n| *n > 0), "{fired:?}");
}
