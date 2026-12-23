//! The campaign in the client: the shell's screens drawn through the
//! toolkit, a mission built from a launch, and the return to the shell.
//!
//! [The campaign plan](../../../docs/PLAN_CAMPAIGN.md), milestone 3. **The
//! shell and the mission are two states, never one frame** (section 3.3):
//! the shell runs as its own window handler until it hands out a
//! [`Launch`], the mission flies as the client's own handler in the same
//! window until it is over, and the shell takes the window back with the
//! result. Nothing here draws over a running simulation.
//!
//! Every screen shows a `mercs-shell` view-model and nothing else; this
//! module owns only how it looks, on the token sheet's values through
//! [`ui::install_theme`]. The pictures are plain: the composition is the
//! design board's screen map, and the fidelity pass is P1's.

use crate::RunOnScreen;
use crate::{
    App, MissionBuild, build_mission, catalog, frame_height, frame_width, hardware,
    pointer_to_frame, render_size, set_frame_size, set_window_size, toggle_fullscreen, ui,
    window_attributes,
};
use mercs_assets::mission_runtime as assembly;
use mercs_campaign::career::{Launch, Mode};
use mercs_campaign::ruleset::Difficulty;
use mercs_campaign::ruleset::MissileAim;
#[cfg(test)]
use mercs_campaign::ruleset::Presentation;
use mercs_campaign::ruleset::{
    AiAim, AiLineOfFire, ArmourFacing, CornerMarks, DamageShade, DeathCard, EffectCards,
    EffectDepth, Fades, FlyerContact, GroundRelief, HudStyle, LegLoss as RuleLegLoss, LightLaw,
    MechModels, MissileLock, MissileSight, NukeMarkers, Preset, ReticleLock, Ruleset, SoundPan,
    StructureFooting, TextureFilter, ViewPitch, WeaponFire, WorldFan, WreckClearance, WreckParts,
};
use mercs_render::device::Device;
use mercs_render::raster::Framebuffer;
use mercs_shell::ruleset::{Overrides, resolve};
use mercs_shell::saves::SaveStore;
use mercs_shell::shell::{
    Availability, BayList, HangarRow, MechDamage, MissionReturn, SectionReport, TabView, TopBar,
};
use mercs_shell::theme::{self, palette, type_ramp};
use mercs_shell::{Archive, Effect, Shell, View};
use mercs_sim::mission::Status;
use mercs_sim::result::{CareerHandoff, MissionResult};
use std::num::NonZeroU32;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};
use winit::application::ApplicationHandler;
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::window::{CursorGrabMode, Window, WindowId};

/// How long a finished mission stays on screen before the shell takes
/// the window back, after the runtime's own two-second ending.
pub const ENDING_HOLD: Duration = Duration::from_secs(2);

/// The simulation has already shown the outcome for two seconds. Only a
/// campaign waits for its last spoken line. Bound the wait if audio stalls.
pub fn return_due(campaign: bool, elapsed: Duration, quiet: Option<Duration>) -> bool {
    if !campaign {
        return elapsed >= Duration::from_secs(1);
    }
    elapsed >= Duration::from_secs(15)
        || (elapsed >= ENDING_HOLD && quiet.is_some_and(|t| t >= Duration::from_millis(500)))
}

#[test]
fn shell_return_respects_the_outcome_and_voice_tail() {
    let ms = Duration::from_millis;
    assert!(!return_due(false, ms(999), None));
    assert!(return_due(false, ms(1000), None));
    assert!(!return_due(true, ms(1999), Some(ms(1999))));
    assert!(return_due(true, ms(2000), Some(ms(2000))));
    assert!(!return_due(true, ms(6000), None));
    assert!(!return_due(true, ms(6499), Some(ms(499))));
    assert!(return_due(true, ms(6500), Some(ms(500))));
    assert!(return_due(true, ms(15000), None));
}

/// A campaign mission in flight, on the client's handler.
pub struct Flight {
    pub launch: Launch,
    /// The career's Mechs are in this mission ([`career_lance_reaches`]).
    /// When they are not, the return reports no damage to them and no lance
    /// pilot, since the scene's own allies hold the player group's slots.
    pub career_flies: bool,
    /// Escape was pressed: the mission counts as failed.
    pub abandoned: bool,
    /// Abandoning it is not a failure but a return to before it
    /// (`Shell::abort_flies_again`), and the mission menu says so.
    pub flies_again: bool,
    /// When the runtime reported the mission over.
    pub over_since: Option<Instant>,
}

/// The weapon groups `flight` leaves the career's Mech with
/// ([`mercs_campaign::combat::flown_grouping`]); none where the scene's own
/// Mech flew. After a restart the launch holds the attempt before's.
pub(crate) fn flown_grouping(
    runtime: &mercs_sim::mission_runtime::MissionRuntime,
    flight: &Flight,
) -> Option<mercs_campaign::career::WeaponGrouping> {
    let pilot = &runtime.pilots[0];
    flight.career_flies.then(|| {
        mercs_campaign::combat::flown_grouping(
            &flight.launch.player.mech,
            &pilot.mech,
            pilot.group_fire_by_group,
            runtime.group_keys,
        )
    })
}

/// The simulation switches a flight takes from the ruleset: moved into the
/// session (ADR 0111), re-exported where it always was.
pub use mercs_session::rules::FlightRules;

/// The environment's overrides, in the conventions the client has always
/// honoured: `classic` restores a recovered rule, a number scales. **Under
/// the software renderer, the flat floor** ([`software_floor`]).
pub fn overrides_from_env() -> Overrides {
    let mut overrides = overrides_from(|name| std::env::var(name).ok());
    if software_floor(&mut overrides, crate::hardware::Renderer::from_env()) {
        static SAID: std::sync::Once = std::sync::Once::new();
        SAID.call_once(|| {
            println!(
                "renderer: the software renderer draws no terrain, so this flight flies the original's flat floor: no ground relief, rivers, lakes or cliffs (MERCS_RELIEF=on keeps them, simulated and unseen)"
            );
        });
    }
    overrides
}

/// **The software renderer flies the original's flat floor** (the owner,
/// checklist 18, 2026-11-13: "When running with the software renderer we
/// should also not run the ground relief, rivers, lakes or cliffs, as they
/// are not shown in the software renderer"; ADR 0196). The rasteriser draws
/// no terrain and keeps the floor (ADR 0048), so under it a Mech climbed
/// hills, waded rivers and stood on cliffs that were never drawn. With the
/// relief's rule flat, the session builds none of them, nor the remade
/// sheets that collide only under it. A `MERCS_RELIEF` that names its own
/// still decides. Whether it moved the rule.
fn software_floor(overrides: &mut Overrides, renderer: crate::hardware::Renderer) -> bool {
    if renderer != crate::hardware::Renderer::Software || overrides.ground_relief.is_some() {
        return false;
    }
    overrides.ground_relief = Some(GroundRelief::Flat);
    true
}

/// [`overrides_from_env`] over any source of variables, so the spellings can
/// be tested without touching the process's environment.
///
/// **The only parser of these variables.** The renderer read four of the
/// presentation levers itself until 2026-09-24, and two of them disagreed
/// with this one: `MERCS_FADES=lookup` restored the read-back fades there and
/// was ignored here, which took `classic`; and `MERCS_EIGHT_BIT=off` was off
/// there and on here. Both spellings of each are accepted now.
pub fn overrides_from(var: impl Fn(&str) -> Option<String>) -> Overrides {
    let is = |name: &str, words: &[&str]| {
        var(name).is_some_and(|v| words.iter().any(|word| v.eq_ignore_ascii_case(word)))
    };
    let classic = |name: &str| is(name, &["classic"]);
    Overrides {
        durability_scale: var("MERCS_DURABILITY")
            .and_then(|v| v.trim().parse::<f32>().ok())
            .filter(|s| s.is_finite() && *s > 0.0),
        // The original's three levels by name (D6), and `none` (or `off`)
        // for this project's rule before `RULE` version 39, the control.
        difficulty: if is(DIFFICULTY_LEVER, &["easy"]) {
            Some(Difficulty::Easy)
        } else if is(DIFFICULTY_LEVER, &["medium"]) {
            Some(Difficulty::Medium)
        } else if is(DIFFICULTY_LEVER, &["hard"]) {
            Some(Difficulty::Hard)
        } else if is(DIFFICULTY_LEVER, &["none", "off"]) {
            Some(Difficulty::Unscaled)
        } else {
            None
        },
        leg_loss: classic("MERCS_LEG_LOSS").then_some(RuleLegLoss::PerHitDraw),
        armour_facing: classic("MERCS_ARMOUR_FACING").then_some(ArmourFacing::Legs),
        weapon_fire: classic("MERCS_CONVERGENCE").then_some(WeaponFire::AimDistance),
        ai_aim: classic("MERCS_CONVERGENCE").then_some(AiAim::Fixed),
        ai_line_of_fire: classic("MERCS_AI_LINE_OF_FIRE").then_some(AiLineOfFire::Ignored),
        wreck_clearance: classic("MERCS_AI_WRECKS").then_some(WreckClearance::Ignored),
        flyer_contact: classic("MERCS_FLYERS").then_some(FlyerContact::Collides),
        reticle_lock: classic("MERCS_RETICLE").then_some(ReticleLock::AfterValidation),
        missile_lock: classic("MERCS_MISSILE_LOCK").then_some(MissileLock::SelectedWeapon),
        // Both ways (ADR 0051's sight-line section): `classic` (or `off`)
        // the original's lock through anything, `on` the sight line under
        // either preset.
        missile_sight: if is("MERCS_LOCK_SIGHT", &["classic", "off"]) {
            Some(MissileSight::Ignored)
        } else if is("MERCS_LOCK_SIGHT", &["on"]) {
            Some(MissileSight::Required)
        } else {
            None
        },
        sound_pan: classic("MERCS_AUDIO_PAN").then_some(SoundPan::HardOver),
        // **Ground detail for a local flight** (ADR 0048): a strength turns
        // it on at that strength (`MERCS_RELIEF=1.5`; `0` is on and flat),
        // `on` turns it on at the career's strength, and `off`, `flat` or
        // `classic` restores the original's flat floor; `classic` at
        // Classic's strength too (round eleven: the launcher's Classic block
        // left Enhanced's 20 under its flat floor, inert there but a Custom
        // flight).
        ground_relief: if relief_strength(var("MERCS_RELIEF")).is_some()
            || is("MERCS_RELIEF", &["on"])
        {
            Some(GroundRelief::Detailed)
        } else if is("MERCS_RELIEF", &["off", "flat", "classic"]) {
            Some(GroundRelief::Flat)
        } else {
            None
        },
        ground_relief_strength: relief_strength(var("MERCS_RELIEF")).or_else(|| {
            is("MERCS_RELIEF", &["classic"])
                .then_some(mercs_campaign::ruleset::Rules::CLASSIC.ground_relief_strength)
        }),
        // Both ways: `on` the realigned hull, `off` (or `classic`) where the
        // archive puts it, drawn and simulated (`world_repair`).
        hull_alignment: crate::world_repair::lever_alignment(
            var(crate::world_repair::REALIGN_LEVER).as_deref(),
        ),
        // Both ways: `solid` (or `classic`, `off`) the original's sweep, which
        // walks into the nuke markers; `through` (or `on`) the correction.
        nuke_markers: if is(NUKE_MARKERS_LEVER, &["solid", "classic", "off"]) {
            Some(NukeMarkers::Solid)
        } else if is(NUKE_MARKERS_LEVER, &["through", "on"]) {
            Some(NukeMarkers::PassThrough)
        } else {
            None
        },
        // Both ways: `authored` (or `classic`, `off`) where the archive hangs
        // a wreck's parts, as both original builds do; `gathered` (or `on`)
        // the correction (`world_repair`).
        wreck_parts: if is(WRECK_PARTS_LEVER, &["authored", "classic", "off"]) {
            Some(WreckParts::Authored)
        } else if is(WRECK_PARTS_LEVER, &["gathered", "on"]) {
            Some(WreckParts::Gathered)
        } else {
            None
        },
        // Three ways (wave 5's M6): `sphere` (or `centre`, `off`) this
        // project's earlier seeker, the control; `original` (or `on`) the
        // original's aim point and arrival; `strike` that arrival striking.
        missile_aim: if is(MISSILE_AIM_LEVER, &["sphere", "centre", "center", "off"]) {
            Some(MissileAim::SphereCentre)
        } else if is(MISSILE_AIM_LEVER, &["original", "classic", "on"]) {
            Some(MissileAim::Original)
        } else if is(MISSILE_AIM_LEVER, &["strike"]) {
            Some(MissileAim::Strike)
        } else {
            None
        },
        // Both ways (wave 5's A7): `lost` (or `off`) this project's rule
        // before `RULE` version 27, the control; `standing` (or `on`) the
        // original's.
        empty_sections: if is(EMPTY_SECTIONS_LEVER, &["lost", "off"]) {
            Some(mercs_campaign::ruleset::EmptySections::Lost)
        } else if is(EMPTY_SECTIONS_LEVER, &["standing", "on"]) {
            Some(mercs_campaign::ruleset::EmptySections::Standing)
        } else {
            None
        },
        // Both ways (wave 5's A8): `deadline` (or `classic`, `off`) the
        // original's, granted only at a missed leg's deadline; `leg` (or
        // `on`) also on the target's lost leg, Enhanced's.
        disable_on_leg: if is(DISABLE_ON_LEG_LEVER, &["deadline", "classic", "off"]) {
            Some(mercs_campaign::ruleset::DisableOnLeg::Deadline)
        } else if is(DISABLE_ON_LEG_LEVER, &["leg", "on"]) {
            Some(mercs_campaign::ruleset::DisableOnLeg::LegLost)
        } else {
            None
        },
        // Both ways (wave 5's R8): `recovered` (or `classic`, `off`) the
        // original's AI over the relief; `aware` (or `on`) Enhanced's.
        relief_ai: if is(RELIEF_AI_LEVER, &["recovered", "classic", "off"]) {
            Some(mercs_campaign::ruleset::ReliefAi::Recovered)
        } else if is(RELIEF_AI_LEVER, &["aware", "on"]) {
            Some(mercs_campaign::ruleset::ReliefAi::Aware)
        } else {
            None
        },
        // Three ways (wave 5's V9): `positions` (or `off`) this project's
        // pair test before `RULE` version 30, the control; `vehicles` (or
        // `narrow`, `on`) both presets' rule; `origins` (or `full`) both
        // builds' frame for every pair, the full form.
        pair_frame: if is(PAIR_FRAME_LEVER, &["positions", "off"]) {
            Some(mercs_campaign::ruleset::PairFrame::Positions)
        } else if is(PAIR_FRAME_LEVER, &["vehicles", "narrow", "on"]) {
            Some(mercs_campaign::ruleset::PairFrame::Vehicles)
        } else if is(PAIR_FRAME_LEVER, &["origins", "full"]) {
            Some(mercs_campaign::ruleset::PairFrame::Origins)
        } else {
            None
        },
        // Both ways (V9): `rest` (or `off`) the flyer class before `RULE`
        // version 30, the control; `drawn` (or `on`) by where the model is.
        flyer_class: if is(FLYER_CLASS_LEVER, &["rest", "off"]) {
            Some(mercs_campaign::ruleset::FlyerClass::RestHeight)
        } else if is(FLYER_CLASS_LEVER, &["drawn", "on"]) {
            Some(mercs_campaign::ruleset::FlyerClass::Drawn)
        } else {
            None
        },
        // Both ways (V9): `kept` (or `off`) the head before `RULE` version
        // 30, the control; `thrown` (or `on`) both builds'.
        head_throw: if is(HEAD_THROW_LEVER, &["kept", "off"]) {
            Some(mercs_campaign::ruleset::HeadThrow::Kept)
        } else if is(HEAD_THROW_LEVER, &["thrown", "on"]) {
            Some(mercs_campaign::ruleset::HeadThrow::Thrown)
        } else {
            None
        },
        // Every way (wave 5's W10, W11 and W13): `authored` (or `classic`,
        // `off`) where the archive places every structure, as both original
        // builds do; `settled` (or `on`) the correction, every structure the
        // table names; `census` the table without the wol trees and gra1's
        // boat, as a recording made at `RULE` version 33 or 34 flew; `sig2`
        // sig2's power plant alone, as one made before 33 flew
        // (`world_repair`).
        structure_footing: if is(WORLD_SETTLE_LEVER, &["authored", "classic", "off"]) {
            Some(StructureFooting::Authored)
        } else if is(WORLD_SETTLE_LEVER, &["settled", "on"]) {
            Some(StructureFooting::SettledDoubtful)
        } else if is(WORLD_SETTLE_LEVER, &["census"]) {
            Some(StructureFooting::SettledAll)
        } else if is(WORLD_SETTLE_LEVER, &["sig2"]) {
            Some(StructureFooting::Settled)
        } else {
            None
        },
        // Both ways (wave 5's V10): `hover` (or `classic`, `off`) a flyer's
        // wreck left where it died, as both original builds leave it;
        // `fall` (or `on`) the correction.
        flyer_wrecks: if is(FLYER_WRECKS_LEVER, &["hover", "classic", "off"]) {
            Some(mercs_campaign::ruleset::FlyerWrecks::Hover)
        } else if is(FLYER_WRECKS_LEVER, &["fall", "on"]) {
            Some(mercs_campaign::ruleset::FlyerWrecks::Fall)
        } else {
            None
        },
        // Both ways (V10): `follow` (or `off`) the band on a cliff's face,
        // this project's before `RULE` version 32; `fall` (or `on`) both
        // builds' fall off an edge.
        walk_off: if is(WALK_OFF_LEVER, &["follow", "off"]) {
            Some(mercs_campaign::ruleset::WalkOff::Follow)
        } else if is(WALK_OFF_LEVER, &["fall", "on"]) {
            Some(mercs_campaign::ruleset::WalkOff::Fall)
        } else {
            None
        },
        // Every way (wave 5's W12 and W14): `authored` (or `tall`,
        // `original`, `off`) `buz1scn1`'s mesa 1,859 m tall, as both
        // original builds draw it; `w12` (or `unmended`) the owner's 100 m as
        // W12 built it, its western wall split, its pits under flat planes
        // and its runway 92 cm up; `lowered` (or `on`, `mended`) the owner's
        // 100 m mended, the default.
        buz1_mesa: if is(BUZ1_MESA_LEVER, &["authored", "tall", "original", "off"]) {
            Some(mercs_campaign::ruleset::Buz1Mesa::Authored)
        } else if is(BUZ1_MESA_LEVER, &["w12", "unmended"]) {
            Some(mercs_campaign::ruleset::Buz1Mesa::Lowered)
        } else if is(BUZ1_MESA_LEVER, &["lowered", "on", "mended"]) {
            Some(mercs_campaign::ruleset::Buz1Mesa::Mended)
        } else {
            None
        },
        // Both ways (wave 5's V11): `position` (or `feet`, `off`) a splash
        // measured from the actor's frame on the ground, this project's
        // before; `origin` (or `on`, `classic`) both builds'.
        splash_centre: if is(SPLASH_CENTRE_LEVER, &["position", "feet", "off"]) {
            Some(mercs_campaign::ruleset::SplashCentre::Position)
        } else if is(SPLASH_CENTRE_LEVER, &["origin", "on", "classic"]) {
            Some(mercs_campaign::ruleset::SplashCentre::Origin)
        } else {
            None
        },
        // Both ways (V11): `at-death` (or `stays`, `off`) V10's fire, where
        // the death lit it but for a falling flyer's; `follows` (or `on`)
        // every wreck's following it and a falling flyer's held until it
        // lands.
        wreck_burn: if is(WRECK_BURN_LEVER, &["at-death", "stays", "off"]) {
            Some(mercs_campaign::ruleset::WreckBurn::AtDeath)
        } else if is(WRECK_BURN_LEVER, &["follows", "on"]) {
            Some(mercs_campaign::ruleset::WreckBurn::Follows)
        } else {
            None
        },
        // Both ways (wave 5's L10): `level` (or `classic`, `recovered`,
        // `off`) the original's level probe; `ground` (or `on`) Enhanced's.
        ai_probe: if is(AI_PROBE_LEVER, &["level", "classic", "recovered", "off"]) {
            Some(mercs_campaign::ruleset::AiProbe::Level)
        } else if is(AI_PROBE_LEVER, &["ground", "on"]) {
            Some(mercs_campaign::ruleset::AiProbe::Ground)
        } else {
            None
        },
        // Both ways (wave 5's G8): `before` (or `off`, `original`) the path
        // tasks as this project ran them before `RULE` 38; `corrected` (or
        // `on`) the three corrections.
        path_repairs: if is(PATH_REPAIRS_LEVER, &["before", "off", "original"]) {
            Some(mercs_campaign::ruleset::PathRepairs::Before)
        } else if is(PATH_REPAIRS_LEVER, &["corrected", "on"]) {
            Some(mercs_campaign::ruleset::PathRepairs::Corrected)
        } else {
            None
        },
        // Both ways (wave 5's D7): `origin` (or `before`) the farthest
        // corner from the model's origin, as this project reached before
        // `RULE` 40; `centre` (or `stored`, `original`) the model's stored
        // sphere, both builds'.
        splash_sphere: if is(SPLASH_SPHERE_LEVER, &["origin", "before"]) {
            Some(mercs_campaign::ruleset::SplashSphere::Origin)
        } else if is(
            SPLASH_SPHERE_LEVER,
            &["centre", "center", "stored", "original"],
        ) {
            Some(mercs_campaign::ruleset::SplashSphere::BoxCentre)
        } else {
            None
        },
        // Both ways (wave 5's G9): `standard` (or `off`, `before`) every AI
        // actor on the compiled 1.0; `map` (or `on`) the map's.
        actor_gravity: if is(ACTOR_GRAVITY_LEVER, &["standard", "off", "before"]) {
            Some(mercs_campaign::ruleset::ActorGravity::Standard)
        } else if is(ACTOR_GRAVITY_LEVER, &["map", "on"]) {
            Some(mercs_campaign::ruleset::ActorGravity::Map)
        } else {
            None
        },
        // Both ways (wave 5's G9): `before` (or `off`, `original`) spa2 as
        // this project ran it before `RULE` 43; `corrected` (or `on`) the
        // two corrections.
        spa2_repairs: if is(SPA2_REPAIRS_LEVER, &["before", "off", "original"]) {
            Some(mercs_campaign::ruleset::Spa2Repairs::Before)
        } else if is(SPA2_REPAIRS_LEVER, &["corrected", "on"]) {
            Some(mercs_campaign::ruleset::Spa2Repairs::Corrected)
        } else {
            None
        },
        // Both ways (wave 5's G10): `fall` (or `off`, `original`,
        // `authored`) every spawn left at its marker's height to fall, both
        // builds' drop; `support` (or `on`, `ground`) set down on its support.
        spawn_drop: if is(SPAWN_DROP_LEVER, &["fall", "off", "original", "authored"]) {
            Some(mercs_campaign::ruleset::SpawnDrop::Fall)
        } else if is(SPAWN_DROP_LEVER, &["support", "on", "ground"]) {
            Some(mercs_campaign::ruleset::SpawnDrop::OnSupport)
        } else {
            None
        },
        // Both ways (wave 5's G11): `every` (or `all`, `before`, `off`) the
        // jump gate asked of every class, this project's before; `mechs`
        // (or `mech`, `on`, `recovered`) of a Mech alone.
        manoeuvre_gate: if is(MANOEUVRE_GATE_LEVER, &["every", "all", "before", "off"]) {
            Some(mercs_campaign::ruleset::ManoeuvreGate::Every)
        } else if is(MANOEUVRE_GATE_LEVER, &["mechs", "mech", "on", "recovered"]) {
            Some(mercs_campaign::ruleset::ManoeuvreGate::Mechs)
        } else {
            None
        },
        // Both ways (wave 5's R10): `recovered` (or `classic`, `off`,
        // `original`) the original's pass; `round` (or `on`) Enhanced's.
        ai_steering: if is(
            AI_STEERING_LEVER,
            &["recovered", "classic", "off", "original"],
        ) {
            Some(mercs_campaign::ruleset::AiSteering::Recovered)
        } else if is(AI_STEERING_LEVER, &["round", "on"]) {
            Some(mercs_campaign::ruleset::AiSteering::Round)
        } else {
            None
        },
        // Both ways (wave 5's G12): `authored` (or `before`, `off`,
        // `original`) the mission tables as authored; `corrected` (or `on`)
        // repaired, the rule before `RULE` 144; `closed` (or `classic`,
        // `enhanced`) repaired with gra5's protect closed (`RULE` 144, both
        // columns).
        objective_repairs: if is(
            OBJECTIVE_REPAIRS_LEVER,
            &["authored", "before", "off", "original"],
        ) {
            Some(mercs_campaign::ruleset::ObjectiveRepairs::Authored)
        } else if is(OBJECTIVE_REPAIRS_LEVER, &["corrected", "on", "repaired"]) {
            Some(mercs_campaign::ruleset::ObjectiveRepairs::Corrected)
        } else if is(OBJECTIVE_REPAIRS_LEVER, &["closed", "classic", "enhanced"]) {
            Some(mercs_campaign::ruleset::ObjectiveRepairs::Closed)
        } else {
            None
        },
        // Both ways (wave 5's R11): `authored` (or `classic`, `inside`,
        // `original`, `off`) where the marker put it; `beside` (or `on`)
        // beside the building.
        spawn_placement: if is(
            SPAWN_PLACEMENT_LEVER,
            &["authored", "classic", "inside", "original", "off"],
        ) {
            Some(mercs_campaign::ruleset::SpawnPlacement::Authored)
        } else if is(SPAWN_PLACEMENT_LEVER, &["beside", "on", "clear"]) {
            Some(mercs_campaign::ruleset::SpawnPlacement::Beside)
        } else {
            None
        },
        // The same lever (wave 5's R12): `beside` R11's start beside a
        // building alone; `clear` a start inside any geometry clear of it,
        // the fighters as authored; `on` that and a fighter inside scenery
        // on ground it takes off from cleanly, the columns' (R18d). And
        // MERCS_FIGHTER_START (R18d), under any but `beside`: `authored`
        // (or `original`, `inside`, `off`) R12's rule with the fighters as
        // authored, `clear` (or `on`, `moved`) the columns'.
        spawn_clear: if is(SPAWN_PLACEMENT_LEVER, &["beside"]) {
            Some(mercs_campaign::ruleset::SpawnClear::Buildings)
        } else if is(
            FIGHTER_START_LEVER,
            &["authored", "original", "inside", "off"],
        ) {
            Some(mercs_campaign::ruleset::SpawnClear::Geometry)
        } else if is(FIGHTER_START_LEVER, &["clear", "on", "moved"])
            || is(SPAWN_PLACEMENT_LEVER, &["on"])
        {
            Some(mercs_campaign::ruleset::SpawnClear::Fighters)
        } else if is(SPAWN_PLACEMENT_LEVER, &["clear"]) {
            Some(mercs_campaign::ruleset::SpawnClear::Geometry)
        } else {
            None
        },
        // Three ways (wave 5's R12 follow-up and R15): `anywhere` (or
        // `original`, `off`) both builds' jump; `exact` (or `forecast`,
        // `open`, its word before R15) not into a gap it cannot turn in by
        // R12's forecast; `probe` (or `cheap`, `on`) the same by R15's cheap
        // test.
        jump_landing: if is(AI_JUMP_LEVER, &["anywhere", "original", "off"]) {
            Some(mercs_campaign::ruleset::JumpLanding::Anywhere)
        } else if is(AI_JUMP_LEVER, &["exact", "forecast", "open"]) {
            Some(mercs_campaign::ruleset::JumpLanding::Open)
        } else if is(AI_JUMP_LEVER, &["probe", "cheap", "on"]) {
            Some(mercs_campaign::ruleset::JumpLanding::Probed)
        } else {
            None
        },
        // Both ways (wave 5's R11): `centre` (or `center`, `original`,
        // `recovered`, `off`) toward the obstacle's centre; `clear` (or
        // `on`) the clear side.
        obstacle_side: if is(
            AI_SIDE_LEVER,
            &["centre", "center", "original", "recovered", "off"],
        ) {
            Some(mercs_campaign::ruleset::ObstacleSide::Centre)
        } else if is(AI_SIDE_LEVER, &["clear", "on"]) {
            Some(mercs_campaign::ruleset::ObstacleSide::Clear)
        } else {
            None
        },
        // Both ways (wave 5's W15): `before` (or `off`, `kept`) a destroyed
        // static still swept and stood on and an overhang stood on, this
        // project's before; `recovered` (or `on`) both builds'.
        world_collision: if is(WORLD_COLLISION_LEVER, &["before", "off", "kept"]) {
            Some(mercs_campaign::ruleset::WorldCollision::Before)
        } else if is(WORLD_COLLISION_LEVER, &["recovered", "on"]) {
            Some(mercs_campaign::ruleset::WorldCollision::Recovered)
        } else {
            None
        },
        // Both ways (R11's follow-up): `handed` (or `recovered`, `original`,
        // `off`) the steering handed back as soon as the way ahead clears;
        // `held` (or `on`) the course held while the goal is blocked.
        ai_hold: if is(AI_HOLD_LEVER, &["handed", "recovered", "original", "off"]) {
            Some(mercs_campaign::ruleset::AiHold::HandedBack)
        } else if is(AI_HOLD_LEVER, &["held", "on"]) {
            Some(mercs_campaign::ruleset::AiHold::Held)
        } else {
            None
        },
        // Both ways (R11's second follow-up): `centre` (or `center`,
        // `recovered`, `original`, `off`) every probe from the actor's centre;
        // `short` (or `on`) past a short actor's size.
        ai_reach: if is(
            AI_REACH_LEVER,
            &["centre", "center", "recovered", "original", "off"],
        ) {
            Some(mercs_campaign::ruleset::AiReach::FromCentre)
        } else if is(AI_REACH_LEVER, &["short", "on"]) {
            Some(mercs_campaign::ruleset::AiReach::WhereShort)
        } else {
            None
        },
        // Both ways (D9): `delivered` (or `before`, `on`) a splash's heat
        // into the struck Mech's, this project's rule before; `unread` (or
        // `recovered`, `original`, `off`) both builds'.
        splash_heat: if is(SPLASH_HEAT_LEVER, &["delivered", "before", "on"]) {
            Some(mercs_campaign::ruleset::SplashHeat::Delivered)
        } else if is(
            SPLASH_HEAT_LEVER,
            &["unread", "recovered", "original", "off"],
        ) {
            Some(mercs_campaign::ruleset::SplashHeat::Unread)
        } else {
            None
        },
        // Both ways (G13): `pending` (or `before`, `off`) a record that bound
        // nothing kept pending; `recovered` (or `original`, `on`) answered as
        // both builds.
        unbound_targets: if is(UNBOUND_TARGETS_LEVER, &["pending", "before", "off"]) {
            Some(mercs_campaign::ruleset::UnboundTargets::Pending)
        } else if is(UNBOUND_TARGETS_LEVER, &["recovered", "original"]) {
            Some(mercs_campaign::ruleset::UnboundTargets::Recovered)
        } else if is(UNBOUND_TARGETS_LEVER, &["corrected", "on"]) {
            Some(mercs_campaign::ruleset::UnboundTargets::Corrected)
        } else {
            None
        },
        // Both ways (R13): `update` (or `before`, `original`, `off`) the
        // controller's 300 a tick; `rate` (or `on`) the craft's climb rate.
        craft_climb: if is(CRAFT_CLIMB_LEVER, &["update", "before", "original", "off"]) {
            Some(mercs_campaign::ruleset::CraftClimb::PerUpdate)
        } else if is(CRAFT_CLIMB_LEVER, &["rate", "on"]) {
            Some(mercs_campaign::ruleset::CraftClimb::AtItsRate)
        } else {
            None
        },
        // `held` (or `before`, `original`, `off`) a waiting fighter stands
        // still; `fighters` the fighters alone circle; `circle` (or
        // `aerodynes`) the fighters and the aerodyne DropShips, R13's;
        // `clear` and a fighter only where its ring is clear, climbing
        // straight up to it, R18's; `climb` (or `climb-out`, `on`) and it
        // climbs out along its ring, R18b's.
        craft_patrol: if is(CRAFT_PATROL_LEVER, &["held", "before", "original", "off"]) {
            Some(mercs_campaign::ruleset::CraftPatrol::Held)
        } else if is(CRAFT_PATROL_LEVER, &["fighters"]) {
            Some(mercs_campaign::ruleset::CraftPatrol::Circle)
        } else if is(CRAFT_PATROL_LEVER, &["circle", "aerodynes"]) {
            Some(mercs_campaign::ruleset::CraftPatrol::Aerodynes)
        } else if is(CRAFT_PATROL_LEVER, &["clear"]) {
            Some(mercs_campaign::ruleset::CraftPatrol::Clear)
        } else if is(CRAFT_PATROL_LEVER, &["climb", "climb-out", "on"]) {
            Some(mercs_campaign::ruleset::CraftPatrol::ClimbOut)
        } else {
            None
        },
        // `cached` (or `before`, `original`, `off`) both builds' refresh;
        // `prompt` (or `on`) the player's cadence for a flying craft.
        craft_course: if is(CRAFT_COURSE_LEVER, &["cached", "before", "original", "off"]) {
            Some(mercs_campaign::ruleset::CraftCourse::Cached)
        } else if is(CRAFT_COURSE_LEVER, &["prompt", "on"]) {
            Some(mercs_campaign::ruleset::CraftCourse::Prompt)
        } else {
            None
        },
        // Both ways (R14): `before` (or `unconverted`, `off`) the archive's
        // slot turned by the scene's heading, the misread; `scene` (or
        // `authored`, `on`) every member where both builds put it.
        formation_frame: if is(FORMATION_FRAME_LEVER, &["before", "unconverted", "off"]) {
            Some(mercs_campaign::ruleset::FormationFrame::Unconverted)
        } else if is(FORMATION_FRAME_LEVER, &["scene", "authored", "on"]) {
            Some(mercs_campaign::ruleset::FormationFrame::Scene)
        } else {
            None
        },
        // Either name (D10b): the new one first.
        flamer_heat_cap: flamer_heat_cap_lever(
            var(TARGET_HEAT_CAP_LEVER)
                .or_else(|| var(FLAMER_HEAT_CAP_LEVER))
                .as_deref(),
        ),
        // Three ways (R15, R15s): `held` (or `original`, `off`) bet2's tank
        // held in its fight, both builds'; `ordered` on its way as its orders
        // send it, holding fire (R15's); `fighting` (or `on`) on its way,
        // its turret on its attacker.
        tank_drive: if is(TANK_DRIVE_LEVER, &["held", "original", "off"]) {
            Some(mercs_campaign::ruleset::TankDrive::Held)
        } else if is(TANK_DRIVE_LEVER, &["ordered"]) {
            Some(mercs_campaign::ruleset::TankDrive::Ordered)
        } else if is(TANK_DRIVE_LEVER, &["fighting"]) {
            Some(mercs_campaign::ruleset::TankDrive::Fighting)
        } else if is(TANK_DRIVE_LEVER, &["armed", "on"]) {
            Some(mercs_campaign::ruleset::TankDrive::Armed)
        } else if is(TANK_DRIVE_LEVER, &["split"]) {
            Some(mercs_campaign::ruleset::TankDrive::Split)
        } else if is(TANK_DRIVE_LEVER, &["classic"]) {
            Some(mercs_campaign::ruleset::Rules::CLASSIC.tank_drive)
        } else {
            tank_ration(var(TANK_DRIVE_LEVER).as_deref())
                .map(mercs_campaign::ruleset::TankDrive::Rationed)
        },
        // R15, R15r, R15s: `authored` (or `original`, `off`) bet2's tank on
        // its chassis' armour; `doubled` twice that (R15's first build); `on`
        // the column's; `rear:<k>` its rear as its front, k times; a whole
        // number from 2 to 127 that many times front and rear.
        tank_armour: tank_armour_lever(var(TANK_ARMOUR_LEVER).as_deref()),
        // Both ways (R16): `authored` (or `original`, `off`) lut4's ravine
        // group as both builds hold it; `sighted` (or `on`) it wakes on sight.
        held_wake: if is(HELD_WAKE_LEVER, &["authored", "original", "off"]) {
            Some(mercs_campaign::ruleset::HeldWake::Authored)
        } else if is(HELD_WAKE_LEVER, &["sighted", "on"]) {
            Some(mercs_campaign::ruleset::HeldWake::Sighted)
        } else {
            None
        },
        // Both ways (R16): `authored` (or `original`, `off`) wol1's
        // defenders as both builds send them; `engaged` (or `on`) each
        // sights the rescue helicopter.
        craft_defence: if is(CRAFT_DEFENCE_LEVER, &["authored", "original", "off"]) {
            Some(mercs_campaign::ruleset::CraftDefence::Authored)
        } else if is(CRAFT_DEFENCE_LEVER, &["engaged", "on"]) {
            Some(mercs_campaign::ruleset::CraftDefence::Engaged)
        } else {
            None
        },
        // Both ways (G15r): `authored` (or `before`, `off`, `original`) the
        // mission tables' dependencies as authored; `corrected` (or `on`)
        // repaired.
        dependency_repairs: if is(
            DEPENDENCY_REPAIRS_LEVER,
            &["authored", "before", "off", "original"],
        ) {
            Some(mercs_campaign::ruleset::DependencyRepairs::Authored)
        } else if is(DEPENDENCY_REPAIRS_LEVER, &["corrected", "on", "repaired"]) {
            Some(mercs_campaign::ruleset::DependencyRepairs::Corrected)
        } else {
            None
        },
        // R17: `original` (or `off`, `before`) spa3 at both builds' pace;
        // `ground` (or `on`) the column's; a whole number from 2 to 99 that
        // share of both builds' speed.
        spa3_pace: spa3_pace_lever(var(SPA3_PACE_LEVER).as_deref()),
        // R18: `nose` (or `before`, `original`, `off`) a class 8 craft's
        // smoke ahead of its root, this project's misread; `engines` (or
        // `aft`, `on`) behind it, both builds'.
        craft_trail: if is(CRAFT_TRAIL_LEVER, &["nose", "before", "original", "off"]) {
            Some(mercs_campaign::ruleset::CraftTrail::Nose)
        } else if is(CRAFT_TRAIL_LEVER, &["engines", "aft", "on"]) {
            Some(mercs_campaign::ruleset::CraftTrail::Engines)
        } else {
            None
        },
        // R19: `aimed` (or `before`, `reticle`) the stand-in, the player
        // attacking what lay under his reticle on a tick he fired; `struck`
        // (or `on`, `original`) both builds' mark.
        player_attack: if is(PLAYER_ATTACK_LEVER, &["aimed", "before", "reticle"]) {
            Some(mercs_campaign::ruleset::PlayerAttack::Aimed)
        } else if is(PLAYER_ATTACK_LEVER, &["struck", "on", "original"]) {
            Some(mercs_campaign::ruleset::PlayerAttack::Struck)
        } else {
            None
        },
        // R15t: `authored` (or `original`, `off`, `flee`) both builds'
        // withdrawal; `never` (or `on`, `stay`) bet2's LBTs stay.
        lbt_flee: if is(LBT_FLEE_LEVER, &["authored", "original", "off", "flee"]) {
            Some(mercs_campaign::ruleset::LbtFlee::Authored)
        } else if is(LBT_FLEE_LEVER, &["never", "on", "stay"]) {
            Some(mercs_campaign::ruleset::LbtFlee::Never)
        } else {
            None
        },
        // R17b: `one` (or `1g`, `before`, `off`) the 1 g throw on every
        // map; `map` (or `original`, `on`) both builds' map gravity.
        debris_gravity: if is(DEBRIS_GRAVITY_LEVER, &["one", "1g", "before", "off"]) {
            Some(mercs_campaign::ruleset::DebrisGravity::OneG)
        } else if is(DEBRIS_GRAVITY_LEVER, &["map", "original", "on"]) {
            Some(mercs_campaign::ruleset::DebrisGravity::Map)
        } else {
            None
        },
        // R19s: `before` (or `off`, `neither`) the entry writes neither;
        // `both` (or `on`, `original`) both builds' two writes.
        entry_flags: if is(ENTRY_FLAGS_LEVER, &["before", "off", "neither"]) {
            Some(mercs_campaign::ruleset::EntryFlags::Before)
        } else if is(ENTRY_FLAGS_LEVER, &["both", "on", "original"]) {
            Some(mercs_campaign::ruleset::EntryFlags::BothBuilds)
        } else {
            None
        },
        // R17c: `through` (or `original`, `before`, `off`) both builds' rise
        // through a roof; `bounce` (or `bounces`, `roof`, `on`) the owner's
        // bounce off it.
        debris_roof: if is(DEBRIS_ROOF_LEVER, &["through", "original", "before", "off"]) {
            Some(mercs_campaign::ruleset::DebrisRoof::Through)
        } else if is(DEBRIS_ROOF_LEVER, &["bounce", "bounces", "roof", "on"]) {
            Some(mercs_campaign::ruleset::DebrisRoof::Bounces)
        } else {
            None
        },
        // `recovered` (or `original`, `classic`, `off`) the records as
        // recovered; `retimed` the owner's retiming of the Gauss rifles,
        // PPCs and autocannons (Enhanced's before RULE 96); `rebalanced` the
        // balance pass over it (ADR 0176; Enhanced's before RULE 103);
        // `ranged` (or `range`, `on`) the range pass over that (ADR 0205).
        weapon_pace: if is(
            WEAPON_PACE_LEVER,
            &["recovered", "original", "classic", "off"],
        ) {
            Some(mercs_campaign::ruleset::WeaponPace::Recovered)
        } else if is(WEAPON_PACE_LEVER, &["retimed"]) {
            Some(mercs_campaign::ruleset::WeaponPace::Retimed)
        } else if is(WEAPON_PACE_LEVER, &["rebalanced"]) {
            Some(mercs_campaign::ruleset::WeaponPace::Rebalanced)
        } else if is(WEAPON_PACE_LEVER, &["ranged", "range", "on"]) {
            Some(mercs_campaign::ruleset::WeaponPace::Ranged)
        } else {
            None
        },
        // `bare` (or `original`, `classic`, `off`) the roofs as authored;
        // `raised` (or `on`) the owner's tiers.
        roof_tiers: if is(ROOF_TIERS_LEVER, &["bare", "original", "classic", "off"]) {
            Some(mercs_campaign::ruleset::RoofTiers::Bare)
        } else if is(ROOF_TIERS_LEVER, &["raised", "on"]) {
            Some(mercs_campaign::ruleset::RoofTiers::Raised)
        } else {
            None
        },
        // `recovered` (or `original`, `classic`, `off`) the original's drop
        // off an edge; `pushed` (or `clear`, `on`) the owner's push out from
        // the face.
        walkoff_push: if is(
            WALKOFF_PUSH_LEVER,
            &["recovered", "original", "classic", "off"],
        ) {
            Some(mercs_campaign::ruleset::WalkOffPush::Recovered)
        } else if is(WALKOFF_PUSH_LEVER, &["pushed", "clear", "on"]) {
            Some(mercs_campaign::ruleset::WalkOffPush::Clear)
        } else {
            None
        },
        // `crawl` (or `original`, `classic`, `off`) the original's crawl
        // after a miss; `let-go` (or `letgo`, `on`) the owner's let-go.
        missile_let_go: if is(
            MISSILE_LET_GO_LEVER,
            &["crawl", "original", "classic", "off"],
        ) {
            Some(mercs_campaign::ruleset::MissileLetGo::Crawl)
        } else if is(MISSILE_LET_GO_LEVER, &["let-go", "letgo", "on"]) {
            Some(mercs_campaign::ruleset::MissileLetGo::LetGo)
        } else {
            None
        },
        // `salted` (or `off`) the roll from the tick this project used
        // before; `drawn` (or `original`, `classic`, `on`) the original's
        // draw off the shared stream.
        torso_draw: if is(TORSO_DRAW_LEVER, &["salted", "off"]) {
            Some(mercs_campaign::ruleset::TorsoDraw::Salted)
        } else if is(TORSO_DRAW_LEVER, &["drawn", "original", "classic", "on"]) {
            Some(mercs_campaign::ruleset::TorsoDraw::Drawn)
        } else {
            None
        },
        // `fire` (or `original`, `classic`, `off`) both builds' rule, the
        // weapon firing on from where its part was; `destroyed` (or `on`)
        // the owner's, the weapon going with the part.
        thrown_muzzles: if is(
            THROWN_MUZZLES_LEVER,
            &["fire", "fire-on", "original", "classic", "off"],
        ) {
            Some(mercs_campaign::ruleset::ThrownMuzzles::FireOn)
        } else if is(THROWN_MUZZLES_LEVER, &["destroyed", "destroy", "on"]) {
            Some(mercs_campaign::ruleset::ThrownMuzzles::Destroyed)
        } else {
            None
        },
        // `stand-in` (or `original`, `classic`, `off`) the rule before RULE
        // 97, the stand-in height; `borrowed` (or `on`) the owner's, the
        // side pair's muzzle or the aim node.
        missing_muzzles: if is(
            MISSING_MUZZLES_LEVER,
            &["stand-in", "standin", "original", "classic", "off"],
        ) {
            Some(mercs_campaign::ruleset::MissingMuzzles::StandIn)
        } else if is(MISSING_MUZZLES_LEVER, &["borrowed", "borrow", "on"]) {
            Some(mercs_campaign::ruleset::MissingMuzzles::Borrowed)
        } else {
            None
        },
        // `first` (or `first-match`, `before`, `off`) the rule before RULE
        // 98, the first location holding a weapon's code; `original` (or
        // `last`, `classic`, `on`) both builds' join, both columns'.
        mek_join: if is(MEK_JOIN_LEVER, &["first", "first-match", "before", "off"]) {
            Some(mercs_campaign::ruleset::MekJoin::FirstMatch)
        } else if is(MEK_JOIN_LEVER, &["original", "last", "classic", "on"]) {
            Some(mercs_campaign::ruleset::MekJoin::Original)
        } else {
            None
        },
        // `level` (or `original`, `classic`, `off`) the rule before RULE 99,
        // no pull; `pulled` (or `on`) the owner's, gravity's pull along the
        // heading's slope.
        slope_pull: if is(SLOPE_PULL_LEVER, &["level", "original", "classic", "off"]) {
            Some(mercs_campaign::ruleset::SlopePull::Level)
        } else if is(SLOPE_PULL_LEVER, &["pulled", "pull", "on"]) {
            Some(mercs_campaign::ruleset::SlopePull::Pulled)
        } else {
            None
        },
        // `pursuit` (or `original`, `classic`, `off`) the original's
        // pursuit of a guided missile's target; `lead` (or `led`, `on`) the
        // owner's lead.
        missile_lead: if is(
            MISSILE_LEAD_LEVER,
            &["pursuit", "original", "classic", "off"],
        ) {
            Some(mercs_campaign::ruleset::MissileLead::Pursuit)
        } else if is(MISSILE_LEAD_LEVER, &["lead", "led", "on"]) {
            Some(mercs_campaign::ruleset::MissileLead::Lead)
        } else {
            None
        },
        // `shared` (or `original`, `classic`, `off`) the original's one
        // crowd of bursts for every launcher; `launcher` (or
        // `per-launcher`, `on`) each launcher's own.
        splash_crowd: if is(
            SPLASH_CROWD_LEVER,
            &["shared", "original", "classic", "off"],
        ) {
            Some(mercs_campaign::ruleset::SplashCrowd::Shared)
        } else if is(SPLASH_CROWD_LEVER, &["launcher", "per-launcher", "on"]) {
            Some(mercs_campaign::ruleset::SplashCrowd::PerLauncher)
        } else {
            None
        },
        // `world` (or `original`, `off`) both builds' world box round a
        // standing turned box; `own` (or `own-frame`, `drawn`, `on`) its own
        // frame's box.
        turned_boxes: if is(TURNED_BOXES_LEVER, &["world", "original", "off"]) {
            Some(mercs_campaign::ruleset::TurnedBoxes::World)
        } else if is(TURNED_BOXES_LEVER, &["own", "own-frame", "drawn", "on"]) {
            Some(mercs_campaign::ruleset::TurnedBoxes::OwnFrame)
        } else {
            None
        },
        // `plane` (or `original`, `classic`, `off`) both builds' floor plane
        // under a shot with nothing in band; `relief` (or `on`) the relief
        // under it.
        shot_ground: if is(SHOT_GROUND_LEVER, &["plane", "original", "classic", "off"]) {
            Some(mercs_campaign::ruleset::ShotGround::Plane)
        } else if is(SHOT_GROUND_LEVER, &["relief", "on"]) {
            Some(mercs_campaign::ruleset::ShotGround::Relief)
        } else {
            None
        },
        // `plane` (or `original`, `classic`, `off`) both builds' floor plane
        // under an actor with nothing in band; `relief` (or `on`) the relief
        // under it.
        actor_ground: if is(ACTOR_GROUND_LEVER, &["plane", "original", "classic", "off"]) {
            Some(mercs_campaign::ruleset::ActorGround::Plane)
        } else if is(ACTOR_GROUND_LEVER, &["relief", "on"]) {
            Some(mercs_campaign::ruleset::ActorGround::Relief)
        } else {
            None
        },
        // `authored` (or `original`, `off`) every chassis's root as the
        // archive has it; `origin` (or `on`) the DropShip emplacement's on
        // its origin.
        chassis_roots: if is(CHASSIS_ROOTS_LEVER, &["authored", "original", "off"]) {
            Some(mercs_campaign::ruleset::ChassisRoots::Authored)
        } else if is(CHASSIS_ROOTS_LEVER, &["origin", "on"]) {
            Some(mercs_campaign::ruleset::ChassisRoots::OnOrigin)
        } else {
            None
        },
        // `held` (or `kept`, `off`) the state entry as this project ran it
        // before `RULE` 107; `recovered` (or `on`) both builds'.
        state_entry: if is(AI_ENTRY_LEVER, &["held", "kept", "off"]) {
            Some(mercs_campaign::ruleset::StateEntry::Held)
        } else if is(AI_ENTRY_LEVER, &["recovered", "on"]) {
            Some(mercs_campaign::ruleset::StateEntry::Recovered)
        } else {
            None
        },
        // `authored` (or `original`, `off`) the floating sheets where the
        // archive places them, the rule before `RULE` 108; `down` (or
        // `set-down`, `on`) set down onto their floor.
        sheet_floats: if is(SHEET_FLOATS_LEVER, &["authored", "original", "off"]) {
            Some(mercs_campaign::ruleset::SheetFloats::Authored)
        } else if is(SHEET_FLOATS_LEVER, &["down", "set-down", "on"]) {
            Some(mercs_campaign::ruleset::SheetFloats::SetDown)
        } else {
            None
        },
        // `authored` (or `original`, `off`) every path task where its path
        // puts it, the rule before `RULE` 109; `held` (or `on`) a flying
        // one held over the terrain under it.
        path_clearance: if is(PATH_CLEARANCE_LEVER, &["authored", "original", "off"]) {
            Some(mercs_campaign::ruleset::PathClearance::Authored)
        } else if is(PATH_CLEARANCE_LEVER, &["held", "on"]) {
            Some(mercs_campaign::ruleset::PathClearance::Held)
        } else {
            None
        },
        // `before` (or `original`, `classic`, `off`) both builds' rest, the
        // rule before `RULE` 110; `settled` (or `on`) a pinned actor on the
        // plane and an emplacement on its surface.
        actor_rest: if is(ACTOR_REST_LEVER, &["before", "original", "classic", "off"]) {
            Some(mercs_campaign::ruleset::ActorRest::Before)
        } else if is(ACTOR_REST_LEVER, &["settled", "on"]) {
            Some(mercs_campaign::ruleset::ActorRest::Settled)
        } else {
            None
        },
        // `recovered` (or `original`, `classic`, `off`) both builds' seeker,
        // the rule before `RULE` 111; `sluggish` (or `on`) every guided shot
        // but a Streak's turning less sharply.
        missile_agility: if is(
            MISSILE_AGILITY_LEVER,
            &["recovered", "original", "classic", "off"],
        ) {
            Some(mercs_campaign::ruleset::MissileAgility::Recovered)
        } else if is(MISSILE_AGILITY_LEVER, &["sluggish", "on"]) {
            Some(mercs_campaign::ruleset::MissileAgility::Sluggish)
        } else {
            None
        },
        // `absent` (or `off`) the rule before `RULE` 112, an AMS fired as a
        // gun; `recovered` (or `original`, `classic`) both builds'
        // interceptor; `tuned` (or `on`, `enhanced`) Enhanced's odds.
        anti_missile: if is(AMS_LEVER, &["absent", "off"]) {
            Some(mercs_campaign::ruleset::AntiMissile::Absent)
        } else if is(AMS_LEVER, &["recovered", "original", "classic"]) {
            Some(mercs_campaign::ruleset::AntiMissile::Recovered)
        } else if is(AMS_LEVER, &["tuned", "on", "enhanced"]) {
            Some(mercs_campaign::ruleset::AntiMissile::Tuned)
        } else {
            None
        },
        // `boxed` (or `world`, `original`, `off`) the rule before `RULE`
        // 113, both builds' world box; `drawn` (or `on`) the slender piece's
        // own triangles.
        slender_boxes: if is(SLENDER_BOXES_LEVER, &["boxed", "world", "original", "off"]) {
            Some(mercs_campaign::ruleset::SlenderBoxes::Boxed)
        } else if is(SLENDER_BOXES_LEVER, &["drawn", "on"]) {
            Some(mercs_campaign::ruleset::SlenderBoxes::Drawn)
        } else {
            None
        },
        // `authored` (or `original`, `classic`, `off`) both builds' path,
        // the rule before `RULE` 114; `relief` (or `on`) a ground vehicle
        // rests on the relief.
        path_ground: if is(
            PATH_GROUND_LEVER,
            &["authored", "original", "classic", "off"],
        ) {
            Some(mercs_campaign::ruleset::PathGround::Authored)
        } else if is(PATH_GROUND_LEVER, &["relief", "on"]) {
            Some(mercs_campaign::ruleset::PathGround::OnRelief)
        } else {
            None
        },
        // `level` (or `original`, `classic`, `off`) the integration's
        // velocity, the rule before `RULE` 115; `ground` (or `on`) a walker
        // is led by the ground's rise.
        lead_rise: if is(LEAD_RISE_LEVER, &["level", "original", "classic", "off"]) {
            Some(mercs_campaign::ruleset::LeadRise::Level)
        } else if is(LEAD_RISE_LEVER, &["ground", "on"]) {
            Some(mercs_campaign::ruleset::LeadRise::Ground)
        } else {
            None
        },
        // `charge` (or `original`, `off`) both builds' unstick, the rule
        // before `RULE` 116; `beside` (or `on`) a place beside a ground
        // vehicle's path.
        path_keep_off: if is(PATH_KEEP_OFF_LEVER, &["charge", "original", "off"]) {
            Some(mercs_campaign::ruleset::PathKeepOff::Charges)
        } else if is(PATH_KEEP_OFF_LEVER, &["beside", "on"]) {
            Some(mercs_campaign::ruleset::PathKeepOff::Beside)
        } else {
            None
        },
        // `box` (or `original`, `off`) a stripped wreck's whole box, the
        // rule before `RULE` 117; `clear` (or `on`) no target once every
        // node is thrown.
        stripped_wreck: if is(STRIPPED_WRECK_LEVER, &["box", "original", "off"]) {
            Some(mercs_campaign::ruleset::StrippedWreck::WholeBox)
        } else if is(STRIPPED_WRECK_LEVER, &["clear", "on"]) {
            Some(mercs_campaign::ruleset::StrippedWreck::NoTarget)
        } else {
            None
        },
        // `off` (or `unled`, `none`) every pilot at its target, the rule
        // before `RULE` 118; `classic` (or `bearing`) the 16-bit build's
        // leading routine, Classic's column before `RULE` 127 (the word keeps
        // its meaning, so it no longer names Classic's column); `enhanced`
        // (or `pitch`) the 8-bit build's, both columns' from 127.
        ai_lead: if is(AI_LEAD_LEVER, &["off", "unled", "none"]) {
            Some(mercs_campaign::ruleset::AiLead::Unled)
        } else if is(AI_LEAD_LEVER, &["classic", "bearing"]) {
            Some(mercs_campaign::ruleset::AiLead::Bearing)
        } else if is(AI_LEAD_LEVER, &["enhanced", "pitch"]) {
            Some(mercs_campaign::ruleset::AiLead::BearingAndPitch)
        } else {
            None
        },
        // `cursor` (or `off`, `one`) the cursor's slot only, the rule
        // before `RULE` 119; `group` (or `on`) a mode pilot's whole group.
        ai_group_fire: if is(AI_GROUP_FIRE_LEVER, &["cursor", "off", "one"]) {
            Some(mercs_campaign::ruleset::AiGroupFire::Cursor)
        } else if is(AI_GROUP_FIRE_LEVER, &["group", "on"]) {
            Some(mercs_campaign::ruleset::AiGroupFire::Group)
        } else {
            None
        },
        // `boxed` (or `world`, `original`, `off`) the rule before `RULE`
        // 120, both builds' world box; `drawn` (or `on`) the sealed piece's
        // own triangles; `5000` (or `wide`) and `lowered` drawn, at a floor
        // (`RULE` 122).
        sealed_boxes: if is(SEALED_BOXES_LEVER, &["boxed", "world", "original", "off"]) {
            Some(mercs_campaign::ruleset::SealedBoxes::Boxed)
        } else if is(
            SEALED_BOXES_LEVER,
            &["drawn", "on", "5000", "wide", "lowered"],
        ) {
            Some(mercs_campaign::ruleset::SealedBoxes::Drawn)
        } else {
            None
        },
        // `hover` (or `authored`, `original`, `classic`, `off`) both builds'
        // end, the rule before `RULE` 121 and Classic's column before 128
        // (`classic` keeps that meaning); `ground` (or `on`) a craft that
        // lands comes to rest on the ground, both columns' from 128.
        landing: if is(
            LANDING_LEVER,
            &["hover", "authored", "original", "classic", "off"],
        ) {
            Some(mercs_campaign::ruleset::Landing::Hover)
        } else if is(LANDING_LEVER, &["ground", "on"]) {
            Some(mercs_campaign::ruleset::Landing::OnGround)
        } else {
            None
        },
        // `5000` (or `wide`) `RULE` 120's floor, the rule before `RULE` 122;
        // `lowered` the lowered one. `MERCS_SEALED_BOXES`, as `RULE` 120.
        sealed_floor: if is(SEALED_BOXES_LEVER, &["5000", "wide"]) {
            Some(mercs_campaign::ruleset::SealedFloor::Wide)
        } else if is(SEALED_BOXES_LEVER, &["lowered"]) {
            Some(mercs_campaign::ruleset::SealedFloor::Lowered)
        } else {
            None
        },
        // `boxed` (or `world`, `original`, `off`) the rule before `RULE`
        // 123, both builds' world box; `drawn` (or `on`) the open piece's own
        // triangles.
        open_boxes: if is(OPEN_BOXES_LEVER, &["boxed", "world", "original", "off"]) {
            Some(mercs_campaign::ruleset::OpenBoxes::Boxed)
        } else if is(
            OPEN_BOXES_LEVER,
            &["drawn", "on", "2000", "wide", "lowered"],
        ) {
            Some(mercs_campaign::ruleset::OpenBoxes::Drawn)
        } else {
            None
        },
        // `forward` (or `off`, `charge`) the rule before `RULE` 124, the
        // charge and the unstick driving at the target; `at-once` (or
        // `reverse`, `back`, `on`, every word's meaning kept) `RULE` 124 as
        // built, reversing on the update the byte is set; `cycle` (or
        // `gait`, `original`) the original's, reversing once the walk cycle
        // reaches its reverse node (`RULE` 130).
        ai_backoff: if is(AI_BACKOFF_LEVER, &["forward", "off", "charge"]) {
            Some(mercs_campaign::ruleset::AiBackoff::Forward)
        } else if is(
            AI_BACKOFF_LEVER,
            &["at-once", "atonce", "now", "reverse", "back", "on"],
        ) {
            Some(mercs_campaign::ruleset::AiBackoff::Reverse)
        } else if is(AI_BACKOFF_LEVER, &["cycle", "gait", "original"]) {
            Some(mercs_campaign::ruleset::AiBackoff::Cycle)
        } else {
            None
        },
        // `flat` (or `off`, `default`) the rule before `RULE` 125, 15,000
        // for every actor; `record` (or `pilot`, `on`) the original's.
        ai_standoff: if is(AI_STANDOFF_LEVER, &["flat", "off", "default"]) {
            Some(mercs_campaign::ruleset::AiStandoff::Flat)
        } else if is(AI_STANDOFF_LEVER, &["record", "pilot", "on"]) {
            Some(mercs_campaign::ruleset::AiStandoff::Record)
        } else {
            None
        },
        // `straight` (or `original`, `classic`, `off`) both builds' line, the
        // rule before `RULE` 126; `routed` (or `route`, `on`) a craft the route
        // table names flies its waypoints.
        craft_routes: if is(
            CRAFT_ROUTES_LEVER,
            &["straight", "original", "classic", "off"],
        ) {
            Some(mercs_campaign::ruleset::CraftRoutes::Straight)
        } else if is(CRAFT_ROUTES_LEVER, &["routed", "route", "on"]) {
            Some(mercs_campaign::ruleset::CraftRoutes::Routed)
        } else {
            None
        },
        // `walk` (or `one`, `before`, `off`) one weapon a press, the rule
        // before `RULE` 129; `sweep` every ready weapon of the group, `RULE`
        // 129's Classic; `cursor` (or `original`) the sweep with the
        // original's chain trigger and one cursor, `RULE` 133's; `toggle`
        // (or `march`, `chain`, `classic`, `on`) 133's with a group key
        // following the chain fire and group fire toggle, `RULE` 134's;
        // `groups` (or `group`, `each`, `mw5`) the walk with a fire mode a
        // weapon group, `RULE` 135's Enhanced, as flown to 136; `together`
        // (or `both`, `held`, `all`) those modes with every held group key
        // firing its own group, `RULE` 137's Enhanced, as flown to 141;
        // `shared` (or `sets`, `grid`, `mwo`) those keys with a weapon in
        // several groups or none, `RULE` 142's Enhanced; `walk` (or `mech`) is
        // the one toggle for the whole Mech, as Enhanced flew it to 134.
        group_keys: if is(GROUP_KEYS_LEVER, &["walk", "one", "before", "off", "mech"]) {
            Some(mercs_campaign::ruleset::GroupKeys::Walk)
        } else if is(GROUP_KEYS_LEVER, &["sweep"]) {
            Some(mercs_campaign::ruleset::GroupKeys::Sweep)
        } else if is(GROUP_KEYS_LEVER, &["cursor", "original"]) {
            Some(mercs_campaign::ruleset::GroupKeys::Cursor)
        } else if is(
            GROUP_KEYS_LEVER,
            &["toggle", "march", "chain", "classic", "on"],
        ) {
            Some(mercs_campaign::ruleset::GroupKeys::Toggle)
        } else if is(GROUP_KEYS_LEVER, &["groups", "group", "each", "mw5"]) {
            Some(mercs_campaign::ruleset::GroupKeys::Groups)
        } else if is(GROUP_KEYS_LEVER, &["together", "both", "held", "all"]) {
            Some(mercs_campaign::ruleset::GroupKeys::Together)
        } else if is(GROUP_KEYS_LEVER, &["shared", "sets", "grid", "mwo"]) {
            Some(mercs_campaign::ruleset::GroupKeys::Shared)
        } else {
            None
        },
        // `2000` (or `wide`) `RULE` 123's floor, the rule before `RULE` 131;
        // `lowered` the lowered one. `MERCS_OPEN_BOXES`, as `RULE` 123.
        open_floor: if is(OPEN_BOXES_LEVER, &["2000", "wide"]) {
            Some(mercs_campaign::ruleset::OpenFloor::Wide)
        } else if is(OPEN_BOXES_LEVER, &["lowered"]) {
            Some(mercs_campaign::ruleset::OpenFloor::Lowered)
        } else {
            None
        },
        // `drawn` (or `before`, `off`) the drawn piece, the rule before
        // `RULE` 132; `boxed` (or `box`, `original`, `classic`, `on`) its old
        // box.
        open_probe: if is(OPEN_PROBE_LEVER, &["drawn", "before", "off"]) {
            Some(mercs_campaign::ruleset::OpenProbe::Drawn)
        } else if is(
            OPEN_PROBE_LEVER,
            &["boxed", "box", "original", "classic", "on"],
        ) {
            Some(mercs_campaign::ruleset::OpenProbe::Boxed)
        } else {
            None
        },
        // `off` (or `kept`, `keep`, `before`) a net game's bot keeps its
        // target, the rule before `RULE` 136; `pilot` (or `pilots`, `turn`,
        // `on`) it turns on the pilot who hits it.
        bot_react: if is(BOT_REACT_LEVER, &["off", "kept", "keep", "before"]) {
            Some(mercs_campaign::ruleset::BotReact::Kept)
        } else if is(BOT_REACT_LEVER, &["pilot", "pilots", "turn", "on"]) {
            Some(mercs_campaign::ruleset::BotReact::Pilot)
        } else {
            None
        },
        // `one` (or `single`, `off`, `before`, `original`) a
        // machine gun's one round a unit, the rule before `RULE` 138;
        // `three` (or `tracers`, `triple`, `on`) its three.
        machine_gun_rounds: if is(
            MG_ROUNDS_LEVER,
            &["one", "single", "off", "before", "original", "classic"],
        ) {
            Some(mercs_campaign::ruleset::MachineGunRounds::One)
        } else if is(MG_ROUNDS_LEVER, &["cycle"]) {
            Some(mercs_campaign::ruleset::MachineGunRounds::Cycle)
        } else if is(MG_ROUNDS_LEVER, &["three", "tracers", "triple", "on"]) {
            Some(mercs_campaign::ruleset::MachineGunRounds::Three)
        } else {
            None
        },
        // `off` (or `classic`, `none`, `before`, `original`) no hovercraft
        // seat strafes, the rule before `RULE` 143; `strafe` (or `on`,
        // `enhanced`) the sideways drive.
        hover_strafe: if is(
            HOVER_STRAFE_LEVER,
            &["off", "classic", "none", "before", "original"],
        ) {
            Some(mercs_campaign::ruleset::HoverStrafe::Off)
        } else if is(HOVER_STRAFE_LEVER, &["strafe", "on", "enhanced"]) {
            Some(mercs_campaign::ruleset::HoverStrafe::Strafe)
        } else {
            None
        },
        // `off` (or `classic`, `none`, `before`, `original`) nothing keeps
        // craft apart but their spheres, the rule before `RULE` 145; `kept`
        // (or `on`, `enhanced`) a fighter gives way to its flight.
        craft_spacing: if is(
            CRAFT_SPACING_LEVER,
            &["off", "classic", "none", "before", "original"],
        ) {
            Some(mercs_campaign::ruleset::CraftSpacing::Off)
        } else if is(CRAFT_SPACING_LEVER, &["kept", "on", "enhanced"]) {
            Some(mercs_campaign::ruleset::CraftSpacing::Kept)
        } else {
            None
        },
        // `windows` (or `before`, `titanium`, `original`) lut1scn1's Boom
        // groups at their own markers, the rule before `RULE` 146; `dos` (or
        // `bait`, `on`) on the bait, their nukes' sweep alone; `full` (or
        // `dos-full`) on the bait with the nuke effect's whole splash.
        trap_markers: if is(
            TRAP_MARKERS_LEVER,
            &["windows", "before", "titanium", "original"],
        ) {
            Some(mercs_campaign::ruleset::TrapMarkers::Windows)
        } else if is(TRAP_MARKERS_LEVER, &["dos", "bait", "on"]) {
            Some(mercs_campaign::ruleset::TrapMarkers::Dos)
        } else if is(TRAP_MARKERS_LEVER, &["full", "dos-full"]) {
            Some(mercs_campaign::ruleset::TrapMarkers::DosFull)
        } else {
            None
        },
        // `off` (or `absent`, `before`) no MASC, the rule before `RULE` 147;
        // `original` the original's; `online` (or `on`, `mwo`) MechWarrior
        // Online's; `classic` Classic's column.
        masc: if is(MASC_LEVER, &["classic"]) {
            Some(mercs_campaign::ruleset::Rules::CLASSIC.masc)
        } else if is(MASC_LEVER, &["off", "absent", "before"]) {
            Some(mercs_campaign::ruleset::Masc::Absent)
        } else if is(MASC_LEVER, &["original"]) {
            Some(mercs_campaign::ruleset::Masc::Original)
        } else if is(MASC_LEVER, &["online", "on", "mwo"]) {
            Some(mercs_campaign::ruleset::Masc::Online)
        } else {
            None
        },
        // `off` (or `absent`, `before`) no hired fighter, the rule before
        // `RULE` 149; `flown` (or `on`) him; `classic` Classic's column.
        hired_fighter: if is(HIRED_FIGHTER_LEVER, &["classic"]) {
            Some(mercs_campaign::ruleset::Rules::CLASSIC.hired_fighter)
        } else if is(HIRED_FIGHTER_LEVER, &["off", "absent", "before"]) {
            Some(mercs_campaign::ruleset::HiredFighter::Absent)
        } else if is(HIRED_FIGHTER_LEVER, &["flown", "on"]) {
            Some(mercs_campaign::ruleset::HiredFighter::Flown)
        } else {
            None
        },
        // `evades` (or `on`) he answers a craft after him and gets away from
        // anything else that shoots at him (`RULE` 150); `defends` the first
        // alone; `escort` (or `off`, `before`) nobody; `direct` (or `original`) he
        // flies at the player; `classic` Classic's column.
        hired_conduct: if is(HIRED_CONDUCT_LEVER, &["classic"]) {
            Some(mercs_campaign::ruleset::Rules::CLASSIC.hired_conduct)
        } else if is(HIRED_CONDUCT_LEVER, &["evades", "on"]) {
            Some(mercs_campaign::ruleset::HiredConduct::Evades)
        } else if is(HIRED_CONDUCT_LEVER, &["defends"]) {
            Some(mercs_campaign::ruleset::HiredConduct::Defends)
        } else if is(HIRED_CONDUCT_LEVER, &["escort", "off", "before"]) {
            Some(mercs_campaign::ruleset::HiredConduct::Escort)
        } else if is(HIRED_CONDUCT_LEVER, &["direct", "original"]) {
            Some(mercs_campaign::ruleset::HiredConduct::Direct)
        } else {
            None
        },
        // `own` (or `on`) the fighter his record names (`RULE` 150); `stuka`
        // (or `off`, `before`) the Stuka, the rule before; `classic`
        // Classic's column.
        hired_model: if is(HIRED_MODEL_LEVER, &["classic"]) {
            Some(mercs_campaign::ruleset::Rules::CLASSIC.hired_model)
        } else if is(HIRED_MODEL_LEVER, &["own", "on"]) {
            Some(mercs_campaign::ruleset::HiredModel::Own)
        } else if is(HIRED_MODEL_LEVER, &["stuka", "off", "before"]) {
            Some(mercs_campaign::ruleset::HiredModel::Stuka)
        } else {
            None
        },
        // `slot` (or `off`, `before`) the leader's selector read as world
        // slot 1, the rule before `RULE` 151; `lance` (or `on`) expanded for
        // the player's group; `every` (or `original`) for every group.
        leader_selector: if is(LEADER_SELECTOR_LEVER, &["slot", "off", "before"]) {
            Some(mercs_campaign::ruleset::LeaderSelector::WorldSlot)
        } else if is(LEADER_SELECTOR_LEVER, &["lance", "on"]) {
            Some(mercs_campaign::ruleset::LeaderSelector::PlayersGroup)
        } else if is(LEADER_SELECTOR_LEVER, &["every", "original"]) {
            Some(mercs_campaign::ruleset::LeaderSelector::EveryGroup)
        } else {
            None
        },
        // `awaited` (or `off`, `before`) the rule before `RULE` 152, `granted`
        // (or `on`) Enhanced's; `classic` Classic's column.
        craft_arrivals: if is(CRAFT_ARRIVALS_LEVER, &["classic"]) {
            Some(mercs_campaign::ruleset::Rules::CLASSIC.craft_arrivals)
        } else if is(CRAFT_ARRIVALS_LEVER, &["awaited", "off", "before"]) {
            Some(mercs_campaign::ruleset::CraftArrivals::Awaited)
        } else if is(CRAFT_ARRIVALS_LEVER, &["granted", "on"]) {
            Some(mercs_campaign::ruleset::CraftArrivals::Granted)
        } else {
            None
        },
        // `hovers` (or `off`, `before`) the rule before `RULE` 153, `crashes`
        // (or `on`) Enhanced's; `classic` Classic's column.
        engine_loss: if is(ENGINE_LOSS_LEVER, &["classic"]) {
            Some(mercs_campaign::ruleset::Rules::CLASSIC.engine_loss)
        } else if is(ENGINE_LOSS_LEVER, &["hovers", "off", "before"]) {
            Some(mercs_campaign::ruleset::EngineLoss::Hovers)
        } else if is(ENGINE_LOSS_LEVER, &["crashes", "on"]) {
            Some(mercs_campaign::ruleset::EngineLoss::Crashes)
        } else {
            None
        },
        // `titanium` (or `before`, `windows`) sol1's champions in the middle
        // of the arena, the rule before `RULE` 154; `dos` (or `caves`, `on`)
        // in their caves, both columns'.
        arena_starts: if is(ARENA_STARTS_LEVER, &["titanium", "before", "windows"]) {
            Some(mercs_campaign::ruleset::ArenaStarts::Titanium)
        } else if is(ARENA_STARTS_LEVER, &["dos", "caves", "on"]) {
            Some(mercs_campaign::ruleset::ArenaStarts::Dos)
        } else {
            None
        },
        // `isjenner` (or `before`, `original`) a Clan Jenner on the Inner
        // Sphere's chassis, the rule before `RULE` 155; `iic` (or `on`) on
        // the Jenner IIC's, both columns'.
        clan_jenner: if is(CLAN_JENNER_LEVER, &["isjenner", "before", "original"]) {
            Some(mercs_campaign::ruleset::ClanJenner::InnerSphere)
        } else if is(CLAN_JENNER_LEVER, &["iic", "on"]) {
            Some(mercs_campaign::ruleset::ClanJenner::Iic)
        } else {
            None
        },
        // `authored` (or `before`, `original`) wou1's lance with no formation,
        // the rule before `RULE` 156; `standard` (or `on`) in the one its
        // scene names, both columns'.
        scene_formations: if is(SCENE_FORMATIONS_LEVER, &["authored", "before", "original"]) {
            Some(mercs_campaign::ruleset::SceneFormations::Authored)
        } else if is(SCENE_FORMATIONS_LEVER, &["standard", "on"]) {
            Some(mercs_campaign::ruleset::SceneFormations::Standard)
        } else {
            None
        },
        // `presses` (or `off`, `before`) the rule before `RULE` 157,
        // `backs-off` (or `on`) Enhanced's; `classic` Classic's column.
        way_out: if is(WAY_OUT_LEVER, &["classic"]) {
            Some(mercs_campaign::ruleset::Rules::CLASSIC.way_out)
        } else if is(WAY_OUT_LEVER, &["presses", "off", "before"]) {
            Some(mercs_campaign::ruleset::WayOut::Presses)
        } else if is(WAY_OUT_LEVER, &["backs-off", "on"]) {
            Some(mercs_campaign::ruleset::WayOut::BacksOff)
        } else {
            None
        },
        // `alone` (or `off`, `before`) the rule before `RULE` 158, `together`
        // (or `on`) Enhanced's; `classic` Classic's column.
        wake_together: if is(WAKE_TOGETHER_LEVER, &["classic"]) {
            Some(mercs_campaign::ruleset::Rules::CLASSIC.wake_together)
        } else if is(WAKE_TOGETHER_LEVER, &["alone", "off", "before"]) {
            Some(mercs_campaign::ruleset::WakeTogether::Alone)
        } else if is(WAKE_TOGETHER_LEVER, &["together", "on"]) {
            Some(mercs_campaign::ruleset::WakeTogether::Together)
        } else {
            None
        },
        // `cold` (or `off`, `before`) the rule before `RULE` 159, `quick` (or
        // `on`) Enhanced's; `classic` Classic's column.
        quick_start: if is(QUICK_START_LEVER, &["classic"]) {
            Some(mercs_campaign::ruleset::Rules::CLASSIC.quick_start)
        } else if is(QUICK_START_LEVER, &["cold", "off", "before"]) {
            Some(mercs_campaign::ruleset::QuickStart::Cold)
        } else if is(QUICK_START_LEVER, &["quick", "on"]) {
            Some(mercs_campaign::ruleset::QuickStart::Quick)
        } else {
            None
        },
        // `whole` (or `off`, `before`) the rule before `RULE` 160, `falls`
        // (or `on`) Enhanced's; `classic` Classic's column.
        range_falloff: if is(RANGE_FALLOFF_LEVER, &["classic"]) {
            Some(mercs_campaign::ruleset::Rules::CLASSIC.range_falloff)
        } else if is(RANGE_FALLOFF_LEVER, &["whole", "off", "before"]) {
            Some(mercs_campaign::ruleset::RangeFalloff::Whole)
        } else if is(RANGE_FALLOFF_LEVER, &["falls", "on"]) {
            Some(mercs_campaign::ruleset::RangeFalloff::Falls)
        } else {
            None
        },
        // `listed` (or `off`, `before`) the rule before `RULE` 161, `long`
        // (or `on`) Enhanced's; `classic` Classic's column.
        long_fire: if is(LONG_FIRE_LEVER, &["classic"]) {
            Some(mercs_campaign::ruleset::Rules::CLASSIC.long_fire)
        } else if is(LONG_FIRE_LEVER, &["listed", "off", "before"]) {
            Some(mercs_campaign::ruleset::LongFire::Listed)
        } else if is(LONG_FIRE_LEVER, &["long", "on"]) {
            Some(mercs_campaign::ruleset::LongFire::Long)
        } else {
            None
        },
        texture_filter: var("MERCS_TEXTURE_FILTER").map(|v| {
            if v.eq_ignore_ascii_case("nearest") {
                TextureFilter::Nearest
            } else {
                TextureFilter::Linear
            }
        }),
        fades: is("MERCS_FADES", &["lookup", "classic"]).then_some(Fades::Lookup),
        eight_bit_look: var("MERCS_EIGHT_BIT").map(|v| v != "0" && !v.eq_ignore_ascii_case("off")),
        damage_shade: var("MERCS_DAMAGE_SHADE").map(|v| {
            if v.eq_ignore_ascii_case("classic") {
                DamageShade::MapsOwn
            } else {
                DamageShade::Graded
            }
        }),
        effect_depth: classic("MERCS_EFFECT_DEPTH").then_some(EffectDepth::InFront),
        death_card: classic("MERCS_DEATH_CARD").then_some(DeathCard::Fixed),
        corner_marks: classic("MERCS_CORNER_MARKS").then_some(CornerMarks::Kept),
        // Both ways: `remade` turns the new models on whatever the career
        // says, `archive` (or `classic`) off.
        mech_models: if is("MERCS_MECHS", &["remade"]) {
            Some(MechModels::Remade)
        } else if is("MERCS_MECHS", &["archive", "classic"]) {
            Some(MechModels::Archive)
        } else {
            None
        },
        // Both ways: `planted` (or `on`) plants the feet (ADR 0109),
        // `recovered` (or `original`, `classic`, `off`) plays the cycle.
        mech_gait: if is(MECH_GAIT_LEVER, &["planted", "on"]) {
            Some(mercs_campaign::ruleset::MechGait::Planted)
        } else if is(
            MECH_GAIT_LEVER,
            &["recovered", "original", "classic", "off"],
        ) {
            Some(mercs_campaign::ruleset::MechGait::Recovered)
        } else {
            None
        },
        // Both ways too: `centred` follows the aim, `level` (or `classic`)
        // keeps the original's level view and travelling reticle.
        view_pitch: if is("MERCS_VIEW_PITCH", &["centred", "centered"]) {
            Some(ViewPitch::Centred)
        } else if is("MERCS_VIEW_PITCH", &["level", "classic"]) {
            Some(ViewPitch::Level)
        } else {
            None
        },
        // Both ways: `1` (the lever's spelling since E1) or `enhanced` draws
        // the Enhanced HUD, `0` or `original` (or `classic`) the original's.
        hud: if is("MERCS_ENHANCED_HUD", &["1", "on", "enhanced"]) {
            Some(HudStyle::Enhanced)
        } else if is("MERCS_ENHANCED_HUD", &["0", "off", "original", "classic"]) {
            Some(HudStyle::Original)
        } else {
            None
        },
        // Both ways: `original` (or `classic`) the original's fan, `faces`
        // (or `enhanced`) the faces' own triangles (ADR 0045).
        world_fan: var(crate::resident_world::FAN_LEVER)
            .and_then(|v| crate::resident_world::lever_fan(&v)),
        // Both ways: `on` (or `falloff`, `enhanced`) the falloff, `off` (or
        // `box`, `original`, `classic`) the original's box (ADR 0052).
        light_law: var(crate::hardware::world::FALLOFF_LEVER)
            .and_then(|v| crate::hardware::world::lever_law(&v)),
        // Both ways (E5): `recovered` (or `on`, `classic`) the smoke and
        // fire cards as the 8-bit build draws them, `off` (or `omitted`,
        // `enhanced`) left out.
        effect_cards: var(crate::world_repair::EFFECT_CARDS_LEVER)
            .and_then(|v| crate::world_repair::lever_effect_cards(&v)),
        // Any of three (S7): `original` (or `classic`), `remade`, `modern`.
        sky: var(crate::sky_remade::LEVER).and_then(|v| crate::sky_remade::lever_sky(&v)),
        // Any of three (W7): `none` (or `off`), `recovered` (or `classic`,
        // `original`), `modern` (or `enhanced`).
        falls: var(crate::falls::LEVER).and_then(|v| crate::falls::lever_falls(&v)),
        rotor: var(crate::rotor::LEVER).and_then(|v| crate::rotor::lever_rotor(&v)),
        // Both ways (B12): `whole` (or `classic`, `original`, `off`) the
        // original's whole picture, `glass` (or `on`, `enhanced`) through
        // the remade cockpit's glass.
        thermal: var(crate::thermal_glass::LEVER)
            .and_then(|v| crate::thermal_glass::lever_thermal(&v)),
        // Both ways (the mission music): `remade` (or `enhanced`) the
        // owner's set, `originals` (or `original`, `classic`) the player's
        // own copy; `seamless` (or `enhanced`) a loop with no gap, `disc`
        // (or `gap`, `classic`) the original's.
        soundtrack: var(crate::music::mission::SOUNDTRACK_LEVER)
            .and_then(|v| crate::music::mission::lever_soundtrack(&v)),
        music_loop: var(crate::music::mission::LOOP_LEVER)
            .and_then(|v| crate::music::mission::lever_loop(&v)),
    }
}

/// The nuke markers' lever: `solid` for the original's sweep, the control.
pub const NUKE_MARKERS_LEVER: &str = "MERCS_NUKE_MARKERS";

/// The wreck parts' lever: `authored` for where the archive hangs them, the
/// control.
pub const WRECK_PARTS_LEVER: &str = "MERCS_WRECK_PARTS";

/// The missiles' aim lever: `sphere` for this project's earlier seeker (the
/// control), `strike` for the arrival striking an actor.
pub const MISSILE_AIM_LEVER: &str = "MERCS_MISSILE_AIM";

/// The empty sections' lever: `lost` for this project's rule before `RULE`
/// version 27 (sig2scn1's turrets wrecked on the first tick), the control.
pub const EMPTY_SECTIONS_LEVER: &str = "MERCS_EMPTY_SECTIONS";

/// The disable objective's lever: `deadline` for the original's rule
/// (Classic's), granted only when the living target misses a waypoint leg's
/// deadline; `leg` for Enhanced's, also the moment it loses a leg.
pub const DISABLE_ON_LEG_LEVER: &str = "MERCS_DISABLE_ON_LEG";

/// The AI's relief lever: `recovered` for the original's rules over the
/// relief (Classic's), the control; `aware` for Enhanced's.
pub const RELIEF_AI_LEVER: &str = "MERCS_RELIEF_AI";

/// The pair frame's lever: `positions` for this project's pair test before
/// `RULE` version 30 (a Mech's feet against a vehicle's frame), the
/// control; `vehicles` for the narrow form, both presets' rule at 30 to 79;
/// `origins` (or `full`) for every pair at its origins, both builds' in
/// full and both presets' since `RULE` 80.
pub const PAIR_FRAME_LEVER: &str = "MERCS_PAIR_FRAME";

/// The flyer class's lever: `rest` for the class before `RULE` version 30
/// (the rest height alone, which leaves `AIRCRFTA` out), the control.
pub const FLYER_CLASS_LEVER: &str = "MERCS_FLYER_CLASS";

/// The head throw's lever: `kept` for this project's head kill before
/// `RULE` version 30, which threw nothing, the control.
pub const HEAD_THROW_LEVER: &str = "MERCS_HEAD_THROW";

/// The structures' footing lever: `authored` for where the archive places
/// every structure the table names (sig2's power plant 1.42 m over the
/// floor, buz1's headquarters 1.99 m over its plateau, wol3's trees 11.76 m
/// over their marsh, ...), the control; `census` for the table without the
/// wol trees and gra1's boat, as at `RULE` version 33 and 34; `sig2` for
/// sig2's plant alone settled, as before `RULE` version 33.
pub const WORLD_SETTLE_LEVER: &str = "MERCS_WORLD_SETTLE";

/// The flyer wrecks' lever: `hover` for a flyer killed in the air left where
/// it died, as both original builds leave it, the control.
pub const FLYER_WRECKS_LEVER: &str = "MERCS_FLYER_WRECKS";

/// The walk-off's lever: `follow` for the ground-follow band holding a Mech
/// to a cliff's face, this project's before `RULE` version 32, the control.
pub const WALK_OFF_LEVER: &str = "MERCS_WALK_OFF";

/// `buz1scn1`'s mesa's lever: `authored` for the mesa 1,859 m tall with the
/// play on its top, as both original builds draw it, the control; `w12` for
/// the lowered mesa as W12 built it (before `RULE` version 44), W14's
/// control.
pub const BUZ1_MESA_LEVER: &str = "MERCS_BUZ1_MESA";

/// The splash centre's lever: `position` for a splash measured from the
/// actor's frame on the ground, this project's before `RULE` version 36, the
/// control.
pub const SPLASH_CENTRE_LEVER: &str = "MERCS_SPLASH_CENTRE";

/// The wreck burn's lever: `at-death` for V10's fire, where the death lit it
/// but for a falling flyer's, lapsing after ten seconds, this project's
/// before `RULE` version 36, the control.
pub const WRECK_BURN_LEVER: &str = "MERCS_WRECK_BURN";

/// The difficulty's lever (D6): `easy`, `medium` or `hard`, the original's
/// three levels, over the career's; `none` (or `off`) for no multiplier,
/// this project before `RULE` version 39.
pub const DIFFICULTY_LEVER: &str = "MERCS_DIFFICULTY";

/// The AI probe's lever: `level` for the original's avoidance probe, level
/// from the actor's feet (Classic's), the control; `ground` for Enhanced's,
/// following the ground ahead.
pub const AI_PROBE_LEVER: &str = "MERCS_AI_PROBE";

/// The path tasks' corrections' lever: `before` for spa2's carrier unposed
/// for its climb, the fly-on measured in the authored frame and the cages
/// carrying their Mechs up, as before `RULE` version 38, the control.
pub const PATH_REPAIRS_LEVER: &str = "MERCS_PATH_REPAIRS";

/// The splash sphere's lever: `origin` for the farthest corner from the
/// effect model's origin, as this project reached before `RULE` version 40,
/// the control.
pub const SPLASH_SPHERE_LEVER: &str = "MERCS_SPLASH_SPHERE";

// The lever helpers the mission's assembly reads (the credits, the binding
// corrections, the hidden failures) moved into the session (ADR 0111):
// `mercs_session::levers`; the tests below read them here.
#[cfg(test)]
use mercs_session::levers::*;

/// **`MERCS_ACTOR_GRAVITY=standard|map`**: every AI actor on the compiled
/// 1.0, as this project ran before `RULE` version 43, or on the map's
/// gravity, both builds' (wave 5's G9). Against the column, a flight
/// reads Custom.
pub const ACTOR_GRAVITY_LEVER: &str = "MERCS_ACTOR_GRAVITY";

/// **`MERCS_SPA2_REPAIRS=before|corrected`**: spa2's Merc Mechs hidden for
/// the mission and its carrier leaving at its authored speed, as before
/// `RULE` version 43, or a dropped Mech shown once it lands and the carrier
/// leaving level at its cruise speed (wave 5's G9). Against the column, a
/// flight reads Custom.
pub const SPA2_REPAIRS_LEVER: &str = "MERCS_SPA2_REPAIRS";

/// **`MERCS_SPAWN_DROP=fall|support`**: every spawn left at its marker's
/// height to fall, both builds' drop and this project's before `RULE`
/// version 46, or every ground actor and the player set down on its support
/// before its first update (wave 5's G10). Against the column, a flight
/// reads Custom.
pub const SPAWN_DROP_LEVER: &str = "MERCS_SPAWN_DROP";

/// **`MERCS_MANOEUVRE_GATE=every|mechs`**: the manoeuvre selection's jump
/// gate asked of every class, this project's before `RULE` version 49 (an
/// aircraft attacking a static object took manoeuvre 0 and its unstick), or
/// of a Mech alone, as both builds (wave 5's G11). Against the column, a
/// flight reads Custom.
pub const MANOEUVRE_GATE_LEVER: &str = "MERCS_MANOEUVRE_GATE";
/// **`MERCS_AI_STEERING=recovered|round`**: the original's avoidance pass,
/// or Enhanced's round it at speed (wave 5's R10; `RULE` version 50). Against
/// the column, a flight reads Custom.
pub const AI_STEERING_LEVER: &str = "MERCS_AI_STEERING";
/// **`MERCS_OBJECTIVE_REPAIRS=authored|corrected|closed`**: the mission
/// tables as authored, both builds' and this project's before `RULE`
/// version 52 (mcc1's hidden Nav Beta holds the end), repaired (wave 5's
/// G12; both columns' before `RULE` version 144), or repaired with gra5's
/// protect closed once its work is done (`RULE` version 144; both
/// columns'). Against the column, a flight reads Custom.
pub const OBJECTIVE_REPAIRS_LEVER: &str = "MERCS_OBJECTIVE_REPAIRS";
/// **`MERCS_SPAWN_PLACEMENT=authored|beside|clear`**: an actor authored
/// inside a building starts there, both builds'; beside it, R11's rule
/// alone (wave 5's R11; `RULE` version 54, and version 60's R11 value); or
/// a start inside any geometry clear of it on its ground, both presets'
/// (wave 5's R12; `RULE` version 60), the fighters as authored; `on`
/// that and a fighter that starts inside scenery on ground it takes off
/// from cleanly, both presets' (wave 5's R18d; `RULE` version 76). Against
/// the column, a flight reads Custom.
pub const SPAWN_PLACEMENT_LEVER: &str = "MERCS_SPAWN_PLACEMENT";
/// **`MERCS_FIGHTER_START=authored|clear`** (wave 5's R18d; `RULE` version
/// 76): a fighter that starts inside scenery (big1's fighter 4, inside the
/// plant building `S_BNUCBA` in both originals) starts where its marker
/// puts it, as both builds and every recording made before 76; or on the
/// nearest ground from which its whole take-off is clean, both presets'
/// (`mercs_sim::fighter_start`). Under `MERCS_SPAWN_PLACEMENT=beside` or
/// `authored` it moves nothing. Against the column, a flight reads Custom.
pub const FIGHTER_START_LEVER: &str = "MERCS_FIGHTER_START";
/// **`MERCS_AI_JUMP=anywhere|exact|probe`**: an AI jump's jet pushes it
/// wherever it points, both builds'; or not into a building that would drop
/// it in a gap narrower than it can turn in, by R12's three-second forecast
/// (wave 5's R12 follow-up; `RULE` version 62; `open` its word before R15)
/// or by R15's cheap test, both presets' (`RULE` version 66). Against the
/// column, a flight reads Custom.
pub const AI_JUMP_LEVER: &str = "MERCS_AI_JUMP";
/// **`MERCS_AI_SIDE=centre|clear`**: the recovered avoidance pass turns
/// toward a new obstacle's centre, both builds', or to its clear side, both
/// presets' (wave 5's R11; `RULE` version 54). Against the column, a flight
/// reads Custom.
pub const AI_SIDE_LEVER: &str = "MERCS_AI_SIDE";
/// **`MERCS_WORLD_COLLISION=before|recovered`**: the world's collision as
/// this project had it before `RULE` version 55 (a destroyed static still
/// swept and stood on, mcc1's walls; a polygon of either facing stood on,
/// spa3's overhangs), or as both builds (wave 5's W15). Against the column,
/// a flight reads Custom.
pub const WORLD_COLLISION_LEVER: &str = "MERCS_WORLD_COLLISION";
/// **`MERCS_AI_HOLD=handed|held`**: the recovered avoidance pass hands the
/// steering back to the pursuit as soon as the way ahead clears, both
/// builds', or holds its course while the goal is behind the obstacle, both
/// presets' (R11's follow-up; `RULE` version 56). Against the column, a
/// flight reads Custom.
pub const AI_HOLD_LEVER: &str = "MERCS_AI_HOLD";
/// **`MERCS_AI_REACH=centre|short`**: the recovered avoidance pass casts
/// every probe from the actor's centre, both builds', or past a ground
/// actor's size where its probe is no longer than it, both presets' (R11's
/// second follow-up; `RULE` version 57). Against the column, a flight reads
/// Custom.
pub const AI_REACH_LEVER: &str = "MERCS_AI_REACH";
/// **`MERCS_SPLASH_HEAT=delivered|unread`**: a splash's heat (the flamer's
/// and the infernos' persistent fire, the nuke's blast) goes into the struck
/// Mech's heat, this project's rule before, or to a field nothing reads,
/// both builds' and both presets' (D9; `RULE` version 59). Against the
/// column, a flight reads Custom.
pub const SPLASH_HEAT_LEVER: &str = "MERCS_SPLASH_HEAT";
/// **`MERCS_CRAFT_CLIMB=update|rate`**: a class 8 craft's height moves at
/// both builds' 300 units an update, which this project takes per tick
/// (its rule before), or at the craft's climb rate, both presets' (R13;
/// `RULE` version 63). Against the column, a flight reads Custom.
pub const CRAFT_CLIMB_LEVER: &str = "MERCS_CRAFT_CLIMB";
/// **`MERCS_CRAFT_PATROL=held|fighters|circle|clear|climb`**: a fighter
/// waiting in the air stands still, as both builds; the fighters alone fly a
/// circle until they are sent; the fighters and the aerodyne DropShips do
/// (R13; `RULE` version 63); or they do and a fighter circles only where its
/// ring clears the ground and scenery by its own size, climbing straight up
/// to it first (R18; 63's byte's value 3 from version 70); or climbing out
/// along its ring to it, straight up first only as far as that climb needs,
/// and over a craft held over its ring, both presets' (R18b; 63's byte's
/// value 4 from version 73). Against the column, a flight reads Custom.
pub const CRAFT_PATROL_LEVER: &str = "MERCS_CRAFT_PATROL";
/// **`MERCS_CRAFT_TRAIL=nose|engines`**: a class 8 craft's smoke leaves
/// from ahead of its root, at the nose, this project's misread before, or
/// from behind it, the engines, both builds' and both presets' (R18;
/// `RULE` version 70). Against the column, a flight reads Custom.
pub const CRAFT_TRAIL_LEVER: &str = "MERCS_CRAFT_TRAIL";
/// **`MERCS_PLAYER_ATTACK=aimed|struck`**: when the player counts as
/// attacking an actor, for the reactive acquisition that turns it on him
/// (R19; `RULE` 71, a placeholder). `aimed` (`before`, `reticle`) is this
/// project's stand-in before 71, what lay under his reticle on a tick he
/// fired; `struck` (`on`, `original`) both builds' mark, the actor his shot
/// last struck or the opposing actor he last touched, the column in both
/// presets. Either makes a flight Custom against the other.
pub const PLAYER_ATTACK_LEVER: &str = "MERCS_PLAYER_ATTACK";
/// **`MERCS_LBT_FLEE=authored|never`**: whether bet2's three LBTs may
/// withdraw into flee once none of their weapons can fire (R15t; `RULE` 72,
/// a placeholder). `authored` (`original`, `off`, `flee`) is both builds'
/// and this project's before 72; `never` (`on`, `stay`) keeps them in their
/// fight, the column in both presets. Either makes a flight Custom against
/// the other.
pub const LBT_FLEE_LEVER: &str = "MERCS_LBT_FLEE";
/// **`MERCS_DEBRIS_GRAVITY=one|map`**: how a debris mover throws and falls
/// (R17b; `RULE` 74, a placeholder). `one` (`1g`, `before`, `off`) is this
/// project's before 74, every card thrown and dropped as at 1 g on every
/// map and its mover dropped with its slot; `map` (`original`, `on`) both
/// builds', thrown 1/g as fast, falling at the map's gravity and carrying
/// its hidden card past its slot, the column in both presets. Either makes
/// a flight Custom against the other.
pub const DEBRIS_GRAVITY_LEVER: &str = "MERCS_DEBRIS_GRAVITY";
/// **`MERCS_ENTRY_FLAGS=before|both`**: whether the state entry makes both
/// builds' two other writes of the order flags (R19s; `RULE` 77, a
/// placeholder): `dead`'s latch, which keeps a lancemate ordered to shut
/// down deaf to whoever attacks it, and the player's group's mask. `before`
/// (`off`, `neither`) is this project's rule before 77; `both` (`on`,
/// `original`) both builds', the column in both presets. Either makes a
/// flight Custom against the other.
pub const ENTRY_FLAGS_LEVER: &str = "MERCS_ENTRY_FLAGS";
/// **`MERCS_DEBRIS_ROOF=through|bounce`**: whether a rising debris mover
/// bounces off the underside of scenery (R17c; `RULE` 78, a placeholder).
/// `through` (`original`, `before`, `off`) is both builds' and this
/// project's before 78, a card, a thrown part or a wreck's piece rising
/// through anything above it; `bounce` (`bounces`, `roof`, `on`) the owner's
/// departure, reflected off the first face above it that faces down, half
/// its speed along the face's normal lost, and falling from there, the
/// column in both presets. Either makes a flight Custom against the other.
pub const DEBRIS_ROOF_LEVER: &str = "MERCS_DEBRIS_ROOF";
/// **`MERCS_WEAPON_PACE=original|recovered|classic|off`, `retimed`,
/// `rebalanced` or `ranged|range|on`**: how a mounted weapon class is paced
/// (`RULE` 81, a placeholder; `RULE` 96, ADR 0176; `RULE` 103, ADR 0205).
/// `recovered` is the records as recovered, Classic's; `retimed` is the
/// owner's retiming, Enhanced's at 81 to 95 and the balance pass's control:
/// Gauss rifles and PPCs at three times the speed over a third of the
/// lifetime, an autocannon's whole cycle at MechWarrior 5's tier-1 cooldown
/// for its calibre; `rebalanced` is Enhanced's at 96 to 102 and the range
/// pass's control, the retiming with the balance pass's rows laid over it
/// (`mercs_sim::weapons::REBALANCED`); `ranged` is Enhanced's from 103, the
/// balance pass with the range pass's rows laid over it
/// (`mercs_sim::weapons::RANGED`: the LRMs and SRMs on the original's
/// cycles, the PPCs at the recovered bolt). Any but its column's makes a
/// flight Custom.
pub const WEAPON_PACE_LEVER: &str = "MERCS_WEAPON_PACE";
/// **`MERCS_ROOF_TIERS=bare|original|classic|off` or `raised|on`**: the city
/// roofs' tiers (`RULE` 82, ADR 0108). `bare` is the roofs as authored,
/// Classic's; `raised` is the owner's, Enhanced's: plinths, machine rooms
/// and setback storeys on the roofs of bet1, bet2 and bet4, solid. Either
/// makes a flight Custom against the other column.
pub const ROOF_TIERS_LEVER: &str = "MERCS_ROOF_TIERS";
/// **`MERCS_WALKOFF_PUSH=recovered|original|classic|off` or
/// `pushed|clear|on`**: whether a slow walk-off is pushed out from the face
/// it left (`RULE` 93, ADR 0128). `recovered` is both builds' drop,
/// Classic's: the walk-off keeps the speed it walked at and falls down the
/// face; `pushed` is the owner's, Enhanced's: the least outward speed that
/// lands its collision radius clear of the face, none above the speed that
/// already does. Either makes a flight Custom against the other column.
pub const WALKOFF_PUSH_LEVER: &str = "MERCS_WALKOFF_PUSH";
/// **`MERCS_MISSILE_LET_GO=crawl|original|classic|off` or
/// `let-go|letgo|on`**: whether a missile that has passed its target lets go
/// of it (`RULE` 94, ADR 0163). `crawl` is both builds', Classic's: the
/// seeker turns a missile that missed round and it crawls, hanging in the
/// air, until its life ends; `let-go` is the owner's, Enhanced's: once its
/// target is more than 90 degrees off its flight it drops the lock and
/// flies on straight. Either makes a flight Custom against the other
/// column.
pub const MISSILE_LET_GO_LEVER: &str = "MERCS_MISSILE_LET_GO";
/// **`MERCS_TORSO_DRAW=salted|off` or `drawn|original|classic|on`**: how a
/// body hit picks its torso (`RULE` 95, ADR 0167). `drawn` is both builds'
/// draw off the shared stream, both columns'; `salted` is the roll this
/// project took from the tick before, which lands steady fire on one torso.
/// `salted` makes a flight Custom.
pub const TORSO_DRAW_LEVER: &str = "MERCS_TORSO_DRAW";
/// **`MERCS_THROWN_MUZZLES=fire|fire-on|original|classic|off` or
/// `destroyed|destroy|on`**: whether a weapon whose muzzle hangs under a
/// part another section throws fires on (`RULE` 95's second column, ADR
/// 0167). `destroyed` is the owner's, both columns': the weapon goes with
/// the part (bet3's and bet4's SRM Carrier loses both SRM 6 and its machine
/// gun with its turret); `fire` is both builds', which fire it on from where
/// the part was. `fire` makes a flight Custom.
pub const THROWN_MUZZLES_LEVER: &str = "MERCS_THROWN_MUZZLES";
/// **`MERCS_MISSING_MUZZLES=stand-in|standin|original|classic|off` or
/// `borrowed|borrow|on`**: where a weapon in a location its chassis authors
/// no muzzle for fires from (`RULE` 97, ADR 0177). `borrowed` is the
/// owner's, both columns': its side pair's muzzle, else the aim node (39
/// weapons on 14 AI loadouts, which both builds never fire); `stand-in` is
/// this project's rule before, 800 units over the actor on its centre line.
/// `stand-in` makes a flight Custom.
pub const MISSING_MUZZLES_LEVER: &str = "MERCS_MISSING_MUZZLES";
/// **`MERCS_MEK_JOIN=first|first-match|before|off` or
/// `original|last|classic|on`**: which body location a weapon is mounted in
/// (`RULE` 98, ADR 0178). `original` is both builds' `MEK` join, both
/// columns': the last location whose critical codes hold the weapon's, a
/// leg weapon stored as its side torso (the Naga Prime's two Arrow IVs fire
/// from its arms, the ASN-101's small lasers from its side torsos);
/// `first` is this project's rule before, the first location. `first`
/// makes a flight Custom.
pub const MEK_JOIN_LEVER: &str = "MERCS_MEK_JOIN";
/// **`MERCS_SLOPE_PULL=level|original|classic|off` or `pulled|pull|on`**:
/// whether the drive feels the slope it walks on (`RULE` 99, ADR 0174).
/// `pulled` is the owner's, both columns': gravity's pull along the
/// heading's slope past 7.2 degrees, fought by the drive, slowing a Mech
/// uphill and speeding it downhill; `level` is this project's rule before,
/// the 8-bit build's (its term rounds to zero). `level` makes a flight
/// Custom.
pub const SLOPE_PULL_LEVER: &str = "MERCS_SLOPE_PULL";
/// **`MERCS_MISSILE_LEAD=pursuit|original|classic|off` or `lead|led|on`**:
/// whether a guided missile leads its target (`RULE` 100, ADR 0199).
/// `pursuit` is both builds', Classic's: the seeker steers at where its
/// target is, so a locked missile passes behind a Mech crossing its line
/// faster than about 7 m/s; `lead` is the owner's, Enhanced's: every guided
/// shot, the AI's too, steers at where its target will be when it arrives.
/// Either makes a flight Custom against the other column.
pub const MISSILE_LEAD_LEVER: &str = "MERCS_MISSILE_LEAD";
/// **`MERCS_SPLASH_CROWD=shared|original|classic|off` or
/// `launcher|per-launcher|on`**: whose bursts the effect spawner's crowd
/// counts for the splash (`RULE` 101, ADR 0204). `shared` is both builds',
/// Classic's: a fourth live burst of an effect within 5 m is refused
/// whoever fired it and splashes nothing, so launchers fired together do
/// less than their sum; `launcher` is the owner's, Enhanced's: each
/// launcher's splash is what it would be fired alone, the AI's too, with
/// the original's picture. Either makes a flight Custom against the other
/// column.
pub const SPLASH_CROWD_LEVER: &str = "MERCS_SPLASH_CROWD";
/// **`MERCS_TURNED_BOXES=world|original|off` or `own|own-frame|drawn|on`**:
/// how a standing box collider turned off the world's axes is measured
/// (`RULE` 102, ADR 0203). `world` is both builds': the world box of its
/// turned vertices, which stops shots and holds a Mech up beside the piece
/// it draws (FREB's bridge decks, the campaign's 26 standing pieces);
/// `own` the owner's, both columns': the box along its own axes, the piece
/// it draws. A box a path task moves keeps its world box under either. A
/// net game's turned boxes are the match's ruleset's, never the lever's.
/// `world` makes a flight Custom.
pub const TURNED_BOXES_LEVER: &str = "MERCS_TURNED_BOXES";
/// **`MERCS_SHOT_GROUND=plane|original|classic|off` or `relief|on`**: what a
/// shot under the floor plane meets where no surface is within the
/// support's band (`RULE` 104, ADR 0210). `plane` is both builds',
/// Classic's: the plane at `y = 0`, so under the relief a shot leaving
/// tubes over a basin more than 10 m deep strikes it a tick or a few after
/// launch; `relief` is the owner's, Enhanced's: the relief's own height
/// under the shot, the AI's shots too. Either makes a flight Custom against
/// the other column.
pub const SHOT_GROUND_LEVER: &str = "MERCS_SHOT_GROUND";

/// **`MERCS_ACTOR_GROUND=plane|original|classic|off` or `relief|on`**: what
/// an actor's ground is where no surface is within the support's band of
/// it (`RULE` 105, ADR 0212). `plane` is both builds', Classic's: the plane
/// at `y = 0`, so under the relief an actor coming down over a basin more
/// than 9 m deep is caught standing on it, over the drawn ground; `relief`
/// is Enhanced's: the relief's own height under the actor, the AI's too.
/// Either makes a flight Custom against the other column.
pub const ACTOR_GROUND_LEVER: &str = "MERCS_ACTOR_GROUND";

/// **`MERCS_CHASSIS_ROOTS=authored|original|off` or `origin|on`**: where a
/// chassis's root stands over its own origin in plan (`RULE` 106, ADR
/// 0213). `origin` is both columns': the DropShip emplacement of
/// `out3scn1` and `out4scn1` stands on its origin, where it is spawned,
/// marked and locked; `authored` is the archive's, the rule before: its
/// hull, its volume and its muzzles 93 m from there. `authored` makes a
/// flight Custom.
pub const CHASSIS_ROOTS_LEVER: &str = "MERCS_CHASSIS_ROOTS";

/// **`MERCS_AI_ENTRY=held|kept|off` or `recovered|on`**: what a rule-taken
/// AI state entry does (`RULE` 107, ADR 0214). `recovered` is both columns',
/// both builds' entry: it clears the actor's saved excursion and expands
/// the selector `0x2100` to its group's home. `held` is the rule before: an
/// actor attacked in a fight kept its saved state, which refused its next
/// order, and a recon leader that won a fight was sent to a target that
/// named nothing (`myb1scn1`'s escort stood for good after its first
/// fight). `held` makes a flight Custom.
pub const AI_ENTRY_LEVER: &str = "MERCS_AI_ENTRY";

/// **`MERCS_SHEET_FLOATS=authored|original|off` or `down|set-down|on`**:
/// whether the terrain sheets a scene holds over its floor are set down
/// (`RULE` 108, `mercs_app::sheet_floats`). `down` is both columns', the
/// owner's correction: each group of touching sheets wholly over the floor,
/// within a metre of it, moved down to the authors' own centimetre (range G
/// 0.43 m on med1scn1 and myb1scn1, sur1scn1's six hills 0.28 m). `authored`
/// is the archive's placing, as both builds draw and stand on it, and makes
/// a flight Custom.
pub const SHEET_FLOATS_LEVER: &str = "MERCS_SHEET_FLOATS";

/// **`MERCS_PATH_CLEARANCE=authored|original|off` or `held|on`**: whether a
/// flying scripted path holds a margin over the terrain under it (`RULE`
/// 109, ADR 0220, `mercs_sim::path_clearance`). `held` is both columns',
/// the owner's correction: dou1scn1's dropship rises over its mountains
/// where both builds fly it through them. `authored` is the path's own
/// point, as both builds write it, and makes a flight Custom.
pub const PATH_CLEARANCE_LEVER: &str = "MERCS_PATH_CLEARANCE";

/// **`MERCS_ACTOR_REST=before|original|classic|off` or `settled|on`**: where
/// a height-pinned actor and an emplacement rest (`RULE` 110, ADR 0221,
/// `mercs_sim::actor_rest`). `settled` is Enhanced's column, the owner's
/// corrections: mcc5's STUKA stands on the plane over a relief basin, as
/// both builds stand it, and mcc3's artillery are set on the butte.
/// `before` is both builds' rest, Classic's column, and makes an Enhanced
/// flight Custom.
pub const ACTOR_REST_LEVER: &str = "MERCS_ACTOR_REST";

/// **`MERCS_MISSILE_AGILITY=recovered|original|classic|off` or
/// `sluggish|on`**: how sharply a guided missile turns (`RULE` 111, ADR
/// 0226, `mercs_sim::missile_agility`). `sluggish` is Enhanced's column, the
/// owner's departure: every guided shot but a Streak's turns less sharply,
/// so a Mech on its jets can juke a stream of LRMs or an Arrow IV.
/// `recovered` is both builds' seeker, Classic's column, and makes an
/// Enhanced flight Custom.
pub const MISSILE_AGILITY_LEVER: &str = "MERCS_MISSILE_AGILITY";

/// **`MERCS_AMS=recovered|original|classic`, `tuned|on|enhanced` or
/// `absent|off`**: the anti-missile system (`RULE` 112, ADR 0227,
/// `mercs_sim::anti_missile`). `recovered` is Classic's column, both builds'
/// interceptor and odds; `tuned` Enhanced's, the owner's odds per missile;
/// `absent` the rule before 112, an AMS fired as a gun that stops nothing.
/// Any value against the column makes a flight Custom.
pub const AMS_LEVER: &str = "MERCS_AMS";

/// **`MERCS_SLENDER_BOXES=boxed|world|original|off` or `drawn|on`**: how a
/// standing slender box collider is measured (`RULE` 113, ADR 0234,
/// `mercs_app::slender_boxes`). `drawn` is both columns', a piece whose
/// closed mesh's hull fills less than 4 per cent of its box (`mou1scn1`'s
/// dish arms) collides as its drawn triangles; `boxed` the rule before 113,
/// both builds' world box. Any value against the column makes a flight
/// Custom.
pub const SLENDER_BOXES_LEVER: &str = "MERCS_SLENDER_BOXES";

/// **`MERCS_PATH_GROUND=authored|original|classic|off` or `relief|on`**:
/// whether a scripted ground vehicle rests on the relief (`RULE` 114, ADR
/// 0235, `mercs_sim::path_ground`). `relief` is Enhanced's column, a path
/// task that drives raised and turned to the relief where it rides the open
/// plane (`bet2scn1`'s armoured cars); `authored` Classic's, both builds'
/// path on the plane, under the relief. Any value against the column makes
/// a flight Custom.
pub const PATH_GROUND_LEVER: &str = "MERCS_PATH_GROUND";

/// **`MERCS_LEAD_RISE=level|original|classic|off` or `ground|on`**: whether
/// a guided missile's lead takes the ground's rise under a target walking on
/// it (`RULE` 115, ADR 0236, `mercs_sim::lead_rise`). `ground` is Enhanced's
/// column, a walker led by the rise of the face it walks on; `level`
/// Classic's, the integration's velocity, none upward on the ground (and
/// Classic's seeker, the original's pursuit, reads none). Any value against
/// the column makes a flight Custom.
pub const LEAD_RISE_LEVER: &str = "MERCS_LEAD_RISE";

/// **`MERCS_PATH_KEEP_OFF=charge|original|off` or `beside|on`**: whether an
/// AI Mech keeps off the path of a ground vehicle it attacks (`RULE` 116,
/// ADR 0237, `mercs_sim::path_keep_off`). `beside` is both columns', no
/// charge and a place at least 30 m off the vehicle's line
/// (`MERCS_PATH_KEEP_OFF_DISTANCE=<metres>` moves it); `charge` both
/// builds' unstick, which runs at it. `charge` makes a flight Custom.
pub const PATH_KEEP_OFF_LEVER: &str = "MERCS_PATH_KEEP_OFF";

/// **`MERCS_STRIPPED_WRECK=box|original|off` or `clear|on`**: whether a
/// destroyed Mech with every node of its scatter list thrown off is a target
/// (`RULE` 117, ADR 0238, `mercs_sim::stripped_wreck`). `clear` is both
/// columns', no target for shots, the aim ray, the AI's line test or the
/// net's hit views; `box` the whole intact box until the wreck is
/// scattered. `box` makes a flight Custom.
pub const STRIPPED_WRECK_LEVER: &str = "MERCS_STRIPPED_WRECK";

/// **`MERCS_AI_LEAD=off|unled|none`, `classic|bearing` or `enhanced|pitch`**:
/// whether an AI pilot of the leading kind (pilot records 6 and 8) leads its
/// target (`RULE` 118, ADR 0240, `mercs_sim::ai_lead`). `enhanced` (or
/// `pitch`) is both columns from `RULE` 127, the tilt by the led pitch too
/// (the 8-bit build's; the owner on checklist 4). `bearing` (or `classic`,
/// which keeps the meaning it had when it was Classic's column, 118 to 126)
/// the 16-bit build's leading routine (the torso's pan and a one-degree
/// window by the led point, the tilt by the target's own pitch); `off` every
/// pilot aims at its target, ten degrees each way. Any value against the
/// column makes a flight Custom: `bearing` under Classic flies Classic
/// before 127, as a Custom flight.
pub const AI_LEAD_LEVER: &str = "MERCS_AI_LEAD";

/// **`MERCS_AI_GROUP_FIRE=cursor|off|one` or `group|on`**: whether an AI
/// pilot whose record has a mode (records 2, 3 and 4) fires through the
/// group trigger (`RULE` 119, ADR 0241, `mercs_sim::ai_group_fire`). `group`
/// is both columns: on a fire tick every ready weapon of the cursor's group
/// opens its cycle, as the original's `0x1006D4F2` does; `cursor` the rule
/// before, the cursor's slot only. Against the columns it makes a flight
/// Custom.
pub const AI_GROUP_FIRE_LEVER: &str = "MERCS_AI_GROUP_FIRE";

/// **`MERCS_SEALED_BOXES=boxed|world|original|off`, `drawn|on`, `5000|wide`
/// or `lowered`**: how a standing boxed piece whose drawn shells are sealed
/// is measured (`RULE` 120, ADR 0242, `mercs_app::sealed_boxes`) and how wide
/// a floor its box must hold (`RULE` 122, ADR 0244). `drawn` is both
/// columns', a piece whose every shell is sealed and whose box holds a wide
/// floor with nothing drawn over it (the DropShips) collides as its drawn
/// triangles; `boxed` the rule before 120, both builds' world box; `5000`
/// drawn at `RULE` 120's floor, the rule before 122; `lowered` drawn at the
/// lowered floor, both columns'. Any value against the column makes a flight
/// Custom.
pub const SEALED_BOXES_LEVER: &str = "MERCS_SEALED_BOXES";

/// **`MERCS_OPEN_BOXES=boxed|world|original|off`, `drawn|on`, `2000|wide` or
/// `lowered`**: how a standing boxed piece with an opening in the air is
/// measured (`RULE` 123, ADR 0245, `mercs_app::open_boxes`) and how wide a
/// floor its box must hold (`RULE` 131, ADR 0257). `drawn` is both columns',
/// a piece the rule selects collides as its drawn triangles, each of an open
/// shell from either side; `boxed` the rule before 123, both builds' world
/// box; `2000` drawn at `RULE` 123's floor, the rule before 131 (`gra1scn1`'s
/// piers boxed); `lowered` drawn at the lowered floor, both columns'. Any
/// value against the column makes a flight Custom.
pub const OPEN_BOXES_LEVER: &str = "MERCS_OPEN_BOXES";

/// **`MERCS_AI_BACKOFF=cycle|gait|original`, `at-once|now|reverse|back|on` or
/// `forward|off|charge`**: whether and when an AI actor's drive reverses while
/// its manoeuvre holds the reverse byte, the charge's and the unstick's
/// (`RULE` 124, ADR 0246, and `RULE` 130, ADR 0256; `mercs_sim::ai_backoff`).
/// `cycle` is both columns', the original's: the Mech drives on until its
/// walk cycle reaches the reverse node, then walks backward from its target
/// at half speed until the reverse loop exits; `at-once` (and every word that
/// meant `RULE` 124 before) reverses on the update the byte is set and stops
/// on the update it clears, `RULE` 124 as built; `forward` the rule before
/// 124, flat out at it. Any value against the column makes a flight Custom.
pub const AI_BACKOFF_LEVER: &str = "MERCS_AI_BACKOFF";

/// **`MERCS_AI_STANDOFF=flat|off|default` or `record|pilot|on`**: what an AI
/// actor's arm 0 closes to (`RULE` 125, ADR 0247, `mercs_sim::ai_standoff`).
/// `record` is both columns', the original's: the pilot record's distance,
/// 150 m where it gives none; `flat` the rule before 125, 150 m for every
/// actor. Any value against the column makes a flight Custom.
pub const AI_STANDOFF_LEVER: &str = "MERCS_AI_STANDOFF";

/// **`MERCS_CRAFT_ROUTES=straight|original|classic|off` or `routed|route|on`**:
/// whether a flying craft named in the route table flies its leg through the
/// table's waypoints (`RULE` 126, ADR 0248, `mercs_sim::craft_routes`).
/// `routed` is Enhanced's column, sig3scn1's DropShip down the middle of the
/// canyon to Nav Alpha; `straight` Classic's, both builds' straight line to
/// the goal. Any value against the column makes a flight Custom.
pub const CRAFT_ROUTES_LEVER: &str = "MERCS_CRAFT_ROUTES";

/// **`MERCS_GROUP_KEYS=walk|one|before|off|mech`, `sweep`, `cursor|original`,
/// `toggle|march|chain|classic|on`, `groups|group|each|mw5` or
/// `together|both|held|all`**: whether the
/// player's group keys, `;`
/// and the trigger promoted under group fire open every ready weapon of the
/// group (`RULE` 129, ADR 0241, `mercs_sim::group_keys`), whether the chain
/// trigger and the weapon cursor are the original's (`RULE` 133, ADR 0260),
/// and whether a group's fire button follows the chain fire and group fire
/// toggle (`RULE` 134, ADR 0266). `toggle` is Classic's column: 133's
/// trigger, `;` and cursor, a group key acting as the chain trigger on its
/// group under chain fire (one weapon a press, the release stepping) and
/// sweeping it under group fire; `cursor` `RULE` 133's
/// Classic (the sweep whatever the toggle, a trigger press that fires the
/// cursor's weapon only if it is ready, else the busy sound, the release's
/// step, one cursor); `sweep` `RULE` 129's Classic (the number keys' cursor
/// beside the group keys'); `together` (or `both`, `held`, `all`) Enhanced's
/// column from `RULE` 137 (ADR 0272): 135's modes with every held group key
/// firing its own group in its own mode, whatever other keys are held;
/// `groups` Enhanced's at 135 and 136 (ADR 0267): the walk with each weapon
/// group in chain fire or group fire by itself, the toggle acting on the
/// selected weapon's group, one group key's press at a time; `walk` (or
/// `mech`) Enhanced's to 134, one weapon a press, the port's before 129, one
/// toggle for the whole Mech. Under `walk`, `groups` and `together`
/// `MERCS_GROUP_FIRE`
/// keeps every meaning it had (the volley under group fire, or `classic` the
/// walk); under the others the sweep replaces both. Any value against the
/// column makes a flight Custom.
pub const GROUP_KEYS_LEVER: &str = "MERCS_GROUP_KEYS";

/// **`MERCS_OPEN_PROBE=drawn|before|off` or `boxed|box|original|classic|on`**:
/// what the AI's avoidance probes at a piece `RULE` 123 or 131 draws open
/// (`RULE` 132, ADR 0258, `mercs_sim::open_probe`). `boxed` is Classic's
/// column, the piece's old box, round which the original's AI steered;
/// `drawn` Enhanced's, the drawn piece, the rule before 132. Any value
/// against the column makes a flight Custom.
pub const OPEN_PROBE_LEVER: &str = "MERCS_OPEN_PROBE";

/// **`MERCS_BOT_REACT=pilot|pilots|turn|on` or `off|kept|keep|before`**:
/// whether a net game's bot turns on a human pilot who hits it (`RULE` 136,
/// ADR 0268, `mercs_sim::bot_react`). `pilot` is both columns', the bot
/// turning on the pilot for a hold after his last hit that lands; `off` the
/// bot that keeps its target, the rule before 136. Any value against the
/// column makes a flight Custom. A single-player mission is not touched.
pub const BOT_REACT_LEVER: &str = "MERCS_BOT_REACT";

/// **`MERCS_MG_ROUNDS=three|tracers|triple|on` or
/// `cycle` or `classic|one|single|off|before|original`**: whether a machine gun fires
/// three rounds for each unit of its ammunition (`RULE` 138, ADR 0276,
/// `mercs_sim::machine_gun_rounds`). `three` is Enhanced's column, three
/// rounds 20 ticks apart. `cycle` fits three rounds to the mounted cycle
/// as in RULE 139. `classic` and `one` fire a single round. Any value against the column
/// makes a flight Custom.
pub const MG_ROUNDS_LEVER: &str = "MERCS_MG_ROUNDS";

/// **`MERCS_HOVER_STRAFE=strafe|on|enhanced` or
/// `off|classic|none|before|original`**: whether a pilot seated in a
/// hovercraft (the Pegasus on `sig2scn1`) has a sideways drive (`RULE` 143,
/// ADR 0283, `mercs_sim::hover_strafe`). `strafe` is Enhanced's column, `off`
/// Classic's. Any value against the column makes a flight Custom. Its
/// numbers are the session's own levers (`MERCS_STRAFE_SPEED`,
/// `MERCS_STRAFE_BUILD`, `MERCS_STRAFE_TOTAL`), not a rule's.
pub const HOVER_STRAFE_LEVER: &str = "MERCS_HOVER_STRAFE";

/// **`MERCS_CRAFT_SPACING=kept|on|enhanced` or
/// `off|classic|none|before|original`**: whether craft of one flight keep
/// their distance (`RULE` 145, ADR 0288, `mercs_sim::craft_spacing`). `kept`
/// is Enhanced's column, `off` Classic's. Any value against the column makes
/// a flight Custom. Its distance is the session's own lever
/// (`MERCS_CRAFT_SPACING_DISTANCE`, metres), not a rule's.
pub const CRAFT_SPACING_LEVER: &str = "MERCS_CRAFT_SPACING";

/// **`MERCS_TRAP_MARKERS=dos|bait|on`, `windows|before|titanium|original` or
/// `full|dos-full`**: where `lut1scn1`'s Boom groups stand and what their
/// nukes damage (`RULE` 146, ADR 0309, `mercs_sim::trap_markers`). `dos` is
/// both columns', on the bait with the nukes' 100 m sweep alone dealing
/// damage; `windows` both Windows releases' markers, 1,300 m east of it;
/// `full` the DOS release's whole effect on the bait, its spreading fire
/// destroying a player at his start. Either of the last two makes a flight
/// Custom.
pub const TRAP_MARKERS_LEVER: &str = "MERCS_TRAP_MARKERS";

/// **`MERCS_MASC=online|on|mwo`, `original|classic` or
/// `off|absent|before`**: how a pilot's MASC works (`RULE` 147 and 148, ADRs
/// 0319 and 0320, `mercs_sim::masc`). `online` is MechWarrior Online's,
/// Enhanced's column; `original` the original's, Classic's; `off` every
/// flight's before 147. Another than the column's makes a flight Custom.
pub const MASC_LEVER: &str = "MERCS_MASC";

/// **`MERCS_HIRED_FIGHTER=flown|on`, `off|absent|before` or `classic`**:
/// whether a hired aerotech pilot flies (`RULE` 149, ADR 0321,
/// `mercs_sim::hired_fighter`). `flown` is both columns' (Classic's from
/// `RULE` 150), `off` every flight's before the version, which makes a flight
/// Custom.
pub const HIRED_FIGHTER_LEVER: &str = "MERCS_HIRED_FIGHTER";

/// **`MERCS_HIRED_CONDUCT=evades|on`, `defends`, `escort|off|before`,
/// `direct|original` or `classic`**: what a hired aerotech pilot does while
/// he has no order (`RULE` 150, ADR 0322,
/// `mercs_sim::hired_fighter::HiredConduct`). `evades`, Enhanced's column: he
/// answers an aircraft or a DropShip that comes after him, and gets away from
/// anything else that shoots at him. `defends`: only the first. `escort`: he
/// circles the player and answers nobody. `direct`: he flies at the player
/// and turns about over his head, as the original's. Another than the
/// column's makes a flight Custom.
pub const HIRED_CONDUCT_LEVER: &str = "MERCS_HIRED_CONDUCT";

/// **`MERCS_HIRED_FIGHTER_MODEL=own|on`, `stuka|off|before` or `classic`**:
/// the fighter a hired aerotech pilot flies (`RULE` 150, ADR 0322,
/// `mercs_sim::hired_fighter::HiredModel`). `own`, both columns': the one his
/// record names, with its own hit areas, muzzles and engine flames. `stuka`:
/// the Stuka for all of them, his hits spread over his sections, as every
/// flight before the version, which makes a flight Custom.
pub const HIRED_MODEL_LEVER: &str = "MERCS_HIRED_FIGHTER_MODEL";

/// **`MERCS_LEADER_SELECTOR=lance|on`, `slot|off|before` or
/// `every|original`**: whose rules send an actor to its group's leader where
/// they name him (`RULE` 151, ADR 0323, `mercs_sim::leader_selector`).
/// `lance` is both columns', the player's group's: a wingman comes back to
/// the player after a kill. `slot` is the rule before, `every` the
/// original's, enemies' groups too. Either makes a flight Custom.
pub const LEADER_SELECTOR_LEVER: &str = "MERCS_LEADER_SELECTOR";

/// **`MERCS_CRAFT_ARRIVALS=granted|on`, `awaited|off|before` or
/// `classic`**: whether an order that waits for a lost DropShip goes on
/// (`RULE` 152, ADR 0324, `mercs_sim::craft_arrivals`). `granted` is
/// Enhanced's column, `awaited` Classic's and every flight's before the
/// version. The other one in either makes a flight Custom.
pub const CRAFT_ARRIVALS_LEVER: &str = "MERCS_CRAFT_ARRIVALS";

/// **`MERCS_ENGINE_LOSS=crashes|on`, `hovers|off|before` or `classic`**:
/// what a fighter or a helicopter without its engines does (`RULE` 153, ADR 0325,
/// `mercs_sim::engine_loss`). `crashes` is Enhanced's column, `hovers`
/// Classic's and every flight's before the version. The other one in either
/// makes a flight Custom.
pub const ENGINE_LOSS_LEVER: &str = "MERCS_ENGINE_LOSS";

/// **`MERCS_ARENA_STARTS=dos|caves|on` or `titanium|before|windows`**: where
/// `sol1scn1`'s three champions start (`RULE` 154, ADR 0328,
/// `mercs_sim::arena_starts`). `dos` is both columns', each in its cave;
/// `titanium` the 16-bit archive's, together in the middle of the arena, and
/// every flight's before the version. It makes a flight Custom.
pub const ARENA_STARTS_LEVER: &str = "MERCS_ARENA_STARTS";

/// **`MERCS_CLAN_JENNER=iic|on` or `isjenner|before|original`**: which
/// chassis a Clan Jenner stands on (`RULE` 155, ADR 0329,
/// `mercs_sim::clan_jenner`). `iic` is both columns', the Jenner IIC's own;
/// `isjenner` the Inner Sphere's, as every release has `dom1scn1`'s, and
/// every flight's before the version. It makes a flight Custom.
pub const CLAN_JENNER_LEVER: &str = "MERCS_CLAN_JENNER";

/// **`MERCS_SCENE_FORMATIONS=standard|on` or `authored|before|original`**:
/// whether a scene that loads no formations has the archive's standard ones
/// (`RULE` 156, ADR 0330, `mercs_sim::scene_formations`). `standard` is both
/// columns'; `authored` none, as every release has `wou1scn1`, and every
/// flight's before the version. It makes a flight Custom.
pub const SCENE_FORMATIONS_LEVER: &str = "MERCS_SCENE_FORMATIONS";

/// **`MERCS_WAY_OUT=backs-off|on`, `presses|off|before` or `classic`**: what
/// an AI ground actor does that drives and gets nowhere (`RULE` 157, ADR
/// 0331, `mercs_sim::way_out`). `backs-off` is Enhanced's column, `presses`
/// Classic's and every flight's before the version. The other one in either
/// makes a flight Custom.
pub const WAY_OUT_LEVER: &str = "MERCS_WAY_OUT";

/// **`MERCS_WAKE_TOGETHER=together|on`, `alone|off|before` or `classic`**:
/// whether the held Mechs near one that is hit wake with it (`RULE` 158, ADR
/// 0334, `mercs_sim::wake_together`). `together` is Enhanced's column,
/// `alone` Classic's and every flight's before the version. The other one in
/// either makes a flight Custom.
pub const WAKE_TOGETHER_LEVER: &str = "MERCS_WAKE_TOGETHER";

/// **`MERCS_QUICK_START=quick|on`, `cold|off|before` or `classic`**: how long
/// a held Mech woken by an attack takes to start up (`RULE` 159, ADR 0334,
/// `mercs_sim::quick_start`). `quick` is Enhanced's column, `cold` Classic's
/// and every flight's before the version. The other one in either makes a
/// flight Custom.
pub const QUICK_START_LEVER: &str = "MERCS_QUICK_START";

/// **`MERCS_RANGE_FALLOFF=falls|on`, `whole|off|before` or `classic`**:
/// whether a shot does less damage past its listed range (`RULE` 160, ADR
/// 0335, `mercs_sim::range_falloff`). `falls` is Enhanced's column, `whole`
/// Classic's and every flight's before the version. The other one in either
/// makes a flight Custom.
pub const RANGE_FALLOFF_LEVER: &str = "MERCS_RANGE_FALLOFF";

/// **`MERCS_LONG_FIRE=long|on`, `listed|off|before` or `classic`**: whether
/// an AI pilot fires past his weapons' listed range at who attacked him
/// (`RULE` 161, ADR 0335, `mercs_sim::long_fire`). `long` is Enhanced's
/// column, `listed` Classic's and every flight's before the version. The
/// other one in either makes a flight Custom.
pub const LONG_FIRE_LEVER: &str = "MERCS_LONG_FIRE";

/// **`MERCS_LANDING=hover|authored|original|classic|off` or `ground|on`**:
/// whether a scripted craft that lands comes to rest on the ground (`RULE`
/// 121, ADR 0243, `mercs_sim::path_ground`). `ground` is Enhanced's column,
/// and Classic's from `RULE` 128 (the owner on checklist 4), a one-shot path
/// task whose path ends coming down near the ground let down or lifted after
/// it ends until its base stands on the highest ground under it (rec2scn1's
/// DropShips); `hover` (or `classic`, which keeps the meaning it had when it
/// was Classic's column, 121 to 127) both builds' end, 4.4 to 4.9 m short of
/// its last point. Any value against the column makes a flight Custom:
/// `hover` under Classic flies Classic before 128, as a Custom flight.
pub const LANDING_LEVER: &str = "MERCS_LANDING";

/// **`MERCS_MECH_GAIT=recovered|original|classic|off` or `planted|on`**: how
/// a Mech's legs are drawn (`RULE` 83, ADR 0109). `recovered` is the
/// original's cycle on the tick, Classic's; `planted` the feet planted by
/// inverse kinematics, Enhanced's. Presentation only. Either makes a flight
/// Custom against the other column. `MERCS_MECH_GAIT_<FIELD>`, one for each
/// field of the planted walk's tuning (`crate::mech_gait::TUNING_LEVERS`),
/// tune it for a review.
pub const MECH_GAIT_LEVER: &str = "MERCS_MECH_GAIT";
/// **`MERCS_CRAFT_COURSE=cached|prompt`**: a flying craft re-probes its way
/// at both builds' cached refresh, or at the player's cadence, both
/// presets' (R13; `RULE` version 63). Against the column, a flight reads
/// Custom.
pub const CRAFT_COURSE_LEVER: &str = "MERCS_CRAFT_COURSE";
/// **`MERCS_FORMATION_FRAME=before|scene`**: a formation slot turned as the
/// archive's frame reads it by the scene's heading, this project's misread
/// from 2026-09-12 (every member mirrored across its group's facing), or
/// taken into the scene's frame with its marker, both presets' (R14; `RULE`
/// version 64). Against the column, a flight reads Custom.
pub const FORMATION_FRAME_LEVER: &str = "MERCS_FORMATION_FRAME";
/// **`MERCS_FLAMER_HEAT_CAP=off|<n>`**: a flamer's and a PPC's hit whole at
/// any heat, both builds' rule and this project's before (`off`, or
/// `before`, `uncapped`, `none`), or capped at `n` whole heat, 1 to 255
/// (`on` is the owner's 90); both presets cap both at 90 (D10, D10b; `RULE`
/// version 65). The name is D10's, from before the PPCs joined; it still
/// works, and [`TARGET_HEAT_CAP_LEVER`] is the same lever by a name that
/// does not mislead (it wins when both are set). Against the column, a
/// flight reads Custom.
pub const FLAMER_HEAT_CAP_LEVER: &str = "MERCS_FLAMER_HEAT_CAP";
/// **`MERCS_TARGET_HEAT_CAP=off|<n>`**: [`FLAMER_HEAT_CAP_LEVER`] by the name
/// that covers what it caps since D10b, the heat a flamer's or a PPC's hit
/// adds to the Mech it strikes; the same words.
pub const TARGET_HEAT_CAP_LEVER: &str = "MERCS_TARGET_HEAT_CAP";

/// [`FLAMER_HEAT_CAP_LEVER`]'s words: `off` (`before`, `uncapped`, `none`)
/// uncapped, `on` the owner's 90, a whole number from 1 to 255 that cap; a
/// cap of 0 or anything else says nothing.
fn flamer_heat_cap_lever(value: Option<&str>) -> Option<mercs_campaign::ruleset::FlamerHeatCap> {
    use mercs_campaign::ruleset::{FLAMER_HEAT_CAP, FlamerHeatCap};
    let value = value?.trim();
    if ["off", "before", "uncapped", "none"]
        .iter()
        .any(|word| value.eq_ignore_ascii_case(word))
    {
        return Some(FlamerHeatCap::Uncapped);
    }
    if value.eq_ignore_ascii_case("on") {
        return Some(FlamerHeatCap::At(FLAMER_HEAT_CAP));
    }
    match value.parse::<u8>() {
        Ok(cap) if cap > 0 => Some(FlamerHeatCap::At(cap)),
        _ => {
            eprintln!(
                "{FLAMER_HEAT_CAP_LEVER}={value}: not off, on or a cap from 1 to 255; ignored"
            );
            None
        }
    }
}

/// **`MERCS_TANK_DRIVE=held|ordered|fighting|armed|split`**: bet2's friendly
/// tank takes an order that sends it somewhere only once it is out of the
/// fight it holds, both builds'; as the order comes, holding fire on its
/// way (R15's); as the order comes with its turret on its attacker on the
/// rounds its fight left it (`fighting`; R15s; `RULE` version 66); or so
/// with its bins filled back to the rounds it was built with as it goes,
/// both presets' at 75 to 78 (`armed` or `on`; R15u; `RULE` version 75),
/// or to a ration of them (`armed:0.25`, `armed:0.5` Classic's since 79,
/// `armed:0.75`; R15u); or its fight split between two LBTs, no rounds
/// back (`split`, Enhanced's since `RULE` 79). `classic` is Classic's column
/// whatever its ration (round eleven, the launcher's Classic block), not
/// `original`, both builds' hold. Against the column, a flight reads Custom.
pub const TANK_DRIVE_LEVER: &str = "MERCS_TANK_DRIVE";

/// [`TANK_DRIVE_LEVER`]'s ration, `armed:<f>`: quarters 1 to 3 of its
/// built rounds (`armed:1` is `armed`); anything else says nothing.
fn tank_ration(value: Option<&str>) -> Option<u8> {
    let f = value?
        .trim()
        .strip_prefix("armed:")?
        .trim()
        .parse::<f32>()
        .ok()?;
    let quarters = (f * 4.0).round();
    (1.0..=3.0).contains(&quarters).then_some(quarters as u8)
}
/// **`MERCS_TANK_ARMOUR=authored|doubled|on|rear:<k>|<n>`**: bet2's
/// friendly tank on its chassis' armour, both builds'; twice that (R15's
/// first build); its rear as its front, then four times, both presets' at
/// 66 to 78 (`on`; R15s; `RULE` version 66; Classic's x1.75 and Enhanced's
/// x5.25 since 79 are `rear:1.75` and `rear:5.25`), or `k` times
/// (`rear:<k>`, 1 to 127); or `n` times front and rear (2 to 127; R15r's
/// was 20). `classic` is Classic's column whatever its factor (round
/// eleven, the launcher's Classic block), not `original`, the chassis'
/// own. Against the column, a flight reads Custom.
pub const TANK_ARMOUR_LEVER: &str = "MERCS_TANK_ARMOUR";

/// [`TANK_ARMOUR_LEVER`]'s words: `authored` (`original`, `off`) its own,
/// `doubled` twice, `on` the column's, `classic` Classic's column today,
/// `rear:<x>` its rear as its front x
/// times, to the nearest quarter (0.25 to 24, or a whole factor to 31:
/// `rear:1.5`; R15u), a whole number from 2 to 127 that factor (1 its own);
/// anything else says nothing.
fn tank_armour_lever(value: Option<&str>) -> Option<mercs_campaign::ruleset::TankArmour> {
    use mercs_campaign::ruleset::{TANK_ARMOUR_QUARTERS, TankArmour};
    let value = value?.trim();
    if ["authored", "original", "off"]
        .iter()
        .any(|word| value.eq_ignore_ascii_case(word))
    {
        return Some(TankArmour::AsAuthored);
    }
    if value.eq_ignore_ascii_case("classic") {
        return Some(mercs_campaign::ruleset::Rules::CLASSIC.tank_armour);
    }
    if value.eq_ignore_ascii_case("doubled") {
        return Some(TankArmour::Times(2));
    }
    if value.eq_ignore_ascii_case("on") {
        return Some(TankArmour::RearAsFront(TANK_ARMOUR_QUARTERS));
    }
    if let Some(k) = value.strip_prefix("rear:") {
        if let Ok(x) = k.trim().parse::<f32>() {
            let quarters = (x * 4.0).round();
            if (1.0..=96.0).contains(&quarters)
                || (quarters <= 124.0 && quarters % 4.0 == 0.0 && quarters > 0.0)
            {
                return Some(TankArmour::RearAsFront(quarters as u16));
            }
        }
    } else {
        match value.parse::<u8>() {
            Ok(1) => return Some(TankArmour::AsAuthored),
            Ok(k @ 2..=127) => return Some(TankArmour::Times(k)),
            _ => {}
        }
    }
    eprintln!(
        "{TANK_ARMOUR_LEVER}={value}: not authored, doubled, on, classic, rear:<1 to 127> or a factor from 2 to 127; ignored"
    );
    None
}

/// **`MERCS_HELD_WAKE=authored|sighted`**: lut4scn1's three dormant groups
/// and lut2scn1's and lut5scn1's timed holds held as both builds hold them
/// (asleep until their record or an attack), or waking when a hostile
/// comes inside their sighting range, both presets' (R16, R16r; `RULE`
/// version 67). Against the column, a flight reads Custom.
pub const HELD_WAKE_LEVER: &str = "MERCS_HELD_WAKE";
/// **`MERCS_CRAFT_DEFENCE=authored|engaged`**: wol1scn1's defenders sent
/// at the rescue helicopter only by the table's own order, both builds,
/// or each sighting it inside its sighting range while it is not
/// engaging and no hostile is inside that range, and turning from it on
/// the player or a lancemate who comes inside it, both presets' (R16,
/// R16r; `RULE` version 67). Against the column, a flight reads Custom.
pub const CRAFT_DEFENCE_LEVER: &str = "MERCS_CRAFT_DEFENCE";
/// **`MERCS_DEPENDENCY_REPAIRS=authored|corrected`**: the mission tables'
/// dependencies as authored, both builds' and this project's before `RULE`
/// version 68 (gra3's deserter on Nav Alpha ends nothing), or repaired
/// (G15r: he takes the bribe, the mission failed). Against the column, a
/// flight reads Custom.
pub const DEPENDENCY_REPAIRS_LEVER: &str = "MERCS_DEPENDENCY_REPAIRS";

/// **`MERCS_SPA3_PACE=original|ground|<2..99>`**: spa3's actors at both
/// builds' pace (every actor's movement over the station's 0.3 g, 3.33
/// times the ground maps'); at the ground maps', both presets' (`ground` or
/// `on`; R17; `RULE` version 69); or at that share of both builds' speed,
/// in hundredths. Against the column, a flight reads Custom.
pub const SPA3_PACE_LEVER: &str = "MERCS_SPA3_PACE";

/// [`SPA3_PACE_LEVER`]'s words: `original` (`off`, `before`) both builds',
/// `ground` (`on`) the column's, a whole number from 2 to 99 that share
/// (100 both builds'); anything else says nothing.
fn spa3_pace_lever(value: Option<&str>) -> Option<mercs_campaign::ruleset::Spa3Pace> {
    use mercs_campaign::ruleset::Spa3Pace;
    let value = value?.trim();
    if ["original", "off", "before"]
        .iter()
        .any(|word| value.eq_ignore_ascii_case(word))
    {
        return Some(Spa3Pace::Original);
    }
    if ["ground", "on"]
        .iter()
        .any(|word| value.eq_ignore_ascii_case(word))
    {
        return Some(Spa3Pace::Ground);
    }
    match value.parse::<u8>() {
        Ok(100) => Some(Spa3Pace::Original),
        Ok(p @ 2..=99) => Some(Spa3Pace::Percent(p)),
        _ => {
            eprintln!(
                "{SPA3_PACE_LEVER}={value}: not original, ground or a share from 2 to 99; ignored"
            );
            None
        }
    }
}

/// **`MERCS_UNBOUND_TARGETS=pending|recovered|corrected`**: a mission
/// record that bound no target is kept pending, this project before;
/// answered on its first evaluation, both builds', a protect failing; or
/// answered so but a protect asked as one with nothing lost and mcc7's POW
/// Barracks bound, both presets' (G13; `RULE` version 61). Against the
/// column, a flight reads Custom.
pub const UNBOUND_TARGETS_LEVER: &str = "MERCS_UNBOUND_TARGETS";

/// `MERCS_RELIEF`'s strength, when it names one: a finite number, zero or
/// more, as `mercs_terrain::parse_scale` reads the strength lever.
fn relief_strength(text: Option<String>) -> Option<f32> {
    text?
        .trim()
        .parse::<f32>()
        .ok()
        .filter(|s| s.is_finite() && *s >= 0.0)
}

#[cfg(test)]
#[test]
fn addons_custom_durability_round_trips_the_recorded_ruleset() {
    let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tools/addons/samples/endurance");
    let addons =
        mercs_addons::Resolved::resolve(vec![mercs_addons::Package::open(&folder).unwrap()])
            .unwrap();
    let mut overrides = overrides_from(|_| None);
    apply_addon_rules(&mut overrides, &addons);
    let custom = resolve(Ruleset::ENHANCED, &overrides);
    assert_eq!(
        custom.rules.preset(),
        mercs_campaign::ruleset::Preset::Custom
    );
    let bytes = mercs_campaign::save::encode_ruleset(&custom);
    let replay = mercs_campaign::save::decode_ruleset(&bytes).unwrap();
    assert_eq!(FlightRules::of(replay).durability, 2.0);
    let mut other = overrides_from(|name| (name == "MERCS_DURABILITY").then(|| "1.5".to_owned()));
    apply_addon_rules(&mut other, &addons);
    assert_eq!(other.durability_scale, Some(1.5));
}

fn apply_addon_rules(overrides: &mut Overrides, addons: &mercs_addons::Resolved) {
    if let Some(scale) = addons.durability_scale()
        && resolve(Ruleset::ENHANCED, overrides).rules == Ruleset::ENHANCED.rules
    {
        overrides.durability_scale = Some(scale);
    }
}

// Keep the launch and recording on the same resolved Custom ruleset.
// Replays have their own pin. Career and Classic flights never take this override.
fn flight_overrides(launch: Option<&Launch>) -> Overrides {
    let mut overrides = overrides_from_env();
    if launch.is_none()
        && let Ok(addons) = mercs_addons::active()
    {
        apply_addon_rules(&mut overrides, addons);
    }
    overrides
}

/// The ruleset a flight runs under, resolved in one place
/// ([ADR 0019](../../../docs/decisions/0019-one-ruleset-switch.md)): the
/// launch's, or Enhanced without a career, with the environment laid over.
pub fn flight_rules(launch: Option<&Launch>) -> FlightRules {
    if let Some(pinned) = pinned_ruleset() {
        return flight_rules_over(pinned, &overrides_from(|_| None));
    }
    flight_rules_over(
        launch.map_or(Ruleset::ENHANCED, |l| l.ruleset),
        &flight_overrides(launch),
    )
}

crate::flight_switch::flight_switch! {
    /// **The ruleset a recorded flight is replayed under**
    /// (`flight_record`): set before its mission is built, so the flight's
    /// rules are the recording's and not the environment's of the day. A
    /// flight's switch (`flight_switch`): each test thread's own under test.
    static PINNED_RULESET: Option<Ruleset> = None;
}

/// Pin the flight's ruleset, or `None` to read the launch and the
/// environment again.
pub fn pin_ruleset(ruleset: Option<Ruleset>) {
    PINNED_RULESET.set(ruleset);
}

fn pinned_ruleset() -> Option<Ruleset> {
    PINNED_RULESET.get()
}

/// **The ruleset a flight runs under**, as [`flight_rules`] resolves it:
/// the pinned one, or the launch's (Enhanced without one) with the
/// environment's overrides laid over. What a recording keeps.
#[must_use]
pub fn resolved_ruleset(launch: Option<&Launch>) -> Ruleset {
    pinned_ruleset().unwrap_or_else(|| {
        resolve(
            launch.map_or(Ruleset::ENHANCED, |l| l.ruleset),
            &flight_overrides(launch),
        )
    })
}

/// [`flight_rules`] over a named ruleset and overrides, without reading the
/// environment.
pub fn flight_rules_over(base: Ruleset, overrides: &Overrides) -> FlightRules {
    let resolved = resolve(base, overrides);
    // The column the levers land on (round eleven): the launcher's Classic
    // block over the default Enhanced career is Classic's, not Custom, when
    // it sets every column.
    if resolved.rules != base.rules {
        println!(
            "rules: the environment overrides the career's {:?} preset; the flight is {:?}",
            base.rules.preset(),
            resolved.rules.preset()
        );
    }
    if resolved.presentation != base.presentation {
        println!(
            "presentation: the environment overrides the career's {:?} preset; the flight is {:?}",
            base.presentation.preset(),
            resolved.presentation.preset()
        );
    }
    FlightRules::of(resolved)
}

pub use mercs_session::launch::chassis_of;

#[cfg(test)]
mod presentation_tests {
    use super::*;
    use std::collections::HashMap;

    fn overrides(pairs: &[(&str, &str)]) -> Overrides {
        let set: HashMap<String, String> = pairs
            .iter()
            .map(|(name, value)| (name.to_string(), value.to_string()))
            .collect();
        overrides_from(|name| set.get(name).cloned())
    }

    /// A value as text, so one table holds every rule's type.
    fn d(value: impl std::fmt::Debug) -> String {
        format!("{value:?}")
    }

    /// The two presets in the tables' column order, by name.
    const PRESETS: [(&str, Ruleset); 2] = [
        ("Classic", Ruleset::CLASSIC),
        ("Enhanced", Ruleset::ENHANCED),
    ];

    /// Classic alone, for a row that asks only it.
    const CLASSIC: [(&str, Ruleset); 1] = [("Classic", Ruleset::CLASSIC)];

    /// What a word gives where it says nothing: the preset's own column.
    const COLUMN: &str = "";

    /// **One rule's lever** (step C12 of the tests' audit, 2026-12-08): the
    /// field a flight resolves (as text), each preset's column, and what the
    /// lever's words give over either preset. `test` names the test the row
    /// replaces, and a failing check names it, the preset and the word.
    struct LeverRow {
        test: &'static str,
        read: fn(&FlightRules) -> String,
        /// Classic's column, then Enhanced's: what the career gives with no
        /// word said ([`COLUMN`]: not checked), or, for a row with no lever,
        /// with `also` said.
        columns: [&'static str; 2],
        lever: &'static str,
        /// Words (space-separated) and what each gives over either preset;
        /// [`COLUMN`] is the preset's own column.
        words: &'static [(&'static str, &'static str)],
        /// The career the words are said over: the preset, or the preset
        /// with the rule moved (to its value before, as an older save has it).
        career: fn(&mut Ruleset),
        /// Other levers' words said with each of the lever's words.
        also: &'static [(&'static str, &'static str)],
    }

    /// A row's defaults: the preset itself, no other lever.
    const ROW: LeverRow = LeverRow {
        test: "",
        read: |_| String::new(),
        columns: [COLUMN, COLUMN],
        lever: "",
        words: &[],
        career: |_| {},
        also: &[],
    };

    /// **One rule's recording** (step C12): a career recorded at `at`, the
    /// version before the rule's unless the row says otherwise, replays with
    /// `replays`, and the lever's words over it give what each says.
    struct RecordingRow {
        test: &'static str,
        read: fn(&FlightRules) -> String,
        /// The careers recorded: a preset, both, or one with a value moved.
        careers: Vec<Ruleset>,
        at: u16,
        /// Bytes as `at` stored them: the version that appended the byte (its
        /// first), the value today's encoding writes, the value `at` wrote.
        stored: &'static [(u16, u8, u8)],
        /// What the recording replays with ([`COLUMN`]: what the career
        /// flies with today).
        replays: &'static str,
        words: &'static [(&'static [(&'static str, &'static str)], &'static str)],
    }

    /// **How many bytes of `flown` a reader at `version` reads**: the shortest
    /// cut [`mercs_campaign::save::decode_ruleset`] reads whole, asked of the
    /// reader itself, so no test keeps a count of the bytes later rules
    /// appended (each new rule moved every such count). A byte the older
    /// reader refuses (a value a later rule gave it) is set, on a copy, to
    /// the first value it takes: the count is the same.
    fn cut_at(flown: &[u8], version: u16) -> usize {
        use mercs_campaign::save::{SaveError, decode_ruleset};
        let mut probe = flown.to_vec();
        probe[..2].copy_from_slice(&version.to_le_bytes());
        let mut cut = 2;
        loop {
            match decode_ruleset(&probe[..cut]) {
                Ok(_) => return cut,
                Err(SaveError::Truncated { .. }) => {
                    cut += 1;
                    assert!(
                        cut <= probe.len(),
                        "a reader at {version} reads past today's {} bytes",
                        probe.len()
                    );
                }
                Err(SaveError::Invalid { field, .. }) => {
                    let at = cut - 1;
                    let taken = (0..=u8::MAX).find(|&value| {
                        let mut tried = probe[..cut].to_vec();
                        tried[at] = value;
                        !matches!(decode_ruleset(&tried), Err(SaveError::Invalid { .. }))
                    });
                    probe[at] = taken.unwrap_or_else(|| {
                        panic!("no value of {field} (byte {at}) that a reader at {version} takes")
                    });
                }
                Err(other) => panic!("a reader at {version}: {other:?}"),
            }
        }
    }

    /// **`career` as a recording made at `at` stored it**: today's encoding,
    /// the bytes `stored` names set back to what `at` wrote, cut to what a
    /// reader at `at` reads ([`cut_at`]) and decoded.
    fn recording(career: &Ruleset, at: u16, stored: &[(u16, u8, u8)], test: &str) -> Ruleset {
        let mut flown = mercs_campaign::save::encode_ruleset(career);
        for &(version, today, then) in stored {
            let byte = cut_at(&flown, version - 1);
            assert_eq!(
                flown[byte], today,
                "{test}: version {version}'s byte as today's encoding writes it"
            );
            flown[byte] = then;
        }
        flown.truncate(cut_at(&flown, at));
        flown[..2].copy_from_slice(&at.to_le_bytes());
        mercs_campaign::save::decode_ruleset(&flown)
            .unwrap_or_else(|error| panic!("{test}: a recording at {at} decodes: {error:?}"))
    }

    /// **Every rule's column in each preset, and what its lever's words give**
    /// (the tests' audit's step C12: one test a rule, each "... unless the
    /// lever or the recording says", folded into a row a rule). A rule lane
    /// adds its rule's row to [`lever_rows`] and edits no other.
    #[test]
    fn every_rule_by_preset_and_lever_words() {
        let mut checks = 0;
        for row in lever_rows() {
            for (column, (name, preset)) in row.columns.iter().zip(PRESETS) {
                let mut career = preset;
                (row.career)(&mut career);
                let said = |word: Option<&str>| {
                    let mut pairs = Vec::new();
                    if word.is_some() || row.lever.is_empty() {
                        pairs.extend_from_slice(row.also);
                    }
                    pairs.extend(word.map(|word| (row.lever, word)));
                    (row.read)(&flight_rules_over(career, &overrides(&pairs)))
                };
                if *column != COLUMN {
                    assert_eq!(said(None), *column, "{}: {name}'s column", row.test);
                    checks += 1;
                }
                for (words, gives) in row.words {
                    let gives = if *gives == COLUMN { column } else { gives };
                    for word in words.split_whitespace() {
                        assert_eq!(
                            said(Some(word)),
                            *gives,
                            "{}: {name} with {}={word} and {:?}",
                            row.test,
                            row.lever,
                            row.also
                        );
                        checks += 1;
                    }
                }
            }
        }
        // A word that moves a rule off a preset's column makes the career
        // Custom (the launcher's Classic block sets every column).
        for (test, presets, lever, words) in CUSTOM {
            for (name, preset) in presets {
                for word in words.split_whitespace() {
                    let resolved = resolve(*preset, &overrides(&[(lever, word)]));
                    assert_eq!(
                        resolved.rules.preset(),
                        mercs_campaign::ruleset::Preset::Custom,
                        "{test}: {word} under {name}"
                    );
                    checks += 1;
                }
            }
        }
        println!("every_rule_by_preset_and_lever_words: {checks} checks");
    }

    /// **Every rule's recording made before it replays without it**, and
    /// the lever's words still move it (step C12): the cut is the reader's
    /// own ([`cut_at`]), so a new rule adds its row to [`recording_rows`]
    /// and edits no other.
    #[test]
    fn every_rule_by_recording_version() {
        let mut checks = 0;
        for row in recording_rows() {
            for career in &row.careers {
                let recorded = recording(career, row.at, row.stored, row.test);
                let name = d(career.rules.preset());
                let said = |pairs: &[(&str, &str)]| {
                    (row.read)(&flight_rules_over(recorded, &overrides(pairs)))
                };
                let replays = if row.replays == COLUMN {
                    (row.read)(&flight_rules_over(*career, &overrides(&[])))
                } else {
                    row.replays.to_owned()
                };
                assert_eq!(
                    said(&[]),
                    replays,
                    "{}: {name} recorded at {}",
                    row.test,
                    row.at
                );
                checks += 1;
                for (pairs, gives) in row.words {
                    assert_eq!(
                        said(pairs),
                        *gives,
                        "{}: {name} recorded at {} with {pairs:?}",
                        row.test,
                        row.at
                    );
                    checks += 1;
                }
            }
        }
        println!("every_rule_by_recording_version: {checks} checks");
    }

    /// Words that move a rule off a preset's column, each making the career
    /// Custom: the test, the presets asked, the lever, the words.
    #[allow(clippy::type_complexity)]
    const CUSTOM: [(&str, &[(&str, Ruleset)], &str, &str); 3] = [
        (
            "spa3_moves_at_the_ground_s_pace_unless_the_lever_or_the_recording_says",
            &PRESETS,
            SPA3_PACE_LEVER,
            "original",
        ),
        (
            "the_landing_is_the_columns_unless_the_lever_or_the_recording_says",
            &CLASSIC,
            LANDING_LEVER,
            "hover classic",
        ),
        (
            "the_ai_lead_is_the_columns_unless_the_lever_or_the_recording_says",
            &CLASSIC,
            AI_LEAD_LEVER,
            "bearing classic",
        ),
    ];

    /// [`every_rule_by_preset_and_lever_words`]'s rows, a rule each (a rule
    /// with two fields or a second reader has a row for each), in the order
    /// the rules arrived.
    fn lever_rows() -> Vec<LeverRow> {
        use crate::world_repair::options;
        use mercs_campaign::ruleset as r;
        vec![
            LeverRow {
                test: "the_missiles_aim_by_the_preset_unless_the_lever_or_the_recording_says",
                read: |f| d(f.missile_aim),
                columns: ["Original", "SphereCentre"],
                lever: MISSILE_AIM_LEVER,
                words: &[
                    ("sphere centre off", "SphereCentre"),
                    ("original", "Original"),
                    ("strike", "Strike"),
                    ("nonsense", COLUMN),
                ],
                ..ROW
            },
            LeverRow {
                test: "the_nuke_markers_pass_through_unless_the_lever_or_the_recording_says_solid",
                read: |f| d(f.nuke_markers_pass_through),
                columns: ["true", "true"],
                lever: NUKE_MARKERS_LEVER,
                words: &[("solid classic", "false"), ("nonsense", COLUMN)],
                ..ROW
            },
            LeverRow {
                test: "the_nuke_markers_pass_through_unless_the_lever_or_the_recording_says_solid",
                read: |f| d(f.nuke_markers_pass_through),
                columns: ["false", "false"],
                lever: NUKE_MARKERS_LEVER,
                words: &[("through", "true")],
                career: |c| c.rules.nuke_markers = r::NukeMarkers::Solid,
                ..ROW
            },
            LeverRow {
                test: "the_wreck_parts_are_gathered_unless_the_lever_or_the_recording_says_authored",
                read: |f| d(f.wreck_parts),
                columns: ["Gathered", "Gathered"],
                lever: WRECK_PARTS_LEVER,
                words: &[("authored classic off", "Authored"), ("nonsense", COLUMN)],
                ..ROW
            },
            LeverRow {
                test: "the_wreck_parts_are_gathered_unless_the_lever_or_the_recording_says_authored",
                read: |f| d(f.wreck_parts),
                columns: ["Authored", "Authored"],
                lever: WRECK_PARTS_LEVER,
                words: &[("gathered", "Gathered")],
                career: |c| c.rules.wreck_parts = r::WreckParts::Authored,
                ..ROW
            },
            LeverRow {
                test: "empty_sections_stand_unless_the_lever_or_the_recording_says_lost",
                read: |f| d(f.empty_sections),
                columns: ["Standing", "Standing"],
                lever: EMPTY_SECTIONS_LEVER,
                words: &[("lost off LOST", "Lost"), ("nonsense", COLUMN)],
                ..ROW
            },
            LeverRow {
                test: "the_disable_objective_follows_the_preset_unless_the_lever_or_the_recording_says",
                read: |f| d(f.disable_on_leg),
                columns: ["Deadline", "LegLost"],
                lever: DISABLE_ON_LEG_LEVER,
                words: &[
                    ("deadline classic off DEADLINE", "Deadline"),
                    ("leg on", "LegLost"),
                    ("nonsense", COLUMN),
                ],
                ..ROW
            },
            LeverRow {
                test: "the_relief_ai_follows_the_preset_unless_the_lever_or_the_recording_says",
                read: |f| d(f.relief_ai),
                columns: ["Recovered", "Aware"],
                lever: RELIEF_AI_LEVER,
                words: &[
                    ("recovered classic off RECOVERED", "Recovered"),
                    ("aware on", "Aware"),
                    ("nonsense", COLUMN),
                ],
                ..ROW
            },
            LeverRow {
                test: "the_pair_frame_flyers_and_head_follow_the_rules_unless_a_lever_or_the_recording_says",
                read: |f| d((f.pair_frame, f.flyer_class, f.head_throw)),
                columns: ["(Origins, Drawn, Thrown)", "(Origins, Drawn, Thrown)"],
                ..ROW
            },
            LeverRow {
                test: "the_pair_frame_flyers_and_head_follow_the_rules_unless_a_lever_or_the_recording_says",
                read: |f| d(f.pair_frame),
                lever: PAIR_FRAME_LEVER,
                words: &[
                    ("positions OFF", "Positions"),
                    ("vehicles", "Vehicles"),
                    ("origins nonsense", "Origins"),
                ],
                ..ROW
            },
            LeverRow {
                test: "the_pair_frame_flyers_and_head_follow_the_rules_unless_a_lever_or_the_recording_says",
                read: |f| d(f.flyer_class),
                lever: FLYER_CLASS_LEVER,
                words: &[("rest", "RestHeight"), ("drawn", "Drawn")],
                ..ROW
            },
            LeverRow {
                test: "the_pair_frame_flyers_and_head_follow_the_rules_unless_a_lever_or_the_recording_says",
                read: |f| d(f.head_throw),
                lever: HEAD_THROW_LEVER,
                words: &[("kept", "Kept"), ("thrown", "Thrown")],
                ..ROW
            },
            LeverRow {
                test: "the_structures_are_settled_unless_the_lever_or_the_recording_says_authored",
                read: |f| d(f.structure_footing),
                columns: ["SettledDoubtful", "SettledDoubtful"],
                lever: WORLD_SETTLE_LEVER,
                words: &[
                    ("authored classic off", "Authored"),
                    ("sig2", "Settled"),
                    ("census", "SettledAll"),
                    ("nonsense", COLUMN),
                ],
                ..ROW
            },
            LeverRow {
                test: "the_structures_are_settled_unless_the_lever_or_the_recording_says_authored",
                read: |f| d(f.structure_footing),
                columns: ["Authored", "Authored"],
                lever: WORLD_SETTLE_LEVER,
                words: &[("settled", "SettledDoubtful")],
                career: |c| c.rules.structure_footing = r::StructureFooting::Authored,
                ..ROW
            },
            LeverRow {
                test: "a_dead_flyer_and_a_walk_off_fall_unless_the_lever_or_the_recording_says",
                read: |f| d((f.flyer_wrecks, f.walk_off)),
                columns: ["(Fall, Fall)", "(Fall, Fall)"],
                lever: FLYER_WRECKS_LEVER,
                words: &[("nonsense", COLUMN)],
                also: &[(WALK_OFF_LEVER, "nonsense")],
                ..ROW
            },
            LeverRow {
                test: "a_dead_flyer_and_a_walk_off_fall_unless_the_lever_or_the_recording_says",
                read: |f| d(f.flyer_wrecks),
                lever: FLYER_WRECKS_LEVER,
                words: &[("hover classic off", "Hover")],
                ..ROW
            },
            LeverRow {
                test: "a_dead_flyer_and_a_walk_off_fall_unless_the_lever_or_the_recording_says",
                read: |f| d(f.walk_off),
                lever: WALK_OFF_LEVER,
                words: &[("follow off", "Follow")],
                ..ROW
            },
            LeverRow {
                test: "a_dead_flyer_and_a_walk_off_fall_unless_the_lever_or_the_recording_says",
                read: |f| d((f.flyer_wrecks, f.walk_off)),
                columns: ["(Hover, Follow)", "(Hover, Follow)"],
                lever: FLYER_WRECKS_LEVER,
                words: &[("fall", "(Fall, Fall)")],
                career: |c| {
                    c.rules.flyer_wrecks = r::FlyerWrecks::Hover;
                    c.rules.walk_off = r::WalkOff::Follow;
                },
                also: &[(WALK_OFF_LEVER, "fall")],
            },
            LeverRow {
                test: "buz1_s_mesa_is_lowered_unless_the_lever_or_the_recording_says",
                read: |f| d(f.buz1_mesa),
                columns: ["Mended", "Mended"],
                lever: BUZ1_MESA_LEVER,
                words: &[
                    ("authored tall original off", "Authored"),
                    ("w12 unmended", "Lowered"),
                    ("nonsense", COLUMN),
                ],
                ..ROW
            },
            LeverRow {
                test: "buz1_s_mesa_is_lowered_unless_the_lever_or_the_recording_says",
                read: |f| d(f.buz1_mesa),
                columns: ["Authored", "Authored"],
                lever: BUZ1_MESA_LEVER,
                words: &[("lowered on mended", "Mended")],
                career: |c| c.rules.buz1_mesa = r::Buz1Mesa::Authored,
                ..ROW
            },
            LeverRow {
                test: "splash_and_wreck_burn_are_both_builds_unless_the_lever_or_the_recording_says",
                read: |f| d((f.splash_centre, f.wreck_burn)),
                columns: ["(Origin, Follows)", "(Origin, Follows)"],
                lever: SPLASH_CENTRE_LEVER,
                words: &[("nonsense", COLUMN)],
                also: &[(WRECK_BURN_LEVER, "x")],
                ..ROW
            },
            LeverRow {
                test: "splash_and_wreck_burn_are_both_builds_unless_the_lever_or_the_recording_says",
                read: |f| d(f.splash_centre),
                lever: SPLASH_CENTRE_LEVER,
                words: &[("position feet off", "Position")],
                ..ROW
            },
            LeverRow {
                test: "splash_and_wreck_burn_are_both_builds_unless_the_lever_or_the_recording_says",
                read: |f| d(f.wreck_burn),
                lever: WRECK_BURN_LEVER,
                words: &[("at-death stays off", "AtDeath")],
                ..ROW
            },
            LeverRow {
                test: "splash_and_wreck_burn_are_both_builds_unless_the_lever_or_the_recording_says",
                read: |f| d((f.splash_centre, f.wreck_burn)),
                columns: ["(Position, AtDeath)", "(Position, AtDeath)"],
                lever: SPLASH_CENTRE_LEVER,
                words: &[("origin", "(Origin, Follows)")],
                career: |c| {
                    c.rules.splash_centre = r::SplashCentre::Position;
                    c.rules.wreck_burn = r::WreckBurn::AtDeath;
                },
                also: &[(WRECK_BURN_LEVER, "follows")],
            },
            LeverRow {
                test: "the_ai_probe_follows_the_preset_unless_the_lever_or_the_recording_says",
                read: |f| d(f.ai_probe),
                columns: ["Level", "Ground"],
                lever: AI_PROBE_LEVER,
                words: &[
                    ("level classic recovered off LEVEL", "Level"),
                    ("ground on", "Ground"),
                    ("nonsense", COLUMN),
                ],
                ..ROW
            },
            LeverRow {
                test: "the_path_tasks_are_corrected_unless_the_lever_or_the_recording_says",
                read: |f| d(f.path_repairs),
                columns: ["Corrected", "Corrected"],
                lever: PATH_REPAIRS_LEVER,
                words: &[("before off original", "Before"), ("nonsense", COLUMN)],
                ..ROW
            },
            LeverRow {
                test: "the_path_tasks_are_corrected_unless_the_lever_or_the_recording_says",
                read: |f| d(f.path_repairs),
                columns: ["Before", "Before"],
                lever: PATH_REPAIRS_LEVER,
                words: &[("corrected", "Corrected")],
                career: |c| c.rules.path_repairs = r::PathRepairs::Before,
                ..ROW
            },
            LeverRow {
                test: "the_difficulty_is_medium_unless_the_lever_or_the_recording_says",
                read: |f| d(f.difficulty),
                columns: ["Some(Medium)", "Some(Medium)"],
                lever: DIFFICULTY_LEVER,
                words: &[
                    ("easy", "Some(Easy)"),
                    ("MEDIUM", "Some(Medium)"),
                    ("hard", "Some(Hard)"),
                    ("none off", "None"),
                    ("nonsense", COLUMN),
                ],
                ..ROW
            },
            LeverRow {
                test: "the_difficulty_is_medium_unless_the_lever_or_the_recording_says",
                read: |f| d(f.durability),
                columns: ["1.0", "1.0"],
                ..ROW
            },
            LeverRow {
                test: "a_splash_reaches_by_the_stored_sphere_unless_the_lever_or_the_recording_says",
                read: |f| d(f.splash_sphere),
                columns: ["BoxCentre", "BoxCentre"],
                lever: SPLASH_SPHERE_LEVER,
                words: &[("origin before", "Origin"), ("nonsense", COLUMN)],
                ..ROW
            },
            LeverRow {
                test: "a_splash_reaches_by_the_stored_sphere_unless_the_lever_or_the_recording_says",
                read: |f| d(f.splash_sphere),
                columns: ["Origin", "Origin"],
                lever: SPLASH_SPHERE_LEVER,
                words: &[("centre", "BoxCentre")],
                career: |c| c.rules.splash_sphere = r::SplashSphere::Origin,
                ..ROW
            },
            LeverRow {
                test: "the_map_s_gravity_and_spa2_s_repairs_hold_unless_the_lever_or_the_recording_says",
                read: |f| d((f.actor_gravity, f.spa2_repairs)),
                columns: ["(Map, Corrected)", "(Map, Corrected)"],
                lever: ACTOR_GRAVITY_LEVER,
                words: &[("nonsense", COLUMN)],
                also: &[(SPA2_REPAIRS_LEVER, "nonsense")],
                ..ROW
            },
            LeverRow {
                test: "the_map_s_gravity_and_spa2_s_repairs_hold_unless_the_lever_or_the_recording_says",
                read: |f| d((f.actor_gravity, f.spa2_repairs)),
                lever: ACTOR_GRAVITY_LEVER,
                words: &[("standard", "(Standard, Before)")],
                also: &[(SPA2_REPAIRS_LEVER, "before")],
                ..ROW
            },
            LeverRow {
                test: "spawns_are_set_down_unless_the_lever_or_the_recording_says",
                read: |f| d(f.spawn_drop),
                columns: ["OnSupport", "OnSupport"],
                lever: SPAWN_DROP_LEVER,
                words: &[("fall", "Fall"), ("nonsense", COLUMN)],
                ..ROW
            },
            LeverRow {
                test: "the_jump_gate_asks_a_mech_alone_unless_the_lever_or_the_recording_says",
                read: |f| d(f.manoeuvre_gate),
                columns: ["Mechs", "Mechs"],
                lever: MANOEUVRE_GATE_LEVER,
                words: &[("every", "Every"), ("nonsense", COLUMN)],
                ..ROW
            },
            LeverRow {
                test: "the_ai_steering_follows_the_preset_unless_the_lever_or_the_recording_says",
                read: |f| d(f.ai_steering),
                columns: ["Recovered", "Round"],
                lever: AI_STEERING_LEVER,
                words: &[
                    ("recovered classic off original RECOVERED", "Recovered"),
                    ("round on", "Round"),
                    ("nonsense", COLUMN),
                ],
                ..ROW
            },
            LeverRow {
                test: "the_mission_tables_are_repaired_unless_the_lever_or_the_recording_says",
                read: |f| d(f.objective_repairs),
                columns: ["Closed", "Closed"],
                lever: OBJECTIVE_REPAIRS_LEVER,
                words: &[
                    ("authored before off", "Authored"),
                    ("corrected on repaired", "Corrected"),
                    ("closed classic enhanced", "Closed"),
                    ("nonsense", COLUMN),
                ],
                ..ROW
            },
            LeverRow {
                test: "the_start_and_the_side_follow_the_preset_unless_the_lever_or_the_recording_says",
                read: |f| d((f.spawn_placement, f.obstacle_side)),
                columns: ["(Beside, Clear)", "(Beside, Clear)"],
                lever: SPAWN_PLACEMENT_LEVER,
                words: &[("nonsense", COLUMN)],
                also: &[(AI_SIDE_LEVER, "nonsense")],
                ..ROW
            },
            LeverRow {
                test: "the_start_and_the_side_follow_the_preset_unless_the_lever_or_the_recording_says",
                read: |f| d(f.spawn_placement),
                lever: SPAWN_PLACEMENT_LEVER,
                words: &[
                    ("authored classic inside", "Authored"),
                    ("beside", "Beside"),
                ],
                ..ROW
            },
            LeverRow {
                test: "the_start_and_the_side_follow_the_preset_unless_the_lever_or_the_recording_says",
                read: |f| d(f.obstacle_side),
                lever: AI_SIDE_LEVER,
                words: &[("centre center recovered", "Centre")],
                ..ROW
            },
            LeverRow {
                test: "the_world_collision_is_both_builds_unless_the_lever_or_the_recording_says",
                read: |f| d(f.world_collision),
                columns: ["Recovered", "Recovered"],
                lever: WORLD_COLLISION_LEVER,
                words: &[("before off kept BEFORE", "Before"), ("nonsense", COLUMN)],
                ..ROW
            },
            LeverRow {
                test: "the_course_is_held_unless_the_lever_or_the_recording_says",
                read: |f| d(f.ai_hold),
                columns: ["Held", "Held"],
                lever: AI_HOLD_LEVER,
                words: &[("handed recovered off", "HandedBack"), ("nonsense", COLUMN)],
                ..ROW
            },
            LeverRow {
                test: "the_short_probe_reaches_past_its_size_unless_the_lever_or_the_recording_says",
                read: |f| d(f.ai_reach),
                columns: ["PastSizeWhereShort", "PastSizeWhereShort"],
                lever: AI_REACH_LEVER,
                words: &[
                    ("centre center recovered", "FromCentre"),
                    ("nonsense", COLUMN),
                ],
                ..ROW
            },
            LeverRow {
                test: "a_splash_s_heat_is_unread_unless_the_lever_or_the_recording_says",
                read: |f| d(f.splash_heat),
                columns: ["Unread", "Unread"],
                lever: SPLASH_HEAT_LEVER,
                words: &[("delivered before on", "Delivered"), ("nonsense", COLUMN)],
                ..ROW
            },
            LeverRow {
                test: "the_start_is_clear_of_any_geometry_unless_the_lever_or_the_recording_says",
                read: |f| d((f.spawn_placement, f.spawn_clear)),
                columns: ["(Beside, Fighters)", "(Beside, Fighters)"],
                lever: SPAWN_PLACEMENT_LEVER,
                words: &[
                    ("beside", "(Beside, Buildings)"),
                    ("clear", "(Beside, Geometry)"),
                    ("on", "(Beside, Fighters)"),
                    ("authored", "(Authored, Fighters)"),
                    ("nonsense", COLUMN),
                ],
                ..ROW
            },
            LeverRow {
                test: "a_record_that_bound_nothing_is_answered_unless_the_lever_or_the_recording_says",
                read: |f| d(f.unbound_targets),
                columns: ["Corrected", "Corrected"],
                lever: UNBOUND_TARGETS_LEVER,
                words: &[
                    ("recovered original", "Recovered"),
                    ("pending before off PENDING", "Pending"),
                    ("nonsense", COLUMN),
                ],
                ..ROW
            },
            LeverRow {
                test: "an_ai_jump_is_kept_from_a_narrow_gap_unless_the_lever_or_the_recording_says",
                read: |f| d(f.jump_landing),
                columns: ["Probed", "Probed"],
                lever: AI_JUMP_LEVER,
                words: &[
                    ("anywhere original off", "Anywhere"),
                    ("exact forecast open", "Open"),
                    ("probe cheap on", "Probed"),
                    ("nonsense", COLUMN),
                ],
                ..ROW
            },
            LeverRow {
                test: "the_flying_craft_follow_the_preset_unless_the_lever_or_the_recording_says",
                read: |f| d((f.craft_climb, f.craft_patrol, f.craft_course)),
                columns: [
                    "(AtItsRate, ClimbOut, Prompt)",
                    "(AtItsRate, ClimbOut, Prompt)",
                ],
                lever: CRAFT_CLIMB_LEVER,
                words: &[("nonsense", COLUMN)],
                also: &[
                    (CRAFT_PATROL_LEVER, "nonsense"),
                    (CRAFT_COURSE_LEVER, "nonsense"),
                ],
                ..ROW
            },
            LeverRow {
                test: "the_flying_craft_follow_the_preset_unless_the_lever_or_the_recording_says",
                read: |f| d(f.craft_climb),
                lever: CRAFT_CLIMB_LEVER,
                words: &[("update before original off", "PerUpdate")],
                ..ROW
            },
            LeverRow {
                test: "the_flying_craft_follow_the_preset_unless_the_lever_or_the_recording_says",
                read: |f| d(f.craft_patrol),
                lever: CRAFT_PATROL_LEVER,
                words: &[
                    ("held before original off", "Held"),
                    ("fighters", "Circle"),
                    ("circle aerodynes", "Aerodynes"),
                    ("clear", "Clear"),
                    ("climb climb-out on", "ClimbOut"),
                ],
                ..ROW
            },
            LeverRow {
                test: "the_flying_craft_follow_the_preset_unless_the_lever_or_the_recording_says",
                read: |f| d(f.craft_course),
                lever: CRAFT_COURSE_LEVER,
                words: &[("cached before original off", "Cached")],
                ..ROW
            },
            LeverRow {
                test: "a_formation_slot_turns_in_the_scene_s_frame_unless_the_lever_or_the_recording_says",
                read: |f| d(f.formation_frame),
                columns: ["Scene", "Scene"],
                lever: FORMATION_FRAME_LEVER,
                words: &[
                    ("before unconverted off", "Unconverted"),
                    ("nonsense", COLUMN),
                ],
                ..ROW
            },
            LeverRow {
                test: "a_flamer_s_heat_stops_at_90_unless_the_lever_or_the_recording_says",
                read: |f| d(f.flamer_heat_cap),
                columns: ["At(90.0)", "At(90.0)"],
                lever: FLAMER_HEAT_CAP_LEVER,
                words: &[
                    ("off before uncapped none OFF", "Uncapped"),
                    ("120", "At(120.0)"),
                    ("nonsense 0 256 -5 90.5", COLUMN),
                ],
                ..ROW
            },
            // A word with spaces about it, said whole.
            LeverRow {
                test: "a_flamer_s_heat_stops_at_90_unless_the_lever_or_the_recording_says",
                read: |f| d(f.flamer_heat_cap),
                columns: ["At(60.0)", "At(60.0)"],
                also: &[(FLAMER_HEAT_CAP_LEVER, " 60 ")],
                ..ROW
            },
            // The target-heat lever, the flamer's old name; the new one
            // wins when both are set.
            LeverRow {
                test: "a_flamer_s_heat_stops_at_90_unless_the_lever_or_the_recording_says",
                read: |f| d(f.flamer_heat_cap),
                lever: TARGET_HEAT_CAP_LEVER,
                words: &[("off", "Uncapped"), ("80", "At(80.0)")],
                ..ROW
            },
            LeverRow {
                test: "a_flamer_s_heat_stops_at_90_unless_the_lever_or_the_recording_says",
                read: |f| d(f.flamer_heat_cap),
                lever: TARGET_HEAT_CAP_LEVER,
                words: &[("100", "At(100.0)")],
                also: &[(FLAMER_HEAT_CAP_LEVER, "off")],
                ..ROW
            },
            LeverRow {
                test: "bet2_s_tank_drives_and_is_armoured_unless_the_lever_or_the_recording_says",
                read: |f| d((f.tank_drive, f.tank_armour)),
                columns: ["(Rationed(2), RearAsFront(7))", "(Split, RearAsFront(21))"],
                lever: TANK_DRIVE_LEVER,
                words: &[("nonsense", COLUMN)],
                also: &[(TANK_ARMOUR_LEVER, "nonsense")],
                ..ROW
            },
            LeverRow {
                test: "bet2_s_tank_drives_and_is_armoured_unless_the_lever_or_the_recording_says",
                read: |f| d(f.tank_drive),
                columns: ["Rationed(2)", "Split"],
                lever: TANK_DRIVE_LEVER,
                words: &[
                    ("ordered", "Ordered"),
                    ("split", "Split"),
                    ("on armed", "Armed"),
                    ("armed:0.5", "Rationed(2)"),
                    ("armed:0.25", "Rationed(1)"),
                    ("armed:2", COLUMN),
                    ("fighting", "Fighting"),
                    ("held original off", "Held"),
                ],
                ..ROW
            },
            LeverRow {
                test: "bet2_s_tank_drives_and_is_armoured_unless_the_lever_or_the_recording_says",
                read: |f| d(f.tank_armour),
                columns: ["RearAsFront(7)", "RearAsFront(21)"],
                lever: TANK_ARMOUR_LEVER,
                words: &[
                    ("doubled", "Times(2)"),
                    // `TANK_ARMOUR_QUARTERS`.
                    ("on", "RearAsFront(16)"),
                    ("rear:1.75", "RearAsFront(7)"),
                    ("rear:5.25", "RearAsFront(21)"),
                    ("rear:2", "RearAsFront(8)"),
                    ("rear:1.5", "RearAsFront(6)"),
                    ("rear:1.25", "RearAsFront(5)"),
                    ("20", "Times(20)"),
                    ("3", "Times(3)"),
                    ("1 authored original off", "AsAuthored"),
                    ("0 rear:0 rear:200 200", COLUMN),
                ],
                ..ROW
            },
            LeverRow {
                test: "lut4s_ravine_group_and_wol1s_defenders_unless_the_lever_or_the_recording_says",
                read: |f| d((f.held_wake, f.craft_defence)),
                columns: ["(Sighted, Engaged)", "(Sighted, Engaged)"],
                lever: HELD_WAKE_LEVER,
                words: &[("nonsense", COLUMN)],
                also: &[(CRAFT_DEFENCE_LEVER, "nonsense")],
                ..ROW
            },
            LeverRow {
                test: "lut4s_ravine_group_and_wol1s_defenders_unless_the_lever_or_the_recording_says",
                read: |f| d(f.held_wake),
                lever: HELD_WAKE_LEVER,
                words: &[("authored original off", "Authored")],
                ..ROW
            },
            LeverRow {
                test: "lut4s_ravine_group_and_wol1s_defenders_unless_the_lever_or_the_recording_says",
                read: |f| d(f.craft_defence),
                lever: CRAFT_DEFENCE_LEVER,
                words: &[("authored original off", "Authored")],
                ..ROW
            },
            // A career stored before 67 (both builds' wake and defence).
            LeverRow {
                test: "lut4s_ravine_group_and_wol1s_defenders_unless_the_lever_or_the_recording_says",
                read: |f| d((f.held_wake, f.craft_defence)),
                columns: ["(Authored, Authored)", "(Authored, Authored)"],
                lever: HELD_WAKE_LEVER,
                words: &[("sighted", "(Sighted, Engaged)")],
                career: |c| {
                    c.rules.held_wake = r::HeldWake::Authored;
                    c.rules.craft_defence = r::CraftDefence::Authored;
                },
                also: &[(CRAFT_DEFENCE_LEVER, "engaged")],
            },
            LeverRow {
                test: "the_dependency_repairs_apply_unless_the_lever_or_the_recording_says",
                read: |f| d(f.dependency_repairs),
                columns: ["Corrected", "Corrected"],
                lever: DEPENDENCY_REPAIRS_LEVER,
                words: &[
                    ("authored before off ORIGINAL", "Authored"),
                    ("nonsense", COLUMN),
                ],
                ..ROW
            },
            LeverRow {
                test: "spa3_moves_at_the_ground_s_pace_unless_the_lever_or_the_recording_says",
                read: |f| d(f.spa3_pace),
                columns: ["Ground", "Ground"],
                lever: SPA3_PACE_LEVER,
                words: &[
                    ("original off before 100", "Original"),
                    ("ground on", "Ground"),
                    ("50", "Percent(50)"),
                    ("nonsense 0 1 101 300", COLUMN),
                ],
                ..ROW
            },
            LeverRow {
                test: "the_craft_trail_follows_the_preset_unless_the_lever_or_the_recording_says",
                read: |f| d((f.craft_trail, f.craft_patrol)),
                columns: ["(Engines, ClimbOut)", "(Engines, ClimbOut)"],
                ..ROW
            },
            LeverRow {
                test: "the_craft_trail_follows_the_preset_unless_the_lever_or_the_recording_says",
                read: |f| d(f.craft_trail),
                lever: CRAFT_TRAIL_LEVER,
                words: &[
                    ("nose before original off", "Nose"),
                    ("engines aft on nonsense", "Engines"),
                ],
                ..ROW
            },
            LeverRow {
                test: "the_player_attacks_what_he_strikes_unless_the_lever_or_the_recording_says",
                read: |f| d(f.player_attack),
                columns: ["Struck", "Struck"],
                lever: PLAYER_ATTACK_LEVER,
                words: &[
                    ("aimed before reticle AIMED", "Aimed"),
                    ("struck on original", "Struck"),
                    ("nonsense", COLUMN),
                ],
                ..ROW
            },
            LeverRow {
                test: "bet2_s_lbts_stay_unless_the_lever_or_the_recording_says",
                read: |f| d(f.lbt_flee),
                columns: ["Never", "Never"],
                lever: LBT_FLEE_LEVER,
                words: &[
                    ("authored original off flee AUTHORED", "Authored"),
                    ("never on stay", "Never"),
                    ("nonsense", COLUMN),
                ],
                ..ROW
            },
            LeverRow {
                test: "debris_falls_at_the_map_s_gravity_unless_the_lever_or_the_recording_says",
                read: |f| d(f.debris_gravity),
                columns: ["Map", "Map"],
                lever: DEBRIS_GRAVITY_LEVER,
                words: &[
                    ("one 1g before off ONE", "OneG"),
                    ("map original on", "Map"),
                    ("nonsense", COLUMN),
                ],
                ..ROW
            },
            LeverRow {
                test: "a_fighter_inside_scenery_starts_clear_unless_the_lever_or_the_recording_says",
                read: |f| d(f.spawn_clear),
                columns: ["Fighters", "Fighters"],
                lever: FIGHTER_START_LEVER,
                words: &[
                    ("authored original inside off", "Geometry"),
                    ("clear on moved", "Fighters"),
                    ("nonsense", COLUMN),
                ],
                ..ROW
            },
            LeverRow {
                test: "a_fighter_inside_scenery_starts_clear_unless_the_lever_or_the_recording_says",
                read: |f| d(f.spawn_clear),
                lever: FIGHTER_START_LEVER,
                words: &[("clear", "Buildings")],
                also: &[(SPAWN_PLACEMENT_LEVER, "beside")],
                ..ROW
            },
            LeverRow {
                test: "a_fighter_inside_scenery_starts_clear_unless_the_lever_or_the_recording_says",
                read: |f| d(f.spawn_clear),
                lever: FIGHTER_START_LEVER,
                words: &[("clear", "Fighters")],
                also: &[(SPAWN_PLACEMENT_LEVER, "clear")],
                ..ROW
            },
            LeverRow {
                test: "the_entry_writes_both_builds_flags_unless_the_lever_or_the_recording_says",
                read: |f| d(f.entry_flags),
                columns: ["BothBuilds", "BothBuilds"],
                lever: ENTRY_FLAGS_LEVER,
                words: &[
                    ("before off neither BEFORE", "Before"),
                    ("both on original", "BothBuilds"),
                    ("nonsense", COLUMN),
                ],
                ..ROW
            },
            LeverRow {
                test: "debris_bounces_off_a_roof_unless_the_lever_or_the_recording_says",
                read: |f| d(f.debris_roof),
                columns: ["Bounces", "Bounces"],
                lever: DEBRIS_ROOF_LEVER,
                words: &[
                    ("through original before off THROUGH", "Through"),
                    ("bounce bounces roof on", "Bounces"),
                    ("nonsense", COLUMN),
                ],
                ..ROW
            },
            LeverRow {
                test: "the_weapon_pace_is_the_columns_unless_the_lever_or_the_recording_says",
                read: |f| d(f.weapon_pace),
                columns: ["Recovered", "Ranged"],
                lever: WEAPON_PACE_LEVER,
                words: &[
                    ("recovered original classic off RECOVERED", "Recovered"),
                    ("retimed", "Retimed"),
                    ("rebalanced Rebalanced", "Rebalanced"),
                    ("ranged range on Ranged", "Ranged"),
                    ("nonsense", COLUMN),
                ],
                ..ROW
            },
            LeverRow {
                test: "the_roof_tiers_are_the_columns_unless_the_lever_or_the_recording_says",
                read: |f| d(f.roof_tiers),
                columns: ["false", "true"],
                lever: ROOF_TIERS_LEVER,
                words: &[
                    ("bare original classic off BARE", "false"),
                    ("raised on", "true"),
                    ("nonsense", COLUMN),
                ],
                ..ROW
            },
            LeverRow {
                test: "the_walkoff_push_is_the_columns_unless_the_lever_or_the_recording_says",
                read: |f| d(f.walkoff_push),
                columns: ["Recovered", "Clear"],
                lever: WALKOFF_PUSH_LEVER,
                words: &[
                    ("recovered original classic off RECOVERED", "Recovered"),
                    ("pushed clear on", "Clear"),
                    ("nonsense", COLUMN),
                ],
                ..ROW
            },
            LeverRow {
                test: "the_missile_let_go_is_the_columns_unless_the_lever_or_the_recording_says",
                read: |f| d(f.missile_let_go),
                columns: ["Crawl", "LetGo"],
                lever: MISSILE_LET_GO_LEVER,
                words: &[
                    ("crawl original classic off CRAWL", "Crawl"),
                    ("let-go letgo on", "LetGo"),
                    ("nonsense", COLUMN),
                ],
                ..ROW
            },
            LeverRow {
                test: "the_torso_draw_is_the_originals_unless_the_lever_or_the_recording_says",
                read: |f| d(f.torso_draw),
                columns: ["Drawn", "Drawn"],
                lever: TORSO_DRAW_LEVER,
                words: &[
                    ("salted off SALTED", "Salted"),
                    ("drawn original classic on", "Drawn"),
                    ("nonsense", COLUMN),
                ],
                ..ROW
            },
            LeverRow {
                test: "a_thrown_muzzle_takes_its_weapon_unless_the_lever_or_the_recording_says",
                read: |f| d(f.thrown_muzzles),
                columns: ["Destroyed", "Destroyed"],
                lever: THROWN_MUZZLES_LEVER,
                words: &[
                    ("fire fire-on original classic off FIRE", "FireOn"),
                    ("destroyed destroy on", "Destroyed"),
                    ("nonsense", COLUMN),
                ],
                ..ROW
            },
            LeverRow {
                test: "a_weapon_with_no_muzzle_borrows_one_unless_the_lever_or_the_recording_says",
                read: |f| d(f.missing_muzzles),
                columns: ["Borrowed", "Borrowed"],
                lever: MISSING_MUZZLES_LEVER,
                words: &[
                    ("stand-in standin original classic off STAND-IN", "StandIn"),
                    ("borrowed borrow on", "Borrowed"),
                    ("nonsense", COLUMN),
                ],
                ..ROW
            },
            LeverRow {
                test: "the_original_s_mek_join_mounts_the_weapons_unless_the_lever_or_the_recording_says",
                read: |f| d(f.mek_join),
                columns: ["Original", "Original"],
                lever: MEK_JOIN_LEVER,
                words: &[
                    ("first first-match before off FIRST", "FirstMatch"),
                    ("original last classic on", "Original"),
                    ("nonsense", COLUMN),
                ],
                ..ROW
            },
            LeverRow {
                test: "the_slope_pulls_the_drive_unless_the_lever_or_the_recording_says",
                read: |f| d(f.slope_pull),
                columns: ["Pulled", "Pulled"],
                lever: SLOPE_PULL_LEVER,
                words: &[
                    ("level original classic off LEVEL", "Level"),
                    ("pulled pull on", "Pulled"),
                    ("nonsense", COLUMN),
                ],
                ..ROW
            },
            LeverRow {
                test: "the_missile_lead_is_the_columns_unless_the_lever_or_the_recording_says",
                read: |f| d(f.missile_lead),
                columns: ["Pursuit", "Lead"],
                lever: MISSILE_LEAD_LEVER,
                words: &[
                    ("pursuit original classic off PURSUIT", "Pursuit"),
                    ("lead led on", "Lead"),
                    ("nonsense", COLUMN),
                ],
                ..ROW
            },
            LeverRow {
                test: "the_splash_crowd_is_the_columns_unless_the_lever_or_the_recording_says",
                read: |f| d(f.splash_crowd),
                columns: ["Shared", "PerLauncher"],
                lever: SPLASH_CROWD_LEVER,
                words: &[
                    ("shared original classic off SHARED", "Shared"),
                    ("launcher per-launcher on", "PerLauncher"),
                    ("nonsense", COLUMN),
                ],
                ..ROW
            },
            LeverRow {
                test: "a_turned_box_is_its_own_frame_unless_the_lever_or_the_recording_says",
                read: |f| d(f.turned_boxes),
                columns: ["OwnFrame", "OwnFrame"],
                lever: TURNED_BOXES_LEVER,
                words: &[
                    ("world original off WORLD", "World"),
                    ("own own-frame drawn on", "OwnFrame"),
                    ("nonsense", COLUMN),
                ],
                ..ROW
            },
            LeverRow {
                test: "a_turned_box_is_its_own_frame_unless_the_lever_or_the_recording_says",
                read: |f| d(options(f).turned_boxes),
                columns: ["OwnFrame", "OwnFrame"],
                lever: TURNED_BOXES_LEVER,
                words: &[("world", "World")],
                ..ROW
            },
            LeverRow {
                test: "the_shot_ground_is_the_columns_unless_the_lever_or_the_recording_says",
                read: |f| d(f.shot_ground),
                columns: ["Plane", "Relief"],
                lever: SHOT_GROUND_LEVER,
                words: &[
                    ("plane original classic off PLANE", "Plane"),
                    ("relief on", "Relief"),
                    ("nonsense", COLUMN),
                ],
                ..ROW
            },
            LeverRow {
                test: "the_actor_ground_is_the_columns_unless_the_lever_or_the_recording_says",
                read: |f| d(f.actor_ground),
                columns: ["Plane", "Relief"],
                lever: ACTOR_GROUND_LEVER,
                words: &[
                    ("plane original classic off PLANE", "Plane"),
                    ("relief on", "Relief"),
                    ("nonsense", COLUMN),
                ],
                ..ROW
            },
            LeverRow {
                test: "the_chassis_roots_are_on_their_origin_unless_the_lever_or_the_recording_says",
                read: |f| d(f.chassis_roots),
                columns: ["OnOrigin", "OnOrigin"],
                lever: CHASSIS_ROOTS_LEVER,
                words: &[
                    ("authored original off AUTHORED", "Authored"),
                    ("origin on", "OnOrigin"),
                    ("nonsense", COLUMN),
                ],
                ..ROW
            },
            LeverRow {
                test: "the_state_entry_is_recovered_unless_the_lever_or_the_recording_says",
                read: |f| d(f.state_entry),
                columns: ["Recovered", "Recovered"],
                lever: AI_ENTRY_LEVER,
                words: &[
                    ("held kept off HELD", "Held"),
                    ("recovered on", "Recovered"),
                    ("nonsense", COLUMN),
                ],
                ..ROW
            },
            LeverRow {
                test: "the_floating_sheets_are_set_down_unless_the_lever_or_the_recording_says",
                read: |f| d(f.sheet_floats),
                columns: ["SetDown", "SetDown"],
                lever: SHEET_FLOATS_LEVER,
                words: &[
                    ("authored original off AUTHORED", "Authored"),
                    ("down set-down on", "SetDown"),
                    ("nonsense", COLUMN),
                ],
                ..ROW
            },
            LeverRow {
                test: "the_floating_sheets_are_set_down_unless_the_lever_or_the_recording_says",
                read: |f| d(options(f).sheet_floats),
                columns: ["SetDown", "SetDown"],
                lever: SHEET_FLOATS_LEVER,
                words: &[("authored", "Authored")],
                ..ROW
            },
            LeverRow {
                test: "a_flying_path_holds_its_margin_unless_the_lever_or_the_recording_says",
                read: |f| d(f.path_clearance),
                columns: ["Held", "Held"],
                lever: PATH_CLEARANCE_LEVER,
                words: &[
                    ("authored original off AUTHORED", "Authored"),
                    ("held on", "Held"),
                    ("nonsense", COLUMN),
                ],
                ..ROW
            },
            LeverRow {
                test: "the_actor_rest_is_the_columns_unless_the_lever_or_the_recording_says",
                read: |f| d(f.actor_rest),
                columns: ["Before", "Settled"],
                lever: ACTOR_REST_LEVER,
                words: &[
                    ("before original classic off BEFORE", "Before"),
                    ("settled on", "Settled"),
                    ("nonsense", COLUMN),
                ],
                ..ROW
            },
            LeverRow {
                test: "the_missile_agility_is_the_columns_unless_the_lever_or_the_recording_says",
                read: |f| d(f.missile_agility),
                columns: ["Recovered", "Sluggish"],
                lever: MISSILE_AGILITY_LEVER,
                words: &[
                    ("recovered original classic off RECOVERED", "Recovered"),
                    ("sluggish on", "Sluggish"),
                    ("nonsense", COLUMN),
                ],
                ..ROW
            },
            LeverRow {
                test: "the_anti_missile_system_is_the_columns_unless_the_lever_or_the_recording_says",
                read: |f| d(f.anti_missile),
                columns: ["Recovered", "Tuned"],
                lever: AMS_LEVER,
                words: &[
                    ("absent off", "Absent"),
                    ("recovered original classic", "Recovered"),
                    ("TUNED on enhanced", "Tuned"),
                    ("nonsense", COLUMN),
                ],
                ..ROW
            },
            LeverRow {
                test: "a_slender_box_is_drawn_unless_the_lever_or_the_recording_says",
                read: |f| d(f.slender_boxes),
                columns: ["Drawn", "Drawn"],
                lever: SLENDER_BOXES_LEVER,
                words: &[
                    ("boxed world original OFF", "Boxed"),
                    ("drawn on", "Drawn"),
                    ("nonsense", COLUMN),
                ],
                ..ROW
            },
            LeverRow {
                test: "a_slender_box_is_drawn_unless_the_lever_or_the_recording_says",
                read: |f| d(options(f).slender_boxes),
                columns: ["Drawn", "Drawn"],
                lever: SLENDER_BOXES_LEVER,
                words: &[("boxed world original OFF", "Boxed"), ("drawn on", "Drawn")],
                ..ROW
            },
            LeverRow {
                test: "the_path_ground_is_the_columns_unless_the_lever_or_the_recording_says",
                read: |f| d(f.path_ground),
                columns: ["Authored", "OnRelief"],
                lever: PATH_GROUND_LEVER,
                words: &[
                    ("authored original classic off AUTHORED", "Authored"),
                    ("relief on", "OnRelief"),
                    ("nonsense", COLUMN),
                ],
                ..ROW
            },
            LeverRow {
                test: "the_lead_rise_is_the_columns_unless_the_lever_or_the_recording_says",
                read: |f| d(f.lead_rise),
                columns: ["Level", "Ground"],
                lever: LEAD_RISE_LEVER,
                words: &[
                    ("level original classic off LEVEL", "Level"),
                    ("ground on", "Ground"),
                    ("nonsense", COLUMN),
                ],
                ..ROW
            },
            LeverRow {
                test: "a_mech_keeps_off_a_vehicles_path_unless_the_lever_or_the_recording_says",
                read: |f| d(f.path_keep_off),
                columns: ["Beside", "Beside"],
                lever: PATH_KEEP_OFF_LEVER,
                words: &[
                    ("charge original off CHARGE", "Charges"),
                    ("beside on", "Beside"),
                    ("nonsense", COLUMN),
                ],
                ..ROW
            },
            LeverRow {
                test: "a_stripped_wreck_is_no_target_unless_the_lever_or_the_recording_says",
                read: |f| d(f.stripped_wreck),
                columns: ["NoTarget", "NoTarget"],
                lever: STRIPPED_WRECK_LEVER,
                words: &[
                    ("box original off BOX", "WholeBox"),
                    ("clear on", "NoTarget"),
                    ("nonsense", COLUMN),
                ],
                ..ROW
            },
            LeverRow {
                test: "the_ai_lead_is_the_columns_unless_the_lever_or_the_recording_says",
                read: |f| d(f.ai_lead),
                columns: ["BearingAndPitch", "BearingAndPitch"],
                lever: AI_LEAD_LEVER,
                words: &[
                    ("off unled none OFF", "Unled"),
                    ("classic bearing", "Bearing"),
                    ("enhanced pitch", "BearingAndPitch"),
                    ("nonsense", COLUMN),
                ],
                ..ROW
            },
            LeverRow {
                test: "the_ai_group_fire_is_the_group_unless_the_lever_or_the_recording_says",
                read: |f| d(f.ai_group_fire),
                columns: ["Group", "Group"],
                lever: AI_GROUP_FIRE_LEVER,
                words: &[
                    ("cursor off one CURSOR", "Cursor"),
                    ("group on", "Group"),
                    ("nonsense", COLUMN),
                ],
                ..ROW
            },
            LeverRow {
                test: "a_sealed_box_is_drawn_unless_the_lever_or_the_recording_says",
                read: |f| d(f.sealed_boxes),
                columns: ["Drawn", "Drawn"],
                lever: SEALED_BOXES_LEVER,
                words: &[
                    ("boxed world original OFF", "Boxed"),
                    ("drawn on", "Drawn"),
                    ("nonsense", COLUMN),
                ],
                ..ROW
            },
            LeverRow {
                test: "a_sealed_box_is_drawn_unless_the_lever_or_the_recording_says",
                read: |f| d(options(f).sealed_boxes),
                columns: ["Drawn", "Drawn"],
                lever: SEALED_BOXES_LEVER,
                words: &[("boxed world original OFF", "Boxed"), ("drawn on", "Drawn")],
                ..ROW
            },
            LeverRow {
                test: "the_landing_is_the_columns_unless_the_lever_or_the_recording_says",
                read: |f| d(f.landing),
                columns: ["OnGround", "OnGround"],
                lever: LANDING_LEVER,
                words: &[
                    ("hover authored original classic off HOVER", "Hover"),
                    ("ground on", "OnGround"),
                    ("nonsense", COLUMN),
                ],
                ..ROW
            },
            LeverRow {
                test: "a_sealed_box_s_floor_is_lowered_unless_the_lever_or_the_recording_says",
                read: |f| d((f.sealed_boxes, f.sealed_floor)),
                columns: ["(Drawn, Lowered)", "(Drawn, Lowered)"],
                lever: SEALED_BOXES_LEVER,
                words: &[
                    ("5000 wide WIDE", "(Drawn, Wide)"),
                    ("lowered drawn nonsense", "(Drawn, Lowered)"),
                    ("boxed", "(Boxed, Lowered)"),
                ],
                ..ROW
            },
            LeverRow {
                test: "a_sealed_box_s_floor_is_lowered_unless_the_lever_or_the_recording_says",
                read: |f| d(options(f).sealed_floor),
                columns: ["Lowered", "Lowered"],
                lever: SEALED_BOXES_LEVER,
                words: &[("5000 wide WIDE", "Wide")],
                ..ROW
            },
            LeverRow {
                test: "an_open_box_is_drawn_unless_the_lever_or_the_recording_says",
                read: |f| d(f.open_boxes),
                columns: ["Drawn", "Drawn"],
                lever: OPEN_BOXES_LEVER,
                words: &[
                    ("boxed world original OFF", "Boxed"),
                    ("drawn on nonsense", "Drawn"),
                ],
                ..ROW
            },
            LeverRow {
                test: "an_open_box_is_drawn_unless_the_lever_or_the_recording_says",
                read: |f| d(options(f).open_boxes),
                columns: ["Drawn", "Drawn"],
                lever: OPEN_BOXES_LEVER,
                words: &[
                    ("boxed world original OFF", "Boxed"),
                    ("drawn on nonsense", "Drawn"),
                ],
                ..ROW
            },
            LeverRow {
                test: "an_ai_mech_backs_away_unless_the_lever_or_the_recording_says",
                read: |f| d(f.ai_backoff),
                columns: ["Cycle", "Cycle"],
                lever: AI_BACKOFF_LEVER,
                words: &[
                    ("forward off CHARGE", "Forward"),
                    ("at-once now reverse back on", "Reverse"),
                    ("cycle Original nonsense", "Cycle"),
                ],
                ..ROW
            },
            LeverRow {
                test: "arm_0_stands_off_by_the_record_unless_the_lever_or_the_recording_says",
                read: |f| d(f.ai_standoff),
                columns: ["Record", "Record"],
                lever: AI_STANDOFF_LEVER,
                words: &[
                    ("flat off DEFAULT", "Flat"),
                    ("record pilot on nonsense", "Record"),
                ],
                ..ROW
            },
            LeverRow {
                test: "the_craft_routes_are_the_columns_unless_the_lever_or_the_recording_says",
                read: |f| d(f.craft_routes),
                columns: ["Straight", "Routed"],
                lever: CRAFT_ROUTES_LEVER,
                words: &[
                    ("straight original classic off STRAIGHT", "Straight"),
                    ("routed route on", "Routed"),
                    ("nonsense", COLUMN),
                ],
                ..ROW
            },
            LeverRow {
                test: "the_group_keys_are_the_columns_unless_the_lever_or_the_recording_says",
                read: |f| d(f.group_keys),
                // Classic's toggle from RULE 134 (ADR 0266); `cursor` RULE
                // 133's Classic (ADR 0260), `sweep` RULE 129's; Enhanced's
                // mode a group from RULE 135 (ADR 0267), `walk` its before;
                // its keys together from RULE 137 (ADR 0272), `groups` 135's;
                // its shared groups from RULE 142 (ADR 0282), `together`
                // 137's.
                columns: ["Toggle", "Shared"],
                lever: GROUP_KEYS_LEVER,
                words: &[
                    ("walk one before off mech WALK", "Walk"),
                    ("sweep SWEEP", "Sweep"),
                    ("cursor original CURSOR", "Cursor"),
                    ("toggle march chain classic on", "Toggle"),
                    ("groups group each mw5 GROUPS", "Groups"),
                    ("together both held all TOGETHER", "Together"),
                    ("shared sets grid mwo SHARED", "Shared"),
                    ("nonsense", COLUMN),
                ],
                ..ROW
            },
            LeverRow {
                test: "an_open_box_s_floor_is_lowered_unless_the_lever_or_the_recording_says",
                read: |f| d((f.open_boxes, f.open_floor)),
                columns: ["(Drawn, Lowered)", "(Drawn, Lowered)"],
                lever: OPEN_BOXES_LEVER,
                words: &[
                    ("2000 wide WIDE", "(Drawn, Wide)"),
                    ("lowered drawn nonsense", "(Drawn, Lowered)"),
                    ("boxed", "(Boxed, Lowered)"),
                ],
                ..ROW
            },
            LeverRow {
                test: "an_open_box_s_floor_is_lowered_unless_the_lever_or_the_recording_says",
                read: |f| d(options(f).open_floor),
                columns: ["Lowered", "Lowered"],
                lever: OPEN_BOXES_LEVER,
                words: &[("2000 wide WIDE", "Wide")],
                ..ROW
            },
            LeverRow {
                test: "the_open_probe_is_the_columns_unless_the_lever_or_the_recording_says",
                read: |f| d(f.open_probe),
                columns: ["Boxed", "Drawn"],
                lever: OPEN_PROBE_LEVER,
                words: &[
                    ("drawn before off DRAWN", "Drawn"),
                    ("boxed box original classic on", "Boxed"),
                    ("nonsense", COLUMN),
                ],
                ..ROW
            },
            LeverRow {
                test: "a_bot_turns_on_the_pilot_who_hits_it_unless_the_lever_or_the_recording_says",
                read: |f| d(f.bot_react),
                columns: ["Pilot", "Pilot"],
                lever: BOT_REACT_LEVER,
                words: &[
                    ("off kept keep before OFF", "Kept"),
                    ("pilot pilots turn on", "Pilot"),
                    ("nonsense", COLUMN),
                ],
                ..ROW
            },
            LeverRow {
                test: "the_machine_gun_rounds_are_the_columns_unless_the_lever_or_the_recording_says",
                read: |f| d(f.machine_gun_rounds),
                columns: ["One", "Three"],
                lever: MG_ROUNDS_LEVER,
                words: &[
                    ("one single off before original classic ONE", "One"),
                    ("cycle", "Cycle"),
                    ("nonsense", COLUMN),
                ],
                ..ROW
            },
            LeverRow {
                test: "a_hovercraft_seat_strafes_in_enhanced_unless_the_lever_says",
                read: |f| d(f.hover_strafe),
                columns: ["Off", "Strafe"],
                lever: HOVER_STRAFE_LEVER,
                words: &[
                    ("off classic none before original OFF", "Off"),
                    ("strafe on enhanced", "Strafe"),
                    ("nonsense", COLUMN),
                ],
                ..ROW
            },
            LeverRow {
                test: "lut1_s_trap_stands_on_its_bait_unless_the_lever_or_the_recording_says",
                read: |f| d(f.trap_markers),
                columns: ["Dos", "Dos"],
                lever: TRAP_MARKERS_LEVER,
                words: &[
                    ("windows before titanium original WINDOWS", "Windows"),
                    ("dos bait on", "Dos"),
                    ("full dos-full FULL", "DosFull"),
                    ("nonsense", COLUMN),
                ],
                ..ROW
            },
            LeverRow {
                test: "a_pilot_s_masc_works_in_enhanced_unless_the_lever_or_the_recording_says",
                read: |f| d(f.masc),
                columns: ["Original", "Online"],
                lever: MASC_LEVER,
                words: &[
                    ("off absent before OFF", "Absent"),
                    ("original classic ORIGINAL", "Original"),
                    ("online on mwo ON", "Online"),
                    ("nonsense", COLUMN),
                ],
                ..ROW
            },
            LeverRow {
                test: "a_hired_aerotech_flies_unless_the_lever_or_the_recording_says",
                read: |f| d(f.hired_fighter),
                columns: ["Flown", "Flown"],
                lever: HIRED_FIGHTER_LEVER,
                words: &[
                    ("off absent before OFF", "Absent"),
                    ("flown on classic ON", "Flown"),
                    ("nonsense", COLUMN),
                ],
                ..ROW
            },
            LeverRow {
                test: "a_wingman_comes_back_to_the_player_unless_the_lever_or_the_recording_says",
                read: |f| d(f.leader_selector),
                columns: ["PlayersGroup", "PlayersGroup"],
                lever: LEADER_SELECTOR_LEVER,
                words: &[
                    ("slot off before OFF", "WorldSlot"),
                    ("lance on", "PlayersGroup"),
                    ("every original", "EveryGroup"),
                    ("nonsense", COLUMN),
                ],
                ..ROW
            },
            LeverRow {
                test: "a_hired_aerotech_defends_himself_in_enhanced_unless_the_lever_or_the_recording_says",
                read: |f| d(f.hired_conduct),
                columns: ["Escort", "Evades"],
                lever: HIRED_CONDUCT_LEVER,
                words: &[
                    ("escort off before classic OFF", "Escort"),
                    ("evades on ON", "Evades"),
                    ("defends", "Defends"),
                    ("direct original", "Direct"),
                    ("nonsense", COLUMN),
                ],
                ..ROW
            },
            LeverRow {
                test: "a_hired_aerotech_flies_his_own_fighter_unless_the_lever_or_the_recording_says",
                read: |f| d(f.hired_model),
                columns: ["Own", "Own"],
                lever: HIRED_MODEL_LEVER,
                words: &[
                    ("stuka off before STUKA", "Stuka"),
                    ("own on classic OWN", "Own"),
                    ("nonsense", COLUMN),
                ],
                ..ROW
            },
            LeverRow {
                test: "a_lost_dropship_is_waited_for_in_classic_alone_unless_the_lever_or_the_recording_says",
                read: |f| d(f.craft_arrivals),
                columns: ["Awaited", "Granted"],
                lever: CRAFT_ARRIVALS_LEVER,
                words: &[
                    ("awaited off before classic OFF", "Awaited"),
                    ("granted on ON", "Granted"),
                    ("nonsense", COLUMN),
                ],
                ..ROW
            },
            LeverRow {
                test: "a_fighter_without_its_engines_crashes_in_enhanced_unless_the_lever_or_the_recording_says",
                read: |f| d(f.engine_loss),
                columns: ["Hovers", "Crashes"],
                lever: ENGINE_LOSS_LEVER,
                words: &[
                    ("hovers off before classic OFF", "Hovers"),
                    ("crashes on ON", "Crashes"),
                    ("nonsense", COLUMN),
                ],
                ..ROW
            },
            LeverRow {
                test: "sol1_s_champions_start_in_their_caves_unless_the_lever_or_the_recording_says",
                read: |f| d(f.arena_starts),
                columns: ["Dos", "Dos"],
                lever: ARENA_STARTS_LEVER,
                words: &[
                    ("titanium before windows TITANIUM", "Titanium"),
                    ("dos caves on", "Dos"),
                    ("nonsense", COLUMN),
                ],
                ..ROW
            },
            LeverRow {
                test: "the_clans_jenner_is_the_iic_unless_the_lever_or_the_recording_says",
                read: |f| d(f.clan_jenner),
                columns: ["Iic", "Iic"],
                lever: CLAN_JENNER_LEVER,
                words: &[
                    ("isjenner before original ISJENNER", "InnerSphere"),
                    ("iic on IIC", "Iic"),
                    ("nonsense", COLUMN),
                ],
                ..ROW
            },
            LeverRow {
                test: "wou1s_lance_has_its_formation_unless_the_lever_or_the_recording_says",
                read: |f| d(f.scene_formations),
                columns: ["Standard", "Standard"],
                lever: SCENE_FORMATIONS_LEVER,
                words: &[
                    ("authored before original AUTHORED", "Authored"),
                    ("standard on STANDARD", "Standard"),
                    ("nonsense", COLUMN),
                ],
                ..ROW
            },
            LeverRow {
                test: "a_pressed_actor_backs_off_in_enhanced_unless_the_lever_or_the_recording_says",
                read: |f| d(f.way_out),
                columns: ["Presses", "BacksOff"],
                lever: WAY_OUT_LEVER,
                words: &[
                    ("presses off before classic OFF", "Presses"),
                    ("backs-off on ON", "BacksOff"),
                    ("nonsense", COLUMN),
                ],
                ..ROW
            },
            LeverRow {
                test: "the_held_mechs_near_one_that_is_hit_wake_with_it_in_enhanced_unless_the_lever_or_the_recording_says",
                read: |f| d(f.wake_together),
                columns: ["Alone", "Together"],
                lever: WAKE_TOGETHER_LEVER,
                words: &[
                    ("alone off before classic OFF", "Alone"),
                    ("together on ON", "Together"),
                    ("nonsense", COLUMN),
                ],
                ..ROW
            },
            LeverRow {
                test: "a_mech_woken_by_an_attack_starts_quickly_in_enhanced_unless_the_lever_or_the_recording_says",
                read: |f| d(f.quick_start),
                columns: ["Cold", "Quick"],
                lever: QUICK_START_LEVER,
                words: &[
                    ("cold off before classic OFF", "Cold"),
                    ("quick on ON", "Quick"),
                    ("nonsense", COLUMN),
                ],
                ..ROW
            },
            LeverRow {
                test: "damage_falls_off_past_the_listed_range_in_enhanced_unless_the_lever_or_the_recording_says",
                read: |f| d(f.range_falloff),
                columns: ["Whole", "Falls"],
                lever: RANGE_FALLOFF_LEVER,
                words: &[
                    ("whole off before classic OFF", "Whole"),
                    ("falls on ON", "Falls"),
                    ("nonsense", COLUMN),
                ],
                ..ROW
            },
            LeverRow {
                test: "an_ai_pilot_answers_fire_from_past_his_range_in_enhanced_unless_the_lever_or_the_recording_says",
                read: |f| d(f.long_fire),
                columns: ["Listed", "Long"],
                lever: LONG_FIRE_LEVER,
                words: &[
                    ("listed off before classic OFF", "Listed"),
                    ("long on ON", "Long"),
                    ("nonsense", COLUMN),
                ],
                ..ROW
            },
            LeverRow {
                test: "craft_of_one_flight_keep_their_distance_in_enhanced_unless_the_lever_says",
                read: |f| d(f.craft_spacing),
                columns: ["Off", "Kept"],
                lever: CRAFT_SPACING_LEVER,
                words: &[
                    ("off classic none before original OFF", "Off"),
                    ("kept on enhanced", "Kept"),
                    ("nonsense", COLUMN),
                ],
                ..ROW
            },
            LeverRow {
                test: "fixed_spacing_on_the_long_cycle",
                read: |f| d(f.machine_gun_rounds),
                lever: MG_ROUNDS_LEVER,
                also: &[(WEAPON_PACE_LEVER, "ranged")],
                words: &[("three tracers triple on", "Three")],
                ..ROW
            },
        ]
    }

    /// [`every_rule_by_recording_version`]'s rows, a rule each, in the order
    /// the rules arrived.
    fn recording_rows() -> Vec<RecordingRow> {
        use mercs_campaign::ruleset as r;
        use mercs_campaign::ruleset::{AiBackoff, AiLead, Landing, Rules};
        let enhanced = || vec![Ruleset::ENHANCED];
        let classic = || vec![Ruleset::CLASSIC];
        let both = || vec![Ruleset::CLASSIC, Ruleset::ENHANCED];
        let both_with = |moved: fn(&mut Ruleset)| {
            PRESETS
                .iter()
                .map(|(_, preset)| {
                    let mut career = *preset;
                    moved(&mut career);
                    career
                })
                .collect::<Vec<_>>()
        };
        let old_enhanced = Ruleset {
            rules: Rules {
                durability_scale: 2.0,
                ..Rules::ENHANCED
            },
            ..Ruleset::ENHANCED
        };
        vec![
            RecordingRow {
                test: "the_nuke_markers_pass_through_unless_the_lever_or_the_recording_says_solid",
                read: |f| d(f.nuke_markers_pass_through),
                careers: both(),
                at: 19,
                stored: &[],
                replays: "false",
                words: &[],
            },
            RecordingRow {
                test: "the_wreck_parts_are_gathered_unless_the_lever_or_the_recording_says_authored",
                read: |f| d(f.wreck_parts),
                careers: both(),
                at: 22,
                stored: &[],
                replays: "Authored",
                words: &[],
            },
            RecordingRow {
                test: "the_missiles_aim_by_the_preset_unless_the_lever_or_the_recording_says",
                read: |f| d(f.missile_aim),
                careers: both(),
                at: 24,
                stored: &[],
                replays: "SphereCentre",
                words: &[],
            },
            RecordingRow {
                test: "empty_sections_stand_unless_the_lever_or_the_recording_says_lost",
                read: |f| d(f.empty_sections),
                careers: both(),
                at: 26,
                stored: &[],
                replays: "Lost",
                words: &[(&[(EMPTY_SECTIONS_LEVER, "standing")], "Standing")],
            },
            RecordingRow {
                test: "the_disable_objective_follows_the_preset_unless_the_lever_or_the_recording_says",
                read: |f| d(f.disable_on_leg),
                careers: both(),
                at: 27,
                stored: &[],
                replays: "Deadline",
                words: &[(&[(DISABLE_ON_LEG_LEVER, "leg")], "LegLost")],
            },
            RecordingRow {
                test: "the_relief_ai_follows_the_preset_unless_the_lever_or_the_recording_says",
                read: |f| d(f.relief_ai),
                careers: both(),
                at: 28,
                stored: &[],
                replays: "Recovered",
                words: &[],
            },
            // The relief itself as recorded (version 12's).
            RecordingRow {
                test: "the_relief_ai_follows_the_preset_unless_the_lever_or_the_recording_says",
                read: |f| d(f.ground_relief),
                careers: both(),
                at: 28,
                stored: &[],
                replays: COLUMN,
                words: &[],
            },
            RecordingRow {
                test: "the_pair_frame_flyers_and_head_follow_the_rules_unless_a_lever_or_the_recording_says",
                read: |f| d((f.pair_frame, f.flyer_class, f.head_throw)),
                careers: both(),
                at: 29,
                stored: &[],
                replays: "(Positions, RestHeight, Kept)",
                words: &[],
            },
            RecordingRow {
                test: "the_pair_frame_flyers_and_head_follow_the_rules_unless_a_lever_or_the_recording_says",
                read: |f| d(f.pair_frame),
                careers: both(),
                at: 29,
                stored: &[],
                replays: "Positions",
                words: &[(&[(PAIR_FRAME_LEVER, "origins")], "Origins")],
            },
            RecordingRow {
                test: "the_structures_are_settled_unless_the_lever_or_the_recording_says_authored",
                read: |f| d(f.structure_footing),
                careers: both(),
                at: 30,
                stored: &[],
                replays: "Authored",
                words: &[],
            },
            // One at 31 that stored the column, 1, settles sig2's plant alone.
            RecordingRow {
                test: "the_structures_are_settled_unless_the_lever_or_the_recording_says_authored",
                read: |f| d(f.structure_footing),
                careers: both(),
                at: 31,
                stored: &[(31, 3, 1)],
                replays: "Settled",
                words: &[],
            },
            RecordingRow {
                test: "a_dead_flyer_and_a_walk_off_fall_unless_the_lever_or_the_recording_says",
                read: |f| d((f.flyer_wrecks, f.walk_off)),
                careers: both(),
                at: 31,
                stored: &[(31, 3, 1)],
                replays: "(Hover, Follow)",
                words: &[],
            },
            // One at 33 (the footing's column then, 2) flies the tall mesa.
            RecordingRow {
                test: "buz1_s_mesa_is_lowered_unless_the_lever_or_the_recording_says",
                read: |f| d(f.buz1_mesa),
                careers: both(),
                at: 33,
                stored: &[(31, 3, 2)],
                replays: "Authored",
                words: &[],
            },
            // One at 34 that stored the column, 2, settles the table without
            // the trees and the boat; the mesa as 34 to 43 stored it, 1.
            RecordingRow {
                test: "the_structures_are_settled_unless_the_lever_or_the_recording_says_authored",
                read: |f| d(f.structure_footing),
                careers: both(),
                at: 34,
                stored: &[(31, 3, 2), (34, 2, 1)],
                replays: "SettledAll",
                words: &[],
            },
            RecordingRow {
                test: "splash_and_wreck_burn_are_both_builds_unless_the_lever_or_the_recording_says",
                read: |f| d((f.splash_centre, f.wreck_burn)),
                careers: both(),
                at: 34,
                stored: &[(31, 3, 2), (34, 2, 1)],
                replays: "(Position, AtDeath)",
                words: &[],
            },
            RecordingRow {
                test: "the_ai_probe_follows_the_preset_unless_the_lever_or_the_recording_says",
                read: |f| d(f.ai_probe),
                careers: both(),
                at: 36,
                stored: &[(34, 2, 1)],
                replays: "Level",
                words: &[],
            },
            RecordingRow {
                test: "the_path_tasks_are_corrected_unless_the_lever_or_the_recording_says",
                read: |f| d(f.path_repairs),
                careers: both(),
                at: 37,
                stored: &[(34, 2, 1)],
                replays: "Before",
                words: &[],
            },
            // Enhanced's old durability, 2.0, as a recording stored it.
            RecordingRow {
                test: "the_difficulty_is_medium_unless_the_lever_or_the_recording_says",
                read: |f| d(f.difficulty),
                careers: vec![old_enhanced],
                at: 37,
                stored: &[(34, 2, 1)],
                replays: "None",
                words: &[],
            },
            RecordingRow {
                test: "the_difficulty_is_medium_unless_the_lever_or_the_recording_says",
                read: |f| d(f.durability),
                careers: vec![old_enhanced],
                at: 37,
                stored: &[(34, 2, 1)],
                replays: "2.0",
                words: &[],
            },
            RecordingRow {
                test: "a_splash_reaches_by_the_stored_sphere_unless_the_lever_or_the_recording_says",
                read: |f| d(f.splash_sphere),
                careers: both(),
                at: 39,
                stored: &[(34, 2, 1)],
                replays: "Origin",
                words: &[],
            },
            RecordingRow {
                test: "the_map_s_gravity_and_spa2_s_repairs_hold_unless_the_lever_or_the_recording_says",
                read: |f| d((f.actor_gravity, f.spa2_repairs)),
                careers: both(),
                at: 42,
                stored: &[(34, 2, 1)],
                replays: "(Standard, Before)",
                words: &[(
                    &[(ACTOR_GRAVITY_LEVER, "map"), (SPA2_REPAIRS_LEVER, "on")],
                    "(Map, Corrected)",
                )],
            },
            // One at 43 that stored 1 flies W12's lowered mesa.
            RecordingRow {
                test: "buz1_s_mesa_is_lowered_unless_the_lever_or_the_recording_says",
                read: |f| d(f.buz1_mesa),
                careers: both(),
                at: 43,
                stored: &[(34, 2, 1)],
                replays: "Lowered",
                words: &[],
            },
            RecordingRow {
                test: "spawns_are_set_down_unless_the_lever_or_the_recording_says",
                read: |f| d(f.spawn_drop),
                careers: both(),
                at: 45,
                stored: &[],
                replays: "Fall",
                words: &[(&[(SPAWN_DROP_LEVER, "support")], "OnSupport")],
            },
            RecordingRow {
                test: "the_jump_gate_asks_a_mech_alone_unless_the_lever_or_the_recording_says",
                read: |f| d(f.manoeuvre_gate),
                careers: both(),
                at: 48,
                stored: &[],
                replays: "Every",
                words: &[(&[(MANOEUVRE_GATE_LEVER, "mechs")], "Mechs")],
            },
            RecordingRow {
                test: "the_ai_steering_follows_the_preset_unless_the_lever_or_the_recording_says",
                read: |f| d(f.ai_steering),
                careers: both(),
                at: 49,
                stored: &[],
                replays: "Recovered",
                words: &[(&[(AI_STEERING_LEVER, "round")], "Round")],
            },
            RecordingRow {
                test: "the_mission_tables_are_repaired_unless_the_lever_or_the_recording_says",
                read: |f| d(f.objective_repairs),
                careers: both(),
                at: 51,
                stored: &[],
                replays: "Authored",
                words: &[(&[(OBJECTIVE_REPAIRS_LEVER, "corrected")], "Corrected")],
            },
            RecordingRow {
                test: "the_start_and_the_side_follow_the_preset_unless_the_lever_or_the_recording_says",
                read: |f| d((f.spawn_placement, f.obstacle_side)),
                careers: both(),
                at: 53,
                stored: &[],
                replays: "(Authored, Centre)",
                words: &[(
                    &[(SPAWN_PLACEMENT_LEVER, "beside"), (AI_SIDE_LEVER, "clear")],
                    "(Beside, Clear)",
                )],
            },
            RecordingRow {
                test: "the_world_collision_is_both_builds_unless_the_lever_or_the_recording_says",
                read: |f| d(f.world_collision),
                careers: both(),
                at: 54,
                stored: &[],
                replays: "Before",
                words: &[(&[(WORLD_COLLISION_LEVER, "recovered")], "Recovered")],
            },
            RecordingRow {
                test: "the_course_is_held_unless_the_lever_or_the_recording_says",
                read: |f| d(f.ai_hold),
                careers: both(),
                at: 55,
                stored: &[],
                replays: "HandedBack",
                words: &[(&[(AI_HOLD_LEVER, "held")], "Held")],
            },
            RecordingRow {
                test: "the_short_probe_reaches_past_its_size_unless_the_lever_or_the_recording_says",
                read: |f| d(f.ai_reach),
                careers: both(),
                at: 56,
                stored: &[],
                replays: "FromCentre",
                words: &[(&[(AI_REACH_LEVER, "short")], "PastSizeWhereShort")],
            },
            RecordingRow {
                test: "a_splash_s_heat_is_unread_unless_the_lever_or_the_recording_says",
                read: |f| d(f.splash_heat),
                careers: both(),
                at: 57,
                stored: &[],
                replays: "Delivered",
                words: &[(&[(SPLASH_HEAT_LEVER, "unread")], "Unread")],
            },
            RecordingRow {
                test: "the_start_is_clear_of_any_geometry_unless_the_lever_or_the_recording_says",
                read: |f| d((f.spawn_placement, f.spawn_clear)),
                careers: both(),
                at: 59,
                stored: &[],
                replays: "(Beside, Buildings)",
                words: &[(&[(SPAWN_PLACEMENT_LEVER, "clear")], "(Beside, Geometry)")],
            },
            RecordingRow {
                test: "a_record_that_bound_nothing_is_answered_unless_the_lever_or_the_recording_says",
                read: |f| d(f.unbound_targets),
                careers: both(),
                at: 60,
                stored: &[],
                replays: "Pending",
                words: &[(&[(UNBOUND_TARGETS_LEVER, "corrected")], "Corrected")],
            },
            RecordingRow {
                test: "an_ai_jump_is_kept_from_a_narrow_gap_unless_the_lever_or_the_recording_says",
                read: |f| d(f.jump_landing),
                careers: both(),
                at: 61,
                stored: &[],
                replays: "Anywhere",
                words: &[(&[(AI_JUMP_LEVER, "open")], "Open")],
            },
            RecordingRow {
                test: "the_flying_craft_follow_the_preset_unless_the_lever_or_the_recording_says",
                read: |f| d((f.craft_climb, f.craft_patrol, f.craft_course)),
                careers: both(),
                at: 62,
                stored: &[],
                replays: "(PerUpdate, Held, Cached)",
                words: &[(
                    &[
                        (CRAFT_CLIMB_LEVER, "rate"),
                        (CRAFT_PATROL_LEVER, "on"),
                        (CRAFT_COURSE_LEVER, "prompt"),
                    ],
                    "(AtItsRate, ClimbOut, Prompt)",
                )],
            },
            RecordingRow {
                test: "a_formation_slot_turns_in_the_scene_s_frame_unless_the_lever_or_the_recording_says",
                read: |f| d(f.formation_frame),
                careers: both(),
                at: 63,
                stored: &[],
                replays: "Unconverted",
                words: &[
                    (&[(FORMATION_FRAME_LEVER, "scene")], "Scene"),
                    (&[(FORMATION_FRAME_LEVER, "authored")], "Scene"),
                    (&[(FORMATION_FRAME_LEVER, "on")], "Scene"),
                ],
            },
            RecordingRow {
                test: "a_flamer_s_heat_stops_at_90_unless_the_lever_or_the_recording_says",
                read: |f| d(f.flamer_heat_cap),
                careers: both(),
                at: 64,
                stored: &[],
                replays: "Uncapped",
                words: &[
                    (&[(FLAMER_HEAT_CAP_LEVER, "on")], "At(90.0)"),
                    (&[(TARGET_HEAT_CAP_LEVER, "on")], "At(90.0)"),
                ],
            },
            RecordingRow {
                test: "bet2_s_tank_drives_and_is_armoured_unless_the_lever_or_the_recording_says",
                read: |f| d((f.tank_drive, f.tank_armour)),
                careers: both(),
                at: 65,
                stored: &[],
                replays: "(Held, AsAuthored)",
                words: &[(
                    &[(TANK_DRIVE_LEVER, "on"), (TANK_ARMOUR_LEVER, "on")],
                    // `TANK_ARMOUR_QUARTERS`.
                    "(Armed, RearAsFront(16))",
                )],
            },
            RecordingRow {
                test: "the_dependency_repairs_apply_unless_the_lever_or_the_recording_says",
                read: |f| d(f.dependency_repairs),
                careers: both(),
                at: 67,
                stored: &[],
                replays: "Authored",
                words: &[(&[(DEPENDENCY_REPAIRS_LEVER, "corrected")], "Corrected")],
            },
            RecordingRow {
                test: "spa3_moves_at_the_ground_s_pace_unless_the_lever_or_the_recording_says",
                read: |f| d(f.spa3_pace),
                careers: both(),
                at: 68,
                stored: &[],
                replays: "Original",
                words: &[(&[(SPA3_PACE_LEVER, "on")], "Ground")],
            },
            // The aerodynes' patrol as 69 stored it: the recording keeps it.
            RecordingRow {
                test: "the_craft_trail_follows_the_preset_unless_the_lever_or_the_recording_says",
                read: |f| d((f.craft_trail, f.craft_patrol)),
                careers: both_with(|c| c.rules.craft_patrol = r::CraftPatrol::Aerodynes),
                at: 69,
                stored: &[],
                replays: "(Nose, Aerodynes)",
                words: &[(
                    &[(CRAFT_TRAIL_LEVER, "on"), (CRAFT_PATROL_LEVER, "clear")],
                    "(Engines, Clear)",
                )],
            },
            RecordingRow {
                test: "the_player_attacks_what_he_strikes_unless_the_lever_or_the_recording_says",
                read: |f| d(f.player_attack),
                careers: both(),
                at: 70,
                stored: &[],
                replays: "Aimed",
                words: &[(&[(PLAYER_ATTACK_LEVER, "struck")], "Struck")],
            },
            RecordingRow {
                test: "bet2_s_lbts_stay_unless_the_lever_or_the_recording_says",
                read: |f| d(f.lbt_flee),
                careers: both(),
                at: 71,
                stored: &[],
                replays: "Authored",
                words: &[(&[(LBT_FLEE_LEVER, "never")], "Never")],
            },
            // The clear ring as 72 stored it: the recording keeps it.
            RecordingRow {
                test: "the_flying_craft_follow_the_preset_unless_the_lever_or_the_recording_says",
                read: |f| d(f.craft_patrol),
                careers: both_with(|c| c.rules.craft_patrol = r::CraftPatrol::Clear),
                at: 72,
                stored: &[],
                replays: "Clear",
                words: &[(&[(CRAFT_PATROL_LEVER, "climb")], "ClimbOut")],
            },
            RecordingRow {
                test: "debris_falls_at_the_map_s_gravity_unless_the_lever_or_the_recording_says",
                read: |f| d(f.debris_gravity),
                careers: both(),
                at: 73,
                stored: &[],
                replays: "OneG",
                words: &[(&[(DEBRIS_GRAVITY_LEVER, "map")], "Map")],
            },
            // R12's start inside scenery as 74 and 75 stored it (76 appends
            // no byte): the recording keeps it.
            RecordingRow {
                test: "a_fighter_inside_scenery_starts_clear_unless_the_lever_or_the_recording_says",
                read: |f| d(f.spawn_clear),
                careers: both_with(|c| c.rules.spawn_clear = r::SpawnClear::Geometry),
                at: 74,
                stored: &[],
                replays: "Geometry",
                words: &[(&[(FIGHTER_START_LEVER, "clear")], "Fighters")],
            },
            RecordingRow {
                test: "a_fighter_inside_scenery_starts_clear_unless_the_lever_or_the_recording_says",
                read: |f| d(f.spawn_clear),
                careers: both_with(|c| c.rules.spawn_clear = r::SpawnClear::Geometry),
                at: 75,
                stored: &[],
                replays: "Geometry",
                words: &[(&[(FIGHTER_START_LEVER, "clear")], "Fighters")],
            },
            RecordingRow {
                test: "the_entry_writes_both_builds_flags_unless_the_lever_or_the_recording_says",
                read: |f| d(f.entry_flags),
                careers: both(),
                at: 76,
                stored: &[],
                replays: "Before",
                words: &[(&[(ENTRY_FLAGS_LEVER, "both")], "BothBuilds")],
            },
            RecordingRow {
                test: "debris_bounces_off_a_roof_unless_the_lever_or_the_recording_says",
                read: |f| d(f.debris_roof),
                careers: both(),
                at: 77,
                stored: &[],
                replays: "Through",
                words: &[(&[(DEBRIS_ROOF_LEVER, "bounce")], "Bounces")],
            },
            RecordingRow {
                test: "the_weapon_pace_is_the_columns_unless_the_lever_or_the_recording_says",
                read: |f| d(f.weapon_pace),
                careers: enhanced(),
                at: 80,
                stored: &[],
                replays: "Recovered",
                words: &[(&[(WEAPON_PACE_LEVER, "retimed")], "Retimed")],
            },
            RecordingRow {
                test: "the_roof_tiers_are_the_columns_unless_the_lever_or_the_recording_says",
                read: |f| d(f.roof_tiers),
                careers: enhanced(),
                at: 81,
                stored: &[],
                replays: "false",
                words: &[(&[(ROOF_TIERS_LEVER, "raised")], "true")],
            },
            // Enhanced's pace as 95 stored it (the retiming, 1; the range
            // pass, 3, is 103's).
            RecordingRow {
                test: "the_weapon_pace_is_the_columns_unless_the_lever_or_the_recording_says",
                read: |f| d(f.weapon_pace),
                careers: enhanced(),
                at: 95,
                stored: &[(81, 3, 1)],
                replays: "Retimed",
                words: &[
                    (&[(WEAPON_PACE_LEVER, "rebalanced")], "Rebalanced"),
                    (&[(WEAPON_PACE_LEVER, "ranged")], "Ranged"),
                ],
            },
            RecordingRow {
                test: "the_walkoff_push_is_the_columns_unless_the_lever_or_the_recording_says",
                read: |f| d(f.walkoff_push),
                careers: enhanced(),
                at: 92,
                stored: &[],
                replays: "Recovered",
                words: &[(&[(WALKOFF_PUSH_LEVER, "pushed")], "Clear")],
            },
            RecordingRow {
                test: "the_missile_let_go_is_the_columns_unless_the_lever_or_the_recording_says",
                read: |f| d(f.missile_let_go),
                careers: enhanced(),
                at: 93,
                stored: &[],
                replays: "Crawl",
                words: &[(&[(MISSILE_LET_GO_LEVER, "let-go")], "LetGo")],
            },
            RecordingRow {
                test: "the_torso_draw_is_the_originals_unless_the_lever_or_the_recording_says",
                read: |f| d(f.torso_draw),
                careers: enhanced(),
                at: 94,
                stored: &[],
                replays: "Salted",
                words: &[(&[(TORSO_DRAW_LEVER, "drawn")], "Drawn")],
            },
            RecordingRow {
                test: "a_thrown_muzzle_takes_its_weapon_unless_the_lever_or_the_recording_says",
                read: |f| d(f.thrown_muzzles),
                careers: enhanced(),
                at: 94,
                stored: &[],
                replays: "FireOn",
                words: &[(&[(THROWN_MUZZLES_LEVER, "destroyed")], "Destroyed")],
            },
            RecordingRow {
                test: "a_weapon_with_no_muzzle_borrows_one_unless_the_lever_or_the_recording_says",
                read: |f| d(f.missing_muzzles),
                careers: enhanced(),
                at: 96,
                stored: &[],
                replays: "StandIn",
                words: &[(&[(MISSING_MUZZLES_LEVER, "borrowed")], "Borrowed")],
            },
            RecordingRow {
                test: "the_original_s_mek_join_mounts_the_weapons_unless_the_lever_or_the_recording_says",
                read: |f| d(f.mek_join),
                careers: enhanced(),
                at: 97,
                stored: &[],
                replays: "FirstMatch",
                words: &[(&[(MEK_JOIN_LEVER, "original")], "Original")],
            },
            // The same recording, before 99: the slope's level drive.
            RecordingRow {
                test: "the_original_s_mek_join_mounts_the_weapons_unless_the_lever_or_the_recording_says",
                read: |f| d(f.slope_pull),
                careers: enhanced(),
                at: 97,
                stored: &[],
                replays: "Level",
                words: &[],
            },
            // One at 98 decodes the original's join it stored.
            RecordingRow {
                test: "the_original_s_mek_join_mounts_the_weapons_unless_the_lever_or_the_recording_says",
                read: |f| d(f.mek_join),
                careers: enhanced(),
                at: 98,
                stored: &[],
                replays: "Original",
                words: &[],
            },
            RecordingRow {
                test: "the_slope_pulls_the_drive_unless_the_lever_or_the_recording_says",
                read: |f| d(f.slope_pull),
                careers: enhanced(),
                at: 98,
                stored: &[],
                replays: "Level",
                words: &[(&[(SLOPE_PULL_LEVER, "pulled")], "Pulled")],
            },
            RecordingRow {
                test: "the_missile_lead_is_the_columns_unless_the_lever_or_the_recording_says",
                read: |f| d(f.missile_lead),
                careers: enhanced(),
                at: 99,
                stored: &[],
                replays: "Pursuit",
                words: &[(&[(MISSILE_LEAD_LEVER, "lead")], "Lead")],
            },
            RecordingRow {
                test: "the_splash_crowd_is_the_columns_unless_the_lever_or_the_recording_says",
                read: |f| d(f.splash_crowd),
                careers: enhanced(),
                at: 100,
                stored: &[],
                replays: "Shared",
                words: &[(&[(SPLASH_CROWD_LEVER, "launcher")], "PerLauncher")],
            },
            RecordingRow {
                test: "a_turned_box_is_its_own_frame_unless_the_lever_or_the_recording_says",
                read: |f| d(f.turned_boxes),
                careers: enhanced(),
                at: 101,
                stored: &[],
                replays: "World",
                words: &[(&[(TURNED_BOXES_LEVER, "own")], "OwnFrame")],
            },
            // Enhanced's pace as 102 stored it (the rebalance, 2).
            RecordingRow {
                test: "the_weapon_pace_is_the_columns_unless_the_lever_or_the_recording_says",
                read: |f| d(f.weapon_pace),
                careers: enhanced(),
                at: 102,
                stored: &[(81, 3, 2)],
                replays: "Rebalanced",
                words: &[(&[(WEAPON_PACE_LEVER, "ranged")], "Ranged")],
            },
            RecordingRow {
                test: "the_shot_ground_is_the_columns_unless_the_lever_or_the_recording_says",
                read: |f| d(f.shot_ground),
                careers: enhanced(),
                at: 103,
                stored: &[],
                replays: "Plane",
                words: &[(&[(SHOT_GROUND_LEVER, "relief")], "Relief")],
            },
            RecordingRow {
                test: "the_actor_ground_is_the_columns_unless_the_lever_or_the_recording_says",
                read: |f| d(f.actor_ground),
                careers: enhanced(),
                at: 104,
                stored: &[],
                replays: "Plane",
                words: &[(&[(ACTOR_GROUND_LEVER, "relief")], "Relief")],
            },
            RecordingRow {
                test: "the_chassis_roots_are_on_their_origin_unless_the_lever_or_the_recording_says",
                read: |f| d(f.chassis_roots),
                careers: enhanced(),
                at: 105,
                stored: &[],
                replays: "Authored",
                words: &[(&[(CHASSIS_ROOTS_LEVER, "origin")], "OnOrigin")],
            },
            RecordingRow {
                test: "the_state_entry_is_recovered_unless_the_lever_or_the_recording_says",
                read: |f| d(f.state_entry),
                careers: enhanced(),
                at: 106,
                stored: &[],
                replays: "Held",
                words: &[(&[(AI_ENTRY_LEVER, "recovered")], "Recovered")],
            },
            RecordingRow {
                test: "the_floating_sheets_are_set_down_unless_the_lever_or_the_recording_says",
                read: |f| d(f.sheet_floats),
                careers: enhanced(),
                at: 107,
                stored: &[],
                replays: "Authored",
                words: &[(&[(SHEET_FLOATS_LEVER, "down")], "SetDown")],
            },
            RecordingRow {
                test: "a_flying_path_holds_its_margin_unless_the_lever_or_the_recording_says",
                read: |f| d(f.path_clearance),
                careers: enhanced(),
                at: 108,
                stored: &[],
                replays: "Authored",
                words: &[(&[(PATH_CLEARANCE_LEVER, "held")], "Held")],
            },
            RecordingRow {
                test: "the_actor_rest_is_the_columns_unless_the_lever_or_the_recording_says",
                read: |f| d(f.actor_rest),
                careers: enhanced(),
                at: 109,
                stored: &[],
                replays: "Before",
                words: &[(&[(ACTOR_REST_LEVER, "settled")], "Settled")],
            },
            RecordingRow {
                test: "the_missile_agility_is_the_columns_unless_the_lever_or_the_recording_says",
                read: |f| d(f.missile_agility),
                careers: enhanced(),
                at: 110,
                stored: &[],
                replays: "Recovered",
                words: &[(&[(MISSILE_AGILITY_LEVER, "sluggish")], "Sluggish")],
            },
            RecordingRow {
                test: "the_anti_missile_system_is_the_columns_unless_the_lever_or_the_recording_says",
                read: |f| d(f.anti_missile),
                careers: enhanced(),
                at: 111,
                stored: &[],
                replays: "Absent",
                words: &[(&[(AMS_LEVER, "tuned")], "Tuned")],
            },
            RecordingRow {
                test: "a_slender_box_is_drawn_unless_the_lever_or_the_recording_says",
                read: |f| d(f.slender_boxes),
                careers: enhanced(),
                at: 112,
                stored: &[],
                replays: "Boxed",
                words: &[(&[(SLENDER_BOXES_LEVER, "drawn")], "Drawn")],
            },
            RecordingRow {
                test: "the_path_ground_is_the_columns_unless_the_lever_or_the_recording_says",
                read: |f| d(f.path_ground),
                careers: enhanced(),
                at: 113,
                stored: &[],
                replays: "Authored",
                words: &[(&[(PATH_GROUND_LEVER, "relief")], "OnRelief")],
            },
            RecordingRow {
                test: "the_lead_rise_is_the_columns_unless_the_lever_or_the_recording_says",
                read: |f| d(f.lead_rise),
                careers: enhanced(),
                at: 114,
                stored: &[],
                replays: "Level",
                words: &[(&[(LEAD_RISE_LEVER, "ground")], "Ground")],
            },
            RecordingRow {
                test: "a_mech_keeps_off_a_vehicles_path_unless_the_lever_or_the_recording_says",
                read: |f| d(f.path_keep_off),
                careers: enhanced(),
                at: 115,
                stored: &[],
                replays: "Charges",
                words: &[(&[(PATH_KEEP_OFF_LEVER, "beside")], "Beside")],
            },
            RecordingRow {
                test: "a_stripped_wreck_is_no_target_unless_the_lever_or_the_recording_says",
                read: |f| d(f.stripped_wreck),
                careers: enhanced(),
                at: 116,
                stored: &[],
                replays: "WholeBox",
                words: &[(&[(STRIPPED_WRECK_LEVER, "clear")], "NoTarget")],
            },
            RecordingRow {
                test: "the_ai_lead_is_the_columns_unless_the_lever_or_the_recording_says",
                read: |f| d(f.ai_lead),
                careers: enhanced(),
                at: 117,
                stored: &[],
                replays: "Unled",
                words: &[(&[(AI_LEAD_LEVER, "enhanced")], "BearingAndPitch")],
            },
            RecordingRow {
                test: "the_ai_group_fire_is_the_group_unless_the_lever_or_the_recording_says",
                read: |f| d(f.ai_group_fire),
                careers: enhanced(),
                at: 118,
                stored: &[],
                replays: "Cursor",
                words: &[(&[(AI_GROUP_FIRE_LEVER, "group")], "Group")],
            },
            RecordingRow {
                test: "a_sealed_box_is_drawn_unless_the_lever_or_the_recording_says",
                read: |f| d(f.sealed_boxes),
                careers: enhanced(),
                at: 119,
                stored: &[],
                replays: "Boxed",
                words: &[(&[(SEALED_BOXES_LEVER, "drawn")], "Drawn")],
            },
            RecordingRow {
                test: "the_landing_is_the_columns_unless_the_lever_or_the_recording_says",
                read: |f| d(f.landing),
                careers: enhanced(),
                at: 120,
                stored: &[],
                replays: "Hover",
                words: &[(&[(LANDING_LEVER, "ground")], "OnGround")],
            },
            RecordingRow {
                test: "a_sealed_box_s_floor_is_lowered_unless_the_lever_or_the_recording_says",
                read: |f| d((f.sealed_boxes, f.sealed_floor)),
                careers: enhanced(),
                at: 121,
                stored: &[],
                replays: "(Drawn, Wide)",
                words: &[(&[(SEALED_BOXES_LEVER, "lowered")], "(Drawn, Lowered)")],
            },
            RecordingRow {
                test: "an_open_box_is_drawn_unless_the_lever_or_the_recording_says",
                read: |f| d(f.open_boxes),
                careers: enhanced(),
                at: 122,
                stored: &[],
                replays: "Boxed",
                words: &[(&[(OPEN_BOXES_LEVER, "drawn")], "Drawn")],
            },
            RecordingRow {
                test: "an_ai_mech_backs_away_unless_the_lever_or_the_recording_says",
                read: |f| d(f.ai_backoff),
                careers: enhanced(),
                at: 123,
                stored: &[],
                replays: "Forward",
                words: &[
                    (&[(AI_BACKOFF_LEVER, "reverse")], "Reverse"),
                    (&[(AI_BACKOFF_LEVER, "cycle")], "Cycle"),
                ],
            },
            RecordingRow {
                test: "arm_0_stands_off_by_the_record_unless_the_lever_or_the_recording_says",
                read: |f| d(f.ai_standoff),
                careers: enhanced(),
                at: 124,
                stored: &[],
                replays: "Flat",
                words: &[(&[(AI_STANDOFF_LEVER, "record")], "Record")],
            },
            RecordingRow {
                test: "the_craft_routes_are_the_columns_unless_the_lever_or_the_recording_says",
                read: |f| d(f.craft_routes),
                careers: enhanced(),
                at: 125,
                stored: &[],
                replays: "Straight",
                words: &[(&[(CRAFT_ROUTES_LEVER, "routed")], "Routed")],
            },
            // Classic's bearing as 126 stored it (127's Classic took the
            // pitch): the recording keeps it.
            RecordingRow {
                test: "the_ai_lead_is_the_columns_unless_the_lever_or_the_recording_says",
                read: |f| d(f.ai_lead),
                careers: vec![Ruleset {
                    rules: Rules {
                        ai_lead: AiLead::Bearing,
                        landing: Landing::Hover,
                        ..Rules::CLASSIC
                    },
                    ..Ruleset::CLASSIC
                }],
                at: 126,
                stored: &[],
                replays: "Bearing",
                words: &[],
            },
            // Classic's hover as 127 stored it: the recording keeps it.
            RecordingRow {
                test: "the_landing_is_the_columns_unless_the_lever_or_the_recording_says",
                read: |f| d(f.landing),
                careers: vec![Ruleset {
                    rules: Rules {
                        landing: Landing::Hover,
                        ..Rules::CLASSIC
                    },
                    ..Ruleset::CLASSIC
                }],
                at: 127,
                stored: &[],
                replays: "Hover",
                words: &[],
            },
            RecordingRow {
                test: "the_group_keys_are_the_columns_unless_the_lever_or_the_recording_says",
                read: |f| d(f.group_keys),
                careers: classic(),
                at: 128,
                stored: &[],
                replays: "Walk",
                words: &[(&[(GROUP_KEYS_LEVER, "sweep")], "Sweep")],
            },
            // An Enhanced career that stored the reverse at once, as 129
            // wrote it, replays it.
            RecordingRow {
                test: "an_ai_mech_backs_away_unless_the_lever_or_the_recording_says",
                read: |f| d(f.ai_backoff),
                careers: vec![Ruleset {
                    rules: Rules {
                        ai_backoff: AiBackoff::Reverse,
                        ..Ruleset::ENHANCED.rules
                    },
                    ..Ruleset::ENHANCED
                }],
                at: 129,
                stored: &[],
                replays: "Reverse",
                words: &[],
            },
            RecordingRow {
                test: "an_open_box_s_floor_is_lowered_unless_the_lever_or_the_recording_says",
                read: |f| d((f.open_boxes, f.open_floor)),
                careers: enhanced(),
                at: 130,
                stored: &[],
                replays: "(Drawn, Wide)",
                words: &[(&[(OPEN_BOXES_LEVER, "lowered")], "(Drawn, Lowered)")],
            },
            RecordingRow {
                test: "the_open_probe_is_the_columns_unless_the_lever_or_the_recording_says",
                read: |f| d(f.open_probe),
                careers: classic(),
                at: 131,
                stored: &[],
                replays: "Drawn",
                words: &[(&[(OPEN_PROBE_LEVER, "boxed")], "Boxed")],
            },
            // RULE 133: a Classic recording at 132 stored 129's sweep (1, where
            // today's Classic writes 2) and replays it, two cursors.
            RecordingRow {
                test: "the_group_keys_are_the_columns_unless_the_lever_or_the_recording_says",
                read: |f| d(f.group_keys),
                careers: classic(),
                at: 132,
                stored: &[(129, 3, 1)],
                replays: "Sweep",
                words: &[(&[(GROUP_KEYS_LEVER, "cursor")], "Cursor")],
            },
            // RULE 134: a Classic recording at 133 stored 133's cursor (2,
            // where today's Classic writes 3) and replays it, the sweep
            // whatever the toggle.
            RecordingRow {
                test: "the_group_keys_are_the_columns_unless_the_lever_or_the_recording_says",
                read: |f| d(f.group_keys),
                careers: classic(),
                at: 133,
                stored: &[(129, 3, 2)],
                replays: "Cursor",
                words: &[(&[(GROUP_KEYS_LEVER, "toggle")], "Toggle")],
            },
            // RULE 135: an Enhanced recording at 134 stored the walk (0,
            // where today's Enhanced writes 6, 142's; 4 at 135) and replays
            // it, one toggle for the whole Mech.
            RecordingRow {
                test: "the_group_keys_are_the_columns_unless_the_lever_or_the_recording_says",
                read: |f| d(f.group_keys),
                careers: vec![Ruleset::ENHANCED],
                at: 134,
                stored: &[(129, 6, 0)],
                replays: "Walk",
                words: &[(&[(GROUP_KEYS_LEVER, "groups")], "Groups")],
            },
            // RULE 137: an Enhanced recording at 136 stored 135's modes (4,
            // where today's Enhanced writes 6, 142's) and replays them, one group
            // key's press at a time.
            RecordingRow {
                test: "the_group_keys_are_the_columns_unless_the_lever_or_the_recording_says",
                read: |f| d(f.group_keys),
                careers: vec![Ruleset::ENHANCED],
                at: 136,
                stored: &[(129, 6, 4)],
                replays: "Groups",
                words: &[(&[(GROUP_KEYS_LEVER, "together")], "Together")],
            },
            // RULE 142: an Enhanced recording at 141 stored 137's keys (5,
            // where today's Enhanced writes 6) and replays them, one group
            // a weapon.
            RecordingRow {
                test: "the_group_keys_are_the_columns_unless_the_lever_or_the_recording_says",
                read: |f| d(f.group_keys),
                careers: vec![Ruleset::ENHANCED],
                at: 141,
                stored: &[(129, 6, 5)],
                replays: "Together",
                words: &[(&[(GROUP_KEYS_LEVER, "shared")], "Shared")],
            },
            // RULE 136: a recording at 135 replays the bot that keeps its
            // target.
            RecordingRow {
                test: "a_bot_turns_on_the_pilot_who_hits_it_unless_the_lever_or_the_recording_says",
                read: |f| d(f.bot_react),
                careers: both(),
                at: 135,
                stored: &[],
                replays: "Kept",
                words: &[(&[(BOT_REACT_LEVER, "pilot")], "Pilot")],
            },
            // RULE 143: a recording at 142 replays no sideways drive.
            RecordingRow {
                test: "a_hovercraft_seat_strafes_in_enhanced_unless_the_lever_says",
                read: |f| d(f.hover_strafe),
                careers: both(),
                at: 142,
                stored: &[],
                replays: "Off",
                words: &[],
            },
            // RULE 146: a recording at 145 replays lut1's trap at its own
            // markers.
            RecordingRow {
                test: "lut1_s_trap_stands_on_its_bait_unless_the_lever_or_the_recording_says",
                read: |f| d(f.trap_markers),
                careers: both(),
                at: 145,
                stored: &[],
                replays: "Windows",
                words: &[],
            },
            // RULE 151: a recording at 150 replays the raw selector.
            RecordingRow {
                test: "a_wingman_comes_back_to_the_player_unless_the_lever_or_the_recording_says",
                read: |f| d(f.leader_selector),
                careers: both(),
                at: 150,
                stored: &[],
                replays: "WorldSlot",
                words: &[],
            },
            // RULE 150: a recording at 149 replays him answering nobody.
            RecordingRow {
                test: "a_hired_aerotech_defends_himself_in_enhanced_unless_the_lever_or_the_recording_says",
                read: |f| d(f.hired_conduct),
                careers: both(),
                at: 149,
                stored: &[],
                replays: "Escort",
                words: &[],
            },
            // And in the Stuka.
            RecordingRow {
                test: "a_hired_aerotech_flies_his_own_fighter_unless_the_lever_or_the_recording_says",
                read: |f| d(f.hired_model),
                careers: both(),
                at: 149,
                stored: &[],
                replays: "Stuka",
                words: &[],
            },
            // RULE 153: a recording at 152 replays a fighter without its engines hovers.
            RecordingRow {
                test: "a_fighter_without_its_engines_crashes_in_enhanced_unless_the_lever_or_the_recording_says",
                read: |f| d(f.engine_loss),
                careers: both(),
                at: 152,
                stored: &[],
                replays: "Hovers",
                words: &[],
            },
            // RULE 154: a recording at 153 replays sol1's champions in the
            // middle of the arena.
            RecordingRow {
                test: "sol1_s_champions_start_in_their_caves_unless_the_lever_or_the_recording_says",
                read: |f| d(f.arena_starts),
                careers: both(),
                at: 153,
                stored: &[],
                replays: "Titanium",
                words: &[],
            },
            // RULE 155: a recording at 154 replays a Clan Jenner on the Inner
            // Sphere's chassis.
            RecordingRow {
                test: "the_clans_jenner_is_the_iic_unless_the_lever_or_the_recording_says",
                read: |f| d(f.clan_jenner),
                careers: both(),
                at: 154,
                stored: &[],
                replays: "InnerSphere",
                words: &[],
            },
            // RULE 156: a recording at 155 replays wou1's lance with no
            // formation.
            RecordingRow {
                test: "wou1s_lance_has_its_formation_unless_the_lever_or_the_recording_says",
                read: |f| d(f.scene_formations),
                careers: both(),
                at: 155,
                stored: &[],
                replays: "Authored",
                words: &[],
            },
            // RULE 157: a recording at 156 replays its actors pressing on.
            RecordingRow {
                test: "a_pressed_actor_backs_off_in_enhanced_unless_the_lever_or_the_recording_says",
                read: |f| d(f.way_out),
                careers: both(),
                at: 156,
                stored: &[],
                replays: "Presses",
                words: &[],
            },
            // RULE 158: a recording at 157 replays as flown: each held Mech
            // woke for itself.
            RecordingRow {
                test: "the_held_mechs_near_one_that_is_hit_wake_with_it_in_enhanced_unless_the_lever_or_the_recording_says",
                read: |f| d(f.wake_together),
                careers: both(),
                at: 157,
                stored: &[],
                replays: "Alone",
                words: &[],
            },
            // RULE 159: a recording at 158 replays as flown: a held Mech
            // woken by an attack started from cold.
            RecordingRow {
                test: "a_mech_woken_by_an_attack_starts_quickly_in_enhanced_unless_the_lever_or_the_recording_says",
                read: |f| d(f.quick_start),
                careers: both(),
                at: 158,
                stored: &[],
                replays: "Cold",
                words: &[],
            },
            // RULE 160: a recording at 159 replays as flown: a shot did all
            // of its damage to the end of its flight.
            RecordingRow {
                test: "damage_falls_off_past_the_listed_range_in_enhanced_unless_the_lever_or_the_recording_says",
                read: |f| d(f.range_falloff),
                careers: both(),
                at: 159,
                stored: &[],
                replays: "Whole",
                words: &[],
            },
            // RULE 161: a recording at 160 replays as flown: an AI pilot
            // fired inside his listed ranges alone.
            RecordingRow {
                test: "an_ai_pilot_answers_fire_from_past_his_range_in_enhanced_unless_the_lever_or_the_recording_says",
                read: |f| d(f.long_fire),
                careers: both(),
                at: 160,
                stored: &[],
                replays: "Listed",
                words: &[],
            },
            // RULE 152: a recording at 149 replays no lost arrival granted.
            RecordingRow {
                test: "a_lost_dropship_is_waited_for_in_classic_alone_unless_the_lever_or_the_recording_says",
                read: |f| d(f.craft_arrivals),
                careers: both(),
                at: 149,
                stored: &[],
                replays: "Awaited",
                words: &[],
            },
            // RULE 149: a recording at 147 replays without a hired fighter.
            RecordingRow {
                test: "a_hired_aerotech_flies_unless_the_lever_or_the_recording_says",
                read: |f| d(f.hired_fighter),
                careers: both(),
                at: 147,
                stored: &[],
                replays: "Absent",
                words: &[],
            },
            // RULE 147: a recording at 146 replays without MASC.
            RecordingRow {
                test: "a_pilot_s_masc_works_in_enhanced_unless_the_lever_or_the_recording_says",
                read: |f| d(f.masc),
                careers: both(),
                at: 146,
                stored: &[],
                replays: "Absent",
                words: &[],
            },
            // RULE 145: a recording at 144 replays no craft spacing.
            RecordingRow {
                test: "craft_of_one_flight_keep_their_distance_in_enhanced_unless_the_lever_says",
                read: |f| d(f.craft_spacing),
                careers: both(),
                at: 144,
                stored: &[],
                replays: "Off",
                words: &[],
            },
            RecordingRow {
                test: "explicit_fixed_spacing_survives_a_custom_138_recording",
                read: |f| d(f.machine_gun_rounds),
                careers: vec![Ruleset::CLASSIC],
                at: 138,
                stored: &[(138, 0, 1)],
                replays: "Three",
                words: &[],
            },
            RecordingRow {
                test: "classic_139_keeps_cycle_until_overridden",
                read: |f| d(f.machine_gun_rounds),
                careers: vec![Ruleset::CLASSIC],
                at: 139,
                stored: &[(138, 0, 2)],
                replays: "Cycle",
                words: &[
                    (&[(MG_ROUNDS_LEVER, "classic")], "One"),
                    (&[(MG_ROUNDS_LEVER, "three")], "Cycle"),
                ],
            },
            // RULE 138: a recording at 137 replays one round a unit.
            RecordingRow {
                test: "the_machine_gun_rounds_are_the_columns_unless_the_lever_or_the_recording_says",
                read: |f| d(f.machine_gun_rounds),
                careers: both(),
                at: 137,
                stored: &[],
                replays: "One",
                words: &[
                    (
                        &[(MG_ROUNDS_LEVER, "three"), (WEAPON_PACE_LEVER, "ranged")],
                        "Three",
                    ),
                    (
                        &[(MG_ROUNDS_LEVER, "three"), (WEAPON_PACE_LEVER, "retimed")],
                        "Cycle",
                    ),
                ],
            },
        ]
    }

    /// **A landing is credited to the last unit whose damage reached the
    /// Mech, else nobody** (wave 5's D7, both presets); `player` gives both
    /// original builds' rule.
    #[test]
    fn a_landing_is_credited_to_the_last_damager_unless_the_lever_says_the_player() {
        use mercs_sim::kill_credit::LandingCredit;
        let credit = |pairs: &[(&str, &str)]| {
            let pairs: Vec<(String, String)> = pairs
                .iter()
                .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
                .collect();
            landing_credit_from(move |name| {
                pairs
                    .iter()
                    .find(|(k, _)| k == name)
                    .map(|(_, v)| v.clone())
            })
        };
        assert_eq!(credit(&[]), LandingCredit::LastDamager);
        for word in ["player", "PLAYER", "original"] {
            assert_eq!(
                credit(&[(LANDING_CREDIT_LEVER, word)]),
                LandingCredit::Player,
                "{word}"
            );
        }
        assert_eq!(
            credit(&[(LANDING_CREDIT_LEVER, "nonsense")]),
            LandingCredit::LastDamager
        );
    }

    /// **A wreck's blast is credited to its killer and a wall's kill to the
    /// last to damage the Mech** (wave 5's D8, both presets); `wreck` gives
    /// this project's blast rule before, `nobody` both original builds'
    /// collision rule; an unknown word says nothing.
    #[test]
    fn a_blast_credits_the_killer_and_a_wall_the_last_damager_unless_the_levers_say() {
        use mercs_sim::kill_credit::{BlastCredit, CollisionCredit};
        let reader = |pairs: &[(&str, &str)]| {
            let pairs: Vec<(String, String)> = pairs
                .iter()
                .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
                .collect();
            move |name: &str| {
                pairs
                    .iter()
                    .find(|(k, _)| k == name)
                    .map(|(_, v)| v.clone())
            }
        };
        assert_eq!(blast_credit_from(reader(&[])), BlastCredit::Killer);
        assert_eq!(
            collision_credit_from(reader(&[])),
            CollisionCredit::LastDamager
        );
        for word in ["wreck", "WRECK", "before"] {
            assert_eq!(
                blast_credit_from(reader(&[(BLAST_CREDIT_LEVER, word)])),
                BlastCredit::Wreck,
                "{word}"
            );
        }
        for word in ["nobody", "Nobody", "original"] {
            assert_eq!(
                collision_credit_from(reader(&[(COLLISION_CREDIT_LEVER, word)])),
                CollisionCredit::Nobody,
                "{word}"
            );
        }
        assert_eq!(
            blast_credit_from(reader(&[(BLAST_CREDIT_LEVER, "nonsense")])),
            BlastCredit::Killer
        );
        assert_eq!(
            collision_credit_from(reader(&[(COLLISION_CREDIT_LEVER, "nonsense")])),
            CollisionCredit::LastDamager
        );
        // Each lever reads its own name alone.
        assert_eq!(
            blast_credit_from(reader(&[(COLLISION_CREDIT_LEVER, "nobody")])),
            BlastCredit::Killer
        );
        assert_eq!(
            collision_credit_from(reader(&[(BLAST_CREDIT_LEVER, "wreck")])),
            CollisionCredit::LastDamager
        );
    }

    /// **An ammunition explosion's blast is credited to the blow that set
    /// it off** (wave 5's G12, both presets); `victim` gives this project's
    /// rule before; an unknown word, or another lever, says nothing.
    #[test]
    fn an_ammunition_explosion_credits_the_attacker_unless_the_lever_says() {
        use mercs_sim::kill_credit::AmmunitionCredit;
        let reader = |pairs: &[(&str, &str)]| {
            let pairs: Vec<(String, String)> = pairs
                .iter()
                .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
                .collect();
            move |name: &str| {
                pairs
                    .iter()
                    .find(|(k, _)| k == name)
                    .map(|(_, v)| v.clone())
            }
        };
        assert_eq!(
            ammunition_credit_from(reader(&[])),
            AmmunitionCredit::Attacker
        );
        for word in ["victim", "VICTIM", "before"] {
            assert_eq!(
                ammunition_credit_from(reader(&[(AMMUNITION_CREDIT_LEVER, word)])),
                AmmunitionCredit::Victim,
                "{word}"
            );
        }
        assert_eq!(
            ammunition_credit_from(reader(&[(AMMUNITION_CREDIT_LEVER, "nonsense")])),
            AmmunitionCredit::Attacker
        );
        assert_eq!(
            ammunition_credit_from(reader(&[(BLAST_CREDIT_LEVER, "wreck")])),
            AmmunitionCredit::Attacker
        );
    }

    /// **mcc7's barracks record shown when it fails** (wave 5's G14, both
    /// presets); `authored` keeps it hidden, as both builds; an unknown
    /// word, or another lever, says nothing.
    #[test]
    fn a_hidden_record_is_shown_when_it_fails_unless_the_lever_says() {
        use mercs_sim::hidden_failures::HiddenFailures;
        let reader = |pairs: &[(&str, &str)]| {
            let pairs: Vec<(String, String)> = pairs
                .iter()
                .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
                .collect();
            move |name: &str| {
                pairs
                    .iter()
                    .find(|(k, _)| k == name)
                    .map(|(_, v)| v.clone())
            }
        };
        assert_eq!(hidden_failures_from(reader(&[])), HiddenFailures::Shown);
        for word in ["authored", "ORIGINAL", "hidden"] {
            assert_eq!(
                hidden_failures_from(reader(&[(HIDDEN_FAILURES_LEVER, word)])),
                HiddenFailures::Authored,
                "{word}"
            );
        }
        assert_eq!(
            hidden_failures_from(reader(&[(HIDDEN_FAILURES_LEVER, "nonsense")])),
            HiddenFailures::Shown
        );
        assert_eq!(
            hidden_failures_from(reader(&[(AMMUNITION_CREDIT_LEVER, "victim")])),
            HiddenFailures::Shown
        );
        // And the binding corrections (G14's follow-up), the same way.
        use mercs_sim::unbound_targets::BindingCorrections;
        assert_eq!(
            binding_corrections_from(reader(&[])),
            BindingCorrections::Corrected
        );
        for word in ["authored", "Original"] {
            assert_eq!(
                binding_corrections_from(reader(&[(BINDING_CORRECTIONS_LEVER, word)])),
                BindingCorrections::Authored,
                "{word}"
            );
        }
        assert_eq!(
            binding_corrections_from(reader(&[(HIDDEN_FAILURES_LEVER, "authored")])),
            BindingCorrections::Corrected
        );
    }

    /// **The mission music's soundtrack and loop are the career's, and the
    /// levers override them both ways**: Classic the player's originals with
    /// the disc's gap, Enhanced the remade set looped seamlessly; an unknown
    /// word says nothing. Neither moves the look's preset.
    #[test]
    fn the_mission_music_is_the_career_s_and_the_levers_override_it() {
        use crate::music::mission::{LOOP_LEVER, SOUNDTRACK_LEVER};
        use mercs_campaign::ruleset::{MusicLoop, Soundtrack};
        let music = |base: Ruleset, pairs: &[(&str, &str)]| {
            let p = flight_rules_over(base, &overrides(pairs)).presentation;
            (p.soundtrack, p.music_loop, p.look_preset())
        };
        assert_eq!(
            music(Ruleset::CLASSIC, &[]),
            (Soundtrack::Originals, MusicLoop::Disc, Preset::Classic)
        );
        assert_eq!(
            music(Ruleset::ENHANCED, &[]),
            (Soundtrack::Remade, MusicLoop::Seamless, Preset::Enhanced)
        );
        assert_eq!(
            music(
                Ruleset::CLASSIC,
                &[(SOUNDTRACK_LEVER, "remade"), (LOOP_LEVER, "seamless")]
            ),
            (Soundtrack::Remade, MusicLoop::Seamless, Preset::Classic)
        );
        assert_eq!(
            music(
                Ruleset::ENHANCED,
                &[(SOUNDTRACK_LEVER, "Originals"), (LOOP_LEVER, "gap")]
            ),
            (Soundtrack::Originals, MusicLoop::Disc, Preset::Enhanced)
        );
        assert_eq!(
            music(
                Ruleset::ENHANCED,
                &[(SOUNDTRACK_LEVER, "classic"), (LOOP_LEVER, "disc")]
            ),
            (Soundtrack::Originals, MusicLoop::Disc, Preset::Enhanced)
        );
        assert_eq!(
            music(
                Ruleset::CLASSIC,
                &[(SOUNDTRACK_LEVER, "sideways"), (LOOP_LEVER, "")]
            ),
            (Soundtrack::Originals, MusicLoop::Disc, Preset::Classic)
        );
    }

    /// One row of [`each_look_is_the_career_s_and_its_lever_overrides_it`]: the
    /// test the rows replace, the lever, the presentation's field, then each
    /// career and lever word with the value the flight must take. A failing
    /// row names its test, its career and its word.
    macro_rules! words {
        ($test:literal, $lever:expr, $field:ident; $(($base:expr, $word:expr) => $want:expr),+ $(,)?) => {{
            $(
                assert_eq!(
                    flight_rules_over($base, &overrides(&[($lever, $word)])).presentation.$field,
                    $want,
                    "{}: {} with {:?}",
                    $test,
                    stringify!($base),
                    $word
                );
            )+
        }};
    }

    /// **Each look is the career's, and its lever overrides it both ways**
    /// (the tests' audit, 2026-12-08: eight tests of one shape folded into a
    /// table each): an empty or unknown word says nothing. The HUD (E8:
    /// `MERCS_ENHANCED_HUD=1` turns it on over a Classic career, `0` off over
    /// an Enhanced one); the GPU world's fan (ADR 0045: Classic the
    /// original's, Enhanced the faces' own triangles, and the device takes
    /// the presentation's word as it is); the point lights' law (ADR 0052:
    /// Classic the box, Enhanced the falloff; `on`, the word the review
    /// launcher used while it was judged, is the falloff); the rotor (V11:
    /// the 8-bit build's flipbook under Classic, the spun blades under
    /// Enhanced, `MERCS_ROTOR` any of the three); the falls (W7) and the sky
    /// (S7), any of three; the Mech models (B13, `RULE` version 51: an
    /// Enhanced career stored on the archive's keeps them) and the Mech gait
    /// (`RULE` version 83, ADR 0109).
    #[test]
    fn each_look_is_the_career_s_and_its_lever_overrides_it() {
        use crate::hardware::world::WorldFan as Device;
        use mercs_campaign::ruleset::{Falls, MechGait, Rotor, SkyStyle};
        words!("the_hud_is_the_career_s_and_the_lever_overrides_it", "MERCS_ENHANCED_HUD", hud;
            (Ruleset::CLASSIC, "") => HudStyle::Original,
            (Ruleset::ENHANCED, "") => HudStyle::Enhanced,
            (Ruleset::CLASSIC, "1") => HudStyle::Enhanced,
            (Ruleset::ENHANCED, "0") => HudStyle::Original,
            (Ruleset::ENHANCED, "original") => HudStyle::Original,
        );
        words!("the_world_fan_is_the_career_s_and_the_lever_overrides_it",
            crate::resident_world::FAN_LEVER, world_fan;
            (Ruleset::CLASSIC, "") => WorldFan::Original,
            (Ruleset::ENHANCED, "") => WorldFan::Faces,
            (Ruleset::CLASSIC, "faces") => WorldFan::Faces,
            (Ruleset::ENHANCED, "original") => WorldFan::Original,
            (Ruleset::ENHANCED, "classic") => WorldFan::Original,
            (Ruleset::CLASSIC, "enhanced") => WorldFan::Faces,
            (Ruleset::CLASSIC, "sideways") => WorldFan::Original,
        );
        assert_eq!(
            crate::resident_world::device_fan(WorldFan::Original),
            Device::Original,
            "the_world_fan_is_the_career_s_and_the_lever_overrides_it: the device's"
        );
        assert_eq!(
            crate::resident_world::device_fan(WorldFan::Faces),
            Device::Faces,
            "the_world_fan_is_the_career_s_and_the_lever_overrides_it: the device's"
        );
        words!("the_light_law_is_the_career_s_and_the_lever_overrides_it",
            crate::hardware::world::FALLOFF_LEVER, light_law;
            (Ruleset::CLASSIC, "") => LightLaw::Box,
            (Ruleset::ENHANCED, "") => LightLaw::Falloff,
            (Ruleset::CLASSIC, "on") => LightLaw::Falloff,
            (Ruleset::CLASSIC, "Falloff") => LightLaw::Falloff,
            (Ruleset::ENHANCED, "off") => LightLaw::Box,
            (Ruleset::ENHANCED, "classic") => LightLaw::Box,
            (Ruleset::ENHANCED, "box") => LightLaw::Box,
            (Ruleset::CLASSIC, "sideways") => LightLaw::Box,
            (Ruleset::ENHANCED, "sideways") => LightLaw::Falloff,
        );
        words!("the_rotor_is_the_career_s_and_the_lever_overrides_it", crate::rotor::LEVER, rotor;
            (Ruleset::CLASSIC, "") => Rotor::Flipbook,
            (Ruleset::ENHANCED, "") => Rotor::Spun,
            (Ruleset::ENHANCED, "flipbook") => Rotor::Flipbook,
            (Ruleset::CLASSIC, " Modern ") => Rotor::Spun,
            (Ruleset::CLASSIC, "blur") => Rotor::Blur,
            (Ruleset::ENHANCED, "grey") => Rotor::Spun,
        );
        words!("the_falls_are_the_career_s_and_the_lever_overrides_them", crate::falls::LEVER, falls;
            (Ruleset::CLASSIC, "") => Falls::Recovered,
            (Ruleset::ENHANCED, "") => Falls::Modern,
            (Ruleset::ENHANCED, "none") => Falls::None,
            (Ruleset::ENHANCED, " Classic ") => Falls::Recovered,
            (Ruleset::CLASSIC, "modern") => Falls::Modern,
            (Ruleset::CLASSIC, "sideways") => Falls::Recovered,
            (Ruleset::ENHANCED, "sideways") => Falls::Modern,
        );
        words!("the_sky_is_the_career_s_and_the_lever_overrides_it", crate::sky_remade::LEVER, sky;
            (Ruleset::CLASSIC, "") => SkyStyle::Original,
            (Ruleset::ENHANCED, "") => SkyStyle::Modern,
            (Ruleset::ENHANCED, "original") => SkyStyle::Original,
            (Ruleset::ENHANCED, " Classic ") => SkyStyle::Original,
            (Ruleset::ENHANCED, "remade") => SkyStyle::Remade,
            (Ruleset::CLASSIC, "modern") => SkyStyle::Modern,
            (Ruleset::CLASSIC, "sideways") => SkyStyle::Original,
            (Ruleset::ENHANCED, "sideways") => SkyStyle::Modern,
        );
        let stored = {
            let mut stored = Ruleset::ENHANCED;
            stored.presentation.mech_models = MechModels::Archive;
            stored
        };
        words!("the_mech_models_follow_the_column_and_the_lever_decides", "MERCS_MECHS", mech_models;
            (Ruleset::ENHANCED, "") => MechModels::Remade,
            (Ruleset::CLASSIC, "") => MechModels::Archive,
            (Ruleset::ENHANCED, "archive") => MechModels::Archive,
            (Ruleset::ENHANCED, "classic") => MechModels::Archive,
            (Ruleset::CLASSIC, "remade") => MechModels::Remade,
            (Ruleset::ENHANCED, "anything") => MechModels::Remade,
            (stored, "") => MechModels::Archive,
            (stored, "remade") => MechModels::Remade,
        );
        words!("the_mech_gait_follows_the_column_and_the_lever_decides", MECH_GAIT_LEVER, mech_gait;
            (Ruleset::ENHANCED, "") => MechGait::Planted,
            (Ruleset::CLASSIC, "") => MechGait::Recovered,
            (Ruleset::ENHANCED, "recovered") => MechGait::Recovered,
            (Ruleset::ENHANCED, "classic") => MechGait::Recovered,
            (Ruleset::CLASSIC, "planted") => MechGait::Planted,
            (Ruleset::ENHANCED, "anything") => MechGait::Planted,
        );
    }

    /// **The career's presentation reaches the flight.** Until 2026-09-24 the
    /// options page recorded it and the renderer read only the levers, so a
    /// Classic career flew Enhanced pictures without a word.
    #[test]
    fn a_career_s_presentation_reaches_the_flight() {
        let classic = Ruleset {
            rules: mercs_campaign::ruleset::Rules::ENHANCED,
            presentation: Presentation::CLASSIC,
        };
        let flight = flight_rules_over(classic, &Overrides::default());
        assert_eq!(flight.presentation, Presentation::CLASSIC);
        let flight = flight_rules_over(Ruleset::ENHANCED, &Overrides::default());
        assert_eq!(flight.presentation, Presentation::ENHANCED);
        // One setting touched on the page travels alone.
        let mut custom = Ruleset::ENHANCED;
        custom.presentation.death_card = DeathCard::Fixed;
        let flight = flight_rules_over(custom, &Overrides::default());
        assert_eq!(flight.presentation.death_card, DeathCard::Fixed);
        assert_eq!(flight.presentation.effect_depth, EffectDepth::Sorted);
    }

    /// **The software renderer flies the flat floor** (the owner, checklist
    /// 18; ADR 0196): no relief under Enhanced, none under Classic as
    /// before, and a `MERCS_RELIEF` that names its own decides; the hardware
    /// device changes nothing.
    #[test]
    fn the_software_renderer_flies_the_flat_floor() {
        use crate::hardware::Renderer;
        let relief = |base: Ruleset, renderer: Renderer, pairs: &[(&str, &str)]| {
            let mut over = overrides(pairs);
            let moved = software_floor(&mut over, renderer);
            (moved, flight_rules_over(base, &over).ground_relief)
        };
        assert_eq!(
            relief(Ruleset::ENHANCED, Renderer::Hardware, &[]),
            (false, Some(20.0))
        );
        assert_eq!(
            relief(Ruleset::ENHANCED, Renderer::Software, &[]),
            (true, None)
        );
        assert_eq!(
            relief(Ruleset::CLASSIC, Renderer::Software, &[]),
            (true, None)
        );
        assert_eq!(
            relief(
                Ruleset::ENHANCED,
                Renderer::Software,
                &[("MERCS_RELIEF", "on")]
            ),
            (false, Some(20.0)),
            "a lever that names its own decides"
        );
        assert_eq!(
            relief(
                Ruleset::ENHANCED,
                Renderer::Hardware,
                &[("MERCS_RELIEF", "off")]
            ),
            (false, None)
        );
    }

    /// **Ground detail is on at strength 20 under Enhanced and off under
    /// Classic** (`RULE` version 29, the owner's T1), **and `MERCS_RELIEF`
    /// sets it for a local flight** (ADR 0048): a number is on at that
    /// strength, `on` at the career's, `off` back to the flat floor, and
    /// anything else says nothing.
    #[test]
    fn the_relief_follows_the_preset_and_its_lever_sets_the_strength() {
        let relief = |base: Ruleset, value: &str| {
            flight_rules_over(base, &overrides(&[("MERCS_RELIEF", value)])).ground_relief
        };
        assert_eq!(relief(Ruleset::CLASSIC, ""), None);
        assert_eq!(relief(Ruleset::ENHANCED, ""), Some(20.0));
        assert_eq!(relief(Ruleset::ENHANCED, "off"), None);
        // `classic` is Classic's column, its strength too (round eleven);
        // `off` keeps the career's strength under the flat floor.
        assert_eq!(relief(Ruleset::ENHANCED, "classic"), None);
        let strength = |base: Ruleset, value: &str| {
            resolve(base, &overrides(&[("MERCS_RELIEF", value)])).rules
        };
        assert_eq!(
            strength(Ruleset::ENHANCED, "classic").ground_relief_strength,
            1.0
        );
        assert_eq!(
            strength(Ruleset::ENHANCED, "off").ground_relief_strength,
            20.0
        );
        assert_eq!(
            strength(Ruleset::ENHANCED, "classic").preset(),
            Preset::Custom,
            "the floor alone is one column of many"
        );
        assert_eq!(relief(Ruleset::ENHANCED, "1.5"), Some(1.5));
        assert_eq!(relief(Ruleset::CLASSIC, " 2 "), Some(2.0));
        assert_eq!(relief(Ruleset::ENHANCED, "0"), Some(0.0));
        assert_eq!(relief(Ruleset::ENHANCED, "on"), Some(20.0));
        assert_eq!(relief(Ruleset::CLASSIC, "on"), Some(1.0));
        assert_eq!(relief(Ruleset::ENHANCED, "-1"), Some(20.0));
        assert_eq!(relief(Ruleset::ENHANCED, "strong"), Some(20.0));
        assert_eq!(relief(Ruleset::CLASSIC, "strong"), None);
        let mut career = Ruleset::ENHANCED;
        career.rules.ground_relief = GroundRelief::Detailed;
        career.rules.ground_relief_strength = 3.0;
        assert_eq!(relief(career, ""), Some(3.0));
        assert_eq!(relief(career, "ON"), Some(3.0));
        assert_eq!(relief(career, "off"), None);
        assert_eq!(relief(career, "0.5"), Some(0.5));
    }

    /// A lever still wins over the career, for one flight.
    #[test]
    fn a_lever_overrides_the_career_s_presentation() {
        let flight = flight_rules_over(
            Ruleset::ENHANCED,
            &overrides(&[
                ("MERCS_DEATH_CARD", "classic"),
                ("MERCS_FADES", "lookup"),
                ("MERCS_CORNER_MARKS", "classic"),
            ]),
        );
        assert_eq!(flight.presentation.death_card, DeathCard::Fixed);
        assert_eq!(flight.presentation.corner_marks, CornerMarks::Kept);
        // Enhanced's column since B13 (`RULE` version 51), no lever set.
        assert_eq!(flight.presentation.mech_models, MechModels::Remade);
        assert_eq!(flight.presentation.view_pitch, ViewPitch::Centred);
        assert_eq!(flight.presentation.fades, Fades::Lookup);
        assert_eq!(flight.presentation.effect_depth, EffectDepth::Sorted);
        let flight = flight_rules_over(
            Ruleset::CLASSIC,
            &overrides(&[("MERCS_EIGHT_BIT", "0"), ("MERCS_DAMAGE_SHADE", "graded")]),
        );
        assert!(!flight.presentation.eight_bit_look);
        assert_eq!(flight.presentation.damage_shade, DamageShade::Graded);
    }

    /// **Both spellings the client has ever honoured.** The renderer took
    /// `MERCS_FADES=lookup` and `MERCS_EIGHT_BIT=off`; the overrides took
    /// `classic` and read `off` as on. One parser now takes them all.
    #[test]
    fn the_levers_keep_every_spelling_the_renderer_took() {
        for fades in ["lookup", "LOOKUP", "classic"] {
            assert_eq!(
                overrides(&[("MERCS_FADES", fades)]).fades,
                Some(Fades::Lookup),
                "{fades}"
            );
        }
        assert_eq!(overrides(&[("MERCS_FADES", "analytic")]).fades, None);
        for (value, on) in [
            ("1", true),
            ("on", true),
            ("0", false),
            ("off", false),
            ("OFF", false),
        ] {
            assert_eq!(
                overrides(&[("MERCS_EIGHT_BIT", value)]).eight_bit_look,
                Some(on),
                "{value}"
            );
        }
        assert_eq!(
            overrides(&[("MERCS_EFFECT_DEPTH", "classic")]).effect_depth,
            Some(EffectDepth::InFront)
        );
        assert_eq!(
            overrides(&[("MERCS_DAMAGE_SHADE", "classic")]).damage_shade,
            Some(DamageShade::MapsOwn)
        );
        assert!(!overrides(&[]).any(), "silence overrides nothing");
    }
}

#[cfg(test)]
mod chassis_lookup_tests {
    use super::*;

    #[test]
    #[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
    fn every_catalog_mech_resolves_to_a_visible_preview() {
        let bytes = std::fs::read(std::env::var("MERCS_PRJ").unwrap()).unwrap();
        let group = mercs_formats::prj_directory::parse_group(&bytes, "BWD").unwrap();
        let mut checked = 0;
        let mut shortened = Vec::new();
        let mut failures = Vec::new();
        for row in mercs_campaign::catalog::CHASSIS
            .iter()
            .filter(|row| row.tonnage > 0)
        {
            checked += 1;
            let name = chassis_of(&bytes, row.key, "unused");
            if name != row.stem {
                shortened.push(row.key);
            }
            if !group
                .symbols
                .iter()
                .any(|s| s.name.eq_ignore_ascii_case(&name))
            {
                failures.push(format!("{}: no BWD named {name}", row.key));
                continue;
            }
            let Some(preview) = crate::hangar::MechPreview::build(&bytes, &name) else {
                failures.push(format!("{}: empty model {name}", row.key));
                continue;
            };
            let frame = preview.render((168, 220), std::f32::consts::PI + 0.2, usize::MAX, [0; 8]);
            let visible = frame.image.colour.iter().filter(|p| p[3] != 0).count();
            if visible < 100 {
                failures.push(format!("{}: only {visible} visible pixels", row.key));
            }
            if row.stem.len() > 8
                && let Ok(directory) = std::env::var("MERCS_RENDER_OUT")
            {
                std::fs::create_dir_all(&directory).unwrap();
                let frame =
                    preview.render((336, 440), std::f32::consts::PI + 0.2, usize::MAX, [0; 8]);
                std::fs::write(
                    std::path::Path::new(&directory).join(format!("preview-{}.png", row.key)),
                    mercs_render::png::encode_rgba(336, 440, &frame.image.colour),
                )
                .unwrap();
            }
        }
        println!(
            "Catalog preview census: {checked} Mech rows, shortened {shortened:?}, failures {failures:?}"
        );
        assert_eq!(checked, 63);
        assert_eq!(shortened, ["whw", "vin", "cen", "tre", "hil"]);
        assert!(failures.is_empty(), "{failures:?}");
    }
}

// A launch put into an assembled mission moved into the session (ADR
// 0111); re-exported where it always was.
#[cfg(test)]
pub use mercs_session::launch::apply_launch;
pub use mercs_session::launch::career_lance_reaches;

/// The result block for the player's star, as the debrief and settlement read
/// it: the outcome, and each objective's status with the mission table's kind
/// byte and description.
pub(crate) fn mission_result(
    runtime: &mercs_sim::mission_runtime::MissionRuntime,
    abandoned: bool,
    closure: &[(String, Vec<u8>)],
) -> MissionResult {
    let star = runtime.mission.player_star().unwrap_or(0);
    let outcome = if abandoned {
        0
    } else {
        match runtime.mission.outcome() {
            Some(Status::Succeeded) => mercs_sim::result::OUTCOME_SUCCESS,
            Some(Status::Failed) => 3,
            Some(Status::TimedOut) => 4,
            _ => 0,
        }
    };
    let tables = assembly::mission_tables(closure);
    let table = tables.get(star);
    MissionResult::from_star(&runtime.mission, star, outcome, *b"MRES", |index| {
        let record = table.and_then(|t| t.records.get(index));
        // **The record's own kind byte, `+0x2E`**, which settlement pays by.
        // The mission-result specification's "serialized `+0x54`" counts from
        // the chunk payload, `0x26` bytes ahead of the first record. Until
        // 2026-09-23 this read `+0x54` from the record instead, the high byte
        // of the target-group word: 255 or 0 on every shipped record, a kind
        // no rate is paid for, so no campaign objective ever paid.
        let kind = record.map_or(0, |r| r.result_kind);
        let text = record.map_or_else(
            || format!("Objective {}", index + 1),
            |r| r.description.clone(),
        );
        (kind, text)
    })
}

/// A salvage record's eight sections, front armour, rear armour and
/// structure, in the chassis's own figures.
///
/// **As the Mech died, not as the burning left it**: the original's node
/// copies the sections at the death (`0x10059A10`). A section at or below
/// zero structure with either face gone is zeroed, the writer's threshold.
///
/// **Structure as well as armour comes back to the chassis's own.** The
/// durability lever (ADR 0014) scales both at load, and the lance's return
/// undoes both (`combat::returned_config`). This undid only the armour and
/// stored a salvaged Timber Wolf at 222 of 114.
fn recovery_sections(mech: &mercs_sim::mech::MechState) -> [[i32; 3]; 8] {
    let at_death = mech.sections_at_death.unwrap_or(mech.sections);
    // **The armour divided by the difficulty's multiplier too**, as the
    // original's salvage node does (`0x10059BB9`, structure undivided).
    let armour = mech.spec.armour_scale();
    let structure = mech.spec.structure_scale();
    std::array::from_fn(|i| {
        let s = at_death[i];
        if s.internal <= 0.0 && (s.front_armor <= 0.0 || s.rear_armor <= 0.0) {
            [0; 3]
        } else {
            [
                (s.front_armor / armour) as i32,
                (s.rear_armor / armour) as i32,
                (s.internal / structure) as i32,
            ]
        }
    })
}

/// The original candidate gate: own-side wrecks, plus enemy Mechs killed by
/// the player. No kill-total proxy and no vehicle/neutral salvage; and only
/// a Mech a player may own, by the wreck's configuration (ADR 0308, both
/// rulesets).
///
/// **A wreck that was a company Mech carries its identity** (ADR 0290), tied
/// by the seat alone, as [`returned_from`] ties each Mech's damage: the
/// player's own, and a lance mate's by its formation slot in the player's
/// group where the career's lance flies the scene. The settlement gives it
/// the Mech's name.
fn mission_recovery(
    client: &crate::Client,
    flight: &Flight,
) -> Vec<mercs_campaign::salvage::Recovery> {
    let runtime = &client.runtime;
    let mut records = Vec::new();
    let mut seed = runtime.tick as u32;
    let mut record = |key: String,
                      label: String,
                      mech: &mercs_sim::mech::MechState,
                      company: Option<mercs_campaign::career::Identity>| {
        let sections = recovery_sections(mech);
        let rolls = std::array::from_fn(|_| {
            seed = seed.wrapping_mul(214013).wrapping_add(2531011);
            ((seed >> 16) & 0x7fff) as u16
        });
        mercs_campaign::salvage::Recovery {
            chassis: format!("{}00", key),
            label,
            sections,
            rolls,
            gift: false,
            company,
            name: None,
        }
    };
    if runtime.pilots[0].mech.destroyed && flight.career_flies {
        records.push(record(
            flight.launch.player.mech.chassis_key.clone(),
            flight.launch.player.mech.config.display_name.clone(),
            &runtime.pilots[0].mech,
            flight.launch.player.mech.identity,
        ));
    }
    for actor in &runtime.ai {
        if !actor.mech.destroyed || actor.mech.spec.actor_class != 1 {
            continue;
        }
        let own = actor.group == runtime.pilots[0].group;
        let (hostile, killed_by_player) = runtime
            .actor_handles
            .get(actor.actor_index)
            .copied()
            .flatten()
            .map(|handle| {
                let enemy = runtime
                    .world
                    .actors
                    .get(i32::from(handle.slot()))
                    .is_some_and(|o| {
                        o.allegiance == Some(mercs_sim::ai::ActorAllegiance::Opposing)
                    });
                (
                    enemy,
                    runtime.killer_of(handle) == Some(Some(runtime.player_shot_source())),
                )
            })
            .unwrap_or((false, false));
        // A Mech a player may own, by its configuration (ADR 0308): the
        // Elementals' armour flies a chassis the table names (`bodyarmr`),
        // and mcc4's "Crippled Atlas" and "Damaged Orion" a tank's
        // configuration on a Mech's chassis.
        let configuration = client
            .actor_configurations
            .get(actor.actor_index)
            .map_or("", String::as_str);
        if !mercs_campaign::salvage::candidate_allowed(
            actor.mech.destroyed,
            actor.mech.spec.actor_class == 1,
            configuration,
            own,
            hostile,
            killed_by_player,
        ) {
            continue;
        }
        let Some(chassis) = client.actor_chassis.get(actor.actor_index) else {
            continue;
        };
        let Some(row) = mercs_campaign::catalog::CHASSIS.iter().find(|row| {
            row.stem
                .chars()
                .take(8)
                .collect::<String>()
                .eq_ignore_ascii_case(chassis)
        }) else {
            continue;
        };
        let label = client
            .actor_labels
            .get(actor.actor_index)
            .cloned()
            .unwrap_or_else(|| chassis.clone());
        // A lance mate's seat, as the return reports its damage.
        let company = usize::try_from(actor.formation_slot)
            .ok()
            .filter(|&slot| own && flight.career_flies && slot > 0)
            .and_then(|slot| flight.launch.lance.get(slot - 1))
            .and_then(|seat| seat.mech.identity);
        records.push(record(row.key.into(), label, &actor.mech, company));
    }
    records
}

/// **The hired aerotech pilot whose fighter was destroyed** (`RULE` 149): the
/// one the launch carried, where he flew. He is at the leader's formation
/// slot and is never one of the lance.
fn aerotech_lost(
    runtime: &mercs_sim::mission_runtime::MissionRuntime,
    flight: &Flight,
) -> Option<mercs_campaign::career::Identity> {
    let pilot = flight.launch.aerotech.as_ref()?.person?;
    let shot_down = runtime.ai.iter().any(|actor| {
        actor.group == runtime.pilots[0].group
            && actor.formation_slot == mercs_campaign::hired_aerotech::FORMATION_SLOT
            && actor.mech.destroyed
    });
    (flight.career_flies && shot_down).then_some(pilot)
}

/// The result of a flight, for the shell: the block from the player's
/// star, the handoff, and every launched Mech's sections.
fn pilot_reports(
    runtime: &mercs_sim::mission_runtime::MissionRuntime,
    launch: &Launch,
    career_flies: bool,
) -> Vec<mercs_shell::shell::PilotReport> {
    use mercs_shell::shell::PilotReport;
    let mut reports = Vec::new();
    if let Some(identity) = launch.player.person {
        reports.push(PilotReport {
            identity,
            kills: Some(runtime.confirmed_kills()),
            ejected: Some(runtime.player_ejected()),
        });
    }
    // In a scene with its own player roster the player group's slots after
    // the anchor are the scene's allies, not the lance (`career_lance_reaches`).
    let lance = if career_flies {
        launch.lance.as_slice()
    } else {
        &[]
    };
    for (index, slot) in lance.iter().enumerate() {
        let Some(identity) = slot.person else {
            continue;
        };
        let actor = runtime.ai.iter().find(|a| {
            a.group == runtime.pilots[0].group
                && usize::try_from(a.formation_slot).ok() == Some(index + 1)
        });
        let source =
            actor.and_then(|a| runtime.actor_handles.get(a.actor_index).copied().flatten());
        let kills = source.map(|source| {
            let mut victims = std::collections::BTreeSet::new();
            for victim in &runtime.ai {
                if victim.mech.spec.actor_class != 1 || !victim.mech.destroyed {
                    continue;
                }
                let Some(handle) = runtime
                    .actor_handles
                    .get(victim.actor_index)
                    .copied()
                    .flatten()
                else {
                    continue;
                };
                if runtime.killer_of(handle) == Some(Some(u32::from(source.0)))
                    && runtime
                        .world
                        .actors
                        .get(i32::from(handle.slot()))
                        .is_some_and(|o| {
                            o.allegiance == Some(mercs_sim::ai::ActorAllegiance::Opposing)
                        })
                {
                    victims.insert(handle.0);
                }
            }
            u32::try_from(victims.len()).unwrap_or(u32::MAX)
        });
        reports.push(PilotReport {
            identity,
            kills,
            ejected: actor.map(|a| a.mech.power.state == mercs_sim::movement::power::EJECTED),
        });
    }
    reports
}

fn mission_return(app: &App, flight: &Flight, closure: &[(String, Vec<u8>)]) -> MissionReturn {
    let result = mission_result(&app.client.runtime, flight.abandoned, closure);
    returned_from(&app.client, flight, result, app.restart.launched_under())
}

/// **What a flight hands the shell, read from the client's state**: every
/// launched Mech's configuration and sections, the salvage records, the
/// pilots' reports and the handoff, around the result block. The part of
/// [`mission_return`] that needs no window, so the scripted career
/// (`career_tests`) turns a runtime into a return with this same code.
fn returned_from(
    client: &crate::Client,
    flight: &Flight,
    result: MissionResult,
    launched_under: mercs_campaign::ruleset::Ruleset,
) -> MissionReturn {
    let runtime = &client.runtime;
    let sections_of = |state: &mercs_sim::mech::MechState| -> [SectionReport; 8] {
        let mut out = [SectionReport::default(); 8];
        for (report, section) in out.iter_mut().zip(&state.sections) {
            *report = SectionReport {
                front_armor: section.front_armor.round() as i32,
                rear_armor: section.rear_armor.round() as i32,
                internal: section.internal.round() as i32,
            };
        }
        out
    };
    let mut damage = Vec::new();
    // In a scene with its own player roster no career Mech flew: the player
    // was in the scene's Mech, and the player group's other slots are the
    // scene's allies (`career_lance_reaches`). Nothing of the career's is
    // damaged, as nothing of it reached the original's simulation.
    let player_mech = flight
        .launch
        .player
        .mech
        .identity
        .filter(|_| flight.career_flies);
    if let Some(identity) = player_mech {
        damage.push(MechDamage {
            configuration: Some(mercs_campaign::combat::returned_mech(
                &flight.launch.player.mech,
                &runtime.pilots[0].mech,
            )),
            identity,
            sections: sections_of(&runtime.pilots[0].mech),
            grouping: flown_grouping(runtime, flight),
        });
    }
    for actor in runtime
        .ai
        .iter()
        .filter(|a| flight.career_flies && a.group == runtime.pilots[0].group)
    {
        let slot = usize::try_from(actor.formation_slot).unwrap_or(0);
        if slot == 0 {
            continue;
        }
        if let Some(identity) = flight
            .launch
            .lance
            .get(slot - 1)
            .and_then(|l| l.mech.identity)
        {
            damage.push(MechDamage {
                configuration: Some(mercs_campaign::combat::returned_mech(
                    &flight.launch.lance[slot - 1].mech,
                    &actor.mech,
                )),
                identity,
                sections: sections_of(&actor.mech),
                // An AI pilot sets no group.
                grouping: None,
            });
        }
    }
    // **The handoff's kills are every enemy destroyed, by anyone**: the
    // simulation's `+0x1E` (enemy Mechs) and `+0x4A` (enemy actors of every
    // other class), from the death handler's tally that is not behind the
    // attacker gate. Until 2026-09-23 this wrote the player's own kills
    // alone, so a lance's kills paid no bonus and the debrief counted one of
    // three. See `MissionRuntime::handoff_kills`.
    //
    // The fields are sixteen bits and the counters thirty-two; a mission
    // with more than 65,535 kills in it saturates rather than wraps, which
    // is a number no scene can reach.
    let (mechs, others) = runtime.handoff_kills();
    let mechs = u16::try_from(mechs).unwrap_or(u16::MAX);
    let others = u16::try_from(others).unwrap_or(u16::MAX);
    MissionReturn {
        // **The launch's ruleset, through any restart as the other preset**
        // (X1): what pay and score would follow if they read a preset.
        aerotech_lost: aerotech_lost(runtime, flight),
        launched_under,
        pilots: pilot_reports(runtime, &flight.launch, flight.career_flies),
        recovery: mission_recovery(client, flight),
        result,
        handoff: CareerHandoff {
            // MW2CAR +0x1D describes the pilot, independently of objectives.
            // Ejection wins over the destroyed Mech it leaves behind.
            status: if runtime.player_ejected() {
                mercs_shell::shell::PILOT_EJECTED
            } else if runtime.pilots[0].mech.destroyed {
                mercs_shell::shell::PILOT_DEAD
            } else {
                mercs_shell::shell::PILOT_ALIVE
            },
            kills_first: mechs,
            kills_second: others,
        },
        damage,
    }
}

/// Every screen as a picture through the software path, written as
/// `shell-<screen>.png` under `MERCS_RENDER_OUT`: the campaign plan's
/// section 2.4, point 3, so a screen can be judged beside its artboard
/// without a flight. A career is founded on the archive and driven
/// through the screens with a synthetic mission result.
fn prepare_store_review(shell: &mut Shell, archive: &Archive) {
    use mercs_campaign::career::{Item, ItemClass};
    use mercs_campaign::progression::{self, ResourceSource};
    shell.new_career();
    shell.form.unit_name = "P3 REVIEW FIXTURE".into();
    shell.form.player_name = "Kell".into();
    shell.found_company(archive);
    shell.finish_cinematic();
    let symbols = mercs_formats::prj_directory::parse_group(archive.bytes(), "BWD")
        .unwrap()
        .symbols;
    let (name, definition) = symbols
        .iter()
        .find_map(|symbol| {
            let d = archive.definition(&symbol.name)?;
            [3, 4, 7, 8]
                .iter()
                .all(|a| d.equipment_for_sale.iter().any(|i| i.refit_action == *a))
                .then_some((symbol.name.clone(), d))
        })
        .expect("authored refit-kit market");
    shell.contract = Some(
        progression::contract_from_definition(&name, &definition, archive)
            .unwrap()
            .0,
    );
    let c = shell.career.as_mut().unwrap();
    c.balance = 20_000_000;
    let m = &mut c.hangar[0];
    let reference = m.config.clone();
    m.repair_levels = Some(mercs_campaign::lab::repair_levels(&reference));
    m.config.pieces[4].armor = 0;
    m.config.pieces[4].internal = 0;
    let plan = mercs_campaign::lab::repair_plan(c, &c.hangar[0], &reference, [true; 8]);
    for n in plan.needs.iter().filter(|n| n.missing) {
        c.inventory.push(Item {
            class: n.class,
            catalog_index: n.catalog_index,
            value: 20_000,
            installed: None,
            damaged: false,
        });
    }
    for damaged in [false, false, true] {
        c.inventory.push(Item {
            class: ItemClass::Weapon,
            catalog_index: 56,
            value: 40_000,
            installed: None,
            damaged,
        });
    }
    println!(
        "P3 controlled review fixture: authored market {name}, 20,000,000 funds, damaged left arm and replacement inventory"
    );
}

#[test]
#[ignore = "requires local media and an isolated About capture directory"]
fn capture_about_screens() {
    assert!(std::env::var_os("MERCS_REVIEW_ABOUT").is_some());
    let out = std::path::PathBuf::from(std::env::var_os("MERCS_RENDER_OUT").unwrap());
    let bytes = std::fs::read(std::env::var_os("MERCS_PRJ").unwrap()).unwrap();
    selftest_screens(&bytes);
    for screen in [
        "options-about",
        "gpl",
        "original-team",
        "first-notice",
        "last-notice",
    ] {
        assert!(out.join(format!("shell-{screen}.png")).is_file());
    }
}

pub fn selftest_screens(bytes: &[u8]) {
    use mercs_campaign::progression::ResourceSource;
    let Ok(directory) = std::env::var("MERCS_RENDER_OUT") else {
        println!("selftest-shell: set MERCS_RENDER_OUT to a directory for the pictures");
        return;
    };
    let archive = match Archive::open(bytes.to_vec()) {
        Ok(archive) => archive,
        Err(error) => {
            println!("selftest-shell: {error}");
            return;
        }
    };
    let random_seed = std::env::var("MERCS_SELFTEST_RANDOM")
        .ok()
        .and_then(|s| s.parse::<u32>().ok());
    // `MERCS_SELFTEST_DEBRIEF`: the debrief's own texts alone (B16).
    let debriefs = std::env::var_os("MERCS_SELFTEST_DEBRIEF").is_some();
    let archive = if random_seed.is_some() || debriefs {
        bind_random_catalog(archive, &std::env::var("MERCS_PRJ").expect("MERCS_PRJ"))
    } else {
        archive
    };
    // `MERCS_SELFTEST_COOP`: the co-op pages alone.
    if std::env::var_os("MERCS_SELFTEST_COOP").is_some() {
        return selftest_coop_page(bytes);
    }
    // `MERCS_SELFTEST_CREDITS=skip|whole`: the credits in a window alone.
    if let Ok(how) = std::env::var("MERCS_SELFTEST_CREDITS") {
        return selftest_credits(bytes.to_vec(), how.trim() == "whole");
    }
    let root = std::env::temp_dir().join(format!("mercs-shell-selftest-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let mut shell = Shell::new(SaveStore::new(root.clone()));
    let mut host = ui::UiHost::new();
    host.set_reference_height(theme::frame::HEIGHT);
    host.fit_touch_frame();
    let size = (frame_width(), frame_height());
    let _ = std::fs::create_dir_all(&directory);
    let mut notice: Option<String> = None;
    // **The hall under every screen**, so a picture from here shows what a
    // player sees rather than the screen on a black field. Built once for the
    // whole run, with the career this self-test founds.
    let hall = crate::hangar::build(bytes, &[]).unwrap_or_else(crate::hangar::Hangar::empty);
    // The on-screen keyboard, drawn over a shot when set, and the pad's
    // focus ring.
    let keyboard = std::cell::Cell::new(None::<crate::osk::Keyboard>);
    // **The touch keyboard** (board 5), on the touch frame: opened on the
    // field of this label, drawn in this state.
    let touch_frame = host.fits_touch();
    let touch_open = std::cell::Cell::new(None::<&'static str>);
    let touch_keys = std::cell::Cell::new(None::<crate::osk::Keyboard>);
    let ring = std::cell::Cell::new(false);
    let press = std::cell::Cell::new(None::<egui::Key>);
    // The touch pages' pad focus, held on one target for a shot.
    let focus = std::cell::Cell::new(None::<egui::Id>);
    // The touch salvage page on its fixture, in a mode, in place of the
    // shell's screen (the self-test's career has no salvage).
    let salvage_review = std::cell::Cell::new(None::<(bool, bool)>);
    // A touch page's mode for a shot: its context key and value.
    let touch_mode = std::cell::Cell::new(None::<(&'static str, usize)>);
    // A second one, for a page with two keys to set.
    let touch_also = std::cell::Cell::new(None::<(&'static str, usize)>);
    // A touch page's switch for a shot: its context key and value.
    let touch_flag = std::cell::Cell::new(None::<(&'static str, bool)>);
    // A folder the insignia page's browser opens on, as its BROWSE would.
    let browse = std::cell::Cell::new(None::<std::path::PathBuf>);
    // The touch Hangar's RENAME editor open on this Mech for a shot.
    let renaming = std::cell::Cell::new(None::<mercs_campaign::career::Identity>);
    // Text writing itself in, held at a share of its length for a shot.
    let held = std::cell::Cell::new(None::<f32>);
    // The debrief's figures counting, held at a moment for a shot.
    let counted = std::cell::Cell::new(None::<f64>);
    let mut shoot = |name: &str, shell: &mut Shell| {
        let mut effect = None;
        let mut paint = None;
        // The first pass of a new screen lays out invisibly and asks for a
        // second, as the spike found.
        // The lab's independently positioned areas need a further sizing pass
        // after their font metrics resolve. Record the settled screen.
        if let Some(key) = press.take() {
            host.push_key(key);
        }
        for _ in 0..if name.starts_with("mechlab") || name.starts_with("lab") {
            4
        } else {
            2
        } {
            let (painted, _) = host.run(size, |context| {
                if let Some(folder) = browse.take() {
                    context.data_mut(|d| d.insert_temp(egui::Id::new("crest-browse"), folder));
                }
                if let Some(id) = focus.get() {
                    context.memory_mut(|m| m.request_focus(id));
                }
                for (key, value) in [touch_mode.get(), touch_also.get()].into_iter().flatten() {
                    context.data_mut(|d| d.insert_temp(egui::Id::new(key), value));
                }
                if let Some((key, value)) = touch_flag.get() {
                    context.data_mut(|d| d.insert_temp(egui::Id::new(key), value));
                }
                if let Some(identity) = renaming.get() {
                    context.data_mut(|d| {
                        d.insert_temp(egui::Id::new(screens::TOUCH_RENAMING), identity);
                    });
                }
                // The title's animations at their ends, so the picture is the
                // settled screen.
                context.data_mut(|d| d.insert_temp(egui::Id::new(screens::TITLE_STILL), true));
                context.data_mut(|d| match held.get() {
                    Some(share) => d.insert_temp(egui::Id::new(crate::write_in::HELD), share),
                    None => d.remove::<f32>(egui::Id::new(crate::write_in::HELD)),
                });
                context.data_mut(|d| match counted.get() {
                    Some(seconds) => d.insert_temp(egui::Id::new(crate::count_up::HELD), seconds),
                    None => d.remove::<f64>(egui::Id::new(crate::count_up::HELD)),
                });
                match salvage_review.get() {
                    Some((wrecks, leave)) => screens::touch_salvage_review(context, wrecks, leave),
                    None => screens::draw(context, shell, &archive, &mut notice, &mut effect),
                }
                crate::resident_world::textures::traced::draw_progress(context);
                if ring.get() {
                    ui::draw_focus_ring(context);
                }
                if let Some(keyboard) = keyboard.get() {
                    keyboard.draw(context, egui::Rect::ZERO);
                }
                if let Some(label) = touch_open.take() {
                    crate::osk::open_labelled(context, label);
                }
                match touch_keys.get() {
                    Some(mut keys) => {
                        let _ = keys.show_touch(context, ring.get());
                    }
                    None => crate::osk::close(context),
                }
            });
            paint = Some(painted);
        }
        let mut frame = Framebuffer::new(size.0, size.1);
        for texel in &mut frame.colour {
            *texel = palette::FIELD_BLACK.array();
        }
        crate::hangar::compose(&hall, &mut frame, 0.35);
        if let Some(paint) = paint {
            paint.paint(&mut frame);
        }
        let path = std::path::Path::new(&directory).join(format!("shell-{name}.png"));
        let png = mercs_render::png::encode_rgba(frame.width, frame.height, &frame.colour);
        match std::fs::write(&path, png) {
            Ok(()) => println!("selftest-shell: wrote {}", path.display()),
            Err(error) => println!(
                "selftest-shell: could not write {}: {error}",
                path.display()
            ),
        }
    };
    if std::env::var_os("MERCS_REVIEW_DESIGNS").is_some() {
        let bound = bind_random_catalog(
            Archive::open(bytes.to_vec()).unwrap(),
            &std::env::var("MERCS_PRJ").unwrap_or_default(),
        );
        shell.open_instant_action_setup(&bound, 32202);
        shoot("roster", &mut shell);
        // Item 31's states, each from the roster: the selector (as it
        // opens, searched, filtered, with nothing found, and on the touch
        // frame under its keyboard), the working copy and its dialogs.
        for screen in [
            "picker",
            "picker-open",
            "picker-filters",
            "picker-filters-open",
            "picker-compare",
            "picker-none",
            "picker-keyboard",
            "lab",
            "lab-refused",
            "lab-discard",
            "lab-save",
            "lab-replace",
            "lab-import",
            "lab-paint",
            "applied",
            "applied-paint-a",
            "applied-paint-b",
        ] {
            let keyboard = screen == "picker-keyboard";
            if (keyboard || screen == "picker-filters-open") && !touch_frame {
                continue;
            }
            screens::design_bay::review(shell.instant_action.as_ref().unwrap(), &bound, screen);
            // A working copy's lab is the campaign's, swapped in as the
            // client's loop swaps it, then put in the still's state.
            if screens::design_bay::swap_lab(&mut shell, &bound) {
                screens::design_bay::review_lab(&mut shell, &bound, screen);
            }
            if keyboard {
                // A pass first, so the search field has offered itself.
                shoot(screen, &mut shell);
                touch_open.set(Some("Find Mech"));
                touch_keys.set(Some(crate::osk::Keyboard::default()));
            }
            // The touch lab's PAINT step (ADR 0287).
            if screen == "lab-paint" && touch_frame {
                touch_mode.set(Some((screens::TOUCH_LAB_STEP, 5)));
            }
            shoot(screen, &mut shell);
            // A painted design's remade preview is built off the frame
            // (`remade_soft`): shot again once it is ready.
            if screen.starts_with("applied-paint") {
                std::thread::sleep(std::time::Duration::from_millis(1_500));
                shoot(screen, &mut shell);
            }
            if screen == "lab-paint" && touch_frame {
                touch_mode.set(Some((screens::TOUCH_LAB_STEP, 0)));
            }
            // The working copy's other steps on the touch frame, as the
            // career's are shot below (`touch-lab-*`).
            if screen == "lab" && touch_frame {
                for (step, name) in [
                    (1, "lab-stock"),
                    (2, "lab-armour"),
                    (3, "lab-engine"),
                    (4, "lab-groups"),
                ] {
                    touch_mode.set(Some((screens::TOUCH_LAB_STEP, step)));
                    shoot(name, &mut shell);
                }
                touch_mode.set(Some((screens::TOUCH_LAB_STEP, 0)));
            }
            touch_keys.set(None);
            screens::design_bay::review_leave(&mut shell);
        }
        // A saved design reached by the page's next button, from the Timber
        // Wolf's last variant; painted, so shot again once its remade
        // preview is ready.
        if let Some(page) = &mut shell.instant_action
            && screens::ia_page::review_saved_next(page, &bound)
        {
            shoot("saved-next", &mut shell);
            std::thread::sleep(std::time::Duration::from_millis(1_500));
            shoot("saved-next", &mut shell);
        }
        screens::design_bay::forget(0);
        // An enemy point's selector, which also lists RANDOM and EMPTY.
        if let Some(page) = &mut shell.instant_action {
            page.select(4);
        }
        screens::design_bay::review(
            shell.instant_action.as_ref().unwrap(),
            &bound,
            "picker-open",
        );
        shoot("picker-enemy", &mut shell);
        screens::design_bay::review_close();
        shell.close_instant_action();
        crate::net_shell::with(|p| {
            p.open = true;
            p.mechs = vec![crate::net_shell::Offered {
                configuration: "tbr00std".into(),
                label: "Timber Wolf (75t, tbr00std)".into(),
            }];
            p.name = "Pilot".into();
            p.address = "127.0.0.1".into();
        });
        shoot("preferred-seat", &mut shell);
        crate::net_shell::with(|p| p.close());
        return;
    }
    if std::env::var_os("MERCS_REVIEW_EDITION").is_some() {
        let path = PathBuf::from(std::env::var_os("MERCS_PRJ").unwrap());
        let dll = std::fs::read(path.with_file_name("MW2SHELL.DLL")).unwrap();
        println!(
            "random catalogue: {:?}",
            mercs_campaign::random_contract::Catalog::from_shell(&dll).map(|_| ())
        );
        for mode in [Mode::Mercenary, Mode::MercenaryCommander] {
            let store = PathBuf::from(&directory).join(format!("{mode:?}"));
            let mut s = Shell::new(SaveStore::new(store.clone()));
            s.new_career();
            s.form.mode = mode;
            s.form.unit_name = "Review".into();
            s.form.player_name = "Pilot".into();
            let found = s.found_company(&archive);
            assert!(matches!(found, Effect::Saved(_)), "{found:?}");
            s.finish_cinematic();
            s.select_tab(mercs_shell::Tab::MercNet);
            assert_eq!(s.screen, mercs_shell::Screen::MercNet);
            let d = &s.career.as_ref().unwrap().records.dispatches[0];
            println!(
                "{mode:?} opened {} read={} characters={}",
                d.definition,
                d.read,
                d.news.len()
            );
            shoot(&format!("dispatch-{mode:?}"), &mut s);
            let mut restored = Shell::new(SaveStore::new(store));
            restored.open_saves();
            assert!(matches!(restored.load_selected(), Effect::Loaded(_)));
            restored.select_tab(mercs_shell::Tab::MercNet);
            let r = &restored.career.as_ref().unwrap().records;
            assert!(
                r.from_founding
                    && r.founding.as_ref().unwrap().definition == r.dispatches[0].definition
            );
            println!("reloaded {mode:?} {}", r.dispatches[0].definition);
        }
        return;
    }
    if std::env::var_os("MERCS_REVIEW_ABOUT").is_some() {
        shell.open_options();
        screens::show_tab(screens::Tab::About);
        shoot("options-about", &mut shell);
        use mercs_shell::about::{LICENSES, License};
        use screens::AboutDetail::{Notice, Team};
        for (detail, name) in [
            (Notice(License::Engine), "gpl"),
            (Team, "original-team"),
            (Notice(License::ThirdParty(0)), "first-notice"),
            (
                Notice(License::ThirdParty(LICENSES.len() - 1)),
                "last-notice",
            ),
        ] {
            screens::open_detail(detail);
            shoot(name, &mut shell);
            assert!(screens::close_detail());
        }
        return;
    }
    shoot("title", &mut shell);
    // **The traced textures' bar over the title** (P7): the shell's start
    // builds them from the player's archive; the picture holds the bar at a
    // point a build passes through.
    {
        use crate::resident_world::textures::traced;
        let live = traced::progress();
        traced::publish(&traced::Progress {
            done: 37,
            total: 156,
            current: "DOOR1 (bet1scn1)".to_owned(),
            running: true,
            ..traced::Progress::default()
        });
        shoot("title-traced-textures", &mut shell);
        match live {
            Some(live) => traced::publish(&live),
            None => traced::clear(),
        }
    }
    // The pad's first step focuses the first control, and the ring shows it.
    ring.set(true);
    press.set(Some(egui::Key::Tab));
    shoot("title-focused", &mut shell);
    press.set(Some(egui::Key::ArrowDown));
    shoot("title-focused-glass", &mut shell);
    ring.set(false);
    // The menu's pages, beside the column (`menu_pages`). The focus the pad
    // left on the column goes into each page as it arrives, as a pad's would.
    shell.open_options();
    shoot("title-options", &mut shell);
    screens::show_tab(screens::Tab::Graphics);
    shoot("title-options-graphics", &mut shell);
    screens::show_tab(screens::Tab::Sound);
    shoot("title-options-sound", &mut shell);
    screens::reset_tab();
    // **Each of the Graphics tab's own tabs whole** (F3b; the tabs of
    // 2026-11-11): its rows and the strip under them alone on the field,
    // as the row's test draws them, one still a tab
    // (`shell-options-graphics-display.png` and so on).
    for tab in crate::settings_rows::PageTab::ALL {
        screens::show_graphics_tab(tab);
        let mut alone = ui::UiHost::new();
        alone.set_reference_height(theme::frame::HEIGHT);
        let mut paint = None;
        for _ in 0..2 {
            let (painted, _) = alone.run(size, |context| {
                egui::CentralPanel::default()
                    .frame(egui::Frame::NONE.inner_margin(24.0))
                    .show(context, screens::graphics_page);
            });
            paint = Some(painted);
        }
        let mut frame = Framebuffer::new(size.0, size.1);
        for texel in &mut frame.colour {
            *texel = palette::FIELD_BLACK.array();
        }
        if let Some(paint) = paint {
            paint.paint(&mut frame);
        }
        let path = std::path::Path::new(&directory).join(format!(
            "shell-options-graphics-{}.png",
            tab.name().to_lowercase()
        ));
        let png = mercs_render::png::encode_rgba(frame.width, frame.height, &frame.colour);
        match std::fs::write(&path, png) {
            Ok(()) => println!("selftest-shell: wrote {}", path.display()),
            Err(error) => println!(
                "selftest-shell: could not write {}: {error}",
                path.display()
            ),
        }
    }
    // **The first-run setup's window** (ADR 0194), as it opens with no
    // game found and after a check of this run's own install, alone on the
    // field at its own size: `shell-install-setup.png` and
    // `shell-install-setup-checked.png`.
    for (name, checked) in [("setup", false), ("setup-checked", true)] {
        let looked = crate::install::candidates_from(
            Some(std::path::Path::new(r"C:\OpenMercs\mercs-client.exe")),
            &[std::path::PathBuf::from(r"C:\")],
        );
        let mut setup = crate::install_window::Setup::new(None, looked);
        if checked {
            let archive = crate::install::start_archive();
            setup.dropped(archive.parent().unwrap_or(std::path::Path::new(".")));
        }
        let window = (980, 820);
        let mut alone = ui::UiHost::new();
        alone.set_reference_height(820.0);
        let mut paint = None;
        for _ in 0..2 {
            let (painted, _) = alone.run(window, |context| {
                draw_install_window(context, &mut setup);
            });
            paint = Some(painted);
        }
        let mut frame = Framebuffer::new(window.0, window.1);
        for texel in &mut frame.colour {
            *texel = palette::FIELD_BLACK.array();
        }
        if let Some(paint) = paint {
            paint.paint(&mut frame);
        }
        let path = std::path::Path::new(&directory).join(format!("shell-install-{name}.png"));
        let png = mercs_render::png::encode_rgba(frame.width, frame.height, &frame.colour);
        match std::fs::write(&path, png) {
            Ok(()) => println!("selftest-shell: wrote {}", path.display()),
            Err(error) => println!(
                "selftest-shell: could not write {}: {error}",
                path.display()
            ),
        }
    }
    // Its Controls page takes the pane to the screen's edge.
    crate::controls_page::with(|page| {
        page.open();
        page.shown = Some(crate::pad::PadKind::Xbox);
    });
    shoot("title-options-controls", &mut shell);
    crate::controls_page::with(|page| {
        page.close();
        page.shown = None;
    });
    shell.back();
    shell.open_saves();
    shoot("title-load", &mut shell);
    shell.back();
    shell.new_career();
    shell.form.unit_name = "Grey Wolves".into();
    shell.form.player_name = "Kell".into();
    shoot("new-career", &mut shell);
    let mut typing = crate::osk::Keyboard::default();
    for step in [
        crate::pad_bindings::MenuNav::Up,
        crate::pad_bindings::MenuNav::Accept,
        crate::pad_bindings::MenuNav::Up,
        crate::pad_bindings::MenuNav::Up,
        crate::pad_bindings::MenuNav::Right,
        crate::pad_bindings::MenuNav::Right,
    ] {
        typing.step(step);
    }
    keyboard.set(Some(typing));
    shoot("new-career-keyboard", &mut shell);
    keyboard.set(None);
    if touch_frame {
        use crate::osk::{Layer, Shift};
        // The game's keyboard over each field kind (`shell-kb-*.png`).
        let mut keys = crate::osk::Keyboard::default();
        keys.set_board(true);
        for (name, label, layer, shift, pad) in [
            (
                "kb-company-letters",
                "Company name",
                Layer::Letters,
                Shift::Off,
                false,
            ),
            (
                "kb-company-shift",
                "Company name",
                Layer::Letters,
                Shift::Once,
                false,
            ),
            (
                "kb-commander-caps",
                "Commander",
                Layer::Letters,
                Shift::Caps,
                false,
            ),
            (
                "kb-commander-symbols",
                "Commander",
                Layer::Symbols,
                Shift::Off,
                false,
            ),
            (
                "kb-company-pad",
                "Company name",
                Layer::Letters,
                Shift::Off,
                true,
            ),
        ] {
            keys.set_state(layer, shift, false);
            ring.set(pad);
            touch_open.set(Some(label));
            touch_keys.set(Some(keys));
            shoot(name, &mut shell);
        }
        ring.set(false);
        touch_keys.set(None);
        // The multiplayer page's address (the ADDRESS variant's `:`) and
        // its password (masked, on the symbols), discovery on a loopback
        // nobody answers, the player's file left alone.
        shell.back();
        crate::net_shell::NO_FILE.store(true, std::sync::atomic::Ordering::Relaxed);
        let nobody = std::net::UdpSocket::bind("127.0.0.1:0").ok();
        let quiet = mercs_net::discovery::BrowserOptions {
            targets: nobody.iter().filter_map(|s| s.local_addr().ok()).collect(),
            ..mercs_net::discovery::BrowserOptions::default()
        };
        crate::net_shell::with(|page| {
            page.open_at(bytes, quiet);
            page.address = "203.0.113.7:".into();
            page.password = "hpg#relay".into();
        });
        for (name, label, layer) in [
            ("kb-address", "Direct connect", Layer::Letters),
            ("kb-password", "Password", Layer::Symbols),
        ] {
            keys.set_state(layer, Shift::Off, false);
            touch_open.set(Some(label));
            touch_keys.set(Some(keys));
            shoot(name, &mut shell);
        }
        touch_keys.set(None);
        crate::net_shell::with(crate::net_shell::Page::close);
        shell.new_career();
        shell.form.player_name = "Kell".into();
        // The form refused without a name: the notice between the
        // buttons (it stays for this run's later pictures).
        shell.form.unit_name = String::new();
        let _ = shell.found_company(&archive);
        shoot("new-career-notice", &mut shell);
        shell.form.unit_name = "Grey Wolves".into();
    }
    shell.found_company(&archive);
    shell.finish_cinematic();
    if debriefs {
        review_debriefs(&mut shell, &archive, &counted, &mut shoot);
        println!("selftest-shell: debriefs ok");
        return;
    }
    if std::env::var_os("MERCS_SELFTEST_TERMS").is_some() {
        review_terms(&mut shell, &archive, &touch_flag, &held, &mut shoot);
        println!("selftest-shell: terms ok");
        return;
    }
    // `MERCS_SELFTEST_AEROTECH_PAGES`: the pages that say whether a hired
    // aerotech flies (`RULE` 149), and nothing else.
    if std::env::var_os("MERCS_SELFTEST_AEROTECH_PAGES").is_some() {
        review_aerotech(&mut shell, &archive, &mut shoot);
        println!("selftest-shell: aerotech ok");
        return;
    }
    // `MERCS_SELFTEST_LANCE_PAGES`: the pages that say how many lancemates a
    // mission takes (ADR 0330), and nothing else.
    if std::env::var_os("MERCS_SELFTEST_LANCE_PAGES").is_some() {
        review_lance_limit(&mut shell, &archive, &touch_flag, &mut shoot);
        println!("selftest-shell: lance ok");
        return;
    }
    if let Some(seed) = random_seed {
        let contract = shell.contract.as_mut().unwrap();
        let index = contract.offers.iter().position(|o| o.random).unwrap();
        let offer = &mut contract.offers[index];
        let generated = mercs_campaign::random_contract::generate(
            &offer.definition,
            contract.campaign_year,
            seed,
            &archive,
        )
        .expect("random screen fixture");
        offer.faction.clone_from(&generated.faction);
        offer.generated = Some(generated);
        offer.launchable = true;
        offer.generation_error = None;
        shell.select_tab(mercs_shell::Tab::Contracts);
        shell.select_offer(index);
        shoot("random-contracts", &mut shell);
        review_briefing(&mut shell, &archive);
        shoot("random-briefing", &mut shell);
        println!("selftest-shell: random contracts ok");
        return;
    }
    shoot("bridge", &mut shell);
    // The saves from the title with a career open: the menu's page, saving
    // as well as loading, and back to the Bridge the title's way.
    shell.main_menu();
    shell.open_saves();
    shoot("title-save-load", &mut shell);
    shell.back();
    shell.back();
    // **Board 2's touch pages** (`shell_touch`): on the touch frame each
    // of these shots holds the pad's focus on one target, its ring drawn.
    let pad_on = |id: &str| {
        if touch_frame {
            focus.set(Some(egui::Id::new(id)));
            ring.set(true);
        }
    };
    let pad_off = || {
        focus.set(None);
        ring.set(false);
    };
    shell.screen = mercs_shell::Screen::StoryComplete;
    pad_on("touch-ask-safe");
    shoot("story-complete", &mut shell);
    shell.screen = mercs_shell::Screen::CancelContract;
    shoot("cancel-contract", &mut shell);
    pad_off();
    shell.select_tab(mercs_shell::Tab::MercNet);
    pad_on("touch-mark-all-read");
    shoot("mercnet", &mut shell);
    pad_off();
    shell.select_tab(mercs_shell::Tab::Contracts);
    pad_on("touch-accept");
    shoot("contracts", &mut shell);
    pad_off();
    let story = shell
        .contract
        .as_ref()
        .and_then(|c| c.offers.iter().position(|o| !o.random))
        .unwrap_or(0);
    shell.select_offer(story);
    if touch_frame {
        // `review_briefing`'s steps, with the departure and the takeoff
        // shot on the way.
        shell.accept_offer(&archive);
        if shell.screen == mercs_shell::Screen::Departure {
            pad_on("touch-depart");
            shoot("touch-depart", &mut shell);
            shell.depart(&archive);
            pad_on("touch-movie-skip");
            shoot("touch-takeoff", &mut shell);
            pad_off();
            shell.finish_takeoff();
            shell.accept_offer(&archive);
        }
        focus.set(Some(egui::Id::new(("touch-briefing-page", "ORDERS"))));
        ring.set(true);
    } else {
        review_briefing(&mut shell, &archive);
    }
    shoot("briefing", &mut shell);
    pad_off();
    // **A Mech the player named** (ADR 0290), in the deploying lance.
    let named = shell
        .career
        .as_ref()
        .and_then(|c| c.player())
        .and_then(|p| p.assigned_mech);
    if let Some(identity) = named {
        shell.rename_mech(identity, "Lucky Strike");
        if touch_frame {
            touch_flag.set(Some((screens::TOUCH_BRIEFING_LANCE, true)));
        }
        shoot("briefing-renamed", &mut shell);
        if touch_frame {
            touch_flag.set(Some((screens::TOUCH_BRIEFING_LANCE, false)));
        }
        shell.rename_mech(identity, "");
    }
    let launch = match shell.launch_from(&archive) {
        Effect::Launch(launch) => Some(launch),
        _ => None,
    };
    if let Some(launch) = launch {
        let identity = launch.player.mech.identity.unwrap_or(0);
        let mut sections = [SectionReport::default(); 8];
        for (section, piece) in sections.iter_mut().zip(&launch.player.mech.config.pieces) {
            *section = SectionReport {
                front_armor: piece.armor / 2,
                rear_armor: piece.rear_armor / 2,
                internal: piece.internal / 2,
            };
        }
        let result = MissionResult {
            tag: *b"MRES",
            outcome_code: mercs_sim::result::OUTCOME_SUCCESS,
            unknown_08: -1,
            unknown_0c: -1,
            objectives: vec![mercs_sim::result::ObjectiveResult {
                succeeded: true,
                kind: 1,
                unknown_08: -1,
                elapsed_seconds: 312,
                mandatory: true,
                description: "Destroy the depot at Kessler Ridge".into(),
            }],
        };
        shell.mission_returned(MissionReturn {
            aerotech_lost: None,
            launched_under: mercs_campaign::ruleset::Ruleset::ENHANCED,
            pilots: Vec::new(),
            recovery: Vec::new(),
            result,
            handoff: CareerHandoff {
                status: 1,
                kills_first: 1,
                kills_second: 0,
            },
            damage: vec![MechDamage {
                grouping: None,
                configuration: None,
                identity,
                sections,
            }],
        });
        pad_on("touch-continue");
        shoot("debrief", &mut shell);
        pad_off();
        shell.continue_from_debrief(&archive);
        if touch_frame {
            // Board 2's Salvage, both modes, and LEAVE MECH's page that
            // asks once, on the page's fixture.
            for (name, wrecks, leave, start) in [
                (
                    "touch-salvage",
                    false,
                    false,
                    egui::Id::new(("touch-salvage-part", 0usize, 1i32)),
                ),
                (
                    "touch-salvage-wrecks",
                    true,
                    false,
                    egui::Id::new(("touch-salvage-store", 0usize)),
                ),
                (
                    "touch-salvage-leave",
                    true,
                    true,
                    egui::Id::new("touch-ask-safe"),
                ),
            ] {
                salvage_review.set(Some((wrecks, leave)));
                focus.set(Some(start));
                ring.set(true);
                shoot(name, &mut shell);
            }
            salvage_review.set(None);
            pad_off();
        }
    }
    shell.select_tab(mercs_shell::Tab::Repair);
    shoot("repair", &mut shell);
    shell.queue_all_repairs();
    shoot("repair-queued", &mut shell);
    if touch_frame {
        // **Board 3's Repair** in PARTS, the queue still standing.
        touch_mode.set(Some((screens::TOUCH_REPAIR_PARTS, 1)));
        shoot("touch-repair-parts", &mut shell);
        touch_mode.set(Some((screens::TOUCH_REPAIR_PARTS, 0)));
    }
    shell.abandon_repairs();
    shell.select_tab(mercs_shell::Tab::Store);
    shoot("store", &mut shell);
    // Controlled P3 review fixture: actual authored market, explicitly funded
    // review career. This path is only the headless capture command.
    prepare_store_review(&mut shell, &archive);
    shell.select_tab(mercs_shell::Tab::Store);
    pad_on("touch-store-commit");
    shoot("store-review", &mut shell);
    pad_off();
    if touch_frame {
        // **Board 3's Store** in OWNED, its first owned line chosen, the
        // pad's ring on SELL ONE; then CONTRACT STOCK again.
        if let Some(line) = shell.store_view().owned.first() {
            shell.select_stock(false, line.key.clone());
        }
        touch_mode.set(Some((screens::TOUCH_STORE_OWNED, 1)));
        pad_on("touch-store-commit");
        shoot("touch-store-owned", &mut shell);
        pad_off();
        touch_mode.set(Some((screens::TOUCH_STORE_OWNED, 0)));
    }
    shell.filter_stock("endo".into(), mercs_shell::shell::StockFilter::Equipment);
    shoot("store-refit-kits", &mut shell);
    shell.filter_stock(String::new(), mercs_shell::shell::StockFilter::All);
    shell.select_tab(mercs_shell::Tab::Repair);
    shell.queue_all_repairs();
    shoot("repair-stock-review", &mut shell);
    shell.abandon_repairs();
    let review_store = SaveStore::new(std::path::Path::new(&directory).join("review-saves"));
    let file = mercs_campaign::save::SaveFile::new(
        shell.career.clone().unwrap(),
        shell.ruleset,
        shell.contract.clone(),
    );
    review_store
        .save("Store review", &file)
        .expect("write controlled review save");

    // The bay needs a contract open for its FOR SALE half; the walk above has
    // taken the next one through `continue_from_debrief`, so both lists have
    // something in them.
    shell.select_tab(mercs_shell::Tab::Hangar);
    // **Board 3's Hangar** on the touch frame: the pad's ring on a target,
    // and its detail's CONDITION and CREW.
    let hangar_tab = |name: &'static str| {
        if touch_frame {
            focus.set(Some(egui::Id::new(("touch-bay-detail", name))));
            ring.set(true);
        }
    };
    hangar_tab("STATS");
    shoot("hangar", &mut shell);
    pad_off();
    shell.select_mech(0);
    pad_on("touch-bay-mechlab");
    shoot("hangar-owned", &mut shell);
    pad_off();
    // **RENAME** (ADR 0290): the selected owned Mech named, its model beside
    // the name; on the touch frame RENAME's editor open on it as well.
    let named = shell
        .career
        .as_ref()
        .and_then(|c| c.hangar.first())
        .and_then(|m| m.identity);
    if let Some(identity) = named {
        shell.rename_mech(identity, "Lucky Strike");
        shoot("hangar-renamed", &mut shell);
        if touch_frame {
            renaming.set(Some(identity));
            shoot("touch-hangar-rename", &mut shell);
            renaming.set(None);
        }
        shell.rename_mech(identity, "");
    }
    if touch_frame {
        for (value, name) in [(1usize, "CONDITION"), (2, "CREW")] {
            touch_mode.set(Some((screens::TOUCH_HANGAR_DETAIL, value)));
            hangar_tab(name);
            shoot(&format!("touch-hangar-{}", name.to_lowercase()), &mut shell);
        }
        pad_off();
        touch_mode.set(Some((screens::TOUCH_HANGAR_DETAIL, 1)));
    }
    // A mixed condition fixture makes each paper-doll colour reviewable.
    if let Some(mech) = shell.career.as_mut().and_then(|c| c.hangar.first_mut()) {
        let original = mech.config.clone();
        if let Some(reference) = archive.mek(&mech.designation) {
            mech.config.pieces = reference.pieces;
        }
        if mech.config.pieces.len() >= 8 {
            mech.config.pieces[1].armor /= 2;
            mech.config.pieces[5].internal = 1;
            mech.config.pieces[4].armor = 0;
            mech.config.pieces[4].rear_armor = 0;
            mech.config.pieces[4].internal = 0;
            shoot("hangar-condition-mixed", &mut shell);
        }
        shell.career.as_mut().unwrap().hangar[0].config = original;
    }
    shell.select_for_sale(1);
    if touch_frame {
        touch_mode.set(Some((screens::TOUCH_HANGAR_DETAIL, 0)));
    }
    shoot("hangar-alternate", &mut shell);
    shell.select_tab(mercs_shell::Tab::MechLab);
    shoot("mechlab-choose", &mut shell);
    shell.choose_lab_mech(shell.selection.mech);
    shoot("mechlab", &mut shell);
    shell.select_lab_section(4);
    shoot("mechlab-left-arm", &mut shell);
    shell.select_lab_section(5);
    shoot("mechlab-right-arm", &mut shell);
    if touch_frame {
        // **Board 3's MechLab** in its steps: ADD EQUIPMENT into the right
        // arm (a row that cannot fit says why), ARMOUR with the pad's ring
        // on HEAD's front, ENGINE; then a weapon fitted, the slots showing
        // it and the bar its work.
        touch_mode.set(Some((screens::TOUCH_LAB_STEP, 1)));
        shoot("touch-lab-stock", &mut shell);
        touch_mode.set(Some((screens::TOUCH_LAB_STEP, 2)));
        focus.set(Some(egui::Id::new(("touch-lab-armour", 0usize, false))));
        ring.set(true);
        shoot("touch-lab-armour", &mut shell);
        pad_off();
        touch_mode.set(Some((screens::TOUCH_LAB_STEP, 3)));
        shoot("touch-lab-engine", &mut shell);
        touch_mode.set(Some((screens::TOUCH_LAB_STEP, 0)));
        let view = shell.mechlab_view(&archive);
        let fits = view.inventory.iter().find_map(|item| {
            item.section_refusals
                .iter()
                .position(Option::is_none)
                .map(|section| (item.index, section))
        });
        if let Some((item, section)) = fits {
            shell.select_lab_section(section);
            shell.lab_place(item, section);
            shoot("touch-lab-fitted", &mut shell);
            // ADD EQUIPMENT into that section, now full: each row says why.
            touch_mode.set(Some((screens::TOUCH_LAB_STEP, 1)));
            shoot("touch-lab-stock-refused", &mut shell);
            touch_mode.set(Some((screens::TOUCH_LAB_STEP, 0)));
        }
    }
    // **The weapon groups** (tester feedback item 23): the second weapon in
    // group 2 and group 1 in group fire, on the desktop's panel and on the
    // touch lab's GROUPS step. Last, so the stills above are as they were.
    if shell.mechlab_view(&archive).weapons.len() >= 2 {
        shell.lab_weapon_group(1, 1);
    }
    shell.lab_group_fire(0, true);
    if touch_frame {
        touch_mode.set(Some((screens::TOUCH_LAB_STEP, 4)));
        shoot("touch-lab-groups", &mut shell);
        touch_mode.set(Some((screens::TOUCH_LAB_STEP, 0)));
    } else {
        shoot("mechlab-weapon-groups", &mut shell);
    }
    shell.discard_mechlab();
    // **A design's switches** (ADR 0285, 0286): a working copy of the
    // career's first Mech, its Whole Mech panel (the touch lab's ENGINE
    // step) before and after the heat sinks, the armour and the structure
    // are switched; on the touch frame once more with the pad on the last
    // switch, the rows scrolled to it.
    if let Some(mech) = shell
        .career
        .as_ref()
        .and_then(|c| c.hangar.first())
        .cloned()
    {
        let mut design = Shell::design_lab(
            SaveStore::new(root.join("design-lab")),
            mech,
            mercs_server::design::catalogue(),
            "YOU",
            "Self-test",
        );
        if touch_frame {
            touch_mode.set(Some((screens::TOUCH_LAB_STEP, 3)));
        }
        shoot("mechlab-design-switches", &mut design);
        let view = design.mechlab_view(&archive);
        design.lab_heat_sinks(!view.double_heat_sinks);
        design.lab_ferro_fibrous(!view.ferro_fibrous);
        design.lab_endo_steel(!view.endo_steel);
        eprintln!(
            "selftest-shell: design switches {} edits, refusals {:?}",
            design.lab_edits().len(),
            design.notice
        );
        shoot("mechlab-design-switched", &mut design);
        if touch_frame {
            focus.set(Some(egui::Id::new(("touch-lab-engine", 5usize))));
            ring.set(true);
            shoot("mechlab-design-switched-pad", &mut design);
            pad_off();
            touch_mode.set(Some((screens::TOUCH_LAB_STEP, 0)));
        }
        // **Reserved slots make way** (tester feedback item 62): the
        // section with the most of them and no free slot, before and after
        // a weapon is fitted into it; then the XL engine.
        let view = design.mechlab_view(&archive);
        let full = view
            .sections
            .iter()
            .filter(|s| s.index != 0)
            .filter(|s| !s.criticals.iter().any(|c| c.active && c.code == 0))
            .max_by_key(|s| s.criticals.iter().filter(|c| c.reserved).count())
            .map(|s| s.index);
        if let Some(section) = full {
            design.select_lab_section(section);
            let view = design.mechlab_view(&archive);
            shoot("mechlab-design-reserved", &mut design);
            if let Some(item) = view.inventory.iter().find(|i| {
                i.section_refusals[section].is_none()
                    && i.category != mercs_shell::shell::LabCategory::Equipment
            }) {
                design.lab_place(item.index, section);
            }
            eprintln!(
                "selftest-shell: reserved slots in section {section}, fitted {:?}",
                design.notice
            );
            shoot("mechlab-design-reserved-fitted", &mut design);
        }
        if !design.mechlab_view(&archive).alternate_engine {
            design.lab_engine_type(true);
        }
        eprintln!(
            "selftest-shell: XL after both switches {}, {:?}",
            design.mechlab_view(&archive).alternate_engine,
            design.notice
        );
        shoot("mechlab-design-xl", &mut design);
        if touch_frame {
            touch_mode.set(Some((screens::TOUCH_LAB_STEP, 3)));
            shoot("mechlab-design-xl-engine", &mut design);
            touch_mode.set(Some((screens::TOUCH_LAB_STEP, 0)));
        }
    }
    // A later authored contract supplies the advanced kits. Capture the store
    // action and modal through the same shell methods a player uses; restore
    // this self-test's career before continuing the other screen captures.
    let saved_career = shell.career.clone();
    let saved_contract = shell.contract.clone();
    let names = mercs_formats::prj_directory::parse_group(bytes, "BWD")
        .unwrap()
        .symbols;
    if let Some((name, definition)) = names.iter().find_map(|s| {
        let d = archive.definition(&s.name)?;
        [3, 4, 7, 8]
            .iter()
            .all(|a| d.equipment_for_sale.iter().any(|i| i.refit_action == *a))
            .then_some((s.name.clone(), d))
    }) {
        shell.contract = Some(
            mercs_campaign::progression::contract_from_definition(&name, &definition, &archive)
                .unwrap()
                .0,
        );
        shell.select_tab(mercs_shell::Tab::MechLab);
        shell.choose_lab_mech(shell.selection.mech);
        shoot("mechlab-refit-kits", &mut shell);
        // **A career's kits reserve their slots** (ADR 0295): each kit
        // bought and fitted in its one edit, the section holding the most
        // reserved slots shown; then the XL engine, the slots making way.
        for (label, index) in [("Endo steel", 8), ("Ferro-fibrous armour", 7)] {
            if shell.mechlab_view(&archive).pending {
                // The kit is bought with no work open, as a player must:
                // the first is kept, the copy reopened on it.
                shell.accept_mechlab();
                shell.select_tab(mercs_shell::Tab::MechLab);
                shell.choose_lab_mech(shell.selection.mech);
            }
            if let Some(offer) = shell
                .mechlab_view(&archive)
                .refit_offers
                .iter()
                .find(|o| o.label == label)
            {
                shell.buy_lab_refit(offer.index);
            }
            let kit = shell
                .career
                .as_ref()
                .unwrap()
                .inventory
                .iter()
                .position(|i| {
                    i.class == mercs_campaign::career::ItemClass::Equipment
                        && i.catalog_index == index
                });
            if let Some(kit) = kit {
                shell.lab_place(kit, 1);
            }
            let view = shell.mechlab_view(&archive);
            if let Some(section) = view
                .sections
                .iter()
                .max_by_key(|s| s.criticals.iter().filter(|c| c.reserved).count())
            {
                shell.select_lab_section(section.index);
            }
            eprintln!(
                "selftest-shell: career {label} kit fitted, ferro {} endo {}, {:?}",
                view.ferro_fibrous, view.endo_steel, shell.notice
            );
            shoot(
                if index == 8 {
                    "mechlab-career-endo"
                } else {
                    "mechlab-career-ferro"
                },
                &mut shell,
            );
        }
        if !shell.mechlab_view(&archive).alternate_engine {
            shell.lab_engine_type(true);
        }
        let view = shell.mechlab_view(&archive);
        eprintln!(
            "selftest-shell: career XL with both kits {}, {:?}",
            view.alternate_engine, shell.notice
        );
        shoot("mechlab-career-xl", &mut shell);
        if touch_frame {
            touch_mode.set(Some((screens::TOUCH_LAB_STEP, 3)));
            shoot("mechlab-career-xl-engine", &mut shell);
            touch_mode.set(Some((screens::TOUCH_LAB_STEP, 0)));
        }
        shell.discard_mechlab();
        shell.career = saved_career;
        shell.contract = saved_contract;
    }
    shell.select_tab(mercs_shell::Tab::Personnel);
    shoot("personnel", &mut shell);
    if touch_frame {
        // **Board 3's Personnel**: SEAT's list, FOR HIRE, SUPPORT. (RELEASE
        // asks of a pilot not the commander; this career has none: its
        // ask is the touch test's.)
        touch_mode.set(Some((screens::TOUCH_PERSONNEL_SEATING, 1)));
        shoot("touch-personnel-seat", &mut shell);
        touch_mode.set(Some((screens::TOUCH_PERSONNEL_HIRE, 1)));
        touch_also.set(Some((screens::TOUCH_PERSONNEL_SEATING, 0)));
        shoot("touch-personnel-hire", &mut shell);
        touch_mode.set(Some((screens::TOUCH_PERSONNEL_HIRE, 0)));
        touch_also.set(None);
        shell.personnel_family(mercs_shell::shell::PersonnelFamily::Support);
        shoot("touch-personnel-support", &mut shell);
        shell.personnel_family(mercs_shell::shell::PersonnelFamily::Crew);
        shell.select_person(0);
        touch_mode.set(None);
    }
    shell.personnel_family(mercs_shell::shell::PersonnelFamily::Company);
    shoot("company-records", &mut shell);
    // The insignia page's browser, the pad's way to an image (ADR 0034),
    // on a folder of its own with the focus on its first row.
    let pictures = root.join("pictures");
    let _ = std::fs::create_dir_all(pictures.join("Unit art"));
    for name in ["grey-wolves.png", "Kell crest.jpg", "notes.txt"] {
        let _ = std::fs::write(pictures.join(name), b"");
    }
    shell.personnel_family(mercs_shell::shell::PersonnelFamily::Company);
    browse.set(Some(pictures));
    ring.set(true);
    shoot("personnel-crest-browser", &mut shell);
    ring.set(false);
    press.set(Some(egui::Key::Escape));
    shell.open_options();
    shoot("options", &mut shell);
    // The difficulty's other two levels (D6), and back to the career's.
    let level = shell.ruleset.rules.difficulty;
    for (name, other) in [
        ("options-difficulty-easy", Difficulty::Easy),
        ("options-difficulty-hard", Difficulty::Hard),
    ] {
        shell.set_difficulty(other);
        shoot(name, &mut shell);
    }
    shell.set_difficulty(level);
    // The page's other tabs.
    screens::show_tab(screens::Tab::About);
    shoot("options-about", &mut shell);
    screens::show_tab(screens::Tab::Presentation);
    shoot("options-presentation", &mut shell);
    screens::show_tab(screens::Tab::Sound);
    shoot("options-sound", &mut shell);
    if touch_frame {
        // The music's rows, under the fold there: the pad's focus on one.
        // Twice: the page moves on the pass after it is asked to.
        focus.set(Some(egui::Id::new((
            "touch-option-row",
            "Music in the menus",
        ))));
        shoot("touch-options-sound-music", &mut shell);
        shoot("touch-options-sound-music", &mut shell);
        focus.set(None);
    }
    screens::show_tab(screens::Tab::Graphics);
    shoot("options-graphics", &mut shell);
    if touch_frame {
        // **Board 4's Options on touch**: Graphics' QUALITY page as the
        // board's artboard draws it, and Gameplay's full-width rows, the
        // pad's focus on a row (its explanation in the panel).
        screens::show_graphics_tab(crate::settings_rows::PageTab::Quality);
        focus.set(Some(egui::Id::new(("touch-option-row", "Quality level"))));
        ring.set(true);
        shoot("touch-options-quality", &mut shell);
        screens::show_graphics_tab(crate::settings_rows::PageTab::Display);
        screens::show_tab(screens::Tab::Gameplay);
        focus.set(Some(egui::Id::new(("touch-option-row", "Difficulty"))));
        shoot("touch-options-gameplay", &mut shell);
        focus.set(None);
        ring.set(false);
        // **Board 4's Controls on touch** (decision 8): SETTINGS as the
        // board's artboard draws it, BUTTONS, and FLIGHT DEVICES with two
        // sticks and a profile applied, a lever's settings open. The page's
        // home is this self-test's folder: nothing reads or writes the
        // player's controls file, and these shots press nothing.
        crate::controls_page::with(|page| {
            page.flight.home = Some(root.join("controls"));
            page.open();
            page.shown = Some(crate::pad::PadKind::Xbox);
        });
        touch_mode.set(Some((screens::TOUCH_CONTROLS_SUB, 0)));
        shoot("touch-options-controls", &mut shell);
        touch_mode.set(Some((screens::TOUCH_CONTROLS_SUB, 1)));
        shoot("touch-options-controls-buttons", &mut shell);
        touch_mode.set(None);
        crate::controls_page::with(|page| {
            use crate::devices::{DeviceKind, DeviceSnapshot, Hat};
            let stick =
                |identity: &str, axes: Vec<f32>, buttons: usize, hats: usize| DeviceSnapshot {
                    identity: identity.to_owned(),
                    name: "vJoy Device".to_owned(),
                    kind: DeviceKind::Unknown,
                    vendor: Some(0x1234),
                    product: Some(0xbead),
                    axes,
                    buttons: vec![false; buttons],
                    hats: vec![Hat::Centre; hats],
                };
            let one = stick("stick-1", vec![0.35, -0.2, 0.1, -0.6], 12, 1);
            page.flight.view = crate::controls_page::View::FlightDevices;
            page.take_devices(vec![one.clone(), stick("pedals-1", vec![0.0; 3], 1, 0)]);
            page.controls.bindings =
                crate::devices::profiles::Profile::ClassicSideWinder.bindings(&one);
            page.flight.selected = Some("stick-1".to_owned());
            page.flight.row = page
                .controls
                .bindings
                .iter()
                .position(crate::devices::bindings::Binding::is_lever);
        });
        shoot("touch-options-controls-devices", &mut shell);
        crate::controls_page::with(|page| {
            page.close();
            *page = crate::controls_page::Page::default();
        });
    }
    screens::reset_tab();
    // The Controls page, with each of the two drawings (ADR 0034).
    crate::controls_page::with(|page| {
        page.open();
        page.shown = Some(crate::pad::PadKind::Xbox);
    });
    shoot("options-controls", &mut shell);
    crate::controls_page::with(|page| page.shown = Some(crate::pad::PadKind::PlayStation));
    shoot("options-controls-playstation", &mut shell);
    crate::controls_page::with(|page| {
        page.shown = Some(crate::pad::PadKind::Xbox);
        page.layer = crate::pad_bindings::Layer::Second;
    });
    shoot("options-controls-second-layer", &mut shell);
    crate::controls_page::with(|page| {
        page.close();
        page.shown = None;
        page.layer = crate::pad_bindings::Layer::First;
    });
    shell.open_saves();
    shoot("save-load", &mut shell);
    if let Some(career) = &mut shell.career {
        career.terminated = true;
    }
    shell.screen = mercs_shell::Screen::Ending;
    shoot("ending", &mut shell);
    // **And ones that ended on a mission they lost** (ADR 0327): executed,
    // captured, and the story's last battle.
    for name in ["sig2cam1", "iva3cam1", "lut4cam1"] {
        if let Ok(mut lost) = mercs_campaign::progression::load_definition(name, &archive) {
            lost.last_mission_success = false;
            let was = shell.contract.replace(lost);
            shoot(&format!("ending-defeated-{name}"), &mut shell);
            shell.contract = was;
        }
    }
    // **Instant Action's setup page** (ADR 0274; `MERCS_INSTANT_ACTION=setup`
    // opens it from the title), on a fixed seed, its planets from the
    // original's shell beside `MERCS_PRJ`, over a title with no career open.
    // Last, so no other picture shares the toolkit state it leaves (its
    // glyphs and focus moved every later picture by a level or a cursor).
    if let Ok(bound) = Archive::open(bytes.to_vec()) {
        let bound = bind_random_catalog(bound, &std::env::var("MERCS_PRJ").unwrap_or_default());
        let career = shell.career.take();
        shell.open_instant_action_setup(&bound, 32202);
        shoot("title-instant-action", &mut shell);
        // Under Enhanced the remade Mech is made off the frame (lane
        // wr13-ia3): the picture again once it is in.
        if crate::hangar::remade_soft::settle(std::time::Duration::from_secs(30)) {
            shoot("title-instant-action", &mut shell);
        }
        // And under Classic's rules (Options), the same page and record.
        let ruleset = shell.ruleset;
        shell.ruleset = mercs_campaign::ruleset::Ruleset::CLASSIC;
        shoot("title-instant-action-classic", &mut shell);
        shell.ruleset = ruleset;
        shell.close_instant_action();
        shell.career = career;
    }
    let _ = std::fs::remove_dir_all(&root);
    println!("selftest-shell: ok");
}

/// **`--selftest-net-shell`: the title's MULTIPLAYER page as pictures**
/// (ADR 0141), no window, into `MERCS_RENDER_OUT`: the page with nothing
/// found, a game found (a discovery responder on the loopback, answering
/// the page's own browser), an address typed for a direct connect, and a
/// refusal as the page tells it. Binds only `127.0.0.1`.
/// **`--selftest-devices-page`: the Controls page's FLIGHT DEVICES as
/// pictures, no window and no device** (ADR 0110, phase 3): two sticks the
/// test makes up, one given the Classic SideWinder profile, a throttle
/// remembered and unplugged, a bindings lever's missing file, and the page's
/// waits (a control to move, a control already bound, a lever's reverse
/// zone, a range learned), each a still in `MERCS_RENDER_OUT`. The controls
/// file and the profiles it writes live in a temporary folder.
pub fn selftest_devices_page(bytes: &[u8]) {
    use crate::controls_page::{Answer, View as PageView};
    use crate::devices::bindings::{Action, AxisTarget, LookAction, Source};
    use crate::devices::{DeviceKind, DeviceSnapshot, Hat};
    let Ok(directory) = std::env::var("MERCS_RENDER_OUT") else {
        println!("selftest-devices-page: set MERCS_RENDER_OUT to a directory for the pictures");
        return;
    };
    let archive = match Archive::open(bytes.to_vec()) {
        Ok(archive) => archive,
        Err(error) => {
            println!("selftest-devices-page: {error}");
            return;
        }
    };
    let root = std::env::temp_dir().join(format!(
        "mercs-devices-page-selftest-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&root);
    let _ = std::fs::create_dir_all(&root);
    let mut shell = Shell::new(SaveStore::new(root.join("saves")));
    let host = std::cell::RefCell::new(ui::UiHost::new());
    host.borrow_mut().set_reference_height(theme::frame::HEIGHT);
    let size = (frame_width(), frame_height());
    let _ = std::fs::create_dir_all(&directory);
    let mut notice: Option<String> = None;
    let hall = crate::hangar::build(bytes, &[]).unwrap_or_else(crate::hangar::Hangar::empty);
    let mut shoot = |name: &str, shell: &mut Shell| {
        let mut effect = None;
        let mut paint = None;
        let mut host = host.borrow_mut();
        for _ in 0..3 {
            let (painted, _) = host.run(size, |context| {
                context.data_mut(|d| d.insert_temp(egui::Id::new(screens::TITLE_STILL), true));
                screens::draw(context, shell, &archive, &mut notice, &mut effect);
            });
            paint = Some(painted);
        }
        let mut frame = Framebuffer::new(size.0, size.1);
        for texel in &mut frame.colour {
            *texel = palette::FIELD_BLACK.array();
        }
        crate::hangar::compose(&hall, &mut frame, 0.35);
        if let Some(paint) = paint {
            paint.paint(&mut frame);
        }
        let path = std::path::Path::new(&directory).join(format!("devices-page-{name}.png"));
        let png = mercs_render::png::encode_rgba(frame.width, frame.height, &frame.colour);
        match std::fs::write(&path, png) {
            Ok(()) => println!("selftest-devices-page: wrote {}", path.display()),
            Err(error) => println!(
                "selftest-devices-page: could not write {}: {error}",
                path.display()
            ),
        }
    };
    let said = |what: &str| {
        crate::controls_page::with(|page| {
            println!(
                "selftest-devices-page: {what}: {} binding(s); status {:?}",
                page.controls.bindings.len(),
                page.status
            );
        });
    };
    let stick = |identity: &str, axes: Vec<f32>, buttons: usize, hats: usize| DeviceSnapshot {
        identity: identity.to_owned(),
        name: "vJoy Device".to_owned(),
        kind: DeviceKind::Unknown,
        vendor: Some(0x1234),
        product: Some(0xbead),
        axes,
        buttons: vec![false; buttons],
        hats: vec![Hat::Centre; hats],
    };
    let one =
        r"path:\\?\HID#HIDCLASS&COL01#1&1234567&0&0000#{4D1E55B2-F16F-11CF-88CB-001111000030}";
    let five =
        r"path:\\?\HID#HIDCLASS&COL05#1&1234567&0&0004#{4D1E55B2-F16F-11CF-88CB-001111000030}";
    let rest = stick(one, vec![0.0; 4], 12, 1);
    let pedals = stick(five, vec![0.0; 3], 1, 0);
    let _ = shell.open_options();
    crate::controls_page::with(|page| {
        page.flight.home = Some(root.clone());
        page.open();
        page.flight.view = PageView::FlightDevices;
        page.take_devices(vec![rest.clone(), pedals.clone()]);
        page.apply_profile(one, crate::devices::profiles::Profile::ClassicSideWinder);
        page.controls.devices.push(crate::pad_bindings::KnownDevice {
            identity: r"path:\\?\HID#VID_06A3&PID_0762#7&2a0c3d1&0&0000#{4D1E55B2-F16F-11CF-88CB-001111000030}".to_owned(),
            name: "Saitek X52 Flight Control System".to_owned(),
            kind: "throttle".to_owned(),
            profile: None,
        });
        // **What the owner's flight of 2026-11-08 met**: the lever naming a
        // file that is not there (its folder's variable empty).
        page.flight.source = Some(Source::LeverFailed {
            path: std::path::PathBuf::from(r"\bind-stick.json"),
            why: "The system cannot find the file specified. (os error 2)".to_owned(),
        });
        let mut moved = rest.clone();
        moved.axes = vec![0.35, -0.2, 0.1, -0.6];
        moved.buttons[0] = true;
        moved.hats[0] = Hat::NorthEast;
        page.take_devices(vec![moved, pedals.clone()]);
        page.flight.selected = Some(one.to_owned());
    });
    said("the SideWinder profile on vJoy 1");
    shoot("list", &mut shell);
    // **The Enhanced profiles offered** (phase 4): vJoy 3 and 4 a HOSAS
    // pair, the left given Enhanced's HOSAS left stick; taken away again
    // after, so the states below are as they were.
    let three =
        r"path:\\?\HID#HIDCLASS&COL03#1&1234567&0&0002#{4D1E55B2-F16F-11CF-88CB-001111000030}";
    let four =
        r"path:\\?\HID#HIDCLASS&COL04#1&1234567&0&0003#{4D1E55B2-F16F-11CF-88CB-001111000030}";
    crate::controls_page::with(|page| {
        page.take_devices(vec![
            rest.clone(),
            stick(three, vec![0.0; 6], 32, 2),
            stick(four, vec![0.0; 6], 32, 2),
            pedals.clone(),
        ]);
        page.apply_profile(three, crate::devices::profiles::Profile::EnhancedHosasLeft);
        page.flight.selected = Some(three.to_owned());
        println!(
            "selftest-devices-page: Enhanced's choice: vJoy 1 {:?}, 3 {:?}, 4 {:?}, 5 {:?}",
            page.enhanced_choice_for(one),
            page.enhanced_choice_for(three),
            page.enhanced_choice_for(four),
            page.enhanced_choice_for(five)
        );
    });
    said("Enhanced's HOSAS left stick on vJoy 3");
    shoot("enhanced", &mut shell);
    // The pedals' short live view leaves the profile chooser in sight.
    crate::controls_page::with(|page| {
        page.apply_profile(five, crate::devices::profiles::Profile::EnhancedPedalsToes);
        page.flight.selected = Some(five.to_owned());
    });
    said("Enhanced's pedals with their toes on vJoy 5");
    shoot("enhanced-pedals", &mut shell);
    // **A long page** (phase 4, second part): this PC's six vJoy devices,
    // the controls file's one muted line over them; vJoy 6, the panel (one
    // axis, 128 buttons, four hats), picked with its live view in full: the
    // profile chooser stays in sight above it. Then vJoy 3's HOSAS left
    // stick grouped: the live view's bound controls alone, the buttons'
    // bindings folded, through the page script's steps; then its axes
    // folded too (`grouped-folded`), every group's line in sight.
    let two =
        r"path:\\?\HID#HIDCLASS&COL02#1&1234567&0&0001#{4D1E55B2-F16F-11CF-88CB-001111000030}";
    let six =
        r"path:\\?\HID#HIDCLASS&COL06#1&1234567&0&0005#{4D1E55B2-F16F-11CF-88CB-001111000030}";
    let rig = vec![
        stick(six, vec![0.0; 1], 128, 4),
        pedals.clone(),
        stick(four, vec![0.0; 6], 32, 2),
        stick(three, vec![0.0; 6], 32, 2),
        stick(two, vec![0.0; 5], 32, 1),
        rest.clone(),
    ];
    crate::controls_page::with(|page| {
        page.flight.source = Some(Source::Controls {
            count: page.controls.bindings.len(),
        });
        let mut pressed = rig.clone();
        pressed[0].buttons[0] = true;
        pressed[0].buttons[17] = true;
        pressed[0].hats[1] = Hat::West;
        page.take_devices(pressed);
        page.flight.selected = Some(six.to_owned());
        println!(
            "selftest-devices-page: Enhanced's choice for vJoy 6, the panel: {:?}",
            page.enhanced_choice_for(six)
        );
    });
    said("vJoy 6, the panel, picked, its live view in full");
    shoot("long", &mut shell);
    crate::controls_page::with(|page| {
        use crate::controls_page::{Group, Step};
        page.flight.selected = Some(three.to_owned());
        page.run(&Step::Unbound(false));
        page.run(&Step::Fold(Group::Buttons, true));
    });
    said("vJoy 3 grouped: bound controls only, its buttons folded");
    shoot("grouped", &mut shell);
    // The axes fill the bindings' scrolled list (nine of them with the
    // twist), so the folded buttons' line and the hats sit below its fold:
    // fold the axes too, and every group's line is in sight.
    crate::controls_page::with(|page| {
        use crate::controls_page::{Group, Step};
        page.run(&Step::Fold(Group::Axes, true));
    });
    said("vJoy 3 grouped: its axes and buttons folded, each group's line, the hats' rows");
    shoot("grouped-folded", &mut shell);
    crate::controls_page::with(|page| {
        page.flight.bound_only = false;
        page.flight.folded = [false; 3];
        page.controls
            .bindings
            .retain(|b| !b.names(three) && !b.names(five) && !b.names(six));
        page.controls
            .devices
            .retain(|d| d.identity != three && d.identity != five && d.identity != six);
        page.take_devices(vec![rest.clone(), pedals.clone()]);
        page.flight.selected = Some(one.to_owned());
    });
    // **Binding by moving**: the hat's up for the original's glance down.
    crate::controls_page::with(|page| {
        page.flight.source = Some(Source::Controls {
            count: page.controls.bindings.len(),
        });
        page.take_devices(vec![rest.clone(), pedals.clone()]);
        page.flight.picking = true;
        page.flight.search = "light".into();
    });
    shoot("search", &mut shell);
    crate::controls_page::with(|page| {
        page.choose_action(Action::Look(LookAction::GlanceDown));
        page.bind_by_moving(page.flight.adding.unwrap());
    });
    shoot("waiting", &mut shell);
    crate::controls_page::with(|page| {
        let mut up = rest.clone();
        up.hats[0] = Hat::North;
        page.take_devices(vec![up, pedals.clone()]);
    });
    said("the hat's up pushed: already the glance up");
    shoot("conflict", &mut shell);
    crate::controls_page::with(|page| {
        page.answer(Answer::Replace);
        page.take_devices(vec![rest.clone(), pedals.clone()]);
    });
    said("replaced: the hat's up glances down");
    // **A lever's settings**: the reverse zone at the bottom.
    crate::controls_page::with(|page| {
        let lever = page
            .controls
            .bindings
            .iter()
            .position(|b| b.action == Action::Axis(AxisTarget::Throttle));
        page.flight.row = lever;
        page.edit_row(|b| b.shape.reverse_below = Some(0.15));
        let mut low = rest.clone();
        low.axes[3] = 0.9;
        page.take_devices(vec![low, pedals.clone()]);
    });
    said("the lever with a reverse zone, held in it");
    shoot("settings-lever", &mut shell);
    // **A range learned**: the lever moved end to end, short of both ends.
    crate::controls_page::with(|page| {
        if let Some(row) = page.flight.row {
            page.start_learning(row);
        }
        for v in [0.2, -0.93, 0.4, 0.88, 0.1] {
            let mut lever = rest.clone();
            lever.axes[3] = v;
            page.take_devices(vec![lever, pedals.clone()]);
        }
    });
    shoot("learning", &mut shell);
    crate::controls_page::with(|page| {
        page.finish_learning();
        page.flight.row = None;
    });
    said("the range learned");
    // The pad's half, under the strip.
    crate::controls_page::with(|page| {
        page.flight.view = PageView::Controller;
        page.status = None;
        page.shown = Some(crate::pad::PadKind::Xbox);
    });
    shoot("controller", &mut shell);
    crate::controls_page::with(|page| {
        page.close();
        page.flight = crate::controls_page::Flight::default();
    });
    match std::fs::read_to_string(root.join("controls.json")) {
        Ok(text) => println!(
            "selftest-devices-page: the controls file it wrote: {} bytes, version 2: {}",
            text.len(),
            text.contains("\"version\": 2")
        ),
        Err(error) => println!("selftest-devices-page: no controls file written: {error}"),
    }
    let _ = std::fs::remove_dir_all(&root);
}

/// **`--selftest-coop-join`: a player's side of co-op in this client** (ADR
/// 0222 §11, C12e), on the loopback: a commander's lobby hosted in-process
/// over a career of its own (a bot in his seat at the launch); this client
/// joins it as the player through JOIN CO-OP's own code
/// (`coop_remote`, `MERCS_NET_IDENTITY` its identity), is admitted, given a
/// Mech and an allowance; the MULTIPLAYER page drawn as the lobby; the
/// lobby's launch heard and become the page's join, flown by the net game's
/// path for `MERCS_COOP_SECONDS` (default 15); back on the page, the
/// mission settled and the debrief in its pane. Needs `MERCS_RENDER_OUT`
/// and `MERCS_NET_IDENTITY`.
pub fn selftest_coop_join(bytes: Vec<u8>, path: String) {
    use mercs_coop::lobby::{CoopLobby, LobbyConfig};
    use mercs_server::bot::{self, BotConfig};
    let (Ok(directory), Some(_)) = (
        std::env::var("MERCS_RENDER_OUT"),
        std::env::var_os("MERCS_NET_IDENTITY"),
    ) else {
        println!("selftest-coop-join: set MERCS_RENDER_OUT and MERCS_NET_IDENTITY");
        return;
    };
    let seconds: f64 = std::env::var("MERCS_COOP_SECONDS")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(15.0);
    let say = |line: String| println!("selftest-coop-join: {line}");
    let archive = match Archive::open(bytes.clone()) {
        Ok(archive) => archive,
        Err(error) => return say(format!("{error}")),
    };
    let out = std::path::PathBuf::from(&directory);
    let _ = std::fs::create_dir_all(&out);
    // The commander's career, as the CO-OP tab's would be.
    let root = out.join("coop-join-saves");
    let _ = std::fs::remove_dir_all(&root);
    let mut career = Shell::new(SaveStore::new(root.clone()));
    // **`MERCS_COOP_CAREER=<a .mercs save>`** (coop Q1): the commander's
    // career is that save's, copied in, in place of a new one, so the
    // mission is the contract it is deployed on (`checklist-sig2`, from
    // `--make-checklist-saves`, flies sig2scn1).
    let loaded = std::env::var_os("MERCS_COOP_CAREER").map(std::path::PathBuf::from);
    if let Some(file) = &loaded {
        let (Some(name), Some(slot)) =
            (file.file_name(), file.file_stem().and_then(|s| s.to_str()))
        else {
            return say(format!(
                "MERCS_COOP_CAREER {} names no save",
                file.display()
            ));
        };
        let _ = std::fs::create_dir_all(&root);
        if let Err(error) = std::fs::copy(file, root.join(name)) {
            return say(format!("MERCS_COOP_CAREER {}: {error}", file.display()));
        }
        match SaveStore::new(root.clone()).load(slot) {
            Ok(save) => career.install(save),
            Err(error) => return say(format!("MERCS_COOP_CAREER {slot}: {error:?}")),
        }
        say(format!(
            "the commander's career from {slot}: on {:?}, deployed {}",
            career.contract.as_ref().map(|c| c.definition.clone()),
            career.deployed()
        ));
    } else {
        career.new_career();
        career.form.unit_name = "Hanson's Roughriders".into();
        career.form.player_name = "Commander".into();
        career.form.mode = Mode::MercenaryCommander;
        if !matches!(career.found_company(&archive), Effect::Saved(_)) {
            return say(format!("the career was not founded: {:?}", career.notice));
        }
        career.finish_cinematic();
        stand_up_a_lance(&mut career);
    }
    // The player's Mech another chassis than the commander's (the owner's
    // pass 3: a guest seen in the commander's Commando): the cheapest the
    // market offers, granted (its price added first, as the owner's save
    // was given its Mechs), else a copy of the commander's.
    let granted = match (career.career.as_mut(), career.contract.as_mut()) {
        (Some(c), Some(contract)) => {
            let year = contract.campaign_year;
            let cheapest = contract
                .offered
                .mechs
                .iter()
                .enumerate()
                .filter(|(_, m)| Some(&m.chassis_key) != c.hangar.first().map(|h| &h.chassis_key))
                .map(|(i, m)| (i, mercs_campaign::lab::bay_price(m, year)))
                .min_by_key(|&(_, price)| price);
            cheapest.and_then(|(index, price)| {
                c.balance += price;
                mercs_campaign::lab::bay_buy(c, &mut contract.offered, index, year)
                    .ok()
                    .and_then(|receipt| receipt.identity)
            })
        }
        _ => None,
    };
    let spare = granted.or_else(|| {
        career.career.as_mut().and_then(|c| {
            let mut mech = c.hangar.first()?.clone();
            let identity = c.allocate_identity();
            mech.identity = Some(identity);
            mech.assigned_crew = None;
            c.hangar.push(mech);
            Some(identity)
        })
    });
    let Some(spare) = spare else {
        return say("no Mech to give the player".into());
    };
    let commander_file = out.join("coop-join-commander.key");
    let commander = match mercs_net::identity::Identity::load_or_create(&commander_file) {
        Ok(identity) => identity.public_key(),
        Err(error) => return say(format!("an identity: {error}")),
    };
    let bytes_arc = std::sync::Arc::new(bytes.clone());
    let loopback = std::net::SocketAddr::from(([127, 0, 0, 1], 0));
    let terms = mercs_net::msg::HandshakeTerms {
        build: mercs_server::host::BUILD.to_owned(),
        prj_hash: mercs_server::archive_hash(&bytes),
        mwm_hash: [0; 32],
        packages: Vec::new(),
    };
    let mut lobby = match CoopLobby::start(LobbyConfig {
        bind: loopback,
        match_bind: loopback,
        terms: terms.clone(),
        password: None,
        commander,
        auto_admit: false,
        archive: bytes_arc.clone(),
        transport: mercs_net::transport::TransportOptions::default(),
        log: true,
        strikes: Vec::new(),
        end_after: None,
        enemies_fall: None,
    }) {
        Ok(lobby) => lobby,
        Err(error) => return say(format!("the lobby: {error}")),
    };
    // The player's own shell, at the title with the MULTIPLAYER page open.
    let mut player = Shell::new(SaveStore::new(out.join("coop-join-player-saves")));
    crate::net_shell::NO_FILE.store(true, std::sync::atomic::Ordering::Relaxed);
    let nobody = std::net::UdpSocket::bind("127.0.0.1:0").expect("a loopback socket");
    let quiet = mercs_net::discovery::BrowserOptions {
        targets: vec![nobody.local_addr().expect("its address")],
        ..mercs_net::discovery::BrowserOptions::default()
    };
    crate::net_shell::with(|page| {
        page.open_at(&bytes, quiet);
        page.name = "Natasha".into();
        page.address = lobby.local_addr().to_string();
    });
    let host = std::cell::RefCell::new(ui::UiHost::new());
    host.borrow_mut().set_reference_height(theme::frame::HEIGHT);
    let size = (frame_width(), frame_height());
    let hall = crate::hangar::build(&bytes, &[]).unwrap_or_else(crate::hangar::Hangar::empty);
    let shoot = |name: &str, shell: &mut Shell| {
        let mut notice: Option<String> = None;
        let mut effect = None;
        let mut paint = None;
        let mut host = host.borrow_mut();
        for _ in 0..3 {
            let (painted, _) = host.run(size, |context| {
                context.data_mut(|d| d.insert_temp(egui::Id::new(screens::TITLE_STILL), true));
                screens::draw(context, shell, &archive, &mut notice, &mut effect);
            });
            paint = Some(painted);
        }
        let mut frame = Framebuffer::new(size.0, size.1);
        for texel in &mut frame.colour {
            *texel = palette::FIELD_BLACK.array();
        }
        crate::hangar::compose(&hall, &mut frame, 0.35);
        if let Some(paint) = paint {
            paint.paint(&mut frame);
        }
        let shot = out.join(format!("coop-join-{name}.png"));
        let png = mercs_render::png::encode_rgba(frame.width, frame.height, &frame.colour);
        match std::fs::write(&shot, png) {
            Ok(()) => println!("selftest-coop-join: wrote {}", shot.display()),
            Err(error) => println!(
                "selftest-coop-join: could not write {}: {error}",
                shot.display()
            ),
        }
    };
    // Both sides turned until `done`, at most `secs`.
    let turn = |lobby: &mut CoopLobby,
                career: &mut Shell,
                secs: u64,
                done: &dyn Fn(&CoopLobby) -> bool| {
        let until = Instant::now() + Duration::from_secs(secs);
        while Instant::now() < until {
            lobby.pump(career);
            crate::coop_remote::with(|l| l.pump(Instant::now()));
            if done(lobby) {
                return true;
            }
            std::thread::sleep(Duration::from_millis(25));
        }
        false
    };
    // JOIN CO-OP, as the page's button presses it.
    let address = crate::net_shell::with(|p| p.address.clone());
    let hash = crate::net_shell::with(|p| p.prj_hash.unwrap_or_default());
    crate::coop_remote::with(|l| l.join(&address, "Natasha", hash, ""));
    if !turn(&mut lobby, &mut career, 15, &|l| {
        l.admissions().count() == 1
    }) {
        return say("the player never reached the lobby".into());
    }
    shoot("waiting", &mut player);
    let key = lobby.admissions().next().map(|a| a.key);
    let Some(key) = key else {
        return say("nobody to admit".into());
    };
    lobby.admit(&mut career, &key);
    // Open on the assignment itself, before granting funds. The scratch
    // lab must pick up the next roster while already open.
    if !lobby.assign(&mut career, &key, spare)
        || !turn(&mut lobby, &mut career, 5, &|_| {
            crate::coop_remote::with(|l| {
                let Some(remote) = l.remote() else {
                    return false;
                };
                let mercs_coop::remote::Standing::Admitted { crew } = *remote.standing() else {
                    return false;
                };
                l.open_lab = remote
                    .state()
                    .and_then(|s| crate::coop_remote::Assignment::current(s, crew));
                l.open_lab.is_some()
            })
        })
    {
        return say("No guest assignment arrived.".into());
    }
    crate::coop_remote::with(|l| l.swap_lab(&mut player));
    say(format!(
        "immediate-open allowance: {:?}",
        player.coop_lab_state().map(|s| s.allowance_left)
    ));
    if !lobby.set_allowance(
        &mut career,
        &key,
        mercs_campaign::coop::Allowance::Limit(25_000),
    ) {
        return say("Could not grant refit funds.".into());
    }
    let until = Instant::now() + Duration::from_secs(5);
    while player
        .coop_lab_state()
        .is_none_or(|s| s.allowance_left != Some(25_000))
    {
        if Instant::now() >= until || player.coop_lab_state().is_none() {
            return say("The open lab never received its allowance.".into());
        }
        lobby.pump(&mut career);
        crate::coop_remote::with(|l| {
            l.pump(Instant::now());
            l.swap_lab(&mut player);
        });
        std::thread::sleep(Duration::from_millis(25));
    }
    say("open lab received 25000 C-bills".into());
    say(format!(
        "the player's lab: screen {:?}, in the lab {}",
        player.screen,
        crate::coop_remote::with(|l| l.in_lab())
    ));
    let armour_before = career
        .career
        .as_ref()
        .and_then(|c| c.hangar.iter().find(|m| m.identity == Some(spare)))
        .map(|m| m.config.pieces[1].armor);
    player.lab_armour(1, mercs_campaign::lab::ArmourSide::Front, -1);
    player.lab_armour(1, mercs_campaign::lab::ArmourSide::Front, -1);
    shoot("mechlab", &mut player);
    player.accept_mechlab();
    crate::coop_remote::with(|l| l.swap_lab(&mut player));
    let _ = turn(&mut lobby, &mut career, 10, &|_| {
        crate::coop_remote::with(|l| l.remote().is_some_and(|r| r.refit().is_some()))
    });
    let answer = crate::coop_remote::with(|l| l.remote().and_then(|r| r.refit().cloned()));
    let armour_after = career
        .career
        .as_ref()
        .and_then(|c| c.hangar.iter().find(|m| m.identity == Some(spare)))
        .map(|m| m.config.pieces[1].armor);
    say(format!(
        "the refit: {answer:?}; armour {armour_before:?} -> {armour_after:?}; back at {:?}",
        player.screen
    ));
    // The story contract, to its briefing (a loaded career deployed on its
    // contract goes to that one's).
    career.select_tab(mercs_shell::Tab::Contracts);
    if !(loaded.is_some() && career.deployed()) {
        let story = match career.view(&archive) {
            View::Contracts(board) => board.offers.iter().position(|o| !o.random && o.launchable),
            _ => None,
        };
        let Some(story) = story else {
            return say("no story contract offered".into());
        };
        career.select_offer(story);
    }
    career.accept_offer(&archive);
    if career.screen == mercs_shell::Screen::Departure {
        let _ = career.depart(&archive);
        career.finish_takeoff();
        career.accept_offer(&archive);
    }
    lobby.publish(&career);
    lobby.say(&career, "Form on me at the ridge.");
    let _ = turn(&mut lobby, &mut career, 5, &|_| {
        crate::coop_remote::with(|l| {
            l.remote().is_some_and(|r| {
                !r.chat().is_empty() && r.state().is_some_and(|s| s.contract.is_some())
            })
        })
    });
    crate::coop_remote::with(|l| {
        if let Some(r) = l.remote() {
            r.set_ready(true);
            r.say("Ready when you are.".into());
        }
    });
    let _ = turn(&mut lobby, &mut career, 5, &|l| {
        l.all_ready() && l.chat().len() >= 2
    });
    // And back on the player's side: their own line and Ready mark.
    let _ = turn(&mut lobby, &mut career, 5, &|_| {
        crate::coop_remote::with(|l| {
            l.remote().is_some_and(|r| {
                r.chat().len() >= 2
                    && r.state()
                        .is_some_and(|s| s.roster.iter().any(|row| row.player && row.ready))
            })
        })
    });
    shoot("lobby", &mut player);
    // The launch, the commander a bot in his seat.
    let (at, fingerprint) = match lobby.launch(&mut career) {
        Ok(mission) => (mission.local_addr(), mission.fingerprint()),
        Err(why) => return say(format!("the launch: {why}")),
    };
    let mut c = BotConfig::new(at, "Commander", terms.prj_hash);
    c.fingerprint = Some(fingerprint);
    c.identity = Some(commander_file.clone());
    c.predict = Some(bytes_arc.clone());
    c.seconds = seconds + 60.0;
    // `MERCS_COOP_ORDER=<seconds>`: the commander locks the next target
    // then and orders the whole lance to attack it a second later (C12h).
    if option_env!("OPENMERCS_PACKAGED").is_none()
        && let Some(at) = std::env::var("MERCS_COOP_ORDER")
            .ok()
            .and_then(|s| s.parse::<f64>().ok())
    {
        use mercs_session::flight_record::{Flight, RecordedInput, SimInput};
        #[allow(clippy::cast_possible_truncation)]
        let tick = (at * f64::from(mercs_sim::mission::MISSION_SECOND_TICKS)) as i32;
        let standard = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../tools/perf/standard-run/bet1scn1-enhanced.flight.json");
        if let Ok(mut flight) = Flight::load(&standard) {
            // Twice: the first is the player's own Mech, the second the
            // next actor, one she sees.
            flight.inputs = vec![
                RecordedInput {
                    tick,
                    input: SimInput::TargetNext,
                    pilot: 0,
                },
                RecordedInput {
                    tick: tick + 60,
                    input: SimInput::TargetNext,
                    pilot: 0,
                },
                RecordedInput {
                    tick: tick + 181,
                    input: SimInput::IssueOrder {
                        addressee: mercs_sim::command_computer::ALL_POINTS,
                        command: 2,
                    },
                    pilot: 0,
                },
            ];
            c.flight = Some(flight);
        }
    }
    let commander_flies = std::thread::spawn(move || bot::run(&c));
    let _ = turn(&mut lobby, &mut career, 10, &|_| {
        crate::net_shell::join_pending()
    });
    let Some(mut arguments) = crate::net_shell::take_join() else {
        lobby.end_mission();
        return say("the launch was not heard as the page's join".into());
    };
    say(format!("the page's join: {arguments:?}"));
    arguments.extend(["--net-seconds".to_owned(), format!("{seconds}")]);
    // `MERCS_COOP_EJECT=<seconds>`: the player ejects then, to watch the
    // commander (C12g's spectating).
    if let Ok(eject) = std::env::var("MERCS_COOP_EJECT") {
        arguments.extend(["--net-eject".to_owned(), eject]);
    }
    // `MERCS_COOP_PLAYER_ARGS`: more of the net game's own arguments for the
    // player's flight (`--net-seek --net-face <actor>`, ...).
    if let Ok(more) = std::env::var("MERCS_COOP_PLAYER_ARGS") {
        arguments.extend(more.split_whitespace().map(str::to_owned));
    }
    let mut event_loop = crate::event_loop_or_exit();
    let mut window: Option<Arc<Window>> = None;
    let sound = crate::audio::SoundHost::open(&bytes);
    let outcome = crate::net_play::play(
        &mut event_loop,
        &mut window,
        &bytes,
        &path,
        &arguments,
        sound,
        crate::net_play::own_music(&player),
    );
    drop(window);
    say(format!(
        "flown: {:?}",
        outcome.as_ref().map_err(|n| n.console())
    ));
    crate::net_shell::with(|page| page.returned(outcome.err()));
    // The commander ends it; the lobby settles; the debrief reaches the page.
    lobby.end_mission();
    if !turn(&mut lobby, &mut career, 30, &|l| l.mission_over()) {
        return say("the match did not stop".into());
    }
    match lobby.settle(&mut career) {
        Ok(debrief) => say(format!("settled: {debrief:?}")),
        Err(why) => return say(format!("not settled: {why}")),
    }
    let _ = turn(&mut lobby, &mut career, 5, &|_| {
        crate::coop_remote::with(|l| l.remote().is_some_and(|r| r.debrief().is_some()))
    });
    let back = crate::coop_remote::with(|l| l.remote().and_then(|r| r.debrief().cloned()));
    say(format!("the page's debrief: {back:?}"));
    shoot("debrief", &mut player);
    let _ = commander_flies.join();
    // `MERCS_COOP_STAY_HOSTING=1`: the run ends still in the lobby, as a
    // player closing the game does.
    if std::env::var("MERCS_COOP_STAY_HOSTING").is_err() {
        crate::coop_remote::with(crate::coop_remote::Lobby::leave);
    }
}

/// **`--selftest-coop-launch`: a co-op mission flown by the commander's own
/// client** (ADR 0222 §11, C12d), on the loopback: a career hosted, a
/// headless player admitted and given a Mech, the story contract taken to
/// its briefing, LAUNCH pressed as the button presses it (the lobby's
/// launch), the commander flown through the net game's path against his own
/// match host for `MERCS_COOP_SECONDS` (default 20) and leaving, the match
/// ended and settled through the lobby, and the debrief with its co-op
/// panel as a picture. Needs `MERCS_RENDER_OUT` and `MERCS_NET_IDENTITY`
/// (the commander's identity is a file of the run's own, never the
/// player's).
pub fn selftest_coop_launch(bytes: Vec<u8>, path: String) {
    use mercs_coop::player::{self, PlayerConfig};
    let (Ok(directory), Some(_)) = (
        std::env::var("MERCS_RENDER_OUT"),
        std::env::var_os("MERCS_NET_IDENTITY"),
    ) else {
        println!("selftest-coop-launch: set MERCS_RENDER_OUT and MERCS_NET_IDENTITY");
        return;
    };
    let seconds: f64 = std::env::var("MERCS_COOP_SECONDS")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(20.0);
    let archive = match Archive::open(bytes.clone()) {
        Ok(archive) => archive,
        Err(error) => {
            println!("selftest-coop-launch: {error}");
            return;
        }
    };
    let out = std::path::PathBuf::from(&directory);
    let root = out.join("coop-launch-saves");
    let _ = std::fs::remove_dir_all(&root);
    let _ = std::fs::create_dir_all(&out);
    let mut shell = Shell::new(SaveStore::new(root));
    shell.new_career();
    shell.form.unit_name = "Hanson's Roughriders".into();
    shell.form.player_name = "Commander".into();
    shell.form.mode = Mode::MercenaryCommander;
    if !matches!(shell.found_company(&archive), Effect::Saved(_)) {
        println!(
            "selftest-coop-launch: the career was not founded: {:?}",
            shell.notice
        );
        return;
    }
    shell.finish_cinematic();
    stand_up_a_lance(&mut shell);
    // A spare Mech in the bay, for the player.
    let spare = shell.career.as_mut().and_then(|career| {
        let mut mech = career.hangar.first()?.clone();
        let identity = career.allocate_identity();
        mech.identity = Some(identity);
        mech.assigned_crew = None;
        career.hangar.push(mech);
        Some(identity)
    });
    let Some(spare) = spare else {
        println!("selftest-coop-launch: no Mech to give the player");
        return;
    };
    let loopback = std::net::SocketAddr::from(([127, 0, 0, 1], 0));
    let commander = crate::coop_host::commander_key();
    // This self-test can list only on the isolated local rehearsal service.
    let rehearsal = std::env::var("MERCS_REVIEW_COOP").as_deref() == Ok("1")
        && mercs_master::master_url() == "http://127.0.0.1:18791"
        && std::env::var("MERCS_COOP_STUN").as_deref() == Ok("off");
    let password = rehearsal.then(|| format!("trial-{}", std::process::id()));
    let started = crate::coop_host::with(|h| {
        if let Some(p) = &password {
            h.password.clone_from(p);
            h.list_online = true;
            h.hide_locked = false;
        }
        h.start_at(&shell, &bytes, loopback, commander)
    });
    let at = match started {
        Ok(at) => at,
        Err(why) => {
            println!("selftest-coop-launch: the lobby: {why}");
            return;
        }
    };
    let fingerprint = crate::coop_host::with(|h| h.lobby().map(|l| l.fingerprint()));
    let config = PlayerConfig {
        lobby: at,
        fingerprint,
        name: "Natasha".into(),
        identity: out.join("coop-launch-natasha.key"),
        prj_hash: mercs_server::archive_hash(&bytes),
        build: mercs_server::host::BUILD.to_owned(),
        password,
        archive: std::sync::Arc::new(bytes.clone()),
        flight: None,
        seconds: seconds + 30.0,
        refit: Vec::new(),
        ask_for: None,
        missions: 1,
        patience: Duration::from_secs_f64(seconds + 150.0),
        log: true,
    };
    let natasha = std::thread::spawn(move || player::run(&config));
    let pump_until =
        |shell: &mut Shell, done: &dyn Fn(&mercs_coop::page::CommanderPage) -> bool| {
            let until = Instant::now() + Duration::from_secs(15);
            while Instant::now() < until {
                let page = crate::coop_host::with(|h| {
                    h.pump(shell, Instant::now());
                    h.page(shell)
                });
                if page.as_ref().is_some_and(done) {
                    return true;
                }
                std::thread::sleep(Duration::from_millis(20));
            }
            false
        };
    if !pump_until(&mut shell, &|p| !p.waiting.is_empty()) {
        println!("selftest-coop-launch: the player never arrived");
        crate::coop_host::with(crate::coop_host::Host::stop);
        return;
    }
    let key = crate::coop_host::with(|h| {
        let key = h.page(&shell)?.waiting.first()?.key;
        let lobby = h.lobby()?;
        lobby.admit(&mut shell, &key);
        lobby.assign(&mut shell, &key, spare);
        Some(key)
    });
    let Some(key) = key else {
        println!("selftest-coop-launch: nobody to admit");
        crate::coop_host::with(crate::coop_host::Host::stop);
        return;
    };
    let _ = pump_until(&mut shell, &|p| {
        p.lance
            .iter()
            .any(|r| r.key == Some(key) && r.row.ready && r.row.mech.is_some())
    });
    // The story contract, to its briefing.
    shell.select_tab(mercs_shell::Tab::Contracts);
    let story = match shell.view(&archive) {
        View::Contracts(board) => board.offers.iter().position(|o| !o.random && o.launchable),
        _ => None,
    };
    let Some(story) = story else {
        println!("selftest-coop-launch: no story contract offered");
        crate::coop_host::with(crate::coop_host::Host::stop);
        return;
    };
    shell.select_offer(story);
    shell.accept_offer(&archive);
    if shell.screen == mercs_shell::Screen::Departure {
        let _ = shell.depart(&archive);
        shell.finish_takeoff();
        shell.accept_offer(&archive);
    }
    if shell.screen != mercs_shell::Screen::Briefing {
        println!(
            "selftest-coop-launch: not at the briefing ({:?}): {:?}",
            shell.screen, shell.notice
        );
        crate::coop_host::with(crate::coop_host::Host::stop);
        return;
    }
    let check_listing = |present: bool| {
        if !rehearsal {
            return;
        }
        let directory = mercs_master::Master::new(&mercs_master::master_url()).unwrap();
        for attempt in 1..=3 {
            std::thread::sleep(Duration::from_secs(2));
            let rows = directory
                .list(&mercs_master::ListQuery {
                    mode: Some("coop".into()),
                    ..Default::default()
                })
                .unwrap();
            println!("review co-op check {present} attempt {attempt}");
            if if present {
                rows.servers.len() == 1 && rows.servers[0].locked
            } else {
                rows.servers.is_empty()
            } {
                return;
            }
        }
        panic!("loopback co-op listing transition timed out");
    };
    check_listing(true);
    // LAUNCH, as the briefing's button presses it.
    let effect = crate::coop_host::with(|h| h.launch(&mut shell, &archive));
    let flight = crate::coop_host::with(crate::coop_host::Host::take_flight);
    let (Effect::Launch(launch), Some(flight)) = (effect, flight) else {
        println!("selftest-coop-launch: no co-op launch: {:?}", shell.notice);
        crate::coop_host::with(crate::coop_host::Host::stop);
        return;
    };
    println!(
        "selftest-coop-launch: launched {} with lance {:?}",
        launch.scene,
        launch
            .lance
            .iter()
            .map(|s| s.person_name.as_str())
            .collect::<Vec<_>>()
    );
    check_listing(false);
    let mut event_loop = crate::event_loop_or_exit();
    let mut window: Option<Arc<Window>> = None;
    let extra = ["--net-seconds".to_owned(), format!("{seconds}")];
    let quit = fly_coop(
        &mut event_loop,
        &mut window,
        &archive,
        &path,
        &mut shell,
        &flight,
        &extra,
    );
    drop(window);
    println!(
        "selftest-coop-launch: flown (quit {quit}); the shell at {:?}, notice {:?}",
        shell.screen, shell.notice
    );
    let debrief = crate::coop_host::with(|h| h.debrief.clone());
    println!("selftest-coop-launch: the co-op debrief {debrief:?}");
    // The commander's debrief with its co-op panel.
    let host = std::cell::RefCell::new(ui::UiHost::new());
    host.borrow_mut().set_reference_height(theme::frame::HEIGHT);
    let size = (frame_width(), frame_height());
    let mut notice: Option<String> = None;
    let mut effect = None;
    let mut paint = None;
    for _ in 0..3 {
        let (painted, _) = host.borrow_mut().run(size, |context| {
            screens::draw(context, &mut shell, &archive, &mut notice, &mut effect);
        });
        paint = Some(painted);
    }
    let mut frame = Framebuffer::new(size.0, size.1);
    for texel in &mut frame.colour {
        *texel = palette::FIELD_BLACK.array();
    }
    if let Some(paint) = paint {
        paint.paint(&mut frame);
    }
    let shot = out.join("coop-launch-debrief.png");
    let png = mercs_render::png::encode_rgba(frame.width, frame.height, &frame.colour);
    match std::fs::write(&shot, png) {
        Ok(()) => println!("selftest-coop-launch: wrote {}", shot.display()),
        Err(error) => println!(
            "selftest-coop-launch: could not write {}: {error}",
            shot.display()
        ),
    }
    // The player told the same debrief, then gone.
    let _ = pump_until(&mut shell, &|p| {
        p.lance.iter().all(|r| !r.row.player || !r.row.connected)
    });
    if rehearsal {
        crate::coop_host::with(|host| host.pump(&mut shell, Instant::now()));
        check_listing(true);
    }
    crate::coop_host::with(crate::coop_host::Host::stop);
    check_listing(false);
    match natasha.join() {
        Ok(Ok(report)) => println!(
            "selftest-coop-launch: Natasha flew {} mission(s), debriefs {:?}",
            report.flights.len(),
            report.debriefs
        ),
        Ok(Err(error)) => println!("selftest-coop-launch: Natasha: {error}"),
        Err(_) => println!("selftest-coop-launch: Natasha's thread panicked"),
    }
}

/// **`--selftest-coop-page`: the commander's CO-OP tab as pictures** (ADR
/// 0222 §11), on the loopback: the tab before hosting, a headless player
/// waiting to join, the lance once admitted with an allowance and the
/// commander's line in the chat, and the ASSIGN MECH list open. The career,
/// its saves and both identities live under `MERCS_RENDER_OUT`; the lobby
/// binds a free loopback port; nothing of the player's own is read.
pub fn selftest_coop_page(bytes: &[u8]) {
    use mercs_coop::player::{self, PlayerConfig};
    let Ok(directory) = std::env::var("MERCS_RENDER_OUT") else {
        println!("selftest-coop-page: set MERCS_RENDER_OUT to a directory for the pictures");
        return;
    };
    let archive = match Archive::open(bytes.to_vec()) {
        Ok(archive) => archive,
        Err(error) => {
            println!("selftest-coop-page: {error}");
            return;
        }
    };
    let out = std::path::PathBuf::from(&directory);
    let root = out.join("coop-page-saves");
    let _ = std::fs::remove_dir_all(&root);
    let _ = std::fs::create_dir_all(&out);
    let mut shell = Shell::new(SaveStore::new(root));
    shell.new_career();
    shell.form.unit_name = "Hanson's Roughriders".into();
    shell.form.player_name = "Commander".into();
    shell.form.mode = Mode::MercenaryCommander;
    if !matches!(shell.found_company(&archive), Effect::Saved(_)) {
        println!(
            "selftest-coop-page: the career was not founded: {:?}",
            shell.notice
        );
        return;
    }
    shell.finish_cinematic();
    stand_up_a_lance(&mut shell);
    shell.select_tab(mercs_shell::Tab::Coop);
    let host = std::cell::RefCell::new(ui::UiHost::new());
    host.borrow_mut().set_reference_height(theme::frame::HEIGHT);
    // The touch shell's page (board 3) where `MERCS_TOUCH_SHELL` asks.
    host.borrow_mut().fit_touch_frame();
    let size = (frame_width(), frame_height());
    let mut notice: Option<String> = None;
    let hall = crate::hangar::build(bytes, &[]).unwrap_or_else(crate::hangar::Hangar::empty);
    let mut shoot = |name: &str, shell: &mut Shell| {
        let mut effect = None;
        let mut paint = None;
        let mut host = host.borrow_mut();
        for _ in 0..3 {
            let (painted, _) = host.run(size, |context| {
                context.data_mut(|d| d.insert_temp(egui::Id::new(screens::TITLE_STILL), true));
                screens::draw(context, shell, &archive, &mut notice, &mut effect);
            });
            paint = Some(painted);
        }
        let mut frame = Framebuffer::new(size.0, size.1);
        for texel in &mut frame.colour {
            *texel = palette::FIELD_BLACK.array();
        }
        crate::hangar::compose(&hall, &mut frame, 0.35);
        if let Some(paint) = paint {
            paint.paint(&mut frame);
        }
        let path = out.join(format!("coop-page-{name}.png"));
        let png = mercs_render::png::encode_rgba(frame.width, frame.height, &frame.colour);
        match std::fs::write(&path, png) {
            Ok(()) => println!("selftest-coop-page: wrote {}", path.display()),
            Err(error) => println!(
                "selftest-coop-page: could not write {}: {error}",
                path.display()
            ),
        }
    };
    // The picker over a stand-in machine's addresses (nothing is looked
    // for, nothing remembered): every address, then one picked.
    let lan: std::net::IpAddr = std::net::Ipv4Addr::new(192, 168, 7, 32).into();
    let hamachi: std::net::IpAddr = std::net::Ipv4Addr::new(25, 4, 5, 6).into();
    crate::coop_host::with(|h| {
        h.set_found(vec![lan, hamachi]);
        h.set_picked(crate::coop_host::Listen::Every);
    });
    shoot("off", &mut shell);
    crate::coop_host::with(|h| h.set_picked(crate::coop_host::Listen::One(lan)));
    shoot("off-one", &mut shell);
    crate::coop_host::with(|h| h.set_picked(crate::coop_host::Listen::Every));
    let commander =
        match mercs_net::identity::Identity::load_or_create(&out.join("coop-page-commander.key")) {
            Ok(identity) => identity.public_key(),
            Err(error) => {
                println!("selftest-coop-page: an identity: {error}");
                return;
            }
        };
    let loopback = std::net::SocketAddr::from(([127, 0, 0, 1], 0));
    let started = crate::coop_host::with(|h| h.start_at(&shell, bytes, loopback, commander));
    let at = match started {
        Ok(at) => at,
        Err(why) => {
            println!("selftest-coop-page: the lobby: {why}");
            return;
        }
    };
    let fingerprint = crate::coop_host::with(|h| h.lobby().map(|l| l.fingerprint()));
    let config = PlayerConfig {
        lobby: at,
        fingerprint,
        name: "Natasha".into(),
        identity: out.join("coop-page-natasha.key"),
        prj_hash: mercs_server::archive_hash(bytes),
        build: mercs_server::host::BUILD.to_owned(),
        password: None,
        archive: std::sync::Arc::new(Vec::new()),
        flight: None,
        seconds: 1.0,
        refit: Vec::new(),
        ask_for: None,
        missions: 1,
        patience: Duration::from_secs(20),
        log: true,
    };
    let natasha = std::thread::spawn(move || player::run(&config));
    let pump_until =
        |shell: &mut Shell, done: &dyn Fn(&mercs_coop::page::CommanderPage) -> bool| {
            let until = Instant::now() + Duration::from_secs(10);
            while Instant::now() < until {
                let page = crate::coop_host::with(|h| {
                    h.pump(shell, Instant::now());
                    h.page(shell)
                });
                if page.as_ref().is_some_and(done) {
                    return true;
                }
                std::thread::sleep(Duration::from_millis(20));
            }
            false
        };
    if !pump_until(&mut shell, &|p| !p.waiting.is_empty()) {
        println!("selftest-coop-page: the player never arrived");
    }
    shoot("waiting", &mut shell);
    let key = crate::coop_host::with(|h| {
        let page = h.page(&shell)?;
        let key = page.waiting.first()?.key;
        let lobby = h.lobby()?;
        lobby.admit(&mut shell, &key);
        for _ in 0..3 {
            let allowance = lobby
                .page(&shell)
                .lance
                .iter()
                .find(|r| r.key == Some(key))
                .and_then(|r| r.allowance)?;
            let up = mercs_coop::page::step_allowance(allowance, true);
            lobby.set_allowance(&mut shell, &key, up);
        }
        lobby.say(&shell, "Form on me at the ridge.");
        Some(key)
    });
    let Some(key) = key else {
        println!("selftest-coop-page: nobody to admit");
        crate::coop_host::with(crate::coop_host::Host::stop);
        return;
    };
    let _ = pump_until(&mut shell, &|p| {
        p.lance.iter().any(|r| r.key == Some(key) && r.row.ready)
    });
    // **A second player in this client**, whose own page of the lobby is a
    // picture too (`MERCS_NET_IDENTITY`, a file of the run's own): the
    // company has no Mech for either, so both fly the loan (ADR 0332).
    let mut player_page = Shell::new(SaveStore::new(out.join("coop-page-player-saves")));
    if std::env::var_os("MERCS_NET_IDENTITY").is_some() {
        crate::net_shell::NO_FILE.store(true, std::sync::atomic::Ordering::Relaxed);
        let nobody = std::net::UdpSocket::bind("127.0.0.1:0").expect("a loopback socket");
        let quiet = mercs_net::discovery::BrowserOptions {
            targets: vec![nobody.local_addr().expect("its address")],
            ..mercs_net::discovery::BrowserOptions::default()
        };
        crate::net_shell::with(|page| page.open_at(bytes, quiet));
        let hash = mercs_server::archive_hash(bytes);
        crate::coop_remote::with(|l| l.join(&at.to_string(), "Holt", hash, ""));
        let told = || {
            crate::coop_remote::with(|l| {
                l.pump(Instant::now());
                l.remote().is_some_and(|r| r.state().is_some())
            })
        };
        let _ = pump_until(&mut shell, &|p| {
            told();
            !p.waiting.is_empty()
        });
        crate::coop_host::with(|h| {
            if let Some(holt) = h
                .page(&shell)
                .and_then(|p| p.waiting.first().map(|w| w.key))
                && let Some(lobby) = h.lobby()
            {
                lobby.admit(&mut shell, &holt);
            }
        });
        let _ = pump_until(&mut shell, &|_| told());
        shoot("guest", &mut player_page);
    }
    shoot("lance", &mut shell);
    crate::coop_host::with(|h| h.assigning = Some(key));
    shoot("assign", &mut shell);
    // **A last chance launched and called off** (ADR 0327): the commander's
    // page and the second player's, both still in the lobby.
    if std::env::var_os("MERCS_NET_IDENTITY").is_some()
        && let Ok(chance) = mercs_campaign::progression::load_definition("gra4cam1", &archive)
        && let Some(career) = &mut shell.career
    {
        career.deployment.dock();
        let _ = career.deployment.depart(chance.definition.clone());
        shell.contract = Some(chance);
        let called_off = crate::coop_host::with(|h| {
            h.assigning = None;
            let _ = h.launch(&mut shell, &archive);
            let _ = h.take_flight();
            h.finish(&mut shell)
        });
        println!("selftest-coop-page: called off: {called_off:?}");
        let _ = pump_until(&mut shell, &|_| {
            crate::coop_remote::with(|l| {
                l.pump(Instant::now());
                l.remote().is_some_and(|r| r.called_off())
            })
        });
        let _ = crate::net_shell::take_join();
        shoot("called-off-guest", &mut player_page);
        shell.select_tab(mercs_shell::Tab::Coop);
        shoot("called-off", &mut shell);
    }
    // `MERCS_COOP_STAY_HOSTING=1`: the run ends still hosting, as a player
    // closing the game does (the owner's first flight's crash).
    if std::env::var("MERCS_COOP_STAY_HOSTING").is_err() {
        crate::coop_host::with(crate::coop_host::Host::stop);
    }
    match natasha.join() {
        Ok(Ok(report)) => println!(
            "selftest-coop-page: Natasha crew {:?}, {} states, chat {:?}",
            report.crew, report.states, report.chat
        ),
        Ok(Err(error)) => println!("selftest-coop-page: Natasha: {error}"),
        Err(_) => println!("selftest-coop-page: Natasha's thread panicked"),
    }
}

pub fn selftest_net_shell(bytes: &[u8]) {
    use mercs_net::discovery::{BrowserOptions, LanResponder, ResponderOptions, ServerInfo};
    let Ok(directory) = std::env::var("MERCS_RENDER_OUT") else {
        println!("selftest-net-shell: set MERCS_RENDER_OUT to a directory for the pictures");
        return;
    };
    let archive = match Archive::open(bytes.to_vec()) {
        Ok(archive) => archive,
        Err(error) => {
            println!("selftest-net-shell: {error}");
            return;
        }
    };
    let root =
        std::env::temp_dir().join(format!("mercs-net-shell-selftest-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let mut shell = Shell::new(SaveStore::new(root.clone()));
    // Its pad and keys press the stars: the player's own file is left alone.
    crate::net_shell::NO_FILE.store(true, std::sync::atomic::Ordering::Relaxed);
    let host = std::cell::RefCell::new(ui::UiHost::new());
    host.borrow_mut().set_reference_height(theme::frame::HEIGHT);
    // The touch shell's frame where `MERCS_TOUCH_SHELL` asks, as the other
    // harnesses take it: without it this page's touch stills were the
    // desktop layout shrunk to the phone's frame (item 31).
    host.borrow_mut().fit_touch_frame();
    let size = (frame_width(), frame_height());
    let _ = std::fs::create_dir_all(&directory);
    let mut notice: Option<String> = None;
    let hall = crate::hangar::build(bytes, &[]).unwrap_or_else(crate::hangar::Hangar::empty);
    // The focus ring, drawn once the pad or the keys have moved the focus.
    let ring = std::cell::Cell::new(false);
    let mut shoot = |name: &str, shell: &mut Shell| {
        let mut effect = None;
        let mut paint = None;
        let mut host = host.borrow_mut();
        for _ in 0..3 {
            let (painted, _) = host.run(size, |context| {
                context.data_mut(|d| d.insert_temp(egui::Id::new(screens::TITLE_STILL), true));
                screens::draw(context, shell, &archive, &mut notice, &mut effect);
                if ring.get() {
                    ui::draw_focus_ring(context);
                }
            });
            paint = Some(painted);
        }
        let mut frame = Framebuffer::new(size.0, size.1);
        for texel in &mut frame.colour {
            *texel = palette::FIELD_BLACK.array();
        }
        crate::hangar::compose(&hall, &mut frame, 0.35);
        if let Some(paint) = paint {
            paint.paint(&mut frame);
        }
        let path = std::path::Path::new(&directory).join(format!("net-shell-{name}.png"));
        let png = mercs_render::png::encode_rgba(frame.width, frame.height, &frame.colour);
        match std::fs::write(&path, png) {
            Ok(()) => println!("selftest-net-shell: wrote {}", path.display()),
            Err(error) => println!(
                "selftest-net-shell: could not write {}: {error}",
                path.display()
            ),
        }
    };
    // A loopback address nobody answers: the page with nothing found.
    let nobody = std::net::UdpSocket::bind("127.0.0.1:0").expect("a loopback socket");
    let quiet = BrowserOptions {
        targets: vec![nobody.local_addr().expect("its address")],
        ..BrowserOptions::default()
    };
    crate::net_shell::with(|page| page.open_at(bytes, quiet));
    shoot("empty", &mut shell);
    crate::net_shell::with(crate::net_shell::Page::close);
    // A responder on the loopback, as a server's on the LAN answers.
    let responder = LanResponder::start(
        ResponderOptions {
            port: 0,
            ipv4: std::net::Ipv4Addr::LOCALHOST,
            ipv6: false,
            ipv6_addr: std::net::Ipv6Addr::LOCALHOST,
            answer_anyone: false,
        },
        ServerInfo {
            name: "Hanson's Roughriders".to_owned(),
            map: "FRE2".to_owned(),
            mode: 0,
            players: 2,
            slots: 8,
            rules: "Enhanced".to_owned(),
            protocol: mercs_net::msg::PROTOCOL_VERSION,
            build: mercs_net::BUILD.to_owned(),
            game_port: mercs_net::discovery::GAME_PORT,
            fingerprint: [7; 32],
            ..ServerInfo::default()
        }
        .bound_at(std::net::Ipv4Addr::LOCALHOST.into()),
    )
    .expect("a loopback responder");
    let at = std::net::SocketAddr::from(([127, 0, 0, 1], responder.port()));
    let found = BrowserOptions {
        targets: vec![at],
        ..BrowserOptions::default()
    };
    crate::net_shell::with(|page| page.open_at(bytes, found));
    let started = std::time::Instant::now();
    while crate::net_shell::with(|page| {
        page.tick();
        page.servers.is_empty()
    }) && started.elapsed() < std::time::Duration::from_secs(5)
    {
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    let picked = crate::net_shell::with(|page| {
        let first = page.servers.first().map(|s| s.game_addr);
        if let Some(first) = first {
            page.select(crate::net_shell::Pick::Lan(first));
        }
        page.mech = page
            .mechs
            .iter()
            .position(|m| m.configuration == "tbr00std")
            .unwrap_or(0);
        first
    });
    println!(
        "selftest-net-shell: found {picked:?} in {:.0} ms",
        started.elapsed().as_secs_f64() * 1000.0
    );
    shoot("found", &mut shell);
    // **A custom design preferred** (protocol 30): the game's row says
    // what its LAN reply says, STOCK ONLY, then CUSTOM ALLOWED once the
    // server seats designs.
    screens::design_bay::review_network(&archive, Some("tbr00std"));
    shoot("found-stock-only", &mut shell);
    responder.set_info(ServerInfo {
        custom_designs: true,
        ..responder.info()
    });
    crate::net_shell::with(|page| {
        page.servers.clear();
    });
    let asked = std::time::Instant::now();
    while crate::net_shell::with(|page| {
        page.tick();
        !page.servers.iter().any(|s| s.info.custom_designs)
    }) && asked.elapsed() < std::time::Duration::from_secs(5)
    {
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    crate::net_shell::with(|page| {
        if let Some(first) = page.servers.first().map(|s| s.game_addr) {
            page.select(crate::net_shell::Pick::Lan(first));
        }
    });
    shoot("found-custom-allowed", &mut shell);
    screens::design_bay::review_network(&archive, None);
    // **A game that bars Clan Mechs and technology** (ADR 0296): its row
    // says NO CLAN beside its rules, and the Mech selector opened for it
    // shows the Clan's unavailable; then the game allows them again.
    for barred in [true, false] {
        responder.set_info(ServerInfo {
            no_clan: barred,
            ..responder.info()
        });
        crate::net_shell::with(|page| page.servers.clear());
        let asked = std::time::Instant::now();
        while crate::net_shell::with(|page| {
            page.tick();
            !page.servers.iter().any(|s| s.info.no_clan == barred)
        }) && asked.elapsed() < std::time::Duration::from_secs(5)
        {
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        crate::net_shell::with(|page| {
            if let Some(first) = page.servers.first().map(|s| s.game_addr) {
                page.select(crate::net_shell::Pick::Lan(first));
            }
        });
        if barred {
            shoot("found-no-clan", &mut shell);
            crate::net_shell::with(|page| {
                let code = page
                    .asked_mech()
                    .map_or_else(String::new, |m| m.configuration.clone());
                screens::net_page::open_selector(page, &code, &archive, false);
            });
            shoot("picker-no-clan", &mut shell);
            screens::design_bay::back();
        }
    }
    // A direct connect: an address typed gives the picked game way.
    crate::net_shell::with(|page| {
        page.address = "192.168.7.32".to_owned();
        page.typed_address();
        page.name = "Hanson".to_owned();
    });
    // On touch the callsign and the two fields are the bar's fifth tab.
    let connect_tab = |open: bool| {
        host.borrow().context().data_mut(|d| {
            d.insert_temp(egui::Id::new("net-touch-connect"), open);
        });
    };
    connect_tab(true);
    shoot("connect", &mut shell);
    connect_tab(false);
    // A refusal, as the page tells it once a join comes back.
    crate::net_shell::with(|page| {
        page.returned(Some(crate::net_play::refusal_notice(
            &mercs_net::msg::Refusal {
                reason: mercs_net::msg::RefuseReason::BadName,
                detail: "Hanson is taken".to_owned(),
            },
            true,
        )));
    });
    shoot("refusal", &mut shell);
    // A pad's step or a key, pressed on the page and run once: where the
    // focus rests after, in points.
    let nudge = |press: Nudge, shell: &mut Shell| {
        let mut effect = None;
        let mut said = None;
        let mut host = host.borrow_mut();
        match press {
            Nudge::Pad(step) => host.push_pad_step(step),
            Nudge::Key(key) => host.push_key(key),
            Nudge::Unfocus => {}
        }
        ring.set(!matches!(press, Nudge::Unfocus));
        let mut at = None;
        for _ in 0..2 {
            let _ = host.run(size, |context| {
                context.data_mut(|d| d.insert_temp(egui::Id::new(screens::TITLE_STILL), true));
                if matches!(press, Nudge::Unfocus) {
                    context.memory_mut(|m| {
                        if let Some(id) = m.focused() {
                            m.surrender_focus(id);
                        }
                    });
                }
                screens::draw(context, shell, &archive, &mut said, &mut effect);
                at = context
                    .memory(egui::Memory::focused)
                    .and_then(|id| context.read_response(id))
                    .map(|r| r.rect);
            });
        }
        at
    };
    let walked = selftest_net_browser(
        &mut |name, shell| shoot(name, shell),
        &mut |press, shell| nudge(press, shell),
        &mut shell,
    );
    selftest_net_join(
        bytes,
        &archive,
        &mut |name, shell| shoot(name, shell),
        &mut shell,
    );
    // **REPORT A PROBLEM with a relay configured** (go-live plan, section 16):
    // the form over the Options page, a stand-in's address and a small zip.
    // Nothing is sent: the still is of the form before SEND.
    let zip = root.join("report-20261208-120000.zip");
    let _ = std::fs::create_dir_all(&root);
    let _ = std::fs::write(&zip, vec![0x50u8; 38_400]);
    crate::reporting::relay::open(&zip, "http://127.0.0.1:8791".to_owned());
    crate::reporting::relay::with(|form| {
        form.title = "The game froze when the dropship landed".to_owned();
        form.text =
            "Second mission of the career, Enhanced rules.\nIt froze for a minute, then closed."
                .to_owned();
    });
    shell.open_options();
    shoot("report-form", &mut shell);
    crate::reporting::relay::close();
    crate::net_shell::with(crate::net_shell::Page::close);
    drop(responder);
    let _ = std::fs::remove_dir_all(&root);
    if walked {
        println!("selftest-net-shell: ok");
    } else {
        println!("selftest-net-shell: failed");
    }
}

/// **The join's states as stills** (item 31, beside the design's Net
/// board): a failure with the troubleshooter open, a design the join
/// carried and the server refused (stock only, and against the lab's rules;
/// protocol 30), and the seat a server offers for review, the same Mech
/// as asked for and another. The seat is a real one: a match host on the
/// loopback, joined by the page's own JOIN, declined after its still. That
/// part writes the run's certificate book and identity, so it is taken only
/// where `MERCS_NET_IDENTITY` names a disposable one.
fn selftest_net_join(
    bytes: &[u8],
    archive: &Archive,
    shoot: &mut dyn FnMut(&str, &mut Shell),
    shell: &mut Shell,
) {
    use crate::net_diagnosis::{Phase, Reason};
    let nobody = std::net::UdpSocket::bind("127.0.0.1:0").ok();
    let quiet = || mercs_net::discovery::BrowserOptions {
        targets: nobody.iter().filter_map(|s| s.local_addr().ok()).collect(),
        ..mercs_net::discovery::BrowserOptions::default()
    };
    let reopen = || {
        // The pad's and the keys' presses before this may have opened the
        // working copy over the page: each still starts from the page.
        screens::design_bay::review_close();
        crate::net_shell::with(|page| {
            page.close();
            page.open_at(bytes, quiet());
            page.name = "Hanson".to_owned();
            page.address = "192.168.7.32:47100".to_owned();
            page.typed_address();
            page.mech = page
                .mechs
                .iter()
                .position(|m| m.configuration == "tbr00std")
                .unwrap_or(0);
        });
    };
    reopen();
    crate::net_shell::with(|page| {
        page.returned(Some(
            crate::net_notice::Notice::new(
                "Could not reach the server",
                ["Connecting to 192.168.7.32:47100: timed out.".to_owned()],
            )
            .because(Phase::Connecting, Reason::NoReply)
            .timed(Phase::Seat, Duration::from_millis(10_200)),
        ));
        page.troubleshoot(true);
    });
    shoot("join-troubleshooter", shell);
    reopen();
    // **The design the join carried, refused** (protocol 30): by a server
    // that flies stock only, and by one that judged it against the
    // Mechlab's rules, each in the server's words.
    screens::design_bay::review_network(archive, Some("tbr00std"));
    for (name, why) in [
        ("join-design-stock-only", screens::net_page::STOCK_ONLY),
        ("join-design-refused", "Design exceeds the chassis tonnage."),
    ] {
        crate::net_shell::with(|page| {
            page.returned(Some(crate::net_play::refusal_notice(
                &mercs_net::msg::Refusal {
                    reason: mercs_net::msg::RefuseReason::Design,
                    detail: why.to_owned(),
                },
                true,
            )));
        });
        shoot(name, shell);
        crate::net_shell::with(|page| page.dismiss_refusal());
    }
    // **Clan technology barred** (ADR 0296): a stock Timber Wolf, and an
    // Inner Sphere design with a Clan part, each refused in the server's
    // sentence.
    let no_clan = mercs_server::design::NO_CLAN;
    for (name, mech, design, why) in [
        (
            "join-clan-refused",
            "tbr00std",
            false,
            format!("{no_clan}, and TBR00STD is a Clan Mech."),
        ),
        (
            "join-clan-part-refused",
            "cat00std",
            true,
            format!("{no_clan}, and CAT00STD mounts Clan ER large laser."),
        ),
    ] {
        crate::net_shell::with(|page| {
            if let Some(at) = page.mechs.iter().position(|m| m.configuration == mech) {
                page.mech = at;
            }
        });
        screens::design_bay::review_network(archive, design.then_some(mech));
        crate::net_shell::with(|page| {
            page.returned(Some(crate::net_play::refusal_notice(
                &mercs_net::msg::Refusal {
                    reason: mercs_net::msg::RefuseReason::Design,
                    detail: why,
                },
                true,
            )));
        });
        shoot(name, shell);
        crate::net_shell::with(|page| page.dismiss_refusal());
    }
    screens::design_bay::review_network(archive, None);
    if std::env::var_os("MERCS_NET_IDENTITY").is_none() {
        println!(
            "selftest-net-shell: no MERCS_NET_IDENTITY: the seat review's stills are left out"
        );
        return;
    }
    for (name, mech) in [
        ("join-seat-other", "tbr00std"),
        ("join-seat-asked", "cat00std"),
    ] {
        reopen();
        match crate::net_play::review_offer(bytes, mech) {
            Ok(host) => {
                shoot(name, shell);
                crate::net_shell::with(|page| {
                    page.decline_seat();
                });
                host.stop();
                let _ = host.join();
            }
            Err(why) => println!("selftest-net-shell: {name}: {why}"),
        }
    }
    reopen();
}

/// What `--selftest-net-shell` presses on the page: a pad's step, a key,
/// or the focus let go.
#[derive(Clone, Copy)]
enum Nudge {
    Pad(crate::pad_bindings::MenuNav),
    Key(egui::Key),
    Unfocus,
}

/// **The MULTIPLAYER page's internet list as pictures** (ADR 0158), the
/// page already open with the loopback's LAN game found: the master's list
/// (a game on another version, one nobody reaches), a filter applied, the
/// master unreachable, the favourites and the recent servers. The master
/// is a stand-in ([`crate::net_browser::stand_in`]); nothing leaves the
/// loopback.
fn selftest_net_browser(
    shoot: &mut dyn FnMut(&str, &mut Shell),
    nudge: &mut dyn FnMut(Nudge, &mut Shell) -> Option<egui::Rect>,
    shell: &mut Shell,
) -> bool {
    use crate::net_browser::{Filters, Listed, Saved, listing_version};
    use crate::net_shell::{List, Pick};
    let listed = |name: &str, map: &str, players: u8, slots: u8, last: u8| Listed {
        id: format!("{last:032x}"),
        name: name.to_owned(),
        endpoint: format!("203.0.113.{last}:47100"),
        mode: "melee".to_owned(),
        map: map.to_owned(),
        slots,
        players,
        rules: "enhanced".to_owned(),
        version: listing_version(),
        fingerprint: [last; 32],
        state: "playing".to_owned(),
        region: Some("OC".to_owned()),
        unreached: false,
        locked: false,
    };
    let mut old = listed("Kell Hounds", "LUTHIEN", 5, 8, 21);
    old.version = "0.1.0-p21-4f2a9c1e07".to_owned();
    old.region = Some("NA".to_owned());
    let mut quiet = listed("Gray Death Legion", "FRE2", 4, 8, 22);
    quiet.unreached = true;
    quiet.region = Some("EU".to_owned());
    let mut classic = listed("Eridani Light Horse", "PIX1", 3, 4, 23);
    classic.rules = "classic".to_owned();
    classic.endpoint = "[2001:db8::23]:47100".to_owned();
    let mut full = listed("Wolf's Dragoons", "FRE2", 8, 8, 24);
    full.region = Some("NA".to_owned());
    // A co-op lobby of the master's list (ADR 0222): a contract's scene, one
    // pilot of the four wanted, a lock.
    let mut lobby = listed("Hanson's Roughriders co-op", "sig2scn1", 1, 4, 25);
    lobby.mode = "coop".to_owned();
    lobby.state = "lobby".to_owned();
    lobby.locked = true;
    lobby.region = Some("EU".to_owned());
    let rows = vec![
        listed("Snord's Irregulars", "FRE2", 2, 8, 20),
        old,
        quiet,
        classic,
        full,
        lobby,
    ];
    let master = match crate::net_browser::stand_in(&rows) {
        Ok(master) => master,
        Err(e) => {
            println!("selftest-net-shell: the stand-in master: {e}");
            return false;
        }
    };
    let wait = |what: &str| {
        let started = std::time::Instant::now();
        while crate::net_shell::with(|page| {
            page.tick();
            page.internet.in_flight.is_some() || page.internet.last.is_none()
        }) && started.elapsed() < std::time::Duration::from_secs(15)
        {
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        crate::net_shell::with(|page| {
            println!(
                "selftest-net-shell: {what}: {} row(s) listed, {} shown, error {:?}, {} request(s)",
                page.internet.rows.len(),
                page.listed().len(),
                page.internet.error(),
                page.internet.sent
            );
        });
    };
    // The master's list, every version shown: one refuses this build, one
    // nobody reaches.
    crate::net_shell::with(|page| {
        page.refusal = None;
        page.address.clear();
        page.internet = master.internet();
        page.filters = Filters {
            this_version: false,
            ..Filters::default()
        };
        page.show(List::Internet);
        page.scroll_to_list = true;
    });
    wait("internet");
    crate::net_shell::with(|page| {
        let snord = page
            .listed()
            .into_iter()
            .find(|r| r.name.starts_with("Snord"))
            .map(|r| r.id);
        if let Some(id) = snord {
            page.select(Pick::Listed(id));
        }
    });
    shoot("internet", shell);
    // The co-op lobby picked: its lock asks for the password before JOIN CO-OP.
    crate::net_shell::with(|page| {
        let lobby = page
            .listed()
            .into_iter()
            .find(|r| r.is_coop())
            .map(|r| r.id);
        if let Some(id) = lobby {
            page.select(Pick::Listed(id));
        }
    });
    // Narrowed by the MODE chip to the co-op lobbies, so its row is on the page.
    crate::net_shell::with(|page| page.filters.mode = Some("coop".to_owned()));
    for _ in 0..3 {
        crate::net_shell::with(crate::net_shell::Page::tick);
    }
    shoot("internet-coop", shell);
    crate::net_shell::with(|page| page.filters.mode = None);
    crate::net_shell::with(|page| {
        let snord = page
            .listed()
            .into_iter()
            .find(|r| r.name.starts_with("Snord"))
            .map(|r| r.id);
        if let Some(id) = snord {
            page.select(Pick::Listed(id));
        }
    });
    // **The star by the pad and by the keys** (round eight; the owner's
    // round-seven flight: "the star works with the mouse only"): the pad
    // steps down to a game's row, Right to its star and A stars it; then
    // the keys, Tab to the next row and its star, and Space.
    // A game's row is most of the right column wide and two lines high;
    // its star is the one square control that small (Layout B's sizes, on
    // the desktop's frame and the touch frame).
    // (A row is 44 board pixels high on the desktop, 79 points, where a
    // field is 58; on the touch frame it is 56.)
    let tall = if crate::ui::touch::touch_shell() {
        54.0
    } else {
        70.0
    };
    let row = |at: Option<egui::Rect>| at.is_some_and(|r| r.width() > 300.0 && r.height() >= tall);
    let star = |at: Option<egui::Rect>| {
        at.is_some_and(|r| {
            (r.width() - r.height()).abs() < 1.0 && (28.0..=60.0).contains(&r.width())
        })
    };
    let mut at = nudge(Nudge::Pad(crate::pad_bindings::MenuNav::Down), shell);
    let mut steps = 1;
    while !row(at) && steps < 24 {
        at = nudge(Nudge::Pad(crate::pad_bindings::MenuNav::Down), shell);
        steps += 1;
    }
    println!("selftest-net-shell: the pad's Down x{steps}: the focus at {at:?}");
    let on_star = nudge(Nudge::Pad(crate::pad_bindings::MenuNav::Right), shell);
    println!(
        "selftest-net-shell: the pad's Right: the focus at {on_star:?} (a star: {})",
        star(on_star)
    );
    let _ = nudge(Nudge::Pad(crate::pad_bindings::MenuNav::Accept), shell);
    let starred = || {
        crate::net_shell::with(|page| {
            page.favourites
                .iter()
                .map(|f| f.name.clone())
                .collect::<Vec<_>>()
        })
    };
    println!(
        "selftest-net-shell: the pad's A: favourites {:?}",
        starred()
    );
    // **The walk is the harness's own check** (item 31): Batch 4's stills
    // showed the pad landing on MECHLAB and nothing said so.
    let by_pad = star(on_star) && !starred().is_empty();
    shoot("internet-star-pad", shell);
    let next = nudge(Nudge::Key(egui::Key::Tab), shell);
    let next_star = nudge(Nudge::Key(egui::Key::Tab), shell);
    println!(
        "selftest-net-shell: the keys' Tab: the next row at {next:?} (a row: {}), Tab: {next_star:?} (a star: {})",
        row(next),
        star(next_star)
    );
    let _ = nudge(Nudge::Key(egui::Key::Space), shell);
    println!(
        "selftest-net-shell: the keys' Space: favourites {:?}",
        starred()
    );
    let by_keys = star(next_star) && starred().len() == 2;
    shoot("internet-star-keys", shell);
    let _ = nudge(Nudge::Unfocus, shell);
    // Filters: FRE2, not full, this version only.
    crate::net_shell::with(|page| {
        page.filters = Filters {
            map: Some("FRE2".to_owned()),
            not_full: true,
            ..Filters::default()
        };
    });
    for _ in 0..3 {
        crate::net_shell::with(crate::net_shell::Page::tick);
    }
    crate::net_shell::with(|page| {
        println!(
            "selftest-net-shell: filtered: {} shown",
            page.listed().len()
        );
    });
    shoot("internet-filter", shell);
    // Touch: the filters popped out from their one button.
    crate::net_shell::with(|page| page.filters_open = true);
    shoot("internet-filters-open", shell);
    crate::net_shell::with(|page| page.filters_open = false);
    // What the stand-in master was asked (the filters ride the query).
    for query in master.queries() {
        println!("selftest-net-shell: the master was asked ?{query}");
    }
    // The favourites: one the master lists now (its live entry), the LAN's
    // game, and one listed nowhere (joined where it was kept).
    crate::net_shell::with(|page| {
        page.favourites.clear();
        page.recent.clear();
        page.star_quietly(Saved {
            address: "203.0.113.99:47100".to_owned(),
            fingerprint: Some([20; 32]),
            name: "Snord's Irregulars".to_owned(),
        });
        if let Some(lan) = page.servers.first() {
            let saved = Saved {
                address: lan.join_addresses()[0].to_string(),
                fingerprint: Some(lan.info.fingerprint),
                name: lan.info.name.clone(),
            };
            page.star_quietly(saved);
        }
        page.star_quietly(Saved {
            address: "mercs.example.net:47100".to_owned(),
            fingerprint: Some([0x5a; 32]),
            name: "Northwind Highlanders".to_owned(),
        });
        page.show(List::Favourites);
        let first = page.favourites.first().cloned();
        if let Some(first) = first {
            page.select(Pick::Saved(first));
        }
    });
    for _ in 0..3 {
        crate::net_shell::with(crate::net_shell::Page::tick);
    }
    shoot("favourites", shell);
    // The recent servers: a game the master listed, a direct connect and
    // a LAN game, newest first.
    crate::net_shell::with(|page| {
        for saved in [
            Saved {
                address: "192.168.7.32".to_owned(),
                fingerprint: None,
                name: "192.168.7.32".to_owned(),
            },
            Saved {
                address: "[2001:db8::23]:47100".to_owned(),
                fingerprint: Some([23; 32]),
                name: "Eridani Light Horse".to_owned(),
            },
            Saved {
                address: "203.0.113.20:47100".to_owned(),
                fingerprint: Some([20; 32]),
                name: "Snord's Irregulars".to_owned(),
            },
        ] {
            crate::net_browser::remember(&mut page.recent, saved);
        }
        page.show(List::Recent);
    });
    shoot("recent", shell);
    // The master unreachable: today's normal state (it is not live yet).
    let gone = crate::net_browser::stand_in_unreachable();
    crate::net_shell::with(|page| {
        page.internet = gone;
        page.show(List::Internet);
        page.filters = Filters::default();
    });
    wait("unreachable");
    shoot("internet-unreachable", shell);
    // The favourites with no master: still joinable where they were kept.
    crate::net_shell::with(|page| page.show(List::Favourites));
    for _ in 0..3 {
        crate::net_shell::with(crate::net_shell::Page::tick);
    }
    shoot("favourites-no-master", shell);
    crate::net_shell::with(|page| {
        page.scroll_to_list = false;
        page.favourites.clear();
        page.recent.clear();
    });
    drop(master);
    if !by_pad {
        println!("selftest-net-shell: FAILED: the pad did not reach and press a game's star");
    }
    if !by_keys {
        println!(
            "selftest-net-shell: FAILED: the keys did not reach and press a second game's star"
        );
    }
    by_pad && by_keys
}

pub(crate) use crate::machine::paths::{data_dir, env_path};

/// The campaign's own loop flown once with nobody at the controls: a
/// career founded, the story contract accepted, a mission launched into
/// the window, left through the ending hold, and the debrief drawn in the
/// shell that takes the window back.
///
/// **The third campaign flight reported that a finished mission locked
/// up**, and nothing here could be seen without a pilot: the handover of
/// one window between two `ApplicationHandler`s across three
/// `run_app_on_demand` calls is the part that has no test, and a mission
/// that has to be won first is not a test. So the flight is armed as
/// already over — [`Flight::over_since`] set at the start — and the
/// mission's loop is expected to leave on its own after
/// [`ENDING_HOLD`], through the same arm a won mission takes.
///
/// It opens a real window, which is the point; `MERCS_RENDER_OUT` takes a
/// picture of the shell before the launch and of the debrief after it.
/// Put two more Mechs and two more pilots in the founded career, so the walk
/// flies a **lance** rather than a commander alone.
///
/// **This is the self-test setting up its subject, not the shell doing
/// anything.** A new career owns one Mech and one person, so a launch out of it
/// carries an empty `Launch::lance` and exercises none of the spawn — which is
/// exactly how the lance stand-in survived being looked at for as long as it
/// did. The crew and the hangar are given members here directly, because the
/// paths that would earn them in play are the store and the personnel screen
/// and neither is this test's subject.
fn stand_up_a_lance(shell: &mut Shell) {
    let Some(career) = shell.career.as_mut() else {
        return;
    };
    let Some(pattern) = career.hangar.first().cloned() else {
        return;
    };
    for wing in 0..2 {
        let mech_identity = career.allocate_identity();
        let mut mech = pattern.clone();
        mech.identity = Some(mech_identity);
        mech.assigned_crew = None;
        career.hangar.push(mech);

        let person_identity = career.allocate_identity();
        career.crew.push(mercs_campaign::career::Person {
            resource: None,
            name: format!("Wing {}", wing + 1),
            identity: Some(person_identity),
            assigned_mech: Some(mech_identity),
            attributes: [-1; mercs_campaign::career::ATTRIBUTE_SLOTS],
            salary: 0,
            text_a: String::new(),
            text_b: String::new(),
            biography: String::new(),
            is_player: false,
        });
        if let Some(seated) = career
            .hangar
            .iter_mut()
            .find(|m| m.identity == Some(mech_identity))
        {
            seated.assigned_crew = Some(person_identity);
        }
    }
    println!(
        "selftest-campaign: the career carries {} Mechs and {} crew, so the launch \
         should seat a lance",
        career.hangar.len(),
        career.crew.len()
    );
}

/// **`--make-save <slot>`: a career part-way through the campaign, with money,
/// written where the shell will find it.**
///
/// This exists to make a flight cheap to set up. Everything the campaign asks a
/// player to do before there is anything interesting to fly — found a company,
/// take a contract, come back, settle, take the next one — takes minutes each
/// time, and a fault in the lance or the store or the debrief is not reachable
/// until they are done. So this does them, through the shell's own paths, and
/// saves the result.
///
/// # It is a real save and not a fabricated one
///
/// Every step below is a method the screens call. The contracts are accepted
/// and settled through `Shell::mission_returned`, so the settlement arithmetic,
/// the dispatches, the year and the contract chain are all the campaign
/// engine's own work; nothing writes a save format by hand. The two things set
/// directly are the **balance** and the **roster limit**, and they are set
/// because the point is to arrive with room to spend rather than to model
/// having earned it.
///
/// # What comes out, and the one thing to know before flying it
///
/// A career that has flown `CONTRACTS_FLOWN` contracts successfully, with
/// `BALANCE` C-bills, a roster limit big enough for a full lance, and **Mechs
/// already in the hangar**.
///
/// The Mechs are bought rather than conjured, and **through the Hangar
/// screen's own action**: [`Shell::buy_mech`], which is what a click on BUY
/// calls, so this walk runs the mode gate, the capacity rule and the price
/// rule exactly as a player does. It used to call `lab::bay_buy` directly
/// because the Hangar tab did not exist and there was nowhere in the
/// interface to buy a Mech; that is no longer true, and the direct call is
/// gone with it.
///
/// They are still bought **here**, and not left for the player, because
/// [`verify_save`] below seats the pilots it hires only in Mechs that have no
/// crew. With the one Mech a new career owns, the commander already fills it,
/// there is nowhere to seat a hire, and the launch this command checks itself
/// with reports **zero lance mates** — so a save without them is a worse save,
/// whatever the interface can now do.
///
/// **The hiring is deliberately left undone.** Personnel *is* built, so hiring
/// a pilot and assigning a Mech to them is something to do on the screen rather
/// than something to arrive having had done — and the assignment is what
/// decides whether a lance mate flies, so it is worth doing by hand once.
///
/// Load it from the title screen's LOAD CAREER.
pub fn make_save(bytes: Vec<u8>, slot: &str) {
    /// Enough to buy several Mechs and hire a crew without the store refusing.
    const BALANCE: i32 = 40_000_000;
    /// Contracts flown before the save, so the board has moved on and the
    /// dispatches have something in them.
    const CONTRACTS_FLOWN: usize = 3;
    /// Room for a full lance and support, past the three a new career gets.
    const ROSTER_LIMIT: i32 = 12;
    /// Mechs bought into the hangar, so there is a lance to seat. Three, which
    /// is what `Launch::lance` carries.
    const MECHS_TO_BUY: usize = 3;

    let archive = match Archive::open(bytes) {
        Ok(archive) => archive,
        Err(error) => {
            println!("make-save: the archive could not be indexed: {error}");
            return;
        }
    };
    let base = SaveStore::root_from(env_path("MERCS_SAVES"), data_dir());
    let root = match mercs_addons::active().and_then(|a| a.save_root(&base)) {
        Ok(root) => root,
        Err(reason) => {
            eprintln!("ADDONS: cannot open career saves: {reason}");
            return;
        }
    };
    let mut shell = Shell::new(
        SaveStore::new(root.clone()).with_addons(mercs_addons::active().ok().and_then(|a| a.pin())),
    );
    shell.new_career();
    shell.form.unit_name = "Grey Wolves".into();
    shell.form.player_name = "Kell".into();
    shell.found_company(&archive);
    shell.finish_cinematic();
    if shell.career.is_none() {
        println!(
            "make-save: the company would not be founded: {:?}",
            shell.notice
        );
        return;
    }

    for flown in 0..CONTRACTS_FLOWN {
        shell.select_tab(mercs_shell::Tab::Contracts);
        let offer = shell
            .contract
            .as_ref()
            .and_then(|c| c.offers.iter().position(|o| !o.random))
            .unwrap_or(0);
        shell.select_offer(offer);
        review_briefing(&mut shell, &archive);
        // The launch is taken for its Mech identity alone: this walk does not
        // fly, it settles a success as though it had.
        let Effect::Launch(launch) = shell.launch() else {
            println!(
                "make-save: contract {} produced no launch: {:?}",
                flown + 1,
                shell.notice
            );
            break;
        };
        let identity = launch.player.mech.identity;
        let damage = identity.map_or_else(Vec::new, |identity| {
            vec![MechDamage {
                grouping: None,
                configuration: None,
                identity,
                // **Undamaged.** A save meant for flying should not open on the
                // repair screen owing money.
                sections: std::array::from_fn(|piece| {
                    let authored = launch.player.mech.config.pieces.get(piece);
                    SectionReport {
                        front_armor: authored.map_or(0, |p| p.armor),
                        rear_armor: authored.map_or(0, |p| p.rear_armor),
                        internal: authored.map_or(0, |p| p.internal),
                    }
                }),
            }]
        });
        shell.mission_returned(MissionReturn {
            aerotech_lost: None,
            launched_under: mercs_campaign::ruleset::Ruleset::ENHANCED,
            pilots: Vec::new(),
            recovery: Vec::new(),
            result: settled_success(4),
            handoff: CareerHandoff {
                status: 1,
                kills_first: 2,
                kills_second: 1,
            },
            damage,
        });
        shell.continue_from_debrief(&archive);
        println!(
            "make-save: contract {} of {CONTRACTS_FLOWN} settled",
            flown + 1
        );
    }

    // **The money and the room, set rather than earned.** See the header.
    if let Some(career) = shell.career.as_mut() {
        career.balance = BALANCE;
        career.roster_size_limit = ROSTER_LIMIT;
    }

    // **The Mechs, bought through the Hangar screen's own action.** See the
    // header for why they are bought here rather than left for the player.
    //
    // `Shell::buy_mech` answers `Effect::None` whether it bought or refused —
    // a refusal is a notice, not an effect — so the hangar's own count says
    // which happened, and the balance either side of the call says what it
    // cost. That is the same pair of facts the screen's readout shows.
    let mut bought = 0usize;
    while bought < MECHS_TO_BUY {
        // The heaviest on offer, so the lance is worth flying rather than
        // three of whatever happens to be first.
        let pick = shell.contract.as_ref().and_then(|contract| {
            contract
                .offered
                .mechs
                .iter()
                .enumerate()
                .max_by_key(|(_, mech)| mech.config.tonnage)
                .map(|(index, mech)| (index, mech.designation.clone()))
        });
        let Some((pick, name)) = pick else {
            println!("make-save: the contract offers no more Mechs");
            break;
        };
        let before = shell
            .career
            .as_ref()
            .map_or((0, 0), |career| (career.hangar.len(), career.balance));
        shell.buy_mech(pick);
        let after = shell
            .career
            .as_ref()
            .map_or((0, 0), |career| (career.hangar.len(), career.balance));
        if after.0 <= before.0 {
            println!(
                "make-save: the bay refused {name}: {:?}",
                shell.notice.as_deref().unwrap_or("no notice")
            );
            break;
        }
        println!(
            "make-save: bought {name} for {} C-bills",
            before.1 - after.1
        );
        bought += 1;
    }

    // Open the board, so the save loads onto something to do.
    shell.select_tab(mercs_shell::Tab::Contracts);

    shell.set_slot_name(slot);
    match shell.save_here() {
        Effect::Saved(path) => {
            let career = shell.career.as_ref();
            println!(
                "make-save: wrote {}\nmake-save: {} C-bills, {} Mechs, {} crew, roster limit {}, \
                 {} contracts flown",
                path.display(),
                career.map_or(0, |c| c.balance),
                career.map_or(0, |c| c.hangar.len()),
                career.map_or(0, |c| c.crew.len()),
                career.map_or(0, |c| c.roster_size_limit),
                shell.contracts_completed()
            );
            let offered_crew = shell
                .contract
                .as_ref()
                .map_or(0, |contract| contract.offered.crew.len());
            println!("make-save: {bought} Mechs bought, {offered_crew} pilots on offer to hire");
            println!(
                "make-save: run the client with no arguments, take LOAD CAREER and pick `{slot}`, \
                 then PERSONNEL to hire a pilot and assign each one a Mech, then CONTRACTS"
            );
        }
        other => {
            println!(
                "make-save: the save was refused: {other:?} {:?}",
                shell.notice
            );
            return;
        }
    }

    verify_save(&archive, root, slot);
}

/// **Load the slot back and walk it as far as a launch**, so this command
/// cannot report a success for a save that does not work.
///
/// A save that writes and will not load is the obvious failure and it is the
/// cheap half. The one worth the rest of this function is a save that loads and
/// then **will not launch** — a career whose contract is in a state the
/// briefing refuses, or whose commander lost the Mech assignment on the way
/// through the save — because that is only found by someone sitting in front of
/// the shell wondering what they did wrong.
///
/// It hires and assigns here, which the printed advice asks the player to do on
/// the Personnel screen. That is not a contradiction: doing it here proves the
/// path works from this save, and doing it there is the thing being tested.
fn verify_save(archive: &Archive, root: PathBuf, slot: &str) {
    let mut shell = Shell::new(
        SaveStore::new(root).with_addons(mercs_addons::active().ok().and_then(|a| a.pin())),
    );
    // The screen's own path: LOAD CAREER lists the slots and the player picks
    // one, which is what this has to work through.
    shell.open_saves();
    let View::SaveLoad(saves) = shell.view(archive) else {
        println!("make-save: the save screen would not open");
        return;
    };
    // **The list names the file, not what was typed.** `SaveStore::file_name`
    // drops what a file name cannot carry and turns spaces into underscores, and
    // a slot summary takes its name from the file stem — so `Test Career` is
    // listed as `Test_Career`. Matching on the typed name finds nothing.
    let listed = SaveStore::file_name(slot);
    let listed = listed
        .strip_suffix(&format!(".{}", mercs_shell::saves::EXTENSION))
        .unwrap_or(&listed);
    let Some(index) = saves.slots.iter().position(|entry| entry.slot == listed) else {
        println!(
            "make-save: `{slot}` is not in the save list, so it will not be loadable: {:?}",
            saves
                .slots
                .iter()
                .map(|s| s.slot.clone())
                .collect::<Vec<_>>()
        );
        return;
    };
    shell.select_slot(index);
    if !matches!(shell.load_selected(), Effect::Loaded(_) | Effect::None) {
        println!("make-save: the slot would not load: {:?}", shell.notice);
        return;
    }
    let Some(career) = shell.career.as_ref() else {
        println!("make-save: the slot loaded no career");
        return;
    };
    println!(
        "make-save: loaded back — {} C-bills, {} Mechs, {} crew",
        career.balance,
        career.hangar.len(),
        career.crew.len()
    );

    // Hire and seat whoever is on offer, then see whether a launch comes out
    // with a lance on it.
    let offered = shell
        .contract
        .as_ref()
        .map_or(0, |contract| contract.offered.crew.len());
    for _ in 0..offered {
        shell.hire_crew(0);
    }
    if let Some(career) = shell.career.as_mut() {
        let free: Vec<_> = career
            .hangar
            .iter()
            .filter(|mech| mech.assigned_crew.is_none())
            .filter_map(|mech| mech.identity)
            .collect();
        let pilots: Vec<_> = career
            .crew
            .iter()
            .filter(|person| !person.is_player && person.assigned_mech.is_none())
            .filter_map(|person| person.identity)
            .collect();
        for (person, mech) in pilots.into_iter().zip(free) {
            let _ = mercs_campaign::personnel::assign(career, person, mech);
        }
    }

    shell.select_tab(mercs_shell::Tab::Contracts);
    let offer = shell
        .contract
        .as_ref()
        .and_then(|c| c.offers.iter().position(|o| !o.random));
    if let Some(offer) = offer {
        shell.select_offer(offer);
        review_briefing(&mut shell, archive);
    }
    match shell.launch_from(archive) {
        Effect::Launch(launch) => println!(
            "make-save: the loaded save launches {} with {} lance mates: {:?}",
            launch.scene,
            launch.lance.len(),
            launch
                .lance
                .iter()
                .map(|seat| seat.mech.designation.clone())
                .collect::<Vec<_>>()
        ),
        other => println!(
            "make-save: the loaded save would not launch: {other:?} {:?}",
            shell.notice
        ),
    }
}

/// The debrief's own texts as pictures (B16), under each preset: gra3
/// failed (the bribe's `gra3dbff`, code 3) and its news page, gra3 won,
/// mcc7 won (`mcc7dbfs`, the archive's longest debrief) and a random
/// contract won and lost; and (B16b) bet4 failed and big1 won (flown by
/// `mas1cam1`), whose texts lack a `\q`, corrected and as authored. The
/// objectives are fixtures, some named after gra3's records (ADR 0094),
/// not a flight's result. With `MERCS_SELFTEST_COUNT`, gra3 won and failed
/// and a Jandex flown for nothing (a net loss) under Enhanced are shot
/// again as their figures count (`crate::count_up`): at the start, halfway
/// through the reward, in the pause, halfway through the total and
/// finished.
fn review_debriefs(
    shell: &mut Shell,
    archive: &Archive,
    counted: &std::cell::Cell<Option<f64>>,
    shoot: &mut impl FnMut(&str, &mut Shell),
) {
    use crate::count_up::{PAUSE_SECONDS, REWARD_SECONDS, SECONDS, TOTAL_SECONDS};
    use mercs_campaign::debrief::DebriefTable;
    use mercs_campaign::progression::ResourceSource;
    use mercs_campaign::ruleset::Ruleset;
    use mercs_sim::result::ObjectiveResult;
    let objective = |kind: u8, succeeded: bool, elapsed: i32, text: &str| ObjectiveResult {
        succeeded,
        kind,
        unknown_08: -1,
        elapsed_seconds: elapsed,
        mandatory: kind == 1,
        description: text.into(),
    };
    let random = shell
        .contract
        .as_ref()
        .and_then(|c| c.offers.iter().find(|o| o.random))
        .map(|o| o.definition.clone());
    let corrected = DebriefTable::Corrected;
    /// A label, the definition, the outcome code, the objectives and
    /// whether the texts' tables are corrected.
    type Case<'a> = (
        &'a str,
        Option<String>,
        i32,
        Vec<ObjectiveResult>,
        DebriefTable,
    );
    let cases: Vec<Case<'_>> = vec![
        (
            "gra3-failed",
            Some("gra3cam1".into()),
            3,
            vec![
                objective(8, true, 1_105, "Nav Alpha"),
                objective(1, false, -1, "Destroy Draconis Support"),
            ],
            corrected,
        ),
        (
            "gra3-won",
            Some("gra3cam1".into()),
            2,
            vec![
                objective(1, true, 372, "Clear the ship of Enemies"),
                objective(8, true, 543, "Nav Alpha"),
            ],
            corrected,
        ),
        (
            "mcc7-won-longest",
            Some("mcc7cam1".into()),
            2,
            settled_success(3).objectives,
            corrected,
        ),
        (
            "random-won",
            random.clone(),
            2,
            settled_success(2).objectives,
            corrected,
        ),
        (
            "random-failed",
            random,
            0,
            settled_success(2).objectives,
            corrected,
        ),
    ];
    // B16b: the two texts their authors left without a table, corrected
    // and (`MERCS_DEBRIEF_TABLE=authored`) as authored. Fixture objectives.
    let mut cases = cases;
    for (label, definition, code, table) in [
        ("bet4-failed", "bet4cam1", 0, corrected),
        (
            "bet4-failed-authored",
            "bet4cam1",
            0,
            DebriefTable::Authored,
        ),
        ("big1-won", "mas1cam1", 2, corrected),
        ("big1-won-authored", "mas1cam1", 2, DebriefTable::Authored),
        // Won with no salvage, and the reason why: a long report and a
        // short one.
        ("mcc1-won", "mcc1cam1", 2, corrected),
        ("tra1-won", "tra1cam1", 2, corrected),
        // Won with a list to hand over (ADR 0326).
        ("gra5-won", "gra5cam1", 2, corrected),
    ] {
        let won = code == 2;
        cases.push((
            label,
            Some(definition.into()),
            code,
            vec![
                objective(1, won, if won { 488 } else { -1 }, "Objective 1"),
                objective(8, won, if won { 615 } else { -1 }, "Nav Alpha"),
            ],
            table,
        ));
    }
    // The count's strip also wants a net loss: Jandex pays no award, and
    // flown with no objectives and no kills it costs its running costs.
    if std::env::var_os("MERCS_SELFTEST_COUNT").is_some() {
        cases.push((
            "jandex-loss",
            Some("masbcam1".into()),
            2,
            Vec::new(),
            corrected,
        ));
    }
    let founded = shell.career.clone();
    for (preset, ruleset) in [
        ("classic", Ruleset::CLASSIC),
        ("enhanced", Ruleset::ENHANCED),
    ] {
        shell.ruleset = ruleset;
        for (label, definition, outcome_code, objectives, table) in &cases {
            shell.debrief_table = *table;
            let Some(name) = definition else {
                println!("selftest-shell: no random offer for debrief-{label}");
                continue;
            };
            let Some(source) = archive.definition(name) else {
                println!("selftest-shell: {name} is not in the archive");
                continue;
            };
            let Ok((mut contract, _)) =
                mercs_campaign::progression::contract_from_definition(name, &source, archive)
            else {
                println!("selftest-shell: {name} did not load");
                continue;
            };
            if label.starts_with("random") {
                let year = contract.campaign_year;
                match mercs_campaign::random_contract::generate(name, year, 32_202, archive) {
                    Ok(generated) => contract.generated = Some(generated),
                    Err(error) => {
                        println!("selftest-shell: debrief-{label}: {error}");
                        continue;
                    }
                }
            }
            contract.mission_pending = true;
            shell.contract = Some(contract);
            // Every case settles against the career as it was founded, so
            // the two presets' pictures differ only where the screen does.
            shell.career.clone_from(&founded);
            // On the contract, as the launch has it: a settled result with
            // no deployment is no state a save can hold.
            if let Some(career) = &mut shell.career {
                career.deployment.depart(name.clone());
            }
            shell.mission_returned(MissionReturn {
                aerotech_lost: None,
                launched_under: ruleset,
                pilots: Vec::new(),
                recovery: Vec::new(),
                result: MissionResult {
                    tag: *b"MRES",
                    outcome_code: *outcome_code,
                    unknown_08: -1,
                    unknown_0c: -1,
                    objectives: objectives.clone(),
                },
                handoff: CareerHandoff {
                    status: 1,
                    kills_first: if *label == "jandex-loss" { 0 } else { 2 },
                    kills_second: 0,
                },
                damage: Vec::new(),
            });
            if let mercs_shell::View::Debrief(view) = shell.view(archive)
                && let Some(text) = &view.text
            {
                println!(
                    "selftest-shell: debrief-{label}-{preset}: {} on file {}, report {} blocks, news {}",
                    text.name,
                    text.on_file,
                    text.report.len(),
                    text.news.as_ref().map_or(0, Vec::len)
                );
            }
            shoot(&format!("debrief-{label}-{preset}"), shell);
            if std::env::var_os("MERCS_SELFTEST_COUNT").is_some()
                && preset == "enhanced"
                && (label.starts_with("gra3-") || *label == "jandex-loss")
            {
                if let Some(record) = &shell.debrief {
                    let s = &record.settlement;
                    println!(
                        "selftest-shell: count debrief-{label}: income {}, expenses {}, balance {} -> {}",
                        s.gross_payment.wrapping_add(s.compensation),
                        s.expenses,
                        s.balance_before,
                        s.balance_after
                    );
                }
                for (moment, seconds) in [
                    ("start", 0.0),
                    ("mid-reward", REWARD_SECONDS * 0.5),
                    ("pause", REWARD_SECONDS + PAUSE_SECONDS * 0.5),
                    (
                        "mid-total",
                        REWARD_SECONDS + PAUSE_SECONDS + TOTAL_SECONDS * 0.5,
                    ),
                    ("finished", SECONDS),
                ] {
                    counted.set(Some(seconds));
                    shoot(&format!("debrief-{label}-{preset}-count-{moment}"), shell);
                }
                counted.set(None);
            }
            if *label == "gra3-failed" {
                shell.debrief_page(true);
                shoot(&format!("debrief-{label}-news-{preset}"), shell);
                shell.debrief_page(false);
            }
        }
    }
}

fn review_briefing(shell: &mut Shell, archive: &Archive) {
    shell.accept_offer(archive);
    if shell.screen == mercs_shell::Screen::Departure {
        shell.depart(archive);
        shell.finish_takeoff();
        shell.accept_offer(archive);
    }
}

/// **What the shell shows for a contract before it is flown**, as pictures
/// (items 25 and 28, `MERCS_SELFTEST_TERMS`): the Jandex contract
/// (`MASBCAM1`) and Sigurd's (`SIG1CAM1`) offered on one board, and each in
/// turn on the board, its departure review, its contract page, its MercNet
/// dispatch and the dropship's briefing with the lance and the terms shown.
/// Each starts from the same docked company. With `MERCS_SELFTEST_WRITE_IN`
/// the dispatch and the briefing are shot again as their text writes in
/// (`crate::write_in`), at its start, a third, two thirds and its end.
fn review_terms(
    shell: &mut Shell,
    archive: &Archive,
    flag: &std::cell::Cell<Option<(&'static str, bool)>>,
    held: &std::cell::Cell<Option<f32>>,
    shoot: &mut impl FnMut(&str, &mut Shell),
) {
    let strip = std::env::var_os("MERCS_SELFTEST_WRITE_IN").is_some();
    let write_in = |base: &str, shell: &mut Shell, shoot: &mut dyn FnMut(&str, &mut Shell)| {
        if !strip {
            return;
        }
        for (moment, share) in [
            ("start", 0.05),
            ("third", 0.33),
            ("two-thirds", 0.67),
            ("end", 1.0),
        ] {
            held.set(Some(share));
            shoot(&format!("{base}-write-in-{moment}"), shell);
        }
        held.set(None);
    };
    let career = shell.career.clone().expect("the self-test's career");
    let mut board = shell.contract.clone().expect("the self-test's board");
    board.board_open = true;
    board.last_mission_success = true;
    board.success_successors = vec!["masbcam1".into(), "sig1cam1".into()];
    board.offers = mercs_campaign::progression::offers(&career, &board, archive);
    for (index, name) in ["masbcam1", "sig1cam1"].into_iter().enumerate() {
        shell.career = Some(career.clone());
        shell.contract = Some(board.clone());
        shell.screen = mercs_shell::Screen::Bridge;
        shell.select_tab(mercs_shell::Tab::Contracts);
        shell.select_offer(index);
        shoot(&format!("terms-board-{name}"), shell);
        shell.accept_offer(archive);
        shoot(&format!("terms-departure-{name}"), shell);
        shell.depart(archive);
        shell.finish_takeoff();
        shell.select_tab(mercs_shell::Tab::Contracts);
        shoot(&format!("terms-contract-{name}"), shell);
        shell.select_tab(mercs_shell::Tab::MercNet);
        if let mercs_shell::shell::View::MercNet(news) = shell.view(archive)
            && let Some(at) = news
                .dispatches
                .iter()
                .position(|d| d.definition.eq_ignore_ascii_case(name))
        {
            shell.select_dispatch(at);
        }
        shoot(&format!("terms-mercnet-{name}"), shell);
        write_in(&format!("terms-mercnet-{name}"), shell, shoot);
        let seat = shell.career.as_ref().and_then(|c| {
            let player = c.player()?;
            let mech = c.hangar.first()?.identity?;
            player
                .assigned_mech
                .is_none()
                .then_some((player.identity?, mech))
        });
        if let Some((person, mech)) = seat {
            shell.assign(person, mech);
        }
        shell.select_tab(mercs_shell::Tab::Bridge);
        shell.accept_offer(archive);
        flag.set(Some((screens::TOUCH_BRIEFING_LANCE, true)));
        shoot(&format!("terms-briefing-{name}"), shell);
        write_in(&format!("terms-briefing-{name}"), shell, shoot);
        flag.set(None);
        println!(
            "selftest-shell: terms {name}: screen {:?}, notice {:?}",
            shell.screen, shell.notice
        );
    }
}

/// **A company with a hired aerotech on the way to a mission** that lets him
/// come (`bet1scn1`) and to one that bars him (`buz1scn1`): the roster's
/// SUPPORT page and the briefing.
fn review_aerotech(shell: &mut Shell, archive: &Archive, shoot: &mut impl FnMut(&str, &mut Shell)) {
    use mercs_campaign::progression::ResourceSource;
    let pilot = archive.person("aerotec5").expect("the archive's pilot");
    shell.select_tab(mercs_shell::Tab::Contracts);
    shell.select_offer(0);
    review_briefing(shell, archive);
    let career = shell.career.as_mut().expect("a company");
    let identity = career.allocate_identity();
    career.support.push(mercs_campaign::career::Support {
        resource: Some("aerotec5".into()),
        name: pilot.name,
        identity: Some(identity),
        salary: pilot.salary,
        selected: true,
        attributes: pilot.attributes,
        text: pilot.text_a,
        chassis_key: pilot.text_b,
        removal: false,
        biography: pilot.biography,
    });
    for (scene, name) in [("bet1scn1", "flies"), ("buz1scn1", "barred")] {
        shell.contract.as_mut().expect("a contract").scenario = scene.into();
        shell.screen = mercs_shell::Screen::Briefing;
        shoot(&format!("aerotech-{name}-briefing"), shell);
        shell.select_tab(mercs_shell::Tab::Personnel);
        shell.personnel_family(mercs_shell::shell::PersonnelFamily::Support);
        shoot(&format!("aerotech-{name}"), shell);
    }
}

/// **A company with three hired pilots in Mechs** on the way to a mission
/// that takes them all (`bet1scn1`), one (`wou1scn1`) and none (`sig3scn1`):
/// the contract, the briefing with its lance and the roster.
fn review_lance_limit(
    shell: &mut Shell,
    archive: &Archive,
    flag: &std::cell::Cell<Option<(&'static str, bool)>>,
    shoot: &mut impl FnMut(&str, &mut Shell),
) {
    shell.select_tab(mercs_shell::Tab::Contracts);
    shell.select_offer(0);
    review_briefing(shell, archive);
    let career = shell.career.as_mut().expect("a company");
    for name in ["R. Tanaka", "K. Jones", "M. Weiss"] {
        let person = career.allocate_identity();
        career.crew.push(mercs_campaign::career::Person {
            resource: None,
            name: name.into(),
            identity: Some(person),
            assigned_mech: None,
            attributes: [-1; mercs_campaign::career::ATTRIBUTE_SLOTS],
            salary: 10_000,
            text_a: String::new(),
            text_b: String::new(),
            biography: String::new(),
            is_player: false,
        });
        let mut mech = career.hangar[0].clone();
        let identity = career.allocate_identity();
        mech.identity = Some(identity);
        mech.assigned_crew = None;
        career.hangar.push(mech);
        mercs_campaign::personnel::assign(career, person, identity).expect("a free Mech");
    }
    for scene in ["bet1scn1", "wou1scn1", "sig3scn1"] {
        shell.contract.as_mut().expect("a contract").scenario = scene.into();
        shell.select_tab(mercs_shell::Tab::Contracts);
        shoot(&format!("lance-{scene}-contract"), shell);
        shell.screen = mercs_shell::Screen::Briefing;
        flag.set(Some((screens::TOUCH_BRIEFING_LANCE, true)));
        shoot(&format!("lance-{scene}-briefing"), shell);
        flag.set(None);
        shell.select_tab(mercs_shell::Tab::Personnel);
        shell.personnel_family(mercs_shell::shell::PersonnelFamily::Crew);
        shoot(&format!("lance-{scene}-roster"), shell);
    }
}

/// A settled success, in the shape `Shell::mission_returned` takes.
fn settled_success(objectives: usize) -> MissionResult {
    MissionResult {
        tag: *b"MRES",
        outcome_code: mercs_sim::result::OUTCOME_SUCCESS,
        unknown_08: -1,
        unknown_0c: -1,
        objectives: (0..objectives)
            .map(|index| mercs_sim::result::ObjectiveResult {
                succeeded: true,
                kind: 1,
                unknown_08: -1,
                elapsed_seconds: 60 * (index as i32 + 1),
                mandatory: index == 0,
                description: format!("Objective {}", index + 1),
            })
            .collect(),
    }
}

/// P4 review fixture. Offers are copied from local authored personnel resources;
/// extra Mechs/funds are explicit review setup, never runtime stock generation.
fn prepare_m6_review(shell: &mut Shell, archive: &Archive) {
    use mercs_campaign::progression::ResourceSource;
    prepare_store_review(shell, archive);
    let group = mercs_formats::prj_directory::parse_group(archive.bytes(), "BWD").unwrap();
    let mut crew = Vec::new();
    let mut support = Vec::new();
    for symbol in &group.symbols {
        if let Some(p) = archive.person(&symbol.name) {
            match p.family {
                mercs_campaign::progression::Family::Crew if crew.len() < 5 && p.name != "Bill" => {
                    crew.push(mercs_campaign::career::Person {
                        resource: Some(symbol.name.clone()),
                        name: p.name,
                        identity: None,
                        assigned_mech: None,
                        attributes: p.attributes,
                        salary: p.salary,
                        text_a: p.text_a,
                        text_b: p.text_b,
                        biography: p.biography,
                        is_player: false,
                    })
                }
                mercs_campaign::progression::Family::Support if support.len() < 2 => {
                    support.push(mercs_campaign::career::Support {
                        resource: Some(symbol.name.clone()),
                        name: p.name,
                        identity: None,
                        salary: p.salary,
                        selected: false,
                        attributes: p.attributes,
                        text: p.text_a,
                        chassis_key: p.text_b,
                        removal: false,
                        biography: p.biography,
                    })
                }
                _ => {}
            }
        }
    }
    let contract = shell.contract.as_mut().unwrap();
    contract.offered.crew = crew;
    contract.offered.support = support;
    let career = shell.career.as_mut().unwrap();
    career.unit_name = "P4 REVIEW FIXTURE".into();
    let mut rgba = vec![0; mercs_campaign::crest::RGBA_LEN];
    for y in 0..256 {
        for x in 0..256 {
            if (x as i32 - 128).abs() + (y as i32 - 128).abs() < 115 {
                let colour = if x < 120 {
                    [245, 181, 54, 255]
                } else {
                    [224, 230, 225, 255]
                };
                rgba[(y * 256 + x) * 4..(y * 256 + x) * 4 + 4].copy_from_slice(&colour);
            }
        }
    }
    career.crest = Some(mercs_campaign::crest::CompanyCrest { rgba });
    let config = archive.mek("tbr00std").expect("review Timber Wolf");
    let sections = std::array::from_fn(|i| {
        let p = &config.pieces[i];
        [p.armor, p.rear_armor, p.internal]
    });
    career.pending_salvage = vec![mercs_campaign::salvage::Recovery {
        chassis: "tbr00".into(),
        label: "Review recoverable Timber Wolf".into(),
        sections,
        rolls: [99; 96],
        gift: true,
        company: None,
        name: None,
    }];
    let mut wreck = career.pending_salvage[0].clone();
    wreck.label = "Review centre-torso wreck".into();
    wreck.gift = false;
    wreck.sections[2] = [0; 3];
    career.pending_salvage.push(wreck);
    if career.hangar.len() < 2 {
        let mut mech = career.hangar[0].clone();
        mech.identity = Some(career.allocate_identity());
        mech.assigned_crew = None;
        career.hangar.push(mech);
    }
    shell.select_tab(mercs_shell::Tab::Personnel);
}

include!("m7_review.rs");
include!("combat_review.rs");
include!("deployment_review.rs");
include!("roster_review.rs");
include!("remake_review.rs");
include!("shell_profile_review.rs");
include!("navigation_review.rs");

pub fn make_m6_review(bytes: Vec<u8>) {
    let archive = Archive::open(bytes).expect("archive");
    let store = SaveStore::new(PathBuf::from("out/m6-review-saves"));
    if std::path::Path::new("out/m6-review-saves/M6_review.mercs").exists() {
        println!("M6_review already exists; left unchanged.");
        return;
    }
    let mut shell = Shell::new(store.clone());
    prepare_m6_review(&mut shell, &archive);
    let file = mercs_campaign::save::SaveFile::new(
        shell.career.take().unwrap(),
        shell.ruleset,
        shell.contract.take(),
    );
    let path = store
        .save("M6_review", &file)
        .expect("isolated M6 review save");
    println!("M6 review saved at {}", path.display());
}

pub fn selftest_m6_native(bytes: Vec<u8>) {
    let archive = Archive::open(bytes).expect("archive");
    let mut shell = Shell::new(SaveStore::new(
        std::env::temp_dir().join(format!("mercs-m6-native-{}", std::process::id())),
    ));
    prepare_m6_review(&mut shell, &archive);
    let mut event_loop = crate::new_event_loop().expect("event loop");
    event_loop.set_control_flow(ControlFlow::Poll);
    let mut window = None;
    for (family, name) in [
        (mercs_shell::shell::PersonnelFamily::Crew, "roster-crew"),
        (
            mercs_shell::shell::PersonnelFamily::Support,
            "roster-support",
        ),
        (
            mercs_shell::shell::PersonnelFamily::Company,
            "company-crest",
        ),
    ] {
        shell.personnel_family(family);
        let mut front = ShellApp::new(&archive, &mut shell, window.take());
        front.budget = Some(16);
        front.shot = Some(name.into());
        event_loop
            .run_app_on_screen(&mut front)
            .expect("native P4 presentation");
        assert!(front.presented > 0 && !front.refused);
        println!(
            "P4 {name}: {} presented{}",
            front.presented,
            front.traffic()
        );
        window = reusable(front.window.take());
    }
    for name in ["crest-hangar", "salvage-mechs", "salvage-parts"] {
        if name == "crest-hangar" {
            shell.select_tab(mercs_shell::Tab::Hangar);
            shell.select_mech(0);
        } else {
            shell.open_salvage(&archive);
            if name == "salvage-parts" {
                shell.salvage_filter(Some(mercs_campaign::salvage::SalvageCategory::Energy));
            }
        }
        let mut front = ShellApp::new(&archive, &mut shell, window.take());
        front.budget = Some(16);
        front.shot = Some(name.into());
        event_loop.run_app_on_screen(&mut front).expect("P4 native");
        assert!(front.presented > 0 && !front.refused);
        println!(
            "P4 {name}: {} presented{}",
            front.presented,
            front.traffic()
        );
        window = reusable(front.window.take());
    }
}

/// Native P3 presentation check; fixtures are isolated from player saves.
pub fn selftest_store_native(bytes: Vec<u8>) {
    let archive = Archive::open(bytes).expect("archive");
    let root = std::env::temp_dir().join(format!("mercs-m5-native-{}", std::process::id()));
    let mut shell = Shell::new(SaveStore::new(root));
    prepare_store_review(&mut shell, &archive);
    let mut event_loop = crate::new_event_loop().expect("native event loop");
    event_loop.set_control_flow(ControlFlow::Poll);
    let mut window = None;
    for (tab, filter, name) in [
        (
            mercs_shell::Tab::Store,
            mercs_shell::shell::StockFilter::All,
            "store-native",
        ),
        (
            mercs_shell::Tab::Store,
            mercs_shell::shell::StockFilter::Ballistic,
            "store-ballistic",
        ),
        (
            mercs_shell::Tab::Store,
            mercs_shell::shell::StockFilter::Missile,
            "store-missile",
        ),
        (
            mercs_shell::Tab::Store,
            mercs_shell::shell::StockFilter::Ammunition,
            "store-ammunition",
        ),
        (
            mercs_shell::Tab::Store,
            mercs_shell::shell::StockFilter::Equipment,
            "store-equipment",
        ),
        (
            mercs_shell::Tab::Repair,
            mercs_shell::shell::StockFilter::All,
            "repair-native",
        ),
    ] {
        shell.select_tab(tab);
        shell.filter_stock(String::new(), filter);
        if tab == mercs_shell::Tab::Repair {
            shell.queue_all_repairs();
        }
        let mut front = ShellApp::new(&archive, &mut shell, window.take());
        front.budget = Some(16);
        front.shot = Some(name.into());
        event_loop
            .run_app_on_screen(&mut front)
            .expect("native presentation");
        assert!(
            front.presented > 0 && !front.refused,
            "screen must reach the window"
        );
        println!(
            "P3 {name}: {} presented{}",
            front.presented,
            front.traffic()
        );
        window = reusable(front.window.take());
    }
}

pub(crate) fn bind_random_catalog(archive: Archive, path: &str) -> Archive {
    match std::fs::read(PathBuf::from(&path).with_file_name("MW2SHELL.DLL")) {
        Ok(bytes) => {
            // An unsupported catalog leaves story campaigns usable and reports
            // the missing generator on random offers.
            match mercs_campaign::random_contract::Catalog::from_shell(&bytes) {
                Ok(_) => archive
                    .with_random_catalog(&bytes)
                    .expect("validated catalog"),
                Err(e) => {
                    eprintln!("{e}");
                    archive
                }
            }
        }
        Err(e) => {
            eprintln!("Random mission catalog: {e}");
            archive
        }
    }
}

/// `MERCS_SHELL_PAD_SCRIPT`: `frame:Step` pairs, comma separated, the step
/// one of `Up`, `Down`, `Left`, `Right`, `Accept`, `Back`, `Menu` (`400:Down,
/// 430:Right`). Unreadable pairs are skipped with a line saying so.
fn pad_script() -> Vec<(u64, crate::pad_bindings::MenuNav)> {
    use crate::pad_bindings::MenuNav;
    let Ok(script) = std::env::var("MERCS_SHELL_PAD_SCRIPT") else {
        return Vec::new();
    };
    script
        .split(',')
        .filter(|pair| !pair.trim().is_empty())
        .filter_map(|pair| {
            let (frame, step) = pair.trim().split_once(':')?;
            let step = match step.trim() {
                "Up" => MenuNav::Up,
                "Down" => MenuNav::Down,
                "Left" => MenuNav::Left,
                "Right" => MenuNav::Right,
                "Accept" => MenuNav::Accept,
                "Back" => MenuNav::Back,
                "Menu" => MenuNav::Menu,
                "PreviousPanel" => MenuNav::PreviousPanel,
                "NextPanel" => MenuNav::NextPanel,
                "LeftBumper" => MenuNav::LeftBumper,
                "RightBumper" => MenuNav::RightBumper,
                "West" => MenuNav::West,
                "North" => MenuNav::North,
                "View" => MenuNav::View,
                other => {
                    println!("pad-script: no step called {other:?}");
                    return None;
                }
            };
            Some((frame.trim().parse().ok()?, step))
        })
        .collect()
}

/// `--selftest-remake-lance`: **a career's lance of remade Commandos in a
/// mission, as pictures** (ADR 0043, build order step 4). A company founded
/// with the player and three lance mates, every Mech a Commando, each given a
/// livery through the shell as the MechLab gives one; a story contract
/// launched from it, and the mission built from that launch as the campaign
/// builds it; then `remake_mission_review::lance` stands a camera before each.
/// `MERCS_MECHS=remade` and `MERCS_REMAKE_REVIEW` as for the other reviews.
pub fn selftest_remake_lance(bytes: Vec<u8>, path: String) {
    /// What each Mech wears: the player's first, then the three mates'.
    const LIVERIES: [(&str, u8, Option<&str>); 4] = [
        ("roughriders", 7, Some("gold")),
        ("tiger desert", 12, Some("cobalt")),
        ("woodland", 23, Some("emerald")),
        ("winter", 34, None),
    ];
    let archive = match Archive::open(bytes.clone()) {
        Ok(archive) => archive,
        Err(error) => {
            println!("remake lance: the archive could not be indexed: {error}");
            return;
        }
    };
    let root = std::env::temp_dir().join(format!("mercs-remake-lance-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let mut shell = Shell::new(SaveStore::new(root.clone()));
    shell.new_career();
    shell.form.unit_name = "Hanson's Roughriders".into();
    shell.form.player_name = "Kell".into();
    shell.found_company(&archive);
    shell.finish_cinematic();
    stand_up_a_lance(&mut shell);
    // A third mate, as the first two were stood up.
    stand_up_a_lance_mate(&mut shell, 3);
    use mercs_campaign::progression::ResourceSource;
    let Some(config) = archive.mek("cmd00std") else {
        println!("remake lance: the archive has no cmd00std");
        return;
    };
    let identities: Vec<i32> = {
        let Some(career) = shell.career.as_mut() else {
            return;
        };
        for mech in &mut career.hangar {
            mech.chassis_key = "cmd".into();
            mech.designation = "cmd00std".into();
            mech.config = config.clone();
            mech.era_year = 3039;
            mech.technology_base = 1;
            mech.repair_levels = None;
            mech.repair_config = None;
        }
        // The player's Mech first, then each mate's, in the crew's order,
        // which is the launch's.
        let player = career.player().and_then(|p| p.assigned_mech);
        player
            .into_iter()
            .chain(
                career
                    .crew
                    .iter()
                    .filter(|p| !p.is_player)
                    .filter_map(|p| p.assigned_mech),
            )
            .collect()
    };
    for (identity, (scheme, number, visor)) in identities.iter().zip(LIVERIES) {
        shell.set_livery(
            *identity,
            mercs_campaign::livery::Livery {
                scheme: Some(scheme.into()),
                number: Some(number),
                visor: visor.map(Into::into),
            },
        );
        if let Some(refused) = shell.take_notice() {
            println!("remake lance: the livery was refused: {refused}");
        }
    }
    shell.select_tab(mercs_shell::Tab::Contracts);
    let story = shell
        .contract
        .as_ref()
        .and_then(|c| c.offers.iter().position(|o| !o.random))
        .unwrap_or(0);
    shell.select_offer(story);
    review_briefing(&mut shell, &archive);
    let Effect::Launch(launch) = shell.launch() else {
        println!(
            "remake lance: the briefing produced no launch: {:?}",
            shell.notice
        );
        return;
    };
    println!(
        "remake lance: {} launches with the player and {} mates",
        launch.scene,
        launch.lance.len()
    );
    for slot in std::iter::once(&launch.player).chain(&launch.lance) {
        println!(
            "remake lance:   {} in {} wears {:?}",
            slot.person_name, slot.mech.designation, slot.livery
        );
    }
    let sound = crate::audio::SoundHost::null(&bytes);
    let Some(MissionBuild { client, .. }) =
        build_mission(&bytes, &path, &[], None, Some(&launch), sound)
    else {
        println!("remake lance: the scene {} did not assemble", launch.scene);
        return;
    };
    crate::remake_mission_review::lance(client, &bytes);
    let _ = std::fs::remove_dir_all(&root);
}

/// **`--selftest-remake-design`** (ADR 0287): an Instant Action launch of
/// two Commandos, each seat given a design painted its own way (two
/// camouflages, two coatings, two numbers) as APPLY gives it
/// (`Draft::apply_to`), flown, and each Mech's frames written by the remade
/// lance's review (`MERCS_REMAKE_REVIEW` names the folder).
pub fn selftest_remake_design(bytes: Vec<u8>, path: String) {
    use mercs_campaign::instant_action::{self, EnemyPick, EnemySkill, Setup};
    use mercs_campaign::livery::Livery;
    let archive = match Archive::open(bytes.clone()) {
        Ok(archive) => bind_random_catalog(archive, &path),
        Err(error) => {
            println!("remake design: the archive could not be indexed: {error}");
            return;
        }
    };
    let setup = Setup {
        player: vec!["cmd00std".into(), "cmd00std".into()],
        enemy: vec![EnemyPick::Mech("cmd00std".into())],
        mission: 0,
        difficulty: 0,
        planet: None,
        seed: 5,
    };
    let mut launch = match instant_action::build(
        &setup,
        EnemySkill::Page,
        &archive,
        mercs_campaign::ruleset::Ruleset::ENHANCED,
    ) {
        Ok(built) => built.launch,
        Err(error) => {
            println!("remake design: no Instant Action launch: {error:?}");
            return;
        }
    };
    for (seat, (scheme, number, visor)) in [("tiger desert", 42, "gold"), ("night", 7, "cobalt")]
        .into_iter()
        .enumerate()
    {
        let painted = mercs_server::design::Draft::new(&archive, "cmd00std").and_then(|mut d| {
            d.set_livery(Livery {
                scheme: Some(scheme.into()),
                number: Some(number),
                visor: Some(visor.into()),
            })?;
            d.apply_to(&mut launch, seat)?;
            Ok(())
        });
        if let Err(why) = painted {
            println!("remake design: seat {seat}'s design: {why}");
        }
    }
    for slot in std::iter::once(&launch.player).chain(&launch.lance) {
        println!(
            "remake design:   {} in {} wears {:?}",
            slot.person_name, slot.mech.designation, slot.livery
        );
    }
    let sound = crate::audio::SoundHost::null(&bytes);
    let Some(MissionBuild { client, .. }) =
        build_mission(&bytes, &path, &[], None, Some(&launch), sound)
    else {
        println!("remake design: the scene {} did not assemble", launch.scene);
        return;
    };
    crate::remake_mission_review::lance(client, &bytes);
}

/// One more lance mate, seated in a copy of the career's first Mech, as
/// [`stand_up_a_lance`] seats its two.
fn stand_up_a_lance_mate(shell: &mut Shell, wing: usize) {
    let Some(career) = shell.career.as_mut() else {
        return;
    };
    let Some(pattern) = career.hangar.first().cloned() else {
        return;
    };
    let mech_identity = career.allocate_identity();
    let mut mech = pattern;
    mech.identity = Some(mech_identity);
    mech.assigned_crew = None;
    let person_identity = career.allocate_identity();
    mech.assigned_crew = Some(person_identity);
    career.hangar.push(mech);
    career.crew.push(mercs_campaign::career::Person {
        resource: None,
        name: format!("Wing {wing}"),
        identity: Some(person_identity),
        assigned_mech: Some(mech_identity),
        attributes: [-1; mercs_campaign::career::ATTRIBUTE_SLOTS],
        salary: 0,
        text_a: String::new(),
        text_b: String::new(),
        biography: String::new(),
        is_player: false,
    });
}

pub fn selftest_flight(bytes: Vec<u8>, path: String) {
    let archive = match Archive::open(bytes) {
        Ok(archive) => archive,
        Err(error) => {
            println!("selftest-campaign: the archive could not be indexed: {error}");
            return;
        }
    };
    let random_seed = std::env::var("MERCS_SELFTEST_RANDOM")
        .ok()
        .and_then(|s| s.parse::<u32>().ok());
    let archive = if random_seed.is_some() {
        bind_random_catalog(archive, &path)
    } else {
        archive
    };
    let root = std::env::temp_dir().join(format!("mercs-campaign-selftest-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let mut shell = Shell::new(SaveStore::new(root.clone()));
    // **Instant Action's page in the window** (`MERCS_REVIEW_ARRIVAL=
    // instant-action`), its Mech the preview studio's where there is a
    // device: with `MERCS_SHELL_LOSE_DEVICE` the shell's recovery is flown
    // with the studio up (ADR 0310). `MERCS_SELFTEST_SHELL_FRAMES` frames
    // (600), the last written as `campaign-instant-action.png`.
    if std::env::var("MERCS_REVIEW_ARRIVAL").as_deref() == Ok("instant-action") {
        shell.open_instant_action_setup(&archive, 32202);
        let mut event_loop = crate::new_event_loop().expect("review window");
        let mut front = ShellApp::new(&archive, &mut shell, None);
        front.budget = Some(
            std::env::var("MERCS_SELFTEST_SHELL_FRAMES")
                .ok()
                .and_then(|s| s.parse::<u64>().ok())
                .unwrap_or(600)
                .clamp(10, 100_000),
        );
        front.shot = Some("instant-action".into());
        event_loop
            .run_app_on_screen(&mut front)
            .expect("Instant Action's review");
        println!(
            "selftest-campaign: Instant Action drew {} frames, put {} on the window; the preview studio drew {} frames, {}",
            front.frames,
            front.presented,
            front.studio.drawn,
            match front.studio.failed() {
                Some(why) => format!("stood down: {why}"),
                None if front.device.is_some() => "stands, on a device".to_owned(),
                None => "with no device".to_owned(),
            }
        );
        let _ = std::fs::remove_dir_all(&root);
        return;
    }
    shell.new_career();
    shell.form.unit_name = "Grey Wolves".into();
    shell.form.player_name = "Kell".into();
    shell.found_company(&archive);
    shell.finish_cinematic();
    stand_up_a_lance(&mut shell);
    if let Ok(mode) = std::env::var("MERCS_REVIEW_ARRIVAL") {
        shell.screen = mercs_shell::Screen::Hangar;
        let mut event_loop = crate::new_event_loop().expect("review window");
        let mut front = ShellApp::new(&archive, &mut shell, None);
        front.budget = Some(if mode == "travel" { 550 } else { 210 });
        front.shot = Some("arrival".into());
        event_loop
            .run_app_on_screen(&mut front)
            .expect("arrival review");
        return;
    }
    shell.select_tab(mercs_shell::Tab::Contracts);
    let story = shell
        .contract
        .as_ref()
        .and_then(|c| {
            c.offers.iter().position(|o| {
                if random_seed.is_some() {
                    o.random
                } else {
                    !o.random
                }
            })
        })
        .unwrap_or(0);
    if let Some(seed) = random_seed {
        let contract = shell.contract.as_mut().unwrap();
        let offer = &mut contract.offers[story];
        let generated = mercs_campaign::random_contract::generate(
            &offer.definition,
            contract.campaign_year,
            seed,
            &archive,
        )
        .expect("random review mission");
        offer.faction.clone_from(&generated.faction);
        offer.generated = Some(generated);
        offer.launchable = true;
        offer.generation_error = None;
    }
    shell.select_offer(story);
    review_briefing(&mut shell, &archive);
    // **With a pad script, the briefing itself**, unlaunched and in its
    // room, for the script to walk: what a pilot on the pad stands in front
    // of before he presses LAUNCH. Nothing is flown after it.
    if !pad_script().is_empty() {
        let Ok(event_loop) = crate::new_event_loop() else {
            println!("selftest-campaign: no event loop");
            return;
        };
        let mut event_loop = event_loop;
        let mut front = ShellApp::new(&archive, &mut shell, None);
        front.budget = front
            .pad_script
            .iter()
            .map(|(at, _)| Some(at + 90))
            .max()
            .flatten();
        front.shot = Some("pad-briefing".into());
        if let Err(error) = event_loop.run_app_on_screen(&mut front) {
            println!("selftest-campaign: the shell's loop stopped: {error}");
        }
        println!(
            "selftest-campaign: the pad script ended on {:?}",
            front.shell.screen
        );
        return;
    }
    let Effect::Launch(launch) = shell.launch() else {
        println!("selftest-campaign: the briefing did not produce a launch");
        return;
    };
    println!(
        "selftest-campaign: contract {} launches scene {}",
        shell
            .contract
            .as_ref()
            .map(|c| c.definition.clone())
            .unwrap_or_default(),
        launch.scene
    );

    let mut event_loop = match crate::new_event_loop() {
        Ok(event_loop) => event_loop,
        Err(error) => {
            println!("selftest-campaign: no event loop: {error}");
            return;
        }
    };
    event_loop.set_control_flow(ControlFlow::Poll);
    let mut window: Option<Arc<Window>> = None;

    // **The shell first**, because the window the mission flies in is the
    // one the briefing was read in and the fault is in the handover.
    {
        let mut front = ShellApp::new(&archive, &mut shell, window.take());
        // Long enough for a scripted pad to finish, and for the room it
        // waits on to load.
        front.budget = Some(
            front
                .pad_script
                .iter()
                .map(|(at, _)| at + 90)
                .max()
                .unwrap_or(8),
        );
        front.shot = Some("briefing".into());
        if let Err(error) = event_loop.run_app_on_screen(&mut front) {
            println!("selftest-campaign: the shell's loop stopped: {error}");
            return;
        }
        println!(
            "selftest-campaign: the briefing drew {} frames and put {} of them on the window{}",
            front.frames,
            front.presented,
            front.traffic()
        );
        window = reusable(front.window.take());
    }
    println!("selftest-campaign: the shell's loop returned; the window is carried across");

    // The window's loop turns while the mission is assembled (Linux, ADR
    // 0315), as in a career's launch.
    let breathing = crate::flight_loading::Breathing::new(&mut event_loop);
    // **The device the player has, not the null one.** The mixer runs on the
    // output thread and is dropped with the mission's client when the window
    // goes back to the shell, so a harness for that handover has to open it.
    let sound = crate::audio::SoundHost::open(archive.bytes());
    println!("selftest-campaign: audio {}", sound.description());
    println!("selftest-campaign: audio {}", sound.bank_description());
    let Some(MissionBuild {
        mut client,
        closure,
        ..
    }) = build_mission(archive.bytes(), &path, &[], None, Some(&launch), sound)
    else {
        println!("selftest-campaign: the scene did not assemble");
        return;
    };
    breathing.end();
    // Optional visual review of a generated objective area, without changing
    // any saved mission or the ordinary deployment path.
    if let Ok(name) = std::env::var("MERCS_SELFTEST_NAV") {
        let marker = client
            .runtime
            .world
            .markers
            .iter()
            .find(|m| {
                let end = m.name.iter().position(|b| *b == 0).unwrap_or(m.name.len());
                m.name[..end].eq_ignore_ascii_case(name.as_bytes())
            })
            .expect("MERCS_SELFTEST_NAV must name a loaded navigation marker");
        client.runtime.pilots[0].mech.position = mercs_sim::movement::Vector3 {
            x: marker.position.x,
            y: marker.position.y + 1500.,
            z: marker.position.z - 13000.,
        };
        client.runtime.pilots[0].mech.heading_degrees = 0.;
    }
    // **The mission ends the way a flown one does**, rather than being
    // declared over before it starts, and `MERCS_SELFTEST_END` chooses which
    // way. The whole chain then runs inside the client: the runtime latches,
    // the sequencer takes its two seconds, `mission_over()` turns true, the
    // frame calls `Session::finish` and stamps the hold, and the hold
    // expires. That is the chain the third campaign flight reported stalling
    // in.
    //
    // - `objectives`, the default and **what the owner flew**: the player's
    //   star is marked succeeded, so `MissionState::complete` latches the
    //   objective arm on the first step.
    // - `destroyed`: the player-only pass latches instead, which is the
    //   other entry to the same sequencer.
    // - `hold`: the oldest shape, the flight armed as already over, which
    //   tests the hold and the window handover and three quarters of nothing
    //   else.
    let ending = std::env::var("MERCS_SELFTEST_END").unwrap_or_else(|_| "objectives".into());
    match ending.trim() {
        "hold" => {}
        "destroyed" => client.runtime.pilots[0].mech.destroyed = true,
        _ => {
            if let Some(star) = client.runtime.mission.player_star() {
                client.runtime.mission.stars[star].status = Status::Succeeded;
            }
        }
    }
    println!("selftest-campaign: the mission ends by {ending}");
    let flight = Flight {
        launch: *launch,
        career_flies: career_lance_reaches(&closure),
        abandoned: false,
        flies_again: shell.abort_flies_again(),
        over_since: (ending.trim() == "hold").then(Instant::now),
    };
    let mut app = App::new(client, window.take(), Some(flight));
    #[cfg(target_os = "linux")]
    {
        let _breathing = crate::flight_loading::Breathing::new(&mut event_loop);
        app.fill_ahead();
    }
    let entered = Instant::now();
    if let Err(error) = event_loop.run_app_on_screen(&mut app) {
        println!("selftest-campaign: the mission's loop stopped: {error}");
        return;
    }
    println!(
        "selftest-campaign: the mission's loop returned after {:.0} ms, hold {:.0} ms, {} frames, mission over {}, phase {:?}",
        entered.elapsed().as_secs_f64() * 1000.0,
        ENDING_HOLD.as_secs_f64() * 1000.0,
        app.frames_drawn,
        app.client.runtime.mission_over(),
        app.session.phase(),
    );
    let returned = app
        .campaign
        .as_ref()
        .map(|flight| mission_return(&app, flight, &closure));
    window = reusable(app.window.take());
    drop(app);
    if let Some(returned) = returned {
        if ending.trim() != "destroyed" {
            let flown = shell.career.as_ref().unwrap().deployment.launched.len();
            assert_eq!(
                returned.pilots.len(),
                flown,
                "every launched pilot has a runtime report"
            );
            assert!(
                returned
                    .pilots
                    .iter()
                    .all(|p| p.kills.is_some() && p.ejected.is_some())
            );
        }
        println!(
            "selftest-campaign: outcome {}, {} objectives, {} Mechs damaged",
            returned.result.outcome_code,
            returned.result.objectives.len(),
            returned.damage.len()
        );
        shell.mission_returned(returned);
    }
    println!("selftest-campaign: the shell is at {:?}", shell.screen);

    let fatal_movie = ending.trim() == "destroyed";
    if fatal_movie {
        assert_eq!(
            shell.cinematic(),
            Some(mercs_shell::shell::Cinematic::Death)
        );
        assert!(shell.debrief.is_none(), "death must precede settlement");
    }

    {
        let mut front = ShellApp::new(&archive, &mut shell, window.take());
        // **`MERCS_SELFTEST_FRAMES` holds the debrief up**, so that a run
        // can be looked at from outside the process: the one thing this
        // harness cannot check is whether what it painted reached the glass.
        //
        // **The default is 120 because the claim below needs a sample.** A
        // settled screen still uploads twice while the toolkit lays itself out,
        // and over eight composites that is a quarter of the frames — so the
        // residency assertion could never pass at eight, and had been failing
        // since it was written. 120 is the figure the milestone measured; two
        // uploads over it is the claim, and it holds.
        front.budget = Some(
            std::env::var("MERCS_SELFTEST_FRAMES")
                .ok()
                .and_then(|v| v.trim().parse().ok())
                .unwrap_or(120),
        );
        front.shot = Some("debrief".into());
        if fatal_movie {
            front.budget = None;
            front.movie_test_until = Some(Instant::now() + Duration::from_secs(30));
            front.movie_test_exit_screen = Some(mercs_shell::Screen::Title);
            front.shot = Some("death".into());
        }
        if let Err(error) = event_loop.run_app_on_screen(&mut front) {
            println!("selftest-campaign: the debrief's loop stopped: {error}");
            return;
        }
        println!(
            "selftest-campaign: the debrief drew {} frames and put {} of them on the window{}",
            front.frames,
            front.presented,
            front.traffic()
        );
        assert!(
            front.presented > 0,
            "the debrief never reached the window, which is what a frozen mission looks like"
        );
        // **The resident layer's own claim**, held here rather than trusted:
        // a screen nobody is touching repaints a handful of times as the
        // toolkit settles and then stands, so the uploads must fall well
        // short of the frames. Without the claim this is a full-frame
        // upload every frame, which is what it used to be.
        if fatal_movie {
            assert_eq!(front.shell.screen, mercs_shell::Screen::Title);
            assert!(front.shell.career.is_none());
            assert!(
                front.movie_test_mid_saved,
                "the death movie never reached a decoded frame"
            );
            assert!(front.notice.is_none(), "{:?}", front.notice);
            if std::env::var("MERCS_SELFTEST_FMV_RESIZE").as_deref() == Ok("1") {
                assert_eq!((front.layer.width, front.layer.height), (1024, 768));
            }
        } else if let Some(device) = &front.device {
            let (uploads, composites) = device.screen_traffic();
            assert!(
                composites >= 8 && uploads * 4 < composites,
                "the screen layer is not resident: {uploads} uploads over {composites} composites"
            );
        }
        window = reusable(front.window.take());
    }
    drop(window);
    if !fatal_movie {
        let records = shell.records().unwrap();
        assert_eq!(records.missions_flown, 1);
        assert!(
            records
                .pilots
                .iter()
                .filter(|p| p.stats.missions_flown == 1)
                .count()
                >= 2
        );
        let saved = SaveStore::new(root.clone())
            .load("autosave")
            .expect("settled career save");
        assert_eq!(&saved.career.records, records);
        println!("selftest-campaign: pilot records survived settlement and save/reload");
    }
    let _ = std::fs::remove_dir_all(&root);
    println!("selftest-campaign: ok");
}

/// **The window a finished event loop leaves for the next handler**, or `None` where
/// it cannot be reused.
///
/// On macOS, winit 0.30 closes every window when a loop exits (`notify_windows_of_exit`,
/// winit issue #4135), and a closed `NSWindow` does not come back: handing it on left
/// the shell drawing into a window that was no longer on screen, which the owner saw
/// as the game vanishing on founding a company. There the next handler opens its own
/// window, so every shell-to-mission change is a new window; elsewhere the window
/// is handed on as before. **On macOS the window and its device are handed on
/// instead** (`crate::handover`, with winit patched to close no window when a run
/// ends), so nothing is handed on here.
pub(crate) fn reusable(window: Option<Arc<Window>>) -> Option<Arc<Window>> {
    if cfg!(target_os = "macos") {
        None
    } else {
        window
    }
}

/// How a mission's flights ended, restarts as the other preset and all (X1).
enum Flown {
    /// The last flight, over or left, and its scene's closure.
    Done(Box<App>, Vec<(String, Vec<u8>)>),
    /// A restart's mission did not assemble; the window came back.
    NotAssembled(Option<Arc<Window>>),
    /// The event loop stopped.
    Stopped,
}

/// **Fly a mission, and again under the other preset** for as long as its
/// flights end asking to (X1, `preset_restart`): nothing of an abandoned
/// attempt is settled or returned, only the last flight is handed back, and
/// the launch's ruleset rides through to its return
/// (`MissionReturn::launched_under`).
fn fly_restarting(
    event_loop: &mut EventLoop<()>,
    mut app: App,
    mut closure: Vec<(String, Vec<u8>)>,
    relaunch: &crate::preset_restart::Relaunch<'_>,
) -> Flown {
    app.restart.offered = true;
    let flown = loop {
        // The device filled before the flight's loop runs (Linux, ADR 0315).
        #[cfg(target_os = "linux")]
        {
            let _breathing = crate::flight_loading::Breathing::new(event_loop);
            app.fill_ahead();
        }
        if let Err(error) = event_loop.run_app_on_screen(&mut app) {
            eprintln!("the mission's event loop stopped: {error}");
            break Flown::Stopped;
        }
        let Some(target) = app.restart.requested() else {
            break Flown::Done(Box::new(app), closure);
        };
        let restarted = {
            let _breathing = crate::flight_loading::Breathing::new(event_loop);
            crate::preset_restart::restart(app, relaunch, target)
        };
        match restarted {
            Ok(restarted) => {
                app = restarted.app;
                closure = restarted.closure;
            }
            Err(window) => break Flown::NotAssembled(window),
        }
    };
    // The next mission the shell launches reads its levers again.
    crate::preset_restart::set_levers_resolved(false);
    flown
}

/// The campaign: the shell and the missions it launches, alternating on
/// one event loop and one window until the player quits.
/// **The commander's co-op flight** (ADR 0222 §2, §11): his own client
/// into his own match host over the loopback, by the net game's path
/// (`net_play::play`, as the MULTIPLAYER page's JOIN), seated by his
/// identity; then the match ended if he left it early and the mission
/// settled through the lobby, the shell at the debrief with the co-op
/// panel. Whether the player asked to close the game.
fn fly_coop(
    event_loop: &mut EventLoop<()>,
    window: &mut Option<Arc<Window>>,
    archive: &Archive,
    path: &str,
    shell: &mut Shell,
    flight: &crate::coop_host::Flight,
    extra: &[String],
) -> bool {
    crate::resident_world::textures::traced::stop();
    let sound = crate::audio::SoundHost::open(archive.bytes());
    let arguments = flight.arguments(extra);
    println!("coop: the commander flies at {}", flight.at);
    let music = crate::net_play::own_music(shell);
    let outcome = crate::net_play::play(
        event_loop,
        window,
        archive.bytes(),
        path,
        &arguments,
        sound,
        music,
    );
    let quit = matches!(outcome, Ok(true));
    let refused = outcome.err().map(|n| n.console());
    if let Err(why) = crate::coop_host::with(|h| h.finish(shell)) {
        println!("coop: not settled: {why}");
        if shell.screen == mercs_shell::Screen::Mission {
            shell.stand_down();
            if let Some(contract) = &mut shell.contract {
                contract.mission_pending = false;
            }
        }
        shell.notice = Some(match refused {
            Some(flown) => format!("The co-op mission was not flown: {flown} ({why})"),
            None => format!("The co-op mission was not settled: {why}"),
        });
    }
    quit
}

pub fn run(bytes: Vec<u8>, path: String) {
    let archive = match Archive::open(bytes) {
        Ok(archive) => archive,
        Err(error) => {
            eprintln!("the archive could not be indexed for the campaign: {error}");
            return;
        }
    };
    let archive = bind_random_catalog(archive, &path);
    let base = SaveStore::root_from(env_path("MERCS_SAVES"), data_dir());
    let root = match mercs_addons::active().and_then(|a| a.save_root(&base)) {
        Ok(root) => root,
        Err(reason) => {
            eprintln!("ADDONS: cannot open career saves: {reason}");
            return;
        }
    };
    println!("saves: {}", root.display());
    let mut shell = Shell::new(
        SaveStore::new(root).with_addons(mercs_addons::active().ok().and_then(|a| a.pin())),
    );
    crate::launcher_api::start(&mut shell, archive.bytes());
    // A new handler is also built after every flight. Only the launcher's
    // initial Play visits the opening, never a shortcut to a particular page.
    let mut opening = crate::opening::Opening::for_launch();
    let _vr_campaign = crate::vr_frames::campaign();
    let mut event_loop = crate::event_loop_or_exit();
    event_loop.set_control_flow(ControlFlow::Poll);
    let mut window: Option<Arc<Window>> = None;
    // **The old texture caches' level 1** (P9, the owner's Q12 of stage 5):
    // what nothing reads any more, pruned once a run on a thread of its own;
    // never sky/, the 1024 textures or anything a current recipe reads.
    crate::resident_world::textures::prune::at_shell_start();
    // **The traced textures, built once from the player's own game files**
    // (P7, the owner's Q20): at the shell's start, on half the machine's
    // threads, its progress drawn over the screens; stopped while a mission
    // flies and taken up again when it returns.
    loop {
        crate::resident_world::textures::traced::start(archive.bytes());
        shell.prepare_random_offers(&archive);
        shell.prepare_calendar(&archive);
        shell.mend_archive_text(&archive);
        shell.mend_fixed_components(&archive);
        let (effect, _transition) = {
            let mut front = ShellApp::new(&archive, &mut shell, window.take());
            front.opening = opening.take();
            if let Err(error) = event_loop.run_app_on_screen(&mut front) {
                eprintln!("the shell's event loop stopped: {error}");
                return;
            }
            window = reusable(front.window.take());
            let transition = (front.loading && !front.vr.wanted()).then(|| {
                crate::flight_loading::Transition::new(&mut front.device, &mut front.layer)
            });
            (front.effect.take(), transition)
        };
        // **A net game from the title's MULTIPLAYER page** (ADR 0141): the
        // command line's own path in, on this loop and window, back to the
        // page when it ends, with why if it failed.
        if let Some(arguments) = crate::net_shell::take_join() {
            crate::resident_world::textures::traced::stop();
            let sound = crate::audio::SoundHost::open(archive.bytes());
            println!("audio: {}", sound.description());
            let outcome = crate::net_play::play(
                &mut event_loop,
                &mut window,
                archive.bytes(),
                &path,
                &arguments,
                sound,
                crate::net_play::own_music(&shell),
            );
            let quit = matches!(outcome, Ok(true));
            crate::net_shell::with(|page| page.returned(outcome.err()));
            if quit {
                break;
            }
            continue;
        }
        // **A co-op mission** (ADR 0222 §11): the commander flies through
        // the net game's path against his own match host, then the lobby
        // settles it.
        if matches!(effect, Some(Effect::Launch(_)))
            && let Some(flight) = crate::coop_host::with(crate::coop_host::Host::take_flight)
        {
            if fly_coop(
                &mut event_loop,
                &mut window,
                &archive,
                &path,
                &mut shell,
                &flight,
                &[],
            ) {
                break;
            }
            continue;
        }
        match effect {
            Some(Effect::Launch(launch)) => {
                if mercs_addons::active()
                    .ok()
                    .and_then(|a| a.durability_scale())
                    .is_some()
                {
                    shell.notice =
                        Some("Disable the ADDONS durability pack to fly career missions.".into());
                    shell.stand_down();
                    if let Some(contract) = &mut shell.contract {
                        contract.mission_pending = false;
                    }
                    continue;
                }
                // The window's loop turns while the mission is assembled
                // (Linux, ADR 0315), so the desktop finds the game answering.
                let breathing = crate::flight_loading::Breathing::new(&mut event_loop);
                crate::resident_world::textures::traced::stop();
                let sound = crate::audio::SoundHost::open(archive.bytes());
                println!("audio: {}", sound.description());
                println!("audio: {}", sound.bank_description());
                let Some(MissionBuild {
                    client, closure, ..
                }) = build_mission(archive.bytes(), &path, &[], None, Some(&launch), sound)
                else {
                    shell.notice = Some(format!(
                        "The scene {} did not assemble into a mission.",
                        launch.scene
                    ));
                    shell.stand_down();
                    if let Some(contract) = &mut shell.contract {
                        contract.mission_pending = false;
                    }
                    continue;
                };
                breathing.end();
                let launch = *launch;
                let flight = Flight {
                    launch: launch.clone(),
                    career_flies: career_lance_reaches(&closure),
                    abandoned: false,
                    flies_again: shell.abort_flies_again(),
                    over_since: None,
                };
                let mut app = App::new(client, window.take(), Some(flight));
                app.shell_behind = true;
                // **Restarted as the other preset** (X1), as often as the
                // player asks: an abandoned attempt settles nothing, and the
                // last flight's result is the mission's.
                let relaunch = crate::preset_restart::Relaunch {
                    bytes: archive.bytes(),
                    path: &path,
                    arguments: &[],
                    requested_mech: None,
                    launch: Some(&launch),
                };
                let (mut app, closure) = match fly_restarting(
                    &mut event_loop,
                    app,
                    closure,
                    &relaunch,
                ) {
                    Flown::Done(app, closure) => (*app, closure),
                    Flown::Stopped => return,
                    Flown::NotAssembled(back) => {
                        window = back;
                        shell.notice = Some(format!(
                            "The scene {} did not assemble again under the other preset; the attempt is not recorded.",
                            launch.scene
                        ));
                        shell.stand_down();
                        if let Some(contract) = &mut shell.contract {
                            contract.mission_pending = false;
                        }
                        continue;
                    }
                };
                let returned = app
                    .campaign
                    .as_ref()
                    .map(|flight| mission_return(&app, flight, &closure));
                let quit = app.quit_requested;
                window = reusable(app.window.take());
                drop(app);
                // **A quit settles the mission first**: the result — a
                // failure, if it was still being flown — goes through the
                // debrief's settlement, which autosaves, and only then does
                // the game close. See ADR 0031.
                if let Some(returned) = returned {
                    shell.mission_returned(returned);
                }
                if quit {
                    break;
                }
            }
            // **Instant Action**: the environment's mission, or with the
            // lever the one the setup page built (ADR 0274), flown outside
            // any career; either returns to the shell loop, the page's
            // record as it was.
            Some(effect @ (Effect::InstantAction | Effect::InstantActionMission(_))) => {
                let mut launch = match effect {
                    Effect::InstantActionMission(launch) => Some(*launch),
                    _ => None,
                };
                if let Some(scale) = mercs_addons::active()
                    .ok()
                    .and_then(|a| a.durability_scale())
                {
                    if shell.ruleset.rules != Ruleset::ENHANCED.rules {
                        let reason = "Custom ADDONS durability requires Enhanced. Select Enhanced or disable the rule pack.".to_owned();
                        if let Some(page) = &mut shell.instant_action {
                            page.refusal = Some(reason.clone());
                        }
                        shell.notice = Some(reason);
                        continue;
                    }
                    if let Some(mission) = &mut launch {
                        mission.ruleset.rules.durability_scale = scale;
                    }
                }
                let breathing = crate::flight_loading::Breathing::new(&mut event_loop);
                crate::resident_world::textures::traced::stop();
                let sound = crate::audio::SoundHost::open(archive.bytes());
                let Some(MissionBuild { client, scene, .. }) =
                    build_mission(archive.bytes(), &path, &[], None, launch.as_ref(), sound)
                else {
                    let refusal = match &launch {
                        Some(launch) => format!("The scene {} did not assemble.", launch.scene),
                        None => "No scene in the archive assembled.".into(),
                    };
                    if let Some(page) = &mut shell.instant_action {
                        page.refusal = Some(refusal.clone());
                    }
                    shell.notice = Some(refusal);
                    continue;
                };
                breathing.end();
                if let Some(launch) = &launch {
                    let typed = shell.instant_action.as_ref().map_or(0, |page| page.seed);
                    println!("{}", instant_action_seated(launch, typed, &scene, &client));
                }
                let mut app = App::new(client, window.take(), None);
                app.shell_behind = true;
                let relaunch = crate::preset_restart::Relaunch {
                    bytes: archive.bytes(),
                    path: &path,
                    arguments: &[],
                    requested_mech: None,
                    launch: launch.as_ref(),
                };
                let mut app = match fly_restarting(&mut event_loop, app, Vec::new(), &relaunch) {
                    Flown::Done(app, _) => app,
                    Flown::Stopped => return,
                    Flown::NotAssembled(back) => {
                        window = back;
                        shell.notice =
                            Some("The scene did not assemble again under the other preset.".into());
                        continue;
                    }
                };
                if app.quit_requested {
                    break;
                }
                window = reusable(app.window.take());
            }
            Some(Effect::Quit) | None => break,
            Some(Effect::None | Effect::Saved(_) | Effect::Loaded(_)) => {}
        }
    }
}

/// **What an Instant Action launch seated** (ADR 0274), one line for the
/// log: the scene, the seed, the player's Mech and lance as the session
/// seated them, and each enemy star's Mechs as the launch wrote them.
fn instant_action_seated(
    launch: &mercs_campaign::career::Launch,
    typed: u32,
    scene: &str,
    client: &crate::Client,
) -> String {
    let generated = launch.generated.as_ref();
    let mut stars: Vec<String> = generated
        .map(|g| {
            g.resources
                .iter()
                .filter(|(name, _)| name.starts_with("en") && name.ends_with("star"))
                .map(|(name, bytes)| {
                    let configurations = mercs_formats::bwd::parse(bytes)
                        .ok()
                        .and_then(|file| mercs_formats::bwd::actor_spawn_records(bytes, &file).ok())
                        .map(|records| {
                            records
                                .iter()
                                .map(|r| {
                                    format!(
                                        "{}{:?}",
                                        r.configuration_name,
                                        &r.serialized_state[..5]
                                    )
                                })
                                .collect::<Vec<_>>()
                                .join("+")
                        })
                        .unwrap_or_default();
                    format!("{name}={configurations}")
                })
                .collect()
        })
        .unwrap_or_default();
    stars.sort();
    let lance: Vec<&str> = launch
        .lance
        .iter()
        .map(|slot| slot.mech.designation.as_str())
        .collect();
    format!(
        "instant-action: scene {} rules {:?} seed {typed} (mixed {}) year {} player {} (seated chassis {}) lance [{}] actors [{}] enemy {}",
        scene,
        launch.ruleset.rules.preset(),
        generated.map_or(0, |g| g.seed),
        generated.map_or(0, |g| g.year),
        launch.player.mech.designation,
        client.player_chassis,
        lance.join(", "),
        client.actor_chassis.join(", "),
        stars.join(" "),
    )
}

/// The shell as a window handler: the toolkit's screens on the software
/// frame, presented through `softbuffer`, until an effect the loop must
/// carry out.
struct ShellApp<'a> {
    opening: Option<crate::opening::Opening>,
    /// The credits while they roll (ADR 0339).
    credits: Option<crate::credits::Roll>,
    vr: crate::vr_frames::VrFrames,
    pointers: crate::vr_shell::Pointers,
    environment: crate::shell_environment::Environment,
    /// The shell music (ADR 0030). It lives here rather than in `run` so
    /// that launching a mission drops it, which stops the bed and releases
    /// the output stream without a rule about missions anywhere.
    music: crate::music::Music,
    /// The original shell's own sounds, beside the music rather than
    /// instead of it: the owner asked for both at once, and they mix at
    /// the device. Here for the same reason the music is — launching a
    /// mission drops it, which releases the output stream with no rule
    /// about missions anywhere.
    sound: crate::shell_sound::ShellSound,
    letter: crate::letter::Letter,
    world_ready: bool,
    media: crate::media::Player,
    movie_test_until: Option<std::time::Instant>,
    movie_test_mid_saved: bool,
    movie_test_exit_screen: Option<mercs_shell::Screen>,
    archive: &'a Archive,
    shell: &'a mut Shell,
    window: Option<Arc<Window>>,
    /// **The window's one presentation path, when there is a device.**
    ///
    /// A screen is drawn on the software path — section 2.4 — but it must
    /// reach the glass by whatever last presented to the window, and after a
    /// mission that is the hardware device. A window that a Vulkan swapchain
    /// has presented to goes on showing that swapchain's last image: the
    /// blits a `softbuffer` surface makes to it afterwards return `Ok` and
    /// are never seen, so the shell painted a debrief at full rate into its
    /// own framebuffer while the window sat on the mission's final frame.
    /// That is the lock-up the owner reported on the third and fourth
    /// campaign flights, and it is why this is not a `softbuffer` surface
    /// alone. `Hardware::show` exists for exactly this — it was built so the
    /// run-time renderer switch could present the period rasteriser's frame
    /// — and the surface below is the fallback for a machine with no device.
    device: Option<hardware::Hardware>,
    surface: Option<softbuffer::Surface<Arc<Window>, Arc<Window>>>,
    /// **The screen's layer, kept between frames**, cleared transparent and
    /// painted when the screen changed. The device holds it against
    /// `revision` and composites it over its own cleared frame, so a settled
    /// screen costs a pass and no upload — the milestone's resident screen
    /// layer, which replaces the whole-framebuffer upload `Hardware::show`
    /// was doing on every frame of a shell that had not changed.
    layer: Framebuffer,
    revision: u64,
    /// **The preview studio** (ADR 0310, `MERCS_PREVIEW_STUDIO`): Instant
    /// Action's and the multiplayer page's Mech drawn by the device between
    /// the frame's backdrop and `layer`, over `underlay`, what the interface
    /// drew under its lane (`ui::UiPaint::paint_underlay`), held against
    /// `underlay_revision`.
    studio: crate::preview_studio::Studio,
    underlay: Framebuffer,
    underlay_revision: u64,
    /// The opaque frame, composed on the CPU **only when something needs
    /// one**: a machine with no device, whose `softbuffer` surface takes
    /// pixels, and the self-test's picture.
    frame: Framebuffer,
    ui: ui::UiHost,
    paint: Option<ui::UiPaint>,
    repaint_due: bool,
    /// When the last frame was asked for, for the shell's frame cap
    /// ([`shell_frame_period`]).
    last_frame: Option<std::time::Instant>,
    /// Whether an Alt (Option) key is held, for `Alt+Enter`.
    alt_held: bool,
    effect: Option<Effect>,
    notice: Option<String>,
    attached: bool,
    loading: bool,
    /// Frames to draw before leaving the loop of its own accord, for
    /// [`selftest_flight`]. `None` is a player's shell, which leaves only
    /// when he asks it to.
    budget: Option<u64>,
    frames: u64,
    /// Where to write the last frame, for the same.
    shot: Option<String>,
    /// Frames actually put on the window, and whether a refusal has been
    /// reported. See [`Self::refuse`].
    presented: u64,
    refused: bool,
    /// **The scenery the screens stand over**, built once and kept.
    ///
    /// `None` until the career is founded and the archive has been asked, and
    /// `Some` with an empty face list if it could not be built — so a machine
    /// that cannot assemble one draws a black field and goes on working rather
    /// than trying again every frame. See [`crate::hangar`].
    hangar: Option<crate::hangar::Hangar>,
    /// Whether the device has been given the hangar's images.
    hangar_resident: bool,
    /// **A new device being opened after a loss** (`recover_device`): when
    /// to try next and how many tries have failed. `None` while the device
    /// is well.
    reopening: Option<(std::time::Instant, u32)>,
    /// How far the view has drifted around the hall, in radians.
    hangar_turn: f32,
    /// **The title's live backdrop** (`crate::title_scene`), drawn by the
    /// device under the title in place of the hall; whether the title was
    /// on the screen at the last layout, and whether the backdrop is
    /// resident, in which case the title leaves out its still.
    title: crate::hardware::title_backdrop::Title,
    title_up: bool,
    title_live: bool,
    /// The traced textures' build's progress last drawn (P7): the shell
    /// repaints when it moves.
    traced_revision: u64,
    /// **The game controller in the shell** (ADR 0034): the pad as it was
    /// last turn, its held-direction repeat, and when it was last read.
    pad_before: crate::pad::PadState,
    pad_repeat: crate::pad_bindings::MenuRepeat,
    /// What was held when the pad last changed hands, let go until released
    /// (`HandoverLatch`), and whether the Controls page had the pad last turn.
    pad_latch: crate::pad_bindings::HandoverLatch,
    pad_was_taken: bool,
    /// **The flight devices in the shell** (ADR 0110, phase 5): their hats
    /// and first two buttons as the pad's menu steps (`devices::nav`), and
    /// the last of their input the focus log said.
    device_nav: crate::devices::nav::Nav,
    device_input_logged: crate::devices::nav::MenuInput,
    /// **The look the first-connect prompt offers under**: the shell's
    /// ruleset with the environment's overrides laid over (the launcher's
    /// Classic block), as the next flight resolves it; kept per ruleset.
    prompt_look: Option<(Ruleset, bool)>,
    /// The player's own stick settings, read again when the Controls page
    /// closes, since that is where they change.
    pad_settings: crate::pad_bindings::PadSettings,
    /// Whether this window is the one in front; the pad reads at rest while
    /// it is not, since A here can buy, sell and delete.
    occluded: bool,
    focused: bool,
    pad_read_at: std::time::Instant,
    /// Whether the pad was used since the keyboard or the mouse last was,
    /// and the on-screen keyboard it types with while a text field has the
    /// focus. See [`crate::osk`].
    pad_driving: bool,
    /// **The button pictures' gate** (ADR 0303): the pad last stepped,
    /// until a key, a click, a touch, the wheel or the mouse moved.
    pictures: crate::pad_badges::Gate,
    /// **The pad driven by a script**, `MERCS_SHELL_PAD_SCRIPT`: menu steps
    /// pressed at given frames, through the same path the pad's own take
    /// (see [`pad_script`]). And `MERCS_PAD_FOCUS_LOG=1`, which prints where
    /// the focus rests after each run of the toolkit. The instruments for a
    /// screen the pad cannot reach in flight and can in a test.
    pad_script: Vec<(u64, crate::pad_bindings::MenuNav)>,
    /// **The Controls page driven by a file**,
    /// `MERCS_CONTROLS_PAGE_SCRIPT` (`crate::controls_page::PageScript`),
    /// for a desk nobody sits at.
    page_script: Option<crate::controls_page::PageScript>,
    focus_log: bool,
    last_focus: Option<String>,
    keyboard: crate::osk::Keyboard,
    keyboard_shown: bool,
}

/// **The shell's menu steps this frame** from the pad's state now and
/// before, `seconds` apart, and the flight devices' (`MenuRepeat`). A held
/// repeats on a ringed value (`ui::pad_value`), as a held direction does.
///
/// **LT and RT jump between the screen's panels** (`ui::pad_panel`), a pull
/// a jump, in the shell alone: the mission menu and the flight devices read
/// their steps elsewhere. **Not the VR hand controllers' triggers**
/// (`PadState::hands`): each is its hand's laser click in the VR shell, and
/// the laser reaches any panel by itself. **Nor the hands' Menu**: their
/// menu button is the lasers' back in the VR shell (`vr_shell::Pointers`),
/// and a step here as well made one press act twice.
fn shell_menu_steps(
    repeat: &mut crate::pad_bindings::MenuRepeat,
    ui: &ui::UiHost,
    now: &crate::pad::PadState,
    before: &crate::pad::PadState,
    seconds: f32,
    devices: &crate::devices::nav::MenuInput,
) -> Vec<crate::pad_bindings::MenuNav> {
    use crate::pad::PadButton;
    use crate::pad_bindings::MenuNav;
    repeat.repeat_accept(ui.focus_on_value());
    let mut steps = repeat.steps_with(now, before, seconds, devices);
    if now.hands {
        steps.retain(|step| *step != MenuNav::Menu);
    }
    if now.connected && !now.hands {
        for (trigger, step) in [
            (PadButton::LeftTrigger, MenuNav::PreviousPanel),
            (PadButton::RightTrigger, MenuNav::NextPanel),
        ] {
            if now.pressed(before, trigger) {
                steps.push(step);
            }
        }
    }
    // **The Mechlab's buttons** (ADR 0302): LB and RB, X, Y and View, a
    // press a step, the VR hands' too (their grips are the bumpers, their
    // face buttons a pad's).
    if now.connected {
        for (button, step) in [
            (PadButton::LeftBumper, MenuNav::LeftBumper),
            (PadButton::RightBumper, MenuNav::RightBumper),
            (PadButton::West, MenuNav::West),
            (PadButton::North, MenuNav::North),
            (PadButton::View, MenuNav::View),
        ] {
            if now.pressed(before, button) {
                steps.push(step);
            }
        }
    }
    steps
}

/// Whether this frame has a press that asks to skip the credits: any of the
/// pad's buttons, or a step a flight device's button (or a script) made.
fn skips_credits(
    now: &crate::pad::PadState,
    before: &crate::pad::PadState,
    steps: &[crate::pad_bindings::MenuNav],
) -> bool {
    use crate::pad_bindings::MenuNav as Nav;
    (now.connected
        && crate::pad::PadButton::ALL
            .iter()
            .any(|&button| now.pressed(before, button)))
        || steps
            .iter()
            .any(|step| !matches!(step, Nav::Up | Nav::Down | Nav::Left | Nav::Right))
}

/// **One frame's pad steps through the shell** (`ShellApp::read_pad`'s
/// tail, and a test's way in): the on-screen keyboard's, B's chain of
/// backs, Menu's LAUNCH, and the rest as the focus's moves and presses.
/// `page_open` is whether the Controls page is open. The effect a step
/// produced.
fn route_pad_steps(
    ui: &mut ui::UiHost,
    keyboard: &mut crate::osk::Keyboard,
    shell: &mut Shell,
    archive: &Archive,
    page_open: bool,
    steps: Vec<crate::pad_bindings::MenuNav>,
) -> Option<Effect> {
    use crate::pad_bindings::MenuNav;
    let mut effect = None;
    for step in steps {
        // **A text field the pad rests on is a widget like any other**:
        // its steps move on, and A opens the keys on it (the owner,
        // 2026-12-05: "Lets make it on A"; on the desktop too since the
        // controller's traps, where a walk up the Mechlab's inventory was
        // caught in its search). With the keys open the steps type,
        // until DONE or Menu; B deletes, and **on an empty field puts the
        // keys away** (the keyboard's line says so). The touch keyboard's
        // Menu presses the field's own last key (NEXT, DONE, SEND) in its
        // next pass.
        let touch = keyboard.board() && ui.fits_touch();
        let field = ui.text_field().is_some();
        let focused = ui.context().memory(egui::Memory::focused);
        let desk = !touch && field && crate::osk::desk_open(ui.context());
        if field && step == MenuNav::Accept && !ui.keyboard_open() && !desk {
            if touch {
                keyboard.press_accept();
            } else {
                crate::osk::set_desk(ui.context(), focused);
            }
            continue;
        }
        if desk || ui.keyboard_open() {
            let empty = focused.and_then(|id| crate::osk::field_empty(ui.context(), id));
            if step == MenuNav::Back && empty == Some(true) {
                crate::osk::set_desk(ui.context(), None);
                crate::osk::close(ui.context());
                continue;
            }
            match keyboard.step(step) {
                Some(crate::osk::Typed::Text(text)) => ui.push_text(&text),
                Some(crate::osk::Typed::Delete) => ui.push_key(egui::Key::Backspace),
                Some(crate::osk::Typed::Done) if touch => {
                    keyboard.press_menu();
                }
                Some(crate::osk::Typed::Done) => {
                    crate::osk::set_desk(ui.context(), None);
                    ui.push_key(egui::Key::Tab);
                }
                None => {}
            }
            continue;
        }
        // **The store's quantity window** takes every step while it is up
        // (its B before B's chain), and A on a store row opens it, going on
        // to press the row, which picks it as before.
        if screens::store_screen::quantity_step(ui.context(), shell, step) {
            continue;
        }
        match step {
            MenuNav::Back
                if shell.screen == mercs_shell::Screen::Options && screens::close_detail() => {}
            // **B steps back before it leaves** the Mechlab: its question,
            // a window or a page of its own first.
            MenuNav::Back if screens::lab_back(ui.context(), shell) => {}
            crate::pad_bindings::MenuNav::Back if screens::design_bay::back() => {}
            crate::pad_bindings::MenuNav::Back if crate::net_shell::with(|p| p.open) => {
                crate::net_shell::with(|p| {
                    if !p.decline_seat() {
                        p.close();
                    }
                });
            }
            crate::pad_bindings::MenuNav::Back if page_open => {
                crate::controls_page::with(crate::controls_page::Page::close);
            }
            crate::pad_bindings::MenuNav::Back if screens::touch_ask_back(ui.context()) => {}
            crate::pad_bindings::MenuNav::Back => {
                let _ = shell.back();
            }
            // **The Mechlab's buttons** (ADR 0302): LB and RB the section, X
            // strips, Y fits, Menu applies, View discards or cancels.
            step if screens::lab_button(ui, shell, archive, step) => {}
            // **START on Instant Action's setup page is LAUNCH** (ADR
            // 0274): the walk's last stop is a long way down.
            crate::pad_bindings::MenuNav::Menu if shell.instant_action_open() => {
                let produced = screens::design_bay::launch(shell, archive);
                if !matches!(produced, Effect::None) {
                    effect = Some(produced);
                }
            }
            crate::pad_bindings::MenuNav::Menu => {}
            step => ui.push_pad_step(step),
        }
    }
    effect
}

impl<'a> ShellApp<'a> {
    fn resize(&mut self, width: u32, height: u32) {
        if width == 0 || height == 0 {
            return;
        }
        set_window_size(width, height);
        // Keep the shell in headset space. Only the mirror follows desktop
        // resizing. Do not change the global frame dimensions for the flight.
        if self.vr.eye_frame().is_some() && self.surface.is_none() {
            let (w, h) = crate::vr_shell::SHELL_SIZE;
            if (self.layer.width, self.layer.height) != (w, h) {
                self.layer = Framebuffer::new(w, h);
                self.frame = Framebuffer::new(w, h);
                self.paint = None;
                self.revision = ui::next_revision();
                if let Some(device) = &mut self.device {
                    device.resize_frame(w, h);
                }
            }
            if let Some(device) = &mut self.device {
                device.resize_surface(width, height);
            }
            self.repaint_due = true;
            return;
        }
        // **A fixed frame** (`render_size`): the layers keep it and only the
        // device's surface follows the window. Softbuffer, there only when
        // the device would not open, presents texel for texel, so there the
        // frame follows the window as before.
        if render_size().is_some() && self.surface.is_none() {
            if let Some(device) = &mut self.device {
                device.resize_surface(width, height);
            }
            self.repaint_due = true;
            return;
        }
        // **A frame kept to the panel's pixels** (`panel`, macOS): a window
        // larger than the panel draws a frame scaled down to it, which the
        // device shows fitted to the window. Softbuffer's frame is the
        // window's.
        let (frame_width, frame_height) = if self.surface.is_none() {
            if let Some(window) = &self.window {
                crate::panel::observe(window);
            }
            crate::panel::frame_for((width, height))
        } else {
            (width, height)
        };
        let apart = (frame_width, frame_height) != (width, height);
        set_frame_size(frame_width, frame_height);
        if (frame_width, frame_height) == (self.layer.width, self.layer.height) {
            // The frame kept, the window perhaps not: the surface follows it.
            if let Some(device) = &mut self.device {
                device.resize_surface(width, height);
            }
            return;
        }
        self.layer = Framebuffer::new(frame_width, frame_height);
        self.frame = Framebuffer::new(frame_width, frame_height);
        self.paint = None;
        self.revision = ui::next_revision();
        self.repaint_due = true;
        if let Some(device) = &mut self.device {
            if apart {
                device.resize_frame(frame_width, frame_height);
                device.resize_surface(width, height);
            } else {
                device.resize(frame_width, frame_height);
            }
        }
    }

    fn new(archive: &'a Archive, shell: &'a mut Shell, window: Option<Arc<Window>>) -> Self {
        let mut ui = ui::UiHost::new();
        ui.set_reference_height(theme::frame::HEIGHT);
        // The touch shell (Android, `MERCS_TOUCH_SHELL=on`) lays out on
        // the kit's fitted 960 x 440 frame; see `ui::touch`.
        ui.fit_touch_frame();
        // On the touch frame the game's keyboard is the board's
        // (`crate::osk`), pressed by a finger.
        let mut keyboard = crate::osk::Keyboard::default();
        keyboard.set_board(ui.fits_touch());
        Self {
            opening: None,
            credits: None,
            vr: crate::vr_frames::VrFrames::for_shell(),
            pointers: Default::default(),
            archive,
            media: crate::media::Player::default(),
            music: crate::music::Music::new(),
            sound: crate::shell_sound::ShellSound::new(),
            letter: Default::default(),
            environment: Default::default(),
            world_ready: false,
            movie_test_until: None,
            movie_test_mid_saved: false,
            movie_test_exit_screen: None,
            shell,
            window,
            device: None,
            surface: None,
            layer: Framebuffer::new(frame_width(), frame_height()),
            revision: ui::next_revision(),
            studio: crate::preview_studio::Studio::default(),
            underlay: Framebuffer::new(1, 1),
            underlay_revision: ui::next_revision(),
            frame: Framebuffer::new(frame_width(), frame_height()),
            ui,
            paint: None,
            repaint_due: true,
            last_frame: None,
            alt_held: false,
            effect: None,
            notice: None,
            attached: false,
            loading: false,
            budget: None,
            frames: 0,
            shot: None,
            presented: 0,
            refused: false,
            hangar: None,
            hangar_resident: false,
            reopening: None,
            hangar_turn: 0.0,
            title: crate::hardware::title_backdrop::Title::default(),
            title_up: false,
            title_live: false,
            traced_revision: 0,
            pad_before: crate::pad::PadState::default(),
            pad_repeat: crate::pad_bindings::MenuRepeat::default(),
            // A shell is built again after every mission, load and save, and
            // the button that asked for it is still down when it starts.
            pad_latch: crate::pad_bindings::HandoverLatch::swallowing_first_frame(),
            pad_was_taken: false,
            device_nav: crate::devices::nav::Nav::default(),
            device_input_logged: crate::devices::nav::MenuInput::default(),
            prompt_look: None,
            pad_settings: crate::pad_bindings::Controls::load().settings,
            occluded: false,
            focused: true,
            pad_read_at: std::time::Instant::now(),
            pad_driving: false,
            pictures: crate::pad_badges::Gate::default(),
            pad_script: pad_script(),
            page_script: crate::controls_page::PageScript::from_env(),
            focus_log: std::env::var("MERCS_PAD_FOCUS_LOG").is_ok_and(|v| v == "1"),
            last_focus: None,
            keyboard,
            keyboard_shown: false,
        }
    }

    /// **The Controls page's script steps due**: `open` opens Options on
    /// the page's FLIGHT DEVICES, `quit` leaves the game, the rest are
    /// the page's own.
    fn drive_controls_page(&mut self) {
        let Some(script) = &mut self.page_script else {
            return;
        };
        for step in script.due() {
            match step {
                crate::controls_page::Step::Open => {
                    println!("controls-script: Open");
                    let _ = self.shell.open_options();
                    crate::controls_page::with(|page| {
                        page.open();
                        page.flight.view = crate::controls_page::View::FlightDevices;
                    });
                }
                crate::controls_page::Step::Quit => {
                    println!("controls-script: Quit");
                    self.effect = Some(Effect::Quit);
                }
                step => crate::controls_page::with(|page| page.run(&step)),
            }
            self.repaint_due = true;
        }
    }

    /// **XR and Android back** (the key, the gesture; the back-pause lane,
    /// 2026-12-04): the shell's own back, never the activity's.
    ///
    /// - The first-connect prompt up takes it, as it takes the pad's B.
    /// - A text field being typed in, or the main menu (the title and the
    ///   pages that open beside it): the keyboard's `Escape`, which leaves
    ///   the field, closes the page beside the title, and **on the title
    ///   alone does nothing** (the quieter of the two the brief offered the
    ///   owner; the other asks before quitting).
    /// - Elsewhere the pad's B: the Controls page closed, else
    ///   `Shell::back`, the page's parent.
    fn shell_back(&mut self) {
        if let Some(opening) = &mut self.opening {
            opening.skip();
            return;
        }
        if let Some(roll) = &mut self.credits {
            roll.press();
            return;
        }
        use crate::pad_bindings::MenuNav;
        self.repaint_due = true;
        if let Some(window) = &self.window {
            window.request_redraw();
        }
        if crate::devices::prompt::with(|p| p.shown().is_some()) {
            if let Some(answer) = crate::devices::prompt::with(|p| p.step(MenuNav::Back)) {
                crate::devices::prompt::keep(&answer);
            }
            return;
        }
        if self.shell.screen == mercs_shell::Screen::Options && screens::close_detail() {
            return;
        }
        if self.ui.text_field().is_some() || self.ui.keyboard_open() || self.shell.in_main_menu() {
            self.ui.push_key(egui::Key::Escape);
            return;
        }
        if crate::controls_page::with(|page| page.open) {
            crate::controls_page::with(crate::controls_page::Page::close);
        } else if !screens::touch_ask_back(self.ui.context()) {
            let _ = self.shell.back();
        }
    }

    /// **The pad, once a turn of the loop.** Its connection lines go to the
    /// notice bar. While the Controls page waits for a button the pad is the
    /// page's; otherwise its menu steps become the keys egui moves focus
    /// with, and Back leaves the page or the screen.
    fn read_pad(&mut self) {
        // **The flight devices** (ADR 0110), read each pass beside the pad,
        // so the main menu's question of two identical sticks sees the
        // trigger that answers it, and is drawn again when it is answered.
        let asked = crate::devices::live::twin_question();
        let live = crate::devices::live::poll();
        let twin = crate::devices::live::twin_question();
        if twin != asked {
            self.repaint_due = true;
        }
        // **The devices' hats and buttons step the shell** as the pad's
        // D-pad, A and B do (ADR 0110, phase 5), but not while the Controls
        // page listens for a control to bind, nor while the twin question
        // waits for its trigger, nor with the window behind another.
        let muted = asked.is_some()
            || twin.is_some()
            || !(self.focused || crate::vr_frames::session_focused())
            || crate::controls_page::with(|page| page.listening());
        let device_input = self.device_nav.read(&live, muted);
        // **The first-connect prompt** (ADR 0110, phase 5's second part): a
        // device that no binding names and no profile is remembered for is
        // asked about over the main menu alone (where the drawing says the
        // last frame was), after the twin question; the controls file is
        // read again when a device arrives or the menu is back.
        let moment = crate::devices::prompt::Moment {
            place: if crate::devices::prompt::with(|p| p.main_menu) {
                crate::devices::prompt::Place::MainMenu
            } else {
                crate::devices::prompt::Place::Elsewhere
            },
            twin_up: twin.is_some(),
            focused: self.focused || crate::vr_frames::session_focused(),
            classic: match self.prompt_look {
                Some((ruleset, classic)) if ruleset == self.shell.ruleset => classic,
                _ => {
                    let resolved = resolve(self.shell.ruleset, &overrides_from_env());
                    let classic = crate::dressing::classic_look(&resolved.presentation);
                    self.prompt_look = Some((self.shell.ruleset, classic));
                    classic
                }
            },
            pad: crate::pad::connected(),
        };
        if crate::devices::prompt::with(|p| {
            p.off_by_lever().is_none()
                && p.update(&live, moment, crate::pad_bindings::Controls::load)
        }) {
            self.repaint_due = true;
        }
        // **The Controls page's FLIGHT DEVICES** (ADR 0110, phase 3)
        // sees the same pass's devices: its live view, the control
        // moved to bind, a range learned.
        if crate::controls_page::with(|page| page.take_devices(live)) {
            self.repaint_due = true;
        }
        self.drive_controls_page();
        let polled = crate::pad::poll();
        // An XR session with the input focus counts as the window's.
        let now = if self.focused || crate::vr_frames::session_focused() {
            self.pad_latch.filter(&polled)
        } else {
            crate::pad_bindings::at_rest(&polled)
        };
        let seconds = self.pad_read_at.elapsed().as_secs_f32().min(0.25);
        self.pad_read_at = std::time::Instant::now();
        for line in crate::pad::take_notices() {
            self.notice = Some(line);
            self.repaint_due = true;
        }
        let before = std::mem::replace(&mut self.pad_before, now.clone());
        let (taken, page_open) = crate::controls_page::with(|page| {
            let was = page.pad.connected;
            let taken = page.take_pad(&now, &before);
            (taken || (page.open && was != now.connected), page.open)
        });
        if taken {
            self.pad_was_taken = true;
            self.repaint_due = true;
            return;
        }
        // **The button just bound is not also a step.** A direction is read
        // as a level, so the D-pad bound a moment ago moved the focus off the
        // row it was bound on. The page may have changed the settings too.
        if std::mem::take(&mut self.pad_was_taken) {
            self.pad_latch.swallow_next_frame();
            self.pad_settings = crate::controls_page::with(|page| page.controls.settings);
            self.pad_before = crate::pad_bindings::at_rest(&now);
            return;
        }
        // The right stick turns a screen's preview and scrolls its reading
        // pane; see `ui::pad_look`.
        let [x, y] = crate::pad_bindings::radial(now.right, self.pad_settings.right_dead_zone);
        if x != 0.0 || y != 0.0 {
            self.ui.add_pad_look(egui::vec2(x, y) * seconds);
            self.repaint_due = true;
        }
        let mut steps = shell_menu_steps(
            &mut self.pad_repeat,
            &self.ui,
            &now,
            &before,
            seconds,
            &device_input,
        );
        if let Some(opening) = &mut self.opening {
            use crate::pad_bindings::MenuNav;
            if steps
                .iter()
                .any(|step| matches!(step, MenuNav::Accept | MenuNav::Back | MenuNav::Menu))
            {
                opening.skip();
            }
            return;
        }
        let frame = self.frames;
        if self.focus_log && device_input != self.device_input_logged {
            println!("device-nav: frame {frame} {device_input:?}");
            self.device_input_logged = device_input;
        }
        steps.extend(
            self.pad_script
                .iter()
                .filter(|(at, _)| *at == frame)
                .map(|(_, step)| *step),
        );
        if self.focus_log && !steps.is_empty() {
            println!("pad-focus: frame {frame} steps {steps:?}");
        }
        // The credits take every button; a stick at rest or drifting is none.
        if let Some(roll) = &mut self.credits {
            if skips_credits(&now, &before, &steps) {
                roll.press();
            }
            return;
        }
        // **The prompt up takes the steps** (the devices', the pad's, a
        // script's): nothing behind it moves.
        if crate::devices::prompt::with(|p| p.shown().is_some()) {
            for step in steps {
                if let Some(answer) = crate::devices::prompt::with(|p| p.step(step)) {
                    crate::devices::prompt::keep(&answer);
                }
                self.repaint_due = true;
            }
            return;
        }
        if !steps.is_empty() {
            self.pad_driving = true;
            self.repaint_due = true;
            // The pictures take the pad's set; a step from a flight
            // device or a script alone brings none.
            if now.connected {
                self.pictures.stepped(now.kind, now.hands);
            }
        }
        if let Some(produced) = route_pad_steps(
            &mut self.ui,
            &mut self.keyboard,
            self.shell,
            self.archive,
            page_open,
            steps,
        ) {
            self.effect = Some(produced);
        }
    }

    /// Build the hall, once, **before the loop starts**.
    ///
    /// Decoding four hundred images and four chassis is a load, and a load
    /// inside `present` is a stall on the first frame the player sees. It also
    /// showed up as a measurement: the debrief's resident-layer claim started
    /// failing, because a first frame that takes seconds makes the toolkit
    /// settle over an extra repaint and the screen uploads twice instead of
    /// once. Construction is the right place and this is the reminder of why.
    fn build_hangar(&mut self) {
        if self.hangar.is_some() {
            return;
        }
        let chassis = self.hangar_chassis();
        self.hangar = Some(
            crate::hangar::build(self.archive.bytes(), &chassis)
                .unwrap_or_else(crate::hangar::Hangar::empty),
        );
    }

    /// The chassis the career owns, as resource names.
    ///
    /// **The career's own field is called `hangar`**, which is the word's sense
    /// throughout the specifications: the Mechs a company owns, not the building
    /// they stand in. This is where the two meanings finally meet.
    ///
    /// Empty before a career exists, which stands an empty hall — the right
    /// answer for the title screen, where there is no lance to show.
    fn hangar_chassis(&self) -> Vec<String> {
        let Some(career) = self.shell.career.as_ref() else {
            return Vec::new();
        };
        career
            .hangar
            .iter()
            .map(|mech| chassis_of(self.archive.bytes(), &mech.chassis_key, &mech.designation))
            .collect()
    }

    /// Build the hall if it has not been built, and give the device its images.
    ///
    /// **Built once and never rebuilt**, even when the career buys a Mech: a
    /// hall is scenery and re-decoding four hundred images to add a silhouette
    /// is not a trade worth making inside a frame. The stalls it lays out are
    /// the career's Mechs at the moment it is first drawn, which is when the
    /// player first reaches a screen that stands over it.
    fn ready_hangar(&mut self) {
        self.build_hangar();
        if !self.hangar_resident
            && let (Some(device), Some(hangar)) = (&mut self.device, &self.hangar)
        {
            device.upload_images(&hangar.images);
            self.hangar_resident = true;
        }
    }

    /// What the shell music's assignment asks about, read off the shell.
    ///
    /// `between_missions` is the owner's "between the missions of a
    /// multi-mission deployment": the deployment records the definition it
    /// *departed on*, so a contract under way that is not that one is a
    /// successor, and at least one mission has already been flown.
    fn situation(&self) -> crate::music::beds::Situation {
        let deployed = self.shell.deployed();
        let departed_on = self
            .shell
            .career
            .as_ref()
            .and_then(|career| career.deployment.root.as_deref());
        crate::music::beds::Situation {
            room: crate::shell_environment::route(self.shell.screen, deployed),
            deployed,
            working: matches!(
                self.shell.screen,
                mercs_shell::Screen::MechLab | mercs_shell::Screen::Repair
            ),
            between_missions: deployed
                && match (departed_on, self.shell.contract.as_ref()) {
                    (Some(root), Some(contract)) => contract.definition != root,
                    _ => false,
                },
            // The briefing, the takeoff movie and the ending all play
            // through the media player, and music gives way to all three.
            yielding: self.media.active(),
            main_menu: crate::shell_sound::heard_as(self.shell.screen, self.shell.in_main_menu())
                == mercs_shell::Screen::Title
                && crate::music::beds::main_menu_music(
                    std::env::var(crate::music::beds::MAIN_MENU_LEVER)
                        .ok()
                        .as_deref(),
                ),
            muted: !crate::sound_settings::current().shell_music,
            // A screen with music of its own names its track here.
            feature: None,
        }
    }

    /// Whether the shell is at the credits (ADR 0339).
    fn credits_rolling(&self) -> bool {
        self.shell.cinematic() == Some(mercs_shell::shell::Cinematic::Credits)
    }

    fn directory_visibility(&self) {
        crate::net_shell::with(|p| {
            if p.open {
                p.obscured = !self.focused
                    || self.occluded
                    || self.loading
                    || self.shell.screen != mercs_shell::Screen::Title
                    || self.window.as_ref().is_some_and(|w| {
                        w.is_minimized() == Some(true) || w.is_visible() == Some(false)
                    });
            }
        });
    }

    /// Lay the screen out if it changed, and paint it into the kept layer if
    /// it did. **Nothing is painted on a frame that changed nothing**, which
    /// is what makes the layer worth keeping.
    fn draw(&mut self) {
        self.directory_visibility();
        let mut reveal = 1.0;
        if let Some(opening) = &mut self.opening {
            // Decode the title behind the opening. Do not run the menu's
            // buttons, entrance clock or sound beds until it can be seen.
            if opening.prepare_title()
                && let Some(device) = &self.device
            {
                self.title.ready(device, true);
            }
            self.repaint_due = true;
            self.paint = None;
            match opening.frame(&mut self.ui, &mut self.layer, &mut self.music, &self.sound) {
                None => {
                    self.revision = ui::next_revision();
                    return;
                }
                Some(amount) => reveal = amount,
            }
            if reveal >= 1.0 {
                self.music.end_opening();
                self.sound.end_opening();
                self.opening = None;
            }
        }
        let founding = self.shell.screen == mercs_shell::Screen::NewCareer;
        let ready = self.device.as_ref().is_some_and(|h| {
            self.environment
                .prepare(h, self.shell.screen, self.shell.deployed())
        });
        if std::mem::take(&mut self.environment.ui_dirty) {
            self.repaint_due = true;
        }
        if ready != self.world_ready {
            self.repaint_due = true;
            self.world_ready = ready;
        }
        let live = match &self.device {
            Some(h) => self.title.ready(h, self.title_up),
            None => false,
        };
        if live != self.title_live {
            self.repaint_due = true;
            self.title_live = live;
        }
        let traced = crate::resident_world::textures::traced::revision();
        if traced != self.traced_revision {
            self.repaint_due = true;
            self.traced_revision = traced;
        }
        if self.shell.screen == mercs_shell::Screen::MechLab {
            if let Some(section) = self.environment.picked.take() {
                self.shell.select_lab_section(usize::from(section));
                self.repaint_due = true;
            }
        }
        // The section a click on the preview studio's Mech read (ADR 0310),
        // handed to the Mechlab as the room's is; elsewhere let go.
        if let Some(section) = self.studio.take_picked()
            && self.shell.screen == mercs_shell::Screen::MechLab
        {
            self.shell.select_lab_section(usize::from(section));
            self.repaint_due = true;
        }
        let request = self.environment.media_request(self.shell);
        // Both layers follow the room transition's curtain, so a bed
        // and a track leave as the picture darkens and arrive as it
        // returns, rather than changing the instant the screen state
        // does. The owner asked for that after flying the beds.
        let curtain = self.environment.curtain();
        let settled = self
            .environment
            .room_settled(self.shell.screen, self.shell.deployed());
        let situation = self.situation();
        // The credits have the output to themselves while they roll.
        if !self.credits_rolling() {
            if self.credits.take().is_some() {
                self.music.end_credits();
            }
        } else if self.credits.is_none() {
            self.credits = Some(crate::credits::Roll::start(&mut self.music));
        }
        if let Some(roll) = &mut self.credits {
            roll.step(&mut self.music);
            self.repaint_due = true;
        } else if self.opening.is_none() {
            self.music.update(&situation, curtain, settled);
        }
        let heard = crate::shell_sound::heard_as(self.shell.screen, self.shell.in_main_menu());
        self.sound
            .update(heard, self.shell.deployed(), curtain, settled);
        self.letter.update(
            self.ui.context(),
            self.shell,
            &mut self.media,
            &mut self.sound,
            request,
            settled,
        );
        // A door that began moving this frame is heard once, as it moves.
        if let Some(door) = self.environment.door_heard() {
            self.sound.play_door(door);
        }
        // And the MechBay's own: a distant takeoff, a clank, a hiss.
        for heard in self.environment.ambient_sounds() {
            match heard {
                crate::shell_environment::AmbientSound::Motor => self.sound.mechanical(true),
                crate::shell_environment::AmbientSound::Ballast => self.sound.mechanical(false),
                crate::shell_environment::AmbientSound::Takeoff => self.sound.play_takeoff(),
                crate::shell_environment::AmbientSound::Accent(item) => {
                    self.sound.play_accent(item);
                }
            }
        }
        let size = (self.layer.width, self.layer.height);
        if self.paint.is_none() || self.repaint_due || self.ui.has_input() || self.media.active() {
            let panel = self.vr.eye_frame().is_some();
            // The desktop's keys: open by the pad's A on the field
            // (`crate::osk::desk_open`); the headset's panel shows them on
            // any focused field, for its pointer.
            let desk = self.pad_driving && crate::osk::desk_open(self.ui.context());
            let field = self.ui.text_field().filter(|_| desk || panel);
            self.keyboard_shown = field.is_some();
            let touch_keys = self.ui.fits_touch();
            let mut typed = Vec::new();
            // The studio stands for this pass where there is a device.
            // The preview studio on the default (ADR 0310): wherever there
            // is a device; with none the pages draw their software preview.
            let studio = crate::preview_studio::stands(self.device.is_some(), &self.studio);
            // **The button pictures for this pass** (ADR 0303): the pad's
            // set while it was the last thing used, none while the pad types
            // or the devices' prompt takes its steps. The setting as the
            // Controls page has it while it is open.
            if let Some(chosen) = crate::controls_page::with(|p| {
                p.open.then_some(p.controls.settings.button_pictures)
            }) {
                self.pad_settings.button_pictures = chosen;
            }
            let set = self
                .pictures
                .set(self.pad_settings.button_pictures)
                .filter(|_| {
                    self.pad_driving
                        && field.is_none()
                        && !self.ui.keyboard_open()
                        && !crate::devices::prompt::with(|p| p.shown().is_some())
                });
            let pictures = screens::pad_pictures(&self.ui, self.shell, self.archive, set);
            let Self {
                ui,
                shell,
                archive,
                notice,
                media,
                environment,
                world_ready,
                keyboard,
                pad_driving,
                title_live,
                pointers,
                credits,
                ..
            } = self;
            let mut effect = None;
            let (mut title_up, mut pointer) = (false, None);
            let (paint, run) = ui.run(size, |context| {
                crate::pad_badges::publish(context, pictures);
                environment.begin_ui(context, *world_ready);
                crate::preview_studio::set_active(context, studio);
                media.publish(context);
                context.data_mut(|d| {
                    d.insert_temp(egui::Id::new(screens::TITLE_LIVE), *title_live);
                    d.remove::<bool>(egui::Id::new(screens::TITLE_SHOWN));
                });
                match credits.as_mut() {
                    Some(roll) => roll.show(context),
                    None => screens::draw(context, shell, archive, notice, &mut effect),
                }
                // P7: the traced textures built from the player's archive.
                crate::resident_world::textures::traced::draw_progress(context);
                title_up = context
                    .data(|d| d.get_temp::<bool>(egui::Id::new(screens::TITLE_SHOWN)))
                    .unwrap_or(false);
                // The pointer across the screen, for the backdrop's parallax.
                let screen = context.screen_rect();
                pointer = context.input(|i| i.pointer.hover_pos()).map(|at| {
                    let at = (at - screen.center()) / (screen.size() * 0.5);
                    [at.x, at.y]
                });
                crate::pad_badges::draw_panels(context);
                if *pad_driving {
                    ui::draw_focus_ring(context);
                }
                // The touch shell's keyboard, pressed by a finger, open on
                // a tap of a field (or the pad's A on it); the desktop's,
                // the pad's alone.
                pointers.keys.clear();
                if touch_keys {
                    typed = keyboard.show_touch(context, *pad_driving);
                } else if panel && let Some(field) = field {
                    keyboard.draw_keys(context, field, Some(&mut pointers.keys));
                } else if let Some(field) = field {
                    keyboard.draw(context, field);
                }
                if panel {
                    pointers.markers(context);
                }
                environment.end_ui(context);
                if reveal < 1.0 {
                    crate::opening::curtain(context, reveal);
                    context.request_repaint();
                }
                media.commands(context);
                self.letter.update(
                    context,
                    shell,
                    media,
                    &mut self.sound,
                    environment.media_request(shell),
                    settled,
                );
                let before = shell.screen;
                let produced = if credits.as_ref().is_some_and(crate::credits::Roll::over) {
                    shell.finish_cinematic()
                } else {
                    media.advance_shell(shell)
                };
                if !matches!(produced, Effect::None) {
                    effect = Some(produced);
                }
                if shell.screen != before {
                    if before == mercs_shell::Screen::Takeoff {
                        environment.cover_transition();
                    }
                    context.request_repaint();
                }
            });
            self.title_up = title_up;
            self.title.pointer = pointer;
            self.studio.after_ui(self.ui.context());
            // What the touch keyboard typed, for the field in the next run.
            let typed_any = !typed.is_empty();
            for out in typed {
                match out {
                    crate::osk::Out::Text(text) => self.ui.push_text(&text),
                    crate::osk::Out::Key(key) => self.ui.push_key(key),
                    // The phone's own keyboard: the field's whole text.
                    crate::osk::Out::Replace(text) => {
                        for event in crate::osk_system::replacement(&text) {
                            self.ui.push_event(event);
                        }
                    }
                }
            }
            self.repaint_due = run.repaint_now
                || typed_any
                || self.keyboard_shown
                    != (((self.pad_driving && crate::osk::desk_open(self.ui.context())) || panel)
                        && self.ui.text_field().is_some());
            if screens::take_fox_request() && self.opening.is_none() {
                self.opening = Some(crate::opening::Opening::fox());
                self.repaint_due = true;
            }
            if matches!(effect, Some(Effect::Saved(_))) && !founding {
                // Saving does not recreate the device/environment or reset its
                // camera, ambient clocks or an already committed takeoff.
                self.notice = Some("Career saved.".into());
                self.repaint_due = true;
            } else if effect.is_some() {
                self.effect = effect;
            }
            if self.focus_log {
                // A line when the focus moves or the screen changes.
                let focus = self.ui.focus_report();
                let seen = Some(format!("{:?} {focus:?}", self.shell.screen));
                if seen != self.last_focus {
                    println!(
                        "pad-focus: frame {} screen {:?} focus {focus:?}",
                        self.frames, self.shell.screen
                    );
                    self.last_focus = seen;
                }
            }
            if paint.paint_changed(self.paint.as_ref(), &mut self.layer) {
                self.revision = ui::next_revision();
            }
            if paint.paint_underlay(self.paint.as_ref(), &mut self.underlay) {
                self.underlay_revision = ui::next_revision();
            }
            self.paint = Some(paint);
        }
        // **The text-draw sound**, while a page's letters write themselves
        // in ([`crate::write_in::sounding`]): asked for every frame, and no
        // longer once the shell is leaving (a launch, or the client closing).
        let writing = crate::write_in::sounding(self.ui.context())
            .filter(|_| self.effect.is_none())
            .map(|page| page.value());
        self.sound.text_draw(writing);
    }

    /// The layer over the field colour, on the CPU: what the `softbuffer`
    /// fallback blits and what the self-test writes out. The device path
    /// does not come here.
    fn compose(&mut self) {
        if (self.frame.width, self.frame.height) != (self.layer.width, self.layer.height) {
            self.frame = Framebuffer::new(self.layer.width, self.layer.height);
        }
        for texel in &mut self.frame.colour {
            *texel = palette::FIELD_BLACK.array();
        }
        // The same hall the device draws, through the same pass order, for a
        // machine that has no device and for the self-test's picture.
        if !self.environment.waiting
            && let Some(hangar) = &self.hangar
        {
            crate::hangar::compose(hangar, &mut self.frame, self.hangar_turn);
        }
        mercs_render::mesh2d::composite(&mut self.frame, &self.layer);
    }

    /// The frame as a picture, for [`selftest_flight`].
    ///
    /// **Read back off the device where there is one**, rather than composed
    /// again on the CPU. The screen reaches the glass through the device's
    /// own frame texture now, so a picture the CPU composed would say
    /// nothing about whether the device path drew anything — and a shell
    /// that painted perfectly into its own buffer and reached no glass is
    /// exactly the freeze the fourth flight reported.
    fn write_shot(&mut self) {
        if self.shot.is_none() {
            return;
        }
        let frame = match &mut self.device {
            Some(device) => match device.snapshot() {
                Ok(frame) => frame,
                Err(error) => {
                    println!("selftest-campaign: the device would not be read back: {error}");
                    self.compose();
                    self.frame.clone()
                }
            },
            None => {
                self.compose();
                self.frame.clone()
            }
        };
        let Some(name) = &self.shot else { return };
        let Ok(directory) = std::env::var("MERCS_RENDER_OUT") else {
            return;
        };
        let _ = std::fs::create_dir_all(&directory);
        let path = std::path::Path::new(&directory).join(format!("campaign-{name}.png"));
        let png = mercs_render::png::encode_rgba(frame.width, frame.height, &frame.colour);
        match std::fs::write(&path, png) {
            Ok(()) => println!("selftest-campaign: wrote {}", path.display()),
            Err(error) => {
                println!(
                    "selftest-campaign: could not write {}: {error}",
                    path.display()
                );
            }
        }
    }

    /// **The device's own frame, with the screen laid over it.** The frame
    /// is cleared to the field colour, the boundary closes that pass, and
    /// the resident layer is composited by a pass of the tail — the upload
    /// paid only when `draw` repainted. This is the seat the hangar scene
    /// takes: a world pass between the clear and the boundary and nothing
    /// else about this changes.
    fn present(&mut self) {
        let waiting = self.device.is_some() && self.environment.waiting && !self.loading;
        if !waiting && !self.world_ready {
            self.ready_hangar();
        }
        if let Some(device) = &mut self.device {
            let field = if waiting {
                [0, 0, 0, 255]
            } else {
                palette::FIELD_BLACK.array()
            };
            match device.begin_frame(field) {
                Ok(true) => {}
                // The surface was lost or timed out and has been
                // reconfigured; the next frame presents.
                Ok(false) => return,
                Err(error) => {
                    self.refuse(&format!("the device would not begin a frame: {error}"));
                    return;
                }
            }
            // **The hall, between the clear and the boundary.** The screens
            // composite over it afterwards through `screen`, which is the
            // board's glass over the game's own rendered hangar. Nothing here
            // is stepped: see [`crate::hangar`].
            if waiting {
                // Only the opaque clear and the independent menu layer.
            } else if self.title_up && self.title_live && !self.world_ready {
                // A scripted run holds it at one instant, for its picture.
                if let Err(error) = self.title.render(device, self.budget.is_some()) {
                    eprintln!("shell: the title backdrop would not draw: {error}");
                }
            } else if self.world_ready {
                if let Err(e) = self.environment.render(device) {
                    eprintln!("Shell world render: {e}");
                    self.environment.fail(e);
                    self.world_ready = false;
                    self.repaint_due = true;
                }
            } else if let Some(hangar) = &self.hangar {
                let size = device.size();
                crate::hangar::draw(hangar, device, size, self.hangar_turn);
            }
            device.frame_boundary();
            // **The preview studio's Mech**, over the backdrop and under the
            // interface, where a page marked its lane (ADR 0310). A studio
            // that fails stands down, and the page's next pass draws its
            // software preview.
            if let Some(lane) = self.paint.as_ref().and_then(ui::UiPaint::studio_lane)
                && self.studio.request().is_some()
                && !self
                    .studio
                    .draw(device, lane, &self.underlay, self.underlay_revision)
            {
                self.repaint_due = true;
            }
            device.screen(&self.layer, self.revision);
            match device.present() {
                // A recovered surface re-arms the one-line report for the next fault.
                Ok(()) => {
                    if self.world_ready {
                        self.environment.presented();
                    }
                    self.presented += 1;
                    self.refused = false;
                }
                Err(error) => self.refuse(&format!("the device would not show the frame: {error}")),
            }
            return;
        }
        self.compose();
        // **The surface's work yields a message, and the refusal comes after
        // it.** `refuse` wants the whole of `self`, and softbuffer's buffer
        // has a destructor on Linux that keeps the surface borrowed to the
        // end of any statement that made one — so refusing from inside these
        // steps compiles on Windows and macOS and not where CI builds.
        let shown: Result<(), String> = 'show: {
            let Some(surface) = &mut self.surface else {
                break 'show Err("there is no drawing surface".to_owned());
            };
            let (Some(width), Some(height)) = (
                NonZeroU32::new(self.frame.width),
                NonZeroU32::new(self.frame.height),
            ) else {
                break 'show Err("the frame has no size".to_owned());
            };
            if let Err(error) = surface.resize(width, height) {
                break 'show Err(format!("the surface would not resize: {error}"));
            }
            let mut buffer = match surface.buffer_mut() {
                Ok(buffer) => buffer,
                Err(error) => {
                    break 'show Err(format!("the surface would not lend a buffer: {error}"));
                }
            };
            for (word, texel) in buffer.iter_mut().zip(&self.frame.colour) {
                *word =
                    (u32::from(texel[0]) << 16) | (u32::from(texel[1]) << 8) | u32::from(texel[2]);
            }
            buffer
                .present()
                .map_err(|error| format!("the buffer would not present: {error}"))
        };
        match shown {
            Ok(()) => self.presented += 1,
            Err(message) => self.refuse(&message),
        }
    }

    /// **What the resident layer bought**, for the self-test's readout:
    /// uploads paid against frames the screen was composited on. A settled
    /// screen should pay none after the first, which is the whole claim.
    /// Empty on a machine with no device, which keeps nothing.
    fn traffic(&self) -> String {
        match &self.device {
            Some(device) => {
                let (uploads, composites) = device.screen_traffic();
                format!(", {uploads} uploads over {composites} composites")
            }
            None => String::new(),
        }
    }

    /// **A lost device is dropped and a new one opened** (2026-12-15).
    ///
    /// A device the driver has lost takes nothing further: its surface fails
    /// every acquire and everything made on it is invalid, so a shell that
    /// kept it froze on its last picture while its music played on (a
    /// tester's GTX 1070 in the office). So the device goes, with all the
    /// shell holds on it: the room and its Mechs (`Environment::reset_device`,
    /// as when a flight hands its device back), the title's backdrop and the
    /// hangar's images. A new device opens on the same window, and each goes
    /// up again the way it first did; the screen's layer uploads on the new
    /// device's first composite. A device the driver is still resetting can
    /// refuse to open, so one is tried every [`REOPEN_EVERY`] up to
    /// [`REOPEN_TRIES`] times, and then the shell presents through softbuffer
    /// as it does where no device ever opened.
    ///
    /// A headset sharing the lost device cannot submit another frame.
    /// End that session and continue on the desktop.
    ///
    /// True while there is no device to draw this frame on.
    fn recover_device(&mut self) -> bool {
        if let Some(device) = &self.device
            && lose_device_due()
        {
            self.vr.finish_loading();
            device.lose_for_test("on purpose, MERCS_SHELL_LOSE_DEVICE");
        }
        if let Some(reason) = self.device.as_ref().and_then(hardware::Hardware::lost) {
            eprintln!("shell: {reason}; dropping it and opening a new one");
            self.environment.reset_device();
            self.title.reset_device();
            self.studio.reset_device();
            self.title_live = false;
            self.world_ready = false;
            self.hangar_resident = false;
            self.vr.release_lost_device();
            let lost = self.device.take();
            crate::hardware::gpu_wait::release(lost, "dropping the lost device");
            self.reopening = Some((std::time::Instant::now(), 0));
        }
        let Some((at, tries)) = self.reopening else {
            return false;
        };
        self.repaint_due = true;
        if std::time::Instant::now() < at {
            return true;
        }
        let Some(window) = self.window.clone() else {
            return true;
        };
        match hardware::Hardware::open(window.clone(), self.layer.width, self.layer.height) {
            Ok(device) => {
                println!(
                    "shell: presenting through a new device after the loss, {}; the preview studio had drawn {} frames",
                    device.report, self.studio.drawn
                );
                self.device = Some(device);
                self.reopening = None;
                self.refused = false;
                let size = window.inner_size();
                self.resize(size.width, size.height);
                true
            }
            Err(reason) if tries + 1 < REOPEN_TRIES => {
                eprintln!(
                    "shell: a new device would not open ({reason}); trying again in {} s",
                    REOPEN_EVERY.as_secs()
                );
                self.reopening = Some((std::time::Instant::now() + REOPEN_EVERY, tries + 1));
                true
            }
            Err(reason) => {
                eprintln!(
                    "shell: no new device after {REOPEN_TRIES} tries ({reason}); presenting through softbuffer"
                );
                self.reopening = None;
                let size = window.inner_size();
                let surface = softbuffer::Context::new(window.clone())
                    .and_then(|context| softbuffer::Surface::new(&context, window));
                match surface {
                    Ok(surface) => {
                        self.surface = Some(surface);
                        self.resize(size.width, size.height);
                    }
                    Err(e) => self.refuse(&format!("softbuffer would not start either: {e}")),
                }
                true
            }
        }
    }

    /// Say once why a screen is not reaching the glass.
    ///
    /// **It used to say nothing at all.** Every arm of [`Self::present`] was
    /// a bare early return, so a shell that laid out and painted perfectly
    /// into its own framebuffer and then could not put it on the window was
    /// indistinguishable from a frozen game — and it left whatever the
    /// mission drew last sitting on screen, which is exactly what a frozen
    /// game looks like. Once, because a refusal repeats sixty times a second.
    fn refuse(&mut self, reason: &str) {
        self.presented = 0;
        if self.refused {
            return;
        }
        self.refused = true;
        eprintln!("shell: the screen is not reaching the window: {reason}");
    }

    /// **Back on the screen** (`resumed` after `suspended`): a new surface
    /// on the window, or a new softbuffer surface where the shell presents
    /// through it, and the screen painted again.
    fn back_on_screen(&mut self, event_loop: &ActiveEventLoop) {
        let Some(window) = self.window.clone() else {
            return;
        };
        match &mut self.device {
            Some(device) => {
                if let Err(reason) = device.resume_surface(window.clone()) {
                    eprintln!("lifecycle: the window's surface could not be made again: {reason}");
                }
            }
            None => {
                if let Ok(context) = softbuffer::Context::new(window.clone()) {
                    self.surface = softbuffer::Surface::new(&context, window.clone()).ok();
                }
            }
        }
        crate::lifecycle::set_off_screen(false);
        self.repaint_due = true;
        event_loop.set_control_flow(ControlFlow::Poll);
        window.request_redraw();
    }
}

/// Tries at opening a new device after a loss before the shell falls back to
/// softbuffer (`ShellApp::recover_device`).
const REOPEN_TRIES: u32 = 5;

/// The wait between those tries: a driver that has just reset can take a few
/// seconds to give out devices again.
const REOPEN_EVERY: std::time::Duration = std::time::Duration::from_secs(2);

/// **`MERCS_SHELL_LOSE_DEVICE=<seconds>`**: whether the shell's device is to
/// be lost on purpose now, once a run, that many seconds after the first
/// frame a shell had a device for (`ShellApp::recover_device`).
fn lose_device_due() -> bool {
    static AT: std::sync::OnceLock<Option<std::time::Instant>> = std::sync::OnceLock::new();
    static FIRED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    let at = *AT.get_or_init(|| {
        let seconds = std::env::var("MERCS_SHELL_LOSE_DEVICE")
            .ok()?
            .trim()
            .parse::<f64>()
            .ok()
            .filter(|s| s.is_finite() && *s >= 0. && *s < 86_400.)?;
        println!(
            "shell: the device will be lost on purpose after {seconds} s (MERCS_SHELL_LOSE_DEVICE)"
        );
        Some(std::time::Instant::now() + std::time::Duration::from_secs_f64(seconds))
    });
    at.is_some_and(|at| std::time::Instant::now() >= at)
        && !FIRED.swap(true, std::sync::atomic::Ordering::Relaxed)
}

/// **The shell's device torn down by the deadline** (wave 3, H2), however the
/// shell's loop ends: a mission launched, the game closed. The room's scene
/// and its pick hold the device too, so they go in the same bounded drop;
/// tearing a device down waits on its last submission inside the driver.
impl Drop for ShellApp<'_> {
    fn drop(&mut self) {
        self.vr.finish_loading();
        let held = (std::mem::take(&mut self.environment), self.device.take());
        crate::hardware::gpu_wait::release(held, "tearing the shell's device down");
        // Hand over the actual loading artwork, without holding the window
        // surface or a second handle to the headset's presentation queue.
        let card = (self.loading && self.vr.eye_frame().is_some())
            .then(|| std::mem::replace(&mut self.layer, Framebuffer::new(1, 1)));
        self.vr.park(card);
    }
}

impl ApplicationHandler for ShellApp<'_> {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        // Before anything is drawn, so the first frame is a frame rather than a
        // load. See [`ShellApp::build_hangar`].
        if self.attached {
            // **Back on the screen** after `suspended` (Android): a new
            // surface on the window, the screen painted again. The desktop
            // resumes once, at the start.
            self.back_on_screen(event_loop);
            return;
        }
        self.attached = true;
        println!("shell: attaching to the window");
        // **The window and device the last flight left** (`handover`,
        // macOS): taken up rather than a window and a device of the shell's
        // own.
        self.vr.finish_loading();
        let handed = crate::handover::take().map(|(window, device)| {
            self.window = Some(window);
            self.device = Some(device);
        });
        let window = match self.window.take() {
            Some(window) => window,
            None => {
                let attributes = window_attributes("OpenMercs");
                let window = Arc::new(
                    event_loop
                        .create_window(attributes)
                        .expect("a window should be creatable"),
                );
                // A new window on every change on macOS: it takes the focus
                // (`take_focus`).
                crate::take_focus(&window);
                window
            }
        };
        // The room renders at one pixel per point on a Retina display; see
        // `shell_world::render_scale`.
        crate::hardware::shell_world::set_display_scale(window.scale_factor());
        // The fit frame's 44 dp floor reads the display's density.
        self.ui.set_display_density(window.scale_factor());
        // The shell is a mouse-first surface: the cursor is shown and free.
        window.set_cursor_visible(true);
        let _ = window.set_cursor_grab(CursorGrabMode::None);
        let size = window.inner_size();
        // The panel's pixels read before the first size (`panel`).
        crate::panel::observe(&window);
        self.resize(size.width, size.height);
        if handed.is_some()
            && let Some(device) = &mut self.device
        {
            // The frame the flight left is set to the shell's, the surface
            // to the window as it is.
            device.resize_frame(self.layer.width, self.layer.height);
            device.resize_surface(size.width, size.height);
            println!(
                "shell: presenting through the window and device the last flight left ({})",
                device.report
            );
            self.environment.reset_device();
        }
        // **The device first**, for the reason on [`ShellApp::device`]: it is
        // what the window will still be showing if a mission has flown, and a
        // second presenter on the same window is not seen.
        let mut adopted = self.device.is_some() && self.vr.eye_frame().is_some();
        let opened = if self.device.is_some() {
            None
        } else if let Some(shared) = self.vr.window_device() {
            let result = hardware::Hardware::open_on(
                window.clone(),
                self.layer.width,
                self.layer.height,
                shared,
            );
            adopted = result.is_ok();
            Some(result.or_else(|e| {
                eprintln!(
                    "vr: shell mirror unavailable on the headset device ({e}), opening desktop"
                );
                hardware::Hardware::open(window.clone(), self.layer.width, self.layer.height)
            }))
        } else {
            Some(hardware::Hardware::open(
                window.clone(),
                self.layer.width,
                self.layer.height,
            ))
        };
        self.vr.set_adopted(adopted);
        // Include the symbol layer for addresses without switching to a touch layout.
        self.keyboard
            .set_board(self.ui.fits_touch() || self.vr.eye_frame().is_some());
        if let Some(opened) = opened {
            match opened {
                Ok(device) => {
                    println!("shell: presenting through {}", device.report);
                    self.environment.reset_device();
                    self.device = Some(device);
                }
                Err(reason) => {
                    println!("shell: no hardware device ({reason}); presenting through softbuffer");
                    let surface = softbuffer::Context::new(window.clone())
                        .and_then(|context| softbuffer::Surface::new(&context, window.clone()));
                    match surface {
                        Ok(surface) => self.surface = Some(surface),
                        Err(e) => {
                            eprintln!("shell: graphics startup failed ({e})");
                            std::process::exit(72);
                        }
                    }
                }
            }
        }
        self.window = Some(window);
        if self.vr.eye_frame().is_some() {
            self.resize(size.width, size.height);
        }
        if !crate::shell_environment::scenes_enabled()
            || crate::shell_environment::route(self.shell.screen, self.shell.deployed()).is_none()
        {
            self.vr.loading_screen(None);
            self.build_hangar();
        }
        self.repaint_due = true;
        event_loop.set_control_flow(ControlFlow::Poll);
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        crate::input_log::note("shell", &event);
        if crate::controls_page::with(|page| {
            page.open
                && page.flight.view == crate::controls_page::View::KeyboardMouse
                && page.keyboard_mouse.event(&event)
        }) {
            self.repaint_due = true;
            return;
        }
        // Android's back is the shell's (`shell_back`).
        #[cfg(target_os = "android")]
        if let Some(key) = crate::android::back_key(&event) {
            if key.state.is_pressed() && !key.repeat {
                self.shell_back();
            }
            return;
        }
        // A pad's key on Android is the pad's (`pad_android`).
        #[cfg(target_os = "android")]
        if crate::pad_android::window_event(&event) {
            return;
        }
        match &event {
            WindowEvent::Resized(size) => self.resize(size.width, size.height),
            WindowEvent::CloseRequested => {
                self.effect = Some(Effect::Quit);
                crate::handover::finish(event_loop, self.window.as_ref(), &mut self.device);
                return;
            }
            WindowEvent::RedrawRequested if crate::launcher_api::returning() => {
                self.effect = Some(Effect::Quit);
                crate::handover::finish(event_loop, self.window.as_ref(), &mut self.device);
            }
            WindowEvent::RedrawRequested => {
                // Recover before starting an XR frame or uploading a room.
                // The panel and the device that presents it must stay paired.
                if self.recover_device() {
                    return;
                }
                // **The frame rate cap** (`frame_limit`): nothing without one.
                let mut frame = self.vr.begin();
                if let Some(device) = &mut self.device
                    && self.vr.wanted()
                {
                    device.set_present_unpaced(frame.is_some());
                }
                if let Some(f) = &mut frame {
                    self.vr.locate(f);
                } else {
                    crate::frame_limit::wait();
                }
                let size = (self.layer.width, self.layer.height);
                let (panel, actions) = self.vr.panel(frame.as_ref(), size);
                if self.vr.wanted() {
                    let elapsed = frame
                        .as_ref()
                        .and_then(|f| f.elapsed)
                        .map_or(0., |d| d.as_secs_f32());
                    let visible = self.pointers.visible();
                    if self.pointers.update(
                        &mut self.ui,
                        &mut self.keyboard,
                        panel,
                        &actions,
                        size,
                        elapsed,
                    ) {
                        self.shell_back();
                    }
                    self.repaint_due |= visible || self.pointers.visible();
                }
                if self.shot.as_deref() == Some("arrival") && self.budget == Some(550) {
                    use mercs_shell::Screen::*;
                    if let Some(screen) = match self.frames {
                        0 | 220 => Some(Bridge),
                        110 | 330 => Some(Personnel),
                        440 => Some(Hangar),
                        _ => None,
                    } {
                        self.shell.screen = screen;
                        self.repaint_due = true;
                    }
                }
                self.draw();
                if let Some(mode) = crate::flight_loading::departure(
                    self.effect.as_ref(),
                    crate::net_shell::join_pending(),
                ) {
                    let (card, _) = self
                        .ui
                        .run(size, |ctx| crate::flight_loading::draw(ctx, mode));
                    self.layer.clear_transparent();
                    card.paint(&mut self.layer);
                    crate::flight_loading::first(&mut self.layer);
                    self.revision = ui::next_revision();
                    self.loading = true;
                }
                self.present();
                if self.shot.as_deref() == Some("arrival") {
                    println!(
                        "arrival {} {:?} {} {:.4}",
                        self.frames,
                        self.shell.screen,
                        self.world_ready,
                        self.environment.curtain()
                    );
                    self.shot = Some(format!("arrival-{:04}", self.frames));
                    self.write_shot();
                    self.shot = Some("arrival".into());
                    if self.budget == Some(210)
                        && self.frames >= 55
                        && !self.environment.waiting
                        && self.environment.curtain() == 0.
                    {
                        self.budget = Some(self.frames + 1);
                    }
                }
                if self.loading && std::env::var_os("MERCS_LOADING_SHOT").is_some() {
                    let saved = self.shot.replace("loading".into());
                    self.write_shot();
                    self.shot = saved;
                }
                if let Some(frame) = frame {
                    self.vr.end_shell(frame, panel, self.device.as_ref());
                }
                if self.vr.leave_due() {
                    self.effect = Some(Effect::Quit);
                }
                self.frames += 1;
                // **A resolution or a window chosen on the Graphics page, now**:
                // the window asks the platform for the size, and the `Resized`
                // it answers with carries the frame there, as a dragged edge
                // does. Out of fullscreen first, where a size means nothing.
                if let Some(change) = crate::graphics_settings::take_window_change()
                    && let Some(window) = &self.window
                {
                    if let Some(on) = change.fullscreen {
                        crate::set_fullscreen(window, on);
                    }
                    if let Some((width, height)) = change.size {
                        let _ =
                            window.request_inner_size(winit::dpi::PhysicalSize::new(width, height));
                    }
                    self.repaint_due = true;
                }
                if self.movie_test_until.is_some()
                    && !self.movie_test_mid_saved
                    && self.media.playback_seconds() > 2.0
                    && self.media.active()
                {
                    let saved = self.shot.clone();
                    self.shot = saved.as_ref().map(|s| format!("{s}-playing"));
                    self.write_shot();
                    self.shot = saved;
                    self.movie_test_mid_saved = true;
                    if std::env::var("MERCS_SELFTEST_FMV_RESIZE").as_deref() == Ok("1")
                        && let Some(window) = &self.window
                    {
                        let _ = window.request_inner_size(winit::dpi::PhysicalSize::new(1024, 768));
                    }
                }
                if self.budget.is_some_and(|budget| self.frames >= budget)
                    || self.movie_test_exit_screen == Some(self.shell.screen)
                    || self.movie_test_until.is_some_and(|deadline| {
                        self.media.completed() || std::time::Instant::now() >= deadline
                    })
                {
                    self.write_shot();
                    crate::handover::finish(event_loop, self.window.as_ref(), &mut self.device);
                    return;
                }
                if self.effect.is_some() || crate::net_shell::join_pending() {
                    crate::handover::finish(event_loop, self.window.as_ref(), &mut self.device);
                }
                return;
            }
            WindowEvent::ScaleFactorChanged { scale_factor, .. } => {
                crate::hardware::shell_world::set_display_scale(*scale_factor);
            }
            // `Alt+Enter`, as in a mission. See [`crate::toggle_fullscreen`].
            WindowEvent::KeyboardInput { event: key, .. }
                if key.state.is_pressed()
                    && !key.repeat
                    && matches!(
                        key.physical_key,
                        winit::keyboard::PhysicalKey::Code(
                            winit::keyboard::KeyCode::Enter | winit::keyboard::KeyCode::NumpadEnter
                        )
                    )
                    && self.alt_held =>
            {
                if let Some(window) = &self.window {
                    toggle_fullscreen(window);
                }
                return;
            }
            WindowEvent::ModifiersChanged(modifiers) => {
                self.alt_held = modifiers.state().alt_key();
            }
            // A pad is polled whether or not the window is in front, so
            // without this one in use elsewhere pressed the buttons here.
            WindowEvent::Occluded(hidden) => self.occluded = *hidden,
            WindowEvent::Focused(focused) => {
                self.focused = *focused;
                self.pad_latch.swallow_next_frame();
            }
            // The keyboard, the mouse or a finger used: the on-screen
            // keyboard goes.
            WindowEvent::KeyboardInput { .. }
            | WindowEvent::MouseInput { .. }
            | WindowEvent::Touch(_) => {
                self.repaint_due |= self.pad_driving;
                self.pad_driving = false;
                self.repaint_due |= self.pictures.other_input();
                crate::osk::set_desk(self.ui.context(), None);
            }
            // **The button pictures go with the wheel or a mouse moved past
            // a few pixels** (ADR 0303); the ring keeps its own rule.
            WindowEvent::MouseWheel { .. } => {
                self.repaint_due |= self.pictures.other_input();
            }
            WindowEvent::CursorMoved { position, .. } => {
                self.repaint_due |= self.pictures.pointer((position.x, position.y));
            }
            _ => {}
        }
        if matches!(
            &event,
            WindowEvent::KeyboardInput { .. }
                | WindowEvent::MouseInput { .. }
                | WindowEvent::MouseWheel { .. }
                | WindowEvent::Touch { .. }
        ) {
            crate::net_shell::with(|page| {
                if page.open {
                    page.internet.interact(std::time::Instant::now());
                }
            });
        }
        // Under a fixed frame (`render_size`) the pointer is the frame's.
        let event = match &self.window {
            Some(window)
                if (render_size().is_some()
                    || crate::panel::engaged()
                    || self.vr.eye_frame().is_some())
                    && self.surface.is_none() =>
            {
                let size = window.inner_size();
                pointer_to_frame(
                    &event,
                    (self.layer.width, self.layer.height),
                    (size.width, size.height),
                )
            }
            _ => event,
        };
        if self.vr.eye_frame().is_some() && self.pointers.consumes(&event) {
            return;
        }
        self.ui.window_event(&event);
        if let Some(window) = &self.window {
            window.request_redraw();
        }
    }

    /// A pad's axes on Android (`pad_android`); nothing elsewhere.
    #[cfg(target_os = "android")]
    fn device_event(
        &mut self,
        _event_loop: &ActiveEventLoop,
        id: winit::event::DeviceId,
        event: winit::event::DeviceEvent,
    ) {
        crate::pad_android::device_event(id, &event);
    }

    /// **Off the screen** (Android's home, another app, the screen off): the
    /// window's surface let go before this returns, as the platform asks,
    /// the sound silenced, no frame asked for until `resumed`. The desktop
    /// platforms never send it.
    fn suspended(&mut self, event_loop: &ActiveEventLoop) {
        if let Some(device) = &mut self.device {
            device.suspend_surface();
        }
        self.surface = None;
        crate::lifecycle::set_off_screen(true);
        event_loop.set_control_flow(ControlFlow::Wait);
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        if crate::lifecycle::off_screen() {
            return;
        }
        self.read_pad();
        // **The music between frames** (`music::Music::keep_fed`): a settled
        // page draws on input alone, and the shell's music was fed only with
        // a drawn frame, so on a page with no live room or title behind it
        // (the touch shell's Options over the title, checklist 9's 7.1) the
        // bed ran dry and stuttered with the pointer. `MERCS_MUSIC_FEED=frames`
        // puts that back.
        self.music.keep_fed();
        if self.music.sample_over() {
            self.repaint_due = true;
        }
        // A settled screen repaints on input alone; a scripted run has none,
        // so its budget asks for the frames itself. The MULTIPLAYER page
        // waits on threads and sockets as well as input: this loop polls
        // (a pad is read every pass), so it looks at the page each pass,
        // the page itself holding that to every `LOOK_EVERY`, and draws
        // when what the page shows has changed (ADR 0158). Looked at
        // before the rest, which would short-circuit it (the live title asks
        // for every frame), and as a repaint due: a redraw alone presents the
        // last layer without running the screens, the page among them.
        self.directory_visibility();
        if crate::net_shell::with(|page| page.wants_frame(std::time::Instant::now())) {
            self.repaint_due = true;
        }
        // **The co-op lobby** (ADR 0222 §11), heard on every screen while it
        // is hosted; the page drawn again when what it shows has changed.
        if crate::coop_host::with(|host| host.pump(self.shell, std::time::Instant::now())) {
            self.repaint_due = true;
        }
        // **A player's co-op lobby** (ADR 0222 §11): its launch becomes the
        // MULTIPLAYER page's join.
        if crate::coop_remote::with(|lobby| lobby.pump(std::time::Instant::now())) {
            self.repaint_due = true;
        }
        // The player's co-op Mechlab swapped in or out (C12f).
        if crate::coop_remote::with(|lobby| lobby.swap_lab(self.shell)) {
            self.repaint_due = true;
        }
        // A design's working copy, the campaign's Mechlab on it, swapped in
        // or out the same way (item 31).
        if screens::design_bay::swap_lab(self.shell, self.archive) {
            self.repaint_due = true;
        }
        if let Some(window) = &self.window
            && (self.repaint_due
                || self.vr.active()
                || self.ui.has_input()
                || self.paint.is_none()
                || self.media.active()
                || self.credits.is_some()
                || self.credits_rolling()
                || self.letter.pending()
                || self.budget.is_some()
                || self.environment.busy()
                // The preview studio's Mech turns on the device.
                || (self.device.is_some() && self.studio.turning())
                || (self.title_up && (self.title_live || self.title.pending())))
        {
            // **The shell's frame cap** ([`shell_frame_period`]): a frame
            // wanted before its time waits for it, the loop sleeping until
            // then (input still wakes it). A scripted run's budget is not
            // held back.
            let now = std::time::Instant::now();
            if !self.vr.active()
                && let Some(period) = shell_frame_period()
                && self.budget.is_none()
                && let Some(due) = self.last_frame.map(|last| last + period)
                && now < due
            {
                event_loop.set_control_flow(ControlFlow::WaitUntil(due));
                return;
            }
            self.last_frame = Some(now);
            window.request_redraw();
        }
    }
}

/// `MERCS_SHELL_FRAME_CAP=<frames a second>|off` (the android lane, the
/// owner's proposal of 2026-11-29): the most frames a second the shell draws.
/// **30 on Android by default** (the rooms are near still and were bound by
/// their pixels, the SoC at 106 C within minutes); none elsewhere, as before.
pub const SHELL_FRAME_CAP_LEVER: &str = "MERCS_SHELL_FRAME_CAP";

/// The shell's frame cap by default: 30 a second on Android, none elsewhere.
const SHELL_FRAME_CAP: Option<u32> = if cfg!(target_os = "android") {
    Some(30)
} else {
    None
};

/// **The least time between the shell's frames**, from
/// [`SHELL_FRAME_CAP_LEVER`] or [`SHELL_FRAME_CAP`]; `None` uncapped. Said
/// once where there is one.
fn shell_frame_period() -> Option<std::time::Duration> {
    static PERIOD: std::sync::OnceLock<Option<std::time::Duration>> = std::sync::OnceLock::new();
    *PERIOD.get_or_init(|| {
        let period = shell_frame_period_of(std::env::var(SHELL_FRAME_CAP_LEVER).ok().as_deref());
        if let Some(period) = period {
            println!(
                "shell: at most {:.0} frames a second ({SHELL_FRAME_CAP_LEVER}=off for none)",
                1.0 / period.as_secs_f64()
            );
        }
        period
    })
}

/// [`shell_frame_period`] for a lever's word: `off`, `0` or `none` uncapped,
/// a count from 1 to 1000 that many a second, else the default.
fn shell_frame_period_of(lever: Option<&str>) -> Option<std::time::Duration> {
    let cap = match lever.map(str::trim) {
        Some(word) if matches!(word.to_ascii_lowercase().as_str(), "off" | "0" | "none") => None,
        Some(word) => word
            .parse::<u32>()
            .ok()
            .filter(|n| (1..=1000).contains(n))
            .or(SHELL_FRAME_CAP),
        None => SHELL_FRAME_CAP,
    };
    cap.map(|n| std::time::Duration::from_secs_f64(1.0 / f64::from(n)))
}

#[cfg(test)]
mod shell_frame_cap_tests {
    use super::*;

    /// **The lever's words**: a count caps, `off` uncaps, anything else and
    /// unset the default (none on the desktop: as before).
    #[test]
    fn the_shell_frame_cap_reads_its_lever() {
        let every = |n: f64| Some(std::time::Duration::from_secs_f64(1.0 / n));
        let default = SHELL_FRAME_CAP.and_then(|n| every(f64::from(n)));
        assert_eq!(shell_frame_period_of(Some("30")), every(30.0));
        assert_eq!(shell_frame_period_of(Some(" 60 ")), every(60.0));
        for off in ["off", "OFF", "0", "none"] {
            assert_eq!(shell_frame_period_of(Some(off)), None, "{off}");
        }
        for other in [None, Some("fast"), Some("5000")] {
            assert_eq!(shell_frame_period_of(other), default, "{other:?}");
        }
        assert_eq!(SHELL_FRAME_CAP.is_some(), cfg!(target_os = "android"));
    }
}

/// **The dedicated server's window, one frame** (ADR 0159,
/// `crate::server_window`): drawn here, beside the menu pages whose
/// controls it is made of.
pub(crate) fn draw_server_window(
    context: &egui::Context,
    window: &mut crate::server_window::ServerWindow,
) {
    screens::server_window(context, window);
}

/// The first-run setup's window (ADR 0194), one frame.
pub(crate) fn draw_install_window(
    context: &egui::Context,
    setup: &mut crate::install_window::Setup,
) {
    screens::install_window(context, setup);
}

#[cfg(test)]
pub(crate) use screens::test_title;

/// The screens, each a function over its view-model.
mod screens {
    mod salvage_screen {
        include!("salvage_screen.rs");
    }

    /// What the ending says of the company: how its defeat came out (ADR
    /// 0327), or what it was worth.
    fn ending_verdict(ending: &mercs_shell::shell::EndingView) -> String {
        match (ending.defeat, ending.mode) {
            (Some(line), _) => line.to_owned(),
            (None, Mode::Mercenary) => "The linear campaign is over.".to_owned(),
            (None, Mode::MercenaryCommander) if ending.net_worth >= ending.threshold => format!(
                "Rich: the company's worth clears {}.",
                money(ending.threshold)
            ),
            (None, Mode::MercenaryCommander) => format!(
                "Poor: the company's worth falls short of {}.",
                money(ending.threshold)
            ),
        }
    }
    mod roster_screen {
        include!("roster_screen.rs");
    }
    pub(crate) mod store_screen {
        include!("store_screen.rs");
    }
    mod repair_screen {
        include!("repair_screen.rs");
    }
    pub(crate) mod bay_detail {
        include!("bay_detail.rs");
    }
    mod mechlab_screen {
        include!("mechlab_screen.rs");
    }
    mod title_screen {
        include!("title_screen.rs");
    }
    mod sound_page {
        include!("sound_page.rs");
    }
    mod menu_pages {
        include!("menu_pages.rs");
    }
    pub(crate) mod net_page {
        include!("net_page.rs");
    }
    mod server_page {
        include!("server_page.rs");
    }
    mod install_page {
        include!("install_page.rs");
    }
    mod twin_page {
        include!("twin_page.rs");
    }
    mod devices_page {
        include!("devices_page.rs");
    }
    mod coop_page {
        include!("coop_page.rs");
    }
    mod coop_lobby_page {
        include!("coop_lobby_page.rs");
    }
    mod shell_touch {
        include!("shell_touch.rs");
    }
    pub(crate) mod layout_b {
        include!("layout_b.rs");
    }
    pub(crate) mod design_bay {
        include!("design_bay.rs");
    }

    pub(crate) mod ia_page {
        include!("ia_page.rs");
    }
    use super::*;
    use egui::{Align, Color32, Layout, RichText, Ui};
    /// The Options page's tabs, for the screen self-test.
    pub(super) use menu_pages::{
        AboutDetail, Tab, close_detail, open_detail, reset_tab, show_graphics_tab, show_tab,
        take_fox_request,
    };

    /// The touch Hangar's detail tab's context key (0 STATS, 1 CONDITION,
    /// 2 CREW), for the self-test's stills.
    pub(super) const TOUCH_HANGAR_DETAIL: &str = shell_touch::HANGAR_DETAIL;

    /// The touch Hangar's RENAME editor's context key (the Mech's identity),
    /// for the self-test's stills.
    pub(super) const TOUCH_RENAMING: &str = shell_touch::RENAMING;

    /// The touch Briefing's right column's context key (true LANCE, with
    /// the contract's terms; false TRANSMISSION), for the self-test's stills.
    pub(super) const TOUCH_BRIEFING_LANCE: &str = shell_touch::LANCE_SHOWN;

    /// The touch Controls page's CONTROLLER sub-page's context key (0
    /// SETTINGS, 1 BUTTONS), for the self-test's stills.
    pub(super) const TOUCH_CONTROLS_SUB: &str = shell_touch::CONTROLS_SUB;

    /// The touch Store's mode's context key (0 CONTRACT STOCK, 1 OWNED),
    /// for the self-test's stills.
    pub(super) const TOUCH_STORE_OWNED: &str = shell_touch::STORE_OWNED;

    /// The touch MechLab's step's context key (0 LOADOUT, 1 ADD
    /// EQUIPMENT, 2 ARMOUR, 3 ENGINE), for the self-test's stills.
    pub(super) const TOUCH_LAB_STEP: &str = shell_touch::LAB_STEP;

    /// The touch Repair's mode's context key (0 SECTIONS, 1 PARTS), for
    /// the self-test's stills.
    pub(super) const TOUCH_REPAIR_PARTS: &str = shell_touch::REPAIR_PARTS;

    /// The touch Personnel's context keys, for the self-test's stills:
    /// FOR HIRE (1), SEAT's list open (1).
    pub(super) const TOUCH_PERSONNEL_HIRE: &str = shell_touch::PERSONNEL_HIRE;
    pub(super) const TOUCH_PERSONNEL_SEATING: &str = shell_touch::PERSONNEL_SEATING;

    /// Board 2's touch Salvage on its fixture, for the self-test's stills;
    /// `leave`, LEAVE MECH's page that asks once over it.
    pub(super) fn touch_salvage_review(context: &egui::Context, wrecks: bool, leave: bool) {
        shell_touch::salvage_review(context, wrecks, leave);
    }

    /// **The pad's B in the Mechlab steps back before it leaves** (the
    /// controller's traps): its DISCARD question, a window (Weapon groups,
    /// Fitting costs) or the touch lab's COST DETAILS or ADD EQUIPMENT
    /// first. Whether B was taken.
    pub(super) fn lab_back(context: &egui::Context, shell: &Shell) -> bool {
        shell.screen == mercs_shell::Screen::MechLab
            && (mechlab_screen::lab_back(context) || shell_touch::lab_back(context))
    }

    /// **The Mechlab's buttons on a pad** (ADR 0302), a career's lab, a
    /// design's working copy and a co-op player's: LB and RB step the
    /// selected section as the frame lays the cards out (down the desktop's
    /// left column and then its right; the touch grid's rows), round; X
    /// strips the ringed fitted part, as its `−` does; Y fits the ringed
    /// inventory row into the selected section, as its FIT does; Menu is the
    /// bar's ACCEPT
    /// (APPLY, SEND), its refusal said where it is dark; View is the bar's
    /// DISCARD & RETURN (asking first with work pending; with none, the touch
    /// lab's OWNED MECHS) or the working copy's CANCEL. Each through the
    /// shell call the control makes, the ring kept in the lab after an edit
    /// (`mechlab_screen::ring_after`). A button with nothing to act on does
    /// nothing and says nothing. **An open window or question holds the pad**:
    /// behind it the buttons do nothing, but View answers DISCARD's question
    /// as B does, keeping the work. Whether the step was the lab's.
    pub(super) fn lab_button(
        ui: &ui::UiHost,
        shell: &mut Shell,
        archive: &Archive,
        step: crate::pad_bindings::MenuNav,
    ) -> bool {
        use crate::pad_bindings::MenuNav;
        use mechlab_screen::Ringed;
        if shell.screen != mercs_shell::Screen::MechLab
            || !matches!(
                step,
                MenuNav::LeftBumper
                    | MenuNav::RightBumper
                    | MenuNav::West
                    | MenuNav::North
                    | MenuNav::Menu
                    | MenuNav::View
            )
        {
            return false;
        }
        let view = shell.mechlab_view(archive);
        let context = ui.context();
        let touch = ui.fits_touch();
        let design = shell.design_lab_state().is_some();
        let coop = shell.coop_lab_state().is_some();
        match lab_pad(ui, shell, &view) {
            LabPad::Off => return false,
            // DISCARD's question up: View keeps the work, as B does.
            LabPad::Asking { lab } => {
                if step == MenuNav::View {
                    if lab {
                        let _ = mechlab_screen::lab_back(context) || shell_touch::lab_back(context);
                    } else {
                        design_bay::back();
                    }
                }
                return true;
            }
            LabPad::Held => return true,
            LabPad::Live => {}
        }
        let ringed = context
            .memory(egui::Memory::focused)
            .and_then(|id| mechlab_screen::ringed_at(context, id));
        match step {
            MenuNav::LeftBumper | MenuNav::RightBumper => {
                let Some((previous, next)) = mechlab_screen::bumper_sections(touch, &view) else {
                    return true;
                };
                shell.select_lab_section(if step == MenuNav::RightBumper {
                    next
                } else {
                    previous
                });
                // The ring on a part of the section left stays on the parts.
                if let Some((place, kind @ Ringed::Fitted(..))) = ringed {
                    mechlab_screen::ring_after(context, kind, place, false);
                }
            }
            MenuNav::West => {
                if let Some((place, kind @ Ringed::Fitted(section, slot))) = ringed {
                    mechlab_screen::remove_part(shell, section, slot);
                    mechlab_screen::ring_after(context, kind, place, false);
                }
            }
            MenuNav::North => {
                if let Some((place, kind @ Ringed::Stock(index))) = ringed {
                    shell.lab_place(index, view.selected_section);
                    mechlab_screen::ring_after(context, kind, place, false);
                }
            }
            MenuNav::Menu => {
                if view.focus.is_some() {
                    match view.accept_refusal {
                        Some(reason) => shell.notice = Some(reason.to_owned()),
                        None => {
                            shell.accept_mechlab();
                        }
                    }
                }
            }
            _ if coop => {}
            _ if design => shell.ask_design_lab(mercs_shell::shell::DesignAsk::Cancel),
            _ if view.pending => {
                if touch {
                    shell_touch::lab_ask_discard(context);
                } else {
                    mechlab_screen::ask_discard(context);
                }
            }
            _ if touch => {
                shell.return_to_lab_list();
            }
            _ => {
                shell.discard_mechlab();
            }
        }
        true
    }

    /// **Whether the Mechlab's buttons act now** ([`lab_button`]'s gate):
    /// not in the lab (or choosing its Mech); a question up (the lab's
    /// DISCARD's, `lab`, or a working copy's); a window holding the pad; or
    /// live.
    enum LabPad {
        Off,
        Asking { lab: bool },
        Held,
        Live,
    }

    fn lab_pad(ui: &ui::UiHost, shell: &Shell, view: &mercs_shell::shell::MechLabView) -> LabPad {
        if shell.screen != mercs_shell::Screen::MechLab || view.choosing {
            return LabPad::Off;
        }
        let context = ui.context();
        let asking = if ui.fits_touch() {
            shell_touch::lab_asking(context) && view.pending
        } else {
            mechlab_screen::asking(context)
        };
        if asking || (shell.design_lab_state().is_some() && design_bay::asking_discard()) {
            LabPad::Asking { lab: asking }
        } else if ui.pad_held() {
            LabPad::Held
        } else {
            LabPad::Live
        }
    }

    /// **The button pictures for a pass** (ADR 0303), from the host's last
    /// pass: the set (none: no pictures), whether the Mechlab's buttons act
    /// ([`lab_pad`], the gate their routing reads), and the panels LT and RT
    /// would jump to (`UiHost::panel_jumps`, the jump's own choice).
    pub(super) fn pad_pictures(
        ui: &ui::UiHost,
        shell: &Shell,
        archive: &Archive,
        set: Option<crate::pad_badges::Set>,
    ) -> crate::pad_badges::Shown {
        let Some(set) = set else {
            return crate::pad_badges::Shown::default();
        };
        let lab = shell.screen == mercs_shell::Screen::MechLab
            && matches!(
                lab_pad(ui, shell, &shell.mechlab_view(archive)),
                LabPad::Live
            );
        let panels = if crate::pad_badges::has(set, crate::pad::PadButton::RightTrigger) {
            ui.panel_jumps()
        } else {
            [None; 2]
        };
        crate::pad_badges::Shown {
            set: Some(set),
            lab,
            panels,
        }
    }

    /// The pad's B on a touch page's own ask (LEAVE MECH's): answers
    /// whether the ask took it (`shell_touch::salvage_ask_back`).
    pub(super) fn touch_ask_back(context: &egui::Context) -> bool {
        shell_touch::salvage_ask_back(context)
            || shell_touch::personnel_ask_back(context)
            || shell_touch::coop_ask_back(context)
    }

    /// The first-run setup's window (ADR 0194), one frame.
    pub(super) fn install_window(
        context: &egui::Context,
        setup: &mut crate::install_window::Setup,
    ) {
        install_page::draw(context, setup);
    }

    /// The dedicated server's window (ADR 0159), one frame.
    pub(super) fn server_window(
        context: &egui::Context,
        window: &mut crate::server_window::ServerWindow,
    ) {
        server_page::draw(context, window);
    }

    /// The Graphics tab's rows alone, for the screen self-test's whole view,
    /// under the HUD the run resolves (its levers over the defaults).
    pub(super) fn graphics_page(ui: &mut Ui) {
        let presentation = super::resolved_ruleset(None).presentation;
        menu_pages::graphics(
            ui,
            presentation.hud == HudStyle::Enhanced,
            presentation.mech_models == MechModels::Remade,
        );
    }
    #[cfg(test)]
    pub(crate) fn test_title(
        host: &mut ui::UiHost,
        size: (u32, u32),
    ) -> (ui::UiPaint, egui::Pos2, bool) {
        host.set_reference_height(theme::frame::HEIGHT);
        let title = mercs_shell::shell::TitleView {
            has_saves: false,
            career_open: false,
        };
        let mut clicked = false;
        let choice = title_screen::Choice::InstantAction;
        let (paint, _) = host.run(size, |ctx| {
            ctx.data_mut(|d| d.insert_temp(egui::Id::new(TITLE_STILL), true));
            clicked |= title_screen::draw(ctx, &title, &None, None) == Some(choice);
        });
        let button = host
            .context()
            .read_response(egui::Id::new(("title-button", choice as u8)))
            .unwrap();
        (paint, button.rect.center(), clicked)
    }

    use title_screen::Part;
    pub(super) use title_screen::STILL as TITLE_STILL;
    pub(super) use title_screen::{LIVE as TITLE_LIVE, SHOWN as TITLE_SHOWN};

    fn colour(c: theme::Colour) -> Color32 {
        Color32::from_rgba_unmultiplied(c.r, c.g, c.b, c.a)
    }

    fn money(value: i32) -> String {
        let digits = value.unsigned_abs().to_string();
        let mut out = String::new();
        for (i, ch) in digits.chars().enumerate() {
            if i > 0 && (digits.len() - i) % 3 == 0 {
                out.push(',');
            }
            out.push(ch);
        }
        if value < 0 { format!("− {out}") } else { out }
    }

    /// **A contract's terms before its mission is flown** (item 25), one
    /// line each with its label padded to `width`: a generated contract's
    /// pay and salvage, which are what it settles (`allowed` the word for
    /// salvage it may offer); an authored contract's declared fields, only
    /// those it declares, each in its own words. A label as long as the
    /// column ("Maximum pay (whole contract)") stands on its own line and
    /// its value under the others' values, so every value keeps one column.
    fn term_lines(terms: &mercs_shell::shell::Terms, width: usize, allowed: &str) -> Vec<String> {
        match terms.generated {
            Some((pay, salvage)) => vec![
                format!("{:<width$}{}", "Pay", money(pay)),
                format!(
                    "{:<width$}{}",
                    "Salvage",
                    if salvage { allowed } else { "none" }
                ),
            ],
            None => terms
                .declared_lines()
                .into_iter()
                .flat_map(|(label, value)| {
                    let w = width.max(16);
                    if label.len() < w {
                        vec![format!("{label:<w$}{value}")]
                    } else {
                        // Two lines, not one with a break: a label drops
                        // the spaces that open a row after a break.
                        vec![label.to_owned(), format!("{:w$}{value}", "")]
                    }
                })
                .collect(),
        }
    }

    /// An offer line's second row: its dates, the pay its terms name (none
    /// where an authored contract declares none) and its scene.
    fn offer_summary(offer: &mercs_shell::shell::OfferLine) -> String {
        let pays = offer
            .terms
            .offer_pays(money)
            .map(|pays| format!(" · {pays}"))
            .unwrap_or_default();
        format!("{}{pays} · scene {}", offer.dates, offer.scenario)
    }

    fn label(ui: &mut Ui, style: &theme::TypeStyle, colour_of: theme::Colour, text: &str) {
        ui.label(
            RichText::new(text)
                .font(ui::font_id(style))
                .color(colour(colour_of)),
        );
    }

    /// **A line with its words of damage in the red of the inventory's
    /// damaged rows** (ADR 0336), what stands before and after them in the
    /// line's own `format`.
    fn damage_line(
        [before, damage, after]: [&str; 3],
        format: &egui::TextFormat,
    ) -> egui::text::LayoutJob {
        let red = egui::TextFormat {
            color: colour(palette::MONEY_NEG),
            ..format.clone()
        };
        let mut job = egui::text::LayoutJob::default();
        for (words, format) in [(before, format), (damage, &red), (after, format)] {
            job.append(words, 0.0, format.clone());
        }
        job
    }

    fn section_label(ui: &mut Ui, text: &str) {
        label(
            ui,
            &type_ramp::SECTION_LABEL,
            palette::AMBER_DIM,
            &text.to_uppercase(),
        );
    }

    fn panel_title(ui: &mut Ui, text: &str) {
        label(
            ui,
            &type_ramp::PANEL_TITLE,
            palette::TEXT_TITLE,
            &text.to_uppercase(),
        );
    }

    fn body(ui: &mut Ui, text: &str) {
        label(ui, &type_ramp::BODY, palette::TEXT, text);
    }

    fn muted(ui: &mut Ui, text: &str) {
        label(ui, &type_ramp::LIST_SUB, palette::TEXT_MUTED, text);
    }

    fn data(ui: &mut Ui, text: &str) {
        if text.starts_with(' ') {
            // A justified layout trims a row's leading spaces; a value set
            // under the others' column (a long term's label above it) keeps
            // its indent in a plain left one.
            ui.with_layout(egui::Layout::top_down(egui::Align::LEFT), |ui| {
                label(ui, &type_ramp::DATA, palette::TEXT, text);
            });
        } else {
            label(ui, &type_ramp::DATA, palette::TEXT, text);
        }
    }

    /// The career's date and what the contract in view means for it (item
    /// 17): the date as a figure, then each line, a warning in the ink a
    /// figure that needs weighing takes.
    fn calendar_block(ui: &mut Ui, calendar: &mercs_shell::shell::CalendarView) {
        calendar_block_in(ui, calendar, &type_ramp::DATA, &type_ramp::LIST_SUB);
    }

    /// [`calendar_block`] with the date in `figure` and its lines in
    /// `detail` (the Starport page's company column).
    fn calendar_block_in(
        ui: &mut Ui,
        calendar: &mercs_shell::shell::CalendarView,
        figure: &theme::TypeStyle,
        detail: &theme::TypeStyle,
    ) {
        if calendar.date.is_empty() {
            return;
        }
        label(
            ui,
            figure,
            palette::TEXT,
            &format!("Current date  {}", calendar.date),
        );
        for line in &calendar.lines {
            if line.warning {
                label(ui, detail, palette::AMBER_BRIGHT, &line.text);
            } else {
                label(ui, detail, palette::TEXT_MUTED, &line.text);
            }
        }
    }

    /// The reading register: amber body on the darker glass, the measure
    /// held by the panel's width.
    fn reading(ui: &mut Ui, text: &str) {
        for paragraph in text.split('\n') {
            let paragraph = paragraph.trim();
            if paragraph.is_empty() {
                ui.add_space(type_ramp::READING_PARAGRAPH_GAP * 0.5);
                continue;
            }
            ui.label(
                RichText::new(paragraph)
                    .font(ui::font_id(&type_ramp::BODY_READ))
                    .color(colour(palette::AMBER)),
            );
        }
    }

    /// Whether a playing movie takes the whole window on this screen: every
    /// one does but the briefing's, which plays in the briefing screen's
    /// transmission panel as the original's did (`0x1005A59A` case 3; ADR
    /// 0033, amended 2026-09-23).
    pub(crate) fn movie_fills_window(screen: mercs_shell::Screen) -> bool {
        matches!(
            screen,
            mercs_shell::Screen::Ending
                | mercs_shell::Screen::Takeoff
                | mercs_shell::Screen::Cinematic
        )
    }

    #[test]
    fn the_briefing_movie_plays_in_its_panel_and_the_rest_fill_the_window() {
        use mercs_shell::Screen;
        assert!(!movie_fills_window(Screen::Briefing));
        for screen in [Screen::Ending, Screen::Takeoff, Screen::Cinematic] {
            assert!(movie_fills_window(screen), "{screen:?}");
        }
    }

    /// Text in a ramp style, its tracking applied.
    fn styled(text: &str, style: &theme::TypeStyle, ink: theme::Colour) -> RichText {
        RichText::new(text)
            .font(ui::font_id(style))
            .color(colour(ink))
            .extra_letter_spacing(style.tracking * style.size)
    }

    /// The reading pane: the darker glass, its padding, and the amber accent
    /// line along its top.
    fn reading_pane<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
        let (x, y) = theme::frame::READING_PADDING;
        let shown = egui::Frame::new()
            .fill(colour(palette::PANEL_READ))
            .stroke(egui::Stroke::new(1.0, colour(palette::STROKE_GLASS)))
            .inner_margin(egui::Margin::symmetric(x, y))
            .show(ui, add);
        let rect = shown.response.rect;
        ui.painter().rect_filled(
            egui::Rect::from_min_max(
                rect.min,
                egui::pos2(rect.max.x, rect.min.y + theme::frame::ACCENT_LINE),
            ),
            0.0,
            colour(palette::AMBER),
        );
        shown.inner
    }

    /// One of a reading pane's page tabs: amber when shown, glass when not.
    fn page_tab(ui: &mut Ui, text: &str, selected: bool) -> bool {
        let (fill, ink, stroke) = if selected {
            (palette::AMBER, palette::ON_AMBER, palette::AMBER)
        } else {
            (palette::ROW, palette::TEXT, palette::STROKE_CONTROL)
        };
        let button = egui::Button::new(styled(text, &type_ramp::BUTTON_SMALL, ink))
            .fill(colour(fill))
            .stroke(egui::Stroke::new(1.0, colour(stroke)))
            .min_size(egui::vec2(120.0, theme::controls::GLASS_HEIGHTS[2]));
        ui::follow_focus(ui.add(button)).clicked()
    }

    /// Whose voice a page is in: the employer's orders and the news, or the
    /// pilot's own journal.
    #[derive(Clone, Copy, PartialEq, Eq)]
    enum Register {
        Orders,
        Journal,
    }

    /// **The reading pane's type**: the desktop's ramp ([`Self::DESKTOP`],
    /// the token sheet's) or the touch shell's (board 2, decision 1: 16/24
    /// body, about 60 characters a line).
    struct ReadingRamp {
        title: theme::TypeStyle,
        heading: theme::TypeStyle,
        label: theme::TypeStyle,
        label_width: f32,
        data: theme::TypeStyle,
        body: theme::TypeStyle,
        section: theme::TypeStyle,
        badge: theme::TypeStyle,
        gap: f32,
    }

    impl ReadingRamp {
        const DESKTOP: Self = Self {
            title: type_ramp::READING_TITLE,
            heading: type_ramp::READING_HEADING,
            label: type_ramp::READING_LABEL,
            label_width: type_ramp::READING_LABEL_WIDTH,
            data: type_ramp::DATA_SMALL,
            body: type_ramp::BODY_READ,
            section: type_ramp::SECTION_LABEL,
            badge: type_ramp::STATUS_BADGE,
            gap: type_ramp::READING_PARAGRAPH_GAP,
        };
    }

    /// Authored text laid out by what each line is. See the token sheet's
    /// *The reading pane's structure*.
    fn authored(ui: &mut Ui, blocks: &[mercs_shell::shell::Block], register: Register) {
        authored_in(ui, blocks, register, &ReadingRamp::DESKTOP);
    }

    /// **A briefing's ORDERS or JOURNAL writing itself in**
    /// ([`crate::write_in`]), once a visit to the briefing; held finished in
    /// a screen's picture ([`TITLE_STILL`]).
    fn briefing_writes_in<R>(
        ui: &mut Ui,
        briefing: &mercs_shell::shell::BriefingView,
        add: impl FnOnce(&mut Ui) -> R,
    ) -> R {
        let detail = &briefing.detail;
        let visit = egui::Id::new(("write-in briefing", &detail.definition, &detail.scenario));
        let journal = briefing.journal_open && briefing.journal.is_some();
        let name = if journal { "journal" } else { "orders" };
        crate::write_in::page(ui, held_still(ui), visit, visit.with(journal), name, add)
    }

    /// **A MercNet article writing itself in**, once a visit to MercNet.
    fn article_writes_in<R>(
        ui: &mut Ui,
        news: &mercs_shell::shell::MercNetView,
        add: impl FnOnce(&mut Ui) -> R,
    ) -> R {
        let visit = egui::Id::new("write-in mercnet");
        let article = news
            .selected_dispatch
            .as_ref()
            .map(|d| d.definition.as_str());
        let page = visit.with((news.selected, article));
        crate::write_in::page(ui, held_still(ui), visit, page, "article", add)
    }

    fn held_still(ui: &Ui) -> bool {
        ui.ctx()
            .data(|d| d.get_temp::<bool>(egui::Id::new(TITLE_STILL)))
            .unwrap_or(false)
    }

    /// **The debrief's figures counting** ([`crate::count_up`]), once a
    /// debrief, named by its figures; held finished in a screen's picture
    /// ([`TITLE_STILL`]). Desktop and touch draw from it.
    fn debrief_count(
        ui: &Ui,
        record: &mercs_shell::shell::DebriefRecord,
    ) -> crate::count_up::Moment {
        let s = &record.settlement;
        let debrief = egui::Id::new((
            "count-up debrief",
            &record.definition,
            &record.scenario,
            record.success,
            s.gross_payment,
            s.compensation,
            s.expenses,
            s.balance_before,
            s.balance_after,
        ));
        crate::count_up::debrief(ui.ctx(), held_still(ui), debrief)
    }

    /// **The desktop debrief's Settlement column**, its income and its
    /// balance after as they stand at `moment` of their count
    /// ([`crate::count_up`]); finished, the column as it always was.
    fn debrief_settlement(
        ui: &mut Ui,
        record: &mercs_shell::shell::DebriefRecord,
        moment: crate::count_up::Moment,
    ) {
        use crate::count_up::figure;
        let s = &record.settlement;
        let income = s.gross_payment.wrapping_add(s.compensation);
        let reward = |amount: i32| figure(moment.reward(amount), amount, money);
        // The original's debrief prints the award as
        // "Contract compensation" and sums it into
        // "Total Income" (0x1001B7E0).
        data(ui, &format!("Compensation    {}", reward(s.compensation)));
        data(ui, &format!("Rates and kills {}", reward(s.gross_payment)));
        data(ui, &format!("Confirmed kills {}", s.confirmed_kills));
        data(ui, &format!("Total income    {}", reward(income)));
        let e = record.expense_breakdown;
        data(ui, &format!("Mech expenses    {}", money(-e.mechs)));
        data(ui, &format!("Fixed expenses   {}", money(-e.fixed)));
        data(ui, &format!("Crew salaries    {}", money(-e.crew)));
        data(ui, &format!("Support salaries {}", money(-e.support)));
        data(ui, &format!("Expenses total  {}", money(-s.expenses)));
        ui.add_space(8.0);
        data(ui, &format!("Balance before  {}", money(s.balance_before)));
        let balance = moment.total(s.balance_before, s.balance_after);
        label(
            ui,
            &type_ramp::READOUT_BALANCE,
            if balance < 0 {
                palette::MONEY_NEG
            } else {
                palette::AMBER
            },
            &format!(
                "Balance after   {}",
                figure(balance, s.balance_after, money)
            ),
        );
        if !s.applied {
            muted(
                ui,
                "Computed and not applied: the linear mode keeps no books.",
            );
        }
    }

    /// [`authored`] in a ramp of the caller's.
    fn authored_in(
        ui: &mut Ui,
        blocks: &[mercs_shell::shell::Block],
        register: Register,
        ramp: &ReadingRamp,
    ) {
        use mercs_shell::shell::{Block, ObjectiveKind};
        let ink = match register {
            Register::Orders => palette::AMBER,
            Register::Journal => palette::TEXT,
        };
        let gap = ramp.gap;
        let mut entries = 0;
        let mut index = 0;
        while index < blocks.len() {
            if index > 0 {
                ui.add_space(gap * 0.5);
            }
            // The journal's own heading is its page's title.
            let title = match &blocks[index] {
                Block::Title(text) => Some(text),
                Block::Heading(text) if register == Register::Journal && index == 0 => Some(text),
                _ => None,
            };
            if let Some(text) = title {
                ui.add(
                    egui::Label::new(styled(
                        &text.to_uppercase(),
                        &ramp.title,
                        palette::TEXT_TITLE,
                    ))
                    .wrap(),
                );
                ui.add_space(4.0);
                index += 1;
                continue;
            }
            match &blocks[index] {
                Block::Title(_) => {}
                Block::Heading(text) => {
                    ui.add(
                        egui::Label::new(styled(
                            &text.to_uppercase(),
                            &ramp.heading,
                            palette::AMBER_BRIGHT,
                        ))
                        .wrap(),
                    );
                }
                Block::Section(text) => {
                    ui.add_space(gap * 0.5);
                    label(
                        ui,
                        &ramp.section,
                        palette::AMBER_DIM,
                        &text.trim_end_matches(':').to_uppercase(),
                    );
                    let width = ui.available_width();
                    let (rect, _) =
                        ui.allocate_exact_size(egui::vec2(width, 1.0), egui::Sense::hover());
                    ui.painter()
                        .rect_filled(rect, 0.0, colour(palette::DIVIDER));
                }
                Block::Field { .. } => {
                    while let Some(Block::Field { label, value }) = blocks.get(index) {
                        ui.horizontal_top(|ui| {
                            ui.allocate_ui_with_layout(
                                egui::vec2(ramp.label_width, 22.0),
                                Layout::left_to_right(Align::Center),
                                |ui| {
                                    ui.set_min_width(ramp.label_width);
                                    ui.label(styled(
                                        &label.to_uppercase(),
                                        &ramp.label,
                                        palette::AMBER_DIM,
                                    ));
                                },
                            );
                            ui.add(
                                egui::Label::new(styled(value, &ramp.data, palette::TEXT)).wrap(),
                            );
                        });
                        index += 1;
                    }
                    continue;
                }
                Block::Objective { .. } => {
                    while let Some(Block::Objective { kind, text }) = blocks.get(index) {
                        let (tag, tint) = match kind {
                            ObjectiveKind::Target => ("TARGET", palette::AMBER),
                            ObjectiveKind::Bonus => ("BONUS", palette::AMBER_BRIGHT),
                            ObjectiveKind::Bounty => ("BOUNTY", palette::MONEY_POS),
                            ObjectiveKind::Return => ("RETURN", palette::TEXT_MUTED),
                        };
                        ui.horizontal_top(|ui| {
                            egui::Frame::new()
                                .stroke(egui::Stroke::new(1.0, colour(tint.with_alpha(140))))
                                .fill(colour(tint.with_alpha(24)))
                                .inner_margin(egui::Margin::symmetric(8, 2))
                                .show(ui, |ui| {
                                    ui.set_min_width(64.0);
                                    ui.label(styled(tag, &ramp.badge, tint));
                                });
                            ui.add_space(8.0);
                            ui.add(
                                egui::Label::new(styled(text, &ramp.data, palette::TEXT)).wrap(),
                            );
                        });
                        ui.add_space(4.0);
                        index += 1;
                    }
                    continue;
                }
                Block::Dateline(text) => {
                    if entries > 0 {
                        ui.add_space(gap * 0.5);
                        let width = ui.available_width();
                        let (rect, _) =
                            ui.allocate_exact_size(egui::vec2(width, 1.0), egui::Sense::hover());
                        ui.painter()
                            .rect_filled(rect, 0.0, colour(palette::DIVIDER));
                        ui.add_space(gap * 0.5);
                    }
                    entries += 1;
                    ui.horizontal(|ui| {
                        let (rect, _) =
                            ui.allocate_exact_size(egui::vec2(8.0, 8.0), egui::Sense::hover());
                        ui.painter().rect_filled(rect, 0.0, colour(palette::AMBER));
                        ui.add_space(4.0);
                        ui.label(styled(&text.to_uppercase(), &ramp.data, palette::AMBER_DIM));
                    });
                }
                Block::Directive(text) => {
                    let shown = egui::Frame::new()
                        .fill(colour(palette::ROW_SELECTED))
                        .inner_margin(egui::Margin {
                            left: 16,
                            right: 12,
                            top: 8,
                            bottom: 8,
                        })
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.add(
                                egui::Label::new(styled(text, &ramp.body, palette::TEXT_TITLE))
                                    .wrap(),
                            );
                        });
                    let rect = shown.response.rect;
                    ui.painter().rect_filled(
                        egui::Rect::from_min_max(
                            rect.min,
                            egui::pos2(rect.min.x + theme::controls::ROW_SELECTED_BAR, rect.max.y),
                        ),
                        0.0,
                        colour(palette::AMBER),
                    );
                }
                Block::Paragraph(text) => {
                    ui.add(egui::Label::new(styled(text, &ramp.body, ink)).wrap());
                }
                // A debrief's `\q`: its caller draws the table there
                // (`debrief_text`).
                Block::Table => {}
            }
            index += 1;
        }
    }

    /// The debrief's own text (`0x1001EDE1`): the scene's `DBFS` or `DBFF`
    /// report, the objectives table where it says `\q`, then the losses
    /// and the salvage; and its second page, the news, behind the
    /// original's one toggle (`0x100206BB` case 2), drawn as two tabs as
    /// the briefing's is. The pane scrolls rather than pages. See
    /// docs/behavior/campaign-mission-result.md, *The debrief's text*.
    fn debrief_text(
        ui: &mut Ui,
        shell: &mut Shell,
        record: &mercs_shell::shell::DebriefRecord,
        text: Option<&mercs_shell::shell::DebriefText>,
        news_open: bool,
        awards: &[String],
    ) {
        use mercs_shell::shell::Block;
        let news = text.and_then(|t| t.news.as_ref());
        if news.is_some() {
            ui.horizontal(|ui| {
                if page_tab(ui, "DEBRIEF", !news_open) {
                    shell.debrief_page(false);
                }
                if page_tab(ui, "NEWS", news_open) {
                    shell.debrief_page(true);
                }
            });
            ui.add_space(16.0);
        }
        // Why a won mission offers no salvage: with the results, under the
        // cash bounty and in its weight; at the foot only where the text
        // draws no table.
        let mut withheld = record
            .salvage_withheld
            .filter(|_| !record.salvage_allowed)
            .map(|w| w.line());
        // What the contract hands over, the same way.
        let mut awards = awards.to_vec();
        egui::ScrollArea::vertical()
            .id_salt(("debrief", news_open))
            .max_height(ui.available_height().max(200.0))
            .show(ui, |ui| {
                ui::pad_scroll(ui);
                if let (Some(news), true) = (news, news_open) {
                    authored(ui, news, Register::Orders);
                    return;
                }
                match text {
                    Some(text) if text.on_file => {
                        for (index, part) in
                            text.report.split(|b| matches!(b, Block::Table)).enumerate()
                        {
                            if index > 0 {
                                objectives_table(ui, &record.table, withheld.take(), &awards);
                                awards.clear();
                            }
                            authored(ui, part, Register::Orders);
                        }
                    }
                    // The original's box for a text not on file
                    // (`0x100076EB`), then a panel with no text, so no
                    // table: the pay alone.
                    Some(text) => muted(
                        ui,
                        &format!("No briefing/debriefing on file for: {}", text.name),
                    ),
                    None => {}
                }
                ui.add_space(16.0);
                if !record.mechs_lost.is_empty() {
                    label(
                        ui,
                        &type_ramp::BODY,
                        palette::MONEY_NEG,
                        &format!("Mechs lost: {}", record.mechs_lost.join(", ")),
                    );
                }
                if !record.crew_lost.is_empty() {
                    label(
                        ui,
                        &type_ramp::BODY,
                        palette::MONEY_NEG,
                        &format!("Crew lost: {}", record.crew_lost.join(", ")),
                    );
                }
                // A hired aerotech pilot (`RULE` 149) goes with his fighter.
                if let Some(name) = &record.aerotech_lost {
                    label(
                        ui,
                        &type_ramp::BODY,
                        palette::MONEY_NEG,
                        &format!("Aerotech lost: {name}"),
                    );
                }
                ui.add_space(8.0);
                if record.salvage_allowed {
                    muted(
                        ui,
                        "Salvage: this contract allows recovery. Continue to review any candidate wrecks.",
                    );
                } else if let Some(line) = withheld {
                    data(ui, line);
                } else if record.salvage_withheld.is_none() {
                    muted(ui, "Salvage: none on this contract.");
                }
                for line in &awards {
                    data(ui, line);
                }
            });
    }

    /// The table the shell writes where a debrief's text says `\q`
    /// (`0x1001BB15`): *Time*, *Type*, *Objective*, *Status* and, in career
    /// mode, *Reward*, completed objectives first by time; then the cash
    /// bounty, or outside career mode the kill count; then `withheld`, the
    /// reason a won mission offers no salvage, and `awards`, what the
    /// contract hands over, in the bounty's weight.
    fn objectives_table(
        ui: &mut Ui,
        table: &mercs_campaign::debrief::Table,
        withheld: Option<&str>,
        awards: &[String],
    ) {
        ui.add_space(8.0);
        if table.rows.is_empty() {
            muted(ui, "The result names no objectives.");
        } else {
            egui::Grid::new("debrief-objectives")
                .num_columns(if table.career { 5 } else { 4 })
                .spacing(egui::vec2(18.0, 6.0))
                .show(ui, |ui| {
                    for heading in ["Time", "Type", "Objective", "Status"] {
                        section_label(ui, heading);
                    }
                    if table.career {
                        section_label(ui, "Reward");
                    }
                    ui.end_row();
                    for row in &table.rows {
                        // **The recovered hour-wrap quirk**, not a division
                        // done here: the hours are computed and discarded,
                        // so an objective at 3,600 seconds prints `00:00`.
                        // `mercs_campaign::settlement::display_time` is that
                        // rule; `None`, a time never reached, prints `DNF`.
                        // See docs/behavior/campaign-mission-result.md,
                        // *Objective time display quirk*.
                        let time = row
                            .time
                            .map_or_else(|| "DNF".to_owned(), |(m, s)| format!("{m:02}:{s:02}"));
                        label(ui, &type_ramp::DATA_SMALL, palette::TEXT_MUTED, &time);
                        label(ui, &type_ramp::DATA_SMALL, palette::AMBER_DIM, row.kind);
                        label(ui, &type_ramp::BODY, palette::TEXT, &row.objective);
                        let succeeded = row.status == "Successful";
                        label(
                            ui,
                            &type_ramp::DATA_SMALL,
                            if succeeded {
                                palette::MONEY_POS
                            } else {
                                palette::MONEY_NEG
                            },
                            row.status,
                        );
                        if table.career {
                            let reward = row.reward.map(money).unwrap_or_default();
                            label(ui, &type_ramp::DATA_SMALL, palette::TEXT, &reward);
                        }
                        ui.end_row();
                    }
                });
        }
        ui.add_space(6.0);
        match table.bounty {
            Some(bounty) => data(
                ui,
                &format!(
                    "Cash bounty for {} confirmed kill{}  {}",
                    table.kills,
                    if table.kills == 1 { "" } else { "s" },
                    money(bounty)
                ),
            ),
            None if !table.career => {
                data(ui, &format!("Total confirmed kills: {}", table.kills));
            }
            None => {}
        }
        for line in withheld
            .into_iter()
            .chain(awards.iter().map(String::as_str))
        {
            data(ui, line);
        }
        ui.add_space(8.0);
    }

    fn primary(ui: &mut Ui, text: &str) -> bool {
        primary_sized(ui, text, 0.0)
    }

    fn primary_sized(ui: &mut Ui, text: &str, width: f32) -> bool {
        let button = egui::Button::new(
            RichText::new(text)
                .font(ui::font_id(&type_ramp::BUTTON))
                .color(colour(palette::ON_AMBER)),
        )
        .fill(colour(palette::AMBER))
        .min_size(egui::vec2(width, theme::controls::PRIMARY_HEIGHT));
        ui::follow_focus(ui.add(button)).clicked()
    }

    /// A primary that can be greyed out, in the sheet's own disabled look:
    /// `rgba(255,255,255,.04)` behind a `rgba(255,255,255,.12)` stroke, with
    /// `text.disabled` on it.
    ///
    /// [`primary`] cannot do this by being wrapped in `add_enabled_ui`: it
    /// names its fill and its ink outright, so a disabled one still comes out
    /// amber and reads as pressable while refusing every press.
    fn primary_enabled(ui: &mut Ui, text: &str, enabled: bool) -> bool {
        primary_enabled_response(ui, text, enabled).clicked()
    }

    /// [`primary_enabled`] greyed and pressable all the same, for one whose
    /// press says what it waits for.
    fn primary_waiting(ui: &mut Ui, text: &str, waiting: bool) -> bool {
        if waiting {
            ui::follow_focus(ui.add(primary_button(text, false))).clicked()
        } else {
            primary(ui, text)
        }
    }

    /// [`primary_enabled`]'s response, for a badge on it (ADR 0303).
    fn primary_enabled_response(ui: &mut Ui, text: &str, enabled: bool) -> egui::Response {
        ui::follow_focus(ui.add_enabled(enabled, primary_button(text, enabled)))
    }

    /// The primary in its live look or its greyed one.
    fn primary_button(text: &str, enabled: bool) -> egui::Button<'static> {
        let (fill, ink, stroke) = if enabled {
            (palette::AMBER, palette::ON_AMBER, palette::AMBER)
        } else {
            (palette::ROW, palette::TEXT_DISABLED, palette::DIVIDER)
        };
        egui::Button::new(
            RichText::new(text)
                .font(ui::font_id(&type_ramp::BUTTON))
                .color(colour(ink)),
        )
        .fill(colour(fill))
        .stroke(egui::Stroke::new(1.0, colour(stroke)))
        .min_size(egui::vec2(0.0, theme::controls::PRIMARY_HEIGHT))
    }

    fn glass(ui: &mut Ui, text: &str) -> bool {
        glass_sized(ui, text, 0.0)
    }

    /// [`glass`]'s response, for a badge on it (ADR 0303).
    fn glass_response(ui: &mut Ui, text: &str) -> egui::Response {
        glass_sized_response(ui, text, 0.0)
    }

    /// A glass button that can be greyed out, for the same reason as
    /// [`primary_enabled`].
    fn glass_enabled(ui: &mut Ui, text: &str, enabled: bool) -> bool {
        glass_enabled_sized(ui, text, enabled, 0.0)
    }

    /// [`glass_enabled`] at least `width` wide.
    fn glass_enabled_sized(ui: &mut Ui, text: &str, enabled: bool, width: f32) -> bool {
        let ink = if enabled {
            palette::TEXT
        } else {
            palette::TEXT_DISABLED
        };
        let button = egui::Button::new(
            RichText::new(text)
                .font(ui::font_id(&type_ramp::BUTTON_SMALL))
                .color(colour(ink)),
        )
        .fill(colour(palette::ROW))
        .stroke(egui::Stroke::new(
            1.0,
            colour(if enabled {
                palette::STROKE_CONTROL
            } else {
                palette::DIVIDER
            }),
        ))
        .min_size(egui::vec2(width, theme::controls::GLASS_HEIGHTS[1]));
        ui::follow_focus(ui.add_enabled(enabled, button)).clicked()
    }

    fn glass_sized(ui: &mut Ui, text: &str, width: f32) -> bool {
        glass_sized_response(ui, text, width).clicked()
    }

    fn glass_sized_response(ui: &mut Ui, text: &str, width: f32) -> egui::Response {
        let button = egui::Button::new(
            RichText::new(text)
                .font(ui::font_id(&type_ramp::BUTTON_SMALL))
                .color(colour(palette::TEXT)),
        )
        .min_size(egui::vec2(width, theme::controls::GLASS_HEIGHTS[1]));
        ui::follow_focus(ui.add(button))
    }

    fn danger(ui: &mut Ui, text: &str) -> bool {
        let button = egui::Button::new(
            RichText::new(text)
                .font(ui::font_id(&type_ramp::BUTTON_SMALL))
                .color(colour(palette::MONEY_NEG)),
        )
        .fill(colour(
            palette::MONEY_NEG.with_alpha(theme::controls::DANGER_FILL),
        ))
        .stroke(egui::Stroke::new(
            1.0,
            colour(palette::MONEY_NEG.with_alpha(theme::controls::DANGER_STROKE)),
        ))
        .min_size(egui::vec2(0.0, theme::controls::GLASS_HEIGHTS[1]));
        ui::follow_focus(ui.add(button)).clicked()
    }

    /// One list row: a filled frame with a selection bar, and **nothing
    /// interactive of its own**.
    ///
    /// Use [`row_pick`] where the row itself is the control. The two are
    /// separate because they cannot both be true of one row: a row that
    /// interacts covers everything inside it.
    fn row(ui: &mut Ui, selected: bool, add: impl FnOnce(&mut Ui)) {
        draw_row(ui, selected, add);
    }

    /// A row that is itself the control: clicking anywhere on it selects it.
    ///
    /// **It must not contain a button.** The interaction below is registered on
    /// the frame's whole rect, after its children, so it sits over them and
    /// takes their clicks — which is exactly the fault the owner reported on
    /// 2026-09-12, when HIRE on the personnel screen did nothing. See
    /// `row_tests`.
    fn row_pick(ui: &mut Ui, selected: bool, add: impl FnOnce(&mut Ui)) -> bool {
        pick_response(ui, selected, add).clicked()
    }

    /// A picking row's own control. **The pick has an id of its own**: the
    /// frame allocates its rect under the row's id with a hover sense, and
    /// the toolkit takes the focus from any id a widget registers without
    /// wanting it, so a pick under the frame's id lost the focus the frame
    /// after it gained it and the pad could not walk a list.
    fn pick_response(ui: &mut Ui, selected: bool, add: impl FnOnce(&mut Ui)) -> egui::Response {
        let row = draw_row(ui, selected, add);
        ui::follow_focus(ui.interact(row.rect, row.id.with("pick"), egui::Sense::click()))
    }

    fn draw_row(ui: &mut Ui, selected: bool, add: impl FnOnce(&mut Ui)) -> egui::Response {
        let fill = if selected {
            colour(palette::ROW_SELECTED)
        } else {
            colour(palette::ROW)
        };
        egui::Frame::new()
            .fill(fill)
            .inner_margin(egui::Margin::symmetric(12, 8))
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                add(ui);
                if selected {
                    let rect = ui.min_rect();
                    ui.painter().rect_filled(
                        egui::Rect::from_min_size(
                            egui::pos2(rect.left() - 12.0, rect.top() - 8.0),
                            egui::vec2(theme::controls::ROW_SELECTED_BAR, rect.height() + 16.0),
                        ),
                        0.0,
                        colour(palette::AMBER),
                    );
                }
            })
            .response
    }

    /// One row of either hangar list, and **a picking row**: the row itself
    /// is the control and it carries nothing to press.
    ///
    /// BUY and SELL are in the bottom bar, where the repair screen puts
    /// REPAIR, and that is not a layout preference — it is the rule
    /// [`row_pick`] states and `row_tests` pins. A row that interacts covers
    /// what is inside it, so a BUY button drawn here would never see a click,
    /// which is the fault the owner reported on 2026-09-12. A row that has to
    /// carry a button uses [`row`] instead.
    fn bay_row(ui: &mut Ui, entry: &HangarRow, selected: bool, market_available: bool) -> bool {
        row_pick(ui, selected, |ui| {
            label(
                ui,
                &type_ramp::LIST_TITLE,
                palette::TEXT_TITLE,
                &entry.mech.display_name,
            );
            match entry.list {
                // No for-sale row names a pilot, whatever its record holds.
                BayList::ForSale => muted(
                    ui,
                    &format!(
                        "{} · {} t · tech year {}",
                        entry.mech.designation, entry.mech.tonnage, entry.mech.era_year
                    ),
                ),
                // A Mech the player named shows its model beside its name.
                BayList::Owned => muted(
                    ui,
                    &format!(
                        "{}{} · {} t · {}",
                        entry
                            .mech
                            .model_beside()
                            .map_or_else(String::new, |model| format!("{model} · ")),
                        entry.mech.designation,
                        entry.mech.tonnage,
                        entry.mech.pilot.as_deref().unwrap_or("no pilot")
                    ),
                ),
            }
            // The row's own figure, and never the valuation: a for-sale row
            // shows the asking price, an owned one the 60% a sale credits.
            let (badge, tint) = match entry.list {
                BayList::ForSale if entry.affordable => {
                    (format!("PRICE {}", money(entry.price)), palette::AMBER)
                }
                BayList::ForSale => (
                    format!("PRICE {} · beyond the balance", money(entry.price)),
                    palette::MONEY_NEG,
                ),
                BayList::Owned => (
                    format!("SELL CREDIT {}", money(entry.price)),
                    palette::MONEY_POS,
                ),
            };
            if market_available {
                label(ui, &type_ramp::STATUS_BADGE, tint, &badge);
            }
            if entry.list == BayList::Owned && entry.mech.damaged {
                label(
                    ui,
                    &type_ramp::STATUS_BADGE,
                    palette::MONEY_NEG,
                    &format!("DAMAGED · repair {}", money(entry.mech.repair_cost)),
                );
            }
        })
    }

    /// **RENAME** (tester feedback item 41, ADR 0290): the selected owned
    /// Mech's name field, the kind a career's own name is typed in (its
    /// on-screen keys too), and the button. The words live in the context
    /// by the Mech, from its given name; RENAME, or Enter in the field, gives
    /// them to the shell, which keeps the name with the Mech, and an empty
    /// field gives the designation back. The hint is that designation.
    fn rename_mech(
        ui: &mut Ui,
        shell: &mut Shell,
        identity: mercs_campaign::career::Identity,
        mech: &mercs_shell::shell::MechLine,
    ) {
        use mercs_campaign::career::MECH_NAME_LIMIT;
        let id = egui::Id::new(("mech-name", identity));
        // The words typed, and the given name they were typed over: a name
        // changed by other means starts the field again from it.
        let given = shell.mech_given_name(identity).unwrap_or("").to_owned();
        let mut text = ui
            .ctx()
            .data(|d| d.get_temp::<(String, String)>(id))
            .filter(|(from, _)| *from == given)
            .map_or_else(|| given.clone(), |(_, text)| text);
        let response = menu_pages::field(ui, crate::osk::MECH_NAME, &mut text, &mech.model);
        #[cfg(test)]
        ui.ctx()
            .data_mut(|d| d.insert_temp(egui::Id::new("bay-mech-name"), response.rect));
        if text.chars().count() > MECH_NAME_LIMIT {
            text = text.chars().take(MECH_NAME_LIMIT).collect();
        }
        let entered = response.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        ui.add_space(6.0);
        let pressed = ui
            .horizontal(|ui| {
                let pressed = glass(ui, "RENAME");
                #[cfg(test)]
                {
                    let button = ui.min_rect();
                    ui.ctx()
                        .data_mut(|d| d.insert_temp(egui::Id::new("bay-rename"), button));
                }
                label(
                    ui,
                    &type_ramp::FOOTNOTE,
                    palette::TEXT_MUTED,
                    &format!(
                        "Up to {MECH_NAME_LIMIT} characters. Empty gives the designation back."
                    ),
                );
                pressed
            })
            .inner;
        if pressed || entered {
            shell.rename_mech(identity, &text);
        }
        // A name taken starts the field again from it on the next pass; a
        // refused one keeps its words, to be mended under the notice.
        ui.ctx().data_mut(|d| d.insert_temp(id, (given, text)));
    }

    /// The selected bay row's figures: what the sheet calls the Hangar's
    /// "stats", which is the whole Mech and not the section-by-section table
    /// — that one is the repair screen's "section readout", where the sheet
    /// puts it and where it has the width to print without wrapping.
    /// Why BUY is greyed, when it is, in the engine's own order: the bay's
    /// twelve before the price. `None` on an owned row, and on a for-sale row
    /// the bay would take — the refusal that counts still comes back from
    /// [`Shell::buy_mech`] as a notice, and this only explains the grey.
    /// **The Controls page** (ADR 0034): the pad drawn with what each of its
    /// controls does, every action with its button and a rebind, and the
    /// stick settings. A binding is saved as it is made, and a slider when
    /// its drag ends.
    fn controls_page(ui: &mut Ui) {
        use crate::pad::PadKind;
        use crate::pad_bindings::{Layer, MODIFIER, PadAction, PadSettings, ThrottleModel};
        crate::controls_page::with(|page| {
            // **The flight devices' half** (ADR 0110, phase 3), over
            // the pad's on a strip of its own.
            devices_page::view_strip(ui, page);
            // Flight devices already have two independent scroll areas.
            if page.flight.view == crate::controls_page::View::FlightDevices {
                devices_page::flight_devices(ui, page);
                return;
            }
            // **Both halves scroll** (devices-p3): under the strip, the
            // pad's panel ran past the foot of the page (its Head tracking
            // row unseen), and six devices hid the picked one's live view.
            egui::ScrollArea::vertical()
                .id_salt(("controls-page", page.flight.view))
                .show(ui, |ui| {
                    if page.flight.view == crate::controls_page::View::KeyboardMouse {
                        page.keyboard_mouse.draw(ui);
                        return;
                    }
                    let kind = page.kind();
                    ui.columns(2, |columns| {
                        panel(&mut columns[0], "Controller", |ui| {
                            ui.horizontal(|ui| {
                                let mut shown = kind;
                                // **The pad follows its focus down the page**
                                // (`ui::follow_pad_focus`): every control
                                // of the page counts, so a step goes on
                                // past the fold.
                                ui::follow_pad_focus(ui.radio_value(&mut shown, PadKind::Xbox, "Xbox"));
                                ui::follow_pad_focus(ui.radio_value(
                                    &mut shown,
                                    PadKind::PlayStation,
                                    "PlayStation",
                                ));
                                if shown != kind {
                                    page.shown = Some(shown);
                                }
                                ui.add_space(16.0);
                                muted(
                                    ui,
                                    &if page.pad.connected {
                                        format!("Connected: {}", page.pad.name)
                                    } else {
                                        "No controller connected".to_owned()
                                    },
                                );
                            });
                            ui.add_space(8.0);
                            ui.horizontal(|ui| {
                                let modifier = MODIFIER.name(kind);
                                ui::follow_pad_focus(ui.radio_value(
                                    &mut page.layer,
                                    Layer::First,
                                    "First layer",
                                ));
                                ui::follow_pad_focus(ui.radio_value(
                                    &mut page.layer,
                                    Layer::Second,
                                    format!("Second layer ({modifier} held)"),
                                ));
                            });
                            pad_diagram(ui, page);
                            ui.add_space(12.0);
                            let mut settings = page.controls.settings;
                            // **Saved once, when a drag ends**, or at once for a click,
                            // a typed figure or a step from the keys or the pad; the
                            // setting itself takes effect as it moves. **The pad's
                            // Left and Right step a ringed value** by a hundredth
                            // of its range (`ui::pad_slider`).
                            let mut save = false;
                            let mut slider = |ui: &mut Ui,
                                              text: &str,
                                              value: &mut f32,
                                              range: std::ops::RangeInclusive<f32>| {
                                body(ui, text);
                                let step = ui::slider_step(&range);
                                let mut response =
                                    ui.add(egui::Slider::new(&mut *value, range.clone()));
                                ui::pad_slider(&mut response, value, range, step);
                                let response = ui::follow_pad_focus(response);
                                save |= response.drag_stopped()
                                    || (response.changed() && !response.dragged());
                                ui.end_row();
                            };
                            egui::Grid::new("pad-settings")
                                .num_columns(2)
                                .show(ui, |ui| {
                                slider(
                                    ui,
                                    "Aim sensitivity, left and right",
                                    &mut settings.pan_sensitivity,
                                    PadSettings::SENSITIVITY,
                                );
                                slider(
                                    ui,
                                    "Aim sensitivity, up and down",
                                    &mut settings.tilt_sensitivity,
                                    PadSettings::SENSITIVITY,
                                );
                                slider(
                                    ui,
                                    "Left stick dead zone",
                                    &mut settings.left_dead_zone,
                                    PadSettings::DEAD_ZONE,
                                );
                                slider(
                                    ui,
                                    "Right stick dead zone",
                                    &mut settings.right_dead_zone,
                                    PadSettings::DEAD_ZONE,
                                );
                                slider(
                                    ui,
                                    "Trigger pull to fire",
                                    &mut settings.trigger_threshold,
                                    PadSettings::TRIGGER,
                                );
                                slider(
                                    ui,
                                    "Rumble (nought is off)",
                                    &mut settings.rumble,
                                    PadSettings::RUMBLE,
                                );
                                });
                            let mut spring = settings.throttle == ThrottleModel::Spring;
                            for changed in [
                                ui.checkbox(&mut settings.invert_aim_y, "Invert the aim up and down"),
                                ui.checkbox(
                                    &mut settings.swap_sticks,
                                    "Swap the sticks (aim on the left)",
                                ),
                                ui.checkbox(
                                    &mut spring,
                                    "Throttle follows the stick (off: a lever that stays where it is left)",
                                ),
                            ]
                            .map(|response| ui::follow_pad_focus(response).changed())
                            {
                                save |= changed;
                            }
                            settings.throttle = if spring {
                                ThrottleModel::Spring
                            } else {
                                ThrottleModel::Lever
                            };
                            // **The shell's button pictures** (ADR 0303).
                            ui.horizontal(|ui| {
                                body(ui, "Button pictures in the shell");
                                for choice in crate::pad_bindings::ButtonPictures::ALL {
                                    save |= ui::follow_pad_focus(ui.radio_value(
                                        &mut settings.button_pictures,
                                        choice,
                                        choice.label(),
                                    ))
                                    .changed();
                                }
                            });
                            page.controls.settings = settings;
                            // **Head tracking** (ADR 0170): read from the next
                            // flight, both presets; a headset's pose wins over it.
                            ui.add_space(6.0);
                            save |= head_tracking_row(ui, page);
                            if save {
                                page.save();
                            }
                        });
                        panel(&mut columns[1], "Buttons", |ui| {
                            match page.capturing {
                                Some(action) => reading(
                                    ui,
                                    &format!(
                                        "Press a button for {}; hold {} first for the second layer. Menu cancels.",
                                        action.label(),
                                        MODIFIER.name(kind)
                                    ),
                                ),
                                None => muted(
                                    ui,
                                    &format!(
                                        "Each button holds one action a layer; a rebind moves it. Hold {} for the second layer; a tap of it alone is its own action.",
                                        MODIFIER.name(kind)
                                    ),
                                ),
                            }
                            ui.add_space(6.0);
                            let list_height = (ui.available_height() - 72.0).max(120.0);
                            egui::ScrollArea::vertical()
                                .max_height(list_height)
                                .show(ui, |ui| {
                                    egui::Grid::new("pad-actions")
                                        .num_columns(3)
                                        .striped(true)
                                        .show(ui, |ui| {
                                            for action in PadAction::ALL {
                                                body(ui, action.label());
                                                let bound = page.binding_text(action);
                                                data(ui, bound.as_deref().unwrap_or("—"));
                                                ui.horizontal(|ui| {
                                                    let waiting = page.capturing == Some(action);
                                                    if glass(ui, if waiting { "WAITING" } else { "REBIND" })
                                                    {
                                                        page.capture(action);
                                                    }
                                                    if bound.is_some() && glass(ui, "CLEAR") {
                                                        page.controls.unbind(action);
                                                        page.save();
                                                    }
                                                });
                                                ui.end_row();
                                            }
                                        });
                                });
                            ui.add_space(8.0);
                            ui.horizontal(|ui| {
                                if glass(ui, "RESET TO DEFAULTS") {
                                    page.reset_to_defaults();
                                }
                                if let Some(status) = &page.status {
                                    ui.add_space(12.0);
                                    muted(ui, status);
                                }
                            });
                        });
                    });
                });
        });
    }

    /// **The Head tracking row** (ADR 0170, *The Controls page and the
    /// address*): its box; the address and port its packets come to, applied
    /// by APPLY or by leaving the field changed, refused unless it parses and
    /// then checked by opening it (the box ticked on, and the page opened
    /// with it on, check it too); what the check said, in red when the game
    /// can't open it; what to set in OpenTrack; and `MERCS_OPENTRACK` where
    /// it flies over the row. Returns whether the controls changed.
    fn head_tracking_row(ui: &mut Ui, page: &mut crate::controls_page::Page) -> bool {
        use crate::head_look::{self, Said};
        let mut save = false;
        if ui::follow_pad_focus(ui.checkbox(
            &mut page.controls.head.opentrack,
            "Head tracking: OpenTrack's \"UDP over network\" output (from the next flight; Insert recentres)",
        ))
        .changed()
        {
            page.head.ticked(&page.controls.head);
            save = true;
        }
        ui.horizontal(|ui| {
            body(ui, "Address and port");
            let field = ui::follow_pad_focus(
                ui.add(
                    egui::TextEdit::singleline(&mut page.head.text)
                        .desired_width(180.0)
                        .hint_text(head_look::DEFAULT_ADDRESS),
                ),
            );
            let applied = glass(ui, "APPLY");
            let escaped = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Escape));
            let left_changed =
                field.lost_focus() && page.head.text.trim() != page.controls.head.address;
            if escaped {
                // Escape gives the typing up: the field shows the row's address again.
                page.head.text.clone_from(&page.controls.head.address);
            } else if applied || left_changed {
                save |= page.head.apply(&mut page.controls.head);
            }
        });
        match &page.head.said {
            Some(Said::Opens(text)) => muted(ui, text),
            Some(Said::Refused(text) | Said::WontOpen(text)) => {
                label(ui, &type_ramp::BODY, palette::DANGER, text);
            }
            None => {}
        }
        muted(ui, &head_look::opentrack_side(&page.controls.head.address));
        if let Some(lever) = std::env::var(head_look::OPENTRACK_LEVER)
            .ok()
            .filter(|v| !v.trim().is_empty())
        {
            muted(
                ui,
                &format!(
                    "{}={lever} is set: it flies over this row for this run.",
                    head_look::OPENTRACK_LEVER
                ),
            );
        }
        if std::mem::take(&mut page.head.reveal) {
            ui.scroll_to_cursor(Some(egui::Align::Max));
        }
        save
    }

    /// The pad drawing with a callout for each control, laid out in
    /// Phaethon's widened view box and scaled to the panel's width.
    fn pad_diagram(ui: &mut Ui, page: &crate::controls_page::Page) {
        use crate::pad_art::{self, DIAGRAM_MIN, DIAGRAM_SIZE, Side};
        let kind = page.kind();
        let width = ui.available_width();
        let scale = width / DIAGRAM_SIZE[0];
        let (rect, _) = ui.allocate_exact_size(
            egui::vec2(width, DIAGRAM_SIZE[1] * scale),
            egui::Sense::hover(),
        );
        // The panel's clip rather than the diagram's, so a long label may run
        // past the box.
        let painter = ui.painter().clone();
        let at = |point: [f32; 2]| {
            egui::pos2(
                rect.min.x + (point[0] - DIAGRAM_MIN[0]) * scale,
                rect.min.y + (point[1] - DIAGRAM_MIN[1]) * scale,
            )
        };
        for stroke in &pad_art::art(kind).strokes {
            let points: Vec<egui::Pos2> = stroke.points.iter().map(|point| at(*point)).collect();
            let pen = egui::Stroke::new((stroke.width * scale).max(1.0), colour(palette::TEXT));
            painter.add(if stroke.closed {
                egui::Shape::closed_line(points, pen)
            } else {
                egui::Shape::line(points, pen)
            });
        }
        let heading_font = egui::FontId::proportional((22.0 * scale).max(10.0));
        let line_font = egui::FontId::proportional((19.0 * scale).max(9.0));
        let line_height = line_font.size * 1.25;
        let leader = egui::Stroke::new(1.0, colour(palette::AMBER_DIM));
        for callout in pad_art::callouts(kind) {
            let (heading, lines) = page.callout_text(callout.spot);
            let (point, align, reach) = match callout.side {
                Side::Left(y) => ([pad_art::LEFT_COLUMN, y], egui::Align2::RIGHT_TOP, 8.0),
                Side::Right(y) => ([pad_art::RIGHT_COLUMN, y], egui::Align2::LEFT_TOP, -8.0),
                Side::Below(x, y) => ([x, y], egui::Align2::CENTER_TOP, 0.0),
            };
            let anchor = at(callout.anchor);
            let label = at(point);
            let end = egui::pos2(label.x + reach, label.y + heading_font.size * 0.6);
            painter.line_segment([anchor, end], leader);
            painter.circle_stroke(anchor, (6.0 * scale).max(2.0), leader);
            painter.text(
                label,
                align,
                heading,
                heading_font.clone(),
                colour(palette::AMBER),
            );
            let mut y = label.y + heading_font.size * 1.3;
            for line in lines {
                painter.text(
                    egui::pos2(label.x, y),
                    align,
                    line,
                    line_font.clone(),
                    colour(palette::TEXT_MUTED),
                );
                y += line_height;
            }
        }
    }

    /// **What a Starport column drew** (for the tests): the panel's place,
    /// the part its content shows in, the height that content takes, how far
    /// it is scrolled, and whether it scrolls at all.
    #[cfg(test)]
    #[derive(Clone, Copy, Debug, PartialEq)]
    pub(super) struct ColumnDrawn {
        pub(super) panel: egui::Rect,
        pub(super) view: egui::Rect,
        pub(super) content: f32,
        pub(super) offset: f32,
        pub(super) scrolls: bool,
    }

    #[cfg(test)]
    fn record_column(context: &egui::Context, index: usize, drawn: ColumnDrawn) {
        context.data_mut(|d| d.insert_temp(egui::Id::new(("starport-column", index)), drawn));
    }

    /// What the Starport page's column `index` drew in the last pass.
    #[cfg(test)]
    pub(super) fn column_drawn(context: &egui::Context, index: usize) -> Option<ColumnDrawn> {
        context.data(|d| d.get_temp(egui::Id::new(("starport-column", index))))
    }

    /// **A panel whose content scrolls under its heading** (the Starport
    /// page's columns, 2026-12-21): the panel takes the height it is given
    /// and its heading stays; what is under the heading scrolls by itself
    /// when it is the taller, and only then: by the wheel or a trackpad over
    /// it, a finger's drag, the pad's walk (a pick follows the focus) and its
    /// right stick (`ui::pad_scroll`). The kit's scroll cue fades an edge
    /// with more beyond it; on the touch frame egui's own bar is hidden, as
    /// `shell_touch`'s scroll regions hide it.
    fn scrolled_panel(ui: &mut Ui, title: &str, index: usize, add: impl FnOnce(&mut Ui)) {
        let shown = egui::Frame::new()
            .fill(colour(palette::PANEL_GLASS))
            .stroke(egui::Stroke::new(1.0, colour(palette::STROKE_GLASS)))
            .inner_margin(theme::frame::PANEL_PADDING)
            .show(ui, |ui| {
                panel_title(ui, title);
                ui.add_space(8.0);
                let mut area = egui::ScrollArea::vertical()
                    .id_salt(("starport-column", index))
                    .auto_shrink([false, false]);
                if crate::ui::touch::kit::fitted(ui.ctx()) {
                    area = area.scroll_bar_visibility(
                        egui::scroll_area::ScrollBarVisibility::AlwaysHidden,
                    );
                }
                let output = area.show(ui, |ui| {
                    ui::pad_scroll(ui);
                    // Words a finger drags, never a target.
                    ui.style_mut().interaction.selectable_labels = false;
                    add(ui);
                });
                crate::ui::touch::kit::scroll_cue(
                    ui,
                    output.id,
                    output.inner_rect,
                    output.content_size.y,
                    output.state.offset.y,
                );
                output
            });
        #[cfg(test)]
        record_column(
            ui.ctx(),
            index,
            ColumnDrawn {
                panel: shown.response.rect,
                view: shown.inner.inner_rect,
                content: shown.inner.content_size.y,
                offset: shown.inner.state.offset.y,
                scrolls: true,
            },
        );
        #[cfg(not(test))]
        let _ = (shown, index);
    }

    fn panel(ui: &mut Ui, title: &str, add: impl FnOnce(&mut Ui)) {
        egui::Frame::new()
            .fill(colour(palette::PANEL_GLASS))
            .stroke(egui::Stroke::new(1.0, colour(palette::STROKE_GLASS)))
            .inner_margin(theme::frame::PANEL_PADDING)
            .show(ui, |ui| {
                if !title.is_empty() {
                    panel_title(ui, title);
                    ui.add_space(8.0);
                }
                add(ui);
            });
    }

    /// **The career frame's top on the touch frame** (touch-kit-a.md,
    /// direction A, the Strip): the name row (y 0-36: the unit in 18
    /// condensed, the place in 12 mono after it, the balance in 18 mono at
    /// the right end with C-BILLS before it) and the nine tabs on their own
    /// row under it (`kit::tab_strip`, y 36-96), where on the desktop's one
    /// row the last tabs ran off a phone's screen and under the balance.
    fn touch_top_bar(context: &egui::Context, shell: &mut Shell, bar: &TopBar) {
        use crate::ui::touch::kit::{self, Face};
        egui::TopBottomPanel::top("top")
            .frame(egui::Frame::new())
            .show_separator_line(false)
            .exact_height(kit::TAB_ROW_BOTTOM)
            .show(context, |ui| {
                let frame = kit::Frame::of(ui.ctx());
                let painter = ui.painter().clone();
                let row = egui::Rect::from_min_max(
                    frame.screen.min,
                    egui::pos2(frame.screen.right(), frame.at(0.0, kit::NAME_ROW).y),
                );
                painter.rect_filled(row, 0.0, colour(palette::BAR_GLASS));
                let middle = row.center().y;
                let unit = kit::text(
                    &painter,
                    &bar.unit_name.to_uppercase(),
                    kit::size::PANEL_TITLE,
                    Face::Condensed,
                    0.04,
                    None,
                );
                let left = frame.at(kit::MARGIN, 0.0).x;
                let unit_width = unit.size().x;
                painter.galley(
                    egui::pos2(left, middle - unit.size().y * 0.5),
                    unit,
                    colour(palette::TEXT_TITLE),
                );
                let place = kit::text(
                    &painter,
                    &bar.place,
                    kit::size::LABEL,
                    Face::Mono,
                    0.0,
                    None,
                );
                painter.galley(
                    egui::pos2(left + unit_width + 12.0, middle - place.size().y * 0.5),
                    place,
                    colour(palette::TEXT_MUTED),
                );
                if bar.shows_balance {
                    let figure = kit::text(
                        &painter,
                        &money(bar.balance),
                        kit::size::BALANCE,
                        Face::Mono,
                        0.0,
                        None,
                    );
                    let ink = if bar.balance < 0 {
                        palette::MONEY_NEG
                    } else {
                        palette::AMBER
                    };
                    let right = frame.at(frame.column.width() - kit::MARGIN, 0.0).x;
                    let figure_left = right - figure.size().x;
                    painter.galley(
                        egui::pos2(figure_left, middle - figure.size().y * 0.5),
                        figure,
                        colour(ink),
                    );
                    let unit = kit::text(
                        &painter,
                        "C-BILLS",
                        kit::size::LABEL,
                        Face::CondensedLight,
                        0.12,
                        None,
                    );
                    painter.galley(
                        egui::pos2(
                            figure_left - 8.0 - unit.size().x,
                            middle - unit.size().y * 0.5,
                        ),
                        unit,
                        colour(palette::AMBER_DIM),
                    );
                }
                let labels: Vec<String> = bar
                    .tabs
                    .iter()
                    .map(|tab| shell.tab_label(tab.tab).to_owned())
                    .collect();
                let tabs: Vec<kit::Tab<'_>> = bar
                    .tabs
                    .iter()
                    .zip(&labels)
                    .map(|(tab, label)| kit::Tab {
                        label,
                        selected: tab.selected,
                        unread: tab.unread,
                        open: matches!(tab.availability, Availability::Open),
                    })
                    .collect();
                if let Some(index) = kit::tab_strip(ui, &frame, &tabs) {
                    shell.select_tab(bar.tabs[index].tab);
                }
            });
    }

    fn top_bar(context: &egui::Context, shell: &mut Shell, bar: &TopBar) {
        if crate::ui::touch::kit::fitted(context) {
            touch_top_bar(context, shell, bar);
            return;
        }
        egui::TopBottomPanel::top("top")
            .frame(
                egui::Frame::new()
                    .fill(colour(palette::BAR_GLASS))
                    .inner_margin(egui::Margin::symmetric(theme::frame::MARGIN as i8, 12)),
            )
            .exact_height(theme::frame::TOP_BAR)
            .show(context, |ui| {
                ui.horizontal_centered(|ui| {
                    label(
                        ui,
                        &type_ramp::PANEL_TITLE,
                        palette::TEXT_TITLE,
                        &bar.unit_name.to_uppercase(),
                    );
                    muted(ui, &bar.place);
                    if bar.shows_tabs {
                        ui.add_space(24.0);
                        let fit = tab_fit(ui, shell, bar);
                        for tab in &bar.tabs {
                            tab_button(ui, shell, tab, fit);
                        }
                    }
                    if bar.shows_balance {
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            let figure = if bar.balance < 0 {
                                palette::MONEY_NEG
                            } else {
                                palette::AMBER
                            };
                            label(ui, &type_ramp::READOUT, figure, &money(bar.balance));
                            label(ui, &type_ramp::COLUMN_HEADER, palette::AMBER_DIM, "C-BILLS");
                        });
                    }
                });
            });
    }

    /// A tab's label as the bar writes it.
    fn tab_text(shell: &Shell, tab: &TabView) -> String {
        let mut text = shell.tab_label(tab.tab).to_owned();
        if tab.unread {
            text.push_str(" •");
        }
        text
    }

    /// **The tabs fitted to the bar**: the room left beside the balance,
    /// against what the tabs take at their own size. A bar that fits draws
    /// them as before (1.0); one that does not (the ninth tab, CO-OP, in a
    /// 16:10 window: ADR 0222 §11) shrinks their type and width together,
    /// no further than 0.6, so the balance is never drawn over.
    fn tab_fit(ui: &Ui, shell: &Shell, bar: &TopBar) -> f32 {
        let painter = ui.painter();
        let measure = |text: String, style: &theme::TypeStyle| {
            painter
                .layout_no_wrap(text, ui::font_id(style), Color32::WHITE)
                .size()
                .x
        };
        let pad = ui.spacing().button_padding.x * 2.0;
        let gap = ui.spacing().item_spacing.x;
        let least = theme::controls::TAB_WIDTH * 0.8;
        let texts: Vec<f32> = bar
            .tabs
            .iter()
            .map(|tab| measure(tab_text(shell, tab), &type_ramp::TAB).max(least - pad))
            .collect();
        let fixed = texts.len() as f32 * (pad + gap);
        let balance = if bar.shows_balance {
            measure(money(bar.balance), &type_ramp::READOUT)
                + measure("C-BILLS".to_owned(), &type_ramp::COLUMN_HEADER)
                + 3.0 * gap
                + 16.0
        } else {
            0.0
        };
        let room = ui.available_width() - balance - fixed;
        let wanted: f32 = texts.iter().sum();
        if wanted <= 0.0 || wanted <= room {
            1.0
        } else {
            (room / wanted).clamp(0.6, 1.0)
        }
    }

    fn tab_button(ui: &mut Ui, shell: &mut Shell, tab: &TabView, fit: f32) {
        let (fill, text_colour) = match (tab.selected, tab.availability) {
            (true, _) => (colour(palette::AMBER), colour(palette::ON_AMBER)),
            (false, Availability::Open) => (colour(palette::BAR_GLASS), colour(palette::TEXT)),
            (false, _) => (colour(palette::BAR_GLASS), colour(palette::TEXT_DISABLED)),
        };
        let text = tab_text(shell, tab);
        let mut font = ui::font_id(&type_ramp::TAB);
        font.size *= fit;
        let button = egui::Button::new(RichText::new(text).font(font).color(text_colour))
            .fill(fill)
            .stroke(egui::Stroke::new(1.0, colour(palette::STROKE_CONTROL)))
            .min_size(egui::vec2(
                theme::controls::TAB_WIDTH * 0.8 * fit,
                theme::controls::TAB_HEIGHT,
            ));
        if ui.add(button).clicked() {
            shell.select_tab(tab.tab);
        }
    }

    fn notice_line(ui: &mut Ui, notice: &Option<String>) {
        if let Some(text) = notice {
            label(ui, &type_ramp::BODY, palette::AMBER_BRIGHT, text);
        }
    }

    /// One screen, from the shell's current view; actions go back to the
    /// shell, and an effect the loop must carry out comes out.
    pub fn draw(
        context: &egui::Context,
        shell: &mut Shell,
        archive: &Archive,
        notice: &mut Option<String>,
        effect: &mut Option<Effect>,
    ) {
        // A design's working copy (item 31): its frame's asks answered and
        // its dialog drawn over the lab, whichever lab is on screen.
        design_bay::lab_frame(context, shell, archive);
        if let Some(fresh) = shell.take_notice() {
            *notice = Some(fresh);
        }
        // **The touch shell's pages of board 2** (`shell_touch`), on the
        // kit's frame; the desktop's below, unchanged, when it is not.
        // The ending's film has gone and the credits come next: black between.
        if shell.credits_due() && crate::media::ended(context) {
            egui::CentralPanel::default()
                .frame(egui::Frame::new().fill(Color32::BLACK))
                .show(context, |_| {});
            context.request_repaint();
            return;
        }
        let touch = crate::ui::touch::kit::fitted(context);
        if !touch && movie_fills_window(shell.screen) && crate::media::draw_fullscreen(context) {
            return;
        }
        crate::crest::cache_context(
            context,
            shell.career.as_ref().and_then(|c| c.crest.as_ref()),
        );
        crate::remake::cache_liveries(context, shell.career.as_ref());
        // The bay and the MechLab draw what the career's presentation says
        // (the lever overriding it; see `remake::enabled`).
        crate::remake::set_career_models(
            shell.ruleset.presentation.mech_models == MechModels::Remade,
        );
        shell.prepare_random_offers(archive);
        shell.prepare_calendar(archive);
        shell.mend_archive_text(archive);
        // A career just loaded: its Mechs' fixed components (item 55).
        shell.mend_fixed_components(archive);
        crate::addon_contract::prepare(shell, archive);
        let mut view = shell.view(archive);
        // Hosting co-op, the briefing's LAUNCH is the lobby's, which leaves
        // the company's aerotech pilot behind (`RULE` 149).
        if let View::Briefing(briefing) = &mut view
            && briefing.aerotech.is_some()
            && shell.aerotech_stays_in_coop()
            && crate::coop_host::with(|h| h.lobby().is_some())
        {
            briefing.aerotech = Some(mercs_coop::page::AEROTECH_STAYS.to_owned());
        }
        // And who of the lance goes: the players, then the AI mates the
        // mission takes (ADR 0330).
        if let View::Briefing(briefing) = &mut view
            && let Some((connected, loan)) = crate::coop_host::with(|h| {
                h.lobby()
                    .map(|lobby| (lobby.connected(), lobby.loan().cloned()))
            })
        {
            (briefing.lance, briefing.lance_limit) =
                shell.coop_lance(&connected, loan.as_ref(), archive);
        }
        // The main menu's drawing says it is up (`main_menu`), for the
        // first-connect prompt.
        crate::devices::prompt::with(|p| p.main_menu = false);
        let bar = shell.top_bar();
        let screen_before = shell.screen;
        let act = |_shell: &mut Shell, produced: Effect, effect: &mut Option<Effect>| {
            if !matches!(produced, Effect::None) {
                *effect = Some(produced);
            }
        };
        // On touch, Options takes the whole frame (board 4, decision 1).
        if bar.shows_tabs && !(touch && shell.screen == mercs_shell::Screen::Options) {
            top_bar(context, shell, &bar);
        }
        // Keep the navigation tabs responsive while the doorway is in view.
        // Transaction panels appear after arrival instead of obscuring the door.
        if context
            .data(|d| d.get_temp::<bool>(egui::Id::new("shell-navigation-camera")))
            .unwrap_or(false)
            && !matches!(
                shell.screen,
                mercs_shell::Screen::SaveLoad
                    | mercs_shell::Screen::Options
                    | mercs_shell::Screen::Takeoff
                    | mercs_shell::Screen::Cinematic
                    | mercs_shell::Screen::StoryComplete
                    | mercs_shell::Screen::CancelContract
            )
        {
            egui::CentralPanel::default().show(context, |_| {});
            context.request_repaint();
            return;
        }
        if touch && touch_page(context, shell, archive, &view, &bar, notice, effect) {
            if let Some(fresh) = shell.take_notice() {
                *notice = Some(fresh);
            } else if shell.screen != screen_before {
                *notice = None;
            }
            crate::shell_roster::publish(context, shell, archive);
            return;
        }
        match view {
            // The title and the pages it opens beside it (`menu_pages`); the
            // options and the saves are the career's when the Bridge opened them.
            view @ (View::Title(_) | View::NewCareer(_)) => {
                main_menu(context, shell, archive, &view, &notice.clone(), effect);
            }
            view @ (View::Options(_) | View::SaveLoad(_)) if shell.in_main_menu() => {
                main_menu(context, shell, archive, &view, &notice.clone(), effect);
            }
            View::StoryComplete => {
                egui::CentralPanel::default().show(context, |ui| {
                    panel(ui, "Story complete", |ui| {
                        reading(
                            ui,
                            "Continue leading your company, or retire with its current net worth.",
                        );
                        muted(
                            ui,
                            "Continue opens unfinished named contracts and new random contracts.",
                        );
                        if primary(ui, "CONTINUE PLAYING") {
                            let e = shell.finish_story(true, archive);
                            act(shell, e, effect);
                        }
                        if glass(ui, "RETIRE") {
                            let e = shell.finish_story(false, archive);
                            act(shell, e, effect);
                        }
                        notice_line(ui, &notice.clone());
                    });
                });
            }
            View::CancelContract => {
                egui::CentralPanel::default().show(context, |ui| {
                    panel(ui, "Cancel contract", |ui| {
                        reading(ui, "Abandon this contract and return your company to Starport? This saves the return without a mission payment.");
                        if glass(ui, "KEEP CONTRACT") {
                            shell.back();
                        }
                        if primary(ui, "CANCEL AND RETURN") {
                            let e = shell.cancel_contract(archive);
                            act(shell, e, effect);
                        }
                        notice_line(ui, &notice.clone());
                    });
                });
            }
            View::Cinematic(movie) => {
                egui::CentralPanel::default().show(context, |ui| {
                    if let Some(movie) = movie {
                        label(ui, &type_ramp::HEADLINE, palette::TEXT_TITLE, movie.title());
                        if movie == mercs_shell::shell::Cinematic::Insolvency {
                            reading(
                                ui,
                                "Your unit cannot meet its running costs and has disbanded.",
                            );
                        } else if movie == mercs_shell::shell::Cinematic::ReplacementPoverty {
                            reading(
                                ui,
                                "Your company cannot afford a replacement Mech and has disbanded.",
                            );
                        }
                    }
                    crate::media::draw(ui, (ui.available_height() - 100.0).max(100.0));
                });
            }
            View::MechLab(view) => mechlab_screen::draw(context, shell, archive, &view, notice),
            View::Departure(departure) => {
                bottom_bar(context, shell, &notice.clone(), |ui, shell| {
                    if glass(ui, "BACK TO PREPARATION") {
                        shell.stand_down();
                    }
                    if departure.can_depart && primary(ui, "DEPART") {
                        let e = shell.depart(archive);
                        act(shell, e, effect);
                    }
                });
                egui::CentralPanel::default().show(context, |ui| {
                    panel(ui, "Depart Starport", |ui| {
                        body(ui, &departure.definition.to_uppercase());
                        for line in term_lines(&departure.terms, 12, "allowed") {
                            data(ui, &line);
                        }
                        calendar_block(ui, &departure.calendar);
                        ui.add_space(8.0);
                        muted(ui, "Commit to this contract and its intervening missions. Purchases, hiring and sales resume when the contract is resolved.");
                        if shell.career.as_ref().is_some_and(|c| c.mode == mercs_campaign::career::Mode::MercenaryCommander) {
                            muted(ui, "Complete customisation at Starport. Repairs and duty assignments remain available aboard ship.");
                        }
                        ui.add_space(16.0);
                        for slot in &departure.lance {
                            data(ui, &format!("{} / {}", slot.pilot, slot.mech.as_deref().unwrap_or("UNASSIGNED")));
                        }
                        muted(ui, "Departure saves your commitment before takeoff. Mission LAUNCH remains a separate action from briefing.");
                    });
                });
            }
            View::Takeoff => {
                bottom_bar(context, shell, &notice.clone(), |ui, shell| {
                    if glass(ui, "SKIP TO BRIDGE") {
                        shell.finish_takeoff();
                    }
                });
                egui::CentralPanel::default().show(context, |ui| {
                    if context
                        .data(|d| d.get_temp::<bool>(egui::Id::new("shell-departure-door")))
                        .unwrap_or(false)
                    {
                        context.request_repaint();
                    } else {
                        crate::media::draw(ui, (ui.available_height() - 20.0).max(100.0));
                    }
                });
            }
            View::Bridge(bridge) => {
                bottom_bar(context, shell, &notice.clone(), |ui, shell| {
                    let label = if shell.progression_pending() {
                        "CONTINUE CONTRACT"
                    } else if shell.deployed() {
                        "TO BRIEFING"
                    } else {
                        "REVIEW DEPARTURE"
                    };
                    if primary_waiting(ui, label, shell.contract_to_choose()) {
                        let e = shell.accept_offer(archive);
                        act(shell, e, effect);
                    }
                    if shell.has_salvage() && primary(ui, "REVIEW SALVAGE") {
                        let e = shell.open_salvage(archive);
                        act(shell, e, effect);
                    }
                    if shell.can_cancel_contract() && glass(ui, "CANCEL CONTRACT") {
                        shell.review_cancellation();
                    }
                    if glass(ui, "SAVE") {
                        shell.open_saves();
                    }
                    if glass(ui, "OPTIONS") {
                        shell.open_options();
                    }
                    if glass(ui, "MAIN MENU") {
                        shell.main_menu();
                    }
                });
                egui::CentralPanel::default().show(context, |ui| {
                    // **Each column scrolls by itself under its heading**
                    // (2026-12-21): a full hangar or a long list ran off the
                    // screen with no way to reach it. Its type is the dense
                    // steps chosen that day: a figure `DATA_DENSE`, a
                    // detail `LIST_SUB_DENSE`, a sentence or a name
                    // `BODY_SMALL`.
                    let muted_in = |ui: &mut Ui, text: &str| {
                        label(ui, &type_ramp::LIST_SUB_DENSE, palette::TEXT_MUTED, text);
                    };
                    let figure = |ui: &mut Ui, text: &str| {
                        label(ui, &type_ramp::DATA_DENSE, palette::TEXT, text);
                    };
                    let sentence = |ui: &mut Ui, text: &str| {
                        label(ui, &type_ramp::BODY_SMALL, palette::TEXT, text);
                    };
                    ui.columns(3, |columns| {
                        scrolled_panel(&mut columns[0], "Company", 0, |ui| {
                            sentence(ui, &bridge.unit_name);
                            muted_in(ui, &format!("Commander {}", bridge.commander));
                            calendar_block_in(
                                ui,
                                &bridge.calendar,
                                &type_ramp::DATA_DENSE,
                                &type_ramp::LIST_SUB_DENSE,
                            );
                            if !bridge.history_from_founding {
                                muted_in(ui, "Earlier career totals are not recorded.");
                            }
                            ui.add_space(8.0);
                            figure(
                                ui,
                                &format!("Contracts completed  {}", bridge.contracts_completed),
                            );
                            figure(
                                ui,
                                &format!("Missions flown       {}", bridge.missions_flown),
                            );
                            figure(
                                ui,
                                &format!(
                                    "Pilots               {} · {} unseated",
                                    bridge.pilots, bridge.pilots_unseated
                                ),
                            );
                            figure(ui, &format!("Support              {}", bridge.support));
                            figure(
                                ui,
                                &format!(
                                    "Mechs                {} · {} damaged",
                                    bridge.mechs.len(),
                                    bridge.mechs_damaged
                                ),
                            );
                            figure(
                                ui,
                                &format!("Storage              {} slots used", bridge.storage_used),
                            );
                            ui.add_space(12.0);
                            section_label(ui, "Career");
                            figure(ui, &format!("Mode      {:?}", bridge.mode));
                            figure(ui, &format!("Ruleset   {:?}", bridge.rules_preset));
                            figure(
                                ui,
                                &format!(
                                    "Contract  {} · {}",
                                    bridge.definition, bridge.campaign_year
                                ),
                            );
                            if !bridge.faction.is_empty() {
                                figure(ui, &format!("Employer  {}", bridge.faction));
                            }
                        });
                        scrolled_panel(&mut columns[1], "The lance", 1, |ui| {
                            for (index, mech) in bridge.mechs.iter().enumerate() {
                                row(ui, false, |ui| {
                                    label(
                                        ui,
                                        &type_ramp::LIST_TITLE,
                                        palette::TEXT_TITLE,
                                        &format!("Bay {} · {}", index + 1, mech.display_name),
                                    );
                                    muted_in(
                                        ui,
                                        &format!(
                                            "{}{} · {} t · {}",
                                            mech.model_beside()
                                                .map_or_else(String::new, |model| format!(
                                                    "{model} · "
                                                )),
                                            mech.designation,
                                            mech.tonnage,
                                            mech.pilot.as_deref().unwrap_or("no pilot")
                                        ),
                                    );
                                    if mech.damaged {
                                        label(
                                            ui,
                                            &type_ramp::STATUS_BADGE,
                                            palette::MONEY_NEG,
                                            &format!(
                                                "DAMAGED · repair {}",
                                                money(mech.repair_cost)
                                            ),
                                        );
                                    } else {
                                        label(
                                            ui,
                                            &type_ramp::STATUS_BADGE,
                                            palette::AMBER,
                                            "READY",
                                        );
                                    }
                                });
                                ui.add_space(4.0);
                            }
                            if bridge.mechs.is_empty() {
                                muted_in(ui, "No Mechs.");
                            }
                        });
                        scrolled_panel(&mut columns[2], "Needs attention", 2, |ui| {
                            for item in &bridge.attention {
                                if row_pick(ui, false, |ui| {
                                    sentence(ui, &item.line);
                                    muted_in(
                                        ui,
                                        &format!("{} → {}", item.detail, item.tab.label()),
                                    );
                                }) {
                                    shell.select_tab(item.tab);
                                }
                                ui.add_space(4.0);
                            }
                            if bridge.attention.is_empty() {
                                muted_in(ui, "Nothing.");
                            }
                            ui.add_space(16.0);
                            section_label(ui, "MercNet · latest");
                            match &bridge.latest {
                                Some(latest) => {
                                    muted_in(
                                        ui,
                                        &format!("{} · {}", latest.campaign_year, latest.faction),
                                    );
                                    sentence(ui, &latest.headline);
                                }
                                None => muted_in(ui, "No dispatches."),
                            }
                        });
                    });
                });
            }
            View::MercNet(news) => {
                bottom_bar(context, shell, &notice.clone(), |ui, shell| {
                    if glass(ui, "MARK ALL READ") {
                        shell.mark_all_read();
                    }
                });
                egui::CentralPanel::default().show(context, |ui| {
                    ui.columns(2, |columns| {
                        panel(&mut columns[0], "Dispatches", |ui| {
                            muted(
                                ui,
                                &format!(
                                    "{} unread · {} total",
                                    news.unread,
                                    news.dispatches.len()
                                ),
                            );
                            egui::ScrollArea::vertical()
                                .id_salt("dispatches")
                                .show(ui, |ui| {
                                    for (index, line) in news.dispatches.iter().enumerate().rev() {
                                        if row_pick(ui, index == news.selected, |ui| {
                                            muted(
                                                ui,
                                                &format!(
                                                    "{} · {}{}",
                                                    line.campaign_year,
                                                    line.faction,
                                                    if line.unread { " · UNREAD" } else { "" }
                                                ),
                                            );
                                            body(ui, &line.headline);
                                        }) {
                                            crate::letter::open(ui.ctx(), index);
                                            shell.select_dispatch(index);
                                        }
                                        ui.add_space(4.0);
                                    }
                                });
                        });
                        reading_pane(&mut columns[1], |ui| {
                            egui::ScrollArea::vertical()
                                .id_salt("dispatch")
                                .show(ui, |ui| {
                                    ui::pad_scroll(ui);
                                    match &news.selected_dispatch {
                                        Some(dispatch) => {
                                            muted(
                                                ui,
                                                &format!(
                                                    "MERCNET DISPATCH · {} · {}",
                                                    dispatch.campaign_year,
                                                    dispatch.definition.to_uppercase()
                                                ),
                                            );
                                            ui.add_space(12.0);
                                            crate::letter::controls(ui);
                                            article_writes_in(ui, &news, |ui| {
                                                if news.news.is_empty() {
                                                    muted(ui, mercs_shell::shell::NO_NEWS);
                                                } else {
                                                    authored(ui, &news.news, Register::Orders);
                                                }
                                                if !news.body.is_empty() {
                                                    ui.add_space(24.0);
                                                    section_label(ui, "The contract");
                                                    ui.add_space(8.0);
                                                    authored(ui, &news.body, Register::Orders);
                                                }
                                            });
                                        }
                                        None => muted(ui, "Nothing on the wire."),
                                    }
                                });
                        });
                    });
                });
            }
            View::Contracts(board) => {
                bottom_bar(context, shell, &notice.clone(), |ui, shell| {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let text = if board.board_open {
                            "ACCEPT · TO BRIEFING"
                        } else if shell.progression_pending() {
                            "CONTINUE CONTRACT"
                        } else {
                            "TO BRIEFING"
                        };
                        let waiting = board.board_open && board.selected.is_none();
                        if !board.mission_pending && primary_waiting(ui, text, waiting) {
                            let produced = shell.accept_offer(archive);
                            act(shell, produced, effect);
                        }
                    });
                });
                egui::CentralPanel::default().show(context, |ui| {
                    ui.columns(2, |columns| {
                        panel(
                            &mut columns[0],
                            if board.board_open {
                                "Offers"
                            } else {
                                "The contract"
                            },
                            |ui| {
                                if board.board_open {
                                    for offer in &board.offers {
                                        let picked = Some(offer.index) == board.selected;
                                        let row = pick_response(ui, picked, |ui| {
                                            label(
                                                ui,
                                                &type_ramp::LIST_TITLE,
                                                palette::TEXT_TITLE,
                                                &format!(
                                                    "{} · {}",
                                                    offer.definition.to_uppercase(),
                                                    offer.faction
                                                ),
                                            );
                                            if let Some(summary) = &offer.summary {
                                                muted(ui, summary);
                                            }
                                            if let Some(reason) = &offer.refusal {
                                                muted(ui, reason);
                                            } else {
                                                muted(ui, &offer_summary(offer));
                                            }
                                        });
                                        // The ring starts here, on the first
                                        // row with none picked, and picks
                                        // nothing by it.
                                        if offer.index == board.selected.unwrap_or(0) {
                                            ui::touch::kit::page_start(ui.ctx(), row.id);
                                        }
                                        if row.clicked() {
                                            shell.select_offer(offer.index);
                                        }
                                        ui.add_space(4.0);
                                    }
                                } else if let Some(detail) = &board.detail {
                                    label(
                                        ui,
                                        &type_ramp::LIST_TITLE,
                                        palette::TEXT_TITLE,
                                        &format!(
                                            "{} · {}",
                                            detail.definition.to_uppercase(),
                                            detail.faction
                                        ),
                                    );
                                    muted(ui, "The story's next contract; the board is closed.");
                                    ui.add_space(8.0);
                                    data(ui, &format!("Year        {}", detail.campaign_year));
                                    data(ui, &format!("Scene       {}", detail.scenario));
                                    for line in term_lines(&detail.terms, 12, "allowed") {
                                        data(ui, &line);
                                    }
                                    if !shell.deployed() {
                                        data(
                                            ui,
                                            &format!(
                                                "For sale    {} Mechs, {} items",
                                                detail.mechs_for_sale, detail.items_for_sale
                                            ),
                                        );
                                        data(ui, &format!("For hire    {}", detail.people_offered));
                                    }
                                    ui.add_space(8.0);
                                    calendar_block(ui, &board.calendar);
                                }
                            },
                        );
                        reading_pane(&mut columns[1], |ui| {
                            egui::ScrollArea::vertical()
                                .id_salt("offer")
                                .show(ui, |ui| {
                                    ui::pad_scroll(ui);
                                    match &board.detail {
                                        Some(detail) => {
                                            if board.board_open {
                                                match detail.terms.generated {
                                                    Some((pay, salvage)) => data(
                                                        ui,
                                                        &format!(
                                                            "{} · {} · pays {} · salvage {}",
                                                            detail.definition.to_uppercase(),
                                                            detail.campaign_year,
                                                            money(pay),
                                                            if salvage {
                                                                "allowed"
                                                            } else {
                                                                "none"
                                                            }
                                                        ),
                                                    ),
                                                    None => {
                                                        data(
                                                            ui,
                                                            &format!(
                                                                "{} · {}",
                                                                detail.definition.to_uppercase(),
                                                                detail.campaign_year
                                                            ),
                                                        );
                                                        for line in
                                                            term_lines(&detail.terms, 16, "allowed")
                                                        {
                                                            data(ui, &line);
                                                        }
                                                    }
                                                }
                                                ui.add_space(8.0);
                                                calendar_block(ui, &board.calendar);
                                                ui.add_space(8.0);
                                            }
                                            authored(ui, &detail.body_blocks, Register::Orders);
                                        }
                                        None => muted(ui, mercs_shell::shell::CHOOSE_A_CONTRACT),
                                    }
                                });
                        });
                    });
                });
            }
            View::Briefing(briefing) => {
                bottom_bar(context, shell, &notice.clone(), |ui, shell| {
                    if glass(ui, "STAND DOWN") {
                        shell.stand_down();
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if briefing.can_launch && primary(ui, "LAUNCH") {
                            // Hosting co-op: the lobby's launch (ADR 0222
                            // §11); else single player's, untouched.
                            let produced = crate::coop_host::with(|h| h.launch(shell, archive));
                            act(shell, produced, effect);
                        }
                        if let Some(refusal) = &briefing.refusal {
                            label(ui, &type_ramp::BODY, palette::MONEY_NEG, refusal);
                        }
                    });
                });
                egui::CentralPanel::default().show(context, |ui| {
                    ui.columns(2, |columns| {
                        reading_pane(&mut columns[0], |ui| {
                            label(
                                ui,
                                &type_ramp::HEADLINE,
                                palette::TEXT_TITLE,
                                &format!(
                                    "{} · {}",
                                    briefing.detail.definition.to_uppercase(),
                                    briefing.detail.faction
                                ),
                            );
                            muted(
                                ui,
                                &format!(
                                    "Scene {} · {}",
                                    briefing.detail.scenario, briefing.detail.campaign_year
                                ),
                            );
                            ui.add_space(12.0);
                            // The original's one page toggle (`0x1005A59A`
                            // case 1), as two tabs; the orders show first.
                            let journal_open = briefing.journal_open;
                            ui.horizontal(|ui| {
                                if page_tab(ui, "ORDERS", !journal_open) {
                                    shell.briefing_page(false);
                                }
                                if briefing.journal.is_some()
                                    && page_tab(ui, "JOURNAL", journal_open)
                                {
                                    shell.briefing_page(true);
                                }
                            });
                            ui.add_space(16.0);
                            egui::ScrollArea::vertical()
                                .id_salt(("briefing", journal_open))
                                .max_height(ui.available_height().max(200.0))
                                .show(ui, |ui| {
                                    ui::pad_scroll(ui);
                                    briefing_writes_in(ui, &briefing, |ui| {
                                        match (&briefing.journal, journal_open) {
                                            (Some(journal), true) => {
                                                authored(ui, journal, Register::Journal)
                                            }
                                            _ => authored(
                                                ui,
                                                &briefing.orders_page,
                                                Register::Orders,
                                            ),
                                        }
                                    });
                                });
                        });
                        panel(&mut columns[1], "Briefing transmission", |ui| {
                            // The original plays its briefing in a window on
                            // this screen (`0x1005A59A` case 3), not over it.
                            crate::media::draw(ui, 360.0);
                            section_label(ui, "Deploying lance");
                            for line in &briefing.lance {
                                row(ui, false, |ui| {
                                    label(
                                        ui,
                                        &type_ramp::LIST_TITLE,
                                        palette::TEXT_TITLE,
                                        &format!(
                                            "{} · {}{}",
                                            line.slot + 1,
                                            line.pilot,
                                            if line.is_player { " (you)" } else { "" }
                                        ),
                                    );
                                    muted(
                                        ui,
                                        &format!(
                                            "{}{} · {} t",
                                            line.mech.as_deref().unwrap_or("no Mech"),
                                            line.model
                                                .as_deref()
                                                .map_or_else(String::new, |model| format!(
                                                    " · {model}"
                                                )),
                                            line.tonnage
                                        ),
                                    );
                                });
                                ui.add_space(4.0);
                            }
                            for words in briefing.lance_limit.iter().chain(&briefing.aerotech) {
                                muted(ui, words);
                            }
                            for words in &briefing.damaged {
                                label(ui, &type_ramp::BODY_SMALL, palette::MONEY_NEG, words);
                            }
                            ui.add_space(12.0);
                            for line in term_lines(&briefing.detail.terms, 9, "allowed on success")
                            {
                                data(ui, &line);
                            }
                        });
                    });
                });
            }
            View::Salvage(view) => {
                salvage_screen::draw(context, shell, archive, view, notice, effect)
            }
            View::Personnel(roster) => {
                roster_screen::draw(context, shell, roster, notice, effect);
            }
            View::Hangar(hangar) => {
                if hangar.focus == BayList::Owned && crate::shell_roster::overview(context) {
                    crate::shell_roster::draw_overview(context, shell, archive);
                    return;
                }
                // **One commit at a time, and it lives in the bar.** `can_buy`
                // wants a FOR SALE row and `can_sell` an OWNED one, so the two
                // are never offered together and the sheet's "at most one
                // primary per screen" holds. The bar is also where they have
                // to be: a button on a picking row is unreachable, which is
                // what `row_tests` pins and what [`bay_row`] says.
                bottom_bar(context, shell, &notice.clone(), |ui, shell| {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        // Right-most: a way into the selected owned Mech's
                        // lab, beside and never instead of the one commit.
                        if let Some(entry) = hangar
                            .selected
                            .as_ref()
                            .filter(|entry| entry.list == BayList::Owned)
                            && glass(ui, "VIEW IN MECHLAB")
                        {
                            let produced = shell.view_in_mechlab(entry.index);
                            act(shell, produced, effect);
                        }
                        // Neither call belongs in a `match` guard, whatever
                        // clippy's `collapsible_match` prefers: drawing a
                        // button is a side effect, and a guard that answered
                        // "not clicked" would fall through and draw the other
                        // button as well.
                        if let Some(entry) =
                            hangar.selected.as_ref().filter(|_| hangar.market_available)
                        {
                            match entry.list {
                                // Greyed out, not pre-tested: `can_buy` says
                                // what to disable, and the answer that counts
                                // still comes back from the engine as a notice.
                                BayList::ForSale => {
                                    if primary_enabled(
                                        ui,
                                        &format!("BUY · {}", money(entry.price)),
                                        hangar.can_buy,
                                    ) {
                                        let produced = shell.buy_mech(entry.index);
                                        act(shell, produced, effect);
                                    }
                                }
                                // A sale is named by identity, not by index:
                                // the hangar's order is not the bay's.
                                BayList::Owned => {
                                    if let Some(identity) = entry.mech.identity
                                        && glass_enabled(
                                            ui,
                                            &format!("SELL · {}", money(entry.price)),
                                            hangar.can_sell,
                                        )
                                    {
                                        let produced = shell.sell_mech(identity);
                                        act(shell, produced, effect);
                                    }
                                }
                            }
                        }
                    });
                });
                egui::CentralPanel::default().show(context, |ui| {
                    // The sheet's Hangar (`docs/design/tokens.md`, *Screens*):
                    // the list is 600 wide at 32,96, and the header, the
                    // renderer's column and the stats run 664 to 1888.
                    const LIST_WIDTH: f32 = 600.0;
                    /// The narrowest the stats column may be squeezed to before
                    /// the renderer's column gives up its width: enough for the
                    /// section table's mono line and the readout's 300 box.
                    const STATS_MIN: f32 = 520.0;
                    let height = ui.available_height();
                    ui.horizontal_top(|ui| {
                        ui.allocate_ui_with_layout(
                            egui::vec2(LIST_WIDTH, height),
                            Layout::top_down(Align::Min),
                            |ui| {
                                panel(ui, "Mech bay", |ui| {
                                    crate::shell_roster::controls(ui, shell, archive);
                                    // The sheet's list panel runs the full
                                    // 96..976, whatever is in it.
                                    ui.set_min_height(ui.available_height());
                                    ui.horizontal(|ui| {
                                        let width = (ui.available_width()
                                            - ui.spacing().item_spacing.x)
                                            / 2.0;
                                        for (list, title) in [
                                            (BayList::Owned, "OWNED"),
                                            (BayList::ForSale, "FOR SALE"),
                                        ] {
                                            if list == BayList::ForSale && !hangar.market_available
                                            {
                                                continue;
                                            }
                                            let selected = hangar.focus == list;
                                            let response = ui.add_sized(
                                                [width, 44.0],
                                                egui::Button::new(
                                                    RichText::new(title)
                                                        .font(ui::font_id(&type_ramp::TAB))
                                                        .color(colour(if selected {
                                                            palette::ON_AMBER
                                                        } else {
                                                            palette::TEXT
                                                        })),
                                                )
                                                .fill(colour(if selected {
                                                    palette::AMBER
                                                } else {
                                                    palette::BAR_GLASS
                                                }))
                                                .stroke(egui::Stroke::new(
                                                    1.0,
                                                    colour(palette::STROKE_CONTROL),
                                                )),
                                            );
                                            #[cfg(test)]
                                            ui.ctx().data_mut(|d| {
                                                d.insert_temp(
                                                    egui::Id::new(("bay-list-tab", title)),
                                                    response.rect,
                                                )
                                            });
                                            if response.clicked() {
                                                shell.select_bay(list);
                                            }
                                        }
                                    });
                                    ui.add_space(12.0);
                                    match hangar.focus {
                                        BayList::Owned => {
                                            muted(
                                                ui,
                                                &format!(
                                                    "{} of {} bays occupied",
                                                    hangar.hangar_used, hangar.hangar_capacity
                                                ),
                                            );
                                        }
                                        BayList::ForSale => {
                                            label(
                                                ui,
                                                &type_ramp::FOOTNOTE,
                                                palette::TEXT_MUTED,
                                                hangar.market_note,
                                            );
                                        }
                                    }
                                    ui.add_space(8.0);
                                    let (entries, selected, scroll_id, empty) = match hangar.focus {
                                        BayList::Owned => (
                                            &hangar.owned,
                                            hangar.selected_owned,
                                            "owned",
                                            "The company owns no Mechs.",
                                        ),
                                        BayList::ForSale => (
                                            &hangar.for_sale,
                                            hangar.selected_for_sale,
                                            "for-sale",
                                            "This contract offers no Mechs.",
                                        ),
                                    };
                                    egui::ScrollArea::vertical()
                                        .id_salt(scroll_id)
                                        .max_height(ui.available_height())
                                        .show(ui, |ui| {
                                            if entries.is_empty() {
                                                muted(ui, empty);
                                            }
                                            for entry in entries {
                                                if bay_row(
                                                    ui,
                                                    entry,
                                                    Some(entry.index) == selected,
                                                    hangar.market_available,
                                                ) {
                                                    match entry.list {
                                                        BayList::Owned => {
                                                            shell.select_mech(entry.index);
                                                        }
                                                        BayList::ForSale => {
                                                            shell.select_for_sale(entry.index);
                                                        }
                                                    }
                                                }
                                                ui.add_space(4.0);
                                            }
                                        });
                                });
                            },
                        );
                        ui.add_space(theme::frame::GUTTER);
                        ui.allocate_ui_with_layout(
                            egui::vec2(ui.available_width(), height),
                            Layout::top_down(Align::Min),
                            |ui| {
                                let heading = hangar.selected.as_ref().map_or_else(
                                    || "The bay".to_owned(),
                                    |entry| entry.mech.display_name.clone(),
                                );
                                panel(ui, &heading, |ui| {
                                    ui.set_min_width(ui.available_width());
                                    match hangar.selected.as_ref() {
                                        Some(entry) => muted(
                                            ui,
                                            &format!(
                                                "{}{} · {}",
                                                entry
                                                    .mech
                                                    .model_beside()
                                                    .map_or_else(String::new, |model| format!(
                                                        "{model} · "
                                                    )),
                                                entry.mech.designation,
                                                match entry.list {
                                                    BayList::ForSale => "on the market",
                                                    BayList::Owned => "in the hangar",
                                                }
                                            ),
                                        ),
                                        None => muted(ui, "Nothing is selected."),
                                    }
                                    // RENAME (ADR 0290): an owned Mech's name,
                                    // typed here and kept with the Mech.
                                    if let Some(entry) = hangar
                                        .selected
                                        .as_ref()
                                        .filter(|entry| entry.list == BayList::Owned)
                                        && let Some(identity) = entry.mech.identity
                                    {
                                        ui.add_space(8.0);
                                        rename_mech(ui, shell, identity, &entry.mech);
                                    }
                                });
                                ui.add_space(theme::frame::GUTTER);
                                let rest = ui.available_height();
                                ui.horizontal_top(|ui| {
                                    let column = ui.available_width();
                                    let side = theme::viewport::HANGAR_MIN
                                        .min((column - STATS_MIN - theme::frame::GUTTER).max(0.0));
                                    if side > 0.0 {
                                        bay_detail::preview(
                                            ui,
                                            archive,
                                            hangar.selected.as_ref(),
                                            egui::vec2(side, rest),
                                        );
                                        ui.add_space(theme::frame::GUTTER);
                                    }
                                    // The stats column is laid out top down of
                                    // its own accord: a `Frame` inherits its
                                    // parent's layout, and this parent is a
                                    // horizontal row.
                                    ui.allocate_ui_with_layout(
                                        egui::vec2(ui.available_width(), rest),
                                        Layout::top_down(Align::Min),
                                        |ui| {
                                            panel(ui, "Chassis overview", |ui| {
                                                ui.set_min_width(ui.available_width());
                                                ui.set_min_height(ui.available_height());
                                                egui::ScrollArea::vertical()
                                                    .id_salt("bay-stats")
                                                    .max_height(
                                                        (ui.available_height() - 116.0).max(120.0),
                                                    )
                                                    .show(ui, |ui| {
                                                        ui::pad_scroll(ui);
                                                        if let Some(entry) =
                                                            hangar.selected.as_ref()
                                                        {
                                                            bay_detail::stats(ui, entry);
                                                        }
                                                    });
                                                ui.add_space(8.0);
                                                let middle = match hangar
                                                    .selected
                                                    .as_ref()
                                                    .map(|entry| entry.list)
                                                {
                                                    Some(BayList::Owned) => "CREDIT",
                                                    _ => "PRICE",
                                                };
                                                if hangar.market_available {
                                                    bay_detail::cash_summary(
                                                        ui,
                                                        middle,
                                                        hangar.balance,
                                                        hangar.price,
                                                        hangar.balance_after,
                                                    );
                                                }
                                                if let Some(why) = hangar.buy_refusal {
                                                    label(
                                                        ui,
                                                        &type_ramp::BODY_SMALL,
                                                        palette::MONEY_NEG,
                                                        why,
                                                    );
                                                }
                                            });
                                        },
                                    );
                                });
                            },
                        );
                    });
                });
            }
            View::Store(view) => store_screen::draw(context, shell, &view, notice),
            View::Repair(view) => repair_screen::draw(context, shell, archive, &view, notice),
            View::Coop => coop_page::draw(context, shell, archive, notice),
            View::Debrief(debrief) => {
                bottom_bar(context, shell, &notice.clone(), |ui, shell| {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if primary(ui, "CONTINUE") {
                            let produced = shell.continue_from_debrief(archive);
                            act(shell, produced, effect);
                        }
                    });
                });
                coop_page::debrief_panel(context);
                egui::CentralPanel::default().show(context, |ui| {
                    let Some(record) = &debrief.record else {
                        muted(ui, "No debrief.");
                        return;
                    };
                    ui.columns(2, |columns| {
                        egui::Frame::new()
                            .fill(colour(palette::PANEL_READ))
                            .stroke(egui::Stroke::new(1.0, colour(palette::STROKE_GLASS)))
                            .inner_margin(egui::Margin::symmetric(56, 40))
                            .show(&mut columns[0], |ui| {
                                label(
                                    ui,
                                    &type_ramp::HEADLINE,
                                    palette::TEXT_TITLE,
                                    &format!(
                                        "{} · {}",
                                        record.definition.to_uppercase(),
                                        if record.success { "SUCCESS" } else { "FAILURE" }
                                    ),
                                );
                                muted(
                                    ui,
                                    &format!(
                                        "Scene {} · outcome {:?}",
                                        record.scenario, record.class
                                    ),
                                );
                                ui.add_space(16.0);
                                // **The outcome's own text**, the scene's
                                // DBFS or DBFF, with the objectives table
                                // where it says `\q` (wave 5's B16).
                                debrief_text(
                                    ui,
                                    shell,
                                    record,
                                    debrief.text.as_ref(),
                                    debrief.news_open,
                                    &debrief.awards,
                                );
                            });
                        let moment = debrief_count(&columns[1], record);
                        panel(&mut columns[1], "Settlement", |ui| {
                            debrief_settlement(ui, record, moment);
                        });
                    });
                });
            }
            View::Ending(ending) => {
                egui::CentralPanel::default().show(context, |ui| {
                    ui.add_space(96.0);
                    ui.vertical_centered(|ui| {
                        ui.set_max_width(720.0);
                        label(
                            ui,
                            &type_ramp::HEADLINE,
                            palette::TEXT_TITLE,
                            &format!("THE {} STAND DOWN", ending.unit_name.to_uppercase()),
                        );
                        ui.add_space(16.0);
                        data(
                            ui,
                            &format!("Contracts completed  {}", ending.contracts_completed),
                        );
                        data(
                            ui,
                            &format!("Missions flown       {}", ending.missions_flown),
                        );
                        if !ending.history_from_founding {
                            muted(ui, "Earlier career totals are not recorded.");
                        }
                        data(
                            ui,
                            &format!("Balance              {}", money(ending.balance)),
                        );
                        data(
                            ui,
                            &format!("Net worth            {}", money(ending.net_worth)),
                        );
                        ui.add_space(16.0);
                        reading(ui, &ending_verdict(&ending));
                        crate::media::draw(ui, 280.0);
                        ui.add_space(32.0);
                        if primary(ui, "MAIN MENU") {
                            shell.ending_to_title();
                        }
                    });
                });
            }
            // Opened from the Bridge: the menu's own pages in the career's
            // frame, under the tabs and over the bottom bar.
            // The page's tabs, Controls among them (the owner's overhaul,
            // 2026-09-26); BACK leaves the page from any of them.
            View::Options(options) => {
                let controls_open = crate::controls_page::with(|page| page.open);
                bottom_bar(context, shell, &notice.clone(), |ui, shell| {
                    if glass(ui, "BACK") && !menu_pages::close_detail() {
                        crate::controls_page::with(crate::controls_page::Page::close);
                        menu_pages::reset_tab();
                        shell.back();
                    }
                });
                if controls_open {
                    egui::CentralPanel::default().show(context, |ui| {
                        menu_pages::tabs(ui);
                        controls_page(ui);
                    });
                } else {
                    egui::CentralPanel::default().show(context, |ui| {
                        career_page(ui, |ui| {
                            menu_pages::options(ui, shell, &options, Part::Body, &None);
                        });
                    });
                }
            }
            View::SaveLoad(slots) => {
                bottom_bar(context, shell, &notice.clone(), |ui, shell| {
                    if glass(ui, "BACK") {
                        shell.back();
                    }
                });
                egui::CentralPanel::default().show(context, |ui| {
                    career_page_fitted(ui, |ui| {
                        menu_pages::saves_page(ui, shell, &slots, effect);
                    });
                });
            }
            View::Mission => {
                egui::CentralPanel::default().show(context, |ui| {
                    muted(ui, "Launching…");
                });
            }
        }
        if let Some(fresh) = shell.take_notice() {
            *notice = Some(fresh);
        } else if shell.screen != screen_before {
            *notice = None;
        }
        crate::shell_roster::publish(context, shell, archive);
    }

    /// **A page of board 2 on the touch frame** (`shell_touch`), its press
    /// applied with the desktop page's own `Shell` call. Answers whether the
    /// view was one of them; the rest draw as before.
    #[allow(clippy::too_many_arguments)]
    fn touch_page(
        context: &egui::Context,
        shell: &mut Shell,
        archive: &Archive,
        view: &View,
        bar: &mercs_shell::shell::TopBar,
        notice: &mut Option<String>,
        effect: &mut Option<Effect>,
    ) -> bool {
        use shell_touch::{Act, MovieSkip};
        let shown = notice.clone();
        let balance = bar.shows_balance.then_some(bar.balance);
        let act = match view {
            View::MercNet(news) => shell_touch::mercnet(context, news, &shown),
            View::Contracts(board) => shell_touch::contracts(
                context,
                board,
                shell.progression_pending(),
                shell.deployed(),
                &shown,
            ),
            View::Briefing(briefing) => shell_touch::briefing(context, briefing, balance, &shown),
            View::Departure(departure) => {
                let commander = shell
                    .career
                    .as_ref()
                    .is_some_and(|c| c.mode == mercs_campaign::career::Mode::MercenaryCommander);
                shell_touch::departure(context, departure, commander, balance, &shown)
            }
            View::Debrief(debrief) => shell_touch::debrief(context, debrief, balance, &shown),
            View::Salvage(view) => shell_touch::salvage(context, view, balance, &shown),
            View::CancelContract => shell_touch::cancel_contract(context, &shown),
            View::StoryComplete => shell_touch::story_complete(context, &shown),
            View::Takeoff => shell_touch::movie(context, MovieSkip::Bridge, &[]),
            View::Cinematic(movie) => {
                let mut words = Vec::new();
                if let Some(movie) = movie {
                    words.push((movie.title().to_owned(), palette::TEXT_TITLE, 22.0));
                    if *movie == mercs_shell::shell::Cinematic::Insolvency {
                        words.push((
                            "Your unit cannot meet its running costs and has disbanded.".to_owned(),
                            palette::AMBER,
                            16.0,
                        ));
                    } else if *movie == mercs_shell::shell::Cinematic::ReplacementPoverty {
                        words.push((
                            "Your company cannot afford a replacement Mech and has disbanded."
                                .to_owned(),
                            palette::AMBER,
                            16.0,
                        ));
                    }
                }
                shell_touch::movie(context, MovieSkip::Movie, &words)
            }
            View::Ending(ending) => {
                let mut words = vec![(
                    format!("THE {} STAND DOWN", ending.unit_name.to_uppercase()),
                    palette::TEXT_TITLE,
                    22.0,
                )];
                for line in [
                    format!("Contracts completed  {}", ending.contracts_completed),
                    format!("Missions flown       {}", ending.missions_flown),
                    format!("Balance              {}", money(ending.balance)),
                    format!("Net worth            {}", money(ending.net_worth)),
                ] {
                    words.push((line, palette::TEXT, 14.0));
                }
                if !ending.history_from_founding {
                    words.push((
                        "Earlier career totals are not recorded.".to_owned(),
                        palette::TEXT_MUTED,
                        14.0,
                    ));
                }
                words.push((ending_verdict(ending), palette::AMBER, 16.0));
                shell_touch::movie(context, MovieSkip::MainMenu, &words)
            }
            // Board 4: Options on the whole frame, from the title or the
            // Starport; its rows drive the shell as the desktop's do.
            View::Options(options) => {
                shell_touch::options(context, shell, options).then_some(Act::OptionsBack)
            }
            // Board 3's Hangar; the room's bay overview keeps the desktop's.
            View::Hangar(hangar)
                if !(hangar.focus == BayList::Owned && crate::shell_roster::overview(context)) =>
            {
                let closed = shell.service_refusal(mercs_campaign::deployment::Service::MechMarket);
                shell_touch::hangar(context, hangar, Some(archive), closed, &shown)
            }
            View::Store(store) => {
                let closed =
                    shell.service_refusal(mercs_campaign::deployment::Service::EquipmentMarket);
                let act = shell_touch::store(context, store, closed, &shown);
                store_screen::quantity_window(context, shell, store);
                act
            }
            // Board 3's MechLab, its steps; a co-op player's lab too.
            View::MechLab(lab) => {
                let coop = shell.coop_lab_state().map(|lab| lab.allowance_left);
                // A working copy's lab says whose slot it is at its head.
                let design = shell.design_lab_state().map_or_else(String::new, |lab| {
                    format!(
                        "Working copy for {} \u{00b7} the stock {} is kept",
                        lab.slot, lab.base
                    )
                });
                // PAINT where the desktop draws it, in a working copy alone
                // (ADR 0287): a career's touch lab has no paint of its own.
                let paint = shell
                    .design_lab_state()
                    .and_then(|_| mechlab_screen::touch_paint(shell, archive));
                context.data_mut(|d| {
                    d.insert_temp(egui::Id::new(shell_touch::DESIGN_LAB), design);
                    d.insert_temp(egui::Id::new(mechlab_screen::TOUCH_PAINT), paint);
                });
                shell_touch::mechlab(context, lab, Some(archive), coop, &shown)
            }
            // Board 3's Repair.
            View::Repair(view) => shell_touch::repair(context, view, &shown),
            // Board 3's Personnel.
            View::Personnel(roster) => {
                shell_touch::personnel(context, roster, shell.records(), &shown)
            }
            // Board 3's co-op hosting, over the client's co-op host.
            View::Coop => {
                let (page, state) = crate::coop_host::with(|h| {
                    let state = shell_touch::CoopHostState {
                        assigning: h.assigning,
                        draft: h.draft.clone(),
                        error: h.error.clone(),
                        listing: h.listing_line(),
                        password: h.password.clone(),
                        list_online: h.list_online,
                        hide_locked: h.hide_locked,
                        lobby: h.lobby().is_some(),
                        picker: h.picker(),
                        join_at: h.join_at().iter().map(ToString::to_string).collect(),
                    };
                    (h.page(shell), state)
                });
                shell_touch::coop(context, page.as_ref(), &state, &shown)
            }
            _ => return false,
        };
        if let Some(local) = act
            && shell_touch::lab_local(context, local)
        {
            return true;
        }
        let store = match view {
            View::Store(store) => Some(store),
            _ => None,
        };
        let roster = match view {
            View::Personnel(roster) => Some(roster),
            _ => None,
        };
        let crew = roster.is_some_and(|r| r.family == mercs_shell::shell::PersonnelFamily::Crew);
        // The profile's person on YOURS, by identity (the desktop's `p`).
        let person = roster
            .and_then(|r| shell_touch::personnel_person(r, false))
            .and_then(|p| p.identity);
        let produced = match act {
            None => Effect::None,
            Some(Act::SelectDispatch(index)) => {
                shell.select_dispatch(index);
                Effect::None
            }
            Some(Act::MarkAllRead) => {
                shell.mark_all_read();
                Effect::None
            }
            Some(Act::SelectOffer(index)) => {
                shell.select_offer(index);
                Effect::None
            }
            Some(Act::Accept) => shell.accept_offer(archive),
            Some(Act::BriefingPage(journal)) => {
                shell.briefing_page(journal);
                Effect::None
            }
            Some(Act::StandDown) => {
                shell.stand_down();
                Effect::None
            }
            // Hosting co-op: the lobby's launch (ADR 0222 §11); else single
            // player's, as the desktop's LAUNCH.
            Some(Act::Launch) => crate::coop_host::with(|h| h.launch(shell, archive)),
            Some(Act::Depart) => shell.depart(archive),
            Some(Act::DebriefPage(news)) => {
                shell.debrief_page(news);
                Effect::None
            }
            Some(Act::ContinueDebrief) => shell.continue_from_debrief(archive),
            Some(Act::KeepContract) => {
                shell.back();
                Effect::None
            }
            Some(Act::CancelContract) => shell.cancel_contract(archive),
            Some(Act::FinishStory(go_on)) => shell.finish_story(go_on, archive),
            Some(Act::FinishTakeoff) => {
                shell.finish_takeoff();
                Effect::None
            }
            Some(Act::EndingToTitle) => {
                shell.ending_to_title();
                Effect::None
            }
            Some(Act::SalvageFilter(category)) => {
                shell.salvage_filter(category);
                Effect::None
            }
            Some(Act::SalvagePick(candidate, code)) => {
                shell.select_salvage_part(candidate, code);
                Effect::None
            }
            Some(Act::SalvageTake(candidate, code)) => {
                shell.take_salvage(candidate, code);
                Effect::None
            }
            Some(Act::SalvageTakeAll) => {
                shell.take_all_salvage();
                Effect::None
            }
            Some(Act::SalvageStore(index)) => {
                shell.select_salvage(index);
                shell.store_salvage();
                Effect::None
            }
            Some(Act::SalvageLeaveMech(index)) => {
                shell.leave_salvage_mech(index);
                Effect::None
            }
            // The ask's own answer: `shell_touch::salvage` closes it.
            Some(Act::SalvageKeepMech) => Effect::None,
            Some(Act::SalvageLeaveItem(index)) => {
                shell.leave_salvage_item(index);
                Effect::None
            }
            Some(Act::SalvageTakeBack(index)) => {
                shell.return_salvage_item(index);
                Effect::None
            }
            Some(Act::SalvageBack) => {
                shell.cancel_salvage();
                Effect::None
            }
            Some(Act::SalvageReset) => {
                shell.open_salvage(archive);
                Effect::None
            }
            Some(Act::SalvageAccept) => shell.accept_salvage(),
            Some(Act::SalvageReview) => shell.review_salvage(),
            Some(Act::SalvageLeaveRemaining) => shell.confirm_leaving_salvage(),
            Some(Act::OptionsBack) if menu_pages::close_detail() => Effect::None,
            Some(Act::OptionsBack) => {
                crate::controls_page::with(crate::controls_page::Page::close);
                menu_pages::reset_tab();
                shell.back();
                Effect::None
            }
            // The Hangar's presses, as the desktop page makes them (it
            // discards the selections' effects too).
            Some(Act::HangarList(list)) => {
                shell.select_bay(list);
                Effect::None
            }
            Some(Act::HangarPick(list, index)) => {
                match list {
                    BayList::Owned => shell.select_mech(index),
                    BayList::ForSale => shell.select_for_sale(index),
                };
                Effect::None
            }
            Some(Act::ViewInMechLab(index)) => shell.view_in_mechlab(index),
            Some(Act::BuyMech(index)) => shell.buy_mech(index),
            Some(Act::SellMech(identity)) => shell.sell_mech(identity),
            // RENAME's commit (ADR 0290): the editor closes once the shell
            // holds the name typed; a refusal keeps it open, the words kept,
            // under the shell's notice.
            Some(Act::RenameMech(identity)) => {
                let words = context
                    .data(|d| d.get_temp::<String>(egui::Id::new(shell_touch::MECH_NAME_WORDS)))
                    .unwrap_or_default();
                let produced = shell.rename_mech(identity, &words);
                let wanted = words.trim();
                if shell.mech_given_name(identity).unwrap_or("") == wanted {
                    context.data_mut(|d| {
                        d.remove::<mercs_campaign::career::Identity>(egui::Id::new(
                            shell_touch::RENAMING,
                        ));
                        d.remove::<String>(egui::Id::new(shell_touch::MECH_NAME_WORDS));
                    });
                }
                produced
            }
            // The Store's, as the desktop page makes them.
            Some(Act::StockFilter(filter)) => {
                if let Some(store) = store {
                    shell.filter_stock(store.query.clone(), filter);
                }
                Effect::None
            }
            Some(Act::StockSearch) => {
                let query = context
                    .data_mut(|d| d.remove_temp::<String>(egui::Id::new(shell_touch::STORE_QUERY)));
                if let (Some(store), Some(query)) = (store, query) {
                    shell.filter_stock(query, store.filter);
                }
                Effect::None
            }
            Some(Act::StockPick(offered, position)) => {
                let line = store.and_then(|store| {
                    if offered {
                        store.offered.get(position)
                    } else {
                        store.owned.get(position)
                    }
                });
                if let Some(line) = line {
                    shell.select_stock(offered, line.key.clone());
                }
                Effect::None
            }
            Some(Act::StockTransact(action)) => {
                let quote =
                    store.and_then(|store| store.quotes.iter().find(|q| q.action == action));
                // The desktop's discards what the transaction answers.
                if let Some(quote) = quote {
                    shell.transact_stock(action, &quote.key);
                }
                Effect::None
            }
            Some(Act::StockTransactMany(action)) => {
                let quote =
                    store.and_then(|store| store.quotes.iter().find(|q| q.action == action));
                if let Some(quote) = quote {
                    shell.transact_stock_up_to(action, &quote.key, mercs_shell::shell::STOCK_MANY);
                }
                Effect::None
            }
            Some(Act::OpenMechLab) => {
                shell.select_tab(mercs_shell::Tab::MechLab);
                Effect::None
            }
            // The MechLab's, as the desktop page makes them.
            Some(Act::LabChoose(index)) => {
                context.data_mut(|d| d.insert_temp(egui::Id::new(shell_touch::LAB_STEP), 0usize));
                shell.choose_lab_mech(index)
            }
            Some(Act::LabSection(section)) => shell.select_lab_section(section),
            Some(Act::LabPlace(item, section)) => {
                mechlab_screen::ring_kept(context);
                shell.lab_place(item, section)
            }
            Some(Act::LabRemove(section, slot)) => {
                mechlab_screen::ring_kept(context);
                mechlab_screen::remove_part(shell, section, slot)
            }
            Some(Act::LabTakeOff(section, slot)) => {
                let view = shell.mechlab_view(archive);
                view.sections
                    .get(section)
                    .and_then(|s| s.criticals.get(slot))
                    .map_or(Effect::None, |part| {
                        mechlab_screen::take_off(shell, section, part)
                    })
            }
            Some(Act::LabArmour(section, rear, by)) => shell.lab_armour(
                section,
                if rear {
                    mercs_campaign::lab::ArmourSide::Rear
                } else {
                    mercs_campaign::lab::ArmourSide::Front
                },
                by,
            ),
            Some(Act::LabMovement(movement)) => shell.lab_movement(movement),
            Some(Act::LabEngine(alternate)) => shell.lab_engine_type(alternate),
            Some(Act::LabHeatSinks(double)) => shell.lab_heat_sinks(double),
            Some(Act::LabFerroFibrous(on)) => shell.lab_ferro_fibrous(on),
            Some(Act::LabEndoSteel(on)) => shell.lab_endo_steel(on),
            Some(Act::LabAllowance(by)) => shell.lab_armour_allowance(by),
            Some(Act::LabFillArmour) => shell.lab_fill_armour(),
            Some(Act::LabPaint(row, by)) => mechlab_screen::step_paint(shell, archive, row, by),
            Some(Act::LabAssignRefit(section)) => shell.lab_assign_refit(section),
            Some(Act::LabWeaponGroup(weapon, group)) => shell.lab_weapon_group(weapon, group),
            Some(Act::LabWeaponGroups(weapon, set)) => shell.lab_weapon_groups(weapon, set),
            Some(Act::LabGroupFire(group, group_fire)) => shell.lab_group_fire(group, group_fire),
            Some(Act::LabBuyKit(index)) => shell.buy_lab_refit(index),
            Some(Act::LabOwnedMechs) => shell.return_to_lab_list(),
            Some(Act::LabDiscard) => shell.discard_mechlab(),
            Some(Act::LabAccept) => shell.accept_mechlab(),
            Some(Act::LabLeaveCoop) => {
                shell.leave_coop_lab();
                Effect::None
            }
            Some(Act::LabDesign(ask)) => {
                shell.ask_design_lab(ask);
                Effect::None
            }
            // The page's own, applied above.
            Some(Act::LabStep(_) | Act::LabCosts(_) | Act::LabKeepEditing) => Effect::None,
            // Repair's, as the desktop page makes them (it discards what
            // each answers).
            Some(Act::RepairPick(index)) => {
                shell.select_mech(index);
                Effect::None
            }
            Some(Act::RepairPress(scope)) => {
                shell.repair_scope(scope, archive);
                Effect::None
            }
            Some(Act::RepairQueue(section, queued)) => {
                shell.queue_repair_section(section, queued);
                Effect::None
            }
            Some(Act::RepairClear) => {
                shell.abandon_repairs();
                Effect::None
            }
            Some(Act::RepairCommit) => {
                shell.commit_repairs(archive);
                Effect::None
            }
            // Personnel's, as the desktop page makes them.
            Some(Act::PersonnelFamily(family)) => {
                shell.personnel_family(family);
                Effect::None
            }
            Some(Act::PersonnelSearch) => {
                let query = context.data_mut(|d| {
                    d.remove_temp::<String>(egui::Id::new(shell_touch::PERSONNEL_QUERY))
                });
                if let Some(query) = query {
                    shell.search_personnel(query);
                }
                Effect::None
            }
            Some(Act::PersonPick(offered, index)) => {
                if offered {
                    shell.select_offered_person(index);
                } else if crew {
                    shell.select_person(index);
                } else {
                    shell.select_support(index);
                }
                Effect::None
            }
            Some(Act::PersonSeat(index)) => {
                let mech = roster.and_then(|r| r.mechs.get(index)).and_then(|m| m.0);
                match person.zip(mech) {
                    Some((person, mech)) => {
                        shell.select_mech(index);
                        shell.assign(person, mech)
                    }
                    None => Effect::None,
                }
            }
            Some(Act::PersonUnseat) => {
                if let Some(person) = person {
                    shell.unassign(person);
                }
                Effect::None
            }
            Some(Act::PersonToggleSupport) => {
                if let Some(person) = person {
                    shell.toggle_support(person);
                }
                Effect::None
            }
            Some(Act::PersonRelease) => match person {
                Some(person) if crew => shell.release_crew(person),
                Some(person) => shell.release_support(person),
                None => Effect::None,
            },
            // The ask's own answer: `shell_touch::personnel` closes it.
            Some(Act::PersonKeep) => Effect::None,
            Some(Act::PersonHire) => match roster {
                Some(r) => match r.selected_offered {
                    Some(at) if crew => shell.hire_crew(at),
                    Some(at) => shell.hire_support(at),
                    None => Effect::None,
                },
                None => Effect::None,
            },
            Some(Act::ViewOnOwnedMech) => {
                shell.select_tab(mercs_shell::Tab::Hangar);
                shell.select_mech(shell.selection.mech);
                Effect::None
            }
            Some(Act::CrestRemove) => {
                shell.set_crest(None);
                Effect::None
            }
            // Co-op hosting's, as the desktop page makes them.
            Some(Act::CoopHost) => {
                crate::coop_host::with(|h| {
                    if let Err(why) = h.start(shell, archive.bytes()) {
                        h.error = Some(why);
                    }
                });
                Effect::None
            }
            Some(Act::CoopPassword) => {
                let words = context.data_mut(|d| {
                    d.remove_temp::<String>(egui::Id::new(shell_touch::COOP_PASSWORD))
                });
                if let Some(words) = words {
                    crate::coop_host::with(|h| h.password = words);
                }
                Effect::None
            }
            Some(Act::CoopListOnline) => {
                crate::coop_host::with(|h| h.list_online = !h.list_online);
                Effect::None
            }
            Some(Act::CoopHideLocked) => {
                crate::coop_host::with(|h| h.hide_locked = !h.hide_locked);
                Effect::None
            }
            Some(Act::CoopListen) => {
                crate::coop_host::with(crate::coop_host::Host::pick_next);
                Effect::None
            }
            Some(Act::CoopAdmit(key)) => {
                crate::coop_host::with(|h| {
                    let name = h.page(shell).and_then(|page| {
                        page.waiting
                            .iter()
                            .find(|w| w.key == key)
                            .map(|w| w.name.clone())
                    });
                    let admitted = h.lobby().map(|l| l.admit(shell, &key));
                    if admitted == Some(false) {
                        h.error = Some(format!(
                            "{} could not be admitted: the crew holds its eight.",
                            name.unwrap_or_default()
                        ));
                    }
                });
                Effect::None
            }
            Some(Act::CoopTurnAway(key)) => {
                crate::coop_host::with(|h| {
                    if let Some(l) = h.lobby() {
                        l.turn_away(&key);
                    }
                });
                Effect::None
            }
            Some(Act::CoopAllowance(key, up)) => {
                crate::coop_host::with(|h| {
                    let allowance = h
                        .page(shell)
                        .and_then(|page| page.lance.into_iter().find(|r| r.key == Some(key)))
                        .and_then(|row| row.allowance)
                        .unwrap_or(mercs_campaign::coop::Allowance::Limit(0));
                    let next = mercs_coop::page::step_allowance(allowance, up);
                    if let Some(l) = h.lobby() {
                        l.set_allowance(shell, &key, next);
                    }
                });
                Effect::None
            }
            Some(Act::CoopAssigning(key)) => {
                crate::coop_host::with(|h| h.assigning = key);
                Effect::None
            }
            Some(Act::CoopAssign(key, mech)) => {
                crate::coop_host::with(|h| {
                    if let Some(l) = h.lobby() {
                        l.assign(shell, &key, mech);
                    }
                    h.assigning = None;
                });
                Effect::None
            }
            Some(Act::CoopIgnore(key)) => {
                crate::coop_host::with(|h| {
                    if let Some(l) = h.lobby() {
                        l.ignore(&key);
                    }
                });
                Effect::None
            }
            Some(Act::CoopDraft) => {
                let words = context
                    .data_mut(|d| d.remove_temp::<String>(egui::Id::new(shell_touch::COOP_DRAFT)));
                if let Some(words) = words {
                    crate::coop_host::with(|h| h.draft = words);
                }
                Effect::None
            }
            Some(Act::CoopSay) => {
                crate::coop_host::with(|h| {
                    let text = std::mem::take(&mut h.draft);
                    if let Some(l) = h.lobby() {
                        l.say(shell, &text);
                    }
                });
                Effect::None
            }
            Some(Act::CoopStop) => {
                crate::coop_host::with(crate::coop_host::Host::stop);
                Effect::None
            }
            // The ask's own answer: `shell_touch::coop` closes it.
            Some(Act::CoopKeep) => Effect::None,
        };
        if !matches!(produced, Effect::None) {
            *effect = Some(produced);
        }
        true
    }

    /// **The title, and the page it has open beside it.** The title draws
    /// itself, background and all, and hands back a choice once its press
    /// has played out (`title_screen`). A career button on the new career's
    /// page changes the mode and keeps the names typed; the button of the page
    /// already open does nothing more.
    fn main_menu(
        context: &egui::Context,
        shell: &mut Shell,
        archive: &Archive,
        view: &View,
        notice: &Option<String>,
        effect: &mut Option<Effect>,
    ) {
        use mercs_shell::Screen;
        use title_screen::Choice;
        let title = shell.title_view();
        let controls_open = crate::controls_page::with(|page| page.open);
        // From any of the Options page's tabs, the page closes.
        let back = |shell: &mut Shell| {
            if matches!(view, View::Options(_)) {
                if menu_pages::close_detail() {
                    return;
                }
                crate::controls_page::with(crate::controls_page::Page::close);
                menu_pages::reset_tab();
            }
            shell.back();
        };
        // **The MULTIPLAYER page** (ADR 0141), beside the title alone: its
        // state is the client's (`net_shell`), not the shell's.
        let title_alone = matches!(view, View::Title(_));
        if title_alone && crate::net_shell::auto_open_due() {
            crate::net_shell::with(|page| page.open(archive.bytes()));
        }
        let net_open = title_alone && crate::net_shell::with(|page| page.open);
        // Its frames between inputs come from the loop's own look at it
        // (`Page::wants_frame`, ADR 0158): a delayed repaint asked of egui
        // here was never drawn, the loop honouring only an immediate one.
        if net_open {
            crate::net_shell::with(crate::net_shell::Page::tick);
        }
        let close_net = || {
            crate::net_shell::with(|page| {
                if !page.decline_seat() {
                    page.close();
                }
            })
        };
        // **Instant Action's setup page** (ADR 0274), beside the title alone
        // in the wide pane: opened by INSTANT ACTION (by default; never under
        // `MERCS_INSTANT_ACTION=bet1scn1`). Its strap names the rules the
        // mission flies under, the shell's preset (Options).
        let ia_open = title_alone && !net_open && shell.instant_action_open();
        let chosen = {
            let (marked, heading, strap, wide) = match view {
                // Layout B draws its own heading and strap (`ia_page`).
                _ if ia_open => (Choice::InstantAction, "INSTANT ACTION", "", true),
                _ if net_open => (
                    Choice::Multiplayer,
                    "MULTIPLAYER",
                    "LAN  ·  INTERNET  ·  DIRECT JOIN",
                    true,
                ),
                View::NewCareer(form) if form.mode == Mode::Mercenary => {
                    (Choice::Mercenary, "MERCENARY", "A NEW CAREER", false)
                }
                View::NewCareer(_) => (
                    Choice::Commander,
                    "MERCENARY COMMANDER",
                    "A NEW CAREER",
                    false,
                ),
                View::SaveLoad(saves) if saves.can_save => (
                    Choice::Load,
                    "SAVE AND LOAD",
                    "SAVE THIS CAREER, OR PICK UP ANOTHER",
                    false,
                ),
                View::SaveLoad(_) => (Choice::Load, "LOAD CAREER", "PICK UP A SAVED CAREER", false),
                View::Options(_) if controls_open => (
                    Choice::Options,
                    "OPTIONS",
                    "THE CONTROLLER'S STICKS AND BUTTONS",
                    true,
                ),
                View::Options(_) => (
                    Choice::Options,
                    "OPTIONS",
                    "GAMEPLAY, PRESENTATION, GRAPHICS, SOUND, CONTROLS AND ABOUT",
                    false,
                ),
                _ => (Choice::Close, "", "", false),
            };
            // The multiplayer page is a board too, unless a co-op lobby is
            // held: the lobby's page keeps the title's own pane.
            let net_board = net_open && !crate::coop_remote::active();
            let mut page = |ui: &mut Ui, part: Part| {
                // A board: one call, the whole screen, its own BACK.
                if ia_open {
                    if part == Part::Body && ia_page::page(ui, shell, archive, effect) {
                        back(shell);
                    }
                    return;
                }
                if net_board {
                    if part == Part::Body && net_page::multiplayer(ui, Some(archive)) {
                        close_net();
                    }
                    return;
                }
                if part == Part::Footer
                    && menu_pages::action(ui, "BACK", menu_pages::Kind::Secondary)
                {
                    if (net_open || ia_open) && design_bay::back() {
                        return;
                    }
                    if net_open {
                        close_net();
                    } else {
                        back(shell);
                    }
                    return;
                }
                match view {
                    _ if net_open => net_page::coop_lobby(ui, part),
                    View::NewCareer(_) => {
                        menu_pages::new_career(ui, shell, archive, part, notice, effect);
                    }
                    View::SaveLoad(saves) => {
                        menu_pages::saves(ui, shell, saves, part, notice, effect);
                    }
                    View::Options(_) if controls_open && part == Part::Body => {
                        menu_pages::tabs(ui);
                        controls_page(ui);
                    }
                    View::Options(_) if controls_open => menu_pages::report_problem(ui),
                    View::Options(options) => {
                        menu_pages::options(ui, shell, options, part, notice);
                    }
                    _ => {}
                }
            };
            let pane = (marked != Choice::Close).then_some(title_screen::Pane {
                marked,
                heading,
                strap,
                wide,
                board: ia_open || net_board,
                fits: !ia_open && !net_open && matches!(view, View::SaveLoad(_)),
                take_focus: matches!(view, View::NewCareer(_)),
                draw: &mut page,
            });
            title_screen::draw(context, &title, notice, pane)
        };
        // **Two identical sticks** (ADR 0110): the question holds the main
        // menu until the left stick's trigger answers it, or a skip. Then
        // **the first-connect prompt** (phase 5's second part) holds it until
        // its answer: which setup the devices arriving are.
        let at_main_menu = title_alone && !net_open;
        crate::devices::prompt::with(|p| p.main_menu = at_main_menu);
        let twin_up = crate::devices::live::twin_question().is_some();
        let prompt = if at_main_menu && !twin_up {
            crate::devices::prompt::with(|p| p.shown().cloned())
        } else {
            None
        };
        let chosen = if at_main_menu && twin_up {
            twin_page::twin_question(context);
            None
        } else if let Some(question) = prompt {
            if let Some(taken) = crate::first_connect_page::draw(context, &question, true) {
                let answer = crate::devices::prompt::with(|p| match taken {
                    crate::first_connect_page::Taken::Click(click) => p.click(click),
                    crate::first_connect_page::Taken::Step(step) => p.step(step),
                });
                if let Some(answer) = answer {
                    crate::devices::prompt::keep(&answer);
                }
                context.request_repaint();
            }
            None
        } else {
            chosen
        };
        if chosen.is_some_and(|c| !matches!(c, Choice::Options | Choice::Close)) && controls_open {
            crate::controls_page::with(crate::controls_page::Page::close);
        }
        // A page change must go through the working copy's cancel path.
        if chosen.is_some_and(|c| c != Choice::Close) && (ia_open || net_open) && design_bay::busy()
        {
            design_bay::back();
            return;
        }
        match chosen {
            Some(choice @ (Choice::Commander | Choice::Mercenary)) => {
                if shell.screen != Screen::NewCareer {
                    shell.new_career();
                }
                shell.form.mode = if choice == Choice::Commander {
                    Mode::MercenaryCommander
                } else {
                    Mode::Mercenary
                };
            }
            Some(Choice::Load) if shell.screen != Screen::SaveLoad => {
                shell.open_saves();
            }
            Some(Choice::Bridge) => {
                // From one of the menu's pages too: the title's own BACK.
                shell.main_menu();
                shell.back();
            }
            // The setup page, beside the title (the default in both presets,
            // `MERCS_INSTANT_ACTION=bet1scn1` the button's old flight); a page
            // of the menu open closes first, as for MULTIPLAYER.
            Some(Choice::InstantAction) if mercs_shell::instant_action::opens_page() => {
                if !title_alone {
                    back(shell);
                }
                let seed = ia_page::opening_seed(
                    std::env::var("MERCS_INSTANT_ACTION_SEED").ok().as_deref(),
                );
                let fresh = shell.instant_action.is_none();
                if fresh {
                    design_bay::reset_ia();
                }
                shell.open_instant_action_setup(archive, seed);
                if fresh
                    && let Some(page) = &mut shell.instant_action
                    && let Some(scenario) = mercs_addons::active().ok().and_then(|a| a.scenario())
                {
                    ia_page::apply_scenario(page, scenario);
                }
            }
            Some(Choice::InstantAction) => {
                let produced = shell.instant_action();
                if !matches!(produced, Effect::None) {
                    *effect = Some(produced);
                }
            }
            Some(Choice::Options) => {
                if shell.screen != Screen::Options {
                    menu_pages::reset_tab();
                    shell.open_options();
                }
            }
            Some(Choice::Quit) => {
                let produced = shell.quit();
                if !matches!(produced, Effect::None) {
                    *effect = Some(produced);
                }
            }
            Some(Choice::Multiplayer) => {
                // From another of the menu's pages, that page closes first.
                if !title_alone {
                    back(shell);
                }
                crate::net_shell::with(|page| page.open(archive.bytes()));
            }
            Some(Choice::Close) if (net_open || ia_open) && design_bay::back() => {}
            Some(Choice::Close) if net_open => close_net(),
            Some(Choice::Close) => back(shell),
            // The page already open.
            Some(Choice::Load) | None => {}
        }
        // Any other of the column's buttons closes the MULTIPLAYER page.
        if chosen.is_some_and(|c| !matches!(c, Choice::Multiplayer | Choice::Close)) && net_open {
            close_net();
        }
        // And the setup page, its record kept.
        if chosen.is_some_and(|c| !matches!(c, Choice::InstantAction | Choice::Close)) && ia_open {
            shell.close_instant_action();
        }
    }

    /// One of the menu's pages in the career's frame: on the career screens'
    /// glass, centred at the pane's measure, and scrolling.
    fn career_page(ui: &mut Ui, add: impl FnOnce(&mut Ui)) {
        let width = ui.available_width().min(960.0);
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.vertical_centered(|ui| {
                    ui.set_max_width(width);
                    ui.add_space(12.0);
                    egui::Frame::new()
                        .fill(colour(palette::PANEL_GLASS))
                        .stroke(egui::Stroke::new(1.0, colour(palette::STROKE_GLASS)))
                        .inner_margin(egui::Margin::same(28))
                        .show(ui, |ui| {
                            ui.with_layout(Layout::top_down(Align::Min), add);
                        });
                    ui.add_space(12.0);
                });
            });
    }

    /// [`career_page`] for a page that fits itself to the height it is
    /// given (the saves, whose list scrolls in its own area and keeps its
    /// buttons under it): the panel no taller than the screen, and no
    /// scroll around it.
    fn career_page_fitted(ui: &mut Ui, add: impl FnOnce(&mut Ui)) {
        // The touch frame's page is short: a narrower margin and space.
        let (margin, space): (i8, f32) = if crate::ui::touch::kit::fitted(ui.ctx()) {
            (12, 6.0)
        } else {
            (28, 12.0)
        };
        let width = ui.available_width().min(960.0);
        ui.vertical_centered(|ui| {
            ui.set_max_width(width);
            ui.add_space(space);
            let height = (ui.available_height() - space - 2.0 * f32::from(margin)).max(0.0);
            egui::Frame::new()
                .fill(colour(palette::PANEL_GLASS))
                .stroke(egui::Stroke::new(1.0, colour(palette::STROKE_GLASS)))
                .inner_margin(egui::Margin::same(margin))
                .show(ui, |ui| {
                    ui.allocate_ui_with_layout(
                        egui::vec2(ui.available_width(), height),
                        Layout::top_down(Align::Min),
                        add,
                    );
                });
        });
    }

    fn bottom_bar(
        context: &egui::Context,
        shell: &mut Shell,
        notice: &Option<String>,
        add: impl FnOnce(&mut Ui, &mut Shell),
    ) {
        egui::TopBottomPanel::bottom("bottom")
            .frame(
                egui::Frame::new()
                    .fill(colour(palette::BAR_GLASS))
                    .inner_margin(egui::Margin::symmetric(theme::frame::MARGIN as i8, 14)),
            )
            .exact_height(theme::frame::BOTTOM_BAR)
            .show(context, |ui| {
                ui.horizontal_centered(|ui| {
                    add(ui, shell);
                    ui.add_space(24.0);
                    notice_line(ui, &notice.clone());
                });
            });
    }

    /// **The Graphics tab's world renderer and mip-map rows write
    /// `graphics.json`** and the flight reads them back (ADR 0045; the mips
    /// row F3b's). Run in a child process of its own: an interactive start's
    /// settings are process-wide, and the other tests assert the self-test's
    /// untouched defaults.
    #[cfg(test)]
    mod graphics_row_tests {
        use super::*;
        use crate::graphics_settings::{self as g, WorldRenderer};

        const CHILD: &str = "MERCS_TEST_GRAPHICS_ROW_CHILD";
        const NAME: &str = "campaign::screens::graphics_row_tests::the_world_renderer_row_writes_the_file_a_flight_reads";

        #[test]
        fn the_world_renderer_row_writes_the_file_a_flight_reads() {
            if std::env::var_os(CHILD).is_none() {
                let file = std::env::temp_dir()
                    .join(format!("mercs-graphics-row-{}.json", std::process::id()));
                std::fs::write(&file, r#"{"world_renderer":"gpu"}"#).unwrap();
                let output = std::process::Command::new(std::env::current_exe().unwrap())
                    .args(["--exact", NAME, "--nocapture", "--test-threads=1"])
                    .env(CHILD, "1")
                    .env("MERCS_GRAPHICS", &file)
                    .env_remove(g::WORLD_RENDERER_LEVER)
                    .env_remove(crate::resident_world::textures::LEVER)
                    .env_remove(crate::hardware::image_look::MIPS_ENV)
                    .output()
                    .unwrap();
                let _ = std::fs::remove_file(&file);
                let text = String::from_utf8_lossy(&output.stdout);
                assert!(
                    output.status.success() && text.contains("1 passed"),
                    "the child run failed:\n{text}\n{}",
                    String::from_utf8_lossy(&output.stderr)
                );
                return;
            }
            let file = std::path::PathBuf::from(std::env::var_os("MERCS_GRAPHICS").unwrap());
            let on_file = || -> WorldRenderer {
                let text = std::fs::read_to_string(&file).unwrap();
                serde_json::from_str::<g::Graphics>(&text)
                    .unwrap()
                    .world_renderer
            };
            g::activate();
            assert_eq!(g::world_renderer(), WorldRenderer::Gpu, "the file's choice");
            // A file from before the mips row: on, and handed to the device.
            assert_eq!(g::current().texture_mips, g::TextureMips::On);
            assert_eq!(
                crate::hardware::image_look::Look::from_env(crate::hardware::TextureFilter::Linear)
                    .mips,
                crate::hardware::image_look::Mips::Anisotropic
            );
            let context = egui::Context::default();
            crate::ui::install_theme(&context);
            let page = std::cell::Cell::new(egui::Id::NULL);
            let time = std::cell::Cell::new(0.0);
            let frame = |events: Vec<egui::Event>| {
                time.set(time.get() + 0.05);
                let _ = context.run(
                    egui::RawInput {
                        time: Some(time.get()),
                        screen_rect: Some(egui::Rect::from_min_size(
                            egui::Pos2::ZERO,
                            egui::vec2(1280.0, 1600.0),
                        )),
                        events,
                        ..egui::RawInput::default()
                    },
                    |context| {
                        egui::CentralPanel::default().show(context, |ui| {
                            page.set(ui.id());
                            menu_pages::graphics(ui, true, true);
                        });
                    },
                );
            };
            let click_on = |row: &str, label: &str| {
                frame(Vec::new());
                let at = context
                    .read_response(page.get().with((row, label)))
                    .unwrap_or_else(|| panic!("no {label} on the {row} row"))
                    .rect
                    .center();
                let button = |pressed| egui::Event::PointerButton {
                    pos: at,
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers: egui::Modifiers::default(),
                };
                frame(vec![egui::Event::PointerMoved(at)]);
                frame(vec![button(true)]);
                frame(vec![button(false)]);
                frame(Vec::new());
            };
            // The renderers and the mip-maps are on the page's Advanced tab.
            menu_pages::show_graphics_tab(crate::settings_rows::PageTab::Advanced);
            let click = |label: &str| click_on("World renderer", label);
            click("CPU");
            assert_eq!(on_file(), WorldRenderer::Cpu);
            assert_eq!(g::world_renderer(), WorldRenderer::Cpu);
            click("GPU");
            assert_eq!(on_file(), WorldRenderer::Gpu);
            assert_eq!(g::world_renderer(), WorldRenderer::Gpu);
            // The lever wins over the page while it is set. This child
            // process runs this one test on one thread; the environment is
            // still set through the guard every test takes (H2).
            let mut environment = crate::test_switches::Environment::hold();
            environment.set(g::WORLD_RENDERER_LEVER, "cpu");
            assert_eq!(g::world_renderer(), WorldRenderer::Cpu);
            assert!(!crate::resident_world::requested());
            environment.remove(g::WORLD_RENDERER_LEVER);
            assert!(crate::resident_world::requested());
            // The row's choice is written as a known one (version 2).
            let version = || -> u32 {
                let text = std::fs::read_to_string(&file).unwrap();
                serde_json::from_str::<g::Graphics>(&text).unwrap().version
            };
            assert_eq!(version(), g::SETTINGS_VERSION);
            // **The mip-map row**, beside the filter: off and on again.
            let mips_on_file = || -> g::TextureMips {
                let text = std::fs::read_to_string(&file).unwrap();
                serde_json::from_str::<g::Graphics>(&text)
                    .unwrap()
                    .texture_mips
            };
            click_on("Mip-maps", "OFF");
            assert_eq!(mips_on_file(), g::TextureMips::Off);
            assert_eq!(g::current().texture_mips, g::TextureMips::Off);
            click_on("Mip-maps", "ON");
            assert_eq!(mips_on_file(), g::TextureMips::On);
            assert_eq!(g::current().texture_mips, g::TextureMips::On);
        }

        const INHERITED_CHILD: &str = "MERCS_TEST_GRAPHICS_INHERITED_CHILD";
        const INHERITED_NAME: &str = "campaign::screens::graphics_row_tests::an_inherited_stage_is_kept_at_an_interactive_start";

        /// **A saved `"cpu"` from before the GPU default is kept** (F3b) at an
        /// interactive start, and stays a version-1 file through a save of
        /// another setting; the row's CPU then writes it as a choice. In a
        /// child process, as above.
        #[test]
        fn an_inherited_stage_is_kept_at_an_interactive_start() {
            if std::env::var_os(INHERITED_CHILD).is_none() {
                let file = std::env::temp_dir().join(format!(
                    "mercs-graphics-inherited-{}.json",
                    std::process::id()
                ));
                std::fs::write(&file, r#"{"world_renderer":"cpu","cockpit_mode":"active"}"#)
                    .unwrap();
                let output = std::process::Command::new(std::env::current_exe().unwrap())
                    .args(["--exact", INHERITED_NAME, "--nocapture", "--test-threads=1"])
                    .env(INHERITED_CHILD, "1")
                    .env("MERCS_GRAPHICS", &file)
                    .env_remove(g::WORLD_RENDERER_LEVER)
                    .env_remove(crate::resident_world::textures::LEVER)
                    .output()
                    .unwrap();
                let _ = std::fs::remove_file(&file);
                let text = String::from_utf8_lossy(&output.stdout);
                assert!(
                    output.status.success() && text.contains("1 passed"),
                    "the child run failed:\n{text}\n{}",
                    String::from_utf8_lossy(&output.stderr)
                );
                assert!(
                    text.contains("written while the CPU stage was the default"),
                    "the start says so:\n{text}"
                );
                return;
            }
            let file = std::path::PathBuf::from(std::env::var_os("MERCS_GRAPHICS").unwrap());
            let on_file = || -> g::Graphics {
                serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap()
            };
            g::activate();
            assert_eq!(g::world_renderer(), WorldRenderer::Cpu, "kept");
            assert!(!crate::resident_world::requested());
            assert!(g::current().inherits_the_stage());
            g::remember_cockpit_mode(crate::cockpit_modes::Mode::Quiet);
            let saved = on_file();
            assert_eq!(saved.cockpit_mode, g::CockpitMode::Quiet);
            assert!(
                saved.inherits_the_stage(),
                "another setting's save keeps it"
            );
            g::change(|s| s.choose_world_renderer(WorldRenderer::Cpu)).unwrap();
            let chosen = on_file();
            assert_eq!(chosen.world_renderer, WorldRenderer::Cpu);
            assert_eq!(chosen.version, g::SETTINGS_VERSION, "now a choice");
        }
    }

    #[cfg(test)]
    mod row_tests {
        use super::*;

        /// Run a screen for several frames, feeding a press and a release at
        /// `at`, and answer what `draw` reported over the whole run.
        ///
        /// Several frames because egui resolves a click from a press and a
        /// release in separate frames, and a widget that was never hovered is
        /// not a click target when the press lands.
        fn press_at(at: egui::Pos2, mut draw: impl FnMut(&mut Ui) -> bool) -> bool {
            let context = egui::Context::default();
            // The screens name their own font families, so a bare context has
            // none of them bound and lays nothing out.
            crate::ui::install_theme(&context);
            let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(400.0, 300.0));
            let button = |pressed| egui::Event::PointerButton {
                pos: at,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::default(),
            };
            let frames = [
                vec![egui::Event::PointerMoved(at)],
                vec![button(true)],
                vec![button(false)],
                Vec::new(),
            ];

            let mut ever = false;
            for events in frames {
                let _ = context.run(
                    egui::RawInput {
                        screen_rect: Some(rect),
                        events,
                        ..egui::RawInput::default()
                    },
                    |context| {
                        egui::CentralPanel::default().show(context, |ui| {
                            ever |= draw(ui);
                        });
                    },
                );
            }
            ever
        }

        /// **The pad walks a list of picking rows**: a row keeps the focus
        /// from frame to frame, a step down moves it to the next row and A
        /// picks that one.
        #[test]
        fn the_pad_walks_a_list_of_picking_rows() {
            use crate::pad_bindings::MenuNav;
            let mut host = crate::ui::UiHost::new();
            let draw = |host: &mut crate::ui::UiHost| {
                let mut picked = None;
                host.run((1280, 720), |context| {
                    egui::CentralPanel::default().show(context, |ui| {
                        for index in 0..4 {
                            if row_pick(ui, false, |ui| muted(ui, &format!("row {index}"))) {
                                picked = Some(index);
                            }
                        }
                    });
                });
                picked
            };
            draw(&mut host);
            let mut picked = None;
            for step in [MenuNav::Down, MenuNav::Down, MenuNav::Down, MenuNav::Accept] {
                host.push_pad_step(step);
                for _ in 0..3 {
                    picked = draw(&mut host).or(picked);
                }
            }
            assert_eq!(
                picked,
                Some(2),
                "the first step focuses row 0, two more reach row 2"
            );
        }

        /// The button's own place: the row's only content, just inside the
        /// frame's twelve-by-eight margin.
        const ON_THE_BUTTON: egui::Pos2 = egui::pos2(30.0, 20.0);

        fn a_bay_row(list: BayList) -> HangarRow {
            HangarRow {
                list,
                index: 0,
                mech: mercs_shell::shell::MechLine {
                    identity: Some(7),
                    designation: "MAD-3R".into(),
                    display_name: "Marauder".into(),
                    model: "Marauder".into(),
                    chassis_key: "MAD".into(),
                    tonnage: 75,
                    era_year: 3025,
                    value: 4_000_000,
                    repair_cost: 0,
                    damaged: false,
                    pilot: None,
                    sections: Vec::new(),
                },
                price: 4_000_000,
                affordable: true,
                loadout: mercs_shell::shell::HangarLoadout::default(),
            }
        }

        /// **Who takes a press on a row** (the tests' audit's step C57: four
        /// tests of one fixture, a row each, naming the test it replaces).
        ///
        /// - **A button inside a row receives its own click.** The owner
        ///   reported on 2026-09-12 that HIRE on the personnel screen did
        ///   nothing for either offered pilot. The engine path was not at
        ///   fault (`Shell::hire_crew` hires when driven directly, which is how
        ///   `--make-save` verifies itself), so the click never reached it:
        ///   [`row`] drew its contents inside an `egui::Frame` and then called
        ///   `interact(Sense::click())` on the **frame's whole rect**, an
        ///   interaction registered after the children and so over them. Every
        ///   row carrying a button had it, four screens; the rows that carry
        ///   none are the ones that looked like they worked.
        /// - **A row that is the control still reports its own click**, the
        ///   half that has to keep working: the news, the offers, the roster,
        ///   the repair list and the save slots are picked by clicking the row.
        /// - **The two are not the same row.** A row that interacts covers what
        ///   is inside it, so a button on a picking row is unreachable: the
        ///   fault above, and the reason the two are separate functions rather
        ///   than a flag. If that row ever reaches its button, check egui's
        ///   behaviour changed before merging them.
        /// - **The hangar's row is a picking row and carries nothing to
        ///   press**, the pattern the screen chose: BUY and SELL are in the
        ///   bottom bar, where REPAIR is, so the row may take every click that
        ///   lands anywhere on it. Both places are driven, where a button would
        ///   sit and the far side of the row. The day someone moves BUY onto
        ///   the row, the first of these stops being about a row and the rows
        ///   above say what happens next: re-read it then, do not delete it.
        #[test]
        fn a_press_on_a_row_reaches_what_the_row_says() {
            const FAR_SIDE: egui::Pos2 = egui::pos2(300.0, 20.0);
            let a_button_in = |ui: &mut Ui, picking: bool| {
                let mut button = false;
                if picking {
                    row_pick(ui, false, |ui| button = glass(ui, "HIRE"));
                } else {
                    row(ui, false, |ui| button = glass(ui, "HIRE"));
                }
                button
            };
            #[allow(clippy::type_complexity)]
            let rows: [(&str, &str, egui::Pos2, &dyn Fn(&mut Ui) -> bool, bool); 7] = [
                (
                    "a_button_inside_a_row_receives_its_own_click",
                    "the button inside a row",
                    ON_THE_BUTTON,
                    &|ui| a_button_in(ui, false),
                    true,
                ),
                (
                    "a_picking_row_still_reports_its_own_click",
                    "a picking row",
                    ON_THE_BUTTON,
                    &|ui| {
                        row_pick(ui, false, |ui| {
                            muted(ui, "a line of text with nothing to press")
                        })
                    },
                    true,
                ),
                (
                    "a_picking_row_takes_the_click_from_a_button_on_it",
                    "the button on a picking row",
                    ON_THE_BUTTON,
                    &|ui| a_button_in(ui, true),
                    false,
                ),
                (
                    "a_hangar_row_is_the_control_over_its_whole_width",
                    "the hangar's ForSale row",
                    ON_THE_BUTTON,
                    &|ui| bay_row(ui, &a_bay_row(BayList::ForSale), false, true),
                    true,
                ),
                (
                    "a_hangar_row_is_the_control_over_its_whole_width",
                    "the hangar's ForSale row",
                    FAR_SIDE,
                    &|ui| bay_row(ui, &a_bay_row(BayList::ForSale), false, true),
                    true,
                ),
                (
                    "a_hangar_row_is_the_control_over_its_whole_width",
                    "the hangar's Owned row",
                    ON_THE_BUTTON,
                    &|ui| bay_row(ui, &a_bay_row(BayList::Owned), false, true),
                    true,
                ),
                (
                    "a_hangar_row_is_the_control_over_its_whole_width",
                    "the hangar's Owned row",
                    FAR_SIDE,
                    &|ui| bay_row(ui, &a_bay_row(BayList::Owned), false, true),
                    true,
                ),
            ];
            for (test, what, at, draw, reaches) in rows {
                assert_eq!(
                    press_at(at, draw),
                    reaches,
                    "{test}: a press at {at:?} on {what}"
                );
            }
        }
    }
}

#[cfg(test)]
mod credits_input_tests {
    use super::*;
    use crate::pad::{PadButton, PadState};
    use crate::pad_bindings::MenuNav as Nav;

    /// **Any button of the pad skips the credits, no stick does**, and a
    /// flight device's button does by the step it makes.
    #[test]
    fn every_pad_button_is_a_press_and_a_stick_is_not() {
        let rest = PadState {
            connected: true,
            ..PadState::default()
        };
        for (index, button) in PadButton::ALL.into_iter().enumerate() {
            let mut now = rest.clone();
            now.buttons[index] = true;
            assert!(skips_credits(&now, &rest, &[]), "{button:?}");
            assert!(!skips_credits(&now, &now, &[]), "{button:?} held");
        }
        let mut pushed = rest.clone();
        pushed.left = [0.0, -1.0];
        assert!(!skips_credits(&pushed, &rest, &[Nav::Down]));
        assert!(skips_credits(&rest, &rest, &[Nav::Accept]));
        assert!(skips_credits(&rest, &rest, &[Nav::Back]));
    }
}

#[cfg(test)]
mod m6_tests {
    include!("m6_tests.rs");
}

#[cfg(test)]
mod combat_tests {
    include!("combat_tests.rs");
}

#[cfg(test)]
mod career_tests {
    include!("career_tests.rs");
}

#[cfg(test)]
mod salvage_census_tests {
    include!("salvage_census_tests.rs");
}

#[cfg(test)]
mod contract_screen_tests {
    include!("contract_screen_tests.rs");
}

#[cfg(test)]
mod save_screen_tests {
    include!("save_screen_tests.rs");
}

#[cfg(test)]
mod store_screen_tests {
    include!("store_screen_tests.rs");
    include!("store_five_tests.rs");
    include!("controller_traps_tests.rs");
    include!("pad_badges_tests.rs");
    include!("stacked_rows_tests.rs");
    include!("lab_card_tests.rs");
    include!("damaged_rows_tests.rs");
    include!("starport_columns_tests.rs");
}

/// Actual screen functions + actual live model + shared native compositor.
/// No player save is loaded or written by this isolated presentation fixture.
pub fn selftest_shell_world(bytes: Vec<u8>) {
    use crate::hardware::shell_world::scene::{Package, Scene};
    let archive = Archive::open(bytes).expect("archive");
    let out = std::env::var_os("MERCS_RENDER_OUT")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            crate::bundled::review_output("shell-environments-review/runtime-integration")
        });
    std::fs::create_dir_all(&out).unwrap();
    let mut shell = Shell::new(SaveStore::new(out.join("isolated-saves")));
    prepare_store_review(&mut shell, &archive);
    let mut host = ui::UiHost::new();
    host.set_reference_height(1080.);
    let width = std::env::var("MERCS_SHELL_REVIEW_WIDTH")
        .ok()
        .and_then(|s| s.parse::<u32>().ok())
        .unwrap_or(1920)
        .clamp(640, 5120);
    let height = std::env::var("MERCS_SHELL_REVIEW_HEIGHT")
        .ok()
        .and_then(|s| s.parse::<u32>().ok())
        .unwrap_or(width * 9 / 16)
        .clamp(360, 2160);
    let mut h = hardware::Hardware::headless(width, height).expect("native GPU");
    let mut environment = crate::shell_environment::Environment::default();
    let mut results = Vec::new();
    for (sid, screen) in [
        ("spaceport", mercs_shell::Screen::Bridge),
        ("office", mercs_shell::Screen::Personnel),
        ("dropship", mercs_shell::Screen::Briefing),
        ("mechbay", mercs_shell::Screen::Hangar),
        ("mechbay", mercs_shell::Screen::MechLab),
    ] {
        let motion = std::env::var("MERCS_SHELL_REVIEW_MOTION").ok();
        if let Some(room) = &motion
            && (room != sid || screen == mercs_shell::Screen::MechLab)
        {
            continue;
        }
        if screen == mercs_shell::Screen::MechLab {
            shell.select_tab(mercs_shell::Tab::MechLab);
            shell.choose_lab_mech(shell.selection.mech);
        } else {
            shell.screen = screen;
        }
        environment.reset_device();
        let mut package =
            Package::load(&crate::bundled::SHELL_ROOMS.root().join(sid).join("runtime")).unwrap();
        if sid == "mechbay" {
            let found: usize = package
                .meshes
                .iter_mut()
                .zip(&package.manifest.batches)
                .map(|((m, _), b)| crate::shell_ambience::tag_cables(&b.id, m))
                .sum();
            assert_eq!(found, crate::shell_ambience::CABLES.len());
            println!("cable tags: {found}");
        }
        println!(
            "review {sid} galleries: {}",
            package.manifest.batches.iter().any(|b| b.id == "galleries")
        );
        environment.scene = Some(Scene::upload(&h, package, 0.).unwrap());
        environment.review_route(sid);
        let mut layer = Framebuffer::new(width, height);
        let mut old = None;
        let mut times = Vec::new();
        let clock = std::time::Instant::now();
        let mut video = motion.as_ref().map(|_| {
            std::io::BufWriter::new(std::fs::File::create(out.join("clip.rgba")).unwrap())
        });
        // The preview studio stands as the host stands it (ADR 0310): with
        // the room standing, no page hands it a Mech or marks a lane.
        let studio = crate::preview_studio::wanted();
        let mut handed = (0usize, 0usize);
        for frame in 0..80 {
            let start = std::time::Instant::now();
            let (paint, _) = host.run((width, height), |ctx| {
                environment.begin_ui(ctx, true);
                crate::preview_studio::set_active(ctx, studio);
                screens::draw(ctx, &mut shell, &archive, &mut None, &mut None);
                environment.end_ui(ctx);
            });
            handed.0 += usize::from(crate::preview_studio::take(host.context()).is_some());
            handed.1 += usize::from(paint.studio_lane().is_some());
            paint.paint_changed(old.as_ref(), &mut layer);
            old = Some(paint);
            h.begin_frame([0, 0, 0, 255]).unwrap();
            environment.render(&mut h).unwrap();
            if let Some(stream) = &mut video {
                use std::io::Write;
                let pixels = h.read_back().unwrap();
                stream.write_all(pixels.colour.as_flattened()).unwrap();
                println!("clip {frame} {:.5}", clock.elapsed().as_secs_f64());
                std::thread::sleep(
                    std::time::Duration::from_millis(50).saturating_sub(start.elapsed()),
                );
                // read_back ends this frame. A clip has no menu pass.
                continue;
            }
            if frame == 79 {
                let clean = h.read_back().unwrap();
                image::save_buffer(
                    out.join(format!("{sid}-{screen:?}-world-{width}.png")),
                    clean.colour.as_flattened(),
                    clean.width,
                    clean.height,
                    image::ColorType::Rgba8,
                )
                .unwrap();
                h.begin_frame([0, 0, 0, 255]).unwrap();
                environment.render(&mut h).unwrap();
            }
            h.frame_boundary();
            h.screen(&layer, ui::next_revision());
            h.present().unwrap();
            h.wait().unwrap();
            if (20..79).contains(&frame) {
                times.push(start.elapsed().as_secs_f64() * 1000.);
            }
        }
        let scene = environment.scene.as_mut().unwrap();
        assert!(scene.last_error.is_none(), "{:?}", scene.last_error);
        println!(
            "selftest: {sid} {screen:?}: the preview studio {}, handed a Mech on {} of 80 passes, a lane marked on {}",
            if studio { "stands" } else { "is off" },
            handed.0,
            handed.1
        );
        assert_eq!(handed, (0, 0), "a page handed the studio a Mech in a room");
        if video.is_some() {
            continue;
        }
        let frame = h.read_back().unwrap();
        let name = format!("{sid}-{screen:?}-{width}");
        let path = out.join(format!("{name}.png"));
        image::save_buffer(
            &path,
            frame.colour.as_flattened(),
            frame.width,
            frame.height,
            image::ColorType::Rgba8,
        )
        .unwrap();
        let ids = scene.world.read_ids(&h).unwrap();
        let selected = ids.iter().filter(|&&x| x < 8).count();
        if matches!(
            screen,
            mercs_shell::Screen::Hangar | mercs_shell::Screen::MechLab
        ) {
            assert!(
                environment.request.is_some(),
                "native model request missing"
            );
            assert!(
                selected > 500,
                "live model section surface missing: {selected}"
            );
        }
        let media_stats: Vec<_> = environment
            .movies
            .iter()
            .map(|m| m.review_stats())
            .collect();
        assert_eq!(
            media_stats.len(),
            scene.manifest.screens.len(),
            "review fixture needs local monitor SMKs"
        );
        for m in &media_stats {
            assert!(
                m["decoded_frames"].as_u64().unwrap() > 0,
                "monitor did not decode"
            );
        }
        let actions = scene.manifest.actions.clone();
        for a in &actions {
            assert!(scene.trigger(&a.action, 100.));
            scene.tick(&h, 100. + a.duration_seconds + 0.5);
            assert!(
                scene.last_error.is_none(),
                "action {}: {:?}",
                a.action,
                scene.last_error
            );
        }
        times.sort_by(f64::total_cmp);
        results.push(serde_json::json!({"view":name,"selected_model_pixels":selected,"actions_validated":actions.len(),"local_screens":media_stats,"frame_ms_median":times[29],"frame_ms_p95":times[56],"over_33_ms":times.iter().filter(|&&t|t>33.333).count(),"scope":"full UI layout/paint + world + GPU completion; 59 frames excluding capture readback, synchronous uploads forced for review"}));
        println!("shell-world review: {}", path.display());
    }
    std::fs::write(
        out.join(format!("validation-{width}.json")),
        serde_json::to_vec_pretty(&results).unwrap(),
    )
    .unwrap();
}

/// Exercise the normal slot list and load transition on a previously installed profile.
/// No writes, mission acceptance or automated settlement.
pub fn check_installed_save(bytes: Vec<u8>, slot: &str) -> Result<(), String> {
    let archive = Archive::open(bytes).map_err(|e| e.to_string())?;
    let addons = mercs_addons::active()?;
    let base = SaveStore::root_from(env_path("MERCS_SAVES"), data_dir());
    let store = SaveStore::new(addons.save_root(&base)?).with_addons(addons.pin());
    let mut shell = Shell::new(store);
    shell.open_saves();
    let View::SaveLoad(saves) = shell.view(&archive) else {
        return Err("cannot list careers".into());
    };
    let index = saves
        .slots
        .iter()
        .position(|p| p.slot == slot)
        .ok_or("career not found in active profile")?;
    shell.select_slot(index);
    let _ = shell.load_selected();
    let career = shell
        .career
        .as_ref()
        .ok_or_else(|| format!("career load failed: {:?}", shell.notice))?;
    println!(
        "verify-save: loaded {} C-bills, {} Mechs, {} crew",
        career.balance,
        career.hangar.len(),
        career.crew.len()
    );
    Ok(())
}
