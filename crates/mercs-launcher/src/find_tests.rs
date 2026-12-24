use super::*;
use crate::disc::tests::{EVERY, Kept, archive, disc, kept, scratch, volume};

static GO: std::sync::LazyLock<std::sync::Arc<AtomicBool>> =
    std::sync::LazyLock::new(Default::default);

fn kind(path: &Path) -> Kind {
    match look(path, &GO) {
        Ok(find) => panic!("{} was taken as {find:?}", path.display()),
        Err(trouble) => trouble.kind,
    }
}

/// The files of a made disc, as a drive or a folder has them.
fn unpack(root: &Path, files: &[(&str, &[u8])]) {
    for (path, bytes) in files {
        let file = root.join(path);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, bytes).unwrap();
    }
}

const CD: [(&str, &[u8]); 6] = [
    ("Setup.exe", b"MZ"),
    ("Install/8bit/MW2.PRJ", b"TEST:low"),
    ("Install/16bit/MW2.PRJ", b"TEST:first"),
    ("Install/16bit/skygnd.par", b"sixteen"),
    ("KEATING/TRA1001S.SFL", b"speech"),
    ("Smk/Intro.smk", b"video"),
];
const INSTALLED: [(&str, &[u8]); 4] = [
    ("MW2.PRJ", b"TEST:first"),
    ("mercswin.exe", b"MZ"),
    ("SKYGND.PAR", b"x"),
    ("SMK/INTRO.SMK", b"video"),
];

/// **The name means nothing**: every kind of image under every ending, and
/// under none.
#[test]
fn an_image_is_known_by_what_is_in_it() {
    let dir = scratch("names");
    let volume = disc(&archive("first"));
    for way in EVERY {
        let bytes = kept(&volume, way);
        for name in ["a.iso", "b.mdf", "c.bin", "d.img", "e.nrg", "f.zip", "game"] {
            let file = dir.join(name);
            fs::write(&file, &bytes).unwrap();
            let find = look(&file, &GO).unwrap();
            assert_eq!(find.place, Place::Image(file), "{way:?}");
            assert_eq!(find.edition, Edition::FirstWindows);
        }
    }
    let media = dir.join("Media");
    let find = look(&dir.join("game"), &GO).unwrap();
    let made = bring(&find, &media, &GO, &|_| ()).unwrap();
    assert_eq!(fs::read(made.join("SMK/INTRO.SMK")).unwrap(), b"video");
    fs::remove_dir_all(dir).unwrap();
}

/// **The small file beside a large one means the large one**; a CUE that
/// names a file elsewhere is not followed there.
#[test]
fn a_description_leads_to_its_image_and_nowhere_else() {
    let dir = scratch("cue");
    let inner = dir.join("discs");
    fs::create_dir(&inner).unwrap();
    let bytes = kept(&disc(&archive("first")), Kept::Whole);
    fs::write(dir.join("outside.bin"), &bytes).unwrap();
    fs::write(inner.join("Mercs (Track 1).bin"), &bytes).unwrap();
    fs::write(inner.join("other.IMG"), &bytes).unwrap();
    for (name, text, image) in [
        (
            "a.cue",
            "FILE \"Mercs (Track 1).bin\" BINARY\r\n  TRACK 01 MODE1/2352\r\n",
            Some("Mercs (Track 1).bin"),
        ),
        ("b.cue", "FILE other.img BINARY\n", Some("other.IMG")),
        ("other.ccd", "[CloneCD]", Some("other.IMG")),
        ("c.cue", "FILE \"..\\outside.bin\" BINARY", None),
        ("d.cue", "FILE \"../outside.bin\" BINARY", None),
        ("alone.mds", "MEDIA DESCRIPTOR", None),
    ] {
        fs::write(inner.join(name), text).unwrap();
        let looked = look(&inner.join(name), &GO);
        match image {
            Some(image) => assert_eq!(
                looked
                    .unwrap()
                    .path()
                    .file_name()
                    .unwrap()
                    .to_ascii_lowercase(),
                std::ffi::OsString::from(image.to_ascii_lowercase())
            ),
            None => assert_eq!(looked.unwrap_err().kind, Kind::LargeFileMissing, "{name}"),
        }
    }
    fs::remove_dir_all(dir).unwrap();
}

/// **A disc kept as a CUE and its BINs**, one for the whole disc or one for
/// each track, by whichever file is chosen; also after one was renamed.
#[test]
fn a_cue_with_one_bin_or_one_for_each_track() {
    let dir = scratch("tracks");
    let data = kept(&disc(&archive("first")), Kept::Whole);
    let music = vec![9u8; 2352 * 80];
    let put = |folder: &str, files: &[(&str, &[u8])]| {
        let folder = dir.join(folder);
        unpack(&folder, files);
        folder
    };
    let is = |given: PathBuf, image: &str| {
        let find = look(&given, &GO).unwrap_or_else(|e| panic!("{}: {e:?}", given.display()));
        let name = find.path().file_name().unwrap().to_ascii_lowercase();
        assert_eq!(name, std::ffi::OsString::from(image.to_ascii_lowercase()));
        bring(&find, &dir.join("Media"), &GO, &|_| ()).unwrap();
    };
    // One BIN, the music after the game in it.
    let mut whole = data.clone();
    whole.extend(&music);
    let one = put(
        "one",
        &[
            ("TITAN.BIN", &whole),
            (
                "titan.CUE",
                b"file \"Titan.bin\" binary\r\n  TRACK 01 MODE1/2352\r\n  TRACK 02 AUDIO\r\n",
            ),
        ],
    );
    is(one.join("titan.CUE"), "titan.bin");
    is(one.join("TITAN.BIN"), "titan.bin");
    is(one, "titan.bin");
    // One for each track: the data's need not be the first in the list.
    let cue = b"\xEF\xBB\xBFFILE \"Mercs (Track 2).bin\" BINARY\n  TRACK 02 AUDIO\nFILE \"mercs (track 1).BIN\" BINARY\n  TRACK 01 MODE1/2352\n";
    let many = put(
        "many",
        &[
            ("Mercs (Track 1).bin", &data),
            ("Mercs (Track 2).bin", &music),
            ("Mercs.cue", cue),
        ],
    );
    for given in ["Mercs.cue", "Mercs (Track 1).bin", "Mercs (Track 2).bin"] {
        is(many.join(given), "mercs (track 1).bin");
    }
    is(many.clone(), "mercs (track 1).bin");
    // Without the list a track of music is only that.
    fs::remove_file(many.join("Mercs.cue")).unwrap();
    assert_eq!(kind(&many.join("Mercs (Track 2).bin")), Kind::OnlyMusic);
    // Renamed since, one of the two: the only disc image there is meant.
    let renamed = put(
        "renamed",
        &[
            ("My game.bin", &whole),
            ("extra.bin", &music),
            ("image.cue", b"FILE \"IMAGE.BIN\" BINARY\n"),
        ],
    );
    is(renamed.join("image.cue"), "my game.bin");
    fs::write(
        renamed.join("another.iso"),
        kept(&disc(&archive("first")), Kept::Plain),
    )
    .unwrap();
    assert_eq!(
        kind(&renamed.join("image.cue")),
        Kind::LargeFileMissing,
        "which of two?"
    );
    fs::remove_dir_all(dir).unwrap();
}

/// **An install is found from above, from inside and from its own files**,
/// and stays where it is.
#[test]
fn an_installed_copy_is_found_from_near_it() {
    let dir = scratch("installed");
    let game = dir.join("Activision").join("Mercenaries Titanium");
    unpack(&game, &INSTALLED);
    for given in [
        game.clone(),
        dir.join("Activision"),
        dir.clone(),
        game.join("MW2.PRJ"),
        game.join("mercswin.exe"),
    ] {
        let find = look(&given, &GO).unwrap_or_else(|e| panic!("{}: {e:?}", given.display()));
        assert_eq!(
            find.place,
            Place::Folder(game.clone()),
            "{}",
            given.display()
        );
        assert_eq!(
            bring(&find, &dir.join("Media"), &GO, &|_| ()).unwrap(),
            game
        );
    }
    assert!(!dir.join("Media").exists(), "nothing was copied");
    fs::remove_dir_all(dir).unwrap();
}

/// **A CD is copied from, wherever on it the player points**: its archive
/// stands apart from its videos.
#[test]
fn a_cd_in_a_drive_is_taken_whole() {
    let dir = scratch("cd");
    let root = dir.join("disc");
    unpack(&root, &CD);
    let install = root.join("Install");
    for given in [
        root.clone(),
        install.clone(),
        install.join("16bit"),
        install.join("8bit"),
        install.join("16bit/MW2.PRJ"),
        root.join("Setup.exe"),
        dir.clone(),
    ] {
        let find = look(&given, &GO).unwrap_or_else(|e| panic!("{}: {e:?}", given.display()));
        assert!(matches!(find.place, Place::Disc(_)), "{}", given.display());
        let made = bring(&find, &dir.join("Media"), &GO, &|_| ()).unwrap();
        assert_eq!(fs::read(made.join("SMK/INTRO.SMK")).unwrap(), b"video");
        assert_eq!(fs::read(made.join("SKYGND.PAR")).unwrap(), b"sixteen");
        // The copy made is in this folder too: the next look starts clean.
        fs::remove_dir_all(dir.join("Media")).unwrap();
    }
    fs::remove_dir_all(dir).unwrap();
}

/// **Every other thing has its own words.**
#[test]
fn what_cannot_be_used_says_why() {
    let dir = scratch("faults");
    let write = |name: &str, bytes: &[u8]| {
        let file = dir.join(name);
        fs::write(&file, bytes).unwrap();
        file
    };
    let image = |name: &str, label: &str, files: &[(&str, &[u8])]| {
        write(name, &kept(&volume(label, files), Kept::Whole))
    };
    let mut nero = vec![3; 100_000];
    nero[99_988..99_992].copy_from_slice(b"NER5");
    let mut scratched = kept(&disc(&archive("almost")), Kept::Whole);
    let at = scratched.windows(5).position(|w| w == b"TEST:").unwrap();
    scratched[at + 40] ^= 1;
    let whole = kept(&disc(&archive("first")), Kept::Plain);
    let cases = [
        (
            image("dos.img", "MERCENARIES", &[("MERCS/MW2.PRJ", b"TEST:dos")]),
            Kind::DosVersion,
        ),
        (
            image("low.iso", "", &[("8BIT/MW2.PRJ", b"TEST:low")]),
            Kind::HalfOfTitanium,
        ),
        (
            image("changed.iso", "TITAN_MERCS", &[("MW2.PRJ", b"TEST:almost")]),
            Kind::Changed,
        ),
        (write("scratched.bin", &scratched), Kind::Damaged),
        (
            image(
                "mw2.iso",
                "MECH2",
                &[("MW2.PRJ", b"TEST:?"), ("MW2.EXE", b"")],
            ),
            Kind::MechWarrior2,
        ),
        (
            image("gbl.iso", "", &[("GBL.EXE", b"MZ"), ("MW2.PRJ", b"TEST:?")]),
            Kind::GhostBear,
        ),
        (
            image("linux.iso", "UBUNTU", &[("BOOT/GRUB.CFG", b"x")]),
            Kind::NotInHere,
        ),
        (write("cut.iso", &whole[..whole.len() / 2]), Kind::CutShort),
        (write("empty.iso", b""), Kind::CutShort),
        (write("track02.bin", &vec![9; 2352 * 100]), Kind::OnlyMusic),
        (write("song.mp3", b"ID3 a song"), Kind::OnlyMusic),
        (
            write("mercs.zip", b"PK\x03\x04 packed"),
            Kind::PackedDamaged,
        ),
        (write("mercs.gz", b"\x1F\x8B packed"), Kind::Packed),
        (write("mercs.nrg", &nero), Kind::OtherImage),
        (write("letter.txt", b"Dear all"), Kind::NotADisc),
        (dir.join("nothing"), Kind::Gone),
    ];
    for (path, expected) in &cases {
        assert_eq!(kind(path), *expected, "{}", path.display());
    }
    let half = dir.join("half");
    unpack(&half, &[("mercswin.exe", b"MZ"), ("MW2SHELL.DLL", b"x")]);
    assert_eq!(kind(&half), Kind::Unfinished);
    unpack(&half, &[("MW2.PRJ", b"TEST:cut")]);
    assert_eq!(kind(&half), Kind::Unfinished);
    let bare = dir.join("bare");
    unpack(&bare, &[("notes/readme.txt", b"x")]);
    assert_eq!(kind(&bare), Kind::NotInHere);
    // A folder is as good as the image in it, and as telling.
    fs::write(bare.join("notes/Mercs.mdf"), &whole).unwrap();
    assert!(matches!(look(&bare, &GO).unwrap().place, Place::Image(_)));
    fs::write(bare.join("notes/Mercs.mdf"), &whole[..whole.len() / 2]).unwrap();
    assert_eq!(kind(&bare), Kind::CutShort);
    fs::remove_dir_all(dir).unwrap();
}

/// A file as long as the search asks for, most of it never written.
fn long(path: &Path, bytes: &[u8]) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, bytes).unwrap();
    let file = fs::File::options().write(true).open(path).unwrap();
    file.set_len(SMALLEST.max(bytes.len() as u64)).unwrap();
}

/// **The search finds the copies and puts the best first**, tells of the ones
/// that nearly are, says nothing of anybody else's discs, and goes two
/// folders deep.
#[test]
fn a_search_finds_what_is_there_and_ends_when_told() {
    let dir = scratch("search");
    let shelf = dir.join("Downloads");
    let good = kept(&disc(&archive("first")), Kept::Plain);
    long(&shelf.join("one/two/old disc.bin"), &good);
    long(&shelf.join("one/two/three/too deep.iso"), &good);
    long(
        &shelf.join("Mercs DOS.img"),
        &volume("MERCENARIES", &[("MERCS/MW2.PRJ", b"TEST:dos")]),
    );
    long(
        &shelf.join("linux.iso"),
        &volume("LINUX", &[("A.TXT", b"a")]),
    );
    long(&shelf.join("holiday.zip"), b"PK\x03\x04");
    long(&shelf.join("mechwarrior mercenaries.zip"), b"PK\x03\x04");
    fs::write(shelf.join("small.iso"), &good).unwrap();
    let drive = dir.join("drive");
    unpack(&drive, &CD);
    let half = dir.join("Mercenaries Titanium");
    unpack(&half, &[("readme.txt", b"x")]);
    unpack(&shelf.join("copied"), &INSTALLED);
    let places = Places {
        installs: vec![half.clone(), dir.join("not there")],
        discs: vec![drive.clone()],
        shelves: vec![shelf.clone()],
    };
    let told = std::cell::RefCell::new(Vec::new());
    let found = search(&places, &GO, &|p| told.borrow_mut().push(p.to_owned()));
    assert_eq!(
        found
            .finds
            .iter()
            .map(|f| f.place.clone())
            .collect::<Vec<_>>(),
        [
            Place::Folder(shelf.join("copied")),
            Place::Disc(drive),
            Place::Image(shelf.join("one").join("two").join("old disc.bin")),
        ]
    );
    let mut near: Vec<_> = found.near.iter().map(|(_, t)| t.kind).collect();
    near.sort_by_key(|k| format!("{k:?}"));
    assert_eq!(
        near,
        [Kind::DosVersion, Kind::PackedDamaged, Kind::Unfinished]
    );
    assert!(told.borrow().iter().all(|p| p.starts_with(&dir)));

    let stop = Arc::new(AtomicBool::new(false));
    let calls = std::cell::Cell::new(0);
    let some = search(&places, &stop, &|_| {
        calls.set(calls.get() + 1);
        if calls.get() == 2 {
            stop.store(true, Ordering::Relaxed);
        }
    });
    assert_eq!((some.finds.len(), calls.get()), (0, 2), "{some:?}");
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_linux_desktops_own_folder_names_are_read() {
    let home = Path::new("/home/a");
    let named = "# c\nXDG_DOWNLOAD_DIR=\"$HOME/Herunterladen\"\nXDG_DESKTOP_DIR=\"$HOME/\"\nXDG_DOCUMENTS_DIR=\"/data/papers\"\n";
    assert_eq!(
        shelves_of(home, named),
        [
            home.join("Herunterladen"),
            home.join("Desktop"),
            PathBuf::from("/data/papers"),
        ]
    );
}

#[test]
fn the_log_keeps_its_last_lines() {
    let dir = scratch("log");
    let file = dir.join("deeper/game-search.log");
    for n in 0..150 {
        note_in(&file, &format!("line {n}\nmore"));
    }
    let text = fs::read_to_string(&file).unwrap();
    assert_eq!(text.lines().count(), 200);
    assert!(text.ends_with("line 149\nmore\n"));
    fs::remove_dir_all(dir).unwrap();
}

/// **The DOS release's own disc**, where one is named: it says so, and is
/// neither damaged nor unknown.
#[test]
#[ignore = "needs MERCS_DOS_DISC pointing to the DOS release's disc image or its CUE"]
fn the_real_dos_disc_is_told_nicely() {
    let path = PathBuf::from(std::env::var_os("MERCS_DOS_DISC").unwrap());
    let started = std::time::Instant::now();
    let trouble = look(&path, &GO).unwrap_err();
    println!("{:?}\n{}", started.elapsed(), trouble.line());
    assert_eq!(trouble.kind, Kind::DosVersion);
}

/// **A real copy of any kind**, where one is named, is found as Titanium.
#[test]
#[ignore = "needs MERCS_TITANIUM_PLACES, a list of real folders, discs or images"]
fn real_titanium_copies_are_found() {
    let list = std::env::var_os("MERCS_TITANIUM_PLACES").unwrap();
    for path in std::env::split_paths(&list) {
        let started = std::time::Instant::now();
        let find = look(&path, &GO).unwrap_or_else(|e| panic!("{}", e.line()));
        println!("{} -> {find:?} in {:?}", path.display(), started.elapsed());
        assert_eq!(find.edition, Edition::Titanium);
    }
}
