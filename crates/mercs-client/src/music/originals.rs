//! **The player's own copy of the original soundtrack**, from a folder they
//! name (`MERCS_ORIGINAL_MUSIC`, or the Options page's folder): what Classic
//! plays for a mission's CD track. Never committed and never shipped.
//!
//! The owner, 2026-10-13: "I have them all in Ogg Vorbis format (we may want
//! to support a few different formats for importing other user's collections
//! of these tracks as they may be stored in other ways, the track order
//! should be correct though, hopefully track 1 or filename starting 01 should
//! be scalpel, for example if they have saved it all correctly)".
//!
//! **Ordering.** A file's number is its track-number tag where it has one,
//! else the number its file name opens with, else the number after the
//! word "Track" in its name (`MW2 Mercenaries - Track 02.flac`; the owner's
//! Q19 of stage 1: "Yes. And if the track number metadata is present, that
//! can be used too."). **Where the tag and the name disagree, the tag
//! wins**, and the log says how many did. A collection holding a 1 is
//! numbered from one, the disc's data track left out, so **01 (Scalpel)
//! plays for CD track 2** and 21 for CD 22. A collection with no 1 and a 22
//! is a rip that kept the disc's own numbers, data track and all, so 02 is
//! CD track 2. Anything else is **refused on the log rather than guessed**:
//! numbered from 02 without a 22 could be either (the disc's numbers, or a
//! set from one missing Scalpel), and two files claiming one number leave
//! that number unplayed.
//!
//! **Formats.** Ogg Vorbis, FLAC, MP3 and WAV through `symphonia`, which the
//! owner approved ("Symphonia should be fine given that we'll be open-source
//! as well"); Opus through the vendored libopus the remade set plays on.
//! Both sit behind [`super::decode::Decode`].

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use symphonia::core::audio::SampleBuffer;
use symphonia::core::codecs::{CODEC_TYPE_NULL, DecoderOptions};
use symphonia::core::errors::Error as SymphoniaError;
use symphonia::core::formats::{FormatOptions, FormatReader};
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::{MetadataOptions, MetadataRevision, StandardTagKey};
use symphonia::core::probe::Hint;

use super::decode::Decode;

/// The extensions a collection is read for.
pub const EXTENSIONS: [&str; 7] = ["ogg", "oga", "flac", "mp3", "wav", "opus", "wave"];

/// The CD tracks a mission can name: the disc's audio tracks.
pub const FIRST_CD_TRACK: u8 = 2;
pub const LAST_CD_TRACK: u8 = 22;

/// How a collection's numbers map onto the disc's tracks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Numbering {
    /// 01 is Scalpel, CD track 2: the data track left out.
    FromOne,
    /// 02 is Scalpel, CD track 2: a rip that kept the disc's numbers.
    AsTheDisc,
}

impl Numbering {
    #[must_use]
    pub fn words(self) -> &'static str {
        match self {
            Self::FromOne => "numbered from 01 (01 is CD track 2)",
            Self::AsTheDisc => "numbered as the disc (02 is CD track 2)",
        }
    }
}

/// One file as found: its path, its title, and the numbers it offers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    pub path: PathBuf,
    pub title: String,
    /// The track-number tag, where the file carries one.
    pub tag: Option<u32>,
    /// The number its file name opens with.
    pub leading: Option<u32>,
    /// The number after the word "Track" in its file name.
    pub named: Option<u32>,
}

impl Found {
    /// The tag where present, else the number the file name opens with,
    /// else the one after "Track".
    #[must_use]
    pub fn number(&self) -> Option<u32> {
        self.tag.or(self.leading).or(self.named).filter(|n| *n > 0)
    }

    /// The file name's own number, where it has one: what a tag can
    /// disagree with.
    #[must_use]
    pub fn name_number(&self) -> Option<u32> {
        self.leading.or(self.named)
    }
}

/// A collection, ordered onto the disc's tracks, and what was refused.
#[derive(Debug, Clone, Default)]
pub struct Collection {
    pub root: PathBuf,
    pub numbering: Option<Numbering>,
    /// By CD track.
    pub tracks: BTreeMap<u8, Found>,
    /// What the log says was left out, and why.
    pub refusals: Vec<String>,
    /// The whole collection was refused: its numbering is ambiguous.
    pub refused: Option<String>,
    /// Files whose track-number tag and file name name different numbers;
    /// each was ordered by its tag.
    pub disagreements: Vec<String>,
}

impl Collection {
    /// One line for the log and the Options page.
    #[must_use]
    pub fn summary(&self) -> String {
        if let Some(why) = &self.refused {
            return format!("{}: refused, {why}", self.root.display());
        }
        let numbering = self.numbering.map_or("", Numbering::words);
        let mut line = format!(
            "{}: {} of the 21 CD tracks, {numbering}",
            self.root.display(),
            self.tracks.len()
        );
        if !self.refusals.is_empty() {
            line.push_str(&format!("; {} refused", self.refusals.len()));
        }
        if !self.disagreements.is_empty() {
            line.push_str(&format!(
                "; {} whose tag and name disagree, ordered by the tag",
                self.disagreements.len()
            ));
        }
        line
    }

    /// The file for a CD track, if the collection has one it can stand by.
    #[must_use]
    pub fn for_cd(&self, cd: u8) -> Option<&Found> {
        if self.refused.is_some() {
            return None;
        }
        self.tracks.get(&cd)
    }
}

/// The number a file name opens with: `01 Scalpel.ogg`, `01_Scalpel`,
/// `01-scalpel`, `Track 01` is not one (it opens with a word).
#[must_use]
pub fn leading_number(stem: &str) -> Option<u32> {
    let digits: String = stem.chars().take_while(char::is_ascii_digit).collect();
    if digits.is_empty() || digits.len() > 3 {
        return None;
    }
    digits.parse().ok()
}

/// The number after the word "Track" in a file name: `MW2 Mercenaries -
/// Track 02`, `track_2`, `Track-02 Scalpel`. The word must stand on its own
/// (`Soundtrack 2` is not one), and the last such word counts.
#[must_use]
pub fn track_word_number(stem: &str) -> Option<u32> {
    let lower = stem.to_ascii_lowercase();
    let bytes = lower.as_bytes();
    let mut found = None;
    let mut from = 0;
    while let Some(at) = lower[from..].find("track").map(|i| i + from) {
        from = at + 5;
        if at > 0 && bytes[at - 1].is_ascii_alphanumeric() {
            continue;
        }
        let rest = lower[at + 5..].trim_start_matches([' ', '_', '-', '.', '#']);
        let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
        if !digits.is_empty() && digits.len() <= 3 {
            found = digits.parse().ok();
        }
    }
    found
}

/// A track-number tag's value: `3`, `03`, `3/21`.
#[must_use]
pub fn tag_number(value: &str) -> Option<u32> {
    let trimmed = value.trim_matches(|c: char| c == '\0' || c.is_whitespace());
    let head = trimmed.split('/').next()?.trim();
    head.parse().ok()
}

/// **Order a collection onto the disc's tracks**, by the rules in the module
/// header. Pure, so every rule is tested without a file.
#[must_use]
pub fn order(root: &Path, found: Vec<Found>) -> Collection {
    let mut collection = Collection {
        root: root.to_path_buf(),
        ..Collection::default()
    };
    let mut by_number: BTreeMap<u32, Vec<Found>> = BTreeMap::new();
    for file in found {
        if let (Some(tag), Some(name)) = (file.tag, file.name_number())
            && tag != name
        {
            collection.disagreements.push(format!(
                "{}: tagged {tag:02}, named {name:02}; the tag counts",
                file.path.display()
            ));
        }
        match file.number() {
            Some(number) => by_number.entry(number).or_default().push(file),
            None => collection.refusals.push(format!(
                "{}: no track-number tag and no leading number",
                file.path.display()
            )),
        }
    }
    if by_number.is_empty() {
        if !collection.refusals.is_empty() {
            collection.refused = Some("no file carries a track number".to_string());
        }
        return collection;
    }
    let lowest = *by_number.keys().next().expect("not empty");
    let highest = *by_number.keys().next_back().expect("not empty");
    let holds_last = by_number.contains_key(&u32::from(LAST_CD_TRACK));
    let numbering = if by_number.contains_key(&1) {
        if holds_last {
            collection.refused = Some(
                "it holds both 01 and 22, which no numbering of the 21 tracks does".to_string(),
            );
            return collection;
        }
        Numbering::FromOne
    } else if holds_last {
        Numbering::AsTheDisc
    } else {
        collection.refused = Some(format!(
            "it is numbered {lowest:02} to {highest:02} with neither 01 nor 22, so it could be the disc's own numbers or a set from 01 that lacks its first; number Scalpel 01 (or keep the disc's 02 to 22, all of them)"
        ));
        return collection;
    };
    collection.numbering = Some(numbering);
    for (number, files) in by_number {
        let cd = match numbering {
            Numbering::FromOne => number + 1,
            Numbering::AsTheDisc => number,
        };
        let Some(cd) = u8::try_from(cd)
            .ok()
            .filter(|cd| (FIRST_CD_TRACK..=LAST_CD_TRACK).contains(cd))
        else {
            collection.refusals.push(format!(
                "{number:02}: no CD track {cd} on the disc ({} file{})",
                files.len(),
                if files.len() == 1 { "" } else { "s" }
            ));
            continue;
        };
        if files.len() > 1 {
            collection.refusals.push(format!(
                "{number:02}: {} files claim it ({}), so CD track {cd} plays none of them",
                files.len(),
                files
                    .iter()
                    .map(|f| f
                        .path
                        .file_name()
                        .map_or_else(String::new, |n| n.to_string_lossy().into_owned()))
                    .collect::<Vec<_>>()
                    .join(", ")
            ));
            continue;
        }
        collection
            .tracks
            .insert(cd, files.into_iter().next().expect("one"));
    }
    collection
}

/// **Read a folder**: every file with a known extension, its tags read
/// where `symphonia` can, then [`order`]ed. A folder that does not open is a
/// collection refused, said once.
#[must_use]
pub fn scan(root: &Path) -> Collection {
    let entries = match std::fs::read_dir(root) {
        Ok(entries) => entries,
        Err(error) => {
            return Collection {
                root: root.to_path_buf(),
                refused: Some(format!("the folder does not open ({error})")),
                ..Collection::default()
            };
        }
    };
    let mut found = Vec::new();
    let mut paths: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
    paths.sort();
    for path in paths {
        let Some(extension) = path
            .extension()
            .and_then(|e| e.to_str())
            .map(str::to_ascii_lowercase)
        else {
            continue;
        };
        if !EXTENSIONS.contains(&extension.as_str()) || !path.is_file() {
            continue;
        }
        let stem = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or_default()
            .to_string();
        let tags = read_tags(&path, &extension);
        found.push(Found {
            title: tags.title.unwrap_or_else(|| {
                stem.trim_start_matches(|c: char| {
                    c.is_ascii_digit() || c == ' ' || c == '_' || c == '-' || c == '.'
                })
                .replace('_', " ")
            }),
            tag: tags.track,
            leading: leading_number(&stem),
            named: track_word_number(&stem),
            path,
        });
    }
    order(root, found)
}

#[derive(Default)]
struct Tags {
    track: Option<u32>,
    title: Option<String>,
}

fn take_tags(revision: &MetadataRevision, tags: &mut Tags) {
    for tag in revision.tags() {
        match tag.std_key {
            Some(StandardTagKey::TrackNumber) if tags.track.is_none() => {
                tags.track = tag_number(&tag.value.to_string());
            }
            Some(StandardTagKey::TrackTitle) if tags.title.is_none() => {
                // RIFF INFO strings carry their terminator.
                let value = tag.value.to_string();
                let title = value.trim_matches(|c: char| c == '\0' || c.is_whitespace());
                if !title.is_empty() {
                    tags.title = Some(title.to_string());
                }
            }
            _ => {}
        }
    }
}

/// A file's track number and title, from whatever tags `symphonia` reads:
/// ID3 ahead of an MP3, the container's own (Vorbis comments, FLAC's) after.
fn read_tags(path: &Path, extension: &str) -> Tags {
    let mut tags = Tags::default();
    let Ok(file) = std::fs::File::open(path) else {
        return tags;
    };
    let stream = MediaSourceStream::new(Box::new(file), Default::default());
    let mut hint = Hint::new();
    hint.with_extension(extension);
    let Ok(mut probed) = symphonia::default::get_probe().format(
        &hint,
        stream,
        &FormatOptions::default(),
        &MetadataOptions::default(),
    ) else {
        return tags;
    };
    if let Some(metadata) = probed.metadata.get()
        && let Some(revision) = metadata.current()
    {
        take_tags(revision, &mut tags);
    }
    if let Some(revision) = probed.format.metadata().current() {
        take_tags(revision, &mut tags);
    }
    tags
}

/// **Open a file of the collection** behind the decoder seam: Opus on the
/// vendored libopus, everything else on `symphonia`.
pub fn open(path: &Path) -> Result<Box<dyn Decode>, String> {
    let extension = path
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase)
        .unwrap_or_default();
    if extension == "opus" {
        let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
        let track =
            super::track::Track::open(&bytes).map_err(|e| format!("{}: {e}", path.display()))?;
        return Ok(Box::new(track));
    }
    Ok(Box::new(Symphonia::open(path)?))
}

/// One file decoded by `symphonia`, a packet at a time.
pub struct Symphonia {
    path: PathBuf,
    format: Box<dyn FormatReader>,
    decoder: Box<dyn symphonia::core::codecs::Decoder>,
    track: u32,
    rate: u32,
    frames: Option<u64>,
    pending: Vec<[f32; 2]>,
    taken: usize,
    done: bool,
}

impl Symphonia {
    pub fn open(path: &Path) -> Result<Self, String> {
        let named = |e: SymphoniaError| format!("{}: {e}", path.display());
        let file = std::fs::File::open(path).map_err(|e| format!("{}: {e}", path.display()))?;
        let stream = MediaSourceStream::new(Box::new(file), Default::default());
        let mut hint = Hint::new();
        if let Some(extension) = path.extension().and_then(|e| e.to_str()) {
            hint.with_extension(extension);
        }
        let probed = symphonia::default::get_probe()
            .format(
                &hint,
                stream,
                // Gapless: an MP3's encoder delay and padding are trimmed,
                // so a loop does not carry a click of silence.
                &FormatOptions {
                    enable_gapless: true,
                    ..FormatOptions::default()
                },
                &MetadataOptions::default(),
            )
            .map_err(named)?;
        let format = probed.format;
        let track = format
            .tracks()
            .iter()
            .find(|t| t.codec_params.codec != CODEC_TYPE_NULL)
            .ok_or_else(|| format!("{}: no audio track", path.display()))?;
        let rate = track
            .codec_params
            .sample_rate
            .ok_or_else(|| format!("{}: no sample rate", path.display()))?;
        let frames = track.codec_params.n_frames;
        let id = track.id;
        let decoder = symphonia::default::get_codecs()
            .make(&track.codec_params, &DecoderOptions::default())
            .map_err(named)?;
        Ok(Self {
            path: path.to_path_buf(),
            format,
            decoder,
            track: id,
            rate,
            frames,
            pending: Vec::new(),
            taken: 0,
            done: false,
        })
    }

    /// Decode the next packet of the track into `pending`. False at the end.
    fn next(&mut self) -> Result<bool, String> {
        loop {
            let packet = match self.format.next_packet() {
                Ok(packet) => packet,
                Err(SymphoniaError::IoError(e))
                    if e.kind() == std::io::ErrorKind::UnexpectedEof =>
                {
                    return Ok(false);
                }
                Err(SymphoniaError::ResetRequired) => return Ok(false),
                Err(e) => return Err(format!("{}: {e}", self.path.display())),
            };
            if packet.track_id() != self.track {
                continue;
            }
            match self.decoder.decode(&packet) {
                Ok(decoded) => {
                    let spec = *decoded.spec();
                    let channels = spec.channels.count();
                    if channels == 0 {
                        continue;
                    }
                    let mut samples = SampleBuffer::<f32>::new(decoded.capacity() as u64, spec);
                    samples.copy_interleaved_ref(decoded);
                    self.pending.clear();
                    self.taken = 0;
                    for frame in samples.samples().chunks_exact(channels) {
                        let left = frame[0];
                        let right = if channels > 1 { frame[1] } else { left };
                        self.pending.push([left, right]);
                    }
                    return Ok(true);
                }
                // A damaged packet is skipped, as players do.
                Err(SymphoniaError::DecodeError(_)) => {}
                Err(e) => return Err(format!("{}: {e}", self.path.display())),
            }
        }
    }
}

impl Decode for Symphonia {
    fn rate(&self) -> u32 {
        self.rate
    }

    fn fill(&mut self, out: &mut Vec<[f32; 2]>, frames: usize) -> Result<usize, String> {
        let mut produced = 0;
        while produced < frames && !self.done {
            if self.taken >= self.pending.len() && !self.next()? {
                self.done = true;
                break;
            }
            let take = (self.pending.len() - self.taken).min(frames - produced);
            out.extend_from_slice(&self.pending[self.taken..self.taken + take]);
            self.taken += take;
            produced += take;
        }
        Ok(produced)
    }

    fn finished(&self) -> bool {
        self.done && self.taken >= self.pending.len()
    }

    /// To the first frame: the file opened again, which is the first decode
    /// exactly, where a format's seek to zero need not land on frame zero
    /// (an MP3's gapless trim, a FLAC's seek table).
    fn rewind(&mut self) -> Result<(), String> {
        *self = Self::open(&self.path.clone())?;
        Ok(())
    }

    fn seconds(&self) -> f64 {
        self.frames.map_or(0.0, |n| n as f64 / f64::from(self.rate))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(name: &str, tag: Option<u32>) -> Found {
        let stem = Path::new(name)
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or_default()
            .to_string();
        Found {
            path: PathBuf::from(name),
            title: stem.clone(),
            tag,
            leading: leading_number(&stem),
            named: track_word_number(&stem),
        }
    }

    fn cd_of(collection: &Collection, cd: u8) -> Option<String> {
        collection
            .for_cd(cd)
            .map(|f| f.path.to_string_lossy().into_owned())
    }

    /// Audit step: 5 tests folded into one; each block is one of them, named in its
    /// assertion messages.
    #[test]
    fn a_collection_is_ordered_onto_the_disc_by_its_numbers() {
        // a_file_name_and_a_tag_give_up_their_numbers
        {
            assert_eq!(
                leading_number("01 Scalpel"),
                Some(1),
                "a_file_name_and_a_tag_give_up_their_numbers"
            );
            assert_eq!(
                leading_number("01_Scalpel"),
                Some(1),
                "a_file_name_and_a_tag_give_up_their_numbers"
            );
            assert_eq!(
                leading_number("21-opening"),
                Some(21),
                "a_file_name_and_a_tag_give_up_their_numbers"
            );
            assert_eq!(
                leading_number("Track 01"),
                None,
                "a_file_name_and_a_tag_give_up_their_numbers"
            );
            assert_eq!(
                leading_number("Scalpel"),
                None,
                "a_file_name_and_a_tag_give_up_their_numbers"
            );
            assert_eq!(
                leading_number("20260101 rip"),
                None,
                "a_file_name_and_a_tag_give_up_their_numbers: a date is not a track"
            );
            assert_eq!(
                tag_number("3"),
                Some(3),
                "a_file_name_and_a_tag_give_up_their_numbers"
            );
            assert_eq!(
                tag_number(" 03/21 "),
                Some(3),
                "a_file_name_and_a_tag_give_up_their_numbers"
            );
            assert_eq!(
                tag_number("7\0"),
                Some(7),
                "a_file_name_and_a_tag_give_up_their_numbers: a RIFF string's terminator"
            );
            assert_eq!(
                tag_number("three"),
                None,
                "a_file_name_and_a_tag_give_up_their_numbers"
            );
        }
        // a_collection_from_one_plays_01_for_cd_track_2
        // **01 is Scalpel, CD track 2**, the owner's rule, and the tag is read
        // before the file name.
        {
            let files = (1..=21)
                .map(|n| found(&format!("{n:02} Track.ogg"), None))
                .collect();
            let collection = order(Path::new("music"), files);
            assert_eq!(
                collection.numbering,
                Some(Numbering::FromOne),
                "a_collection_from_one_plays_01_for_cd_track_2"
            );
            assert_eq!(
                collection.tracks.len(),
                21,
                "a_collection_from_one_plays_01_for_cd_track_2"
            );
            assert_eq!(
                cd_of(&collection, 2).as_deref(),
                Some("01 Track.ogg"),
                "a_collection_from_one_plays_01_for_cd_track_2"
            );
            assert_eq!(
                cd_of(&collection, 22).as_deref(),
                Some("21 Track.ogg"),
                "a_collection_from_one_plays_01_for_cd_track_2"
            );
            assert_eq!(
                collection.for_cd(1),
                None,
                "a_collection_from_one_plays_01_for_cd_track_2"
            );
            assert!(
                collection.refusals.is_empty(),
                "a_collection_from_one_plays_01_for_cd_track_2"
            );

            // Tags win over names: files named by a ripper's own order, tagged
            // with the disc's.
            let files = vec![
                found("b.flac", Some(2)),
                found("a.flac", Some(1)),
                found("99 c.flac", Some(3)),
            ];
            let collection = order(Path::new("music"), files);
            assert_eq!(
                cd_of(&collection, 2).as_deref(),
                Some("a.flac"),
                "a_collection_from_one_plays_01_for_cd_track_2"
            );
            assert_eq!(
                cd_of(&collection, 3).as_deref(),
                Some("b.flac"),
                "a_collection_from_one_plays_01_for_cd_track_2"
            );
            assert_eq!(
                cd_of(&collection, 4).as_deref(),
                Some("99 c.flac"),
                "a_collection_from_one_plays_01_for_cd_track_2"
            );
        }
        // a_number_after_track_in_a_name_counts
        // **"Track NN" names count** (the owner's Q19 of stage 1): a rip named
        // `MW2 Mercenaries - Track 02.flac` to `Track 22` is numbered as the
        // disc, with no tags; `Soundtrack` is not the word.
        {
            assert_eq!(
                track_word_number("MW2 Mercenaries - Track 02"),
                Some(2),
                "a_number_after_track_in_a_name_counts"
            );
            assert_eq!(
                track_word_number("track_9"),
                Some(9),
                "a_number_after_track_in_a_name_counts"
            );
            assert_eq!(
                track_word_number("TRACK-12 Tick Tock"),
                Some(12),
                "a_number_after_track_in_a_name_counts"
            );
            assert_eq!(
                track_word_number("Track #3"),
                Some(3),
                "a_number_after_track_in_a_name_counts"
            );
            assert_eq!(
                track_word_number("Soundtrack 2"),
                None,
                "a_number_after_track_in_a_name_counts"
            );
            assert_eq!(
                track_word_number("Track Scalpel"),
                None,
                "a_number_after_track_in_a_name_counts"
            );
            assert_eq!(
                track_word_number("Track 01 (Track 05 remix)"),
                Some(5),
                "a_number_after_track_in_a_name_counts: the last such word"
            );
            let files = (2..=22)
                .map(|n| found(&format!("MW2 Mercenaries - Track {n:02}.flac"), None))
                .collect();
            let collection = order(Path::new("rip"), files);
            assert_eq!(
                collection.numbering,
                Some(Numbering::AsTheDisc),
                "a_number_after_track_in_a_name_counts"
            );
            assert_eq!(
                collection.tracks.len(),
                21,
                "a_number_after_track_in_a_name_counts"
            );
            assert_eq!(
                cd_of(&collection, 9).as_deref(),
                Some("MW2 Mercenaries - Track 09.flac"),
                "a_number_after_track_in_a_name_counts"
            );
            assert!(
                collection.disagreements.is_empty(),
                "a_number_after_track_in_a_name_counts"
            );
        }
        // the_tag_wins_over_a_name_that_disagrees
        // **The tag wins where the tag and the name disagree**, either kind
        // of name, and the summary says how many did; where they agree
        // nothing is said.
        {
            // Named as the disc (Track 02 to 22) but tagged from one: the tags
            // number from one, so Track 02 (tagged 1) is CD track 2 all the
            // same, and every file disagrees by one.
            let files = (2..=22)
                .map(|n| found(&format!("Album - Track {n:02}.flac"), Some(n - 1)))
                .collect();
            let collection = order(Path::new("tagged"), files);
            assert_eq!(
                collection.numbering,
                Some(Numbering::FromOne),
                "the_tag_wins_over_a_name_that_disagrees"
            );
            assert_eq!(
                cd_of(&collection, 2).as_deref(),
                Some("Album - Track 02.flac"),
                "the_tag_wins_over_a_name_that_disagrees"
            );
            assert_eq!(
                collection.disagreements.len(),
                21,
                "the_tag_wins_over_a_name_that_disagrees"
            );
            assert!(
                collection
                    .summary()
                    .contains("21 whose tag and name disagree, ordered by the tag"),
                "the_tag_wins_over_a_name_that_disagrees"
            );
            // A leading number against its tag: the tag places it.
            let files = vec![
                found("05 Scalpel.ogg", Some(1)),
                found("02 Snake City.ogg", Some(2)),
            ];
            let collection = order(Path::new("mixed"), files);
            assert_eq!(
                cd_of(&collection, 2).as_deref(),
                Some("05 Scalpel.ogg"),
                "the_tag_wins_over_a_name_that_disagrees"
            );
            assert_eq!(
                collection.disagreements.len(),
                1,
                "the_tag_wins_over_a_name_that_disagrees"
            );
            // Agreeing: nothing said.
            let files = (1..=21)
                .map(|n| found(&format!("{n:02} Track.ogg"), Some(n)))
                .collect();
            let collection = order(Path::new("agree"), files);
            assert!(
                collection.disagreements.is_empty(),
                "the_tag_wins_over_a_name_that_disagrees"
            );
            assert!(
                !collection.summary().contains("disagree"),
                "the_tag_wins_over_a_name_that_disagrees"
            );
        }
        // a_collection_numbered_as_the_disc_plays_02_for_cd_track_2
        // **A rip that kept the data track's number** runs 02 to 22: 02 is
        // Scalpel, CD track 2, and nothing is moved by one.
        {
            let files = (2..=22)
                .map(|n| found(&format!("{n:02} Track.mp3"), None))
                .collect();
            let collection = order(Path::new("rip"), files);
            assert_eq!(
                collection.numbering,
                Some(Numbering::AsTheDisc),
                "a_collection_numbered_as_the_disc_plays_02_for_cd_track_2"
            );
            assert_eq!(
                cd_of(&collection, 2).as_deref(),
                Some("02 Track.mp3"),
                "a_collection_numbered_as_the_disc_plays_02_for_cd_track_2"
            );
            assert_eq!(
                cd_of(&collection, 22).as_deref(),
                Some("22 Track.mp3"),
                "a_collection_numbered_as_the_disc_plays_02_for_cd_track_2"
            );
            assert_eq!(
                collection.tracks.len(),
                21,
                "a_collection_numbered_as_the_disc_plays_02_for_cd_track_2"
            );
        }
    }

    /// Audit step: 3 tests folded into one; each block is one of them, named in its
    /// assertion messages.
    #[test]
    fn a_collection_is_refused_or_left_unplayed_and_says_why() {
        // an_ambiguous_collection_is_refused_and_says_why
        // **Ambiguity is refused, not guessed**: 02 to 21 could be either
        // numbering; 01 beside 22 is neither.
        {
            let files = (2..=21)
                .map(|n| found(&format!("{n:02} Track.wav"), None))
                .collect();
            let collection = order(Path::new("partial"), files);
            assert!(
                collection.refused.is_some(),
                "an_ambiguous_collection_is_refused_and_says_why"
            );
            assert!(
                collection.for_cd(2).is_none() && collection.for_cd(10).is_none(),
                "an_ambiguous_collection_is_refused_and_says_why"
            );
            assert!(
                collection.summary().contains("refused"),
                "an_ambiguous_collection_is_refused_and_says_why"
            );

            let files = vec![found("01 a.ogg", None), found("22 b.ogg", None)];
            let collection = order(Path::new("both"), files);
            assert!(
                collection
                    .refused
                    .as_deref()
                    .is_some_and(|why| why.contains("01 and 22")),
                "an_ambiguous_collection_is_refused_and_says_why"
            );
        }
        // two_files_on_one_number_leave_that_track_unplayed
        // Two files on one number play neither; the rest of the collection
        // stands, and a file with no number is listed and left out.
        {
            let files = vec![
                found("01 Scalpel.ogg", None),
                found("01 Scalpel (remaster).ogg", None),
                found("02 Snake City.ogg", None),
                found("Bonus.ogg", None),
            ];
            let collection = order(Path::new("dupes"), files);
            assert_eq!(
                collection.numbering,
                Some(Numbering::FromOne),
                "two_files_on_one_number_leave_that_track_unplayed"
            );
            assert_eq!(
                collection.for_cd(2),
                None,
                "two_files_on_one_number_leave_that_track_unplayed"
            );
            assert_eq!(
                cd_of(&collection, 3).as_deref(),
                Some("02 Snake City.ogg"),
                "two_files_on_one_number_leave_that_track_unplayed"
            );
            assert_eq!(
                collection.refusals.len(),
                2,
                "two_files_on_one_number_leave_that_track_unplayed: {:?}",
                collection.refusals
            );
            assert!(
                collection
                    .refusals
                    .iter()
                    .any(|r| r.contains("2 files claim")),
                "two_files_on_one_number_leave_that_track_unplayed"
            );
            assert!(
                collection.refusals.iter().any(|r| r.contains("Bonus")),
                "two_files_on_one_number_leave_that_track_unplayed"
            );
        }
        // an_empty_or_missing_folder_has_nothing_to_play
        {
            let collection = order(Path::new("empty"), Vec::new());
            assert!(
                collection.tracks.is_empty() && collection.refused.is_none(),
                "an_empty_or_missing_folder_has_nothing_to_play"
            );
            let missing = scan(Path::new("Z:/no such folder of music"));
            assert!(
                missing.refused.is_some(),
                "an_empty_or_missing_folder_has_nothing_to_play"
            );
        }
    }

    /// A WAV written here, read back through `symphonia` behind the seam:
    /// its rate, its frames, mono spread to both sides, and a rewind that
    /// starts again from the first frame.
    #[test]
    fn a_wav_decodes_behind_the_seam_and_rewinds() {
        let dir = std::env::temp_dir().join(format!("mercs-originals-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("temp dir");
        let path = dir.join("01 Tone.wav");
        let frames = 22_050u32;
        let mut bytes = Vec::new();
        let data_len = frames * 2;
        bytes.extend_from_slice(b"RIFF");
        bytes.extend_from_slice(&(36 + data_len).to_le_bytes());
        bytes.extend_from_slice(b"WAVEfmt ");
        bytes.extend_from_slice(&16u32.to_le_bytes());
        bytes.extend_from_slice(&1u16.to_le_bytes()); // PCM
        bytes.extend_from_slice(&1u16.to_le_bytes()); // mono
        bytes.extend_from_slice(&44_100u32.to_le_bytes());
        bytes.extend_from_slice(&(44_100u32 * 2).to_le_bytes());
        bytes.extend_from_slice(&2u16.to_le_bytes());
        bytes.extend_from_slice(&16u16.to_le_bytes());
        bytes.extend_from_slice(b"data");
        bytes.extend_from_slice(&data_len.to_le_bytes());
        for i in 0..frames {
            let sample = i16::try_from((i % 200) * 100).expect("small");
            bytes.extend_from_slice(&sample.to_le_bytes());
        }
        std::fs::write(&path, &bytes).expect("write the wav");

        let mut track = open(&path).expect("it opens");
        assert_eq!(track.rate(), 44_100);
        assert!((track.seconds() - 0.5).abs() < 1e-6);
        let mut first = Vec::new();
        let mut total = 0;
        while !track.finished() {
            let got = track.fill(&mut first, 4096).expect("decodes");
            if got == 0 {
                break;
            }
            total += got;
        }
        assert_eq!(total, frames as usize);
        assert!(first.iter().all(|[l, r]| l == r), "mono to both sides");
        assert!(first[1][0] > 0.0);
        // A rewind plays the whole track again, frame for frame.
        track.rewind().expect("rewinds");
        let mut again = Vec::new();
        while !track.finished() {
            if track.fill(&mut again, 4096).expect("decodes") == 0 {
                break;
            }
        }
        assert_eq!(again, first);

        let collection = scan(&dir);
        assert_eq!(collection.numbering, Some(Numbering::FromOne));
        assert!(collection.for_cd(2).is_some());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// **A real collection**, where `MERCS_ORIGINAL_MUSIC` names one: every
    /// CD track 2 to 22 found, and each decoded end to end to the length its
    /// container declares, with a rewind that opens on the same frames.
    #[test]
    #[ignore = "reads the player's own collection, named by MERCS_ORIGINAL_MUSIC"]
    fn a_real_collection_orders_onto_the_disc_and_decodes() {
        let Some(root) = std::env::var_os("MERCS_ORIGINAL_MUSIC").map(PathBuf::from) else {
            eprintln!("MERCS_ORIGINAL_MUSIC is not set; skipping");
            return;
        };
        let collection = scan(&root);
        println!("{}", collection.summary());
        for refusal in &collection.refusals {
            println!("refused {refusal}");
        }
        assert!(collection.refused.is_none(), "{}", collection.summary());
        assert_eq!(
            collection.tracks.keys().copied().collect::<Vec<u8>>(),
            (FIRST_CD_TRACK..=LAST_CD_TRACK).collect::<Vec<u8>>()
        );
        for (cd, found) in &collection.tracks {
            let mut track = open(&found.path).expect("opens");
            let declared = (track.seconds() * f64::from(track.rate())).round() as usize;
            let mut first = Vec::new();
            track.fill(&mut first, 4096).expect("decodes");
            let mut produced = first.len();
            let mut frames = Vec::new();
            while !track.finished() {
                frames.clear();
                let got = track.fill(&mut frames, 1 << 16).expect("decodes");
                if got == 0 {
                    break;
                }
                produced += got;
            }
            println!(
                "CD {cd:02}: {} ({}), {produced} frames at {} Hz ({:.2} s)",
                found.title,
                found.path.file_name().unwrap_or_default().to_string_lossy(),
                track.rate(),
                produced as f64 / f64::from(track.rate())
            );
            if declared > 0 {
                assert_eq!(produced, declared, "CD {cd}");
            }
            track.rewind().expect("rewinds");
            let mut again = Vec::new();
            track.fill(&mut again, 4096).expect("decodes");
            assert_eq!(again, first, "CD {cd}: the rewind opens on the same frames");
        }

        // the_owners_folder_plays_08_glittering_gold_for_cd_track_9: the
        // owner's own folder (his Q9 of stage 2), 21 Ogg Vorbis files
        // `01 Scalpel.ogg` to `21 Opening Cinematic.ogg`, tagged 1 to 21.
        // Numbered from one, so `sig2scn1`'s CD track 9 plays `08 Glittering
        // Gold`, as the remade set does, and no tag disagrees with its name.
        // (The same folder, scanned again.)
        {
            let collection = scan(&root);
            println!("{}", collection.summary());
            for (cd, found) in &collection.tracks {
                println!(
                    "CD {cd:02}: {} (tag {:?}, name {:?})",
                    found.path.file_name().unwrap_or_default().to_string_lossy(),
                    found.tag,
                    found.name_number()
                );
            }
            assert_eq!(
                collection.numbering,
                Some(Numbering::FromOne),
                "the_owners_folder_plays_08_glittering_gold_for_cd_track_9"
            );
            assert_eq!(
                collection.tracks.len(),
                21,
                "the_owners_folder_plays_08_glittering_gold_for_cd_track_9"
            );
            assert!(
                collection.disagreements.is_empty(),
                "the_owners_folder_plays_08_glittering_gold_for_cd_track_9: {:?}",
                collection.disagreements
            );
            assert_eq!(
                cd_of(&collection, 9)
                    .as_deref()
                    .map(|p| p.ends_with("08 Glittering Gold.ogg")),
                Some(true),
                "the_owners_folder_plays_08_glittering_gold_for_cd_track_9"
            );
            assert_eq!(
                cd_of(&collection, 2)
                    .as_deref()
                    .map(|p| p.ends_with("01 Scalpel.ogg")),
                Some(true),
                "the_owners_folder_plays_08_glittering_gold_for_cd_track_9"
            );
        }
    }
}
