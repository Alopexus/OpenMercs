//! **sol1's night sky through the roof's opening, under Enhanced** (wave 5,
//! E8; the owner on stage 10's Q6: "the day sky through the hole in the
//! ceiling seems off to me, are we sure that it wasn't a night sky in the
//! original? I suspect it might have been. Even if it wasn't I think a night
//! sky would be better for this scene so we might change it anyway").
//!
//! **What the two originals draw there** (E8's read,
//! `docs/reverse-engineering/backdrop.md`, *sol1's sky*): they differ.
//! - **The 16-bit build draws a day sky.** Its frame is filled in
//!   `SKYGND.PAR`'s `sky` for `sol1`, `64,64,255` (`0x10004DBA`, from
//!   `0x100473C5`), and the dome (`tl1skydm`) draws over it what sol1's
//!   registry binds: the cloud sheet `MCC1CLOU` (`0x18C`, scrolling) and the
//!   sun `MCC1SUN` (`0x17D`); the ring and the moon are unbound. Its key
//!   light is `255,255,200`. This client's Classic, and Enhanced's arenas
//!   since S9 ("Original dome."), draw that.
//! - **The 8-bit build draws black.** It has no dome; its sky is one fill
//!   above the horizon line (`0x1003E1F0`, called from `0x100140EB`,
//!   `0x10024602` and `0x100381EF`) in palette entry `[0x1006EA34]`, which is
//!   `0x60` from load (no archive carries the `SKYM` chunk that would set
//!   it; `0x10064478` is its only writer). sol1's palette group (`S10NPAL1`)
//!   names `SOL10NDA` in all twelve day, dusk and night slots, and that
//!   palette's entries 96 to 111 are all black. So the 8-bit build's sol1 sky
//!   is black at every hour: the owner's memory, as twice before, is the
//!   8-bit build's.
//!
//! **What this draws** (a departure, Enhanced only, the owner's "a night sky
//! would be better for this scene"): on the arenas of [`NIGHT_ARENAS`]
//! (sol1), the original's dome is replaced by a night sky, drawn by the
//! device where the frame is left clear: the night fill sol3, the night
//! arena, authors ([`NIGHT_FILL`], `0,0,15`), and S10's starfield over it
//! (the space missions' stars, which hold still and do not shimmer). The
//! dome's cloud sheet and sun are not drawn. The scene's lights are left as
//! they are.
//!
//! **E8b, the owner's answers to E8's questions** ("1. 8-bit build's black
//! sky. ... 5. Yes, dim those too"):
//! - **Classic draws sol1's sky as the 8-bit build does** (a correction, his
//!   words): black above the horizon, no dome, no stars ([`black_of`]). No
//!   device draws it: the dome's faces are set aside and the frame's fill
//!   ([`SkyLight::clear`]) is black. The arena's light stays: the 8-bit
//!   build lights sol1 as a day map (its `globalintensity` 40, the 8-bit
//!   `SKYGND.PAR`'s `day` value, through the per-face shade `0x10021F60`, and
//!   the day palette `SOL10NDA` in every slot of the day clock), so only the
//!   law differs from the 16-bit build's, as on every map (D7 chose the
//!   16-bit build's authored light for both presets).
//! - **What reads the sky reads the night** ([`SkyLight`]), under Enhanced's
//!   night and Classic's black alike: the frame's fill (what a pane shows),
//!   the Mechs' windscreens (the night's fill in place of the cloud sheet
//!   flattened onto the day's blue), and the remade cockpit, whose daylight
//!   goes by the night sky alone (not sol1's red fog) and which takes the
//!   night arena's authored light ([`NIGHT_LIGHT_SCENE`]) in place of the
//!   day's. The mission's point lights, the beacons' among them, reach it as
//!   before. [`LIGHT_LEVER`]`=day` leaves all of it on the day (E8's).
//!
//! [`LEVER`]`=day` draws the 16-bit build's day dome on sol1 in either preset
//! (the control); [`STARS_LEVER`] scales the stars. Drawing only: nothing
//! here reaches the simulation, a save or a recording.

use mercs_render::device::{SkyAssets, SkyFrame, SpaceStars};
use mercs_render::math::Mat4;
use mercs_render::scene_light::SceneLight;
use mercs_render::submit::Stage;
use mercs_render::texture::Texture;

/// `MERCS_ARENA_SKY=night|day`: sol1's sky, night under Enhanced and the
/// 8-bit build's black under Classic (E8b) by default; `day` (or
/// `original`, `dome`) the 16-bit build's day dome as S9 kept it, in either
/// preset.
pub const LEVER: &str = "MERCS_ARENA_SKY";

/// `MERCS_ARENA_SKY_STARS=<density>|off`: the night sky's stars against
/// S10's recommendation (1), up to 4; `off` the night fill alone.
pub const STARS_LEVER: &str = "MERCS_ARENA_SKY_STARS";

/// The arenas whose sky is night under Enhanced: sol1 alone, the owner's
/// "this scene". sol3 is a night arena already (its fill is `0,0,15`); the
/// other arenas keep their dome.
pub const NIGHT_ARENAS: [&str; 1] = ["sol1"];

/// The night fill: what `SKYGND.PAR` authors for sol3, the night arena (and
/// for bet2's and bet4's night skies, `0,0,15`).
pub const NIGHT_FILL: [u8; 3] = [0, 0, 15];

/// `MERCS_ARENA_SKY_LIGHT=night|day` (wave 5, E8b; the owner on E8's Q5:
/// "Yes, dim those too"): under a night arena's sky, `night` (the default)
/// has what reads the sky read the night's (the Mechs' windscreens, the
/// cockpit's daylight, the frame's fill and a pane's sky); `day` (or
/// `authored`, `e8`) leaves them on the mission's authored day sky, as E8
/// left them.
pub const LIGHT_LEVER: &str = "MERCS_ARENA_SKY_LIGHT";

/// **Classic's sky over the night arenas, the 8-bit build's** (E8b; the
/// owner on E8's Q1: "8-bit build's black sky"): its one fill above the
/// horizon in palette entry 96, which `SOL10NDA`, sol1's palette in all
/// twelve of the day clock's slots, leaves `0,0,0`.
pub const BLACK_FILL: [u8; 3] = [0, 0, 0];

/// **The arena whose authored light the cockpit takes under the night**
/// (E8b): sol3, the night arena, whose `SKYGND.PAR` record authors the
/// night fill [`NIGHT_FILL`] and the light under it (`amb=0,0,0`,
/// `wa=55,55,0` from above, `wb=10,10,10`), against sol1's day (`30,30,35`,
/// `255,255,200`, `155,155,155`).
pub const NIGHT_LIGHT_SCENE: &str = "sol3scn1";

/// **A night arena's sky**: its fill and its stars (`None` with the stars
/// off); whether it is the 8-bit build's black, which no device draws (the
/// dome set aside over the frame's black fill, under Classic); and whether
/// what reads the sky reads it ([`LIGHT_LEVER`]).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Night {
    pub fill: [u8; 3],
    pub stars: Option<SpaceStars>,
    pub black: bool,
    pub light: bool,
}

/// Whether `scene` is one of [`NIGHT_ARENAS`], ignoring ASCII case.
#[must_use]
pub fn is_night_arena(scene: &str) -> bool {
    let scene = scene.trim();
    NIGHT_ARENAS.iter().any(|prefix| {
        scene
            .get(..prefix.len())
            .is_some_and(|p| p.eq_ignore_ascii_case(prefix))
    })
}

/// Whether a [`LEVER`] word keeps the original's day dome.
#[must_use]
pub fn lever_day(word: Option<&str>) -> bool {
    word.is_some_and(|w| {
        matches!(
            w.trim().to_ascii_lowercase().as_str(),
            "day" | "original" | "dome" | "off"
        )
    })
}

/// **The night sky `scene` draws under Enhanced** for the levers' words:
/// `None` off the night arenas or with the day dome asked for.
#[must_use]
pub fn night_of(scene: &str, sky: Option<&str>, stars: Option<&str>) -> Option<Night> {
    if !is_night_arena(scene) || lever_day(sky) {
        return None;
    }
    let density = super::space::amount_of(stars, super::space::RECOMMENDED.density, 4.0);
    Some(Night {
        fill: NIGHT_FILL,
        stars: (density > 0.0).then_some(SpaceStars {
            density,
            ..super::space::RECOMMENDED
        }),
        black: false,
        light: true,
    })
}

/// **Classic's sky over `scene`, the 8-bit build's black** (E8b): on the
/// night arenas under Classic's look, unless [`LEVER`] asks for the 16-bit
/// build's day dome; `None` otherwise.
#[must_use]
pub fn black_of(scene: &str, classic: bool, sky: Option<&str>) -> Option<Night> {
    (classic && is_night_arena(scene) && !lever_day(sky)).then_some(Night {
        fill: BLACK_FILL,
        stars: None,
        black: true,
        light: true,
    })
}

/// Whether a [`LIGHT_LEVER`] word leaves what reads the sky on the day.
#[must_use]
pub fn light_day(word: Option<&str>) -> bool {
    word.is_some_and(|w| {
        matches!(
            w.trim().to_ascii_lowercase().as_str(),
            "day" | "authored" | "e8" | "off"
        )
    })
}

/// [`night_of`] from the process's levers.
#[must_use]
pub fn night_for(scene: &str) -> Option<Night> {
    let var = |name: &str| std::env::var(name).ok();
    night_of(scene, var(LEVER).as_deref(), var(STARS_LEVER).as_deref()).map(|night| Night {
        light: !light_day(var(LIGHT_LEVER).as_deref()),
        ..night
    })
}

/// [`black_of`] from the process's levers.
#[must_use]
pub fn black_for(scene: &str, classic: bool) -> Option<Night> {
    let var = |name: &str| std::env::var(name).ok();
    black_of(scene, classic, var(LEVER).as_deref()).map(|night| Night {
        light: !light_day(var(LIGHT_LEVER).as_deref()),
        ..night
    })
}

/// The load log's line for Classic's black sky.
#[must_use]
pub fn describe_black(scene: &str) -> String {
    format!(
        "sky: black on {scene}, a Solaris arena (Classic, E8b; the owner's answer to E8's Q1, \
         \"8-bit build's black sky\"): as the 8-bit build draws it, one fill above the horizon \
         in its palette's entry 96 (black in SOL10NDA), no dome, no clouds, sun or stars; the \
         arena's light as before (the 8-bit build lights sol1 as a day map); {LEVER}=day draws \
         the 16-bit build's day dome"
    )
}

/// **What reads a night arena's sky** (E8b; the owner on E8's Q5: "Yes, dim
/// those too"): the frame's fill, the sky the Mechs' windscreens reflect
/// and the cockpit's daylight goes by, and the light the cockpit takes in
/// place of the arena's day.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SkyLight {
    /// What the frame is filled with before anything is drawn: the night's
    /// fill under a night sky (what a pane and any gap show), else the
    /// mission's authored `background`.
    pub clear: [u8; 4],
    /// The sky the windscreens reflect and the remade Mechs and cockpit read:
    /// the night's fill, else the authored `background`.
    pub reflected: [u8; 4],
    /// The light the remade cockpit is lit by in place of the mission's
    /// authored one, under the night: [`NIGHT_LIGHT_SCENE`]'s.
    pub cockpit: Option<SceneLight>,
}

impl SkyLight {
    /// **The light for `night`'s sky** over a mission whose authored
    /// background is `authored`; `night_light` the night arena's authored
    /// light. With no night, everything reads the authored sky, as before;
    /// with the night's light on the day ([`LIGHT_LEVER`]), only the 8-bit
    /// build's black keeps its black fill (it is the sky itself).
    #[must_use]
    pub fn of(night: Option<&Night>, authored: [u8; 4], night_light: SceneLight) -> Self {
        match night {
            Some(night) if night.light => {
                let [r, g, b] = night.fill;
                Self {
                    clear: [r, g, b, 255],
                    reflected: [r, g, b, 255],
                    cockpit: Some(night_light),
                }
            }
            Some(night) if night.black => {
                let [r, g, b] = night.fill;
                Self {
                    clear: [r, g, b, 255],
                    reflected: authored,
                    cockpit: None,
                }
            }
            _ => Self {
                clear: authored,
                reflected: authored,
                cockpit: None,
            },
        }
    }

    /// [`SkyLight::of`] for the flight's sky, the night light read from the
    /// mission parameters beside the archive; said in the log.
    #[must_use]
    pub fn for_flight(
        sky: Option<&super::RemadeSky>,
        authored: [u8; 4],
        parameters: &mercs_app::environment::Parameters,
    ) -> Self {
        let night = sky.and_then(super::RemadeSky::night_sky);
        let light = Self::of(
            night,
            authored,
            mercs_app::environment::lighting_for(parameters, NIGHT_LIGHT_SCENE),
        );
        if let Some(night) = night {
            println!("{}", light.describe(night));
        }
        light
    }

    /// The load log's line.
    #[must_use]
    pub fn describe(&self, night: &Night) -> String {
        if self.cockpit.is_none() {
            return format!(
                "sky light: the windscreens and the cockpit's daylight read the mission's \
                 authored day sky {:?} ({LIGHT_LEVER}=day), the frame filled {:?}",
                self.reflected, self.clear
            );
        }
        format!(
            "sky light (E8b): under the night sky {:?} the windscreens reflect it and the frame \
             is filled with it; the remade cockpit's daylight goes by it alone (not the fog) and \
             takes {NIGHT_LIGHT_SCENE}'s authored light in place of the arena's day; the \
             mission's point lights (the beacons) reach it as before; {LIGHT_LEVER}=day leaves \
             them on the day",
            night.fill
        )
    }

    /// **The image a windscreen reflects**, from the cloud sheet `sheet`:
    /// under the night the night's fill alone (the night has no clouds),
    /// else the sheet flattened onto the authored sky, as before.
    #[must_use]
    pub fn reflected_sheet(&self, sheet: &Texture) -> Texture {
        let [r, g, b, _] = self.reflected;
        if self.cockpit.is_some() {
            Texture {
                width: sheet.width,
                height: sheet.height,
                mode_word: 0,
                texels: vec![[r, g, b, 255]; sheet.texels.len()],
            }
        } else {
            sheet.flattened_over([r, g, b])
        }
    }
}

/// The load log's line for a night arena.
#[must_use]
pub fn describe(scene: &str, night: &Night) -> String {
    format!(
        "sky: night on {scene}, a Solaris arena (Enhanced, E8; the owner's Q6 of stage 10): the \
         dome's cloud sheet and sun set aside, the fill {:?} (sol3's night), {} ({LEVER}=day \
         draws the original's day dome; the arena's light is the mission's own, unchanged)",
        night.fill,
        night.stars.map_or("no stars".to_owned(), |s| format!(
            "S10's starfield at density {:.2} ({STARS_LEVER})",
            s.density
        ))
    )
}

/// **Draw one view's stars over the night fill**: S10's starfield, where the
/// frame is still clear; whether the device drew them.
pub fn stars_drawn(stage: &mut Stage<'_>, about_eye: Mat4, stars: SpaceStars) -> bool {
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
    stage.device.draw_sky(&frame)
}

/// Say once a flight that the dome was set aside for the 8-bit build's
/// black.
pub fn said_black() {
    static SAID: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    if !SAID.swap(true, std::sync::atomic::Ordering::Relaxed) {
        println!("sky: black arena: the dome set aside over the frame's black fill");
    }
}

/// Say once a flight that the device drew the night sky.
pub fn said_drawn() {
    static SAID: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    if !SAID.swap(true, std::sync::atomic::Ordering::Relaxed) {
        println!("sky: night arena: the device draws the night fill and its stars");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// **sol1 alone is a night arena**, by its scene's prefix; the other
    /// arenas and the planets keep their sky.
    #[test]
    fn sol1_alone_is_a_night_arena() {
        assert!(is_night_arena("sol1scn1"));
        assert!(is_night_arena("SOL1SCN1"));
        for scene in ["sol2scn1", "sol3scn1", "sol4scn1", "sig2scn1", "", "so"] {
            assert!(!is_night_arena(scene), "{scene}");
        }
    }

    /// **The levers**: night with S10's stars by default; `day` the dome;
    /// `off` stars the fill alone; a number scales the stars.
    #[test]
    fn the_levers_choose_the_night_sky() {
        let night = night_of("sol1scn1", None, None).expect("night by default");
        assert_eq!(night.fill, NIGHT_FILL);
        assert_eq!(night.stars, Some(super::super::space::RECOMMENDED));
        assert_eq!(night_of("sol1scn1", Some("day"), None), None);
        assert_eq!(night_of("sol1scn1", Some(" Original "), None), None);
        assert_eq!(night_of("sol4scn1", None, None), None);
        assert_eq!(
            night_of("sol1scn1", Some("night"), Some("off"))
                .unwrap()
                .stars,
            None
        );
        assert_eq!(
            night_of("sol1scn1", None, Some("2"))
                .and_then(|n| n.stars)
                .map(|s| s.density),
            Some(2.0)
        );
    }

    /// **Classic's black** (E8b): sol1 alone under Classic's look, unless
    /// the day dome is asked for; never under Enhanced's.
    #[test]
    fn classic_takes_the_8_bit_builds_black_over_sol1() {
        let black = black_of("sol1scn1", true, None).expect("black under Classic");
        assert_eq!(
            (black.fill, black.stars, black.black),
            (BLACK_FILL, None, true)
        );
        assert_eq!(black_of("sol1scn1", false, None), None);
        assert_eq!(black_of("sol1scn1", true, Some("day")), None);
        assert_eq!(black_of("sol4scn1", true, None), None);
        assert!(!night_of("sol1scn1", None, None).unwrap().black);
    }

    /// **What reads the night** (E8b): the fill, the windscreens' sky and the
    /// cockpit's light are the night's; with the light on the day, all the
    /// authored day but Classic's black fill; with no night, as before.
    #[test]
    fn the_night_is_what_its_light_reads() {
        let authored = [64, 64, 255, 255];
        let sol3 = SceneLight {
            ambient: [0.0; 3],
            ..SceneLight::default()
        };
        let night = night_of("sol1scn1", None, None).unwrap();
        let lit = SkyLight::of(Some(&night), authored, sol3);
        assert_eq!(lit.clear, [0, 0, 15, 255]);
        assert_eq!(lit.reflected, [0, 0, 15, 255]);
        assert_eq!(lit.cockpit, Some(sol3));
        let day = Night {
            light: false,
            ..night
        };
        assert_eq!(
            SkyLight::of(Some(&day), authored, sol3),
            SkyLight::of(None, authored, sol3)
        );
        assert_eq!(
            SkyLight::of(None, authored, sol3),
            SkyLight {
                clear: authored,
                reflected: authored,
                cockpit: None,
            }
        );
        let black = black_of("sol1scn1", true, None).unwrap();
        assert_eq!(
            SkyLight::of(Some(&black), authored, sol3).reflected,
            [0, 0, 0, 255]
        );
        let black_day = SkyLight::of(
            Some(&Night {
                light: false,
                ..black
            }),
            authored,
            sol3,
        );
        assert_eq!(
            (black_day.clear, black_day.reflected),
            ([0, 0, 0, 255], authored)
        );
        assert_eq!(black_day.cockpit, None);
        for word in ["day", " Authored ", "e8"] {
            assert!(light_day(Some(word)), "{word}");
        }
        assert!(!light_day(None) && !light_day(Some("night")));
    }

    /// **The windscreens' image under the night is the night's fill**, at
    /// the sheet's size; by day, the sheet flattened onto the sky as before.
    #[test]
    fn a_windscreen_reflects_the_night_fill() {
        let sheet = Texture {
            width: 2,
            height: 1,
            mode_word: 5,
            texels: vec![[200, 200, 200, 255], [10, 20, 30, 0]],
        };
        let night = night_of("sol1scn1", None, None).unwrap();
        let lit = SkyLight::of(Some(&night), [64, 64, 255, 255], SceneLight::default());
        let image = lit.reflected_sheet(&sheet);
        assert_eq!((image.width, image.height, image.mode_word), (2, 1, 0));
        assert_eq!(image.texels, vec![[0, 0, 15, 255]; 2]);
        let day = SkyLight::of(None, [64, 64, 255, 255], SceneLight::default());
        assert_eq!(
            day.reflected_sheet(&sheet).texels,
            sheet.flattened_over([64, 64, 255]).texels
        );
    }
}
