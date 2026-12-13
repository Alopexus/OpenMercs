//! **What falls round the eye, and the rain maps' lightning** (wave 5, W7;
//! ADR 0047 decision 24; the owner's Q62, Q63 and Q64).
//!
//! Eight missions carry a `WTHR` record, and both original builds fall rain,
//! snow or ash round the camera where one does
//! (`docs/reverse-engineering/weather.md`). This client drew none until W7.
//! The flight's [`Falls`] (`Presentation::falls`, `MERCS_FALLS` over it)
//! chooses what is drawn:
//!
//! - **[`Falls::Recovered`], Classic's column, a correction**: the original's
//!   own falls, nine cells of up to 45 round the camera, spawned, moved and
//!   drawn as both builds do ([`recovered`]).
//! - **[`Falls::Modern`], Enhanced's**: a near-field pass of rain, snow or
//!   ash in a box about the eye, its kind and rate from the weather table
//!   (`mercs_texgen::weather`), drawn in the world, depth-tested, in each
//!   view from that view's own eye ([`modern`]); and on the rain maps,
//!   lightning that lights the sky, the scene and the cockpit together
//!   ([`lightning`]).
//! - [`Falls::None`]: nothing, as every flight was drawn before W7.
//!
//! **Presentation only.** Both builds spawn and move their falls off the
//! simulation's shared random stream (`0x1005169C`); here they take their
//! own, seeded by the scene, as the HUD's blink does, so a fall changes
//! nothing a tick computes and a replay's checkpoints are untouched. The
//! lightning is a function of the mission's tick, so a replay sees the same
//! strokes.
pub mod lightning;
pub mod modern;
pub mod recovered;
pub mod thunder;

use crate::Client;
use mercs_campaign::ruleset::Falls;
use mercs_render::device::{DepthPolicy, DeviceVertex, Mode, QuadRun, VertexShading};
use mercs_render::math::{Mat4, Vec3};
use mercs_render::raster::DrawStats;
use mercs_render::submit::Stage;

/// The lever: `none` (or `off`), `recovered` (or `classic`, `original`),
/// `modern` (or `enhanced`), laid over the flight's presentation.
pub const LEVER: &str = "MERCS_FALLS";

/// What a `MERCS_FALLS` word says, `None` for an empty or unknown one.
#[must_use]
pub fn lever_falls(word: &str) -> Option<Falls> {
    match word.trim().to_ascii_lowercase().as_str() {
        "none" | "off" => Some(Falls::None),
        "recovered" | "classic" | "original" => Some(Falls::Recovered),
        "modern" | "enhanced" => Some(Falls::Modern),
        _ => None,
    }
}

crate::flight_switch::flight_switch! {
    /// **The flight's falls**, set when its mission is built from the
    /// flight's resolved presentation. None until one is, so a device test
    /// draws nothing it did not ask for.
    static CAREER_FALLS: Falls = Falls::None;
}

/// Set the flight's falls, from its resolved presentation.
pub fn set_career_falls(falls: Falls) {
    CAREER_FALLS.set(falls);
}

/// **The falls this flight draws**: `MERCS_FALLS` where it names them (read
/// here too, so a replay, whose ruleset is pinned, still takes it; not for
/// a restarted flight, whose ruleset holds it, `preset_restart`), else the
/// flight's presentation's ([`set_career_falls`]).
#[must_use]
pub fn chosen() -> Falls {
    crate::preset_restart::lever(LEVER)
        .and_then(|v| lever_falls(&v))
        .unwrap_or_else(|| CAREER_FALLS.get())
}

/// A small hash of the scene's name, the seed of everything random here.
#[must_use]
pub fn scene_seed(scene: &str) -> u32 {
    scene
        .to_ascii_lowercase()
        .bytes()
        .fold(0x811c_9dc5u32, |h, b| {
            (h ^ u32::from(b)).wrapping_mul(0x0100_0193)
        })
}

/// Whether a weather table's row falls rain.
fn rains(row: &mercs_texgen::weather::Row) -> bool {
    row.fall == mercs_texgen::weather::Fall::Rain && row.fall_rate > 0.0
}

/// **The rain forced over `scene`** (`MERCS_SHEEN_RAIN=on`): its own row
/// (or the rain map's) falling the rain map's rain, at wol1scn1's rate.
#[must_use]
pub fn forced_rain(
    scene: &str,
    own: Option<mercs_texgen::weather::Row>,
) -> Option<mercs_texgen::weather::Row> {
    let rain = mercs_texgen::weather::for_scene("wol1scn1").filter(rains)?;
    let mut row = own.unwrap_or_else(|| rain.clone());
    row.scene = scene.to_owned();
    row.fall = rain.fall;
    row.fall_rate = rain.fall_rate;
    Some(row)
}

/// **A mission's weather as this client draws it**: the record's falls
/// (Classic's), the table's near-field pass (Enhanced's), the lightning, and
/// the mission's own scene light for the flash to lift.
pub struct Weather {
    /// The original's falls, stepped once a frame by the first view.
    pub recovered: Option<std::cell::RefCell<recovered::Cells>>,
    /// The near-field pass.
    pub modern: Option<modern::Field>,
    /// The rain maps' strokes.
    pub storm: Option<lightning::Storm>,
    /// **Whether the strokes flash**: the comfort switch
    /// ([`lightning::wanted`]). Off, the storm still strikes and its
    /// thunder still comes; nothing lights.
    pub flashes: bool,
    /// **The owner's thunder** (W8), where the storm strikes and the sounds
    /// load, and the claps come due that it has yet to play.
    pub thunder: Option<thunder::Thunder>,
    /// The mission's light as authored, which a flash lifts.
    pub authored: Option<mercs_render::scene_light::SceneLight>,
    /// The world's fog as built, whose colour a flash lifts.
    pub authored_fog: Option<(f32, [u8; 3])>,
    /// The palette index the record's colour table begins with, for the
    /// modern pass's ash.
    pub first_colour: Option<u8>,
}

impl Weather {
    /// **A mission's weather**, from its closure's `WTHR` record and its
    /// row of the weather table, as the flight chose ([`chosen`]). Prints
    /// what it found and what it will draw.
    #[must_use]
    pub fn of_mission(
        scene: &str,
        sky_scene: &str,
        closure: &[(String, Vec<u8>)],
        planet_record: Option<mercs_formats::bwd::WeatherRecord>,
        authored: Option<mercs_render::scene_light::SceneLight>,
        authored_fog: Option<(f32, [u8; 3])>,
    ) -> Self {
        let chosen = chosen();
        let record = closure
            .iter()
            .find_map(|(_, bytes)| mercs_formats::bwd::parse_weather(bytes))
            .or(planet_record);
        let row = mercs_texgen::weather::for_scene(sky_scene);
        // **Rain forced for the sheen's review** (`MERCS_SHEEN_RAIN=on`,
        // ADR 0262's amendment): the rain maps' own fall (wol1scn1's kind
        // and rate) over a scene that has none, so a dry map can be judged
        // wet with rain in the air. No storm comes with it (its lightning
        // would light the scene being judged). Unset, every scene's weather
        // is its own.
        let forced = crate::hardware::sheen::rain_forced() && !row.as_ref().is_some_and(rains);
        let storm_row = row.clone().filter(|_| !forced);
        let row = if forced { forced_rain(scene, row) } else { row };
        let seed = scene_seed(sky_scene);
        let recovered = record
            .filter(|_| chosen == Falls::Recovered)
            .map(|record| std::cell::RefCell::new(recovered::Cells::new(&record, seed)));
        let modern = row
            .as_ref()
            .filter(|_| chosen == Falls::Modern)
            .and_then(|row| modern::Field::of_row(row, record.as_ref(), seed));
        if forced && modern.is_some() {
            println!(
                "falls: {scene}: rain forced (MERCS_SHEEN_RAIN=on): the rain maps' fall, no storm"
            );
        }
        let storm = storm_row
            .as_ref()
            .filter(|row| chosen == Falls::Modern && row.fall == mercs_texgen::weather::Fall::Rain)
            .map(|_| lightning::Storm::new(seed));
        let flashes = lightning::wanted();
        let thunder = storm.as_ref().and_then(|_| thunder::Thunder::load());
        let first_colour = record
            .map(|r| r.colours_or_default()[0])
            .and_then(|i| u8::try_from(i).ok());
        match record {
            Some(r) => println!(
                "falls: {scene}: WTHR kind {} ({}), {} a cell a second, velocity {:?}, colours from index {}; drawn: {} ({LEVER}=none|recovered|modern)",
                r.kind,
                row.as_ref()
                    .map_or("not in the weather table", |row| row.fall.word()),
                r.rate_or_default(),
                r.velocity_or_default(),
                first_colour.map_or(-1, i32::from),
                match (chosen, &recovered, &modern) {
                    (Falls::Recovered, Some(_), _) =>
                        "the original's falls, nine cells round the camera",
                    (Falls::Modern, _, Some(_)) => "the modern near-field pass",
                    (Falls::None, _, _) => "nothing",
                    _ => "nothing (no record or row for the choice)",
                }
            ),
            None => println!("falls: {scene}: no WTHR record, nothing falls ({LEVER}: {chosen:?})"),
        }
        if let Some(field) = &modern {
            println!("falls: {}", field.describe());
        }
        if let Some(storm) = &storm {
            println!("{}", storm.describe());
            println!("{}", thunder::Thunder::describe(thunder.as_ref()));
        }
        Self {
            recovered,
            modern,
            storm,
            flashes,
            thunder,
            authored,
            authored_fog,
            first_colour,
        }
    }

    /// **The scene's light and the world's fog at this tick** where a storm
    /// lights them: the authored light and fog, lifted by a lightning flash
    /// where one is lit, and `None` where no storm is drawn (both are left
    /// alone). Called once a tick from `Client::step`; it also hands any
    /// thunder that comes due to [`lightning::thunder`], and keeps it for
    /// [`thunder`] to play. With the flashes off the light and the fog stay
    /// as authored.
    #[must_use]
    pub fn lit_at(&self, tick: i32) -> Option<Lit> {
        let storm = self.storm.as_ref()?;
        let tick = u32::try_from(tick.max(0)).unwrap_or(0);
        for clap in storm.claps_due(tick) {
            lightning::thunder(&clap);
            if let Some(thunder) = &self.thunder {
                thunder.due(clap);
            }
        }
        let flash = if self.flashes { storm.flash(tick) } else { 0.0 };
        Some(Lit {
            light: self.authored.map(|light| lightning::lit(light, flash)),
            fog: lightning::fogged(self.authored_fog, flash),
        })
    }

    /// The lightning's flash at `tick`, `0..=1`, for the sky's clouds.
    #[must_use]
    pub fn sky_flash(&self, tick: u32) -> f32 {
        self.storm
            .as_ref()
            .filter(|_| self.flashes)
            .map_or(0.0, |storm| storm.flash(tick))
    }
}

/// `MERCS_FALLS_SHIFT`: seconds added to the modern field's time, a review
/// lever for a frame sequence from one-second self-tests (the field is a
/// function of time alone). Zero unless set.
fn review_shift() -> f64 {
    static SHIFT: std::sync::OnceLock<f64> = std::sync::OnceLock::new();
    *SHIFT.get_or_init(|| {
        std::env::var("MERCS_FALLS_SHIFT")
            .ok()
            .and_then(|v| v.trim().parse::<f64>().ok())
            .filter(|v| v.is_finite())
            .unwrap_or(0.0)
    })
}

/// The scene's light and the world's fog under a flash ([`Weather::lit_at`]).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Lit {
    pub light: Option<mercs_render::scene_light::SceneLight>,
    pub fog: Option<(f32, [u8; 3])>,
}

/// **One view's falls**, after the trail particles and before the glows and
/// the cockpit: the recovered falls stepped to this frame's tick by the
/// first view (the original spawns and moves them once a frame), then drawn
/// in each view through its own projection about its own eye.
///
/// `about_eye` is the view's projection times its rotation, `eye` the view's
/// eye in the world, `camera` the camera's own (the cells' and the volume's
/// centre, shared by both eyes of a headset).
pub fn drawn(stage: &mut Stage<'_>, client: &Client, about_eye: Mat4, eye: [f64; 3], camera: Vec3) {
    let weather = &client.weather;
    let tick = u32::try_from(client.runtime.tick.max(0)).unwrap_or(0);
    let mut quads = Vec::new();
    let mut alive = 0;
    if let Some(cells) = &weather.recovered {
        let mut cells = cells.borrow_mut();
        cells.advance(tick, camera, client.reach.far);
        alive = cells.alive();
        let palette = client.palette.as_ref().map(|p| p.display());
        cells.quads(
            &mut quads,
            &View::new(about_eye, eye, stage.size),
            client.reach.far,
            |index| {
                palette
                    .as_ref()
                    .map_or([128, 128, 128], |table| table[usize::from(index)])
            },
        );
    }
    if let Some(field) = &weather.modern {
        let palette = client.palette.as_ref().map(|p| p.display());
        let ash = weather
            .first_colour
            .zip(palette.as_ref())
            .map(|(index, table)| table[usize::from(index)]);
        alive = field.count;
        field.quads(
            &mut quads,
            &View::new(about_eye, eye, stage.size),
            modern::Air {
                seconds: f64::from(tick) / f64::from(crate::scene::TICKS_PER_SECOND)
                    + review_shift(),
                camera: [
                    f64::from(camera.x),
                    f64::from(camera.y),
                    f64::from(camera.z),
                ],
                light: client.scene_light,
                fog: client.reach.fog,
                layer: client
                    .reach
                    .layer
                    .map(|layer| layer.seen_from([camera.x, camera.y, camera.z])),
                ash,
            },
        );
    }
    if quads.is_empty() {
        return;
    }
    // The original's falls are effects, drawn by the run's effect depth
    // (Classic's sorted since K6); the modern pass always stands in the
    // world, tested and not written.
    let depth = if weather.recovered.is_some() {
        match stage.effects {
            mercs_render::raster::EffectDepth::InFront => DepthPolicy::IN_FRONT,
            mercs_render::raster::EffectDepth::World => DepthPolicy::EFFECT,
        }
    } else {
        DepthPolicy::EFFECT
    };
    if depth == DepthPolicy::IN_FRONT {
        for quad in &mut quads {
            for corner in quad.iter_mut() {
                corner.depth = 0.0;
                corner.reciprocal_w = 1.0;
            }
        }
    }
    let mut stats = DrawStats::default();
    for run in quads.chunks(RUN) {
        stage.device.submit_quads(
            QuadRun {
                mode: Mode::FlatBlended,
                texture: None,
                depth,
                shading: VertexShading::Flat,
                quads: run,
            },
            &mut stats,
        );
    }
    let counted = quads.len();
    // `MERCS_FALLS_TRACE=1`: each view's count, for a review's numbers.
    if std::env::var("MERCS_FALLS_TRACE").is_ok_and(|v| v != "0") {
        println!(
            "falls: tick {tick}: {counted} quads in {} runs of the {}, {alive} alive, view {}x{}",
            counted.div_ceil(RUN),
            if weather.recovered.is_some() {
                "recovered falls"
            } else {
                "modern near field"
            },
            stage.size.0,
            stage.size.1
        );
    }
}

/// How many quads go to the device at once.
const RUN: usize = 512;

/// **One view's projection** about its own eye: a world point taken off the
/// eye in `f64`, so no world coordinate reaches the projection.
pub struct View {
    pub about_eye: Mat4,
    pub eye: [f64; 3],
    pub size: (f32, f32),
}

/// A point on the view's screen: pixels from the viewport's corner, the
/// depth `0..=1`, the reciprocal `w` and the view depth `w`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OnScreen {
    pub x: f32,
    pub y: f32,
    pub depth: f32,
    pub reciprocal_w: f32,
    pub w: f32,
}

impl View {
    #[must_use]
    pub fn new(about_eye: Mat4, eye: [f64; 3], size: (u32, u32)) -> Self {
        Self {
            about_eye,
            eye,
            size: (size.0 as f32, size.1 as f32),
        }
    }

    /// A world point off the eye.
    #[must_use]
    pub fn relative(&self, point: [f64; 3]) -> Vec3 {
        Vec3::new(
            (point[0] - self.eye[0]) as f32,
            (point[1] - self.eye[1]) as f32,
            (point[2] - self.eye[2]) as f32,
        )
    }

    /// **A point off the eye on the screen**, or `None` behind the near
    /// plane.
    #[must_use]
    pub fn project(&self, relative: Vec3) -> Option<OnScreen> {
        let clip = self.about_eye.transform_point(relative);
        if clip[2] + clip[3] <= 0.0 {
            return None;
        }
        let reciprocal_w = 1.0 / clip[3];
        Some(OnScreen {
            x: (clip[0] * reciprocal_w * 0.5 + 0.5) * self.size.0,
            y: (1.0 - (clip[1] * reciprocal_w * 0.5 + 0.5)) * self.size.1,
            depth: clip[2] * reciprocal_w * 0.5 + 0.5,
            reciprocal_w,
            w: clip[3],
        })
    }
}

/// A corner of a quad in one colour.
fn corner(at: OnScreen, dx: f32, dy: f32, colour: [u8; 4]) -> DeviceVertex {
    DeviceVertex {
        x: at.x + dx,
        y: at.y + dy,
        depth: at.depth,
        reciprocal_w: at.reciprocal_w,
        intensity: [DeviceVertex::FULL; 3],
        colour,
        fog: 255,
        u: 0.0,
        v: 0.0,
    }
}

/// **A segment drawn as a quad**, `from_width` pixels across at its first
/// end and `to_width` at its second, each corner at its own end's depth.
#[must_use]
pub fn segment(
    from: OnScreen,
    to: OnScreen,
    from_width: f32,
    to_width: f32,
    colours: [[u8; 4]; 2],
) -> [DeviceVertex; 4] {
    let (dx, dy) = (to.x - from.x, to.y - from.y);
    let length = dx.hypot(dy);
    let (nx, ny) = if length > 1e-3 {
        (-dy / length, dx / length)
    } else {
        (1.0, 0.0)
    };
    let (a, b) = (from_width * 0.5, to_width * 0.5);
    [
        corner(from, nx * a, ny * a, colours[0]),
        corner(to, nx * b, ny * b, colours[1]),
        corner(to, -nx * b, -ny * b, colours[1]),
        corner(from, -nx * a, -ny * a, colours[0]),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_lever_takes_its_words_and_says_nothing_otherwise() {
        assert_eq!(lever_falls("none"), Some(Falls::None));
        assert_eq!(lever_falls(" Off "), Some(Falls::None));
        assert_eq!(lever_falls("recovered"), Some(Falls::Recovered));
        assert_eq!(lever_falls("classic"), Some(Falls::Recovered));
        assert_eq!(lever_falls("modern"), Some(Falls::Modern));
        assert_eq!(lever_falls("enhanced"), Some(Falls::Modern));
        assert_eq!(lever_falls(""), None);
        assert_eq!(lever_falls("sideways"), None);
        // `MERCS_SHEEN_RAIN=on`'s rain over a dry night map: the rain map's
        // fall and rate, the map's own light kept.
        let dry = mercs_texgen::weather::for_scene("bet2scn1").expect("bet2scn1's row");
        let wol = mercs_texgen::weather::for_scene("wol1scn1").expect("wol1scn1's row");
        let forced = forced_rain("bet2scn1", Some(dry.clone())).expect("forced");
        assert_eq!((forced.fall, forced.fall_rate), (wol.fall, wol.fall_rate));
        assert_eq!(
            (forced.scene.as_str(), forced.light.as_str()),
            ("bet2scn1", "night")
        );
        assert!(rains(&forced) && !rains(&dry));
    }

    #[test]
    fn a_segment_is_its_widths_across_at_each_end() {
        let at = |x: f32, y: f32| OnScreen {
            x,
            y,
            depth: 0.5,
            reciprocal_w: 1.0,
            w: 1.0,
        };
        let quad = segment(at(10.0, 10.0), at(10.0, 30.0), 0.0, 2.0, [[255; 4]; 2]);
        // Down the screen: the quad's sides are along x.
        assert!((quad[0].x - 10.0).abs() < 1e-5 && (quad[3].x - 10.0).abs() < 1e-5);
        assert!((quad[1].x - quad[2].x).abs() - 2.0 < 1e-5);
        assert!((quad[1].y - 30.0).abs() < 1e-5);
    }

    #[test]
    fn the_seed_is_the_scene_s_whatever_its_case() {
        assert_eq!(scene_seed("wol1scn1"), scene_seed("WOL1SCN1"));
        assert_ne!(scene_seed("wol1scn1"), scene_seed("wol2scn1"));
    }
}
