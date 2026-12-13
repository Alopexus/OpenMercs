//! **The HUD's parity matrix, drawn and fingerprinted**, for a change that must
//! not move a pixel of the HUD. `docs/PLAN_GPU_HUD.md` §5, stage 1.
//!
//! **Ignored by default**; it needs an original archive.
//!
//! ```text
//! MERCS_PRJ=".../MW2.PRJ" MERCS_HUD_BASELINE="<scratch directory>" \
//!   cargo test --release -p mercs-app --test integration hud_parity:: -- --ignored --nocapture
//! ```
//!
//! Every case of [`mercs_render::hud_cases`] is drawn into a transparent layer
//! at each size, scale and palette below, and each layer's colour is hashed.
//! When the directory holds no `manifest.txt` the run **writes** one: the
//! baseline, taken before the change. When it holds one the run **compares**
//! against it and fails on any layer that differs, writing that layer as a PNG
//! under `mismatch/` so the difference can be seen. The directory is the
//! caller's and belongs outside the repository; rendered output is not tracked.
//!
//! **Without `MERCS_HUD_BASELINE` the run compares against the committed
//! `hud_parity_baseline/manifest.txt`** (the layers' hashes alone, no art), so
//! the archive suite, which sets no baseline, still holds the HUD to its
//! fingerprints; a mismatch's PNGs go under `MERCS_RENDER_OUT` (or the temp
//! folder). A change that moves the HUD on purpose writes a new manifest: run
//! with `MERCS_HUD_BASELINE` set to a fresh directory, copy its `manifest.txt`
//! over the committed one, and say why in the commit.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::Path;

use crate::common::archive_if_set;
use mercs_assets::hud_art::{HudArt, hud_colours};
use mercs_formats::palette::Palette;
use mercs_formats::prj_directory;
use mercs_render::hud_cases::{self, Entry};
use mercs_render::hud_original::{self, HudArtRef};
use mercs_render::raster::Framebuffer;

/// FNV-1a, 64 bits: stable across builds and platforms, which a baseline
/// written by one binary and read by another needs.
fn fingerprint(bytes: &[u8]) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325_u64;
    for &byte in bytes {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    hash
}

fn palettes(bytes: &[u8]) -> Vec<(String, [[u8; 3]; 256])> {
    let group = prj_directory::parse_group(bytes, "PAL").expect("PAL group should parse");
    let table = |index: usize| {
        let entry = &group.resources[index];
        let content = prj_directory::resource_content(bytes, entry).expect("palette content");
        hud_colours(&Palette::from_6bit_bytes(
            content.try_into().expect("768 bytes"),
        ))
    };
    let first = table(0);
    let last = table(group.resources.len() - 1);
    // A flash's display palette stands in as every entry most of the way to
    // white: what matters is that it is a different table, drawn the same way.
    let flash = first.map(|[r, g, b]| {
        let toward = |c: u8| c + ((255 - u16::from(c)) * 3 / 5) as u8;
        [toward(r), toward(g), toward(b)]
    });
    vec![
        ("pal-first".into(), first),
        ("pal-last".into(), last),
        ("flash".into(), flash),
    ]
}

#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ (MERCS_HUD_BASELINE writes or reads another baseline)"]
fn the_hud_matrix_matches_its_baseline() {
    let Some(bytes) = archive_if_set() else {
        eprintln!("MERCS_PRJ is not set; skipping");
        return;
    };
    // The caller's baseline directory, written when it holds no manifest; else
    // the committed manifest, only ever compared against.
    let given = std::env::var("MERCS_HUD_BASELINE").ok();
    let committed =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/integration/hud_parity_baseline");
    let directory = given.as_deref().map_or(committed.as_path(), Path::new);
    let mismatches = match (&given, std::env::var_os("MERCS_RENDER_OUT")) {
        (None, Some(out)) => Path::new(&out).join("hud-mismatch"),
        (None, None) => std::env::temp_dir().join("hud-mismatch"),
        (Some(_), _) => directory.join("mismatch"),
    };
    if given.is_some() {
        std::fs::create_dir_all(directory).expect("baseline directory");
    }
    let palettes = palettes(&bytes);

    let runs = hud_cases::RUNS;
    let mut layers = BTreeMap::new();
    let mut images = Vec::new();
    // Where each key came from, so a differing layer can be drawn again.
    let mut sources: BTreeMap<String, (usize, usize, usize)> = BTreeMap::new();
    for (run, (width, height, scale, every_palette)) in runs.into_iter().enumerate() {
        let art = HudArt::load(&bytes, width, height).expect("HUD art");
        let cases = hud_cases::cases(width, height);
        let chosen = if every_palette {
            &palettes[..]
        } else {
            &palettes[..1]
        };
        let mut layer = Framebuffer::new(width, height);
        for (palette_index, (palette_name, colours)) in chosen.iter().enumerate() {
            let art_ref = HudArtRef {
                art: &art,
                colours,
                scale,
            };
            for (case_index, case) in cases.iter().enumerate() {
                layer.clear_transparent();
                match case.entry {
                    Entry::Hud => hud_original::draw(&mut layer, &case.state, &art_ref),
                    Entry::MapOverlay => {
                        hud_original::draw_map_overlay(&mut layer, &case.state, &art_ref);
                    }
                }
                let scale_name = scale.map_or("rule".to_owned(), |s| format!("x{s}"));
                let key = format!("{width}x{height}/{scale_name}/{palette_name}/{}", case.name);
                let colour = layer.colour.as_flattened();
                layers.insert(key.clone(), fingerprint(colour));
                sources.insert(key.clone(), (run, palette_index, case_index));
                if width == 960 && scale.is_none() && palette_name == "pal-first" {
                    images.push((key, width, height, layer.colour.clone()));
                }
            }
        }
    }

    let manifest = directory.join("manifest.txt");
    let file_name = |key: &str| key.replace('/', "__") + ".png";
    assert!(
        given.is_some() || manifest.exists(),
        "the committed baseline {} is missing",
        manifest.display()
    );
    if !manifest.exists() {
        let mut text = String::new();
        for (key, hash) in &layers {
            writeln!(text, "{key} {hash:016x}").unwrap();
        }
        std::fs::write(&manifest, text).expect("manifest writable");
        for (key, width, height, colour) in &images {
            let png = mercs_render::png::encode_rgba(*width, *height, colour);
            std::fs::write(directory.join(file_name(key)), png).expect("PNG writable");
        }
        println!(
            "hud parity: wrote the baseline, {} layers, to {}",
            layers.len(),
            manifest.display()
        );
        return;
    }

    let recorded: BTreeMap<String, u64> = std::fs::read_to_string(&manifest)
        .expect("manifest readable")
        .lines()
        .filter_map(|line| {
            let (key, hash) = line.rsplit_once(' ')?;
            Some((key.to_owned(), u64::from_str_radix(hash, 16).ok()?))
        })
        .collect();
    let missing: Vec<_> = recorded
        .keys()
        .filter(|k| !layers.contains_key(*k))
        .collect();
    let added: Vec<_> = layers
        .keys()
        .filter(|k| !recorded.contains_key(*k))
        .collect();
    let differing: Vec<_> = layers
        .iter()
        .filter(|(key, hash)| recorded.get(*key).is_some_and(|r| r != *hash))
        .map(|(key, _)| key.clone())
        .collect();
    if !differing.is_empty() {
        // Draw the first few differing layers again and write them, at
        // whatever size they are, to set against the baseline's code.
        let out = mismatches.clone();
        std::fs::create_dir_all(&out).expect("mismatch directory");
        for key in differing.iter().take(24) {
            let (run, palette_index, case_index) = sources[key];
            let (width, height, scale, _) = runs[run];
            let art = HudArt::load(&bytes, width, height).expect("HUD art");
            let case = &hud_cases::cases(width, height)[case_index];
            let art_ref = HudArtRef {
                art: &art,
                colours: &palettes[palette_index].1,
                scale,
            };
            let mut layer = Framebuffer::new(width, height);
            layer.clear_transparent();
            match case.entry {
                Entry::Hud => hud_original::draw(&mut layer, &case.state, &art_ref),
                Entry::MapOverlay => {
                    hud_original::draw_map_overlay(&mut layer, &case.state, &art_ref);
                }
            }
            let png = mercs_render::png::encode_rgba(width, height, &layer.colour);
            std::fs::write(out.join(file_name(key)), png).expect("PNG writable");
        }
    }
    println!(
        "hud parity: {} layers compared, {} differ, {} missing, {} new",
        recorded.len(),
        differing.len(),
        missing.len(),
        added.len()
    );
    assert!(
        differing.is_empty() && missing.is_empty() && added.is_empty(),
        "differing: {differing:#?}\nmissing: {missing:#?}\nnew: {added:#?}"
    );
}
