//! The scripted nuke, on the five shipped scenes that author objective kind
//! `0x1000`. What each scene binds to its records, and whether a run from
//! the spawn with the player standing still ever brings one live — which is
//! the scene's scripting to decide, so it is reported rather than asserted.

use crate::common::archive;
use mercs_app::geometry::measure_actors;
use mercs_app::world;
use mercs_assets::mission_runtime as assembly;
use mercs_sim::mech::MechInput;
use mercs_sim::mission::kind;
use mercs_sim::mission_runtime::StandIns;
use mercs_sim::weapons::WeaponClass;

/// The corpus scan in `mercs-assets/tests/integration/corpus_mission.rs` prints these:
/// eight records across five resources.
const SCENES: [&str; 5] = ["lut1scn1", "med1scn1", "sig2scn1", "spa3scn1", "wol1scn1"];

/// Long enough for a lance to close and trade: about 220 seconds at 182 Hz.
const TICKS: u32 = 40_000;

fn catalog(class: u32) -> Option<WeaponClass> {
    mercs_sim::weapon_catalog::class(class)
}

fn stand_ins() -> StandIns {
    StandIns {
        place_player_at_spawn: false,
        ..crate::common::stand_ins()
    }
}

#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn the_five_scenes_that_author_the_kind_bind_it_and_fire_it_when_the_record_goes_live() {
    let bytes = archive();
    let resources = assembly::bwd_resources(&bytes);
    let mut records = 0;
    let mut fired_anywhere = 0;
    for scene in SCENES {
        let closure = assembly::closure_of(&resources, scene);
        assert!(!closure.is_empty(), "{scene} resolved to nothing");
        let groups = mercs_assets::groups::assemble(&closure, |_| None);
        let (mut runtime, report) =
            assembly::assemble(&bytes, &closure, &groups, &catalog, stand_ins())
                .expect("the scene should assemble into a runnable mission");
        measure_actors(&bytes, &mut runtime, &report);
        let scene_world = world::assemble(&bytes, &closure);
        scene_world.install(&mut runtime, &report.statics);

        // The records, with what each binds and how many actors the group
        // fields — the actor the blast is placed on is one of them.
        let mut authored: Vec<String> = Vec::new();
        for (star, spec) in runtime.mission.spec.stars.iter().enumerate() {
            for (record, objective) in spec.objectives.iter().enumerate() {
                if objective.kind_mask & kind::ACTOR_POSITION_EFFECT == 0 {
                    continue;
                }
                let bound = runtime
                    .bound
                    .get(star)
                    .and_then(|s| s.get(record))
                    .map_or(0, |b| b.handles().len());
                let members = runtime
                    .ai
                    .iter()
                    .filter(|actor| i32::from(actor.group) == spec.group_index)
                    .count();
                authored.push(format!(
                    "star {star} (group {}) record {record}: kind {:#x}, {bound} bound, {members} actors, {:?} dependencies",
                    spec.group_index,
                    objective.kind_mask,
                    objective.dependencies.len()
                ));
            }
        }
        assert!(!authored.is_empty(), "{scene} should author the kind");
        records += authored.len();
        println!("{scene}: {} kind-0x1000 records", authored.len());
        for line in &authored {
            println!("  {line}");
        }

        let mut fired = 0;
        let mut fired_at = None;
        for tick in 0..TICKS {
            let step = runtime.step(&MechInput::default());
            fired += step.nukes_fired;
            if fired > 0 && fired_at.is_none() {
                fired_at = Some(tick);
            }
            if fired_at.is_some_and(|at| tick > at + 200) {
                break;
            }
        }
        println!(
            "  {fired} nukes fired, the first at tick {fired_at:?}; {} sweeping, effect 22 live: {}, player destroyed: {}",
            runtime.scripted_nukes.len(),
            runtime.effects.live().any(|effect| effect.index == 22),
            runtime.pilots[0].mech.destroyed
        );
        fired_anywhere += fired;
    }
    assert_eq!(records, 8, "the corpus authors eight kind-0x1000 records");
    println!("{fired_anywhere} nukes fired across the five scenes, the player standing still");
}
