//! **What the resident world renderer has to carry**, census over every
//! mission scene (stream F, task F2 of `docs/PLAN_ENHANCED_WORLD_AND_VR.md`).
//!
//! The device draws a mission's world faces and its backdrop from meshes it
//! holds (`mercs-client`'s `resident_world`), and every face it takes has to
//! be drawn the way the stage would. What that takes depends on what the
//! faces carry, so the counts are measured, not assumed, and pinned:
//!
//! - **a depth offset** (`Face::depth_offset_steps`): the floor's alone, which
//!   is not one of these faces, so the device needs the offset for the floor
//!   and for nothing in the world's or the backdrop's lists;
//! - **an outline**: none at load; the image enhancement view adds them per
//!   frame, and the resident path stands aside in that view;
//! - **the animated sky channel**: the backdrop's cloud sheet, and any world
//!   face that names it;
//! - **a translucent image** (`Texture::carries_alpha`), whose `v` the stage
//!   rebases on the polygon the near plane leaves;
//! - **the most corners a face has**, which bounds the device's per-face
//!   loop.
//!
//! MERCS_PRJ=".../MW2.PRJ" cargo test -p mercs-app --release --test integration resident_world_census:: -- --ignored --nocapture

use crate::common::archive;
use mercs_app::world;
use mercs_assets::mission_runtime as assembly;
use mercs_render::raster::Face;
use mercs_render::texture::{ANIMATED_SKY_CHANNEL, Texture};

/// One list's counts.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
struct Counts {
    faces: usize,
    offset: usize,
    outlined: usize,
    sky_channel: usize,
    translucent: usize,
    most_corners: usize,
    /// Textured faces of four corners or more whose texels are not one
    /// affine map of their corners: a corner past the third lies more than
    /// a quarter of a texel from where the first three put it.
    non_affine: usize,
}

impl Counts {
    fn of(faces: &[Face], images: &[Texture]) -> Self {
        let mut counts = Self::default();
        for face in faces {
            counts.faces += 1;
            counts.offset += usize::from(face.depth_offset_steps != 0.0);
            counts.outlined += usize::from(face.outline.is_some());
            counts.sky_channel += usize::from(face.channel == ANIMATED_SKY_CHANNEL);
            let alpha = face
                .image
                .and_then(|index| images.get(index))
                .is_some_and(Texture::carries_alpha);
            counts.translucent += usize::from(alpha && face.channel != ANIMATED_SKY_CHANNEL);
            counts.most_corners = counts.most_corners.max(face.corners);
            counts.non_affine += usize::from(face.image.is_some() && !affine(face));
        }
        counts
    }

    fn add(&mut self, other: Self) {
        self.faces += other.faces;
        self.offset += other.offset;
        self.outlined += other.outlined;
        self.sky_channel += other.sky_channel;
        self.translucent += other.translucent;
        self.most_corners = self.most_corners.max(other.most_corners);
        self.non_affine += other.non_affine;
    }
}

/// Whether every corner past the third takes the texels the affine map
/// through the first three gives it, to a quarter of a texel.
fn affine(face: &Face) -> bool {
    let live = face.corners.min(face.positions.len());
    if live < 4 {
        return true;
    }
    let point = |i: usize| {
        let p = face.positions[i];
        [f64::from(p.x), f64::from(p.y), f64::from(p.z)]
    };
    let sub = |a: [f64; 3], b: [f64; 3]| [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
    let dot = |a: [f64; 3], b: [f64; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let (e1, e2) = (sub(point(1), point(0)), sub(point(2), point(0)));
    let (g11, g12, g22) = (dot(e1, e1), dot(e1, e2), dot(e2, e2));
    let determinant = g11 * g22 - g12 * g12;
    if determinant == 0.0 {
        return true;
    }
    (3..live).all(|k| {
        let d = sub(point(k), point(0));
        let (d1, d2) = (dot(e1, d), dot(e2, d));
        let s = (g22 * d1 - g12 * d2) / determinant;
        let t = (g11 * d2 - g12 * d1) / determinant;
        (0..2).all(|axis| {
            let texel = |i: usize| f64::from(face.texels[i][axis]);
            let expected = texel(0) + s * (texel(1) - texel(0)) + t * (texel(2) - texel(0));
            (expected - texel(k)).abs() <= 0.25
        })
    })
}

#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn what_the_resident_world_carries() {
    let bytes = archive();
    let resources = assembly::bwd_resources(&bytes);
    let scenes = assembly::mission_scenes(&resources);
    let (mut world_total, mut backdrop_total) = (Counts::default(), Counts::default());
    let mut sky_in_world = Vec::new();
    for scene_name in &scenes {
        let closure = assembly::closure_of(&resources, scene_name);
        let built = world::assemble(&bytes, &closure);
        let world_counts = Counts::of(&built.faces, &built.images);
        let backdrop_counts = Counts::of(&built.backdrop_faces, &built.images);
        println!("{scene_name}: world {world_counts:?}; backdrop {backdrop_counts:?}");
        if world_counts.sky_channel > 0 {
            sky_in_world.push(scene_name.clone());
        }
        world_total.add(world_counts);
        backdrop_total.add(backdrop_counts);
    }
    println!(
        "{} scenes; world {world_total:?}; backdrop {backdrop_total:?}; the sky channel in the world on {sky_in_world:?}",
        scenes.len()
    );
    // The control: the census saw a corpus, and both lists in it.
    assert!(scenes.len() > 100, "{} scenes", scenes.len());
    assert!(world_total.faces > 100_000 && backdrop_total.faces > 0);
    // What the device's path is built on.
    assert_eq!(world_total.offset, 0, "a world face with a depth offset");
    assert_eq!(
        backdrop_total.offset, 0,
        "a backdrop face with a depth offset"
    );
    assert_eq!(world_total.outlined + backdrop_total.outlined, 0);
    assert!(
        world_total.most_corners.max(backdrop_total.most_corners)
            <= mercs_render::raster::MAX_FACE_CORNERS
    );
}
