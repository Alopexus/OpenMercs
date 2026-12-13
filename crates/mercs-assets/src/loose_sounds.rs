//! Sounds that are not in the archive: the `keating` directory beside it.
//!
//! **The archive is not the whole `SNDS` namespace.** The module scans a
//! directory called `keating` for `*.sfl` and registers every file it finds
//! under its own stem, and a sound named by a mission table resolves against
//! that registry as readily as against the archive's symbols. Nothing in this
//! project knew, and the consequence was audible: the training contract's
//! instructor speaks nine lines and every one of them is a loose file, so he
//! was silent while the computer's own `gene*` lines — which *are* in the
//! archive — played normally. The owner reported exactly that split on the
//! third campaign flight.
//!
//! What the module does, `0x10043284`:
//!
//! ```text
//! sprintf(dir, "%s\\*.sfl", "keating"); FindFirstFileA(dir, &find)
//!   -> on failure, the CD letter from 0x1004F180 and "%c:\\%s\\*.sfl"
//! for each match: 0x100431A0(name, create = 1)      /* the name table */
//! then dir = "keating" or "<letter>:\\keating"      /* kept for opens */
//! ```
//!
//! and `0x100433D2(name)` appends `.sfl`, looks the stem up in that table
//! (`0x100431A0(name, create = 0)`, a 101-bucket chain hashed by the name
//! folded with `or 0x20`, compared with `stricmp`), and opens
//! `<dir>\<name>.sfl` through the middleware. The objective's own announcer
//! `0x10040FBE` calls it for the success name at `record + 0x89` and the
//! failure name at `record + 0x99` and hands the committer the archive
//! identifier, the words and **the loose handle together** — so a line has
//! two places it can come from and the committer plays whichever resolved.
//!
//! **The identifiers stay dead.** `docs/formats/bwd-mtbl.md` reads the
//! co-stored `i16` as never consulted and the name as what runs; that is
//! unchanged. What it also said — that a reader must gate on the identifier
//! because a name matching no symbol resolves to nothing — is the half this
//! corrects: a name matching no *archive* symbol may still match a file.
//!
//! # Identifiers here
//!
//! A loose sound is given a synthetic `SNDS` identifier at
//! [`LOOSE_SOUND_BASE`] plus its position in the registry, so that everything
//! downstream — the runtime's spoken lines, the policy table, the client's
//! voice channel — carries one kind of value. The base sits far above the
//! archive's 715 resources and above the policy array's `0x4B0` window, so a
//! loose sound reads as *undescribed*: default priority, no concurrency
//! limit, the default rate. That is what the original gives it too, since its
//! descriptor table is keyed by archive identifier and a loose file has none.
//!
//! The order is the registry's, which is sorted by name, so the same
//! identifier means the same file in the simulation and in the client
//! without either telling the other.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

/// The directory the module scans, beside the archive.
pub const SOUND_DIRECTORY: &str = "keating";

/// The extension it scans for.
pub const SOUND_EXTENSION: &str = "sfl";

/// The first synthetic identifier a loose sound takes.
///
/// Clear of the archive's `SNDS` identifiers — 715 in the shipped container —
/// and of [`mercs_sim::audio::POLICY_SLOTS`], so a loose sound is undescribed
/// at the policy table rather than colliding with a described one.
pub const LOOSE_SOUND_BASE: i32 = 0x1000;

/// Override for the directory the registry is built from, for a run whose
/// archive is somewhere the sounds are not.
pub const DIRECTORY_ENV: &str = "MERCS_LOOSE_SOUNDS";

/// One loose sound: the stem it is named by, upper-cased, and its file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LooseSound {
    pub name: String,
    pub path: PathBuf,
}

/// Every loose sound beside one archive, in name order.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Registry {
    sounds: Vec<LooseSound>,
}

impl Registry {
    /// Scan `directory` for `*.sfl` and register each file under its stem.
    ///
    /// A directory that does not exist gives an empty registry rather than an
    /// error: the loose sounds are an optional part of an installation, and a
    /// mission whose tables name none is unaffected by their absence.
    #[must_use]
    pub fn scan(directory: &Path) -> Self {
        let Ok(entries) = std::fs::read_dir(directory) else {
            return Self::default();
        };
        let mut sounds: Vec<LooseSound> = entries
            .flatten()
            .filter(|entry| {
                entry
                    .path()
                    .extension()
                    .is_some_and(|ext| ext.eq_ignore_ascii_case(SOUND_EXTENSION))
            })
            .filter_map(|entry| {
                let path = entry.path();
                let name = path.file_stem()?.to_str()?.to_ascii_uppercase();
                Some(LooseSound { name, path })
            })
            .collect();
        // **Sorted, because the order is the identifier.** A directory walk's
        // order is the filesystem's and two runs of the same installation must
        // agree, or a saved career's sound would name a different line.
        sounds.sort_by(|a, b| a.name.cmp(&b.name));
        sounds.dedup_by(|a, b| a.name == b.name);
        Self { sounds }
    }

    /// The registry beside an archive file: `<archive's directory>/keating`.
    ///
    /// **Whatever the folder's case.** The Titanium install names it
    /// `KEATING`, and the module found it through Windows, which ignores
    /// case; on a filesystem that does not (Linux), joining `keating` found
    /// nothing and the instructor was silent. The first entry whose name
    /// matches ignoring case is taken, as `install::check` does for the
    /// other loose files.
    #[must_use]
    pub fn beside_archive(archive: &Path) -> Self {
        let Some(parent) = archive.parent() else {
            return Self::default();
        };
        let exact = parent.join(SOUND_DIRECTORY);
        if exact.is_dir() {
            return Self::scan(&exact);
        }
        let found = std::fs::read_dir(parent).ok().and_then(|entries| {
            entries.flatten().map(|entry| entry.path()).find(|path| {
                path.is_dir()
                    && path
                        .file_name()
                        .and_then(|name| name.to_str())
                        .is_some_and(|name| name.eq_ignore_ascii_case(SOUND_DIRECTORY))
            })
        });
        found.map_or_else(Self::default, |directory| Self::scan(&directory))
    }

    /// The identifier a name resolves to, or `None`.
    ///
    /// Case-insensitive, as the module's own `stricmp` walk is and as the
    /// archive stores these names in lower case against upper-case symbols.
    #[must_use]
    pub fn resolve(&self, name: &str) -> Option<i32> {
        let wanted = name.trim_end_matches('\0');
        self.sounds
            .iter()
            .position(|sound| sound.name.eq_ignore_ascii_case(wanted))
            .and_then(|index| i32::try_from(index).ok())
            .map(|index| LOOSE_SOUND_BASE + index)
    }

    /// The file a synthetic identifier names.
    #[must_use]
    pub fn file(&self, resource: i32) -> Option<&LooseSound> {
        let index = usize::try_from(resource.checked_sub(LOOSE_SOUND_BASE)?).ok()?;
        self.sounds.get(index)
    }

    /// Every sound, in identifier order.
    #[must_use]
    pub fn sounds(&self) -> &[LooseSound] {
        &self.sounds
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.sounds.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.sounds.is_empty()
    }
}

/// Whether an identifier is a loose sound's rather than an archive resource's.
#[must_use]
pub fn is_loose(resource: i32) -> bool {
    resource >= LOOSE_SOUND_BASE
}

static REGISTRY: OnceLock<Registry> = OnceLock::new();

/// The process's registry, scanned once.
///
/// **Found from the archive rather than passed down**, which is a host choice
/// and is why it is a `OnceLock` rather than an argument: the assembler takes
/// an archive's *bytes* and every caller that has the bytes also set
/// `MERCS_PRJ` to get them, so threading a path through six signatures would
/// add a parameter that is always the same value. `MERCS_LOOSE_SOUNDS` names
/// the directory outright for a run whose sounds are not beside its archive,
/// and [`install`] sets it explicitly for a caller that would rather say.
pub fn registry() -> &'static Registry {
    REGISTRY.get_or_init(|| {
        if let Some(directory) = std::env::var_os(DIRECTORY_ENV) {
            return Registry::scan(Path::new(&directory));
        }
        match std::env::var_os("MERCS_PRJ") {
            Some(archive) => Registry::beside_archive(Path::new(&archive)),
            None => Registry::default(),
        }
    })
}

/// Install a registry before anything asks for one.
///
/// Returns whether this call was the one that set it; a later call is ignored,
/// because an identifier that has already been handed out cannot be re-pointed.
pub fn install(registry: Registry) -> bool {
    REGISTRY.set(registry).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The identifiers are the registry's order, and the order is the names'.
    #[test]
    fn names_resolve_to_identifiers_above_the_archive() {
        let registry = Registry {
            sounds: vec![
                LooseSound {
                    name: "TRA1001S".into(),
                    path: PathBuf::from("keating/TRA1001S.SFL"),
                },
                LooseSound {
                    name: "TRA1002S".into(),
                    path: PathBuf::from("keating/TRA1002S.SFL"),
                },
            ],
        };
        assert_eq!(registry.resolve("tra1001s"), Some(LOOSE_SOUND_BASE));
        assert_eq!(registry.resolve("TRA1002S"), Some(LOOSE_SOUND_BASE + 1));
        assert_eq!(registry.resolve("gene001s"), None);
        assert_eq!(
            registry.file(LOOSE_SOUND_BASE + 1).map(|s| s.name.as_str()),
            Some("TRA1002S")
        );
        assert_eq!(registry.file(LOOSE_SOUND_BASE + 2), None);
        assert_eq!(registry.file(99), None);
        assert!(is_loose(LOOSE_SOUND_BASE));
        assert!(!is_loose(715));
    }

    /// A missing directory is an installation without the loose sounds, not a
    /// fault: every mission whose tables name none plays exactly as before.
    #[test]
    fn a_missing_directory_gives_an_empty_registry() {
        let registry = Registry::scan(Path::new("no-such-directory-here"));
        assert!(registry.is_empty());
        assert_eq!(registry.resolve("tra1001s"), None);
    }

    /// The install names the folder `KEATING`; it is found beside the archive
    /// on a filesystem that minds case as well as on one that does not.
    #[test]
    fn the_folder_is_found_beside_the_archive_whatever_its_case() {
        let install =
            std::env::temp_dir().join(format!("mercs-loose-sounds-case-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&install);
        std::fs::create_dir_all(install.join("KEATING")).unwrap();
        std::fs::write(install.join("KEATING").join("TRA1001S.SFL"), b"").unwrap();
        std::fs::write(install.join("KEATING").join("readme.txt"), b"").unwrap();
        let registry = Registry::beside_archive(&install.join("MW2.PRJ"));
        let _ = std::fs::remove_dir_all(&install);
        assert_eq!(registry.len(), 1);
        assert_eq!(registry.resolve("tra1001s"), Some(LOOSE_SOUND_BASE));
    }
}
