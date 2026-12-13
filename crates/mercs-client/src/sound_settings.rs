//! **This machine's sound settings**, in `sound.json` beside the saves:
//! the music level, the folder of the player's own original soundtrack, and
//! the sound library Enhanced plays (ADR 0208, `crate::sound_library`).
//!
//! The original keeps its sound settings in `mw2snd.cfg` (loaded at the
//! sim's start, `0x100466A2`; written at its shutdown, `0x1000FD2B`), among
//! them the *Audio Ctrl* menu's **Music** level (option 2, `[0x1008B8A4]`,
//! `0..0x10000`, zero is off). This is that level, for the shell's beds and
//! the mission's track alike, and the in-mission menu steps it.
//!
//! **A lever wins**, as on the Graphics tab: `MERCS_MUSIC_VOLUME` (`0` to
//! `1`) over the level and `MERCS_ORIGINAL_MUSIC=<dir>` over the folder.
//! The file is read only for a game played: while the graphics settings are
//! not active (a self-test, a review, a probe) every setting is its lever's
//! or the default, and a change is kept for the run and never written.

use std::path::PathBuf;
use std::sync::Mutex;

/// The music level's lever.
pub const MUSIC_LEVER: &str = "MERCS_MUSIC_VOLUME";
/// The original soundtrack folder's lever.
pub const ORIGINALS_LEVER: &str = "MERCS_ORIGINAL_MUSIC";

/// The level the beds were written to sit at under menu sound (ADR 0030).
pub const DEFAULT_MUSIC_LEVEL: f32 = 0.55;

/// The levels the in-mission menu steps through: off, then up to full.
pub const LEVELS: [f32; 8] = [0.0, 0.1, 0.25, 0.4, 0.55, 0.7, 0.85, 1.0];

/// The file's shape.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Sound {
    pub version: u32,
    /// `0.0` (off) to `1.0`.
    pub music_level: f32,
    /// The player's own copy of the original soundtrack, for Classic.
    pub original_music: Option<PathBuf>,
    /// **The sound library Enhanced plays** (ADR 0208): `original`, the
    /// archive's sounds, or a library's folder name (`remade`). Classic
    /// plays the original's whatever this says; `MERCS_AUDIO_LIBRARY` wins
    /// for a run.
    pub library: String,
}

impl Default for Sound {
    fn default() -> Self {
        Self {
            version: 1,
            music_level: DEFAULT_MUSIC_LEVEL,
            original_music: None,
            library: crate::sound_library::DEFAULT_LIBRARY.to_string(),
        }
    }
}

static CURRENT: Mutex<Option<Sound>> = Mutex::new(None);

/// Where the file is kept: `MERCS_SOUND`, or beside the saves.
#[must_use]
pub fn path() -> Option<PathBuf> {
    if let Some(path) = crate::campaign::env_path("MERCS_SOUND") {
        return Some(path);
    }
    crate::campaign::data_dir().map(|dir| dir.join("Mercs").join("sound.json"))
}

fn active() -> bool {
    crate::graphics_settings::is_active()
}

fn load() -> Sound {
    if !active() {
        return Sound::default();
    }
    path()
        .and_then(|path| {
            let text = std::fs::read_to_string(&path).ok()?;
            match serde_json::from_str::<Sound>(&text) {
                Ok(sound) => Some(sound),
                Err(error) => {
                    eprintln!(
                        "sound: {} does not read ({error}); using the defaults",
                        path.display()
                    );
                    None
                }
            }
        })
        .unwrap_or_default()
}

/// The settings as the pages show them.
#[must_use]
pub fn current() -> Sound {
    let Ok(mut current) = CURRENT.lock() else {
        return Sound::default();
    };
    if let Some(sound) = current.as_ref() {
        return sound.clone();
    }
    // Kept only once the file may be read, so a call before the game's
    // start does not pin the defaults over the file.
    if !active() {
        return Sound::default();
    }
    current.get_or_insert_with(load).clone()
}

/// **Change a setting**: kept at once, and written when a game is played.
pub fn change(edit: impl FnOnce(&mut Sound)) -> Result<(), String> {
    let before = current();
    let mut after = before.clone();
    edit(&mut after);
    after.music_level = after.music_level.clamp(0.0, 1.0);
    if after == before {
        return Ok(());
    }
    if let Ok(mut current) = CURRENT.lock() {
        *current = Some(after.clone());
    }
    if !active() {
        return Ok(());
    }
    save(&after)
}

fn save(sound: &Sound) -> Result<(), String> {
    let Some(path) = path() else {
        return Err("no data directory to keep sound.json in".into());
    };
    let write = || -> std::io::Result<()> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let text = serde_json::to_string_pretty(sound).map_err(std::io::Error::other)?;
        let temporary = path.with_extension(format!("pending-{}", std::process::id()));
        let result = (|| {
            use std::io::Write;
            let mut output = std::fs::File::create(&temporary)?;
            output.write_all(text.as_bytes())?;
            output.sync_all()?;
            drop(output);
            std::fs::rename(&temporary, &path)
        })();
        if result.is_err() {
            let _ = std::fs::remove_file(&temporary);
        }
        result
    };
    write().map_err(|error| format!("sound.json: {error}"))
}

/// The level's lever, where it is set to a number.
#[must_use]
pub fn music_lever() -> Option<f32> {
    std::env::var(MUSIC_LEVER)
        .ok()
        .and_then(|v| v.trim().parse::<f32>().ok())
        .filter(|v| v.is_finite())
        .map(|v| v.clamp(0.0, 1.0))
}

/// **The music level**: the lever's, else the saved one.
#[must_use]
pub fn music_level() -> f32 {
    music_lever().unwrap_or_else(|| current().music_level)
}

/// **The original soundtrack's folder**: the lever's, else the saved one.
#[must_use]
pub fn original_music() -> Option<PathBuf> {
    crate::campaign::env_path(ORIGINALS_LEVER).or_else(|| current().original_music)
}

/// The next of [`LEVELS`] above `level`, wrapping from full to off.
#[must_use]
pub fn next_level(level: f32) -> f32 {
    LEVELS
        .iter()
        .copied()
        .find(|l| *l > level + 1e-3)
        .unwrap_or(LEVELS[0])
}

/// The level in words, for the menus: `Off`, or a percentage.
#[must_use]
pub fn level_words(level: f32) -> String {
    if level <= 0.0 {
        "Off".to_string()
    } else {
        format!("{:.0}%", level * 100.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_menu_steps_up_to_full_and_round_to_off() {
        assert_eq!(next_level(0.0), 0.1);
        assert_eq!(next_level(DEFAULT_MUSIC_LEVEL), 0.7);
        assert_eq!(next_level(1.0), 0.0);
        assert_eq!(next_level(0.6), 0.7, "a level between steps goes up");
        assert_eq!(level_words(0.0), "Off");
        assert_eq!(level_words(0.55), "55%");
    }

    #[test]
    fn the_file_reads_with_what_it_lacks_defaulted() {
        let sound: Sound = serde_json::from_str("{}").expect("an empty file reads");
        assert_eq!(sound, Sound::default());
        let sound: Sound =
            serde_json::from_str(r#"{"music_level":0.25,"original_music":"D:/Music/MW2"}"#)
                .expect("it reads");
        assert_eq!(sound.music_level, 0.25);
        assert_eq!(sound.original_music, Some(PathBuf::from("D:/Music/MW2")));
        assert_eq!(
            sound.library, "remade",
            "a file that names no library plays Enhanced's default, the remade"
        );
        let sound: Sound = serde_json::from_str(r#"{"library":"original"}"#).expect("it reads");
        assert_eq!(sound.library, "original", "a player's choice stands");
    }
}
