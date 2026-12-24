//! **Remade Mechs in a mission** (ADR 0043, build order step 4): which
//! chassis have a package, what each actor wears, and where each of its parts
//! is this frame. The device side is `crate::hardware::remade`.
//!
//! **Drawing only.** The simulation keeps the archive's rig, and so does
//! everything here that the simulation reads: this module is handed the same
//! channels the archive's pose is composed from and composes them again
//! about the remade hinges, [`mercs_assets::pose::compose_about`]. Every
//! node's pivot is the remade rig's (the package's for a moved node,
//! `node_origin` for the rest), so which level `node_worlds` kept does not
//! matter; the frames' axes, which the walk data is authored in, are the
//! archive's.
//!
//! **What an actor wears** (sections 6, 7, 9): the player's company wears its
//! livery, roughriders with its number by default, and the company's insignia
//! or crest; an AI Mech takes its team's scheme from the mission's `CAMO`
//! table through `schemes.json`'s mapping, its place in its group as its
//! number, and its team's insignia, the owner's redrawn one where it is
//! committed.
use crate::hardware::remade as device;
use crate::remake;
use mercs_assets::chassis_model::ChassisModel;
use mercs_assets::pose::{self, Channel, Pose};
use mercs_render::raster::Face;
use mercs_render::texture::Texture;
use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;

/// The team insignia's registry names, `0x13F + team` (the camouflage remap's
/// `0x3F + team`): what a redrawn one is filed under.
const TEAM_INSIGNIA: [&str; 8] = [
    "THFEDCOM", "THDRACON", "THFREERL", "THCLWOLF", "THCLSJAG", "THCLBEAR", "THHANSON", "THPIRAT1",
];
/// `camo_preview.py`'s reflected ground: its shade, and how much of its own
/// hue it keeps.
const GROUND_SHADE: f32 = 0.45;
const GROUND_HUE: f32 = 0.5;
/// How much of each foot part's height counts as its sole, for the contact
/// lift: the lowest points are all a lift can stand on.
const SOLE_SHARE: f32 = 0.15;

/// **The glass's strength in a mission**: its reflection at half the
/// reference's (the owner's choice, 2026-09-26, from 1, 0.7 and 0.5 in four
/// skies). The reference was judged beside armour under a bright studio
/// light; a mission's armour is darker, and the full reflection read pale
/// beside it.
const GLASS_STRENGTH: f32 = 0.5;

/// **How much of the brightness a windscreen coating takes it gives back**,
/// against the clear coating's (the owner's note, 2026-09-26: gold and
/// emerald read nearly black under a blue sky). 0 is the coating as
/// authored.
const VISOR_KEEP: f32 = 1.0;

/// **How far the battle wear is lifted toward the clean paint** in a
/// mission (the owner's note, 2026-09-26: the bay's wear is too dark at its
/// extremes on a wreck). 0 is the bay's.
const WEAR_LIFT: f32 = 0.35;

/// The anchors a section's sparks and flames come from, spread over it.
const ANCHORS_A_SECTION: usize = 5;

/// `MERCS_REMAKE_LIGHT=classic` lights a remade Mech by the recovered law's
/// `abs`; the default clamps at the terminator. `MERCS_REMAKE_HIGHLIGHT` is the
/// sun's highlight off the paint, 1 by default and 0 for none;
/// `MERCS_REMAKE_GLASS` the glass's strength, GLASS_STRENGTH by default and 1
/// the reference's. The look's levers (ADR 0043, step 4); and step 5's:
/// `MERCS_REMAKE_VISOR_KEEP` (VISOR_KEEP), `MERCS_REMAKE_WEAR_LIFT`
/// (WEAR_LIFT), and `MERCS_REMAKE_DAMAGE_DETAIL=off` for the bay's wear alone.
pub fn look_from_env() -> device::Look {
    let lever = |name: &str, default: f32| {
        std::env::var(name)
            .ok()
            .and_then(|v| v.trim().parse().ok())
            .filter(|v: &f32| v.is_finite())
            .unwrap_or(default)
            .clamp(0.0, 1.0)
    };
    device::Look {
        visor_keep: lever("MERCS_REMAKE_VISOR_KEEP", VISOR_KEEP),
        wear_lift: lever("MERCS_REMAKE_WEAR_LIFT", WEAR_LIFT),
        detail: !std::env::var("MERCS_REMAKE_DAMAGE_DETAIL").is_ok_and(|v| v.trim() == "off"),
        recovered_law: std::env::var("MERCS_REMAKE_LIGHT")
            .is_ok_and(|v| v.eq_ignore_ascii_case("classic")),
        highlight: std::env::var("MERCS_REMAKE_HIGHLIGHT")
            .ok()
            .and_then(|v| v.trim().parse().ok())
            .filter(|v: &f32| v.is_finite())
            .unwrap_or(1.0)
            .clamp(0.0, 4.0),
        glass: std::env::var("MERCS_REMAKE_GLASS")
            .ok()
            .and_then(|v| v.trim().parse().ok())
            .filter(|v: &f32| v.is_finite())
            .unwrap_or(GLASS_STRENGTH)
            .clamp(0.0, 4.0),
    }
}

/// **The cockpit interior's light** (ADR 0044, step 4), its levers:
/// `MERCS_COCKPIT_AMBIENT_SHUT` and `MERCS_COCKPIT_AMBIENT_OPEN`, how much of
/// the mission's ambient reaches a surface that sees none of the sky and
/// one that sees it all (COCKPIT_AMBIENT), `MERCS_COCKPIT_HIGHLIGHT`, the
/// sun's highlight (the remade Mechs' by default), and
/// `MERCS_COCKPIT_POINT_LIGHTS`, the share of the mission's point lights it
/// takes (1, as the world does; 0 for none, as before they reached it), and
/// `MERCS_COCKPIT_BOUNCE`, the share of a point light the pilot sees through
/// the canopy that lights the whole interior, as its bounce (COCKPIT_BOUNCE),
/// and `MERCS_COCKPIT_PRACTICALS`, the share of its lit faces' light it
/// takes (1 as their strengths give; one number, or night and day).
pub fn interior_light_from_env() -> crate::hardware::interior::Light {
    let lever = |name: &str, default: f32| {
        std::env::var(name)
            .ok()
            .and_then(|v| v.trim().parse().ok())
            .filter(|v: &f32| v.is_finite())
            .unwrap_or(default)
            .clamp(0.0, 4.0)
    };
    crate::hardware::interior::Light {
        ambient_shut: lever("MERCS_COCKPIT_AMBIENT_SHUT", COCKPIT_AMBIENT[0]),
        ambient_open: lever("MERCS_COCKPIT_AMBIENT_OPEN", COCKPIT_AMBIENT[1]),
        highlight: lever("MERCS_COCKPIT_HIGHLIGHT", look_from_env().highlight),
        points: lever("MERCS_COCKPIT_POINT_LIGHTS", 1.0),
        bounce: lever("MERCS_COCKPIT_BOUNCE", COCKPIT_BOUNCE),
        // `MERCS_COCKPIT_OUTSIDE`: how bright it is outside, 0 to 1, in place
        // of the mission's sky.
        outside: std::env::var("MERCS_COCKPIT_OUTSIDE")
            .ok()
            .and_then(|v| v.trim().parse::<f32>().ok())
            .filter(|v| v.is_finite())
            .map(|v| v.clamp(0.0, 1.0)),
        practicals: {
            // `MERCS_COCKPIT_PRACTICALS=<both>` or `<night>,<day>`.
            let given: Vec<f32> = std::env::var("MERCS_COCKPIT_PRACTICALS")
                .ok()
                .map(|v| {
                    v.split(',')
                        .filter_map(|p| p.trim().parse::<f32>().ok())
                        .filter(|v| v.is_finite())
                        .map(|v| v.clamp(0.0, 1000.0))
                        .collect()
                })
                .unwrap_or_default();
            match given[..] {
                [both] => [both, both],
                [night, day, ..] => [night, day],
                [] => COCKPIT_PRACTICALS,
            }
        },
        glow: std::env::var("MERCS_COCKPIT_GLOW")
            .ok()
            .and_then(|v| v.trim().parse::<f32>().ok())
            .filter(|v| v.is_finite())
            .map_or(COCKPIT_GLOW, |v| v.clamp(0.0, 100.0)),
        // The mission's own authored light; a night arena's sky sets the
        // night arena's in its place (`Mission::upload`, E8b).
        scene: None,
        // `MERCS_COCKPIT_SUN_SHADOW=off`: the sun by the baked sky, as
        // before its shadow.
        sun_shadow: !std::env::var("MERCS_COCKPIT_SUN_SHADOW").is_ok_and(|v| v == "off"),
        placed: std::env::var("MERCS_COCKPIT_PLACED")
            .ok()
            .and_then(|v| v.trim().parse::<f32>().ok())
            .filter(|v| v.is_finite())
            .map_or(1.0, |v| v.clamp(0.0, 100.0)),
        // `MERCS_COCKPIT_LIGHT_VIEW=shadows|cosine`: the point lights' reach
        // drawn in place of the surface, to check the shadows; `work` the
        // shader's work at each fragment, for counting (K7).
        light_view: match std::env::var("MERCS_COCKPIT_LIGHT_VIEW").as_deref() {
            Ok("shadows") => 1,
            Ok("cosine") => 2,
            Ok("lookup") => 3,
            Ok("sun") => 4,
            Ok("work") => 5,
            _ => 0,
        },
    }
}

/// **How much its lit faces light the interior**, against their strengths
/// and areas as authored. Those were set for how a lamp or a screen looks
/// in the kit's renders, not for what it lights: a display gives about a
/// hundredth of full intensity ten units off, and at 1 the night cockpit
/// did not change (0.01% of pixels). 48 first, from 0, 16, 48 and 128 at
/// night on `tra3scn1` (`imports/remake/catapult/cockpit-inside2/`); then
/// **24 under a night sky and 32 under a day's**, the owner's picks from 16,
/// 24, 32 and 48 night and day (`cockpit-inside8/`), blended by how bright
/// it is outside (`hardware::interior::outside_level`).
pub const COCKPIT_PRACTICALS: [f32; 2] = [24.0, 32.0];

/// How strongly the lit faces glow round them (`MERCS_COCKPIT_GLOW`, 0 for
/// none), a first cut to iterate on once the displays carry the game's UI.
pub const COCKPIT_GLOW: f32 = 1.0;

/// The share of a point light the pilot sees that bounces through the whole
/// interior: none until the owner has chosen from the sheet.
pub const COCKPIT_BOUNCE: f32 = 0.0;

/// The share of the mission's ambient the interior takes, where it sees
/// none of the sky and where it sees it all. First chosen from four pairs on
/// `tra1scn1` (2.4 and 3.6, `imports/remake/catapult/cockpit-game3/`), the
/// nearest the approved preview, where it sat against the clamp and an
/// explosion had nothing left to add; **halved at the owner's call**
/// (2026-09-28, `cockpit-light7/`, "much better"), so the lamps and screens
/// stand out and the explosions land. The glow is not scaled by it.
pub const COCKPIT_AMBIENT: [f32; 2] = [1.2, 1.8];

/// `MERCS_COCKPIT_INTERIOR=off` keeps the archive's shell in the cockpit
/// even where the player's chassis has an interior.
pub fn interior_enabled() -> bool {
    !std::env::var("MERCS_COCKPIT_INTERIOR").is_ok_and(|v| v.trim().eq_ignore_ascii_case("off"))
}

/// `MERCS_REMADE_CULL=off|on`: whether a view leaves out a remade Mech whose
/// reach (`modern_shadows::MECH_REACH` about its position) lies wholly
/// behind the view or past one of its sides (L13, the reach census: the
/// device was handed every remade Mech's 40,000 triangles in every view,
/// seen or not). On by default; `off` is the control. The shadow cascades
/// keep their own cull.
pub const VIEW_CULL_LEVER: &str = "MERCS_REMADE_CULL";

/// Whether [`VIEW_CULL_LEVER`] leaves an unseen remade Mech out of a view.
#[must_use]
pub fn view_culled() -> bool {
    view_culled_from(std::env::var(VIEW_CULL_LEVER).ok().as_deref())
}

/// [`view_culled`] for a lever's word: anything but `off` culls.
#[must_use]
pub fn view_culled_from(value: Option<&str>) -> bool {
    !value.is_some_and(|v| v.trim().eq_ignore_ascii_case("off"))
}

/// `MERCS_REMAKE_TEXTURES=full` draws the packages' maps at their own size,
/// or the Graphics page's *Remade Mech textures*; the default is 1024²
/// (section 12).
pub fn full_size_from_env() -> bool {
    crate::graphics_settings::full_mech_textures()
}

/// A remade chassis's hinges and soles, as [`Mission::gait_hinges`] gives
/// them: each node's remade place by rebased key, and the soles by archive
/// part index.
pub type Hinges<'a> = (&'a BTreeMap<i32, [f32; 3]>, &'a [(usize, [f32; 3])]);

/// **What poses a remade Mech** this frame.
#[derive(Clone, Copy, Debug)]
pub enum Posing<'a> {
    /// The recovered gait (`RULE` 83's Recovered): the channels composed
    /// about the remade hinges and stood on the remade soles, as before.
    Channels(Option<&'a [Channel]>),
    /// The planted gait (`RULE` 83's Planted, `crate::mech_gait`): its pose,
    /// solved about the remade hinges onto the remade soles, whose body
    /// height is already in it, so no contact lift is added.
    Planted(&'a Pose),
}

/// One remade chassis in this mission.
struct Chassis {
    package: Arc<remake::Package>,
    /// Its model's index on the device.
    model: u32,
    /// **Its dark face's** (`remake::Package::albedo_dark`): the same
    /// model with that albedo, a device index after every chassis's own,
    /// drawn under a scheme marked `remake::Scheme::dark_face`.
    model_dark: Option<u32>,
    /// Each node's remade place.
    pivots: BTreeMap<i32, [f32; 3]>,
    /// The soles: points low on each foot part, by archive part index.
    soles: Vec<(usize, [f32; 3])>,
    /// The glass's top at rest, and the Mech's height, for the brow.
    glass_top: f32,
    height: f32,
    /// Where the bay's model space is centred (`shell_model`'s
    /// `upload_remade`), for the battle wear's scorch: the package's middle
    /// across and the soles, in the shader's `hull` order.
    hull: [f32; 3],
    /// **The body about the cockpit's eye** (G7, [`Mission::body_reach`]):
    /// its vertices at rest, each as how far it stands from the eye across
    /// (in steps of [`REACH_STEP`], rounded up) against the highest and the
    /// lowest it stands above the eye at that distance. Empty where the
    /// chassis authors no eye.
    profile: Vec<[f32; 2]>,
    /// **Each part's sphere at rest** (ADR 0148), by the package's slot, in
    /// the mission's axes: the middle of its vertices' box and the farthest
    /// of them from it. `None` for a part with no vertices.
    spheres: Vec<Option<([f32; 3], f32)>>,
    /// **Each part's triangles in a tree** (ADR 0239's fourth part, a hit
    /// drawn on the hull, [`crate::debris::hull`]), by the package's slot,
    /// in the mission's axes as [`Self::spheres`]; `None` for a cockpit
    /// variant (the outside never draws it) or a part with no triangles.
    /// Empty under `MERCS_IMPACT_HULL=off`.
    trees: Vec<Option<crate::debris::hull::Tree>>,
    /// The archive's part names, by archive part index: what a `lights`
    /// block names a part by (ADR 0261).
    part_names: Vec<String>,
    /// **An archive chassis in the remade paint** (ADR 0265,
    /// `MERCS_ARCHIVE_PAINT=projection`): its package made from its own
    /// faces (`crate::archive_paint::package`), drawn by `fs_archive`.
    archive: bool,
}

impl Chassis {
    /// Whether a draw of device model `model` is this chassis: its own
    /// model or its dark face's.
    fn draws_model(&self, model: u32) -> bool {
        self.model == model || self.model_dark == Some(model)
    }
}

/// [`Chassis::trees`]: each part's triangles, turned to the mission's axes
/// as [`model_of`] turns them, in a tree.
fn part_trees(package: &remake::Package) -> Vec<Option<crate::debris::hull::Tree>> {
    package
        .parts
        .iter()
        .map(|part| {
            let tree = crate::debris::hull::Tree::of_mesh(&part.positions, &part.indices, |p| {
                [-p[0], p[1], -p[2]]
            });
            (!part.cockpit && !tree.is_empty()).then_some(tree)
        })
        .collect()
}

/// [`Chassis::spheres`]: each part's rest vertices, turned to the
/// mission's axes as [`model_of`] turns them, bounded.
fn part_spheres(package: &remake::Package) -> Vec<Option<([f32; 3], f32)>> {
    package
        .parts
        .iter()
        .map(|part| {
            let rest = part.positions.iter().map(|p| [-p[0], p[1], -p[2]]);
            let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
            for p in rest.clone() {
                for k in 0..3 {
                    lo[k] = lo[k].min(p[k]);
                    hi[k] = hi[k].max(p[k]);
                }
            }
            if part.positions.is_empty() {
                return None;
            }
            let middle: [f32; 3] = std::array::from_fn(|k| (lo[k] + hi[k]) * 0.5);
            let radius = rest
                .map(|p| {
                    (0..3)
                        .map(|k| (p[k] - middle[k]).powi(2))
                        .sum::<f32>()
                        .sqrt()
                })
                .fold(0.0f32, f32::max);
            Some((middle, radius))
        })
        .collect()
}

/// **A package's faces at rest in the archive model's axes** (`+Y` up,
/// facing `+Z`, `+X` its left), each with its archive part's section, the
/// centre torso's where the part has none. The package's points are held
/// turned half round from those, so each is turned back, as [`part_spheres`]
/// turns them. The cockpit's own cut of a part is left out.
pub(crate) fn faces(package: &remake::Package) -> Vec<([[f32; 3]; 3], u8)> {
    const CENTRE_TORSO: u8 = 2;
    package
        .parts
        .iter()
        .filter(|part| !part.cockpit)
        .flat_map(|part| {
            let section = part.section.unwrap_or(CENTRE_TORSO);
            part.indices.chunks_exact(3).map(move |t| {
                let corner = |i: u32| {
                    let [x, y, z] = part.positions[i as usize];
                    [-x, y, -z]
                };
                ([corner(t[0]), corner(t[1]), corner(t[2])], section)
            })
        })
        .collect()
}

/// The steps the body's profile about the eye is kept in, world units.
const REACH_STEP: f32 = 10.0;

/// **The body's profile about the eye** ([`Chassis::profile`]): every
/// part's vertices at rest (the package's axes turned to the rig's, as the
/// soles are), each by its distance from `eye` across, rounded up to a
/// [`REACH_STEP`], keeping the highest and the lowest above the eye in each.
fn body_profile(package: &remake::Package, eye: [f32; 3]) -> Vec<[f32; 2]> {
    let mut profile: Vec<[f32; 2]> = Vec::new();
    for p in package
        .parts
        .iter()
        .filter(|part| !part.cockpit)
        .flat_map(|part| &part.positions)
    {
        let rest = [-p[0], p[1], -p[2]];
        let across = (rest[0] - eye[0]).hypot(rest[2] - eye[2]);
        let above = rest[1] - eye[1];
        let step = (across / REACH_STEP).ceil().max(0.0) as usize;
        if profile.len() <= step {
            profile.resize(step + 1, [f32::MIN, f32::MAX]);
        }
        let [high, low] = &mut profile[step];
        *high = high.max(above);
        *low = low.min(above);
    }
    profile
}

/// **The battle wear a damage level wears**, 0 to 1: the level over the 15
/// the original's scale ends at. The bay's wear is its own measure of the
/// points lost; a mission has the level, which the archive's faces are
/// shaded by.
#[must_use]
pub fn wear_of(levels: &[u8]) -> [f32; 8] {
    std::array::from_fn(|s| f32::from(levels.get(s).copied().unwrap_or(0).min(15)) / 15.0)
}

/// **A wreck, and a part torn off**: every section at its worst (the owner's
/// answer 5, ADR 0043 section 11).
pub const WORST: [f32; 8] = [1.0; 8];

/// What an actor wears: a scheme by name, a number, and an insignia by the
/// device's index.
pub struct Dress {
    pub scheme: String,
    pub number: Option<u8>,
    pub insignia: Option<u32>,
    /// The windscreen's coating, by name (`assets/remake/visors.json`);
    /// `None` its chassis's default (`remake::default_visor_for`, the
    /// Atlas's dark glass), filled in where the chassis is drawn.
    pub visor: Option<String>,
}

/// One remade Mech this frame: its model, its insignia, where it stands, and
/// each part's transform about that point (world axes), by the package's
/// part order; `None` leaves a part out.
pub struct Draw {
    pub model: u32,
    pub image: Option<u32>,
    pub position: [f64; 3],
    pub parts: Vec<Option<[[f64; 4]; 3]>>,
    pub constants: Vec<[f32; 4]>,
    /// The slots of the cockpit variants drawn (`remake::Part::cockpit`):
    /// the cockpit's pass draws them, in its own slice of the depth range
    /// with the interior they were cut for, and the world's leaves them out.
    pub cockpit: Vec<usize>,
    /// **How far round `position` the model reaches**: what the view and
    /// the shadows' cascades cull it by. A Mech's is
    /// `modern_shadows::MECH_REACH`; a remade static's its own
    /// (`crate::remade_statics`, a 139 m DropShip's 98 m).
    pub reach: f64,
    /// **How hot it looks** (ADR 0233, `hardware::mech_glow::heat_ramp`),
    /// 0 to 1, for its shimmer; 0 unless a lever reads the heat.
    pub heat: f32,
    /// **Its hot gun barrels' tips** in the world, each with its heat
    /// ([`Mission::move_barrels`]), for the haze round them.
    pub muzzles: Vec<([f64; 3], f32)>,
}

impl Draw {
    /// **Its height**, world units (the livery's `fit` row, the last but
    /// one: the glass's top, then the height); 0 where it has none.
    #[must_use]
    pub fn height(&self) -> f32 {
        self.constants
            .get(device::LIVERY - 2)
            .map_or(0.0, |row| row[3])
    }

    /// **Its own light's row** (ADR 0233, `hardware::mech_glow::row`): the
    /// constants' last.
    pub fn glow(&mut self, row: [f32; 4]) {
        if let Some(glow) = self.constants.get_mut(device::GLOW) {
            *glow = row;
        }
    }
}

/// What `build_mission` hands [`Mission::load`].
pub struct Sources<'a> {
    pub bytes: &'a [u8],
    pub models: &'a HashMap<String, ChassisModel>,
    pub images: &'a [Texture],
    pub team_faces: &'a HashMap<String, BTreeMap<u32, Vec<Face>>>,
    /// Each chassis's faces as the archive binds them, in its model's face
    /// order: what an archive Mech's paint (ADR 0265) takes its colours from.
    pub faces: &'a HashMap<String, Vec<Face>>,
    /// The company crest's image, where the career has one.
    pub crest: Option<usize>,
    /// Each team the mission fields, and the original scheme its `CAMO`
    /// table gives it.
    pub teams: Vec<(u32, u8)>,
    pub background: [u8; 4],
    pub ground: Option<usize>,
    pub sheet: Option<usize>,
    /// **Under a night arena's sky** (E8b, `sky_arena::SkyLight`): the
    /// light the cockpit takes in place of the mission's authored one; its
    /// daylight then goes by the sky alone, not the fog.
    pub cockpit_night: Option<mercs_render::scene_light::SceneLight>,
}

/// The mission's remade Mechs.
pub struct Mission {
    chassis: BTreeMap<String, Chassis>,
    team_schemes: BTreeMap<u32, u8>,
    /// Where each team's insignia came from, for the review: its registry
    /// name, and whether the owner's redrawn one or the archive's.
    pub insignia_source: BTreeMap<u32, String>,
    insignia: Vec<image::RgbaImage>,
    company_insignia: Option<u32>,
    team_insignia: BTreeMap<u32, u32>,
    sky: device::Sky,
    sheet: Option<image::RgbaImage>,
    /// The trial's look, which the review changes between frames.
    pub look: device::Look,
    /// What the player's own Mech wears, from the launch; the company's
    /// default without one.
    pub player: Option<(String, u8)>,
    /// The player's own windscreen coating, from the launch; the default
    /// without one.
    pub player_visor: Option<String>,
    /// Each lance mate's livery from the launch, by the actor it was spawned
    /// as: its scheme, its number and its coating.
    pub lance: BTreeMap<usize, (String, u8, Option<String>)>,
    /// **Each net game pilot's design's livery** (protocol 31, ADR 0287),
    /// by the actor he flies: what the server told his design wears, worn
    /// whatever his side, with his side's insignia.
    pub pilots: BTreeMap<usize, (String, u8, Option<String>)>,
    /// The player's cockpit interior, where there is one ([`Mission::with_cockpit`]).
    cockpit: Option<Arc<crate::remake_cockpit::Interior>>,
    /// The cockpit's light under a night arena's sky ([`Sources::cockpit_night`]).
    cockpit_night: Option<mercs_render::scene_light::SceneLight>,
    /// The mission's remade statics ([`Mission::with_statics`]): held after
    /// the chassis's models, their palettes after the dark faces.
    statics: crate::remade_statics::Statics,
}

fn linear(c: u8) -> f32 {
    let c = f32::from(c) / 255.;
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

fn lin3(c: [u8; 3]) -> [f32; 3] {
    c.map(linear)
}

fn rgba(texture: &Texture) -> Option<image::RgbaImage> {
    image::RgbaImage::from_raw(
        u32::from(texture.width),
        u32::from(texture.height),
        texture.texels.as_flattened().to_vec(),
    )
}

/// **The device model a dress draws**: the chassis's dark face under a
/// scheme marked for it (a scheme unknown to the build is the company's,
/// as [`Mission::constants`] takes it), its own model otherwise.
fn model_for(chassis: &Chassis, dress: &Dress) -> u32 {
    let dark = chassis.model_dark.filter(|_| {
        remake::shared().is_ok_and(|(schemes, _)| {
            schemes
                .named(&dress.scheme)
                .or_else(|| schemes.named(mercs_campaign::livery::COMPANY_SCHEME))
                .is_some_and(|s| s.dark_face)
        })
    });
    dark.unwrap_or(chassis.model)
}

/// The first image an insignia plate's faces carry, in a chassis's faces.
fn plate_image(model: &ChassisModel, faces: &[Face]) -> Option<usize> {
    model
        .part_names
        .iter()
        .zip(&model.part_nodes)
        .filter(|(name, _)| {
            // The Warhawk's plate alone is named in full.
            let name = name.to_ascii_uppercase();
            name.contains("DECL") || name.contains("DECAL")
        })
        .find_map(|(_, part)| faces.get(part.faces.clone())?.iter().find_map(|f| f.image))
}

impl Mission {
    /// **The remade chassis this mission can draw**, or `None` where the
    /// setting is off or no chassis has a package. A package that fails
    /// validation says why once (`remake::package`) and its chassis draws
    /// the archive's. The archive's wreck models (`<chassis>@wreck`) are not
    /// packaged: a remade wreck is its chassis's model at its worst
    /// (section 11), which the caller asks for.
    pub fn load(sources: &Sources<'_>) -> Option<Self> {
        if !remake::enabled() {
            return None;
        }
        let mut chassis = BTreeMap::new();
        let mut names: Vec<&String> = sources
            .models
            .keys()
            .filter(|name| !name.contains('@'))
            .collect();
        names.sort();
        for name in names {
            // A load turns the window's loop between chassis (ADR 0315).
            crate::flight_loading::breathe();
            // Keyed without case, as the package is: `Catapult` and
            // `catapult` are one chassis, resident once.
            let key = name.to_ascii_lowercase();
            if chassis.contains_key(&key) {
                continue;
            }
            let model = &sources.models[name];
            // ADR 0265: under `MERCS_ARCHIVE_PAINT=projection` a chassis
            // with no package is drawn from its own faces in the remade paint.
            let (package, archive) = match remake::package(name, model) {
                Ok(package) => (package, false),
                Err(_) if crate::archive_paint::chosen() => {
                    let made = sources.faces.get(name).and_then(|bound| {
                        crate::archive_paint::package(
                            model,
                            bound,
                            sources.images,
                            crate::archive_paint::blend().is_some(),
                        )
                    });
                    if crate::archive_paint::blend().is_some()
                        && let Some(bound) = sources.faces.get(name)
                    {
                        println!(
                            "{}",
                            crate::archive_paint::material_census(
                                name,
                                model,
                                bound,
                                sources.images
                            )
                        );
                    }
                    let Some((package, census)) = made else {
                        continue;
                    };
                    println!(
                        "archive paint: {name} from its own faces, {} parts; paint {}, metal {}, joints {}, glass {} faces",
                        package.parts.len(),
                        census[0],
                        census[1],
                        census[2],
                        census[3]
                    );
                    (Arc::new(package), true)
                }
                Err(_) => continue,
            };
            // Its own walk names only the walk's fields: a name that is none
            // leaves its own walk out (`gait_settings`), said, and the Mech
            // still drawn.
            let unknown: Vec<&String> = package
                .gait
                .keys()
                .filter(|k| !crate::mech_gait::tuning_field(k))
                .collect();
            if !unknown.is_empty() {
                eprintln!(
                    "remake: {name}'s own walk left out: {unknown:?} no field of the walk's tuning"
                );
            }
            let mut pivots: BTreeMap<i32, [f32; 3]> = model.node_origins.clone();
            pivots.extend(package.moved.iter().map(|(k, v)| (*k, *v)));
            let feet = model.foot_parts();
            let mut soles = Vec::new();
            let mut glass_top = f32::MIN;
            let (mut low, mut high) = (f32::MAX, f32::MIN);
            let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
            for p in package
                .parts
                .iter()
                .filter(|part| !part.cockpit)
                .flat_map(|part| &part.positions)
            {
                for i in 0..3 {
                    lo[i] = lo[i].min(p[i]);
                    hi[i] = hi[i].max(p[i]);
                }
            }
            for part in package.parts.iter().filter(|part| !part.cockpit) {
                let rest: Vec<[f32; 3]> = part
                    .positions
                    .iter()
                    .map(|p| [-p[0], p[1], -p[2]])
                    .collect();
                for p in &rest {
                    low = low.min(p[1]);
                    high = high.max(p[1]);
                    if part.glass {
                        glass_top = glass_top.max(p[1]);
                    }
                }
                if feet.contains(&part.index) {
                    let bottom = rest.iter().map(|p| p[1]).fold(f32::MAX, f32::min);
                    let top = rest.iter().map(|p| p[1]).fold(f32::MIN, f32::max);
                    let cut = bottom + (top - bottom) * SOLE_SHARE;
                    soles.extend(
                        rest.iter()
                            .filter(|p| p[1] <= cut)
                            .map(|p| (part.index, *p)),
                    );
                }
            }
            let spheres = part_spheres(&package);
            let trees = if crate::debris::hull::chosen() {
                part_trees(&package)
            } else {
                Vec::new()
            };
            let profile = model
                .eye_origin
                .map_or_else(Vec::new, |eye| body_profile(&package, eye));
            chassis.insert(
                key,
                Chassis {
                    package,
                    model: chassis.len() as u32,
                    model_dark: None,
                    pivots,
                    soles,
                    glass_top: if glass_top == f32::MIN {
                        high
                    } else {
                        glass_top
                    },
                    height: (high - low).max(1.0),
                    hull: [(lo[0] + hi[0]) * 0.5, -(lo[2] + hi[2]) * 0.5, lo[1]],
                    profile,
                    spheres,
                    trees,
                    part_names: model.part_names.clone(),
                    archive,
                },
            );
        }
        if chassis.is_empty() {
            return None;
        }
        // The dark faces after every chassis's own model, in the own
        // models' order: what `upload` hands the device as its variants.
        let own = chassis.len() as u32;
        let mut by_model: Vec<&mut Chassis> = chassis.values_mut().collect();
        by_model.sort_by_key(|c| c.model);
        let mut next = own;
        for c in by_model {
            if c.package.albedo_dark.is_some() {
                c.model_dark = Some(next);
                next += 1;
            }
        }
        // The insignia: the company's crest or its own, then each team's.
        let mut insignia = Vec::new();
        let company = sources
            .crest
            .and_then(|index| sources.images.get(index))
            .and_then(rgba)
            .or_else(|| remake::company_insignia(sources.bytes));
        let company_insignia = company.map(|image| {
            insignia.push(image);
            insignia.len() as u32
        });
        let mut team_insignia = BTreeMap::new();
        let mut insignia_source = BTreeMap::new();
        let redrawn = remake::root().join("insignia");
        for &(team, _) in &sources.teams {
            let name = TEAM_INSIGNIA.get(team as usize).copied().unwrap_or("none");
            let owners = image::open(redrawn.join(format!("{name}.png")))
                .ok()
                .map(|i| (i.to_rgba8(), format!("{name}, redrawn")));
            let found = owners.or_else(|| {
                sources.models.iter().find_map(|(chassis, model)| {
                    let faces = sources.team_faces.get(chassis)?.get(&team)?;
                    let image = rgba(sources.images.get(plate_image(model, faces)?)?)?;
                    Some((image, format!("{name}, the archive's")))
                })
            });
            if let Some((image, source)) = found {
                insignia.push(image);
                team_insignia.insert(team, insignia.len() as u32);
                insignia_source.insert(team, source);
            }
        }
        let [r, g, b, _] = sources.background;
        let sky = lin3([r, g, b]);
        let ground = sources
            .ground
            .and_then(|index| sources.images.get(index))
            .map(|image| {
                let count = image.texels.len().max(1) as f64;
                let mean = |c: usize| {
                    (image.texels.iter().map(|t| f64::from(t[c])).sum::<f64>() / count).round()
                        as u8
                };
                [mean(0), mean(1), mean(2)]
            })
            .unwrap_or([128, 128, 128]);
        let shade = lin3(ground).map(|c| c * GROUND_SHADE);
        let grey = shade.iter().sum::<f32>() / 3.;
        let sheet = sources
            .sheet
            .and_then(|index| sources.images.get(index))
            .and_then(rgba);
        let sheet_mean = sheet.as_ref().map(|image| {
            let count = (image.width() * image.height()).max(1) as f32;
            let mut sum = [0f32; 3];
            for p in image.pixels() {
                for (c, s) in sum.iter_mut().enumerate() {
                    *s += linear(p[c]);
                }
            }
            sum.map(|s| s / count)
        });
        let brightest = sky.iter().copied().fold(0.0, f32::max);
        let sky_terms = device::Sky {
            sky,
            ground: shade.map(|c| grey + GROUND_HUE * (c - grey)),
            sheet_mean,
            horizon: sky.map(|c| (0.6 * c + 0.4 * brightest).min(1.0)),
        };
        println!(
            "remake: {} chassis drawn remade in this mission ({}); {} insignia",
            chassis.len(),
            chassis.keys().cloned().collect::<Vec<_>>().join(", "),
            insignia.len()
        );
        Some(Self {
            chassis,
            team_schemes: sources.teams.iter().copied().collect(),
            insignia_source,
            insignia,
            company_insignia,
            team_insignia,
            sky: sky_terms,
            sheet,
            look: look_from_env(),
            player: None,
            player_visor: None,
            lance: BTreeMap::new(),
            pilots: BTreeMap::new(),
            cockpit: None,
            cockpit_night: sources.cockpit_night,
            statics: crate::remade_statics::Statics::default(),
        })
    }

    /// **The mission's remade statics, numbered among the models**: each
    /// package's model after every chassis's own, which moves every dark
    /// face along by as many, and each package's further palettes after the
    /// dark faces, as the device holds variants
    /// (`device::Upload::variants`).
    pub fn with_statics(&mut self, mut statics: crate::remade_statics::Statics) {
        let chassis = self.chassis.len() as u32;
        let count = statics.packages.len() as u32;
        let mut darks = 0;
        for c in self.chassis.values_mut() {
            if let Some(dark) = c.model_dark.as_mut() {
                *dark += count;
                darks += 1;
            }
        }
        let mut next = chassis + count + darks;
        statics.models = statics
            .packages
            .iter()
            .enumerate()
            .map(|(index, package)| {
                std::iter::once(chassis + index as u32)
                    .chain((1..package.palettes.len()).map(|_| {
                        next += 1;
                        next - 1
                    }))
                    .collect()
            })
            .collect();
        self.statics = statics;
    }

    /// This frame's remade statics, their originals' faces marked in
    /// `skipped` ([`crate::remade_statics::Statics::draws`]).
    pub fn static_draws(
        &self,
        runtime: &mercs_sim::mission_runtime::MissionRuntime,
        world: &mercs_app::world::MissionWorld,
        skipped: &mut [bool],
    ) -> Vec<Draw> {
        let mut draws = self.statics.draws(runtime, world, skipped);
        if crate::hardware::mech_lights::on() {
            for draw in &mut draws {
                let id = crate::hardware::mech_lights::who(draw.model, true, false);
                draw.glow([0.0, 0.0, 0.0, id]);
            }
        }
        draws
    }

    /// **The player's cockpit interior** (ADR 0044), where the player's
    /// chassis is drawn remade, its package carries one and the lever
    /// leaves it on. Uploaded with the models ([`Mission::upload`]).
    pub fn with_cockpit(&mut self, player_chassis: &str) {
        self.cockpit = (interior_enabled() && self.draws(player_chassis))
            .then(|| crate::remake_cockpit::interior(player_chassis))
            .flatten();
    }

    /// Whether the mission has a cockpit interior to upload.
    pub fn has_cockpit(&self) -> bool {
        self.cockpit.is_some()
    }

    /// The player's cockpit interior, where there is one.
    pub fn cockpit(&self) -> Option<&Arc<crate::remake_cockpit::Interior>> {
        self.cockpit.as_ref()
    }

    /// The original scheme (0 to 7) the mission's `CAMO` table gives a team.
    pub fn team_scheme(&self, team: u32) -> Option<u8> {
        self.team_schemes.get(&team).copied()
    }

    /// Whether `chassis` is drawn remade here.
    pub fn draws(&self, chassis: &str) -> bool {
        self.chassis.contains_key(&chassis.to_ascii_lowercase())
    }

    /// **The faces of `chassis`** ([`faces`]) where it is drawn from a remade
    /// package of its own: what the scope's figure is cut from
    /// (`mech_silhouette::Silhouette::seen_from_above_as`).
    #[must_use]
    pub fn faces_of(&self, chassis: &str) -> Option<Vec<([[f32; 3]; 3], u8)>> {
        self.chassis
            .get(&chassis.to_ascii_lowercase())
            .filter(|c| !c.archive)
            .map(|c| faces(&c.package))
    }

    /// Whether `chassis` is an archive chassis drawn here in the remade paint
    /// (ADR 0265): drawn, but from no remade package of its own.
    pub fn draws_archive_paint(&self, chassis: &str) -> bool {
        self.chassis
            .get(&chassis.to_ascii_lowercase())
            .is_some_and(|c| c.archive)
    }

    /// **The remade hinges and soles** of `chassis`, where it is drawn
    /// remade: each node's remade place by rebased key, and the soles by
    /// archive part index, for the planted gait's rig
    /// (`mercs_assets::gait::pivoted`, `GaitRig::with_soles`).
    #[must_use]
    pub fn gait_hinges(&self, chassis: &str) -> Option<Hinges<'_>> {
        let chassis = self.chassis.get(&chassis.to_ascii_lowercase())?;
        Some((&chassis.pivots, &chassis.soles))
    }

    /// **A remade chassis's own walk** (`remake::Package::gait`), where it
    /// is drawn remade and its package names one: `Tuning`'s fields by name.
    #[must_use]
    pub fn gait_settings(&self, chassis: &str) -> Option<&BTreeMap<String, f32>> {
        let chassis = self.chassis.get(&chassis.to_ascii_lowercase())?;
        Some(&chassis.package.gait)
            .filter(|g| !g.is_empty() && g.keys().all(|k| crate::mech_gait::tuning_field(k)))
    }

    /// **A remade chassis's drawn muzzles** by fire location
    /// (`remake::Package::muzzles`), where it is drawn remade: the barrels'
    /// tips the shots from those origins are drawn from, an origin's several
    /// in the order its weapons take them. `None` where it is
    /// not drawn remade or its package names none.
    #[must_use]
    pub fn drawn_muzzles(
        &self,
        chassis: &str,
    ) -> Option<&BTreeMap<usize, Vec<remake::DrawnMuzzle>>> {
        let chassis = self.chassis.get(&chassis.to_ascii_lowercase())?;
        Some(&chassis.package.muzzles).filter(|m| !m.is_empty())
    }

    /// **A remade chassis's foot at rest** (ADR 0200, the footprints'
    /// soles): every triangle of its package's parts that `parts` names
    /// (archive part indices: a leg's below its knee), cockpit variants
    /// left out, in the archive model's axes as [`Self::draw`] turns them,
    /// each with its part. `None` where the chassis is not drawn remade.
    #[must_use]
    pub fn foot_triangles(
        &self,
        chassis: &str,
        parts: &[usize],
    ) -> Option<Vec<(usize, [[f32; 3]; 3])>> {
        let chassis = self.chassis.get(&chassis.to_ascii_lowercase())?;
        let mut out = Vec::new();
        for part in chassis
            .package
            .parts
            .iter()
            .filter(|part| !part.cockpit && parts.contains(&part.index))
        {
            let at = |i: u32| {
                let p = part.positions.get(i as usize).copied().unwrap_or_default();
                [-p[0], p[1], -p[2]]
            };
            out.extend(
                part.indices
                    .chunks_exact(3)
                    .map(|t| (part.index, [at(t[0]), at(t[1]), at(t[2])])),
            );
        }
        Some(out)
    }

    /// The pose a [`Posing`] gives and the lift that stands it: the
    /// channels about the remade hinges and onto the remade soles, or the
    /// planted pose on the model's own feet offset alone.
    fn posed<'a>(
        chassis: &Chassis,
        model: &ChassisModel,
        posing: Posing<'a>,
    ) -> (std::borrow::Cow<'a, Pose>, f32) {
        match posing {
            Posing::Channels(channels) => {
                let pose = pose::compose_about(model, channels.unwrap_or(&[]), |key| {
                    chassis.pivots.get(&key).copied()
                });
                let lift =
                    model.feet_offset() + pose::contact_lift(&pose, chassis.soles.iter().copied());
                (std::borrow::Cow::Owned(pose), lift)
            }
            Posing::Planted(pose) => (std::borrow::Cow::Borrowed(pose), model.feet_offset()),
        }
    }

    /// **Make it all resident** on a hardware device. An error is printed by
    /// the caller, and every chassis then draws the archive's.
    /// **The lights on this mission's remade Mechs** (ADR 0261,
    /// `hardware::mech_lights`): each chassis's block from the file
    /// `MERCS_MECH_LIGHTS` names, or its candidates under `candidates`
    /// (printed, a JSON block a chassis, for the still tool); placed on its
    /// parts' slots, its set noted for its draws. None where the lever is
    /// unset.
    fn lights(&self) -> Vec<crate::hardware::mech_lights::Placed> {
        use crate::hardware::mech_lights::{self, Asked};
        let asked = mech_lights::asked();
        if matches!(asked, Asked::Off) {
            return Vec::new();
        }
        let mut placed = Vec::new();
        let mut sets = Vec::new();
        for (set, (name, chassis)) in (1u32..).zip(&self.chassis) {
            mech_lights::note_height(name, chassis.height);
            let names: Vec<&str> = chassis
                .package
                .parts
                .iter()
                .map(|part| {
                    chassis
                        .part_names
                        .get(part.index)
                        .map_or("", String::as_str)
                })
                .collect();
            let lights = match asked {
                Asked::Off => continue,
                Asked::File(file) => match file.get(name) {
                    Some(lights) => lights.clone(),
                    None => continue,
                },
                Asked::Beacons if !self.draws_archive_paint(name) => {
                    let Some((part, &key)) = chassis
                        .package
                        .parts
                        .iter()
                        .zip(&names)
                        .find(|(part, key)| !part.cockpit && key.ends_with("_HEAD"))
                    else {
                        continue;
                    };
                    mech_lights::beacons(key, &part.positions, false)
                }
                Asked::Beacons => continue,
                Asked::Candidates => {
                    let parts: Vec<mech_lights::PartMesh<'_>> = chassis
                        .package
                        .parts
                        .iter()
                        .zip(&names)
                        .map(|(part, name)| mech_lights::PartMesh {
                            name,
                            glass: part.glass,
                            cockpit: part.cockpit,
                            positions: &part.positions,
                            normals: &part.normals,
                            uvs: &part.uvs,
                            indices: &part.indices,
                        })
                        .collect();
                    let proposed = mech_lights::propose(&parts, &chassis.package.albedo);
                    for (light, why) in &proposed {
                        println!(
                            "mech lights: {name} candidate {}: {} at ({:.0}, {:.0}, {:.0}) {:?} {:.0}: {why}",
                            light.number.unwrap_or(0),
                            light.part,
                            light.at[0],
                            light.at[1],
                            light.at[2],
                            light.shape,
                            light.size
                        );
                    }
                    let block = serde_json::json!({
                        "lights": proposed
                            .iter()
                            .map(|(light, _)| mech_lights::entry_json(light))
                            .collect::<Vec<_>>()
                    });
                    println!("mech lights: candidates json {name} {block}");
                    proposed.into_iter().map(|(light, _)| light).collect()
                }
            };
            let these = mech_lights::place(name, set, &lights, &names);
            if these.is_empty() {
                continue;
            }
            println!(
                "mech lights: {name}: {} lights on {} spots (set {set})",
                these.len(),
                these
                    .iter()
                    .map(|l| l.number)
                    .collect::<std::collections::BTreeSet<_>>()
                    .len()
            );
            sets.push((chassis.model, set));
            if let Some(dark) = chassis.model_dark {
                sets.push((dark, set));
            }
            placed.extend(these);
        }
        // The remade DropShip is one static mesh. Its palette variants
        // share a set, and destruction already removes the whole draw.
        if matches!(asked, Asked::Beacons) {
            for (package, models) in self.statics.packages.iter().zip(&self.statics.models) {
                if !package.poly.eq_ignore_ascii_case("V_BDROPE") {
                    continue;
                }
                let set = u32::try_from(self.chassis.len() + 1).unwrap_or(64);
                if set >= 64 {
                    continue;
                }
                let lights = mech_lights::beacons("HULL", &package.positions, true);
                placed.extend(mech_lights::place(&package.poly, set, &lights, &["HULL"]));
                sets.extend(models.iter().map(|&model| (model, set)));
            }
        }
        mech_lights::note_sets(&sets);
        placed
    }

    pub fn upload(&self, hardware: &mut crate::hardware::Hardware) -> Result<(), String> {
        let (_, digits) = remake::shared()?;
        // In the order of the indices `load` gave them, which is the sorted
        // archive names' and not always the lowercased keys' (`Catapult`
        // sorts before `atlas`); then each dark face, as `load` numbered it.
        let mut by_model: Vec<&Chassis> = self.chassis.values().collect();
        by_model.sort_by_key(|c| c.model);
        let mut models: Vec<device::Model<'_>> =
            by_model.iter().map(|c| model_of(&c.package)).collect();
        models.extend(self.statics.models());
        let mut variants: Vec<(u32, &image::RgbaImage)> = by_model
            .iter()
            .filter_map(|c| Some((c.model, c.package.albedo_dark.as_ref()?)))
            .collect();
        // Each remade static's further palettes, as `with_statics` numbered them.
        for (package, models) in self.statics.packages.iter().zip(&self.statics.models) {
            variants.extend(
                package
                    .albedos
                    .iter()
                    .skip(1)
                    .map(|albedo| (models[0], albedo)),
            );
        }
        let constants = shader_constants();
        // The Atlas's eye dots (ADR 0233), where one is drawn remade here.
        let eye_dots = self
            .chassis
            .iter()
            .find(|(name, _)| crate::hardware::mech_glow::EYE_DOTS.contains(&name.as_str()))
            .and_then(|(name, chassis)| {
                let levers = crate::hardware::mech_glow::levers();
                let dots = eye_dots(
                    &chassis.package,
                    levers.dot_size,
                    levers.dot_inset,
                    levers.dot_drop,
                );
                println!(
                    "remake: {name}'s eye dots {} (ADR 0233, MERCS_ATLAS_EYES {})",
                    dots.map_or("not found in its glass".to_owned(), |d| eye_dots_said(
                        &d, &levers
                    )),
                    levers.dots
                );
                dots
            });
        let lights = self.lights();
        hardware.upload_remade(&device::Upload {
            models,
            variants,
            insignia: self.insignia.iter().collect(),
            digits,
            sheet: self.sheet.as_ref(),
            sky: self.sky,
            full_size: full_size_from_env(),
            constants,
            look: self.look,
            eye_dots,
            lights,
            archive: by_model
                .iter()
                .filter(|c| c.archive)
                .map(|c| c.model)
                .collect(),
            archive_blend: crate::archive_paint::blend(),
        })?;
        // The cockpit's interior after the Mechs: a refusal keeps the shell
        // and costs the remade Mechs nothing.
        crate::flight_loading::breathe();
        self.upload_cockpit(hardware);
        Ok(())
    }

    /// **The cockpit's interior made resident**, in place of any the device
    /// held: at the upload, and again when a downed co-op player watches a
    /// pilot of another chassis (`net_play::present_watched`). A refusal is
    /// printed, and the archive's shell stays.
    pub fn upload_cockpit(&self, hardware: &mut crate::hardware::Hardware) {
        if let Some(cockpit) = &self.cockpit {
            let surfaces = crate::remake_cockpit::surfaces();
            let finishes = crate::remake_cockpit::finishes();
            let mut light = interior_light_from_env();
            // **Under a night arena's sky** (E8b): the night arena's light
            // in place of the arena's day, and the daylight by the night
            // sky alone (sol1's red fog would hold it at full), unless
            // `MERCS_COCKPIT_OUTSIDE` sets it.
            if let Some(scene) = self.cockpit_night {
                light.scene = Some(scene);
                light.outside = light
                    .outside
                    .or(Some(crate::hardware::interior::outside_level(
                        &self.sky, None,
                    )));
                println!(
                    "remake: the cockpit under the night sky: the night arena's light ({:?} \
                     ambient), its daylight {:.3} by the night sky alone",
                    scene.ambient,
                    light.outside.unwrap_or(0.0)
                );
            }
            if let Err(why) = hardware.upload_interior(&crate::hardware::interior::Upload {
                vertices: &cockpit.vertices,
                indices: &cockpit.indices,
                glass_from: cockpit.glass_from,
                occlusion: &cockpit.occlusion,
                decals: &cockpit.decals,
                surfaces: &surfaces,
                finishes: &finishes,
                practicals: &cockpit.practicals,
                glows: &cockpit.glows,
                sky: self.sky,
                light,
            }) {
                println!("remake: the cockpit keeps the archive's shell: {why}");
            } else {
                let luminance = |[r, g, b]: [f32; 3]| 0.2126 * r + 0.7152 * g + 0.0722 * b;
                println!(
                    "remake: the cockpit's daylight goes by the sky (its colour {:.3}, its sheet {:?}, against {} by day) and the fog{}; MERCS_COCKPIT_OUTSIDE sets it",
                    luminance(self.sky.sky),
                    self.sky.sheet_mean.map(luminance),
                    crate::hardware::interior::DAYLIGHT_SKY,
                    light
                        .outside
                        .map_or(String::new(), |v| format!(", set to {v:.3}")),
                );
            }
        }
    }

    /// **What the career's Mechs wear**, from the launch: the player's own
    /// livery, and each lance mate's by the actor `seated` says it was
    /// spawned as (`campaign::apply_launch`).
    pub fn wear_launch(
        &mut self,
        launch: &mercs_campaign::career::Launch,
        seated: &[(usize, usize)],
    ) {
        if let Some((scheme, number, visor)) = &launch.player.livery {
            self.player = Some((scheme.clone(), *number));
            self.player_visor.clone_from(visor);
        }
        for &(actor, at) in seated {
            if let Some(livery) = launch.lance.get(at).and_then(|slot| slot.livery.clone()) {
                self.lance.insert(actor, livery);
            }
        }
    }

    /// **What an actor wears.** `company` is the player's company (the
    /// player, the lance, and the player's group); `number` its number where
    /// the launch or its place in its group gives one. A lance mate from the
    /// career wears its own livery; the player's group's other Mechs, a
    /// scene's own allies, the company's scheme and their place.
    pub fn dress(
        &self,
        actor: usize,
        company: bool,
        player: bool,
        team: Option<u32>,
        slot: Option<i32>,
    ) -> Dress {
        let place = slot.filter(|s| (0..99).contains(s)).map(|s| s as u8 + 1);
        // A net game pilot in his design's livery, on either side.
        if let Some((scheme, number, visor)) = self.pilots.get(&actor) {
            return Dress {
                scheme: scheme.clone(),
                number: Some(*number),
                insignia: if company {
                    self.company_insignia
                } else {
                    team.and_then(|t| self.team_insignia.get(&t)).copied()
                },
                visor: visor.clone(),
            };
        }
        if let Some((scheme, number, visor)) = self.lance.get(&actor).filter(|_| company) {
            return Dress {
                scheme: scheme.clone(),
                number: Some(*number),
                insignia: self.company_insignia,
                visor: visor.clone(),
            };
        }
        if company {
            let (scheme, number) = match (&self.player, player) {
                (Some((scheme, number)), true) => (scheme.clone(), Some(*number)),
                _ => (
                    mercs_campaign::livery::COMPANY_SCHEME.to_owned(),
                    place.or(Some(1)),
                ),
            };
            return Dress {
                scheme,
                number,
                insignia: self.company_insignia,
                visor: self.player_visor.clone().filter(|_| player),
            };
        }
        let scheme = remake::shared()
            .ok()
            .map(|(schemes, _)| {
                let original = team
                    .and_then(|t| self.team_schemes.get(&t))
                    .copied()
                    .unwrap_or(0);
                schemes.classic[usize::from(original.min(7))].clone()
            })
            .unwrap_or_default();
        Dress {
            scheme,
            number: place,
            insignia: team.and_then(|t| self.team_insignia.get(&t)).copied(),
            visor: None,
        }
    }

    /// **One remade Mech this frame**: its pose, from the same `channels` the
    /// archive's is composed from, about the remade hinges; stood on its own
    /// soles; pitched about its feet and turned to its heading, as
    /// `Client::push_actor` places the archive's. `wear` is each section's
    /// battle wear ([`wear_of`], or [`WORST`] for a wreck). `cockpit`, from
    /// the player's own cockpit, is the parts hidden for being lost (not for
    /// carrying the eye): the package's cockpit variants are drawn where
    /// their parts are not lost, and never elsewhere.
    #[allow(clippy::too_many_arguments)]
    pub fn draw(
        &self,
        name: &str,
        model: &ChassisModel,
        posing: Posing<'_>,
        hidden: &[bool],
        cockpit: Option<&[bool]>,
        position: [f32; 3],
        heading_degrees: f32,
        pitch_degrees: f32,
        dress: &Dress,
        wear: [f32; 8],
        seconds: f32,
    ) -> Option<Draw> {
        let chassis = self.chassis.get(&name.to_ascii_lowercase())?;
        let (pose, lift) = Self::posed(chassis, model, posing);
        let (hs, hc) = f64::from(heading_degrees).to_radians().sin_cos();
        let (ps, pc) = f64::from(pitch_degrees).to_radians().sin_cos();
        // `push_actor`'s `place`: lift, pitch about x, heading about y.
        let heading = [[hc, 0., hs], [0., 1., 0.], [-hs, 0., hc]];
        let pitch = [[1., 0., 0.], [0., pc, -ps], [0., ps, pc]];
        let turn: [[f64; 3]; 3] = std::array::from_fn(|r| {
            std::array::from_fn(|c| (0..3).map(|k| heading[r][k] * pitch[k][c]).sum())
        });
        let lifted: [f64; 3] = std::array::from_fn(|r| turn[r][1] * f64::from(lift));
        let parts = chassis
            .package
            .parts
            .iter()
            .map(|part| {
                // A cockpit variant only from the cockpit (`cockpit`, the
                // parts hidden there for being lost), the rest unless hidden.
                let gone = match (part.cockpit, cockpit) {
                    (true, Some(lost)) => lost.get(part.index).copied().unwrap_or(false),
                    (true, None) => true,
                    (false, _) => hidden.get(part.index).copied().unwrap_or(false),
                };
                if gone {
                    return None;
                }
                let a = pose.affine(part.index)?;
                Some(std::array::from_fn(|r| {
                    let mut row = [0.0; 4];
                    for (c, cell) in row.iter_mut().enumerate() {
                        *cell = (0..3).map(|k| turn[r][k] * a[k][c]).sum::<f64>();
                    }
                    row[3] += lifted[r];
                    row
                }))
            })
            .collect::<Vec<_>>();
        let cockpit = chassis
            .package
            .parts
            .iter()
            .zip(&parts)
            .enumerate()
            .filter(|(_, (part, rows))| part.cockpit && rows.is_some())
            .map(|(slot, _)| slot)
            .collect();
        Some(Draw {
            model: model_for(chassis, dress),
            image: dress.insignia,
            position: position.map(f64::from),
            parts,
            constants: self.constants(name, chassis, dress, wear, seconds),
            cockpit,
            reach: crate::modern_shadows::MECH_REACH,
            heat: 0.0,
            muzzles: Vec::new(),
        })
    }

    /// **The cockpit variants held to the cockpit** (`remake::Part::cockpit`):
    /// their rows in `draw` replaced by `rows` (the package's rest frame,
    /// its archive model axes, to the world less the draw's position), where
    /// they are drawn. The cut torso and the cabin it was cut for are one
    /// body; posed with the walk they rocked apart, and the torso came
    /// through the cabin's walls.
    pub fn hold_cockpit_variants(&self, name: &str, draw: &mut Draw, rows: [[f64; 4]; 3]) {
        let Some(chassis) = self.chassis.get(&name.to_ascii_lowercase()) else {
            return;
        };
        for (part, slot) in chassis.package.parts.iter().zip(draw.parts.iter_mut()) {
            if part.cockpit && slot.is_some() {
                *slot = Some(rows);
            }
        }
    }

    /// **The gun barrels a chassis has here** (`remake::Package::barrels`).
    #[must_use]
    pub fn barrels(&self, chassis: &str) -> &[remake::Barrel] {
        self.chassis
            .get(&chassis.to_ascii_lowercase())
            .map_or(&[], |c| &c.package.barrels)
    }

    /// **The gun barrels where they stand now** (`crate::barrels`): `now`
    /// gives each one's slide back along itself, units, and its heat, from
    /// 0 to 1. Moves their parts in `draw`, hands the shader the heat and
    /// the tips, and returns each hot barrel's tip in the world, and its
    /// heat, for the haze round it.
    pub fn move_barrels(
        &self,
        name: &str,
        draw: &mut Draw,
        now: impl Fn(usize) -> (f32, f32),
    ) -> Vec<([f64; 3], f32)> {
        let Some(chassis) = self.chassis.get(&name.to_ascii_lowercase()) else {
            return Vec::new();
        };
        let mut hot = Vec::new();
        for (part, rows) in chassis.package.parts.iter().zip(draw.parts.iter_mut()) {
            let (Some(n), Some(rows)) = (part.barrel, rows.as_mut()) else {
                continue;
            };
            let (slide, heat) = now(n);
            for row in rows.iter_mut() {
                // The vertex space is the archive model's: ahead is +z.
                row[3] -= row[2] * f64::from(slide);
            }
            let tip = chassis.package.barrels[n].tip;
            draw.constants[device::BARRELS][n] = heat;
            draw.constants[device::BARRELS + 1 + n] = [tip[0], tip[1], tip[2], 1.0];
            if heat > 0.0 {
                let at = std::array::from_fn(|r| {
                    (0..3).map(|k| rows[r][k] * f64::from(tip[k])).sum::<f64>()
                        + rows[r][3]
                        + draw.position[r]
                });
                hot.push((at, heat));
            }
        }
        hot
    }

    /// **How many triangles a draw hands the device, and how many of them
    /// `inside` keeps** (L13, the reach census): every triangle of every
    /// part the draw poses, its corners placed in the world as the device
    /// places them (the package's axes turned about `y`, the part's rows,
    /// the draw's position). A hidden part is not drawn and not counted.
    #[must_use]
    pub fn triangles_in(
        &self,
        draw: &Draw,
        inside: &dyn Fn(&[[f64; 3]; 3]) -> bool,
    ) -> (usize, usize) {
        let Some(chassis) = self.chassis.values().find(|c| c.draws_model(draw.model)) else {
            return (0, 0);
        };
        let (mut submitted, mut kept) = (0, 0);
        for (part, rows) in chassis.package.parts.iter().zip(&draw.parts) {
            let Some(rows) = rows else {
                continue;
            };
            let placed: Vec<[f64; 3]> = part
                .positions
                .iter()
                .map(|p| {
                    let v = [-f64::from(p[0]), f64::from(p[1]), -f64::from(p[2])];
                    std::array::from_fn(|r| {
                        rows[r][0] * v[0]
                            + rows[r][1] * v[1]
                            + rows[r][2] * v[2]
                            + rows[r][3]
                            + draw.position[r]
                    })
                })
                .collect();
            for t in part.indices.chunks_exact(3) {
                submitted += 1;
                let corners = [
                    placed[t[0] as usize],
                    placed[t[1] as usize],
                    placed[t[2] as usize],
                ];
                if inside(&corners) {
                    kept += 1;
                }
            }
        }
        (submitted, kept)
    }

    /// **A draw's parts as the hull a shot is drawn on** (ADR 0239's fourth
    /// part, [`crate::debris::hull::answer`]): each part drawn (not a
    /// cockpit variant), its tree ([`Chassis::trees`]) and its rows with the
    /// draw's position. Empty for a model this mission does not hold, or
    /// under `MERCS_IMPACT_HULL=off`.
    #[must_use]
    pub fn hull_parts<'a>(&'a self, draw: &Draw) -> Vec<crate::debris::hull::Part<'a>> {
        let Some(chassis) = self.chassis.values().find(|c| c.draws_model(draw.model)) else {
            return Vec::new();
        };
        draw.parts
            .iter()
            .zip(&chassis.trees)
            .filter_map(|(rows, tree)| {
                let (rows, tree) = (rows.as_ref()?, tree.as_ref()?);
                Some(crate::debris::hull::Part {
                    tree,
                    rows: std::array::from_fn(|r| {
                        [
                            rows[r][0],
                            rows[r][1],
                            rows[r][2],
                            rows[r][3] + draw.position[r],
                        ]
                    }),
                })
            })
            .collect()
    }

    /// **A draw's parts as world spheres** (ADR 0148): each part drawn,
    /// its sphere at rest ([`Chassis::spheres`]) carried by its rows and
    /// grown by their largest scale, about the draw's position. Empty for a
    /// model this mission does not hold.
    #[must_use]
    pub fn draw_spheres(&self, draw: &Draw) -> Vec<([f64; 3], f64)> {
        let Some(chassis) = self.chassis.values().find(|c| c.draws_model(draw.model)) else {
            return Vec::new();
        };
        draw.parts
            .iter()
            .zip(&chassis.spheres)
            .filter_map(|(rows, sphere)| {
                let (rows, (middle, radius)) = (rows.as_ref()?, sphere.as_ref()?);
                let c = middle.map(f64::from);
                let centre: [f64; 3] = std::array::from_fn(|r| {
                    draw.position[r] + (0..3).map(|k| rows[r][k] * c[k]).sum::<f64>() + rows[r][3]
                });
                let scale = (0..3)
                    .map(|k| (0..3).map(|r| rows[r][k] * rows[r][k]).sum::<f64>().sqrt())
                    .fold(0.0f64, f64::max);
                Some((centre, f64::from(*radius) * scale))
            })
            .collect()
    }

    /// **How far the chassis's body reaches towards a light** from its
    /// cockpit's eye (G7), world units: the most any of its vertices at
    /// rest stands along `toward` (a unit vector, world axes) from the eye,
    /// whichever way the Mech faces. Taken over every heading, so it is one
    /// number a mission, and steady as the Mech turns and walks; the parts'
    /// own movement is the caller's margin. `None` for a chassis this
    /// mission does not draw remade, or one that authors no eye.
    #[must_use]
    pub fn body_reach(&self, name: &str, toward: [f64; 3]) -> Option<f64> {
        let chassis = self.chassis.get(&name.to_ascii_lowercase())?;
        let across = toward[0].hypot(toward[2]);
        let up = toward[1];
        chassis
            .profile
            .iter()
            .enumerate()
            .filter(|(_, [high, low])| high >= low)
            .map(|(step, &[high, low])| {
                let h = step as f64 * f64::from(REACH_STEP);
                h * across + f64::from(if up >= 0.0 { high } else { low }) * up
            })
            .reduce(f64::max)
    }

    /// **A chassis's body at rest in its eye's frame** (the archive's
    /// `eye_origin`'s, the package's axes turned as [`body_profile`] turns
    /// them): every triangle of its parts but the cockpit's variants, for
    /// the searchlight's lamp (ADR 0314). `None` for a chassis this mission
    /// does not draw remade.
    #[must_use]
    pub fn rest_triangles(&self, name: &str) -> Option<Vec<[[f32; 3]; 3]>> {
        let chassis = self.chassis.get(&name.to_ascii_lowercase())?;
        let turned = |p: [f32; 3]| [-p[0], p[1], -p[2]];
        Some(
            chassis
                .package
                .parts
                .iter()
                .filter(|part| !part.cockpit)
                .flat_map(|part| {
                    part.indices.chunks_exact(3).filter_map(|t| {
                        let at = |i: u32| part.positions.get(i as usize).copied().map(turned);
                        Some([at(t[0])?, at(t[1])?, at(t[2])?])
                    })
                })
                .collect(),
        )
    }

    /// **Where a point of one part lands in the chassis's own frame**,
    /// posed as [`Self::draw`] poses it (the remade pivots, the lift onto
    /// the soles) before the body's pitch and heading: [`Self::anchor`]'s
    /// first half, and the cockpit camera's bob (`Client::eye_bob`).
    #[must_use]
    pub fn posed_point(
        &self,
        name: &str,
        model: &ChassisModel,
        posing: Posing<'_>,
        part: usize,
        point: [f32; 3],
    ) -> Option<[f64; 3]> {
        let chassis = self.chassis.get(&name.to_ascii_lowercase())?;
        let (pose, lift) = Self::posed(chassis, model, posing);
        let a = pose.affine(part)?;
        let p = point.map(f64::from);
        Some(std::array::from_fn(|r| {
            a[r][0] * p[0]
                + a[r][1] * p[1]
                + a[r][2] * p[2]
                + a[r][3]
                + if r == 1 { f64::from(lift) } else { 0.0 }
        }))
    }

    /// **Where a point of one part lands in the world**, posed exactly as
    /// [`Self::draw`] poses and places that part: the remade pivots, the
    /// lift onto the soles, the body's pitch and heading. The cockpit view
    /// anchors the player's remade body by it, the eye as this pose carries
    /// it against the camera's (ADR 0044).
    #[allow(clippy::too_many_arguments)]
    #[must_use]
    pub fn anchor(
        &self,
        name: &str,
        model: &ChassisModel,
        posing: Posing<'_>,
        part: usize,
        point: [f32; 3],
        position: [f32; 3],
        heading_degrees: f32,
        pitch_degrees: f32,
    ) -> Option<[f64; 3]> {
        let posed = self.posed_point(name, model, posing, part, point)?;
        let (hs, hc) = f64::from(heading_degrees).to_radians().sin_cos();
        let (ps, pc) = f64::from(pitch_degrees).to_radians().sin_cos();
        let heading = [[hc, 0., hs], [0., 1., 0.], [-hs, 0., hc]];
        let pitch = [[1., 0., 0.], [0., pc, -ps], [0., ps, pc]];
        let turn: [[f64; 3]; 3] = std::array::from_fn(|r| {
            std::array::from_fn(|c| (0..3).map(|k| heading[r][k] * pitch[k][c]).sum())
        });
        Some(std::array::from_fn(|r| {
            f64::from(position[r]) + (0..3).map(|k| turn[r][k] * posed[k]).sum::<f64>()
        }))
    }

    /// **One part torn off a remade Mech**, where the simulation has thrown
    /// it: the archive's arithmetic for a thrown part's faces
    /// (`Client::world_seen`), about `centre` (the archive part's, which the
    /// mover carries), turned to the heading the Mech stood at and then by
    /// the tumble `orientation`, at `position`. Every other part is left out,
    /// and the part is at its worst: it came off because its section died.
    #[allow(clippy::too_many_arguments)]
    pub fn draw_thrown(
        &self,
        name: &str,
        part: usize,
        centre: [f32; 3],
        heading_degrees: f32,
        orientation: [[f32; 3]; 3],
        position: [f32; 3],
        dress: &Dress,
        seconds: f32,
    ) -> Option<Draw> {
        let chassis = self.chassis.get(&name.to_ascii_lowercase())?;
        // The part, and the gun barrels cut from it.
        let slots: Vec<usize> = chassis
            .package
            .parts
            .iter()
            .enumerate()
            .filter(|(_, p)| p.index == part && !p.cockpit)
            .map(|(slot, _)| slot)
            .collect();
        if slots.is_empty() {
            return None;
        }
        let (s, c) = f64::from(heading_degrees).to_radians().sin_cos();
        let heading = [[c, 0., s], [0., 1., 0.], [-s, 0., c]];
        let turn: [[f64; 3]; 3] = std::array::from_fn(|r| {
            std::array::from_fn(|k| {
                (0..3)
                    .map(|j| f64::from(orientation[r][j]) * heading[j][k])
                    .sum()
            })
        });
        let rows: [[f64; 4]; 3] = std::array::from_fn(|r| {
            let mut row = [0.0; 4];
            row[..3].copy_from_slice(&turn[r]);
            row[3] = -(0..3)
                .map(|k| turn[r][k] * f64::from(centre[k]))
                .sum::<f64>();
            row
        });
        let mut parts = vec![None; chassis.package.parts.len()];
        for slot in slots {
            parts[slot] = Some(rows);
        }
        Some(Draw {
            model: model_for(chassis, dress),
            image: dress.insignia,
            position: position.map(f64::from),
            parts,
            constants: self.constants(name, chassis, dress, WORST, seconds),
            cockpit: Vec::new(),
            reach: crate::modern_shadows::MECH_REACH,
            heat: 0.0,
            muzzles: Vec::new(),
        })
    }

    /// The draw's constants for `dress` on `chassis` (`name`, its package's),
    /// worn by `wear`, at the mission's clock.
    fn constants(
        &self,
        name: &str,
        chassis: &Chassis,
        dress: &Dress,
        wear: [f32; 8],
        seconds: f32,
    ) -> Vec<[f32; 4]> {
        let Ok((schemes, _)) = remake::shared() else {
            return vec![[0.0; 4]; device::CONSTANTS];
        };
        let scheme = schemes
            .named(&dress.scheme)
            .or_else(|| schemes.named(mercs_campaign::livery::COMPANY_SCHEME))
            .unwrap_or(&schemes.schemes[0]);
        let insignia = dress
            .insignia
            .and_then(|i| self.insignia.get((i as usize).checked_sub(1)?));
        let visor = dress
            .visor
            .clone()
            .unwrap_or_else(|| remake::default_visor_for(name));
        let tint = remake::visors().map_or(remake::CLEAR_TINT, |v| v.tint(&visor));
        let shade = remake::visor_shade(&visor);
        let mut out = livery_constants(
            scheme,
            dress.number,
            insignia,
            chassis.glass_top,
            chassis.height,
            tint,
            shade,
        );
        out.extend(wear_constants(wear, chassis.hull, seconds));
        out
    }
}

/// The battle wear's constants, after the livery's: the eight sections'
/// wear, then the hull's offset and the clock; then the Mech's own light's
/// row (ADR 0233), none until the client sets it ([`Draw::glow`]), and its
/// gun barrels' ([`Mission::move_barrels`]).
fn wear_constants(wear: [f32; 8], hull: [f32; 3], seconds: f32) -> [[f32; 4]; 9] {
    [
        [wear[0], wear[1], wear[2], wear[3]],
        [wear[4], wear[5], wear[6], wear[7]],
        [hull[0], hull[1], hull[2], seconds],
        [0.0; 4],
        [0.0; 4],
        [0.0; 4],
        [0.0; 4],
        [0.0; 4],
        [0.0; 4],
    ]
}

/// **Where a section's sparks and flames come from**: ANCHORS_A_SECTION
/// points spread over its armour (not its glass), each the farthest from
/// those already chosen, with the way out of the surface there.
fn anchors_of(package: &remake::Package) -> Vec<device::Anchor> {
    let mut out = Vec::new();
    for section in 0..8u8 {
        let points: Vec<(usize, [f32; 3], [f32; 3])> = package
            .parts
            .iter()
            .enumerate()
            .filter(|(_, part)| part.section == Some(section) && !part.glass)
            .flat_map(|(slot, part)| {
                part.positions
                    .iter()
                    .zip(&part.normals)
                    .step_by(7)
                    .map(move |(p, n)| (slot, [-p[0], p[1], -p[2]], [-n[0], n[1], -n[2]]))
            })
            .collect();
        let Some(first) = points.first() else {
            continue;
        };
        let distance =
            |a: [f32; 3], b: [f32; 3]| (0..3).map(|i| (a[i] - b[i]).powi(2)).sum::<f32>();
        let mut chosen = vec![*first];
        while chosen.len() < ANCHORS_A_SECTION.min(points.len()) {
            let far = points
                .iter()
                .max_by(|a, b| {
                    let near = |p: &(usize, [f32; 3], [f32; 3])| {
                        chosen
                            .iter()
                            .map(|c| distance(c.1, p.1))
                            .fold(f32::MAX, f32::min)
                    };
                    near(a).total_cmp(&near(b))
                })
                .copied()
                .unwrap_or(*first);
            chosen.push(far);
        }
        for (slot, position, normal) in chosen {
            let seed = out.len() as f32 + 0.37;
            out.push(device::Anchor {
                position,
                normal,
                part: slot as u32 | u32::from(section) << device::SECTION_SHIFT,
                seed,
            });
        }
    }
    out
}

/// A package's rest pose as the device holds it: one vertex a corner, in the
/// archive's axes, each carrying its part's slot, whether it is glass, and
/// its part's section, which its battle wear is read by.
/// The eye dots' line in the log: their places, the panes' sizes, and the
/// slits drawn there (or the dots).
fn eye_dots_said(
    d: &crate::hardware::mech_glow::EyeDots,
    levers: &crate::hardware::mech_glow::Levers,
) -> String {
    let drawn = d.slits(levers).map_or("drawn as dots".to_owned(), |s| {
        format!(
            "slits {:.1} long, {:.1} thick, {} degrees down to the nose, halo {} \
             (MERCS_ATLAS_EYE_SHAPE, _LENGTH, _THICKNESS, _SLANT, _HALO)",
            s.half_length * 2.0,
            s.half_thickness * 2.0,
            levers.slit_slant,
            levers.slit_halo
        )
    });
    format!(
        "at {:?} and {:?}, radius {:.2}; panes {:.1} by {:.1} and {:.1} by {:.1} across and up; \
         {drawn}",
        d.centres[0],
        d.centres[1],
        d.radius,
        d.extents[0][0],
        d.extents[0][1],
        d.extents[1][0],
        d.extents[1][1],
    )
}

/// **A package's eye dots' places** (ADR 0233, `mech_glow::eye_dots_of`):
/// its glass's triangles in the device's vertex space, as [`model_of`] lays
/// its corners (a cockpit variant's left out), a dot's radius `size` of the
/// smaller pane width.
#[must_use]
pub fn eye_dots(
    package: &remake::Package,
    size: f32,
    inset: f32,
    drop: f32,
) -> Option<crate::hardware::mech_glow::EyeDots> {
    let triangles: Vec<[[f32; 3]; 3]> = package
        .parts
        .iter()
        .filter(|part| part.glass && !part.cockpit)
        .flat_map(|part| {
            part.indices.chunks_exact(3).filter_map(move |t| {
                let corner = |i: u32| {
                    let p = part.positions.get(i as usize)?;
                    Some([-p[0], p[1], -p[2]])
                };
                Some([corner(t[0])?, corner(t[1])?, corner(t[2])?])
            })
        })
        .collect();
    crate::hardware::mech_glow::eye_dots_of(&triangles, size, inset, drop)
}

fn model_of(package: &remake::Package) -> device::Model<'_> {
    let mut vertices = Vec::new();
    let mut indices = Vec::new();
    for (slot, part) in package.parts.iter().enumerate() {
        let first = vertices.len() as u32;
        let section = part.section.map_or(0xFF, u32::from).min(0xFF);
        let word = slot as u32
            | if part.glass { device::GLASS } else { 0 }
            | section << device::SECTION_SHIFT;
        for ((p, n), uv) in part.positions.iter().zip(&part.normals).zip(&part.uvs) {
            // The package's parts are in the bay's axes, turned about `y`
            // from the archive's; a mission's are the archive's.
            vertices.push(device::Vertex {
                position: [-p[0], p[1], -p[2]],
                normal: [-n[0], n[1], -n[2]],
                uv: *uv,
                part: word,
            });
        }
        indices.extend(part.indices.iter().map(|i| i + first));
    }
    device::Model {
        vertices,
        indices,
        anchors: anchors_of(package),
        maps: [
            &package.albedo,
            &package.normal,
            &package.orm,
            &package.paint_mask,
            &package.camo,
            &package.number,
            &package.insignia,
        ],
    }
}

/// The shader's holes, filled from `crate::remake`'s own constants.
fn shader_constants() -> Vec<(&'static str, String)> {
    vec![
        ("PAINT", format!("{:?}", remake::PAINT)),
        ("STRIPE_CUT_0", format!("{:?}", remake::STRIPE_CUTS[0])),
        ("STRIPE_CUT_1", format!("{:?}", remake::STRIPE_CUTS[1])),
        ("BLOTCH_CUT_0", format!("{:?}", remake::BLOTCH_CUTS[0])),
        ("BLOTCH_CUT_1", format!("{:?}", remake::BLOTCH_CUTS[1])),
        ("EDGE", format!("{:?}", remake::EDGE)),
        ("NUMBER_FILL", vec3(lin3(remake::NUMBER_FILL))),
        ("NUMBER_EDGE", vec3(lin3(remake::NUMBER_EDGE))),
        ("INSIGNIA_WEAR", format!("{:?}", remake::INSIGNIA_WEAR)),
        ("INSIGNIA_FADE", format!("{:?}", remake::INSIGNIA_FADE)),
        ("DIGITS", format!("{:?}", remake::DIGITS as f32)),
    ]
}

/// **The livery's constants**, in the shader's `Draw` order from `base` on:
/// the scheme's colours, linear, and its cuts; the number's digits; the
/// insignia's fit in its square; the glass's top and the Mech's height; the
/// coating's tint, linear, and its shade (`remade.wgsl`'s `draw.tint`).
fn livery_constants(
    scheme: &remake::Scheme,
    number: Option<u8>,
    insignia: Option<&image::RgbaImage>,
    glass_top: f32,
    height: f32,
    tint: [u8; 3],
    shade: f32,
) -> Vec<[f32; 4]> {
    let colour = |c: [u8; 3]| {
        let [r, g, b] = lin3(c);
        [r, g, b, 1.0]
    };
    let mut out = Vec::with_capacity(device::LIVERY);
    for i in 0..8 {
        out.push(scheme.base.get(i).map_or([0.0; 4], |c| colour(*c)));
    }
    let (outer, inner) = scheme
        .stripes
        .map_or(([0.0; 4], [0.0; 4]), |(o, i)| (colour(o), colour(i)));
    out.extend([outer, inner]);
    let (first, second) = scheme
        .blotches
        .map_or(([0.0; 4], [0.0; 4]), |(a, b)| (colour(a), colour(b)));
    out.extend([first, second, scheme.dark.map_or([0.0; 4], colour)]);
    out.push([
        scheme.stripe_cuts[0],
        scheme.stripe_cuts[1],
        scheme.blotch_cuts[0],
        scheme.blotch_cuts[1],
    ]);
    let blotches = match (scheme.blotches, scheme.dark) {
        (None, _) => 0.0,
        (Some(_), None) => 1.0,
        (Some(_), Some(_)) => 2.0,
    };
    out.push([
        scheme.base.len() as f32,
        if scheme.stripes.is_some() { 1.0 } else { 0.0 },
        blotches,
        scheme.blotch_dark,
    ]);
    let digits = number.map_or([0.0, 0.0], |n| [f32::from(n / 10 % 10), f32::from(n % 10)]);
    out.push([
        digits[0],
        digits[1],
        if number.is_some() { 1.0 } else { 0.0 },
        if insignia.is_some() { 1.0 } else { 0.0 },
    ]);
    let fit = insignia.map_or([1.0, 1.0], |image| {
        let (w, h) = (image.width() as f32, image.height() as f32);
        if w < h { [h / w, 1.0] } else { [1.0, w / h] }
    });
    out.push([fit[0], fit[1], glass_top, height]);
    let [r, g, b] = lin3(tint);
    out.push([r, g, b, shade]);
    out
}

fn vec3(c: [f32; 3]) -> String {
    format!("{:?}, {:?}, {:?}", c[0], c[1], c[2])
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A draw's height is the livery's, read back from its constants.
    #[test]
    fn a_draws_height_is_its_liverys() {
        let Ok((schemes, _)) = remake::shared() else {
            return;
        };
        let mut constants = livery_constants(
            &schemes.schemes[0],
            None,
            None,
            1500.0,
            1234.0,
            remake::CLEAR_TINT,
            1.0,
        );
        constants.extend(wear_constants([0.0; 8], [0.0; 3], 0.0));
        assert_eq!(constants.len(), device::CONSTANTS);
        let draw = Draw {
            model: 0,
            image: None,
            position: [0.0; 3],
            parts: Vec::new(),
            constants,
            cockpit: Vec::new(),
            reach: 0.0,
            heat: 0.0,
            muzzles: Vec::new(),
        };
        assert_eq!(draw.height(), 1234.0);
    }

    /// Every hole in the shader has a value, and no value is left over.
    #[test]
    fn the_shader_constants_fill_every_hole() {
        let mut source = device::SHADER_TEMPLATE.to_owned();
        for (name, value) in shader_constants() {
            let hole = format!("{{{{{name}}}}}");
            assert!(source.contains(&hole), "{hole} is not in the shader");
            source = source.replace(&hole, &value);
        }
        assert!(!source.contains("{{"));
        assert_eq!(
            livery_constants(
                &remake::shared().unwrap().0.schemes[0],
                Some(42),
                None,
                0.0,
                1.0,
                remake::CLEAR_TINT,
                1.0
            )
            .len(),
            device::LIVERY
        );
    }

    /// **The mission's livery is the bay's**: the shader's livery, drawn in
    /// the atlas's own space on the device, against `remake::compose` on the
    /// CPU, which is itself held to `camo_preview.py`'s shader. Three
    /// liveries: the company's with its insignia, a tiger scheme with a
    /// two-digit number, a blotched one with a dark and no marks.
    #[test]
    #[ignore = "needs an original MW2.PRJ in MERCS_PRJ, and a GPU"]
    fn the_shaders_livery_is_the_composed_one() {
        let bytes = std::fs::read(std::env::var("MERCS_PRJ").unwrap()).unwrap();
        let model = mercs_assets::chassis_model::geometry(&bytes, "commando", 1);
        let package = remake::load(&remake::root().join("commando"), "commando", &model).unwrap();
        let (schemes, digits) = remake::shared().unwrap();
        let insignia = remake::company_insignia(&bytes).unwrap();
        let mut hardware = crate::hardware::Hardware::headless(8, 8).expect("a GPU adapter");
        hardware
            .upload_remade(&device::Upload {
                models: vec![model_of(&package)],
                variants: Vec::new(),
                insignia: vec![&insignia],
                digits,
                sheet: None,
                sky: device::Sky {
                    sky: [0.0; 3],
                    ground: [0.0; 3],
                    sheet_mean: None,
                    horizon: [0.0; 3],
                },
                full_size: true,
                constants: shader_constants(),
                look: look_from_env(),
                eye_dots: None,
                lights: Vec::new(),
                archive: Vec::new(),
                archive_blend: None,
            })
            .unwrap();
        let blotched = schemes
            .schemes
            .iter()
            .find(|s| s.blotches.is_some() && s.dark.is_some())
            .expect("a scheme with blotches and a dark");
        for (scheme, number, marked) in [
            (schemes.named("roughriders").unwrap(), Some(7), true),
            (schemes.named("tiger desert").unwrap(), Some(42), true),
            (blotched, None, false),
        ] {
            let mut constants = livery_constants(
                scheme,
                number,
                marked.then_some(&insignia),
                0.0,
                1.0,
                remake::CLEAR_TINT,
                1.0,
            );
            constants.extend(wear_constants([0.0; 8], [0.0; 3], 0.0));
            let drawn = hardware
                .remade_atlas(0, &constants, marked.then_some(1))
                .unwrap();
            let composed = remake::compose(
                &package,
                &remake::Livery {
                    scheme,
                    number,
                    insignia: marked.then_some(&insignia),
                },
                digits,
            );
            assert_eq!(drawn.dimensions(), composed.dimensions());
            let (mut total, mut worst, mut over) = (0u64, 0u8, 0usize);
            for (a, b) in drawn.pixels().zip(composed.pixels()) {
                let d = (0..3).map(|i| a.0[i].abs_diff(b.0[i])).max().unwrap();
                total += u64::from(d);
                worst = worst.max(d);
                if d > 8 {
                    over += 1;
                }
            }
            let count = u64::from(drawn.width() * drawn.height());
            let mean = total as f64 / count as f64;
            println!(
                "{} {number:?}: mean difference {mean:.4}, worst {worst}, {over} texels over 8",
                scheme.name
            );
            assert!(mean < 0.15, "{}: mean difference {mean:.4}", scheme.name);
            // Measured 2026-09-26: a mean of 0.06 to 0.09 levels (0.108 on
            // the Commando baked again, 2026-12-24, no texel over 1) and a
            // worst of 1, the half floats of the insignia and the GPU's own
            // rounding.
            assert!(worst <= 2, "{}: a texel {worst} levels apart", scheme.name);
            assert_eq!(over, 0, "{}: texels differ by more than 8", scheme.name);
        }
    }

    /// **The dark face on the device is the bay's** (the owner's black skull
    /// for the bright schemes, 2026-11-22): the Atlas uploaded with its dark
    /// face as a variant, model 1, which draws desert as `remake::compose`
    /// does, and model 0 woodland; the variant's atlas is not the model's.
    #[test]
    #[ignore = "needs an original MW2.PRJ in MERCS_PRJ, and a GPU"]
    fn the_dark_face_is_drawn_by_scheme_on_the_device() {
        let bytes = std::fs::read(std::env::var("MERCS_PRJ").unwrap()).unwrap();
        let model = mercs_assets::chassis_model::geometry(&bytes, "atlas", 1);
        let package = remake::load(&remake::root().join("atlas"), "atlas", &model).unwrap();
        let dark = package.albedo_dark.as_ref().expect("the Atlas's dark face");
        let (schemes, digits) = remake::shared().unwrap();
        let mut hardware = crate::hardware::Hardware::headless(8, 8).expect("a GPU adapter");
        hardware
            .upload_remade(&device::Upload {
                models: vec![model_of(&package)],
                variants: vec![(0, dark)],
                insignia: Vec::new(),
                digits,
                sheet: None,
                sky: device::Sky {
                    sky: [0.0; 3],
                    ground: [0.0; 3],
                    sheet_mean: None,
                    horizon: [0.0; 3],
                },
                full_size: true,
                constants: shader_constants(),
                look: look_from_env(),
                eye_dots: None,
                lights: Vec::new(),
                archive: Vec::new(),
                archive_blend: None,
            })
            .unwrap();
        let mut drawn_by = |device_model: u32, name: &str| {
            let scheme = schemes.named(name).unwrap();
            let mut constants =
                livery_constants(scheme, Some(7), None, 0.0, 1.0, remake::CLEAR_TINT, 1.0);
            constants.extend(wear_constants([0.0; 8], [0.0; 3], 0.0));
            let drawn = hardware
                .remade_atlas(device_model, &constants, None)
                .unwrap();
            let composed = remake::compose(
                &package,
                &remake::Livery {
                    scheme,
                    number: Some(7),
                    insignia: None,
                },
                digits,
            );
            assert_eq!(drawn.dimensions(), composed.dimensions());
            let worst = drawn
                .pixels()
                .zip(composed.pixels())
                .map(|(a, b)| (0..3).map(|i| a.0[i].abs_diff(b.0[i])).max().unwrap())
                .max()
                .unwrap();
            println!("{name} on model {device_model}: worst {worst}");
            assert!(
                worst <= 2,
                "{name} on model {device_model}: a texel {worst} levels apart"
            );
            drawn
        };
        let desert_dark = drawn_by(1, "desert");
        drawn_by(0, "woodland");
        // The same livery on the model's own albedo is not the dark face's.
        let scheme = schemes.named("desert").unwrap();
        let mut constants =
            livery_constants(scheme, Some(7), None, 0.0, 1.0, remake::CLEAR_TINT, 1.0);
        constants.extend(wear_constants([0.0; 8], [0.0; 3], 0.0));
        let desert_own = hardware.remade_atlas(0, &constants, None).unwrap();
        let differ = desert_dark
            .pixels()
            .zip(desert_own.pixels())
            .filter(|(a, b)| a != b)
            .count();
        println!("desert: {differ} texels between the dark face and the model's own");
        assert!(differ > 10_000, "the variant draws the model's own albedo");
    }

    /// **Every kind of weapon leaves the muzzle its package draws for it**
    /// (ADR 0043, 2026-12-23): the Hunchback's autocannon and medium lasers
    /// and its head's small laser, fired walking. A shot from a location that
    /// names a muzzle has its tail on that muzzle's bore, where the barrel is
    /// now and not where it was when it fired; the head names none, so its
    /// shot is drawn where the simulation has it, which is the control.
    #[test]
    #[ignore = "needs an original MW2.PRJ in MERCS_PRJ"]
    fn every_weapon_leaves_its_drawn_muzzle() {
        use mercs_app::input::ActionState;
        use mercs_app::runner::Simulation as _;
        let path = std::env::var("MERCS_PRJ").unwrap();
        let bytes = std::fs::read(&path).unwrap();
        let mut ruleset = crate::campaign::resolved_ruleset(None);
        ruleset.presentation.mech_models = mercs_campaign::ruleset::MechModels::Remade;
        crate::campaign::pin_ruleset(Some(ruleset));
        let built = crate::build_mission(
            &bytes,
            &path,
            &["bet1scn1".to_owned()],
            Some("hnchback".to_owned()),
            None,
            crate::audio::SoundHost::null(&bytes),
        );
        crate::campaign::pin_ruleset(None);
        let Some(crate::MissionBuild { mut client, .. }) = built else {
            panic!("bet1scn1 should build")
        };
        client.runtime.pilots[0].mech.power = mercs_sim::movement::PowerState::default();
        let (own, count) = (
            client.runtime.player_shot_source(),
            client.runtime.pilots[0].mech.spec.weapons.len(),
        );
        // By slot: how many shots were seen near, and how many had a muzzle.
        let mut seen = vec![(0, 0); count];
        for tick in 0..2_400 {
            client
                .controller
                .select_weapon(Some(tick / (2_400 / count + 1)));
            client.runtime.pilots[0].mech.heat.current = 0.0;
            client.step(&ActionState {
                throttle: 1.0,
                fire: true,
                ..ActionState::default()
            });
            let shift = |entry: usize, shot: &mercs_sim::projectiles::Projectile| {
                client.drawn_muzzle_shift(entry, shot)
            };
            for (entry, shot) in client.runtime.projectiles.live_entries() {
                if shot.source != own || shot.elapsed_ticks > 2 {
                    continue;
                }
                let slot = usize::from(client.runtime.projectiles.launcher(entry).unwrap());
                seen[slot].0 += 1;
                let Some(by) = client.drawn_muzzle_shift(entry, shot) else {
                    continue;
                };
                seen[slot].1 += 1;
                let (head, length, way) =
                    crate::bolts::drawn_line(entry, shot, crate::bolts::reach_of(shot), &shift);
                let (p, v) = (shot.position, shot.velocity);
                #[allow(clippy::cast_precision_loss)]
                let t = shot.elapsed_ticks as f32;
                let muzzle = [
                    p.x - v.x * t + by[0],
                    p.y - v.y * t + by[1],
                    p.z - v.z * t + by[2],
                ];
                let off = (0..3)
                    .map(|i| (head[i] - way[i] * length - muzzle[i]).powi(2))
                    .sum::<f32>()
                    .sqrt();
                assert!(
                    (off - 60.0).abs() < 1.0,
                    "slot {slot}: {off} from its muzzle"
                );
                // The muzzle drawn is over where the simulation fires from
                // now, however far the Mech has walked since. Across the
                // ground alone: the planted walk sets the drawn hull's height
                // by its feet, here up to 220 below the simulation's, while
                // the muzzle stays 25 to 65 from the archive's origin on the
                // drawn rig (`MERCS_DRAWN_MUZZLE_TRACE`, 2026-12-23), whose
                // reach is checked as the package loads.
                let now = client.runtime.posed_muzzle(own, slot).unwrap();
                let far = (muzzle[0] - now.x).hypot(muzzle[2] - now.z);
                assert!(far < 100.0, "slot {slot}: its muzzle {far} from its origin");
            }
        }
        let head = |slot: usize| {
            let mech = &client.runtime.pilots[0].mech;
            mech.spec.weapons[slot].location_under(client.runtime.mek_join) == Some(0)
        };
        for (slot, (near, drawn)) in seen.iter().enumerate() {
            assert!(*near > 0, "slot {slot} fired");
            assert_eq!(*drawn, if head(slot) { 0 } else { *near }, "slot {slot}");
        }
        assert_eq!((0..count).filter(|s| head(*s)).count(), 1, "the control");
    }

    /// **Drawing remade Mechs leaves the flight as it was** (ADR 0043, *What
    /// must be tested*: they are presentation, so the simulation must not
    /// move). The same flight twice on `bet1scn1` with the player's
    /// Commando, walking, turning and firing, with the scene's AI Commando
    /// shot to death so its wreck and its thrown parts are drawn too: once
    /// drawing the remade Mechs every frame on the hardware device, once the
    /// archive's. The whole simulation's state is folded at the end and the
    /// two must agree to the bit.
    ///
    /// The soak itself runs in `mercs-app`, which the architecture test
    /// keeps free of the remake, so setting `MERCS_MECHS` there could move
    /// nothing and would test nothing; this flies the client, where remade
    /// Mechs are drawn.
    #[test]
    #[ignore = "needs an original MW2.PRJ in MERCS_PRJ, and a GPU"]
    fn drawing_remade_mechs_leaves_the_flight_as_it_was() {
        use mercs_app::input::ActionState;
        let path = std::env::var("MERCS_PRJ").unwrap();
        let bytes = std::fs::read(&path).unwrap();
        // **Remade Mechs by the flight's own ruleset**, pinned on this
        // thread as a replay pins its recording's, rather than by
        // `MERCS_MECHS`, which every other test's flight would read (H2).
        let mut ruleset = crate::campaign::resolved_ruleset(None);
        ruleset.presentation.mech_models = mercs_campaign::ruleset::MechModels::Remade;
        let fly = |remade: bool, turn: f32| -> (u64, usize) {
            crate::campaign::pin_ruleset(Some(ruleset));
            let built = crate::build_mission(
                &bytes,
                &path,
                &["bet1scn1".to_owned()],
                Some("commando".to_owned()),
                None,
                crate::audio::SoundHost::null(&bytes),
            );
            crate::campaign::pin_ruleset(None);
            let Some(crate::MissionBuild { mut client, .. }) = built else {
                panic!("bet1scn1 should build")
            };
            let mut device = crate::hardware::Hardware::headless(480, 300).expect("a GPU adapter");
            device.upload_images(&client.world.images);
            if remade {
                let mission = client.remade.as_ref().expect("the Commando drawn remade");
                mission.upload(&mut device).unwrap();
            } else {
                client.remade = None;
            }
            let mut layer = mercs_render::raster::Framebuffer::new(480, 300);
            let mut session = mercs_app::session::Session::new(
                mercs_app::clock::StepAccumulator::new(mercs_app::SIMULATION_STEP_MICROSECONDS, 64),
            );
            let mut recorder = mercs_app::replay::Recorder::new(0);
            let held = ActionState {
                throttle: 1.0,
                turn,
                torso_pan: 0.5,
                fire: true,
                ..ActionState::default()
            };
            let target = client
                .runtime
                .ai
                .iter()
                .find(|a| {
                    client
                        .actor_chassis
                        .get(a.actor_index)
                        .is_some_and(|c| c == "commando")
                })
                .map(|a| a.actor_index)
                .expect("an AI Commando");
            let handle = client.runtime.actor_handles[target].expect("a handle");
            let mut drawn = 0;
            for frame in 0..1_200 {
                // From four seconds in, the AI Commando is shot at its head
                // until it dies, the same shots in both flights.
                if frame >= 240
                    && frame % 4 == 0
                    && let Some(at) = client.runtime.world.position(handle)
                {
                    use mercs_sim::{movement::Vector3, projectiles};
                    let to = Vector3 {
                        y: at.y + 850.0,
                        ..at
                    };
                    let from = Vector3 {
                        x: to.x + 3000.0,
                        ..to
                    };
                    let source = client.runtime.player_shot_source();
                    client.runtime.projectiles.spawn(projectiles::Spawn {
                        position: from,
                        velocity: Vector3 {
                            x: -375.0,
                            y: 0.0,
                            z: 0.0,
                        },
                        acceleration: Vector3::default(),
                        damage: 20.0,
                        heat_payload: 0.0,
                        source,
                        impact_effect: -1,
                        lifetime_ticks: 30,
                        cadence_remainder: 0,
                        weapon_type: 0,
                        streak: false,
                        carries_light: false,
                        target: None,
                    });
                }
                let stepped = session.frame(&mut client, &mut recorder, 16_667, held);
                if let mercs_app::session::Frame::Stepped(due) = stepped {
                    client.sky.advance(due);
                }
                crate::compose_hardware(
                    &mut device,
                    &client,
                    crate::ViewMode::Chase,
                    None,
                    &mut layer,
                )
                .unwrap();
                drawn += client.remade.as_ref().map_or(0, |_| 1);
            }
            assert!(
                client
                    .runtime
                    .ai
                    .iter()
                    .any(|a| a.actor_index == target && a.mech.destroyed),
                "the AI Commando should be a wreck by the end"
            );
            // FNV-1a over everything the simulation holds that a draw could
            // disturb: every Mech's place, heading, pitch, heat and sections,
            // its death, the thrown parts, the shots in flight, the tick.
            let mut hash = 0xcbf2_9ce4_8422_2325u64;
            let mut fold = |value: u64| {
                for byte in value.to_le_bytes() {
                    hash ^= u64::from(byte);
                    hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
                }
            };
            let mechs = std::iter::once(&client.runtime.pilots[0].mech)
                .chain(client.runtime.ai.iter().map(|a| &a.mech));
            for mech in mechs {
                for v in [
                    mech.position.x,
                    mech.position.y,
                    mech.position.z,
                    mech.heading_degrees,
                    mech.pitch_degrees,
                    mech.heat.current,
                ] {
                    fold(u64::from(v.to_bits()));
                }
                for s in &mech.sections {
                    for v in [s.front_armor, s.rear_armor, s.internal] {
                        fold(u64::from(v.to_bits()));
                    }
                }
                fold(u64::from(mech.destroyed) | u64::from(mech.scattered) << 1);
            }
            for part in client.runtime.effects.parts() {
                for v in [part.position.x, part.position.y, part.position.z] {
                    fold(u64::from(v.to_bits()));
                }
            }
            fold(client.runtime.projectiles.live_entries().count() as u64);
            fold(client.runtime.tick as u64);
            (hash, drawn)
        };
        let (remade, drawn) = fly(true, 0.25);
        let (archive, _) = fly(false, 0.25);
        // The control: the fold tells two flights apart when one is flown
        // differently, by a hundredth of the turn.
        let (nudged, _) = fly(false, 0.26);
        println!(
            "remade {remade:#018x} over {drawn} frames drawn remade, archive {archive:#018x}, nudged {nudged:#018x}"
        );
        assert_eq!(drawn, 1_200, "every frame drew the remade Mechs");
        assert_ne!(archive, nudged, "the fold should see a different flight");
        assert_eq!(remade, archive, "drawing remade Mechs moved the simulation");
    }
}
