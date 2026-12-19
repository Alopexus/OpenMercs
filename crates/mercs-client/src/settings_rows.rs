//! **The settings' rows**: one table for the two places a player changes
//! this machine's settings, the title's Graphics page (`menu_pages`) and the
//! mission menu's Options (`mission_menu`).
//!
//! The owner flew the quality levels on 2026-11-11 and found the Graphics
//! page "a mess": one long column, "far too many walls of text and options
//! that overlap their descriptions", and the mission menu's Options too tall
//! for a headset. Both are now tabs of one-line rows, the chosen row's
//! explanation in one strip under them, and both draw from this table, so a
//! row has one label, one set of choices, one setter and one explanation
//! wherever it is shown.
//!
//! A row is an [`Id`]. [`control`] says what it shows now, [`edit`] turns a
//! [`Change`] into the edit of [`Graphics`] that makes it, [`note`] is its
//! explanation, [`when`] says when a change takes effect, [`lever`] names
//! the `MERCS_` lever set over it and [`greyed`] why it has nothing to
//! change. Nothing here draws.

use crate::cockpit_modes::Element;
use crate::graphics_settings::{self as g, Graphics};

/// A settings row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Id {
    Quality,
    Resolution,
    Window,
    VerticalSync,
    FrameCap,
    RenderScale,
    DynamicScale,
    Upscaling,
    AntiAliasing,
    FieldOfView,
    WorldTextures,
    GroundDetail,
    Shadows,
    BlastShadows,
    WindowGlass,
    DisplayRefresh,
    CockpitLights,
    TextureSize,
    Dressing,
    FoliageDistance,
    Particles,
    MechTextures,
    HorizonFog,
    Bloom,
    HeatGlow,
    Shockwave,
    DashModel,
    CockpitBob,
    CockpitMode,
    ReduceFlashing,
    Clouds,
    Hud(Element),
    LeadMarker,
    VrDistance,
    VrSize,
    VrDashHide,
    VrLayout,
    VrCompassPitch,
    VrCentreDrop,
    VrClassic,
    VrRecoil,
    Renderer,
    WorldRenderer,
    TextureFilter,
    Mips,
    RecordFlights,
    PerformanceOverlay,
}

/// When a row's change takes effect.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum When {
    AtOnce,
    NextFlight,
    NextStart,
}

impl When {
    /// The sentence the explanation ends with.
    #[must_use]
    pub const fn words(self) -> &'static str {
        match self {
            Self::AtOnce => "Applies at once.",
            Self::NextFlight => "Next flight.",
            Self::NextStart => "Restart required.",
        }
    }
}

/// What stands round the rows: the career's or the flight's presentation,
/// and the frame the figures are worked for.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Scene {
    /// The remade cockpit is drawn (the career's Mechs are the remade
    /// ones), so its displays and lights have something to change.
    pub remade_cockpit: bool,
    /// The flight's look is Classic's, which draws at the window's size
    /// and keeps the original's textures and shadows. The title's page
    /// cannot know (a career decides), so it says so in words instead.
    pub classic_look: bool,
    /// The game's shipped texture maps are beside it.
    pub shipped: bool,
    /// The frame, pixels: the render scale's and the field of view's words.
    pub frame: (u32, u32),
}

/// What a row shows.
#[derive(Debug, Clone, PartialEq)]
pub enum Control {
    /// A few named choices, `at` the one in effect; none where the value
    /// is none of them (a level with a row changed by hand).
    Choices {
        labels: Vec<String>,
        at: Option<usize>,
    },
    /// A number on a track from `low` to `high`, `mark` its default.
    Track {
        low: u8,
        high: u8,
        mark: u8,
        value: u8,
        words: String,
    },
    /// One of a longer list, stepped between arrows.
    Steps {
        words: String,
        lower: bool,
        higher: bool,
    },
}

/// What a player did to a row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Change {
    /// A choice taken by name: its index among the row's choices.
    Choose(usize),
    /// A track's number set, as a click along it does.
    Number(u8),
    /// Left or right: the choice or the number before or after, held at
    /// the ends.
    Step(i8),
    /// Enter: the next choice, the last going round to the first; on a
    /// track, its next stop.
    Forward,
}

/// An edit of the settings.
pub type Edit = Box<dyn FnOnce(&mut Graphics)>;

/// A row's label, short enough to stand left of its choices.
#[must_use]
pub const fn label(id: Id) -> &'static str {
    match id {
        Id::Quality => "Quality level",
        Id::Clouds => "Enhanced clouds",
        Id::Resolution => "Resolution",
        Id::Window => "Window",
        Id::VerticalSync => "Vertical sync",
        Id::FrameCap => "Frame rate cap",
        Id::RenderScale => "Render scale",
        Id::DynamicScale => "Dynamic scale",
        Id::Upscaling => "Upscaling",
        Id::AntiAliasing => "Anti-aliasing",
        Id::FieldOfView => "Field of view",
        Id::WorldTextures => "World textures",
        Id::GroundDetail => "Ground variety",
        Id::Shadows => "Shadows",
        Id::BlastShadows => "Blast shadows",
        Id::WindowGlass => "Window glass",
        Id::DisplayRefresh => "Dash displays",
        Id::CockpitLights => "Cockpit lights",
        Id::TextureSize => "Texture size",
        Id::Dressing => "World dressing",
        Id::FoliageDistance => "Foliage distance",
        Id::Particles => "Smoke and fire",
        Id::MechTextures => "Mech textures",
        Id::HorizonFog => "Horizon fog",
        Id::Bloom => "Bloom",
        Id::HeatGlow => "Heat glow and shimmer",
        Id::Shockwave => "Explosion shockwave",
        Id::DashModel => "Side displays",
        Id::CockpitBob => "Cockpit bob",
        Id::CockpitMode => "Flights start",
        Id::ReduceFlashing => "Less flashing",
        Id::Hud(Element::Lance) => "Lance and objectives",
        Id::Hud(Element::Compass) => "Compass",
        Id::Hud(Element::Centre) => "Crosshair and warnings",
        Id::Hud(Element::Target) => "Target panel",
        Id::Hud(Element::Own) => "Own Mech panel",
        Id::Hud(Element::Weapons) => "Weapons table",
        Id::Hud(Element::Console) => "Speed, heat and radar",
        Id::LeadMarker => "Lead marker",
        Id::VrDistance => "HUD distance",
        Id::VrSize => "HUD width",
        Id::VrDashHide => "HUD on a dash glance",
        Id::VrLayout => "HUD layout",
        Id::VrCompassPitch => "Compass height",
        Id::VrCentreDrop => "Centre height",
        Id::VrClassic => "Classic's HUD",
        Id::VrRecoil => "Recoil",
        Id::Renderer => "Renderer",
        Id::WorldRenderer => "World renderer",
        Id::TextureFilter => "Texture filtering",
        Id::Mips => "Mip-maps",
        Id::RecordFlights => "Record flights",
        Id::PerformanceOverlay => "Performance overlay",
    }
}

/// A row's explanation: what it is and what its choices trade, in the
/// strip under the rows. [`When::words`] follows it there.
#[must_use]
pub const fn note(id: Id) -> &'static str {
    match id {
        Id::Quality => "Set detail and performance together.",
        Id::Resolution => "Window size. Fullscreen uses the display size.",
        Id::Window => "Alt+Enter toggles fullscreen.",
        Id::VerticalSync => "Sync frames to the display to prevent tearing.",
        Id::FrameCap => "Limit frame rate to reduce heat and power use.",
        Id::RenderScale => "Lower for speed. The HUD stays sharp.",
        Id::DynamicScale => "Minimum scale when the GPU falls behind.",
        Id::Upscaling => "FSR sharpens scaled images. Linear is faster.",
        Id::AntiAliasing => "Smooth jagged edges in flight.",
        Id::FieldOfView => "Vertical viewing angle. Default 60°. VR uses headset settings.",
        Id::WorldTextures => "Remade textures may take longer to load the first time.",
        Id::GroundDetail => "Add rock and scree to slopes.",
        Id::Shadows => "Near covers 400 m. Switching Near and Full requires a restart.",
        Id::BlastShadows => "Nearby explosions cast shadows. Requires Shadows.",
        Id::WindowGlass => "Draw glass in remade buildings.",
        Id::DisplayRefresh => "How often cockpit displays update.",
        Id::CockpitLights => "How far cockpit lamps cast light.",
        Id::TextureSize => "Smaller textures use less video memory.",
        Id::Dressing => "Add plants and street details. Visual only.",
        Id::FoliageDistance => "How far away grass and shrubs appear.",
        Id::Particles => "Dynamic halves resolution under heavy GPU load.",
        Id::MechTextures => "Texture detail on remade Mechs in flight.",
        Id::HorizonFog => "Soften the distant horizon.",
        Id::Bloom => "Add glow around bright lights. Unavailable in VR.",
        Id::HeatGlow => "Hot Mechs glow and distort the air.",
        Id::Shockwave => "A Mech's reactor blast ripples the air. Unavailable in VR.",
        Id::DashModel => "Show 3D models or silhouettes on side displays.",
        Id::CockpitBob => "Camera bounce while walking.",
        Id::CockpitMode => "Quiet moves instruments to the HUD. End toggles in flight.",
        Id::Clouds => "Low uses layers. Medium and High use volumetric clouds.",
        Id::ReduceFlashing => "Steady warnings, softer glare and fewer flashes.",
        Id::Hud(_) | Id::LeadMarker => "Show on the Enhanced HUD.",
        Id::VrDistance => "Distance to the headset HUD.",
        Id::VrSize => "HUD width in degrees.",
        Id::VrDashHide => "Fade panels when looking down. Keep target markers.",
        Id::VrLayout => "Anchor panels to the cockpit, horizon or helmet.",
        Id::VrCompassPitch => "Compass height in degrees.",
        Id::VrCentreDrop => "Lower the HUD below eye level.",
        Id::VrClassic => "Anchor the Classic HUD to the cockpit or horizon.",
        Id::VrRecoil => "Shake the cockpit on recoil. May cause motion sickness.",
        Id::Renderer => "Hardware uses the GPU. Software uses original, flat terrain.",
        Id::WorldRenderer => "Choose GPU or CPU for the world. Remade textures need GPU.",
        Id::TextureFilter => "Linear smooths textures. Nearest keeps hard pixels.",
        Id::Mips => "Reduce distant shimmer with Linear filtering.",
        Id::RecordFlights => "Save each flight for replay.",
        Id::PerformanceOverlay => "Show frame rate, timings and resolution.",
    }
}

/// When a row's change takes effect.
#[must_use]
pub const fn when(id: Id) -> When {
    match id {
        Id::Quality
        | Id::Resolution
        | Id::Window
        | Id::RenderScale
        | Id::DynamicScale
        | Id::Upscaling
        | Id::AntiAliasing
        | Id::FieldOfView
        | Id::FrameCap
        | Id::DisplayRefresh
        | Id::FoliageDistance
        | Id::Particles
        | Id::HorizonFog
        | Id::DashModel
        | Id::CockpitBob
        | Id::ReduceFlashing
        | Id::Hud(_)
        | Id::LeadMarker
        | Id::VrDistance
        | Id::VrSize
        | Id::VrDashHide
        | Id::VrLayout
        | Id::VrCompassPitch
        | Id::VrCentreDrop
        | Id::VrClassic
        | Id::VrRecoil
        | Id::PerformanceOverlay => When::AtOnce,
        Id::WorldTextures
        | Id::GroundDetail
        | Id::Shadows
        | Id::BlastShadows
        | Id::WindowGlass
        | Id::CockpitLights
        | Id::TextureSize
        | Id::Dressing
        | Id::MechTextures
        | Id::CockpitMode
        | Id::WorldRenderer
        | Id::RecordFlights
        | Id::Bloom
        | Id::HeatGlow
        | Id::Shockwave => When::NextFlight,
        Id::Clouds | Id::VerticalSync | Id::Renderer | Id::TextureFilter | Id::Mips => {
            When::NextStart
        }
    }
}

/// **The lever set over a row**, as `NAME=value`: it decides the row for
/// as long as it is set, so the row is shown and cannot be changed.
#[must_use]
pub fn lever(id: Id) -> Option<String> {
    use crate::vr_hud_place as place;
    let named = |name: &str| g::lever(name).map(|v| format!("{name}={v}"));
    match id {
        Id::Quality => named(g::QUALITY_LEVER),
        Id::Clouds => named("MERCS_SKY_CLOUDS").or_else(|| named(g::QUALITY_LEVER)),
        Id::Resolution => named("MERCS_RESOLUTION"),
        Id::Window => named("MERCS_FULLSCREEN"),
        Id::VerticalSync => named("MERCS_VSYNC"),
        Id::FrameCap => named(g::FRAME_CAP_LEVER),
        Id::RenderScale => named(g::RENDER_SCALE_LEVER),
        Id::DynamicScale => named(crate::hardware::scale_dynamic::LEVER),
        Id::Upscaling => named(g::UPSCALING_LEVER),
        Id::AntiAliasing => named(g::ANTI_ALIASING_LEVER),
        Id::FieldOfView => named(g::FIELD_OF_VIEW_LEVER),
        Id::WorldTextures => named(crate::resident_world::textures::LEVER),
        Id::GroundDetail => {
            named("MERCS_TERRAIN_VARIETY").or_else(|| named("MERCS_SLOPE_MATERIALS"))
        }
        Id::Shadows => named("MERCS_SHADOWS"),
        Id::BlastShadows => named(g::BLAST_SHADOWS_LEVER),
        Id::WindowGlass => named("MERCS_WINDOWS"),
        Id::DisplayRefresh => named(g::DISPLAY_REFRESH_LEVER),
        Id::CockpitLights => named(g::COCKPIT_LIGHT_REACH_LEVER),
        Id::TextureSize => named(g::TEXTURE_SIZE_LEVER),
        Id::Dressing => named("MERCS_DRESSING"),
        Id::FoliageDistance => named(g::FOLIAGE_DISTANCE_LEVER),
        Id::Particles => named(crate::hardware::plumes_dynamic::LEVER),
        Id::MechTextures => named("MERCS_REMAKE_TEXTURES"),
        Id::HorizonFog => named(g::HORIZON_FOG_LEVER),
        Id::Bloom => named(crate::hardware::bloom::LEVER),
        Id::HeatGlow => named(crate::hardware::mech_glow::HEAT_LEVER)
            .or_else(|| named(crate::hardware::mech_glow::SHIMMER_LEVER)),
        Id::Shockwave => named(crate::shockwave::LEVER),
        Id::DashModel => named("MERCS_DASH_MODEL"),
        Id::CockpitBob => named("MERCS_COCKPIT_BOB"),
        Id::CockpitMode => named("MERCS_COCKPIT_MODE"),
        Id::ReduceFlashing => named("MERCS_REDUCE_FLASHING"),
        Id::Hud(_) | Id::LeadMarker => None,
        Id::VrDistance => named(place::DISTANCE_ENV),
        Id::VrSize => named(place::SIZE_ENV),
        Id::VrDashHide => named(place::DASH_ENV),
        Id::VrLayout => named(place::layout::LAYOUT_ENV),
        Id::VrCompassPitch => named(place::COMPASS_PITCH_ENV),
        Id::VrCentreDrop => named(place::CENTRE_DROP_ENV),
        Id::VrClassic => named(place::classic::LOCK_ENV),
        Id::VrRecoil => named(g::VR_RECOIL_LEVER),
        Id::Renderer => named("MERCS_RENDERER"),
        Id::WorldRenderer => named(g::WORLD_RENDERER_LEVER),
        Id::TextureFilter => named("MERCS_TEXTURE_FILTER"),
        Id::Mips => named(crate::hardware::image_look::MIPS_ENV),
        Id::RecordFlights => named("MERCS_RECORD_FLIGHTS"),
        Id::PerformanceOverlay => named(g::PERF_OVERLAY_LEVER),
    }
}

/// **Why a row has nothing to change** here, where it has not: it is drawn
/// greyed and the strip says this in place of its explanation.
#[must_use]
pub const fn greyed(id: Id, scene: &Scene) -> Option<&'static str> {
    match id {
        Id::DisplayRefresh | Id::CockpitLights if !scene.remade_cockpit => {
            Some("Requires a remade cockpit. Enable remade Mechs in Presentation.")
        }
        Id::RenderScale | Id::DynamicScale | Id::Upscaling if scene.classic_look => {
            Some("Classic always renders at full resolution.")
        }
        Id::WorldTextures
        | Id::GroundDetail
        | Id::Shadows
        | Id::BlastShadows
        | Id::WindowGlass
        | Id::Dressing
        | Id::FoliageDistance
        | Id::HorizonFog
        | Id::Bloom
        | Id::HeatGlow
        | Id::Shockwave
            if scene.classic_look =>
        {
            Some("Requires Enhanced visuals.")
        }
        _ => None,
    }
}

/// A row of named choices: their labels, the one in effect, and the edit
/// that takes each.
struct Choices {
    labels: Vec<String>,
    at: Option<usize>,
    take: Box<dyn Fn(usize) -> Edit>,
}

/// A choices row over values of one type.
fn choices<T, L>(
    options: &[(T, L)],
    value: T,
    set: impl Fn(&mut Graphics, T) + Copy + 'static,
) -> Choices
where
    T: Copy + PartialEq + 'static,
    L: AsRef<str>,
{
    let values: Vec<T> = options.iter().map(|option| option.0).collect();
    Choices {
        labels: options
            .iter()
            .map(|option| option.1.as_ref().to_owned())
            .collect(),
        at: values.iter().position(|v| *v == value),
        take: Box::new(move |index| {
            let value = values[index.min(values.len() - 1)];
            Box::new(move |settings: &mut Graphics| set(settings, value))
        }),
    }
}

const OFF_ON: [(bool, &str); 2] = [(false, "OFF"), (true, "ON")];

/// The row's choices, where it is a row of choices.
#[allow(clippy::too_many_lines)]
fn choices_of(id: Id, settings: &Graphics, scene: &Scene) -> Option<Choices> {
    use crate::vr_hud_place as place;
    Some(match id {
        Id::Clouds => choices(
            &[
                (g::Clouds::Low, "LOW"),
                (g::Clouds::Medium, "MEDIUM"),
                (g::Clouds::High, "HIGH"),
            ],
            settings.cloud_level(),
            |s, v| s.clouds = Some(v),
        ),
        Id::Quality => choices(
            &[
                (Some(g::Quality::Low), "LOW"),
                (Some(g::Quality::Medium), "MEDIUM"),
                (Some(g::Quality::High), "HIGH"),
                (Some(g::Quality::Max), "MAX"),
            ],
            settings.quality(),
            |s, v| {
                if let Some(level) = v {
                    s.set_quality(level);
                }
            },
        ),
        Id::Window => choices(
            &[(false, "WINDOWED"), (true, "FULLSCREEN")],
            settings.fullscreen,
            |s, v| s.fullscreen = v,
        ),
        Id::VerticalSync => choices(&OFF_ON, settings.vsync, |s, v| s.vsync = v),
        Id::FrameCap => {
            let labels: Vec<(u16, String)> = g::FRAME_CAPS
                .iter()
                .map(|&cap| {
                    (
                        cap,
                        if cap == 0 {
                            "OFF".to_owned()
                        } else {
                            cap.to_string()
                        },
                    )
                })
                .collect();
            choices(&labels, settings.frame_cap, |s, v| s.frame_cap = v)
        }
        Id::DynamicScale => {
            let floors: Vec<(u8, String)> = g::DYNAMIC_SCALE_FLOORS
                .iter()
                .map(|&floor| {
                    (
                        floor,
                        if floor == 0 {
                            "OFF".to_owned()
                        } else {
                            format!("{floor}%")
                        },
                    )
                })
                .collect();
            choices(&floors, settings.dynamic_scale, |s, v| s.dynamic_scale = v)
        }
        Id::Upscaling => choices(
            &[(g::Upscaling::Linear, "LINEAR"), (g::Upscaling::Fsr, "FSR")],
            settings.upscaling,
            |s, v| s.upscaling = v,
        ),
        Id::AntiAliasing => choices(
            &[
                (g::AntiAliasing::Off, "OFF"),
                (g::AntiAliasing::Smaa, "SMAA"),
            ],
            settings.anti_aliasing,
            |s, v| s.anti_aliasing = v,
        ),
        Id::WorldTextures => choices(
            &[(false, "ORIGINAL"), (true, "REMADE")],
            settings.world_textures.remade(scene.shipped),
            |s, v| {
                s.world_textures = if v {
                    g::WorldTextures::Remade
                } else {
                    g::WorldTextures::Original
                };
            },
        ),
        Id::GroundDetail => choices(&OFF_ON, settings.ground_detail, |s, v| s.ground_detail = v),
        Id::Shadows => choices(
            &[
                (g::Shadows::Off, "OFF"),
                (g::Shadows::Near, "NEAR"),
                (g::Shadows::Full, "FULL"),
            ],
            settings.shadows,
            |s, v| s.shadows = v,
        ),
        Id::BlastShadows => choices(
            &[(g::BlastShadows::Off, "OFF"), (g::BlastShadows::On, "ON")],
            settings.blast_shadows,
            |s, v| s.blast_shadows = v,
        ),
        Id::WindowGlass => choices(&OFF_ON, settings.window_glass, |s, v| s.window_glass = v),
        Id::DisplayRefresh => choices(
            &[
                (g::DisplayRefresh::Hz20, "20 HZ"),
                (g::DisplayRefresh::Hz30, "30 HZ"),
                (g::DisplayRefresh::Hz60, "60 HZ"),
                (g::DisplayRefresh::Frame, "EVERY FRAME"),
            ],
            settings.display_refresh,
            |s, v| s.display_refresh = v,
        ),
        Id::CockpitLights => choices(
            &[
                (g::CockpitLights::Shortest, "SHORTEST"),
                (g::CockpitLights::Shorter, "SHORTER"),
                (g::CockpitLights::Full, "FULL"),
            ],
            settings.cockpit_lights,
            |s, v| s.cockpit_lights = v,
        ),
        Id::TextureSize => choices(
            &[
                (g::TextureSize::S512, "512"),
                (g::TextureSize::S1024, "1024"),
                (g::TextureSize::S2048, "2048"),
            ],
            settings.texture_size,
            |s, v| s.texture_size = v,
        ),
        Id::Dressing => choices(
            &[(0u8, "OFF"), (25, "25%"), (50, "50%"), (100, "FULL")],
            if settings.dressing {
                settings.dressing_density.clamp(1, 100)
            } else {
                0
            },
            |s, v| {
                s.dressing = v > 0;
                if v > 0 {
                    s.dressing_density = v;
                }
            },
        ),
        Id::Particles => choices(
            &[
                (g::ParticleResolution::Full, "FULL"),
                (g::ParticleResolution::Half, "HALF"),
                (g::ParticleResolution::Dynamic, "DYNAMIC"),
            ],
            settings.particle_resolution,
            |s, v| s.particle_resolution = v,
        ),
        Id::MechTextures => choices(
            &[
                (g::MechTextures::Standard, "1024"),
                (g::MechTextures::Full, "2048"),
            ],
            settings.mech_textures,
            |s, v| s.mech_textures = v,
        ),
        Id::HorizonFog => choices(&OFF_ON, settings.horizon_fog, |s, v| s.horizon_fog = v),
        Id::Bloom => choices(&OFF_ON, settings.bloom, |s, v| s.bloom = v),
        Id::HeatGlow => choices(&OFF_ON, settings.heat_glow, |s, v| s.heat_glow = v),
        Id::Shockwave => choices(&OFF_ON, settings.shockwave, |s, v| s.shockwave = v),
        Id::DashModel => choices(
            &[
                (g::DashModel::Model, "3D MODEL"),
                (g::DashModel::Silhouettes, "SILHOUETTES"),
            ],
            settings.dash_model,
            |s, v| s.dash_model = v,
        ),
        Id::CockpitBob => {
            let bobs: Vec<(u8, String)> = g::COCKPIT_BOBS
                .iter()
                .map(|&b| {
                    (
                        b,
                        if b == 0 {
                            "OFF".to_owned()
                        } else {
                            format!("{b}%")
                        },
                    )
                })
                .collect();
            choices(&bobs, settings.cockpit_bob, |s, v| s.cockpit_bob = v)
        }
        Id::CockpitMode => choices(
            &[
                (g::CockpitMode::Active, "ACTIVE"),
                (g::CockpitMode::Quiet, "QUIET"),
            ],
            settings.cockpit_mode,
            |s, v| s.cockpit_mode = v,
        ),
        Id::ReduceFlashing => choices(&OFF_ON, settings.reduce_flashing, |s, v| {
            s.reduce_flashing = v;
        }),
        Id::Hud(element) => choices(&OFF_ON, settings.hud_elements.on(element), move |s, v| {
            *s.hud_elements.switch(element) = v;
        }),
        Id::LeadMarker => choices(&OFF_ON, settings.hud_elements.lead, |s, v| {
            s.hud_elements.lead = v;
        }),
        Id::VrDistance => {
            let distances: Vec<(u16, String)> = place::DISTANCES_CM
                .iter()
                .map(|&d| (d, format!("{} M", f32::from(d) / 100.0)))
                .collect();
            choices(&distances, settings.vr_hud.distance_cm, |s, v| {
                s.vr_hud.distance_cm = v;
            })
        }
        Id::VrSize => {
            let sizes: Vec<(u8, String)> = place::SIZES_DEGREES
                .iter()
                .map(|&d| (d, format!("{d}\u{00b0}")))
                .collect();
            choices(&sizes, settings.vr_hud.size_degrees, |s, v| {
                s.vr_hud.size_degrees = v;
            })
        }
        Id::VrDashHide => choices(
            &[(false, "KEPT"), (true, "HIDDEN")],
            settings.vr_hud.dash_hide,
            |s, v| s.vr_hud.dash_hide = v,
        ),
        Id::VrLayout => {
            let layouts: Vec<(place::layout::Layout, &str)> = place::layout::Layout::ALL
                .iter()
                .map(|l| (*l, l.button()))
                .collect();
            choices(&layouts, settings.vr_hud.layout, |s, v| s.vr_hud.layout = v)
        }
        Id::VrCompassPitch => {
            let pitches: Vec<(u8, String)> = place::COMPASS_PITCHES
                .iter()
                .map(|&d| (d, format!("{d}\u{00b0}")))
                .collect();
            choices(&pitches, settings.vr_hud.compass_pitch, |s, v| {
                s.vr_hud.compass_pitch = v;
            })
        }
        Id::VrCentreDrop => {
            let drops: Vec<(Option<u8>, String)> = place::CENTRE_DROPS
                .iter()
                .map(|&d| {
                    (
                        d,
                        d.map_or_else(|| "EYES".to_owned(), |d| format!("{d}\u{00b0}")),
                    )
                })
                .collect();
            choices(&drops, settings.vr_hud.centre_drop, |s, v| {
                s.vr_hud.centre_drop = v;
            })
        }
        Id::VrClassic => {
            let locks: Vec<(place::classic::Lock, &str)> = place::classic::Lock::ALL
                .iter()
                .map(|l| (*l, l.button()))
                .collect();
            choices(&locks, settings.vr_hud.classic, |s, v| s.vr_hud.classic = v)
        }
        Id::VrRecoil => choices(&OFF_ON, settings.vr_recoil, |s, v| s.vr_recoil = v),
        Id::Renderer => choices(
            &[
                (g::Renderer::Hardware, "HARDWARE"),
                (g::Renderer::Software, "SOFTWARE"),
            ],
            settings.renderer,
            |s, v| s.renderer = v,
        ),
        Id::WorldRenderer => choices(
            &[
                (g::WorldRenderer::Gpu, "GPU"),
                (g::WorldRenderer::Cpu, "CPU"),
            ],
            settings.world_renderer,
            Graphics::choose_world_renderer,
        ),
        Id::TextureFilter => choices(
            &[
                (g::Filter::Linear, "LINEAR"),
                (g::Filter::Nearest, "NEAREST"),
            ],
            settings.texture_filter,
            |s, v| s.texture_filter = v,
        ),
        Id::Mips => choices(
            &[(g::TextureMips::Off, "OFF"), (g::TextureMips::On, "ON")],
            settings.texture_mips,
            |s, v| s.texture_mips = v,
        ),
        Id::RecordFlights => choices(&OFF_ON, settings.record_flights, |s, v| {
            s.record_flights = v;
        }),
        Id::PerformanceOverlay => choices(&OFF_ON, settings.performance_overlay, |s, v| {
            s.performance_overlay = v;
        }),
        Id::Resolution | Id::RenderScale | Id::FieldOfView | Id::FoliageDistance => return None,
    })
}

/// **The render scale's stops**, percent: what Enter steps through, the
/// levels' suggestions among them.
pub const RENDER_SCALE_STOPS: [u8; 4] = [50, 67, 80, 100];

/// **The foliage distance's stops**, percent: what Enter steps through,
/// the levels' suggestions and the reach as first built among them.
pub const FOLIAGE_DISTANCE_STOPS: [u16; 7] = [30, 75, 100, 150, 200, 300, 400];

/// The foliage distance on its track: the row's steps of
/// [`g::FOLIAGE_DISTANCE_STEP`] percent.
#[allow(clippy::cast_possible_truncation)]
const fn foliage_stop(percent: u16) -> u8 {
    (percent / g::FOLIAGE_DISTANCE_STEP) as u8
}

/// A track row: its range, its default, its value and its words.
fn track_of(id: Id, settings: &Graphics, scene: &Scene) -> Option<(u8, u8, u8, u8, String)> {
    match id {
        Id::FoliageDistance => {
            let (low, high) = g::FOLIAGE_DISTANCE_RANGE;
            let value = settings.foliage_distance_in_effect();
            // The mark: what the level the rows make suggests.
            let mark = settings
                .quality()
                .unwrap_or(g::Quality::High)
                .foliage_distance();
            Some((
                foliage_stop(low),
                foliage_stop(high),
                foliage_stop(mark),
                foliage_stop(value),
                g::foliage_distance_words(value),
            ))
        }
        Id::RenderScale => {
            let (low, high) = g::RENDER_SCALE_RANGE;
            let value = settings.render_scale.clamp(low, high);
            Some((
                low,
                high,
                g::RENDER_SCALE_DEFAULT,
                value,
                g::render_scale_words(value, scene.frame),
            ))
        }
        Id::FieldOfView => {
            let (low, high) = g::FIELD_OF_VIEW_RANGE;
            let value = settings.field_of_view.clamp(low, high);
            Some((
                low,
                high,
                g::FIELD_OF_VIEW_DEFAULT,
                value,
                g::field_of_view_words(value, scene.frame.0 as f32 / scene.frame.1.max(1) as f32),
            ))
        }
        _ => None,
    }
}

/// The resolution `by` steps along the list from `value`; a size set by
/// hand in the file steps to its neighbour.
fn resolution_step(value: (u32, u32), by: i32) -> Option<(u32, u32)> {
    let list = &g::RESOLUTIONS;
    let index = match list.iter().position(|r| *r == value) {
        Some(i) => i as i32 + by,
        None => list
            .iter()
            .position(|r| r.0 * r.1 >= value.0 * value.1)
            .map_or(list.len() as i32 - 1, |i| i as i32 - i32::from(by < 0)),
    };
    usize::try_from(index)
        .ok()
        .and_then(|i| list.get(i).copied())
        .filter(|next| *next != value)
}

/// **What a row shows now.**
#[must_use]
pub fn control(id: Id, settings: &Graphics, scene: &Scene) -> Control {
    if let Some(row) = choices_of(id, settings, scene) {
        return Control::Choices {
            labels: row.labels,
            at: row.at,
        };
    }
    if let Some((low, high, mark, value, words)) = track_of(id, settings, scene) {
        return Control::Track {
            low,
            high,
            mark,
            value,
            words,
        };
    }
    let value = settings.resolution;
    Control::Steps {
        words: format!("{} \u{00d7} {}", value.0, value.1),
        lower: resolution_step(value, -1).is_some(),
        higher: resolution_step(value, 1).is_some(),
    }
}

/// **The edit a change makes**, none where it changes nothing: a choice
/// already in effect, a step past an end.
#[must_use]
pub fn edit(id: Id, change: Change, settings: &Graphics, scene: &Scene) -> Option<Edit> {
    if let Some(row) = choices_of(id, settings, scene) {
        let count = row.labels.len();
        let next = match change {
            Change::Choose(index) => index,
            Change::Number(_) => return None,
            // A value that is none of the choices steps onto the first or
            // the last of them.
            Change::Step(by) => match row.at {
                Some(at) => (at as i32 + i32::from(by)).clamp(0, count as i32 - 1) as usize,
                None if by < 0 => 0,
                None => count - 1,
            },
            Change::Forward => row.at.map_or(0, |at| (at + 1) % count),
        };
        return (next < count && Some(next) != row.at).then(|| (row.take)(next));
    }
    if let Some((low, high, _, value, _)) = track_of(id, settings, scene) {
        let next = match change {
            Change::Number(number) => number.clamp(low, high),
            Change::Step(by) => value.saturating_add_signed(by).clamp(low, high),
            Change::Forward if id == Id::FieldOfView => g::next_field_of_view(value),
            Change::Forward if id == Id::FoliageDistance => FOLIAGE_DISTANCE_STOPS
                .into_iter()
                .map(foliage_stop)
                .find(|stop| *stop > value)
                .unwrap_or(foliage_stop(FOLIAGE_DISTANCE_STOPS[0])),
            Change::Forward => RENDER_SCALE_STOPS
                .into_iter()
                .find(|stop| *stop > value)
                .unwrap_or(RENDER_SCALE_STOPS[0])
                .clamp(low, high),
            Change::Choose(_) => return None,
        };
        return (next != value).then(|| -> Edit {
            match id {
                Id::FieldOfView => Box::new(move |s| s.field_of_view = next),
                Id::FoliageDistance => Box::new(move |s| {
                    s.foliage_distance = u16::from(next) * g::FOLIAGE_DISTANCE_STEP;
                }),
                _ => Box::new(move |s| s.render_scale = next),
            }
        });
    }
    let next = match change {
        Change::Step(by) => resolution_step(settings.resolution, i32::from(by.signum()))?,
        Change::Forward => resolution_step(settings.resolution, 1)?,
        Change::Choose(index) if id == Id::Resolution => *g::RESOLUTIONS.get(index)?,
        Change::Choose(_) | Change::Number(_) => return None,
    };
    (next != settings.resolution).then(|| -> Edit { Box::new(move |s| s.resolution = next) })
}

/// **The settings a flight's menu shows**: the file's where an interactive
/// start read it; otherwise (a self-test, a review) the defaults with the
/// two things such a run still holds for itself, the headset HUD's place
/// (`vr_hud_place`) and the field of view.
#[must_use]
pub fn shown() -> Graphics {
    if g::is_active() {
        return g::current();
    }
    Graphics {
        vr_hud: crate::vr_hud_place::saved(),
        field_of_view: g::field_of_view_setting(),
        ..Graphics::default()
    }
}

/// The self-test's stills of the mission menu show its rows as a flight
/// has them ([`show_as_played`]).
static AS_PLAYED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// **Draw the rows as a game played has them**, for the self-test's stills
/// of the mission menu: a self-test reads no settings file, so its rows
/// would all be greyed, which is not the page a player sees. Nothing takes
/// a row while the stills are drawn.
pub fn show_as_played(on: bool) {
    AS_PLAYED.store(on, std::sync::atomic::Ordering::Relaxed);
}

/// **Whether a row can change in this run**: any row where the settings
/// file was read; in a run that never read it, only the rows the run holds
/// for itself ([`shown`]).
#[must_use]
pub fn changes_here(id: Id) -> bool {
    g::is_active()
        || AS_PLAYED.load(std::sync::atomic::Ordering::Relaxed)
        || matches!(
            id,
            Id::FieldOfView
                | Id::VrDistance
                | Id::VrSize
                | Id::VrDashHide
                | Id::VrLayout
                | Id::VrCompassPitch
                | Id::VrCentreDrop
                | Id::VrClassic
        )
}

/// **Make an edit from a flight's menu**: the headset HUD's place and the
/// field of view through their own setters, which hold them for a run
/// that never read the file and say what they did; the rest into the file,
/// where there is one to keep it.
pub fn apply(edit: Edit) {
    let before = shown();
    let mut after = before;
    edit(&mut after);
    if after == before {
        return;
    }
    if after.vr_hud != before.vr_hud {
        crate::vr_hud_place::set(after.vr_hud);
    }
    if after.field_of_view != before.field_of_view {
        g::set_field_of_view(after.field_of_view);
    }
    if g::is_active()
        && let Err(error) = g::change(move |settings| {
            *settings = Graphics {
                vr_hud: settings.vr_hud,
                field_of_view: settings.field_of_view,
                ..after
            };
        })
    {
        eprintln!("graphics: {error}");
    }
}

/// An entry of a tab: a heading over the rows that follow it, or a row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Entry {
    Heading(&'static str),
    Row(Id),
}

/// **The Graphics page's tabs**, in order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PageTab {
    Display,
    Quality,
    Cockpit,
    Hud,
    Vr,
    Advanced,
}

impl PageTab {
    pub const ALL: [Self; 6] = [
        Self::Display,
        Self::Quality,
        Self::Cockpit,
        Self::Hud,
        Self::Vr,
        Self::Advanced,
    ];

    /// The tab's name on the strip.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Display => "DISPLAY",
            Self::Quality => "QUALITY",
            Self::Cockpit => "COCKPIT",
            Self::Hud => "HUD",
            Self::Vr => "VR",
            Self::Advanced => "ADVANCED",
        }
    }

    /// What the strip under the rows says while no row is pointed at.
    #[must_use]
    pub const fn about(self) -> &'static str {
        match self {
            Self::Display => "Display settings apply to all careers on this device.",
            Self::Quality => "Choose a preset or adjust individual settings.",
            Self::Cockpit => "Cockpit displays and movement.",
            Self::Hud => "Choose which HUD panels to show.",
            Self::Vr => "Position the HUD in your headset.",
            Self::Advanced => "Renderer and texture filtering.",
        }
    }

    /// The tab's rows and the headings over them.
    #[must_use]
    pub const fn entries(self) -> &'static [Entry] {
        use Entry::{Heading, Row};
        match self {
            Self::Display => &[
                Row(Id::Resolution),
                Row(Id::Window),
                Row(Id::VerticalSync),
                Row(Id::FrameCap),
                Row(Id::RenderScale),
                Row(Id::DynamicScale),
                Row(Id::Upscaling),
                Row(Id::AntiAliasing),
                Row(Id::Particles),
                Row(Id::Bloom),
                Row(Id::HeatGlow),
                Row(Id::Shockwave),
                Row(Id::FieldOfView),
                Row(Id::PerformanceOverlay),
            ],
            Self::Quality => &[
                Row(Id::Quality),
                Row(Id::Clouds),
                Row(Id::WorldTextures),
                Row(Id::GroundDetail),
                Row(Id::Shadows),
                Row(Id::BlastShadows),
                Row(Id::WindowGlass),
                Row(Id::DisplayRefresh),
                Row(Id::CockpitLights),
                Heading("Yours to set at any level"),
                Row(Id::TextureSize),
                Row(Id::Dressing),
                Row(Id::FoliageDistance),
                Row(Id::MechTextures),
                Row(Id::HorizonFog),
            ],
            Self::Cockpit => &[
                Row(Id::DashModel),
                Row(Id::CockpitBob),
                Row(Id::CockpitMode),
                Row(Id::ReduceFlashing),
            ],
            Self::Hud => &[
                Row(Id::Hud(Element::Lance)),
                Row(Id::Hud(Element::Compass)),
                Row(Id::Hud(Element::Centre)),
                Row(Id::Hud(Element::Target)),
                Row(Id::Hud(Element::Own)),
                Row(Id::Hud(Element::Weapons)),
                Row(Id::Hud(Element::Console)),
                Row(Id::LeadMarker),
            ],
            Self::Vr => &[
                Row(Id::VrDistance),
                Row(Id::VrSize),
                Row(Id::VrLayout),
                Row(Id::VrCompassPitch),
                Row(Id::VrCentreDrop),
                Row(Id::VrDashHide),
                Row(Id::VrClassic),
                Row(Id::VrRecoil),
            ],
            Self::Advanced => &[
                Row(Id::Renderer),
                Row(Id::WorldRenderer),
                Row(Id::TextureFilter),
                Row(Id::Mips),
                Row(Id::RecordFlights),
            ],
        }
    }
}

/// **The strip's words for a row**: why it is greyed or which lever decides
/// it, else its explanation, and then when a change takes effect.
#[must_use]
pub fn strip(id: Id, scene: &Scene) -> String {
    if let Some(why) = greyed(id, scene) {
        return why.to_owned();
    }
    if let Some(lever) = lever(id) {
        return format!("Set by {lever}. {}", note(id));
    }
    format!("{} {}", note(id), when(id).words())
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCENE: Scene = Scene {
        remade_cockpit: true,
        classic_look: false,
        shipped: true,
        frame: (1920, 1080),
    };

    fn every_row() -> Vec<Id> {
        PageTab::ALL
            .iter()
            .flat_map(|tab| tab.entries())
            .filter_map(|entry| match entry {
                Entry::Row(id) => Some(*id),
                Entry::Heading(_) => None,
            })
            .collect()
    }

    /// Every setting of the page is on one tab and no other, and no tab is
    /// longer than a screen holds without scrolling.
    #[test]
    fn the_page_holds_every_row_once() {
        let rows = every_row();
        for (index, row) in rows.iter().enumerate() {
            assert!(!rows[..index].contains(row), "{row:?} is on the page twice");
        }
        assert_eq!(
            rows.len(),
            53,
            "the cloud profile and the rows the page had before the tabs, the foliage's distance, the frame rate cap, \
             the performance overlay, the dynamic scale, the headset's recoil, the bloom, the \
             heat glow and the shockwave"
        );
        for tab in PageTab::ALL {
            assert!(
                tab.entries().len() <= 15,
                "{} holds {} entries",
                tab.name(),
                tab.entries().len()
            );
        }
    }

    /// A label stays short, since it shares its line with the choices, and
    /// notes stay concise at smaller resolutions.
    #[test]
    fn the_labels_are_short_and_the_notes_brief() {
        for row in every_row() {
            assert!(label(row).len() <= 22, "{:?}: {}", row, label(row));
            assert!(
                (1..=72).contains(&note(row).chars().count()),
                "{:?}: {} characters",
                row,
                note(row).len()
            );
            assert!(note(row).ends_with('.'), "{row:?}");
        }
    }

    /// Each row shows the default settings' value among its choices, and
    /// taking each choice in turn gives that choice back.
    #[test]
    fn a_choice_taken_is_the_choice_shown() {
        for row in every_row() {
            let settings = Graphics::default();
            let Control::Choices { labels, at } = control(row, &settings, &SCENE) else {
                continue;
            };
            assert!(at.is_some(), "{row:?} shows none of its choices by default");
            for (index, label) in labels.iter().enumerate() {
                let mut changed = settings;
                if let Some(edit) = edit(row, Change::Choose(index), &settings, &SCENE) {
                    edit(&mut changed);
                } else {
                    assert_eq!(
                        at,
                        Some(index),
                        "{row:?}: only the one in effect is no edit"
                    );
                }
                let Control::Choices { at: now, .. } = control(row, &changed, &SCENE) else {
                    panic!("{row:?} stopped being choices");
                };
                assert_eq!(now, Some(index), "{row:?} choice {label}");
            }
        }
    }

    /// Left and right stop at the ends; Enter goes round.
    #[test]
    fn steps_hold_at_the_ends_and_enter_goes_round() {
        let mut settings = Graphics::default();
        // Shadows: OFF, NEAR, FULL, the default the last.
        assert!(edit(Id::Shadows, Change::Step(1), &settings, &SCENE).is_none());
        edit(Id::Shadows, Change::Step(-1), &settings, &SCENE).unwrap()(&mut settings);
        assert_eq!(settings.shadows, g::Shadows::Near);
        edit(Id::Shadows, Change::Step(-1), &settings, &SCENE).unwrap()(&mut settings);
        assert_eq!(settings.shadows, g::Shadows::Off);
        assert!(edit(Id::Shadows, Change::Step(-1), &settings, &SCENE).is_none());
        settings.shadows = g::Shadows::Full;
        edit(Id::Shadows, Change::Forward, &settings, &SCENE).unwrap()(&mut settings);
        assert_eq!(settings.shadows, g::Shadows::Off);
        // The render scale: a percent a step, Enter to its next stop and
        // round, a click's number held inside the range.
        let mut settings = Graphics::default();
        assert!(edit(Id::RenderScale, Change::Step(1), &settings, &SCENE).is_none());
        edit(Id::RenderScale, Change::Step(-1), &settings, &SCENE).unwrap()(&mut settings);
        assert_eq!(settings.render_scale, 99);
        edit(Id::RenderScale, Change::Forward, &settings, &SCENE).unwrap()(&mut settings);
        assert_eq!(settings.render_scale, 100);
        edit(Id::RenderScale, Change::Forward, &settings, &SCENE).unwrap()(&mut settings);
        assert_eq!(settings.render_scale, 50);
        edit(Id::RenderScale, Change::Forward, &settings, &SCENE).unwrap()(&mut settings);
        assert_eq!(settings.render_scale, 67);
        edit(Id::RenderScale, Change::Number(10), &settings, &SCENE).unwrap()(&mut settings);
        assert_eq!(settings.render_scale, g::RENDER_SCALE_RANGE.0);
        // The field of view: Enter to the next multiple of five.
        let mut settings = Graphics::default();
        edit(Id::FieldOfView, Change::Forward, &settings, &SCENE).unwrap()(&mut settings);
        assert_eq!(settings.field_of_view, 65);
        // The resolution steps along its list and stops at its ends.
        let mut settings = Graphics::default();
        assert!(edit(Id::Resolution, Change::Step(-1), &settings, &SCENE).is_none());
        edit(Id::Resolution, Change::Step(1), &settings, &SCENE).unwrap()(&mut settings);
        assert_eq!(settings.resolution, g::RESOLUTIONS[1]);
    }

    #[test]
    fn launcher_resolution_choices_use_the_same_sizes_as_the_stepper() {
        let mut settings = Graphics {
            resolution: (1366, 768),
            ..Graphics::default()
        };
        for (i, size) in g::RESOLUTIONS.into_iter().enumerate() {
            edit(Id::Resolution, Change::Choose(i), &settings, &SCENE).unwrap()(&mut settings);
            assert_eq!(settings.resolution, size);
            assert!(edit(Id::Resolution, Change::Choose(i), &settings, &SCENE).is_none());
        }
        assert!(
            edit(
                Id::Resolution,
                Change::Choose(usize::MAX),
                &settings,
                &SCENE
            )
            .is_none()
        );
    }

    /// The level's row lights the level the rows make, none once a row is
    /// changed by hand, and choosing a level sets its rows again.
    #[test]
    fn a_row_changed_by_hand_lights_no_level() {
        let mut settings = Graphics::default();
        let lit = |settings: &Graphics| match control(Id::Quality, settings, &SCENE) {
            Control::Choices { at, .. } => at,
            other => panic!("{other:?}"),
        };
        assert_eq!(lit(&settings), Some(2), "a fresh install is High");
        edit(Id::WindowGlass, Change::Choose(0), &settings, &SCENE).unwrap()(&mut settings);
        assert_eq!(lit(&settings), None);
        // Left from no level is the first, right the last.
        let mut low = settings;
        edit(Id::Quality, Change::Step(-1), &settings, &SCENE).unwrap()(&mut low);
        assert_eq!(low.quality(), Some(g::Quality::Low));
        assert_eq!(low.cloud_level(), g::Clouds::Low);
        edit(Id::Clouds, Change::Choose(1), &low, &SCENE).unwrap()(&mut low);
        assert_eq!(low.cloud_level(), g::Clouds::Medium);
        low.set_quality(g::Quality::High);
        if !cfg!(target_os = "android") {
            assert_eq!(low.cloud_level(), g::Clouds::High);
        }
        low.set_quality(g::Quality::Low);
        assert_eq!(low.render_scale, g::Quality::Low.render_scale());
        assert_eq!(low.texture_size, g::TextureSize::S512);
        edit(Id::Quality, Change::Step(1), &settings, &SCENE).unwrap()(&mut settings);
        assert_eq!(settings.quality(), Some(g::Quality::Max));
    }

    /// A row with nothing to change says why, and its explanation ends
    /// with when it applies.
    #[test]
    fn the_strip_says_why_or_what_and_when() {
        let archive = Scene {
            remade_cockpit: false,
            ..SCENE
        };
        assert!(strip(Id::DisplayRefresh, &archive).contains("remade cockpit"));
        assert!(greyed(Id::DisplayRefresh, &SCENE).is_none());
        let classic = Scene {
            classic_look: true,
            ..SCENE
        };
        assert!(greyed(Id::RenderScale, &classic).is_some());
        assert!(
            greyed(Id::AntiAliasing, &classic).is_none(),
            "SMAA under Classic too"
        );
        assert!(greyed(Id::Shadows, &classic).is_some());
        assert!(strip(Id::Shadows, &SCENE).ends_with("Next flight."));
        assert!(strip(Id::Mips, &SCENE).ends_with("Restart required."));
        assert!(strip(Id::AntiAliasing, &SCENE).ends_with("Applies at once."));
    }
}
