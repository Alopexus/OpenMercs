//! **The device's two censuses** (the tests' audit, 2026-12-09): every
//! shader of the device parses and validates under naga, and every uniform
//! block, vertex corner and constant the Rust side writes is the one its
//! shader declares. Each was a test a module (about forty and about a dozen,
//! each with the same boilerplate); each is now one test here whose rows are
//! those tests' bodies, unchanged, named for the module and the test they
//! were.
//!
//! **A row that fails does not stop the others**: [`census`] runs every row,
//! catches each one's panic, and fails once at the end naming every failing
//! row with its message (the row's own assertion's, as it was written). A
//! fault in one shader shows with the fault of another, not after it.
//!
//! A row is a function in its module's tests (`pub(super)`, so private
//! items stay private); to add a shader's validation, add its function to
//! its module's tests and one line here. The rows' bodies read thread-local
//! forced levers (the ground's `SLOPE_LEAN_FORCED`) and put them back
//! themselves: a row that fails between a set and its put-back leaves it
//! set for the rows after it on this thread, so read the first failing row
//! first.
use super::{
    bloom, crater_bake, craters, foliage, holes, instanced, instrument, interior, lamp_light,
    mech_glow, mountain_look, plumes, remade, scene_scale, sheet_surface, sky, smaa, terrain,
    tests, water, world,
};
use std::panic::{AssertUnwindSafe, catch_unwind};

/// One row: the module's name and the test it was, and its body.
type Row = (&'static str, fn());

/// A row for the function at this path, named by the path.
macro_rules! row {
    ($path:path) => {
        (stringify!($path), $path as fn())
    };
}

/// Run every row; fail once, naming each failing row and its message.
fn census(what: &str, rows: &[Row]) {
    let mut failed = Vec::new();
    for (name, body) in rows {
        if let Err(payload) = catch_unwind(AssertUnwindSafe(body)) {
            let message = payload
                .downcast_ref::<String>()
                .cloned()
                .or_else(|| payload.downcast_ref::<&str>().map(|s| (*s).to_owned()))
                .unwrap_or_else(|| "a panic with no message".to_owned());
            failed.push(format!("  {name}: {message}"));
        }
    }
    assert!(
        failed.is_empty(),
        "{what}: {} of {} rows failed:\n{}",
        failed.len(),
        rows.len(),
        failed.join("\n")
    );
}

/// **Every shader of the device parses and validates under naga**, with no
/// device (a WGSL error refuses the pipeline on every device and the draw is
/// then silently skipped), and each row's own checks of its text: the entry
/// points its pipelines name, the holes filled, the lines a lever patches.
/// A row a module's test; each failing row is named.
#[test]
fn every_shader_of_the_device_validates() {
    census(
        "a shader of the device does not validate",
        &[
            row!(bloom::tests::the_bloom_shader_validates),
            row!(craters::tests::the_cratered_ground_validates),
            row!(crater_bake::tests::the_bake_validates),
            row!(foliage::tests::the_foliage_shader_validates_and_its_cell_is_the_slots_size),
            row!(holes::tests::the_holed_world_validates),
            row!(instanced::tests::the_shader_validates_and_its_frame_is_the_uniforms_size),
            row!(instrument::tests::the_instruments_shader_validates),
            row!(lamp_light::tests::the_passes_validate_with_the_lamps),
            row!(remade::tests::the_welded_shader_validates),
            row!(interior::tests::the_shader_parses_and_validates),
            row!(interior::tests::the_baked_lights_form_parses_and_validates),
            row!(interior::tests::the_paint_bake_parses_and_validates),
            row!(mountain_look::tests::every_look_patches_the_covered_shader_and_validates),
            row!(mountain_look::tests::every_lean_patches_and_validates),
            row!(scene_scale::tests::the_scale_up_shader_validates),
            row!(scene_scale::tests::the_fsr_shader_validates),
            row!(scene_scale::tests::the_one_pass_forms_read_and_validate),
            row!(sheet_surface::tests::a_band_is_read_by_the_draws_word_and_the_shader_validates),
            row!(sheet_surface::tests::the_cover_reads_the_grounds_own_layer_and_the_shader_validates),
            row!(sheet_surface::tests::the_roads_snow_rides_its_own_bits_and_the_shader_validates),
            row!(smaa::tests::the_medium_preset_validates),
            row!(smaa::tests::the_smaa_shader_validates),
            row!(terrain::tests::every_variety_path_validates),
            row!(terrain::tests::the_biased_ground_validates_and_writes_no_depth),
            row!(terrain::tests::the_grounds_steep_rock_read_lean_validates),
            row!(terrain::grid_tests::the_grids_module_validates),
            row!(water::tests::the_shader_parses_and_validates),
            row!(water::tests::the_stamps_shader_validates_and_its_window_is_the_blocks),
            row!(plumes::tests::every_plume_shader_variant_validates),
            row!(world::tests::every_shader_of_this_module_validates),
            row!(world::mesh_tests::the_meshes_module_validates),
            row!(world::mesh_tests::the_lean_steep_rock_validates),
            row!(world::mesh_tests::the_rock_probes_validate),
            row!(mech_glow::tests::the_patched_shaders_validate),
            row!(tests::the_read_back_shaders_validate),
        ],
    );
}

/// **Every uniform block, vertex corner and constant the Rust side writes is
/// its shader's**: the block's size against the WGSL struct's fields in
/// order, the holes' constants, the kinds' discriminants. A row a module's
/// test; each failing row is named.
#[test]
fn every_uniform_block_is_its_shaders_struct() {
    census(
        "a uniform block is not its shader's struct",
        &[
            row!(sky::tests::the_block_is_the_shaders),
            row!(sky::band::tests::the_block_is_the_shaders),
            row!(sky::bodies::tests::the_block_is_the_shaders),
            row!(sky::spires::tests::the_block_is_the_shaders),
            row!(sky::spires::tests::a_corner_is_its_attributes),
            row!(sky::stars::tests::the_block_is_the_shaders),
            row!(remade::tests::the_blocks_are_the_shaders_structs),
            row!(interior::tests::the_blocks_are_the_shaders_structs),
            row!(water::tests::the_block_is_the_shaders),
            row!(water::tests::a_corner_is_its_attributes),
            row!(plumes::tests::the_block_is_the_shaders),
            row!(plumes::tests::the_hash_table_is_the_shaders),
            row!(tests::the_shaders_take_their_constants_from_the_definitions),
            row!(tests::the_kinds_match_the_shaders_constants),
        ],
    );
}
