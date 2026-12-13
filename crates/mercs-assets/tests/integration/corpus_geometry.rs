//! Validates the mesh converter against the original archive.
//!
//! **Ignored by default.** It needs the original `MW2.PRJ`, which is not in this
//! repository and never will be. Run it against a legitimately owned copy:
//!
//! ```text
//! MERCS_PRJ=".../MW2.PRJ" cargo test -p mercs-assets --test integration corpus_geometry:: -- --ignored --nocapture
//! ```
//!
//! It compares against figures an earlier investigation published by a
//! different route, so agreement is a genuine cross-check rather than this
//! code confirming itself.

use mercs_assets::mesh::{self, Basis};
use mercs_formats::{poly, prj_directory};

/// Documented in `docs/formats/poly.md`: the strict corpus, counting only
/// resources that parse cleanly with zero residual.
/// The strict face total: resources that parse cleanly with zero residual.
/// `poly.md` states it explicitly, and it is the figure an independently
/// written reader reproduces because a reader honouring the abort never sees
/// the other 79 faces.
const STRICT_FACES: usize = 198_078;

/// Reads the archive, distinguishing "not requested" from "requested and
/// broken". Collapsing the two would let a typo in the path look exactly like a
/// deliberately skipped test.
fn archive() -> Option<Vec<u8>> {
    let path = std::env::var("MERCS_PRJ").ok()?;
    match std::fs::read(&path) {
        Ok(bytes) => Some(bytes),
        Err(error) => panic!("MERCS_PRJ is set to {path:?} but it could not be read: {error}"),
    }
}

#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn the_converter_reproduces_the_published_strict_corpus() {
    let Some(bytes) = archive() else {
        panic!("MERCS_PRJ is not set; point it at an original archive");
    };
    let group = prj_directory::parse_group(&bytes, "POLY").expect("POLY group should parse");

    let mut blocks = 0usize;
    let mut vertices = 0usize;
    let mut faces = 0usize;
    let mut clean_resources = 0usize;
    let mut failed_resources = 0usize;
    let mut degenerate = 0usize;
    let mut truncated = 0usize;
    let mut out_of_range = 0usize;
    let mut empty_envelopes = 0usize;

    for entry in &group.resources {
        let Ok(content) = prj_directory::resource_content(&bytes, entry) else {
            continue;
        };
        // Strict: a resource that fails to parse contributes nothing at all,
        // because the original's loader aborts and never reaches the rest.
        let Ok(resource) = poly::parse(content) else {
            failed_resources += 1;
            continue;
        };
        clean_resources += 1;
        let mesh = mesh::build(&resource, Basis::RightHandedNegatedZ);
        if mesh.blocks.is_empty() {
            empty_envelopes += 1;
        }
        blocks += mesh.blocks.len();
        for block in &mesh.blocks {
            vertices += block.vertices.len();
            degenerate += block.degenerate_faces;
            truncated += block.truncated_faces;
            out_of_range += mesh::out_of_range_triangles(block);
        }
        faces += resource.blocks.iter().map(|b| b.faces.len()).sum::<usize>();
    }

    println!("resources parsing cleanly : {clean_resources}");
    println!("resources failing to parse: {failed_resources}");
    println!("blocks                    : {blocks}");
    println!("vertices                  : {vertices}");
    println!("faces                     : {faces}");
    println!("zero-block envelopes      : {empty_envelopes}");
    println!("faces under three indices : {degenerate}");
    println!("declared beyond stored    : {truncated}");
    println!("triangles out of range    : {out_of_range}");

    // Reconciliation, printed so the three bases can be told apart rather than
    // conflated. `poly.md` publishes the permissive and the strict totals; a
    // streaming walk that discards a block failing mid-face lands on a third,
    // which is what this crate's reader does. Quoting the wrong one looks
    // exactly like a defect in the reader.
    let mut lenient_blocks = 0usize;
    let mut lenient_vertices = 0usize;
    let mut lenient_faces = 0usize;
    let mut matching_blocks = 0usize;
    let mut matching_vertices = 0usize;
    let mut matching_faces = 0usize;
    for entry in &group.resources {
        let Ok(content) = prj_directory::resource_content(&bytes, entry) else {
            continue;
        };
        for block in poly::blocks_of(content).flatten() {
            lenient_blocks += 1;
            lenient_vertices += block.vertices.len();
            lenient_faces += block.faces.len();
            if block.integrity_report().all_slots_matches {
                matching_blocks += 1;
                matching_vertices += block.vertices.len();
                matching_faces += block.faces.len();
            }
        }
    }
    println!("--- lenient (every block a walk yields) ---");
    println!("blocks {lenient_blocks}, vertices {lenient_vertices}, faces {lenient_faces}");
    println!("--- integrity-matching subset ---");
    println!("blocks {matching_blocks}, vertices {matching_vertices}, faces {matching_faces}");

    assert_eq!(faces, STRICT_FACES, "strict face count");
}

/// The chirality convention, checked against the archive rather than a fixture:
/// converting must leave X untouched and negate Z, on real geometry.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn conversion_negates_z_and_preserves_x_across_the_corpus() {
    let Some(bytes) = archive() else {
        panic!("MERCS_PRJ is not set; point it at an original archive");
    };
    let group = prj_directory::parse_group(&bytes, "POLY").expect("POLY group should parse");

    let mut compared = 0usize;
    for entry in group.resources.iter().take(3_000) {
        let Ok(content) = prj_directory::resource_content(&bytes, entry) else {
            continue;
        };
        let Ok(resource) = poly::parse(content) else {
            continue;
        };
        let authored = mesh::build(&resource, Basis::LeftHandedAsAuthored);
        let converted = mesh::build(&resource, Basis::RightHandedNegatedZ);
        for (a, c) in authored.blocks.iter().zip(&converted.blocks) {
            for (av, cv) in a.vertices.iter().zip(&c.vertices) {
                assert_eq!(av.x, cv.x);
                assert_eq!(av.y, cv.y);
                assert_eq!(av.z, -cv.z);
                compared += 1;
            }
        }
    }
    println!("vertices compared: {compared}");
    assert!(compared > 10_000, "only {compared} vertices compared");
}

/// Decode every `CEL` record the archive holds, to establish that the two
/// classes are handled and that nothing panics on real data.
///
/// Class A needs an external palette, which the archive supplies separately;
/// any palette is enough to prove the index path, since the question here is
/// coverage rather than colour fidelity.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn every_image_record_decodes() {
    use mercs_assets::texture;
    use mercs_formats::palette;

    let Some(bytes) = archive() else {
        panic!("MERCS_PRJ is not set; point it at an original archive");
    };

    let pal_group = prj_directory::parse_group(&bytes, "PAL").ok();
    let a_palette = pal_group.as_ref().and_then(|group| {
        group.resources.iter().find_map(|entry| {
            let content = prj_directory::resource_content(&bytes, entry).ok()?;
            palette::parse_pal(content).ok()
        })
    });
    let a_palette = a_palette.expect("the archive should hold at least one palette");

    let group = prj_directory::parse_group(&bytes, "CEL").expect("CEL group should parse");
    let mut class_a = 0usize;
    let mut class_b = 0usize;
    let mut failed = 0usize;
    let mut texels = 0usize;
    let mut gate_failures_a = 0usize;
    let mut gate_failures_b = 0usize;
    let mut with_reserved = 0usize;
    let mut graded = 0usize;

    for entry in &group.resources {
        let Ok(content) = prj_directory::resource_content(&bytes, entry) else {
            continue;
        };
        match texture::decode(content, Some(&a_palette)) {
            Ok(decoded) => {
                match decoded.class {
                    mercs_formats::cel::CelClass::A => class_a += 1,
                    mercs_formats::cel::CelClass::B => class_b += 1,
                }
                texels += decoded.image.pixels.len() / 4;
                if !decoded.passes_dimension_gate {
                    match decoded.class {
                        mercs_formats::cel::CelClass::A => gate_failures_a += 1,
                        mercs_formats::cel::CelClass::B => gate_failures_b += 1,
                    }
                }
                if decoded.reserved_index_texels > 0 {
                    with_reserved += 1;
                }
                if decoded.image.pixels.chunks_exact(4).any(|t| t[3] != 255) {
                    graded += 1;
                }
            }
            Err(_) => failed += 1,
        }
    }

    println!("class A records      : {class_a}");
    println!("class B records      : {class_b}");
    println!("records failing      : {failed}");
    println!("texels decoded       : {texels}");
    println!("dimension-gate fails : class A {gate_failures_a}, class B {gate_failures_b}");
    println!("records using index 255: {with_reserved}");
    println!("records with non-opaque texels: {graded}");

    // The complete class split, from docs/formats/cel.md.
    assert_eq!(class_a, 1_469, "class A record count");
    assert_eq!(class_b, 1_158, "class B record count");
    assert_eq!(failed, 0, "{failed} records failed to decode");

    // The runtime accessor requires both dimensions to be a power of two and at
    // most 128. The specification states the two classes separately and they
    // must not be conflated: 769 of 1,469 class A records pass, and 1,149 of
    // 1,158 class B records pass. A record failing the gate still parses
    // cleanly, so the result is reported alongside it rather than applied as a
    // validity rule.
    assert_eq!(
        gate_failures_a,
        1_469 - 769,
        "class A dimension-gate failures"
    );
    assert_eq!(gate_failures_b, 9, "class B dimension-gate failures");
}

/// A chassis model's parts stack into a Mech.
///
/// **This is the test the disassembled-Mech bug slipped past.** Every check here
/// held while the model was broken except the vertical ordering: the aggregate
/// bounding box was Mech-shaped, the feet were symmetric about the centre line and
/// the part names were all present, because each part sat at its own local offset
/// rather than composed through its parent. The ordering is what distinguishes a
/// posed model from a pile of correctly-shaped pieces.
///
/// Asserted on the Timber Wolf because it is the chassis the client flies and the
/// one whose fifteen level-1 parts are named in the handover.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn a_chassis_models_parts_stack_into_a_mech() {
    let Some(bytes) = archive() else {
        panic!("MERCS_PRJ is not set; point it at an original archive");
    };
    let model = mercs_assets::chassis_model::geometry(&bytes, "timbrwlf", 1);
    assert_eq!(model.parts, 15, "the Timber Wolf's level-1 part count");

    let (mut lo, mut hi) = (f32::MAX, f32::MIN);
    for face in &model.triangles {
        for v in face {
            lo = lo.min(v.y);
            hi = hi.max(v.y);
        }
    }

    // **The model stands on its own origin.** A composed chassis has its feet at
    // `y ≈ 0`; the broken one had them 532 units below it, because the toes were
    // never composed through the legs.
    assert!(
        lo.abs() < 0.05 * model.height(),
        "the lowest vertex should rest near the origin, not at {lo} of a {} tall model",
        model.height()
    );
    assert!(
        hi > 0.9 * model.height(),
        "and the highest should be near the top: {hi} of {}",
        model.height()
    );
    assert!(
        model.feet_offset().abs() < 0.05 * model.height(),
        "so no lift is needed to stand it on the ground: {}",
        model.feet_offset()
    );
    println!(
        "timbrwlf: {} parts, y {:.0}..{:.0}, height {:.0}, feet offset {:.1}",
        model.parts,
        lo,
        hi,
        model.height(),
        model.feet_offset()
    );
}

/// A chassis model comes out facing **forward**.
///
/// The check is the archive's own naming rather than anyone's idea of Mech anatomy:
/// a walking chassis authors two toes per foot, one marked front and one marked
/// rear, and in world axes the front one must sit at greater `Z` because heading
/// zero points along `+Z`. See
/// [model-space chirality](../../../docs/reverse-engineering/model-space-chirality.md).
///
/// It passes only when **both** conversions are applied — the basis negation of `Z`
/// and the half-turn into world axes. Either one alone leaves the front toe behind
/// the rear one.
///
/// **Asserted on the Crab, not the Timber Wolf.** The Timber Wolf is one of the
/// chassis that inverts this test in authored space — front toe at mean `Z` −96.5
/// against the rear toe's +48.0 — and the chirality document records sixteen such
/// models without settling whether they are genuinely mirrored or merely named
/// differently. Asserting on it would be asserting a reading nobody has
/// established.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn a_chassis_model_faces_forward_in_world_axes() {
    use mercs_assets::chassis_model::to_world_axes;
    use mercs_assets::{lod, mesh, scene};
    use mercs_formats::bwd;
    use mercs_formats::bwd_scene;

    let Some(bytes) = archive() else {
        panic!("MERCS_PRJ is not set; point it at an original archive");
    };
    let bwd_group = prj_directory::parse_group(&bytes, "BWD").expect("BWD");
    let poly_group = prj_directory::parse_group(&bytes, "POLY").expect("POLY");
    let by_id: std::collections::BTreeMap<u16, _> =
        poly_group.resources.iter().map(|r| (r.id, r)).collect();
    let name_by_id: std::collections::BTreeMap<u16, &str> = poly_group
        .symbols
        .iter()
        .map(|s| (s.resource_id, s.name.as_str()))
        .collect();

    let symbol = bwd_group
        .symbols
        .iter()
        .find(|s| s.name.eq_ignore_ascii_case("crab"))
        .expect("the archive should hold a crab");
    let entry = bwd_group
        .resources
        .iter()
        .find(|r| r.id == symbol.resource_id)
        .expect("its resource");
    let content = prj_directory::resource_content(&bytes, entry).expect("readable");
    let file = bwd::parse(content).expect("parses");
    let chunks = bwd_scene::scene_chunks(content, &file).expect("scene chunks");
    let resolved = bwd_scene::resolve(&chunks, bwd_scene::PLACEMENT_ROTATION_ORDER);
    let assembled = scene::assemble(&resolved, mesh::Basis::RightHandedNegatedZ, |id| {
        let e = by_id.get(&u16::try_from(id).ok()?)?;
        let c = prj_directory::resource_content(&bytes, e).ok()?;
        Some(mesh::build(
            &mercs_formats::poly::parse(c).ok()?,
            mesh::Basis::RightHandedNegatedZ,
        ))
    });

    let mean_world_z = |wanted: &str| -> Option<f32> {
        for instance in &assembled.instances {
            let name = u16::try_from(instance.geometry_id)
                .ok()
                .and_then(|id| name_by_id.get(&id).copied())?;
            if !name.to_ascii_uppercase().contains(wanted) {
                continue;
            }
            if lod::parse(name).is_none_or(|d| d.level != 1) {
                continue;
            }
            let sum: f64 = instance
                .vertices
                .iter()
                .map(|v| f64::from(to_world_axes(*v).z))
                .sum();
            return Some((sum / instance.vertices.len().max(1) as f64) as f32);
        }
        None
    };
    let front = mean_world_z("LFTOE").expect("the crab authors a left front toe");
    let rear = mean_world_z("LRTOE").expect("the crab authors a left rear toe");
    println!("crab left foot in world axes: front toe Z {front:.1}, rear toe Z {rear:.1}");
    assert!(
        front > rear,
        "the front toe must be forward of the rear toe in world axes; got front \
         {front:.1} against rear {rear:.1}, which means the model is yawed half a turn"
    );
}

/// **A limb's parts have to reach each other**, across every chassis in the
/// archive.
///
/// This is the check the legs fault needed and did not have. Everything that was
/// asserted about an assembled chassis before it — the part count, the bounding
/// box, the left/right symmetry, the feet reaching `y ≈ 0` — is a property of
/// `X` and `Y`, and the fault was entirely in `Z`: the placement transform was
/// not taking the basis change the vertices took, so every part sat at twice its
/// authored `z` from where it belongs. A Timber Wolf's feet floated in mid-air
/// behind its shins and every aggregate check passed.
///
/// The measure is the gap between two adjacent parts' bounding boxes, which
/// **understates** the fault — two boxes can overlap while the parts inside them
/// do not touch — and is used anyway because it is cheap and can only
/// under-report. The thresholds are set against the measured corpus rather than
/// at zero: some joints genuinely do not overlap in the authored art.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn a_limbs_parts_reach_each_other_across_the_archive() {
    use mercs_assets::chassis_model::to_world_axes;
    use mercs_assets::{lod, mesh, scene};
    use mercs_formats::{bwd, bwd_scene};

    let Some(bytes) = archive() else {
        panic!("MERCS_PRJ is not set; point it at an original archive");
    };
    let bwd_group = prj_directory::parse_group(&bytes, "BWD").expect("BWD");
    let poly_group = prj_directory::parse_group(&bytes, "POLY").expect("POLY");
    let by_id: std::collections::BTreeMap<u16, _> =
        poly_group.resources.iter().map(|r| (r.id, r)).collect();
    let name_by_id: std::collections::BTreeMap<u16, &str> = poly_group
        .symbols
        .iter()
        .map(|s| (s.resource_id, s.name.as_str()))
        .collect();

    let separation = |a: &([f32; 3], [f32; 3]), b: &([f32; 3], [f32; 3])| -> f32 {
        (0..3).fold(0.0f32, |worst, i| {
            worst.max((a.0[i] - b.1[i]).max(b.0[i] - a.1[i]).max(0.0))
        })
    };

    let (mut joints, mut apart, mut total) = (0usize, 0usize, 0.0f64);
    for symbol in &bwd_group.symbols {
        let Some(entry) = bwd_group
            .resources
            .iter()
            .find(|r| r.id == symbol.resource_id)
        else {
            continue;
        };
        let Ok(content) = prj_directory::resource_content(&bytes, entry) else {
            continue;
        };
        let Ok(file) = bwd::parse(content) else {
            continue;
        };
        let Ok(chunks) = bwd_scene::scene_chunks(content, &file) else {
            continue;
        };
        let resolved = bwd_scene::resolve(&chunks, bwd_scene::PLACEMENT_ROTATION_ORDER);
        let assembled = scene::assemble(&resolved, mesh::Basis::RightHandedNegatedZ, |id| {
            let e = by_id.get(&u16::try_from(id).ok()?)?;
            let c = prj_directory::resource_content(&bytes, e).ok()?;
            Some(mesh::build(
                &mercs_formats::poly::parse(c).ok()?,
                mesh::Basis::RightHandedNegatedZ,
            ))
        });

        let mut boxes: std::collections::BTreeMap<String, ([f32; 3], [f32; 3])> =
            std::collections::BTreeMap::new();
        for instance in &assembled.instances {
            let Some(name) = u16::try_from(instance.geometry_id)
                .ok()
                .and_then(|id| name_by_id.get(&id).copied())
            else {
                continue;
            };
            if lod::parse(name).is_none_or(|d| d.level != 1) || instance.triangles.is_empty() {
                continue;
            }
            let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
            for v in instance.vertices.iter().copied().map(to_world_axes) {
                for (i, c) in [v.x, v.y, v.z].into_iter().enumerate() {
                    lo[i] = lo[i].min(c);
                    hi[i] = hi[i].max(c);
                }
            }
            boxes.insert(name.to_ascii_uppercase(), (lo, hi));
        }

        for side in ['L', 'R'] {
            let find = |suffix: &str| -> Option<&([f32; 3], [f32; 3])> {
                boxes.iter().find_map(|(k, v)| {
                    (k.len() >= 5
                        && k.ends_with(suffix)
                        && k.as_bytes()[k.len() - 5] as char == side)
                        .then_some(v)
                })
            };
            for (a, b) in [("ULEG", "LLEG"), ("LLEG", "FTOE"), ("LLEG", "RTOE")] {
                let (Some(x), Some(y)) = (find(a), find(b)) else {
                    continue;
                };
                joints += 1;
                let gap = separation(x, y);
                total += f64::from(gap);
                if gap > 1.0 {
                    apart += 1;
                }
            }
        }
    }

    let mean = total / joints.max(1) as f64;
    println!("limb joints {joints}, {apart} separated, mean gap {mean:.1} units");
    assert_eq!(joints, 322, "the archive's limb joints");
    // Measured at 4.0 and 34 with the placement transform converted, against
    // 10.9 and 54 without. The bounds are loose enough not to pin the art and
    // tight enough that reverting the conversion fails them.
    assert!(mean < 6.0, "mean limb-joint gap {mean:.1} units");
    assert!(apart < 44, "{apart} limb joints separated at all");
}

/// **The fire origins are authored, and the archive says which body location each
/// serves.** A `POFO` chunk carries an instance key and a body location; the
/// original resolves the key to a scene node, stores the node in an eight-entry
/// array on the firing object, and the weapon update picks one of them by the
/// firing slot's own body location and hands it to the projectile creator as the
/// shot's origin.
///
/// This is the measurement the reading rests on, and it is a corpus measurement
/// rather than a trace, which is what makes it checkable:
///
/// - every location the archive authors is in `0..=7`, matching an array the
///   original clears eight entries of;
/// - **the arms and the legs are unanimous** — across all sixty-three Mech-shaped
///   chassis that author any, location 4 is always on the opposite side of the
///   centre line from 5, and 6 from 7, with the lower index on the same side every
///   time. Four consecutive mirrored pairs is not something a wrong ordering
///   produces;
/// - the one chassis of the sixty-four that authors none is `BODYSUIT`, an unarmed
///   figure, which is the answer a correct reading should give.
///
/// The torsos are the exception and it is recorded rather than corrected: pair
/// `1`/`3` mirrors on every chassis too, but which of the two is on which side
/// disagrees between chassis. See the assertion below.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn every_mech_chassis_authors_the_eight_fire_origins() {
    use mercs_assets::chassis_model;

    let Some(bytes) = archive() else {
        panic!("MERCS_PRJ is not set; point it at an original archive");
    };
    let group = prj_directory::parse_group(&bytes, "BWD").expect("BWD group should parse");
    let mut names: Vec<&str> = group.symbols.iter().map(|s| s.name.as_str()).collect();
    names.sort_unstable();
    names.dedup();

    let mut mechs = 0usize;
    let mut complete = 0usize;
    let mut silent: Vec<&str> = Vec::new();
    // Per mirror pair, how many chassis put the lower index on which side.
    let mut lower_negative = [0usize; 3];
    let mut lower_positive = [0usize; 3];
    let mut unpaired = [0usize; 3];

    for name in names {
        let model = chassis_model::geometry(&bytes, name, chassis_model::NEAREST_DETAIL_LEVEL);
        // "Mech-shaped" is asked of the geometry rather than of a name list: a
        // chassis with two named arms is one, and the list would be a second
        // opinion that could drift from the archive.
        if model.part_box("_LARM").is_none() || model.part_box("_RARM").is_none() {
            continue;
        }
        mechs += 1;
        let authored = model.fire_origins.iter().filter(|o| o.is_some()).count();
        if authored == 0 {
            silent.push(name);
            continue;
        }
        assert_eq!(
            authored, 8,
            "{name} authors {authored} fire origins, not all eight"
        );
        complete += 1;
        for (pair, (low, high)) in [(1usize, 3usize), (4, 5), (6, 7)].into_iter().enumerate() {
            match (model.fire_origins[low], model.fire_origins[high]) {
                (Some(a), Some(b)) if a[0] < 0.0 && b[0] > 0.0 => lower_negative[pair] += 1,
                (Some(a), Some(b)) if a[0] > 0.0 && b[0] < 0.0 => lower_positive[pair] += 1,
                _ => unpaired[pair] += 1,
            }
        }
    }

    println!("Mech-shaped chassis: {mechs}, authoring all eight: {complete}");
    println!("  authoring none: {silent:?}");
    for (pair, label) in ["torsos 1/3", "arms 4/5", "legs 6/7"]
        .into_iter()
        .enumerate()
    {
        println!(
            "  {label}: lower index at -x on {}, at +x on {}, not a pair {}",
            lower_negative[pair], lower_positive[pair], unpaired[pair]
        );
    }

    assert_eq!(mechs, 64, "the Mech-shaped corpus should be sixty-four");
    assert_eq!(complete, 63, "sixty-three of them should author all eight");
    assert_eq!(
        silent,
        vec!["BODYSUIT"],
        "only the unarmed figure should author no fire origin"
    );

    // **Every pair is a pair.** Whatever the two sides are called, the two members
    // of each pair are on opposite sides of the centre line on every chassis. A
    // reading that had the eight in the wrong order would break this immediately.
    for (pair, label) in ["torsos 1/3", "arms 4/5", "legs 6/7"]
        .into_iter()
        .enumerate()
    {
        assert_eq!(
            unpaired[pair], 0,
            "{label} straddle the centre line unevenly"
        );
    }

    // **The arms and the legs are unanimous and the torsos are not.** 43 chassis
    // put location 1 on one side and 20 put it on the other, while all 63 agree
    // about 4 against 5 and 6 against 7. That is an inconsistency in the archive,
    // not in this reader: the torso origins are the two closest to the centre line
    // and a swapped pair there is the least visible mistake to make.
    //
    // **Nothing is corrected for it.** The original does this same lookup by the
    // same index, so reproducing the archive puts a shot exactly where the
    // original put it; a "fix" here would be a divergence dressed as a repair.
    assert_eq!(lower_positive[1], 0, "the arms should be unanimous");
    assert_eq!(lower_positive[2], 0, "the legs should be unanimous");
    assert_eq!(
        (lower_negative[0], lower_positive[0]),
        (43, 20),
        "the torso pair's split across the corpus has moved"
    );
}
