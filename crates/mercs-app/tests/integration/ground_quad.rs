//! The flat quad at world `Y = 0`, measured against the original archive.
//!
//! **Ignored by default**; it needs an original archive and the `SKYGND.PAR`
//! beside it.
//!
//! ```text
//! MERCS_PRJ=".../MW2.PRJ" MERCS_RENDER_OUT="out" \
//!   cargo test -p mercs-app --release --test integration ground_quad:: -- --ignored --nocapture
//! ```
//!
//! Three questions, and each is a different kind of answer:
//!
//! - **the census** asks what the archive and the parameter file actually
//!   author, across every mission the archive ships, so that the shipped
//!   distributions in `docs/formats/environment-parameters.md` and
//!   `docs/formats/bwd-environment-records.md` are checked rather than trusted;
//! - **the anchoring** asks whether the image belongs to the world or to the
//!   viewer, and it is asked as an exact frame comparison rather than by eye,
//!   because a floor that travels with the camera looks perfectly fine standing
//!   still;
//! - **the covering** asks whether the fault this quad was built to close is
//!   closed: the mission's authored sky showing through the floor;
//! - **the coplanarity** asks whether the floor takes a pixel away from the map
//!   that stands on it, which is the fault the first flight found.

use crate::common::archive;
use mercs_app::ground::Ground;
use mercs_app::world;
use mercs_assets::mission_runtime as assembly;
use mercs_formats::{bwd, skygnd};
use mercs_render::camera::{self, ViewMode, ViewSubject};
use mercs_render::math::{Mat4, Vec3};
use mercs_render::raster::{self, Framebuffer, Lighting};

const WIDTH: u32 = 640;
const HEIGHT: u32 = 480;

/// One city, one open map with an orange sky, and one more so a result cannot be
/// an accident of a single authored world. `gra3scn1` is the map the fault was
/// reported on.
const SCENES: [&str; 3] = ["bet1scn1", "gra3scn1", "lut4scn1"];

/// The two city maps, which are the ones that author a road.
///
/// `bet1scn1` puts **574 horizontal triangles at exactly `y = 0`** and
/// `bet3scn1` puts 464, all of them in the ground quad's own plane. Against them
/// `lut4scn1` authors 28 and `gra3scn1` 55, which is why the fault was reported
/// on a city and not on a desert.
const COPLANAR_SCENES: [&str; 2] = ["bet1scn1", "bet3scn1"];

fn archive_path() -> String {
    std::env::var("MERCS_PRJ").expect("MERCS_PRJ is not set; point it at an archive")
}

fn parameters() -> mercs_app::environment::Parameters {
    mercs_app::environment::read_beside(std::path::Path::new(&archive_path()))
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

/// The far plane, which must reach past the quad's own `±640,000` because half
/// of what is measured here is what the quad does at its far edge.
const FAR: f32 = 4_000_000.0;

/// A Mech's eye height, near enough. The client reads it off the model.
const EYE_HEIGHT: f32 = 1_100.0;

/// **A cockpit camera built the way the client builds one**, so that a
/// projection this project chooses badly is caught here rather than in a flight.
///
/// It goes through `camera::place` and `camera::NEAR_PLANE` rather than
/// constructing a look-at of its own, and that is the point: the fault this
/// guards against was a near plane derived from `Placement::distance()`, which
/// is a real distance for a chase camera and the length of a unit vector for a
/// cockpit. A test with its own projection cannot see that, and this one did
/// not — it used a near plane of 50 and passed while the cockpit was being
/// projected at 1.
fn cockpit(position: Vec3, heading_degrees: f32, pitch_degrees: f32) -> (Mat4, Vec3) {
    let subject = ViewSubject {
        view_pitch_share: camera::CLASSIC_VIEW_PITCH_SHARE,
        position,
        heading_degrees,
        torso_heading_degrees: heading_degrees,
        chase_heading_degrees: heading_degrees,
        torso_pitch_degrees: pitch_degrees,
        body_pitch_degrees: 0.0,
        eye_offset: Vec3::new(0.0, EYE_HEIGHT, 0.0),
        glance_degrees: 0.0,
        look_pitch_degrees: 0.0,
    };
    let distance = 8_100.0;
    let placement = camera::place(subject, ViewMode::Cockpit, distance, distance * 0.45);
    let projection = Mat4::perspective(
        60f32.to_radians(),
        WIDTH as f32 / HEIGHT as f32,
        camera::NEAR_PLANE,
        FAR,
    );
    (projection.multiply(placement.view()), placement.eye)
}

/// A camera standing at a Mech's eye height looking along `+Z`, from `at`.
fn eye(at: Vec3) -> Mat4 {
    let target = Vec3::new(at.x, at.y, at.z + 1_000.0);
    let view = Mat4::look_at(at, target, Vec3::new(0.0, 1.0, 0.0));
    let projection = Mat4::perspective(
        60f32.to_radians(),
        WIDTH as f32 / HEIGHT as f32,
        camera::NEAR_PLANE,
        FAR,
    );
    projection.multiply(view)
}

/// **What the archive and the parameter file actually author for the floor.**
///
/// Both distributions are stated in the specifications and neither had ever been
/// read by this project's own code. The assertions are the two statements a
/// reimplementation would most like to lean on: that the quad's reach is the
/// same in every shipped mission, and that the gate's suppressing value is rare
/// but real.
///
/// **It also walks the repair** (the tests' audit, C92; the block that was
/// `the_floor_repair_reaches_spa1_alone`, wave 5, S10): over every mission
/// scene, the corrected gate differs from the authored one only where the
/// closure's `PLNT` is `spa1plt1` with the shipped 16-bit bytes, and there it
/// suppresses the quad. On the 8-bit archive the record already suppresses it
/// and no scene differs. Its assertions' messages begin with that name.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn what_the_archive_authors_for_the_floor() {
    use mercs_app::ground::{Gate, gate_of};
    let bytes = archive();
    let resources = assembly::bwd_resources(&bytes);
    let parameters = parameters();
    let scenes = assembly::mission_scenes(&resources);

    let mut drawn = 0usize;
    let mut suppressed = 0usize;
    let mut no_record = 0usize;
    let mut mapless_without_record = 0usize;
    let mut extents: std::collections::BTreeMap<String, usize> = std::collections::BTreeMap::new();
    let mut keyless = Vec::new();
    let mut changed = Vec::new();
    for scene in &scenes {
        let closure = assembly::closure_of(&resources, scene);
        // the_floor_repair_reaches_spa1_alone
        let authored_gate = gate_of(&closure, false);
        let corrected_gate = gate_of(&closure, true);
        if authored_gate == corrected_gate {
            assert!(
                corrected_gate.1.is_none(),
                "the_floor_repair_reaches_spa1_alone: {scene}: a repair named without a change"
            );
        } else {
            assert_eq!(
                authored_gate,
                (Gate::Drawn, None),
                "the_floor_repair_reaches_spa1_alone: {scene}"
            );
            let repair = corrected_gate.1.expect("a change names its repair");
            assert_eq!(
                corrected_gate.0,
                Gate::Suppressed,
                "the_floor_repair_reaches_spa1_alone: {scene}"
            );
            assert_eq!(
                repair.resource, "spa1plt1",
                "the_floor_repair_reaches_spa1_alone: {scene}"
            );
            changed.push(scene.clone());
        }
        if closure.is_empty() {
            continue;
        }
        let planet = closure
            .iter()
            .find_map(|(_, resource)| bwd::parse_planet(resource));
        match planet {
            Some(planet) if planet.draws_ground_quad() => drawn += 1,
            Some(_) => {
                suppressed += 1;
                println!("  {scene}: PLNT +0x48 suppresses the quad");
            }
            None => {
                no_record += 1;
                // **A scene with no planet record should have no map either.**
                // That is the claim `Ground::from_mission`'s absent arm rests
                // on, and it is the one thing that would make drawing nothing
                // wrong rather than right.
                if world::assemble(&bytes, &closure).triangles.is_empty() {
                    mapless_without_record += 1;
                }
            }
        }
        let record = parameters.for_scene(scene);
        if record.is_none() {
            keyless.push(scene.clone());
        }
        let chain = record.map_or(skygnd::GroundExtent::FALLBACK, |r| r.ground_extent());
        *extents
            .entry(format!(
                "half-extent {:.0}, repeat {:.2}",
                chain.half_extent, chain.repeat_span
            ))
            .or_default() += 1;
    }

    println!(
        "{} mission scenes: {drawn} draw the quad, {suppressed} suppress it, {no_record} carry no PLNT",
        scenes.len()
    );
    println!("  {mapless_without_record} of those {no_record} assemble no world geometry either");
    for (shape, count) in &extents {
        println!("  {count} scenes: {shape}");
    }
    if !keyless.is_empty() {
        println!(
            "  {} scenes have no SKYGND.PAR record and take the compiled fallback: {:?}",
            keyless.len(),
            keyless
        );
    }

    assert_eq!(
        no_record,
        mapless_without_record,
        "{} of the scenes with no PLNT still assemble world geometry, so \
         drawing no floor under them would leave a hole",
        no_record - mapless_without_record
    );
    assert!(
        suppressed > 0,
        "no scene suppresses the quad, so the gate's polarity is untested by \
         the shipped data — which would mean this reading cannot be wrong in \
         the way that matters"
    );
    assert!(
        drawn > suppressed * 4,
        "{drawn} scenes draw the floor against {suppressed} that do not, which \
         is not the 64-against-4 the specification records"
    );
    // `ground_max` is 160,000 in all 94 records, so the reach is one value and
    // only the tiling varies. A second reach here would mean the chain is
    // reading a field it should not.
    let reaches: std::collections::BTreeSet<&str> = extents
        .keys()
        .map(|shape| shape.split(',').next().unwrap_or(shape))
        .collect();
    assert_eq!(
        reaches.len(),
        1,
        "the quad reaches {reaches:?}, where every shipped configuration should \
         reach ±640,000"
    );
    // the_floor_repair_reaches_spa1_alone
    println!("the floor repair changes: {changed:?}");
    assert!(
        changed
            .iter()
            .all(|scene| scene.eq_ignore_ascii_case("spa1scn1")),
        "the_floor_repair_reaches_spa1_alone: {changed:?}"
    );
}

/// **The floor's image belongs to the world, not to the viewer.**
///
/// A camera moved by exactly one [`skygnd::GroundExtent::repeat_span`] must draw
/// a **bit-identical** floor: the quad recentres by that distance and the image
/// repeats over it, so every fragment lands on the texel it landed on before.
/// A floor pinned to the camera would draw the same frame for *any* translation,
/// so the control below moves by a third of a span and requires the frames to
/// differ. Without that control this test would pass on the bug it exists to
/// catch.
///
/// The floor is drawn alone, with no world geometry in the frame, because the
/// question is about one surface and mixing the map in would let a static
/// building carry the comparison.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn the_floors_image_is_anchored_to_the_world() {
    let bytes = archive();
    let resources = assembly::bwd_resources(&bytes);
    let parameters = parameters();

    for scene in SCENES {
        println!("--- {scene}");
        let closure = assembly::closure_of(&resources, scene);
        let world = world::assemble(&bytes, &closure);
        let ground = Ground::from_mission(
            &closure,
            parameters.for_scene(scene),
            &world.bindings,
            &world.image_index,
        );
        println!(
            "  gate {:?}, repeat span {:.2}, image {:?}{}",
            ground.gate,
            ground.extent.repeat_span,
            ground.image,
            ground
                .unbound
                .map_or(String::new(), |reason| format!(" (unbound: {reason:?})"))
        );
        assert!(ground.drawn(), "{scene}: the map draws no floor to measure");
        assert!(
            ground.image.is_some(),
            "{scene}: identifier 0x14A bound to nothing, so this measures the \
             flat fallback rather than an image"
        );

        let span = ground.extent.repeat_span;
        let draw = |x: f32| {
            let mut frame = Framebuffer::new(WIDTH, HEIGHT);
            frame.clear([64, 64, 255, 255]);
            let at = Vec3::new(x, 900.0, 0.0);
            let face = ground.face(at.x, at.z, [96, 92, 82]).expect("drawn");
            let stats = raster::draw_faces(
                &mut frame,
                eye(at),
                std::slice::from_ref(&face),
                Lighting::default(),
                &world.images,
            );
            assert!(stats.rasterised > 0, "{scene}: the floor drew nothing");
            frame
        };

        let here = draw(0.0);
        let whole = draw(span);
        let part = draw(span / 3.0);
        write(&format!("ground-{scene}"), &here);

        let differing = |a: &Framebuffer, b: &Framebuffer| {
            a.colour
                .iter()
                .zip(b.colour.iter())
                .filter(|(x, y)| x != y)
                .count()
        };
        let after_whole = differing(&here, &whole);
        let after_part = differing(&here, &part);
        println!(
            "  moving one whole span changes {after_whole} pixels; a third of one changes {after_part}"
        );
        // **Not exactly zero, and the bound is a measurement rather than a
        // hedge.** The two frames compute one texel coordinate from different
        // world magnitudes — corner `-640,000` against `-634,538.67` — so the
        // last bits of the divide differ and a fragment sitting on a texel
        // boundary can fall the other side of it. That costs one pixel in
        // 307,200. A floor pinned to the camera would score zero here *and*
        // zero in the control below, which is what the control is for.
        assert!(
            after_whole < here.colour.len() / 1_000,
            "{scene}: moving the camera by one whole repeat span changed \
             {after_whole} pixels, so the image is not anchored to the world"
        );
        assert!(
            after_part > here.colour.len() / 10,
            "{scene}: moving the camera by a third of a span changed only \
             {after_part} pixels, so this comparison could not have failed"
        );
    }
}

/// **The fault this quad was built to close: the mission's own sky, under the
/// horizon.**
///
/// The engine fills the whole viewport with an authored colour before it draws
/// anything, so every pixel the world does not cover is that colour exactly. On
/// a map whose geometry does not reach the floor — `gra3scn1`, whose
/// `sky=251,113,45` is unmistakable — that reads as orange ground. The measure
/// is the fraction of the frame's **lower half** still holding the fill colour,
/// before and after.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn the_floor_covers_the_sky_below_the_horizon() {
    let bytes = archive();
    let resources = assembly::bwd_resources(&bytes);
    let parameters = parameters();

    for scene in SCENES {
        println!("--- {scene}");
        let closure = assembly::closure_of(&resources, scene);
        let world = world::assemble(&bytes, &closure);
        let ground = Ground::from_mission(
            &closure,
            parameters.for_scene(scene),
            &world.bindings,
            &world.image_index,
        );
        let fill = mercs_app::environment::background_for(&parameters, scene);

        // **Standing on the floor**, at the middle of the map, looking across
        // it — which is the view the report was made from. A Mech is about 1,150
        // units tall, so 900 above the quad is a pilot's eye.
        //
        // The height is measured from `Y = 0` and not from the map's own lowest
        // vertex, because the quad *is* `Y = 0`: a camera below it sees its
        // underside and answers a different question. `gra3scn1`'s geometry
        // reaches well below zero, and taking the floor from the map put the
        // camera under the world.
        let mut centre = [0.0f32; 2];
        let mut counted = 0usize;
        for triangle in &world.triangles {
            for point in triangle.positions {
                centre[0] += point.x;
                centre[1] += point.z;
                counted += 1;
            }
        }
        let at = Vec3::new(
            centre[0] / counted as f32,
            900.0,
            centre[1] / counted as f32,
        );
        let mvp = eye(at);

        let sky_fraction = |with_floor: bool| {
            let mut frame = Framebuffer::new(WIDTH, HEIGHT);
            frame.clear(fill);
            raster::draw_faces(
                &mut frame,
                mvp,
                &world.backdrop_faces,
                Lighting {
                    ambient: 1.0,
                    ..Lighting::default()
                },
                &world.images,
            );
            let mut faces = world.faces.clone();
            if with_floor && let Some(floor) = ground.face(at.x, at.z, [96, 92, 82]) {
                faces.insert(0, floor);
            }
            raster::draw_faces(&mut frame, mvp, &faces, Lighting::default(), &world.images);
            let width = frame.width as usize;
            let lower = (frame.height as usize / 2) * width;
            let showing = frame.colour[lower..].iter().filter(|c| **c == fill).count();
            (showing as f32 / (frame.colour.len() - lower) as f32, frame)
        };

        let (without, bare) = sky_fraction(false);
        let (with, floored) = sky_fraction(true);
        println!(
            "  fill {:?}: the lower half of the frame is {:.1}% sky without the floor and {:.1}% with it",
            [fill[0], fill[1], fill[2]],
            without * 100.0,
            with * 100.0
        );
        write(&format!("ground-horizon-{scene}-bare"), &bare);
        write(&format!("ground-horizon-{scene}"), &floored);

        assert!(
            with < 0.02,
            "{scene}: {:.1}% of the lower half of the frame is still the \
             authored sky colour with the floor drawn, which is the fault the \
             floor exists to close",
            with * 100.0
        );
    }
}

/// **The floor must not take a pixel away from the surface standing in its own
/// plane.**
///
/// The first flight of the ground quad found this: on `bet1scn1` the road and
/// the pavement flickered against the grass. They are **exactly coplanar** with
/// the quad — 574 triangles at `y = 0` — and this rasteriser's `f32` depth is
/// fine enough to see a difference between two surfaces that are in the same
/// plane, because it interpolates one of them from corners 640,000 units away
/// and the other from corners a few thousand away. The original does not see it:
/// `grDepthBufferMode(2)` gives it a 16-bit buffer and
/// `grDepthBufferFunction(3)` is `GR_CMP_LEQUAL`, so the road ties and the later
/// draw wins.
///
/// **The instrument is the depth buffer and not the colour**, and the difference
/// matters. Comparing colour counts a mode-nonzero face compositing over a floor
/// instead of over the clear colour, which is correct blending rather than a
/// stolen pixel — that reading made this test fail on 6,756 pixels that were
/// never in dispute. A pixel is stolen when the depth left behind is the
/// floor's where the road's should be, and that is exact and needs no threshold.
///
/// Only the coplanar faces are drawn, so there is no case where the floor
/// *should* win: a map also has geometry below `Y = 0` — `bet1scn1` reaches 284
/// units under it — and the floor is supposed to hide that.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn the_floor_takes_no_pixel_from_the_surface_in_its_own_plane() {
    let bytes = archive();
    let resources = assembly::bwd_resources(&bytes);
    let parameters = parameters();

    for scene in COPLANAR_SCENES {
        println!("--- {scene}");
        let closure = assembly::closure_of(&resources, scene);
        let world = world::assemble(&bytes, &closure);
        let ground = Ground::from_mission(
            &closure,
            parameters.for_scene(scene),
            &world.bindings,
            &world.image_index,
        );
        assert!(ground.drawn(), "{scene}: no floor to measure");

        let road: Vec<_> = world
            .faces
            .iter()
            .filter(|face| {
                face.positions[..face.corners]
                    .iter()
                    .all(|p| p.y.abs() < 0.01)
            })
            .copied()
            .collect();
        println!("  {} faces lie in the floor's own plane", road.len());
        assert!(
            road.len() > 50,
            "{scene}: only {} faces are coplanar with the floor, so this scene \
             cannot exercise the fault",
            road.len()
        );

        // **A sweep, because a fight is a property of where the camera is.**
        // The first version of this test stood still at three places and
        // reported zero while the flown game was fighting over a third of the
        // frame; 24 headings and three pitches is what it takes to catch it.
        let mut centre = [0.0f32; 2];
        let mut counted = 0usize;
        for face in &road {
            for point in &face.positions[..face.corners] {
                centre[0] += point.x;
                centre[1] += point.z;
                counted += 1;
            }
        }
        let stand = Vec3::new(centre[0] / counted as f32, 0.0, centre[1] / counted as f32);

        let mut total_stolen = 0usize;
        let mut worst = (0usize, 0.0f32, 0.0f32);
        let mut views = 0usize;
        for step in 0u8..24 {
            let heading = f32::from(step) * 15.0;
            for pitch in [-10.0f32, 0.0, 10.0] {
                let (mvp, at) = cockpit(stand, heading, pitch);
                let draw = |with_floor: bool| {
                    let mut frame = Framebuffer::new(WIDTH, HEIGHT);
                    frame.clear([0, 0, 0, 255]);
                    let mut faces = Vec::new();
                    if with_floor && let Some(floor) = ground.face(at.x, at.z, [96, 92, 82]) {
                        faces.push(floor);
                    }
                    faces.extend_from_slice(&road);
                    raster::draw_faces(&mut frame, mvp, &faces, Lighting::default(), &world.images);
                    frame
                };
                let bare = draw(false);
                let floored = draw(true);
                let stolen = bare
                    .depth
                    .iter()
                    .zip(floored.depth.iter())
                    .filter(|(before, after)| before.is_finite() && before != after)
                    .count();
                if stolen > worst.0 {
                    worst = (stolen, heading, pitch);
                }
                total_stolen += stolen;
                views += 1;
                if step == 0 && pitch == 0.0 {
                    write(&format!("ground-coplanar-{scene}"), &floored);
                }
            }
        }
        println!(
            "  {views} cockpit views: the floor took {total_stolen} pixels in total, \
             worst {} in one frame at heading {:.0} pitch {:.0}",
            worst.0, worst.1, worst.2
        );
        assert_eq!(
            total_stolen, 0,
            "{scene}: the floor took {total_stolen} pixels away from the surface \
             in its own plane, which is the z-fight against the road"
        );
    }
}
