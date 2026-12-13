//! **Where a vehicle's target box belongs: on the model the client draws**
//! (wave 4, N03; `docs/behavior/hud.md`, *The target boxes*).
//!
//! ```text
//! MERCS_PRJ=".../MW2.PRJ" cargo test -p mercs-app --release --test integration airborne_targets:: -- --ignored --nocapture
//! ```
//!
//! Both original builds centre an actor's box on the projection of the
//! object's own position (`0x10033E92` in the 16-bit build, `0x10025A90` in
//! the 8-bit), and that position is the origin the physical update writes:
//! `MGEO` field 0 over the support (`0x1003985B`; `0x10029D4E`), where the
//! model's root is drawn. This project keeps a vehicle's position at its
//! model's frame instead, the root's authored height below that origin
//! (`ChassisSpec::rest_height`), so the origin is
//! `position + vertical_extent − rest_height` — `MechState::origin_lift`.
//!
//! The census walks every shipped mission and, for every vehicle of raw
//! class 2, 4, 5 or 8, compares the drawn model's vertical span with the box
//! centre two ways: the origin, and the rule this client used before,
//! `position + chassis_extent`. A box is drawn `extent` either side of its
//! centre, so it holds the model when the model's middle is within `extent`
//! of the centre. The census asserts the origin's box holds every vehicle
//! the archive authors, and names those the old box missed — `AIRCRFTA`, the
//! helicopter of `iva2scn1` and five more scenes, whose frame rests on the
//! ground under a model hung 10,031..10,495 up it: the owner's report of
//! 2026-10-05.

use crate::common::{archive, stand_ins};
use mercs_app::geometry::measure_actors;
use mercs_app::world;
use mercs_assets::mission_runtime as assembly;
use mercs_sim::mission_runtime::MissionRuntime;
use std::collections::BTreeMap;

/// One vehicle as the census measures it, in world units over its position.
struct Row {
    scene: String,
    chassis: String,
    class: i32,
    field_0: f32,
    rest_height: f32,
    extent: f32,
    span: (f32, f32),
}

impl Row {
    fn origin(&self) -> f32 {
        self.field_0 - self.rest_height
    }
    /// Whether a box centred `y` over the position holds the model's middle.
    fn holds(&self, y: f32) -> bool {
        ((self.span.0 + self.span.1) / 2.0 - y).abs() <= self.extent
    }
}

fn vehicles(bytes: &[u8], scene: &str) -> Option<(MissionRuntime, Vec<Row>)> {
    let resources = assembly::bwd_resources(bytes);
    let closure = assembly::closure_of(&resources, scene);
    let groups = mercs_assets::groups::assemble(&closure, |_| None);
    let catalog = |class: u32| mercs_sim::weapon_catalog::class(class);
    let (mut runtime, report) =
        assembly::assemble(bytes, &closure, &groups, &catalog, stand_ins())?;
    let models = measure_actors(bytes, &mut runtime, &report);
    world::assemble(bytes, &closure).install(&mut runtime, &report.statics);
    let mut rows = Vec::new();
    for actor in &runtime.ai {
        if !actor.mech.is_shared_family_vehicle() {
            continue;
        }
        let Some(chassis) = report.actor_chassis.get(actor.actor_index) else {
            continue;
        };
        let Some(model) = models.get(chassis).filter(|m| !m.is_empty()) else {
            continue;
        };
        let extent = runtime
            .actor_handles
            .get(actor.actor_index)
            .copied()
            .flatten()
            .and_then(|handle| runtime.world.actors.get(i32::from(handle.slot())))
            .map_or(0.0, |contact| contact.chassis_extent);
        rows.push(Row {
            scene: scene.to_owned(),
            chassis: chassis.clone(),
            class: actor.mech.spec.actor_class,
            field_0: actor.mech.spec.vertical_extent,
            rest_height: actor.mech.spec.rest_height,
            extent,
            span: (model.min_y, model.max_y),
        });
        assert_eq!(
            actor.mech.origin_lift(),
            actor.mech.spec.vertical_extent - actor.mech.spec.rest_height,
            "{scene} {chassis}: the origin is field 0 over the support"
        );
    }
    Some((runtime, rows))
}

/// **Every vehicle's box, centred on its origin, holds the model the client
/// draws**, and the old centre missed the helicopters.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn every_vehicles_box_holds_its_drawn_model() {
    let bytes = archive();
    let resources = assembly::bwd_resources(&bytes);
    let mut rows = Vec::new();
    for scene in assembly::mission_scenes(&resources) {
        if let Some((_, found)) = vehicles(&bytes, &scene) {
            rows.extend(found);
        }
    }
    let mut chassis: BTreeMap<(String, i32), (usize, Vec<String>, &Row)> = BTreeMap::new();
    for row in &rows {
        let entry = chassis
            .entry((row.chassis.to_ascii_uppercase(), row.class))
            .or_insert((0, Vec::new(), row));
        entry.0 += 1;
        if !entry.1.contains(&row.scene) {
            entry.1.push(row.scene.clone());
        }
    }
    println!("chassis class count field_0 rest origin extent span old_holds new_holds scenes");
    for ((name, class), (count, scenes, row)) in &chassis {
        println!(
            "{name} {class} {count} {} {} {} {} {:.0}..{:.0} {} {} {}",
            row.field_0,
            row.rest_height,
            row.origin(),
            row.extent,
            row.span.0,
            row.span.1,
            row.holds(row.extent),
            row.holds(row.origin()),
            scenes.join(",")
        );
    }
    let missed_before: Vec<&Row> = rows.iter().filter(|r| !r.holds(r.extent)).collect();
    let missed_now: Vec<&Row> = rows.iter().filter(|r| !r.holds(r.origin())).collect();
    println!(
        "{} vehicles; the old centre missed {}, the origin misses {}",
        rows.len(),
        missed_before.len(),
        missed_now.len()
    );
    assert!(rows.len() >= 70, "the census found {} vehicles", rows.len());
    assert!(
        missed_now.is_empty(),
        "the origin's box misses the drawn model for {:?}",
        missed_now
            .iter()
            .map(|r| format!("{} {}", r.scene, r.chassis))
            .collect::<Vec<_>>()
    );
    // The control: the defect the owner flew is in the census, every
    // `AIRCRFTA` and nothing else that hovers.
    let helicopters: Vec<&Row> = rows
        .iter()
        .filter(|r| r.chassis.eq_ignore_ascii_case("aircrfta"))
        .collect();
    assert!(
        helicopters
            .iter()
            .any(|r| r.scene.eq_ignore_ascii_case("iva2scn1")),
        "iva2scn1 flies AIRCRFTA"
    );
    for helicopter in helicopters {
        assert!(
            !helicopter.holds(helicopter.extent),
            "{}: the old box should have missed the helicopter",
            helicopter.scene
        );
        assert!(helicopter.origin() > 5_000.0, "it hovers over its frame");
    }
}

/// **A static's box is its node's sphere** (`0x100340EF` → `0x10003C5E`:
/// the node's world centre `+0x34..+0x3C` and radius `+0x40`), which the
/// client's target pane already reads (`MissionWorld::bodies`), and the
/// client's box does not yet: it is centred over the placement origin the
/// contact carries. The census compares the two and names the helicopters
/// authored as statics (`wol1scn1`, `bet4scn1`), whose origin is inside
/// their sphere. A census, not a guard: N03 leaves the static box alone.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn every_static_sphere_against_its_contact_position() {
    let bytes = archive();
    let resources = assembly::bwd_resources(&bytes);
    let (mut total, mut off) = (0usize, 0usize);
    for scene in assembly::mission_scenes(&resources) {
        let closure = assembly::closure_of(&resources, &scene);
        let groups = mercs_assets::groups::assemble(&closure, |_| None);
        let catalog = |class: u32| mercs_sim::weapon_catalog::class(class);
        let Some((mut runtime, report)) =
            assembly::assemble(&bytes, &closure, &groups, &catalog, stand_ins())
        else {
            continue;
        };
        measure_actors(&bytes, &mut runtime, &report);
        let mission = world::assemble(&bytes, &closure);
        mission.install(&mut runtime, &report.statics);
        for placed in &report.statics {
            let Some(body) = mission
                .bodies
                .get(&(placed.resource.clone(), placed.placement_key))
            else {
                continue;
            };
            let Some(position) = runtime.world.position(placed.handle) else {
                continue;
            };
            total += 1;
            let dy = body.centre.y - position.y;
            let away = ((body.centre.x - position.x).powi(2)
                + dy.powi(2)
                + (body.centre.z - position.z).powi(2))
            .sqrt();
            if away > body.radius {
                off += 1;
            }
            let name = placed.name.to_ascii_lowercase();
            if name.contains("heli") || name.contains("copter") {
                println!(
                    "{scene} {}#{} {:?}: position y {:.0}, sphere centre y {:.0} ({:.0} from the position), radius {:.0}",
                    placed.resource,
                    placed.placement_key,
                    placed.name,
                    position.y,
                    body.centre.y,
                    away,
                    body.radius
                );
            }
        }
    }
    println!("{total} statics with a sphere; {off} with their contact position outside it");
    assert!(total > 1_000, "the census found {total} statics");
}
