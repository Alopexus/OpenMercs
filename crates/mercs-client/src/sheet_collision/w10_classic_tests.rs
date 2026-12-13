// W10 (wave 5, stage 5): **Classic refuses remade sheets** (the owner's Q28
// of stage 4, "We'll refuse remade sheets under classic.") and **sig2's
// canyon sheets beside the settled power plant** (his flight note of
// 2026-10-18). Archive-backed: MERCS_PRJ and MERCS_WORLD_ASSETS_DIR (the
// remade sig2 sheets, W3s's on the share or scratch-w5b's batch-01).
use super::*;

/// sig2scn1's header under the Classic look and the Classic rules, with the
/// ground relief on (a flight that could collide with the sheets only by a
/// lever), colliding with `sheets`.
fn classic_header(bytes: &[u8], sheets: &[RecordedSheet]) -> crate::flight_record::Header {
    let mut header = header(bytes, sheets);
    let mut ruleset = mercs_campaign::ruleset::Ruleset::CLASSIC;
    ruleset.rules.ground_relief = mercs_campaign::ruleset::GroundRelief::Detailed;
    ruleset.rules.ground_relief_strength = mercs_campaign::ruleset::GROUND_RELIEF_STRENGTH;
    ruleset.rules.empty_sections = mercs_campaign::ruleset::EmptySections::Lost;
    assert!(crate::dressing::classic_look(&ruleset.presentation));
    header.ruleset = crate::flight_record::to_hex(&mercs_campaign::save::encode_ruleset(&ruleset));
    header
}

/// **A new Classic flight collides with no remade sheet, and a recording
/// made under Classic with them replays over them.** A new flight's choice
/// (no pin) with the world assets lever on and the relief on: under the
/// Classic look, none; under any other, sig2's nine (the control). Then a
/// recording whose header names the nine, flown under the Classic look,
/// replays colliding with them (its support holds their triangles), as one
/// recorded with none collides with the archive's faces.
#[test]
#[ignore = "needs an original MW2.PRJ and the remade sheets; set MERCS_PRJ and MERCS_WORLD_ASSETS_DIR"]
fn classic_refuses_remade_sheets_and_a_recording_keeps_them() {
    let mut env = crate::test_switches::Environment::hold();
    env.set(world_assets::LEVER, "remade");
    env.set(world_assets::SHEETS_LEVER, "relief");
    let bytes = archive();
    let sheets = records(&bytes);
    assert_eq!(sheets.len(), 9, "sig2scn1's nine sheets");

    // A new flight: what `for_flight` chooses with no pin.
    let mut client = built(&bytes, classic_header(&bytes, &[])).expect("the mission builds");
    let (closure, world) = mission(&bytes, "sig2scn1");
    let before = client.runtime.support.polygons().len();
    pin(None);
    let classic = for_flight(&bytes, &closure, &world, &mut client.runtime, true, true)
        .expect("a new flight chooses");
    assert!(classic.records.is_empty(), "Classic collides with none");
    assert_eq!(client.runtime.support.polygons().len(), before);
    let draw = world_assets::SheetDraw::of_flight(true, true, classic.colliding());
    for sheet in &sheets {
        assert_eq!(
            draw.refuses(&sheet.poly, &sheet.key),
            refused_under_classic(true),
            "{}: Classic draws none",
            sheet.poly
        );
    }
    let mut control = built(&bytes, classic_header(&bytes, &[])).expect("the mission builds");
    let enhanced = for_flight(&bytes, &closure, &world, &mut control.runtime, true, false)
        .expect("a new flight chooses");
    assert_eq!(enhanced.records.len(), 9, "the control: any other look takes the nine");
    println!(
        "a new flight: Classic {} sheets, the control {} (support {} -> {} polygons)",
        classic.records.len(),
        enhanced.records.len(),
        before,
        control.runtime.support.polygons().len()
    );

    // A recording made under Classic with the sheets replays over them.
    let recorded = built(&bytes, classic_header(&bytes, &sheets)).expect("the mission builds");
    let original = built(&bytes, classic_header(&bytes, &[])).expect("the mission builds");
    let (with, without) = (
        recorded.runtime.support.polygons().len(),
        original.runtime.support.polygons().len(),
    );
    println!("a Classic recording: support {with} polygons with its sheets, {without} without");
    assert!(
        with > without + 100_000,
        "the recording's remade sheets are collided with"
    );
}

/// **The remade canyon leaves the power plant's floor open**: no remade
/// sheet triangle of sig2scn1 comes within its footprints, so lowering the
/// plant buries nothing in a sheet and stands nothing on one. Measured from
/// each of the plant's drawn placements (towers, transformer, stubs,
/// wrecks), widened by 10 m: the nearest remade and archive sheet corner,
/// and the highest corner of either within the widened footprint.
#[test]
#[ignore = "needs an original MW2.PRJ and the remade sheets; set MERCS_PRJ and MERCS_WORLD_ASSETS_DIR"]
fn the_remade_canyon_leaves_the_power_plants_floor_open() {
    let bytes = archive();
    let (closure, world) = mission(&bytes, "sig2scn1");
    assert_eq!(world.settled.len(), 11, "the plant settled");
    let placement = sheet_collision::place(&bytes, &closure, &world, &packages());
    assert_eq!(placement.placed.len(), 9, "sig2scn1 places nine sheets");
    const WIDEN: f32 = 1_000.0;
    let mut keys: Vec<i16> = world
        .placement_faces
        .keys()
        .filter(|(resource, _)| resource == "SIG2ARE2")
        .map(|(_, key)| *key)
        .collect();
    keys.sort_unstable();
    // The archive's faces a shot or a foot can meet, the plant's own aside.
    let archive_sheets: Vec<[Vector3; 3]> = world
        .scenery
        .iter()
        .zip(&world.scenery_keys)
        .filter(|(_, (resource, _))| resource != "SIG2ARE2")
        .filter_map(|(target, _)| target.polygons)
        .flat_map(|range| {
            world.scenery_polygons
                [range.start as usize..(range.start + range.count) as usize]
                .iter()
                .copied()
        })
        .collect();
    for key in keys {
        let range = world.placement_faces[&("SIG2ARE2".to_owned(), key)].clone();
        let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
        for face in &world.faces[range] {
            for c in &face.positions[..face.corners] {
                for (axis, v) in [c.x, c.y, c.z].into_iter().enumerate() {
                    lo[axis] = lo[axis].min(v);
                    hi[axis] = hi[axis].max(v);
                }
            }
        }
        let distance = |p: &Vector3| {
            let dx = (lo[0] - p.x).max(p.x - hi[0]).max(0.0);
            let dz = (lo[2] - p.z).max(p.z - hi[2]).max(0.0);
            (dx * dx + dz * dz).sqrt()
        };
        let survey = |triangles: &mut dyn Iterator<Item = &[Vector3; 3]>| {
            let (mut nearest, mut highest_inside, mut inside) = (f32::MAX, f32::MIN, 0usize);
            for t in triangles {
                for p in t {
                    let d = distance(p);
                    nearest = nearest.min(d);
                    if d <= WIDEN {
                        inside += 1;
                        highest_inside = highest_inside.max(p.y);
                    }
                }
            }
            (nearest, inside, highest_inside)
        };
        let remade = survey(&mut placement.placed.iter().flat_map(|s| s.triangles.iter()));
        let original = survey(&mut archive_sheets.iter());
        println!(
            "SIG2ARE2#{key}: x {:.0}..{:.0}, y {:.0}..{:.0}, z {:.0}..{:.0}; remade sheets: nearest corner {:.0}, {} corners within {WIDEN:.0} (highest {:.0}); archive sheets: nearest {:.0}, {} within (highest {:.0})",
            lo[0], hi[0], lo[1], hi[1], lo[2], hi[2], remade.0, remade.1, remade.2, original.0, original.1, original.2
        );
        assert_eq!(remade.1, 0, "SIG2ARE2#{key}: a remade sheet reaches the plant");
    }
}
