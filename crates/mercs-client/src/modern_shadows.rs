//! **Modern shadows under Enhanced** (N18 of
//! `docs/PLAN_ENHANCED_WORLD_NEXT_PHASE.md`; ADR 0045, *Modern shadows*;
//! the map's fit is `mercs_render::shadow`, the device's half
//! `hardware::shadow_map`).
//!
//! The owner, on N08's finding that the draped footprint shadows cost 2.1 ms
//! of the CPU's frame under the remade sheets: "I'm actually happy for us to
//! remove the original game's shadow placement system and replace it with a
//! proper modern efficient shadow system instead." Classic keeps the
//! original's draped shadows (the owner confirmed it). An owner-approved
//! departure: `docs/divergences-from-the-original.md`, *N18*.
//!
//! # The lever
//!
//! `MERCS_SHADOWS=modern|draped|off` ([`Choice`]); unset (or the old `on`),
//! modern under Enhanced (and Custom) and draped under Classic. `draped`
//! under Enhanced is the control: the launch base's frame to the pixel.
//! Modern shadows need the GPU world under the Enhanced look on a hardware
//! device; where the device cannot draw them (the CPU world, which stays the
//! reference, the software rasteriser, the nearest fetch), the flight keeps
//! the draped shadows, and the log says so once.
//!
//! **With modern shadows on, the drape's support queries do not run at
//! all**: `Client::world_seen` builds no draped shadow, and so asks the
//! support nothing for one (neither the mark's height nor the footprint's
//! field), in any view: the panes and the radar's plan draw none either.
//!
//! # A frame
//!
//! Once a frame, before its views: the map is fitted to the views' enclosing
//! cone ([`Client::fit_shadows`]), the world's bodies each cascade's box
//! reaches are gathered and recorded about the frame's eye
//! ([`world_casters`], from inside the frame's own gather, so a destroyed
//! object's bookkeeping and a carried one's placement are the gather's), and
//! every cascade's casters are drawn into the map ([`record_casters`]):
//! the world (structures, remade world assets and sheets), the ground
//! relief, the props within the first cascades, the remade Mechs (the
//! player's whole body among them, cockpit or not), and the stage's own
//! faces (the archive's vehicles and Mechs). Then each view reads it through
//! its own terms ([`view_terms`]).
use crate::dressing::far_casters;
use crate::hardware::shadow_map::Asked;
use crate::views::{self, View};
use crate::{Client, reach, remake_mission, resident_world};
use mercs_campaign::ruleset::Preset;
use mercs_render::camera;
use mercs_render::device::{
    Device, ResidentDraw, ResidentFrame, ResidentWorldDraw, ResidentWorldFrame,
};
use mercs_render::math::{Mat4, Vec3};
use mercs_render::raster::{Face, Lighting, MAX_FACE_CORNERS};
use mercs_render::scene_light::SceneLight;
use mercs_render::shadow::{KeyLight, ShadowFit, ShadowTerms, ViewCone};
use mercs_render::texture::SkyAnimation;

/// **Which shadows a flight draws.**
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Choice {
    /// The shadow map from the key light (N18), Enhanced's.
    Modern,
    /// The original's footprint shadows, draped on the support; Classic's,
    /// and Enhanced's control.
    Draped,
    /// None (the original's shadow option off).
    Off,
}

impl Choice {
    /// The lever's word against the flight's preset.
    #[must_use]
    pub fn of(asked: Asked, preset: Preset) -> Self {
        match asked {
            Asked::Modern => Self::Modern,
            Asked::Draped => Self::Draped,
            Asked::Off => Self::Off,
            Asked::Preset if preset == Preset::Classic => Self::Draped,
            Asked::Preset => Self::Modern,
        }
    }

    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Modern => "modern",
            Self::Draped => "draped",
            Self::Off => "off",
        }
    }
}

/// **`MERCS_SHADOW_PROFILE=1`**: the CPU's time in the casters' gather and
/// recording, printed as a mean every 450 frames (an engineering
/// instrument, off by default).
fn profiling() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("MERCS_SHADOW_PROFILE").is_ok_and(|v| v.trim() == "1"))
}

/// The profile's buckets: the world's gather, then the recording of the
/// world, the ground, the props, the remade Mechs and the stage's faces.
const BUCKETS: [&str; 6] = ["gather", "world", "ground", "props", "remade", "faces"];

thread_local! {
    /// Seconds in each bucket, and frames, since the last print.
    static PROFILE: std::cell::Cell<([f64; 6], u32)> = const { std::cell::Cell::new(([0.0; 6], 0)) };
}

/// Charge `since`'s time to `bucket`, and return now.
fn lap(bucket: usize, since: Option<std::time::Instant>) -> Option<std::time::Instant> {
    let since = since?;
    let now = std::time::Instant::now();
    PROFILE.with(|p| {
        let (mut sums, n) = p.get();
        sums[bucket] += (now - since).as_secs_f64();
        p.set((sums, n));
    });
    Some(now)
}

/// A frame's recording is done: print the means every 450 frames.
fn profile_frame() {
    PROFILE.with(|p| {
        let (sums, n) = p.get();
        let n = n + 1;
        if n < 450 {
            p.set((sums, n));
            return;
        }
        let parts: Vec<String> = BUCKETS
            .iter()
            .zip(sums)
            .map(|(name, s)| format!("{name} {:.3}", s * 1e3 / f64::from(n)))
            .collect();
        println!(
            "shadows: CPU ms a frame over {n} frames: {}",
            parts.join(", ")
        );
        p.set(([0.0; 6], 0));
    });
}

/// **How many cascades, from the first, the props cast into**
/// (`MERCS_SHADOW_PROPS`, 0 to 4; 1 by default): chosen on cost, as the
/// brief asks. Each cascade the props cast into walks the dressing's cells
/// once more on the CPU (about 0.18 ms a frame on sig2scn1's stand-in, more
/// on a grassland's), and a prop's shadow past the first cascade's reach is
/// a few pixels across. Every prop receives the map wherever it stands.
fn prop_cascades() -> usize {
    static N: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
    *N.get_or_init(|| {
        std::env::var("MERCS_SHADOW_PROPS")
            .ok()
            .and_then(|v| v.trim().parse::<usize>().ok())
            .map_or(1, |n| n.min(mercs_render::shadow::MAX_CASCADES))
    })
}

/// A remade Mech's reach about its position, world units, for culling it
/// against a cascade: the tallest chassis stands under 20 m.
pub const MECH_REACH: f64 = 2_500.0;

/// **`MERCS_COCKPIT_SHADOW=world|off`** (G7): whether the cockpit interior's
/// sun goes dark in the world's shadow under modern shadows (`world`, the
/// default: the owner's Q72, "Yes", and 2026-10-13), or keeps only its own
/// sun tiles as before (`off`, the control: the launch base's interior).
pub const COCKPIT_LEVER: &str = "MERCS_COCKPIT_SHADOW";

/// Whether [`COCKPIT_LEVER`] leaves the cockpit in the world's shadow.
#[must_use]
pub fn cockpit_in_shadow() -> bool {
    cockpit_in_shadow_from(std::env::var(COCKPIT_LEVER).ok().as_deref())
}

/// [`cockpit_in_shadow`] for a lever's word: anything but `off` (or `0`,
/// `no`, `false`) is on.
#[must_use]
pub fn cockpit_in_shadow_from(word: Option<&str>) -> bool {
    !word.is_some_and(|w| {
        matches!(
            w.trim().to_ascii_lowercase().as_str(),
            "off" | "0" | "no" | "false"
        )
    })
}

/// **What the cockpit's lift adds to the body's reach**, world units (G7):
/// the interior's own reach about the eye (under 200 units,
/// `hardware::interior`'s `SHADOW_REACH`, 210), so its farthest point
/// still clears the body, and a metre for what the body's rest pose leaves
/// out: its walk, its arms' and torso's turns, the head's lean and bob.
pub const COCKPIT_LIFT_MARGIN: f64 = 210.0 + 100.0;

/// **The key light** a mission's shadows are cast by: its first authored
/// light where that is directional (all 79 shipped records' are), with the
/// rest of its fixed light beside it; the stand-in's sun, by its `|n · l|`
/// law, where the scene's lights are the legacy stand-in. `None` where the
/// first authored light is a point light: such a mission casts nothing.
#[must_use]
pub fn key_light(scene: Option<SceneLight>) -> Option<KeyLight> {
    match scene {
        Some(scene) => {
            let [key, fill] = scene.lights;
            if key.point {
                return None;
            }
            Some(KeyLight {
                travel: key.vector.normalised(),
                colour: key.colour,
                abs_law: false,
                ambient: scene.ambient,
                fill_travel: if fill.point {
                    Vec3::new(0.0, -1.0, 0.0)
                } else {
                    fill.vector.normalised()
                },
                fill_colour: if fill.point { [0.0; 3] } else { fill.colour },
            })
        }
        None => {
            let lighting = Lighting::default();
            let share = (1.0 - lighting.ambient) * lighting.directional;
            Some(KeyLight {
                travel: lighting.direction.normalised(),
                colour: [share; 3],
                abs_law: true,
                ambient: [lighting.ambient; 3],
                fill_travel: Vec3::new(0.0, -1.0, 0.0),
                fill_colour: [0.0; 3],
            })
        }
    }
}

impl Client {
    /// **Whether this frame draws modern shadows**: chosen, the shadow
    /// option on, and the device able (`shadow_capable`, which the frame's
    /// composition reads off the device before it gathers).
    #[must_use]
    pub(crate) fn modern_shadows(&self) -> bool {
        self.shadow_choice == Choice::Modern && self.shadows_on && self.shadow_capable.get()
    }

    /// **Read off the device whether it draws the map**, once a frame, and
    /// say once what the flight draws.
    pub(crate) fn settle_shadows(&self, device: &dyn Device) {
        let capable = device.shadow_settings().is_some() && device.holds_world();
        self.shadow_capable.set(capable);
        // Said once for each of the two states a flight's devices give (a
        // self-test draws a software frame before its hardware one).
        let state = if capable { 2 } else { 1 };
        if self.shadow_said.get() & state != 0 {
            return;
        }
        self.shadow_said.set(self.shadow_said.get() | state);
        let drawn = match (self.shadow_choice, self.shadows_on, capable) {
            (_, false, _) | (Choice::Off, _, _) => "none (MERCS_SHADOWS=off)".to_owned(),
            (Choice::Modern, true, true) => {
                let s = device.shadow_settings().unwrap_or_default();
                format!(
                    "modern: {} cascades of {}x{}, to {:.0} m, {}, from the key light {}",
                    s.cascades,
                    s.size,
                    s.size,
                    s.distance / 100.0,
                    s.shape.name(),
                    match key_light(self.scene_light) {
                        Some(k) => format!(
                            "travelling ({:.3}, {:.3}, {:.3}), colour {:.3?}{}",
                            k.travel.x,
                            k.travel.y,
                            k.travel.z,
                            k.colour,
                            if crate::resident_world::textures::authored_night(self.scene_light) {
                                ", an authored night's moon"
                            } else {
                                ""
                            }
                        ),
                        None => "(none: the first authored light is a point)".to_owned(),
                    }
                )
            }
            (Choice::Modern, true, false) => {
                "draped: modern shadows need the GPU world under the Enhanced look on a hardware device".to_owned()
            }
            (Choice::Draped, true, _) => "draped".to_owned(),
        };
        println!(
            "shadows: {drawn} (MERCS_SHADOWS={}, chosen {})",
            std::env::var(crate::hardware::shadow_map::LEVER).unwrap_or_else(|_| "unset".into()),
            self.shadow_choice.name()
        );
    }

    /// **How far towards the light the cockpit interior reads the map**
    /// (G7, [`ShadowFit::cockpit_lift`]): the player's remade body's reach
    /// towards the key light from its eye ([`remake_mission::Mission::body_reach`])
    /// and [`COCKPIT_LIFT_MARGIN`]; 0 (the interior keeps only its own sun
    /// tiles, as before) where [`COCKPIT_LEVER`] says `off` or the player is
    /// not drawn remade.
    fn cockpit_lift(&self, fit: &ShadowFit) -> f32 {
        if !cockpit_in_shadow() {
            return 0.0;
        }
        let toward = fit.axes[2].map(|c| -c);
        let reach = self.remade.as_ref().and_then(|mission| {
            let player = self.runtime.pilots[0].actor_index?;
            mission.body_reach(self.actor_chassis.get(player)?, toward)
        });
        reach.map_or(0.0, |reach| (reach.max(0.0) + COCKPIT_LIFT_MARGIN) as f32)
    }

    /// **Fit the frame's map** to `frustum`, the views' enclosing cone from
    /// `eye`, where this frame draws modern shadows; `None` otherwise.
    #[must_use]
    pub(crate) fn fit_shadows(
        &self,
        device: &dyn Device,
        eye: Vec3,
        frustum: &reach::Frustum,
    ) -> Option<ShadowFit> {
        if !self.modern_shadows() {
            return None;
        }
        let settings = device.shadow_settings()?;
        let key = key_light(self.scene_light)?;
        let cone = ViewCone {
            forward: frustum.forward,
            k_side: frustum.k_side,
            k_up: frustum.k_up,
        };
        let mut fit = ShadowFit::new(settings, key, wide(eye), &cone);
        fit.cockpit_lift = self.cockpit_lift(&fit);
        // **The last cascade from the layer the device still holds**, where
        // `MERCS_SHADOW_REFRESH` asks for it (N19; every other frame by
        // default since the owner's Q74; `MERCS_SHADOW_REFRESH=1` for none).
        let last = fit.cascades.len().saturating_sub(1);
        fit.keep_held(last, device.held_shadow_layer(last as u32));
        // **The middle cascade in turn with the last** (`MERCS_SHADOW_HOLD_
        // MIDDLE`, the Mali lane's third session; Android's default).
        if hold_middle() && last >= 2 {
            fit.keep_held_middle(device.held_shadow_layer((last - 1) as u32));
        }
        // The first fit, said once: each cascade's slice, radius and texel.
        if self.shadow_said.get() & 4 == 0 {
            self.shadow_said.set(self.shadow_said.get() | 4);
            let cascades: Vec<String> = fit
                .cascades
                .iter()
                .enumerate()
                .map(|(i, c)| {
                    format!(
                        "{:.0}-{:.0} m, a sphere of {:.1} m, texels {:.1} cm",
                        c.near / 100.0,
                        c.far / 100.0,
                        c.radius / 100.0,
                        fit.texel(i)
                    )
                })
                .collect();
            println!(
                "shadows: the first frame's cascades (the views' cone k {:.3}, {:.3}): {}",
                cone.k_side,
                cone.k_up,
                cascades.join("; ")
            );
            println!(
                "shadows: the cockpit interior {} ({COCKPIT_LEVER}={})",
                if fit.cockpit_lift > 0.0 {
                    format!(
                        "reads the world's map {:.2} m towards the light, past its own body",
                        fit.cockpit_lift / 100.0
                    )
                } else {
                    "keeps its own sun tiles alone".to_owned()
                },
                std::env::var(COCKPIT_LEVER).unwrap_or_else(|_| "unset".into())
            );
        }
        Some(fit)
    }
}

fn wide(v: Vec3) -> [f64; 3] {
    [f64::from(v.x), f64::from(v.y), f64::from(v.z)]
}

/// **The cone the map is fitted to, held still under a hit jolt** (N18B):
/// the views' enclosing cone from the `steady` camera (the jolt left out,
/// `Client::steady_placement`), each view that carries the jolt turned back
/// by the turn from the `jolted` camera to the steady one first.
///
/// The fit's slices, radii and texels follow the cone and its centres the
/// eye and the axis; fitted about the jolted camera, a jolt widened a
/// headset's cone (its eyes are steady, the jolted axis is not) from texels
/// of 7.75 to 8.5 units and moved every cascade's box, so the shadows'
/// edges and the cascades' blend moved with the cockpit. Which views carry
/// the jolt: [`View::carries_jolt`]. With no jolt the two cameras agree and
/// the cone is the views' own, to the bit.
#[must_use]
pub fn steady_cone(
    steady: camera::Placement,
    jolted: camera::Placement,
    views: &[View],
) -> reach::Frustum {
    let forward = steady.forward();
    if jolted.forward() == forward {
        return views::enclosing_frustum(steady.eye, forward, views);
    }
    let (from, to) = (axes(jolted.forward()), axes(forward));
    let back = |v: Vec3| {
        let c = from.map(|axis| axis.dot(v));
        (0..3).fold(Vec3::new(0.0, 0.0, 0.0), |sum, k| {
            Vec3::new(
                sum.x + to[k].x * c[k],
                sum.y + to[k].y * c[k],
                sum.z + to[k].z * c[k],
            )
        })
    };
    let held: Vec<View> = views
        .iter()
        .map(|view| {
            if view.carries_jolt() {
                View {
                    forward: back(view.forward),
                    up: back(view.up),
                    ..*view
                }
            } else {
                *view
            }
        })
        .collect();
    views::enclosing_frustum(steady.eye, forward, &held)
}

/// A camera's axes along `forward` with the world's up, as a view's are
/// taken: right, up, forward.
fn axes(forward: Vec3) -> [Vec3; 3] {
    let forward = forward.normalised();
    let right = forward.cross(Vec3::new(0.0, 1.0, 0.0)).normalised();
    [right, right.cross(forward), forward]
}

/// **Cascade `i`'s box as the gather's cull takes it**: the radar's
/// orthographic slab, from the box's face on the light's side, along the
/// light, its half sides the sphere's radius; and its depth.
#[must_use]
pub fn cascade_frustum(fit: &ShadowFit, i: usize) -> (reach::Frustum, f32) {
    let origin = fit.box_origin(i);
    let [_, up, forward] = fit.axes;
    let to = |v: [f64; 3]| Vec3::new(v[0] as f32, v[1] as f32, v[2] as f32);
    let r = fit.cascades.get(i).map_or(1.0, |c| c.radius) as f32;
    (
        reach::Frustum::plan(to(origin), to(forward), to(up), r, r),
        fit.depth(i) as f32,
    )
}

/// Whether a world point stands within cascade `i`'s box across the light,
/// with `margin` to spare.
fn across(fit: &ShadowFit, i: usize, at: [f64; 3], margin: f64) -> bool {
    let Some(c) = fit.cascades.get(i) else {
        return false;
    };
    let d: [f64; 3] = std::array::from_fn(|k| at[k] - c.centre[k]);
    fit.axes[..2]
        .iter()
        .all(|axis| (axis[0] * d[0] + axis[1] * d[1] + axis[2] * d[2]).abs() <= c.radius + margin)
}

/// **Whether a world box reaches cascade `i`'s box**: its corners' spread
/// along each of the light's axes against the box's, from its face on the
/// light's side to the far side of its sphere.
fn box_in(fit: &ShadowFit, i: usize, low: [f64; 3], high: [f64; 3]) -> bool {
    let Some(c) = fit.cascades.get(i) else {
        return false;
    };
    let centre: [f64; 3] = std::array::from_fn(|k| (low[k] + high[k]) * 0.5 - c.centre[k]);
    let half: [f64; 3] = std::array::from_fn(|k| (high[k] - low[k]) * 0.5);
    let spread = |axis: &[f64; 3]| -> (f64, f64) {
        let at = axis[0] * centre[0] + axis[1] * centre[1] + axis[2] * centre[2];
        let reach = axis[0].abs() * half[0] + axis[1].abs() * half[1] + axis[2].abs() * half[2];
        (at, reach)
    };
    let [right, up, travel] = &fit.axes;
    let back = c.radius + f64::from(fit.settings.reach.max(0.0));
    [right, up].iter().all(|axis| {
        let (at, reach) = spread(axis);
        at.abs() <= c.radius + reach
    }) && {
        let (at, reach) = spread(travel);
        at + reach >= -back && at - reach <= c.radius
    }
}

/// **Whether a world box lies wholly inside what [`box_in`] keeps of
/// cascade `i`** (lane sheet-batch): every box within it is then one
/// `box_in` keeps, so a cascade's gather that holds a remade sheet's whole
/// box need not ask about its cells. The same three axes, the box's every
/// corner inside the cascade's box with a unit to spare for rounding.
fn box_within(fit: &ShadowFit, i: usize, low: [f64; 3], high: [f64; 3]) -> bool {
    /// World units a held box stops short of the cascade's faces.
    const SPARE: f64 = 1.0;
    let Some(c) = fit.cascades.get(i) else {
        return false;
    };
    let centre: [f64; 3] = std::array::from_fn(|k| (low[k] + high[k]) * 0.5 - c.centre[k]);
    let half: [f64; 3] = std::array::from_fn(|k| (high[k] - low[k]).abs() * 0.5);
    let spread = |axis: &[f64; 3]| -> (f64, f64) {
        let at = axis[0] * centre[0] + axis[1] * centre[1] + axis[2] * centre[2];
        let reach = axis[0].abs() * half[0] + axis[1].abs() * half[1] + axis[2].abs() * half[2];
        (at, reach)
    };
    let [right, up, travel] = &fit.axes;
    let back = c.radius + f64::from(fit.settings.reach.max(0.0));
    [right, up].iter().all(|axis| {
        let (at, reach) = spread(axis);
        at.abs() + reach <= c.radius - SPARE
    }) && {
        let (at, reach) = spread(travel);
        at - reach >= -back + SPARE && at + reach <= c.radius - SPARE
    }
}

/// A draw's parts' rows about the frame's eye.
type PartRows = Vec<Option<[[f32; 4]; 3]>>;
/// A world sphere: its centre and radius.
type Sphere = ([f64; 3], f64);

/// **`MERCS_BLAST_CUBE_CULL=on|off`** (ADR 0148): the blast's cube draws a
/// remade Mech into a face only where its parts reach that face (on, the
/// default), or into every face (off, the control: the same map).
pub const CUBE_CULL_LEVER: &str = "MERCS_BLAST_CUBE_CULL";

/// Whether [`CUBE_CULL_LEVER`] leaves the cube's faces culled.
fn cube_cull() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| {
        !std::env::var(CUBE_CULL_LEVER).is_ok_and(|v| v.trim().eq_ignore_ascii_case("off"))
    })
}

/// **`MERCS_SHADOW_HOLD_MIDDLE=on|off`** (the Mali lane's third session): the
/// cascade before the last read from the layer its device still holds on
/// the frames the last is drawn (`ShadowFit::keep_held_middle`), so the two
/// take turns, each drawn every other frame. On the owner's phone the
/// city's props took that cascade (48 to 153 m) from 0.2 ms to 0.8. Its
/// shadows lag a frame where they are not drawn. **Unset, on on Android**
/// (the owner's word, 2026-12-02: his recorded flight's fight and city about
/// 0.35 ms cheaper, that cascade 0.56 to 0.33 ms) **and off elsewhere**, as
/// before.
pub const HOLD_MIDDLE_LEVER: &str = "MERCS_SHADOW_HOLD_MIDDLE";

fn hold_middle() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| hold_middle_from(std::env::var(HOLD_MIDDLE_LEVER).ok().as_deref()))
}

fn hold_middle_from(word: Option<&str>) -> bool {
    word.map_or(cfg!(target_os = "android"), |w| {
        matches!(w.trim().to_ascii_lowercase().as_str(), "on" | "1")
    })
}

/// **`MERCS_BLAST_CUBE_PROPS=<metres>|full|off`** (the Mali lane's third
/// session): the props drawn into the blast's cube only within so many
/// metres of the blast, the cube's whole reach (60 m at most), or none.
/// **Unset, [`ANDROID_CUBE_PROPS_METRES`] on Android** (the owner's word,
/// 2026-12-02: his recorded flight's fight 0.4 ms cheaper, the shadow map's
/// row 2.38 to 2.03, the same as with no props in the cube; a prop 30 to
/// 60 m from a blast loses that blast's shadow) **and the whole reach
/// elsewhere**, as before.
pub const CUBE_PROPS_LEVER: &str = "MERCS_BLAST_CUBE_PROPS";

/// Android's reach for the cube's props, metres ([`CUBE_PROPS_LEVER`]).
pub const ANDROID_CUBE_PROPS_METRES: f64 = 30.0;

/// [`CUBE_PROPS_LEVER`]'s reach for the props, world units: `None` for the
/// cube's own, `Some(0.0)` for none.
fn cube_props_reach() -> Option<f64> {
    static READ: std::sync::OnceLock<Option<f64>> = std::sync::OnceLock::new();
    *READ.get_or_init(|| cube_props_reach_of(std::env::var(CUBE_PROPS_LEVER).ok().as_deref()))
}

fn cube_props_reach_of(word: Option<&str>) -> Option<f64> {
    let Some(word) = word.map(str::trim) else {
        return cfg!(target_os = "android").then_some(ANDROID_CUBE_PROPS_METRES * 100.0);
    };
    if word.eq_ignore_ascii_case("off") {
        return Some(0.0);
    }
    word.parse::<f64>()
        .ok()
        .filter(|m| m.is_finite() && *m >= 0.0)
        .map(|m| m * 100.0)
}

/// **The world's casters, a list a cascade**: the bodies each cascade's
/// box reaches (with the runs no placement claims), recorded about `eye`
/// with the gather's `skipped` faces left out, keyed faces in place; then
/// the frame's carried objects and destroyed forms, `carried`, in every
/// cascade.
#[must_use]
pub fn world_casters(
    client: &Client,
    fit: &ShadowFit,
    resident: &resident_world::ResidentWorld,
    skipped: &[bool],
    eye: Vec3,
    carried: &[&[ResidentWorldDraw]],
) -> Vec<Vec<ResidentWorldDraw>> {
    let started = profiling().then(std::time::Instant::now);
    let casters = (0..fit.cascades.len())
        .map(|i| {
            // A cascade read from its held layer gathers nothing.
            if !fit.drawn.get(i).copied().unwrap_or(true) {
                return Vec::new();
            }
            let (slab, depth) = cascade_frustum(fit, i);
            let (_, mut ranges, _) = client.reach.visible(&slab, 0.0, depth);
            // L12c: the ground tally counts these as the cascade's.
            let _tally = crate::ground_tally::cascade(i);
            let mut out = resident_world::Draws::default();
            let keep = |low: [f32; 3], high: [f32; 3]| {
                box_in(fit, i, low.map(f64::from), high.map(f64::from))
            };
            // Lane sheet-batch: a sheet whose whole box the cascade holds
            // is not asked cell by cell.
            let holds = |low: [f32; 3], high: [f32; 3]| {
                box_within(fit, i, low.map(f64::from), high.map(f64::from))
            };
            let holds = resident_world::batch_on().then_some(&holds as resident_world::BoxTest<'_>);
            // **L12g: a remade sheet by its own box, as the relief.** The
            // gather's sphere is the archive's faces' (`reach::PlacedBody`),
            // not the remade sheet's that stands for them: a sheet it turns
            // away is gathered again where the cascade's cull keeps its own
            // box, and its cells are then culled by theirs (`record_where`),
            // as each relief tile by its own. `MERCS_RELIEF_UNDER_SHEETS=views`
            // keeps the sphere's cull alone. The tally counts both.
            if client.reach.mode == reach::DrawDistance::Original {
                let by_box = crate::relief_under_sheets::shadows_requested();
                for body in client
                    .reach
                    .bodies
                    .iter()
                    .filter(|b| b.sheet && !b.far_scenery)
                {
                    if reach::cull(&slab, 0.0, depth, body.centre, body.radius).is_none() {
                        continue;
                    }
                    if let Some([low, high]) = resident.remade_bounds(body.faces.clone()) {
                        let kept = keep(low, high);
                        crate::ground_tally::sheet_sphere_culled(kept);
                        if by_box && kept {
                            ranges.push(body.faces.clone());
                        }
                    }
                }
            }
            for range in ranges {
                resident.record_where_seen(
                    range,
                    skipped,
                    None,
                    eye,
                    resident_world::Pass::Scenery,
                    &mut out,
                    Some(&keep),
                    None,
                    holds,
                );
            }
            let mut draws = out.scenery;
            for list in carried {
                draws.extend(list.iter().cloned());
            }
            draws
        })
        .collect();
    lap(0, started);
    casters
}

/// **The terms a view reads the frame's map by**, from its own eye.
#[must_use]
pub fn view_terms(fit: &ShadowFit, view_eye: [f64; 3]) -> ShadowTerms {
    fit.terms(view_eye)
}

/// What a frame's casters are drawn from besides the world's.
pub struct Casters<'a> {
    pub world: &'a [Vec<ResidentWorldDraw>],
    pub remade: &'a [remake_mission::Draw],
    /// The player's own remade body, whole, where the frame draws it cut
    /// for the cockpit (`player_remade` names it in `remade`).
    pub player_whole: Option<(usize, remake_mission::Draw)>,
    /// The stage's opaque faces: the archive's actors.
    pub faces: &'a [Face],
    /// The ground relief and the floor quad that lights it.
    pub relief: Option<(&'a crate::relief_ground::ReliefGround, Face)>,
    pub sky: SkyAnimation,
}

/// **Draw every cascade's casters** into the map, about the frame's `eye`.
/// Returns how many cascades were recorded.
pub fn record_casters(
    device: &mut dyn Device,
    client: &Client,
    fit: &ShadowFit,
    eye: Vec3,
    casters: &Casters<'_>,
) -> usize {
    let eye64 = wide(eye);
    let mut recorded = 0;
    // The foliage's window on the ground (ADR 0209): its field the first
    // time, then what the cover's wear changed.
    if let Some(dressing) = client.dressing.as_ref() {
        dressing.foliage_ground(device);
        crate::lit_split::mark("casters: foliage window");
    }
    let mut at = profiling().then(std::time::Instant::now);
    // The stage's faces' middles, once for every cascade.
    let middles: Vec<Option<[f64; 3]>> = casters
        .faces
        .iter()
        .map(|face| {
            let count = face.corners.min(MAX_FACE_CORNERS);
            (count >= 3).then(|| {
                let n = count as f64;
                let mut middle = [0.0f64; 3];
                for p in &face.positions[..count] {
                    middle[0] += f64::from(p.x) / n;
                    middle[1] += f64::from(p.y) / n;
                    middle[2] += f64::from(p.z) / n;
                }
                middle
            })
        })
        .collect();
    // The remade Mechs about the eye, once for every cascade.
    let remade: Vec<&remake_mission::Draw> = casters
        .remade
        .iter()
        .enumerate()
        .map(|(index, draw)| match &casters.player_whole {
            Some((player, whole)) if *player == index => whole,
            _ => draw,
        })
        .collect();
    let parts: Vec<Vec<Option<[[f32; 4]; 3]>>> = remade
        .iter()
        .map(|draw| {
            let at = [
                draw.position[0] - eye64[0],
                draw.position[1] - eye64[1],
                draw.position[2] - eye64[2],
            ];
            draw.parts
                .iter()
                .map(|part| {
                    part.map(|rows| {
                        std::array::from_fn(|r| {
                            let mut row = rows[r].map(|v| v as f32);
                            row[3] = (rows[r][3] + at[r]) as f32;
                            row
                        })
                    })
                })
                .collect()
        })
        .collect();
    // The props each cascade drew, by layer: full detail, then far (G7).
    let mut props_census = [(
        [[0u64; crate::dressing::LAYERS]; 2],
        far_casters::Drawn::default(),
    ); mercs_render::shadow::MAX_CASCADES];
    for (i, census) in props_census.iter_mut().enumerate().take(fit.cascades.len()) {
        // A cascade read from the layer its device holds is not drawn.
        if !fit.drawn.get(i).copied().unwrap_or(true) {
            continue;
        }
        if !device.begin_shadow_casters(i as u32) {
            break;
        }
        device.hold_shadow_layer(
            i as u32,
            mercs_render::shadow::HeldLayer {
                cascade: fit.cascades[i],
                axes: fit.axes,
                age: 0,
            },
        );
        recorded += 1;
        let view_projection = fit.view_projection(i, eye64);
        let frame = ResidentWorldFrame {
            view_projection,
            eye,
            lighting: Lighting::default(),
            fog: None,
            far: f32::INFINITY,
            backface: false,
            sky: casters.sky,
            floor_texels: None,
        };
        if let Some(list) = casters.world.get(i)
            && !list.is_empty()
        {
            device.draw_world(&frame, list);
        }
        at = lap(1, at);
        crate::lit_split::mark("casters: world");
        if let Some((ground, floor)) = &casters.relief {
            // L12g: the ground tally counts these tiles as the cascade's.
            let _tally = crate::ground_tally::cascade(i);
            // L12g: the light's travel and where the cascade's box starts
            // along it, for the tiles a remade sheet already shadows.
            let light = crate::relief_under_sheets::shadows_requested().then(|| {
                let travel = fit.axes[2];
                let origin = fit.box_origin(i);
                let start: f64 = (0..3).map(|k| travel[k] * origin[k]).sum();
                (travel, start)
            });
            ground.draw_reaching(
                device,
                frame,
                eye,
                eye,
                floor,
                floor.depth_offset_steps,
                &|low, high| box_in(fit, i, low, high),
                light,
            );
        }
        at = lap(2, at);
        crate::lit_split::mark("casters: ground");
        if let Some(dressing) = client.dressing.as_ref().filter(|d| {
            client
                .resident_world
                .as_ref()
                .is_some_and(|w| d.supported_by(w))
        }) {
            // Reaching no farther than the cascade's sphere, so the props'
            // cells past it are turned away by their distance alone.
            let c = &fit.cascades[i];
            let d: f64 = (0..3)
                .map(|k| (c.centre[k] - eye64[k]).powi(2))
                .sum::<f64>()
                .sqrt();
            let near = i < prop_cascades();
            if near {
                let within = ResidentWorldFrame {
                    far: (d + c.radius) as f32,
                    ..frame
                };
                dressing.draw_casters(device, &within, eye64, eye64, client.runtime.tick);
                census.0 = dressing.last_layers.get();
            }
            // **The far casters** (G7): every copy the cascade's box holds
            // past what the full-detail props drew, in its coarsest form.
            if far_casters::wanted() {
                let reaches = |low: [f64; 3], high: [f64; 3]| box_in(fit, i, low, high);
                let across = fit.axes[2][0].hypot(fit.axes[2][2]);
                let travel = if across > 1e-9 {
                    [fit.axes[2][0] / across, fit.axes[2][2] / across]
                } else {
                    [0.0, 0.0]
                };
                let drawn = dressing.draw_far_casters(
                    device,
                    &frame,
                    eye64,
                    &far_casters::Cascade {
                        texel: f64::from(fit.texel(i)),
                        travel,
                        reaches: &reaches,
                        drawn_within: if near { d + c.radius } else { 0.0 },
                    },
                );
                census.1 = drawn;
            }
        }
        at = lap(3, at);
        crate::lit_split::mark("casters: props");
        let draws: Vec<ResidentDraw<'_>> = remade
            .iter()
            .zip(&parts)
            .filter(|(draw, _)| across(fit, i, draw.position, draw.reach))
            .map(|(draw, parts)| ResidentDraw {
                model: draw.model,
                parts,
                constants: &draw.constants,
                image: draw.image,
            })
            .collect();
        if !draws.is_empty() {
            device.draw_resident(
                &ResidentFrame {
                    view_projection,
                    eye,
                    lighting: Lighting::default(),
                    fog: None,
                    sky: casters.sky,
                },
                &draws,
            );
        }
        at = lap(4, at);
        crate::lit_split::mark("casters: Mechs");
        let faces: Vec<Face> = casters
            .faces
            .iter()
            .zip(&middles)
            .filter(|(_, middle)| middle.is_some_and(|m| across(fit, i, m, 1_000.0)))
            .map(|(face, _)| *face)
            .collect();
        if !faces.is_empty() {
            device.draw_shadow_faces(view_projection, eye, &faces);
        }
        device.end_shadow_casters();
        at = lap(5, at);
        crate::lit_split::mark("casters: faces");
    }
    // **The strongest blast's cube** (the city uplift; the owner's pick, the
    // strongest blast alone): its six faces (a blast on a Mech or a wall
    // stands above the ground it shadows: the face looking down too), as tiles
    // of its own layer, each through a perspective camera at the blast about
    // the frame's eye; the props within its reach, the remade Mechs about
    // it, and the world's casters of the first cascade that holds it.
    if let Some(blast) = fit.blast
        && device.begin_shadow_casters(blast.layer)
    {
        let apart =
            |a: [f64; 3], b: [f64; 3]| (0..3).map(|k| (a[k] - b[k]).powi(2)).sum::<f64>().sqrt();
        let from_eye = apart(blast.centre, eye64);
        let world = (0..fit.cascades.len())
            .find(|&i| {
                apart(fit.cascades[i].centre, blast.centre) + blast.reach <= fit.cascades[i].radius
            })
            .unwrap_or(fit.cascades.len().saturating_sub(1));
        // The lens is on the pilot's aim node inside the canopy. Only
        // exclude that chassis from its own cone, in all camera views.
        let emitter = blast.is_searchlight().then(|| {
            let p = client.runtime.pilots[0].mech.position;
            [p.x, p.y, p.z].map(f64::from)
        });
        let near: Vec<(&remake_mission::Draw, &PartRows)> = remade
            .iter()
            .zip(&parts)
            .filter(|(draw, _)| Some(draw.position) != emitter)
            .filter(|(draw, _)| apart(draw.position, blast.centre) <= blast.reach + draw.reach)
            .map(|(draw, parts)| (*draw, parts))
            .collect();
        // **Each Mech into the faces its parts reach** (ADR 0148): the
        // parts' spheres against each face's frustum, so a Mech beside the
        // blast is drawn into the two or three faces that see it, not all
        // six. A face it is left out of would have clipped every one of its
        // triangles. `MERCS_BLAST_CUBE_CULL=off` draws each into all six.
        let spheres: Vec<Option<Vec<Sphere>>> = near
            .iter()
            .map(|(draw, _)| {
                cube_cull()
                    .then(|| client.remade.as_ref().map(|m| m.draw_spheres(draw)))
                    .flatten()
                    .filter(|s| !s.is_empty())
            })
            .collect();
        let dressing = client.dressing.as_ref().filter(|d| {
            client
                .resident_world
                .as_ref()
                .is_some_and(|w| d.supported_by(w))
        });
        for k in 0..mercs_render::shadow::BLAST_FACES {
            device.shadow_tile(u32::try_from(k).unwrap_or(0));
            let view_projection = blast.face(k, eye64);
            #[allow(clippy::cast_possible_truncation)]
            let frame = ResidentWorldFrame {
                view_projection,
                eye,
                lighting: Lighting::default(),
                fog: None,
                far: (from_eye + blast.reach) as f32,
                backface: false,
                sky: casters.sky,
                floor_texels: None,
            };
            if let Some(list) = casters.world.get(world)
                && !list.is_empty()
            {
                device.draw_world(&frame, list);
            }
            // The props within the blast's reach of it, chosen about it
            // (`MERCS_BLAST_CUBE_PROPS` nearer, or none).
            let props_reach = cube_props_reach().map_or(blast.reach, |r| r.min(blast.reach));
            if let Some(dressing) = dressing.filter(|_| props_reach > 0.0) {
                #[allow(clippy::cast_possible_truncation)]
                let around = ResidentWorldFrame {
                    far: props_reach as f32,
                    ..frame
                };
                dressing.draw_casters(device, &around, eye64, blast.centre, client.runtime.tick);
            }
            let seen: Vec<ResidentDraw<'_>> = near
                .iter()
                .zip(&spheres)
                .filter(|(_, spheres)| {
                    spheres.as_ref().is_none_or(|spheres| {
                        spheres
                            .iter()
                            .any(|&(centre, radius)| blast.face_reaches(k, centre, radius))
                    })
                })
                .map(|((draw, parts), _)| ResidentDraw {
                    model: draw.model,
                    parts,
                    constants: &draw.constants,
                    image: draw.image,
                })
                .collect();
            if !seen.is_empty() {
                device.draw_resident(
                    &ResidentFrame {
                        view_projection,
                        eye,
                        lighting: Lighting::default(),
                        fog: None,
                        sky: casters.sky,
                    },
                    &seen,
                );
            }
        }
        device.end_shadow_casters();
    }
    if at.is_some() {
        profile_frame();
    }
    if crate::hardware::shadow_map::census_wanted() {
        let n = fit.cascades.len();
        let near: Vec<_> = props_census[..n].iter().map(|c| c.0).collect();
        let far: Vec<_> = props_census[..n]
            .iter()
            .map(|c| [c.1.copies, c.1.triangles])
            .collect();
        println!(
            "shadows: census, props by cascade as [copies, triangles] of [trees, shrubs, grass, rocks, street props]: full detail {near:?}; far casters {far:?}"
        );
    }
    recorded
}

/// The stage's inverse for a view whose projection about its eye is
/// `about_eye` (N18; `hardware::shadow_map::stage_inverse`).
#[must_use]
pub fn stage_inverse(about_eye: Mat4) -> Option<[[f32; 4]; 3]> {
    crate::hardware::shadow_map::stage_inverse(about_eye)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `MERCS_BLAST_CUBE_PROPS`: metres to world units, `off` none, `full`
    /// or a word it does not read the cube's own reach; unset, 30 m on
    /// Android and the cube's own reach elsewhere.
    #[test]
    fn the_middle_hold_lever_is_off_unless_asked() {
        assert_eq!(hold_middle_from(None), cfg!(target_os = "android"));
        assert!(!hold_middle_from(Some("off")));
        assert!(hold_middle_from(Some("on")));
        assert!(hold_middle_from(Some(" 1 ")));
    }

    #[test]
    fn the_cube_props_lever_reads_metres_or_off() {
        assert_eq!(
            cube_props_reach_of(None),
            cfg!(target_os = "android").then_some(3_000.0)
        );
        assert_eq!(cube_props_reach_of(Some("full")), None);
        assert_eq!(cube_props_reach_of(Some("off")), Some(0.0));
        assert_eq!(cube_props_reach_of(Some(" 30 ")), Some(3_000.0));
        assert_eq!(cube_props_reach_of(Some("0")), Some(0.0));
        assert_eq!(cube_props_reach_of(Some("-5")), None);
        assert_eq!(cube_props_reach_of(Some("near")), None);
    }

    /// **Modern under Enhanced and Custom, draped under Classic**, unless the
    /// lever names one.
    #[test]
    fn the_preset_decides_unless_the_lever_names_one() {
        assert_eq!(Choice::of(Asked::Preset, Preset::Enhanced), Choice::Modern);
        assert_eq!(Choice::of(Asked::Preset, Preset::Custom), Choice::Modern);
        assert_eq!(Choice::of(Asked::Preset, Preset::Classic), Choice::Draped);
        assert_eq!(Choice::of(Asked::Draped, Preset::Enhanced), Choice::Draped);
        assert_eq!(Choice::of(Asked::Modern, Preset::Classic), Choice::Modern);
        assert_eq!(Choice::of(Asked::Off, Preset::Enhanced), Choice::Off);
    }

    /// **The key light is the first authored light**, with the rest of the
    /// fixed light beside it; the stand-in's sun by its `|n · l|` law; and
    /// nothing where the first light is a point.
    #[test]
    fn the_key_light_is_the_first_authored_light() {
        let mut scene = SceneLight::default();
        scene.lights[0].vector = Vec3::new(-1.0, -1.0, 0.0);
        scene.lights[0].colour = [1.0, 1.0, 0.8];
        scene.lights[0].point = false;
        let key = key_light(Some(scene)).expect("a key");
        assert!((key.travel.x + std::f32::consts::FRAC_1_SQRT_2).abs() < 1e-6);
        assert_eq!(key.colour, [1.0, 1.0, 0.8]);
        assert!(!key.abs_law);
        // The default's second light is a point: no fill.
        assert_eq!(key.fill_colour, [0.0; 3]);
        let legacy = key_light(None).expect("the stand-in");
        assert!(legacy.abs_law);
        scene.lights[0].point = true;
        assert!(key_light(Some(scene)).is_none());
    }

    /// **A hit jolt moves no cascade** (N18B): fitted from the steady camera
    /// and the steady cone, the jolted frame's map is the still frame's, on
    /// the desktop (whose view the jolt turns) and in a headset (whose eyes
    /// see the world from the still eye, the jolt on their cockpit aim).
    /// The control: fitted about the jolted camera, as N18 fitted it, the
    /// headset's texels and boxes move.
    #[test]
    fn a_jolt_moves_no_cascade() {
        use mercs_render::shadow::{FitShape, ShadowSettings};
        use views::{Aim, Lens, Tangents};
        let key = KeyLight {
            travel: Vec3::new(-1.0, -1.0, 0.3).normalised(),
            colour: [1.0, 1.0, 0.8],
            abs_law: false,
            ambient: [0.2, 0.2, 0.1],
            fill_travel: Vec3::new(1.0, 1.0, 0.0).normalised(),
            fill_colour: [0.4, 0.4, 0.2],
        };
        // The coordinator's case: a cockpit at x 44,447, a side hit's
        // shift and turn.
        let eye = Vec3::new(44_447.0, 791.0, 85_500.0);
        let still = camera::Placement::looking(eye, camera::direction(-90.0, 0.0));
        let thrown = camera::Placement::looking(
            Vec3::new(eye.x - 14.110_813, eye.y + 2.822_162_4, eye.z - 4.233_244),
            camera::direction(-91.693_3, -5.644_325),
        );
        assert_ne!(still.forward(), thrown.forward(), "the jolt turns the view");
        // Both fits: about the eye (N19's default) and about the view's cone
        // (N18's, which N18B's fix was made for).
        for shape in [FitShape::Eye, FitShape::View] {
            let fit = |eye: Vec3, cone: &reach::Frustum| {
                let cone = ViewCone {
                    forward: cone.forward,
                    k_side: cone.k_side,
                    k_up: cone.k_up,
                };
                let settings = ShadowSettings {
                    shape,
                    ..ShadowSettings::default()
                };
                ShadowFit::new(settings, key, wide(eye), &cone)
            };
            let same = |a: &ShadowFit, b: &ShadowFit| {
                a.cascades.len() == b.cascades.len()
                    && a.cascades.iter().zip(&b.cascades).all(|(a, b)| {
                        a.radius == b.radius
                            && (0..3).all(|k| (a.centre[k] - b.centre[k]).abs() < 0.1)
                    })
            };
            // The desktop: its one view turns with the jolt.
            let desktop = |at: camera::Placement| View::desktop((1920, 1080), at.forward(), 1.0);
            let at_rest = fit(still.eye, &steady_cone(still, still, &[desktop(still)]));
            let jolted = fit(still.eye, &steady_cone(still, thrown, &[desktop(thrown)]));
            assert!(
                same(&at_rest, &jolted),
                "the desktop's jolt moves no cascade"
            );
            // A headset's eye under the owner's rule: the world from the still
            // eye, its cockpit aim from the jolted one.
            let eye_view = |aim: camera::Placement| View {
                lens: Lens::OffAxis(Tangents::of_angles(-0.9, 0.85, -0.95, 0.8)),
                cockpit: Some(Aim {
                    forward: aim.forward(),
                    up: Vec3::new(0.0, 1.0, 0.0),
                    offset: Vec3::new(0.0, 0.0, 0.0),
                    near: 1.0,
                }),
                ..View::desktop((1024, 1024), still.forward(), 1.0)
            };
            let headset_rest = fit(still.eye, &steady_cone(still, still, &[eye_view(still)]));
            let headset_jolted = fit(still.eye, &steady_cone(still, thrown, &[eye_view(thrown)]));
            assert!(
                same(&headset_rest, &headset_jolted),
                "a headset's jolt moves no cascade"
            );
            let n18 = fit(
                thrown.eye,
                &views::enclosing_frustum(thrown.eye, thrown.forward(), &[eye_view(thrown)]),
            );
            match shape {
                // The control about the eye: fitted from the jolted camera, the
                // cascades move with its eye.
                FitShape::Eye => assert!(
                    !same(&n18, &headset_rest),
                    "the control: about the jolted camera the cascades move"
                ),
                FitShape::View => assert!(
                    n18.texel(0) > headset_rest.texel(0),
                    "the control: about the jolted camera the texels widen ({} against {})",
                    n18.texel(0),
                    headset_rest.texel(0)
                ),
            }
        }
    }

    /// **Lane sheet-batch: a box a cascade holds has no box within it that
    /// the cascade's cull turns away**; a box across the cascade's side is
    /// kept and not held.
    #[test]
    fn a_box_a_cascade_holds_has_every_box_within_it_kept() {
        use mercs_render::shadow::ShadowSettings;
        let key = KeyLight {
            travel: Vec3::new(-1.0, -1.0, 0.3).normalised(),
            colour: [1.0, 1.0, 0.8],
            abs_law: false,
            ambient: [0.2, 0.2, 0.1],
            fill_travel: Vec3::new(1.0, 1.0, 0.0).normalised(),
            fill_colour: [0.4, 0.4, 0.2],
        };
        let eye = Vec3::new(44_447.0, 791.0, 85_500.0);
        let at = camera::Placement::looking(eye, camera::direction(-90.0, 0.0));
        let view = View::desktop((1920, 1080), at.forward(), 1.0);
        let cone = steady_cone(at, at, &[view]);
        let cone = ViewCone {
            forward: cone.forward,
            k_side: cone.k_side,
            k_up: cone.k_up,
        };
        let fit = ShadowFit::new(ShadowSettings::default(), key, wide(eye), &cone);
        assert!(!fit.cascades.is_empty());
        let mut state = 0x9e37_79b9_7f4a_7c15u64;
        let mut next = move || {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            (state >> 11) as f64 / (1u64 << 53) as f64
        };
        let (mut held, mut across) = (0, 0);
        for i in 0..fit.cascades.len() {
            let c = fit.cascades[i];
            for _ in 0..3_000 {
                let size = 50.0 + next() * c.radius * 0.6;
                let middle: [f64; 3] =
                    std::array::from_fn(|k| c.centre[k] + (next() - 0.5) * 3.0 * c.radius);
                let low = middle.map(|v| v - size);
                let high = middle.map(|v| v + size);
                if !box_within(&fit, i, low, high) {
                    across += usize::from(box_in(&fit, i, low, high));
                    continue;
                }
                held += 1;
                assert!(box_in(&fit, i, low, high), "a held box is kept");
                for _ in 0..16 {
                    let a: [f64; 3] = std::array::from_fn(|k| low[k] + next() * (high[k] - low[k]));
                    let b: [f64; 3] = std::array::from_fn(|k| low[k] + next() * (high[k] - low[k]));
                    let part_low: [f64; 3] = std::array::from_fn(|k| a[k].min(b[k]));
                    let part_high: [f64; 3] = std::array::from_fn(|k| a[k].max(b[k]));
                    assert!(box_in(&fit, i, part_low, part_high), "a part of a held box");
                    assert!(box_in(&fit, i, part_low, part_low), "a point of a held box");
                }
                for corner in 0..8 {
                    let p: [f64; 3] = std::array::from_fn(|k| {
                        if corner >> k & 1 == 0 {
                            low[k]
                        } else {
                            high[k]
                        }
                    });
                    assert!(box_in(&fit, i, p, p), "a held box's corner");
                }
            }
        }
        assert!(held > 100 && across > 100, "{held} held, {across} across");
    }

    /// **The cockpit's lever** (G7): in the world's shadow unless `off`.
    #[test]
    fn the_cockpit_is_in_the_worlds_shadow_unless_the_lever_says_off() {
        assert!(cockpit_in_shadow_from(None));
        assert!(cockpit_in_shadow_from(Some("world")));
        assert!(!cockpit_in_shadow_from(Some(" OFF ")));
        assert!(!cockpit_in_shadow_from(Some("0")));
    }

    /// A GPU test that hangs is aborted after two minutes rather than left
    /// holding the GPU (`hardware::world`'s tests).
    struct Watchdog(std::sync::mpsc::Sender<()>);

    fn watchdog(test: &'static str) -> Watchdog {
        const LIMIT: std::time::Duration = std::time::Duration::from_secs(120);
        let (done, wait) = std::sync::mpsc::channel::<()>();
        std::thread::spawn(move || {
            if let Err(std::sync::mpsc::RecvTimeoutError::Timeout) = wait.recv_timeout(LIMIT) {
                eprintln!("{test}: no result in {LIMIT:?}; aborting to release the GPU");
                std::process::abort();
            }
        });
        Watchdog(done)
    }

    impl Drop for Watchdog {
        fn drop(&mut self) {
            let _ = self.0.send(());
        }
    }

    /// `scene` from the remade Catapult's cockpit under Enhanced, powered
    /// and a second in, as the self-test's frames are; the props on where
    /// `dressing` (made before the first frame, `MERCS_DRESSING_WAIT`, which
    /// the caller sets), off otherwise.
    fn flight(scene: &str, dressing: bool) -> crate::Client {
        use mercs_app::input::ActionState;
        use mercs_app::runner::Simulation;
        use mercs_campaign::ruleset::Ruleset;
        let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ names the archive");
        let bytes = std::fs::read(&path).expect("the archive reads");
        let arguments: Vec<String> = [scene, "--mech", "catapult"].map(String::from).to_vec();
        let mut ruleset = Ruleset::ENHANCED;
        ruleset.presentation.mech_models = mercs_campaign::ruleset::MechModels::Remade;
        crate::campaign::pin_ruleset(Some(ruleset));
        crate::dressing::pin(Some(if dressing {
            crate::dressing::Choice::On { density: 1.0 }
        } else {
            crate::dressing::Choice::Off
        }));
        let built = crate::build_mission(
            &bytes,
            &path,
            &arguments,
            Some("catapult".to_owned()),
            None,
            crate::audio::SoundHost::null(&bytes),
        );
        crate::dressing::pin(None);
        crate::campaign::pin_ruleset(None);
        let mut client = built.expect("the mission builds").client;
        client.boot_watch.skip = true;
        client.runtime.pilots[0].mech.power = mercs_sim::movement::PowerState::default();
        for _ in 0..181 {
            client.step(&ActionState::default());
            client.leave_cockpit_due();
        }
        client.hud_off = true;
        client
    }

    /// The mission's images, Mechs (with the cockpit's interior) and world
    /// made resident on `device`, as a flight's device holds them, and the
    /// world lent to `client` for the GPU world.
    fn hold(client: &mut crate::Client, device: &mut crate::hardware::Hardware) {
        device.upload_images(&client.world.images);
        client
            .remade
            .as_ref()
            .expect("the Catapult is drawn remade")
            .upload(device)
            .expect("the device holds the remade Mechs");
        let floor = client.ground.face(0.0, 0.0, crate::GROUND_ALBEDO);
        let world =
            crate::resident_world::ResidentWorld::of(&client.world, &client.reach, floor.as_ref());
        assert!(world.upload(
            &client.world,
            floor.as_ref(),
            crate::resident_world::fan(),
            device
        ));
        client.resident_world = Some(world);
    }

    /// **A turned view records the same casters** (G7; N19's rule, no
    /// caster culled by where a view looks): `sig2scn1` from the remade
    /// Catapult's cockpit with the props on, the GPU world, every cascade
    /// drawn each frame; the frame's one view turned through yaw and pitch
    /// about the same eye, and the map's casters by cascade (the world's,
    /// the ground's, the props' near and far, the remade Mechs') the same
    /// for every turn. N19's `a_turned_view_moves_no_world_points_shadow`
    /// holds the fit still; this holds what is drawn into it. The stage's
    /// own faces (the archive's actors) come from the view's gather (N18B's
    /// open question, the owner's Q73 since closed) and are said, not held.
    /// The control: fitted about the view's cone (`MERCS_SHADOW_FIT=view`),
    /// the cascades' boxes turn with the view and so do their casters.
    #[test]
    #[ignore = "needs original MW2.PRJ and the GPU"]
    fn a_turned_view_records_the_same_casters() {
        use crate::hardware::Hardware;
        let mut env = crate::test_switches::Environment::hold();
        env.set("MERCS_SHADOW_REFRESH", "1");
        env.set("MERCS_SHADOWS", "modern");
        env.set(crate::dressing::WAIT_LEVER, "1");
        env.remove(far_casters::LEVER);
        let mut client = flight("sig2scn1", true);
        let size = (640u32, 360u32);
        let turns = [
            (0.0f32, 0.0f32),
            (90.0, 0.0),
            (180.0, 0.0),
            (270.0, 0.0),
            (45.0, -40.0),
        ];
        let mut census_of = |fit: &str| -> Vec<crate::hardware::shadow_map::Census> {
            let _watchdog = watchdog("a_turned_view_records_the_same_casters");
            env.set(crate::hardware::shadow_map::FIT_LEVER, fit);
            let mut device = Hardware::headless(size.0, size.1).expect("a GPU adapter");
            hold(&mut client, &mut device);
            let mut layer = mercs_render::raster::Framebuffer::new(1, 1);
            let ahead = client.placement(crate::ViewMode::Cockpit).forward();
            let heading = ahead.x.atan2(ahead.z);
            let censuses = turns
                .iter()
                .map(|&(yaw, pitch)| {
                    let (h, p) = (heading + yaw.to_radians(), pitch.to_radians());
                    let forward = Vec3::new(p.cos() * h.sin(), p.sin(), p.cos() * h.cos());
                    let view = View::desktop(size, forward, 1.0);
                    crate::compose_hardware_views(
                        &mut device,
                        &client,
                        crate::ViewMode::Cockpit,
                        None,
                        &mut layer,
                        Some(&[view]),
                    )
                    .expect("the frame composes")
                    .expect("the frame was drawn");
                    device.shadow_census()
                })
                .collect();
            client.resident_world = None;
            censuses
        };
        let about_eye = census_of("eye");
        for (turn, census) in turns.iter().zip(&about_eye) {
            println!(
                "g7: turned {turn:?}: calls {:?}, triangles [world, ground, props, remade] {:?}, the stage's faces {:?}",
                census.calls, census.triangles, census.face_triangles
            );
        }
        let first = about_eye[0];
        assert!(
            first.triangles.iter().skip(1).any(|t| t[2] > 0),
            "the props cast past the first cascade: {:?}",
            first.triangles
        );
        for (turn, census) in turns.iter().zip(&about_eye).skip(1) {
            assert_eq!(
                census.triangles, first.triangles,
                "turned {turn:?}, the casters moved with the view"
            );
        }
        // The control: N18's fit about the view's cone.
        let view = census_of("view");
        let moved = view
            .iter()
            .skip(1)
            .any(|c| c.triangles != view[0].triangles);
        assert!(
            moved,
            "the control: fitted about the view's cone, the casters turn with it"
        );
    }

    /// The pixels two frames differ in, in RGB, within `rect` (x, y, w, h),
    /// and the most any channel moved.
    fn differing(
        a: &mercs_render::raster::Framebuffer,
        b: &mercs_render::raster::Framebuffer,
        rect: (u32, u32, u32, u32),
    ) -> (usize, u8) {
        let (x0, y0, w, h) = rect;
        let mut count = 0;
        let mut most = 0u8;
        for y in y0..y0 + h {
            for x in x0..x0 + w {
                let at = (y * a.width + x) as usize;
                let (p, q) = (a.colour[at], b.colour[at]);
                let moved = (0..3).map(|c| p[c].abs_diff(q[c])).max().unwrap_or(0);
                if moved > 0 {
                    count += 1;
                    most = most.max(moved);
                }
            }
        }
        (count, most)
    }

    /// **The cockpit walks from the sun into a building's shadow** (G7's
    /// review; an instrument, ignored): `sig2scn1`'s tallest standing
    /// structure, the remade Catapult set down step by step along a line
    /// that crosses the edge of its shadow, facing the sun, its eye walking
    /// from where the sun reaches it into where the structure hides it. Each
    /// step drawn from the cockpit on the desktop and by a stand-in pair of
    /// headset eyes side by side, with the cockpit in the world's shadow
    /// (the default) and without (`MERCS_COCKPIT_SHADOW=off`); the pixels
    /// the two differ in are what the world's shadow takes from the
    /// interior. Held: two draws of one state agree to the pixel (the frame
    /// is still); in the sun the interior is the same either way (it does
    /// not shadow itself through the world's map); in the shadow it is
    /// darker, on the desktop and in both eyes. `MERCS_RENDER_OUT` gets each
    /// step's frames; `MERCS_G7_STEPS` the steps (24).
    #[test]
    #[ignore = "needs original MW2.PRJ and the GPU; frames to MERCS_RENDER_OUT"]
    fn the_cockpit_walks_into_a_buildings_shadow() {
        use crate::hardware::Hardware;
        use views::{Aim, Lens, Tangents};
        let mut env = crate::test_switches::Environment::hold();
        env.set("MERCS_SHADOW_REFRESH", "1");
        env.set("MERCS_SHADOWS", "modern");
        env.set("MERCS_RELIEF", "off");
        env.remove(COCKPIT_LEVER);
        // The walk takes the Mech past the edge of the dash's radar map,
        // which is then drawn again on a thread: not waited for, the new map
        // can arrive between a step's two draws of one state.
        let _maps = crate::radar_map::wait_on_this_thread();
        let out = std::env::var("MERCS_RENDER_OUT")
            .ok()
            .map(std::path::PathBuf::from);
        let steps: usize = std::env::var("MERCS_G7_STEPS")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(24);
        let mut client = flight("sig2scn1", false);
        let key = key_light(client.scene_light).expect("a key light");
        let sun = Vec3::new(-key.travel.x, -key.travel.y, -key.travel.z).normalised();
        // Every standing structure's box.
        let boxes: Vec<([f32; 3], [f32; 3])> = client
            .static_faces
            .iter()
            .filter_map(|entry| {
                let mut low = [f32::MAX; 3];
                let mut high = [f32::MIN; 3];
                for range in &entry.standing {
                    for face in &client.world.faces[range.clone()] {
                        for p in &face.positions[..face.corners.min(MAX_FACE_CORNERS)] {
                            for (k, v) in [p.x, p.y, p.z].into_iter().enumerate() {
                                low[k] = low[k].min(v);
                                high[k] = high[k].max(v);
                            }
                        }
                    }
                }
                (low[0] <= high[0]).then_some((low, high))
            })
            .collect();
        let (low, high) = boxes
            .iter()
            .copied()
            .filter(|(l, h)| {
                let tall = h[1] - l[1];
                (1_500.0..12_000.0).contains(&tall) && h[0] - l[0] >= 800.0 && h[2] - l[2] >= 800.0
            })
            .max_by(|a, b| (a.1[1] - a.0[1]).total_cmp(&(b.1[1] - b.0[1])))
            .expect("a structure 15 to 120 m tall, 8 m across");
        println!(
            "g7: {} structures; the tallest standing 15 to 120 m: {low:?} to {high:?}; the sun {sun:?}",
            boxes.len()
        );
        let eye_height = client.placement(crate::ViewMode::Cockpit).eye.y
            - client.runtime.pilots[0].mech.position.y;
        // Where the eye must stand for the sun to reach it through the
        // structure's middle, 60% up it.
        let ground = low[1];
        let middle = Vec3::new(
            (low[0] + high[0]) * 0.5,
            low[1] + (high[1] - low[1]) * 0.6,
            (low[2] + high[2]) * 0.5,
        );
        let along = (middle.y - (ground + eye_height)) / sun.y;
        let eye_in_shadow = Vec3::new(
            middle.x - sun.x * along,
            ground + eye_height,
            middle.z - sun.z * along,
        );
        // Sideways to the sun, out of the shadow and into the light.
        let across = Vec3::new(sun.z, 0.0, -sun.x).normalised();
        let half = [low[0], high[0]]
            .iter()
            .flat_map(|&x| [low[2], high[2]].map(move |z| (x, z)))
            .map(|(x, z)| (x - middle.x) * across.x + (z - middle.z) * across.z)
            .fold(0.0f32, |m, d| m.max(d.abs()));
        let from = half + 1_200.0;
        let heading = sun.x.atan2(sun.z).to_degrees();
        // Whether the ray from `eye` towards the sun meets a box.
        let meets = |eye: Vec3, (low, high): ([f32; 3], [f32; 3])| -> bool {
            let (mut near, mut far) = (0.0f32, f32::MAX);
            for (k, (o, d)) in [(eye.x, sun.x), (eye.y, sun.y), (eye.z, sun.z)]
                .into_iter()
                .enumerate()
            {
                if d.abs() < 1e-6 {
                    if o < low[k] || o > high[k] {
                        return false;
                    }
                    continue;
                }
                let (a, b) = ((low[k] - o) / d, (high[k] - o) / d);
                near = near.max(a.min(b));
                far = far.min(a.max(b));
            }
            near <= far
        };
        let desktop = (1280u32, 720u32);
        let eye = (768u32, 768u32);
        let mut on_desktop = Hardware::headless(desktop.0, desktop.1).expect("a GPU adapter");
        let mut on_pair = Hardware::headless(eye.0 * 2, eye.1).expect("a GPU adapter");
        hold(&mut client, &mut on_desktop);
        let held_desktop = client.resident_world.take();
        hold(&mut client, &mut on_pair);
        let held_pair = client.resident_world.take();
        let mut held = [held_desktop, held_pair];
        let mut layer = mercs_render::raster::Framebuffer::new(1, 1);
        let mut rows = Vec::new();
        for device in [&mut on_desktop, &mut on_pair] {
            let pair_device = device.size().0 == eye.0 * 2;
            client.resident_world = held[usize::from(pair_device)].take();
            let ahead = client.placement(crate::ViewMode::Cockpit).forward();
            let size = device.size();
            crate::compose_hardware_views(
                device,
                &client,
                crate::ViewMode::Cockpit,
                None,
                &mut layer,
                Some(&[View::desktop(size, ahead, 1.0)]),
            )
            .expect("the frame composes")
            .expect("the frame was drawn");
            held[usize::from(pair_device)] = client.resident_world.take();
        }
        for step in 0..=steps {
            let _watchdog = watchdog("the_cockpit_walks_into_a_buildings_shadow");
            let t = 1.0 - step as f32 / steps as f32;
            let at = Vec3::new(
                eye_in_shadow.x + across.x * from * t,
                0.0,
                eye_in_shadow.z + across.z * from * t,
            );
            let y = client.runtime.support.height_at(at.x, at.z, ground);
            {
                let mech = &mut client.runtime.pilots[0].mech;
                mech.position.x = at.x;
                mech.position.y = y;
                mech.position.z = at.z;
                mech.heading_degrees = heading;
            }
            let placement = client.placement(crate::ViewMode::Cockpit);
            let forward = placement.forward();
            let right = forward.cross(Vec3::new(0.0, 1.0, 0.0)).normalised();
            let fov = client.fov_y(crate::ViewMode::Cockpit);
            let pair: Vec<View> = views::side_by_side(eye.0, eye.1)
                .into_iter()
                .zip([-3.2f32, 3.2])
                .map(|(rect, side)| {
                    let offset = Vec3::new(right.x * side, right.y * side, right.z * side);
                    View {
                        rect,
                        lens: Lens::OffAxis(Tangents::of_angles(-0.9, 0.9, -0.9, 0.9)),
                        forward,
                        up: Vec3::new(0.0, 1.0, 0.0),
                        offset,
                        cockpit: Some(Aim {
                            forward,
                            up: Vec3::new(0.0, 1.0, 0.0),
                            offset,
                            near: crate::vr_head::VR_COCKPIT_NEAR,
                        }),
                    }
                })
                .collect();
            let mut draw = |pair_device: bool, word: Option<&str>| {
                match word {
                    Some(w) => env.set(COCKPIT_LEVER, w),
                    None => env.remove(COCKPIT_LEVER),
                }
                let (device, views) = if pair_device {
                    (&mut on_pair, pair.clone())
                } else {
                    (&mut on_desktop, vec![View::desktop(desktop, forward, fov)])
                };
                client.resident_world = held[usize::from(pair_device)].take();
                crate::compose_hardware_views(
                    device,
                    &client,
                    crate::ViewMode::Cockpit,
                    None,
                    &mut layer,
                    Some(&views),
                )
                .expect("the frame composes")
                .expect("the frame was drawn");
                held[usize::from(pair_device)] = client.resident_world.take();
                device.read_back().expect("the frame reads back")
            };
            let lit_desktop = draw(false, None);
            let again_desktop = draw(false, None);
            let off_desktop = draw(false, Some("off"));
            let lit_pair = draw(true, None);
            let off_pair = draw(true, Some("off"));
            env.remove(COCKPIT_LEVER);
            let still = differing(&lit_desktop, &again_desktop, (0, 0, desktop.0, desktop.1)).0;
            let taken = differing(&lit_desktop, &off_desktop, (0, 0, desktop.0, desktop.1));
            let left = differing(&lit_pair, &off_pair, (0, 0, eye.0, eye.1));
            let right_eye = differing(&lit_pair, &off_pair, (eye.0, 0, eye.0, eye.1));
            let eye_world = placement.eye;
            let shadowed = meets(eye_world, (low, high));
            let open = !boxes.iter().any(|b| meets(eye_world, *b));
            println!(
                "g7: step {step:2}: eye ({:.0}, {:.0}, {:.0}), the sun hidden by the structure {shadowed}, by none {open}; desktop: two draws differ in {still} px, the world's shadow takes {} px (at most {} levels); the pair: left {} px, right {} px",
                eye_world.x, eye_world.y, eye_world.z, taken.0, taken.1, left.0, right_eye.0
            );
            rows.push((step, shadowed, still, taken.0, left.0, right_eye.0, open));
            if let Some(out) = &out {
                std::fs::create_dir_all(out).expect("the folder");
                for (frame, name) in [
                    (&lit_desktop, "desktop"),
                    (&off_desktop, "desktop-off"),
                    (&lit_pair, "pair"),
                    (&off_pair, "pair-off"),
                ] {
                    let bytes: Vec<u8> = frame.colour.iter().flatten().copied().collect();
                    image::RgbaImage::from_raw(frame.width, frame.height, bytes)
                        .expect("an image")
                        .save(out.join(format!("{name}-{step:02}.png")))
                        .expect("the frame written");
                }
            }
        }
        client.resident_world = None;
        assert!(
            rows.iter().all(|r| r.2 == 0),
            "a still frame draws the same twice"
        );
        // In the sun (no structure towards it, the interior drawn the same
        // either way), the interior does not shadow itself through the map;
        // the world's sheets (a canyon wall) may still hide the sun where no
        // structure does, so an open sky alone is not held to nought.
        let sunlit: Vec<_> = rows
            .iter()
            .filter(|r| r.6 && (r.3, r.4, r.5) == (0, 0, 0))
            .collect();
        assert!(
            !sunlit.is_empty(),
            "somewhere on the walk the sun reaches the cockpit and the interior is the same either way: {rows:?}"
        );
        // Wherever the structure hides the sun, the interior is darker, on
        // the desktop and in both eyes. The desktop's floor is half a
        // percent of its frame (1 until the owner's Blender pass of
        // 2026-11-30 lowered the Catapult's glare shields: their flat tops,
        // what the sun lit in the desktop's view, went from 32,301 pixels of
        // shadow to 6,464, the shields' edges).
        let floor = (desktop.0 * desktop.1 / 200) as usize;
        let eye_floor = (eye.0 * eye.1 / 100) as usize;
        for row in rows.iter().filter(|r| r.1) {
            assert!(
                row.3 > floor && row.4 > eye_floor && row.5 > eye_floor,
                "in the shadow the interior is darker, on the desktop and in both eyes: {row:?}"
            );
        }
        assert!(
            rows.last().is_some_and(|r| r.1),
            "the walk ends in the structure's shadow"
        );
    }

    /// **Where the trees stand** (G7's evidence; an instrument, ignored):
    /// for `MERCS_G7_SCENE` (`bet1scn1`), the player's place and, within a
    /// kilometre of it, the five 50 m squares holding the most trees, each
    /// with a tree's foot in it: where the far casters' frames are taken
    /// from (`MERCS_INSPECT`).
    #[cfg(feature = "instruments")]
    #[test]
    #[ignore = "needs original MW2.PRJ"]
    fn where_the_trees_stand() {
        let mut env = crate::test_switches::Environment::hold();
        env.set(crate::dressing::WAIT_LEVER, "1");
        let scene = std::env::var("MERCS_G7_SCENE").unwrap_or_else(|_| "bet1scn1".into());
        let client = flight(&scene, true);
        let me = client.runtime.pilots[0].mech.position;
        let trees = client
            .dressing
            .as_ref()
            .map_or_else(Vec::new, crate::dressing::Dressing::trees);
        let mut squares: std::collections::BTreeMap<(i64, i64), (usize, [f64; 3])> =
            std::collections::BTreeMap::new();
        for (at, _) in &trees {
            if (at[0] - f64::from(me.x)).hypot(at[2] - f64::from(me.z)) > 100_000.0 {
                continue;
            }
            let key = (
                (at[0] / 5_000.0).floor() as i64,
                (at[2] / 5_000.0).floor() as i64,
            );
            let entry = squares.entry(key).or_insert((0, *at));
            entry.0 += 1;
        }
        let mut ranked: Vec<_> = squares.into_iter().collect();
        ranked.sort_by_key(|b| std::cmp::Reverse(b.1.0));
        println!(
            "g7: {scene}: the player at ({:.0}, {:.0}, {:.0}), {} trees",
            me.x,
            me.y,
            me.z,
            trees.len()
        );
        for ((x, z), (count, at)) in ranked.iter().take(5) {
            println!(
                "g7: {scene}: the square at ({}, {}) holds {count} trees; one at ({:.0}, {:.0}, {:.0})",
                x * 5_000,
                z * 5_000,
                at[0],
                at[1],
                at[2]
            );
        }
    }
}
