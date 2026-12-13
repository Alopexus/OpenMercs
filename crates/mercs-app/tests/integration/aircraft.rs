//! **Classes 2 and 8 fly, fight and hold the heights the original gives them.**
//!
//! ```text
//! MERCS_PRJ=".../MW2.PRJ" cargo test -p mercs-app --release --test integration aircraft:: -- --ignored --nocapture
//! ```
//!
//! `buz1scn1` authors four class 2 `aircrftq` fighters whose `MGEO` field 0
//! is 195,000, nine thousand units over a player standing on a plateau at
//! 185,904 (both lowered by 175,904 since W12, `mercs_app::buz1_mesa`); `out2scn1` authors four class 8 `aircrftc` fighters, two of which
//! wake at the start. See `docs/behavior/non-mech-movement-classes.md`,
//! *Height*.

use crate::common::{archive, stand_ins};
use mercs_app::geometry::measure_actors;
use mercs_app::world;
use mercs_assets::mission_runtime as assembly;
use mercs_sim::mech::MechInput;
use mercs_sim::mission_runtime::{MissionRuntime, StandIns};
use mercs_sim::movement::power;

fn mission(bytes: &[u8], scene: &str) -> MissionRuntime {
    mission_under(bytes, scene, stand_ins())
}

fn mission_under(bytes: &[u8], scene: &str, stand_ins: StandIns) -> MissionRuntime {
    let resources = assembly::bwd_resources(bytes);
    let closure = assembly::closure_of(&resources, scene);
    let groups = mercs_assets::groups::assemble(&closure, |_| None);
    let catalog = |class: u32| mercs_sim::weapon_catalog::class(class);
    let (mut runtime, report) = assembly::assemble(bytes, &closure, &groups, &catalog, stand_ins)
        .unwrap_or_else(|| panic!("{scene} assembles"));
    measure_actors(bytes, &mut runtime, &report);
    world::assemble(bytes, &closure).install(&mut runtime, &report.statics);
    runtime
}

fn of_class(runtime: &MissionRuntime, class: i32) -> Vec<usize> {
    (0..runtime.ai.len())
        .filter(|index| runtime.ai[*index].mech.spec.actor_class == class)
        .collect()
}

#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn class_2_fighters_fly_at_field_0_and_attack() {
    let bytes = archive();
    let mut runtime = mission(&bytes, "buz1scn1");
    let fighters = of_class(&runtime, 2);
    assert_eq!(fighters.len(), 4);
    // `AIRCRFTQ` authors its root 268 above its frame. **Field 0 less
    // `buz1_mesa::DROP`** since W12 lowered buz1's mesa and everything over
    // it (the owner's departure, both presets): 88 m over the top as before.
    let field_0 = 195_000.0 - mercs_app::buz1_mesa::DROP as f32;
    for f in &fighters {
        assert_eq!(runtime.ai[*f].mech.spec.rest_height, field_0 - 268.0);
    }
    let posts: Vec<_> = fighters
        .iter()
        .map(|f| runtime.ai[*f].mech.position)
        .collect();
    let (mut shots, mut farthest) = (0, 0.0f32);
    // **Long enough for the strafing to finish the player, with room.** The
    // kill came at tick 15,536 of a 16,000-tick window until the AI's missile
    // lock was recovered (`0x10005C42`); with it the fighters' guided
    // launchers (two each, pilot record 4 at 60%) home their missiles from
    // the first lock at 9,467, take a little more armour off (90 against 84)
    // spread over other sections, and the kill comes at 16,112. The window
    // was the margin, not the claim.
    for _ in 0..20_000 {
        runtime.step(&MechInput::default());
        for (f, post) in fighters.iter().zip(&posts) {
            let mech = &runtime.ai[*f].mech;
            assert_eq!(
                mech.position.y,
                field_0 - 268.0,
                "fighter {f} left its height"
            );
            shots += mech.last_shots.len();
            let (dx, dz) = (mech.position.x - post.x, mech.position.z - post.z);
            farthest = farthest.max((dx * dx + dz * dz).sqrt());
        }
    }
    assert!(farthest > 50_000.0, "no fighter flew: {farthest}");
    assert!(shots > 0, "no fighter fired");
    assert!(
        runtime.pilots[0].mech.destroyed,
        "the standing player outlived the strafing"
    );
}

#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn class_8_fighters_hold_their_throttled_height_and_attack() {
    let bytes = archive();
    let mut runtime = mission(&bytes, "out2scn1");
    let fighters = of_class(&runtime, 8);
    assert_eq!(fighters.len(), 4);
    let mut shots = 0;
    for _ in 0..8_000 {
        runtime.step(&MechInput::default());
        shots += fighters
            .iter()
            .map(|f| runtime.ai[*f].mech.last_shots.len())
            .sum::<usize>();
    }
    let flying: Vec<usize> = fighters
        .iter()
        .copied()
        .filter(|f| runtime.ai[*f].mech.power.state == power::RUNNING)
        .collect();
    assert!(!flying.is_empty(), "no fighter woke");
    for f in &fighters {
        let mech = &runtime.ai[*f].mech;
        // **Level, between half its field 0 and all of it over the ground.**
        // Every update the snap puts the origin field 0 over the support and
        // the controller takes `throttle × field_0 / 2` off it, no more than
        // 300 at a time, so a fighter at full throttle cruises at half the
        // height of an idle one. `AIRCRFTC` authors field 0 as 10,000 and its
        // root at 268.
        let origin = mech.position.y + 268.0;
        let support = runtime
            .support
            .height_at(mech.position.x, mech.position.z, origin);
        let origin = origin - support;
        assert!(
            (5_000.0 - 1.0..=10_000.0 + 1.0).contains(&origin),
            "fighter {f}'s origin is {origin} over its support"
        );
        assert_eq!(mech.pitch_degrees, 0.0, "fighter {f} is still climbing");
    }
    assert!(shots > 0, "no fighter fired");
}

/// **A flying DropShip crushes a Mech it flies over, and under ADR 0041 it
/// gives way instead.**
///
/// `wol1scn1`'s group 4 is a `DROPZ`, class 8 with a 3,200 radius, which wakes
/// near tick 21,900 and, with nobody to fight, flies to a post near
/// (-63,926, -119,437) and waits there at half its 7,500 field 0. The player is
/// stood on that post before it arrives. In the original's sphere test the
/// ship's sphere reaches the ground: the player is pushed into it and struck,
/// as the owner and a lancemate were twice on `Wol1Cam1` (2026-09-25). Under
/// the rule the player is neither, and the control is that the ship still met
/// him: it is the ship's own sweep that resolves the pair, pushing it clear.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn a_flying_dropship_strikes_a_mech_below_it_only_without_the_flyer_rule() {
    let bytes = archive();
    let under = |rule: bool| {
        let mut runtime = mission_under(
            &bytes,
            "wol1scn1",
            StandIns {
                flyers_give_way: rule,
                ..stand_ins()
            },
        );
        let ships = of_class(&runtime, 8);
        assert_eq!(ships.len(), 1, "wol1scn1 authors one flying DropShip");
        let ship = ships[0];
        assert!(
            runtime.ai[ship].mech.flies(),
            "the DropShip rests above its support"
        );
        assert!(
            !runtime.pilots[0].mech.flies(),
            "the player's Mech does not fly"
        );
        let player = runtime.pilots[0].actor_index.expect("a player actor");
        let (mut struck, mut deepest, mut met) = (0.0f32, 0.0f32, 0);
        while runtime.tick < 30_000 {
            if runtime.tick == 23_500 {
                runtime.pilots[0].mech.position.x = -63_926.0;
                runtime.pilots[0].mech.position.z = -119_437.0;
            }
            let report = runtime.step(&MechInput::default());
            if runtime.tick <= 23_500 {
                continue;
            }
            struck += report.collision_damage;
            deepest = deepest.min(runtime.pilots[0].mech.position.y);
            met += usize::from(runtime.ai[ship].collision.partner == Some(player));
        }
        println!("rule {rule}: struck {struck:.2}, deepest {deepest:.0}, met on {met} ticks");
        (struck, deepest, met)
    };
    let (struck, deepest, met) = under(false);
    assert!(met > 0, "the DropShip never reached the player");
    assert!(struck > 0.0, "the original's contact struck nothing");
    assert!(
        deepest < -50.0,
        "the original's contact pressed him only to {deepest}"
    );
    let (struck, deepest, met) = under(true);
    assert!(
        met > 0,
        "under the rule the DropShip no longer came to the player"
    );
    assert_eq!(struck, 0.0, "under the rule the contact still struck him");
    assert!(deepest > -1.0, "under the rule he was pressed to {deepest}");
}
