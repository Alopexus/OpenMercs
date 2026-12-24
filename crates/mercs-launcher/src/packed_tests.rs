//! Packed files made here, of every kind, with nothing of the original's.
use super::*;
use crate::{
    disc::tests::{Kept, archive, disc, kept, scratch, volume},
    find::{Find, Place, bring, look},
};

static GO: std::sync::LazyLock<Arc<AtomicBool>> = std::sync::LazyLock::new(Default::default);

fn sum(bytes: &[u8]) -> u32 {
    let mut crc = flate2::Crc::new();
    crc.update(bytes);
    crc.sum()
}

/// One thing for a made ZIP, with what a hostile one may say of itself.
#[derive(Clone)]
struct Thing<'a> {
    name: &'a str,
    data: &'a [u8],
    says: u64,
    flags: u16,
    method: u16,
    mode: u32,
}
fn thing<'a>(name: &'a str, data: &'a [u8]) -> Thing<'a> {
    Thing {
        name,
        data,
        says: data.len() as u64,
        flags: 0,
        method: 8,
        mode: 0,
    }
}

fn zip_of(things: &[Thing]) -> Vec<u8> {
    let (mut out, mut directory) = (Vec::new(), Vec::new());
    for t in things {
        let mut data = t.data.to_vec();
        if t.method == 8 {
            let mut deflate =
                flate2::write::DeflateEncoder::new(Vec::new(), flate2::Compression::fast());
            deflate.write_all(t.data).unwrap();
            data = deflate.finish().unwrap();
        }
        let large = t.says >= 0xFFFF_FFFF;
        let says = if large { u32::MAX } else { t.says as u32 };
        let mut row = Vec::new();
        for n in [20, t.flags, t.method, 0, 0] {
            row.extend(n.to_le_bytes());
        }
        for n in [sum(t.data), data.len() as u32, says] {
            row.extend(n.to_le_bytes());
        }
        row.extend((t.name.len() as u16).to_le_bytes());
        let at = out.len() as u32;
        out.extend(b"PK\x03\x04");
        out.extend(&row);
        out.extend([0, 0]);
        out.extend(t.name.as_bytes());
        out.extend(&data);
        directory.extend(b"PK\x01\x02");
        directory.extend([20, if t.mode > 0 { 3 } else { 0 }]);
        directory.extend(&row);
        directory.extend(if large { 12u16 } else { 0 }.to_le_bytes());
        directory.extend([0; 6]);
        directory.extend((t.mode << 16).to_le_bytes());
        directory.extend(at.to_le_bytes());
        directory.extend(t.name.as_bytes());
        if large {
            directory.extend([1, 0, 8, 0]);
            directory.extend(t.says.to_le_bytes());
        }
    }
    let at = out.len() as u32;
    out.extend(&directory);
    out.extend(b"PK\x05\x06\0\0\0\0");
    for _ in 0..2 {
        out.extend((things.len() as u16).to_le_bytes());
    }
    out.extend((directory.len() as u32).to_le_bytes());
    out.extend(at.to_le_bytes());
    out.extend([0, 0]);
    out
}

fn zip_files(files: &[(&str, &[u8])]) -> Vec<u8> {
    zip_of(&files.iter().map(|(n, d)| thing(n, d)).collect::<Vec<_>>())
}

/// A RAR with everything stored as it is: there is no maker of them here.
fn rar_files(files: &[(&str, &[u8])]) -> Vec<u8> {
    let mut out = b"Rar!\x1A\x07\0".to_vec();
    let mut block = |kind: u8, flags: u16, rest: &[u8], data: &[u8]| {
        let mut row = vec![kind];
        row.extend(flags.to_le_bytes());
        row.extend((7 + rest.len() as u16).to_le_bytes());
        row.extend(rest);
        out.extend((sum(&row) as u16).to_le_bytes());
        out.extend(row);
        out.extend(data);
    };
    block(0x73, 0, &[0; 6], &[]);
    for (name, data) in files {
        let name = name.replace('/', "\\");
        let mut row = Vec::new();
        row.extend((data.len() as u32).to_le_bytes());
        row.extend((data.len() as u32).to_le_bytes());
        row.push(2);
        row.extend(sum(data).to_le_bytes());
        row.extend(0x5A8D_6000u32.to_le_bytes());
        row.extend([20, 0x30]);
        row.extend((name.len() as u16).to_le_bytes());
        row.extend(0x20u32.to_le_bytes());
        row.extend(name.as_bytes());
        block(0x74, 0x8000, &row, data);
    }
    block(0x7B, 0x4000, &[], &[]);
    out
}

/// A 7z, by the system's own program; `None` where it has none.
fn seven_files(files: &[(&str, &[u8])]) -> Option<Vec<u8>> {
    let tool = tools().into_iter().find(|t| t.speaks == Speaks::Tar)?;
    let dir = scratch(&format!("seven-{:x}", sum(files[0].1) ^ files.len() as u32));
    let mut command = Command::new(tool.program);
    command
        .current_dir(&dir)
        .args(["--format", "7zip", "-cf", "out"]);
    for (name, data) in files {
        let file = dir.join("in").join(name);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, data).unwrap();
    }
    command.args(["-C", "in", "."]);
    assert!(command.status().unwrap().success());
    let bytes = fs::read(dir.join("out")).unwrap();
    fs::remove_dir_all(dir).unwrap();
    Some(bytes)
}

/// Whether this computer reads RAR and 7z: a bare Linux may not.
fn reads_all() -> bool {
    !tools().is_empty()
}

fn every_kind(files: &[(&str, &[u8])]) -> Vec<(&'static str, Vec<u8>)> {
    let mut all = vec![("a.zip", zip_files(files))];
    if reads_all() {
        all.push(("b.rar", rar_files(files)));
        all.extend(seven_files(files).map(|bytes| ("c.7z", bytes)));
    } else {
        println!("no unpacker here: ZIP alone is tried");
    }
    all
}

/// Look at `file` as at a choice of the player's, and bring the game.
fn take(file: &Path, media: &Path) -> Result<PathBuf, Trouble> {
    let find = look(file, &GO)?;
    assert_eq!(find.place, Place::Packed(file.to_owned()));
    bring(&find, media, &GO, &|_| ())
}

fn names(dir: &Path) -> Vec<String> {
    let mut names: Vec<_> = fs::read_dir(dir)
        .into_iter()
        .flatten()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    names
}

/// **Every kind of packed file, with every form of the game in it**, comes to
/// the same copy, and leaves nothing else behind.
#[test]
fn the_game_is_taken_out_of_every_kind() {
    let dir = scratch("packed");
    let good = archive("first");
    let volume = disc(&good);
    let bin = kept(&volume, Kept::Whole);
    let music = vec![9u8; 2352 * 40];
    let mdf = kept(&volume, Kept::Subchannel);
    let installed: [(&str, &[u8]); 4] = [
        ("Old games/Mercs/MW2.PRJ", &good),
        ("Old games/Mercs/mercswin.exe", b"MZ"),
        ("Old games/Mercs/skygnd.par", b"sixteen"),
        ("Old games/Mercs/SMK/intro.smk", b"video"),
    ];
    let cd: [(&str, &[u8]); 6] = [
        ("cd/Setup.exe", b"MZ"),
        ("cd/Install/8bit/MW2.PRJ", b"TEST:low"),
        ("cd/Install/16bit/MW2.PRJ", &good),
        ("cd/Install/16bit/skygnd.par", b"sixteen"),
        ("cd/KEATING/TRA1001S.SFL", b"speech"),
        ("cd/Smk/Intro.smk", b"video"),
    ];
    let tracks: [(&str, &[u8]); 3] = [
        ("Mercs (Track 02).bin", &music),
        ("Mercs (Track 01).bin", &bin),
        ("Mercs.cue", b"FILE \"Mercs (Track 01).bin\" BINARY"),
    ];
    let image: [(&str, &[u8]); 2] = [("readme.txt", b"hello"), ("discs/M\u{e9}rcs.mdf", &mdf)];
    for (what, files) in [
        ("installed", &installed[..]),
        ("cd", &cd[..]),
        ("tracks", &tracks[..]),
        ("image", &image[..]),
    ] {
        for (name, bytes) in every_kind(files) {
            // Under its own name, and under one that says nothing.
            for name in [name, "game.bin"] {
                let (file, media) = (dir.join(name), dir.join("Media"));
                fs::write(&file, &bytes).unwrap();
                let made = take(&file, &media).unwrap_or_else(|e| panic!("{what} {name}: {e:?}"));
                assert_eq!(
                    fs::read(made.join("MW2.PRJ")).unwrap(),
                    good,
                    "{what} {name}"
                );
                assert_eq!(fs::read(made.join("SKYGND.PAR")).unwrap(), b"sixteen");
                assert_eq!(fs::read(made.join("SMK/INTRO.SMK")).unwrap(), b"video");
                assert_eq!(names(&media).len(), 1, "{what} {name}: {:?}", names(&media));
                fs::remove_dir_all(&media).unwrap();
                fs::remove_file(&file).unwrap();
            }
        }
    }
    fs::remove_dir_all(dir).unwrap();
}

/// **A packed file in a packed file, and no deeper.**
#[test]
fn one_packed_file_in_another() {
    let dir = scratch("inner");
    let good = archive("first");
    let one = zip_files(&[("MW2.PRJ", &good), ("MERCSWIN.EXE", b"MZ")]);
    let two = zip_files(&[("mercs.zip", &one)]);
    let three = zip_files(&[("more.zip", &two)]);
    let media = dir.join("Media");
    for (bytes, fits) in [(&two, true), (&three, false)] {
        let file = dir.join("a.zip");
        fs::write(&file, bytes).unwrap();
        match take(&file, &media) {
            Ok(made) => assert!(fits && made.join("MW2.PRJ").is_file()),
            Err(trouble) => assert!(!fits && trouble.kind == Kind::NotInHere, "{trouble:?}"),
        }
    }
    assert_eq!(names(&media).len(), 1);
    fs::remove_dir_all(dir).unwrap();
}

/// **What cannot be used says why**, in the words of what is in it.
#[test]
fn what_is_wrong_with_a_packed_file_is_told() {
    let dir = scratch("packed-faults");
    let media = dir.join("Media");
    let good = archive("first");
    let whole = kept(&disc(&good), Kept::Plain);
    let dos = volume("MERCENARIES", &[("MERCS/MW2.PRJ", b"TEST:dos")]);
    let linux = volume("LINUX", &[("A.TXT", b"a")]);
    let mut damaged = zip_files(&[("MW2.PRJ", &good), ("MERCS.EXE", b"MZ")]);
    damaged[60] ^= 0x55;
    let locked = Thing {
        flags: 1,
        ..thing("MW2.PRJ", &good)
    };
    let odd = Thing {
        method: 98,
        ..thing("MW2.PRJ", &good)
    };
    let mut cases = vec![
        (
            "dos.zip",
            zip_files(&[("MERCS/MW2.PRJ", b"TEST:dos")]),
            Kind::DosVersion,
        ),
        (
            "dos-disc.zip",
            zip_files(&[("a.iso", &dos)]),
            Kind::DosVersion,
        ),
        (
            "mw2.zip",
            zip_files(&[("MW2.PRJ", b"TEST:?"), ("MW2.EXE", b"")]),
            Kind::MechWarrior2,
        ),
        (
            "half.zip",
            zip_files(&[("MERCSWIN.EXE", b"MZ")]),
            Kind::Unfinished,
        ),
        ("photos.zip", zip_files(&[("a.jpg", b"x")]), Kind::NotInHere),
        (
            "linux.zip",
            zip_files(&[("linux.iso", &linux)]),
            Kind::NotInHere,
        ),
        (
            "short.zip",
            zip_files(&[("a.iso", &whole[..whole.len() * 2 / 3])]),
            Kind::CutShort,
        ),
        ("empty.zip", zip_files(&[]), Kind::NotInHere),
        ("damaged.zip", damaged, Kind::PackedDamaged),
        ("locked.zip", zip_of(&[locked]), Kind::Locked),
        (
            "cut.zip",
            zip_files(&[("MW2.PRJ", &good)])[..80].to_vec(),
            Kind::PackedDamaged,
        ),
    ];
    if reads_all() {
        let rar = rar_files(&[("MW2.PRJ", &good), ("MERCS.EXE", b"MZ")]);
        let mut wrong = rar.clone();
        let at = rar.len() - 60;
        wrong.truncate(at);
        cases.push(("cut.rar", wrong, Kind::PackedDamaged));
        cases.push((
            "dos.rar",
            rar_files(&[("MERCS/MW2.PRJ", b"TEST:dos")]),
            Kind::DosVersion,
        ));
    }
    for (name, bytes, kind) in cases {
        let file = dir.join(name);
        fs::write(&file, bytes).unwrap();
        let trouble = take(&file, &media).expect_err(name);
        assert_eq!(trouble.kind, kind, "{name}: {trouble:?}");
        assert!(names(&media).is_empty(), "{name}: {:?}", names(&media));
    }
    // A packing nobody here knows is for the player's own program.
    let file = dir.join("odd.zip");
    fs::write(&file, zip_of(&[odd])).unwrap();
    let trouble = Packed::open_with(&file, &[], &GO).unwrap_err();
    assert_eq!(trouble.kind, Kind::Packed);
    let file = dir.join("mercs.rar");
    fs::write(&file, rar_files(&[("MW2.PRJ", &good)])).unwrap();
    assert_eq!(
        Packed::open_with(&file, &[], &GO).unwrap_err().kind,
        Kind::Packed
    );
    fs::remove_dir_all(dir).unwrap();
}

/// **One part of several**: told as that, by whichever part is chosen, with
/// the others there and without.
#[test]
fn parts_are_known_by_their_names() {
    let dir = scratch("parts");
    let put = |names: &[&str]| {
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        for name in names {
            fs::write(dir.join(name), b"part").unwrap();
        }
    };
    let of =
        |name: &str| parts(&dir.join(name)).map(|(p, m)| (p.file_name().unwrap().to_owned(), m));
    put(&["Mercs.part1.rar", "Mercs.part2.rar", "Mercs.part3.rar"]);
    for name in ["Mercs.part1.rar", "Mercs.part3.rar"] {
        assert_eq!(of(name), Some(("Mercs.part1.rar".into(), false)));
        let kind = Packed::open_with(&dir.join(name), &[], &GO)
            .unwrap_err()
            .kind;
        assert_eq!(kind, Kind::Parts);
    }
    put(&["m.part01.rar", "m.part03.rar"]);
    assert!(of("m.part03.rar").unwrap().1, "one between is missing");
    assert_eq!(
        look(&dir.join("m.part03.rar"), &GO).unwrap_err().kind,
        Kind::PartMissing
    );
    put(&["m.part2.rar"]);
    assert!(of("m.part2.rar").unwrap().1, "the first is missing");
    put(&["m.rar", "m.r00", "m.r01"]);
    for name in ["m.rar", "m.r01"] {
        assert_eq!(of(name), Some(("m.rar".into(), false)));
    }
    put(&["m.7z.001", "m.7z.002"]);
    assert_eq!(of("m.7z.002"), Some(("m.7z.001".into(), false)));
    put(&["m.7z.002"]);
    assert_eq!(
        look(&dir.join("m.7z.002"), &GO).unwrap_err().kind,
        Kind::PartMissing
    );
    put(&["m.zip", "m.z01"]);
    assert_eq!(of("m.z01"), Some(("m.zip".into(), false)));
    put(&["whole.rar", "whole.zip", "whole.7z", "notes.001", "a.b.rar"]);
    for name in ["whole.rar", "whole.zip", "whole.7z", "notes.001", "a.b.rar"] {
        assert_eq!(of(name), None, "{name}");
    }
    fs::remove_dir_all(dir).unwrap();
}

/// **What a packed file says is not believed.** Names that climb, that are
/// devices, links or options are never a path of ours; a length that lies, a
/// length beyond all bounds and a list without an end are refused.
#[test]
fn a_hostile_packed_file_writes_nothing_of_its_own() {
    let dir = scratch("packed-hostile");
    let (up, good) = (dir.join("up"), archive("first"));
    let media = up.join("Media");
    let link = Thing {
        mode: 0o120_777,
        ..thing("SMK/LINK.SMK", b"../../../secret")
    };
    let nasty: Vec<Thing> = [
        "../MW2.PRJ",
        "..\\..\\MW2.PRJ",
        "/MW2.PRJ",
        "C:/MW2.PRJ",
        "a/../../MW2.PRJ",
        "SMK/../../OUT.SMK",
        "SMK/CON.SMK",
        "SMK/C:X.SMK",
        "-xOf.iso",
        "--checkpoint-action=exec=calc.iso",
        "SMK/A\nB.SMK",
    ]
    .map(|name| thing(name, b"TEST:titanium out"))
    .into();
    let mut things = nasty.clone();
    things.extend([
        link,
        thing("MW2.PRJ", &good),
        thing("SMK/GOOD.SMK", b"video"),
    ]);
    let mut every = vec![("a.zip", zip_of(&things))];
    if reads_all() {
        let files: Vec<_> = things
            .iter()
            .filter(|t| t.mode == 0)
            .map(|t| (t.name, t.data))
            .collect();
        every.push(("b.rar", rar_files(&files)));
    }
    fs::create_dir_all(&up).unwrap();
    for (name, bytes) in every {
        let file = dir.join(name);
        fs::write(&file, bytes).unwrap();
        let made = take(&file, &media).unwrap_or_else(|e| panic!("{name}: {e:?}"));
        assert_eq!(names(&made), ["MW2.PRJ", "SMK"], "{name}");
        // 7-Zip tells a line's end in a name as "_", which makes it a plain
        // one: a file of the launcher's own, in its own folder.
        let mut kept = names(&made.join("SMK"));
        kept.retain(|n| n != "A_B.SMK");
        assert_eq!(kept, ["GOOD.SMK"], "{name}");
        assert_eq!(fs::read(made.join("MW2.PRJ")).unwrap(), good);
        assert_eq!(names(&up), ["Media"], "{name}");
        assert_eq!(names(&media).len(), 1, "{name}");
        fs::remove_dir_all(&media).unwrap();
        fs::remove_file(&file).unwrap();
    }
    assert!(names(&dir) == ["up"], "{:?}", names(&dir));

    // More than it says: 40 MB of nothing in a few KB, called 10 bytes.
    let zeros = vec![0u8; 40_000_000];
    let lies = Thing {
        says: 10,
        ..thing("MW2.PRJ", &zeros)
    };
    let endless = Thing {
        says: 1 << 50,
        ..thing("mercs.iso", b"x")
    };
    let crowd: Vec<String> = (0..=MOST_ENTRIES).map(|n| format!("{n}.smk")).collect();
    let crowd: Vec<Thing> = crowd.iter().map(|n| thing(n, b"")).collect();
    for (things, kind) in [
        (vec![lies], Kind::PackedDamaged),
        (vec![endless], Kind::TooMuch),
        (crowd, Kind::TooMuch),
    ] {
        let file = dir.join("bomb.zip");
        fs::write(&file, zip_of(&things)).unwrap();
        assert_eq!(take(&file, &media).unwrap_err().kind, kind);
        assert!(names(&media).is_empty());
    }
    fs::remove_dir_all(dir).unwrap();
}

/// **STOP leaves nothing**, and neither does a launcher that was ended: the
/// next one clears what it left, and nothing that is in use.
#[test]
fn a_break_leaves_nothing_behind() {
    let dir = scratch("break");
    let media = dir.join("Media");
    let mut kinds = every_kind(&[("disc.iso", &kept(&disc(&archive("first")), Kept::Plain))]);
    kinds.truncate(2);
    for (name, bytes) in kinds {
        let file = dir.join(name);
        fs::write(&file, bytes).unwrap();
        let find = look(&file, &GO).unwrap();
        let stop = Arc::new(AtomicBool::new(false));
        let trouble = bring(&find, &media, &stop, &|_| {
            stop.store(true, Ordering::Relaxed)
        });
        assert_eq!(trouble.unwrap_err().kind, Kind::NotCopied, "{name}");
        assert!(names(&media).is_empty(), "{name}: {:?}", names(&media));
    }
    let left = media.join("opening-1-2-3");
    fs::create_dir_all(&left).unwrap();
    fs::write(left.join("lock"), b"").unwrap();
    fs::write(left.join("0"), b"half an image").unwrap();
    let other = media.join("a copy");
    fs::create_dir(&other).unwrap();
    let work = Work::new(&media).unwrap();
    assert!(!left.exists() && other.exists());
    sweep(&media);
    assert!(work.folder.exists(), "one in use is let be");
    drop(work);
    assert_eq!(names(&media), ["a copy"]);
    fs::remove_dir_all(dir).unwrap();
}

/// **The search asks for the list and offers what its names speak of.**
#[test]
fn a_search_offers_a_packed_copy_unopened() {
    let dir = scratch("packed-search");
    let shelf = dir.join("Downloads");
    fs::create_dir_all(&shelf).unwrap();
    // As long as the search asks for: what stands before a ZIP is not of it.
    let put = |name: &str, bytes: Vec<u8>| {
        let mut long = bytes[..4].to_vec();
        long.resize(crate::find::SMALLEST as usize, 0);
        long.extend(bytes);
        fs::write(shelf.join(name), long).unwrap();
    };
    let iso = kept(&disc(&archive("first")), Kept::Plain);
    put("mercs.zip", zip_files(&[("TITAN_MERCS.iso", &iso)]));
    put(
        "backup.zip",
        zip_files(&[
            ("Mercs/MW2.PRJ", b"TEST:first"),
            ("Mercs/MERCSWIN.EXE", b""),
        ]),
    );
    put("linux.zip", zip_files(&[("linux.iso", &iso)]));
    put("photos.zip", zip_files(&[("a.jpg", b"x")]));
    put(
        "mech mercs.zip",
        zip_of(&[Thing {
            flags: 1,
            ..thing("MW2.PRJ", b"x")
        }]),
    );
    let places = crate::find::Places {
        shelves: vec![shelf.clone()],
        ..Default::default()
    };
    let found = crate::find::search(&places, &GO, &|_| ());
    let mut finds: Vec<_> = found
        .finds
        .iter()
        .map(|f: &Find| {
            (
                f.path().file_name().unwrap().to_str().unwrap(),
                f.what().to_owned(),
            )
        })
        .collect();
    finds.sort();
    assert_eq!(
        finds,
        [
            ("backup.zip", "In this file: the game’s folder.".to_owned()),
            (
                "mercs.zip",
                "In this file: a disc image, TITAN_MERCS.iso.".to_owned()
            ),
        ]
    );
    assert!(
        found
            .finds
            .iter()
            .all(|f| f.edition == disc::Edition::Unopened)
    );
    let near: Vec<_> = found.near.iter().map(|(_, t)| t.kind).collect();
    assert_eq!(near, [Kind::Locked]);
    assert_eq!(names(&dir), ["Downloads"], "nothing was unpacked");
    fs::remove_dir_all(dir).unwrap();
}

/// The three programs' own lists, as they were printed.
#[test]
fn each_programs_list_is_read() {
    for (line, name, len, dir) in [
        (
            "-rw-rw-r--  0 0      0   271343184 Dec 24  1996 Mercs (Track 01).bin",
            "Mercs (Track 01).bin",
            271_343_184,
            false,
        ),
        (
            "drwxr-xr-x  0 0      0           0 Dec 24 23:58 Mercs [x]/sub/",
            "sub",
            0,
            true,
        ),
        (
            "-rw-r--r--  0 0      0           2 24 Dez. 23:58 -option.txt",
            "-option.txt",
            2,
            false,
        ),
        (
            "-rw-r--r--  0 0      0           7 12月 24  2021  two  spaces.iso",
            " two  spaces.iso",
            7,
            false,
        ),
    ] {
        let entry = tar_line(line).unwrap_or_else(|| panic!("{line}"));
        assert_eq!(
            (entry.name.as_str(), entry.len, entry.dir),
            (name, len, dir)
        );
        assert!(!entry.path.is_empty());
    }
    let link =
        tar_line("lrwxrwxrwx  0 0      0           9 Dec 24  1996 a.iso -> /etc/pass").unwrap();
    assert!(link.path.is_empty() && link.len == 0);
    assert_eq!(tar_line("-rw-r--r--  0 0      0"), None);

    let text = "Path = Mercs [x]\nSize = 0\nAttributes = D\nCRC = \nEncrypted = -\n\nPath = Mercs [x]\\MW2.PRJ\nSize = 6\nPacked Size = \nAttributes = A\nCRC = 363A3020\nEncrypted = +\n\n";
    let rows: Vec<_> = records(text, " = ").iter().filter_map(seven_line).collect();
    assert!(rows[0].dir && !rows[1].dir && rows[1].locked && rows.len() == 2);
    assert_eq!(rows[1].path, ["MERCS [X]", "MW2.PRJ"]);
    assert_eq!((rows[1].len, rows[1].crc), (6, Some(0x363A_3020)));

    let text = "\nUNRAR 6.11 beta 1 freeware      Copyright (c) 1993-2022 Alexander Roshal\n\nArchive: /a/Disc.rar\nDetails: RAR 4\n\n        Name: Read.txt\n        Type: File\n        Size: 57\n Packed size: 57\n       CRC32: 313823B2\n\n";
    let rows: Vec<_> = records(text, ": ").iter().filter_map(unrar_line).collect();
    assert_eq!(rows.len(), 1);
    assert_eq!(
        (rows[0].name.as_str(), rows[0].len, rows[0].crc),
        ("Read.txt", 57, Some(0x3138_23B2))
    );

    for (said, kind) in [
        (
            "tar.exe: The archive header is encrypted, but currently not supported",
            Kind::Locked,
        ),
        (
            "a.iso: The file content is encrypted, but currently not supported: Unknown error",
            Kind::Locked,
        ),
        (
            "ERROR: a.7z : Can not open encrypted archive. Wrong password?",
            Kind::Locked,
        ),
        ("tar.exe: Seek error", Kind::PackedDamaged),
        ("bsdtar: LZMA codec is unsupported", Kind::Packed),
        ("bsdtar: Unrecognized archive format", Kind::Packed),
        ("Cannot find volume mercs.part2.rar", Kind::PartMissing),
    ] {
        assert_eq!(fault(said), kind, "{said}");
    }
}

/// **Real packed files**, where a list of them is named: each comes to a copy
/// that plays, or to the words it is told with. `MERCS_UNPACKERS` names the
/// programs to use in place of this computer's own, each as `tar=/its/path`.
#[test]
#[ignore = "needs MERCS_PACKED, a list of real packed files"]
fn real_packed_files_are_opened() {
    let list = std::env::var_os("MERCS_PACKED").unwrap();
    let own = std::env::var_os("MERCS_UNPACKERS").map(|list| {
        std::env::split_paths(&list)
            .map(|p| {
                let text = p.to_str().unwrap().to_owned();
                let (speaks, program) = text.split_once('=').unwrap();
                Tool {
                    program: program.into(),
                    speaks: match speaks {
                        "tar" => Speaks::Tar,
                        "7z" => Speaks::SevenZip,
                        _ => Speaks::Unrar,
                    },
                }
            })
            .collect::<Vec<_>>()
    });
    let mut each: Vec<Vec<Tool>> = own.iter().flatten().map(|t| vec![t.clone()]).collect();
    // And as they would be asked one after the other.
    each.extend(own);
    if each.is_empty() {
        each.push(tools());
    }
    let root = scratch("packed-real");
    for path in std::env::split_paths(&list) {
        for tools in &each {
            let started = Instant::now();
            let packed = Packed::open_with(&path, tools, &GO);
            let listed = started.elapsed();
            let holds = packed.as_ref().ok().map(|p| p.holds(&|_| true));
            let last = std::cell::RefCell::new(String::new());
            let done = packed.and_then(|p| {
                println!(
                    "  by {:?}",
                    if let Way::Tool(t) = &p.way {
                        Some(&t.program)
                    } else {
                        None
                    }
                );
                p.bring(&root, &GO, &|words| *last.borrow_mut() = words)
            });
            println!(
                "{} {holds:?}\n  list {listed:?}, all {:?}; {}",
                path.display(),
                started.elapsed(),
                last.borrow()
            );
            match done {
                Ok(made) => {
                    let archive = fs::read(made.join("MW2.PRJ")).unwrap();
                    println!(
                        "  -> {:?}, {:?}, {} videos",
                        disc::Edition::of(&archive),
                        names(&made),
                        names(&made.join("SMK")).len()
                    );
                }
                Err(trouble) => println!("  -> {}", trouble.line()),
            }
            assert!(names(&root).iter().all(|n| !n.starts_with(WORK)));
        }
    }
    fs::remove_dir_all(root).unwrap();
}
