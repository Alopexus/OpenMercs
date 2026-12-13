//! **The space missions' sky** (wave 5, S10; the owner's aside under Q11 of
//! stage 6: "we're out in space, so that ground plane beneath the station
//! should be black and star filled (and the rest of the sky should be full of
//! stars, with it being the void of space as well)"; "both. It's a bug in the
//! original so we'll fix it there too."; spa3's white fog: "Yes.").
//!
//! - **Which missions are in space, read from their records, not their
//!   names** ([`is_space`]): a `PLNT` whose gravity multiplier (`+0x08`, 16.16)
//!   is under half a g, under a black sky (the `SKYGND.PAR` record's `sky`, or
//!   none, which the original fills black). Across both archives' 68 maps
//!   only the three space stations author it: 19,660 (0.30 g) on `spa1`,
//!   `spa2` and `spa3`, against 45,875 (0.70 g) and up everywhere else. A
//!   random contract on a station's map takes it with the map.
//! - **A starfield at infinity, under either preset** ([`SpaceStars`],
//!   `hardware/sky_stars.wgsl`): drawn where the frame is clear, after the
//!   opaque world and before the original's dome (Titanium's `TL1STARD`
//!   nebula, planet and sun panels on `spa1` and `spa2`, kept over it), so it
//!   fills the sky above the horizon and the void below it, where `spa1`'s
//!   floor no longer draws (`mercs_app::ground`'s correction). The original's
//!   own sky there is the black fill and, in the 16-bit build, those panels;
//!   its authored star points (`SPA*STAR`, one-corner faces of colour 0)
//!   draw nothing in this project and, at best, black pixels in the
//!   original. So the starfield is new: a correction in both presets by the
//!   owner's word. `MERCS_SPACE_STARS=off` ([`LEVER`]) draws the black fill
//!   as before (the control); a number scales their density, and
//!   `MERCS_SPACE_STARS_BRIGHTNESS` their light, for review.
//! - **No white fog in the void** ([`SpaceFog`], `MERCS_SPACE_FOG`):
//!   `spa3` authors white fog (#FFFFFF) under its black sky, which pales
//!   the far station to white under Classic. The void's own colour is black:
//!   the fog keeps its authored distances in black, in both presets, as
//!   `spa1` and `spa2` already fog (their records author a density and no
//!   colour, which the reach takes as black). Under Enhanced none of the
//!   three is fogged (the fog tuning clears a zero authored density), so
//!   only Classic's spa3 changes. `none` draws no fog at all; `authored` is
//!   the original's white (the control).
//!
//! Drawing only: nothing here reaches the simulation, a save or a recording.
use mercs_assets::mission_runtime::Closure;
use mercs_formats::bwd;
use mercs_formats::skygnd::MissionParameters;
use mercs_render::device::{SkyAssets, SkyFrame, SpaceStars};
use mercs_render::math::Mat4;
use mercs_render::submit::Stage;

/// `MERCS_SPACE_STARS=off|on|<density>`: the starfield on a space mission,
/// on by default; `off` (or 0) draws the black fill alone, as before; a
/// number scales the density against the recommendation, up to 4.
pub const LEVER: &str = "MERCS_SPACE_STARS";

/// `MERCS_SPACE_STARS_BRIGHTNESS=<number>`: the stars' light against the
/// recommendation (1), up to 4.
pub const BRIGHTNESS_LEVER: &str = "MERCS_SPACE_STARS_BRIGHTNESS";

/// `MERCS_SPACE_FOG=none|black|authored`: a space mission's fog. See
/// [`SpaceFog`].
pub const FOG_LEVER: &str = "MERCS_SPACE_FOG";

/// The gravity multiplier (16.16) under which a map is in space: half a g.
pub const SPACE_GRAVITY_BELOW: i32 = 0x8000;

/// **The recommended starfield**: the density and light the shader's
/// constants were tuned for, and colours a little way off white.
pub const RECOMMENDED: SpaceStars = SpaceStars {
    density: 1.0,
    brightness: 1.0,
    colour: 0.6,
};

/// **A space mission's fog** (spa3 alone authors a colour, white).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpaceFog {
    /// The authored distances, in black: the far world fades into the
    /// void, as spa1's and spa2's do (the default).
    Black,
    /// None at all.
    None,
    /// The authored fog as it is (spa3's white), the original's: the control.
    Authored,
}

impl SpaceFog {
    /// What a [`FOG_LEVER`] word asks for: `none`, `authored` (or
    /// `original`), anything else or nothing [`SpaceFog::Black`].
    #[must_use]
    pub fn of(word: Option<&str>) -> Self {
        match word.map(|w| w.trim().to_ascii_lowercase()).as_deref() {
            Some("none" | "off") => Self::None,
            Some("authored" | "original") => Self::Authored,
            _ => Self::Black,
        }
    }

    fn name(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Black => "black at the authored distances (the void's colour)",
            Self::Authored => "as authored",
        }
    }
}

/// **A space mission's sky**: its stars (`None` with the lever off) and its
/// fog.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Space {
    pub stars: Option<SpaceStars>,
    pub fog: SpaceFog,
}

crate::flight_switch::flight_switch! {
    /// **The flight's space sky**, set when its mission is built
    /// ([`for_mission`]); `None` on every other mission.
    static SPACE: Option<Space> = None;
}

/// The flight's space sky, `None` off a space mission.
#[must_use]
pub fn current() -> Option<Space> {
    SPACE.get()
}

/// **Whether a mission is in space**, by its records: its `PLNT`'s gravity
/// under half a g ([`SPACE_GRAVITY_BELOW`]) and its sky black or unauthored.
/// A scene with no `PLNT` (a campaign slot) is not.
#[must_use]
pub fn is_space(planet: Option<&bwd::PlanetRecord>, record: Option<&MissionParameters>) -> bool {
    let low_gravity = planet.is_some_and(|p| p.gravity_multiplier < SPACE_GRAVITY_BELOW);
    let black = record
        .and_then(|r| r.sky)
        .is_none_or(|sky| sky.rgb() == [0, 0, 0]);
    low_gravity && black
}

/// A number from a lever's word, clamped to `0..=most`; `off`-like words 0;
/// anything else, or nothing, `default`.
#[must_use]
pub fn amount_of(word: Option<&str>, default: f32, most: f32) -> f32 {
    match word.map(|w| w.trim().to_ascii_lowercase()).as_deref() {
        None | Some("" | "on" | "default") => default,
        Some("off" | "no" | "false" | "none") => 0.0,
        Some(number) => number
            .parse::<f32>()
            .ok()
            .filter(|v| v.is_finite())
            .map_or(default, |v| v.clamp(0.0, most)),
    }
}

/// **The space sky the levers ask for** on a space mission.
#[must_use]
pub fn chosen(stars: Option<&str>, brightness: Option<&str>, fog: Option<&str>) -> Space {
    let density = amount_of(stars, RECOMMENDED.density, 4.0);
    let light = amount_of(brightness, RECOMMENDED.brightness, 4.0);
    Space {
        stars: (density > 0.0 && light > 0.0).then_some(SpaceStars {
            density,
            brightness: light,
            ..RECOMMENDED
        }),
        fog: SpaceFog::of(fog),
    }
}

/// **The flight's space sky, read from its mission's records**, set for the
/// frames that follow and said in the log; `None` (and the switch cleared)
/// off a space mission.
pub fn for_mission(closure: &Closure, record: Option<&MissionParameters>) -> Option<Space> {
    let planet = closure
        .iter()
        .find_map(|(_, resource)| bwd::parse_planet(resource));
    let space = is_space(planet.as_ref(), record).then(|| {
        let var = |name: &str| std::env::var(name).ok();
        chosen(
            var(LEVER).as_deref(),
            var(BRIGHTNESS_LEVER).as_deref(),
            var(FOG_LEVER).as_deref(),
        )
    });
    SPACE.set(space);
    if let Some(space) = space {
        let gravity = planet.map_or(0, |p| p.gravity_multiplier);
        match space.stars {
            Some(stars) => println!(
                "sky: space (PLNT gravity {:.2} g under a black sky): a starfield at infinity under \
                 either preset, density {:.2}, light {:.2} ({LEVER}=off draws the black fill \
                 alone); fog {} ({FOG_LEVER})",
                f64::from(gravity) / 65536.0,
                stars.density,
                stars.brightness,
                space.fog.name()
            ),
            None => println!(
                "sky: space (PLNT gravity {:.2} g under a black sky), the starfield off by \
                 {LEVER}; fog {} ({FOG_LEVER})",
                f64::from(gravity) / 65536.0,
                space.fog.name()
            ),
        }
    }
    space
}

/// **A space mission's fog on the reach**: black at the authored distances,
/// or none, unless the lever keeps it as authored. Said in the log where it
/// changed anything.
pub fn clear_fog(reach: &mut crate::reach::DrawReach) {
    let Some(space) = current() else {
        return;
    };
    let Some((distance, colour)) = reach.fog else {
        return;
    };
    match space.fog {
        SpaceFog::Authored => return,
        SpaceFog::Black if colour == [0, 0, 0] => return,
        SpaceFog::None => reach.fog = None,
        SpaceFog::Black => reach.fog = Some((distance, [0, 0, 0])),
    }
    println!(
        "fog: space: the authored {colour:?} to {distance:.0} units is {} ({FOG_LEVER}=authored keeps it)",
        match space.fog {
            SpaceFog::Black => "black",
            _ => "removed",
        }
    );
}

/// **The stars a view draws**: the flight's where it is in space, in a view
/// that draws a sky (one that gathered a backdrop, or any on a mission with
/// no dome at all), and not the image enhancement view.
#[must_use]
pub fn stars_for(
    space: Option<Space>,
    sky_view: bool,
    domeless: bool,
    enhancing: bool,
) -> Option<SpaceStars> {
    if enhancing || !(sky_view || domeless) {
        return None;
    }
    space?.stars
}

/// **Draw one view's stars**, before the backdrop; whether the device drew
/// them (the software rasteriser draws none).
pub fn drawn(
    stage: &mut Stage<'_>,
    about_eye: Mat4,
    sky_view: bool,
    domeless: bool,
    enhancing: bool,
) -> bool {
    let Some(stars) = stars_for(current(), sky_view, domeless, enhancing) else {
        return false;
    };
    static NO_ASSETS: std::sync::OnceLock<SkyAssets> = std::sync::OnceLock::new();
    let assets = NO_ASSETS.get_or_init(SkyAssets::default);
    let frame = SkyFrame {
        assets,
        view_projection: about_eye,
        fill: [0.0; 3],
        zenith: 1.0,
        ring: None,
        clouds: None,
        panels: &[],
        sun: None,
        fog: None,
        stars: 0.0,
        modern: None,
        band: None,
        space: Some(stars),
        bodies: None,
    };
    let drawn = stage.device.draw_sky(&frame);
    if drawn {
        static SAID: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
        if !SAID.swap(true, std::sync::atomic::Ordering::Relaxed) {
            println!("sky: space: the device draws the starfield");
        }
    }
    drawn
}

#[cfg(test)]
mod tests {
    use super::*;

    fn planet(gravity: i32) -> bwd::PlanetRecord {
        bwd::PlanetRecord {
            gravity_multiplier: gravity,
            climb_divisor: 0,
            ground_quad_gate: 1,
            radar_floor: 0,
            damage_appearance: 0,
            life_support_gate: 0,
            slope_limit: 0,
        }
    }

    /// **Space is read from the records**: the stations' 0.30 g under a
    /// black (or unauthored) sky is; a planet's gravity is not, nor a low
    /// gravity under a coloured sky, nor a scene with no `PLNT`.
    #[test]
    fn space_is_low_gravity_under_a_black_sky() {
        let file =
            mercs_formats::skygnd::parse(b"mission=spa1 sky=0,0,0\nmission=gra3 sky=251,113,45\n");
        let black = file.for_scene("spa1scn1");
        let orange = file.for_scene("gra3scn1");
        assert!(black.is_some() && orange.is_some(), "the fixtures parse");
        assert!(is_space(Some(&planet(19_660)), black));
        assert!(is_space(Some(&planet(19_660)), None));
        assert!(!is_space(Some(&planet(45_875)), black));
        assert!(!is_space(Some(&planet(65_536)), None));
        assert!(!is_space(Some(&planet(19_660)), orange));
        assert!(!is_space(None, black));
    }

    /// **The levers**: stars on at the recommendation by default, off by
    /// `off` or a zero, a number scaling them; the fog black by default,
    /// none or authored by name.
    #[test]
    fn the_levers_choose_the_space_sky() {
        let default = chosen(None, None, None);
        assert_eq!(default.stars, Some(RECOMMENDED));
        assert_eq!(default.fog, SpaceFog::Black);
        assert_eq!(chosen(Some("off"), None, None).stars, None);
        assert_eq!(chosen(Some("0"), None, None).stars, None);
        assert_eq!(chosen(None, Some("0"), None).stars, None);
        let dense = chosen(Some("2"), Some("1.5"), Some("none"));
        assert_eq!(
            dense.stars.map(|s| (s.density, s.brightness)),
            Some((2.0, 1.5))
        );
        assert_eq!(dense.fog, SpaceFog::None);
        assert_eq!(
            chosen(Some("99"), None, Some("authored"))
                .stars
                .map(|s| s.density),
            Some(4.0)
        );
        assert_eq!(SpaceFog::of(Some("Original")), SpaceFog::Authored);
        assert_eq!(SpaceFog::of(Some("nonsense")), SpaceFog::Black);
    }

    /// **Which views take the stars**: a view with a sky, or any view on a
    /// mission with no dome; never the image enhancement view, a view that
    /// gathered no backdrop on a domed mission, or off a space mission.
    #[test]
    fn the_stars_go_where_a_sky_is_drawn() {
        let space = Some(chosen(None, None, None));
        assert_eq!(stars_for(space, true, false, false), Some(RECOMMENDED));
        assert_eq!(stars_for(space, false, true, false), Some(RECOMMENDED));
        assert_eq!(stars_for(space, false, false, false), None);
        assert_eq!(stars_for(space, true, true, true), None);
        assert_eq!(stars_for(None, true, true, false), None);
    }
}
