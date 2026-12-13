//! **The remade textures' cache** (task T4, [ADR 0047] decision 1): a
//! recipe's maps made once at a size and kept on the player's disk, so a
//! mission binds them without making them again.
//!
//! [ADR 0047]: ../../../docs/decisions/0047-remade-textures.md
//!
//! - **Where**: a per-user cache directory, never the repository:
//!   `%LOCALAPPDATA%\OpenMercs\texture-cache` on Windows,
//!   `$XDG_CACHE_HOME/openmercs/texture-cache` (or `~/.cache/...`)
//!   elsewhere; [`ROOT_ENV`] (`MERCS_TEXTURE_CACHE`) names another.
//! - **Keyed by the image, the size and the recipe**:
//!   `<pixel key>/<size>/<recipe digest>.maps`, as ADR 0047 has it.
//!   [`Recipe::digest`] hashes the generator's version and the parsed
//!   recipe, so a changed recipe or generator, or another size, misses and
//!   is made again; nothing stale is ever read. A digest that no recipe has
//!   any more is simply never asked for ([`Cache::prune`] removes it).
//! - **One file a texture**: a header (the magic, the size, the generator's
//!   version, the key and the digest, all checked on reading) and the three
//!   maps' bytes as [`generate`] makes them. Written to a temporary name and
//!   renamed, so a run cut short never leaves a file that reads.
//! - **Deterministic**: the generator gives the same bytes anywhere (ADR
//!   0047 decision 2), so the cache can be deleted and rebuilt at any time
//!   and nothing is lost.

use std::fs;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};

use crate::generate::{GenerateError, Maps, Original, generate_on};
use crate::key::TextureKey;
use crate::recipe::Recipe;

/// `MERCS_TEXTURE_CACHE=<directory>`: the cache's root in place of the
/// per-user one.
pub const ROOT_ENV: &str = "MERCS_TEXTURE_CACHE";

/// The file's first eight bytes.
const MAGIC: &[u8; 8] = b"OMTEXC01";
/// The header: the magic, the size and the generator's version (four bytes
/// each), the key and the digest.
const HEADER: usize = 8 + 4 + 4 + 32 + 32;

/// **What a kept file's header says** ([`Cache::header_of`]): the maps'
/// size, the generator's version that made them, the key of the original
/// and the digest of the recipe.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Header {
    pub size: u32,
    pub generator: u32,
    pub key: [u8; 32],
    pub digest: [u8; 32],
}

/// A cache directory.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cache {
    root: PathBuf,
}

/// Where a texture's maps came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    /// Read from the cache.
    Cached,
    /// Made by the generator, and written to the cache.
    Made,
    /// Made, but the cache could not take it (the reason was returned
    /// beside it): drawn this time, made again next time.
    MadeUnstored,
}

/// Why a texture's maps could not be had.
#[derive(Debug)]
pub enum CacheError {
    /// The generator refused the recipe.
    Generate(GenerateError),
}

impl std::fmt::Display for CacheError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            CacheError::Generate(error) => write!(f, "{error}"),
        }
    }
}

impl std::error::Error for CacheError {}

/// The per-user cache directory, or `None` where the environment names no
/// home. [`ROOT_ENV`] first.
#[must_use]
pub fn default_root() -> Option<PathBuf> {
    let var = |name: &str| {
        std::env::var_os(name)
            .filter(|value| !value.is_empty())
            .map(PathBuf::from)
    };
    if let Some(root) = var(ROOT_ENV) {
        return Some(root);
    }
    if cfg!(windows) {
        if let Some(local) = var("LOCALAPPDATA") {
            return Some(local.join("OpenMercs").join("texture-cache"));
        }
    } else if cfg!(target_os = "macos") {
        if let Some(home) = var("HOME") {
            return Some(
                home.join("Library")
                    .join("Caches")
                    .join("OpenMercs")
                    .join("texture-cache"),
            );
        }
    }
    if let Some(cache) = var("XDG_CACHE_HOME") {
        return Some(cache.join("openmercs").join("texture-cache"));
    }
    var("HOME").map(|home| home.join(".cache").join("openmercs").join("texture-cache"))
}

fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write as _;
    bytes.iter().fold(String::with_capacity(64), |mut s, b| {
        let _ = write!(s, "{b:02x}");
        s
    })
}

impl Cache {
    /// The cache at `root`, which need not exist yet.
    #[must_use]
    pub fn at(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    /// The per-user cache ([`default_root`]).
    #[must_use]
    pub fn user() -> Option<Self> {
        default_root().map(Self::at)
    }

    /// Its root directory.
    #[must_use]
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// The file `recipe`'s maps at `size` are kept in.
    #[must_use]
    pub fn path(&self, recipe: &Recipe, size: u32) -> PathBuf {
        self.root
            .join(recipe.texture_key().hex())
            .join(size.to_string())
            .join(format!("{}.maps", hex(&recipe.digest())))
    }

    /// Whether the cache holds `recipe`'s maps at `size` (a file of the
    /// right length at the right place; [`Cache::load`] checks the rest).
    #[must_use]
    pub fn holds(&self, recipe: &Recipe, size: u32) -> bool {
        fs::metadata(self.path(recipe, size))
            .is_ok_and(|m| m.len() == (HEADER + 3 * map_bytes(size)) as u64)
    }

    /// `recipe`'s maps at `size` from the cache, or `None` when it does not
    /// hold them, or holds a file that is not them (a wrong header or
    /// length), which is then left for [`Cache::store`] to replace.
    #[must_use]
    pub fn load(&self, recipe: &Recipe, size: u32) -> Option<Maps> {
        let mut file = fs::File::open(self.path(recipe, size)).ok()?;
        let n = map_bytes(size);
        if file.metadata().ok()?.len() != (HEADER + 3 * n) as u64 {
            return None;
        }
        let mut header = [0u8; HEADER];
        file.read_exact(&mut header).ok()?;
        if header != self.header(recipe, size) {
            return None;
        }
        let mut read = || {
            let mut map = vec![0u8; n];
            file.read_exact(&mut map).ok().map(|()| map)
        };
        let albedo = read()?;
        let normal = read()?;
        let orm = read()?;
        Some(Maps {
            size,
            albedo,
            normal,
            orm,
        })
    }

    /// **A kept file's header** (P9, the old caches' prune): its size, the
    /// generator's version, the original's key and the recipe's digest, read
    /// from the file's first bytes alone; `None` for a file that is not a
    /// cache file (another magic, too short). Nothing is checked against a
    /// recipe and nothing is written.
    #[must_use]
    pub fn header_of(path: &Path) -> Option<Header> {
        let mut bytes = [0u8; HEADER];
        fs::File::open(path).ok()?.read_exact(&mut bytes).ok()?;
        if &bytes[..8] != MAGIC {
            return None;
        }
        let word =
            |at: usize| u32::from_le_bytes(bytes[at..at + 4].try_into().expect("four bytes"));
        let mut key = [0u8; 32];
        key.copy_from_slice(&bytes[16..48]);
        let mut digest = [0u8; 32];
        digest.copy_from_slice(&bytes[48..80]);
        Some(Header {
            size: word(8),
            generator: word(12),
            key,
            digest,
        })
    }

    fn header(&self, recipe: &Recipe, size: u32) -> [u8; HEADER] {
        let mut header = [0u8; HEADER];
        header[..8].copy_from_slice(MAGIC);
        header[8..12].copy_from_slice(&size.to_le_bytes());
        header[12..16].copy_from_slice(&crate::GENERATOR_VERSION.to_le_bytes());
        header[16..48].copy_from_slice(&recipe.texture_key().0);
        header[48..80].copy_from_slice(&recipe.digest());
        header
    }

    /// Keep `maps`, `recipe`'s at their size: written beside its place and
    /// renamed into it.
    ///
    /// # Errors
    ///
    /// The directory or the file cannot be written.
    pub fn store(&self, recipe: &Recipe, maps: &Maps) -> io::Result<()> {
        let n = map_bytes(maps.size);
        if [&maps.albedo, &maps.normal, &maps.orm]
            .iter()
            .any(|m| m.len() != n)
        {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "the maps are not their size",
            ));
        }
        let path = self.path(recipe, maps.size);
        let dir = path.parent().expect("a cache path has a directory");
        fs::create_dir_all(dir)?;
        let partial = path.with_extension(format!("partial-{}", std::process::id()));
        let written = (|| {
            let mut file = io::BufWriter::new(fs::File::create(&partial)?);
            file.write_all(&self.header(recipe, maps.size))?;
            file.write_all(&maps.albedo)?;
            file.write_all(&maps.normal)?;
            file.write_all(&maps.orm)?;
            file.into_inner()
                .map_err(io::IntoInnerError::into_error)?
                .sync_all()
        })();
        if let Err(error) = written.and_then(|()| fs::rename(&partial, &path)) {
            let _ = fs::remove_file(&partial);
            return Err(error);
        }
        Ok(())
    }

    /// **`recipe`'s maps at `size`**: from the cache when it holds them,
    /// made on `threads` threads and kept otherwise. A cache that cannot be
    /// written is not an error: the maps are returned with
    /// [`Source::MadeUnstored`] and the reason.
    ///
    /// # Errors
    ///
    /// The generator refused the recipe (a wrong size, or a recipe that
    /// needs its original and was given none or another).
    pub fn get(
        &self,
        recipe: &Recipe,
        size: u32,
        original: Option<Original>,
        threads: usize,
    ) -> Result<(Maps, Source, Option<io::Error>), CacheError> {
        if let Some(maps) = self.load(recipe, size) {
            return Ok((maps, Source::Cached, None));
        }
        let maps = generate_on(recipe, size, original, threads).map_err(CacheError::Generate)?;
        Ok(match self.store(recipe, &maps) {
            Ok(()) => (maps, Source::Made, None),
            Err(error) => (maps, Source::MadeUnstored, Some(error)),
        })
    }

    /// **Remove every file no recipe of `recipes` would read**: a digest
    /// that is no recipe's any more, a size not in `sizes`, a partial
    /// write. Returns the files and bytes removed.
    ///
    /// # Errors
    ///
    /// The root cannot be listed.
    pub fn prune(&self, recipes: &[Recipe], sizes: &[u32]) -> io::Result<(usize, u64)> {
        let wanted: std::collections::BTreeSet<PathBuf> = recipes
            .iter()
            .flat_map(|r| sizes.iter().map(move |&s| self.path(r, s)))
            .collect();
        let mut removed = (0, 0);
        if !self.root.is_dir() {
            return Ok(removed);
        }
        let mut stack = vec![self.root.clone()];
        while let Some(dir) = stack.pop() {
            for entry in fs::read_dir(&dir)? {
                let entry = entry?;
                let path = entry.path();
                let kind = entry.file_type()?;
                if kind.is_dir() {
                    stack.push(path);
                } else if kind.is_file() && !wanted.contains(&path) {
                    let len = entry.metadata().map_or(0, |m| m.len());
                    if fs::remove_file(&path).is_ok() {
                        removed.0 += 1;
                        removed.1 += len;
                    }
                }
            }
        }
        Ok(removed)
    }

    /// The files under the root and their bytes.
    #[must_use]
    pub fn usage(&self) -> (usize, u64) {
        let mut total = (0, 0);
        let mut stack = vec![self.root.clone()];
        while let Some(dir) = stack.pop() {
            let Ok(entries) = fs::read_dir(&dir) else {
                continue;
            };
            for entry in entries.flatten() {
                match entry.file_type() {
                    Ok(kind) if kind.is_dir() => stack.push(entry.path()),
                    Ok(kind) if kind.is_file() => {
                        total.0 += 1;
                        total.1 += entry.metadata().map_or(0, |m| m.len());
                    }
                    _ => {}
                }
            }
        }
        total
    }
}

/// One map's bytes at `size`.
#[must_use]
pub fn map_bytes(size: u32) -> usize {
    size as usize * size as usize * 4
}

/// The committed recipes by the key of the original each remakes.
///
/// # Errors
///
/// A committed recipe does not parse; the tests catch that first.
pub fn recipes_by_key()
-> Result<std::collections::HashMap<TextureKey, Recipe>, crate::recipe::RecipeError> {
    Ok(crate::recipes::committed()?
        .into_iter()
        .map(|recipe| (recipe.texture_key(), recipe))
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A fresh directory under the target's temporary space.
    fn scratch(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("mercs-texgen-cache-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        dir
    }

    /// A committed recipe that needs no original.
    fn free_recipe() -> Recipe {
        crate::recipes::committed()
            .unwrap()
            .into_iter()
            .find(|r| r.family == "ground")
            .expect("a ground recipe")
    }

    /// **A miss makes and keeps; a hit reads the same bytes back; another
    /// size or a changed recipe misses.**
    #[test]
    fn a_texture_is_made_once_and_read_back_byte_for_byte() {
        let dir = scratch("roundtrip");
        let cache = Cache::at(&dir);
        let recipe = free_recipe();
        assert!(!cache.holds(&recipe, 32));
        let (made, source, error) = cache.get(&recipe, 32, None, 2).unwrap();
        assert_eq!(source, Source::Made);
        assert!(error.is_none());
        assert!(cache.holds(&recipe, 32));
        let (read, source, _) = cache.get(&recipe, 32, None, 2).unwrap();
        assert_eq!(source, Source::Cached);
        assert_eq!(read, made);
        assert_eq!(made, crate::generate_on(&recipe, 32, None, 1).unwrap());
        // Another size is another file.
        assert!(!cache.holds(&recipe, 16));
        // A recipe that means something else misses.
        let mut changed = recipe.clone();
        changed.seed ^= 1;
        assert_ne!(cache.path(&changed, 32), cache.path(&recipe, 32));
        assert!(cache.load(&changed, 32).is_none());
        let _ = fs::remove_dir_all(&dir);
    }

    /// **A file that is not the maps is never read as them**: a truncated
    /// one, and one whose header names another digest.
    #[test]
    fn a_damaged_or_foreign_file_misses() {
        let dir = scratch("damaged");
        let cache = Cache::at(&dir);
        let recipe = free_recipe();
        cache.get(&recipe, 16, None, 1).unwrap();
        let path = cache.path(&recipe, 16);
        let bytes = fs::read(&path).unwrap();
        fs::write(&path, &bytes[..bytes.len() - 1]).unwrap();
        assert!(cache.load(&recipe, 16).is_none());
        let mut foreign = bytes.clone();
        foreign[60] ^= 0xFF;
        fs::write(&path, &foreign).unwrap();
        assert!(cache.load(&recipe, 16).is_none());
        // `get` makes it again over the bad file.
        let (_, source, _) = cache.get(&recipe, 16, None, 1).unwrap();
        assert_eq!(source, Source::Made);
        assert_eq!(fs::read(&path).unwrap(), bytes);
        let _ = fs::remove_dir_all(&dir);
    }

    /// **Pruning keeps what a recipe reads and removes the rest.**
    #[test]
    fn pruning_removes_what_no_recipe_reads() {
        let dir = scratch("prune");
        let cache = Cache::at(&dir);
        let recipe = free_recipe();
        cache.get(&recipe, 16, None, 1).unwrap();
        cache.get(&recipe, 8, None, 1).unwrap();
        let stray = dir.join("stray.partial-1");
        fs::write(&stray, b"x").unwrap();
        let (files, _) = cache.prune(std::slice::from_ref(&recipe), &[16]).unwrap();
        assert_eq!(files, 2);
        assert!(cache.holds(&recipe, 16));
        assert!(!cache.holds(&recipe, 8));
        assert!(!stray.exists());
        assert_eq!(cache.usage().0, 1);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn every_committed_recipe_has_its_own_key() {
        let by_key = recipes_by_key().unwrap();
        assert_eq!(by_key.len(), crate::recipes::COMMITTED.len());
    }
}
