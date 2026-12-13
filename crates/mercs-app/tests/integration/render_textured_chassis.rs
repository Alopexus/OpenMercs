//! Draws an assembled chassis with the images its own faces name.
//!
//! **Ignored by default**; it needs an original archive.
//!
//! ```text
//! MERCS_PRJ=".../MW2.PRJ" MERCS_RENDER_OUT="out" \
//!   cargo test -p mercs-app --release --test integration render_textured_chassis:: -- --ignored --nocapture
//! ```
//!
//! A chassis is a harder case than a world and the difference is where its
//! images come from. A face names a **registry identifier**, and the registry is
//! authored by `BWD` chunks — so the answer to "what does this face draw"
//! depends on which resources were loaded, not on the chassis alone. A Mech
//! standing in a mission is looking at that mission's registry.
//!
//! So this builds the registry from the **mission closure that places the
//! chassis**, which is the only construction that reproduces what the original
//! has in memory when it draws one. Building it from the chassis resource on its
//! own would be a different question, and this test prints the answer to both so
//! that the difference is on the record rather than assumed.

use crate::common::archive;
use mercs_assets::chassis_model::{self, ChassisFace};
use mercs_assets::face_images::{self, Unbound};
use mercs_assets::mission_runtime as assembly;
use mercs_render::math::{Mat4, Vec3};
use mercs_render::raster::{self, Face, Framebuffer, Lighting};
use mercs_render::texture::Texture;

const WIDTH: u32 = 640;
const HEIGHT: u32 = 720;

/// The scene whose closure supplies the registry, and the chassis it places.
///
/// `bet3scn1` is the map whose frame is settled, and its lance is named in its
/// own `ens` resource; these three are drawn because they are the three the
/// sibling `render_chassis` test already draws, so the two pictures are
/// comparable.
const SCENE: &str = "bet3scn1";
const SUBJECTS: [&str; 3] = ["TIMBRWLF", "CRAB", "SENTINEL"];

/// The subjects, and the scene whose registry skins them, overridable so a
/// question about one chassis can be answered with a picture of it.
///
/// `MERCS_CHASSIS=catapult MERCS_SCENE=tra1scn1` draws the training
/// instructor's Mech out of the training ground's own load, which is what
/// the owner is looking at when he reports a canopy. Comma-separated for
/// more than one.
fn subjects() -> Vec<String> {
    match std::env::var("MERCS_CHASSIS") {
        Ok(list) => list
            .split(',')
            .map(str::trim)
            .filter(|name| !name.is_empty())
            .map(str::to_ascii_uppercase)
            .collect(),
        Err(_) => SUBJECTS.iter().map(|s| (*s).to_owned()).collect(),
    }
}

fn scene() -> String {
    std::env::var("MERCS_SCENE").unwrap_or_else(|_| SCENE.to_owned())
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

/// A chassis's colour when no image resolves, matching the sibling flat test so
/// the two pictures can be held against each other.
const FALLBACK: [u8; 3] = [190, 190, 200];

/// **Bound by the shipping code, not by a copy of it.** `world::bind_face` is
/// what `mercs-client` uses to put a Mech's skin on it, so this test exercises
/// the same join rather than a parallel one that could drift from it.
fn to_render_face(
    face: &ChassisFace,
    bindings: &face_images::ImageBindings,
    remap: &[Option<usize>],
    unbound: &mut std::collections::HashMap<Unbound, usize>,
) -> Face {
    if let Err(reason) = bindings.resolve(face.surface_word) {
        *unbound.entry(reason).or_insert(0) += 1;
    }
    mercs_app::world::bind_face(face, bindings, remap, FALLBACK)
}

#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn an_assembled_chassis_draws_with_the_images_its_faces_name() {
    let bytes = archive();
    let scene = scene();
    let resources = assembly::bwd_resources(&bytes);
    let closure = assembly::closure_of(&resources, &scene);

    // The registry as the original has it when it draws a Mech in this mission:
    // every resource in the load, in load order.
    let registry = face_images::registry_from_closure(&closure);
    let bindings = face_images::bind(&bytes, &registry);
    let mut images: Vec<Texture> = Vec::new();
    let mut remap = vec![None; bindings.images().len()];
    for (slot, bound) in bindings.images().iter().enumerate() {
        if let Some(texture) = Texture::from_decoded(&bound.decoded) {
            remap[slot] = Some(images.len());
            images.push(texture);
        }
    }
    println!(
        "{scene}: closure of {} resources resolved {} images",
        closure.len(),
        images.len()
    );

    let mut any_textured = false;
    for chassis in subjects() {
        let chassis = chassis.as_str();
        println!("--- {chassis}");
        let model = chassis_model::geometry(&bytes, chassis, 1);
        assert!(
            !model.faces.is_empty(),
            "{chassis}: assembled no faces at all"
        );

        let mut unbound = std::collections::HashMap::new();
        let faces: Vec<Face> = model
            .faces
            .iter()
            .map(|f| to_render_face(f, &bindings, &remap, &mut unbound))
            .collect();
        let bound = faces.iter().filter(|f| f.image.is_some()).count();
        println!(
            "  {} parts, {} faces, {bound} bound to an image",
            model.parts,
            faces.len()
        );
        let mut reasons: Vec<(Unbound, usize)> = unbound.into_iter().collect();
        reasons.sort_by_key(|(_, count)| std::cmp::Reverse(*count));
        for (reason, count) in &reasons {
            println!("    unbound {reason:?}: {count}");
        }
        if bound > 0 {
            any_textured = true;
        }

        // Framed on the model, from the side and from the front; then
        // **close on the head**, which is where a canopy would be and is the
        // picture the owner's question about one needs. The third framing
        // takes the same centre raised to the top of the model and a
        // distance of a third of its height, three-quarters on so that a
        // flat front face and a curved screen do not look alike.
        let height = (model.max_y - model.min_y).max(1.0);
        let centre = Vec3::new(
            (model.bounds.min[0] + model.bounds.max[0]) * 0.5,
            (model.min_y + model.max_y) * 0.5,
            (model.bounds.min[2] + model.bounds.max[2]) * 0.5,
        );
        for (tag, direction) in [
            ("side", [1.0f32, 0.0]),
            ("front", [0.0f32, 1.0]),
            ("head", [0.7f32, 0.7]),
        ] {
            let close = tag == "head";
            let distance = if close { height * 0.8 } else { height * 1.6 };
            let centre = if close {
                Vec3::new(centre.x, model.max_y - height * 0.22, centre.z)
            } else {
                centre
            };
            let eye = Vec3::new(
                centre.x + direction[0] * distance,
                centre.y + if close { height * 0.05 } else { height * 0.15 },
                centre.z + direction[1] * distance,
            );
            let view = Mat4::look_at(eye, centre, Vec3::new(0.0, 1.0, 0.0));
            let projection = Mat4::perspective(
                45f32.to_radians(),
                WIDTH as f32 / HEIGHT as f32,
                height * 0.05,
                height * 20.0,
            );
            let mut frame = Framebuffer::new(WIDTH, HEIGHT);
            frame.clear([18, 20, 26, 255]);
            // **The windscreen is the animated sky channel**, so it is drawn
            // the way the frame draws it: the cloud sheet scrolled and turned
            // by the camera's own heading. Every other face in the model
            // ignores the animation. See
            // `mercs_render::texture::SkyAnimation::reflecting`.
            let heading = (-direction[0]).atan2(-direction[1]).to_degrees();
            let stats = raster::draw_faces_animated(
                &mut frame,
                projection.multiply(view),
                &faces,
                Lighting::default(),
                &images,
                mercs_render::texture::SkyAnimation::reflecting([0.0, 0.0], heading),
            );
            println!(
                "  {tag}: {stats:?}, coverage {:.4}",
                frame.covered_fraction()
            );
            // **The near plane is only a fault at a framing that clears the
            // model.** A close-up stands inside the bounding box on purpose,
            // and an arm crossing the plane there is the framing working.
            if !close {
                assert_eq!(
                    stats.rejected_near_plane, 0,
                    "{chassis} {tag}: the camera is inside the model"
                );
            }
            assert!(
                frame.covered_fraction() > 0.02,
                "{chassis} {tag}: covered only {:.4}",
                frame.covered_fraction()
            );
            write(&format!("textured-chassis-{chassis}-{tag}"), &frame);
        }
    }

    // **Stated as one assertion over all three rather than per chassis.** What
    // is being claimed is that a chassis's faces reach the mission registry at
    // all; whether every chassis in a lance does is an authoring question this
    // test has no basis to decide.
    assert!(
        any_textured,
        "no chassis face in {scene}'s closure reached an image, so a Mech's \
         channels do not resolve through a mission's registry"
    );
}
