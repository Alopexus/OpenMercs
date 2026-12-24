//! Disc images made here, of every kind, with nothing of the original's.
use super::*;
use std::io::Cursor;

/// The made-up archives: `TEST:` and an edition's name.
pub fn edition(archive: &[u8]) -> Option<Edition> {
    let name = archive.strip_prefix(b"TEST:")?;
    Some(match name.split(|&b| b == b' ').next()? {
        b"titanium" => Edition::Titanium,
        b"first" => Edition::FirstWindows,
        b"almost" => Edition::AlmostTitanium,
        b"dos" => Edition::Dos,
        b"low" => Edition::LowColour,
        _ => Edition::Unknown,
    })
}

/// How an image keeps its sectors.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kept {
    /// The data alone: `.iso`.
    Plain,
    /// Whole sectors: `.bin`, `.img`.
    Whole,
    /// Whole, with the subchannel: `.mdf`.
    Subchannel,
    /// Whole, of the disc's other mode.
    ModeTwo,
    /// The other mode, without its sync.
    Bare,
}
pub const EVERY: [Kept; 5] = [
    Kept::Plain,
    Kept::Whole,
    Kept::Subchannel,
    Kept::ModeTwo,
    Kept::Bare,
];

fn both(row: &mut [u8], at: usize, value: u32) {
    row[at..at + 4].copy_from_slice(&value.to_le_bytes());
    row[at + 4..at + 8].copy_from_slice(&value.to_be_bytes());
}

pub fn row(lba: u32, len: u32, dir: bool, name: &[u8]) -> Vec<u8> {
    let mut b = vec![0; 33 + name.len() + usize::from(name.len() % 2 == 0)];
    b[0] = b.len() as u8;
    both(&mut b, 2, lba);
    both(&mut b, 10, len);
    b[25] = if dir { 2 } else { 0 };
    b[32] = name.len() as u8;
    b[33..33 + name.len()].copy_from_slice(name);
    b
}

/// A disc's data: `files` by their paths, folders made as they are needed.
pub fn volume(label: &str, files: &[(&str, &[u8])]) -> Vec<u8> {
    let mut folders: BTreeMap<String, Vec<(String, Option<usize>)>> = BTreeMap::new();
    folders.insert(String::new(), Vec::new());
    for (n, (path, _)) in files.iter().enumerate() {
        let parts: Vec<&str> = path.split('/').collect();
        for depth in 0..parts.len() {
            let up = parts[..depth].join("/");
            let name = parts[depth].to_owned();
            let file = (depth + 1 == parts.len()).then_some(n);
            let rows = folders.entry(up).or_default();
            if !rows.iter().any(|(had, _)| *had == name) {
                rows.push((name, file));
            }
        }
    }
    let mut next = 18u32;
    let mut place = |blocks: usize| {
        let at = next;
        next += blocks as u32;
        at
    };
    let at_folder: BTreeMap<String, u32> = folders.keys().map(|k| (k.clone(), place(1))).collect();
    let at_file: Vec<u32> = files
        .iter()
        .map(|(_, data)| place(data.len().div_ceil(BLOCK).max(1)))
        .collect();
    let mut data = vec![0u8; next as usize * BLOCK];
    let pvd = &mut data[16 * BLOCK..17 * BLOCK];
    pvd[..7].copy_from_slice(b"\x01CD001\x01");
    pvd[40..72].fill(b' ');
    pvd[40..40 + label.len()].copy_from_slice(label.as_bytes());
    both(pvd, 80, next);
    pvd[128..132].copy_from_slice(&[0, 8, 8, 0]);
    let root = row(at_folder[""], BLOCK as u32, true, &[0]);
    pvd[156..156 + root.len()].copy_from_slice(&root);
    data[17 * BLOCK..17 * BLOCK + 7].copy_from_slice(b"\xFFCD001\x01");
    for (path, rows) in &folders {
        let mut at = at_folder[path] as usize * BLOCK;
        let own = at_folder[path];
        for name in [[0u8], [1]] {
            let r = row(own, BLOCK as u32, true, &name);
            data[at..at + r.len()].copy_from_slice(&r);
            at += r.len();
        }
        for (name, file) in rows {
            let r = match file {
                Some(n) => row(
                    at_file[*n],
                    files[*n].1.len() as u32,
                    false,
                    format!("{name};1").as_bytes(),
                ),
                None => {
                    let child = if path.is_empty() {
                        name.clone()
                    } else {
                        format!("{path}/{name}")
                    };
                    row(at_folder[&child], BLOCK as u32, true, name.as_bytes())
                }
            };
            data[at..at + r.len()].copy_from_slice(&r);
            at += r.len();
        }
    }
    for (n, (_, bytes)) in files.iter().enumerate() {
        let at = at_file[n] as usize * BLOCK;
        data[at..at + bytes.len()].copy_from_slice(bytes);
    }
    data
}

/// The same disc as `kept` has it.
pub fn kept(volume: &[u8], kept: Kept) -> Vec<u8> {
    let mut out = Vec::new();
    for (n, block) in volume.chunks(BLOCK).enumerate() {
        match kept {
            Kept::Plain => out.extend(block),
            Kept::Bare => {
                out.extend([0u8; 8]);
                out.extend(block);
                out.extend([0u8; 280]);
            }
            _ => {
                let mut sector = SYNC.to_vec();
                sector.extend([0, (n / 75) as u8, (n % 75) as u8]);
                if kept == Kept::ModeTwo {
                    sector.push(2);
                    sector.extend([0u8; 8]);
                    sector.extend(block);
                } else {
                    sector.push(1);
                    sector.extend(block);
                    let sum = sector_sum(&sector);
                    sector.extend(sum.to_le_bytes());
                }
                sector.resize(if kept == Kept::Subchannel { 2448 } else { 2352 }, 0);
                out.extend(sector);
            }
        }
    }
    out
}

/// A disc laid out as Titanium's is, with the best copy `good`.
pub fn disc(good: &[u8]) -> Vec<u8> {
    volume(
        "TITAN_MERCS",
        &[
            ("SETUP.EXE", b"MZ"),
            ("INSTALL/8BIT/MW2.PRJ", b"TEST:low"),
            ("INSTALL/8BIT/SKYGND.PAR", b"eight"),
            ("INSTALL/16BIT/MW2.PRJ", good),
            ("INSTALL/16BIT/SKYGND.PAR", b"sixteen"),
            ("INSTALL/DATA/SMK/BUTTON.SHP", b"no video"),
            ("INSTALL/DATA/KEATING/TRA1001S.SFL", b"speech"),
            ("SMK/INTRO.SMK", b"video"),
        ],
    )
}

/// An archive longer than a sector, so that its last byte is in the third.
pub fn archive(edition: &str) -> Vec<u8> {
    let mut bytes = format!("TEST:{edition} ").into_bytes();
    bytes.resize(2 * BLOCK + 1, 7);
    bytes
}

/// A folder of the test's own.
pub fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("openmercs-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

static GO: std::sync::LazyLock<std::sync::Arc<AtomicBool>> =
    std::sync::LazyLock::new(Default::default);

type Found = (Image<Cursor<Vec<u8>>>, Folders, Game);

fn found(bytes: Vec<u8>) -> Result<Found, Trouble> {
    let mut image = Image::open(Cursor::new(bytes))
        .unwrap()
        .ok_or_else(|| Trouble::new(Kind::NotADisc, ""))?;
    let folders = walk(&mut image, usize::MAX, &GO)?;
    let game = best(&mut image, &folders)?.ok_or_else(|| Trouble::new(Kind::NotInHere, ""))?;
    Ok((image, folders, game))
}

/// **One disc is one disc**, however its sectors are kept, and with the
/// silence before it that some programs keep too.
#[test]
fn every_kind_of_image_gives_the_same_game() {
    let good = archive("first");
    let volume = disc(&good);
    for way in EVERY {
        for before in [0, 150] {
            let sector = kept(&volume[..BLOCK], way).len();
            let mut bytes = vec![0; before * sector];
            bytes.extend(kept(&volume, way));
            let (mut image, folders, game) =
                found(bytes).unwrap_or_else(|e| panic!("{way:?} {before}: {e:?}"));
            assert_eq!(game.path, ["INSTALL", "16BIT"], "{way:?}");
            assert_eq!(game.edition, Edition::FirstWindows);
            assert_eq!(image.label(), "TITAN_MERCS");
            let files = selection(&folders, &game.path).unwrap();
            assert_eq!(
                files.keys().map(String::as_str).collect::<Vec<_>>(),
                [
                    "KEATING/TRA1001S.SFL",
                    "MW2.PRJ",
                    "SKYGND.PAR",
                    "SMK/INTRO.SMK"
                ]
            );
            assert_eq!(image.read(&files["MW2.PRJ"]).unwrap(), good);
            assert_eq!(image.read(&files["SKYGND.PAR"]).unwrap(), b"sixteen");
            assert!(!image.damaged());
        }
    }
}

/// **A cut-off file is told from a scratched one**, and a disc that says it
/// is longer than the file, with all the game in it, plays.
#[test]
fn a_cut_or_scratched_image_says_which() {
    let volume = disc(&archive("first"));
    for way in EVERY {
        let bytes = kept(&volume, way);
        let short = bytes[..bytes.len() * 2 / 3].to_vec();
        assert_eq!(found(short).err().unwrap().kind, Kind::CutShort, "{way:?}");
    }
    let mut long = volume.clone();
    both(&mut long[16 * BLOCK..], 80, 400_000);
    assert!(found(long).is_ok());

    // One byte of the archive's second sector, in a kind that keeps sums.
    let sector = (0..volume.len() / BLOCK)
        .find(|n| volume[n * BLOCK..].starts_with(b"TEST:first"))
        .unwrap()
        + 1;
    let mut bytes = kept(&volume, Kept::Whole);
    bytes[sector * 2352 + 100] ^= 1;
    let (image, ..) = found(bytes.clone()).unwrap();
    assert!(image.damaged());
    // And one whose sync is gone.
    bytes[sector * 2352 + 5] = 0;
    assert_eq!(found(bytes).err().unwrap().kind, Kind::Damaged);
}

/// **What an image says is not believed**: folders that lead round in
/// circles or out of it, lengths past its end, names that climb.
#[test]
fn a_hostile_image_writes_only_its_own_names_in_its_own_folder() {
    let mut bytes = volume(
        "MERCS",
        &[
            ("MERCS/MW2.PRJ", b"TEST:first"),
            ("MERCS/EVIL.EXE", b"MZ"),
            ("MERCS/SMK/GOOD.SMK", b"video"),
            ("MERCS/SMK/..\\..\\OUT.SMK", b"out"),
            ("MERCS/SMK/CON.SMK", b"device"),
            ("MERCS/SMK/C:X.SMK", b"stream"),
            ("MERCS/SMK/A.B.SMK", b"two"),
            ("MERCS/SMK/TOOLONGNAME.SMK", b"long"),
            ("MERCS/SMK/lower.smk", b"case"),
        ],
    );
    let root = 18 * BLOCK;
    let end = (0..)
        .scan(root, |at, _| {
            let n = usize::from(bytes[*at]);
            *at += n;
            (n > 0).then_some(*at)
        })
        .last()
        .unwrap();
    let mut at = end;
    for r in [
        row(18, BLOCK as u32, true, b"LOOP"),
        row(4_000_000_000, BLOCK as u32, true, b"FAR"),
        row(18, u32::MAX, true, b"HUGE"),
        row(18, 5, false, &[0xFF, 0xFE, b'X']),
    ] {
        bytes[at..at + r.len()].copy_from_slice(&r);
        at += r.len();
    }
    let up = scratch("hostile");
    let media = up.join("Media");
    let (mut image, folders, game) = found(bytes).unwrap();
    let made = copy(&mut image, &folders, &game, &media, &GO).unwrap();
    let names = |dir: &Path| {
        let mut names: Vec<_> = fs::read_dir(dir)
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        names
    };
    assert_eq!(names(&up), ["Media"]);
    assert_eq!(names(&media).len(), 1, "nothing pending is left");
    assert_eq!(names(&made), ["MW2.PRJ", "SMK"]);
    assert_eq!(names(&made.join("SMK")), ["GOOD.SMK", "LOWER.SMK"]);
    fs::remove_dir_all(up).unwrap();

    let huge = volume("MERCS", &[("MW2.PRJ", b"TEST:first")]);
    let mut huge = huge;
    let entry = huge.windows(9).position(|w| w == b"MW2.PRJ;1").unwrap() - 33;
    both(&mut huge[entry..], 10, u32::MAX - 1);
    assert_eq!(found(huge).err().unwrap().kind, Kind::Damaged);
}

/// **A copy is made once**, and one changed since is left and made anew.
#[test]
fn a_copy_is_used_again_and_a_changed_one_left_alone() {
    let root = scratch("copy");
    let make = || {
        let (mut image, folders, game) = found(disc(&archive("first"))).unwrap();
        copy(&mut image, &folders, &game, &root, &GO).unwrap()
    };
    let first = make();
    assert_eq!(make(), first);
    fs::write(first.join("SKYGND.PAR"), b"changed").unwrap();
    let second = make();
    assert_ne!(second, first);
    assert_eq!(make(), second);
    assert_eq!(fs::read(first.join("SKYGND.PAR")).unwrap(), b"changed");
    assert_eq!(fs::read(second.join("SKYGND.PAR")).unwrap(), b"sixteen");
    fs::remove_dir_all(root).unwrap();
}

/// **The better copy wins, wherever it is**; Titanium's own files are held
/// to their sums.
#[test]
fn many_copies_on_one_disc_and_a_changed_titanium() {
    let bytes = volume(
        "MY GAMES",
        &[
            ("A/MW2.PRJ", b"TEST:dos"),
            ("B/OLD/MW2.PRJ", b"TEST:first"),
            ("C/MW2.PRJ", b"TEST:other"),
        ],
    );
    assert_eq!(found(bytes).unwrap().2.path, ["B", "OLD"]);
    let root = scratch("changed");
    let (mut image, folders, game) = found(disc(&archive("titanium"))).unwrap();
    let fault = copy(&mut image, &folders, &game, &root, &GO).unwrap_err();
    assert_eq!(fault.kind, Kind::Changed);
    assert!(fault.detail.contains("DATABASE.MW2 is missing"));
    assert_eq!(fs::read_dir(&root).unwrap().count(), 0);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn a_file_that_is_no_disc_is_known_by_its_first_bytes() {
    let big = 200_000_000;
    for (head, disc, what) in [
        (&b"PK\x03\x04rest"[..], true, Looks::Packed),
        (b"7z\xBC\xAF\x27\x1C", false, Looks::Packed),
        (b"Rar!\x1A\x07\x01\0", false, Looks::Packed),
        (b"MComprHD", false, Looks::OtherImage),
        (b"RIFF\0\0\0\0WAVEfmt ", false, Looks::Music),
        (b"MZ program", false, Looks::Other),
    ] {
        assert_eq!(looks(head, head, big, disc), what, "{head:?}");
    }
    let mut nero = vec![1; 512];
    nero[500..504].copy_from_slice(b"NER5");
    assert_eq!(looks(b"x", &nero, big, true), Looks::OtherImage);
    // A music track of a CD: whole sectors, no sync, sound from the start.
    let sound = [5u8; 512];
    assert_eq!(looks(&sound, &sound, 2352 * 9000, true), Looks::Music);
    assert_eq!(looks(&sound, &sound, 2352 * 9000 + 7, true), Looks::Other);
    let silence = [0u8; 512];
    assert_eq!(looks(&silence, &sound, 2352 * 9000, true), Looks::Music);
    assert_eq!(looks(&silence, &silence, 2048 * 9001, true), Looks::Broken);
    assert_eq!(looks(&[], &[], 0, true), Looks::CutShort);
}

/// **The real disc**, where one is named: every file as Titanium has it, and
/// a second import finds the first.
#[test]
#[ignore = "needs MERCS_TITANIUM_DISC pointing to an original disc image"]
fn import_original_titanium_image() {
    let path = PathBuf::from(std::env::var_os("MERCS_TITANIUM_DISC").unwrap());
    let root = scratch("titanium");
    let find = crate::find::look(&path, &GO).unwrap();
    assert_eq!(find.edition, Edition::Titanium);
    let installed = crate::find::bring(&find, &root, &GO, &|_| ()).unwrap();
    for &(name, ..) in titanium::FILES {
        let data = fs::read(installed.join(name.to_uppercase())).unwrap();
        assert_eq!(titanium::mismatch(name, &data), None, "{name}");
    }
    for dir in ["KEATING", "SMK"] {
        let count = fs::read_dir(installed.join(dir)).unwrap().count();
        println!("{dir} files: {count}");
        assert!(count > 0);
    }
    assert_eq!(
        crate::find::bring(&find, &root, &GO, &|_| ()).unwrap(),
        installed
    );
    fs::remove_dir_all(root).unwrap();
}
