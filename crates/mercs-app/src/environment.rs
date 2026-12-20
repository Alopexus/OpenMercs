//! The per-mission sky and ground parameters, found where the original finds
//! them: beside the archive, not inside it.
//!
//! `mercs_formats::skygnd` parses the bytes. This is the join that locates
//! them, and it is a separate concern because it is the only place in the
//! project where an asset comes from the **install directory** rather than from
//! `MW2.PRJ`. Everything else this project reads is a resource in the archive;
//! `SKYGND.PAR` is a plain-text file the original opens by name from the
//! install root.
//!
//! **The archive's own path is what locates it**, because that is the only
//! thing a caller already has that points into the install. The original opens
//! it relative to its working directory and this project is not run from one,
//! so the sibling rule is this project's convention rather than a recovered
//! behaviour — and it is the convention that cannot be wrong for a stock
//! install, where the two files are in the same directory.

use std::path::{Path, PathBuf};

use mercs_formats::skygnd::MISSION_KEY_LEN;
pub use mercs_formats::skygnd::{MissionParameters, Parameters, Sky};
use mercs_render::texture::Texture;

use crate::world::MissionWorld;

/// The file's name in the install root, in the case the original ships it.
///
/// Looked up case-insensitively below, because a file copied off the disc onto
/// a case-sensitive filesystem may carry any case and the original's own opener
/// runs on a filesystem that does not distinguish them.
pub const FILE_NAME: &str = "SKYGND.PAR";

/// Where the parameters sit relative to an archive path, or `None` if the
/// archive path has no directory to look in.
#[must_use]
pub fn path_beside(archive: &Path) -> Option<PathBuf> {
    let directory = archive.parent()?;
    // The shipped case first, so the common path is one `stat`.
    let shipped = directory.join(FILE_NAME);
    if shipped.is_file() {
        return Some(shipped);
    }
    let entries = std::fs::read_dir(directory).ok()?;
    entries
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .find(|path| {
            path.file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.eq_ignore_ascii_case(FILE_NAME))
        })
}

/// Read and parse the parameters beside an archive.
///
/// **An absent file is an empty set, not an error.** The original installs
/// compiled fallbacks when it cannot find a record, and those fallbacks do not
/// author a background colour — the three globals stay at their `.bss` zero. So
/// a missing file is a case the original has and handles, and a caller that
/// refuses to run without one would be stricter than the thing it reproduces.
#[must_use]
pub fn read_beside(archive: &Path) -> Parameters {
    let Some(path) = path_beside(archive) else {
        return Parameters::default();
    };
    match std::fs::read(&path) {
        Ok(bytes) => mercs_formats::skygnd::parse(&bytes),
        Err(_) => Parameters::default(),
    }
}

/// The 16-bit authored lights, explicitly selected for both presentation presets.
/// Missing records start from the binary's compiled table, never the last mission.
#[must_use]
pub fn lighting_for(parameters: &Parameters, scene: &str) -> mercs_render::scene_light::SceneLight {
    use mercs_render::{
        math::Vec3,
        scene_light::{FixedLight, SceneLight},
    };
    let Some((ambient, lights)) = parameters
        .for_scene(scene)
        .and_then(MissionParameters::scene_lights)
    else {
        return SceneLight::default();
    };
    SceneLight {
        ambient,
        lights: lights.map(|l| {
            let vector = Vec3::new(l.vector[0], l.vector[1], -l.vector[2]);
            FixedLight {
                colour: l.colour,
                vector: if l.point { vector } else { vector.normalised() },
                point: l.point,
            }
        }),
    }
}

/// What the frame is filled with before anything is drawn.
///
/// **The engine fills the whole viewport with a flat colour at the top of every
/// frame** — `0x10004DBA` from `0x100473C5`, four screen-space vertices, no
/// texture — and the backdrop is composited over it. That is what belongs
/// behind the gaps in the cloud sheet and under the panorama ring's own fade,
/// and it is why this module exists.
///
/// **Black where nothing is authored, and that is the original's answer too.**
/// The colour globals live in `.bss` and the compiled fallback branch at
/// `0x10053E67` does not write them, so a mission with no record — or a record
/// with no `sky` key, which 14 of the 94 shipped records are — really is drawn
/// against black. Substituting a pleasant blue there would be inventing a
/// value the original does not have.
#[must_use]
pub fn background_for(parameters: &Parameters, scene: &str) -> [u8; 4] {
    let rgb = parameters
        .for_scene(scene)
        .and_then(|record| record.sky)
        .map_or([0, 0, 0], Sky::rgb);
    [rgb[0], rgb[1], rgb[2], 255]
}

/// **MAS4CAM1 at night, by default in both presets** (ADR 0292; the owner,
/// 20 December: "Night in both presets", mcc2's night): the contract's
/// scene, `rog1scn1`, flown under a night record the shipped file holds.
/// `MERCS_MAS4_NIGHT=off` (or `day`) flies it by day under its own record,
/// as before; a record's key (`bet2`) flies another night. Drawing only, so
/// the simulation never reads it. Where the original's dome is drawn
/// (Classic), the night's dome is lent too ([`lend_night_dome`]): the
/// record's light, fog and fill alone left rog1's day images, a bright
/// cloud sheet, a sun and a sunlit ring of mountains, over black ground.
///
/// **Why a night is asked for.** Both builds' planet record for the scene
/// (`rog1plt1`'s `INIT`, `+0x10`) authors start phase 3, which both builds'
/// day clock turns into a 19:00 start (16-bit `0x10071264` stores it,
/// `0x1001F546` takes the fourth of the 5, 7, 17 and 19 hour thresholds as the
/// start; 8-bit `0x100642D4` and `0x10015F3D`), the night stage whose palette
/// slot 8 is `BROW0NNI`, black at the sky's entries. The 8-bit build's own
/// `SKYGND.PAR` (dated 1996) gives `rog1` the numbers of its `night` template;
/// the 16-bit build's gives it the daylight record twenty other keys share.
///
/// **Which night.** `mcc2`'s light, fog and sky by default: the one scene
/// with a night record in the 16-bit file that shares rog1's palette group
/// (`br0npal1`), its start phase 3 and its 8-bit `night` numbers. Its fog is
/// near-black and complete at 128,000, half rog1's own. Any other shipped
/// record whose light reads as night can be named instead (`bet2`, whose
/// light bet4 and tra3 share, is the one alternative shown). The scene's
/// ground keys stay its own.
pub const MAS4_NIGHT_LEVER: &str = "MERCS_MAS4_NIGHT";

/// The scene's mission key.
pub const MAS4_KEY: &str = "rog1";

/// The record the lever's `on` takes.
pub const MAS4_NIGHT_RECORD: &str = "mcc2";

/// What a night record lends besides its sky and its sky's drift: its
/// ambient, its two fixed lights and its fog.
pub const NIGHT_KEYS: [&str; 5] = ["amb", "wa", "wb", "fog", "density"];

/// **The twilight sky state's key** (ADR 0307), `twilight=<stars>,<glow>`:
/// a record that carries it asks Enhanced's modern sky for its third state,
/// stars fading toward a glowing horizon, between the night rule's sky
/// ([`reads_night`]: stars, a moon, lit windows) and the day's (a sun, and
/// a warm horizon when it is low). `stars` scales the star field the sun's
/// depth lets show, `glow` the horizon's glow on the sun's side; each 0 to
/// 4. No shipped record carries it: a borrowed look lends it with its light
/// (sig1's `predawn-stars` and the rest, under `MERCS_SIG1_TWILIGHT`), and
/// a record whose light reads as night keeps the night's sky. Drawing only:
/// the client reads it ([`twilight_sky_for`]), the simulation never does.
pub const TWILIGHT_KEY: &str = "twilight";

/// The most either of [`TWILIGHT_KEY`]'s numbers may be.
pub const TWILIGHT_MOST: f32 = 4.0;

/// What a record's [`TWILIGHT_KEY`] asks of Enhanced's sky: how strong its
/// stars and its horizon's glow are, each a multiple of the state's own
/// (ADR 0307).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TwilightSky {
    pub stars: f32,
    pub glow: f32,
}

/// The twilight state `record` asks for: its [`TWILIGHT_KEY`]'s two
/// numbers; `None` without the key, for a value that is not two numbers
/// from 0 to [`TWILIGHT_MOST`], and for a record whose light reads as night,
/// whose sky the night rule draws.
#[must_use]
pub fn twilight_sky(record: &MissionParameters) -> Option<TwilightSky> {
    if reads_night(record) {
        return None;
    }
    let value = record.other.get(TWILIGHT_KEY)?;
    let numbers: Vec<f32> = value
        .split(',')
        .map(|n| n.trim().parse::<f32>().ok())
        .collect::<Option<_>>()?;
    match numbers[..] {
        [stars, glow]
            if [stars, glow]
                .iter()
                .all(|n| n.is_finite() && (0.0..=TWILIGHT_MOST).contains(n)) =>
        {
            Some(TwilightSky { stars, glow })
        }
        _ => None,
    }
}

/// [`twilight_sky`] of the record `scene` flies under, after any borrowed
/// look was laid.
#[must_use]
pub fn twilight_sky_for(parameters: &Parameters, scene: &str) -> Option<TwilightSky> {
    parameters.for_scene(scene).and_then(twilight_sky)
}

/// **OUT4CAM1 at night, by default in both presets** (item 86, ADR 0305;
/// the owner, 20 December: out4 becomes a night mission as MAS4 does):
/// the contract's scene, `out4scn1`, flown under out3's night record and,
/// in Classic, out3's dome. `MERCS_OUT4_NIGHT=off` (or `day`) flies it by
/// day under its own record, as before; a record's key (`gra5`) flies
/// another night. Drawing only.
///
/// **Why a night is asked for.** Every original file but the 16-bit
/// `SKYGND.PAR` says night: `out4plt1` authors start phase 3 (19:00) in
/// both archives, the night stage whose palette slot 8 is `GREE0NNI`; the
/// 8-bit build's `SKYGND.PAR` gives `out4` its `night` template's numbers;
/// the briefing says "Night". The 16-bit file gives it the common daylight
/// record (`amb=30,30,35 wa=255,255,200 wb=155,155,155 sky=64,64,255`).
///
/// **Which night, measured** (`night_census_tests`): `out3`'s, the one
/// scene that shares out4's palette group (`gr0npal1`), every key of its
/// 16-bit record a night does not lend (`globalintensity=60
/// shadowtable=7 gclip=15000,500000,500000`, no fog), its moon (`SIG1MOON`
/// on `0x17C`) and, painted at night, its ring of mountains (`OUT3MNT*`,
/// 95 to 100% of out4's own outline, mean RGB 37 to 51 against 131 to
/// 148). It differs in its start (17:00, the 8-bit build's dusk) and in
/// binding no cloud sheet and no sun. The runner-up is `gra5` (19:00, the
/// 8-bit `night` numbers, a ring 94 to 99% out4's outline, but another
/// palette group, `gclip` and no moon).
pub const OUT4_NIGHT_LEVER: &str = "MERCS_OUT4_NIGHT";

/// The scene's mission key.
pub const OUT4_KEY: &str = "out4";

/// The record the lever's `on` takes.
pub const OUT4_NIGHT_RECORD: &str = "out3";

/// **SIG1CAM1 before dawn under stars, by default in Enhanced** (ADR 0306;
/// items 88's and 97's proposals; the owner, 20 December: "Adopt sunrise",
/// and shown its sun in the west and moved to the east, "Back to the west
/// sun"; 21 December, shown the twilight sky state: "Use predawn-stars for
/// sig1's default in Enhanced"). Unset, `on` or `twilight`, `sig1scn1`
/// flies under [`SIG1_TWILIGHTS`]' `predawn-stars`, its sun 4 degrees
/// under the horizon where sig1's own stands, in the west, ahead of the
/// player, in the twilight sky state (ADR 0307); `off` or `day` flies it by
/// day under its own record, as before; `MERCS_SIG1_TWILIGHT=<proposal>`
/// lays another of [`SIG1_TWILIGHTS`] (`sunrise` or `sunrise-west` the
/// sunrise that was the default, `sunrise-east` and `sunrise-east-lit` the
/// east sun he declined). **Enhanced only**:
/// Classic draws it as the original does, whatever the lever, and says so.
/// Drawing only: the light, fog and sky keys of [`NIGHT_KEYS`] and the
/// sky; the ground keys stay sig1's own, and no dome is lent (no shipped
/// scene has a twilight dome).
///
/// **Why a twilight is asked for.** Every original file but the 16-bit
/// `SKYGND.PAR` places SIG1CAM1 at dawn (`docs/formats/sig1-twilight.md`):
/// `sig1plt1` authors start phase 0 (05:00) in both archives, the stage
/// whose palette slot 4 is `BROW0NDU`, the dusk-and-dawn table; the 8-bit
/// build's `SKYGND.PAR` gives `sig1` its `dawn` template's numbers
/// (`globalintensity=70 grounddelta=70 shadowtable=7 gclip=5000,40000,50000`);
/// the briefing says "Time: Pre-Dawn". The 16-bit file has no twilight
/// record at all, so each proposal is this project's, derived as far as
/// the original's files go (each number's source is in [`SIG1_TWILIGHTS`]).
pub const SIG1_TWILIGHT_LEVER: &str = "MERCS_SIG1_TWILIGHT";

/// The scene's mission key.
pub const SIG1_KEY: &str = "sig1";

/// **One proposed twilight**: the word the lever takes, its record written
/// as `SKYGND.PAR` writes one (keyed by the word), and what it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TwilightProposal {
    pub name: &'static str,
    /// Other words the lever takes for it, an earlier name kept so an
    /// older command line still flies the same record.
    pub also: &'static [&'static str],
    pub record: &'static str,
    pub what: &'static str,
}

impl TwilightProposal {
    /// The record, parsed as the shipped file's are.
    #[must_use]
    pub fn parameters(&self) -> Option<MissionParameters> {
        mercs_formats::skygnd::parse(self.record.as_bytes())
            .missions
            .into_iter()
            .next()
    }
}

/// **sig1's proposed twilights** (items 88 and 97; ADR 0306, ADR 0307), the
/// first its default (`predawn-stars` since 21 December; `sunrise` before
/// it). sig1's own 16-bit record, by day: `amb=50,50,20
/// wa=255,255,200,D,-1,-1,0 wb=100,100,50,D,1,1,0 fog=250,200,150
/// density=8000,0,128000 sky=64,64,255 skyAnim=.01,.05`; its sun stands in
/// the west 45 degrees up (a light's vector is the way it travels: `-1`
/// in `x` is a light from `+x`, which the HUD's compass calls west), its
/// fill against it from below the east. The original's numbers used:
///
/// - **the dusk palette's sky**: `BROW0NDU` (sig1's slot 4, both archives)
///   entry 96, the 8-bit build's sky fill above the horizon (ADR 0089 §4),
///   is `20,49,81` (by day, `BROW0NDA`, `0,28,190`); the bright end of the
///   same 32-entry ramp, entry 127, is `162,97,28` at dusk;
/// - **the dusk palette against the day's on sig1's own images**: the
///   16-bit ground image `SIG1GROU`, each texel taken to its nearest entry
///   of the 8-bit `BROW0NDA` (ours) and read through `BROW0NDU`, keeps
///   `0.689, 0.657, 0.609` of its colour; the cloud sheet `SIG1CLOU`
///   `0.600, 0.444, 0.258`;
/// - the fog's density: sig1's own; the key light's azimuth and the fill
///   light's direction sig1's own in `sunrise`, `palette`, `predawn` and
///   the `predawn-*` words but the last, both turned half a circle in
///   `sunrise-east`, `sunrise-east-lit` and `predawn-stars-east`.
///
/// The rest is this project's.
pub const SIG1_TWILIGHTS: [TwilightProposal; 9] = [
    TwilightProposal {
        name: "predawn-stars",
        // The default since 21 December (the owner, shown item 97's
        // twilight sky state: "Use predawn-stars for sig1's default in
        // Enhanced"). `predawn` word for word, asking for the twilight sky
        // state (ADR 0307) at its own strengths: stars overhead fading
        // toward the sun's glow on the west horizon, 4 degrees below.
        also: &[],
        record: "mission=predawn-stars amb=45,50,70 wa=255,140,70,D,-1,0.07,0 wb=40,45,70,D,1,1,0 fog=90,85,110 density=8000,0,128000 sky=10,20,45 skyAnim=.01,.05 twilight=1,1",
        what: "the default (ADR 0306, ADR 0307): `predawn` in the twilight sky state, stars fading toward a glowing west horizon",
    },
    TwilightProposal {
        name: "sunrise",
        // Item 88's `sunrise` as the owner saw it and chose it, word for
        // word, the default from 20 to 21 December: the sun 6 degrees up
        // at sig1's own azimuth (the west, 270 on the compass, where the
        // mission lies), in the dusk ramp's bright end raised to full
        // (162,97,28 to 255,153,44); the haze sig1's own fog times the
        // cloud sheet's ratio; the sky the dusk palette's fill; a cool fill
        // (sig1's own direction) and ambient (ours). `sunrise-west` its
        // name while the east sun was the default.
        also: &["sunrise-west"],
        record: "mission=sunrise amb=40,40,55 wa=255,153,44,D,-1,-0.105,0 wb=60,60,80,D,1,1,0 fog=150,89,39 density=8000,0,128000 sky=20,49,81 skyAnim=.01,.05",
        what: "the default before `predawn-stars` (ADR 0306): the sun just risen at sig1's own azimuth, in the west, 6 degrees up, warm; a warm haze, the dusk palette's sky",
    },
    TwilightProposal {
        name: "sunrise-east",
        // `sunrise` with its sun turned to the east (shown to the owner
        // and declined, ADR 0306): the key light travels west and down, 6
        // degrees, so the sun stands at 90 on the compass, behind the
        // player; the fill turned with it, so it stands against the sun
        // again (from below the west). Every colour `sunrise`'s.
        also: &[],
        record: "mission=sunrise-east amb=40,40,55 wa=255,153,44,D,1,-0.105,0 wb=60,60,80,D,-1,1,0 fog=150,89,39 density=8000,0,128000 sky=20,49,81 skyAnim=.01,.05",
        what: "the sun just risen in the east, behind the player, 6 degrees up; every colour `sunrise`'s",
    },
    TwilightProposal {
        name: "sunrise-east-lit",
        // `sunrise-east` with the ambient and the fill doubled (ours), so
        // the ground in the sun's long shadows and the player's own Mech
        // read; the sun, the haze and the sky as `sunrise-east`.
        also: &[],
        record: "mission=sunrise-east-lit amb=80,80,110 wa=255,153,44,D,1,-0.105,0 wb=120,120,160,D,-1,1,0 fog=150,89,39 density=8000,0,128000 sky=20,49,81 skyAnim=.01,.05",
        what: "the east sun with the shadows lifted: twice its ambient and fill",
    },
    TwilightProposal {
        name: "palette",
        // sig1's own light and fog times the ground's ratio; the sky the
        // dusk palette's fill; the light's direction sig1's own (the 8-bit
        // `dawn` template moves no light).
        also: &[],
        record: "mission=palette amb=34,33,12 wa=176,168,122,D,-1,-1,0 wb=69,66,30,D,1,1,0 fog=172,131,91 density=8000,0,128000 sky=20,49,81 skyAnim=.01,.05",
        what: "held closest to the dusk palette: sig1's own light and fog dimmed by it, its sky fill, the sun where sig1's own stands",
    },
    TwilightProposal {
        name: "predawn",
        // The sun 4 degrees below the horizon at sig1's own azimuth, so
        // only its glow shows (ours); a cool blue ambient, fill, haze and
        // sky (ours), darker than the dusk palette's fill.
        also: &[],
        record: "mission=predawn amb=45,50,70 wa=255,140,70,D,-1,0.07,0 wb=40,45,70,D,1,1,0 fog=90,85,110 density=8000,0,128000 sky=10,20,45 skyAnim=.01,.05",
        what: "cooler, before the sun (the briefing's \"Pre-Dawn\"): the sun below the horizon at sig1's own azimuth, in the west, blue light",
    },
    TwilightProposal {
        name: "predawn-glow",
        // `predawn-stars` with fewer stars and a stronger glow (ours).
        also: &[],
        record: "mission=predawn-glow amb=45,50,70 wa=255,140,70,D,-1,0.07,0 wb=40,45,70,D,1,1,0 fog=90,85,110 density=8000,0,128000 sky=10,20,45 skyAnim=.01,.05 twilight=0.6,1.8",
        what: "`predawn-stars` nearer the sunrise: fewer stars, a stronger glow",
    },
    TwilightProposal {
        name: "predawn-deep",
        // `predawn-stars` with the sun 8 degrees below the west horizon
        // (`0.14` against `0.07`): the state's own rule takes the sky
        // nearer the night's, more stars, a darker zenith, a fainter glow.
        also: &[],
        record: "mission=predawn-deep amb=45,50,70 wa=255,140,70,D,-1,0.14,0 wb=40,45,70,D,1,1,0 fog=90,85,110 density=8000,0,128000 sky=10,20,45 skyAnim=.01,.05 twilight=1,1",
        what: "`predawn-stars` earlier: the sun 8 degrees below the west horizon",
    },
    TwilightProposal {
        name: "predawn-stars-east",
        // `predawn-stars` with its key light and fill turned half a circle,
        // for comparison: the glow in the east, behind the player.
        also: &[],
        record: "mission=predawn-stars-east amb=45,50,70 wa=255,140,70,D,1,0.07,0 wb=40,45,70,D,-1,1,0 fog=90,85,110 density=8000,0,128000 sky=10,20,45 skyAnim=.01,.05 twilight=1,1",
        what: "`predawn-stars` with its glow in the east, behind the player",
    },
];

/// What a scene borrows another scene's record and dome for: a night
/// (ADR 0292, ADR 0305), or a proposed twilight (item 88) read from the
/// row's own table, since no shipped scene has one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BorrowedKind {
    /// A record whose light reads as night ([`reads_night`]).
    Night,
    /// A proposal of the row's table ([`BorrowedLook::proposals`]), whose
    /// light reads as no night's: Enhanced's only, lending no dome.
    Twilight,
}

impl BorrowedKind {
    /// Whether `record` is one this kind may borrow.
    #[must_use]
    pub fn reads(self, record: &MissionParameters) -> bool {
        match self {
            Self::Night => reads_night(record),
            Self::Twilight => record.scene_lights().is_some() && !reads_night(record),
        }
    }

    /// The word the lines say it by, and a lever word that asks for it.
    #[must_use]
    pub fn word(self) -> &'static str {
        match self {
            Self::Night => "night",
            Self::Twilight => "twilight",
        }
    }

    /// Whether Classic takes it too, its dome lent where the original's
    /// is drawn: a night does (ADR 0292, ADR 0305); a twilight is
    /// Enhanced's only, and there is no twilight dome to lend.
    #[must_use]
    pub fn in_classic(self) -> bool {
        match self {
            Self::Night => true,
            Self::Twilight => false,
        }
    }
}

/// **One scene flown under another record**, by default or on its lever's
/// word, and the lever (ADR 0305's table; ADR 0292 is its first row, item
/// 88's sig1 twilight its third).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BorrowedLook {
    /// The scene's mission key (`rog1`).
    pub key: &'static str,
    /// The contract that flies it, for the lines.
    pub contract: &'static str,
    /// The lever: unset the default, `off` or `day` the scene's own record,
    /// another record's key (or proposal's name) that record.
    pub lever: &'static str,
    /// The record lent for `on`, and by default where [`Self::by_default`].
    pub record: &'static str,
    pub kind: BorrowedKind,
    /// The decision the default comes from, for the lines.
    pub decision: &'static str,
    /// Whether the record is lent with the lever unset; a row that is not
    /// flies its scene by day until its lever names a record.
    pub by_default: bool,
    /// The records the lever's words name in place of shipped ones (a
    /// twilight's proposals); empty for a night, which borrows a shipped
    /// scene's record.
    pub proposals: &'static [TwilightProposal],
}

/// MAS4CAM1's night (item 73, ADR 0292).
pub const MAS4_NIGHT: BorrowedLook = BorrowedLook {
    key: MAS4_KEY,
    contract: "MAS4CAM1",
    lever: MAS4_NIGHT_LEVER,
    record: MAS4_NIGHT_RECORD,
    kind: BorrowedKind::Night,
    decision: "ADR 0292",
    by_default: true,
    proposals: &[],
};

/// OUT4CAM1's night (item 86, ADR 0305).
pub const OUT4_NIGHT: BorrowedLook = BorrowedLook {
    key: OUT4_KEY,
    contract: "OUT4CAM1",
    lever: OUT4_NIGHT_LEVER,
    record: OUT4_NIGHT_RECORD,
    kind: BorrowedKind::Night,
    decision: "ADR 0305",
    by_default: true,
    proposals: &[],
};

/// SIG1CAM1's pre-dawn under stars (ADR 0306, ADR 0307), Enhanced's only,
/// and items 88's and 97's other proposals by name. The default is the
/// table's first entry.
pub const SIG1_TWILIGHT: BorrowedLook = BorrowedLook {
    key: SIG1_KEY,
    contract: "SIG1CAM1",
    lever: SIG1_TWILIGHT_LEVER,
    record: SIG1_TWILIGHTS[0].name,
    kind: BorrowedKind::Twilight,
    decision: "ADR 0306",
    by_default: true,
    proposals: &SIG1_TWILIGHTS,
};

/// **Every scene flown under another record**, each with its own lever.
/// No other scene moves.
pub static BORROWED_LOOKS: [BorrowedLook; 3] = [MAS4_NIGHT, OUT4_NIGHT, SIG1_TWILIGHT];

/// The row of [`BORROWED_LOOKS`] that flies `scene`, if any.
#[must_use]
pub fn borrowed_look_of(scene: &str) -> Option<&'static BorrowedLook> {
    BORROWED_LOOKS.iter().find(|look| look.is_scene(scene))
}

impl BorrowedLook {
    /// Whether `scene` is this row's (its mission key, any case).
    #[must_use]
    pub fn is_scene(&self, scene: &str) -> bool {
        scene
            .get(..MISSION_KEY_LEN)
            .is_some_and(|key| key.eq_ignore_ascii_case(self.key))
    }

    /// The record a lever word names: [`Self::record`] for `on`, and unset
    /// where the row lends it [`Self::by_default`]; another record by its
    /// key (or proposal by its name, or by one of its
    /// [`TwilightProposal::also`]); `None` for `off` or `day`, and unset on
    /// a row that lends nothing by default.
    #[must_use]
    pub fn record_for(&self, word: Option<&str>) -> Option<String> {
        let word = word.unwrap_or("").trim().to_ascii_lowercase();
        match word.as_str() {
            "0" | "off" | "no" | "false" | "day" => None,
            "" => self.by_default.then(|| self.record.to_owned()),
            "1" | "on" | "yes" | "true" => Some(self.record.to_owned()),
            asked if asked == self.kind.word() => Some(self.record.to_owned()),
            asked => Some(
                self.proposals
                    .iter()
                    .find(|p| p.also.contains(&asked))
                    .map_or(word.clone(), |p| p.name.to_owned()),
            ),
        }
    }

    /// The record `lender` names for this row: one of its
    /// [`Self::proposals`] by name (or by one of its
    /// [`TwilightProposal::also`]) where it has any, a shipped record of
    /// `parameters` by key otherwise; `None` where that is not one this
    /// row's kind may borrow.
    #[must_use]
    pub fn lender(&self, parameters: &Parameters, lender: &str) -> Option<MissionParameters> {
        if self.proposals.is_empty() {
            parameters.get(lender).cloned()
        } else {
            let lender = lender.trim();
            self.proposals
                .iter()
                .find(|p| {
                    p.name.eq_ignore_ascii_case(lender)
                        || p.also.iter().any(|also| also.eq_ignore_ascii_case(lender))
                })
                .and_then(TwilightProposal::parameters)
        }
        .filter(|record| self.kind.reads(record))
    }

    /// The record `scene` flies under for a lever word: `None` off this
    /// row's scene, or with the day asked for.
    #[must_use]
    pub fn for_scene(&self, word: Option<&str>, scene: &str) -> Option<String> {
        if !self.is_scene(scene) {
            return None;
        }
        self.record_for(word)
    }

    /// The process's lever word.
    #[must_use]
    pub fn word_from_env(&self) -> Option<String> {
        std::env::var(self.lever).ok()
    }

    /// Lay `lender`'s light, fog and sky over `scene`'s record, which must
    /// be this row's; the line that says what changed, or why nothing did.
    pub fn lay_over(
        &self,
        parameters: &mut Parameters,
        scene: &str,
        lender: &str,
    ) -> Result<String, String> {
        let (lever, kind, key) = (self.lever, self.kind.word(), self.key);
        if !self.is_scene(scene) {
            return Err(format!(
                "{scene} is not {}'s scene ({key}scn1)",
                self.contract
            ));
        }
        let lent = self.lender(parameters, lender).ok_or_else(|| {
            if self.proposals.is_empty() {
                format!("{lender} names no shipped record whose light reads as {kind}")
            } else {
                format!(
                    "{lender} names no proposed {kind} ({})",
                    self.proposals
                        .iter()
                        .map(|p| p.name)
                        .collect::<Vec<_>>()
                        .join(", ")
                )
            }
        })?;
        let record = parameters
            .missions
            .iter_mut()
            .find(|record| record.mission.eq_ignore_ascii_case(key))
            .ok_or_else(|| format!("no {key} record to lay it over"))?;
        record.sky = lent.sky;
        record.sky_animation = lent.sky_animation;
        // The light, the fog and, where the lender asks for it, the twilight
        // sky state (ADR 0307; no shipped record carries its key).
        for night_key in NIGHT_KEYS.iter().chain(&[TWILIGHT_KEY]) {
            match lent.other.get(*night_key) {
                Some(value) => record.other.insert((*night_key).to_owned(), value.clone()),
                None => record.other.remove(*night_key),
            };
        }
        let keys = NIGHT_KEYS
            .iter()
            .chain(&[TWILIGHT_KEY])
            .filter_map(|k| record.other.get(*k).map(|v| format!("{k}={v}")))
            .chain(record.sky.map(|s| format!("sky={:?}", s.rgb())))
            .collect::<Vec<_>>()
            .join(" ");
        Ok(if self.by_default && self.proposals.is_empty() {
            format!(
                "{lever}: {scene} flown at {kind} under {}'s light, fog and sky ({keys}), its ground its own; the default since {} ({lever}=off flies it by day)",
                lent.mission, self.decision
            )
        } else if self.by_default {
            // A row of proposals (sig1's, ADR 0306): the default by name,
            // or another proposal the lever asked for.
            let default = if lent.mission.eq_ignore_ascii_case(self.record) {
                format!("the default since {}", self.decision)
            } else {
                format!(
                    "the lever's word; the default is {} since {}",
                    self.record, self.decision
                )
            };
            format!(
                "{lever}: {scene} flown at {kind} under the proposal {} ({keys}), its ground its own; {default} ({lever}=off flies it by day)",
                lent.mission
            )
        } else {
            format!(
                "{lever}: {scene} flown at {kind} under the proposal {} ({keys}), its ground its own; {} (unset or {lever}=off flies it by day)",
                lent.mission, self.decision
            )
        })
    }

    /// [`Self::lay_over`] as the lever's word asks, for a flight's
    /// parameters; the line that says so, `None` off this row's scene with
    /// the lever unset.
    pub fn lay(
        &self,
        parameters: &mut Parameters,
        scene: &str,
        word: Option<&str>,
    ) -> Option<String> {
        let lever = self.lever;
        match self.for_scene(word, scene) {
            Some(lender) => Some(
                self.lay_over(parameters, scene, &lender)
                    .unwrap_or_else(|why| format!("{lever}: not applied, {why}")),
            ),
            // A row that lends nothing by default says nothing unset.
            None if self.is_scene(scene) && !self.by_default && word.is_none() => None,
            None if self.is_scene(scene) => Some(format!(
                "{lever}={}: {scene} flown by day, under its own record",
                word.unwrap_or("")
            )),
            None => word.and_then(|w| self.record_for(Some(w))).map(|_| {
                format!(
                    "{lever}: not applied, {scene} is not {}'s scene ({}scn1)",
                    self.contract, self.key
                )
            }),
        }
    }
}

/// **Every row's lever, for a flight's parameters** (ADR 0292, ADR 0305):
/// the scene's own row laid as its lever asks, and a line for each other
/// row whose lever asks for a look this scene is not given. Under Classic's
/// look (`classic`) a row whose kind is Enhanced's only (sig1's twilight,
/// ADR 0306) lays nothing, and says so, its lever unset or asking.
pub fn lay_borrowed_from_env(
    parameters: &mut Parameters,
    scene: &str,
    classic: bool,
) -> Vec<String> {
    lay_borrowed(parameters, scene, classic, BorrowedLook::word_from_env)
}

/// [`lay_borrowed_from_env`] with each row's lever word from `word_of`.
pub fn lay_borrowed(
    parameters: &mut Parameters,
    scene: &str,
    classic: bool,
    word_of: impl Fn(&BorrowedLook) -> Option<String>,
) -> Vec<String> {
    BORROWED_LOOKS
        .iter()
        .filter_map(|look| {
            let word = word_of(look);
            if classic && !look.kind.in_classic() {
                let lever = look.lever;
                return look
                    .for_scene(word.as_deref(), scene)
                    .map(|_| match word.as_deref() {
                        Some(word) => format!(
                            "{lever}={word}: not applied, Classic draws {scene} as the original does (the {} is Enhanced's only)",
                            look.kind.word()
                        ),
                        None => format!(
                            "{lever} unset: Classic draws {scene} as the original does, by day (the {}, {}, is Enhanced's only)",
                            look.kind.word(),
                            look.decision
                        ),
                    });
            }
            look.lay(parameters, scene, word.as_deref())
        })
        .collect()
}

/// The row `scene` flies under and the record its dome borrows from, by
/// the process's levers; `None` for every other scene, for the day and
/// for a row that lends no dome (item 88's twilight).
#[must_use]
pub fn borrowed_from_env(scene: &str) -> Option<(&'static BorrowedLook, String)> {
    let look = borrowed_look_of(scene)?;
    borrowed_for(scene, look.word_from_env().as_deref())
}

/// [`borrowed_from_env`] for the lever word `word` of `scene`'s row.
#[must_use]
pub fn borrowed_for(scene: &str, word: Option<&str>) -> Option<(&'static BorrowedLook, String)> {
    let look = borrowed_look_of(scene).filter(|look| look.kind.in_classic())?;
    look.for_scene(word, scene).map(|record| (look, record))
}

/// The night record a lever word names: [`MAS4_NIGHT_RECORD`] unset (the
/// default since item 73, ADR 0292) and for `on`, another record by its
/// key, `None` for `off` or `day`.
#[must_use]
pub fn mas4_night_record(word: Option<&str>) -> Option<String> {
    MAS4_NIGHT.record_for(word)
}

/// Whether a record's light reads as a night's: in every channel the ambient
/// and both fixed lights together stay under half, the rule the night
/// windows and the weather table read (every shipped night record is under
/// 0.48, every day's at least 1).
#[must_use]
pub fn reads_night(record: &MissionParameters) -> bool {
    record.scene_lights().is_some_and(|(ambient, [a, b])| {
        (0..3).all(|c| ambient[c] + a.colour[c] + b.colour[c] < 0.5)
    })
}

/// Lay `night`'s light, fog and sky over `scene`'s record, which must be
/// a row of [`BORROWED_LOOKS`] (MAS4CAM1's or OUT4CAM1's); the line that
/// says what changed, or why nothing did.
pub fn lay_night_over(
    parameters: &mut Parameters,
    scene: &str,
    night: &str,
) -> Result<String, String> {
    match borrowed_look_of(scene) {
        Some(look) => look.lay_over(parameters, scene, night),
        None => Err(format!(
            "{scene} is not a scene flown under another's record ({})",
            BORROWED_LOOKS
                .iter()
                .map(|look| format!("{}scn1", look.key))
                .collect::<Vec<_>>()
                .join(", ")
        )),
    }
}

/// Whether `scene` is MAS4CAM1's (`rog1scn1`, any case).
#[must_use]
pub fn is_mas4_scene(scene: &str) -> bool {
    MAS4_NIGHT.is_scene(scene)
}

/// The night record `scene` flies under for a lever word: `None` off
/// MAS4CAM1's scene, or with the day asked for.
#[must_use]
pub fn mas4_night_for(word: Option<&str>, scene: &str) -> Option<String> {
    MAS4_NIGHT.for_scene(word, scene)
}

/// [`lay_night_over`] as the lever's word asks, for a flight's parameters;
/// the line that says so, `None` off MAS4CAM1's scene with the lever unset.
pub fn lay_mas4_night(
    parameters: &mut Parameters,
    scene: &str,
    word: Option<&str>,
) -> Option<String> {
    MAS4_NIGHT.lay(parameters, scene, word)
}

/// [`lay_mas4_night`] with the process's lever.
pub fn mas4_night_from_env(parameters: &mut Parameters, scene: &str) -> Option<String> {
    MAS4_NIGHT.lay(parameters, scene, MAS4_NIGHT.word_from_env().as_deref())
}

/// The scene whose dome a night record lends: the record's key's first
/// scene (`mcc2` lends `mcc2scn1`'s, `out3` lends `out3scn1`'s).
#[must_use]
pub fn night_scene(night: &str) -> String {
    format!("{}scn1", night.to_ascii_lowercase())
}

/// What [`lend_night_dome`] did.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DomeLent {
    /// Faces drawn with a lent image, of them the ones that had none before.
    pub lent: usize,
    pub restored: usize,
    /// The channels of the faces set aside, the lender binding nothing there.
    pub set_aside: Vec<u16>,
}

/// **The night's dome, lent to a scene of [`BORROWED_LOOKS`]** (item 73,
/// ADR 0292; OUT4CAM1's since item 86, ADR 0305): each
/// textured face of `world`'s backdrop, the drawn ones and the ones its
/// registry left without an image ([`MissionWorld::backdrop_omitted`]), in
/// authored order, takes the image `image_for` gives its channel, which is
/// what the night scene's own registry binds there; a face whose channel
/// the night binds nothing for is set aside, as the night scene's own
/// assembly leaves it. An untextured face is kept as it is. The backdrop's
/// flat triangles ([`MissionWorld::backdrop`]) are left as assembled.
pub fn lend_night_dome(
    world: &mut MissionWorld,
    mut image_for: impl FnMut(u16) -> Option<Texture>,
) -> DomeLent {
    use std::collections::HashMap;
    // Every face in authored order, each with its place among the drawn
    // faces (`None` for one set aside at assembly).
    let drawn = std::mem::take(&mut world.backdrop_faces);
    let mut aside = std::mem::take(&mut world.backdrop_omitted)
        .into_iter()
        .peekable();
    let mut authored = Vec::with_capacity(drawn.len() + aside.len());
    for (place, face) in drawn.into_iter().enumerate() {
        while let Some((_, set_aside)) = aside.next_if(|(at, _)| *at <= place) {
            authored.push((None, set_aside));
        }
        authored.push((Some(place), face));
    }
    authored.extend(aside.map(|(_, face)| (None, face)));

    let mut lent = DomeLent::default();
    let mut images: HashMap<u16, Option<usize>> = HashMap::new();
    let mut moved: HashMap<usize, usize> = HashMap::new();
    world.backdrop_unbound.clear();
    for (place, mut face) in authored {
        // An untextured face draws as it is.
        if let (Some(place), None) = (place, face.image) {
            moved.insert(place, world.backdrop_faces.len());
            world.backdrop_faces.push(face);
            continue;
        }
        let image = *images.entry(face.channel).or_insert_with(|| {
            image_for(face.channel).map(|texture| {
                world.images.push(texture);
                world.images.len() - 1
            })
        });
        match image {
            Some(index) => {
                face.image = Some(index);
                lent.lent += 1;
                lent.restored += usize::from(place.is_none());
                if let Some(place) = place {
                    moved.insert(place, world.backdrop_faces.len());
                }
                world.backdrop_faces.push(face);
            }
            None => {
                face.image = None;
                lent.set_aside.push(face.channel);
                world.backdrop_unbound.push((
                    face.channel,
                    mercs_assets::face_images::Unbound::RegistryIdUnbound,
                ));
                world
                    .backdrop_omitted
                    .push((world.backdrop_faces.len(), face));
            }
        }
    }
    // What indexes the drawn faces follows them.
    world
        .class2
        .backdrop
        .retain_mut(|face| moved.get(&face.index).map(|to| face.index = *to).is_some());
    world
        .palette_faces
        .backdrop
        .retain_mut(|face| moved.get(&face.index).map(|to| face.index = *to).is_some());
    lent
}

/// The images a scene's own registry binds, by channel: what that scene's
/// assembly would draw its dome with. `None` for a scene the archive does
/// not hold.
#[must_use]
pub fn dome_images_of(archive: &[u8], scene: &str) -> Option<impl FnMut(u16) -> Option<Texture>> {
    use mercs_assets::{face_images, mission_runtime};
    let resources = mission_runtime::bwd_resources(archive);
    let closure = mission_runtime::closure_of(&resources, scene);
    if closure.is_empty() {
        return None;
    }
    let bindings = face_images::bind(archive, &face_images::registry_from_closure(&closure));
    Some(move |channel: u16| {
        let slot = bindings.resolve_registry_id(channel).ok()?;
        Texture::from_decoded(&bindings.images().get(slot)?.decoded)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A scene with no record is drawn against black, which is what the
    /// original's uninitialised globals give it.
    #[test]
    fn a_scene_with_no_record_is_drawn_against_black() {
        let parameters = Parameters::default();
        assert_eq!(background_for(&parameters, "bet1scn1"), [0, 0, 0, 255]);
    }

    /// And a scene with one is drawn against its own colour, alpha opaque.
    #[test]
    fn a_scenes_own_colour_reaches_the_frame_opaque() {
        let parameters = mercs_formats::skygnd::parse(b"mission=bet1 sky=64,64,255\n");
        assert_eq!(background_for(&parameters, "bet1scn1"), [64, 64, 255, 255]);
    }

    /// An archive path with no directory component asks for nothing rather than
    /// reading the process's working directory, which is not the install.
    #[test]
    fn an_archive_path_with_no_directory_locates_nothing() {
        assert_eq!(path_beside(Path::new("")), None);
    }

    /// A missing file is an empty set and not a panic.
    #[test]
    fn a_missing_file_reads_as_no_parameters() {
        let absent = Path::new("no-such-directory-8f3a/MW2.PRJ");
        assert_eq!(read_beside(absent), Parameters::default());
    }
}

#[cfg(test)]
mod scene_light_tests {
    use super::*;
    use mercs_render::{
        math::Vec3,
        raster::{Face, Lighting},
        submit::face_light,
    };
    #[test]
    fn authored_rgb_reaches_faces_and_the_ground_consumer() {
        let parameters = mercs_formats::skygnd::parse(
            b"mission=test amb=10,20,30 wa=100,50,0,D,0,0,-1 wb=0,0,100,D,0,1,0",
        );
        let scene = lighting_for(&parameters, "testscn1");
        // The archive's Z is reflected once into the scene's right-handed basis.
        assert_eq!(scene.lights[0].vector, Vec3::new(0., 0., 1.));
        let mut face = Face::triangle(
            [
                Vec3::new(0., 0., 0.),
                Vec3::new(0., 1., 0.),
                Vec3::new(1., 0., 0.),
            ],
            [255; 3],
        );
        let lighting = Lighting {
            scene: Some(scene),
            ..Lighting::default()
        };
        let (lit, _) = face_light(&face, &lighting);
        for (actual, expected) in lit.into_iter().zip([110. / 255., 70. / 255., 30. / 255.]) {
            assert!((actual - expected).abs() < 1e-6);
        }
        face.ground_light = true;
        let (ground, _) = face_light(&face, &lighting);
        for (actual, expected) in ground
            .into_iter()
            .zip([10. / 255., 20. / 255., 130. / 255.])
        {
            assert!((actual - expected).abs() < 1e-6);
        }
        assert_eq!(
            lighting_for(&parameters, "none"),
            mercs_render::scene_light::SceneLight::default()
        );
        assert_eq!(parameters.for_scene("testscn1").unwrap().fog_colour(), None);
    }

    #[test]
    #[ignore = "needs MERCS_PRJ and its sibling SKYGND.PAR"]
    fn all_eight_night_families_reach_a_darker_draw_term() {
        let archive = std::env::var("MERCS_PRJ").expect("MERCS_PRJ");
        let parameters = read_beside(Path::new(&archive));
        let authored: Vec<_> = parameters
            .missions
            .iter()
            .filter(|r| r.scene_lights().is_some())
            .collect();
        assert_eq!(authored.len(), 79);
        let nights = [
            "bet2", "bet4", "tra3", "mcc2", "sol3", "gra2", "gra5", "out3",
        ];
        for record in authored {
            let light = lighting_for(&parameters, &record.mission);
            let primary =
                light.ambient.iter().sum::<f32>() + light.lights[0].colour.iter().sum::<f32>();
            assert_eq!(
                primary < 1.3,
                nights.contains(&record.mission.as_str()),
                "{}: {primary}",
                record.mission
            );
            let face = Face::triangle(
                [
                    Vec3::new(0., 0., 0.),
                    Vec3::new(0., 0., 1.),
                    Vec3::new(1., 0., 0.),
                ],
                [255; 3],
            );
            let (rgb, _) = face_light(
                &face,
                &Lighting {
                    scene: Some(light),
                    ..Lighting::default()
                },
            );
            assert!(rgb.iter().all(|c| c.is_finite() && *c >= 0. && *c <= 1.));
        }
    }
}

#[cfg(test)]
mod mas4_night_tests {
    use super::*;

    /// rog1's and mcc2's shipped records and gra1's day, word for word.
    const RECORDS: &[u8] = b"mission=mcc2 globalintensity=130 tile_ground=7000 grounddelta=10 ground_max=160000 shadowtable=15 gclip=1500,500000,500000 amb=10,10,10 wa=35,35,55,D,-1,-1,0 wb=0,0,30,D,1,1,0 fog=0,0,10 density=0,0,64000 sky=0,0,20 skyAnim=.01,.05\n\
mission=gra1 globalintensity=60 tile_ground=15000 grounddelta=60 ground_max=160000 shadowtable=7 gclip=5000,500000,500000 amb=30,30,35 wa=252,236,143,D,-1,-1,0 wb=155,155,155,D,1,1,0 fog=0,0,0 density=0,0,0 sky=251,113,45 skyAnim=.01,.05\n\
mission=rog1 globalintensity=60 tile_ground=15000 grounddelta=60 ground_max=160000 shadowtable=7 gclip=5000,500000,500000 amb=30,30,35 wa=255,255,200,D,-1,-1,0 wb=155,155,155,D,1,1,0 fog=200,200,200 density=24000,0,128000 sky=64,64,255 skyAnim=.01,.05\n";

    /// Item 73 (ADR 0292): mcc2's night unless the lever asks for the day.
    #[test]
    fn the_default_is_mcc2s_night_and_the_lever_keeps_the_day() {
        for off in [
            Some("0"),
            Some("off"),
            Some(" OFF "),
            Some("day"),
            Some("no"),
        ] {
            assert_eq!(mas4_night_record(off), None, "{off:?}");
            assert_eq!(mas4_night_for(off, "rog1scn1"), None, "{off:?}");
        }
        for on in [
            None,
            Some(""),
            Some("1"),
            Some("on"),
            Some("night"),
            Some(" On "),
        ] {
            assert_eq!(mas4_night_record(on).as_deref(), Some("mcc2"), "{on:?}");
            assert_eq!(
                mas4_night_for(on, "ROG1SCN1").as_deref(),
                Some("mcc2"),
                "{on:?}"
            );
        }
        assert_eq!(mas4_night_record(Some("BET2")).as_deref(), Some("bet2"));
        assert_eq!(
            mas4_night_for(Some("bet2"), "rog1scn1").as_deref(),
            Some("bet2")
        );
        // No other scene, whatever the word.
        for word in [None, Some("on"), Some("bet2")] {
            assert_eq!(mas4_night_for(word, "mcc2scn1"), None);
            assert_eq!(mas4_night_for(word, "gra1scn1"), None);
        }
    }

    #[test]
    fn rog1_flies_at_night_by_default_and_no_other_scene_moves() {
        let shipped = mercs_formats::skygnd::parse(RECORDS);
        // Unset: rog1 under mcc2's night.
        let mut parameters = shipped.clone();
        let line = lay_mas4_night(&mut parameters, "rog1scn1", None).expect("a line");
        assert!(line.contains("mcc2"), "{line}");
        assert!(reads_night(parameters.get("rog1").unwrap()));
        assert_eq!(background_for(&parameters, "rog1scn1"), [0, 0, 20, 255]);
        // Unset, on another scene: nothing said, nothing moved.
        for scene in ["gra1scn1", "mcc2scn1"] {
            let mut parameters = shipped.clone();
            assert_eq!(lay_mas4_night(&mut parameters, scene, None), None);
            assert_eq!(parameters, shipped);
        }
        // The way back: rog1 by day, as its own record.
        for day in ["off", "day"] {
            let mut parameters = shipped.clone();
            let line = lay_mas4_night(&mut parameters, "rog1scn1", Some(day)).expect("a line");
            assert!(line.contains("by day"), "{line}");
            assert_eq!(parameters, shipped);
        }
    }

    /// A dome of three textured faces on channels 0x18C (drawn), 0x17C (set
    /// aside at assembly, before the second drawn face) and 0x17D (drawn),
    /// and one untextured face.
    fn dome() -> MissionWorld {
        use mercs_render::raster::Face;
        let face = |channel: u16, image: Option<usize>| Face {
            channel,
            image,
            ..Face::triangle(
                [
                    mercs_render::math::Vec3::new(0., 0., 0.),
                    mercs_render::math::Vec3::new(0., 1., 0.),
                    mercs_render::math::Vec3::new(1., 0., 0.),
                ],
                [255; 3],
            )
        };
        let texture = |grey: u8| Texture {
            width: 1,
            height: 1,
            mode_word: 0,
            texels: vec![[grey, grey, grey, 255]],
        };
        let mut world = MissionWorld {
            images: vec![texture(200), texture(250)],
            backdrop_faces: vec![
                face(0x18C, Some(0)),
                face(0x17D, Some(1)),
                face(0x100, None),
            ],
            backdrop_omitted: vec![(1, face(0x17C, None))],
            backdrop_unbound: vec![(0x17C, mercs_assets::face_images::Unbound::RegistryIdUnbound)],
            ..MissionWorld::default()
        };
        world.palette_faces.add_backdrop(0, &[(2, 0x0100)]);
        world
    }

    #[test]
    fn a_lent_dome_takes_the_nights_images_and_sets_aside_what_it_leaves_unbound() {
        let mut world = dome();
        // The night binds clouds and a moon, no sun.
        let lent = lend_night_dome(&mut world, |channel| match channel {
            0x18C => Some(Texture {
                width: 1,
                height: 1,
                mode_word: 0,
                texels: vec![[10, 10, 10, 255]],
            }),
            0x17C => Some(Texture {
                width: 1,
                height: 1,
                mode_word: 0,
                texels: vec![[20, 20, 20, 255]],
            }),
            _ => None,
        });
        assert_eq!(
            lent,
            DomeLent {
                lent: 2,
                restored: 1,
                set_aside: vec![0x17D],
            }
        );
        let channels: Vec<u16> = world.backdrop_faces.iter().map(|f| f.channel).collect();
        assert_eq!(channels, [0x18C, 0x17C, 0x100]);
        let grey =
            |face: &mercs_render::raster::Face| face.image.map(|i| world.images[i].texels[0][0]);
        assert_eq!(grey(&world.backdrop_faces[0]), Some(10));
        assert_eq!(grey(&world.backdrop_faces[1]), Some(20));
        assert_eq!(world.backdrop_faces[2].image, None);
        // The sun set aside where it stood, said unbound; the untextured
        // face's index followed it.
        assert_eq!(world.backdrop_omitted.len(), 1);
        assert_eq!(world.backdrop_omitted[0].0, 2);
        assert_eq!(world.backdrop_omitted[0].1.channel, 0x17D);
        assert_eq!(
            world.backdrop_unbound,
            [(0x17D, mercs_assets::face_images::Unbound::RegistryIdUnbound)]
        );
        assert_eq!(world.palette_faces.backdrop[0].index, 2);
    }

    /// The shipped archive: rog1 at night draws mcc2's dome, face for face,
    /// image for image; rog1's own assembly sets the moon's face aside.
    #[test]
    #[ignore = "needs MERCS_PRJ"]
    fn rog1_at_night_draws_mcc2s_dome() {
        use mercs_assets::mission_runtime as assembly;
        let archive = std::fs::read(std::env::var("MERCS_PRJ").expect("MERCS_PRJ")).unwrap();
        let resources = assembly::bwd_resources(&archive);
        let built = |scene: &str| {
            crate::world::assemble(&archive, &assembly::closure_of(&resources, scene))
        };
        let mut rog1 = built("rog1scn1");
        let mcc2 = built("mcc2scn1");
        let channels = |world: &MissionWorld| -> Vec<u16> {
            world.backdrop_faces.iter().map(|f| f.channel).collect()
        };
        assert_eq!(
            rog1.backdrop_omitted
                .iter()
                .map(|(_, f)| f.channel)
                .collect::<Vec<_>>(),
            [0x17C]
        );
        let own = channels(&rog1);
        assert!(own.contains(&0x17D) && !own.contains(&0x17C), "{own:x?}");
        let lent = lend_night_dome(
            &mut rog1,
            dome_images_of(&archive, &night_scene("mcc2")).expect("mcc2scn1"),
        );
        println!("{lent:?}");
        assert_eq!(channels(&rog1), channels(&mcc2));
        assert_eq!(rog1.backdrop_omitted.len(), mcc2.backdrop_omitted.len());
        for (a, b) in rog1.backdrop_faces.iter().zip(&mcc2.backdrop_faces) {
            let at = |world: &MissionWorld, face: &mercs_render::raster::Face| {
                let o = world.backdrop_origin;
                face.positions[..face.corners]
                    .iter()
                    .map(|p| [p.x - o[0], p.y - o[1], p.z - o[2]])
                    .collect::<Vec<_>>()
            };
            assert_eq!(at(&rog1, a), at(&mcc2, b), "{:x}", a.channel);
            assert_eq!(a.texels, b.texels, "{:x}", a.channel);
            let image = |world: &MissionWorld, face: &mercs_render::raster::Face| {
                world.images[face.image.expect("bound")].clone()
            };
            assert_eq!(image(&rog1, a), image(&mcc2, b), "{:x}", a.channel);
        }
    }

    #[test]
    fn rog1_takes_the_night_records_light_fog_and_sky_and_keeps_its_ground() {
        let mut parameters = mercs_formats::skygnd::parse(RECORDS);
        let before = parameters.clone();
        assert!(!reads_night(parameters.get("rog1").unwrap()));
        let line = lay_night_over(&mut parameters, "rog1scn1", "mcc2").expect("laid");
        assert!(line.contains("mcc2"), "{line}");
        let rog1 = parameters.get("rog1").unwrap();
        let mcc2 = parameters.get("mcc2").unwrap();
        assert!(reads_night(rog1));
        assert_eq!(rog1.mission, "rog1");
        assert_eq!(rog1.sky, mcc2.sky);
        assert_eq!(rog1.sky_animation, mcc2.sky_animation);
        assert_eq!(rog1.scene_lights(), mcc2.scene_lights());
        assert_eq!(rog1.fog_colour(), mcc2.fog_colour());
        assert_eq!(rog1.density(), mcc2.density());
        assert_eq!(background_for(&parameters, "rog1scn1"), [0, 0, 20, 255]);
        assert_eq!(
            lighting_for(&parameters, "rog1scn1"),
            lighting_for(&parameters, "mcc2scn1")
        );
        // The ground and every key a night does not lend stay rog1's own.
        let own = before.get("rog1").unwrap();
        assert_eq!(rog1.tile_ground, own.tile_ground);
        assert_eq!(rog1.ground_max, own.ground_max);
        assert_eq!(rog1.ground_extent(), own.ground_extent());
        for (key, value) in &own.other {
            if !NIGHT_KEYS.contains(&key.as_str()) {
                assert_eq!(rog1.other.get(key), Some(value), "{key}");
            }
        }
        // Nothing else moved.
        for key in ["mcc2", "gra1"] {
            assert_eq!(parameters.get(key), before.get(key), "{key}");
        }
    }

    #[test]
    fn only_mas4s_scene_and_only_a_night() {
        let mut parameters = mercs_formats::skygnd::parse(RECORDS);
        let before = parameters.clone();
        assert!(lay_night_over(&mut parameters, "gra1scn1", "mcc2").is_err());
        assert!(lay_night_over(&mut parameters, "rog1scn1", "gra1").is_err());
        assert!(lay_night_over(&mut parameters, "rog1scn1", "none").is_err());
        assert_eq!(parameters, before);
    }

    /// The shipped file: rog1's own record is a day's, the eight night
    /// records are the ones the night windows know, and each lays over rog1
    /// as a night with rog1's ground untouched.
    #[test]
    #[ignore = "needs MERCS_PRJ and its sibling SKYGND.PAR"]
    fn the_shipped_nights_lay_over_rog1_and_leave_its_ground() {
        let archive = std::env::var("MERCS_PRJ").expect("MERCS_PRJ");
        let shipped = read_beside(Path::new(&archive));
        let own = shipped.get("rog1").expect("rog1's record").clone();
        assert!(!reads_night(&own));
        let nights: Vec<&str> = shipped
            .missions
            .iter()
            .filter(|record| reads_night(record))
            .map(|record| record.mission.as_str())
            .collect();
        assert_eq!(
            nights,
            [
                "mcc2", "sol3", "bet2", "bet4", "gra2", "gra5", "out3", "tra3"
            ]
        );
        for night in nights {
            let mut parameters = shipped.clone();
            lay_night_over(&mut parameters, "rog1scn1", night).expect(night);
            let rog1 = parameters.get("rog1").unwrap();
            assert!(reads_night(rog1), "{night}");
            assert_eq!(rog1.ground_extent(), own.ground_extent(), "{night}");
            assert_eq!(
                lighting_for(&parameters, "rog1scn1"),
                lighting_for(&shipped, &format!("{night}scn1")),
                "{night}"
            );
        }
        // The lever's own word: mcc2's sky, 0,0,20, and its near-black fog
        // complete at 128,000, where rog1's own pale fog reaches 256,000.
        let mut parameters = shipped.clone();
        let night = mas4_night_record(Some("on")).unwrap();
        lay_night_over(&mut parameters, "rog1scn1", &night).unwrap();
        assert_eq!(background_for(&parameters, "rog1scn1"), [0, 0, 20, 255]);
        let rog1 = parameters.get("rog1").unwrap();
        assert_eq!(rog1.fog_colour(), Some([0, 0, 10]));
        assert_eq!(rog1.fog_distance(), Some(128_000.0));
        assert_eq!(own.fog_distance(), Some(256_000.0));
    }
}

#[cfg(test)]
mod out4_night_tests {
    use super::*;

    /// out3's, out4's, gra5's and gra1's shipped 16-bit records, word for word.
    const RECORDS: &[u8] = b"mission=out3 globalintensity=60 tile_ground=15000 grounddelta=60 ground_max=160000 shadowtable=7 gclip=15000,500000,500000 amb=0,0,0 wa=55,55,55,D,-1,-1,0 wb=25,35,25,D,1,1,0 fog=0,0,0 density=0,0,0 sky=0,0,15 skyAnim=.01,.05\n\
mission=out4 globalintensity=60 tile_ground=15000 grounddelta=60 ground_max=160000 shadowtable=7 gclip=15000,500000,500000 amb=30,30,35 wa=255,255,200,D,-1,-1,0 wb=155,155,155,D,1,1,0 fog=0,0,0 density=0,0,0 sky=64,64,255 skyAnim=.01,.05\n\
mission=gra5 globalintensity=60 tile_ground=15000 grounddelta=60 ground_max=160000 shadowtable=7 gclip=5000,500000,500000 amb=0,0,0 wa=55,55,55,D,-1,-1,0 wb=25,35,25,D,1,1,0 fog=0,0,0 density=0,0,0 sky=7,5,1 skyAnim=.01,.05\n\
mission=gra1 globalintensity=60 tile_ground=15000 grounddelta=60 ground_max=160000 shadowtable=7 gclip=5000,500000,500000 amb=30,30,35 wa=252,236,143,D,-1,-1,0 wb=155,155,155,D,1,1,0 fog=0,0,0 density=0,0,0 sky=251,113,45 skyAnim=.01,.05\n";

    /// Item 86: out4's scene takes a night the way rog1's does, its ground
    /// its own.
    #[test]
    fn out4_takes_out3s_night_and_keeps_its_ground() {
        let mut parameters = mercs_formats::skygnd::parse(RECORDS);
        let before = parameters.clone();
        let line = lay_night_over(&mut parameters, "out4scn1", "out3").expect("laid");
        assert!(line.contains("out3"), "{line}");
        let out4 = parameters.get("out4").unwrap();
        let out3 = parameters.get("out3").unwrap();
        assert!(reads_night(out4));
        assert_eq!(out4.mission, "out4");
        assert_eq!(out4.sky, out3.sky);
        assert_eq!(out4.scene_lights(), out3.scene_lights());
        assert_eq!(background_for(&parameters, "out4scn1"), [0, 0, 15, 255]);
        let own = before.get("out4").unwrap();
        assert_eq!(out4.ground_extent(), own.ground_extent());
        for key in ["out3", "gra5", "gra1"] {
            assert_eq!(parameters.get(key), before.get(key), "{key}");
        }
    }

    /// out3's night unless `MERCS_OUT4_NIGHT` asks for the day; rog1's row
    /// answers as before.
    #[test]
    fn the_default_is_out3s_night_and_the_lever_keeps_the_day() {
        for off in [
            Some("0"),
            Some("off"),
            Some(" OFF "),
            Some("day"),
            Some("no"),
        ] {
            assert_eq!(OUT4_NIGHT.record_for(off), None, "{off:?}");
            assert_eq!(OUT4_NIGHT.for_scene(off, "out4scn1"), None, "{off:?}");
        }
        for on in [
            None,
            Some(""),
            Some("1"),
            Some("on"),
            Some("night"),
            Some(" On "),
        ] {
            assert_eq!(OUT4_NIGHT.record_for(on).as_deref(), Some("out3"), "{on:?}");
            assert_eq!(
                OUT4_NIGHT.for_scene(on, "OUT4SCN1").as_deref(),
                Some("out3"),
                "{on:?}"
            );
        }
        assert_eq!(
            OUT4_NIGHT.for_scene(Some("GRA5"), "out4scn1").as_deref(),
            Some("gra5")
        );
        // No other scene, whatever the word; rog1's row is its own.
        for word in [None, Some("on"), Some("gra5")] {
            for scene in ["out3scn1", "out1scn1", "rog1scn1", "gra1scn1"] {
                assert_eq!(OUT4_NIGHT.for_scene(word, scene), None, "{scene}");
            }
        }
        assert_eq!(mas4_night_for(None, "out4scn1"), None);
        assert_eq!(mas4_night_for(None, "rog1scn1").as_deref(), Some("mcc2"));
    }

    #[test]
    fn out4_flies_at_night_by_default_and_no_other_scene_moves() {
        let shipped = mercs_formats::skygnd::parse(RECORDS);
        let mut parameters = shipped.clone();
        let line = OUT4_NIGHT
            .lay(&mut parameters, "out4scn1", None)
            .expect("a line");
        assert!(
            line.starts_with("MERCS_OUT4_NIGHT: out4scn1 flown at night under out3's"),
            "{line}"
        );
        assert!(line.contains("ADR 0305"), "{line}");
        assert!(reads_night(parameters.get("out4").unwrap()));
        assert_eq!(background_for(&parameters, "out4scn1"), [0, 0, 15, 255]);
        assert_eq!(
            lighting_for(&parameters, "out4scn1"),
            lighting_for(&parameters, "out3scn1")
        );
        for scene in ["out3scn1", "gra1scn1", "gra5scn1", "rog1scn1"] {
            let mut parameters = shipped.clone();
            assert_eq!(OUT4_NIGHT.lay(&mut parameters, scene, None), None);
            assert_eq!(parameters, shipped);
        }
        for day in ["off", "day"] {
            let mut parameters = shipped.clone();
            let line = OUT4_NIGHT
                .lay(&mut parameters, "out4scn1", Some(day))
                .expect("a line");
            assert!(line.contains("by day"), "{line}");
            assert_eq!(parameters, shipped);
        }
        // The runner-up, by its key.
        let mut parameters = shipped.clone();
        OUT4_NIGHT.lay(&mut parameters, "out4scn1", Some("gra5"));
        assert_eq!(background_for(&parameters, "out4scn1"), [7, 5, 1, 255]);
    }

    /// The table, walked: each row its own scene and lever, each found by
    /// its scene, and one row's lever moves no other row's scene.
    #[test]
    fn every_row_has_its_own_scene_and_its_own_lever() {
        // Two nights (ADR 0292, ADR 0305) and sig1's proposed twilight
        // (item 88); each lever ends in its kind's word.
        assert_eq!(BORROWED_LOOKS.len(), 3);
        for (i, look) in BORROWED_LOOKS.iter().enumerate() {
            assert_eq!(
                borrowed_look_of(&format!("{}scn1", look.key.to_ascii_uppercase())),
                Some(look)
            );
            let suffix = format!("_{}", look.kind.word().to_ascii_uppercase());
            assert!(
                look.lever.starts_with("MERCS_") && look.lever.ends_with(&suffix),
                "{}",
                look.lever
            );
            // Every row lends its record by default (sig1's twilight since
            // ADR 0306); a twilight's records are proposals of its own.
            assert!(look.by_default, "{}", look.key);
            assert_eq!(look.proposals.is_empty(), look.kind == BorrowedKind::Night);
            for other in &BORROWED_LOOKS[i + 1..] {
                assert_ne!(look.key, other.key);
                assert_ne!(look.lever, other.lever);
                let scene = format!("{}scn1", other.key);
                assert_eq!(look.for_scene(Some("on"), &scene), None);
                assert_eq!(
                    other.for_scene(Some("on"), &format!("{}scn1", look.key)),
                    None
                );
            }
        }
        assert_eq!(MAS4_NIGHT.lever, MAS4_NIGHT_LEVER);
        assert_eq!(MAS4_NIGHT.record, "mcc2");
        assert_eq!(OUT4_NIGHT.lever, "MERCS_OUT4_NIGHT");
        assert_eq!(borrowed_look_of("gra1scn1"), None);
        assert!(lay_night_over(&mut Parameters::default(), "gra1scn1", "out3").is_err());
    }

    /// The shipped archive: out4 at night draws out3's dome, face for face,
    /// image for image: out3's ring at night and the moon both bind, the
    /// sun and the cloud sheet set aside as out3's own assembly sets them.
    #[test]
    #[ignore = "needs MERCS_PRJ"]
    fn out4_at_night_draws_out3s_dome() {
        use mercs_assets::mission_runtime as assembly;
        let archive = std::fs::read(std::env::var("MERCS_PRJ").expect("MERCS_PRJ")).unwrap();
        let resources = assembly::bwd_resources(&archive);
        let built = |scene: &str| {
            crate::world::assemble(&archive, &assembly::closure_of(&resources, scene))
        };
        let mut out4 = built("out4scn1");
        let out3 = built("out3scn1");
        let channels = |world: &MissionWorld| -> Vec<u16> {
            world.backdrop_faces.iter().map(|f| f.channel).collect()
        };
        let own = channels(&out4);
        assert!(own.contains(&0x17D) && own.contains(&0x18C), "{own:x?}");
        let lent = lend_night_dome(
            &mut out4,
            dome_images_of(&archive, &night_scene(OUT4_NIGHT.record)).expect("out3scn1"),
        );
        println!("{lent:?}");
        let mut set_aside = lent.set_aside.clone();
        set_aside.sort_unstable();
        set_aside.dedup();
        assert_eq!(set_aside, [0x17D, 0x18C]);
        assert_eq!(channels(&out4), channels(&out3));
        assert_eq!(out4.backdrop_omitted.len(), out3.backdrop_omitted.len());
        for (a, b) in out4.backdrop_faces.iter().zip(&out3.backdrop_faces) {
            let at = |world: &MissionWorld, face: &mercs_render::raster::Face| {
                let o = world.backdrop_origin;
                face.positions[..face.corners]
                    .iter()
                    .map(|p| [p.x - o[0], p.y - o[1], p.z - o[2]])
                    .collect::<Vec<_>>()
            };
            assert_eq!(at(&out4, a), at(&out3, b), "{:x}", a.channel);
            assert_eq!(a.texels, b.texels, "{:x}", a.channel);
            let image = |world: &MissionWorld, face: &mercs_render::raster::Face| {
                world.images[face.image.expect("bound")].clone()
            };
            assert_eq!(image(&out4, a), image(&out3, b), "{:x}", a.channel);
        }
    }

    /// The shipped file, every row: its scene's own record is a day's, its
    /// default a shipped night, and laying it leaves the scene's ground.
    #[test]
    #[ignore = "needs MERCS_PRJ and its sibling SKYGND.PAR"]
    fn every_rows_default_is_a_shipped_night_and_leaves_its_ground() {
        let archive = std::env::var("MERCS_PRJ").expect("MERCS_PRJ");
        let shipped = read_beside(Path::new(&archive));
        for look in BORROWED_LOOKS
            .iter()
            .filter(|look| look.by_default && look.kind == BorrowedKind::Night)
        {
            let scene = format!("{}scn1", look.key);
            let own = shipped.get(look.key).expect(look.key).clone();
            assert!(!reads_night(&own), "{}", look.key);
            let mut parameters = shipped.clone();
            let line = look.lay(&mut parameters, &scene, None).expect("a line");
            assert!(line.contains(&format!("under {}'s", look.record)), "{line}");
            let laid = parameters.get(look.key).unwrap();
            assert!(reads_night(laid), "{}", look.key);
            assert_eq!(laid.ground_extent(), own.ground_extent(), "{}", look.key);
            assert_eq!(
                lighting_for(&parameters, &scene),
                lighting_for(&shipped, &night_scene(look.record)),
                "{}",
                look.key
            );
            for record in &shipped.missions {
                if !record.mission.eq_ignore_ascii_case(look.key) {
                    assert_eq!(parameters.get(&record.mission), Some(record));
                }
            }
        }
        // out3 lends no fog to a scene that has none: out4's record by
        // night differs from its own only in its light and its sky.
        let mut parameters = shipped.clone();
        OUT4_NIGHT.lay(&mut parameters, "out4scn1", None);
        let out4 = parameters.get("out4").unwrap();
        assert_eq!(background_for(&parameters, "out4scn1"), [0, 0, 15, 255]);
        assert_eq!(out4.fog_colour(), shipped.get("out4").unwrap().fog_colour());
        assert_eq!(out4.density(), shipped.get("out4").unwrap().density());
    }
}

#[cfg(test)]
mod sig1_twilight_tests {
    use super::*;

    /// sig1's and rog1's shipped 16-bit records and mcc2's night, word for
    /// word.
    const RECORDS: &[u8] = b"mission=sig1 globalintensity=60 tile_ground=15000 grounddelta=60 ground_max=160000 shadowtable=7 gclip=15000,500000,500000 amb=50,50,20 wa=255,255,200,D,-1,-1,0 wb=100,100,50,D,1,1,0 fog=250,200,150 density=8000,0,128000 sky=64,64,255 skyAnim=.01,.05\n\
mission=rog1 globalintensity=60 tile_ground=15000 grounddelta=60 ground_max=160000 shadowtable=7 gclip=5000,500000,500000 amb=30,30,35 wa=255,255,200,D,-1,-1,0 wb=155,155,155,D,1,1,0 fog=200,200,200 density=24000,0,128000 sky=64,64,255 skyAnim=.01,.05\n\
mission=mcc2 globalintensity=130 tile_ground=7000 grounddelta=10 ground_max=160000 shadowtable=15 gclip=1500,500000,500000 amb=10,10,10 wa=35,35,55,D,-1,-1,0 wb=0,0,30,D,1,1,0 fog=0,0,10 density=0,0,64000 sky=0,0,20 skyAnim=.01,.05\n";

    /// Item 97's `predawn-stars` as the owner saw it and chose it on 21
    /// December, word for word: item 88's `predawn` (the sun 4 degrees
    /// under the horizon at sig1's own azimuth, in the west) with the
    /// twilight sky state's key.
    const PREDAWN_STARS_AS_SEEN: &str = "mission=predawn-stars amb=45,50,70 wa=255,140,70,D,-1,0.07,0 wb=40,45,70,D,1,1,0 fog=90,85,110 density=8000,0,128000 sky=10,20,45 skyAnim=.01,.05 twilight=1,1";

    /// Item 88's `sunrise` as the owner saw it and chose it on 20 December,
    /// word for word: the sun 6 degrees up at sig1's own azimuth, in the
    /// west.
    const SUNRISE_AS_SEEN: &str = "mission=sunrise amb=40,40,55 wa=255,153,44,D,-1,-0.105,0 wb=60,60,80,D,1,1,0 fog=150,89,39 density=8000,0,128000 sky=20,49,81 skyAnim=.01,.05";

    /// The east sun he was shown beside it and declined, and the same with
    /// its shadows lifted, word for word but for their names.
    const EAST_AS_SHOWN: &str = "mission=sunrise-east amb=40,40,55 wa=255,153,44,D,1,-0.105,0 wb=60,60,80,D,-1,1,0 fog=150,89,39 density=8000,0,128000 sky=20,49,81 skyAnim=.01,.05\n\
mission=sunrise-east-lit amb=80,80,110 wa=255,153,44,D,1,-0.105,0 wb=120,120,160,D,-1,1,0 fog=150,89,39 density=8000,0,128000 sky=20,49,81 skyAnim=.01,.05\n";

    /// Where a light's source stands on the HUD's compass (degrees
    /// clockwise of north, the map's north up, as `hud::radar_frame` places
    /// a point) and how high: the light travels along its vector, the
    /// source stands against it.
    fn source(light: &mercs_formats::skygnd::AuthoredLight) -> (f32, f32) {
        let [x, y, z] = light.vector.map(|c| -c);
        let north = mercs_sim::movement::Vector3 {
            x: 0.0,
            y: 0.0,
            z: 1.0,
        };
        let (east, ahead) = crate::hud::radar_frame(north, x, z);
        (
            east.atan2(ahead).to_degrees().rem_euclid(360.0),
            (y / (x * x + y * y + z * z).sqrt()).asin().to_degrees(),
        )
    }

    /// A proposal's record by its name.
    fn proposal(name: &str) -> MissionParameters {
        SIG1_TWILIGHT
            .lender(&Parameters::default(), name)
            .unwrap_or_else(|| panic!("{name}"))
    }

    /// ADR 0306: sig1 flies before dawn under stars by default (the owner,
    /// 21 December, shown item 97's twilight sky state: "Use predawn-stars
    /// for sig1's default in Enhanced"; before it "Adopt sunrise" and "Back
    /// to the west sun"); `off` or `day` is the day as flown before;
    /// `sunrise`, and `sunrise-west`, a second name for it, fly the sunrise
    /// that was the default; every other proposal keeps its own name. The
    /// default is the table's first entry, not a case of its own.
    #[test]
    fn sig1_flies_before_dawn_with_stars_by_default() {
        let look = borrowed_look_of("sig1scn1").expect("sig1's row");
        assert_eq!(look.lever, "MERCS_SIG1_TWILIGHT");
        assert_eq!(look.kind.word(), "twilight");
        assert!(look.by_default);
        assert_eq!(look.decision, "ADR 0306");
        assert_eq!(look.record, "predawn-stars");
        assert_eq!(SIG1_TWILIGHT.record, SIG1_TWILIGHTS[0].name);
        assert!(SIG1_TWILIGHTS[0].also.is_empty());
        for unset in [None, Some(""), Some("  ")] {
            assert_eq!(look.record_for(unset).as_deref(), Some("predawn-stars"));
            assert_eq!(
                look.for_scene(unset, "SIG1SCN1").as_deref(),
                Some("predawn-stars")
            );
        }
        for day in [
            Some("0"),
            Some("off"),
            Some(" OFF "),
            Some("day"),
            Some("no"),
        ] {
            assert_eq!(look.record_for(day), None, "{day:?}");
            assert_eq!(look.for_scene(day, "SIG1SCN1"), None, "{day:?}");
        }
        for (word, name) in [
            ("on", "predawn-stars"),
            ("twilight", "predawn-stars"),
            (" TWILIGHT ", "predawn-stars"),
            ("predawn-stars", "predawn-stars"),
            ("Predawn-Stars", "predawn-stars"),
            ("SUNRISE", "sunrise"),
            ("sunrise-west", "sunrise"),
            (" Sunrise-West ", "sunrise"),
            ("sunrise-east", "sunrise-east"),
            ("SUNRISE-EAST-LIT", "sunrise-east-lit"),
            ("palette", "palette"),
            (" predawn ", "predawn"),
            ("predawn-glow", "predawn-glow"),
            ("predawn-deep", "predawn-deep"),
            ("predawn-stars-east", "predawn-stars-east"),
        ] {
            assert_eq!(look.record_for(Some(word)).as_deref(), Some(name), "{word}");
            assert!(
                look.lender(&Parameters::default(), name).is_some(),
                "{name}"
            );
        }
        // Every proposal by its own name, and none twice.
        for proposal in &SIG1_TWILIGHTS {
            assert_eq!(
                look.record_for(Some(proposal.name)).as_deref(),
                Some(proposal.name)
            );
            assert_eq!(
                SIG1_TWILIGHTS
                    .iter()
                    .filter(|p| p.name == proposal.name || p.also.contains(&proposal.name))
                    .count(),
                1,
                "{}",
                proposal.name
            );
        }
        // The default is item 97's predawn-stars word for word; the sunrise
        // that was the default is item 88's, word for word, by name.
        assert_eq!(
            Some(&proposal("predawn-stars")),
            mercs_formats::skygnd::parse(PREDAWN_STARS_AS_SEEN.as_bytes()).get("predawn-stars")
        );
        assert_eq!(
            Some(&proposal("sunrise")),
            mercs_formats::skygnd::parse(SUNRISE_AS_SEEN.as_bytes()).get("sunrise")
        );
        // The east variants' first names are no proposal's now.
        assert_eq!(look.lender(&Parameters::default(), "sunrise-lit"), None);
        // No other scene, whatever the word.
        for scene in ["sig2scn1", "rog1scn1", "out4scn1", "bet1scn1"] {
            assert_eq!(look.for_scene(None, scene), None, "{scene}");
            assert_eq!(look.for_scene(Some("sunrise"), scene), None, "{scene}");
        }
        // Unset in Enhanced: laid and said, as the default.
        let shipped = mercs_formats::skygnd::parse(RECORDS);
        let mut parameters = shipped.clone();
        let lines = lay_borrowed(&mut parameters, "sig1scn1", false, |_| None);
        assert_eq!(lines.len(), 1, "{lines:?}");
        assert!(
            lines[0].starts_with(
                "MERCS_SIG1_TWILIGHT: sig1scn1 flown at twilight under the proposal predawn-stars ("
            ),
            "{}",
            lines[0]
        );
        assert!(lines[0].contains("twilight=1,1"), "{}", lines[0]);
        assert!(
            lines[0].ends_with(
                "its ground its own; the default since ADR 0306 (MERCS_SIG1_TWILIGHT=off flies it by day)"
            ),
            "{}",
            lines[0]
        );
        let sig1 = parameters.get("sig1").unwrap();
        assert_eq!(
            sig1.scene_lights(),
            proposal("predawn-stars").scene_lights()
        );
        // It asks for the twilight sky state (ADR 0307) at its own
        // strengths; in Classic nothing is laid, so nothing asks.
        assert_eq!(
            twilight_sky_for(&parameters, "sig1scn1"),
            Some(TwilightSky {
                stars: 1.0,
                glow: 1.0
            })
        );
        let mut classic = shipped.clone();
        lay_borrowed(&mut classic, "sig1scn1", true, |_| None);
        assert_eq!(twilight_sky_for(&classic, "sig1scn1"), None);
        assert_eq!(classic, shipped);
        // `on` and `twilight` lay the default and say so as unset does.
        for word in ["on", "twilight"] {
            let mut asked = shipped.clone();
            let asked_lines = lay_borrowed(&mut asked, "sig1scn1", false, |look| {
                (look.key == "sig1").then(|| word.to_owned())
            });
            assert_eq!((&asked_lines, &asked), (&lines, &parameters), "{word}");
        }
        // Explicitly off: said, nothing moved.
        for day in ["off", "day"] {
            let mut parameters = shipped.clone();
            let lines = lay_borrowed(&mut parameters, "sig1scn1", false, |look| {
                (look.key == "sig1").then(|| day.to_owned())
            });
            assert_eq!(
                lines,
                [format!(
                    "MERCS_SIG1_TWILIGHT={day}: sig1scn1 flown by day, under its own record"
                )]
            );
            assert_eq!(parameters, shipped);
        }
        // The sunrise that was the default, by its name and by its second
        // name: the same record, said not to be the default, and no
        // twilight sky state.
        let mut sunrise = shipped.clone();
        let sunrise_lines = lay_borrowed(&mut sunrise, "sig1scn1", false, |look| {
            (look.key == "sig1").then(|| "sunrise".to_owned())
        });
        assert_eq!(sunrise_lines.len(), 1, "{sunrise_lines:?}");
        assert!(
            sunrise_lines[0].contains("under the proposal sunrise (")
                && sunrise_lines[0].contains("the default is predawn-stars since ADR 0306"),
            "{}",
            sunrise_lines[0]
        );
        assert_eq!(
            sunrise.get("sig1").unwrap().scene_lights(),
            proposal("sunrise").scene_lights()
        );
        assert_eq!(twilight_sky_for(&sunrise, "sig1scn1"), None);
        let mut west = shipped.clone();
        let west_lines = lay_borrowed(&mut west, "sig1scn1", false, |look| {
            (look.key == "sig1").then(|| "sunrise-west".to_owned())
        });
        assert_eq!((&west_lines, &west), (&sunrise_lines, &sunrise));
        // Another proposal by name says it is not the default.
        let mut parameters = shipped.clone();
        let line = SIG1_TWILIGHT
            .lay(&mut parameters, "sig1scn1", Some("sunrise-east"))
            .expect("a line");
        assert!(
            line.contains("under the proposal sunrise-east (")
                && line.contains("the default is predawn-stars since ADR 0306"),
            "{line}"
        );
    }

    /// The default's sun, through [`source`]: under the horizon 4 degrees
    /// at sig1's own bearing, in the west (270 on the HUD's compass), its
    /// fill sig1's own; every colour, the fog and the sky item 88's
    /// `predawn`'s, with the twilight sky state's key at its own strengths.
    #[test]
    fn the_default_sun_stands_4_degrees_under_the_west() {
        let near = |a: f32, b: f32| (a - b).abs() < 0.1;
        let (_, [_, own_fill]) = mercs_formats::skygnd::parse(RECORDS)
            .get("sig1")
            .unwrap()
            .scene_lights()
            .unwrap();
        let default = proposal(SIG1_TWILIGHT.record);
        assert_eq!(default.mission, "predawn-stars");
        let (ambient, [key, fill]) = default.scene_lights().unwrap();
        let (b, e) = source(&key);
        assert!(near(b, 270.0) && near(e, -4.0), "the sun at {b} {e}");
        assert_eq!(fill.vector, own_fill.vector);
        let predawn = proposal("predawn");
        let (predawn_ambient, [predawn_key, predawn_fill]) = predawn.scene_lights().unwrap();
        assert_eq!(
            (ambient, key, fill),
            (predawn_ambient, predawn_key, predawn_fill)
        );
        assert_eq!(default.fog_colour(), predawn.fog_colour());
        assert_eq!(default.density(), predawn.density());
        assert_eq!(default.sky, predawn.sky);
        assert_eq!(default.sky_animation, predawn.sky_animation);
        assert_eq!(
            twilight_sky(&default),
            Some(TwilightSky {
                stars: 1.0,
                glow: 1.0
            })
        );
        assert!(!reads_night(&default));
    }

    /// Classic draws sig1 as the original does, the lever unset or set,
    /// and no dome is ever lent for a twilight; the nights' rows answer as
    /// before beside it.
    #[test]
    fn classic_keeps_sig1_by_day() {
        let shipped = mercs_formats::skygnd::parse(RECORDS);
        for word in [
            None,
            Some("off"),
            Some("predawn-stars"),
            Some("twilight"),
            Some("sunrise"),
            Some("sunrise-west"),
            Some("sunrise-east"),
            Some("sunrise-east-lit"),
            Some("on"),
        ] {
            let mut parameters = shipped.clone();
            let lines = lay_borrowed(&mut parameters, "sig1scn1", true, |look| {
                (look.key == "sig1")
                    .then_some(word)
                    .flatten()
                    .map(str::to_owned)
            });
            assert_eq!(parameters, shipped, "{word:?}");
            assert!(lines.len() <= 1, "{lines:?}");
            for line in &lines {
                assert!(
                    line.contains("Classic draws sig1scn1 as the original does"),
                    "{line}"
                );
            }
            assert_eq!(borrowed_for("sig1scn1", word), None, "{word:?}");
        }
        let mut parameters = shipped.clone();
        let lines = lay_borrowed(&mut parameters, "rog1scn1", true, |_| None);
        assert_eq!(lines.len(), 1, "{lines:?}");
        assert!(reads_night(parameters.get("rog1").unwrap()));
        assert_eq!(
            borrowed_for("rog1scn1", None).map(|(look, r)| (look.key, r)),
            Some(("rog1", "mcc2".to_owned()))
        );
    }

    /// The owner, 20 December, shown the west sun and the east: "Back to
    /// the west sun". The default's sun stands where sig1's own does, in
    /// the west (270 on the HUD's compass), 6 degrees up, its fill sig1's
    /// own; `sunrise-west` is the same record. The east variants stay by
    /// name: the sun at 90, 6 degrees up, the fill turned with it, every
    /// colour the default's; the lifted one more ambient and fill, and
    /// nothing else.
    #[test]
    fn the_sunrise_sun_stands_in_the_west() {
        let near = |a: f32, b: f32| (a - b).abs() < 0.1;
        let (_, [own_key, own_fill]) = mercs_formats::skygnd::parse(RECORDS)
            .get("sig1")
            .unwrap()
            .scene_lights()
            .unwrap();
        // sig1's own sun stands in the west, 45 degrees up; its fill
        // against it, from below the east.
        let (b, e) = source(&own_key);
        assert!(near(b, 270.0) && near(e, 45.0), "{b} {e}");
        let (b, e) = source(&own_fill);
        assert!(near(b, 90.0) && near(e, -45.0), "{b} {e}");

        let west = proposal("sunrise");
        let as_seen = mercs_formats::skygnd::parse(SUNRISE_AS_SEEN.as_bytes());
        assert_eq!(Some(&west), as_seen.get("sunrise"));
        assert_eq!(proposal("sunrise-west"), west);
        let (_, [key, fill]) = west.scene_lights().unwrap();
        let (b, e) = source(&key);
        assert!(near(b, 270.0) && near(e, 6.0), "the sun at {b} {e}");
        assert_eq!(fill.vector, own_fill.vector);

        let shown = mercs_formats::skygnd::parse(EAST_AS_SHOWN.as_bytes());
        let east = proposal("sunrise-east");
        assert_eq!(Some(&east), shown.get("sunrise-east"));
        let (ambient, [key, fill]) = east.scene_lights().unwrap();
        let (b, e) = source(&key);
        assert!(near(b, 90.0) && near(e, 6.0), "the sun at {b} {e}");
        let (b, e) = source(&fill);
        assert!(near(b, 270.0) && near(e, -45.0), "the fill at {b} {e}");
        // Everything but the two directions is the default's.
        let (west_ambient, [west_key, west_fill]) = west.scene_lights().unwrap();
        assert_eq!(ambient, west_ambient);
        assert_eq!(key.colour, west_key.colour);
        assert_eq!(fill.colour, west_fill.colour);
        assert_eq!(east.fog_colour(), west.fog_colour());
        assert_eq!(east.density(), west.density());
        assert_eq!(east.sky, west.sky);
        assert_eq!(east.sky_animation, west.sky_animation);

        let lit = proposal("sunrise-east-lit");
        assert_eq!(Some(&lit), shown.get("sunrise-east-lit"));
        let (lit_ambient, [lit_key, lit_fill]) = lit.scene_lights().unwrap();
        assert_eq!((lit_key, lit_fill.vector), (key, fill.vector));
        for c in 0..3 {
            assert!(lit_ambient[c] > ambient[c], "{lit_ambient:?}");
            assert!(lit_fill.colour[c] > fill.colour[c], "{:?}", lit_fill.colour);
        }
        assert_eq!(lit.fog_colour(), east.fog_colour());
        assert_eq!(lit.sky, east.sky);
        for name in ["sunrise", "sunrise-east", "sunrise-east-lit"] {
            assert!(!reads_night(&proposal(name)), "{name}");
        }
    }

    /// Each proposal lays its light, fog and sky over sig1 in Enhanced,
    /// reads as no night (the sun, not a moon; no stars, no lit windows),
    /// leaves sig1's ground and every other record as shipped.
    #[test]
    fn each_proposal_lays_over_sig1_in_enhanced_and_keeps_its_ground() {
        let shipped = mercs_formats::skygnd::parse(RECORDS);
        let own = shipped.get("sig1").unwrap().clone();
        for proposal in &SIG1_TWILIGHTS {
            let mut parameters = shipped.clone();
            let lines = lay_borrowed(&mut parameters, "sig1scn1", false, |look| {
                (look.key == "sig1").then(|| proposal.name.to_ascii_uppercase())
            });
            assert_eq!(lines.len(), 1, "{lines:?}");
            assert!(
                lines[0].starts_with(&format!(
                    "MERCS_SIG1_TWILIGHT: sig1scn1 flown at twilight under the proposal {}",
                    proposal.name
                )),
                "{}",
                lines[0]
            );
            assert!(lines[0].contains("ADR 0306"), "{}", lines[0]);
            let lent = proposal.parameters().expect("parses");
            let sig1 = parameters.get("sig1").unwrap();
            assert!(!reads_night(sig1), "{}", proposal.name);
            assert_eq!(sig1.mission, "sig1");
            assert_eq!(
                sig1.scene_lights(),
                lent.scene_lights(),
                "{}",
                proposal.name
            );
            assert_eq!(sig1.fog_colour(), lent.fog_colour(), "{}", proposal.name);
            assert_eq!(sig1.density(), own.density(), "{}", proposal.name);
            assert_eq!(sig1.sky, lent.sky, "{}", proposal.name);
            assert_eq!(sig1.sky_animation, own.sky_animation, "{}", proposal.name);
            assert_eq!(sig1.ground_extent(), own.ground_extent());
            for (key, value) in &own.other {
                if !NIGHT_KEYS.contains(&key.as_str()) {
                    assert_eq!(sig1.other.get(key), Some(value), "{key}");
                }
            }
            for key in ["rog1", "mcc2"] {
                assert_eq!(parameters.get(key), shipped.get(key), "{key}");
            }
            // The same word in Classic: nothing moves, and it says why.
            let mut parameters = shipped.clone();
            let lines = lay_borrowed(&mut parameters, "sig1scn1", true, |look| {
                (look.key == "sig1").then(|| proposal.name.to_owned())
            });
            assert_eq!(parameters, shipped);
            assert_eq!(lines.len(), 1, "{lines:?}");
            assert!(
                lines[0].contains("not applied, Classic draws sig1scn1 as the original does"),
                "{}",
                lines[0]
            );
            // On another scene it moves nothing there.
            let mut parameters = shipped.clone();
            let lines = lay_borrowed(&mut parameters, "rog1scn1", false, |look| {
                (look.key == "sig1").then(|| proposal.name.to_owned())
            });
            assert!(lines.iter().any(|l| l.contains("is not SIG1CAM1's scene")));
            assert_eq!(parameters.get("sig1"), shipped.get("sig1"));
        }
    }

    /// The proposals as documented: the sky and the sun where each says,
    /// and a name the table does not hold, or a shipped key, refused.
    #[test]
    fn the_proposals_are_the_documented_records() {
        let elevation = |name: &str| {
            let (_, [key, _]) = SIG1_TWILIGHT
                .lender(&Parameters::default(), name)
                .expect(name)
                .scene_lights()
                .unwrap();
            // The light travels along its vector; the sun stands against it.
            let [x, y, z] = key.vector.map(|c| -c);
            (y / (x * x + y * y + z * z).sqrt()).asin().to_degrees()
        };
        assert!((elevation("palette") - 45.0).abs() < 0.1);
        for name in [
            "sunrise",
            "sunrise-east",
            "sunrise-east-lit",
            "sunrise-west",
        ] {
            assert!((elevation(name) - 6.0).abs() < 0.1, "{name}");
        }
        assert!((elevation("predawn") + 4.0).abs() < 0.1);
        let sky = |name: &str| {
            SIG1_TWILIGHT
                .lender(&Parameters::default(), name)
                .and_then(|r| r.sky)
                .map(Sky::rgb)
        };
        // The dusk palette's sky fill, BROW0NDU entry 96, for two of them.
        assert_eq!(sky("palette"), Some([20, 49, 81]));
        for name in [
            "sunrise",
            "sunrise-east",
            "sunrise-east-lit",
            "sunrise-west",
        ] {
            assert_eq!(sky(name), Some([20, 49, 81]), "{name}");
        }
        assert_eq!(sky("predawn"), Some([10, 20, 45]));
        let shipped = mercs_formats::skygnd::parse(RECORDS);
        assert_eq!(SIG1_TWILIGHT.lender(&shipped, "mcc2"), None);
        assert_eq!(SIG1_TWILIGHT.lender(&shipped, "dusk"), None);
        let mut parameters = shipped.clone();
        let line = SIG1_TWILIGHT
            .lay(&mut parameters, "sig1scn1", Some("dusk"))
            .expect("a line");
        assert!(
            line.contains(
                "not applied, dusk names no proposed twilight (predawn-stars, sunrise, sunrise-east, sunrise-east-lit, palette, predawn, predawn-glow, predawn-deep, predawn-stars-east)"
            ),
            "{line}"
        );
        assert_eq!(parameters, shipped);
        // Each record is keyed by its proposal's name, so its line names it.
        for proposal in &SIG1_TWILIGHTS {
            let record = proposal.parameters().expect(proposal.name);
            assert_eq!(record.mission, proposal.name);
        }
    }

    /// The shipped file: sig1's record is the day the proposals replace,
    /// and laying each one moves no other record.
    #[test]
    #[ignore = "needs MERCS_PRJ and its sibling SKYGND.PAR"]
    fn each_proposal_lays_over_the_shipped_sig1_alone() {
        let archive = std::env::var("MERCS_PRJ").expect("MERCS_PRJ");
        let shipped = read_beside(Path::new(&archive));
        let own = shipped.get("sig1").expect("sig1's record").clone();
        assert!(!reads_night(&own));
        assert_eq!(own.fog_colour(), Some([250, 200, 150]));
        assert_eq!(background_for(&shipped, "sig1scn1"), [64, 64, 255, 255]);
        for proposal in &SIG1_TWILIGHTS {
            let mut parameters = shipped.clone();
            SIG1_TWILIGHT
                .lay_over(&mut parameters, "sig1scn1", proposal.name)
                .expect(proposal.name);
            let sig1 = parameters.get("sig1").unwrap();
            assert_eq!(sig1.ground_extent(), own.ground_extent());
            assert_eq!(sig1.fog_distance(), own.fog_distance());
            for record in &shipped.missions {
                if record.mission != "sig1" {
                    assert_eq!(parameters.get(&record.mission), Some(record));
                }
            }
        }
        // Unset (ADR 0306): the shipped sig1 under predawn-stars in
        // Enhanced, its sun under the horizon where the shipped record's
        // stands, in the west, asking for the twilight sky state; as
        // shipped in Classic.
        let mut parameters = shipped.clone();
        let lines = lay_borrowed(&mut parameters, "sig1scn1", false, |_| None);
        assert_eq!(lines.len(), 1, "{lines:?}");
        let default = proposal("predawn-stars");
        let sig1 = parameters.get("sig1").unwrap();
        assert_eq!(sig1.scene_lights(), default.scene_lights());
        assert_eq!(sig1.fog_colour(), default.fog_colour());
        let (_, [key, fill]) = sig1.scene_lights().unwrap();
        let (_, [own_key, own_fill]) = own.scene_lights().unwrap();
        assert_eq!(source(&key).0.round(), 270.0);
        assert_eq!(source(&key).1.round(), -4.0);
        assert_eq!(source(&own_key).0.round(), 270.0);
        assert_eq!(fill.vector, own_fill.vector);
        assert_eq!(background_for(&parameters, "sig1scn1"), [10, 20, 45, 255]);
        assert_eq!(sig1.ground_extent(), own.ground_extent());
        assert_eq!(
            twilight_sky_for(&parameters, "sig1scn1"),
            Some(TwilightSky {
                stars: 1.0,
                glow: 1.0
            })
        );
        let mut parameters = shipped.clone();
        lay_borrowed(&mut parameters, "sig1scn1", true, |_| None);
        assert_eq!(parameters, shipped);
        assert_eq!(twilight_sky_for(&parameters, "sig1scn1"), None);
    }
}

#[cfg(test)]
mod twilight_state_tests {
    //! ADR 0307: the twilight sky state, asked for by a record's
    //! [`TWILIGHT_KEY`] and by nothing else.
    use super::*;

    /// sig1's shipped 16-bit record and mcc2's night, word for word.
    const RECORDS: &[u8] = b"mission=sig1 globalintensity=60 tile_ground=15000 grounddelta=60 ground_max=160000 shadowtable=7 gclip=15000,500000,500000 amb=50,50,20 wa=255,255,200,D,-1,-1,0 wb=100,100,50,D,1,1,0 fog=250,200,150 density=8000,0,128000 sky=64,64,255 skyAnim=.01,.05\n\
mission=rog1 globalintensity=60 tile_ground=15000 grounddelta=60 ground_max=160000 shadowtable=7 gclip=5000,500000,500000 amb=30,30,35 wa=255,255,200,D,-1,-1,0 wb=155,155,155,D,1,1,0 fog=200,200,200 density=24000,0,128000 sky=64,64,255 skyAnim=.01,.05\n\
mission=mcc2 globalintensity=130 tile_ground=7000 grounddelta=10 ground_max=160000 shadowtable=15 gclip=1500,500000,500000 amb=10,10,10 wa=35,35,55,D,-1,-1,0 wb=0,0,30,D,1,1,0 fog=0,0,10 density=0,0,64000 sky=0,0,20 skyAnim=.01,.05\n";

    /// The key light's compass bearing (degrees clockwise of north, as the
    /// HUD's radar places a point) and elevation: it travels along its
    /// vector, the sun stands against it.
    fn sun_of(record: &MissionParameters) -> (f32, f32) {
        let (_, [key, _]) = record.scene_lights().expect("lights");
        let [x, y, z] = key.vector.map(|c| -c);
        let north = mercs_sim::movement::Vector3 {
            x: 0.0,
            y: 0.0,
            z: 1.0,
        };
        let (east, ahead) = crate::hud::radar_frame(north, x, z);
        (
            east.atan2(ahead).to_degrees().rem_euclid(360.0),
            (y / (x * x + y * y + z * z).sqrt()).asin().to_degrees(),
        )
    }

    fn proposal(name: &str) -> MissionParameters {
        SIG1_TWILIGHT
            .lender(&Parameters::default(), name)
            .unwrap_or_else(|| panic!("{name} is no proposal"))
    }

    /// The four proposals that ask for the state: `predawn`'s light, fog
    /// and sky with the key, each at its strengths, its sun's bearing and
    /// its depth; laid over sig1 in Enhanced, the record sig1 flies under
    /// asks for the state; under `predawn` itself it does not.
    #[test]
    fn the_predawn_twilights_ask_for_the_twilight_state() {
        let predawn = proposal("predawn");
        let (predawn_ambient, [predawn_key, predawn_fill]) = predawn.scene_lights().unwrap();
        let shipped = mercs_formats::skygnd::parse(RECORDS);
        for (name, stars, glow, bearing, elevation) in [
            ("predawn-stars", 1.0, 1.0, 270.0, -4.0),
            ("predawn-glow", 0.6, 1.8, 270.0, -4.0),
            ("predawn-deep", 1.0, 1.0, 270.0, -8.0),
            ("predawn-stars-east", 1.0, 1.0, 90.0, -4.0),
        ] {
            let record = proposal(name);
            assert_eq!(
                twilight_sky(&record),
                Some(TwilightSky { stars, glow }),
                "{name}"
            );
            assert!(!reads_night(&record), "{name}");
            let (b, e) = sun_of(&record);
            assert!(
                (b - bearing).abs() < 0.1 && (e - elevation).abs() < 0.1,
                "{name}: the sun at {b} {e}"
            );
            // Every colour, the fog and the sky are predawn's.
            let (ambient, [key, fill]) = record.scene_lights().unwrap();
            assert_eq!(ambient, predawn_ambient, "{name}");
            assert_eq!(key.colour, predawn_key.colour, "{name}");
            assert_eq!(fill.colour, predawn_fill.colour, "{name}");
            assert_eq!(record.fog_colour(), predawn.fog_colour(), "{name}");
            assert_eq!(record.density(), predawn.density(), "{name}");
            assert_eq!(record.sky, predawn.sky, "{name}");
            // Laid over sig1 by the lever's word in Enhanced.
            let mut parameters = shipped.clone();
            let lines = lay_borrowed(&mut parameters, "sig1scn1", false, |look| {
                (look.key == "sig1").then(|| name.to_owned())
            });
            assert_eq!(lines.len(), 1, "{lines:?}");
            assert!(
                lines[0].contains(&format!("{TWILIGHT_KEY}={stars},{glow}")),
                "{}",
                lines[0]
            );
            assert_eq!(
                twilight_sky_for(&parameters, "sig1scn1"),
                Some(TwilightSky { stars, glow }),
                "{name}"
            );
            // Not in Classic, and nowhere else.
            let mut parameters = shipped.clone();
            lay_borrowed(&mut parameters, "sig1scn1", true, |look| {
                (look.key == "sig1").then(|| name.to_owned())
            });
            assert_eq!(twilight_sky_for(&parameters, "sig1scn1"), None, "{name}");
            assert_eq!(parameters, shipped);
        }
        assert_eq!(twilight_sky(&predawn), None);
    }

    /// sig1's default in Enhanced (the owner, 21 December: "Use
    /// predawn-stars for sig1's default in Enhanced") is the state's one
    /// default user: unset, `on` and `twilight` ask for it at
    /// `predawn-stars`' strengths; Classic, which lays nothing, does not.
    #[test]
    fn sig1s_default_asks_for_the_twilight_state() {
        let shipped = mercs_formats::skygnd::parse(RECORDS);
        for word in [None, Some("on"), Some("twilight")] {
            let mut parameters = shipped.clone();
            let lines = lay_borrowed(&mut parameters, "sig1scn1", false, |look| {
                (look.key == "sig1")
                    .then_some(word)
                    .flatten()
                    .map(str::to_owned)
            });
            assert_eq!(lines.len(), 1, "{lines:?}");
            assert!(
                lines[0].contains("under the proposal predawn-stars (")
                    && lines[0].contains(&format!("{TWILIGHT_KEY}=1,1")),
                "{}",
                lines[0]
            );
            assert_eq!(
                twilight_sky_for(&parameters, "sig1scn1"),
                Some(TwilightSky {
                    stars: 1.0,
                    glow: 1.0
                }),
                "{word:?}"
            );
            let mut parameters = shipped.clone();
            lay_borrowed(&mut parameters, "sig1scn1", true, |look| {
                (look.key == "sig1")
                    .then_some(word)
                    .flatten()
                    .map(str::to_owned)
            });
            assert_eq!(twilight_sky_for(&parameters, "sig1scn1"), None, "{word:?}");
        }
        // No other row's default asks for it.
        for scene in ["rog1scn1", "out4scn1", "sig2scn1"] {
            let mut parameters = shipped.clone();
            lay_borrowed(&mut parameters, scene, false, |_| None);
            assert_eq!(twilight_sky_for(&parameters, scene), None, "{scene}");
        }
    }

    /// Nothing else asks for it: sig1 by day, under `sunrise` (the default
    /// before) and under `predawn`; rog1 at its night; a record whose light
    /// reads as night keeps the night's sky though it carries the key; and
    /// the key's value must be two numbers from 0 to the most.
    #[test]
    fn nothing_else_asks_for_the_twilight_state() {
        let shipped = mercs_formats::skygnd::parse(RECORDS);
        for word in [Some("off"), Some("day"), Some("sunrise"), Some("predawn")] {
            let mut parameters = shipped.clone();
            let lines = lay_borrowed(&mut parameters, "sig1scn1", false, |look| {
                (look.key == "sig1")
                    .then_some(word)
                    .flatten()
                    .map(str::to_owned)
            });
            assert_eq!(twilight_sky_for(&parameters, "sig1scn1"), None, "{word:?}");
            assert!(
                lines
                    .iter()
                    .all(|l| !l.contains(TWILIGHT_KEY) || l.contains("flown at twilight")),
                "{lines:?}"
            );
            assert!(
                parameters
                    .get("sig1")
                    .is_some_and(|r| !r.other.contains_key(TWILIGHT_KEY)),
                "{word:?}"
            );
        }
        let mut parameters = shipped.clone();
        lay_borrowed(&mut parameters, "rog1scn1", false, |_| None);
        assert!(reads_night(parameters.get("rog1").unwrap()));
        assert_eq!(twilight_sky_for(&parameters, "rog1scn1"), None);
        // A night with the key keeps the night's sky.
        let mut night = shipped.get("mcc2").unwrap().clone();
        night
            .other
            .insert(TWILIGHT_KEY.to_owned(), "1,1".to_owned());
        assert_eq!(twilight_sky(&night), None);
        // The value: two numbers from 0 to the most, or nothing.
        let mut day = shipped.get("sig1").unwrap().clone();
        for (value, read) in [
            ("1,1", Some((1.0, 1.0))),
            (" 0.5 , 2 ", Some((0.5, 2.0))),
            ("0,0", Some((0.0, 0.0))),
            ("4,4", Some((4.0, 4.0))),
            ("1", None),
            ("1,1,1", None),
            ("a,1", None),
            ("-1,1", None),
            ("1,4.5", None),
            ("NaN,1", None),
            ("inf,1", None),
            ("", None),
        ] {
            day.other.insert(TWILIGHT_KEY.to_owned(), value.to_owned());
            assert_eq!(
                twilight_sky(&day),
                read.map(|(stars, glow)| TwilightSky { stars, glow }),
                "{value:?}"
            );
        }
    }

    /// The shipped file: no record carries the key, whatever its light.
    /// sig1's default asks for the state only through `predawn-stars`, a
    /// proposal's record laid over the shipped one in Enhanced
    /// ([`SIG1_TWILIGHT`]); no shipped record asks for it.
    #[test]
    #[ignore = "needs MERCS_PRJ and its sibling SKYGND.PAR"]
    fn no_shipped_record_asks_for_the_twilight_state() {
        let archive = std::env::var("MERCS_PRJ").expect("MERCS_PRJ");
        let shipped = read_beside(Path::new(&archive));
        assert!(shipped.missions.len() > 90, "{}", shipped.missions.len());
        for record in &shipped.missions {
            assert!(
                !record.other.contains_key(TWILIGHT_KEY),
                "{}",
                record.mission
            );
            assert_eq!(twilight_sky(record), None, "{}", record.mission);
        }
    }
}

#[cfg(test)]
mod night_census_tests {
    use super::*;

    /// The dome a scene draws, channel by channel: the `CEL` symbol its own
    /// registry binds there and the image's mean colour (opaque texels), or
    /// `-` where the channel is set aside for want of an image.
    fn dome_of(archive: &[u8], scene: &str) -> Vec<(u16, String)> {
        use mercs_assets::{face_images, mission_runtime as assembly};
        let resources = assembly::bwd_resources(archive);
        let closure = assembly::closure_of(&resources, scene);
        let world = crate::world::assemble(archive, &closure);
        let bindings = face_images::bind(archive, &face_images::registry_from_closure(&closure));
        let names: std::collections::HashMap<u16, String> =
            mercs_formats::prj_directory::parse_group(archive, "CEL")
                .map(|group| {
                    group
                        .symbols
                        .iter()
                        .map(|s| (s.resource_id, s.name.clone()))
                        .collect()
                })
                .unwrap_or_default();
        let mut channels: Vec<u16> = world
            .backdrop_faces
            .iter()
            .filter(|f| f.image.is_some())
            .map(|f| f.channel)
            .chain(world.backdrop_omitted.iter().map(|(_, f)| f.channel))
            .collect();
        channels.sort_unstable();
        channels.dedup();
        channels
            .into_iter()
            .map(|channel| {
                let said = bindings
                    .resolve_registry_id(channel)
                    .ok()
                    .and_then(|slot| bindings.images().get(slot))
                    .map_or("-".to_owned(), |image| {
                        let name = names
                            .get(&image.image_id)
                            .cloned()
                            .unwrap_or_else(|| format!("CEL{}", image.image_id));
                        let mean = Texture::from_decoded(&image.decoded).map(|t| {
                            let opaque: Vec<_> = t.texels.iter().filter(|p| p[3] > 0).collect();
                            let n = opaque.len().max(1) as u64;
                            let sum =
                                |c: usize| opaque.iter().map(|p| u64::from(p[c])).sum::<u64>() / n;
                            format!(
                                "{} {}x{} rgb {},{},{} opaque {}%",
                                name,
                                t.width,
                                t.height,
                                sum(0),
                                sum(1),
                                sum(2),
                                opaque.len() * 100 / t.texels.len().max(1)
                            )
                        });
                        mean.unwrap_or(name)
                    });
                (channel, said)
            })
            .collect()
    }

    /// Each bound channel's coverage mask (alpha above zero), by channel.
    fn masks_of(archive: &[u8], scene: &str) -> std::collections::HashMap<u16, Vec<bool>> {
        let mut masks = std::collections::HashMap::new();
        let Some(mut images) = dome_images_of(archive, scene) else {
            return masks;
        };
        for channel in [0x15D, 0x16C, 0x16D, 0x17C, 0x17D, 0x18C, 0x18D] {
            if let Some(t) = images(channel) {
                masks.insert(channel, t.texels.iter().map(|p| p[3] > 0).collect());
            }
        }
        masks
    }

    /// **The measurement behind out4's night** (item 86): out4's dome and
    /// every scene the shipped 16-bit file flies at night, side by side,
    /// with the record keys a night lends and the ones it leaves.
    #[test]
    #[ignore = "needs MERCS_PRJ and its sibling SKYGND.PAR"]
    fn the_night_candidates_for_out4() {
        let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ");
        let archive = std::fs::read(&path).unwrap();
        let shipped = read_beside(Path::new(&path));
        let out4 = dome_of(&archive, "out4scn1");
        for key in [
            "out4", "rog1", "out3", "gra2", "gra5", "mcc2", "bet2", "bet4", "sol3", "tra3",
        ] {
            let record = shipped.get(key).expect(key);
            println!(
                "{key}: night {} sky {:?} {}",
                reads_night(record),
                record.sky.map(Sky::rgb),
                [
                    "globalintensity",
                    "shadowtable",
                    "gclip",
                    "amb",
                    "wa",
                    "wb",
                    "fog",
                    "density"
                ]
                .iter()
                .map(|k| format!("{k}={}", record.other.get(*k).map_or("-", String::as_str)))
                .collect::<Vec<_>>()
                .join(" ")
            );
            let dome = dome_of(&archive, &night_scene(key));
            let shared = dome
                .iter()
                .filter(|(c, _)| out4.iter().any(|(o, _)| o == c))
                .count();
            println!(
                "  dome: {} channels, {shared} of out4's {}",
                dome.len(),
                out4.len()
            );
            let masks = masks_of(&archive, &night_scene(key));
            let own = masks_of(&archive, "out4scn1");
            for (channel, said) in dome {
                // The share of texels whose coverage (alpha above zero)
                // agrees with out4's image on the channel: 100 is out4's
                // own outline.
                let agree = match (masks.get(&channel), own.get(&channel)) {
                    (Some(a), Some(b)) if a.len() == b.len() => format!(
                        ", outline {}% out4's",
                        a.iter().zip(b).filter(|(x, y)| x == y).count() * 100 / a.len().max(1)
                    ),
                    _ => String::new(),
                };
                println!("    {channel:#x}: {said}{agree}");
            }
        }
    }
}
