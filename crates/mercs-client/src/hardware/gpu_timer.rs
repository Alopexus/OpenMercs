//! **Per-pass GPU timers for the profile** (`MERCS_SELFTEST_PROFILE`), task
//! B1 of [the Enhanced world and VR plan](../../../../docs/PLAN_ENHANCED_WORLD_AND_VR.md).
//!
//! The profile timed the CPU's phases and the GPU only as one wait. This
//! module splits the GPU's frame by what it draws, with `wgpu` timestamp
//! queries written at the edges of every submission the frame makes and,
//! inside the world's render pass, wherever the command it replays changes
//! kind (the world's fans, a remade Mech, the cockpit interior's opaque
//! parts, its glass, its glow cards). Every interval between the frame's
//! first timestamp and its last is charged to exactly one row, so **the rows
//! sum to the frame's span by construction**; what makes the sum mean
//! something is a second run at `MERCS_SELFTEST_PROFILE_GPU=frame`, which
//! writes no timestamp but the frame's two ends and measures the span alone.
//!
//! **The hold.** The device submits as the CPU composes, so between two
//! submissions the GPU can sit idle waiting for the CPU, and a gap would then
//! measure the CPU. With the hold on (the default), every frame begins with
//! a calibrated load drawn into a target of its own, longer than the CPU
//! takes to record the frame, so the frame's submissions queue behind it and
//! run back to back: a gap is then only GPU work outside any pass, which is
//! the queue's writes (the fans' vertices, the screens' pixels, the HUD's
//! layer) and the driver's own, and it is charged to the uploads of the
//! submission it precedes. A frame whose recording outlasted its hold is
//! counted as starved and left out. The hold's GPU time lands in the
//! device's wait, so with it on the CPU's `device` phase and the whole-frame
//! times are not the frame's; take those from a run with
//! `MERCS_SELFTEST_PROFILE_HOLD=0`, whose gaps are one row, `between`.
//!
//! **Nothing here changes a pixel.** The features are asked for only when
//! the profile is, timestamps write no image, and the hold draws into its own
//! texture. An adapter without timestamp queries inside encoders gets none of
//! it and the profile is what it was; one without them inside passes gets
//! the world's pass as one row.
//!
//! On Vulkan `wgpu` writes every timestamp at the bottom of the pipe, so an
//! edge inside a render pass falls when the draws before it have finished,
//! and two draws that overlap on the GPU share their overlap with whichever
//! row's edge comes first. A row inside the world's pass is therefore good to
//! the overlap of one draw; the submissions' edges are exact.
//!
//! **In a flight** (N08 of [the next-phase plan](../../../../docs/PLAN_ENHANCED_WORLD_NEXT_PHASE.md)),
//! `MERCS_GPU_TIMERS=parts` (or `frame`) writes the same timestamps in the
//! window's own loop, a headset's included, where the profile's wait for the
//! device would change the pacing it is there to measure. So a flight never
//! waits: each frame's timestamps go into one of [`RING`] query sets, are
//! resolved and mapped as the frame ends, and are read a frame or more later
//! once the device says the map is done ([`Hardware::gpu_timer_flight_end`]).
//! A frame that finds every set still in flight is not timed and is counted
//! lost. **The hold is off in a flight**: a gap between two submissions is
//! the GPU idle while the CPU records, with the queue's writes, and is the
//! `between` row; what the GPU spent on the frame is the span less it
//! ([`Timed::busy`]). Every interval is also tagged with the eye whose
//! rectangle the pass drew (a stereo frame's two halves; the rest is the
//! frame's), so a headset frame's duplicated work shows per eye. The window
//! mirror, the eyes' copy into the runtime's swapchain and the panels have
//! rows of their own. The rows go into the VR frame trace (`vr_trace`) and a
//! line in the log every five seconds.

use crate::hardware::pipeline_cache::CachedPipelines as _;
use std::cell::{Cell, RefCell};
use std::sync::Arc;
use std::sync::atomic::{AtomicU8, Ordering};
use std::time::{Duration, Instant};

use super::{Command, Gpu, Hardware, Tail};

/// `MERCS_SELFTEST_PROFILE_GPU`: `parts` (the default when the profile
/// runs), `frame` (the frame's span alone, the independent measurement the
/// parts are held to) or `off` (no queries, the profile as it was).
pub const LEVEL_ENV: &str = "MERCS_SELFTEST_PROFILE_GPU";
/// `MERCS_SELFTEST_PROFILE_HOLD=0` turns the hold off; see the module.
pub const HOLD_ENV: &str = "MERCS_SELFTEST_PROFILE_HOLD";
/// `MERCS_SELFTEST_PROFILE_CSV=<file>`: every frame's rows, one line each.
pub const CSV_ENV: &str = "MERCS_SELFTEST_PROFILE_CSV";
const PROFILE_ENV: &str = "MERCS_SELFTEST_PROFILE";
/// `MERCS_GPU_TIMERS`: `parts` (also `1` or `on`), `frame`, or unset/`off`:
/// the timers in a flight's own loop, read back without waiting (N08). The
/// profile's lever wins where both are set.
pub const FLIGHT_ENV: &str = "MERCS_GPU_TIMERS";
/// **`MERCS_WORLD_TIMERS=kinds`** (lane city-gpu): the resident world's
/// faces timed by kind ([`Part::WorldMaterial`] and the three after it), a
/// timestamp wherever a piece's kind differs from the last's. Off (the
/// default) they are the world's row as before. Timestamps change no pixel,
/// but each one inside the pass costs the GPU a little: compare a run with
/// it against a run with it, never against one without.
pub const WORLD_KINDS_ENV: &str = "MERCS_WORLD_TIMERS";

/// Whether [`WORLD_KINDS_ENV`] asks for the faces by kind (read once).
#[must_use]
pub fn world_kinds() -> bool {
    static ASKED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ASKED.get_or_init(|| {
        std::env::var(WORLD_KINDS_ENV).is_ok_and(|v| v.trim().eq_ignore_ascii_case("kinds"))
    })
}

/// Queries a frame can write: `wgpu`'s largest query set.
const CAPACITY: u32 = wgpu::QUERY_SET_MAX_QUERIES;
/// Query sets a flight cycles through: frames whose timestamps may be in
/// flight at once.
const RING: usize = 4;
/// How often a flight's line is printed.
const FLIGHT_REPORT_EVERY: Duration = Duration::from_secs(5);
/// The eye tag of an interval that is not one eye's: the frame's own work
/// (the HUD's tail, the mirror, the copies), or a frame of one view.
pub const FRAME_WIDE: u8 = 2;
/// The hold's target, square, texels a side.
const HOLD_SIDE: u32 = 1024;
/// The hold's first size, in full-target triangles, before it is calibrated.
const HOLD_FIRST: u32 = 32;
/// How much longer than the CPU's recording the hold is made, and the least
/// it is, in milliseconds.
const HOLD_MARGIN: f64 = 1.5;
const HOLD_FLOOR_MS: f64 = 3.0;

/// How much the timers write.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    /// Nothing; the profile as it was.
    Off,
    /// The frame's two ends only.
    Frame,
    /// Every submission's edges and the world pass's changes of kind.
    Parts,
    /// **Every submission's edges and none inside a pass** (`submissions`):
    /// the GPU's busy time apart from its waits for the CPU, with the half
    /// plumes' passes a row of their own, and nothing a broken pass loses.
    /// What the particles' Dynamic resolution judges by (`plumes_dynamic`).
    Submissions,
}

impl Level {
    /// The lever: the profile's while it runs, and otherwise the flight's
    /// ([`FLIGHT_ENV`]), `Off` unless that is set.
    #[must_use]
    pub fn from_env() -> Self {
        if std::env::var_os(PROFILE_ENV).is_some() {
            return Self::choose(std::env::var(LEVEL_ENV).ok().as_deref());
        }
        Self::flight(std::env::var(FLIGHT_ENV).ok().as_deref())
    }

    /// The flight's lever: off unless it names a level.
    fn flight(value: Option<&str>) -> Self {
        match value.map(str::trim) {
            None | Some("") => Self::Off,
            Some(v) => Self::choose(Some(v)),
        }
    }

    fn choose(value: Option<&str>) -> Self {
        match value.map(str::trim) {
            Some(v) if v.eq_ignore_ascii_case("off") || v == "0" => Self::Off,
            Some(v) if v.eq_ignore_ascii_case("frame") => Self::Frame,
            Some(v) if v.eq_ignore_ascii_case("submissions") => Self::Submissions,
            _ => Self::Parts,
        }
    }

    const fn name(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::Frame => "frame",
            Self::Parts => "parts",
            Self::Submissions => "submissions",
        }
    }

    /// Whether every submission's edges are written.
    const fn submissions(self) -> bool {
        matches!(self, Self::Parts | Self::Submissions)
    }
}

/// Whether the levers ask for a flight's timers ([`FLIGHT_ENV`], and no
/// profile), before there is a device to say whether it has them.
#[must_use]
pub fn flight_requested() -> bool {
    std::env::var_os(PROFILE_ENV).is_none() && Level::from_env() != Level::Off
}

fn hold_from_env() -> bool {
    !std::env::var(HOLD_ENV).is_ok_and(|v| {
        let v = v.trim();
        v == "0" || v.eq_ignore_ascii_case("off")
    })
}

/// The features the device is asked for: the three timestamp features this
/// adapter has, when the profile runs, and none otherwise.
#[must_use]
pub fn wanted(adapter: &wgpu::Adapter) -> wgpu::Features {
    adapter.features() & wanted_anywhere()
}

/// The same before there is an adapter to ask: what a device made
/// elsewhere (a VR session's, V3) should enable where its GPU has it.
#[must_use]
pub fn wanted_anywhere() -> wgpu::Features {
    if Level::from_env() == Level::Off {
        // The particles' Dynamic resolution times a window's frames by
        // their submissions' edges (`plumes_dynamic`).
        if std::env::var_os(PROFILE_ENV).is_none()
            && (super::plumes_dynamic::may_be_dynamic() || super::scale_dynamic::floor().is_some())
        {
            return wgpu::Features::TIMESTAMP_QUERY
                | wgpu::Features::TIMESTAMP_QUERY_INSIDE_ENCODERS;
        }
        return wgpu::Features::empty();
    }
    wgpu::Features::TIMESTAMP_QUERY
        | wgpu::Features::TIMESTAMP_QUERY_INSIDE_ENCODERS
        | wgpu::Features::TIMESTAMP_QUERY_INSIDE_PASSES
}

/// **A row of the split**: what an interval of the GPU's frame was spent on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Part {
    /// The modern shadows' map (N18): every cascade's casters, drawn once a
    /// frame before the world's pass.
    ShadowMap,
    /// **The map's pass apart** (lane shadow-fight, ADR 0148), only where
    /// `MERCS_SHADOW_TIMERS` asks (`shadow_map::timers`): each layer's pass
    /// (the cascades', then the blast's cube's), each tile of the cube, or
    /// the casters by kind. Unasked, all of it is [`Self::ShadowMap`].
    ShadowLayer0,
    ShadowLayer1,
    ShadowLayer2,
    ShadowLayer3,
    ShadowLayer4,
    ShadowFace0,
    ShadowFace1,
    ShadowFace2,
    ShadowFace3,
    ShadowFace4,
    ShadowFace5,
    ShadowWorld,
    ShadowGround,
    ShadowProps,
    ShadowRemade,
    ShadowFaces,
    /// The cockpit interior's shadow tiles, drawn before the world's pass.
    InteriorShadows,
    /// Its opaque parts: the fragment shader that evaluates the mission's
    /// point lights, the practicals and the sun's shadow for every pixel.
    InteriorOpaque,
    /// Its glass.
    InteriorGlass,
    /// Its glow cards, and the sparks and smoke after them.
    InteriorGlow,
    /// The queue's writes ahead of a dash submission: the screens painted on
    /// the CPU and their levels, the canvas's instances, the dolls' faces.
    DashUploads,
    /// The canvas's redraws into the screen atlas.
    DashCanvas,
    /// The dash's 3D models.
    DashDolls,
    /// The atlas's finer levels made again under each redraw.
    DashLevels,
    /// The ORDNANCE page's view: its corner drawn and copied, and the copy
    /// into its screen.
    DashFeed,
    /// The queue's writes ahead of the world's pass: the stage's fans, the
    /// uniforms, the remade and interior blocks.
    WorldUploads,
    /// The world's fans: sky, ground, scenery, effects, the archive's
    /// models, and the frame's clear; and the resident world's draws under
    /// `MERCS_WORLD_RENDERER=gpu`.
    World,
    /// **Inside the world's pass, apart** (item 17: the owner's 5120x1440
    /// flight grew the world's row from 2.65 to 6.69 ms in its heavy
    /// frames): the dressing's instanced props, the relief ground's tiles,
    /// the remade sky, item 9's plumes (smoke, fire, the missiles' trails)
    /// and item 11's water.
    WorldProps,
    WorldTerrain,
    WorldSky,
    /// **The clouds' volume** (ADR 0263, `MERCS_SKY_CLOUDS=volume`): its
    /// march and resolve, a compute pass ahead of the world's; its
    /// composite is [`Self::WorldSky`]'s. No row unless the lever asks.
    WorldSkyVolume,
    WorldPlumes,
    WorldWater,
    /// **The craters' bake** (ADR 0125's "Cost", `crater_bake.rs`; the
    /// footprints ride it, ADR 0200): what changed in its window drawn,
    /// ahead of the world's passes.
    WorldBake,
    /// **The resident world's faces apart** (lane city-gpu), only where
    /// `MERCS_WORLD_TIMERS=kinds` asks ([`world_kinds`]): its pieces with a
    /// remade material, with an image and none, flat, and every keyed
    /// piece whatever its kind. Unasked, all of it is [`Self::World`], as
    /// the stage's fans stay.
    WorldMaterial,
    WorldImage,
    WorldFlat,
    WorldKeyed,
    /// **The resident world's opaque faces' depth drawn first**, no colour
    /// (lane city-gpu, `MERCS_WORLD_PREPASS`, on by default since ADR 0156;
    /// `world.rs`); no row when it is `off`.
    WorldPrepass,
    /// The remade Mechs.
    Remade,
    /// The HUD's view panes and the radar's plan, a second pass over the
    /// frame, with their uploads.
    Panes,
    /// The fade, the flash and the vignette, full-screen passes.
    Post,
    /// **The scene's bloom** (ADR 0230, `bloom`): the bright pass into a
    /// quarter of the scene, the quarter's blur across and down, the
    /// eighth's, and the composite over the scene. `BloomFeed` the
    /// effects drawn again into the glow (bloom-2), at the end of the pass
    /// that recorded them.
    BloomFeed,
    BloomBright,
    BloomQuarter,
    BloomEighth,
    BloomComposite,
    /// **The sheen's layer** (ADR 0262, `sheen`): the bloom's lights
    /// reflected, at a quarter of the scene (its composite is the bloom's).
    Sheen,
    /// **The heat's shimmer** round overheating Mechs (ADR 0233,
    /// `mech_glow`): its copy and its pass.
    HeatShimmer,
    /// **A Mech's reactor going up, as a shockwave** (ADR 0289,
    /// `shockwave`): its copy and its pass.
    Shockwave,
    /// The queue's writes ahead of a HUD submission: the layer, the
    /// instances, the palette.
    HudUploads,
    /// The HUD: the device's HUD, the Enhanced HUD's instruments, the layer
    /// composited.
    Hud,
    /// A headset's panels: the floating menu, the comfort fade and the
    /// camera panel (`vr_panel`).
    Panel,
    /// The frame to the window: its blit, or a headset frame's mirror.
    Window,
    /// A headset frame's eyes copied into the runtime's swapchain image.
    EyeCopy,
    /// Hold off: every gap between two submissions, the CPU's and the
    /// uploads' together.
    Between,
    /// Anything else: a gap no submission follows.
    Other,
    /// **The shell's rooms** (`shell_world::World::render`), a submission
    /// of their own: the queue's writes ahead of it (the frame's and the
    /// Mechs' blocks, the post chain's settings).
    ShellUploads,
    /// The room's cached shadow, drawn again only when its light moves.
    ShellShadowCached,
    /// The hard shadows of what moves: the room's, and the Mechs' standing
    /// in the other stands.
    ShellShadowRoom,
    /// The hard shadow of the Mech the page shows (the focused one).
    ShellShadowMech,
    /// The colour and section-ID pass: the room's own meshes.
    ShellRoom,
    /// The same pass: the Mech the page shows. Told apart from the room
    /// by a timestamp inside the pass where the draws change, so good to
    /// the overlap of one draw (see the module).
    ShellMech,
    /// The same pass: the Mechs in the other stands.
    ShellOthers,
    /// The glass: the room's, and the other Mechs' canopies.
    ShellGlass,
    /// The glass of the Mech the page shows.
    ShellGlassMech,
    /// The room's particles (the welder's sparks).
    ShellParticles,
    /// The multisampled colour resolved (`MERCS_SHELL_AA=msaa`).
    ShellResolve,
    /// The temporal anti-aliasing (the rooms' default).
    ShellTemporal,
    /// The multisampled section IDs copied for picking.
    ShellIds,
    /// The post chain: the bloom's three passes, the display into the frame
    /// and FSR's where it scales.
    ShellPost,
    /// **The preview studio** (`shell_world::World::render_studio`), a
    /// submission of its own: the queue's writes ahead of it (the Mech's
    /// pose and wear, the studio's lights, the interface's underlay).
    StudioUploads,
    /// The studio's Mech: its hard shadow, its colour and section IDs, the
    /// multisample resolve, the IDs copied.
    StudioMech,
    /// The studio's bloom, and the picture laid into the frame at the
    /// lane's rectangle over the interface's underlay.
    StudioPlace,
}

impl Part {
    /// Every row, in the order the report prints them.
    pub const ALL: [Self; 75] = [
        Self::ShadowMap,
        Self::ShadowLayer0,
        Self::ShadowLayer1,
        Self::ShadowLayer2,
        Self::ShadowLayer3,
        Self::ShadowLayer4,
        Self::ShadowFace0,
        Self::ShadowFace1,
        Self::ShadowFace2,
        Self::ShadowFace3,
        Self::ShadowFace4,
        Self::ShadowFace5,
        Self::ShadowWorld,
        Self::ShadowGround,
        Self::ShadowProps,
        Self::ShadowRemade,
        Self::ShadowFaces,
        Self::InteriorShadows,
        Self::InteriorOpaque,
        Self::InteriorGlass,
        Self::InteriorGlow,
        Self::DashUploads,
        Self::DashCanvas,
        Self::DashDolls,
        Self::DashLevels,
        Self::DashFeed,
        Self::WorldUploads,
        Self::World,
        Self::WorldProps,
        Self::WorldTerrain,
        Self::WorldSky,
        Self::WorldSkyVolume,
        Self::WorldPlumes,
        Self::WorldWater,
        Self::WorldBake,
        Self::WorldMaterial,
        Self::WorldImage,
        Self::WorldFlat,
        Self::WorldKeyed,
        Self::WorldPrepass,
        Self::Remade,
        Self::Panes,
        Self::Post,
        Self::BloomFeed,
        Self::BloomBright,
        Self::BloomQuarter,
        Self::BloomEighth,
        Self::BloomComposite,
        Self::Sheen,
        Self::HeatShimmer,
        Self::Shockwave,
        Self::HudUploads,
        Self::Hud,
        Self::Panel,
        Self::Window,
        Self::EyeCopy,
        Self::Between,
        Self::Other,
        Self::ShellUploads,
        Self::ShellShadowCached,
        Self::ShellShadowRoom,
        Self::ShellShadowMech,
        Self::ShellRoom,
        Self::ShellMech,
        Self::ShellOthers,
        Self::ShellGlass,
        Self::ShellGlassMech,
        Self::ShellParticles,
        Self::ShellResolve,
        Self::ShellTemporal,
        Self::ShellIds,
        Self::ShellPost,
        Self::StudioUploads,
        Self::StudioMech,
        Self::StudioPlace,
    ];

    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::ShadowMap => "world: shadow map",
            Self::ShadowLayer0 => "world: shadow map, layer 0",
            Self::ShadowLayer1 => "world: shadow map, layer 1",
            Self::ShadowLayer2 => "world: shadow map, layer 2",
            Self::ShadowLayer3 => "world: shadow map, layer 3",
            Self::ShadowLayer4 => "world: shadow map, layer 4",
            Self::ShadowFace0 => "world: shadow map, blast face 0",
            Self::ShadowFace1 => "world: shadow map, blast face 1",
            Self::ShadowFace2 => "world: shadow map, blast face 2",
            Self::ShadowFace3 => "world: shadow map, blast face 3",
            Self::ShadowFace4 => "world: shadow map, blast face 4",
            Self::ShadowFace5 => "world: shadow map, blast face 5",
            Self::ShadowWorld => "world: shadow map, the world's casters",
            Self::ShadowGround => "world: shadow map, the relief ground",
            Self::ShadowProps => "world: shadow map, the props",
            Self::ShadowRemade => "world: shadow map, the remade Mechs",
            Self::ShadowFaces => "world: shadow map, the stage's faces",
            Self::InteriorShadows => "interior: shadow tiles",
            Self::InteriorOpaque => "interior: opaque (lights per fragment)",
            Self::InteriorGlass => "interior: glass",
            Self::InteriorGlow => "interior: glow cards and sparks",
            Self::DashUploads => "dash: uploads",
            Self::DashCanvas => "dash: canvas redraws",
            Self::DashDolls => "dash: 3D models",
            Self::DashLevels => "dash: atlas levels",
            Self::DashFeed => "dash: ordnance feed",
            Self::WorldUploads => "world: uploads",
            Self::World => "world: fans",
            Self::WorldProps => "world: props",
            Self::WorldTerrain => "world: relief ground",
            Self::WorldSky => "world: remade sky",
            Self::WorldSkyVolume => "world: the clouds' volume (march and resolve)",
            Self::WorldPlumes => "world: plumes and trails",
            Self::WorldWater => "world: water",
            Self::WorldBake => "world: crater bake",
            Self::WorldMaterial => "world: faces, remade materials",
            Self::WorldImage => "world: faces, images",
            Self::WorldFlat => "world: faces, flat",
            Self::WorldKeyed => "world: faces, keyed",
            Self::WorldPrepass => "world: faces' depth first",
            Self::Remade => "remade Mechs",
            Self::Panes => "HUD panes and radar plan",
            Self::Post => "post: fade, flash, vignette",
            Self::BloomFeed => "bloom: effects' glow",
            Self::BloomBright => "bloom: bright pass",
            Self::BloomQuarter => "bloom: quarter's blur",
            Self::BloomEighth => "bloom: eighth's blur",
            Self::BloomComposite => "bloom: composite",
            Self::Sheen => "bloom: sheen",
            Self::HeatShimmer => "heat shimmer",
            Self::Shockwave => "shockwave",
            Self::HudUploads => "HUD: uploads",
            Self::Hud => "HUD: draws",
            Self::Panel => "VR panels: menu, comfort, camera",
            Self::Window => "window: blit or headset mirror",
            Self::EyeCopy => "VR: eyes copied to the swapchain",
            Self::ShellUploads => "shell: uploads",
            Self::ShellShadowCached => "shell: the room's cached shadow",
            Self::ShellShadowRoom => "shell: hard shadows, the room and the other Mechs",
            Self::ShellShadowMech => "shell: hard shadows, the Mech",
            Self::ShellRoom => "shell: colour, the room",
            Self::ShellMech => "shell: colour, the Mech",
            Self::ShellOthers => "shell: colour, the other Mechs",
            Self::ShellGlass => "shell: glass, the room and the other Mechs",
            Self::ShellGlassMech => "shell: glass, the Mech",
            Self::ShellParticles => "shell: particles",
            Self::ShellResolve => "shell: multisample resolve",
            Self::ShellTemporal => "shell: temporal anti-aliasing",
            Self::ShellIds => "shell: section IDs copied",
            Self::ShellPost => "shell: post chain and display",
            Self::StudioUploads => "studio: uploads",
            Self::StudioMech => "studio: the Mech (shadow, colour, resolve)",
            Self::StudioPlace => "studio: bloom, display and underlay into the frame",
            Self::Between => "between submissions (hold off)",
            Self::Other => "other",
        }
    }

    /// The short name of a CSV column.
    #[must_use]
    pub const fn column(self) -> &'static str {
        match self {
            Self::ShadowMap => "shadow_map",
            Self::ShadowLayer0 => "shadow_layer_0",
            Self::ShadowLayer1 => "shadow_layer_1",
            Self::ShadowLayer2 => "shadow_layer_2",
            Self::ShadowLayer3 => "shadow_layer_3",
            Self::ShadowLayer4 => "shadow_layer_4",
            Self::ShadowFace0 => "shadow_face_0",
            Self::ShadowFace1 => "shadow_face_1",
            Self::ShadowFace2 => "shadow_face_2",
            Self::ShadowFace3 => "shadow_face_3",
            Self::ShadowFace4 => "shadow_face_4",
            Self::ShadowFace5 => "shadow_face_5",
            Self::ShadowWorld => "shadow_world",
            Self::ShadowGround => "shadow_ground",
            Self::ShadowProps => "shadow_props",
            Self::ShadowRemade => "shadow_remade",
            Self::ShadowFaces => "shadow_faces",
            Self::InteriorShadows => "interior_shadows",
            Self::InteriorOpaque => "interior_opaque",
            Self::InteriorGlass => "interior_glass",
            Self::InteriorGlow => "interior_glow",
            Self::DashUploads => "dash_uploads",
            Self::DashCanvas => "dash_canvas",
            Self::DashDolls => "dash_dolls",
            Self::DashLevels => "dash_levels",
            Self::DashFeed => "dash_feed",
            Self::WorldUploads => "world_uploads",
            Self::World => "world",
            Self::WorldProps => "world_props",
            Self::WorldTerrain => "world_terrain",
            Self::WorldSky => "world_sky",
            Self::WorldSkyVolume => "world_sky_volume",
            Self::WorldPlumes => "world_plumes",
            Self::WorldWater => "world_water",
            Self::WorldBake => "world_bake",
            Self::WorldMaterial => "world_material",
            Self::WorldImage => "world_image",
            Self::WorldFlat => "world_flat",
            Self::WorldKeyed => "world_keyed",
            Self::WorldPrepass => "world_prepass",
            Self::Remade => "remade",
            Self::Panes => "panes",
            Self::Post => "post",
            Self::BloomFeed => "bloom_feed",
            Self::BloomBright => "bloom_bright",
            Self::BloomQuarter => "bloom_quarter",
            Self::BloomEighth => "bloom_eighth",
            Self::BloomComposite => "bloom_composite",
            Self::Sheen => "bloom_sheen",
            Self::HeatShimmer => "heat_shimmer",
            Self::Shockwave => "shockwave",
            Self::HudUploads => "hud_uploads",
            Self::Hud => "hud",
            Self::Panel => "panel",
            Self::Window => "window",
            Self::EyeCopy => "eye_copy",
            Self::ShellUploads => "shell_uploads",
            Self::ShellShadowCached => "shell_shadow_cached",
            Self::ShellShadowRoom => "shell_shadow_room",
            Self::ShellShadowMech => "shell_shadow_mech",
            Self::ShellRoom => "shell_room",
            Self::ShellMech => "shell_mech",
            Self::ShellOthers => "shell_others",
            Self::ShellGlass => "shell_glass",
            Self::ShellGlassMech => "shell_glass_mech",
            Self::ShellParticles => "shell_particles",
            Self::ShellResolve => "shell_resolve",
            Self::ShellTemporal => "shell_temporal",
            Self::ShellIds => "shell_ids",
            Self::ShellPost => "shell_post",
            Self::StudioUploads => "studio_uploads",
            Self::StudioMech => "studio_mech",
            Self::StudioPlace => "studio_place",
            Self::Between => "between",
            Self::Other => "other",
        }
    }

    const fn index(self) -> usize {
        self as usize
    }

    /// The row a gap is charged to when a submission opening with `self`
    /// follows it: the queue's writes go up ahead of that submission.
    const fn uploads(self) -> Self {
        match self {
            Self::DashUploads
            | Self::DashCanvas
            | Self::DashDolls
            | Self::DashLevels
            | Self::DashFeed => Self::DashUploads,
            Self::ShadowMap
            | Self::ShadowLayer0
            | Self::ShadowLayer1
            | Self::ShadowLayer2
            | Self::ShadowLayer3
            | Self::ShadowLayer4
            | Self::ShadowFace0
            | Self::ShadowFace1
            | Self::ShadowFace2
            | Self::ShadowFace3
            | Self::ShadowFace4
            | Self::ShadowFace5
            | Self::ShadowWorld
            | Self::ShadowGround
            | Self::ShadowProps
            | Self::ShadowRemade
            | Self::ShadowFaces
            | Self::InteriorShadows
            | Self::InteriorOpaque
            | Self::InteriorGlass
            | Self::InteriorGlow
            | Self::WorldUploads
            | Self::World
            | Self::WorldProps
            | Self::WorldTerrain
            | Self::WorldSky
            | Self::WorldSkyVolume
            | Self::WorldPlumes
            | Self::WorldWater
            | Self::WorldBake
            | Self::WorldMaterial
            | Self::WorldImage
            | Self::WorldFlat
            | Self::WorldKeyed
            | Self::WorldPrepass
            | Self::Remade => Self::WorldUploads,
            Self::Panes => Self::Panes,
            Self::Post
            | Self::BloomFeed
            | Self::BloomBright
            | Self::BloomQuarter
            | Self::BloomEighth
            | Self::BloomComposite
            | Self::Sheen
            | Self::HeatShimmer
            | Self::Shockwave => Self::Post,
            Self::HudUploads | Self::Hud => Self::HudUploads,
            Self::ShellUploads
            | Self::ShellShadowCached
            | Self::ShellShadowRoom
            | Self::ShellShadowMech
            | Self::ShellRoom
            | Self::ShellMech
            | Self::ShellOthers
            | Self::ShellGlass
            | Self::ShellGlassMech
            | Self::ShellParticles
            | Self::ShellResolve
            | Self::ShellTemporal
            | Self::ShellIds
            | Self::ShellPost => Self::ShellUploads,
            Self::StudioUploads | Self::StudioMech | Self::StudioPlace => Self::StudioUploads,
            Self::Panel | Self::Window | Self::EyeCopy | Self::Between | Self::Other => Self::Other,
        }
    }

    /// A tail pass's row.
    pub(super) const fn of_tail(tail: Tail) -> Self {
        match tail {
            Tail::Overlay => Self::Hud,
            Tail::Remap | Tail::Fade | Tail::Vignette => Self::Post,
            Tail::Blit => Self::Window,
        }
    }

    /// The row a recorded command of the world's pass draws into, in a
    /// pass whose fans are `scene`'s: in the world's own pass a remade Mech
    /// and the interior have rows of their own; in the panes' or the feed's,
    /// everything is the pass's.
    fn of_command(scene: Self, command: &Command) -> Option<Self> {
        match command {
            // The resident world (F1) is the world's own row, as the
            // stage's fans are, so the two paths compare like for like.
            Command::Draw { .. } | Command::World(_) => Some(scene),
            // In the world's own pass F6's instanced copies and terrain
            // tiles, T5's remade sky, item 9's plumes and item 11's water
            // have rows of their own (item 17); elsewhere the pass's.
            Command::Instanced(_) if scene == Self::World => Some(Self::WorldProps),
            Command::Terrain(_) if scene == Self::World => Some(Self::WorldTerrain),
            Command::Sky(_) if scene == Self::World => Some(Self::WorldSky),
            Command::Plumes(_) if scene == Self::World => Some(Self::WorldPlumes),
            Command::Water(_) if scene == Self::World => Some(Self::WorldWater),
            Command::Instanced(_) | Command::Terrain(_) => Some(scene),
            Command::Sky(_) | Command::Plumes(_) | Command::Water(_) => Some(scene),
            Command::Resident(_) if scene == Self::World => Some(Self::Remade),
            Command::Interior(recorded) if scene == Self::World => Some(if recorded.glow {
                Self::InteriorGlow
            } else if recorded.glass {
                Self::InteriorGlass
            } else {
                Self::InteriorOpaque
            }),
            Command::Resident(_) | Command::Interior(_) => Some(scene),
            Command::Viewport { .. }
            | Command::Uniform { .. }
            | Command::Scissor { .. }
            | Command::Shadow(_) => None,
        }
    }
}

/// What a written timestamp marks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mark {
    /// The hold's start.
    Hold,
    /// The frame's start: the hold's end, or the frame's first write.
    Start,
    /// A submission's first command, and the row it opens with.
    Open(Part),
    /// A change of row inside a submission.
    Switch(Part),
    /// A submission's end.
    Close,
}

/// The hold's pipeline and target, made on the first frame that wants it.
struct Hold {
    pipeline: wgpu::RenderPipeline,
    view: wgpu::TextureView,
}

const HOLD_SHADER: &str = "
@vertex
fn vs_hold(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    let x = f32((i & 1u) << 2u) - 1.0;
    let y = f32((i & 2u) << 1u) - 1.0;
    return vec4<f32>(x, y, 0.0, 1.0);
}

@fragment
fn fs_hold(@builtin(position) at: vec4<f32>) -> @location(0) vec4<f32> {
    var v = at.x * 0.0013 + at.y * 0.0007;
    for (var i = 0; i < 32; i = i + 1) {
        v = fract(v * 1.618 + 0.3183);
    }
    return vec4<f32>(v, v, v, 1.0);
}
";

impl Hold {
    fn new(device: &wgpu::Device) -> Self {
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("profile hold"),
            source: wgpu::ShaderSource::Wgsl(HOLD_SHADER.into()),
        });
        let format = wgpu::TextureFormat::Rgba8Unorm;
        let pipeline = device.render_pipeline_cached(&wgpu::RenderPipelineDescriptor {
            label: Some("profile hold"),
            layout: None,
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vs_hold"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                buffers: &[],
            },
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("fs_hold"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview: None,
            cache: None,
        });
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("profile hold"),
            size: wgpu::Extent3d {
                width: HOLD_SIDE,
                height: HOLD_SIDE,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        Self { pipeline, view }
    }

    /// The hold drawn into `encoder`: `triangles` full-target triangles.
    fn draw(&self, encoder: &mut wgpu::CommandEncoder, triangles: u32) {
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("profile hold"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &self.view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Load,
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
        });
        pass.set_pipeline(&self.pipeline);
        pass.draw(0..3, 0..triangles);
    }
}

/// A query set and the buffers a frame's timestamps go through, and in a
/// flight the frame whose timestamps are on their way back through them.
struct Slot {
    set: wgpu::QuerySet,
    resolve: wgpu::Buffer,
    readback: wgpu::Buffer,
    pending: RefCell<Option<Pending>>,
}

/// A flight's frame resolved and mapping: its marks, each mark's eye, its
/// number, the bytes mapped, and the map's state (0 under way, 1 done, 2
/// failed), which the map's callback writes.
struct Pending {
    marks: Vec<Mark>,
    eyes: Vec<u8>,
    frame: u64,
    bytes: u64,
    state: Arc<AtomicU8>,
}

/// The query sets: one for the profile, which waits for each frame's, and
/// [`RING`] for a flight, which never waits.
struct Queries {
    slots: Vec<Slot>,
    /// The slot the frame being recorded writes into.
    current: Cell<usize>,
    /// Nanoseconds a tick.
    period: f64,
}

impl Queries {
    fn set(&self) -> &wgpu::QuerySet {
        &self.slots[self.current.get()].set
    }
}

/// The rows a stereo frame's passes split by eye: what a pass over one
/// eye's rectangle draws.
const EYE_PARTS: [Part; 7] = [
    Part::InteriorShadows,
    Part::InteriorOpaque,
    Part::InteriorGlass,
    Part::InteriorGlow,
    Part::World,
    Part::Remade,
    Part::Panes,
];

/// One frame's figures, in milliseconds.
#[derive(Debug, Clone)]
struct FrameRecord {
    /// The frame's span: its first timestamp to its last.
    span: f64,
    /// Its first submission's first timestamp to its last: the span less
    /// the gap before the CPU submitted any work.
    work_span: f64,
    /// Each row's share of the span, by [`Part::index`].
    rows: [f64; Part::ALL.len()],
    /// The same for the intervals drawn into each eye's rectangle of a
    /// stereo frame; zero for a frame of one view.
    by_eye: [[f64; Part::ALL.len()]; 2],
    /// The hold's GPU time, and the CPU's time from submitting the hold to
    /// the frame's last submission.
    hold: f64,
    record: f64,
    /// The recording outlasted the hold, so a gap may be the CPU's.
    starved: bool,
    /// Timestamps the frame wrote.
    queries: u32,
}

/// **A flight's frame, timed** ([`Hardware::gpu_timer_flight_end`]): the
/// number the frame was begun as, and its rows.
#[derive(Debug, Clone)]
pub struct Timed {
    pub frame: u64,
    record: FrameRecord,
}

impl Timed {
    /// The frame's span, first timestamp to last, milliseconds.
    #[must_use]
    pub fn span(&self) -> f64 {
        self.record.span
    }

    /// The frame's first submission to its last, milliseconds: what a
    /// compositor timing the application's GPU work from its first command
    /// would see, idle gaps between submissions included.
    #[must_use]
    pub fn work_span(&self) -> f64 {
        self.record.work_span
    }

    /// **What the GPU spent on the frame**: the span less the gaps between
    /// submissions, in which it waited for the CPU (the hold is off in a
    /// flight). Milliseconds.
    #[must_use]
    pub fn busy(&self) -> f64 {
        (self.record.span - self.record.rows[Part::Between.index()]).max(0.0)
    }

    /// A row's milliseconds; with `eye`, that eye's share of it.
    #[must_use]
    pub fn row(&self, part: Part, eye: Option<usize>) -> f64 {
        match eye {
            Some(eye) => self.record.by_eye[eye.min(1)][part.index()],
            None => self.record.rows[part.index()],
        }
    }

    /// The columns [`Self::fields`] fills, for a CSV row's tail.
    #[must_use]
    pub fn header() -> String {
        let mut columns = vec![
            "gpu_frame".to_owned(),
            "gpu_span_ms".to_owned(),
            "gpu_work_span_ms".to_owned(),
            "gpu_busy_ms".to_owned(),
            "gpu_queries".to_owned(),
        ];
        columns.extend(Part::ALL.iter().map(|p| format!("gpu_{}", p.column())));
        for eye in 0..2 {
            columns.extend(
                EYE_PARTS
                    .iter()
                    .map(|p| format!("gpu_e{eye}_{}", p.column())),
            );
        }
        columns.join(",")
    }

    /// This frame's values in [`Self::header`]'s columns.
    #[must_use]
    pub fn fields(&self) -> String {
        let mut fields = vec![
            self.frame.to_string(),
            format!("{:.4}", self.record.span),
            format!("{:.4}", self.work_span()),
            format!("{:.4}", self.busy()),
            self.record.queries.to_string(),
        ];
        fields.extend(
            Part::ALL
                .iter()
                .map(|p| format!("{:.4}", self.row(*p, None))),
        );
        for eye in 0..2 {
            fields.extend(
                EYE_PARTS
                    .iter()
                    .map(|p| format!("{:.4}", self.row(*p, Some(eye)))),
            );
        }
        fields.join(",")
    }

    /// [`Self::header`]'s columns left empty: a frame not timed.
    #[must_use]
    pub fn empty_fields() -> String {
        ",".repeat(Self::header().matches(',').count())
    }
}

/// **The CPU's share of the device's passes** in a flight: the queue's
/// writes ahead of a pass (the stage's vertices, the remade, interior,
/// world, dressing, terrain and sky blocks), its commands recorded, and its
/// submission.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CpuPart {
    Uploads,
    Record,
    Submit,
}

impl CpuPart {
    pub const ALL: [Self; 3] = [Self::Uploads, Self::Record, Self::Submit];

    #[must_use]
    pub const fn column(self) -> &'static str {
        match self {
            Self::Uploads => "pass_uploads",
            Self::Record => "pass_record",
            Self::Submit => "pass_submit",
        }
    }
}

/// What [`Hardware::gpu_timer_flight_end`] hands back: the number of the
/// frame just ended, where it is being timed, every earlier frame whose
/// timestamps arrived, and the frame's CPU time in the device's passes
/// ([`CpuPart`], milliseconds, with how many passes).
#[derive(Debug, Default)]
pub struct FlightFrame {
    pub frame: Option<u64>,
    pub timed: Vec<Timed>,
    pub cpu: Option<([f64; 3], u32)>,
    /// **When the frame's end ran** (B10, for the stall instrument's tail
    /// split, `vr_stall::Tail`): begun, its timestamps submitted, the device
    /// polled, done. Read by the VR trace; nothing else.
    pub moments: FlightMoments,
}

/// **The moments of a flight frame's end** (B10), `None` where not reached.
#[derive(Debug, Clone, Copy, Default)]
pub struct FlightMoments {
    pub started: Option<Instant>,
    pub submitted: Option<Instant>,
    pub polled: Option<Instant>,
    pub ended: Option<Instant>,
}

/// A flight's sums for its line, and its whole run for the last one.
#[derive(Default)]
struct FlightSums {
    since: Option<Instant>,
    interval: Vec<FrameRecord>,
    lost_at_line: u32,
    busy: Vec<f64>,
    span: Vec<f64>,
}

/// **The timers**: off on every device but the profile's headless one, and
/// a flight's when [`FLIGHT_ENV`] asks.
pub struct GpuTimer {
    level: Level,
    hold_on: bool,
    queries: Option<Queries>,
    hold: RefCell<Option<Hold>>,
    hold_triangles: Cell<u32>,
    /// A flight's timers ([`FLIGHT_ENV`]): read back without waiting.
    flight: bool,
    /// The frame being recorded has a query set to write into; false in a
    /// flight whose sets are all in flight, and before its first frame.
    recording: Cell<bool>,
    /// The frames begun with a set, numbered from one.
    frame: Cell<u64>,
    /// The frame's marks, in the order they were written: the query index
    /// is the position.
    marks: RefCell<Vec<Mark>>,
    /// Each mark's eye: 0 or 1 for a pass over that eye's rectangle of a
    /// stereo frame, [`FRAME_WIDE`] for the rest.
    eyes: RefCell<Vec<u8>>,
    /// The eye of the submission being recorded, and the one the next
    /// submission opens with ([`Self::set_eye`]).
    eye: Cell<u8>,
    next_eye: Cell<Option<u8>>,
    /// A flight's frames read back since its caller last took them.
    arrived: RefCell<Vec<Timed>>,
    /// The frame's CPU seconds in the device's passes ([`CpuPart`]), and
    /// the passes.
    cpu: Cell<([f64; 3], u32)>,
    /// The profile's run of those CPU seconds, its passes and its frames:
    /// the device phase's own work, which the profile's `device` lap (the
    /// wait for the GPU) does not hold.
    cpu_run: Cell<([f64; 3], u32, u32)>,
    sums: RefCell<FlightSums>,
    /// The row in force inside the submission being recorded.
    current: Cell<Option<Part>>,
    /// Whose fans the next world-shaped pass draws: the world's, until its
    /// pass is encoded, then the panes'; the feed's while it is captured.
    scene: Cell<Part>,
    /// The frame overflowed the query set.
    overflowed: Cell<bool>,
    /// When the hold was submitted and when the frame's latest submission
    /// was, on the CPU's clock.
    began: Cell<Option<Instant>>,
    last_submit: Cell<Option<Instant>>,
    frames: RefCell<Vec<FrameRecord>>,
    /// Frames lost: overflowed, or with no frame begun.
    lost: Cell<u32>,
    /// Why the timers are off, when they were asked for and refused.
    refused: Option<String>,
    /// **Made for the particles' Dynamic resolution alone**
    /// (`plumes_dynamic`): no line every five seconds.
    quiet: bool,
    /// Every frame's GPU time as it is charged, for Dynamic, while it asks
    /// ([`Self::feed_dynamic`]).
    feeding: Cell<bool>,
    fed: RefCell<Vec<Fed>>,
    /// The same for the dynamic render scale, while it asks
    /// ([`Self::feed_scale`]): each reader takes its own.
    feeding_scale: Cell<bool>,
    fed_scale: RefCell<Vec<Fed>>,
    feeding_room: Cell<bool>,
    fed_room: RefCell<Vec<f64>>,
}

/// **A frame's GPU time for the particles' Dynamic resolution**: the number
/// it was begun as, its busy time ([`Timed::busy`]) and its plumes' row,
/// milliseconds.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Fed {
    pub frame: u64,
    pub busy: f64,
    pub plumes: f64,
}

impl GpuTimer {
    /// Timers that write nothing.
    #[must_use]
    pub fn off() -> Self {
        Self::with(Level::Off, false, None, None)
    }

    fn with(
        level: Level,
        hold_on: bool,
        queries: Option<Queries>,
        refused: Option<String>,
    ) -> Self {
        Self {
            level,
            hold_on,
            queries,
            hold: RefCell::new(None),
            hold_triangles: Cell::new(HOLD_FIRST),
            flight: false,
            recording: Cell::new(true),
            frame: Cell::new(0),
            marks: RefCell::new(Vec::new()),
            eyes: RefCell::new(Vec::new()),
            eye: Cell::new(FRAME_WIDE),
            next_eye: Cell::new(None),
            arrived: RefCell::new(Vec::new()),
            cpu: Cell::new(([0.0; 3], 0)),
            cpu_run: Cell::new(([0.0; 3], 0, 0)),
            sums: RefCell::new(FlightSums::default()),
            current: Cell::new(None),
            scene: Cell::new(Part::World),
            overflowed: Cell::new(false),
            began: Cell::new(None),
            last_submit: Cell::new(None),
            frames: RefCell::new(Vec::new()),
            lost: Cell::new(0),
            refused,
            quiet: false,
            feeding: Cell::new(false),
            fed: RefCell::new(Vec::new()),
            feeding_scale: Cell::new(false),
            fed_scale: RefCell::new(Vec::new()),
            feeding_room: Cell::new(false),
            fed_room: RefCell::new(Vec::new()),
        }
    }

    /// The profile's timers on this device, as the levers ask and as far as
    /// its features allow.
    pub(super) fn for_profile(device: &wgpu::Device, queue: &wgpu::Queue) -> Self {
        if std::env::var_os(PROFILE_ENV).is_none() {
            return Self::off();
        }
        Self::build(device, queue, false)
    }

    /// **A flight's timers on a window's device** (N08): off unless
    /// [`FLIGHT_ENV`] asks and the profile is not running; read back
    /// without waiting, the hold off.
    pub(super) fn for_flight(device: &wgpu::Device, queue: &wgpu::Queue) -> Self {
        if std::env::var_os(PROFILE_ENV).is_some() {
            return Self::off();
        }
        // **The particles' Dynamic resolution** (`plumes_dynamic`) where no
        // lever asks for the timers: every submission's edges, and no line.
        if Level::from_env() == Level::Off
            && (super::plumes_dynamic::may_be_dynamic() || super::scale_dynamic::floor().is_some())
        {
            let mut timer = Self::build_at(device, queue, true, Level::Submissions);
            timer.quiet = true;
            match &timer.refused {
                None => println!(
                    "gpu timers: the submissions' edges for the particles' Dynamic resolution, {RING} query sets read back without waiting"
                ),
                Some(reason) => println!(
                    "gpu timers: none for the particles' Dynamic resolution ({reason}); the plumes drawn at full"
                ),
            }
            return timer;
        }
        let timer = Self::build(device, queue, true);
        if timer.on() {
            println!(
                "gpu timers: level {} in the flight ({FLIGHT_ENV}), {} query sets read back without waiting, the hold off",
                timer.level.name(),
                RING
            );
        } else if let Some(reason) = &timer.refused {
            println!("gpu timers: off in the flight: {reason}");
        }
        timer
    }

    fn build(device: &wgpu::Device, queue: &wgpu::Queue, flight: bool) -> Self {
        Self::build_at(device, queue, flight, Level::from_env())
    }

    /// [`Self::build`] at `level`, whatever the levers say.
    fn build_at(device: &wgpu::Device, queue: &wgpu::Queue, flight: bool, level: Level) -> Self {
        if level == Level::Off {
            return Self::off();
        }
        let needed =
            wgpu::Features::TIMESTAMP_QUERY | wgpu::Features::TIMESTAMP_QUERY_INSIDE_ENCODERS;
        if !device.features().contains(needed) {
            return Self::with(
                Level::Off,
                false,
                None,
                Some("the adapter has no timestamp queries inside encoders".into()),
            );
        }
        let size = u64::from(CAPACITY) * u64::from(wgpu::QUERY_SIZE);
        let slots = (0..if flight { RING } else { 1 })
            .map(|_| Slot {
                set: device.create_query_set(&wgpu::QuerySetDescriptor {
                    label: Some("profile timestamps"),
                    ty: wgpu::QueryType::Timestamp,
                    count: CAPACITY,
                }),
                resolve: device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("profile timestamps resolved"),
                    size,
                    usage: wgpu::BufferUsages::QUERY_RESOLVE | wgpu::BufferUsages::COPY_SRC,
                    mapped_at_creation: false,
                }),
                readback: device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("profile timestamps read back"),
                    size,
                    usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
                    mapped_at_creation: false,
                }),
                pending: RefCell::new(None),
            })
            .collect();
        let queries = Queries {
            slots,
            current: Cell::new(0),
            period: f64::from(queue.get_timestamp_period()),
        };
        let mut timer = Self::with(level, !flight && hold_from_env(), Some(queries), None);
        timer.flight = flight;
        // A flight's first frame picks its set as it begins.
        timer.recording.set(!flight);
        timer
    }

    fn inside_passes(device: &wgpu::Device) -> bool {
        device
            .features()
            .contains(wgpu::Features::TIMESTAMP_QUERY_INSIDE_PASSES)
    }

    /// Whether the timers write marks inside the frame's render pass, which
    /// a pass broken for the half-resolution plumes would lose.
    pub(super) fn marks_inside_passes(&self, device: &wgpu::Device) -> bool {
        self.on() && self.level == Level::Parts && Self::inside_passes(device)
    }

    /// **The number of the frame being recorded**, while it has a query set
    /// to write: what [`Self::take_fed`] hands back its time under.
    pub(super) fn timed_frame(&self) -> Option<u64> {
        (self.on() && self.level != Level::Off && self.recording.get()).then(|| self.frame.get())
    }

    /// **The particles' Dynamic resolution asks** for every frame's time
    /// from now on ([`Fed`]).
    pub(super) fn feed_dynamic(&self) {
        self.feeding.set(true);
    }

    /// The frames' times charged since the last call.
    pub(super) fn take_fed(&self) -> Vec<Fed> {
        std::mem::take(&mut *self.fed.borrow_mut())
    }

    /// **The dynamic render scale asks** for every frame's time from now
    /// on (`scale_dynamic`).
    pub(super) fn feed_scale(&self) {
        self.feeding_scale.set(true);
    }

    /// The frames' times charged since the dynamic render scale last asked.
    pub(super) fn take_fed_scale(&self) -> Vec<Fed> {
        std::mem::take(&mut *self.fed_scale.borrow_mut())
    }

    /// **The shell's rooms ask** for the frames' GPU times, or are done with
    /// them (`shell_world`'s room pace). What was held is let go.
    pub(super) fn feed_room(&self, on: bool) {
        self.feeding_room.set(on);
        self.fed_room.borrow_mut().clear();
    }

    /// The frames' GPU times since a room last asked, milliseconds.
    pub(super) fn take_fed_room(&self) -> Vec<f64> {
        std::mem::take(&mut *self.fed_room.borrow_mut())
    }

    fn feed_record(&self, frame: u64, record: &FrameRecord) {
        if !self.feeding.get() && !self.feeding_scale.get() && !self.feeding_room.get() {
            return;
        }
        let fed = Fed {
            frame,
            busy: (record.span - record.rows[Part::Between.index()]).max(0.0),
            plumes: record.rows[Part::WorldPlumes.index()],
        };
        if self.feeding.get() {
            self.fed.borrow_mut().push(fed);
        }
        if self.feeding_scale.get() {
            self.fed_scale.borrow_mut().push(fed);
        }
        if self.feeding_room.get() {
            let mut held = self.fed_room.borrow_mut();
            // Nothing takes them while no room is drawn.
            if held.len() < 64 {
                held.push(fed.busy);
            }
        }
    }

    fn on(&self) -> bool {
        self.queries.is_some()
    }

    /// The query sets, while the frame being recorded has one to write.
    fn recording(&self) -> Option<&Queries> {
        self.queries.as_ref().filter(|_| self.recording.get())
    }

    /// Reserve the next query for `mark`, or `None` when the set is full.
    fn next(&self, mark: Mark) -> Option<u32> {
        let mut marks = self.marks.borrow_mut();
        let index = marks.len() as u32;
        if index >= CAPACITY {
            self.overflowed.set(true);
            return None;
        }
        marks.push(mark);
        self.eyes.borrow_mut().push(self.eye.get());
        Some(index)
    }

    /// **A CPU lap begins** in a device pass, a flight's or the profile's;
    /// `None` (and nothing timed) with the timers off.
    pub(super) fn cpu_start(&self) -> Option<Instant> {
        self.on().then(Instant::now)
    }

    /// The lap since `since` charged to `part`; the next lap's start.
    /// [`CpuPart::Submit`] closes a pass.
    pub(super) fn cpu(&self, part: CpuPart, since: Option<Instant>) -> Option<Instant> {
        let since = since?;
        let now = Instant::now();
        let (mut seconds, mut passes) = self.cpu.get();
        seconds[part as usize] += now.duration_since(since).as_secs_f64();
        passes += u32::from(part == CpuPart::Submit);
        self.cpu.set((seconds, passes));
        Some(now)
    }

    /// **The eye the next submission draws for**: 0 or 1 for a pass over
    /// that eye's rectangle of a stereo frame, `None` for the rest. Taken by
    /// the next [`Self::open`].
    pub(super) fn set_eye(&self, eye: Option<u8>) {
        self.next_eye.set(eye);
    }

    /// **The frame begins**: what an earlier frame left uncollected is
    /// dropped, the hold is drawn when it is on, and the frame's start is
    /// written.
    pub(super) fn begin_frame(&self, gpu: &Gpu) {
        self.begin_frame_on(&gpu.device, &gpu.queue);
    }

    /// [`Self::begin_frame`] on a device and its queue.
    fn begin_frame_on(&self, device: &wgpu::Device, queue: &wgpu::Queue) {
        let Some(queries) = &self.queries else {
            return;
        };
        if self.flight {
            // **A set of its own**, the next in the ring, if its last frame
            // has come back; otherwise the frame goes untimed.
            self.harvest(queries);
            let next = (queries.current.get() + 1) % queries.slots.len();
            if queries.slots[next].pending.borrow().is_some() {
                self.recording.set(false);
                self.lost.set(self.lost.get() + 1);
                return;
            }
            queries.current.set(next);
            self.recording.set(true);
        }
        self.frame.set(self.frame.get() + 1);
        self.marks.borrow_mut().clear();
        self.eyes.borrow_mut().clear();
        self.eye.set(FRAME_WIDE);
        self.next_eye.set(None);
        self.overflowed.set(false);
        self.current.set(None);
        self.scene.set(Part::World);
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("profile frame start"),
        });
        if self.hold_on {
            let mut hold = self.hold.borrow_mut();
            let hold = hold.get_or_insert_with(|| Hold::new(device));
            if let Some(index) = self.next(Mark::Hold) {
                encoder.write_timestamp(queries.set(), index);
            }
            hold.draw(&mut encoder, self.hold_triangles.get());
        }
        if let Some(index) = self.next(Mark::Start) {
            encoder.write_timestamp(queries.set(), index);
        }
        queue.submit([encoder.finish()]);
        self.began.set(Some(Instant::now()));
        self.last_submit.set(None);
    }

    /// A submission opens with `part`.
    pub(super) fn open(&self, encoder: &mut wgpu::CommandEncoder, part: Part) {
        let Some(queries) = self.recording() else {
            return;
        };
        self.current.set(Some(part));
        self.eye.set(self.next_eye.take().unwrap_or(FRAME_WIDE));
        if self.level.submissions()
            && let Some(index) = self.next(Mark::Open(part))
        {
            encoder.write_timestamp(queries.set(), index);
        }
    }

    /// The submission goes on as `part`, between two of its passes or
    /// copies.
    pub(super) fn mark(&self, encoder: &mut wgpu::CommandEncoder, part: Part) {
        let Some(queries) = self.recording() else {
            return;
        };
        if !self.level.submissions() || self.current.get() == Some(part) {
            return;
        }
        self.current.set(Some(part));
        if let Some(index) = self.next(Mark::Switch(part)) {
            encoder.write_timestamp(queries.set(), index);
        }
    }

    /// A submission ends. At `frame`, its end is written over one query,
    /// so the frame's last submission's is what is left.
    pub(super) fn close(&self, encoder: &mut wgpu::CommandEncoder) {
        let Some(queries) = self.recording() else {
            return;
        };
        self.current.set(None);
        self.last_submit.set(Some(Instant::now()));
        let index = match self.level {
            Level::Parts | Level::Submissions => self.next(Mark::Close),
            Level::Frame => {
                let mut marks = self.marks.borrow_mut();
                match marks.iter().position(|m| *m == Mark::Close) {
                    Some(at) => Some(at as u32),
                    None => {
                        marks.push(Mark::Close);
                        Some(marks.len() as u32 - 1)
                    }
                }
            }
            Level::Off => None,
        };
        if let Some(index) = index {
            encoder.write_timestamp(queries.set(), index);
        }
    }

    /// **A submission of its own for `part`**, with nothing in it: the
    /// queue's writes made since the last submission go up ahead of it and
    /// are charged to `part`'s uploads rather than to whatever submits next.
    pub(super) fn flush(&self, gpu: &Gpu, part: Part) {
        if self.recording().is_none() || !self.level.submissions() {
            return;
        }
        let mut encoder = gpu
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("profile flush"),
            });
        self.open(&mut encoder, part);
        self.close(&mut encoder);
        gpu.queue.submit([encoder.finish()]);
    }

    /// Whose fans the world-shaped pass being encoded draws.
    pub(super) fn scene(&self) -> Part {
        self.scene.get()
    }

    /// The feed's capture begins (`true`) or ends; the frame then starts
    /// over as the world's.
    pub(super) fn feed(&self, capturing: bool) {
        self.scene.set(if capturing {
            Part::DashFeed
        } else {
            Part::World
        });
    }

    /// A world-shaped pass was encoded: the world's own is done, and the
    /// next is the panes'.
    pub(super) fn scene_done(&self) {
        // A stereo frame's first eye is followed by its second's world.
        if self.scene.get() == Part::World && self.eye.get() != 0 {
            self.scene.set(Part::Panes);
        }
    }

    /// **Inside a shadow layer's pass** (ADR 0148's split): a timestamp
    /// where the row changes to `part`.
    pub(super) fn switch_in_pass(
        &self,
        device: &wgpu::Device,
        pass: &mut wgpu::RenderPass<'_>,
        part: Part,
    ) {
        let Some(queries) = self.recording() else {
            return;
        };
        if self.level != Level::Parts
            || !Self::inside_passes(device)
            || self.current.get() == Some(part)
        {
            return;
        }
        self.current.set(Some(part));
        if let Some(index) = self.next(Mark::Switch(part)) {
            pass.write_timestamp(queries.set(), index);
        }
    }

    /// **Inside the world-shaped pass**, before `command` is replayed: a
    /// timestamp where the row changes and the command draws.
    pub(super) fn command(
        &self,
        device: &wgpu::Device,
        pass: &mut wgpu::RenderPass<'_>,
        command: &Command,
        visible: bool,
    ) {
        let Some(queries) = self.recording() else {
            return;
        };
        if self.level != Level::Parts || !visible || !Self::inside_passes(device) {
            return;
        }
        let Some(part) = Part::of_command(self.scene.get(), command) else {
            return;
        };
        if self.current.get() == Some(part) {
            return;
        }
        self.current.set(Some(part));
        if let Some(index) = self.next(Mark::Switch(part)) {
            pass.write_timestamp(queries.set(), index);
        }
    }

    /// **The frame's timestamps read back** and charged, after the caller
    /// has waited for the device; then the hold is sized for the next frame.
    fn collect(&self, gpu: &Gpu) {
        let Some(queries) = &self.queries else {
            return;
        };
        if self.flight {
            return;
        }
        let (seconds, passes) = self.cpu.replace(([0.0; 3], 0));
        let (mut run, mut run_passes, frames) = self.cpu_run.get();
        for (sum, s) in run.iter_mut().zip(seconds) {
            *sum += s;
        }
        run_passes += passes;
        self.cpu_run.set((run, run_passes, frames + 1));
        let marks: Vec<Mark> = std::mem::take(&mut *self.marks.borrow_mut());
        let eyes: Vec<u8> = std::mem::take(&mut *self.eyes.borrow_mut());
        if marks.is_empty() || self.overflowed.get() || !marks.contains(&Mark::Close) {
            self.lost.set(self.lost.get() + 1);
            return;
        }
        let count = marks.len() as u32;
        let bytes = u64::from(count) * u64::from(wgpu::QUERY_SIZE);
        let slot = &queries.slots[queries.current.get()];
        let mut encoder = gpu
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("profile timestamps"),
            });
        encoder.resolve_query_set(&slot.set, 0..count, &slot.resolve, 0);
        encoder.copy_buffer_to_buffer(&slot.resolve, 0, &slot.readback, 0, bytes);
        gpu.queue.submit([encoder.finish()]);
        let slice = slot.readback.slice(..bytes);
        if super::gpu_wait::map_read(&gpu.device, slice, "reading the profile's timestamps")
            .is_err()
        {
            self.lost.set(self.lost.get() + 1);
            return;
        }
        let ticks: Vec<u64> = {
            let data = slice.get_mapped_range();
            data.chunks_exact(8)
                .map(|b| u64::from_le_bytes(b.try_into().unwrap()))
                .collect()
        };
        slot.readback.unmap();
        let record = self.charge(&marks, &eyes, &ticks, queries.period);
        if let Some(record) = record {
            self.feed_record(self.frame.get(), &record);
            self.size_hold(&record);
            self.frames.borrow_mut().push(record);
        } else {
            self.lost.set(self.lost.get() + 1);
        }
    }

    /// Charge every interval of the frame to its row.
    fn charge(
        &self,
        marks: &[Mark],
        eyes: &[u8],
        ticks: &[u64],
        period: f64,
    ) -> Option<FrameRecord> {
        let ms = |a: u64, b: u64| b.saturating_sub(a) as f64 * period / 1e6;
        let start = marks.iter().position(|m| *m == Mark::Start)?;
        let end = marks.iter().rposition(|m| *m == Mark::Close)?;
        let hold = marks
            .iter()
            .position(|m| *m == Mark::Hold)
            .map_or(0.0, |at| ms(ticks[at], ticks[start]));
        let record = match (self.began.get(), self.last_submit.get()) {
            (Some(began), Some(last)) => last.duration_since(began).as_secs_f64() * 1e3,
            _ => 0.0,
        };
        let mut rows = [0.0; Part::ALL.len()];
        let mut by_eye = [[0.0; Part::ALL.len()]; 2];
        if self.level.submissions() {
            for i in start..end {
                // After a submission's own mark, its row; after its end (or
                // the frame's start), a gap, charged to the uploads of the
                // submission that follows, or to `between` with the hold off.
                let (charged, eye) = match (marks[i], marks[i + 1]) {
                    (Mark::Open(part) | Mark::Switch(part), _) => {
                        (part, eyes.get(i).copied().unwrap_or(FRAME_WIDE))
                    }
                    _ if !self.hold_on => (Part::Between, FRAME_WIDE),
                    (_, Mark::Open(next) | Mark::Switch(next)) => (next.uploads(), FRAME_WIDE),
                    _ => (Part::Other, FRAME_WIDE),
                };
                let interval = ms(ticks[i], ticks[i + 1]);
                rows[charged.index()] += interval;
                if let Some(eye_rows) = by_eye.get_mut(usize::from(eye)) {
                    eye_rows[charged.index()] += interval;
                }
            }
        }
        // From the frame's first submission's own mark: the span less the
        // wait before any work was submitted.
        let first = marks[start..end]
            .iter()
            .position(|m| matches!(m, Mark::Open(_)))
            .map_or(start, |at| start + at);
        Some(FrameRecord {
            span: ms(ticks[start], ticks[end]),
            work_span: ms(ticks[first], ticks[end]),
            rows,
            by_eye,
            hold,
            record,
            starved: self.hold_on && hold < record,
            queries: marks.len() as u32,
        })
    }

    /// The next hold: long enough to outlast the CPU's recording with room
    /// to spare, grown at once and shrunk slowly.
    fn size_hold(&self, record: &FrameRecord) {
        if !self.hold_on || record.hold <= 0.0 {
            return;
        }
        let target = (record.record * HOLD_MARGIN + 2.0).max(HOLD_FLOOR_MS);
        let ratio = target / record.hold;
        let ratio = if ratio > 1.0 {
            ratio
        } else {
            1.0 - (1.0 - ratio) * 0.25
        };
        let next = (f64::from(self.hold_triangles.get()) * ratio).round();
        self.hold_triangles.set(next.clamp(1.0, 1_000_000.0) as u32);
    }

    /// **A flight's frame ends** (N08): its timestamps resolved into its
    /// set's buffers and their map asked for, with no wait; then every
    /// earlier frame whose map is done read and charged. Nothing outside a
    /// flight.
    fn end_flight(&self, gpu: &Gpu) -> FlightFrame {
        self.end_flight_on(&gpu.device, &gpu.queue, poll_now)
    }

    /// [`Self::end_flight`] on a device and its queue, `poll` asking the
    /// device for the maps that came back ([`poll_now`]: without a wait).
    fn end_flight_on(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        poll: fn(&wgpu::Device),
    ) -> FlightFrame {
        let mut ended = FlightFrame::default();
        let Some(queries) = self.queries.as_ref().filter(|_| self.flight) else {
            return ended;
        };
        if self.recording.replace(false) {
            let marks: Vec<Mark> = std::mem::take(&mut *self.marks.borrow_mut());
            let eyes: Vec<u8> = std::mem::take(&mut *self.eyes.borrow_mut());
            if marks.is_empty() || self.overflowed.get() || !marks.contains(&Mark::Close) {
                self.lost.set(self.lost.get() + 1);
            } else {
                let slot = &queries.slots[queries.current.get()];
                let count = marks.len() as u32;
                let bytes = u64::from(count) * u64::from(wgpu::QUERY_SIZE);
                let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
                    label: Some("flight timestamps"),
                });
                encoder.resolve_query_set(&slot.set, 0..count, &slot.resolve, 0);
                encoder.copy_buffer_to_buffer(&slot.resolve, 0, &slot.readback, 0, bytes);
                queue.submit([encoder.finish()]);
                ended.moments.submitted = Some(Instant::now());
                let state = Arc::new(AtomicU8::new(0));
                let mapped = Arc::clone(&state);
                slot.readback
                    .slice(..bytes)
                    .map_async(wgpu::MapMode::Read, move |result| {
                        mapped.store(if result.is_ok() { 1 } else { 2 }, Ordering::Release);
                    });
                *slot.pending.borrow_mut() = Some(Pending {
                    marks,
                    eyes,
                    frame: self.frame.get(),
                    bytes,
                    state,
                });
                ended.frame = Some(self.frame.get());
            }
        }
        let (seconds, passes) = self.cpu.replace(([0.0; 3], 0));
        ended.cpu = Some((seconds.map(|s| s * 1e3), passes));
        // Callbacks run inside a poll; this one returns at once.
        poll(device);
        ended.moments.polled = Some(Instant::now());
        self.harvest(queries);
        ended.timed = std::mem::take(&mut *self.arrived.borrow_mut());
        ended.timed.sort_by_key(|timed| timed.frame);
        if !self.quiet {
            self.sum_flight(&ended.timed);
        }
        ended
    }

    /// Every set whose map is done read, charged and freed for a frame:
    /// what is not done is left for a later frame, never waited for (B11).
    fn harvest(&self, queries: &Queries) {
        for slot in &queries.slots {
            let state = slot
                .pending
                .borrow()
                .as_ref()
                .map(|pending| pending.state.load(Ordering::Acquire));
            match state {
                Some(1) => {
                    let pending = slot.pending.borrow_mut().take().expect("pending above");
                    let ticks: Vec<u64> = {
                        let data = slot.readback.slice(..pending.bytes).get_mapped_range();
                        data.chunks_exact(8)
                            .map(|b| u64::from_le_bytes(b.try_into().unwrap()))
                            .collect()
                    };
                    slot.readback.unmap();
                    match self.charge(&pending.marks, &pending.eyes, &ticks, queries.period) {
                        Some(record) => {
                            self.feed_record(pending.frame, &record);
                            self.arrived.borrow_mut().push(Timed {
                                frame: pending.frame,
                                record,
                            });
                        }
                        None => self.lost.set(self.lost.get() + 1),
                    }
                }
                Some(2) => {
                    slot.pending.borrow_mut().take();
                    self.lost.set(self.lost.get() + 1);
                }
                _ => {}
            }
        }
    }

    /// A flight's frames into its sums, and its line every
    /// [`FLIGHT_REPORT_EVERY`]: the frames timed and lost, the GPU's busy
    /// time and the span (mean, 95th and 99th percentile, worst), then each
    /// row's mean with each eye's share where a stereo frame split it.
    fn sum_flight(&self, timed: &[Timed]) {
        let mut sums = self.sums.borrow_mut();
        let now = Instant::now();
        let since = *sums.since.get_or_insert(now);
        for each in timed {
            sums.busy.push(each.busy());
            sums.span.push(each.span());
            sums.interval.push(each.record.clone());
        }
        if now.duration_since(since) < FLIGHT_REPORT_EVERY {
            return;
        }
        let interval = std::mem::take(&mut sums.interval);
        let lost = self.lost.get();
        let lost_now = lost - sums.lost_at_line;
        sums.lost_at_line = lost;
        sums.since = Some(now);
        drop(sums);
        for line in flight_lines(&interval, lost_now, now.duration_since(since)) {
            println!("{line}");
        }
    }

    /// **The report**: one line of what was measured and how, then each
    /// row's mean, 95th percentile and worst in milliseconds over the
    /// frames that count, and the span beside the rows' sum.
    #[must_use]
    pub fn report(&self, device: &wgpu::Device) -> Vec<String> {
        if let Some(reason) = &self.refused {
            return vec![format!("timers off: {reason}")];
        }
        if !self.on() {
            return Vec::new();
        }
        let frames = self.frames.borrow();
        let counted: Vec<&FrameRecord> = frames.iter().filter(|f| !f.starved).collect();
        let starved = frames.len() - counted.len();
        let mut lines = vec![format!(
            "timers: level {}, hold {}, {} inside passes; {} frames measured, {} starved and left out, {} lost; {:.0} queries a frame",
            self.level.name(),
            if self.hold_on { "on" } else { "off" },
            if Self::inside_passes(device) {
                "timestamps"
            } else {
                "no timestamps"
            },
            frames.len(),
            starved,
            self.lost.get(),
            mean(
                &counted
                    .iter()
                    .map(|f| f64::from(f.queries))
                    .collect::<Vec<_>>()
            ),
        )];
        if counted.is_empty() {
            return lines;
        }
        let span: Vec<f64> = counted.iter().map(|f| f.span).collect();
        lines.push(row_line("frame span", &span));
        let (run, passes, cpu_frames) = self.cpu_run.get();
        if cpu_frames > 0 {
            let per_frame = |s: f64| s / f64::from(cpu_frames) * 1e3;
            lines.push(format!(
                "device cpu: uploads {:.3}, record {:.3}, submit {:.3} ms a frame ({} frames, {:.1} passes a frame), charged to the phases that record them and not to the device's wait",
                per_frame(run[CpuPart::Uploads as usize]),
                per_frame(run[CpuPart::Record as usize]),
                per_frame(run[CpuPart::Submit as usize]),
                cpu_frames,
                f64::from(passes) / f64::from(cpu_frames)
            ));
        }
        if self.hold_on {
            let hold: Vec<f64> = counted.iter().map(|f| f.hold).collect();
            let record: Vec<f64> = counted.iter().map(|f| f.record).collect();
            lines.push(row_line("hold (not in the frame)", &hold));
            lines.push(row_line("CPU recording (beside the hold)", &record));
        }
        if self.level.submissions() {
            let mut sum = vec![0.0; counted.len()];
            for part in Part::ALL {
                let values: Vec<f64> = counted.iter().map(|f| f.rows[part.index()]).collect();
                for (s, v) in sum.iter_mut().zip(&values) {
                    *s += v;
                }
                if values.iter().any(|v| *v > 0.0) {
                    lines.push(row_line(part.label(), &values));
                }
            }
            lines.push(row_line("sum of rows", &sum));
        }
        if let Ok(path) = std::env::var(CSV_ENV) {
            lines.push(match self.write_csv(&path, &frames) {
                Ok(()) => format!("timers: every frame written to {path}"),
                Err(error) => format!("timers: could not write {path}: {error}"),
            });
        }
        lines
    }

    fn write_csv(&self, path: &str, frames: &[FrameRecord]) -> std::io::Result<()> {
        use std::fmt::Write as _;
        let mut out = String::from("frame,starved,queries,span,hold,record");
        for part in Part::ALL {
            out.push(',');
            out.push_str(part.column());
        }
        out.push('\n');
        for (i, f) in frames.iter().enumerate() {
            let _ = write!(
                out,
                "{i},{},{},{:.4},{:.4},{:.4}",
                u8::from(f.starved),
                f.queries,
                f.span,
                f.hold,
                f.record
            );
            for part in Part::ALL {
                let _ = write!(out, ",{:.4}", f.rows[part.index()]);
            }
            out.push('\n');
        }
        std::fs::write(path, out)
    }
}

impl Drop for GpuTimer {
    /// A flight's whole run, said as the device goes; nothing from the
    /// particles' Dynamic resolution's own timers, which keep no sums.
    fn drop(&mut self) {
        if !self.flight || !self.on() || self.quiet {
            return;
        }
        let sums = self.sums.borrow();
        println!(
            "gpu timers: the flight's {} frames timed, {} lost: busy {}; span {}",
            sums.busy.len(),
            self.lost.get(),
            spread(&sums.busy),
            spread(&sums.span)
        );
    }
}

/// `mean m p95 a p99 b max c ms`.
/// **The device asked, without a wait, for the maps that came back**: a
/// flight's frame end never waits on the GPU (B11). The callbacks of the
/// maps that are done run inside it.
fn poll_now(device: &wgpu::Device) {
    let _ = device.poll(wgpu::PollType::Poll);
}

fn spread(values: &[f64]) -> String {
    format!(
        "mean {:.2} p95 {:.2} p99 {:.2} max {:.2} ms",
        mean(values),
        percentile(values, 0.95),
        percentile(values, 0.99),
        values.iter().copied().fold(0.0, f64::max)
    )
}

/// A flight's line for `frames` timed over `over`, `lost` more lost: one
/// line of the whole frame, one of the rows.
fn flight_lines(frames: &[FrameRecord], lost: u32, over: Duration) -> Vec<String> {
    let busy: Vec<f64> = frames
        .iter()
        .map(|f| (f.span - f.rows[Part::Between.index()]).max(0.0))
        .collect();
    let span: Vec<f64> = frames.iter().map(|f| f.span).collect();
    let work: Vec<f64> = frames.iter().map(|f| f.work_span).collect();
    let mut lines = vec![format!(
        "gpu timers: {} frames timed in {:.1} s, {lost} lost; busy {}; work span {}; span {}",
        frames.len(),
        over.as_secs_f64(),
        spread(&busy),
        spread(&work),
        spread(&span)
    )];
    let mut rows = Vec::new();
    for part in Part::ALL {
        let values: Vec<f64> = frames.iter().map(|f| f.rows[part.index()]).collect();
        let m = mean(&values);
        if m < 0.005 {
            continue;
        }
        let eyes: Vec<f64> = (0..2)
            .map(|eye| {
                mean(
                    &frames
                        .iter()
                        .map(|f| f.by_eye[eye][part.index()])
                        .collect::<Vec<_>>(),
                )
            })
            .collect();
        rows.push(if eyes.iter().any(|e| *e > 0.0) {
            format!(
                "{} {m:.2} (eyes {:.2}/{:.2})",
                part.column(),
                eyes[0],
                eyes[1]
            )
        } else {
            format!("{} {m:.2}", part.column())
        });
    }
    if !rows.is_empty() {
        lines.push(format!("gpu timers: rows, mean ms: {}", rows.join(", ")));
    }
    lines
}

fn mean(values: &[f64]) -> f64 {
    if values.is_empty() {
        0.0
    } else {
        values.iter().sum::<f64>() / values.len() as f64
    }
}

/// The value below which `share` of `values` fall, nearest rank.
fn percentile(values: &[f64], share: f64) -> f64 {
    if values.is_empty() {
        return 0.0;
    }
    let mut sorted = values.to_vec();
    sorted.sort_by(f64::total_cmp);
    let rank = (share * sorted.len() as f64).ceil() as usize;
    sorted[rank.clamp(1, sorted.len()) - 1]
}

fn row_line(label: &str, values: &[f64]) -> String {
    format!(
        "row \"{label}\" mean {:.3} p95 {:.3} max {:.3} ms",
        mean(values),
        percentile(values, 0.95),
        values.iter().copied().fold(0.0, f64::max)
    )
}

impl Hardware {
    /// **The frame's GPU timers read back**, after [`Hardware::wait`]: what
    /// the profile calls once a frame. Nothing when the timers are off.
    pub fn gpu_timer_frame(&mut self) {
        self.gpu.timer.collect(&self.gpu);
    }

    /// **The GPU timers' report**, a line a row; empty when they are off.
    #[must_use]
    pub fn gpu_timer_report(&self) -> Vec<String> {
        self.gpu.timer.report(&self.gpu.device)
    }

    /// **A flight's frame ends for its GPU timers** (N08, [`FLIGHT_ENV`]):
    /// what the window's loop calls once a frame, after the frame's last
    /// submission (a headset's eyes copied included). The frame's
    /// timestamps go back without a wait; the frames that came back are
    /// handed out. Nothing when the timers are off.
    pub fn gpu_timer_flight_end(&mut self) -> FlightFrame {
        let started = Instant::now();
        let mut ended = self.gpu.timer.end_flight(&self.gpu);
        ended.moments.started = Some(started);
        ended.moments.ended = Some(Instant::now());
        ended
    }

    /// **A submission recorded outside the device opens as `part`** (a
    /// headset's eyes copied, `vr_frames`), into `encoder`; [`Self::timer_close`]
    /// ends it before the caller submits.
    pub fn timer_open(&self, encoder: &mut wgpu::CommandEncoder, part: Part) {
        self.gpu.timer.open(encoder, part);
    }

    /// The end of what [`Self::timer_open`] opened.
    pub fn timer_close(&self, encoder: &mut wgpu::CommandEncoder) {
        self.gpu.timer.close(encoder);
    }

    /// **Which eye the pass being encoded draws**: 0 or 1 where the
    /// viewport in force is one half of a frame of two side by side (a
    /// headset's, or `MERCS_VIEWS=2`), `None` for anything else.
    pub(super) fn stereo_eye(&self) -> Option<u8> {
        let rect = self.viewport.rect;
        let half = (self.width / 2) as i32;
        if half <= 0 || rect.width != half || rect.height != self.height as i32 || rect.y != 0 {
            return None;
        }
        match rect.x {
            0 => Some(0),
            x if x == half => Some(1),
            _ => None,
        }
    }
}

/// A flight's timers never wait on a busy GPU (B11): GPU tests, the
/// watchdog's.
#[cfg(test)]
#[path = "gpu_timer_wait_tests.rs"]
mod wait_tests;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_lever_reads_its_three_words_and_defaults_to_parts() {
        assert_eq!(Level::choose(None), Level::Parts);
        assert_eq!(Level::choose(Some("parts")), Level::Parts);
        assert_eq!(Level::choose(Some(" FRAME ")), Level::Frame);
        assert_eq!(Level::choose(Some("Submissions")), Level::Submissions);
        assert!(Level::Submissions.submissions() && Level::Parts.submissions());
        assert!(!Level::Frame.submissions());
        assert_eq!(Level::choose(Some("off")), Level::Off);
        assert_eq!(Level::choose(Some("0")), Level::Off);
    }

    #[test]
    fn every_row_is_in_the_report_order_once_at_its_own_index() {
        for (i, part) in Part::ALL.iter().enumerate() {
            assert_eq!(part.index(), i, "{part:?}");
        }
        let mut columns: Vec<&str> = Part::ALL.iter().map(|p| p.column()).collect();
        columns.sort_unstable();
        columns.dedup();
        assert_eq!(columns.len(), Part::ALL.len());
    }

    /// **The particles' Dynamic resolution's feed** (`plumes_dynamic`): at
    /// `submissions`, the half plumes' passes between the world's are their
    /// own row, and a frame's busy time leaves out the gap in which the GPU
    /// waited for the CPU; nothing is fed until Dynamic asks.
    #[test]
    fn the_submissions_level_feeds_dynamic_its_busy_time_and_plumes() {
        let mut timer = GpuTimer::off();
        timer.level = Level::Submissions;
        let marks = [
            Mark::Start,
            Mark::Open(Part::World),
            Mark::Switch(Part::WorldPlumes),
            Mark::Switch(Part::World),
            Mark::Close,
            Mark::Open(Part::Hud),
            Mark::Close,
        ];
        let at = |ms: f64| (ms * 1e6) as u64;
        let ticks = [
            at(0.0),
            at(1.0),
            at(5.0),
            at(7.5),
            at(9.0),
            at(12.0),
            at(13.0),
        ];
        let record = timer.charge(&marks, &[], &ticks, 1.0).unwrap();
        timer.feed_record(7, &record);
        assert!(timer.take_fed().is_empty());
        timer.feed_dynamic();
        timer.feed_record(7, &record);
        let fed = timer.take_fed();
        assert_eq!(fed.len(), 1);
        let close = |a: f64, b: f64| (a - b).abs() < 1e-9;
        assert_eq!(fed[0].frame, 7);
        assert!(close(fed[0].plumes, 2.5));
        // 13 ms of span, 1 + 3 of it waiting: 9 busy.
        assert!(close(fed[0].busy, 9.0), "{fed:?}");
        assert!(timer.take_fed().is_empty());
    }

    /// The charge is the instrument, so it is held to a frame worked by
    /// hand: a hold, a gap, a submission that switches row inside, a gap,
    /// a HUD submission, and the rows summing to the span.
    #[test]
    fn a_frame_is_charged_interval_by_interval_and_sums_to_its_span() {
        let mut timer = GpuTimer::off();
        timer.level = Level::Parts;
        timer.hold_on = true;
        let marks = [
            Mark::Hold,
            Mark::Start,
            Mark::Open(Part::World),
            Mark::Switch(Part::Remade),
            Mark::Switch(Part::InteriorOpaque),
            Mark::Close,
            Mark::Open(Part::Hud),
            Mark::Close,
        ];
        // Ticks of one nanosecond, a millisecond apart and more.
        let at = |ms: f64| (ms * 1e6) as u64;
        let ticks = [
            at(0.0),
            at(10.0),
            at(10.5),
            at(12.5),
            at(13.0),
            at(16.0),
            at(17.0),
            at(17.25),
        ];
        let record = timer.charge(&marks, &[], &ticks, 1.0).unwrap();
        let row = |p: Part| record.rows[p.index()];
        let close = |a: f64, b: f64| (a - b).abs() < 1e-9;
        assert!(close(record.hold, 10.0));
        assert!(close(record.span, 7.25));
        assert!(
            close(row(Part::WorldUploads), 0.5),
            "the gap before the world's pass"
        );
        assert!(close(row(Part::World), 2.0));
        assert!(close(row(Part::Remade), 0.5));
        assert!(close(row(Part::InteriorOpaque), 3.0));
        assert!(close(row(Part::HudUploads), 1.0), "the gap before the HUD");
        assert!(close(row(Part::Hud), 0.25));
        assert!(close(record.rows.iter().sum::<f64>(), record.span));
        // With the hold off the same gaps are one row.
        timer.hold_on = false;
        let record = timer.charge(&marks, &[], &ticks, 1.0).unwrap();
        assert!(close(record.rows[Part::Between.index()], 1.5));
        assert!(close(record.rows[Part::WorldUploads.index()], 0.0));
        assert!(close(record.rows.iter().sum::<f64>(), record.span));
    }

    #[test]
    fn the_flight_lever_is_off_unless_it_names_a_level() {
        assert_eq!(Level::flight(None), Level::Off);
        assert_eq!(Level::flight(Some(" ")), Level::Off);
        assert_eq!(Level::flight(Some("off")), Level::Off);
        assert_eq!(Level::flight(Some("0")), Level::Off);
        assert_eq!(Level::flight(Some("1")), Level::Parts);
        assert_eq!(Level::flight(Some("parts")), Level::Parts);
        assert_eq!(Level::flight(Some("frame")), Level::Frame);
    }

    /// **A stereo frame's rows split by eye**, worked by hand: each eye's
    /// world pass, the first with the interior inside it, the gaps between
    /// submissions (the hold off, as in a flight) left out of the busy
    /// time, and the frame's HUD charged to neither eye.
    #[test]
    fn a_stereo_frame_splits_its_rows_by_eye_and_its_busy_time_leaves_the_gaps_out() {
        let mut timer = GpuTimer::off();
        timer.level = Level::Parts;
        timer.hold_on = false;
        let marks = [
            Mark::Start,
            Mark::Open(Part::World),
            Mark::Switch(Part::InteriorOpaque),
            Mark::Close,
            Mark::Open(Part::World),
            Mark::Close,
            Mark::Open(Part::Hud),
            Mark::Close,
        ];
        let eyes = [FRAME_WIDE, 0, 0, 0, 1, 1, FRAME_WIDE, FRAME_WIDE];
        let at = |ms: f64| (ms * 1e6) as u64;
        let ticks = [
            at(0.0),
            at(1.0),
            at(3.0),
            at(4.0),
            at(4.5),
            at(6.5),
            at(7.0),
            at(7.5),
        ];
        let record = timer.charge(&marks, &eyes, &ticks, 1.0).unwrap();
        let timed = Timed { frame: 3, record };
        let close = |a: f64, b: f64| (a - b).abs() < 1e-9;
        assert!(close(timed.span(), 7.5));
        assert!(close(timed.row(Part::World, None), 4.0));
        assert!(close(timed.row(Part::World, Some(0)), 2.0));
        assert!(close(timed.row(Part::World, Some(1)), 2.0));
        assert!(close(timed.row(Part::InteriorOpaque, Some(0)), 1.0));
        assert!(close(timed.row(Part::InteriorOpaque, Some(1)), 0.0));
        assert!(close(timed.row(Part::Between, None), 2.0));
        assert!(close(timed.row(Part::Hud, None), 0.5));
        assert!(close(
            timed.row(Part::Hud, Some(0)) + timed.row(Part::Hud, Some(1)),
            0.0
        ));
        assert!(close(timed.busy(), 5.5));
        // One cell a column, filled or empty.
        let columns = Timed::header().split(',').count();
        assert_eq!(timed.fields().split(',').count(), columns);
        assert_eq!(Timed::empty_fields().split(',').count(), columns);
        // The work span runs from the first submission, a millisecond in.
        assert!(close(timed.work_span(), 6.5));
        assert!(timed.fields().starts_with("3,7.5000,6.5000,5.5000,8,"));
    }

    #[test]
    fn the_percentile_is_the_nearest_rank() {
        let values: Vec<f64> = (1..=100).map(f64::from).collect();
        assert!((percentile(&values, 0.95) - 95.0).abs() < 1e-9);
        assert!((percentile(&[3.0], 0.95) - 3.0).abs() < 1e-9);
        assert!((percentile(&[], 0.95)).abs() < 1e-9);
    }
}
