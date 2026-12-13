//! **The target boxes measured against what the client draws** (wave 5, A5;
//! the owner's answers Q5, Q6 and Q7 to N03).
//!
//! ```text
//! MERCS_PRJ=".../MW2.PRJ" MERCS_CENSUS_DIR=docs/world-assets/box-rules \
//!   cargo test -p mercs-app --release --test integration box_rules:: -- --ignored --nocapture
//! ```
//!
//! A box is drawn `extent` either side of its centre (`0x1001C600`: the
//! extent projected at the centre's depth), so in world terms it is a square
//! of half-side `extent` about the centre, facing the camera. Three measures
//! of how well one holds a drawn model's span `[lo, hi]` on an axis:
//!
//! - **middle**: the span's middle within `extent` of the centre, N03's test;
//! - **cover**: the share of the span inside the box;
//! - **whole**: the whole span inside it.
//!
//! - **Q5, vehicles** ("keep the original's rule for every vehicle. We'll
//!   make sure that holds properly"): every placed vehicle of raw class 2,
//!   4, 5 or 8 in every scene, centred on its origin (`position +
//!   origin_lift`, N03's rule), sized by `+0xE1C`. Outliers are named.
//! - **Q6, statics** ("we'd probably have to measure this"): every static
//!   with a drawn standing model, under the client's rule (half an extent
//!   over its contact position, the extent the slot-sharing actor's or the
//!   900 stand-in) against the original's (`0x100340EF` → `0x10003C5E`: the
//!   node's world sphere, sized by its radius). Measured, not adopted. And
//!   (wave 5, A6) the 8-bit build's (`0x10025C50`: the same sphere, sized
//!   by half its radius, `sar esi, 1` at `0x10025D16`). With
//!   `MERCS_BOX_LIST=<absolute path>`, every static's row as a CSV, for
//!   choosing the side by side renders' buildings.
//! - **Q7, Mechs** ("if it's a regression over what we currently have, we'll
//!   disregard it"): every Mech chassis placed, standing, at the walk cycle's
//!   deepest crouch and its tallest stride, jumping, and fallen, under the
//!   current rule (half its `+0xE1C` over its feet) against field 0 over its
//!   feet, the original's origin.
//!
//! Each writes its table to `MERCS_CENSUS_DIR` when it is set.

use crate::common::{archive, stand_ins};
use mercs_app::geometry::measure_actors;
use mercs_app::world::{self, MissionWorld};
use mercs_assets::chassis_animation::{self, ActorAnimation};
use mercs_assets::chassis_model::ChassisModel;
use mercs_assets::mission_runtime as assembly;
use mercs_sim::mission_runtime::MissionRuntime;
use std::collections::BTreeMap;
use std::fmt::Write as _;

/// The client's stand-in half extent (`mercs-client` `ACTOR_HALF_EXTENT`),
/// which a static's box takes when no actor shares its slot.
const ACTOR_HALF_EXTENT: f32 = 900.0;

/// How a box `centre ± extent` holds the span `lo..hi` on one axis.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Fit {
    middle: bool,
    cover: f32,
    whole: bool,
}

fn fit(centre: f32, extent: f32, lo: f32, hi: f32) -> Fit {
    let (blo, bhi) = (centre - extent, centre + extent);
    let length = (hi - lo).max(1.0);
    let inside = (hi.min(bhi) - lo.max(blo)).max(0.0);
    Fit {
        middle: ((lo + hi) / 2.0 - centre).abs() <= extent,
        cover: (inside / length).min(1.0),
        whole: blo <= lo && hi <= bhi,
    }
}

/// One vehicle placement: its scene, the box's centre and extent, its rest
/// height, the drawn model's span and the fit.
type Placed = (String, f32, f32, f32, (f32, f32), Fit);

/// By pose: cases, no worse, middles lost, middles gained, the most cover
/// lost, and the summed cover under each rule.
type PoseTally = (usize, usize, usize, usize, f32, f32, f32);

/// A mission, assembled with its world installed and its actors measured.
struct Mission {
    runtime: MissionRuntime,
    report: assembly::AssemblyReport,
    models: std::collections::HashMap<String, ChassisModel>,
    world: MissionWorld,
}

fn mission(bytes: &[u8], scene: &str) -> Option<Mission> {
    let resources = assembly::bwd_resources(bytes);
    let closure = assembly::closure_of(&resources, scene);
    let groups = mercs_assets::groups::assemble(&closure, |_| None);
    let catalog = |class: u32| mercs_sim::weapon_catalog::class(class);
    let (mut runtime, report) =
        assembly::assemble(bytes, &closure, &groups, &catalog, stand_ins())?;
    let models = measure_actors(bytes, &mut runtime, &report);
    let world = world::assemble(bytes, &closure);
    world.install(&mut runtime, &report.statics);
    Some(Mission {
        runtime,
        report,
        models,
        world,
    })
}

fn extent_of(runtime: &MissionRuntime, actor_index: usize) -> f32 {
    runtime
        .actor_handles
        .get(actor_index)
        .copied()
        .flatten()
        .and_then(|handle| runtime.world.actors.get(i32::from(handle.slot())))
        .map_or(0.0, |contact| contact.chassis_extent)
}

fn write_table(name: &str, table: &str) {
    println!("{table}");
    if let Ok(dir) = std::env::var("MERCS_CENSUS_DIR") {
        std::fs::create_dir_all(&dir).expect("the census folder");
        let path = std::path::Path::new(&dir).join(name);
        std::fs::write(&path, table).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    }
}

fn percent(count: usize, of: usize) -> String {
    if of == 0 {
        return "-".to_owned();
    }
    format!("{count} ({:.0}%)", 100.0 * count as f64 / of as f64)
}

/// **Q5: every vehicle's box in every scene that places it**, centred on its
/// origin. N03's census asked whether the box holds the model's middle; this
/// one asks too how much of the model it covers and whether it covers it
/// whole, and names the vehicles that do worst.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn every_vehicle_box_holds_its_drawn_model_in_every_scene() {
    let bytes = archive();
    let resources = assembly::bwd_resources(&bytes);
    // (chassis, class) -> per-placement fits, scenes.
    let mut by_chassis: BTreeMap<(String, i32), Vec<Placed>> = BTreeMap::new();
    for scene in assembly::mission_scenes(&resources) {
        let Some(found) = mission(&bytes, &scene) else {
            continue;
        };
        for actor in &found.runtime.ai {
            if !actor.mech.is_shared_family_vehicle() {
                continue;
            }
            let Some(chassis) = found.report.actor_chassis.get(actor.actor_index) else {
                continue;
            };
            let Some(model) = found.models.get(chassis).filter(|m| !m.is_empty()) else {
                continue;
            };
            let extent = extent_of(&found.runtime, actor.actor_index);
            let centre = actor.mech.origin_lift();
            by_chassis
                .entry((chassis.to_ascii_uppercase(), actor.mech.spec.actor_class))
                .or_default()
                .push((
                    scene.clone(),
                    centre,
                    extent,
                    actor.mech.spec.rest_height,
                    (model.min_y, model.max_y),
                    fit(centre, extent, model.min_y, model.max_y),
                ));
        }
    }
    let mut table = String::new();
    let placements: usize = by_chassis.values().map(Vec::len).sum();
    let middle: usize = by_chassis.values().flatten().filter(|r| r.5.middle).count();
    let whole: usize = by_chassis.values().flatten().filter(|r| r.5.whole).count();
    let _ = writeln!(
        table,
        "# Q5: vehicles' boxes on their origin, every placement\n\n\
         {placements} vehicle placements of {} chassis. The box holds the model's middle for {} \
         and covers it whole for {}. Heights in world cm over the vehicle's position (its \
         model frame); `cover` is the share of the drawn model's height inside the box, the \
         lowest over the chassis's placements. An outlier covers less than half its model or \
         misses its middle.\n",
        by_chassis.len(),
        percent(middle, placements),
        percent(whole, placements),
    );
    let _ = writeln!(
        table,
        "| chassis | class | placements | scenes | origin | extent | model | middle | cover (min) | whole | outlier |"
    );
    let _ = writeln!(
        table,
        "| --- | ---: | ---: | ---: | ---: | ---: | --- | --- | ---: | --- | --- |"
    );
    let mut outliers = Vec::new();
    for ((chassis, class), rows) in &by_chassis {
        let first = &rows[0];
        let mut scenes: Vec<&str> = rows.iter().map(|r| r.0.as_str()).collect();
        scenes.dedup();
        let min_cover = rows.iter().map(|r| r.5.cover).fold(f32::MAX, f32::min);
        let all_middle = rows.iter().all(|r| r.5.middle);
        let all_whole = rows.iter().all(|r| r.5.whole);
        let outlier = !all_middle || min_cover < 0.5;
        if outlier {
            outliers.push(chassis.clone());
        }
        let _ = writeln!(
            table,
            "| {chassis} | {class} | {} | {} | {:.0} | {:.0} | {:.0}..{:.0} | {} | {:.2} | {} | {} |",
            rows.len(),
            scenes.len(),
            first.1,
            first.2,
            first.4.0,
            first.4.1,
            if all_middle { "all" } else { "NOT all" },
            min_cover,
            if all_whole { "all" } else { "not all" },
            if outlier { "yes" } else { "" }
        );
    }
    write_table("q5-vehicles.md", &table);
    println!("outliers: {outliers:?}");
    assert!(placements >= 70, "the census found {placements} vehicles");
    assert_eq!(
        middle, placements,
        "every vehicle's box holds its model's middle"
    );
}

/// **Q6: a static's box, the client's rule against the original's sphere.**
/// Per static with a drawn standing model: the model's world box against a
/// box of half-side `extent` about each rule's centre, vertically and on the
/// worse horizontal axis. Measured; nothing is adopted.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn static_boxes_under_both_rules() {
    let bytes = archive();
    let resources = assembly::bwd_resources(&bytes);
    #[derive(Default)]
    struct Tally {
        statics: usize,
        middle: [usize; 3],
        whole: [usize; 3],
        cover: [f64; 3],
        too_big: [usize; 3],
        too_small: [usize; 3],
        size: [f64; 3],
        stand_in: usize,
    }
    let mut tally = Tally::default();
    let mut worst: Vec<(f32, String)> = Vec::new();
    let mut csv = String::from(
        "scene,resource,key,name,model_x,model_y,model_z,radius,client_cover,sphere_cover,sphere8_cover\n",
    );
    for scene in assembly::mission_scenes(&resources) {
        let Some(found) = mission(&bytes, &scene) else {
            continue;
        };
        for placed in &found.report.statics {
            let pair = (placed.resource.clone(), placed.placement_key);
            let (Some(range), Some(body), Some(position)) = (
                found.world.placement_faces.get(&pair),
                found.world.bodies.get(&pair),
                found.runtime.world.position(placed.handle),
            ) else {
                continue;
            };
            let mut lo = [f32::MAX; 3];
            let mut hi = [f32::MIN; 3];
            for face in &found.world.faces[range.clone()] {
                for corner in &face.positions[..face.corners] {
                    for (axis, value) in [corner.x, corner.y, corner.z].into_iter().enumerate() {
                        lo[axis] = lo[axis].min(value);
                        hi[axis] = hi[axis].max(value);
                    }
                }
            }
            if lo[0] > hi[0] {
                continue;
            }
            // The client's: half an extent over the contact position, the
            // extent of the actor that shares the static's slot number, or
            // the stand-in (`Client::chassis_extent`).
            let shared = found
                .runtime
                .world
                .actors
                .get(i32::from(placed.handle.slot()))
                .map(|actor| actor.chassis_extent)
                .filter(|extent| *extent > 0.0);
            if shared.is_none() {
                tally.stand_in += 1;
            }
            let extent = shared.unwrap_or(ACTOR_HALF_EXTENT);
            let rules = [
                ([position.x, position.y + extent, position.z], extent),
                ([body.centre.x, body.centre.y, body.centre.z], body.radius),
                (
                    [body.centre.x, body.centre.y, body.centre.z],
                    body.radius / 2.0,
                ),
            ];
            tally.statics += 1;
            let mut covers = [0.0f32; 3];
            for (rule, (centre, half)) in rules.iter().enumerate() {
                let fits: Vec<Fit> = (0..3)
                    .map(|axis| fit(centre[axis], *half, lo[axis], hi[axis]))
                    .collect();
                // Up, and the worse of the two across: the camera may stand
                // on either side.
                let across = if fits[0].cover < fits[2].cover {
                    fits[0]
                } else {
                    fits[2]
                };
                let both = [fits[1], across];
                if both.iter().all(|f| f.middle) {
                    tally.middle[rule] += 1;
                }
                if both.iter().all(|f| f.whole) {
                    tally.whole[rule] += 1;
                }
                let cover = fits[1].cover.min(across.cover);
                covers[rule] = cover;
                tally.cover[rule] += f64::from(cover);
                let size = (hi[1] - lo[1]).max(hi[0] - lo[0]).max(hi[2] - lo[2]) / 2.0;
                tally.size[rule] += f64::from(*half / size.max(1.0));
                if *half > 3.0 * size {
                    tally.too_big[rule] += 1;
                }
                if *half < size / 3.0 {
                    tally.too_small[rule] += 1;
                }
            }
            let _ = writeln!(
                csv,
                "{scene},{},{},{:?},{:.0},{:.0},{:.0},{:.0},{:.2},{:.2},{:.2}",
                placed.resource,
                placed.placement_key,
                placed.name.replace(',', " "),
                hi[0] - lo[0],
                hi[1] - lo[1],
                hi[2] - lo[2],
                body.radius,
                covers[0],
                covers[1],
                covers[2]
            );
            worst.push((
                covers[0],
                format!(
                    "{scene} {}#{} {:?}: client cover {:.2}, sphere cover {:.2}, model {:.0}x{:.0}x{:.0}, extent {:.0} {}, radius {:.0}",
                    placed.resource,
                    placed.placement_key,
                    placed.name,
                    covers[0],
                    covers[1],
                    hi[0] - lo[0],
                    hi[1] - lo[1],
                    hi[2] - lo[2],
                    extent,
                    if shared.is_some() { "(a slot-sharing actor's)" } else { "(the stand-in)" },
                    body.radius
                ),
            ));
        }
    }
    worst.sort_by(|a, b| a.0.total_cmp(&b.0));
    let n = tally.statics;
    let mut table = String::new();
    let _ = writeln!(
        table,
        "# Q6: statics' boxes, the client's rule against the original's sphere\n\n\
         {n} statics with a drawn standing model, every mission scene. The client's box: half \
         an extent over the contact position, sized by the extent of the actor that shares the \
         static's slot number ({}) or the 900 stand-in ({}). The sphere's: the node's world \
         sphere's centre, sized by its radius (`0x100340EF` -> `0x10003C5E`), as the 16-bit \
         build draws it; the 8-bit build's (`0x10025C50`) takes the same centre and half the \
         radius (wave 5, A6). Both builds hold the box to half the view across, which no \
         measure here reaches. `middle` and \
         `whole` hold up and on the worse horizontal axis; `cover` is the mean of the smaller \
         share covered; a box is too big past three times the model's half size and too small \
         under a third of it.\n",
        n - tally.stand_in,
        tally.stand_in
    );
    let _ = writeln!(
        table,
        "| rule | middle held | whole | mean cover | mean half-size over the model's | too big | too small |"
    );
    let _ = writeln!(table, "| --- | ---: | ---: | ---: | ---: | ---: | ---: |");
    for (rule, name) in [
        "client (current)",
        "sphere (16-bit, Titanium)",
        "half sphere (8-bit)",
    ]
    .iter()
    .enumerate()
    {
        let _ = writeln!(
            table,
            "| {name} | {} | {} | {:.2} | {:.2} | {} | {} |",
            percent(tally.middle[rule], n),
            percent(tally.whole[rule], n),
            if n == 0 {
                0.0
            } else {
                tally.cover[rule] / n as f64
            },
            if n == 0 {
                0.0
            } else {
                tally.size[rule] / n as f64
            },
            percent(tally.too_big[rule], n),
            percent(tally.too_small[rule], n),
        );
    }
    let _ = writeln!(
        table,
        "\nThe twenty statics the client's box covers worst:\n"
    );
    for (_, line) in worst.iter().take(20) {
        let _ = writeln!(table, "- {line}");
    }
    write_table("q6-statics.md", &table);
    if let Ok(path) = std::env::var("MERCS_BOX_LIST") {
        std::fs::write(&path, &csv).unwrap_or_else(|e| panic!("{path}: {e}"));
    }
    assert!(n > 1_000, "the census found {n} statics");
}

/// The drawn span of `model` posed by `pose`, stood on its feet as the
/// client stands it (`Client::push_actor`: the authored feet offset plus the
/// pose's contact lift) and pitched `pitch` degrees about the feet.
fn drawn_span(model: &ChassisModel, pose: &mercs_assets::pose::Pose, pitch: f32) -> (f32, f32) {
    let lift = model.feet_offset() + mercs_assets::pose::foot_contact_lift(model, pose);
    let (sin, cos) = pitch.to_radians().sin_cos();
    let mut span = (f32::MAX, f32::MIN);
    for (index, part) in model.part_nodes.iter().enumerate() {
        let Some(transform) = pose.transforms.get(index) else {
            continue;
        };
        for triangle in &model.triangles[part.triangles.clone()] {
            for v in triangle {
                let p = transform.transform_point([f64::from(v.x), f64::from(v.y), f64::from(v.z)]);
                #[allow(clippy::cast_possible_truncation)]
                let (y, z) = (p[1] as f32 + lift, p[2] as f32);
                let up = y * cos - z * sin;
                span = (span.0.min(up), span.1.max(up));
            }
        }
    }
    span
}

/// **Q7: a Mech's box at field 0 against the current rule**, at five poses
/// of every Mech chassis the missions place.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn mech_boxes_at_field_0_against_the_current_rule() {
    let bytes = archive();
    let resources = assembly::bwd_resources(&bytes);
    // chassis -> (extent, field 0)
    let mut chassis: BTreeMap<String, (f32, f32)> = BTreeMap::new();
    for scene in assembly::mission_scenes(&resources) {
        let Some(found) = mission(&bytes, &scene) else {
            continue;
        };
        for actor in &found.runtime.ai {
            if actor.mech.is_shared_family_vehicle() || actor.mech.spec.actor_class != 1 {
                continue;
            }
            let Some(name) = found.report.actor_chassis.get(actor.actor_index) else {
                continue;
            };
            let extent = extent_of(&found.runtime, actor.actor_index);
            if extent <= 0.0 {
                continue;
            }
            chassis
                .entry(name.to_ascii_lowercase())
                .or_insert((extent, actor.mech.spec.vertical_extent));
        }
    }
    let mut table = String::new();
    let _ = writeln!(
        table,
        "# Q7: Mechs' boxes, the current rule against field 0\n\n\
         Every Mech chassis the missions place ({}), drawn from the archive's models as the \
         client stands them (feet offset and the pose's contact lift). The current rule centres \
         the box half its `+0xE1C` extent over the feet; field 0 centres it at the chassis's \
         `MGEO` field 0, the original's origin. Both are sized by the extent. Poses: standing \
         (idle), the run cycle's deepest crouch and its tallest stride, jumping (the client \
         draws no jump pose: the run cycle in the air, the box moving with the feet, so its \
         numbers are the run's), and fallen at 66 and 82 degrees, the shipped chassis' landing \
         range. Heights in world cm over the feet.\n",
        chassis.len()
    );
    let _ = writeln!(
        table,
        "| chassis | extent | field 0 | pose | model | current: middle, cover | field 0: middle, cover | field 0 no worse |"
    );
    let _ = writeln!(table, "| --- | ---: | ---: | --- | --- | --- | --- | --- |");
    let (mut cases, mut no_worse) = (0usize, 0usize);
    let mut by_pose: BTreeMap<String, PoseTally> = BTreeMap::new();
    let mut lifts: Vec<f32> = Vec::new();
    for (name, (extent, field_0)) in &chassis {
        let model = mercs_assets::chassis_model::geometry(
            &bytes,
            name,
            mercs_assets::chassis_model::NEAREST_DETAIL_LEVEL,
        );
        if model.is_empty() {
            continue;
        }
        let mut poses: Vec<(String, (f32, f32))> = Vec::new();
        let rest = mercs_assets::pose::Pose::rest(&model);
        let mut standing = drawn_span(&model, &rest, 0.0);
        if let Some(animation) = chassis_animation::animation(&bytes, name) {
            let speed = |throttle: f32| mercs_sim::movement::classic_gait_throttle(throttle);
            let mut idle = ActorAnimation::new(&animation);
            for tick in 0..200 {
                idle.advance(&animation, tick, speed(0.0), false);
            }
            standing = drawn_span(&model, &idle.pose(&model, &animation), 0.0);
            let mut run = ActorAnimation::new(&animation);
            let (mut low, mut tall) = ((f32::MAX, f32::MAX), (f32::MIN, f32::MIN));
            for tick in 0..600 {
                run.advance(&animation, tick, speed(1.0), false);
                if tick < 200 {
                    continue;
                }
                let span = drawn_span(&model, &run.pose(&model, &animation), 0.0);
                if span.1 < low.1 {
                    low = span;
                }
                if span.1 > tall.1 {
                    tall = span;
                }
            }
            poses.push(("crouched (run, lowest)".to_owned(), low));
            poses.push(("striding (run, tallest)".to_owned(), tall));
            poses.push(("jumping (the run in the air)".to_owned(), low));
        }
        poses.insert(0, ("standing".to_owned(), standing));
        for pitch in [66.0, 82.0] {
            poses.push((
                format!("fallen {pitch:.0}"),
                drawn_span(&model, &rest, pitch),
            ));
        }
        lifts.push(field_0 - extent);
        for (pose, (lo, hi)) in &poses {
            let current = fit(*extent, *extent, *lo, *hi);
            let origin = fit(*field_0, *extent, *lo, *hi);
            let better = (origin.middle || !current.middle) && origin.cover + 1e-3 >= current.cover;
            cases += 1;
            no_worse += usize::from(better);
            let kind = pose.split(' ').next().unwrap_or(pose).to_owned();
            let entry = by_pose.entry(kind).or_default();
            entry.0 += 1;
            entry.1 += usize::from(better);
            entry.2 += usize::from(current.middle && !origin.middle);
            entry.3 += usize::from(origin.middle && !current.middle);
            entry.4 = entry.4.max(current.cover - origin.cover);
            entry.5 += current.cover;
            entry.6 += origin.cover;
            let _ = writeln!(
                table,
                "| {name} | {extent:.0} | {field_0:.0} | {pose} | {lo:.0}..{hi:.0} | {}, {:.2} | {}, {:.2} | {} |",
                if current.middle { "held" } else { "MISSED" },
                current.cover,
                if origin.middle { "held" } else { "MISSED" },
                origin.cover,
                if better { "yes" } else { "NO" }
            );
        }
    }
    lifts.sort_by(f32::total_cmp);
    let _ = writeln!(
        table,
        "\n**Field 0 is no worse in {no_worse} of {cases} cases.** It stands {:.0} to {:.0} cm \
         over the current centre (median {:.0}), so the box rises that much and covers a little \
         less of the model.\n",
        lifts.first().copied().unwrap_or(0.0),
        lifts.last().copied().unwrap_or(0.0),
        lifts.get(lifts.len() / 2).copied().unwrap_or(0.0)
    );
    let _ = writeln!(
        table,
        "| pose | cases | field 0 no worse | middles lost | middles gained | most cover lost | mean cover, current | mean cover, field 0 |"
    );
    let _ = writeln!(
        table,
        "| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |"
    );
    for (pose, (n, ok, lost, gained, worst, current, origin)) in &by_pose {
        let _ = writeln!(
            table,
            "| {pose} | {n} | {ok} | {lost} | {gained} | {worst:.3} | {:.3} | {:.3} |",
            current / *n as f32,
            origin / *n as f32
        );
    }
    write_table("q7-mechs.md", &table);
    assert!(
        chassis.len() >= 10,
        "the census found {} Mech chassis",
        chassis.len()
    );
    // **The owner's rule for Q7**: adopt field 0 only where it is no
    // regression. It regresses, so the current rule stays; should it ever
    // stop regressing, this says to revisit.
    assert!(
        no_worse < cases,
        "field 0 is no worse in every case: the owner's Q7 says adopt it"
    );
}
