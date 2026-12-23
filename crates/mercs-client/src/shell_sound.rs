//! The original shell's own sounds, from the archive the original reads.
//!
//! Steps 2 and 3 of the owner's request of 2026-09-20: the one-shots a screen
//! announces itself with ([`arrival`]), and the looping room bed it holds
//! while it is up ([`bed`]). The spatial bay comes after, and is the only part
//! that is an extension rather than a recovery.
//!
//! Everything here is read in `docs/behavior/shell-audio.md`. The two facts
//! that shape the code:
//!
//! - **The shell plays from `DATABASE.MW2`, not from `MW2.PRJ`.** Its items
//!   49–121 are 73 plain RIFF/WAVE sounds. The `SNDS` group of the PRJ is the
//!   *simulation's* corpus and nothing in the shell reads it.
//! - **A level is a number from 0 to 127**, linear into the mixer, and the
//!   original's sound object defaults it to `1` — so a level is something a
//!   screen sets, not something that defaults usefully.
//!
//! `MERCS_SHELL_SOUND=off` turns it off and `MERCS_SHELL_SOUND_VOLUME` scales
//! every level at once. It is deliberately **separate from `MERCS_MUSIC`**:
//! the owner asked for both at once and may want one without the other. Like
//! the music and the media player, this owns its own output stream, so the
//! three mix at the device rather than one ducking another.
//!
//! The levels are the original's, unchanged, with one exception the original
//! left unset — see [`UNSET_BED_LEVEL`] and ADR 0031. The owner's plan is a
//! full trial sweep of every added audio feature and a calibration afterwards,
//! so every level is in one of the two tables ([`arrival`] and [`bed`]) with
//! one master beside them ([`DEFAULT_VOLUME`]), and moving any of them is a
//! one-line change. `--selftest-shell-sound` is the instrument for that sweep:
//! it walks the announcements and then the rooms, printing each item and level
//! as it plays it.

use std::path::PathBuf;
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, Ordering},
};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use mercs_audio::{Kind, Levels, kind::Heard};
use mercs_shell::Screen;

/// The top of the original's level scale. A screen's level is a whole number
/// from 0 to 127 and reaches the mixer linearly, because the shell's master
/// multiplier ships at exactly 1.0.
pub const FULL_LEVEL: f32 = 127.0;

/// The master this client applies on top of the original's levels. `1.0`
/// keeps the original's balance, which is the right default until the owner
/// has swept the whole feature and calibrated.
pub const DEFAULT_VOLUME: f32 = 1.0;

/// The most sounds that may overlap. The original allocates a Miles handle
/// per sound object and never plays more than a handful; this is a ceiling,
/// not a recovered number.
const MAX_VOICES: usize = 8;

/// How long a room's bed takes to arrive or leave.
///
/// **This project's, not the original's.** The original cuts: a screen's
/// destructor releases its looping sample and the next screen's constructor
/// starts another, with nothing between. A cut of a room tone lands wherever
/// the waveform happens to be and clicks. This is long enough to hide that
/// and short enough to stay a change of room rather than the music's
/// settling, which takes four times as long.
const FADE_SECONDS: f32 = 0.35;

/// One of the original's sounds, decoded.
///
/// Interleaved `f32` at the file's own rate and channel count. The mission
/// voice path decodes a wave down to unsigned 8-bit mono because that is the
/// format the recovered voice pool uses; the shell has no such constraint —
/// these reach Miles as plain waves — so both the depth and the stereo image
/// are kept here.
#[derive(Clone)]
struct Clip {
    /// Interleaved, `channels` values per frame.
    samples: Arc<Vec<f32>>,
    rate: u32,
    channels: usize,
}

impl Clip {
    fn frames(&self) -> usize {
        self.samples.len() / self.channels.max(1)
    }

    /// One frame, read as a value per output channel.
    ///
    /// A mono source feeds every output channel; a stereo source feeds the
    /// first two and folds to mono for a single-channel device. Anything
    /// wider than the source repeats its last channel, which cannot happen
    /// with this archive but keeps the indexing total.
    fn sample(&self, frame: usize, channel: usize) -> f32 {
        let base = frame * self.channels;
        match (self.channels, channel) {
            (1, _) => self.samples[base],
            (_, c) if c < self.channels => self.samples[base + c],
            _ => self.samples[base + self.channels - 1],
        }
    }

    /// The whole frame folded to one value, for a mono device.
    fn mono(&self, frame: usize) -> f32 {
        let base = frame * self.channels;
        let sum: f32 = self.samples[base..base + self.channels].iter().sum();
        sum / self.channels as f32
    }
}

/// A sound being played, and where it has got to.
struct Voice {
    clip: Clip,
    /// Position in source samples, fractional because the device rate and
    /// the file rate rarely agree.
    position: f64,
    gain: f32,
    /// What kind of sound it is, and the player's level for it.
    heard: Heard,
}

/// The room's looping bed, and the ramp it is on.
///
/// One bed at a time, because the original has one at a time: every one of
/// its twenty-six rooms constructs exactly one looping sound and no room has
/// two. See `docs/behavior/shell-audio.md`, *The room beds*.
struct Bed {
    clip: Clip,
    /// Source position, wrapped rather than ended: the original sets the
    /// Miles loop count to `0`, which is *loop forever*.
    position: f64,
    gain: f32,
    /// Where `gain` is heading. A room change lands here rather than cutting.
    target: f32,
    /// Set when the bed should be dropped once it has faded away.
    leaving: bool,
    /// What kind of sound it is, and the player's level for it.
    heard: Heard,
}

/// The voices, shared with the output callback.
#[derive(Default)]
struct Voices {
    playing: Vec<Voice>,
    bed: Option<Bed>,
    opening: Option<(mercs_audio::music::MusicQueue, Heard)>,
    /// The player's level for each kind of sound.
    levels: Levels,
    /// **The text-draw sound** ([`TEXT_DRAW_ITEM`]), looping while a page's
    /// letters write themselves in: a second loop beside the room's bed,
    /// with its own ramp, which the bed never sees.
    text_draw: Option<Bed>,
}

impl Voices {
    /// Mix every voice into an interleaved output buffer.
    ///
    /// Linear interpolation between neighbouring source samples. The items
    /// are 11 or 22 kHz against a 44.1 or 48 kHz device, so this is always
    /// upsampling, where linear interpolation is unobjectionable and the
    /// alternative is a rate converter this does not need.
    fn render(&mut self, out: &mut [f32], channels: usize, rate: u32) {
        out.fill(0.0);
        if channels == 0 {
            return;
        }
        if let Some((opening, heard)) = &mut self.opening {
            opening.render(out, channels, rate);
            for frame in out.chunks_mut(channels) {
                let level = heard.step(&self.levels, f64::from(rate));
                for slot in frame {
                    *slot *= level;
                }
            }
        }
        self.render_bed(out, channels, rate);
        render_loop(
            &mut self.text_draw,
            &self.levels,
            out,
            channels,
            rate,
            TEXT_DRAW_FADE_SECONDS,
        );
        for voice in &mut self.playing {
            let step = f64::from(voice.clip.rate) / f64::from(rate);
            let frames = voice.clip.frames();
            for frame in out.chunks_mut(channels) {
                let index = voice.position as usize;
                if index + 1 >= frames {
                    voice.position = frames as f64;
                    break;
                }
                let fraction = (voice.position - index as f64) as f32;
                let level = voice.heard.step(&self.levels, f64::from(rate));
                for (channel, slot) in frame.iter_mut().enumerate() {
                    let (a, b) = if channels == 1 {
                        (voice.clip.mono(index), voice.clip.mono(index + 1))
                    } else {
                        (
                            voice.clip.sample(index, channel),
                            voice.clip.sample(index + 1, channel),
                        )
                    };
                    *slot += (a * (1.0 - fraction) + b * fraction) * voice.gain * level;
                }
                voice.position += step;
            }
        }
        self.playing
            .retain(|v| (v.position as usize) + 1 < v.clip.frames());
        // The shell never asks for more than a couple at once, but a sum of
        // voices can still exceed full scale, and clipping is worse than the
        // ceiling. Soft-limit rather than wrap.
        for slot in out.iter_mut() {
            *slot = slot.clamp(-1.0, 1.0);
        }
    }

    /// The bed, looped forever and moved toward its target gain.
    ///
    /// **The wrap is a plain join, as the original's is.** Miles loops the
    /// sample from its end back to its start with nothing between, and half
    /// these items do not meet cleanly at that seam — measured, the join is
    /// as likely to be uncorrelated as not. Smoothing it would be this
    /// project inventing a crossfade the original never had, so the seam is
    /// left where the authors put it.
    fn render_bed(&mut self, out: &mut [f32], channels: usize, rate: u32) {
        render_loop(
            &mut self.bed,
            &self.levels,
            out,
            channels,
            rate,
            FADE_SECONDS,
        );
    }
}

/// **A looping voice**, the room's bed or the text-draw sound: mixed into
/// `out`, wrapped at its end, moved toward its target gain over
/// `fade_seconds`, and dropped once it has faded away after being asked to
/// leave.
fn render_loop(
    held: &mut Option<Bed>,
    levels: &Levels,
    out: &mut [f32],
    channels: usize,
    rate: u32,
    fade_seconds: f32,
) {
    let Some(bed) = held else {
        return;
    };
    let step = f64::from(bed.clip.rate) / f64::from(rate);
    let length = bed.clip.frames();
    if length < 2 {
        *held = None;
        return;
    }
    // The ramp is per output frame, so it is worked out here where the
    // device's real rate is known rather than guessed at when the bed was
    // put on.
    let ramp = 1.0 / (fade_seconds * rate.max(1) as f32);
    for frame in out.chunks_mut(channels) {
        if bed.gain < bed.target {
            bed.gain = (bed.gain + ramp).min(bed.target);
        } else if bed.gain > bed.target {
            bed.gain = (bed.gain - ramp).max(bed.target);
        }
        let index = bed.position as usize;
        let next = (index + 1) % length;
        let fraction = (bed.position - index as f64) as f32;
        let level = bed.heard.step(levels, f64::from(rate));
        for (channel, slot) in frame.iter_mut().enumerate() {
            let (a, b) = if channels == 1 {
                (bed.clip.mono(index), bed.clip.mono(next))
            } else {
                (
                    bed.clip.sample(index, channel),
                    bed.clip.sample(next, channel),
                )
            };
            *slot += (a * (1.0 - fraction) + b * fraction) * bed.gain * level;
        }
        bed.position += step;
        if bed.position >= length as f64 {
            bed.position -= length as f64;
        }
    }
    if bed.leaving && bed.gain <= 0.0 {
        *held = None;
    }
}

/// The shell's sound archive: `DATABASE.MW2`, held open, items decoded once.
// Both supplied pre-Titanium banks lack slot 47. Only remap this exact
// bank. The public event IDs (including the arrival chime) stay stable.
fn physical_item(early: bool, item: u32) -> Option<u32> {
    match (early, item) {
        (true, 47) => None,
        (true, 48..=121) => Some(item - 1),
        _ => Some(item),
    }
}

#[test]
fn early_bank_shift_is_local() {
    assert_eq!(physical_item(false, 84), Some(84));
    assert_eq!(physical_item(true, 84), Some(83));
    assert_eq!(physical_item(true, 47), None);
    assert_eq!(physical_item(true, 121), Some(120));
}

struct Bank {
    early: bool,
    bytes: Vec<u8>,
    index: mercs_formats::database::DatabaseIndex,
    decoded: std::collections::HashMap<u32, Option<Clip>>,
    path: PathBuf,
}

impl Bank {
    /// Find and read the archive. `MERCS_SHELL_SOUND_DB` overrides the
    /// location; otherwise it is the file beside `MERCS_PRJ`, which is where
    /// the original install keeps it.
    fn open() -> Result<Self, String> {
        let path = Self::locate();
        let bytes = std::fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        let index = mercs_formats::database::scan(&bytes)
            .map_err(|e| format!("{}: {e}", path.display()))?;
        let early = bytes.len() == 16_198_967
            && mercs_texgen::key::sha256(&[&bytes])
                == [
                    29, 201, 53, 255, 254, 22, 97, 248, 217, 185, 113, 193, 0, 164, 102, 216, 149,
                    30, 69, 27, 209, 228, 55, 241, 46, 71, 4, 48, 184, 181, 184, 123,
                ];
        Ok(Self {
            early,
            bytes,
            index,
            decoded: std::collections::HashMap::new(),
            path,
        })
    }

    fn locate() -> PathBuf {
        if let Some(path) = std::env::var_os("MERCS_SHELL_SOUND_DB") {
            return path.into();
        }
        let parent = crate::install::start_archive()
            .parent()
            .unwrap_or(std::path::Path::new("."))
            .to_path_buf();
        // The install tree's own spelling varies by case between editions, so
        // match it the way the media root does rather than assuming one.
        std::fs::read_dir(&parent)
            .ok()
            .and_then(|dir| {
                dir.filter_map(Result::ok)
                    .find(|e| {
                        e.file_name()
                            .to_string_lossy()
                            .eq_ignore_ascii_case("database.mw2")
                    })
                    .map(|e| e.path())
            })
            .unwrap_or(parent.join("DATABASE.MW2"))
    }

    /// One item as mono `f32`, decoded on first use and kept.
    ///
    /// A failure is remembered as `None` so a bad item is reported once
    /// rather than re-parsed on every screen change.
    fn clip(&mut self, item: u32) -> Option<Clip> {
        if let Some(cached) = self.decoded.get(&item) {
            return cached.clone();
        }
        let decoded = self.decode(item);
        if decoded.is_none() {
            eprintln!(
                "shell sound: {} item {item} is not a wave this build can read",
                self.path.display()
            );
        }
        self.decoded.insert(item, decoded.clone());
        decoded
    }

    fn decode(&self, item: u32) -> Option<Clip> {
        let content = mercs_formats::database::item(
            &self.bytes,
            &self.index,
            physical_item(self.early, item)?,
        )
        .ok()?;
        let mercs_formats::snds::SndsResource::Riff(sample) =
            mercs_formats::snds::parse(content).ok()?
        else {
            return None;
        };
        if sample.format_tag != 1 || !matches!(sample.channels, 1 | 2) {
            return None;
        }
        let data = content.get(sample.data_offset..sample.data_offset + sample.data_len)?;
        let channels = usize::from(sample.channels);
        // **Kept interleaved, and kept stereo.** Three of the archive's beds
        // are two-channel — the Mech bay's, the office's and the arms
        // dealer's — and they are the only stereo audio in the file. Folding
        // them to mono would throw away the image the authors put in the most
        // expensively recorded thing here, which is exactly the part of this
        // request the owner cares about.
        let samples: Vec<f32> = match sample.bits_per_sample {
            // Unsigned, centred on 128.
            8 => data
                .iter()
                .map(|b| (f32::from(*b) - 128.0) / 128.0)
                .collect(),
            // Signed little-endian.
            16 => data
                .chunks_exact(2)
                .map(|pair| f32::from(i16::from_le_bytes([pair[0], pair[1]])) / 32768.0)
                .collect(),
            _ => return None,
        };
        // Whole frames only, so a truncated tail cannot leave a half frame.
        let frames = samples.len() / channels;
        let samples: Vec<f32> = samples.into_iter().take(frames * channels).collect();
        if frames < 2 {
            return None;
        }
        Some(Clip {
            samples: Arc::new(samples),
            rate: sample.sample_rate,
            channels,
        })
    }
}

/// The room bed a screen holds, and the level the original sets on it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RoomBed {
    /// The `DATABASE.MW2` item.
    pub item: u32,
    /// The level this client plays it at, 0–127.
    pub level: u32,
    /// True where the original sets **no** level on this bed and this client
    /// supplies one. See [`UNSET_BED_LEVEL`] and ADR 0031.
    pub level_supplied: bool,
}

/// The level the original's sound object defaults to, on the 0–127 scale.
///
/// Three screens construct a bed, loop it, start it, and never set a level,
/// so it plays at this — about 42 dB under the level its siblings use, which
/// is inaudible. See `docs/behavior/shell-audio.md`, *A recovered defect*.
pub const ORIGINAL_UNSET_LEVEL: u32 = 1;

/// What this client plays those three at instead.
///
/// **The owner's number, from flying it on 2026-09-20.** It was 30 — the
/// level the other twenty-two beds mostly use — and he asked for the Starport
/// softer after hearing it in the room. `MERCS_SHELL_BED_UNSET=classic`
/// restores [`ORIGINAL_UNSET_LEVEL`]. ADR 0031 carries the argument.
pub const UNSET_BED_LEVEL: u32 = 20;

/// **The screen the shell's sound treats this one as.** The options opened
/// from the title are a page of the main menu (`Shell::in_main_menu`), and the
/// owner asked, after flying them on 2026-09-24, for the main menu's loop to
/// keep running under them and under their Controls page. So they are heard
/// as the title: its bed carries on unbroken and nothing announces a change.
/// The options opened from the Bridge are the career's screen and keep their
/// own silence, as do the other pages beside the title. The new career and
/// the saves have beds of their own recovered from the original.
#[must_use]
pub fn heard_as(screen: Screen, in_main_menu: bool) -> Screen {
    if screen == Screen::Options && in_main_menu {
        Screen::Title
    } else {
        screen
    }
}

/// **The room bed each screen holds**, from the original's own rooms.
///
/// Twenty-six of the original's screens each construct exactly one looping
/// sound and start it as the screen comes up; this maps them onto the screens
/// this client actually has. The addresses are the original's constructors,
/// so a row can be checked against `docs/behavior/shell-audio.md` without
/// re-reading the binary.
///
/// **Silence is an answer.** The original's salvage screen holds no bed, and
/// neither does this client's; a screen missing from this match is silent on
/// purpose.
#[must_use]
pub fn bed(screen: Screen, deployed: bool) -> Option<RoomBed> {
    // Deployed, the office menus are aboard and the original gives the
    // Dropship's own rooms item 64 — the deep bed its four dropship-side
    // screens share (`0x100229FA`, `0x10023B59`, `0x10059A4A`).
    if deployed
        && matches!(
            screen,
            Screen::Bridge
                | Screen::MercNet
                | Screen::Contracts
                | Screen::Personnel
                | Screen::Coop
                | Screen::Store
                | Screen::Debrief
        )
    {
        return Some(recovered(64, 30));
    }
    let bed = match screen {
        // The main menu, `0x100737AD`, item 49 at level 30.
        Screen::Title => recovered(49, 30),
        // The Starport, `0x10072619`, and the registration screen,
        // `0x1005B372`, both hold item 63 — and **neither sets a level on
        // it**. See [`UNSET_BED_LEVEL`].
        Screen::Bridge | Screen::Departure | Screen::MercNet | Screen::NewCareer => unset(63),
        // The office. Its six screens all hold item 61 at level 30: the
        // room itself (`0x10055B5F`), the contract board (`0x1000B06B`), the
        // hiring hall (`0x1002BD88`) and the inventory (`0x10030204`) among
        // them.
        // The co-op page (ADR 0222 §11) is the office's, as Personnel.
        Screen::Contracts | Screen::Personnel | Screen::Coop => recovered(61, 30),
        // The arms dealer, `0x10003B02`, item 59 at level 40 — a louder
        // setting of the same bed the Mech market uses at 20.
        Screen::Store => recovered(59, 40),
        // The Mech bay, `0x100364CF` and `0x10035B2B`: item 58, the stereo
        // nine-second bed, at level 10.
        Screen::Hangar => recovered(58, 10),
        // The lab's customisation screen, `0x10016428`, has its own bed:
        // item 102 at level 10.
        Screen::MechLab => recovered(102, 10),
        // The repair bay, `0x1005DAFE`, item 55 at level 17 — the only
        // level in the original that is not a round number.
        Screen::Repair => recovered(55, 17),
        // The briefing and launch screen, `0x1005375C`, item 55 at level 30.
        Screen::Briefing => recovered(55, 30),
        // The debrief constructor, `0x1001EDE1`, item 64 at level 30.
        Screen::Debrief => recovered(64, 30),
        // Save and load, `0x1006EE78`, item 105 at level 50.
        Screen::SaveLoad => recovered(105, 50),
        // The original's salvage screen builds four one-shots and no bed;
        // the takeoff and the ending are media, and a flying mission is not
        // the shell.
        _ => None?,
    };
    Some(bed)
}

fn recovered(item: u32, level: u32) -> RoomBed {
    RoomBed {
        item,
        level,
        level_supplied: false,
    }
}

fn unset(item: u32) -> RoomBed {
    RoomBed {
        item,
        level: if classic_unset_level() {
            ORIGINAL_UNSET_LEVEL
        } else {
            UNSET_BED_LEVEL
        },
        level_supplied: !classic_unset_level(),
    }
}

fn classic_unset_level() -> bool {
    #[cfg(test)]
    if let Some(classic) = tests::UNSET_LEVER.with(std::cell::Cell::get) {
        return classic;
    }
    classic_unset_lever(std::env::var("MERCS_SHELL_BED_UNSET").ok().as_deref())
}

/// Whether the lever's value asks for the original's unset level.
fn classic_unset_lever(value: Option<&str>) -> bool {
    matches!(value, Some("classic" | "original" | "1"))
}

/// **The item that is silence**: 7.88 seconds of exact zero, which the
/// original's announcement tables are weighted with. Drawing it buys a pause
/// rather than playing a buffer of nothing.
pub const SILENCE_ITEM: u32 = 119;

/// How long [`SILENCE_ITEM`] lasts, measured from the archive.
pub const SILENCE_SECONDS: f32 = 7.88;

/// The level the original sets on every announcement it draws.
///
/// Its rule is `5` for an item id of `9` or less and `15` otherwise, and **no
/// table holds an id below 86**, so the first arm never runs.
pub const CHATTER_LEVEL: u32 = 15;

/// The Starport's announcement table, `0x100BB2B0`, 25 entries. **Recovered
/// whole and kept whole**, including the one clip this client does not play:
/// what is drawn is [`CHATTER_STARPORT`], and `chatter_tests` holds the two
/// against each other so the recovery stays auditable.
///
/// The letter reader's (`0x100B75C0`) and the registration screen's
/// (`0x100B8880`) are identical in content.
const CHATTER_STARPORT_RECOVERED: [u32; 25] = [
    106, 107, 108, 109, 110, 111, 112, 113, 114, 115, 86, 87, 88, 89, 90, 91, 92, 93, 118, 119,
    119, 119, 119, 119, 119,
];

/// **The clip that is broken**, which the Starport's table draws like any
/// other and which this client does not play.
///
/// Item 88 is a 13.83-second announcement carrying a **95 ms burst of
/// full-scale noise at 1.297 s** — peak 1.000 with 31 samples at the rail, and
/// 0.886 RMS against 0.036 for the rest of the same clip, which is 25 times
/// its own speech and four times the loudest 20 ms in any other announcement
/// the Starport draws. The owner reported it on 2026-09-20 as "a harsh moment
/// of loud static noise"; the numbers are from the archive's own PCM, by way
/// of `--export-shell-sounds`.
///
/// **The table is not edited and the defect is not in the module.** The
/// picker, the weighting and the table are the original's and stay recovered;
/// one item is withheld at the point it would be drawn.
///
/// **No lever puts it back**, on the owner's instruction of 2026-09-20 and his
/// own sentence about the two omissions before it — *a switch for a defect
/// nobody wants is dead code*. He adds that he is confident the clip never
/// plays in the original either, which would make this a repair rather than an
/// omission; that is not verified here, and what would settle it is reading
/// the Starport's picker at `0x10072619` to see whether its index arithmetic
/// reaches this slot at all. One other picker's is known to differ from a
/// plain uniform draw. See
/// [ADR 0032](../../../docs/decisions/0032-the-glitched-starport-announcement.md).
pub const GLITCHED_CHATTER_ITEM: u32 = 88;

/// What the Starport actually draws from: [`CHATTER_STARPORT_RECOVERED`]
/// without [`GLITCHED_CHATTER_ITEM`], 24 entries.
///
/// Dropping the entry rather than replacing it with [`SILENCE_ITEM`] is the
/// smaller change of the two: silence already carries six of the table's
/// twenty-five draws, and substituting would make it seven and lengthen the
/// room's dead air. Dropping leaves every other announcement on 1/24 instead
/// of 1/25, which no ear can hear.
const CHATTER_STARPORT: [u32; 24] = without(GLITCHED_CHATTER_ITEM, &CHATTER_STARPORT_RECOVERED);

/// The recovered table with one item withheld, worked out at compile time so
/// the two cannot drift apart.
///
/// **It checks itself**: the lengths say the item is removed exactly once, so
/// an item that is not in the table, or is in it twice, runs off the end of
/// `out` and fails to compile rather than quietly shipping the wrong table.
const fn without(item: u32, table: &[u32; 25]) -> [u32; 24] {
    let mut out = [0; 24];
    let (mut read, mut write) = (0, 0);
    while read < table.len() {
        if table[read] != item {
            out[write] = table[read];
            write += 1;
        }
        read += 1;
    }
    out
}

/// The Mech bay hub's table, `0x100A7538`, 29 entries — the bay screen this
/// client's hangar corresponds to. It drops the eight the Starport carries in
/// the middle for three of its own and weights silence more heavily.
const CHATTER_BAY: [u32; 29] = [
    106, 107, 108, 109, 110, 111, 112, 113, 114, 115, 97, 98, 99, 118, 119, 119, 119, 119, 119,
    119, 119, 119, 119, 119, 119, 119, 119, 119, 119,
];

/// **The other two bay tables, recovered and not mapped here.** The bay's lit
/// view (`0x10035B2B`) draws from `0x100A7318`, 23 entries, the same content
/// as [`CHATTER_BAY`] with six fewer silences; and the Mech market
/// (`0x10038251`) from `0x100A76A0`, four entries — items 100 and 101, which
/// the owner identifies as the bay's servos, and silence twice. That last is
/// the one picker whose index arithmetic differs: it divides by 16 and shifts
/// the remainder right by two, which is uniform over four and buys nothing.
/// This client has one Mech bay where the original has three screens of it,
/// so it uses the hub's.
const _CHATTER_BAY_OTHERS: (&[u32], &[u32]) = (
    &[
        106, 107, 108, 109, 110, 111, 112, 113, 114, 115, 97, 98, 99, 118, 119, 119, 119, 119, 119,
        119, 119, 119, 119,
    ],
    &[100, 101, 119, 119],
);

/// **The room's random public-address chatter**, or `None` where the original
/// runs no picker.
///
/// Six of the original's screens run one; the office, the Dropship, the lab
/// and the arms dealer do not, and are silent between their beds and their
/// button sounds.
#[must_use]
pub fn chatter(screen: Screen, deployed: bool) -> Option<&'static [u32]> {
    if deployed {
        // Aboard the ship, none of the original's pickers is running.
        return None;
    }
    match screen {
        // The Starport, `0x10072619`; the letter reader, `0x1005129D`; and the
        // registration screen, `0x1005B372`. All three tables are identical.
        Screen::Bridge | Screen::Departure | Screen::MercNet | Screen::NewCareer => {
            Some(&CHATTER_STARPORT)
        }
        // The Mech bay. This client shows one room where the original has
        // three screens of it, so all three of its screens draw from the hub's
        // table.
        Screen::Hangar | Screen::MechLab | Screen::Repair => Some(&CHATTER_BAY),
        _ => None,
    }
}

/// **What an item of the chatter tables is**: 106 to 115 are the voices
/// (115 is 106 again), the rest things being moved about
/// (`docs/behavior/shell-audio.md`, *Ambience and the chatter*).
fn chatter_kind(item: u32) -> Kind {
    if (106..=115).contains(&item) {
        Kind::Speech
    } else {
        Kind::Effects
    }
}

/// **What is played to let a level be judged**, once it has been moved: a
/// door for the effects and, under the master alone, for the master; the
/// computer's "Accessing" for speech; a button for the interface. Music is
/// `crate::music`'s to play.
fn sample_of(level: crate::sound_settings::Level) -> Option<Arrival> {
    use crate::sound_settings::Level;
    let (item, level, kind) = match level {
        Level::Master => (67, 40, Kind::Film),
        Level::Effects => (67, 40, Kind::Effects),
        Level::Speech => (54, 50, Kind::Speech),
        Level::Interface => (53, 50, Kind::Interface),
        Level::Music => None?,
    };
    Some(Arrival {
        item,
        level,
        stand_in: true,
        kind,
    })
}

/// A door this client can hear, and what the original plays for it.
///
/// Item 67 is the door, and item 68 the Starport's Dropship door — both named
/// by the owner on 2026-09-20 and both agreeing with where the original builds
/// them. The levels are the original's: the Starport sets 30 on its door and
/// 40 on the Dropship's, and the office sets 40 on its own.
#[must_use]
pub fn door(door: crate::shell_navigation::Door) -> Arrival {
    use crate::shell_navigation::Door;
    let (item, level) = match door {
        // The Starport's Dropship door, `0x10072619` at level 40.
        Door::PortShip => (68, 40),
        // The Starport's office door, at level 30.
        Door::PortOffice => (67, 30),
        // The office's own two, `0x10055B5F` at level 40.
        Door::OfficePort | Door::OfficeBay => (67, 40),
    };
    Arrival {
        item,
        level,
        stand_in: false,
        kind: Kind::Effects,
    }
}

/// A sound the original plays as a screen comes up, and the level it sets.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Arrival {
    /// The `DATABASE.MW2` item.
    pub item: u32,
    /// The original's level, 0–127.
    pub level: u32,
    /// True where the binding is this project's rather than the original's.
    pub stand_in: bool,
    /// What the player's levels take it for.
    pub kind: Kind,
}

/// **What the original announces as a screen comes up.**
///
/// The original builds every sound a screen will use in the screen's
/// constructor and leaves most of them for its event handlers to start. The
/// few it starts *itself*, within a few hundred bytes of the constructor's
/// head, are the screen's arrival announcement — six of them, every one at
/// level 50. Those are the rows below. See `docs/behavior/shell-audio.md`,
/// *Interface sounds*.
///
/// **The Dropship's screens announce nothing**, which is a recovered negative
/// and not a gap in the reading: none of the original's four dropship-side
/// constructors starts a sound on arrival. The Briefing row is therefore a
/// stand-in — see the note on it.
#[must_use]
pub fn arrival(screen: Screen, deployed: bool) -> Option<Arrival> {
    // Deployed, the office menus are aboard the Dropship and the original's
    // office announcements are not what a player would be hearing.
    if deployed && matches!(screen, Screen::Contracts | Screen::Personnel) {
        return None;
    }
    let (item, level, stand_in) = match screen {
        // **The ComStar terminal's chime**, which is what the owner asked
        // for and what this panel is: the client already names its focus
        // `ComStarTerminal`. Identified by him on 2026-09-20 from the
        // archive, after two guesses from the binary missed.
        //
        // The original holds it in the Starport, `0x10072619`, at level 20,
        // and plays it at `0x10072F85` on the route to the terminal —
        // blocking, through `0x100721A5`, so the chime finishes before the
        // screen changes. The item and the level are the original's; what
        // this client supplies is the event, because the original has no
        // MercNet panel to open. `0x10074399` launches `mercnet.exe` as a
        // separate program, calling `_AIL_shutdown` first, and that
        // executable is 16 KB with no audio in it at all.
        Screen::MercNet => (84, 20, false),
        Screen::NewCareer => (80, 50, false),
        // The original's office contract board, `0x1000B06B`, starts item 73
        // at `0x1000B174`.
        Screen::Contracts => (73, 50, false),
        // The original's hiring hall, `0x1002BD88`, starts item 75 at
        // `0x1002BEC7`.
        Screen::Personnel => (75, 50, false),
        // **A labelled stand-in.** The owner asked for the Dropship computer
        // panel's own sound and the original has none: its dropship screens
        // announce nothing on arrival. Item 121 is the closest recovered
        // thing — a 7.6-second announcement at level 50 that `0x100264C5`
        // starts at `0x100265C3`, but only when the career's screen word
        // `+0x23C3` reads `0xC01B`, and **which screen `0xC01B` is has not
        // been recovered**. It is pushed by the Mech bay and by the office,
        // and the screen that plays it is one of the two mission-world
        // screens, which is why the briefing is the guess.
        //
        // Retired by recovering `0xC01B`: if it is the briefing this row
        // becomes a recovered binding, and if it is not, this row goes.
        Screen::Briefing => (121, 50, true),
        _ => None?,
    };
    Some(Arrival {
        item,
        level,
        stand_in,
        // The terminal chimes; every other screen here is announced in words.
        kind: if screen == Screen::MercNet {
            Kind::Interface
        } else {
            Kind::Speech
        },
    })
}

/// **The archive's item the main menu's fire loop is** (`bed(Screen::Title)`).
pub const TITLE_BED_ITEM: u32 = 49;

/// `MERCS_MENU_FIRE`: unset (or any other word), Kh0rnz's `fire_large`
/// ([`MenuFire::Large`], the owner's pick of 2026-12-10); `fireloop` (or
/// `flown`), his `fireloop.WAV` as flown on checklist 9; `original` (or `off`,
/// `0`, `archive`), the archive's item 49 as every build before.
pub const MENU_FIRE_LEVER: &str = "MERCS_MENU_FIRE";

/// **The main menu's fire loop, as flown on checklist 9**: Kh0rnz's
/// `fireloop.WAV` (his "building destruction" set; provided by Kh0rnz for
/// OpenMercs), converted by ADR 0208's method to mono Ogg Vorbis at 44,100 Hz
/// and kept with the remade library's files. The wave is cut as a loop: its
/// join (last sample to first) is as smooth as any two neighbours inside it,
/// so the bed wraps it as it is (measured 2026-12-10: a step of 0.009 at the
/// join against a 99th-percentile step of 0.037; no crossfade was made).
pub const MENU_FIRE_FILE: &str = "menu-fireloop.ogg";

/// **What that file's level lacks of the original's, in decibels, applied as
/// the loop is loaded.** The file is held at the remade library's ceiling (a
/// gain of +5.5 dB, a true peak of -1 dBTP) and sits 5.0 LU under item 49,
/// which measures -10.5 LUFS integrated; this lifts it to that, so the bed's
/// own level (30 of 127) puts it where the archive's loop sits. Both are then
/// multiplied by the same 30/127 and the master, so the match holds in the mix.
pub const MENU_FIRE_TRIM_DB: f32 = 5.0;

/// **The main menu's fire loop by default**: Kh0rnz's `fire_large.wav` (the
/// owner, 2026-12-10: "fire_large.wav may actually be the better option for
/// our fire loop sound on the main menu"), mono at the source, converted by
/// the same method (+7.3 dB in the file, a true peak of -1.2 dBTP, -15.2 LUFS
/// integrated). **Its ends meet as delivered**, so the bed wraps it as it is:
/// measured on the decoded file (2026-12-11), the step from its last sample
/// to its first is 0.0043 against a median step of 0.0097 inside it, and the
/// level of the quarter second either side of the join differs by 1.3 dB
/// where the file's own quarter seconds step by a median 0.6 dB and up to
/// 2.2 dB. No crossfade was made and nothing was cut.
pub const MENU_FIRE_LARGE_FILE: &str = "menu-fire-large.ogg";

/// Its trim: the file sits 4.7 LU under the flown loop as played (-10.5 LUFS
/// with [`MENU_FIRE_TRIM_DB`]), so the bed's level 30 puts the two together.
pub const MENU_FIRE_LARGE_TRIM_DB: f32 = 4.7;

/// The main menu's fire loop, by [`MENU_FIRE_LEVER`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuFire {
    /// Kh0rnz's `fire_large`: the default.
    Large,
    /// Kh0rnz's `fireloop`: checklist 9's.
    Fireloop,
    /// The archive's item 49: every build before checklist 9.
    Original,
}

impl MenuFire {
    /// The loop the lever's value names.
    #[must_use]
    pub fn by_lever(lever: Option<&str>) -> Self {
        match lever.map(str::trim) {
            Some("original" | "off" | "0" | "archive") => Self::Original,
            Some("fireloop" | "flown") => Self::Fireloop,
            _ => Self::Large,
        }
    }

    /// The remade library's file and its trim, for the two of Kh0rnz's.
    #[must_use]
    pub fn file(self) -> Option<(&'static str, f32)> {
        match self {
            Self::Large => Some((MENU_FIRE_LARGE_FILE, MENU_FIRE_LARGE_TRIM_DB)),
            Self::Fireloop => Some((MENU_FIRE_FILE, MENU_FIRE_TRIM_DB)),
            Self::Original => None,
        }
    }
}

/// Kh0rnz's fire loop `file`, decoded and lifted by `trim_db`, from the
/// remade library's folder.
fn menu_fire_clip(file: &str, trim_db: f32) -> Result<Clip, String> {
    let path = crate::bundled::SOUNDS.root().join("remade").join(file);
    let sound = crate::sound_library::decode(&path)?;
    let trim = 10f32.powf(trim_db / 20.0);
    let samples: Vec<f32> = sound
        .samples
        .iter()
        .map(|&s| f32::from(s) / 32_768.0 * trim)
        .collect();
    if samples.len() < 2 {
        return Err(format!("{}: no samples", path.display()));
    }
    Ok(Clip {
        samples: Arc::new(samples),
        rate: sound.rate,
        channels: 1,
    })
}

/// The player.
pub struct ShellSound {
    bank: Option<Bank>,
    voices: Arc<Mutex<Voices>>,
    _stream: Option<cpal::Stream>,
    failed: Arc<AtomicBool>,
    enabled: bool,
    volume: f32,
    /// The screen the last arrival was played for. **One input, one event**:
    /// the shell's draw runs every frame and the arrival must fire on the
    /// change, not while the screen is merely being shown.
    showing: Option<(Screen, bool)>,
    letter: bool,
    waiting: bool,
    /// The bed the room should be holding, as [`Self::set_bed`] last left it.
    /// The voice itself lives with the output callback.
    bed: Option<RoomBed>,
    /// The bed the screen now asks for, which becomes [`Self::bed`] once the
    /// transition's curtain allows it.
    wanted_bed: Option<RoomBed>,
    /// An announcement owed to a screen, held until its room is on screen.
    pending_arrival: Option<Arrival>,
    /// The room transition's curtain, `0.0` settled and `1.0` at black.
    curtain: f32,
    /// When the room's chatter may next draw: the moment the sound it last
    /// drew finishes, which is how the original spaces its announcements —
    /// it refuses to start one while the last is still playing and there is
    /// no timer anywhere.
    chatter_free_at: Option<std::time::Instant>,
    /// The chatter table the room is drawing from.
    chatter: Option<&'static [u32]>,
    /// A small stand-in for the original's `rand()`, which is its own
    /// recovered 127-entry cursor and belongs to the simulation, not here.
    /// Any uniform draw satisfies the rule; this is a plain xorshift.
    ///
    /// **Seeded from the clock, and that matters.** A fixed seed makes every
    /// run open on the same sequence, and the Mech bay's table is 52% silence
    /// — its first six draws from the obvious constant are one announcement
    /// and five pauses, so the room sounded empty for forty seconds of every
    /// session. The distribution was right and the opening was not.
    seed: u32,
    /// What was played, in order, for the self-test and the run log.
    history: Vec<Arrival>,
    /// The MechBay's distant Dropship takeoff (`crate::shell_ambience`),
    /// decoded from the original's `MTO.SMK` on a thread of its own when the
    /// player opens. Empty until then, and for good if it cannot be.
    takeoff: Arc<Mutex<Option<Clip>>>,
    /// **The text-draw sound's request**: the page writing in, and the room
    /// it was first asked for in. A request that outlives its room (the
    /// shell left the screen before a pass without the page was drawn) is
    /// not heard.
    text_draw_request: Option<(u64, Option<(Screen, bool)>)>,
    /// Whether the text-draw sound is wanted now: the bookkeeping, which
    /// runs whether or not anything can be heard.
    text_draw_on: bool,
    /// [`TEXT_DRAW_ITEM`], decoded on first use and kept.
    text_draw_clip: Option<Clip>,
    /// Its level, 0–127: [`TEXT_DRAW_LEVEL`] unless [`TEXT_DRAW_LEVER`]
    /// says otherwise.
    text_draw_level: u32,
}

/// **The text-draw sound**: item 50 of `DATABASE.MW2`, which the owner
/// identified on 2026-09-20 as the sound of a mission briefing or the
/// pilot's journal writing itself out letter by letter, and which the
/// recovery found to be the one interface sound the original loops. It is
/// bright and very steady (centroid 5,861 Hz), 0.41 s at 22,050 Hz, 8-bit
/// mono. See `docs/behavior/shell-audio.md`, *Interface sounds*.
pub const TEXT_DRAW_ITEM: u32 = 50;

/// **Its level, 0–127, for the owner's ear.** The original's four
/// constructions of item 50 set no level in the constructing function, and
/// its sound object's constructor defaults a level to `1` (`0x10071D50`);
/// but the object is held in a stack local, so whether a level is set on it
/// later was not followed, and the record calls the level open. A level of
/// 1 is about 42 dB under the interface sounds and would not be heard, and
/// the owner remembers hearing it. So this starts at 50, the level the
/// shell's interface sounds and announcements use, and is a number to move
/// by ear ([`TEXT_DRAW_LEVER`]).
pub const TEXT_DRAW_LEVEL: u32 = 50;

/// `MERCS_TEXT_DRAW_LEVEL=<0..127>`: the text-draw sound at another level,
/// without a build. `0` silences it; a number past 127 is 127; anything
/// else is [`TEXT_DRAW_LEVEL`].
pub const TEXT_DRAW_LEVER: &str = "MERCS_TEXT_DRAW_LEVEL";

/// How long the text-draw sound takes to arrive and to leave: a cut's click
/// taken off, no more. **This project's**: the original's stop is a cut.
const TEXT_DRAW_FADE_SECONDS: f32 = 0.01;

/// The text-draw sound's level by [`TEXT_DRAW_LEVER`]'s value.
#[must_use]
pub fn text_draw_level(lever: Option<&str>) -> u32 {
    lever
        .and_then(|value| value.trim().parse::<u32>().ok())
        .map_or(TEXT_DRAW_LEVEL, |level| level.min(FULL_LEVEL as u32))
}

/// **The takeoff's level**, 0–127, on the original's scale. This project's:
/// the original plays `MTO.SMK` only full-screen, as a movie. Distant through
/// the roof, but the loudest thing the bay does, well above the chatter's 15.
pub const TAKEOFF_LEVEL: u32 = 40;
/// Everything in the takeoff above this is taken out, so it is heard through
/// the roof rather than beside it.
const TAKEOFF_MUFFLE_HZ: f32 = 700.;
/// The level of the bay's occasional clanks and hisses
/// (`crate::shell_ambience::ACCENTS`), under the chatter's 15.
pub const ACCENT_LEVEL: u32 = 12;

/// Decode the takeoff's sound from the original's `MTO.SMK`: its first audio
/// track, muffled. Blocking; run it on a thread of its own.
fn takeoff_clip() -> Result<Clip, String> {
    use crate::media::native::{Event, Worker, resolve};
    let worker = Worker::open(&resolve(&crate::media::root(), "MTO")?)?;
    let events = worker.events.as_ref().ok_or("no decoder")?;
    let mut format = None;
    let mut bytes = Vec::new();
    loop {
        match events
            .recv_timeout(std::time::Duration::from_secs(20))
            .map_err(|e| e.to_string())?
        {
            Event::Info(info) => format = Some(info.audio[0]),
            Event::Frame(frame) => bytes.extend_from_slice(&frame.audio[0]),
            Event::End => break,
            Event::Error(error) => return Err(error),
        }
    }
    let [rate, channels, depth] = format.ok_or("no header")?;
    if rate == 0 || channels == 0 || bytes.is_empty() {
        return Err("MTO.SMK carries no sound".into());
    }
    let mut samples: Vec<f32> = if depth == 16 {
        bytes
            .chunks_exact(2)
            .map(|b| f32::from(i16::from_le_bytes([b[0], b[1]])) / 32768.)
            .collect()
    } else {
        bytes
            .iter()
            .map(|&b| (f32::from(b) - 128.) / 128.)
            .collect()
    };
    muffle(&mut samples, channels as usize, rate, TAKEOFF_MUFFLE_HZ);
    Ok(Clip {
        samples: Arc::new(samples),
        rate,
        channels: channels as usize,
    })
}

/// A one-pole low-pass at `cutoff` Hz over interleaved `samples`, run twice
/// for a steeper roll-off: what a roof leaves of a sound.
pub(crate) fn muffle(samples: &mut [f32], channels: usize, rate: u32, cutoff: f32) {
    let a = 1. - (-std::f32::consts::TAU * cutoff / rate as f32).exp();
    for _ in 0..2 {
        for channel in 0..channels {
            let mut held = 0.;
            for s in samples.iter_mut().skip(channel).step_by(channels) {
                held += a * (*s - held);
                *s = held;
            }
        }
    }
}

impl ShellSound {
    /// Open the device and the archive. A machine with no output device, or
    /// an install without the archive, gets a player that does nothing and
    /// says so once.
    #[must_use]
    pub fn new() -> Self {
        let enabled = !matches!(
            std::env::var("MERCS_SHELL_SOUND").as_deref(),
            Ok("off" | "0" | "none")
        );
        let volume = std::env::var("MERCS_SHELL_SOUND_VOLUME")
            .ok()
            .and_then(|v| v.parse::<f32>().ok())
            .unwrap_or(DEFAULT_VOLUME)
            .clamp(0.0, 4.0);
        let voices = Arc::new(Mutex::new(Voices {
            levels: crate::sound_settings::levels(),
            ..Voices::default()
        }));
        let failed = Arc::new(AtomicBool::new(false));
        let (bank, stream) = if enabled {
            let bank = match Bank::open() {
                Ok(bank) => Some(bank),
                Err(error) => {
                    eprintln!("shell sound: {error}");
                    None
                }
            };
            let stream = bank
                .is_some()
                .then(|| open_stream(&voices, &failed))
                .flatten();
            (bank, stream)
        } else {
            (None, None)
        };
        let sound = Self {
            takeoff: Arc::new(Mutex::new(None)),
            bank,
            voices,
            _stream: stream,
            failed,
            enabled,
            volume,
            showing: None,
            letter: false,
            waiting: false,
            bed: None,
            wanted_bed: None,
            pending_arrival: None,
            curtain: 0.0,
            chatter_free_at: None,
            chatter: None,
            seed: fresh_seed(),
            history: Vec::new(),
            text_draw_request: None,
            text_draw_on: false,
            text_draw_clip: None,
            text_draw_level: text_draw_level(std::env::var(TEXT_DRAW_LEVER).ok().as_deref()),
        };
        // One line beside the music's, so a run log says what the shell's own
        // sound is doing without a flight.
        println!("shell sound: {}", sound.describe());
        if sound.available() {
            let slot = sound.takeoff.clone();
            std::thread::spawn(move || match takeoff_clip() {
                Ok(clip) => {
                    if let Ok(mut held) = slot.lock() {
                        *held = Some(clip);
                    }
                }
                Err(error) => eprintln!("shell sound: no Dropship takeoff: {error}"),
            });
        }
        sound
    }

    /// True when a sound can actually be heard.
    #[must_use]
    pub fn available(&self) -> bool {
        self.enabled
            && self.bank.is_some()
            && self._stream.is_some()
            && !self.failed.load(Ordering::Relaxed)
    }

    /// The effects follow the shell sound level independently of music.
    /// The room loop stays in place, ready for the return to About.
    pub fn start_opening(&self, mut effects: Option<mercs_audio::music::MusicQueue>) {
        if let Some(queue) = &mut effects {
            queue.fade_to(self.volume, 0.);
        }
        if let Ok(mut voices) = self.voices.lock() {
            if let Some(bed) = &mut voices.bed {
                bed.target = 0.;
            }
            voices.opening = effects.map(|queue| (queue, Heard::new(Kind::Effects)));
        }
    }

    pub fn skip_opening(&self) {
        if let Ok(mut voices) = self.voices.lock()
            && let Some((queue, _)) = &mut voices.opening
        {
            queue.fade_to(0., 0.15 / self.volume.max(0.05));
        }
    }

    pub fn end_opening(&self) {
        if let Ok(mut voices) = self.voices.lock() {
            voices.opening = None;
        }
    }

    /// What the player is doing, for `--selftest` and the run log.
    #[must_use]
    pub fn describe(&self) -> String {
        if !self.enabled {
            return "off (MERCS_SHELL_SOUND)".to_string();
        }
        let Some(bank) = &self.bank else {
            return "no DATABASE.MW2 beside MERCS_PRJ".to_string();
        };
        if self._stream.is_none() || self.failed.load(Ordering::Relaxed) {
            return "no output device".to_string();
        }
        format!(
            "{} items in {}, master {:.2}",
            bank.index.items.len(),
            bank.path.display(),
            self.volume
        )
    }

    /// What has been played, oldest first.
    #[must_use]
    pub fn history(&self) -> &[Arrival] {
        &self.history
    }

    /// Drive the player. Call once a frame with what the shell is showing.
    ///
    /// The arrival fires on the **change** into a screen. A screen the player
    /// is already standing in does not announce itself again every frame, and
    /// leaving and returning does announce again, which is what the original
    /// does: its announcement is in the screen's constructor and the
    /// constructor runs once per visit.
    /// **The bookkeeping runs whether or not anything can be heard.** What the
    /// player intends is a property of the shell, not of the machine's audio
    /// hardware, so a build with no device or no archive tracks the same rooms
    /// and owes the same announcements — it simply plays none of them. That is
    /// what makes this testable without an output device.
    pub fn update(&mut self, screen: Screen, deployed: bool, curtain: f32, settled: bool) {
        // **The curtain scales everything, every frame.** A bed leaving fades
        // exactly as the picture darkens, and the one that replaces it rises
        // exactly as the picture returns — rather than the audio changing the
        // instant the screen state does, which is ahead of what is on screen.
        let entering_terminal =
            screen == Screen::MercNet && self.showing != Some((screen, deployed));
        self.curtain = curtain;
        self.apply_level();
        // The player's levels as the Options page last left them, and what
        // it asked to have played at one.
        if let Ok(mut voices) = self.voices.lock() {
            voices.levels = crate::sound_settings::levels();
        }
        if let Some(sample) = crate::sound_settings::take_sample(|level| sample_of(level).is_some())
            .and_then(sample_of)
        {
            self.play(sample);
        }
        if self.showing != Some((screen, deployed)) {
            let first = self.showing.is_none();
            self.showing = Some((screen, deployed));
            self.wanted_bed = bed(screen, deployed);
            // The very first frame is the shell coming up, not a screen
            // change. Announcing the title screen on launch would be this
            // client's invention; the original reaches its first screen
            // through the same constructor either way, but the client's first
            // `update` can arrive after the screen is already drawn.
            self.pending_arrival = if first {
                None
            } else {
                arrival(screen, deployed)
            };
        }
        // **A bed waits for its room to arrive, not for the curtain.** The
        // curtain reads `0.0` both in a settled room and in the stretch after
        // a screen change before the picture has begun to fade, so keying on
        // it swapped the bed during that stretch — ahead of the scene, which
        // is what the owner reported. `settled` is false for the whole of it.
        // Two panels of one room are settled throughout and swap at once.
        if settled && self.bed != self.wanted_bed {
            let wanted = self.wanted_bed;
            self.set_bed(wanted);
        }
        // An announcement waits for the room it belongs to to be both arrived
        // and on screen. Hearing a screen announce itself while the picture is
        // still black is the same fault.
        if settled
            && self.curtain == 0.0
            && let Some(arrival) = self.pending_arrival.take()
        {
            self.play(arrival);
        }
        if !self.letter && !self.waiting && !entering_terminal {
            self.step_chatter(screen, deployed, settled);
        }
    }

    /// **The room's random public-address chatter**, as the original runs it.
    ///
    /// Its picker is consulted on every one of the shell's idle messages and
    /// does nothing while the sound it last drew is still playing, so the
    /// rhythm is not a timer: a draw happens the moment the last one ends.
    /// That is reproduced exactly, which is what lets this carry no invented
    /// interval — the one number the recovery could not measure.
    ///
    /// **Silence is drawn, not played.** Item 119 is 7.88 seconds of exact
    /// zero and occupies six of the Starport's twenty-five slots and fifteen
    /// of the bay's twenty-nine. Drawing it buys a pause of that length.
    fn step_chatter(&mut self, screen: Screen, deployed: bool, settled: bool) {
        let wanted = chatter(screen, deployed);
        if wanted != self.chatter {
            // A new room starts listening from now, with no debt from the last.
            self.chatter = wanted;
            self.chatter_free_at = None;
        }
        let Some(table) = wanted else {
            return;
        };
        // Nothing is announced over a transition, or into a black screen.
        if !settled || self.curtain > 0.0 || table.is_empty() {
            return;
        }
        let now = std::time::Instant::now();
        match self.chatter_free_at {
            Some(at) if now < at => return,
            _ => {}
        }
        let item = table[self.draw(table.len())];
        let seconds = if item == SILENCE_ITEM {
            SILENCE_SECONDS
        } else {
            let arrival = Arrival {
                item,
                level: CHATTER_LEVEL,
                stand_in: false,
                kind: chatter_kind(item),
            };
            self.play(arrival);
            self.seconds_of(item).unwrap_or(SILENCE_SECONDS)
        };
        self.chatter_free_at = Some(now + std::time::Duration::from_secs_f32(seconds));
    }

    /// A uniform draw below `len`. Xorshift32; see [`Self::seed`].
    fn draw(&mut self, len: usize) -> usize {
        self.seed ^= self.seed << 13;
        self.seed ^= self.seed >> 17;
        self.seed ^= self.seed << 5;
        (self.seed as usize) % len.max(1)
    }

    /// How long an item runs, for the chatter's own spacing.
    fn seconds_of(&mut self, item: u32) -> Option<f32> {
        let bank = self.bank.as_mut()?;
        let clip = bank.clip(item)?;
        Some(clip.frames() as f32 / clip.rate as f32)
    }

    /// Play a door, at the level the original sets on it.
    pub fn play_door(&mut self, which: crate::shell_navigation::Door) {
        let arrival = door(which);
        self.play(arrival);
    }

    /// Local narration follows the shell output level and the player's
    /// level for speech.
    pub fn voice_volume(&self) -> f32 {
        if self.enabled && self.volume.is_finite() {
            self.volume * crate::sound_settings::levels().of(Kind::Speech)
        } else {
            0.
        }
    }
    pub fn quiet(&self) -> bool {
        self.showing
            .is_some_and(|(screen, _)| screen == Screen::MercNet)
            && self.pending_arrival.is_none()
            && self.curtain == 0.
            && (!self.available() || self.voices.lock().is_ok_and(|v| v.playing.is_empty()))
    }
    pub fn letter_mix(&mut self, playing: bool, waiting: bool) {
        self.letter = playing;
        self.waiting = waiting;
        self.apply_level();
    }
    fn apply_level(&mut self) {
        let Some(bed) = self.bed else {
            return;
        };
        let gain = self.gain_for(bed.level) * if self.letter { 0.32 } else { 1. };
        if let Ok(mut voices) = self.voices.lock()
            && let Some(playing) = &mut voices.bed
            && !playing.leaving
        {
            playing.target = gain;
        }
    }

    fn gain_for(&self, level: u32) -> f32 {
        (level as f32 / FULL_LEVEL) * self.volume * (1.0 - self.curtain).clamp(0.0, 1.0)
    }

    /// What the room's bed is now, if any.
    #[must_use]
    pub fn playing_bed(&self) -> Option<RoomBed> {
        self.bed
    }

    /// Put a bed on, take one off, or re-level the one already playing.
    ///
    /// **A bed that is already the right item keeps playing.** Six of the
    /// original's office screens share one item, and moving between them
    /// would restart it from the top each time, because each screen
    /// constructs its own sample. This client carries it across instead,
    /// which is the same choice `music::Music` already makes for a room's
    /// track and is inaudible either way on an eight-second loop — but the
    /// level still moves, because the original's rooms do set different
    /// levels on the same item.
    pub fn set_bed(&mut self, wanted: Option<RoomBed>) {
        if self.bed == wanted {
            return;
        }
        let same_item = matches!((self.bed, wanted), (Some(a), Some(b)) if a.item == b.item);
        self.bed = wanted;
        self.wanted_bed = wanted;
        if !self.available() {
            return;
        }
        let Ok(mut voices) = self.voices.lock() else {
            return;
        };
        let Some(wanted) = wanted else {
            if let Some(bed) = &mut voices.bed {
                bed.target = 0.0;
                bed.leaving = true;
            }
            return;
        };
        let gain = self.gain_for(wanted.level);
        if same_item && let Some(bed) = &mut voices.bed {
            bed.target = gain;
            bed.leaving = false;
            return;
        }
        drop(voices);
        let Some(bank) = &mut self.bank else {
            return;
        };
        // **The main menu's fire loop is Kh0rnz's** unless the lever says
        // the archive's; a file that will not decode falls back to item 49.
        let fire = (wanted.item == TITLE_BED_ITEM)
            .then(|| MenuFire::by_lever(std::env::var(MENU_FIRE_LEVER).ok().as_deref()))
            .and_then(MenuFire::file);
        let remade = fire.and_then(|(file, trim)| match menu_fire_clip(file, trim) {
            Ok(clip) => Some((file, trim, clip)),
            Err(error) => {
                eprintln!("shell sound: the main menu's fire loop: {error}");
                None
            }
        });
        if wanted.item == TITLE_BED_ITEM {
            println!(
                "shell sound: the main menu's fire loop is {} at level {} (lever {})",
                match &remade {
                    Some((file, trim, clip)) => format!(
                        "{file} (Kh0rnz, mono, {:.2} s, trim +{trim:.1} dB, wrapped as it is)",
                        clip.frames() as f32 / clip.rate.max(1) as f32
                    ),
                    None => format!("the archive's item {TITLE_BED_ITEM}"),
                },
                wanted.level,
                MENU_FIRE_LEVER,
            );
        }
        let remade = remade.map(|(_, _, clip)| clip);
        let Some(clip) = remade.or_else(|| bank.clip(wanted.item)) else {
            return;
        };
        let Ok(mut voices) = self.voices.lock() else {
            return;
        };
        // The ramp itself is applied in [`Voices::render_bed`], which knows
        // the device rate; this only says where the bed is heading.
        voices.bed = Some(Bed {
            clip,
            position: 0.0,
            gain: 0.0,
            target: gain,
            leaving: false,
            heard: Heard::new(Kind::Effects),
        });
    }

    /// The MechBay's distant Dropship takeoff, if it has been decoded.
    pub fn play_takeoff(&mut self) {
        if !self.available() {
            return;
        }
        let Some(clip) = self.takeoff.lock().ok().and_then(|held| held.clone()) else {
            return;
        };
        let gain = (TAKEOFF_LEVEL as f32 / FULL_LEVEL) * self.volume;
        if let Ok(mut voices) = self.voices.lock() {
            if voices.playing.len() >= MAX_VOICES {
                voices.playing.remove(0);
            }
            voices.playing.push(Voice {
                clip,
                position: 0.0,
                gain,
                heard: Heard::new(Kind::Effects),
            });
        }
    }

    /// One of the bay's occasional clanks and hisses, at [`ACCENT_LEVEL`].
    pub fn mechanical(&mut self, motor: bool) {
        if !self.available()
            || self.letter
            || self.waiting
            || self.showing.is_some_and(|(s, _)| s == Screen::MercNet)
        {
            return;
        }
        let rate = 22050;
        let count = if motor { rate * 3 } else { rate };
        let samples = (0..count)
            .map(|i| {
                let t = i as f32 / rate as f32;
                let phase =
                    std::f32::consts::TAU * if motor { (108. - 4. * t) * t } else { 100. * t };
                let envelope = (std::f32::consts::PI * i as f32 / count as f32)
                    .sin()
                    .powi(2);
                envelope * (phase.sin() + 0.24 * (2. * phase).sin() + 0.07 * (5. * phase).sin())
            })
            .collect();
        if let Ok(mut v) = self.voices.lock()
            && v.playing.len() < MAX_VOICES
        {
            v.playing.push(Voice {
                clip: Clip {
                    samples: Arc::new(samples),
                    rate,
                    channels: 1,
                },
                position: 0.,
                gain: self.gain_for(4),
                heard: Heard::new(Kind::Effects),
            });
        }
    }

    /// **The text-draw sound, asked for once a frame**: `page` is the page
    /// whose letters are writing in (`crate::write_in::sounding`), `None`
    /// when none is.
    ///
    /// It loops [`TEXT_DRAW_ITEM`] at its level ([`TEXT_DRAW_LEVEL`], or
    /// [`TEXT_DRAW_LEVER`]'s) under the
    /// shell's volume and curtain, from the first frame a page asks until
    /// the frame none does, as one sound across a change of page (the
    /// orders to the journal). Three things hold it silent:
    ///
    /// - **A request that outlived its room.** The page is tied to the room
    ///   it was first asked for in, and once the shell stands somewhere
    ///   else (the screen left, another opened, the mission launched) the
    ///   same page's request is the last pass's and not heard.
    /// - **MercNet's narration.** The founding letter read aloud speaks
    ///   alone; if the reading ends before the letters do, the sound comes
    ///   back. The narration's own timing is untouched: it waits for the
    ///   one-shots, as before, and not for this.
    /// - **The shell's sound off, or a level of 0.**
    pub fn text_draw(&mut self, page: Option<u64>) {
        let wanted = match page {
            None => {
                self.text_draw_request = None;
                false
            }
            Some(page) => {
                let room = match self.text_draw_request {
                    Some((asked, room)) if asked == page => room,
                    _ => self.showing,
                };
                self.text_draw_request = Some((page, room));
                room == self.showing && !self.letter
            }
        };
        self.text_draw_on = wanted;
        let heard = wanted && self.enabled && self.text_draw_level > 0 && self.volume > 0.0;
        let clip = if heard { self.text_draw_clip() } else { None };
        let gain = self.gain_for(self.text_draw_level);
        let Ok(mut voices) = self.voices.lock() else {
            return;
        };
        match (clip, &mut voices.text_draw) {
            (Some(_), Some(voice)) if !voice.leaving => voice.target = gain,
            (Some(clip), held) => {
                *held = Some(Bed {
                    clip,
                    position: 0.0,
                    gain: 0.0,
                    target: gain,
                    leaving: false,
                    heard: Heard::new(Kind::Interface),
                });
            }
            (None, Some(voice)) => {
                voice.target = 0.0;
                voice.leaving = true;
            }
            (None, None) => {}
        }
    }

    /// [`TEXT_DRAW_ITEM`], from the archive once and kept.
    fn text_draw_clip(&mut self) -> Option<Clip> {
        if self.text_draw_clip.is_none() {
            self.text_draw_clip = self
                .bank
                .as_mut()
                .and_then(|bank| bank.clip(TEXT_DRAW_ITEM));
        }
        self.text_draw_clip.clone()
    }

    /// Whether the text-draw sound is wanted now.
    #[cfg(test)]
    #[must_use]
    pub fn text_drawing(&self) -> bool {
        self.text_draw_on
    }

    pub fn play_accent(&mut self, item: u32) {
        self.play(Arrival {
            item,
            level: ACCENT_LEVEL,
            stand_in: true,
            kind: Kind::Effects,
        });
    }

    /// Play one sound at the original's level.
    pub fn play(&mut self, arrival: Arrival) {
        if !self.available() {
            return;
        }
        let Some(bank) = &mut self.bank else {
            return;
        };
        let Some(clip) = bank.clip(arrival.item) else {
            return;
        };
        let gain = (arrival.level as f32 / FULL_LEVEL) * self.volume;
        let Ok(mut voices) = self.voices.lock() else {
            return;
        };
        if voices.playing.len() >= MAX_VOICES {
            voices.playing.remove(0);
        }
        voices.playing.push(Voice {
            clip,
            position: 0.0,
            gain,
            heard: Heard::new(arrival.kind),
        });
        drop(voices);
        self.history.push(arrival);
    }
}

impl Default for ShellSound {
    fn default() -> Self {
        Self::new()
    }
}

/// **The text-draw sound never outlives the shell**: the client closing, or
/// the shell handing over to a mission, ends it with the player, whatever
/// the output stream does last.
impl Drop for ShellSound {
    fn drop(&mut self) {
        if let Ok(mut voices) = self.voices.lock() {
            voices.text_draw = None;
        }
    }
}

fn open_stream(voices: &Arc<Mutex<Voices>>, failed: &Arc<AtomicBool>) -> Option<cpal::Stream> {
    let device = cpal::default_host().default_output_device()?;
    let supported = device.default_output_config().ok()?;
    let config = supported.config();
    let stream = match supported.sample_format() {
        cpal::SampleFormat::F32 => build::<f32>(&device, &config, voices.clone(), failed.clone()),
        cpal::SampleFormat::I16 => build::<i16>(&device, &config, voices.clone(), failed.clone()),
        cpal::SampleFormat::U16 => build::<u16>(&device, &config, voices.clone(), failed.clone()),
        cpal::SampleFormat::I32 => build::<i32>(&device, &config, voices.clone(), failed.clone()),
        _ => return None,
    }
    .ok()?;
    stream.play().ok()?;
    Some(stream)
}

fn build<T: cpal::SizedSample + cpal::FromSample<f32>>(
    device: &cpal::Device,
    config: &cpal::StreamConfig,
    voices: Arc<Mutex<Voices>>,
    failed: Arc<AtomicBool>,
) -> Result<cpal::Stream, cpal::BuildStreamError> {
    let channels = usize::from(config.channels);
    let rate = config.sample_rate.0;
    let mut scratch = Vec::new();
    device.build_output_stream(
        config,
        move |out: &mut [T], _: &cpal::OutputCallbackInfo| {
            if crate::lifecycle::silence_if_off_screen(out) {
                return;
            }
            scratch.resize(out.len(), 0.0);
            voices
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .render(&mut scratch, channels, rate);
            for (out, &sample) in out.iter_mut().zip(&scratch) {
                *out = T::from_sample(sample);
            }
        },
        move |e| {
            failed.store(true, Ordering::Relaxed);
            eprintln!("shell sound: {e}");
        },
        None,
    )
}

/// `--selftest-shell-sound`: every one-shot this client wires, heard without
/// flying, in the order a player would meet them.
///
/// **This is the instrument for the calibration sweep.** The levels are the
/// original's and nobody has yet judged them against this client's music and
/// against each other; this plays each one at its recovered level, prints
/// what it played, and leaves a gap long enough to hear it. Run it with
/// `MERCS_SHELL_SOUND_VOLUME` set to try a master, and with `MERCS_MUSIC=off`
/// to hear the sounds alone.
///
/// It reports rather than asserts: a machine with no output device or no
/// original install is a legitimate answer and says so.
pub fn selftest() {
    let mut sound = ShellSound::new();
    if !sound.available() {
        println!(
            "selftest-shell-sound: nothing to play — {}",
            sound.describe()
        );
        return;
    }
    println!(
        "selftest-shell-sound: each at its recovered level, MERCS_SHELL_SOUND_VOLUME scales them together"
    );
    let walk = [
        (
            Screen::MercNet,
            false,
            "the MercNet panel (a chime, stand-in)",
        ),
        (
            Screen::NewCareer,
            false,
            "the new-career screen (the callsign line)",
        ),
        (Screen::Contracts, false, "the contracts board"),
        (Screen::Personnel, false, "the hiring hall"),
        (Screen::Briefing, false, "the Dropship briefing panel"),
        (Screen::Contracts, true, "the contracts board, deployed"),
    ];
    for (screen, deployed, what) in walk {
        let Some(arrival) = arrival(screen, deployed) else {
            println!("  {what:<44} silent");
            continue;
        };
        let seconds = sound
            .bank
            .as_mut()
            .and_then(|b| b.clip(arrival.item))
            .map_or(0.0, |c| c.frames() as f32 / c.rate as f32);
        println!(
            "  {what:<44} item {:>3} at level {:>3}  {seconds:.2}s{}",
            arrival.item,
            arrival.level,
            if arrival.stand_in { "  [stand-in]" } else { "" },
        );
        sound.play(arrival);
        // Long enough for the sound plus a breath, so two do not run together
        // and the level of each can be judged on its own.
        std::thread::sleep(std::time::Duration::from_secs_f32(seconds + 0.6));
    }
    println!("selftest-shell-sound: played {}", sound.history().len());

    // **Then the rooms**, which is the half the calibration pass is really
    // about: a bed is heard against the one before it, so the walk moves
    // between rooms rather than playing each from silence.
    println!("\nselftest-shell-sound: the room beds, {SECONDS_PER_ROOM:.0}s each");
    let rooms = [
        (Screen::Title, false, "the main menu"),
        (Screen::Bridge, false, "the Starport"),
        (Screen::Contracts, false, "the office"),
        (Screen::Store, false, "the arms dealer"),
        (Screen::Hangar, false, "the Mech bay"),
        (Screen::MechLab, false, "the lab"),
        (Screen::Repair, false, "the repair bay"),
        (Screen::Briefing, false, "the briefing"),
        (Screen::SaveLoad, false, "save and load"),
        (Screen::Bridge, true, "the Dropship, deployed"),
        (Screen::Salvage, false, "salvage — silent in the original"),
    ];
    for (screen, deployed, what) in rooms {
        sound.set_bed(bed(screen, deployed));
        match sound.playing_bed() {
            Some(bed) => {
                let seconds = sound
                    .bank
                    .as_mut()
                    .and_then(|b| b.clip(bed.item))
                    .map_or(0.0, |c| c.frames() as f32 / c.rate as f32);
                println!(
                    "  {what:<44} item {:>3} at level {:>3}  {seconds:.2}s loop{}",
                    bed.item,
                    bed.level,
                    if bed.level_supplied {
                        "  [level supplied, ADR 0031]"
                    } else {
                        ""
                    },
                );
            }
            None => println!("  {what:<44} no bed"),
        }
        std::thread::sleep(std::time::Duration::from_secs_f32(SECONDS_PER_ROOM));
    }
    sound.set_bed(None);
    std::thread::sleep(std::time::Duration::from_secs_f32(FADE_SECONDS + 0.1));

    // **The doors**, which are one-shots on a movement rather than a screen.
    println!(
        "
selftest-shell-sound: the doors"
    );
    for which in [
        crate::shell_navigation::Door::PortOffice,
        crate::shell_navigation::Door::PortShip,
        crate::shell_navigation::Door::OfficeBay,
    ] {
        let arrival = door(which);
        let seconds = sound.seconds_of(arrival.item).unwrap_or(0.0);
        println!(
            "  {:<44} item {:>3} at level {:>3}  {seconds:.2}s",
            format!("{which:?}"),
            arrival.item,
            arrival.level
        );
        sound.play(arrival);
        std::thread::sleep(std::time::Duration::from_secs_f32(seconds + 0.4));
    }

    // **The chatter**, under the room it belongs to, for as long as it takes
    // to hear a few draws. This is the part that cannot be judged from a
    // table: how often something actually speaks.
    for (screen, what) in [
        (Screen::Hangar, "the Mech bay"),
        (Screen::Bridge, "the Starport"),
    ] {
        let Some(table) = chatter(screen, false) else {
            continue;
        };
        let pauses = table.iter().filter(|i| **i == SILENCE_ITEM).count();
        println!(
            "
selftest-shell-sound: {what}'s chatter — {} entries, {pauses} of them pauses, under its bed for {CHATTER_SECONDS:.0}s",
            table.len()
        );
        sound.set_bed(bed(screen, false));
        sound.showing = Some((screen, false));
        sound.chatter = None;
        sound.chatter_free_at = None;
        let until = std::time::Instant::now() + std::time::Duration::from_secs_f32(CHATTER_SECONDS);
        let mut heard = 0;
        while std::time::Instant::now() < until {
            let before = sound.history().len();
            sound.step_chatter(screen, false, true);
            if sound.history().len() > before {
                let item = sound.history().last().map_or(0, |a| a.item);
                let seconds = sound.seconds_of(item).unwrap_or(0.0);
                println!("    item {item:>3}  {seconds:.2}s");
                heard += 1;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        println!("    {heard} heard in {CHATTER_SECONDS:.0}s");
        sound.set_bed(None);
        std::thread::sleep(std::time::Duration::from_secs_f32(FADE_SECONDS + 0.1));
    }
}

/// Long enough to hear the chatter's rhythm, which is several draws including
/// the pauses it is mostly made of.
const CHATTER_SECONDS: f32 = 45.0;

/// Long enough to hear a bed settle, loop at least once, and be judged
/// against the room before it.
const SECONDS_PER_ROOM: f32 = 6.0;

/// `--export-shell-sounds`: write every one of the archive's sounds out as a
/// plain `.wav`, so the owner can play them and name the one he means.
///
/// The MercNet panel has no recovered sound — the original launches a separate
/// program for it — so the chime there is a choice, and two guesses have now
/// missed. This is the way to stop guessing: he listens and names a number.
///
/// **Local only.** These are original content and go to `out/`, which is
/// ignored, per `docs/research-protocol.md`. Nothing here is committed.
pub fn export() {
    let mut bank = match Bank::open() {
        Ok(bank) => bank,
        Err(error) => {
            eprintln!("export-shell-sounds: {error}");
            return;
        }
    };
    let dir = std::path::Path::new("out/shell-sound-audition");
    // **Emptied first**, because the filenames carry what each sound is bound
    // to and a re-export after a binding moves would otherwise leave the old
    // name beside the new one, saying two different things about one item.
    if dir.is_dir()
        && let Err(error) = std::fs::remove_dir_all(dir)
    {
        eprintln!("export-shell-sounds: {}: {error}", dir.display());
        return;
    }
    if let Err(error) = std::fs::create_dir_all(dir) {
        eprintln!("export-shell-sounds: {}: {error}", dir.display());
        return;
    }
    // What this client already binds each item to, so a file that is already
    // spoken for is obvious and the unbound ones stand out.
    let mut role: std::collections::HashMap<u32, String> = std::collections::HashMap::new();
    for screen in EVERY_SCREEN {
        for deployed in [false, true] {
            let tail = if deployed { "-deployed" } else { "" };
            if let Some(a) = arrival(screen, deployed) {
                role.entry(a.item)
                    .or_insert_with(|| format!("says-{screen:?}{tail}").to_lowercase());
            }
            if let Some(b) = bed(screen, deployed) {
                role.entry(b.item)
                    .or_insert_with(|| format!("bed-{screen:?}{tail}").to_lowercase());
            }
        }
    }
    let mut written = 0;
    let mut index = String::from(
        "The shell's sounds, from DATABASE.MW2 items 49-121.
         Play these and name the number that is the MercNet terminal's start-up.

",
    );
    for item in 49..=121u32 {
        let Some(clip) = bank.clip(item) else {
            continue;
        };
        let seconds = clip.frames() as f32 / clip.rate as f32;
        let channels = if clip.channels == 2 { "stereo" } else { "mono" };
        let role = role.get(&item).map_or("unbound", String::as_str);
        let name = format!(
            "{item:03}_{seconds:05.2}s_{}Hz_{channels}_{role}.wav",
            clip.rate
        );
        match std::fs::write(dir.join(&name), wav(&clip)) {
            Ok(()) => {
                index.push_str(&format!(
                    "{name}
"
                ));
                written += 1;
            }
            Err(error) => eprintln!("export-shell-sounds: {name}: {error}"),
        }
    }
    let _ = std::fs::write(dir.join("index.txt"), &index);
    println!("export-shell-sounds: {written} files in {}", dir.display());
    println!("  the short ones are the candidates; the name carries length, rate and use");
}

/// A seed that differs run to run, so the chatter does not open on the same
/// draws every session. See [`ShellSound::seed`].
fn fresh_seed() -> u32 {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.subsec_nanos() ^ d.as_secs() as u32);
    // Xorshift stalls at zero, so never hand it one.
    (nanos ^ 0x9E37_79B9) | 1
}

/// A `Clip` back out as a 16-bit PCM `RIFF`/`WAVE`.
fn wav(clip: &Clip) -> Vec<u8> {
    let channels = clip.channels as u16;
    let bits = 16u16;
    let block = channels * bits / 8;
    let byte_rate = clip.rate * u32::from(block);
    let data: Vec<u8> = clip
        .samples
        .iter()
        .flat_map(|s| {
            let v = (s.clamp(-1.0, 1.0) * 32767.0) as i16;
            v.to_le_bytes()
        })
        .collect();
    let mut out = Vec::with_capacity(44 + data.len());
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data.len() as u32).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&channels.to_le_bytes());
    out.extend_from_slice(&clip.rate.to_le_bytes());
    out.extend_from_slice(&byte_rate.to_le_bytes());
    out.extend_from_slice(&block.to_le_bytes());
    out.extend_from_slice(&bits.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&(data.len() as u32).to_le_bytes());
    out.extend_from_slice(&data);
    out
}

/// Every screen this client can show. Kept beside [`export`] so the roles it
/// prints cannot go stale when a screen is added.
const EVERY_SCREEN: [Screen; 21] = [
    Screen::Cinematic,
    Screen::Title,
    Screen::NewCareer,
    Screen::Bridge,
    Screen::MercNet,
    Screen::Contracts,
    Screen::Briefing,
    Screen::Departure,
    Screen::Takeoff,
    Screen::Personnel,
    Screen::Hangar,
    Screen::MechLab,
    Screen::Store,
    Screen::Repair,
    Screen::Coop,
    Screen::Debrief,
    Screen::Salvage,
    Screen::Ending,
    Screen::Options,
    Screen::SaveLoad,
    Screen::Mission,
];

#[cfg(test)]
mod tests;
