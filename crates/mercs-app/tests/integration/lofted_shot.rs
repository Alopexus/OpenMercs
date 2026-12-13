//! **The lofted shot on a real map** (wave 5, F6; the owner's Q15 of
//! 2026-10-14): a NARC'd target behind a crest holds its lock, and LRMs
//! fired with the torso pitched up hard climb, come down over the crest and
//! strike it, where fired level they strike the crest.
//!
//! **Ignored by default**; it needs an original archive.
//!
//! ```text
//! MERCS_PRJ=".../MW2.PRJ" \
//!   cargo test -p mercs-app --release --test integration lofted_shot:: -- --ignored --nocapture
//! ```
//!
//! `sig2scn1` under the ground relief at strength 20 (recipe 4, the owner's
//! flights'), the player armed with an LRM 20 and a NARC, every AI disarmed
//! and every one but the target held far off, so each impact in a step's
//! report is the player's. The target is pinned at spots the search finds
//! down the player's aim: behind a relief tile, behind a static's collider,
//! or in the open. **Counted per missile over many salvos**, never read off
//! one: what a salvo does depends on the crest's shape and distance, so the
//! counts are summed over every spot, and each spot's own line is printed.
//!
//! The two presets differ here only in where a volley converges
//! (`Convergence`): Classic's aim-distance point along the aim, Enhanced's
//! what the crosshair is over. Both carry the sight line (Q14) and plant the
//! beacon.

use crate::common::archive;
use mercs_app::geometry::measure_actors;
use mercs_app::relief_install::Recipe;
use mercs_app::world;
use mercs_assets::mission_runtime as assembly;
use mercs_sim::ai::TargetHandle;
use mercs_sim::convergence::Convergence;
use mercs_sim::mech::MechInput;
use mercs_sim::mission_runtime::lock_sight::SightBlock;
use mercs_sim::mission_runtime::{MissionRuntime, StandIns};
use mercs_sim::movement::Vector3;
use mercs_sim::projectiles::MissileAim;
use mercs_sim::weapons::{WeaponClass, WeaponMount, WeaponSlot};

const SCENE: &str = "sig2scn1";
/// The owner's ground detail in his flights.
const STRENGTH: f32 = 20.0;
/// The torso tilts tried, as the controller sends them: the ramp's target,
/// whose half is the aim's pitch. 90 is the controller's full scale
/// (`DEFAULT_TORSO_TILT_RANGE`), 45 degrees up.
const TILTS: [f32; 4] = [0.0, 40.0, 60.0, 90.0];
/// Ticks the torso is held at its tilt before the trigger, so the ramp has
/// arrived (with a beacon the cone does not matter).
const TILT_LEAD: i32 = 400;
/// How far behind the player every actor but the target is held, out of
/// the salvo's way: 300 m, and 30 m more for each after the first. Not far
/// off the map: a ray from there to the player builds the relief all along
/// it, which ran a first version of this test out of memory.
const BEHIND: f32 = 30_000.0;
const BEHIND_STEP: f32 = 3_000.0;

fn catalog(class: u32) -> Option<WeaponClass> {
    mercs_sim::weapon_catalog::class(class)
}

fn class_named(name: &str) -> WeaponClass {
    catalog(mercs_sim::weapon_catalog::index_of(name).expect("a record")).expect("its class")
}

/// The harness, as `mission_fight`'s, with the relief on, the sight line
/// as `sight` says, the beacon planted, and the preset's convergence.
fn stand_ins(convergence: Convergence, sight: bool) -> StandIns {
    StandIns {
        place_player_at_spawn: false,
        spawn_fall_is_harmless: true,
        convergence,
        ground_relief: true,
        lock_needs_sight: sight,
        ..crate::common::stand_ins()
    }
}

/// A preset as far as this test can tell them apart.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Preset {
    Classic,
    Enhanced,
}

impl Preset {
    fn convergence(self) -> Convergence {
        match self {
            Preset::Classic => Convergence::Classic,
            Preset::Enhanced => Convergence::Converged,
        }
    }
}

/// The mission, armed and cleared: the player with an LRM 20 (slot 0) and
/// a NARC (slot 1), unlimited; every AI disarmed and its armour made
/// unbreakable; the nearest hostile held as the player's target.
struct Range {
    runtime: MissionRuntime,
    target: TargetHandle,
    target_ai: usize,
    others: Vec<TargetHandle>,
}

fn range(bytes: &[u8], preset: Preset, sight: bool) -> Range {
    let resources = assembly::bwd_resources(bytes);
    let closure = assembly::closure_of(&resources, SCENE);
    assert!(!closure.is_empty(), "{SCENE} resolved to nothing");
    let groups = mercs_assets::groups::assemble(&closure, |_| None);
    let (mut runtime, report) = assembly::assemble(
        bytes,
        &closure,
        &groups,
        &catalog,
        stand_ins(preset.convergence(), sight),
    )
    .expect("the scene assembles");
    measure_actors(bytes, &mut runtime, &report);
    let scene_world = world::assemble(bytes, &closure);
    scene_world.install(&mut runtime, &report.statics);
    let (installed, _) = mercs_app::relief_install::install_sharing_under(
        &scene_world,
        &mut runtime,
        SCENE,
        [],
        STRENGTH,
        Recipe::V4,
    )
    .unwrap_or_else(|why| panic!("{SCENE}: no relief: {why:?}"));
    println!("{installed}");

    runtime.pilots[0].mech.spec.weapons = vec![
        WeaponMount::ungrouped(class_named("LRM20")),
        WeaponMount::ungrouped(class_named("NARC")),
        WeaponMount::ungrouped(class_named("cSSRM6")),
    ];
    runtime.pilots[0].mech.slots = runtime.pilots[0]
        .mech
        .spec
        .weapons
        .iter()
        .map(|mount| WeaponSlot::new(*mount))
        .collect();
    for actor in &mut runtime.ai {
        actor.mech.slots.clear();
        for section in &mut actor.mech.sections {
            section.front_armor = 1.0e9;
            section.rear_armor = 1.0e9;
        }
    }
    // As the self-test's `MERCS_SELFTEST_LOCK`: the nearest hostile, once
    // the sensors have one.
    let mut target = None;
    for _ in 0..20_000 {
        target = runtime.target_nearest_enemy(0);
        if target.is_some() {
            break;
        }
        runtime.step(&MechInput::default());
    }
    let target = target.expect("a hostile");
    runtime.pilots[0].restriction_bypass = true;
    // And the player's start-up (`PowerState`, six to eight seconds).
    for _ in 0..5_000 {
        if runtime.pilots[0].mech.power.running() {
            break;
        }
        runtime.step(&MechInput::default());
    }
    assert!(
        runtime.pilots[0].mech.power.running(),
        "the player's Mech starts up"
    );
    let target_ai = runtime
        .ai
        .iter()
        .position(|actor| runtime.actor_handles[actor.actor_index] == Some(target))
        .expect("the target is an AI Mech");
    let others = runtime
        .ai
        .iter()
        .filter_map(|actor| runtime.actor_handles[actor.actor_index])
        .filter(|handle| *handle != target)
        .collect();
    Range {
        runtime,
        target,
        target_ai,
        others,
    }
}

/// The ground under `(x, z)`.
fn ground(runtime: &MissionRuntime, x: f32, z: f32) -> f32 {
    runtime.support.height_below(x, z, 100_000.0)
}

/// What a spot's sight line meets, in the search's terms.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Cover {
    Relief,
    Static,
}

/// One spot: the player's position and heading, the target's position
/// behind cover, and the last clear position in front of it on the same
/// line (for a lock earned in the open), with its range.
#[derive(Debug, Clone, Copy)]
struct Spot {
    from: Vector3,
    heading: f32,
    behind: Vector3,
    open: Option<Vector3>,
    range_m: f32,
}

impl Range {
    /// Hold every actor but the target behind the player at `spot`, on the
    /// ground, out of the salvo's way.
    fn clear_the_field(&mut self, spot: &Spot) {
        let heading = spot.heading.to_radians();
        let (dx, dz) = (heading.sin(), heading.cos());
        for (k, handle) in self.others.clone().into_iter().enumerate() {
            #[allow(clippy::cast_precision_loss)]
            let back = BEHIND + BEHIND_STEP * k as f32;
            let (x, z) = (spot.from.x - dx * back, spot.from.z - dz * back);
            let at = Vector3 {
                x,
                y: ground(&self.runtime, x, z),
                z,
            };
            self.runtime.place_actor(handle, at);
        }
    }

    fn place_player(&mut self, at: Vector3, heading: f32) {
        let player = self.runtime.actor_handles
            [self.runtime.pilots[0].actor_index.expect("player")]
        .expect("the player's handle");
        self.runtime.place_actor(player, at);
        self.runtime.pilots[0].mech.heading_degrees = heading;
    }

    fn covered(&mut self, cover: Cover) -> Option<bool> {
        let blocked = self.runtime.lock_sight_blocked(0, self.target);
        Some(match blocked {
            None => false,
            Some(SightBlock::Floor) => false,
            Some(SightBlock::Scenery(index)) => match cover {
                Cover::Relief => self
                    .runtime
                    .relief
                    .as_ref()
                    .is_some_and(|relief| relief.is_relief(index)),
                Cover::Static => self
                    .runtime
                    .scenery_statics
                    .get(index)
                    .copied()
                    .flatten()
                    .is_some(),
            },
        })
    }

    /// **The spots down the player's aim where `cover` hides the target**:
    /// from each of `origins`, every 15 degrees round, the middle of the
    /// first run of spots from 100 m out that the cover blocks, kept when it
    /// lies within 450 m; and in front of the run the last spot whose line
    /// is clear.
    fn spots(&mut self, origins: &[Vector3], cover: Cover, wanted: usize) -> Vec<Spot> {
        let mut found = Vec::new();
        for origin in origins {
            let from = Vector3 {
                y: ground(&self.runtime, origin.x, origin.z),
                ..*origin
            };
            for turn in 0..24 {
                #[allow(clippy::cast_precision_loss)]
                let heading = 15.0 * turn as f32;
                self.place_player(from, heading);
                let aim = self.runtime.pilots[0].mech.aim_direction();
                let flat = (aim.x * aim.x + aim.z * aim.z).sqrt().max(1e-6);
                let (dx, dz) = (aim.x / flat, aim.z / flat);
                let at_range = |runtime: &MissionRuntime, d: f32| {
                    let (x, z) = (from.x + dx * d, from.z + dz * d);
                    Vector3 {
                        x,
                        y: ground(runtime, x, z),
                        z,
                    }
                };
                let mut run: Vec<f32> = Vec::new();
                let mut last_clear = None;
                for d in (4_000..=45_000).step_by(200) {
                    #[allow(clippy::cast_precision_loss)]
                    let d = d as f32;
                    let at = at_range(&self.runtime, d);
                    self.runtime.place_actor(self.target, at);
                    let blocked = self.covered(cover).unwrap_or(false);
                    let clear = self.runtime.lock_sight_blocked(0, self.target).is_none();
                    if blocked && d >= 10_000.0 {
                        run.push(d);
                    } else if !run.is_empty() {
                        break;
                    } else if clear {
                        last_clear = Some(d);
                    }
                }
                if run.is_empty() {
                    continue;
                }
                let middle = run[run.len() / 2];
                found.push(Spot {
                    from,
                    heading,
                    behind: at_range(&self.runtime, middle),
                    open: last_clear
                        .filter(|d| *d >= 4_000.0)
                        .map(|d| at_range(&self.runtime, d)),
                    range_m: middle / 100.0,
                });
                if found.len() >= wanted {
                    return found;
                }
            }
        }
        found
    }

    /// Re-arm the launchers, so each salvo starts ready.
    fn rearm(&mut self) {
        let weapons = self.runtime.pilots[0].mech.spec.weapons.clone();
        self.runtime.pilots[0].mech.slots = weapons.iter().map(|m| WeaponSlot::new(*m)).collect();
    }

    /// **One salvo**: the target pinned at `at` (then at `after` from the
    /// trigger's tick, when given), the torso at `tilt` from `tilt_from`
    /// ticks after the trigger (negative: before it), slot `slot` fired
    /// once, every missile followed to its end.
    fn salvo(
        &mut self,
        spot: &Spot,
        at: Vector3,
        after: Option<Vector3>,
        slot: usize,
        tilt: f32,
        tilt_from: i32,
    ) -> Salvo {
        self.rearm();
        self.place_player(spot.from, spot.heading);
        let hold = |tick: i32| MechInput {
            selected_weapon: Some(slot),
            torso_tilt: if tick >= tilt_from { tilt } else { 0.0 },
            ..MechInput::default()
        };
        // The lock where it can be earned, and the torso brought to where
        // the pilot holds it before the trigger.
        let lead = TILT_LEAD.max(2 * mercs_sim::target_lock::LOCK_DWELL_TICKS);
        for tick in -lead..0 {
            self.clear_the_field(spot);
            self.runtime.place_actor(self.target, at);
            self.runtime.pilots[0].mech.heading_degrees = spot.heading;
            self.runtime.step(&hold(tick));
        }
        let source = self.runtime.player_shot_source();
        let mut salvo = Salvo {
            salvos: 1,
            locked_at_launch: u64::from(self.runtime.pilots[0].missile_lock.locked),
            ..Salvo::default()
        };
        let mut latched = true;
        let mut pinned = at;
        let mut locked_after = false;
        for tick in 0..3_000 {
            self.clear_the_field(spot);
            self.runtime.place_actor(self.target, pinned);
            self.runtime.pilots[0].mech.heading_degrees = spot.heading;
            let report = self.runtime.step(&MechInput {
                fire: tick == 0,
                ..hold(tick)
            });
            if tick == 0 {
                let mech = &self.runtime.pilots[0].mech;
                assert!(
                    mech.power.running() && !mech.heat.shut_down && !mech.destroyed,
                    "the player can fire: power {:?}, shut down {}, destroyed {}, slot {:?}",
                    mech.power,
                    mech.heat.shut_down,
                    mech.destroyed,
                    mech.slots.get(slot).map(|s| s.phase),
                );
                if let Some(moved) = after {
                    pinned = moved;
                }
            }
            salvo.fired += report.fired;
            salvo.struck += report.impacts
                - report.ground_impacts
                - report.scenery_impacts
                - report.parts_shot
                - report.missile_arrival_duds;
            salvo.arrived += report.missile_arrivals;
            salvo.duds += report.missile_arrival_duds;
            salvo.crest += report.relief_impacts;
            salvo.scenery += report.scenery_impacts + report.ground_impacts - report.relief_impacts;
            let mut live = 0;
            for shot in self
                .runtime
                .projectiles
                .iter()
                .filter(|shot| shot.source == source)
            {
                live += 1;
                latched &= shot.target.is_some();
            }
            // `LOFTED_TRACE=1`: the first live missile every 10 ticks, its
            // height over the target's feet, its range to the body origin
            // and its speed: what an expired salvo did.
            if std::env::var("LOFTED_TRACE").is_ok_and(|v| v == "1") && tick % 10 == 0 {
                let target = &self.runtime.ai[self.target_ai].mech;
                let origin = target.classic_origin();
                if let Some(shot) = self
                    .runtime
                    .projectiles
                    .iter()
                    .find(|shot| shot.source == source)
                {
                    let (dx, dy, dz) = (
                        shot.position.x - origin.x,
                        shot.position.y - origin.y,
                        shot.position.z - origin.z,
                    );
                    let v = shot.velocity;
                    println!(
                        "  trace tick {tick}: over the feet {:.0}, to the body origin {:.0} (flat {:.0}), speed {:.1}, steering {}",
                        shot.position.y - target.position.y,
                        (dx * dx + dy * dy + dz * dz).sqrt(),
                        (dx * dx + dz * dz).sqrt(),
                        (v.x * v.x + v.y * v.y + v.z * v.z).sqrt(),
                        shot.target.is_some()
                    );
                }
            }
            if report.fired > 0 {
                locked_after = self.runtime.pilots[0].missile_lock.locked;
            }
            if tick > 300 && live == 0 {
                break;
            }
        }
        assert!(
            salvo.fired > 0,
            "the launcher fired nothing: slot {:?}, selected {slot}",
            self.runtime.pilots[0].mech.slots.get(slot)
        );
        salvo.expired = salvo.fired - salvo.struck - salvo.crest - salvo.scenery - salvo.duds;
        salvo.latched = u64::from(latched && salvo.fired > 0);
        salvo.locked_at_end = u64::from(locked_after);
        salvo
    }
}

/// What a run of salvos did, summed per missile.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
struct Salvo {
    salvos: u64,
    fired: u64,
    /// On the target.
    struck: u64,
    /// On a relief tile.
    crest: u64,
    /// On any other scenery or the floor.
    scenery: u64,
    expired: u64,
    /// Taken by the seeker's arrival (`MissionRuntime::missile_aim`),
    /// struck or not.
    arrived: u64,
    /// Arrivals at the target that delivered nothing (the original's rule).
    duds: u64,
    /// Salvos whose every missile carried the latched target, the lock
    /// held as the cycle opened, and the lock held after the last missile
    /// left.
    latched: u64,
    locked_at_launch: u64,
    locked_at_end: u64,
}

impl std::ops::AddAssign for Salvo {
    fn add_assign(&mut self, other: Self) {
        self.salvos += other.salvos;
        self.fired += other.fired;
        self.struck += other.struck;
        self.crest += other.crest;
        self.scenery += other.scenery;
        self.expired += other.expired;
        self.arrived += other.arrived;
        self.duds += other.duds;
        self.latched += other.latched;
        self.locked_at_launch += other.locked_at_launch;
        self.locked_at_end += other.locked_at_end;
    }
}

/// The player's spawn and points round it, so the search meets crests at
/// LRM ranges outside the flat play area.
fn origins(runtime: &MissionRuntime) -> Vec<Vector3> {
    let spawn = runtime.pilots[0].mech.position;
    let mut out = vec![spawn];
    for ring in [40_000.0_f32, 80_000.0] {
        for k in 0..8 {
            #[allow(clippy::cast_precision_loss)]
            let a = (45.0 * k as f32).to_radians();
            out.push(Vector3 {
                x: spawn.x + ring * a.sin(),
                y: 0.0,
                z: spawn.z + ring * a.cos(),
            });
        }
    }
    out
}

/// **Q15 on `sig2scn1` at ground detail 20**, both presets:
/// (a) a beaconed target behind a crest holds the lock; (b) LRMs fired with
/// the torso pitched up climb over the crest and strike it; (c) fired level
/// they strike the crest; (d) without a beacon there is no lock behind
/// cover, under either preset, where the original's rule locks; and (e) a
/// lock earned in the open guides the salvo its cycle latched after the
/// target steps behind the crest. Then the same behind a static's collider.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn a_lofted_salvo_clears_a_crest_on_sig2scn1() {
    let bytes = archive();
    for preset in [Preset::Classic, Preset::Enhanced] {
        let mut range = range(&bytes, preset, true);
        let origins = origins(&range.runtime);
        let spots = range.spots(&origins, Cover::Relief, 8);
        println!("{preset:?}: {} crest spots", spots.len());
        assert!(spots.len() >= 4, "crests to shoot over");

        // (a) and (b), (c): beaconed, every tilt.
        let mut by_tilt = [Salvo::default(); TILTS.len()];
        for spot in &spots {
            range.runtime.ai[range.target_ai].mech.beacon = true;
            for (i, tilt) in TILTS.iter().enumerate() {
                let salvo = range.salvo(spot, spot.behind, None, 0, *tilt, -TILT_LEAD);
                println!(
                    "{preset:?} beacon, crest at {:.0} m heading {:.0}, tilt {tilt}: {salvo:?}",
                    spot.range_m, spot.heading
                );
                by_tilt[i] += salvo;
            }
        }
        for (tilt, total) in TILTS.iter().zip(by_tilt) {
            println!("{preset:?} beacon, tilt {tilt}, every spot: {total:?}");
            assert_eq!(total.locked_at_launch, total.salvos, "(a) held: {total:?}");
            assert_eq!(total.locked_at_end, total.salvos, "(a) held: {total:?}");
            assert_eq!(total.latched, total.salvos, "(a) latched: {total:?}");
        }
        let (level, lofted) = (by_tilt[0], by_tilt[TILTS.len() - 1]);
        assert!(
            level.crest > level.struck,
            "(c) level into the crest: {level:?}"
        );
        assert!(
            lofted.struck > lofted.crest,
            "(b) lofted over it: {lofted:?}"
        );
        assert!(lofted.struck > level.struck, "(b) more strike lofted");

        // (d): no beacon, no lock behind the crest.
        range.runtime.ai[range.target_ai].mech.beacon = false;
        let mut unbeaconed = Salvo::default();
        for spot in &spots {
            unbeaconed += range.salvo(spot, spot.behind, None, 0, 0.0, 0);
        }
        println!("{preset:?} no beacon, level, every spot: {unbeaconed:?}");
        assert_eq!(
            unbeaconed.locked_at_launch, 0,
            "(d) no lock: {unbeaconed:?}"
        );
        assert_eq!(unbeaconed.latched, 0, "(d) nothing latched");

        // (e): locked in the open, then behind the crest as the salvo
        // leaves; level, and pitched up from the trigger.
        for tilt in [0.0, 90.0] {
            let mut moved = Salvo::default();
            for spot in spots.iter().filter(|s| s.open.is_some()) {
                let open = spot.open.expect("filtered");
                moved += range.salvo(spot, open, Some(spot.behind), 0, tilt, 1);
            }
            println!("{preset:?} open then behind, tilt {tilt}, every spot: {moved:?}");
            assert_eq!(
                moved.locked_at_launch, moved.salvos,
                "(e) locked: {moved:?}"
            );
            assert_eq!(moved.locked_at_end, 0, "(e) the lock lost: {moved:?}");
            assert_eq!(moved.latched, moved.salvos, "(e) still guided: {moved:?}");
        }

        // A building: a static's collider between.
        let buildings = range.spots(&origins, Cover::Static, 4);
        println!("{preset:?}: {} building spots", buildings.len());
        range.runtime.ai[range.target_ai].mech.beacon = true;
        for tilt in [0.0, 90.0] {
            let mut total = Salvo::default();
            for spot in &buildings {
                let salvo = range.salvo(spot, spot.behind, None, 0, tilt, -TILT_LEAD);
                println!(
                    "{preset:?} beacon, building at {:.0} m heading {:.0}, tilt {tilt}: {salvo:?}",
                    spot.range_m, spot.heading
                );
                total += salvo;
            }
            println!("{preset:?} beacon, building, tilt {tilt}, every spot: {total:?}");
            assert_eq!(
                total.locked_at_launch, total.salvos,
                "held behind a building"
            );
        }
    }

    // (d)'s control: the original's rule locks behind the same crest.
    let mut original = range(&bytes, Preset::Classic, false);
    let origins = origins(&original.runtime);
    let spots = original.spots(&origins, Cover::Relief, 4);
    original.runtime.ai[original.target_ai].mech.beacon = false;
    let mut through = Salvo::default();
    for spot in &spots {
        through += original.salvo(spot, spot.behind, None, 0, 0.0, 0);
    }
    println!("original's rule, no beacon, level, every spot: {through:?}");
    assert_eq!(
        through.locked_at_launch, through.salvos,
        "the control locks"
    );
}

impl Range {
    /// Make AI actor `ai` the target: held by the player's lock, every
    /// other actor held out of the way.
    fn retarget(&mut self, ai: usize) {
        let handle = |runtime: &MissionRuntime, k: usize| {
            runtime.actor_handles[runtime.ai[k].actor_index].expect("a handle")
        };
        self.target = handle(&self.runtime, ai);
        self.target_ai = ai;
        self.others = (0..self.runtime.ai.len())
            .filter(|k| *k != ai)
            .map(|k| handle(&self.runtime, k))
            .collect();
        self.runtime.pilots[0].lock = Some(self.target);
    }

    /// **Spots in the open**: from the player's spawn, every heading whose
    /// line to the target is clear at both `ranges`, up to `wanted`.
    fn open_spots(&mut self, ranges: &[f32], wanted: usize) -> Vec<Spot> {
        let spawn = self.runtime.pilots[0].mech.position;
        let from = Vector3 {
            y: ground(&self.runtime, spawn.x, spawn.z),
            ..spawn
        };
        let mut found = Vec::new();
        for turn in 0..24 {
            #[allow(clippy::cast_precision_loss)]
            let heading = 15.0 * turn as f32;
            self.place_player(from, heading);
            let aim = self.runtime.pilots[0].mech.aim_direction();
            let flat = (aim.x * aim.x + aim.z * aim.z).sqrt().max(1e-6);
            let (dx, dz) = (aim.x / flat, aim.z / flat);
            let mut clear = true;
            for d in ranges {
                let (x, z) = (from.x + dx * d, from.z + dz * d);
                let at = Vector3 {
                    x,
                    y: ground(&self.runtime, x, z),
                    z,
                };
                self.runtime.place_actor(self.target, at);
                clear &= self.runtime.lock_sight_blocked(0, self.target).is_none();
            }
            if !clear {
                continue;
            }
            for d in ranges {
                let (x, z) = (from.x + dx * d, from.z + dz * d);
                found.push(Spot {
                    from,
                    heading,
                    behind: Vector3 {
                        x,
                        y: ground(&self.runtime, x, z),
                        z,
                    },
                    open: None,
                    range_m: d / 100.0,
                });
            }
            if found.len() >= wanted * ranges.len() {
                break;
            }
        }
        found
    }
}

/// **The missiles' aim point and arrival, counted** (wave 5's M6; the
/// owner's Q8 of stage 2): the same salvos under this project's earlier
/// rule (the sphere's centre), the original's (its position and the
/// arrival, which delivers nothing at an actor) and the arrival striking.
/// Per missile, beaconed so the lock needs no cone: F6's crest spots, level
/// and pitched up; then every AI chassis on the map in the open at 200 m
/// and 400 m, level, with an LRM 20, and the Mech with a Streak SRM 6.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn the_missiles_aim_point_and_arrival_counted_on_sig2scn1() {
    let bytes = archive();
    let aims = [
        MissileAim::SphereCentre,
        MissileAim::Original,
        MissileAim::Strike,
    ];
    for aim in aims {
        let mut range = range(&bytes, Preset::Enhanced, true);
        range.runtime.missile_aim = aim;
        let origins = origins(&range.runtime);
        let spots = range.spots(&origins, Cover::Relief, 8);
        range.runtime.ai[range.target_ai].mech.beacon = true;
        for tilt in [0.0, 90.0] {
            let mut total = Salvo::default();
            for spot in &spots {
                total += range.salvo(spot, spot.behind, None, 0, tilt, -TILT_LEAD);
            }
            println!("{aim:?} crests, beacon, tilt {tilt}, every spot: {total:?}");
            if tilt > 0.0 {
                assert!(
                    total.struck + total.duds >= total.fired * 9 / 10,
                    "{total:?}"
                );
            }
        }

        // Every AI chassis in the open, once each.
        let mut seen = std::collections::BTreeSet::new();
        for ai in 0..range.runtime.ai.len() {
            let index = range.runtime.ai[ai].actor_index;
            let mech = &range.runtime.ai[ai].mech;
            let key = (
                mech.spec.actor_class,
                (mech.spec.vertical_extent * 10.0) as i64,
                mech.spec.tonnage,
            );
            if !seen.insert(key) {
                continue;
            }
            let volume = range.runtime.actor_volumes.get(index).copied().flatten();
            let origin_lift = mech.spec.vertical_extent - mech.spec.rest_height;
            let class = mech.spec.actor_class;
            let tonnage = mech.spec.tonnage;
            range.retarget(ai);
            range.runtime.ai[ai].mech.beacon = true;
            let open = range.open_spots(&[20_000.0, 40_000.0], 4);
            if open.is_empty() {
                println!("{aim:?} actor {index} class {class}: no open spot");
                continue;
            }
            let mut total = Salvo::default();
            for spot in &open {
                total += range.salvo(spot, spot.behind, None, 0, 0.0, 0);
            }
            println!(
                "{aim:?} actor {index} class {class} {tonnage} t, body origin {origin_lift:.0} over the feet, volume {volume:?}: LRM 20 in the open, every spot: {total:?}"
            );
            if class == 1 {
                let mut streak = Salvo::default();
                for spot in open.iter().filter(|s| s.range_m < 300.0) {
                    streak += range.salvo(spot, spot.behind, None, 2, 0.0, 0);
                }
                println!("{aim:?} actor {index}: Streak SRM 6 at 200 m: {streak:?}");
            }
        }
    }
}

/// **One salvo, traced**: `LOFTED_SPOT` (an index into the crest spots,
/// default 7), `LOFTED_TILT` (default 40) and `LOFTED_AIM` (`sphere`,
/// `original` or `strike`), under Classic, with `LOFTED_TRACE=1` printing
/// the first missile's flight. An instrument for a salvo the counts above
/// say expired.
#[cfg(feature = "instruments")]
#[test]
#[ignore = "an instrument; needs an original MW2.PRJ"]
fn trace_one_lofted_salvo() {
    let bytes = archive();
    let var = |name: &str| std::env::var(name).ok();
    let index: usize = var("LOFTED_SPOT").and_then(|v| v.parse().ok()).unwrap_or(7);
    let tilt: f32 = var("LOFTED_TILT")
        .and_then(|v| v.parse().ok())
        .unwrap_or(40.0);
    let aim = match var("LOFTED_AIM").as_deref() {
        Some("sphere") => MissileAim::SphereCentre,
        Some("strike") => MissileAim::Strike,
        _ => MissileAim::Original,
    };
    let mut range = range(&bytes, Preset::Classic, true);
    range.runtime.missile_aim = aim;
    let origins = origins(&range.runtime);
    let spots = range.spots(&origins, Cover::Relief, 8);
    let spot = spots[index.min(spots.len() - 1)];
    range.runtime.ai[range.target_ai].mech.beacon = true;
    let salvo = range.salvo(&spot, spot.behind, None, 0, tilt, -TILT_LEAD);
    println!(
        "{aim:?} crest at {:.0} m heading {:.0}, tilt {tilt}: {salvo:?}",
        spot.range_m, spot.heading
    );
}
