//! **`RULE` 109 over every path task of the archive** (ADR 0220): which
//! paths fly, what each is lifted by, and each lifted one flown tick by tick
//! with the rule on against the authored path, its node measured over the
//! terrain under its footprint.
//!
//! ```text
//! MERCS_PRJ=".../MW2.PRJ" cargo test -p mercs-app --release --test integration path_clearance:: -- --ignored --nocapture
//! ```
//!
//! What the census must show: the three paths authored through a terrain
//! sheet are lifted clear (`dou1scn1`'s and `dom1scn1`'s carrier,
//! `lut4scn1`'s first fighter); everything that drives, sinks or sweeps
//! under cover is left where it was authored; a craft authored standing on
//! a sheet stands there.

use crate::common::{archive, stand_ins};
use mercs_app::world;
use mercs_assets::mission_runtime as assembly;
use mercs_sim::path_clearance::{CONTACT, Flight, PathClearance};
use mercs_sim::path_motion::{MovingPlacement, PathRepairs};
use mercs_sim::support::SupportSurface;

fn catalog(class: u32) -> Option<mercs_sim::weapons::WeaponClass> {
    mercs_sim::weapon_catalog::class(class)
}

/// How far the node stands over the highest terrain under its footprint:
/// the centre and two rings of eight. Infinite over no terrain.
fn clearance(support: &SupportSurface, node: [f64; 3], radius: f64) -> f64 {
    let mut top = f64::NEG_INFINITY;
    let mut ask = |x: f64, z: f64| {
        if let Some(height) = support.terrain_top(x as f32, z as f32) {
            top = top.max(f64::from(height));
        }
    };
    ask(node[0], node[2]);
    for ring in [0.5, 1.0] {
        for step in 0..8 {
            let angle = f64::from(step) * std::f64::consts::FRAC_PI_4;
            ask(
                node[0] + radius * ring * angle.cos(),
                node[2] + radius * ring * angle.sin(),
            );
        }
    }
    node[1] - top
}

/// What one flight of a task measured.
#[derive(Debug, Clone, Copy)]
struct Flown {
    /// The least clearance over the terrain under the footprint, and the
    /// tick and place of it.
    least: f64,
    least_tick: i32,
    least_at: [f64; 3],
    /// Ticks with any part of the footprint's terrain over the node.
    ticks_under: i32,
    /// The greatest lift, and the greatest change of lift in one tick.
    lift: f64,
    lift_step: f64,
    ticks: i32,
}

/// One row of a flight's trace, every [`TRACE_EVERY`] ticks: the tick, the
/// node's place, and its clearance over the terrain under its footprint.
type Row = (i32, [f64; 3], f64);

/// A tenth of a second.
const TRACE_EVERY: i32 = 18;

/// Fly one task alone to its end and `on` ticks past it, the fly-on asked
/// as the runtime asks it.
fn fly(task: &MovingPlacement, support: &SupportSurface, held: bool, on: i32) -> (Flown, Vec<Row>) {
    let mut rows = Vec::new();
    let mut task = task.clone();
    task.holds_clearance = held;
    let node = task.load_inverse.orthogonal_inverse().apply([0.0; 3]);
    let radius = task
        .clearance
        .as_ref()
        .map_or(0.0, |profile| profile.radius);
    let repairs = PathRepairs::Corrected;
    let mut flown = Flown {
        least: f64::INFINITY,
        least_tick: 0,
        least_at: [0.0; 3],
        ticks_under: 0,
        lift: 0.0,
        lift_step: 0.0,
        ticks: 0,
    };
    let mut last_lift: Option<f64> = None;
    let mut past = 0;
    let mut now = 0;
    // A loop never ends: one lap and a little.
    let lap: i32 = task.motion.points().iter().map(|p| p.duration.max(0)).sum();
    while past < on && now < lap.saturating_add(on).saturating_add(2) {
        now += 1;
        let moved = task.step(now, repairs)
            || (task.motion.ended()
                && task.fly_on(
                    now,
                    |p| f64::from(support.height_below(p[0] as f32, p[2] as f32, p[1] as f32)),
                    repairs,
                ));
        if task.motion.ended() || task.motion.progress().is_some_and(|(_, f)| f > 1.0) {
            past += 1;
        }
        if !moved {
            continue;
        }
        let at = task.carried.apply(node);
        let clear = clearance(support, at, radius);
        if clear < flown.least {
            flown.least = clear;
            flown.least_tick = now;
            flown.least_at = at;
        }
        if clear < 0.0 {
            flown.ticks_under += 1;
        }
        flown.lift = flown.lift.max(task.lift);
        if let Some(last) = last_lift {
            flown.lift_step = flown.lift_step.max((task.lift - last).abs());
        }
        last_lift = Some(task.lift);
        flown.ticks = now;
        if now % TRACE_EVERY == 0 {
            rows.push((now, at, clear));
        }
    }
    (flown, rows)
}

/// What a task's own hull measured over a flight.
#[derive(Debug, Clone, Copy)]
struct Hull {
    /// The least height of any collider vertex over the terrain under it,
    /// and when and where; infinite where no vertex was ever over terrain.
    least: f64,
    least_tick: i32,
    least_at: [f64; 3],
    /// Samples with a vertex under the terrain at all, and by more than
    /// [`CONTACT`].
    under: usize,
    deep: usize,
    sampled: usize,
    vertices: usize,
}

/// **A task's hull against the terrain**: flown alone to its end and `on`
/// ticks past it, every third tick, every vertex of its colliders (the
/// shadow sheet's left out) where the transform carries it.
fn hull_flight(task: &MovingPlacement, support: &SupportSurface, held: bool, on: i32) -> Hull {
    let mut task = task.clone();
    task.holds_clearance = held;
    let points: Vec<[f64; 3]> = task
        .colliders
        .iter()
        .filter(|collider| !collider.grounded)
        .flat_map(|collider| collider.points.iter().copied())
        .collect();
    let repairs = PathRepairs::Corrected;
    let mut hull = Hull {
        least: f64::INFINITY,
        least_tick: 0,
        least_at: [0.0; 3],
        under: 0,
        deep: 0,
        sampled: 0,
        vertices: points.len(),
    };
    let lap: i32 = task.motion.points().iter().map(|p| p.duration.max(0)).sum();
    let (mut past, mut now) = (0, 0);
    while past < on && now < lap.saturating_add(on).saturating_add(2) {
        now += 1;
        let moved = task.step(now, repairs)
            || (task.motion.ended()
                && task.fly_on(
                    now,
                    |p| f64::from(support.height_below(p[0] as f32, p[2] as f32, p[1] as f32)),
                    repairs,
                ));
        if task.motion.ended() || task.motion.progress().is_some_and(|(_, f)| f > 1.0) {
            past += 1;
        }
        if !moved || now % 3 != 0 {
            continue;
        }
        hull.sampled += 1;
        let mut least = f64::INFINITY;
        let mut at = [0.0; 3];
        for point in &points {
            let q = task.carried.apply(*point);
            if let Some(top) = support.terrain_top(q[0] as f32, q[2] as f32) {
                let over = q[1] - f64::from(top);
                if over < least {
                    least = over;
                    at = q;
                }
            }
        }
        if least < 0.0 {
            hull.under += 1;
        }
        if least < -CONTACT {
            hull.deep += 1;
        }
        if least < hull.least {
            hull.least = least;
            hull.least_tick = now;
            hull.least_at = at;
        }
    }
    hull
}

/// **A lifted path's whole flight as a table** (`CLEARANCE_TRACE_OUT` names
/// a folder): every tenth of a second, where the node is held and as
/// authored, and the terrain under its footprint (the node's height less its
/// clearance; empty over none). For the chart in ADR 0220's evidence.
fn write_trace(name: &str, held: &[Row], authored: &[Row]) {
    let Ok(folder) = std::env::var("CLEARANCE_TRACE_OUT") else {
        return;
    };
    let mut text = String::from("tick,x,z,held_y,authored_y,terrain_y,held_clear,authored_clear\n");
    for ((tick, at, clear), (_, was, was_clear)) in held.iter().zip(authored) {
        let terrain = if was_clear.is_finite() {
            format!("{:.1}", was[1] - was_clear)
        } else {
            String::new()
        };
        let number = |v: f64| {
            if v.is_finite() {
                format!("{v:.1}")
            } else {
                String::new()
            }
        };
        text.push_str(&format!(
            "{tick},{:.1},{:.1},{:.1},{:.1},{terrain},{},{}\n",
            at[0],
            at[2],
            at[1],
            was[1],
            number(*clear),
            number(*was_clear),
        ));
    }
    let path = std::path::Path::new(&folder).join(format!("{name}.csv"));
    std::fs::create_dir_all(&folder).expect("the folder");
    std::fs::write(&path, text).expect("the table");
    println!("clearance: wrote {}", path.display());
}

#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn every_path_task_under_the_clearance_rule() {
    let bytes = archive();
    let resources = assembly::bwd_resources(&bytes);
    let scenes = assembly::mission_scenes(&resources);
    let mut tasks = 0usize;
    let mut by_flight = std::collections::BTreeMap::<String, usize>::new();
    let mut lifted = Vec::new();
    let mut exempt: Vec<(String, Hull)> = Vec::new();
    let mut slowest = (0.0f64, String::new());
    for scene in &scenes {
        let closure = assembly::closure_of(&resources, scene);
        let built = world::assemble(&bytes, &closure);
        if built.path_tasks.is_empty() {
            continue;
        }
        let groups = mercs_assets::groups::assemble(&closure, |_| None);
        let Some((mut runtime, report)) =
            assembly::assemble(&bytes, &closure, &groups, &catalog, stand_ins())
        else {
            println!("clearance: {scene}: no runtime");
            continue;
        };
        built.install(&mut runtime, &report.statics);
        runtime.path_clearance = PathClearance::Held;
        let began = std::time::Instant::now();
        let made = runtime.prepare_path_clearance();
        let took = began.elapsed().as_secs_f64() * 1e3;
        assert_eq!(made, runtime.path_tasks.len());
        assert_eq!(runtime.prepare_path_clearance(), 0, "made once");
        if took > slowest.0 {
            slowest = (took, scene.clone());
        }
        println!(
            "clearance: {scene}: {} tasks, profiles in {took:.1} ms",
            runtime.path_tasks.len()
        );
        for (task, authored) in runtime.path_tasks.iter().zip(&built.path_tasks) {
            tasks += 1;
            let profile = task.clearance.as_ref().expect("made");
            *by_flight
                .entry(format!("{:?}", profile.flight))
                .or_default() += 1;
            let grounded = task.colliders.iter().filter(|c| c.grounded).count();
            let least_margin = profile
                .margins
                .iter()
                .copied()
                .fold(f64::INFINITY, f64::min);
            println!(
                "clearance: {scene} {}#{} {:?} {} points: {:?}, radius {:.1} m, least margin {:.1} m, \
                 terrain over the node at worst {:.1} m, greatest lift {:.1} m at {:.0} m along, \
                 {:.0} m lifted of {:.0} m, {} queries, {grounded} grounded",
                authored.resource,
                authored.key,
                authored.mode,
                authored.points.len(),
                profile.flight,
                profile.radius / 100.0,
                least_margin / 100.0,
                profile.deepest / 100.0,
                profile.greatest / 100.0,
                profile.greatest_at / 100.0,
                profile.lifted / 100.0,
                profile.length() / 100.0,
                profile.samples,
            );
            if profile.flight != Flight::Lifted {
                assert_eq!(profile.greatest, 0.0);
                assert!(profile.margins.is_empty());
                // **An exempt flyer does not actually collide** (the owner,
                // of the rule's exceptions: "as long as they don't actually
                // collide"): its own hull, every vertex of its colliders,
                // against the terrain, along its whole flight.
                if profile.flight == Flight::Clear {
                    let hull = hull_flight(task, &runtime.support, false, 181 * 30);
                    println!(
                        "clearance: {scene} {}#{} HULL as authored, {} vertices, {} ticks sampled: least \
                         {:.1} m over the terrain at tick {} ({:.0}, {:.0}, {:.0}); under it on {} samples, \
                         by more than {:.0} m on {}",
                        authored.resource,
                        authored.key,
                        hull.vertices,
                        hull.sampled,
                        hull.least / 100.0,
                        hull.least_tick,
                        hull.least_at[0],
                        hull.least_at[1],
                        hull.least_at[2],
                        hull.under,
                        CONTACT / 100.0,
                        hull.deep,
                    );
                    exempt.push((
                        format!("{scene} {}#{}", authored.resource, authored.key),
                        hull,
                    ));
                }
                continue;
            }
            assert!(profile.greatest > 0.0 && profile.deepest > 500.0);
            // Flown: to its end and 60 s on, held and as authored.
            let on = 181 * 60;
            let (held, held_rows) = fly(task, &runtime.support, true, on);
            let (control, control_rows) = fly(task, &runtime.support, false, on);
            write_trace(
                &format!("{scene}-{}-{}", authored.resource, authored.key),
                &held_rows,
                &control_rows,
            );
            println!(
                "clearance: {scene} {}#{} flown {} ticks: HELD least clearance {:.1} m at tick {} \
                 ({:.0}, {:.0}, {:.0}), {} ticks under the surface, greatest lift {:.1} m, \
                 greatest change in a tick {:.3} m; AUTHORED least clearance {:.1} m at tick {} \
                 ({:.0}, {:.0}, {:.0}), {} ticks ({:.1} s) under the surface",
                authored.resource,
                authored.key,
                held.ticks,
                held.least / 100.0,
                held.least_tick,
                held.least_at[0],
                held.least_at[1],
                held.least_at[2],
                held.ticks_under,
                held.lift / 100.0,
                held.lift_step / 100.0,
                control.least / 100.0,
                control.least_tick,
                control.least_at[0],
                control.least_at[1],
                control.least_at[2],
                control.ticks_under,
                f64::from(control.ticks_under) / 181.0,
            );
            assert_eq!(control.lift, 0.0);
            // The same of its hull: every collider vertex against the terrain.
            let hull_held = hull_flight(task, &runtime.support, true, on);
            let hull_authored = hull_flight(task, &runtime.support, false, on);
            println!(
                "clearance: {scene} {}#{} HULL, {} vertices: HELD least {:.1} m over the terrain, under it \
                 on {} of {} samples; AUTHORED least {:.1} m, under it on {} samples",
                authored.resource,
                authored.key,
                hull_held.vertices,
                hull_held.least / 100.0,
                hull_held.under,
                hull_held.sampled,
                hull_authored.least / 100.0,
                hull_authored.under,
            );
            assert_eq!(
                hull_held.under, 0,
                "{scene}: a lifted hull under the terrain"
            );
            lifted.push((
                format!("{scene} {}#{}", authored.resource, authored.key),
                profile.greatest,
                least_margin,
                held,
                control,
            ));
        }
    }
    println!("clearance: {tasks} path tasks: {by_flight:?}");
    // The exempt flyers whose own hull meets the terrain, the deepest first.
    exempt.sort_by(|a, b| a.1.least.total_cmp(&b.1.least));
    let touching: Vec<&(String, Hull)> = exempt.iter().filter(|(_, hull)| hull.under > 0).collect();
    println!(
        "clearance: {} flyers are left as authored; the hulls of {} of them have a vertex under the terrain at some sample",
        exempt.len(),
        touching.len()
    );
    for (name, hull) in &touching {
        println!(
            "clearance: EXEMPT AND TOUCHING {name}: a vertex {:.1} m under the terrain at tick {} ({:.0}, {:.0}, {:.0}); under on {} of {} samples, by more than {:.0} m on {}",
            -hull.least / 100.0,
            hull.least_tick,
            hull.least_at[0],
            hull.least_at[1],
            hull.least_at[2],
            hull.under,
            hull.sampled,
            CONTACT / 100.0,
            hull.deep
        );
    }
    // The owner's condition for the exceptions: "as long as they don't
    // actually collide". None of their hulls is in the terrain by more than
    // a craft standing on its apron is.
    for (name, hull) in &exempt {
        assert_eq!(
            hull.deep, 0,
            "{name}: an exempt flyer's hull in the terrain"
        );
    }
    println!(
        "clearance: the slowest scene's profiles took {:.1} ms ({})",
        slowest.0, slowest.1
    );
    for (name, greatest, margin, held, control) in &lifted {
        println!(
            "clearance: LIFTED {name}: by up to {:.1} m; least margin {:.1} m; held {:.1} m clear at worst, authored {:.1} m",
            greatest / 100.0,
            margin / 100.0,
            held.least / 100.0,
            control.least / 100.0
        );
        // Held, the node is never under the terrain under its footprint by
        // more than a point of it was authored to stand.
        assert!(
            held.least >= margin.min(0.0) - 1.0,
            "{name}: {held:?} against a least margin of {margin}"
        );
    }
    let names: Vec<&str> = lifted.iter().map(|(name, ..)| name.as_str()).collect();
    for expected in [
        "dou1scn1 DOU1ARE2#1",
        "dom1scn1 DOM1ARE3#1",
        "lut4scn1 LUT4ARE3#1",
    ] {
        assert!(names.contains(&expected), "{expected} is lifted: {names:?}");
    }
    assert_eq!(names.len(), 3, "and nothing else is: {names:?}");
    for (name, _, _, held, _) in &lifted {
        assert_eq!(held.ticks_under, 0, "{name}");
    }
}
