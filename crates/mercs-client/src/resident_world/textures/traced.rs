//! **The traced maps, built once from the player's own game files** (P7, the
//! owner's Q20 of 2026-10-15, option (b): "(b) seems like the right way to
//! go"). ADR 0047 decision 7 keeps a generated image that traced the
//! original's pixels off the release: of the 374 BC7 maps the 2048 bake
//! makes, the 156 whose recipe traced the player's original image (a keyed
//! mask, a facade's or a sign's layout) are not in the shipped cache. The
//! bake lists them instead, in [`LIST`] beside the shipped blocks
//! ([`seal`]), and this module builds them into the player's own BC7 cache
//! from the player's archive:
//!
//! - **where**: at the shell's start (`campaign::run`), on a thread with half
//!   the machine's threads, its progress drawn over the shell
//!   ([`draw_progress`]); or with its progress on the console by
//!   `mercs-client --prepare-textures` ([`run_console`]), which the review
//!   launcher's `-PrepareTextures` runs before a flight. There is no
//!   installer; the shell is the first thing a player starts.
//! - **only when the remade textures are chosen** (`MERCS_TEXTURES=remade`):
//!   nothing of them runs by default, and neither does this.
//! - **skipped when done, resumable when quit**: a map whose blocks the
//!   player's cache holds is not built again, and each map's file is written
//!   whole and renamed, so a quit part way leaves only maps that read.
//!   Launching a mission stops it after the map in hand ([`stop`]); the
//!   shell starts it again when the mission returns.
//! - **a flight never waits on it**: a traced map missing at a flight is
//!   encoded there, as every map was before P6, and the flight's BC7 line
//!   says how many of its encodes were traced maps not yet built.
//!
//! A map is built exactly as a flight makes it: the scene's world assembled
//! from the archive, the image whose pixel key the recipe names taken as the
//! original, the recipe's maps from the texture cache (made and kept there
//! where it does not hold them), and each map's blocks found or encoded by
//! `hardware::compression` under the flight's own key: **by its recipe**
//! since P8 (the recipe's digest, the original's pixel key, the size and the
//! map), which a flight finds before it makes any texture. The generator
//! takes no original but the one whose pixel key the recipe names, so a
//! player whose archive holds another image has no such original in that
//! world, and the map is reported as failed; the re-keyed note (P7's, for a
//! key the player's maps made otherwise) is kept for a key that differs
//! from the bake's all the same.

use super::{WINDOWS_LEVER, windows_enabled};
use crate::hardware::compression::{self, Made, MapIn, Slot, Texels};
use mercs_texgen::TextureKey;
use mercs_texgen::cache::Cache;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

/// The list of traced maps the bake left out, in the shipped folder.
pub const LIST: &str = "traced.json";

/// The list's layout; a list in another is not read.
const LIST_FORMAT: u32 = 1;

/// **One traced map the release leaves to the player**: its key under the
/// bake's archive, its recipe and slot, how the flight puts it on the device
/// (colour, keyed), its side, the pixel key of the original it traces, a
/// scene whose world binds that original, and its file's bytes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TracedMap {
    pub key: String,
    pub recipe: String,
    pub slot: String,
    pub colour: bool,
    pub keyed: bool,
    pub size: u32,
    pub original: String,
    pub scene: String,
    pub bytes: u64,
}

/// The list as written.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct List {
    format: u32,
    note: String,
    maps: Vec<TracedMap>,
    bytes: u64,
}

/// **The traced maps listed in `shipped`**; `None` without a readable list.
#[must_use]
pub fn listed(shipped: &Path) -> Option<Vec<TracedMap>> {
    let bytes = std::fs::read(shipped.join(LIST)).ok()?;
    let list: List = serde_json::from_slice(&bytes).ok()?;
    (list.format == LIST_FORMAT).then_some(list.maps)
}

/// What [`seal`] found: the traced maps listed and their bytes, the shippable
/// files left and their bytes, and the traced maps' files it took out.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Sealed {
    pub traced: usize,
    pub traced_bytes: u64,
    pub shippable: usize,
    pub shippable_bytes: u64,
    pub removed: Vec<String>,
}

/// One map of a scene's manifest, as [`seal`] reads it.
#[derive(Debug, Deserialize)]
struct ManifestMap {
    key: String,
    recipe: String,
    slot: String,
    size: u32,
    bytes: u64,
    traced_from_the_original: bool,
    #[serde(default)]
    colour: Option<bool>,
    #[serde(default)]
    keyed: Option<bool>,
    #[serde(default)]
    original: Option<String>,
}

#[derive(Debug, Deserialize)]
struct Manifest {
    scene: String,
    maps: Vec<ManifestMap>,
}

/// Whether a file in a shipped folder holds a key's blocks (plain or packed).
fn block_file_key(path: &Path) -> Option<String> {
    let name = path.file_name()?.to_str()?;
    let stem = name
        .strip_suffix(".bc7")
        .or_else(|| name.strip_suffix(compression::PACKED_SUFFIX))
        .or_else(|| name.strip_suffix(compression::ASTC_PACKED_SUFFIX))?;
    (stem.len() == 32 && stem.bytes().all(|b| b.is_ascii_hexdigit())).then(|| stem.to_owned())
}

/// **Seal a bake's folder for the release**: read every scene's manifest in
/// `dir/manifest`, list each map any scene marks as traced from the original
/// in `dir/traced.json` (one scene a map, the scenes chosen so that as few
/// worlds as can be are assembled to build them all), and take out of `dir`
/// any traced map's blocks, so that **no traced map's key is in the
/// shippable set**, whichever scene baked it. Run after each scene's bake;
/// it reads the whole folder, so the last run's list covers every scene.
///
/// # Errors
/// A manifest that does not read, or the list not written.
pub fn seal(dir: &Path) -> Result<Sealed, String> {
    let mut manifests = Vec::new();
    let folder = dir.join("manifest");
    let mut names: Vec<PathBuf> = std::fs::read_dir(&folder)
        .map_err(|e| format!("{}: {e}", folder.display()))?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|x| x == "json"))
        .collect();
    names.sort();
    for path in names {
        let text = std::fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        let manifest: Manifest =
            serde_json::from_slice(&text).map_err(|e| format!("{}: {e}", path.display()))?;
        manifests.push(manifest);
    }
    // Each traced key's entry, and the scenes that hold it.
    let mut traced: BTreeMap<String, (TracedMap, BTreeSet<String>)> = BTreeMap::new();
    for manifest in &manifests {
        for map in manifest.maps.iter().filter(|m| m.traced_from_the_original) {
            let entry = traced.entry(map.key.clone()).or_insert_with(|| {
                (
                    TracedMap {
                        key: map.key.clone(),
                        recipe: map.recipe.clone(),
                        slot: map.slot.clone(),
                        colour: map.colour.unwrap_or(map.slot.ends_with("albedo")),
                        keyed: map.keyed.unwrap_or(false),
                        size: map.size,
                        original: map.original.clone().unwrap_or_default(),
                        scene: String::new(),
                        bytes: map.bytes,
                    },
                    BTreeSet::new(),
                )
            });
            entry.1.insert(manifest.scene.clone());
        }
    }
    // **As few scenes as can be**: the scene holding the most maps still
    // without one, then the next, the first by name on a tie.
    let mut left: BTreeSet<String> = traced.keys().cloned().collect();
    while !left.is_empty() {
        let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
        for key in &left {
            for scene in &traced[key].1 {
                *counts.entry(scene.as_str()).or_default() += 1;
            }
        }
        let Some(best) = counts
            .iter()
            .max_by(|a, b| a.1.cmp(b.1).then(b.0.cmp(a.0)))
            .map(|(scene, _)| (*scene).to_owned())
        else {
            break;
        };
        let covered: Vec<String> = left
            .iter()
            .filter(|key| traced[*key].1.contains(&best))
            .cloned()
            .collect();
        for key in covered {
            if let Some(entry) = traced.get_mut(&key) {
                entry.0.scene.clone_from(&best);
            }
            left.remove(&key);
        }
    }
    let mut sealed = Sealed::default();
    let mut shippable = Vec::new();
    for entry in std::fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))? {
        let Ok(entry) = entry else { continue };
        let path = entry.path();
        let Some(key) = block_file_key(&path) else {
            continue;
        };
        if traced.contains_key(&key) {
            std::fs::remove_file(&path).map_err(|e| format!("{}: {e}", path.display()))?;
            sealed.removed.push(key);
        } else {
            shippable.push(entry.metadata().map_or(0, |m| m.len()));
        }
    }
    sealed.shippable = shippable.len();
    sealed.shippable_bytes = shippable.iter().sum();
    let maps: Vec<TracedMap> = traced.into_values().map(|(map, _)| map).collect();
    sealed.traced = maps.len();
    sealed.traced_bytes = maps.iter().map(|m| m.bytes).sum();
    let list = List {
        format: LIST_FORMAT,
        note: "Traced from the original's pixels (ADR 0047 decision 7): never shipped; each player's client builds them from his own archive (mercs-client --prepare-textures, or the shell at its start).".to_owned(),
        bytes: sealed.traced_bytes,
        maps,
    };
    let text = serde_json::to_string_pretty(&list).map_err(|e| e.to_string())?;
    let partial = dir.join(format!("{LIST}.partial"));
    std::fs::write(&partial, text)
        .and_then(|()| std::fs::rename(&partial, dir.join(LIST)))
        .map_err(|e| format!("{}: {e}", dir.join(LIST).display()))?;
    Ok(sealed)
}

/// **The build's progress**, for the shell's bar and the console's: maps
/// done of the total, the map in hand, whether it is running and how it
/// ended. `revision` moves on every change, so the shell repaints only then.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Progress {
    pub done: usize,
    pub total: usize,
    pub current: String,
    pub running: bool,
    pub finished: bool,
    pub failed: usize,
}

static PROGRESS: Mutex<Option<Progress>> = Mutex::new(None);
static REVISION: AtomicU64 = AtomicU64::new(0);
static STOP: AtomicBool = AtomicBool::new(false);
static RUNNING: AtomicBool = AtomicBool::new(false);

/// Publish `progress` for the bar (the shell's self-test pictures it).
pub(crate) fn publish(progress: &Progress) {
    if let Ok(mut held) = PROGRESS.lock() {
        *held = Some(progress.clone());
    }
    REVISION.fetch_add(1, Ordering::Relaxed);
}

/// Forget the progress: no bar.
pub(crate) fn clear() {
    if let Ok(mut held) = PROGRESS.lock() {
        *held = None;
    }
    REVISION.fetch_add(1, Ordering::Relaxed);
}

/// The progress as last published; `None` before any build this run.
#[must_use]
pub fn progress() -> Option<Progress> {
    PROGRESS.lock().ok().and_then(|held| held.clone())
}

/// A number that moves whenever the progress does.
#[must_use]
pub fn revision() -> u64 {
    REVISION.load(Ordering::Relaxed)
}

/// **Stop the build after the map in hand** (a mission is launching: its
/// load and its frames have the machine). [`start`] goes on from there.
pub fn stop() {
    STOP.store(true, Ordering::Relaxed);
}

/// What is still to build: the listed maps at the flight's size the player's
/// cache does not hold, and the total listed at that size.
/// **The size the first-run build makes its maps at** (ADR 0191): the
/// flight's where the list holds maps at it; else twice it, or four times,
/// where the list holds those, since a flight at a size below reads a
/// lower level of the maps the bake made ([`super::held`]) and wants them
/// built all the same; else the flight's, at which the list holds none.
fn build_size(maps: &[TracedMap]) -> u32 {
    build_size_of(maps, super::size())
}

fn build_size_of(maps: &[TracedMap], size: u32) -> u32 {
    let listed = |side: u32| maps.iter().any(|m| m.size == side);
    if listed(size) {
        size
    } else {
        super::LOWER_LEVELS
            .into_iter()
            .filter_map(|down| super::larger(size, down))
            .find(|big| listed(*big))
            .unwrap_or(size)
    }
}

fn missing(maps: &[TracedMap], size: u32) -> (Vec<TracedMap>, usize) {
    let at_size: Vec<&TracedMap> = maps.iter().filter(|m| m.size == size).collect();
    let missing = at_size
        .iter()
        .filter(|m| !compression::player_holds(&m.key, m.size, m.size))
        .map(|m| (*m).clone())
        .collect();
    (missing, at_size.len())
}

/// The original a scene's world binds under `key`: its side and pixels, and
/// whether its alpha means something.
type Found = (u16, u16, Vec<u8>, bool);

/// The originals `wanted` in `scene`'s world, assembled from the archive.
fn originals(
    bytes: &[u8],
    resources: &BTreeMap<String, Vec<u8>>,
    scene: &str,
    wanted: &BTreeSet<TextureKey>,
) -> HashMap<TextureKey, Found> {
    let closure = mercs_assets::mission_runtime::closure_of(resources, scene);
    if closure.is_empty() {
        return HashMap::new();
    }
    let world = mercs_app::world::assemble(bytes, &closure);
    let keys = crate::resident_world::image_keys(&world);
    let mut found = HashMap::new();
    for (slot, bound) in world.bindings.images().iter().enumerate() {
        let Some(Some(index)) = world.image_index.get(slot) else {
            continue;
        };
        let Some(Some(key)) = keys.get(*index) else {
            continue;
        };
        if wanted.contains(key) && !found.contains_key(key) {
            let image = &bound.decoded.image;
            let keyed = world.images[*index].carries_alpha();
            found.insert(
                *key,
                (image.width, image.height, image.pixels.clone(), keyed),
            );
        }
    }
    found
}

/// How a build ended: maps built, found already built, built under another
/// key than the bake's (the player's archive differs), and failed.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Outcome {
    pub built: usize,
    pub held: usize,
    pub rekeyed: usize,
    pub failed: Vec<String>,
    pub stopped: bool,
}

/// **Build the traced maps the player's cache lacks**, from `bytes` (the
/// player's archive), on `threads`, saying each map's progress to `said`.
fn build(
    bytes: &[u8],
    maps: &[TracedMap],
    threads: usize,
    said: &mut dyn FnMut(&Progress, Option<&str>),
) -> Outcome {
    let size = build_size(maps);
    let (todo, total) = missing(maps, size);
    let mut outcome = Outcome {
        held: total - todo.len(),
        ..Outcome::default()
    };
    let mut progress = Progress {
        done: outcome.held,
        total,
        running: true,
        ..Progress::default()
    };
    if todo.is_empty() {
        progress.running = false;
        progress.finished = true;
        said(&progress, None);
        return outcome;
    }
    said(&progress, None);
    let recipes = match mercs_texgen::recipes::committed() {
        Ok(recipes) => recipes,
        Err(error) => {
            outcome
                .failed
                .push(format!("the committed recipes: {error}"));
            progress.running = false;
            progress.failed = outcome.failed.len();
            said(&progress, Some("the committed recipes do not parse"));
            return outcome;
        }
    };
    // The flight's own word (ADR 0189: the lever, else the window glass
    // row), so the maps built are the ones a flight looks for.
    let windows = windows_enabled(crate::graphics_settings::word(WINDOWS_LEVER).as_deref());
    let cache = Cache::user();
    let resources = mercs_assets::mission_runtime::bwd_resources(bytes);
    // Scene by scene, each recipe's maps together.
    let mut by_scene: BTreeMap<&str, BTreeMap<(&str, &str), Vec<&TracedMap>>> = BTreeMap::new();
    for map in &todo {
        by_scene
            .entry(map.scene.as_str())
            .or_default()
            .entry((map.recipe.as_str(), map.original.as_str()))
            .or_default()
            .push(map);
    }
    for (scene, groups) in by_scene {
        let wanted: BTreeSet<TextureKey> = groups
            .keys()
            .filter_map(|(_, original)| TextureKey::from_hex(original))
            .collect();
        let found = originals(bytes, &resources, scene, &wanted);
        for ((recipe_name, original), group) in groups {
            if STOP.load(Ordering::Relaxed) {
                outcome.stopped = true;
                progress.running = false;
                said(&progress, Some("stopped; it goes on from here next time"));
                return outcome;
            }
            let fail = |outcome: &mut Outcome, progress: &mut Progress, why: String| {
                for map in &group {
                    outcome
                        .failed
                        .push(format!("{} {}: {why}", map.recipe, map.slot));
                }
                progress.done += group.len();
                progress.failed = outcome.failed.len();
            };
            let Some(mut recipe) = recipes.iter().find(|r| r.name() == recipe_name).cloned() else {
                fail(&mut outcome, &mut progress, "no such recipe".to_owned());
                said(&progress, Some(recipe_name));
                continue;
            };
            if !windows {
                recipe.windows = None;
            }
            let Some((width, height, pixels, keyed)) = TextureKey::from_hex(original)
                .and_then(|key| found.get(&key))
                .cloned()
            else {
                fail(
                    &mut outcome,
                    &mut progress,
                    format!("its original is not in {scene}'s world in this archive"),
                );
                said(&progress, Some(recipe_name));
                continue;
            };
            progress.current = format!("{recipe_name} ({scene})");
            said(&progress, None);
            let original = mercs_texgen::Original {
                width,
                height,
                rgba: &pixels,
            };
            let made = match &cache {
                Some(cache) => cache
                    .get(&recipe, size, Some(original), threads)
                    .map(|(maps, _, _)| maps)
                    .map_err(|e| e.to_string()),
                None => mercs_texgen::generate_on(&recipe, size, Some(original), threads)
                    .map_err(|e| e.to_string()),
            };
            let maps_made = match made {
                Ok(maps) => maps,
                Err(error) => {
                    fail(&mut outcome, &mut progress, error);
                    said(&progress, Some(recipe_name));
                    continue;
                }
            };
            for map in group {
                let (texels, colour, map_keyed, slot) = match map.slot.as_str() {
                    "albedo" => (&maps_made.albedo, true, keyed, Slot::Albedo),
                    "normal" => (&maps_made.normal, false, false, Slot::Normal),
                    "orm" => (&maps_made.orm, false, false, Slot::Orm),
                    other => {
                        outcome.failed.push(format!(
                            "{} {other}: not a slot a traced map has",
                            map.recipe
                        ));
                        progress.done += 1;
                        progress.failed = outcome.failed.len();
                        continue;
                    }
                };
                let input = MapIn {
                    width: maps_made.size,
                    height: maps_made.size,
                    colour,
                    keyed: map_keyed,
                    texels: Texels::Level(texels),
                    // **The same key as the flight's** (P8): by its recipe.
                    made: Some(Made {
                        recipe: compression::recipe_maps(
                            &recipe.digest(),
                            &recipe.texture_key().0,
                            maps_made.size,
                        ),
                        slot,
                    }),
                };
                match compression::prepare(&input, threads) {
                    None => outcome
                        .failed
                        .push(format!("{} {}: not compressible", map.recipe, map.slot)),
                    Some(Err(error)) => outcome
                        .failed
                        .push(format!("{} {}: {error}", map.recipe, map.slot)),
                    Some(Ok(key)) => {
                        outcome.built += 1;
                        if key != map.key {
                            outcome.rekeyed += 1;
                            compression::note_rekeyed(&map.key, &key);
                        }
                    }
                }
                progress.done += 1;
                progress.failed = outcome.failed.len();
                said(&progress, None);
            }
        }
    }
    progress.running = false;
    progress.finished = true;
    progress.current.clear();
    said(&progress, None);
    outcome
}

/// The list to build from: the shipped folder's, `None` where there is no
/// shipped folder or it lists nothing, or where the device takes ASTC (phase
/// D): the build encodes BC7, and the client encodes no ASTC, so a traced
/// map there is made at each flight and goes up uncompressed.
fn list() -> Option<(PathBuf, Vec<TracedMap>)> {
    if compression::shipped_blocks() != compression::Blocks::Bc7 {
        return None;
    }
    let shipped = compression::shipped_root()?;
    let maps = listed(&shipped)?;
    (!maps.is_empty()).then_some((shipped, maps))
}

/// **Whether the first-run build has finished** (P9, the old caches'
/// prune): the traced maps the shipped folder lists at the flight's size
/// that the player's cache still lacks, and how many it lists; `None` where
/// no shipped folder lists any.
#[must_use]
pub fn still_to_build() -> Option<(usize, usize)> {
    let (_, maps) = list()?;
    let (todo, total) = missing(&maps, build_size(&maps));
    Some((todo.len(), total))
}

fn writer() -> Result<std::fs::File, String> {
    let path = compression::player_root().ok_or("No writable texture cache configured.")?;
    std::fs::create_dir_all(&path)
        .map_err(|_| "Cannot create texture cache. Check permissions and free space.")?;
    crate::machine::exclusive(&path.join("prepare.lock")).map_err(|_| {
        "Texture cache busy or read-only. Close other games and check permissions.".into()
    })
}

fn validated_list() -> Result<Vec<TracedMap>, String> {
    if !compression::chosen() || compression::shipped_blocks() != compression::Blocks::Bc7 {
        return Err("Preparation needs BC7 compression. Check compression settings.".into());
    }
    let (_, maps) =
        list().ok_or("Missing or unsupported texture list. Repair the installation.")?;
    let mut keys = BTreeSet::new();
    if maps.iter().any(|m| !valid_map(m) || !keys.insert(&m.key)) {
        return Err("Invalid texture list. Repair the installation.".into());
    }
    Ok(maps)
}

fn valid_map(m: &TracedMap) -> bool {
    m.key.len() == 32
        && m.key.bytes().all(|x| x.is_ascii_hexdigit())
        && TextureKey::from_hex(&m.original).is_some()
        && !m.scene.is_empty()
        && !m.recipe.is_empty()
        && matches!(m.slot.as_str(), "albedo" | "normal" | "orm")
        && m.size.is_power_of_two()
        && (mercs_texgen::generate::LEAST_SIZE..=mercs_texgen::generate::MOST_SIZE)
            .contains(&m.size)
}

pub fn launcher(bytes: &[u8], prepare: bool) -> Result<crate::machine::TextureStatus, String> {
    use crate::machine::TextureStatus;
    let maps = validated_list()?;
    let size = build_size(&maps);
    let status = |cancelled| {
        let (todo, total) = missing(&maps, size);
        if total == 0 {
            return Err(String::from(
                "No remade maps for this quality. Check the installed texture pack.",
            ));
        }
        Ok(TextureStatus {
            completed: total - todo.len(),
            total,
            size,
            cancelled,
        })
    };
    let before = status(false)?;
    if !prepare || before.completed == before.total {
        return Ok(before);
    }
    let _lock = writer()?;
    STOP.store(false, Ordering::Relaxed);
    // The parent keeps stdin open only for this streaming request.
    // An explicit cancellation or a lost launcher finishes the current map.
    std::thread::Builder::new()
        .name("texture cancel".into())
        .spawn(|| {
            let mut line = String::new();
            let _ = std::io::stdin().read_line(&mut line);
            stop();
        })
        .map_err(|_| "Cannot start the cancellation listener.")?;
    let threads = (std::thread::available_parallelism().map_or(2, usize::from) / 2).max(1);
    let result = build(bytes, &maps, threads, &mut |progress, _| {
        use std::io::Write;
        let update = TextureStatus {
            completed: progress.done.saturating_sub(progress.failed),
            total: progress.total,
            size,
            cancelled: false,
        };
        if let Ok(line) = serde_json::to_string(&update) {
            println!("OPENMERCS-PROGRESS/1 {line}");
            let _ = std::io::stdout().flush();
        }
    });
    let after = status(result.stopped)?;
    if !result.failed.is_empty() || (!result.stopped && after.completed != after.total) {
        return Err("Preparation incomplete. Check free space, cache permissions and original media, then retry.".into());
    }
    Ok(after)
}

/// **At the shell's start**: build what is missing on a thread with half the
/// machine's threads, when the remade textures are chosen and the shipped
/// folder lists traced maps the player's cache lacks; `bytes`, the
/// player's archive, is copied for the thread only then.
pub fn start(bytes: &[u8]) {
    if !super::chosen() || !compression::chosen() {
        return;
    }
    let Some((shipped, maps)) = list() else {
        return;
    };
    let (todo, total) = missing(&maps, build_size(&maps));
    if todo.is_empty() {
        static SAID: AtomicBool = AtomicBool::new(false);
        if !SAID.swap(true, Ordering::Relaxed) {
            println!(
                "textures: traced maps (listed in {}): all {total} already in your cache",
                shipped.join(LIST).display()
            );
        }
        return;
    }
    if RUNNING.swap(true, Ordering::Relaxed) {
        return;
    }
    let Ok(lock) = writer() else {
        RUNNING.store(false, Ordering::Relaxed);
        return;
    };
    let bytes = bytes.to_vec();
    STOP.store(false, Ordering::Relaxed);
    let threads = (std::thread::available_parallelism().map_or(2, usize::from) / 2).max(1);
    println!(
        "textures: traced maps: {} of {total} to build from your game files at the shell's start, on {threads} threads",
        todo.len()
    );
    let spawned = std::thread::Builder::new()
        .name("traced textures".to_owned())
        .spawn(move || {
            let _lock = lock;
            let outcome = build(&bytes, &maps, threads, &mut |progress, note| {
                publish(progress);
                if let Some(note) = note {
                    println!("textures: traced maps: {note}");
                }
            });
            say(&outcome, &shipped);
            RUNNING.store(false, Ordering::Relaxed);
        });
    if let Err(error) = spawned {
        println!("textures: traced maps: no thread to build them on ({error})");
        RUNNING.store(false, Ordering::Relaxed);
    }
}

fn say(outcome: &Outcome, shipped: &Path) {
    println!(
        "textures: traced maps (listed in {}): {} built now, {} already in your cache{}{}{}",
        shipped.join(LIST).display(),
        outcome.built,
        outcome.held,
        if outcome.rekeyed > 0 {
            format!(
                ", {} under your archive's own key (its image differs from the bake's)",
                outcome.rekeyed
            )
        } else {
            String::new()
        },
        if outcome.failed.is_empty() {
            String::new()
        } else {
            format!(", {} failed", outcome.failed.len())
        },
        if outcome.stopped {
            "; stopped part way, and goes on from there next time"
        } else {
            ""
        }
    );
    for failure in &outcome.failed {
        println!("textures: traced maps: FAILED {failure}");
    }
}

/// **`mercs-client --prepare-textures`**: the build on every thread, its
/// progress as a bar on the console. Returns whether nothing failed.
#[must_use]
pub fn run_console(bytes: &[u8]) -> bool {
    if !compression::chosen() {
        println!(
            "textures: traced maps: block compression is off ({}); nothing to build",
            compression::LEVER
        );
        return true;
    }
    let Some((shipped, maps)) = list() else {
        println!(
            "textures: traced maps: no shipped folder lists any ({} beside the executable, or {}); nothing to build",
            compression::SHIPPED_FOLDER,
            compression::SHIPPED_LEVER
        );
        return true;
    };
    let Ok(_lock) = writer() else {
        eprintln!("Texture cache busy or read-only.");
        return false;
    };
    let threads = std::thread::available_parallelism().map_or(1, usize::from);
    let outcome = build(bytes, &maps, threads, &mut |progress, note| {
        println!("{}", bar(progress));
        if let Some(note) = note {
            println!("textures: traced maps: {note}");
        }
    });
    say(&outcome, &shipped);
    outcome.failed.is_empty()
}

/// The progress as one line: `[#####.....] 37 of 156 maps: WINDOW1 (bet1scn1)`.
#[must_use]
pub fn bar(progress: &Progress) -> String {
    const WIDTH: usize = 30;
    let filled = (progress.done * WIDTH)
        .checked_div(progress.total)
        .unwrap_or(WIDTH)
        .min(WIDTH);
    format!(
        "textures: traced maps [{}{}] {} of {}{}",
        "#".repeat(filled),
        ".".repeat(WIDTH - filled),
        progress.done,
        progress.total,
        if progress.current.is_empty() {
            String::new()
        } else {
            format!(": {}", progress.current)
        }
    )
}

/// **The shell's bar**, along the foot of the screen while the build runs:
/// what it is doing, why, and how far it has come.
pub fn draw_progress(context: &egui::Context) {
    let Some(progress) = progress().filter(|p| p.running) else {
        return;
    };
    let fraction = if progress.total == 0 {
        1.0
    } else {
        progress.done as f32 / progress.total as f32
    };
    egui::Area::new(egui::Id::new("traced-textures-progress"))
        .anchor(egui::Align2::CENTER_BOTTOM, egui::vec2(0.0, -12.0))
        .interactable(false)
        .show(context, |ui| {
            egui::Frame::new()
                .fill(egui::Color32::from_black_alpha(200))
                .inner_margin(egui::Margin::same(8))
                .show(ui, |ui| {
                    ui.set_width(520.0);
                    ui.label(
                        egui::RichText::new(format!(
                            "Preparing remade textures from your game files: {} of {}",
                            progress.done, progress.total
                        ))
                        .color(egui::Color32::from_rgb(255, 200, 96)),
                    );
                    ui.add(
                        egui::ProgressBar::new(fraction)
                            .desired_width(504.0)
                            .text(progress.current.clone()),
                    );
                });
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("mercs-traced-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("manifest")).unwrap();
        dir
    }

    fn key(n: u8) -> String {
        format!("{n:02x}").repeat(16)
    }

    fn manifest(dir: &Path, scene: &str, maps: &[(String, &str, bool)]) {
        let maps: Vec<serde_json::Value> = maps
            .iter()
            .map(|(key, slot, traced)| {
                serde_json::json!({
                    "recipe": "WINDOW1", "slot": slot, "size": 2048, "key": key,
                    "bytes": 100, "encoded_now": true, "traced_from_the_original": traced,
                    "colour": slot.ends_with("albedo"), "keyed": *traced,
                    "original": "ab".repeat(32),
                })
            })
            .collect();
        std::fs::write(
            dir.join("manifest").join(format!("{scene}.json")),
            serde_json::json!({"scene": scene, "maps": maps}).to_string(),
        )
        .unwrap();
    }

    /// **No traced map's key is in the shippable set** (P7, step 1): a map
    /// any scene marks as traced is listed and its blocks taken out of the
    /// folder, even where another scene's bake wrote them; the untraced stay,
    /// plain or packed; the scenes are chosen to cover every traced map with
    /// as few worlds as can be.
    #[test]
    fn no_traced_map_is_in_the_shippable_set() {
        let dir = scratch("seal");
        // a: untraced in both; b: traced in s1 and s2; c: traced in s2
        // alone, but written by a scene that called it untraced; d: packed.
        manifest(
            &dir,
            "s1",
            &[(key(1), "albedo", false), (key(2), "albedo", true)],
        );
        manifest(
            &dir,
            "s2",
            &[
                (key(1), "albedo", false),
                (key(2), "albedo", true),
                (key(3), "normal", true),
                (key(4), "orm", false),
            ],
        );
        manifest(&dir, "s3", &[(key(3), "normal", false)]);
        for (n, suffix) in [(1, ".bc7"), (2, ".bc7"), (3, ".bc7")] {
            std::fs::write(dir.join(format!("{}{suffix}", key(n))), [0u8; 100]).unwrap();
        }
        std::fs::write(
            dir.join(format!("{}{}", key(4), compression::PACKED_SUFFIX)),
            [0u8; 60],
        )
        .unwrap();
        std::fs::write(dir.join("summary-2048.json"), b"{}").unwrap();
        let sealed = seal(&dir).unwrap();
        assert_eq!(sealed.traced, 2);
        assert_eq!(sealed.traced_bytes, 200);
        assert_eq!(sealed.shippable, 2);
        assert_eq!(sealed.shippable_bytes, 160);
        let mut removed = sealed.removed.clone();
        removed.sort();
        assert_eq!(removed, [key(2), key(3)]);
        let maps = listed(&dir).expect("the list");
        let traced_keys: BTreeSet<String> = maps.iter().map(|m| m.key.clone()).collect();
        assert_eq!(traced_keys, [key(2), key(3)].into_iter().collect());
        for entry in std::fs::read_dir(&dir).unwrap() {
            if let Some(k) = block_file_key(&entry.unwrap().path()) {
                assert!(!traced_keys.contains(&k), "{k} is traced and shippable");
            }
        }
        // s2 holds both traced maps: one world builds them.
        assert!(maps.iter().all(|m| m.scene == "s2"), "{maps:?}");
        assert!(
            maps.iter()
                .any(|m| m.slot == "albedo" && m.colour && m.keyed)
        );
        // Sealing again changes nothing.
        let again = seal(&dir).unwrap();
        assert!(again.removed.is_empty());
        assert_eq!(again.shippable, 2);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn the_bar_counts_and_names_the_map_in_hand() {
        let mut progress = Progress {
            done: 0,
            total: 156,
            ..Progress::default()
        };
        assert!(bar(&progress).contains("[..............................] 0 of 156"));
        progress.done = 78;
        progress.current = "WINDOW1 (bet1scn1)".to_owned();
        assert_eq!(
            bar(&progress),
            "textures: traced maps [###############...............] 78 of 156: WINDOW1 (bet1scn1)"
        );
        progress.total = 0;
        assert!(bar(&progress).contains("[##############################]"));
    }

    /// **The first-run build follows the size a flight reads from** (ADR
    /// 0191): the flight's own where the list holds it, the size above
    /// where the list holds only that (a flight at 1024 reads the 2048
    /// maps' second level, one at 512 their third), and the flight's where
    /// it holds none of them.
    #[test]
    fn the_build_makes_the_maps_a_lower_size_reads_from() {
        let map = |size: u32| TracedMap {
            key: key(1),
            recipe: "WINDOW1".to_owned(),
            slot: "albedo".to_owned(),
            colour: true,
            keyed: false,
            size,
            original: key(2),
            scene: "bet1scn1".to_owned(),
            bytes: 0,
        };
        let baked = [map(2048), map(2048)];
        assert_eq!(build_size_of(&baked, 2048), 2048);
        assert_eq!(build_size_of(&baked, 1024), 2048);
        assert_eq!(build_size_of(&baked, 512), 2048, "two sizes down");
        assert_eq!(
            build_size_of(&baked, 256),
            256,
            "three sizes down holds none"
        );
        assert_eq!(build_size_of(&[map(1024), map(2048)], 1024), 1024);
        assert_eq!(build_size_of(&[], 1024), 1024);
    }
}
