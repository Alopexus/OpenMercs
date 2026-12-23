//! **What the Enhanced HUD says of a thing to identify, before and after it is
//! scanned** (ADR 0250), over the archive's own scenes.
//!
//! ```text
//! MERCS_PRJ=".../MW2.PRJ" cargo test -p mercs-app --release --test integration identify_marks:: -- --ignored --nocapture
//! ```

use crate::common::{archive, stand_ins};
use crate::helicopters::{Flight, flight};
use mercs_app::hud::{HudSources, state_from_runtime};
use mercs_app::identify::{Finding, SORTED, finding};
use mercs_assets::mission_runtime as assembly;
use mercs_formats::mtbl::MissionTable;
use mercs_render::hud::HudState;
use mercs_sim::ai::{TargetFamily, TargetHandle};
use mercs_sim::mech::MechInput;
use mercs_sim::mission::kind;
use mercs_sim::sensors::ContactFlags;
use mercs_sim::unbound_targets::{self, BindingCorrections};

struct Scene {
    name: &'static str,
    flight: Flight,
    tables: Vec<MissionTable>,
}

impl Scene {
    fn new(bytes: &[u8], name: &'static str) -> Self {
        let mut flight = flight(bytes, name, stand_ins()).expect("the scene builds");
        // The records' bindings as the client makes them.
        unbound_targets::rebind(&mut flight.runtime, name, &flight.registrations);
        unbound_targets::correct(
            &mut flight.runtime,
            name,
            &flight.registrations,
            BindingCorrections::Corrected,
        );
        let resources = assembly::bwd_resources(bytes);
        let tables = assembly::mission_tables(&assembly::closure_of(&resources, name));
        Self {
            name,
            flight,
            tables,
        }
    }

    /// The HUD with `held` as the target.
    fn hud(&mut self, held: Option<TargetHandle>) -> HudState {
        self.flight.runtime.pilots[0].lock = held;
        state_from_runtime(
            &self.flight.runtime,
            None,
            &HudSources {
                scene: self.name,
                actor_names: &self.flight.labels,
                actor_pilots: &self.flight.pilots,
                player_chassis: "",
                statics: &self.flight.statics,
                objectives_shown: false,
                objective_tables: &self.tables,
                radar_mode: 1,
                radar_range: 200_000.0,
                pane_modes: [0; mercs_render::hud::PANE_COUNT],
                tracking: None,
                group_teams: &[],
            },
        )
    }

    /// What identification record `record` of the player's star binds.
    fn thing(&self, record: usize) -> TargetHandle {
        let star = self.flight.runtime.mission.player_star().expect("a star");
        self.flight.runtime.bound[star][record].handles()[0]
    }

    fn mark_found(&mut self, handle: TargetHandle) {
        let world = &mut self.flight.runtime.world;
        let flags = world.flags(handle).expect("it stands");
        world.set_flags(handle, flags.union(ContactFlags::IDENTIFIED));
        world.mark_discovered(handle, self.flight.runtime.pilots[0].group);
    }
}

/// **Everything a HUD says of the held thing and of the things to identify**,
/// but where it stands: two things that read alike give the same string.
fn said(state: &HudState) -> String {
    let target = state.target.expect("a held target");
    format!(
        "{:?} {:?} {:?} {:?} {:?} {:?} {:?} {:?}",
        text(&target.name),
        target.kind,
        target.relation,
        target.identified,
        target.destroyed,
        state.inspection,
        state.identify_marks.iter().flatten().collect::<Vec<_>>(),
        state
            .objective_rows
            .iter()
            .flatten()
            .map(|row| row.identify)
            .collect::<Vec<_>>(),
    ) + &format!(" {:?}", state.identify_held)
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes)
        .trim_end_matches('\0')
        .to_owned()
}

/// **`tra3scn1`'s six trucks read alike until they are scanned.** Two carry
/// ammunition and finding them is the task; the HUD marked those two from the
/// start. Before a scan every truck gives one state; a truck of food scanned
/// says nothing of the others; an ammunition truck scanned is marked, 1 OF 2,
/// and the second still reads as the rest do.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn the_trucks_of_tra3_read_alike_until_scanned() {
    let bytes = archive();
    let mut scene = Scene::new(&bytes, "tra3scn1");
    let trucks: Vec<(TargetHandle, String)> = scene
        .flight
        .statics
        .iter()
        .filter(|placed| placed.name.trim() == "Hover Truck")
        .map(|placed| (placed.handle, placed.contents.trim().to_owned()))
        .collect();
    assert_eq!(trucks.len(), 6);
    let (ammunition, others): (Vec<_>, Vec<_>) =
        trucks.iter().cloned().partition(|t| t.1 == "Ammunition");
    assert_eq!((ammunition.len(), others.len()), (2, 4));
    let first = said(&scene.hud(Some(trucks[0].0)));
    for (truck, contents) in &trucks {
        assert_eq!(said(&scene.hud(Some(*truck))), first, "{contents}");
    }
    assert!(!first.contains("mmunition"), "{first}");
    let line = |state: &HudState| {
        state
            .objective_rows
            .iter()
            .flatten()
            .find(|row| text(&row.text).starts_with("Identify Trucks"))
            .expect("the line that asks for them")
            .identify
            .map(|count| (count.done, count.total))
    };
    assert_eq!(line(&scene.hud(None)), None);

    scene.mark_found(others[0].0);
    assert_eq!(said(&scene.hud(Some(ammunition[0].0))), first);
    let state = scene.hud(Some(others[0].0));
    assert!(state.identify_held.is_none(), "not one to find");

    scene.mark_found(ammunition[0].0);
    let state = scene.hud(Some(ammunition[0].0));
    let mark = state.identify_held.expect("the one is marked once found");
    assert!(mark.identified);
    assert_eq!((mark.count.done, mark.count.total), (1, 2));
    assert_eq!(state.identify_marks.iter().flatten().count(), 1);
    assert_eq!(line(&state), Some((1, 2)));
    // The second ammunition truck is still one of the unscanned.
    let state = scene.hud(Some(ammunition[1].0));
    assert!(state.identify_held.is_none());
    let rest = scene.hud(Some(others[1].0));
    assert_eq!(said(&state), said(&rest));
}

/// **`rec2scn1`'s four DropShips are marked from the start, as before**: their
/// place is known, and the count goes on the line that lists them.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn the_dropships_of_rec2_are_marked_from_the_start() {
    let bytes = archive();
    let mut scene = Scene::new(&bytes, "rec2scn1");
    let ship = scene.thing(2);
    let state = scene.hud(Some(ship));
    assert_eq!(state.identify_marks.iter().flatten().count(), 4);
    let held = state.identify_held.expect("marked");
    assert!(!held.identified);
    assert_eq!((held.count.done, held.count.total), (0, 4));
    let line = |state: &HudState| {
        state
            .objective_rows
            .iter()
            .flatten()
            .find(|row| text(&row.text).starts_with("Recon all enemy"))
            .and_then(|row| row.identify)
            .map(|count| (count.done, count.total))
    };
    assert_eq!(line(&state), Some((0, 4)));
    scene.mark_found(ship);
    assert_eq!(line(&scene.hud(Some(ship))), Some((1, 4)));
}

/// **Every search can be finished and says so.** The table holds the archive's
/// 24 records and no other; and for each of a search, in its scene: held before
/// a scan it wears no mark, no contact does, no line counts it and what it is
/// stays unsaid; inspected from inside the range it is identified, the tone
/// sounds, the readout says what it is, and it is marked.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn every_search_is_unmarked_and_can_be_finished() {
    let bytes = archive();
    let mut records = 0;
    for row in SORTED {
        let scene = Scene::new(&bytes, row.scene);
        let star = scene.flight.runtime.mission.player_star().unwrap();
        let authored: Vec<usize> = scene.flight.runtime.mission.spec.stars[star]
            .objectives
            .iter()
            .enumerate()
            .filter(|(_, o)| o.kind_mask & (kind::TARGETS_DISCOVERED | kind::GROUP_DISCOVERY) != 0)
            .map(|(record, _)| record)
            .collect();
        assert_eq!(authored, row.records, "{}", row.scene);
        records += authored.len();
        drop(scene);
        for &record in row.records {
            let mut scene = Scene::new(&bytes, row.scene);
            let thing = scene.thing(record);
            let before = scene.hud(Some(thing));
            let marked = before.identify_marks.iter().flatten().count();
            if finding(row.scene, record) == Finding::Known {
                assert_eq!(marked, row.records.len(), "{}", row.scene);
                continue;
            }
            assert_eq!(marked, 0, "{} {record}: given away", row.scene);
            assert!(before.identify_held.is_none());
            assert!(
                before
                    .objective_rows
                    .iter()
                    .flatten()
                    .all(|line| line.identify.is_none()),
                "{} {record}: a line counts it",
                row.scene
            );
            assert_eq!(text(&before.inspection.unwrap().contents), "");

            let runtime = &mut scene.flight.runtime;
            let mut at = runtime.world.position(thing).expect("it stands");
            at.x += 10_000.0;
            let pilot = &mut runtime.pilots[0];
            pilot.mech.position = at;
            pilot.mech.integrated_position = at;
            pilot.previous_position = at;
            // His contact with him: the range a hold is kept at is its.
            let own = runtime.actor_handles[runtime.pilots[0].actor_index.unwrap()].unwrap();
            runtime.world.set_position(own, at);
            runtime.pilots[0].lock = Some(thing);
            // The latch the target keys set, as a player who holds it has.
            runtime.pilots[0].restriction_bypass = true;
            runtime.request_inspect(0);
            runtime.step(&MechInput::default());
            assert!(
                runtime
                    .world
                    .flags(thing)
                    .unwrap()
                    .contains(ContactFlags::IDENTIFIED),
                "{} {record}: not identified: {:?}",
                row.scene,
                runtime.pilots[0].acquisition_result,
            );
            assert!(
                runtime
                    .sounds_of(0)
                    .iter()
                    .any(|sound| sound.resource == mercs_sim::audio::HUD_ON_SOUND),
                "{} {record}: no tone",
                row.scene
            );
            let after = scene.hud(Some(thing));
            let mark = after.identify_held.expect("marked once found");
            assert!(mark.identified);
            let says = text(&after.target.unwrap().name);
            println!(
                "{} {record} {:?}: {says:?}, {} of {}",
                row.scene,
                thing.family(),
                mark.count.done,
                mark.count.total
            );
            assert!(
                row.why.contains(says.trim()) && says != "Contents unknown",
                "{} {record}: says {says:?}",
                row.scene
            );
            assert_ne!(thing.family(), Some(TargetFamily::NavigationMarker));
        }
    }
    assert_eq!(records, 24);
}
