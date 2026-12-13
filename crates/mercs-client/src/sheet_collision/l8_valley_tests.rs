// L8: lut4scn1's valley rebuilt (docs/world-assets/lut4-valley.md). What the
// remade TL1LUTRA and TL1LUTRB change for a fight on lut4, measured under the
// owner's ground (relief strength 20, recipe 4, Enhanced): the AI's routes
// over one fight, and the lines of fire across the valley between fixed
// points. A measurement, printed; it asserts only that both fights fight and
// that the remade sheets are other surfaces.
//
// L9a, the geometric rollout: the same measurement on any scene whose
// remade sheets the packages hold. MERCS_L8_POLYS names the sheets' POLY
// prefixes, comma separated (default TL1LUTR, L8's two): TLADUN for tra1 to
// tra4's dunes, TL1GRAV for gra1, gra2 and gra4, TL1IVAM for iva3 and iva5.
use super::*;
use mercs_sim::{mech::MechInput, scenery_search::TargetIndex};

/// The owner's ground: strength 20 under recipe 4.
const STRENGTH: f32 = 20.0;
const RECIPE: u32 = 4;
/// A Mech's eye over the ground, archive units.
const EYE: f32 = 1_000.0;
/// The fight's length, ticks, and how often each AI's place is sampled.
const TICKS: u32 = 20_000;
const SAMPLE: u32 = 181;

fn valley_case(bytes: &[u8], scene: &str, remade: bool) -> crate::Client {
    let mut record = header(bytes, &[]);
    record.arguments[0] = scene.to_owned();
    let mut rules = mercs_campaign::ruleset::Ruleset::ENHANCED;
    rules.rules.ground_relief = mercs_campaign::ruleset::GroundRelief::Detailed;
    rules.rules.ground_relief_strength = STRENGTH;
    record.ruleset = crate::flight_record::to_hex(&mercs_campaign::save::encode_ruleset(&rules));
    record.set_relief_recipe(Some(RECIPE));
    if remade {
        let (closure, world) = mission(bytes, scene);
        let placed = sheet_collision::place(bytes, &closure, &world, &packages());
        let prefixes = std::env::var("MERCS_L8_POLYS").ok();
        let wanted: Vec<String> = prefixes
            .as_deref()
            .unwrap_or("TL1LUTR")
            .split(',')
            .map(|p| p.trim().to_ascii_uppercase())
            .collect();
        let records: Vec<_> = placed
            .records
            .iter()
            .filter(|record| wanted.iter().any(|p| record.poly.starts_with(p.as_str())))
            .map(|record| RecordedSheet::of(record, sheet_collision::CHUNK_TRIANGLES))
            .collect();
        if prefixes.is_none() {
            assert_eq!(
                records.len(),
                2,
                "{scene}: TL1LUTRA and TL1LUTRB, remade, in MERCS_WORLD_ASSETS_DIR"
            );
        } else {
            assert!(
                !records.is_empty(),
                "{scene}: no remade sheet named {wanted:?} in MERCS_WORLD_ASSETS_DIR"
            );
        }
        println!(
            "L8 {scene}: remade {} triangles in {} sheets",
            records.iter().map(|r| r.triangles).sum::<usize>(),
            records.len()
        );
        record.set_remade_sheets(&records);
    }
    built(bytes, record).expect("the mission builds")
}

#[derive(Debug, Default)]
struct ValleyFight {
    hashes: Vec<u64>,
    /// Each AI's place every `SAMPLE` ticks.
    tracks: Vec<Vec<Vector3>>,
    /// Ticks each AI stood more than a metre over the valley floor.
    raised: Vec<u32>,
    fired: u64,
    ai_fired: u64,
    impacts: u64,
    scenery_impacts: u64,
    world_collisions: u64,
    /// Updates each ended against the world: the player's, then each AI's.
    player_world: u32,
    ai_world: Vec<u32>,
    /// Where the player stood at its first few world contacts.
    player_world_at: Vec<Vector3>,
    /// Where each AI stood at a world contact, every 50th.
    ai_world_at: Vec<Vec<Vector3>>,
    ai_hurt: usize,
    ai_destroyed: usize,
    player_hurt: bool,
}

fn valley_fight(client: &mut crate::Client) -> ValleyFight {
    let runtime = &mut client.runtime;
    let built_sections = runtime.pilots[0].mech.sections;
    let ai_sections: Vec<_> = runtime.ai.iter().map(|a| a.mech.sections).collect();
    let mut out = ValleyFight {
        tracks: vec![Vec::new(); runtime.ai.len()],
        raised: vec![0; runtime.ai.len()],
        ai_world: vec![0; runtime.ai.len()],
        ai_world_at: vec![Vec::new(); runtime.ai.len()],
        ..ValleyFight::default()
    };
    for tick in 1..=TICKS {
        let step = runtime.step(&MechInput {
            throttle: 0.6,
            turn: if tick / 900 % 2 == 0 { 0.12 } else { -0.12 },
            selected_weapon: Some(0),
            fire: true,
            ..Default::default()
        });
        out.fired += step.fired;
        out.ai_fired += step.ai_fired;
        out.impacts += step.impacts;
        out.scenery_impacts += step.scenery_impacts;
        out.world_collisions += step.world_collisions;
        if step.world_collisions > 0 {
            if runtime.pilots[0].collision.collided()
                && runtime.pilots[0].collision.partner.is_none()
            {
                out.player_world += 1;
                if out.player_world_at.len() < 4 {
                    out.player_world_at.push(runtime.pilots[0].mech.position);
                }
            }
            for (at, actor) in runtime.ai.iter().enumerate() {
                if actor.collision.collided() && actor.collision.partner.is_none() {
                    if out.ai_world[at] % 50 == 0 {
                        out.ai_world_at[at].push(actor.mech.position);
                    }
                    out.ai_world[at] += 1;
                }
            }
        }
        for (at, actor) in runtime.ai.iter().enumerate() {
            if actor.mech.position.y > 100.0 {
                out.raised[at] += 1;
            }
            if tick % SAMPLE == 0 {
                out.tracks[at].push(actor.mech.position);
            }
        }
        if tick % 2_000 == 0 {
            out.hashes.push(crate::flight_record::state_hash(runtime));
        }
    }
    out.player_hurt = runtime.pilots[0].mech.sections != built_sections;
    out.ai_hurt = runtime
        .ai
        .iter()
        .zip(&ai_sections)
        .filter(|(a, before)| a.mech.sections != **before)
        .count();
    out.ai_destroyed = runtime.ai.iter().filter(|a| a.mech.destroyed).count();
    out
}

fn walked(track: &[Vector3]) -> f32 {
    track
        .windows(2)
        .map(|w| (w[1].x - w[0].x).hypot(w[1].z - w[0].z))
        .sum()
}

/// The fixed points the sight lines join: every marker in use and every
/// spawn, and round each, points 150, 300 and 600 m out on eight bearings;
/// each at a Mech's eye over that client's own ground.
fn valley_points(client: &mut crate::Client) -> Vec<Vector3> {
    let runtime = &client.runtime;
    let mut base: Vec<(f32, f32)> = runtime
        .world
        .markers
        .iter()
        .filter(|m| m.in_use)
        .map(|m| (m.position.x, m.position.z))
        .chain(runtime.actors.iter().map(|a| (a.x, a.z)))
        .collect();
    base.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)));
    base.dedup();
    let mut points = Vec::new();
    for (x, z) in base {
        points.push((x, z));
        for r in [15_000.0f32, 30_000.0, 60_000.0] {
            for k in 0..8 {
                let a = k as f32 * std::f32::consts::FRAC_PI_4;
                points.push((x + r * a.cos(), z + r * a.sin()));
            }
        }
    }
    for &(x, z) in &points {
        client
            .runtime
            .build_relief_ahead(Vector3 { x, y: 0.0, z }, 8_000.0);
    }
    points
        .into_iter()
        .map(|(x, z)| {
            let ground = client.runtime.support.height_below(x, z, f32::MAX);
            Vector3 {
                x,
                y: ground + EYE,
                z,
            }
        })
        .collect()
}

/// Whether each pair of points within 1.5 km sees the other: no scenery
/// target (structures, sheets, relief tiles) meets the line short of its end.
fn sight_lines(client: &crate::Client, points: &[Vector3]) -> Vec<((usize, usize), bool)> {
    let runtime = &client.runtime;
    let index = TargetIndex::new(&runtime.scenery);
    let mut out = Vec::new();
    for i in 0..points.len() {
        for j in i + 1..points.len() {
            let (a, b) = (points[i], points[j]);
            let reach = ((b.x - a.x).powi(2) + (b.y - a.y).powi(2) + (b.z - a.z).powi(2)).sqrt();
            // Paired by their distance in plan, the same on either ground.
            if !(1_000.0..=150_000.0).contains(&(b.x - a.x).hypot(b.z - a.z)) {
                continue;
            }
            let blocked = index.candidates(a, b, runtime.scenery.len()).any(|slot| {
                segment_hit(a, b, &runtime.scenery[slot], &runtime.scenery_polygons)
                    .is_some_and(|hit| hit.distance < reach - 100.0)
            });
            out.push(((i, j), !blocked));
        }
    }
    out
}

#[cfg(feature = "instruments")]
#[test]
#[ignore = "L8 measurement; set MERCS_PRJ, MERCS_WORLD_ASSETS_DIR (the lut4 packages) and MERCS_L8_SCENE; run alone"]
fn l8_the_lut4_valley_remade_what_a_fight_and_its_sight_lines_meet() {
    // A measurement against packages on the share, not an acceptance: the
    // archive suites run every ignored test with the standard packages only,
    // so it runs when MERCS_L8_SCENE names its scene and says so otherwise.
    let Ok(scene) = std::env::var("MERCS_L8_SCENE") else {
        println!(
            "L8: skipped; MERCS_L8_SCENE=lut4scn1|lut3scn1|lut6scn1 runs it (L9a: any scene, with MERCS_L8_POLYS)"
        );
        return;
    };
    let mut env = crate::test_switches::Environment::hold();
    env.set("MERCS_DRESSING", "off");
    env.set("MERCS_WORLD_ASSETS", "original");
    env.set("MERCS_TEXTURES", "original");
    env.set("MERCS_SKY", "original");
    env.set("MERCS_VR", "off");
    let bytes = archive();
    let mut original = valley_case(&bytes, &scene, false);
    let mut remade = valley_case(&bytes, &scene, true);
    println!(
        "L8 {scene}: {} AI; scenery targets {} original, {} remade",
        original.runtime.ai.len(),
        original.runtime.scenery.len(),
        remade.runtime.scenery.len()
    );

    // The sight lines first, from the same points in plan on each side's
    // own ground, before either fight moves anything.
    let points_o = valley_points(&mut original);
    let points_r = valley_points(&mut remade);
    let lines_o = sight_lines(&original, &points_o);
    let lines_r = sight_lines(&remade, &points_r);
    assert_eq!(lines_o.len(), lines_r.len(), "the same pairs");
    let clear_o = lines_o.iter().filter(|l| l.1).count();
    let clear_r = lines_r.iter().filter(|l| l.1).count();
    let opened = lines_o
        .iter()
        .zip(&lines_r)
        .filter(|(o, r)| !o.1 && r.1)
        .count();
    let closed = lines_o
        .iter()
        .zip(&lines_r)
        .filter(|(o, r)| o.1 && !r.1)
        .count();
    let eye_drop = points_o
        .iter()
        .zip(&points_r)
        .map(|(o, r)| o.y - r.y)
        .fold(0.0f32, f32::max);
    println!(
        "L8 {scene} sight lines: {} pairs within 1.5 km of {} points; clear {clear_o} over the original's sheets, \
         {clear_r} over the remade; {opened} opened, {closed} closed; the ground under a point lower by at most {:.2} m",
        lines_o.len(),
        points_o.len(),
        eye_drop / 100.0
    );

    let fight_o = valley_fight(&mut original);
    let fight_r = valley_fight(&mut remade);
    for (name, f) in [("original", &fight_o), ("remade", &fight_r)] {
        println!(
            "L8 {scene} fight, {name}: fired {} (AI {}), impacts {} ({} on the world), world collisions {}, \
             AI hurt {} destroyed {}, player hurt {}; updates against the world: the player {} (first at {:?}), each AI {:?}",
            f.fired,
            f.ai_fired,
            f.impacts,
            f.scenery_impacts,
            f.world_collisions,
            f.ai_hurt,
            f.ai_destroyed,
            f.player_hurt,
            f.player_world,
            f.player_world_at
                .iter()
                .map(|p| [p.x / 100.0, p.y / 100.0, p.z / 100.0])
                .collect::<Vec<_>>(),
            f.ai_world
        );
    }
    let parted = fight_o
        .hashes
        .iter()
        .zip(&fight_r.hashes)
        .position(|(a, b)| a != b)
        .map_or("never".to_owned(), |at| {
            format!("by tick {}", (at + 1) * 2_000)
        });
    println!("L8 {scene}: the remade fight parts from the original's {parted}");
    for (at, places) in fight_r.ai_world_at.iter().enumerate() {
        if !places.is_empty() {
            println!(
                "L8 {scene} AI {at} against the remade world at (m): {:?}",
                places
                    .iter()
                    .map(|p| [p.x / 100.0, p.y / 100.0, p.z / 100.0])
                    .collect::<Vec<_>>()
            );
        }
    }
    for at in 0..fight_o.tracks.len() {
        let (o, r) = (&fight_o.tracks[at], &fight_r.tracks[at]);
        let apart: Vec<f32> = o
            .iter()
            .zip(r)
            .map(|(a, b)| (a.x - b.x).hypot(a.z - b.z) / 100.0)
            .collect();
        println!(
            "L8 {scene} AI {at}: walked {:.0} m over the original's, {:.0} m over the remade; apart at most {:.0} m, \
             at the end {:.0} m; above the floor {} and {} ticks",
            walked(o) / 100.0,
            walked(r) / 100.0,
            apart.iter().copied().fold(0.0f32, f32::max),
            apart.last().copied().unwrap_or(0.0),
            fight_o.raised[at],
            fight_r.raised[at]
        );
    }
    for (name, f) in [("original", &fight_o), ("remade", &fight_r)] {
        assert!(f.fired > 0 && f.impacts > 0, "{name}: the fight fights");
    }
}

/// L9a: a Mech driven at full throttle at one spot of a sheet from sixteen
/// bearings, 45 m out, on the original's sheets and on the remade: how many
/// updates end against the world, the longest run of them, and how far it
/// gets. MERCS_L9_WALK names the spot, `x,z` in metres.
fn walk_at(client: &mut crate::Client, spot: (f32, f32), k: u32) -> (u32, u32, f32, f32) {
    {
        let bearing = k as f32 * std::f32::consts::TAU / 16.0;
        let (x, z) = (
            spot.0 + 4_500.0 * bearing.sin(),
            spot.1 + 4_500.0 * bearing.cos(),
        );
        client
            .runtime
            .build_relief_ahead(Vector3 { x, y: 0.0, z }, 8_000.0);
        let y = client.runtime.support.height_below(x, z, f32::MAX);
        let mech = &mut client.runtime.pilots[0].mech;
        mech.position = Vector3 { x, y, z };
        mech.integrated_position = mech.position;
        // Facing the spot: heading 0 walks along +z, 90 along +x.
        mech.heading_degrees = (bearing.to_degrees() + 180.0) % 360.0;
        for _ in 0..60 {
            client.runtime.step(&MechInput::default());
        }
        let start = client.runtime.pilots[0].mech.position;
        // Kept whole: the mission's AI fire at it, and a walker shot down
        // walks no further.
        let whole = client.runtime.pilots[0].mech.sections;
        println!(
            "L9a walk bearing {:.1}: placed at ({:.1}, {:.1}, {:.1}) m, after settling ({:.1}, {:.1}, {:.1}) m, heading {:.1}",
            k as f32 * 22.5,
            x / 100.0,
            y / 100.0,
            z / 100.0,
            start.x / 100.0,
            start.y / 100.0,
            start.z / 100.0,
            client.runtime.pilots[0].mech.heading_degrees
        );
        let (mut against, mut run, mut longest, mut walked) = (0u32, 0u32, 0u32, 0.0f32);
        let mut last = start;
        for _ in 0..3_600 {
            client.runtime.pilots[0].mech.sections = whole;
            client.runtime.step(&MechInput {
                throttle: 1.0,
                ..Default::default()
            });
            let runtime = &client.runtime;
            if runtime.pilots[0].collision.collided()
                && runtime.pilots[0].collision.partner.is_none()
            {
                against += 1;
                run += 1;
                longest = longest.max(run);
            } else {
                run = 0;
            }
            let p = runtime.pilots[0].mech.position;
            walked += (p.x - last.x).hypot(p.z - last.z);
            last = p;
        }
        let end = client.runtime.pilots[0].mech.position;
        println!(
            "L9a walk bearing {:.1}: ends at ({:.1}, {:.1}, {:.1}) m",
            k as f32 * 22.5,
            end.x / 100.0,
            end.y / 100.0,
            end.z / 100.0
        );
        assert!(
            !client.runtime.pilots[0].mech.destroyed,
            "the walker survives its walk"
        );
        (
            against,
            longest,
            walked / 100.0,
            (end.x - spot.0).hypot(end.z - spot.1) / 100.0,
        )
    }
}

#[cfg(feature = "instruments")]
#[test]
#[ignore = "L9a measurement; set MERCS_PRJ, MERCS_WORLD_ASSETS_DIR, MERCS_L8_SCENE, MERCS_L8_POLYS and MERCS_L9_WALK=x,z (metres); run alone"]
fn l9a_a_mech_driven_at_one_spot_of_a_sheet() {
    let (Ok(scene), Ok(walk)) = (
        std::env::var("MERCS_L8_SCENE"),
        std::env::var("MERCS_L9_WALK"),
    ) else {
        println!("L9a: skipped; MERCS_L8_SCENE and MERCS_L9_WALK=x,z run it");
        return;
    };
    let spot: Vec<f32> = walk
        .split(',')
        .filter_map(|v| v.trim().parse::<f32>().ok())
        .map(|v| v * 100.0)
        .collect();
    let mut env = crate::test_switches::Environment::hold();
    env.set("MERCS_DRESSING", "off");
    env.set("MERCS_WORLD_ASSETS", "original");
    env.set("MERCS_TEXTURES", "original");
    env.set("MERCS_SKY", "original");
    env.set("MERCS_VR", "off");
    let bytes = archive();
    for (name, remade) in [("original", false), ("remade", true)] {
        // A fresh mission for every walk, so no fight carries over.
        let rows: Vec<_> = (0..16)
            .map(|k| {
                walk_at(
                    &mut valley_case(&bytes, &scene, remade),
                    (spot[0], spot[1]),
                    k,
                )
            })
            .collect();
        for (k, (against, longest, walked, left)) in rows.iter().enumerate() {
            println!(
                "L9a {scene} walk {name} bearing {:>5.1}: {against} updates against the world (longest run {longest}), \
                 walked {walked:.0} m, ends {left:.0} m from the spot",
                k as f32 * 22.5
            );
        }
        println!(
            "L9a {scene} walk {name}: {} updates against the world over 16 walks, longest run {}, walked {:.0} m",
            rows.iter().map(|r| r.0).sum::<u32>(),
            rows.iter().map(|r| r.1).max().unwrap_or(0),
            rows.iter().map(|r| r.2).sum::<f32>()
        );
    }
}
