// L11: spa3scn1's cave remade (the station's ice, docs/world-assets/
// geometric-rollout.md, section L11). W15's two archive tests of the cave
// (mercs-app's world_collision: 400 walks at full throttle into the walls,
// 400 runs of jumps onto them, RULE 55) run again over the remade sheets as
// a flight collides with them: the cave's floor T_1ICEFL and its walls and
// roof T_1IBNON, with the deck, crags and plate, from MERCS_WORLD_ASSETS_DIR,
// under the Enhanced rules with the ground relief on (the sheets collide
// remade only under it; spa3 has no relief to raise). Each runs under
// WorldCollision::Before as the control that must let a Mech out and under
// Recovered, which must not; the archive's own cave under Before runs first
// as the control that the instrument sees a Mech leave (W15's tests: 15 walks
// and 37 jump runs out). A walk or run escapes as W15's do: set up more
// than 3 m in one tick (a walk), under the floor plane for over ten ticks,
// out of the cave's footprint (here the original's and the remake's, whose
// walls are carved back into the rock), or over 100 m (the deck).
//
// MERCS_L11_CAVE=walk|jump|all chooses the tests (default all); the archive's
// own sheets are W15's tests, run as they are.
use super::*;
use mercs_sim::mech::MechInput;
use mercs_sim::mission_runtime::MissionRuntime;
use mercs_sim::world_collision::WorldCollision;

fn normal_y(p: &[Vector3; 3]) -> f32 {
    let [a, b, c] = p;
    (b.z - a.z) * (c.x - a.x) - (b.x - a.x) * (c.z - a.z)
}

fn over(p: &[Vector3; 3], x: f32, z: f32) -> bool {
    let [a, b, c] = p;
    let area = (b.x - a.x) * (c.z - a.z) - (c.x - a.x) * (b.z - a.z);
    if area.abs() < 1e-3 {
        return false;
    }
    let u = ((b.x - x) * (c.z - z) - (c.x - x) * (b.z - z)) / area;
    let v = ((c.x - x) * (a.z - z) - (a.x - x) * (c.z - z)) / area;
    u >= 0.0 && v >= 0.0 && u + v <= 1.0
}

/// The cave's floor and walls, the original's and the remake's, in the world.
struct Cave {
    floor: Vec<[Vector3; 3]>,
    walls: Vec<[Vector3; 3]>,
    remade_floor: Vec<[Vector3; 3]>,
    remade_walls: Vec<[Vector3; 3]>,
    records: Vec<RecordedSheet>,
}

/// `None` where `MERCS_WORLD_ASSETS_DIR` names no remade spa3 cave (the
/// archive run names the flown packages it was given, which may not carry
/// L11's folder): the test then says so and waits for that folder.
fn cave(bytes: &[u8]) -> Option<Cave> {
    let (closure, world) = mission(bytes, "spa3scn1");
    let placement = sheet_collision::place(bytes, &closure, &world, &packages());
    let original = |i: usize| -> Vec<[Vector3; 3]> {
        let r = world.scenery[i].polygons.expect("a sheet's polygons");
        world.scenery_polygons[r.start as usize..(r.start + r.count) as usize].to_vec()
    };
    let mut out = Cave {
        floor: Vec::new(),
        walls: Vec::new(),
        remade_floor: Vec::new(),
        remade_walls: Vec::new(),
        records: placement
            .records
            .iter()
            .filter(|r| r.poly.starts_with("T_1I") || r.poly.starts_with("T_1Y"))
            .map(|r| RecordedSheet::of(r, sheet_collision::CHUNK_TRIANGLES))
            .collect(),
    };
    for sheet in &placement.placed {
        match sheet.poly.as_str() {
            "T_1ICEFL" => {
                out.floor = original(sheet.scenery);
                out.remade_floor.clone_from(&sheet.triangles);
            }
            "T_1IBNON" => {
                out.walls = original(sheet.scenery);
                out.remade_walls.clone_from(&sheet.triangles);
            }
            _ => {}
        }
    }
    (!out.remade_floor.is_empty() && !out.remade_walls.is_empty()).then_some(out)
}

/// spa3scn1 under the Enhanced rules with the ground relief on, colliding
/// with the remade sheets `records` (none: the archive's).
fn cave_case(bytes: &[u8], records: &[RecordedSheet]) -> crate::Client {
    let mut record = header(bytes, &[]);
    record.arguments[0] = "spa3scn1".to_owned();
    let mut rules = mercs_campaign::ruleset::Ruleset::ENHANCED;
    rules.rules.ground_relief = mercs_campaign::ruleset::GroundRelief::Detailed;
    rules.rules.ground_relief_strength = 20.0;
    record.ruleset = crate::flight_record::to_hex(&mercs_campaign::save::encode_ruleset(&rules));
    record.set_remade_sheets(records);
    built(bytes, record).expect("spa3scn1 builds")
}

fn place_at(
    rt: &mut MissionRuntime,
    fresh: &mercs_sim::mech::MechState,
    at: Vector3,
    heading: f32,
) {
    rt.pilots[0].mech = fresh.clone();
    rt.pilots[0].collision = Default::default();
    rt.pilots[0].mech.position = at;
    rt.pilots[0].previous_position = at;
    rt.pilots[0].mech.heading_degrees = heading;
    rt.pilots[0].mech.previous_heading_degrees = heading;
    rt.pilots[0].mech.power = mercs_sim::movement::PowerState::default();
}

/// W15's starts: the middle of every flat floor triangle at 137 units that
/// the support stands on there.
fn starts(rt: &MissionRuntime, floor: &[[Vector3; 3]]) -> Vec<Vector3> {
    floor
        .iter()
        .filter(|p| normal_y(p) > 0.0 && p.iter().all(|v| (v.y - 137.0).abs() < 1.0))
        .map(|p| Vector3 {
            x: (p[0].x + p[1].x + p[2].x) / 3.0,
            y: 137.0,
            z: (p[0].z + p[1].z + p[2].z) / 3.0,
        })
        .filter(|p| rt.support.height_at(p.x, p.z, p.y) == 137.0)
        .collect()
}

#[cfg(feature = "instruments")]
#[test]
#[ignore = "L11 measurement; set MERCS_PRJ and MERCS_WORLD_ASSETS_DIR (the remade spa packages); run alone"]
fn l11_spa3s_remade_cave_holds_a_mech_walked_and_jumped_into_its_walls() {
    let which = std::env::var("MERCS_L11_CAVE").unwrap_or_else(|_| "all".to_owned());
    let bytes = archive();
    let Some(cave) = cave(&bytes) else {
        println!(
            "L11 spa3scn1: MERCS_WORLD_ASSETS_DIR names no remade cave (T_1ICEFL and T_1IBNON); \
             name L11's folder (l11/lods-2026-10-22c) to check it"
        );
        return;
    };
    println!(
        "L11 spa3scn1: remade {} sheets; the cave's floor {} -> {} triangles, walls and roof {} -> {} ({} and {} facing down)",
        cave.records.len(),
        cave.floor.len(),
        cave.remade_floor.len(),
        cave.walls.len(),
        cave.remade_walls.len(),
        cave.walls.iter().filter(|p| normal_y(p) < 0.0).count(),
        cave.remade_walls
            .iter()
            .filter(|p| normal_y(p) < 0.0)
            .count()
    );
    let footprint: Vec<[Vector3; 3]> = cave
        .floor
        .iter()
        .chain(&cave.walls)
        .chain(&cave.remade_floor)
        .chain(&cave.remade_walls)
        .copied()
        .collect();
    // Where the mission sets its actors, over the archive's sheets and the
    // remade ones: a start the remade support moved would show here.
    for (label, records) in [("archive", &[][..]), ("remade", &cave.records[..])] {
        let client = cave_case(&bytes, records);
        let rt = &client.runtime;
        let p = rt.pilots[0].mech.position;
        let mut line = format!(
            "L11 spa3scn1 {label}: the player starts at ({:.0}, {:.0}, {:.0})",
            p.x, p.y, p.z
        );
        for (i, actor) in rt.ai.iter().enumerate() {
            let a = actor.mech.position;
            line += &format!("; AI {i} at ({:.0}, {:.0}, {:.0})", a.x, a.y, a.z);
        }
        println!("{line}");
    }
    let mut failures = Vec::new();
    // The control: the archive's cave under the rules before RULE 55, where
    // W15's archive tests let Mechs out; then the remade cave under both.
    let mut control_escapes = 0u32;
    let cases: [(&str, &[RecordedSheet], WorldCollision); 3] = [
        ("archive", &[], WorldCollision::Before),
        ("remade", &cave.records, WorldCollision::Before),
        ("remade", &cave.records, WorldCollision::Recovered),
    ];
    for (label, records, rule) in cases {
        let control = label == "archive";
        let mut client = cave_case(&bytes, records);
        let rt = &mut client.runtime;
        rt.world_collision = rule;
        rt.support.set_from_above(true);
        // **The control at both builds' pace** (R17, `RULE` 69): at the
        // ground maps' pace, the column's on spa3 since, no Mech walks or
        // jumps out of the archive's cave even under the rules before
        // RULE 55 (0 of 400 and 0 of 400), so the control would see nothing
        // leave; it runs at the pace W15 measured it at. MERCS_SPA3_PACE
        // (original, ground or a share) sets the cases the remade cave runs
        // at; unset, the column's.
        if control {
            rt.pace_gravity = None;
        } else if std::env::var(crate::campaign::SPA3_PACE_LEVER).is_ok() {
            rt.pace_gravity = crate::campaign::flight_rules_over(
                mercs_campaign::ruleset::Ruleset::ENHANCED,
                &crate::campaign::overrides_from_env(),
            )
            .spa3_pace
            .pace_gravity("spa3scn1", rt.gravity);
        }
        println!(
            "L11 spa3scn1 {label} {rule:?}: movement over {:?} g",
            rt.pace_gravity.map(|g| g.multiplier())
        );
        let starts = starts(rt, &cave.floor);
        // Every flat floor middle the support does not stand on at 137
        // units here (the remade cave's support over it), with its height.
        for p in cave
            .floor
            .iter()
            .filter(|p| normal_y(p) > 0.0 && p.iter().all(|v| (v.y - 137.0).abs() < 1.0))
        {
            let (x, z) = (
                (p[0].x + p[1].x + p[2].x) / 3.0,
                (p[0].z + p[1].z + p[2].z) / 3.0,
            );
            let h = rt.support.height_at(x, z, 137.0);
            if h != 137.0 {
                println!(
                    "L11 spa3scn1 {label}: no start at ({x:.0}, {z:.0}): the support there is {h:.1}"
                );
            }
        }
        for actor in &mut rt.ai {
            actor.mech.position.x += 1_000_000.0;
        }
        let fresh = rt.pilots[0].mech.clone();
        if which == "all" || which == "walk" {
            let (mut walks, mut moved, mut escaped, mut lifted, mut under, mut out) =
                (0u32, 0u32, 0u32, 0u32, 0u32, 0u32);
            let mut examples = Vec::new();
            for start in &starts {
                for bearing in 0..16 {
                    let heading = bearing as f32 * 22.5 - 180.0;
                    place_at(rt, &fresh, *start, heading);
                    walks += 1;
                    let (mut left, mut lift, mut low) = (false, false, false);
                    let (mut previous_y, mut below) = (start.y, 0);
                    let full = MechInput {
                        throttle: 1.0,
                        ..MechInput::default()
                    };
                    for tick in 0..1_200 {
                        rt.step(&full);
                        let p = rt.pilots[0].mech.position;
                        lift |= tick > 4 && p.y - previous_y > 300.0;
                        below = if p.y < 0.0 { below + 1 } else { 0 };
                        low |= below > 10;
                        left |= !footprint.iter().any(|t| over(t, p.x, p.z));
                        previous_y = p.y;
                    }
                    let (dx, dz) = (
                        rt.pilots[0].mech.position.x - start.x,
                        rt.pilots[0].mech.position.z - start.z,
                    );
                    moved += u32::from(dx.hypot(dz) > 1_000.0);
                    lifted += u32::from(lift);
                    under += u32::from(low);
                    out += u32::from(left);
                    if lift || low || left {
                        escaped += 1;
                        if examples.len() < 5 {
                            let p = rt.pilots[0].mech.position;
                            examples.push(format!(
                                "from ({:.0}, {:.0}) heading {heading}: lifted {lift}, under {low}, out {left}, ended ({:.0}, {:.0}, {:.0})",
                                start.x, start.z, p.x, p.y, p.z
                            ));
                        }
                    }
                }
            }
            println!(
                "L11 spa3scn1 {label} walks {rule:?}: {walks} walks from {} floor points, {moved} moved over 10 m, {escaped} escaped (lifted {lifted}, under the floor {under}, out of the cave {out})",
                starts.len()
            );
            for line in examples {
                println!("  {line}");
            }
            if walks < 300 || moved + 10 < walks {
                failures.push(format!(
                    "{rule:?}: the walks did not walk ({moved} of {walks})"
                ));
            }
            if control {
                control_escapes += escaped;
            } else if rule == WorldCollision::Recovered && escaped > 0 {
                failures.push(format!("{rule:?}: {escaped} walks escaped"));
            }
        }
        if which == "all" || which == "jump" {
            let (mut runs, mut escaped, mut on_walls, mut highest) = (0u32, 0u32, 0u32, f32::MIN);
            let mut examples = Vec::new();
            for start in &starts {
                for bearing in 0..16 {
                    let heading = bearing as f32 * 22.5 - 180.0;
                    place_at(rt, &fresh, *start, heading);
                    runs += 1;
                    let (mut left, mut low, mut deck, mut wall) = (false, false, false, false);
                    let mut below = 0;
                    for (phase, turn) in [0.0, 0.0, 90.0, 0.0, -90.0, 0.0].into_iter().enumerate() {
                        if turn != 0.0 {
                            rt.pilots[0].mech.heading_degrees += turn;
                            rt.pilots[0].mech.previous_heading_degrees =
                                rt.pilots[0].mech.heading_degrees;
                        }
                        let input = MechInput {
                            throttle: 1.0,
                            jump: phase % 2 == 0,
                            ..MechInput::default()
                        };
                        for _ in 0..300 {
                            rt.step(&input);
                            let p = rt.pilots[0].mech.position;
                            highest = highest.max(p.y);
                            below = if p.y < 0.0 { below + 1 } else { 0 };
                            low |= below > 10;
                            deck |= p.y > 10_000.0;
                            left |= !footprint.iter().any(|t| over(t, p.x, p.z));
                            wall |= rt.pilots[0].mech.supported && p.y > 137.0 + 300.0 && {
                                let floor_here = if control {
                                    &cave.floor
                                } else {
                                    &cave.remade_floor
                                }
                                .iter()
                                .filter(|t| normal_y(t) > 0.0 && over(t, p.x, p.z))
                                .map(|t| (t[0].y + t[1].y + t[2].y) / 3.0)
                                .fold(f32::MIN, f32::max);
                                p.y > floor_here + 300.0
                            };
                        }
                    }
                    on_walls += u32::from(wall);
                    if left || low || deck {
                        escaped += 1;
                        if examples.len() < 5 {
                            let p = rt.pilots[0].mech.position;
                            examples.push(format!(
                                "from ({:.0}, {:.0}) heading {heading}: out {left}, under {low}, deck {deck}, ended ({:.0}, {:.0}, {:.0})",
                                start.x, start.z, p.x, p.y, p.z
                            ));
                        }
                    }
                }
            }
            println!(
                "L11 spa3scn1 {label} jumps {rule:?}: {runs} runs from {} floor points, highest {highest:.0}, {on_walls} stood on a wall face over 3 m up, {escaped} escaped",
                starts.len()
            );
            for line in examples {
                println!("  {line}");
            }
            if highest <= 1_500.0 {
                failures.push(format!("{rule:?}: the jumps did not jump"));
            }
            if control {
                control_escapes += escaped;
            } else if rule == WorldCollision::Recovered && escaped > 0 {
                failures.push(format!("{rule:?}: {escaped} jump runs escaped"));
            }
        }
    }
    if control_escapes == 0 {
        failures.push(
            "the control: no Mech left the archive's cave under the rules before RULE 55"
                .to_owned(),
        );
    }
    assert!(failures.is_empty(), "{failures:?}");
}
