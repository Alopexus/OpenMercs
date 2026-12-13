//! Named save slots under one directory, as
//! [ADR 0020](../../../docs/decisions/0020-the-campaign-crate-and-its-save.md)
//! places them: the user's data directory with `MERCS_SAVES` overriding, an
//! autosave slot the settlement writes, a save taken after a career is
//! created and on demand from any screen between contracts, never inside a
//! mission and never with a result pending.
//!
//! The file is `mercs_campaign::save`'s container; this module only names
//! and lists the files. It does not read the environment: the client picks
//! the root and hands it in.

use mercs_campaign::career::Mode;
use mercs_campaign::save::{self, SaveError, SaveFile};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// The slot the settlement writes without being asked.
pub const AUTOSAVE: &str = "autosave";

/// The file extension a slot is stored under.
pub const EXTENSION: &str = "mercs";

/// The slots' directory.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SaveStore {
    root: PathBuf,
    addons: Option<String>,
}

/// What a slot's file says about the career in it, read without loading
/// the whole file into a shell.
#[derive(Debug, Clone, PartialEq)]
pub struct SlotSummary {
    pub slot: String,
    pub path: PathBuf,
    pub unit_name: String,
    pub mode: Mode,
    pub balance: i32,
    /// The definition the career is on, and its year, when a contract is
    /// stored.
    pub definition: Option<String>,
    pub campaign_year: Option<i32>,
    pub mechs: usize,
    pub crew: usize,
    pub modified: Option<SystemTime>,
}

/// Why a slot could not be read.
#[derive(Debug)]
pub enum LoadError {
    Io(std::io::Error),
    Save(SaveError),
}

impl std::fmt::Display for LoadError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Io(error) => write!(f, "{error}"),
            Self::Save(error) => write!(f, "{error:?}"),
        }
    }
}

impl SaveStore {
    /// A store at this directory, created on the first save.
    #[must_use]
    pub fn new(root: PathBuf) -> Self {
        Self { root, addons: None }
    }

    /// The client supplies its validated launch snapshot. Preserve the existing
    /// save envelope and keep vanilla bytes identical.
    #[must_use]
    pub fn with_addons(mut self, pin: Option<String>) -> Self {
        self.addons = pin;
        self
    }

    fn check_pin(&self, file: &SaveFile) -> std::io::Result<()> {
        let mut pins = file.unknown.iter().filter(|chunk| chunk.tag == *b"ADON");
        let pin = pins.next().map(|c| c.body.as_slice());
        if pins.next().is_some() || pin != self.addons.as_deref().map(str::as_bytes) {
            let needed = pin
                .and_then(|p| std::str::from_utf8(p).ok())
                .unwrap_or("vanilla (disable ADDONS)");
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                format!(
                    "Restore the career's ADDONS profile before opening or replacing this save: {}",
                    needed.chars().take(2048).collect::<String>()
                ),
            ));
        }
        Ok(())
    }

    /// The root the ADR names: the override when given, else `Mercs/saves`
    /// under the data directory the client found, else `saves` beside the
    /// working directory.
    #[must_use]
    pub fn root_from(override_dir: Option<PathBuf>, data_dir: Option<PathBuf>) -> PathBuf {
        if let Some(dir) = override_dir {
            return dir;
        }
        match data_dir {
            Some(dir) => dir.join("Mercs").join("saves"),
            None => PathBuf::from("saves"),
        }
    }

    #[must_use]
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// A slot's file name: the slot as typed, with anything that is not a
    /// letter, digit, space, dash or underscore dropped, and spaces as
    /// underscores.
    #[must_use]
    pub fn file_name(slot: &str) -> String {
        let mut name: String = slot
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || matches!(c, ' ' | '-' | '_'))
            .map(|c| if c == ' ' { '_' } else { c })
            .collect();
        if name.is_empty() {
            name.push_str("career");
        }
        format!("{name}.{EXTENSION}")
    }

    #[must_use]
    pub fn path_of(&self, slot: &str) -> PathBuf {
        self.root.join(Self::file_name(slot))
    }

    /// Write a slot. The directory is created if it is missing.
    pub fn save(&self, slot: &str, file: &SaveFile) -> std::io::Result<PathBuf> {
        std::fs::create_dir_all(&self.root)?;
        let path = self.path_of(slot);
        if path.try_exists()? {
            let current = save::decode(&std::fs::read(&path)?)
                .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e.to_string()))?;
            self.check_pin(&current)?;
        }
        let mut tagged;
        let file = if let Some(pin) = &self.addons
            && !file.unknown.iter().any(|c| c.tag == *b"ADON")
        {
            tagged = file.clone();
            tagged.unknown.push(save::Chunk {
                tag: *b"ADON",
                body: pin.as_bytes().to_vec(),
            });
            &tagged
        } else {
            self.check_pin(file)?;
            file
        };
        use std::io::Write;
        use std::sync::atomic::{AtomicU64, Ordering};
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let temporary = path.with_extension(format!(
            "pending-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let result = (|| {
            let mut output = std::fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&temporary)?;
            output.write_all(&save::encode(file))?;
            output.sync_all()?;
            drop(output);
            std::fs::rename(&temporary, &path)
        })();
        if result.is_err() {
            let _ = std::fs::remove_file(&temporary);
        }
        result?;
        Ok(path)
    }

    /// Read a slot.
    pub fn load(&self, slot: &str) -> Result<SaveFile, LoadError> {
        let bytes = std::fs::read(self.path_of(slot)).map_err(LoadError::Io)?;
        let file = save::decode(&bytes).map_err(LoadError::Save)?;
        self.check_pin(&file).map_err(LoadError::Io)?;
        Ok(file)
    }

    /// Remove a slot's file.
    pub fn delete(&self, slot: &str) -> std::io::Result<()> {
        std::fs::remove_file(self.path_of(slot))
    }

    /// Whether the directory holds a save file at all, readable or not.
    ///
    /// **Without opening one**, because the title screen asks on every
    /// repaint: [`Self::slots`] reads and decodes each file, which is the
    /// right cost for opening the list and the wrong one for a mouse move.
    #[must_use]
    pub fn has_any(&self) -> bool {
        std::fs::read_dir(&self.root).is_ok_and(|entries| {
            entries
                .filter_map(Result::ok)
                .any(|entry| entry.path().extension().and_then(|e| e.to_str()) == Some(EXTENSION))
        })
    }

    /// Every readable slot, newest first. A file that is not a save is
    /// skipped rather than reported, since the directory is the player's.
    #[must_use]
    pub fn slots(&self) -> Vec<SlotSummary> {
        self.listing().0
    }

    /// The save files that would not read, each with the reason: a save
    /// from a newer build, or a damaged one. Left out of [`Self::slots`],
    /// and named here so that a career is never simply gone from the list.
    #[must_use]
    pub fn unreadable(&self) -> Vec<(String, String)> {
        self.listing().1
    }

    /// Both at once, from one reading of the directory.
    #[must_use]
    pub fn listing(&self) -> (Vec<SlotSummary>, Vec<(String, String)>) {
        let Ok(entries) = std::fs::read_dir(&self.root) else {
            return (Vec::new(), Vec::new());
        };
        let mut unreadable = Vec::new();
        let mut slots: Vec<SlotSummary> = entries
            .filter_map(Result::ok)
            .filter_map(|entry| {
                let path = entry.path();
                if path.extension().and_then(|e| e.to_str()) != Some(EXTENSION) {
                    return None;
                }
                let slot = path.file_stem()?.to_str()?.to_owned();
                let file = match std::fs::read(&path)
                    .map_err(|error| error.to_string())
                    .and_then(|bytes| save::decode(&bytes).map_err(|error| error.to_string()))
                {
                    Ok(file) => {
                        if let Err(reason) = self.check_pin(&file) {
                            unreadable.push((slot, reason.to_string()));
                            return None;
                        }
                        file
                    }
                    Err(reason) => {
                        unreadable.push((slot, reason));
                        return None;
                    }
                };
                Some(SlotSummary {
                    slot,
                    modified: entry.metadata().ok().and_then(|m| m.modified().ok()),
                    unit_name: file.career.unit_name.clone(),
                    mode: file.career.mode,
                    balance: file.career.balance,
                    definition: file.contract.as_ref().map(|c| c.definition.clone()),
                    campaign_year: file.contract.as_ref().map(|c| c.campaign_year),
                    mechs: file.career.hangar.len(),
                    crew: file.career.crew.len(),
                    path,
                })
            })
            .collect();
        slots.sort_by(|a, b| {
            b.modified
                .cmp(&a.modified)
                .then_with(|| a.slot.cmp(&b.slot))
        });
        unreadable.sort();
        (slots, unreadable)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_slot_name_becomes_a_safe_file_name() {
        assert_eq!(SaveStore::file_name("Kell Hounds"), "Kell_Hounds.mercs");
        assert_eq!(SaveStore::file_name("../x/y"), "xy.mercs");
        assert_eq!(SaveStore::file_name(""), "career.mercs");
    }

    #[test]
    fn the_root_prefers_the_override_then_the_data_directory() {
        assert_eq!(
            SaveStore::root_from(Some(PathBuf::from("here")), Some(PathBuf::from("data"))),
            PathBuf::from("here")
        );
        assert_eq!(
            SaveStore::root_from(None, Some(PathBuf::from("data"))),
            PathBuf::from("data").join("Mercs").join("saves")
        );
        assert_eq!(SaveStore::root_from(None, None), PathBuf::from("saves"));
    }

    /// A file that will not decode is left out of the slots and named among
    /// the unreadable, and the title screen's question sees it without
    /// opening it.
    #[test]
    fn a_save_that_will_not_read_is_named_rather_than_dropped() {
        let root = std::env::temp_dir().join(format!(
            "mercs-saves-test-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        std::fs::create_dir_all(&root).unwrap();
        let store = SaveStore::new(root.clone());
        assert!(!store.has_any());
        std::fs::write(root.join(format!("Broken.{EXTENSION}")), b"not a save").unwrap();
        std::fs::write(root.join("notes.txt"), b"the player's own").unwrap();

        assert!(store.has_any());
        let (slots, unreadable) = store.listing();
        assert!(slots.is_empty());
        let [(slot, _reason)] = unreadable.as_slice() else {
            panic!("one unreadable save, and the text file ignored: {unreadable:?}");
        };
        assert_eq!(slot, "Broken");
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn a_missing_directory_lists_nothing() {
        let store = SaveStore::new(PathBuf::from("no-such-directory-for-mercs-saves"));
        assert!(store.slots().is_empty());
    }
}
