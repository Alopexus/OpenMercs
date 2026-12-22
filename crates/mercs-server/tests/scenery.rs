//! **The world's scenery on the wire** (ADR 0142, the gaps brief's item
//! 14): a static destroyed on the server falls on the client's copy of the
//! match, and moving scenery stands where the server carries it.
//!
//! The client's copy is assembled as the server's match is and never
//! stepped; it is told what the server's [`WorldView`] reads
//! (`destroyed_statics`, `scenery_poses`) and presents it
//! (`MissionRuntime::present_destroyed_static`, `present_path_task`), as
//! `net_play::present` does. Each test holds the copy to the server's
//! truth, with a copy told nothing as its control.
//!
//! Archive tests: `MERCS_PRJ` names the archive.
//!
//! ```text
//! cargo test --release -p mercs-server --test scenery -- --ignored --test-threads=1 --nocapture
//! ```

// A test may measure by the system's own functions; the crates may not (ADR 0317).
#![allow(clippy::disallowed_methods)]

use mercs_app::input::ActionState;
use mercs_campaign::ruleset::Ruleset;
use mercs_net::msg::{ServerReliable, Snapshot};
use mercs_server::world_view::WorldView;
use mercs_session::Session;
use mercs_sim::mission_runtime::MissionRuntime;
use mercs_sim::sensors::ContactFlags;

fn archive() -> Vec<u8> {
    let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ names the archive");
    std::fs::read(path).expect("the archive")
}

/// `scene`'s match with two pilots: the server's, or a client's copy.
fn assemble(bytes: &[u8], scene: &str) -> Option<Session> {
    let settings = mercs_server::match_settings(bytes, scene, "cat00std", Ruleset::ENHANCED)?;
    Some(mercs_session::net_game::assemble_pilots(bytes, &settings, 2)?.session)
}

/// The statics marked destroyed, by slot.
fn destroyed(runtime: &MissionRuntime) -> Vec<usize> {
    (0..runtime.world.statics.len())
        .filter(|&slot| {
            runtime
                .world
                .statics
                .get(slot as i32)
                .is_some_and(|o| o.flags.contains(ContactFlags::DESTRUCTION_B))
        })
        .collect()
}

/// **A static the server destroyed falls on the copy**, with what its fall
/// took: on bet1scn1, every other piece a static stands behind is
/// destroyed on the server (some with more pieces than the one named); the copy told
/// the pieces the server names over the wire holds the same pieces removed
/// and the same statics destroyed, and the control, told nothing, none.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn a_static_destroyed_on_the_server_falls_on_the_copy() {
    let bytes = archive();
    let mut server = assemble(&bytes, "bet1scn1").expect("bet1scn1");
    let mut copy = assemble(&bytes, "bet1scn1").expect("bet1scn1");
    let control = assemble(&bytes, "bet1scn1").expect("bet1scn1");
    let mut world = WorldView::new();
    let idle = vec![ActionState::default(); 2];
    for _ in 0..30 {
        world.step(&mut server, &idle);
    }
    assert!(
        world.destroyed_statics(&server).is_empty(),
        "nothing fallen yet"
    );
    let pieces: Vec<usize> = (0..server.runtime.scenery_statics.len())
        .filter(|&i| server.runtime.scenery_statics[i].is_some())
        .collect();
    println!(
        "bet1scn1: {} scenery pieces, {} with a static, {} statics",
        server.runtime.scenery.len(),
        pieces.len(),
        server.runtime.world.statics.len()
    );
    let mut felled = 0;
    let mut told = Vec::new();
    for &index in pieces.iter().step_by(2) {
        if server.runtime.destroy_static_for_review(index) {
            felled += 1;
        }
        world.step(&mut server, &idle);
        let fresh = world.destroyed_statics(&server);
        // Through the wire's codec, as the host sends it.
        let message = ServerReliable::Scenery(fresh.clone()).encode();
        let Ok(ServerReliable::Scenery(heard)) = ServerReliable::decode(&message) else {
            panic!("the message decodes");
        };
        told.extend_from_slice(&heard);
        for piece in heard {
            copy.runtime.present_destroyed_static(piece as usize);
        }
    }
    let on_server = destroyed(&server.runtime);
    println!(
        "felled {felled}; the server names {} pieces, {} statics destroyed, {} pieces removed",
        told.len(),
        on_server.len(),
        server.runtime.scenery_removed.len()
    );
    assert!(felled > 3, "statics felled: {felled}");
    assert_eq!(told.len(), felled, "each felled piece named once");
    assert_eq!(
        world.all_destroyed(),
        &told[..],
        "a joiner is told them all"
    );
    assert!(
        server.runtime.scenery_removed.len() > told.len(),
        "pieces fell with the ones named: {} against {}",
        server.runtime.scenery_removed.len(),
        told.len()
    );
    assert_eq!(
        destroyed(&copy.runtime),
        on_server,
        "the copy's destroyed statics"
    );
    assert_eq!(
        copy.runtime.scenery_removed, server.runtime.scenery_removed,
        "the copy's removed pieces"
    );
    assert!(destroyed(&control.runtime).is_empty(), "the control's");
    assert!(control.runtime.scenery_removed.is_empty(), "the control's");
}

/// **Moving scenery stands where the server carries it**: on each scene
/// below with path tasks, the server steps 20 s, and a snapshot's poses
/// (`scenery_poses`, every sixth tick, through the snapshot's codec) are
/// presented on the copy; at the end every task the server has moved
/// stands on the copy as on the server, its statics with it, and the
/// control's stands where the assembly left it.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn moving_scenery_stands_where_the_server_carries_it() {
    let bytes = archive();
    let mut flown = 0;
    for scene in ["bet1scn1", "buz1scn1", "spa2scn1", "bet2scn1", "spa1scn1"] {
        let Some(mut server) = assemble(&bytes, scene) else {
            println!("{scene}: does not seat two pilots");
            continue;
        };
        let tasks = server.runtime.path_tasks.len();
        println!("{scene}: {tasks} path tasks");
        if tasks == 0 {
            continue;
        }
        let mut copy = assemble(&bytes, scene).expect("the copy");
        let control = assemble(&bytes, scene).expect("the control");
        let mut world = WorldView::new();
        let idle = vec![ActionState::default(); 2];
        let mut sender = mercs_net::delta::DeltaSender::new(32);
        let mut receiver = mercs_net::delta::DeltaReceiver::new(32);
        let mut most = 0;
        // The last tick's snapshot is the one the copy is held to.
        let ticks = 20 * 182_u32;
        for tick in 1..=ticks {
            world.step(&mut server, &idle);
            if tick % 6 != 0 && tick != ticks {
                continue;
            }
            let snapshot = Snapshot {
                seq: tick / 6,
                tick,
                scenery: world.scenery_poses(&server),
                ..Default::default()
            };
            most = most.max(snapshot.scenery.len());
            let bytes = snapshot.encode(&mut sender);
            sender.acknowledge(snapshot.seq);
            let heard = Snapshot::decode(&bytes, &mut receiver).expect("the snapshot decodes");
            for pose in heard.scenery {
                let carried = mercs_sim::path_motion::Rigid {
                    rows: pose.rows.map(|row| row.map(f64::from)),
                };
                assert!(copy.runtime.present_path_task(
                    usize::from(pose.task),
                    carried,
                    pose.unposed
                ));
            }
        }
        let identity = mercs_sim::path_motion::Rigid::IDENTITY;
        let mut moved = 0;
        for (i, task) in server.runtime.path_tasks.iter().enumerate() {
            if task.carried == identity {
                continue;
            }
            moved += 1;
            let on_copy = &copy.runtime.path_tasks[i];
            for (a, b) in task.carried.rows.iter().zip(&on_copy.carried.rows) {
                for (x, y) in a.iter().zip(b) {
                    assert!(
                        (x - y).abs() <= x.abs().max(1.0) * 1.0e-6,
                        "{scene}: task {i}: {:?} against {:?}",
                        task.carried,
                        on_copy.carried
                    );
                }
            }
            for moving in &task.statics {
                let at = server.runtime.world.position(moving.handle);
                let there = copy.runtime.world.position(moving.handle);
                assert_eq!(at.is_some(), there.is_some());
                if let (Some(at), Some(there)) = (at, there) {
                    let off = ((at.x - there.x).powi(2)
                        + (at.y - there.y).powi(2)
                        + (at.z - there.z).powi(2))
                    .sqrt();
                    assert!(
                        off < 1.0,
                        "{scene}: task {i}'s static {:?} {off} off",
                        moving.handle
                    );
                }
            }
            assert_eq!(
                control.runtime.path_tasks[i].carried, identity,
                "{scene}: the control's task {i} stands"
            );
        }
        println!("{scene}: {moved} of {tasks} tasks moved; a snapshot named {most} at most");
        if moved > 0 {
            flown += 1;
        }
    }
    assert!(flown > 0, "a scene with moving scenery");
}
