#![cfg_attr(not(feature = "instruments"), allow(dead_code, unused_imports))]
//! **Recipe 6's cliffs over the archive's scenes, and the steepest ground**
//! (wave 5, R9).
//!
//! **Ignored by default**; it needs an original archive.
//!
//! ```text
//! MERCS_PRJ=".../MW2.PRJ" \
//!   cargo test -p mercs-app --release --test integration relief_cliffs:: -- --ignored --nocapture
//! ```

use crate::common::archive;
use mercs_app::world;
use mercs_assets::mission_runtime as assembly;
use mercs_sim::mission_runtime::StandIns;
use mercs_sim::weapons::WeaponClass;
use mercs_terrain::{Features, GroundClass, MaskInputs, Recipe, Relief, ReliefParams};

fn catalog(class: u32) -> Option<WeaponClass> {
    mercs_sim::weapon_catalog::class(class)
}

/// The stand-ins `relief-preview` assembles a scene with: nothing here flies.
fn stand_ins() -> StandIns {
    StandIns {
        muzzle_height: 1_000.0,
        spawn_fall_is_harmless: true,
        convergence: mercs_sim::convergence::Convergence::Converged,
        ..crate::common::stand_ins()
    }
}

/// A scene's mask inputs and floor class, as `relief-preview` reads them.
fn scene_inputs(bytes: &[u8], scene: &str) -> (MaskInputs, GroundClass) {
    let resources = assembly::bwd_resources(bytes);
    let closure = assembly::closure_of(&resources, scene);
    assert!(!closure.is_empty(), "{scene} resolved to nothing");
    let groups = mercs_assets::groups::assemble(&closure, |_| None);
    let (runtime, _) = assembly::assemble(bytes, &closure, &groups, &catalog, stand_ins())
        .expect("the scene should assemble");
    let scene_world = world::assemble(bytes, &closure);
    let inputs = mercs_app::relief_masks::mask_inputs(&scene_world, &runtime).inputs;
    let names = closure.iter().map(|(name, _)| name.as_str());
    let (_, class) = mercs_terrain::world_floor(scene, names).expect("a floor");
    (inputs, class)
}

fn relief(
    scene: &str,
    inputs: &MaskInputs,
    class: GroundClass,
    recipe: Recipe,
    features: Features,
) -> Relief {
    Relief::new(
        scene,
        &ReliefParams {
            class,
            scale: 20.0 * mercs_terrain::scene_strength(scene),
            recipe,
            features,
            ..ReliefParams::default()
        },
        inputs,
    )
}

/// The play area's centre: the middle of the box round every marker and
/// spawn, as `relief-preview` centres its window.
fn centre(inputs: &MaskInputs) -> [f64; 2] {
    let mut low = [f64::INFINITY; 2];
    let mut high = [f64::NEG_INFINITY; 2];
    for p in inputs.markers.iter().chain(&inputs.spawns) {
        for axis in 0..2 {
            low[axis] = low[axis].min(p[axis]);
            high[axis] = high[axis].max(p[axis]);
        }
    }
    [(low[0] + high[0]) * 0.5, (low[1] + high[1]) * 0.5]
}

/// One of the simulation's 4 m triangles: its slope as a tangent and where.
#[derive(Debug, Clone, Copy)]
struct Steep {
    tan: f64,
    x: f64,
    z: f64,
}

/// **The steepest of the simulation's triangles** over the square of half
/// side `half` round `[cx, cz]`, on the relief's own 4 m lattice: each cell
/// split from its `+x` corner to its `+z` corner, as `mercs_sim::relief`
/// splits it, both halves measured. The `count` steepest, distinct cells.
fn steepest(
    height: impl Fn(f64, f64) -> f64,
    cx: f64,
    cz: f64,
    half: f64,
    count: usize,
) -> Vec<Steep> {
    steepest_where(height, |_, _| true, cx, cz, half, count)
}

/// [`steepest`] over the cells `keep` keeps (by the cell's `-x`, `-z`
/// corner), asked only of a cell steep enough to enter the list.
fn steepest_where(
    height: impl Fn(f64, f64) -> f64,
    keep: impl Fn(f64, f64) -> bool,
    cx: f64,
    cz: f64,
    half: f64,
    count: usize,
) -> Vec<Steep> {
    let step = 400.0;
    let x0 = ((cx - half) / step).floor() * step;
    let z0 = ((cz - half) / step).floor() * step;
    let n = (2.0 * half / step) as usize + 1;
    let row = |j: usize| -> Vec<f64> {
        let z = z0 + j as f64 * step;
        (0..n).map(|i| height(x0 + i as f64 * step, z)).collect()
    };
    let mut found: Vec<Steep> = Vec::new();
    let mut near = row(0);
    for j in 1..n {
        let far = row(j);
        for i in 0..n - 1 {
            let (a, b, c, d) = (near[i], near[i + 1], far[i], far[i + 1]);
            let mut tan: f64 = 0.0;
            for (sx, sz) in [
                ((b - a) / step, (c - a) / step),
                ((d - c) / step, (d - b) / step),
            ] {
                tan = tan.max((sx * sx + sz * sz).sqrt());
            }
            let (x, z) = (x0 + i as f64 * step, z0 + (j - 1) as f64 * step);
            if (found.len() < count || tan > found[found.len() - 1].tan) && keep(x, z) {
                found.push(Steep { tan, x, z });
                found.sort_by(|p, q| q.tan.total_cmp(&p.tan));
                found.truncate(count);
            }
        }
        near = far;
    }
    found
}

fn degrees(tan: f64) -> f64 {
    tan.atan().to_degrees()
}

/// The steepest triangle's slope of `height` in the cell at `(x, z)`.
fn cell_slope(height: impl Fn(f64, f64) -> f64, x: f64, z: f64) -> f64 {
    let step = 400.0;
    let (a, b, c, d) = (
        height(x, z),
        height(x + step, z),
        height(x, z + step),
        height(x + step, z + step),
    );
    let one = ((b - a) / step).hypot((c - a) / step);
    let two = ((d - c) / step).hypot((d - b) / step);
    one.max(two)
}

/// **`buz1scn1`'s steepest ground, on the simulation's triangles** (R9, the
/// finding R8 left: 35.04° between two 4 m samples at strength 20). The
/// cause: `relief-preview` sampled its window off the simulation's lattice,
/// 2 m from its vertices, where the function is smooth between points no
/// triangle joins; on the simulation's own triangles recipe 5's steepest is
/// 34.93°, in recipe 4's rise on rock (recipe 4 alone 31.8° there, the
/// features' term 6.8° more). Over the 6 km window round the play area,
/// recipe 5 stays under [`mercs_terrain::relief::MEASURED_CAP_DEGREES`] on
/// the simulation's triangles. **Recipe 6 off its cliffs' risers does not:
/// 35.06°**, at the same cell, its terrace standing 13 m tall there where
/// its presence is coming in (0.88), whose own slope adds 0.13° to recipe
/// 5's 34.93°; over the 59 maps the only ground off the risers past 35°
/// (the next, `gra1scn1`, 32.95°). So the test holds recipe 6 to recipe 5's
/// steepest plus a quarter of a degree, under the AI's walkable 40°, and
/// its risers past the ground contact's 45° (the control that it measured
/// the cliffs). The owner's question: R9's report.
///
/// **Since W12 lowered the mesa** (its walls drawn in towards the top, the
/// foot up to 464 m nearer it), that cell lies 792 m past the foot, beyond
/// recipe 4's 500 m rise, and the steepest ground moved: recipe 5's to
/// 29.89° (recipe 4 alone 26.38°, the features 5.16°, at (160800, 193200)),
/// recipe 6's off the risers to 30.61° (at (86000, 190800), its terrace 22 m
/// tall there). So recipe 6 off the risers is held under the measured cap
/// itself, 35°, as recipe 5 is, and under the AI's walkable 40°.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn buz1_s_steepest_ground_stays_under_the_measured_cap() {
    let bytes = archive();
    let scene = "buz1scn1";
    let (inputs, class) = scene_inputs(&bytes, scene);
    let [cx, cz] = centre(&inputs);
    let cap = mercs_terrain::relief::MEASURED_CAP_DEGREES;
    let five = relief(scene, &inputs, class, Recipe::V5, Features::DEFAULT);
    let steepest_five = steepest(|x, z| five.height(x, z), cx, cz, 300_000.0, 1)[0];
    println!(
        "{scene} recipe 5 at 20: steepest {:.2}° at ({:.0}, {:.0})",
        degrees(steepest_five.tan),
        steepest_five.x,
        steepest_five.z
    );
    assert!(
        degrees(steepest_five.tan) <= cap,
        "{:.2}°",
        degrees(steepest_five.tan)
    );
    let six = relief(scene, &inputs, class, Recipe::V6, Features::DEFAULT);
    let cliffs = six.cliffs().expect("recipe 6's cliffs");
    // Off a riser where the cell's four steps are saturated and the same.
    let off_risers = |x: f64, z: f64| {
        let first = cliffs.step(x, z);
        (first == 0.0 || first == 1.0)
            && [(400.0, 0.0), (0.0, 400.0), (400.0, 400.0)]
                .iter()
                .all(|(dx, dz)| cliffs.step(x + dx, z + dz) == first)
    };
    let height = |x: f64, z: f64| six.height(x, z);
    let off = steepest_where(height, off_risers, cx, cz, 300_000.0, 1)[0];
    let risers = steepest(height, cx, cz, 300_000.0, 1)[0].tan;
    let off = off.tan;
    println!(
        "{scene} recipe 6 at 20: risers to {:.1}°, off them {:.2}°",
        degrees(risers),
        degrees(off)
    );
    assert!(degrees(risers) > 45.0, "{:.1}°", degrees(risers));
    assert!(degrees(off) <= cap, "{:.2}°", degrees(off));
    assert!(
        degrees(off) < mercs_terrain::relief::AI_WALKABLE_DEGREES,
        "{:.2}°",
        degrees(off)
    );
}

/// **An instrument**: the steepest triangles of a scene at strength 20
/// (`MERCS_STEEP_SCENES`, `buz1scn1` by default) under recipes 4 and 5,
/// each decomposed: recipe 4's ground alone, the features' term alone, the
/// mask and the envelope's reach at the cell.
#[cfg(feature = "instruments")]
#[test]
#[ignore = "needs an original MW2.PRJ; an instrument"]
fn explain_the_steepest_ground() {
    let bytes = archive();
    let scenes = std::env::var("MERCS_STEEP_SCENES").unwrap_or_else(|_| "buz1scn1".to_owned());
    for scene in scenes.split(',') {
        let (inputs, class) = scene_inputs(&bytes, scene);
        let [cx, cz] = centre(&inputs);
        let four = relief(scene, &inputs, class, Recipe::V4, Features::DEFAULT);
        let five = relief(scene, &inputs, class, Recipe::V5, Features::DEFAULT);
        let features = five.features().expect("recipe 5's features");
        println!(
            "{scene}: {} at 20, play area centre ({cx:.0}, {cz:.0}), features {:.1} m, breadth {:.3}, reach {:.0} m, recipe 4 amplitude {:.1} m",
            class.name(),
            features.height() / 100.0,
            features.breadth(),
            features.reach() / 100.0,
            four.amplitude() / 100.0
        );
        for steep in steepest(|x, z| five.height(x, z), cx, cz, 300_000.0, 12) {
            let (x, z) = (steep.x, steep.z);
            let term = |x: f64, z: f64| five.height(x, z) - four.height(x, z);
            println!(
                "  {:.2}° at ({x:.0}, {z:.0}): recipe 4 alone {:.2}°, the features' term alone {:.2}° (raw {:.2}°), mask {:.3}..{:.3}, reach {:.3}, unit {:.3}",
                degrees(steep.tan),
                degrees(cell_slope(|x, z| four.height(x, z), x, z)),
                degrees(cell_slope(term, x, z)),
                degrees(cell_slope(|x, z| features.at(x, z), x, z)),
                four.mask(x, z),
                four.mask(x + 400.0, z + 400.0),
                features.clearings().reach(x, z),
                features.unit(x, z),
            );
        }
        // Recipe 6 off its risers: the steepest cells whose four corners'
        // terrace step is saturated, each decomposed.
        let six = relief(scene, &inputs, class, Recipe::V6, Features::DEFAULT);
        let cliffs = six.cliffs().expect("recipe 6's cliffs");
        let corners = |x: f64, z: f64| {
            [(0.0, 0.0), (400.0, 0.0), (0.0, 400.0), (400.0, 400.0)].map(|(dx, dz)| {
                (
                    cliffs.step(x + dx, z + dz),
                    cliffs.presence(x + dx, z + dz),
                    six.cliff_height(x + dx, z + dz) / 100.0,
                )
            })
        };
        let off = |x: f64, z: f64| {
            let all = corners(x, z);
            let first = all[0].0;
            (first == 0.0 || first == 1.0) && all.iter().all(|(step, _, _)| *step == first)
        };
        for steep in steepest_where(|x, z| six.height(x, z), off, cx, cz, 300_000.0, 8) {
            let (x, z) = (steep.x, steep.z);
            println!(
                "  recipe 6 off the risers {:.2}° at ({x:.0}, {z:.0}): recipe 5 alone {:.2}°, the cliffs' term alone {:.2}°, mask {:.3}, reach {:.3}; corners (step, presence, cliff m) {:.3?}",
                degrees(steep.tan),
                degrees(cell_slope(|x, z| five.height(x, z), x, z)),
                degrees(cell_slope(|x, z| six.cliff_height(x, z), x, z)),
                four.mask(x, z),
                features.clearings().reach(x, z),
                corners(x, z),
            );
        }
    }
}

/// Where a cliff stands near `bet1scn1`'s player: the first point, going out
/// from the player's spawn on a grid of 20 m, whose terrace step is near its
/// middle, the presence and the clearings' reach full and recipe 4's mask
/// low (the play area); and the riser's uphill direction there.
fn a_riser_near_the_player(six: &Relief, from: [f64; 2]) -> ([f64; 2], [f64; 2]) {
    let cliffs = six.cliffs().expect("recipe 6");
    let features = six.features().expect("recipe 6's features");
    for ring in 1..80_i32 {
        for k in 0..(8 * ring) {
            let side = k / (2 * ring);
            let t = f64::from(k % (2 * ring) - ring);
            let r = f64::from(ring);
            let (dx, dz) = match side {
                0 => (t, -r),
                1 => (r, t),
                2 => (-t, r),
                _ => (-r, -t),
            };
            let (x, z) = (from[0] + dx * 2_000.0, from[1] + dz * 2_000.0);
            let step = cliffs.step(x, z);
            if !(0.4..0.6).contains(&step)
                || cliffs.presence(x, z) < 0.95
                || features.clearings().reach(x, z) < 1.0
                || six.mask(x, z) > 0.2
            {
                continue;
            }
            let (gx, gz) = (
                cliffs.step(x + 200.0, z) - cliffs.step(x - 200.0, z),
                cliffs.step(x, z + 200.0) - cliffs.step(x, z - 200.0),
            );
            let length = gx.hypot(gz);
            if length > 0.0 {
                return ([x, z], [gx / length, gz / length]);
            }
        }
    }
    panic!("no cliff within 3 km of the player");
}

/// One walk of the player's Mech at a riser: from 30 m off it on its low
/// side, turned `angle` degrees off straight at it, at full throttle for
/// fifteen seconds. Returns how far it got past the riser's line (along the
/// uphill direction, in metres; negative is short of it), the most it rose,
/// in metres, the ticks it spent in a world contact, and how far it moved
/// along the riser while in contact, in metres.
fn walk_at_a_riser(
    bytes: &[u8],
    recipe: Recipe,
    riser: [f64; 2],
    up: [f64; 2],
    angle: f64,
) -> (f64, f64, u32, f64) {
    let scene = "bet1scn1";
    let resources = assembly::bwd_resources(bytes);
    let closure = assembly::closure_of(&resources, scene);
    let groups = mercs_assets::groups::assemble(&closure, |_| None);
    let mut ins = stand_ins();
    ins.ground_relief = true;
    let (mut runtime, report) = assembly::assemble(bytes, &closure, &groups, &catalog, ins)
        .expect("the scene should assemble");
    mercs_app::geometry::measure_actors(bytes, &mut runtime, &report);
    let scene_world = world::assemble(bytes, &closure);
    scene_world.install(&mut runtime, &report.statics);
    let names = closure.iter().map(|(name, _)| name.as_str());
    mercs_app::relief_install::install_sharing_shaped(
        &scene_world,
        &mut runtime,
        scene,
        names,
        20.0,
        recipe,
        Features::DEFAULT,
    )
    .expect("the relief");
    runtime.pilots[0].mech.power = mercs_sim::movement::PowerState::default();
    let start = [riser[0] - up[0] * 3_000.0, riser[1] - up[1] * 3_000.0];
    let ground = runtime
        .support
        .height_at(start[0] as f32, start[1] as f32, 100_000.0);
    let place = mercs_sim::movement::Vector3 {
        x: start[0] as f32,
        y: ground,
        z: start[1] as f32,
    };
    runtime.pilots[0].mech.position = place;
    runtime.pilots[0].previous_position = place;
    let (s, c) = angle.to_radians().sin_cos();
    let way = [up[0] * c - up[1] * s, up[0] * s + up[1] * c];
    runtime.pilots[0].mech.heading_degrees = way[0].atan2(way[1]).to_degrees() as f32;
    let input = mercs_sim::mech::MechInput {
        throttle: 1.0,
        ..mercs_sim::mech::MechInput::default()
    };
    let along = [-up[1], up[0]];
    let (mut past, mut rose, mut contacts, mut slid) = (f64::NEG_INFINITY, 0.0_f64, 0, 0.0_f64);
    let mut last = runtime.pilots[0].mech.position;
    for _ in 0..(15 * 181) {
        runtime.step(&input);
        let at = runtime.pilots[0].mech.position;
        let (dx, dz) = (f64::from(at.x) - riser[0], f64::from(at.z) - riser[1]);
        past = past.max((dx * up[0] + dz * up[1]) / 100.0);
        rose = rose.max(f64::from(at.y - ground) / 100.0);
        if runtime.pilots[0].collision.collided() {
            contacts += 1;
            let (mx, mz) = (f64::from(at.x - last.x), f64::from(at.z - last.z));
            slid += (mx * along[0] + mz * along[1]).abs() / 100.0;
        }
        last = at;
    }
    (past, rose, contacts, slid)
}

/// **A Mech walking into a cliff stops and slides** (R9; the owner's T4 (c):
/// "they block Mechs"). On `bet1scn1` at strength 20, the player's Mech is
/// put 30 m below the nearest cliff to its spawn and driven at it at full
/// throttle, square on and 30° off: on recipe 6 it never gets more than a
/// few metres past the riser's line nor climbs it (its swept query meets the
/// riser as a wall, past the ground contact's 45°), it meets it as a world
/// contact, and the oblique walk slides along the face, as at any wall. The
/// control: on recipe 5, where no cliff stands, the same walk crosses the
/// line by tens of metres.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn a_mech_walking_into_a_cliff_stops_and_slides() {
    let bytes = archive();
    let scene = "bet1scn1";
    let (inputs, class) = scene_inputs(&bytes, scene);
    let six = relief(scene, &inputs, class, Recipe::V6, Features::DEFAULT);
    let spawn = inputs.spawns[0];
    let (riser, up) = a_riser_near_the_player(&six, spawn);
    println!(
        "{scene}: a riser at ({:.0}, {:.0}), uphill ({:.2}, {:.2}), {:.1} m tall there",
        riser[0],
        riser[1],
        up[0],
        up[1],
        six.cliffs().map_or(0.0, |c| c.height()) / 100.0
    );
    for angle in [0.0, 30.0] {
        let (past, rose, contacts, slid) = walk_at_a_riser(&bytes, Recipe::V6, riser, up, angle);
        println!(
            "  recipe 6, {angle}° off: got {past:.1} m past the line, rose {rose:.1} m, {contacts} contact ticks, slid {slid:.1} m along it"
        );
        assert!(past < 6.0, "it walked {past:.1} m past the riser");
        assert!(contacts > 50, "held against it: {contacts} ticks");
        if angle > 0.0 {
            assert!(slid > 5.0, "the oblique walk slid {slid:.1} m");
        }
        let (control, _, _, _) = walk_at_a_riser(&bytes, Recipe::V5, riser, up, angle);
        println!("  recipe 5 (the control), {angle}° off: got {control:.1} m past the line");
        assert!(control > 20.0, "the control walked {control:.1} m past");
    }
}

/// `bet1scn1` assembled for the player's Mech on recipe 6 at strength 20,
/// standing and powered, as [`walk_at_a_riser`] assembles it.
fn bet1_on_recipe_6(bytes: &[u8]) -> mercs_sim::mission_runtime::MissionRuntime {
    let scene = "bet1scn1";
    let resources = assembly::bwd_resources(bytes);
    let closure = assembly::closure_of(&resources, scene);
    let groups = mercs_assets::groups::assemble(&closure, |_| None);
    let mut ins = stand_ins();
    ins.ground_relief = true;
    let (mut runtime, report) = assembly::assemble(bytes, &closure, &groups, &catalog, ins)
        .expect("the scene should assemble");
    mercs_app::geometry::measure_actors(bytes, &mut runtime, &report);
    let scene_world = world::assemble(bytes, &closure);
    scene_world.install(&mut runtime, &report.statics);
    let names = closure.iter().map(|(name, _)| name.as_str());
    mercs_app::relief_install::install_sharing_shaped(
        &scene_world,
        &mut runtime,
        scene,
        names,
        20.0,
        Recipe::V6,
        Features::DEFAULT,
    )
    .expect("the relief");
    runtime.pilots[0].mech.power = mercs_sim::movement::PowerState::default();
    runtime
}

/// One tick of a fall: the Mech's height, its vertical velocity (units a
/// tick) and whether it was supported.
#[derive(Debug, Clone, Copy)]
struct FallTick {
    y: f32,
    vy: f32,
    supported: bool,
    /// How far past the riser's line, along the uphill direction, in units.
    along: f32,
}

/// **The player's Mech walked off a cliff's top** at full throttle, square
/// on: from 30 m on the riser's high side, heading downhill, for eight
/// seconds, under the walk-off rule `rule`. Every tick, and the ground where
/// it started.
fn walk_off_a_top(
    bytes: &[u8],
    riser: [f64; 2],
    up: [f64; 2],
    rule: mercs_sim::walk_off::WalkOff,
) -> (f32, Vec<FallTick>) {
    let mut runtime = bet1_on_recipe_6(bytes);
    runtime.walk_off = rule;
    let start = [riser[0] + up[0] * 3_000.0, riser[1] + up[1] * 3_000.0];
    let ground = runtime
        .support
        .height_below(start[0] as f32, start[1] as f32, 1.0e7);
    let place = mercs_sim::movement::Vector3 {
        x: start[0] as f32,
        y: ground,
        z: start[1] as f32,
    };
    runtime.pilots[0].mech.position = place;
    runtime.pilots[0].previous_position = place;
    runtime.pilots[0].mech.heading_degrees = (-up[0]).atan2(-up[1]).to_degrees() as f32;
    let input = mercs_sim::mech::MechInput {
        throttle: 1.0,
        ..mercs_sim::mech::MechInput::default()
    };
    let mut ticks = Vec::new();
    for _ in 0..(8 * 181) {
        runtime.step(&input);
        let mech = &runtime.pilots[0].mech;
        ticks.push(FallTick {
            y: mech.position.y,
            vy: mech.motion_y.velocity,
            supported: mech.supported,
            along: ((f64::from(mech.position.x) - riser[0]) * up[0]
                + (f64::from(mech.position.z) - riser[1]) * up[1]) as f32,
        });
    }
    (ground, ticks)
}

/// **A jump's descent from `height` over the riser's low side**, on the
/// same map: the player's Mech held at its apex, its fuel spent and its
/// thrust off (vertical velocity zero, unsupported), then let fall with the
/// throttle closed until it has stood a second. Every tick, and the ground.
fn jump_descent(bytes: &[u8], riser: [f64; 2], up: [f64; 2], height: f32) -> (f32, Vec<FallTick>) {
    let mut runtime = bet1_on_recipe_6(bytes);
    // A jump's descent, not a spawn: G10's settle (`RULE` 46) would set a
    // Mech placed in the air before the first step straight on its ground.
    runtime.spawn_drop = mercs_sim::spawn_drop::SpawnDrop::Fall;
    let low = [riser[0] - up[0] * 3_000.0, riser[1] - up[1] * 3_000.0];
    let ground = runtime
        .support
        .height_below(low[0] as f32, low[1] as f32, 1.0e7);
    let place = mercs_sim::movement::Vector3 {
        x: low[0] as f32,
        y: ground + height,
        z: low[1] as f32,
    };
    runtime.pilots[0].mech.position = place;
    runtime.pilots[0].previous_position = place;
    runtime.pilots[0].mech.motion_y.position = place.y;
    runtime.pilots[0].mech.motion_y.velocity = 0.0;
    runtime.pilots[0].mech.supported = false;
    runtime.pilots[0].mech.jump_fuel = 0;
    let input = mercs_sim::mech::MechInput::default();
    let mut ticks = Vec::new();
    let mut standing = 0;
    for _ in 0..(20 * 181) {
        runtime.step(&input);
        let mech = &runtime.pilots[0].mech;
        ticks.push(FallTick {
            y: mech.position.y,
            vy: mech.motion_y.velocity,
            supported: mech.supported,
            along: ((f64::from(mech.position.x) - riser[0]) * up[0]
                + (f64::from(mech.position.z) - riser[1]) * up[1]) as f32,
        });
        if mech.supported {
            standing += 1;
            if standing > 181 {
                break;
            }
        }
    }
    (ground, ticks)
}

/// The descent of a fall: the ticks from the first `start` takes to the
/// first back within a unit of `floor`, each with its drop in units.
fn descent(
    ticks: &[FallTick],
    floor: f32,
    start: impl Fn(&FallTick) -> bool,
) -> Vec<(usize, FallTick, f32)> {
    let mut out = Vec::new();
    let Some(first) = ticks.iter().position(start) else {
        return out;
    };
    for i in first.max(1)..ticks.len() {
        out.push((i, ticks[i], ticks[i - 1].y - ticks[i].y));
        if ticks[i].y <= floor + 1.0 {
            break;
        }
    }
    out
}

/// The vertical velocities of a fall from its first tick of descent (the
/// first whose vertical velocity is below zero) to its landing (the first
/// supported tick after that), each tick's.
fn fall_velocities(ticks: &[FallTick]) -> Vec<f32> {
    let Some(first) = ticks.iter().position(|t| t.vy < 0.0) else {
        return Vec::new();
    };
    ticks[first..]
        .iter()
        .take_while(|t| !t.supported)
        .map(|t| t.vy)
        .collect()
}

/// **A Mech that walks off a cliff's top falls by the map's gravity, as
/// after a jump** (V10; the owner's Q3 of stage 5). On `bet1scn1`'s recipe
/// 6 at 20, the player's Mech walks off the nearest riser's top at full
/// throttle, square on, and falls; a jump's descent from the same height
/// over the low side (fuel spent, thrust off, from rest) is the reference.
/// Under [`mercs_sim::walk_off::WalkOff::Fall`] the walk-off leaves the
/// ground at the face and its vertical velocity is the jump's on every tick
/// of the fall, to its landing; the control, the rule before `RULE` version
/// 32 ([`mercs_sim::walk_off::WalkOff::Follow`]), holds it to the face,
/// supported, with no vertical velocity at all. Prints the per-tick table
/// the performance measurements quotes.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn a_walk_off_falls_as_a_jump_s_descent() {
    use mercs_sim::walk_off::WalkOff;
    let bytes = archive();
    let scene = "bet1scn1";
    let (inputs, class) = scene_inputs(&bytes, scene);
    let six = relief(scene, &inputs, class, Recipe::V6, Features::DEFAULT);
    let (riser, up) = a_riser_near_the_player(&six, inputs.spawns[0]);
    println!(
        "{scene}: a riser at ({:.0}, {:.0}), uphill ({:.2}, {:.2}); gravity {:.5} units a tick squared",
        riser[0],
        riser[1],
        up[0],
        up[1],
        bet1_on_recipe_6(&bytes).pilots[0].mech.gravity.magnitude()
    );
    let mut tables = Vec::new();
    for rule in [WalkOff::Follow, WalkOff::Fall] {
        let (top, walk) = walk_off_a_top(&bytes, riser, up, rule);
        let floor = walk.last().map_or(top, |t| t.y);
        let height = top - floor;
        // From 10 m short of the riser's line to the low ground.
        let walked = descent(&walk, floor, |t| t.along < 1_000.0);
        let supported = walked.iter().filter(|(_, t, _)| t.supported).count();
        let first_drop = walked.iter().position(|(_, _, d)| *d > 1.0).unwrap_or(0);
        let dropping = walked.len() - first_drop;
        println!(
            "{rule:?}: the walk started at {top:.0} and ended at {floor:.0}, a drop of {:.1} m: {dropping} ticks from its first drop to the low ground, supported on {supported} of the {} from 10 m short of the line",
            height / 100.0,
            walked.len(),
        );
        tables.push((rule, height, walked, fall_velocities(&walk)));
    }
    let height = tables[1].1;
    let (low, jump) = jump_descent(&bytes, riser, up, height);
    let fell = descent(&jump, low, |_| true);
    let jump_fall = fall_velocities(&jump);
    println!(
        "jump's descent from {:.1} m: {} ticks to the low ground",
        height / 100.0,
        fell.len()
    );
    println!(
        "  k | Follow (before): vy, drop, supported | Fall (after): vy, drop, supported | jump: vy, drop, supported"
    );
    let row = |rows: &[(usize, FallTick, f32)], k: usize| {
        rows.get(k).map_or_else(
            || format!("{:>23}", "-"),
            |(_, t, d)| format!("{:7.2} {:7.2} {:>7}", t.vy, d, t.supported),
        )
    };
    let longest = tables
        .iter()
        .map(|(_, _, w, _)| w.len())
        .chain(std::iter::once(fell.len()))
        .max()
        .unwrap_or(0);
    for k in 0..longest {
        if k < 30 || k % 10 == 0 || k + 1 == longest {
            println!(
                "{k:4} | {} | {} | {}",
                row(&tables[0].2, k),
                row(&tables[1].2, k),
                row(&fell, k)
            );
        }
    }

    // The control: the band held the Mech to the face.
    let (_, _, before, before_fall) = &tables[0];
    let held = before.iter().filter(|(_, t, _)| t.supported).count();
    assert!(
        held * 10 >= before.len() * 9,
        "before: supported on {held} of {} ticks",
        before.len()
    );
    assert!(
        before_fall.len() < 5,
        "before: it never fell ({} ticks of fall)",
        before_fall.len()
    );
    // Under the rule: it fell, tick for tick as the jump's descent did.
    let (_, _, _, after_fall) = &tables[1];
    assert!(
        after_fall.len() > 100,
        "after: {} ticks of fall",
        after_fall.len()
    );
    let common = after_fall.len().min(jump_fall.len());
    assert!(common > 100, "{common} ticks in common");
    for k in 0..common {
        assert!(
            (after_fall[k] - jump_fall[k]).abs() < 1e-3,
            "tick {k} of the fall: walk-off {} against the jump's {}",
            after_fall[k],
            jump_fall[k]
        );
    }
    println!(
        "fall: walk-off {} ticks, jump {} ticks, the same vertical velocity on the {common} they share (the jump lands at the band's metre, the walk-off on the ground)",
        after_fall.len(),
        jump_fall.len()
    );
}

/// One walk-off's first fall: where it left the top (its last supported
/// tick, along the uphill direction), where it landed, the ticks it fell,
/// the height it fell, and the Mech's collision radius and vertical extent.
struct SlowWalkOff {
    edge: f32,
    landed: f32,
    ticks: usize,
    fell: f32,
    radius: f32,
    extent: f32,
}

/// **A slow walk-off off the riser, dropped and pushed** (`RULE` 93, ADR
/// 0128), in the whole runtime (the relief's support and the world's swept
/// collision): the player's Mech walks off the riser's top at `throttle`
/// from 8 m back under the walk-off push `push`, to its first landing.
fn walk_off_slowly(
    bytes: &[u8],
    riser: [f64; 2],
    up: [f64; 2],
    throttle: f32,
    push: mercs_sim::walkoff_push::WalkOffPush,
) -> Option<SlowWalkOff> {
    let mut runtime = bet1_on_recipe_6(bytes);
    runtime.walkoff_push = push;
    let start = [riser[0] + up[0] * 800.0, riser[1] + up[1] * 800.0];
    let ground = runtime
        .support
        .height_below(start[0] as f32, start[1] as f32, 1.0e7);
    let place = mercs_sim::movement::Vector3 {
        x: start[0] as f32,
        y: ground,
        z: start[1] as f32,
    };
    runtime.pilots[0].mech.position = place;
    runtime.pilots[0].previous_position = place;
    runtime.pilots[0].mech.heading_degrees = (-up[0]).atan2(-up[1]).to_degrees() as f32;
    let radius = runtime.pilots[0].mech.spec.collision_radius;
    let extent = runtime.pilots[0].mech.spec.vertical_extent;
    let input = mercs_sim::mech::MechInput {
        throttle,
        ..mercs_sim::mech::MechInput::default()
    };
    let along = |m: &mercs_sim::mech::MechState| {
        ((f64::from(m.position.x) - riser[0]) * up[0]
            + (f64::from(m.position.z) - riser[1]) * up[1]) as f32
    };
    let mut left: Option<(f32, f32, usize)> = None;
    let mut last = (along(&runtime.pilots[0].mech), place.y);
    for tick in 0..(40 * 181) {
        runtime.step(&input);
        let mech = &runtime.pilots[0].mech;
        match left {
            None if !mech.supported => left = Some((last.0, last.1, tick)),
            None => last = (along(mech), mech.position.y),
            Some((edge, top, at)) if mech.supported => {
                return Some(SlowWalkOff {
                    edge,
                    landed: along(mech),
                    ticks: tick - at,
                    fell: top - mech.position.y,
                    radius,
                    extent,
                });
            }
            Some(_) => {}
        }
    }
    None
}

/// **A slow walk-off down bet1's riser** (`RULE` 93, ADR 0128), in the
/// whole runtime. The riser is recipe 6's 74-degree face, not a sheer one:
/// a slow Mech walking off its top falls only until it meets the face below
/// (a hop shorter than its own vertical extent), so the push, which only a
/// face that tall takes, leaves it exactly where the original's drop does;
/// a hop that tall would be pushed out, never nearer.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn a_slow_walk_off_down_the_riser_is_pushed_only_off_a_tall_face() {
    use mercs_sim::walkoff_push::WalkOffPush;
    let bytes = archive();
    let scene = "bet1scn1";
    let (inputs, class) = scene_inputs(&bytes, scene);
    let six = relief(scene, &inputs, class, Recipe::V6, Features::DEFAULT);
    let (riser, up) = a_riser_near_the_player(&six, inputs.spawns[0]);
    for throttle in [0.1_f32, 0.15, 0.25, 0.5] {
        let was = walk_off_slowly(&bytes, riser, up, throttle, WalkOffPush::Recovered)
            .expect("the dropped walk-off lands");
        let now = walk_off_slowly(&bytes, riser, up, throttle, WalkOffPush::Clear)
            .expect("the pushed walk-off lands");
        println!(
            "throttle {throttle}: left the top at {:.0}; dropped: fell {:.0} over {} ticks, landed {:.0} past the edge; pushed: fell {:.0} over {} ticks, landed {:.0} past it; collision radius {:.0}, vertical extent {:.0}",
            was.edge,
            was.fell,
            was.ticks,
            was.edge - was.landed,
            now.fell,
            now.ticks,
            now.edge - now.landed,
            was.radius,
            was.extent,
        );
        assert_eq!(was.edge, now.edge, "the walk to the edge is the same");
        if was.fell < mercs_sim::walkoff_push::least_drop(was.extent) {
            assert_eq!(was.landed, now.landed, "a hop is not pushed");
        } else {
            assert!(
                now.edge - now.landed >= was.edge - was.landed - 0.5,
                "pushed lands no nearer"
            );
        }
    }
}
