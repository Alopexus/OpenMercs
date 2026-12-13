//! Decodes the mission effect library's models and draws one offscreen.
//!
//! **Ignored by default**; it needs an original archive.
//!
//! ```text
//! MERCS_PRJ=".../MW2.PRJ" MERCS_RENDER_OUT="out" \
//!   cargo test -p mercs-app --test integration render_effects:: -- --ignored --nocapture
//! ```
//!
//! An effect had no appearance in this project at all: the pool spawned, the
//! splash damaged, and nothing was drawn. These assert the two joints that
//! changed. The models a mission's bound slots name all decode out of `POLY`,
//! and a live effect reaches its own model through the slot it occupies rather
//! than through its effect index, which is the part a wrong lookup would get
//! silently wrong.
//!
//! The image is for refutation only. An explosion that looks right confirms
//! nothing about whether it is the explosion the archive authored.

use crate::common::archive;
use mercs_app::effects as effect_models;
use mercs_assets::effects as effect_library;
use mercs_assets::mission_runtime as assembly;
use mercs_render::math::{Mat4, Vec3};
use mercs_render::raster::{self, Framebuffer};
use mercs_sim::effects::EffectPool;
use mercs_sim::movement::Vector3;

/// The one effect library any shipped scene includes.
const LIBRARY: &str = "mw2_sht1";

fn library(bytes: &[u8]) -> effect_library::EffectLibrary {
    let resources = assembly::bwd_resources(bytes);
    effect_library::effect_library(&assembly::closure_of(&resources, LIBRARY))
}

/// Every model the library's 226 slots name decodes, and 183 of them are
/// distinct.
///
/// The distinct count is the check that matters. A decoder keyed by slot rather
/// than by geometry identifier would decode 226 and still pass every other
/// assertion here, at a cost nobody would look for.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn every_bound_slot_decodes_a_model() {
    let bytes = archive();
    let library = library(&bytes);
    let models = effect_models::assemble(&bytes, &library);
    // **Every effect placement is scaled, and none is scaled unit.** The loader
    // multiplies a placed model's vertices by its `OBJ\0 +0x0E` triple, for an
    // effect exactly as for a rock, and the tag's square takes its size from
    // the scaled edge. This project drew them unscaled for one session and the
    // owner called the explosions very small.
    let mut scales: std::collections::BTreeMap<[i32; 3], usize> = std::collections::BTreeMap::new();
    for slot in &library.slots {
        *scales.entry(slot.build_scale).or_default() += 1;
    }
    println!(
        "placement build scales over {} slots: {scales:?}",
        library.slots.len()
    );
    assert_eq!(
        scales,
        std::collections::BTreeMap::from([
            ([1, 1, 1], 72),
            ([2, 2, 2], 76),
            ([4, 4, 4], 24),
            ([10, 10, 10], 48),
            ([15, 15, 15], 2),
            ([50, 50, 50], 4),
        ]),
        "isotropic, and 154 of 226 above unit"
    );

    assert_eq!(
        models.slots.len(),
        library.slots.len(),
        "one entry per slot"
    );
    assert_eq!(models.slots.len(), 226);
    assert_eq!(
        models.unresolved_slots(),
        0,
        "a slot whose model does not decode draws nothing"
    );
    assert_eq!(
        models.models.len(),
        187,
        "distinct scaled models, decoded once each: 183 POLY resources, four of them placed at two scales"
    );

    let faces: usize = models.models.iter().map(|model| model.faces.len()).sum();
    println!(
        "{} slots over {} models: {} triangles, {faces} faces",
        models.slots.len(),
        models.models.len(),
        models.triangle_count()
    );
    assert!(
        models
            .models
            .iter()
            .all(|model| !model.triangles.is_empty()),
        "an effect model with no geometry would draw nothing"
    );
    // Every face keeps a full corner set, so nothing was dropped for a bad index.
    assert!(
        models
            .models
            .iter()
            .flat_map(|model| &model.faces)
            .all(|face| face.corner_count >= 3),
        "a face short of three corners is not a face"
    );

    // **The models are cards.** 181 of the 183 have no thickness on one axis and
    // 156 are a single quad, which is the authoring convention for a texture
    // that is meant to be seen flat. 173 of the flat ones lie in the XY plane
    // and every one of those straddles its own origin, so the common effect
    // model is a sheet centred on the point the spawner puts it at. The eight
    // flat in YZ instead sit off the origin in X and are the exception.
    //
    // This is recorded here because it is the measurement that reopened a
    // question the leg thought it had closed — a card drawn with the identity
    // rotation the spawner gives it faces one fixed world direction — and the
    // next test is the one that closed it: the card is never drawn. See
    // `docs/formats/bwd-effect-bindings.md`.
    let mut flat = 0usize;
    let mut flat_in_z = 0usize;
    let mut straddles_origin = 0usize;
    let mut single_quad = 0usize;
    for model in &models.models {
        if model.triangles.len() == 2 {
            single_quad += 1;
        }
        let mut lo = [f32::MAX; 3];
        let mut hi = [f32::MIN; 3];
        for corners in &model.triangles {
            for corner in corners {
                for (axis, value) in [corner.x, corner.y, corner.z].into_iter().enumerate() {
                    lo[axis] = lo[axis].min(value);
                    hi[axis] = hi[axis].max(value);
                }
            }
        }
        let extents = [hi[0] - lo[0], hi[1] - lo[1], hi[2] - lo[2]];
        if !extents.iter().any(|extent| *extent <= f32::EPSILON) {
            continue;
        }
        flat += 1;
        if extents[2] <= f32::EPSILON {
            flat_in_z += 1;
        }
        if (0..3).all(|axis| lo[axis] <= 0.0 && hi[axis] >= 0.0) {
            straddles_origin += 1;
        }
    }
    println!(
        "{flat} of {} models are flat, {flat_in_z} of those in the XY plane;          {single_quad} are a single quad; {straddles_origin} straddle their origin",
        models.models.len()
    );
    assert_eq!(flat, 185, "flat models");
    assert_eq!(flat_in_z, 177, "flat models lying in the XY plane");
    assert_eq!(single_quad, 160, "models that are one quad");
    assert_eq!(
        straddles_origin, flat_in_z,
        "every XY card straddles its origin, and only those do"
    );
}

/// A live effect finds its model through its **slot**, not its index.
///
/// Two effects of the same index draw two different models when the world bound
/// two different appearances to it, and that is the whole reason the pool
/// reports a slot. A renderer that looked the model up by effect index would
/// draw the same explosion for both and never be caught by a count.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn two_effects_of_one_index_draw_the_models_their_slots_name() {
    let bytes = archive();
    let library = library(&bytes);
    let models = effect_models::assemble(&bytes, &library);
    let mut pool = library.pool();

    // Index 11 is the ballistic impact and the world binds it 32 slots, which
    // is the widest choice in the library. One impact is a burst of eight
    // cards, filled into the first eight of those slots.
    let index = 11;
    assert_eq!(pool.bound_slots(index), 32);
    let at = Vector3 {
        x: 0.0,
        y: 0.0,
        z: 0.0,
    };
    assert_eq!(
        pool.spawn(index as i32, at, None),
        mercs_sim::effects::SpawnOutcome::Burst(8)
    );

    let drawn: Vec<(usize, u16)> = pool
        .live_slots()
        .map(|(slot, _)| {
            let model = models
                .slot(slot)
                .unwrap_or_else(|| panic!("slot {slot} should have a model"));
            (slot, model.geometry_id)
        })
        .collect();
    println!("one burst of index {index} drew slot/model {drawn:?}");
    assert_eq!(drawn.len(), 8);

    let distinct: std::collections::BTreeSet<u16> =
        drawn.iter().map(|(_, geometry)| *geometry).collect();
    assert!(
        distinct.len() > 1,
        "the world authored several appearances for index {index} and all eight \
         drew the same one, so the lookup is keyed on the index"
    );
    for (slot, geometry) in &drawn {
        assert_eq!(
            library.slots[*slot].geometry_id,
            Some(*geometry),
            "slot {slot} drew a model its binding does not name"
        );
    }
}

/// An unbound pool draws nothing, because it holds nothing.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn a_mission_with_no_effect_library_draws_no_effects() {
    let bytes = archive();
    let empty = effect_library::EffectLibrary::default();
    let models = effect_models::assemble(&bytes, &empty);
    assert!(models.slots.is_empty());
    assert_eq!(models.triangle_count(), 0);
    assert_eq!(EffectPool::new().live_slots().count(), 0);
}

/// One live effect draws through its slot, as the sprites its model's tags
/// name, and reads the same from every bearing.
///
/// The picture is for refutation only; the assertions are the point. The nuke
/// is chosen because its model is all tags and its square is large, so a
/// coverage that varied with bearing would be visible in the count as well as
/// in the picture.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn one_effect_model_rasterises_where_its_instance_stands() {
    let bytes = archive();
    let library = library(&bytes);
    let models = effect_models::assemble(&bytes, &library);
    let mut pool = library.pool();

    // 22 is `cNUKE`, which the world binds four `NUK0` models.
    let at = Vector3 {
        x: 3_000.0,
        y: 0.0,
        z: -2_000.0,
    };
    assert!(matches!(
        pool.spawn(22, at, None),
        mercs_sim::effects::SpawnOutcome::Created(_)
    ));
    let (slot, effect) = pool.live_slots().next().expect("one live effect");
    let model = models.slot(slot).expect("the nuke's model");
    println!(
        "effect {} in slot {slot} draws POLY {} with {} sprite tags and {} geometry faces",
        effect.index,
        model.geometry_id,
        model.sprites.len(),
        model.geometry().count()
    );
    assert!(!model.sprites.is_empty(), "the nuke is a sprite tag model");
    assert_eq!(model.geometry().count(), 0, "and nothing but tags");

    // **Translation is the whole placement.** The spawner writes the position
    // and an identity rotation, and a sprite has no orientation to place.
    let bound = effect_models::bind(
        &models,
        &mercs_assets::face_images::ImageBindings::default(),
        &[],
    );
    let position = Vec3::new(effect.position.x, effect.position.y, effect.position.z);
    let (mut faces, mut sprites) = (Vec::new(), Vec::new());
    bound.push_instance(
        bound.slot(slot).expect("the slot's model"),
        position,
        None,
        &mut faces,
        &mut sprites,
    );
    assert_eq!(sprites.len(), model.sprites.len());
    assert!(faces.is_empty());
    let edge = sprites[0].anchor.y - sprites[0].marker.y;
    println!(
        "first tag: anchor {:?}, edge {edge} units",
        sprites[0].anchor
    );

    // Seen from four bearings at the same distance, the square covers the same
    // pixels each time: the one edge the builder projects is vertical.
    let (width, height) = (640u32, 480u32);
    let distance = edge * 4.0;
    let mut coverage = Vec::new();
    let mut last = None;
    for bearing in [0.0f32, 90.0, 180.0, 270.0] {
        let (sin, cos) = bearing.to_radians().sin_cos();
        let eye = Vec3::new(
            position.x + distance * sin,
            position.y,
            position.z + distance * cos,
        );
        let view = Mat4::look_at(eye, position, Vec3::new(0.0, 1.0, 0.0));
        let projection = Mat4::perspective(
            60f32.to_radians(),
            width as f32 / height as f32,
            edge * 0.05,
            edge * 100.0,
        );
        let mut frame = Framebuffer::new(width, height);
        frame.clear([16, 16, 24, 255]);
        let stats = raster::draw_sprites(&mut frame, projection.multiply(view), &sprites, &[]);
        println!(
            "bearing {bearing}: {} submitted, {} rasterised, {:.3} of the frame covered",
            stats.submitted,
            stats.rasterised,
            frame.covered_fraction()
        );
        assert!(
            stats.rasterised > 0,
            "the nuke drew nothing at bearing {bearing}"
        );
        // **Counted by colour rather than by depth.** An effect sorted
        // against the world writes no depth — `DepthPolicy::EFFECT` — so the
        // depth buffer is not a record of what a sprite covered.
        let painted = |frame: &Framebuffer| {
            frame
                .colour
                .iter()
                .filter(|colour| **colour != [16, 16, 24, 255])
                .count()
        };
        coverage.push(painted(&frame));
        last = Some(frame);
    }
    assert!(
        coverage
            .iter()
            .all(|c| c.abs_diff(coverage[0]) <= coverage[0] / 100),
        "coverage varies with bearing: {coverage:?}"
    );
    let frame = last.expect("four frames");
    let painted = frame
        .colour
        .iter()
        .filter(|colour| **colour != [16, 16, 24, 255])
        .count();
    let share = painted as f32 / frame.colour.len() as f32;
    assert!(
        share > 0.01,
        "the model covered {share:.4} of the frame, which is not a visible explosion"
    );

    if let Ok(directory) = std::env::var("MERCS_RENDER_OUT") {
        let _ = std::fs::create_dir_all(&directory);
        let png = mercs_render::png::encode_rgba(width, height, &frame.colour);
        let path = std::path::Path::new(&directory).join("effect-nuke.png");
        std::fs::write(&path, png).expect("write the image");
        println!("wrote {}", path.display());
    }
}

/// **An explosion is a sprite tag, not a card.** This is the measurement that
/// closed the question the flatness measurement above opened.
///
/// A class-3 `POLY` face is never drawn as geometry: the dispatcher hands it to
/// a builder that keeps the corner tagged texel `(0, 0)` and the corner tagged
/// `(0, v)`, and draws a screen-aligned square between their projections. So
/// the rotation the spawner gives the node never mattered, and an explosion
/// reads the same from every side because the one edge the builder projects is
/// vertical in every shipped model. See `docs/formats/poly-surface-word.md` and
/// `docs/formats/bwd-effect-bindings.md`.
///
/// Every number here is a census over the live library's 183 models, and each
/// is asserted so that a change to the decoder, the tag extraction or the
/// archive walk breaks a count rather than an explosion.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn every_animated_effect_face_is_a_class_3_sprite_tag() {
    use std::collections::BTreeMap;
    let bytes = archive();
    let library = library(&bytes);
    let models = effect_models::assemble(&bytes, &library);

    let mut by_class: BTreeMap<u16, usize> = BTreeMap::new();
    let mut selectors: BTreeMap<u16, usize> = BTreeMap::new();
    let mut marker_corner: BTreeMap<usize, usize> = BTreeMap::new();
    let mut anchor_corner: BTreeMap<usize, usize> = BTreeMap::new();
    let mut vertical_edges = 0usize;
    let mut edge_lengths = (f32::MAX, f32::MIN);
    let mut models_all_tags = 0usize;
    let mut models_no_tags = 0usize;
    for model in &models.models {
        let class_3 = model
            .faces
            .iter()
            .filter(|face| face.surface_word & 0xF000 == 0x3000)
            .count();
        if class_3 == model.faces.len() {
            models_all_tags += 1;
        }
        if class_3 == 0 {
            models_no_tags += 1;
        }
        assert_eq!(
            model.sprites.len(),
            class_3,
            "POLY {}: every class-3 face reduced to a tag",
            model.geometry_id
        );
        assert_eq!(
            model.geometry().count(),
            model.faces.len() - class_3,
            "POLY {}: geometry is exactly the rest",
            model.geometry_id
        );
        for face in &model.faces {
            *by_class.entry(face.surface_word & 0xF000).or_default() += 1;
            if face.surface_word & 0xF000 != 0x3000 {
                continue;
            }
            *selectors.entry(face.surface_word & 0xF).or_default() += 1;
            let first_three = &face.corners[..face.corner_count.min(3)];
            let anchor = first_three
                .iter()
                .position(|c| c.texel_u == 0 && c.texel_v == 0)
                .expect("an anchor among the first three corners");
            let marker = first_three
                .iter()
                .position(|c| c.texel_u == 0 && c.texel_v != 0)
                .expect("a marker among the first three corners");
            *anchor_corner.entry(anchor).or_default() += 1;
            *marker_corner.entry(marker).or_default() += 1;
            let (a, m) = (&face.corners[anchor], &face.corners[marker]);
            assert!(m.texel_v > 0, "no shipped marker takes the mirrored branch");
            if (m.x - a.x).abs() <= 1e-3 && (m.z - a.z).abs() <= 1e-3 && (m.y - a.y).abs() > 1e-3 {
                vertical_edges += 1;
                edge_lengths.0 = edge_lengths.0.min(m.y - a.y);
                edge_lengths.1 = edge_lengths.1.max(m.y - a.y);
            }
        }
    }
    let faces: usize = by_class.values().sum();
    let tags: usize = models.models.iter().map(|m| m.sprites.len()).sum();
    println!(
        "{faces} faces: {by_class:x?}; {tags} tags with selectors {selectors:?}; anchor at corner {anchor_corner:?}, marker at {marker_corner:?}; {vertical_edges} vertical edges spanning {:?}; {models_all_tags} models all tags, {models_no_tags} none",
        edge_lengths
    );
    assert_eq!(faces, 367);
    assert_eq!(by_class.get(&0x3000), Some(&287), "class-3 faces");
    assert_eq!(by_class.get(&0x7000), Some(&65), "textured debris faces");
    assert_eq!(
        by_class.get(&0x1000),
        Some(&15),
        "flat-coloured debris faces"
    );
    assert_eq!(by_class.len(), 3, "no other class in the library");
    assert_eq!(tags, 287);
    assert_eq!(
        selectors,
        BTreeMap::from([(0, 287)]),
        "every selector is admitted"
    );
    // The marker is always the first corner; the anchor is the second or third,
    // in roughly equal measure — the two authoring orders of one tool.
    assert_eq!(marker_corner, BTreeMap::from([(0, 287)]));
    assert_eq!(anchor_corner, BTreeMap::from([(1, 143), (2, 144)]));
    // Every edge the builder projects is vertical and hangs downward from its
    // anchor, 100 to 200 units — which is the whole reason the owner sees the
    // same explosion from every side.
    assert_eq!(vertical_edges, 287);
    // Scaled: the nuke's 199-unit edge at its placement's 50 is 9,950 units.
    assert!(
        edge_lengths.0 >= -10_000.0 && edge_lengths.1 <= -199.0,
        "edge lengths {edge_lengths:?}"
    );
    // 140 models are nothing but tags; the other 43 are the debris and carry
    // no tag at all. No model mixes the two.
    assert_eq!(models_all_tags, 144);
    assert_eq!(models_no_tags, 43);
    assert_eq!(models_all_tags + models_no_tags, models.models.len());

    // **The tag's own identifier against the slot's authored frame set.** The
    // spawner rewinds and re-modes the slot's `XPLO` identifier, and in 279 of
    // 303 slot-and-tag pairs that is the identifier the tag draws. The 24 that
    // differ are three multi-tag models whose tags name consecutive sets of
    // their own: those sets play on their authored state, not on the spawn.
    let mut agree = 0usize;
    let mut differ = 0usize;
    let mut differing_effects: BTreeMap<usize, usize> = BTreeMap::new();
    for (slot, model) in models.slots.iter().enumerate() {
        let Some(model) = model.map(|m| &models.models[m]) else {
            continue;
        };
        let authored = library.slots[slot].image_registry_id;
        for tag in &model.sprites {
            let authored = authored.expect("a slot with tags names a frame set");
            if authored == tag.registry_id {
                agree += 1;
            } else {
                differ += 1;
                *differing_effects
                    .entry(library.slots[slot].effect_index)
                    .or_default() += 1;
            }
        }
    }
    println!(
        "tag identifier agrees with the slot's on {agree} pairs, differs on {differ}: {differing_effects:?}"
    );
    assert_eq!(agree, 279);
    assert_eq!(differ, 24);
    assert_eq!(
        differing_effects,
        BTreeMap::from([(4, 14), (17, 2), (35, 8)])
    );
}

/// A spawned explosion plays its frame set once from its first frame, on the
/// period the archive authored, and then draws nothing: a stopped set's
/// query answers `-1` (`0x100022CA`), and the sprite builder submits nothing.
///
/// This is the registry clock driven the way the original drives it for
/// effects, against the real library: the loader's precharge, the spawner's
/// rewind and re-mode, and the per-frame pass with the mission tick. The
/// numbers are the archive's — how many tags animate, how long the nuke's set
/// is — so a change to the binding of frames or to the clock breaks a count.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn a_spawned_explosion_plays_its_set_once_from_the_first_frame() {
    let bytes = archive();
    let library = library(&bytes);
    let models = effect_models::assemble(&bytes, &library);
    // The mission's own images, so the tags' frames resolve.
    let resources = assembly::bwd_resources(&bytes);
    let closure = assembly::closure_of(&resources, "lut4scn1");
    let world = mercs_app::world::assemble(&bytes, &closure);
    let bound = effect_models::bind(&models, &world.bindings, &world.image_index);

    let tags: usize = bound.sprites.iter().map(Vec::len).sum();
    let imaged = bound
        .sprites
        .iter()
        .flatten()
        .filter(|sprite| sprite.image(None).is_some())
        .count();
    let animated = bound
        .sprites
        .iter()
        .flatten()
        .filter(|sprite| sprite.frames.len() > 1)
        .count();
    let longest = bound
        .sprites
        .iter()
        .flatten()
        .map(|sprite| sprite.frames.len())
        .max()
        .unwrap_or(0);
    println!("{imaged} of {tags} tags imaged, {animated} animated, longest set {longest} frames");
    assert_eq!(tags, 287);
    assert_eq!(imaged, 287, "every tag's first frame resolves");
    assert!(animated > 200, "most explosions animate: {animated}");
    assert!((8..=32).contains(&longest), "{longest}");

    let mut animation = effect_models::EffectAnimation::new(&world.registry, &bound);
    let mut pool = library.pool();
    let at = Vector3 {
        x: 0.0,
        y: 0.0,
        z: 0.0,
    };
    let now = 10_000;
    assert!(matches!(
        pool.spawn(22, at, None),
        mercs_sim::effects::SpawnOutcome::Created(_)
    ));
    let (slot, _) = pool.live_slots().next().expect("the nuke");
    let model = bound.slot(slot).expect("its model");
    let tag = &bound.sprites[model][0];
    let set = animation.clock().frames_shown(tag.tag.registry_id);
    let period = animation
        .clock()
        .state(tag.tag.registry_id)
        .map(|state| i32::from(state.period))
        .expect("a bound identifier");
    println!(
        "nuke tag on identifier {:#x}: {set} frames, period {period}, mode {:?}",
        tag.tag.registry_id,
        animation.clock().state(tag.tag.registry_id).map(|s| s.mode)
    );
    assert!(set > 1, "the nuke animates");
    assert!(period > 0);

    let frame_now = |animation: &effect_models::EffectAnimation| {
        let (mut faces, mut sprites) = (Vec::new(), Vec::new());
        bound.push_instance(
            model,
            Vec3::new(0.0, 0.0, 0.0),
            Some(animation.clock()),
            &mut faces,
            &mut sprites,
        );
        (
            animation.clock().frame(tag.tag.registry_id).unwrap(),
            sprites.first().and_then(|sprite| sprite.image),
            sprites.len(),
        )
    };

    // The spawn's pass: rewound, counting from now, on the first frame.
    animation.update(&pool, &bound, now);
    let (first, first_image, _) = frame_now(&animation);
    assert_eq!(first, 0);
    assert_eq!(first_image, tag.image(Some(0)));
    assert!(first_image.is_some());

    // One period on, one frame on, and a different image.
    animation.update(&pool, &bound, now + period);
    let (second, second_image, _) = frame_now(&animation);
    assert_eq!(second, 1);
    assert_ne!(
        second_image, first_image,
        "the second frame is another image"
    );

    // Walk to the last frame one period at a time, then one more period wraps
    // it: a play-once set clears to frame 0 and stops there.
    let mut tick = now + period;
    for expected in 2..set {
        tick += period;
        animation.update(&pool, &bound, tick);
        assert_eq!(frame_now(&animation).0, expected, "at tick {tick}");
    }
    tick += period;
    animation.update(&pool, &bound, tick);
    let (cleared, _, drawn) = frame_now(&animation);
    assert_eq!(cleared, 0, "wrapped and cleared");
    assert_eq!(drawn, 0, "and a stopped set draws nothing");
    tick += period * 3;
    animation.update(&pool, &bound, tick);
    assert_eq!(frame_now(&animation), (0, None, 0), "stopped");
    assert_eq!(
        animation.clock().state(tag.tag.registry_id).map(|s| s.mode),
        Some(0)
    );
}

/// Every mission's palettes resolve, and a missile impact flashes the slot
/// above the mission's base and returns to it.
///
/// This is the palette subsystem driven against a real mission: the `PALG`
/// its closure authors, the twenty `PAL` resources those slots name, the day
/// clock's opening fade, and a spawn's flash. The numbers are the archive's.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn a_missile_impact_flashes_the_slot_above_the_missions_base() {
    use mercs_app::palette_flash::{self, NEUTRAL_SLOT, NUKE_SLOT, PaletteState};
    let bytes = archive();
    let resources = assembly::bwd_resources(&bytes);

    // Every mission scene that authors a PALG resolves all twenty of its
    // slots, with the neutral and nuke slots on the constant identifiers the
    // specification records; the scenes that author none are counted.
    let scenes = assembly::mission_scenes(&resources);
    assert!(scenes.len() > 100, "{} scenes", scenes.len());
    let mut without: Vec<String> = Vec::new();
    let mut resolved = 0usize;
    let mut differs: std::collections::BTreeMap<(usize, usize), usize> =
        std::collections::BTreeMap::new();
    for scene in &scenes {
        let closure = assembly::closure_of(&resources, scene);
        let Some(slots) = palette_flash::slots_for(&bytes, &closure) else {
            without.push(scene.clone());
            continue;
        };
        assert_eq!(slots.resolved(), 20, "{scene}: {:?}", slots.ids);
        assert_eq!(
            slots.ids[NEUTRAL_SLOT], 99,
            "{scene}: the neutral slot is constant"
        );
        assert_eq!(
            slots.ids[NUKE_SLOT], 101,
            "{scene}: the nuke slot is constant"
        );
        resolved += 1;
        // Which flash slots are a different palette from their base.
        for (base, offset) in [(0, 1), (0, 2), (4, 1), (4, 2), (8, 1), (8, 2), (0, 18)] {
            let a = slots.palette(base).map(|p| p.bytes_6bit());
            let target = if offset == 18 { 18 } else { base + offset };
            let b = slots.palette(target).map(|p| p.bytes_6bit());
            if a != b {
                *differs.entry((base, target)).or_default() += 1;
            }
        }
    }
    println!(
        "{resolved} of {} mission scenes resolve all twenty palette slots; without a PALG: {without:?}",
        scenes.len()
    );
    println!("flash slots that differ from their base, over {resolved} scenes: {differs:?}");
    // **The eleven records' flash is invisible on shipped data.** In every
    // scene the flash slots above each base name the base's own palette, so
    // the fade the spawner starts is between identical tables; only the
    // nuke's absolute slot differs, in every scene. The forty generated
    // campaign scenes author no PALG at all.
    assert_eq!(resolved, 68);
    assert_eq!(without.len(), 40);
    assert!(without.iter().all(|s| s.starts_with("mis")), "{without:?}");
    assert_eq!(
        differs,
        std::collections::BTreeMap::from([((0, 18), 68)]),
        "only the nuke's slot differs from a base"
    );

    let closure = assembly::closure_of(&resources, "lut4scn1");
    let slots = palette_flash::slots_for(&bytes, &closure).expect("a PALG");
    let library = library(&bytes);
    let mut state = PaletteState::new(slots);
    // The opening: two warm-up frames, then a 362-tick fade to slot 0.
    let mut tick = 0;
    for _ in 0..3 {
        tick += 3;
        state.frame(tick, 3);
    }
    assert_eq!(state.base(), 0);
    assert!(state.fading());
    while state.fading() {
        tick += 3;
        state.frame(tick, 3);
    }
    assert!(state.on_base(), "landed on the day palette");
    assert!(tick < 400, "the opening fade is short: {tick} ticks");

    // A missile impact: base plus one, up over half its lifetime and back.
    let mut pool = library.pool();
    let at = Vector3 {
        x: 0.0,
        y: 0.0,
        z: 0.0,
    };
    assert!(matches!(
        pool.spawn(3, at, None),
        mercs_sim::effects::SpawnOutcome::Created(_)
    ));
    state.observe(&pool, [0.0, 0.0], 3);
    assert!(state.fading());
    let base = state.base_palette().expect("the base palette");
    let flash = state.slots().palette(1).expect("slot 1").widened_table();
    println!(
        "lut4scn1: slot 1 {} the base, slot 2 {} the base, slot 18 {} the base",
        if flash == base {
            "equals"
        } else {
            "differs from"
        },
        if state.slots().palette(2).map(|p| p.widened_table()) == Some(base) {
            "equals"
        } else {
            "differs from"
        },
        if state.slots().palette(NUKE_SLOT).map(|p| p.widened_table()) == Some(base) {
            "equals"
        } else {
            "differs from"
        },
    );
    let mut frames = 0;
    while state.fading() {
        tick += 3;
        state.frame(tick, 3);
        frames += 1;
        assert_eq!(
            state.display(),
            base,
            "an invisible flash: the base throughout"
        );
        assert!(frames < 1000);
    }
    assert_eq!(flash, base);
    assert!(state.on_base(), "and it is the base when it lands");
    // 253 ticks halved is 126, 42 frames up and 42 back at 3 ticks a frame.
    assert_eq!(frames, 84);

    // The nuke: one step to the absolute slot, and back over its lifetime.
    let mut fresh = PaletteState::new(state.slots().clone());
    for _ in 0..3 {
        tick += 3;
        fresh.frame(tick, 3);
    }
    while fresh.fading() {
        tick += 3;
        fresh.frame(tick, 3);
    }
    let mut nuke = library.pool();
    assert!(matches!(
        nuke.spawn(22, at, None),
        mercs_sim::effects::SpawnOutcome::Created(_)
    ));
    fresh.observe(&nuke, [0.0, 0.0], 3);
    tick += 3;
    fresh.frame(tick, 3);
    let nuke_palette = fresh
        .slots()
        .palette(NUKE_SLOT)
        .expect("slot 18")
        .widened_table();
    assert_eq!(
        fresh.display(),
        nuke_palette,
        "on the nuke's slot in one step"
    );
    assert_ne!(nuke_palette, base, "and that is a visible flash");
    // Back over the nuke's whole lifetime: 1,810 ticks at 3 a frame.
    let mut back = 0;
    while fresh.fading() {
        tick += 3;
        fresh.frame(tick, 3);
        back += 1;
    }
    assert_eq!(back, 1810 / 3);
    assert!(fresh.on_base());
}

/// **A laser impact's frames carry a rim the device never draws.** Every one
/// of the fifteen frames has its outermost row and column in the laser's own
/// colour at a transparency of 240 to 245 — one archive alpha level in
/// twenty — while the row inside it is clear. Blended as an eight-bit alpha
/// that rim is a box around every laser hit, which is what the project owner
/// saw; on the shipped device, which keeps the alpha's high nibble and no
/// more, it is nothing. This pins both readings: the archive's rim as
/// decoded, and the device alpha the renderer draws through.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn a_laser_impacts_rim_is_transparent_on_the_shipped_device() {
    let bytes = archive();
    let library = library(&bytes);
    let models = effect_models::assemble(&bytes, &library);
    let resources = assembly::bwd_resources(&bytes);
    let closure = assembly::closure_of(&resources, "lut4scn1");
    let world = mercs_app::world::assemble(&bytes, &closure);
    let bound = effect_models::bind(&models, &world.bindings, &world.image_index);
    let at = Vector3 {
        x: 0.0,
        y: 0.0,
        z: 0.0,
    };
    let mut pool = library.pool();
    pool.spawn(0, at, None);
    let (slot, _) = pool.live_slots().next().expect("the impact");
    let model = bound.slot(slot).expect("its model");
    let tag = &bound.sprites[model][0];
    assert_eq!(tag.frames.len(), 15, "the laser impact's set");

    let rim: Vec<usize> = (0..32 * 32)
        .filter(|i| {
            let (x, y) = (i % 32, i / 32);
            x == 0 || y == 0 || x == 31 || y == 31
        })
        .collect();
    assert_eq!(rim.len(), 124);
    for (frame, image) in tag.frames.iter().enumerate() {
        let image = image.expect("every frame resolves");
        let device = &world.images[image];
        let binding = world
            .image_index
            .iter()
            .position(|slot| *slot == Some(image))
            .expect("a bound image");
        let archive = &world.bindings.images()[binding].decoded.image;
        assert_eq!((device.width, device.height), (32, 32));
        assert_eq!(device.mode_word, 3, "keyed");
        let archive_alpha: Vec<u8> = rim.iter().map(|i| archive.pixels[i * 4 + 3]).collect();
        let device_alpha: Vec<u8> = rim.iter().map(|i| device.texels[*i][3]).collect();
        let archive_max = archive_alpha.iter().copied().max().unwrap();
        let archive_min = archive_alpha.iter().copied().min().unwrap();
        let device_max = device_alpha.iter().copied().max().unwrap();
        let device_clear = device_alpha.iter().filter(|a| **a == 0).count();
        println!(
            "frame {frame}: rim archive alpha {archive_min}..={archive_max}, device alpha at most {device_max}, {device_clear} of {} rim texels clear",
            rim.len()
        );
        assert!(
            archive_min > 0,
            "frame {frame}: the archive rim is never clear"
        );
        // Frames 4 to 11 are the bright ones, whose rim is the glow's own
        // outer step and stays; the set rests on the others, and there the
        // rim is a band of its own at one archive level in twenty.
        if !(4..=11).contains(&frame) {
            assert!(
                archive_max <= 30,
                "frame {frame}: a rim of no more than 30 of 255"
            );
            assert!(
                device_max <= 17,
                "frame {frame}: one nibble at most on the device"
            );
            assert!(
                device_clear >= 116,
                "frame {frame}: the resting frames' rim is gone"
            );
        }
    }

    // What the nibble costs the rest of the mission: texels at archive alpha
    // 1 to 15 draw nothing now. Reported, not asserted.
    let mut images = 0;
    let mut texels = 0;
    for (slot, image) in world.bindings.images().iter().enumerate() {
        if world.image_index.get(slot).copied().flatten().is_none()
            || image.decoded.mode_word.unwrap_or(0) == 0
        {
            continue;
        }
        let lost = image
            .decoded
            .image
            .pixels
            .chunks_exact(4)
            .filter(|p| (1..=15).contains(&p[3]))
            .count();
        if lost > 0 {
            images += 1;
            texels += lost;
        }
    }
    println!("{images} keyed images in the mission lose {texels} texels below one nibble of alpha");
}

/// A laser impact drawn through the sprite path at two frames of its set,
/// written out as pictures when `MERCS_RENDER_OUT` names a directory. For
/// looking at the border the owner reported; nothing here is asserted beyond
/// the square having drawn.
#[cfg(feature = "instruments")]
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn a_laser_impact_drawn_for_inspection() {
    let bytes = archive();
    let library = library(&bytes);
    let models = effect_models::assemble(&bytes, &library);
    let resources = assembly::bwd_resources(&bytes);
    let closure = assembly::closure_of(&resources, "lut4scn1");
    let world = mercs_app::world::assemble(&bytes, &closure);
    let bound = effect_models::bind(&models, &world.bindings, &world.image_index);
    let mut animation = effect_models::EffectAnimation::new(&world.registry, &bound);
    let mut pool = library.pool();
    let at = Vector3 {
        x: 0.0,
        y: 0.0,
        z: 0.0,
    };
    pool.spawn(0, at, None);
    let (slot, _) = pool.live_slots().next().expect("the impact");
    let model = bound.slot(slot).expect("its model");
    let tag = &bound.sprites[model][0];
    let period = animation
        .clock()
        .state(tag.tag.registry_id)
        .map(|state| i32::from(state.period))
        .expect("bound");
    let edge = tag.tag.anchor.y - tag.tag.marker.y;
    println!(
        "laser impact: {} tags, edge {edge} units, period {period}",
        bound.sprites[model].len()
    );
    let now = 10_000;
    for frame in [0i32, 3, 7] {
        animation.update(&pool, &bound, now + frame * period);
        let (mut faces, mut sprites) = (Vec::new(), Vec::new());
        bound.push_instance(
            model,
            Vec3::new(0.0, 0.0, 0.0),
            Some(animation.clock()),
            &mut faces,
            &mut sprites,
        );
        let (width, height) = (320u32, 240u32);
        let eye = Vec3::new(0.0, 0.0, edge * 3.0);
        let view = Mat4::look_at(eye, Vec3::new(0.0, 0.0, 0.0), Vec3::new(0.0, 1.0, 0.0));
        let projection = Mat4::perspective(
            60f32.to_radians(),
            width as f32 / height as f32,
            edge * 0.05,
            edge * 100.0,
        );
        let mut target = Framebuffer::new(width, height);
        target.clear([200, 180, 140, 255]);
        let stats = raster::draw_sprites(
            &mut target,
            projection.multiply(view),
            &sprites,
            &world.images,
        );
        println!(
            "frame {frame}: {stats:?}, covered {:.4}",
            target.covered_fraction()
        );
        if let Ok(directory) = std::env::var("MERCS_RENDER_OUT") {
            let _ = std::fs::create_dir_all(&directory);
            let png = mercs_render::png::encode_rgba(width, height, &target.colour);
            let path = std::path::Path::new(&directory).join(format!("laser-frame-{frame}.png"));
            std::fs::write(&path, png).expect("write the image");
            println!("wrote {}", path.display());
        }
    }
}

/// **The death explosion is an animated card**, not a still: effect 13's
/// model is one textured class-`0x7000` face on identifier 332, whose set is
/// 32 frames, and the draw now shows the frame the clock is on. It drew its
/// first frame — a small flash between a wreck's feet — for its whole life.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn the_death_explosion_card_plays_its_set() {
    let bytes = archive();
    let library = library(&bytes);
    let models = effect_models::assemble(&bytes, &library);
    let resources = assembly::bwd_resources(&bytes);
    let closure = assembly::closure_of(&resources, "iva1scn1");
    let world = mercs_app::world::assemble(&bytes, &closure);
    let bound = effect_models::bind(&models, &world.bindings, &world.image_index);

    let mut pool = library.pool();
    let at = Vector3 {
        x: 0.0,
        y: 0.0,
        z: 0.0,
    };
    assert!(matches!(
        pool.spawn(13, at, None),
        mercs_sim::effects::SpawnOutcome::Created(_)
    ));
    let (slot, _) = pool.live_slots().next().expect("the death explosion");
    let model = bound.slot(slot).expect("its model");
    let animated: Vec<_> = bound.face_frames[model].iter().flatten().collect();
    println!(
        "death card: {} faces, animated {:?}",
        bound.faces[model].len(),
        animated
            .iter()
            .map(|face| (face.registry_id, face.frames.len()))
            .collect::<Vec<_>>()
    );
    assert!(
        animated
            .iter()
            .any(|face| face.registry_id == 332 && face.frames.len() == 32),
        "a 32-frame card on identifier 332"
    );

    let mut animation = effect_models::EffectAnimation::new(&world.registry, &bound);
    let draw = |animation: &effect_models::EffectAnimation| {
        let (mut faces, mut sprites) = (Vec::new(), Vec::new());
        bound.push_instance(
            model,
            Vec3::new(0.0, 0.0, 0.0),
            Some(animation.clock()),
            &mut faces,
            &mut sprites,
        );
        faces
            .iter()
            .find(|face| face.corners >= 3)
            .map(|face| face.image)
    };
    animation.update(&pool, &bound, 10_000);
    let first = draw(&animation);
    animation.update(&pool, &bound, 10_000 + 16 * 10);
    let later = draw(&animation);
    assert!(first.is_some() && later.is_some());
    assert_ne!(first, later, "ten periods on, another frame");
}

/// **The death explosion's two slots are the only explosion cards**, on
/// every scene: the rule that turns a card to the camera (ADR 0039) is
/// chosen by what the model is, and this pins what that choice reaches, so
/// a data change cannot quietly widen it.
///
/// The near miss is the muzzle flash, effect 23: seven of its models are one
/// animated card with no tags, too. Each plays a two-frame identifier of its
/// own while its slot's `XPLO` names another, and that is what keeps it out.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn only_the_death_explosion_draws_an_explosion_card() {
    use std::collections::BTreeSet;
    let bytes = archive();
    let library = library(&bytes);
    let models = effect_models::assemble(&bytes, &library);
    let resources = assembly::bwd_resources(&bytes);
    let scenes = assembly::mission_scenes(&resources);
    assert!(scenes.len() > 100, "{} scenes", scenes.len());
    let death: BTreeSet<usize> = library
        .slots
        .iter()
        .enumerate()
        .filter(|(_, slot)| slot.effect_index == 13)
        .map(|(slot, _)| slot)
        .collect();
    assert_eq!(death.len(), 2, "effect 13 binds two slots");
    let mut single_cards = BTreeSet::new();
    for scene in &scenes {
        let closure = assembly::closure_of(&resources, scene);
        let world = mercs_app::world::assemble(&bytes, &closure);
        let bound = effect_models::bind(&models, &world.bindings, &world.image_index);
        let cards: BTreeSet<usize> = bound
            .explosion_cards
            .iter()
            .enumerate()
            .filter_map(|(slot, card)| card.map(|_| slot))
            .collect();
        assert_eq!(cards, death, "{scene}: the explosion cards");
        for slot in &death {
            let normal = bound.explosion_cards[*slot].expect("a card");
            assert_eq!(normal, Vec3::new(0.0, 0.0, -1.0), "{scene}: drawn down -Z");
        }
        // The near miss, counted so the reason it misses stays true.
        for (slot, model) in bound.slots.iter().enumerate() {
            let Some(model) = *model else { continue };
            if bound.faces[model].len() == 1
                && bound.sprites[model].is_empty()
                && bound.face_frames[model][0].is_some()
            {
                single_cards.insert((library.slots[slot].effect_index, slot));
            }
        }
    }
    let muzzle: Vec<_> = single_cards
        .iter()
        .filter(|(index, _)| *index != 13)
        .collect();
    println!(
        "{} scenes; single animated cards: {} death, {} else {muzzle:?}",
        scenes.len(),
        single_cards.len() - muzzle.len(),
        muzzle.len()
    );
    assert!(
        muzzle.iter().all(|(index, _)| *index == 23) && muzzle.len() == 7,
        "the muzzle flash's seven single cards are the only near miss"
    );
}

/// **Seen from the side, the fixed card draws nothing and the turned one
/// draws the explosion** (ADR 0039). Effect 13 at the origin of `iva1scn1`,
/// eight frames into its set, from in front, behind, the side and straight
/// above, with the renderer's back-face test on as the client runs it.
///
/// Under the rule every view covers much the same share of the frame, the
/// card always square to the eye at one distance. Under Classic the card is
/// drawn from one side only, edge-on from the side, and culled from behind.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn the_death_explosion_faces_the_camera_from_every_side() {
    let bytes = archive();
    let library = library(&bytes);
    let models = effect_models::assemble(&bytes, &library);
    let resources = assembly::bwd_resources(&bytes);
    let closure = assembly::closure_of(&resources, "iva1scn1");
    let world = mercs_app::world::assemble(&bytes, &closure);
    let bound = effect_models::bind(&models, &world.bindings, &world.image_index);

    let mut pool = library.pool();
    let at = Vector3 {
        x: 0.0,
        y: 0.0,
        z: 0.0,
    };
    assert!(matches!(
        pool.spawn(13, at, None),
        mercs_sim::effects::SpawnOutcome::Created(_)
    ));
    let (slot, effect) = pool.live_slots().next().expect("the death explosion");
    let model = bound.slot(slot).expect("its model");
    let mut animation = effect_models::EffectAnimation::new(&world.registry, &bound);
    animation.update(&pool, &bound, 10_000);
    animation.update(&pool, &bound, 10_000 + 16 * 8);

    let position = Vec3::new(0.0, 0.0, 0.0);
    let size = bound.radii[model];
    let distance = size * 3.0;
    let (width, height) = (320u32, 240u32);
    let clear = [16, 16, 24, 255];
    let draw = |eye: Vec3, faces_eye: bool| {
        let orientation = bound.instance_orientation(
            slot,
            position,
            effect.orientation,
            faces_eye.then_some(eye),
        );
        let (mut faces, mut sprites) = (Vec::new(), Vec::new());
        bound.push_placed(
            model,
            position,
            &orientation,
            Some(animation.clock()),
            &mut faces,
            &mut sprites,
        );
        let up = if eye.x == 0.0 && eye.z == 0.0 {
            Vec3::new(0.0, 0.0, -1.0)
        } else {
            Vec3::new(0.0, 1.0, 0.0)
        };
        let view = Mat4::look_at(eye, position, up);
        let projection = Mat4::perspective(
            60f32.to_radians(),
            width as f32 / height as f32,
            size * 0.05,
            size * 100.0,
        );
        let mut frame = Framebuffer::new(width, height);
        frame.clear(clear);
        raster::draw_faces_reach(
            &mut frame,
            projection.multiply(view),
            &faces,
            raster::Lighting::default(),
            &world.images,
            mercs_render::texture::SkyAnimation::STILL,
            raster::Reach {
                eye: Some(eye),
                ..raster::Reach::UNBOUNDED
            },
        );
        let painted = frame.colour.iter().filter(|c| **c != clear).count();
        (painted, frame)
    };

    let views = [
        ("front", Vec3::new(0.0, 0.0, -distance)),
        ("back", Vec3::new(0.0, 0.0, distance)),
        ("side", Vec3::new(distance, 0.0, 0.0)),
        ("above", Vec3::new(0.0, distance, 0.0)),
    ];
    let mut turned = Vec::new();
    for (name, eye) in views {
        let (fixed, _) = draw(eye, false);
        let (facing, frame) = draw(eye, true);
        println!("{name}: fixed {fixed} pixels, facing {facing}");
        turned.push(facing);
        if let Ok(directory) = std::env::var("MERCS_RENDER_OUT") {
            let _ = std::fs::create_dir_all(&directory);
            let png = mercs_render::png::encode_rgba(width, height, &frame.colour);
            let path = std::path::Path::new(&directory).join(format!("death-card-{name}.png"));
            std::fs::write(&path, png).expect("write the image");
        }
        if name == "front" {
            assert!(fixed > 0, "the drawn side, as authored");
        } else {
            assert_eq!(fixed, 0, "{name}: Classic draws nothing");
        }
    }
    let least = *turned.iter().min().unwrap();
    let most = *turned.iter().max().unwrap();
    assert!(
        least as f32 > 0.02 * (width * height) as f32,
        "the turned card covers too little: {turned:?}"
    );
    assert!(
        (most - least) as f32 <= 0.05 * most as f32,
        "the turned card should read alike from every side: {turned:?}"
    );
}
