//! Draws an original world with its own images on it.
//!
//! **Ignored by default**; it needs an original archive.
//!
//! ```text
//! MERCS_PRJ=".../MW2.PRJ" MERCS_RENDER_OUT="out" \
//!   cargo test -p mercs-app --release --test integration render_textured_world:: -- --ignored --nocapture
//! ```
//!
//! The sibling `render_mission_world` asserts only that something was drawn,
//! because what it exists to settle is a frame and a frame is settled by eye.
//! This one has a different job and can be stricter, because "textured" has a
//! falsifiable meaning that "correctly oriented" does not.
//!
//! **The claim under test is that the image on a surface is the authored image
//! and not an artefact.** A texture path can fail in a way that still produces a
//! picture: a wrong channel binds every face to one image, a wrong normalisation
//! samples a single texel per face, a wrong wrap smears one edge across
//! everything, and an off-by-one in the interpolation produces coloured noise.
//! Each of those is caught by a measurement here rather than by looking:
//!
//! - **binding**: how many faces reached an image at all, and how many distinct
//!   images the world's faces reached. One image for a whole map is a channel
//!   fault;
//! - **difference**: the textured frame must disagree with the flat frame over
//!   most of what it covers, or the images are not reaching the fragments;
//! - **coherence**: horizontally adjacent covered pixels must usually agree.
//!   Sampling noise over a 256-entry colour table gives agreement in well under
//!   one percent of pairs; a real image, magnified across a screen, gives most.
//!   This is the assertion that separates "textured" from "noise", which is
//!   exactly the question that cannot be answered by asserting that pixels were
//!   written.
//!
//! **Coherence is measured on the eye view and not on the plan view**, and the
//! reason is worth stating because it looks like the measurement being moved
//! until it fits. A plan view of a map tens of kilometres across minifies every
//! surface enormously: one screen pixel spans many texels, so adjacent pixels
//! sample unrelated texels and a correct render scores as low as noise does. The
//! original addresses that with mip-mapping, which this rasteriser does not
//! implement and which is a device concern rather than a recovered one. The eye
//! view magnifies instead, which is where the noise question can actually be
//! asked.

use crate::common::archive;
use mercs_app::world;
use mercs_assets::mission_runtime as assembly;
use mercs_render::math::{Mat4, Vec3};
use mercs_render::raster::{self, Face, Framebuffer, Lighting, Triangle};
use mercs_render::texture::SkyAnimation;

const WIDTH: u32 = 900;
const HEIGHT: u32 = 900;

/// The one map whose spawns all stand over ground, plus two others so a result
/// cannot be an accident of one authored world.
const SCENES: [&str; 3] = ["bet3scn1", "gra3scn1", "lut4scn1"];

/// The environment parameters beside the archive, which is where the original
/// keeps them. See `mercs_app::environment`.
fn parameters() -> mercs_app::environment::Parameters {
    let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ is not set; point it at an archive");
    mercs_app::environment::read_beside(std::path::Path::new(&path))
}

fn write(name: &str, frame: &Framebuffer) {
    let Ok(directory) = std::env::var("MERCS_RENDER_OUT") else {
        println!("  (MERCS_RENDER_OUT is not set, so no image was written)");
        return;
    };
    std::fs::create_dir_all(&directory).expect("the output directory should be creatable");
    let path = std::path::Path::new(&directory).join(format!("{name}.png"));
    let png = mercs_render::png::encode_rgba(frame.width, frame.height, &frame.colour);
    std::fs::write(&path, png).expect("the image should be writable");
    println!("  wrote {}", path.display());
}

fn channel_distance(a: [u8; 4], b: [u8; 4]) -> f32 {
    (0..3)
        .map(|i| (f32::from(a[i]) - f32::from(b[i])).abs())
        .sum()
}

/// Mean colour distance between horizontally adjacent covered pixels, and
/// between covered pixels chosen far apart.
///
/// **The ratio of the two is the measurement, not either on its own**, and that
/// is deliberate. An absolute threshold on adjacency cannot distinguish a
/// correct render from a broken one, because it is a property of the *content*:
/// a rock face is high-frequency and a painted wall is not, and a threshold that
/// passes one fails the other. The ratio has no such dependence. Under a
/// sampler returning unrelated texels the two distances are drawn from the same
/// distribution and the ratio is one; under any real image, near pixels are more
/// alike than far ones and the ratio is well below it.
///
/// The far pairs are taken at a fixed stride coprime with the frame width, so
/// the measurement needs no random source and is identical run to run.
///
/// **`None` when there was nothing to measure**, rather than zero. A frame with
/// almost no coverage yields no far pair at all, and a zero returned for that
/// reads as "distant pixels are identical", which is the most damning value the
/// ratio can take. An instrument that reports its strongest result when it has no
/// data is worse than one that fails.
fn locality(frame: &Framebuffer) -> Option<(f32, f32)> {
    const FAR: usize = 617;
    let width = frame.width as usize;
    let mut near_sum = 0.0;
    let mut near_pairs = 0usize;
    for y in 0..frame.height as usize {
        for x in 1..width {
            let here = y * width + x;
            if frame.depth[here].is_finite() && frame.depth[here - 1].is_finite() {
                near_sum += channel_distance(frame.colour[here], frame.colour[here - 1]);
                near_pairs += 1;
            }
        }
    }
    let mut far_sum = 0.0;
    let mut far_pairs = 0usize;
    for here in 0..frame.colour.len() {
        let there = (here + FAR) % frame.colour.len();
        if frame.depth[here].is_finite() && frame.depth[there].is_finite() {
            far_sum += channel_distance(frame.colour[here], frame.colour[there]);
            far_pairs += 1;
        }
    }
    if near_pairs == 0 || far_pairs == 0 {
        return None;
    }
    Some((near_sum / near_pairs as f32, far_sum / far_pairs as f32))
}

/// Fraction of covered pixels where two frames disagree.
fn disagreement(a: &Framebuffer, b: &Framebuffer) -> f32 {
    let mut covered = 0usize;
    let mut differing = 0usize;
    for i in 0..a.colour.len() {
        if a.depth[i].is_finite() || b.depth[i].is_finite() {
            covered += 1;
            if a.colour[i] != b.colour[i] {
                differing += 1;
            }
        }
    }
    if covered == 0 {
        return 0.0;
    }
    differing as f32 / covered as f32
}

fn bounds(triangles: &[Triangle]) -> ([f32; 3], [f32; 3]) {
    let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
    for triangle in triangles {
        for p in triangle.positions {
            for (i, c) in [p.x, p.y, p.z].into_iter().enumerate() {
                lo[i] = lo[i].min(c);
                hi[i] = hi[i].max(c);
            }
        }
    }
    (lo, hi)
}

fn plan_camera(lo: [f32; 3], hi: [f32; 3]) -> Mat4 {
    let centre = Vec3::new(
        (lo[0] + hi[0]) * 0.5,
        (lo[1] + hi[1]) * 0.5,
        (lo[2] + hi[2]) * 0.5,
    );
    let span = (hi[0] - lo[0]).max(hi[2] - lo[2]).max(1.0);
    let eye = Vec3::new(centre.x, hi[1] + span, centre.z);
    let view = Mat4::look_at(eye, centre, Vec3::new(0.0, 0.0, 1.0));
    let projection = Mat4::perspective(60f32.to_radians(), 1.0, span * 0.01, span * 4.0);
    projection.multiply(view)
}

/// A camera standing on the world at roughly a Mech's eye height, looking
/// across it.
///
/// A Mech is about 1,150 units tall, so 900 is a pilot's view. The point is not
/// the composition: it is that at this distance a surface's image is magnified
/// rather than minified, which is the regime where "image or noise" is a
/// question with an answer.
///
/// **It stands at the median of the geometry, not the middle of the bounding
/// box.** A world is a set of placed models and several are two clumps with
/// nothing between them: `gra3scn1` puts 983 of its 1,188 triangles in one place
/// and 205 a hundred and eighty kilometres away, so the box's midpoint is empty
/// sky and a camera there frames a sliver of each end. The median is inside the
/// larger clump by construction. This was written against the box centre and the
/// include transform is what exposed it — before it, every include stood at the
/// origin and the midpoint happened to be where the geometry was.
fn eye_camera(triangles: &[Triangle], lo: [f32; 3], hi: [f32; 3]) -> Mat4 {
    let median = |axis: usize| -> f32 {
        let mut values: Vec<f32> = triangles
            .iter()
            .map(|t| {
                t.positions
                    .iter()
                    .map(|p| [p.x, p.y, p.z][axis])
                    .sum::<f32>()
                    / 3.0
            })
            .collect();
        if values.is_empty() {
            return (lo[axis] + hi[axis]) * 0.5;
        }
        values.sort_by(f32::total_cmp);
        values[values.len() / 2]
    };
    let (eye_x, eye_z) = (median(0), median(2));
    let eye = Vec3::new(eye_x, lo[1] + 900.0, eye_z);
    let target = Vec3::new(eye_x, lo[1] + 900.0, hi[2]);
    let view = Mat4::look_at(eye, target, Vec3::new(0.0, 1.0, 0.0));
    let span = (hi[0] - lo[0]).max(hi[2] - lo[2]).max(1.0);
    let projection = Mat4::perspective(60f32.to_radians(), 1.0, 50.0, span * 4.0);
    projection.multiply(view)
}

/// The same faces with every image binding removed, so the flat comparison is a
/// comparison of shading and nothing else.
fn unbound(faces: &[Face]) -> Vec<Face> {
    faces
        .iter()
        .map(|face| Face {
            image: None,
            ..*face
        })
        .collect()
}

#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn an_original_world_draws_with_its_own_images() {
    let bytes = archive();
    let resources = assembly::bwd_resources(&bytes);

    for scene in SCENES {
        println!("--- {scene}");
        let closure = assembly::closure_of(&resources, scene);
        let world = world::assemble(&bytes, &closure);
        assert!(!world.faces.is_empty(), "{scene}: no faces were assembled");

        let bound = world.faces.iter().filter(|f| f.image.is_some()).count();
        let mut distinct: Vec<usize> = world.faces.iter().filter_map(|f| f.image).collect();
        distinct.sort_unstable();
        distinct.dedup();
        println!(
            "  {} faces, {bound} bound to an image, {} distinct images used of {} resolved",
            world.faces.len(),
            distinct.len(),
            world.images.len()
        );
        for (reason, count) in &world.unbound_faces {
            println!("    unbound {reason:?}: {count}");
        }

        // A world whose faces reach one image, or none, is a channel fault
        // rather than a rendering one, and it would still produce a picture.
        assert!(
            bound * 4 > world.faces.len(),
            "{scene}: only {bound} of {} faces bound to an image, which is a \
             binding fault rather than a drawing one",
            world.faces.len()
        );
        assert!(
            distinct.len() > 4,
            "{scene}: the whole world reached {} distinct images",
            distinct.len()
        );

        let (lo, hi) = bounds(&world.triangles);
        let mut drew_flat = None;
        for (tag, mvp) in [
            ("plan", plan_camera(lo, hi)),
            ("eye", eye_camera(&world.triangles, lo, hi)),
        ] {
            let mut textured = Framebuffer::new(WIDTH, HEIGHT);
            textured.clear([10, 12, 16, 255]);
            let stats = raster::draw_faces(
                &mut textured,
                mvp,
                &world.faces,
                Lighting::default(),
                &world.images,
            );
            println!(
                "  {tag}: {stats:?}, coverage {:.4}",
                textured.covered_fraction()
            );
            assert!(stats.rasterised > 0, "{scene}: the {tag} view drew nothing");

            let mut flat = Framebuffer::new(WIDTH, HEIGHT);
            flat.clear([10, 12, 16, 255]);
            raster::draw_faces(
                &mut flat,
                mvp,
                &unbound(&world.faces),
                Lighting::default(),
                &world.images,
            );

            let differs = disagreement(&textured, &flat);
            let Some((near, far)) = locality(&textured) else {
                panic!(
                    "{scene} {tag}: too little of the frame is covered to measure locality, so the camera is not looking at the world"
                );
            };
            println!(
                "  {tag}: differs from flat on {differs:.3} of covered pixels; \
                 adjacent colour distance {near:.1} against {far:.1} far apart"
            );
            write(&format!("textured-world-{scene}-{tag}"), &textured);
            write(&format!("textured-world-{scene}-{tag}-flat"), &flat);

            assert!(
                differs > 0.5,
                "{scene} {tag}: the textured frame is {differs:.3} different from \
                 the flat one, so the images are not reaching the fragments"
            );
            if tag == "eye" {
                // Under a sampler returning unrelated texels the two distances
                // are drawn from one distribution and the ratio is 1. Half is a
                // long way from that and does not depend on how busy the
                // authored image happens to be.
                assert!(
                    near < far * 0.5,
                    "{scene}: adjacent pixels are {near:.1} apart against \
                     {far:.1} for distant ones, which is what sampling noise \
                     looks like rather than an image"
                );
                // The control in the other direction. A sampler stuck on one
                // texel per face would score *better* than this on locality and
                // would be wrong; what tells it apart is that it would produce
                // as few distinct colours as the flat frame does.
                let distinct = |frame: &Framebuffer| {
                    let mut seen: Vec<[u8; 4]> = frame
                        .depth
                        .iter()
                        .zip(frame.colour.iter())
                        .filter(|(d, _)| d.is_finite())
                        .map(|(_, c)| *c)
                        .collect();
                    seen.sort_unstable();
                    seen.dedup();
                    seen.len()
                };
                let (textured_colours, flat_colours) = (distinct(&textured), distinct(&flat));
                println!(
                    "  {tag}: {textured_colours} distinct colours against \
                     {flat_colours} flat"
                );
                assert!(
                    textured_colours > flat_colours * 4,
                    "{scene}: the textured frame holds {textured_colours} \
                     distinct colours against the flat frame's {flat_colours}, \
                     so each face is drawing close to a single texel"
                );
            }
            drew_flat = Some(flat);
        }
        assert!(drew_flat.is_some());
    }
}

/// **What the skydome actually is.** Its extent, its face count, and whether
/// its images resolve — the sky renders oddly and none of that is visible from
/// a frame.
#[cfg(feature = "instruments")]
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn what_the_skydome_is() {
    let bytes = archive();
    let resources = assembly::bwd_resources(&bytes);
    for scene in ["bet1scn1", "bet3scn1"] {
        let closure = assembly::closure_of(&resources, scene);
        let world = world::assemble(&bytes, &closure);
        let bound = world
            .backdrop_faces
            .iter()
            .filter(|f| f.image.is_some())
            .count();
        let corners: Vec<usize> = {
            let mut counts = vec![0usize; 5];
            for face in &world.backdrop_faces {
                if let Some(slot) = counts.get_mut(face.corners.min(4)) {
                    *slot += 1;
                }
            }
            counts
        };
        let mut low = [f32::MAX; 3];
        let mut high = [f32::MIN; 3];
        for face in &world.backdrop_faces {
            for corner in &face.positions[..face.corners] {
                for (axis, value) in [corner.x, corner.y, corner.z].into_iter().enumerate() {
                    low[axis] = low[axis].min(value);
                    high[axis] = high[axis].max(value);
                }
            }
        }
        let mut world_low = [f32::MAX; 3];
        let mut world_high = [f32::MIN; 3];
        for face in &world.faces {
            for corner in &face.positions[..face.corners] {
                for (axis, value) in [corner.x, corner.y, corner.z].into_iter().enumerate() {
                    world_low[axis] = world_low[axis].min(value);
                    world_high[axis] = world_high[axis].max(value);
                }
            }
        }
        println!("\n=== {scene}");
        println!(
            "  backdrop: {} faces, {bound} with an image, corner counts {corners:?}",
            world.backdrop_faces.len()
        );
        println!(
            "  backdrop spans x {:.0}..{:.0}  y {:.0}..{:.0}  z {:.0}..{:.0}",
            low[0], high[0], low[1], high[1], low[2], high[2]
        );
        println!(
            "  ground   spans x {:.0}..{:.0}  y {:.0}..{:.0}  z {:.0}..{:.0}",
            world_low[0], world_high[0], world_low[1], world_high[1], world_low[2], world_high[2]
        );
        for resource in &world.resources {
            if resource.backdrop {
                println!(
                    "  resource {} : {} placed, {} triangles",
                    resource.name, resource.placed, resource.triangles
                );
            }
        }
    }
}

/// What colour the horizon band fades to at its top edge.
#[cfg(feature = "instruments")]
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn what_colour_the_sky_is_above_the_band() {
    use mercs_render::texture;

    let bytes = archive();
    let resources = assembly::bwd_resources(&bytes);
    for scene in ["bet1scn1", "bet3scn1"] {
        let closure = assembly::closure_of(&resources, scene);
        let world = world::assemble(&bytes, &closure);
        let mut samples: Vec<[u8; 3]> = Vec::new();
        for face in &world.backdrop_faces {
            let Some(image) = face.image.and_then(|slot| world.images.get(slot)) else {
                continue;
            };
            let live = face.corners.min(4);
            // The two corners highest in world `y` are the band's top edge.
            let mut order: Vec<usize> = (0..live).collect();
            order.sort_by(|&a, &b| face.positions[b].y.total_cmp(&face.positions[a].y));
            let mut texels: Vec<[f32; 2]> = (0..live).map(|i| face.texels[i]).collect();
            texture::normalise_face(
                image,
                face.channel,
                texture::SkyAnimation::STILL,
                &mut texels,
            );
            for &corner in order.iter().take(2) {
                // A little inside the edge, so a border texel is not the answer.
                let pixel = image.sample_wrapped(texels[corner][0], texels[corner][1] + 0.02);
                samples.push([pixel[0], pixel[1], pixel[2]]);
            }
        }
        let count = samples.len().max(1);
        let mean = [0, 1, 2]
            .map(|c| (samples.iter().map(|s| u32::from(s[c])).sum::<u32>() / count as u32) as u8);
        let mut spread = [0u8; 3];
        for channel in 0..3 {
            let lo = samples.iter().map(|s| s[channel]).min().unwrap_or(0);
            let hi = samples.iter().map(|s| s[channel]).max().unwrap_or(0);
            spread[channel] = hi - lo;
        }
        println!(
            "{scene}: {} top-edge samples, mean {mean:?}, spread {spread:?}",
            samples.len()
        );
    }
}

/// Is the horizon band level, and does it close into a ring?
#[cfg(feature = "instruments")]
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn is_the_horizon_band_level() {
    let bytes = archive();
    let resources = assembly::bwd_resources(&bytes);
    let closure = assembly::closure_of(&resources, "bet1scn1");
    let world = world::assemble(&bytes, &closure);
    println!("{} backdrop faces", world.backdrop_faces.len());
    for (index, face) in world.backdrop_faces.iter().enumerate() {
        let live = &face.positions[..face.corners.min(4)];
        let lo = live.iter().map(|c| c.y).fold(f32::MAX, f32::min);
        let hi = live.iter().map(|c| c.y).fold(f32::MIN, f32::max);
        let bearings: Vec<i32> = live
            .iter()
            .map(|c| c.z.atan2(c.x).to_degrees() as i32)
            .collect();
        let radius: Vec<i32> = live
            .iter()
            .map(|c| (c.x * c.x + c.z * c.z).sqrt() as i32)
            .collect();
        println!("  f{index:<2} y {lo:>9.0}..{hi:<9.0} bearings {bearings:?} radii {radius:?}");
    }
}

/// Which backdrop faces actually reach pixels from inside the world.
///
/// `f2` is a flat quad at a constant height of 113,651 spanning two million
/// units — a ceiling, and the only thing in the scene that can cover the sky.
#[cfg(feature = "instruments")]
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn does_the_sky_ceiling_reach_pixels() {
    use mercs_render::math::{Mat4, Vec3};
    use mercs_render::raster::{Framebuffer, Lighting, draw_faces};

    let bytes = archive();
    let resources = assembly::bwd_resources(&bytes);
    let closure = assembly::closure_of(&resources, "bet1scn1");
    let world = world::assemble(&bytes, &closure);

    let eye = Vec3::new(65.0, 1500.0, 580.0);
    let projection = Mat4::perspective(60f32.to_radians(), 960.0 / 600.0, 135.0, 4_000_000.0);
    for (label, pitch) in [("level", 0.0_f32), ("up 20 deg", 20.0)] {
        let target = Vec3::new(
            eye.x,
            eye.y + pitch.to_radians().tan() * 1000.0,
            eye.z + 1000.0,
        );
        let view = Mat4::look_at(eye, target, Vec3::new(0.0, 1.0, 0.0));
        let mvp = projection.multiply(view);
        for (which, faces) in [
            ("all backdrop", world.backdrop_faces.clone()),
            ("ceiling f2 only", vec![world.backdrop_faces[2]]),
        ] {
            let mut frame = Framebuffer::new(960, 600);
            frame.clear([12, 16, 24, 255]);
            let stats = draw_faces(
                &mut frame,
                mvp,
                &faces,
                Lighting {
                    ambient: 1.0,
                    ..Lighting::default()
                },
                &world.images,
            );
            let colours: std::collections::HashSet<[u8; 3]> =
                frame.colour.iter().map(|p| [p[0], p[1], p[2]]).collect();
            let dark = frame
                .colour
                .iter()
                .filter(|p| u32::from(p[0]) + u32::from(p[1]) + u32::from(p[2]) < 40)
                .count();
            println!(
                "{label:<10} {which:<16} {stats:?} coverage {:.3}, {} colours, {:.1}% near-black",
                frame.covered_fraction(),
                colours.len(),
                100.0 * dark as f32 / frame.colour.len() as f32
            );
            write(
                &format!(
                    "sky-{}-{}",
                    label.replace(' ', "_"),
                    which.replace(' ', "_")
                ),
                &frame,
            );
        }
    }
}

/// What the alpha channel actually carries, per image.
#[cfg(feature = "instruments")]
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn what_alpha_means_across_the_image_set() {
    let bytes = archive();
    let resources = assembly::bwd_resources(&bytes);
    let closure = assembly::closure_of(&resources, "bet1scn1");
    let world = world::assemble(&bytes, &closure);

    let mut all_opaque = 0usize;
    let mut all_clear = 0usize;
    let mut mixed = Vec::new();
    let mut other = 0usize;
    for (index, image) in world.images.iter().enumerate() {
        let total = image.texels.len().max(1);
        let clear = image.texels.iter().filter(|t| t[3] == 0).count();
        let opaque = image.texels.iter().filter(|t| t[3] == 255).count();
        if opaque == total {
            all_opaque += 1;
        } else if clear == total {
            all_clear += 1;
        } else if clear + opaque == total {
            mixed.push((index, image.mode_word, 100.0 * clear as f32 / total as f32));
        } else {
            other += 1;
        }
    }
    mixed.sort_by(|a, b| b.2.total_cmp(&a.2));
    println!("{} images", world.images.len());
    println!("  fully opaque: {all_opaque}");
    println!("  fully clear:  {all_clear}");
    println!("  mixed (a pure key): {}", mixed.len());
    println!("  partial alpha: {other}");
    for (index, mode, percent) in mixed.iter().take(10) {
        println!("    image {index} mode {mode}: {percent:.1}% clear");
    }
    let modes: std::collections::BTreeMap<u16, usize> =
        world.images.iter().fold(Default::default(), |mut m, i| {
            *m.entry(i.mode_word).or_insert(0) += 1;
            m
        });
    println!("  mode words: {modes:?}");
}

/// **Does the sky hold still when the camera only turns?**
///
/// A backdrop is a picture of somewhere far away, and the camera here does not
/// move — it pivots on its own eye point. So a fixed *world* direction must show
/// the same colour at every heading. Anything that changes is the backdrop being
/// transformed by something other than the view, which is what the owner's
/// report — "it suddenly scrolls by quickly if the player turns" — described.
///
/// **The measurement is a ray, not a picture**, because a picture of a panorama
/// legitimately changes as you turn and the eye cannot subtract that. A fixed
/// bearing and elevation cannot: whatever is out there is out there.
///
/// **Two layer sets, because the backdrop is two different things.** The
/// panorama ring is a wall the camera looks at roughly square on; the cloud
/// sheet is a flat ceiling seen at a grazing angle, so one screen pixel of it
/// spans a great many texels. The original reduces that with mip-mapping and
/// this rasteriser point-samples it — a labelled divergence in
/// `mercs_render::texture` — so the ceiling *does* shimmer as the camera turns
/// and no amount of fixing the texel path will stop it. Measuring the ring on
/// its own is what keeps this test able to say which of the two moved.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn does_the_sky_hold_still_when_the_camera_only_turns() {
    let bytes = archive();
    let resources = assembly::bwd_resources(&bytes);
    let parameters = parameters();
    for scene in ["bet1scn1", "bet3scn1"] {
        let closure = assembly::closure_of(&resources, scene);
        let world = world::assemble(&bytes, &closure);
        // Against the mission's own background, because the layers composite
        // onto it and a frame cleared to anything else is a different picture.
        let background = mercs_app::environment::background_for(&parameters, scene);
        let eye = Vec3::new(0.0, 1_500.0, 0.0);
        let projection = Mat4::perspective(
            60f32.to_radians(),
            WIDTH as f32 / HEIGHT as f32,
            135.0,
            4_000_000.0,
        );

        // Fixed world directions, out where only the backdrop lives. The
        // elevations reach well above the horizon band because that is where the
        // report points: "if the player turns **or looks up at it**".
        let rays: Vec<Vec3> = (0..36)
            .flat_map(|bearing| {
                (0..13).map(move |step| {
                    let theta = (bearing as f32 * 10.0).to_radians();
                    let elevation = (step as f32 * 5.0 - 5.0).to_radians();
                    let horizontal = elevation.cos();
                    Vec3::new(
                        theta.sin() * horizontal,
                        elevation.sin(),
                        theta.cos() * horizontal,
                    )
                })
            })
            .collect();

        let ceiling = mercs_render::texture::ANIMATED_SKY_CHANNEL;
        let ring: Vec<raster::Face> = world
            .backdrop_faces
            .iter()
            .filter(|face| face.channel != ceiling)
            .copied()
            .collect();

        for (label, faces, lurch_percent) in [
            // The layer the report was about, and the one both fixes were in.
            ("ring only", &ring, 5usize),
            // The whole stack, whose residual is the ceiling's own aliasing.
            ("whole backdrop", &world.backdrop_faces, 5),
        ] {
            // Every ray's colour, at every camera orientation it is visible
            // from. The camera pivots on its own eye and never translates, so a
            // backdrop owes every one of these the same answer.
            let mut readings: Vec<Vec<[u8; 3]>> = vec![Vec::new(); rays.len()];
            for yaw_step in 0..36 {
                for pitch_step in 0..5 {
                    let yaw = (yaw_step as f32 * 10.0).to_radians();
                    let pitch = (pitch_step as f32 * 10.0 - 10.0).to_radians();
                    let target = Vec3::new(
                        eye.x + yaw.sin() * pitch.cos() * 1000.0,
                        eye.y + pitch.sin() * 1000.0,
                        eye.z + yaw.cos() * pitch.cos() * 1000.0,
                    );
                    let view = Mat4::look_at(eye, target, Vec3::new(0.0, 1.0, 0.0));
                    let mvp = projection.multiply(view);
                    let mut frame = Framebuffer::new(WIDTH, HEIGHT);
                    frame.clear(background);
                    raster::draw_faces(
                        &mut frame,
                        mvp,
                        faces,
                        Lighting {
                            ambient: 1.0,
                            ..Lighting::default()
                        },
                        &world.images,
                    );
                    for (index, ray) in rays.iter().enumerate() {
                        let far = Vec3::new(
                            eye.x + ray.x * 1_000_000.0,
                            eye.y + ray.y * 1_000_000.0,
                            eye.z + ray.z * 1_000_000.0,
                        );
                        let Some(pixel) = sample(&frame, mvp, far) else {
                            continue;
                        };
                        readings[index].push(pixel);
                    }
                }
            }

            // The spread of one ray is the largest channel gap between any two
            // orientations that saw it. A backdrop that holds still scores near
            // zero on every ray; one whose texture slides scores the height of
            // its own contrast.
            let mut spreads: Vec<u16> = Vec::new();
            for reading in &readings {
                if reading.len() < 2 {
                    continue;
                }
                let mut worst = 0u16;
                for channel in 0..3 {
                    let lo = reading.iter().map(|c| c[channel]).min().unwrap_or(0);
                    let hi = reading.iter().map(|c| c[channel]).max().unwrap_or(0);
                    worst = worst.max(u16::from(hi - lo));
                }
                spreads.push(worst);
            }
            spreads.sort_unstable();
            let median = spreads.get(spreads.len() / 2).copied().unwrap_or(0);
            let mean =
                spreads.iter().map(|s| u32::from(*s)).sum::<u32>() / spreads.len().max(1) as u32;
            let steady = spreads.iter().filter(|s| **s <= 8).count();
            // **The fault's own signature, separately from the sampler's.** A
            // sliding texture moves a ray across its image and produces gaps the
            // size of the image's contrast; a nearest sampler landing one texel
            // over produces a gap the size of one step of a gradient. Counting
            // the large ones is what distinguishes them, and it is the statistic
            // that does not move when a correct change makes more rays jitter a
            // little.
            let lurching = spreads.iter().filter(|s| **s > 32).count();
            let total = spreads.len();
            let worst = spreads.last().copied().unwrap_or(0);
            println!(
                "{scene} {label}: {total} rays from 2+ orientations; mean {mean}, \
                 median {median}, worst {worst}, steady (<=8) {steady}, \
                 lurching (>32) {lurching}"
            );

            // **What each threshold is for**, because three statistics over one
            // sample is two too many unless they are measuring different things:
            //
            // ```text
            //                                        mean  median  lurching
            //   the rectangle clip before the          39      27     most
            //     normalisation, and the sky
            //     rebased like ordinary geometry
            //   + the clip split at the boundary       18       0
            //   + the sky channel on its own path       2       0
            //   + blending over the mission's sky   3 / 4       0    5 / 9
            // ```
            //
            // The last row is two figures because the layers are measured
            // separately from here: the ring alone, then the whole stack. The
            // **median is the strongest of the three** — more than half of every
            // ray is bit-identical across all 180 orientations, where the fault
            // put the median at 27 — and it is the one a sliding texture cannot
            // pass. `lurching` bounds the tail the median cannot see. `steady` is
            // reported and not asserted: it counts rays that moved *at all*, and
            // a nearest sampler makes that a property of the image's own
            // gradient rather than of the transform.
            assert_eq!(
                median, 0,
                "{scene} {label}: the median ray moved, so most of the backdrop \
                 is being transformed by something other than the view"
            );
            assert!(
                mean <= 8,
                "{scene} {label}: a fixed world direction changed by {mean} on \
                 average as the camera turned"
            );
            assert!(
                lurching * 100 <= total * lurch_percent,
                "{scene} {label}: {lurching} of {total} rays swung by more than a \
                 third of a channel, against {lurch_percent}% allowed"
            );
        }
    }
}

/// The colour at a world point's screen position, or `None` if it is behind the
/// camera, off the frame, or landed on a pixel nothing drew.
fn sample(frame: &Framebuffer, mvp: Mat4, point: Vec3) -> Option<[u8; 3]> {
    let clip = mvp.transform_point(point);
    if clip[3] <= 0.0 || clip[2] + clip[3] <= 0.0 {
        return None;
    }
    let x = ((clip[0] / clip[3]) * 0.5 + 0.5) * frame.width as f32;
    let y = (1.0 - ((clip[1] / clip[3]) * 0.5 + 0.5)) * frame.height as f32;
    // A margin, so a ray never reads the framebuffer's own edge row.
    let margin = 8.0;
    if x < margin
        || y < margin
        || x >= frame.width as f32 - margin
        || y >= frame.height as f32 - margin
    {
        return None;
    }
    let index = (y as usize) * frame.width as usize + (x as usize);
    if !frame.depth[index].is_finite() {
        return None;
    }
    let pixel = frame.colour[index];
    Some([pixel[0], pixel[1], pixel[2]])
}

/// **What each backdrop face binds**, by channel rather than by picture.
///
/// The recovered normalisation has two paths and the archive chooses between
/// them per image, so which path the sky takes is a fact about the data and not
/// a rendering decision. `docs/formats/poly.md` additionally names **channel
/// `0x8C` as an animated sky channel** with its own treatment, so whether any
/// backdrop face names it is worth knowing before anything is built on the
/// assumption that the sky is ordinary textured geometry.
#[cfg(feature = "instruments")]
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn what_channel_the_backdrop_faces_name() {
    use mercs_assets::{face_images, mesh, scene};
    use mercs_formats::{bwd, bwd_scene, poly, prj_directory};

    let bytes = archive();
    let resources = assembly::bwd_resources(&bytes);
    for scene_name in ["bet1scn1", "bet3scn1"] {
        let closure = assembly::closure_of(&resources, scene_name);
        let world = world::assemble(&bytes, &closure);
        let backdrops: Vec<&str> = world
            .resources
            .iter()
            .filter(|r| r.backdrop)
            .map(|r| r.name.as_str())
            .collect();
        println!("\n=== {scene_name}: backdrop resources {backdrops:?}");

        let registry = face_images::registry_from_closure(&closure);
        let bindings = face_images::bind(&bytes, &registry);
        let poly_group = prj_directory::parse_group(&bytes, "POLY").expect("POLY group");
        let poly_by_id: std::collections::HashMap<u16, _> =
            poly_group.resources.iter().map(|e| (e.id, e)).collect();

        for (name, content) in &closure {
            if !backdrops.contains(&name.as_str()) {
                continue;
            }
            let Ok(file) = bwd::parse(content) else {
                continue;
            };
            let Ok(chunks) = bwd_scene::scene_chunks(content, &file) else {
                continue;
            };
            let resolved = bwd_scene::resolve(&chunks, bwd_scene::PLACEMENT_ROTATION_ORDER);
            let assembled = scene::assemble(&resolved, world::SCENE_BASIS, |id| {
                let key = u16::try_from(id).ok()?;
                let entry = poly_by_id.get(&key)?;
                let content = prj_directory::resource_content(&bytes, entry).ok()?;
                let resource = poly::parse(content).ok()?;
                Some(mesh::build(&resource, world::SCENE_BASIS))
            });
            for instance in &assembled.instances {
                for (index, face) in instance.faces.iter().enumerate() {
                    let mut low = f32::MAX;
                    let mut high = f32::MIN;
                    let mut v_low = f32::MAX;
                    let mut v_high = f32::MIN;
                    let mut u_low = f32::MAX;
                    let mut u_high = f32::MIN;
                    for slot in face.live_indices() {
                        let Some(vertex) = instance.vertices.get(*slot as usize) else {
                            continue;
                        };
                        low = low.min(vertex.y);
                        high = high.max(vertex.y);
                        v_low = v_low.min(f32::from(vertex.texel_v));
                        v_high = v_high.max(f32::from(vertex.texel_v));
                        u_low = u_low.min(f32::from(vertex.texel_u));
                        u_high = u_high.max(f32::from(vertex.texel_u));
                    }
                    let bound = bindings.resolve(face.surface_word);
                    let described = match bound {
                        Ok(slot) => bindings
                            .images()
                            .get(slot)
                            .map(|b| {
                                format!(
                                    "image {slot} mode {:?} {}x{}",
                                    b.decoded.mode_word,
                                    b.decoded.image.width,
                                    b.decoded.image.height
                                )
                            })
                            .unwrap_or_else(|| format!("slot {slot} out of range")),
                        Err(reason) => format!("unbound: {reason:?}"),
                    };
                    println!(
                        "  f{index:<2} word {:#06x} class {:?} channel {:#05x} \
                         y {low:>9.0}..{high:<9.0} u {u_low:>6.0}..{u_high:<6.0} \
                         v {v_low:>6.0}..{v_high:<6.0}  {described}",
                        face.surface_word, face.class, face.biased_channel
                    );
                }
            }
        }
    }
}

/// **A contact sheet of the sky**, because the fault it exists for is a visual
/// one and the ray measurement above cannot be looked at.
///
/// Backdrop only, at the orientations the report names: level and pitched up,
/// at two headings a quarter turn apart. Two frames a quarter turn apart show
/// different parts of a panorama, so what to compare is not the pictures but
/// whether the band sits at the same height and the ceiling texture is the same
/// size in each.
#[cfg(feature = "instruments")]
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn draw_the_sky_from_several_orientations() {
    let bytes = archive();
    let resources = assembly::bwd_resources(&bytes);
    let closure = assembly::closure_of(&resources, "bet1scn1");
    let world = world::assemble(&bytes, &closure);
    // **Against the mission's own background**, because the backdrop is a stack
    // of alpha-faded layers in front of one and a frame cleared to anything else
    // is a picture of a different thing. See `mercs_app::environment`.
    let background = mercs_app::environment::background_for(&parameters(), "bet1scn1");
    println!("  background {background:?}");
    let eye = Vec3::new(0.0, 1_500.0, 0.0);
    let projection = Mat4::perspective(
        60f32.to_radians(),
        WIDTH as f32 / HEIGHT as f32,
        135.0,
        4_000_000.0,
    );
    for (heading, pitch) in [(0.0_f32, 0.0_f32), (0.0, 25.0), (90.0, 0.0), (90.0, 25.0)] {
        let yaw = heading.to_radians();
        let tilt = pitch.to_radians();
        let target = Vec3::new(
            eye.x + yaw.sin() * tilt.cos() * 1000.0,
            eye.y + tilt.sin() * 1000.0,
            eye.z + yaw.cos() * tilt.cos() * 1000.0,
        );
        let mvp = projection.multiply(Mat4::look_at(eye, target, Vec3::new(0.0, 1.0, 0.0)));
        let mut frame = Framebuffer::new(WIDTH, HEIGHT);
        frame.clear(background);
        let stats = raster::draw_faces(
            &mut frame,
            mvp,
            &world.backdrop_faces,
            Lighting {
                ambient: 1.0,
                ..Lighting::default()
            },
            &world.images,
        );
        println!(
            "  heading {heading:.0} pitch {pitch:.0}: {stats:?}, coverage {:.4}",
            frame.covered_fraction()
        );
        write(&format!("sky-h{heading:.0}-p{pitch:.0}"), &frame);
    }
}

/// **What the cloud sheet's own image holds where it is transparent.**
///
/// The gaps in the ceiling draw the clear colour, and the question that decides
/// what belongs behind them is whether the image is a *cutout* — a shape with
/// nothing outside it — or an *alpha ramp* over a picture that continues under
/// its own transparency. The two want opposite things from the renderer and the
/// image can be asked directly.
#[cfg(feature = "instruments")]
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn what_the_sky_images_hold_under_their_own_alpha() {
    let bytes = archive();
    let resources = assembly::bwd_resources(&bytes);
    let closure = assembly::closure_of(&resources, "bet1scn1");
    let world = world::assemble(&bytes, &closure);

    // Every image the backdrop actually binds, so this is about the sky and not
    // about the corpus.
    let mut slots: Vec<usize> = world
        .backdrop_faces
        .iter()
        .filter_map(|face| face.image)
        .collect();
    slots.sort_unstable();
    slots.dedup();

    for slot in slots {
        let Some(image) = world.images.get(slot) else {
            continue;
        };
        let total = image.texels.len().max(1);
        let mut buckets = [0usize; 5];
        let mut clear_rgb = [0u64; 3];
        let mut clear_count = 0u64;
        let mut opaque_rgb = [0u64; 3];
        let mut opaque_count = 0u64;
        for texel in &image.texels {
            let bucket = usize::from(texel[3]) * 5 / 256;
            buckets[bucket.min(4)] += 1;
            if texel[3] == 0 {
                for channel in 0..3 {
                    clear_rgb[channel] += u64::from(texel[channel]);
                }
                clear_count += 1;
            } else if texel[3] == 255 {
                for channel in 0..3 {
                    opaque_rgb[channel] += u64::from(texel[channel]);
                }
                opaque_count += 1;
            }
        }
        let mean = |sum: [u64; 3], count: u64| -> [u8; 3] {
            let n = count.max(1);
            [0, 1, 2].map(|c| (sum[c] / n) as u8)
        };
        // How many *distinct* colours hide under alpha zero. A cutout's
        // transparent region is one colour repeated; a picture's is not.
        let under: std::collections::HashSet<[u8; 3]> = image
            .texels
            .iter()
            .filter(|t| t[3] == 0)
            .map(|t| [t[0], t[1], t[2]])
            .collect();
        println!(
            "image {slot:>3} mode {} {}x{}: alpha buckets {buckets:?}, \
             {} clear ({:.1}%), {} opaque",
            image.mode_word,
            image.width,
            image.height,
            clear_count,
            100.0 * clear_count as f32 / total as f32,
            opaque_count
        );
        println!(
            "            mean rgb under alpha 0 = {:?} over {} distinct colours; \
             opaque mean {:?}",
            mean(clear_rgb, clear_count),
            under.len(),
            mean(opaque_rgb, opaque_count)
        );
    }
}

/// The sky's images as pictures: colour on the left, alpha on the right.
///
/// Written because the census above says "alpha ramp" and a ramp can mean two
/// very different things — a soft edge on a shape, or a translucency over the
/// whole surface — and the numbers do not separate them.
#[cfg(feature = "instruments")]
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn draw_the_sky_images_beside_their_own_alpha() {
    let bytes = archive();
    let resources = assembly::bwd_resources(&bytes);
    let closure = assembly::closure_of(&resources, "bet1scn1");
    let world = world::assemble(&bytes, &closure);
    let mut slots: Vec<usize> = world
        .backdrop_faces
        .iter()
        .filter_map(|face| face.image)
        .collect();
    slots.sort_unstable();
    slots.dedup();

    // Magnified, because a 64-texel image inspected at one pixel per texel is
    // not a picture of anything.
    const ZOOM: u32 = 4;
    for slot in slots {
        let Some(image) = world.images.get(slot) else {
            continue;
        };
        let w = u32::from(image.width);
        let h = u32::from(image.height);
        let mut frame = Framebuffer::new(w * 2 * ZOOM + ZOOM, h * ZOOM);
        frame.clear([255, 0, 255, 255]);
        for y in 0..h * ZOOM {
            for x in 0..w * ZOOM {
                let texel = image.texels[(y / ZOOM) as usize * w as usize + (x / ZOOM) as usize];
                let row = y as usize * frame.width as usize;
                frame.colour[row + x as usize] = [texel[0], texel[1], texel[2], 255];
                let grey = texel[3];
                frame.colour[row + (w * ZOOM + ZOOM + x) as usize] = [grey, grey, grey, 255];
            }
        }
        write(&format!("sky-image-{slot}-mode{}", image.mode_word), &frame);
    }
}

/// **What the animated sky channel's two terms do to a camera that only turns**,
/// which is the measurement that decided to land one of them and not the other.
///
/// The channel carries a scroll and a rotation, both recovered instruction by
/// instruction — see `docs/formats/poly.md`. A previous handover recorded that
/// they "want doing together", on the grounds that a sheet which slides but does
/// not turn slides in a fixed screen direction whatever the pilot faces.
/// **That reasoning assumed a backdrop anchored to the viewer.** This project
/// draws the backdrop as world geometry, and against a world anchor the two
/// terms behave nothing alike.
///
/// The instrument is the one `does_the_sky_hold_still_when_the_camera_only_turns`
/// uses: a pivoting camera owes a fixed world direction the same colour at every
/// heading, so a ray's spread across orientations is how far the sky moved. It
/// runs here on the **cloud sheet alone**, which is the only face on the channel;
/// mixing the ring in would dilute the result to nothing.
///
/// - **the scroll is inert under a pivot**, as it must be — it is one offset for
///   the whole frame, so it moves the sky over *time* and not over heading;
/// - **the rotation is not.** It takes the median ray from bit-identical to
///   about a third of a channel. That is the fault the backdrop was reported
///   for: *"it suddenly scrolls by quickly if the player turns"*.
///
/// So the rotation is written, unit-tested and **fed by nothing**, and the
/// reading that follows from it is recorded at
/// `mercs_render::texture::SkyAnimation::heading_degrees`.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn what_the_skys_rotation_does_to_a_pivoting_camera() {
    let bytes = archive();
    let resources = assembly::bwd_resources(&bytes);
    let parameters = parameters();
    let scene = "bet1scn1";
    let closure = assembly::closure_of(&resources, scene);
    let world = world::assemble(&bytes, &closure);
    let background = mercs_app::environment::background_for(&parameters, scene);
    let eye = Vec3::new(0.0, 1_500.0, 0.0);
    let projection = Mat4::perspective(
        60f32.to_radians(),
        WIDTH as f32 / HEIGHT as f32,
        135.0,
        4_000_000.0,
    );

    let rays: Vec<Vec3> = (0u8..36)
        .flat_map(|bearing| {
            (0u8..13).map(move |step| {
                let theta = (f32::from(bearing) * 10.0).to_radians();
                let elevation = (f32::from(step) * 5.0 - 5.0).to_radians();
                let horizontal = elevation.cos();
                Vec3::new(
                    theta.sin() * horizontal,
                    elevation.sin(),
                    theta.cos() * horizontal,
                )
            })
        })
        .collect();

    let sheet: Vec<Face> = world
        .backdrop_faces
        .iter()
        .filter(|face| face.channel == mercs_render::texture::ANIMATED_SKY_CHANNEL)
        .copied()
        .collect();
    assert_eq!(
        sheet.len(),
        1,
        "{scene}: the cloud sheet is one face, or this is a different world"
    );

    /// One case's outcome, so the assertions compare runs rather than literals.
    struct Spread {
        rays: usize,
        mean: f32,
        median: u32,
        lurching: usize,
    }

    // Far enough along that "inert under a pivot" cannot be an accident of a
    // scroll offset too small to see.
    let held = [0.37f32, 0.61];
    /// How a case builds its animation from the camera's heading and the held
    /// scroll. A named type because the tuple of three is otherwise unreadable.
    type Case = (&'static str, fn(f32, [f32; 2]) -> SkyAnimation);
    let cases: [Case; 3] = [
        ("still", |_, _| SkyAnimation::STILL),
        ("scrolling only", |_, scroll| SkyAnimation::drifting(scroll)),
        ("rotating by the heading", |heading, _| SkyAnimation {
            scroll: [0.0, 0.0],
            heading_degrees: heading,
            // The backdrop's own keying: this measures the sky, not a canopy.
            keyed: true,
        }),
    ];

    let mut measured: Vec<Spread> = Vec::new();
    for (label, animation_for) in cases {
        let mut readings: Vec<Vec<[u8; 3]>> = vec![Vec::new(); rays.len()];
        for yaw_step in 0u8..36 {
            for pitch_step in 0u8..5 {
                let yaw_degrees = f32::from(yaw_step) * 10.0;
                let yaw = yaw_degrees.to_radians();
                let pitch = (f32::from(pitch_step) * 10.0 - 10.0).to_radians();
                let target = Vec3::new(
                    eye.x + yaw.sin() * pitch.cos() * 1000.0,
                    eye.y + pitch.sin() * 1000.0,
                    eye.z + yaw.cos() * pitch.cos() * 1000.0,
                );
                let view = Mat4::look_at(eye, target, Vec3::new(0.0, 1.0, 0.0));
                let mvp = projection.multiply(view);
                let mut frame = Framebuffer::new(WIDTH, HEIGHT);
                frame.clear(background);
                raster::draw_faces_animated(
                    &mut frame,
                    mvp,
                    &sheet,
                    Lighting {
                        ambient: 1.0,
                        ..Lighting::default()
                    },
                    &world.images,
                    animation_for(yaw_degrees, held),
                );
                for (index, ray) in rays.iter().enumerate() {
                    let far = Vec3::new(
                        eye.x + ray.x * 1_000_000.0,
                        eye.y + ray.y * 1_000_000.0,
                        eye.z + ray.z * 1_000_000.0,
                    );
                    if let Some(pixel) = sample(&frame, mvp, far) {
                        readings[index].push(pixel);
                    }
                }
            }
        }
        let mut spreads: Vec<u32> = readings
            .iter()
            .filter(|seen| seen.len() > 1)
            .map(|seen| {
                (0..3)
                    .map(|channel| {
                        let high = seen
                            .iter()
                            .map(|p| u32::from(p[channel]))
                            .max()
                            .unwrap_or(0);
                        let low = seen
                            .iter()
                            .map(|p| u32::from(p[channel]))
                            .min()
                            .unwrap_or(0);
                        high - low
                    })
                    .max()
                    .unwrap_or(0)
            })
            .collect();
        spreads.sort_unstable();
        let count = spreads.len();
        assert!(count > 100, "{label}: only {count} rays were visible");
        let outcome = Spread {
            rays: count,
            mean: spreads.iter().sum::<u32>() as f32 / count as f32,
            median: spreads[count / 2],
            lurching: spreads.iter().filter(|spread| **spread > 32).count(),
        };
        println!(
            "  {label:<24}: {} rays, mean {:.1}, median {}, lurching {}",
            outcome.rays, outcome.mean, outcome.median, outcome.lurching
        );
        measured.push(outcome);
    }

    let [still, scroll, turn] = &measured[..] else {
        unreachable!("three cases were run")
    };

    // **The scroll is safe to land**, and it is the half this project draws.
    assert_eq!(
        scroll.median, still.median,
        "scrolling moved the median ray from {} to {}, so it is not the \
         heading-independent term it is supposed to be",
        still.median, scroll.median
    );
    assert!(
        scroll.mean < still.mean + 4.0,
        "scrolling moved the mean from {:.1} to {:.1}",
        still.mean,
        scroll.mean
    );

    // **And the rotation is not**, which is why nothing feeds it. If this stops
    // holding, the anchoring question has moved and the decision wants
    // revisiting — this assertion does not want loosening.
    assert!(
        turn.median > 32,
        "rotating by the heading gave a median of {} against the still {}; the \
         measurement that holds the rotation back no longer says what it said",
        turn.median,
        still.median
    );
    assert!(
        turn.mean > still.mean * 4.0,
        "rotating gave a mean of {:.1} against the still {:.1}",
        turn.mean,
        still.mean
    );
    assert!(
        turn.lurching * 2 > turn.rays,
        "only {} of {} rays lurched under rotation",
        turn.lurching,
        turn.rays
    );
}

/// **The scroll actually moves the sky, and it moves it smoothly.**
///
/// The companion to `what_the_skys_rotation_does_to_a_pivoting_camera`: that one
/// says the scroll is inert under a *pivot*, which is only a virtue if it is not
/// inert altogether. This holds the camera still and advances time instead.
///
/// Two things are asserted and the second is the one with content. A frame a
/// simulated minute later must **differ** — otherwise the accumulator is not
/// reaching the fragments. And consecutive frames must differ *less* than
/// distant ones, because the authored rates are slow: `bet1` scrolls the sheet
/// by `5.5e-5` and `2.8e-4` of the image a tick, so a single frame moves it a
/// small fraction of a texel and a minute moves it a fifth of the image. A
/// scroll wired to the wrong quantity — the tick count rather than the rate, or
/// the rate before its `181.0` divisor — passes the first check and fails this
/// one.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn the_skys_scroll_drifts_the_cloud_sheet_over_time() {
    let bytes = archive();
    let resources = assembly::bwd_resources(&bytes);
    let parameters = parameters();
    let scene = "bet1scn1";
    let closure = assembly::closure_of(&resources, scene);
    let world = world::assemble(&bytes, &closure);
    let background = mercs_app::environment::background_for(&parameters, scene);

    let mut scroll = mercs_app::sky::SkyScroll::from_record(parameters.for_scene(scene));
    assert!(
        !scroll.is_still(),
        "{scene} authors a skyAnim, or this tests nothing"
    );

    let sheet: Vec<Face> = world
        .backdrop_faces
        .iter()
        .filter(|face| face.channel == mercs_render::texture::ANIMATED_SKY_CHANNEL)
        .copied()
        .collect();

    // Looking a little above the horizon, where the sheet fills the frame.
    let eye = Vec3::new(0.0, 1_500.0, 0.0);
    let view = Mat4::look_at(
        eye,
        Vec3::new(eye.x, eye.y + 300.0, eye.z + 1000.0),
        Vec3::new(0.0, 1.0, 0.0),
    );
    let mvp = Mat4::perspective(
        60f32.to_radians(),
        WIDTH as f32 / HEIGHT as f32,
        135.0,
        4_000_000.0,
    )
    .multiply(view);

    let draw = |offsets: [f32; 2]| {
        let mut frame = Framebuffer::new(WIDTH, HEIGHT);
        frame.clear(background);
        raster::draw_faces_animated(
            &mut frame,
            mvp,
            &sheet,
            Lighting {
                ambient: 1.0,
                ..Lighting::default()
            },
            &world.images,
            SkyAnimation::drifting(offsets),
        );
        frame
    };

    let start = draw(scroll.offsets());
    // One frame at sixty a second is three ticks; a minute is 10,920.
    scroll.advance(3);
    let next_frame = draw(scroll.offsets());
    for _ in 0..3_639 {
        scroll.advance(3);
    }
    let a_minute_later = draw(scroll.offsets());

    let moved = |a: &Framebuffer, b: &Framebuffer| {
        a.colour
            .iter()
            .zip(b.colour.iter())
            .filter(|(x, y)| x != y)
            .count()
    };
    let over_a_frame = moved(&start, &next_frame);
    let over_a_minute = moved(&start, &a_minute_later);
    println!(
        "  {scene}: the sheet moved {over_a_frame} pixels in one frame and \
         {over_a_minute} in a minute, offsets now {:?}",
        scroll.offsets()
    );

    assert!(
        over_a_minute > start.colour.len() / 20,
        "the sheet moved only {over_a_minute} pixels in a simulated minute, so the \
         accumulator is not reaching the fragments"
    );
    assert!(
        over_a_frame * 4 < over_a_minute,
        "one frame moved {over_a_frame} pixels against a minute's {over_a_minute}, which \
         is not the slow drift the authored rates describe"
    );
}
