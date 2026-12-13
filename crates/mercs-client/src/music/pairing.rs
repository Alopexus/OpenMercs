//! **The pairing list**: which remade tracks may follow which when a
//! mission's track plays to its end (wave 5, M10; ADR 0030's amendment,
//! *The roll*).
//!
//! The owner, stage 11: "I'll probably need to author a list of tracks that
//! are allowed to pair with other tracks, as there's a decent bit of
//! variance in their style and we'll want to match similar tracks. You can
//! author the function to do it now and we'll craft the list seperately to
//! be added later." So the list is his, a text file he edits by hand,
//! [`FILE`] in the remade soundtrack's folder (found as that folder is,
//! `crate::bundled::SOUNDTRACK`), or the file [`LIST_LEVER`] names. It
//! ships empty: with no line for a track, that track loops as it did before.
//!
//! The format, by example (the shipped file's comment block says the same):
//!
//! ```text
//! # a comment
//! 08 -> 03, 11
//! 03 Dawn Witch -> 08 Glittering Gold
//! ```
//!
//! One line per track: its number, `->`, the numbers that may follow it,
//! separated by commas. Anything after a number up to the next comma is a
//! label and is ignored (the files' numbers are the tracks' identity, as
//! everywhere in the music). A follower named twice is twice as likely. A
//! line that cannot be read, or a track given two lines, makes **the whole
//! list empty**, said on the log with the line, never a crash; so does a
//! file that is not there.
//!
//! **The choice draws nothing from the simulation.** [`Chooser`] is the
//! music's own generator (SplitMix64), seeded from the clock when the
//! mission's player is made, or from [`SEED_LEVER`]; the seed is logged so a
//! flight's rolls can be heard again.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use super::beds::Number;

/// The list's name in the remade soundtrack's folder.
pub const FILE: &str = "pairing.txt";
/// `MERCS_MUSIC_PAIRING=<file>`: another list, over [`FILE`] beside the set.
pub const LIST_LEVER: &str = "MERCS_MUSIC_PAIRING";
/// `MERCS_MUSIC_ROLL=off` (or `0`, `none`, `classic`): no roll, whatever the
/// list says; every track loops as before M10.
pub const ROLL_LEVER: &str = "MERCS_MUSIC_ROLL";
/// `MERCS_MUSIC_SEED=<integer>`: the roll's seed, over the clock's.
pub const SEED_LEVER: &str = "MERCS_MUSIC_SEED";

/// The tracks that may follow each track.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Pairing {
    followers: BTreeMap<Number, Vec<Number>>,
}

impl Pairing {
    /// Read a list's text. Any line it cannot read is an error naming that
    /// line, and the caller treats the whole list as empty.
    pub fn parse(text: &str) -> Result<Self, String> {
        let text = text.strip_prefix('\u{feff}').unwrap_or(text);
        let mut followers: BTreeMap<Number, Vec<Number>> = BTreeMap::new();
        let mut lines: BTreeMap<Number, usize> = BTreeMap::new();
        for (index, raw) in text.lines().enumerate() {
            let at = index + 1;
            let line = raw.split('#').next().unwrap_or("").trim();
            if line.is_empty() {
                continue;
            }
            let fail = |why: &str| format!("line {at} ({}): {why}", raw.trim());
            let Some((left, right)) = line.split_once("->") else {
                return Err(fail("no \"->\" between a track and its followers"));
            };
            let track = item(left).map_err(|why| fail(&why))?;
            if let Some(first) = lines.get(&track) {
                return Err(fail(&format!(
                    "track {track:02} already has a line (line {first})"
                )));
            }
            let mut after = Vec::new();
            for part in right.split(',') {
                if part.trim().is_empty() {
                    continue;
                }
                after.push(item(part).map_err(|why| fail(&why))?);
            }
            if after.is_empty() {
                return Err(fail(&format!("track {track:02} names no follower")));
            }
            lines.insert(track, at);
            followers.insert(track, after);
        }
        Ok(Self { followers })
    }

    /// Read the list at `path`. Never fails: a missing, unreadable or
    /// malformed file is the empty list, and the line returned says which
    /// and why, for the log.
    #[must_use]
    pub fn read(path: &Path) -> (Self, String) {
        let bytes = match std::fs::read(path) {
            Ok(bytes) => bytes,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                return (
                    Self::default(),
                    format!(
                        "music: no pairing list at {}, so no track rolls into another",
                        path.display()
                    ),
                );
            }
            Err(e) => {
                return (
                    Self::default(),
                    format!(
                        "music: the pairing list {} could not be read ({e}), so it is empty",
                        path.display()
                    ),
                );
            }
        };
        // Labels are ignored, so a file saved in another code page reads
        // the same: only the digits, `->`, `,` and `#` are looked at.
        match Self::parse(&String::from_utf8_lossy(&bytes)) {
            Ok(list) if list.is_empty() => (
                list,
                format!(
                    "music: the pairing list {} is empty, so no track rolls into another",
                    path.display()
                ),
            ),
            Ok(list) => {
                let line = format!(
                    "music: the pairing list {}: {} tracks with followers ({})",
                    path.display(),
                    list.tracks(),
                    list.summary()
                );
                (list, line)
            }
            Err(why) => (
                Self::default(),
                format!(
                    "music: the pairing list {} is malformed, so it is empty and no track rolls: {why}",
                    path.display()
                ),
            ),
        }
    }

    /// The tracks that may follow `track`, as listed (a repeat weighs
    /// double); empty where it has no line.
    #[must_use]
    pub fn followers(&self, track: Number) -> &[Number] {
        self.followers.get(&track).map_or(&[], Vec::as_slice)
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.followers.is_empty()
    }

    /// How many tracks have a line.
    #[must_use]
    pub fn tracks(&self) -> usize {
        self.followers.len()
    }

    /// Every number the list names, on either side, that `present` does
    /// not hold: a follower missing from the set is never chosen.
    #[must_use]
    pub fn missing(&self, present: &[Number]) -> Vec<Number> {
        let mut named: Vec<Number> = self
            .followers
            .iter()
            .flat_map(|(track, after)| std::iter::once(*track).chain(after.iter().copied()))
            .filter(|n| !present.contains(n))
            .collect();
        named.sort_unstable();
        named.dedup();
        named
    }

    /// `08 -> 03 11; 03 -> 08`, for the log.
    #[must_use]
    pub fn summary(&self) -> String {
        self.followers
            .iter()
            .map(|(track, after)| {
                let after: Vec<String> = after.iter().map(|n| format!("{n:02}")).collect();
                format!("{track:02} -> {}", after.join(" "))
            })
            .collect::<Vec<_>>()
            .join("; ")
    }

    /// **The follower**: one of `track`'s listed followers that `playable`
    /// allows, chosen by `chooser`; none where the list names none it
    /// allows, and the track then loops as before.
    pub fn next(
        &self,
        track: Number,
        playable: impl Fn(Number) -> bool,
        chooser: &mut Chooser,
    ) -> Option<Number> {
        let allowed: Vec<Number> = self
            .followers(track)
            .iter()
            .copied()
            .filter(|&n| playable(n))
            .collect();
        chooser.pick(&allowed)
    }
}

/// One number, then optionally a label after white space.
fn item(text: &str) -> Result<Number, String> {
    let text = text.trim();
    let digits = text.chars().take_while(char::is_ascii_digit).count();
    if digits == 0 {
        return Err(format!("\"{text}\" does not start with a track number"));
    }
    let (number, rest) = text.split_at(digits);
    if rest.chars().next().is_some_and(|c| !c.is_whitespace()) {
        return Err(format!(
            "\"{text}\": a label must be parted from its number by a space"
        ));
    }
    match number.parse::<Number>() {
        Ok(0) | Err(_) => Err(format!("\"{number}\" is not a track number (01 to 99)")),
        Ok(n) if n > 99 => Err(format!("\"{number}\" is not a track number (01 to 99)")),
        Ok(n) => Ok(n),
    }
}

/// Where the list is: [`LIST_LEVER`] where set and not empty, else [`FILE`]
/// in `soundtrack`, the folder the remade set was found in.
#[must_use]
pub fn list_path(soundtrack: &Path) -> PathBuf {
    match std::env::var_os(LIST_LEVER).filter(|v| !v.is_empty()) {
        Some(file) => PathBuf::from(file),
        None => soundtrack.join(FILE),
    }
}

/// [`ROLL_LEVER`]'s value: `Some(false)` to switch the roll off,
/// `Some(true)` on, `None` not understood (the roll stays on).
#[must_use]
pub fn lever_roll(value: &str) -> Option<bool> {
    match value.trim().to_ascii_lowercase().as_str() {
        "off" | "0" | "none" | "classic" | "loop" => Some(false),
        "on" | "1" | "enhanced" | "roll" => Some(true),
        _ => None,
    }
}

/// True unless [`ROLL_LEVER`] switches the roll off.
#[must_use]
pub fn roll_on() -> bool {
    std::env::var(ROLL_LEVER)
        .ok()
        .and_then(|v| lever_roll(&v))
        .unwrap_or(true)
}

/// **The roll's own generator**, SplitMix64: outside the simulation's
/// stream, which nothing in the music reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Chooser {
    seed: u64,
    state: u64,
}

impl Chooser {
    #[must_use]
    pub fn new(seed: u64) -> Self {
        Self { seed, state: seed }
    }

    /// [`SEED_LEVER`]'s seed where it is a number, else the clock's, with
    /// where it came from for the log.
    #[must_use]
    pub fn from_env() -> (Self, &'static str) {
        if let Some(seed) = std::env::var(SEED_LEVER)
            .ok()
            .and_then(|v| v.trim().parse::<u64>().ok())
        {
            return (Self::new(seed), SEED_LEVER);
        }
        let clock = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos() as u64);
        (
            Self::new(clock ^ u64::from(std::process::id()).rotate_left(32)),
            "the clock",
        )
    }

    #[must_use]
    pub fn seed(&self) -> u64 {
        self.seed
    }

    fn next(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// One of `from`, evenly; none from nothing.
    pub fn pick(&mut self, from: &[Number]) -> Option<Number> {
        if from.is_empty() {
            return None;
        }
        let at = (self.next() % from.len() as u64) as usize;
        Some(from[at])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The shipped list: its comment block only, so it is empty and reads
    /// without an error. The control: nothing rolls until the owner fills it.
    #[test]
    fn the_shipped_list_is_empty_and_well_formed() {
        let shipped = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .join(crate::bundled::SOUNDTRACK.tree)
            .join(FILE);
        let text = std::fs::read_to_string(&shipped).expect("the shipped list is there");
        assert!(text.starts_with('#'), "it opens with its comment block");
        let list = Pairing::parse(&text).expect("the shipped list reads");
        assert!(list.is_empty(), "shipped with a line: {}", list.summary());
        let (read, line) = Pairing::read(&shipped);
        assert!(read.is_empty());
        assert!(line.contains("is empty"), "{line}");
    }

    /// The format, every spelling the comment block shows.
    #[test]
    fn a_list_reads_its_lines_labels_and_comments() {
        let list = Pairing::parse(
            "\u{feff}# which may follow which\n\
             \n\
             08 -> 03, 11\r\n\
             03 Dawn Witch -> 08 Glittering Gold   # back again\n\
             11 Trojan Horse->11,  ,19 Götterdämmerung, 19\n",
        )
        .expect("reads");
        assert_eq!(list.tracks(), 3);
        assert_eq!(list.followers(8), &[3, 11]);
        assert_eq!(list.followers(3), &[8]);
        assert_eq!(list.followers(11), &[11, 19, 19], "a repeat weighs double");
        assert_eq!(list.followers(1), &[] as &[Number]);
        assert_eq!(list.summary(), "03 -> 08; 08 -> 03 11; 11 -> 11 19 19");
        assert_eq!(list.missing(&(1..=18).collect::<Vec<_>>()), vec![19]);
    }

    /// **A malformed list is empty**, each fault named with its line.
    #[test]
    fn a_malformed_list_is_refused_with_its_line() {
        for (text, says) in [
            ("08 03, 11", "line 1 (08 03, 11): no \"->\""),
            (
                "08 -> 03\n03 ->",
                "line 2 (03 ->): track 03 names no follower",
            ),
            ("08 -> 03\n08 -> 11", "track 08 already has a line (line 1)"),
            (
                "Glittering Gold -> 03",
                "does not start with a track number",
            ),
            ("08 -> 03Dawn", "parted from its number"),
            ("08 -> 0", "\"0\" is not a track number"),
            ("08 -> 300", "\"300\" is not a track number"),
            ("08 -> 100", "\"100\" is not a track number"),
            ("-> 03", "does not start with a track number"),
        ] {
            let error = Pairing::parse(text).expect_err(text);
            assert!(error.contains(says), "{text:?}: {error}");
        }
    }

    /// Missing, malformed and unreadable files are each the empty list and
    /// a line saying so, never a panic.
    #[test]
    fn a_missing_or_malformed_file_reads_as_empty() {
        let dir = std::env::temp_dir().join(format!("mercs-pairing-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("temp dir");
        let missing = dir.join("absent.txt");
        let (list, line) = Pairing::read(&missing);
        assert!(list.is_empty());
        assert!(line.contains("no pairing list"), "{line}");

        let bad = dir.join("bad.txt");
        std::fs::write(&bad, "08 -> 03\nthis is not a line\n").expect("write");
        let (list, line) = Pairing::read(&bad);
        assert!(list.is_empty(), "one bad line empties the list");
        assert!(
            line.contains("malformed") && line.contains("line 2"),
            "{line}"
        );

        // Saved in Windows-1252 by a plain editor: the label's ö is not
        // UTF-8, and the list still reads.
        let ansi = dir.join("ansi.txt");
        std::fs::write(&ansi, b"19 G\xf6tterd\xe4mmerung -> 08\n").expect("write");
        let (list, line) = Pairing::read(&ansi);
        assert_eq!(list.followers(19), &[8], "{line}");

        // A folder where the file should be.
        let (list, line) = Pairing::read(&dir);
        assert!(list.is_empty());
        assert!(line.contains("could not be read"), "{line}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// **A filled list rolls, chains, and never picks a track it does not
    /// name for the track that ended**, nor one the set does not hold.
    #[test]
    fn the_follower_is_always_one_the_list_names() {
        let list = Pairing::parse("08 -> 03, 11, 22\n03 -> 08\n").expect("reads");
        let mut chooser = Chooser::new(7);
        let in_set = |n: Number| (1..=21).contains(&n);
        let mut seen = std::collections::BTreeSet::new();
        for _ in 0..2_000 {
            let next = list
                .next(8, in_set, &mut chooser)
                .expect("08 has followers");
            assert!([3, 11].contains(&next), "picked {next:02}");
            seen.insert(next);
        }
        assert_eq!(
            seen.into_iter().collect::<Vec<_>>(),
            vec![3, 11],
            "both reached"
        );
        assert_eq!(
            list.next(3, in_set, &mut chooser),
            Some(8),
            "the chain back"
        );
        assert_eq!(
            list.next(11, in_set, &mut chooser),
            None,
            "no line: it loops"
        );
        assert_eq!(
            list.next(8, |_| false, &mut chooser),
            None,
            "none playable: it loops"
        );
    }

    /// The seed decides the rolls: the same seed, the same sequence.
    #[test]
    fn the_same_seed_rolls_the_same_way() {
        let from = [1, 2, 3, 4, 5, 6, 7, 8];
        let run = |seed| {
            let mut c = Chooser::new(seed);
            (0..32).map(|_| c.pick(&from).unwrap()).collect::<Vec<_>>()
        };
        assert_eq!(run(42), run(42));
        assert_ne!(run(42), run(43));
        assert_eq!(Chooser::new(5).pick(&[]), None);
    }

    #[test]
    fn the_roll_lever_takes_its_spellings() {
        assert_eq!(lever_roll("off"), Some(false));
        assert_eq!(lever_roll("Classic"), Some(false));
        assert_eq!(lever_roll("0"), Some(false));
        assert_eq!(lever_roll("on"), Some(true));
        assert_eq!(lever_roll("x"), None);
    }
}
