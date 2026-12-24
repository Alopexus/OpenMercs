//! **Read just the game's own files off a CD, or out of its image** (ADR
//! 0341): no mount, no installer and no program of the disc's is run.
//!
//! An image is known by what is in it and never by its name: the data track's
//! sectors are the same in an `.iso`, `.bin`, `.img` and `.mdf`, with or
//! without the bytes a CD keeps around them. A disc in a drive, a mounted
//! image and a disc copied into a folder have the same tree as real files.
//!
//! Whatever an image says, only the names of [`LOOSE`] and [`MEDIA`] are ever
//! written, below the import's own folder, and only the image is read.
use crate::{
    machine::{crc32, titanium},
    trouble::{Kind, Trouble},
};
use std::{
    collections::{BTreeMap, BTreeSet, VecDeque},
    fs::{self, File},
    io::{self, BufReader, Read, Seek, SeekFrom, Write},
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering},
};

const BLOCK: usize = 2048;
/// The most that is copied.
const LIMIT: usize = 320 * 1024 * 1024;
/// How far in the volume's description is looked for: 16 sectors at the
/// longest, after a pregap of 150 that some programs keep in the file.
const HEAD: usize = 1024 * 1024;
const MOST_FOLDERS: usize = 4096;
const MOST_LISTED: usize = 32 * 1024 * 1024;
const DEEPEST: usize = 6;
pub const ARCHIVE: &str = "MW2.PRJ";
const LOOSE: [&str; 4] = [ARCHIVE, "MW2SHELL.DLL", "DATABASE.MW2", "SKYGND.PAR"];
const MEDIA: [(&str, &str); 3] = [("SMK", "SMK"), ("KEATING", "SFL"), ("MISSIONS", "MWM")];

/// Which release an archive is, best first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Edition {
    Titanium,
    ThreeDfx,
    FirstWindows,
    /// In a packed file nobody has opened yet.
    Unopened,
    /// Titanium's archive by its length and not by its sum.
    AlmostTitanium,
    Dos,
    LowColour,
    Unknown,
}

impl Edition {
    pub fn of(archive: &[u8]) -> Self {
        #[cfg(test)]
        if let Some(made) = tests::edition(archive) {
            return made;
        }
        let sum = mercs_net::identity::hex(&mercs_net::identity::sha256(archive));
        let titanium = titanium::FILES
            .iter()
            .find(|(name, ..)| *name == ARCHIVE)
            .expect("the archive's row");
        match sum.as_str() {
            s if s == titanium.3 => Self::Titanium,
            "6df836e267ffa5e48b59226754330d4b6134302dda4983444de1a41be9704007" => Self::ThreeDfx,
            "75d905d0544e0031517a70003ea69d8798d46bb5f68106f25ba0cdaf51500a55" => {
                Self::FirstWindows
            }
            "5577a79304d1800c928daf8a18bc2187f31753693cee35c0038b0d20685b5918" => Self::Dos,
            "3366ec2c5e4791802a932fc11e5953234f6f46f91d621f21e28ace8706f5a950" => Self::LowColour,
            _ if archive.len() as u64 == titanium.1 => Self::AlmostTitanium,
            _ => Self::Unknown,
        }
    }

    pub fn plays(self) -> bool {
        self <= Self::FirstWindows
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Titanium => "Mercenaries Titanium Edition",
            Self::ThreeDfx => "Mercenaries, 3Dfx edition",
            Self::FirstWindows => "Mercenaries, an early Windows edition",
            _ => "MechWarrior 2: Mercenaries",
        }
    }

    /// How well it works, for a card that offers it.
    pub fn standing(self) -> &'static str {
        match self {
            Self::Titanium => "Everything works with this edition.",
            Self::ThreeDfx => "Playable as a preview. The Titanium Edition is the tested one.",
            Self::FirstWindows => "Playable as a preview. Some graphics are missing.",
            _ => "",
        }
    }
}

/// One file or folder of a disc.
#[derive(Debug, Clone)]
pub struct Node {
    pub len: usize,
    pub dir: bool,
    pub at: At,
}
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum At {
    Sector(u32),
    Path(PathBuf),
    /// In a packed file: its place in the list.
    Packed(usize),
}

pub type Listing = BTreeMap<String, Node>;
/// Each folder of a tree by its path in capitals, the root's empty.
pub type Folders = BTreeMap<Vec<String>, Listing>;

/// A disc, read as an image or as files.
pub trait Tree {
    fn root(&self) -> Node;
    fn list(&mut self, folder: &Node) -> Result<Listing, Trouble>;
    fn read(&mut self, file: &Node) -> Result<Vec<u8>, Trouble>;
    /// Whether what was read is known to be damaged.
    fn damaged(&self) -> bool {
        false
    }
    fn label(&self) -> &str {
        ""
    }
}

fn damaged(why: impl Into<String>) -> Trouble {
    Trouble::new(Kind::Damaged, why)
}

fn word(bytes: &[u8]) -> u32 {
    u32::from_le_bytes(bytes[..4].try_into().unwrap())
}

/// A folder's record, where it is one that can be read: the two ways round
/// each number is written agree, and the file lies in one piece.
fn record(row: &[u8]) -> Option<Node> {
    if row.len() < 34 || row[1] != 0 || row[25] & 128 != 0 || row[26] != 0 || row[27] != 0 {
        return None;
    }
    let (lba, len) = (word(&row[2..]), word(&row[10..]));
    (word(&row[6..]).swap_bytes() == lba && word(&row[14..]).swap_bytes() == len).then(|| Node {
        len: len as usize,
        dir: row[25] & 2 != 0,
        at: At::Sector(lba),
    })
}

const SYNC: [u8; 12] = [0, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 0];

/// Where a whole sector's data begins: by its sync and its mode.
fn data_in(sector: &[u8]) -> Option<usize> {
    if sector.get(..12) != Some(&SYNC[..]) {
        return None;
    }
    match sector.get(15) {
        Some(1) => Some(16),
        Some(2) => Some(24),
        _ => None,
    }
}

/// The sum a whole sector of mode 1 ends with, over all before it.
fn sector_sum(bytes: &[u8]) -> u32 {
    static TABLE: std::sync::OnceLock<[u32; 256]> = std::sync::OnceLock::new();
    let table = TABLE.get_or_init(|| {
        std::array::from_fn(|n| {
            (0..8).fold(n as u32, |c, _| {
                (c >> 1) ^ if c & 1 == 1 { 0xD801_8001 } else { 0 }
            })
        })
    });
    bytes
        .iter()
        .fold(0, |c, &b| (c >> 8) ^ table[usize::from(c as u8 ^ b)])
}

/// An image file's data track.
pub struct Image<R> {
    input: R,
    base: u64,
    stride: usize,
    /// Where the data is in a sector kept without its sync.
    bare: Option<usize>,
    sectors: u64,
    label: String,
    root: Node,
    /// A sector whose own sum does not fit it.
    broken: bool,
}

/// What a file that is no readable image is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Looks {
    Packed,
    OtherImage,
    Music,
    /// A data track that ends or breaks before the game could be found.
    CutShort,
    Broken,
    Other,
}

/// **What a file is by its first and last bytes**, for one no data track was
/// found in. `disc` says its name is a disc image's.
pub fn looks(head: &[u8], tail: &[u8], len: u64, disc: bool) -> Looks {
    let starts = |magic: &[u8]| head.starts_with(magic);
    if starts(b"PK\x03\x04")
        || starts(b"PK\x05\x06")
        || starts(b"7z\xBC\xAF\x27\x1C")
        || starts(b"Rar!\x1A\x07")
        || starts(&[0x1F, 0x8B])
        || starts(b"BZh")
        || starts(b"\xFD7zXZ\0")
        || starts(b"\x28\xB5\x2F\xFD")
        || starts(b"MSCF")
        || starts(b"ISc(")
        || starts(b"\x60\xEA")
        || head.get(257..262) == Some(b"ustar")
    {
        return Looks::Packed;
    }
    let end = |back: usize, magic: &[u8]| {
        tail.len()
            .checked_sub(back)
            .is_some_and(|at| tail[at..].starts_with(magic))
    };
    if end(12, b"NER5")
        || end(8, b"NERO")
        || end(512, b"koly")
        || end(512, b"conectix")
        || starts(b"MComprHD")
        || starts(b"CISO")
        || starts(b"DAA\0")
        || starts(b"GBI\0")
        || starts(b"vhdxfile")
        || starts(b"KDMV")
        || starts(b"QFI\xFB")
        || starts(b"conectix")
        // DiscJuggler ends with its version and where its table begins.
        || disc && tail.len() >= 8 && matches!(word(&tail[tail.len() - 8..]), 0x8000_0004..=0x8000_0006)
    {
        return Looks::OtherImage;
    }
    if starts(b"RIFF") && head.get(8..12) == Some(b"WAVE")
        || starts(b"fLaC")
        || starts(b"ID3")
        || starts(b"OggS")
        || starts(b"MAC ")
        || starts(&[0xFF, 0xFB])
    {
        return Looks::Music;
    }
    if data_in(head).is_some() {
        return if len < 64 * 2352 {
            Looks::CutShort
        } else {
            Looks::Broken
        };
    }
    if disc {
        return if len < 64 * BLOCK as u64 {
            Looks::CutShort
        } else if len % 2352 == 0 || len % 2448 == 0 {
            // Most tracks begin with a silence.
            Looks::Music
        } else if head.iter().all(|&b| b == 0) {
            Looks::Broken
        } else {
            Looks::Other
        };
    }
    Looks::Other
}

impl<R: Read + Seek> Image<R> {
    /// The data track of `input`, or `None` where no volume begins in it.
    pub fn open(mut input: R) -> io::Result<Option<Self>> {
        const MAGIC: &[u8] = b"\x01CD001\x01";
        let len = input.seek(SeekFrom::End(0))?;
        input.seek(SeekFrom::Start(0))?;
        let mut head = Vec::new();
        input.by_ref().take(HEAD as u64).read_to_end(&mut head)?;
        let mut from = 0;
        while let Some(at) = head[from..]
            .windows(MAGIC.len())
            .position(|w| w == MAGIC)
            .map(|n| from + n)
        {
            from = at + 1;
            let Some(volume) = head.get(at..at + BLOCK) else {
                break;
            };
            if volume[128..132] != [0, 8, 8, 0] {
                continue;
            }
            // Another description follows, one sector on: that tells how
            // long a sector is here.
            let follows =
                |stride: usize| head.get(at + stride + 1..at + stride + 6) == Some(&b"CD001"[..]);
            let whole = [16, 24]
                .into_iter()
                .find(|&o| at >= o && data_in(&head[at - o..]) == Some(o));
            let (start, bare, strides) = match whole {
                Some(offset) => (at - offset, None, [2352, 2448]),
                None => (at, Some(0), [BLOCK, 2336]),
            };
            let Some(stride) = strides.into_iter().find(|&s| follows(s)).or_else(|| {
                strides
                    .into_iter()
                    .find(|&s| (start.saturating_sub(16 * s)) < 16 && start >= 16 * s)
            }) else {
                continue;
            };
            // Without its sync, a sector of the other mode still begins with
            // eight bytes that are not the data's.
            let (start, bare) = match bare {
                Some(_) if stride != BLOCK => (start.saturating_sub(8), Some(8)),
                _ => (start, bare),
            };
            let Some(base) = start.checked_sub(16 * stride) else {
                continue;
            };
            let Some(root) = record(&volume[156..190]).filter(|r| r.dir) else {
                continue;
            };
            return Ok(Some(Self {
                sectors: (len - base as u64) / stride as u64,
                base: base as u64,
                stride,
                bare,
                label: String::from_utf8_lossy(&volume[40..72])
                    .trim()
                    .to_uppercase(),
                input,
                root,
                broken: false,
            }));
        }
        Ok(None)
    }
}

impl Image<BufReader<File>> {
    /// [`Image::open`] of a file, or what the file is instead.
    pub fn file(path: &Path) -> Result<Result<Self, Looks>, Trouble> {
        let fault = |e: io::Error| Trouble::reading(path, &e);
        let mut file = File::open(path).map_err(fault)?;
        let len = file.metadata().map_err(fault)?.len();
        let mut head = vec![0; 512.min(len as usize)];
        file.read_exact(&mut head).map_err(fault)?;
        let mut tail = head.clone();
        file.seek(SeekFrom::Start(len - tail.len() as u64))
            .and_then(|_| file.read_exact(&mut tail))
            .map_err(fault)?;
        let input = BufReader::with_capacity(256 * 1024, file);
        Ok(match Self::open(input).map_err(fault)? {
            Some(image) => Ok(image),
            None => Err(looks(&head, &tail, len, named(path))),
        })
    }
}

/// The endings disc images go by. Only a hint: what is inside decides.
pub fn named(path: &Path) -> bool {
    ending(
        path,
        &[
            "iso", "mdf", "bin", "img", "cdr", "nrg", "cdi", "ccd", "mds", "cue", "raw",
        ],
    )
}

pub fn ending(path: &Path, of: &[&str]) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| of.iter().any(|x| e.eq_ignore_ascii_case(x)))
}

impl<R: Read + Seek> Tree for Image<R> {
    fn root(&self) -> Node {
        self.root.clone()
    }
    fn damaged(&self) -> bool {
        self.broken
    }
    fn label(&self) -> &str {
        &self.label
    }

    fn read(&mut self, item: &Node) -> Result<Vec<u8>, Trouble> {
        let At::Sector(lba) = item.at else {
            return Err(damaged("not of this image"));
        };
        if item.len > LIMIT {
            return Err(damaged(format!("{} bytes at sector {lba}", item.len)));
        }
        let needs = u64::from(lba) + item.len.div_ceil(BLOCK) as u64;
        if needs > self.sectors {
            return Err(Trouble::new(
                Kind::CutShort,
                format!("sector {needs} needed, {} there", self.sectors),
            ));
        }
        let fault = |e: io::Error| Trouble::reading(Path::new("the image"), &e);
        let start = self.base + self.stride as u64 * u64::from(lba);
        self.input.seek(SeekFrom::Start(start)).map_err(fault)?;
        let mut data = vec![0; item.len];
        if self.stride == BLOCK {
            self.input.read_exact(&mut data).map_err(fault)?;
            return Ok(data);
        }
        let mut sector = vec![0; self.stride];
        for (n, chunk) in data.chunks_mut(BLOCK).enumerate() {
            self.input.read_exact(&mut sector).map_err(fault)?;
            let from = self.bare.or_else(|| data_in(&sector)).ok_or_else(|| {
                damaged(format!("sector {} is no data", u64::from(lba) + n as u64))
            })?;
            if from == 16 {
                let sum = word(&sector[2064..]);
                // Some programs leave the sums out.
                self.broken |= sum != 0 && sum != sector_sum(&sector[..2064]);
            }
            chunk.copy_from_slice(&sector[from..from + chunk.len()]);
        }
        Ok(data)
    }

    fn list(&mut self, folder: &Node) -> Result<Listing, Trouble> {
        if !folder.dir || folder.len > BLOCK * 512 {
            return Err(damaged("a folder that is none"));
        }
        let data = self.read(folder)?;
        let mut result = Listing::new();
        for block in data.chunks(BLOCK) {
            let mut rest = block;
            while let Some(&n) = rest.first().filter(|&&n| n >= 34) {
                let Some(row) = rest.get(..usize::from(n)) else {
                    break;
                };
                rest = &rest[usize::from(n)..];
                // One record that does not read is not the end of the rest.
                let (Some(node), Some(raw)) = (record(row), row.get(33..33 + usize::from(row[32])))
                else {
                    continue;
                };
                let Ok(text) = std::str::from_utf8(raw) else {
                    continue;
                };
                if raw == [0] || raw == [1] {
                    continue;
                }
                let name = text
                    .split(';')
                    .next()
                    .unwrap_or(text)
                    .trim_end_matches('.')
                    .to_ascii_uppercase();
                result.entry(name).or_insert(node);
            }
        }
        Ok(result)
    }
}

/// A CD in a drive, a mounted image, or any folder.
pub struct Files(pub PathBuf);

impl Tree for Files {
    fn root(&self) -> Node {
        Node {
            len: 0,
            dir: true,
            at: At::Path(self.0.clone()),
        }
    }
    fn list(&mut self, folder: &Node) -> Result<Listing, Trouble> {
        let At::Path(path) = &folder.at else {
            return Err(damaged("not of this folder"));
        };
        let rows = fs::read_dir(path).map_err(|e| Trouble::reading(path, &e))?;
        let mut result = Listing::new();
        for row in rows.flatten() {
            // A link could lead anywhere, and round in circles.
            let (Ok(kind), Some(name)) = (
                row.file_type(),
                row.file_name().to_str().map(str::to_ascii_uppercase),
            ) else {
                continue;
            };
            if kind.is_symlink() {
                continue;
            }
            let len = row.metadata().map_or(0, |m| m.len());
            result.entry(name).or_insert(Node {
                len: usize::try_from(len).unwrap_or(usize::MAX),
                dir: kind.is_dir(),
                at: At::Path(row.path()),
            });
        }
        Ok(result)
    }
    fn read(&mut self, file: &Node) -> Result<Vec<u8>, Trouble> {
        let At::Path(path) = &file.at else {
            return Err(damaged("not of this folder"));
        };
        if file.len > LIMIT {
            return Err(damaged(format!("{}: {} bytes", path.display(), file.len)));
        }
        let mut data = Vec::with_capacity(file.len);
        File::open(path)
            .and_then(|f| f.take(LIMIT as u64).read_to_end(&mut data))
            .map_err(|e| Trouble::reading(path, &e))?;
        if data.len() < file.len {
            return Err(Trouble::new(
                Kind::CutShort,
                format!("{}: {} of {} bytes", path.display(), data.len(), file.len),
            ));
        }
        Ok(data)
    }
}

/// The folders of `tree`, the nearest first and no deeper than `deepest`. A
/// folder that does not read is left out, the root alone is a fault.
pub fn walk(tree: &mut dyn Tree, deepest: usize, stop: &AtomicBool) -> Result<Folders, Trouble> {
    let mut pending = VecDeque::from([(Vec::<String>::new(), tree.root())]);
    let (mut visited, mut listed) = (BTreeSet::new(), 0usize);
    let mut folders = Folders::new();
    while let Some((path, dir)) = pending.pop_front() {
        if stop.load(Ordering::Relaxed)
            || visited.len() >= MOST_FOLDERS
            || !visited.insert(dir.at.clone())
        {
            continue;
        }
        listed = listed.saturating_add(dir.len);
        if listed > MOST_LISTED {
            break;
        }
        let entries = match tree.list(&dir) {
            Ok(entries) => entries,
            Err(fault) if path.is_empty() => return Err(fault),
            Err(_) => continue,
        };
        if path.len() < deepest.min(DEEPEST) {
            for (name, entry) in entries.iter().filter(|(_, e)| e.dir) {
                let mut child = path.clone();
                child.push(name.clone());
                pending.push_back((child, entry.clone()));
            }
        }
        folders.insert(path, entries);
    }
    Ok(folders)
}

/// Where a file or folder of a [`Files`] tree is, spelt as the disk has it.
pub fn place_of(folders: &Folders, path: &[String]) -> Option<PathBuf> {
    let (name, up) = path.split_last()?;
    match &folders.get(up)?.get(name)?.at {
        At::Path(path) => Some(path.clone()),
        At::Sector(_) | At::Packed(_) => None,
    }
}

/// The game a tree holds.
#[derive(Debug, Clone)]
pub struct Game {
    /// Its folder in the tree.
    pub path: Vec<String>,
    pub edition: Edition,
    /// The archive's length and sum, for DETAILS.
    pub detail: String,
    pub len: usize,
}

/// **The best copy of the game in a tree**: the one of the edition that plays
/// best, however many there are (Titanium's CD alone holds two). `None` where
/// there is no archive at all.
pub fn best(tree: &mut dyn Tree, folders: &Folders) -> Result<Option<Game>, Trouble> {
    let mut found: Vec<_> = folders
        .iter()
        .filter_map(|(path, files)| Some((path, files.get(ARCHIVE).filter(|e| !e.dir)?)))
        .collect();
    // The whole Titanium's length first: with it found, no other is read.
    found.sort_by_key(|(path, e)| (e.len as u64 != titanium::ARCHIVE_BYTES, path.len()));
    let (mut best, mut fault) = (None::<Game>, None);
    for (path, file) in found.into_iter().take(12) {
        let bytes = match tree.read(file) {
            Ok(bytes) => bytes,
            Err(trouble) => {
                fault.get_or_insert(trouble);
                continue;
            }
        };
        let edition = Edition::of(&bytes);
        if best.as_ref().is_none_or(|b| edition < b.edition) {
            best = Some(Game {
                path: path.clone(),
                edition,
                detail: format!(
                    "{}/{ARCHIVE}: {} bytes, CRC-32 {:08X}",
                    path.join("/"),
                    bytes.len(),
                    crc32::crc32(&bytes)
                ),
                len: bytes.len(),
            });
        }
        if edition == Edition::Titanium {
            break;
        }
    }
    match (best, fault) {
        (Some(game), None) => Ok(Some(game)),
        // The good copy could not be read: that is what to say, not that
        // the other one is of the wrong edition.
        (Some(game), Some(_)) if game.edition.plays() => Ok(Some(game)),
        (_, Some(fault)) => Err(fault),
        (None, None) => Ok(None),
    }
}

/// **The files of the game at `path`** by the names they are kept under: the
/// loose ones beside the archive, then the media folders, which a disc keeps
/// higher up or in `DATA`.
pub fn selection(folders: &Folders, path: &[String]) -> Result<BTreeMap<String, Node>, Trouble> {
    let game = folders
        .get(path)
        .ok_or_else(|| Trouble::new(Kind::NotInHere, path.join("/")))?;
    let mut files = BTreeMap::new();
    for name in LOOSE {
        if let Some(file) = game.get(name).filter(|f| !f.dir) {
            files.insert(name.to_owned(), file.clone());
        }
    }
    for (dir, ext) in MEDIA {
        let mut bases = vec![path.to_vec()];
        if dir != "MISSIONS" {
            let mut parent = path.to_vec();
            while parent.pop().is_some() {
                bases.push(parent.clone());
                let mut data = parent.clone();
                data.push("DATA".into());
                bases.push(data);
            }
        } else if path.last().is_some_and(|p| p == "MERCS") {
            bases.push(Vec::new());
        }
        for mut base in bases {
            base.push(dir.into());
            let Some(entries) = folders.get(&base) else {
                continue;
            };
            let before = files.len();
            for (name, file) in entries {
                if !file.dir && file.len > 0 && allowed(name, ext) {
                    files.insert(format!("{dir}/{name}"), file.clone());
                }
            }
            if files.len() > before {
                break;
            }
        }
    }
    let size = files
        .values()
        .try_fold(0usize, |sum, f| sum.checked_add(f.len));
    if files.len() > 1024 || size.is_none_or(|size| size > LIMIT) {
        return Err(damaged(format!("{} files, {size:?} bytes", files.len())));
    }
    Ok(files)
}

fn allowed(name: &str, extension: &str) -> bool {
    let Some((stem, ext)) = name.split_once('.') else {
        return false;
    };
    ext == extension
        && (1..=8).contains(&stem.len())
        && stem
            .bytes()
            .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'_')
        && !matches!(stem, "CON" | "AUX" | "NUL" | "PRN")
        && !(stem.len() == 4
            && (stem.starts_with("COM") || stem.starts_with("LPT"))
            && stem.as_bytes()[3].is_ascii_digit())
}

/// Where the copies are kept.
pub fn media_root() -> Result<PathBuf, Trouble> {
    Ok(crate::machine::paths::env_path("LOCALAPPDATA")
        .or_else(crate::machine::paths::data_dir)
        .ok_or_else(|| Trouble::new(Kind::NotCopied, "no local app data folder"))?
        .join("Mercs")
        .join("Media"))
}

/// The catalogues a preview edition may come with.
const CATALOGUES: [&str; 3] = [
    "3216b2f1ffd752796cbdce831f1de87ee4c969600fa92695dac3aadcb25828d3",
    "ba937f0ca644854a3a8a28ef8b1033ef5d9e5c1c7c4874a82516fbb9f1354f3c",
    "f59de3cce3e7ec16cc9dc1d539cf19d2b8d1673f107a3b0d8f280c069d2d1bf0",
];

/// What of the files read is not as the edition has it.
fn faults(edition: Edition, contents: &[(String, Vec<u8>)]) -> Vec<String> {
    let mut problems = Vec::new();
    let of = |name: &str| {
        contents
            .iter()
            .find(|(file, _)| file.eq_ignore_ascii_case(name))
            .map(|(_, bytes)| bytes)
    };
    if edition != Edition::Titanium {
        if let Some(bytes) = of("MW2SHELL.DLL") {
            let sum = mercs_net::identity::hex(&mercs_net::identity::sha256(bytes));
            if !CATALOGUES.contains(&sum.as_str()) {
                problems.push(format!("MW2SHELL.DLL - unknown catalogue {sum}"));
            }
        }
        return problems;
    }
    for &(name, ..) in titanium::FILES {
        match of(name) {
            Some(bytes) => {
                if let Some(reason) = titanium::mismatch(name, bytes) {
                    problems.push(format!("{name} - {reason}"));
                }
            }
            None if !name.starts_with("Missions/") => problems.push(format!("{name} is missing.")),
            None => {}
        }
    }
    problems
}

/// **Copy the game at `game` out of `tree`** into a folder of its own below
/// `root`, named by what is in it, and give that folder. It is there whole or
/// not at all.
pub fn copy(
    tree: &mut dyn Tree,
    folders: &Folders,
    game: &Game,
    root: &Path,
    stop: &AtomicBool,
) -> Result<PathBuf, Trouble> {
    let files = selection(folders, &game.path)?;
    let size: usize = files.values().map(|f| f.len).sum();
    room(root, size as u64)?;
    // Read once, with a total size bound. Never extract an unrecognised
    // archive, arbitrary filenames, installers, patches or CD audio.
    let mut contents = Vec::new();
    let mut digest = ring::digest::Context::new(&ring::digest::SHA256);
    for (name, entry) in files {
        if stop.load(Ordering::Relaxed) {
            return Err(Trouble::new(Kind::NotCopied, "stopped"));
        }
        let bytes = tree.read(&entry)?;
        digest.update(name.as_bytes());
        digest.update(&(bytes.len() as u64).to_le_bytes());
        digest.update(&bytes);
        contents.push((name, bytes));
    }
    let problems = faults(game.edition, &contents);
    if !problems.is_empty() {
        let kind = if tree.damaged() {
            Kind::Damaged
        } else {
            Kind::Changed
        };
        return Err(Trouble::new(
            kind,
            format!("{}\n{}", problems.join("\n"), titanium::HELP),
        ));
    }
    let name = mercs_net::identity::hex(digest.finish().as_ref());
    // A copy someone has changed since is left alone, and a good one made
    // beside it.
    for n in 1..=9 {
        let dest = root.join(if n == 1 {
            name.clone()
        } else {
            format!("{name}-{n}")
        });
        if !dest.exists() {
            write(&contents, root, &dest)?;
            return Ok(dest);
        }
        if contents
            .iter()
            .all(|(name, data)| same(&dest.join(name), data))
        {
            return Ok(dest);
        }
    }
    Err(Trouble::new(
        Kind::NotCopied,
        format!("nine changed copies in {}", root.display()),
    ))
}

fn same(file: &Path, data: &[u8]) -> bool {
    fs::metadata(file).is_ok_and(|m| m.len() == data.len() as u64)
        && fs::read(file).is_ok_and(|kept| kept == data)
}

/// Whether `size` bytes fit where `root` is or will be.
pub fn room(root: &Path, size: u64) -> Result<(), Trouble> {
    let there = root.ancestors().find(|p| p.is_dir());
    match there.and_then(crate::runtime::space) {
        Some(free) if free < size + 16 * 1024 * 1024 => Err(Trouble::new(
            Kind::NoRoom,
            format!(
                "{} MB needed at {}, {} MB free",
                size.div_ceil(1_000_000),
                root.display(),
                free / 1_000_000
            ),
        )),
        _ => Ok(()),
    }
}

fn write(contents: &[(String, Vec<u8>)], root: &Path, dest: &Path) -> Result<(), Trouble> {
    let fault = |e: io::Error| Trouble::writing(root, &e);
    fs::create_dir_all(root).map_err(fault)?;
    let nonce = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let temp = root.join(format!("pending-{}-{nonce}", std::process::id()));
    fs::create_dir(&temp).map_err(fault)?;
    let stage = || -> io::Result<()> {
        for (name, data) in contents {
            let file = temp.join(name);
            fs::create_dir_all(file.parent().unwrap())?;
            File::create_new(&file)?.write_all(data)?;
            if fs::read(&file)? != *data {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    format!("{name} failed verification after copying."),
                ));
            }
        }
        fs::rename(&temp, dest)
    };
    stage().map_err(|error| {
        let _ = fs::remove_dir_all(&temp);
        fault(error)
    })
}

#[cfg(test)]
#[path = "disc_tests.rs"]
pub mod tests;
