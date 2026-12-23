//! The ruleset a career is played under: one preset over the individual
//! settings, and a presentation group beside it.
//!
//! [ADR 0019](../../../docs/decisions/0019-the-ruleset-switch.md), whose
//! two tables this module is. Each setting is one of the departures an
//! earlier ADR introduced with an environment variable, or one of the six
//! presentation levers, named here by what it does rather than by the
//! variable that restores it. **The preset is derived, never stored**: a
//! career records every individual setting, and a set that matches a column
//! of the table reads as that column, otherwise as *Custom*, so the page can
//! never say *Enhanced* over settings that are not.
//!
//! The client's mapping from these values to the simulation's and the
//! renderer's own types, and the environment variables' precedence over
//! them, is milestone 3's. Nothing here reads an environment variable.

/// The three states of the preset. Choosing Classic or Enhanced sets every
/// setting; touching any setting moves the preset to Custom.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Preset {
    Classic,
    Enhanced,
    Custom,
}

/// A leg emptied of structure: the module's per-hit draw, or holding once
/// and going the second time. [ADR 0013](../../../docs/decisions/0013-leg-loss-survival-roll.md).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LegLoss {
    PerHitDraw,
    HoldsOnce,
}

/// Which way the armour facings turn. [ADR 0016](../../../docs/decisions/0016-armour-facing-follows-the-torso.md).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArmourFacing {
    Legs,
    Torso,
}

/// How a volley leaves the muzzles. [ADR 0018](../../../docs/decisions/0018-weapon-convergence.md).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WeaponFire {
    /// The original's: each shot at the aim distance along the aim.
    AimDistance,
    Converged,
}

/// An AI's aim within an opportunity. [ADR 0018](../../../docs/decisions/0018-weapon-convergence.md).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AiAim {
    Fixed,
    Closing,
}

/// Whether an AI shot needs a clear line to its target.
/// [ADR 0035](../../../docs/decisions/0035-ai-holds-fire-when-the-world-is-in-the-way.md).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AiLineOfFire {
    /// The original's: an actor fires when aimed, whatever stands between.
    Ignored,
    /// An actor holds fire while a wall or other world geometry is in the way.
    Required,
}

/// Whether an AI Mech keeps clear of a burning wreck.
/// [ADR 0036](../../../docs/decisions/0036-ai-mechs-keep-clear-of-burning-wrecks.md).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WreckClearance {
    /// The original's: nothing in the AI sees an explosion, so a Mech stands
    /// wherever its orders put it.
    Ignored,
    /// An AI Mech walks out of a burning wreck's blast before carrying on.
    KeepClear,
}

/// Whether a flying craft can strike a Mech or a vehicle on the ground.
/// [ADR 0041](../../../docs/decisions/0041-flying-craft-give-way-to-the-ground.md).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FlyerContact {
    /// The original's: every actor meets every other in one sphere test, so
    /// a DropShip flying over a Mech pushes it into the ground.
    Collides,
    /// A ground actor passes under a flyer untouched, and the flyer is pushed
    /// clear of it.
    GivesWay,
}

/// When `TARGET_AT_RETICLE` (`q`) opens the player's visibility gate.
/// [ADR 0038](../../../docs/decisions/0038-one-press-takes-the-target-at-the-reticle.md).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReticleLock {
    /// The original's order (`0x10067B80`): validate what is under the
    /// crosshair, then set the bypass. A structure authored without a contact
    /// bit is refused on the first press after a target cycle and taken on the
    /// second.
    AfterValidation,
    /// The bypass is set first, so one press takes it.
    FirstPress,
}

/// Which of the player's weapons a missile lock is earned for.
/// [ADR 0051](../../../docs/decisions/0051-a-lock-for-any-launcher.md).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MissileLock {
    /// The original's (`0x1006D794`): the selected weapon's, the one cursor
    /// at `mech+0xDE0`. A lock is earned only while a guided weapon is
    /// selected, and its range band is that weapon's.
    SelectedWeapon,
    /// Any guided launcher the Mech carries that can still fire, whatever
    /// is selected, as later MechWarrior games do; in band when one of them
    /// locks at the target's distance.
    AnyLauncher,
}

/// Whether a missile lock needs a sight line to its target.
/// [ADR 0051](../../../docs/decisions/0051-a-lock-for-any-launcher.md), its
/// sight-line section.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MissileSight {
    /// The original's (`0x1006D794`, 8-bit `0x10061740`): the lock asks the
    /// world nothing, so a target behind a hill or a building is locked and
    /// held as one in the open is.
    Ignored,
    /// No lock is earned or held while the ground, the floor plane or a
    /// solid collider stands between the eye and the target, **except a
    /// NARC beacon's**, which holds through cover as the original's beacon
    /// arm does (the owner's Q15, 2026-10-14). Both columns since `RULE`
    /// version 21 (his Q14: "Yes, classic too.").
    Required,
}

/// Whether a NARC hit plants its beacon on the Mech it strikes: **the
/// original's rule, built late** (wave 5's F6). A rule only so that a
/// recording says which it was flown under.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NarcBeacon {
    /// Nothing planted a beacon: this project before `RULE` version 21, the
    /// recovered setter unbuilt, and every recording made then.
    Unplanted,
    /// The original's (16-bit `0x10011204`, 8-bit `0x1000BE06`): a NARC
    /// projectile that strikes a Mech sets its beacon, which locks it at
    /// once and, under the sight line, through cover.
    Planted,
}

/// How a sound pans. [ADR 0011](../../../docs/decisions/0011-sound-device.md).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SoundPan {
    HardOver,
    Soft,
}

/// Whether the ground carries generated detail: rolling ground and rocky
/// unevenness on what the original draws flat.
/// [ADR 0048](../../../docs/decisions/0048-ground-relief.md).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GroundRelief {
    /// The original's: one flat floor at `y = 0`, raised only by placed
    /// objects.
    Flat,
    /// The relief function's ground, at [`Rules::ground_relief_strength`].
    Detailed,
}

/// Where a model the archive authors off its own object's frame stands:
/// `sig2scn1`'s and `mcc4are1`'s `V_BFLEEF` hull, 7.23 m off its wreck and
/// its roof parts (`mercs_app::world_repairs::REALIGNMENTS`). **A correction
/// of a data bug Titanium shipped, in both presets** (the owner's answers Q1
/// and Q3, 2026-10-12), not a choice: it is a rule only so that a recording
/// says which world it was flown in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HullAlignment {
    /// The archive's placement, drawn and simulated where the data puts it:
    /// Titanium's world, and every recording made before `RULE` version 16
    /// (whose volumes stayed there while wave 4 drew the hull realigned).
    Authored,
    /// Drawn, stood on, shot and targeted where its wreck and parts are.
    Realigned,
}

/// Whether a Mech or a vehicle walks into a scripted nuke's invisible anchor:
/// the sixteen `DUMBFUCK` "Boom" actors, a model of one flat triangle and a
/// collision radius of 100 (`docs/behavior/actor-collision.md`, *An invisible
/// actor still blocks*). **A correction in both presets** (the owner,
/// 2026-10-14: "lets have mechs pass through the nuke markers in both classic
/// and enhanced as a correction"), not a choice: it is a rule only so that a
/// recording says which world it was flown in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NukeMarkers {
    /// The original's sweep (`0x10034973`), which has no skip that leaves a
    /// marker out: a sphere of nothing stops every Mech that walks into it.
    /// Every recording made before `RULE` version 20.
    Solid,
    /// Every sweep leaves the markers out, so nothing meets one.
    PassThrough,
}

/// Where a wreck's parts hang: `V_BAPRTA`'s wreck, `VCEAPRTA`, hangs one of
/// its six parts 44 m out from the truck, in both archives
/// (`mercs_app::world_repairs::PART_MOVES`). **A correction in both presets**
/// (the owner's Q23, 2026-10-14: "correct it."), not a choice: it is a rule
/// only so that a recording says which world it was flown in, because the
/// part is thrown from where it hangs and a thrown part is struck and
/// splashed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WreckParts {
    /// Where the archive hangs them, as both original builds do. Every
    /// recording made before `RULE` version 23.
    Authored,
    /// Every part inside its vehicle.
    Gathered,
}

/// Where a structure the archive places off the ground stands
/// (`mercs_app::world_repairs::SETTLEMENTS`). **A correction in both
/// presets**, not a choice: it is a rule only so that a recording says which
/// world it was flown in, because the structures' colliders, support and
/// bodies move.
///
/// - `RULE` version 31 (wave 5, W10): `sig2scn1`'s two cooling towers
///   ("Nuclear Reactor") and its transformer, with their stubs, wrecks and
///   smoke cards, placed 1.42 m over the floor in both archives (the owner,
///   2026-10-18: "we should fix it and have them properly settled on the
///   ground", and "yes, they should be fixed for classic too.").
/// - `RULE` version 33 (wave 5, W11; a placeholder): every structure the
///   stage 6 census settles, in sixteen more resources (his Q20 of stage 5:
///   "check through the maps to find any other floating structures and
///   properly settle them upon the ground also"; his Q4, buz1's headquarters
///   and power supply, "in both classic and enhanced modes").
/// - `RULE` version 35 (wave 5, W13; a placeholder): and two of the
///   census's doubtful rows, `wol1scn1`'s, `wol3scn1`'s and `wol5scn1`'s
///   trees and `gra1scn1`'s boat (his Q14 of stage 6: "yes, the wol trees and
///   gra1's boat need to be settled.").
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StructureFooting {
    /// Where the archive places them, as both original builds do. Every
    /// recording made before `RULE` version 31.
    Authored,
    /// `sig2scn1`'s power plant on the ground and every other structure
    /// where the archive places it: what a recording made at `RULE` version
    /// 31 or 32 flew.
    Settled,
    /// sig2's plant and every structure of the stage 6 census on the
    /// ground, the trees and the boat where the archive places them: what a
    /// recording made at `RULE` version 33 or 34 flew.
    SettledAll,
    /// Every structure the table names on the ground, the wol trees and
    /// gra1's boat with them: both columns from `RULE` version 35.
    SettledDoubtful,
}

/// What becomes of a flying craft killed in the air (`mercs_sim::flyer_wrecks`;
/// ADR 0057, a placeholder). Both original builds leave a flyer killed by
/// anything but its centre torso supported where it died, burning, for good.
/// **A correction in both presets** (the owner's Q14 of stage 5: "Enhanced
/// and classic. A dead helicopter should not be left hanging in the air, this
/// was almost certainly an oversight on the part of the game's original
/// developers, so we'll treat it as a bug fix across the board", and of the
/// two forms "We'll go with option (a)"), not a choice: it is a rule only so
/// that a recording says which it was flown with, because the falling wreck
/// is a solver mover and comes apart where it lands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FlyerWrecks {
    /// Where it died, as both original builds leave it. Every recording made
    /// before `RULE` version 32.
    Hover,
    /// It falls whole, burning, and comes apart where it lands or on
    /// anything it meets on the way.
    Fall,
}

/// Whether the ground-follow band holds a Mech to a descent steeper than the
/// swept query's 45-degree ground contact (`mercs_sim::walk_off`): a cliff's
/// face. Both original builds have no band and drop an actor whose ground
/// falls away under its step by the map's gravity, as a jump's descent
/// falls. **The original's in both presets** (the owner's Q3 of stage 5: "the
/// speed with which the mech falls over the side should stem from standard
/// gravity for the map (matching falling speed as if the mech had used
/// jumpjets and then fell)"; the departure was this project's band), a rule
/// only so that a recording says which it was flown with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WalkOff {
    /// The band follows any descent of up to a metre an update, a cliff's
    /// face included. Every recording made before `RULE` version 32.
    Follow,
    /// Off a descent steeper than 45 degrees the actor falls by the map's
    /// gravity, as after a jump.
    Fall,
}

/// **Where `buz1scn1`'s mesa stands** (`mercs_app::buz1_mesa`; wave 5, W12).
/// Both original builds author the play area as the flat top of a mesa
/// 1,859 m tall over the floor plane. **The owner's departure, in both
/// presets** (his Q4 of stage 5 and his words after the research: "making it
/// just a hundred or so meters high ... lets make it both. I know it's
/// technically not a change that's true to the 'classic' ... I'll own that
/// choice."): the top 100 m up, the play lowered with it. A rule because it
/// moves what the simulation stands on and where its actors, markers and
/// paths are, so a recording says which it was flown with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Buz1Mesa {
    /// 1,859 m tall, as both original builds draw it. Every recording made
    /// before `RULE` version 34.
    Authored,
    /// 100 m tall, everything on and over its top lowered with it, as W12
    /// built it. Every recording made at `RULE` version 34 to 43.
    Lowered,
    /// **Lowered and mended** (wave 5, W14; the owner's Q9 of stage 7: "some
    /// broken and unclosed geometry along the western side of the mesa, and
    /// some of the pits on top of the mesa have flat planes overlapping
    /// ramped lips of the pit. can we correct these small anomalies as well?
    /// the runway can also be lowered a bit"): its walls closed, its pits
    /// one surface to draw and to stand in, its runway 3 cm over the top
    /// (`mercs_app::buz1_mesa::Mesa::Mended`). From `RULE` version 44 (a
    /// placeholder).
    Mended,
}

/// **Where a splash measures an actor from** (`mercs_sim::splash_centre`;
/// wave 5, V11). Both original builds measure from the object's origin, the
/// model's root `MGEO` field 0 over its support (16-bit `0x10012BBE`, 8-bit
/// `0x1000D104`); this project measured from the actor's frame on the
/// ground, so no splash reached a helicopter's model 100 m over its frame.
/// **The recovery, in both presets** (the owner, after the stage 7 research:
/// "Agreed."). A rule because it moves every splash's reach, so a recording
/// says which it was flown with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SplashCentre {
    /// The actor's position, its frame on the ground. Every recording made
    /// before `RULE` version 36.
    Position,
    /// The object's origin, as both original builds measure it.
    Origin,
}

/// **Where a wreck's fire burns, and how long a falling flyer's lasts**
/// (`mercs_sim::wreck_burn`; wave 5, V11). Both original builds' burn spawns
/// at the object's position on every update, so a wreck that moves takes its
/// fire with it (the owner's Q3 of stage 6: "yes, lets recover that for every
/// wreck."); and a flyer's wreck let go to fall holds its burn open until it
/// lands (his Q2: "Yes, burn until it lands.", a correction). Both in both
/// presets. A rule because a moved fire moves where its pops splash.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WreckBurn {
    /// Where the death lit it; only a falling flyer's follows its wreck,
    /// lapsing after its ten seconds (V10). Every recording made before
    /// `RULE` version 36.
    AtDeath,
    /// Every wreck's at its origin on every update, and a falling flyer's
    /// burning until it lands.
    Follows,
}

/// **The path tasks' corrections** (`mercs_sim::path_motion::PathRepairs`;
/// wave 5, G8). The owner's aside under stage 6's Q11, on spa2: "we will
/// still need to fix these issues as they are bugs regardless". Both
/// presets: a climb steeper than the divisor pitched by `atan2` (spa2's
/// carrier, not a number for its last climb in both builds, a Titanium data
/// fault), the fly-on departure measured in the runtime frame (this
/// project's fault, which flew spa2's JumpShip off its harpoons), and spa2's
/// three cages letting go of their Mechs as they rise (the drop period frame
/// rates gave, which a one-tick step never does). A rule because each moves
/// a collider, a support or an actor, so a recording says which it was flown
/// with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PathRepairs {
    /// The rules before `RULE` version 38. Every recording made before it.
    Before,
    /// The three corrections.
    Corrected,
}

/// **How far a splash reaches** (`mercs_sim::splash_sphere`; wave 5, D7).
/// Both original builds reach by the effect model's stored bounding sphere,
/// `[[node]+0x6C]+0x40`, the farthest vertex from the middle of the box
/// round its vertices (16-bit `0x10003EFA`, 8-bit `0x100027A0`), measured
/// from the burst's point to the struck actor's origin; this project took
/// the farthest corner from the model's origin, 893 units against 564 for a
/// missile's impact. **The recovery, in both presets** (the owner's Q4 of
/// stage 7: "Yes, with the original's measure."). A rule because it moves
/// every splash's reach, so a recording says which it was flown with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SplashSphere {
    /// The farthest corner from the model's origin. Every recording made
    /// before `RULE` version 40.
    Origin,
    /// The model's stored sphere, as both original builds have it.
    BoxCentre,
}

/// **Which gravity the AI actors run on** (`mercs_sim::actor_gravity`;
/// wave 5, G9). The owner's Q20 of stage 7, on spa2: "The last two aerotech
/// fighters also take a very long time to get to the fight currently".
/// Both builds give every actor the map's gravity, its movement capacity
/// divided by the map's multiplier once at spawn; this project's assembly
/// gave the AI actors the compiled 1.0 (a fault of its own, since August).
/// **A recovery in both presets**; a rule because every AI actor on 47 of
/// the 68 maps moves, falls and jumps differently.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActorGravity {
    /// The rules before `RULE` version 43: every AI actor on the compiled
    /// 1.0 and climb divisor. Every recording made before it.
    Standard,
    /// The map's, as both builds.
    Map,
}

/// **spa2's drop, finished** (`mercs_sim::spa2_repairs::Spa2Repairs`; wave
/// 5, G9). The owner's Q20 of stage 7: "Show them once they land", "classic
/// gets the merc mechs on radar as well", and the carrier "tilting to a
/// very strange angle and then flying off at an impossible speed. lets fix
/// that too". **Both presets**: a Merc Mech its cage let go is shown to the
/// player once it lands (a correction of both builds, which keep it hidden),
/// and the carrier leaves level (the 8-bit build's `asin`, where the 16-bit
/// build's is not a number) at its own cruise speed (a correction of both).
/// A rule because the target keys and the carrier's colliders reach the
/// simulation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Spa2Repairs {
    /// The rules before `RULE` version 43. Every recording made before it.
    Before,
    /// The two corrections.
    Corrected,
}

/// **What a spawn above its ground does at mission start**
/// (`mercs_sim::spawn_drop`; wave 5, G10). The owner's note 1 of stage 7:
/// "On gra1scn1 all enemy mechs and vehicles fall out of the sky at mission
/// start, about 300 m up. Is this a bug? we should fix this either way, and
/// for any other missions that exhibit this behaviour also." Both builds'
/// placement writes the marker's height and lets the actor fall (Titanium
/// raised gra1's, gra2's, gra4's, iva3's and mou1's enemy markers 200 to 300 m,
/// and the `mis` scenes' player start to 100 m). **A correction in both
/// presets** (the coordinator's call under "fix this either way", to be
/// confirmed by him); a rule because every actor's start height moves.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpawnDrop {
    /// Both builds': left at the marker's height to fall. The rules before
    /// `RULE` version 46; every recording made before it.
    Fall,
    /// Every ground actor and the player set down on its support before
    /// its first update.
    OnSupport,
}

/// **Which actors the manoeuvre selection's jump gate asks about**
/// (`mercs_sim::manoeuvre_gate`; wave 5, G11). The owner's Q10 of stage 8,
/// spa2's last two fighters circling the station's engines in their unstick
/// and dying "credited to another actor": "yes". Both builds test the raw
/// class once for the forced unstick and the jump gate (16-bit
/// `0x10062B46`, 8-bit `0x10049193`), so an aircraft draws from its own
/// table; this project asked the gate of every class, which sent an
/// aircraft attacking a static object into manoeuvre 0 and its unstick.
/// **A recovery in both presets**; a rule because an aircraft's manoeuvres
/// move.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ManoeuvreGate {
    /// Every class: the rules before `RULE` version 49; every recording
    /// made before it.
    Every,
    /// A Mech alone, as both builds.
    Mechs,
}

/// **What a guided shot steers at, and what its arrival delivers** (wave
/// 5's M6; the owner's Q8 of stage 2, "Yes, lets do that."). **The
/// original's in both columns**: it is the recovery, and a rule only so that
/// a recording says which it was flown under. See
/// `mercs_sim::projectiles::MissileAim`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MissileAim {
    /// This project before `RULE` version 25: the seeker steers at the
    /// centre of the target's sphere and every impact is the swept test's.
    /// Every recording made before it.
    SphereCentre,
    /// The original's, both builds (16-bit `0x10011A5E`/`0x10010FE0`, 8-bit
    /// `0x1000C370`/`0x1000BC06`): steer at the target's position (an
    /// actor's body origin, a static's position); a shot within a metre of
    /// it is spent there at the next update without the world ray, a strike
    /// on a static and a burst that delivers nothing on an actor.
    Original,
    /// The original's aim and arrival, the arrival at an actor striking it
    /// where the shot stands: a departure, for the owner to choose.
    Strike,
}

/// **What becomes of a section a loadout authors empty** (wave 5's A7; the
/// owner's Q24 of stage 2b: the sig2 turrets "remain until the player fires
/// upon them"). **Standing in both columns**: the recovery, neither original
/// build having a sweep that would take such a section unstruck, and a rule
/// only so that a recording says which it was flown under. See
/// `mercs_sim::empty_sections`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EmptySections {
    /// This project before `RULE` version 27: lost on the first tick, so
    /// sig2scn1's two turrets were wrecks from the start. Every recording
    /// made before it.
    Lost,
    /// The original's: it stands until something strikes it.
    Standing,
}

/// **When a disable objective is granted** (wave 5's A8; the owner,
/// 2026-10-16: "let's add an enhanced rule to grant it as soon as the rogue
/// loses a leg"). rog1scn1's "Disable Rogue Mech" has no damage test: the
/// original grants it through controls when the living rogue misses one of
/// its waypoint legs' deadlines. **The original's in Classic, on a lost leg
/// in Enhanced.** See `mercs_sim::disable_on_leg`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DisableOnLeg {
    /// The original's: only through its controls, at a missed leg's
    /// deadline. Every recording made before `RULE` version 28.
    Deadline,
    /// Also the moment the living target loses a leg.
    LegLost,
}

/// **What the AI does about the ground relief** (wave 5, R8; the owner's
/// T3 of 2026-10-16: "it might require some improvements to the AI so that
/// it knows how to navigate those changes also"). **The recovered rules in
/// Classic, Enhanced's in Enhanced.** See
/// `mercs_sim::mission_runtime::relief_ai`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReliefAi {
    /// The original's: a crest holds an attacking actor's fire for as long
    /// as its manoeuvre lasts. Every recording made before `RULE` version
    /// 29.
    Recovered,
    /// An attacking actor whose fire the relief has held for two seconds
    /// closes on its target.
    Aware,
}

/// **How an AI actor's avoidance probe meets a slope** (wave 5, L10; the
/// owner's Q10 of stage 6: "Sgt Unther (Dead-Eye) gets stuck on some of the
/// geometry on tra3 along the way to Nav Alpha, so we'll likely either want
/// to correct his routing there or smooth that edge"). **The recovered probe
/// in Classic, the ground-following one in Enhanced.** See
/// `mercs_sim::mission_runtime::relief_ai::AiProbe`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AiProbe {
    /// The original's: level from the actor's feet, so on a slope it meets
    /// the slope and a wall further up is never probed. Every recording
    /// made before `RULE` version 37.
    Level,
    /// Raised two metres and tilted along the ground ahead, so a face
    /// steeper than the slope rises into it and is steered round.
    Ground,
}

/// **How an AI actor steers round an obstacle** (wave 5, R10; `RULE`
/// version 50 and ADR 0068, placeholders; the owner's Q12 of stage 7,
/// "Navigating around it while maintaining full speed would be much
/// better", and his Q21, bet4's vehicles "terrible at navigating around the
/// buildings"). **The recovered pass in Classic, round it at speed in
/// Enhanced.** See `mercs_sim::mission_runtime::steer_round::AiSteering`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AiSteering {
    /// The original's pass: a quarter throttle while the way ahead is
    /// blocked, the turn toward the obstacle's centre, the steering handed
    /// back at the goal as soon as the way ahead clears. Every recording made
    /// before `RULE` version 50.
    Recovered,
    /// The recovered pass with its probes reaching the actor's own size
    /// further, a new obstacle's side the clear one, the crawl only where the
    /// turn cannot be made, and the course held while the goal's line is
    /// still blocked.
    Round,
}

/// **Whether the mission tables' repairs apply** (`mercs_sim::objective_repairs`;
/// wave 5, G12). The owner's note on mcc1scn1 in stage 9: "If you don't
/// complete the optional objective of meeting with the rebel mech at nav
/// alpha and then proceed to complete the mission, it isn't ending upon
/// completion of both primary objectives", and "So classic needs the fix
/// too." Both builds hold the end on every record authored mandatory, and
/// mcc1's "Rendezvous with Rebel Mech at Nav Beta" is mandatory and shown
/// only after the optional meeting at Nav Alpha. **A correction in both
/// presets**; a rule because a mission's end moves.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ObjectiveRepairs {
    /// The tables as authored: the rules before `RULE` version 52; every
    /// recording made before it.
    Authored,
    /// The records `mercs_sim::objective_repairs::REPAIRS` names no longer
    /// hold the end.
    Corrected,
    /// `Corrected`, and each record `mercs_sim::objective_repairs::CLOSERS`
    /// names, a protect nothing in its table can succeed, closed by a
    /// control appended to its group once the group's other work is done
    /// (`RULE` version 144, **both columns**; a tester of gra5scn1: the
    /// mission "is broken and doesn't complete", and the owner: "Yes,
    /// Classic too for GRA5"). gra5's hidden protect of the building held
    /// the end for ever in both builds. A departure in both presets.
    Closed,
}

/// **Where an actor authored inside a building starts**
/// (`mercs_sim::spawn_beside`; wave 5, R11). The owner's Q10 of stage 9, on
/// bet4's two vehicles that start inside two buildings and are pushed out
/// through a wall when they first move: "Start beside them under enhanced.";
/// then, of every such start (bet2's Jenner, bet3's and bet5's Panther too),
/// "lets fix it for classic too as it does sound like a bug to me". **A
/// correction in both presets.**
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpawnPlacement {
    /// Where its marker put it, both builds'. Every recording made before
    /// `RULE` version 54.
    Authored,
    /// At the nearest clear spot beside the building, before its first
    /// update. Both columns.
    Beside,
}

/// **Which side of a new obstacle the recovered avoidance pass turns to**
/// (`mercs_sim::mission_runtime::steer_round::ObstacleSide`; wave 5, R11).
/// The owner's Q11 of stage 9: "I think we should actually match it to our
/// enhanced behaviour as this strikes me as a bug (if an AI hits an
/// obstacle, it should attempt to go around it, not through it, obviously)
/// so we'll treat this as a bug fix for Classic as well", and in the
/// session, "clear-side turn only is acceptable". **A correction in both
/// presets**; Enhanced's round steering takes the clear side itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ObstacleSide {
    /// Toward the obstacle's centre, both builds' (16-bit `0x10064A18`,
    /// 8-bit `0x1004A860`). Every recording made before `RULE` version 54.
    Centre,
    /// The clear side, as Enhanced's steering chooses it.
    Clear,
}

/// **What the world's collision takes** (`mercs_sim::world_collision`;
/// wave 5, W15). The owner's notes to stage 9's Q19, mcc1's destroyed wall
/// sections that "continue to block the player (and other mechs) from
/// traversing even once they are gone", and Q18, spa3's cave walls pushed
/// through and an AI that "some times shifts to the platform above the
/// cave"; both presets ("So classic needs the fix too."). Both builds'
/// removal deletes a destroyed static's node from the lists the swept query
/// and the support walk (16-bit `0x1005F301`, 8-bit `0x10046630`), and their
/// support descent takes a polygon only where its plane faces up (16-bit
/// `0x1001AED5`, 8-bit `0x1001321D`); this project swept and stood on a
/// destroyed static, and stood an actor on an overhang's underside.
/// **A recovery in both presets**; a rule because every actor that meets a
/// destroyed static or stands under an overhang moves.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WorldCollision {
    /// A destroyed static still swept and stood on, a polygon of either
    /// facing stood on: the rules before `RULE` version 55; every recording
    /// made before it.
    Before,
    /// Both builds': a destroyed static gone, a polygon stood on from above.
    Recovered,
}

/// **Whether the recovered avoidance pass holds its course while its goal is
/// behind the obstacle** (`mercs_sim::mission_runtime::steer_round::AiHold`;
/// wave 5, R11's follow-up). The owner, on R11's numbers: "Lets see how
/// classic goes with R10's 'hold the course while the goal is blocked' as
/// well. ideally we want to resolve most of the poor behaviour if we can."
/// **A correction in both presets**; Enhanced's round steering holds its
/// course itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AiHold {
    /// Both builds': the steering handed back to the pursuit as soon as the
    /// way ahead clears, the obstacle still cached. Every recording made
    /// before `RULE` version 56.
    HandedBack,
    /// R10's held course: while the line toward the goal is still blocked,
    /// straight on until the next refresh.
    Held,
}

/// **How a mission record that bound no target is answered**
/// (`mercs_sim::unbound_targets::UnboundTargets`; wave 5, stage 11's G13).
/// The owner, on spa3scn1 and bet3scn1: "killing all three hostile mechs on
/// spa3scn1 isn't ending the mission", both presets. **A recovery in both
/// presets**: both builds' evaluator answers a record whose bound count is
/// zero on its first evaluation (its target flag starts true and no
/// per-target loop clears it), success for every kind but protect, which
/// fails. **And a correction of the protect, in both presets** (the owner:
/// "probably a safe bet that optional objectives shouldn't be failing at
/// tick 1"): a protect that guards nothing is asked as one with nothing
/// lost, and mcc7's "Do not destroy POW Barracks" is bound to the camp the
/// scene places.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnboundTargets {
    /// This project before: kept pending for good. Every recording made
    /// before `RULE` version 61.
    Pending,
    /// Both builds': answered on its first evaluation, a protect failing.
    Recovered,
    /// Both builds' for every kind but protect, which waits as one with
    /// nothing lost; and the records bound under another key.
    Corrected,
}

/// **How far the recovered avoidance pass's probes reach**
/// (`mercs_sim::mission_runtime::steer_round::AiReach`; wave 5, R11's second
/// follow-up). The owner, on bet4's Armored Scout, whose probe is no longer
/// than its own size: "if it's proving to give a better result then yes."
/// **A correction in both presets**, for a ground actor whose own size
/// reaches its probe's length alone; Enhanced's round steering reaches past
/// every actor's size itself and does not read this.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AiReach {
    /// Both builds': every probe from the actor's centre. Every recording
    /// made before `RULE` version 57.
    FromCentre,
    /// R10's probe past the actor's size for a ground actor whose collision
    /// radius reaches its probe's length (bet4's Armored Scout); every other
    /// actor's probe the recovered one.
    WhereShort,
}

/// **What a splash does with its record's heat**
/// (`mercs_sim::splash_heat::SplashHeat`; wave 5, D9; the owner's flamer
/// note of 2026-10-22). **A recovery in both presets**: both builds' sweep
/// adds a splash's heat to `+0xDC8`, which nothing reads, so the flamer's
/// and the infernos' persistent fire (and the nuke's blast) heat nobody.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SplashHeat {
    /// This project's before: into the struck Mech's heat. Every recording
    /// made before `RULE` version 59.
    Delivered,
    /// Both builds': to a field nothing reads.
    Unread,
}

/// **Which starts the first step moves clear, and how** (`mercs_sim::
/// spawn_clear`; wave 5, R12). The owner's Q4 of stage 10: "on sig3, the
/// player actually spawns inside authored terrain geometry. We'll want to
/// fix that."; asked "Classic too?", "Yes, classic too."; and his Q15, of
/// bet3's Rebel Panther, "lets perhaps place it out on a main road". **A
/// correction in both presets**; it acts only with
/// [`SpawnPlacement::Beside`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpawnClear {
    /// R11's: a start inside a building's or a static's box, a metre beside
    /// it. Every recording made before `RULE` version 60.
    Buildings,
    /// R12's: a start inside a box or under a surface the support would not
    /// lift it onto, at the nearest spot clear of every collider, on its
    /// ground. The fighters start as authored. Every recording made from
    /// version 60 to 75.
    Geometry,
    /// R18d's (the owner on R18c's moves for big1's fighter 4, "option B is
    /// fine as long as the craft has enough clearance between the buildings
    /// to take off cleanly without hitting anything. If furhter
    /// repositioning is required to achieve that outcome, do it."):
    /// [`Self::Geometry`], and a fighter that starts inside a box or under a
    /// surface on the nearest ground from which its whole take-off is clean
    /// (`mercs_sim::fighter_start`). **A departure in both presets** (both
    /// builds start it inside the building, R18c), `RULE` 60's byte's value
    /// 2 from version 76 (a placeholder).
    Fighters,
}

/// **Where an AI jump may carry the actor** (`mercs_sim::jump_landing`;
/// wave 5, R12's follow-up). The owner, on bet3's Rebel Panther, which
/// jetted into a building's side and dropped into an alley it pressed in
/// for 13 s: "Yes, I think that makes sense also." **A correction in both
/// presets.**
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JumpLanding {
    /// Both builds': wherever its jet pushes it. Every recording made
    /// before `RULE` version 62.
    Anywhere,
    /// Not into a building that would drop it in a gap narrower than it
    /// can turn in, by R12's three-second forecast. Every recording made at
    /// `RULE` versions 62 to 65, and `MERCS_AI_JUMP=exact`.
    Open,
    /// The same by R15's cheap test (version 66, a placeholder; the owner's
    /// Q7 of stage 11: "A cheaper version is preferable. The math can be
    /// crude, as long as it gets the job done"): each jet's landing read
    /// off a straight line and the gap there by a few probes.
    Probed,
}

/// **How fast a class 8 craft's height moves**
/// (`mercs_sim::craft_climb::CraftClimb`; wave 5, R13; the owner's Q5 of
/// stage 10, the fighters' jumps of 50 m and more). **A correction in both
/// presets**: both builds' controller steps 300 units an update, which this
/// project takes per tick.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CraftClimb {
    /// This project's before: 300 units a tick. Every recording made
    /// before `RULE` version 63.
    PerUpdate,
    /// At the craft's climb rate: its full speed at the controller's ten
    /// degrees.
    AtItsRate,
}

/// **What a fighter, or an aerodyne DropShip, waiting in the air does**
/// (`mercs_sim::craft_patrol::CraftPatrol`; R13; the owner's Q5 of stage
/// 10, "put them on a circular patrol", and "Yes, classic too"; and of
/// the DropShips, "the dropships that are capable of atmospheric flight
/// ... can run a patrol circle when idle also"). **A departure in both
/// presets.**
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CraftPatrol {
    /// Both builds': it stands still in the air. Every recording made
    /// before `RULE` version 63.
    Held,
    /// A fighter flies a circle about where it stands until it is sent;
    /// every DropShip hovers.
    Circle,
    /// A fighter circles, and so does an aerodyne DropShip, on a circle
    /// sized for its speed; an ovaloid one hovers. Both columns' from 63 to
    /// 69; every recording made at them.
    Aerodynes,
    /// As [`Self::Aerodynes`], and a fighter circles only where it clears
    /// the ground and scenery under its whole circle by its own size,
    /// climbing straight up to it first (R18; the owner: "ensuring that they
    /// fly above the standing height of the dropshop on the map? if that's
    /// what you mean then yes"). Both columns' from `RULE` version 70 to
    /// 72; every recording made at them.
    Clear,
    /// As [`Self::Clear`], but a fighter climbs out along its circle at its
    /// climb rate instead of straight up, straight up first only as far as
    /// that climb needs to clear what is under it, and over a craft held
    /// over its ring (R18b; the owner: "they should probably climb out as
    /// they're not VTOL designs"). Both columns' from `RULE` version 73 (a
    /// placeholder).
    ClimbOut,
}

/// **When a flying craft re-probes its way**
/// (`mercs_sim::craft_course::CraftCourse`; R13; the owner's Q4 of stage
/// 10, sig3's and sig4's DropShip "weaving back and forth like it's drunk",
/// and "Yes, classic too"). **A correction in both presets.**
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CraftCourse {
    /// Both builds' cached refresh (90 ticks after an obstacle, 181 after
    /// none). Every recording made before `RULE` version 63.
    Cached,
    /// At the player's cadence, 10 ticks.
    Prompt,
}

/// **Which frame a formation slot is turned in**
/// (`mercs_sim::formation::FormationFrame`; wave 5, R14). The owner, told
/// that since 2026-09-12 every formation member stood on the mirrored side
/// of its group and faced its slot heading as the archive's frame reads it
/// (137 members in 51 scenes, 142 facings, his lancemates' seats): "I
/// agree. Lets fix it now as it's own lane before the flight build." **A
/// correction of this project's misread, in both presets.**
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FormationFrame {
    /// The misread: the archive's slot turned by the scene's heading, every
    /// member mirrored across its group's facing. Every recording made
    /// before `RULE` version 64.
    Unconverted,
    /// The slot taken into the scene's frame with its marker: every member
    /// where both builds put it.
    Scene,
}

/// **How high a flamer or a PPC may bring a struck Mech's heat**
/// (`mercs_sim::flamer_heat_cap::FlamerHeatCap`; wave 5, D10; the owner's
/// Q1 of stage 11: "we should set a maximum cap of 90 for how high a flamer
/// is able to bring another mech's heat. if the mech being hit is at or
/// above a heat level of 90, no additional heat may be added by the
/// flamer", and "Yes, classic too for the flamer's 90 cap."; and of the
/// PPCs, D10b: "Yes, cap them at 90 if so also. The nuke, no"). **A departure
/// from both builds, in both presets**, in the heat the cockpit shows,
/// which is the internal heat.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FlamerHeatCap {
    /// Both builds' and this project's before: a flamer's and a PPC's
    /// payload whole at any heat. Every recording made before `RULE`
    /// version 65.
    Uncapped,
    /// A flamer's and a PPC's payload only up to this heat (whole units, 1
    /// to 255), none at or above it: [`FLAMER_HEAT_CAP`], the owner's 90,
    /// in both columns.
    At(u8),
}

/// The owner's cap, in both columns (D10).
pub const FLAMER_HEAT_CAP: u8 = 90;

/// **When bet2's friendly tank takes an order that sends it somewhere**
/// (`mercs_sim::bet2_tank::TankDrive`; wave 5, R15). The owner, on the tank
/// the three LBTs destroy before he reaches it: "it needs to get moving
/// towards Nav Alpha (which is a real nav point in that mission, at least
/// from the player's perspective and so the tank should be able to use it
/// too)"; asked "drive it to Nav Alpha, or double its armour?": "Both."
/// Both builds hold it in its fight when its order sends it toward the
/// player's start. **A departure in both presets.**
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TankDrive {
    /// Both builds': only once it is out of the excursion it holds (the
    /// fight it turned to). Every recording made before `RULE` version 66.
    Held,
    /// As the order comes, the excursion cleared; on its way it holds
    /// fire, as an actor in go-direct does in both builds (R15's).
    Ordered,
    /// As [`TankDrive::Ordered`], and on its way its turret, turning all
    /// the way round, aims and fires at the attacker it is on (R15s, the
    /// owner: "It has a turret, so it should be aiming that at the hostiles
    /// and fighting back while moving in the player's direction"). Both
    /// columns at `RULE` 66 to 74; its fight spends its AC10's rounds, so
    /// since R15t's LBTs and R19r's flee its turret fires nothing on its
    /// way. Kept for the recordings made then.
    Fighting,
    /// As [`TankDrive::Fighting`], and each time its order sends it on its
    /// way its ammunition bins are filled back to the rounds it was built
    /// with, so its turret has rounds to fire (R15u, `RULE` version 75, a
    /// placeholder). Both columns.
    Armed,
    /// As [`TankDrive::Armed`], its bins filled to that many quarters (1 to
    /// 3) of the rounds it was built with (R15u's ration, `RULE` version 75,
    /// a lever value: `MERCS_TANK_DRIVE=armed:0.5`). Classic's half since
    /// `RULE` 79 (the owner's tuning, 2026-10-25).
    Rationed(u8),
    /// As [`TankDrive::Fighting`] (no rounds back on its way), and its fight
    /// turns on a second LBT once half its built rounds are spent (the
    /// owner, 2026-10-25: "dispense half of it's AC10 payload into one of
    /// the LBT's and the other half into a second, drawing the fight out a
    /// bit more and giving the player more to contribute"). Enhanced's
    /// since `RULE` 79.
    Split,
}

/// **What bet2's friendly tank's armour is** (`mercs_sim::bet2_tank`;
/// wave 5, R15; the owner's "double armour?" and "Both.", then, R15r, "three
/// times" and "iterate on bet2's tank until it survives long enough to meet
/// up with the player for help"). **A departure in both columns** (Classic
/// confirmed by the owner).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TankArmour {
    /// Both builds': its chassis' own. Every recording made before `RULE`
    /// version 66.
    AsAuthored,
    /// That many times its chassis' own, front and rear: 2 in R15's first
    /// build (its recordings store 1), 20 in R15r's.
    Times(u8),
    /// Every section's rear armour set to its front's, then both times a
    /// factor **in quarters** (R15s, the owner: "giving it's rear the same
    /// armour as it's front at a smaller factor makes more sense"; quarters
    /// since R15u's `RULE` 75, the owner: "test it at 1.5x armour perhaps";
    /// R15s's whole factor k is 4k): [`CLASSIC_TANK_ARMOUR_QUARTERS`] and
    /// [`ENHANCED_TANK_ARMOUR_QUARTERS`] since `RULE` 79,
    /// [`TANK_ARMOUR_QUARTERS`] in both columns before.
    RearAsFront(u16),
}

/// The tank's armour factor in both columns at `RULE` 72 to 78, its rear as
/// its front, in quarters (16, four times: R15s's, one step above the least
/// with which a scripted pilot at the owner's walking pace reached it alive
/// in both presets; the lever's `on`). See `mercs_sim::bet2_tank`.
pub const TANK_ARMOUR_QUARTERS: u16 = 16;

/// **The owner's tuning** (2026-10-25, `RULE` 79; measured in
/// `docs/wave5/bet2-tank-tuning.md`): alive when he arrives at his pace,
/// dead when ignored at about 155 s, never winning alone. Classic: x1.75
/// on [`TankDrive::Rationed`]`(2)`; Enhanced: x5.25 on [`TankDrive::Split`]
/// (three LBTs fighting it, so far more armour).
pub const CLASSIC_TANK_ARMOUR_QUARTERS: u16 = 7;
pub const ENHANCED_TANK_ARMOUR_QUARTERS: u16 = 21;

/// **How a group the mission table holds powered down wakes**
/// (`mercs_sim::held_wake`; wave 5, stage 12's R16). The owner, on
/// lut4scn1's three shut-down Mechs in the ravine: "They should probably be
/// powered up and engaging the player long before they can be attacked by
/// the player I should think", and "Yes, I'm quite sure that they should."
/// **A departure in both presets**: both builds hold lut4's group under a
/// `0x800` record, which no sighting wakes. R16r: and, on the owner's "Yes",
/// lut4's other two dormant groups and lut2's and lut5's timed holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HeldWake {
    /// Both builds': as the table authors it. Every recording made before
    /// `RULE` version 67.
    Authored,
    /// Every hold `mercs_sim::held_wake::HOLDS` names (lut4's three groups,
    /// lut2's and lut5's three timed holds each) held as a `0x400` hold,
    /// which wakes when a hostile comes inside its own sighting range.
    Sighted,
}

/// **Whether wol1's defenders engage the rescue helicopter on their own**
/// (`mercs_sim::craft_defence`; wave 5, stage 12's R16). The owner: "I
/// think that they should, but only if they're not already engaging the
/// player, and at a sensible engagement distance", Classic too: "It
/// probably should, yes." **A departure in both presets**: in both builds
/// only Nav Alpha's group, released by the player's own arrival, is ever
/// sent at it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CraftDefence {
    /// Both builds': only the table's own order sends a defender at it.
    /// Every recording made before `RULE` version 67.
    Authored,
    /// Each defender that is not engaging sights it inside its own
    /// sighting range, and lets it go outside it; the lowest priority
    /// (R16r): never while the player or one of his lance is inside that
    /// range, and one on it turns on either as he comes inside it.
    Engaged,
}

/// **Whether the mission tables' dependency repairs apply**
/// (`mercs_sim::objective_repairs::DependencyRepairs`; wave 5, G15r). The
/// owner of gra3scn1's bribe ("twice what the combine is paying you if you
/// return to your dropship"): "if returning to the dropship at nav alpha
/// without destroying the two DC mechs doesn't successfully end the mission
/// (with an alternative outcome) that seems like either something we
/// haven't recovered properly, or an oversight on the developers part", and
/// "Yes, fix the hole." Both builds' table ends nothing there (an authors'
/// oversight). **A correction in both presets**; a rule because a
/// mission's end moves.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DependencyRepairs {
    /// The tables as authored: the rules before `RULE` version 68; every
    /// recording made before it.
    Authored,
    /// The records `mercs_sim::objective_repairs::REWIRES` names wait on
    /// their corrected dependencies: gra3's deserter on Nav Alpha takes the
    /// bribe.
    Corrected,
}

/// **How fast spa3's actors move** (`mercs_sim::spa3_pace::Spa3Pace`; wave
/// 5, R17; the owner's Q2 of stage 11: "the absurd speed that everything
/// moves at on spa3 in particular ... we may want to make a rule change
/// exception for both enhanced and classic modes on that particular map").
/// Both builds divide every actor's movement by the map's gravity, 0.3 g on
/// the three stations, so spa3's cave moves at 3.33 times the ground maps'
/// pace. **A departure in both columns, on spa3scn1 alone**; spa1 and spa2
/// keep both builds' pace.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Spa3Pace {
    /// Both builds': every actor's movement over the station's 0.3 g. Every
    /// recording made before `RULE` version 69.
    Original,
    /// Every actor's movement over 1.0 g, as on a ground map: 0.3 of the
    /// original's speed, its fall the station's. Both columns.
    Ground,
    /// A share of the original's speed on spa3, in hundredths, 2 to 99 (a
    /// lever's trial).
    Percent(u8),
}

/// **Where a class 8 craft's smoke leaves it**
/// (`mercs_sim::craft_trail::CraftTrail`; R18; the owner's Q8 of stage 11:
/// "the smoke stream that is supposed to be coming from the back of the
/// engines on the aerotech fighters on big1scn1 is currently coming from
/// the nose of the fighters, so we'll want to fix that"). **A correction
/// in both presets**: both builds shed it from the model's own
/// `(0, 0, -1000)`, behind the root, and this project read the model as
/// facing `-Z`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CraftTrail {
    /// This project's rule before: ahead of the root, at the nose. Every
    /// recording made before `RULE` version 70.
    Nose,
    /// Both builds': behind the root, from the engines. Both columns.
    Engines,
}

/// **When the player counts as attacking an actor**, for the reactive
/// acquisition that turns an asleep or busy Mech on him
/// (`mercs_sim::player_attack`; wave 5, R19; `RULE` version 71, a
/// placeholder; the owner, told both builds count it when his shot hits a
/// Mech or he touches one: "Yes."). **A recovery in both columns.**
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlayerAttack {
    /// This project's stand-in: what lay under his reticle on a tick his
    /// weapons fired, for that tick. Every recording made before `RULE`
    /// version 71.
    Aimed,
    /// Both builds': the actor his shot last struck, or the opposing actor
    /// he last touched, until another or his death. Both columns.
    Struck,
}

/// **Whether bet2's three LBTs may withdraw into flee**
/// (`mercs_sim::bet2_lbts::LbtFlee`; wave 5, R15t; `RULE` version 72, a
/// placeholder; the owner's Q3 and 3b of stage 12: "We need these three
/// hostiles to not flee under any cirumstances, else they botch the
/// mission."). Both builds' only way into flee for them is the withdrawal
/// once none of their weapons can fire. **A departure in both columns, on
/// bet2scn1's group 2 alone.**
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LbtFlee {
    /// Both builds': the withdrawal. Every recording made before `RULE`
    /// version 72.
    Authored,
    /// Never: they stay in their fight. Both columns.
    Never,
}

/// **How a debris mover throws and falls** (`mercs_sim::debris_gravity`;
/// wave 5, R17b; `RULE` version 74, a placeholder; the owner's Q14b of
/// stage 12, told both builds throw a debris card 1/g as fast and let it
/// fall at the map's gravity: "Follow both originals."). **A correction in
/// both columns.**
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DebrisGravity {
    /// This project's rule before: thrown and falling as at 1 g on every
    /// map, the mover dropped with its slot. Every recording made before
    /// `RULE` version 74.
    OneG,
    /// Both builds': thrown 1/g as fast and falling at the map's gravity,
    /// the mover carrying its hidden card on past its slot. Both columns.
    Map,
}

/// **Whether the state entry makes both builds' two other writes of the
/// order flags** (`mercs_sim::entry_flags::EntryFlags`; wave 5, R19s; `RULE`
/// version 77, a placeholder; the owner, asked whether to build the two
/// writes R19r left out: "Yes, build those too as a recovery."): `dead`'s
/// entry writes the flags to 1 (16-bit `0x1000A78E`, 8-bit `0x10007130`),
/// so a lancemate ordered to shut down stays deaf to the reactive
/// acquisition until ordered again, and a member of the player's group
/// entering any state but `attack` keeps only their low two bits (16-bit
/// `0x1000A642`, 8-bit `0x1000704C`). **A recovery in both columns.**
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntryFlags {
    /// Neither write: this project's rule before. Every recording made
    /// before `RULE` version 77.
    Before,
    /// Both builds' two writes. Both columns.
    BothBuilds,
}

/// **Whether a rising debris mover bounces off the underside of scenery**
/// (`mercs_sim::debris_roof`; wave 5, R17c; `RULE` version 78, a
/// placeholder; the owner, told both builds let a card rise through spa3's
/// cave roof: "Agreed, stop cards at the roof, but do so for both enhanced
/// and classic, as it reads as a bug otherwise.", then "Bounce actually.").
/// **A departure in both columns.**
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DebrisRoof {
    /// Both builds' and this project's before: a card, a thrown part or a
    /// wreck's piece rises through anything above it. Every recording made
    /// before `RULE` version 78.
    Through,
    /// The owner's: a rising mover is reflected off the first face above it
    /// that faces down, losing half its speed along the face's normal, and
    /// falls from there. Both columns.
    Bounces,
}

/// **How a mounted weapon class is paced** (`mercs_sim::weapons::paced`;
/// wave 5; `RULE` version 81, a placeholder; the owner's decision: Gauss
/// rifles and PPCs three times as fast over a third of the lifetime, and an
/// autocannon's whole firing cycle MechWarrior 5's tier-1 cooldown by its
/// round's damage), from `RULE` version 96 the owner's balance pass over
/// it (ADR 0176), and from 103 his range pass over that (ADR 0205).
/// **Recovered in Classic, Ranged in Enhanced**: a departure in Enhanced's
/// column only.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WeaponPace {
    /// The records as recovered, both builds'. Classic's, and every
    /// recording made before `RULE` version 81.
    Recovered,
    /// The owner's retiming of the Gauss rifles, PPCs and autocannons of
    /// every Mech and vehicle. Enhanced's at `RULE` 81 to 95, and every
    /// recording made then; the balance pass's control.
    Retimed,
    /// The retiming with the owner's balance pass laid over it, record by
    /// record (`mercs_sim::weapons::REBALANCED`, ADR 0176). Enhanced's at
    /// `RULE` 96 to 102, and every recording made then; the range pass's
    /// control.
    Rebalanced,
    /// The balance pass with the owner's range pass laid over it, record by
    /// record (`mercs_sim::weapons::RANGED`, ADR 0205: item 14's L-B, S-A
    /// and P-B). Enhanced's from `RULE` version 103.
    Ranged,
}

/// **Raised tiers on the city's roofs, solid** (`mercs_app::roof_tiers`,
/// ADR 0108; `RULE` version 82; the owner, 2026-10-28: raised blocks on the
/// roofs of bet1, bet2 and bet4 a Mech stands on, whose walls stop it and a
/// shot, "solid like a building"; bet3 and bet5 from the tiers' layout 3,
/// ADR 0173). **Bare in Classic, Raised in Enhanced**: a departure in
/// Enhanced's column only.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RoofTiers {
    /// The roofs as authored. Classic's, and every recording made before
    /// `RULE` version 82.
    Bare,
    /// The tiers of `mercs_terrain::roofs` raised and made solid, by the
    /// layout the flight records (`TIER_VERSION`). Enhanced's.
    Raised,
}

/// **Whose random stream the cosmetic draws take** (`RULE` version 84, ADR
/// 0111; the multiplayer plan's phase 1): the trail clouds, which both
/// builds place within the camera's range and pay for from the simulation's
/// stream, so where the camera stands moves the simulation. **The
/// simulation's in both columns**: single-player Classic and Enhanced keep
/// the original's draws. **Only a net game sets the presentation's**
/// (`mercs_session::net_game`), and it is not part of a preset's identity
/// ([`Rules::preset`]): a net game on Enhanced's rules is Enhanced. No lever
/// sets it. See `mercs_sim::cosmetic_draws`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CosmeticDraws {
    /// Both builds': the clouds draw from the simulation's stream, within
    /// the viewer's range, and everywhere with no viewer. Both columns', and
    /// every recording made before `RULE` version 84.
    Simulation,
    /// A net game's: the clouds draw from a stream of the presentation's
    /// own, and a pool with no viewer (a server's) places none.
    Presentation,
}

/// **Whether a lifting jet's climb survives the ground snap** (`RULE`
/// version 89, ADR 0124): both builds' snap zeroes the vertical velocity
/// whenever a step lands below the ground, so a Mech whose jets fire while
/// it walks or runs up a slope is re-planted every tick and never leaves
/// it. **The climb in both columns**: the owner's correction, Classic too.
/// Every recording made before `RULE` version 89 keeps the original's
/// snap. No lever sets it. See `mercs_sim::jump_lift`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JumpLift {
    /// Both builds': the snap zeroes the climb. Every recording made
    /// before `RULE` version 89.
    Recovered,
    /// The correction: while the jets push it up, the snap keeps the
    /// climb they built, so a jump up a slope leaves it. Both columns'.
    Climb,
}

/// **Whether a slow walk-off is pushed out from the face it left** (`RULE`
/// version 93, ADR 0128; the owner, 2026-11-02): both builds drop a Mech
/// the update its centre crosses an edge and keep its walking speed, so a
/// slow walk-off falls down the face and lands with its collision radius and
/// its drawn body in the wall. **Enhanced's column pushes it**: the least
/// outward speed that lands its collision radius clear of the face, nothing
/// above the speed that already does; **Classic's keeps the original's
/// drop**, as does every recording made before `RULE` version 93 and
/// `MERCS_WALKOFF_PUSH=recovered`. See `mercs_sim::walkoff_push`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WalkOffPush {
    /// Both builds': the walk-off keeps the speed it walked at. Classic's
    /// column, and every recording made before `RULE` version 93.
    Recovered,
    /// The departure: pushed out until its collision radius clears the
    /// face by its landing. Enhanced's column.
    Clear,
}

/// **Whether a missile that has passed its target lets go of it** (`RULE`
/// version 94, ADR 0163; round nine's missile-let-go, the owner's "a miss
/// lets go"): both builds' seeker only turns a missile, so one that passes
/// its target is braked as it turns round and crawls under a unit a tick
/// until its life ends, a missile hanging in space. **Enhanced's column
/// lets go**: once the target is more than 90 degrees off its flight the
/// missile drops the lock and flies on straight, unguided; **Classic's
/// keeps the original's crawl**, as does every recording made before
/// `RULE` version 94 and `MERCS_MISSILE_LET_GO=crawl`. See
/// `mercs_sim::missile_let_go`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MissileLetGo {
    /// Both builds': the seeker steers on, and a missile that passed its
    /// target crawls. Classic's column, and every recording made before
    /// `RULE` version 94.
    Crawl,
    /// The departure: past 90 degrees off its flight the lock is dropped
    /// and the missile flies on straight. Enhanced's column.
    LetGo,
}

/// **How a body hit picks its torso** (`RULE` version 95, ADR 0167; round
/// nine's vehicle-hits): both builds' dispatcher draws `0x1005169C(3)` off
/// the shared stream for location code 3; this project rolled it from the
/// tick, which repeats with the tick modulo 3, so steady fire landed on one
/// torso. **The draw in both columns**; every recording made before `RULE`
/// version 95 and `MERCS_TORSO_DRAW=salted` the roll. See
/// `mercs_sim::torso_draw`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TorsoDraw {
    /// This project's roll from the tick. Every recording made before
    /// `RULE` version 95.
    Salted,
    /// Both builds': one draw off the shared stream. Both columns'.
    Drawn,
}

/// **Whether a weapon whose muzzle hangs under a thrown part fires on**
/// (`RULE` version 95's second column, ADR 0167; round nine's
/// vehicle-muzzles): both builds disable a weapon only through the section
/// it is assigned to, so bet3's and bet4's SRM Carrier fires its left SRM 6
/// and its machine gun on from where its turret was. **Destroyed with the
/// part in both columns** (the owner's word, 2026-11-06); every recording
/// made before the column and `MERCS_THROWN_MUZZLES=fire` fire on. See
/// `mercs_sim::thrown_muzzles`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThrownMuzzles {
    /// Both builds': the weapon fires on. Every recording made before
    /// `RULE` version 95's second column.
    FireOn,
    /// The owner's: the weapon goes with the part. Both columns'.
    Destroyed,
}

/// **Where a weapon in a location its chassis authors no muzzle for fires
/// from** (`RULE` version 97, ADR 0177; round eleven's muzzle-rule): both
/// builds never fire it (a null muzzle), this project fired it from the
/// stand-in height. **Its side pair's muzzle, else the aim node, in both
/// columns** (the owner's "Yes.", 2026-11-07); every recording made before
/// 97 and `MERCS_MISSING_MUZZLES=stand-in` fire from the stand-in. See
/// `mercs_sim::missing_muzzles`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MissingMuzzles {
    /// This project's rule before 97: the stand-in height on the centre
    /// line. Every recording made before it.
    StandIn,
    /// The owner's: its side pair's muzzle, else the aim node. Both
    /// columns'.
    Borrowed,
}

/// **Which body location a weapon is mounted in, by the original's `MEK`
/// join** (`RULE` version 98, ADR 0178; round eleven's mek-join): both
/// builds scan every location's twelve critical codes with no break, so
/// the last location holding a weapon's code wins, and store a leg weapon
/// as its side torso; this project took the first, and a leg as itself.
/// **The original's join in both columns** (the owner's "Yes",
/// 2026-11-07); every recording made before 98 and
/// `MERCS_MEK_JOIN=first` take the first match. Five of the archive's
/// 1,370 weapon records move (the Naga Prime's two Arrow IVs, the
/// CPLT-C3's left one, the ASN-101 Assassin's two small lasers). See
/// `mercs_sim::mek_join`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MekJoin {
    /// This project's join before 98: the first location holding the code,
    /// a leg weapon in its leg. Every recording made before it.
    FirstMatch,
    /// Both original builds': the last location holding the code, a leg
    /// weapon stored as its side torso. Both columns'.
    Original,
}

/// **Whether the drive feels the slope it walks on** (`RULE` version 99, ADR
/// 0174; round eleven's slope-pull): the 8-bit build's slope term rounds to
/// zero at every playable frame rate and the 16-bit build's hangs on it.
/// **Gravity's pull along the heading's slope, fought by the drive's
/// half-second response, in both columns** (the owner's "Yes for both
/// Enhanced and Classic.", 2026-11-07); every recording made before 99 and
/// `MERCS_SLOPE_PULL=level` walk level. See `mercs_sim::slope_pull`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SlopePull {
    /// This project's rule before 99, the 8-bit build's: no pull. Every
    /// recording made before it.
    Level,
    /// The owner's: the pull past the original's 7.2-degree limit (the
    /// map's where its planet sets one). Both columns'.
    Pulled,
}

/// **Whether a guided missile leads its target** (`RULE` version 100, ADR
/// 0199; round twenty-two's item 15, the owner's "Enhanced leads the
/// target"): both builds' seeker is pure pursuit with a weak pull, so a
/// locked missile lags a Mech crossing its line and passes behind it (none
/// of 360 landed at 14.5 m/s square across, in either preset). **Enhanced's
/// column leads**: every guided shot, the AI's too, steers at where its
/// target will be when it arrives (the target's velocity times the
/// missile's range over its closing speed), the pull and the let-go
/// unchanged; **Classic's keeps the original's pursuit**, as does every
/// recording made before `RULE` version 100 and `MERCS_MISSILE_LEAD=pursuit`.
/// See `mercs_sim::missile_lead`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MissileLead {
    /// Both builds': the seeker steers at the target where it is. Classic's
    /// column, and every recording made before `RULE` version 100.
    Pursuit,
    /// The departure: the seeker steers at where the target will be when
    /// the missile arrives. Enhanced's column.
    Lead,
}

/// **Whose bursts the effect spawner's crowd counts for the splash**
/// (`RULE` version 101, ADR 0204; round twenty-two, the owner's "Several
/// launchers fired together should actually stack up correctly, not do
/// less than their sum in enhanced mode"): both builds' spawner refuses a
/// fourth live burst of one effect within 5 m whoever fired it, and a
/// refused burst's splash never lands, so launchers fired together did less
/// than their sum (two LRM 10s 75.5 a volley in a fight, each alone 51.0).
/// **Enhanced's column counts each launcher's own**: the picture is the
/// original's, and each launcher's splash is what it would be fired alone,
/// so a volley adds up and every launcher alone is unchanged; **Classic's
/// keeps the original's one crowd**, as does every recording made before
/// `RULE` version 101 and `MERCS_SPLASH_CROWD=shared`. See
/// `mercs_sim::splash_crowd`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SplashCrowd {
    /// Both builds': one crowd of every live burst of an effect, whoever
    /// fired it. Classic's column, and every recording made before `RULE`
    /// version 101.
    Shared,
    /// The departure: each launcher's splash counted among its own, as if
    /// it fired alone. Enhanced's column.
    PerLauncher,
}

/// **How a standing box collider turned off the world's axes is measured**
/// (`RULE` version 102, ADR 0203; the owner's "Classic too", "Yes, the
/// campaign too" and, after the census, "Standing 26 now, moving later"):
/// both original builds box a kind-0 or kind-1 node by its turned vertices'
/// world box, so a piece turned off the world's axes stops shots and holds
/// a Mech up over the whole axis-aligned box round it, an invisible floor
/// and wall beside it (FREB's bridge decks up to 29.5 m, the campaign's 26
/// standing pieces in 8 scenes 1 to 15 m). **Its own frame's box in both
/// columns**: the box along the node's own axes, which it draws. A box a
/// path task moves keeps its world box under either (a later step). Every
/// recording made before 102 and `MERCS_TURNED_BOXES=world` keep the world
/// box. See `mercs_app::turned_boxes`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TurnedBoxes {
    /// Both builds': the world box of the turned vertices. Every recording
    /// made before `RULE` version 102.
    World,
    /// The departure: the box along the node's own axes, the piece it
    /// draws. Both columns'.
    OwnFrame,
}

/// **What a shot under the floor plane meets where no surface is within
/// the support's band** (`RULE` version 104, ADR 0210; the owner's
/// "Enhanced only, RULE 104"): both builds' ground test asks the banded
/// support query under a shot below `y = 0` and, with nothing within 10 m
/// of it, takes the floor plane at `y = 0`, so under Enhanced's relief a
/// shot leaving tubes over a basin more than 10 m deep dies at the plane a
/// tick or a few after launch (the LRMs that burst at the tubes on
/// `wol1scn1`). **The relief in Enhanced's column**: the relief's own
/// height under the shot there. Classic has no relief, so its column keeps
/// the plane and changes nothing. Every recording made before 104 and
/// `MERCS_SHOT_GROUND=plane` keep the plane. See `mercs_sim::shot_ground`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShotGround {
    /// Both builds': the floor plane where nothing is in band. Classic's
    /// column, and every recording made before `RULE` version 104.
    Plane,
    /// The departure: the relief's own height under the shot where nothing
    /// is in band. Enhanced's column.
    Relief,
}

/// **What an actor's ground is where no surface is within the support's
/// band of it** (`RULE` version 105, ADR 0212; the owner's checklist 25
/// note on `out4scn1`, a Mech left "vertically offset" after skating with
/// its jump jets into the air): both builds' physical update asks the
/// banded support query under an actor at its own height and, with nothing
/// within 10 m of it, takes the floor plane at `y = 0`, so under Enhanced's
/// relief an actor in the air over a basin more than 9 m deep is caught
/// standing on the plane, 9 to 15 m over the drawn ground. **The relief in
/// Enhanced's column**: the relief's own height under the actor there, so
/// it falls to the ground. Classic has no relief, so its column keeps the
/// plane and changes nothing. Every recording made before 105 and
/// `MERCS_ACTOR_GROUND=plane` keep the plane. See `mercs_sim::actor_ground`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActorGround {
    /// Both builds': the floor plane where nothing is in band. Classic's
    /// column, and every recording made before `RULE` version 105.
    Plane,
    /// The departure: the relief's own height under the actor where
    /// nothing is in band. Enhanced's column.
    Relief,
}

/// **Where a chassis's root stands over its own origin in plan** (`RULE`
/// version 106, ADR 0213; the owner's checklist 25 note on the DC dropship
/// of `out3scn1` and `out4scn1`, and his word: "TURRETE can be moved to it's
/// origin, classic too. It's likely a bug"): the DropShip emplacement
/// `TURRETE` authors its root 93 m from its own origin in plan, so its
/// hull, its volume and its muzzles stood that far from where it is
/// spawned, marked and locked. **On its origin in both columns.** Every
/// other chassis is as authored under either value. Every recording made
/// before 106 and `MERCS_CHASSIS_ROOTS=authored` keep the archive's. See
/// `mercs_sim::chassis_roots`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChassisRoots {
    /// As the archive authors every root: every recording made before
    /// `RULE` version 106.
    Authored,
    /// The owner's correction: the DropShip emplacement's root over its
    /// origin. Both columns.
    OnOrigin,
}

/// **What a rule-taken AI state entry does** (`RULE` version 107, ADR 0214;
/// the owner's checklist 27: on `myb1scn1` the escort Dragon "stands still
/// and doesn't proceed to the next nav point, blocking progress on the
/// mission"): both builds' entry clears the actor's saved excursion and
/// expands the selector `0x2100` to its group's home, and this project's
/// did neither, so an actor attacked in a fight kept a saved state that
/// refused its next order, and a recon leader that won a fight was sent to
/// a target that named nothing. **Recovered in both columns**: it is the
/// original's own behaviour, read again from both builds. Every recording
/// made before 107 and `MERCS_AI_ENTRY=held` keep the entry before. See
/// `mercs_sim::state_entry`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StateEntry {
    /// The saved slot kept, `0x2100` a handle that names nothing: every
    /// recording made before `RULE` version 107.
    Held,
    /// Both builds': the saved slot cleared, `0x2100` the group's home.
    /// Both columns.
    Recovered,
}

/// **Whether the terrain sheets a scene holds over its floor are set down**
/// (`RULE` version 108; the owner's checklist 27: "A few of myb1scn1's
/// mountains (especially g-marker) are raised a bit too high above the
/// ground relief ... (same likely goes for the originals in classic)", and
/// his "Yes" in checklist 28): the archive places some sheets wholly over
/// their scene's floor (the out maps' range G 0.43 m up on med1scn1 and
/// myb1scn1, sur1scn1's six hills 0.28 m), and both builds draw and stand a
/// Mech on them so. **Set down in both columns**, the owner's correction:
/// each group of touching sheets within a metre of the floor moved down to
/// the authors' own centimetre. Every recording made before 108 and
/// `MERCS_SHEET_FLOATS=authored` keep the archive's placing. See
/// `mercs_app::sheet_floats`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SheetFloats {
    /// As the archive places them: both builds', and every recording made
    /// before `RULE` version 108.
    Authored,
    /// The owner's correction: each floating group of sheets set down onto
    /// its floor. Both columns.
    SetDown,
}

/// **Whether a flying scripted path holds a margin over the terrain under
/// it** (`RULE` version 109, ADR 0220; the owner's checklist 30: on
/// `dou1scn1` "the dropship flies directly through the mountains, that may
/// be it's path in the original game, but we'll need to fix it for the
/// enhanced version and possibly classic as well, as it reads like a bug",
/// and his answers "General rule" and "Classic too"): a type 5 path task
/// writes its path's point to its node with no ground query, in both
/// builds, so a path authored through a terrain sheet is flown through it
/// (`dou1scn1`'s carrier for 25 s, `dom1scn1`'s, `lut4scn1`'s first
/// fighter). **Held in both columns**, the owner's correction: each path
/// that flies is lifted over the terrain sheets under its footprint by the
/// clearance its own points were given, up to 20 m, eased in and out.
/// Every recording made before 109 and `MERCS_PATH_CLEARANCE=authored`
/// keep the authored path. See `mercs_sim::path_clearance`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PathClearance {
    /// The path's own point, through whatever stands there: both builds',
    /// and every recording made before `RULE` version 109.
    Authored,
    /// The owner's correction: a path that flies holds a margin over the
    /// terrain under it. Both columns.
    Held,
}

/// **Where a height-pinned actor and an emplacement rest** (`RULE` version
/// 110, ADR 0221; the owner's checklist 35, his "RULE 110, Enhanced" and
/// "Settle in the sim, Enhanced"): on `mcc5scn1` a STUKA (raw class 2, its
/// height its class's) over a relief basin is left unsupported by `RULE`
/// 105's relief ground, builds a fall it never takes and is killed by it as
/// one landing; on `mcc3scn1` the artillery stand 0.79 m over the butte,
/// where their markers put them. **Settled in Enhanced's column**: a
/// height-pinned actor stands on the plane, as both builds stand it, and
/// each emplacement within 10 m over its surface or 1 m under it is set on
/// it at the start. Classic keeps both builds' rule. Every recording made
/// before 110 and `MERCS_ACTOR_REST=before` keep it. See
/// `mercs_sim::actor_rest`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActorRest {
    /// Both builds': a pinned actor asks the flight's ground, an
    /// emplacement stays at its marker's height. Classic's column, and every
    /// recording made before `RULE` version 110.
    Before,
    /// The owner's corrections: a pinned actor on the plane, an emplacement
    /// set on its surface. Enhanced's column.
    Settled,
}

/// **How sharply a guided missile turns** (`RULE` version 111, ADR 0226;
/// the owner, 2026-12-04: "reducing missile maneuverability just enough that
/// a mech using it's jump jets can successfully juke an incoming stream of
/// LRMs or an ARROW IV warhead", Enhanced only, every guided missile but
/// the Streaks). **Sluggish in Enhanced's column**: the seeker's pull on
/// every guided shot but a Streak's scaled by a gain below one. Classic
/// keeps both builds' seeker, and so does every recording made before 111
/// and `MERCS_MISSILE_AGILITY=recovered`. See `mercs_sim::missile_agility`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MissileAgility {
    /// Both builds' seeker. Classic's column, and every recording made
    /// before `RULE` version 111.
    Recovered,
    /// The seeker's pull scaled down for every guided shot but a Streak's.
    /// Enhanced's column.
    Sluggish,
}

/// **The anti-missile system** (`RULE` version 112, ADR 0227; the owner,
/// 2026-12-04: "We do need to recover the AMS behaviour for as the original
/// does it, (classic and enhanced) and tune for enhanced"). Both builds'
/// `AMS` and `cAMS` fire by themselves at a closing missile and roll each
/// one once for a shot-down distance; this project fired them as an
/// ordinary gun, which stopped nothing. **Recovered in Classic's column**,
/// the original's odds; **tuned in Enhanced's**, the owner's per missile.
/// Every recording made before 112 keeps this project's gun
/// (`MERCS_AMS=absent`). See `mercs_sim::anti_missile`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AntiMissile {
    /// This project before `RULE` version 112: an `AMS` mount is an
    /// ordinary gun no key selects, and nothing intercepts a missile.
    Absent,
    /// Both builds' interceptor and odds. Classic's column.
    Recovered,
    /// The interceptor with Enhanced's odds per missile. Enhanced's column.
    Tuned,
}

/// **How a standing slender box collider is measured** (`RULE` version 113,
/// ADR 0234; the owner's flight of `mou1scn1`, 2026-12-06: "the collision
/// volumes around the disk itself seem to be a bit janky", and to the fix:
/// "We'll fix it for enhanced and classic"): both builds box a kind-0 or
/// kind-1 node by its vertices' world box, so the dish's four arms, thin
/// sloped slabs, collide as the whole box round each slope: a wall in the
/// open air beside the drawn arm, a floor up to 215 m over its drawn top, a
/// volume every shot under the arm stops in. **Its drawn triangles in both
/// columns** for a piece whose closed mesh's hull fills less than 4 per cent
/// of its box (the census: the four arms, nothing else). Every recording
/// made before 113 and `MERCS_SLENDER_BOXES=boxed` keep the world box. See
/// `mercs_app::slender_boxes`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SlenderBoxes {
    /// Both builds': the world box of its vertices. Every recording made
    /// before `RULE` version 113.
    Boxed,
    /// The departure: a slender piece collides as its drawn triangles and
    /// is stood on by its upward ones. Both columns'.
    Drawn,
}

/// **Whether a scripted ground vehicle rests on the relief** (`RULE` version
/// 114, ADR 0235; the owner's checklist of 2026-12-06, of `bet2scn1`: "the
/// armoured cars are under the terrain relief, similar to other scripted
/// vehicle paths in other missions, we need to override this so that they
/// always sit on top of the terrain relief, not on the original ground-plane
/// layer"): a path task writes its authored point with no ground query, so
/// under Enhanced's relief a vehicle that drives on the plane drives under
/// the hills (bet2's cars 19.35 m, med1's trucks 67.94 m) and floats over
/// the basins. **Enhanced's column rests it on the relief**, raised and
/// pitched and rolled to it where it rides the open plane; Classic has no
/// relief and keeps the path. Every recording made before 114 and
/// `MERCS_PATH_GROUND=authored` keep the path. See `mercs_sim::path_ground`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PathGround {
    /// Both builds': the path's own point. Classic's column and every
    /// recording made before `RULE` version 114.
    Authored,
    /// The departure: a path that drives rests on the relief. Enhanced's
    /// column.
    OnRelief,
}

/// **Whether a guided missile's lead takes the ground's rise under a target
/// walking on it** (`RULE` version 115, ADR 0236; the owner's checklist of
/// 2026-12-06, of `mou1scn1`: "our Missile trackers don't properly compensate
/// for targets that are traversing up or down a slope and so the seeking
/// behaviour either over or undershoots targets in this scenario"): a Mech
/// on the ground has no vertical velocity (its height is snapped to the
/// ground each update), so Enhanced's lead (`RULE` 100) steered at the height
/// it stood at and met a walker on a 35 degree slope 5 to 11 m under or over
/// from 400 m. **Enhanced's column leads it by the rise of the face it walks
/// on**; Classic's seeker is the original's pursuit, which reads no velocity.
/// Every recording made before 115 and `MERCS_LEAD_RISE=level` keep the
/// integration's velocity. See `mercs_sim::lead_rise`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LeadRise {
    /// Both builds' velocity: the integration's, level for an actor on the
    /// ground. Classic's column and every recording made before `RULE`
    /// version 115.
    Level,
    /// The departure: an actor on the ground is led by the rise of the face
    /// it walks on. Enhanced's column.
    Ground,
}

/// **Whether an AI Mech keeps off the path of a ground vehicle it attacks**
/// (`RULE` version 116, ADR 0237; the owner's checklist of 2026-12-06, of
/// `tra3scn1`: "ensuring that Dead-Eye keeps a minimum distance away from the
/// path the trucks are moving on so that he doesn't comedically trample and
/// walk on top of the trucks as he's destroying them", and "Dead-eye's
/// standoff from the trucks can be an enhanced and classic fix"): arm 0 asks
/// for the unstick once its target is inside 45 m (`0x100636B6`), a charge
/// flat out at it, and a hover truck's box is low enough to walk onto, so
/// Dead-Eye ran each truck down and stood on it. **Both columns keep him
/// beside the path**: no charge at a static a path task carries along the
/// ground, and his legs walk to a place at least 30 m off its line on his own
/// side while the torso fires. Every recording made before 116 and
/// `MERCS_PATH_KEEP_OFF=charge` keep the charge. See
/// `mercs_sim::path_keep_off`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PathKeepOff {
    /// Both builds' unstick: the charge at the vehicle. Every recording made
    /// before `RULE` version 116.
    Charges,
    /// The departure: no charge, a place beside the path. Both columns'.
    Beside,
}

/// **Whether a destroyed Mech with nothing left on it is a target** (`RULE`
/// version 117, ADR 0238; the owner's checklist of 2026-12-06, of
/// `rec1scn1`: "it seems the hitbox of a destroyed mech can still be present
/// and block shots aimed at a mech behind the position of the destroyed
/// mech, despite it being long gone", and "Yes, classic too for the
/// destroyed mech's hit volume"): a wreck kept its whole intact chassis box
/// as a target until the mission ended, after every part had been thrown off
/// and nothing of it was drawn. **Both columns pass it**: a destroyed actor
/// whose scatter list is wholly thrown is no target for shots, the aim ray,
/// the AI's line test or the net's hit views; the movers still run into it.
/// Every recording made before 117 and `MERCS_STRIPPED_WRECK=box` keep the
/// box. See `mercs_sim::stripped_wreck`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StrippedWreck {
    /// The whole box stays a target until the wreck is scattered. Every
    /// recording made before `RULE` version 117.
    WholeBox,
    /// The departure: no target once every node is thrown. Both columns'.
    NoTarget,
}

/// **Whether an AI pilot of the leading kind leads its target** (`RULE`
/// version 118, ADR 0240; the owner's checklist 3, "Yes", to "the AI does not
/// lead its guns at all"): a recovery. The original's firing dispatcher
/// (`0x10005370`) runs a **leading** aim routine (`0x100053AF`) for an actor
/// whose pilot record marks it (records 6 and 8; none on EASY): the torso
/// pans at where the target will be when the shot arrives (the lead
/// `0x10005CAA`, the one the HUD's marker ports), and it fires only with its
/// bearing within one degree of that point. **Both columns lead**, and from
/// `RULE` version 127 (the owner on checklist 4: "Yes, the 8-bit build's tilt
/// is good") **both take the led pitch, as the 8-bit build does**; Classic's
/// column followed the 16-bit build from 118 to 126 (the target's own pitch,
/// the led one only in the window's test), which a recording made then and
/// `MERCS_AI_LEAD=bearing` keep. Every recording made before 118 and
/// `MERCS_AI_LEAD=off` aim at the target. See `mercs_sim::ai_lead`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AiLead {
    /// Every pilot aims at its target, ten degrees each way: every
    /// recording made before `RULE` version 118.
    Unled,
    /// The 16-bit build's leading routine: the pan and the bearing's
    /// one-degree window by the led point, the tilt by the target's own
    /// pitch. Classic's column from `RULE` version 118 to 126.
    Bearing,
    /// The 8-bit build's: the tilt by the led pitch too. Enhanced's column,
    /// and Classic's from `RULE` version 127.
    BearingAndPitch,
}

/// **Whether an AI pilot whose record has a mode fires through the group
/// trigger** (`RULE` version 119, ADR 0241; the owner's checklist 3 of
/// tra3scn1: Dead-Eye "never fires his medium lasers"): a recovery. An AI
/// pilot whose record has a mode (records 2, 3 and 4; the ones the weapon
/// choice sends to the alpha strike) presses control byte `+0x27`, the
/// current group's trigger (`0x10005540`, `0x100057BE`): on a fire tick
/// `0x1006D4F2` opens the cycle of every ready weapon of the cursor's group,
/// not the cursor's alone. **Both columns**. Every recording made before 119
/// and `MERCS_AI_GROUP_FIRE=cursor` fire the cursor's slot only. See
/// `mercs_sim::ai_group_fire`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AiGroupFire {
    /// Every AI pilot fires the cursor's slot only: every recording made
    /// before `RULE` version 119.
    Cursor,
    /// A pilot whose record has a mode fires every ready weapon of the
    /// cursor's group. Both columns.
    Group,
}

/// **How a standing boxed piece whose drawn shells are sealed is measured**
/// (`RULE` version 120, ADR 0242; the owner, of the pieces whose boxes hold
/// floor a Mech is stopped on with nothing drawn: "Alright, we'll set that up
/// as a task for later", and "Yes" to it on checklist 3): both builds box a
/// kind-0 or kind-1 node by its vertices' world box, so a DropShip, a closed
/// dome on nine legs, stops a Mech on its whole 83 by 80 m box, the 3,900 m2
/// under the dome with it. **Its drawn triangles in both columns** for a
/// piece whose every shell is sealed (each boundary loop at the box's floor
/// or inside another sealed shell) and whose box holds a wide floor with
/// nothing drawn over it. Every recording made before 120 and
/// `MERCS_SEALED_BOXES=boxed` keep the world box. See
/// `mercs_app::sealed_boxes`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SealedBoxes {
    /// Both builds': the world box of its vertices. Every recording made
    /// before `RULE` version 120.
    Boxed,
    /// The departure: a sealed piece collides as its drawn triangles and is
    /// stood on by its upward ones. Both columns'.
    Drawn,
}

/// **Whether a scripted craft that lands comes to rest on the ground**
/// (`RULE` version 121, ADR 0243; the owner's "Yes" on checklist 3 to the
/// shot-down hull and wing that rest under the relief, which the diagnosis
/// found where a player sees it in rec2scn1's DropShips): a one-shot path
/// task ends past its last point but one, the eased node 4.4 to 4.9 m short
/// of its last point (both builds'), and Enhanced's relief stands the
/// ground up to 13 m over the plane it was authored on, so two of rec2's
/// four ships hang 4.4 to 7.0 m in the air and two stand 3.5 to 8.6 m in
/// the ground. **Enhanced's column lets such a craft down (or lifts it)**
/// after its task has ended until its base stands on the highest ground
/// under it, and **Classic's does too from `RULE` version 128** (the owner on
/// checklist 4, "Yes", a departure he chose for Classic); Classic kept both
/// builds' end from 121 to 127. Every recording made before 121, a Classic
/// one made before 128 and `MERCS_LANDING=hover` keep it. See
/// `mercs_sim::path_ground`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Landing {
    /// Both builds': the craft stays where its task ended. Classic's column
    /// before `RULE` version 128 and every recording made before 121.
    Hover,
    /// The departure: a craft whose path ends coming down near the ground
    /// comes to rest on it. Enhanced's column, and Classic's from `RULE`
    /// version 128.
    OnGround,
}

/// **How wide a floor a sealed piece's box must hold to collide as it is
/// drawn** (`RULE` version 122, ADR 0244; the owner, of `RULE` 120's next
/// step on checklist 4: "Go on."): `RULE` 120 drew a sealed piece whose box
/// holds 5,000 m2 of floor with nothing drawn over it (the DropShips, two
/// mounds), and boxed the rest. **The lowered threshold in both columns.**
/// Every recording made before 122 and `MERCS_SEALED_BOXES=5000` keep
/// `RULE` 120's. See `mercs_app::sealed_boxes`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SealedFloor {
    /// `RULE` 120's: 5,000 m2. Every recording made before `RULE` version
    /// 122.
    Wide,
    /// The departure: the lowered threshold. Both columns'.
    Lowered,
}

/// **How a standing boxed piece with an opening in the air is measured**
/// (`RULE` version 123, ADR 0245; the owner, of `RULE` 120's next step on
/// checklist 4: "Go on."): both builds box a kind-0 or kind-1 node by its
/// vertices' world box, and `RULE` 120 draws only a piece whose every shell
/// is sealed. **Its drawn triangles in both columns** for a piece with an
/// opening in the air that this rule selects, each triangle of an open shell
/// stopping a shot and a Mech from either side. Every recording made before
/// 123 and `MERCS_OPEN_BOXES=boxed` keep the world box. See
/// `mercs_app::open_boxes`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OpenBoxes {
    /// Both builds': the world box of its vertices. Every recording made
    /// before `RULE` version 123.
    Boxed,
    /// The departure: a selected piece with an opening collides as its drawn
    /// triangles. Both columns'.
    Drawn,
}

/// **An AI Mech in the charge or the unstick backs away as the original's
/// does** (`RULE` version 124, ADR 0246; the owner of sig2scn1 on checklist
/// 4: "the kit fox seems to charge directly into the player's mech"): a
/// recovery in both columns. Arms 8 and 10 set the drive's reverse byte
/// (`+0x30`) at initialisation and their teardown clears it; both builds'
/// Mech then walks backward from its target at half speed, still facing it.
/// This project kept the byte on the manoeuvre and never set the AI's reverse
/// input, so the two arms drove forward flat out at the target. Every
/// recording made before 124 and `MERCS_AI_BACKOFF=forward` drive forward.
/// See `mercs_sim::ai_backoff`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AiBackoff {
    /// The rule before 124: the manoeuvre's reverse byte reaches no drive,
    /// so the charge and the unstick drive forward at the target.
    Forward,
    /// `RULE` 124 as built: the drive reverses on the update the manoeuvre
    /// sets its byte and stops on the update it clears it. Both columns'
    /// from 124 to 129, and every recording made then; the lever's
    /// `at-once`.
    Reverse,
    /// **The original's: the drive reverses once the Mech's walk cycle
    /// reaches its reverse node** (`RULE` version 130, ADR 0256; the owner
    /// on checklist 5, D3: "Seems to be good, but we should recover that if
    /// we can also"): the gait selector asks for the reverse gait while the
    /// byte is held, and the drive halves and negates only once the cycle's
    /// own state is 2, so the Mech drives on at its target for the cycle's
    /// window (a Kit Fox 66 to 364 ticks) and backs away after the byte
    /// clears until the reverse loop exits. An AI actor with no walking cycle
    /// (a vehicle or aircraft resource) never reverses. Both columns'.
    Cycle,
}

/// **Arm 0 stands off by the pilot's record** (`RULE` version 125, ADR 0247;
/// after the owner's sig2scn1 flight on checklist 4): a recovery in both
/// columns. Both builds copy the pilot record's `+0x04` into the actor's
/// `+0x1FE` once (16-bit `0x100082AD`, 8-bit `0x1000530B`) and put 15,000 in
/// its place where the record gives 0 (`0x10062A9A`; `0x10049142`); arm 0
/// alone reads it. This project closed every actor's arm 0 to 15,000. Every
/// recording made before 125 and `MERCS_AI_STANDOFF=flat` keep 15,000. See
/// `mercs_sim::ai_standoff`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AiStandoff {
    /// The rule before 125: every actor's arm 0 closes to 15,000.
    Flat,
    /// The original's: the pilot record's distance, 15,000 where it is 0.
    /// Both columns'.
    Record,
}

/// **A flying craft named in the route table flies its leg through the
/// table's waypoints** (`RULE` version 126, ADR 0248; the owner on checklist 4
/// after sig3scn1: "the pirate dropship on sig3scn1 scrapes along the canyon
/// wall on it's way to Nav Alpha ... get it to fly a bit higher and properly
/// in the middle of the canyon"): both builds fly an AI craft straight at its
/// goal, and sig3scn1's DropShip (actor slot 1, DROPZ) cuts a wing through the
/// canyon's rock for 12.9 s of its cruise (17.6 s in the original's own
/// canyon). **Enhanced's column flies a craft the table names through its
/// row's waypoints, in order, before it takes up its own pursuit of the
/// goal**; Classic keeps the original's straight line. Every recording made
/// before 126 and `MERCS_CRAFT_ROUTES=straight` keep it. See
/// `mercs_sim::craft_routes`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CraftRoutes {
    /// Both builds': straight at the goal. Classic's column and every
    /// recording made before `RULE` version 126.
    Straight,
    /// The departure: a craft the route table names flies its row's
    /// waypoints first. Enhanced's column.
    Routed,
}

/// **The player's group keys, `;` and the trigger promoted under group fire
/// sweep every ready weapon of the group** (`RULE` version 129, Classic's
/// column; the owner on checklist 4, D4: "Sounds like we should change it"):
/// in both builds a group key selects into its group and opens the cycle of
/// every member whose slot is ready (`0x1006CFF2`, `0x1006D4F2`), `;` and the
/// promoted trigger do the same for the cursor's group, a held key sustains
/// only the repeating classes, and the release steps the cursor. The port
/// fired one weapon a press and stepped the cursor on the press under both
/// presets. **Classic's column sweeps as the original's do**; Enhanced keeps
/// the walk it flies. Every recording made before 129 and
/// `MERCS_GROUP_KEYS=walk` keep the walk. See `mercs_sim::group_keys`.
///
/// **`RULE` 133 gives the byte a third value** (the owner on checklist 6,
/// D3: "Recover it in classic."; D4: "One cursor under classic only is fine
/// I think, we'll see how it lands and then decide."; ADR 0260): the sweep
/// with the original's chain trigger (a press fires the cursor's weapon only
/// if it is ready at the press, else the busy sound `0x15D`; the release
/// steps the cursor) and **one weapon cursor**, the simulation's, which the
/// trigger fires, the group keys select, the number keys and Tab write and
/// every HUD reads. Classic's column from 133; a Classic career saved at
/// 129 to 132 moves to it, a recording does not.
///
/// **`RULE` 134 gives the byte a fourth value** (the owner on checklist 8,
/// block 1, flying 133 in the Atlas: "one weapon is fired at a time and
/// marched through with each click of that weapon group's fire button, they
/// should only fire together in group fire mode."; ADR 0266): 133's chain
/// trigger and one cursor, and **a group's fire button follows the chain
/// fire and group fire toggle**: under chain fire a group key selects into
/// its group and acts as the original's chain trigger on it, one weapon a
/// press, the group marched through press by press; under group fire the
/// whole group together, as 129's sweep. `;` and the trigger as 133's. In
/// the original the group keys sweep under either state and the trigger
/// follows the toggle (lane read-chain, 2026-12-09): a departure only in
/// which button carries the trigger's behaviour, his fire buttons here
/// being the group keys. Classic's column from 134; a Classic career saved
/// at 129 to 133 moves to it, a recording does not.
///
/// **`RULE` 135 gives the byte a fifth value, Enhanced's** (the owner,
/// 2026-12-09, of 134: "Our current behaviour for cycling through weapons in
/// a group under chain fire mode is preferable. ... could we have a key for
/// fire-mode toggle of the selected group and have it reflected in the
/// weapon group selection number squares as it is in Mechwarrior 5
/// perhaps? That would be a good solution for enhanced mode."; ADR 0267):
/// the walk, with **each weapon group in chain fire or group fire by
/// itself**, the toggle acting on the selected weapon's group and the
/// Enhanced HUD's group squares showing each group's mode. Enhanced's
/// column from 135; an Enhanced career saved at 129 to 134, which stored
/// the walk as its column, moves to it, a recording does not.
/// `MERCS_GROUP_KEYS=walk` (or `mech`) keeps the one toggle for the whole
/// Mech.
///
/// **`RULE` 137 gives it a sixth value, Enhanced's** (the owner on checklist
/// 9, block 8: "group 1 is on group fire, the player is holding down left
/// click to keep all weapons in group 1 firing constantly, and then they
/// also press fire for weapon group 2 ... weapon group 1 should continue
/// firing and weapon group 2 (in either group fire or chain fire mode, as it
/// is currently set) should then also fire"; ADR 0272): 135's modes with
/// **every held group key firing its own group in its own mode**, whatever
/// other keys are held. Enhanced's column from 137; an Enhanced career saved
/// at 135 or 136, which stored 135's modes as its column, moves to it, a
/// recording does not. `MERCS_GROUP_KEYS=groups` keeps 135's.
///
/// **`RULE` 142 gives it a seventh value, Enhanced's** (tester feedback item
/// 29, as in MechWarrior Online and MechWarrior 5; ADR 0282): 137's keys
/// with **a weapon in several groups or in none**, set from a grid cursor
/// (weapon and group) in flight and in the Mechlab. Enhanced's column from
/// 142; an Enhanced career saved at 137 to 141, which stored 137's keys as
/// its column, moves to it, a recording does not. Classic keeps one group a
/// weapon, as the original. `MERCS_GROUP_KEYS=together` keeps 137's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GroupKeys {
    /// The port's before 129: one weapon a press, the cursor stepped on the
    /// press (and `MERCS_GROUP_FIRE`'s volley under group fire), one toggle
    /// for the whole Mech. Enhanced's column to 134, every recording made
    /// before `RULE` version 129 and `MERCS_GROUP_KEYS=walk`.
    Walk,
    /// The original's group keys: every ready weapon of the group opens at
    /// the press; the number keys' cursor beside the group keys' own.
    /// Classic's column from 129 to 132 and `MERCS_GROUP_KEYS=sweep`.
    Sweep,
    /// The sweep, the original's chain trigger and one cursor (`RULE` 133).
    /// Classic's column at 133 and `MERCS_GROUP_KEYS=cursor`.
    Cursor,
    /// 133's chain trigger and one cursor, a group key following the
    /// toggle: the trigger's one weapon a press under chain fire, the whole
    /// group under group fire (`RULE` 134). Classic's column.
    Toggle,
    /// The walk with a chain fire or group fire mode a weapon group, the
    /// toggle acting on the selected weapon's group (`RULE` 135). Enhanced's
    /// column at 135 and 136 and `MERCS_GROUP_KEYS=groups`.
    Groups,
    /// 135's modes, every held group key firing its own group in its own
    /// mode whatever other keys are held (`RULE` 137). Enhanced's column
    /// from 137 to 141 and `MERCS_GROUP_KEYS=together`.
    Together,
    /// 137's keys with a weapon in several groups or in none, set from a
    /// grid cursor (`RULE` 142). Enhanced's column.
    Shared,
}

/// **How wide a floor a piece with an opening in the air must hold to
/// collide as it is drawn** (`RULE` version 131, ADR 0257; the owner on
/// checklist 5, D5, of `RULE` 123's next families: "Go on."): `RULE` 123 drew
/// a piece with an opening whose box holds 2,000 m2 of free floor (the tanks
/// on legs) and boxed the rest. **The lowered threshold in both columns**
/// (`gra1scn1`'s piers). Every recording made before 131 and
/// `MERCS_OPEN_BOXES=2000` keep `RULE` 123's. See `mercs_app::open_boxes`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OpenFloor {
    /// `RULE` 123's: 2,000 m2. Every recording made before `RULE` version
    /// 131.
    Wide,
    /// The departure: the lowered threshold. Both columns'.
    Lowered,
}

/// **What Classic's AI avoidance probes at a piece drawn open** (`RULE`
/// version 132, Classic's column, ADR 0258): `RULE` 123 (and 131) draw a piece
/// with an opening in the air as its triangles for a shot, a Mech's sweep and
/// an AI's probe alike. Classic's level probe runs at the feet, and a drawn
/// wall whose lowest edge is at the feet is not met by it (lane tanks-ai,
/// 2026-12-08: the Panther pushes at `S_BLPGTB`'s central block for 93 s,
/// where with the box it went round). **Classic's column probes such a piece
/// as its old box**, as the original's AI steered round the box; the player
/// and a shot still meet it as drawn. Enhanced's column probes the drawn
/// piece (its raised ground probe sees the wall). Every recording made
/// before 132 and `MERCS_OPEN_PROBE=drawn` probe the drawn piece. See
/// `mercs_sim::open_probe`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OpenProbe {
    /// The probe meets the drawn piece, as the shot does. Enhanced's column
    /// and every recording made before `RULE` version 132.
    Drawn,
    /// The probe meets the piece's old box. Classic's column.
    Boxed,
}

/// **Whether a net game's bot turns on a human pilot who hits it** (`RULE`
/// version 136, both columns, ADR 0268; the owner on checklist 8, item 32:
/// "perhaps they should prioritize players over other bots if a player opens
/// fire on them"). In a net game every world actor's own allegiance is the
/// same, so the original's reactive acquisition, which skips an attacker of
/// the asker's own side, never found the pilot who hit a bot: the bot kept
/// its target. **Both columns turn it on the pilot**, by the group relations
/// a net game keeps, for a hold after his last hit that lands. A
/// single-player mission has no relations and is not touched. Every
/// recording made before 136 and `MERCS_BOT_REACT=off` keep the target. See
/// `mercs_sim::bot_react`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BotReact {
    /// The bot keeps its target when a pilot hits it. Every recording made
    /// before `RULE` version 136.
    Kept,
    /// The bot turns on the pilot who hit it, for a hold after his last
    /// hit. Both columns'.
    Pilot,
}

/// **Whether a machine gun fires three rounds for each unit of its
/// ammunition** (`RULE` version 138, Enhanced's column, ADR 0276; the owner
/// on checklist 10, line 7.2: "could we perhaps have three tracers leave the
/// MG barrel for each unit of ammo spent to align with the audio of the
/// weapon fire for clan MGs and regular MGs? The damage value should remain
/// the same, perhaps spread across all three rounds (and crit chance should
/// remain the same also, meaning that it may need to scale)"). **Enhanced's
/// column fires three**, 20 ticks apart, each a third of the unit's damage
/// (the last the remainder), each round's critical attempts gated so a
/// unit's chance of one is the single round's; one trigger event, one unit
/// and one recycle as before. Classic fitted three rounds to its shorter
/// cycle only in version 139 (checklist 11 E2). Every recording made before 138 and
/// `MERCS_MG_ROUNDS=one` fire one. See `mercs_sim::machine_gun_rounds`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MachineGunRounds {
    /// One round a unit. Classic except at 139 and every recording made before
    /// `RULE` version 138.
    One,
    /// Three rounds a unit. Enhanced's column.
    Three,
    /// Fit three rounds inside the mounted cycle. Classic at version 139.
    Cycle,
}

/// **How an AI actor in `target` aims its torso** (`RULE` version 141, both
/// columns, ADR 0281; the tester batch's item 27, "the artillery pieces often
/// delay engaging the assault lance after the player has found it, or fire
/// at a thin rate"): a recovery. The original's two aim routines both ask
/// the torso for the pan its legs are short by and take the window against
/// the torso (`0x10005633`, `0x100053AF`); this project asked a leading
/// pilot's torso alone (`RULE` 118), so an emplacement in `target`, whose
/// legs never turn, never turned its guns and fired only when its target
/// walked into ten degrees of its hull's heading. **Both columns turn every
/// pilot's torso.** Every recording made before 141 keeps the legs. No lever
/// sets it. See `mercs_sim::target_aim`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TargetAim {
    /// A plain pilot's window against its legs, its torso not asked: every
    /// recording made before `RULE` version 141.
    Legs,
    /// Every pilot's torso asked for the pan its legs are short by, and the
    /// window against the torso. Both columns'.
    Torso,
}

/// **Whether a hovercraft seat strafes** (`RULE` version 143, Enhanced's
/// column, ADR 0283; the tester batch's item 30, "strafing in the Pegasus"):
/// a departure. The original has no sideways drive for any actor; under this
/// rule a pilot seated in a hovercraft (the Pegasus `sig2scn1` authors as its
/// player's seat, and its co-op copies) has one, which A and D and the pad's
/// left stick drive while the look controls turn the hull. No Mech, tank,
/// aircraft or AI actor. Classic has none; every recording made before 143
/// replays none. `MERCS_HOVER_STRAFE=off` (or `classic`) for none,
/// `strafe` (or `on`) for it. See `mercs_sim::hover_strafe`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HoverStrafe {
    /// No sideways drive: Classic's column and every recording made before
    /// `RULE` version 143.
    Off,
    /// A hovercraft seat strafes: Enhanced's column.
    Strafe,
}

/// **Whether craft of one flight keep their distance** (`RULE` version 145,
/// Enhanced's column, ADR 0288; a tester of `spa2scn1`: "the two mercenary
/// fighters do not respect each other's space"): a departure. Both builds
/// keep two AI craft apart by their collision spheres alone; under this rule
/// a fighter its orders drive gives way to another of its group within the
/// spacing distance, by a turn, the one on its attack run or held by its
/// orders keeping its course. Classic keeps none; every recording made
/// before 145 replays none. `MERCS_CRAFT_SPACING=off` (or `classic`) for
/// none, `kept` (or `on`) for it; `MERCS_CRAFT_SPACING_DISTANCE` (metres)
/// sets the distance. See `mercs_sim::craft_spacing`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CraftSpacing {
    /// Nothing but the collision spheres: Classic's column and every
    /// recording made before `RULE` version 145.
    Off,
    /// A fighter gives way to another of its flight: Enhanced's column.
    Kept,
}

/// **Where `lut1scn1`'s two Boom groups stand, and what their nukes
/// damage** (`RULE` version 146, both columns, ADR 0309; a tester of
/// Luthien's first mission: the dummy Atlases "get destroyed by the SJ
/// forces, but do not trigger an explosion that damages/destroys them").
/// Both Windows releases put the trap's markers 1,300 m east of the bait, so
/// its blast hurts nobody; the DOS release puts them on the bait, and the
/// blast takes the Smoke Jaguars round it, but the nuke effect's spreading
/// fire also destroys a player at his start. The columns set the trap on its
/// bait with the nukes' 100 m sweep alone dealing damage, a departure of
/// ours. Every recording made before 146 replays the Windows placement.
/// `MERCS_TRAP_MARKERS=windows` (or `before`, `titanium`, `original`) for the
/// Windows releases', `dos` (or `bait`, `on`) for the columns', `full` (or
/// `dos-full`) for the DOS release's whole effect. See
/// `mercs_sim::trap_markers`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrapMarkers {
    /// At their own markers, 1,300 m east of the bait: both Windows
    /// releases' placement and every recording made before `RULE` version
    /// 146.
    Windows,
    /// On the bait, as the DOS release places them, their nukes' sweep
    /// alone dealing damage: both columns.
    Dos,
    /// On the bait with the nuke effect's whole splash, the DOS release as it
    /// is: a lever's only.
    DosFull,
}

/// **How a pilot's MASC works** (`RULE` versions 147 and 148, ADRs 0319 and
/// 0320). 147 gave Enhanced the original's (the owner, 23 December 2026: "Get
/// MASC working in-game"), recovered from both Windows builds. The key
/// engages and disengages it; while it is on, the drive's target is 1.5
/// times what the throttle asks for on two of a stride's six keys, which
/// comes to about a sixth more speed; and a roll about once a second may
/// put it off and add half the Mech's heat to it.
///
/// **148 moves both columns**, on the owner's words of the same day after
/// flying it: Classic takes the original's ("Yes, classic gets MASC too"),
/// and Enhanced MechWarrior Online's ("I think we should follow Mechwarrior
/// Online's rules for MASC"), a steady boost by the Mech's weight and
/// technology, and a gauge that costs the legs past three quarters. A Classic
/// or Enhanced career saved at 147 moves with its column; a recording made at
/// 147 replays what it stored, and one made before without any.
/// `MERCS_MASC=off` (or `absent`, `before`) for none, `original` for the
/// original's, `online` (or `on`, `mwo`) for the other. See
/// `mercs_sim::masc`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Masc {
    /// The equipment does nothing and the key is dead: Classic's column at
    /// 147 and every recording made before it.
    Absent,
    /// The original's: Classic's column from 148, Enhanced's at 147.
    Original,
    /// MechWarrior Online's: Enhanced's column from 148.
    Online,
}

/// **Whether a hired aerotech pilot flies** (`RULE` version 149, Enhanced's
/// column, ADR 0321; the owner's word of 23 December 2026: "Build the
/// original's fighter with its faults fixed, single player first"): the
/// support pilot assigned to the mission takes off with the lance in the
/// original's fighter, at formation slot 4, whatever the lance's size, on his
/// own attributes and at his height over the ground under him. **150 gives
/// him to Classic too**, on the owner's word of the same day ("Should Classic
/// get him too?", "yes to all"): a Classic career saved at 149 moves with its
/// column, and a recording made at 149 replays what it stored, one made
/// before it without him.
/// `MERCS_HIRED_FIGHTER=off` (or `absent`, `before`) for none, `flown` (or
/// `on`) for him. See `mercs_sim::hired_fighter`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HiredFighter {
    /// He stays behind: Classic's column at 149 and every recording made
    /// before it.
    Absent,
    /// He flies: Enhanced's column, and Classic's from 150.
    Flown,
}

/// **Whose rules send an actor to its group's leader where they name him**
/// (`RULE` version 151, ADR 0323). The owner, 23 December 2026, asked about
/// "an older wingman fault": "With two wingmen, the second one walks to the
/// wrong place after a kill instead of back to you", answered "yes to all".
/// **The player's group's in both columns.** The original expands every
/// group's; that moves enemies, which he has not been asked. Every recording
/// made before 151 and `MERCS_LEADER_SELECTOR=slot` (or `off`, `before`)
/// keep the raw word; `lance` (or `on`) is the columns', `every` (or
/// `original`) the original's. See `mercs_sim::leader_selector`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LeaderSelector {
    /// Nobody's: an actor sent to its leader walks to whoever stands in world
    /// slot 1. Every recording made before `RULE` version 151.
    WorldSlot,
    /// The player's group's: both columns.
    PlayersGroup,
    /// Every group's, as the original's.
    EveryGroup,
}

/// **What a hired aerotech pilot does while he has no order** (`RULE` version
/// 150, ADR 0322). The owner, 23 December 2026, asked whether he should
/// defend himself before he is sent, answering "aircraft and DropShips only,
/// then return to you": "yes to all"; and shot at by anything else "he should
/// attempt to distance himself while evading the attacker", unless he has an
/// order to attack. A recording made before 150 has him do neither.
/// `MERCS_HIRED_CONDUCT=evades` (or `on`), `defends`, `escort` (or `off`,
/// `before`) or `direct` (or `original`). See `mercs_sim::hired_fighter::HiredConduct`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HiredConduct {
    /// He circles the player and answers nobody: every recording made before
    /// `RULE` version 150.
    Escort,
    /// He circles the player, and answers an aircraft or a DropShip that
    /// comes after him.
    Defends,
    /// He flies at the player and turns about over his head, as the
    /// original's does, and answers nobody.
    Direct,
    /// He answers as he does under `Defends`, and gets away from anything
    /// else that shoots at him: Enhanced's column.
    Evades,
}

/// **The fighter a hired aerotech pilot flies** (`RULE` version 150, ADR
/// 0322). The owner, 23 December 2026, shown the eight and asked "Each
/// pilot's own fighter: yes or no?": "Yes. With hit areas and flames to
/// match." Both columns fly the one his record names; every recording made
/// before 150 the Stuka, which the original's launch gives all ten by a
/// fault. `MERCS_HIRED_FIGHTER_MODEL=own` (or `on`) or `stuka` (or `off`,
/// `before`). See `mercs_sim::hired_fighter::HiredModel`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HiredModel {
    /// The Stuka, whoever flies, his hits spread over his sections: every
    /// recording made before `RULE` version 150.
    Stuka,
    /// The one his record names, struck where it is hit: both columns.
    Own,
}

/// **Whether an order that waits for a lost DropShip goes on** (`RULE`
/// version 152, Enhanced's column, ADR 0324): a mission whose table waits
/// for a DropShip to arrive goes on when it would have, though it was shot
/// down first. Classic waits for good, as both original builds do, and so
/// does every recording made before 152. `MERCS_CRAFT_ARRIVALS=awaited` (or
/// `off`, `before`), `granted` (or `on`). See `mercs_sim::craft_arrivals`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CraftArrivals {
    /// It waits for good: Classic's column and every recording made before
    /// `RULE` version 152.
    Awaited,
    /// It goes on when the DropShip would have arrived: Enhanced's column.
    Granted,
}

/// **What a fighter or a helicopter does once its engines are shot out**
/// (`RULE` version 153, Enhanced's column, ADR 0325): in an atmosphere it falls
/// along its path and is destroyed where it meets the ground. Classic's
/// hangs where it lost them, as both original builds', and so does every
/// recording's made before 153. **Classic's value is one line,
/// [`Rules::CLASSIC`]'s.** `MERCS_ENGINE_LOSS=hovers` (or `off`, `before`),
/// `crashes` (or `on`). See `mercs_sim::engine_loss`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EngineLoss {
    /// It hovers: Classic's column and every recording made before `RULE`
    /// version 153.
    Hovers,
    /// It comes down and is destroyed: Enhanced's column.
    Crashes,
}

/// **Where `sol1scn1`'s three champions start** (`RULE` version 154, ADR
/// 0328; both columns the same): a correction of the original's data. The
/// 16-bit Titanium archive's three markers stand together in the middle of
/// the arena; the DOS release's and the 8-bit Titanium's in the three caves
/// the player's own start leaves free. Every recording made before 154
/// replays the middle. `MERCS_ARENA_STARTS=titanium` (or `before`,
/// `windows`) for it, `dos` (or `caves`, `on`) for the caves. See
/// `mercs_sim::arena_starts`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArenaStarts {
    /// Together in the middle: the 16-bit Titanium archive's, and every
    /// recording made before `RULE` version 154.
    Titanium,
    /// Each in its cave, as the DOS release has them: both columns.
    Dos,
}

/// **Which chassis a Clan Jenner stands on** (`RULE` version 155, ADR 0329;
/// both columns the same): a correction of the original's data. Every
/// release puts `dom1scn1`'s "Unknown Mech", which carries the Jenner IIC's
/// weapons, on the Inner Sphere Jenner's chassis. Every recording made
/// before 155 replays that. `MERCS_CLAN_JENNER=isjenner` (or `before`,
/// `original`) for it, `iic` (or `on`) for the Jenner IIC's own. See
/// `mercs_sim::clan_jenner`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClanJenner {
    /// The Inner Sphere Jenner's, as every release has it, and every
    /// recording made before `RULE` version 155.
    InnerSphere,
    /// The Jenner IIC's own: both columns.
    Iic,
}

/// **Whether a scene that loads no formations has the standard ones**
/// (`RULE` version 156, ADR 0330; both columns the same): a correction of the
/// original's data. `wou1scn1` names its groups' formation, `Star`, and is
/// the one scene of 108 that does not include the resource defining it, so
/// every lancemate starts inside the player. Every recording made before 156
/// replays that. `MERCS_SCENE_FORMATIONS=authored` (or `before`, `original`)
/// for it, `standard` (or `on`) for the formation it names. See
/// `mercs_sim::scene_formations`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SceneFormations {
    /// None, as every release has it, and every recording made before
    /// `RULE` version 156.
    Authored,
    /// The archive's ten, as every other scene loads them: both columns.
    Standard,
}

/// **What an AI ground actor does that drives and gets nowhere** (`RULE`
/// version 157, Enhanced's column, ADR 0331): it backs off and goes round
/// what holds it, whatever its state. Classic's presses on, as in both
/// original builds, and so does every recording's made before 157.
/// **Classic's value is one line, [`Rules::CLASSIC`]'s.**
/// `MERCS_WAY_OUT=presses` (or `off`, `before`), `backs-off` (or `on`). See
/// `mercs_sim::way_out`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WayOut {
    /// It presses on: Classic's column and every recording made before
    /// `RULE` version 157.
    Presses,
    /// It backs off and goes round: Enhanced's column.
    BacksOff,
}

/// **Whether the held Mechs near one that is hit wake with it** (`RULE`
/// version 158, Enhanced's column, ADR 0334): on the Luthien missions a held
/// Mech hit by the player or his lance wakes every held one within 600 m of
/// it, and they attack who shot. Every recording made before 158 replays as
/// flown: each held Mech woke for itself. `MERCS_WAKE_TOGETHER=alone` (or
/// `off`, `before`), `together` (or `on`). See `mercs_sim::wake_together`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WakeTogether {
    /// Each held Mech wakes for itself, as in both original builds: Classic's
    /// column, and every recording's made before `RULE` version 158.
    Alone,
    /// Those within 600 m of the one hit wake with it on the Luthien
    /// missions: Enhanced's column.
    Together,
}

/// **How long a held Mech woken by an attack takes to start up** (`RULE`
/// version 159, Enhanced's column, ADR 0334): three seconds from the hit to
/// walking and firing; a start-up nobody attacked for keeps its six to eight.
/// Every recording made before 159 replays as flown: a held Mech woken by an
/// attack started from cold. `MERCS_QUICK_START=cold` (or `off`, `before`),
/// `quick` (or `on`). See `mercs_sim::quick_start`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QuickStart {
    /// Six to eight seconds, as any start-up in both original builds:
    /// Classic's column, and every recording's made before `RULE` version
    /// 159.
    Cold,
    /// Three seconds: Enhanced's column.
    Quick,
}

/// **Whether a shot does less damage past its listed range** (`RULE` version
/// 160, Enhanced's column, ADR 0335): full damage to the listed range, then a
/// straight line down to nothing at double, on every weapon's direct hit and
/// a PPC's splash; a missile's splash keeps its own. Every recording made
/// before 160 replays as flown: a shot did all of its damage to the end of
/// its flight. `MERCS_RANGE_FALLOFF=whole` (or `off`, `before`), `falls` (or
/// `on`). See `mercs_sim::range_falloff`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RangeFalloff {
    /// All of its damage to the end of its flight, as in both original
    /// builds: Classic's column, and every recording's made before `RULE`
    /// version 160.
    Whole,
    /// Full to the listed range, a straight line to nothing at double:
    /// Enhanced's column.
    Falls,
}

/// **Whether an AI pilot fires past his weapons' listed range at who attacked
/// him** (`RULE` version 161, Enhanced's column, ADR 0335): with energy
/// weapons and Gauss rifles, out to where the shot still does a quarter of
/// its damage, while none of his weapons is inside its listed range and his
/// heat is under half; he keeps closing. Every recording made before 161
/// replays as flown: an AI pilot fired inside his listed ranges alone.
/// `MERCS_LONG_FIRE=listed` (or `off`, `before`), `long` (or `on`). See
/// `mercs_sim::long_fire`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LongFire {
    /// Never, as in both original builds: Classic's column, and every
    /// recording's made before `RULE` version 161.
    Listed,
    /// At who attacked him or his group, out to where the shot still does a
    /// quarter of its damage: Enhanced's column.
    Long,
}

/// **The original's difficulty** (wave 5, D6; `RULE` version 39 and ADR
/// 0059, placeholders; the owner's option 1 after the stage 7 research:
/// "medium as the default, old Enhanced careers' 2.0 becoming 1.0, and the
/// setting per career. is fine with me."). **MEDIUM in both columns, and
/// not part of a preset's identity** ([`Rules::preset`]): the original's
/// level is a setting of its own, and Classic at HARD is still Classic. See
/// `mercs_sim::difficulty`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Difficulty {
    /// No multiplier: this project before `RULE` version 39, every
    /// recording made before it, and `MERCS_DIFFICULTY=none`.
    Unscaled,
    /// `mw2dif.cfg` byte `+5` = 0.
    Easy,
    /// 1, the shipped level.
    Medium,
    /// 2.
    Hard,
}

/// **Which frame the actor sweep's pair test compares two actors in**
/// (wave 5, V9; the owner's flight note of 2026-10-18: walking well beneath
/// a helicopter bumped it). Both builds compare the two origins, each
/// `MGEO` field 0 over its support. **Every pair at its origins, in both
/// columns, since `RULE` 80** (the full form; the owner, 2026-10-25,
/// "Classic too"): a recovery, so no preset differs by it, and a rule only
/// so a recording says which it was flown under. From 30 to 79 both columns
/// took the narrow form, the origins only for a pair with a vehicle in it,
/// until mission_collision's metric moved to the sweep's frame and R8's
/// guard was measured per run (V9's report). See
/// `mercs_sim::actor_pair_frame`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PairFrame {
    /// This project before `RULE` version 30: a Mech's feet against a
    /// vehicle's model frame. Every recording made before it.
    Positions,
    /// The origins for a pair with a shared-family vehicle in it, the
    /// positions for any other: the narrow form, both columns' at `RULE`
    /// versions 30 to 79.
    Vehicles,
    /// The original's in full: every pair at its two origins, both
    /// columns' since `RULE` 80.
    Origins,
}

/// **Which actors ADR 0041's give-way takes for flyers** (wave 5, V9).
/// **Drawn in both columns**: a model drawn clear of its support, which
/// takes in `AIRCRFTA`, whose frame rests on the ground. Only Enhanced's
/// give-way reads it, so it changes nothing under Classic's column; a rule
/// only so a recording says which it was flown under. See
/// `mercs_sim::mech::MechState::flies`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FlyerClass {
    /// This project before `RULE` version 30: a position resting above
    /// its support. Every recording made before it.
    RestHeight,
    /// A model drawn clear of its support.
    Drawn,
}

/// **What a head kill does with the head's parts** (wave 5, V9). Both
/// builds throw them, as an arm's. **Thrown in both columns**: the
/// recovery, so no preset differs by it, and a rule only so a recording
/// says which it was flown under. See `mercs_sim::head_throw`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HeadThrow {
    /// This project before `RULE` version 30: kept on the wreck. Every
    /// recording made before it.
    Kept,
    /// The original's: thrown.
    Thrown,
}

/// The ground relief's strength when it is off, and Classic's: the starting
/// amplitudes, unscaled. [ADR 0048](../../../docs/decisions/0048-ground-relief.md).
pub const GROUND_RELIEF_STRENGTH: f32 = 1.0;

/// **Enhanced's ground relief strength: 20** (the owner's T1 of 2026-10-16,
/// "Yes.", and his Q1: "generally strength 20 is the right fit").
pub const ENHANCED_GROUND_RELIEF_STRENGTH: f32 = 20.0;

/// The ruleset group: what the simulation runs under.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rules {
    /// Armour and structure, as a factor over the authored values and over
    /// the difficulty: `1.0` in both columns since `RULE` version 39 (a
    /// placeholder), Enhanced's `2.0` before it; Custom's extra factor.
    /// [ADR 0014](../../../docs/decisions/0014-durability-scale.md).
    pub durability_scale: f32,
    /// The original's difficulty (`RULE` version 39, a placeholder):
    /// **MEDIUM in both columns**. See [`Difficulty`].
    pub difficulty: Difficulty,
    pub leg_loss: LegLoss,
    pub armour_facing: ArmourFacing,
    pub weapon_fire: WeaponFire,
    pub ai_aim: AiAim,
    pub ai_line_of_fire: AiLineOfFire,
    pub wreck_clearance: WreckClearance,
    pub flyer_contact: FlyerContact,
    pub reticle_lock: ReticleLock,
    pub missile_lock: MissileLock,
    pub sound_pan: SoundPan,
    /// The ground relief's switch. **On in Enhanced** at strength 20 since
    /// `RULE` version 29 (the owner's T1, 2026-10-16); Classic keeps the
    /// original's flat floor.
    pub ground_relief: GroundRelief,
    /// **The relief's strength, carried beside its switch** (the owner's
    /// answer 7 to wave 1), so every player of a mission stands on the same
    /// ground and a replay keeps it: a factor over the ground classes'
    /// starting amplitudes, `1.0` the gentle start, `0.0` flat, held to the
    /// slope cap whatever it says. Read only while the relief is on.
    pub ground_relief_strength: f32,
    /// Where a mis-authored hull stands. **Realigned in both columns**: a
    /// correction, so no preset differs by it.
    pub hull_alignment: HullAlignment,
    /// Whether a missile lock needs a sight line (the owner's rule,
    /// 2026-10-13). **Required in both columns** since `RULE` version 21:
    /// a correction, so no preset differs by it.
    pub missile_sight: MissileSight,
    /// Whether Mechs pass through the nuke markers. **Passed through in
    /// both columns**: a correction, so no preset differs by it.
    pub nuke_markers: NukeMarkers,
    /// Whether a NARC hit plants its beacon. **Planted in both columns**:
    /// the original's rule.
    pub narc_beacon: NarcBeacon,
    /// Where a wreck's parts hang. **Gathered in both columns**: a
    /// correction, so no preset differs by it.
    pub wreck_parts: WreckParts,
    /// What a guided shot steers at and what its arrival delivers (`RULE`
    /// version 25). **The original's in Classic, the sphere's centre in
    /// Enhanced**: the owner's option 3 after MC7's comparison (2026-10-15).
    pub missile_aim: MissileAim,
    /// What becomes of a section a loadout authors empty (`RULE` version
    /// 27). **Standing in both columns**: the recovery, so no preset differs
    /// by it.
    pub empty_sections: EmptySections,
    /// When a disable objective is granted (`RULE` version 28). **The
    /// original's in Classic, on a lost leg in Enhanced**: the owner's rule
    /// of 2026-10-16.
    pub disable_on_leg: DisableOnLeg,
    /// What the AI does about the ground relief (`RULE` version 29,
    /// placeholder). **The recovered rules in Classic, Enhanced's in
    /// Enhanced**: the owner's T3 of 2026-10-16.
    pub relief_ai: ReliefAi,
    /// Which frame the actor sweep's pair test compares two actors in
    /// (`RULE` version 30, placeholder). **The origins in both columns**:
    /// the recovery, so no preset differs by it.
    pub pair_frame: PairFrame,
    /// Which actors Enhanced's give-way takes for flyers (`RULE` version 30,
    /// placeholder). **Drawn in both columns**: no preset differs by it.
    pub flyer_class: FlyerClass,
    /// What a head kill does with the head's parts (`RULE` version 30,
    /// placeholder). **Thrown in both columns**: the recovery, so no preset
    /// differs by it.
    pub head_throw: HeadThrow,
    /// Where a structure the archive places off the ground stands (`RULE`
    /// version 31; every one the table names from version 33, placeholder;
    /// the wol trees and gra1's boat with them from 35, placeholder).
    /// **Settled in both columns**: a correction, so no preset differs by
    /// it.
    pub structure_footing: StructureFooting,
    /// What becomes of a flyer killed in the air (`RULE` version 32,
    /// placeholder). **Falls in both columns**: a correction, so no preset
    /// differs by it.
    pub flyer_wrecks: FlyerWrecks,
    /// Whether a Mech walking off a cliff's top falls by the map's gravity
    /// (`RULE` version 32, placeholder). **Falls in both columns**: the
    /// original's, so no preset differs by it.
    pub walk_off: WalkOff,
    /// Where `buz1scn1`'s mesa stands (`RULE` version 34, placeholder) and
    /// whether it is mended (version 44, placeholder). **Lowered and mended
    /// in both columns**: the owner's departure and his corrections in both
    /// presets, so no preset differs by it.
    pub buz1_mesa: Buz1Mesa,
    /// Where a splash measures an actor from (`RULE` version 36,
    /// placeholder). **The origin in both columns**: the original's, so no
    /// preset differs by it.
    pub splash_centre: SplashCentre,
    /// Where a wreck's fire burns, and how long a falling flyer's lasts
    /// (`RULE` version 36, placeholder). **Follows in both columns**: the
    /// original's burn and the owner's correction, so no preset differs by
    /// it.
    pub wreck_burn: WreckBurn,
    /// How an AI actor's avoidance probe meets a slope (`RULE` version 37,
    /// placeholder). **The recovered probe in Classic, the ground-following
    /// one in Enhanced**: the owner's Q10 of stage 6.
    pub ai_probe: AiProbe,
    /// The path tasks' corrections (`RULE` version 38, placeholder).
    /// **Corrected in both columns**: corrections of a Titanium data fault,
    /// of this project's departure and of its one-tick step, so no preset
    /// differs by it.
    pub path_repairs: PathRepairs,
    /// How far a splash reaches (`RULE` version 40, placeholder). **The
    /// model's stored sphere in both columns**: the original's, so no preset
    /// differs by it.
    pub splash_sphere: SplashSphere,
    /// Which gravity the AI actors run on (`RULE` version 43, placeholder).
    /// **The map's in both columns**: both builds', so no preset differs by
    /// it.
    pub actor_gravity: ActorGravity,
    /// spa2's drop, finished (`RULE` version 43, placeholder). **Corrected
    /// in both columns**: the owner's in both presets.
    pub spa2_repairs: Spa2Repairs,
    /// What a spawn above its ground does (`RULE` version 46, placeholder).
    /// **On its support in both columns**: the correction in both presets.
    pub spawn_drop: SpawnDrop,
    /// Which actors the jump gate asks about (`RULE` version 49,
    /// placeholder). **A Mech alone in both columns**: the recovery in both
    /// presets.
    pub manoeuvre_gate: ManoeuvreGate,
    /// How an AI actor steers round an obstacle (`RULE` version 50,
    /// placeholder). **The recovered pass in Classic, round it in
    /// Enhanced.**
    pub ai_steering: AiSteering,
    /// Whether the mission tables' repairs apply (`RULE` version 52,
    /// placeholder). **Corrected in both columns**: the correction in both
    /// presets.
    pub objective_repairs: ObjectiveRepairs,
    /// Where an actor authored inside a building starts (`RULE` version 54,
    /// placeholder). **Beside it in both columns**: the correction in both
    /// presets.
    pub spawn_placement: SpawnPlacement,
    /// Which side of a new obstacle the recovered pass turns to (`RULE`
    /// version 54, placeholder). **The clear side in both columns**: the
    /// correction in both presets.
    pub obstacle_side: ObstacleSide,
    /// What the world's collision takes (`RULE` version 55, placeholder).
    /// **Both builds' in both columns**: the recovery in both presets.
    pub world_collision: WorldCollision,
    /// Whether the recovered pass holds its course while its goal is blocked
    /// (`RULE` version 56, placeholder). **Held in both columns**: the
    /// correction in both presets.
    pub ai_hold: AiHold,
    /// How far the recovered pass's probes reach (`RULE` version 57,
    /// placeholder). **Past the actor's size where its probe is short of it,
    /// in both columns**: the correction in both presets (Enhanced's round
    /// steering reaches past every actor's size and does not read it).
    pub ai_reach: AiReach,
    /// What a splash does with its record's heat (`RULE` version 59,
    /// placeholder). **Unread in both columns**: the recovery in both
    /// presets.
    pub splash_heat: SplashHeat,
    /// Which starts the first step moves clear (`RULE` version 60,
    /// placeholder). **Any geometry in both columns**: the correction in
    /// both presets; **and a fighter inside scenery onto ground it takes off
    /// from cleanly** (version 76, placeholder, R18d): a departure in both
    /// presets.
    pub spawn_clear: SpawnClear,
    /// How a mission record that bound no target is answered (`RULE`
    /// version 61, placeholder). **Both builds' in both columns**: the
    /// recovery in both presets.
    pub unbound_targets: UnboundTargets,
    /// Where an AI jump may carry the actor (`RULE` version 62,
    /// placeholder). **Not into a gap it cannot turn in, in both
    /// columns**: the correction in both presets, by the cheap test since
    /// version 66 (R15, a placeholder; a value of 62's byte).
    pub jump_landing: JumpLanding,
    /// How fast a class 8 craft's height moves (`RULE` version 63,
    /// placeholder). **At its rate in both columns**: the correction in
    /// both presets.
    pub craft_climb: CraftClimb,
    /// What a fighter or an aerodyne DropShip waiting in the air does
    /// (`RULE` version 63, placeholder). **Both circle in both columns**:
    /// the departure in both presets.
    pub craft_patrol: CraftPatrol,
    /// When a flying craft re-probes its way (`RULE` version 63,
    /// placeholder). **Prompt in both columns**: the correction in both
    /// presets.
    pub craft_course: CraftCourse,
    /// Which frame a formation slot is turned in (`RULE` version 64,
    /// placeholder). **The scene's in both columns**: the correction in
    /// both presets.
    pub formation_frame: FormationFrame,
    /// How high a flamer or a PPC may bring a struck Mech's heat (`RULE`
    /// version 65, placeholder; the PPCs from D10b, under the same byte).
    /// **90 in both columns**: the owner's departure in both presets.
    pub flamer_heat_cap: FlamerHeatCap,
    /// When bet2's friendly tank takes an order that sends it somewhere
    /// (`RULE` version 66, placeholder). **As it comes in both columns**:
    /// the departure in both presets (the owner's "Both.").
    pub tank_drive: TankDrive,
    /// What bet2's friendly tank's armour is (`RULE` version 66,
    /// placeholder). **Twenty times in both columns**: the departure, both
    /// presets.
    pub tank_armour: TankArmour,
    /// How a group the table holds powered down wakes (`RULE` version
    /// 67, placeholder). **lut4's three dormant groups and lut2's and
    /// lut5's timed holds on sight in both columns**: the departure in both
    /// presets.
    pub held_wake: HeldWake,
    /// Whether wol1's defenders engage the rescue helicopter on their own
    /// (`RULE` version 67, placeholder). **Engaged in both columns**: the
    /// departure in both presets.
    pub craft_defence: CraftDefence,
    /// Whether the mission tables' dependency repairs apply (`RULE` version
    /// 68, placeholder). **Corrected in both columns**: gra3's bribe taken
    /// at the DropShip, the owner's correction in both presets.
    pub dependency_repairs: DependencyRepairs,
    /// How fast spa3's actors move (`RULE` version 69, placeholder).
    /// **The ground maps' pace in both columns**: the owner's exception,
    /// both presets, spa3 alone.
    pub spa3_pace: Spa3Pace,
    /// Where a class 8 craft's smoke leaves it (`RULE` version 70,
    /// placeholder; its byte after R17's 69). **Behind its engines in both
    /// columns**: the correction in both presets.
    pub craft_trail: CraftTrail,
    /// When the player counts as attacking an actor (`RULE` version 71,
    /// placeholder; its byte after R18's 70). **Both builds' in both
    /// columns**: a recovery replacing this project's stand-in.
    pub player_attack: PlayerAttack,
    /// Whether bet2's three LBTs may withdraw into flee (`RULE` version 72,
    /// placeholder; its byte after R19's 71). **Never in both columns**:
    /// the owner's departure in both presets, bet2 alone.
    pub lbt_flee: LbtFlee,
    /// How a debris mover throws and falls (`RULE` version 74,
    /// placeholder; its byte after R15t's 72). **The map's gravity in both
    /// columns**: the correction in both presets.
    pub debris_gravity: DebrisGravity,
    /// Whether the state entry makes both builds' two other writes of the
    /// order flags (`RULE` version 77, placeholder; its byte after R17b's
    /// 74). **Both builds' in both columns**: a recovery.
    pub entry_flags: EntryFlags,
    /// Whether a rising debris mover bounces off the underside of scenery
    /// (`RULE` version 78, placeholder; its byte after R19s's 77).
    /// **Bounces in both columns**: the owner's departure in both presets.
    pub debris_roof: DebrisRoof,
    /// How a mounted weapon class is paced (`RULE` version 81, placeholder;
    /// its byte after R17c's 78; its value 2 from 96, 3 from 103).
    /// **Recovered in Classic, Ranged in Enhanced**: the owner's departure
    /// in Enhanced's column.
    pub weapon_pace: WeaponPace,
    /// Raised tiers on the city's roofs, solid (`RULE` version 82, its byte
    /// after 81's). **Bare in Classic, Raised in Enhanced**: the owner's
    /// departure in Enhanced's column.
    pub roof_tiers: RoofTiers,
    /// Whose random stream the cosmetic draws take (`RULE` version 84, its
    /// byte after 83's). **The simulation's in both columns**; a net game's
    /// the presentation's. Not part of a preset's identity.
    pub cosmetic_draws: CosmeticDraws,
    /// Whether a lifting jet's climb survives the ground snap (`RULE`
    /// version 89, its byte after 84's). **The climb in both columns**.
    pub jump_lift: JumpLift,
    /// Whether a slow walk-off is pushed out from the face it left (`RULE`
    /// version 93, its byte after 89's): the original's drop in Classic's
    /// column, the push in Enhanced's.
    pub walkoff_push: WalkOffPush,
    /// Whether a missile that has passed its target lets go of it (`RULE`
    /// version 94, its byte after 93's): the original's crawl in Classic's
    /// column, the let-go in Enhanced's.
    pub missile_let_go: MissileLetGo,
    /// How a body hit picks its torso (`RULE` version 95, its byte after
    /// 94's). **The original's draw in both columns**.
    pub torso_draw: TorsoDraw,
    /// Whether a weapon whose muzzle hangs under a thrown part fires on
    /// (`RULE` version 95's second byte). **Destroyed with the part in both
    /// columns**.
    pub thrown_muzzles: ThrownMuzzles,
    /// Where a weapon whose location has no muzzle fires from (`RULE`
    /// version 97, its byte after 95's two). **Borrowed in both columns**.
    pub missing_muzzles: MissingMuzzles,
    /// Which location a weapon is mounted in, by the `MEK` join (`RULE`
    /// version 98, its byte after 97's). **The original's in both
    /// columns**.
    pub mek_join: MekJoin,
    /// Whether the drive feels the slope it walks on (`RULE` version 99,
    /// its byte after 98's). **Pulled in both columns**.
    pub slope_pull: SlopePull,
    /// Whether a guided missile leads its target (`RULE` version 100, its
    /// byte after 99's): the original's pursuit in Classic's column, the
    /// lead in Enhanced's.
    pub missile_lead: MissileLead,
    /// Whose bursts the spawner's crowd counts for the splash (`RULE`
    /// version 101, its byte after 100's): the original's one crowd in
    /// Classic's column, each launcher's own in Enhanced's.
    pub splash_crowd: SplashCrowd,
    /// How a standing box collider turned off the world's axes is measured
    /// (`RULE` version 102, its byte after 101's): its own frame's box in
    /// both columns.
    pub turned_boxes: TurnedBoxes,
    /// What a shot under the floor plane meets where no surface is within
    /// the support's band (`RULE` version 104, its byte after 102's; 103
    /// added none): the plane in Classic's column, the relief under the
    /// shot in Enhanced's.
    pub shot_ground: ShotGround,
    /// What an actor's ground is where no surface is within the support's
    /// band of it (`RULE` version 105, its byte after 104's): the plane in
    /// Classic's column, the relief under the actor in Enhanced's.
    pub actor_ground: ActorGround,
    /// Where a chassis's root stands over its own origin in plan (`RULE`
    /// version 106, its byte after 105's): the DropShip emplacement's on
    /// its origin in both columns.
    pub chassis_roots: ChassisRoots,
    /// What a rule-taken AI state entry does (`RULE` version 107, its byte
    /// after 106's): both builds' in both columns.
    pub state_entry: StateEntry,
    /// Whether the terrain sheets a scene holds over its floor are set
    /// down (`RULE` version 108, its byte after 107's): set down in both
    /// columns.
    pub sheet_floats: SheetFloats,
    /// Whether a flying scripted path holds a margin over the terrain under
    /// it (`RULE` version 109, its byte after 108's): held in both columns.
    pub path_clearance: PathClearance,
    /// Where a height-pinned actor and an emplacement rest (`RULE` version
    /// 110, its byte after 109's): settled in Enhanced's column.
    pub actor_rest: ActorRest,
    /// How sharply a guided missile turns (`RULE` version 111, its byte
    /// after 110's): sluggish in Enhanced's column.
    pub missile_agility: MissileAgility,
    /// The anti-missile system (`RULE` version 112, its byte after 111's):
    /// recovered in Classic's column, tuned in Enhanced's.
    pub anti_missile: AntiMissile,
    /// How a standing slender box collider is measured (`RULE` version 113,
    /// its byte after 112's): its drawn triangles in both columns.
    pub slender_boxes: SlenderBoxes,
    /// Whether a scripted ground vehicle rests on the relief (`RULE` version
    /// 114, its byte after 113's): Enhanced's column.
    pub path_ground: PathGround,
    /// Whether a guided missile's lead takes the ground's rise under a
    /// walking target (`RULE` version 115, its byte after 114's): Enhanced's
    /// column.
    pub lead_rise: LeadRise,
    /// Whether an AI Mech keeps off the path of a ground vehicle it attacks
    /// (`RULE` version 116, its byte after 115's): beside it in both columns.
    pub path_keep_off: PathKeepOff,
    /// Whether a destroyed Mech with nothing left on it is a target (`RULE`
    /// version 117, its byte after 116's): no target in both columns.
    pub stripped_wreck: StrippedWreck,
    /// Whether an AI pilot of the leading kind leads its target (`RULE`
    /// version 118, its byte after 117's): the bearing and the pitch in both
    /// columns from version 127 (Classic's the bearing before).
    pub ai_lead: AiLead,
    /// Whether an AI pilot whose record has a mode fires through the group
    /// trigger (`RULE` version 119, its byte after 118's): the group in both
    /// columns.
    pub ai_group_fire: AiGroupFire,
    /// How a standing boxed piece whose drawn shells are sealed is measured
    /// (`RULE` version 120, its byte after 119's): its drawn triangles in
    /// both columns.
    pub sealed_boxes: SealedBoxes,
    /// Whether a scripted craft that lands comes to rest on the ground
    /// (`RULE` version 121, its byte after 120's): Enhanced's column, and
    /// both columns from version 128.
    pub landing: Landing,
    /// How wide a floor a sealed piece's box must hold to collide as it is
    /// drawn (`RULE` version 122, its byte after 121's): the lowered one in
    /// both columns.
    pub sealed_floor: SealedFloor,
    /// How a standing boxed piece with an opening in the air is measured
    /// (`RULE` version 123, its byte after 122's): its drawn triangles in
    /// both columns.
    pub open_boxes: OpenBoxes,
    /// Whether an AI actor's drive reverses while its manoeuvre holds the
    /// reverse byte, the charge's and the unstick's (`RULE` version 124, its
    /// byte after 123's): the original's in both columns.
    pub ai_backoff: AiBackoff,
    /// What arm 0 closes to (`RULE` version 125, its byte after 124's): the
    /// pilot record's distance in both columns.
    pub ai_standoff: AiStandoff,
    /// Whether a flying craft named in the route table flies its leg through
    /// the table's waypoints (`RULE` version 126, its byte after 125's):
    /// Enhanced's column.
    pub craft_routes: CraftRoutes,
    /// Whether the player's group keys, `;` and the promoted trigger sweep
    /// every ready weapon of the group (`RULE` version 129, its byte after
    /// 126's): Classic's column; and whether the chain trigger and the weapon
    /// cursor are the original's (the byte's value 2, `RULE` version 133);
    /// and whether a group's fire button follows the chain fire and group
    /// fire toggle (the byte's value 3, `RULE` version 134): Classic's column;
    /// and whether each weapon group has its own fire mode (the byte's value
    /// 4, `RULE` version 135); and whether every held group key fires its own
    /// group (the byte's value 5, `RULE` version 137): Enhanced's column.
    pub group_keys: GroupKeys,
    /// How wide a floor a piece with an opening in the air must hold to
    /// collide as it is drawn (`RULE` version 131, its byte after 129's): the
    /// lowered one in both columns.
    pub open_floor: OpenFloor,
    /// What the AI's avoidance probes at a piece drawn open (`RULE` version
    /// 132, its byte after 131's): its old box in Classic's column.
    pub open_probe: OpenProbe,
    /// Whether a net game's bot turns on a human pilot who hits it (`RULE`
    /// version 136, its byte after 132's): it does in both columns.
    pub bot_react: BotReact,
    /// Whether a machine gun fires three rounds a unit of ammunition (`RULE`
    /// versions 138-140): one in Classic and three in Enhanced.
    pub machine_gun_rounds: MachineGunRounds,
    /// How an AI actor in `target` aims its torso (`RULE` version 141, its
    /// byte after 138's): the original's torso in both columns.
    pub target_aim: TargetAim,
    /// Whether a hovercraft seat strafes (`RULE` version 143, its byte
    /// after 141's): none in Classic, the sideways drive in Enhanced.
    pub hover_strafe: HoverStrafe,
    /// Whether craft of one flight keep their distance (`RULE` version
    /// 145, its byte after 143's): none in Classic, kept in Enhanced.
    pub craft_spacing: CraftSpacing,
    /// Where `lut1scn1`'s Boom groups stand (`RULE` version 146, its byte
    /// after 145's): on the bait, the DOS release's placement, their nukes'
    /// sweep alone dealing damage, in both.
    pub trap_markers: TrapMarkers,
    /// Whether a pilot's MASC works (`RULE` version 147, its byte after
    /// 146's): the original's in Classic and MechWarrior Online's in
    /// Enhanced from 148.
    pub masc: Masc,
    /// Whether a hired aerotech pilot flies (`RULE` version 149): he does in
    /// both, in Classic from 150.
    pub hired_fighter: HiredFighter,
    /// What he does while he has no order (`RULE` version 150, its byte after
    /// 149's): he answers a craft after him in Enhanced, nobody in Classic.
    pub hired_conduct: HiredConduct,
    /// The fighter he flies (`RULE` version 150, in the conduct's byte): his
    /// own in both.
    pub hired_model: HiredModel,
    /// Whose rules send an actor to its group's leader where they name him
    /// (`RULE` version 151, its byte after 150's): the player's group's in
    /// both.
    pub leader_selector: LeaderSelector,
    /// Whether an order that waits for a lost DropShip goes on (`RULE`
    /// version 152): not in Classic, it does in Enhanced.
    pub craft_arrivals: CraftArrivals,
    /// What a fighter or a helicopter without its engines does (`RULE` version
    /// 153): hovers in Classic, crashes in Enhanced.
    pub engine_loss: EngineLoss,
    /// Where `sol1scn1`'s three champions start (`RULE` version 154): in
    /// their caves in both columns.
    pub arena_starts: ArenaStarts,
    /// Which chassis a Clan Jenner stands on (`RULE` version 155): the
    /// Jenner IIC's in both columns.
    pub clan_jenner: ClanJenner,
    /// Whether a scene that loads no formations has the standard ones
    /// (`RULE` version 156): it has in both columns.
    pub scene_formations: SceneFormations,
    /// What an AI ground actor does that drives and gets nowhere (`RULE`
    /// version 157): presses on in Classic, backs off in Enhanced.
    pub way_out: WayOut,
    /// Whether the held Mechs near one that is hit wake with it (`RULE`
    /// version 158): Enhanced's alone.
    pub wake_together: WakeTogether,
    /// How long a held Mech woken by an attack takes to start up (`RULE`
    /// version 159): Enhanced's alone.
    pub quick_start: QuickStart,
    /// Whether a shot does less damage past its listed range (`RULE` version
    /// 160): Enhanced's alone.
    pub range_falloff: RangeFalloff,
    /// Whether an AI pilot fires past his weapons' listed range at who
    /// attacked him (`RULE` version 161): Enhanced's alone.
    pub long_fire: LongFire,
}

impl Rules {
    /// The module's own rules, every one.
    pub const CLASSIC: Self = Self {
        durability_scale: 1.0,
        // The original's shipped level (D6; the owner's option 1).
        difficulty: Difficulty::Medium,
        leg_loss: LegLoss::PerHitDraw,
        armour_facing: ArmourFacing::Legs,
        weapon_fire: WeaponFire::AimDistance,
        ai_aim: AiAim::Fixed,
        ai_line_of_fire: AiLineOfFire::Ignored,
        wreck_clearance: WreckClearance::Ignored,
        flyer_contact: FlyerContact::Collides,
        reticle_lock: ReticleLock::AfterValidation,
        missile_lock: MissileLock::SelectedWeapon,
        // The soft law in Classic too, a correction (V11; the owner's Q19 of
        // stage 6: "the hard panning of the original doesn't sound good.
        // we'll keep our soft panning for both and consider it a bug-fix").
        sound_pan: SoundPan::Soft,
        ground_relief: GroundRelief::Flat,
        ground_relief_strength: GROUND_RELIEF_STRENGTH,
        // A correction in Classic too (the owner's Q3, 2026-10-12).
        hull_alignment: HullAlignment::Realigned,
        // And the lock's sight line (his Q14, 2026-10-14: "Yes, classic
        // too."), from `RULE` version 21.
        missile_sight: MissileSight::Required,
        // A correction in Classic too (the owner, 2026-10-14).
        nuke_markers: NukeMarkers::PassThrough,
        narc_beacon: NarcBeacon::Planted,
        // A correction in Classic too (the owner's Q23, 2026-10-14).
        wreck_parts: WreckParts::Gathered,
        // The original's (the owner's Q8 of stage 2, 2026-10-14).
        missile_aim: MissileAim::Original,
        // The original's (the owner's Q24 of stage 2b, 2026-10-15).
        empty_sections: EmptySections::Standing,
        // The original's (the owner, 2026-10-16: Classic keeps it).
        disable_on_leg: DisableOnLeg::Deadline,
        // The original's (the owner's T3, 2026-10-16: "enhanced-only").
        relief_ai: ReliefAi::Recovered,
        // Both builds' frame for every pair with a vehicle in it (V9; the
        // owner's flight note, 2026-10-18), and two Mechs too since RULE 80
        // (the owner, 2026-10-25: "Classic too").
        pair_frame: PairFrame::Origins,
        // Read only by Enhanced's give-way, so the same in both columns.
        flyer_class: FlyerClass::Drawn,
        // The original's, both builds (V9).
        head_throw: HeadThrow::Thrown,
        // A correction in Classic too (the owner, 2026-10-18; every
        // structure the table names, his Q20 and Q4 of stage 5; the wol
        // trees and gra1's boat, his Q14 of stage 6).
        structure_footing: StructureFooting::SettledDoubtful,
        // A correction in Classic too (the owner's Q14 of stage 5).
        flyer_wrecks: FlyerWrecks::Fall,
        // The original's, both builds (V10; the owner's Q3 of stage 5).
        walk_off: WalkOff::Fall,
        // The owner's departure in Classic too (W12; his Q4 of stage 5,
        // "lets make it both"), mended in Classic too (W14; his Q9 of stage
        // 7, the coordinator's brief: both presets).
        buz1_mesa: Buz1Mesa::Mended,
        // The original's, both builds (V11; the owner's "Agreed.").
        splash_centre: SplashCentre::Origin,
        // Both builds' burn, and the owner's long fall in Classic too (V11;
        // his Q3 and Q2 of stage 6).
        wreck_burn: WreckBurn::Follows,
        // The original's (L10; the owner's Q10 of stage 6).
        ai_probe: AiProbe::Level,
        // Corrections in both presets (G8; the owner's aside under stage
        // 6's Q11, "bugs regardless").
        path_repairs: PathRepairs::Corrected,
        // Both builds' stored sphere (D7; the owner's Q4 of stage 7).
        splash_sphere: SplashSphere::BoxCentre,
        // Both builds' (G9).
        actor_gravity: ActorGravity::Map,
        // Corrections in both presets (G9; the owner's Q20 of stage 7,
        // "classic gets the merc mechs on radar as well").
        spa2_repairs: Spa2Repairs::Corrected,
        // A correction in both presets (G10; the owner's note 1 of stage 7,
        // "we should fix this either way").
        spawn_drop: SpawnDrop::OnSupport,
        // A recovery in both presets (G11; the owner's Q10 of stage 8).
        manoeuvre_gate: ManoeuvreGate::Mechs,
        ai_steering: AiSteering::Recovered,
        // A correction in both presets (G12; the owner's note on mcc1 in
        // stage 9, "So classic needs the fix too"), with gra5's protect
        // closed once its work is done (`RULE` 144; the owner, "Yes,
        // Classic too for GRA5").
        objective_repairs: ObjectiveRepairs::Closed,
        // Corrections in both presets (R11; the owner's Q10 and Q11 of stage
        // 9, and "lets fix it for classic too").
        spawn_placement: SpawnPlacement::Beside,
        obstacle_side: ObstacleSide::Clear,
        // A recovery in both presets (W15; the owner's notes to stage 9's
        // Q18 and Q19, "classic needs the fix too").
        world_collision: WorldCollision::Recovered,
        // A correction in both presets (R11's follow-up; his answer on R11's
        // numbers).
        ai_hold: AiHold::Held,
        ai_reach: AiReach::WhereShort,
        // A recovery in both presets (D9; the owner's flamer note).
        splash_heat: SplashHeat::Unread,
        // A correction in both presets (R12; the owner's Q4 and Q15 of stage
        // 10, "Yes, classic too."); and big1's fighter 4 on ground it takes
        // off from cleanly, a departure in both presets (R18d).
        spawn_clear: SpawnClear::Fighters,
        unbound_targets: UnboundTargets::Corrected,
        jump_landing: JumpLanding::Probed,
        // The flying craft (R13): the owner's corrections and his patrol,
        // in both presets ("Yes, classic too").
        craft_climb: CraftClimb::AtItsRate,
        craft_patrol: CraftPatrol::ClimbOut,
        craft_course: CraftCourse::Prompt,
        // Every formation member at its authored side and heading (R14):
        // this project's misread corrected in both presets.
        formation_frame: FormationFrame::Scene,
        // A flamer brings a Mech's heat no higher than 90 (D10): the
        // owner's departure in both presets ("Yes, classic too").
        flamer_heat_cap: FlamerHeatCap::At(FLAMER_HEAT_CAP),
        // bet2's friendly tank (R15, R15r, R15s, R15u): on its way as its
        // orders send it, fighting back with its turret on the rounds it
        // goes with, its rear armour as its front's and both multiplied,
        // departures in both presets; the owner's tuning (RULE 79): half
        // its rounds back, x1.75.
        tank_drive: TankDrive::Rationed(2),
        tank_armour: TankArmour::RearAsFront(CLASSIC_TANK_ARMOUR_QUARTERS),
        // lut4's ravine group wakes on sight and wol1's defenders engage
        // the rescue helicopter (R16): departures in both presets.
        held_wake: HeldWake::Sighted,
        craft_defence: CraftDefence::Engaged,
        // gra3's deserter on Nav Alpha takes the bribe (G15r): the owner's
        // correction in both presets ("Yes, fix the hole.").
        dependency_repairs: DependencyRepairs::Corrected,
        // spa3's cave at the ground maps' pace (R17): the owner's exception
        // in both presets.
        spa3_pace: Spa3Pace::Ground,
        // The fighters' smoke from behind their engines (R18): this
        // project's misread corrected in both presets.
        craft_trail: CraftTrail::Engines,
        // The player attacks what his shot strikes or he touches (R19):
        // both builds' rule, a recovery in both presets.
        player_attack: PlayerAttack::Struck,
        // bet2's three LBTs never flee (R15t): the owner's departure in both
        // presets.
        lbt_flee: LbtFlee::Never,
        // Debris thrown and falling at the map's gravity (R17b): both
        // builds' rule, corrected in both presets.
        debris_gravity: DebrisGravity::Map,
        // The state entry's two other writes of the order flags (R19s):
        // both builds', a recovery in both presets.
        entry_flags: EntryFlags::BothBuilds,
        // A rising debris card bounces off a roof (R17c): the owner's
        // departure in both presets.
        debris_roof: DebrisRoof::Bounces,
        // The records as recovered (the weapon pace): a departure Enhanced
        // alone takes.
        weapon_pace: WeaponPace::Recovered,
        roof_tiers: RoofTiers::Bare,
        // The original's draws (RULE 84): only a net game takes the
        // presentation's.
        cosmetic_draws: CosmeticDraws::Simulation,
        // A jump up a slope leaves it (RULE 89, ADR 0124): the owner's
        // correction in both presets.
        jump_lift: JumpLift::Climb,
        // The original's drop off an edge (RULE 93).
        walkoff_push: WalkOffPush::Recovered,
        // The original's crawl after a miss (RULE 94).
        missile_let_go: MissileLetGo::Crawl,
        // The original's torso draw for a body hit (RULE 95, ADR 0167).
        torso_draw: TorsoDraw::Drawn,
        // A weapon goes with the part its muzzle hangs under (RULE 95's
        // second column, ADR 0167): the owner's rule in both presets.
        thrown_muzzles: ThrownMuzzles::Destroyed,
        // A weapon with no muzzle of its own borrows one (RULE 97, ADR
        // 0177): the owner's rule in both presets.
        missing_muzzles: MissingMuzzles::Borrowed,
        // A weapon is mounted where the original's MEK join puts it (RULE
        // 98, ADR 0178): the original's rule in both presets.
        mek_join: MekJoin::Original,
        // The drive feels the slope it walks on (RULE 99, ADR 0174): the
        // owner's rule in both presets.
        slope_pull: SlopePull::Pulled,
        // The original's pursuit of a guided missile's target (RULE 100).
        missile_lead: MissileLead::Pursuit,
        // The original's one crowd of bursts for every launcher (RULE 101).
        splash_crowd: SplashCrowd::Shared,
        // A standing turned box collides as it is drawn (RULE 102, ADR
        // 0203): the owner's rule in both presets.
        turned_boxes: TurnedBoxes::OwnFrame,
        // The original's floor plane under a shot with nothing in band
        // (RULE 104): Classic has no relief.
        shot_ground: ShotGround::Plane,
        // The original's floor plane under an actor with nothing in band
        // (RULE 105): Classic has no relief.
        actor_ground: ActorGround::Plane,
        // The DropShip emplacement stands on its origin (RULE 106, ADR
        // 0213): the owner's correction in both presets.
        chassis_roots: ChassisRoots::OnOrigin,
        // The state entry as both builds run it (RULE 107, ADR 0214): the
        // original's own behaviour, in both presets.
        state_entry: StateEntry::Recovered,
        // The floating sheets set down (RULE 108): the owner's correction
        // in both presets.
        sheet_floats: SheetFloats::SetDown,
        // A flying path held over the terrain under it (RULE 109, ADR
        // 0220): the owner's correction in both presets.
        path_clearance: PathClearance::Held,
        // Both builds' rest for a pinned actor and an emplacement (RULE
        // 110): the corrections are Enhanced's column only.
        actor_rest: ActorRest::Before,
        // Both builds' seeker (RULE 111): the sluggish missile is
        // Enhanced's column only.
        missile_agility: MissileAgility::Recovered,
        // Both builds' anti-missile system (RULE 112, ADR 0227).
        anti_missile: AntiMissile::Recovered,
        // A slender box collides as it is drawn (RULE 113, ADR 0234): the
        // owner's correction in both presets.
        slender_boxes: SlenderBoxes::Drawn,
        // Both builds' path (RULE 114, ADR 0235): no relief under Classic.
        path_ground: PathGround::Authored,
        // Both builds' lead velocity (RULE 115, ADR 0236): Classic's seeker
        // is the original's pursuit and reads none.
        lead_rise: LeadRise::Level,
        // An AI Mech keeps off a ground vehicle's path (RULE 116, ADR 0237):
        // the owner's correction in both presets.
        path_keep_off: PathKeepOff::Beside,
        // A wreck with nothing left on it stops no shot (RULE 117, ADR
        // 0238): the owner's correction in both presets.
        stripped_wreck: StrippedWreck::NoTarget,
        // A leading pilot leads its target (RULE 118, ADR 0240): the
        // recovery, the 8-bit build's tilt by the led pitch from RULE 127
        // (the owner on checklist 4; the 16-bit build's before).
        ai_lead: AiLead::BearingAndPitch,
        // A pilot with a mode fires its whole group (RULE 119, ADR 0241):
        // the recovery, both presets.
        ai_group_fire: AiGroupFire::Group,
        // A sealed box collides as it is drawn (RULE 120, ADR 0242): the
        // owner's correction in both presets.
        sealed_boxes: SealedBoxes::Drawn,
        // A craft that lands comes to rest on the ground (RULE 121, ADR
        // 0243): Enhanced's departure, Classic's too from RULE 128 (the
        // owner on checklist 4, "Yes"; both builds' end before).
        landing: Landing::OnGround,
        // A sealed box's floor lowered (RULE 122, ADR 0244): the owner's
        // correction in both presets.
        sealed_floor: SealedFloor::Lowered,
        // An open box collides as it is drawn (RULE 123, ADR 0245): the
        // owner's correction in both presets.
        open_boxes: OpenBoxes::Drawn,
        // An AI Mech backs away in the charge and the unstick (RULE 124,
        // ADR 0246) once its walk cycle reaches the reverse node (RULE 130,
        // ADR 0256): the original's, in both presets.
        ai_backoff: AiBackoff::Cycle,
        // Arm 0 stands off by the pilot's record (RULE 125, ADR 0247): the
        // original's, in both presets.
        ai_standoff: AiStandoff::Record,
        // Both builds' straight line to the goal (RULE 126, ADR 0248).
        craft_routes: CraftRoutes::Straight,
        // The player's group keys sweep the group as the original's do (RULE
        // 129, ADR 0241): the owner's word on checklist 4, Classic's column;
        // with the original's chain trigger and one cursor from RULE 133
        // (ADR 0260, checklist 6, D3 and D4); a group's fire button follows
        // the chain fire and group fire toggle from RULE 134 (ADR 0266,
        // checklist 8, block 1).
        group_keys: GroupKeys::Toggle,
        // An open box's floor lowered (RULE 131, ADR 0257): the owner's
        // correction in both presets.
        open_floor: OpenFloor::Lowered,
        // Classic's AI probes a piece drawn open as its old box (RULE 132,
        // ADR 0258): it steers round it as the original's steered round the
        // box.
        open_probe: OpenProbe::Boxed,
        // A net game's bot turns on the pilot who hits it (RULE 136, ADR
        // 0268): the owner's wish in both presets.
        bot_react: BotReact::Pilot,
        // Checklist 12. One round per recovered cycle.
        machine_gun_rounds: MachineGunRounds::One,
        // An AI actor in `target` turns its torso onto its target (RULE 141,
        // ADR 0281): the original's plain aim routine, both presets.
        target_aim: TargetAim::Torso,
        // No sideways drive (RULE 143, ADR 0283): the original's.
        hover_strafe: HoverStrafe::Off,
        // Nothing keeps craft apart but their spheres (RULE 145, ADR
        // 0288): the original's.
        craft_spacing: CraftSpacing::Off,
        // lut1scn1's trap on its bait (RULE 146, ADR 0309): the DOS
        // release's placement, by the owner's word for both presets.
        trap_markers: TrapMarkers::Dos,
        // A pilot's MASC, the original's (RULE 148, ADR 0319; the owner,
        // 2026-12-23: "Yes, classic gets MASC too").
        masc: Masc::Original,
        // The hired aerotech pilot flies (RULE 150, ADR 0322; the owner,
        // 2026-12-23), and answers nobody, as the original's.
        hired_fighter: HiredFighter::Flown,
        hired_conduct: HiredConduct::Escort,
        hired_model: HiredModel::Own,
        // A wingman is sent back to the player (RULE 151, ADR 0323).
        leader_selector: LeaderSelector::PlayersGroup,
        // A lost arrival is waited for (RULE 152, ADR 0324), as in both builds.
        craft_arrivals: CraftArrivals::Awaited,
        // A fighter without its engines hovers (RULE 153, ADR 0325), as in
        // both builds: `Crashes` here gives Classic the crash.
        engine_loss: EngineLoss::Hovers,
        // sol1's champions start in their caves (RULE 154, ADR 0328), as in
        // the DOS release.
        arena_starts: ArenaStarts::Dos,
        // A Clan Jenner is the Jenner IIC (RULE 155, ADR 0329).
        clan_jenner: ClanJenner::Iic,
        // wou1's lance stands in its formation (RULE 156, ADR 0330).
        scene_formations: SceneFormations::Standard,
        // An actor that gets nowhere presses on (RULE 157, ADR 0331), as in
        // both builds: `BacksOff` here gives Classic the way out.
        way_out: WayOut::Presses,
        // A held Mech wakes alone (RULE 158, ADR 0334).
        wake_together: WakeTogether::Alone,
        // A Mech woken by an attack starts from cold (RULE 159, ADR 0334).
        quick_start: QuickStart::Cold,
        // A shot does all of its damage to the end of its flight (RULE 160,
        // ADR 0335).
        range_falloff: RangeFalloff::Whole,
        // An AI pilot fires inside his listed ranges alone (RULE 161, ADR
        // 0335).
        long_fire: LongFire::Listed,
    };

    /// The project's departures, every one: the default.
    pub const ENHANCED: Self = Self {
        // Doubled before `RULE` version 39 (ADR 0014); the original's
        // difficulty in its place since (D6; the owner's option 1).
        durability_scale: 1.0,
        difficulty: Difficulty::Medium,
        leg_loss: LegLoss::HoldsOnce,
        armour_facing: ArmourFacing::Torso,
        weapon_fire: WeaponFire::Converged,
        ai_aim: AiAim::Closing,
        ai_line_of_fire: AiLineOfFire::Required,
        wreck_clearance: WreckClearance::KeepClear,
        flyer_contact: FlyerContact::GivesWay,
        reticle_lock: ReticleLock::FirstPress,
        missile_lock: MissileLock::AnyLauncher,
        sound_pan: SoundPan::Soft,
        // **On at strength 20** (the owner's T1, 2026-10-16: "Yes."), from
        // `RULE` version 29; off at strength 1 before it.
        ground_relief: GroundRelief::Detailed,
        ground_relief_strength: ENHANCED_GROUND_RELIEF_STRENGTH,
        hull_alignment: HullAlignment::Realigned,
        missile_sight: MissileSight::Required,
        nuke_markers: NukeMarkers::PassThrough,
        narc_beacon: NarcBeacon::Planted,
        wreck_parts: WreckParts::Gathered,
        // The sphere's centre (the owner's option 3, 2026-10-15, after MC7's
        // comparison): a lofted salvo at middle pitch never hovers, a
        // building takes the whole salvo, and no arrival is a dud.
        missile_aim: MissileAim::SphereCentre,
        empty_sections: EmptySections::Standing,
        // On a lost leg (the owner, 2026-10-16, after the read of rog1's
        // objective).
        disable_on_leg: DisableOnLeg::LegLost,
        // Taught the relief (the owner's T3, 2026-10-16).
        relief_ai: ReliefAi::Aware,
        pair_frame: PairFrame::Origins,
        flyer_class: FlyerClass::Drawn,
        head_throw: HeadThrow::Thrown,
        structure_footing: StructureFooting::SettledDoubtful,
        flyer_wrecks: FlyerWrecks::Fall,
        walk_off: WalkOff::Fall,
        buz1_mesa: Buz1Mesa::Mended,
        splash_centre: SplashCentre::Origin,
        wreck_burn: WreckBurn::Follows,
        // Following the ground (L10; the owner's Q10 of stage 6).
        ai_probe: AiProbe::Ground,
        path_repairs: PathRepairs::Corrected,
        splash_sphere: SplashSphere::BoxCentre,
        actor_gravity: ActorGravity::Map,
        spa2_repairs: Spa2Repairs::Corrected,
        spawn_drop: SpawnDrop::OnSupport,
        manoeuvre_gate: ManoeuvreGate::Mechs,
        // Round an obstacle at speed (R10; the owner's Q12 and Q21 of stage
        // 7).
        ai_steering: AiSteering::Round,
        // gra5's protect closed once its work is done (`RULE` 144, a
        // tester of gra5scn1), Classic's column too.
        objective_repairs: ObjectiveRepairs::Closed,
        // Beside a building it was authored inside (R11; the owner's Q10 of
        // stage 9).
        spawn_placement: SpawnPlacement::Beside,
        obstacle_side: ObstacleSide::Clear,
        world_collision: WorldCollision::Recovered,
        ai_hold: AiHold::Held,
        ai_reach: AiReach::WhereShort,
        // A recovery in both presets (D9; the owner's flamer note).
        splash_heat: SplashHeat::Unread,
        // And big1's fighter 4 on ground it takes off from cleanly (R18d),
        // a departure in both presets.
        spawn_clear: SpawnClear::Fighters,
        unbound_targets: UnboundTargets::Corrected,
        jump_landing: JumpLanding::Probed,
        // The flying craft (R13): the owner's corrections and his patrol,
        // in both presets ("Yes, classic too").
        craft_climb: CraftClimb::AtItsRate,
        craft_patrol: CraftPatrol::ClimbOut,
        craft_course: CraftCourse::Prompt,
        // Every formation member at its authored side and heading (R14):
        // this project's misread corrected in both presets.
        formation_frame: FormationFrame::Scene,
        // A flamer brings a Mech's heat no higher than 90 (D10): the
        // owner's departure in both presets ("Yes, classic too").
        flamer_heat_cap: FlamerHeatCap::At(FLAMER_HEAT_CAP),
        // bet2's friendly tank (R15, R15r, R15s, R15u): on its way as its
        // orders send it, fighting back with its turret on the rounds it
        // goes with, its rear armour as its front's and both multiplied,
        // departures in both presets; the owner's tuning (RULE 79): its fight
        // split between two LBTs, no rounds back, x5.25.
        tank_drive: TankDrive::Split,
        tank_armour: TankArmour::RearAsFront(ENHANCED_TANK_ARMOUR_QUARTERS),
        // lut4's ravine group wakes on sight and wol1's defenders engage
        // the rescue helicopter (R16): departures in both presets.
        held_wake: HeldWake::Sighted,
        craft_defence: CraftDefence::Engaged,
        // gra3's deserter on Nav Alpha takes the bribe (G15r): the owner's
        // correction in both presets ("Yes, fix the hole.").
        dependency_repairs: DependencyRepairs::Corrected,
        // spa3's cave at the ground maps' pace (R17): the owner's exception
        // in both presets.
        spa3_pace: Spa3Pace::Ground,
        // The fighters' smoke from behind their engines (R18): this
        // project's misread corrected in both presets.
        craft_trail: CraftTrail::Engines,
        // The player attacks what his shot strikes or he touches (R19):
        // both builds' rule, a recovery in both presets.
        player_attack: PlayerAttack::Struck,
        // bet2's three LBTs never flee (R15t): the owner's departure in both
        // presets.
        lbt_flee: LbtFlee::Never,
        // Debris thrown and falling at the map's gravity (R17b): both
        // builds' rule, corrected in both presets.
        debris_gravity: DebrisGravity::Map,
        // The state entry's two other writes of the order flags (R19s):
        // both builds', a recovery in both presets.
        entry_flags: EntryFlags::BothBuilds,
        // A rising debris card bounces off a roof (R17c): the owner's
        // departure in both presets.
        debris_roof: DebrisRoof::Bounces,
        // Gauss and PPC retimed, the autocannons at MechWarrior 5's tier-1
        // cooldowns, the balance pass over them (RULE 96) and the range
        // pass over that (RULE 103): the owner's departure, Enhanced's
        // column only.
        weapon_pace: WeaponPace::Ranged,
        roof_tiers: RoofTiers::Raised,
        // The original's draws (RULE 84): only a net game takes the
        // presentation's.
        cosmetic_draws: CosmeticDraws::Simulation,
        // A jump up a slope leaves it (RULE 89, ADR 0124): the owner's
        // correction in both presets.
        jump_lift: JumpLift::Climb,
        // A slow walk-off pushed out from the wall (RULE 93, ADR 0128).
        walkoff_push: WalkOffPush::Clear,
        // A missed missile lets go and flies on straight (RULE 94, ADR 0163).
        missile_let_go: MissileLetGo::LetGo,
        // The original's torso draw for a body hit (RULE 95, ADR 0167): a
        // correction in both presets.
        torso_draw: TorsoDraw::Drawn,
        // A weapon goes with the part its muzzle hangs under (RULE 95's
        // second column, ADR 0167): the owner's rule in both presets.
        thrown_muzzles: ThrownMuzzles::Destroyed,
        // A weapon with no muzzle of its own borrows one (RULE 97, ADR
        // 0177): the owner's rule in both presets.
        missing_muzzles: MissingMuzzles::Borrowed,
        // A weapon is mounted where the original's MEK join puts it (RULE
        // 98, ADR 0178): the original's rule in both presets.
        mek_join: MekJoin::Original,
        // The drive feels the slope it walks on (RULE 99, ADR 0174): the
        // owner's rule in both presets.
        slope_pull: SlopePull::Pulled,
        // A guided missile leads its target (RULE 100, ADR 0199).
        missile_lead: MissileLead::Lead,
        // Launchers fired together add up (RULE 101, ADR 0204).
        splash_crowd: SplashCrowd::PerLauncher,
        // A standing turned box collides as it is drawn (RULE 102, ADR
        // 0203): the owner's rule in both presets.
        turned_boxes: TurnedBoxes::OwnFrame,
        // A shot over a relief basin meets the relief, not the plane
        // (RULE 104, ADR 0210).
        shot_ground: ShotGround::Relief,
        // An actor in the air over a relief basin falls to the relief, not
        // onto the plane (RULE 105, ADR 0212).
        actor_ground: ActorGround::Relief,
        // The DropShip emplacement stands on its origin (RULE 106, ADR
        // 0213): the owner's correction in both presets.
        chassis_roots: ChassisRoots::OnOrigin,
        // The state entry as both builds run it (RULE 107, ADR 0214): the
        // original's own behaviour, in both presets.
        state_entry: StateEntry::Recovered,
        // The floating sheets set down (RULE 108): the owner's correction
        // in both presets.
        sheet_floats: SheetFloats::SetDown,
        // A flying path held over the terrain under it (RULE 109, ADR
        // 0220): the owner's correction in both presets.
        path_clearance: PathClearance::Held,
        // A pinned actor on the plane and an emplacement on its surface
        // (RULE 110, ADR 0221): the owner's corrections, Enhanced's column.
        actor_rest: ActorRest::Settled,
        // A guided missile but a Streak turns less sharply (RULE 111, ADR
        // 0226): the owner's departure, Enhanced's column.
        missile_agility: MissileAgility::Sluggish,
        // The anti-missile system with the owner's odds (RULE 112, ADR
        // 0227).
        anti_missile: AntiMissile::Tuned,
        // A slender box collides as it is drawn (RULE 113, ADR 0234): the
        // owner's correction in both presets.
        slender_boxes: SlenderBoxes::Drawn,
        // A scripted ground vehicle rests on the relief (RULE 114, ADR
        // 0235): the owner's departure, Enhanced's column.
        path_ground: PathGround::OnRelief,
        // A guided missile leads a walker by the ground's rise (RULE 115,
        // ADR 0236): the owner's correction, Enhanced's column.
        lead_rise: LeadRise::Ground,
        // An AI Mech keeps off a ground vehicle's path (RULE 116, ADR 0237):
        // the owner's correction in both presets.
        path_keep_off: PathKeepOff::Beside,
        // A wreck with nothing left on it stops no shot (RULE 117, ADR
        // 0238): the owner's correction in both presets.
        stripped_wreck: StrippedWreck::NoTarget,
        // A leading pilot leads its target (RULE 118, ADR 0240): the
        // recovery, the 8-bit build's tilt by the led pitch.
        ai_lead: AiLead::BearingAndPitch,
        // A pilot with a mode fires its whole group (RULE 119, ADR 0241):
        // the recovery, both presets.
        ai_group_fire: AiGroupFire::Group,
        // A sealed box collides as it is drawn (RULE 120, ADR 0242): the
        // owner's correction in both presets.
        sealed_boxes: SealedBoxes::Drawn,
        // A craft that lands comes to rest on the ground (RULE 121, ADR
        // 0243): the owner's departure, Enhanced's column.
        landing: Landing::OnGround,
        // A sealed box's floor lowered (RULE 122, ADR 0244): the owner's
        // correction in both presets.
        sealed_floor: SealedFloor::Lowered,
        // An open box collides as it is drawn (RULE 123, ADR 0245): the
        // owner's correction in both presets.
        open_boxes: OpenBoxes::Drawn,
        // An AI Mech backs away in the charge and the unstick (RULE 124,
        // ADR 0246) once its walk cycle reaches the reverse node (RULE 130,
        // ADR 0256): the original's, in both presets.
        ai_backoff: AiBackoff::Cycle,
        // Arm 0 stands off by the pilot's record (RULE 125, ADR 0247): the
        // original's, in both presets.
        ai_standoff: AiStandoff::Record,
        // A craft the route table names flies its waypoints (RULE 126, ADR
        // 0248): the owner's departure, Enhanced's column.
        craft_routes: CraftRoutes::Routed,
        // The walk Enhanced flies: one weapon a group key press (RULE 129),
        // with a fire mode a weapon group from RULE 135 (ADR 0267, the
        // owner's ask of 2026-12-09), every held group key firing its own
        // group from RULE 137 (ADR 0272, checklist 9, block 8), a weapon in
        // several groups or none from RULE 142 (ADR 0282, tester item 29).
        group_keys: GroupKeys::Shared,
        // An open box's floor lowered (RULE 131, ADR 0257): the owner's
        // correction in both presets.
        open_floor: OpenFloor::Lowered,
        // Enhanced's AI probes the drawn piece (RULE 132).
        open_probe: OpenProbe::Drawn,
        // A net game's bot turns on the pilot who hits it (RULE 136, ADR
        // 0268): the owner's wish in both presets.
        bot_react: BotReact::Pilot,
        // A machine gun's three rounds a unit (RULE 138, ADR 0276): the
        // owner's tracers, checklist 10, line 7.2.
        machine_gun_rounds: MachineGunRounds::Three,
        // An AI actor in `target` turns its torso onto its target (RULE 141,
        // ADR 0281): the original's plain aim routine, both presets.
        target_aim: TargetAim::Torso,
        // A hovercraft seat strafes (RULE 143, ADR 0283): the tester
        // batch's item 30.
        hover_strafe: HoverStrafe::Strafe,
        // A fighter gives way to another of its flight (RULE 145, ADR
        // 0288): a tester of spa2scn1.
        craft_spacing: CraftSpacing::Kept,
        // lut1scn1's trap on its bait (RULE 146, ADR 0309): a tester of
        // Luthien's first mission.
        trap_markers: TrapMarkers::Dos,
        // A pilot's MASC, MechWarrior Online's (RULE 148, ADR 0320).
        masc: Masc::Online,
        // The hired aerotech pilot flies (RULE 149, ADR 0321), answers a
        // craft that comes after him and gets away from anything else that
        // shoots at him (RULE 150, ADR 0322).
        hired_fighter: HiredFighter::Flown,
        hired_conduct: HiredConduct::Evades,
        hired_model: HiredModel::Own,
        // A wingman is sent back to the player (RULE 151, ADR 0323).
        leader_selector: LeaderSelector::PlayersGroup,
        // A lost arrival is granted (RULE 152, ADR 0324).
        craft_arrivals: CraftArrivals::Granted,
        // A fighter without its engines crashes (RULE 153, ADR 0325).
        engine_loss: EngineLoss::Crashes,
        // sol1's champions start in their caves (RULE 154, ADR 0328).
        arena_starts: ArenaStarts::Dos,
        // A Clan Jenner is the Jenner IIC (RULE 155, ADR 0329).
        clan_jenner: ClanJenner::Iic,
        // wou1's lance stands in its formation (RULE 156, ADR 0330).
        scene_formations: SceneFormations::Standard,
        // An actor that gets nowhere backs off (RULE 157, ADR 0331).
        way_out: WayOut::BacksOff,
        // The held Mechs near one that is hit wake with it (RULE 158, ADR
        // 0334).
        wake_together: WakeTogether::Together,
        // A Mech woken by an attack starts in three seconds (RULE 159, ADR
        // 0334).
        quick_start: QuickStart::Quick,
        // A shot does less damage past its listed range (RULE 160, ADR 0335).
        range_falloff: RangeFalloff::Falls,
        // An AI pilot answers fire from past his weapons' listed range (RULE
        // 161, ADR 0335).
        long_fire: LongFire::Long,
    };

    /// The column these settings match, or Custom. **The difficulty is not
    /// compared** (D6): both columns carry MEDIUM, and the level is a
    /// setting of its own, as the original's options page has it, so
    /// Classic at HARD is still Classic. **Nor are the cosmetic draws**
    /// (`RULE` 84): a net game's presentation draws keep its preset.
    #[must_use]
    pub fn preset(&self) -> Preset {
        let compared = Self {
            difficulty: Self::CLASSIC.difficulty,
            cosmetic_draws: Self::CLASSIC.cosmetic_draws,
            ..*self
        };
        if compared == Self::CLASSIC {
            Preset::Classic
        } else if compared == Self::ENHANCED {
            Preset::Enhanced
        } else {
            Preset::Custom
        }
    }
}

impl Default for Rules {
    fn default() -> Self {
        Self::ENHANCED
    }
}

/// How the hardware device samples its textures. **Linear in both columns**
/// since wave 5's stage 2 (the owner, 2026-10-14: "the bilinear texture
/// filtering is missing in classic mode, should be on too"): a correction
/// Classic takes. The filter the device draws with is the machine's Graphics
/// setting, chosen when the device comes up; the column records it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextureFilter {
    Nearest,
    Linear,
}

/// How a palette fade is shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fades {
    Lookup,
    Analytic,
}

/// How a hurt section is shaded. **Graded in both columns** since wave 5's
/// stage 2 (the owner, 2026-10-14: "Damaged part darkening seems to be
/// missing in classic mode"): a correction Classic takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DamageShade {
    /// The map's own arm: white on 21 maps, black at once on 47. The
    /// original's, kept as the control (`MERCS_DAMAGE_SHADE=classic`).
    MapsOwn,
    /// Graded down to black on every map.
    Graded,
}

/// Where an effect sits against the world's depth. **Sorted in both
/// columns** since wave 5's stage 2 (the owner, 2026-10-14: "Classic mode
/// still has weapon effects, smoke, explosions etc rendering through
/// geometry and through the cockpit"): a correction Classic takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EffectDepth {
    /// In front of the whole world, as the original's devices draw them.
    /// The control (`MERCS_EFFECT_DEPTH=classic`).
    InFront,
    Sorted,
}

/// Which way the death explosion's card faces.
/// [ADR 0039](../../../docs/decisions/0039-the-death-explosion-faces-the-camera.md).
///
/// **Both columns turn it to the eye** since round nine (2026-11-06, the
/// owner: "Centre explosion card for a mech explosion in classic mode
/// displays on an arbitrary yaw axis rather than facing the player's view.
/// Lets fix that."): a correction Classic takes, as the effect depth is.
/// The fixed card stays as the control (`MERCS_DEATH_CARD=classic`, the
/// options page's box), and like the three corrections of 2026-10-14 it is
/// not the look's era: [`Presentation::look_preset`], the save's reading of
/// a career's column and the client's Classic look set it aside.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeathCard {
    /// The original's, both builds: the card keeps the rotation its spawner
    /// gives it, the identity, so it faces the world's `-Z` whatever the
    /// Mech's heading or the eye, is seen edge-on from the side and is
    /// culled from behind.
    Fixed,
    /// The card turns its face to the eye, from any side and from above.
    FacesCamera,
}

/// What becomes of the sprite tool's corner marks: a lone texel at
/// transparency 238 on an image's corner, which the shipped device draws as
/// a faint dot. [ADR 0042](../../../docs/decisions/0042-the-sprite-corner-marks-are-cleared.md).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CornerMarks {
    /// The original's: drawn at one level in fifteen.
    Kept,
    /// Cleared when the images load.
    Cleared,
}

/// Which Mechs are drawn: the archive's, or the remade models on the
/// original's rig where a chassis has one ([ADR 0043](../../../docs/decisions/0043-remade-mechs.md)).
/// Presentation only: the simulation keeps the archive's rig either way.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MechModels {
    /// The original's models.
    Archive,
    /// The remade models, on the hardware renderer, where a chassis has a
    /// package, and the archive's for every other chassis (a mixed roster
    /// is normal): Enhanced's column since `RULE` version 51 (B13).
    Remade,
}

/// How a Mech's legs are drawn: the original's walk cycle played on the
/// tick, or planted by inverse kinematics on that cycle
/// ([ADR 0109](../../../docs/decisions/0109-enhanced-plants-a-mechs-feet.md),
/// `RULE` version 83, `docs/PLAN_MECH_IK.md`). Presentation only: the
/// simulation keeps the archive's static rig either way.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MechGait {
    /// The recovered cycle on the mission tick, stood on its lowest foot.
    Recovered,
    /// The feet planted: the cycle retimed by distance, footholds locked
    /// through the stance, the legs solved to the ground, a calmer bob.
    Planted,
}

/// How the cockpit view takes the torso's tilt: the original's, where the
/// view stays level and the reticle rides the tilt up and down the frame, or
/// the modern one, where the view follows the aim and the reticle stays in
/// the middle ([ADR 0044](../../../docs/decisions/0044-the-pilot-sits-inside-the-remade-mech.md)).
/// Presentation only: the aim is the same either way.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ViewPitch {
    /// The original's: a level view and a travelling reticle.
    Level,
    /// The view follows the aim; the reticle is centred.
    Centred,
}

/// Whose triangles the GPU world renderer draws a face with whose texels are
/// not one affine map of its corners, once the frame's edge or the near
/// plane cuts it ([ADR 0045](../../../docs/decisions/0045-the-resident-world-renderer.md)).
/// Presentation only, and only the GPU world renderer's: the stage, and so
/// the CPU world renderer and the software renderer, always draws the
/// original's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WorldFan {
    /// The original's: the cut polygon fanned from its first corner left,
    /// so the face's texels move as the edge crosses it.
    Original,
    /// The face's own triangles, so its texels stay put.
    Faces,
}

/// **How far a point light reaches** (a missile's, a shot's, an explosion's;
/// [ADR 0052](../../../docs/decisions/0052-point-lights-fall-off.md)): the
/// original's box, which lights every face it reaches at full, or a falloff
/// with distance that ends at the light's radius. Presentation only: no
/// light reaches the simulation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LightLaw {
    /// The original's: every face whose test point lies in the light's box,
    /// at full, by the cosine.
    Box,
    /// The owner's (Q8 of the wave 4 review): weighed `(1 - (d / r)²)²` at
    /// distance `d`, nothing at the radius and beyond.
    Falloff,
}

/// **The smoke and fire cards** (wave 5, E5;
/// `docs/world-assets/effect-cards.md`): the world faces the 8-bit build's
/// map libraries bind to looping smoke and fire animations and Titanium's
/// archive leaves unbound. Presentation only: nothing simulated reads a
/// drawn image.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EffectCards {
    /// The original's, as the 8-bit build draws them: bound as its map
    /// libraries bind them, animated by the registry's frame clock (the
    /// owner, 2026-10-12: "displayed as we've now recovered them").
    Recovered,
    /// Left out, as Titanium's build draws them, until the Enhanced effects
    /// stream recreates them as lit particle plumes.
    Omitted,
}

/// **Which recordings a mission's CD track plays** (wave 5, M5; the
/// mission-music ADR). The track itself is the original's choice in both:
/// the scene's `MUSI`, through its `MUS` record. Sound only: nothing drawn,
/// stepped or recorded reads it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Soundtrack {
    /// The player's own copy of the original CD's tracks, from a folder they
    /// name; the remade set where none is named, and said so.
    Originals,
    /// The owner's remade set, committed with the client: remade track NN
    /// for CD track NN+1.
    Remade,
}

/// **How a mission's track repeats.** The original plays the CD track to its
/// end and its poll restarts it up to two seconds later (`0x1000FB6D`), so
/// a disc track's mastered tail and the poll make a gap of 4-6 s.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MusicLoop {
    /// The original's: to the end, then the next two-second poll.
    Disc,
    /// The end runs straight into the start, with no gap.
    Seamless,
}

/// **The sky a flight draws** (wave 5, S7; ADR 0047 decisions 13, 17 and
/// 19-21). Presentation only: nothing simulated reads a drawn sky, and the
/// weather the modern sky draws is visual. A mission whose backdrop is not a
/// planet's dome (a space dome, or none) draws the original's under any of
/// them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SkyStyle {
    /// The original's dome as flown: the mission's fill behind a painted
    /// ring, a scrolling cloud sheet and the sun and moon panels.
    Original,
    /// The remade sky (T5): the dome's own layers made again at a higher
    /// resolution and drawn at infinity.
    Remade,
    /// The modern sky (N13, N17): a sky read from the mission's own light,
    /// fog and dome, three cloud layers, the weather table's weather and
    /// the ring's skyline built into distant spires.
    Modern,
}

/// **What falls round the eye** where a mission's `WTHR` record asks for
/// rain, snow or ash (wave 5, W7; ADR 0047 decision 24; the owner's Q62:
/// "classic should get the recovered falls as a correction and enhanced
/// gets a modern near-field rain/snow pass"). Presentation only: both
/// builds draw their falls off the simulation's shared random stream, this
/// client off its own, so nothing simulated reads a fall. The lightning on
/// the rain maps rides on the modern pass.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Falls {
    /// Nothing falls, as this client drew every flight before W7: the
    /// lever's control and a recording's that predates the setting.
    None,
    /// The original's own falls, recovered from both builds: nine cells of
    /// streaks or dashes round the camera
    /// (`docs/reverse-engineering/weather.md`).
    Recovered,
    /// A modern near-field pass of rain, snow or ash round the eye, from the
    /// weather table, and lightning on the rain maps.
    Modern,
}

/// **How a helicopter's rotor disc is drawn** (wave 5, V11; the owner's note
/// 1 of stage 6, "Helicopter blades not currently showing, just a grey
/// circle", and his answer after the stage 7 research: "The rotor under
/// classic can be the 8-bit original path. For enhanced I think we can
/// replace it with something new and modern."). The disc is a class 2 face
/// (word `0x2447`, registry id `0x147`): the 8-bit build's dispatcher draws it
/// keyed with the id's current frame (`0x1003D125`, the nine-frame blur
/// `A9HELE01`-`09`), the 16-bit build's has no class 2 arm and draws nothing,
/// and this client drew it as a flat grey disc, neither build's picture.
/// Presentation only: the disc has no collider.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rotor {
    /// The 8-bit build's: the registry's current frame of the id the disc
    /// names, keyed, cycling on the registry's clock.
    Flipbook,
    /// A modern rotor: the disc spun about its hub at a rotor's rate, drawn
    /// as four motion-blurred blades over a faint disc; a wreck's blades
    /// stand still.
    Spun,
    /// A remade blur: the nine frames redrawn at four times the resolution,
    /// cycling at an 18-tick period.
    Blur,
}

/// **Where the thermal view's filter falls** (wave 5, B12; the owner's
/// note 3 of stage 7: "With thermal optics running, lets only apply the
/// thermal optics filter to anything visible through the cockpit glass,
/// not the rest of the cockpit, it can add a slight orange glow
/// (proportionate to what's visible through the glass) to the cockpit as
/// ambiance, however", and of Classic: "Agreed, Enhanced only"). The
/// original's `INFRARED` key (`l`, light amplification: `0x100272F7`
/// through `0x1001F733`) fades the display to palette slot 12, which the
/// original's display applies to the whole picture. Presentation only:
/// nothing simulated reads a drawn pixel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Thermal {
    /// The original's: the whole picture read back through the palette on
    /// display, the cockpit with it.
    Whole,
    /// Under the remade cockpit's interior, the world seen through its
    /// glass alone, the interior lit by a glow in proportion to what the
    /// glass shows; with no interior drawn, the whole picture as the
    /// original's.
    Glass,
}

/// Which HUD a flight draws: the original's, recovered to the pixel, or
/// the Enhanced HUD (`docs/PLAN_ENHANCED_HUD.md`, E8), which also carries the
/// remade cockpit's designed screens. Presentation only: both read the same
/// state and nothing reads either back.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HudStyle {
    /// The original's HUD, and the cockpit screens' stand-ins.
    Original,
    /// The Enhanced HUD over the original's, the elements it replaces left
    /// out, and the cockpit screens' pages.
    Enhanced,
}

/// The presentation group, beside the ruleset and not inside it: a player
/// may want the original's rules with a modern picture, or the reverse.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Presentation {
    pub texture_filter: TextureFilter,
    pub fades: Fades,
    /// The finished software frame quantised through the display palette.
    pub eight_bit_look: bool,
    pub damage_shade: DamageShade,
    pub effect_depth: EffectDepth,
    pub death_card: DeathCard,
    pub corner_marks: CornerMarks,
    pub mech_models: MechModels,
    pub view_pitch: ViewPitch,
    pub hud: HudStyle,
    pub world_fan: WorldFan,
    pub light_law: LightLaw,
    pub effect_cards: EffectCards,
    /// The sky. [`Self::look_preset`] sets it aside: choosing a sky moves
    /// the sky and nothing else.
    pub sky: SkyStyle,
    /// What falls round the eye, and the rain maps' lightning.
    /// [`Self::look_preset`] sets it aside as it does the sky.
    pub falls: Falls,
    /// How a helicopter's rotor disc is drawn (`RULE` version 36, a
    /// placeholder). [`Self::look_preset`] sets it aside as it does the sky.
    pub rotor: Rotor,
    /// Where the thermal view's filter falls (`RULE` version 41, a
    /// placeholder; B12). [`Self::look_preset`] sets it aside as it does
    /// the sky.
    pub thermal: Thermal,
    /// Sound, not picture: [`Self::look_preset`] sets it aside.
    pub soundtrack: Soundtrack,
    /// Sound, not picture, likewise.
    pub music_loop: MusicLoop,
    /// How a Mech's legs are drawn (`RULE` version 83, ADR 0109).
    pub mech_gait: MechGait,
}

impl Presentation {
    /// The original's picture, but for the corrections the owner asked
    /// Classic to take (wave 5, stage 2, 2026-10-14): the linear filter, the
    /// graded damage shade and the sorted effect depth. [`Self::CLASSIC_UNCORRECTED`]
    /// is the column before them.
    pub const CLASSIC: Self = Self {
        texture_filter: TextureFilter::Linear,
        fades: Fades::Lookup,
        eight_bit_look: true,
        damage_shade: DamageShade::Graded,
        effect_depth: EffectDepth::Sorted,
        // A correction (the owner, round nine, 2026-11-06: "Lets fix
        // that"): both builds draw it fixed. ADR 0039.
        death_card: DeathCard::FacesCamera,
        corner_marks: CornerMarks::Kept,
        mech_models: MechModels::Archive,
        view_pitch: ViewPitch::Level,
        hud: HudStyle::Original,
        world_fan: WorldFan::Original,
        light_law: LightLaw::Box,
        effect_cards: EffectCards::Recovered,
        sky: SkyStyle::Original,
        // A correction (the owner's Q62, W7): both builds drew them.
        falls: Falls::Recovered,
        // The 8-bit build's blur (the owner, after the stage 7 research).
        rotor: Rotor::Flipbook,
        // The original's whole picture (the owner of note 3 of stage 7:
        // "Agreed, Enhanced only").
        thermal: Thermal::Whole,
        soundtrack: Soundtrack::Originals,
        music_loop: MusicLoop::Disc,
        // The original's cycle to the frame (the owner, 2026-10-28).
        mech_gait: MechGait::Recovered,
    };

    /// **Classic's column as it stood before `RULE` version 22**: the
    /// nearest filter, the map's own damage arm and
    /// effects in front of the world, the original's artefacts. A save
    /// written before then that recorded this column was a Classic career,
    /// and loads as [`Self::CLASSIC`] (`save::read_ruleset`). Its death card
    /// is the fixed one, Classic's until round nine, which every save of
    /// then recorded.
    pub const CLASSIC_UNCORRECTED: Self = Self {
        texture_filter: TextureFilter::Nearest,
        damage_shade: DamageShade::MapsOwn,
        effect_depth: EffectDepth::InFront,
        death_card: DeathCard::Fixed,
        ..Self::CLASSIC
    };

    pub const ENHANCED: Self = Self {
        texture_filter: TextureFilter::Linear,
        fades: Fades::Analytic,
        eight_bit_look: false,
        damage_shade: DamageShade::Graded,
        effect_depth: EffectDepth::Sorted,
        death_card: DeathCard::FacesCamera,
        corner_marks: CornerMarks::Cleared,
        // The remade wherever a chassis has a package, the archive's
        // elsewhere (the owner's Q13 of stage 8: "yes"; `RULE` version 51, a
        // placeholder, B13, ADR 0071). The archive's before, "until every
        // chassis has a remade package" (his answer 2, ADR 0043).
        mech_models: MechModels::Remade,
        // The owner's call, 2026-09-27: the modern way.
        view_pitch: ViewPitch::Centred,
        hud: HudStyle::Enhanced,
        // The owner's answer 2 of wave 1 (2026-10-03): the faces' own.
        world_fan: WorldFan::Faces,
        // The owner's choice after flying both (2026-10-12, ADR 0052).
        light_law: LightLaw::Falloff,
        // Until the Enhanced effects stream's plumes (the owner, 2026-10-12).
        effect_cards: EffectCards::Omitted,
        // The owner asked whether it was rolled in (2026-10-14), and chose
        // to have it after stage 2b's lanes: the modern sky (S7).
        sky: SkyStyle::Modern,
        // The owner's Q62 and Q64 (W7): the modern pass and the lightning.
        falls: Falls::Modern,
        // "something new and modern" (the owner, after the stage 7
        // research): the coordinator's design, the spun blades (V11).
        rotor: Rotor::Spun,
        // Through the glass, the cockpit glowing (the owner's note 3 of
        // stage 7, B12).
        thermal: Thermal::Glass,
        // The owner's remade set (2026-10-13), looped with no gap: the
        // coordinator's call, the original's gap being the disc's
        // mastered silence.
        soundtrack: Soundtrack::Remade,
        music_loop: MusicLoop::Seamless,
        // Planted feet on every chassis (the owner, 2026-10-28, ADR 0109).
        mech_gait: MechGait::Planted,
    };

    #[must_use]
    pub fn preset(&self) -> Preset {
        if *self == Self::CLASSIC {
            Preset::Classic
        } else if *self == Self::ENHANCED {
            Preset::Enhanced
        } else {
            Preset::Custom
        }
    }

    /// **The preset of the picture alone**: the soundtrack and its loop set
    /// aside, so that choosing what a mission plays never changes what it
    /// draws (the shadows' and the world's repairs follow the preset).
    ///
    /// **And the three corrections both columns take** (the texture filter,
    /// the damage shade and the effect depth; the owner, 2026-10-14): each
    /// keeps the original's artefact as a control, and turning one back
    /// moves that one thing, not the look's era. So Classic's column before
    /// the corrections, [`Self::CLASSIC_UNCORRECTED`], is Classic's look.
    /// **And the death card**, which both columns turn to the eye since
    /// round nine (ADR 0039), likewise: a Classic career saved before then
    /// with the fixed card is still Classic's look.
    ///
    /// **And the sky** (S7): a flight that chooses another sky (the remade
    /// one under Enhanced, or the original's for a comparison) keeps its
    /// look's shadows and world, which this preset routes. **And the
    /// falls** (W7), likewise, **and the rotor** (V11), **and the thermal
    /// view's filter** (B12).
    #[must_use]
    pub fn look_preset(&self) -> Preset {
        let with_sound_of = |column: Self| Self {
            sky: column.sky,
            falls: column.falls,
            rotor: column.rotor,
            thermal: column.thermal,
            soundtrack: column.soundtrack,
            music_loop: column.music_loop,
            texture_filter: column.texture_filter,
            damage_shade: column.damage_shade,
            effect_depth: column.effect_depth,
            death_card: column.death_card,
            ..*self
        };
        if with_sound_of(Self::CLASSIC) == Self::CLASSIC {
            Preset::Classic
        } else if with_sound_of(Self::ENHANCED) == Self::ENHANCED {
            Preset::Enhanced
        } else {
            Preset::Custom
        }
    }
}

impl Default for Presentation {
    fn default() -> Self {
        Self::ENHANCED
    }
}

/// Both groups: what a career records it was played under.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Ruleset {
    pub rules: Rules,
    pub presentation: Presentation,
}

impl Ruleset {
    pub const CLASSIC: Self = Self {
        rules: Rules::CLASSIC,
        presentation: Presentation::CLASSIC,
    };

    pub const ENHANCED: Self = Self {
        rules: Rules::ENHANCED,
        presentation: Presentation::ENHANCED,
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Runs every row of a table whatever the rows before it did, and fails
    /// once, naming every row that failed (each failing row's own assertion
    /// message is printed above that line).
    fn run_rows(rows: &[(&str, fn())]) {
        let mut failed = Vec::new();
        for &(name, row) in rows {
            if std::panic::catch_unwind(row).is_err() {
                failed.push(name);
            }
        }
        assert!(failed.is_empty(), "rows failed: {failed:?}");
    }

    fn the_default_is_enhanced_in_both_groups() {
        let ruleset = Ruleset::default();
        assert_eq!(ruleset.rules.preset(), Preset::Enhanced);
        assert_eq!(ruleset.presentation.preset(), Preset::Enhanced);
        assert_eq!(ruleset, Ruleset::ENHANCED);
    }

    /// **The difficulty is MEDIUM in both columns and moves no preset**
    /// (D6), and Enhanced's durability is 1.0 since `RULE` version 39.
    fn the_difficulty_is_medium_in_both_columns_and_moves_no_preset() {
        assert_eq!(Rules::CLASSIC.difficulty, Difficulty::Medium);
        assert_eq!(Rules::ENHANCED.difficulty, Difficulty::Medium);
        assert_eq!(Rules::ENHANCED.durability_scale, 1.0);
        for level in [
            Difficulty::Unscaled,
            Difficulty::Easy,
            Difficulty::Medium,
            Difficulty::Hard,
        ] {
            let classic = Rules {
                difficulty: level,
                ..Rules::CLASSIC
            };
            let enhanced = Rules {
                difficulty: level,
                ..Rules::ENHANCED
            };
            assert_eq!(classic.preset(), Preset::Classic, "{level:?}");
            assert_eq!(enhanced.preset(), Preset::Enhanced, "{level:?}");
        }
        // The control: another setting still moves it.
        let custom = Rules {
            durability_scale: 2.0,
            ..Rules::ENHANCED
        };
        assert_eq!(custom.preset(), Preset::Custom);
    }

    fn classic_sets_durability_to_one_and_that_is_the_point_of_a_preset() {
        assert_eq!(Rules::CLASSIC.durability_scale, 1.0);
        assert_eq!(Rules::CLASSIC.preset(), Preset::Classic);
        assert_eq!(Presentation::CLASSIC.preset(), Preset::Classic);
    }

    /// Touching any one setting moves the preset to Custom rather than
    /// letting the page go on reading Enhanced.
    fn touching_one_setting_makes_the_preset_custom() {
        let mut rules = Rules::ENHANCED;
        rules.leg_loss = LegLoss::PerHitDraw;
        assert_eq!(rules.preset(), Preset::Custom);
        let mut rules = Rules::CLASSIC;
        rules.durability_scale = 1.5;
        assert_eq!(rules.preset(), Preset::Custom);
        let mut presentation = Presentation::ENHANCED;
        presentation.eight_bit_look = true;
        assert_eq!(presentation.preset(), Preset::Custom);
    }

    /// **The tests' audit, 2026-12-09: 4 tests folded into one table** of
    /// independent rows (the preset's facts: the default, the difficulty, the durability, the touch). Every row runs whatever an earlier row did, and a
    /// failure names each failing row (its own assertion's message is printed
    /// above).
    #[test]
    fn the_preset_facts() {
        run_rows(&[
            (
                "the_default_is_enhanced_in_both_groups",
                the_default_is_enhanced_in_both_groups,
            ),
            (
                "the_difficulty_is_medium_in_both_columns_and_moves_no_preset",
                the_difficulty_is_medium_in_both_columns_and_moves_no_preset,
            ),
            (
                "classic_sets_durability_to_one_and_that_is_the_point_of_a_preset",
                classic_sets_durability_to_one_and_that_is_the_point_of_a_preset,
            ),
            (
                "touching_one_setting_makes_the_preset_custom",
                touching_one_setting_makes_the_preset_custom,
            ),
        ]);
    }

    /// **Classic takes the owner's three corrections** (2026-10-14): the
    /// linear filter, the graded damage shade and the sorted effect depth,
    /// as Enhanced does; the column before them is Custom now, and differs
    /// from Classic's in those three alone.
    fn classic_takes_the_filter_the_shade_and_the_depth() {
        let classic = Presentation::CLASSIC;
        assert_eq!(classic.texture_filter, TextureFilter::Linear);
        assert_eq!(classic.damage_shade, DamageShade::Graded);
        assert_eq!(classic.effect_depth, EffectDepth::Sorted);
        for column in [Presentation::CLASSIC, Presentation::ENHANCED] {
            assert_eq!(column.texture_filter, TextureFilter::Linear);
            assert_eq!(column.damage_shade, DamageShade::Graded);
            assert_eq!(column.effect_depth, EffectDepth::Sorted);
        }
        let before = Presentation::CLASSIC_UNCORRECTED;
        assert_eq!(before.preset(), Preset::Custom);
        assert_eq!(
            Presentation {
                texture_filter: classic.texture_filter,
                damage_shade: classic.damage_shade,
                effect_depth: classic.effect_depth,
                // Round nine's correction, after these (ADR 0039).
                death_card: classic.death_card,
                ..before
            },
            classic
        );
        assert_eq!(before.texture_filter, TextureFilter::Nearest);
        assert_eq!(before.damage_shade, DamageShade::MapsOwn);
        assert_eq!(before.effect_depth, EffectDepth::InFront);
        // The eight-bit look stays Classic's.
        assert!(classic.eight_bit_look);
        // A control moves its one thing, not the look's era.
        assert_eq!(before.look_preset(), Preset::Classic);
        let enhanced_nearest = Presentation {
            texture_filter: TextureFilter::Nearest,
            damage_shade: DamageShade::MapsOwn,
            effect_depth: EffectDepth::InFront,
            ..Presentation::ENHANCED
        };
        assert_eq!(enhanced_nearest.preset(), Preset::Custom);
        assert_eq!(enhanced_nearest.look_preset(), Preset::Enhanced);
    }

    /// **The death card faces the eye in both columns** (round nine, the
    /// owner's "Lets fix that" for Classic; ADR 0039), and the fixed card,
    /// the original's in both builds, is the control: it moves that one
    /// thing, not the look's era, so a Classic career saved with it before
    /// round nine is still Classic's look, and the column before 2026-10-14
    /// keeps it.
    fn both_columns_turn_the_death_card_to_the_eye() {
        for column in [Presentation::CLASSIC, Presentation::ENHANCED] {
            assert_eq!(column.death_card, DeathCard::FacesCamera);
        }
        assert_eq!(
            Presentation::CLASSIC_UNCORRECTED.death_card,
            DeathCard::Fixed
        );
        let saved_classic = Presentation {
            death_card: DeathCard::Fixed,
            ..Presentation::CLASSIC
        };
        assert_eq!(saved_classic.preset(), Preset::Custom);
        assert_eq!(saved_classic.look_preset(), Preset::Classic);
        let enhanced_fixed = Presentation {
            death_card: DeathCard::Fixed,
            ..Presentation::ENHANCED
        };
        assert_eq!(enhanced_fixed.look_preset(), Preset::Enhanced);
        assert_eq!(Presentation::CLASSIC.look_preset(), Preset::Classic);
    }

    /// One row of [`every_rule_has_its_column_values_and_moving_one_makes_custom`]:
    /// the test the row replaces; each field with its value in Classic's column
    /// and in Enhanced's; then the moves, each one or more fields set from a
    /// column, every one of which makes that column Custom (a move that lands
    /// on the column's own value is no move and is passed by, as the originals
    /// skipped it). A failing assertion names the row's test.
    macro_rules! row {
        ($test:literal; $($field:ident: $classic:expr, $enhanced:expr);+ => $({$($mf:ident: $mv:expr),+}),+ $(,)?) => {{
            $(
                assert_eq!(Rules::CLASSIC.$field, $classic, "{}: Classic's {}", $test, stringify!($field));
                assert_eq!(Rules::ENHANCED.$field, $enhanced, "{}: Enhanced's {}", $test, stringify!($field));
            )+
            for (name, column) in [("Classic", Rules::CLASSIC), ("Enhanced", Rules::ENHANCED)] {
                for (n, moved) in [$(Rules { $($mf: $mv,)+ ..column }),+].into_iter().enumerate() {
                    if moved != column {
                        assert_eq!(moved.preset(), Preset::Custom, "{}: move {} from {}", $test, n, name);
                    }
                }
            }
        }};
    }

    /// **Every rule has its value in each column, and moving it makes the
    /// column Custom** (the tests' audit, 2026-12-08: 69 tests of one shape,
    /// one a rule, folded into a row each; a new rule is a new row). The
    /// rows' sources, the rules' own comments and the owner's words, are in
    /// the `Rules` fields' documentation above.
    #[test]
    #[allow(clippy::too_many_lines)]
    fn every_rule_has_its_column_values_and_moving_one_makes_custom() {
        row!("both_presets_realign_the_hull";
            hull_alignment: HullAlignment::Realigned, HullAlignment::Realigned
            => {hull_alignment: HullAlignment::Authored});
        row!("both_presets_gather_the_wreck_parts";
            wreck_parts: WreckParts::Gathered, WreckParts::Gathered
            => {wreck_parts: WreckParts::Authored});
        row!("both_presets_settle_the_structures";
            structure_footing: StructureFooting::SettledDoubtful, StructureFooting::SettledDoubtful
            => {structure_footing: StructureFooting::Authored},
               {structure_footing: StructureFooting::Settled},
               {structure_footing: StructureFooting::SettledAll});
        row!("both_presets_drop_a_dead_flyer_and_a_mech_off_a_top";
            flyer_wrecks: FlyerWrecks::Fall, FlyerWrecks::Fall;
            walk_off: WalkOff::Fall, WalkOff::Fall
            => {flyer_wrecks: FlyerWrecks::Hover}, {walk_off: WalkOff::Follow});
        row!("both_presets_lower_buz1_s_mesa";
            buz1_mesa: Buz1Mesa::Mended, Buz1Mesa::Mended
            => {buz1_mesa: Buz1Mesa::Authored}, {buz1_mesa: Buz1Mesa::Lowered});
        row!("both_presets_take_v11_s_rules";
            splash_centre: SplashCentre::Origin, SplashCentre::Origin;
            wreck_burn: WreckBurn::Follows, WreckBurn::Follows;
            sound_pan: SoundPan::Soft, SoundPan::Soft
            => {splash_centre: SplashCentre::Position},
               {wreck_burn: WreckBurn::AtDeath},
               {sound_pan: SoundPan::HardOver});
        row!("both_presets_correct_the_path_tasks";
            path_repairs: PathRepairs::Corrected, PathRepairs::Corrected
            => {path_repairs: PathRepairs::Before});
        row!("both_presets_reach_by_the_stored_sphere";
            splash_sphere: SplashSphere::BoxCentre, SplashSphere::BoxCentre
            => {splash_sphere: SplashSphere::Origin});
        row!("both_presets_ask_the_jump_gate_of_a_mech_alone";
            manoeuvre_gate: ManoeuvreGate::Mechs, ManoeuvreGate::Mechs
            => {manoeuvre_gate: ManoeuvreGate::Every});
        row!("both_presets_start_beside_a_building";
            spawn_placement: SpawnPlacement::Beside, SpawnPlacement::Beside
            => {spawn_placement: SpawnPlacement::Authored});
        row!("both_presets_start_clear_of_any_geometry";
            spawn_clear: SpawnClear::Fighters, SpawnClear::Fighters
            => {spawn_clear: SpawnClear::Buildings}, {spawn_clear: SpawnClear::Geometry});
        row!("both_presets_answer_a_record_that_bound_nothing";
            unbound_targets: UnboundTargets::Corrected, UnboundTargets::Corrected
            => {unbound_targets: UnboundTargets::Pending}, {unbound_targets: UnboundTargets::Recovered});
        row!("both_presets_keep_an_ai_jump_out_of_a_gap_it_cannot_turn_in";
            jump_landing: JumpLanding::Probed, JumpLanding::Probed
            => {jump_landing: JumpLanding::Anywhere}, {jump_landing: JumpLanding::Open});
        row!("both_presets_reach_past_a_short_actor_s_size";
            ai_reach: AiReach::WhereShort, AiReach::WhereShort
            => {ai_reach: AiReach::FromCentre});
        row!("both_presets_fly_the_craft_at_their_rate_round_and_on_course";
            craft_climb: CraftClimb::AtItsRate, CraftClimb::AtItsRate;
            craft_patrol: CraftPatrol::ClimbOut, CraftPatrol::ClimbOut;
            craft_course: CraftCourse::Prompt, CraftCourse::Prompt;
            craft_trail: CraftTrail::Engines, CraftTrail::Engines
            => {craft_climb: CraftClimb::PerUpdate},
               {craft_patrol: CraftPatrol::Held},
               {craft_patrol: CraftPatrol::Circle},
               {craft_patrol: CraftPatrol::Aerodynes},
               {craft_patrol: CraftPatrol::Clear},
               {craft_trail: CraftTrail::Nose},
               {craft_course: CraftCourse::Cached});
        row!("both_presets_drive_bet2_s_tank_and_multiply_its_armour";
            tank_drive: TankDrive::Rationed(2), TankDrive::Split;
            tank_armour: TankArmour::RearAsFront(CLASSIC_TANK_ARMOUR_QUARTERS),
                TankArmour::RearAsFront(ENHANCED_TANK_ARMOUR_QUARTERS)
            => {tank_drive: TankDrive::Armed, tank_armour: TankArmour::RearAsFront(TANK_ARMOUR_QUARTERS)},
               {tank_armour: TankArmour::Times(2)},
               {tank_armour: TankArmour::Times(20)},
               {tank_drive: TankDrive::Ordered},
               {tank_drive: TankDrive::Fighting},
               {tank_drive: TankDrive::Held},
               {tank_armour: TankArmour::AsAuthored});
        row!("both_presets_take_gra3_s_bribe_at_the_dropship";
            dependency_repairs: DependencyRepairs::Corrected, DependencyRepairs::Corrected
            => {dependency_repairs: DependencyRepairs::Authored});
        row!("both_presets_move_spa3_at_the_ground_s_pace";
            spa3_pace: Spa3Pace::Ground, Spa3Pace::Ground
            => {spa3_pace: Spa3Pace::Original}, {spa3_pace: Spa3Pace::Percent(50)});
        row!("both_presets_mark_the_player_by_his_hits_and_touches";
            player_attack: PlayerAttack::Struck, PlayerAttack::Struck
            => {player_attack: PlayerAttack::Aimed});
        row!("both_presets_keep_bet2_s_lbts_in_their_fight";
            lbt_flee: LbtFlee::Never, LbtFlee::Never
            => {lbt_flee: LbtFlee::Authored});
        row!("both_presets_throw_debris_at_the_map_s_gravity";
            debris_gravity: DebrisGravity::Map, DebrisGravity::Map
            => {debris_gravity: DebrisGravity::OneG});
        row!("both_presets_make_both_builds_entry_writes";
            entry_flags: EntryFlags::BothBuilds, EntryFlags::BothBuilds
            => {entry_flags: EntryFlags::Before});
        row!("both_presets_bounce_debris_off_a_roof";
            debris_roof: DebrisRoof::Bounces, DebrisRoof::Bounces
            => {debris_roof: DebrisRoof::Through});
        row!("the_jump_lift_is_the_climb_in_both_columns";
            jump_lift: JumpLift::Climb, JumpLift::Climb
            => {jump_lift: JumpLift::Recovered});
        row!("the_weapon_pace_parts_the_columns";
            weapon_pace: WeaponPace::Recovered, WeaponPace::Ranged
            => {weapon_pace: WeaponPace::Recovered},
               {weapon_pace: WeaponPace::Retimed},
               {weapon_pace: WeaponPace::Rebalanced},
               {weapon_pace: WeaponPace::Ranged});
        row!("the_walkoff_push_parts_the_columns";
            walkoff_push: WalkOffPush::Recovered, WalkOffPush::Clear
            => {walkoff_push: WalkOffPush::Recovered}, {walkoff_push: WalkOffPush::Clear});
        row!("the_missile_let_go_parts_the_columns";
            missile_let_go: MissileLetGo::Crawl, MissileLetGo::LetGo
            => {missile_let_go: MissileLetGo::Crawl}, {missile_let_go: MissileLetGo::LetGo});
        row!("the_torso_draw_is_the_originals_in_both_columns";
            torso_draw: TorsoDraw::Drawn, TorsoDraw::Drawn
            => {torso_draw: TorsoDraw::Salted});
        row!("a_thrown_muzzle_takes_its_weapon_in_both_columns";
            thrown_muzzles: ThrownMuzzles::Destroyed, ThrownMuzzles::Destroyed
            => {thrown_muzzles: ThrownMuzzles::FireOn});
        row!("a_weapon_with_no_muzzle_borrows_one_in_both_columns";
            missing_muzzles: MissingMuzzles::Borrowed, MissingMuzzles::Borrowed
            => {missing_muzzles: MissingMuzzles::StandIn});
        row!("the_original_s_mek_join_mounts_the_weapons_in_both_columns";
            mek_join: MekJoin::Original, MekJoin::Original
            => {mek_join: MekJoin::FirstMatch});
        row!("the_slope_pulls_the_drive_in_both_columns";
            slope_pull: SlopePull::Pulled, SlopePull::Pulled
            => {slope_pull: SlopePull::Level});
        row!("the_missile_lead_parts_the_columns";
            missile_lead: MissileLead::Pursuit, MissileLead::Lead
            => {missile_lead: MissileLead::Pursuit}, {missile_lead: MissileLead::Lead});
        row!("the_splash_crowd_parts_the_columns";
            splash_crowd: SplashCrowd::Shared, SplashCrowd::PerLauncher
            => {splash_crowd: SplashCrowd::Shared}, {splash_crowd: SplashCrowd::PerLauncher});
        row!("the_chassis_roots_are_on_their_origin_in_both_columns";
            chassis_roots: ChassisRoots::OnOrigin, ChassisRoots::OnOrigin
            => {chassis_roots: ChassisRoots::Authored});
        row!("the_state_entry_is_the_recovered_one_in_both_columns";
            state_entry: StateEntry::Recovered, StateEntry::Recovered
            => {state_entry: StateEntry::Held});
        row!("arm_0_stands_off_by_the_record_in_both_columns";
            ai_standoff: AiStandoff::Record, AiStandoff::Record
            => {ai_standoff: AiStandoff::Flat});
        row!("an_ai_mech_backs_away_in_both_columns";
            ai_backoff: AiBackoff::Cycle, AiBackoff::Cycle
            => {ai_backoff: AiBackoff::Forward}, {ai_backoff: AiBackoff::Reverse});
        row!("an_open_box_is_drawn_in_both_columns";
            open_boxes: OpenBoxes::Drawn, OpenBoxes::Drawn
            => {open_boxes: OpenBoxes::Boxed});
        row!("a_sealed_box_s_floor_is_lowered_in_both_columns";
            sealed_floor: SealedFloor::Lowered, SealedFloor::Lowered
            => {sealed_floor: SealedFloor::Wide});
        row!("a_sealed_box_is_drawn_in_both_columns";
            sealed_boxes: SealedBoxes::Drawn, SealedBoxes::Drawn
            => {sealed_boxes: SealedBoxes::Boxed});
        row!("the_ai_group_fire_is_both_columns";
            ai_group_fire: AiGroupFire::Group, AiGroupFire::Group
            => {ai_group_fire: AiGroupFire::Cursor});
        row!("a_stripped_wreck_is_no_target_in_both_columns";
            stripped_wreck: StrippedWreck::NoTarget, StrippedWreck::NoTarget
            => {stripped_wreck: StrippedWreck::WholeBox});
        row!("a_mech_keeps_off_a_vehicles_path_in_both_columns";
            path_keep_off: PathKeepOff::Beside, PathKeepOff::Beside
            => {path_keep_off: PathKeepOff::Charges});
        row!("the_lead_rise_parts_the_columns";
            lead_rise: LeadRise::Level, LeadRise::Ground
            => {lead_rise: LeadRise::Level}, {lead_rise: LeadRise::Ground});
        row!("the_path_ground_parts_the_columns";
            path_ground: PathGround::Authored, PathGround::OnRelief
            => {path_ground: PathGround::Authored}, {path_ground: PathGround::OnRelief});
        row!("a_slender_box_is_drawn_in_both_columns";
            slender_boxes: SlenderBoxes::Drawn, SlenderBoxes::Drawn
            => {slender_boxes: SlenderBoxes::Boxed});
        row!("the_anti_missile_system_parts_the_columns";
            anti_missile: AntiMissile::Recovered, AntiMissile::Tuned
            => {anti_missile: AntiMissile::Recovered},
               {anti_missile: AntiMissile::Tuned},
               {anti_missile: AntiMissile::Absent});
        row!("the_missile_agility_parts_the_columns";
            missile_agility: MissileAgility::Recovered, MissileAgility::Sluggish
            => {missile_agility: MissileAgility::Recovered},
               {missile_agility: MissileAgility::Sluggish});
        row!("the_actor_rest_parts_the_columns";
            actor_rest: ActorRest::Before, ActorRest::Settled
            => {actor_rest: ActorRest::Before}, {actor_rest: ActorRest::Settled});
        row!("a_flying_path_holds_its_margin_in_both_columns";
            path_clearance: PathClearance::Held, PathClearance::Held
            => {path_clearance: PathClearance::Authored});
        row!("the_floating_sheets_are_set_down_in_both_columns";
            sheet_floats: SheetFloats::SetDown, SheetFloats::SetDown
            => {sheet_floats: SheetFloats::Authored});
        row!("the_actor_ground_parts_the_columns";
            actor_ground: ActorGround::Plane, ActorGround::Relief
            => {actor_ground: ActorGround::Plane}, {actor_ground: ActorGround::Relief});
        row!("the_shot_ground_parts_the_columns";
            shot_ground: ShotGround::Plane, ShotGround::Relief
            => {shot_ground: ShotGround::Plane}, {shot_ground: ShotGround::Relief});
        row!("a_turned_box_is_its_own_frame_in_both_columns";
            turned_boxes: TurnedBoxes::OwnFrame, TurnedBoxes::OwnFrame
            => {turned_boxes: TurnedBoxes::World});
        row!("both_presets_wake_lut4s_ravine_group_and_defend_wol1s_helicopter";
            held_wake: HeldWake::Sighted, HeldWake::Sighted;
            craft_defence: CraftDefence::Engaged, CraftDefence::Engaged
            => {held_wake: HeldWake::Authored}, {craft_defence: CraftDefence::Authored});
        row!("both_presets_turn_a_formation_slot_in_the_scene_s_frame";
            formation_frame: FormationFrame::Scene, FormationFrame::Scene
            => {formation_frame: FormationFrame::Unconverted});
        row!("both_presets_cap_a_flamer_s_heat_at_90";
            flamer_heat_cap: FlamerHeatCap::At(90), FlamerHeatCap::At(90)
            => {flamer_heat_cap: FlamerHeatCap::Uncapped}, {flamer_heat_cap: FlamerHeatCap::At(100)});
        row!("both_presets_leave_a_splash_s_heat_unread";
            splash_heat: SplashHeat::Unread, SplashHeat::Unread
            => {splash_heat: SplashHeat::Delivered});
        row!("both_presets_hold_the_course_while_the_goal_is_blocked";
            ai_hold: AiHold::Held, AiHold::Held
            => {ai_hold: AiHold::HandedBack});
        row!("both_presets_turn_to_the_clear_side";
            obstacle_side: ObstacleSide::Clear, ObstacleSide::Clear
            => {obstacle_side: ObstacleSide::Centre});
        row!("both_presets_repair_the_mission_tables_and_close_gra5_s_protect";
            objective_repairs: ObjectiveRepairs::Closed, ObjectiveRepairs::Closed
            => {objective_repairs: ObjectiveRepairs::Authored},
               {objective_repairs: ObjectiveRepairs::Corrected},
               {objective_repairs: ObjectiveRepairs::Closed});
        row!("both_presets_take_the_world_s_collision_as_both_builds";
            world_collision: WorldCollision::Recovered, WorldCollision::Recovered
            => {world_collision: WorldCollision::Before});
        row!("both_presets_set_spawns_on_their_ground";
            spawn_drop: SpawnDrop::OnSupport, SpawnDrop::OnSupport
            => {spawn_drop: SpawnDrop::Fall});
        row!("both_presets_take_the_map_s_gravity_and_finish_spa2_s_drop";
            actor_gravity: ActorGravity::Map, ActorGravity::Map;
            spa2_repairs: Spa2Repairs::Corrected, Spa2Repairs::Corrected
            => {actor_gravity: ActorGravity::Standard}, {spa2_repairs: Spa2Repairs::Before});
        row!("both_presets_leave_an_empty_section_standing";
            empty_sections: EmptySections::Standing, EmptySections::Standing
            => {empty_sections: EmptySections::Lost});
        row!("both_presets_compare_origins_draw_flyers_and_throw_the_head";
            pair_frame: PairFrame::Origins, PairFrame::Origins;
            flyer_class: FlyerClass::Drawn, FlyerClass::Drawn;
            head_throw: HeadThrow::Thrown, HeadThrow::Thrown
            => {pair_frame: PairFrame::Positions},
               {pair_frame: PairFrame::Vehicles},
               {flyer_class: FlyerClass::RestHeight},
               {head_throw: HeadThrow::Kept});
        row!("both_presets_pass_through_the_nuke_markers";
            nuke_markers: NukeMarkers::PassThrough, NukeMarkers::PassThrough
            => {nuke_markers: NukeMarkers::Solid});
        row!("both_presets_need_a_sight_line_and_plant_beacons";
            missile_sight: MissileSight::Required, MissileSight::Required;
            narc_beacon: NarcBeacon::Planted, NarcBeacon::Planted
            => {missile_sight: MissileSight::Ignored}, {narc_beacon: NarcBeacon::Unplanted});
        // RULE 129's group keys, 133's one cursor, 134's toggle, 135's mode
        // a group, 137's keys together and 142's shared groups: Classic the
        // toggle, Enhanced the shared groups; RULE 129's sweep, 133's
        // cursor, the walk, 135's modes and 137's keys alone are Custom in
        // either.
        row!("the_group_keys_part_the_columns";
            group_keys: GroupKeys::Toggle, GroupKeys::Shared
            => {group_keys: GroupKeys::Walk}, {group_keys: GroupKeys::Sweep},
               {group_keys: GroupKeys::Cursor}, {group_keys: GroupKeys::Toggle},
               {group_keys: GroupKeys::Groups}, {group_keys: GroupKeys::Together},
               {group_keys: GroupKeys::Shared});
        // RULE 136's bot that turns on the pilot who hits it, in a net game:
        // both columns; the bot that keeps its target is Custom in either.
        row!("both_presets_turn_a_bot_on_the_pilot_who_hits_it";
            bot_react: BotReact::Pilot, BotReact::Pilot
            => {bot_react: BotReact::Kept});
        // Classic fires one, Enhanced three at 20-tick intervals.
        row!("the_machine_gun_rounds_part_the_columns";
            machine_gun_rounds: MachineGunRounds::One, MachineGunRounds::Three
            => {machine_gun_rounds: MachineGunRounds::Cycle},
               {machine_gun_rounds: MachineGunRounds::One},
               {machine_gun_rounds: MachineGunRounds::Three});
        // RULE 141's torso in `target`: both columns; the legs are Custom in
        // either.
        row!("both_presets_turn_the_torso_in_target";
            target_aim: TargetAim::Torso, TargetAim::Torso
            => {target_aim: TargetAim::Legs});
        // RULE 143's sideways drive: Classic none, Enhanced the strafe.
        row!("the_hover_strafe_parts_the_columns";
            hover_strafe: HoverStrafe::Off, HoverStrafe::Strafe
            => {hover_strafe: HoverStrafe::Off}, {hover_strafe: HoverStrafe::Strafe});
        // RULE 145's spacing: Classic none, Enhanced kept.
        row!("the_craft_spacing_parts_the_columns";
            craft_spacing: CraftSpacing::Off, CraftSpacing::Kept
            => {craft_spacing: CraftSpacing::Off}, {craft_spacing: CraftSpacing::Kept});
        // RULE 146's trap markers: both presets on the bait.
        row!("both_presets_set_lut1_s_trap_on_its_bait";
            trap_markers: TrapMarkers::Dos, TrapMarkers::Dos
            => {trap_markers: TrapMarkers::Windows});
        // The MASC as RULE 148 has it: the original's in Classic, MechWarrior
        // Online's in Enhanced; none at all is Custom in either.
        row!("the_masc_parts_the_columns";
            masc: Masc::Original, Masc::Online
            => {masc: Masc::Absent}, {masc: Masc::Original}, {masc: Masc::Online});
        // RULE 149's hired fighter: both, Classic from 150.
        row!("the_hired_fighter_flies_in_both_columns";
            hired_fighter: HiredFighter::Flown, HiredFighter::Flown
            => {hired_fighter: HiredFighter::Absent});
        // RULE 151's leader: the player's group's in both.
        row!("the_leader_is_the_player_s_group_s_in_both_columns";
            leader_selector: LeaderSelector::PlayersGroup, LeaderSelector::PlayersGroup
            => {leader_selector: LeaderSelector::WorldSlot},
               {leader_selector: LeaderSelector::EveryGroup});
        // RULE 150's fighter: his own in both.
        row!("the_hired_pilot_flies_his_own_fighter_in_both_columns";
            hired_model: HiredModel::Own, HiredModel::Own
            => {hired_model: HiredModel::Stuka});
        // RULE 150's conduct: he answers a craft and evades in Enhanced alone.
        row!("the_hired_conduct_parts_the_columns";
            hired_conduct: HiredConduct::Escort, HiredConduct::Evades
            => {hired_conduct: HiredConduct::Escort}, {hired_conduct: HiredConduct::Defends},
               {hired_conduct: HiredConduct::Direct}, {hired_conduct: HiredConduct::Evades});
        // RULE 152's craft arrivals: Enhanced's alone.
        row!("the_craft_arrivals_part_the_columns";
            craft_arrivals: CraftArrivals::Awaited, CraftArrivals::Granted
            => {craft_arrivals: CraftArrivals::Awaited}, {craft_arrivals: CraftArrivals::Granted});
        // RULE 153's engine loss: Enhanced's alone.
        row!("the_engine_loss_parts_the_columns";
            engine_loss: EngineLoss::Hovers, EngineLoss::Crashes
            => {engine_loss: EngineLoss::Hovers}, {engine_loss: EngineLoss::Crashes});
        // RULE 154's arena starts: both presets in the caves.
        row!("both_presets_start_sol1_s_champions_in_their_caves";
            arena_starts: ArenaStarts::Dos, ArenaStarts::Dos
            => {arena_starts: ArenaStarts::Titanium});
        // RULE 155's Clan Jenner: both presets the Jenner IIC.
        row!("both_presets_give_the_clans_jenner_its_own_chassis";
            clan_jenner: ClanJenner::Iic, ClanJenner::Iic
            => {clan_jenner: ClanJenner::InnerSphere});
        // RULE 156's scene formations: both presets the standard ones.
        row!("both_presets_give_wou1_the_standard_formations";
            scene_formations: SceneFormations::Standard, SceneFormations::Standard
            => {scene_formations: SceneFormations::Authored});
        // RULE 157's way out: Enhanced's alone.
        row!("the_way_out_parts_the_columns";
            way_out: WayOut::Presses, WayOut::BacksOff
            => {way_out: WayOut::Presses}, {way_out: WayOut::BacksOff});
        // RULE 158: Enhanced's alone.
        row!("waking_together_parts_the_columns";
            wake_together: WakeTogether::Alone, WakeTogether::Together
            => {wake_together: WakeTogether::Alone}, {wake_together: WakeTogether::Together});
        // RULE 159: Enhanced's alone.
        row!("the_quick_start_parts_the_columns";
            quick_start: QuickStart::Cold, QuickStart::Quick
            => {quick_start: QuickStart::Cold}, {quick_start: QuickStart::Quick});
        // RULE 160: Enhanced's alone.
        row!("the_fall_off_parts_the_columns";
            range_falloff: RangeFalloff::Whole, RangeFalloff::Falls
            => {range_falloff: RangeFalloff::Whole}, {range_falloff: RangeFalloff::Falls});
        // RULE 161: Enhanced's alone.
        row!("the_long_fire_parts_the_columns";
            long_fire: LongFire::Listed, LongFire::Long
            => {long_fire: LongFire::Listed}, {long_fire: LongFire::Long});
    }

    /// **The missiles' aim is the original's in Classic and the sphere's
    /// centre in Enhanced** (the owner's option 3), and any other rule in a
    /// column is Custom.
    fn classic_aims_missiles_as_the_original_and_enhanced_at_the_sphere() {
        assert_eq!(Rules::CLASSIC.missile_aim, MissileAim::Original);
        assert_eq!(Rules::ENHANCED.missile_aim, MissileAim::SphereCentre);
        for column in [Rules::CLASSIC, Rules::ENHANCED] {
            for other in [
                MissileAim::SphereCentre,
                MissileAim::Original,
                MissileAim::Strike,
            ] {
                if other == column.missile_aim {
                    continue;
                }
                let rules = Rules {
                    missile_aim: other,
                    ..column
                };
                assert_eq!(rules.preset(), Preset::Custom);
            }
        }
    }

    /// **A disable objective waits for a missed leg's deadline in Classic and
    /// is granted on a lost leg in Enhanced** (the owner, 2026-10-16), and
    /// the other rule in either column is Custom.
    fn classic_disables_at_the_deadline_and_enhanced_on_a_lost_leg() {
        assert_eq!(Rules::CLASSIC.disable_on_leg, DisableOnLeg::Deadline);
        assert_eq!(Rules::ENHANCED.disable_on_leg, DisableOnLeg::LegLost);
        for (column, other) in [
            (Rules::CLASSIC, DisableOnLeg::LegLost),
            (Rules::ENHANCED, DisableOnLeg::Deadline),
        ] {
            let rules = Rules {
                disable_on_leg: other,
                ..column
            };
            assert_eq!(rules.preset(), Preset::Custom);
        }
    }

    /// **The AI steers round an obstacle in Enhanced** (R10): the recovered
    /// pass is Classic's, and either against its column is Custom.
    fn enhanced_steers_round_an_obstacle() {
        assert_eq!(Rules::CLASSIC.ai_steering, AiSteering::Recovered);
        assert_eq!(Rules::ENHANCED.ai_steering, AiSteering::Round);
        for (column, other) in [
            (Rules::CLASSIC, AiSteering::Round),
            (Rules::ENHANCED, AiSteering::Recovered),
        ] {
            let crossed = Rules {
                ai_steering: other,
                ..column
            };
            assert_eq!(crossed.preset(), Preset::Custom);
        }
    }

    /// **The roof tiers are a column**: Classic bare, Enhanced raised, and
    /// the other value in either is Custom.
    fn the_roof_tiers_part_the_columns() {
        assert_eq!(Rules::CLASSIC.roof_tiers, RoofTiers::Bare);
        assert_eq!(Rules::ENHANCED.roof_tiers, RoofTiers::Raised);
        let raised = Rules {
            roof_tiers: RoofTiers::Raised,
            ..Rules::CLASSIC
        };
        assert_eq!(raised.preset(), Preset::Custom);
        let bare = Rules {
            roof_tiers: RoofTiers::Bare,
            ..Rules::ENHANCED
        };
        assert_eq!(bare.preset(), Preset::Custom);
    }

    /// **The cosmetic draws are the simulation's in both columns**, and a
    /// net game's presentation draws keep its preset (`RULE` 84).
    fn the_cosmetic_draws_are_the_simulations_and_keep_the_preset() {
        assert_eq!(Rules::CLASSIC.cosmetic_draws, CosmeticDraws::Simulation);
        assert_eq!(Rules::ENHANCED.cosmetic_draws, CosmeticDraws::Simulation);
        for (rules, preset) in [
            (Rules::CLASSIC, Preset::Classic),
            (Rules::ENHANCED, Preset::Enhanced),
        ] {
            let net = Rules {
                cosmetic_draws: CosmeticDraws::Presentation,
                ..rules
            };
            assert_eq!(net.preset(), preset);
        }
    }

    /// **What the AI probes at a piece drawn open is a column** (`RULE` 132):
    /// Classic its old box, Enhanced the drawn piece, and the other value in
    /// either is Custom.
    fn the_open_probe_parts_the_columns() {
        assert_eq!(Rules::CLASSIC.open_probe, OpenProbe::Boxed);
        assert_eq!(Rules::ENHANCED.open_probe, OpenProbe::Drawn);
        let drawn = Rules {
            open_probe: OpenProbe::Drawn,
            ..Rules::CLASSIC
        };
        assert_eq!(drawn.preset(), Preset::Custom);
        let boxed = Rules {
            open_probe: OpenProbe::Boxed,
            ..Rules::ENHANCED
        };
        assert_eq!(boxed.preset(), Preset::Custom);
    }

    /// **An open box's floor is lowered in both columns** (`RULE` 131):
    /// `RULE` 123's wide floor in either is Custom.
    fn an_open_box_s_floor_is_lowered_in_both_columns() {
        assert_eq!(Rules::CLASSIC.open_floor, OpenFloor::Lowered);
        assert_eq!(Rules::ENHANCED.open_floor, OpenFloor::Lowered);
        for column in [Rules::CLASSIC, Rules::ENHANCED] {
            let wide = Rules {
                open_floor: OpenFloor::Wide,
                ..column
            };
            assert_eq!(wide.preset(), Preset::Custom);
        }
    }

    /// **Whether a named craft flies the route table's waypoints is a column**
    /// (`RULE` 126): Classic straight at the goal, Enhanced routed, and the
    /// other value in either is Custom.
    fn the_craft_routes_part_the_columns() {
        assert_eq!(Rules::CLASSIC.craft_routes, CraftRoutes::Straight);
        assert_eq!(Rules::ENHANCED.craft_routes, CraftRoutes::Routed);
        let routed = Rules {
            craft_routes: CraftRoutes::Routed,
            ..Rules::CLASSIC
        };
        assert_eq!(routed.preset(), Preset::Custom);
        let straight = Rules {
            craft_routes: CraftRoutes::Straight,
            ..Rules::ENHANCED
        };
        assert_eq!(straight.preset(), Preset::Custom);
    }

    /// **A craft that lands comes to rest on the ground in both columns**
    /// (`RULE` 121, Classic's from 128): both builds' end in either is
    /// Custom.
    fn the_landing_is_both_columns() {
        assert_eq!(Rules::CLASSIC.landing, Landing::OnGround);
        assert_eq!(Rules::ENHANCED.landing, Landing::OnGround);
        for column in [Rules::CLASSIC, Rules::ENHANCED] {
            let hovering = Rules {
                landing: Landing::Hover,
                ..column
            };
            assert_eq!(hovering.preset(), Preset::Custom);
        }
    }

    /// **A leading pilot leads in both columns, its tilt led in both**
    /// (`RULE` 118, Classic's tilt from 127): the bearing and the pitch, and
    /// any other value in either is Custom.
    fn the_ai_lead_is_both_columns() {
        assert_eq!(Rules::CLASSIC.ai_lead, AiLead::BearingAndPitch);
        assert_eq!(Rules::ENHANCED.ai_lead, AiLead::BearingAndPitch);
        for column in [Rules::CLASSIC, Rules::ENHANCED] {
            for other in [AiLead::Unled, AiLead::Bearing] {
                let moved = Rules {
                    ai_lead: other,
                    ..column
                };
                assert_eq!(moved.preset(), Preset::Custom);
            }
        }
    }

    /// **Enhanced flies the relief at strength 20 and its AI is taught it;
    /// Classic keeps the flat floor and the recovered AI** (the owner's T1 and
    /// T3, 2026-10-16), and either one moved in a column is Custom.
    fn enhanced_flies_the_relief_at_20_and_classic_the_flat_floor() {
        assert_eq!(Rules::CLASSIC.ground_relief, GroundRelief::Flat);
        assert_eq!(Rules::CLASSIC.ground_relief_strength, 1.0);
        assert_eq!(Rules::CLASSIC.relief_ai, ReliefAi::Recovered);
        assert_eq!(Rules::ENHANCED.ground_relief, GroundRelief::Detailed);
        assert_eq!(Rules::ENHANCED.ground_relief_strength, 20.0);
        assert_eq!(Rules::ENHANCED.relief_ai, ReliefAi::Aware);
        for rules in [
            Rules {
                ground_relief: GroundRelief::Flat,
                ..Rules::ENHANCED
            },
            Rules {
                ground_relief_strength: 5.0,
                ..Rules::ENHANCED
            },
            Rules {
                relief_ai: ReliefAi::Recovered,
                ..Rules::ENHANCED
            },
            Rules {
                ground_relief: GroundRelief::Detailed,
                ..Rules::CLASSIC
            },
            Rules {
                relief_ai: ReliefAi::Aware,
                ..Rules::CLASSIC
            },
        ] {
            assert_eq!(rules.preset(), Preset::Custom);
        }
    }

    /// **The tests' audit, 2026-12-09: eleven tests folded into one table** of
    /// independent rows (the rules whose column test the 2026-12-08 table
    /// `every_rule_has_its_column_values_and_moving_one_makes_custom` did not
    /// take: each asserts a rule's value in each column and that the other
    /// value is Custom). Every row runs whatever an earlier row did, and a
    /// failure names each failing row (its own assertion's message is printed
    /// above).
    #[test]
    fn the_remaining_rule_columns() {
        run_rows(&[
            (
                "classic_aims_missiles_as_the_original_and_enhanced_at_the_sphere",
                classic_aims_missiles_as_the_original_and_enhanced_at_the_sphere,
            ),
            (
                "classic_disables_at_the_deadline_and_enhanced_on_a_lost_leg",
                classic_disables_at_the_deadline_and_enhanced_on_a_lost_leg,
            ),
            (
                "enhanced_steers_round_an_obstacle",
                enhanced_steers_round_an_obstacle,
            ),
            (
                "the_roof_tiers_part_the_columns",
                the_roof_tiers_part_the_columns,
            ),
            (
                "the_cosmetic_draws_are_the_simulations_and_keep_the_preset",
                the_cosmetic_draws_are_the_simulations_and_keep_the_preset,
            ),
            (
                "the_open_probe_parts_the_columns",
                the_open_probe_parts_the_columns,
            ),
            (
                "an_open_box_s_floor_is_lowered_in_both_columns",
                an_open_box_s_floor_is_lowered_in_both_columns,
            ),
            (
                "the_craft_routes_part_the_columns",
                the_craft_routes_part_the_columns,
            ),
            ("the_landing_is_both_columns", the_landing_is_both_columns),
            ("the_ai_lead_is_both_columns", the_ai_lead_is_both_columns),
            (
                "enhanced_flies_the_relief_at_20_and_classic_the_flat_floor",
                enhanced_flies_the_relief_at_20_and_classic_the_flat_floor,
            ),
        ]);
    }

    /// **The soundtrack moves the preset, never the look's**: a Classic
    /// career playing the remade set is Custom on the page and Classic to
    /// everything that draws.
    fn the_soundtrack_is_set_aside_from_the_look() {
        assert_eq!(Presentation::CLASSIC.soundtrack, Soundtrack::Originals);
        assert_eq!(Presentation::CLASSIC.music_loop, MusicLoop::Disc);
        assert_eq!(Presentation::ENHANCED.soundtrack, Soundtrack::Remade);
        assert_eq!(Presentation::ENHANCED.music_loop, MusicLoop::Seamless);
        let classic_remade = Presentation {
            soundtrack: Soundtrack::Remade,
            music_loop: MusicLoop::Seamless,
            ..Presentation::CLASSIC
        };
        assert_eq!(classic_remade.preset(), Preset::Custom);
        assert_eq!(classic_remade.look_preset(), Preset::Classic);
        let enhanced_originals = Presentation {
            soundtrack: Soundtrack::Originals,
            ..Presentation::ENHANCED
        };
        assert_eq!(enhanced_originals.look_preset(), Preset::Enhanced);
        let mut custom = Presentation::ENHANCED;
        custom.eight_bit_look = true;
        assert_eq!(custom.look_preset(), Preset::Custom);
    }

    /// **The recovered falls are Classic's, the modern pass Enhanced's**
    /// (W7), and choosing other falls moves the page's preset, never the
    /// look's.
    fn the_falls_are_a_column_and_set_aside_from_the_look() {
        assert_eq!(Presentation::CLASSIC.falls, Falls::Recovered);
        assert_eq!(Presentation::ENHANCED.falls, Falls::Modern);
        assert_eq!(Presentation::CLASSIC_UNCORRECTED.falls, Falls::Recovered);
        for (column, preset) in [
            (Presentation::CLASSIC, Preset::Classic),
            (Presentation::ENHANCED, Preset::Enhanced),
        ] {
            for falls in [Falls::None, Falls::Recovered, Falls::Modern] {
                let chosen = Presentation { falls, ..column };
                assert_eq!(chosen.look_preset(), preset, "{falls:?}");
                assert_eq!(
                    chosen.preset(),
                    if falls == column.falls {
                        preset
                    } else {
                        Preset::Custom
                    },
                    "{falls:?}"
                );
            }
        }
    }

    /// **The modern sky is Enhanced's, the original's Classic's** (S7), and
    /// choosing another sky moves the page's preset, never the look's: an
    /// Enhanced flight under the original's sky keeps Enhanced's shadows and
    /// world.
    fn the_sky_is_a_column_and_set_aside_from_the_look() {
        assert_eq!(Presentation::CLASSIC.sky, SkyStyle::Original);
        assert_eq!(Presentation::ENHANCED.sky, SkyStyle::Modern);
        assert_eq!(Presentation::CLASSIC_UNCORRECTED.sky, SkyStyle::Original);
        for (column, preset) in [
            (Presentation::CLASSIC, Preset::Classic),
            (Presentation::ENHANCED, Preset::Enhanced),
        ] {
            for sky in [SkyStyle::Original, SkyStyle::Remade, SkyStyle::Modern] {
                let chosen = Presentation { sky, ..column };
                assert_eq!(chosen.look_preset(), preset, "{sky:?}");
                assert_eq!(
                    chosen.preset(),
                    if sky == column.sky {
                        preset
                    } else {
                        Preset::Custom
                    },
                    "{sky:?}"
                );
            }
        }
    }

    /// **Enhanced draws the remade Mechs where a chassis has a package,
    /// Classic the archive's** (B13, the owner's Q13 of stage 8, `RULE`
    /// version 51): the columns differ now, so an Enhanced career on the
    /// archive's is Custom, as a Classic one on the remade is.
    fn enhanced_plants_the_feet_and_classic_plays_the_cycle() {
        assert_eq!(Presentation::ENHANCED.mech_gait, MechGait::Planted);
        assert_eq!(Presentation::CLASSIC.mech_gait, MechGait::Recovered);
        assert_eq!(
            Presentation::CLASSIC_UNCORRECTED.mech_gait,
            MechGait::Recovered
        );
        let recovered = Presentation {
            mech_gait: MechGait::Recovered,
            ..Presentation::ENHANCED
        };
        assert_eq!(recovered.preset(), Preset::Custom);
        let planted = Presentation {
            mech_gait: MechGait::Planted,
            ..Presentation::CLASSIC
        };
        assert_eq!(planted.preset(), Preset::Custom);
    }

    fn enhanced_draws_the_remade_mechs_and_classic_the_archive_s() {
        assert_eq!(Presentation::ENHANCED.mech_models, MechModels::Remade);
        assert_eq!(Presentation::CLASSIC.mech_models, MechModels::Archive);
        assert_eq!(
            Presentation::CLASSIC_UNCORRECTED.mech_models,
            MechModels::Archive
        );
        let archive = Presentation {
            mech_models: MechModels::Archive,
            ..Presentation::ENHANCED
        };
        assert_eq!(archive.preset(), Preset::Custom);
        let remade = Presentation {
            mech_models: MechModels::Remade,
            ..Presentation::CLASSIC
        };
        assert_eq!(remade.preset(), Preset::Custom);
    }

    /// **The tests' audit, 2026-12-09: 7 tests folded into one table** of
    /// independent rows (the presentation's columns: the three corrections, the death card, the soundtrack, the falls, the sky, the gait, the models). Every row runs whatever an earlier row did, and a
    /// failure names each failing row (its own assertion's message is printed
    /// above).
    #[test]
    fn the_presentation_columns() {
        run_rows(&[
            (
                "classic_takes_the_filter_the_shade_and_the_depth",
                classic_takes_the_filter_the_shade_and_the_depth,
            ),
            (
                "both_columns_turn_the_death_card_to_the_eye",
                both_columns_turn_the_death_card_to_the_eye,
            ),
            (
                "the_soundtrack_is_set_aside_from_the_look",
                the_soundtrack_is_set_aside_from_the_look,
            ),
            (
                "the_falls_are_a_column_and_set_aside_from_the_look",
                the_falls_are_a_column_and_set_aside_from_the_look,
            ),
            (
                "the_sky_is_a_column_and_set_aside_from_the_look",
                the_sky_is_a_column_and_set_aside_from_the_look,
            ),
            (
                "enhanced_plants_the_feet_and_classic_plays_the_cycle",
                enhanced_plants_the_feet_and_classic_plays_the_cycle,
            ),
            (
                "enhanced_draws_the_remade_mechs_and_classic_the_archive_s",
                enhanced_draws_the_remade_mechs_and_classic_the_archive_s,
            ),
        ]);
    }
}
