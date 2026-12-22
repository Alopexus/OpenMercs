// A test may measure by the system's own functions; the crates may not (ADR 0317).
#![allow(clippy::disallowed_methods)]
#![cfg(feature = "instruments")]
// An instrument (the tests' audit, 2026-12-08): out of the suite, kept behind the
// crate's `instruments` feature; run it with `--features instruments -- --ignored`.
//! **Do locked LRMs hit for less than dumbfired ones?** (item 15 of the next
//! ten; the owner, 2026-11-13: "Locked on LRMs seem to be doing less damage
//! to a target than when they are dumbfired at a target and hit.
//! Investigate?")
//!
//! **Ignored by default**; it needs an original archive (the four tests take
//! about 26 minutes in release, three columns each):
//!
//! ```text
//! tools/archive-one.sh <out> mercs-session --test locked_lrms -- --nocapture
//! ```
//!
//! The findings are ADR 0199's: a locked salvo that lands does what a
//! dumbfired one does; the lock stops landing on a target moving across the
//! line faster than about 7 m/s (the original's seeker); most of an LRM's
//! damage is its impact's splash, capped by the spawner's crowd rule.
//!
//! **Before and after `RULE` 100** (Enhanced's seeker leads its target, the
//! owner's answer): every test flies three columns, Classic (the control,
//! the original's pursuit), `enhanced-pursuit` (Enhanced's column with the
//! lead off, `MERCS_MISSILE_LEAD=pursuit`: the column before the rule) and
//! Enhanced (the lead). The target is pinned every tick with its velocity
//! set to the harness's drift (zero standing), the velocity the lead reads;
//! `velocity_error` reports how far its own drive moved it off that within
//! a step.
//!
//! **Item 14's salvo totals** (`salvo_totals_by_launcher`): the same range
//! with every launcher item 14's proposal weighs (the LRMs, SRMs, Streaks
//! and PPCs, [`SALVOS`]), each at ranges inside its offered one, a shot's
//! direct hits counted in its own point and the rest its impact's splash.
//!
//! **Equal tons fired together** (`volleys_of_equal_tonnage`, the
//! proposal's second draft): the crowd rule counts every live burst of an
//! index near a point, whoever fired it, so several launchers fired at once
//! share one target's splash. Ten tons of LRMs (one LRM 20, two LRM 10s,
//! five LRM 5s), two LRM 15s, and six tons of SRMs (two SRM 6s, three SRM
//! 4s, six SRM 2s), each set opened by the alpha strike, Enhanced's column.
//! **The ripple** (`salvos_at_another_ripple`): one launcher at another's
//! spacing between missiles, which decides how many bursts a salvo places.
//!
//! **Before and after `RULE` 101** (Enhanced's launchers fired together add
//! up, the owner's word): `volleys_of_equal_tonnage` flies each set's volley
//! under `enhanced-shared` (Enhanced's column with the original's one crowd,
//! `MERCS_SPLASH_CROWD=shared`: the column before the rule) and Enhanced
//! (each launcher's own), and, under Enhanced, **each launcher of the set
//! alone** from the same mounts (`volley-alone`), so a volley is set against
//! the sum of its launchers. A launcher's splash under the rule may outlive
//! its drawn bursts (`EffectPool::launched`), and a salvo is flown until it
//! ends.
//!
//! **Before and after `RULE` 103** (Enhanced's range pass, item 14 as the
//! owner answered it, ADR 0205): `salvo_totals_by_launcher` flies every
//! launcher under `enhanced-rebalanced` (Enhanced's column with the balance
//! pass alone, `MERCS_WEAPON_PACE=rebalanced`: the column before the rule)
//! and Enhanced (the range pass), standing and walking, beside Classic. A
//! salvo's figure is its count, damage and ripple against the splash; the
//! cycle never enters it.
//!
//! **Measured per opportunity** (memory `measure-a-rule-per-opportunity`).
//! The mission is assembled as the client assembles it, under each preset's
//! whole column (`FlightRules::of(Ruleset::CLASSIC)` and `ENHANCED`, every
//! phase of `assembly::assemble` in its order), with a stand-in chassis put in
//! the target actor's place before `configure`, so its hit volume, part boxes
//! and splash centre are its own. The shooter and the target are pinned every
//! tick, every other actor is disarmed and held 300 m behind the shooter, the
//! target's armour is set before each salvo to a depth no salvo breaks but
//! shallow enough that an `f32` still counts a splash's 1/256 (wave 5's
//! `missile_aim_comparison` used 100,000, where a splash tick is below the
//! float's step, so it never saw one), and every salvo starts from the same
//! saved random state. The torso is tilted onto the target's body origin in
//! both modes, as a pilot puts the crosshair on it.
//!
//! **The only difference between a pair of salvos is the lock.** *Locked*
//! earns it over the dwell, as a pilot does. *Dumbfired* keeps the target
//! selected (so the aim distance and everything else that reads the target
//! is the same) and holds the missile lock unmade, through the net client's
//! told lock with no lock told (`Pilot::lock_told`).
//!
//! **Each salvo's damage is split tick by tick.** A section's loss on a tick,
//! rounded to whole missiles, is the direct hits on it; the rest is splash
//! (the missile impact's effect 3 sweeps 7.5/256 a tick over its 253 ticks,
//! `mercs_sim::effects`). The step's own counts are the control: the direct
//! hits must equal the impacts on the target, and the splash a tick must be
//! 7.5/256 for every (burst, target) pair the sweep reported.
//!
//! One line a result, `LRM <case> <preset> <mode> key=value ...`.

use std::collections::BTreeMap;

use mercs_campaign::ruleset::Ruleset;
use mercs_session::assembly;
use mercs_session::rules::FlightRules;
use mercs_sim::ai::TargetHandle;
use mercs_sim::mech::{MechInput, MechState, SECTION_COUNT};
use mercs_sim::mission_runtime::MissionRuntime;
use mercs_sim::movement::Vector3;
use mercs_sim::random::ClassicRandom;
use mercs_sim::target_lock::TargetLock;
use mercs_sim::weapons::{WeaponMount, WeaponSlot};

const SCENE: &str = "sig2scn1";
/// The four target weights, light to assault (configuration, chassis), as
/// `mercs-app`'s `missile_aim_comparison` stands them in.
const WEIGHTS: [(&str, &str, &str); 4] = [
    ("light", "jen00std", "isjenner"),
    ("medium", "hch00std", "hnchback"),
    ("heavy", "tbr00std", "timbrwlf"),
    ("assault", "atl00std", "atlas"),
];
/// The launchers, by catalog name, and the section each is mounted in
/// (left torso, right torso).
const LAUNCHERS: [(&str, u8); 2] = [("LRM20", 1), ("LRM10", 3)];
/// 200, 400 and 600 m.
const RANGES: [f32; 3] = [20_000.0, 40_000.0, 60_000.0];
/// **Item 14's launchers** (`salvo_totals_by_launcher`), by catalog name,
/// each at three ranges inside its offered one: the four LRMs at
/// [`RANGES`] (the LRM 20 and LRM 10 repeat ADR 0199's figures, the
/// control), the SRMs and Streaks at 90, 180 and 250 m, the PPCs at 180, 360
/// and 540 m. The Clan LRMs and SRMs fire the Inner Sphere's salvos (the
/// same damage, count and cadence) and are left out; the Clan Streak 4 and 6
/// (cadence 45, not 60) and the Clan ER PPC (22.5) are in.
const SALVOS: [(&str, [f32; 3]); 13] = [
    ("LRM20", RANGES),
    ("LRM15", RANGES),
    ("LRM10", RANGES),
    ("LRM5", RANGES),
    ("SRM6", SHORT),
    ("SRM4", SHORT),
    ("SRM2", SHORT),
    ("SSRM2", SHORT),
    ("cSSRM4", SHORT),
    ("cSSRM6", SHORT),
    ("PPC", PPC_RANGES),
    ("erPPC", PPC_RANGES),
    ("cerPPC", PPC_RANGES),
];
/// 90, 180 and 250 m: inside the SRMs' and Streaks' offered 270 m.
const SHORT: [f32; 3] = [9_000.0, 18_000.0, 25_000.0];
/// 180, 360 and 540 m: inside the PPC's offered 540 m.
const PPC_RANGES: [f32; 3] = [18_000.0, 36_000.0, 54_000.0];
/// **A set of identical launchers** the player mounts alone: a label, the
/// catalog name, how many, the ripple (ticks between a salvo's missiles)
/// it is given in place of its record's (`None` keeps the paced one), and
/// the ranges.
type Set = (&'static str, &'static str, usize, Option<i32>, [f32; 3]);
/// **Equal tons of one launcher, fired together** (`volleys_of_equal_tonnage`,
/// item 14's second draft). Ten tons of LRMs as one LRM 20, two LRM 10s and
/// five LRM 5s; the Catapult's pair of LRM 15s; six tons of SRMs as two SRM
/// 6s, three SRM 4s and six SRM 2s.
const VOLLEYS: [Set; 7] = [
    ("lrm-10t", "LRM20", 1, None, RANGES),
    ("lrm-10t", "LRM10", 2, None, RANGES),
    ("lrm-10t", "LRM5", 5, None, RANGES),
    ("lrm-14t", "LRM15", 2, None, RANGES),
    ("srm-6t", "SRM6", 2, None, SHORT),
    ("srm-6t", "SRM4", 3, None, SHORT),
    ("srm-6t", "SRM2", 6, None, SHORT),
];
/// **The ripple as a lever** (`salvos_at_another_ripple`, item 14's second
/// draft): one launcher whose missiles leave at another's spacing. The LRM
/// 20 at the LRM 15's 22 ticks (its twenty then outlast a burst, so more
/// bursts are placed), the LRM 15 and LRM 10 at the LRM 20's 11 (their
/// missiles all arrive while the first three bursts live).
const RIPPLES: [Set; 3] = [
    ("ripple", "LRM20", 1, Some(22), RANGES),
    ("ripple", "LRM15", 1, Some(11), RANGES),
    ("ripple", "LRM10", 1, Some(11), RANGES),
];
/// The target's four facings to the shot: its front, its right, its rear,
/// its left.
const FACINGS: [f32; 4] = [0.0, 90.0, 180.0, 270.0];
/// Lines in the open, and saved random states, a cell.
const LINES: usize = 2;
const SEEDS: usize = 2;
/// How far behind the shooter every bystander is held: 300 m, and 30 m more
/// for each after the first.
const BEHIND: f32 = 30_000.0;
const BEHIND_STEP: f32 = 3_000.0;
/// How far the target's ground may stand above or below the shooter's on a
/// line in the open: 5 m.
const LEVEL_UNITS: f32 = 500.0;
/// The target's armour on every face before each salvo.
const ARMOUR: f32 = 1_000.0;
/// Ticks held before the trigger: long enough for the torso's ramp and the
/// lock's dwell.
const LEAD: i32 = 450;
/// Ticks stepped after the last missile and the last burst are gone.
const SETTLE: i32 = 20;
/// The missile impact's effect.
const IMPACT_EFFECT: usize = 3;
/// What one (burst, target) pair delivers a tick: 7.5 shares of 1/256.
const SPLASH_A_TICK: f64 = 7.5 / 256.0;
/// A walking target's speed, units a tick: 14.5 m/s, 52 km/h (as
/// `missile_aim_comparison::streaks_at_a_crossing_target`'s).
const WALK: f32 = 8.0;

/// **How a target moves through a salvo**: `drift` a tick, and whether the
/// pilot leads it (aims where it will be when the missiles arrive) or holds
/// the crosshair on it.
#[derive(Debug, Clone, Copy)]
struct Motion {
    drift: Vector3,
    lead: bool,
}

fn archive() -> Vec<u8> {
    let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ is not set; point it at an archive");
    std::fs::read(&path).unwrap_or_else(|e| panic!("MERCS_PRJ {path:?} could not be read: {e}"))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Preset {
    Classic,
    /// Enhanced's column with `RULE` 100's lead off
    /// (`MERCS_MISSILE_LEAD=pursuit`): the column before the lead, the
    /// original's pursuit.
    EnhancedPursuit,
    /// Enhanced's column with `RULE` 101's per-launcher crowd off
    /// (`MERCS_SPLASH_CROWD=shared`): the column before the rule, the
    /// original's one crowd. Flown by the volleys alone.
    EnhancedShared,
    /// Enhanced's column with `RULE` 103's range pass off
    /// (`MERCS_WEAPON_PACE=rebalanced`): the column before the rule, the
    /// balance pass alone. Flown by the salvo totals alone.
    EnhancedRebalanced,
    Enhanced,
}

impl Preset {
    const ALL: [Self; 3] = [Self::Classic, Self::EnhancedPursuit, Self::Enhanced];

    fn ruleset(self) -> Ruleset {
        match self {
            Self::Classic => Ruleset::CLASSIC,
            Self::EnhancedPursuit
            | Self::EnhancedShared
            | Self::EnhancedRebalanced
            | Self::Enhanced => Ruleset::ENHANCED,
        }
    }

    /// The column's flight rules, with the lead off for
    /// [`Self::EnhancedPursuit`], the per-launcher crowd off for
    /// [`Self::EnhancedShared`] and the range pass off for
    /// [`Self::EnhancedRebalanced`], as their levers turn them off.
    fn rules(self) -> FlightRules {
        let mut rules = FlightRules::of(self.ruleset());
        if self == Self::EnhancedPursuit {
            rules.missile_lead = mercs_sim::missile_lead::MissileLead::Pursuit;
        }
        if self == Self::EnhancedShared {
            rules.splash_crowd = mercs_sim::splash_crowd::SplashCrowd::Shared;
        }
        if self == Self::EnhancedRebalanced {
            rules.weapon_pace = mercs_sim::weapons::WeaponPace::Rebalanced;
        }
        rules
    }

    fn name(self) -> &'static str {
        match self {
            Self::Classic => "classic",
            Self::EnhancedPursuit => "enhanced-pursuit",
            Self::EnhancedShared => "enhanced-shared",
            Self::EnhancedRebalanced => "enhanced-rebalanced",
            Self::Enhanced => "enhanced",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mode {
    Locked,
    Dumbfired,
}

impl Mode {
    const ALL: [Self; 2] = [Self::Locked, Self::Dumbfired];

    fn name(self) -> &'static str {
        match self {
            Self::Locked => "locked",
            Self::Dumbfired => "dumbfired",
        }
    }
}

/// **What a run of salvos did.**
#[derive(Debug, Default, Clone, Copy, PartialEq)]
struct Tally {
    salvos: u64,
    /// Salvos fired with the lock made.
    locked: u64,
    fired: u64,
    /// Impacts on the target, as the step reports them (an arrival included).
    impacts: u64,
    /// Of them, arrivals that delivered nothing (Classic's dud).
    duds: u64,
    /// Taken by the seeker's arrival, struck or not.
    arrived: u64,
    /// Into the ground, or other scenery.
    ground: u64,
    scenery: u64,
    /// Direct hits counted off the sections, by section, and from behind.
    direct: [u64; SECTION_COUNT],
    rear: u64,
    /// Points off the target: by direct hits, by splash, by section.
    direct_damage: f64,
    splash_damage: f64,
    damage_by_section: [f64; SECTION_COUNT],
    /// (burst, target) pairs the splash sweep reported, over every tick.
    splash_pairs: u64,
    /// Impact effects the spawner refused for the crowd (three of an index
    /// within 5 m), and placed.
    crowded: u64,
    spawned: u64,
    /// Over every direct impact: its distance from the target's splash
    /// centre, and how many stood within the effect's reach of it.
    burst_distance: f64,
    within_reach: u64,
    /// The splash damage that fell while missiles were still in the air,
    /// and after.
    splash_in_flight: f64,
    /// **The control on the target's velocity**: the most its velocity
    /// after a step (the one the seeker led by) stood off the harness's
    /// drift, world units a tick. The target is pinned each tick and its
    /// velocity set to the drift; its own drive moves it a little within
    /// the step.
    velocity_error: f64,
}

impl std::ops::AddAssign for Tally {
    fn add_assign(&mut self, o: Self) {
        self.salvos += o.salvos;
        self.locked += o.locked;
        self.fired += o.fired;
        self.impacts += o.impacts;
        self.duds += o.duds;
        self.arrived += o.arrived;
        self.ground += o.ground;
        self.scenery += o.scenery;
        for k in 0..SECTION_COUNT {
            self.direct[k] += o.direct[k];
            self.damage_by_section[k] += o.damage_by_section[k];
        }
        self.rear += o.rear;
        self.direct_damage += o.direct_damage;
        self.splash_damage += o.splash_damage;
        self.splash_pairs += o.splash_pairs;
        self.crowded += o.crowded;
        self.spawned += o.spawned;
        self.burst_distance += o.burst_distance;
        self.within_reach += o.within_reach;
        self.splash_in_flight += o.splash_in_flight;
        self.velocity_error = self.velocity_error.max(o.velocity_error);
    }
}

impl Tally {
    #[allow(clippy::cast_precision_loss)]
    fn line(&self) -> String {
        let salvos = self.salvos.max(1) as f64;
        let hits: u64 = self.direct.iter().sum();
        let total = self.direct_damage + self.splash_damage;
        // The most-hit section's share of the direct hits, and how many
        // sections took one: how concentrated the salvo was.
        let most = self.direct.iter().copied().max().unwrap_or(0);
        let sections = self.direct.iter().filter(|n| **n > 0).count();
        let by_section: Vec<String> = self.direct.iter().map(u64::to_string).collect();
        let damage: Vec<String> = self
            .damage_by_section
            .iter()
            .map(|d| format!("{:.1}", d / salvos))
            .collect();
        format!(
            "salvos={} locked={} fired={} impacts={} hits={hits} dud={} arrived={} ground={} scenery={} rear={} direct_a_salvo={:.2} splash_a_salvo={:.2} total_a_salvo={:.2} splash_in_flight={:.2} splash_pairs={} splash_a_pair={:.5} spawned={} crowded={} burst_m={:.2} within_reach={} top_share={:.2} sections_hit={sections} velocity_error={:.4} hits_by_section=[{}] damage_by_section=[{}]",
            self.salvos,
            self.locked,
            self.fired,
            self.impacts,
            self.duds,
            self.arrived,
            self.ground,
            self.scenery,
            self.rear,
            self.direct_damage / salvos,
            self.splash_damage / salvos,
            total / salvos,
            self.splash_in_flight / salvos,
            self.splash_pairs,
            self.splash_damage / self.splash_pairs.max(1) as f64,
            self.spawned,
            self.crowded,
            self.burst_distance / hits.max(1) as f64 / 100.0,
            self.within_reach,
            most as f64 / hits.max(1) as f64,
            self.velocity_error,
            by_section.join(","),
            damage.join(","),
        )
    }
}

fn result(case: &str, preset: Preset, mode: Mode, keys: &str, tally: &Tally) {
    println!(
        "LRM {case} {} {} {keys} {}",
        preset.name(),
        mode.name(),
        tally.line()
    );
}

fn ground(runtime: &MissionRuntime, x: f32, z: f32) -> f32 {
    runtime.support.height_below(x, z, 100_000.0)
}

fn at_ground(runtime: &MissionRuntime, x: f32, z: f32) -> Vector3 {
    Vector3 {
        x,
        y: ground(runtime, x, z),
        z,
    }
}

/// One shooting line: where the shooter stands and which way it faces.
#[derive(Debug, Clone, Copy)]
struct Line {
    from: Vector3,
    heading: f32,
}

impl Line {
    fn point(&self, runtime: &MissionRuntime, d: f32) -> Vector3 {
        let h = self.heading.to_radians();
        at_ground(
            runtime,
            self.from.x + h.sin() * d,
            self.from.z + h.cos() * d,
        )
    }
}

/// Each section's front, rear and structure.
fn sections(mech: &MechState) -> [f64; SECTION_COUNT] {
    let mut out = [0.0; SECTION_COUNT];
    for (k, s) in mech.sections.iter().enumerate() {
        out[k] = f64::from(s.front_armor) + f64::from(s.rear_armor) + f64::from(s.internal);
    }
    out
}

fn set_armour(mech: &mut MechState) {
    for section in &mut mech.sections {
        section.front_armor = ARMOUR;
        section.rear_armor = ARMOUR;
    }
}

/// **The mission, as the client assembles it**, with `stand_in` (the
/// configuration and chassis) put in AI actor `target_ai`'s place before
/// `configure` measures anyone.
struct Range {
    preset: Preset,
    runtime: MissionRuntime,
    target: TargetHandle,
    target_ai: usize,
    others: Vec<TargetHandle>,
    seeds: Vec<ClassicRandom>,
    /// **Where a standing target is aimed at**: the height over its feet
    /// (`None`, its body origin) and how far short of it along the line,
    /// in units.
    aim_rise: Option<f32>,
    aim_short: f32,
    /// **Every launcher at once**: the salvo opens with the alpha strike
    /// (`fire_all`, every ready slot in one tick) rather than the trigger
    /// on the one slot named, so identical launchers' missiles leave
    /// together and their bursts meet the crowd rule together.
    volley: bool,
}

impl Range {
    fn new(bytes: &[u8], preset: Preset, stand_in: Option<(&str, &str, usize)>) -> Self {
        Self::with_launchers(bytes, preset, stand_in, &LAUNCHERS)
    }

    /// [`Self::new`] with the player armed with `launchers` (catalog name,
    /// section), slot by slot in their order.
    fn with_launchers(
        bytes: &[u8],
        preset: Preset,
        stand_in: Option<(&str, &str, usize)>,
        launchers: &[(&str, u8)],
    ) -> Self {
        let rules = preset.rules();
        let repairs = mercs_session::world_repair::options(&rules);
        let arguments = vec![SCENE.to_owned()];
        let assembly::Started {
            mut runtime,
            mut report,
            world,
            scene,
            closure,
            ..
        } = assembly::start(bytes, &arguments, None, &rules, repairs, &mut ())
            .expect("the scene assembles");
        if let Some((configuration, chassis, k)) = stand_in {
            let mut mech = mercs_assets::mission_runtime::mech_from_pair(
                bytes,
                chassis,
                configuration,
                &assembly::catalog,
                rules.durability,
            )
            .unwrap_or_else(|| panic!("{configuration} on {chassis} decodes"));
            let old = &runtime.ai[k].mech;
            mech.position = old.position;
            mech.heading_degrees = old.heading_degrees;
            mech.power = old.power;
            runtime.ai[k].mech = mech;
            let index = runtime.ai[k].actor_index;
            report.actor_chassis[index] = chassis.to_owned();
        }
        let effects = assembly::bind_effects(bytes, &closure, &world);
        let _ = assembly::configure(
            bytes,
            &mut runtime,
            &mut report,
            &closure,
            &scene,
            &None,
            &rules,
            &effects,
        );
        let _ = assembly::install_world(&world, &mut runtime, &report, &closure, &scene, &rules);
        let _ = assembly::install_roof_tiers(&scene, &world, &mut runtime, &rules);
        assembly::review_levers(&mut runtime);

        // **The launchers**, from their records, so each is paced as the
        // column paces it, with a bin that never runs dry.
        let mounts: Vec<WeaponMount> = launchers
            .iter()
            .map(|(name, location)| {
                let index = mercs_sim::weapon_catalog::index_of(name).expect("a record");
                WeaponMount {
                    catalog_index: Some(index),
                    location: Some(*location),
                    original_location: Some(*location),
                    ..WeaponMount::ungrouped(
                        mercs_sim::weapon_catalog::class(index).expect("its class"),
                    )
                }
            })
            .collect();
        let player = &mut runtime.pilots[0].mech;
        player.spec.weapons = mounts.clone();
        player.slots = mounts.iter().map(|m| WeaponSlot::new(*m)).collect();
        player.ammunition = mounts
            .iter()
            .filter_map(|m| m.catalog_index)
            .map(|class_index| mercs_sim::ammunition::Bin {
                class_index,
                rounds: mercs_sim::ammunition::UNLIMITED,
            })
            .collect();
        runtime.set_weapon_pace(rules.weapon_pace);
        for actor in &mut runtime.ai {
            actor.mech.slots.clear();
        }
        println!(
            "{preset:?}: the player flies {} ({} t); missiles {:?}, let-go {:?}, lead {:?}, splash crowd {:?}, pace {:?}, splash bypass {}, effect {IMPACT_EFFECT}: {} slots, reach {:.0}",
            report.player_chassis,
            runtime.pilots[0].mech.spec.tonnage,
            runtime.missile_aim,
            runtime.missile_let_go,
            runtime.missile_lead,
            runtime.splash_crowd,
            runtime.weapon_pace,
            runtime.match_options.splash,
            runtime.effects.bound_slots(IMPACT_EFFECT),
            runtime.effects.reach_of(IMPACT_EFFECT),
        );
        for (slot, mount) in runtime.pilots[0].mech.slots.iter().enumerate() {
            let c = &mount.mount.class;
            println!(
                "  slot {slot}: {} missiles of {} a cycle, cadence {}, recycle {}, speed {}, life {}, guided {}",
                c.projectiles_per_cycle,
                c.damage_per_projectile,
                c.cadence_ticks,
                c.recycle_ticks,
                c.projectile_speed,
                c.lifetime_ticks,
                c.guided
            );
        }

        // The first hostile the player holds, as the mission finds it, unless
        // the caller names the actor.
        let mut target = stand_in
            .map(|(_, _, k)| runtime.actor_handles[runtime.ai[k].actor_index].expect("a handle"));
        for _ in 0..20_000 {
            if target.is_some() {
                break;
            }
            target = runtime.target_nearest_enemy(0);
            if target.is_none() {
                runtime.step(&MechInput::default());
            }
        }
        let target = target.expect("a hostile");
        runtime.pilots[0].restriction_bypass = true;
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
        let mut seeds = vec![runtime.random.clone()];
        let mut stream = runtime.random.clone();
        while seeds.len() < SEEDS {
            for _ in 0..1_000 {
                stream.modulo(100);
            }
            seeds.push(stream.clone());
        }
        let handle = |runtime: &MissionRuntime, k: usize| {
            runtime.actor_handles[runtime.ai[k].actor_index].expect("a handle")
        };
        let others = (0..runtime.ai.len())
            .filter(|k| *k != target_ai)
            .map(|k| handle(&runtime, k))
            .collect();
        let mech = &runtime.ai[target_ai].mech;
        let index = runtime.ai[target_ai].actor_index;
        println!(
            "{preset:?}: target AI {target_ai} on {}, {} t, collision radius {:.0}, body origin {:.0} over the feet, splash centre {:?}",
            report.actor_chassis[index],
            mech.spec.tonnage,
            mech.spec.collision_radius,
            mech.classic_origin().y - mech.position.y,
            runtime.splash_centre,
        );
        runtime.pilots[0].lock = Some(target);
        Self {
            preset,
            runtime,
            target,
            target_ai,
            others,
            seeds,
            aim_rise: None,
            aim_short: 0.0,
            volley: false,
        }
    }

    fn place_player(&mut self, at: Vector3, heading: f32) {
        let player = self.runtime.actor_handles
            [self.runtime.pilots[0].actor_index.expect("player")]
        .expect("the player's handle");
        self.runtime.place_actor(player, at);
        self.runtime.pilots[0].mech.heading_degrees = heading;
    }

    fn clear_the_field(&mut self, from: Vector3, away_degrees: f32) {
        let h = away_degrees.to_radians();
        for (k, handle) in self.others.clone().into_iter().enumerate() {
            #[allow(clippy::cast_precision_loss)]
            let back = BEHIND + BEHIND_STEP * k as f32;
            let at = at_ground(
                &self.runtime,
                from.x + h.sin() * back,
                from.z + h.cos() * back,
            );
            self.runtime.place_actor(handle, at);
        }
    }

    /// **The target pinned at `at`, facing `heading`, moving `velocity`** a
    /// tick (zero standing): its velocity is what `RULE` 100's lead reads,
    /// so it is the harness's drift, not its drive's.
    fn pin_target(&mut self, at: Vector3, heading: f32, velocity: Vector3) {
        let k = self.target_ai;
        self.runtime.place_actor(self.target, at);
        self.runtime.ai[k].mech.heading_degrees = heading;
        let mech = &mut self.runtime.ai[k].mech;
        mech.motion_x.velocity = velocity.x;
        mech.motion_y.velocity = velocity.y;
        mech.motion_z.velocity = velocity.z;
        let index = self.runtime.ai[k].actor_index;
        if let Some(placement) = self.runtime.actors.get_mut(index) {
            placement.heading_degrees = heading;
        }
    }

    /// **Lines in the open**, level, as `missile_aim_comparison` finds them:
    /// from the spawn and two rings round it, a heading whose sight line to
    /// the target is clear at every range and whose ground stands within 5 m
    /// of the shooter's; one a spot.
    fn open_lines(&mut self) -> Vec<Line> {
        self.open_lines_at(&RANGES)
    }

    /// [`Self::open_lines`], clear at each of `ranges`.
    fn open_lines_at(&mut self, ranges: &[f32]) -> Vec<Line> {
        let spawn = self.runtime.pilots[0].mech.position;
        let mut origins = vec![spawn];
        for ring in [40_000.0_f32, 80_000.0] {
            for k in 0..8 {
                #[allow(clippy::cast_precision_loss)]
                let a = (45.0 * k as f32).to_radians();
                origins.push(Vector3 {
                    x: spawn.x + ring * a.sin(),
                    y: 0.0,
                    z: spawn.z + ring * a.cos(),
                });
            }
        }
        let mut found = Vec::new();
        for origin in origins {
            let from = at_ground(&self.runtime, origin.x, origin.z);
            for turn in 0..24 {
                #[allow(clippy::cast_precision_loss)]
                let heading = 15.0 * turn as f32;
                self.place_player(from, heading);
                let aim = self.runtime.pilots[0].mech.aim_direction();
                let line = Line {
                    from,
                    heading: aim.x.atan2(aim.z).to_degrees(),
                };
                let mut clear = true;
                let mut steepest = 0.0_f32;
                for &d in ranges {
                    let at = line.point(&self.runtime, d);
                    self.runtime.place_actor(self.target, at);
                    steepest = steepest.max((at.y - from.y).abs());
                    clear &= self.runtime.lock_sight_blocked(0, self.target).is_none();
                    if !clear {
                        break;
                    }
                }
                if clear && steepest < LEVEL_UNITS {
                    found.push(line);
                    if found.len() >= LINES {
                        return found;
                    }
                    break;
                }
            }
        }
        found
    }

    fn rearm(&mut self) {
        let weapons = self.runtime.pilots[0].mech.spec.weapons.clone();
        self.runtime.pilots[0].mech.slots = weapons.iter().map(|m| WeaponSlot::new(*m)).collect();
        self.runtime.pilots[0].mech.heat.current = 0.0;
        self.runtime.pilots[0].mech.heat.input = 0.0;
        set_armour(&mut self.runtime.ai[self.target_ai].mech);
    }

    /// **The torso tilt that points the aim at the target's body origin**
    /// (or [`Self::aim_rise`] over its feet, [`Self::aim_short`] short of
    /// it), in the controller's units (half of it is the aim's pitch).
    fn tilt_onto(&self, at: Vector3) -> f32 {
        let (origin, _, _) = self.runtime.presentation_aim_ray();
        let target = &self.runtime.ai[self.target_ai].mech;
        let rise = self
            .aim_rise
            .unwrap_or(target.classic_origin().y - target.position.y);
        let to = Vector3 {
            x: at.x,
            y: at.y + rise,
            z: at.z,
        };
        let flat = ((to.x - origin.x).hypot(to.z - origin.z) - self.aim_short).max(1.0);
        (2.0 * (to.y - origin.y).atan2(flat).to_degrees()).clamp(-90.0, 90.0)
    }

    /// **Where the pilot holds the crosshair** on a target whose feet are at
    /// `at`: its body origin, and with `lead` that point moved on by
    /// `drift` for the shot's flight from the aim's origin at `speed` units
    /// a tick. The heading of the legs and the torso tilt that point the aim
    /// there.
    fn aim_at(&self, at: Vector3, drift: Vector3, lead: bool, speed: f32) -> (f32, f32) {
        let (origin, _, _) = self.runtime.presentation_aim_ray();
        let target = &self.runtime.ai[self.target_ai].mech;
        let rise = target.classic_origin().y - target.position.y;
        let mut to = Vector3 {
            x: at.x,
            y: at.y + rise,
            z: at.z,
        };
        if lead {
            let d = (to.x - origin.x).hypot(to.z - origin.z);
            let ticks = d / speed;
            to.x += drift.x * ticks;
            to.z += drift.z * ticks;
        }
        let player = self.runtime.pilots[0].mech.position;
        let heading = (to.x - player.x).atan2(to.z - player.z).to_degrees();
        let flat = (to.x - origin.x).hypot(to.z - origin.z).max(1.0);
        let tilt = (2.0 * (to.y - origin.y).atan2(flat).to_degrees()).clamp(-90.0, 90.0);
        (heading, tilt)
    }

    /// **One salvo** from slot `slot` at the target pinned at `at` facing
    /// `facing`, the player at `line`, every missile and burst followed to
    /// its end; from saved stream `seed`. Standing (`motion` `None`) the
    /// aim is fixed on the target's body origin from before the trigger;
    /// moving, the target walks `drift` a tick through `at` at the trigger,
    /// and the pilot turns the aim onto it (or its lead point) every tick.
    #[allow(clippy::too_many_lines, clippy::too_many_arguments)]
    fn salvo(
        &mut self,
        line: Line,
        at: Vector3,
        facing: f32,
        slot: usize,
        mode: Mode,
        seed: usize,
        motion: Option<Motion>,
    ) -> Tally {
        self.rearm();
        // The slot's shot: its speed for a pilot's lead (an LRM's 100 units
        // a tick), its point a projectile for the direct hits (an LRM's 1),
        // and the effect its impact spawns (a missile's 3, a PPC's 6).
        let class = self.runtime.pilots[0].mech.slots[slot].mount.class;
        let speed = class.projectile_speed;
        let point = f64::from(class.damage_per_projectile);
        let effect = usize::try_from(class.impact_effect).unwrap_or(IMPACT_EFFECT);
        self.place_player(line.from, line.heading);
        let drift = motion.map_or(Vector3::default(), |m| m.drift);
        self.pin_target(at, facing, drift);
        let tilt = self.tilt_onto(at);
        let away = line.heading + 180.0;
        let mut hold = MechInput {
            selected_weapon: Some(slot),
            torso_tilt: tilt,
            ..MechInput::default()
        };
        let dumb = mode == Mode::Dumbfired;
        self.runtime.pilots[0].lock = Some(self.target);
        self.runtime.pilots[0].lock_told = dumb;
        self.runtime.pilots[0].missile_lock = TargetLock::default();
        #[allow(clippy::cast_precision_loss)]
        let back = LEAD as f32;
        let mut pinned = match motion {
            Some(_) => at_ground(&self.runtime, at.x - drift.x * back, at.z - drift.z * back),
            None => at,
        };
        let mut heading = line.heading;
        // A moving target: walked on a tick, and the aim turned onto it.
        let walk =
            |range: &mut Self, pinned: &mut Vector3, heading: &mut f32, hold: &mut MechInput| {
                if let Some(m) = motion {
                    *pinned = at_ground(&range.runtime, pinned.x + drift.x, pinned.z + drift.z);
                    let (h, t) = range.aim_at(*pinned, drift, m.lead, speed);
                    *heading = h;
                    hold.torso_tilt = t;
                }
            };
        for _ in 0..LEAD {
            walk(self, &mut pinned, &mut heading, &mut hold);
            self.clear_the_field(line.from, away);
            self.pin_target(pinned, facing, drift);
            self.runtime.pilots[0].mech.heading_degrees = heading;
            self.runtime.step(&hold);
        }
        self.runtime.random = self.seeds[seed % self.seeds.len()].clone();
        let source = self.runtime.player_shot_source();
        let target_id = u32::from(self.target.0);
        let reach = self.runtime.effects.reach_of(effect);
        let mut tally = Tally {
            salvos: 1,
            locked: u64::from(self.runtime.pilots[0].missile_lock.locked),
            ..Tally::default()
        };
        let mut quiet = 0;
        let mut launched = false;
        for tick in 0..6_000 {
            if tick > 0 {
                walk(self, &mut pinned, &mut heading, &mut hold);
            }
            self.clear_the_field(line.from, away);
            self.pin_target(pinned, facing, drift);
            self.runtime.pilots[0].mech.heading_degrees = heading;
            let before = sections(&self.runtime.ai[self.target_ai].mech);
            let report = self.runtime.step(&MechInput {
                fire: tick == 0 && !self.volley,
                fire_all: tick == 0 && self.volley,
                ..hold
            });
            let mech = &self.runtime.ai[self.target_ai].mech;
            let after = sections(mech);
            let off = (mech.motion_x.velocity - drift.x)
                .hypot(mech.motion_y.velocity - drift.y)
                .hypot(mech.motion_z.velocity - drift.z);
            tally.velocity_error = tally.velocity_error.max(f64::from(off));
            let centre = self.runtime.splash_centre.of(mech);
            tally.fired += report.fired;
            tally.duds += report.missile_arrival_duds;
            tally.arrived += report.missile_arrivals;
            tally.ground += report.ground_impacts;
            tally.scenery += report.scenery_impacts;
            tally.rear += report.rear_hits;
            tally.crowded += report.effects_crowded;
            tally.spawned += report.effects_spawned;
            tally.splash_pairs += report.splash_hits;
            let mut on_target = 0;
            for impact in &self.runtime.step_impacts {
                if impact.target != target_id || impact.source != source {
                    continue;
                }
                on_target += 1;
                let d = Vector3 {
                    x: impact.position.x - centre.x,
                    y: impact.position.y - centre.y,
                    z: impact.position.z - centre.z,
                };
                let distance = (d.x * d.x + d.y * d.y + d.z * d.z).sqrt();
                tally.burst_distance += f64::from(distance);
                tally.within_reach += u64::from(distance < reach + mech.spec.collision_radius);
            }
            tally.impacts += on_target;
            let mut direct_tick = 0.0;
            let mut splash_tick = 0.0;
            for k in 0..SECTION_COUNT {
                let lost = before[k] - after[k];
                // Whole shots of the slot's point, rounded: a tick's splash
                // on one section is a few hundredths at most.
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                let hits = (lost / point).round().max(0.0) as u64;
                tally.direct[k] += hits;
                #[allow(clippy::cast_precision_loss)]
                let direct = hits as f64 * point;
                direct_tick += direct;
                splash_tick += lost - direct;
                tally.damage_by_section[k] += lost;
            }
            tally.direct_damage += direct_tick;
            tally.splash_damage += splash_tick;
            let live = self
                .runtime
                .projectiles
                .live_entries()
                .filter(|(_, shot)| shot.source == source)
                .count();
            launched |= live > 0;
            if live > 0 {
                tally.splash_in_flight += splash_tick;
            }
            // A drawn burst, or under `RULE` 101 a launcher's splash whose
            // card was refused.
            let bursting = self
                .runtime
                .effects
                .live()
                .any(|e| e.index == effect && e.owner == Some(source))
                || self
                    .runtime
                    .effects
                    .launched()
                    .any(|s| s.index == effect && s.owner == Some(source));
            if launched && live == 0 && !bursting {
                quiet += 1;
                if quiet > SETTLE {
                    break;
                }
            }
        }
        assert!(tally.fired > 0, "the launcher fired nothing: slot {slot}");
        let hits: u64 = tally.direct.iter().sum();
        // The controls: the sections' whole points are the step's impacts
        // (less the duds), and the rest is the sweep's pairs at 7.5/256.
        if hits != tally.impacts - tally.duds
            || (tally.splash_damage - tally.splash_pairs as f64 * SPLASH_A_TICK).abs() > 0.05
        {
            println!(
                "LRM control-miss {} {} hits={hits} impacts={} duds={} splash={:.3} pairs={} expected={:.3}",
                self.preset.name(),
                mode.name(),
                tally.impacts,
                tally.duds,
                tally.splash_damage,
                tally.splash_pairs,
                tally.splash_pairs as f64 * SPLASH_A_TICK
            );
        }
        tally
    }
}

/// **Locked against dumbfired**, an LRM 20 and an LRM 10, at four target
/// weights, three ranges and four facings, under each preset's column.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn locked_lrms_against_dumbfired_by_weight_range_and_facing() {
    let bytes = archive();
    for preset in Preset::ALL {
        // The mission's own target, found once, and the lines to it.
        let mut first = Range::new(&bytes, preset, None);
        let lines = first.open_lines();
        let k = first.target_ai;
        println!("{preset:?}: {} open lines: {lines:?}", lines.len());
        assert!(!lines.is_empty(), "a line in the open");
        drop(first);
        let mut by_mode: BTreeMap<(usize, &str), Tally> = BTreeMap::new();
        for (weight, configuration, chassis) in WEIGHTS {
            let mut range = Range::new(&bytes, preset, Some((configuration, chassis, k)));
            for (slot, (weapon, _)) in LAUNCHERS.iter().enumerate() {
                for d in RANGES {
                    for mode in Mode::ALL {
                        let mut by_range = Tally::default();
                        for facing in FACINGS {
                            let mut cell = Tally::default();
                            for line in &lines {
                                let at = line.point(&range.runtime, d);
                                let heading = (line.heading + 180.0 + facing).rem_euclid(360.0);
                                for seed in 0..SEEDS {
                                    cell += range.salvo(*line, at, heading, slot, mode, seed, None);
                                }
                            }
                            #[allow(clippy::cast_possible_truncation)]
                            let keys = format!(
                                "weapon={weapon} weight={weight} range={} facing={facing:.0}",
                                (d / 100.0) as i32
                            );
                            result("facing", preset, mode, &keys, &cell);
                            by_range += cell;
                        }
                        #[allow(clippy::cast_possible_truncation)]
                        let keys = format!(
                            "weapon={weapon} weight={weight} range={}",
                            (d / 100.0) as i32
                        );
                        result("range", preset, mode, &keys, &by_range);
                        *by_mode.entry((slot, mode.name())).or_default() += by_range;
                    }
                }
            }
        }
        for ((slot, mode), tally) in &by_mode {
            let mode = if *mode == "locked" {
                Mode::Locked
            } else {
                Mode::Dumbfired
            };
            let keys = format!("weapon={}", LAUNCHERS[*slot].0);
            result("all", preset, mode, &keys, tally);
        }
    }
}

/// **Locked against dumbfired at a walking target**: the same launchers and
/// ranges, a light and a heavy target walking at 14.5 m/s through the
/// range's point at the trigger, closing on the shooter, opening from him
/// or crossing his line, facing its way. Locked, the pilot holds the
/// crosshair on it (as the lock's cone asks); dumbfired, on it or on its
/// lead point.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn locked_lrms_against_dumbfired_at_a_walking_target() {
    let bytes = archive();
    for preset in Preset::ALL {
        let mut first = Range::new(&bytes, preset, None);
        let lines = first.open_lines();
        let k = first.target_ai;
        println!("{preset:?}: {} open lines: {lines:?}", lines.len());
        assert!(!lines.is_empty(), "a line in the open");
        drop(first);
        let mut by_case: BTreeMap<(usize, &str, &str, &str), (Mode, Tally)> = BTreeMap::new();
        for (weight, configuration, chassis) in [WEIGHTS[0], WEIGHTS[2]] {
            let mut range = Range::new(&bytes, preset, Some((configuration, chassis, k)));
            for (slot, (weapon, _)) in LAUNCHERS.iter().enumerate() {
                for d in RANGES {
                    for (walk, turn) in
                        [("closing", 180.0_f32), ("opening", 0.0), ("crossing", 90.0)]
                    {
                        for (mode, lead, aim) in [
                            (Mode::Locked, false, "on"),
                            (Mode::Dumbfired, false, "on"),
                            (Mode::Dumbfired, true, "led"),
                        ] {
                            let mut cell = Tally::default();
                            for line in &lines {
                                let at = line.point(&range.runtime, d);
                                let heading = (line.heading + turn).rem_euclid(360.0);
                                let h = heading.to_radians();
                                let motion = Motion {
                                    drift: Vector3 {
                                        x: h.sin() * WALK,
                                        y: 0.0,
                                        z: h.cos() * WALK,
                                    },
                                    lead,
                                };
                                cell +=
                                    range.salvo(*line, at, heading, slot, mode, 0, Some(motion));
                            }
                            #[allow(clippy::cast_possible_truncation)]
                            let keys = format!(
                                "weapon={weapon} weight={weight} range={} walk={walk} aim={aim}",
                                (d / 100.0) as i32
                            );
                            result("walking", preset, mode, &keys, &cell);
                            by_case
                                .entry((slot, walk, mode.name(), aim))
                                .or_insert((mode, Tally::default()))
                                .1 += cell;
                        }
                    }
                }
            }
        }
        for ((slot, walk, _, aim), (mode, tally)) in &by_case {
            let keys = format!("weapon={} walk={walk} aim={aim}", LAUNCHERS[*slot].0);
            result("walking-all", preset, *mode, &keys, tally);
        }
    }
}

/// **Dumbfired at points on and short of a standing target**: the
/// crosshair on its body origin (run 1's), on its feet, and on the ground
/// 5 and 10 m short of it, against the locked salvo (whose seeker steers
/// wherever the crosshair is). Where a dumbfired salvo bursts decides how
/// many of its bursts the spawner places (three of an effect within 5 m)
/// and how many of them reach the target.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn dumbfired_lrms_by_aim_point() {
    let bytes = archive();
    for preset in Preset::ALL {
        let mut first = Range::new(&bytes, preset, None);
        let lines = first.open_lines();
        let k = first.target_ai;
        println!("{preset:?}: {} open lines: {lines:?}", lines.len());
        assert!(!lines.is_empty(), "a line in the open");
        drop(first);
        let mut by_case: BTreeMap<(usize, &str, &str), (Mode, Tally)> = BTreeMap::new();
        for (weight, configuration, chassis) in WEIGHTS {
            let mut range = Range::new(&bytes, preset, Some((configuration, chassis, k)));
            for (slot, (weapon, _)) in LAUNCHERS.iter().enumerate() {
                for d in RANGES {
                    for (mode, aim, rise, short) in [
                        (Mode::Locked, "body", None, 0.0),
                        (Mode::Dumbfired, "body", None, 0.0),
                        (Mode::Dumbfired, "feet", Some(0.0), 0.0),
                        (Mode::Dumbfired, "short5", Some(0.0), 500.0),
                        (Mode::Dumbfired, "short10", Some(0.0), 1_000.0),
                    ] {
                        range.aim_rise = rise;
                        range.aim_short = short;
                        let mut cell = Tally::default();
                        for facing in [0.0_f32, 90.0] {
                            for line in &lines {
                                let at = line.point(&range.runtime, d);
                                let heading = (line.heading + 180.0 + facing).rem_euclid(360.0);
                                cell += range.salvo(*line, at, heading, slot, mode, 0, None);
                            }
                        }
                        #[allow(clippy::cast_possible_truncation)]
                        let keys = format!(
                            "weapon={weapon} weight={weight} range={} aim={aim}",
                            (d / 100.0) as i32
                        );
                        result("aim", preset, mode, &keys, &cell);
                        by_case
                            .entry((slot, mode.name(), aim))
                            .or_insert((mode, Tally::default()))
                            .1 += cell;
                    }
                }
            }
            range.aim_rise = None;
            range.aim_short = 0.0;
        }
        for ((slot, _, aim), (mode, tally)) in &by_case {
            let keys = format!("weapon={} aim={aim}", LAUNCHERS[*slot].0);
            result("aim-all", preset, *mode, &keys, tally);
        }
    }
}

/// **Locked against led dumbfire by the target's course and speed**: a
/// light and a heavy target walking through the range's point at the
/// trigger at 3.6 to 21.7 m/s, on a course from straight at the shooter
/// (0 degrees) to square across his line (90). Where the locked salvo
/// stops landing is the seeker's pursuit: the original's pull, the unit
/// vector to the target less the unit vector along the flight
/// (`mercs_sim::projectiles::seek`), at most a unit a tick of turn on a
/// 100-unit-a-tick missile.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn locked_lrms_by_crossing_angle_and_speed() {
    let bytes = archive();
    for preset in Preset::ALL {
        let mut first = Range::new(&bytes, preset, None);
        let lines = first.open_lines();
        let k = first.target_ai;
        println!("{preset:?}: {} open lines: {lines:?}", lines.len());
        assert!(!lines.is_empty(), "a line in the open");
        drop(first);
        for (weight, configuration, chassis) in [WEIGHTS[0], WEIGHTS[2]] {
            let mut range = Range::new(&bytes, preset, Some((configuration, chassis, k)));
            for (slot, (weapon, _)) in LAUNCHERS.iter().enumerate() {
                for d in RANGES {
                    for angle in [0.0_f32, 30.0, 45.0, 60.0, 90.0] {
                        for speed in [2.0_f32, 4.0, 8.0, 12.0] {
                            for (mode, lead, aim) in
                                [(Mode::Locked, false, "on"), (Mode::Dumbfired, true, "led")]
                            {
                                let mut cell = Tally::default();
                                for line in &lines {
                                    let at = line.point(&range.runtime, d);
                                    let heading = (line.heading + 180.0 - angle).rem_euclid(360.0);
                                    let h = heading.to_radians();
                                    let motion = Motion {
                                        drift: Vector3 {
                                            x: h.sin() * speed,
                                            y: 0.0,
                                            z: h.cos() * speed,
                                        },
                                        lead,
                                    };
                                    cell += range.salvo(
                                        *line,
                                        at,
                                        heading,
                                        slot,
                                        mode,
                                        0,
                                        Some(motion),
                                    );
                                }
                                #[allow(clippy::cast_possible_truncation)]
                                let keys = format!(
                                    "weapon={weapon} weight={weight} range={} angle={angle:.0} speed_ms={:.1} aim={aim}",
                                    (d / 100.0) as i32,
                                    speed * 181.0 / 100.0
                                );
                                result("course", preset, mode, &keys, &cell);
                            }
                        }
                    }
                }
            }
        }
    }
}

/// **Every launcher's salvo, its splash included** (item 14's yardstick,
/// `docs/BALANCE_PROPOSAL_RANGE.md`): each of [`SALVOS`] at its three
/// ranges, the four target weights and facings, both lines and saved
/// random states, on a standing target under Classic's column and
/// Enhanced's; then, under Enhanced's alone, a light and a heavy target
/// walking at 14.5 m/s closing, opening and crossing, a guided launcher
/// locked with the crosshair on the target (`RULE` 100's lead steers it),
/// an unguided one led by the pilot at its own shot's speed. A shot that
/// lands does its point a projectile; the rest is its impact's splash (a
/// missile's effect 3, a PPC's 6, both 7.5/256 a tick), capped by the
/// spawner's three of an effect within 5 m. Lines `LRM salvo`, `LRM
/// salvo-walking` and their totals `salvo-all`, `salvo-walking-all`.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn salvo_totals_by_launcher() {
    let bytes = archive();
    // Left and right torso by turns.
    let mounts: Vec<(&str, u8)> = SALVOS
        .iter()
        .enumerate()
        .map(|(k, (name, _))| (*name, if k % 2 == 0 { 1 } else { 3 }))
        .collect();
    let mut every_range: Vec<f32> = SALVOS.iter().flat_map(|(_, r)| *r).collect();
    every_range.sort_by(f32::total_cmp);
    every_range.dedup();
    for preset in [
        Preset::Classic,
        Preset::EnhancedRebalanced,
        Preset::Enhanced,
    ] {
        let mut first = Range::with_launchers(&bytes, preset, None, &mounts);
        let lines = first.open_lines_at(&every_range);
        let k = first.target_ai;
        println!("{preset:?}: {} open lines: {lines:?}", lines.len());
        assert!(!lines.is_empty(), "a line in the open");
        drop(first);
        let mut standing: BTreeMap<usize, Tally> = BTreeMap::new();
        let mut walking: BTreeMap<(usize, &str), Tally> = BTreeMap::new();
        for (weight, configuration, chassis) in WEIGHTS {
            let mut range =
                Range::with_launchers(&bytes, preset, Some((configuration, chassis, k)), &mounts);
            for (slot, (weapon, ranges)) in SALVOS.iter().enumerate() {
                let guided = range.runtime.pilots[0].mech.slots[slot].mount.class.guided;
                let aim = if guided { "on" } else { "led" };
                for d in *ranges {
                    let mut by_range = Tally::default();
                    for facing in FACINGS {
                        for line in &lines {
                            let at = line.point(&range.runtime, d);
                            let heading = (line.heading + 180.0 + facing).rem_euclid(360.0);
                            for seed in 0..SEEDS {
                                by_range +=
                                    range.salvo(*line, at, heading, slot, Mode::Locked, seed, None);
                            }
                        }
                    }
                    #[allow(clippy::cast_possible_truncation)]
                    let keys = format!(
                        "weapon={weapon} weight={weight} range={}",
                        (d / 100.0) as i32
                    );
                    result("salvo", preset, Mode::Locked, &keys, &by_range);
                    *standing.entry(slot).or_default() += by_range;
                    if preset == Preset::Classic || !matches!(weight, "light" | "heavy") {
                        continue;
                    }
                    for (walk, turn) in
                        [("closing", 180.0_f32), ("opening", 0.0), ("crossing", 90.0)]
                    {
                        let mut cell = Tally::default();
                        for line in &lines {
                            let at = line.point(&range.runtime, d);
                            let heading = (line.heading + turn).rem_euclid(360.0);
                            let h = heading.to_radians();
                            let motion = Motion {
                                drift: Vector3 {
                                    x: h.sin() * WALK,
                                    y: 0.0,
                                    z: h.cos() * WALK,
                                },
                                lead: !guided,
                            };
                            cell += range.salvo(
                                *line,
                                at,
                                heading,
                                slot,
                                Mode::Locked,
                                0,
                                Some(motion),
                            );
                        }
                        #[allow(clippy::cast_possible_truncation)]
                        let keys = format!(
                            "weapon={weapon} weight={weight} range={} walk={walk} aim={aim}",
                            (d / 100.0) as i32
                        );
                        result("salvo-walking", preset, Mode::Locked, &keys, &cell);
                        *walking.entry((slot, walk)).or_default() += cell;
                    }
                }
            }
        }
        for (slot, tally) in &standing {
            let keys = format!("weapon={}", SALVOS[*slot].0);
            result("salvo-all", preset, Mode::Locked, &keys, tally);
        }
        for ((slot, walk), tally) in &walking {
            let keys = format!("weapon={} walk={walk}", SALVOS[*slot].0);
            result("salvo-walking-all", preset, Mode::Locked, &keys, tally);
        }
    }
}

/// **Equal tons of one launcher, fired together** ([`VOLLEYS`]): standing
/// (four weights, four facings, the lines, two saved random states) and
/// walking (a Jenner and a Timber Wolf at 14.5 m/s closing, opening and
/// crossing), as `salvo_totals_by_launcher` flies one launcher. The player
/// mounts the set alone, in the left and right torso by turns, and opens
/// every launcher in one tick with the alpha strike. A row's figures are a
/// volley's (the whole set's), so the LRM 20's row is its single salvo
/// again, the control against `salvo_totals_by_launcher`.
///
/// **Before and after `RULE` 101**: the volleys under `enhanced-shared` (the
/// original's one crowd) and Enhanced (each launcher's own); and under
/// Enhanced each launcher of a set alone (`volley-alone`, keyed by its
/// slot), from the same mounts, ranges, courses and random states, so each
/// volley is set against the sum of its launchers.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn volleys_of_equal_tonnage() {
    fly_sets(&VOLLEYS, "volley", Preset::EnhancedShared, false);
    fly_sets(&VOLLEYS, "volley", Preset::Enhanced, true);
}

/// **The ripple as a lever** ([`RIPPLES`]): one launcher at another's
/// spacing, flown as [`volleys_of_equal_tonnage`] flies a set. The recycle
/// takes the difference, so the cycle (first missile to first missile)
/// stays the paced one.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn salvos_at_another_ripple() {
    fly_sets(&RIPPLES, "ripple", Preset::Enhanced, false);
}

/// Every set of `sets` under `preset`'s column, its results under `case`:
/// each set's volley, and with `alone` each of its launchers fired alone
/// (`<case>-alone`, keyed `launcher=<slot>`) where it has more than one.
#[allow(clippy::too_many_lines)]
fn fly_sets(sets: &[Set], case: &str, preset: Preset, alone: bool) {
    let bytes = archive();
    let mut every_range: Vec<f32> = sets.iter().flat_map(|v| v.4).collect();
    every_range.sort_by(f32::total_cmp);
    every_range.dedup();
    let one: Vec<(&str, u8)> = vec![("LRM20", 1)];
    let mut first = Range::with_launchers(&bytes, preset, None, &one);
    let lines = first.open_lines_at(&every_range);
    let k = first.target_ai;
    println!("{preset:?}: {} open lines: {lines:?}", lines.len());
    assert!(!lines.is_empty(), "a line in the open");
    drop(first);
    // A set's volley (`None`, every launcher by the alpha strike), or one
    // of its launchers alone (its slot).
    let label = |shot: Option<usize>| match shot {
        None => case.to_owned(),
        Some(_) => format!("{case}-alone"),
    };
    let keyed =
        |shot: Option<usize>| shot.map_or(String::new(), |slot| format!(" launcher={slot}"));
    let mut standing: BTreeMap<(usize, Option<usize>), Tally> = BTreeMap::new();
    let mut walking: BTreeMap<(usize, Option<usize>, &str), Tally> = BTreeMap::new();
    for (v, (set, weapon, count, ripple, ranges)) in sets.iter().enumerate() {
        let mounts: Vec<(&str, u8)> = (0..*count)
            .map(|n| (*weapon, if n % 2 == 0 { 1 } else { 3 }))
            .collect();
        let mut shots: Vec<Option<usize>> = vec![None];
        if alone && *count > 1 {
            shots.extend((0..*count).map(Some));
        }
        for (weight, configuration, chassis) in WEIGHTS {
            let mut range =
                Range::with_launchers(&bytes, preset, Some((configuration, chassis, k)), &mounts);
            if let Some(cadence) = ripple {
                for mount in &mut range.runtime.pilots[0].mech.spec.weapons {
                    let period = mount.class.period_ticks();
                    mount.class.cadence_ticks = *cadence;
                    mount.class.recycle_ticks =
                        period - mount.class.projectiles_per_cycle.max(1) * cadence;
                }
                let c = &range.runtime.pilots[0].mech.spec.weapons[0].class;
                println!(
                    "  rippled: {} missiles, cadence {}, recycle {}, period {}",
                    c.projectiles_per_cycle,
                    c.cadence_ticks,
                    c.recycle_ticks,
                    c.period_ticks()
                );
            }
            let guided = range.runtime.pilots[0].mech.slots[0].mount.class.guided;
            let aim = if guided { "on" } else { "led" };
            let spacing = ripple.map_or("record".to_owned(), |c| c.to_string());
            for shot in &shots {
                range.volley = shot.is_none();
                let slot = shot.unwrap_or(0);
                let who = keyed(*shot);
                for d in *ranges {
                    let mut by_range = Tally::default();
                    for facing in FACINGS {
                        for line in &lines {
                            let at = line.point(&range.runtime, d);
                            let heading = (line.heading + 180.0 + facing).rem_euclid(360.0);
                            for seed in 0..SEEDS {
                                by_range +=
                                    range.salvo(*line, at, heading, slot, Mode::Locked, seed, None);
                            }
                        }
                    }
                    #[allow(clippy::cast_possible_truncation)]
                    let keys = format!(
                        "set={set} weapon={weapon} launchers={count} ripple={spacing}{who} weight={weight} range={}",
                        (d / 100.0) as i32
                    );
                    result(&label(*shot), preset, Mode::Locked, &keys, &by_range);
                    *standing.entry((v, *shot)).or_default() += by_range;
                    if !matches!(weight, "light" | "heavy") {
                        continue;
                    }
                    for (walk, turn) in
                        [("closing", 180.0_f32), ("opening", 0.0), ("crossing", 90.0)]
                    {
                        let mut cell = Tally::default();
                        for line in &lines {
                            let at = line.point(&range.runtime, d);
                            let heading = (line.heading + turn).rem_euclid(360.0);
                            let h = heading.to_radians();
                            let motion = Motion {
                                drift: Vector3 {
                                    x: h.sin() * WALK,
                                    y: 0.0,
                                    z: h.cos() * WALK,
                                },
                                lead: !guided,
                            };
                            cell += range.salvo(
                                *line,
                                at,
                                heading,
                                slot,
                                Mode::Locked,
                                0,
                                Some(motion),
                            );
                        }
                        #[allow(clippy::cast_possible_truncation)]
                        let keys = format!(
                            "set={set} weapon={weapon} launchers={count} ripple={spacing}{who} weight={weight} range={} walk={walk} aim={aim}",
                            (d / 100.0) as i32
                        );
                        let walking_case = format!("{}-walking", label(*shot));
                        result(&walking_case, preset, Mode::Locked, &keys, &cell);
                        *walking.entry((v, *shot, walk)).or_default() += cell;
                    }
                }
            }
        }
    }
    let spacing_of = |ripple: Option<i32>| ripple.map_or("record".to_owned(), |c| c.to_string());
    for ((v, shot), tally) in &standing {
        let (set, weapon, count, ripple, _) = sets[*v];
        let spacing = spacing_of(ripple);
        let who = keyed(*shot);
        let keys = format!("set={set} weapon={weapon} launchers={count} ripple={spacing}{who}");
        result(
            &format!("{}-all", label(*shot)),
            preset,
            Mode::Locked,
            &keys,
            tally,
        );
    }
    for ((v, shot, walk), tally) in &walking {
        let (set, weapon, count, ripple, _) = sets[*v];
        let spacing = spacing_of(ripple);
        let who = keyed(*shot);
        let keys = format!(
            "set={set} weapon={weapon} launchers={count} ripple={spacing}{who} walk={walk}"
        );
        result(
            &format!("{}-walking-all", label(*shot)),
            preset,
            Mode::Locked,
            &keys,
            tally,
        );
    }
}
