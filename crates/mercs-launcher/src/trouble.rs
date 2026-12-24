//! **What stands between a player and his own copy of the game, in plain
//! words** (ADR 0341): every way the look for it can fail, what to do next,
//! and its place in the guide (`docs/guides/finding-your-game.md`).
//!
//! One table, [`Kind::told`]. The technical line is a [`Trouble`]'s `detail`
//! alone: it stays behind DETAILS and goes to the log a report carries.
use std::{io, path::Path};

/// The guide on the project's site. A redirect is not followed, so this is
/// its final address. Until it answers there with the place asked for, the
/// launcher shows its own copy ([`section`]).
pub const GUIDE: &str = "https://openmercs.com/guides/finding-your-game";
/// The same guide, as this launcher was built with it.
const TEXT: &str = include_str!("../../../docs/guides/finding-your-game.md");
/// Where the first screen's NEED HELP? leads.
pub const START: &str = "no-installer";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    NotInHere,
    Gone,
    DosVersion,
    HalfOfTitanium,
    UnknownVersion,
    MechWarrior2,
    GhostBear,
    Changed,
    Damaged,
    CutShort,
    OnlyMusic,
    NotADisc,
    Packed,
    Locked,
    Parts,
    PartMissing,
    PackedDamaged,
    TooMuch,
    OtherImage,
    Unfinished,
    LargeFileMissing,
    NoRoom,
    NotAllowed,
    NoDisc,
    NotCopied,
}

/// A failure as the player is told it.
pub struct Told {
    /// Its place in the guide.
    pub anchor: &'static str,
    /// The guide's heading for it too.
    pub title: &'static str,
    pub words: &'static str,
    pub next: &'static str,
}

impl Kind {
    #[cfg(test)]
    pub const ALL: [Self; 25] = [
        Self::NotInHere,
        Self::Gone,
        Self::DosVersion,
        Self::HalfOfTitanium,
        Self::UnknownVersion,
        Self::MechWarrior2,
        Self::GhostBear,
        Self::Changed,
        Self::Damaged,
        Self::CutShort,
        Self::OnlyMusic,
        Self::NotADisc,
        Self::Packed,
        Self::Locked,
        Self::Parts,
        Self::PartMissing,
        Self::PackedDamaged,
        Self::TooMuch,
        Self::OtherImage,
        Self::Unfinished,
        Self::LargeFileMissing,
        Self::NoRoom,
        Self::NotAllowed,
        Self::NoDisc,
        Self::NotCopied,
    ];

    /// Whether the same choice may do at the next try: the computer was in
    /// the way, and not what was chosen.
    pub fn passes(self) -> bool {
        matches!(
            self,
            Self::Gone | Self::NoRoom | Self::NotAllowed | Self::NoDisc | Self::NotCopied
        )
    }

    pub fn told(self) -> Told {
        let (anchor, title, words, next) = match self {
            Self::NotInHere => (
                "not-in-here",
                "The game is not in here",
                "OpenMercs looked inside and found no copy of MechWarrior 2: Mercenaries.",
                "Choose the CD itself, its disc image, or the folder the game is in.",
            ),
            Self::Gone => (
                "not-there",
                "That file or folder is not there",
                "It may have been moved, renamed or unplugged.",
                "Check where it is now, then choose it again.",
            ),
            Self::DosVersion => (
                "dos-version",
                "This is the DOS version",
                "This is the first release, from 1996, for DOS and Windows 95. OpenMercs cannot play that one. It is made for the Titanium Edition of 1998.",
                "Choose the CD or the disc image of the Titanium Edition, if you have it too.",
            ),
            Self::HalfOfTitanium => (
                "half-of-titanium",
                "This is only half of the Titanium CD",
                "The Titanium CD holds the game twice. This is the copy with fewer colours, and OpenMercs needs the other one.",
                "Choose the whole CD, or its disc image. OpenMercs finds the right copy on it.",
            ),
            Self::UnknownVersion => (
                "unknown-version",
                "OpenMercs does not know this version",
                "This looks like MechWarrior 2: Mercenaries, but not like an edition OpenMercs can play.",
                "Choose the CD or the disc image of the Titanium Edition of 1998.",
            ),
            Self::MechWarrior2 => (
                "mechwarrior-2",
                "This looks like another game: MechWarrior 2",
                "MechWarrior 2: 31st Century Combat came out before Mercenaries. OpenMercs plays Mercenaries only.",
                "Choose the CD, disc image or folder of MechWarrior 2: Mercenaries.",
            ),
            Self::GhostBear => (
                "ghost-bears-legacy",
                "This looks like another game: Ghost Bear’s Legacy",
                "Ghost Bear’s Legacy adds missions to the first MechWarrior 2. OpenMercs plays Mercenaries only.",
                "Choose the CD, disc image or folder of MechWarrior 2: Mercenaries.",
            ),
            Self::Changed => (
                "changed-files",
                "Some of the game’s files were changed",
                "A patch, a mod or another program changed files OpenMercs needs as they are on the CD.",
                "Choose the CD or its disc image. OpenMercs then uses the files as they came.",
            ),
            Self::Damaged => (
                "damaged-copy",
                "This copy is damaged",
                "Part of the game could not be read correctly. A scratched CD does this, and so does a copy that went wrong.",
                "Clean the CD and try again, or make a new disc image from it.",
            ),
            Self::CutShort => (
                "incomplete-image",
                "This disc image is not complete",
                "The file ends too early, so part of the game is missing. Something stopped the copying before it was done.",
                "Copy the file again from where you keep it, or make a new one from your CD.",
            ),
            Self::OnlyMusic => (
                "only-music",
                "This file holds only music",
                "It is music from a CD. The game is in another file.",
                "Look beside it for a larger file, or one with “Track 1” in its name, and choose that.",
            ),
            Self::NotADisc => (
                "not-a-disc-image",
                "OpenMercs cannot use this file",
                "It is neither a disc image nor a part of the game.",
                "Choose the CD, a disc image (often .iso, .bin, .img or .mdf), or the game’s folder.",
            ),
            Self::Packed => (
                "packed-file",
                "This file has to be unpacked first",
                "It is a packed file of a kind that this computer cannot open for OpenMercs.",
                "Unpack it with the program you use for such files, then drop the file or folder you get here.",
            ),
            Self::Locked => (
                "locked-file",
                "This file is locked with a password",
                "OpenMercs cannot look into it and does not ask for passwords.",
                "Unpack it yourself with its password, then drop the file or folder you get here.",
            ),
            Self::Parts => (
                "one-of-several-parts",
                "This is one part of several",
                "The game is packed in several files that belong together, and this computer cannot join them for OpenMercs.",
                "Unpack the first part with the program you use for such files. It takes the others by itself. Then drop what you get here.",
            ),
            Self::PartMissing => (
                "missing-part",
                "A part of this packed file is missing",
                "The game is packed in several files that belong together, and not all of them are here.",
                "Put all the parts in one folder, with the names they had, then choose the first.",
            ),
            Self::PackedDamaged => (
                "damaged-packed-file",
                "This packed file is damaged",
                "OpenMercs began to open it, and part of it is missing or wrong. The copying may have stopped before it was done.",
                "Copy it again from where you keep it, then try again.",
            ),
            Self::TooMuch => (
                "too-much-in-it",
                "There is far too much in this file",
                "It holds much more than a game does, so OpenMercs leaves it closed.",
                "Unpack it yourself, then drop the game’s folder or disc image here.",
            ),
            Self::OtherImage => (
                "other-disc-image",
                "OpenMercs cannot open this kind of disc image",
                "It was made by a program that keeps discs in a way of its own.",
                "Save it as an .iso file with that program. Or open it as a drive on this computer and choose that drive here.",
            ),
            Self::Unfinished => (
                "unfinished-install",
                "The old installer left an unfinished copy",
                "The game’s folder is there, but its main files are missing or not complete.",
                "You do not need that installer. Choose the CD or its disc image, and OpenMercs reads it.",
            ),
            Self::LargeFileMissing => (
                "missing-large-file",
                "The large file that belongs to this one is missing",
                "This small file only describes the disc. The game is in a large file, usually with the same name.",
                "Put both in one folder, then choose the large one.",
            ),
            Self::NoRoom => (
                "no-room",
                "There is not enough room on this computer",
                "OpenMercs copies the game’s files from a disc, up to 320 MB, and they do not fit.",
                "Free some space, then try again.",
            ),
            Self::NotAllowed => (
                "not-allowed",
                "This computer does not let OpenMercs read it",
                "It belongs to another user, or another program has it open.",
                "Close the program that uses it. If that does not help, copy it to your Documents and choose the copy.",
            ),
            Self::NoDisc => (
                "no-disc",
                "There is no disc in this drive",
                "The drive is empty, or it is still starting.",
                "Put the CD in, wait until the drive is quiet, then try again.",
            ),
            Self::NotCopied => (
                "not-copied",
                "OpenMercs could not copy the game’s files",
                "The game was found, but this computer did not let OpenMercs save its own copy of it.",
                "Try again. If it fails again, restart the computer first.",
            ),
        };
        Told {
            anchor,
            title,
            words,
            next,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Trouble {
    pub kind: Kind,
    /// For DETAILS and the log: paths, sizes, sums, the system's own words.
    pub detail: String,
}

impl Trouble {
    pub fn new(kind: Kind, detail: impl Into<String>) -> Self {
        Self {
            kind,
            detail: detail.into(),
        }
    }

    /// Reading `path` failed. The codes are Windows': a CD drive reports an
    /// empty tray and a scratch by them, and Rust gives neither a name.
    pub fn reading(path: &Path, error: &io::Error) -> Self {
        use io::ErrorKind as E;
        let windows = if cfg!(windows) {
            error.raw_os_error()
        } else {
            None
        };
        let kind = match (windows, error.kind()) {
            (Some(21 | 1112), _) => Kind::NoDisc,
            (Some(23 | 483 | 1117), _) => Kind::Damaged,
            (Some(32 | 33), _) | (_, E::PermissionDenied) => Kind::NotAllowed,
            (_, E::NotFound | E::InvalidInput) => Kind::Gone,
            (_, E::UnexpectedEof) => Kind::CutShort,
            _ => Kind::Damaged,
        };
        Self::new(kind, format!("{}: {error}", path.display()))
    }

    /// Writing the copy to `path` failed.
    pub fn writing(path: &Path, error: &io::Error) -> Self {
        let kind = match error.kind() {
            io::ErrorKind::StorageFull | io::ErrorKind::QuotaExceeded => Kind::NoRoom,
            _ => Kind::NotCopied,
        };
        Self::new(kind, format!("{}: {error}", path.display()))
    }

    /// For the command line and the log.
    pub fn line(&self) -> String {
        let told = self.kind.told();
        format!(
            "{}. {} {}\n{}",
            told.title, told.words, told.next, self.detail
        )
    }
}

/// **The guide's part at `anchor`**: its heading and its text.
pub fn section(anchor: &str) -> Option<(&'static str, &'static str)> {
    let mark = format!("<a id=\"{anchor}\"></a>");
    let part = TEXT.split_once(&mark)?.1;
    let part = part.split("<a id=").next()?.trim();
    let (heading, body) = part.split_once('\n')?;
    Some((heading.trim_start_matches('#').trim(), body.trim()))
}

/// The guide's address at `anchor`, once the site has it: asked when the
/// player presses NEED HELP?, never before, and with nothing of his in it.
pub fn online(anchor: &str) -> Option<String> {
    use mercs_master::http::{HttpClient, HttpOptions, Method, Url};
    use std::time::Duration;
    let url = Url::parse(GUIDE).ok()?;
    let (folder, file) = url.path.rsplit_once('/')?;
    let base = Url {
        path: folder.to_owned(),
        ..url.clone()
    };
    let client = HttpClient::new(HttpOptions {
        connect_timeout: Duration::from_secs(3),
        io_timeout: Duration::from_secs(3),
        deadline: Duration::from_secs(4),
        max_body: 1024 * 1024,
        ..HttpOptions::default()
    });
    let answer = client
        .request(Method::Get, &base, &format!("/{file}"), &[], None)
        .ok()?;
    (answer.status == 200 && has(&String::from_utf8_lossy(&answer.body), anchor))
        .then(|| format!("{GUIDE}#{anchor}"))
}

/// A site may answer every address with its first page: only one that holds
/// the place itself counts.
fn has(page: &str, anchor: &str) -> bool {
    page.contains(&format!("id=\"{anchor}\"")) || page.contains(&format!("id={anchor}>"))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// **The table and the guide are one**: each failure has its part, under
    /// the launcher's own heading, and no two share one.
    #[test]
    fn every_failure_has_its_place_in_the_guide() {
        let mut seen = Vec::new();
        for kind in Kind::ALL {
            let told = kind.told();
            assert!(!seen.contains(&told.anchor), "{} twice", told.anchor);
            seen.push(told.anchor);
            let (heading, body) = section(told.anchor)
                .unwrap_or_else(|| panic!("the guide has no part for {}", told.anchor));
            assert_eq!(heading, told.title);
            assert!(body.len() > 60, "{} says too little", told.anchor);
            assert!(told.next.len() > 20 && told.words.len() > 20);
        }
        for anchor in [START, "which-edition", "make-a-disc-image"] {
            assert!(section(anchor).is_some(), "{anchor}");
        }
        assert!(section("nowhere").is_none());
    }

    /// **No term of a format reaches the player** outside DETAILS, and the
    /// guide speaks of his own discs only.
    #[test]
    fn the_words_are_plain_and_name_no_place_to_get_the_game() {
        for kind in Kind::ALL {
            let told = kind.told();
            let said = format!("{} {} {}", told.title, told.words, told.next);
            for term in [
                "9660", "sector", "PRJ", "CRC", "SHA", "track ", "Mode 1", "byte", "error",
            ] {
                assert!(!said.contains(term), "{kind:?} says {term}");
            }
        }
        // The folder of that name is one the search looks in.
        let guide = TEXT.to_lowercase().replace("your downloads", "");
        for word in ["download", "torrent", "abandon", "archive.org", "http"] {
            assert!(!guide.contains(word), "the guide says {word}");
        }
    }

    #[test]
    fn a_page_without_the_place_does_not_count_as_the_guide() {
        assert!(has("<h2 id=\"no-room\">", "no-room"));
        assert!(!has("<html>Welcome to OpenMercs</html>", "no-room"));
        assert!(crate::news::allowed(GUIDE));
    }

    #[test]
    fn the_systems_faults_become_plain_ones() {
        let at = Path::new("x");
        let said = |e: io::Error| Trouble::reading(at, &e).kind;
        assert_eq!(said(io::ErrorKind::NotFound.into()), Kind::Gone);
        assert_eq!(
            said(io::ErrorKind::PermissionDenied.into()),
            Kind::NotAllowed
        );
        assert_eq!(said(io::ErrorKind::UnexpectedEof.into()), Kind::CutShort);
        if cfg!(windows) {
            for (code, kind) in [
                (21, Kind::NoDisc),
                (23, Kind::Damaged),
                (32, Kind::NotAllowed),
                (3, Kind::Gone),
            ] {
                assert_eq!(said(io::Error::from_raw_os_error(code)), kind, "{code}");
            }
        }
        let full = io::Error::from(io::ErrorKind::StorageFull);
        assert_eq!(Trouble::writing(at, &full).kind, Kind::NoRoom);
        let other = io::Error::other("held");
        assert_eq!(Trouble::writing(at, &other).kind, Kind::NotCopied);
    }
}
