//! **The river, as pictures** (item 11, rivers on green maps):
//! `--probe river-review` renders recipe 7's river from cameras chosen
//! along its own course, headless through the client's own frame, as
//! `ground-review` renders the relief: at the course's point nearest the
//! player's spawn, from a Mech's eye on the bank looking downstream, from
//! above looking along it, and across it from the far side's valley; and
//! where the valley is widest within 2 km, from above; the nearest lake
//! from either shore; and an AI Mech set wading in the river.
//!
//! Written into `MERCS_RENDER_OUT` (a fresh folder) as `river-<name>.png`;
//! it checks only that each view was written. Needs the ground detail on
//! (`MERCS_RELIEF=<strength>` or the Gameplay row) and a scene whose
//! course recipe 7 commits (`mercs_terrain::rivers::COURSES`).

use super::ground_review::{View, render};
use crate::Client;
use mercs_render::math::Vec3;

/// A Mech's eye over the ground: 10 m.
const EYE: f32 = 1_000.0;
/// The widest valley is looked for within 2 km of the spawn's point.
const NEAR: f64 = 200_000.0;

pub fn run(client: &mut Client) -> (usize, usize) {
    let Some(mut asked) = views(client) else {
        println!("river review: no river here (recipe 7 and a scene with a course)");
        return (0, 0);
    };
    asked.extend(wading(client));
    asked.extend(splashes(client));
    render(client, &asked, "river")
}

/// **Shots and a landing into the water** (item 11's splashes): a row
/// along the river 120 m downstream of the spawn's point, 25 m apart, a
/// machine gun's, a laser's, an autocannon's, an LRM's and an Arrow IV's,
/// and a jump's landing, each thrown 0.3 s before the frame; seen from the
/// bank 60 m off.
fn splashes(client: &mut Client) -> Option<View> {
    let rivers = client
        .relief_ground
        .as_ref()?
        .terrain()
        .relief
        .rivers()?
        .clone();
    let points = rivers.points();
    let me = client.runtime.pilots[0].mech.position;
    let near = |p: [f64; 2]| (p[0] - f64::from(me.x)).hypot(p[1] - f64::from(me.z));
    let k =
        (1..points.len() - 20).min_by(|&a, &b| near(points[a]).total_cmp(&near(points[b])))? + 6;
    let tick = client.runtime.tick;
    let sizes = [
        crate::wading::shot_splash(5, true),
        crate::wading::shot_splash(1, false),
        crate::wading::shot_splash(5, false),
        crate::wading::shot_splash(4, false),
        crate::wading::shot_splash(10, false),
        (900.0, 450.0, 1.0, 1.0),
    ];
    let mut middle = [0.0f64; 3];
    for (n, (width, height, _, _)) in sizes.iter().enumerate() {
        let p = points[k + n];
        let level = rivers.water(p[0], p[1])?;
        client
            .wading
            .throw([p[0], level, p[1]], *width, *height, tick - 54);
        if n == 2 {
            middle = [p[0], level, p[1]];
        }
    }
    let (a, b) = (points[k + 1], points[k + 4]);
    let length = (b[0] - a[0]).hypot(b[1] - a[1]);
    let (tx, tz) = ((b[0] - a[0]) / length, (b[1] - a[1]) / length);
    #[allow(clippy::cast_possible_truncation)]
    Some(View {
        name: "splashes",
        eye: Vec3::new(
            (middle[0] - tz * 6_000.0) as f32,
            middle[1] as f32 + 1_200.0,
            (middle[2] + tx * 6_000.0) as f32,
        ),
        target: Vec3::new(middle[0] as f32, middle[1] as f32 + 300.0, middle[2] as f32),
        what: "a machine gun's, a laser's, an autocannon's, an LRM's and an Arrow IV's splash and a jump's landing, upstream to downstream, 0.3 s after each".to_owned(),
    })
}

/// **A Mech wading** (item 11's spray): the first intact AI Mech set in the
/// river 60 m downstream of the spawn's point, walking along it at about
/// 38 km/h, seen from the bank 35 m off. Its spray is drawn from the clock,
/// so the still needs no step.
fn wading(client: &mut Client) -> Option<View> {
    let rivers = client
        .relief_ground
        .as_ref()?
        .terrain()
        .relief
        .rivers()?
        .clone();
    let points = rivers.points();
    let me = client.runtime.pilots[0].mech.position;
    let near = |p: [f64; 2]| (p[0] - f64::from(me.x)).hypot(p[1] - f64::from(me.z));
    let k = (1..points.len() - 4).min_by(|&a, &b| near(points[a]).total_cmp(&near(points[b])))? + 3;
    let (a, b) = (points[k - 1], points[k + 1]);
    let length = (b[0] - a[0]).hypot(b[1] - a[1]);
    let (tx, tz) = ((b[0] - a[0]) / length, (b[1] - a[1]) / length);
    #[allow(clippy::cast_possible_truncation)]
    let (x, z) = (points[k][0] as f32, points[k][1] as f32);
    let y = client.runtime.support.height_below(x, z, 1.0e6);
    // Any intact AI Mech: the spray reads its place and speed alone.
    let index = client
        .runtime
        .ai
        .iter()
        .position(|actor| actor.mech.spec.actor_class == 1 && !actor.mech.destroyed)?;
    let mech = &mut client.runtime.ai[index].mech;
    let at = mercs_sim::movement::Vector3 { x, y, z };
    mech.position = at;
    mech.integrated_position = at;
    #[allow(clippy::cast_possible_truncation)]
    {
        mech.heading_degrees = tx.atan2(tz).to_degrees() as f32;
        mech.motion_x.velocity = 4.0 * tx as f32;
        mech.motion_z.velocity = 4.0 * tz as f32;
    }
    #[allow(clippy::cast_possible_truncation)]
    let eye = Vec3::new(
        (f64::from(x) - tz * 3_500.0 - tx * 1_500.0) as f32,
        y + 800.0,
        (f64::from(z) + tx * 3_500.0 - tz * 1_500.0) as f32,
    );
    Some(View {
        name: "wading",
        eye,
        target: Vec3::new(x, y + 300.0, z),
        what: format!(
            "an AI Mech wading at {:.1} m deep, from the bank 35 m off",
            (rivers.water(f64::from(x), f64::from(z)).unwrap_or(0.0) - f64::from(y)) / 100.0
        ),
    })
}

fn views(client: &Client) -> Option<Vec<View>> {
    let terrain = client.relief_ground.as_ref()?.terrain();
    let relief = &terrain.relief;
    let rivers = relief.rivers()?;
    let points = rivers.points();
    let levels = rivers.levels();
    let me = client.runtime.pilots[0].mech.position;
    let spawn = [f64::from(me.x), f64::from(me.z)];
    let distance =
        |p: [f64; 2], q: [f64; 2]| ((p[0] - q[0]).powi(2) + (p[1] - q[1]).powi(2)).sqrt();
    let k = (1..points.len() - 1)
        .min_by(|&a, &b| distance(points[a], spawn).total_cmp(&distance(points[b], spawn)))?;
    let ground = |x: f64, z: f64| relief.height(x, z) as f32;
    // Downstream: the way the level falls (or the course's own way where
    // it is level).
    let downstream = if levels[0] >= levels[levels.len() - 1] {
        1.0
    } else {
        -1.0
    };
    let at = |k: usize, along: f64, side: f64| {
        let (a, b) = (points[k - 1], points[k + 1]);
        let (dx, dz) = (b[0] - a[0], b[1] - a[1]);
        let length = (dx * dx + dz * dz).sqrt();
        let (tx, tz) = (downstream * dx / length, downstream * dz / length);
        let p = points[k];
        // `side` to the left of the flow.
        [p[0] + along * tx - side * tz, p[1] + along * tz + side * tx]
    };
    let water = |k: usize| levels[k] as f32;
    let point = |p: [f64; 2], up: f32| Vec3::new(p[0] as f32, ground(p[0], p[1]) + up, p[1] as f32);
    let on_water = |p: [f64; 2], k: usize| Vec3::new(p[0] as f32, water(k), p[1] as f32);

    let mut views = vec![
        View {
            name: "bank",
            eye: point(at(k, -2_000.0, 2_500.0), EYE),
            target: on_water(at(k, 15_000.0, 0.0), k),
            what: format!(
                "a Mech's eye on the bank 25 m from the course, looking 150 m downstream; the water at {:.1} m",
                levels[k] / 100.0
            ),
        },
        View {
            name: "above",
            eye: point(at(k, -20_000.0, 6_000.0), 6_000.0),
            target: on_water(at(k, 10_000.0, 0.0), k),
            what: "60 m over the valley 200 m upstream, looking down the course".to_owned(),
        },
        View {
            name: "across",
            eye: point(at(k, 0.0, -6_000.0), 2_500.0),
            target: on_water(at(k, 0.0, 0.0), k),
            what: "25 m over the far side, 60 m off, looking across".to_owned(),
        },
    ];
    if let Some(lake) = rivers
        .lakes()
        .iter()
        .min_by(|a, b| distance(a.centre, spawn).total_cmp(&distance(b.centre, spawn)))
    {
        let off = lake.radius * 1.9;
        // From the south-west, and from the north-east, its far shore.
        for (name, side) in [("lake", -1.0), ("lake-far", 1.0)] {
            let eye = [
                lake.centre[0] + side * off * 0.6,
                lake.centre[1] + side * off * 0.8,
            ];
            views.push(View {
                name,
                eye: point(eye, 3_500.0),
                target: Vec3::new(lake.centre[0] as f32, lake.level as f32, lake.centre[1] as f32),
                what: format!(
                    "the lake nearest the spawn, {:.0} m across, its water at {:.1} m, from 35 m up beyond its shore",
                    2.0 * lake.radius / 100.0,
                    lake.level / 100.0
                ),
            });
        }
    }
    let valleys = rivers.valleys();
    if let Some(w) = (1..points.len() - 1)
        .filter(|&w| distance(points[w], spawn) < NEAR)
        .max_by(|&a, &b| valleys[a].total_cmp(&valleys[b]))
    {
        views.push(View {
            name: "widest",
            eye: point(at(w, -25_000.0, 15_000.0), 8_000.0),
            target: on_water(at(w, 0.0, 0.0), w),
            what: format!(
                "the widest valley within 2 km ({:.0} m a side), from 80 m up",
                valleys[w] / 100.0
            ),
        });
    }
    Some(views)
}
