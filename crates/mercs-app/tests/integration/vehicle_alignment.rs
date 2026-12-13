//! **Every standing model against its wreck and the statics it is authored
//! with** (wave 5, A5; the owner's answer to Q4: "a corpus pass for other
//! mis-authored vehicles would be wise").
//!
//! ```text
//! MERCS_PRJ=".../MW2.PRJ" MERCS_CENSUS_OUT=docs/world-assets/vehicle-alignment-census.md \
//!   cargo test -p mercs-app --release --test integration vehicle_alignment:: -- --ignored --nocapture
//! ```
//!
//! N02 found `V_BFLEEF`, the hull of `sig2scn1`'s two vehicles, authored
//! 7.23 m off the frame its own wreck, its stub and its three roof parts
//! share ([`mercs_app::world_repairs::REALIGNMENTS`]). This census asks the
//! same question of every standing static in all the mission scenes, in
//! its own frame: its drawn box against its destroyed form's (`GT +0x0A`,
//! measured in the stub's frame, which the reveal lays over the standing
//! one), against where its wreck's parts hang, and against each companion
//! authored on it (turned as it is, its origin over the footprint or within
//! [`SHARED_FRAME`] of the frame's). A model whose wreck stands well clear
//! of it, or whose companions hang off its edge, is a candidate; a
//! candidate is corrected only when, as for `V_BFLEEF`, its own wreck and
//! companions agree on one offset ([`EXAMINED`] holds each verdict).
//!
//! The table is written to `MERCS_CENSUS_OUT` when it is set; it is committed
//! as `docs/world-assets/vehicle-alignment-census.md`.

use crate::common::{archive, stand_ins};
use mercs_app::world::{self, MissionWorld};
use mercs_app::world_repairs::AssembleOptions;
use mercs_assets::mission_runtime as assembly;
use mercs_formats::prj_directory;
use mercs_sim::path_motion::Rigid;
use std::collections::{BTreeMap, HashMap};
use std::fmt::Write as _;

/// Two placements share a frame when their origins are this close, in
/// world units (cm), and their rotations agree.
const SHARED_FRAME: f64 = 5.0;

/// A wreck's box centre this far (cm, horizontally) from its standing
/// model's flags the pair, unless it is inside the standing model's own
/// half-size: a rubble pile wider than its building is authored that way.
const WRECK_FLAG: f64 = 150.0;

/// A model whose drawn floor sits this far (cm) under its frame flags it:
/// `V_BFLEEF`'s wheels sink 44.
const SINK_FLAG: f64 = 20.0;

/// A drawn box in a frame's own axes: `lo`, `hi`.
#[derive(Debug, Clone, Copy)]
struct LocalBox {
    lo: [f64; 3],
    hi: [f64; 3],
}

impl LocalBox {
    fn centre(&self) -> [f64; 3] {
        [0, 1, 2].map(|a| (self.lo[a] + self.hi[a]) / 2.0)
    }
    fn half(&self) -> [f64; 3] {
        [0, 1, 2].map(|a| (self.hi[a] - self.lo[a]) / 2.0)
    }
    fn horizontal_to(&self, other: &Self) -> f64 {
        let (a, b) = (self.centre(), other.centre());
        ((a[0] - b[0]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
    }
    /// How far `other`'s horizontal centre is outside this box, 0 inside.
    fn outside(&self, other: &Self) -> f64 {
        let c = other.centre();
        let dx = (self.lo[0] - c[0]).max(c[0] - self.hi[0]).max(0.0);
        let dz = (self.lo[2] - c[2]).max(c[2] - self.hi[2]).max(0.0);
        (dx * dx + dz * dz).sqrt()
    }
}

/// The drawn box of a placement's faces in `frame`'s axes.
fn local_box(world: &MissionWorld, pair: &(String, i16), frame: &Rigid) -> Option<LocalBox> {
    let range = world.placement_faces.get(pair)?.clone();
    let inverse = frame.orthogonal_inverse();
    let mut lo = [f64::MAX; 3];
    let mut hi = [f64::MIN; 3];
    for face in &world.faces[range] {
        for corner in &face.positions[..face.corners] {
            let p = inverse.apply([
                f64::from(corner.x),
                f64::from(corner.y),
                f64::from(corner.z),
            ]);
            for axis in 0..3 {
                lo[axis] = lo[axis].min(p[axis]);
                hi[axis] = hi[axis].max(p[axis]);
            }
        }
    }
    (lo[0] <= hi[0]).then_some(LocalBox { lo, hi })
}

/// Whether `other` is authored on the standing model at `frame`: turned as
/// it is, its origin over the standing model's footprint (the roof parts of
/// `V_BFLEEF` stand 417 up its frame) or on its frame's origin.
fn stands_on(frame: &Rigid, other: &Rigid, standing: &LocalBox) -> bool {
    let turned = (0..3).all(|r| (0..3).all(|c| (frame.rows[r][c] - other.rows[r][c]).abs() < 1e-3));
    let origin =
        frame
            .orthogonal_inverse()
            .apply([other.rows[0][3], other.rows[1][3], other.rows[2][3]]);
    let on_frame = origin[0].hypot(origin[2]) < SHARED_FRAME;
    let over = (standing.lo[0]..=standing.hi[0]).contains(&origin[0])
        && (standing.lo[2]..=standing.hi[2]).contains(&origin[2]);
    turned && (on_frame || over)
}

/// **The candidates examined**, by standing `POLY`, with the verdict and
/// the evidence for it (`dump_candidate_blocks`).
const EXAMINED: [(&str, &str); 10] = [
    (
        "V_BFLEEF",
        "corrected (`REALIGNMENTS`): its three wheel pairs sit 723 from its wreck's six wheel linkages, its roof 44 under its roof parts, its light-mount plinth 44 under the light mount; one offset",
    ),
    (
        "V_BFLEEI",
        "the same fault, seen from the light mount: its companion `V_BFLEEF`, the hull, stands 7.6 m off it; corrected with the hull",
    ),
    (
        "V_BAPRTA",
        "not mis-authored: stands on the floor; five of its wreck's six parts hang inside its footprint; the box offset is one wreck part (vc6aprta, a wheel-sized piece) authored 37 m off the rest; gathered into the truck since A6 (`PART_MOVES`, the owner's Q23)",
    ),
    (
        "V_BCOP",
        "not mis-authored: on the floor; the wreck is shorter, its rear end level with the car's (z -543 both), the front 6 m absent",
    ),
    (
        "V_BDROPC",
        "not shown: a DropShip's wreck is four hull sections 50-80 m long laid about its footprint; no part matches a standing feature by one offset",
    ),
    (
        "V_BDROPE",
        "not shown: as V_BDROPC, four sections about the footprint",
    ),
    (
        "V_BCRSHD",
        "not shown: a crashed ship 105 m across, its floor 1.04 m into the ground; nothing of its own to measure an offset against",
    ),
    (
        "S_1BOATB",
        "not shown: one-block boat and one-block wreck of other shapes; nothing to measure an offset by",
    ),
    ("S_1DEADA", "not shown: a scrap pile over a scrap wreck"),
    (
        "S_BMHGRB",
        "not a vehicle: a building whose rubble sits 4.8 m along it",
    ),
];

/// Each placement's `POLY` name, by the resource (upper-cased) and its
/// authored key.
pub(crate) fn poly_names(
    bytes: &[u8],
    closure: &[(String, Vec<u8>)],
) -> HashMap<(String, i16), String> {
    let mut out = HashMap::new();
    let Ok(group) = prj_directory::parse_group(bytes, "POLY") else {
        return out;
    };
    let names: HashMap<u16, &str> = group
        .symbols
        .iter()
        .map(|s| (s.resource_id, s.name.as_str()))
        .collect();
    for resource in mercs_assets::scene::resolve_closure(closure) {
        let Some(resolved) = resource.resolution.as_ref() else {
            continue;
        };
        for placement in &resolved.placements {
            let Some(name) = u16::try_from(placement.record.geometry_id)
                .ok()
                .and_then(|id| names.get(&id))
            else {
                continue;
            };
            out.entry((
                resource.name.to_ascii_uppercase(),
                placement.record.authored_instance_key,
            ))
            .or_insert_with(|| (*name).to_owned());
        }
    }
    out
}

/// One standing static, measured in its frame.
#[derive(Debug, Clone)]
struct Measured {
    scene: String,
    resource: String,
    key: i16,
    name: String,
    poly: String,
    standing: LocalBox,
    /// The destroyed form's `POLY` and box, when it has one that draws.
    wreck: Option<(String, LocalBox)>,
    /// The wreck's parts (`MissionWorld::wreck_parts`), and how many hang
    /// from a point inside the standing model's footprint.
    parts: (usize, usize),
    /// Each companion sharing the frame: `POLY`, how far its centre is
    /// outside the standing box horizontally, and its floor over the
    /// standing model's roof.
    companions: Vec<(String, f64, f64)>,
}

impl Measured {
    fn wreck_offset(&self) -> Option<[f64; 3]> {
        let (_, wreck) = self.wreck.as_ref()?;
        let (s, w) = (self.standing.centre(), wreck.centre());
        Some([s[0] - w[0], self.standing.lo[1] - wreck.lo[1], s[2] - w[2]])
    }
    fn wreck_flagged(&self) -> bool {
        let Some((_, wreck)) = self.wreck.as_ref() else {
            return false;
        };
        let away = self.standing.horizontal_to(wreck);
        let half = self.standing.half();
        away > WRECK_FLAG && away > 0.25 * half[0].hypot(half[2])
    }
    fn sinks(&self) -> bool {
        self.standing.lo[1] < -SINK_FLAG
    }
    fn companions_off(&self) -> usize {
        self.companions
            .iter()
            .filter(|(_, out, _)| *out > WRECK_FLAG)
            .count()
    }
    fn flagged(&self) -> bool {
        self.wreck_flagged() || self.companions_off() > 0
    }
}

fn measure_scene(bytes: &[u8], scene: &str, options: AssembleOptions) -> Vec<Measured> {
    let resources = assembly::bwd_resources(bytes);
    let closure = assembly::closure_of(&resources, scene);
    let groups = mercs_assets::groups::assemble(&closure, |_| None);
    let catalog = |class: u32| mercs_sim::weapon_catalog::class(class);
    let Some((_, report)) = assembly::assemble(bytes, &closure, &groups, &catalog, stand_ins())
    else {
        return Vec::new();
    };
    let built = world::assemble_with(bytes, &closure, options);
    let polys = poly_names(bytes, &closure);
    let destroyed: std::collections::HashSet<(String, i16)> = report
        .statics
        .iter()
        .filter(|s| s.destroyed_placement_key >= 0)
        .map(|s| (s.resource.clone(), s.destroyed_placement_key))
        .collect();
    let mut out = Vec::new();
    for placed in &report.statics {
        let pair = (placed.resource.clone(), placed.placement_key);
        // A wreck's own contact (its `GT` slot carries `0x8000`) is a
        // destroyed form, not a standing model.
        let parent = built.placement_parents.get(&pair).copied();
        if destroyed.contains(&pair)
            || parent.is_some_and(|parent| destroyed.contains(&(pair.0.clone(), parent)))
        {
            continue;
        }
        let Some(frame) = built.placement_frames.get(&pair) else {
            continue;
        };
        let Some(standing) = local_box(&built, &pair, frame) else {
            continue;
        };
        let poly = polys.get(&pair).cloned().unwrap_or_default();
        let mut parts = (0usize, 0usize);
        let wreck = (placed.destroyed_placement_key >= 0)
            .then(|| (placed.resource.clone(), placed.destroyed_placement_key))
            .and_then(|stub| {
                // **The reveal puts the destroyed form where the object
                // stood** (`0x1005F301`: the standing node's world matrix
                // over the stub's local one), so the wreck is measured in
                // the stub's own frame against the standing model in its
                // own: what the player sees replace it. The form is the stub
                // and the wreck hanging off it, the wreck named.
                let stub_frame = built.placement_frames.get(&stub).unwrap_or(frame);
                let children: Vec<(String, i16)> = built
                    .placement_parents
                    .iter()
                    .filter(|(child, parent)| child.0 == stub.0 && **parent == stub.1)
                    .map(|(child, _)| child.clone())
                    .collect();
                let mut found: Option<LocalBox> = None;
                for part in children.iter().chain(std::iter::once(&stub)) {
                    if let Some(b) = local_box(&built, part, stub_frame) {
                        found = Some(match found {
                            None => b,
                            Some(a) => LocalBox {
                                lo: [0, 1, 2].map(|i| a.lo[i].min(b.lo[i])),
                                hi: [0, 1, 2].map(|i| a.hi[i].max(b.hi[i])),
                            },
                        });
                    }
                }
                let name = children
                    .first()
                    .or(Some(&stub))
                    .and_then(|named| polys.get(named))
                    .cloned()
                    .unwrap_or_default();
                let inverse = stub_frame.orthogonal_inverse();
                for child in &children {
                    let Some(range) = built.wreck_parts.get(child) else {
                        continue;
                    };
                    for part in &built.wreck_part_list[range.clone()] {
                        let p = inverse.apply(part.pivot.map(f64::from));
                        parts.0 += 1;
                        let inside = (standing.lo[0]..=standing.hi[0]).contains(&p[0])
                            && (standing.lo[2]..=standing.hi[2]).contains(&p[2]);
                        parts.1 += usize::from(inside);
                    }
                }
                Some((name, found?))
            });
        let wreck_keys: Vec<i16> = built
            .placement_parents
            .iter()
            .filter(|(child, parent)| {
                child.0 == placed.resource && **parent == placed.destroyed_placement_key
            })
            .map(|(child, _)| child.1)
            .chain(std::iter::once(placed.destroyed_placement_key))
            .collect();
        let companions: Vec<(String, f64, f64)> = built
            .placement_frames
            .iter()
            .filter(|(other, other_frame)| {
                other.0 == placed.resource
                    && other.1 != placed.placement_key
                    && !wreck_keys.contains(&other.1)
                    && !destroyed.contains(*other)
                    && !built
                        .placement_parents
                        .get(*other)
                        .is_some_and(|parent| destroyed.contains(&(other.0.clone(), *parent)))
                    && stands_on(frame, other_frame, &standing)
            })
            .filter_map(|(other, _)| {
                let found = local_box(&built, other, frame)?;
                Some((
                    polys.get(other).cloned().unwrap_or_default(),
                    standing.outside(&found),
                    found.lo[1] - standing.hi[1],
                ))
            })
            .collect();
        out.push(Measured {
            scene: scene.to_owned(),
            resource: placed.resource.clone(),
            key: placed.placement_key,
            name: placed.name.clone(),
            poly,
            standing,
            wreck,
            parts,
            companions,
        });
    }
    out
}

/// One model's placements and the scenes they are in.
type Model<'a> = (Vec<&'a Measured>, Vec<String>);

fn f(v: f64) -> String {
    format!("{v:.0}")
}

/// **The census.** Every standing static in every mission scene, grouped by
/// its model and its wreck's; the flagged rows first.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn every_standing_model_against_its_wreck_and_companions() {
    let bytes = archive();
    let resources = assembly::bwd_resources(&bytes);
    let scenes = assembly::mission_scenes(&resources);
    let authored = AssembleOptions::AUTHORED;
    let mut all = Vec::new();
    for scene in &scenes {
        all.extend(measure_scene(&bytes, scene, authored));
    }
    // By standing model and wreck model, the first placement's numbers.
    let mut by_model: BTreeMap<(String, String), Model<'_>> = BTreeMap::new();
    for row in &all {
        let wreck = row.wreck.as_ref().map(|w| w.0.clone()).unwrap_or_default();
        let entry = by_model
            .entry((row.poly.to_ascii_uppercase(), wreck))
            .or_default();
        entry.0.push(row);
        if !entry.1.contains(&row.scene) {
            entry.1.push(row.scene.clone());
        }
    }
    let mut table = String::new();
    let _ = writeln!(
        table,
        "# Standing models against their wrecks and companions (wave 5, A5)\n\n\
         Generated by `mercs-app`'s `vehicle_alignment::every_standing_model_against_its_wreck_and_companions` \
         (`MERCS_CENSUS_OUT`), over the archive as authored, before any correction. The owner's Q4: \
         \"a corpus pass for other mis-authored vehicles would be wise.\"\n"
    );
    let _ = writeln!(
        table,
        "{} mission scenes, {} standing statics measured, {} models (by standing and wreck `POLY`).\n",
        scenes.len(),
        all.len(),
        by_model.len()
    );
    let _ = writeln!(
        table,
        "Units are world cm in the standing model's frame (x along its length as authored, y up). \
         `wreck dx/dy/dz`: the standing box's centre less the wreck's (dy: floor less floor). \
         `floor`: the standing model's lowest drawn point over its frame. \
         `wreck parts inside`: the wreck's parts hanging from a point inside the standing model's footprint. \
         `companions off`: statics authored on the standing model (turned as it is, their origin over its footprint) whose centre lies more than {WRECK_FLAG} cm outside its box. \
         A flag is a candidate; the verdict says what its blocks showed (`dump_candidate_blocks`).\n"
    );
    let _ = writeln!(
        table,
        "| flag | standing | wreck | placements | scenes | first | name | size x/y/z | floor | wreck dx | wreck dy | wreck dz | wreck parts inside | companions (off) | verdict |"
    );
    let _ = writeln!(
        table,
        "| --- | --- | --- | ---: | ---: | --- | --- | --- | ---: | ---: | ---: | ---: | ---: | --- | --- |"
    );
    let mut rows: Vec<_> = by_model.iter().collect();
    rows.sort_by_key(|((poly, wreck), (measured, _))| {
        (
            !measured.iter().any(|m| m.flagged()),
            !measured.iter().any(|m| m.sinks()),
            poly.clone(),
            wreck.clone(),
        )
    });
    let mut flagged = Vec::new();
    for ((poly, wreck), (measured, scenes)) in rows {
        let first = measured[0];
        let flag = match (
            measured.iter().any(|m| m.wreck_flagged()),
            measured.iter().any(|m| m.companions_off() > 0),
            measured.iter().any(|m| m.sinks()),
        ) {
            (true, _, _) => "wreck",
            (false, true, _) => "companions",
            (false, false, true) => "sinks",
            _ => "",
        };
        if !flag.is_empty() && flag != "sinks" {
            flagged.push(poly.clone());
        }
        let half = first.standing.half();
        let offset = first.wreck_offset();
        let companions: Vec<String> = first
            .companions
            .iter()
            .map(|(name, off, _)| {
                if *off > WRECK_FLAG {
                    format!("{name} ({})", f(*off))
                } else {
                    name.clone()
                }
            })
            .collect();
        let mut scene_list = scenes.clone();
        scene_list.sort();
        let _ = writeln!(
            table,
            "| {flag} | {poly} | {wreck} | {} | {} | {} {}#{} | {} | {}/{}/{} | {} | {} | {} | {} | {} | {} | {} |",
            measured.len(),
            if scene_list.len() > 4 {
                format!("{} ({}..)", scene_list.len(), scene_list[0])
            } else {
                scene_list.join(", ")
            },
            first.scene,
            first.resource,
            first.key,
            first.name.replace('|', "/"),
            f(2.0 * half[0]),
            f(2.0 * half[1]),
            f(2.0 * half[2]),
            f(first.standing.lo[1]),
            offset.map_or_else(String::new, |o| f(o[0])),
            offset.map_or_else(String::new, |o| f(o[1])),
            offset.map_or_else(String::new, |o| f(o[2])),
            if first.parts.0 == 0 {
                String::new()
            } else {
                format!("{} of {}", first.parts.1, first.parts.0)
            },
            companions.join(", "),
            EXAMINED
                .iter()
                .find(|(name, _)| name.eq_ignore_ascii_case(poly))
                .map_or("", |(_, verdict)| verdict)
        );
    }
    println!("{table}");
    if let Ok(path) = std::env::var("MERCS_CENSUS_OUT") {
        std::fs::write(&path, &table).unwrap_or_else(|e| panic!("{path}: {e}"));
    }
    println!("flagged: {flagged:?}");
    assert!(all.len() > 700, "the census measured {}", all.len());
    // **The control**: the one model N02 demonstrated is flagged, by its
    // wreck, 723 along its length.
    assert!(
        flagged.iter().any(|p| p.eq_ignore_ascii_case("V_BFLEEF")),
        "V_BFLEEF is the census's control"
    );
    let hull = all
        .iter()
        .find(|m| m.poly.eq_ignore_ascii_case("V_BFLEEF"))
        .expect("V_BFLEEF measured");
    let offset = hull.wreck_offset().expect("V_BFLEEF has a wreck");
    assert!(
        (offset[0].abs() - 723.0).abs() < 5.0,
        "V_BFLEEF's wreck offset {offset:?}"
    );
    // Every vehicle the census flags has been examined, and every one but
    // the corrected hull was found authored as meant.
    for poly in &flagged {
        if poly.starts_with("V_") {
            assert!(
                EXAMINED
                    .iter()
                    .any(|(name, _)| name.eq_ignore_ascii_case(poly)),
                "{poly} is flagged and not examined"
            );
        }
    }
    // **The correction closes it**, at all eleven placements in four
    // scenes: under the defaults the hull stands over its wreck, and the
    // light mount finds the hull under it.
    let mut corrected = 0;
    for scene in ["sig2scn1", "sig4scn1", "mcc4scn1", "mcc7scn1"] {
        for m in measure_scene(&bytes, scene, AssembleOptions::default()) {
            if m.poly.eq_ignore_ascii_case("V_BFLEEI") {
                assert_eq!(
                    m.companions_off(),
                    0,
                    "{scene}: the light mount on its hull"
                );
            }
            if !m.poly.eq_ignore_ascii_case("V_BFLEEF") {
                continue;
            }
            let offset = m.wreck_offset().expect("its wreck");
            assert!(
                offset[0].abs() < 5.0 && offset[2].abs() < 5.0 && offset[1].abs() < 2.0,
                "{scene} {}#{}: realigned, {offset:?} from its wreck",
                m.resource,
                m.key
            );
            assert!(!m.sinks(), "and its wheels on the floor");
            corrected += 1;
        }
    }
    assert_eq!(corrected, 11, "every V_BFLEEF placement");
}

/// **A candidate's blocks, as authored**: each block of each `POLY` named
/// in `MERCS_DUMP_POLY` (comma-separated), its vertex box and its linkage
/// vertex, in the resource's own axes. How N02 proved `V_BFLEEF`: the
/// hull's wheels sit one offset from its wreck's wheel linkages. A
/// diagnostic, not a guard.
#[cfg(feature = "instruments")]
#[test]
#[ignore = "diagnostic: needs MERCS_PRJ and MERCS_DUMP_POLY"]
fn dump_candidate_blocks() {
    let bytes = archive();
    let names = std::env::var("MERCS_DUMP_POLY").unwrap_or_else(|_| "V_BAPRTA,VCEAPRTA".to_owned());
    let group = prj_directory::parse_group(&bytes, "POLY").expect("the POLY group");
    for wanted in names.split(',') {
        let Some(symbol) = group
            .symbols
            .iter()
            .find(|s| s.name.eq_ignore_ascii_case(wanted.trim()))
        else {
            println!("{wanted}: no such POLY");
            continue;
        };
        let entry = group
            .resources
            .iter()
            .find(|e| e.id == symbol.resource_id)
            .expect("its entry");
        let content = prj_directory::resource_content(&bytes, entry).expect("its bytes");
        let resource = mercs_formats::poly::parse(content).expect("it parses");
        println!("{} ({} blocks)", symbol.name, resource.blocks.len());
        for block in &resource.blocks {
            let mut lo = [i32::MAX; 3];
            let mut hi = [i32::MIN; 3];
            for v in &block.vertices {
                for (axis, value) in [v.x, v.y, v.z].into_iter().enumerate() {
                    lo[axis] = lo[axis].min(value);
                    hi[axis] = hi[axis].max(value);
                }
            }
            println!(
                "  {:<10} {:>4} vertices  x {:>6}..{:<6} y {:>6}..{:<6} z {:>6}..{:<6} linkage {:?}",
                block.name,
                block.vertices.len(),
                lo[0],
                hi[0],
                lo[1],
                hi[1],
                lo[2],
                hi[2],
                block.linkage_vertex.map(|v| (v.x, v.y, v.z))
            );
        }
    }
}
