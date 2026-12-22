//! **Where Enhanced's pieces come to rest against the drawn ground** (round
//! six; the owner, round five's flight: "Dirt debris kicked up from ground
//! impacts sometimes comes to rest hovering above terrain relief"; ADR
//! 0104).
//!
//! `MERCS_DEBRIS_REVIEW_REST=slope` (or `1`) with `--probe debris-review
//! <scene>` finds the steepest even relief within 400 m of the start with
//! nothing standing on it (the ground there is the relief's alone), or
//! `=flat` the flattest (the control), or `MERCS_DEBRIS_REVIEW_REST_AT=<x>,<z>`
//! (world metres) a place of the caller's; stands the player 25 m from it
//! along the slope's contour, and lands there a five by five grid of
//! ballistic bursts (code 11, 3 m apart) and a volley of heavy rounds (four
//! AC/20s, two Gauss slugs, two PPCs, four LRMs) for their chunks. Seven
//! seconds after the last, every piece and chunk lying, it writes **the
//! census**: for each, the lowest of its drawn mesh's corners against the
//! drawn ground under that corner (`relief_ground::ReliefGround::drawn_height`
//! where the relief ground is drawn, the simulation's support otherwise),
//! above zero hovering; by kind, its spread, and `rest.csv` in
//! `MERCS_RENDER_OUT` a line a piece. Then close stills: `rest-field.png`
//! across the grid from 8 m, and `rest-worst.png` from 1.6 m at the piece
//! that hovers most (`MERCS_DEBRIS_REVIEW_REST_LOOK=<source>,<n>` names it
//! instead, the census's columns, for the same piece in a second run).
//!
//! **Not one of the probes `all` runs**: it writes pictures and spawns
//! effects.

use mercs_app::input::ActionState;
use mercs_app::runner::Simulation;
use mercs_render::camera::{Placement, ViewMode};
use mercs_render::math::Vec3;
use mercs_sim::movement::Vector3;

use super::debris_review::{Outcome, fire};
use super::helicopter_review::{Pictures, aim, stand};
use crate::Client;

/// The census's lever.
pub const LEVER: &str = "MERCS_DEBRIS_REVIEW_REST";

/// Whether the lever asks for the census.
#[must_use]
pub fn asked() -> bool {
    std::env::var(LEVER).is_ok_and(|v| !v.trim().is_empty() && v.trim() != "0")
}

/// A pair of world metres from a lever, `<x>,<z>`.
fn pair(name: &str) -> Option<[f32; 2]> {
    let text = std::env::var(name).ok()?;
    let parts: Vec<f32> = text
        .split(',')
        .filter_map(|v| v.trim().parse().ok())
        .collect();
    match parts[..] {
        [a, b] => Some([a, b]),
        _ => None,
    }
}

/// **The place**: the steepest (or, `flat`, the flattest) even relief
/// within 400 m of `start`, the ground there the relief's alone; its
/// slope's rise per unit along `x` and `z`.
#[allow(clippy::cast_precision_loss)]
fn place(client: &Client, start: Vector3, flat: bool) -> Option<([f32; 2], [f32; 2])> {
    let support = &client.runtime.support;
    let relief = support.relief()?;
    let slope = |x: f32, z: f32| -> Option<[f32; 2]> {
        let h = |x: f32, z: f32| {
            let y = support.height_below(x, z, 1.0e6);
            // Nothing standing there: the support is the relief's.
            (relief.height_at(x, z)? == y).then_some(y)
        };
        let d = 300.0;
        Some([
            (h(x + d, z)? - h(x - d, z)?) / (2.0 * d),
            (h(x, z + d)? - h(x, z - d)?) / (2.0 * d),
        ])
    };
    let mut best: Option<(f32, [f32; 2], [f32; 2])> = None;
    for i in -20..=20 {
        for j in -20..=20 {
            let (x, z) = (start.x + i as f32 * 2_000.0, start.z + j as f32 * 2_000.0);
            // Even over the grid's reach: the least steep (or, flat, the
            // steepest) of five places 6 m apart.
            let mut each = Vec::new();
            for (dx, dz) in [
                (0.0, 0.0),
                (600.0, 0.0),
                (-600.0, 0.0),
                (0.0, 600.0),
                (0.0, -600.0),
            ] {
                let Some(s) = slope(x + dx, z + dz) else {
                    break;
                };
                each.push(s[0].hypot(s[1]));
            }
            if each.len() < 5 {
                continue;
            }
            let Some(here) = slope(x, z) else {
                continue;
            };
            let score = if flat {
                -each.iter().copied().fold(0.0, f32::max)
            } else {
                each.iter().copied().fold(f32::MAX, f32::min)
            };
            if best.is_none_or(|(s, ..)| score > s) {
                best = Some((score, [x, z], here));
            }
        }
    }
    best.map(|(_, at, s)| (at, s))
}

/// The drawn ground under `(x, z)`: the relief ground's, where it is
/// drawn and the support is the relief's, the support's otherwise.
fn drawn(client: &Client, x: f64, z: f64, over: f64) -> f64 {
    #[allow(clippy::cast_possible_truncation)]
    let (fx, fz, fy) = (x as f32, z as f32, over as f32);
    let support = f64::from(client.runtime.support.height_below(fx, fz, fy));
    let relief = client
        .runtime
        .support
        .relief()
        .and_then(|r| r.height_at(fx, fz));
    match (&client.relief_ground, relief) {
        // (Asked from under the relief, the support answers the plane.)
        (_, Some(r)) if r > fy && support == 0.0 => f64::from(r),
        (Some(ground), Some(r)) if f64::from(r) == support => f64::from(ground.drawn_height(x, z)),
        _ => support,
    }
}

/// A crater's drawn bowl and rim under `(x, z)` (`hardware/craters.wgsl`'s
/// `crater_height_at`, held to the deepest): shading and parallax alone,
/// the ground's geometry untouched.
fn bowl(client: &Client, x: f64, z: f64) -> f64 {
    let mut height = 0.0;
    for c in client.debris.craters() {
        let r = (x - c.at[0]).hypot(z - c.at[1]) / f64::from(c.radius);
        if r > 1.6 {
            continue;
        }
        let depth = f64::from(c.depth);
        if r < 1.0 {
            let s = 1.0 - r * r;
            height -= depth * s * s;
        }
        let e = (r - 1.0) / 0.3;
        height += 0.28 * depth * (-e * e).exp();
    }
    height.max(-f64::from(crate::debris::craters::DEEPEST))
}

/// One piece's line in the census.
struct Line {
    kind: String,
    source: usize,
    n: u32,
    size: f64,
    low: [f64; 3],
    gap: f64,
    gap_support: f64,
    ground_hit: f64,
    ground_here: f64,
    flown: f64,
    bowl: f64,
}

/// **The census**: every piece and chunk lying, its lowest drawn corner
/// against the drawn ground under it.
fn census(client: &Client) -> Vec<Line> {
    let meshes = crate::debris::meshes();
    let tick = client.runtime.tick;
    let mut lines = Vec::new();
    for piece in client.debris.census(tick) {
        let rows = piece.placed.rows;
        let Some((positions, ..)) = meshes.get(piece.placed.mesh as usize) else {
            continue;
        };
        let size = (rows[0][0].powi(2) + rows[1][0].powi(2) + rows[2][0].powi(2)).sqrt();
        let mut gap = f64::MAX;
        let mut gap_support = f64::MAX;
        let mut low = [0.0; 3];
        for p in positions {
            let p = p.map(f64::from);
            let w: [f64; 3] = std::array::from_fn(|i| {
                rows[i][0] * p[0] + rows[i][1] * p[1] + rows[i][2] * p[2] + rows[i][3]
            });
            let under = drawn(client, w[0], w[2], w[1] + 300.0);
            #[allow(clippy::cast_possible_truncation)]
            let support = f64::from(client.runtime.support.height_below(
                w[0] as f32,
                w[2] as f32,
                (w[1] + 300.0) as f32,
            ));
            if w[1] - under < gap {
                gap = w[1] - under;
                low = w;
            }
            gap_support = gap_support.min(w[1] - support);
        }
        let centre = [rows[0][3], rows[1][3], rows[2][3]];
        lines.push(Line {
            kind: piece.kind,
            source: piece.source,
            n: piece.n,
            size,
            low,
            gap,
            gap_support,
            ground_hit: piece.ground,
            ground_here: drawn(client, centre[0], centre[2], centre[1] + 300.0),
            flown: (centre[0] - piece.at[0]).hypot(centre[2] - piece.at[2]),
            bowl: bowl(client, centre[0], centre[2]),
        });
    }
    lines
}

/// The census's spread by kind, a line each, in centimetres.
#[allow(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss
)]
fn report(lines: &[Line]) {
    let mut kinds: Vec<&str> = lines.iter().map(|l| l.kind.as_str()).collect();
    kinds.sort_unstable();
    kinds.dedup();
    kinds.push("all");
    for kind in kinds {
        let mut gaps: Vec<f64> = lines
            .iter()
            .filter(|l| kind == "all" || l.kind == kind)
            .map(|l| l.gap)
            .collect();
        gaps.sort_by(f64::total_cmp);
        let at = |q: f64| gaps[((gaps.len() as f64 - 1.0) * q).round() as usize];
        let over = |cm: f64| gaps.iter().filter(|g| **g > cm).count();
        println!(
            "debris rest: {kind}: {} lying; lowest corner over the drawn ground (cm) min {:.1} p5 {:.1} p50 {:.1} p95 {:.1} p99 {:.1} max {:.1}; hovering over 1 cm {}, 5 cm {}, 20 cm {}, 50 cm {}",
            gaps.len(),
            at(0.0),
            at(0.05),
            at(0.5),
            at(0.95),
            at(0.99),
            at(1.0),
            over(1.0),
            over(5.0),
            over(20.0),
            over(50.0),
        );
    }
    let off_support = lines
        .iter()
        .filter(|l| (l.gap - l.gap_support).abs() > 0.5)
        .count();
    let in_bowls = lines.iter().filter(|l| l.bowl < -1.0).count();
    let deepest = lines.iter().map(|l| l.bowl).fold(0.0, f64::min);
    println!(
        "debris rest: {off_support} of {} lowest corners where the drawn ground and the support differ by over 0.5 cm; {in_bowls} lying over a crater's drawn bowl (deepest {:.1} cm, shading only)",
        lines.len(),
        deepest
    );
}

/// **A close still's camera** at the piece `l`: the lever `name`'s
/// (`<eye x>,<y>,<z>,<at x>,<y>,<z>`, world units, as a first run prints
/// it, so a second run's still is the same view), or one `least` units or
/// more along the contour `(ax, az)` from the middle between the piece's
/// lowest corner and the ground under it, a little above it.
fn close(
    client: &Client,
    name: &str,
    l: &Line,
    (ax, az): (f64, f64),
    least: f64,
) -> ([f64; 3], [f64; 3]) {
    let given: Vec<f64> = std::env::var(name)
        .unwrap_or_default()
        .split(',')
        .filter_map(|v| v.trim().parse().ok())
        .collect();
    if let [ex, ey, ez, tx, ty, tz] = given[..] {
        return ([ex, ey, ez], [tx, ty, tz]);
    }
    let under = drawn(client, l.low[0], l.low[2], l.low[1] + 300.0);
    let at = [
        l.low[0],
        0.5 * (l.low[1] + under.max(l.low[1] - 2_000.0)),
        l.low[2],
    ];
    let reach = least.max(1.3 * (l.low[1] - under).abs());
    // Of eight bearings about it, from the contour round, the one whose
    // sight line to it is clear of the ground with the least lift over a
    // quarter of the reach up.
    let mut eye = [0.0; 3];
    let mut least_lift = f64::MAX;
    for k in 0..8 {
        let turn = f64::from(k) * std::f64::consts::FRAC_PI_4;
        let (c, s) = (turn.cos(), turn.sin());
        let (dx, dz) = (ax * c - az * s, ax * s + az * c);
        let (x, z) = (at[0] + dx * reach, at[2] + dz * reach);
        let base = at[1] + 0.25 * reach;
        // The lift the sight line needs to clear the ground by 30 cm.
        let mut lift: f64 = (drawn(client, x, z, 1.0e6) + 40.0 - base).max(0.0);
        for j in 1..9 {
            let u = f64::from(j) / 12.0;
            let (px, pz) = (x + (at[0] - x) * u, z + (at[2] - z) * u);
            let y = base + (at[1] - base) * u;
            let need = (drawn(client, px, pz, 1.0e6) + 30.0 - y) / (1.0 - u);
            lift = lift.max(need);
        }
        if lift < least_lift {
            least_lift = lift;
            eye = [x, base + lift, z];
        }
    }
    println!(
        "debris rest: {name}={:.0},{:.0},{:.0},{:.0},{:.0},{:.0}",
        eye[0], eye[1], eye[2], at[0], at[1], at[2]
    );
    (eye, at)
}

/// **Run the census.**
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss,
    clippy::too_many_lines
)]
pub fn run(client: &mut Client) -> Result<Outcome, String> {
    const SPAWN_TICK: u32 = 30;
    const STEPS_PER_SECOND: f32 = 181.0;
    let flat = std::env::var(LEVER).is_ok_and(|v| v.trim() == "flat");
    let start = client.runtime.pilots[0].mech.position;
    let support = &client.runtime.support;
    let (spot, slope) = match pair("MERCS_DEBRIS_REVIEW_REST_AT") {
        Some([x, z]) => {
            let (x, z) = (x * 100.0, z * 100.0);
            let h = |x: f32, z: f32| support.height_below(x, z, 1.0e6);
            let d = 300.0;
            (
                [x, z],
                [
                    (h(x + d, z) - h(x - d, z)) / (2.0 * d),
                    (h(x, z + d) - h(x, z - d)) / (2.0 * d),
                ],
            )
        }
        None => place(client, start, flat).ok_or("no relief within 400 m of the start")?,
    };
    let rise = slope[0].hypot(slope[1]);
    // Along the contour (across the slope), or along `x` on the flat.
    let across = if rise > 1e-4 {
        [-slope[1] / rise, slope[0] / rise]
    } else {
        [1.0, 0.0]
    };
    let ground = |client: &Client, x: f32, z: f32| client.runtime.support.height_below(x, z, 1.0e6);
    let centre = Vector3 {
        x: spot[0],
        y: ground(client, spot[0], spot[1]),
        z: spot[1],
    };
    let me = [spot[0] + across[0] * 2_500.0, spot[1] + across[1] * 2_500.0];
    println!(
        "debris rest: {} at ({:.1}, {:.1}) m, ground {:.1} m, rising {:.0}% ({:.1} degrees) towards ({:.2}, {:.2}); the player 25 m along its contour; the pieces' rest: {}",
        if flat {
            "the flat control"
        } else {
            "the slope"
        },
        spot[0] / 100.0,
        spot[1] / 100.0,
        centre.y / 100.0,
        rise * 100.0,
        rise.atan().to_degrees(),
        slope[0] / rise.max(1e-6),
        slope[1] / rise.max(1e-6),
        crate::debris::rest_word(),
    );
    // The bursts, a tick apart, and the rounds after them.
    let mut bursts: Vec<Vector3> = Vec::new();
    for i in -2..=2 {
        for j in -2..=2 {
            let (x, z) = (
                spot[0] + i as f32 * 300.0 + j as f32 * 37.0,
                spot[1] + j as f32 * 300.0 - i as f32 * 23.0,
            );
            bursts.push(Vector3 {
                x,
                y: ground(client, x, z),
                z,
            });
        }
    }
    let rounds: Vec<(&str, Vector3)> = [
        ("AC20", -450.0, -450.0),
        ("AC20", 450.0, 450.0),
        ("AC20", -450.0, 450.0),
        ("AC20", 450.0, -450.0),
        ("GAUSS", 0.0, 600.0),
        ("GAUSS", 0.0, -600.0),
        ("PPC", 600.0, 0.0),
        ("PPC", -600.0, 0.0),
        ("LRM20", 150.0, 150.0),
        ("LRM20", -150.0, -150.0),
        ("LRM20", 150.0, -150.0),
        ("LRM20", -150.0, 150.0),
    ]
    .into_iter()
    .map(|(name, dx, dz)| {
        let (x, z) = (spot[0] + dx, spot[1] + dz);
        (
            name,
            Vector3 {
                x,
                y: ground(client, x, z),
                z,
            },
        )
    })
    .collect();
    // Explosions for their burning brands (the fire motes): nine missiles'
    // (effect 3) about the grid, and an Arrow IV's (35) at its middle.
    let explosions: Vec<(i32, Vector3)> = (0..10)
        .map(|k| {
            let (code, dx, dz) = if k == 9 {
                (35, 0.0, 0.0)
            } else {
                (3, (k % 3 - 1) as f32 * 700.0, (k / 3 - 1) as f32 * 700.0)
            };
            let (x, z) = (spot[0] + dx, spot[1] + dz);
            (
                code,
                Vector3 {
                    x,
                    y: ground(client, x, z),
                    z,
                },
            )
        })
        .collect();
    let first_explosion = SPAWN_TICK + bursts.len() as u32 + rounds.len() as u32 * 9;
    let last = first_explosion + explosions.len() as u32 * 5;
    let census_tick = last + (7.0 * STEPS_PER_SECOND) as u32;
    let mut out = Outcome {
        at: [centre.x, centre.y, centre.z],
        spawned: "the rest's census".to_owned(),
        ..Outcome::default()
    };
    let mut pictures = Pictures::new(client)?;
    let idle = ActionState::default();
    let target = Vector3 {
        y: centre.y + 100.0,
        ..centre
    };
    let first_round = SPAWN_TICK + bursts.len() as u32;
    for tick in 0..=census_tick {
        stand(client, me[0], me[1], target);
        aim(client, target);
        if tick >= SPAWN_TICK
            && let Some(at) = bursts.get((tick - SPAWN_TICK) as usize)
        {
            client.runtime.effects.spawn(11, *at, None);
        }
        if tick >= first_round && (tick - first_round) % 9 == 0 {
            if let Some((name, at)) = rounds.get(((tick - first_round) / 9) as usize) {
                let fired = fire(client, name, *at);
                println!("debris rest: tick {tick}: fired {fired}");
            }
        }
        if tick >= first_explosion
            && (tick - first_explosion) % 5 == 0
            && let Some((code, at)) = explosions.get(((tick - first_explosion) / 5) as usize)
        {
            client.runtime.effects.spawn(*code, *at, None);
        }
        client.step(&idle);
        client.leave_cockpit_due();
    }
    let lines = census(client);
    let (spent, most) = crate::debris::settle_cost();
    println!(
        "debris rest: settling the throws and explosions took {spent:.2} ms in all, {most:.2} ms at the most in a step"
    );
    out.throws = client.debris.throws();
    out.cards = lines.len();
    report(&lines);
    if let Some(folder) = std::env::var_os("MERCS_RENDER_OUT") {
        let mut text = String::from(
            "kind,source,n,size,x,y,z,gap,gap_support,ground_given,ground_here,flown,bowl\n",
        );
        for l in &lines {
            text += &format!(
                "{},{},{},{:.2},{:.1},{:.2},{:.1},{:.2},{:.2},{:.2},{:.2},{:.1},{:.2}\n",
                l.kind,
                l.source,
                l.n,
                l.size,
                l.low[0],
                l.low[1],
                l.low[2],
                l.gap,
                l.gap_support,
                l.ground_hit,
                l.ground_here,
                l.flown,
                l.bowl
            );
        }
        let path = std::path::Path::new(&folder).join("rest.csv");
        if let Err(e) = std::fs::write(&path, text) {
            println!("debris rest: {}: {e}", path.display());
        }
    }
    // The stills: across the grid from 8 m, and close at one piece.
    let look = pair("MERCS_DEBRIS_REVIEW_REST_LOOK")
        .and_then(|[s, n]| {
            lines
                .iter()
                .find(|l| l.source == s as usize && l.n == n as u32)
        })
        .or_else(|| {
            lines
                .iter()
                .filter(|l| l.kind == "clod")
                .max_by(|a, b| a.gap.total_cmp(&b.gap))
        });
    let v = |x: f64, y: f64, z: f64| {
        #[allow(clippy::cast_possible_truncation)]
        Vec3::new(x as f32, y as f32, z as f32)
    };
    let (ax, az) = (f64::from(across[0]), f64::from(across[1]));
    let field_eye = {
        let (x, z) = (
            f64::from(spot[0]) + ax * 800.0,
            f64::from(spot[1]) + az * 800.0,
        );
        v(x, drawn(client, x, z, 1.0e6) + 200.0, z)
    };
    let field_at = v(
        f64::from(centre.x),
        f64::from(centre.y),
        f64::from(centre.z),
    );
    client.hud_off = true;
    client.review_camera = Some(Placement::at(field_eye, field_at));
    out.written += pictures.take_view(client, "rest-field.png", ViewMode::Chase);
    if let Some(l) = look {
        println!(
            "debris rest: the close still at {} {} (MERCS_DEBRIS_REVIEW_REST_LOOK={},{}): its lowest corner {:.1} cm over the drawn ground, {:.0} cm across, {:.1} m from its hit",
            l.kind,
            l.n,
            l.source,
            l.n,
            l.gap,
            l.size,
            l.flown / 100.0
        );
        let (eye, at) = close(
            client,
            "MERCS_DEBRIS_REVIEW_REST_CAMERA",
            l,
            (ax, az),
            250.0,
        );
        client.review_camera = Some(Placement::at(
            v(eye[0], eye[1], eye[2]),
            v(at[0], at[1], at[2]),
        ));
        out.written += pictures.take_view(client, "rest-worst.png", ViewMode::Chase);
    }
    // And at the brand (a fire mote) lying highest over the drawn ground,
    // or `MERCS_DEBRIS_REVIEW_REST_BRAND=<source>,<n>`, from 3 m.
    let brand = pair("MERCS_DEBRIS_REVIEW_REST_BRAND")
        .and_then(|[s, n]| {
            lines
                .iter()
                .find(|l| l.kind == "brand" && l.source == s as usize && l.n == n as u32)
        })
        .or_else(|| {
            lines
                .iter()
                .filter(|l| l.kind == "brand")
                .max_by(|a, b| a.gap.total_cmp(&b.gap))
        });
    if let Some(l) = brand {
        println!(
            "debris rest: the brand's still at brand {} (MERCS_DEBRIS_REVIEW_REST_BRAND={},{}): its lowest corner {:.1} cm over the drawn ground, {:.1} m from its explosion",
            l.n,
            l.source,
            l.n,
            l.gap,
            l.flown / 100.0
        );
        let (eye, at) = close(
            client,
            "MERCS_DEBRIS_REVIEW_REST_BRAND_CAMERA",
            l,
            (ax, az),
            350.0,
        );
        client.review_camera = Some(Placement::at(
            v(eye[0], eye[1], eye[2]),
            v(at[0], at[1], at[2]),
        ));
        out.written += pictures.take_view(client, "rest-brand.png", ViewMode::Chase);
    }
    client.review_camera = None;
    client.hud_off = false;
    pictures.give_back(client);
    Ok(out)
}
