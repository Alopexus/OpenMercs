//! The cockpit HUD's art and layout, over the whole archive.
//!
//! **Ignored by default**; it needs an original archive:
//!
//! ```text
//! MERCS_PRJ=".../MW2.PRJ" cargo test -p mercs-assets --test integration corpus_hud_art:: -- --ignored --nocapture
//! ```
//!
//! What it measures is `docs/behavior/hud.md`'s claims about the archive
//! side: every `SHP` shape decodes in all three resolution variants, the
//! three `BASE6X7` fonts decode with ink at `0x0E`, the `HUD` and `CPIT`
//! records hold the values the document quotes, and every palette's HUD
//! block is where the document says.

use mercs_assets::hud_art::{self, HudArt, SHAPES_DRAWN};
use mercs_formats::hud_layout::{self, OVERLAY_SECTIONS};
use mercs_formats::{font, prj_directory, sprite};

fn archive() -> Option<Vec<u8>> {
    let path = std::env::var("MERCS_PRJ").ok()?;
    match std::fs::read(&path) {
        Ok(bytes) => Some(bytes),
        Err(error) => panic!("MERCS_PRJ is set to {path:?} but could not be read: {error}"),
    }
}

#[test]
#[ignore = "requires MERCS_PRJ"]
fn every_shape_decodes_in_all_three_variants() {
    let Some(bytes) = archive() else {
        return;
    };
    let group = prj_directory::parse_group(&bytes, "SHP").expect("SHP group");
    assert_eq!(group.resources.len(), 248, "the shipped SHP group");
    let mut frames = 0;
    let mut widest = (0, 0u32);
    let mut indices_low = 0usize;
    let mut indices_high = 0usize;
    let mut indices_mid = 0usize;
    let mut refused = Vec::new();
    for entry in &group.resources {
        let content = prj_directory::resource_content(&bytes, entry).expect("content");
        let resource = match sprite::scan(content) {
            Ok(resource) => resource,
            Err(error) => {
                refused.push((entry.id, error.to_string()));
                continue;
            }
        };
        for frame in &resource.frames {
            let decoded = sprite::decode_frame(content, frame)
                .unwrap_or_else(|e| panic!("SHP {} frame {}: {e}", entry.id, frame.index));
            frames += 1;
            if decoded.width > widest.1 {
                widest = (entry.id, decoded.width);
            }
            for pixel in decoded.pixels.iter().flatten() {
                match pixel {
                    0..=15 => indices_low += 1,
                    240..=255 => indices_high += 1,
                    _ => indices_mid += 1,
                }
            }
        }
    }
    println!(
        "{frames} frames over 248 shapes; the widest is {} at {} pixels; {indices_low} pixels in 0-15, {indices_high} in 240-255, {indices_mid} elsewhere",
        widest.0, widest.1
    );
    println!("refused by the scanner: {refused:?}");
    // The three `WESC2` shapes — 180 KB each, the largest in the group —
    // carry rows past the declared height; nothing draws them. Every shape
    // the renderer uses scans and decodes.
    assert!(
        refused.iter().all(|(id, _)| (229..=231).contains(id)),
        "a shape the HUD draws failed to scan: {refused:?}"
    );
    assert!(frames >= 240);
    // The three variants sit at consecutive identifiers: the reticle's
    // plain, `6` and `K` shapes grow with the resolution.
    let sizes: Vec<u32> = [91_u16, 92, 93]
        .iter()
        .map(|id| {
            let entry = group
                .resources
                .iter()
                .find(|e| e.id == *id)
                .expect("reticle");
            let content = prj_directory::resource_content(&bytes, entry).expect("content");
            sprite::scan(content).expect("reticle").frames[0].width
        })
        .collect();
    assert!(
        sizes[0] < sizes[1] && sizes[1] <= sizes[2],
        "reticle widths {sizes:?}"
    );
}

/// `docs/formats/sprite.md`'s *The two packed words*: the frame header's
/// origin word is zero unless the bounds reach left of or above the origin,
/// carries `-left` in its high half and `-top` in its low half, and the
/// extent word is `right - left`, `bottom - top`. Counts measured on the
/// shipped archive's `SHP` group.
#[test]
#[ignore = "requires MERCS_PRJ"]
fn the_sprite_headers_hold_the_measured_relations() {
    let Some(bytes) = archive() else {
        return;
    };
    let group = prj_directory::parse_group(&bytes, "SHP").expect("SHP group");
    let mut sprites = 0;
    let mut frames = 0;
    let mut origin_set = 0;
    let mut origin_set_without_negative_bounds = 0;
    let mut x_is_minus_left = 0;
    let mut y_is_minus_top = 0;
    let mut extent_is_bounds = 0;
    let mut table_word_set = 0;
    for entry in &group.resources {
        let content = prj_directory::resource_content(&bytes, entry).expect("content");
        let Ok(resource) = sprite::scan(content) else {
            continue;
        };
        sprites += 1;
        for frame in &resource.frames {
            frames += 1;
            table_word_set += usize::from(frame.table_field_04 != 0);
            let decoded = sprite::decode_frame(content, frame).expect("decodes");
            if frame.origin_packed != 0 {
                origin_set += 1;
                if frame.left >= 0 && frame.top >= 0 {
                    origin_set_without_negative_bounds += 1;
                }
            }
            let (x, y) = decoded.hotspot;
            x_is_minus_left += usize::from(i32::from(x) == (-frame.left).max(0));
            y_is_minus_top += usize::from(i32::from(y) == (-frame.top).max(0));
            let extent = (
                i64::from(frame.extent_packed >> 16),
                i64::from(frame.extent_packed & 0xFFFF),
            );
            extent_is_bounds += usize::from(
                extent
                    == (
                        i64::from(frame.right) - i64::from(frame.left),
                        i64::from(frame.bottom) - i64::from(frame.top),
                    ),
            );
        }
    }
    assert_eq!((sprites, frames), (245, 377), "the SHP group's sprites");
    assert_eq!(table_word_set, 0, "the frame-table word");
    assert_eq!(origin_set, 180, "frames carrying an origin");
    assert_eq!(origin_set_without_negative_bounds, 0);
    // Everything with an origin word has bounds that need one; the halves
    // follow the bounds in all but a few wide frames.
    assert_eq!(x_is_minus_left, 377 - 9, "x half is max(0, -left)");
    assert_eq!(y_is_minus_top, 377 - 2, "y half is max(0, -top)");
    assert_eq!(
        extent_is_bounds, 317,
        "extent is right - left, bottom - top"
    );
}

#[test]
#[ignore = "requires MERCS_PRJ"]
fn the_hud_fonts_decode_with_ink_at_fourteen() {
    let Some(bytes) = archive() else {
        return;
    };
    let group = prj_directory::parse_group(&bytes, "FONT").expect("FONT group");
    assert_eq!(group.resources.len(), 6);
    for id in [1_u16, 2, 3] {
        let entry = group.resources.iter().find(|e| e.id == id).expect("font");
        let content = prj_directory::resource_content(&bytes, entry).expect("content");
        let resource = font::scan(content).unwrap_or_else(|e| panic!("FONT {id}: {e}"));
        let mut values = std::collections::BTreeSet::new();
        for glyph in &resource.glyphs {
            values.extend(
                font::glyph_pixels(content, glyph)
                    .expect("pixels")
                    .iter()
                    .copied(),
            );
        }
        println!(
            "FONT {id}: {} glyphs of height {}, pixel values {values:?}",
            resource.glyphs.len(),
            resource.height
        );
        assert!(values.contains(&0x0E) && values.contains(&0xFF));
        assert!(values.iter().all(|v| *v == 0x0E || *v == 0xFF));
    }
}

#[test]
#[ignore = "requires MERCS_PRJ"]
fn the_layout_records_hold_the_documented_values() {
    let Some(bytes) = archive() else {
        return;
    };
    let art = HudArt::load(&bytes, 640, 480).expect("the art loads");
    assert_eq!(art.resolution, 1);
    assert_eq!(art.font.height, 14, "BASE6X76 is fourteen high");
    assert_eq!(art.layout.scalars, [238, 0, 0]);
    assert_eq!(art.layout.pairs[0], [128, 26]);
    assert_eq!(art.layout.overlays[0], [16, 6, 2, 7]);
    assert_eq!(art.layout.overlays[14], [0, 23, 16, 14]);
    assert_eq!(OVERLAY_SECTIONS[0], 1);
    assert_eq!(
        art.cockpit.cockpit, [[0; 4]; 5],
        "no cockpit frame in Titanium"
    );
    assert_eq!(
        art.cockpit.elements[0],
        [13, 10, 67, 50],
        "the radar's home"
    );
    assert_eq!(
        art.cockpit.elements[3],
        [213, 5, 52, 8],
        "the first weapon slot"
    );
    assert_eq!(
        art.cockpit.elements[18],
        [10, 183, 100, 17],
        "the target readout"
    );
    // `BILL` is the same record byte for byte.
    let hud = prj_directory::parse_group(&bytes, "HUD").expect("HUD group");
    let contents: Vec<&[u8]> = hud
        .resources
        .iter()
        .map(|entry| prj_directory::resource_content(&bytes, entry).expect("content"))
        .collect();
    assert_eq!(contents.len(), 2);
    assert_eq!(contents[0], contents[1]);
    assert!(hud_layout::scan(contents[0]).is_ok());
    // Every shape the renderer draws is present in every variant.
    for width in [320, 640, 1024] {
        let art = HudArt::load(&bytes, width, width * 3 / 4).expect("loads");
        for id in SHAPES_DRAWN {
            assert!(art.shape(*id).is_some(), "shape {id} at {width} wide");
        }
        assert!(art.wireframe().is_some());
    }
    // **The message bar's own plate**, whose size is the bar's layout:
    // `0x10042BD0` shrinks the frame's rectangle to it and then puts slot 0
    // flush to the top and slot 1 flush to the bottom.
    let msgbar = art.shape(52).expect("MSGBAR");
    println!("MSGBAR at 640: {}x{}", msgbar.width(), msgbar.height());
    assert!(
        msgbar.width() >= 320,
        "the bar spans the frame: {}",
        msgbar.width()
    );
    let wireframe = art.wireframe().expect("wireframe");
    println!(
        "wireframe at 640: {}x{}; reticle {}x{} with bounds ({}, {})",
        wireframe.width(),
        wireframe.height(),
        art.shape(91).map_or(0, hud_art::Shape::width),
        art.shape(91).map_or(0, hud_art::Shape::height),
        art.shape(91).map_or(0, |s| s.frame.left),
        art.shape(91).map_or(0, |s| s.frame.top),
    );
}

#[test]
#[ignore = "requires MERCS_PRJ"]
fn every_palette_carries_the_hud_block() {
    let Some(bytes) = archive() else {
        return;
    };
    let group = prj_directory::parse_group(&bytes, "PAL").expect("PAL group");
    let mut blocks = std::collections::BTreeMap::new();
    for entry in &group.resources {
        let content = prj_directory::resource_content(&bytes, entry).expect("content");
        assert_eq!(content.len(), 768);
        let key = (content[0..48].to_vec(), content[720..768].to_vec());
        blocks.entry(key).or_insert_with(Vec::new).push(entry.id);
    }
    println!(
        "{} palettes, {} distinct HUD blocks",
        group.resources.len(),
        blocks.len()
    );
    assert_eq!(group.resources.len(), 122);
    assert_eq!(blocks.len(), 9);
    // The common block: entry 15 is the HUD's bright green and 255 white.
    let (largest, ids) = blocks
        .iter()
        .max_by_key(|(_, ids)| ids.len())
        .expect("a block");
    assert!(
        ids.len() > 100,
        "the common block covers most palettes: {}",
        ids.len()
    );
    assert_eq!(&largest.0[45..48], &[0, 63, 15]);
    assert_eq!(&largest.1[45..48], &[63, 63, 63]);
}

/// **The blank pane's static**: the cockpit world's one `ANM2` names
/// `SNOWCLR` at eighteen ticks a frame, and its three variants are ten
/// opaque, pane-sized frames. See `docs/behavior/hud.md`, *What a blank pane
/// shows*.
#[test]
#[ignore = "requires MERCS_PRJ"]
fn the_blank_is_the_cockpit_worlds_one_animation() {
    let Some(bytes) = archive() else {
        return;
    };
    let bwd = prj_directory::parse_group(&bytes, "BWD").expect("BWD group");
    let mut found = Vec::new();
    for symbol in &bwd.symbols {
        let Some(entry) = bwd.resources.iter().find(|e| e.id == symbol.resource_id) else {
            continue;
        };
        let content = prj_directory::resource_content(&bytes, entry).expect("BWD content");
        let mut at = 0;
        while let Some(offset) = content[at..].windows(4).position(|w| w == b"ANM2") {
            let record = &content[at + offset..];
            let word = |i: usize| i16::from_le_bytes([record[8 + 2 * i], record[9 + 2 * i]]);
            found.push((symbol.name.clone(), [word(0), word(1), word(2), word(3)]));
            at += offset + 4;
        }
    }
    assert_eq!(
        found,
        vec![(
            "MW2PIT".to_owned(),
            [
                0,
                hud_art::SNOWCLR_TICKS_PER_FRAME as i16,
                1,
                hud_art::SNOWCLR as i16
            ]
        )],
        "flags, ticks a frame, type, shape"
    );

    for (width, height, size) in [
        (320, 200, (52, 34)),
        (640, 480, (101, 78)),
        (1024, 768, (163, 126)),
    ] {
        let art = HudArt::load(&bytes, width, height).expect("HUD art");
        assert_eq!(art.snow.len(), 10, "{width}x{height}");
        for frame in &art.snow {
            assert_eq!((frame.frame.width, frame.frame.height), size);
            assert_eq!((frame.frame.left, frame.frame.top), (0, 0));
            assert!(frame.frame.pixels.iter().all(Option::is_some), "opaque");
        }
    }
}
