//! **The props' per-user cache** (D3, [ADR 0050](../../../docs/decisions/0050-world-dressing.md)
//! section 3): a biome's package built once on the player's machine and
//! read from then on, as T4's remade textures are; never the repository.
//!
//! - **Where**: `%LOCALAPPDATA%\OpenMercs\dressing-cache` on Windows,
//!   `$XDG_CACHE_HOME/openmercs/dressing-cache` (or `~/.cache/...`)
//!   elsewhere; [`ROOT_ENV`] (`MERCS_DRESSING_CACHE`) names another.
//! - **Keyed by everything that makes the bytes**: the package's format,
//!   [`GENERATOR_VERSION`], the library seed and the maps' sizes name a
//!   folder, and the biome a folder in it:
//!   `p2-g8-s0-512-1024-2048/desert/`. A changed generator, format or size
//!   misses and is built again; nothing stale is ever read.
//! - **Whole or absent**: a package is written into a temporary folder
//!   beside its place and renamed into it, so a run cut short leaves
//!   nothing that reads, and two processes building the same biome at once
//!   keep the first.
//! - **Deterministic**: the library gives the same bytes anywhere it is
//!   built (D1), so the cache can be deleted at any time and nothing is
//!   lost but the time to build it again.

use std::path::{Path, PathBuf};
use std::time::Instant;

use crate::biome::Biome;
use crate::package::{self, FORMAT, IMPOSTOR, Sizes};
use crate::props::{Form, GENERATOR_VERSION, Material};

/// `MERCS_DRESSING_CACHE=<directory>`: the cache's root in place of the
/// per-user one.
pub const ROOT_ENV: &str = "MERCS_DRESSING_CACHE";

/// The manifest every whole package holds; written last.
const MANIFEST: &str = "dressing.json";

/// The city's street trees' folder name ([`Cache::ensure_city`]).
// "-2": six crowns since 2026-10-28 (three before), so a cache built
// with the three is not read as the six.
pub const CITY_TREES: &str = "city-trees-2";

/// The desert city's succulents' folder name ([`Cache::ensure_succulents`],
/// ADR 0180 as amended): beside the city trees', in the same form's folder.
pub const CITY_SUCCULENTS: &str = "city-succulents-1";

/// The training maps' take R's folder name ([`Cache::ensure_training`],
/// [`crate::training`]): beside the biomes', in the same form's folder.
pub const TRAINING: &str = "training-r-1";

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
            return Some(local.join("OpenMercs").join("dressing-cache"));
        }
    } else if cfg!(target_os = "macos")
        && let Some(home) = var("HOME")
    {
        return Some(
            home.join("Library")
                .join("Caches")
                .join("OpenMercs")
                .join("dressing-cache"),
        );
    }
    if let Some(cache) = var("XDG_CACHE_HOME") {
        return Some(cache.join("openmercs").join("dressing-cache"));
    }
    var("HOME").map(|home| home.join(".cache").join("openmercs").join("dressing-cache"))
}

/// Where a biome's package came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    /// Read from the cache.
    Cached,
    /// Built, and written to the cache.
    Built,
}

/// A cache directory.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cache {
    root: PathBuf,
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

    #[must_use]
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// The folder a biome's package lives in.
    #[must_use]
    pub fn folder(&self, biome: Biome, library_seed: u64, sizes: Sizes) -> PathBuf {
        self.folder_form(biome, library_seed, sizes, Form::Legacy)
    }

    /// The folder a biome's package in `form` lives in: the legacy form's
    /// is the reviewed one, a nested form's takes its tag (N10).
    #[must_use]
    pub fn folder_form(
        &self,
        biome: Biome,
        library_seed: u64,
        sizes: Sizes,
        form: Form,
    ) -> PathBuf {
        let format = FORMAT.rsplit('/').next().unwrap_or("0");
        let tag = form.tag().map(|t| format!("-{t}")).unwrap_or_default();
        self.root
            .join(format!(
                "p{format}-g{GENERATOR_VERSION}-s{library_seed}-{}-{}-{}{tag}",
                sizes.bark, sizes.rock, sizes.foliage
            ))
            .join(biome.name())
    }

    /// Whether the cache holds the biome's whole package.
    #[must_use]
    pub fn holds(&self, biome: Biome, library_seed: u64, sizes: Sizes) -> bool {
        self.folder(biome, library_seed, sizes)
            .join(MANIFEST)
            .is_file()
    }

    /// **The biome's package, built when the cache lacks it**: its folder,
    /// where it came from, and the seconds it took.
    ///
    /// # Errors
    ///
    /// The reason, when the package can be neither found nor written.
    pub fn ensure(
        &self,
        biome: Biome,
        library_seed: u64,
        sizes: Sizes,
    ) -> Result<(PathBuf, Source, f64), String> {
        self.ensure_form(biome, library_seed, sizes, Form::Legacy)
    }

    /// [`Cache::ensure`] for a package in `form` (N10).
    ///
    /// # Errors
    ///
    /// The reason, when the package can be neither found nor written.
    pub fn ensure_form(
        &self,
        biome: Biome,
        library_seed: u64,
        sizes: Sizes,
        form: Form,
    ) -> Result<(PathBuf, Source, f64), String> {
        let folder = self.folder_form(biome, library_seed, sizes, form);
        self.ensure_at(folder, biome.name(), || {
            package::build_form(library_seed, biome, sizes, form)
        })
    }

    /// **The city's street trees' package** ([`package::build_city`]),
    /// beside the biomes' in the same form's folder, as `city-trees`.
    ///
    /// # Errors
    ///
    /// As [`Cache::ensure_form`].
    pub fn ensure_city(
        &self,
        library_seed: u64,
        sizes: Sizes,
        form: Form,
    ) -> Result<(PathBuf, Source, f64), String> {
        let biomes = self.folder_form(Biome::Grassland, library_seed, sizes, form);
        let folder = biomes
            .parent()
            .ok_or("the cache folder has no parent")?
            .join(CITY_TREES);
        self.ensure_at(folder, CITY_TREES, || {
            package::build_city(library_seed, sizes, form)
        })
    }

    /// **The desert city's succulents' package** ([`package::build_succulents`]),
    /// beside the city trees' in the same form's folder, as `city-succulents`.
    ///
    /// # Errors
    ///
    /// As [`Cache::ensure_form`].
    pub fn ensure_succulents(
        &self,
        library_seed: u64,
        sizes: Sizes,
        form: Form,
    ) -> Result<(PathBuf, Source, f64), String> {
        let biomes = self.folder_form(Biome::Grassland, library_seed, sizes, form);
        let folder = biomes
            .parent()
            .ok_or("the cache folder has no parent")?
            .join(CITY_SUCCULENTS);
        self.ensure_at(folder, CITY_SUCCULENTS, || {
            package::build_succulents(library_seed, form)
        })
    }

    /// **The training maps' take R's package** ([`package::build_training`]),
    /// beside the biomes' in the same form's folder, as [`TRAINING`].
    ///
    /// # Errors
    ///
    /// As [`Cache::ensure_form`].
    pub fn ensure_training(
        &self,
        library_seed: u64,
        sizes: Sizes,
        form: Form,
    ) -> Result<(PathBuf, Source, f64), String> {
        let biomes = self.folder_form(Biome::Rock, library_seed, sizes, form);
        let folder = biomes
            .parent()
            .ok_or("the cache folder has no parent")?
            .join(TRAINING);
        self.ensure_at(folder, TRAINING, || {
            package::build_training(library_seed, sizes, form)
        })
    }

    /// A package in `folder`, read if there or built by `build` and moved
    /// in whole (`name` its part folder's stem).
    fn ensure_at(
        &self,
        folder: PathBuf,
        name: &str,
        build: impl FnOnce() -> package::Library,
    ) -> Result<(PathBuf, Source, f64), String> {
        let started = Instant::now();
        if folder.join(MANIFEST).is_file() {
            return Ok((folder, Source::Cached, started.elapsed().as_secs_f64()));
        }
        let parent = folder.parent().ok_or("the cache folder has no parent")?;
        std::fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.subsec_nanos());
        let part = parent.join(format!("{name}.part-{}-{nanos}", std::process::id()));
        let library = build();
        library.write(&part)?;
        match std::fs::rename(&part, &folder) {
            Ok(()) => {}
            // Another process put it there first: keep its copy.
            Err(_) if folder.join(MANIFEST).is_file() => {
                let _ = std::fs::remove_dir_all(&part);
            }
            Err(error) => {
                let _ = std::fs::remove_dir_all(&part);
                return Err(format!("{}: {error}", folder.display()));
            }
        }
        Ok((folder, Source::Built, started.elapsed().as_secs_f64()))
    }

    /// Bytes and files under the root.
    #[must_use]
    pub fn usage(&self) -> (usize, u64) {
        fn walk(dir: &Path, files: &mut usize, bytes: &mut u64) {
            let Ok(entries) = std::fs::read_dir(dir) else {
                return;
            };
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_dir() {
                    walk(&path, files, bytes);
                } else if let Ok(meta) = entry.metadata() {
                    *files += 1;
                    *bytes += meta.len();
                }
            }
        }
        let (mut files, mut bytes) = (0, 0);
        walk(&self.root, &mut files, &mut bytes);
        (files, bytes)
    }
}

/// One material's three maps, decoded: albedo, normal and ORM, RGBA8
/// row-major from the top.
#[derive(Debug, Clone, PartialEq)]
pub struct LoadedMaps {
    /// `bark`, `rock`, `foliage` or `impostor`.
    pub name: String,
    pub width: u32,
    pub height: u32,
    pub albedo: Vec<[u8; 4]>,
    pub normal: Vec<[u8; 4]>,
    pub orm: Vec<[u8; 4]>,
}

/// **A package, read back**: its `props.glb`, its four materials' maps and
/// its manifest.
#[derive(Debug, Clone)]
pub struct Loaded {
    pub glb: Vec<u8>,
    pub materials: Vec<LoadedMaps>,
    pub manifest: serde_json::Value,
}

/// The material names a package carries maps for, in the order a client
/// numbers them.
#[must_use]
pub fn material_names() -> [&'static str; 4] {
    [
        Material::Bark.name(),
        Material::Rock.name(),
        Material::Foliage.name(),
        IMPOSTOR,
    ]
}

/// **Read a package** a [`Cache::ensure`] or `mercs-dressing build` wrote.
///
/// # Errors
///
/// The file and the reason when a file is missing or does not decode.
pub fn load(folder: &Path) -> Result<Loaded, String> {
    let read = |name: &str| {
        std::fs::read(folder.join(name))
            .map_err(|e| format!("{}: {e}", folder.join(name).display()))
    };
    let manifest: serde_json::Value =
        serde_json::from_slice(&read(MANIFEST)?).map_err(|e| format!("{MANIFEST}: {e}"))?;
    if manifest["format"] != FORMAT {
        return Err(format!(
            "{MANIFEST}: format {} where {FORMAT} is read",
            manifest["format"]
        ));
    }
    let glb = read("props.glb")?;
    let mut materials = Vec::with_capacity(4);
    for name in material_names() {
        let map = |kind: &str| -> Result<(u32, u32, Vec<[u8; 4]>), String> {
            let file = format!("{name}_{kind}.png");
            package::read_png(&read(&file)?).map_err(|e| format!("{file}: {e}"))
        };
        let (width, height, albedo) = map("albedo")?;
        let (nw, nh, normal) = map("normal")?;
        let (ow, oh, orm) = map("orm")?;
        if (nw, nh) != (width, height) || (ow, oh) != (width, height) {
            return Err(format!("{name}: its maps differ in size"));
        }
        materials.push(LoadedMaps {
            name: name.to_owned(),
            width,
            height,
            albedo,
            normal,
            orm,
        });
    }
    Ok(Loaded {
        glb,
        materials,
        manifest,
    })
}
