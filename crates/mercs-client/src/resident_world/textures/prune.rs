//! **The old texture caches pruned** (P9, the owner's Q12 of stage 5:
//! "Happy to follow your recommendation on this"; P8's census and its
//! three levels).
//!
//! Since P8 a flight finds its maps' BC7 blocks by recipe (key layout 3), so
//! much of a player's two caches is never read again. This module sorts
//! their files into P8's levels by what would read each, from the file's
//! header and the committed recipes alone (nothing is generated, and no
//! texture's bytes are read):
//!
//! 1. **What nothing reads any more**: a texture whose recipe digest no
//!    committed recipe has under any lever (an older recipe or generator);
//!    a block file of an earlier layout (P6's and P7's, keyed by texels); a
//!    re-keyed note (P7's) whose block file is not of the current layout.
//! 2. **What only a non-default lever reads**: a variant in a tone other
//!    than its family's (`MERCS_TERRAIN_VARIANT_TONE`; M8's darker variants
//!    of the green maps among them), a facade with the window lever off
//!    (`MERCS_WINDOWS=off`).
//! 3. **What only block compression off reads**, once the blocks are held:
//!    the current recipes' and family variants' textures. The shell's
//!    first-run build reads the traced ones once more, so this level is
//!    held back until that build has finished (every traced map the shipped
//!    folder lists is in the player's block cache).
//!
//! **Never touched**, at any level: anything under the texture cache that
//! is not `<original's key>/<size>/<digest>.maps` (the modern sky's layers
//! under `sky/`, partial writes, strays), the 1024 textures (no 1024 set
//! ships, so a 1024 flight still reads them), a current-layout block file
//! (the player's blocks: which lever keyed one cannot be told), a file whose
//! header does not read, and the shipped folder (never written; refused if
//! a cache lever names it).
//!
//! **Where it runs**:
//! - **level 1 at the shell's start** ([`at_shell_start`], `campaign::run`),
//!   on a thread of its own, once a run; `MERCS_TEXTURE_CACHE_PRUNE=off`
//!   skips it. One line in the log says what went.
//! - **levels 2 and 3 when the player asks**: `mercs-client
//!   --prune-texture-caches <1|2|3>` lists what each level up to the one
//!   named would remove and removes nothing; with `--remove` it removes
//!   them. The review launcher's `-PruneTextureCaches <level>` runs the
//!   listing first, and with `-PruneRemove` the removal after it.

use mercs_texgen::cache::Cache;
use mercs_texgen::recipe::Recipe;
use mercs_texgen::variants::{self, Tone};
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use crate::hardware::compression;

/// `MERCS_TEXTURE_CACHE_PRUNE=off`: the shell's start prunes nothing.
pub const LEVER: &str = "MERCS_TEXTURE_CACHE_PRUNE";

/// The texture size no level touches: no 1024 set ships.
pub const KEPT_SIZE: u32 = 1024;

/// What reads a file, or why it is kept.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Class {
    /// Removable at this level (1, 2 or 3).
    Level(u8),
    /// Level 3's, held back while the first-run build has not finished.
    HeldBack,
    /// Kept at every level, and why.
    Kept(&'static str),
}

/// **One file of the two caches**: which cache, what it is, the recipe it
/// was made from where that is known, its size and bytes, where it is and
/// its class.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub cache: &'static str,
    pub kind: String,
    pub recipe: String,
    pub size: u32,
    pub bytes: u64,
    pub path: PathBuf,
    pub class: Class,
}

/// What a digest is: the recipe's name, what it is, and whether only a
/// lever reads it (level 2) or the default does (level 3).
type Known = (String, String, bool);

/// **Every digest a committed recipe has under any lever**: the recipe, its
/// window lever's twin, and a ground's variant in each tone (its family's
/// the default, the others a lever's).
fn digests(recipes: &[Recipe]) -> HashMap<[u8; 32], Known> {
    let mut known = HashMap::new();
    for recipe in recipes {
        let traced = recipe.needs_original();
        let name = recipe.name().to_owned();
        known.insert(
            recipe.digest(),
            (
                name.clone(),
                format!("current recipe{}", if traced { " (traced)" } else { "" }),
                false,
            ),
        );
        if recipe.windows.is_some() {
            let mut off = recipe.clone();
            off.windows = None;
            known
                .entry(off.digest())
                .or_insert_with(|| (name.clone(), "the window lever off".to_owned(), true));
        }
        let family = variants::ground_variant(recipe, 1).map(|v| v.digest());
        if let Some(digest) = family {
            known.insert(
                digest,
                (
                    name.clone(),
                    "variant in its family's tone".to_owned(),
                    false,
                ),
            );
        }
        for tone in [Tone::Darker, Tone::Drier, Tone::Paler] {
            if let Some(v) = variants::ground_variant_in(recipe, 1, Some(tone)) {
                known.entry(v.digest()).or_insert_with(|| {
                    (
                        name.clone(),
                        format!("variant in the {} tone (a lever's)", tone.word()),
                        true,
                    )
                });
            }
        }
    }
    known
}

fn is_hex(text: &str, len: usize) -> bool {
    text.len() == len && text.bytes().all(|b| b.is_ascii_hexdigit())
}

fn walk(root: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(root) else {
        return;
    };
    for entry in entries.flatten() {
        match entry.file_type() {
            Ok(kind) if kind.is_dir() => walk(&entry.path(), out),
            Ok(kind) if kind.is_file() => out.push(entry.path()),
            _ => {}
        }
    }
}

fn same_dir(a: &Path, b: &Path) -> bool {
    match (std::fs::canonicalize(a), std::fs::canonicalize(b)) {
        (Ok(a), Ok(b)) => a == b,
        _ => a == b,
    }
}

/// **The census of the two caches**: the texture cache at `textures`, the
/// player's block cache at `blocks` (skipped where it is the `shipped`
/// folder), every file classed; level 3 held back unless `built` (the
/// first-run build has finished).
#[must_use]
pub fn census(
    textures: Option<&Path>,
    blocks: Option<&Path>,
    shipped: Option<&Path>,
    built: bool,
    recipes: &[Recipe],
) -> Vec<Entry> {
    let known = digests(recipes);
    let mut entries = Vec::new();
    if let Some(root) = textures {
        let mut files = Vec::new();
        walk(root, &mut files);
        for path in files {
            let bytes = std::fs::metadata(&path).map_or(0, |m| m.len());
            let entry = |kind: String, recipe: String, size: u32, class: Class| Entry {
                cache: "texture-cache",
                kind,
                recipe,
                size,
                bytes,
                path: path.clone(),
                class,
            };
            let parts: Vec<String> = path
                .strip_prefix(root)
                .map(|p| {
                    p.components()
                        .map(|c| c.as_os_str().to_string_lossy().into_owned())
                        .collect()
                })
                .unwrap_or_default();
            let shaped = parts.len() == 3
                && is_hex(&parts[0], 64)
                && parts[1].bytes().all(|b| b.is_ascii_digit())
                && parts[2]
                    .strip_suffix(".maps")
                    .is_some_and(|d| is_hex(d, 64));
            if !shaped {
                let why = if parts.first().is_some_and(|p| p == "sky") {
                    "the modern sky's layers (sky/)"
                } else {
                    "not a recipe's texture (a partial write, a stray, another's)"
                };
                entries.push(entry(String::new(), String::new(), 0, Class::Kept(why)));
                continue;
            }
            let Some(header) = Cache::header_of(&path) else {
                entries.push(entry(
                    String::new(),
                    String::new(),
                    0,
                    Class::Kept("its header does not read"),
                ));
                continue;
            };
            let size = header.size;
            let found = (header.generator == mercs_texgen::GENERATOR_VERSION)
                .then(|| known.get(&header.digest))
                .flatten();
            let (kind, recipe, level) = match found {
                None => (
                    "no current recipe or variant (an older recipe or generator)".to_owned(),
                    String::new(),
                    1,
                ),
                Some((name, what, true)) => (what.clone(), name.clone(), 2),
                Some((name, what, false)) => (what.clone(), name.clone(), 3),
            };
            let class = if size == KEPT_SIZE {
                Class::Kept("a 1024 texture (no 1024 set ships)")
            } else if level == 3 && !built {
                Class::HeldBack
            } else {
                Class::Level(level)
            };
            entries.push(entry(format!("{kind} at {size}"), recipe, size, class));
        }
    }
    if let Some(root) = blocks.filter(|b| !shipped.is_some_and(|s| same_dir(b, s))) {
        let mut files = Vec::new();
        walk(root, &mut files);
        for path in files {
            let bytes = std::fs::metadata(&path).map_or(0, |m| m.len());
            let name = path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            let (kind, class) =
                if let Some(key) = name.strip_suffix(compression::REKEYED_NOTE_SUFFIX) {
                    let own = std::fs::read_to_string(&path).unwrap_or_default();
                    let own = own.trim();
                    let current = is_hex(own, 32)
                        && head(&root.join(format!("{own}{}", compression::PLAIN_SUFFIX)))
                            .and_then(|h| compression::layout_of(&h))
                            == Some(compression::LAYOUT);
                    if current {
                        (
                            format!("a re-keyed note ({key}) for a current block file"),
                            Class::Kept("a re-keyed note a flight still reads"),
                        )
                    } else {
                        (
                            format!("a re-keyed note ({key}) for no current block file"),
                            Class::Level(1),
                        )
                    }
                } else if name.ends_with(compression::PLAIN_SUFFIX) {
                    match head(&path).and_then(|h| compression::layout_of(&h)) {
                        Some(layout) if layout == compression::LAYOUT => (
                            format!("layout {layout}"),
                            Class::Kept("the current layout's blocks"),
                        ),
                        Some(layout) if layout < compression::LAYOUT => {
                            (format!("layout {layout} (never read)"), Class::Level(1))
                        }
                        _ => (
                            String::new(),
                            Class::Kept("not a block file this build knows"),
                        ),
                    }
                } else {
                    (
                        String::new(),
                        Class::Kept("not a block file (a partial write or a stray)"),
                    )
                };
            entries.push(Entry {
                cache: "texture-cache-bc7",
                kind,
                recipe: String::new(),
                size: 0,
                bytes,
                path,
                class,
            });
        }
    }
    entries.sort_by(|a, b| a.path.cmp(&b.path));
    entries
}

fn head(path: &Path) -> Option<Vec<u8>> {
    use std::io::Read;
    let mut first = vec![0u8; 8];
    std::fs::File::open(path)
        .ok()?
        .read_exact(&mut first)
        .ok()?;
    Some(first)
}

/// What a prune did: files and bytes removed, and those that would not go.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Outcome {
    pub removed: usize,
    pub bytes: u64,
    pub failed: usize,
}

/// **Remove every entry of `entries` at `level` or below** (never a kept or
/// held-back one), or, with `dry_run`, count them only.
pub fn prune(entries: &[Entry], level: u8, dry_run: bool) -> Outcome {
    let mut outcome = Outcome::default();
    for entry in entries {
        let Class::Level(at) = entry.class else {
            continue;
        };
        if at > level {
            continue;
        }
        if dry_run || std::fs::remove_file(&entry.path).is_ok() {
            outcome.removed += 1;
            outcome.bytes += entry.bytes;
        } else {
            outcome.failed += 1;
        }
    }
    outcome
}

/// The tally: files and bytes by class and cache.
#[must_use]
pub fn tally(entries: &[Entry]) -> BTreeMap<(String, &'static str), (usize, u64)> {
    let mut out: BTreeMap<(String, &'static str), (usize, u64)> = BTreeMap::new();
    for entry in entries {
        let class = match &entry.class {
            Class::Level(n) => format!("level {n}"),
            Class::HeldBack => {
                "level 3, held back (the first-run build has not finished)".to_owned()
            }
            Class::Kept(why) => format!("kept: {why}"),
        };
        let t = out.entry((class, entry.cache)).or_default();
        t.0 += 1;
        t.1 += entry.bytes;
    }
    out
}

/// The roots in force: the texture cache's, the player's blocks', the
/// shipped folder.
fn roots() -> (Option<PathBuf>, Option<PathBuf>, Option<PathBuf>) {
    (
        mercs_texgen::cache::default_root(),
        compression::player_root(),
        compression::shipped_root(),
    )
}

/// Whether the first-run build has finished: no shipped folder lists traced
/// maps, or every one it lists is built.
fn built() -> bool {
    super::traced::still_to_build().is_none_or(|(todo, _)| todo == 0)
}

fn census_here() -> Vec<Entry> {
    let (textures, blocks, shipped) = roots();
    // The remade runway and decals (P10) are current recipes too.
    let mut recipes = mercs_texgen::recipes::committed().unwrap_or_default();
    recipes.extend(mercs_texgen::remade::remade().unwrap_or_default());
    census(
        textures.as_deref(),
        blocks.as_deref(),
        shipped.as_deref(),
        built(),
        &recipes,
    )
}

fn off(word: Option<&str>) -> bool {
    matches!(
        word.map(|w| w.trim().to_ascii_lowercase()).as_deref(),
        Some("off" | "0" | "no" | "false" | "none")
    )
}

/// **At the shell's start: level 1**, on a thread of its own, once a run
/// ([`LEVER`] `off` skips it).
pub fn at_shell_start() {
    static STARTED: AtomicBool = AtomicBool::new(false);
    if off(std::env::var(LEVER).ok().as_deref()) || STARTED.swap(true, Ordering::Relaxed) {
        return;
    }
    let spawned = std::thread::Builder::new()
        .name("texture cache prune".to_owned())
        .spawn(|| {
            let (textures, blocks, _) = roots();
            let entries = census_here();
            let outcome = prune(&entries, 1, false);
            println!(
                "texture caches: level 1 pruned at the shell's start (what nothing reads any more): {} files, {} bytes removed{}; kept sky/, the 1024 textures and every current recipe's ({} and {}; {}=off skips this)",
                outcome.removed,
                outcome.bytes,
                if outcome.failed > 0 {
                    format!(", {} would not go", outcome.failed)
                } else {
                    String::new()
                },
                textures.map_or("no texture cache".to_owned(), |p| p.display().to_string()),
                blocks.map_or("no block cache".to_owned(), |p| p.display().to_string()),
                LEVER
            );
        });
    if let Err(error) = spawned {
        println!("texture caches: no thread to prune on ({error})");
    }
}

/// **`mercs-client --prune-texture-caches <level> [--remove]`**: every file
/// of the two caches with its class, a tally, and what levels 1 to `level`
/// remove; nothing is removed without `remove`. Returns whether nothing
/// failed.
#[must_use]
pub fn run_console(level: u8, remove: bool) -> bool {
    let level = level.clamp(1, 3);
    let (textures, blocks, shipped) = roots();
    println!(
        "texture caches: the texture cache {}, the block cache {}, the shipped folder {} (never touched)",
        textures
            .as_ref()
            .map_or("(none)".to_owned(), |p| p.display().to_string()),
        blocks
            .as_ref()
            .map_or("(none)".to_owned(), |p| p.display().to_string()),
        shipped
            .as_ref()
            .map_or("(none)".to_owned(), |p| p.display().to_string()),
    );
    if let Some((todo, total)) = super::traced::still_to_build() {
        println!(
            "texture caches: the first-run build: {} of {total} traced maps still to build{}",
            todo,
            if todo > 0 {
                "; level 3 is held back until it has finished"
            } else {
                ""
            }
        );
    }
    let entries = census_here();
    println!("level\tcache\tkind\trecipe\tsize\tbytes\tpath");
    for entry in &entries {
        let class = match &entry.class {
            Class::Level(n) if *n <= level => format!("{n}"),
            Class::Level(n) => format!("{n} (not asked)"),
            Class::HeldBack => "3 (held back)".to_owned(),
            Class::Kept(why) => format!("keep ({why})"),
        };
        println!(
            "{class}\t{}\t{}\t{}\t{}\t{}\t{}",
            entry.cache,
            entry.kind,
            entry.recipe,
            entry.size,
            entry.bytes,
            entry.path.display()
        );
    }
    for ((class, cache), (files, bytes)) in tally(&entries) {
        println!("texture caches: {class}, {cache}: {files} files, {bytes} bytes");
    }
    let would = prune(&entries, level, true);
    println!(
        "texture caches: levels 1 to {level} {}: {} files, {} bytes",
        if remove {
            "to remove"
        } else {
            "would remove (a dry run: --remove removes them)"
        },
        would.removed,
        would.bytes
    );
    if !remove {
        return true;
    }
    let done = prune(&entries, level, false);
    println!(
        "texture caches: removed {} files, {} bytes{}",
        done.removed,
        done.bytes,
        if done.failed > 0 {
            format!("; {} would not go", done.failed)
        } else {
            String::new()
        }
    );
    done.failed == 0
}

#[cfg(test)]
mod tests {
    use super::*;
    use mercs_texgen::generate::Maps;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("mercs-prune-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn recipe(name: &str) -> Recipe {
        mercs_texgen::recipes::committed()
            .unwrap()
            .into_iter()
            .find(|r| r.names.iter().any(|n| n == name))
            .unwrap()
    }

    fn keep(cache: &Cache, recipe: &Recipe, size: u32) -> PathBuf {
        let n = mercs_texgen::cache::map_bytes(size);
        let maps = Maps {
            size,
            albedo: vec![1; n],
            normal: vec![2; n],
            orm: vec![3; n],
        };
        cache.store(recipe, &maps).unwrap();
        cache.path(recipe, size)
    }

    fn class_of<'a>(entries: &'a [Entry], path: &Path) -> &'a Class {
        &entries.iter().find(|e| e.path == path).unwrap().class
    }

    /// **P8's levels, from headers alone**: an older recipe is level 1, M8's
    /// darker variant and the window lever's twin level 2, a current recipe
    /// and its family variant level 3 (held back until the first-run build
    /// has finished); sky/, a 1024 texture, a partial write, a current block
    /// file and the shipped folder are never touched; an earlier layout's
    /// block file and a dead re-keyed note are level 1. The prune removes
    /// exactly its level's and below, and a dry run removes nothing.
    #[test]
    fn the_levels_are_p8s_and_the_kept_stay() {
        let dir = scratch("levels");
        let textures = dir.join("texture-cache");
        let blocks = dir.join("texture-cache-bc7");
        let shipped = dir.join("shipped");
        std::fs::create_dir_all(&blocks).unwrap();
        std::fs::create_dir_all(&shipped).unwrap();
        let cache = Cache::at(&textures);
        let recipes = mercs_texgen::recipes::committed().unwrap();
        let grass = recipe("GRASS00");
        let current = keep(&cache, &grass, 8);
        let mut older = grass.clone();
        older.seed ^= 0x5a5a;
        let stale = keep(&cache, &older, 8);
        let stale_1024 = keep(&cache, &older, KEPT_SIZE);
        let darker = keep(
            &cache,
            &variants::ground_variant_in(&grass, 1, Some(Tone::Darker)).unwrap(),
            8,
        );
        let family = keep(&cache, &variants::ground_variant(&grass, 1).unwrap(), 8);
        let windowed = recipes.iter().find(|r| r.windows.is_some()).unwrap();
        let mut off = windowed.clone();
        off.windows = None;
        let window_off = keep(&cache, &off, 8);
        // SPAICE1's P8 variant (paler) is now a lever's (P9: ice is darker).
        let ice = recipe("SPAICE1");
        let ice_paler = keep(
            &cache,
            &variants::ground_variant_in(&ice, 1, Some(Tone::Paler)).unwrap(),
            8,
        );
        let ice_darker = keep(&cache, &variants::ground_variant(&ice, 1).unwrap(), 8);
        let sky = textures.join("sky").join("layer.img");
        std::fs::create_dir_all(sky.parent().unwrap()).unwrap();
        std::fs::write(&sky, b"OMSKY...").unwrap();
        let partial = current.with_extension("partial-1");
        std::fs::write(&partial, b"half").unwrap();
        let mut layout2 = b"MBC7\0\0\0\x02".to_vec();
        layout2.extend_from_slice(&[0; 40]);
        let mut layout3 = b"MBC7\0\0\0\x03".to_vec();
        layout3.extend_from_slice(&[0; 40]);
        let old_blocks = blocks.join(format!("{}.bc7", "a".repeat(32)));
        let new_blocks = blocks.join(format!("{}.bc7", "b".repeat(32)));
        std::fs::write(&old_blocks, &layout2).unwrap();
        std::fs::write(&new_blocks, &layout3).unwrap();
        let dead_note = blocks.join(format!("{}.rekeyed", "c".repeat(32)));
        std::fs::write(&dead_note, "a".repeat(32)).unwrap();
        let live_note = blocks.join(format!("{}.rekeyed", "d".repeat(32)));
        std::fs::write(&live_note, "b".repeat(32)).unwrap();
        let in_shipped = shipped.join(format!("{}.bc7", "e".repeat(32)));
        std::fs::write(&in_shipped, &layout2).unwrap();

        let held = census(
            Some(&textures),
            Some(&blocks),
            Some(&shipped),
            false,
            &recipes,
        );
        assert_eq!(class_of(&held, &stale), &Class::Level(1));
        assert_eq!(class_of(&held, &darker), &Class::Level(2));
        assert_eq!(class_of(&held, &window_off), &Class::Level(2));
        assert_eq!(class_of(&held, &ice_paler), &Class::Level(2));
        assert_eq!(class_of(&held, &current), &Class::HeldBack);
        assert_eq!(class_of(&held, &family), &Class::HeldBack);
        assert_eq!(class_of(&held, &ice_darker), &Class::HeldBack);
        assert!(matches!(class_of(&held, &stale_1024), Class::Kept(_)));
        assert!(matches!(class_of(&held, &sky), Class::Kept(_)));
        assert!(matches!(class_of(&held, &partial), Class::Kept(_)));
        assert_eq!(class_of(&held, &old_blocks), &Class::Level(1));
        assert!(matches!(class_of(&held, &new_blocks), Class::Kept(_)));
        assert_eq!(class_of(&held, &dead_note), &Class::Level(1));
        assert!(matches!(class_of(&held, &live_note), Class::Kept(_)));
        assert!(held.iter().all(|e| e.path != in_shipped));
        // The shipped folder named as the block cache is never read.
        assert!(census(None, Some(&shipped), Some(&shipped), true, &recipes).is_empty());

        let built = census(
            Some(&textures),
            Some(&blocks),
            Some(&shipped),
            true,
            &recipes,
        );
        assert_eq!(class_of(&built, &current), &Class::Level(3));
        assert_eq!(class_of(&built, &ice_darker), &Class::Level(3));

        // A dry run removes nothing; level 1 removes level 1's alone.
        let would = prune(&held, 2, true);
        assert_eq!(would.removed, 6);
        assert!(stale.exists() && darker.exists());
        let done = prune(&held, 1, false);
        assert_eq!((done.removed, done.failed), (3, 0));
        assert!(!stale.exists() && !old_blocks.exists() && !dead_note.exists());
        for kept in [
            &current,
            &darker,
            &family,
            &window_off,
            &ice_paler,
            &ice_darker,
            &stale_1024,
            &sky,
            &partial,
            &new_blocks,
            &live_note,
            &in_shipped,
        ] {
            assert!(kept.exists(), "{}", kept.display());
        }
        // Held back stays held back at level 3.
        let again = census(
            Some(&textures),
            Some(&blocks),
            Some(&shipped),
            false,
            &recipes,
        );
        prune(&again, 3, false);
        assert!(current.exists() && family.exists() && !darker.exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_lever_turns_it_off() {
        assert!(off(Some("off")));
        assert!(off(Some("0")));
        assert!(!off(None));
        assert!(!off(Some("on")));
    }
}
