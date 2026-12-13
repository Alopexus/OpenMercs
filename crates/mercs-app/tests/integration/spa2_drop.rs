//! **spa2's drop, finished, and its fighters on the map's gravity** (wave 5,
//! G9; `mercs_sim::spa2_repairs`, `mercs_sim::actor_gravity`, `RULE`
//! version 43, a placeholder).
//!
//! ```text
//! MERCS_PRJ=".../MW2.PRJ" cargo test -p mercs-app --release --test integration spa2_drop:: -- --ignored --nocapture
//! ```
//!
//! `spa2scn1` flown with the player standing at his spawn:
//! - **corrected**: each Merc Mech is caged until its cage rises, falls
//!   about 1,080 ticks at spa2's 0.3 g, and on the tick it lands loses
//!   `0x0800` and nothing else, so the player's validators take it; the
//!   carrier climbs away level and never faster than its cruise (39.7 units
//!   a tick); the two fighters fly at 21.98 units a tick and are attacking
//!   by tick 36,000;
//! - **before** (the compiled 1.0, the rules before): the Mechs land in
//!   about 590 ticks and stay hidden, the carrier climbs at 80 degrees and
//!   305 units a tick, and the fighters, at 6.59, are not attacking by
//!   tick 40,000.

use crate::common::{archive, stand_ins};
use mercs_app::geometry::measure_actors;
use mercs_app::world;
use mercs_assets::mission_runtime as assembly;
use mercs_sim::actor_gravity::ActorGravity;
use mercs_sim::ai::AiState;
use mercs_sim::mech::MechInput;
use mercs_sim::path_motion::PathRepairs;
use mercs_sim::sensors::{ContactFlags, ContactOptions};
use mercs_sim::spa2_repairs::Spa2Repairs;
use mercs_sim::weapons::WeaponClass;

/// spa2's `VIEW` far, the distance the client hands the fly-on.
const VIEW_FAR: f32 = 200_000.0;

/// The ticks each cage's rise begins ("enter1" to "enter3").
const RISES: [i32; 3] = [2_730, 4_550, 6_734];

/// The carrier's last hold ends here and its departure begins.
const DEPARTS: i32 = 7_826;

pub(crate) fn catalog(class: u32) -> Option<WeaponClass> {
    mercs_sim::weapon_catalog::class(class)
}

/// What one flight of spa2 showed.
#[derive(Debug, Default)]
struct Seen {
    /// Per Merc Mech: the last tick it was caged, the tick it landed
    /// (supported a band below its plate), the tick its `0x0800` went, and
    /// whether the player's validators took it before and after.
    caged_until: [Option<i32>; 3],
    landed: [Option<i32>; 3],
    shown: [Option<i32>; 3],
    taken_before: [bool; 3],
    taken_after: [bool; 3],
    /// Its contact flags at the end.
    flags_after: [u16; 3],
    /// The carrier's greatest pitch, in degrees off level, and its greatest
    /// speed, in units a tick, from 300 ticks into its departure.
    carrier_pitch: f32,
    carrier_speed: f64,
    /// Each fighter's first tick in the attack state, and its top speed.
    attacking: [Option<i32>; 2],
    fighter_speed: f32,
}

fn fly(bytes: &[u8], gravity: ActorGravity, repairs: Spa2Repairs, ticks: i32) -> Seen {
    let resources = assembly::bwd_resources(bytes);
    let closure = assembly::closure_of(&resources, "spa2scn1");
    let groups = mercs_assets::groups::assemble(&closure, |_| None);
    let (mut runtime, report) = assembly::assemble(bytes, &closure, &groups, &catalog, stand_ins())
        .expect("spa2scn1 assembles");
    measure_actors(bytes, &mut runtime, &report);
    let scene_world = world::assemble(bytes, &closure);
    scene_world.install(&mut runtime, &report.statics);
    runtime.path_fly_on = Some(VIEW_FAR);
    runtime.actor_gravity = gravity;
    runtime.spa2_repairs = repairs;
    let carrier = scene_world
        .path_tasks
        .iter()
        .position(|t| t.resource == "SPA2ARE3" && t.key == 2)
        .expect("the carrier has a path task");
    assert!(runtime.path_tasks[carrier].leaves_at_cruise);
    let mut seen = Seen::default();
    let input = MechInput::default();
    let start = runtime.tick;
    let mut last_at: Option<[f64; 3]> = None;
    while runtime.tick - start < ticks {
        runtime.step(&input);
        let tick = runtime.tick - start;
        for slot in 0..3 {
            let actor = &runtime.ai[slot];
            let index = actor.actor_index;
            let handle = runtime.actor_handles[index].expect("a handle");
            if runtime.cage_drops.caged(index) {
                seen.caged_until[slot] = Some(tick);
            }
            if seen.landed[slot].is_none()
                && seen.caged_until[slot].is_some_and(|caged| tick > caged + 50)
                && actor.mech.supported
                && actor.mech.position.y < 204_000.0
            {
                seen.landed[slot] = Some(tick);
            }
            let flags = runtime.world.flags(handle).expect("flags");
            if seen.shown[slot].is_none() && !flags.intersects(ContactFlags(0x0800)) {
                seen.shown[slot] = Some(tick);
            }
            let taken = runtime.player_accepts(0, handle, ContactOptions::ACTORS);
            if seen.landed[slot].is_none() && seen.caged_until[slot].is_some() {
                seen.taken_before[slot] |= taken;
            }
            if seen.landed[slot].is_some_and(|landed| tick == landed + 10) {
                seen.taken_after[slot] = taken;
            }
            seen.flags_after[slot] = flags.0;
        }
        // Where the carrier stands, from its pose (the carried origin also
        // swings with every turn, a long way from the world's origin).
        let task = &runtime.path_tasks[carrier];
        let pose = task.motion.pose().expect("the carrier is posed");
        let at = task.world_point(pose.position, PathRepairs::Corrected);
        if tick > DEPARTS + 300 && tick < DEPARTS + 12_000 {
            let off = pose.angles[0].rem_euclid(360.0);
            seen.carrier_pitch = seen.carrier_pitch.max(off.min(360.0 - off));
            if let Some(last) = last_at {
                let step = (0..3)
                    .map(|axis| (at[axis] - last[axis]).powi(2))
                    .sum::<f64>()
                    .sqrt();
                seen.carrier_speed = seen.carrier_speed.max(step);
            }
        }
        last_at = Some(at);
        for (n, slot) in [3usize, 4].into_iter().enumerate() {
            let actor = &runtime.ai[slot];
            if seen.attacking[n].is_none() && actor.rules.state == AiState::Attack as i16 {
                seen.attacking[n] = Some(tick);
            }
            let speed = actor
                .mech
                .motion_x
                .velocity
                .hypot(actor.mech.motion_z.velocity);
            seen.fighter_speed = seen.fighter_speed.max(speed);
        }
    }
    println!("spa2 drop, {gravity:?} and {repairs:?}: {seen:?}");
    seen
}

#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn spa2_s_mechs_show_once_they_land_its_carrier_leaves_level_and_its_fighters_arrive() {
    let bytes = archive();

    let corrected = fly(&bytes, ActorGravity::Map, Spa2Repairs::Corrected, 36_000);
    for (slot, rise) in RISES.into_iter().enumerate() {
        let caged = corrected.caged_until[slot].expect("each Mech starts caged");
        assert!(
            (rise..rise + 60).contains(&caged),
            "Mech {slot} caged until its cage rises: {caged}"
        );
        let landed = corrected.landed[slot].expect("each Mech lands");
        assert!(
            (1_000..1_200).contains(&(landed - caged)),
            "Mech {slot} falls at spa2's gravity: {}",
            landed - caged
        );
        let shown = corrected.shown[slot].expect("each Mech is shown");
        assert!(
            (landed - 2..=landed).contains(&shown),
            "Mech {slot} shown as it lands: {shown} against {landed}"
        );
        assert!(
            !corrected.taken_before[slot],
            "Mech {slot} hidden in the air"
        );
        assert!(corrected.taken_after[slot], "Mech {slot} taken once landed");
        assert_eq!(
            corrected.flags_after[slot] & 0x0C00,
            0x0400,
            "Mech {slot}: 0x0800 cleared, 0x0400 kept"
        );
    }
    assert!(
        corrected.carrier_pitch < 1.0,
        "the carrier climbs away level: {}",
        corrected.carrier_pitch
    );
    assert!(
        corrected.carrier_speed < 40.0,
        "the carrier leaves at its cruise: {}",
        corrected.carrier_speed
    );
    assert!(
        (corrected.fighter_speed - 21.98).abs() < 0.05,
        "the fighters fly at the map's speed: {}",
        corrected.fighter_speed
    );
    for (n, attacking) in corrected.attacking.iter().enumerate() {
        assert!(
            attacking.is_some_and(|tick| tick < 36_000),
            "fighter {n} attacking by tick 36,000: {attacking:?}"
        );
    }

    let before = fly(&bytes, ActorGravity::Standard, Spa2Repairs::Before, 40_000);
    for slot in 0..3 {
        assert_eq!(before.shown[slot], None, "before, Mech {slot} stays hidden");
        let fall = before.landed[slot].expect("lands") - before.caged_until[slot].expect("caged");
        assert!((550..650).contains(&fall), "before, a fall at 1 g: {fall}");
    }
    assert!(
        before.carrier_pitch > 75.0,
        "before, the carrier on its tail: {}",
        before.carrier_pitch
    );
    assert!(
        before.carrier_speed > 300.0,
        "before, the carrier's authored speed: {}",
        before.carrier_speed
    );
    assert!(
        (before.fighter_speed - 6.59).abs() < 0.05,
        "before, the fighters on 1.0: {}",
        before.fighter_speed
    );
    assert_eq!(before.attacking, [None, None], "before, not attacking yet");
}
