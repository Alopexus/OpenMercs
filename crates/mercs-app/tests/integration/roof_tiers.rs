//! **The city roofs' tiers, solid** (ADR 0108, `mercs_app::roof_tiers`).
//!
//! **Ignored by default**; it needs an original archive.
//!
//! ```text
//! MERCS_PRJ=".../MW2.PRJ" \
//!   cargo test -p mercs-app --release --test integration roof_tiers:: -- --ignored --nocapture
//! ```
//!
//! For every scene of `roof_tiers::SCENES` (bet1, bet2, bet4, bet3 and
//! bet5, ADR 0173; mcc4 and mcc7, ADR 0180) it assembles the mission and
//! its world as the archive tests do, lays the tiers out and reports the
//! census the design needs: the roofs, the tiers, the pads (each path point
//! over a roof, how far over), every roof whose drawn height and the
//! support a Mech stands on there disagree, and the roofs off the city's
//! blocks (layout 4's, bare). Then it installs the tiers and asserts each
//! one solid: the support at its middle, from above, its top; a segment
//! through it meets its target; every tier on a building with a static is
//! joined to the building under it.

use crate::common::stand_ins;
use mercs_app::roof_tiers::{self, PAD_REACH};
use mercs_app::sheet_collision::Collision;
use mercs_app::world;
use mercs_assets::mission_runtime as assembly;
use mercs_sim::movement::Vector3;

#[test]
#[ignore = "needs MERCS_PRJ, an original archive"]
fn the_city_roofs_tiers_are_solid() {
    let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ");
    let bytes = std::fs::read(&path).expect("read the archive");
    let resources = assembly::bwd_resources(&bytes);
    for scene in roof_tiers::SCENES {
        let closure = assembly::closure_of(&resources, scene);
        let groups = mercs_assets::groups::assemble(&closure, |_| None);
        let catalog = |class: u32| mercs_sim::weapon_catalog::class(class);
        let (mut runtime, report) =
            assembly::assemble(&bytes, &closure, &groups, &catalog, stand_ins())
                .expect("the mission assembles");
        let mission_world = world::assemble(&bytes, &closure);
        mission_world.install(&mut runtime, &report.statics);
        runtime
            .support
            .set_from_above(runtime.world_collision.supports_from_above());

        let started = std::time::Instant::now();
        let layout = roof_tiers::layout(scene, &mission_world, mercs_terrain::roofs::TIER_VERSION)
            .expect("a city takes tiers");
        let seconds = started.elapsed().as_secs_f64();
        let found = layout.map.roofs.len() - layout.tiers.len();
        println!(
            "roof tiers: {scene}: {found} roofs, {} tiers, {} pads; laid out in {seconds:.2} s over {} x {} cells",
            layout.tiers.len(),
            layout.pads.len(),
            layout.map.columns,
            layout.map.rows
        );
        // The path tasks' points over a roof, how far over.
        for task in &mission_world.path_tasks {
            let mut nearest: Option<(f64, usize)> = None;
            for point in &task.points {
                let [x, y, z] = point.position.map(f64::from);
                let at = task.space.apply([x, y, -z]);
                if let Some(roof) = layout.map.roof_at([at[0], at[2]]) {
                    let over = at[1] - layout.map.roofs[roof].height;
                    if nearest.is_none_or(|(o, _)| over.abs() < o.abs()) {
                        nearest = Some((over, roof));
                    }
                }
            }
            if let Some((over, roof)) = nearest {
                println!(
                    "roof tiers: {scene}: path task {} #{} comes {:.1} m over roof {roof} at {:.1} m{}",
                    task.resource,
                    task.key,
                    over / 100.0,
                    layout.map.roofs[roof].height / 100.0,
                    if over <= PAD_REACH { " (a pad)" } else { "" }
                );
            }
        }
        // Where the drawn roof and the support disagree.
        let mut disagree = 0;
        let mut worst = 0.0_f64;
        for roof in &layout.map.roofs[..found] {
            let Some(&cell) = roof.cells.first() else {
                continue;
            };
            let [x, z] = layout.map.centre(cell);
            #[allow(clippy::cast_possible_truncation)]
            let stands = f64::from(runtime.support.height_below(
                x as f32,
                z as f32,
                (roof.height + 200.0) as f32,
            ));
            let gap = stands - roof.height;
            if gap.abs() > 10.0 {
                disagree += 1;
                worst = if gap.abs() > worst.abs() { gap } else { worst };
            }
        }
        println!(
            "roof tiers: {scene}: {disagree} of {found} roofs' support more than 10 cm off the drawn roof (worst {:.2} m)",
            worst / 100.0
        );

        // The roofs the layout left bare for it, and that none carries a
        // tier.
        let bare: Vec<usize> = roof_tiers::bare_roofs(&mission_world, &layout.map)
            .into_iter()
            .filter(|&r| r < found)
            .collect();
        let big_bare = bare
            .iter()
            .filter(|&&r| layout.map.roofs[r].area() >= 150.0e4)
            .count();
        println!(
            "roof tiers: {scene}: {} roofs bare for their support ({big_bare} of them 150 m² or more)",
            bare.len()
        );
        // Those big enough for clutter (12 m²): what they are.
        for &r in bare
            .iter()
            .filter(|&&r| layout.map.roofs[r].area() >= mercs_terrain::roofs::LEAST_AREA)
        {
            let roof = &layout.map.roofs[r];
            let [x, z] = layout.map.centre(roof.cells[0]);
            #[allow(clippy::cast_possible_truncation)]
            let stands =
                runtime
                    .support
                    .height_below(x as f32, z as f32, (roof.height + 200.0) as f32);
            println!(
                "roof tiers: {scene}:   bare roof {r}: {:.0} m², drawn at {:.1} m, held at {:.1} m, box ({:.0}, {:.0})-({:.0}, {:.0}) m",
                roof.area() / 1.0e4,
                roof.height / 100.0,
                f64::from(stands) / 100.0,
                roof.min[0] / 100.0,
                roof.min[1] / 100.0,
                roof.max[0] / 100.0,
                roof.max[1] / 100.0
            );
        }
        assert!(
            layout.tiers.iter().all(|t| !bare.contains(&t.roof)),
            "{scene}: a tier on a roof the support does not hold"
        );
        // And the dressing is told of every one, so it dresses none
        // (`mercs_dressing::roofs::clutter`'s `bare`): bet2's husks.
        assert!(
            bare.iter().all(|r| layout.bare.contains(r)),
            "{scene}: a roof the support does not hold left off the layout's bare"
        );
        // Layout 4's: the roofs off the city's blocks are bare too (ADR
        // 0180), mcc4's base's among them.
        let slab = roof_tiers::slab(&mission_world);
        assert!(!slab.is_empty(), "{scene}: no slab found by name");
        let off: Vec<usize> = mercs_terrain::roofs::off_the_blocks(&layout.map, &slab)
            .into_iter()
            .filter(|&r| r < found)
            .collect();
        println!(
            "roof tiers: {scene}: {} slab faces by name, {} roofs off the city's blocks",
            slab.len(),
            off.len()
        );
        assert!(
            off.iter().all(|r| layout.bare.contains(r))
                && layout.tiers.iter().all(|t| !off.contains(&t.roof)),
            "{scene}: a roof off the city's blocks left off the layout's bare"
        );
        let scenery_before = runtime.scenery.len();
        let installed = roof_tiers::install_into(Collision::of(&mut runtime), &layout);
        runtime
            .support
            .set_from_above(runtime.world_collision.supports_from_above());
        println!("roof tiers: {scene}: {installed}");
        assert_eq!(installed.tiers, layout.tiers.len());
        assert_eq!(runtime.scenery.len(), scenery_before + layout.tiers.len());
        for (k, tier) in layout.tiers.iter().enumerate() {
            let (low, high, base, top) = tier.bounds();
            let middle = [(low[0] + high[0]) * 0.5, (low[1] + high[1]) * 0.5];
            #[allow(clippy::cast_possible_truncation)]
            let stands = f64::from(runtime.support.height_below(
                middle[0] as f32,
                middle[1] as f32,
                (top + 50.0) as f32,
            ));
            // A stacked tier stands higher than the one under it.
            assert!(stands >= top - 1.0, "{scene}: {tier:?} stands at {stands}");
            let target = &runtime.scenery[scenery_before + k];
            #[allow(clippy::cast_possible_truncation)]
            let through = (
                Vector3 {
                    x: (low[0] - 500.0) as f32,
                    y: ((base + top) * 0.5) as f32,
                    z: middle[1] as f32,
                },
                Vector3 {
                    x: (high[0] + 500.0) as f32,
                    y: ((base + top) * 0.5) as f32,
                    z: middle[1] as f32,
                },
            );
            assert!(
                target.min.x <= through.1.x
                    && target.max.x >= through.0.x
                    && target.min.y <= through.0.y
                    && target.max.y >= through.0.y,
                "{scene}: {tier:?}'s target {target:?}"
            );
        }
        assert_eq!(
            installed.on_a_building, installed.tiers,
            "{scene}: a tier with no building found under it"
        );
    }
}

/// bet1 assembled with its tiers installed, as a flight under the rule.
fn bet1_with_tiers() -> (
    mercs_sim::mission_runtime::MissionRuntime,
    mercs_app::roof_tiers::Layout,
) {
    let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ");
    let bytes = std::fs::read(&path).expect("read the archive");
    let resources = assembly::bwd_resources(&bytes);
    let closure = assembly::closure_of(&resources, "bet1scn1");
    let groups = mercs_assets::groups::assemble(&closure, |_| None);
    let catalog = |class: u32| mercs_sim::weapon_catalog::class(class);
    let (mut runtime, report) =
        assembly::assemble(&bytes, &closure, &groups, &catalog, stand_ins())
            .expect("the mission assembles");
    let mission_world = world::assemble(&bytes, &closure);
    mission_world.install(&mut runtime, &report.statics);
    let layout = roof_tiers::layout(
        "bet1scn1",
        &mission_world,
        mercs_terrain::roofs::TIER_VERSION,
    )
    .expect("bet1 takes tiers");
    roof_tiers::install_into(Collision::of(&mut runtime), &layout);
    runtime.pilots[0].mech.power = mercs_sim::movement::PowerState::default();
    (runtime, layout)
}

/// Walk the player from 2.5 m west of `tier`, facing it (east, +x), on
/// its roof, for `ticks`; the highest it stood and the farthest east.
fn walk_at(tier: &mercs_terrain::roofs::Tier, ticks: usize) -> (f32, f32, [f64; 2], f64) {
    let (mut runtime, _) = bet1_with_tiers();
    let (low, high, base, top) = tier.bounds();
    #[allow(clippy::cast_possible_truncation)]
    {
        runtime.pilots[0].mech.position = Vector3 {
            x: (low[0] - 250.0) as f32,
            y: base as f32,
            z: tier.at[1] as f32,
        };
    }
    runtime.pilots[0].mech.heading_degrees = 90.0;
    let input = mercs_sim::mech::MechInput {
        throttle: 0.6,
        ..mercs_sim::mech::MechInput::default()
    };
    let (mut highest, mut east) = (f32::NEG_INFINITY, f32::NEG_INFINITY);
    for _ in 0..ticks {
        runtime.step(&input);
        let p = runtime.pilots[0].mech.position;
        if f64::from(p.z) >= low[1] && f64::from(p.z) <= high[1] {
            highest = highest.max(p.y);
        }
        east = east.max(p.x);
    }
    (highest, east, [low[0], high[0]], top)
}

#[test]
#[ignore = "needs MERCS_PRJ, an original archive"]
fn a_mech_steps_onto_a_plinth_and_a_setback_stops_it() {
    let (_, layout) = bet1_with_tiers();
    let found = layout.map.roofs.len() - layout.tiers.len();
    let on_a_found_roof = |kind: mercs_terrain::roofs::TierKind| {
        layout
            .tiers
            .iter()
            .find(|t| t.kind == kind && t.roof < found)
            .copied()
            .expect("a tier of the kind on a found roof")
    };
    let ticks = 2_000;
    let plinth = on_a_found_roof(mercs_terrain::roofs::TierKind::PlinthLarge);
    let (highest, east, [west, _], top) = walk_at(&plinth, ticks);
    println!(
        "roof tiers: walking at a plinth {plinth:?}: highest {:.2} m, its top {:.2} m; east to {:.1} m (its west face {:.1} m)",
        highest / 100.0,
        top / 100.0,
        east / 100.0,
        west / 100.0
    );
    assert!(
        f64::from(highest) >= top - 5.0,
        "the Mech never stood on the plinth's top"
    );
    let setback = on_a_found_roof(mercs_terrain::roofs::TierKind::SetbackLarge);
    let (highest, east, [west, _], top) = walk_at(&setback, ticks);
    println!(
        "roof tiers: walking at a setback {setback:?}: highest {:.2} m, its top {:.2} m; east to {:.1} m (its west face {:.1} m)",
        highest / 100.0,
        top / 100.0,
        east / 100.0,
        west / 100.0
    );
    assert!(
        f64::from(highest) < top - 100.0,
        "the Mech climbed the setback"
    );
    assert!(f64::from(east) < west, "the Mech walked into the setback");
}
