//! **Where a fight's chunks come to rest over a whole map's relief** (the
//! owner, 2026-12-23, after the Warhawk's flight: "occasionally debris
//! chunks from weapon impacts with the terrain ... float well above the
//! terrain relief still, instead of settling upon the surface"; ADR 0104).
//!
//! `MERCS_DEBRIS_REVIEW_REST=wide` with `--probe debris-review <scene>`.
//! [`super::debris_rest`]'s census lands every round on one even slope near
//! the start; the pieces that hang are where the ground is not even. This
//! one stands the player at `MERCS_DEBRIS_WIDE_STATIONS` places (16) within
//! `MERCS_DEBRIS_WIDE_SPREAD` metres (2,000) of the start, and from each
//! fires `MERCS_DEBRIS_WIDE_SHOTS` rounds (80) of
//! `MERCS_DEBRIS_WIDE_WEAPONS` in turn (`cerPPC`) at points 15 to 700 m
//! round it, all from `MERCS_DEBRIS_WIDE_SEED` (1), so a second build fires
//! the same rounds. `MERCS_DEBRIS_WIDE_AT=<x>,<z>` (world metres) stands it
//! about another place than the start.
//!
//! Each piece lying six seconds after its station's last round is held
//! against **what is drawn under it, not what the settling was told**: the
//! relief and the terrain sheets
//! ([`mercs_sim::support::SupportSurface::landing_ground`], which knows no
//! box and nothing that moves), or a drawn face of the world's. By kind and
//! by cause: how far its lowest corner is over it, and how many lie wholly
//! under the terrain. `wide.csv` in `MERCS_RENDER_OUT` is a line a piece,
//! and with `MERCS_DEBRIS_WIDE_STILLS=1` `wide-worst.png`, `wide-worst-near.png` the one that hangs highest
//! (`MERCS_DEBRIS_WIDE_LOOK=<station>,<x>,<y>,<z>`, world units, as a first
//! run prints it, the same place in a second).

use mercs_app::input::ActionState;
use mercs_app::runner::Simulation;
use mercs_render::camera::{Placement, ViewMode};
use mercs_render::math::Vec3;
use mercs_sim::movement::Vector3;

use super::debris_review::{Outcome, fire};
use super::helicopter_review::{Pictures, aim, stand};
use crate::Client;

/// Whether `MERCS_DEBRIS_REVIEW_REST` asks for this census.
#[must_use]
pub fn asked() -> bool {
    std::env::var(super::debris_rest::LEVER).is_ok_and(|v| v.trim() == "wide")
}

/// A piece hangs, or lies under the ground, past this (world units: 20 cm).
const OFF: f64 = 20.0;

fn number(name: &str, default: f64) -> f64 {
    std::env::var(name)
        .ok()
        .and_then(|v| v.trim().parse().ok())
        .unwrap_or(default)
}

fn numbers(name: &str) -> Vec<f64> {
    std::env::var(name)
        .unwrap_or_default()
        .split(',')
        .filter_map(|v| v.trim().parse().ok())
        .collect()
}

/// One piece lying.
struct Line {
    station: usize,
    kind: String,
    n: u32,
    size: f64,
    centre: [f64; 3],
    hit: [f64; 3],
    /// What its round struck: the ground (the floor plane), the relief, a
    /// terrain sheet, a building.
    struck: &'static str,
    /// Its lowest corner over the terrain, and over anything drawn.
    over_terrain: f64,
    over_drawn: f64,
    /// Its highest corner under the terrain (negative: some of it shows).
    under: f64,
    given: f64,
    terrain: f64,
    cause: &'static str,
}

/// What the terrain is under `(x, z)`: the relief or a sheet, whichever is
/// higher, a sheet no higher than `ceiling`.
#[allow(clippy::cast_possible_truncation)]
fn terrain(client: &Client, x: f64, z: f64, ceiling: f64) -> f64 {
    f64::from(
        client
            .runtime
            .support
            .landing_ground(x as f32, z as f32, ceiling as f32),
    )
}

/// **Why a piece hangs**, by what it was given to rest on.
#[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]
fn cause(client: &Client, at: [f64; 3], given: f64, terrain: f64) -> &'static str {
    let support = &client.runtime.support;
    let (x, z) = (at[0] as f32, at[2] as f32);
    if given == 0.0 && terrain != 0.0 {
        return "the floor plane";
    }
    let g = given as f32;
    if support.boxes().iter().any(|b| {
        (b.top - g).abs() < 0.5 && x >= b.min_x && x <= b.max_x && z >= b.min_z && z <= b.max_z
    }) {
        return "a box's top";
    }
    if (f64::from(support.height_below(x, z, g + 1.0)) - given).abs() < 1.0 {
        return "a surface still there";
    }
    if (given - terrain).abs() < 1.0 {
        return "its own slope";
    }
    // An ember stopped against a cliff's face or a wall touches no ground:
    // a surface over it stands within half a metre.
    let beside = |dx: f32, dz: f32| support.height_below(x + dx, z + dz, 1.0e6) > g + 10.0;
    if (0..8).any(|k| {
        let (sin, cos) = (k as f32 * std::f32::consts::FRAC_PI_4).sin_cos();
        beside(50.0 * sin, 50.0 * cos)
    }) {
        return "a wall it struck";
    }
    "nothing there now"
}

fn census(client: &Client, station: usize, struck: &[([f64; 3], &'static str)]) -> Vec<Line> {
    let meshes = crate::debris::meshes();
    let mut lines = Vec::new();
    for piece in client.debris.census(client.runtime.tick) {
        if piece.kind == "brand-fire" {
            continue;
        }
        let rows = piece.placed.rows;
        let Some((positions, ..)) = meshes.get(piece.placed.mesh as usize) else {
            continue;
        };
        // Lying: on what it was given, its lift over it and no more (one
        // still in the air of a long fall, or thrown since, is not).
        let size = (rows[0][0].powi(2) + rows[1][0].powi(2) + rows[2][0].powi(2)).sqrt();
        // (A brand's ember is counted once down; its ground is its own.)
        let given = if piece.kind == "brand" {
            rows[1][3]
        } else {
            piece.ground
        };
        if !(-1.0..size * 0.45 + 3.0).contains(&(rows[1][3] - given)) {
            continue;
        }
        let (mut over_terrain, mut over_drawn, mut under) = (f64::MAX, f64::MAX, f64::MAX);
        for p in positions {
            let p = p.map(f64::from);
            let w: [f64; 3] = std::array::from_fn(|i| {
                rows[i][0] * p[0] + rows[i][1] * p[1] + rows[i][2] * p[2] + rows[i][3]
            });
            let ground = terrain(client, w[0], w[2], w[1] + 300.0);
            // (The nearest face either side, so from just over the corner.)
            let face = client
                .hole_meet([w[0], w[1] + 30.0, w[2]], [0.0, -1.0, 0.0], 0.0, 20_000.0)
                .map_or(f64::MIN, |met| met.at[1]);
            over_terrain = over_terrain.min(w[1] - ground);
            over_drawn = over_drawn.min(w[1] - ground.max(face));
            under = under.min(terrain(client, w[0], w[2], 1.0e6) - w[1]);
        }
        let centre = [rows[0][3], rows[1][3], rows[2][3]];
        let here = terrain(client, centre[0], centre[2], centre[1] + 300.0);
        lines.push(Line {
            station,
            kind: piece.kind,
            n: piece.n,
            size,
            centre,
            hit: piece.at,
            struck: struck
                .iter()
                .find(|(p, _)| (0..3).all(|i| (p[i] - piece.at[i]).abs() < 250.0))
                .map_or("other", |(_, what)| what),
            over_terrain,
            over_drawn,
            under,
            given,
            terrain: here,
            cause: cause(client, centre, given, here),
        });
    }
    lines
}

#[allow(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss
)]
fn report(lines: &[Line]) {
    if lines.is_empty() {
        println!("debris wide: nothing lying");
        return;
    }
    let mut kinds: Vec<(&str, &str)> = lines.iter().map(|l| (l.kind.as_str(), l.struck)).collect();
    kinds.sort_unstable();
    kinds.dedup();
    kinds.push(("all", "all"));
    for (kind, what) in kinds {
        let of: Vec<&Line> = lines
            .iter()
            .filter(|l| kind == "all" || (l.kind == kind && l.struck == what))
            .collect();
        let mut gaps: Vec<f64> = of.iter().map(|l| l.over_drawn).collect();
        gaps.sort_by(f64::total_cmp);
        let at = |q: f64| gaps[((gaps.len() as f64 - 1.0) * q).round() as usize];
        let over = |cm: f64| gaps.iter().filter(|g| **g > cm).count();
        println!(
            "debris wide: {kind} off {what}: {} lying; lowest corner over what is drawn (cm) p50 {:.1} p95 {:.1} p99 {:.1} max {:.1}; over 5 cm {}, 20 cm {}, 1 m {}, 4 m {}; wholly under the terrain by over 20 cm {}",
            of.len(),
            at(0.5),
            at(0.95),
            at(0.99),
            at(1.0),
            over(5.0),
            over(OFF),
            over(100.0),
            over(400.0),
            of.iter().filter(|l| l.under > OFF).count(),
        );
    }
    let mut causes = std::collections::BTreeMap::<(&str, &str, &str), (usize, f64)>::new();
    for l in lines {
        let way = if l.over_drawn > OFF {
            "hangs"
        } else if l.under > OFF {
            "buried"
        } else {
            continue;
        };
        let entry = causes.entry((way, l.struck, l.cause)).or_default();
        entry.0 += 1;
        entry.1 = entry.1.max(l.over_drawn.max(l.under));
    }
    for ((way, what, cause), (count, most)) in causes {
        println!(
            "debris wide: {way}, off {what}, given {cause}: {count}, at the most {most:.0} cm"
        );
    }
}

/// **Run the census.**
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss,
    clippy::too_many_lines
)]
pub fn run(client: &mut Client) -> Result<Outcome, String> {
    use mercs_sim::mission_runtime::{SCENERY_TARGET_BASE, THROWN_PART_TARGET_BASE};
    const SETTLED: usize = 6 * 181;
    let stations = number("MERCS_DEBRIS_WIDE_STATIONS", 16.0) as usize;
    let shots = number("MERCS_DEBRIS_WIDE_SHOTS", 80.0) as usize;
    let spread = number("MERCS_DEBRIS_WIDE_SPREAD", 2_000.0) * 100.0;
    let seed = number("MERCS_DEBRIS_WIDE_SEED", 1.0) as u32;
    let weapons = std::env::var("MERCS_DEBRIS_WIDE_WEAPONS").unwrap_or("cerPPC".to_owned());
    let weapons: Vec<&str> = weapons.split(',').map(str::trim).collect();
    let r = |n: usize, channel: u32| crate::dressing::splinters::unit(seed, n as u32, channel);
    let start = client.runtime.pilots[0].mech.position;
    let middle = match numbers("MERCS_DEBRIS_WIDE_AT")[..] {
        [x, z] => [x * 100.0, z * 100.0],
        _ => [f64::from(start.x), f64::from(start.z)],
    };
    let look = numbers("MERCS_DEBRIS_WIDE_LOOK");
    println!(
        "debris wide: {stations} stations of {shots} rounds ({}) within {:.0} m of ({:.0}, {:.0}) m, seed {seed}; the pieces' rest: {}",
        weapons.join(", "),
        spread / 100.0,
        middle[0] / 100.0,
        middle[1] / 100.0,
        crate::debris::rest_word(),
    );
    // Stills only where asked for, so a census alone needs no device.
    let mut pictures = if number("MERCS_DEBRIS_WIDE_STILLS", 0.0) > 0.0 {
        Some(Pictures::new(client)?)
    } else {
        None
    };
    let idle = ActionState::default();
    let mut lines: Vec<Line> = Vec::new();
    let mut out = Outcome {
        spawned: "the wide census".to_owned(),
        ..Outcome::default()
    };
    let mut worst = 0.0;
    for station in 0..stations {
        let me = [
            middle[0] + (2.0 * r(station, 1) - 1.0) * spread,
            middle[1] + (2.0 * r(station, 2) - 1.0) * spread,
        ];
        let mut struck: Vec<([f64; 3], &'static str)> = Vec::new();
        let mut toward = Vector3::default();
        // (The first ticks let the last station's shots be gone.)
        for tick in 0..shots + SETTLED {
            if tick < shots {
                let n = (station << 12) + tick;
                let bearing = r(n, 3) * std::f64::consts::TAU;
                let far = 1_500.0 * (70_000.0_f64 / 1_500.0).powf(r(n, 4));
                let (x, z) = (me[0] + bearing.sin() * far, me[1] + bearing.cos() * far);
                toward = Vector3 {
                    x: x as f32,
                    y: terrain(client, x, z, 1.0e6) as f32,
                    z: z as f32,
                };
            }
            stand(client, me[0] as f32, me[1] as f32, toward);
            if tick < shots {
                let fired = fire(client, weapons[tick % weapons.len()], toward);
                if fired.starts_with("no weapon") {
                    return Err(fired);
                }
            }
            client.step(&idle);
            client.leave_cockpit_due();
            for impact in &client.runtime.step_impacts {
                let what = if impact.target == mercs_sim::projectiles::GROUND_TARGET {
                    "the ground"
                } else if (SCENERY_TARGET_BASE..THROWN_PART_TARGET_BASE).contains(&impact.target) {
                    use crate::debris::craters::{Struck, struck};
                    match struck(&client.runtime, impact) {
                        Struck::Ground | Struck::Relief => "the relief",
                        Struck::Sheet => "a sheet",
                        Struck::Else => "a building or a sheet's wall",
                    }
                } else {
                    "an actor"
                };
                let p = impact.position;
                struck.push(([p.x, p.y, p.z].map(f64::from), what));
            }
        }
        let here = census(client, station, &struck);
        let at = if let [s, x, y, z] = look[..] {
            (s as usize == station).then_some([x, y, z])
        } else {
            here.iter()
                .filter(|l| l.over_drawn > OFF.max(worst))
                .max_by(|a, b| a.over_drawn.total_cmp(&b.over_drawn))
                .map(|l| {
                    worst = l.over_drawn;
                    l.centre
                })
        };
        if let Some((at, pictures)) = at.zip(pictures.as_mut()) {
            println!(
                "debris wide: the stills at MERCS_DEBRIS_WIDE_LOOK={station},{:.0},{:.0},{:.0}",
                at[0], at[1], at[2]
            );
            let v = |p: [f64; 3]| Vec3::new(p[0] as f32, p[1] as f32, p[2] as f32);
            let under = terrain(client, at[0], at[2], at[1]);
            let tall = (at[1] - under).max(100.0);
            client.hud_off = true;
            for (name, reach) in [("wide-worst.png", 2.6), ("wide-worst-near.png", 1.3)] {
                // Of twelve bearings, the one whose ground stands lowest.
                let reach = (reach * tall).max(500.0);
                let eye = (0..12)
                    .map(|k| {
                        let a = f64::from(k) * std::f64::consts::TAU / 12.0;
                        let (x, z) = (at[0] + a.sin() * reach, at[2] + a.cos() * reach);
                        [x, terrain(client, x, z, 1.0e6) + 250.0, z]
                    })
                    .min_by(|a, b| a[1].total_cmp(&b[1]))
                    .unwrap_or(at);
                client.review_camera = Some(Placement::at(
                    v(eye),
                    v([at[0], 0.5 * (at[1] + under), at[2]]),
                ));
                out.written += pictures.take_view(client, name, ViewMode::Chase);
            }
            client.review_camera = None;
            client.hud_off = false;
            aim(client, toward);
        }
        out.at = [me[0] as f32, 0.0, me[1] as f32];
        out.cards += here.len();
        lines.extend(here);
        // The pieces sunk away before the next station's fly.
        for _ in 0..10 * 181 {
            stand(client, me[0] as f32, me[1] as f32, toward);
            client.step(&idle);
            client.leave_cockpit_due();
        }
    }
    report(&lines);
    let mut worst: Vec<&Line> = lines.iter().filter(|l| l.over_drawn > OFF).collect();
    worst.sort_by(|a, b| b.over_drawn.total_cmp(&a.over_drawn));
    for l in worst.iter().take(12) {
        println!(
            "debris wide: station {} {} {}, {:.0} cm across, {:.0} cm over the drawn ground at ({:.0}, {:.0}, {:.0}); hit {} at ({:.0}, {:.0}, {:.0}); given {:.0} ({}), the terrain {:.0}",
            l.station,
            l.kind,
            l.n,
            l.size,
            l.over_drawn,
            l.centre[0],
            l.centre[1],
            l.centre[2],
            l.struck,
            l.hit[0],
            l.hit[1],
            l.hit[2],
            l.given,
            l.cause,
            l.terrain,
        );
    }
    let ((spent, most), (chunk_spent, chunk_most)) = (
        crate::debris::settle_cost(),
        crate::debris::chunk_settle_cost(),
    );
    println!(
        "debris wide: settling the throws and explosions took {spent:.2} ms in all, {most:.3} ms at the most in a step; the chunks {chunk_spent:.2} ms in all, {chunk_most:.3} ms at the most"
    );
    if let Some(folder) = std::env::var_os("MERCS_RENDER_OUT") {
        let mut text = String::from(
            "station,kind,n,size,x,y,z,hit_x,hit_y,hit_z,struck,over_terrain,over_drawn,under,given,terrain,cause\n",
        );
        for l in &lines {
            text += &format!(
                "{},{},{},{:.1},{:.1},{:.1},{:.1},{:.1},{:.1},{:.1},{},{:.1},{:.1},{:.1},{:.1},{:.1},{}\n",
                l.station,
                l.kind,
                l.n,
                l.size,
                l.centre[0],
                l.centre[1],
                l.centre[2],
                l.hit[0],
                l.hit[1],
                l.hit[2],
                l.struck,
                l.over_terrain,
                l.over_drawn,
                l.under,
                l.given,
                l.terrain,
                l.cause,
            );
        }
        let path = std::path::Path::new(&folder).join("wide.csv");
        std::fs::create_dir_all(&folder).map_err(|e| format!("{}: {e}", path.display()))?;
        std::fs::write(&path, text).map_err(|e| format!("{}: {e}", path.display()))?;
    }
    if let Some(pictures) = pictures {
        pictures.give_back(client);
    }
    Ok(out)
}
