//! **Restart this mission as Classic or Enhanced** (wave 5's X1, the
//! owner's Q28 of stage 4, step (a) of the preset switch): a row on the
//! mission menu, asked once, that ends the attempt being flown and starts
//! the same mission again from its start under the other preset.
//!
//! [ADR 0031](../../../docs/decisions/0031-the-mission-menu.md)'s *Restart
//! as the other preset* section. **The rules stay fixed per flight** (the
//! owner, 2026-10-18: "Agreed, the rules are fixed per flight"): nothing
//! switches in the air. The flight that was flying ends, its recording
//! closes, and a new flight with its own [`Ruleset`] is built from the same
//! scene, contract, lance and loadouts it launched with.
//!
//! - **Which side a flight is on** ([`side_of`]): the column its ruleset
//!   reads on more of the settings where Classic's and Enhanced's columns
//!   differ, rules and presentation together; a tie is Enhanced's, the
//!   default. A launcher flight was Custom by its levers (a flat floor at
//!   strength 20 and, before round eleven, Enhanced's columns the Classic
//!   block missed; the remade Mechs before B13 made them Enhanced's column)
//!   and still read plainly as one side; the Classic block is Classic's
//!   whole column since round eleven.
//! - **What the restarted flight flies** ([`restart_ruleset`]): the other
//!   column, with every setting of the launch that departs from the launch
//!   preset's own column kept. A lever the launch set (the owner's review
//!   tool) is kept unless it only restates the launch preset's column where
//!   the other column differs, which would contradict the preset asked for.
//!   So `MERCS_SKY=remade` or `MERCS_DURABILITY=3` survive a restart, and
//!   the launcher's Classic block does not survive a restart as Enhanced.
//!   The remade Mechs are Enhanced's column since B13 (`RULE` version 51),
//!   so a restart as Enhanced draws them; **a restart as Classic flies the
//!   archive's Mechs and cockpit** whatever the launch drew (B12, the
//!   owner's note 4 of stage 7). Always computed from the launch's ruleset, never
//!   from the flight before: restarting back to the launch preset flies
//!   exactly what the launch flew.
//! - **The levers' direct readers follow** ([`levers_resolved`]): the sky,
//!   the falls, the world's fan and the lights' law read their levers over
//!   the flight's presentation (so a replay takes today's); a restarted
//!   flight's ruleset already holds every lever it keeps, so they read the
//!   flight's.
//! - **The weapon groups go on** (2026-12-23): a restart launches the
//!   player's Mech in the groups the attempt before left it in, and the
//!   mission's return keeps them.
//! - **Pay and score follow the launch** (the owner: "the preset that the
//!   mission launched with should drive that ruling"): the launch's ruleset
//!   rides through every restart into the mission's return
//!   (`MissionReturn::launched_under`). No formula reads a preset today.
//! - **The desktop shows "please wait, switching..."** while the mission
//!   loads; **the headset fades to black, loads and fades back in**, through
//!   the comfort layer's black (`vr_comfort`).

use crate::vr_comfort::Comfort;
use mercs_campaign::ruleset::{GroundRelief, Presentation, Rules, Ruleset};

/// The two presets a flight can be restarted under.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Classic,
    Enhanced,
}

impl Side {
    #[must_use]
    pub fn other(self) -> Self {
        match self {
            Self::Classic => Self::Enhanced,
            Self::Enhanced => Self::Classic,
        }
    }

    /// The preset's column of both groups.
    #[must_use]
    pub fn column(self) -> Ruleset {
        match self {
            Self::Classic => Ruleset::CLASSIC,
            Self::Enhanced => Ruleset::ENHANCED,
        }
    }

    #[must_use]
    pub fn word(self) -> &'static str {
        match self {
            Self::Classic => "Classic",
            Self::Enhanced => "Enhanced",
        }
    }
}

/// How many of the settings where the two columns differ read Classic's,
/// and how many Enhanced's. The relief's strength counts only while the
/// relief is on: a flat floor's strength is never seen.
///
/// **Every field is named** (destructured without `..`): a setting added to
/// `Rules` or `Presentation` fails to compile here until it is counted.
fn votes(ruleset: &Ruleset) -> (u32, u32) {
    let classic = Ruleset::CLASSIC;
    let enhanced = Ruleset::ENHANCED;
    let mut tally = (0, 0);
    let mut vote = |is_classic: bool, is_enhanced: bool| {
        if is_classic && !is_enhanced {
            tally.0 += 1;
        } else if is_enhanced && !is_classic {
            tally.1 += 1;
        }
    };
    let Rules {
        durability_scale,
        difficulty,
        leg_loss,
        armour_facing,
        weapon_fire,
        ai_aim,
        ai_line_of_fire,
        wreck_clearance,
        flyer_contact,
        reticle_lock,
        missile_lock,
        sound_pan,
        ground_relief,
        ground_relief_strength,
        hull_alignment,
        missile_sight,
        nuke_markers,
        narc_beacon,
        wreck_parts,
        missile_aim,
        empty_sections,
        disable_on_leg,
        relief_ai,
        pair_frame,
        flyer_class,
        head_throw,
        structure_footing,
        flyer_wrecks,
        walk_off,
        buz1_mesa,
        splash_centre,
        wreck_burn,
        ai_probe,
        path_repairs,
        splash_sphere,
        actor_gravity,
        spa2_repairs,
        spawn_drop,
        manoeuvre_gate,
        ai_steering,
        objective_repairs,
        spawn_placement,
        obstacle_side,
        world_collision,
        ai_hold,
        ai_reach,
        splash_heat,
        spawn_clear,
        unbound_targets,
        jump_landing,
        craft_climb,
        craft_patrol,
        craft_course,
        formation_frame,
        flamer_heat_cap,
        tank_drive,
        tank_armour,
        held_wake,
        craft_defence,
        dependency_repairs,
        spa3_pace,
        craft_trail,
        player_attack,
        lbt_flee,
        debris_gravity,
        entry_flags,
        debris_roof,
        weapon_pace,
        roof_tiers,
        jump_lift,
        walkoff_push,
        missile_let_go,
        torso_draw,
        thrown_muzzles,
        missing_muzzles,
        mek_join,
        slope_pull,
        missile_lead,
        splash_crowd,
        turned_boxes,
        shot_ground,
        actor_ground,
        chassis_roots,
        state_entry,
        sheet_floats,
        path_clearance,
        actor_rest,
        missile_agility,
        anti_missile,
        slender_boxes,
        path_ground,
        lead_rise,
        path_keep_off,
        stripped_wreck,
        ai_lead,
        ai_group_fire,
        sealed_boxes,
        landing,
        sealed_floor,
        open_boxes,
        ai_backoff,
        ai_standoff,
        craft_routes,
        group_keys,
        open_floor,
        open_probe,
        bot_react,
        machine_gun_rounds,
        target_aim,
        hover_strafe,
        craft_spacing,
        trap_markers,
        masc,
        hired_fighter,
        hired_conduct,
        hired_model,
        leader_selector,
        craft_arrivals,
        engine_loss,
        arena_starts,
        clan_jenner,
        scene_formations,
        way_out,
        wake_together,
        quick_start,
        range_falloff,
        long_fire,
        // Not part of a preset (RULE 84): only a net game sets it.
        cosmetic_draws: _,
    } = ruleset.rules;
    macro_rules! rules {
        ($($field:ident),* $(,)?) => {
            $(vote(
                $field == classic.rules.$field,
                $field == enhanced.rules.$field,
            );)*
        };
    }
    rules!(
        durability_scale,
        difficulty,
        leg_loss,
        armour_facing,
        weapon_fire,
        ai_aim,
        ai_line_of_fire,
        wreck_clearance,
        flyer_contact,
        reticle_lock,
        missile_lock,
        sound_pan,
        ground_relief,
        hull_alignment,
        missile_sight,
        nuke_markers,
        narc_beacon,
        wreck_parts,
        missile_aim,
        empty_sections,
        disable_on_leg,
        relief_ai,
        pair_frame,
        flyer_class,
        head_throw,
        structure_footing,
        flyer_wrecks,
        walk_off,
        buz1_mesa,
        splash_centre,
        wreck_burn,
        ai_probe,
        path_repairs,
        splash_sphere,
        actor_gravity,
        spa2_repairs,
        spawn_drop,
        manoeuvre_gate,
        ai_steering,
        objective_repairs,
        spawn_placement,
        obstacle_side,
        world_collision,
        ai_hold,
        ai_reach,
        splash_heat,
        spawn_clear,
        unbound_targets,
        jump_landing,
        craft_climb,
        craft_patrol,
        craft_course,
        formation_frame,
        flamer_heat_cap,
        tank_drive,
        tank_armour,
        held_wake,
        craft_defence,
        dependency_repairs,
        spa3_pace,
        craft_trail,
        player_attack,
        lbt_flee,
        debris_gravity,
        entry_flags,
        debris_roof,
        weapon_pace,
        roof_tiers,
        jump_lift,
        walkoff_push,
        missile_let_go,
        torso_draw,
        thrown_muzzles,
        missing_muzzles,
        mek_join,
        slope_pull,
        missile_lead,
        splash_crowd,
        turned_boxes,
        shot_ground,
        actor_ground,
        chassis_roots,
        state_entry,
        sheet_floats,
        path_clearance,
        actor_rest,
        missile_agility,
        anti_missile,
        slender_boxes,
        path_ground,
        lead_rise,
        path_keep_off,
        stripped_wreck,
        ai_lead,
        ai_group_fire,
        sealed_boxes,
        landing,
        sealed_floor,
        open_boxes,
        ai_backoff,
        ai_standoff,
        craft_routes,
        group_keys,
        open_floor,
        open_probe,
        bot_react,
        machine_gun_rounds,
        target_aim,
        hover_strafe,
        craft_spacing,
        trap_markers,
        masc,
        hired_fighter,
        hired_conduct,
        hired_model,
        leader_selector,
        craft_arrivals,
        engine_loss,
        arena_starts,
        clan_jenner,
        scene_formations,
        way_out,
        wake_together,
        quick_start,
        range_falloff,
        long_fire,
    );
    if ground_relief == GroundRelief::Detailed {
        rules!(ground_relief_strength);
    }
    let Presentation {
        texture_filter,
        fades,
        eight_bit_look,
        damage_shade,
        effect_depth,
        death_card,
        corner_marks,
        mech_models,
        view_pitch,
        hud,
        world_fan,
        light_law,
        effect_cards,
        sky,
        falls,
        rotor,
        thermal,
        soundtrack,
        music_loop,
        mech_gait,
    } = ruleset.presentation;
    macro_rules! presentation {
        ($($field:ident),* $(,)?) => {
            $(vote(
                $field == classic.presentation.$field,
                $field == enhanced.presentation.$field,
            );)*
        };
    }
    presentation!(
        texture_filter,
        fades,
        eight_bit_look,
        damage_shade,
        effect_depth,
        death_card,
        corner_marks,
        mech_models,
        view_pitch,
        hud,
        world_fan,
        light_law,
        effect_cards,
        sky,
        falls,
        rotor,
        thermal,
        soundtrack,
        music_loop,
        mech_gait,
    );
    tally
}

/// **The side a flight's resolved ruleset is on**: the column it reads on
/// more of the settings where the two differ; Enhanced's on a tie, as the
/// default preset.
#[must_use]
pub fn side_of(ruleset: &Ruleset) -> Side {
    let (classic, enhanced) = votes(ruleset);
    if classic > enhanced {
        Side::Classic
    } else {
        Side::Enhanced
    }
}

/// **The ruleset a restart under `target` flies**: `launched` itself when
/// `target` is the launch's own side; otherwise `target`'s column, with
/// every setting of the launch that departs from its own side's column
/// kept. Per setting: the launch's value, unless it is the launch side's
/// column and `target`'s column differs there, which takes `target`'s.
///
/// **But a restart as Classic flies the archive's Mechs** (B12, the
/// owner's note 4 of stage 7: "the classic mech models should also be used
/// in classic mode, not the new enhanced mechs"), and with them the
/// archive's cockpit: the remade Mechs a launch on Enhanced's side drew (the
/// launcher's `MERCS_MECHS=remade`, a career's *Mech models*) are not kept.
/// Both columns read the archive's when B12 wrote it, so the rule above
/// would have kept them. Since B13 (`RULE` version 51) Enhanced's column is
/// the remade and the rule above gives the same answer; the explicit rule
/// stays, so a restart as Classic flies the archive's whatever the columns
/// say.
///
/// **Every field is written** (a struct literal without `..`): a setting
/// added to `Rules` or `Presentation` fails to compile here until it is
/// given its line.
#[must_use]
pub fn restart_ruleset(launched: Ruleset, launched_side: Side, target: Side) -> Ruleset {
    if target == launched_side {
        return launched;
    }
    let from = launched_side.column();
    let to = target.column();
    macro_rules! pick {
        ($group:ident . $field:ident) => {
            if launched.$group.$field == from.$group.$field
                && from.$group.$field != to.$group.$field
            {
                to.$group.$field
            } else {
                launched.$group.$field
            }
        };
    }
    Ruleset {
        rules: Rules {
            durability_scale: pick!(rules.durability_scale),
            difficulty: pick!(rules.difficulty),
            leg_loss: pick!(rules.leg_loss),
            armour_facing: pick!(rules.armour_facing),
            weapon_fire: pick!(rules.weapon_fire),
            ai_aim: pick!(rules.ai_aim),
            ai_line_of_fire: pick!(rules.ai_line_of_fire),
            wreck_clearance: pick!(rules.wreck_clearance),
            flyer_contact: pick!(rules.flyer_contact),
            reticle_lock: pick!(rules.reticle_lock),
            missile_lock: pick!(rules.missile_lock),
            sound_pan: pick!(rules.sound_pan),
            ground_relief: pick!(rules.ground_relief),
            ground_relief_strength: pick!(rules.ground_relief_strength),
            hull_alignment: pick!(rules.hull_alignment),
            missile_sight: pick!(rules.missile_sight),
            nuke_markers: pick!(rules.nuke_markers),
            narc_beacon: pick!(rules.narc_beacon),
            wreck_parts: pick!(rules.wreck_parts),
            missile_aim: pick!(rules.missile_aim),
            empty_sections: pick!(rules.empty_sections),
            disable_on_leg: pick!(rules.disable_on_leg),
            relief_ai: pick!(rules.relief_ai),
            pair_frame: pick!(rules.pair_frame),
            flyer_class: pick!(rules.flyer_class),
            head_throw: pick!(rules.head_throw),
            structure_footing: pick!(rules.structure_footing),
            flyer_wrecks: pick!(rules.flyer_wrecks),
            walk_off: pick!(rules.walk_off),
            buz1_mesa: pick!(rules.buz1_mesa),
            splash_centre: pick!(rules.splash_centre),
            wreck_burn: pick!(rules.wreck_burn),
            ai_probe: pick!(rules.ai_probe),
            path_repairs: pick!(rules.path_repairs),
            splash_sphere: pick!(rules.splash_sphere),
            actor_gravity: pick!(rules.actor_gravity),
            spa2_repairs: pick!(rules.spa2_repairs),
            spawn_drop: pick!(rules.spawn_drop),
            manoeuvre_gate: pick!(rules.manoeuvre_gate),
            ai_steering: pick!(rules.ai_steering),
            objective_repairs: pick!(rules.objective_repairs),
            spawn_placement: pick!(rules.spawn_placement),
            obstacle_side: pick!(rules.obstacle_side),
            world_collision: pick!(rules.world_collision),
            ai_hold: pick!(rules.ai_hold),
            ai_reach: pick!(rules.ai_reach),
            splash_heat: pick!(rules.splash_heat),
            spawn_clear: pick!(rules.spawn_clear),
            unbound_targets: pick!(rules.unbound_targets),
            jump_landing: pick!(rules.jump_landing),
            craft_climb: pick!(rules.craft_climb),
            craft_patrol: pick!(rules.craft_patrol),
            craft_course: pick!(rules.craft_course),
            formation_frame: pick!(rules.formation_frame),
            flamer_heat_cap: pick!(rules.flamer_heat_cap),
            tank_drive: pick!(rules.tank_drive),
            tank_armour: pick!(rules.tank_armour),
            held_wake: pick!(rules.held_wake),
            craft_defence: pick!(rules.craft_defence),
            dependency_repairs: pick!(rules.dependency_repairs),
            spa3_pace: pick!(rules.spa3_pace),
            craft_trail: pick!(rules.craft_trail),
            player_attack: pick!(rules.player_attack),
            lbt_flee: pick!(rules.lbt_flee),
            debris_gravity: pick!(rules.debris_gravity),
            entry_flags: pick!(rules.entry_flags),
            debris_roof: pick!(rules.debris_roof),
            weapon_pace: pick!(rules.weapon_pace),
            roof_tiers: pick!(rules.roof_tiers),
            cosmetic_draws: pick!(rules.cosmetic_draws),
            jump_lift: pick!(rules.jump_lift),
            walkoff_push: pick!(rules.walkoff_push),
            missile_let_go: pick!(rules.missile_let_go),
            torso_draw: pick!(rules.torso_draw),
            thrown_muzzles: pick!(rules.thrown_muzzles),
            missing_muzzles: pick!(rules.missing_muzzles),
            mek_join: pick!(rules.mek_join),
            slope_pull: pick!(rules.slope_pull),
            missile_lead: pick!(rules.missile_lead),
            splash_crowd: pick!(rules.splash_crowd),
            turned_boxes: pick!(rules.turned_boxes),
            shot_ground: pick!(rules.shot_ground),
            actor_ground: pick!(rules.actor_ground),
            chassis_roots: pick!(rules.chassis_roots),
            state_entry: pick!(rules.state_entry),
            sheet_floats: pick!(rules.sheet_floats),
            path_clearance: pick!(rules.path_clearance),
            actor_rest: pick!(rules.actor_rest),
            missile_agility: pick!(rules.missile_agility),
            anti_missile: pick!(rules.anti_missile),
            slender_boxes: pick!(rules.slender_boxes),
            path_ground: pick!(rules.path_ground),
            lead_rise: pick!(rules.lead_rise),
            path_keep_off: pick!(rules.path_keep_off),
            stripped_wreck: pick!(rules.stripped_wreck),
            ai_lead: pick!(rules.ai_lead),
            ai_group_fire: pick!(rules.ai_group_fire),
            sealed_boxes: pick!(rules.sealed_boxes),
            landing: pick!(rules.landing),
            sealed_floor: pick!(rules.sealed_floor),
            open_boxes: pick!(rules.open_boxes),
            ai_backoff: pick!(rules.ai_backoff),
            ai_standoff: pick!(rules.ai_standoff),
            craft_routes: pick!(rules.craft_routes),
            group_keys: pick!(rules.group_keys),
            open_floor: pick!(rules.open_floor),
            open_probe: pick!(rules.open_probe),
            bot_react: pick!(rules.bot_react),
            machine_gun_rounds: pick!(rules.machine_gun_rounds),
            target_aim: pick!(rules.target_aim),
            hover_strafe: pick!(rules.hover_strafe),
            craft_spacing: pick!(rules.craft_spacing),
            trap_markers: pick!(rules.trap_markers),
            masc: pick!(rules.masc),
            hired_fighter: pick!(rules.hired_fighter),
            hired_conduct: pick!(rules.hired_conduct),
            hired_model: pick!(rules.hired_model),
            leader_selector: pick!(rules.leader_selector),
            craft_arrivals: pick!(rules.craft_arrivals),
            engine_loss: pick!(rules.engine_loss),
            arena_starts: pick!(rules.arena_starts),
            clan_jenner: pick!(rules.clan_jenner),
            scene_formations: pick!(rules.scene_formations),
            way_out: pick!(rules.way_out),
            wake_together: pick!(rules.wake_together),
            quick_start: pick!(rules.quick_start),
            range_falloff: pick!(rules.range_falloff),
            long_fire: pick!(rules.long_fire),
        },
        presentation: Presentation {
            texture_filter: pick!(presentation.texture_filter),
            fades: pick!(presentation.fades),
            eight_bit_look: pick!(presentation.eight_bit_look),
            damage_shade: pick!(presentation.damage_shade),
            effect_depth: pick!(presentation.effect_depth),
            death_card: pick!(presentation.death_card),
            corner_marks: pick!(presentation.corner_marks),
            mech_models: if target == Side::Classic {
                Presentation::CLASSIC.mech_models
            } else {
                pick!(presentation.mech_models)
            },
            view_pitch: pick!(presentation.view_pitch),
            hud: pick!(presentation.hud),
            world_fan: pick!(presentation.world_fan),
            light_law: pick!(presentation.light_law),
            effect_cards: pick!(presentation.effect_cards),
            sky: pick!(presentation.sky),
            falls: pick!(presentation.falls),
            rotor: pick!(presentation.rotor),
            thermal: pick!(presentation.thermal),
            soundtrack: pick!(presentation.soundtrack),
            music_loop: pick!(presentation.music_loop),
            mech_gait: pick!(presentation.mech_gait),
        },
    }
}

crate::flight_switch::flight_switch! {
    /// **The flight's ruleset already holds the levers it keeps** (a
    /// restarted flight): the readers that lay a lever over the flight's
    /// presentation (`sky_remade::chosen`, `falls::chosen`,
    /// `resident_world::fan`, `hardware::world::light_falloff`,
    /// `remake::enabled` since B12, `thermal_glass::chosen`) read the
    /// flight's instead. A flight's switch (`flight_switch`): each test
    /// thread's own under test.
    static LEVERS_RESOLVED: bool = false;
}

/// Whether the flying flight's ruleset already holds its levers.
#[must_use]
pub fn levers_resolved() -> bool {
    LEVERS_RESOLVED.get()
}

/// Set by a restart's build, cleared when its caller's flights end.
pub fn set_levers_resolved(resolved: bool) {
    LEVERS_RESOLVED.set(resolved);
    crate::hardware::world::set_lever_resolved(resolved);
    // B12: `MERCS_MECHS`, which `remake::enabled` reads over the career.
    crate::remake::set_lever_resolved(resolved);
}

/// A lever's value as the flight takes it: the environment's, unless the
/// flight's ruleset already holds it ([`levers_resolved`]).
#[must_use]
pub fn lever(name: &str) -> Option<String> {
    if levers_resolved() {
        None
    } else {
        std::env::var(name).ok()
    }
}

/// The headset's fade to black once the switch is confirmed, in seconds.
pub const FADE_OUT_SECONDS: f32 = 0.5;
/// Its fade back in on the restarted flight, in seconds, from its second
/// frame (the first uploads the world and is not owed, N05).
pub const FADE_IN_SECONDS: f32 = 0.75;
/// How many desktop frames show "please wait, switching..." before the
/// flight ends: one to draw it, one more so it is on the glass.
pub const INDICATOR_FRAMES: u32 = 2;

/// `MERCS_PRESET_RESTART=<frame>[,<frames>]`, **a test hook, not a
/// setting**: at that frame of a launched flight the switch to the other
/// preset is taken as if confirmed on the menu, and a restarted flight
/// closes the client after `<frames>` frames (the evidence's frame
/// sequences).
pub const HOOK_LEVER: &str = "MERCS_PRESET_RESTART";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Hook {
    at: u64,
    close_after: Option<u64>,
}

fn hook_of(value: Option<&str>) -> Option<Hook> {
    let mut parts = value?.split(',').map(|p| p.trim().parse::<u64>().ok());
    let at = parts.next()??;
    let close_after = parts.next().flatten();
    Some(Hook { at, close_after })
}

/// The switch once confirmed: shown for a few frames, then the flight ends.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Switching {
    target: Side,
    frames: u32,
    seconds: f32,
}

/// **A flight's preset, carried through restarts**: the launch's ruleset
/// and side (what pay and score follow), the side this flight flies, and
/// the switch while it is under way.
pub struct Restart {
    /// The caller rebuilds the mission when the flight ends asking to, so
    /// the menu may offer the row. Off unless the caller loops (the shell's
    /// two paths and the command line's flight).
    pub offered: bool,
    launched: Ruleset,
    launched_side: Side,
    side: Side,
    restarts: u32,
    switching: Option<Switching>,
    requested: Option<Side>,
    /// The headset's black, 0 to 1.
    fade: f32,
    fading_in: bool,
    comfort: Comfort,
    hook: Option<Hook>,
}

impl Restart {
    /// A flight as launched, under the ruleset its launch resolved.
    #[must_use]
    pub fn launched(ruleset: Ruleset) -> Self {
        let side = side_of(&ruleset);
        Self {
            offered: false,
            launched: ruleset,
            launched_side: side,
            side,
            restarts: 0,
            switching: None,
            requested: None,
            fade: 0.0,
            fading_in: false,
            comfort: Comfort::default(),
            hook: hook_of(std::env::var(HOOK_LEVER).ok().as_deref()),
        }
    }

    /// The flight that a restart under `target` builds next: the same
    /// launch, on `target`'s side, fading in.
    #[must_use]
    pub fn next(&self, target: Side) -> Self {
        Self {
            offered: self.offered,
            launched: self.launched,
            launched_side: self.launched_side,
            side: target,
            restarts: self.restarts + 1,
            switching: None,
            requested: None,
            fade: 1.0,
            fading_in: true,
            comfort: Comfort::default(),
            hook: self.hook,
        }
    }

    /// The ruleset the launch resolved, which every restart carries.
    #[must_use]
    pub fn launched_under(&self) -> Ruleset {
        self.launched
    }

    #[must_use]
    pub fn launched_side(&self) -> Side {
        self.launched_side
    }

    #[must_use]
    pub fn side(&self) -> Side {
        self.side
    }

    #[must_use]
    pub fn restarts(&self) -> u32 {
        self.restarts
    }

    /// The ruleset a restart under `target` flies.
    #[must_use]
    pub fn ruleset_for(&self, target: Side) -> Ruleset {
        restart_ruleset(self.launched, self.launched_side, target)
    }

    /// The side the flight ended asking to be restarted under.
    #[must_use]
    pub fn requested(&self) -> Option<Side> {
        self.requested
    }

    /// The name of the window's frame shots (`MERCS_WINDOW_SHOT`): a
    /// restarted flight's are told from the launch's.
    #[must_use]
    pub fn shot_name(&self) -> String {
        if self.restarts == 0 {
            "window".to_owned()
        } else {
            format!("window-restart{}", self.restarts)
        }
    }

    /// **The headset's black over both eyes**, while the switch fades out
    /// or the restarted flight fades in; nothing otherwise.
    pub fn draw_fade(
        &mut self,
        hardware: &mut crate::hardware::Hardware,
        eyes: &[crate::views::View],
    ) -> Result<(), String> {
        if self.fade <= 0.0 {
            return Ok(());
        }
        self.comfort.fade = self.fade.min(1.0);
        self.comfort.vignette = 0.0;
        self.comfort.draw(hardware, eyes)
    }

    /// **A frame of the switch was drawn**: `seconds` of it, in a headset
    /// or on the desktop. Returns the side to restart under once the
    /// indicator has been shown, or the headset is black.
    fn step_switch(&mut self, seconds: f32, headset: bool) -> Option<Side> {
        let switching = self.switching.as_mut()?;
        let was_black = self.fade >= 1.0;
        switching.frames += 1;
        switching.seconds += seconds;
        let target = switching.target;
        let done = if headset {
            self.fade = (switching.seconds / FADE_OUT_SECONDS).min(1.0);
            // A frame wholly black has been drawn.
            was_black
        } else {
            switching.frames >= INDICATOR_FRAMES
        };
        if done && self.requested.is_none() {
            self.requested = Some(target);
            return Some(target);
        }
        None
    }

    /// **A frame of the restarted flight was drawn**: its fade back in
    /// runs from the second.
    fn step_fade_in(&mut self, seconds: f32, frames_drawn: u64) {
        if !self.fading_in || frames_drawn < 2 {
            return;
        }
        self.fade = (self.fade - seconds / FADE_IN_SECONDS).max(0.0);
        if self.fade <= 0.0 {
            self.fading_in = false;
        }
    }
}

impl crate::App {
    /// **The row's side**: the other preset, where this flight's caller
    /// rebuilds and the mission is still being flown live (not over, not a
    /// replay or a scene).
    pub(crate) fn restart_offer(&self) -> Option<Side> {
        (self.restart.offered
            && self.restart.switching.is_none()
            && !self.client.runtime.mission_over()
            && self.client.flight_playback.is_none()
            && self.client.scene.is_none())
        .then(|| self.restart.side().other())
    }

    /// **The switch, confirmed**: the menu shows "please wait,
    /// switching..." (a headset fades to black over it) and the flight
    /// ends after it; its caller builds the mission again under `target`.
    pub(crate) fn begin_switch(&mut self, target: Side) {
        if self.restart.switching.is_some() {
            return;
        }
        println!(
            "preset: restarting the mission as {} (launched under {}, flying {}); this attempt ends unrecorded",
            target.word(),
            self.restart.launched_side().word(),
            self.restart.side().word()
        );
        self.restart.switching = Some(Switching {
            target,
            frames: 0,
            seconds: 0.0,
        });
        self.menu_repaint = true;
    }

    /// **After every frame**: the test hook's moments, the switch's
    /// progress (the flight ends once it has been shown), and a restarted
    /// flight's fade back in.
    pub(crate) fn after_restart_frame(&mut self) {
        let seconds = self.client.frame_seconds.get();
        let headset = self.vr.eye_frame().is_some();
        if let Some(hook) = self.restart.hook {
            if self.restart.restarts() == 0
                && self.frames_drawn == hook.at
                && let Some(target) = self.restart_offer()
            {
                println!(
                    "preset: {HOOK_LEVER} takes the switch to {} at frame {}",
                    target.word(),
                    hook.at
                );
                if !self.menu.is_open() {
                    self.open_menu();
                }
                self.menu.show_switching(target);
                self.begin_switch(target);
                // Its first frame is the next one, as a confirm on the menu
                // is taken before the frame that draws it.
                return;
            }
            if self.restart.restarts() > 0 && hook.close_after == Some(self.frames_drawn) {
                println!(
                    "preset: {HOOK_LEVER} closes the restarted flight at frame {}",
                    self.frames_drawn
                );
                self.leave_requested = true;
            }
        }
        if self.restart.switching.is_some() {
            if let Some(target) = self.restart.step_switch(seconds, headset) {
                println!(
                    "preset: the switch to {} has been shown; the flight ends for the restart",
                    target.word()
                );
                self.leave_requested = true;
            }
        } else {
            self.restart.step_fade_in(seconds, self.frames_drawn);
        }
    }
}

/// What a restart builds the mission from again: what its launch was built
/// from.
pub(crate) struct Relaunch<'a> {
    pub bytes: &'a [u8],
    pub path: &'a str,
    pub arguments: &'a [String],
    pub requested_mech: Option<String>,
    pub launch: Option<&'a mercs_campaign::career::Launch>,
}

/// A restart's new flight, and its scene's closure (the campaign reads the
/// objectives' text from it at the mission's end).
pub(crate) struct Restarted {
    pub app: crate::App,
    pub closure: Vec<(String, Vec<u8>)>,
}

/// **The launch a restart flies**: the mission's own, the player's Mech in
/// the weapon groups the attempt before left it in.
fn regrouped(
    launch: &mercs_campaign::career::Launch,
    grouping: Option<&mercs_campaign::career::WeaponGrouping>,
) -> mercs_campaign::career::Launch {
    let mut launch = launch.clone();
    if let Some(grouping) = grouping {
        launch.player.mech.regroup(grouping);
    }
    launch
}

/// **Build the mission again under `target`** for a flight that ended
/// asking to: the old flight goes first (its recording is written, its
/// devices released; nothing is settled), then the mission is built from
/// the same launch with the restart's ruleset pinned, and a new flight is
/// made in the same window, the headset's session handed on. `Err` hands
/// the window back when the mission did not assemble.
pub(crate) fn restart(
    mut old: crate::App,
    relaunch: &Relaunch<'_>,
    target: Side,
) -> Result<Restarted, Option<std::sync::Arc<winit::window::Window>>> {
    let window = crate::campaign::reusable(old.window.take());
    // The headset's session goes on through the load, black, so the
    // headset never drops to the runtime's own between the flights.
    let vr = std::mem::replace(
        &mut old.vr,
        crate::vr_frames::VrFrames::new(crate::vr_frames::Mode::Off),
    );
    let state = old.restart.next(target);
    let shell_behind = old.shell_behind;
    let renderer = old.renderer;
    let flight = old.campaign.take();
    let grouping = flight
        .as_ref()
        .and_then(|flight| crate::campaign::flown_grouping(&old.client.runtime, flight));
    drop(old);
    let ruleset = state.ruleset_for(target);
    let launch = relaunch
        .launch
        .map(|launch| regrouped(launch, grouping.as_ref()));
    println!(
        "preset: building the mission again as {}: rules {:?}, presentation {:?} (the launch's {:?}, {:?}); the launch's levers kept where they depart from {}'s column",
        target.word(),
        ruleset.rules.preset(),
        ruleset.presentation.preset(),
        state.launched.rules.preset(),
        state.launched.presentation.preset(),
        state.launched_side.word()
    );
    crate::campaign::pin_ruleset(Some(ruleset));
    set_levers_resolved(true);
    let mut sound = crate::audio::SoundHost::open(relaunch.bytes);
    sound.set_pan_law(crate::audio::PanLaw::of_rules(ruleset.rules.sound_pan));
    let built = crate::build_mission(
        relaunch.bytes,
        relaunch.path,
        relaunch.arguments,
        relaunch.requested_mech.clone(),
        launch.as_ref(),
        sound,
    );
    crate::campaign::pin_ruleset(None);
    let Some(built) = built else {
        set_levers_resolved(false);
        eprintln!(
            "preset: the mission did not assemble again as {}",
            target.word()
        );
        return Err(window);
    };
    let flight = flight.map(|flight| crate::campaign::Flight {
        career_flies: crate::campaign::career_lance_reaches(&built.closure),
        abandoned: false,
        // The shell's own answer at the launch, which a restart leaves as it
        // is: the shell settles the flight by its own ruleset.
        flies_again: flight.flies_again,
        over_since: None,
        launch: launch.unwrap_or(flight.launch),
    });
    let mut app = crate::App::new(built.client, window, flight);
    app.shell_behind = shell_behind;
    app.renderer = renderer;
    app.restart = state;
    app.vr = vr;
    Ok(Restarted {
        app,
        closure: built.closure,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use mercs_campaign::ruleset::{MechModels, Preset, SkyStyle};
    use mercs_shell::ruleset::resolve;
    use std::collections::HashMap;

    /// **A restart launches the groups the attempt before left**, on the
    /// player's Mech alone.
    #[test]
    fn a_restart_launches_in_the_groups_the_last_attempt_left() {
        use mercs_campaign::career::{GroupedWeapon, WeaponGrouping};
        let configuration = mercs_formats::mek::MekConfig {
            tonnage: 35,
            movement: 5,
            jump: 0,
            base_cooling: 10,
            weapon_count: 1,
            ammunition_count: 0,
            pieces: Vec::new(),
            weapons: vec![mercs_formats::mek::MekWeapon {
                equipment_code: 5601,
                weapon_class: 56,
                instance: 1,
                mount_metadata: 0,
            }],
            ammunition: Vec::new(),
            display_name: "jr7-d".into(),
            trailer_unknown: [0; 5],
            trailing_bytes: 0,
        };
        let slot = |identity| mercs_campaign::career::LanceSlot {
            mech: mercs_campaign::career::Mech {
                identity: Some(identity),
                chassis_key: "jen".into(),
                designation: "jen00std".into(),
                era_year: 3050,
                technology_base: 1,
                assigned_crew: None,
                pending_change: false,
                lab_committed: false,
                config: configuration.clone(),
                repair_levels: None,
                repair_config: None,
                group_fire: Default::default(),
                weapon_sets: Default::default(),
                damaged_parts: Default::default(),
            },
            person: None,
            person_name: "Pilot".into(),
            attributes: [0; 8],
            livery: None,
        };
        let launch = mercs_campaign::career::Launch {
            generated: None,
            crest: None,
            scene: "bet1scn1".into(),
            player: slot(1),
            lance: vec![slot(2)],
            aerotech: None,
            star_index: 0,
            ruleset: Ruleset::ENHANCED,
        };
        let grouping = WeaponGrouping {
            group_fire: [true, false, false, false, false],
            weapons: vec![GroupedWeapon {
                code: 5601,
                group: 1,
                set: 0b110,
            }],
        };
        let again = regrouped(&launch, Some(&grouping));
        assert_eq!(again.player.mech.weapon_set(0), 0b110);
        assert!(again.player.mech.group_fire[0]);
        assert_eq!(again.lance, launch.lance);
        assert_eq!(regrouped(&launch, None), launch);
    }

    /// The environment's overrides from named levers, without touching the
    /// process's environment.
    fn levers(pairs: &[(&str, &str)]) -> mercs_shell::ruleset::Overrides {
        let set: HashMap<String, String> = pairs
            .iter()
            .map(|(name, value)| ((*name).to_owned(), (*value).to_owned()))
            .collect();
        crate::campaign::overrides_from(|name| set.get(name).cloned())
    }

    /// The review launcher's Classic block (`Launch-WorldReview.ps1`): the
    /// presentation's and the rules' Classic columns as levers over the
    /// flight's default Enhanced career, with its base levers.
    const LAUNCHER_CLASSIC: &[(&str, &str)] = &[
        // B12: the archive's Mechs and cockpit under Classic (the owner's
        // note 4 of stage 7); `remade` only under Enhanced.
        ("MERCS_MECHS", "archive"),
        ("MERCS_TEXTURE_FILTER", "linear"),
        ("MERCS_EIGHT_BIT", "on"),
        ("MERCS_WORLD_FAN", "original"),
        ("MERCS_ENHANCED_HUD", "0"),
        ("MERCS_VIEW_PITCH", "level"),
        ("MERCS_DURABILITY", "1"),
        ("MERCS_SOUNDTRACK", "originals"),
        ("MERCS_MUSIC_LOOP", "disc"),
        ("MERCS_LIGHT_FALLOFF", "off"),
        ("MERCS_WORLD_EFFECT_CARDS", "recovered"),
        ("MERCS_SKY", "original"),
        ("MERCS_FALLS", "recovered"),
        // Round eleven: the flat floor at Classic's strength; `off` kept
        // Enhanced's 20 under it.
        ("MERCS_RELIEF", "classic"),
        // V11: the launcher's Classic block draws the 8-bit build's rotor.
        ("MERCS_ROTOR", "flipbook"),
        // B12: the original's light amplification over the whole picture.
        ("MERCS_THERMAL", "whole"),
        ("MERCS_LEG_LOSS", "classic"),
        // RULE 143: no hovercraft strafes under Classic.
        ("MERCS_HOVER_STRAFE", "classic"),
        // RULE 145: no craft gives way under Classic.
        ("MERCS_CRAFT_SPACING", "classic"),
        // RULE 148: the original's MASC under Classic.
        ("MERCS_MASC", "classic"),
        // RULE 150: a hired fighter flies under Classic, answering nobody.
        ("MERCS_HIRED_CONDUCT", "classic"),
        // RULE 152: a lost arrival is waited for under Classic.
        ("MERCS_CRAFT_ARRIVALS", "classic"),
        // RULE 153: a fighter without its engines hovers under Classic.
        ("MERCS_ENGINE_LOSS", "classic"),
        // RULE 157: an actor that gets nowhere presses on under Classic.
        ("MERCS_WAY_OUT", "classic"),
        // RULE 158: a held Mech wakes alone under Classic.
        ("MERCS_WAKE_TOGETHER", "classic"),
        // RULE 159: a Mech woken by an attack starts from cold under Classic.
        ("MERCS_QUICK_START", "classic"),
        // RULE 160: a shot does all of its damage to the end of its flight
        // under Classic.
        ("MERCS_RANGE_FALLOFF", "classic"),
        // RULE 161: an AI pilot fires inside his listed ranges alone under
        // Classic.
        ("MERCS_LONG_FIRE", "classic"),
        // No MERCS_OBJECTIVE_REPAIRS (`RULE` 144): gra5's protect is closed
        // in Classic's column too.
        ("MERCS_ARMOUR_FACING", "classic"),
        ("MERCS_CONVERGENCE", "classic"),
        ("MERCS_AI_LINE_OF_FIRE", "classic"),
        ("MERCS_AI_WRECKS", "classic"),
        ("MERCS_FLYERS", "classic"),
        ("MERCS_RETICLE", "classic"),
        ("MERCS_MISSILE_LOCK", "classic"),
        // No MERCS_AUDIO_PAN since V11: the soft pan is Classic's column too.
        ("MERCS_FADES", "classic"),
        // No MERCS_DEATH_CARD since round nine: the card faces the eye in
        // Classic's column too (ADR 0039).
        ("MERCS_CORNER_MARKS", "classic"),
        ("MERCS_DISABLE_ON_LEG", "classic"),
        ("MERCS_MISSILE_AIM", "classic"),
        ("MERCS_RELIEF_AI", "classic"),
        ("MERCS_AI_PROBE", "classic"),
        ("MERCS_AI_STEERING", "classic"),
        // Round nine: the original's walk cycle, Classic's column (`RULE`
        // 83); the block flew the default career's planted walk before.
        ("MERCS_MECH_GAIT", "classic"),
        // Round eleven: the rules columns the block left at Enhanced's, the
        // city roofs' raised tiers (solid and undrawn under Classic's look)
        // first.
        ("MERCS_ROOF_TIERS", "classic"),
        ("MERCS_WEAPON_PACE", "classic"),
        ("MERCS_WALKOFF_PUSH", "classic"),
        ("MERCS_MISSILE_LET_GO", "classic"),
        // Round twenty-two: a guided missile's pursuit (`RULE` 100).
        ("MERCS_MISSILE_LEAD", "classic"),
        // Round twenty-two: one crowd of bursts for every launcher (`RULE` 101).
        ("MERCS_SPLASH_CROWD", "classic"),
        // No MERCS_TURNED_BOXES (`RULE` 102): a standing turned box is its own
        // frame's in Classic's column too.
        // Round twenty-five: the plane under a shot with nothing in band
        // (`RULE` 104).
        ("MERCS_SHOT_GROUND", "classic"),
        // The plane under an actor with nothing in band (`RULE` 105).
        ("MERCS_ACTOR_GROUND", "classic"),
        // No MERCS_CHASSIS_ROOTS (`RULE` 106): the DropShip emplacement stands
        // on its origin in Classic's column too.
        // No MERCS_AI_ENTRY (`RULE` 107): the state entry is both builds' in
        // Classic's column too.
        // No MERCS_SHEET_FLOATS (`RULE` 108): the floating sheets are set
        // down in Classic's column too.
        // No MERCS_PATH_CLEARANCE (`RULE` 109): a flying path holds its
        // margin in Classic's column too.
        // Both builds' rest for a pinned actor and an emplacement (`RULE`
        // 110).
        ("MERCS_ACTOR_REST", "classic"),
        // Both builds' seeker (`RULE` 111).
        ("MERCS_MISSILE_AGILITY", "classic"),
        // Both builds' anti-missile system (`RULE` 112).
        ("MERCS_AMS", "classic"),
        // No MERCS_SLENDER_BOXES (`RULE` 113): a slender box is drawn in
        // Classic's column too.
        // Both builds' path for a ground vehicle (`RULE` 114).
        ("MERCS_PATH_GROUND", "classic"),
        // Both builds' lead velocity (`RULE` 115).
        ("MERCS_LEAD_RISE", "classic"),
        // No MERCS_AI_LEAD (`RULE` 118): the 8-bit build's led tilt is
        // Classic's column too from `RULE` 127 (`classic` would fly the
        // 16-bit build's, Classic's before).
        // No MERCS_SEALED_BOXES (`RULE` 120): a sealed box is drawn in
        // Classic's column too.
        // No MERCS_LANDING (`RULE` 121): a craft that lands comes to rest
        // on the ground in Classic's column too from `RULE` 128 (`classic`
        // would leave it where its task ended, Classic's before).
        // No MERCS_SEALED_BOXES=5000 (`RULE` 122): a sealed box's floor is
        // lowered in Classic's column too.
        // No MERCS_OPEN_BOXES (`RULE` 123): an open box is drawn in
        // Classic's column too.
        // No MERCS_OPEN_BOXES=2000 (`RULE` 131): an open box's floor is
        // lowered in Classic's column too.
        // No MERCS_AI_BACKOFF (`RULE` 124 and 130): an AI Mech backs away
        // once its walk cycle reaches the reverse node in Classic's column
        // too.
        // No MERCS_AI_STANDOFF (`RULE` 125): arm 0 stands off by the
        // pilot's record in Classic's column too.
        // Both builds' straight line for a craft (`RULE` 126).
        ("MERCS_CRAFT_ROUTES", "classic"),
        // The original's sweep of the player's group keys (`RULE` 129), with
        // 133's one cursor and 134's toggle.
        ("MERCS_GROUP_KEYS", "classic"),
        // The AI probes a piece drawn open as its old box (`RULE` 132).
        ("MERCS_OPEN_PROBE", "classic"),
        // One round per Classic cycle (`RULE` 140).
        ("MERCS_MG_ROUNDS", "classic"),
        ("MERCS_TANK_DRIVE", "classic"),
        ("MERCS_TANK_ARMOUR", "classic"),
    ];

    /// **The columns where `resolved` is not `column`**, by name, each with
    /// both values: the fields of their `Debug` forms that differ, so a
    /// column a later `RULE` adds is named without this list knowing it.
    fn columns_off<T: std::fmt::Debug>(resolved: &T, column: &T) -> Vec<String> {
        let resolved = format!("{resolved:#?}");
        let column = format!("{column:#?}");
        // A field's line is indented four; a value `Debug` spreads over
        // lines (`RearAsFront(\n 7,\n),`) gathers its deeper lines.
        let fields = |text: &str| -> Vec<(String, String)> {
            let mut fields: Vec<(String, String)> = Vec::new();
            for line in text.lines() {
                let Some(rest) = line.strip_prefix("    ") else {
                    continue;
                };
                match rest.split_once(": ") {
                    Some((name, value)) if !rest.starts_with(' ') => {
                        fields.push((name.to_owned(), value.to_owned()));
                    }
                    _ => {
                        if let Some((_, value)) = fields.last_mut() {
                            value.push_str(rest.trim());
                        }
                    }
                }
            }
            for (_, value) in &mut fields {
                *value = value.trim_end_matches(',').to_owned();
            }
            fields
        };
        let (resolved, column) = (fields(&resolved), fields(&column));
        assert_eq!(resolved.len(), column.len(), "the same struct's fields");
        resolved
            .iter()
            .zip(&column)
            .filter(|(a, b)| a != b)
            .map(|((name, flown), (_, wanted))| format!("{name}: {flown} (Classic's: {wanted})"))
            .collect()
    }

    /// **The levers `Launch-WorldReview.ps1 -Preset Classic` sets**, read
    /// from the script's Classic block: each `$envs.MERCS_<NAME>='<word>'`
    /// (a default a launch argument replaces included) and each key of its
    /// `foreach` at `classic`. The music folder, a path, is left out.
    fn launcher_script_classic() -> Vec<(String, String)> {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../tools/world-review/Launch-WorldReview.ps1");
        let script = std::fs::read_to_string(&path).expect("the review launcher");
        let start = script
            .find("if ($Preset -eq 'Classic') {")
            .expect("the launcher's Classic block");
        let block = &script[start..];
        let block = &block[..block.find("\n    }").expect("the Classic block's end")];
        let is_name = |name: &str| {
            name.bytes()
                .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'_')
        };
        let mut levers = Vec::new();
        for line in block.lines() {
            let mut rest = line;
            while let Some(at) = rest.find("$envs.MERCS_") {
                rest = &rest[at + "$envs.".len()..];
                let Some((name, after)) = rest.split_once("='") else {
                    break;
                };
                let Some((word, after)) = after.split_once('\'') else {
                    break;
                };
                if is_name(name) {
                    levers.push((name.to_owned(), word.to_owned()));
                    rest = after;
                }
            }
            if let Some(list) = line.trim().strip_prefix("foreach ($key in @(") {
                let list = list.split_once(')').expect("the foreach's keys").0;
                for key in list.split(',') {
                    let name = format!("MERCS_{}", key.trim().trim_matches('\''));
                    levers.push((name, "classic".to_owned()));
                }
            }
        }
        levers
    }

    /// **The launcher's Classic block flies Classic's presentation**, the
    /// original's walk cycle with it (round nine: the block named no gait,
    /// so `-Case C`, its self-test and its net game flew the default
    /// Enhanced career's planted walk), and the table above is the block's:
    /// a presentation column the block forgets fails here, not in a flight.
    /// The launcher's Enhanced flight names no gait and walks planted.
    #[test]
    fn the_launcher_s_classic_block_flies_classic_s_presentation() {
        use mercs_campaign::ruleset::{MechGait, Presentation};
        let script = launcher_script_classic();
        let pairs: Vec<(&str, &str)> = script
            .iter()
            .map(|(name, word)| (name.as_str(), word.as_str()))
            .collect();
        assert!(pairs.contains(&("MERCS_MECH_GAIT", "classic")), "{pairs:?}");
        let classic = resolve(Ruleset::ENHANCED, &levers(&pairs));
        assert_eq!(classic.presentation, Presentation::CLASSIC);
        assert_eq!(classic.presentation.mech_gait, MechGait::Recovered);
        assert_eq!(side_of(&classic), Side::Classic);
        // The table is the block, but for the filter, which the launch's
        // own `-Filter` sets (`linear` both columns' value).
        for &(name, word) in LAUNCHER_CLASSIC {
            if name != "MERCS_TEXTURE_FILTER" {
                assert!(
                    pairs.contains(&(name, word)),
                    "{name}={word} not in the block"
                );
            }
        }
        let table = resolve(Ruleset::ENHANCED, &levers(LAUNCHER_CLASSIC));
        assert_eq!(table.presentation, Presentation::CLASSIC);
        let enhanced = resolve(Ruleset::ENHANCED, &levers(LAUNCHER_ENHANCED));
        assert_eq!(enhanced.presentation.mech_gait, MechGait::Planted);
    }

    /// **The launcher's Classic block flies Classic's rules, every column**
    /// (round eleven, the owner: "it's blocking mechs on rooftops in
    /// classic"): the block named no roof tiers, so `-Case C`, its
    /// self-test and its net client flew Enhanced's raised tiers solid and
    /// undrawn, with Enhanced's weapons' pace, walk-off push, missiles'
    /// let-go and bet2's tank, and the log said "the flight is Custom". The
    /// block's levers over the default Enhanced career now resolve to
    /// `Rules::CLASSIC` and `Presentation::CLASSIC` exactly, both preset
    /// `Classic`. **A `RULE` that adds a column where Classic's differs
    /// from Enhanced's fails here** until the block sets it, by name.
    #[test]
    fn the_launcher_s_classic_block_flies_classic_s_rules() {
        use mercs_campaign::ruleset::{Presentation, RoofTiers};
        let script = launcher_script_classic();
        let pairs: Vec<(&str, &str)> = script
            .iter()
            .map(|(name, word)| (name.as_str(), word.as_str()))
            .collect();
        let classic = resolve(Ruleset::ENHANCED, &levers(&pairs));
        let off = columns_off(&classic.rules, &Rules::CLASSIC);
        assert!(
            off.is_empty(),
            "the launcher's Classic block (tools/world-review/Launch-WorldReview.ps1, \
             `if ($Preset -eq 'Classic')`) flies Enhanced's rules column here: {off:?}. \
             Add each column's lever with the word that selects Classic's column to \
             the block (its `foreach` of `classic` words, or a `$envs.MERCS_<NAME>='<word>'` \
             line) and to LAUNCHER_CLASSIC; a column with no lever needs one in \
             `campaign::overrides_from` (a `classic` word selecting `Rules::CLASSIC`'s value)"
        );
        let off = columns_off(&classic.presentation, &Presentation::CLASSIC);
        assert!(
            off.is_empty(),
            "the launcher's Classic block flies Enhanced's presentation column here: {off:?}"
        );
        assert_eq!(classic.rules.roof_tiers, RoofTiers::Bare, "no tiers solid");
        assert_eq!(classic.rules.preset(), Preset::Classic);
        assert_eq!(classic.presentation.preset(), Preset::Classic);
        // The table is the block's, as a set: every lever the block sets is
        // in it (the music folder, a path, aside), and it adds the filter.
        for &(name, word) in &pairs {
            assert!(
                LAUNCHER_CLASSIC.contains(&(name, word)),
                "{name}={word} is in the block but not in LAUNCHER_CLASSIC"
            );
        }
        let table = resolve(Ruleset::ENHANCED, &levers(LAUNCHER_CLASSIC));
        assert_eq!(table.rules, Rules::CLASSIC);
        // And the check names what it finds: Enhanced's career under the
        // block before round eleven names the roofs.
        let before: Vec<(&str, &str)> = pairs
            .iter()
            .copied()
            .filter(|(name, _)| *name != "MERCS_ROOF_TIERS")
            .collect();
        let off = columns_off(
            &resolve(Ruleset::ENHANCED, &levers(&before)).rules,
            &Rules::CLASSIC,
        );
        assert_eq!(off, ["roof_tiers: Raised (Classic's: Bare)"]);
        let off = columns_off(&Rules::ENHANCED, &Rules::CLASSIC);
        assert!(
            off.iter()
                .any(|c| c.starts_with("tank_armour: RearAsFront(21")),
            "{off:?}"
        );
    }

    /// The launcher's Enhanced flight: its base levers, every one the
    /// Enhanced column or a column both share, and the ground at 20. No
    /// `MERCS_MECHS` since B13: Enhanced's column draws the remade.
    const LAUNCHER_ENHANCED: &[(&str, &str)] = &[
        ("MERCS_TEXTURE_FILTER", "linear"),
        ("MERCS_EIGHT_BIT", "off"),
        ("MERCS_WORLD_FAN", "faces"),
        ("MERCS_ENHANCED_HUD", "1"),
        ("MERCS_VIEW_PITCH", "centred"),
        ("MERCS_RELIEF", "20"),
    ];

    #[test]
    fn the_columns_and_the_launcher_s_flights_read_as_their_sides() {
        assert_eq!(side_of(&Ruleset::CLASSIC), Side::Classic);
        assert_eq!(side_of(&Ruleset::ENHANCED), Side::Enhanced);
        let classic = resolve(Ruleset::ENHANCED, &levers(LAUNCHER_CLASSIC));
        // Classic's whole column since round eleven (a flat floor at 20,
        // and Enhanced's columns the block missed, before it).
        assert_eq!(classic.rules.preset(), Preset::Classic);
        assert_eq!(side_of(&classic), Side::Classic);
        let enhanced = resolve(Ruleset::ENHANCED, &levers(LAUNCHER_ENHANCED));
        // B13: the remade Mechs are Enhanced's column, no lever asks for
        // them, and the presentation is Enhanced's own.
        assert_eq!(enhanced.presentation.preset(), Preset::Enhanced);
        assert_eq!(enhanced.presentation.mech_models, MechModels::Remade);
        assert_eq!(side_of(&enhanced), Side::Enhanced);
        // The lever on the column's value is no departure; against it, one.
        let remade = resolve(Ruleset::ENHANCED, &levers(&[("MERCS_MECHS", "remade")]));
        assert_eq!(remade.presentation.preset(), Preset::Enhanced);
        let archive = resolve(Ruleset::ENHANCED, &levers(&[("MERCS_MECHS", "archive")]));
        assert_eq!(archive.presentation.preset(), Preset::Custom);
        assert_eq!(side_of(&archive), Side::Enhanced);
        // One departure does not move a flight's side.
        let mut one = Ruleset::ENHANCED;
        one.rules.leg_loss = Rules::CLASSIC.leg_loss;
        assert_eq!(side_of(&one), Side::Enhanced);
    }

    /// **A restart under the other preset flies what a fresh launch under
    /// that preset flies**, with no levers: an Enhanced career's flight
    /// restarted as Classic is a Classic career's, and back.
    #[test]
    fn a_restart_without_levers_flies_a_fresh_launch_of_the_other_preset() {
        let none = levers(&[]);
        let launched = resolve(Ruleset::ENHANCED, &none);
        let state = Restart::launched(launched);
        assert_eq!(state.side(), Side::Enhanced);
        assert_eq!(
            state.ruleset_for(Side::Classic),
            resolve(Ruleset::CLASSIC, &none)
        );
        let launched = resolve(Ruleset::CLASSIC, &none);
        let state = Restart::launched(launched);
        assert_eq!(
            state.ruleset_for(Side::Enhanced),
            resolve(Ruleset::ENHANCED, &none)
        );
        // And the simulation's switches the flight takes agree.
        let flown = crate::campaign::flight_rules_over(state.ruleset_for(Side::Enhanced), &none);
        let fresh = crate::campaign::flight_rules_over(Ruleset::ENHANCED, &none);
        assert_eq!(flown.durability, fresh.durability);
        assert_eq!(flown.ground_relief, fresh.ground_relief);
        assert_eq!(flown.presentation, fresh.presentation);
    }

    /// **With levers**: the ones that depart from the launch preset's own
    /// column are kept (the remade sky, a durability of 3, a linear filter
    /// both columns share; the Mech models are Classic's archive in a
    /// restart as Classic, B12's rule), and the ones that only restate
    /// it are not; the restart is then a fresh launch of the other preset
    /// with the kept levers.
    #[test]
    fn a_restart_keeps_the_levers_that_depart_from_the_launch_preset() {
        let mut flown: Vec<(&str, &str)> = LAUNCHER_ENHANCED.to_vec();
        flown.push(("MERCS_SKY", "remade"));
        flown.push(("MERCS_DURABILITY", "3"));
        let launched = resolve(Ruleset::ENHANCED, &levers(&flown));
        let restarted = Restart::launched(launched).ruleset_for(Side::Classic);
        // B12: not the remade Mechs, which Classic does not fly (the
        // owner's note 4 of stage 7).
        let kept = levers(&[
            ("MERCS_TEXTURE_FILTER", "linear"),
            ("MERCS_SKY", "remade"),
            ("MERCS_DURABILITY", "3"),
        ]);
        assert_eq!(restarted, resolve(Ruleset::CLASSIC, &kept));
        assert_eq!(restarted.presentation.mech_models, MechModels::Archive);
        assert_eq!(restarted.presentation.sky, SkyStyle::Remade);
        assert_eq!(restarted.rules.durability_scale, 3.0);
        assert_eq!(restarted.rules.ground_relief, GroundRelief::Flat);
        assert_eq!(restarted.presentation.hud, Presentation::CLASSIC.hud);
        // The launcher's Classic block does not survive a restart as
        // Enhanced: what is left is its filter, which both columns share.
        // Its archive Mechs restate Classic's column, which Enhanced's
        // differs from since B13 (`RULE` version 51), so the restart draws
        // the remade, Enhanced's column (B12's drew the archive's).
        let launched = resolve(Ruleset::ENHANCED, &levers(LAUNCHER_CLASSIC));
        let restarted = Restart::launched(launched).ruleset_for(Side::Enhanced);
        let kept = levers(&[("MERCS_TEXTURE_FILTER", "linear")]);
        assert_eq!(restarted, resolve(Ruleset::ENHANCED, &kept));
        assert_eq!(restarted.presentation.mech_models, MechModels::Remade);
        // A Classic career's flight restarted as Enhanced, likewise.
        let restarted = Restart::launched(Ruleset::CLASSIC).ruleset_for(Side::Enhanced);
        assert_eq!(restarted.presentation.mech_models, MechModels::Remade);
        // An Enhanced-side flight that turned them off keeps them off as
        // Classic and back.
        let mut archive_enhanced = Ruleset::ENHANCED;
        archive_enhanced.presentation.mech_models = MechModels::Archive;
        let state = Restart::launched(archive_enhanced);
        assert_eq!(
            state.ruleset_for(Side::Classic).presentation.mech_models,
            MechModels::Archive
        );
        assert_eq!(state.ruleset_for(Side::Enhanced), archive_enhanced);
        // A remade Classic-side flight (a career's *Mech models* under
        // Classic) keeps them as Enhanced, a departure from its column.
        let mut remade_classic = Ruleset::CLASSIC;
        remade_classic.presentation.mech_models = MechModels::Remade;
        let restarted = Restart::launched(remade_classic).ruleset_for(Side::Enhanced);
        assert_eq!(restarted.presentation.mech_models, MechModels::Remade);
    }

    /// **A restart as Classic flies the archive's Mechs and cockpit** (B12,
    /// the owner's note 4 of stage 7), whatever drew the remade on the
    /// launch's Enhanced side; and a restarted flight reads its ruleset's
    /// Mech models, not the lever the launch was flown with.
    #[test]
    fn a_restart_as_classic_flies_the_archive_mechs() {
        let launched = resolve(Ruleset::ENHANCED, &levers(LAUNCHER_ENHANCED));
        assert_eq!(launched.presentation.mech_models, MechModels::Remade);
        let state = Restart::launched(launched);
        let classic = state.ruleset_for(Side::Classic);
        assert_eq!(classic.presentation.mech_models, MechModels::Archive);
        assert_eq!(
            state.next(Side::Classic).ruleset_for(Side::Enhanced),
            launched,
            "back on Enhanced, the launch's own remade Mechs"
        );
        // An Enhanced career, whose *Mech models* is on by its column since
        // B13, likewise.
        let career = Ruleset::ENHANCED;
        assert_eq!(career.presentation.mech_models, MechModels::Remade);
        let classic = Restart::launched(career).ruleset_for(Side::Classic);
        assert_eq!(classic.presentation.mech_models, MechModels::Archive);
        // The restarted flight's reader: the career's switch alone.
        crate::remake::set_career_models(false);
        set_levers_resolved(true);
        let resolved = crate::remake::enabled();
        set_levers_resolved(false);
        assert!(!resolved, "the restart's archive Mechs, not a lever's");
    }

    /// **A restart keeps the launch's difficulty** (D6), both ways: MEDIUM is
    /// both columns', so a career at EASY or HARD restarts at its level.
    #[test]
    fn a_restart_keeps_the_launch_s_difficulty() {
        use mercs_campaign::ruleset::Difficulty;
        for level in [Difficulty::Easy, Difficulty::Hard, Difficulty::Unscaled] {
            for (base, target) in [
                (Ruleset::ENHANCED, Side::Classic),
                (Ruleset::CLASSIC, Side::Enhanced),
            ] {
                let mut launched = base;
                launched.rules.difficulty = level;
                let restarted = Restart::launched(launched).ruleset_for(target);
                assert_eq!(restarted.rules.difficulty, level, "{level:?} to {target:?}");
                assert_eq!(restarted.rules.preset(), target.column().rules.preset());
            }
        }
    }

    /// **Back to the launch preset is the launch's own flight**, levers and
    /// all, however many restarts came between: computed from the launch,
    /// never from the flight before.
    #[test]
    fn restarting_back_flies_exactly_what_the_launch_flew() {
        let mut flown: Vec<(&str, &str)> = LAUNCHER_ENHANCED.to_vec();
        flown.push(("MERCS_LEG_LOSS", "classic"));
        let launched = resolve(Ruleset::ENHANCED, &levers(&flown));
        let first = Restart::launched(launched);
        let second = first.next(Side::Classic);
        assert_eq!(second.side(), Side::Classic);
        assert_eq!(second.restarts(), 1);
        let third = second.next(Side::Enhanced);
        assert_eq!(third.ruleset_for(Side::Enhanced), launched);
        assert_eq!(third.launched_under(), launched);
        assert_eq!(third.launched_side(), Side::Enhanced);
        assert_eq!(third.shot_name(), "window-restart2");
    }

    /// **The desktop shows the indicator for two frames; a headset fades to
    /// black over half a second and draws one black frame** before the
    /// flight ends asking for the restart.
    #[test]
    fn the_switch_ends_the_flight_once_it_has_been_shown() {
        let mut desktop = Restart::launched(Ruleset::ENHANCED);
        desktop.switching = Some(Switching {
            target: Side::Classic,
            frames: 0,
            seconds: 0.0,
        });
        assert_eq!(desktop.step_switch(1.0 / 60.0, false), None);
        assert_eq!(desktop.step_switch(1.0 / 60.0, false), Some(Side::Classic));
        assert_eq!(desktop.fade, 0.0, "the desktop does not fade");

        let mut headset = Restart::launched(Ruleset::ENHANCED);
        headset.switching = desktop.switching.map(|s| Switching {
            frames: 0,
            seconds: 0.0,
            ..s
        });
        let mut frames = 0;
        while headset.step_switch(1.0 / 90.0, true).is_none() {
            frames += 1;
            assert!(frames < 200);
        }
        assert_eq!(headset.fade, 1.0);
        assert!(
            (45..=46).contains(&frames),
            "half a second at 90 Hz, then one black frame: {frames}"
        );
        assert_eq!(headset.requested(), Some(Side::Classic));
        assert_eq!(headset.step_switch(1.0 / 90.0, true), None, "said once");

        let mut next = headset.next(Side::Classic);
        assert_eq!(next.fade, 1.0, "the restarted flight opens black");
        next.step_fade_in(0.5, 1);
        assert_eq!(next.fade, 1.0, "not on its first frame");
        let mut steps = 0;
        while next.fade > 0.0 {
            next.step_fade_in(1.0 / 90.0, 2);
            steps += 1;
        }
        assert!(!next.fading_in);
        assert!((67..=69).contains(&steps), "{steps}");
    }

    #[test]
    fn the_hook_reads_its_frame_and_its_close() {
        assert_eq!(
            hook_of(Some("300,240")),
            Some(Hook {
                at: 300,
                close_after: Some(240)
            })
        );
        assert_eq!(
            hook_of(Some("12")),
            Some(Hook {
                at: 12,
                close_after: None
            })
        );
        assert_eq!(hook_of(Some("x")), None);
        assert_eq!(hook_of(None), None);
    }

    #[test]
    fn a_resolved_flight_reads_no_lever() {
        set_levers_resolved(true);
        assert_eq!(lever("PATH"), None);
        set_levers_resolved(false);
        assert_eq!(lever("PATH").is_some(), std::env::var("PATH").is_ok());
    }
}
