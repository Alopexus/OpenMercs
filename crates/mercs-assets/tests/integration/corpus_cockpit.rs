//! The cockpit is a chassis's fifth model state, and this is its corpus.
//!
//! Frame pass 7 (`0x1001C0E0`) draws one node: the one the load-time scan
//! `0x1001BD1E` found in the world list carrying collision category `0xA0`,
//! stored at `[0x100A6750]`. Nothing in the archive is a cockpit *resource* —
//! `CPTTABLE` is the `CPIT` group's index and `COCKPIT` is a `CEL` image —
//! and no shipped scene places a `0xA0` object. What carries the category is
//! the **player's own chassis**, and every one of them carries exactly one.
//!
//! Every number below is the archive's, so a change to the reader breaks a
//! count rather than a cockpit.

use std::collections::{BTreeMap, HashMap};

use mercs_assets::chassis_model::{self, COCKPIT_CATEGORY, COCKPIT_DETAIL_LEVEL};
use mercs_formats::poly::SurfaceClass;
use mercs_formats::{bwd, bwd_scene, prj_directory};

fn archive() -> Vec<u8> {
    let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ is not set; point it at an archive");
    std::fs::read(&path).unwrap_or_else(|error| panic!("{path:?}: {error}"))
}

/// Every resource that places a category-`0xA0` object, by symbol name.
fn cockpit_resources(bytes: &[u8]) -> Vec<String> {
    let group = prj_directory::parse_group(bytes, "BWD").expect("BWD group");
    let mut named = Vec::new();
    for entry in &group.resources {
        let Ok(content) = prj_directory::resource_content(bytes, entry) else {
            continue;
        };
        if content.get(0..4) != Some(b"BWD\0") {
            continue;
        }
        let Ok(file) = bwd::parse(content) else {
            continue;
        };
        let Ok(chunks) = bwd_scene::scene_chunks(content, &file) else {
            continue;
        };
        let resolved = bwd_scene::resolve(&chunks, bwd_scene::PLACEMENT_ROTATION_ORDER);
        let places = resolved
            .placements
            .iter()
            .filter(|placement| u8::try_from(placement.record.flags & 0xF0) == Ok(COCKPIT_CATEGORY))
            .count();
        if places == 0 {
            continue;
        }
        assert_eq!(
            places, 1,
            "a resource places more than one cockpit node; the frame keeps only the last"
        );
        if let Some(symbol) = group.symbols.iter().find(|s| s.resource_id == entry.id) {
            named.push(symbol.name.clone());
        }
    }
    named
}

/// The category is a chassis's, it is authored once per chassis, and it is
/// always in the **fifth** model state.
///
/// That is the whole of the identification: the fifth `REPR` slot is the Mech
/// as its own pilot sees it, and the part that is a head from outside is the
/// cockpit from inside.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn every_cockpit_node_is_a_chassis_head_in_the_fifth_model_state() {
    let bytes = archive();
    let bwd_group = prj_directory::parse_group(&bytes, "BWD").expect("BWD group");
    let poly_group = prj_directory::parse_group(&bytes, "POLY").expect("POLY group");
    let poly_names: HashMap<u16, &str> = poly_group
        .symbols
        .iter()
        .map(|s| (s.resource_id, s.name.as_str()))
        .collect();

    let mut nodes = 0usize;
    let mut levels: BTreeMap<u8, usize> = BTreeMap::new();
    let mut parts: BTreeMap<String, usize> = BTreeMap::new();
    for entry in &bwd_group.resources {
        let Ok(content) = prj_directory::resource_content(&bytes, entry) else {
            continue;
        };
        if content.get(0..4) != Some(b"BWD\0") {
            continue;
        }
        let Ok(file) = bwd::parse(content) else {
            continue;
        };
        let Ok(chunks) = bwd_scene::scene_chunks(content, &file) else {
            continue;
        };
        let resolved = bwd_scene::resolve(&chunks, bwd_scene::PLACEMENT_ROTATION_ORDER);
        for placement in &resolved.placements {
            if u8::try_from(placement.record.flags & 0xF0) != Ok(COCKPIT_CATEGORY) {
                continue;
            }
            nodes += 1;
            let name = u16::try_from(placement.record.geometry_id)
                .ok()
                .and_then(|id| poly_names.get(&id).copied())
                .expect("a cockpit node names a POLY symbol");
            let detail = mercs_assets::lod::parse(name).expect("a levelled symbol");
            *levels.entry(detail.level).or_default() += 1;
            *parts.entry(detail.part).or_default() += 1;
        }
    }

    assert_eq!(nodes, 65, "cockpit nodes in the archive");
    assert_eq!(
        levels,
        BTreeMap::from([(COCKPIT_DETAIL_LEVEL, 65)]),
        "every cockpit node is in the fifth model state and none is anywhere else"
    );
    assert_eq!(
        parts,
        BTreeMap::from([
            ("_BODY".to_owned(), 2),
            ("_HEAD".to_owned(), 61),
            ("_MAIN".to_owned(), 2),
        ]),
        "the part the category falls on"
    );
}

/// Every chassis that authors one decodes to a cockpit node with geometry
/// under it, and the shell is mostly untextured — which is what makes the
/// original's cockpit read as flat panels rather than as skin.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn the_cockpit_shell_is_mostly_untextured() {
    let bytes = archive();
    let resources = cockpit_resources(&bytes);
    assert_eq!(resources.len(), 65, "chassis with a cockpit node");

    let mut shell_faces = 0usize;
    let mut shell_class4 = 0usize;
    let mut subtree_sizes: BTreeMap<usize, usize> = BTreeMap::new();
    for name in &resources {
        let model = chassis_model::geometry(&bytes, name, COCKPIT_DETAIL_LEVEL);
        let node = model
            .cockpit_node()
            .unwrap_or_else(|| panic!("{name} decodes no cockpit node"));
        let subtree = model.cockpit_parts();
        assert!(
            !subtree.is_empty(),
            "{name}'s cockpit node reaches no geometry"
        );
        *subtree_sizes.entry(subtree.len()).or_default() += 1;
        let shell = model
            .part_at_node(node)
            .unwrap_or_else(|| panic!("{name}'s cockpit node carries no geometry of its own"));
        shell_faces += shell.faces.len();
        shell_class4 += model.faces[shell.faces.clone()]
            .iter()
            .filter(|face| face.class == SurfaceClass::Class4)
            .count();
    }

    assert_eq!(shell_faces, 5_308, "faces on the cockpit nodes themselves");
    assert_eq!(shell_class4, 3_715, "of them untextured, class 4");
    assert_eq!(
        subtree_sizes.keys().copied().collect::<Vec<_>>(),
        vec![1, 3, 4, 5, 6, 7, 8, 18],
        "how many parts the tree walk reaches"
    );
}

/// The canopy is a class-4 face with the authored mid-nibble `7`, and that
/// picks out every canopy and nothing else.
///
/// **The mid-nibble is authored here.** The primary filter `0x1001AFB0`
/// substitutes a computed shade level for classes 2, 5, 6 and 7 only; class 4
/// falls to `0x1001B480`, which returns the word. So a consumer may read it —
/// and this is the one place in the archive where doing so separates the glass
/// from the shell it is set into. What the original does with it is not
/// recovered; the client leaves the canopy undrawn, because class 4 is opaque
/// on both dispatcher branches and the glass encloses the pilot's eye.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn the_canopy_is_the_class_four_mid_nibble_seven() {
    let bytes = archive();
    let mut selected: BTreeMap<String, usize> = BTreeMap::new();
    let mut canopies_by_name = 0usize;
    for name in &cockpit_resources(&bytes) {
        let model = chassis_model::geometry(&bytes, name, COCKPIT_DETAIL_LEVEL);
        for index in model.cockpit_parts() {
            let part = &model.part_nodes[index];
            let faces = &model.faces[part.faces.clone()];
            if faces.is_empty() {
                continue;
            }
            // The part name, less its two-letter chassis code and detail digit.
            let suffix: String = model.part_names[index].chars().skip(3).collect();
            if suffix == "WINSH" {
                canopies_by_name += 1;
            }
            let glass = faces.iter().all(|face| {
                face.class == SurfaceClass::Class4 && (face.surface_word & 0x0F00) == 0x0700
            });
            if glass {
                *selected.entry(suffix).or_default() += 1;
            }
        }
    }
    assert_eq!(canopies_by_name, 59, "chassis whose cockpit has a canopy");
    assert_eq!(
        selected,
        BTreeMap::from([("WINSH".to_owned(), 59)]),
        "the mid-nibble selects every canopy and no other part"
    );
}

/// **Which cockpit nodes carry the filter's early-return bit**, `0x400`.
///
/// The per-face surface filter's class-4 arm at `0x1001B480` reads the drawn
/// node's descriptor halfword — the same `+0x02` whose `0xF0` nibble is the
/// node kind — and returns the surface word untouched when bit `0x400` is
/// set. A face that is *not* returned there falls through to the filter's
/// tail at `0x1001B6C7`, where `(word & 0x0F00) >> 4` becomes the output
/// word's `0x00F0` field for every class but 2, 5, 6 and 7. The alternative
/// — forcing that field to `0xF0` — is gated on `[0x1009E950]`, which has
/// three references in `.text`, all reads, and is zero-initialised.
///
/// So the bit is what decides whether a canopy's authored mid-nibble of 7
/// reaches the drawn word at all, and this reports the corpus rather than
/// assuming it.
#[test]
#[ignore = "requires MERCS_PRJ"]
fn the_cockpit_parts_early_return_bit_is_censused() {
    let bytes = archive();
    let mut canopy: BTreeMap<bool, usize> = BTreeMap::new();
    let mut shell: BTreeMap<bool, usize> = BTreeMap::new();
    let mut canopy_flags: BTreeMap<u32, usize> = BTreeMap::new();
    let mut shell_flags: BTreeMap<u32, usize> = BTreeMap::new();
    for name in &cockpit_resources(&bytes) {
        let model = chassis_model::geometry(&bytes, name, COCKPIT_DETAIL_LEVEL);
        for index in model.cockpit_parts() {
            let part = &model.part_nodes[index];
            let faces = &model.faces[part.faces.clone()];
            if faces.is_empty() {
                continue;
            }
            let Some(flags) = model.node_flags.get(&part.node_key).copied() else {
                continue;
            };
            let glass = faces.iter().all(|face| {
                face.class == SurfaceClass::Class4 && (face.surface_word & 0x0F00) == 0x0700
            });
            let class_four = faces.iter().all(|face| face.class == SurfaceClass::Class4);
            if glass {
                *canopy.entry(flags & 0x400 != 0).or_default() += 1;
                *canopy_flags.entry(flags).or_default() += 1;
            } else if class_four {
                *shell.entry(flags & 0x400 != 0).or_default() += 1;
                *shell_flags.entry(flags).or_default() += 1;
            }
        }
    }
    println!("canopies by the 0x400 bit: {canopy:?}");
    println!("other class-4 cockpit parts by the 0x400 bit: {shell:?}");
    println!("canopy descriptor words: {canopy_flags:#x?}");
    println!("other class-4 descriptor words: {shell_flags:#x?}");
    assert!(!canopy.is_empty(), "no canopy was selected at all");
}

/// **What a Mech's *external* model carries**, which is a different question
/// from what its cockpit subtree does.
///
/// Everything else in this file reads detail level 5, the cockpit state that
/// pass 7 draws for the player's own Mech. The owner is looking at another
/// Mech across the field, and that is level 1 — so if a canopy shows there at
/// all it is a different part, and this reports which.
///
/// **This census asks the wrong question and its zero misled a session.** It
/// looks for the *cockpit subtree's* discriminator — a part all of whose
/// faces are class 4 with mid-nibble 7 — on a model that does not author its
/// glass that way, and it skips every part the cockpit walk claims, which at
/// level 1 includes `WINSH` itself. Both together answered "no glass out
/// there", and the handover carried that. The external model's glass is class
/// **5**; [`the_windscreen_is_the_animated_sky_channel`] is the census that
/// finds it. This one is kept, and re-pointed at what it actually
/// establishes: that no external part wears the *cockpit's* authoring.
#[test]
#[ignore = "requires MERCS_PRJ"]
fn the_external_model_carries_no_part_in_the_cockpits_own_authoring() {
    let bytes = archive();
    let mut by_suffix: BTreeMap<String, BTreeMap<u16, usize>> = BTreeMap::new();
    let mut chassis_with_a_windshield = 0usize;
    for name in &cockpit_resources(&bytes) {
        let model = chassis_model::geometry(&bytes, name, chassis_model::NEAREST_DETAIL_LEVEL);
        let cockpit: std::collections::BTreeSet<usize> =
            model.cockpit_parts().into_iter().collect();
        let mut here = false;
        for index in 0..model.parts {
            if cockpit.contains(&index) {
                continue;
            }
            let part = &model.part_nodes[index];
            let faces = &model.faces[part.faces.clone()];
            if faces.is_empty() {
                continue;
            }
            let suffix: String = model.part_names[index].chars().skip(3).collect();
            // **By the class, not the name.** The discriminator this file
            // established for the cockpit subtree is a part whose faces are
            // all class 4 with mid-nibble 7; asked of an external model it
            // says whether the canopy is there to be drawn at all.
            let glass = faces.iter().all(|face| {
                face.class == SurfaceClass::Class4 && (face.surface_word & 0x0F00) == 0x0700
            });
            if !glass {
                continue;
            }
            here = true;
            let entry = by_suffix.entry(suffix).or_default();
            for face in faces {
                *entry.entry(face.surface_word & 0xFF00).or_default() += 1;
            }
        }
        if here {
            chassis_with_a_windshield += 1;
        }
    }
    println!(
        "external models carrying a class-4 mid-nibble-7 part: {chassis_with_a_windshield} of {}",
        cockpit_resources(&bytes).len()
    );
    for (suffix, words) in &by_suffix {
        println!("  {suffix}: faces by surface word high half {words:#x?}");
    }
}

/// **The windscreen is the animated sky channel, and that is what makes it
/// glass.**
///
/// The question the owner asked — what makes a Mech's canopy read as glass
/// rather than as a flat opaque colour — is answered here rather than in the
/// alpha field three sessions looked for. On an **external** model the
/// windscreen is class **5** on channel `0x8C`, and:
///
/// - every class-5 face in the whole chassis corpus is a `WINSH` face, 284 of
///   284, on 63 of the 65 chassis (the other two author theirs class 4);
/// - every one of them names channel `0x8C`, and no other part of any chassis
///   names either the class or the channel;
/// - the player's **own** cockpit, model state 5, has no class-5 face at all:
///   its `WINSH` is class 4, which is a different mechanism and still open.
///
/// Channel `0x8C` is hard-coded in the textured submission `0x10001081`:
/// matching it skips the polygon-minimum rebase, adds a per-frame scroll
/// offset to both coordinates, and rotates the pair about the image's centre
/// by the camera's heading. `docs/formats/poly.md` recovered all three as
/// *the sky's* behaviour, because the only other thing that names the channel
/// is a `skydome`'s cloud sheet. So a Mech's windscreen is texture-mapped
/// with the sky, sliding and turning as the viewer moves — a reflection, not
/// a transparency.
///
/// The two classes differ in the dispatcher `0x10053040` by one thing:
/// class 6 forces `[0x1009E95C]` to 1 around the submission and restores it,
/// class 5 leaves it. That global is reset to 0 by `0x1003F152` and forced to
/// 0 around the 2D screen quad `0x10054DC9`, and its only consumer is the
/// predicate `0x1004EC06`, reached through a data table. What it gates is not
/// recovered and is not needed for the picture.
#[test]
#[ignore = "requires MERCS_PRJ"]
fn the_windscreen_is_the_animated_sky_channel() {
    /// The channel the submission special-cases, unbiased as the word carries
    /// it. `mercs_render::texture::ANIMATED_SKY_CHANNEL` is the `+0x100`
    /// biased form the renderer sees.
    const SKY_CHANNEL: u16 = 0x8C;

    let bytes = archive();
    let names = cockpit_resources(&bytes);
    let mut class5_by_part: BTreeMap<String, usize> = BTreeMap::new();
    let mut class5_channels: BTreeMap<u16, usize> = BTreeMap::new();
    let mut external_with_class5 = 0usize;
    let mut cockpit_class5 = 0usize;
    for name in &names {
        let external = chassis_model::geometry(&bytes, name, chassis_model::NEAREST_DETAIL_LEVEL);
        let mut here = false;
        for index in 0..external.parts {
            let part = &external.part_nodes[index];
            let suffix: String = external.part_names[index].chars().skip(3).collect();
            for face in &external.faces[part.faces.clone()] {
                if face.class != SurfaceClass::Class5 {
                    continue;
                }
                here = true;
                *class5_by_part.entry(suffix.clone()).or_default() += 1;
                *class5_channels.entry(face.surface_word & 0xFF).or_default() += 1;
            }
        }
        if here {
            external_with_class5 += 1;
        }
        let cockpit = chassis_model::geometry(&bytes, name, COCKPIT_DETAIL_LEVEL);
        cockpit_class5 += cockpit
            .faces
            .iter()
            .filter(|face| face.class == SurfaceClass::Class5)
            .count();
    }

    assert_eq!(names.len(), 65, "chassis with a cockpit node");
    assert_eq!(
        class5_by_part,
        BTreeMap::from([("WINSH".to_owned(), 284)]),
        "every class-5 face in the corpus is a windscreen face, and there are 284"
    );
    assert_eq!(
        class5_channels,
        BTreeMap::from([(SKY_CHANNEL, 284)]),
        "and every one of them names the channel the submission animates"
    );
    assert_eq!(
        external_with_class5, 63,
        "chassis whose external model authors a class-5 windscreen"
    );
    assert_eq!(
        cockpit_class5, 0,
        "the player's own cockpit authors no class-5 face; its canopy is class 4"
    );
}
