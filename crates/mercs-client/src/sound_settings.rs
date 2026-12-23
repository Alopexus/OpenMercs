//! **This machine's sound settings**, in `sound.json` beside the saves:
//! a level for each kind of sound and one over them all, whether the shell
//! has music, the folder of the player's own original soundtrack, and the
//! sound library Enhanced plays (ADR 0208, `crate::sound_library`).
//!
//! The original keeps its sound settings in `mw2snd.cfg` (loaded at the
//! sim's start, `0x100466A2`; written at its shutdown, `0x1000FD2B`), among
//! them the *Audio Ctrl* menu's **Music** level (option 2, `[0x1008B8A4]`,
//! `0..0x10000`, zero is off). This is that level, for the shell's beds and
//! the mission's track alike, and the in-mission menu steps it. The other
//! levels are at full unless the player lowers them, which leaves the mix
//! as it was before there were any.
//!
//! **A lever wins**, as on the Graphics tab: `MERCS_MUSIC_VOLUME` (`0` to
//! `1`) over the level and `MERCS_ORIGINAL_MUSIC=<dir>` over the folder.
//! The file is read only for a game played: while the graphics settings are
//! not active (a self-test, a review, a probe) every setting is its lever's
//! or the default, and a change is kept for the run and never written.

use std::path::PathBuf;
use std::sync::Mutex;

use mercs_audio::{Kind, Levels};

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
    /// Each level `0.0` (off) to `1.0`. The master is over all the others.
    pub master_level: f32,
    pub effects_level: f32,
    pub speech_level: f32,
    pub music_level: f32,
    pub interface_level: f32,
    /// Whether the shell's rooms and the main menu have music. A mission's
    /// is not touched by it.
    pub shell_music: bool,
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
            master_level: 1.0,
            effects_level: 1.0,
            speech_level: 1.0,
            music_level: DEFAULT_MUSIC_LEVEL,
            interface_level: 1.0,
            shell_music: true,
            original_music: None,
            library: crate::sound_library::DEFAULT_LIBRARY.to_string(),
        }
    }
}

/// **One of the player's levels**, in the order the pages list them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    Master,
    Effects,
    Speech,
    Music,
    Interface,
}

impl Level {
    pub const ALL: [Self; 5] = [
        Self::Master,
        Self::Effects,
        Self::Speech,
        Self::Music,
        Self::Interface,
    ];

    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Master => "Master volume",
            Self::Effects => "Effects",
            Self::Speech => "Speech",
            Self::Music => "Music",
            Self::Interface => "Interface",
        }
    }

    /// Where it stands until the player moves it.
    #[must_use]
    pub const fn default(self) -> f32 {
        match self {
            Self::Music => DEFAULT_MUSIC_LEVEL,
            _ => 1.0,
        }
    }

    /// Where it stands now: the music's by its lever, if that is set.
    #[must_use]
    pub fn now(self) -> f32 {
        if self == Self::Music {
            return music_level();
        }
        *self.of(&mut current())
    }

    fn of(self, sound: &mut Sound) -> &mut f32 {
        match self {
            Self::Master => &mut sound.master_level,
            Self::Effects => &mut sound.effects_level,
            Self::Speech => &mut sound.speech_level,
            Self::Music => &mut sound.music_level,
            Self::Interface => &mut sound.interface_level,
        }
    }

    /// Set it and keep it.
    pub fn set(self, level: f32) -> Result<(), String> {
        change(|sound| *self.of(sound) = level)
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
    for level in Level::ALL {
        let level = level.of(&mut after);
        *level = level.clamp(0.0, 1.0);
    }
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

/// **The player's levels**, for whatever mixes sound.
#[must_use]
pub fn levels() -> Levels {
    let sound = current();
    let held = |level: f32| level.clamp(0.0, 1.0);
    Levels {
        master: held(sound.master_level),
        effects: held(sound.effects_level),
        speech: held(sound.speech_level),
        music: held(music_lever().unwrap_or(sound.music_level)),
        interface: held(sound.interface_level),
    }
}

/// What music is played at: its level under the master.
#[must_use]
pub fn music_gain() -> f32 {
    levels().of(Kind::Music)
}

thread_local! {
    /// A level just moved, waiting for the shell to play something at it.
    /// The shell's pages and its players run on one thread.
    static SAMPLE: std::cell::Cell<Option<Level>> = const { std::cell::Cell::new(None) };
}

/// **Have a moved level heard**: a short sound of its kind, played by
/// whichever of the shell's players has it.
pub fn play_sample(level: Level) {
    SAMPLE.with(|sample| sample.set(Some(level)));
}

/// The sample asked for, if it is one `wanted` plays.
#[must_use]
pub fn take_sample(wanted: impl FnOnce(Level) -> bool) -> Option<Level> {
    SAMPLE.with(|sample| {
        let level = sample.get().filter(|level| wanted(*level))?;
        sample.take();
        Some(level)
    })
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
        assert_eq!(
            Level::ALL.map(|level| *level.of(&mut sound.clone())),
            [1.0, 1.0, 1.0, 0.25, 1.0],
            "a file from before the levels plays as it did"
        );
        assert!(sound.shell_music, "and with the shell's music");
        let sound: Sound = serde_json::from_str(r#"{"library":"original"}"#).expect("it reads");
        assert_eq!(sound.library, "original", "a player's choice stands");
    }

    /// **Each row moves its own level, held within off and full**, and a
    /// sample waits for the player that has it.
    #[test]
    fn a_level_is_its_own_and_a_sample_waits_for_its_player() {
        for (at, level) in Level::ALL.into_iter().enumerate() {
            let mut sound = Sound::default();
            *level.of(&mut sound) = 0.3;
            let expected: [f32; 5] = std::array::from_fn(|i| {
                if i == at {
                    0.3
                } else {
                    Level::ALL[i].default()
                }
            });
            assert_eq!(Level::ALL.map(|l| *l.of(&mut sound)), expected, "{level:?}");
        }
        play_sample(Level::Music);
        assert_eq!(take_sample(|level| level != Level::Music), None);
        assert_eq!(
            take_sample(|level| level == Level::Music),
            Some(Level::Music)
        );
        assert_eq!(take_sample(|_| true), None, "once");
    }
}
