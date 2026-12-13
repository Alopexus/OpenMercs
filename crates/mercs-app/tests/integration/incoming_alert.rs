//! **Which hostile missiles the incoming-missile warning shows** (ADR 0119,
//! ADR 0123), counted per missile over whole fights: the test before ADR
//! 0119 (closing on the player, of another team's, within reach), ADR
//! 0119's rule (`hud::IncomingRule::TargetsHim`), and ADR 0123's
//! (`hud::IncomingRule::PassesNear`, aimed at him or any hostile missile
//! whose path passes near him) at a range of margins, with what each
//! missile struck.
//!
//! **Ignored by default**; it needs an original archive.
//!
//! ```text
//! MERCS_PRJ=".../MW2.PRJ" \
//!   cargo test -p mercs-app --release --test integration incoming_alert:: \
//!   -- --ignored --nocapture --test-threads=1
//! ```
//!
//! It is the evidence the margin (`hud::INCOMING_NEAR`) is set from. For
//! every missile it records how near its projected course came to his hit
//! sphere's edge on a closing tick (`path`, the least; negative inside;
//! `hud::course_approach`, a guided missile's line to where its seeker
//! steers, and for comparison `straight`, its own path carried on),
//! how near the missile itself actually came (`pass`, the least over its
//! life), and for a guided missile at someone else how far that someone
//! stood from him (`neighbour`) and where its strike fell from them
//! (`spread`). Then, per margin, which missiles warn and on how many ticks.
//! And it is the pass both ADRs ask for: **every missile that struck him
//! warned** under the default rule before it struck.
//!
//! Each scene is flown twice: the player standing (`still`) and walking a
//! wide circle with his trigger held (`walking`), so his own motion is in
//! the numbers. One line per run and kind, `ALERT <scene> <drive> ...`,
//! and a `SUMMARY` over every run at the end.

use std::collections::BTreeMap;

use mercs_app::hud::{
    INCOMING_NEAR, IncomingRule, closest_approach, closing_missiles, course_approach, steering_at,
    targets_player, warns_of,
};
use mercs_assets::mission_runtime as assembly;
use mercs_sim::mech::MechInput;
use mercs_sim::mission_runtime::MissionRuntime;
use mercs_sim::projectiles::Projectile;

use crate::common::archive;
use crate::mission_fight::fight_mission;

/// Scenes whose hostiles fire missiles at the player and his lance:
/// `med1scn1` (the fight suite's), `buz1scn1` (the self-test's locked
/// fighters), `lut1scn1` and `mcc1scn1` (the fight suite's other two that
/// trade damage). Overridable through `MERCS_ALERT_SCENES`, comma-separated.
const SCENES: [&str; 4] = ["med1scn1", "buz1scn1", "lut1scn1", "mcc1scn1"];

/// About 220 seconds at 182 Hz, as the fight suite flies.
const TICKS: u32 = 40_000;

/// The margins beyond his sphere's edge ADR 0123's rule is counted at, in
/// world units (100 a metre).
const MARGINS: [f32; 8] = [
    0.0, 250.0, 500.0, 1_000.0, 1_500.0, 2_000.0, 3_000.0, 5_000.0,
];

/// What a missile ended on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Fate {
    /// The player.
    Him,
    /// Another placed actor.
    Other,
    /// Struck something that is not an actor: the ground or the world.
    World,
    /// Its life ended, or its entry emptied with no impact.
    Expired,
    /// Still flying when the run ended.
    Flying,
}

/// What a missile was, by what it carried on its first closing tick.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Kind {
    /// Steered at the player.
    GuidedAtHim,
    /// Steered at someone else.
    GuidedAtOther,
    /// Steering at nothing.
    Unguided,
}

/// One missile's life as the HUD saw it.
#[derive(Debug, Clone)]
struct Track {
    elapsed: i32,
    kind: Option<Kind>,
    /// What it was steered at on its first closing tick.
    target: Option<u32>,
    /// Ticks it passed the closing test.
    closing: u32,
    /// Ticks ADR 0119's rule warned, and ADR 0123's at each margin.
    warned_0119: u32,
    warned: [u32; MARGINS.len()],
    /// Whether the default rule warned on its first closing tick.
    warned_first: bool,
    /// The least its path ran beyond his sphere on a closing tick, the
    /// most while it was not steered at him (for a missile that struck
    /// him: the margin that would have kept its warning up), and the
    /// least the missile itself came.
    path_least: f32,
    path_most: f32,
    pass_least: f32,
    /// The least its own path, carried straight on, ran beyond his sphere.
    straight_least: f32,
    /// A guided missile at someone else: how far they stood from him on
    /// its first closing tick (feet to feet, level).
    neighbour: Option<f32>,
}

impl Track {
    fn new(elapsed: i32) -> Self {
        Self {
            elapsed,
            kind: None,
            target: None,
            closing: 0,
            warned_0119: 0,
            warned: [0; MARGINS.len()],
            warned_first: false,
            path_least: f32::INFINITY,
            path_most: f32::NEG_INFINITY,
            pass_least: f32::INFINITY,
            straight_least: f32::INFINITY,
            neighbour: None,
        }
    }
}

/// Per kind and fate: missiles, closing ticks, and per rule the missiles
/// that warned at least once and the ticks they warned.
#[derive(Debug, Default, Clone, Copy)]
struct Tally {
    missiles: u32,
    closing_ticks: u32,
    ever_0119: u32,
    ticks_0119: u32,
    ever: [u32; MARGINS.len()],
    ticks: [u32; MARGINS.len()],
    warned_first: u32,
}

impl Tally {
    fn add(&mut self, other: &Tally) {
        self.missiles += other.missiles;
        self.closing_ticks += other.closing_ticks;
        self.ever_0119 += other.ever_0119;
        self.ticks_0119 += other.ticks_0119;
        self.warned_first += other.warned_first;
        for i in 0..MARGINS.len() {
            self.ever[i] += other.ever[i];
            self.ticks[i] += other.ticks[i];
        }
    }
}

/// One missile that did not strike him, as the summary lists it.
#[derive(Debug, Clone)]
struct Miss {
    kind: Kind,
    fate: Fate,
    path: f32,
    pass: f32,
    straight: f32,
    neighbour: Option<f32>,
    spread: Option<f32>,
}

#[derive(Default)]
struct Run {
    tallies: BTreeMap<(Kind, Fate), Tally>,
    /// Missiles that struck him: the most their path ran beyond his
    /// sphere on a closing tick while it was not steered at him.
    path_him: Vec<f32>,
    misses: Vec<Miss>,
    /// Missiles that struck him though no closing tick ever saw them.
    unseen_hits: u32,
}

impl Run {
    fn close(&mut self, track: Track, fate: Fate, spread: Option<f32>) {
        let Some(kind) = track.kind else {
            if fate == Fate::Him {
                self.unseen_hits += 1;
            }
            return;
        };
        let tally = self.tallies.entry((kind, fate)).or_default();
        tally.missiles += 1;
        tally.closing_ticks += track.closing;
        tally.ever_0119 += u32::from(track.warned_0119 > 0);
        tally.ticks_0119 += track.warned_0119;
        tally.warned_first += u32::from(track.warned_first);
        for (i, ticks) in track.warned.iter().enumerate() {
            tally.ever[i] += u32::from(*ticks > 0);
            tally.ticks[i] += ticks;
        }
        match fate {
            Fate::Him if track.path_most.is_finite() => self.path_him.push(track.path_most),
            Fate::Him | Fate::Flying => {}
            _ if kind != Kind::GuidedAtHim => self.misses.push(Miss {
                kind,
                fate,
                path: track.path_least,
                pass: track.pass_least,
                straight: track.straight_least,
                neighbour: track.neighbour,
                spread,
            }),
            _ => {}
        }
    }
}

fn scenes() -> Vec<String> {
    std::env::var("MERCS_ALERT_SCENES").map_or_else(
        |_| SCENES.iter().map(|s| (*s).to_string()).collect(),
        |list| list.split(',').map(|s| s.trim().to_string()).collect(),
    )
}

fn group_teams(bytes: &[u8], scene: &str) -> Vec<Option<u32>> {
    let resources = assembly::bwd_resources(bytes);
    let closure = assembly::closure_of(&resources, scene);
    mercs_assets::groups::assemble(&closure, |_| None)
        .groups
        .iter()
        .map(|group| group.team_identity)
        .collect()
}

/// The feet of the placed actor whose handle is `id`, `(x, z)`.
fn actor_feet(runtime: &MissionRuntime, id: u32) -> Option<(f32, f32)> {
    let index = runtime
        .actor_handles
        .iter()
        .position(|handle| handle.map(|h| u32::from(h.0)) == Some(id))?;
    let actor = runtime.actors.get(index)?;
    Some((actor.x, actor.z))
}

fn level(a: (f32, f32), b: (f32, f32)) -> f32 {
    (a.0 - b.0).hypot(a.1 - b.1)
}

fn fly(runtime: &mut MissionRuntime, teams: &[Option<u32>], input: &MechInput) -> Run {
    let player = runtime.player_shot_source();
    let mut run = Run::default();
    let mut tracks: BTreeMap<usize, Track> = BTreeMap::new();
    for _ in 0..TICKS {
        // What the HUD reads this frame: the state the last step left.
        let (centre, radius) = runtime.pilot_target(0).map_or_else(
            || {
                let mech = &runtime.pilots[0].mech;
                (mech.position, mech.spec.collision_radius)
            },
            |target| (target.sphere_centre, target.sphere_radius),
        );
        let feet = {
            let p = runtime.pilots[0].mech.position;
            (p.x, p.z)
        };
        let closing: Vec<*const Projectile> = closing_missiles(runtime, teams)
            .map(|(shot, _)| std::ptr::from_ref(shot))
            .collect();
        for (entry, shot) in runtime.projectiles.live_entries() {
            if !mercs_sim::projectiles::sheds_trail(shot.weapon_type) {
                continue;
            }
            // A new missile in an entry whose last was never seen to end.
            if tracks
                .get(&entry)
                .is_some_and(|t| shot.elapsed_ticks < t.elapsed)
            {
                let old = tracks.remove(&entry).expect("checked");
                run.close(old, Fate::Expired, None);
            }
            let track = tracks
                .entry(entry)
                .or_insert_with(|| Track::new(shot.elapsed_ticks));
            track.elapsed = shot.elapsed_ticks;
            let to = (
                shot.position.x - centre.x,
                shot.position.y - centre.y,
                shot.position.z - centre.z,
            );
            let pass = (to.0 * to.0 + to.1 * to.1 + to.2 * to.2).sqrt() - radius;
            track.pass_least = track.pass_least.min(pass);
            if !closing.contains(&std::ptr::from_ref(shot)) {
                continue;
            }
            let at = steering_at(runtime, shot);
            if track.kind.is_none() {
                track.kind = Some(match shot.target {
                    Some(target) if target == player => Kind::GuidedAtHim,
                    Some(_) => Kind::GuidedAtOther,
                    None => Kind::Unguided,
                });
                track.target = shot.target;
                track.warned_first = warns_of(
                    shot,
                    player,
                    centre,
                    radius,
                    IncomingRule::PassesNear(INCOMING_NEAR),
                    at,
                );
                if let Some(target) = shot.target.filter(|t| *t != player) {
                    track.neighbour = actor_feet(runtime, target).map(|at| level(at, feet));
                }
            }
            track.closing += 1;
            track.warned_0119 += u32::from(targets_player(shot, player, centre, radius));
            for (i, near) in MARGINS.iter().enumerate() {
                let rule = IncomingRule::PassesNear(*near);
                track.warned[i] += u32::from(warns_of(shot, player, centre, radius, rule, at));
            }
            let path = course_approach(shot, centre, at) - radius;
            track.path_least = track.path_least.min(path);
            let straight = closest_approach(shot, centre) - radius;
            track.straight_least = track.straight_least.min(straight);
            if shot.target != Some(player) {
                track.path_most = track.path_most.max(path);
            }
        }
        let before: Vec<usize> = tracks.keys().copied().collect();
        runtime.step(input);
        let actors: Vec<u32> = runtime
            .actor_handles
            .iter()
            .flatten()
            .map(|handle| u32::from(handle.0))
            .collect();
        for impact in &runtime.step_impacts {
            if let Some(track) = tracks.remove(&impact.entry) {
                let fate = if impact.target == player {
                    Fate::Him
                } else if actors.contains(&impact.target) {
                    Fate::Other
                } else {
                    Fate::World
                };
                // Where a guided missile at someone else fell from them.
                let spread = track
                    .target
                    .filter(|t| *t != player)
                    .and_then(|t| actor_feet(runtime, t))
                    .map(|at| level(at, (impact.position.x, impact.position.z)));
                run.close(track, fate, spread);
            }
        }
        for entry in before {
            let live = runtime
                .projectiles
                .live_entries()
                .any(|(index, _)| index == entry);
            if !live && let Some(track) = tracks.remove(&entry) {
                run.close(track, Fate::Expired, None);
            }
        }
    }
    for (_, track) in std::mem::take(&mut tracks) {
        run.close(track, Fate::Flying, None);
    }
    run
}

fn tally_line(label: &str, kind: Kind, fate: Fate, tally: &Tally) -> String {
    let margins: Vec<String> = MARGINS
        .iter()
        .enumerate()
        .map(|(i, m)| format!("m{m:.0}={}/{}", tally.ever[i], tally.ticks[i]))
        .collect();
    format!(
        "{label} kind={kind:?} fate={fate:?} missiles={} closing_ticks={} \
         a0119={}/{} {} (missiles warned/ticks warned) warned_first(default)={}",
        tally.missiles,
        tally.closing_ticks,
        tally.ever_0119,
        tally.ticks_0119,
        margins.join(" "),
        tally.warned_first
    )
}

fn report(scene: &str, drive: &str, radius: f32, run: &mut Run) {
    for ((kind, fate), tally) in &run.tallies {
        println!(
            "{}",
            tally_line(&format!("ALERT {scene} {drive}"), *kind, *fate, tally)
        );
    }
    run.path_him.sort_by(f32::total_cmp);
    println!(
        "ALERT {scene} {drive} radius={radius:.0} unseen_hits={} \
         path_him(most beyond his sphere, untargeted ticks)={:?}",
        run.unseen_hits,
        run.path_him
            .iter()
            .map(|v| v.round() as i32)
            .collect::<Vec<_>>()
    );
}

fn summarise(runs: &[(String, Run)]) {
    let mut total: BTreeMap<(Kind, Fate), Tally> = BTreeMap::new();
    for (_, run) in runs {
        for (key, tally) in &run.tallies {
            total.entry(*key).or_default().add(tally);
        }
    }
    for ((kind, fate), tally) in &total {
        println!("{}", tally_line("SUMMARY", *kind, *fate, tally));
    }
    let mut misses: Vec<(&str, &Miss)> = runs
        .iter()
        .flat_map(|(label, run)| run.misses.iter().map(move |m| (label.as_str(), m)))
        .collect();
    misses.sort_by(|a, b| a.1.path.total_cmp(&b.1.path));
    // Per margin: of the missiles that did not strike him (guided at
    // someone else, or unguided), how many warned, how many of those the
    // missile itself really passed within the margin, and how many real
    // near passes did not warn.
    for near in MARGINS {
        let warned = misses.iter().filter(|(_, m)| m.path <= near).count();
        let warned_real = misses
            .iter()
            .filter(|(_, m)| m.path <= near && m.pass <= near)
            .count();
        let real_unwarned = misses
            .iter()
            .filter(|(_, m)| m.pass <= near && m.path > near)
            .count();
        let at_others = misses
            .iter()
            .filter(|(_, m)| m.kind == Kind::GuidedAtOther && m.path <= near)
            .count();
        println!(
            "SUMMARY margin={near:.0}: misses={} warned={warned} (guided at another \
             {at_others}) of_them_really_passed_within={warned_real} \
             really_passed_within_unwarned={real_unwarned}",
            misses.len()
        );
    }
    for (label, m) in misses.iter().filter(|(_, m)| m.path <= 6_000.0) {
        println!(
            "SUMMARY miss {label} {:?} {:?} path={:.0} pass={:.0} straight={:.0} neighbour={:?} spread={:?}",
            m.kind,
            m.fate,
            m.path,
            m.pass,
            m.straight,
            m.neighbour.map(|v| v.round() as i32),
            m.spread.map(|v| v.round() as i32)
        );
    }
    let at_others: Vec<(i32, i32, i32, i32, i32)> = misses
        .iter()
        .filter(|(_, m)| m.kind == Kind::GuidedAtOther)
        .map(|(_, m)| {
            (
                m.neighbour.map_or(-1, |v| v.round() as i32),
                m.path.round() as i32,
                m.pass.round() as i32,
                m.straight.round() as i32,
                m.spread.map_or(-1, |v| v.round() as i32),
            )
        })
        .collect();
    println!(
        "SUMMARY guided at another: (neighbour, path, pass, straight, spread) = {at_others:?}"
    );
}

#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn the_warning_shows_the_missiles_that_strike_him() {
    let bytes = archive();
    let mut unwarned_hits = Vec::new();
    let mut runs = Vec::new();
    for scene in scenes() {
        let teams = group_teams(&bytes, &scene);
        let drives = [
            ("still", MechInput::default()),
            (
                "walking",
                MechInput {
                    throttle: 0.6,
                    turn: 0.15,
                    selected_weapon: Some(0),
                    fire: true,
                    ..MechInput::default()
                },
            ),
        ];
        for (drive, input) in drives {
            let mut runtime = fight_mission(&bytes, &scene, None);
            let radius = runtime.pilot_target(0).map_or(-1.0, |t| t.sphere_radius);
            let mut run = fly(&mut runtime, &teams, &input);
            report(&scene, drive, radius, &mut run);
            let default = MARGINS.iter().position(|m| *m == INCOMING_NEAR);
            for ((kind, fate), tally) in &run.tallies {
                let warned = default.map_or(tally.ever_0119, |i| tally.ever[i]);
                if *fate == Fate::Him && warned < tally.missiles {
                    unwarned_hits.push(format!(
                        "{scene} {drive} {kind:?}: {} of {} struck him unwarned",
                        tally.missiles - warned,
                        tally.missiles
                    ));
                }
            }
            runs.push((format!("{scene}/{drive}"), run));
        }
    }
    summarise(&runs);
    assert!(
        unwarned_hits.is_empty(),
        "missiles struck him with no warning: {unwarned_hits:?}"
    );
}
