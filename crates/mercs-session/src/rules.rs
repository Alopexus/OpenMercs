//! **The flight's rules as the simulation takes them** (ADR 0019, ADR
//! 0111): [`FlightRules`], made from a resolved ruleset by
//! [`FlightRules::of`]. Where the ruleset comes from (a launch, a
//! recording, the environment's overrides) is the caller's business.

use mercs_campaign::ruleset::{
    AiLineOfFire, ArmourFacing, Difficulty, FlyerContact, GroundRelief, HullAlignment,
    LegLoss as RuleLegLoss, MissileAim, MissileLock, MissileSight, NarcBeacon, NukeMarkers,
    Presentation, ReticleLock, Ruleset, StructureFooting, WeaponFire, WreckClearance, WreckParts,
};
use mercs_sim::convergence::Convergence;
use mercs_sim::mission_runtime::{FacingHeading, LegLoss};

/// The simulation switches a flight takes from the ruleset, and the
/// presentation it is drawn under.
pub struct FlightRules {
    pub durability: f32,
    /// The original's difficulty (`mercs_sim::difficulty`; D6, `RULE`
    /// version 39 a placeholder): MEDIUM in both presets; `None`, no
    /// multiplier, for a recording made before 39 and under
    /// `MERCS_DIFFICULTY=none`.
    pub difficulty: Option<mercs_sim::difficulty::Difficulty>,
    pub leg_loss: LegLoss,
    pub facing: FacingHeading,
    pub convergence: Convergence,
    /// An AI holds fire while the world is in the way (ADR 0035).
    pub ai_needs_line_of_fire: bool,
    /// An AI Mech keeps clear of a burning wreck (ADR 0036).
    pub ai_clears_wrecks: bool,
    /// A ground actor passes under a flying craft untouched (ADR 0041).
    pub flyers_give_way: bool,
    /// One `q` takes what is under the crosshair (ADR 0038).
    pub reticle_takes_first_press: bool,
    /// A missile lock is earned for any guided launcher, whatever is
    /// selected (ADR 0051).
    pub lock_with_any_launcher: bool,
    /// A missile lock needs a sight line to its target (ADR 0051, its
    /// sight-line section).
    pub lock_needs_sight: bool,
    /// A NARC hit plants its beacon, the original's rule; off only for a
    /// recording made before `RULE` version 20.
    pub narc_plants_beacon: bool,
    /// The ground relief's strength while it is on, `None` while the floor
    /// is the original's flat one (ADR 0048).
    pub ground_relief: Option<f32>,
    /// Where a mis-authored hull stands, drawn and simulated
    /// (`world_repair`): realigned in both presets, authored for a
    /// recording made before `RULE` version 16 or under
    /// `MERCS_WORLD_REALIGN=off`.
    pub hull_alignment: HullAlignment,
    /// Every sweep passes through the nuke markers
    /// (`MissionRuntime::nuke_markers_pass_through`): in both presets, solid
    /// for a recording made before `RULE` version 20 or under
    /// `MERCS_NUKE_MARKERS=solid`.
    pub nuke_markers_pass_through: bool,
    /// Where a wreck's parts hang (`world_repair`): gathered in both
    /// presets, authored for a recording made before `RULE` version 23 or
    /// under `MERCS_WRECK_PARTS=authored`.
    pub wreck_parts: WreckParts,
    /// What a guided shot steers at and what its arrival delivers
    /// (`MissionRuntime::missile_aim`): the original's in both presets, the
    /// sphere's centre for a recording made before `RULE` version 25 or
    /// under `MERCS_MISSILE_AIM=sphere`, the arrival striking under
    /// `MERCS_MISSILE_AIM=strike`.
    pub missile_aim: mercs_sim::projectiles::MissileAim,
    /// What becomes of a section a loadout authors empty
    /// (`MissionRuntime::empty_sections`): standing until struck in both
    /// presets, lost on the first tick for a recording made before `RULE`
    /// version 27 or under `MERCS_EMPTY_SECTIONS=lost`.
    pub empty_sections: mercs_sim::empty_sections::EmptySections,
    /// When a disable objective is granted
    /// (`MissionRuntime::disable_on_leg`): the original's, at a missed
    /// waypoint leg's deadline, in Classic, for a recording made before
    /// `RULE` version 28 and under `MERCS_DISABLE_ON_LEG=deadline`; also on
    /// the target's lost leg in Enhanced.
    pub disable_on_leg: mercs_sim::disable_on_leg::DisableOnLeg,
    /// What the AI does about the ground relief
    /// (`mercs_sim::mission_runtime::relief_ai`, wave 5's R8): the recovered
    /// rules in Classic, for a recording made before `RULE` version 29 and
    /// under `MERCS_RELIEF_AI=recovered`; Enhanced's, closing on a crest
    /// that holds its fire, in Enhanced.
    pub relief_ai: mercs_sim::mission_runtime::relief_ai::ReliefAi,
    /// Which frame the actor sweep's pair test compares two actors in
    /// (`MissionRuntime::pair_frame`, wave 5's V9): every pair's two origins,
    /// both builds' frame in full, in both presets since `RULE` 80; the
    /// origins only for a pair with a vehicle in it for a recording made at
    /// 30 to 79 or under `MERCS_PAIR_FRAME=vehicles`; their positions for a
    /// recording made before 30 or under `MERCS_PAIR_FRAME=positions`.
    pub pair_frame: mercs_sim::actor_pair_frame::PairFrame,
    /// Which actors Enhanced's give-way takes for flyers
    /// (`MissionRuntime::flyer_class`, V9): a model drawn clear of its
    /// support in both presets; the rest height alone for a recording made
    /// before `RULE` version 30 or under `MERCS_FLYER_CLASS=rest`.
    pub flyer_class: mercs_sim::mech::FlyerClass,
    /// What a head kill does with the head's parts
    /// (`MissionRuntime::head_throw`, V9): thrown, both builds', in both
    /// presets; kept for a recording made before `RULE` version 30 or under
    /// `MERCS_HEAD_THROW=kept`.
    pub head_throw: mercs_sim::head_throw::HeadThrow,
    /// Where a structure the archive places off the ground stands
    /// (`world_repair`; sig2's power plant): settled in both presets,
    /// authored for a recording made before `RULE` version 31 or under
    /// `MERCS_WORLD_SETTLE=authored`.
    pub structure_footing: StructureFooting,
    /// What becomes of a flyer killed in the air
    /// (`MissionRuntime::flyer_wrecks`, wave 5's V10): it falls whole and
    /// comes apart where it lands, in both presets; it hovers where it died
    /// for a recording made before `RULE` version 32 or under
    /// `MERCS_FLYER_WRECKS=hover`.
    pub flyer_wrecks: mercs_sim::flyer_wrecks::FlyerWrecks,
    /// Whether the ground-follow band holds a Mech to a cliff's face
    /// (`MissionRuntime::walk_off`, V10): no, it falls by the map's gravity,
    /// in both presets; the band follows the face for a recording made
    /// before `RULE` version 32 or under `MERCS_WALK_OFF=follow`.
    pub walk_off: mercs_sim::walk_off::WalkOff,
    /// Where `buz1scn1`'s mesa stands (`world_repair`; `mercs_app::buz1_mesa`,
    /// wave 5's W12): 100 m tall with the play lowered with its top, in both
    /// presets (the owner's departure), its walls closed, its pits clean and
    /// its runway 3 cm over it (W14, his corrections); W12's lowered mesa for
    /// a recording made at `RULE` version 34 to 43 or under
    /// `MERCS_BUZ1_MESA=w12`; 1,859 m as authored for a recording made
    /// before 34 or under `MERCS_BUZ1_MESA=authored`.
    pub buz1_mesa: mercs_app::buz1_mesa::Mesa,
    /// Where a splash measures an actor from
    /// (`MissionRuntime::splash_centre`, wave 5's V11): the object's origin,
    /// as both original builds measure it, in both presets; the actor's
    /// position for a recording made before `RULE` version 36 or under
    /// `MERCS_SPLASH_CENTRE=position`.
    pub splash_centre: mercs_sim::splash_centre::SplashCentre,
    /// Where a wreck's fire burns (`MissionRuntime::wreck_burn`, V11): at
    /// every wreck's origin on every update, a falling flyer's held until it
    /// lands, in both presets; V10's rule (where the death lit it, a falling
    /// flyer's following and lapsing) for a recording made before `RULE`
    /// version 36 or under `MERCS_WRECK_BURN=at-death`.
    pub wreck_burn: mercs_sim::wreck_burn::WreckBurn,
    /// How an AI actor's avoidance probe meets a slope
    /// (`mercs_sim::mission_runtime::relief_ai::AiProbe`, wave 5's L10): the
    /// recovered level probe in Classic, for a recording made before `RULE`
    /// version 37 and under `MERCS_AI_PROBE=level`; following the ground in
    /// Enhanced.
    pub ai_probe: mercs_sim::mission_runtime::relief_ai::AiProbe,
    /// The path tasks' corrections (`mercs_sim::path_motion::PathRepairs`,
    /// wave 5's G8): a steep climb pitched by `atan2`, the fly-on measured
    /// in the runtime frame and spa2's cages letting go as they rise, in
    /// both presets; the rules before for a recording made before `RULE`
    /// version 38 or under `MERCS_PATH_REPAIRS=before`.
    pub path_repairs: mercs_sim::path_motion::PathRepairs,
    /// How far a splash reaches (`mercs_sim::splash_sphere`, wave 5's D7):
    /// the effect model's stored sphere, both original builds', in both
    /// presets; the farthest corner from its origin for a recording made
    /// before `RULE` version 40 or under `MERCS_SPLASH_SPHERE=origin`.
    pub splash_sphere: mercs_sim::splash_sphere::SplashSphere,
    /// Which gravity the AI actors run on (`mercs_sim::actor_gravity`,
    /// wave 5's G9): the map's in both presets; the compiled 1.0 for a
    /// recording made before `RULE` version 43 or under
    /// `MERCS_ACTOR_GRAVITY=standard`.
    pub actor_gravity: mercs_sim::actor_gravity::ActorGravity,
    /// spa2's drop, finished (`mercs_sim::spa2_repairs`, wave 5's G9): in
    /// both presets; the rules before for a recording made before `RULE`
    /// version 43 or under `MERCS_SPA2_REPAIRS=before`.
    pub spa2_repairs: mercs_sim::spa2_repairs::Spa2Repairs,
    /// What a spawn above its ground does (`mercs_sim::spawn_drop`, wave
    /// 5's G10): set down on its support in both presets; left to fall, both
    /// builds' drop, for a recording made before `RULE` version 46 or under
    /// `MERCS_SPAWN_DROP=fall`.
    pub spawn_drop: mercs_sim::spawn_drop::SpawnDrop,
    /// Which actors the manoeuvre selection's jump gate asks about
    /// (`mercs_sim::manoeuvre_gate`, wave 5's G11): a Mech alone in both
    /// presets; every class, this project's before, for a recording made
    /// before `RULE` version 49 or under `MERCS_MANOEUVRE_GATE=every`.
    pub manoeuvre_gate: mercs_sim::manoeuvre_gate::ManoeuvreGate,
    /// How an AI actor steers round an obstacle
    /// (`mercs_sim::mission_runtime::steer_round::AiSteering`, wave 5's R10):
    /// the recovered pass in Classic, for a recording made before `RULE`
    /// version 50 and under `MERCS_AI_STEERING=recovered`; round it at speed
    /// in Enhanced.
    pub ai_steering: mercs_sim::mission_runtime::steer_round::AiSteering,
    /// Whether the mission tables' repairs apply
    /// (`mercs_sim::objective_repairs`, wave 5's G12): corrected in both
    /// presets (mcc1's Nav Beta no longer holds the end), with gra5's
    /// protect closed (`RULE` 144, both presets); the tables as
    /// authored for a recording made before `RULE` version 52 or under
    /// `MERCS_OBJECTIVE_REPAIRS=authored`.
    pub objective_repairs: mercs_sim::objective_repairs::ObjectiveRepairs,
    /// Where an actor authored inside a building starts
    /// (`mercs_sim::spawn_beside`, wave 5's R11): beside it in both presets;
    /// as authored for a recording made before `RULE` version 54 and under
    /// `MERCS_SPAWN_PLACEMENT=authored`.
    pub spawn_placement: mercs_sim::spawn_beside::SpawnPlacement,
    /// Which side of a new obstacle the recovered avoidance pass turns to
    /// (`mercs_sim::mission_runtime::steer_round::ObstacleSide`, wave 5's
    /// R11): the clear side in both presets; the centre's for a recording
    /// made before `RULE` version 54 and under `MERCS_AI_SIDE=centre`.
    pub obstacle_side: mercs_sim::mission_runtime::steer_round::ObstacleSide,
    /// What the world's collision takes (`mercs_sim::world_collision`, wave
    /// 5's W15): both builds' in both presets, a destroyed static gone and a
    /// polygon stood on from above; this project's before for a recording
    /// made before `RULE` version 55 or under `MERCS_WORLD_COLLISION=before`.
    pub world_collision: mercs_sim::world_collision::WorldCollision,
    /// Whether the recovered avoidance pass holds its course while its goal
    /// is blocked (`mercs_sim::mission_runtime::steer_round::AiHold`, R11's
    /// follow-up): held in both presets; handed back for a recording made
    /// before `RULE` version 56 and under `MERCS_AI_HOLD=handed`.
    pub ai_hold: mercs_sim::mission_runtime::steer_round::AiHold,
    /// How far the recovered avoidance pass's probes reach
    /// (`mercs_sim::mission_runtime::steer_round::AiReach`, R11's second
    /// follow-up): past a ground actor's size where its probe is short of it,
    /// both presets; every probe from the actor's centre for a recording made
    /// before `RULE` version 57 and under `MERCS_AI_REACH=centre`.
    pub ai_reach: mercs_sim::mission_runtime::steer_round::AiReach,
    /// What a splash does with its record's heat
    /// (`mercs_sim::splash_heat::SplashHeat`, D9): unread in both presets,
    /// as both builds' sweep leaves it; into the struck Mech's heat for a
    /// recording made before `RULE` version 59 and under
    /// `MERCS_SPLASH_HEAT=delivered`.
    pub splash_heat: mercs_sim::splash_heat::SplashHeat,
    /// Which starts the first step moves clear (`mercs_sim::spawn_clear`,
    /// wave 5's R12): a start inside any geometry, clear of it on its
    /// ground, and (R18d) a fighter inside scenery on the nearest ground it
    /// takes off from cleanly, both presets; R12's rule with the fighters
    /// as authored for a recording made from `RULE` version 60 to 75 and
    /// under `MERCS_FIGHTER_START=authored`; R11's start beside a building
    /// alone for a recording made before version 60 and under
    /// `MERCS_SPAWN_PLACEMENT=beside`.
    pub spawn_clear: mercs_sim::spawn_clear::SpawnClear,
    /// How a mission record that bound no target is answered
    /// (`mercs_sim::unbound_targets::UnboundTargets`, G13): on its first
    /// evaluation as both builds, a protect waiting as one with nothing
    /// lost, both presets; kept pending for a
    /// recording made before `RULE` version 61 and under
    /// `MERCS_UNBOUND_TARGETS=pending`.
    pub unbound_targets: mercs_sim::unbound_targets::UnboundTargets,
    /// Where an AI jump may carry the actor (`mercs_sim::jump_landing`, R12's
    /// follow-up): not into a building that would drop it in a gap it cannot
    /// turn in, both presets, by R15's cheap test; by R12's forecast for a
    /// recording made at `RULE` versions 62 to 65 and under
    /// `MERCS_AI_JUMP=exact`; anywhere for a recording made before 62 and
    /// under `MERCS_AI_JUMP=anywhere`.
    pub jump_landing: mercs_sim::jump_landing::JumpLanding,
    /// How fast a class 8 craft's height moves
    /// (`mercs_sim::craft_climb::CraftClimb`, R13): at its climb rate in
    /// both presets; the controller's 300 a tick for a recording made
    /// before `RULE` version 63 and under `MERCS_CRAFT_CLIMB=update`.
    pub craft_climb: mercs_sim::craft_climb::CraftClimb,
    /// What a fighter or an aerodyne DropShip waiting in the air does
    /// (`mercs_sim::craft_patrol::CraftPatrol`, R13, R18, R18b): both circle
    /// in both presets, a fighter only where its ring is clear, climbing out
    /// along it to there; standing still for a recording made before `RULE`
    /// version 63 and under `MERCS_CRAFT_PATROL=held`; the fighters alone
    /// under `MERCS_CRAFT_PATROL=fighters`; R13's aerodynes, the fighters'
    /// ring unchecked, for a recording made at 63 to 69 and under
    /// `MERCS_CRAFT_PATROL=aerodynes`; R18's straight climb to the clear ring
    /// for a recording made at 70 to 72 and under `MERCS_CRAFT_PATROL=clear`.
    pub craft_patrol: mercs_sim::craft_patrol::CraftPatrol,
    /// When a flying craft re-probes its way
    /// (`mercs_sim::craft_course::CraftCourse`, R13): at the player's
    /// cadence in both presets; both builds' cached refresh for a
    /// recording made before `RULE` version 63 and under
    /// `MERCS_CRAFT_COURSE=cached`.
    pub craft_course: mercs_sim::craft_course::CraftCourse,
    /// Which frame a formation slot is turned in
    /// (`mercs_sim::formation::FormationFrame`, R14): the scene's, with its
    /// marker, in both presets, every member where both builds put it; the
    /// archive's slot unconverted for a recording made before `RULE`
    /// version 64 and under `MERCS_FORMATION_FRAME=before`.
    pub formation_frame: mercs_sim::formation::FormationFrame,
    /// How high a flamer or a PPC may bring a struck Mech's heat
    /// (`mercs_sim::flamer_heat_cap::FlamerHeatCap`, D10 and D10b): 90 in
    /// both presets, the owner's departure; uncapped for a recording made
    /// before `RULE` version 65 and under `MERCS_FLAMER_HEAT_CAP=off` (or
    /// `MERCS_TARGET_HEAT_CAP=off`), another cap under either `=<n>`.
    pub flamer_heat_cap: mercs_sim::flamer_heat_cap::FlamerHeatCap,
    /// When bet2's friendly tank takes an order that sends it somewhere
    /// (`mercs_sim::bet2_tank::TankDrive`, R15): as it comes in both presets
    /// (toward the player's start and Nav Alpha at 31 s); once it is out of
    /// its fight, both builds', for a recording made before `RULE` version
    /// 66 and under `MERCS_TANK_DRIVE=held`. Its turret fights on its way
    /// on the rounds it goes with in both presets (`Armed`, R15u, version
    /// 75); on what its fight left it for a recording made at 66 to 74.
    pub tank_drive: mercs_sim::bet2_tank::TankDrive,
    /// What bet2's friendly tank's armour is (`mercs_sim::bet2_tank`,
    /// R15, R15r): twenty times in both presets; its chassis' own for a
    /// recording made before `RULE` version 66 and under
    /// `MERCS_TANK_ARMOUR=authored`; doubled for R15's first build's.
    pub tank_armour: mercs_sim::bet2_tank::TankArmour,
    /// How a group the table holds powered down wakes
    /// (`mercs_sim::held_wake`, R16, R16r): lut4's three dormant groups and
    /// lut2's and lut5's timed holds on sight in both presets; as authored
    /// for a recording made before `RULE`
    /// version 67 and under `MERCS_HELD_WAKE=authored`.
    pub held_wake: mercs_sim::held_wake::HeldWake,
    /// Whether wol1's defenders engage the rescue helicopter on their own
    /// (`mercs_sim::craft_defence`, R16): engaged in both presets; as
    /// authored for a recording made before `RULE` version 67 and under
    /// `MERCS_CRAFT_DEFENCE=authored`.
    pub craft_defence: mercs_sim::craft_defence::CraftDefence,
    /// Whether the mission tables' dependency repairs apply
    /// (`mercs_sim::objective_repairs::REWIRES`, G15r): corrected in both
    /// presets (gra3's deserter on Nav Alpha takes the bribe, the owner's
    /// correction); the tables as authored for a recording made before
    /// `RULE` version 68 or under `MERCS_DEPENDENCY_REPAIRS=authored`.
    pub dependency_repairs: mercs_sim::objective_repairs::DependencyRepairs,
    /// How fast spa3's actors move (`mercs_sim::spa3_pace`, R17): the
    /// ground maps' pace in both presets; both builds' for a recording made
    /// before `RULE` version 69 and under `MERCS_SPA3_PACE=original`, a
    /// share of it under `MERCS_SPA3_PACE=<2..99>`.
    pub spa3_pace: mercs_sim::spa3_pace::Spa3Pace,
    /// Where a class 8 craft's smoke leaves it
    /// (`mercs_sim::craft_trail::CraftTrail`, R18): behind its engines in
    /// both presets, as both builds; at the nose, this project's misread,
    /// for a recording made before `RULE` version 70 and under
    /// `MERCS_CRAFT_TRAIL=nose`.
    pub craft_trail: mercs_sim::craft_trail::CraftTrail,
    /// When the player counts as attacking an actor
    /// (`mercs_sim::player_attack::PlayerAttack`, R19): both builds' mark,
    /// what his shot struck or he touched, in both presets; the stand-in's
    /// reticle on a tick he fired for a recording made before `RULE`
    /// version 71 and under `MERCS_PLAYER_ATTACK=aimed`.
    pub player_attack: mercs_sim::player_attack::PlayerAttack,
    /// Whether bet2's three LBTs may withdraw into flee
    /// (`mercs_sim::bet2_lbts::LbtFlee`, R15t): never, in both presets; the
    /// authored withdrawal for a recording made before `RULE` version 72 and
    /// under `MERCS_LBT_FLEE=authored`.
    pub lbt_flee: mercs_sim::bet2_lbts::LbtFlee,
    /// How a debris mover throws and falls
    /// (`mercs_sim::debris_gravity::DebrisGravity`, R17b): both builds', 1/g
    /// as fast and falling at the map's gravity, in both presets; as at 1 g
    /// for a recording made before `RULE` version 74 and under
    /// `MERCS_DEBRIS_GRAVITY=one`.
    pub debris_gravity: mercs_sim::debris_gravity::DebrisGravity,
    /// Whether the state entry makes both builds' two other writes of the
    /// order flags (`mercs_sim::entry_flags::EntryFlags`, R19s): both, in
    /// both presets; neither for a recording made before `RULE` version 77
    /// and under `MERCS_ENTRY_FLAGS=before`.
    pub entry_flags: mercs_sim::entry_flags::EntryFlags,
    /// Whether a rising debris mover bounces off the underside of scenery
    /// (`mercs_sim::debris_roof::DebrisRoof`, R17c): reflected off it and
    /// falling from it, the owner's in both presets; rising through it, both
    /// builds', for a recording made before `RULE` version 78 and under
    /// `MERCS_DEBRIS_ROOF=through`.
    pub debris_roof: mercs_sim::debris_roof::DebrisRoof,
    /// How a mounted weapon class is paced (`mercs_sim::weapons::WeaponPace`,
    /// `RULE` version 81): ranged in Enhanced's column (`RULE` 103, ADR
    /// 0205), rebalanced for a recording made at 96 to 102 and under
    /// `MERCS_WEAPON_PACE=rebalanced` (`RULE` 96, ADR 0176), retimed for a
    /// recording made at 81 to 95 and under `MERCS_WEAPON_PACE=retimed`,
    /// recovered in Classic's, for a recording made before `RULE` version 81
    /// and under `MERCS_WEAPON_PACE=recovered`.
    pub weapon_pace: mercs_sim::weapons::WeaponPace,
    /// Whether the city roofs' tiers are raised and solid
    /// (`mercs_app::roof_tiers`, `RULE` version 82, ADR 0108): in Enhanced's
    /// column, not in Classic's, nor for a recording made before `RULE`
    /// version 82, nor under `MERCS_ROOF_TIERS=bare`.
    pub roof_tiers: bool,
    /// Whose random stream the trail clouds draw from
    /// (`mercs_sim::cosmetic_draws::CosmeticDraws`, `RULE` version 84, ADR
    /// 0111): the simulation's in both presets and every recording before
    /// 84, the presentation's in a net game. No lever sets it.
    pub cosmetic_draws: mercs_sim::cosmetic_draws::CosmeticDraws,
    /// Whether a lifting jet's climb survives the ground snap
    /// (`mercs_sim::jump_lift::JumpLift`, `RULE` version 89, ADR 0124): the
    /// climb in both presets, the original's snap for every recording before
    /// 89. No lever sets it.
    pub jump_lift: mercs_sim::jump_lift::JumpLift,
    /// Whether a slow walk-off is pushed out from the face it left
    /// (`mercs_sim::walkoff_push::WalkOffPush`, `RULE` version 93, ADR 0128):
    /// pushed in Enhanced's column; the original's drop in Classic's, for a
    /// recording made before `RULE` version 93 and under
    /// `MERCS_WALKOFF_PUSH=recovered`.
    pub walkoff_push: mercs_sim::walkoff_push::WalkOffPush,
    /// Whether a missile that has passed its target lets go of it
    /// (`mercs_sim::missile_let_go::MissileLetGo`, `RULE` version 94, ADR
    /// 0163): the let-go in Enhanced's column; the original's crawl in
    /// Classic's, for a recording made before `RULE` version 94 and under
    /// `MERCS_MISSILE_LET_GO=crawl`.
    pub missile_let_go: mercs_sim::missile_let_go::MissileLetGo,
    /// How a body hit picks its torso (`mercs_sim::torso_draw::TorsoDraw`,
    /// `RULE` version 95, ADR 0167): the original's draw in both presets;
    /// the salted roll for a recording made before `RULE` version 95 and
    /// under `MERCS_TORSO_DRAW=salted`.
    pub torso_draw: mercs_sim::torso_draw::TorsoDraw,
    /// Whether a weapon whose muzzle hangs under a thrown part fires on
    /// (`mercs_sim::thrown_muzzles::ThrownMuzzles`, `RULE` version 95's
    /// second column, ADR 0167): destroyed with the part in both presets;
    /// both builds' rule for a recording made before it and under
    /// `MERCS_THROWN_MUZZLES=fire`.
    pub thrown_muzzles: mercs_sim::thrown_muzzles::ThrownMuzzles,
    /// Where a weapon whose location has no muzzle fires from
    /// (`mercs_sim::missing_muzzles::MissingMuzzles`, `RULE` version 97,
    /// ADR 0177): its side pair's muzzle, else the aim node, in both
    /// presets; the stand-in height for a recording made before `RULE`
    /// version 97 and under `MERCS_MISSING_MUZZLES=stand-in`.
    pub missing_muzzles: mercs_sim::missing_muzzles::MissingMuzzles,
    /// Which location a weapon is mounted in (`mercs_sim::mek_join::MekJoin`,
    /// `RULE` version 98, ADR 0178): both builds' `MEK` join, the last
    /// location holding its code and a leg weapon as its side torso, in both
    /// presets; the first match for a recording made before `RULE` version
    /// 98 and under `MERCS_MEK_JOIN=first`.
    pub mek_join: mercs_sim::mek_join::MekJoin,
    /// Whether the drive feels the slope it walks on
    /// (`mercs_sim::slope_pull::SlopePull`, `RULE` version 99, ADR 0174):
    /// pulled in both presets; level for a recording made before `RULE`
    /// version 99 and under `MERCS_SLOPE_PULL=level`.
    pub slope_pull: mercs_sim::slope_pull::SlopePull,
    /// Whether a guided missile leads its target
    /// (`mercs_sim::missile_lead::MissileLead`, `RULE` version 100, ADR
    /// 0199): the lead in Enhanced's column; the original's pursuit in
    /// Classic's, for a recording made before `RULE` version 100 and under
    /// `MERCS_MISSILE_LEAD=pursuit`.
    pub missile_lead: mercs_sim::missile_lead::MissileLead,
    /// Whose bursts the spawner's crowd counts for the splash
    /// (`mercs_sim::splash_crowd::SplashCrowd`, `RULE` version 101, ADR
    /// 0204): each launcher's own in Enhanced's column; the original's one
    /// crowd in Classic's, for a recording made before `RULE` version 101
    /// and under `MERCS_SPLASH_CROWD=shared`.
    pub splash_crowd: mercs_sim::splash_crowd::SplashCrowd,
    /// How a standing box collider turned off the world's axes is
    /// measured (`mercs_app::turned_boxes::TurnedBoxes`, `RULE` version
    /// 102, ADR 0203): its own frame's box in both columns; both builds'
    /// world box for a recording made before `RULE` version 102 and under
    /// `MERCS_TURNED_BOXES=world`. A box a path task moves keeps its world
    /// box under either. The world's assembly reads it
    /// (`world_repair::options`).
    pub turned_boxes: mercs_app::turned_boxes::TurnedBoxes,
    /// What a shot under the floor plane meets where no surface is within
    /// the support's band (`mercs_sim::shot_ground::ShotGround`, `RULE`
    /// version 104, ADR 0210): the relief's own height under the shot in
    /// Enhanced's column; both builds' plane at `y = 0` in Classic's, for a
    /// recording made before `RULE` version 104 and under
    /// `MERCS_SHOT_GROUND=plane`.
    pub shot_ground: mercs_sim::shot_ground::ShotGround,
    /// What an actor's ground is where no surface is within the support's
    /// band of it (`mercs_sim::actor_ground::ActorGround`, `RULE` version
    /// 105, ADR 0212): the relief's own height under the actor in
    /// Enhanced's column; both builds' plane at `y = 0` in Classic's, for a
    /// recording made before `RULE` version 105 and under
    /// `MERCS_ACTOR_GROUND=plane`.
    pub actor_ground: mercs_sim::actor_ground::ActorGround,
    /// Where a chassis's root stands over its own origin in plan
    /// (`mercs_sim::chassis_roots::ChassisRoots`, `RULE` version 106, ADR
    /// 0213): the DropShip emplacement's on its origin in both columns; as
    /// the archive authors it for a recording made before `RULE` version
    /// 106 and under `MERCS_CHASSIS_ROOTS=authored`.
    pub chassis_roots: mercs_sim::chassis_roots::ChassisRoots,
    /// What a rule-taken AI state entry does
    /// (`mercs_sim::state_entry::StateEntry`, `RULE` version 107, ADR 0214):
    /// both builds' in both columns, the saved slot cleared and the selector
    /// `0x2100` the group's home; held, as this project ran, for a recording
    /// made before `RULE` version 107 and under `MERCS_AI_ENTRY=held`.
    pub state_entry: mercs_sim::state_entry::StateEntry,
    /// Whether the terrain sheets a scene holds over its floor are set down
    /// (`mercs_app::sheet_floats::SheetFloats`, `RULE` version 108): set
    /// down in both columns; the archive's placing for a recording made
    /// before `RULE` version 108 and under `MERCS_SHEET_FLOATS=authored`.
    /// The world is assembled with it (`world_repair::options`).
    pub sheet_floats: mercs_app::sheet_floats::SheetFloats,
    /// Whether a flying path task holds a margin over the terrain under it
    /// (`mercs_sim::path_clearance::PathClearance`, `RULE` version 109, ADR
    /// 0220): held in both columns; the authored path for a recording made
    /// before `RULE` version 109 and under `MERCS_PATH_CLEARANCE=authored`.
    pub path_clearance: mercs_sim::path_clearance::PathClearance,
    /// Where a height-pinned actor and an emplacement rest
    /// (`mercs_sim::actor_rest::ActorRest`, `RULE` version 110, ADR 0221):
    /// settled in Enhanced's column, a pinned actor on the plane and an
    /// emplacement on its surface; both builds' in Classic's, for a
    /// recording made before `RULE` version 110 and under
    /// `MERCS_ACTOR_REST=before`.
    pub actor_rest: mercs_sim::actor_rest::ActorRest,
    /// How sharply a guided missile turns
    /// (`mercs_sim::missile_agility::MissileAgility`, `RULE` version 111,
    /// ADR 0226): sluggish in Enhanced's column, the seeker's pull scaled
    /// down on every guided shot but a Streak's; both builds' in Classic's,
    /// for a recording made before `RULE` version 111 and under
    /// `MERCS_MISSILE_AGILITY=recovered`.
    pub missile_agility: mercs_sim::missile_agility::MissileAgility,
    /// The anti-missile system (`mercs_sim::anti_missile::AntiMissile`,
    /// `RULE` version 112, ADR 0227): both builds' interceptor in Classic's
    /// column, Enhanced's odds in Enhanced's; none (an `AMS` fired as a gun)
    /// for a recording made before `RULE` version 112 and under
    /// `MERCS_AMS=absent`.
    pub anti_missile: mercs_sim::anti_missile::AntiMissile,
    /// How a standing slender box collider is measured
    /// (`mercs_app::slender_boxes::SlenderBoxes`, `RULE` version 113, ADR
    /// 0234): its drawn triangles in both columns; both builds' world box
    /// for a recording made before `RULE` version 113 and under
    /// `MERCS_SLENDER_BOXES=boxed`. The world is assembled with it
    /// (`world_repair::options`).
    pub slender_boxes: mercs_app::slender_boxes::SlenderBoxes,
    /// Whether a scripted ground vehicle rests on the relief
    /// (`mercs_sim::path_ground::PathGround`, `RULE` version 114, ADR 0235):
    /// on it in Enhanced's column; the path in Classic's, for a recording
    /// made before `RULE` version 114 and under `MERCS_PATH_GROUND=authored`.
    pub path_ground: mercs_sim::path_ground::PathGround,
    /// Whether a guided missile's lead takes the ground's rise under a
    /// walking target (`mercs_sim::lead_rise::LeadRise`, `RULE` version 115,
    /// ADR 0236): the ground in Enhanced's column; level in Classic's, for a
    /// recording made before `RULE` version 115 and under
    /// `MERCS_LEAD_RISE=level`.
    pub lead_rise: mercs_sim::lead_rise::LeadRise,
    /// Whether an AI Mech keeps off the path of a ground vehicle it attacks
    /// (`mercs_sim::path_keep_off::PathKeepOff`, `RULE` version 116, ADR
    /// 0237): beside it in both columns; the charge for a recording made
    /// before `RULE` version 116 and under `MERCS_PATH_KEEP_OFF=charge`.
    pub path_keep_off: mercs_sim::path_keep_off::PathKeepOff,
    /// Whether a destroyed Mech with nothing left on it is a target
    /// (`mercs_sim::stripped_wreck::StrippedWreck`, `RULE` version 117, ADR
    /// 0238): no target in both columns; the whole box for a recording made
    /// before `RULE` version 117 and under `MERCS_STRIPPED_WRECK=box`.
    pub stripped_wreck: mercs_sim::stripped_wreck::StrippedWreck,
    /// Whether an AI pilot of the leading kind leads its target
    /// (`mercs_sim::ai_lead::AiLead`, `RULE` version 118, ADR 0240): the
    /// bearing and the pitch in both columns from `RULE` version 127 (the
    /// bearing in Classic's before, and under `MERCS_AI_LEAD=bearing`);
    /// unled for a recording made before `RULE` version 118 and under
    /// `MERCS_AI_LEAD=off`.
    pub ai_lead: mercs_sim::ai_lead::AiLead,
    /// Whether an AI pilot whose record has a mode fires through the group
    /// trigger (`mercs_sim::ai_group_fire::AiGroupFire`, `RULE` version 119,
    /// ADR 0241): the group in both columns; the cursor's slot for a
    /// recording made before `RULE` version 119 and under
    /// `MERCS_AI_GROUP_FIRE=cursor`.
    pub ai_group_fire: mercs_sim::ai_group_fire::AiGroupFire,
    /// How a standing boxed piece whose drawn shells are sealed is measured
    /// (`mercs_app::sealed_boxes::SealedBoxes`, `RULE` version 120, ADR
    /// 0242): its drawn triangles in both columns; both builds' world box
    /// for a recording made before `RULE` version 120 and under
    /// `MERCS_SEALED_BOXES=boxed`. The world is assembled with it
    /// (`world_repair::options`).
    pub sealed_boxes: mercs_app::sealed_boxes::SealedBoxes,
    /// Whether a scripted craft that lands comes to rest on the ground
    /// (`mercs_sim::path_ground::Landing`, `RULE` version 121, ADR 0243): on
    /// it in Enhanced's column, and in Classic's from `RULE` version 128;
    /// where its task ended in Classic's before, for a recording made before
    /// `RULE` version 121 and under `MERCS_LANDING=hover`.
    pub landing: mercs_sim::path_ground::Landing,
    /// How wide a floor a sealed piece's box must hold to collide as it is
    /// drawn (`mercs_app::sealed_boxes::SealedFloor`, `RULE` version 122, ADR
    /// 0244): the lowered one in both columns; `RULE` 120's for a recording
    /// made before `RULE` version 122 and under `MERCS_SEALED_BOXES=5000`.
    /// The world is assembled with it (`world_repair::options`).
    pub sealed_floor: mercs_app::sealed_boxes::SealedFloor,
    /// How a standing boxed piece with an opening in the air is measured
    /// (`mercs_app::open_boxes::OpenBoxes`, `RULE` version 123, ADR 0245):
    /// its drawn triangles in both columns; both builds' world box for a
    /// recording made before `RULE` version 123 and under
    /// `MERCS_OPEN_BOXES=boxed`. The world is assembled with it
    /// (`world_repair::options`).
    pub open_boxes: mercs_app::open_boxes::OpenBoxes,
    /// How wide a floor a piece with an opening in the air must hold to
    /// collide as it is drawn (`mercs_app::open_boxes::OpenFloor`, `RULE`
    /// version 131, ADR 0257): the lowered one in both columns; `RULE` 123's
    /// for a recording made before `RULE` version 131 and under
    /// `MERCS_OPEN_BOXES=2000`. The world is assembled with it
    /// (`world_repair::options`).
    pub open_floor: mercs_app::open_boxes::OpenFloor,
    /// What the AI's avoidance probes at a piece drawn open
    /// (`mercs_sim::open_probe::OpenProbe`, `RULE` version 132, ADR 0258):
    /// its old box in Classic's column; the drawn piece in Enhanced's, for a
    /// recording made before `RULE` version 132 and under
    /// `MERCS_OPEN_PROBE=drawn`.
    pub open_probe: mercs_sim::open_probe::OpenProbe,
    /// Whether a net game's bot turns on a human pilot who hits it
    /// (`mercs_sim::bot_react::BotReact`, `RULE` version 136, ADR 0268): it
    /// does in both columns; it keeps its target for a recording made before
    /// `RULE` version 136 and under `MERCS_BOT_REACT=off`.
    pub bot_react: mercs_sim::bot_react::BotReact,
    /// Whether a machine gun fires three rounds a unit of ammunition
    /// (`mercs_sim::machine_gun_rounds::MachineGunRounds`, `RULE` version
    /// 138-140, ADR 0276): one in Classic, three in Enhanced.
    /// Classic recordings from 139 retain cycle spacing.
    pub machine_gun_rounds: mercs_sim::machine_gun_rounds::MachineGunRounds,
    /// How an AI actor in `target` aims its torso
    /// (`mercs_sim::target_aim::TargetAim`, `RULE` version 141, ADR 0281):
    /// every pilot's torso turned onto its target in both columns, the
    /// original's aim routines; a plain pilot's legs for a recording made
    /// before `RULE` version 141.
    pub target_aim: mercs_sim::target_aim::TargetAim,
    /// Whether a pilot seated in a hovercraft has a sideways drive
    /// (`mercs_sim::hover_strafe::HoverStrafe`, `RULE` version 143, ADR
    /// 0283): Enhanced's column; none in Classic and in a recording made
    /// before 143.
    pub hover_strafe: mercs_sim::hover_strafe::HoverStrafe,
    /// Whether craft of one flight keep their distance
    /// (`mercs_sim::craft_spacing::CraftSpacing`, `RULE` version 145, ADR
    /// 0288): Enhanced's column; none in Classic and in a recording made
    /// before 145.
    pub craft_spacing: mercs_sim::craft_spacing::CraftSpacing,
    /// Where `lut1scn1`'s Boom groups stand
    /// (`mercs_sim::trap_markers::TrapMarkers`, `RULE` version 146, ADR
    /// 0309): on the bait in both columns, their nukes' sweep alone dealing
    /// damage; their own markers in a recording made before 146.
    pub trap_markers: mercs_sim::trap_markers::TrapMarkers,
    /// How a pilot's MASC works (`mercs_sim::masc::Masc`, `RULE` versions
    /// 147 and 148, ADRs 0319 and 0320): the original's under Classic,
    /// MechWarrior Online's under Enhanced, not at all in a recording made
    /// before 147. `MERCS_MASC=off` for none.
    pub masc: mercs_sim::masc::Masc,
    /// Whether a hired aerotech pilot flies
    /// (`mercs_sim::hired_fighter::HiredFighter`, `RULE` version 149, ADR
    /// 0321): he does, under Classic from 150, and not in an older
    /// recording. `MERCS_HIRED_FIGHTER=off` for none.
    pub hired_fighter: mercs_sim::hired_fighter::HiredFighter,
    /// What he does while he has no order
    /// (`mercs_sim::hired_fighter::HiredConduct`, `RULE` version 150, ADR
    /// 0322): under Enhanced he answers a craft that comes after him and gets
    /// away from anything else that shoots at him.
    /// `MERCS_HIRED_CONDUCT=escort` for neither.
    pub hired_conduct: mercs_sim::hired_fighter::HiredConduct,
    /// The fighter he flies (`mercs_sim::hired_fighter::HiredModel`, `RULE`
    /// version 150, ADR 0322): the one his record names in both presets, the
    /// Stuka in an older recording. `MERCS_HIRED_FIGHTER_MODEL=stuka` for that.
    pub hired_model: mercs_sim::hired_fighter::HiredModel,
    /// Whose rules send an actor to its group's leader where they name him
    /// (`mercs_sim::leader_selector::LeaderSelector`, `RULE` version 151, ADR
    /// 0323): the player's group's in both columns, so that a wingman comes
    /// back to the player after a kill; nobody's in an older recording.
    /// `MERCS_LEADER_SELECTOR=slot` for that.
    pub leader_selector: mercs_sim::leader_selector::LeaderSelector,
    /// Whether an order that waits for a lost DropShip goes on
    /// (`mercs_sim::craft_arrivals::CraftArrivals`, `RULE` version 152, ADR
    /// 0324): it does under Enhanced, not under Classic nor in an older
    /// recording. `MERCS_CRAFT_ARRIVALS=awaited` for never.
    pub craft_arrivals: mercs_sim::craft_arrivals::CraftArrivals,
    /// What a fighter or a helicopter without its engines does
    /// (`mercs_sim::engine_loss::EngineLoss`, `RULE` version 153, ADR 0325):
    /// it crashes under Enhanced and hovers under Classic and in an older
    /// recording. `MERCS_ENGINE_LOSS=hovers` for the hover.
    pub engine_loss: mercs_sim::engine_loss::EngineLoss,
    /// Where `sol1scn1`'s three champions start
    /// (`mercs_sim::arena_starts::ArenaStarts`, `RULE` version 154, ADR 0328):
    /// in their caves under both presets, together in the middle of the arena
    /// in an older recording. `MERCS_ARENA_STARTS=titanium` for the middle.
    pub arena_starts: mercs_sim::arena_starts::ArenaStarts,
    /// Which chassis a Clan Jenner stands on
    /// (`mercs_sim::clan_jenner::ClanJenner`, `RULE` version 155, ADR 0329):
    /// the Jenner IIC's under both presets, the Inner Sphere's in an older
    /// recording. `MERCS_CLAN_JENNER=isjenner` for the Inner Sphere's.
    pub clan_jenner: mercs_sim::clan_jenner::ClanJenner,
    /// Whether a scene that loads no formations has the standard ones
    /// (`mercs_sim::scene_formations::SceneFormations`, `RULE` version 156,
    /// ADR 0330): it has under both presets, and none in an older recording.
    /// `MERCS_SCENE_FORMATIONS=authored` for none.
    pub scene_formations: mercs_sim::scene_formations::SceneFormations,
    /// What an AI ground actor does that drives and gets nowhere
    /// (`mercs_sim::way_out::WayOut`, `RULE` version 157, ADR 0331): it backs
    /// off and goes round under Enhanced, and presses on under Classic and in
    /// an older recording. `MERCS_WAY_OUT=presses` for that.
    pub way_out: mercs_sim::way_out::WayOut,
    /// Whether the held Mechs near one that is hit wake with it
    /// (`mercs_sim::wake_together::WakeTogether`, `RULE` version 158, ADR
    /// 0334): those within 600 m wake together on the Luthien missions under
    /// Enhanced, each wakes for itself under Classic and in an older
    /// recording. `MERCS_WAKE_TOGETHER=alone` for that.
    pub wake_together: mercs_sim::wake_together::WakeTogether,
    /// How long a held Mech woken by an attack takes to start up
    /// (`mercs_sim::quick_start::QuickStart`, `RULE` version 159, ADR 0334):
    /// three seconds under Enhanced, the six to eight seconds of any start-up
    /// under Classic and in an older recording. `MERCS_QUICK_START=cold` for
    /// that.
    pub quick_start: mercs_sim::quick_start::QuickStart,
    /// Whether a shot does less damage past its listed range
    /// (`mercs_sim::range_falloff::RangeFalloff`, `RULE` version 160, ADR
    /// 0335): from the listed range a straight line down to nothing at double
    /// under Enhanced, all of it to the end of its flight under Classic and
    /// in an older recording. `MERCS_RANGE_FALLOFF=whole` for that.
    pub range_falloff: mercs_sim::range_falloff::RangeFalloff,
    /// Whether an AI pilot fires past his weapons' listed range at who
    /// attacked him (`mercs_sim::long_fire::LongFire`, `RULE` version 161,
    /// ADR 0335): with energy weapons and Gauss rifles, to where the shot
    /// still does a quarter of its damage under Enhanced, never under Classic
    /// and in an older recording. `MERCS_LONG_FIRE=listed` for that.
    pub long_fire: mercs_sim::long_fire::LongFire,
    /// Whether and when an AI actor's drive reverses while its manoeuvre
    /// holds the reverse byte (`mercs_sim::ai_backoff::AiBackoff`, `RULE`
    /// versions 124 and 130, ADR 0246 and 0256): once the walk cycle reaches
    /// its reverse node in both columns; at once for a recording made at 124
    /// to 129 and under `MERCS_AI_BACKOFF=at-once`; forward for a recording
    /// made before `RULE` version 124 and under `MERCS_AI_BACKOFF=forward`.
    pub ai_backoff: mercs_sim::ai_backoff::AiBackoff,
    /// What an AI actor's arm 0 closes to (`mercs_sim::ai_standoff::AiStandoff`,
    /// `RULE` version 125, ADR 0247): the pilot record's distance in both
    /// columns; 15,000 for every actor for a recording made before `RULE`
    /// version 125 and under `MERCS_AI_STANDOFF=flat`.
    pub ai_standoff: mercs_sim::ai_standoff::AiStandoff,
    /// Whether a flying craft named in the route table flies its leg through
    /// the table's waypoints (`mercs_sim::craft_routes::CraftRoutes`, `RULE`
    /// version 126, ADR 0248): routed in Enhanced's column; straight in
    /// Classic's, for a recording made before `RULE` version 126 and under
    /// `MERCS_CRAFT_ROUTES=straight`.
    pub craft_routes: mercs_sim::craft_routes::CraftRoutes,
    /// Whether the player's group keys, `;` and the promoted trigger sweep
    /// every ready weapon of the group (`mercs_sim::group_keys::GroupKeys`,
    /// `RULE` version 129, ADR 0241): the sweep in Classic's column; the walk
    /// in Enhanced's, for a recording made before `RULE` version 129 and under
    /// `MERCS_GROUP_KEYS=walk`; the sweep with the original's chain trigger
    /// and one cursor in Classic's column from `RULE` version 133 (ADR 0260);
    /// with a group's fire button following the toggle from `RULE` version
    /// 134 (ADR 0266); the walk with a fire mode a weapon group in
    /// Enhanced's column from `RULE` version 135 (ADR 0267), every held
    /// group key firing its own group from 137 (ADR 0272).
    pub group_keys: mercs_sim::group_keys::GroupKeys,
    /// The presentation group, the career's with the environment laid over.
    ///
    /// **All of it reaches the flight but the texture filter**, which is
    /// chosen when the window's device is brought up, before any career is
    /// loaded, and stays `MERCS_TEXTURE_FILTER`'s; see
    /// `hardware::TextureFilter`. Until 2026-09-24 none of it did: the options
    /// page recorded the group and the renderer read only its levers.
    pub presentation: Presentation,
}

impl FlightRules {
    /// **The switches of a resolved ruleset**, the environment already laid
    /// over it or not, as the caller chose.
    #[must_use]
    pub fn of(resolved: Ruleset) -> Self {
        FlightRules {
            durability: resolved.rules.durability_scale,
            difficulty: match resolved.rules.difficulty {
                Difficulty::Unscaled => None,
                Difficulty::Easy => Some(mercs_sim::difficulty::Difficulty::Easy),
                Difficulty::Medium => Some(mercs_sim::difficulty::Difficulty::Medium),
                Difficulty::Hard => Some(mercs_sim::difficulty::Difficulty::Hard),
            },
            leg_loss: match resolved.rules.leg_loss {
                RuleLegLoss::PerHitDraw => LegLoss::ClassicRoll,
                RuleLegLoss::HoldsOnce => LegLoss::TwoStage,
            },
            facing: match resolved.rules.armour_facing {
                ArmourFacing::Legs => FacingHeading::ClassicLegs,
                ArmourFacing::Torso => FacingHeading::Torso,
            },
            convergence: match resolved.rules.weapon_fire {
                WeaponFire::AimDistance => Convergence::Classic,
                WeaponFire::Converged => Convergence::Converged,
            },
            ai_needs_line_of_fire: resolved.rules.ai_line_of_fire == AiLineOfFire::Required,
            ai_clears_wrecks: resolved.rules.wreck_clearance == WreckClearance::KeepClear,
            flyers_give_way: resolved.rules.flyer_contact == FlyerContact::GivesWay,
            reticle_takes_first_press: resolved.rules.reticle_lock == ReticleLock::FirstPress,
            lock_with_any_launcher: resolved.rules.missile_lock == MissileLock::AnyLauncher,
            lock_needs_sight: resolved.rules.missile_sight == MissileSight::Required,
            narc_plants_beacon: resolved.rules.narc_beacon == NarcBeacon::Planted,
            ground_relief: (resolved.rules.ground_relief == GroundRelief::Detailed)
                .then_some(resolved.rules.ground_relief_strength),
            hull_alignment: resolved.rules.hull_alignment,
            nuke_markers_pass_through: resolved.rules.nuke_markers == NukeMarkers::PassThrough,
            wreck_parts: resolved.rules.wreck_parts,
            missile_aim: match resolved.rules.missile_aim {
                MissileAim::SphereCentre => mercs_sim::projectiles::MissileAim::SphereCentre,
                MissileAim::Original => mercs_sim::projectiles::MissileAim::Original,
                MissileAim::Strike => mercs_sim::projectiles::MissileAim::Strike,
            },
            empty_sections: match resolved.rules.empty_sections {
                mercs_campaign::ruleset::EmptySections::Lost => {
                    mercs_sim::empty_sections::EmptySections::Lost
                }
                mercs_campaign::ruleset::EmptySections::Standing => {
                    mercs_sim::empty_sections::EmptySections::Standing
                }
            },
            disable_on_leg: match resolved.rules.disable_on_leg {
                mercs_campaign::ruleset::DisableOnLeg::Deadline => {
                    mercs_sim::disable_on_leg::DisableOnLeg::Deadline
                }
                mercs_campaign::ruleset::DisableOnLeg::LegLost => {
                    mercs_sim::disable_on_leg::DisableOnLeg::LegLost
                }
            },
            relief_ai: match resolved.rules.relief_ai {
                mercs_campaign::ruleset::ReliefAi::Recovered => {
                    mercs_sim::mission_runtime::relief_ai::ReliefAi::Recovered
                }
                mercs_campaign::ruleset::ReliefAi::Aware => {
                    mercs_sim::mission_runtime::relief_ai::ReliefAi::Aware
                }
            },
            pair_frame: match resolved.rules.pair_frame {
                mercs_campaign::ruleset::PairFrame::Positions => {
                    mercs_sim::actor_pair_frame::PairFrame::Positions
                }
                mercs_campaign::ruleset::PairFrame::Vehicles => {
                    mercs_sim::actor_pair_frame::PairFrame::Vehicles
                }
                mercs_campaign::ruleset::PairFrame::Origins => {
                    mercs_sim::actor_pair_frame::PairFrame::Origins
                }
            },
            flyer_class: match resolved.rules.flyer_class {
                mercs_campaign::ruleset::FlyerClass::RestHeight => {
                    mercs_sim::mech::FlyerClass::RestHeight
                }
                mercs_campaign::ruleset::FlyerClass::Drawn => mercs_sim::mech::FlyerClass::Drawn,
            },
            head_throw: match resolved.rules.head_throw {
                mercs_campaign::ruleset::HeadThrow::Kept => mercs_sim::head_throw::HeadThrow::Kept,
                mercs_campaign::ruleset::HeadThrow::Thrown => {
                    mercs_sim::head_throw::HeadThrow::Thrown
                }
            },
            structure_footing: resolved.rules.structure_footing,
            flyer_wrecks: match resolved.rules.flyer_wrecks {
                mercs_campaign::ruleset::FlyerWrecks::Hover => {
                    mercs_sim::flyer_wrecks::FlyerWrecks::Hover
                }
                mercs_campaign::ruleset::FlyerWrecks::Fall => {
                    mercs_sim::flyer_wrecks::FlyerWrecks::Fall
                }
            },
            walk_off: match resolved.rules.walk_off {
                mercs_campaign::ruleset::WalkOff::Follow => mercs_sim::walk_off::WalkOff::Follow,
                mercs_campaign::ruleset::WalkOff::Fall => mercs_sim::walk_off::WalkOff::Fall,
            },
            buz1_mesa: match resolved.rules.buz1_mesa {
                mercs_campaign::ruleset::Buz1Mesa::Authored => mercs_app::buz1_mesa::Mesa::Authored,
                mercs_campaign::ruleset::Buz1Mesa::Lowered => mercs_app::buz1_mesa::Mesa::Lowered,
                mercs_campaign::ruleset::Buz1Mesa::Mended => mercs_app::buz1_mesa::Mesa::Mended,
            },
            splash_centre: match resolved.rules.splash_centre {
                mercs_campaign::ruleset::SplashCentre::Position => {
                    mercs_sim::splash_centre::SplashCentre::Position
                }
                mercs_campaign::ruleset::SplashCentre::Origin => {
                    mercs_sim::splash_centre::SplashCentre::Origin
                }
            },
            wreck_burn: match resolved.rules.wreck_burn {
                mercs_campaign::ruleset::WreckBurn::AtDeath => {
                    mercs_sim::wreck_burn::WreckBurn::AtDeath
                }
                mercs_campaign::ruleset::WreckBurn::Follows => {
                    mercs_sim::wreck_burn::WreckBurn::Follows
                }
            },
            ai_probe: match resolved.rules.ai_probe {
                mercs_campaign::ruleset::AiProbe::Level => {
                    mercs_sim::mission_runtime::relief_ai::AiProbe::Level
                }
                mercs_campaign::ruleset::AiProbe::Ground => {
                    mercs_sim::mission_runtime::relief_ai::AiProbe::Ground
                }
            },
            path_repairs: match resolved.rules.path_repairs {
                mercs_campaign::ruleset::PathRepairs::Before => {
                    mercs_sim::path_motion::PathRepairs::Before
                }
                mercs_campaign::ruleset::PathRepairs::Corrected => {
                    mercs_sim::path_motion::PathRepairs::Corrected
                }
            },
            splash_sphere: match resolved.rules.splash_sphere {
                mercs_campaign::ruleset::SplashSphere::Origin => {
                    mercs_sim::splash_sphere::SplashSphere::Origin
                }
                mercs_campaign::ruleset::SplashSphere::BoxCentre => {
                    mercs_sim::splash_sphere::SplashSphere::BoxCentre
                }
            },
            actor_gravity: match resolved.rules.actor_gravity {
                mercs_campaign::ruleset::ActorGravity::Standard => {
                    mercs_sim::actor_gravity::ActorGravity::Standard
                }
                mercs_campaign::ruleset::ActorGravity::Map => {
                    mercs_sim::actor_gravity::ActorGravity::Map
                }
            },
            spa2_repairs: match resolved.rules.spa2_repairs {
                mercs_campaign::ruleset::Spa2Repairs::Before => {
                    mercs_sim::spa2_repairs::Spa2Repairs::Before
                }
                mercs_campaign::ruleset::Spa2Repairs::Corrected => {
                    mercs_sim::spa2_repairs::Spa2Repairs::Corrected
                }
            },
            spawn_drop: match resolved.rules.spawn_drop {
                mercs_campaign::ruleset::SpawnDrop::Fall => mercs_sim::spawn_drop::SpawnDrop::Fall,
                mercs_campaign::ruleset::SpawnDrop::OnSupport => {
                    mercs_sim::spawn_drop::SpawnDrop::OnSupport
                }
            },
            manoeuvre_gate: match resolved.rules.manoeuvre_gate {
                mercs_campaign::ruleset::ManoeuvreGate::Every => {
                    mercs_sim::manoeuvre_gate::ManoeuvreGate::Every
                }
                mercs_campaign::ruleset::ManoeuvreGate::Mechs => {
                    mercs_sim::manoeuvre_gate::ManoeuvreGate::Mechs
                }
            },
            ai_steering: match resolved.rules.ai_steering {
                mercs_campaign::ruleset::AiSteering::Recovered => {
                    mercs_sim::mission_runtime::steer_round::AiSteering::Recovered
                }
                mercs_campaign::ruleset::AiSteering::Round => {
                    mercs_sim::mission_runtime::steer_round::AiSteering::Round
                }
            },
            objective_repairs: match resolved.rules.objective_repairs {
                mercs_campaign::ruleset::ObjectiveRepairs::Authored => {
                    mercs_sim::objective_repairs::ObjectiveRepairs::Authored
                }
                mercs_campaign::ruleset::ObjectiveRepairs::Corrected => {
                    mercs_sim::objective_repairs::ObjectiveRepairs::Corrected
                }
                mercs_campaign::ruleset::ObjectiveRepairs::Closed => {
                    mercs_sim::objective_repairs::ObjectiveRepairs::Closed
                }
            },
            spawn_placement: match resolved.rules.spawn_placement {
                mercs_campaign::ruleset::SpawnPlacement::Authored => {
                    mercs_sim::spawn_beside::SpawnPlacement::Authored
                }
                mercs_campaign::ruleset::SpawnPlacement::Beside => {
                    mercs_sim::spawn_beside::SpawnPlacement::Beside
                }
            },
            obstacle_side: match resolved.rules.obstacle_side {
                mercs_campaign::ruleset::ObstacleSide::Centre => {
                    mercs_sim::mission_runtime::steer_round::ObstacleSide::Centre
                }
                mercs_campaign::ruleset::ObstacleSide::Clear => {
                    mercs_sim::mission_runtime::steer_round::ObstacleSide::Clear
                }
            },
            world_collision: match resolved.rules.world_collision {
                mercs_campaign::ruleset::WorldCollision::Before => {
                    mercs_sim::world_collision::WorldCollision::Before
                }
                mercs_campaign::ruleset::WorldCollision::Recovered => {
                    mercs_sim::world_collision::WorldCollision::Recovered
                }
            },
            ai_hold: match resolved.rules.ai_hold {
                mercs_campaign::ruleset::AiHold::HandedBack => {
                    mercs_sim::mission_runtime::steer_round::AiHold::HandedBack
                }
                mercs_campaign::ruleset::AiHold::Held => {
                    mercs_sim::mission_runtime::steer_round::AiHold::Held
                }
            },
            ai_reach: match resolved.rules.ai_reach {
                mercs_campaign::ruleset::AiReach::FromCentre => {
                    mercs_sim::mission_runtime::steer_round::AiReach::FromCentre
                }
                mercs_campaign::ruleset::AiReach::WhereShort => {
                    mercs_sim::mission_runtime::steer_round::AiReach::PastSizeWhereShort
                }
            },
            splash_heat: match resolved.rules.splash_heat {
                mercs_campaign::ruleset::SplashHeat::Delivered => {
                    mercs_sim::splash_heat::SplashHeat::Delivered
                }
                mercs_campaign::ruleset::SplashHeat::Unread => {
                    mercs_sim::splash_heat::SplashHeat::Unread
                }
            },
            spawn_clear: match resolved.rules.spawn_clear {
                mercs_campaign::ruleset::SpawnClear::Buildings => {
                    mercs_sim::spawn_clear::SpawnClear::Buildings
                }
                mercs_campaign::ruleset::SpawnClear::Geometry => {
                    mercs_sim::spawn_clear::SpawnClear::Geometry
                }
                mercs_campaign::ruleset::SpawnClear::Fighters => {
                    mercs_sim::spawn_clear::SpawnClear::Fighters
                }
            },
            unbound_targets: match resolved.rules.unbound_targets {
                mercs_campaign::ruleset::UnboundTargets::Pending => {
                    mercs_sim::unbound_targets::UnboundTargets::Pending
                }
                mercs_campaign::ruleset::UnboundTargets::Recovered => {
                    mercs_sim::unbound_targets::UnboundTargets::Recovered
                }
                mercs_campaign::ruleset::UnboundTargets::Corrected => {
                    mercs_sim::unbound_targets::UnboundTargets::Corrected
                }
            },
            jump_landing: match resolved.rules.jump_landing {
                mercs_campaign::ruleset::JumpLanding::Anywhere => {
                    mercs_sim::jump_landing::JumpLanding::Anywhere
                }
                mercs_campaign::ruleset::JumpLanding::Open => {
                    mercs_sim::jump_landing::JumpLanding::Open
                }
                mercs_campaign::ruleset::JumpLanding::Probed => {
                    mercs_sim::jump_landing::JumpLanding::Probed
                }
            },
            craft_climb: match resolved.rules.craft_climb {
                mercs_campaign::ruleset::CraftClimb::PerUpdate => {
                    mercs_sim::craft_climb::CraftClimb::PerUpdate
                }
                mercs_campaign::ruleset::CraftClimb::AtItsRate => {
                    mercs_sim::craft_climb::CraftClimb::AtItsRate
                }
            },
            craft_patrol: match resolved.rules.craft_patrol {
                mercs_campaign::ruleset::CraftPatrol::Held => {
                    mercs_sim::craft_patrol::CraftPatrol::Held
                }
                mercs_campaign::ruleset::CraftPatrol::Circle => {
                    mercs_sim::craft_patrol::CraftPatrol::Circle
                }
                mercs_campaign::ruleset::CraftPatrol::Aerodynes => {
                    mercs_sim::craft_patrol::CraftPatrol::Aerodynes
                }
                mercs_campaign::ruleset::CraftPatrol::Clear => {
                    mercs_sim::craft_patrol::CraftPatrol::Clear
                }
                mercs_campaign::ruleset::CraftPatrol::ClimbOut => {
                    mercs_sim::craft_patrol::CraftPatrol::ClimbOut
                }
            },
            craft_course: match resolved.rules.craft_course {
                mercs_campaign::ruleset::CraftCourse::Cached => {
                    mercs_sim::craft_course::CraftCourse::Cached
                }
                mercs_campaign::ruleset::CraftCourse::Prompt => {
                    mercs_sim::craft_course::CraftCourse::Prompt
                }
            },
            formation_frame: match resolved.rules.formation_frame {
                mercs_campaign::ruleset::FormationFrame::Unconverted => {
                    mercs_sim::formation::FormationFrame::Unconverted
                }
                mercs_campaign::ruleset::FormationFrame::Scene => {
                    mercs_sim::formation::FormationFrame::Scene
                }
            },
            flamer_heat_cap: match resolved.rules.flamer_heat_cap {
                mercs_campaign::ruleset::FlamerHeatCap::Uncapped => {
                    mercs_sim::flamer_heat_cap::FlamerHeatCap::Uncapped
                }
                mercs_campaign::ruleset::FlamerHeatCap::At(cap) => {
                    mercs_sim::flamer_heat_cap::FlamerHeatCap::At(f32::from(cap))
                }
            },
            tank_drive: match resolved.rules.tank_drive {
                mercs_campaign::ruleset::TankDrive::Held => mercs_sim::bet2_tank::TankDrive::Held,
                mercs_campaign::ruleset::TankDrive::Ordered => {
                    mercs_sim::bet2_tank::TankDrive::Ordered
                }
                mercs_campaign::ruleset::TankDrive::Fighting => {
                    mercs_sim::bet2_tank::TankDrive::Fighting
                }
                mercs_campaign::ruleset::TankDrive::Armed => mercs_sim::bet2_tank::TankDrive::Armed,
                mercs_campaign::ruleset::TankDrive::Rationed(q) => {
                    mercs_sim::bet2_tank::TankDrive::Rationed(q)
                }
                mercs_campaign::ruleset::TankDrive::Split => mercs_sim::bet2_tank::TankDrive::Split,
            },
            tank_armour: match resolved.rules.tank_armour {
                mercs_campaign::ruleset::TankArmour::AsAuthored => {
                    mercs_sim::bet2_tank::TankArmour::AsAuthored
                }
                mercs_campaign::ruleset::TankArmour::Times(k) => {
                    mercs_sim::bet2_tank::TankArmour::Times(k)
                }
                mercs_campaign::ruleset::TankArmour::RearAsFront(k) => {
                    mercs_sim::bet2_tank::TankArmour::RearAsFront(k)
                }
            },
            held_wake: match resolved.rules.held_wake {
                mercs_campaign::ruleset::HeldWake::Authored => {
                    mercs_sim::held_wake::HeldWake::Authored
                }
                mercs_campaign::ruleset::HeldWake::Sighted => {
                    mercs_sim::held_wake::HeldWake::Sighted
                }
            },
            craft_defence: match resolved.rules.craft_defence {
                mercs_campaign::ruleset::CraftDefence::Authored => {
                    mercs_sim::craft_defence::CraftDefence::Authored
                }
                mercs_campaign::ruleset::CraftDefence::Engaged => {
                    mercs_sim::craft_defence::CraftDefence::Engaged
                }
            },
            dependency_repairs: match resolved.rules.dependency_repairs {
                mercs_campaign::ruleset::DependencyRepairs::Authored => {
                    mercs_sim::objective_repairs::DependencyRepairs::Authored
                }
                mercs_campaign::ruleset::DependencyRepairs::Corrected => {
                    mercs_sim::objective_repairs::DependencyRepairs::Corrected
                }
            },
            spa3_pace: match resolved.rules.spa3_pace {
                mercs_campaign::ruleset::Spa3Pace::Original => {
                    mercs_sim::spa3_pace::Spa3Pace::Original
                }
                mercs_campaign::ruleset::Spa3Pace::Ground => mercs_sim::spa3_pace::Spa3Pace::Ground,
                mercs_campaign::ruleset::Spa3Pace::Percent(p) => {
                    mercs_sim::spa3_pace::Spa3Pace::Percent(p)
                }
            },
            craft_trail: match resolved.rules.craft_trail {
                mercs_campaign::ruleset::CraftTrail::Nose => {
                    mercs_sim::craft_trail::CraftTrail::Nose
                }
                mercs_campaign::ruleset::CraftTrail::Engines => {
                    mercs_sim::craft_trail::CraftTrail::Engines
                }
            },
            player_attack: match resolved.rules.player_attack {
                mercs_campaign::ruleset::PlayerAttack::Aimed => {
                    mercs_sim::player_attack::PlayerAttack::Aimed
                }
                mercs_campaign::ruleset::PlayerAttack::Struck => {
                    mercs_sim::player_attack::PlayerAttack::Struck
                }
            },
            lbt_flee: match resolved.rules.lbt_flee {
                mercs_campaign::ruleset::LbtFlee::Authored => {
                    mercs_sim::bet2_lbts::LbtFlee::Authored
                }
                mercs_campaign::ruleset::LbtFlee::Never => mercs_sim::bet2_lbts::LbtFlee::Never,
            },
            debris_gravity: match resolved.rules.debris_gravity {
                mercs_campaign::ruleset::DebrisGravity::OneG => {
                    mercs_sim::debris_gravity::DebrisGravity::OneG
                }
                mercs_campaign::ruleset::DebrisGravity::Map => {
                    mercs_sim::debris_gravity::DebrisGravity::Map
                }
            },
            entry_flags: match resolved.rules.entry_flags {
                mercs_campaign::ruleset::EntryFlags::Before => {
                    mercs_sim::entry_flags::EntryFlags::Before
                }
                mercs_campaign::ruleset::EntryFlags::BothBuilds => {
                    mercs_sim::entry_flags::EntryFlags::BothBuilds
                }
            },
            debris_roof: match resolved.rules.debris_roof {
                mercs_campaign::ruleset::DebrisRoof::Through => {
                    mercs_sim::debris_roof::DebrisRoof::Through
                }
                mercs_campaign::ruleset::DebrisRoof::Bounces => {
                    mercs_sim::debris_roof::DebrisRoof::Bounces
                }
            },
            weapon_pace: match resolved.rules.weapon_pace {
                mercs_campaign::ruleset::WeaponPace::Recovered => {
                    mercs_sim::weapons::WeaponPace::Recovered
                }
                mercs_campaign::ruleset::WeaponPace::Retimed => {
                    mercs_sim::weapons::WeaponPace::Retimed
                }
                mercs_campaign::ruleset::WeaponPace::Rebalanced => {
                    mercs_sim::weapons::WeaponPace::Rebalanced
                }
                mercs_campaign::ruleset::WeaponPace::Ranged => {
                    mercs_sim::weapons::WeaponPace::Ranged
                }
            },
            roof_tiers: resolved.rules.roof_tiers == mercs_campaign::ruleset::RoofTiers::Raised,
            cosmetic_draws: match resolved.rules.cosmetic_draws {
                mercs_campaign::ruleset::CosmeticDraws::Simulation => {
                    mercs_sim::cosmetic_draws::CosmeticDraws::Simulation
                }
                mercs_campaign::ruleset::CosmeticDraws::Presentation => {
                    mercs_sim::cosmetic_draws::CosmeticDraws::Presentation
                }
            },
            jump_lift: match resolved.rules.jump_lift {
                mercs_campaign::ruleset::JumpLift::Recovered => {
                    mercs_sim::jump_lift::JumpLift::Recovered
                }
                mercs_campaign::ruleset::JumpLift::Climb => mercs_sim::jump_lift::JumpLift::Climb,
            },
            walkoff_push: match resolved.rules.walkoff_push {
                mercs_campaign::ruleset::WalkOffPush::Recovered => {
                    mercs_sim::walkoff_push::WalkOffPush::Recovered
                }
                mercs_campaign::ruleset::WalkOffPush::Clear => {
                    mercs_sim::walkoff_push::WalkOffPush::Clear
                }
            },
            missile_let_go: match resolved.rules.missile_let_go {
                mercs_campaign::ruleset::MissileLetGo::Crawl => {
                    mercs_sim::missile_let_go::MissileLetGo::Crawl
                }
                mercs_campaign::ruleset::MissileLetGo::LetGo => {
                    mercs_sim::missile_let_go::MissileLetGo::LetGo
                }
            },
            torso_draw: match resolved.rules.torso_draw {
                mercs_campaign::ruleset::TorsoDraw::Salted => {
                    mercs_sim::torso_draw::TorsoDraw::Salted
                }
                mercs_campaign::ruleset::TorsoDraw::Drawn => {
                    mercs_sim::torso_draw::TorsoDraw::Drawn
                }
            },
            thrown_muzzles: match resolved.rules.thrown_muzzles {
                mercs_campaign::ruleset::ThrownMuzzles::FireOn => {
                    mercs_sim::thrown_muzzles::ThrownMuzzles::FireOn
                }
                mercs_campaign::ruleset::ThrownMuzzles::Destroyed => {
                    mercs_sim::thrown_muzzles::ThrownMuzzles::Destroyed
                }
            },
            missing_muzzles: match resolved.rules.missing_muzzles {
                mercs_campaign::ruleset::MissingMuzzles::StandIn => {
                    mercs_sim::missing_muzzles::MissingMuzzles::StandIn
                }
                mercs_campaign::ruleset::MissingMuzzles::Borrowed => {
                    mercs_sim::missing_muzzles::MissingMuzzles::Borrowed
                }
            },
            mek_join: match resolved.rules.mek_join {
                mercs_campaign::ruleset::MekJoin::FirstMatch => {
                    mercs_sim::mek_join::MekJoin::FirstMatch
                }
                mercs_campaign::ruleset::MekJoin::Original => {
                    mercs_sim::mek_join::MekJoin::Original
                }
            },
            slope_pull: match resolved.rules.slope_pull {
                mercs_campaign::ruleset::SlopePull::Level => {
                    mercs_sim::slope_pull::SlopePull::Level
                }
                mercs_campaign::ruleset::SlopePull::Pulled => {
                    mercs_sim::slope_pull::SlopePull::Pulled
                }
            },
            missile_lead: match resolved.rules.missile_lead {
                mercs_campaign::ruleset::MissileLead::Pursuit => {
                    mercs_sim::missile_lead::MissileLead::Pursuit
                }
                mercs_campaign::ruleset::MissileLead::Lead => {
                    mercs_sim::missile_lead::MissileLead::Lead
                }
            },
            splash_crowd: match resolved.rules.splash_crowd {
                mercs_campaign::ruleset::SplashCrowd::Shared => {
                    mercs_sim::splash_crowd::SplashCrowd::Shared
                }
                mercs_campaign::ruleset::SplashCrowd::PerLauncher => {
                    mercs_sim::splash_crowd::SplashCrowd::PerLauncher
                }
            },
            turned_boxes: match resolved.rules.turned_boxes {
                mercs_campaign::ruleset::TurnedBoxes::World => {
                    mercs_app::turned_boxes::TurnedBoxes::World
                }
                mercs_campaign::ruleset::TurnedBoxes::OwnFrame => {
                    mercs_app::turned_boxes::TurnedBoxes::OwnFrame
                }
            },
            shot_ground: match resolved.rules.shot_ground {
                mercs_campaign::ruleset::ShotGround::Plane => {
                    mercs_sim::shot_ground::ShotGround::Plane
                }
                mercs_campaign::ruleset::ShotGround::Relief => {
                    mercs_sim::shot_ground::ShotGround::Relief
                }
            },
            actor_ground: match resolved.rules.actor_ground {
                mercs_campaign::ruleset::ActorGround::Plane => {
                    mercs_sim::actor_ground::ActorGround::Plane
                }
                mercs_campaign::ruleset::ActorGround::Relief => {
                    mercs_sim::actor_ground::ActorGround::Relief
                }
            },
            chassis_roots: match resolved.rules.chassis_roots {
                mercs_campaign::ruleset::ChassisRoots::Authored => {
                    mercs_sim::chassis_roots::ChassisRoots::Authored
                }
                mercs_campaign::ruleset::ChassisRoots::OnOrigin => {
                    mercs_sim::chassis_roots::ChassisRoots::OnOrigin
                }
            },
            state_entry: match resolved.rules.state_entry {
                mercs_campaign::ruleset::StateEntry::Held => {
                    mercs_sim::state_entry::StateEntry::Held
                }
                mercs_campaign::ruleset::StateEntry::Recovered => {
                    mercs_sim::state_entry::StateEntry::Recovered
                }
            },
            sheet_floats: match resolved.rules.sheet_floats {
                mercs_campaign::ruleset::SheetFloats::Authored => {
                    mercs_app::sheet_floats::SheetFloats::Authored
                }
                mercs_campaign::ruleset::SheetFloats::SetDown => {
                    mercs_app::sheet_floats::SheetFloats::SetDown
                }
            },
            path_clearance: match resolved.rules.path_clearance {
                mercs_campaign::ruleset::PathClearance::Authored => {
                    mercs_sim::path_clearance::PathClearance::Authored
                }
                mercs_campaign::ruleset::PathClearance::Held => {
                    mercs_sim::path_clearance::PathClearance::Held
                }
            },
            actor_rest: match resolved.rules.actor_rest {
                mercs_campaign::ruleset::ActorRest::Before => {
                    mercs_sim::actor_rest::ActorRest::Before
                }
                mercs_campaign::ruleset::ActorRest::Settled => {
                    mercs_sim::actor_rest::ActorRest::Settled
                }
            },
            missile_agility: match resolved.rules.missile_agility {
                mercs_campaign::ruleset::MissileAgility::Recovered => {
                    mercs_sim::missile_agility::MissileAgility::Recovered
                }
                mercs_campaign::ruleset::MissileAgility::Sluggish => {
                    mercs_sim::missile_agility::MissileAgility::Sluggish
                }
            },
            anti_missile: match resolved.rules.anti_missile {
                mercs_campaign::ruleset::AntiMissile::Absent => {
                    mercs_sim::anti_missile::AntiMissile::Absent
                }
                mercs_campaign::ruleset::AntiMissile::Recovered => {
                    mercs_sim::anti_missile::AntiMissile::Recovered
                }
                mercs_campaign::ruleset::AntiMissile::Tuned => {
                    mercs_sim::anti_missile::AntiMissile::Tuned
                }
            },
            slender_boxes: match resolved.rules.slender_boxes {
                mercs_campaign::ruleset::SlenderBoxes::Boxed => {
                    mercs_app::slender_boxes::SlenderBoxes::Boxed
                }
                mercs_campaign::ruleset::SlenderBoxes::Drawn => {
                    mercs_app::slender_boxes::SlenderBoxes::Drawn
                }
            },
            path_ground: match resolved.rules.path_ground {
                mercs_campaign::ruleset::PathGround::Authored => {
                    mercs_sim::path_ground::PathGround::Authored
                }
                mercs_campaign::ruleset::PathGround::OnRelief => {
                    mercs_sim::path_ground::PathGround::OnRelief
                }
            },
            lead_rise: match resolved.rules.lead_rise {
                mercs_campaign::ruleset::LeadRise::Level => mercs_sim::lead_rise::LeadRise::Level,
                mercs_campaign::ruleset::LeadRise::Ground => mercs_sim::lead_rise::LeadRise::Ground,
            },
            path_keep_off: match resolved.rules.path_keep_off {
                mercs_campaign::ruleset::PathKeepOff::Charges => {
                    mercs_sim::path_keep_off::PathKeepOff::Charges
                }
                mercs_campaign::ruleset::PathKeepOff::Beside => {
                    mercs_sim::path_keep_off::PathKeepOff::Beside
                }
            },
            stripped_wreck: match resolved.rules.stripped_wreck {
                mercs_campaign::ruleset::StrippedWreck::WholeBox => {
                    mercs_sim::stripped_wreck::StrippedWreck::WholeBox
                }
                mercs_campaign::ruleset::StrippedWreck::NoTarget => {
                    mercs_sim::stripped_wreck::StrippedWreck::NoTarget
                }
            },
            ai_lead: match resolved.rules.ai_lead {
                mercs_campaign::ruleset::AiLead::Unled => mercs_sim::ai_lead::AiLead::Unled,
                mercs_campaign::ruleset::AiLead::Bearing => mercs_sim::ai_lead::AiLead::Bearing,
                mercs_campaign::ruleset::AiLead::BearingAndPitch => {
                    mercs_sim::ai_lead::AiLead::BearingAndPitch
                }
            },
            ai_group_fire: match resolved.rules.ai_group_fire {
                mercs_campaign::ruleset::AiGroupFire::Cursor => {
                    mercs_sim::ai_group_fire::AiGroupFire::Cursor
                }
                mercs_campaign::ruleset::AiGroupFire::Group => {
                    mercs_sim::ai_group_fire::AiGroupFire::Group
                }
            },
            sealed_boxes: match resolved.rules.sealed_boxes {
                mercs_campaign::ruleset::SealedBoxes::Boxed => {
                    mercs_app::sealed_boxes::SealedBoxes::Boxed
                }
                mercs_campaign::ruleset::SealedBoxes::Drawn => {
                    mercs_app::sealed_boxes::SealedBoxes::Drawn
                }
            },
            landing: match resolved.rules.landing {
                mercs_campaign::ruleset::Landing::Hover => mercs_sim::path_ground::Landing::Hover,
                mercs_campaign::ruleset::Landing::OnGround => {
                    mercs_sim::path_ground::Landing::OnGround
                }
            },
            sealed_floor: match resolved.rules.sealed_floor {
                mercs_campaign::ruleset::SealedFloor::Wide => {
                    mercs_app::sealed_boxes::SealedFloor::Wide
                }
                mercs_campaign::ruleset::SealedFloor::Lowered => {
                    mercs_app::sealed_boxes::SealedFloor::Lowered
                }
            },
            open_boxes: match resolved.rules.open_boxes {
                mercs_campaign::ruleset::OpenBoxes::Boxed => {
                    mercs_app::open_boxes::OpenBoxes::Boxed
                }
                mercs_campaign::ruleset::OpenBoxes::Drawn => {
                    mercs_app::open_boxes::OpenBoxes::Drawn
                }
            },
            open_floor: match resolved.rules.open_floor {
                mercs_campaign::ruleset::OpenFloor::Wide => mercs_app::open_boxes::OpenFloor::Wide,
                mercs_campaign::ruleset::OpenFloor::Lowered => {
                    mercs_app::open_boxes::OpenFloor::Lowered
                }
            },
            open_probe: match resolved.rules.open_probe {
                mercs_campaign::ruleset::OpenProbe::Drawn => {
                    mercs_sim::open_probe::OpenProbe::Drawn
                }
                mercs_campaign::ruleset::OpenProbe::Boxed => {
                    mercs_sim::open_probe::OpenProbe::Boxed
                }
            },
            bot_react: match resolved.rules.bot_react {
                mercs_campaign::ruleset::BotReact::Kept => mercs_sim::bot_react::BotReact::Kept,
                mercs_campaign::ruleset::BotReact::Pilot => mercs_sim::bot_react::BotReact::Pilot,
            },
            machine_gun_rounds: match resolved.rules.machine_gun_rounds {
                mercs_campaign::ruleset::MachineGunRounds::One => {
                    mercs_sim::machine_gun_rounds::MachineGunRounds::One
                }
                mercs_campaign::ruleset::MachineGunRounds::Cycle => {
                    mercs_sim::machine_gun_rounds::MachineGunRounds::Cycle
                }
                mercs_campaign::ruleset::MachineGunRounds::Three => {
                    mercs_sim::machine_gun_rounds::MachineGunRounds::Three
                }
            },
            hover_strafe: match resolved.rules.hover_strafe {
                mercs_campaign::ruleset::HoverStrafe::Off => {
                    mercs_sim::hover_strafe::HoverStrafe::Off
                }
                mercs_campaign::ruleset::HoverStrafe::Strafe => {
                    mercs_sim::hover_strafe::HoverStrafe::Strafe
                }
            },
            craft_spacing: match resolved.rules.craft_spacing {
                mercs_campaign::ruleset::CraftSpacing::Off => {
                    mercs_sim::craft_spacing::CraftSpacing::Off
                }
                mercs_campaign::ruleset::CraftSpacing::Kept => {
                    mercs_sim::craft_spacing::CraftSpacing::Kept
                }
            },
            masc: match resolved.rules.masc {
                mercs_campaign::ruleset::Masc::Absent => mercs_sim::masc::Masc::Absent,
                mercs_campaign::ruleset::Masc::Original => mercs_sim::masc::Masc::Original,
                mercs_campaign::ruleset::Masc::Online => mercs_sim::masc::Masc::Online,
            },
            hired_fighter: match resolved.rules.hired_fighter {
                mercs_campaign::ruleset::HiredFighter::Absent => {
                    mercs_sim::hired_fighter::HiredFighter::Absent
                }
                mercs_campaign::ruleset::HiredFighter::Flown => {
                    mercs_sim::hired_fighter::HiredFighter::Flown
                }
            },
            leader_selector: match resolved.rules.leader_selector {
                mercs_campaign::ruleset::LeaderSelector::WorldSlot => {
                    mercs_sim::leader_selector::LeaderSelector::WorldSlot
                }
                mercs_campaign::ruleset::LeaderSelector::PlayersGroup => {
                    mercs_sim::leader_selector::LeaderSelector::PlayersGroup
                }
                mercs_campaign::ruleset::LeaderSelector::EveryGroup => {
                    mercs_sim::leader_selector::LeaderSelector::EveryGroup
                }
            },
            hired_conduct: match resolved.rules.hired_conduct {
                mercs_campaign::ruleset::HiredConduct::Escort => {
                    mercs_sim::hired_fighter::HiredConduct::Escort
                }
                mercs_campaign::ruleset::HiredConduct::Defends => {
                    mercs_sim::hired_fighter::HiredConduct::Defends
                }
                mercs_campaign::ruleset::HiredConduct::Direct => {
                    mercs_sim::hired_fighter::HiredConduct::Direct
                }
                mercs_campaign::ruleset::HiredConduct::Evades => {
                    mercs_sim::hired_fighter::HiredConduct::Evades
                }
            },
            hired_model: match resolved.rules.hired_model {
                mercs_campaign::ruleset::HiredModel::Stuka => {
                    mercs_sim::hired_fighter::HiredModel::Stuka
                }
                mercs_campaign::ruleset::HiredModel::Own => {
                    mercs_sim::hired_fighter::HiredModel::Own
                }
            },
            craft_arrivals: match resolved.rules.craft_arrivals {
                mercs_campaign::ruleset::CraftArrivals::Awaited => {
                    mercs_sim::craft_arrivals::CraftArrivals::Awaited
                }
                mercs_campaign::ruleset::CraftArrivals::Granted => {
                    mercs_sim::craft_arrivals::CraftArrivals::Granted
                }
            },
            engine_loss: match resolved.rules.engine_loss {
                mercs_campaign::ruleset::EngineLoss::Hovers => {
                    mercs_sim::engine_loss::EngineLoss::Hovers
                }
                mercs_campaign::ruleset::EngineLoss::Crashes => {
                    mercs_sim::engine_loss::EngineLoss::Crashes
                }
            },
            arena_starts: match resolved.rules.arena_starts {
                mercs_campaign::ruleset::ArenaStarts::Titanium => {
                    mercs_sim::arena_starts::ArenaStarts::Titanium
                }
                mercs_campaign::ruleset::ArenaStarts::Dos => {
                    mercs_sim::arena_starts::ArenaStarts::Dos
                }
            },
            clan_jenner: match resolved.rules.clan_jenner {
                mercs_campaign::ruleset::ClanJenner::InnerSphere => {
                    mercs_sim::clan_jenner::ClanJenner::InnerSphere
                }
                mercs_campaign::ruleset::ClanJenner::Iic => mercs_sim::clan_jenner::ClanJenner::Iic,
            },
            scene_formations: match resolved.rules.scene_formations {
                mercs_campaign::ruleset::SceneFormations::Authored => {
                    mercs_sim::scene_formations::SceneFormations::Authored
                }
                mercs_campaign::ruleset::SceneFormations::Standard => {
                    mercs_sim::scene_formations::SceneFormations::Standard
                }
            },
            way_out: match resolved.rules.way_out {
                mercs_campaign::ruleset::WayOut::Presses => mercs_sim::way_out::WayOut::Presses,
                mercs_campaign::ruleset::WayOut::BacksOff => mercs_sim::way_out::WayOut::BacksOff,
            },
            wake_together: match resolved.rules.wake_together {
                mercs_campaign::ruleset::WakeTogether::Alone => {
                    mercs_sim::wake_together::WakeTogether::Alone
                }
                mercs_campaign::ruleset::WakeTogether::Together => {
                    mercs_sim::wake_together::WakeTogether::Together
                }
            },
            quick_start: match resolved.rules.quick_start {
                mercs_campaign::ruleset::QuickStart::Cold => {
                    mercs_sim::quick_start::QuickStart::Cold
                }
                mercs_campaign::ruleset::QuickStart::Quick => {
                    mercs_sim::quick_start::QuickStart::Quick
                }
            },
            range_falloff: match resolved.rules.range_falloff {
                mercs_campaign::ruleset::RangeFalloff::Whole => {
                    mercs_sim::range_falloff::RangeFalloff::Whole
                }
                mercs_campaign::ruleset::RangeFalloff::Falls => {
                    mercs_sim::range_falloff::RangeFalloff::Falls
                }
            },
            long_fire: match resolved.rules.long_fire {
                mercs_campaign::ruleset::LongFire::Listed => mercs_sim::long_fire::LongFire::Listed,
                mercs_campaign::ruleset::LongFire::Long => mercs_sim::long_fire::LongFire::Long,
            },
            trap_markers: match resolved.rules.trap_markers {
                mercs_campaign::ruleset::TrapMarkers::Windows => {
                    mercs_sim::trap_markers::TrapMarkers::Windows
                }
                mercs_campaign::ruleset::TrapMarkers::Dos => {
                    mercs_sim::trap_markers::TrapMarkers::Dos
                }
                mercs_campaign::ruleset::TrapMarkers::DosFull => {
                    mercs_sim::trap_markers::TrapMarkers::DosFull
                }
            },
            target_aim: match resolved.rules.target_aim {
                mercs_campaign::ruleset::TargetAim::Legs => mercs_sim::target_aim::TargetAim::Legs,
                mercs_campaign::ruleset::TargetAim::Torso => {
                    mercs_sim::target_aim::TargetAim::Torso
                }
            },
            ai_backoff: match resolved.rules.ai_backoff {
                mercs_campaign::ruleset::AiBackoff::Forward => {
                    mercs_sim::ai_backoff::AiBackoff::Forward
                }
                mercs_campaign::ruleset::AiBackoff::Reverse => {
                    mercs_sim::ai_backoff::AiBackoff::Reverse
                }
                mercs_campaign::ruleset::AiBackoff::Cycle => {
                    mercs_sim::ai_backoff::AiBackoff::Cycle
                }
            },
            ai_standoff: match resolved.rules.ai_standoff {
                mercs_campaign::ruleset::AiStandoff::Flat => {
                    mercs_sim::ai_standoff::AiStandoff::Flat
                }
                mercs_campaign::ruleset::AiStandoff::Record => {
                    mercs_sim::ai_standoff::AiStandoff::Record
                }
            },
            craft_routes: match resolved.rules.craft_routes {
                mercs_campaign::ruleset::CraftRoutes::Straight => {
                    mercs_sim::craft_routes::CraftRoutes::Straight
                }
                mercs_campaign::ruleset::CraftRoutes::Routed => {
                    mercs_sim::craft_routes::CraftRoutes::Routed
                }
            },
            group_keys: match resolved.rules.group_keys {
                mercs_campaign::ruleset::GroupKeys::Walk => mercs_sim::group_keys::GroupKeys::Walk,
                mercs_campaign::ruleset::GroupKeys::Sweep => {
                    mercs_sim::group_keys::GroupKeys::Sweep
                }
                mercs_campaign::ruleset::GroupKeys::Cursor => {
                    mercs_sim::group_keys::GroupKeys::Cursor
                }
                mercs_campaign::ruleset::GroupKeys::Toggle => {
                    mercs_sim::group_keys::GroupKeys::Toggle
                }
                mercs_campaign::ruleset::GroupKeys::Groups => {
                    mercs_sim::group_keys::GroupKeys::Groups
                }
                mercs_campaign::ruleset::GroupKeys::Together => {
                    mercs_sim::group_keys::GroupKeys::Together
                }
                mercs_campaign::ruleset::GroupKeys::Shared => {
                    mercs_sim::group_keys::GroupKeys::Shared
                }
            },
            presentation: resolved.presentation,
        }
    }
}

/// **Whether a flight's presentation is Classic's**, the remade Mechs, the
/// GPU world's fan, the point lights' law, the effect cards and the mission
/// music aside: those
/// make a Classic flight Custom without changing its look's era (as the
/// standard run's Classic columns are, whose recordings predate the fan, the
/// law and the music and take the default column's), and the dressing stays
/// out of every Classic look.
///
/// **The three corrections Classic took on 2026-10-14 are set aside too**
/// (wave 5, stage 2, K6): the texture filter, the damage shade and the effect
/// depth. Classic's column of before them, and a Classic flight with any of
/// their controls (`MERCS_TEXTURE_FILTER=nearest`, `MERCS_DAMAGE_SHADE` or
/// `MERCS_EFFECT_DEPTH=classic`), is still Classic's look. It is also what
/// keeps the archive's images, the original sky and the original's fog under
/// Classic (`hardware::image_look::classic_images`), which the nearest filter
/// alone kept before.
#[must_use]
pub fn classic_look(presentation: &mercs_campaign::ruleset::Presentation) -> bool {
    use mercs_campaign::ruleset::Presentation;
    Presentation {
        texture_filter: Presentation::CLASSIC.texture_filter,
        damage_shade: Presentation::CLASSIC.damage_shade,
        effect_depth: Presentation::CLASSIC.effect_depth,
        // Round nine's correction (ADR 0039): the card faces the eye in both
        // columns, and a Classic flight with the fixed card
        // (`MERCS_DEATH_CARD=classic`, a career saved before) is still
        // Classic's look.
        death_card: Presentation::CLASSIC.death_card,
        mech_models: Presentation::CLASSIC.mech_models,
        world_fan: Presentation::CLASSIC.world_fan,
        light_law: Presentation::CLASSIC.light_law,
        effect_cards: Presentation::CLASSIC.effect_cards,
        sky: Presentation::CLASSIC.sky,
        falls: Presentation::CLASSIC.falls,
        // B12: where the thermal view's filter falls is not the look's era.
        thermal: Presentation::CLASSIC.thermal,
        // RULE 83: how the legs are posed is not the look's era either.
        mech_gait: Presentation::CLASSIC.mech_gait,
        soundtrack: Presentation::CLASSIC.soundtrack,
        music_loop: Presentation::CLASSIC.music_loop,
        ..*presentation
    } == Presentation::CLASSIC
}
