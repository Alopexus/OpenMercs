//! **Census of the fly-on's frame fix** (wave 5, G8): every one-shot path
//! task in every mission scene, its end measured as this project's fly-on
//! measured it before `RULE` version 38 (the authored point, z not negated)
//! and as it does now (the runtime frame), and which decisions move.
//!
//! ```text
//! MERCS_PRJ=".../MW2.PRJ" cargo test -p mercs-app --release --test integration fly_on_census:: -- --ignored --nocapture
//! ```
//!
//! Two decisions depend on the frame: whether the end **qualifies** (at
//! least 20 m over the ground under it, its last segment moving and not
//! descending, `mercs_sim::path_motion::flies_on`), which asks the ground
//! under the end; and whether the end has **stopped beyond** the `VIEW` far
//! from the player, which this census asks from the player's spawn. The
//! second depends on where the player walks; the spawn is one sample.
//! spa2's JumpShip must qualify under both and stand inside the far from the
//! spawn only under the fix.

use crate::common::{archive, stand_ins};
use mercs_app::world;
use mercs_assets::mission_runtime as assembly;
use mercs_sim::path_motion::{PathMode, flies_on};

fn catalog(class: u32) -> Option<mercs_sim::weapons::WeaponClass> {
    mercs_sim::weapon_catalog::class(class)
}

#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn every_one_shot_s_fly_on_before_and_after_the_frame_fix() {
    let bytes = archive();
    let resources = assembly::bwd_resources(&bytes);
    let scenes = assembly::mission_scenes(&resources);
    let mut one_shots = 0usize;
    let mut qualify = [0usize; 2];
    let mut moved = Vec::new();
    let mut jumpship = None;
    for scene in &scenes {
        let closure = assembly::closure_of(&resources, scene);
        let built = world::assemble(&bytes, &closure);
        if built.path_tasks.is_empty() {
            continue;
        }
        let far = closure
            .iter()
            .find_map(|(_, resource)| mercs_formats::bwd::parse_view(resource))
            .unwrap_or(mercs_formats::bwd::ViewRecord::STATIC)
            .far as f64;
        // The player where the mission puts him, in the runtime frame.
        let groups = mercs_assets::groups::assemble(&closure, |_| None);
        let player = assembly::assemble(&bytes, &closure, &groups, &catalog, stand_ins()).map(
            |(runtime, _)| {
                let p = runtime.pilots[0].mech.position;
                [f64::from(p.x), f64::from(p.y), f64::from(p.z)]
            },
        );
        for task in &built.path_tasks {
            if task.mode != PathMode::OneShot || task.points.len() < 2 {
                continue;
            }
            one_shots += 1;
            let count = task.points.len();
            let (from, to) = (task.points[count - 2], task.points[count - 1]);
            let ticks = f64::from(from.duration.max(1));
            let mut decided = [(false, false, 0.0f64); 2];
            for (frame, sign) in [1.0f64, -1.0].into_iter().enumerate() {
                let world = |p: [f32; 3]| {
                    task.space
                        .apply([f64::from(p[0]), f64::from(p[1]), sign * f64::from(p[2])])
                };
                let (a, b) = (world(from.position), world(to.position));
                let velocity = [0, 1, 2].map(|axis| (b[axis] - a[axis]) / ticks);
                let ground = f64::from(built.support.height_below(
                    b[0] as f32,
                    b[2] as f32,
                    b[1] as f32,
                ));
                let qualifies = flies_on(b, velocity, ground);
                let distance = player.map_or(f64::NAN, |p: [f64; 3]| {
                    (0..3)
                        .map(|axis| (b[axis] - p[axis]).powi(2))
                        .sum::<f64>()
                        .sqrt()
                });
                qualify[frame] += usize::from(qualifies);
                decided[frame] = (qualifies, distance > far, distance);
            }
            let [old, new] = decided;
            println!(
                "fly-on: {scene}: {}#{} ends at {:?}: before qualifies {} beyond {} ({:.0}); \
                 fixed qualifies {} beyond {} ({:.0}); far {far:.0}",
                task.resource, task.key, to.position, old.0, old.1, old.2, new.0, new.1, new.2
            );
            if (old.0 && old.1) != (new.0 && new.1) || old.0 != new.0 {
                moved.push(format!("{scene} {}#{}", task.resource, task.key));
            }
            if scene == "spa2scn1" && task.resource == "SPA2ARE5" && task.key == 0 {
                jumpship = Some((old, new, far));
            }
        }
    }
    println!(
        "fly-on: {one_shots} one-shots; qualify before {} fixed {}; decisions moved at the spawn: {moved:?}",
        qualify[0], qualify[1]
    );
    let (old, new, far) = jumpship.expect("spa2's JumpShip is a one-shot");
    assert!(old.0 && new.0, "the JumpShip ends in flight either way");
    assert!(new.2 < far, "fixed, it stands inside the far: {}", new.2);
}
