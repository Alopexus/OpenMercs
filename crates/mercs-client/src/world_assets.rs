//! **The world's remade assets drawn in flight** (the plan's W4, ADR 0049):
//! a remade world package drawn through the GPU world renderer in place of
//! the original's faces, at every placement of its `POLY`, intact and
//! destroyed, the original kept wherever no package is found, so stream W
//! lands asset by asset.
//!
//! # The lever, and the default
//!
//! `MERCS_WORLD_ASSETS=remade` draws the packages found; `original` draws
//! the archive's world as before, and then nothing here runs. **Unset, a
//! game played draws the remade world on the scenes the owner has
//! flown it on** ([`REMADE_SCENES`], [`for_flight`]; item 1 of the next
//! ten, his answer of 2026-11-11 to the census's third question), where
//! its packages are found; every other scene, a net game, and a run that
//! plays under no settings (a self-test, a review, a probe) draw the
//! archive's, as all did before.
//! `MERCS_WORLD_ASSETS_DIR` names where the packages are, one or more
//! folders separated by `;`, each holding `<poly>-<key>/model.glb` and
//! `remake.json` (W3's and W3s's `packages` folders); unset, the
//! repository's `imports/remake/world/packages`, where the share's would be
//! copied. Nothing of a package is ever committed.
//!
//! **A package may be some scenes' own** (`remake.json`'s
//! [`ONLY_SCENES_FIELD`]): where one scene wants of a sheet what the others
//! that place it do not (med1scn1's road: a bore through range A, gaps
//! through G and L), its variant stands in the same roots beside the
//! package every scene shares, under the same `POLY` and key. A flight on
//! one of the scenes it names takes it first; a flight on any other leaves
//! it ([`package_dirs`], [`for_scene`]). So one set of roots serves every
//! scene, a packaged build's `world-packages` included.
//!
//! `MERCS_WORLD_ASSETS_SHEETS` says when a remade terrain sheet is drawn:
//! `relief`, **the default** (the owner's answer 7 to wave 2: the carved
//! sheets draw only with ground relief on), draws a sheet exactly when the
//! flight collides with it (W5, [`crate::sheet_collision`]), which is under
//! the ground relief rule, so the surface drawn is the surface a shot stops
//! on and a Mech stands on; `always` draws every one found, the rule off
//! included, where a carved sheet draws up to 21.7 m behind the original's
//! surface a shot stops on (a review lever, W4's old default); `never`
//! draws structures alone. **A flight whose look is Classic's draws no
//! remade sheet** under any of the three (W10, the owner's Q28 of stage 4:
//! "We'll refuse remade sheets under classic."), unless a replay collides
//! with one its recording names; **and no remade structure** (W11, his Q19
//! of stage 5, "Yes."): Classic draws the original world entirely, whatever
//! the lever says. A structure is drawn only (its box is the original's), so
//! no recording names one and a replay is the same either way.
//!
//! **Only the GPU world draws them.** The CPU stage, the software
//! renderer, the radar's plan and the image enhancement view draw the
//! archive's faces whatever the lever says, and the log says so.
//!
//! # Paired by name and geometry key
//!
//! A package names its `POLY` and carries the geometry key of the decoded
//! resource it was made from (`mercs_assets::geometry_key`). The archive's
//! `POLY` of that name is decoded here exactly as the world decodes it and
//! keyed again; only a match is drawn, so a package made against another
//! archive's geometry, or a renamed resource, draws the original. No archive
//! number is read from a package.
//!
//! # In place of the original's faces, by the original's transforms
//!
//! The world bakes each placement's faces into world space, the drawn
//! blocks' (the nearest alternative and every part) in block order. Each
//! drawn block of a matched placement is found again in
//! `MissionWorld::faces`, and **proved**: the block's own faces, placed by
//! the placement's world matrix and build scale exactly as
//! `mercs_assets::scene::assemble` places them, must equal the world's
//! corners to the bit, or that placement keeps the original. The remade
//! block is placed by the same arithmetic. So the remake stands where the
//! original stood, a path task's carry and a destroyed form's reveal move it
//! as they move the original's run (`crate::resident_world` draws the remade
//! run wherever it would have drawn the original's), and a wreck's thrown
//! parts are its parts, block by block.
//!
//! # Wearing the original's images
//!
//! A material is named by its image's pixel key (stream T's
//! `mercs_texgen::pixel_key`); the image of the mission with that key is
//! bound. Where the mission has none (a block shared with a scene that binds
//! other images), the image the original's faces of the material's surface
//! words bind in this mission is bound, and the log counts it. A `flat.<word>`
//! material takes the colour the original's flat faces of that word have.
//! The texel pair is the package's own UV, which W2's export wrote through
//! the game's normalisation, so a remade face lying where an original face
//! lay shows the same texels. The light is the original's: one flat term a
//! triangle, from its own normal. **Collision never changes here**: a
//! sheet's is [`crate::sheet_collision`]'s (W5), and a structure keeps its
//! original box in every case.
pub mod sheet_lod;
pub mod sheet_normals;

use crate::resident_world::image_keys;
use mercs_app::world::MissionWorld;
use mercs_assets::mesh::{self, Mesh, MeshVertex};
use mercs_assets::scene::{self, DEFAULT_BIAS, SCENE_BASIS};
use mercs_formats::bwd_scene::Matrix4;
use mercs_formats::poly::{self, SurfaceWord};
use mercs_formats::prj_directory;
use mercs_render::math::Vec3;
use mercs_render::raster::{Face, MAX_FACE_CORNERS};
use serde_json::Value;
use std::collections::{BTreeMap, HashMap};
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// `MERCS_WORLD_ASSETS=original|remade`.
pub const LEVER: &str = "MERCS_WORLD_ASSETS";
/// `MERCS_WORLD_ASSETS_DIR=<folder>[;<folder>...]`.
pub const DIR_LEVER: &str = "MERCS_WORLD_ASSETS_DIR";
/// `MERCS_WORLD_ASSETS_SHEETS=always|relief|never`.
pub const SHEETS_LEVER: &str = "MERCS_WORLD_ASSETS_SHEETS";
/// **`MERCS_SHEET_SEAT=off`**: a remade sheet made anew is placed exactly as
/// the original is, as it was before the seat
/// (`mercs_app::sheet_collision::seated`): on a scene whose floor lies
/// under the one it was made on, its outline stands over the ground on its
/// skirt. Unset, it is set on the floor. A new flight's alone: a replay
/// seats as its recording did.
pub const SEAT_LEVER: &str = "MERCS_SHEET_SEAT";

/// Whether [`SEAT_LEVER`]'s word turns the seat off.
#[must_use]
pub fn seat_off(word: Option<&str>) -> bool {
    word.is_some_and(|word| {
        ["off", "0", "no", "authored", "original"]
            .iter()
            .any(|off| word.trim().eq_ignore_ascii_case(off))
    })
}
/// `MERCS_WORLD_ASSETS_MARK=1`: a review lever, every remade face drawn
/// flat in a colour of its package's, so a frame shows what is remade.
pub const MARK_LEVER: &str = "MERCS_WORLD_ASSETS_MARK";
/// Whether [`MARK_LEVER`] is set.
#[must_use]
pub fn marked() -> bool {
    std::env::var(MARK_LEVER).is_ok_and(|v| v.trim() == "1")
}

/// A package's marking colour: one of twelve saturated ones, by its name's
/// bytes, none of them the desert's.
#[must_use]
pub fn mark_colour(name: &str) -> [u8; 3] {
    const COLOURS: [[u8; 3]; 12] = [
        [255, 0, 255],
        [0, 255, 255],
        [0, 255, 0],
        [0, 64, 255],
        [255, 0, 0],
        [255, 255, 0],
        [128, 0, 255],
        [0, 160, 80],
        [255, 255, 255],
        [255, 0, 128],
        [0, 128, 255],
        [128, 255, 0],
    ];
    let hash = name.bytes().fold(0x811C_9DC5_u32, |h, b| {
        (h ^ u32::from(b)).wrapping_mul(0x0100_0193)
    });
    COLOURS[hash as usize % COLOURS.len()]
}

/// Which world assets are drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Choice {
    /// The archive's, everywhere: nothing here runs.
    Original,
    /// The packages found, and the archive's where none is.
    Remade,
}

/// The lever's word: `remade` the packages, `original` (or `classic`, or
/// `archive`) the archive's; anything else nothing.
#[must_use]
pub fn lever_choice(value: &str) -> Option<Choice> {
    let value = value.trim();
    if value.eq_ignore_ascii_case("remade") {
        Some(Choice::Remade)
    } else if ["original", "classic", "archive"]
        .iter()
        .any(|word| value.eq_ignore_ascii_case(word))
    {
        Some(Choice::Original)
    } else {
        None
    }
}

/// **The scenes whose world is the remade one by default**: `sig2scn1`'s
/// canyon, the nineteen whose ground the remade packages replace, and the
/// four out maps with their terrain made anew. They are the scenes the
/// owner's flights have drawn remade since stage 13 (the flight launcher's
/// own list), so the default is the world he has flown and approved, scene
/// by scene; a scene joins when he has flown it. The out maps joined on
/// his answer to checklist 27 (question 4, "Yes": flown in checklists 25
/// to 27). dom1scn1, rog1scn1, med1scn1 and myb1scn1, which share their
/// mountains, joined on his answers to checklists 28 ("After the tunnel.")
/// and 29 (the feet "Good", row 6 "Yes", the road's gaps "Seems fine", the
/// tunnel "We'll build it"): flown in checklists 27 to 29, the tunnel built
/// since. sig1scn1 joined on his word of 2026-11-23, its nine mesas made anew
/// and shown him in the game from fixed cameras, before he had flown them:
/// "sig1 should draw the remade world by default for tonight's build." (It
/// shares ten structures with sig2scn1, whose remade packages it then draws
/// too.) rec2scn1 and wou1scn1 joined on his answer to checklist 30 (question
/// 13: "Yes, rec2 and wou1's can be defaults in build 31"), flown by the
/// lever, their thirteen mountains made anew; dou1scn1, which shares them,
/// joined with them once its correction was made ("dou1 needs correction
/// still ... to use the updated 'ground on mountains' technique": its floor
/// image carries no alpha and the cover took it for no floor at all,
/// `debris::mean_colour_drawn`). **rog1scn1 left the list** on the
/// same checklist (question 5): "rog1 has these large geometric tree-like
/// structures near Nav Beta, we will need to remake those assets before we
/// ship that as the new default"; **and came back** when they were (checklist
/// 31: "We'll remake those spires and then rog1scn1 is ready to be included
/// as default"; of the two shapes shown him, "the s5 spires"): its three
/// spires rock pinnacles, their ledges benches of the rock
/// (`tools/remake/world_detail/rog1-anew.json`). iva2scn1 and iva4scn1
/// joined on his answer to checklist 33 (question 2, the ice made anew as
/// the default, about 3.2 ms over the original stood by the pillars on the
/// GTX 960 with the look's noises baked: "(a) make it the default"): their
/// fields of ice pillars and their table made anew
/// (`tools/remake/world_detail/iva2-anew.json`). mcc1scn1, mcc2scn1,
/// mcc3scn1, mcc5scn1 and mcc6scn1 joined on his answer to checklist 34
/// (question 2, the mcc dunes and flat tops as defaults: "Yes."), flown by
/// the lever: the rock dunes made anew by the dune kind
/// (`tools/remake/world_detail/mcc-anew.json`), mcc2scn1's rise and the
/// butte by `mcc-flat-anew.json`. dow2scn1 joined on his word of
/// 2026-11-28, its berm made anew by the mountain kind and shown him from
/// fixed cameras beside the original's ("Accept look, fix check": a default
/// once the ground under its wreck passed the sheet check), before he had
/// flown it (`tools/remake/world_detail/dow2-anew.json`). wol1scn1 to
/// wol5scn1 joined on his word of 2026-11-29 ("make wol1 to wol5
/// defaults"), their 24 low hills made anew to his picks from stills of two
/// takes beside build 35, before he had flown them: wol1, wol3 and wol5's
/// slabs rock tables with a made ramp each (a Mech now walks onto a top
/// that had no way up) and their knolls, wol2 and wol4's four hills and
/// their swells (`tools/remake/world_detail/wol-anew.json`). sig3scn1 and
/// sig4scn1 joined on his word of 2026-12-06 on sig2scn1's canyon made anew
/// ("your new canyon is excellent and it shall be the new default"), shown
/// him from fixed cameras on the three scenes, before he had flown them:
/// the three place the same nine sheets, so they draw the one set of
/// packages (`tools/remake/world_detail/sig2-anew.json`). His earlier answer
/// for the two was "once flown": they joined in the uplift's unattended
/// night on the strength of the later word, for him to reverse. **The list
/// alone does not bring the canyon**: a flight's roots must hold sig2-anew's
/// packages ahead of the October carve's, or the two scenes draw the carve.
/// sol5scn1 and sol6scn1 joined on his checklist of 2026-12-06, flown: their
/// four hills made anew as low rock hills ("Take H is perfect. We're using
/// this one"; `tools/remake/world_detail/sol-hill-anew.json`). They had no
/// remade ground before: without that take's packages in a flight's roots
/// they draw the archive's hills in the remade world. buz1scn1 joined on
/// his checklist of 2026-12-07, flown: its mesa made anew at the height the
/// mission draws it ("This is much better, we'll make it the new default";
/// `tools/remake/world_detail/buz1-anew.json`; the lowered mesa is his own
/// choice and stays, [`mercs_app::buz1_mesa`]). It had no remade ground
/// before: without that take's packages in a flight's roots it draws the
/// archive's mesa. On the same checklist he made defaults of gra1scn1's
/// plateau and cone as first built ("We'll go with this version"), and of
/// iva3scn1 and iva5scn1's two mesas with the sheet's cover on ("Make this
/// version (with sheet cover on) the new default"): both were on the list
/// already and draw the October carve unless the new packages lead a
/// flight's roots. spa1scn1, spa2scn1 and spa3scn1's four ice crags made
/// anew on the deck were asked as a default on checklist 4 once their
/// material was improved ("yes"; `tools/remake/world_detail/spa-crags-anew.json`,
/// the feet's normals eased and the crags' own steep band of 25 to 40
/// degrees, the orchestrator's pick over 30 to 55, 2026-12-08): the three
/// scenes are on the list already and draw the October carve's crags unless
/// the new packages (`world-remake-7\crags\lods-fx`) lead a flight's roots.
/// The LUT crater maps use the 3.4 m scar and the eight ring meshes.
/// MCC4 and MCC7 draw shared base structures. The unmodified pad and ramp
/// have no replacement package and stay on their authored geometry.
pub const REMADE_SCENES: [&str; 55] = [
    "sig2scn1", "lut1scn1", "lut2scn1", "lut3scn1", "lut4scn1", "lut5scn1", "lut6scn1", "tra1scn1",
    "tra2scn1", "tra3scn1", "tra4scn1", "gra1scn1", "gra2scn1", "gra4scn1", "iva1scn1", "iva3scn1",
    "iva5scn1", "sur1scn1", "mou1scn1", "rec1scn1", "spa1scn1", "spa2scn1", "spa3scn1", "out1scn1",
    "out2scn1", "out3scn1", "out4scn1", "dom1scn1", "med1scn1", "myb1scn1", "sig1scn1", "rec2scn1",
    "wou1scn1", "dou1scn1", "rog1scn1", "iva2scn1", "iva4scn1", "mcc1scn1", "mcc2scn1", "mcc3scn1",
    "mcc4scn1", "mcc5scn1", "mcc6scn1", "mcc7scn1", "dow2scn1", "wol1scn1", "wol2scn1", "wol3scn1",
    "wol4scn1", "wol5scn1", "sig3scn1", "sig4scn1", "sol5scn1", "sol6scn1", "buz1scn1",
];

/// **A generated world draws the remade world by default** (the owner,
/// checklist 10, E6, 2026-12-11: "On by default in Enhanced. Left out in
/// Classic."): the random missions' scenes `ran0scn1` to `ran9scn1`, Instant
/// Action's and a career's random contracts', join [`REMADE_SCENES`]'s
/// default. Classic's look refuses the remade world further on, drawn and
/// collided ([`SheetDraw`]), so Classic leaves them out. A generated world
/// places the archive's pieces where no package is (17 of its 28 sheet keys
/// have one, none of its structures: lane wr12-ia1), which he has seen and
/// accepted for now. `MERCS_WORLD_ASSETS_GENERATED=original` (or `classic`,
/// or `archive`) leaves them out, as flown before.
pub const GENERATED_LEVER: &str = "MERCS_WORLD_ASSETS_GENERATED";

/// Whether `scene` is a generated world's: `ran` + a digit + `scn1`
/// (`progression::random_scene`).
#[must_use]
pub fn generated_scene(scene: &str) -> bool {
    let name = scene.trim().as_bytes();
    name.len() == 8
        && name[..3].eq_ignore_ascii_case(b"ran")
        && name[3].is_ascii_digit()
        && name[4..].eq_ignore_ascii_case(b"scn1")
}

/// Whether a generated world joins the default, for [`GENERATED_LEVER`]'s
/// value: unless it names the archive's.
#[must_use]
pub fn generated_default_for(value: Option<&str>) -> bool {
    !value.is_some_and(|value| lever_choice(value) == Some(Choice::Original))
}

/// Whether the flight being built draws the remade world where the lever
/// is unset ([`for_flight`]).
static FLIGHT_DEFAULT: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// The scene of the flight being built ([`for_flight`]), for the packages
/// that are some scenes' own ([`package_dirs`]); empty before any flight.
static FLIGHT_SCENE: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());

/// `remake.json`'s list of the scenes a package is for, where it is some
/// scenes' own variant of its sheet (the terrain synthesis's `--variant`).
/// A package without the field is every scene's.
pub const ONLY_SCENES_FIELD: &str = "only_scenes";

/// What [`ONLY_SCENES_FIELD`] of the package in `dir` says: the scenes,
/// lower case, or `None` for a package without the field (or with no
/// `remake.json` that reads), which is every scene's.
#[must_use]
pub fn only_scenes_of(dir: &Path) -> Option<Vec<String>> {
    let text = std::fs::read(dir.join("remake.json")).ok()?;
    let remake = serde_json::from_slice::<Value>(&text).ok()?;
    let scenes: Vec<String> = remake[ONLY_SCENES_FIELD]
        .as_array()?
        .iter()
        .filter_map(|v| v.as_str())
        .map(|name| name.trim().to_ascii_lowercase())
        .collect();
    Some(scenes)
}

/// **The packages a flight on `scene` reads, in the order it reads them**:
/// those that are this scene's own first, then every scene's, each kept in
/// the order found; another scene's own are left out. The readers take the
/// first package of a `POLY` and key, so a scene's variant stands in for
/// the shared one wherever both are found. Returns the folders and how
/// many were this scene's own and how many another's.
#[must_use]
pub fn for_scene(
    dirs: Vec<(PathBuf, Option<Vec<String>>)>,
    scene: &str,
) -> (Vec<PathBuf>, usize, usize) {
    let scene = scene.trim().to_ascii_lowercase();
    let (mut own, mut shared, mut others) = (Vec::new(), Vec::new(), 0usize);
    for (dir, scenes) in dirs {
        match scenes {
            None => shared.push(dir),
            Some(names) if !scene.is_empty() && names.contains(&scene) => own.push(dir),
            Some(_) => others += 1,
        }
    }
    let owned = own.len();
    own.extend(shared);
    (own, owned, others)
}

/// **What a flight draws where the lever is unset**: the remade world for
/// a game played (`played`: the run plays under settings, a file's or a
/// fresh install's) on one of [`REMADE_SCENES`] or a generated world
/// ([`GENERATED_LEVER`]), single player, with its
/// packages found; the archive's otherwise. A net game keeps the
/// archive's here: its ground is the server's, and what it draws is the
/// welcome's sheets alone ([`NET_SHEETS`], ADR 0251).
/// Classic's look refuses the remade world further on, whatever this says
/// ([`SheetDraw`]).
#[must_use]
pub fn default_of(scene: &str, played: bool, net_game: bool, packages: bool) -> Choice {
    let listed = REMADE_SCENES
        .iter()
        .any(|name| name.eq_ignore_ascii_case(scene.trim()))
        || (generated_scene(scene)
            && generated_default_for(std::env::var(GENERATED_LEVER).ok().as_deref()));
    if played && !net_game && packages && listed {
        Choice::Remade
    } else {
        Choice::Original
    }
}

// Drawing and collision use the same generated floor class. Keep these
// local roots out of network installs even after leaving Instant Action.
crate::flight_switch::flight_switch! {
    static PLANET_CLASS: Option<mercs_terrain::classes::GroundClass> = None;
}

fn planet_root(base: &Path, class: Option<mercs_terrain::classes::GroundClass>) -> Option<PathBuf> {
    if base.as_os_str().is_empty() {
        return None;
    }
    Some(base.join(class?.name()).join("packages"))
}

fn planet_packages() -> Option<PathBuf> {
    let class = PLANET_CLASS.get()?;
    let bundle = crate::bundled::IA_SHEETS;
    let review = std::env::var_os(bundle.lever).filter(|v| !v.is_empty());
    if review
        .as_ref()
        .is_some_and(|v| v.to_string_lossy().eq_ignore_ascii_case("off"))
    {
        return None;
    }
    // Only reviewed classes may become defaults, even if a development
    // install contains an entire preview tree.
    if review.is_none() && !matches!(class.name(), "snow" | "dirt") {
        return None;
    }
    let (root, _) = bundle.root_with(review);
    planet_root(&root, Some(class)).filter(|p| p.is_dir())
}

/// Whether the packages' folder is there to look in: where the lever
/// says, beside the exe, or in the build's tree.
fn packages_found() -> bool {
    match std::env::var(DIR_LEVER) {
        Ok(value) if !value.trim().is_empty() => true,
        _ => {
            let (folder, from) = crate::bundled::WORLD_PACKAGES.root_with(None);
            from != crate::bundled::RootFrom::Nowhere && folder.is_dir()
        }
    }
}

/// **A net game's remade sheets** (ADR 0251), by `POLY` and geometry key:
/// what the welcome named and the prediction installed. While set, the
/// flight draws the remade world for these sheets alone and nothing for an
/// empty set, whatever [`LEVER`] or [`SHEETS_LEVER`] say. Set by the net
/// game before its copy is built ([`net_sheets`]); cleared by the next
/// flight that is not a net game ([`for_flight`]).
static NET_SHEETS: std::sync::Mutex<Option<std::collections::BTreeSet<(String, String)>>> =
    std::sync::Mutex::new(None);

/// Set the net game's sheets ([`NET_SHEETS`]) for the copy about to be
/// built.
pub fn net_sheets(sheets: std::collections::BTreeSet<(String, String)>) {
    *NET_SHEETS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(sheets);
}

/// What a net game's sheets choose ([`NET_SHEETS`]): `None` outside one.
fn net_choice() -> Option<Choice> {
    NET_SHEETS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .as_ref()
        .map(|sheets| {
            if sheets.is_empty() {
                Choice::Original
            } else {
                Choice::Remade
            }
        })
}

/// **Set the default for the flight being built** ([`default_of`]), before
/// anything of it reads [`chosen`], and say so where it is the remade
/// world's. A flight that is not a net game clears a net game's sheets.
pub fn for_flight(scene: &str, net_game: bool, floor: Option<mercs_terrain::classes::GroundClass>) {
    PLANET_CLASS.set(
        if net_game
            || (crate::hardware::image_look::classic_images()
                && crate::sheet_collision::pinned().is_none_or(|s| s.is_empty()))
        {
            None
        } else {
            floor
        },
    );
    if let Some(dir) = planet_packages() {
        println!(
            "world assets: Instant Action floor packages {}",
            dir.display()
        );
    }
    if !net_game {
        *NET_SHEETS
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = None;
    }
    let played = crate::graphics_settings::played().is_some();
    let listed = default_of(scene, played, net_game, true) == Choice::Remade;
    let remade = listed && (packages_found() || planet_packages().is_some());
    FLIGHT_DEFAULT.store(remade, std::sync::atomic::Ordering::Relaxed);
    if let Ok(mut held) = FLIGHT_SCENE.lock() {
        scene.trim().clone_into(&mut held);
    }
    // The mountains' look reads the scene for its desert default; it is
    // told here because the shell's examples build it without this module.
    crate::hardware::mountain_look::set_flight_scene(scene);
    if remade && std::env::var(LEVER).is_err() {
        println!(
            "world assets: {scene} draws the remade world by default (a game played, one of the {} scenes it is flown on; {LEVER}=original for the archive's)",
            REMADE_SCENES.len()
        );
    }
}

/// **What the flight draws**: in a net game, what its sheets say
/// ([`NET_SHEETS`]); else what `MERCS_WORLD_ASSETS` asks for where it is
/// set and reads, else the flight's default ([`for_flight`]), which is the
/// original's until a flight says otherwise.
#[must_use]
pub fn chosen() -> Choice {
    if let Some(choice) = net_choice() {
        return choice;
    }
    std::env::var(LEVER)
        .ok()
        .and_then(|value| lever_choice(&value))
        .unwrap_or_else(|| {
            if FLIGHT_DEFAULT.load(std::sync::atomic::Ordering::Relaxed) {
                Choice::Remade
            } else {
                Choice::Original
            }
        })
}

/// When a remade terrain sheet is drawn (ADR 0049, open question 1, the
/// owner's answer 7 to wave 2).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sheets {
    /// Whenever a package is found: only the drawing changes with the rule
    /// off. A review lever.
    Always,
    /// Exactly when the flight collides with it, which is only under the
    /// ground relief rule: the default.
    UnderRelief,
    /// Never: structures alone.
    Never,
}

/// **Which remade terrain sheets a flight draws**: the sheets' policy, the
/// flight's ground relief rule, whether its look is Classic's, and the
/// sheets it collides with
/// ([`crate::sheet_collision::FlightSheets::colliding`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SheetDraw {
    pub policy: Sheets,
    pub relief: bool,
    /// **Classic refuses remade sheets** (W10, the owner's Q28 of stage 4):
    /// a Classic flight draws only a sheet it collides with, which only a
    /// replay of a recording that names it does
    /// ([`crate::sheet_collision::refused_under_classic`]), whatever the
    /// policy; **and every remade structure** (W11, his Q19 of stage 5,
    /// [`SheetDraw::refuses_structure`]).
    pub classic: bool,
    /// By `POLY` and geometry key.
    pub colliding: std::collections::BTreeSet<(String, String)>,
    /// **A net game's** (ADR 0251): the sheets it collides with alone,
    /// which are the welcome's, and no remade structure.
    pub net: bool,
}

impl SheetDraw {
    /// A flight's: [`sheets`]'s policy; a net game's, the sheets it
    /// collides with ([`NET_SHEETS`]).
    #[must_use]
    pub fn of_flight(
        relief: bool,
        classic: bool,
        colliding: std::collections::BTreeSet<(String, String)>,
    ) -> Self {
        let net = net_choice().is_some();
        Self {
            policy: if net { Sheets::UnderRelief } else { sheets() },
            relief,
            classic,
            colliding,
            net,
        }
    }

    /// Every sheet found, whatever collides: the drawing's review.
    #[cfg(test)]
    #[must_use]
    pub fn every() -> Self {
        Self {
            policy: Sheets::Always,
            relief: false,
            classic: false,
            colliding: std::collections::BTreeSet::new(),
            net: false,
        }
    }

    /// Why this remade sheet is not drawn, or `None` when it is.
    #[must_use]
    pub fn refuses(&self, poly: &str, key: &str) -> Option<&'static str> {
        let collides = || self.colliding.contains(&(poly.to_owned(), key.to_owned()));
        if self.policy != Sheets::Never && self.classic && !collides() {
            return crate::sheet_collision::refused_under_classic(true);
        }
        match self.policy {
            Sheets::Always => None,
            Sheets::Never => Some("never"),
            Sheets::UnderRelief if self.colliding.contains(&(poly.to_owned(), key.to_owned())) => {
                None
            }
            Sheets::UnderRelief if self.relief => {
                Some("relief, and the flight does not collide with this sheet")
            }
            Sheets::UnderRelief => Some("relief, and the ground relief rule is off"),
        }
    }

    /// Why a remade structure is not drawn, or `None` when it is. **Classic
    /// refuses every one** (W11, the owner's Q19 of stage 5, "Yes."): a
    /// flight whose look is Classic's draws the original world entirely,
    /// even with the world assets forced on. A structure is drawn only, its
    /// box the original's, so a recording names none and replays the same.
    #[must_use]
    pub fn refuses_structure(&self) -> Option<&'static str> {
        if self.classic {
            return Some("Classic refuses remade structures: the look draws the original world");
        }
        self.net
            .then_some("a net game draws the remade sheets it collides with alone (ADR 0251)")
    }
}

/// The sheets lever's word.
#[must_use]
pub fn lever_sheets(value: &str) -> Option<Sheets> {
    let value = value.trim();
    if value.eq_ignore_ascii_case("always") {
        Some(Sheets::Always)
    } else if value.eq_ignore_ascii_case("relief") {
        Some(Sheets::UnderRelief)
    } else if value.eq_ignore_ascii_case("never") {
        Some(Sheets::Never)
    } else {
        None
    }
}

/// What `MERCS_WORLD_ASSETS_SHEETS` asks for; `relief`, the owner's answer
/// 7, when it is unset.
#[must_use]
pub fn sheets() -> Sheets {
    std::env::var(SHEETS_LEVER)
        .ok()
        .and_then(|value| lever_sheets(&value))
        .unwrap_or(Sheets::UnderRelief)
}

/// Where packages are looked for: `MERCS_WORLD_ASSETS_DIR`'s folders; else
/// `world-packages` beside the exe, one root or a folder of `NN-<name>`
/// roots in their names' order (`crate::bundled::package_roots`, B15);
/// else the repository's `imports/remake/world/packages`, read the same
/// way: one root as the PC keeps it, or the share's several roots copied in
/// as `1-...`, `2-...`, which is how the Mac keeps them (2026-11-30).
#[must_use]
pub fn roots() -> Vec<PathBuf> {
    match std::env::var(DIR_LEVER) {
        Ok(value) if !value.trim().is_empty() => value
            .split(';')
            .map(str::trim)
            .filter(|part| !part.is_empty())
            .map(PathBuf::from)
            .collect(),
        _ => match crate::bundled::WORLD_PACKAGES.root_with(None) {
            (folder, crate::bundled::RootFrom::BesideExe | crate::bundled::RootFrom::BuildTree) => {
                crate::bundled::package_roots(&folder)
            }
            (folder, _) => vec![folder],
        },
    }
}

/// How a material binds.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MaterialName {
    /// An image, by its pixel key's 64 hex digits.
    Keyed(String),
    /// No image: a flat face of this surface word.
    Flat(u16),
}

/// One triangle list of a remade block, on one material.
#[derive(Clone, Debug, PartialEq)]
pub struct Primitive {
    pub material: MaterialName,
    /// The surface words the material stands for (the original's).
    pub words: Vec<u16>,
    /// Positions in the block's own archive units, the export's basis.
    pub positions: Vec<[f32; 3]>,
    /// Authored GLB normals, or a geometry-only smooth fallback when absent.
    pub normals: Vec<[f32; 3]>,
    /// Each vertex's texel pair as the game normalises it; zeros for flat.
    pub uvs: Vec<[f32; 2]>,
    /// Triangles, three indices each, with no area-less one.
    pub triangles: Vec<[u32; 3]>,
    /// **A sheet's wall, by its lower corners** ([`wall_tops`]): for each
    /// vertex the vertex it is drawn at where the wall is buried
    /// ([`Substitute::buried`]), itself for every vertex that is not a
    /// wall's lower corner. Empty where the primitive has no wall.
    pub wall_tops: Vec<u32>,
    /// **Its material's albedo tint** ([`TINT_FIELD`], [`tint_of`]): `None`
    /// for a material without one, which draws as every material before it.
    pub tint: Option<[f32; 3]>,
}

/// **The lower corners of a sheet's walls, each with the corner over it.**
/// A sheet made anew closes its foot with a wall straight down from its
/// outline (`tools/remake/terrain_synth/build.py`, the skirt: for the
/// scenes whose floor lies lower than the one it was made on). A wall is a
/// triangle with no area in plan; its lower corners are the vertices no
/// triangle with area in plan uses that stand exactly under another corner
/// of their own triangle. The corner over one need not be a vertex of the
/// surface: the export gives a wall its own vertices wherever its material
/// or its normals differ from the foot's, and there the wall's corners are
/// in no triangle of the surface at all. Returned as a map
/// over every vertex (a lower corner to the corner over it, any other
/// vertex to itself), empty where there is no such corner.
#[must_use]
pub fn wall_tops(positions: &[[f32; 3]], triangles: &[[u32; 3]]) -> Vec<u32> {
    let plan = |t: &[u32; 3]| {
        let [a, b, c] = t.map(|i| positions[i as usize].map(f64::from));
        ((b[0] - a[0]) * (c[2] - a[2]) - (b[2] - a[2]) * (c[0] - a[0])).abs() > 1e-3
    };
    let mut surface = vec![false; positions.len()];
    for t in triangles.iter().filter(|t| plan(t)) {
        for &i in t {
            surface[i as usize] = true;
        }
    }
    #[allow(clippy::cast_possible_truncation)]
    let mut tops: Vec<u32> = (0..positions.len() as u32).collect();
    let mut any = false;
    for t in triangles.iter().filter(|t| !plan(t)) {
        for &low in t {
            if surface[low as usize] {
                continue;
            }
            let at = positions[low as usize];
            for &top in t {
                let over = positions[top as usize];
                if over[0] == at[0] && over[2] == at[2] && over[1] > at[1] {
                    tops[low as usize] = top;
                    any = true;
                }
            }
        }
    }
    if any { tops } else { Vec::new() }
}

/// A package: its `POLY`, its key, whether it is a terrain sheet, and its
/// remade blocks by their index in the resource.
#[derive(Clone, Debug)]
pub struct Package {
    pub dir: PathBuf,
    pub poly: String,
    pub key: String,
    pub sheet: bool,
    /// **Its own steep band**, in degrees (ADR 0211; `remake.json`'s
    /// [`SLOPE_BAND_FIELD`]): a terrain sheet's paired material takes it in
    /// place of the table's row (`slope_materials::SHEET_BANDS`). `None`
    /// for a package without the field, which draws as before.
    pub slope_band: Option<[f64; 2]>,
    /// **Its seat**, archive units in its own frame (`remake.json`'s
    /// `sheet_package::SEAT_FIELD` under `stats`, written by the terrain synthesis): the
    /// height its outline lies at, the floor of the scene it was made in.
    /// `None` for a package without the field (every sheet not made anew),
    /// which is placed as the original is. What a flight seats by is
    /// [`crate::sheet_collision::seat_for`]'s, not this alone.
    pub seat: Option<i32>,
    /// **A mountain** ([`mountain_of`]: the terrain synthesis's recipe was
    /// one), which draws the mountains' look whatever image the scene binds
    /// it to. The owner's checklist 28: on med1scn1 and myb1scn1 eight of
    /// the out maps' mountains are bound to the floor's own image, and wore
    /// the ground's cover and none of the look beside sixteen that wore it:
    /// "Give them all Row 6."
    pub mountain: bool,
    /// **Bare of props** ([`bare_of`]: `remake.json`'s [`DRESSING_FIELD`]
    /// says `bare`): the world dressing stands nothing on this sheet. The
    /// mcc canyon walls' tablelands, which no one on the floor sees (the
    /// owner, checklist 34's walls: "No props on top").
    pub bare: bool,
    /// **Its road's material** ([`road_key_of`]: `remake.json`'s
    /// [`ROAD_FIELD`] names the image of a second primitive drawn as its own
    /// surface, the iva mesas' asphalt): the pixel key of the primitives
    /// that `MERCS_SHEET_COVER=roads` leaves out of the ground's cover (ADR
    /// 0252). `None` for a package without the field.
    pub road_key: Option<String>,
    /// **Its road's UV is the edge's chart** ([`road_edge_of`]: the
    /// [`ROAD_FIELD`]'s `uv` is [`ROAD_UV_EDGE`]): the road primitive's
    /// `TEXCOORD_0` is `(s / 16, d / 16)`, `s` metres along the road's centre
    /// line and `d` metres to its nearest edge (ADR 0252's amendment of
    /// world-remake-8, lane roadsnow: the snow at its edges reads `d`).
    /// False for a package without the field, whose road's UV is the old
    /// 16 m planar chart.
    pub road_edge: bool,
    pub blocks: BTreeMap<usize, Vec<Primitive>>,
    pub lods: Option<sheet_lod::Levels>,
}

/// `remake.json`'s field for [`Package::bare`].
pub const DRESSING_FIELD: &str = "dressing";

/// Whether a package's `remake.json` says the world dressing stands nothing
/// on it ([`DRESSING_FIELD`] is `"bare"`).
#[must_use]
pub fn bare_of(remake: &Value) -> bool {
    remake[DRESSING_FIELD].as_str() == Some("bare")
}

/// `remake.json`'s field for [`Package::road_key`]: `{"image": <name>, ...}`,
/// written by the terrain synthesis's road (`terrain_synth/package.py`).
pub const ROAD_FIELD: &str = "road";

/// [`ROAD_FIELD`]'s `uv` of a road laid on the edge's chart
/// ([`Package::road_edge`]).
pub const ROAD_UV_EDGE: &str = "along-edge-16m";

/// Whether [`ROAD_FIELD`] says its road's UV is the edge's chart.
#[must_use]
pub fn road_edge_of(remake: &Value) -> bool {
    remake[ROAD_FIELD]["uv"].as_str() == Some(ROAD_UV_EDGE)
}

/// The pixel key of the material [`ROAD_FIELD`] names: the `materials`
/// entry whose `image` is the road's, `None` where either is absent or the
/// name is the material of more than one key.
#[must_use]
pub fn road_key_of(remake: &Value) -> Option<String> {
    let image = remake[ROAD_FIELD]["image"].as_str()?;
    let keys: Vec<String> = remake["materials"]
        .as_object()?
        .values()
        .filter(|m| m["image"].as_str() == Some(image))
        .filter_map(|m| m["pixel_key"].as_str())
        .map(str::to_ascii_lowercase)
        .collect();
    match &keys[..] {
        [key] => Some(key.clone()),
        _ => None,
    }
}

/// Whether a package's `remake.json` says the terrain synthesis made it as
/// a mountain (`recipe.kind`; the other kind made anew is a crater, and a
/// package not made anew names no recipe).
#[must_use]
pub fn mountain_of(remake: &Value) -> bool {
    remake["recipe"]["kind"].as_str() == Some("mountain")
}

// A remade package's root format, its seat's field and what the field says
// are the session's reader's (`mercs_session::sheet_package`, ADR 0251).
use mercs_session::sheet_package::seat_of;

/// `remake.json`'s field for [`Package::slope_band`]: `[from, to]` in
/// degrees, `0 <= from < to <= 90`, as `MERCS_SHEET_STEEP` names a band.
pub const SLOPE_BAND_FIELD: &str = "slope_band_degrees";

/// What [`SLOPE_BAND_FIELD`] of a `remake.json` says: the band, `None`
/// where the field is absent, and an error where it is there and is not a
/// band.
pub fn slope_band_of(remake: &Value) -> Result<Option<[f64; 2]>, String> {
    let field = &remake[SLOPE_BAND_FIELD];
    if field.is_null() {
        return Ok(None);
    }
    let band = field
        .as_array()
        .and_then(|a| <[&Value; 2]>::try_from(a.iter().collect::<Vec<_>>()).ok())
        .and_then(|[from, to]| Some([from.as_f64()?, to.as_f64()?]))
        .filter(|[from, to]| 0.0 <= *from && from < to && *to <= 90.0);
    band.map(Some).ok_or_else(|| {
        format!("{SLOPE_BAND_FIELD} is not [from, to] in degrees with 0 <= from < to <= 90")
    })
}

/// **Read a package's `model.glb`** (and its `remake.json`'s role): the
/// root node named for the `POLY` with `extras.format`, `poly` and
/// `geometry_key`, scaled to metres over archive-unit mesh data; under it a
/// node per remade block with `extras.block_index` and a mesh of triangle
/// primitives, each on a material named by pixel key or `flat.<word>`.
///
/// **The geometry is the session's reader's**
/// ([`mercs_session::sheet_package::geometry_of`], ADR 0251), the one a
/// server collides with; this adds what is drawn by.
pub fn read_package(dir: &Path) -> Result<Package, String> {
    let bytes = std::fs::read(dir.join("model.glb"))
        .map_err(|e| format!("{}: {e}", dir.join("model.glb").display()))?;
    let (json, bin) = sheet_package::glb_chunks(&bytes)?;
    let sheet_package::Geometry {
        poly,
        key,
        blocks: geometry,
    } = sheet_package::geometry_of(&json, bin)?;
    let remake = sheet_package::remake_of(dir);
    let sheet = sheet_package::sheet_of(remake.as_ref());
    // ADR 0211: a sheet's own steep band; a field that is not a band is
    // said and left out, so the package draws as one without it.
    let slope_band = match remake.as_ref().filter(|_| sheet).map(slope_band_of) {
        Some(Ok(band)) => band,
        Some(Err(why)) => {
            println!("world assets: {poly}: {why}; the table's band stands");
            None
        }
        None => None,
    };
    let seat = remake.as_ref().filter(|_| sheet).and_then(seat_of);
    let mountain = remake.as_ref().filter(|_| sheet).is_some_and(mountain_of);
    let bare = remake.as_ref().filter(|_| sheet).is_some_and(bare_of);
    let road_key = remake.as_ref().filter(|_| sheet).and_then(road_key_of);
    let road_edge = remake.as_ref().filter(|_| sheet).is_some_and(road_edge_of);
    let mut blocks = BTreeMap::new();
    for (index, block) in geometry {
        let name = block.name.as_str();
        let mut primitives = Vec::new();
        for shape in block.primitives {
            let primitive = &json["meshes"][shape.mesh]["primitives"][shape.primitive];
            let material = &json["materials"][primitive["material"]
                .as_u64()
                .ok_or_else(|| format!("{poly}: a primitive of {name} has no material"))?
                as usize];
            let material_name = material["name"].as_str().unwrap_or("");
            let words: Vec<u16> = material["extras"]["surface_words"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|w| w.as_u64().and_then(|w| u16::try_from(w).ok()))
                .collect();
            let parsed = material_of(material_name)
                .ok_or_else(|| format!("{poly}: material {material_name:?} is not a key"))?;
            // A tint that is not one is said and left out: the material
            // draws as one without it.
            let tint = match tint_of(&material["extras"]) {
                Ok(tint) => tint,
                Err(why) => {
                    println!(
                        "world assets: {poly}: material {material_name:?}: {why}; drawn untinted"
                    );
                    None
                }
            };
            let tint = mercs_addons::active()
                .ok()
                .and_then(|a| a.tint("world.tint"))
                .map(|rgb| rgb.map(|channel| f32::from(channel) / 255.0))
                .or(tint);
            let attributes = &primitive["attributes"];
            // The positions and the triangles with area are the session's
            // reader's, the ones the simulation collides with.
            let sheet_package::GeometryPrimitive {
                positions,
                triangles,
                ..
            } = shape;
            let count = positions.len();
            let uvs = if attributes.get("TEXCOORD_0").is_some() {
                sheet_package::floats(&json, bin, &attributes["TEXCOORD_0"], 2)?
            } else {
                vec![0.0; count * 2]
            };
            if uvs.len() != count * 2 {
                return Err(format!("{poly}: {name}'s UVs do not match its vertices"));
            }
            let wall_tops = if sheet {
                wall_tops(&positions, &triangles)
            } else {
                Vec::new()
            };
            let normals = if !sheet {
                Vec::new()
            } else if attributes.get("NORMAL").is_some() {
                let values = sheet_package::floats(&json, bin, &attributes["NORMAL"], 3)?;
                if values.len() != count * 3
                    || values.iter().any(|v| !v.is_finite())
                    || values
                        .chunks_exact(3)
                        .any(|n| n.iter().map(|v| v * v).sum::<f32>() < 1e-12)
                {
                    return Err(format!("{poly}: {name}'s normals are malformed"));
                }
                values.chunks_exact(3).map(|c| [c[0], c[1], c[2]]).collect()
            } else {
                if sheet {
                    println!(
                        "sheet normals: {poly} block {index} has no GLB NORMAL; explicit geometric fallback"
                    );
                }
                sheet_normals::smooth(&positions, &triangles)
            };
            primitives.push(Primitive {
                material: parsed,
                normals,
                words,
                positions,
                uvs: uvs.chunks_exact(2).map(|c| [c[0], c[1]]).collect(),
                triangles,
                wall_tops,
                tint,
            });
        }
        blocks.insert(index, primitives);
    }
    Ok(Package {
        dir: dir.to_path_buf(),
        poly,
        key,
        sheet,
        slope_band,
        seat,
        mountain,
        bare,
        road_key,
        road_edge,
        blocks,
        lods: None,
    })
}

/// A material name's binding: 64 hex digits, or `flat.` and four.
#[must_use]
pub fn material_of(name: &str) -> Option<MaterialName> {
    if let Some(word) = name.strip_prefix("flat.") {
        return u16::from_str_radix(word.get(..4)?, 16)
            .ok()
            .map(MaterialName::Flat);
    }
    let digits = name.get(..64)?;
    digits
        .bytes()
        .all(|b| b.is_ascii_hexdigit())
        .then(|| MaterialName::Keyed(digits.to_ascii_lowercase()))
}

/// **A material's albedo tint** (world-remake-13, lane decksnow4; the
/// owner's checklist 10, E12: "dulling the snow on the deck a bit to match
/// the dulled snow look on the asphalt of the road"): the GLB material's
/// `extras` field, `[r, g, b]`, each in `[0, 1]`, by which the remade
/// texture's albedo is multiplied (linear light) where the material is
/// drawn. A package binds the mission's images by key and carries no colour,
/// so this is its one way to draw an image darker than the mission does.
pub const TINT_FIELD: &str = "albedo_tint";

/// `MERCS_WORLD_ASSETS_TINT=off` draws every tinted material untinted (the
/// control); anything else or none honours the tints.
pub const TINT_LEVER: &str = "MERCS_WORLD_ASSETS_TINT";

/// What a material's `extras` say of [`TINT_FIELD`]: `None` where it is
/// absent, an error where it is there and is not three numbers in `[0, 1]`.
pub fn tint_of(extras: &Value) -> Result<Option<[f32; 3]>, String> {
    let field = &extras[TINT_FIELD];
    if field.is_null() {
        return Ok(None);
    }
    #[allow(clippy::cast_possible_truncation)]
    let tint = field.as_array().filter(|a| a.len() == 3).and_then(|a| {
        let mut out = [0.0_f32; 3];
        for (slot, value) in out.iter_mut().zip(a) {
            *slot = value.as_f64().filter(|v| (0.0..=1.0).contains(v))? as f32;
        }
        Some(out)
    });
    tint.map(Some)
        .ok_or_else(|| format!("{TINT_FIELD} is not [r, g, b] with each in [0, 1]"))
}

/// **The texture key a tinted copy's material is found by**: the source
/// image's key and the tint, hashed, so each tint of an image is a material
/// of its own and none is a committed recipe's or a marking's
/// ([`crate::resident_world::markings::own_key`]).
#[must_use]
pub fn tinted_key(key: mercs_texgen::TextureKey, tint: [f32; 3]) -> mercs_texgen::TextureKey {
    let bits: Vec<u8> = tint
        .iter()
        .flat_map(|t| t.to_bits().to_le_bytes())
        .collect();
    mercs_texgen::TextureKey(mercs_texgen::key::sha256(&[
        b"OpenMercs tinted copy 1\0",
        &key.0,
        &bits,
    ]))
}

/// **Give each tinted material its own copy of its image** (the tints'
/// half of the drawing): every primitive with a tint ([`Primitive::tint`])
/// whose binding names an image draws a copy of it, appended to the world's
/// images and named in [`MissionWorld::image_aliases`] and
/// [`MissionWorld::image_tints`], whose remade texture is the source's
/// recipe with its albedo multiplied by the tint, and no slope pair (W13's
/// markings' rule: `resident_world::textures`). Only where the remade
/// textures are drawn (a look other than Classic's) and [`TINT_LEVER`] is
/// not `off`; elsewhere, and with no tint in any package, nothing changes.
/// The copy carries the source's texels, so wherever the remade textures
/// are not drawn it draws as the source.
#[must_use]
pub fn with_tints(
    remade: Option<Arc<Matched>>,
    world: &mut MissionWorld,
    classic: bool,
) -> Option<Arc<Matched>> {
    let mut remade = remade?;
    let tinted = |s: &Substitute| {
        s.package
            .blocks
            .get(&s.block)
            .is_some_and(|p| p.iter().any(|p| p.tint.is_some()))
    };
    if !remade.substitutes.iter().any(tinted) {
        return Some(remade);
    }
    let off = std::env::var(TINT_LEVER).is_ok_and(|w| w.trim().eq_ignore_ascii_case("off"));
    if classic || off || !crate::resident_world::textures::chosen() {
        println!(
            "world assets: tints: not drawn ({}); the tinted materials draw as their images",
            if off {
                format!("{TINT_LEVER}=off")
            } else if classic {
                "Classic's look".to_owned()
            } else {
                "the remade textures are not drawn".to_owned()
            }
        );
        return Some(remade);
    }
    let Some(matched) = Arc::get_mut(&mut remade) else {
        println!("world assets: tints: not drawn (the matched assets are shared)");
        return Some(remade);
    };
    let (copies, faces) = tint_copies(matched, world);
    println!(
        "world assets: tints: {faces} faces of tinted materials draw {copies} copies of their images, each remade with its albedo tinted ({TINT_LEVER}=off draws them untinted): {}",
        world
            .image_tints
            .iter()
            .map(|(copy, tint)| format!("image {copy} x {tint:?}"))
            .collect::<Vec<_>>()
            .join(", ")
    );
    Some(remade)
}

/// [`with_tints`]'s work: each tinted primitive's binding moved to a copy of
/// its image, one copy an image and tint; the copies made and the faces
/// moved.
pub fn tint_copies(matched: &mut Matched, world: &mut MissionWorld) -> (usize, usize) {
    let mut copies: BTreeMap<(usize, [u32; 3]), usize> = BTreeMap::new();
    let mut faces = 0;
    for s in &mut matched.substitutes {
        let Some(primitives) = s.package.blocks.get(&s.block) else {
            continue;
        };
        for (primitive, binding) in primitives.iter().zip(s.bindings.iter_mut()) {
            let (Some(tint), Some(source)) = (primitive.tint, binding.image) else {
                continue;
            };
            let Some(image) = world.images.get(source).cloned() else {
                continue;
            };
            let copy = *copies
                .entry((source, tint.map(f32::to_bits)))
                .or_insert_with(|| {
                    world.images.push(image);
                    let copy = world.images.len() - 1;
                    world.image_aliases.push((copy, source));
                    world.image_tints.push((copy, tint));
                    copy
                });
            binding.image = Some(copy);
            faces += primitive.triangles.len();
        }
    }
    (copies.len(), faces)
}

// The glb reader, whether a triangle has area and where packages are found
// are the session's (ADR 0251), so a server reads a package's triangles as
// the client does.
use mercs_session::sheet_package::{self, found_dirs};

/// Every package under the roots that the flight being built reads: a
/// folder holding `model.glb`, or one level down from it; the flight's
/// scene's own packages first, another scene's own left out
/// ([`for_scene`], [`ONLY_SCENES_FIELD`]).
#[must_use]
pub fn package_dirs(roots: &[PathBuf]) -> Vec<PathBuf> {
    let scene = FLIGHT_SCENE.lock().map(|s| s.clone()).unwrap_or_default();
    let mut found = Vec::new();
    if let Some(dir) = planet_packages() {
        found.extend(found_dirs(&[dir]));
    }
    found.extend(found_dirs(roots));
    let total = found.len();
    let (dirs, own, others) = for_scene(
        found
            .into_iter()
            .map(|dir| {
                let scenes = only_scenes_of(&dir);
                (dir, scenes)
            })
            .collect(),
        &scene,
    );
    if own + others > 0 {
        println!(
            "world assets: of {total} packages found, {own} are {}'s own and are read first, {others} are other scenes' own and are left",
            if scene.is_empty() { "no scene" } else { &scene }
        );
    }
    dirs
}

/// How one remade primitive is drawn in this mission.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Binding {
    pub image: Option<usize>,
    pub albedo: [u8; 3],
    pub channel: u16,
}

/// **One drawn block of one placement, remade**: the run of the world's
/// faces it stands in for, the package's block, the placement's world
/// matrix and build scale, and how each primitive binds.
#[derive(Clone, Debug)]
pub struct Substitute {
    /// The placement, as `MissionWorld::placement_faces` names it.
    pub placement: (String, i16),
    pub original: Range<usize>,
    pub package: Arc<Package>,
    pub block: usize,
    pub world: Matrix4,
    pub scale: [f32; 3],
    pub bindings: Vec<Binding>,
    /// **Its walls lie wholly under the floor** ([`buried`]): the sheet is
    /// seated, so the wall that closes its foot on a lower floor hangs
    /// from the floor's plane down. Drawn, the wall's top edge shared the
    /// plane with the ground and took a row of pixels from it, in the
    /// ground's shadow: the faint black line round a mountain's foot (the
    /// owner's checklist 28). A buried wall is drawn collapsed onto its top
    /// edge ([`Self::drawn_at`]), which draws nothing; the triangle lists,
    /// the far levels and the collision are as they were.
    pub buried: bool,
}

/// How far over the floor's plane a seated outline may be placed and its
/// wall still count as under the floor, archive units (half a centimetre:
/// the placing rounds).
pub const BURIED_REACH: f32 = 0.5;

/// **Whether a placement's walls are wholly under the floor**: it has a
/// seat (`seat`, [`crate::sheet_collision::seat_for`]'s: none under
/// `MERCS_SHEET_SEAT=off`, the control, and for every sheet not made anew)
/// and the seat's plane, placed by `world`, is nowhere over the floor's by
/// more than [`BURIED_REACH`].
#[must_use]
pub fn buried(world: &Matrix4, scale: [f32; 3], seat: Option<i32>) -> bool {
    let Some(seat) = seat else {
        return false;
    };
    #[allow(clippy::cast_precision_loss)]
    let height = seat as f32;
    [[0.0, 0.0], [10_000.0, 0.0], [0.0, 10_000.0]]
        .iter()
        .all(|[x, z]| {
            place(world, scale, [*x, height, *z]).y
                <= mercs_sim::support::GROUND_PLANE + BURIED_REACH
        })
}

/// **A package's highest point in its own frame**, archive units: the
/// frame it was made in, for `mercs_app::buz1_mesa::lowered_frame`.
#[must_use]
pub fn highest_of(package: &Package) -> f32 {
    package
        .blocks
        .values()
        .flatten()
        .flat_map(|primitive| &primitive.positions)
        .map(|position| position[1])
        .fold(f32::NEG_INFINITY, f32::max)
}

/// A remade vertex placed as `mercs_assets::scene::assemble` places the
/// original's: the build scale, then the world matrix in `f64`, rounded.
#[must_use]
pub fn place(world: &Matrix4, scale: [f32; 3], at: [f32; 3]) -> Vec3 {
    let scaled = scene::scaled_vertex(MeshVertex::at(at[0], at[1], at[2]), scale, DEFAULT_BIAS);
    let [x, y, z] = world.transform_point([
        f64::from(scaled.x),
        f64::from(scaled.y),
        f64::from(scaled.z),
    ]);
    Vec3::new(x as f32, y as f32, z as f32)
}

impl Substitute {
    /// **Where a primitive's vertex is drawn**, in the block's own units:
    /// its own position, or, where the walls are buried
    /// ([`Self::buried`]), a wall's lower corner at the corner over it, so
    /// the wall's triangles have no area and draw nothing.
    #[must_use]
    pub fn drawn_at(&self, primitive: &Primitive, index: u32) -> [f32; 3] {
        let at = if self.buried {
            primitive
                .wall_tops
                .get(index as usize)
                .copied()
                .unwrap_or(index)
        } else {
            index
        };
        primitive.positions[at as usize]
    }

    /// How many faces it draws: one a triangle.
    #[must_use]
    pub fn count(&self) -> usize {
        self.package
            .blocks
            .get(&self.block)
            .map_or(0, |primitives| {
                primitives.iter().map(|p| p.triangles.len()).sum()
            })
    }

    /// Conservative presentation box of the actual remade source vertices,
    /// placed by the same arithmetic as drawing. Every visual LoD endpoint
    /// is one of these vertices, and a morph stays within their convex box.
    /// Compute once at load; the archive box may not enclose carved overhangs.
    #[must_use]
    pub fn bounds(&self) -> [[f32; 3]; 2] {
        let mut bounds = [[f32::INFINITY; 3], [f32::NEG_INFINITY; 3]];
        for primitive in self.package.blocks.get(&self.block).into_iter().flatten() {
            for &position in &primitive.positions {
                let p = place(&self.world, self.scale, position);
                for (axis, v) in [p.x, p.y, p.z].into_iter().enumerate() {
                    bounds[0][axis] = bounds[0][axis].min(v);
                    bounds[1][axis] = bounds[1][axis].max(v);
                }
            }
        }
        bounds
    }

    /// **Its triangles' corners where the world places them**, and nothing
    /// else (L13, the reach census): [`Self::faces`]'s positions without the
    /// faces.
    #[must_use]
    pub fn triangles(&self) -> Vec<[Vec3; 3]> {
        let mut out = Vec::with_capacity(self.count());
        for primitive in self.package.blocks.get(&self.block).into_iter().flatten() {
            let placed: Vec<Vec3> = primitive
                .positions
                .iter()
                .map(|p| place(&self.world, self.scale, *p))
                .collect();
            out.extend(
                primitive
                    .triangles
                    .iter()
                    .map(|t| t.map(|index| placed[index as usize])),
            );
        }
        out
    }

    /// Its faces in the world, one a triangle, in the package's order: the
    /// texel pair already the game's normalised one.
    #[must_use]
    pub fn faces(&self) -> Vec<Face> {
        let mut out = Vec::with_capacity(self.count());
        let Some(primitives) = self.package.blocks.get(&self.block) else {
            return out;
        };
        for (primitive, binding) in primitives.iter().zip(&self.bindings) {
            #[allow(clippy::cast_possible_truncation)]
            let placed: Vec<Vec3> = (0..primitive.positions.len() as u32)
                .map(|i| place(&self.world, self.scale, self.drawn_at(primitive, i)))
                .collect();
            for triangle in &primitive.triangles {
                let mut face = Face {
                    positions: [Vec3::new(0.0, 0.0, 0.0); MAX_FACE_CORNERS],
                    texels: [[0.0; 2]; MAX_FACE_CORNERS],
                    corners: 3,
                    albedo: binding.albedo,
                    image: binding.image,
                    channel: binding.channel,
                    texels_normalised: true,
                    ground_light: false,
                    depth_offset_steps: 0.0,
                    damage_level: 0,
                    outline: None,
                    normal_corners: [0, 1, 2],
                    palette_word: None,
                };
                for (corner, &index) in triangle.iter().enumerate() {
                    face.positions[corner] = placed[index as usize];
                    face.texels[corner] = primitive.uvs[index as usize];
                }
                out.push(face);
            }
        }
        out
    }
}

/// What the mission draws remade, and what it found on the way.
#[derive(Debug, Default)]
pub struct Matched {
    /// In the world's face order, none overlapping.
    pub substitutes: Vec<Substitute>,
    pub report: Vec<String>,
}

impl Matched {
    /// The faces the substitutes draw.
    #[must_use]
    pub fn faces(&self) -> usize {
        self.substitutes.iter().map(Substitute::count).sum()
    }
}

/// The drawn blocks of `mesh` as the world assembles them, by index:
/// every part, and the nearest alternative.
#[must_use]
pub fn drawn_blocks(mesh: &Mesh) -> Vec<usize> {
    let chosen = mesh.chain_entry_for(0.0);
    mesh.blocks
        .iter()
        .enumerate()
        .filter(|(index, block)| block.chain_threshold.is_none() || Some(*index) == chosen)
        .map(|(index, _)| index)
        .collect()
}

/// **The world's faces each drawn block of `mesh` became**, placed by
/// `world` and `scale` and starting at `first`: per drawn block, its index
/// and its run, a face kept as `mercs_app::world::assemble` keeps it (all its
/// corners name a vertex of the placed instance, and at least three). Every
/// kept face's corners must equal `faces`' to the bit and the runs must end
/// at `end`, or the answer is why not.
pub fn block_runs(
    mesh: &Mesh,
    world: &Matrix4,
    scale: [f32; 3],
    faces: &[Face],
    run: Range<usize>,
) -> Result<Vec<(usize, Range<usize>)>, String> {
    let drawn = drawn_blocks(mesh);
    let total: usize = drawn.iter().map(|&b| mesh.blocks[b].vertices.len()).sum();
    let mut at = run.start;
    let mut base = 0usize;
    let mut out = Vec::with_capacity(drawn.len());
    for &index in &drawn {
        let block = &mesh.blocks[index];
        let start = at;
        for face in &block.faces {
            let corners = face.corners.min(MAX_FACE_CORNERS);
            let live = &face.live_indices()[..corners];
            if corners < 3 || live.iter().any(|&i| i as usize + base >= total) {
                continue;
            }
            let Some(drawn_face) = faces.get(at).filter(|_| at < run.end) else {
                return Err(format!("block {index} runs past the placement's faces"));
            };
            for (corner, &i) in live.iter().enumerate() {
                // An index past its own block names the next block's vertex,
                // as the placed instance's flat vertex list does.
                let vertex = vertex_at(mesh, &drawn, i as usize + base);
                let placed = place(world, scale, [vertex.x, vertex.y, vertex.z]);
                let held = drawn_face.positions[corner];
                if [placed.x, placed.y, placed.z].map(f32::to_bits)
                    != [held.x, held.y, held.z].map(f32::to_bits)
                    || drawn_face.corners != corners
                {
                    return Err(format!(
                        "block {index}'s face at {at} is not where the world drew it"
                    ));
                }
            }
            at += 1;
        }
        base += block.vertices.len();
        out.push((index, start..at));
    }
    if at != run.end {
        return Err(format!(
            "the drawn blocks make {} faces, the world drew {}",
            at - run.start,
            run.len()
        ));
    }
    Ok(out)
}

/// The vertex at `flat` in the drawn blocks' vertices laid end to end.
fn vertex_at(mesh: &Mesh, drawn: &[usize], mut flat: usize) -> MeshVertex {
    for &index in drawn {
        let vertices = &mesh.blocks[index].vertices;
        if flat < vertices.len() {
            return vertices[flat];
        }
        flat -= vertices.len();
    }
    MeshVertex::at(f32::NAN, f32::NAN, f32::NAN)
}

/// Only identities from successful full package reads during this flight's
/// collision pass. Directory names and remake metadata alone cannot establish
/// a geometry key. Retain no meshes, and discard this index after pairing.
#[derive(Default)]
pub struct ValidatedSheets(HashMap<PathBuf, (String, String)>);

impl ValidatedSheets {
    pub fn record(&mut self, package: &Package) {
        if package.sheet {
            self.0.insert(
                package.dir.clone(),
                (package.poly.clone(), package.key.clone()),
            );
        }
    }
}

fn sheet_refusal(sheets: &SheetDraw, poly: &str, key: &str) -> Option<String> {
    sheets
        .refuses(poly, key)
        .map(|why| format!("{poly}: a terrain sheet, left the original's ({SHEETS_LEVER}={why})"))
}

/// **Find what this mission draws remade**, when the lever asks for it:
/// the packages under [`roots`], each paired with the archive's `POLY` by
/// name and key, at every placement the world drew, block by block.
/// `sheets`: which terrain sheets the flight draws. `None` with the lever
/// off; prints what it found and what it refused.
#[must_use]
pub fn prepare(
    archive: &[u8],
    closure: &[(String, Vec<u8>)],
    world: &MissionWorld,
    sheets: &SheetDraw,
    validated: ValidatedSheets,
) -> Option<Arc<Matched>> {
    if chosen() != Choice::Remade {
        return None;
    }
    let roots = roots();
    for root in &roots {
        println!("world assets: requested package root {}", root.display());
    }
    let dirs = package_dirs(&roots);
    println!(
        "world assets: discovered {} package directories",
        dirs.len()
    );
    if dirs.is_empty() {
        eprintln!(
            "world assets: WARNING: remade assets requested but no packages found; set {DIR_LEVER} to an absolute package root"
        );
    }
    let matched = pair_validated(archive, closure, world, sheets, &dirs, &validated);
    if matched.substitutes.is_empty() {
        eprintln!(
            "world assets: WARNING: no remade blocks matched this mission; archive geometry remains visible"
        );
    }
    for line in &matched.report {
        println!("world assets: {line}");
    }
    println!(
        "world assets: {} drawn blocks remade, {} faces in place of {} ({LEVER}=original draws the archive's)",
        matched.substitutes.len(),
        matched.faces(),
        matched
            .substitutes
            .iter()
            .map(|s| s.original.len())
            .sum::<usize>()
    );
    if !crate::resident_world::requested() {
        println!(
            "world assets: only the GPU world draws remade assets; the CPU stage draws the archive's ({}=gpu draws them)",
            crate::resident_world::LEVER
        );
    }
    Some(Arc::new(matched))
}

/// Pair directly when a test has no preceding collision scan.
#[cfg(test)]
#[must_use]
pub fn pair(
    archive: &[u8],
    closure: &[(String, Vec<u8>)],
    world: &MissionWorld,
    sheets: &SheetDraw,
    dirs: &[PathBuf],
) -> Matched {
    pair_validated(
        archive,
        closure,
        world,
        sheets,
        dirs,
        &ValidatedSheets::default(),
    )
}

fn pair_validated(
    archive: &[u8],
    closure: &[(String, Vec<u8>)],
    world: &MissionWorld,
    sheets: &SheetDraw,
    dirs: &[PathBuf],
    validated: &ValidatedSheets,
) -> Matched {
    let mut matched = Matched::default();
    // How far each placement seated on the floor was moved, for the log.
    let mut seats: Vec<f32> = Vec::new();
    // The packages, one per name and key: two made against two archives'
    // geometry may stand side by side, and only one matches this one's.
    let mut packages: BTreeMap<(String, String), Arc<Package>> = BTreeMap::new();
    for dir in dirs {
        // Keep the visual pass's discovery order, including scene-specific
        // packages and duplicates. Only a known policy rejection can skip
        // the second decode. Accepted, unknown or invalid files still take
        // the full reader below, including its diagnostics and LoD checks.
        if let Some((poly, key)) = validated.0.get(dir)
            && let Some(line) = sheet_refusal(sheets, poly, key)
        {
            matched.report.push(line);
            continue;
        }
        match read_package(dir) {
            Ok(mut package) => {
                if package.sheet
                    && let Some(line) = sheet_refusal(sheets, &package.poly, &package.key)
                {
                    matched.report.push(line);
                    continue;
                }
                if !package.sheet
                    && let Some(why) = sheets.refuses_structure()
                {
                    matched.report.push(format!(
                        "{}: a structure, left the original's ({why})",
                        package.poly
                    ));
                    continue;
                }
                let key = (package.poly.clone(), package.key.clone());
                if packages.contains_key(&key) {
                    matched.report.push(format!(
                        "{}: a second package of the same key in {}, not read",
                        package.poly,
                        dir.display()
                    ));
                    continue;
                }
                matched
                    .report
                    .push(format!("loaded {} from {}", package.poly, dir.display()));
                if package.sheet
                    && sheet_lod::enabled()
                    && package.dir.join("sheet-lod.bin").is_file()
                {
                    match sheet_lod::read(&package) {
                        Ok(levels) => {
                            // L12: whether each cell takes its own level.
                            let own = levels.values().flatten().flatten().all(|l| l.own_cells);
                            matched.report.push(format!(
                                "{}: visual sheet LoDs loaded ({}); collision retains model.glb",
                                package.poly,
                                if own {
                                    "the cells' borders pinned: each cell at its own distance's level"
                                } else {
                                    "built before L12: every cell at the sheet's level"
                                }
                            ));
                            package.lods = Some(levels);
                        }
                        Err(why) => matched.report.push(format!(
                            "{}: visual sheet LoDs refused ({why}); full resolution drawn",
                            package.poly
                        )),
                    }
                }
                packages.insert(key, Arc::new(package));
            }
            Err(why) => matched
                .report
                .push(format!("{}: refused ({why})", dir.display())),
        }
    }
    if packages.is_empty() {
        matched.report.push(format!(
            "no package read under {} ({DIR_LEVER} names the folders)",
            dirs.first()
                .map_or_else(|| "nothing".to_owned(), |d| d.display().to_string())
        ));
        return matched;
    }
    // The archive's `POLY` of each name, keyed again as the world decodes it.
    let Ok(group) = prj_directory::parse_group(archive, "POLY") else {
        matched
            .report
            .push("the archive has no POLY group".to_owned());
        return matched;
    };
    let entries: HashMap<u16, &prj_directory::PrjResourceEntry> =
        group.resources.iter().map(|e| (e.id, e)).collect();
    let mut geometry: HashMap<i16, (Arc<Package>, Mesh)> = HashMap::new();
    for ((name, _), package) in &packages {
        let ids: Vec<u16> = group
            .symbols
            .iter()
            .filter(|s| s.name.eq_ignore_ascii_case(name))
            .map(|s| s.resource_id)
            .collect();
        let mut found = false;
        for id in ids {
            let Some(mesh) = entries
                .get(&id)
                .and_then(|entry| prj_directory::resource_content(archive, entry).ok())
                .and_then(|content| poly::parse(content).ok())
                .map(|resource| mesh::build(&resource, SCENE_BASIS))
            else {
                continue;
            };
            if mercs_assets::geometry_key::geometry_key(&mesh) == package.key {
                if let Ok(id) = i16::try_from(id) {
                    geometry.insert(id, (package.clone(), mesh));
                    found = true;
                }
            }
        }
        if !found {
            matched.report.push(format!(
                "{name}: no POLY of that name and key {}… in this archive, the original's drawn ({})",
                &package.key[..16],
                package.dir.display()
            ));
        }
    }
    // The images by key, and the words' bindings in this mission.
    let keys: HashMap<String, usize> = image_keys(world)
        .into_iter()
        .enumerate()
        .filter_map(|(index, key)| key.map(|key| (key.hex(), index)))
        .collect();
    let mut placements = 0usize;
    let mut unplaced: BTreeMap<String, usize> = BTreeMap::new();
    let mut by_word_bound = 0usize;
    let poly_names: HashMap<u16, &str> = group
        .symbols
        .iter()
        .map(|s| (s.resource_id, s.name.as_str()))
        .collect();
    for resource in scene::resolve_closure(closure) {
        let Some(resolved) = resource.resolution.as_ref() else {
            continue;
        };
        // **Where the world built a settled placement** (W10, W11, W13):
        // lowered as the world lowered it, so a package of one is proved
        // there. A resource may have an entry in more than one table
        // (gra1are1's churches and its boat), so the table taken is the
        // widest whose placements moved are the ones the world moved.
        let moved_here: Vec<i16> = world
            .settled
            .iter()
            .filter(|s| s.resource.eq_ignore_ascii_case(&resource.name))
            .map(|s| s.key)
            .collect();
        let settled = (!moved_here.is_empty())
            .then(|| {
                use mercs_app::world_repairs::Footings;
                [Footings::Doubtful, Footings::Census, Footings::Sig2]
                    .into_iter()
                    .filter_map(|footings| {
                        mercs_app::world_repairs::settled(
                            resolved,
                            &resource.name,
                            footings,
                            |id| poly_names.get(&u16::try_from(id).ok()?).copied(),
                        )
                    })
                    .find(|(_, moved)| {
                        moved.len() == moved_here.len()
                            && moved.iter().all(|m| moved_here.contains(&m.key))
                    })
            })
            .flatten()
            .map(|(patched, _)| patched);
        let authored = resolved;
        let resolved = settled.as_ref().unwrap_or(resolved);
        // **And `buz1scn1`'s top where the world lowered it** (W12), its
        // runway where W14's mends put it.
        let lowered = world
            .buz1_mesa
            .lowered
            .then(|| {
                mercs_app::buz1_mesa::lowered(
                    authored,
                    resolved,
                    &resource.name,
                    if world.buz1_mesa.mended {
                        mercs_app::buz1_mesa::Mesa::Mended
                    } else {
                        mercs_app::buz1_mesa::Mesa::Lowered
                    },
                    |id| poly_names.get(&u16::try_from(id).ok()?).copied(),
                )
            })
            .flatten()
            .map(|(patched, _)| patched);
        let resolved = lowered.as_ref().unwrap_or(resolved);
        // **And a floating sheet where the world set it down** (`RULE` 108,
        // `mercs_app::sheet_floats`), so the original is proved there and a
        // remake is placed there.
        let set_down = mercs_app::sheet_floats::replayed(resolved, &resource.name, &world.set_down);
        let resolved = set_down.as_ref().unwrap_or(resolved);
        let worlds = scene::world_matrices(resolved, SCENE_BASIS);
        for placement in &resolved.placements {
            let Some((package, mesh)) = geometry.get(&placement.record.geometry_id) else {
                continue;
            };
            let pair = (
                resource.name.to_ascii_uppercase(),
                placement.record.authored_instance_key,
            );
            let (Some(Some(matrix)), Some(run)) = (
                worlds.get(placement.index),
                world.placement_faces.get(&pair),
            ) else {
                *unplaced.entry(package.poly.clone()).or_default() += 1;
                continue;
            };
            let raw = placement.record.build_scale;
            let scale = raw.map(|s| s as f32);
            // **`buz1scn1`'s mesa** (`mercs_app::buz1_mesa::lowered_frame`):
            // a sheet made in the frame the world reshaped it to stands in
            // the placement's whole run without the archive's proof, and only
            // there.
            let frame = mercs_app::buz1_mesa::lowered_frame(
                &world.buz1_mesa,
                &resource.name,
                pair.1,
                &package.poly,
                highest_of(package),
            );
            let runs = match frame {
                Some(true) => match drawn_blocks(mesh)[..] {
                    [block] => vec![(block, run.clone())],
                    _ => {
                        matched.report.push(format!(
                            "{} at {}#{}: the original's drawn (more than one drawn block in the lowered frame)",
                            package.poly, pair.0, pair.1
                        ));
                        continue;
                    }
                },
                Some(false) => {
                    matched.report.push(format!(
                        "{} at {}#{}: the original's drawn (made in buz1scn1's lowered frame, and the world drew the mesa otherwise)",
                        package.poly, pair.0, pair.1
                    ));
                    continue;
                }
                None => match block_runs(mesh, matrix, scale, &world.faces, run.clone()) {
                    Ok(runs) => runs,
                    Err(why) => {
                        matched.report.push(format!(
                            "{} at {}#{}: the original's drawn ({why})",
                            package.poly, pair.0, pair.1
                        ));
                        continue;
                    }
                },
            };
            placements += 1;
            // The original's run is proved against the archive's matrix
            // above; the remake is drawn by the seated one, the same the
            // flight collides by (`sheet_collision::seated`).
            let (matrix, seat_offset) = mercs_app::sheet_collision::seated(
                matrix,
                scale,
                crate::sheet_collision::seat_for(package),
            );
            let matrix = &matrix;
            if seat_offset != 0.0 {
                seats.push(seat_offset);
            }
            for (block, original) in runs {
                if original.is_empty() {
                    continue;
                }
                let Some(primitives) = package.blocks.get(&block) else {
                    matched.report.push(format!(
                        "{} at {}#{}: block {block} has no remake, the original's drawn",
                        package.poly, pair.0, pair.1
                    ));
                    continue;
                };
                // The original's faces of each word in this run, which say
                // what the word binds and its flat colour in this mission.
                let mut by_word: HashMap<u16, &Face> = HashMap::new();
                let mut kept = original.start;
                let drawn = drawn_blocks(mesh);
                let base: usize = drawn
                    .iter()
                    .take_while(|&&b| b != block)
                    .map(|&b| mesh.blocks[b].vertices.len())
                    .sum();
                let total: usize = drawn.iter().map(|&b| mesh.blocks[b].vertices.len()).sum();
                for face in &mesh.blocks[block].faces {
                    // A run proved to the bit holds every face below; the
                    // mesa's reshaped run may hold fewer.
                    if kept >= original.end {
                        break;
                    }
                    let corners = face.corners.min(MAX_FACE_CORNERS);
                    if corners < 3
                        || face.live_indices()[..corners]
                            .iter()
                            .any(|&i| i as usize + base >= total)
                    {
                        continue;
                    }
                    by_word
                        .entry(face.surface_word)
                        .or_insert(&world.faces[kept]);
                    kept += 1;
                }
                let bindings = primitives
                    .iter()
                    .map(|primitive| {
                        let original = primitive.words.iter().find_map(|w| by_word.get(w));
                        let channel = primitive
                            .words
                            .first()
                            .map_or(0, |&w| SurfaceWord::new(w).biased_channel());
                        match &primitive.material {
                            MaterialName::Keyed(key) => {
                                let image = keys.get(key).copied().or_else(|| {
                                    let bound = original.and_then(|f| f.image);
                                    by_word_bound += usize::from(bound.is_some());
                                    bound
                                });
                                Binding {
                                    image,
                                    albedo: original.map_or([128; 3], |f| f.albedo),
                                    channel,
                                }
                            }
                            MaterialName::Flat(word) => Binding {
                                image: None,
                                albedo: by_word.get(word).map_or([128; 3], |f| f.albedo),
                                channel,
                            },
                        }
                    })
                    .collect::<Vec<Binding>>();
                // `MERCS_WORLD_ASSETS_MARK=1`: every remade face flat in its
                // package's colour, to see what is drawn remade.
                let bindings = if marked() {
                    let colour = mark_colour(&package.poly);
                    bindings
                        .into_iter()
                        .map(|b| Binding {
                            image: None,
                            albedo: colour,
                            ..b
                        })
                        .collect()
                } else {
                    bindings
                };
                matched.substitutes.push(Substitute {
                    placement: pair.clone(),
                    original,
                    package: package.clone(),
                    block,
                    world: *matrix,
                    scale,
                    bindings,
                    buried: buried(matrix, scale, crate::sheet_collision::seat_for(package)),
                });
            }
        }
    }
    if !seats.is_empty() {
        let low = seats.iter().copied().fold(f32::INFINITY, f32::min) / 100.0;
        let high = seats.iter().copied().fold(f32::NEG_INFINITY, f32::max) / 100.0;
        matched.report.push(format!(
            "sheet seat: {} placements of remade sheets set on the floor, moved {low:+.2} to {high:+.2} m ({SEAT_LEVER}=off places them as the original is)",
            seats.len()
        ));
    }
    // The walls under the floor, for the log: how many blocks draw without
    // theirs, and how many hold a wall at all.
    let walled = |s: &&Substitute| {
        s.package
            .blocks
            .get(&s.block)
            .is_some_and(|p| p.iter().any(|p| !p.wall_tops.is_empty()))
    };
    let walls = matched.substitutes.iter().filter(walled).count();
    if walls > 0 {
        matched.report.push(format!(
            "sheet walls: {} of {walls} remade blocks with a wall under their outline have it under the floor and draw without it ({SEAT_LEVER}=off draws every wall)",
            matched
                .substitutes
                .iter()
                .filter(walled)
                .filter(|s| s.buried)
                .count()
        ));
    }
    matched.substitutes.sort_by_key(|s| s.original.start);
    matched
        .substitutes
        .dedup_by(|later, earlier| later.original.start < earlier.original.end);
    // Per package: its drawn blocks, faces, whether a sheet, and where.
    type Tally<'a> = (
        usize,
        usize,
        bool,
        std::collections::BTreeSet<&'a (String, i16)>,
    );
    let mut names: BTreeMap<&str, Tally<'_>> = BTreeMap::new();
    for s in &matched.substitutes {
        let entry = names
            .entry(s.package.poly.as_str())
            .or_insert_with(|| (0, 0, s.package.sheet, std::collections::BTreeSet::new()));
        entry.0 += 1;
        entry.1 += s.count();
        entry.3.insert(&s.placement);
    }
    let lines: Vec<String> = names
        .into_iter()
        .map(|(name, (blocks, faces, sheet, at))| {
            format!(
                "{name}: {blocks} drawn blocks, {faces} faces{}, at {}",
                if sheet { " (a terrain sheet)" } else { "" },
                at.iter()
                    .map(|(resource, key)| format!("{resource}#{key}"))
                    .collect::<Vec<_>>()
                    .join(" ")
            )
        })
        .collect();
    matched.report.extend(lines);
    for (name, count) in unplaced {
        matched.report.push(format!(
            "{name}: {count} placements the world does not draw (hidden at load or no run)"
        ));
    }
    if by_word_bound > 0 {
        matched.report.push(format!(
            "{by_word_bound} materials bound by their surface words: no image of the mission has their key"
        ));
    }
    matched.report.push(format!(
        "{} packages read, {placements} placements matched",
        packages.len()
    ));
    matched
}

#[cfg(test)]
mod tests {
    use super::*;
    use mercs_assets::mesh::{MAX_FACE_INDICES, MeshBlock, MeshFace};

    #[test]
    fn only_validated_policy_rejections_skip_the_second_read() {
        // Invalid paths prove whether the full reader was invoked, without
        // accessing an installation or relying on a filesystem fixture.
        let dirs = [
            PathBuf::from("own\0"),
            PathBuf::from("unreadable\0"),
            PathBuf::from("shared\0"),
        ];
        let identity = ("SHEET".to_owned(), "a".repeat(64));
        let mut validated = ValidatedSheets::default();
        for i in [0, 2] {
            validated.0.insert(dirs[i].clone(), identity.clone());
        }
        let mut draw = SheetDraw::every();
        let world = MissionWorld::default();
        let pair_here =
            |draw: &SheetDraw| pair_validated(&[], &[], &world, draw, &dirs, &validated).report;
        let baseline = pair(&[], &[], &world, &draw, &dirs).report;
        assert!(
            baseline
                .iter()
                .take(3)
                .all(|line| line.contains("refused ("))
        );
        assert_eq!(pair_here(&draw), baseline);
        draw.policy = Sheets::UnderRelief;
        draw.relief = true;
        let skipped = pair_here(&draw);
        assert!(skipped[0].contains("SHEET: a terrain sheet"));
        assert_eq!(skipped[0], skipped[2]);
        assert_eq!(skipped[1], baseline[1]);
        // A name match alone cannot authorize the geometry.
        draw.colliding.insert((identity.0.clone(), "b".repeat(64)));
        assert_eq!(pair_here(&draw), skipped);
        draw.colliding.insert(identity);
        assert_eq!(pair_here(&draw), baseline);
        draw.policy = Sheets::Never;
        assert!(pair_here(&draw)[0].contains("=never)"));
    }

    /// A scene's own package is read before the one every scene shares,
    /// and another scene's own is left out: med1scn1's range A with its
    /// bore, beside the range A the other three scenes fly.
    #[test]
    fn a_scenes_own_package_leads_and_anothers_is_left() {
        let base = Path::new("review");
        assert_eq!(planet_root(base, None), None);
        for (planet, expected) in [
            ("sig1plt1", "dirt"),
            ("bet1plt1", "grass"),
            ("iva1plt1", "snow"),
            ("gra1plt1", "rock"),
            ("mcc1plt1", "sand"),
        ] {
            let (_, floor) =
                mercs_terrain::classes::world_floor("ran0scn1", [planet]).expect("planet");
            assert_eq!(
                planet_root(base, Some(floor)),
                Some(base.join(expected).join("packages"))
            );
        }
        let dir = |name: &str| PathBuf::from(name);
        let found = || {
            vec![
                (dir("shared/tlamtnaa"), None),
                (dir("shared/tlamtnja"), None),
                (dir("med1/tlamtnaa"), Some(vec!["med1scn1".to_owned()])),
                (dir("med1/tlamtngc"), Some(vec!["med1scn1".to_owned()])),
            ]
        };
        let (dirs, own, others) = for_scene(found(), " MED1SCN1 ");
        assert_eq!((own, others), (2, 0));
        assert_eq!(
            dirs,
            [
                "med1/tlamtnaa",
                "med1/tlamtngc",
                "shared/tlamtnaa",
                "shared/tlamtnja"
            ]
            .map(dir)
        );
        let (dirs, own, others) = for_scene(found(), "myb1scn1");
        assert_eq!((own, others), (0, 2));
        assert_eq!(dirs, ["shared/tlamtnaa", "shared/tlamtnja"].map(dir));
        // With no flight built (a tool, a test) only the shared are read.
        let (dirs, own, others) = for_scene(found(), "");
        assert_eq!((dirs.len(), own, others), (2, 0, 2));
    }

    #[test]
    fn the_levers_read_their_words() {
        assert_eq!(lever_choice("remade"), Some(Choice::Remade));
        // **The default** (item 1): the remade world for a game played on
        // a scene it is flown on, single player, with its packages; the
        // archive's for any other scene, a net game, a run under no
        // settings, or no packages.
        assert_eq!(default_of("sig2scn1", true, false, true), Choice::Remade);
        assert_eq!(default_of(" LUT3SCN1 ", true, false, true), Choice::Remade);
        for scene in REMADE_SCENES {
            assert_eq!(
                default_of(scene, true, false, true),
                Choice::Remade,
                "{scene}"
            );
            assert_eq!(default_of(scene, false, false, true), Choice::Original);
            assert_eq!(default_of(scene, true, true, true), Choice::Original);
            assert_eq!(default_of(scene, true, false, false), Choice::Original);
        }
        for scene in [
            "bet1scn1", "gra3scn1", "lut3scn2", "sig2", "", "ran0scn2", "rand",
        ] {
            assert_eq!(
                default_of(scene, true, false, true),
                Choice::Original,
                "{scene}"
            );
        }
        // A generated world's scenes too (checklist 10, E6), unless the
        // lever names the archive's; Classic refuses them in `SheetDraw`.
        for scene in ["ran0scn1", " RAN3SCN1 ", "ran9scn1"] {
            assert!(generated_scene(scene), "{scene}");
            assert_eq!(
                default_of(scene, true, false, true),
                Choice::Remade,
                "{scene}"
            );
            assert_eq!(default_of(scene, true, true, true), Choice::Original);
        }
        assert!(generated_default_for(None) && generated_default_for(Some("remade")));
        for word in ["original", "classic", "archive"] {
            assert!(!generated_default_for(Some(word)), "{word}");
        }
        let mut sorted = REMADE_SCENES.to_vec();
        sorted.sort_unstable();
        sorted.dedup();
        assert_eq!(sorted.len(), REMADE_SCENES.len(), "no scene twice");
        // The four scenes that share the ranges made anew are among them:
        // rog1scn1 again, its tree-like structures remade (checklist 31).
        for scene in ["dom1scn1", "med1scn1", "myb1scn1", "rog1scn1"] {
            assert_eq!(default_of(scene, true, false, true), Choice::Remade);
        }
        // iva2scn1 and iva4scn1, their ice made anew, on his word of what it
        // costs the GTX 960 (checklist 33, question 2).
        for scene in ["iva2scn1", "iva4scn1"] {
            assert_eq!(default_of(scene, true, false, true), Choice::Remade);
        }
        // And sig1scn1, with its mesas made anew.
        assert_eq!(default_of("sig1scn1", true, false, true), Choice::Remade);
        // rec2scn1, wou1scn1 and dou1scn1, their thirteen mountains made anew.
        for scene in ["rec2scn1", "wou1scn1", "dou1scn1"] {
            assert_eq!(default_of(scene, true, false, true), Choice::Remade);
        }
        // The crater maps and the shared MCC structures are eligible too.
        for scene in [
            "lut1scn1", "lut2scn1", "lut3scn1", "lut4scn1", "lut5scn1", "lut6scn1", "mcc1scn1",
            "mcc2scn1", "mcc3scn1", "mcc4scn1", "mcc5scn1", "mcc6scn1", "mcc7scn1",
        ] {
            assert_eq!(default_of(scene, true, false, true), Choice::Remade);
        }
        // dow2scn1's berm made anew (his word of 2026-11-28)
        assert_eq!(default_of("dow2scn1", true, false, true), Choice::Remade);
        // wol1scn1 to wol5scn1's low hills made anew (his word of 2026-11-29)
        for scene in ["wol1scn1", "wol2scn1", "wol3scn1", "wol4scn1", "wol5scn1"] {
            assert_eq!(default_of(scene, true, false, true), Choice::Remade);
        }
        // sig3scn1 and sig4scn1, which place sig2scn1's nine sheets: its
        // canyon made anew the default on his word of 2026-12-06.
        for scene in ["sig3scn1", "sig4scn1"] {
            assert_eq!(default_of(scene, true, false, true), Choice::Remade);
        }
        // sol5scn1 and sol6scn1: their four hills made anew, take H, his
        // pick from the flown checklist of 2026-12-06.
        for scene in ["sol5scn1", "sol6scn1"] {
            assert_eq!(default_of(scene, true, false, true), Choice::Remade);
        }
        // buz1scn1's mesa made anew, his pick from the flown checklist of
        // 2026-12-07.
        assert_eq!(default_of("buz1scn1", true, false, true), Choice::Remade);
        assert_eq!(REMADE_SCENES.len(), 55);
        assert_eq!(lever_choice(" Original "), Some(Choice::Original));
        assert_eq!(lever_choice("archive"), Some(Choice::Original));
        assert_eq!(lever_choice("yes"), None);
        assert_eq!(lever_sheets("relief"), Some(Sheets::UnderRelief));
        assert_eq!(lever_sheets("NEVER"), Some(Sheets::Never));
        assert_eq!(lever_sheets("always"), Some(Sheets::Always));
        assert_eq!(lever_sheets(""), None);
    }

    /// Audit step: 2 tests folded into one; each block is one of them, named in its
    /// assertion messages.
    #[test]
    fn a_sheet_draws_by_the_collision_policy_and_classic_refuses_the_rest() {
        // a_sheet_draws_where_it_collides_under_the_default_policy
        // **A sheet draws exactly when the flight collides with it** under the
        // default policy (the owner's answer 7: only with ground relief on);
        // `always` draws every one, `never` none.
        {
            let colliding =
                std::collections::BTreeSet::from([("TL1SIGCA".to_owned(), "a".repeat(64))]);
            let draw = |policy, relief| SheetDraw {
                policy,
                relief,
                classic: false,
                colliding: colliding.clone(),
                net: false,
            };
            let key = "a".repeat(64);
            let other = "b".repeat(64);
            assert_eq!(
                draw(Sheets::UnderRelief, true).refuses("TL1SIGCA", &key),
                None,
                "a_sheet_draws_where_it_collides_under_the_default_policy"
            );
            assert!(
                draw(Sheets::UnderRelief, true)
                    .refuses("TL1SIGCA", &other)
                    .is_some(),
                "a_sheet_draws_where_it_collides_under_the_default_policy"
            );
            assert!(
                draw(Sheets::UnderRelief, true)
                    .refuses("TL1SIGCB", &key)
                    .is_some(),
                "a_sheet_draws_where_it_collides_under_the_default_policy"
            );
            let off = SheetDraw {
                colliding: std::collections::BTreeSet::new(),
                ..draw(Sheets::UnderRelief, false)
            };
            assert_eq!(
                off.refuses("TL1SIGCA", &key),
                Some("relief, and the ground relief rule is off"),
                "a_sheet_draws_where_it_collides_under_the_default_policy"
            );
            assert_eq!(
                draw(Sheets::Always, false).refuses("TL1SIGCB", &other),
                None,
                "a_sheet_draws_where_it_collides_under_the_default_policy"
            );
            assert_eq!(
                SheetDraw::every().refuses("TL1SIGCB", &other),
                None,
                "a_sheet_draws_where_it_collides_under_the_default_policy"
            );
            assert_eq!(
                draw(Sheets::Never, true).refuses("TL1SIGCA", &key),
                Some("never"),
                "a_sheet_draws_where_it_collides_under_the_default_policy"
            );
        }
        // classic_draws_no_remade_sheet_it_does_not_collide_with
        // **Classic refuses remade sheets** (W10, the owner's Q28 of stage 4):
        // under every policy but `never` (which says so itself), a Classic
        // flight draws only a sheet it collides with, which only a replay of a
        // recording naming it does; `always` included.
        {
            let key = "a".repeat(64);
            let colliding =
                std::collections::BTreeSet::from([("TL1SIGCA".to_owned(), key.clone())]);
            let classic = |policy, colliding| SheetDraw {
                policy,
                relief: true,
                classic: true,
                colliding,
                net: false,
            };
            let refused = crate::sheet_collision::refused_under_classic(true);
            assert!(
                refused.is_some(),
                "classic_draws_no_remade_sheet_it_does_not_collide_with"
            );
            assert_eq!(
                crate::sheet_collision::refused_under_classic(false),
                None,
                "classic_draws_no_remade_sheet_it_does_not_collide_with"
            );
            for policy in [Sheets::Always, Sheets::UnderRelief] {
                assert_eq!(
                    classic(policy, std::collections::BTreeSet::new()).refuses("TL1SIGCA", &key),
                    refused,
                    "classic_draws_no_remade_sheet_it_does_not_collide_with: {policy:?}"
                );
                // A recording's pinned sheet is collided with, so it is drawn.
                assert_eq!(
                    classic(policy, colliding.clone()).refuses("TL1SIGCA", &key),
                    None,
                    "classic_draws_no_remade_sheet_it_does_not_collide_with: {policy:?}: a replay draws what it collides with"
                );
            }
            assert_eq!(
                classic(Sheets::Never, colliding).refuses("TL1SIGCA", &key),
                Some("never"),
                "classic_draws_no_remade_sheet_it_does_not_collide_with"
            );
        }
    }

    /// **Classic refuses every remade structure** (W11, the owner's Q19 of
    /// stage 5), under every sheets policy, a replay's sheets or none; any
    /// other look draws them.
    #[test]
    fn classic_draws_no_remade_structure() {
        for policy in [Sheets::Always, Sheets::UnderRelief, Sheets::Never] {
            for classic in [false, true] {
                let draw = SheetDraw {
                    policy,
                    relief: true,
                    classic,
                    colliding: std::collections::BTreeSet::from([(
                        "TL1SIGCA".to_owned(),
                        "a".repeat(64),
                    )]),
                    net: false,
                };
                assert_eq!(
                    draw.refuses_structure().is_some(),
                    classic,
                    "{policy:?}, classic {classic}"
                );
            }
        }
    }

    #[test]
    fn a_material_is_a_pixel_key_or_a_flat_word() {
        let key = "bd2dd13745d8a5e1fce0869974a33ec056cbae98c5d8465d1af1984e55b94095";
        assert_eq!(material_of(key), Some(MaterialName::Keyed(key.to_owned())));
        // Blender may append a suffix.
        assert_eq!(
            material_of(&format!("{key}.001")),
            Some(MaterialName::Keyed(key.to_owned()))
        );
        assert_eq!(material_of("flat.47f0"), Some(MaterialName::Flat(0x47F0)));
        assert_eq!(material_of("sw5010.plain"), None);
        assert_eq!(material_of("flat.zz"), None);
    }

    /// **A material's albedo tint** (world-remake-13, lane decksnow4): read
    /// from its `extras` or refused; a tinted primitive draws a copy of its
    /// image, one copy an image and tint, keyed by neither the image's key
    /// nor a marking's; an untinted primitive and one with no image keep
    /// theirs; the copy's albedo is the recipe's times the tint in linear
    /// light, its alpha kept, and a tint of one changes no texel.
    #[test]
    fn a_tinted_material_draws_its_own_copy_of_its_image() {
        let of = |text: &str| tint_of(&serde_json::from_str::<Value>(text).unwrap());
        assert_eq!(of(r#"{"surface_words": [1]}"#), Ok(None));
        assert_eq!(
            of(r#"{"albedo_tint": [0.5, 0.25, 1]}"#),
            Ok(Some([0.5, 0.25, 1.0]))
        );
        for bad in [
            "[0.5, 0.5]",
            "[0.5, 0.5, 1.5]",
            r#"[0.5, "a", 0.5]"#,
            r#""grey""#,
        ] {
            assert!(
                of(&format!(r#"{{"albedo_tint": {bad}}}"#)).is_err(),
                "{bad}"
            );
        }
        let key = mercs_texgen::TextureKey([0x5a; 32]);
        let half = tinted_key(key, [0.5; 3]);
        assert_ne!(half, key);
        assert_ne!(half, crate::resident_world::markings::own_key(key));
        assert_ne!(half, tinted_key(key, [0.5, 0.5, 0.6]));
        assert_eq!(half, tinted_key(key, [0.5; 3]));
        let primitive = |tint| Primitive {
            normals: Vec::new(),
            material: MaterialName::Keyed("0".repeat(64)),
            words: vec![3],
            positions: vec![[0.0, 0.0, 0.0], [10.0, 0.0, 0.0], [0.0, 10.0, 0.0]],
            uvs: vec![[0.0, 0.0]; 3],
            triangles: vec![[0, 1, 2]],
            wall_tops: Vec::new(),
            tint,
        };
        let package = Package {
            lods: None,
            dir: PathBuf::new(),
            poly: "S_TEST".to_owned(),
            key: "0".repeat(64),
            sheet: false,
            slope_band: None,
            seat: None,
            mountain: false,
            bare: false,
            road_key: None,
            road_edge: false,
            blocks: BTreeMap::from([(
                0,
                vec![
                    primitive(None),
                    primitive(Some([0.5; 3])),
                    primitive(Some([0.5; 3])),
                ],
            )]),
        };
        let binding = |image| Binding {
            image,
            albedo: [1, 2, 3],
            channel: 0x105,
        };
        let substitute = |bindings| Substitute {
            placement: ("S_AREA".to_owned(), 3),
            original: 0..1,
            package: Arc::new(package.clone()),
            block: 0,
            world: Matrix4::IDENTITY,
            scale: [1.0; 3],
            bindings,
            buried: false,
        };
        let image = mercs_render::texture::Texture {
            width: 1,
            height: 1,
            mode_word: 0,
            texels: vec![[9, 9, 9, 255]],
        };
        let mut world = MissionWorld {
            images: vec![image.clone(), image.clone()],
            ..MissionWorld::default()
        };
        let mut matched = Matched {
            substitutes: vec![
                substitute(vec![binding(Some(1)), binding(Some(1)), binding(Some(1))]),
                substitute(vec![binding(Some(0)), binding(Some(1)), binding(None)]),
            ],
            ..Matched::default()
        };
        assert_eq!(tint_copies(&mut matched, &mut world), (1, 3));
        assert_eq!(world.images, [image.clone(), image.clone(), image]);
        assert_eq!(world.image_aliases, [(2, 1)]);
        assert_eq!(world.image_tints, [(2, [0.5; 3])]);
        let images = |s: &Substitute| s.bindings.iter().map(|b| b.image).collect::<Vec<_>>();
        assert_eq!(images(&matched.substitutes[0]), [Some(1), Some(2), Some(2)]);
        assert_eq!(images(&matched.substitutes[1]), [Some(0), Some(2), None]);
        let texels = vec![255, 188, 0, 7, 128, 64, 32, 255];
        assert_eq!(
            crate::resident_world::textures::tinted(texels.clone(), [1.0; 3]),
            texels
        );
        assert_eq!(
            crate::resident_world::textures::tinted(texels, [0.5, 0.25, 0.0]),
            [188, 99, 0, 7, 92, 30, 0, 255]
        );
    }

    /// **A package made anew names its seat**, in metres under `stats`, and
    /// the reader takes it in archive units; a package without the field
    /// (every sheet not made anew) has none, and neither has a field that
    /// is not a height. The lever's words that turn the seat off.
    #[test]
    fn a_package_names_its_seat_or_none() {
        let of = |text: &str| seat_of(&serde_json::from_str::<Value>(text).unwrap());
        assert_eq!(of(r#"{"role": "terrain-sheet"}"#), None);
        assert_eq!(of(r#"{"stats": {"floor_lowest_m": -0.28}}"#), None);
        assert_eq!(of(r#"{"stats": {"floor_reference_m": 0.0}}"#), Some(0));
        assert_eq!(of(r#"{"stats": {"floor_reference_m": -0.28}}"#), Some(-28));
        assert_eq!(of(r#"{"stats": {"floor_reference_m": 0.19}}"#), Some(19));
        assert_eq!(of(r#"{"stats": {"floor_reference_m": -0.33}}"#), Some(-33));
        assert_eq!(of(r#"{"stats": {"floor_reference_m": "0"}}"#), None);
        assert_eq!(of(r#"{"stats": {"floor_reference_m": 1e9}}"#), None);
        // A mountain is the synthesis's recipe of that kind, and nothing else.
        let kind = |text: &str| mountain_of(&serde_json::from_str::<Value>(text).unwrap());
        assert!(kind(r#"{"recipe": {"kind": "mountain"}}"#));
        assert!(!kind(r#"{"recipe": {"kind": "crater"}}"#));
        assert!(!kind(r#"{"recipe": "mountain"}"#));
        assert!(!kind(r#"{"role": "terrain-sheet"}"#));
        // Bare of props only by the word.
        let bare = |text: &str| bare_of(&serde_json::from_str::<Value>(text).unwrap());
        assert!(bare(r#"{"dressing": "bare"}"#));
        assert!(!bare(r#"{"dressing": "dressed"}"#));
        assert!(!bare(r#"{"dressing": true}"#));
        assert!(!bare(r#"{"role": "terrain-sheet"}"#));
        // ADR 0252: the road's material is the key whose image the road
        // names, once; none without the field or with two such keys.
        let road = |text: &str| road_key_of(&serde_json::from_str::<Value>(text).unwrap());
        let materials = r#""materials": {"a": {"pixel_key": "AA", "image": "IVA1GROU"}, "b": {"pixel_key": "BB", "image": "ASPHALTI"}}"#;
        assert_eq!(
            road(&format!(
                r#"{{"road": {{"image": "ASPHALTI"}}, {materials}}}"#
            )),
            Some("bb".to_owned())
        );
        assert_eq!(road(&format!("{{{materials}}}")), None);
        assert_eq!(
            road(&format!(r#"{{"road": {{"image": "SNOW"}}, {materials}}}"#)),
            None
        );
        assert_eq!(
            road(
                r#"{"road": {"image": "X"}, "materials": {"a": {"pixel_key": "AA", "image": "X"}, "b": {"pixel_key": "BB", "image": "X"}}}"#
            ),
            None
        );
        // The snow at a road's edge reads its UV only where the field says
        // the edge's chart; the old planar chart names none.
        let edge = |text: &str| road_edge_of(&serde_json::from_str::<Value>(text).unwrap());
        assert!(edge(
            r#"{"road": {"image": "ASPHALTI", "uv": "along-edge-16m"}}"#
        ));
        assert!(!edge(r#"{"road": {"image": "ASPHALTI"}}"#));
        assert!(!edge(
            r#"{"road": {"image": "ASPHALTI", "uv": "planar-16m"}}"#
        ));
        assert!(!edge(r#"{"uv": "along-edge-16m"}"#));
        assert!(!seat_off(None));
        assert!(!seat_off(Some("on")));
        assert!(!seat_off(Some("")));
        for word in ["off", " OFF ", "0", "authored", "original"] {
            assert!(seat_off(Some(word)), "{word}");
        }
    }

    /// ADR 0211: a package's own steep band is `[from, to]` in degrees, as
    /// the lever names one; a package without the field has none, and a
    /// field that is not a band is an error the reader says and leaves out.
    #[test]
    fn a_package_names_its_own_steep_band_or_none() {
        let of = |text: &str| slope_band_of(&serde_json::from_str::<Value>(text).unwrap());
        assert_eq!(of(r#"{"role": "terrain-sheet"}"#), Ok(None));
        assert_eq!(
            of(r#"{"slope_band_degrees": [18, 32]}"#),
            Ok(Some([18.0, 32.0]))
        );
        assert_eq!(
            of(r#"{"slope_band_degrees": [7.5, 90.0]}"#),
            Ok(Some([7.5, 90.0]))
        );
        for bad in [
            r#"{"slope_band_degrees": [32, 18]}"#,
            r#"{"slope_band_degrees": [18]}"#,
            r#"{"slope_band_degrees": [18, 32, 40]}"#,
            r#"{"slope_band_degrees": "18,32"}"#,
            r#"{"slope_band_degrees": [-1, 32]}"#,
            r#"{"slope_band_degrees": [18, 91]}"#,
        ] {
            assert!(of(bad).is_err(), "{bad}");
        }
    }

    fn face(indices: &[u32]) -> MeshFace {
        let mut slots = [0u32; MAX_FACE_INDICES];
        slots[..indices.len()].copy_from_slice(indices);
        MeshFace {
            indices: slots,
            corners: indices.len(),
            surface_word: 0x5010,
            class: SurfaceWord::new(0x5010).class(),
            biased_channel: SurfaceWord::new(0x5010).biased_channel(),
            normal_corners: [0, 1, 2],
        }
    }

    fn block(vertices: Vec<MeshVertex>, faces: &[&[u32]], chain: Option<f32>) -> MeshBlock {
        MeshBlock {
            name: "b".to_owned(),
            vertices,
            triangles: Vec::new(),
            faces: faces.iter().map(|f| face(f)).collect(),
            degenerate_faces: 0,
            truncated_faces: 0,
            chain_threshold: chain,
            linkage: None,
        }
    }

    /// A model with a near and a far alternative and a part; the near
    /// alternative has a face the world drops (two corners).
    fn model() -> Mesh {
        let square = |x: f32| {
            vec![
                MeshVertex::at(x, 0.0, 0.0),
                MeshVertex::at(x + 100.0, 0.0, 0.0),
                MeshVertex::at(x + 100.0, 50.0, 0.0),
                MeshVertex::at(x, 50.0, 0.0),
            ]
        };
        Mesh {
            blocks: vec![
                block(
                    square(0.0),
                    &[&[0, 1, 2, 3], &[0, 1], &[2, 3, 0]],
                    Some(1.0),
                ),
                block(square(9.0), &[&[0, 1, 2]], Some(13_000.0)),
                block(square(500.0), &[&[0, 1, 2], &[2, 3, 0]], None),
            ],
            basis: SCENE_BASIS,
        }
    }

    /// The faces the world would bake for `mesh` at `world` and `scale`.
    fn baked(mesh: &Mesh, world: &Matrix4, scale: [f32; 3]) -> Vec<Face> {
        let mut out = Vec::new();
        for index in drawn_blocks(mesh) {
            for f in &mesh.blocks[index].faces {
                if f.corners < 3 {
                    continue;
                }
                let mut face = Face::triangle([Vec3::new(0.0, 0.0, 0.0); 3], [0, 0, 0]);
                face.corners = f.corners;
                for (corner, &i) in f.live_indices().iter().enumerate() {
                    let v = mesh.blocks[index].vertices[i as usize];
                    face.positions[corner] = place(world, scale, [v.x, v.y, v.z]);
                }
                out.push(face);
            }
        }
        out
    }

    /// **A placement's drawn blocks are found again, to the bit**: the near
    /// alternative's two kept faces and the part's two, the far alternative
    /// and the two-cornered face left out; and a run whose corners are not
    /// where the matrix puts them, or whose length is not the blocks', is
    /// refused.
    #[test]
    fn the_drawn_blocks_are_found_in_the_world_and_proved() {
        let mesh = model();
        let mut world = Matrix4::IDENTITY;
        world.rows[0][3] = 300_000.25;
        world.rows[2][3] = -125_000.0;
        let scale = [2.0, 1.0, 3.0];
        let mut faces = vec![Face::triangle([Vec3::new(0.0, 0.0, 0.0); 3], [0, 0, 0]); 5];
        faces.extend(baked(&mesh, &world, scale));
        let run = 5..faces.len();
        let runs = block_runs(&mesh, &world, scale, &faces, run.clone()).expect("found");
        assert_eq!(runs, vec![(0, 5..7), (2, 7..9)]);
        // Another scale is not where the world drew it.
        assert!(block_runs(&mesh, &world, [1.0, 1.0, 3.0], &faces, run.clone()).is_err());
        // One ulp off on one corner is refused.
        let mut nudged = faces.clone();
        nudged[8].positions[1].y = f32::from_bits(nudged[8].positions[1].y.to_bits() + 1);
        assert!(block_runs(&mesh, &world, scale, &nudged, run.clone()).is_err());
        // A run one face longer is refused.
        faces.push(faces[5]);
        assert!(block_runs(&mesh, &world, scale, &faces, 5..faces.len()).is_err());
    }

    /// **A remade block is placed as the original's** and drawn one face a
    /// triangle, wearing its binding and its normalised texels.
    #[test]
    fn a_remade_block_is_placed_as_the_original() {
        let mut world = Matrix4::IDENTITY;
        world.rows[0][3] = 1_000.0;
        let package = Package {
            lods: None,
            dir: PathBuf::new(),
            poly: "S_TEST".to_owned(),
            key: "0".repeat(64),
            sheet: false,
            slope_band: None,
            seat: None,
            mountain: false,
            bare: false,
            road_key: None,
            road_edge: false,
            blocks: BTreeMap::from([(
                0,
                vec![Primitive {
                    normals: Vec::new(),
                    material: MaterialName::Flat(3),
                    words: vec![3],
                    positions: vec![[0.0, 0.0, 0.0], [10.0, 0.0, 0.0], [0.0, 10.0, 0.0]],
                    uvs: vec![[0.0, 0.0], [0.5, 0.0], [0.0, 0.25]],
                    triangles: vec![[0, 1, 2]],
                    wall_tops: Vec::new(),
                    tint: None,
                }],
            )]),
        };
        let substitute = Substitute {
            placement: ("S_AREA".to_owned(), 3),
            original: 0..1,
            package: Arc::new(package),
            block: 0,
            world,
            scale: [2.0, 1.0, 1.0],
            bindings: vec![Binding {
                image: Some(4),
                albedo: [1, 2, 3],
                channel: 0x105,
            }],
            buried: false,
        };
        let faces = substitute.faces();
        assert_eq!((faces.len(), substitute.count()), (1, 1));
        let face = faces[0];
        assert_eq!(face.positions[1], Vec3::new(1_020.0, 0.0, 0.0));
        assert_eq!(face.texels[2], [0.0, 0.25]);
        assert!(face.texels_normalised);
        assert_eq!(
            substitute.bounds(),
            [[1000.0, 0.0, 0.0], [1020.0, 10.0, 0.0]]
        );
        // A carved vertex can rise above the archive's old ten-unit box.
        // The distance box must follow the actual placed package, not that box.
        let mut raised = substitute.clone();
        Arc::make_mut(&mut raised.package)
            .blocks
            .get_mut(&0)
            .unwrap()[0]
            .positions[2][1] = 35.0;
        let bounds = raised.bounds();
        assert_eq!(bounds, [[1000.0, 0.0, 0.0], [1020.0, 35.0, 0.0]]);
        for face in raised.faces() {
            for p in face.live_positions() {
                for (axis, value) in [p.x, p.y, p.z].into_iter().enumerate() {
                    assert!((bounds[0][axis]..=bounds[1][axis]).contains(&value));
                }
            }
        }
        assert_eq!(
            (face.image, face.albedo, face.channel),
            (Some(4), [1, 2, 3], 0x105)
        );
    }

    /// An area-less triangle is dropped at load.
    #[test]
    fn an_area_less_triangle_has_no_area() {
        assert!(!sheet_package::has_area([
            [1.0, 2.0, 3.0],
            [1.0, 2.0, 3.0],
            [4.0, 5.0, 6.0]
        ]));
        assert!(!sheet_package::has_area([
            [0.0; 3],
            [1.0, 1.0, 1.0],
            [2.0, 2.0, 2.0]
        ]));
        assert!(sheet_package::has_area([
            [0.0; 3],
            [1.0, 0.0, 0.0],
            [0.0, 1.0, 0.0]
        ]));
    }

    /// A foot of two surface triangles on the floor's plane (the seat, 100
    /// in the block's units) and the wall under one edge of its outline,
    /// 28 units down: the skirt of a sheet made anew.
    fn walled() -> Substitute {
        let positions = vec![
            [0.0, 100.0, 0.0],
            [1_000.0, 100.0, 0.0],
            [0.0, 400.0, 1_000.0],
            [1_000.0, 400.0, 1_000.0],
            // the wall's lower corners, under vertices 0 and 1
            [0.0, 72.0, 0.0],
            [1_000.0, 72.0, 0.0],
        ];
        let triangles = vec![[0, 1, 2], [1, 3, 2], [0, 5, 1], [0, 4, 5]];
        let wall_tops = wall_tops(&positions, &triangles);
        let package = Package {
            lods: None,
            dir: PathBuf::new(),
            poly: "TLTEST".to_owned(),
            key: "0".repeat(64),
            sheet: true,
            slope_band: None,
            seat: Some(100),
            mountain: true,
            bare: false,
            road_key: None,
            road_edge: false,
            blocks: BTreeMap::from([(
                0,
                vec![Primitive {
                    normals: vec![[0.0, 1.0, 0.0]; 6],
                    material: MaterialName::Flat(3),
                    words: vec![3],
                    uvs: vec![[0.0, 0.0]; 6],
                    positions,
                    triangles,
                    wall_tops,
                    tint: None,
                }],
            )]),
        };
        // Placed so the seat lies on the floor's plane.
        let mut world = Matrix4::IDENTITY;
        world.rows[1][3] = -100.0;
        Substitute {
            placement: ("S_AREA".to_owned(), 0),
            original: 0..1,
            package: Arc::new(package),
            block: 0,
            world,
            scale: [1.0, 1.0, 1.0],
            bindings: vec![Binding {
                image: Some(4),
                albedo: [1, 2, 3],
                channel: 0x105,
            }],
            buried: false,
        }
    }

    /// The area of a drawn face, twice.
    fn doubled_area(face: &Face) -> f32 {
        let [a, b, c] = [face.positions[0], face.positions[1], face.positions[2]];
        let (e1, e2) = (
            [b.x - a.x, b.y - a.y, b.z - a.z],
            [c.x - a.x, c.y - a.y, c.z - a.z],
        );
        let n = [
            e1[1] * e2[2] - e1[2] * e2[1],
            e1[2] * e2[0] - e1[0] * e2[2],
            e1[0] * e2[1] - e1[1] * e2[0],
        ];
        n.iter().map(|v| v * v).sum::<f32>().sqrt()
    }

    /// **A wall's lower corners are found, each with the corner over it**,
    /// and no vertex of the surface is taken for one; a sheet without a wall
    /// has no map at all.
    #[test]
    fn a_walls_lower_corners_name_the_corners_over_them() {
        let walled = walled();
        let primitive = &walled.package.blocks[&0][0];
        assert_eq!(primitive.wall_tops, vec![0, 1, 2, 3, 0, 1]);
        assert!(wall_tops(&primitive.positions[..4], &primitive.triangles[..2]).is_empty());
        // A wall with vertices of its own (the export splits it from the
        // foot): the corners over the lower ones are in no surface triangle.
        let alone = [
            [0.0, 100.0, 0.0],
            [1_000.0, 100.0, 0.0],
            [0.0, 72.0, 0.0],
            [1_000.0, 72.0, 0.0],
        ];
        assert_eq!(wall_tops(&alone, &[[0, 3, 1], [0, 2, 3]]), vec![0, 1, 0, 1]);
    }

    /// **A seated sheet's wall is under the floor and draws nothing; one
    /// that stands over the floor keeps its wall** (the owner's checklist
    /// 28: the faint black line round the mountains' feet). The triangle
    /// count is the same either way, so the far levels and every index into
    /// the faces hold.
    #[test]
    fn a_buried_wall_is_drawn_with_no_area() {
        let mut sheet = walled();
        let seat = sheet.package.seat;
        // The control: the wall drawn as the package holds it.
        let kept = sheet.faces();
        assert_eq!(kept.len(), 4);
        assert!(kept.iter().all(|f| doubled_area(f) > 0.0));
        // On the floor: buried, the wall collapsed, the surface untouched.
        assert!(buried(&sheet.world, sheet.scale, seat));
        sheet.buried = true;
        let drawn = sheet.faces();
        assert_eq!(drawn.len(), 4);
        assert_eq!(
            drawn.iter().map(doubled_area).collect::<Vec<_>>()[..2],
            kept.iter().map(doubled_area).collect::<Vec<_>>()[..2]
        );
        assert!(drawn[2..].iter().all(|f| doubled_area(f) == 0.0));
        for (now, before) in drawn[..2].iter().zip(&kept[..2]) {
            assert_eq!(now.positions[..3], before.positions[..3]);
        }
        // Over the floor by a centimetre (not seated: the sheet stands on
        // its wall), with no seat at all, and tilted: not buried.
        let mut over = sheet.world;
        over.rows[1][3] += 1.0;
        assert!(!buried(&over, sheet.scale, seat));
        assert!(!buried(&sheet.world, sheet.scale, None));
        let mut tilted = sheet.world;
        tilted.rows[1][0] = 0.001;
        assert!(!buried(&tilted, sheet.scale, seat));
        // Under the floor: buried all the more.
        let mut under = sheet.world;
        under.rows[1][3] -= 28.0;
        assert!(buried(&under, sheet.scale, seat));
    }
}

/// The owner's review of the remade world assets in flight; see its account.
#[cfg(all(test, feature = "instruments"))]
#[path = "world_assets_review.rs"]
mod review;
