//! **A short flash of light where a laser or a machine gun strikes** (ADR
//! 0255; the go-live plan's item 13; the owner: "a flash of light where a
//! weapon strikes"; the picture only).
//!
//! Every explosion already lights its impact (a missile's, an autocannon
//! shell's, a PPC's, the Gauss's: [`super::Blast::light`]) and a laser bolt
//! carries a light while it flies, but a laser's or a machine gun's hit
//! ([`super::HITS`]: the three lasers, the pulse lasers among them, and the
//! machine gun's and AMS's rounds) offered none. Here each such hit, a card's
//! or an echo's ([`super::IMPACT_ECHO_LEVER`]), offers a point light at the
//! impact, out from the surface struck, in the bolt's own colour (a round's a
//! muzzle-flash yellow): full for the look's hold (by default 0.05 s, three
//! frames at 60 Hz), then gone by its life (by default a tenth of a second).
//!
//! **Merged** ([`lights`]): the flashes alive at one moment that stand
//! within [`MERGE_REACH`] of a group's first are one light at their middle,
//! their colours summed but held to [`CAP`] times one flash's peak, so a
//! machine gun's dozen rounds on one spot are one flash no brighter than
//! that. At most [`MOST_OFFERED`] are offered, the newest groups.
//!
//! **Ranked under everything else** (the client's `point_lights_about`,
//! `light_pick::after_the_rest`): the flashes are offered after the frame's
//! other lights have been picked, into the places they left, so a fire, a
//! blast, a beacon or a bolt is picked as it would be with none. The city's
//! lamps are not among the 32 at all (`dressing::street_light`).
//!
//! `MERCS_IMPACT_FLASH=off|ground|all`: `all` (**the default** since the
//! owner's flight of 2026-12-09, "On and all"), every hit flashes where it
//! struck, a Mech's armour lit by its own hit; `ground`, a hit on the ground,
//! a wall, a building or a vehicle (`Surface::Building`) flashes where it
//! struck, and a hit on a Mech's armour (`Surface::Armour`) does not flash,
//! so the Mech hit is not lit by its own hit (a light placed beside it, at its
//! height and 0.8 of the reach out, still lit a Catapult's torso and pods, and
//! one on the support under the hit stood under sig2scn1's drawn canyon floor);
//! `off`, none: the flown build's frames to the byte.
//!
//! **The look** ([`Look`]): [`DEFAULT`] (four times `bright`'s strength, a
//! stand-in for the number the owner dials: "several times more than this is
//! desired"); `MERCS_IMPACT_FLASH_LOOK=soft|bright` the two looks he flew
//! first; `MERCS_IMPACT_FLASH_TUNE='strength=..,reach=..,life=..,hold=..'`
//! (strength in times `bright`'s, reach in metres, life in seconds, hold the
//! share of the life at full) over either, the line the dial
//! ([`Dial`], `MERCS_IMPACT_FLASH_DIAL=on` and the grave key) shows him.
//!
//! **Brighter than the surfaces' clamp** (the second amendment, 2026-12-09:
//! "several times more than this"): every lit shader clamps a surface's
//! light a channel at its own colour and the flight's frame holds nothing
//! over 1, so a stronger light only turned the lit place from the beam's
//! colour to the surface's and widened it. Under [`DEFAULT`] the surfaces
//! take at most [`SURFACE`] times `bright`'s strength and the whole strength
//! drives a glow at the strike ([`glows`]), in the beam's colour going to
//! white, drawn as the beacons' glows are and again, a quarter as strong
//! ([`GLOW_BLOOM_SHARE`]), into the bloom's glow, which the bloom adds
//! unthresholded. `MERCS_IMPACT_FLASH_LOOK=clamped`
//! (or `glow=0,surface=all` in the tune) is the first amendment's look.
//! Under the original's box law (Classic) none is offered, and Classic draws
//! no debris.
//!
//! **The destruction flash** ([`DESTRUCTION_LEVER`], Enhanced defaults to
//! `pulse-radiate` after checklist 11, E4; the owner: "a very bright flash at
//! the moment of a mech's destruction"): a white-hot light and glow at a
//! Mech's middle the step it is first seen destroyed, the player's included,
//! by the same means ([`DESTRUCTION`], his dial's 0.4 s of checklist 10;
//! [`DESTRUCTION_TUNE_LEVER`] and the dial's second group). It is among the
//! debris's own lights, so it is picked as any other and an impact's flash
//! never takes its place.
//!
//! **The radiating light** ([`DESTRUCTION_LEVER`]`=radiate` or `pulse-radiate`:
//! the owner: "a light that radiates outwards for a
//! moment and fades"): with the flash, a front of light that leaves the
//! wreck and travels outward over the ground, the walls and the Mechs near
//! it, fading as it goes ([`Radiate`], [`radiate_lights`]; its tune
//! [`RADIATE_TUNE_LEVER`] and the dial's third group).

use mercs_render::math::Vec3;
use mercs_render::raster::PointLight;

/// The lever's name.
pub const LEVER: &str = "MERCS_IMPACT_FLASH";

/// The two first looks' lever's name.
pub const LOOK_LEVER: &str = "MERCS_IMPACT_FLASH_LOOK";

/// The look's numbers' lever's name (the dial's readout).
pub const TUNE_LEVER: &str = "MERCS_IMPACT_FLASH_TUNE";

/// The dial's lever's name.
pub const DIAL_LEVER: &str = "MERCS_IMPACT_FLASH_DIAL";

/// Which hits flash.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Choice {
    /// None (the flown build's frames).
    Off,
    /// Every hit but one on a Mech's armour.
    Ground,
    /// Every hit (the default).
    #[default]
    All,
}

impl Choice {
    /// The lever's word: `off`, `ground`; anything else (`all`, unset),
    /// all.
    #[must_use]
    pub fn of(word: Option<&str>) -> Self {
        match word.map(|w| w.trim().to_ascii_lowercase()).as_deref() {
            Some("off") => Self::Off,
            Some("ground") => Self::Ground,
            _ => Self::All,
        }
    }

    /// [`LEVER`]'s choice.
    #[must_use]
    pub fn from_env() -> Self {
        Self::of(std::env::var(LEVER).ok().as_deref())
    }
}

/// **A flash's look**: its peak (the strongest channel of a large laser's,
/// `1.0` the original's full light), its reach (world units, the falloff's
/// radius), its life (seconds, gone by then) and how long of it it holds
/// full (seconds) before fading straight down. Its fall with distance is the
/// shader's, every light's alike (`(1 - (d / r)^2)^2`, none past the reach).
///
/// **The glow and the surfaces' share** (the second amendment, 2026-12-09):
/// `glow` the size of a soft glow at the strike (world units, 0 none, see
/// [`glows`]) and `surface` the most of the strength the surfaces' light
/// takes (times `bright`'s; infinite, all of it). A lit surface's light is
/// clamped a channel in every lit shader, so a strength past about one and a
/// half times `bright` only turns the lit place from the beam's colour to
/// the surface's own and widens it; past `surface` the strength goes to the
/// glow alone, which is drawn as the beacons' and lamps' glows are and fed
/// to the bloom.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Look {
    pub peak: f32,
    pub reach: f32,
    pub life: f64,
    pub hold: f64,
    pub glow: f32,
    pub surface: f32,
}

/// `soft`, the first look flown: about a tracer's light, 8 m.
pub const SOFT: Look = Look {
    peak: 1.5,
    reach: 800.0,
    life: 0.1,
    hold: 0.05,
    glow: 0.0,
    surface: f32::INFINITY,
};

/// `bright`: twice that, 15 m (an explosion's flash is 4.0 over 15 to 60 m).
pub const BRIGHT: Look = Look {
    peak: 3.0,
    reach: 1_500.0,
    ..SOFT
};

/// **`clamped`**: the first amendment's default (lane flash, 2026-12-09),
/// four times `bright`'s strength all on the surfaces and no glow; kept so
/// the owner can compare.
pub const CLAMPED: Look = Look {
    peak: 4.0 * BRIGHT.peak,
    ..BRIGHT
};

/// The glow's size under [`DEFAULT`] (world units, 1.5 m from its middle to
/// its rim): a stand-in.
pub const GLOW: f32 = 150.0;

/// The surfaces' share under [`DEFAULT`] (times `bright`'s): about where a
/// laser's red pool on dark ground is full red and has not yet turned to the
/// ground's own colour.
pub const SURFACE: f32 = 1.5;

/// **The default** (2026-12-09): four times `bright`'s strength at its reach
/// and life, a stand-in for the owner's dialled number; the surfaces take
/// [`SURFACE`] of it and the glow ([`GLOW`] across) shows the rest.
pub const DEFAULT: Look = Look {
    glow: GLOW,
    surface: SURFACE,
    ..CLAMPED
};

/// **The destruction flash's lever** (the owner, 2026-12-09: "a very bright
/// flash at the moment of a mech's destruction"): `on` a white-hot flash at
/// a Mech the moment it is destroyed, the player's included; `radiate` the
/// flash and the radiating light ([`Radiate`]). Enhanced defaults to both
/// the pulses and the front. Explicit `off` restores the checklist 11 default.
pub const DESTRUCTION_LEVER: &str = "MERCS_DESTRUCTION_FLASH";

/// What [`DESTRUCTION_LEVER`] asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Destruction {
    /// No destruction light.
    Off,
    /// The flash.
    Flash,
    /// The flash and the radiating light.
    Radiate,
    /// The flash as a few rapid pulses, seeded by the destruction
    /// ([`Pulse`], the fifth amendment).
    Pulse,
    /// The pulses, and the radiating light leaving from the last of them.
    PulseRadiate,
}

impl Destruction {
    /// The lever's `word`: `on`, `radiate`, `pulse`, `pulse-radiate`. An
    /// unrecognised explicit value leaves the flash off.
    #[must_use]
    pub fn of(word: Option<&str>) -> Self {
        match word.map(|w| w.trim().to_ascii_lowercase()).as_deref() {
            Some("on") => Self::Flash,
            Some("radiate") => Self::Radiate,
            Some("pulse") => Self::Pulse,
            None | Some("pulse-radiate" | "pulse+radiate" | "pulse_radiate") => Self::PulseRadiate,
            _ => Self::Off,
        }
    }

    /// Whether the radiating light is asked for.
    #[must_use]
    pub fn radiates(self) -> bool {
        matches!(self, Self::Radiate | Self::PulseRadiate)
    }

    /// Whether the flash pulses.
    #[must_use]
    pub fn pulses(self) -> bool {
        matches!(self, Self::Pulse | Self::PulseRadiate)
    }

    /// [`DESTRUCTION_LEVER`]'s choice.
    #[must_use]
    pub fn from_env() -> Self {
        Self::of(std::env::var(DESTRUCTION_LEVER).ok().as_deref())
    }
}

/// The destruction flash's look's lever (the dial's second line).
pub const DESTRUCTION_TUNE_LEVER: &str = "MERCS_DESTRUCTION_FLASH_TUNE";

/// The destruction flash's colour: white-hot.
pub const DESTRUCTION_COLOUR: [f32; 3] = [1.0, 0.92, 0.78];

/// **The destruction flash's look** (the third amendment, 2026-12-10, the
/// owner: "a brighter flash with a slight fade out (sudden ramp up to
/// bright, then fade out over 100ms)"; the fourth, 2026-12-11, his dial's
/// life: "having the destruction flash last a bit longer, maybe a value of
/// 0.4"): thirty-two times `bright`'s strength and 60 m of reach, full from
/// its first frame for a third of its life, then fading as a fade is seen
/// ([`seen_share`]), gone by 0.4 s: his dial's last line in his flight of
/// 2026-12-11 21:49 (`life=0.400,hold=0.33`; the dial keeps the hold's share
/// as the life moves, so 0.133 s full, then 0.267 s of fade). All of it on
/// the surfaces (a white light keeps its hue at the clamp) and a glow
/// reaching 8 m.
pub const DESTRUCTION: Look = Look {
    peak: 32.0 * BRIGHT.peak,
    reach: 6_000.0,
    life: 0.4,
    hold: 0.4 / 3.0,
    glow: 800.0,
    surface: f32::INFINITY,
};

/// The destruction flash's look of 2026-12-10 (the third amendment), as he
/// flew it on checklist 10 before he turned the life: gone by 0.15 s.
#[cfg(test)]
pub const DESTRUCTION_BEFORE: Look = Look {
    life: 0.15,
    hold: 0.05,
    ..DESTRUCTION
};

/// The destruction flash's first stand-in (2026-12-09), as he flew it:
/// sixteen times `bright`, whole for 0.075 s, gone by a quarter second
/// (`MERCS_DESTRUCTION_FLASH_TUNE='strength=16,life=0.25,hold=0.3'`).
pub const DESTRUCTION_FLOWN: Look = Look {
    peak: 16.0 * BRIGHT.peak,
    reach: 4_000.0,
    life: 0.25,
    hold: 0.075,
    ..DESTRUCTION
};

/// Whether [`DESTRUCTION_LEVER`] gives the destruction flash.
#[must_use]
pub fn destruction_on() -> bool {
    Destruction::from_env() != Destruction::Off
}

/// **The radiating light's lever**: [`DESTRUCTION_LEVER`]`=radiate`.
pub const RADIATE_WORD: &str = "radiate";

/// The radiating light's look's lever (the dial's third line):
/// `speed` (metres a second), `radius` (metres, where the front stops),
/// `band` (metres, the least reach of each of its lights), `strength` (times
/// `bright`'s), `life` (seconds, gone by then), `lights` (how many stand on
/// the front; 1 the disc: one light whose reach grows).
pub const RADIATE_TUNE_LEVER: &str = "MERCS_DESTRUCTION_RADIATE_TUNE";

/// **The radiating light's look** (the owner, 2026-12-11: "a light that
/// radiates outwards for a moment and fades? The effect could be a bit more
/// substantial"): a front `lights` point lights on a circle about the wreck's
/// middle, its radius growing at `speed` from nothing to `radius`, each light
/// reaching `band` or half the radius, whichever is more (so neighbours
/// overlap into a band and the clamp evens it), standing a third of its
/// reach over the middle; its strength falling from
/// `peak` as a fade is seen (down to the clamp's level) and to nothing by its
/// `life`. With `lights` 1, one light at the middle whose reach grows with
/// the front, its strength falling as the square of the reach (the disc).
/// A point light under Enhanced's falloff law is a sphere, `(1 - (d / r)^2)^2`
/// and none past `r`; under the original's box law (Classic) none is offered.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Radiate {
    /// World units a second.
    pub speed: f32,
    /// World units.
    pub radius: f32,
    /// World units.
    pub band: f32,
    pub peak: f32,
    pub life: f64,
    pub lights: usize,
}

/// **The radiating light's stand-in**: 100 m a second out to 100 m (past the
/// flash's 60 m, so the front is seen leaving its white), each light reaching
/// at least 15 m, sixteen times `bright`'s strength (half the flash's), gone
/// by 1 s; twelve lights on the front. (The first try, eight lights at eight
/// times standing at the wreck's middle, read from the chase view as eight
/// separate pools, dim: a light that low meets the ground at a grazing
/// angle.)
pub const RADIATE: Radiate = Radiate {
    speed: 10_000.0,
    radius: 10_000.0,
    band: 1_500.0,
    peak: 16.0 * BRIGHT.peak,
    life: 1.0,
    lights: 12,
};

/// The most lights on the front (the frame's lights are 32).
pub const RADIATE_MOST_LIGHTS: usize = 12;

/// The radiating light's look from [`RADIATE_TUNE_LEVER`] over [`RADIATE`],
/// and what it did not understand; `None` unless [`DESTRUCTION_LEVER`] is
/// `radiate` or `pulse-radiate`.
#[must_use]
pub fn radiate_from_env() -> Option<(Radiate, Vec<String>)> {
    Destruction::from_env().radiates().then(|| {
        RADIATE.tuned(
            std::env::var(RADIATE_TUNE_LEVER)
                .ok()
                .as_deref()
                .unwrap_or(""),
        )
    })
}

impl Radiate {
    /// The tune's text over `self` (`speed`, `radius`, `band` in metres,
    /// `strength` in times `bright`'s, `life` in seconds, `lights`); a pair
    /// not understood is left out and named in the second value.
    #[must_use]
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        clippy::cast_precision_loss
    )]
    pub fn tuned(self, text: &str) -> (Self, Vec<String>) {
        let mut look = self;
        let mut unknown = Vec::new();
        for pair in text
            .split([',', ';'])
            .map(str::trim)
            .filter(|p| !p.is_empty())
        {
            let parsed = pair.split_once('=').and_then(|(name, value)| {
                let value = value.trim().parse::<f64>().ok()?;
                (value.is_finite() && value >= 0.0)
                    .then(|| (name.trim().to_ascii_lowercase(), value))
            });
            match parsed {
                Some((name, v)) if name == "speed" => look.speed = (v as f32).max(0.1) * 100.0,
                Some((name, v)) if name == "radius" => look.radius = (v as f32).max(0.1) * 100.0,
                Some((name, v)) if name == "band" => look.band = (v as f32).max(0.1) * 100.0,
                Some((name, v)) if name == "strength" => look.peak = (v as f32) * BRIGHT.peak,
                Some((name, v)) if name == "life" => look.life = v.max(0.01),
                Some((name, v)) if name == "lights" => {
                    look.lights = (v.round() as usize).clamp(1, RADIATE_MOST_LIGHTS);
                }
                _ => unknown.push(pair.to_owned()),
            }
        }
        (look, unknown)
    }

    /// The line that sets this look at launch.
    #[must_use]
    pub fn tune_line(self) -> String {
        format!(
            "{RADIATE_TUNE_LEVER}='speed={:.0},radius={:.0},band={:.1},strength={:.2},life={:.2},lights={}'",
            self.speed / 100.0,
            self.radius / 100.0,
            self.band / 100.0,
            self.peak / BRIGHT.peak,
            self.life,
            self.lights
        )
    }

    /// The front's radius (world units) `seconds` after the destruction.
    #[must_use]
    #[allow(clippy::cast_possible_truncation)]
    pub fn front(self, seconds: f64) -> f32 {
        ((f64::from(self.speed) * seconds) as f32).min(self.radius)
    }

    /// The front's strength's share `seconds` after: falling as a fade is
    /// seen (the peak down to 1, the clamp's level, over the life), and
    /// straight to none with it, so the band dims and does not stop at the
    /// clamp's full light.
    #[must_use]
    #[allow(clippy::cast_possible_truncation)]
    pub fn share(self, seconds: f64) -> f32 {
        if !(0.0..self.life).contains(&seconds) {
            return 0.0;
        }
        let x = seconds / self.life;
        (f64::from(self.peak.max(1.0)).powf(-x) * (1.0 - x)) as f32
    }
}

/// **The radiating light's lights at step `now`** (`steps` a second) for
/// the destructions `deaths` (their places and steps; [`of_death`]): for
/// each still alive, [`Radiate::lights`] point lights on its front, white-hot
/// ([`DESTRUCTION_COLOUR`]). None under the box law (`falloff` off).
#[must_use]
#[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]
pub fn radiate_lights(
    deaths: &[Flash],
    now: i32,
    steps: f64,
    look: Radiate,
    falloff: bool,
) -> Vec<PointLight> {
    if !falloff || look.peak <= 0.0 {
        return Vec::new();
    }
    let mut out = Vec::new();
    for death in deaths {
        // Under the pulses the front leaves from the last of them.
        let seconds =
            f64::from(now - death.tick) / steps - death.pulse.map_or(0.0, |p| p.release());
        let share = look.share(seconds);
        if share <= 0.0 {
            continue;
        }
        let front = look.front(seconds);
        let colour = DESTRUCTION_COLOUR.map(|c| c * look.peak * share);
        let at = Vec3::new(death.at[0] as f32, death.at[1] as f32, death.at[2] as f32);
        if look.lights <= 1 {
            // The disc: one light, its reach the front's and the band's, its
            // strength by the square of the reach's growth.
            let reach = front + look.band;
            let fall = (look.band / reach).powi(2);
            out.push(PointLight {
                position: at,
                radius: reach,
                colour: colour.map(|c| c * fall),
                falloff: true,
            });
            continue;
        }
        // Each light a third of its reach over the middle, so the ground
        // under it is lit square on rather than at a grazing angle.
        let reach = look.band.max(front * 0.5);
        let lift = reach / 3.0;
        for k in 0..look.lights {
            let turn = std::f32::consts::TAU * (k as f32 + 0.5) / look.lights as f32;
            out.push(PointLight {
                position: Vec3::new(
                    at.x + front * turn.cos(),
                    at.y + lift,
                    at.z + front * turn.sin(),
                ),
                radius: reach,
                colour,
                falloff: true,
            });
        }
    }
    out
}

/// **The pulses' look's lever** (the dial's fourth line): `fewest` and
/// `most` pulses, the `shortest` and `longest` whole in seconds, the
/// `weakest` and `strongest` pulse as a share of the flash's strength, the
/// Mech's `weight`'s lean (0 none, 1 all), the `rate` cap (full-depth pulses
/// a second, 0 none), the `dip` of a pulse over the cap (a share of its
/// strength), a forced `seed` (0 the destruction's own) and forced `tons` (0
/// the Mech's own).
pub const PULSE_TUNE_LEVER: &str = "MERCS_DESTRUCTION_PULSE_TUNE";

/// The most pulses a destruction may give.
pub const MOST_PULSES: usize = 8;
/// The lightest and the heaviest Mech's tons: the weight's lean runs
/// between them.
pub const LIGHTEST: i32 = 20;
pub const HEAVIEST: i32 = 100;
/// A pulse's rise (seconds), at most a quarter of its slot.
pub const PULSE_RISE: f64 = 0.012;
/// A breach's pulse is whole for this share of its slot (the last pulse,
/// the release, for a third, as the steady flash).
pub const BREACH_HOLD: f64 = 0.2;
/// A full-depth dip falls to this, the strongest channel's light in times a
/// lit surface's full light: about dark.
pub const DARK: f32 = 0.05;

/// **The pulses** (the fifth amendment, 2026-12-12; the owner: "the mech
/// destruction flash should pulse several times rapidly, somewhat
/// representing the mech's reactor core being breached and flashing several
/// times brightly at the start of the explosion", the number, strength and
/// duration "determined from a seed derived from the mech's position on the
/// map at the time of its destruction"): the ranges a destruction's seed
/// picks its [`Pattern`] from, the lean a heavier Mech gives them, and the
/// cap on the rate of full-depth pulses for photosensitive players.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pulse {
    pub fewest: usize,
    pub most: usize,
    /// Seconds, the whole pattern gone by.
    pub shortest: f64,
    pub longest: f64,
    /// Shares of the destruction flash's strength.
    pub weakest: f32,
    pub strongest: f32,
    /// How far the Mech's weight leans each draw: a draw `u` is
    /// `u (1 - weight) + w weight`, `w` 0 at [`LIGHTEST`] and 1 at
    /// [`HEAVIEST`] (at 0.5 a light Mech draws from the lower half, an
    /// assault Mech from the upper).
    pub weight: f32,
    /// Full-depth pulses a second at most (0 none): a pulse that would start
    /// sooner after the last full-depth one than `1 / rate` follows a dip to
    /// `dip`, not to dark ([`DARK`]).
    pub rate: f64,
    /// What a dip over the cap leaves: the strongest channel's light, in
    /// times a lit surface's full light (the light is about eighty times
    /// that at a pulse's peak, so a dip to half the light would not be seen
    /// where the surfaces are held at full; and the ground away from the
    /// middle sees less by the light's fall with distance, so a dip that
    /// leaves the middle at three quarters left the lit ground about dark).
    pub dip: f32,
    /// Forced seed (0: the destruction's own, [`seed_of`]).
    pub seed: u64,
    /// Forced tons (0: the Mech's own).
    pub tons: i32,
}

/// **The pulses' stand-in**: 2 to 5 pulses over 0.3 to 0.7 s, each 60 to
/// 100 % of the flash's strength, the weight leaning half; at most three
/// full-depth pulses a second, a faster one dipping to about half as seen:
/// the light left at four times a surface's full (at 60 m at night the
/// view's middle kept half of what the flash adds, from the seat and the
/// chase view: the fifth amendment's strips; three quarters left it about
/// dark).
pub const PULSE: Pulse = Pulse {
    fewest: 2,
    most: 5,
    shortest: 0.3,
    longest: 0.7,
    weakest: 0.6,
    strongest: 1.0,
    weight: 0.5,
    rate: 3.0,
    dip: 4.0,
    seed: 0,
    tons: 0,
};

/// The pulses' look from [`PULSE_TUNE_LEVER`] over [`PULSE`], and what it did
/// not understand; `None` unless [`DESTRUCTION_LEVER`] is `pulse` or
/// `pulse-radiate`.
#[must_use]
pub fn pulse_from_env() -> Option<(Pulse, Vec<String>)> {
    Destruction::from_env().pulses().then(|| {
        PULSE.tuned(
            std::env::var(PULSE_TUNE_LEVER)
                .ok()
                .as_deref()
                .unwrap_or(""),
        )
    })
}

impl Pulse {
    /// The tune's text over `self`; a pair not understood is left out and
    /// named in the second value.
    #[must_use]
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    pub fn tuned(self, text: &str) -> (Self, Vec<String>) {
        let mut look = self;
        let mut unknown = Vec::new();
        for pair in text
            .split([',', ';'])
            .map(str::trim)
            .filter(|p| !p.is_empty())
        {
            let Some((name, value)) = pair.split_once('=') else {
                unknown.push(pair.to_owned());
                continue;
            };
            let (name, value) = (name.trim().to_ascii_lowercase(), value.trim());
            if name == "seed" {
                match value.parse::<u64>() {
                    Ok(seed) => look.seed = seed,
                    Err(_) => unknown.push(pair.to_owned()),
                }
                continue;
            }
            let Some(v) = value
                .parse::<f64>()
                .ok()
                .filter(|v| v.is_finite() && *v >= 0.0)
            else {
                unknown.push(pair.to_owned());
                continue;
            };
            match name.as_str() {
                "fewest" => look.fewest = (v.round() as usize).clamp(1, MOST_PULSES),
                "most" => look.most = (v.round() as usize).clamp(1, MOST_PULSES),
                "shortest" => look.shortest = v.clamp(0.05, 3.0),
                "longest" => look.longest = v.clamp(0.05, 3.0),
                "weakest" => look.weakest = (v as f32).min(2.0),
                "strongest" => look.strongest = (v as f32).min(2.0),
                "weight" => look.weight = (v as f32).min(1.0),
                "rate" => look.rate = v.min(60.0),
                "dip" => look.dip = (v as f32).min(32.0),
                "tons" => look.tons = v.round().min(200.0) as i32,
                _ => unknown.push(pair.to_owned()),
            }
        }
        look.most = look.most.max(look.fewest);
        look.longest = look.longest.max(look.shortest);
        look.strongest = look.strongest.max(look.weakest);
        (look, unknown)
    }

    /// The line that sets this look at launch.
    #[must_use]
    pub fn tune_line(self) -> String {
        format!(
            "{PULSE_TUNE_LEVER}='fewest={},most={},shortest={:.3},longest={:.3},weakest={:.2},strongest={:.2},weight={:.2},rate={:.1},dip={:.2},seed={},tons={}'",
            self.fewest,
            self.most,
            self.shortest,
            self.longest,
            self.weakest,
            self.strongest,
            self.weight,
            self.rate,
            self.dip,
            self.seed,
            self.tons
        )
    }

    /// **A destruction's pattern** under this look: its seed the forced one
    /// or `own` ([`seed_of`]), its tons the forced or the Mech's `tons`.
    #[must_use]
    pub fn pattern(self, own: u64, tons: i32) -> Pattern {
        Pattern::of(
            self,
            if self.seed == 0 { own } else { self.seed },
            if self.tons > 0 { self.tons } else { tons },
        )
    }
}

/// One step of an integer mix (splitmix64's), so a seed's draws are the
/// same on every machine (no float hash: [`seed_of`]).
fn mix(z: u64) -> u64 {
    let z = z.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    let z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

/// **A destruction's seed**: an integer hash of the Mech's place `at` (world
/// units) rounded to the metre, its actor `id` and the `tick` of its
/// destruction, latched at the event (a wreck goes on taking damage and may
/// move). Two Mechs dying on one spot differ; a replay gives the same. It
/// draws nothing from the simulation's random numbers and changes no state.
#[must_use]
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
pub fn seed_of(at: [f64; 3], id: u64, tick: i32) -> u64 {
    let metre = |v: f64| (v / 100.0).round() as i64 as u64;
    [
        metre(at[0]),
        metre(at[1]),
        metre(at[2]),
        id,
        u64::from(tick as u32),
    ]
    .into_iter()
    .fold(0x6A09_E667_F3BC_C909, |h, v| mix(h ^ v))
}

/// **A destruction's pulses**, picked once from its seed: how many, each
/// one's start (seconds after the destruction; the first at 0) and strength
/// (a share of the flash's, rising to the last), whether the dip before each
/// goes to dark (`deep`; the first's from dark, the others' by the rate
/// cap), and the whole's length.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pattern {
    pub seed: u64,
    pub tons: i32,
    pub count: usize,
    pub starts: [f64; MOST_PULSES],
    pub strengths: [f32; MOST_PULSES],
    pub deep: [bool; MOST_PULSES],
    pub dip: f32,
    pub total: f64,
}

/// A seed's draws in `[0, 1)`.
struct Draws(u64);

impl Draws {
    #[allow(clippy::cast_precision_loss)]
    fn next(&mut self) -> f64 {
        self.0 = mix(self.0);
        (self.0 >> 11) as f64 / (1u64 << 53) as f64
    }
}

impl Pattern {
    /// **The pattern `look` gives `seed` on a Mech of `tons`**: the count,
    /// the whole's length and each strength drawn in their ranges, each draw
    /// leaned by the weight ([`Pulse::weight`]); the strengths in rising
    /// order, so the last is the strongest; the last pulse (the release)
    /// given 35 to 50 % of the whole, the breach's pulses the rest in
    /// uneven slots (each slot's share drawn from 0.4 to 1.6); the dips
    /// full-depth no more often than the rate cap allows.
    #[must_use]
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        clippy::cast_precision_loss
    )]
    pub fn of(look: Pulse, seed: u64, tons: i32) -> Self {
        let mut draws = Draws(seed);
        let w = (f64::from(tons - LIGHTEST) / f64::from(HEAVIEST - LIGHTEST)).clamp(0.0, 1.0);
        let b = f64::from(look.weight.clamp(0.0, 1.0));
        let mut lean = || draws.next() * (1.0 - b) + w * b;
        let fewest = look.fewest.clamp(1, MOST_PULSES);
        let most = look.most.clamp(fewest, MOST_PULSES);
        let count = (fewest + (lean() * (most - fewest + 1) as f64) as usize).min(most);
        let total = look.shortest + lean() * (look.longest - look.shortest).max(0.0);
        let mut strengths = [0.0f32; MOST_PULSES];
        for s in strengths.iter_mut().take(count) {
            *s = look.weakest + (lean() as f32) * (look.strongest - look.weakest).max(0.0);
        }
        strengths[..count].sort_by(f32::total_cmp);
        let last = if count > 1 {
            total * (0.35 + 0.15 * draws.next())
        } else {
            total
        };
        let mut slots = [0.0f64; MOST_PULSES];
        for s in slots.iter_mut().take(count - 1) {
            *s = 0.4 + 1.2 * draws.next();
        }
        let sum: f64 = slots.iter().sum();
        let mut starts = [0.0f64; MOST_PULSES];
        for k in 1..count {
            starts[k] = starts[k - 1] + (total - last) * slots[k - 1] / sum.max(1e-9);
        }
        let mut deep = [false; MOST_PULSES];
        deep[0] = true;
        let mut full = 0.0;
        for (d, &start) in deep.iter_mut().zip(&starts).take(count).skip(1) {
            *d = look.rate <= 0.0 || start - full >= 1.0 / look.rate - 1e-9;
            if *d {
                full = start;
            }
        }
        Self {
            seed,
            tons,
            count,
            starts,
            strengths,
            deep,
            dip: look.dip.max(0.0),
            total,
        }
    }

    /// When the last pulse (the release) starts: the radiating light leaves
    /// from it.
    #[must_use]
    pub fn release(&self) -> f64 {
        self.starts[self.count.max(1) - 1]
    }

    /// Where pulse `k`'s fall ends, a share of the flash's strength `peak`
    /// (its strongest channel): about dark ([`DARK`]) before a full-depth
    /// pulse, [`Pulse::dip`] before one over the cap (both in times a lit
    /// surface's full light).
    fn trough(&self, k: usize, peak: f32) -> f32 {
        let a = self.strengths[k].max(1e-4);
        let left = if self.deep[k + 1] { DARK } else { self.dip };
        (left / peak.max(1.0)).min(a)
    }

    /// **The pulses' share of the flash's light** `seconds` after the
    /// destruction, `peak` the flash's strongest channel: each pulse rises
    /// straight from the dip before it to its strength in [`PULSE_RISE`] (at
    /// most a quarter of its slot), is whole for [`BREACH_HOLD`] of its slot
    /// (the last for a third), then falls geometrically to its dip by its
    /// slot's end (the last, as the steady flash's seen fade, to a lit
    /// surface's full light, and none after the whole).
    #[must_use]
    #[allow(clippy::cast_possible_truncation)]
    pub fn share(&self, seconds: f64, peak: f32) -> f32 {
        if self.count == 0 || !(0.0..self.total).contains(&seconds) {
            return 0.0;
        }
        let k = (0..self.count)
            .rev()
            .find(|&k| self.starts[k] <= seconds)
            .unwrap_or(0);
        let last = k + 1 == self.count;
        let end = if last { self.total } else { self.starts[k + 1] };
        let slot = (end - self.starts[k]).max(1e-6);
        let local = seconds - self.starts[k];
        let a = self.strengths[k].max(1e-4);
        let before = if k == 0 {
            0.0
        } else {
            self.trough(k - 1, peak)
        };
        let rise = PULSE_RISE.min(0.25 * slot);
        if local < rise {
            return before + (a - before) * (local / rise) as f32;
        }
        let held = rise.max(slot * if last { 1.0 / 3.0 } else { BREACH_HOLD });
        if local < held {
            return a;
        }
        let floor = if last {
            1.0 / peak.max(1.0)
        } else {
            self.trough(k, peak)
        }
        .min(a);
        let x = (local - held) / (slot - held).max(1e-6);
        a * (floor / a).powf(x as f32)
    }

    /// The pattern in words for the log: its seed and tons, its pulses'
    /// starts (ms), strengths and dips, and its length.
    #[must_use]
    pub fn summary(&self) -> String {
        let pulses: Vec<String> = (0..self.count)
            .map(|k| {
                format!(
                    "{:.0} ms {:.2}{}",
                    self.starts[k] * 1_000.0,
                    self.strengths[k],
                    if self.deep[k] { "" } else { " (dip)" }
                )
            })
            .collect();
        format!(
            "seed {} tons {}: {} pulses over {:.0} ms [{}]",
            self.seed,
            self.tons,
            self.count,
            self.total * 1_000.0,
            pulses.join(", ")
        )
    }
}

/// **Whether the destruction flash's fade is seen** ([`seen_share`]): not
/// under [`LOOK_LEVER`]`=flown`, where it fades straight as flown.
#[must_use]
pub fn destruction_seen() -> bool {
    !std::env::var(LOOK_LEVER).is_ok_and(|w| w.trim().eq_ignore_ascii_case("flown"))
}

/// [`DESTRUCTION`] (under [`LOOK_LEVER`]`=flown`, [`DESTRUCTION_FLOWN`])
/// with [`DESTRUCTION_TUNE_LEVER`] over it, and what the tune did not
/// understand.
#[must_use]
pub fn destruction_from_env() -> (Look, Vec<String>) {
    let base = if destruction_seen() {
        DESTRUCTION
    } else {
        DESTRUCTION_FLOWN
    };
    match std::env::var(DESTRUCTION_TUNE_LEVER) {
        Ok(text) => base.tuned(&text),
        Err(_) => (base, Vec::new()),
    }
}

/// **A Mech's destruction's flash** at `at` (its middle), on step `tick`.
#[must_use]
pub fn of_death(look: Look, at: [f64; 3], tick: i32) -> Flash {
    Flash {
        at,
        colour: DESTRUCTION_COLOUR.map(|c| c * look.peak),
        tick,
        class: Class::Death,
        pulse: None,
    }
}

/// The dial's ranges: strength in times `bright`'s, reach in metres, life in
/// seconds; hold a share of the life; the glow in metres; the surfaces' share
/// in times `bright`'s (its top, all of the strength).
pub const STRENGTH_RANGE: (f32, f32) = (0.0, 40.0);
pub const REACH_RANGE: (f32, f32) = (1.0, 80.0);
pub const LIFE_RANGE: (f64, f64) = (0.02, 1.0);
pub const GLOW_RANGE: (f32, f32) = (0.0, 20.0);
pub const SURFACE_RANGE: (f32, f32) = (0.25, 40.0);

impl Default for Look {
    fn default() -> Self {
        DEFAULT
    }
}

impl Look {
    /// [`LOOK_LEVER`]'s word: `soft`, `bright`, `clamped`; anything else,
    /// [`DEFAULT`].
    #[must_use]
    pub fn of(word: Option<&str>) -> Self {
        match word.map(|w| w.trim().to_ascii_lowercase()).as_deref() {
            Some("soft") => SOFT,
            Some("bright") => BRIGHT,
            Some("clamped") => CLAMPED,
            _ => DEFAULT,
        }
    }

    /// The surfaces' share held to `surface`: the factor on a flash's light.
    #[must_use]
    pub fn surface_share(self) -> f32 {
        let most = self.surface * BRIGHT.peak;
        if most.is_finite() && most < self.peak && self.peak > 0.0 {
            most / self.peak
        } else {
            1.0
        }
    }

    /// The strength in times `bright`'s.
    #[must_use]
    pub fn strength(self) -> f32 {
        self.peak / BRIGHT.peak
    }

    /// **[`TUNE_LEVER`]'s text over `self`**: `name=value` pairs split by
    /// commas, `strength` (times `bright`'s), `reach` (metres), `life`
    /// (seconds), `hold` (a share of the life), `glow` (metres, 0 none),
    /// `surface` (times `bright`'s, or `all`); a pair not understood is left
    /// out and named in the second value.
    #[must_use]
    pub fn tuned(self, text: &str) -> (Self, Vec<String>) {
        let mut look = self;
        let mut hold_share = self.hold / self.life.max(1e-6);
        let mut unknown = Vec::new();
        for pair in text
            .split([',', ';'])
            .map(str::trim)
            .filter(|p| !p.is_empty())
        {
            let parsed = pair
                .split_once('=')
                .and_then(|(name, value)| {
                    let value = value.trim();
                    Some((
                        name.trim().to_ascii_lowercase(),
                        if value.eq_ignore_ascii_case("all") {
                            f64::INFINITY
                        } else {
                            value.parse::<f64>().ok()?
                        },
                    ))
                })
                .filter(|(name, value)| {
                    *value >= 0.0 && (value.is_finite() || name.as_str() == "surface")
                });
            #[allow(clippy::cast_possible_truncation)]
            match parsed {
                Some((name, value)) if name == "strength" => {
                    look.peak = (value as f32) * BRIGHT.peak
                }
                Some((name, value)) if name == "reach" => {
                    look.reach = (value as f32).max(0.01) * 100.0
                }
                Some((name, value)) if name == "life" => look.life = value.max(0.001),
                Some((name, value)) if name == "hold" => hold_share = value.min(1.0),
                Some((name, value)) if name == "glow" => look.glow = (value as f32) * 100.0,
                Some((name, value)) if name == "surface" => look.surface = value as f32,
                _ => unknown.push(pair.to_owned()),
            }
        }
        look.hold = look.life * hold_share;
        (look, unknown)
    }

    /// The line that sets this look at launch by `lever`.
    #[must_use]
    pub fn tune_line_for(self, lever: &str) -> String {
        let pairs: Vec<String> = self
            .pairs()
            .into_iter()
            .map(|(key, value)| format!("{key}={value}"))
            .collect();
        format!("{lever}='{}'", pairs.join(","))
    }

    /// The look's six numbers as the tune writes them.
    #[must_use]
    pub fn pairs(self) -> [(&'static str, String); 6] {
        [
            ("strength", format!("{:.2}", self.strength())),
            ("reach", format!("{:.1}", self.reach / 100.0)),
            ("life", format!("{:.3}", self.life)),
            ("hold", format!("{:.2}", self.hold / self.life.max(1e-6))),
            ("glow", format!("{:.1}", self.glow / 100.0)),
            (
                "surface",
                if self.surface.is_finite() {
                    format!("{:.2}", self.surface)
                } else {
                    "all".to_owned()
                },
            ),
        ]
    }
}

/// **A flash's class** (the third amendment, 2026-12-10; the owner: the blue
/// large lasers "brighter and more massive", the small "slightly lesser"
/// than the medium, and "a light flash for PPC, Gauss, LRM and other weapon
/// impacts as well"): which weapon's hit it is, each with its own look in a
/// [`Table`]. `Death` is the destruction flash's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Class {
    Large,
    Medium,
    Small,
    Round,
    Ppc,
    Gauss,
    Cannon,
    Lrm,
    Srm,
    Heavy,
    Death,
}

/// How many classes.
pub const CLASSES: usize = 11;

/// The weapons' classes, in the dial's order (all but the destruction's).
pub const WEAPONS: [Class; 10] = [
    Class::Large,
    Class::Medium,
    Class::Small,
    Class::Round,
    Class::Ppc,
    Class::Gauss,
    Class::Cannon,
    Class::Lrm,
    Class::Srm,
    Class::Heavy,
];

/// A Gauss rifle's round's weapon type (the debris's `GAUSS_TYPE`).
const GAUSS_WEAPON: i32 = 7;
/// A PPC's weapon type and its impact's effect.
const PPC_WEAPON: i32 = 6;
const PPC_EFFECT: usize = 6;
/// The ballistics' impact (the autocannons' shells and the Gauss's slug).
const BALLISTIC_EFFECT: usize = 11;
/// The missiles' impact (LRM and SRM); a round under this damage is an
/// LRM's (the balance census's own split).
const MISSILE_EFFECT: usize = 3;
const LRM_DAMAGE: f32 = 1.5;
/// The torpedo's and Arrow IV's impacts.
const HEAVY_EFFECTS: [usize; 2] = [34, 35];

impl Class {
    /// Its place in a [`Table`].
    #[must_use]
    pub fn index(self) -> usize {
        self as usize
    }

    /// Its word in the tune's keys (`large.strength=8`).
    #[must_use]
    pub fn word(self) -> &'static str {
        match self {
            Self::Large => "large",
            Self::Medium => "medium",
            Self::Small => "small",
            Self::Round => "round",
            Self::Ppc => "ppc",
            Self::Gauss => "gauss",
            Self::Cannon => "cannon",
            Self::Lrm => "lrm",
            Self::Srm => "srm",
            Self::Heavy => "heavy",
            Self::Death => "death",
        }
    }

    /// What it covers, for the dial.
    #[must_use]
    pub fn what(self) -> &'static str {
        match self {
            Self::Large => "the large lasers: large, ER large, large pulse (the blue)",
            Self::Medium => "the medium lasers: medium, ER medium, medium pulse (the green)",
            Self::Small => "the small lasers: small, ER small, small pulse (the red)",
            Self::Round => "a machine gun's or an AMS's round",
            Self::Ppc => "a PPC's bolt (and the ER PPC's)",
            Self::Gauss => "a Gauss rifle's slug",
            Self::Cannon => "an autocannon's shell (AC/2 to AC/20, Ultra and LB-X)",
            Self::Lrm => "an LRM's missile, for as long as its fireball burns",
            Self::Srm => "an SRM's missile, for as long as its fireball burns",
            Self::Heavy => "a torpedo or an Arrow IV shell",
            Self::Death => "a Mech's destruction",
        }
    }

    /// The class of a word.
    #[must_use]
    pub fn of_word(word: &str) -> Option<Self> {
        WEAPONS
            .into_iter()
            .find(|c| c.word().eq_ignore_ascii_case(word.trim()))
    }

    /// A laser's hit by its size (0 large, 1 medium, 2 small), or a round's.
    #[must_use]
    pub fn of_laser(laser: Option<usize>) -> Self {
        match laser {
            Some(0) => Self::Large,
            Some(1) => Self::Medium,
            Some(_) => Self::Small,
            None => Self::Round,
        }
    }

    /// **The class of another weapon's impact**: by its effect, its round's
    /// weapon type and its damage; `None` for a laser's or a round's (drawn
    /// as hits, [`Self::of_laser`]) and anything that lands no weapon's hit.
    #[must_use]
    pub fn of_impact(effect: usize, weapon_type: i32, damage: f32) -> Option<Self> {
        if weapon_type == GAUSS_WEAPON {
            Some(Self::Gauss)
        } else if effect == BALLISTIC_EFFECT {
            Some(Self::Cannon)
        } else if effect == PPC_EFFECT || weapon_type == PPC_WEAPON {
            Some(Self::Ppc)
        } else if effect == MISSILE_EFFECT {
            Some(if damage < LRM_DAMAGE {
                Self::Lrm
            } else {
                Self::Srm
            })
        } else if HEAVY_EFFECTS.contains(&effect) {
            Some(Self::Heavy)
        } else {
            None
        }
    }

    /// The colour of a class that has its own (linear, the strongest channel
    /// 1): every one but the lasers', which take their beam's.
    #[must_use]
    pub fn colour(self) -> [f32; 3] {
        match self {
            Self::Large | Self::Medium | Self::Small | Self::Round => ROUND_COLOUR,
            // The explosions' own lights' (`LIGHT_ELECTRIC`, `LIGHT_WARM`).
            Self::Ppc => [0.55, 0.7, 1.0],
            Self::Gauss => [0.75, 0.85, 1.0],
            Self::Cannon => [1.0, 0.72, 0.38],
            Self::Lrm | Self::Srm | Self::Heavy => [1.0, 0.6, 0.25],
            Self::Death => DESTRUCTION_COLOUR,
        }
    }
}

/// **A class's flash**: its look and the share of the look's peak its
/// colour takes (1 but under a flown look, where the medium and small lasers
/// and the rounds took 0.8, 0.6 and 0.6 of one look).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Entry {
    pub look: Look,
    pub share: f32,
}

/// Which looks a [`Table`] starts from: the classes' own (the default since
/// 2026-12-10), or one look for the lasers and rounds alone as flown before,
/// by [`LOOK_LEVER`]'s word.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Classes,
    Flown(&'static str),
}

/// **Each class's flash** (`None`, no flash for it), and what it started
/// from.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Table {
    pub entries: [Option<Entry>; CLASSES],
    pub kind: Kind,
    /// The destruction's flash fades as [`seen_share`] (not under a flown
    /// look).
    pub seen: bool,
}

/// `clamped` (no glow, all of the strength on the surfaces) at `strength`
/// times `bright`, `reach` metres, gone by `life` seconds, whole for `hold`
/// of it.
const fn clamped(strength: f32, reach: f32, life: f64, hold: f64) -> Look {
    Look {
        peak: strength * BRIGHT.peak,
        reach: reach * 100.0,
        life,
        hold: life * hold,
        glow: 0.0,
        surface: f32::INFINITY,
    }
}

/// **The classes' looks by default** (the third amendment, 2026-12-10;
/// stand-ins but the large lasers' surface, his 8.0): every one `clamped`
/// (he: "The clamped result seemed better"). The mediums today's clamped
/// medium (four times `bright` at 0.8: 3.2, 15 m); the larges eight times
/// with their surface at his 8.0 and 20 m; the smalls today's 0.6 share
/// (2.4) at 12 m; the rounds as today (2.4, 15 m). The others in their
/// explosions' colours: a PPC 8 times, 25 m, half a second (its flash's
/// puffs' life); a Gauss 6 times, 20 m, 0.15 s (its flash's); a shell 4
/// times, 15 m, 0.25 s; a missile 3 (LRM) or 4 (SRM) times, 12 or 15 m, for
/// 0.9 s (its fireball's longest life), whole for its 0.12 s white-hot
/// flash; a torpedo or an Arrow IV 8 times, 30 m, 0.9 s.
pub const CLASS_LOOKS: [(Class, Look); 10] = [
    (
        Class::Large,
        Look {
            surface: 8.0,
            ..clamped(8.0, 20.0, 0.1, 0.5)
        },
    ),
    (Class::Medium, clamped(3.2, 15.0, 0.1, 0.5)),
    (Class::Small, clamped(2.4, 12.0, 0.1, 0.5)),
    (Class::Round, clamped(2.4, 15.0, 0.1, 0.5)),
    (Class::Ppc, clamped(8.0, 25.0, 0.5, 0.2)),
    (Class::Gauss, clamped(6.0, 20.0, 0.15, 0.33)),
    (Class::Cannon, clamped(4.0, 15.0, 0.25, 0.3)),
    (Class::Lrm, clamped(3.0, 12.0, 0.9, 0.13)),
    (Class::Srm, clamped(4.0, 15.0, 0.9, 0.13)),
    (Class::Heavy, clamped(8.0, 30.0, 0.9, 0.13)),
];

impl Default for Table {
    fn default() -> Self {
        Self::classes()
    }
}

/// The flown looks' words ([`LOOK_LEVER`]): each the one look the lasers and
/// rounds took before the classes; `flown` the default as flown
/// (`wr11-1-2bfa78f4`).
pub const FLOWN_WORDS: [&str; 4] = ["flown", "soft", "bright", "clamped"];

impl Table {
    /// The classes' own looks ([`CLASS_LOOKS`]): the default.
    #[must_use]
    pub fn classes() -> Self {
        let mut entries = [None; CLASSES];
        for (class, look) in CLASS_LOOKS {
            entries[class.index()] = Some(Entry { look, share: 1.0 });
        }
        Self {
            entries,
            kind: Kind::Classes,
            seen: false,
        }
    }

    /// **As flown before the classes**: `look` for the lasers and the
    /// rounds, a large laser at its peak, a medium at 0.8, a small and a
    /// round at 0.6; no other weapon's hit flashes.
    #[must_use]
    pub fn flown(look: Look) -> Self {
        let mut entries = [None; CLASSES];
        for (class, share) in [
            (Class::Large, LASER_SHARE[0]),
            (Class::Medium, LASER_SHARE[1]),
            (Class::Small, LASER_SHARE[2]),
            (Class::Round, ROUND_SHARE),
        ] {
            entries[class.index()] = Some(Entry { look, share });
        }
        Self {
            entries,
            kind: Kind::Flown("flown"),
            seen: false,
        }
    }

    /// One look for every class (the destruction flash's).
    #[must_use]
    pub fn uniform(look: Look) -> Self {
        Self {
            entries: [Some(Entry { look, share: 1.0 }); CLASSES],
            kind: Kind::Flown("flown"),
            seen: false,
        }
    }

    /// **The destruction flash's table**: `look` for it, its fade seen
    /// ([`seen_share`]) unless under a flown look ([`destruction_seen`]).
    #[must_use]
    pub fn destruction(look: Look, seen: bool) -> Self {
        Self {
            seen,
            ..Self::uniform(look)
        }
    }

    /// The table a kind starts from, untuned.
    #[must_use]
    pub fn of_kind(kind: Kind) -> Self {
        match kind {
            Kind::Classes => Self::classes(),
            Kind::Flown(word) => Self {
                kind,
                ..Self::flown(Look::of(Some(word)))
            },
        }
    }

    /// A class's flash, if it has one.
    #[must_use]
    pub fn get(&self, class: Class) -> Option<Entry> {
        self.entries[class.index()]
    }

    /// The longest life of any class's flash.
    #[must_use]
    pub fn longest_life(&self) -> f64 {
        self.entries
            .iter()
            .flatten()
            .map(|e| e.look.life)
            .fold(0.0, f64::max)
    }

    /// Whether any class but the lasers' and the rounds' flashes.
    #[must_use]
    pub fn other_weapons(&self) -> bool {
        WEAPONS[4..].iter().any(|&c| self.get(c).is_some())
    }

    /// **[`LOOK_LEVER`]'s word and [`TUNE_LEVER`]'s text**: unset or any
    /// other word, the classes ([`Self::classes`]); `flown`, `soft`,
    /// `bright` or `clamped`, that one look as flown ([`Self::flown`]). The
    /// tune's pairs without a class over every class (under a flown look,
    /// over the one look, as before); `<class>.<key>=` over one class's (a
    /// class with no flash takes its classes' look first). The pairs not
    /// understood are named in the second value.
    #[must_use]
    pub fn of(word: Option<&str>, tune: Option<&str>) -> (Self, Vec<String>) {
        let word = word.map(|w| w.trim().to_ascii_lowercase());
        let kind = FLOWN_WORDS
            .into_iter()
            .find(|w| Some(*w) == word.as_deref())
            .map_or(Kind::Classes, Kind::Flown);
        let mut unknown = Vec::new();
        let mut every = Vec::new();
        let mut each: Vec<(Class, Vec<&str>)> = Vec::new();
        for pair in tune
            .unwrap_or("")
            .split([',', ';'])
            .map(str::trim)
            .filter(|p| !p.is_empty())
        {
            match pair.split_once('.').filter(|(c, _)| !c.contains('=')) {
                Some((class, rest)) => match Class::of_word(class) {
                    Some(class) => match each.iter_mut().find(|(c, _)| *c == class) {
                        Some((_, pairs)) => pairs.push(rest),
                        None => each.push((class, vec![rest])),
                    },
                    None => unknown.push(pair.to_owned()),
                },
                None => every.push(pair),
            }
        }
        let every = every.join(",");
        let mut table = match kind {
            Kind::Classes => {
                let mut table = Self::classes();
                for (k, entry) in table.entries.iter_mut().enumerate() {
                    if let Some(entry) = entry {
                        let (look, missed) = entry.look.tuned(&every);
                        entry.look = look;
                        if k == 0 {
                            unknown.extend(missed);
                        }
                    }
                }
                table
            }
            Kind::Flown(word) => {
                let (look, missed) = Look::of(Some(word)).tuned(&every);
                unknown.extend(missed);
                Self {
                    kind,
                    ..Self::flown(look)
                }
            }
        };
        let classes = Self::classes();
        for (class, pairs) in each {
            let entry = table.entries[class.index()]
                .or(classes.get(class))
                .expect("every weapon's class has a look");
            let (look, missed) = entry.look.tuned(&pairs.join(","));
            unknown.extend(missed.into_iter().map(|p| format!("{}.{p}", class.word())));
            table.entries[class.index()] = Some(Entry { look, ..entry });
        }
        (table, unknown)
    }

    /// [`LOOK_LEVER`] and [`TUNE_LEVER`] read.
    #[must_use]
    pub fn from_env() -> (Self, Vec<String>) {
        Self::of(
            std::env::var(LOOK_LEVER).ok().as_deref(),
            std::env::var(TUNE_LEVER).ok().as_deref(),
        )
    }

    /// **The line that sets this table at launch** (the dial's readout):
    /// each class's numbers that differ from its kind's untuned table, as
    /// `<class>.<key>=`, a class with no flash there as its full look, one
    /// with none here as `strength=0`; under a flown look the look's word
    /// first.
    #[must_use]
    pub fn tune_line(&self) -> String {
        let base = Self::of_kind(self.kind);
        let mut pairs = Vec::new();
        for class in WEAPONS {
            match (self.get(class), base.get(class)) {
                (Some(now), was) => {
                    let was = was.map(|e| e.look.pairs());
                    for (k, (key, value)) in now.look.pairs().into_iter().enumerate() {
                        if was.as_ref().is_none_or(|w| w[k].1 != value) {
                            pairs.push(format!("{}.{key}={value}", class.word()));
                        }
                    }
                }
                (None, Some(_)) => pairs.push(format!("{}.strength=0", class.word())),
                (None, None) => {}
            }
        }
        let tune = format!("{TUNE_LEVER}='{}'", pairs.join(","));
        match self.kind {
            Kind::Classes => tune,
            Kind::Flown(word) => format!("{LOOK_LEVER}={word} {tune}"),
        }
    }

    /// **The look's words for the log**: each class's strength, reach and
    /// life.
    #[must_use]
    pub fn summary(&self) -> String {
        WEAPONS
            .iter()
            .filter_map(|&class| {
                self.get(class).map(|e| {
                    format!(
                        "{} {:.2} times bright, {} m, {} s",
                        class.word(),
                        e.look.strength() * e.share,
                        e.look.reach / 100.0,
                        e.look.life
                    )
                })
            })
            .collect::<Vec<_>>()
            .join("; ")
    }
}

/// Flashes alive at one moment within this of a group's first (world units,
/// 15 m) are one light.
pub const MERGE_REACH: f64 = 1_500.0;
/// A merged flash's strongest channel is held to this many times one
/// flash's peak.
pub const CAP: f32 = 1.5;
/// The most flashes (groups) a frame offers, the newest.
pub const MOST_OFFERED: usize = 8;
/// How far out from the surface struck the light stands (world units).
pub const OUT: f64 = 60.0;
/// A machine gun's or an AMS's round: a muzzle-flash yellow, at this share
/// of a large laser's peak.
pub const ROUND_COLOUR: [f32; 3] = [1.0, 0.78, 0.42];
pub const ROUND_SHARE: f32 = 0.6;
/// A laser's flash by its size (0 large, 1 medium, 2 small), a share of the
/// peak.
pub const LASER_SHARE: [f32; 3] = [1.0, 0.8, 0.6];

/// **One hit's flash**: where its light stands, its colour at full (the
/// look's peak and the weapon's share applied), and its step.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Flash {
    pub at: [f64; 3],
    pub colour: [f32; 3],
    pub tick: i32,
    pub class: Class,
    /// A destruction's pulses, where they are asked for ([`Pattern`]).
    pub pulse: Option<Pattern>,
}

/// **The flash of a hit** at `at` (already the drawn place), about `normal`
/// (`None` the world's up), of a laser of `laser`'s size in its beam's sRGB
/// `beam` or a round, on step `tick`, under one look as flown
/// ([`Table::flown`]).
#[cfg(test)]
#[must_use]
pub fn of_hit(
    look: Look,
    at: [f64; 3],
    normal: Option<[f64; 3]>,
    laser: Option<usize>,
    beam: [u8; 3],
    tick: i32,
) -> Flash {
    of_class(
        &Table::flown(look),
        Class::of_laser(laser),
        at,
        normal,
        laser.map_or(ROUND_COLOUR, |_| beam.map(|c| f32::from(c) / 255.0)),
        tick,
    )
    .expect("a laser's and a round's flash")
}

/// **The flash of a hit of `class`** at `at` (already the drawn place),
/// about `normal` (`None` the world's up), in `colour` (linear), on step
/// `tick`; `None` where the table gives the class no flash or none of
/// strength.
#[must_use]
pub fn of_class(
    table: &Table,
    class: Class,
    at: [f64; 3],
    normal: Option<[f64; 3]>,
    colour: [f32; 3],
    tick: i32,
) -> Option<Flash> {
    let Entry { look, share } = table.get(class)?;
    if look.peak * share <= 0.0 {
        return None;
    }
    let out = super::turn_up(normal, [0.0, OUT, 0.0]);
    // The colour's strongest channel at the look's peak by the share.
    let top = colour.iter().copied().fold(0.0f32, f32::max).max(1e-3);
    Some(Flash {
        at: [at[0] + out[0], at[1] + out[1], at[2] + out[2]],
        colour: colour.map(|c| c / top * look.peak * share),
        tick,
        class,
        pulse: None,
    })
}

/// A flash's share of its full light `seconds` after its hit: whole for
/// `look`'s hold, down to none at its life.
#[must_use]
#[allow(clippy::cast_possible_truncation)]
pub fn share(look: Look, seconds: f64) -> f32 {
    if !(0.0..look.life).contains(&seconds) {
        0.0
    } else if seconds < look.hold {
        1.0
    } else {
        (1.0 - (seconds - look.hold) / (look.life - look.hold).max(1e-6)) as f32
    }
}

/// **A fade that is seen** (the destruction flash's, the third amendment;
/// the owner: "sudden ramp up to bright, then fade out over 100ms"): whole
/// for `look`'s hold, then falling geometrically so that the light's
/// strongest channel goes from the peak down to 1 (a surface's full light,
/// the clamp's level) over the fade, and none at its life. A straight fade
/// from a peak far over the clamp ([`share`]) stays above it for nearly the
/// whole fade, so no fade is seen until its last frames (the 80 m strip).
#[must_use]
#[allow(clippy::cast_possible_truncation)]
pub fn seen_share(look: Look, seconds: f64) -> f32 {
    if !(0.0..look.life).contains(&seconds) {
        0.0
    } else if seconds < look.hold {
        1.0
    } else {
        let x = (seconds - look.hold) / (look.life - look.hold).max(1e-6);
        (f64::from(look.peak.max(1.0))).powf(-x) as f32
    }
}

/// **The flashes' lights at step `now`** (`steps` a second), merged: in the
/// held order (oldest first), a live flash joins the first group whose first
/// stands within [`MERGE_REACH`], else begins one; each group one light at
/// its flashes' middle by their strength, their colours summed and held to
/// [`CAP`] times its strongest look's peak; the newest [`MOST_OFFERED`]
/// groups (the cap on a volley: an LRM 20's missiles landing together are a
/// few groups). Each flash takes its class's look from `table`; a group
/// reaches as far as its farthest-reaching flash. None under the box law
/// (`falloff` off). The surfaces take [`Look::surface_share`] of each, its
/// strongest flash's.
#[must_use]
#[allow(clippy::cast_possible_truncation)]
pub fn lights(
    flashes: &[Flash],
    now: i32,
    steps: f64,
    table: &Table,
    falloff: bool,
) -> Vec<PointLight> {
    if !falloff {
        return Vec::new();
    }
    groups(flashes, now, steps, table)
        .into_iter()
        .map(|group| PointLight {
            position: Vec3::new(group.at[0] as f32, group.at[1] as f32, group.at[2] as f32),
            radius: group.reach,
            colour: group.colour.map(|c| c * group.surface),
            falloff: true,
        })
        .collect()
}

/// The glow is whole (its alpha full) where a flash's strongest channel is
/// this: twice `bright`'s peak, so a medium laser's at the default is past
/// it and at `bright` short of it.
pub const GLOW_FULL: f32 = 2.0 * BRIGHT.peak;

/// How fast the glow's colour goes to white as the strength rises: each
/// channel `1 - exp(-hue * k * GLOW_EXPOSURE)`, `k` the strongest channel
/// over [`GLOW_FULL`]; the beam's own channel full first, then the others.
pub const GLOW_EXPOSURE: f32 = 2.0;

/// The glow stands this many of its sizes nearer the eye than the flash
/// (at most half the way), so the surface struck does not cut it in half.
pub const GLOW_TOWARD_EYE: f64 = 1.0;

/// **The glow's share fed to the bloom**: the glows are drawn into the frame
/// whole, then again into the bloom's effects glow alone with their alpha
/// times this (at night the bloom lays its glow on four times over: at a
/// whole share the default's glow was a white disc).
pub const GLOW_BLOOM_SHARE: f32 = 0.25;

/// The glows as fed to the bloom ([`GLOW_BLOOM_SHARE`]).
#[must_use]
pub fn bloom_feed(glows: &[mercs_render::halo::Halo]) -> Vec<mercs_render::halo::Halo> {
    glows
        .iter()
        .map(|g| mercs_render::halo::Halo {
            alpha: g.alpha * GLOW_BLOOM_SHARE,
            ..*g
        })
        .collect()
}

/// The least the glow reaches on the screen, pixels either side.
pub const GLOW_LEAST_PIXELS: f32 = 2.0;

/// **The flashes' glows at step `now`** seen from `eye` (world units), one
/// a light of [`lights`], unheld by the surfaces' share: a soft round glow
/// [`Look::glow`] across facing the eye, in the beam's colour going to white
/// as the strength rises past [`GLOW_FULL`], its alpha the strength's share
/// of that below it. Drawn as the beacons' glows are (`mercs_render::halo`),
/// tested against the world's depth, and again into the bloom's glow. None
/// under the box law, or with no glow.
#[must_use]
#[allow(clippy::cast_possible_truncation)]
pub fn glows(
    flashes: &[Flash],
    now: i32,
    steps: f64,
    table: &Table,
    falloff: bool,
    eye: [f64; 3],
) -> Vec<mercs_render::halo::Halo> {
    if !falloff || table.entries.iter().flatten().all(|e| e.look.glow <= 0.0) {
        return Vec::new();
    }
    groups(flashes, now, steps, table)
        .into_iter()
        .filter_map(
            |Group {
                 at, colour, glow, ..
             }| {
                let top = colour.iter().copied().fold(0.0f32, f32::max);
                if top <= 1e-4 || glow <= 0.0 {
                    return None;
                }
                let k = top / GLOW_FULL;
                let shade = colour.map(|c| {
                    ((1.0 - (-(c / top) * k * GLOW_EXPOSURE).exp()) * 255.0)
                        .round()
                        .clamp(0.0, 255.0) as u8
                });
                let toward: [f64; 3] = std::array::from_fn(|i| eye[i] - at[i]);
                let distance = toward.iter().map(|d| d * d).sum::<f64>().sqrt();
                let pull = if distance > 1e-3 {
                    (GLOW_TOWARD_EYE * f64::from(glow)).min(distance * 0.5) / distance
                } else {
                    0.0
                };
                Some(mercs_render::halo::Halo {
                    shape: mercs_render::halo::Shape::Point {
                        at: Vec3::new(
                            (at[0] + toward[0] * pull) as f32,
                            (at[1] + toward[1] * pull) as f32,
                            (at[2] + toward[2] * pull) as f32,
                        ),
                    },
                    reach: glow,
                    colour: shade,
                    alpha: k.min(1.0),
                    least_pixels: GLOW_LEAST_PIXELS,
                })
            },
        )
        .collect()
}

/// **A group of flashes at one moment**: its place, its colour (faded,
/// summed, held to [`CAP`] times its strongest look's peak), how far it
/// reaches, the surfaces' share of its strongest flash's look, and its
/// glow's size.
pub struct Group {
    pub at: [f64; 3],
    pub colour: [f32; 3],
    pub reach: f32,
    pub surface: f32,
    pub glow: f32,
}

/// **The flashes' groups at step `now`** ([`Group`]), each flash by its
/// class's look in `table`, the newest [`MOST_OFFERED`].
fn groups(flashes: &[Flash], now: i32, steps: f64, table: &Table) -> Vec<Group> {
    // A group: its first place, the strength-weighted sum of places, the
    // weights, the colour; its largest peak, reach and glow, and its
    // strongest flash's weight and surfaces' share.
    struct Gathered {
        first: [f64; 3],
        sum: [f64; 3],
        weight: f64,
        colour: [f32; 3],
        peak: f32,
        reach: f32,
        glow: f32,
        strongest: f64,
        surface: f32,
    }
    let mut groups: Vec<Gathered> = Vec::new();
    for flash in flashes {
        let Some(Entry { look, .. }) = table.get(flash.class) else {
            continue;
        };
        let seconds = f64::from(now - flash.tick) / steps;
        let s = match flash.pulse {
            Some(pulses) if flash.class == Class::Death => pulses.share(seconds, look.peak),
            _ if table.seen && flash.class == Class::Death => seen_share(look, seconds),
            _ => share(look, seconds),
        };
        if s <= 0.0 {
            continue;
        }
        let colour = flash.colour.map(|c| c * s);
        let w = f64::from(colour.iter().copied().fold(0.0f32, f32::max).max(1e-6));
        let near = |first: [f64; 3]| {
            (0..3)
                .map(|k| (first[k] - flash.at[k]).powi(2))
                .sum::<f64>()
                <= MERGE_REACH * MERGE_REACH
        };
        match groups.iter_mut().find(|g| near(g.first)) {
            Some(group) => {
                for (sum, at) in group.sum.iter_mut().zip(flash.at) {
                    *sum += at * w;
                }
                for (sum, c) in group.colour.iter_mut().zip(colour) {
                    *sum += c;
                }
                group.weight += w;
                group.peak = group.peak.max(look.peak);
                group.reach = group.reach.max(look.reach);
                group.glow = group.glow.max(look.glow);
                if w > group.strongest {
                    group.strongest = w;
                    group.surface = look.surface_share();
                }
            }
            None => groups.push(Gathered {
                first: flash.at,
                sum: flash.at.map(|c| c * w),
                weight: w,
                colour,
                peak: look.peak,
                reach: look.reach,
                glow: look.glow,
                strongest: w,
                surface: look.surface_share(),
            }),
        }
    }
    let skip = groups.len().saturating_sub(MOST_OFFERED);
    groups
        .into_iter()
        .skip(skip)
        .map(|g| {
            let cap = CAP * g.peak;
            let top = g.colour.iter().copied().fold(0.0f32, f32::max);
            let held = if top > cap { cap / top } else { 1.0 };
            Group {
                at: g.sum.map(|s| s / g.weight),
                colour: g.colour.map(|c| c * held),
                reach: g.reach,
                surface: g.surface,
                glow: g.glow,
            }
        })
        .collect()
}

/// **The dial** (`MERCS_IMPACT_FLASH_DIAL=on`; the owner, 2026-12-09:
/// "Perhaps give me a lever to adjust and I'll dial it in"): a temporary
/// panel the grave key shows in flight, a row of the weapons' classes to
/// pick which one it tunes (the third amendment), a slider for each of that
/// class's look's numbers, the line that sets the whole table at launch,
/// and buttons back to the launch's table and to the build's
/// ([`Table::classes`]); with [`DESTRUCTION_LEVER`]`=on` a second group for
/// the destruction flash. The flight's stick, pad and keys stay live under
/// it; the mouse is the panel's only while it is up.
#[derive(Debug, Clone, PartialEq)]
pub struct Dial {
    /// The table turned, handed to the debris every frame the panel runs.
    pub table: Table,
    /// The table the flight launched with.
    pub launched: Table,
    /// The class the sliders tune.
    pub class: Class,
    /// The destruction flash's look turned and launched with, where it is
    /// on.
    pub death: Option<(Look, Look)>,
    /// The radiating light's look turned and launched with, where it is on.
    pub radiate: Option<(Radiate, Radiate)>,
    /// The pulses' look turned and launched with, where they are on.
    pub pulse: Option<(Pulse, Pulse)>,
    /// Asked by its button: the last destruction's flash once more, under
    /// the look turned (taken by the flight each frame).
    pub again: bool,
    /// The last lines written to the log.
    printed: String,
}

impl Dial {
    /// A dial starting from `launched`, from `death` for the destruction
    /// flash where it is on, from `radiate` for the radiating light and
    /// from `pulse` for the pulses.
    #[must_use]
    pub fn new(
        launched: Table,
        death: Option<Look>,
        radiate: Option<Radiate>,
        pulse: Option<Pulse>,
    ) -> Self {
        let mut dial = Self {
            table: launched,
            launched,
            class: Class::Large,
            death: death.map(|d| (d, d)),
            radiate: radiate.map(|r| (r, r)),
            pulse: pulse.map(|p| (p, p)),
            again: false,
            printed: String::new(),
        };
        dial.printed = dial.lines();
        dial
    }

    /// A dial when [`DIAL_LEVER`] is `on`, starting from `launched` (and
    /// `death`, `radiate`, `pulse`).
    #[must_use]
    pub fn from_env(
        launched: Table,
        death: Option<Look>,
        radiate: Option<Radiate>,
        pulse: Option<Pulse>,
    ) -> Option<Self> {
        std::env::var(DIAL_LEVER)
            .is_ok_and(|v| v.trim().eq_ignore_ascii_case("on"))
            .then(|| Self::new(launched, death, radiate, pulse))
    }

    /// The pulses' look turned, where they are on.
    #[must_use]
    pub fn pulse_look(&self) -> Option<Pulse> {
        self.pulse.map(|(look, _)| look)
    }

    /// Whether the button asked for the last destruction's flash again
    /// (once).
    pub fn take_again(&mut self) -> bool {
        std::mem::take(&mut self.again)
    }

    /// The destruction flash's look turned, where it is on.
    #[must_use]
    pub fn death_look(&self) -> Option<Look> {
        self.death.map(|(look, _)| look)
    }

    /// The radiating light's look turned, where it is on.
    #[must_use]
    pub fn radiate_look(&self) -> Option<Radiate> {
        self.radiate.map(|(look, _)| look)
    }

    /// The lines the dial shows: the impact flashes' table's, then the
    /// destruction flash's and the radiating light's where they are on.
    fn lines(&self) -> String {
        let mut lines = self.table.tune_line();
        if let Some((death, _)) = self.death {
            lines.push(' ');
            lines.push_str(&death.tune_line_for(DESTRUCTION_TUNE_LEVER));
        }
        if let Some((radiate, _)) = self.radiate {
            lines.push(' ');
            lines.push_str(&radiate.tune_line());
        }
        if let Some((pulse, _)) = self.pulse {
            lines.push(' ');
            lines.push_str(&pulse.tune_line());
        }
        lines
    }

    /// The line to write to the log when it has changed and no slider is
    /// held.
    pub fn settled_line(&mut self, held: bool) -> Option<String> {
        let line = self.lines();
        (!held && line != self.printed).then(|| {
            self.printed.clone_from(&line);
            line
        })
    }
}

/// **One look's sliders**: strength, reach, life, hold, glow and the
/// surfaces' share, each with its default named in `defaults`.
fn sliders(ui: &mut egui::Ui, look: &mut Look, defaults: Look) {
    let mut strength = look.strength();
    ui.add(
        egui::Slider::new(&mut strength, STRENGTH_RANGE.0..=STRENGTH_RANGE.1)
            .logarithmic(true)
            .smallest_positive(0.25)
            .text(format!(
                "strength (times 'bright'; 'soft' 0.5, the default {})",
                defaults.strength()
            )),
    );
    look.peak = strength * BRIGHT.peak;
    let mut reach = look.reach / 100.0;
    ui.add(
        egui::Slider::new(&mut reach, REACH_RANGE.0..=REACH_RANGE.1)
            .logarithmic(true)
            .text(format!("reach (metres; {})", defaults.reach / 100.0)),
    );
    look.reach = reach * 100.0;
    let mut hold = look.hold / look.life.max(1e-6);
    let mut life = look.life;
    ui.add(
        egui::Slider::new(&mut life, LIFE_RANGE.0..=LIFE_RANGE.1)
            .logarithmic(true)
            .text(format!("life (seconds, gone by then; {})", defaults.life)),
    );
    ui.add(egui::Slider::new(&mut hold, 0.0..=1.0).text(format!(
        "hold (share of the life at full, then fading straight down; {:.2})",
        defaults.hold / defaults.life.max(1e-6)
    )));
    look.life = life;
    look.hold = life * hold;
    let mut glow = look.glow / 100.0;
    ui.add(
        egui::Slider::new(&mut glow, GLOW_RANGE.0..=GLOW_RANGE.1).text(format!(
            "glow (metres from its middle to its rim; 0 none; {})",
            defaults.glow / 100.0
        )),
    );
    look.glow = glow * 100.0;
    let mut surface = look.surface.min(SURFACE_RANGE.1);
    ui.add(
        egui::Slider::new(&mut surface, SURFACE_RANGE.0..=SURFACE_RANGE.1)
            .logarithmic(true)
            .text("surface (the most of the strength the ground and armour take; top = all)"),
    );
    look.surface = if surface >= SURFACE_RANGE.1 {
        f32::INFINITY
    } else {
        surface
    };
}

/// **The dial's panel** (see [`Dial`]).
#[allow(clippy::cast_possible_truncation)]
pub fn dial(context: &egui::Context, dial: &mut Dial) {
    context.style_mut(|style| style.animation_time = 0.0);
    let screen = context.screen_rect();
    egui::Window::new("Impact flash dial")
        .default_pos(egui::pos2(screen.left() + 24.0, screen.top() + 24.0))
        .default_width(460.0)
        .resizable(false)
        .show(context, |ui| {
            egui::ScrollArea::vertical()
                .max_height((screen.height() - 120.0).max(200.0))
                .show(ui, |ui| panel(ui, dial));
        });
    if let Some(line) = dial.settled_line(context.input(|i| i.pointer.any_down())) {
        println!("impact flash dial: {line}");
    }
}

/// The dial's panel's contents.
fn panel(ui: &mut egui::Ui, dial: &mut Dial) {
    ui.label(
        "A flash of light where a weapon strikes. Pick the weapons to tune, turn them while you          fire; a new hit takes the new look. The grave key hides this panel and gives the mouse back.",
    );
    ui.separator();
    ui.horizontal_wrapped(|ui| {
        for class in WEAPONS {
            ui.selectable_value(&mut dial.class, class, class.word());
        }
    });
    let class = dial.class;
    ui.label(egui::RichText::new(format!("Tuning {}", class.what())).strong());
    let default = Table::classes()
        .get(class)
        .map_or(DEFAULT, |entry| entry.look);
    match &mut dial.table.entries[class.index()] {
        Some(entry) => {
            if (entry.share - 1.0).abs() > 1e-6 {
                ui.label(format!(
                    "Under this flown look its colour takes {:.1} of the strength.",
                    entry.share
                ));
            }
            ui.push_id(class.word(), |ui| sliders(ui, &mut entry.look, default));
        }
        None => {
            ui.label("No flash for these under this look.");
            if ui.button("Give them the build's flash").clicked() {
                dial.table.entries[class.index()] = Table::classes().get(class);
            }
        }
    }
    ui.label(
        "The light's fall with distance is every light's: full at the flash, none at the reach.          A lit surface stops at its own colour, so past 'surface' the strength goes to the glow.",
    );
    ui.separator();
    let line = dial.table.tune_line();
    ui.label(egui::RichText::new(&line).monospace().strong());
    ui.horizontal(|ui| {
        if ui.button("Copy the line").clicked() {
            ui.ctx().copy_text(line.clone());
        }
        if ui.button("Back to the launch's").clicked() {
            dial.table = dial.launched;
        }
        if ui.button("The build's default").clicked() {
            dial.table = Table::classes();
        }
        if ui.button("Clamped, no glow (these)").clicked()
            && let Some(entry) = &mut dial.table.entries[class.index()]
        {
            entry.look.glow = 0.0;
            entry.look.surface = f32::INFINITY;
        }
    });
    if let Some((death, launched)) = &mut dial.death {
        ui.separator();
        ui.label(
            "The destruction flash: a white-hot flash at a Mech the moment it is destroyed. \
             A new destruction takes the new look.",
        );
        ui.label(format!(
            "Its shape: bright at once (no rise), {:.0} ms full, then fading over {:.0} ms, down to a lit surface's full light by the end.",
            death.hold * 1_000.0,
            (death.life - death.hold) * 1_000.0
        ));
        ui.push_id("destruction", |ui| sliders(ui, death, DESTRUCTION));
        let line = death.tune_line_for(DESTRUCTION_TUNE_LEVER);
        ui.label(egui::RichText::new(&line).monospace().strong());
        ui.horizontal(|ui| {
            if ui.button("Copy this line").clicked() {
                ui.ctx().copy_text(line.clone());
            }
            if ui.button("Back to the launch's").clicked() {
                *death = *launched;
            }
            if ui.button("The build's look").clicked() {
                *death = DESTRUCTION;
            }
        });
    }
    if let Some((radiate, launched)) = &mut dial.radiate {
        ui.separator();
        ui.label(
            "The radiating light: a front of white light that leaves the wreck, travels outward \
             over the ground, the walls and the Mechs near it, and fades as it goes. \
             A new destruction takes the new look.",
        );
        ui.push_id("radiate", |ui| radiate_sliders(ui, radiate));
        let line = radiate.tune_line();
        ui.label(egui::RichText::new(&line).monospace().strong());
        ui.horizontal(|ui| {
            if ui.button("Copy this line").clicked() {
                ui.ctx().copy_text(line.clone());
            }
            if ui.button("Back to the launch's").clicked() {
                *radiate = *launched;
            }
            if ui.button("The build's stand-in").clicked() {
                *radiate = RADIATE;
            }
        });
    }
    if let Some((pulse, launched)) = &mut dial.pulse {
        ui.separator();
        ui.label(
            "The pulses: the destruction flash as a few rapid pulses, a reactor's breach, the last \
             the strongest. Each destruction's seed (its place to the metre, the Mech and the \
             moment) picks the count, each pulse's strength and the whole's length in these \
             ranges; a heavier Mech leans to more and stronger. A new destruction takes the new \
             look; 'Again' shows the last destruction's flash once more under it.",
        );
        ui.push_id("pulse", |ui| pulse_sliders(ui, pulse));
        let line = pulse.tune_line();
        ui.label(egui::RichText::new(&line).monospace().strong());
        ui.horizontal(|ui| {
            if ui.button("Copy this line").clicked() {
                ui.ctx().copy_text(line.clone());
            }
            if ui.button("Back to the launch's").clicked() {
                *pulse = *launched;
            }
            if ui.button("The build's stand-in").clicked() {
                *pulse = PULSE;
            }
        });
        ui.horizontal(|ui| {
            if ui.button("Next seed").clicked() {
                pulse.seed = pulse.seed.wrapping_add(1).max(1);
                dial.again = true;
            }
            if ui.button("Each destruction's own seed").clicked() {
                pulse.seed = 0;
            }
            if ui.button("Again").clicked() {
                dial.again = true;
            }
        });
    }
    ui.label("The lines are also written to the flight's log each time you let go of a slider.");
}

/// **The pulses' sliders**: the count's, the length's and the strength's
/// ranges, the weight's lean, the rate cap and its dip, a forced seed and
/// forced tons, each with the stand-in's value named.
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_precision_loss
)]
fn pulse_sliders(ui: &mut egui::Ui, look: &mut Pulse) {
    let count = |ui: &mut egui::Ui, value: &mut usize, text: String| {
        let mut n = *value as f32;
        ui.add(
            egui::Slider::new(&mut n, 1.0..=MOST_PULSES as f32)
                .step_by(1.0)
                .text(text),
        );
        *value = (n.round() as usize).clamp(1, MOST_PULSES);
    };
    count(
        ui,
        &mut look.fewest,
        format!("fewest pulses ({})", PULSE.fewest),
    );
    count(ui, &mut look.most, format!("most pulses ({})", PULSE.most));
    ui.add(
        egui::Slider::new(&mut look.shortest, 0.05..=2.0)
            .text(format!("shortest whole (seconds; {})", PULSE.shortest)),
    );
    ui.add(
        egui::Slider::new(&mut look.longest, 0.05..=2.0)
            .text(format!("longest whole (seconds; {})", PULSE.longest)),
    );
    ui.add(
        egui::Slider::new(&mut look.weakest, 0.0..=1.5).text(format!(
            "weakest pulse (share of the flash's strength; {})",
            PULSE.weakest
        )),
    );
    ui.add(
        egui::Slider::new(&mut look.strongest, 0.0..=1.5).text(format!(
            "strongest pulse (share of the flash's strength; {})",
            PULSE.strongest
        )),
    );
    ui.add(
        egui::Slider::new(&mut look.weight, 0.0..=1.0)
            .text(format!("weight's lean (0 none, 1 all; {})", PULSE.weight)),
    );
    ui.add(egui::Slider::new(&mut look.rate, 0.0..=10.0).text(format!(
        "rate cap (full-depth pulses a second, 0 none; {})",
        PULSE.rate
    )));
    ui.add(egui::Slider::new(&mut look.dip, 0.0..=16.0).text(format!(
        "dip over the cap (the middle's light left, times a lit surface's full; {})",
        PULSE.dip
    )));
    let mut tons = look.tons as f32;
    ui.add(
        egui::Slider::new(&mut tons, 0.0..=100.0)
            .step_by(5.0)
            .text("tons (0: the Mech's own)"),
    );
    look.tons = tons.round() as i32;
    ui.horizontal(|ui| {
        ui.add(egui::DragValue::new(&mut look.seed).speed(1.0));
        ui.label("seed (0: each destruction's own)");
    });
    look.most = look.most.max(look.fewest);
    look.longest = look.longest.max(look.shortest);
    look.strongest = look.strongest.max(look.weakest);
}

/// **The radiating light's sliders**: speed, final radius, band, strength,
/// life and the lights on the front, each with the stand-in's value named.
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_precision_loss
)]
fn radiate_sliders(ui: &mut egui::Ui, look: &mut Radiate) {
    let metres = |ui: &mut egui::Ui, value: &mut f32, range: (f32, f32), text: String| {
        let mut m = *value / 100.0;
        ui.add(
            egui::Slider::new(&mut m, range.0..=range.1)
                .logarithmic(true)
                .text(text),
        );
        *value = m * 100.0;
    };
    metres(
        ui,
        &mut look.speed,
        (5.0, 1_000.0),
        format!("speed (metres a second; {})", RADIATE.speed / 100.0),
    );
    metres(
        ui,
        &mut look.radius,
        (5.0, 300.0),
        format!("final radius (metres; {})", RADIATE.radius / 100.0),
    );
    metres(
        ui,
        &mut look.band,
        (1.0, 80.0),
        format!(
            "band (metres, the least reach of each light; {})",
            RADIATE.band / 100.0
        ),
    );
    let mut strength = look.peak / BRIGHT.peak;
    ui.add(
        egui::Slider::new(&mut strength, STRENGTH_RANGE.0..=STRENGTH_RANGE.1)
            .logarithmic(true)
            .smallest_positive(0.25)
            .text(format!(
                "strength (times 'bright'; the flash 32; {})",
                RADIATE.peak / BRIGHT.peak
            )),
    );
    look.peak = strength * BRIGHT.peak;
    ui.add(
        egui::Slider::new(&mut look.life, 0.05..=3.0)
            .logarithmic(true)
            .text(format!("life (seconds, gone by then; {})", RADIATE.life)),
    );
    let mut lights = look.lights as f32;
    ui.add(
        egui::Slider::new(&mut lights, 1.0..=RADIATE_MOST_LIGHTS as f32)
            .step_by(1.0)
            .text(format!(
                "lights on the front (1: one light whose reach grows; {})",
                RADIATE.lights
            )),
    );
    look.lights = (lights.round() as usize).clamp(1, RADIATE_MOST_LIGHTS);
}
