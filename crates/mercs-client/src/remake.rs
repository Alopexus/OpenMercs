//! A remade Mech (ADR 0043): its package read and validated against the
//! player's archive, and dressed in a livery for the shell.
//!
//! **The package is the owner's authored work** under `assets/remake/<chassis>/`
//! (`MERCS_REMAKE` points at another copy), written by `tools/remake/export.py`:
//! `model.glb` (each drawn part in its own node's frame), seven maps (and a
//! dark face's albedo where a package has one, [`Package::albedo_dark`]),
//! and `remake.json`. It carries no archive numbers, so an unmoved node's position
//! comes from the archive here, from [`ChassisModel::node_origin`], the
//! most-detailed-level table the pipeline's `parts.json` was measured from.
//! Anything a package gets wrong is refused with a reason, and the chassis
//! draws the archive's.
//!
//! **The livery is composed on the CPU, into the albedo, at load**, by the
//! runtime shader's own arithmetic (`tools/remake/camo_preview.py`, the
//! reference): the scheme's colour from `camo.png`'s fields tints the paint
//! under `paint_mask.png`, then the unit number from `number.png`'s slots and
//! the digit strip, then the insignia from `insignia.png`'s slots, flaked by
//! their wear. Composed per atlas texel rather than per fragment, the number
//! and the insignia are drawn at the atlas's resolution (an insignia about 89
//! texels across on the Commando), which is more than the bay shows them at.
//!
//! Hardware only, and drawn where the flight's *Mech models* setting says
//! the remade: Enhanced's column since `RULE` version 51 (B13, ADR 0071),
//! Classic's never; `MERCS_MECHS=remade|archive` is its lever (ADR 0043,
//! section 2). **Where packages are found** ([`root`]): `MERCS_REMAKE`
//! where it is set, else a [`BESIDE_EXE`] folder beside the running
//! executable where there is one (the owner's Q26 of stage 9, B14), else
//! the build tree's `assets/remake` baked in at compile time; a copy with
//! none of them draws the archive's, and says so once.
use mercs_assets::chassis_model::ChassisModel;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

pub const FORMAT: &str = "mercs-remake-package/1";
/// A package's ceilings (ADR 0043, section 3).
const MAX_TRIANGLES: usize = 60_000;
const MAX_MAP: u32 = 4096;
/// The fit's cap on a moved hinge (`fit_parts.py`), and a moved node past it
/// is refused: the rig check is the export's, this is its guard. A hinge past
/// it no longer sits on the original's joint, so the planted walk times such
/// a chassis's loops on the archive's hinges (`mech_gait::timed_on_archive`).
pub(crate) const MOVE_CAP: f32 = 40.5;
/// A forced package's cap on a moved hinge (`export.py --force`), for one
/// whose forcing left every fire origin, the eye and every hinge they turn
/// about within `RIG_LIMIT` (but a hinge the owner moved): the Panther's
/// knees moved 62.6 onto its shins' cylinders and its torso hinge 51 onto its
/// waist (the owner, 2026-11-15). Past this a hinge is a mistake, forced or
/// not.
const FORCED_MOVE_CAP: f32 = 80.0;
/// A forced package's cap on a moved hinge that **turns no watched point**:
/// no fire origin and not the eye hangs from it or below it, so its move
/// parts no shot and no view from the simulation's. The Atlas's heels, each
/// moved 117.2 onto the remade foot's pin (the owner, 2026-11-22: a hinge
/// with nothing watched below it may go further; every other keeps 80).
const FORCED_LEAF_MOVE_CAP: f32 = 120.0;

/// The most a package may move one node: the fit's cap unless the export
/// was forced with its muzzles kept ([`forced_with_muzzles_kept`]); then
/// [`FORCED_MOVE_CAP`] for a hinge a fire origin or the eye turns about,
/// and [`FORCED_LEAF_MOVE_CAP`] for one that turns neither.
fn move_cap(forced_with_muzzles_kept: bool, turns_a_watched_point: bool) -> f32 {
    match (forced_with_muzzles_kept, turns_a_watched_point) {
        (false, _) => MOVE_CAP,
        (true, true) => FORCED_MOVE_CAP,
        (true, false) => FORCED_LEAF_MOVE_CAP,
    }
}

/// Every node a fire origin or the eye turns about: each one's own node and
/// its ancestors, by rebased instance key (the keys `moved_nodes` uses).
/// Empty for a model that authors none, which [`load`] reads as every node
/// turning one.
fn watched_nodes(model: &ChassisModel) -> BTreeSet<i32> {
    (0..model.fire_origin_nodes.len())
        .flat_map(|location| model.fire_origin_chain(location))
        .chain(model.eye_chain())
        .map(|(key, _)| key)
        .collect()
}
/// The most a fire origin, the eye or a hinge they turn about may move
/// (`export.py`'s RIG_LIMIT, the owner's 10 units).
const RIG_LIMIT: f64 = 10.0;
/// The farthest a drawn muzzle (`remake.json`'s `drawn_muzzles`) may stand
/// from the archive's fire origin it is drawn for: a shot eases from the
/// drawn barrel onto the simulation's line over its first
/// `bolts::DRAWN_MUZZLE_EASE`, and from farther its bolt would bend visibly.
/// The Panther's PPC barrel is 87.9 from it (the owner shortened the
/// forearm; the arm stands 63 outboard of the archive's), and the six tubes
/// in its chest 170 to 180 behind the SRM's (150 until 2026-12-24, on the
/// owner's word: its missiles began 1.7 m ahead of them).
const DRAWN_MUZZLE_REACH: f32 = 185.0;
const ATLAS_MAPS: [&str; 7] = [
    "albedo.png",
    "orm.png",
    "normal.png",
    "paint_mask.png",
    "camo.png",
    "number.png",
    "insignia.png",
];

// The runtime shader's constants, `camo_preview.py`'s, to the digit. The
// mission's shader takes them from here (`crate::remake_mission`).
pub const PAINT: f32 = 0.20;
pub const STRIPE_CUTS: [f32; 2] = [0.60, 0.74];
pub const BLOTCH_CUTS: [f32; 2] = [0.52, 0.53];
pub const BLOTCH_DARK: f32 = 0.60;
pub const EDGE: f32 = 0.015;
pub const NUMBER_FILL: [u8; 3] = [222, 218, 204];
pub const NUMBER_EDGE: [u8; 3] = [24, 24, 24];
pub const INSIGNIA_WEAR: f32 = 0.95;
pub const INSIGNIA_FADE: f32 = 0.08;
/// The digit strip's cells.
pub const DIGITS: u32 = 10;

crate::flight_switch::flight_switch! {
    /// The career's *Mech models* setting (ADR 0043, section 2), as the
    /// shell or the flight last set it. A flight's switch (`flight_switch`):
    /// each test thread's own under test.
    static CAREER_MODELS: bool = false;
}

/// Set what the career's presentation says: the shell each frame, a flight
/// from its resolved rules when it is built.
pub fn set_career_models(remade: bool) {
    CAREER_MODELS.set(remade);
}

crate::flight_switch::flight_switch! {
    /// **The flight's ruleset already holds `MERCS_MECHS`** (a restarted
    /// flight, `preset_restart`; B12): the career's switch, which the
    /// flight set from that ruleset, is read alone, so a restart as Classic
    /// draws the Mechs its ruleset says (the owner's note 4 of stage 7) and
    /// not the lever the launch was flown with. A flight's switch.
    static LEVER_RESOLVED: bool = false;
}

/// Set by `preset_restart` for a restarted flight.
pub fn set_lever_resolved(resolved: bool) {
    LEVER_RESOLVED.set(resolved);
}

/// **Whether remade Mechs are drawn**: `MERCS_MECHS=remade` or `=archive`
/// where it is set, the lever over the career, and otherwise the career's
/// *Mech models* ([`set_career_models`]): the remade under Enhanced's
/// column since `RULE` version 51 (the owner's Q13 of stage 8), each
/// chassis with no package drawing the archive's; the archive's under
/// Classic's. A restarted flight reads
/// its ruleset's alone ([`set_lever_resolved`]). **The cockpit follows**:
/// the remade interior is drawn only for a player drawn remade
/// (`remake_mission::Mission::with_cockpit`), so archive Mechs fly the
/// archive's cockpit shell.
pub fn enabled() -> bool {
    if LEVER_RESOLVED.get() {
        return CAREER_MODELS.get();
    }
    match std::env::var("MERCS_MECHS") {
        Ok(v) if v.eq_ignore_ascii_case("remade") => true,
        Ok(v) if v.eq_ignore_ascii_case("archive") || v.eq_ignore_ascii_case("classic") => false,
        _ => CAREER_MODELS.get(),
    }
}

/// **The folder beside the executable a copied build's packages are found
/// in**: `remake/<chassis>/`, as the repository's `assets/remake/<chassis>/`
/// (the owner's Q26 of stage 9, "yes"; B14, ADR 0083). A sibling of the
/// shipped textures' `texture-cache-bc7`.
pub const BESIDE_EXE: &str = "remake";

/// Where [`root`] found the packages, in the order it asks: `MERCS_REMAKE`,
/// the review launcher's `-MechRoot`, taken as given; [`BESIDE_EXE`] beside
/// the running executable, where it is a folder; the build tree's
/// `assets/remake`, baked in at compile time; or none of them, the build
/// tree's path, which is gone, so every chassis draws the archive's. Every
/// folder a copied build carries is found in this order (`crate::bundled`,
/// B15).
pub use crate::bundled::RootFrom;

/// **Where packages are**: `MERCS_REMAKE` where it is set and not empty;
/// else [`BESIDE_EXE`] beside the running executable where that is a
/// folder, so a copied build carrying its packages draws them with no
/// launcher and no source tree; else the build tree's `assets/remake`. Says
/// which once, and again whenever the answer changes.
pub fn root() -> PathBuf {
    let built = crate::bundled::REMAKE.built();
    let exe = crate::bundled::launch_exe();
    let (path, from) = root_from(std::env::var_os("MERCS_REMAKE"), exe.as_deref(), built);
    static SAID: Mutex<Option<PathBuf>> = Mutex::new(None);
    let mut said = SAID.lock().unwrap_or_else(|e| e.into_inner());
    if said.as_ref() != Some(&path) {
        println!("{}", root_line(&path, from, exe.as_deref()));
        *said = Some(path.clone());
    }
    path
}

/// [`root`]'s order, from its inputs: every bundled folder's
/// (`crate::bundled::root_from`).
fn root_from(
    lever: Option<std::ffi::OsString>,
    exe: Option<&Path>,
    built: PathBuf,
) -> (PathBuf, RootFrom) {
    crate::bundled::root_from(lever, exe, BESIDE_EXE, built)
}

/// The log line saying where [`root`] found the packages.
fn root_line(path: &Path, from: RootFrom, exe: Option<&Path>) -> String {
    let beside = exe.and_then(Path::parent).map_or_else(
        || BESIDE_EXE.to_owned(),
        |dir| dir.join(BESIDE_EXE).display().to_string(),
    );
    match from {
        RootFrom::Lever => format!("remake: packages from MERCS_REMAKE, {}", path.display()),
        RootFrom::BesideExe => format!(
            "remake: packages {}, {}",
            crate::bundled::BESIDE_WORDS,
            path.display()
        ),
        RootFrom::BuildTree => format!(
            "remake: packages from the build tree, {} (MERCS_REMAKE unset, no {beside})",
            path.display()
        ),
        RootFrom::Nowhere => format!(
            "remake: no packages found (MERCS_REMAKE unset, no {beside}, the build tree's {} gone): every chassis draws the archive's",
            path.display()
        ),
    }
}

/// One drawn part, in the preview's frame (archive units, the archive's
/// world axes after [`mercs_assets::chassis_model::to_world_axes`]).
pub struct Part {
    /// The archive's part it stands for, as an index into the chassis's
    /// `part_names`, which a pose and the hidden sections are indexed by.
    pub index: usize,
    pub section: Option<u8>,
    pub glass: bool,
    /// **A cockpit variant** (`remake.json`'s `cockpit_parts`, the mesh
    /// `<part>@cockpit`): its archive part less the cabin round the eye,
    /// drawn from the player's own cockpit alone, in place of the part the
    /// cockpit view hides (the Timber Wolf's torso, so its pods show past
    /// the canopy's glass to a leaning head). After every ordinary part.
    pub cockpit: bool,
    /// **A gun barrel of its own** ([`Package::barrels`]' place): cut from
    /// its arm so it can slide back into it (`crate::barrels`); its `index`
    /// and section are the arm's, so it is hidden, lost and thrown with it.
    pub barrel: Option<usize>,
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    pub uvs: Vec<[f32; 2]>,
    pub indices: Vec<u32>,
}

/// A validated package: its parts placed on the archive's rig, and its maps.
pub struct Package {
    pub parts: Vec<Part>,
    /// The nodes the fit moved, and where to: the owner's hinges. Every other
    /// node sits at the archive's `node_origin`.
    pub moved: BTreeMap<i32, [f32; 3]>,
    /// **Where the drawn barrels' tips are**, by fire location (an index
    /// into the archive's `fire_origins`): the shots the simulation fires
    /// from that location's origin are drawn from here, easing onto the
    /// simulation's line (`bolts::DRAWN_MUZZLE_EASE`). One location may name
    /// several (the Warhawk's arms, two barrels each): its weapons take them
    /// in turn ([`barrel_of`]). Empty for a package whose barrels stand on
    /// the archive's origins.
    pub muzzles: BTreeMap<usize, Vec<DrawnMuzzle>>,
    /// **The gun barrels cut from its arms** ([`Barrel`]), none for most.
    pub barrels: Vec<Barrel>,
    /// **Its own walk** (`remake.json`'s `gait`, written by `export.py
    /// --gait`): `Tuning`'s fields by name over the game's defaults, for this
    /// chassis alone (the Crab's, tuned in the IK lab with the owner,
    /// 2026-12-02). Empty: the walk every chassis has.
    pub gait: BTreeMap<String, f32>,
    pub albedo: image::RgbaImage,
    /// **The albedo with the dark face** (`albedo_dark.png`, where
    /// `remake.json`'s maps name it; `export.py --dark-face`), worn under a
    /// scheme marked [`Scheme::dark_face`]. Every other map is the
    /// albedo's: the export holds the dark painting's to them.
    pub albedo_dark: Option<image::RgbaImage>,
    pub normal: image::RgbaImage,
    pub orm: image::RgbaImage,
    pub paint_mask: image::RgbaImage,
    pub camo: image::RgbaImage,
    pub number: image::RgbaImage,
    pub insignia: image::RgbaImage,
}

impl Package {
    /// The albedo a scheme wears: the dark face's for a scheme marked for
    /// it, where the package has one; its own otherwise.
    pub fn albedo_for(&self, scheme: &Scheme) -> &image::RgbaImage {
        match (&self.albedo_dark, scheme.dark_face) {
            (Some(dark), true) => dark,
            _ => &self.albedo,
        }
    }
}

/// The dark face's albedo, the one map a package may leave out: read where
/// `remake.json`'s maps name it, and then held to the atlas's size.
const DARK_FACE_MAP: &str = "albedo_dark.png";

/// **A drawn barrel's tip** (`remake.json`'s `drawn_muzzles`, written by
/// `export.py --drawn-muzzle`; the owner, 2026-11-16: "I want the shots to
/// come from the barrel"). The simulation keeps firing from the archive's
/// origin (ADR 0043); only what is drawn of the shot starts here.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DrawnMuzzle {
    /// The fire origin's node, by rebased key (`65561`, the Panther's PPC).
    pub node: i32,
    /// The archive part it rides on, as an index into the chassis's
    /// `part_names`: the first part up the origin's chain (its arm).
    pub part: usize,
    /// The tip at rest, in the archive model's axes (a mission's, as
    /// `RemadeMission::posed_point` takes a point).
    pub at: [f32; 3],
}

/// **A package's own walk** (`remake.json`'s `gait`): each name a field's
/// (lower case, letters, digits and underscores; the mission holds each to
/// the walk's own fields, `mech_gait::tuning_field`), each value finite and
/// not below zero. None named is the walk every chassis has.
fn gait_settings(manifest: &Value) -> Result<BTreeMap<String, f32>, String> {
    let mut gait = BTreeMap::new();
    for (name, value) in manifest["gait"].as_object().into_iter().flatten() {
        if name.is_empty()
            || !name
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
        {
            return Err(format!("gait: {name:?} is no field's name"));
        }
        #[allow(clippy::cast_possible_truncation)]
        let v = value
            .as_f64()
            .map(|v| v as f32)
            .filter(|v| v.is_finite() && *v >= 0.0)
            .ok_or_else(|| format!("gait: {name} is not a number of zero or more"))?;
        gait.insert(name.to_ascii_lowercase(), v);
    }
    Ok(gait)
}

/// **A gun barrel that slides and glows** (`remake.json`'s `barrels`;
/// `crate::barrels`): the fire location whose weapons it carries and its
/// place among that location's drawn muzzles ([`barrel_of`]), and its tip at
/// rest in the archive model's axes. It lies along the Mech's way ahead.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Barrel {
    pub location: usize,
    pub nth: usize,
    pub tip: [f32; 3],
}

/// The most barrels a package may have: the shader's row holds four.
pub const MAX_BARRELS: usize = 4;

/// A manifest's barrel and the name of the part it is cut from: its tip must
/// be the drawn muzzle's it stands for, to a tenth of a unit.
fn barrel_of_entry<'a>(
    entry: &'a Value,
    manifest: &Value,
    model: &ChassisModel,
) -> Result<(Barrel, &'a str), String> {
    let name = entry["part"].as_str().ok_or("a barrel names no part")?;
    let muzzle = entry["muzzle"].as_i64().ok_or("a barrel names no muzzle")?;
    let tip: Vec<f32> = entry["tip"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|v| v.as_f64().map(|v| v as f32))
        .collect();
    let [x, y, z] = tip[..] else {
        return Err(format!("{name}: a barrel's tip is not three numbers"));
    };
    let (key, named) = manifest["drawn_muzzles"]
        .as_object()
        .into_iter()
        .flatten()
        .find(|(_, m)| m["authored_key"].as_i64() == Some(muzzle))
        .ok_or_else(|| format!("{name}: a barrel's muzzle {muzzle} is not a drawn one"))?;
    let location = key
        .parse::<i32>()
        .ok()
        .and_then(|node| {
            model
                .fire_origin_nodes
                .iter()
                .position(|n| *n == Some(node))
        })
        .ok_or_else(|| format!("{name}: a barrel's muzzle is no fire origin's"))?;
    let near = |p: &Value| {
        p.as_array().is_some_and(|p| {
            p.len() == 3
                && p.iter()
                    .zip([x, y, z])
                    .all(|(a, b)| a.as_f64().is_some_and(|a| (a as f32 - b).abs() < 0.1))
        })
    };
    let nth = std::iter::once(&named["position"])
        .chain(named["more"].as_array().into_iter().flatten())
        .position(near)
        .ok_or_else(|| format!("{name}: a barrel's tip is none of its muzzle's"))?;
    let tip = [x, y, z];
    Ok((Barrel { location, nth, tip }, name))
}

/// **The drawn muzzles a package names**, each checked against the archive:
/// its node one of the chassis's fire origins, within
/// [`DRAWN_MUZZLE_REACH`] of it, and on a part the package draws (the first
/// up the origin's chain). An entry's `position` is its first barrel's tip
/// and its `more` the others', in the order the weapons take them. None
/// named is none drawn.
fn drawn_muzzles(
    manifest: &Value,
    model: &ChassisModel,
    drawn: &BTreeSet<usize>,
) -> Result<BTreeMap<usize, Vec<DrawnMuzzle>>, String> {
    let mut muzzles = BTreeMap::new();
    for (key, entry) in manifest["drawn_muzzles"].as_object().into_iter().flatten() {
        let node: i32 = key
            .parse()
            .map_err(|_| "a drawn muzzle's key is not a number")?;
        let location = model
            .fire_origin_nodes
            .iter()
            .position(|n| *n == Some(node))
            .ok_or_else(|| format!("drawn muzzle {node} is no fire origin's node"))?;
        let origin = model
            .node_origin(node)
            .ok_or("a drawn muzzle's origin has no place in the archive")?;
        let part = model
            .fire_origin_chain(location)
            .iter()
            .find_map(|(k, _)| model.part_nodes.iter().position(|p| p.node_key == *k))
            .filter(|part| drawn.contains(part))
            .ok_or_else(|| format!("drawn muzzle {node} rides on no part the package draws"))?;
        let more = match &entry["more"] {
            Value::Null => &[][..],
            more => more
                .as_array()
                .ok_or("a drawn muzzle's other barrels are not a list")?,
        };
        let mut barrels = Vec::with_capacity(1 + more.len());
        for position in std::iter::once(&entry["position"]).chain(more) {
            let at: Vec<f32> = position
                .as_array()
                .ok_or("a drawn muzzle has no position")?
                .iter()
                .filter_map(|v| v.as_f64().map(|v| v as f32))
                .collect();
            let [x, y, z] = at[..] else {
                return Err("a drawn muzzle's position is not three numbers".into());
            };
            let reach =
                ((x - origin[0]).powi(2) + (y - origin[1]).powi(2) + (z - origin[2]).powi(2))
                    .sqrt();
            if !reach.is_finite() || reach > DRAWN_MUZZLE_REACH {
                return Err(format!(
                    "drawn muzzle {node} stands {reach:.1} from its fire origin, past {DRAWN_MUZZLE_REACH}"
                ));
            }
            barrels.push(DrawnMuzzle {
                node,
                part,
                at: [x, y, z],
            });
        }
        muzzles.insert(location, barrels);
    }
    Ok(muzzles)
}

/// **Which of an arm's `barrels` weapon `slot` fires from** (the owner,
/// 2026-12-22, of the Warhawk's two in each arm: "one should fire from each
/// barrel ... and otherwise split any other weapons placed in the arms
/// between the two barrels"): the weapons at one fire location take its
/// barrels in turn, in the order the Mech carries them, whatever they are
/// and whether or not they still work. `locations` is each weapon's, by slot.
#[must_use]
pub fn barrel_of<L: PartialEq>(locations: &[Option<L>], slot: usize, barrels: usize) -> usize {
    let Some(Some(mine)) = locations.get(slot) else {
        return 0;
    };
    let before = locations[..slot]
        .iter()
        .filter(|l| l.as_ref() == Some(mine))
        .count();
    before % barrels.max(1)
}

/// **Which of a launcher's `tubes` a missile leaves**: a salvo's take them in
/// turn from the one its weapon has ([`barrel_of`], `first`), each by the tick
/// it left at, `cadence` ticks after the one before it.
#[must_use]
pub fn tube_of(first: usize, left: i32, cadence: i32, tubes: usize) -> usize {
    let along = left.max(0) / cadence.max(1);
    (first + usize::try_from(along).unwrap_or(0)) % tubes.max(1)
}

/// **What a remade Mech wears**: a scheme by name, a unit number, an
/// insignia, and its windscreen's coating by name. The player's choices for
/// an owned Mech (ADR 0043, section 8); [`Dress::market`] for one nobody owns.
#[derive(Clone)]
pub struct Dress {
    pub scheme: String,
    pub number: Option<u8>,
    pub insignia: Option<Arc<image::RgbaImage>>,
    pub visor: String,
}

impl Dress {
    /// **A Mech nobody owns**: the scheme an unremapped archive Mech shows,
    /// the original's scheme 0 through the mapping, no number and no
    /// insignia, since it belongs to no one's company.
    pub fn market(chassis: &str) -> Self {
        Self {
            scheme: shared().map_or_else(|_| String::new(), |(s, _)| s.classic[0].clone()),
            number: None,
            insignia: None,
            visor: default_visor_for(chassis),
        }
    }

    /// **An owned Mech in its livery**: the scheme, the number and the
    /// coating the player chose or the defaults (`crate::shell`'s `livery`),
    /// and the company's insignia, or `crest` where the career has one.
    pub fn owned(
        bytes: &[u8],
        scheme: String,
        number: u8,
        visor: String,
        crest: Option<image::RgbaImage>,
    ) -> Self {
        Self {
            scheme,
            number: Some(number),
            insignia: crest.or_else(|| company_insignia(bytes)).map(Arc::new),
            visor,
        }
    }

    /// **The glass's colour in the bay**: the coating's tint against the
    /// clear coating's, linear and scaled so its brightest channel is one, so
    /// a clear windscreen is drawn as it was before coatings existed and a
    /// tinted one takes its colour without growing brighter; a shaded one
    /// (`dark`) darker by its shade.
    pub fn bay_tint(&self) -> [f32; 3] {
        let tint = visors().map_or(CLEAR_TINT, |v| v.tint(&self.visor));
        let shade = visors().map_or(1.0, |v| v.shade(&self.visor));
        let ratio: [f32; 3] =
            std::array::from_fn(|i| linear(tint[i]) / linear(CLEAR_TINT[i]).max(1e-4));
        let top = ratio.iter().copied().fold(1e-4, f32::max);
        ratio.map(|c| c / top * shade)
    }
}

/// **The coating a chassis wears with no choice** (by its package name):
/// `visors.json`'s own for it, else its default ([`Visors::default_for`]).
pub fn default_visor_for(chassis: &str) -> String {
    visors().map_or_else(|_| "clear".to_owned(), |v| v.default_for(chassis))
}

/// A coating's shade by name ([`Visors::shade`]), 1 where the coatings
/// cannot be read.
pub fn visor_shade(name: &str) -> f32 {
    visors().map_or(1.0, |v| v.shade(name))
}

/// A scheme's colours for a swatch in the MechLab: its base colours, then its
/// stripe's and its blotches', each once, at most five.
pub fn scheme_swatch(name: &str) -> Vec<[u8; 3]> {
    let Ok((schemes, _)) = shared() else {
        return Vec::new();
    };
    let Some(scheme) = schemes
        .named(name)
        .or_else(|| schemes.named(mercs_campaign::livery::COMPANY_SCHEME))
    else {
        return Vec::new();
    };
    let mut colours = scheme.base.clone();
    colours.extend(scheme.stripes.map(|(outer, _)| outer));
    if let Some((first, second)) = scheme.blotches {
        colours.extend([first, second]);
    }
    let mut seen = Vec::new();
    colours.retain(|c| {
        let fresh = !seen.contains(c);
        seen.push(*c);
        fresh
    });
    colours.truncate(5);
    colours
}

/// A coating's tint, for its swatch in the MechLab, darkened by its shade.
pub fn visor_tint(name: &str) -> [u8; 3] {
    let shade = visor_shade(name);
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    visors()
        .map_or(CLEAR_TINT, |v| v.tint(name))
        .map(|c| (f32::from(c) * shade).round() as u8)
}

/// The coatings' names, in the file's order, for the MechLab.
pub fn visor_names() -> Vec<String> {
    visors().map_or_else(
        |_| Vec::new(),
        |v| v.visors.iter().map(|x| x.name.clone()).collect(),
    )
}

/// A remade Mech in one dress: the package, and its albedo, composed the
/// first time it is drawn (composing takes a tenth of a second, and a Mech
/// is often dressed twice before it is drawn once).
pub struct Remade {
    pub package: Arc<Package>,
    pub dress: Dress,
    albedo: OnceLock<image::RgbaImage>,
}

#[cfg(test)]
#[test]
fn addons_aurora_preserves_albedo_alpha() {
    let sample = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tools/addons/samples/aurora");
    let addons =
        mercs_addons::Resolved::resolve(vec![mercs_addons::Package::open(&sample).unwrap()])
            .unwrap();
    let mut image = image::RgbaImage::from_pixel(1, 1, image::Rgba([255, 255, 255, 77]));
    tint_albedo(&mut image, addons.tint("mech.tint").unwrap());
    assert_eq!(image.as_raw(), &[145, 190, 255, 77]);
}

fn tint_albedo(image: &mut image::RgbaImage, rgb: [u8; 3]) {
    for pixel in image.pixels_mut() {
        for (channel, factor) in pixel.0.iter_mut().zip(rgb) {
            *channel = ((u16::from(*channel) * u16::from(factor) + 127) / 255) as u8;
        }
    }
}

impl Remade {
    /// The dressed albedo. A scheme the build does not know is drawn as the
    /// company's, and the choice kept (`mercs_campaign::livery`).
    pub fn albedo(&self) -> &image::RgbaImage {
        self.albedo.get_or_init(|| {
            // Without the schemes nothing says which face: the package's own.
            let Ok((schemes, digits)) = shared() else {
                return self.package.albedo.clone();
            };
            let scheme = schemes
                .named(&self.dress.scheme)
                .or_else(|| schemes.named(mercs_campaign::livery::COMPANY_SCHEME))
                .unwrap_or(&schemes.schemes[0]);
            let mut image = compose(
                &self.package,
                &Livery {
                    scheme,
                    number: self.dress.number,
                    insignia: self.dress.insignia.as_deref(),
                },
                digits,
            );
            if let Some(rgb) = mercs_addons::active()
                .ok()
                .and_then(|a| a.tint("mech.tint"))
            {
                tint_albedo(&mut image, rgb);
            }
            image
        })
    }
}

/// Each chassis's package as read, or why it could not be.
type Loaded = BTreeMap<String, Result<Arc<Package>, String>>;

/// **The package for a chassis**, read once and kept, or why not. The name
/// is taken without its case, as the archive takes it: a mission's own Mechs
/// may be spelled `Catapult` where the player's is `catapult`, and both are
/// the one package, `catapult`.
pub fn package(chassis: &str, model: &ChassisModel) -> Result<Arc<Package>, String> {
    static CACHE: OnceLock<Mutex<Loaded>> = OnceLock::new();
    let cache = CACHE.get_or_init(Default::default);
    let chassis = chassis.to_ascii_lowercase();
    if let Some(found) = cache.lock().unwrap().get(&chassis) {
        return found.clone();
    }
    let path = root().join(&chassis);
    println!("remake: requested {chassis} package {}", path.display());
    let loaded = load(&path, &chassis, model).map(Arc::new);
    match &loaded {
        Ok(p) => println!(
            "remake: {chassis} drawn from its package, {} parts",
            p.parts.len()
        ),
        Err(why) => println!("remake: {chassis} draws the archive's model: {why}"),
    }
    cache.lock().unwrap().insert(chassis, loaded.clone());
    loaded
}

/// A file of the package, by a plain name that cannot leave its directory,
/// read to at most `limit` bytes.
pub(crate) fn read(dir: &Path, name: &str, limit: u64) -> Result<Vec<u8>, String> {
    use std::io::Read;
    if name.is_empty()
        || name.contains("..")
        || !name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
    {
        return Err(format!("{name}: not a plain file name"));
    }
    let mut bytes = Vec::new();
    std::fs::File::open(dir.join(name))
        .map_err(|e| format!("{name}: {e}"))?
        .take(limit + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| format!("{name}: {e}"))?;
    if bytes.len() as u64 > limit {
        return Err(format!("{name}: larger than {limit} bytes"));
    }
    Ok(bytes)
}

pub(crate) fn map(dir: &Path, name: &str) -> Result<image::RgbaImage, String> {
    let bytes = read(dir, name, 64 * 1024 * 1024)?;
    let mut reader = image::ImageReader::new(std::io::Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|e| format!("{name}: {e}"))?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(MAX_MAP);
    limits.max_image_height = Some(MAX_MAP);
    limits.max_alloc = Some(128 * 1024 * 1024);
    reader.limits(limits);
    Ok(reader
        .decode()
        .map_err(|e| format!("{name}: {e}"))?
        .to_rgba8())
}

/// Whether `remake.json` says the export was forced (`rig_check.forced`) and
/// its rig check kept every watched point, each fire origin and the eye,
/// and every hinge it turns about, within `RIG_LIMIT`. Only then may a hinge
/// move past the fit's cap.
///
/// **A hinge the owner moved** (`export.py --owner-hinge`, listed in
/// `rig_check.owner_hinges`) is set aside: a point is then held to
/// `RIG_LIMIT` over every other hinge it turns about
/// (`hinges_moved_but_the_owners`). The Panther's torso hinge, moved 51 onto
/// its remade waist's middle (the owner, 2026-11-15, the second pass): its
/// drawn muzzles and eye part from the simulation's by `2 d sin(angle / 2)`
/// as the torso turns (39 at a 45-degree twist), which he accepted for a
/// torso that no longer slides across its hips.
fn forced_with_muzzles_kept(manifest: &Value) -> bool {
    let check = &manifest["rig_check"];
    if check["forced"].as_bool() != Some(true) {
        return false;
    }
    let Some(watched) = check["watched"].as_object() else {
        return false;
    };
    let owned = check["owner_hinges"]
        .as_object()
        .is_some_and(|hinges| !hinges.is_empty() && hinges.values().all(Value::is_number));
    let hinges = if owned {
        "hinges_moved_but_the_owners"
    } else {
        "hinges_moved"
    };
    !watched.is_empty()
        && watched.values().all(|point| {
            ["moved", hinges].iter().all(|field| {
                point[*field]
                    .as_f64()
                    .is_some_and(|v| v.is_finite() && v <= RIG_LIMIT)
            })
        })
}

/// Read and validate a package against the archive's chassis.
pub fn load(dir: &Path, chassis: &str, model: &ChassisModel) -> Result<Package, String> {
    if !dir.is_dir() {
        return Err("it has no package".into());
    }
    let manifest: Value = serde_json::from_slice(&read(dir, "remake.json", 1024 * 1024)?)
        .map_err(|e| format!("remake.json: {e}"))?;
    if manifest["format"] != FORMAT {
        return Err(format!("remake.json is not {FORMAT}"));
    }
    if manifest["chassis"] != chassis {
        return Err("remake.json names another chassis".into());
    }
    // The part set must be exactly the archive's, each on its archive node.
    let listed = manifest["parts"]
        .as_object()
        .ok_or("remake.json has no parts")?;
    let archive: BTreeMap<&str, (i32, Option<u8>)> = model
        .part_names
        .iter()
        .zip(&model.part_nodes)
        .zip(&model.part_sections)
        .map(|((name, node), section)| (name.as_str(), (node.node_key, *section)))
        .collect();
    let names: BTreeSet<&str> = listed.keys().map(String::as_str).collect();
    if names != archive.keys().copied().collect() {
        return Err("its parts are not the archive chassis's".into());
    }
    for (name, entry) in listed {
        if entry["node"].as_i64() != Some(i64::from(archive[name.as_str()].0)) {
            return Err(format!("{name} hangs on another node than the archive's"));
        }
    }
    // Every node's place: the package's where the fit moved it, the archive's
    // otherwise. A hinge past the fit's cap is refused unless the export was
    // forced past it and its own rig check kept the muzzles and the eye: the
    // Panther's knees, on its shins' cylinders 62.6 from the archive's (the
    // owner, 2026-11-15: Enhanced's IK plants the feet on the moved pivots,
    // and Classic draws the original Mech). A forced hinge that turns no fire
    // origin and not the eye may go further (the Atlas's heels, 117.2).
    let forced = forced_with_muzzles_kept(&manifest);
    let watched = watched_nodes(model);
    let mut origin: BTreeMap<i32, [f32; 3]> = BTreeMap::new();
    for (key, entry) in manifest["moved_nodes"]
        .as_object()
        .ok_or("remake.json has no moved_nodes")?
    {
        let key: i32 = key
            .parse()
            .map_err(|_| "a moved node's key is not a number")?;
        let there = model
            .node_origin(key)
            .ok_or("a moved node is not in the archive's rig")?;
        let here: Vec<f32> = entry["position"]
            .as_array()
            .ok_or("a moved node has no position")?
            .iter()
            .filter_map(|v| v.as_f64().map(|v| v as f32))
            .collect();
        let [x, y, z] = here[..] else {
            return Err("a moved node's position is not three numbers".into());
        };
        let shift =
            ((x - there[0]).powi(2) + (y - there[1]).powi(2) + (z - there[2]).powi(2)).sqrt();
        let cap = move_cap(forced, watched.is_empty() || watched.contains(&key));
        if !shift.is_finite() || shift > cap {
            return Err(format!(
                "node {key} moved {shift:.1}, past the cap of {cap}"
            ));
        }
        origin.insert(key, [x, y, z]);
    }
    let meshes = glb_meshes(&read(dir, "model.glb", 64 * 1024 * 1024)?)?;
    let mut parts = Vec::new();
    let mut triangles = 0usize;
    for (name, entry) in listed {
        let drawn = entry["drawn"].as_bool().unwrap_or(true);
        let found = meshes.get(name.as_str());
        if drawn != found.is_some() {
            return Err(format!(
                "{name}: the manifest and the model disagree whether it is drawn"
            ));
        }
        let Some(mesh) = found else { continue };
        let (node, section) = archive[name.as_str()];
        let index = model
            .part_names
            .iter()
            .position(|n| n == name)
            .ok_or_else(|| format!("{name}: not among the archive's parts"))?;
        let at = match origin.get(&node) {
            Some(p) => *p,
            None => model
                .node_origin(node)
                .ok_or_else(|| format!("{name}: its node has no place in the archive"))?,
        };
        triangles += mesh.indices.len() / 3;
        // The package's axes are the archive's model axes; the preview's are
        // its world axes, which turn the Mech about y (`to_world_axes`).
        let world = |p: [f32; 3]| [-p[0], p[1], -p[2]];
        parts.push(Part {
            index,
            section,
            glass: name.ends_with("WINSH"),
            cockpit: false,
            barrel: None,
            positions: mesh
                .positions
                .iter()
                .map(|p| world([p[0] + at[0], p[1] + at[1], p[2] + at[2]]))
                .collect(),
            normals: mesh.normals.iter().map(|n| world(*n)).collect(),
            uvs: mesh.uvs.clone(),
            indices: mesh.indices.clone(),
        });
    }
    // **The cockpit variants**, after every ordinary part: each stands for
    // an archive part on its node, as its own mesh.
    for (name, entry) in manifest["cockpit_parts"].as_object().into_iter().flatten() {
        let Some(&(node, section)) = archive.get(name.as_str()) else {
            return Err(format!("{name}: a cockpit variant of no archive part"));
        };
        if entry["node"].as_i64() != Some(i64::from(node)) {
            return Err(format!(
                "{name}'s cockpit variant hangs on another node than the archive's"
            ));
        }
        let mesh = meshes
            .get(format!("{name}@cockpit").as_str())
            .ok_or_else(|| format!("{name}: its cockpit variant is not in the model"))?;
        let index = model
            .part_names
            .iter()
            .position(|n| n == name)
            .ok_or_else(|| format!("{name}: not among the archive's parts"))?;
        let at = match origin.get(&node) {
            Some(p) => *p,
            None => model
                .node_origin(node)
                .ok_or_else(|| format!("{name}: its node has no place in the archive"))?,
        };
        triangles += mesh.indices.len() / 3;
        let world = |p: [f32; 3]| [-p[0], p[1], -p[2]];
        parts.push(Part {
            index,
            section,
            glass: false,
            cockpit: true,
            barrel: None,
            positions: mesh
                .positions
                .iter()
                .map(|p| world([p[0] + at[0], p[1] + at[1], p[2] + at[2]]))
                .collect(),
            normals: mesh.normals.iter().map(|n| world(*n)).collect(),
            uvs: mesh.uvs.clone(),
            indices: mesh.indices.clone(),
        });
    }
    // **The gun barrels** (`barrels`), each on its arm's node as its own mesh,
    // the arm's housing drawn without it.
    let mut barrels = Vec::new();
    for entry in manifest["barrels"].as_array().into_iter().flatten() {
        let (barrel, name) = barrel_of_entry(entry, &manifest, model)?;
        let &(node, section) = archive
            .get(name)
            .ok_or_else(|| format!("{name}: a barrel of no archive part"))?;
        let mesh = entry["mesh"]
            .as_str()
            .and_then(|mesh| meshes.get(mesh))
            .ok_or_else(|| format!("{name}: a barrel is not in the model"))?;
        let index = parts
            .iter()
            .find(|p| !p.cockpit && model.part_names[p.index] == name)
            .map(|p| p.index)
            .ok_or_else(|| format!("{name}: a barrel of a part not drawn"))?;
        let at = match origin.get(&node) {
            Some(p) => *p,
            None => model
                .node_origin(node)
                .ok_or_else(|| format!("{name}: its node has no place in the archive"))?,
        };
        triangles += mesh.indices.len() / 3;
        let world = |p: [f32; 3]| [-p[0], p[1], -p[2]];
        parts.push(Part {
            index,
            section,
            glass: false,
            cockpit: false,
            barrel: Some(barrels.len()),
            positions: mesh
                .positions
                .iter()
                .map(|p| world([p[0] + at[0], p[1] + at[1], p[2] + at[2]]))
                .collect(),
            normals: mesh.normals.iter().map(|n| world(*n)).collect(),
            uvs: mesh.uvs.clone(),
            indices: mesh.indices.clone(),
        });
        barrels.push(barrel);
    }
    if barrels.len() > MAX_BARRELS {
        return Err(format!("{} barrels, past {MAX_BARRELS}", barrels.len()));
    }
    if triangles > MAX_TRIANGLES {
        return Err(format!("{triangles} triangles, past {MAX_TRIANGLES}"));
    }
    let mut maps = BTreeMap::new();
    for name in ATLAS_MAPS {
        maps.insert(name, map(dir, name)?);
    }
    if manifest["maps"].get(DARK_FACE_MAP).is_some() {
        maps.insert(DARK_FACE_MAP, map(dir, DARK_FACE_MAP)?);
    }
    let size = maps["albedo.png"].dimensions();
    if maps.values().any(|m| m.dimensions() != size) {
        return Err("its maps are not one atlas size".into());
    }
    let drawn: BTreeSet<usize> = parts
        .iter()
        .filter(|p| !p.cockpit)
        .map(|p| p.index)
        .collect();
    let muzzles = drawn_muzzles(&manifest, model, &drawn)?;
    let albedo_dark = maps.remove(DARK_FACE_MAP);
    let mut take = |name| maps.remove(name).unwrap();
    let gait = gait_settings(&manifest)?;
    Ok(Package {
        parts,
        moved: origin,
        muzzles,
        barrels,
        gait,
        albedo: take("albedo.png"),
        albedo_dark,
        normal: take("normal.png"),
        orm: take("orm.png"),
        paint_mask: take("paint_mask.png"),
        camo: take("camo.png"),
        number: take("number.png"),
        insignia: take("insignia.png"),
    })
}

/// One mesh of a `.glb`, as the export writes it: positions, normals and
/// UVs, and triangle indices; and a cockpit's second UVs and its own
/// attributes (`tools/remake/cockpit_bake.py`), each named with its leading
/// underscore, as flat floats.
pub struct GlbMesh {
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    pub uvs: Vec<[f32; 2]>,
    pub indices: Vec<u32>,
    pub uvs_1: Vec<[f32; 2]>,
    pub extra: BTreeMap<String, Vec<f32>>,
}

/// **The meshes of a binary glTF, by node name**: what `export.py` writes and
/// nothing more general. One triangle primitive per mesh, float positions,
/// normals and (optionally) UVs, integer indices, and nodes that are not
/// moved, since a part's frame is its node's and the node is placed here.
pub fn glb_meshes(bytes: &[u8]) -> Result<BTreeMap<String, GlbMesh>, String> {
    let word = |at: usize| -> Result<u32, String> {
        bytes
            .get(at..at + 4)
            .map(|b| u32::from_le_bytes(b.try_into().unwrap()))
            .ok_or_else(|| "model.glb is truncated".to_owned())
    };
    if bytes.get(..4) != Some(b"glTF") || word(4)? != 2 || word(8)? as usize != bytes.len() {
        return Err("model.glb is not a binary glTF 2".into());
    }
    let json_len = word(12)? as usize;
    if word(16)? != 0x4E4F_534A {
        return Err("model.glb's first chunk is not JSON".into());
    }
    let json: Value = serde_json::from_slice(
        bytes
            .get(20..20 + json_len)
            .ok_or("model.glb is truncated")?,
    )
    .map_err(|e| format!("model.glb: {e}"))?;
    let bin_at = 20 + json_len;
    let bin_len = word(bin_at)? as usize;
    if word(bin_at + 4)? != 0x004E_4942 {
        return Err("model.glb's second chunk is not binary".into());
    }
    let bin = bytes
        .get(bin_at + 8..bin_at + 8 + bin_len)
        .ok_or("model.glb is truncated")?;
    let accessor = |index: &Value, components: usize| -> Result<(usize, Vec<f32>), String> {
        let a = &json["accessors"][index.as_u64().ok_or("an accessor is missing")? as usize];
        let view = &json["bufferViews"]
            [a["bufferView"].as_u64().ok_or("an accessor has no view")? as usize];
        let count = a["count"].as_u64().ok_or("an accessor has no count")? as usize;
        let (kind, width) = match a["componentType"].as_u64() {
            Some(5126) => ("float", 4),
            Some(5125) => ("u32", 4),
            Some(5123) => ("u16", 2),
            Some(5121) => ("u8", 1),
            _ => return Err("an accessor's component type is not supported".into()),
        };
        let element = width * components;
        let stride = view["byteStride"].as_u64().map_or(element, |s| s as usize);
        let start = view["byteOffset"].as_u64().unwrap_or(0) as usize
            + a["byteOffset"].as_u64().unwrap_or(0) as usize;
        if stride < element || count == 0 || start + stride * (count - 1) + element > bin.len() {
            return Err("an accessor runs past the buffer".into());
        }
        let mut out = Vec::with_capacity(count * components);
        for i in 0..count {
            for c in 0..components {
                let at = start + i * stride + c * width;
                let raw = &bin[at..at + width];
                out.push(match kind {
                    "float" => f32::from_le_bytes(raw.try_into().unwrap()),
                    "u32" => u32::from_le_bytes(raw.try_into().unwrap()) as f32,
                    "u16" => f32::from(u16::from_le_bytes(raw.try_into().unwrap())),
                    _ => f32::from(raw[0]),
                });
            }
        }
        Ok((count, out))
    };
    let mut meshes = BTreeMap::new();
    for node in json["nodes"].as_array().ok_or("model.glb has no nodes")? {
        let name = node["name"]
            .as_str()
            .ok_or("a node has no name")?
            .to_owned();
        if ["translation", "rotation", "scale", "matrix", "children"]
            .iter()
            .any(|k| node.get(k).is_some())
        {
            return Err(format!(
                "{name} is moved or parented; a part's frame is its node's"
            ));
        }
        let mesh = &json["meshes"][node["mesh"].as_u64().ok_or("a node has no mesh")? as usize];
        let primitives = mesh["primitives"]
            .as_array()
            .ok_or("a mesh has no primitives")?;
        let [primitive] = &primitives[..] else {
            return Err(format!("{name} is not one primitive"));
        };
        if primitive["mode"].as_u64().is_some_and(|m| m != 4) {
            return Err(format!("{name} is not triangles"));
        }
        let attributes = &primitive["attributes"];
        let (count, positions) = accessor(&attributes["POSITION"], 3)?;
        let (normal_count, normals) = accessor(&attributes["NORMAL"], 3)?;
        let uvs = if attributes.get("TEXCOORD_0").is_some() {
            let (uv_count, uvs) = accessor(&attributes["TEXCOORD_0"], 2)?;
            if uv_count != count {
                return Err(format!("{name}: its UVs do not match its vertices"));
            }
            uvs.chunks_exact(2).map(|c| [c[0], c[1]]).collect()
        } else {
            vec![[0.; 2]; count]
        };
        let uvs_1 = if attributes.get("TEXCOORD_1").is_some() {
            let (uv_count, uvs) = accessor(&attributes["TEXCOORD_1"], 2)?;
            if uv_count != count {
                return Err(format!("{name}: its second UVs do not match its vertices"));
            }
            uvs.chunks_exact(2).map(|c| [c[0], c[1]]).collect()
        } else {
            Vec::new()
        };
        let mut extra = BTreeMap::new();
        for (key, index) in attributes.as_object().into_iter().flatten() {
            if !key.starts_with('_') {
                continue;
            }
            let a = &json["accessors"][index.as_u64().ok_or("an accessor is missing")? as usize];
            let components = match a["type"].as_str() {
                Some("SCALAR") => 1,
                Some("VEC2") => 2,
                Some("VEC3") => 3,
                Some("VEC4") => 4,
                _ => return Err(format!("{name}: {key} is not a scalar or a vector")),
            };
            let (n, values) = accessor(index, components)?;
            if n != count || values.iter().any(|v| !v.is_finite()) {
                return Err(format!("{name}: {key} does not match its vertices"));
            }
            extra.insert(key.clone(), values);
        }
        let (_, indices) = accessor(&primitive["indices"], 1)?;
        let indices: Vec<u32> = indices.into_iter().map(|i| i as u32).collect();
        if normal_count != count
            || indices.len() % 3 != 0
            || indices.iter().any(|&i| i as usize >= count)
            || positions
                .iter()
                .chain(&normals)
                .any(|v| !v.is_finite() || v.abs() > 100_000.)
        {
            return Err(format!("{name} is malformed"));
        }
        meshes.insert(
            name,
            GlbMesh {
                positions: positions
                    .chunks_exact(3)
                    .map(|c| [c[0], c[1], c[2]])
                    .collect(),
                normals: normals
                    .chunks_exact(3)
                    .map(|c| [c[0], c[1], c[2]])
                    .collect(),
                uvs,
                indices,
                uvs_1,
                extra,
            },
        );
    }
    Ok(meshes)
}

/// A camouflage scheme, as `assets/remake/schemes.json` writes one: sRGB
/// colours, and the cuts where the scheme sets its own.
#[derive(Clone, Debug)]
pub struct Scheme {
    pub name: String,
    pub base: Vec<[u8; 3]>,
    pub stripes: Option<Pair>,
    pub stripe_cuts: [f32; 2],
    pub blotches: Option<Pair>,
    pub blotch_cuts: [f32; 2],
    pub dark: Option<[u8; 3]>,
    pub blotch_dark: f32,
    /// **A bright scheme that wears a package's dark face** (`"face":
    /// "dark"`, [`Package::albedo_dark`]): the owner's black skull on the
    /// Atlas for desert, winter, tiger desert, industrial, urban, naval and
    /// savanna (2026-11-22), where the ivory one did not stand out.
    pub dark_face: bool,
}

/// Two colours: a stripe's outer and inner, or two blotches.
type Pair = ([u8; 3], [u8; 3]);

/// The authored schemes, and the mapping from the original's eight.
pub struct Schemes {
    pub schemes: Vec<Scheme>,
    /// The authored scheme an AI Mech wears for each of the original's eight,
    /// which a mission's `CAMO` table picks; read by missions (ADR 0043, build
    /// order step 4).
    pub classic: [String; 8],
}

impl Schemes {
    pub fn named(&self, name: &str) -> Option<&Scheme> {
        self.schemes.iter().find(|s| s.name == name)
    }
}

/// Read `schemes.json`, bounded: every colour three bytes, every cut in 0..1,
/// and the mapping naming a scheme for each of the eight.
pub fn schemes(root: &Path) -> Result<Schemes, String> {
    let json: Value = serde_json::from_slice(&read(root, "schemes.json", 1024 * 1024)?)
        .map_err(|e| format!("schemes.json: {e}"))?;
    let colour = |v: &Value| -> Result<[u8; 3], String> {
        let c: Vec<u8> = v
            .as_array()
            .ok_or("a colour is not a list")?
            .iter()
            .map(|x| x.as_u64().filter(|&x| x <= 255).map(|x| x as u8))
            .collect::<Option<_>>()
            .ok_or("a colour is not three bytes")?;
        c.try_into()
            .map_err(|_| "a colour is not three bytes".to_owned())
    };
    let pair = |v: &Value| -> Result<Option<Pair>, String> {
        match v.as_array() {
            None => Ok(None),
            Some(a) if a.len() == 2 => Ok(Some((colour(&a[0])?, colour(&a[1])?))),
            Some(_) => Err("a pair is not two colours".into()),
        }
    };
    let cuts = |v: &Value, default: [f32; 2]| -> Result<[f32; 2], String> {
        match v.as_array() {
            None => Ok(default),
            Some(a) => {
                let c: Vec<f32> = a
                    .iter()
                    .filter_map(|x| x.as_f64().map(|x| x as f32))
                    .collect();
                match c[..] {
                    [a, b] if (0. ..=1.).contains(&a) && (0. ..=1.).contains(&b) => Ok([a, b]),
                    _ => Err("a scheme's cuts are not two numbers in 0..1".into()),
                }
            }
        }
    };
    let mut schemes = Vec::new();
    for s in json["schemes"]
        .as_array()
        .ok_or("schemes.json has no schemes")?
    {
        let base: Vec<[u8; 3]> = s["base"]
            .as_array()
            .ok_or("a scheme has no base")?
            .iter()
            .map(colour)
            .collect::<Result<_, _>>()?;
        if base.is_empty() || base.len() > 8 {
            return Err("a scheme's base is not one to eight colours".into());
        }
        schemes.push(Scheme {
            name: s["name"].as_str().ok_or("a scheme has no name")?.to_owned(),
            base,
            stripes: pair(&s["stripes"])?,
            stripe_cuts: cuts(&s["stripe_cuts"], STRIPE_CUTS)?,
            blotches: pair(&s["blotches"])?,
            blotch_cuts: cuts(&s["blotch_cuts"], BLOTCH_CUTS)?,
            dark: s.get("dark").map(colour).transpose()?,
            blotch_dark: s["blotch_dark"].as_f64().map_or(BLOTCH_DARK, |x| x as f32),
            dark_face: match s.get("face").map(|f| f.as_str()) {
                None => false,
                Some(Some("dark")) => true,
                Some(_) => return Err("a scheme's face is not \"dark\"".into()),
            },
        });
    }
    let classic: Vec<String> = (0..8)
        .map(|i| {
            json["classic"][i.to_string()]
                .as_str()
                .filter(|n| schemes.iter().any(|s| s.name == *n))
                .map(str::to_owned)
                .ok_or_else(|| format!("the mapping names no authored scheme for original {i}"))
        })
        .collect::<Result<_, _>>()?;
    Ok(Schemes {
        schemes,
        classic: classic.try_into().unwrap(),
    })
}

/// What a Mech wears: a scheme, a unit number, and an insignia image.
pub struct Livery<'a> {
    pub scheme: &'a Scheme,
    pub number: Option<u8>,
    pub insignia: Option<&'a image::RgbaImage>,
}

fn linear(c: u8) -> f32 {
    static TABLE: OnceLock<[f32; 256]> = OnceLock::new();
    TABLE.get_or_init(|| {
        std::array::from_fn(|i| {
            let c = i as f32 / 255.;
            if c <= 0.04045 {
                c / 12.92
            } else {
                ((c + 0.055) / 1.055).powf(2.4)
            }
        })
    })[usize::from(c)]
}

fn srgb(c: f32) -> u8 {
    let c = c.clamp(0., 1.);
    let s = if c <= 0.003_130_8 {
        c * 12.92
    } else {
        1.055 * c.powf(1. / 2.4) - 0.055
    };
    (s * 255. + 0.5) as u8
}

/// `camo_preview.py`'s `cut`: 0 below `at`, 1 above, over a soft EDGE.
fn cut(x: f32, at: f32) -> f32 {
    ((x - (at - EDGE / 2.)) / EDGE).clamp(0., 1.)
}

fn lerp3(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t)
}

fn lin3(c: [u8; 3]) -> [f32; 3] {
    c.map(linear)
}

/// A bilinear sample at Blender's texture coordinates (v up), clipped: outside
/// the image is zero, as the reference's `CLIP` extension is. `decode` takes a
/// texel's channels to the values the reference samples.
fn sample(
    image: &image::RgbaImage,
    u: f32,
    v: f32,
    decode: impl Fn([u8; 4]) -> [f32; 4],
) -> [f32; 4] {
    if !(0. ..=1.).contains(&u) || !(0. ..=1.).contains(&v) {
        return [0.; 4];
    }
    let (w, h) = image.dimensions();
    let x = u * w as f32 - 0.5;
    let y = (1. - v) * h as f32 - 0.5;
    let (x0, y0) = (x.floor(), y.floor());
    let (fx, fy) = (x - x0, y - y0);
    let texel = |xi: f32, yi: f32| -> [f32; 4] {
        let xi = (xi as i64).clamp(0, i64::from(w) - 1) as u32;
        let yi = (yi as i64).clamp(0, i64::from(h) - 1) as u32;
        decode(image.get_pixel(xi, yi).0)
    };
    let (a, b, c, d) = (
        texel(x0, y0),
        texel(x0 + 1., y0),
        texel(x0, y0 + 1.),
        texel(x0 + 1., y0 + 1.),
    );
    std::array::from_fn(|i| {
        let top = a[i] + (b[i] - a[i]) * fx;
        let bottom = c[i] + (d[i] - c[i]) * fx;
        top + (bottom - top) * fy
    })
}

/// **The livery, composed into the albedo**: `camo_preview.py`'s shader, per
/// atlas texel. Returns the albedo as sRGB bytes, opaque.
pub fn compose(package: &Package, livery: &Livery, digits: &image::RgbaImage) -> image::RgbaImage {
    let scheme = livery.scheme;
    let base: Vec<[f32; 3]> = scheme.base.iter().map(|c| lin3(*c)).collect();
    let stripes = scheme.stripes.map(|(o, i)| (lin3(o), lin3(i)));
    let blotches = scheme.blotches.map(|(a, b)| (lin3(a), lin3(b)));
    let dark = scheme.dark.map(lin3);
    let (fill, edge) = (lin3(NUMBER_FILL), lin3(NUMBER_EDGE));
    let number = livery
        .number
        .map(|n| [f32::from(n / 10 % 10), f32::from(n % 10)]);
    let unit = |p: [u8; 4]| p.map(|c| f32::from(c) / 255.);
    // Premultiplied, as the reference filters an image with alpha: a cut-out's
    // clear texels must not bleed their colour into its edge. Divided out
    // after sampling.
    let colour = |p: [u8; 4]| {
        let a = f32::from(p[3]) / 255.;
        [linear(p[0]) * a, linear(p[1]) * a, linear(p[2]) * a, a]
    };
    let insignia_scale = livery.insignia.map(|i| {
        let (w, h) = i.dimensions();
        if w < h {
            [h as f32 / w as f32, 1.]
        } else {
            [1., w as f32 / h as f32]
        }
    });
    let source = package.albedo_for(scheme);
    let mut out = image::RgbaImage::new(source.width(), source.height());
    for (x, y, texel) in out.enumerate_pixels_mut() {
        let albedo = source.get_pixel(x, y).0;
        let albedo = [linear(albedo[0]), linear(albedo[1]), linear(albedo[2])];
        let mask = unit(package.paint_mask.get_pixel(x, y).0)[0];
        let [plate, stripe, blotch_a, blotch_b] = unit(package.camo.get_pixel(x, y).0);
        let mut paint = base[0];
        for (i, c) in base.iter().enumerate().skip(1) {
            paint = lerp3(paint, *c, cut(plate, i as f32 / base.len() as f32));
        }
        if let Some((outer, inner)) = stripes {
            paint = lerp3(paint, outer, cut(stripe, scheme.stripe_cuts[0]));
            paint = lerp3(paint, inner, cut(stripe, scheme.stripe_cuts[1]));
        }
        if let Some((first, second)) = blotches {
            paint = lerp3(paint, first, cut(blotch_a, scheme.blotch_cuts[0]));
            paint = lerp3(paint, second, cut(blotch_b, scheme.blotch_cuts[1]));
            if let Some(dark) = dark {
                paint = lerp3(paint, dark, cut(blotch_a, scheme.blotch_dark));
            }
        }
        let mut c: [f32; 3] =
            std::array::from_fn(|i| albedo[i] * (1. + (paint[i] / PAINT - 1.) * mask));
        let shade = (albedo[1] / PAINT).min(1.3);
        // The unit number, each digit sampled on its own (camo_preview.py's
        // draw_number, and why).
        if let Some(digit) = number {
            let [sx, sy, inside, _] = unit(package.number.get_pixel(x, y).0);
            if inside > 0.5 {
                let x2 = sx.min(0.9999) * 2.;
                let second = x2.floor();
                let glyph = |d: f32, start: f32| {
                    sample(digits, (d + x2 - start) / DIGITS as f32, 1. - sy, unit)
                };
                let (g0, g1) = (glyph(digit[0], 0.), glyph(digit[1], 1.));
                let fill_t = (g0[0] + (g1[0] - g0[0]) * second) * mask;
                let edge_t = (g0[1] + (g1[1] - g0[1]) * second) * mask;
                c = lerp3(c, edge.map(|e| e * shade), edge_t);
                c = lerp3(c, fill.map(|f| f * shade), fill_t);
            }
        }
        // The insignia, fitted inside its square, under the paint, flaked.
        if let (Some(image), Some(scale)) = (livery.insignia, insignia_scale) {
            let [sx, sy, inside, wear] = unit(package.insignia.get_pixel(x, y).0);
            if inside > 0.5 {
                let mut ink = sample(
                    image,
                    0.5 + (sx - 0.5) * scale[0],
                    0.5 + (sy - 0.5) * scale[1],
                    colour,
                );
                let alpha = ink[3];
                if alpha > 0. {
                    for channel in &mut ink[..3] {
                        *channel /= alpha;
                    }
                }
                let on = mask * ink[3] * (1. - cut(wear, INSIGNIA_WEAR));
                let drawn: [f32; 3] = std::array::from_fn(|i| {
                    let ink = ink[i] * shade;
                    ink + (c[i] - ink) * INSIGNIA_FADE
                });
                c = lerp3(c, drawn, on);
            }
        }
        *texel = image::Rgba([srgb(c[0]), srgb(c[1]), srgb(c[2]), 255]);
    }
    out
}

/// The digit strip, `assets/remake/digits.png`: ten cells, the fill in red and
/// its outline in green (`decals.py`).
pub fn digits(root: &Path) -> Result<image::RgbaImage, String> {
    map(root, "digits.png")
}

/// **A windscreen's coating**: a name, and the sRGB colour the coated glass's
/// reflection is tinted by (`assets/remake/visors.json`).
#[derive(Clone, Debug)]
pub struct Visor {
    pub name: String,
    pub tint: [u8; 3],
    /// How much of its reflection the coating keeps after it is given back
    /// its brightness, 0 to 1 (`shade`, 1 where unset): `dark`'s darkness.
    pub shade: f32,
}

/// The authored coatings, the one a Mech wears with no choice, and the
/// chassis that wear their own with no choice (`chassis`, by package name).
pub struct Visors {
    pub visors: Vec<Visor>,
    pub default: String,
    pub chassis: BTreeMap<String, String>,
}

/// **`MERCS_ATLAS_GLASS=<coating>`**: the coating an Atlas wears with no
/// choice, over `visors.json`'s (`dark`, the owner's word 2026-12-06; `clear`
/// the look before). An unknown name is the file's.
pub const ATLAS_GLASS_LEVER: &str = "MERCS_ATLAS_GLASS";

/// **`MERCS_GLASS_DARK_SHADE=<share>`**: the `dark` coating's shade over the
/// file's (0 to 1).
pub const DARK_SHADE_LEVER: &str = "MERCS_GLASS_DARK_SHADE";

/// The reference glass's own cast, `camo_preview.py`'s GLASS_TINT in sRGB:
/// what a Mech wears where the coatings cannot be read.
pub const CLEAR_TINT: [u8; 3] = [237, 249, 255];

impl Visors {
    /// A coating's tint by name, the default's for a name the build does not
    /// know, as an unknown scheme is drawn as the company's.
    pub fn tint(&self, name: &str) -> [u8; 3] {
        self.visors
            .iter()
            .find(|v| v.name == name)
            .or_else(|| self.visors.iter().find(|v| v.name == self.default))
            .map_or(CLEAR_TINT, |v| v.tint)
    }

    /// A coating's shade by name, as [`Self::tint`] finds it;
    /// [`DARK_SHADE_LEVER`] over `dark`'s.
    pub fn shade(&self, name: &str) -> f32 {
        let found = self
            .visors
            .iter()
            .find(|v| v.name == name)
            .or_else(|| self.visors.iter().find(|v| v.name == self.default));
        let lever = std::env::var(DARK_SHADE_LEVER)
            .ok()
            .and_then(|w| w.trim().parse::<f32>().ok())
            .filter(|v| v.is_finite());
        match (found, lever) {
            (Some(v), Some(shade)) if v.name == "dark" => shade.clamp(0.0, 1.0),
            (Some(v), _) => v.shade,
            (None, _) => 1.0,
        }
    }

    /// **The coating a chassis wears with no choice** (by its package name,
    /// any case): its own under `chassis`, else the default;
    /// [`ATLAS_GLASS_LEVER`] over the Atlas's.
    pub fn default_for(&self, chassis: &str) -> String {
        let chassis = chassis.to_ascii_lowercase();
        if chassis == "atlas"
            && let Some(name) = std::env::var(ATLAS_GLASS_LEVER)
                .ok()
                .map(|w| w.trim().to_owned())
                .filter(|w| self.visors.iter().any(|v| v.name == *w))
        {
            return name;
        }
        self.chassis
            .get(&chassis)
            .cloned()
            .unwrap_or_else(|| self.default.clone())
    }
}

/// Read `visors.json`, bounded: one to sixteen coatings, each a plain name
/// and three bytes, and a default among them.
pub fn read_visors(root: &Path) -> Result<Visors, String> {
    let json: Value = serde_json::from_slice(&read(root, "visors.json", 64 * 1024)?)
        .map_err(|e| format!("visors.json: {e}"))?;
    let mut visors = Vec::new();
    for v in json["visors"]
        .as_array()
        .ok_or("visors.json has no visors")?
    {
        let name = v["name"].as_str().ok_or("a visor has no name")?;
        if name.is_empty()
            || name.len() > 32
            || !name
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b' ' || b == b'-')
        {
            return Err(format!("visors.json: {name:?} is not a plain name"));
        }
        let tint: Vec<u8> = v["tint"]
            .as_array()
            .ok_or("a visor has no tint")?
            .iter()
            .map(|x| x.as_u64().filter(|&x| x <= 255).map(|x| x as u8))
            .collect::<Option<_>>()
            .ok_or("a visor's tint is not three bytes")?;
        let tint: [u8; 3] = tint
            .try_into()
            .map_err(|_| "a visor's tint is not three bytes".to_owned())?;
        let shade = match &v["shade"] {
            Value::Null => 1.0,
            value => value
                .as_f64()
                .filter(|s| (0.0..=1.0).contains(s))
                .ok_or(format!("visors.json: {name:?}'s shade is not 0 to 1"))?
                as f32,
        };
        visors.push(Visor {
            name: name.to_owned(),
            tint,
            shade,
        });
    }
    if visors.is_empty() || visors.len() > 16 {
        return Err("visors.json does not have one to sixteen visors".into());
    }
    let default = json["default"].as_str().unwrap_or("clear").to_owned();
    if !visors.iter().any(|v| v.name == default) {
        return Err(format!(
            "visors.json's default {default:?} is not among them"
        ));
    }
    let mut chassis = BTreeMap::new();
    if let Some(own) = json["chassis"].as_object() {
        for (key, name) in own {
            let name = name
                .as_str()
                .filter(|n| visors.iter().any(|v| v.name == *n))
                .ok_or(format!("visors.json: {key}'s coating is not among them"))?;
            if key.is_empty()
                || key.len() > 32
                || !key
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
            {
                return Err(format!(
                    "visors.json: {key:?} is not a chassis's package name"
                ));
            }
            chassis.insert(key.clone(), name.to_owned());
        }
    }
    Ok(Visors {
        visors,
        default,
        chassis,
    })
}

/// The coatings, read once.
pub fn visors() -> Result<&'static Visors, String> {
    static VISORS: OnceLock<Result<Visors, String>> = OnceLock::new();
    VISORS
        .get_or_init(|| read_visors(&root()))
        .as_ref()
        .map_err(Clone::clone)
}

/// The schemes and the digit strip, read once.
pub fn shared() -> Result<&'static (Schemes, image::RgbaImage), String> {
    static SHARED: OnceLock<Result<(Schemes, image::RgbaImage), String>> = OnceLock::new();
    SHARED
        .get_or_init(|| Ok((schemes(&root())?, digits(&root())?)))
        .as_ref()
        .map_err(Clone::clone)
}

/// **The company's insignia**, for an owned Mech with no crest: the Roughriders', the
/// player's team (`0x13F + 6`), the owner's redrawn one where it is committed
/// (`assets/remake/insignia/THHANSON.png`), the archive's otherwise.
pub fn company_insignia(bytes: &[u8]) -> Option<image::RgbaImage> {
    let redrawn = root().join("insignia");
    if let Ok(image) = map(&redrawn, "THHANSON.png") {
        return Some(image);
    }
    let decoded = mercs_assets::face_images::decode_archived_image(bytes, 0x9C5).ok()?;
    image::RgbaImage::from_raw(
        u32::from(decoded.image.width),
        u32::from(decoded.image.height),
        decoded.image.pixels,
    )
}

/// **A remade Mech in `dress`**, or why not, having said why once.
pub fn dressed(chassis: &str, model: &ChassisModel, dress: Dress) -> Result<Remade, String> {
    let package = package(chassis, model)?;
    shared().inspect_err(|why| println!("remake: {why}"))?;
    Ok(Remade {
        package,
        dress,
        albedo: OnceLock::new(),
    })
}

/// What each owned Mech wears, by identity: its scheme's name and its number,
/// the defaults filled in, and the coating its owner chose (`None`: its
/// chassis's default, [`default_visor_for`], filled in where the chassis is
/// known). Kept in the UI's context each frame, as the crest is
/// (`crate::crest::cache_context`), for the preview builders.
pub type Worn = BTreeMap<i32, Wearing>;

/// **What one Mech wears**: its scheme's name and its number, the defaults
/// filled in, and its coating (`None`: its chassis's default).
pub type Wearing = (String, u8, Option<String>);

/// Put the career's liveries in the context, replacing them only when they
/// change.
pub fn cache_liveries(context: &egui::Context, career: Option<&mercs_campaign::career::Career>) {
    let id = egui::Id::new("remake-liveries");
    let worn: Worn = career.map_or_else(Default::default, |career| {
        career
            .hangar
            .iter()
            .filter_map(|mech| mech.identity)
            .filter_map(|identity| {
                let (scheme, number) = mercs_campaign::livery::worn(career, identity)?;
                let visor = mercs_campaign::livery::visor(career, identity);
                Some((identity, (scheme, number, visor)))
            })
            .collect()
    });
    let present = context.data(|d| d.get_temp::<Arc<Worn>>(id));
    if present.as_deref() != Some(&worn) {
        context.data_mut(|d| d.insert_temp(id, Arc::new(worn)));
    }
}

/// What an owned Mech wears, from the context; `None` for one nobody owns.
pub fn worn(
    context: &egui::Context,
    identity: Option<i32>,
) -> Option<(String, u8, Option<String>)> {
    let identity = identity?;
    context
        .data(|d| d.get_temp::<Arc<Worn>>(egui::Id::new("remake-liveries")))
        .and_then(|worn| worn.get(&identity).cloned())
}

/// The authored schemes' names, in the file's order, for the MechLab.
pub fn scheme_names() -> Vec<String> {
    shared().map_or_else(
        |_| Vec::new(),
        |(s, _)| s.schemes.iter().map(|x| x.name.clone()).collect(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// **What a design may wear is what the client draws** (ADR 0287): the
    /// names a server holds a design's livery to
    /// (`mercs_campaign::livery::SCHEMES`, `VISORS`) are the authored
    /// files' own, in their order, so the lab offers nothing a server
    /// refuses and a server refuses nothing the lab offers.
    #[test]
    fn the_liveries_a_design_may_wear_are_the_authored_ones() {
        let schemes: Vec<String> = schemes(&root())
            .expect("schemes.json")
            .schemes
            .iter()
            .map(|s| s.name.clone())
            .collect();
        assert_eq!(schemes, mercs_campaign::livery::SCHEMES);
        let visors: Vec<String> = read_visors(&root())
            .expect("visors.json")
            .visors
            .iter()
            .map(|v| v.name.clone())
            .collect();
        assert_eq!(visors, mercs_campaign::livery::VISORS);
    }

    fn commando() -> PathBuf {
        root().join("commando")
    }

    fn catapult() -> PathBuf {
        root().join("catapult")
    }

    fn timbrwlf() -> PathBuf {
        root().join("timbrwlf")
    }

    fn isjenner() -> PathBuf {
        root().join("isjenner")
    }

    fn panther() -> PathBuf {
        root().join("panther")
    }

    fn atlas() -> PathBuf {
        root().join("atlas")
    }

    fn kitfox() -> PathBuf {
        root().join("kitfox")
    }

    fn crab() -> PathBuf {
        root().join("crab")
    }

    /// **An arm's weapons take its barrels in turn** (the Warhawk's: a PPC a
    /// barrel): the count is within the arm, a third weapon starts again at
    /// the first barrel, a single barrel is everyone's, and a weapon with no
    /// location has the first.
    #[test]
    fn an_arms_weapons_take_its_barrels_in_turn() {
        // Right arm, left arm, right, left, torso, right, nowhere.
        let at = [Some(4), Some(3), Some(4), Some(3), Some(1), Some(4), None];
        let of =
            |barrels| -> Vec<usize> { (0..at.len()).map(|s| barrel_of(&at, s, barrels)).collect() };
        assert_eq!(of(2), [0, 0, 1, 1, 0, 0, 0]);
        assert_eq!(of(1), [0; 7]);
        assert_eq!(barrel_of(&at, 99, 2), 0);
    }

    /// **A salvo leaves its launcher's tubes in turn**: from its weapon's
    /// own, one on for each missile, round again past the last; missiles
    /// that leave together share a tube, and one tube is everyone's.
    #[test]
    fn a_salvo_takes_its_launchers_tubes_in_turn() {
        let of = |first, tubes| -> Vec<usize> {
            (0..6)
                .map(|n| tube_of(first, 1_000 + 10 * n, 10, tubes))
                .collect()
        };
        assert_eq!(of(0, 4), [0, 1, 2, 3, 0, 1]);
        assert_eq!(of(3, 4), [3, 0, 1, 2, 3, 0]);
        assert_eq!(of(0, 1), [0; 6]);
        assert_eq!(tube_of(1, 1_000, 0, 4), 1);
        assert_eq!(tube_of(1, -5, 10, 4), 1);
    }

    /// **A drawn muzzle is taken only on the archive's terms**: on a fire
    /// origin's node, within the reach of it, riding on a drawn part (the
    /// first up its chain, here the arm), by fire location; a package that
    /// names none draws none.
    #[test]
    fn a_drawn_muzzle_stands_near_its_fire_origin_on_a_drawn_part() {
        use mercs_assets::chassis_model::PartNode;
        let mut fire_origin_nodes = ChassisModel::default().fire_origin_nodes;
        fire_origin_nodes[3] = Some(65561);
        let model = ChassisModel {
            part_names: vec!["PR1_HIPS".into(), "PR1_RARM".into()],
            part_nodes: [65537, 65560]
                .map(|node_key| PartNode {
                    placement: 0,
                    node_key,
                    parent_key: None,
                    triangles: 0..0,
                    faces: 0..0,
                })
                .to_vec(),
            node_origins: BTreeMap::from([
                (65537, [0.0, 460.0, 0.0]),
                (65560, [-226.0, 860.0, 15.0]),
                (65561, [-258.0, 638.0, 478.0]),
            ]),
            node_parents: BTreeMap::from([(65561, 65560), (65560, 65537)]),
            fire_origin_nodes,
            ..ChassisModel::default()
        };
        let both = BTreeSet::from([0, 1]);
        let named = |node: &str, at: [f32; 3]| serde_json::json!({ "drawn_muzzles": { node: { "authored_key": 25, "position": at } } });
        let tip = [-320.7, 635.5, 416.5];
        let found = drawn_muzzles(&named("65561", tip), &model, &both).unwrap();
        assert_eq!(
            found.get(&3),
            Some(&vec![DrawnMuzzle {
                node: 65561,
                part: 1,
                at: tip
            }])
        );
        assert_eq!(found.len(), 1);
        // A second barrel on the same origin, held to the same terms.
        let second = [-240.0, 600.0, 470.0];
        let pair = |more: Value| serde_json::json!({ "drawn_muzzles": { "65561": { "authored_key": 25, "position": tip, "more": more } } });
        let found = drawn_muzzles(&pair(serde_json::json!([second])), &model, &both).unwrap();
        assert_eq!(
            found[&3].iter().map(|m| m.at).collect::<Vec<_>>(),
            [tip, second]
        );
        assert!(
            drawn_muzzles(
                &pair(serde_json::json!([[-258.0, 638.0, 280.0]])),
                &model,
                &both
            )
            .is_err()
        );
        assert!(drawn_muzzles(&pair(serde_json::json!(7)), &model, &both).is_err());
        // Past the reach of its origin; on no fire origin; its arm not drawn.
        assert!(drawn_muzzles(&named("65561", [-258.0, 638.0, 280.0]), &model, &both).is_err());
        assert!(drawn_muzzles(&named("65560", tip), &model, &both).is_err());
        assert!(drawn_muzzles(&named("65561", tip), &model, &BTreeSet::from([0])).is_err());
        assert!(
            drawn_muzzles(&serde_json::json!({}), &model, &both)
                .unwrap()
                .is_empty()
        );
    }

    /// **A hinge past the fit's cap takes a forced export that kept the
    /// muzzles**: forced with every watched point and its hinges within the
    /// rig limit, a package may move a hinge to the forced cap; forced with a
    /// muzzle moved, or not forced, or with nothing watched, it keeps the
    /// fit's cap.
    #[test]
    fn a_forced_package_moves_a_hinge_past_the_cap_only_with_its_muzzles_kept() {
        let kept = serde_json::json!({"rig_check": {"forced": true, "limit": 10.0, "watched": {
            "the eye": {"moved": 0.0, "hinges_moved": 0.0},
            "fire origin left_arm": {"moved": 0.0, "hinges_moved": 9.5}}}});
        assert!(forced_with_muzzles_kept(&kept));
        let moved = serde_json::json!({"rig_check": {"forced": true, "watched": {
            "the eye": {"moved": 0.0, "hinges_moved": 0.0},
            "fire origin left_arm": {"moved": 12.0, "hinges_moved": 0.0}}}});
        assert!(!forced_with_muzzles_kept(&moved));
        let swung = serde_json::json!({"rig_check": {"forced": true, "watched": {
            "the eye": {"moved": 0.0, "hinges_moved": 10.5}}}});
        assert!(!forced_with_muzzles_kept(&swung));
        let unforced = serde_json::json!({"rig_check": {"forced": false, "watched": {
            "the eye": {"moved": 0.0, "hinges_moved": 0.0}}}});
        assert!(!forced_with_muzzles_kept(&unforced));
        let unwatched = serde_json::json!({"rig_check": {"forced": true, "watched": {}}});
        assert!(!forced_with_muzzles_kept(&unwatched));
        assert!(!forced_with_muzzles_kept(&serde_json::json!({})));
        // A hinge the owner moved (the Panther's torso, 51) is set aside:
        // every point held over the other hinges it turns about.
        let owned = serde_json::json!({"rig_check": {"forced": true,
            "owner_hinges": {"12": 51.0}, "watched": {
            "the eye": {"moved": 0.0, "hinges_moved": 51.0, "hinges_moved_but_the_owners": 0.0},
            "fire origin left_arm": {"moved": 0.0, "hinges_moved": 51.0,
                "hinges_moved_but_the_owners": 9.5}}}});
        assert!(forced_with_muzzles_kept(&owned));
        // Another hinge past the limit still refuses it, as does a point
        // that itself moved, or one with no reading over the rest.
        let other = serde_json::json!({"rig_check": {"forced": true,
            "owner_hinges": {"12": 51.0}, "watched": {
            "the eye": {"moved": 0.0, "hinges_moved": 51.0, "hinges_moved_but_the_owners": 10.5}}}});
        assert!(!forced_with_muzzles_kept(&other));
        let itself = serde_json::json!({"rig_check": {"forced": true,
            "owner_hinges": {"12": 51.0}, "watched": {
            "the eye": {"moved": 12.0, "hinges_moved": 51.0, "hinges_moved_but_the_owners": 0.0}}}});
        assert!(!forced_with_muzzles_kept(&itself));
        let unread = serde_json::json!({"rig_check": {"forced": true,
            "owner_hinges": {"12": 51.0}, "watched": {
            "the eye": {"moved": 0.0, "hinges_moved": 51.0}}}});
        assert!(!forced_with_muzzles_kept(&unread));
        // No owner's hinge named: the swung hinge refuses it as before.
        let unnamed = serde_json::json!({"rig_check": {"forced": true,
            "owner_hinges": {}, "watched": {
            "the eye": {"moved": 0.0, "hinges_moved": 51.0, "hinges_moved_but_the_owners": 0.0}}}});
        assert!(!forced_with_muzzles_kept(&unnamed));
    }

    /// **A forced hinge that turns nothing watched may go further** (the
    /// Atlas's heels, 117.2; the owner, 2026-11-22): forced with the muzzles
    /// kept, a hinge no fire origin and not the eye turns about takes the
    /// leaf cap, one they turn about keeps the forced cap, and an unforced
    /// package keeps the fit's cap either way.
    #[test]
    fn a_forced_hinge_with_nothing_watched_below_it_takes_the_leaf_cap() {
        assert_eq!(move_cap(true, false), FORCED_LEAF_MOVE_CAP);
        assert_eq!(move_cap(true, true), FORCED_MOVE_CAP);
        assert_eq!(move_cap(false, false), MOVE_CAP);
        assert_eq!(move_cap(false, true), MOVE_CAP);
        // The Atlas's heels lie between the two caps: a fact of the
        // constants, so it is checked when this is compiled (clippy's
        // `assertions_on_constants` refuses it as a run-time assertion).
        const { assert!(117.2 <= FORCED_LEAF_MOVE_CAP && 117.2 > FORCED_MOVE_CAP) };
    }

    /// **The packages' folder in its order** (B14): `MERCS_REMAKE` where set
    /// and not empty, then [`BESIDE_EXE`] beside the executable where it is
    /// a folder, then the build tree's, and `Nowhere` (the build tree's
    /// path) where that is gone too; each answer's log line names it.
    #[test]
    fn the_packages_are_the_levers_then_beside_the_executable_then_the_build_trees() {
        let scratch =
            std::env::temp_dir().join(format!("mercs-remake-root-{}", std::process::id()));
        let exe_dir = scratch.join("copied");
        let exe = exe_dir.join("mercs-client.exe");
        let built = scratch.join("tree/assets/remake");
        std::fs::create_dir_all(&exe_dir).unwrap();
        let lever = || Some(std::ffi::OsString::from("D:/packages"));
        // Nothing beside it and no tree: nowhere, and the line says so.
        let (path, from) = root_from(None, Some(&exe), built.clone());
        assert_eq!((path.as_path(), from), (built.as_path(), RootFrom::Nowhere));
        let line = root_line(&path, from, Some(&exe));
        assert!(line.contains("no packages found"), "{line}");
        assert!(line.contains("every chassis draws the archive's"), "{line}");
        // The tree there: the tree's. An empty lever is unset.
        std::fs::create_dir_all(&built).unwrap();
        for unset in [None, Some(std::ffi::OsString::new())] {
            assert_eq!(
                root_from(unset, Some(&exe), built.clone()),
                (built.clone(), RootFrom::BuildTree)
            );
        }
        // A folder beside the executable comes before the tree; a file of
        // that name does not count.
        std::fs::write(exe_dir.join(BESIDE_EXE), b"not a folder").unwrap();
        assert_eq!(
            root_from(None, Some(&exe), built.clone()).1,
            RootFrom::BuildTree
        );
        std::fs::remove_file(exe_dir.join(BESIDE_EXE)).unwrap();
        std::fs::create_dir_all(exe_dir.join(BESIDE_EXE)).unwrap();
        let (path, from) = root_from(None, Some(&exe), built.clone());
        assert_eq!(
            (path.clone(), from),
            (exe_dir.join(BESIDE_EXE), RootFrom::BesideExe)
        );
        assert!(root_line(&path, from, Some(&exe)).contains("beside the executable"));
        // The lever before both, taken as given.
        assert_eq!(
            root_from(lever(), Some(&exe), built.clone()),
            (PathBuf::from("D:/packages"), RootFrom::Lever)
        );
        // No executable known: the tree's.
        assert_eq!(root_from(None, None, built.clone()).1, RootFrom::BuildTree);
        let _ = std::fs::remove_dir_all(scratch);
    }

    /// **Each committed package's model reads**, part for part as its
    /// manifest lists them: the drawn ones in the glTF, the insignia plates
    /// not.
    #[test]
    fn each_model_reads_as_its_manifest_lists_it() {
        for dir in [commando(), catapult()] {
            reads_as_its_manifest_lists_it(&dir);
        }
    }

    fn reads_as_its_manifest_lists_it(dir: &Path) {
        let manifest: Value =
            serde_json::from_slice(&std::fs::read(dir.join("remake.json")).unwrap()).unwrap();
        let meshes = glb_meshes(&std::fs::read(dir.join("model.glb")).unwrap()).unwrap();
        let mut drawn = 0;
        for (name, part) in manifest["parts"].as_object().unwrap() {
            let mesh = meshes.get(name.as_str());
            assert_eq!(part["drawn"].as_bool().unwrap(), mesh.is_some(), "{name}");
            if let Some(mesh) = mesh {
                assert_eq!(
                    mesh.indices.len() / 3,
                    part["triangles"].as_u64().unwrap() as usize,
                    "{name}"
                );
                assert!(
                    mesh.uvs
                        .iter()
                        .all(|uv| uv.iter().all(|c| (0. ..=1.).contains(c)))
                        || name.ends_with("WINSH")
                );
                drawn += 1;
            }
        }
        assert_eq!((drawn, meshes.len()), (13, 13));
    }

    /// **The schemes read**, and the mapping names an authored scheme for
    /// each of the original's eight, no two alike.
    #[test]
    fn the_schemes_read_and_map_the_originals_eight() {
        let schemes = schemes(&root()).unwrap();
        assert_eq!(schemes.schemes.len(), 11);
        let mapped: BTreeSet<_> = schemes.classic.iter().collect();
        assert_eq!(mapped.len(), 8);
        assert!(schemes.named("roughriders").is_some());
    }

    /// **The owner's bright schemes wear the dark face** (2026-11-22), and
    /// the other four the package's own.
    #[test]
    fn the_bright_schemes_wear_the_dark_face() {
        let schemes = schemes(&root()).unwrap();
        let dark: BTreeSet<&str> = schemes
            .schemes
            .iter()
            .filter(|s| s.dark_face)
            .map(|s| s.name.as_str())
            .collect();
        let bright = [
            "desert",
            "winter",
            "tiger desert",
            "industrial",
            "urban",
            "naval",
            "savanna",
        ];
        assert_eq!(dark, bright.into_iter().collect());
    }

    /// **A dark-face scheme composes the dark albedo**, where the package
    /// has one, and the package's own where not; any other scheme the own.
    /// Unpainted texels, so the albedo comes through as it is.
    #[test]
    fn a_dark_face_scheme_composes_the_dark_albedo() {
        let flat = |c: u8| image::RgbaImage::from_pixel(2, 2, image::Rgba([c, c, c, 255]));
        let clear = image::RgbaImage::new(2, 2);
        let mut package = Package {
            parts: Vec::new(),
            moved: BTreeMap::new(),
            muzzles: BTreeMap::new(),
            barrels: Vec::new(),
            gait: BTreeMap::new(),
            albedo: flat(200),
            albedo_dark: Some(flat(30)),
            normal: clear.clone(),
            orm: clear.clone(),
            paint_mask: clear.clone(),
            camo: clear.clone(),
            number: clear.clone(),
            insignia: clear,
        };
        let schemes = schemes(&root()).unwrap();
        let digits = image::RgbaImage::new(1, 1);
        let drawn = |package: &Package, name: &str| {
            let livery = Livery {
                scheme: schemes.named(name).unwrap(),
                number: None,
                insignia: None,
            };
            compose(package, &livery, &digits).get_pixel(0, 0).0[0]
        };
        assert_eq!(drawn(&package, "desert"), 30);
        assert_eq!(drawn(&package, "woodland"), 200);
        package.albedo_dark = None;
        assert_eq!(drawn(&package, "desert"), 200);
    }

    /// **A package's walk names only the walk's own fields**, with values of
    /// zero or more; none named is none.
    #[test]
    fn a_packages_gait_names_only_the_walks_fields() {
        let read = |g: Value| gait_settings(&serde_json::json!({ "gait": g }));
        assert_eq!(
            read(serde_json::json!({ "stride": 0.7 }))
                .unwrap()
                .get("stride"),
            Some(&0.7)
        );
        assert!(read(serde_json::json!({ "Stride!": 0.7 })).is_err());
        assert!(read(serde_json::json!({ "stride": -1.0 })).is_err());
        assert!(read(serde_json::json!({ "stride": "long" })).is_err());
        assert!(gait_settings(&serde_json::json!({})).unwrap().is_empty());
    }

    /// **A reference bake of the Commando in roughriders, numbered 07**, by
    /// `composition_reference.py` under Blender, from `insignia`; written into
    /// `MERCS_RENDER_OUT` or the temp folder. Panics, saying why, without
    /// Blender or when the bake fails.
    fn bake_reference(insignia: &image::RgbaImage) -> PathBuf {
        let program = std::env::var_os("MERCS_BLENDER")
            .map(PathBuf::from)
            .or_else(|| {
                ["5.2", "4.2"]
                    .iter()
                    .map(|v| format!("C:/Program Files/Blender Foundation/Blender {v}/blender.exe"))
                    .map(PathBuf::from)
                    .find(|p| p.exists())
            })
            .expect("no Blender: set MERCS_BLENDER, or MERCS_REMAKE_REFERENCE to a bake");
        let folder = std::env::var_os("MERCS_RENDER_OUT")
            .map_or_else(std::env::temp_dir, PathBuf::from)
            .join("composition-reference");
        std::fs::create_dir_all(&folder).unwrap();
        let team = folder.join("insignia.png");
        insignia.save(&team).unwrap();
        let out = folder.join("reference.png");
        let _ = std::fs::remove_file(&out);
        let remake = root();
        let script = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../tools/remake/composition_reference.py");
        let run = std::process::Command::new(&program)
            .args(["-b", "--factory-startup", "--python"])
            .arg(&script)
            .arg("--")
            .arg(remake.join("commando"))
            .arg(remake.join("schemes.json"))
            .arg(remake.join("digits.png"))
            .arg(&team)
            .args(["roughriders", "07"])
            .arg(&out)
            .output()
            .expect("Blender starts");
        assert!(
            run.status.success() && out.exists(),
            "the reference bake failed ({}): {}",
            run.status,
            String::from_utf8_lossy(&run.stderr)
        );
        out
    }

    /// **The Atlas's package validates against the archive's**: every drawn
    /// part, the heels on the remade feet's pins past the fit's cap (forced,
    /// with nothing watched below them: [`FORCED_LEAF_MOVE_CAP`]), and the
    /// owner's black skull for the bright schemes (2026-11-22) beside the
    /// ivory, worn by scheme.
    #[test]
    #[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
    fn the_atlas_package_validates_against_the_archive() {
        // the_commando_package_validates_against_the_archive
        // **The package validates against the archive's Commando**, and rebuilds
        // on the archive's rig: every drawn part, the plates listed and not drawn.
        {
            let bytes = std::fs::read(std::env::var("MERCS_PRJ").unwrap()).unwrap();
            let model = mercs_assets::chassis_model::geometry(&bytes, "commando", 1);
            let package = load(&commando(), "commando", &model).unwrap();
            let triangles: usize = package.parts.iter().map(|p| p.indices.len() / 3).sum();
            assert_eq!(
                (package.parts.len(), triangles),
                (13, 42770),
                "the_commando_package_validates_against_the_archive"
            );
            assert_eq!(
                package.parts.iter().filter(|p| p.glass).count(),
                1,
                "the_commando_package_validates_against_the_archive"
            );
            assert_eq!(
                package.muzzles.values().map(Vec::len).collect::<Vec<_>>(),
                [6, 6, 1],
                "the_commando_package_validates_against_the_archive: the chest's six tubes, the arm's six and the laser's"
            );
            // Another chassis's package is refused: its parts are not the Cicada's.
            let cicada = mercs_assets::chassis_model::geometry(&bytes, "cicada", 1);
            assert!(
                load(&commando(), "cicada", &cicada).is_err(),
                "the_commando_package_validates_against_the_archive"
            );
        }
        // the_catapult_package_validates_against_the_archive
        // **The Catapult's package validates against the archive's Catapult**:
        // thirteen drawn parts, the plates listed and not drawn, and no hinge
        // moved (the fit kept the archive's pivots; the thighs' 85 was past its
        // cap), so the rest pose is the archive's rig exactly.
        {
            let bytes = std::fs::read(std::env::var("MERCS_PRJ").unwrap()).unwrap();
            let model = mercs_assets::chassis_model::geometry(&bytes, "catapult", 1);
            let package = load(&catapult(), "catapult", &model).unwrap();
            let triangles: usize = package.parts.iter().map(|p| p.indices.len() / 3).sum();
            assert_eq!(
                (package.parts.len(), triangles),
                (13, 44256),
                "the_catapult_package_validates_against_the_archive"
            );
            assert_eq!(
                package.parts.iter().filter(|p| p.glass).count(),
                1,
                "the_catapult_package_validates_against_the_archive"
            );
            assert!(
                package.moved.is_empty(),
                "the_catapult_package_validates_against_the_archive"
            );
            // A mission spells its own `Catapult`; it is the one package.
            let spelled = super::package("Catapult", &model).unwrap();
            assert!(
                Arc::ptr_eq(&spelled, &super::package("catapult", &model).unwrap()),
                "the_catapult_package_validates_against_the_archive"
            );
            // Nor is it the Commando's.
            let commando = mercs_assets::chassis_model::geometry(&bytes, "commando", 1);
            assert!(
                load(&catapult(), "commando", &commando).is_err(),
                "the_catapult_package_validates_against_the_archive"
            );
        }
        // the_timber_wolf_package_validates_against_the_archive
        // **The Timber Wolf's package validates against the archive's Timber
        // Wolf**: thirteen drawn parts, the plates listed and not drawn, the
        // glass its own part, and no hinge moved (every part came as Meshy's own
        // piece, so the fit kept the archive's pivots). **And its cockpit
        // variant** after them: the torso less the cabin (`export.py
        // --cockpit-cut`), which leaves the cabin about the raised eye (its
        // cockpit's `eye_raise`, 50) open where the whole torso closes over it.
        {
            let bytes = std::fs::read(std::env::var("MERCS_PRJ").unwrap()).unwrap();
            let model = mercs_assets::chassis_model::geometry(&bytes, "timbrwlf", 1);
            let package = load(&timbrwlf(), "timbrwlf", &model).unwrap();
            let (ordinary, variants): (Vec<&Part>, Vec<&Part>) =
                package.parts.iter().partition(|p| !p.cockpit);
            let triangles: usize = ordinary.iter().map(|p| p.indices.len() / 3).sum();
            assert_eq!(
                (ordinary.len(), triangles),
                (13, 42452),
                "the_timber_wolf_package_validates_against_the_archive"
            );
            assert_eq!(
                package.parts.iter().filter(|p| p.glass).count(),
                1,
                "the_timber_wolf_package_validates_against_the_archive"
            );
            assert!(
                package.moved.is_empty(),
                "the_timber_wolf_package_validates_against_the_archive"
            );
            assert_eq!(
                variants.len(),
                1,
                "the_timber_wolf_package_validates_against_the_archive"
            );
            assert!(
                package.parts.last().is_some_and(|p| p.cockpit),
                "the_timber_wolf_package_validates_against_the_archive"
            );
            let variant = variants[0];
            assert_eq!(
                model.part_names[variant.index], "TW1_HEAD",
                "the_timber_wolf_package_validates_against_the_archive"
            );
            let whole = ordinary.iter().find(|p| p.index == variant.index).unwrap();
            // **Nothing of it inside the cabin**, where the whole torso closes
            // over the eye: a box well inside the vault, about the raised eye in
            // the package's frame (the archive's turned about y, so ahead is -z):
            // 50 each side, 100 under to 20 over (under its ceiling across that
            // width), 150 ahead to 40 behind.
            let eye = model.eye_origin.unwrap();
            let eye = [-eye[0], eye[1] + 50.0, -eye[2]];
            let inside = |part: &Part| {
                part.positions
                    .iter()
                    .filter(|p| {
                        let d = [p[0] - eye[0], p[1] - eye[1], p[2] - eye[2]];
                        d[0].abs() < 50.0
                            && (-100.0..20.0).contains(&d[1])
                            && (-150.0..40.0).contains(&d[2])
                    })
                    .count()
            };
            assert!(
                inside(whole) > 0,
                "the_timber_wolf_package_validates_against_the_archive: the whole torso closes over the eye"
            );
            assert_eq!(
                inside(variant),
                0,
                "the_timber_wolf_package_validates_against_the_archive: the cockpit's leaves the cabin open"
            );
        }
        // the_jenner_package_validates_against_the_archive
        // **The JR7-D package validates against the mission chassis, isjenner**:
        // eleven drawn parts, separate glass, and six moved leg hinges. The
        // archive's unused `jenner` chassis must not take this package.
        {
            let bytes = std::fs::read(std::env::var("MERCS_PRJ").unwrap()).unwrap();
            let model = mercs_assets::chassis_model::geometry(&bytes, "isjenner", 1);
            let package = load(&isjenner(), "isjenner", &model).unwrap();
            let triangles: usize = package.parts.iter().map(|p| p.indices.len() / 3).sum();
            assert_eq!(
                (package.parts.len(), triangles),
                (11, 44467),
                "the_jenner_package_validates_against_the_archive"
            );
            assert_eq!(
                package.parts.iter().filter(|p| p.glass).count(),
                1,
                "the_jenner_package_validates_against_the_archive"
            );
            assert_eq!(
                package.moved.len(),
                6,
                "the_jenner_package_validates_against_the_archive"
            );
            assert_eq!(
                package.muzzles.values().map(Vec::len).collect::<Vec<_>>(),
                [4, 2, 2],
                "the_jenner_package_validates_against_the_archive: the launcher's four lids and two lasers to each arm"
            );
            let spelled = super::package("IsJenner", &model).unwrap();
            assert!(
                Arc::ptr_eq(&spelled, &super::package("isjenner", &model).unwrap()),
                "the_jenner_package_validates_against_the_archive"
            );
            let unused = mercs_assets::chassis_model::geometry(&bytes, "jenner", 1);
            assert!(
                load(&isjenner(), "jenner", &unused).is_err(),
                "the_jenner_package_validates_against_the_archive"
            );
        }
        // the_kit_fox_package_validates_against_the_archive
        // **The Kit Fox package validates against the archive's `kitfox`**:
        // fourteen drawn parts (a hip housing, an upper leg, a lower leg, a foot
        // and a toe to each leg), separate glass, and six moved leg hinges: the
        // knees onto their discs at the fit's cap, the ankles and the toes. No
        // fire origin and not the eye turns about any of them, so the package
        // is not forced.
        {
            let bytes = std::fs::read(std::env::var("MERCS_PRJ").unwrap()).unwrap();
            let model = mercs_assets::chassis_model::geometry(&bytes, "kitfox", 1);
            let package = load(&kitfox(), "kitfox", &model).unwrap();
            let triangles: usize = package.parts.iter().map(|p| p.indices.len() / 3).sum();
            assert_eq!(
                (package.parts.len(), triangles),
                (14, 44682),
                "the_kit_fox_package_validates_against_the_archive"
            );
            assert_eq!(
                package.parts.iter().filter(|p| p.glass).count(),
                1,
                "the_kit_fox_package_validates_against_the_archive"
            );
            assert_eq!(
                package.moved.len(),
                6,
                "the_kit_fox_package_validates_against_the_archive"
            );
            // Each arm's gun mouth, 77 and 73 behind the archive's points.
            assert_eq!(
                package.muzzles.values().map(Vec::len).collect::<Vec<_>>(),
                [1, 1],
                "the_kit_fox_package_validates_against_the_archive: the arms' mouths"
            );
        }
        // the_crab_package_validates_against_the_archive
        // **The Crab package validates against the archive's `crab`**: thirteen
        // drawn parts (the body, the hip block, two arms, and an upper leg, a
        // lower leg and two toe plates to each leg), its cupola's glass on one
        // side only, and eight moved hinges: the knees, front toes and shoulders
        // onto their round forms within the fit's cap, and the hips onto the
        // thigh's disc 49.7 off, past it, on the owner's word (2026-12-01), so
        // the export was forced. The shoulders are the owner's hinges too: the
        // arms' fire origins turn about them (14.2 and 18.7), and the arms swing
        // 13.9 degrees at most, so the drawn muzzles part from the simulation's
        // by 4.6 at most; no other point moves.
        //
        // **Its shots leave from its bores** (the owner, flying it, 2026-12-01:
        // "Remade crab will need to have muzzle positions adjusted"): three drawn
        // muzzles, the claw's, the tube's lip and the nose's, 43.9, 46.1 and
        // 21.0 from their fire origins (`gates.py muzzles`). **And from its seat
        // the hull is drawn less its cabin** (2026-12-02): the head part is the
        // whole hull and the nose ahead of the cupola, so its cockpit variant
        // (`cockpit_parts`) keeps all of it but the cabin's volume.
        {
            let bytes = std::fs::read(std::env::var("MERCS_PRJ").unwrap()).unwrap();
            let model = mercs_assets::chassis_model::geometry(&bytes, "crab", 1);
            let package = load(&crab(), "crab", &model).unwrap();
            let drawn: Vec<&Part> = package.parts.iter().filter(|p| !p.cockpit).collect();
            let triangles: usize = drawn.iter().map(|p| p.indices.len() / 3).sum();
            assert_eq!(
                (drawn.len(), triangles),
                (13, 40600),
                "the_crab_package_validates_against_the_archive"
            );
            let cut: Vec<usize> = package
                .parts
                .iter()
                .filter(|p| p.cockpit)
                .map(|p| p.indices.len() / 3)
                .collect();
            assert_eq!(
                cut,
                [18322],
                "the_crab_package_validates_against_the_archive: the hull and nose from the seat, less the cabin"
            );
            assert_eq!(
                package.parts.iter().filter(|p| p.glass).count(),
                1,
                "the_crab_package_validates_against_the_archive"
            );
            assert_eq!(
                package.moved.len(),
                8,
                "the_crab_package_validates_against_the_archive"
            );
            assert_eq!(
                package.muzzles.len(),
                3,
                "the_crab_package_validates_against_the_archive: the claw's, the tube's and the nose's"
            );
            // Its own walk, tuned in the IK lab with the owner (2026-12-02): a
            // shorter walking stride and a softer bob, so it does not sink on its
            // straight legs; the run's stride kept; its stance led forward and
            // its catch-step across a drift held in reach, so its rear flaps clear
            // the hull and its feet hold in a hard turn.
            let want = [
                ("bob", 0.4),
                ("drift_step", 0.6),
                ("lead", 0.65),
                ("run_stride", 1.71),
                ("stride", 0.7),
            ];
            assert_eq!(
                package
                    .gait
                    .iter()
                    .map(|(k, v)| (k.as_str(), *v))
                    .collect::<Vec<_>>(),
                want,
                "the_crab_package_validates_against_the_archive"
            );
        }
        // the_warhawk_package_validates_against_the_archive
        // **The Warhawk's package validates against the archive's `warhawk`**
        // (2026-12-23): thirteen drawn parts and the four gun barrels cut from its
        // arms, its pane the glass and the emblem card (`DECAL`) not drawn; eight moved hinges, the hips past the fit's
        // cap on the owner's word and the front toes past it on no point that is
        // watched, so the export was forced. **Two barrels to each arm**, the
        // upper outer one first (`barrel_of`), on each arm's own side. From its
        // seat the head part, which is the whole torso, is drawn less its cabin.
        {
            let bytes = std::fs::read(std::env::var("MERCS_PRJ").unwrap()).unwrap();
            let model = mercs_assets::chassis_model::geometry(&bytes, "warhawk", 1);
            let package = load(&root().join("warhawk"), "warhawk", &model).unwrap();
            let drawn: Vec<&Part> = package.parts.iter().filter(|p| !p.cockpit).collect();
            let triangles: usize = drawn.iter().map(|p| p.indices.len() / 3).sum();
            assert_eq!(
                (drawn.len(), triangles),
                (17, 41025),
                "the_warhawk_package_validates_against_the_archive"
            );
            let cut: Vec<usize> = package
                .parts
                .iter()
                .filter(|p| p.cockpit)
                .map(|p| p.indices.len() / 3)
                .collect();
            assert_eq!(
                cut,
                [7328],
                "the_warhawk_package_validates_against_the_archive: the head from the seat, less the cabin"
            );
            assert_eq!(
                package.parts.iter().filter(|p| p.glass).count(),
                1,
                "the_warhawk_package_validates_against_the_archive"
            );
            assert_eq!(
                package.moved.len(),
                8,
                "the_warhawk_package_validates_against_the_archive"
            );
            let barrels: Vec<usize> = package.muzzles.values().map(Vec::len).collect();
            assert_eq!(
                barrels,
                [2, 2],
                "the_warhawk_package_validates_against_the_archive: two to each arm"
            );
            // **Its four barrels are parts of their own** (`crate::barrels`; the
            // owner, 2026-12-23), each standing wholly ahead of its housing,
            // out to the tip of the muzzle it stands for, in the order its
            // arm's weapons take them, and hidden and lost with the arm.
            assert_eq!(
                package
                    .barrels
                    .iter()
                    .map(|b| (b.location, b.nth))
                    .collect::<Vec<_>>(),
                [(5, 0), (5, 1), (4, 0), (4, 1)]
            );
            for part in &package.parts {
                let Some(barrel) = part.barrel.map(|n| package.barrels[n]) else {
                    continue;
                };
                assert_eq!(
                    part.index, package.muzzles[&barrel.location][barrel.nth].part,
                    "on its muzzle's arm"
                );
                // The package's points are held turned half round.
                for [x, y, z] in &part.positions {
                    let off = (-x - barrel.tip[0]).hypot(y - barrel.tip[1]);
                    assert!(off < 45.0 && (351.0..=861.0).contains(&-z), "{off} {z}");
                }
            }
            // Its own walk, from the owner's first flight (2026-12-23: "over
            // extending a little bit and several of the leg movements have
            // sections clipping"): a stride its legs can reach, led forward,
            // and a run that throws the body no higher than they follow.
            let want = [
                ("bob", 0.6),
                ("lead", 0.65),
                ("run_compress", 0.08),
                ("run_duty", 0.36),
                ("run_lift", 0.6),
                ("run_rise", 0.03),
                ("run_stride", 1.5),
                ("stride", 0.75),
            ];
            assert_eq!(
                package
                    .gait
                    .iter()
                    .map(|(k, v)| (k.as_str(), *v))
                    .collect::<Vec<_>>(),
                want,
                "the_warhawk_package_validates_against_the_archive"
            );
            // **The scope's figure faces the way the Mech does**: its faces, in
            // the archive model's axes, reach furthest ahead at the barrels'
            // tips, and each arm lies on the side its shots leave from. (The
            // first build drew it backwards.)
            let faces = crate::remake_mission::faces(&package);
            assert_eq!(faces.len(), 41025);
            let corners = |section: u8| {
                faces
                    .iter()
                    .filter(move |(_, s)| *s == section)
                    .flat_map(|(t, _)| *t)
            };
            for arm in [4u8, 5] {
                let ahead = corners(arm).map(|p| p[2]).fold(f32::MIN, f32::max);
                let behind = corners(arm).map(|p| p[2]).fold(f32::MAX, f32::min);
                assert!(ahead > 800.0 && behind > -600.0, "{ahead} {behind}");
            }
            for origin in [4usize, 5].map(|at| model.fire_origins[at].expect("an arm's")) {
                let near = [4u8, 5]
                    .into_iter()
                    .filter(|&arm| corners(arm).all(|p| p[0] * origin[0] > 0.0))
                    .count();
                assert_eq!(near, 1, "one arm on that side, wholly");
            }
        }
        // the_centurion_package_validates_against_the_archive
        // **The Centurion's package validates against the archive's**: thirteen
        // drawn parts and the glass its own. Ten hinges moved,
        // six past the fit's cap on the owner's word (2026-12-03), so the export
        // was forced: the knees onto the thighs' discs (56.5), the front toes onto
        // the shins' ankle drums with the rear toes (71.5 and 35.6: the ankle he
        // asked for, his own foot), the shoulders onto the arms' discs (both
        // 43.9: the left arm is the right's mirror, his hinges for the arms'
        // muzzles). Its launcher's eight tubes are drawn muzzles (2026-12-23),
        // and two more: the autocannon's bore and the knuckles of
        // his hand on the left arm (his second arm pass after his first flight:
        // the right arm mirrored, its barrel cut back and tapered to a wrist). It
        // walks its own walk (below). **From its seat the head is drawn less its
        // cabin** (2026-12-04): the head part is the whole torso, so its cockpit
        // variant keeps all of it but the cabin's volume (13,547 triangles).
        {
            let bytes = std::fs::read(std::env::var("MERCS_PRJ").unwrap()).unwrap();
            let model = mercs_assets::chassis_model::geometry(&bytes, "centurio", 1);
            let package = load(&root().join("centurio"), "centurio", &model).unwrap();
            let drawn: Vec<&Part> = package.parts.iter().filter(|p| !p.cockpit).collect();
            let triangles: usize = drawn.iter().map(|p| p.indices.len() / 3).sum();
            assert_eq!(
                (drawn.len(), triangles),
                (13, 45692),
                "the_centurion_package_validates_against_the_archive"
            );
            let cut: Vec<usize> = package
                .parts
                .iter()
                .filter(|p| p.cockpit)
                .map(|p| p.indices.len() / 3)
                .collect();
            assert_eq!(
                cut,
                [13547],
                "the_centurion_package_validates_against_the_archive: the head from the seat, less the cabin"
            );
            assert_eq!(
                package.parts.iter().filter(|p| p.glass).count(),
                1,
                "the_centurion_package_validates_against_the_archive"
            );
            assert_eq!(
                package.moved.len(),
                10,
                "the_centurion_package_validates_against_the_archive"
            );
            assert_eq!(
                package.muzzles.values().map(Vec::len).collect::<Vec<_>>(),
                [8, 1, 1],
                "the_centurion_package_validates_against_the_archive: the launcher's eight tubes, the hand's and the autocannon's"
            );
            // Its own walk, tuned in the IK lab with the owner (2026-12-04, after
            // his second flight: "a slight limp in the step ... when cornering the
            // legs skip ... up and down slope behaviour"): a shorter stride, so its
            // legs (522, the knees moved up) are not at the end of their reach on
            // the archive's stride, which limped at a slow walk and skipped the
            // outer foot in a turn; less of the archive's toe tip in the swing, so
            // its two-plate feet do not snap level and back ("flapping"); an
            // earlier lift-off at a run, half the run's rise, a gentler height and
            // the stance a little forward, so the trailing leg does not hold the
            // body down before it lifts (the "vertical pop"); and longer steps over
            // uneven ground ("increase the stride a bit more on the slopes").
            let want = [
                ("ease_height", 0.35),
                ("lead", 0.55),
                ("run_duty", 0.18),
                ("run_rise", 0.07),
                ("slope_step", 0.5),
                ("stride", 0.65),
                ("swing_tilt", 0.4),
            ];
            assert_eq!(
                package
                    .gait
                    .iter()
                    .map(|(k, v)| (k.as_str(), *v))
                    .collect::<Vec<_>>(),
                want,
                "the_centurion_package_validates_against_the_archive"
            );
        }
        // the_panther_package_validates_against_the_archive
        // **The PNT-9R's package validates against the archive's Panther**:
        // thirteen drawn parts, the glass its own part, and the two knee hinges
        // moved onto the shins' cylinders, 62.6 from the archive's: past the
        // fit's cap, so the export was forced, its rig check keeping every
        // muzzle and the eye (the owner, 2026-11-15); and the torso hinge moved
        // 51 onto the remade waist's middle, on the owner's word (the second
        // pass), set aside by the rig check. Its arms end in the owner's fists
        // (the second pass, 2026-11-16: 40,214 triangles before them). It is no
        // other light chassis's.
        {
            let bytes = std::fs::read(std::env::var("MERCS_PRJ").unwrap()).unwrap();
            let model = mercs_assets::chassis_model::geometry(&bytes, "panther", 1);
            let package = load(&panther(), "panther", &model).unwrap();
            let triangles: usize = package.parts.iter().map(|p| p.indices.len() / 3).sum();
            assert_eq!(
                (package.parts.len(), triangles),
                (13, 48474),
                "the_panther_package_validates_against_the_archive"
            );
            assert_eq!(
                package.parts.iter().filter(|p| p.glass).count(),
                1,
                "the_panther_package_validates_against_the_archive"
            );
            assert_eq!(
                package.moved.len(),
                3,
                "the_panther_package_validates_against_the_archive"
            );
            // The torso hinge on the remade waist, the knees on the shins.
            assert_eq!(
                package.moved.get(&65548),
                Some(&[0.0, 577.0, -27.0]),
                "the_panther_package_validates_against_the_archive"
            );
            assert_eq!(
                package.moved.get(&65539),
                Some(&[149.0, 323.0, -48.0]),
                "the_panther_package_validates_against_the_archive"
            );
            // The PPC drawn from its barrel's tip, on the arm it hangs under:
            // the PPC's origin has one (the owner, 2026-11-16) and the SRM's
            // the chest's six tubes (2026-12-24).
            let ppc = model
                .fire_origin_nodes
                .iter()
                .position(|n| *n == Some(65561))
                .unwrap();
            let muzzle = package.muzzles.get(&ppc).unwrap()[0];
            assert_eq!(
                model.part_names[muzzle.part], "PR1_RARM",
                "the_panther_package_validates_against_the_archive"
            );
            assert_eq!(
                package.muzzles.values().map(Vec::len).collect::<Vec<_>>(),
                [6, 1],
                "the_panther_package_validates_against_the_archive: the chest's six tubes and the PPC's bore"
            );
            let spelled = super::package("Panther", &model).unwrap();
            assert!(
                Arc::ptr_eq(&spelled, &super::package("panther", &model).unwrap()),
                "the_panther_package_validates_against_the_archive"
            );
            let jenner = mercs_assets::chassis_model::geometry(&bytes, "isjenner", 1);
            assert!(
                load(&panther(), "isjenner", &jenner).is_err(),
                "the_panther_package_validates_against_the_archive"
            );
        }
        let bytes = std::fs::read(std::env::var("MERCS_PRJ").unwrap()).unwrap();
        let model = mercs_assets::chassis_model::geometry(&bytes, "atlas", 1);
        let package = load(&atlas(), "atlas", &model).unwrap();
        let triangles: usize = package.parts.iter().map(|p| p.indices.len() / 3).sum();
        // With the knee and waist drums (the owner, 2026-11-22), 2,740 of them.
        assert_eq!((package.parts.len(), triangles), (13, 49294));
        assert_eq!(package.parts.iter().filter(|p| p.glass).count(), 1);
        // The heels, 117.2 from the archive's, under the leaf cap and past
        // every other.
        assert_eq!(package.moved.len(), 2);
        assert_eq!(package.moved.get(&65542), Some(&[186.0, 50.0, 50.0]));
        assert_eq!(package.moved.get(&65547), Some(&[-186.0, 50.0, 50.0]));
        // Its launchers' top tubes: one of the left bank's, two of the right's
        // (the LRM's and the SRM's), baked again on 2026-12-23.
        let mut tubes: Vec<_> = package
            .muzzles
            .values()
            .flatten()
            .map(|m| (m.node, model.part_names[m.part].as_str()))
            .collect();
        tubes.sort_unstable();
        let head = "AT1_HEAD";
        assert_eq!(tubes, [(65556, head), (65557, head), (65557, head)]);
        // The dark face: the atlas's size, and worn only by the bright schemes.
        let dark = package.albedo_dark.as_ref().expect("the dark face");
        assert_eq!(dark.dimensions(), package.albedo.dimensions());
        assert_ne!(dark.as_raw(), package.albedo.as_raw());
        let (schemes, _) = shared().unwrap();
        for scheme in &schemes.schemes {
            let worn = package.albedo_for(scheme);
            assert_eq!(
                std::ptr::eq(worn, dark),
                scheme.dark_face,
                "{}",
                scheme.name
            );
        }
        let catapult = mercs_assets::chassis_model::geometry(&bytes, "catapult", 1);
        assert!(load(&atlas(), "catapult", &catapult).is_err());
    }

    /// **The livery composed here is the reference shader's**: the Commando
    /// in roughriders, numbered 07, wearing the archive's Roughriders
    /// insignia, against `camo_preview.py`'s shader baked into the atlas
    /// (`MERCS_REMAKE_REFERENCE`, a PNG whose alpha marks the covered texels;
    /// without it the test bakes one with Blender, `tools/remake/
    /// composition_reference.py`, from the archive's insignia, as the archive
    /// suite has no reference to hand: `MERCS_BLENDER` names the program, else
    /// Blender 5.2 or 4.2 in its usual folder, and a machine with none fails).
    #[test]
    #[ignore = "needs MERCS_PRJ, and Blender (or a reference bake in MERCS_REMAKE_REFERENCE)"]
    fn the_composition_matches_the_reference_shader() {
        let bytes = std::fs::read(std::env::var("MERCS_PRJ").unwrap()).unwrap();
        let model = mercs_assets::chassis_model::geometry(&bytes, "commando", 1);
        let package = load(&commando(), "commando", &model).unwrap();
        let (schemes, digits) = shared().unwrap();
        let insignia = company_insignia(&bytes).unwrap();
        let composed = compose(
            &package,
            &Livery {
                scheme: schemes.named("roughriders").unwrap(),
                number: Some(7),
                insignia: Some(&insignia),
            },
            digits,
        );
        let reference = match std::env::var_os("MERCS_REMAKE_REFERENCE") {
            Some(path) => path.into(),
            None => bake_reference(&insignia),
        };
        let reference = image::open(reference).unwrap().to_rgba8();
        let (mut covered, mut total, mut worst, mut over) = (0usize, 0u64, 0u8, [0usize; 3]);
        let mut where_worst = BTreeMap::new();
        for (x, y, r) in reference.enumerate_pixels() {
            if r.0[3] == 0 {
                continue;
            }
            covered += 1;
            let c = composed.get_pixel(x, y).0;
            let d = (0..3).map(|i| c[i].abs_diff(r.0[i])).max().unwrap();
            total += u64::from(d);
            worst = worst.max(d);
            for (slot, limit) in over.iter_mut().zip([1u8, 3, 8]) {
                if d > limit {
                    *slot += 1;
                }
            }
            if d > 3 {
                let slot = if package.number.get_pixel(x, y).0[2] > 127 {
                    "number"
                } else if package.insignia.get_pixel(x, y).0[2] > 127 {
                    "insignia"
                } else {
                    "paint"
                };
                *where_worst.entry(slot).or_insert(0usize) += 1;
            }
        }
        let mean = total as f64 / covered as f64;
        println!(
            "composition: {covered} texels, mean difference {mean:.3}, worst {worst}, over 1: {}, over 3: {}, over 8: {}; over 3 by where: {where_worst:?}",
            over[0], over[1], over[2]
        );
        assert!(covered > 1_000_000);
        assert!(mean < 0.5, "mean difference {mean:.3}");
        assert!(
            over[2] * 10_000 < covered,
            "{} texels differ by more than 8",
            over[2]
        );
    }

    /// **The coatings' file**: the Atlas wears `dark` with no choice (the
    /// owner, 2026-12-06), every other chassis `clear`; `dark`'s shade from
    /// the file, every other coating's 1. A shade outside 0 to 1, or a
    /// chassis's coating the file does not hold, is refused.
    #[test]
    fn the_atlas_wears_dark_glass_by_default() {
        let visors = read_visors(&root()).expect("visors.json");
        if std::env::var(ATLAS_GLASS_LEVER).is_err() {
            assert_eq!(visors.default_for("atlas"), "dark");
            assert_eq!(visors.default_for("Atlas"), "dark", "any case");
        }
        assert_eq!(visors.default_for("catapult"), "clear");
        assert_eq!(visors.default, "clear");
        if std::env::var(DARK_SHADE_LEVER).is_err() {
            assert_eq!(visors.shade("dark"), 0.05);
        }
        for name in ["clear", "gold", "smoke", "no such coating"] {
            assert_eq!(visors.shade(name), 1.0, "{name}");
        }
        let dir = std::env::temp_dir().join(format!("mercs-visors-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let try_file = |json: &str| {
            std::fs::write(dir.join("visors.json"), json).unwrap();
            read_visors(&dir).map(|v| v.chassis)
        };
        let one = r#"{"default": "clear", "visors": [{"name": "clear", "tint": [1, 2, 3]}"#;
        assert!(try_file(&format!("{one}], \"chassis\": {{\"atlas\": \"clear\"}}}}")).is_ok());
        assert!(
            try_file(&format!("{one}]}}")).unwrap().is_empty(),
            "no chassis"
        );
        assert!(try_file(&format!("{one}], \"chassis\": {{\"atlas\": \"dark\"}}}}")).is_err());
        assert!(try_file(&format!("{one}], \"chassis\": {{\"Atlas\": \"clear\"}}}}")).is_err());
        let shaded =
            r#"{"default": "clear", "visors": [{"name": "clear", "tint": [1, 2, 3], "shade": "#;
        assert!(try_file(&format!("{shaded}1.5}}]}}")).is_err());
        assert!(try_file(&format!("{shaded}0.5}}]}}")).is_ok());
        std::fs::remove_dir_all(&dir).ok();
    }
}
