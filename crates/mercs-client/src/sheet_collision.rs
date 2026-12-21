//! **The remade terrain sheets' collision in a flight** (task W5, ADR 0049
//! section 7; `docs/world-assets/collision.md`): which remade sheets a
//! flight collides with, chosen once at launch, recorded with the flight and
//! pinned by its replay, so a flight's collision never depends on what a
//! machine happens to hold.
//!
//! # Chosen at launch
//!
//! Under the ground relief rule, with `MERCS_WORLD_ASSETS=remade` and the
//! sheets' lever not `never`, every remade sheet package found under the
//! packages' folders ([`crate::world_assets::roots`]) that pairs with the
//! mission's archive collides in the original's place
//! ([`mercs_app::sheet_collision`]); with the rule off, or the lever off,
//! none does, and the sheets collide as the original's.
//!
//! **Classic refuses remade sheets** (wave 5, W10; the owner's Q28 of stage
//! 4, "We'll refuse remade sheets under classic."; ADR 0049's open question
//! 5): a flight whose look is Classic's (`dressing::classic_look`) collides
//! with the archive's faces whatever the world assets lever, the relief or
//! the sheets' lever say, and [`crate::world_assets::SheetDraw`] draws none.
//! Only a new flight chooses: a replay collides with what its recording
//! names, so a Classic flight recorded with remade sheets before this
//! replays over them.
//!
//! # Recorded, and pinned by a replay
//!
//! **The packages can differ between installs**, so a flight's collision
//! cannot rest on finding them again. The recording's header carries every
//! sheet the flight collided with, by its `POLY`, geometry key and the
//! digest of its collision triangles
//! ([`mercs_assets::geometry_key::collision_digest`]); a replay pins that
//! set ([`pin`]) and collides with exactly it, whatever its own levers say.
//! A recorded sheet the replay cannot find with the same digest, or one the
//! mission now places differently, **refuses the replay** with the reason,
//! rather than letting it drift. A recording with none (every recording
//! made before W5) replays over the original's sheets, so no recorded
//! flight moves.
//!
//! **A pin is the thread's own**, so tests that replay flights side by side
//! (`standard_run`'s) cannot see each other's.
use std::cell::RefCell;
use std::collections::BTreeSet;

use mercs_app::sheet_collision::{self, Installed, SheetTriangles};
use mercs_app::world::MissionWorld;
use mercs_sim::mission_runtime::MissionRuntime;

use crate::world_assets::{self, Package};

/// **One remade sheet a recorded flight collided with**, which the
/// flight record carries: moved beside it into the session (ADR 0111).
pub use mercs_session::flight_record::RecordedSheet;

thread_local! {
    static PINNED: RefCell<Option<Vec<RecordedSheet>>> = const { RefCell::new(None) };
}

/// Pin the sheets a replayed flight collides with, or `None` to choose at
/// launch again. This thread's only.
pub fn pin(sheets: Option<Vec<RecordedSheet>>) {
    PINNED.with(|pinned| *pinned.borrow_mut() = sheets);
}

pub(crate) fn pinned() -> Option<Vec<RecordedSheet>> {
    PINNED.with(|pinned| pinned.borrow().clone())
}

/// **What a flight collides with**: the remade sheets in the original's
/// place, as recorded, and what installing them did.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct FlightSheets {
    pub records: Vec<RecordedSheet>,
    pub installed: Installed,
}

impl FlightSheets {
    /// The sheets collided with, by `POLY` and geometry key: the ones the
    /// sheets' default policy draws (the owner's answer 7).
    #[must_use]
    pub fn colliding(&self) -> BTreeSet<(String, String)> {
        self.records
            .iter()
            .map(|r| (r.poly.clone(), r.key.clone()))
            .collect()
    }
}

/// **The seat a flight places `package` by**
/// (`mercs_app::sheet_collision::seated`), for its collision and its
/// drawing alike. A replay's is its recording's: the seat the recorded
/// sheet carries, none for a sheet recorded without one (every recording
/// made before the seat) or not recorded at all. A new flight's is the
/// package's own, unless `MERCS_SHEET_SEAT=off`.
#[must_use]
pub fn seat_for(package: &Package) -> Option<i32> {
    match pinned() {
        Some(recorded) => recorded
            .iter()
            .find(|r| r.poly == package.poly && r.key == package.key)
            .and_then(|r| r.seat),
        None => {
            let word = std::env::var(world_assets::SEAT_LEVER).ok();
            package
                .seat
                .filter(|_| !world_assets::seat_off(word.as_deref()))
        }
    }
}

/// A package's collision triangles: every remade block's triangles, in the
/// package's order and winding, as the GPU world draws them, by the
/// session's reader's corners (`sheet_package::corners`, ADR 0251), the
/// ones a server collides with.
#[must_use]
pub fn triangles_of(package: &Package) -> SheetTriangles {
    SheetTriangles {
        poly: package.poly.clone(),
        key: package.key.clone(),
        seat: seat_for(package),
        blocks: package
            .blocks
            .iter()
            .map(|(index, primitives)| {
                let triangles = primitives
                    .iter()
                    .flat_map(|p| mercs_session::sheet_package::corners(&p.positions, &p.triangles))
                    .collect();
                (*index, triangles)
            })
            .collect(),
    }
}

/// Every remade terrain sheet package under the packages' folders, one per
/// `POLY` and key (the first found), as collision triangles.
#[cfg(test)]
fn sheet_packages() -> (Vec<SheetTriangles>, Vec<String>) {
    scan_sheets(&mut world_assets::ValidatedSheets::default())
}

fn scan_sheets(
    validated: &mut world_assets::ValidatedSheets,
) -> (Vec<SheetTriangles>, Vec<String>) {
    let mut sheets: Vec<SheetTriangles> = Vec::new();
    let mut report = Vec::new();
    for dir in world_assets::package_dirs(&world_assets::roots()) {
        // A load turns the window's loop between packages (ADR 0315).
        crate::flight_loading::breathe();
        match world_assets::read_package(&dir) {
            Ok(package) if package.sheet => {
                // Visual policy also applies to a later copy of the same
                // sheet. Remember its own path before collision deduplication.
                validated.record(&package);
                if sheets
                    .iter()
                    .any(|s| s.poly == package.poly && s.key == package.key)
                {
                    report.push(format!(
                        "{}: a second package of the same key in {}, not read",
                        package.poly,
                        dir.display()
                    ));
                    continue;
                }
                sheets.push(triangles_of(&package));
            }
            Ok(_) => {}
            Err(why) => report.push(format!("{}: refused ({why})", dir.display())),
        }
    }
    (sheets, report)
}

/// **Why a new flight whose look is Classic's takes no remade sheet**, or
/// `None` for any other look (the owner's Q28 of stage 4; see the module's
/// head). One sentence for the load log, the same for collision and drawing.
#[must_use]
pub fn refused_under_classic(classic: bool) -> Option<&'static str> {
    classic.then_some(
        "Classic refuses remade sheets (the owner's Q28 of stage 4), so the archive's faces stand and collide where they would",
    )
}

#[cfg(test)]
pub fn for_flight(
    archive: &[u8],
    closure: &[(String, Vec<u8>)],
    world: &MissionWorld,
    runtime: &mut MissionRuntime,
    relief: bool,
    classic: bool,
) -> Result<FlightSheets, String> {
    for_flight_with_index(
        archive,
        closure,
        world,
        runtime,
        relief,
        classic,
        &mut world_assets::ValidatedSheets::default(),
    )
}

/// **Choose, place and install the remade sheets a flight collides with**,
/// into `runtime`, which holds the mission's world and, under the rule, its
/// relief (whose masks are already the original sheets'). `relief`: the
/// flight's ground relief rule; `classic`: whether its look is Classic's
/// (`dressing::classic_look`), which refuses them all. Under a replay's
/// [`pin`], the recorded set, whatever the look.
///
/// # Errors
///
/// Only under a pin: why the recorded sheets cannot be collided with here,
/// so the replay is refused rather than drifting.
pub fn for_flight_with_index(
    archive: &[u8],
    closure: &[(String, Vec<u8>)],
    world: &MissionWorld,
    runtime: &mut MissionRuntime,
    relief: bool,
    classic: bool,
    validated: &mut world_assets::ValidatedSheets,
) -> Result<FlightSheets, String> {
    let recorded = pinned();
    match &recorded {
        Some(sheets) if sheets.is_empty() => {
            if world_assets::chosen() == world_assets::Choice::Remade && relief {
                println!(
                    "sheet collision: the recording collides with the original sheets, and so does its replay"
                );
            }
            return Ok(FlightSheets::default());
        }
        Some(_) if !relief => {
            return Err(
                "the recording collides with remade sheets, but its rules have no ground relief"
                    .to_owned(),
            );
        }
        Some(_) => {}
        None => {
            if world_assets::chosen() != world_assets::Choice::Remade {
                return Ok(FlightSheets::default());
            }
            if let Some(why) = refused_under_classic(classic) {
                println!("sheet collision: {why}");
                return Ok(FlightSheets::default());
            }
            if !relief {
                println!(
                    "sheet collision: the ground relief rule is off, so the sheets collide as the original's"
                );
                return Ok(FlightSheets::default());
            }
            if world_assets::sheets() == world_assets::Sheets::Never {
                println!(
                    "sheet collision: {}=never, so the sheets collide as the original's",
                    world_assets::SHEETS_LEVER
                );
                return Ok(FlightSheets::default());
            }
        }
    }
    let (mut sheets, report) = scan_sheets(validated);
    for line in report {
        println!("sheet collision: {line}");
    }
    if let Some(recorded) = &recorded {
        sheets.retain(|sheet| {
            let digest = sheet.digest();
            recorded
                .iter()
                .any(|r| r.poly == sheet.poly && r.key == sheet.key && r.digest == digest)
        });
    }
    let placement = sheet_collision::place(archive, closure, world, &sheets);
    for line in &placement.report {
        println!("sheet collision: {line}");
    }
    let seated: Vec<f32> = placement
        .placed
        .iter()
        .map(|p| p.seat_offset)
        .filter(|offset| *offset != 0.0)
        .collect();
    if !seated.is_empty() {
        println!(
            "sheet collision: {} placements set on the floor, moved {:+.2} to {:+.2} m ({}=off places them as the original is)",
            seated.len(),
            seated.iter().copied().fold(f32::INFINITY, f32::min) / 100.0,
            seated.iter().copied().fold(f32::NEG_INFINITY, f32::max) / 100.0,
            world_assets::SEAT_LEVER
        );
    }
    // A replay chunks as its recording did; a new flight at this build's.
    let chunk = match &recorded {
        Some(sheets) => {
            let limits: BTreeSet<usize> = sheets.iter().map(|s| s.chunk_triangles).collect();
            match limits.iter().copied().collect::<Vec<_>>()[..] {
                [limit] if limit > 0 => limit,
                _ => {
                    return Err(format!(
                        "the recording's remade sheets are chunked {limits:?}, not one way"
                    ));
                }
            }
        }
        None => sheet_collision::CHUNK_TRIANGLES,
    };
    let records: Vec<RecordedSheet> = placement
        .records
        .iter()
        .map(|record| RecordedSheet::of(record, chunk))
        .collect();
    if let Some(recorded) = &recorded {
        let mut want = recorded.clone();
        let mut have = records.clone();
        want.sort();
        have.sort();
        if want != have {
            let missing: Vec<String> = want
                .iter()
                .filter(|r| !have.contains(r))
                .map(|r| {
                    format!(
                        "{} ({}…, collision {}…)",
                        r.poly,
                        r.key.get(..16).unwrap_or(&r.key),
                        r.digest.get(..16).unwrap_or(&r.digest)
                    )
                })
                .collect();
            return Err(format!(
                "the recording collides with remade sheets this replay cannot: {} (the packages' folders: {}={})",
                missing.join(", "),
                world_assets::DIR_LEVER,
                world_assets::roots()
                    .iter()
                    .map(|p| p.display().to_string())
                    .collect::<Vec<_>>()
                    .join(";")
            ));
        }
    }
    if placement.placed.is_empty() {
        println!("sheet collision: no remade sheet is placed in this mission");
        return Ok(FlightSheets::default());
    }
    match sheet_collision::install_into(
        sheet_collision::Collision::of(runtime),
        &placement.placed,
        chunk,
    ) {
        Ok(installed) => {
            for record in &records {
                println!(
                    "sheet collision: {} collides remade at {} placements, {} triangles, collision {}",
                    record.poly, record.placements, record.triangles, record.digest
                );
            }
            println!("sheet collision: {installed}");
            Ok(FlightSheets { records, installed })
        }
        Err(why) if recorded.is_some() => Err(format!("the recorded sheets do not install: {why}")),
        Err(why) => {
            println!("sheet collision: the original's kept: {why}");
            Ok(FlightSheets::default())
        }
    }
}

#[cfg(test)]
mod tests {
    include!("sheet_collision/scenery_search_tests.rs");
    mod g5_gameplay_tests {
        include!("sheet_collision/g5_gameplay_tests.rs");
    }
    #[cfg(feature = "instruments")]
    mod l8_valley_tests {
        include!("sheet_collision/l8_valley_tests.rs");
    }
    #[cfg(feature = "instruments")]
    mod l10_route_tests {
        include!("sheet_collision/l10_route_tests.rs");
    }
    #[cfg(feature = "instruments")]
    mod l11_cave_tests {
        include!("sheet_collision/l11_cave_tests.rs");
    }
    #[cfg(feature = "instruments")]
    mod r10_steering_tests {
        include!("sheet_collision/r10_steering_tests.rs");
    }
    #[cfg(feature = "instruments")]
    mod r15_tank_tests {
        include!("sheet_collision/r15_tank_tests.rs");
    }
    mod r126_route_tests {
        include!("sheet_collision/r126_route_tests.rs");
    }
    #[cfg(feature = "instruments")]
    mod r17_pace_tests {
        include!("sheet_collision/r17_pace_tests.rs");
    }
    mod w10_classic_tests {
        include!("sheet_collision/w10_classic_tests.rs");
    }
    mod w11_footing_tests {
        include!("sheet_collision/w11_footing_tests.rs");
    }
    #[cfg(feature = "instruments")]
    mod w15_walls_tests {
        include!("sheet_collision/w15_walls_tests.rs");
    }
    #[cfg(feature = "instruments")]
    mod w16_walls_elsewhere_tests {
        include!("sheet_collision/w16_walls_elsewhere_tests.rs");
    }
    use super::*;
    use mercs_sim::movement::Vector3;
    use mercs_sim::projectiles::segment_hit;

    /// The archive and the packages these tests read.
    fn archive() -> Vec<u8> {
        let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ names the archive");
        std::fs::read(path).expect("the archive reads")
    }

    fn packages() -> Vec<SheetTriangles> {
        assert!(
            std::env::var(world_assets::DIR_LEVER).is_ok(),
            "{} names the remade sheets' packages (W3s's on the share)",
            world_assets::DIR_LEVER
        );
        let (sheets, report) = sheet_packages();
        for line in report {
            println!("{line}");
        }
        assert!(!sheets.is_empty(), "no remade sheet package found");
        sheets
    }

    /// `scene`'s closure and world, as the client assembles them.
    fn mission(bytes: &[u8], scene: &str) -> (Vec<(String, Vec<u8>)>, MissionWorld) {
        let resources = mercs_assets::mission_runtime::bwd_resources(bytes);
        let closure = mercs_assets::mission_runtime::closure_of(&resources, scene);
        let world = mercs_app::world::assemble(bytes, &closure);
        (closure, world)
    }

    fn winding(t: &[Vector3; 3]) -> Vector3 {
        let [a, b, c] = t;
        let e1 = [b.x - a.x, b.y - a.y, b.z - a.z];
        let e2 = [c.x - a.x, c.y - a.y, c.z - a.z];
        let n = [
            e1[1] * e2[2] - e1[2] * e2[1],
            e1[2] * e2[0] - e1[0] * e2[2],
            e1[0] * e2[1] - e1[1] * e2[0],
        ];
        let l = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2])
            .sqrt()
            .max(f32::MIN_POSITIVE);
        Vector3 {
            x: n[0] / l,
            y: n[1] / l,
            z: n[2] / l,
        }
    }

    /// **The remade sheets face where the originals face**: a shot meets a
    /// polygon only from the side its winding faces, so a remade sheet
    /// wound the other way would let every shot through from the front.
    /// From in front of a sample of each placed sheet's remade triangles,
    /// a ray back along the remade triangle's facing meets the original's
    /// surface from its front; the same ray from behind does not.
    #[test]
    #[ignore = "needs an original MW2.PRJ and the remade sheets; set MERCS_PRJ and MERCS_WORLD_ASSETS_DIR"]
    fn the_remade_sheets_face_where_the_originals_face() {
        let bytes = archive();
        let (closure, world) = mission(&bytes, "sig2scn1");
        let sheets = packages();
        let placement = sheet_collision::place(&bytes, &closure, &world, &sheets);
        for line in &placement.report {
            println!("{line}");
        }
        assert_eq!(placement.placed.len(), 9, "sig2scn1 places nine sheets");
        for sheet in &placement.placed {
            let target = world.scenery[sheet.scenery];
            assert!(target.polygons.is_some(), "a sheet's target");
            let (mut front, mut back, mut neither) = (0usize, 0usize, 0usize);
            let mut up = 0.0f64;
            for t in sheet.triangles.iter().step_by(17) {
                let n = winding(t);
                up += f64::from(n.y);
                let c = Vector3 {
                    x: (t[0].x + t[1].x + t[2].x) / 3.0,
                    y: (t[0].y + t[1].y + t[2].y) / 3.0,
                    z: (t[0].z + t[1].z + t[2].z) / 3.0,
                };
                let at = |d: f32| Vector3 {
                    x: c.x + n.x * d,
                    y: c.y + n.y * d,
                    z: c.z + n.z * d,
                };
                if segment_hit(at(3_000.0), at(-100.0), &target, &world.scenery_polygons).is_some()
                {
                    front += 1;
                } else if segment_hit(at(-3_000.0), at(100.0), &target, &world.scenery_polygons)
                    .is_some()
                {
                    back += 1;
                } else {
                    neither += 1;
                }
            }
            println!(
                "{}: of its sampled triangles, {front} face as the original's, {back} the other way, {neither} undecided; mean facing y {:.3}",
                sheet.poly,
                up / sheet.triangles.len().div_ceil(17) as f64
            );
            assert!(
                front > 20 * back.max(1),
                "{}: the remade triangles do not face as the original's",
                sheet.poly
            );
        }
    }

    /// `sig2scn1`'s remade sheets, as a recording would carry them.
    fn records(bytes: &[u8]) -> Vec<RecordedSheet> {
        let (closure, world) = mission(bytes, "sig2scn1");
        let placement = sheet_collision::place(bytes, &closure, &world, &packages());
        placement
            .records
            .iter()
            .map(|record| RecordedSheet::of(record, sheet_collision::CHUNK_TRIANGLES))
            .collect()
    }

    /// A flight's header on `sig2scn1` in the Catapult under the Enhanced
    /// rules with the ground relief on at its starting strength, colliding
    /// with `sheets`.
    fn header(bytes: &[u8], sheets: &[RecordedSheet]) -> crate::flight_record::Header {
        let mut ruleset = mercs_campaign::ruleset::Ruleset::ENHANCED;
        ruleset.rules.ground_relief = mercs_campaign::ruleset::GroundRelief::Detailed;
        ruleset.rules.ground_relief_strength = mercs_campaign::ruleset::GROUND_RELIEF_STRENGTH;
        // **Unguided fire, so the flights strike the sheets**: under the
        // Enhanced lock (ADR 0051) a held target locks every launcher aboard
        // and the missiles home on it, and a flight firing everything never
        // meets a canyon wall; these tests are of the sheets, not the lock.
        ruleset.rules.missile_lock = mercs_campaign::ruleset::MissileLock::SelectedWeapon;
        // **sig2's turrets as wrecks, as before RULE 27** (A7): standing,
        // they turn the walk off every remade sheet, and the control below
        // (the original's sheets drift) finds none to drift over; these tests
        // are of the sheets, not the turrets.
        ruleset.rules.empty_sections = mercs_campaign::ruleset::EmptySections::Lost;
        // **Enhanced's doubled durability, its column before RULE 39** (D6
        // moved it to 1.0 beside the original's difficulty): at 1.0 the
        // nearest opposing Mech (33 internal points, MEDIUM's x3 on its
        // armour alone) dies to the Catapult's opening volley by tick 2,000
        // before it fires once, so the fight has one side and the flight is
        // never pushed onto a remade sheet; at 2.0 it closes and fights (A9's
        // control: 88 AI shots against 0, the flight drifting at tick 3,258
        // over the original's sheets against never). These tests are of the
        // sheets, not the durability; MEDIUM and the ground probe stay
        // Enhanced's.
        ruleset.rules.durability_scale = 2.0;
        // **The recovered avoidance pass, Enhanced's column before RULE 50**
        // (R10 steers round an obstacle at speed): under Enhanced's steering
        // the opposing Mechs close another way and the flight is never pushed
        // onto a remade sheet (bisected: the flight drifts at tick 3,258 over
        // the original's sheets at D8's pick, never at R10's). These tests
        // are of the sheets, not the AI's steering.
        ruleset.rules.ai_steering = mercs_campaign::ruleset::AiSteering::Recovered;
        // **And that pass's turn toward the obstacle's centre, its hand-back
        // and the authored start, both columns' before RULE 54, 56 and 57** (R11): the
        // recovered pass with the clear side or the held course, or a start
        // moved beside a building, may close the opposing Mechs another way
        // again. The pass as R10's
        // bisect pinned it; these tests are of the sheets.
        ruleset.rules.obstacle_side = mercs_campaign::ruleset::ObstacleSide::Centre;
        ruleset.rules.spawn_placement = mercs_campaign::ruleset::SpawnPlacement::Authored;
        ruleset.rules.ai_hold = mercs_campaign::ruleset::AiHold::HandedBack;
        ruleset.rules.ai_reach = mercs_campaign::ruleset::AiReach::FromCentre;
        // **And a record that bound nothing kept pending, as before RULE 61**
        // (G13): sig2's group 0 record 8 binds nothing, and answered it
        // releases groups 3 and 4 from the first tick. These tests are of
        // the sheets.
        ruleset.rules.unbound_targets = mercs_campaign::ruleset::UnboundTargets::Pending;
        // **And Enhanced's weapon pace before RULE 103** (round twenty-four,
        // ADR 0205's range pass): on the range pass's cycles the fight
        // closes another way and the flight is never pushed onto a remade
        // sheet (bisected: `fleet/weapons-rows` at `c7f1ad0f`, RULE 103 on
        // its base, never drifts over the original's sheets; `d63e96b9`, the
        // same base without RULE 103, drifts). These tests are of the
        // sheets, not the weapons' pace.
        ruleset.rules.weapon_pace = mercs_campaign::ruleset::WeaponPace::Rebalanced;
        let mut header = crate::flight_record::Header {
            version: crate::flight_record::FORMAT_VERSION,
            archive_bytes: bytes.len() as u64,
            arguments: vec![
                "sig2scn1".to_owned(),
                "--mech".to_owned(),
                "catapult".to_owned(),
            ],
            requested_mech: Some("catapult".to_owned()),
            launch: None,
            ruleset: crate::flight_record::to_hex(&mercs_campaign::save::encode_ruleset(&ruleset)),
            speech: false,
            path_fly_on: None,
            autopilot_throttles_up: true,
            remade_sheets: Vec::new(),
            relief_recipe: None,
            relief_features: None,
            follow_relief: false,
            roof_tiers: None,
            addons: None,
        };
        header.set_remade_sheets(sheets);
        header
    }

    /// The mission a header builds, as its replay builds it, with no
    /// recording or playback on it: the replay's pins, and nothing else.
    fn built(bytes: &[u8], header: crate::flight_record::Header) -> Option<crate::Client> {
        let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ");
        let flight = crate::flight_record::Flight::new(header);
        let sound = crate::audio::SoundHost::null(bytes);
        let mut built = crate::replay_mission(bytes, &path, flight, sound)?;
        built.client.flight_playback = None;
        Some(built.client)
    }

    /// **A flight over the remade sheets replays to every checkpoint, and
    /// only over them** (W5's acceptance): thirty seconds on `sig2scn1`
    /// under the relief rule, walking, turning, the torso swept and every
    /// weapon fired, recorded with the remade sheets its header names, and
    /// replayed. **The controls**: the same recording with its sheets taken
    /// out of the header replays over the original's and drifts (so the
    /// flight met them), and one whose sheet's digest is not the package's
    /// is refused before it flies.
    #[test]
    #[ignore = "needs an original MW2.PRJ and the remade sheets; set MERCS_PRJ and MERCS_WORLD_ASSETS_DIR"]
    fn a_flight_over_the_remade_sheets_replays_and_only_over_them() {
        use crate::flight_record::{CHECKPOINT_TICKS, Recording, SimInput};
        use mercs_app::runner::Simulation;
        let bytes = archive();
        let sheets = records(&bytes);
        assert_eq!(sheets.len(), 9, "sig2scn1's nine sheets");
        let header = header(&bytes, &sheets);
        assert_eq!(header.version, crate::flight_record::SHEETS_VERSION);
        let mut client = built(&bytes, header.clone()).expect("the mission builds");
        client.flight_recording = Some(Recording::new(std::path::PathBuf::new(), header));
        let steps = 30 * CHECKPOINT_TICKS;
        for step in 0..steps {
            let actions = mercs_app::input::ActionState {
                throttle: 1.0,
                turn: if (step / 400) % 2 == 0 { 0.3 } else { -0.3 },
                torso_pan: ((step as f32) / 120.0).sin() * 0.6,
                fire_all: step % 200 > 60,
                ..Default::default()
            };
            if step == 30 {
                client.sim_input(SimInput::TargetNearest);
            }
            if step % 18 == 0 {
                let eye = client.runtime.pilots[0].mech.position;
                client.sim_input(SimInput::Viewer([eye.x, eye.y + 1_100.0, eye.z]));
            }
            client.step(&actions);
        }
        let mut recording = client.flight_recording.take().expect("recorded");
        let flight = recording.flight.clone();
        recording.flight.end_tick = 0; // a test writes nothing
        drop(recording);
        assert_eq!(flight.checkpoints.len(), 30, "a checkpoint a second");
        assert_eq!(flight.header.remade_sheets, sheets);

        let replay = |flight: crate::flight_record::Flight| {
            let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ");
            let sound = crate::audio::SoundHost::null(&bytes);
            let mut built = crate::replay_mission(&bytes, &path, flight, sound)?;
            let idle = mercs_app::input::ActionState::default();
            for _ in 0..steps {
                built.client.step(&idle);
            }
            let playback = built.client.flight_playback.take().expect("a playback");
            Some((playback.diverged_at, playback.matched))
        };
        assert_eq!(
            replay(flight.clone()),
            Some((None, 30)),
            "every checkpoint matches over the remade sheets"
        );
        let mut original = flight.clone();
        original.header.remade_sheets.clear();
        let drifted = replay(original).expect("the original's sheets build");
        println!(
            "over the original's sheets the recording drifts at tick {:?}",
            drifted.0
        );
        assert!(drifted.0.is_some(), "the flight never met a remade sheet");
        let mut tampered = flight.clone();
        tampered.header.remade_sheets[0].digest = "0".repeat(64);
        assert_eq!(
            replay(tampered),
            None,
            "a sheet whose collision is not the package's is refused"
        );
    }

    /// One fight's figures.
    #[derive(Debug, Default)]
    struct Fight {
        hashes: Vec<u64>,
        fired: u64,
        ai_fired: u64,
        impacts: u64,
        scenery_impacts: u64,
        player_hurt: bool,
        ai_hurt: usize,
        targets: usize,
        seconds: f64,
    }

    /// Which of the remade sheets' two parts a fight keeps, for the cost.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum Keep {
        Both,
        SupportOnly,
        SceneryOnly,
    }

    /// **`mission_fight`'s fight on `sig2scn1` under the relief rule**: the
    /// Catapult at 0.6 throttle firing its first weapon for `ticks`, the
    /// state hashed every 2,000 ticks, the step timed. Over the original's
    /// sheets, or the remade ones in chunks of at most `chunk` triangles,
    /// in the support, the scenery or both.
    fn fight(bytes: &[u8], ticks: u32, chunk: Option<usize>, keep: Keep) -> Fight {
        use mercs_sim::mech::MechInput;
        let mut client = built(bytes, header(bytes, &[])).expect("the mission builds");
        if let Some(limit) = chunk {
            let (closure, world) = mission(bytes, "sig2scn1");
            let placement = sheet_collision::place(bytes, &closure, &world, &packages());
            let runtime = &mut client.runtime;
            let support = runtime.support.clone();
            let scenery = (
                runtime.scenery.clone(),
                runtime.scenery_polygons.clone(),
                runtime.scenery_statics.clone(),
                runtime.static_subtrees.clone(),
            );
            let installed = sheet_collision::install_into(
                sheet_collision::Collision::of(runtime),
                &placement.placed,
                limit,
            )
            .expect("installed");
            match keep {
                Keep::Both => {}
                Keep::SupportOnly => {
                    (
                        runtime.scenery,
                        runtime.scenery_polygons,
                        runtime.scenery_statics,
                        runtime.static_subtrees,
                    ) = scenery;
                }
                Keep::SceneryOnly => runtime.support = support,
            }
            println!("chunks of {limit}, {keep:?}: {installed}");
        }
        let runtime = &mut client.runtime;
        let built_sections = runtime.pilots[0].mech.sections;
        let ai_sections: Vec<_> = runtime.ai.iter().map(|a| a.mech.sections).collect();
        let input = MechInput {
            throttle: 0.6,
            selected_weapon: Some(0),
            fire: true,
            ..MechInput::default()
        };
        let mut out = Fight::default();
        let started = std::time::Instant::now();
        for tick in 1..=ticks {
            let step = runtime.step(&input);
            out.fired += step.fired;
            out.ai_fired += step.ai_fired;
            out.impacts += step.impacts;
            out.scenery_impacts += step.scenery_impacts;
            if tick % 2_000 == 0 {
                out.hashes.push(crate::flight_record::state_hash(runtime));
            }
        }
        out.seconds = started.elapsed().as_secs_f64();
        out.player_hurt = runtime.pilots[0].mech.sections != built_sections;
        out.ai_hurt = runtime
            .ai
            .iter()
            .zip(&ai_sections)
            .filter(|(a, before)| a.mech.sections != **before)
            .count();
        out.targets = runtime.scenery.len();
        out
    }

    /// **A fight over the remade sheets** (W5's acceptance: `mission_fight`
    /// on `sig2scn1` under the rule) fights as one over the original's does:
    /// shots leave and land, both sides fire and are hurt; it is another
    /// fight, since the sheets are other surfaces; and the same fight twice
    /// is the same to the bit. **The chunks are part of the rule**: an AI's
    /// avoidance probe meets a chunk as one obstacle and steers by its box's
    /// middle, as it does a relief tile, so other chunk sizes fly other
    /// fights (said, not asserted), which is why a recording carries its
    /// chunk size. **The cost** of the simulation's step over each, against
    /// the original's, and of the support and the scenery apart, is
    /// printed: each fight is run twice, interleaved, and its faster time
    /// kept, since the machine is shared.
    #[test]
    #[ignore = "needs an original MW2.PRJ and the remade sheets; set MERCS_PRJ and MERCS_WORLD_ASSETS_DIR"]
    fn a_fight_over_the_remade_sheets_fights_and_what_it_costs() {
        let bytes = archive();
        let ticks = 20_000;
        let variants = [
            ("the original's sheets", None, Keep::Both),
            ("remade in chunks of 1,024", Some(1_024), Keep::Both),
            ("remade in chunks of 4,096", Some(4_096), Keep::Both),
            ("remade in chunks of 16,384", Some(16_384), Keep::Both),
            ("remade, the support only", Some(4_096), Keep::SupportOnly),
            (
                "remade in chunks of 4,096, the scenery only",
                Some(4_096),
                Keep::SceneryOnly,
            ),
        ];
        let mut fights: Vec<Fight> = variants.iter().map(|_| Fight::default()).collect();
        for round in 0..2 {
            for (at, (name, chunk, keep)) in variants.iter().enumerate() {
                let fight = fight(&bytes, ticks, *chunk, *keep);
                println!(
                    "round {round}, {name}: {:.2} s for {ticks} ticks ({:.1} µs a tick), {} targets; \
                     fired {} (AI {}), {} impacts, {} on the world",
                    fight.seconds,
                    fight.seconds * 1e6 / f64::from(ticks),
                    fight.targets,
                    fight.fired,
                    fight.ai_fired,
                    fight.impacts,
                    fight.scenery_impacts
                );
                if round == 1 {
                    assert_eq!(
                        fight.hashes, fights[at].hashes,
                        "{name}: the same fight twice"
                    );
                }
                if round == 0 || fight.seconds < fights[at].seconds {
                    fights[at] = fight;
                }
            }
        }
        let (original, remade) = (&fights[0], &fights[2]);
        for (name, fight) in [("original", original), ("remade", remade)] {
            assert!(
                fight.fired > 0 && fight.ai_fired > 0,
                "{name}: both sides fire"
            );
            assert!(fight.impacts > 0, "{name}: shots land");
            assert!(
                fight.player_hurt && fight.ai_hurt > 0,
                "{name}: both sides are hurt"
            );
        }
        assert_ne!(
            original.hashes, remade.hashes,
            "the remade sheets are other surfaces"
        );
        let parted = |a: &Fight, b: &Fight| {
            a.hashes
                .iter()
                .zip(&b.hashes)
                .position(|(x, y)| x != y)
                .map_or("never".to_owned(), |at| {
                    format!("by tick {}", (at + 1) * 2_000)
                })
        };
        println!(
            "the remade fight parts from the original's {}; chunks of 1,024 from 4,096's {}, 16,384 {}",
            parted(original, remade),
            parted(&fights[1], remade),
            parted(&fights[3], remade)
        );
        println!("fastest of two, µs a tick:");
        for ((name, _, _), fight) in variants.iter().zip(&fights) {
            println!("  {name}: {:.1}", fight.seconds * 1e6 / f64::from(ticks));
        }
    }
}
