//! Asserts that actors in an original scene cannot occupy each other.
//!
//! **Ignored by default**; it needs an original archive.
//!
//! ```text
//! MERCS_PRJ=".../MW2.PRJ" \
//!   cargo test -p mercs-app --test integration mission_collision:: -- --ignored --nocapture
//! ```
//!
//! **Why this exists, and why it is not a kernel test.** `mercs_sim::collision`
//! pins the sweep's arithmetic on two actors placed by hand. What it cannot pin
//! is the property a player actually sees, which is about a *mission*: eleven
//! Mechs converging on each other over forty thousand ticks, in a world, with
//! the AI steering them — and none of them ever standing inside another one.
//! That is a join between the sweep, the actor table's ordering, the chassis
//! radii read out of the archive and the point in the step where collision runs,
//! and every one of those is individually correct in a version that fails this.
//!
//! **The measurement is a depth, not a count.** Two actors touching for a
//! thousand ticks is fine and is what a shoving match looks like; two actors
//! sharing a centre for one tick is the fault. Counting contacts cannot tell
//! those apart and the deepest overlap can.
//!
//! It also guards the consequences a collision has on the manoeuvre layer,
//! because those are joins rather than kernel rules: the charge ending on what it
//! runs into, and manoeuvre 10 — the unstick — being selected at all, which needs
//! a contact that survives from one update to the next and therefore needs the
//! world half of the solver. Both were zero for the whole life of this project
//! and are asserted non-zero here.
//!
//! It measures with a **true** distance while the sweep separates using the
//! original's approximate magnitude, which reads up to thirteen per cent low off
//! an axis. So a residual overlap of a few tens of units is expected and is the
//! anisotropy rather than a failure to separate; the thresholds are set well
//! inside that and well outside a real interpenetration.

use crate::common::archive;
use mercs_app::geometry::measure_actors;
use mercs_app::world;
use mercs_assets::mission_runtime as assembly;
use mercs_sim::mech::MechInput;
use mercs_sim::mission_runtime::StandIns;
use mercs_sim::weapons::WeaponClass;
use std::collections::BTreeMap;

/// Long enough for a lance to close and trade: about 220 seconds at 182 Hz.
const TICKS: u32 = 40_000;

/// Three scenes with different shapes: a city street, a canyon with the
/// archive's largest lance, and the open ground whose actors start furthest out.
const SCENES: &[&str] = &["bet3scn1", "lut4scn1", "dou1scn1"];

/// The deepest true-distance overlap tolerated, in world units.
///
/// **The bound is the approximate magnitude, not a tolerance chosen to pass.**
/// The sweep separates a pair to the sum of their radii as `0x100461FE` measures
/// it, and that reads up to thirteen per cent low off an axis, so a true
/// distance can be that much shorter. A Mech's authored radius runs from 440 to
/// 890, so the worst case for a pair of the largest is about 230 units.
///
/// The three scenes reach 32, 0 and 32 between actors and 4, 68 and 14 against
/// the player, all comfortably inside it. Since `RULE` 80 every pair is
/// measured in the frame the sweep separates it in, its two origins (V9's
/// pair frame): 57, 68 and 0 between actors, 33, 0 and 0 against the player
/// (2026-10-25; at the feet a Mech walking over a toppled lancemate's legs
/// read 658). **The figure that matters is the one
/// this replaces**: the same measurement before any of this existed reached
/// 1,243, 1,474, 1,498 and 1,499 — an overlap equal to the whole separation,
/// which is two Mechs sharing a centre.
const MAX_OVERLAP: f32 = 250.0;

fn catalog(class: u32) -> Option<WeaponClass> {
    mercs_sim::weapon_catalog::class(class)
}

fn stand_ins() -> StandIns {
    StandIns {
        place_player_at_spawn: false,
        ..crate::common::stand_ins()
    }
}

/// The deepest overlap seen on one scene, between actors and against the player.
struct Overlap {
    actors: f32,
    player: f32,
    actor_ticks: u64,
    /// The earliest tick any pair overlapped, which distinguishes "we opened a
    /// hole during start-up" from "trajectories changed and they met later".
    first_overlap_tick: Option<i32>,
    player_ticks: u64,
    collisions: u64,
    world: u64,
    damage: f32,
    /// Manoeuvres ended by a collision, by arm.
    ended_by_collision: BTreeMap<i16, u64>,
    /// Runs of the charge that started at all, so the ratio means something.
    charges: u64,
    /// Contacts that lasted two updates in a row, which is what the forced
    /// unstick needs and what only a fixed obstacle produces.
    sustained: u64,
    /// Manoeuvres entered, by arm.
    arm_entries: BTreeMap<i16, u64>,
    /// **Per actor**, so a total can be attributed rather than only counted.
    ///
    /// A total answers "did this happen in the scene"; it cannot answer "did
    /// this happen to the actor it is a claim about". The weld test below needs
    /// the second, and it asserted the first for a year — which is why it began
    /// failing the moment some *other* actor entered the unstick.
    sustained_by_actor: Vec<u64>,
    unsticks_by_actor: Vec<u64>,
    /// How far each actor ever got from where it spawned, per actor, for the
    /// same reason.
    travelled_by_actor: Vec<f32>,
    /// The furthest any one actor got from where it spawned.
    ///
    /// **The liveness guard, and it replaces a collision count.** A scene that
    /// produces no contact is a legitimate outcome — two of `dou1scn1`'s four
    /// actors are authored to stand parked and the other two walk into nothing —
    /// so "did anybody collide" cannot tell a quiet mission from a dead one. A
    /// scene whose actors never leave their spawns is the vacuous case, and this
    /// is what says so.
    travelled: f32,
}

/// The forced unstick: the combat-manoeuvre selector's arm 10, and the only
/// arm a sustained world contact can force.
const UNSTICK: i16 = 10;

/// Which actor this scene welds, measured rather than named: the one that
/// spends the most ticks in sustained contact.
///
/// **It is measured because its identity is not stable.** The doc comment on
/// the weld test records that this changed once already, when parked actors
/// stopped walking, and it invalidated the assertion that was pinned to the old
/// one. An index written into a test would go stale in exactly the same silence.
fn most_welded(overlap: &Overlap) -> usize {
    overlap
        .sustained_by_actor
        .iter()
        .enumerate()
        .max_by_key(|(_, ticks)| **ticks)
        .map_or(0, |(index, _)| index)
}

fn run(bytes: &[u8], scene: &str) -> Overlap {
    run_with_snap(bytes, scene, false)
}

fn run_with_snap(bytes: &[u8], scene: &str, snap: bool) -> Overlap {
    run_with(bytes, scene, snap, None)
}

/// [`run_with_snap`], and with the ground relief on at `relief`'s strength
/// when it names one (ADR 0048).
fn run_with(bytes: &[u8], scene: &str, snap: bool, relief: Option<f32>) -> Overlap {
    let resources = assembly::bwd_resources(bytes);
    let closure = assembly::closure_of(&resources, scene);
    assert!(!closure.is_empty(), "{scene} resolved to nothing");
    let groups = mercs_assets::groups::assemble(&closure, |_| None);
    let stand_ins = StandIns {
        ground_relief: relief.is_some(),
        ..stand_ins()
    };
    let (mut runtime, report) = assembly::assemble(bytes, &closure, &groups, &catalog, stand_ins)
        .expect("the scene should assemble into a runnable mission");
    assert!(report.actors_live > 1, "a collision test needs two actors");
    measure_actors(bytes, &mut runtime, &report);
    // In the mission's own world, because what an actor walks around changes
    // where it ends up and therefore what it walks into.
    let scene_world = world::assemble(bytes, &closure);
    scene_world.install(&mut runtime, &report.statics);
    if let Some(strength) = relief {
        let installed =
            mercs_app::relief_install::install(&scene_world, &mut runtime, scene, strength)
                .unwrap_or_else(|why| panic!("{scene}: no relief: {why:?}"));
        println!("{installed}");
    }

    // **Every chassis authors a radius**, and a zero would silently make an actor
    // a point that nothing can collide with.
    assert!(
        runtime.pilots[0].mech.spec.collision_radius > 0.0,
        "the player's chassis authors no collision radius"
    );
    for actor in &runtime.ai {
        assert!(
            actor.mech.spec.collision_radius > 0.0,
            "an actor's chassis authors no collision radius"
        );
    }
    // **The player drives from the first tick**, as it did when these scenes
    // were measured: a mission's player now spawns powered down for six to
    // eight seconds, which moves every engagement that follows it.
    runtime.pilots[0].mech.power = mercs_sim::movement::PowerState::default();
    // The reproducer switch. See `MechState::horizontal_velocity_snap`.
    runtime.pilots[0].mech.horizontal_velocity_snap = snap;
    for actor in &mut runtime.ai {
        actor.mech.horizontal_velocity_snap = snap;
    }

    let input = MechInput {
        throttle: 0.6,
        selected_weapon: Some(0),
        fire: true,
        ..MechInput::default()
    };

    let mut overlap = Overlap {
        actors: 0.0,
        player: 0.0,
        actor_ticks: 0,
        first_overlap_tick: None,
        player_ticks: 0,
        collisions: 0,
        world: 0,
        damage: 0.0,
        ended_by_collision: BTreeMap::new(),
        charges: 0,
        sustained: 0,
        arm_entries: BTreeMap::new(),
        sustained_by_actor: vec![0; runtime.ai.len()],
        unsticks_by_actor: vec![0; runtime.ai.len()],
        travelled_by_actor: vec![0.0; runtime.ai.len()],
        travelled: 0.0,
    };
    let spawns: Vec<_> = runtime.ai.iter().map(|a| a.mech.position).collect();
    // The manoeuvre each actor was running, and whether it was in contact, as of
    // the end of the previous update. **The pairing matters**: the manoeuvre
    // layer runs before collision does, so the abandon on update N reads the flag
    // update N-1 left behind, and comparing within one update finds nothing.
    let mut running: Vec<i16> = runtime.ai.iter().map(|a| a.manoeuvre.current).collect();
    let mut touching: Vec<bool> = vec![false; runtime.ai.len()];
    // **In three dimensions, because the sweep is a sphere test.** Measuring in
    // plan overstates the overlap wherever the ground has relief: on `lut4scn1`
    // an actor nearly a thousand units below the player on the canyon wall shares
    // its footprint and is nowhere near it. The separation the sweep enforces is
    // on the full offset, so that is what this has to compare against.
    let distance = |a: &mercs_sim::movement::Vector3, b: &mercs_sim::movement::Vector3| {
        let (dx, dy, dz) = (a.x - b.x, a.y - b.y, a.z - b.z);
        (dx * dx + dy * dy + dz * dz).sqrt()
    };
    // **In the frame the sweep separates the pair in** (V9's pair frame):
    // a pair the runtime's frame lifts is compared at its two origins, as
    // the sweep compares it, and any other at its positions. Measured at the
    // feet, a Mech walking over a toppled lancemate's legs, which the
    // original's frame allows because the lancemate's sphere follows its
    // body, read as hundreds of units of overlap.
    let frame = runtime.pair_frame;
    let separated = |a: &mercs_sim::mech::MechState, b: &mercs_sim::mech::MechState| {
        use mercs_sim::actor_pair_frame::{Framing, lifts};
        let (fa, fb) = (Framing::of(a), Framing::of(b));
        if !lifts(frame, fa, fb) {
            return distance(&a.position, &b.position);
        }
        let at = |m: &mercs_sim::mech::MechState, f: Framing| mercs_sim::movement::Vector3 {
            x: m.position.x + f.offset.x,
            y: m.position.y + f.offset.y,
            z: m.position.z + f.offset.z,
        };
        distance(&at(a, fa), &at(b, fb))
    };

    for _ in 0..TICKS {
        let step = runtime.step(&input);
        overlap.collisions += step.actor_collisions;
        overlap.world += step.world_collisions;
        overlap.damage += step.collision_damage;

        for (index, actor) in runtime.ai.iter().enumerate() {
            let arm = actor.manoeuvre.current;
            if arm == 8 && running[index] != 8 {
                overlap.charges += 1;
            }
            if arm >= 0 && arm != running[index] {
                *overlap.arm_entries.entry(arm).or_default() += 1;
                if arm == UNSTICK {
                    overlap.unsticks_by_actor[index] += 1;
                }
            }
            if touching[index] {
                if running[index] >= 0 && arm < 0 {
                    *overlap
                        .ended_by_collision
                        .entry(running[index])
                        .or_default() += 1;
                }
                if actor.collision.collided() {
                    overlap.sustained += 1;
                    overlap.sustained_by_actor[index] += 1;
                }
            }
            touching[index] = actor.collision.collided();
            running[index] = arm;
        }

        // **Between live actors.** A wreck is no longer a thing to be stood
        // clear of: an actor that runs into one throws its whole model and
        // goes on through where it stood (`0x1003551A`), and a wreck on the
        // ground runs no solver of its own (`0x1003884D`), so an actor whose
        // reactor is down — which runs none either (`0x1003450A`) — can drift
        // into one, in the original as here. `lut4scn1` does it to the
        // player's wreck.
        for first in 0..runtime.ai.len() {
            if runtime.ai[first].mech.destroyed {
                continue;
            }
            for second in (first + 1)..runtime.ai.len() {
                if runtime.ai[second].mech.destroyed {
                    continue;
                }
                let (a, b) = (&runtime.ai[first], &runtime.ai[second]);
                let separation = a.mech.spec.collision_radius + b.mech.spec.collision_radius;
                let depth = separation - separated(&a.mech, &b.mech);
                if depth > 0.0 {
                    overlap.actor_ticks += 1;
                    overlap.actors = overlap.actors.max(depth);
                    overlap.first_overlap_tick.get_or_insert(runtime.tick);
                }
            }
            if runtime.pilots[0].mech.destroyed {
                continue;
            }
            let a = &runtime.ai[first];
            let separation =
                a.mech.spec.collision_radius + runtime.pilots[0].mech.spec.collision_radius;
            let depth = separation - separated(&a.mech, &runtime.pilots[0].mech);
            if depth > 0.0 {
                overlap.player_ticks += 1;
                overlap.player = overlap.player.max(depth);
            }
            if let Some(spawn) = spawns.get(first) {
                let from_spawn = distance(&a.mech.position, spawn);
                overlap.travelled = overlap.travelled.max(from_spawn);
                overlap.travelled_by_actor[first] =
                    overlap.travelled_by_actor[first].max(from_spawn);
            }
        }
    }
    overlap
}

/// **And over the owner's stronger, regional ground** (N16): the same three
/// scenes at strength 20 under the current recipe, 11 (fixes-33: recipe 10 with the rivers'
/// courses mended; the water lane: recipe 9 with the rivers' beds opened at their broads; item 6 of the next
/// ten: recipe 7 with the stations and MercNet arenas held flat; item 11: recipe 7 is recipe 6
/// with bet1scn1's river cut in; R9: recipe 6 is recipe 5 with
/// cliffs cut through it; recipe 5, R8: recipe 4's regions with the masks'
/// rise at one width, and ridges, troughs and hills in the play area
/// itself), whose ground off the cliffs is held to a measured 35° rather
/// than a proven 30°: the AI still walks its paths over them and no two
/// actors stand inside each other.
///
/// **One test now for the three settings** (the tests' audit, C93): no relief
/// (`actors_in_an_original_scene_never_occupy_each_other`: no two Mechs ever
/// share the ground they stand on, the charge ends on what it runs into, and a
/// Mech held against a building is unstuck), the starting strength 1
/// (`actors_never_occupy_each_other_over_the_ground_relief`, ADR 0048: the AI's
/// paths still cross the scenes and every claim holds; the plan's G3
/// acceptance) and the regional ground at strength 20 under the recipe pinned
/// below (`actors_never_occupy_each_other_over_regional_relief_at_strength_20`).
/// Each setting prints its name before it runs, so a failure's captured output
/// names it.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn actors_never_occupy_each_other_over_every_relief_setting() {
    for (name, relief) in [
        ("actors_in_an_original_scene_never_occupy_each_other", None),
        (
            "actors_never_occupy_each_other_over_the_ground_relief",
            Some(1.0),
        ),
        (
            "actors_never_occupy_each_other_over_regional_relief_at_strength_20",
            Some(20.0),
        ),
    ] {
        println!("never occupy: {name} (relief {relief:?})");
        if relief == Some(20.0) {
            assert_eq!(
                mercs_app::relief_install::Recipe::CURRENT,
                mercs_app::relief_install::Recipe::V11,
                "{name}"
            );
        }
        never_occupy(relief);
    }
}

fn never_occupy(relief: Option<f32>) {
    let bytes = archive();
    let mut sustained = 0u64;
    let mut unsticks = 0u64;
    let mut charges = 0u64;
    let mut charge_stops = 0u64;
    let mut contacts = 0u64;
    for scene in SCENES {
        let overlap = run_with(&bytes, scene, false, relief);
        sustained += overlap.sustained;
        unsticks += overlap.arm_entries.get(&UNSTICK).copied().unwrap_or(0);
        println!("{scene}:");
        println!(
            "  deepest overlap  actor-actor {:>7.0}   actor-player {:>7.0}",
            overlap.actors, overlap.player
        );
        println!(
            "  ticks overlapping actor-actor {:>7}   actor-player {:>7}",
            overlap.actor_ticks, overlap.player_ticks
        );
        println!(
            "  first actor-actor overlap at tick {:?}   (start-up ends by 1447)",
            overlap.first_overlap_tick
        );
        println!(
            "  collisions: actor {:>6}  world {:>6}   player impact damage {:>7.2}",
            overlap.collisions, overlap.world, overlap.damage
        );
        println!(
            "  charges {:>7}   ended by a collision {:?}   sustained contacts {}",
            overlap.charges, overlap.ended_by_collision, overlap.sustained
        );
        println!("  arms entered {:?}", overlap.arm_entries);
        println!("  furthest an actor travelled {:>7.0}", overlap.travelled);

        charges += overlap.charges;
        charge_stops += overlap.ended_by_collision.get(&8).copied().unwrap_or(0);
        contacts += overlap.collisions + overlap.world;

        // **The liveness guard is travel, not contact** (2026-09-07). It used to
        // be `collisions + world > 0` per scene, and that stopped being a
        // statement about the runtime the day parked actors stopped walking:
        // `dou1scn1`'s only two collisions in forty thousand ticks were a pair
        // of Mechs their own live record had put in `shutdown`, driving into
        // people at four fifths throttle because nothing had shut their reactors
        // down. Fixing that took the scene to zero — a *better* mission, and a
        // guard that now failed. A scene where nobody collides is a legitimate
        // outcome; a scene where nobody moves is the vacuous one this needs to
        // catch. Contact is still required, in aggregate, below.
        assert!(
            overlap.travelled > 1_000.0,
            "{scene}: no actor got more than {:.0} units from its spawn, so              nothing in this scene ran and its overlap measurements assert nothing",
            overlap.travelled
        );
        assert!(
            overlap.actors < MAX_OVERLAP,
            "{scene}: two actors overlapped by {:.0} units, which is a Mech \
             standing inside another one rather than shouldering past it",
            overlap.actors
        );
        assert!(
            overlap.player < MAX_OVERLAP,
            "{scene}: an actor overlapped the player by {:.0} units",
            overlap.player
        );
    }

    // **Both of these were asserted to be zero, and now they are asserted not to
    // be.** That inversion is the whole result of the world half of the solver.
    //
    // A contact only lasts from one update to the next when something *fixed*
    // holds it: two Mechs resolve to exactly the sum of their radii and the
    // strict test clears them on the very next update, so an actor-only world can
    // never keep one. Manoeuvre 10 needs exactly that — a collision still
    // standing on the update after the one that ended the last arm — so on an
    // actor-only world it never fires at all.
    //
    // What holds a contact is a building. Over the three scenes that is 5,766
    // update-pairs of unbroken contact and six entries into manoeuvre 10, and both
    // were flatly zero for the whole life of this project before the swept query
    // ran.
    //
    // Asserted as a total rather than per scene because what holds a Mech is the
    // scene's own architecture: `bet3scn1` is a city street and does most of it,
    // `lut4scn1` is a canyon wide enough that nobody ran into it over these forty
    // thousand ticks. A per-scene assertion would be asserting the map.
    // **The charge's missing consequence.** Arm 8 runs the throttle wide open with
    // no reference to distance, so before collision existed the only thing that
    // could end it was its own ten-to-twenty-second deadline -- which is what
    // "enemy Mechs run through the player" was. Now a collision ends it, and the
    // ratio is what is asserted so it cannot pass on a run where the charge is
    // never selected at all.
    //
    // **A total across the three scenes rather than per scene**, and the reason is
    // a measurement rather than a convenience: whether a *particular* map's AI
    // reaches arm 8 inside forty thousand ticks is a property of that map's
    // engagement, not of the collision code this test is about. `dou1scn1` sits on
    // the edge of it -- three charges before its authored 0.8 gravity was read and
    // none after, because the same rescale that makes its Mechs a quarter faster
    // changes where they end up. That scene is the one the handover's "an actor a
    // kilometre out never closes" is about, and pinning this test to it would be
    // asserting the map.
    assert!(charges > 0, "the charge was never selected on any scene");
    assert!(
        charge_stops > 0,
        "{charges} charges across three scenes and not one ended on a collision"
    );

    assert!(
        contacts > 0,
        "not one contact across all three scenes, so the overlap measurements          above assert nothing"
    );
    assert!(
        sustained > 0,
        "no contact lasted two updates, so the world query is reaching nothing"
    );
    assert!(
        unsticks > 0,
        "manoeuvre 10 was never selected, and only a sustained world contact forces it"
    );
}

/// **The snap still welds.**
///
/// Turning the recovered post-integration horizontal snap on holds an actor
/// against whatever it is standing on: the collision push leaves a velocity
/// under a sixteenth, the snap makes it exactly zero, the step becomes exactly
/// zero, and the solver's step-of-nothing arm re-counts the contact. Every link
/// is recovered — see `MechState::horizontal_velocity_snap`.
///
/// # Why it runs on `dom1scn1`, and what it no longer claims
///
/// It ran on `bet3scn1` and pinned a second half: that the actor the snap welds
/// is offered the unstick (arm 10 of the combat-manoeuvre selector, reached only
/// through `attack`, `0x10009F0E` → `0x10062270`) and gets somewhere by it. That
/// held after `3383afe` put every scene's markers into the scene's own frame,
/// when the welded actor entered the unstick nine times and covered 48,665 units.
///
/// **It stopped reproducing when class 4 was built.** `bet3scn1` authors three
/// `TANKC`, and with them in the fight a Sentinel holds a world contact whether
/// the snap is on or not: 4,241 sustained contacts with it off against 169 with
/// it on. That is an engagement the snap has no part in, and it buries the one
/// the test measures.
///
/// Of seven further scenes measured, `dou1scn1` and `dom1scn1` still weld under
/// the snap (0 against 54, and 9 against 44) and neither welded actor enters the
/// unstick, so no scene reproduces both halves. The weld is the half that is
/// about the snap, and it moved here; whether a welded actor is freed is left
/// unasserted until a scene reproduces it again.
///
/// **It moved again on 2026-09-18, to `dom1scn1`.** `dou1scn1`'s weld belonged
/// to a group leader told to follow its own leader, which drove at itself; once
/// `0x1000AF67`'s rewrite made such a leader idle, that scene held no sustained
/// contact with the snap on or off. `dom1scn1` measures 4 against 44.
///
/// **And again on 2026-09-23, to `sol1scn1`.** Once a follower's sighting
/// forwarded the enemy it saw rather than handle 0, groups began peeling off to
/// engage, and `dom1scn1`'s welded actor was no longer against its wall: 94
/// sustained contacts with the snap off against 3 with it on. A census of all
/// 108 scenes found four that still weld clearly under the snap: `sol1scn1`
/// (20 against 37,440), `big1scn1` (87 against 4,767), `sur1scn1` (1,798
/// against 12,313) and `sig4scn1` (0 against 104). `sol1scn1` has the widest
/// margin by three orders of magnitude, so it is the least likely to need
/// moving on the next AI change.
///
/// **Why it welds, and why it stays off (2026-09-24, ADR 0040).** The weld is
/// not a missing unstick. The original stepped the physical update six to
/// twelve ticks a frame, where a drive's first gain from rest clears the
/// sixteenth; this project steps it one, where it never does. The captures
/// show the original runs the snap. This test stays as the record that the
/// literal rule welds at this step size, which is why it is not applied.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn the_snap_still_welds() {
    let bytes = archive();
    let loose = run(&bytes, "sol1scn1");
    let snapped = run_with_snap(&bytes, "sol1scn1", true);
    println!(
        "sustained contacts: snap off {}  snap on {}",
        loose.sustained, snapped.sustained
    );
    println!(
        "manoeuvre 10 entered: snap off {:?}  snap on {:?}",
        loose.arm_entries.get(&UNSTICK),
        snapped.arm_entries.get(&UNSTICK)
    );
    let welded = most_welded(&snapped);
    println!(
        "the welded actor is {welded}: {} sustained ticks, {} unsticks, travelled {:.0}",
        snapped.sustained_by_actor[welded],
        snapped.unsticks_by_actor[welded],
        snapped.travelled_by_actor[welded]
    );
    println!("  sustained by actor {:?}", snapped.sustained_by_actor);
    println!("  unsticks  by actor {:?}", snapped.unsticks_by_actor);
    println!(
        "  travelled by actor {:?}",
        snapped
            .travelled_by_actor
            .iter()
            .map(|d| *d as i32)
            .collect::<Vec<_>>()
    );
    println!(
        "furthest travelled: snap off {:.0}  snap on {:.0}",
        loose.travelled, snapped.travelled
    );
    assert!(
        snapped.sustained > loose.sustained * 4,
        "the weld is what this test reproduces, and it is not reproducing: \
         snap on {} against snap off {}",
        snapped.sustained,
        loose.sustained
    );
    // And the scene is still a mission with the snap on, so the weld is one
    // actor held rather than the whole lance never starting.
    assert!(
        snapped.travelled > 1_000.0,
        "nothing moved with the snap on, so this measures a dead mission"
    );
}
