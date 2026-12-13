//! **Which of the archive's own Mech bays were finished, and which were never
//! textured.**
//!
//! **Ignored by default**; it needs an original archive.
//!
//! ```text
//! MERCS_PRJ=".../MW2.PRJ" cargo test -p mercs-assets --test integration corpus_hangar_parts:: -- --ignored --nocapture
//! ```
//!
//! # What this measures now, after ADR 0022
//!
//! It used to say what the shell draws. Since ADR 0022 the shell draws
//! `mercs_client::bay`, which this project authored, and a corpus test cannot
//! describe that — there is no archive fact to check it against, which is
//! exactly the cost that decision wrote down before it was taken.
//!
//! So this suite has been **narrowed rather than deleted**, because what it
//! actually measures was never a fact about the shell: it is a fact about
//! `MW2.PRJ`. Six of the archive's bay and gantry models carry no image
//! binding on any face — `S_AMHGRJ` is the deepest and most detailed Mech bay
//! in the game and **none of its 88 faces binds** — and that stays true
//! whatever the shell puts behind its screens. It is also the finding that
//! keeps a later reader from reaching for those models again, which is the
//! single most likely way to lose a day here.
//!
//! The two symbols in [`CHOSEN`] are the ones the archive-assembled hall
//! builds from. That hall is still runnable behind `MERCS_HANGAR=archive`, so
//! the check that its parts bind is still a check on something that is drawn.
//!
//! It lives in `mercs-assets` because the archive is what it reads.

use std::collections::BTreeMap;

use mercs_assets::face_images::{self, ImageBindings};
use mercs_assets::mesh;
use mercs_assets::mission_runtime as assembly;
use mercs_assets::scene::SCENE_BASIS;
use mercs_formats::{poly, prj_directory};

/// The scene whose registry the shell borrows; `mercs_client::hangar` names the
/// same one.
const REGISTRY_SCENE: &str = "rec1scn1";

/// The parts the **archive-assembled** hall draws, behind
/// `MERCS_HANGAR=archive`. `mercs_client::hangar` names the same two.
const CHOSEN: [&str; 2] = ["S_BMHGRA", "S_BMHGRC"];

fn archive() -> Vec<u8> {
    let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ is not set; point it at an archive");
    match std::fs::read(&path) {
        Ok(bytes) => bytes,
        Err(error) => panic!("MERCS_PRJ is set to {path:?} but could not be read: {error}"),
    }
}

fn model(bytes: &[u8], symbol: &str) -> Option<mesh::Mesh> {
    let group = prj_directory::parse_group(bytes, "POLY").ok()?;
    let named = group.symbols.iter().find(|entry| entry.name == symbol)?;
    let resource = group
        .resources
        .iter()
        .find(|entry| entry.id == named.resource_id)?;
    let content = prj_directory::resource_content(bytes, resource).ok()?;
    Some(mesh::build(&poly::parse(content).ok()?, SCENE_BASIS))
}

/// Drawn faces, and how many of them resolve an image.
fn binding(built: &mesh::Mesh, bindings: &ImageBindings) -> (usize, usize, usize) {
    let mut faces = 0usize;
    let mut bound = 0usize;
    let mut triangles = 0usize;
    for block in built.drawn_blocks(0.0) {
        triangles += block.triangles.len();
        for face in &block.faces {
            faces += 1;
            if bindings.resolve(face.surface_word).is_ok() {
                bound += 1;
            }
        }
    }
    (triangles, faces, bound)
}

fn registry(bytes: &[u8]) -> ImageBindings {
    let resources = assembly::bwd_resources(bytes);
    let closure = assembly::closure_of(&resources, REGISTRY_SCENE);
    assert!(
        !closure.is_empty(),
        "the shell borrows {REGISTRY_SCENE}'s registry and the archive must carry it"
    );
    face_images::bind(bytes, &face_images::registry_from_closure(&closure))
}

#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn every_face_the_archive_hall_draws_binds_to_an_image() {
    let bytes = archive();
    let bindings = registry(&bytes);
    for symbol in CHOSEN {
        let built =
            model(&bytes, symbol).unwrap_or_else(|| panic!("the archive should carry {symbol}"));
        let (triangles, faces, bound) = binding(&built, &bindings);
        println!("{symbol}: {triangles} triangles, {bound} of {faces} faces bind");
        assert_eq!(
            bound, faces,
            "{symbol} is drawn by the archive-assembled hall and every one of its \
             faces must resolve an image; an unbound face draws as a flat grey \
             that reads as a modelling fault rather than a binding one"
        );
    }
}

#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn the_richest_bay_is_the_one_that_binds_and_not_the_one_with_most_triangles() {
    // **The measurement that made the choice.** `S_AMHGRJ` is deeper than the
    // gantry the shell draws and carries nearly as many triangles, and no scene
    // in the game places it. It is not a find: none of its faces binds, so a
    // reader that reached for it would draw a grey box and call it detail. The
    // same is true of the unused bay doors and the gantry crane.
    let bytes = archive();
    let bindings = registry(&bytes);

    let mut measured: BTreeMap<&str, (usize, usize, usize)> = BTreeMap::new();
    for symbol in [
        "S_BMHGRA", "S_BMHGRB", "S_BMHGRC", "S_AMHGRJ", "S_1MHGRJ", "S_BMHGRD", "S_BMHGRE",
        "S_BCRANC",
    ] {
        let Some(built) = model(&bytes, symbol) else {
            continue;
        };
        measured.insert(symbol, binding(&built, &bindings));
    }
    for (symbol, (triangles, faces, bound)) in &measured {
        println!("  {symbol:<10} {triangles:>4} triangles, {bound:>3} of {faces:>3} bind");
    }

    let finished = |symbol: &str| -> bool {
        measured
            .get(symbol)
            .is_some_and(|(_, faces, bound)| *faces > 0 && bound == faces)
    };
    let unfinished = |symbol: &str| -> bool {
        measured
            .get(symbol)
            .is_some_and(|(_, _, bound)| *bound == 0)
    };

    assert!(
        finished("S_BMHGRA"),
        "the gantry the shell draws is textured"
    );
    assert!(finished("S_BMHGRB"), "and so is the second bay type");
    assert!(
        finished("S_BMHGRC"),
        "and so is the shed the compound places"
    );
    assert!(
        unfinished("S_AMHGRJ") && unfinished("S_1MHGRJ"),
        "the deep bay is untextured, which is why no scene places it and why the \
         shell does not reach for it"
    );
    assert!(
        unfinished("S_BMHGRD") && unfinished("S_BMHGRE"),
        "the bay doors are untextured too"
    );
    assert!(unfinished("S_BCRANC"), "and so is the gantry crane");

    // The gantry really is the most detailed finished one, which is the whole
    // reason to prefer it over the model the compound itself places.
    let triangles = |symbol: &str| measured.get(symbol).map_or(0, |(count, _, _)| *count);
    assert!(
        triangles("S_BMHGRA") > triangles("S_BMHGRC") * 4,
        "the gantry is worth the swap: {} triangles against {}",
        triangles("S_BMHGRA"),
        triangles("S_BMHGRC")
    );
}
