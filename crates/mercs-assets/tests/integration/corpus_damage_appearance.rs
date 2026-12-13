//! What the `MEK` body record's metadata nibbles are, measured over the whole
//! archive.
//!
//! **Ignored by default.** It needs the original `MW2.PRJ`, which is not in
//! this repository and never will be:
//!
//! ```text
//! MERCS_PRJ=".../MW2.PRJ" cargo test -p mercs-assets --test integration corpus_damage_appearance:: -- --ignored --nocapture
//! ```
//!
//! **This test exists because reading the nibbles as authored data looked
//! right and was wrong.** The damage appearance divides by a four-bit
//! reference per facing, held in the section metadata word; the obvious
//! reading is that the archive authors it. The corpus says otherwise — 2,312
//! of the archive's 2,328 sections author zero in both nibbles, which the
//! appearance treats as *skip this facing* — and the spawn pass at
//! `0x10030260` is what fills them in, from the section at full over five,
//! capped at fifteen, marked done with `0x0800` so a record that already
//! carries the mark keeps what it was authored with.
//!
//! So what is measured here is the census that separates the two readings,
//! and the property that has to hold under the right one: **an undamaged Mech
//! draws undamaged, and a stripped section draws at the top of the scale**,
//! over every chassis in the game. See
//! `docs/behavior/damage-resolution.md`, *The damage appearance*.

use mercs_formats::prj_directory;
use mercs_sim::damage::{
    AUTHORED_REFERENCE_BIT, BodyLocation, SectionDurability, appearance_reference,
    damage_appearance_level,
};
use std::collections::BTreeMap;

fn archive() -> Option<Vec<u8>> {
    let path = std::env::var("MERCS_PRJ").ok()?;
    match std::fs::read(&path) {
        Ok(bytes) => Some(bytes),
        Err(error) => panic!("MERCS_PRJ is set to {path:?} but it could not be read: {error}"),
    }
}

#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn an_undamaged_section_draws_undamaged_across_the_whole_archive() {
    let Some(bytes) = archive() else {
        panic!("MERCS_PRJ is not set; point it at an original archive");
    };
    let mek = prj_directory::parse_group(&bytes, "MEK").expect("MEK group should parse");

    let mut configurations = 0usize;
    let mut sections = 0usize;
    let mut words: BTreeMap<u16, usize> = BTreeMap::new();
    let mut marked = 0usize;
    let mut derived_front: BTreeMap<u16, usize> = BTreeMap::new();
    let mut at_full: BTreeMap<u8, usize> = BTreeMap::new();
    let mut when_stripped: BTreeMap<u8, usize> = BTreeMap::new();
    let mut onset: BTreeMap<i32, usize> = BTreeMap::new();
    let mut lit_at_full = 0usize;
    let mut without_a_reference = 0usize;

    for entry in &mek.resources {
        let Ok(content) = prj_directory::resource_content(&bytes, entry) else {
            continue;
        };
        let Ok(config) = mercs_formats::mek::parse(content) else {
            continue;
        };
        configurations += 1;
        for (index, piece) in config.pieces.iter().enumerate() {
            let Some(location) = BodyLocation::from_runtime_index(index as u16 + 1) else {
                continue;
            };
            sections += 1;
            let meta = piece.location_metadata;
            *words.entry(meta).or_default() += 1;
            if meta & AUTHORED_REFERENCE_BIT != 0 {
                marked += 1;
            }
            let built = SectionDurability {
                front_armor: piece.armor as f32,
                rear_armor: piece.rear_armor as f32,
                internal: piece.internal as f32,
            };
            *derived_front
                .entry(appearance_reference(built.front_armor, built.internal))
                .or_default() += 1;

            let level = |share: f32| {
                let worn = SectionDurability {
                    front_armor: built.front_armor * share,
                    rear_armor: built.rear_armor * share,
                    internal: built.internal * share,
                };
                damage_appearance_level(&worn, &built, meta, location, 1.0)
            };

            let full = level(1.0);
            *at_full.entry(full).or_default() += 1;
            if full > 0 {
                lit_at_full += 1;
            }
            let stripped = level(0.0);
            *when_stripped.entry(stripped).or_default() += 1;
            // **A section that never darkens has no reference on either
            // facing**, which is the guard and not a gap: under five points
            // of armour and structure together it computes below one and the
            // clamp sends it to zero.
            if stripped == 0 {
                let front = appearance_reference(built.front_armor, built.internal);
                let rear = appearance_reference(built.rear_armor, built.internal);
                assert_eq!(
                    front, 0,
                    "a section that never darkens has no front reference"
                );
                assert!(
                    !location.supports_rear_armor() || rear == 0,
                    "a torso that never darkens has no rear reference either"
                );
                without_a_reference += 1;
            }

            // **Where the appearance begins**: the largest share of the
            // section, in twentieths, at which it is already darkening.
            // Zero is a section that never darkens at all.
            let mut begins = 0;
            for step in 0..=20i32 {
                if level(step as f32 / 20.0) > 0 {
                    begins = step;
                }
            }
            *onset.entry(begins).or_default() += 1;
        }
    }

    println!("configurations           : {configurations}");
    println!("sections                 : {sections}");
    println!("whole metadata words     : {words:?}");
    println!("sections marked 0x800    : {marked}");
    println!("derived front references : {derived_front:?}");
    println!("level at full            : {at_full:?}");
    println!("level when stripped      : {when_stripped:?}");
    println!("darkening starts by      : {onset:?} (twentieths left; 0 = never)");

    assert!(configurations > 0, "the MEK group should hold records");

    // **An undamaged Mech draws undamaged.** This is the property that
    // separates the derived reference from the authored one: under the
    // authored reading 2,312 sections would have no reference and never
    // darken at all, and under a reference that did not match the section's
    // own full value a fresh chassis would be drawn scorched.
    assert_eq!(
        lit_at_full, 0,
        "every section must be level zero at full; {lit_at_full} of {sections} were not"
    );

    // **And a stripped one is at the top of the scale**, unless it is too
    // small to have a reference at all. The loop above already asserted that
    // every section which stays at zero is one of those; what is left is that
    // they are the minority they should be.
    let never = when_stripped.get(&0).copied().unwrap_or(0);
    println!("sections that never darken: {never}");
    assert_eq!(never, without_a_reference);
    assert!(
        never * 5 <= sections,
        "{never} of {sections} sections never darken at all, far more \n         than the sections too small to have a reference"
    );
}
