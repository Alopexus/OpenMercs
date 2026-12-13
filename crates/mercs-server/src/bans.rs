//! **The server's ban list** (ADR 0143, the gaps' group 9): identity keys
//! the host has banned from his console, kept in a file so a ban outlasts
//! the server's run.
//!
//! One ban a line: the key's 64 hexadecimal digits, then the name it was
//! banned under. A line starting with `#`, and a blank line, say nothing.
//! A key is what a client proves it holds in its hello (`crate::host`), so
//! a banned player is refused whatever name he gives; a new key is a new
//! player (no accounts).

use std::path::{Path, PathBuf};

use mercs_net::identity::{hex, sha256};

/// **A key as the console shows it**: the first eight hexadecimal digits of
/// its SHA-256, what `status` lists and `unban` takes.
#[must_use]
pub fn short_key(key: &[u8; 32]) -> String {
    hex(&sha256(key))[..8].to_owned()
}

/// One ban.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ban {
    pub key: [u8; 32],
    /// The name the key was flying under when it was banned.
    pub name: String,
}

/// The bans, and the file they are kept in.
#[derive(Debug, Clone, Default)]
pub struct BanList {
    file: Option<PathBuf>,
    bans: Vec<Ban>,
}

impl BanList {
    /// No bans, kept nowhere.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// The bans in `file`, kept there; none when it does not exist yet.
    pub fn load(file: &Path) -> Result<Self, String> {
        let mut list = Self {
            file: Some(file.to_owned()),
            bans: Vec::new(),
        };
        let text = match std::fs::read_to_string(file) {
            Ok(text) => text,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(list),
            Err(e) => return Err(format!("{}: {e}", file.display())),
        };
        for (n, line) in text.lines().enumerate() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let (key, name) = line.split_once(char::is_whitespace).unwrap_or((line, ""));
            let key = crate::cli::hash_from_hex(key)
                .map_err(|e| format!("{} line {}: {e}", file.display(), n + 1))?;
            list.bans.push(Ban {
                key,
                name: name.trim().to_owned(),
            });
        }
        Ok(list)
    }

    #[must_use]
    pub fn file(&self) -> Option<&Path> {
        self.file.as_deref()
    }

    #[must_use]
    pub fn bans(&self) -> &[Ban] {
        &self.bans
    }

    #[must_use]
    pub fn contains(&self, key: &[u8; 32]) -> bool {
        self.bans.iter().any(|b| b.key == *key)
    }

    /// Ban `key`; `false` when it was banned already. Saved at once.
    pub fn add(&mut self, key: [u8; 32], name: &str) -> Result<bool, String> {
        if self.contains(&key) {
            return Ok(false);
        }
        self.bans.push(Ban {
            key,
            name: name.to_owned(),
        });
        self.save().map(|()| true)
    }

    /// Lift the bans whose name is `who` or whose [`short_key`] (or full
    /// key) begins with it; the bans lifted. Saved at once.
    pub fn remove(&mut self, who: &str) -> Result<Vec<Ban>, String> {
        let who = who.trim();
        if who.is_empty() {
            return Ok(Vec::new());
        }
        let lower = who.to_ascii_lowercase();
        let (gone, kept): (Vec<Ban>, Vec<Ban>) = self.bans.drain(..).partition(|b| {
            b.name.eq_ignore_ascii_case(who)
                || short_key(&b.key).starts_with(&lower)
                || (lower.len() >= 8 && hex(&b.key).starts_with(&lower))
        });
        self.bans = kept;
        if !gone.is_empty() {
            self.save()?;
        }
        Ok(gone)
    }

    fn save(&self) -> Result<(), String> {
        let Some(file) = &self.file else {
            return Ok(());
        };
        let mut text = String::from(
            "# OpenMercs server bans: an identity key's 64 hexadecimal digits, then the name it was banned under.\n",
        );
        for b in &self.bans {
            text.push_str(&format!("{} {}\n", hex(&b.key), b.name));
        }
        if let Some(dir) = file.parent()
            && !dir.as_os_str().is_empty()
        {
            let _ = std::fs::create_dir_all(dir);
        }
        std::fs::write(file, text).map_err(|e| format!("{}: {e}", file.display()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_ban_is_kept_in_its_file_and_lifted_by_name_or_short_key() {
        let dir = std::env::temp_dir().join(format!("mercs-bans-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let file = dir.join("bans.txt");
        let mut list = BanList::load(&file).expect("no file yet is no bans");
        assert!(list.bans().is_empty());
        assert_eq!(list.add([1; 32], "Griefer"), Ok(true));
        assert_eq!(list.add([1; 32], "Griefer again"), Ok(false));
        assert_eq!(list.add([2; 32], "Other Guy"), Ok(true));

        let again = BanList::load(&file).expect("the file reads back");
        assert!(again.contains(&[1; 32]) && again.contains(&[2; 32]));
        assert_eq!(again.bans()[1].name, "Other Guy");

        let mut list = again;
        let gone = list.remove("griefer").unwrap();
        assert_eq!(gone.len(), 1);
        let short = short_key(&[2; 32]);
        assert_eq!(list.remove(&short[..6]).unwrap().len(), 1);
        assert!(BanList::load(&file).unwrap().bans().is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_bad_line_is_an_error_naming_it() {
        let dir = std::env::temp_dir().join(format!("mercs-bans-bad-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let file = dir.join("bans.txt");
        std::fs::write(&file, "# comment\n\nnot-a-key Someone\n").unwrap();
        let e = BanList::load(&file).unwrap_err();
        assert!(e.contains("line 3"), "{e}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
