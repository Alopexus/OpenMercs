//! **What the player gave, and what lies about** (ADR 0341).
//!
//! [`look`] says what one file, folder or drive is: a copy to play from where
//! it stands, a disc to copy the game off, or a [`Trouble`]. [`search`] looks
//! in the few places a player's copy is likely to be. Neither writes anything.
use crate::{
    disc::{self, ARCHIVE, Edition, Files, Folders, Game, Image, Looks, Tree},
    machine::titanium,
    packed::{self, Holds, Packed},
    trouble::{Kind, Trouble},
};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};

/// Where the game is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Place {
    /// The folder with the archive in it, to be read where it is.
    Folder(PathBuf),
    /// A CD, a mounted image or a disc's files in a folder: the root to copy
    /// the game from.
    Disc(PathBuf),
    /// A disc image.
    Image(PathBuf),
    /// A ZIP, 7z or RAR with one of these in it.
    Packed(PathBuf),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Find {
    pub place: Place,
    pub edition: Edition,
    /// What the list of a packed file tells of it.
    pub holds: Option<Holds>,
}

impl Find {
    pub fn path(&self) -> &Path {
        match &self.place {
            Place::Folder(p) | Place::Disc(p) | Place::Image(p) | Place::Packed(p) => p,
        }
    }
    /// What it is, for its card.
    pub fn what(&self) -> &str {
        match self.place {
            Place::Folder(_) => "An installed copy. OpenMercs reads it where it is.",
            Place::Disc(_) => "A game CD. OpenMercs copies what it needs, about 160 MB.",
            Place::Image(_) => "A disc image. OpenMercs copies what it needs, about 160 MB.",
            Place::Packed(_) => self.holds.as_ref().map_or("A packed file.", |h| &h.what),
        }
    }
    /// How well it works, or what opening it takes.
    pub fn standing(&self) -> String {
        let known = self.edition.standing();
        match &self.holds {
            Some(holds) if self.edition == Edition::Unopened => format!(
                "OpenMercs opens it to see its edition. That takes {} MB of room for a moment.",
                holds.room.div_ceil(1_000_000)
            ),
            _ => known.into(),
        }
    }
    /// The better edition first, then the copy that needs no copying.
    fn rank(&self) -> (Edition, u8, usize) {
        let place = match self.place {
            Place::Folder(_) => 0,
            Place::Disc(_) => 1,
            Place::Image(_) => 2,
            Place::Packed(_) => 3,
        };
        (self.edition, place, self.path().as_os_str().len())
    }
}

/// **What is at `path`**: a file, a folder or a drive.
pub fn look(path: &Path, stop: &Arc<AtomicBool>) -> Result<Find, Trouble> {
    let meta = fs::metadata(path).map_err(|e| Trouble::reading(path, &e))?;
    if meta.is_dir() {
        return folder(path, true, stop);
    }
    let up = path.parent().unwrap_or(Path::new("."));
    if path
        .file_name()
        .is_some_and(|n| n.eq_ignore_ascii_case(ARCHIVE))
    {
        return folder(up, false, stop);
    }
    if packed::is(path) || packed::part(path) {
        return unopened(path, stop, true);
    }
    if let Some(large) = described(path, meta.len()) {
        return match large {
            Some(large) => image(&large, stop),
            None => Err(Trouble::new(
                Kind::LargeFileMissing,
                format!("{}: {} bytes", path.display(), meta.len()),
            )),
        };
    }
    image(path, stop).or_else(|trouble| {
        // A track of music, with the list of its disc beside it: the game is in
        // another of the files the list names.
        if matches!(trouble.kind, Kind::OnlyMusic | Kind::CutShort)
            && let Some(data) = beside(path)
        {
            return image(&data, stop);
        }
        // A file of the game's own, or of its CD: its folder is what is meant.
        if trouble.kind == Kind::NotADisc
            && let Some(root) = game_root(up)
        {
            return folder(&root, false, stop);
        }
        Err(trouble)
    })
}

/// The folder a file of the game's lies in, or the CD's root for its setup.
fn game_root(folder: &Path) -> Option<PathBuf> {
    (entry(folder, ARCHIVE).is_some()
        || entry(folder, "INSTALL").is_some_and(|p| entry(&p, "16BIT").is_some()))
    .then(|| folder.to_owned())
}

/// `name` in `folder`, whatever its case.
pub fn entry(folder: &Path, name: &str) -> Option<PathBuf> {
    let exact = folder.join(name);
    if exact.exists() {
        return Some(exact);
    }
    fs::read_dir(folder)
        .ok()?
        .flatten()
        .find(|e| e.file_name().eq_ignore_ascii_case(name))
        .map(|e| e.path())
}

/// **The large file a small one describes** (a CUE, CCD or MDS), or
/// `Some(None)` where it is not there; `None` for a file that is no such
/// description. Whatever a CUE names, only its own folder is looked in.
///
/// The file with the disc's data is the one that is meant, of several tracks
/// too. Where a name does not fit any more, because one of the two was
/// renamed, the only disc image in the folder is.
fn described(path: &Path, len: u64) -> Option<Option<PathBuf>> {
    if len > 1024 * 1024 || !disc::ending(path, &["cue", "ccd", "mds"]) {
        return None;
    }
    let up = path.parent().unwrap_or(Path::new("."));
    let mut names = listed(path);
    let stem = path.file_stem().unwrap_or_default().to_string_lossy();
    names.extend(["img", "bin", "mdf", "iso"].map(|e| format!("{stem}.{e}")));
    let named: Vec<PathBuf> = names
        .iter()
        .filter_map(|n| entry(up, n))
        .filter(|p| p.is_file() && p != path)
        .collect();
    let data = |p: &&PathBuf| matches!(Image::file(p), Ok(Ok(_)));
    if let Some(found) = named.iter().find(data).or(named.first()) {
        return Some(Some(found.clone()));
    }
    let others: Vec<PathBuf> = fs::read_dir(up)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| disc::ending(p, &["img", "bin", "mdf", "iso"]) && p.is_file())
        .take(200)
        .collect();
    let mut discs = others.iter().filter(data);
    Some(discs.next().filter(|_| discs.next().is_none()).cloned())
}

/// The names of files a CUE gives, each without the folder it may name.
fn listed(cue: &Path) -> Vec<String> {
    let mut names = Vec::new();
    if disc::ending(cue, &["cue"])
        && fs::metadata(cue).is_ok_and(|m| m.len() <= 1024 * 1024)
        && let Ok(text) = fs::read(cue)
    {
        for line in String::from_utf8_lossy(&text).lines() {
            let line = line.trim_start_matches('\u{feff}').trim();
            let Some(rest) = line
                .get(..5)
                .filter(|word| word.eq_ignore_ascii_case("FILE "))
                .map(|_| &line[5..])
            else {
                continue;
            };
            let name = match rest.trim().strip_prefix('"') {
                Some(quoted) => quoted.split('"').next().unwrap_or_default(),
                None => rest.rsplit_once(' ').map_or(rest, |(name, _)| name),
            };
            // The name alone, by either system's separator.
            names.extend(name.rsplit(['/', '\\']).next().map(str::to_owned));
        }
    }
    names.retain(|n| !n.is_empty() && !matches!(n.as_str(), "." | "..") && !n.contains(':'));
    names
}

/// The file with the game's data, for a track of music of the same disc: by a
/// CUE in its folder that names both.
fn beside(track: &Path) -> Option<PathBuf> {
    let (up, own) = (track.parent()?, track.file_name()?);
    fs::read_dir(up)
        .ok()?
        .flatten()
        .map(|e| e.path())
        .filter(|p| disc::ending(p, &["cue"]))
        .take(40)
        .filter(|cue| listed(cue).iter().any(|n| own.eq_ignore_ascii_case(n)))
        .find_map(|cue| described(&cue, 0)?)
        .filter(|data| data != track && matches!(Image::file(data), Ok(Ok(_))))
}

/// **What a packed file holds, by its list alone.** `given`: the player chose
/// it, so it is opened whatever its names say; else it is offered only where
/// they speak of the game.
fn unopened(path: &Path, stop: &Arc<AtomicBool>, given: bool) -> Result<Find, Trouble> {
    let about = |t: Trouble| Trouble::new(t.kind, format!("{}: {}", path.display(), t.detail));
    let packed = Packed::open(path, stop).map_err(about)?;
    let holds = packed.holds(&hinted).map_err(about)?;
    if holds.is_none() && !given {
        return Err(Trouble::new(Kind::NotInHere, path.display().to_string()));
    }
    let titanium = holds.as_ref().is_some_and(|h| h.titanium);
    Ok(Find {
        place: Place::Packed(path.to_owned()),
        edition: if titanium {
            Edition::Titanium
        } else {
            Edition::Unopened
        },
        holds,
    })
}

/// What an image file holds.
fn image(path: &Path, stop: &Arc<AtomicBool>) -> Result<Find, Trouble> {
    let about = |why: String| format!("{}: {why}", path.display());
    let mut image = match Image::file(path)? {
        Ok(image) => image,
        Err(looks) => {
            let kind = match looks {
                Looks::Packed => Kind::Packed,
                Looks::OtherImage => Kind::OtherImage,
                Looks::Music => Kind::OnlyMusic,
                Looks::CutShort => Kind::CutShort,
                Looks::Broken => Kind::Damaged,
                Looks::Other => Kind::NotADisc,
            };
            return Err(Trouble::new(kind, about(format!("{looks:?}"))));
        }
    };
    let told = |t: Trouble| Trouble::new(t.kind, about(t.detail));
    let folders = disc::walk(&mut image, usize::MAX, stop).map_err(told)?;
    let game = disc::best(&mut image, &folders).map_err(told)?;
    let game = judged(game, &folders, &image).map_err(told)?;
    Ok(Find {
        place: Place::Image(path.to_owned()),
        edition: game.edition,
        holds: None,
    })
}

/// The game found, where it is one that can be played, or why not.
pub fn judged(game: Option<Game>, folders: &Folders, tree: &dyn Tree) -> Result<Game, Trouble> {
    let signs = Signs::of(folders, tree.label());
    let Some(game) = game else {
        return Err(Trouble::new(
            signs.without_archive(),
            format!("no {ARCHIVE}; label {:?}", tree.label()),
        ));
    };
    let kind = match game.edition {
        edition if edition.plays() => return Ok(game),
        Edition::Dos => Kind::DosVersion,
        Edition::LowColour => Kind::HalfOfTitanium,
        _ if tree.damaged() => Kind::Damaged,
        Edition::AlmostTitanium => Kind::Changed,
        _ if signs.ghost => Kind::GhostBear,
        _ if !signs.mercenaries => Kind::MechWarrior2,
        // Shorter than the shortest known: an installer stopped half way.
        _ if game.len < 41_000_000 => Kind::Unfinished,
        _ => Kind::UnknownVersion,
    };
    Err(Trouble::new(
        kind,
        format!("{}; label {:?}", game.detail, tree.label()),
    ))
}

/// Whether the names tell of Mercenaries, for a list nobody has opened.
pub fn mercenaries(folders: &Folders) -> bool {
    Signs::of(folders, "").mercenaries
}

/// What a tree without the game in it is.
pub fn without(folders: &Folders) -> Kind {
    Signs::of(folders, "").without_archive()
}

/// What the names on a disc or in a folder tell of the game it is.
struct Signs {
    mercenaries: bool,
    ghost: bool,
    mechwarrior: bool,
}

impl Signs {
    fn of(folders: &Folders, label: &str) -> Self {
        let mut signs = Self {
            mercenaries: label.contains("MERC"),
            ghost: label.contains("GBL") || label.contains("GHOST"),
            mechwarrior: label.contains("MW2") || label.contains("MECHW"),
        };
        for name in folders.values().flat_map(|files| files.keys()) {
            // What a disc image or a packed file is called is no sign that the
            // game's own files are here.
            let file = Path::new(name);
            if disc::named(file) || disc::ending(file, &["zip", "7z", "rar"]) {
                continue;
            }
            signs.mercenaries |= name.starts_with("MERCS")
                || name.starts_with("MERCNET")
                || name == "MERCENARIES TITANIUM"
                || name == "KEATING";
            signs.ghost |= name.starts_with("GBL") || name.starts_with("GHOST");
            signs.mechwarrior |= name.starts_with("MW2");
        }
        signs
    }

    fn without_archive(&self) -> Kind {
        if self.mercenaries {
            Kind::Unfinished
        } else if self.ghost {
            Kind::GhostBear
        } else if self.mechwarrior {
            Kind::MechWarrior2
        } else {
            Kind::NotInHere
        }
    }
}

/// The CD's root above its `INSTALL\16BIT`, for a player who went looking for
/// the archive himself: the videos are up there.
fn disc_root(path: &Path) -> Option<PathBuf> {
    let is = |p: &Path, names: &[&str]| {
        p.file_name()
            .is_some_and(|n| names.iter().any(|x| n.eq_ignore_ascii_case(x)))
    };
    let install = if is(path, &["16BIT", "8BIT"]) {
        path.parent()?
    } else {
        path
    };
    (is(install, &["INSTALL"]) && entry(install, "16BIT").is_some())
        .then(|| install.parent().map(Path::to_path_buf))
        .flatten()
}

/// What a folder or a drive holds: itself, below it, or in an image in it
/// (`images`).
fn folder(path: &Path, images: bool, stop: &Arc<AtomicBool>) -> Result<Find, Trouble> {
    let root = disc_root(path);
    let path = root.as_deref().unwrap_or(path);
    let mut tree = Files(path.to_owned());
    // A disc and an install are both within this; a whole drive is not read.
    let folders = disc::walk(&mut tree, 4, stop)?;
    let about = |t: Trouble| Trouble::new(t.kind, format!("{}: {}", path.display(), t.detail));
    let game = disc::best(&mut tree, &folders).map_err(about)?;
    let inside = game.is_none().then(|| within(&folders, images, stop));
    match judged(game, &folders, &tree) {
        Ok(game) => {
            let files = disc::selection(&folders, &game.path).map_err(about)?;
            let has = |top: &str| {
                let mut own = game.path.clone();
                own.push(top.into());
                folders.contains_key(&own)
            };
            // The videos or the training voice are on it, and not beside the
            // archive: a disc, not an install.
            let apart = ["SMK", "KEATING"]
                .iter()
                .any(|top| !has(top) && files.keys().any(|f| f.starts_with(&format!("{top}/"))));
            let place = if apart || removable(path) {
                Place::Disc(path.to_owned())
            } else {
                Place::Folder(
                    disc::place_of(&folders, &game.path).unwrap_or_else(|| path.to_owned()),
                )
            };
            Ok(Find {
                place,
                edition: game.edition,
                holds: None,
            })
        }
        Err(trouble) => match inside.flatten() {
            Some(found) => found,
            None => Err(about(trouble)),
        },
    }
}

/// The disc images and packed files in a folder that holds no game itself, two folders deep:
/// the best of them, or the most telling failure.
fn within(
    folders: &Folders,
    images: bool,
    stop: &Arc<AtomicBool>,
) -> Option<Result<Find, Trouble>> {
    if !images {
        return None;
    }
    let files: Vec<PathBuf> = folders
        .iter()
        .filter(|(at, _)| at.len() <= 2)
        .flat_map(|(at, files)| files.keys().map(move |name| (at, name)))
        .filter(|(_, name)| {
            let name = Path::new(name);
            disc::ending(name, &["zip", "7z", "rar"])
                || disc::named(name) && !disc::ending(name, &["cue", "ccd", "mds"])
        })
        .take(40)
        .filter_map(|(at, name)| {
            let mut file = at.clone();
            file.push(name.clone());
            disc::place_of(folders, &file)
        })
        .collect();
    let (mut finds, mut faults) = (Vec::new(), Vec::new());
    for file in files {
        let looked = if packed::is(&file) {
            unopened(&file, stop, false)
        } else {
            image(&file, stop)
        };
        match looked {
            Ok(find) => finds.push(find),
            Err(fault) if telling(&fault, &file) => faults.push(fault),
            Err(_) => {}
        }
    }
    finds.sort_by_key(Find::rank);
    finds
        .into_iter()
        .next()
        .map(Ok)
        .or_else(|| faults.into_iter().next().map(Err))
}

/// Whether a name says it may be the game.
fn hinted(path: &Path) -> bool {
    let name = path
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .to_lowercase();
    ["merc", "mw2", "mechw", "mech2", "titan"]
        .iter()
        .any(|hint| name.contains(hint))
}

/// Whether a failure is worth a word when nobody chose that file: the game
/// itself was in it, or its name says so. Any other disc is not his concern.
fn telling(trouble: &Trouble, path: &Path) -> bool {
    match trouble.kind {
        Kind::DosVersion
        | Kind::HalfOfTitanium
        | Kind::UnknownVersion
        | Kind::Changed
        | Kind::Unfinished => true,
        Kind::Damaged
        | Kind::CutShort
        | Kind::Packed
        | Kind::OtherImage
        | Kind::Locked
        | Kind::Parts
        | Kind::PartMissing
        | Kind::PackedDamaged => hinted(path),
        _ => false,
    }
}

/// **Where a search looks**, each named by the caller, so that a test looks
/// in its own folders and nowhere else.
#[derive(Debug, Clone, Default)]
pub struct Places {
    /// Folders the original's installers use.
    pub installs: Vec<PathBuf>,
    /// CD drives and mounted images.
    pub discs: Vec<PathBuf>,
    /// The player's own folders, two deep.
    pub shelves: Vec<PathBuf>,
}

/// What a search came to.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Findings {
    /// The best first.
    pub finds: Vec<Find>,
    /// What cannot be used, and why.
    pub near: Vec<(PathBuf, Trouble)>,
}

/// The least an image or an archive of the game can be.
pub const SMALLEST: u64 = 40_000_000;
const MOST_LOOKED_IN: usize = 200;
const MOST_NEAR: usize = 3;

/// **Look in `places`**, saying where to `tell`, until done or told to stop.
/// What is found by then is given either way.
pub fn search(places: &Places, stop: &Arc<AtomicBool>, tell: &dyn Fn(&Path)) -> Findings {
    let mut found = Findings::default();
    let stopped = || stop.load(Ordering::Relaxed);
    let take = |found: &mut Findings, path: &Path, result: Result<Find, Trouble>| match result {
        Ok(find) if !found.finds.iter().any(|f| f.place == find.place) => found.finds.push(find),
        Ok(_) => {}
        Err(trouble) if telling(&trouble, path) => found.near.push((path.to_owned(), trouble)),
        Err(_) => {}
    };
    for place in places.installs.iter().chain(&places.discs) {
        if stopped() {
            break;
        }
        // An empty drive is no folder.
        if place.is_dir() {
            tell(place);
            let looked = folder(place, false, stop).map_err(|t| match t.kind {
                // The installer's own folder, and nothing of the game in it.
                Kind::NotInHere if places.installs.contains(place) => {
                    Trouble::new(Kind::Unfinished, t.detail)
                }
                _ => t,
            });
            take(&mut found, place, looked);
        }
    }
    let mut files = Vec::new();
    for shelf in &places.shelves {
        if stopped() {
            break;
        }
        tell(shelf);
        for (path, dir) in shelve(shelf, 2, stop) {
            if dir {
                if !stopped() && game_root(&path).is_some() {
                    take(&mut found, &path, folder(&path, false, stop));
                }
            } else {
                files.push(path);
            }
        }
    }
    // The likeliest names first: a search that is stopped has seen them.
    files.sort_by_key(|p| !hinted(p));
    for path in files.into_iter().take(MOST_LOOKED_IN) {
        if stopped() {
            break;
        }
        tell(&path);
        // A packed file is asked for its list, and not opened.
        let looked = if packed::is(&path) {
            unopened(&path, stop, false)
        } else {
            image(&path, stop)
        };
        take(&mut found, &path, looked);
    }
    found.finds.sort_by_key(Find::rank);
    found.near.truncate(MOST_NEAR);
    found
}

/// The folders of `shelf` (`true`), and the files in it that may be the game
/// by their name and size, `deep` folders down.
fn shelve(shelf: &Path, deep: usize, stop: &Arc<AtomicBool>) -> Vec<(PathBuf, bool)> {
    let (mut result, mut pending, mut seen) = (Vec::new(), vec![(shelf.to_owned(), 0)], 0);
    while let Some((folder, depth)) = pending.pop() {
        for row in fs::read_dir(&folder).into_iter().flatten().flatten() {
            seen += 1;
            if seen > 50_000 || stop.load(Ordering::Relaxed) {
                return result;
            }
            let Ok(kind) = row.file_type() else { continue };
            let path = row.path();
            if kind.is_dir() {
                if depth < deep {
                    pending.push((path.clone(), depth + 1));
                    result.push((path, true));
                }
            } else if kind.is_file()
                && (disc::named(&path)
                    || disc::ending(&path, &["zip", "7z", "rar"])
                    || hinted(&path))
                && !disc::ending(&path, &["cue", "ccd", "mds"])
                && row
                    .metadata()
                    .is_ok_and(|m| m.len() >= SMALLEST && here(&m))
            {
                result.push((path, false));
            }
        }
    }
    result
}

/// Whether a file is on this computer: one that is only in the cloud would be
/// fetched by a look at it.
#[cfg(windows)]
fn here(meta: &fs::Metadata) -> bool {
    use std::os::windows::fs::MetadataExt;
    const OFFLINE: u32 = 0x1000;
    const RECALL_ON_OPEN: u32 = 0x4_0000;
    const RECALL_ON_READ: u32 = 0x40_0000;
    meta.file_attributes() & (OFFLINE | RECALL_ON_OPEN | RECALL_ON_READ) == 0
}
#[cfg(not(windows))]
fn here(_: &fs::Metadata) -> bool {
    true
}

/// Whether what is at `path` may be gone tomorrow: a CD, or a mounted image.
fn removable(path: &Path) -> bool {
    disc_drives().iter().any(|drive| path.starts_with(drive))
}

#[cfg(windows)]
mod system {
    use std::{ffi::c_void, os::windows::ffi::OsStringExt, path::PathBuf};

    #[repr(C)]
    struct Guid(u32, u16, u16, [u8; 8]);
    const DOWNLOADS: Guid = Guid(
        0x374D_E290,
        0x123F,
        0x4565,
        [0x91, 0x64, 0x39, 0xC4, 0x92, 0x5E, 0x46, 0x7B],
    );
    const DESKTOP: Guid = Guid(
        0xB4BF_CC3A,
        0xDB2C,
        0x424C,
        [0xB0, 0x29, 0x7F, 0xE9, 0x9A, 0x87, 0xC6, 0x41],
    );
    const DOCUMENTS: Guid = Guid(
        0xFDD3_9AD0,
        0x238F,
        0x46AF,
        [0xAD, 0xB4, 0x6C, 0x85, 0x48, 0x03, 0x69, 0xC7],
    );

    #[link(name = "shell32")]
    unsafe extern "system" {
        fn SHGetKnownFolderPath(
            id: *const Guid,
            flags: u32,
            token: *mut c_void,
            path: *mut *mut u16,
        ) -> i32;
    }
    #[link(name = "ole32")]
    unsafe extern "system" {
        fn CoTaskMemFree(memory: *mut c_void);
    }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetDriveTypeW(root: *const u16) -> u32;
        fn SetThreadErrorMode(mode: u32, old: *mut u32) -> i32;
    }

    fn known(id: &Guid) -> Option<PathBuf> {
        let mut path = std::ptr::null_mut();
        // SAFETY: the id lives through the call, which hands over a string
        // ended by a zero, freed below whatever it says.
        unsafe {
            let result = SHGetKnownFolderPath(id, 0, std::ptr::null_mut(), &mut path);
            let found = (result >= 0 && !path.is_null()).then(|| {
                let length = (0..).take_while(|&i| *path.add(i) != 0).count();
                PathBuf::from(std::ffi::OsString::from_wide(std::slice::from_raw_parts(
                    path, length,
                )))
            });
            CoTaskMemFree(path.cast());
            found
        }
    }

    pub fn shelves() -> Vec<PathBuf> {
        [DOWNLOADS, DESKTOP, DOCUMENTS]
            .iter()
            .filter_map(known)
            .collect()
    }

    /// The drives of one kind: 3 a disk in the computer, 5 a CD drive, which
    /// a mounted image is too.
    pub fn drives(kind: u32) -> Vec<PathBuf> {
        // SAFETY: no pointer kept; an empty drive then answers instead of
        // asking for a disc in a window of the system's.
        unsafe { SetThreadErrorMode(1, std::ptr::null_mut()) };
        ('A'..='Z')
            .map(|letter| format!(r"{letter}:\"))
            .filter(|root| {
                let wide: Vec<u16> = root.encode_utf16().chain([0]).collect();
                // SAFETY: a string ended by a zero, alive through the call.
                unsafe { GetDriveTypeW(wide.as_ptr()) == kind }
            })
            .map(PathBuf::from)
            .collect()
    }
}

fn disc_drives() -> Vec<PathBuf> {
    #[cfg(windows)]
    return system::drives(5);
    #[cfg(not(windows))]
    {
        let below = |path: PathBuf| {
            fs::read_dir(path)
                .into_iter()
                .flatten()
                .flatten()
                .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
                .map(|e| e.path())
                .collect::<Vec<_>>()
        };
        if cfg!(target_os = "macos") {
            return below("/Volumes".into());
        }
        let user = std::env::var("USER").unwrap_or_default();
        let mut found = vec![PathBuf::from("/media/cdrom")];
        if !user.is_empty() {
            found.extend(below(PathBuf::from("/run/media").join(&user)));
            found.extend(below(PathBuf::from("/media").join(&user)));
        }
        found
    }
}

/// The player's own folders on a system that names them by files.
#[cfg_attr(windows, allow(dead_code))]
fn shelves_of(home: &Path, named: &str) -> Vec<PathBuf> {
    ["DOWNLOAD", "DESKTOP", "DOCUMENTS"]
        .iter()
        .zip(["Downloads", "Desktop", "Documents"])
        .map(|(key, usual)| {
            named
                .lines()
                .find_map(|l| l.trim().strip_prefix(&format!("XDG_{key}_DIR=")))
                .map(|v| v.trim_matches('"'))
                .and_then(|v| match v.strip_prefix("$HOME/") {
                    Some(rest) => Some(home.join(rest)),
                    None => v.starts_with('/').then(|| PathBuf::from(v)),
                })
                // One set to the home itself means there is none.
                .filter(|p| p != home)
                .unwrap_or_else(|| home.join(usual))
        })
        .collect()
}

impl Places {
    /// This computer's. `own` says whether the player's folders are looked in
    /// too: a Mac asks him about each, so there only once he presses for it.
    pub fn here(own: bool) -> Self {
        #[cfg(windows)]
        let (disks, shelves) = (system::drives(3), system::shelves());
        #[cfg(not(windows))]
        let (disks, shelves) = {
            let home = std::env::var_os("HOME").map(PathBuf::from);
            let shelves = home.map_or_else(Vec::new, |home| {
                let file = home.join(".config/user-dirs.dirs");
                shelves_of(&home, &fs::read_to_string(file).unwrap_or_default())
            });
            // Where Wine keeps an install the client looks itself.
            (Vec::<PathBuf>::new(), shelves)
        };
        Self {
            installs: disks
                .iter()
                .flat_map(|disk| titanium::INSTALL_FOLDERS.map(|f| disk.join(f)))
                .collect(),
            discs: disc_drives(),
            shelves: if own { shelves } else { Vec::new() },
        }
    }
}

/// **The folder to play `find` from**: its own, or the copy made of it below
/// `root`.
pub fn bring(
    find: &Find,
    root: &Path,
    stop: &Arc<AtomicBool>,
    tell: &dyn Fn(String),
) -> Result<PathBuf, Trouble> {
    let copy = |tree: &mut dyn Tree, deep: usize| {
        let folders = disc::walk(tree, deep, stop)?;
        let game = disc::best(tree, &folders)?
            .filter(|g| g.edition.plays())
            .ok_or_else(|| Trouble::new(Kind::NotInHere, "changed since it was looked at"))?;
        disc::copy(tree, &folders, &game, root, stop)
    };
    let done = match &find.place {
        Place::Folder(path) => return Ok(path.clone()),
        Place::Disc(path) => copy(&mut Files(path.clone()), 4),
        Place::Image(path) => match Image::file(path)? {
            Ok(mut image) => copy(&mut image, usize::MAX),
            Err(looks) => Err(Trouble::new(Kind::Damaged, format!("{looks:?}"))),
        },
        Place::Packed(path) => {
            Packed::open(path, stop).and_then(|packed| packed.bring(root, stop, tell))
        }
    };
    done.map_err(|t| Trouble::new(t.kind, format!("{}: {}", find.path().display(), t.detail)))
}

/// Keep what was looked at and what came of it, for a problem report: the
/// last lines of `game-search.log` beside the launcher's settings.
pub fn note(line: &str) {
    // A test writes nothing among a developer's own settings.
    if !cfg!(test)
        && let Ok(file) = crate::machine::path()
    {
        note_in(&file.with_file_name("game-search.log"), line);
    }
}

fn note_in(file: &Path, line: &str) {
    const KEEP: usize = 200;
    let old = fs::read_to_string(file).unwrap_or_default();
    let new: Vec<&str> = line.lines().collect();
    let kept: Vec<&str> = old.lines().chain(new).collect();
    let text = kept[kept.len().saturating_sub(KEEP)..].join("\n");
    if let Some(folder) = file.parent() {
        let _ = fs::create_dir_all(folder);
    }
    let _ = fs::write(file, text + "\n");
}

#[cfg(test)]
#[path = "find_tests.rs"]
mod tests;
