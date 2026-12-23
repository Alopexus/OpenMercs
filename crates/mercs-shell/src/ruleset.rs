//! [ADR 0019](../../../docs/decisions/0019-the-ruleset-switch.md), built:
//! the preset is resolved in one place, and the environment variables are
//! the overrides beneath it. The client reads its environment with the
//! parsers it already has and fills an [`Overrides`]; [`resolve`] lays them
//! over the preset the career chose. Touching any individual setting moves
//! the preset to Custom, which [`Ruleset::preset`] computes rather than
//! stores, so the page can never say *Enhanced* over settings that are not.

use mercs_campaign::ruleset::MissileAim;
use mercs_campaign::ruleset::{
    AiAim, AiLineOfFire, ArmourFacing, CornerMarks, DamageShade, DeathCard, EffectCards,
    EffectDepth, Fades, FlyerContact, GroundRelief, HudStyle, HullAlignment, LegLoss, LightLaw,
    MechModels, MissileLock, MissileSight, MusicLoop, NukeMarkers, Presentation, Preset,
    ReticleLock, Rules, Ruleset, SkyStyle, SoundPan, Soundtrack, TextureFilter, ViewPitch,
    WeaponFire, WorldFan, WreckClearance, WreckParts,
};

/// The environment's word on each setting, `None` where it is silent.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Overrides {
    pub durability_scale: Option<f32>,
    pub difficulty: Option<mercs_campaign::ruleset::Difficulty>,
    pub leg_loss: Option<LegLoss>,
    pub armour_facing: Option<ArmourFacing>,
    pub weapon_fire: Option<WeaponFire>,
    pub ai_aim: Option<AiAim>,
    pub ai_line_of_fire: Option<AiLineOfFire>,
    pub wreck_clearance: Option<WreckClearance>,
    pub flyer_contact: Option<FlyerContact>,
    pub reticle_lock: Option<ReticleLock>,
    pub missile_lock: Option<MissileLock>,
    pub sound_pan: Option<SoundPan>,
    pub ground_relief: Option<GroundRelief>,
    pub ground_relief_strength: Option<f32>,
    pub hull_alignment: Option<HullAlignment>,
    pub missile_sight: Option<MissileSight>,
    pub nuke_markers: Option<NukeMarkers>,
    pub wreck_parts: Option<WreckParts>,
    pub missile_aim: Option<MissileAim>,
    pub empty_sections: Option<mercs_campaign::ruleset::EmptySections>,
    pub disable_on_leg: Option<mercs_campaign::ruleset::DisableOnLeg>,
    pub relief_ai: Option<mercs_campaign::ruleset::ReliefAi>,
    pub pair_frame: Option<mercs_campaign::ruleset::PairFrame>,
    pub flyer_class: Option<mercs_campaign::ruleset::FlyerClass>,
    pub head_throw: Option<mercs_campaign::ruleset::HeadThrow>,
    pub structure_footing: Option<mercs_campaign::ruleset::StructureFooting>,
    pub flyer_wrecks: Option<mercs_campaign::ruleset::FlyerWrecks>,
    pub walk_off: Option<mercs_campaign::ruleset::WalkOff>,
    pub buz1_mesa: Option<mercs_campaign::ruleset::Buz1Mesa>,
    pub splash_centre: Option<mercs_campaign::ruleset::SplashCentre>,
    pub wreck_burn: Option<mercs_campaign::ruleset::WreckBurn>,
    pub ai_probe: Option<mercs_campaign::ruleset::AiProbe>,
    pub path_repairs: Option<mercs_campaign::ruleset::PathRepairs>,
    pub splash_sphere: Option<mercs_campaign::ruleset::SplashSphere>,
    pub actor_gravity: Option<mercs_campaign::ruleset::ActorGravity>,
    pub spa2_repairs: Option<mercs_campaign::ruleset::Spa2Repairs>,
    pub spawn_drop: Option<mercs_campaign::ruleset::SpawnDrop>,
    pub manoeuvre_gate: Option<mercs_campaign::ruleset::ManoeuvreGate>,
    pub ai_steering: Option<mercs_campaign::ruleset::AiSteering>,
    pub objective_repairs: Option<mercs_campaign::ruleset::ObjectiveRepairs>,
    pub spawn_placement: Option<mercs_campaign::ruleset::SpawnPlacement>,
    pub obstacle_side: Option<mercs_campaign::ruleset::ObstacleSide>,
    pub world_collision: Option<mercs_campaign::ruleset::WorldCollision>,
    pub ai_hold: Option<mercs_campaign::ruleset::AiHold>,
    pub ai_reach: Option<mercs_campaign::ruleset::AiReach>,
    pub splash_heat: Option<mercs_campaign::ruleset::SplashHeat>,
    pub spawn_clear: Option<mercs_campaign::ruleset::SpawnClear>,
    pub unbound_targets: Option<mercs_campaign::ruleset::UnboundTargets>,
    pub jump_landing: Option<mercs_campaign::ruleset::JumpLanding>,
    pub craft_climb: Option<mercs_campaign::ruleset::CraftClimb>,
    pub craft_patrol: Option<mercs_campaign::ruleset::CraftPatrol>,
    pub craft_course: Option<mercs_campaign::ruleset::CraftCourse>,
    pub formation_frame: Option<mercs_campaign::ruleset::FormationFrame>,
    pub flamer_heat_cap: Option<mercs_campaign::ruleset::FlamerHeatCap>,
    pub tank_drive: Option<mercs_campaign::ruleset::TankDrive>,
    pub tank_armour: Option<mercs_campaign::ruleset::TankArmour>,
    pub held_wake: Option<mercs_campaign::ruleset::HeldWake>,
    pub craft_defence: Option<mercs_campaign::ruleset::CraftDefence>,
    pub dependency_repairs: Option<mercs_campaign::ruleset::DependencyRepairs>,
    pub spa3_pace: Option<mercs_campaign::ruleset::Spa3Pace>,
    pub craft_trail: Option<mercs_campaign::ruleset::CraftTrail>,
    pub player_attack: Option<mercs_campaign::ruleset::PlayerAttack>,
    pub lbt_flee: Option<mercs_campaign::ruleset::LbtFlee>,
    pub debris_gravity: Option<mercs_campaign::ruleset::DebrisGravity>,
    pub entry_flags: Option<mercs_campaign::ruleset::EntryFlags>,
    pub debris_roof: Option<mercs_campaign::ruleset::DebrisRoof>,
    pub weapon_pace: Option<mercs_campaign::ruleset::WeaponPace>,
    pub roof_tiers: Option<mercs_campaign::ruleset::RoofTiers>,
    pub walkoff_push: Option<mercs_campaign::ruleset::WalkOffPush>,
    pub missile_let_go: Option<mercs_campaign::ruleset::MissileLetGo>,
    pub torso_draw: Option<mercs_campaign::ruleset::TorsoDraw>,
    pub thrown_muzzles: Option<mercs_campaign::ruleset::ThrownMuzzles>,
    pub missing_muzzles: Option<mercs_campaign::ruleset::MissingMuzzles>,
    pub mek_join: Option<mercs_campaign::ruleset::MekJoin>,
    pub slope_pull: Option<mercs_campaign::ruleset::SlopePull>,
    pub missile_lead: Option<mercs_campaign::ruleset::MissileLead>,
    pub splash_crowd: Option<mercs_campaign::ruleset::SplashCrowd>,
    pub turned_boxes: Option<mercs_campaign::ruleset::TurnedBoxes>,
    pub shot_ground: Option<mercs_campaign::ruleset::ShotGround>,
    pub actor_ground: Option<mercs_campaign::ruleset::ActorGround>,
    pub chassis_roots: Option<mercs_campaign::ruleset::ChassisRoots>,
    pub state_entry: Option<mercs_campaign::ruleset::StateEntry>,
    pub sheet_floats: Option<mercs_campaign::ruleset::SheetFloats>,
    pub path_clearance: Option<mercs_campaign::ruleset::PathClearance>,
    pub actor_rest: Option<mercs_campaign::ruleset::ActorRest>,
    pub missile_agility: Option<mercs_campaign::ruleset::MissileAgility>,
    pub anti_missile: Option<mercs_campaign::ruleset::AntiMissile>,
    pub slender_boxes: Option<mercs_campaign::ruleset::SlenderBoxes>,
    pub path_ground: Option<mercs_campaign::ruleset::PathGround>,
    pub lead_rise: Option<mercs_campaign::ruleset::LeadRise>,
    pub path_keep_off: Option<mercs_campaign::ruleset::PathKeepOff>,
    pub stripped_wreck: Option<mercs_campaign::ruleset::StrippedWreck>,
    pub ai_lead: Option<mercs_campaign::ruleset::AiLead>,
    pub ai_group_fire: Option<mercs_campaign::ruleset::AiGroupFire>,
    pub sealed_boxes: Option<mercs_campaign::ruleset::SealedBoxes>,
    pub landing: Option<mercs_campaign::ruleset::Landing>,
    pub sealed_floor: Option<mercs_campaign::ruleset::SealedFloor>,
    pub open_boxes: Option<mercs_campaign::ruleset::OpenBoxes>,
    pub ai_backoff: Option<mercs_campaign::ruleset::AiBackoff>,
    pub ai_standoff: Option<mercs_campaign::ruleset::AiStandoff>,
    pub craft_routes: Option<mercs_campaign::ruleset::CraftRoutes>,
    pub group_keys: Option<mercs_campaign::ruleset::GroupKeys>,
    pub open_floor: Option<mercs_campaign::ruleset::OpenFloor>,
    pub open_probe: Option<mercs_campaign::ruleset::OpenProbe>,
    pub bot_react: Option<mercs_campaign::ruleset::BotReact>,
    pub machine_gun_rounds: Option<mercs_campaign::ruleset::MachineGunRounds>,
    pub hover_strafe: Option<mercs_campaign::ruleset::HoverStrafe>,
    pub craft_spacing: Option<mercs_campaign::ruleset::CraftSpacing>,
    pub trap_markers: Option<mercs_campaign::ruleset::TrapMarkers>,
    pub masc: Option<mercs_campaign::ruleset::Masc>,
    pub hired_fighter: Option<mercs_campaign::ruleset::HiredFighter>,
    pub hired_conduct: Option<mercs_campaign::ruleset::HiredConduct>,
    pub hired_model: Option<mercs_campaign::ruleset::HiredModel>,
    pub leader_selector: Option<mercs_campaign::ruleset::LeaderSelector>,
    pub craft_arrivals: Option<mercs_campaign::ruleset::CraftArrivals>,
    pub engine_loss: Option<mercs_campaign::ruleset::EngineLoss>,
    pub arena_starts: Option<mercs_campaign::ruleset::ArenaStarts>,
    pub clan_jenner: Option<mercs_campaign::ruleset::ClanJenner>,
    pub scene_formations: Option<mercs_campaign::ruleset::SceneFormations>,
    pub way_out: Option<mercs_campaign::ruleset::WayOut>,
    pub wake_together: Option<mercs_campaign::ruleset::WakeTogether>,
    pub quick_start: Option<mercs_campaign::ruleset::QuickStart>,
    pub range_falloff: Option<mercs_campaign::ruleset::RangeFalloff>,
    pub long_fire: Option<mercs_campaign::ruleset::LongFire>,
    pub texture_filter: Option<TextureFilter>,
    pub fades: Option<Fades>,
    pub eight_bit_look: Option<bool>,
    pub damage_shade: Option<DamageShade>,
    pub effect_depth: Option<EffectDepth>,
    pub death_card: Option<DeathCard>,
    pub corner_marks: Option<CornerMarks>,
    pub mech_models: Option<MechModels>,
    pub mech_gait: Option<mercs_campaign::ruleset::MechGait>,
    pub view_pitch: Option<ViewPitch>,
    pub hud: Option<HudStyle>,
    pub world_fan: Option<WorldFan>,
    pub light_law: Option<LightLaw>,
    pub effect_cards: Option<EffectCards>,
    pub sky: Option<SkyStyle>,
    pub falls: Option<mercs_campaign::ruleset::Falls>,
    pub rotor: Option<mercs_campaign::ruleset::Rotor>,
    /// B12: where the thermal view's filter falls.
    pub thermal: Option<mercs_campaign::ruleset::Thermal>,
    pub soundtrack: Option<Soundtrack>,
    pub music_loop: Option<MusicLoop>,
}

// **`LEVERS` was here and is deleted (2026-09-12).** It was a `[(&str, &str);
// 11]` of environment-variable name against setting name, documented as being
// "for the options page to name what overrode it", and it had exactly one
// reference in the repository: its own definition. Three reasons it went
// rather than got wired:
//
// - the page that would use it is `View::Options` in
//   `mercs_client::campaign`, and what it needs is a *per-field* mapping —
//   which variable filled *this* `Overrides` field — not a bare array whose
//   only link to the fields was that its rows happened to be in the same
//   order, with nothing enforcing that;
// - the variable names themselves already live one place: `overrides_from_env`
//   in `mercs_client::campaign`, which is the only thing that reads the
//   environment. A second copy in another crate is a copy that drifts, and it
//   had already grown an oddity — two rows named `MERCS_CONVERGENCE`, because
//   one variable moves two settings;
// - the page's own line already says the true thing generically ("The
//   environment's MERCS_ levers override these for a flight and mark it
//   Custom").
//
// If the page should name the individual levers, build the mapping beside
// `overrides_from_env` where the names are read, so a drift is impossible. The
// deleted table is in git at `0756469`, `crates/mercs-shell/src/ruleset.rs:32`.

impl Overrides {
    /// Whether the environment said anything at all.
    #[must_use]
    pub fn any(&self) -> bool {
        self.durability_scale.is_some()
            || self.difficulty.is_some()
            || self.leg_loss.is_some()
            || self.armour_facing.is_some()
            || self.weapon_fire.is_some()
            || self.ai_aim.is_some()
            || self.ai_line_of_fire.is_some()
            || self.wreck_clearance.is_some()
            || self.flyer_contact.is_some()
            || self.reticle_lock.is_some()
            || self.missile_lock.is_some()
            || self.sound_pan.is_some()
            || self.ground_relief.is_some()
            || self.ground_relief_strength.is_some()
            || self.hull_alignment.is_some()
            || self.missile_sight.is_some()
            || self.nuke_markers.is_some()
            || self.wreck_parts.is_some()
            || self.missile_aim.is_some()
            || self.empty_sections.is_some()
            || self.disable_on_leg.is_some()
            || self.relief_ai.is_some()
            || self.pair_frame.is_some()
            || self.flyer_class.is_some()
            || self.head_throw.is_some()
            || self.structure_footing.is_some()
            || self.flyer_wrecks.is_some()
            || self.walk_off.is_some()
            || self.buz1_mesa.is_some()
            || self.splash_centre.is_some()
            || self.wreck_burn.is_some()
            || self.ai_probe.is_some()
            || self.path_repairs.is_some()
            || self.splash_sphere.is_some()
            || self.actor_gravity.is_some()
            || self.spa2_repairs.is_some()
            || self.spawn_drop.is_some()
            || self.manoeuvre_gate.is_some()
            || self.ai_steering.is_some()
            || self.objective_repairs.is_some()
            || self.spawn_placement.is_some()
            || self.obstacle_side.is_some()
            || self.world_collision.is_some()
            || self.ai_hold.is_some()
            || self.ai_reach.is_some()
            || self.splash_heat.is_some()
            || self.spawn_clear.is_some()
            || self.unbound_targets.is_some()
            || self.jump_landing.is_some()
            || self.craft_climb.is_some()
            || self.craft_patrol.is_some()
            || self.craft_course.is_some()
            || self.formation_frame.is_some()
            || self.flamer_heat_cap.is_some()
            || self.tank_drive.is_some()
            || self.tank_armour.is_some()
            || self.held_wake.is_some()
            || self.craft_defence.is_some()
            || self.dependency_repairs.is_some()
            || self.spa3_pace.is_some()
            || self.craft_trail.is_some()
            || self.player_attack.is_some()
            || self.lbt_flee.is_some()
            || self.debris_gravity.is_some()
            || self.entry_flags.is_some()
            || self.debris_roof.is_some()
            || self.weapon_pace.is_some()
            || self.roof_tiers.is_some()
            || self.walkoff_push.is_some()
            || self.missile_let_go.is_some()
            || self.torso_draw.is_some()
            || self.thrown_muzzles.is_some()
            || self.missing_muzzles.is_some()
            || self.mek_join.is_some()
            || self.slope_pull.is_some()
            || self.missile_lead.is_some()
            || self.splash_crowd.is_some()
            || self.turned_boxes.is_some()
            || self.shot_ground.is_some()
            || self.actor_ground.is_some()
            || self.chassis_roots.is_some()
            || self.state_entry.is_some()
            || self.sheet_floats.is_some()
            || self.path_clearance.is_some()
            || self.actor_rest.is_some()
            || self.missile_agility.is_some()
            || self.anti_missile.is_some()
            || self.slender_boxes.is_some()
            || self.path_ground.is_some()
            || self.lead_rise.is_some()
            || self.path_keep_off.is_some()
            || self.stripped_wreck.is_some()
            || self.ai_lead.is_some()
            || self.ai_group_fire.is_some()
            || self.sealed_boxes.is_some()
            || self.landing.is_some()
            || self.sealed_floor.is_some()
            || self.open_boxes.is_some()
            || self.ai_backoff.is_some()
            || self.ai_standoff.is_some()
            || self.craft_routes.is_some()
            || self.group_keys.is_some()
            || self.open_floor.is_some()
            || self.open_probe.is_some()
            || self.bot_react.is_some()
            || self.machine_gun_rounds.is_some()
            || self.hover_strafe.is_some()
            || self.craft_spacing.is_some()
            || self.trap_markers.is_some()
            || self.masc.is_some()
            || self.hired_fighter.is_some()
            || self.hired_conduct.is_some()
            || self.hired_model.is_some()
            || self.leader_selector.is_some()
            || self.craft_arrivals.is_some()
            || self.engine_loss.is_some()
            || self.arena_starts.is_some()
            || self.clan_jenner.is_some()
            || self.scene_formations.is_some()
            || self.way_out.is_some()
            || self.wake_together.is_some()
            || self.quick_start.is_some()
            || self.range_falloff.is_some()
            || self.long_fire.is_some()
            || self.texture_filter.is_some()
            || self.fades.is_some()
            || self.eight_bit_look.is_some()
            || self.damage_shade.is_some()
            || self.effect_depth.is_some()
            || self.death_card.is_some()
            || self.corner_marks.is_some()
            || self.mech_models.is_some()
            || self.mech_gait.is_some()
            || self.view_pitch.is_some()
            || self.hud.is_some()
            || self.world_fan.is_some()
            || self.light_law.is_some()
            || self.effect_cards.is_some()
            || self.sky.is_some()
            || self.falls.is_some()
            || self.rotor.is_some()
            || self.thermal.is_some()
            || self.soundtrack.is_some()
            || self.music_loop.is_some()
    }
}

/// The ruleset a mission flies under: the career's, with the environment
/// laid over it. The career records what it chose; what the environment
/// changed is the flight's business, which is what makes a headless run
/// and a bisect possible.
#[must_use]
pub fn resolve(base: Ruleset, overrides: &Overrides) -> Ruleset {
    let mut rules = base.rules;
    if let Some(v) = overrides.durability_scale {
        rules.durability_scale = v;
    }
    if let Some(v) = overrides.difficulty {
        rules.difficulty = v;
    }
    if let Some(v) = overrides.leg_loss {
        rules.leg_loss = v;
    }
    if let Some(v) = overrides.armour_facing {
        rules.armour_facing = v;
    }
    if let Some(v) = overrides.weapon_fire {
        rules.weapon_fire = v;
    }
    if let Some(v) = overrides.ai_aim {
        rules.ai_aim = v;
    }
    if let Some(v) = overrides.ai_line_of_fire {
        rules.ai_line_of_fire = v;
    }
    if let Some(v) = overrides.wreck_clearance {
        rules.wreck_clearance = v;
    }
    if let Some(v) = overrides.flyer_contact {
        rules.flyer_contact = v;
    }
    if let Some(v) = overrides.reticle_lock {
        rules.reticle_lock = v;
    }
    if let Some(v) = overrides.missile_lock {
        rules.missile_lock = v;
    }
    if let Some(v) = overrides.sound_pan {
        rules.sound_pan = v;
    }
    if let Some(v) = overrides.ground_relief {
        rules.ground_relief = v;
    }
    if let Some(v) = overrides.ground_relief_strength {
        rules.ground_relief_strength = v;
    }
    if let Some(v) = overrides.missile_sight {
        rules.missile_sight = v;
    }
    if let Some(v) = overrides.hull_alignment {
        rules.hull_alignment = v;
    }
    if let Some(v) = overrides.nuke_markers {
        rules.nuke_markers = v;
    }
    if let Some(v) = overrides.wreck_parts {
        rules.wreck_parts = v;
    }
    if let Some(v) = overrides.missile_aim {
        rules.missile_aim = v;
    }
    if let Some(v) = overrides.empty_sections {
        rules.empty_sections = v;
    }
    if let Some(v) = overrides.relief_ai {
        rules.relief_ai = v;
    }
    if let Some(v) = overrides.pair_frame {
        rules.pair_frame = v;
    }
    if let Some(v) = overrides.flyer_class {
        rules.flyer_class = v;
    }
    if let Some(v) = overrides.head_throw {
        rules.head_throw = v;
    }
    if let Some(v) = overrides.structure_footing {
        rules.structure_footing = v;
    }
    if let Some(v) = overrides.flyer_wrecks {
        rules.flyer_wrecks = v;
    }
    if let Some(v) = overrides.walk_off {
        rules.walk_off = v;
    }
    if let Some(v) = overrides.buz1_mesa {
        rules.buz1_mesa = v;
    }
    if let Some(v) = overrides.splash_centre {
        rules.splash_centre = v;
    }
    if let Some(v) = overrides.wreck_burn {
        rules.wreck_burn = v;
    }
    if let Some(v) = overrides.ai_probe {
        rules.ai_probe = v;
    }
    if let Some(v) = overrides.path_repairs {
        rules.path_repairs = v;
    }
    if let Some(v) = overrides.splash_sphere {
        rules.splash_sphere = v;
    }
    if let Some(v) = overrides.actor_gravity {
        rules.actor_gravity = v;
    }
    if let Some(v) = overrides.spa2_repairs {
        rules.spa2_repairs = v;
    }
    if let Some(v) = overrides.spawn_drop {
        rules.spawn_drop = v;
    }
    if let Some(v) = overrides.manoeuvre_gate {
        rules.manoeuvre_gate = v;
    }
    if let Some(v) = overrides.ai_steering {
        rules.ai_steering = v;
    }
    if let Some(v) = overrides.objective_repairs {
        rules.objective_repairs = v;
    }
    if let Some(v) = overrides.spawn_placement {
        rules.spawn_placement = v;
    }
    if let Some(v) = overrides.obstacle_side {
        rules.obstacle_side = v;
    }
    if let Some(v) = overrides.world_collision {
        rules.world_collision = v;
    }
    if let Some(v) = overrides.ai_hold {
        rules.ai_hold = v;
    }
    if let Some(v) = overrides.ai_reach {
        rules.ai_reach = v;
    }
    if let Some(v) = overrides.splash_heat {
        rules.splash_heat = v;
    }
    if let Some(v) = overrides.spawn_clear {
        rules.spawn_clear = v;
    }
    if let Some(v) = overrides.unbound_targets {
        rules.unbound_targets = v;
    }
    if let Some(v) = overrides.jump_landing {
        rules.jump_landing = v;
    }
    if let Some(v) = overrides.craft_climb {
        rules.craft_climb = v;
    }
    if let Some(v) = overrides.craft_patrol {
        rules.craft_patrol = v;
    }
    if let Some(v) = overrides.craft_course {
        rules.craft_course = v;
    }
    if let Some(v) = overrides.formation_frame {
        rules.formation_frame = v;
    }
    if let Some(v) = overrides.flamer_heat_cap {
        rules.flamer_heat_cap = v;
    }
    if let Some(v) = overrides.tank_drive {
        rules.tank_drive = v;
    }
    if let Some(v) = overrides.tank_armour {
        rules.tank_armour = v;
    }
    if let Some(v) = overrides.held_wake {
        rules.held_wake = v;
    }
    if let Some(v) = overrides.craft_defence {
        rules.craft_defence = v;
    }
    if let Some(v) = overrides.dependency_repairs {
        rules.dependency_repairs = v;
    }
    if let Some(v) = overrides.spa3_pace {
        rules.spa3_pace = v;
    }
    if let Some(v) = overrides.craft_trail {
        rules.craft_trail = v;
    }
    if let Some(v) = overrides.player_attack {
        rules.player_attack = v;
    }
    if let Some(v) = overrides.lbt_flee {
        rules.lbt_flee = v;
    }
    if let Some(v) = overrides.debris_gravity {
        rules.debris_gravity = v;
    }
    if let Some(v) = overrides.entry_flags {
        rules.entry_flags = v;
    }
    if let Some(v) = overrides.debris_roof {
        rules.debris_roof = v;
    }
    if let Some(v) = overrides.weapon_pace {
        rules.weapon_pace = v;
    }
    if let Some(v) = overrides.roof_tiers {
        rules.roof_tiers = v;
    }
    if let Some(v) = overrides.walkoff_push {
        rules.walkoff_push = v;
    }
    if let Some(v) = overrides.missile_let_go {
        rules.missile_let_go = v;
    }
    if let Some(v) = overrides.torso_draw {
        rules.torso_draw = v;
    }
    if let Some(v) = overrides.thrown_muzzles {
        rules.thrown_muzzles = v;
    }
    if let Some(v) = overrides.missing_muzzles {
        rules.missing_muzzles = v;
    }
    if let Some(v) = overrides.mek_join {
        rules.mek_join = v;
    }
    if let Some(v) = overrides.slope_pull {
        rules.slope_pull = v;
    }
    if let Some(v) = overrides.missile_lead {
        rules.missile_lead = v;
    }
    if let Some(v) = overrides.splash_crowd {
        rules.splash_crowd = v;
    }
    if let Some(v) = overrides.turned_boxes {
        rules.turned_boxes = v;
    }
    if let Some(v) = overrides.shot_ground {
        rules.shot_ground = v;
    }
    if let Some(v) = overrides.actor_ground {
        rules.actor_ground = v;
    }
    if let Some(v) = overrides.chassis_roots {
        rules.chassis_roots = v;
    }
    if let Some(v) = overrides.state_entry {
        rules.state_entry = v;
    }
    if let Some(v) = overrides.sheet_floats {
        rules.sheet_floats = v;
    }
    if let Some(v) = overrides.path_clearance {
        rules.path_clearance = v;
    }
    if let Some(v) = overrides.actor_rest {
        rules.actor_rest = v;
    }
    if let Some(v) = overrides.missile_agility {
        rules.missile_agility = v;
    }
    if let Some(v) = overrides.anti_missile {
        rules.anti_missile = v;
    }
    if let Some(v) = overrides.slender_boxes {
        rules.slender_boxes = v;
    }
    if let Some(v) = overrides.path_ground {
        rules.path_ground = v;
    }
    if let Some(v) = overrides.lead_rise {
        rules.lead_rise = v;
    }
    if let Some(v) = overrides.path_keep_off {
        rules.path_keep_off = v;
    }
    if let Some(v) = overrides.stripped_wreck {
        rules.stripped_wreck = v;
    }
    if let Some(v) = overrides.ai_lead {
        rules.ai_lead = v;
    }
    if let Some(v) = overrides.ai_group_fire {
        rules.ai_group_fire = v;
    }
    if let Some(v) = overrides.sealed_boxes {
        rules.sealed_boxes = v;
    }
    if let Some(v) = overrides.landing {
        rules.landing = v;
    }
    if let Some(v) = overrides.sealed_floor {
        rules.sealed_floor = v;
    }
    if let Some(v) = overrides.open_boxes {
        rules.open_boxes = v;
    }
    if let Some(v) = overrides.ai_backoff {
        rules.ai_backoff = v;
    }
    if let Some(v) = overrides.ai_standoff {
        rules.ai_standoff = v;
    }
    if let Some(v) = overrides.craft_routes {
        rules.craft_routes = v;
    }
    if let Some(v) = overrides.group_keys {
        rules.group_keys = v;
    }
    if let Some(v) = overrides.open_floor {
        rules.open_floor = v;
    }
    if let Some(v) = overrides.open_probe {
        rules.open_probe = v;
    }
    if let Some(v) = overrides.bot_react {
        rules.bot_react = v;
    }
    if let Some(v) = overrides.machine_gun_rounds {
        rules.machine_gun_rounds = v;
    }
    if let Some(v) = overrides.hover_strafe {
        rules.hover_strafe = v;
    }
    if let Some(v) = overrides.craft_spacing {
        rules.craft_spacing = v;
    }
    if let Some(v) = overrides.trap_markers {
        rules.trap_markers = v;
    }
    if let Some(v) = overrides.masc {
        rules.masc = v;
    }
    if let Some(v) = overrides.hired_fighter {
        rules.hired_fighter = v;
    }
    if let Some(v) = overrides.hired_conduct {
        rules.hired_conduct = v;
    }
    if let Some(v) = overrides.hired_model {
        rules.hired_model = v;
    }
    if let Some(v) = overrides.leader_selector {
        rules.leader_selector = v;
    }
    if let Some(v) = overrides.craft_arrivals {
        rules.craft_arrivals = v;
    }
    if let Some(v) = overrides.engine_loss {
        rules.engine_loss = v;
    }
    if let Some(v) = overrides.arena_starts {
        rules.arena_starts = v;
    }
    if let Some(v) = overrides.clan_jenner {
        rules.clan_jenner = v;
    }
    if let Some(v) = overrides.scene_formations {
        rules.scene_formations = v;
    }
    if let Some(v) = overrides.way_out {
        rules.way_out = v;
    }
    if let Some(v) = overrides.wake_together {
        rules.wake_together = v;
    }
    if let Some(v) = overrides.quick_start {
        rules.quick_start = v;
    }
    if let Some(v) = overrides.range_falloff {
        rules.range_falloff = v;
    }
    if let Some(v) = overrides.long_fire {
        rules.long_fire = v;
    }
    // A newly requested triple on the short cadence must finish before
    // the next unit. Leave stored custom 138 combinations alone on replay.
    if (overrides.machine_gun_rounds.is_some() || overrides.weapon_pace.is_some())
        && rules.machine_gun_rounds == mercs_campaign::ruleset::MachineGunRounds::Three
        && matches!(
            rules.weapon_pace,
            mercs_campaign::ruleset::WeaponPace::Recovered
                | mercs_campaign::ruleset::WeaponPace::Retimed
        )
    {
        rules.machine_gun_rounds = mercs_campaign::ruleset::MachineGunRounds::Cycle;
    }
    if let Some(v) = overrides.disable_on_leg {
        rules.disable_on_leg = v;
    }
    let mut presentation = base.presentation;
    if let Some(v) = overrides.texture_filter {
        presentation.texture_filter = v;
    }
    if let Some(v) = overrides.fades {
        presentation.fades = v;
    }
    if let Some(v) = overrides.eight_bit_look {
        presentation.eight_bit_look = v;
    }
    if let Some(v) = overrides.damage_shade {
        presentation.damage_shade = v;
    }
    if let Some(v) = overrides.effect_depth {
        presentation.effect_depth = v;
    }
    if let Some(v) = overrides.corner_marks {
        presentation.corner_marks = v;
    }
    if let Some(v) = overrides.mech_models {
        presentation.mech_models = v;
    }
    if let Some(v) = overrides.mech_gait {
        presentation.mech_gait = v;
    }
    if let Some(v) = overrides.view_pitch {
        presentation.view_pitch = v;
    }
    if let Some(v) = overrides.hud {
        presentation.hud = v;
    }
    if let Some(v) = overrides.world_fan {
        presentation.world_fan = v;
    }
    if let Some(v) = overrides.light_law {
        presentation.light_law = v;
    }
    if let Some(v) = overrides.effect_cards {
        presentation.effect_cards = v;
    }
    if let Some(v) = overrides.sky {
        presentation.sky = v;
    }
    if let Some(v) = overrides.falls {
        presentation.falls = v;
    }
    if let Some(v) = overrides.rotor {
        presentation.rotor = v;
    }
    if let Some(v) = overrides.thermal {
        presentation.thermal = v;
    }
    if let Some(v) = overrides.soundtrack {
        presentation.soundtrack = v;
    }
    if let Some(v) = overrides.music_loop {
        presentation.music_loop = v;
    }
    if let Some(v) = overrides.death_card {
        presentation.death_card = v;
    }
    Ruleset {
        rules,
        presentation,
    }
}

/// The rules for a preset; Custom keeps what is there. **Every preset
/// keeps the difficulty** (D6): it is not part of a preset's identity
/// (`Rules::preset`), so choosing Classic or Enhanced, or starting a career
/// under either, keeps the level the page shows.
#[must_use]
pub fn rules_for(preset: Preset, current: Rules) -> Rules {
    let column = match preset {
        Preset::Classic => Rules::CLASSIC,
        Preset::Enhanced => Rules::ENHANCED,
        Preset::Custom => return current,
    };
    Rules {
        difficulty: current.difficulty,
        ..column
    }
}

/// The presentation for a preset; Custom keeps what is there.
#[must_use]
pub fn presentation_for(preset: Preset, current: Presentation) -> Presentation {
    match preset {
        Preset::Classic => Presentation::CLASSIC,
        Preset::Enhanced => Presentation::ENHANCED,
        Preset::Custom => current,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// **Choosing a preset keeps the difficulty** (D6), and the preset the
    /// page shows is the one chosen; Custom keeps everything.
    #[test]
    fn a_preset_keeps_the_difficulty() {
        use mercs_campaign::ruleset::Difficulty;
        let current = Rules {
            difficulty: Difficulty::Hard,
            ..Rules::ENHANCED
        };
        for preset in [Preset::Classic, Preset::Enhanced] {
            let rules = rules_for(preset, current);
            assert_eq!(rules.difficulty, Difficulty::Hard);
            assert_eq!(rules.preset(), preset);
        }
        assert_eq!(rules_for(Preset::Custom, current), current);
        let overrides = Overrides {
            difficulty: Some(Difficulty::Easy),
            ..Overrides::default()
        };
        assert!(overrides.any());
        assert_eq!(
            resolve(Ruleset::CLASSIC, &overrides).rules.difficulty,
            Difficulty::Easy
        );
    }

    #[test]
    fn nothing_overridden_is_the_career_s_ruleset() {
        let base = Ruleset::CLASSIC;
        assert_eq!(resolve(base, &Overrides::default()), base);
        assert!(!Overrides::default().any());
    }

    /// One environment variable moves one setting and the preset the page
    /// would show becomes Custom, since the preset is computed.
    #[test]
    fn one_override_moves_one_setting_and_the_preset_to_custom() {
        let overrides = Overrides {
            leg_loss: Some(Rules::CLASSIC.leg_loss),
            ..Overrides::default()
        };
        let resolved = resolve(Ruleset::ENHANCED, &overrides);
        assert_eq!(resolved.rules.leg_loss, Rules::CLASSIC.leg_loss);
        assert_eq!(resolved.rules.weapon_fire, Rules::ENHANCED.weapon_fire);
        assert_eq!(resolved.rules.preset(), Preset::Custom);
        assert_eq!(resolved.presentation, Presentation::ENHANCED);
    }

    #[test]
    fn a_preset_sets_every_setting_below_it_and_custom_keeps_them() {
        assert_eq!(rules_for(Preset::Classic, Rules::ENHANCED), Rules::CLASSIC);
        assert_eq!(rules_for(Preset::Custom, Rules::ENHANCED), Rules::ENHANCED);
        assert_eq!(
            presentation_for(Preset::Enhanced, Presentation::CLASSIC),
            Presentation::ENHANCED
        );
    }
}
