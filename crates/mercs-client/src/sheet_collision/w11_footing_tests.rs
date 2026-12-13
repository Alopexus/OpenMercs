// W11 (wave 5, stage 6): **Classic refuses remade structures** (the owner's
// Q19 of stage 5, "Yes.") and **the remade sheets under the structures the
// census settles** (his Q20 and Q4). Archive-backed: MERCS_PRJ and
// MERCS_WORLD_ASSETS_DIR (scratch-w5b's batch-01, which holds sig2's sheets
// and its structures and gra1's water tank, and L8's lut4 valley on the
// share, `l8/uv-2026-10-16b/packages`).
use super::*;

/// The packages under `MERCS_WORLD_ASSETS_DIR`, as a flight finds them.
fn dirs() -> Vec<std::path::PathBuf> {
    assert!(
        std::env::var(world_assets::DIR_LEVER).is_ok(),
        "{} names the packages",
        world_assets::DIR_LEVER
    );
    world_assets::package_dirs(&world_assets::roots())
}

/// **A flight whose look is Classic's draws no remade structure, even with
/// the world assets forced on; any other look draws them** (the control),
/// on sig2scn1 (the plant's neighbours, W3's 84 structure blocks) and on
/// gra1scn1, whose water tanks the census settles: there the remade tank is
/// proved and drawn at the settled placements, so the remade drawing
/// follows the settlement as the world's faces do.
#[test]
#[ignore = "needs an original MW2.PRJ and the remade packages; set MERCS_PRJ and MERCS_WORLD_ASSETS_DIR"]
fn classic_draws_no_remade_structure_and_any_other_look_does() {
    let bytes = archive();
    let dirs = dirs();
    for scene in ["sig2scn1", "gra1scn1"] {
        let (closure, world) = mission(&bytes, scene);
        let draw = |classic| world_assets::SheetDraw {
            policy: world_assets::Sheets::Never,
            relief: false,
            classic,
            colliding: std::collections::BTreeSet::new(),
            net: false,
        };
        let other = world_assets::pair(&bytes, &closure, &world, &draw(false), &dirs);
        let classic = world_assets::pair(&bytes, &closure, &world, &draw(true), &dirs);
        let structures =
            |m: &world_assets::Matched| m.substitutes.iter().filter(|s| !s.package.sheet).count();
        let refused = classic
            .report
            .iter()
            .filter(|line| line.contains("Classic refuses remade structures"))
            .count();
        println!(
            "{scene}: any other look {} remade structure blocks, Classic {} ({refused} packages refused)",
            structures(&other),
            structures(&classic)
        );
        assert!(structures(&other) > 0, "{scene}: the control draws some");
        assert_eq!(structures(&classic), 0, "{scene}: Classic draws none");
        assert!(refused > 0, "{scene}: the log says why");
        if scene == "gra1scn1" {
            assert!(!world.settled.is_empty(), "gra1's tanks settled");
            let tanks: std::collections::BTreeSet<&(String, i16)> = other
                .substitutes
                .iter()
                .filter(|s| s.package.poly.eq_ignore_ascii_case("S_1BSTNK"))
                .map(|s| &s.placement)
                .collect();
            println!("gra1scn1: the remade tank drawn at {tanks:?}");
            for at in [("GRA1ARE2", 1), ("GRA1ARE2", 4), ("GRA1ARE3", 10)] {
                let pair = (at.0.to_owned(), at.1);
                assert!(
                    world
                        .settled
                        .iter()
                        .any(|s| s.resource == at.0 && s.key == at.1),
                    "{pair:?} settled"
                );
                assert!(
                    tanks.contains(&pair),
                    "{pair:?}: the remade tank proved where the world built it"
                );
            }
        }
    }
}

/// **The remade sheets under the structures the census settles** (the
/// brief's check before settling a row that stands on a terrain sheet):
/// of the census's sheet-standing rows (gra1, lut3/4/6, iva3/5, buz1; wol's
/// trees are not settled), lut's scrap stands on a sheet a package remakes
/// (`TL1LUTRA`, L8's valley, rebuilt by L10), and since L9a and L9b so do
/// gra1's (`TL1GRAVA`) and iva's (`TL1IVAMF`) where their packages are
/// named; buz1's `TL1CRCLC`/`D` have none. For every settled placement of
/// every one of those scenes whose sheets a named package remakes, the
/// remade surface under its drawn bottom against the archive sheet's,
/// printed; and **the remade surface under every settled corner is the
/// archive sheet's, within 1 cm**: L9a's structure rule, which L10 rebuilt
/// lut4's valley with (L10's report: "every structure row 0.000 m"). lut's
/// three scenes must have their valley, so L10's packages must be named.
///
/// **What moved** (A9, stage 7): W11 wrote this over scratch-w5b's batch-01
/// and L8's valley alone, so it asserted that gra1, iva3, iva5 and buz1
/// place no remade sheet, and only that the remade valley buries no settled
/// placement deeper than the archive's sheet does, within 1.5 m (L8's valley
/// moved lut's scrap about 7 m). With L10's set, which carries L9a's and
/// L9b's ground, gra1 and iva place theirs, and every settled corner over
/// any of them stands on the archive's surface exactly; L8's valley, which
/// predates the structure rule, fails this now, as it should.
#[test]
#[ignore = "needs an original MW2.PRJ and the remade packages; set MERCS_PRJ and MERCS_WORLD_ASSETS_DIR"]
fn the_remade_valley_under_luts_settled_scrap() {
    let bytes = archive();
    let sheets = packages();
    let names: Vec<&str> = sheets.iter().map(|s| s.poly.as_str()).collect();
    println!("remade sheets found: {names:?}");
    for scene in [
        "gra1scn1", "iva3scn1", "iva5scn1", "buz1scn1", "lut3scn1", "lut4scn1", "lut6scn1",
    ] {
        let (closure, world) = mission(&bytes, scene);
        let placement = sheet_collision::place(&bytes, &closure, &world, &sheets);
        let remade: Vec<[Vector3; 3]> = placement
            .placed
            .iter()
            .flat_map(|s| s.triangles.iter().copied())
            .collect();
        println!(
            "{scene}: {} remade sheets placed ({} triangles); {} placements settled",
            placement.placed.len(),
            remade.len(),
            world.settled.len()
        );
        if scene.starts_with("lut") {
            assert!(!remade.is_empty(), "{scene}: the remade valley");
        } else if remade.is_empty() {
            continue;
        }
        let archive_sheets = world.support.polygons();
        for settled in &world.settled {
            let Some(range) = world
                .placement_faces
                .get(&(settled.resource.clone(), settled.key))
                .cloned()
            else {
                continue;
            };
            let corners: Vec<[f32; 3]> = world.faces[range]
                .iter()
                .flat_map(|f| f.positions[..f.corners].iter().map(|c| [c.x, c.y, c.z]))
                .collect();
            let lowest = corners.iter().map(|c| c[1]).fold(f32::MAX, f32::min);
            let bottom: Vec<&[f32; 3]> = corners.iter().filter(|c| c[1] <= lowest + 30.0).collect();
            let (mut remade_gap, mut archive_gap) = ((f32::MAX, f32::MIN), (f32::MAX, f32::MIN));
            let mut uncovered = 0;
            // The largest height between the two surfaces under one corner.
            let mut moved: f32 = 0.0;
            for c in &bottom {
                let remade_h = surface_at(&remade, c[0], c[2], c[1]);
                let archive_h = surface_at(archive_sheets, c[0], c[2], c[1]);
                match remade_h {
                    Some(h) => {
                        remade_gap = (remade_gap.0.min(c[1] - h), remade_gap.1.max(c[1] - h));
                    }
                    None => uncovered += 1,
                }
                if let Some(h) = archive_h {
                    archive_gap = (archive_gap.0.min(c[1] - h), archive_gap.1.max(c[1] - h));
                }
                if let (Some(r), Some(a)) = (remade_h, archive_h) {
                    moved = moved.max((r - a).abs());
                }
            }
            println!(
                "  {}#{} {}: settled bottom {lowest:.1}; gap to the archive sheet {:.1}..{:.1}, to the remade valley {:.1}..{:.1}, moved at most {moved:.2} ({uncovered} of {} corners over no remade triangle)",
                settled.resource,
                settled.key,
                settled.poly,
                archive_gap.0,
                archive_gap.1,
                remade_gap.0,
                remade_gap.1,
                bottom.len()
            );
            // The structure rule: the remade ground under a settled
            // placement is the archive's (1 unit, 1 cm, L10's tolerance).
            assert!(
                moved <= 1.0,
                "{}#{}: the remade surface {moved:.1} from the archive's under it",
                settled.resource,
                settled.key
            );
        }
    }
}

/// The height of the triangle under `(x, z)` nearest `y`, if any lies
/// under it.
fn surface_at(triangles: &[[Vector3; 3]], x: f32, z: f32, y: f32) -> Option<f32> {
    let mut best: Option<f32> = None;
    for [a, b, c] in triangles {
        let d = (b.z - c.z) * (a.x - c.x) + (c.x - b.x) * (a.z - c.z);
        if d.abs() < 1e-6 {
            continue;
        }
        let u = ((b.z - c.z) * (x - c.x) + (c.x - b.x) * (z - c.z)) / d;
        let v = ((c.z - a.z) * (x - c.x) + (a.x - c.x) * (z - c.z)) / d;
        let w = 1.0 - u - v;
        if u < -1e-4 || v < -1e-4 || w < -1e-4 {
            continue;
        }
        let h = u * a.y + v * b.y + w * c.y;
        if best.is_none_or(|b| (h - y).abs() < (b - y).abs()) {
            best = Some(h);
        }
    }
    best
}
