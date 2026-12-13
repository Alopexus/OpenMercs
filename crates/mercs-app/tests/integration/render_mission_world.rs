//! Draws a mission's own world with its own actors standing in it.
//!
//! **Ignored by default**; it needs an original archive.
//!
//! ```text
//! MERCS_PRJ=".../MW2.PRJ" MERCS_RENDER_OUT="out" \
//!   cargo test -p mercs-app --release --test integration render_mission_world:: -- --ignored --nocapture
//! ```
//!
//! **This exists to be looked at**, which is unusual enough to justify. The frame
//! the world is assembled in was chosen by measurement and only one of five maps
//! could discriminate — see `mercs_app::world`. Numbers have taken it as far as
//! they can; what settles a half-turn is a picture, which is how the two previous
//! frame faults in this project were settled.
//!
//! Two views, and each answers something the other cannot:
//!
//! - **plan** looks straight down with every spawn marked, so the world and the
//!   mission's own placement can be seen against each other. A world turned about
//!   the origin puts its landmarks opposite its Mechs, and that is visible at a
//!   glance where a ground-height statistic is not;
//! - **eye** stands at the player's spawn and looks along their heading, which is
//!   the view a pilot gets and the one worth judging for scale.
//!
//! What is asserted is only that something was drawn. The image is for refutation:
//! a world that looks right confirms nothing, and one that looks turned around
//! refutes the frame immediately.

use crate::common::archive;
use mercs_app::world;
use mercs_assets::mission_runtime as assembly;
use mercs_render::math::{Mat4, Vec3};
use mercs_render::raster::{self, Framebuffer, Lighting, Triangle};
use mercs_sim::mission_runtime::StandIns;
use mercs_sim::weapons::WeaponClass;

const WIDTH: u32 = 900;
const HEIGHT: u32 = 900;

/// Scenes to draw. The first is the one map whose spawns all stand over ground,
/// and therefore the one whose picture carries the most information.
const SCENES: [&str; 3] = ["bet3scn1", "gra3scn1", "lut4scn1"];

/// Half-extent of the marker cube drawn at each spawn.
///
/// A Mech is about 1,150 units tall, so this is roughly one — big enough to find
/// on a plan view of a map tens of kilometres across without hiding what it stands
/// on.
const SPAWN_MARKER: f32 = 600.0;

fn catalog(class: u32) -> Option<WeaponClass> {
    mercs_sim::weapon_catalog::class(class)
}

fn stand_ins() -> StandIns {
    StandIns {
        place_player_at_spawn: false,
        ..crate::common::stand_ins()
    }
}

fn marker(centre: Vec3, half: f32, albedo: [u8; 3]) -> Vec<Triangle> {
    let c: Vec<Vec3> = [
        [-1.0, -1.0, -1.0],
        [1.0, -1.0, -1.0],
        [1.0, -1.0, 1.0],
        [-1.0, -1.0, 1.0],
        [-1.0, 1.0, -1.0],
        [1.0, 1.0, -1.0],
        [1.0, 1.0, 1.0],
        [-1.0, 1.0, 1.0],
    ]
    .iter()
    .map(|o| {
        Vec3::new(
            centre.x + o[0] * half,
            centre.y + o[1] * half,
            centre.z + o[2] * half,
        )
    })
    .collect();
    const FACES: [[usize; 4]; 6] = [
        [0, 1, 2, 3],
        [7, 6, 5, 4],
        [0, 4, 5, 1],
        [1, 5, 6, 2],
        [3, 2, 6, 7],
        [4, 7, 3, 0],
    ];
    let mut out = Vec::with_capacity(12);
    for face in FACES {
        for indices in [[0usize, 1, 2], [0, 2, 3]] {
            out.push(Triangle {
                positions: [
                    c[face[indices[0]]],
                    c[face[indices[1]]],
                    c[face[indices[2]]],
                ],
                albedo,
            });
        }
    }
    out
}

fn write(name: &str, frame: &Framebuffer) {
    let Ok(directory) = std::env::var("MERCS_RENDER_OUT") else {
        println!("  MERCS_RENDER_OUT is not set, so no image was written");
        return;
    };
    std::fs::create_dir_all(&directory).expect("output directory should be creatable");
    let png = mercs_render::png::encode_rgba(frame.width, frame.height, &frame.colour);
    let path = std::path::Path::new(&directory).join(format!("{name}.png"));
    std::fs::write(&path, png).expect("PNG should be writable");
    println!("  wrote {}", path.display());
}

#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn a_mission_world_draws_with_its_actors_standing_in_it() {
    let bytes = archive();
    let resources = assembly::bwd_resources(&bytes);

    for scene in SCENES {
        println!("--- {scene}");
        let closure = assembly::closure_of(&resources, scene);
        let world = world::assemble(&bytes, &closure);
        let groups = mercs_assets::groups::assemble(&closure, |_| None);
        let Some((runtime, _report)) =
            assembly::assemble(&bytes, &closure, &groups, &catalog, stand_ins())
        else {
            panic!("{scene} should assemble into a runnable mission");
        };

        // The player is red, everything else amber, so the picture says which
        // Mech the mission thinks the pilot is.
        let mut spawns = vec![(runtime.pilots[0].mech.position, [220, 70, 60])];
        for actor in &runtime.ai {
            spawns.push((actor.mech.position, [230, 170, 60]));
        }

        let mut solid = world.triangles.clone();
        for (position, albedo) in &spawns {
            solid.extend(marker(
                Vec3::new(position.x, position.y + SPAWN_MARKER, position.z),
                SPAWN_MARKER,
                *albedo,
            ));
        }
        // **The eye view gets every marker but the player's own.** The camera
        // stands at the player's spawn, so their marker encloses it and fills the
        // frame with one flat colour — which is the same reason the client declines
        // to draw the player from the cockpit.
        let mut solid_without_player = world.triangles.clone();
        for (position, albedo) in spawns.iter().skip(1) {
            solid_without_player.extend(marker(
                Vec3::new(position.x, position.y + SPAWN_MARKER, position.z),
                SPAWN_MARKER,
                *albedo,
            ));
        }

        // **Framed on the world, not on the spawns.** A view fitted to the actors
        // would re-centre itself under a wrong frame and hide the very thing this
        // picture is for.
        let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
        for triangle in &world.triangles {
            for p in triangle.positions {
                for (i, c) in [p.x, p.y, p.z].into_iter().enumerate() {
                    lo[i] = lo[i].min(c);
                    hi[i] = hi[i].max(c);
                }
            }
        }
        let centre = Vec3::new(
            (lo[0] + hi[0]) * 0.5,
            (lo[1] + hi[1]) * 0.5,
            (lo[2] + hi[2]) * 0.5,
        );
        let span = (hi[0] - lo[0]).max(hi[2] - lo[2]).max(1.0);
        println!(
            "  world spans x[{:.0},{:.0}] z[{:.0},{:.0}], {} triangles",
            lo[0],
            hi[0],
            lo[2],
            hi[2],
            world.triangles.len()
        );

        // Plan view: straight down, framed on the whole world.
        let mut frame = Framebuffer::new(WIDTH, HEIGHT);
        frame.clear([10, 12, 16, 255]);
        let eye = Vec3::new(centre.x, hi[1] + span, centre.z);
        // Looking straight down needs an up vector that is not the view direction;
        // `+Z` is the world's forward and is perpendicular to it.
        let view = Mat4::look_at(eye, centre, Vec3::new(0.0, 0.0, 1.0));
        let projection = Mat4::perspective(60f32.to_radians(), 1.0, span * 0.01, span * 4.0);
        let stats = raster::draw(
            &mut frame,
            projection.multiply(view),
            &solid,
            Lighting::default(),
        );
        println!(
            "  plan: {stats:?}, coverage {:.4}",
            frame.covered_fraction()
        );
        assert!(
            stats.rasterised > 0,
            "{scene}: the plan view drew nothing at all"
        );
        write(&format!("mission-world-{scene}-plan"), &frame);

        // Eye view: at the player's spawn, along the player's heading.
        let mut frame = Framebuffer::new(WIDTH, HEIGHT);
        frame.clear([26, 32, 44, 255]);
        let player = runtime.pilots[0].mech.position;
        let heading = runtime.pilots[0].mech.heading_degrees.to_radians();
        let eye = Vec3::new(player.x, player.y + 900.0, player.z);
        let target = Vec3::new(
            eye.x + heading.sin() * 10_000.0,
            eye.y,
            eye.z + heading.cos() * 10_000.0,
        );
        let view = Mat4::look_at(eye, target, Vec3::new(0.0, 1.0, 0.0));
        let projection = Mat4::perspective(60f32.to_radians(), 1.0, 50.0, 4_000_000.0);
        let mut with_backdrop = world.backdrop.clone();
        with_backdrop.extend(solid_without_player.iter().copied());
        let stats = raster::draw(
            &mut frame,
            projection.multiply(view),
            &with_backdrop,
            Lighting::default(),
        );
        println!(
            "  eye:  {stats:?}, coverage {:.4}",
            frame.covered_fraction()
        );
        write(&format!("mission-world-{scene}-eye"), &frame);
    }
}
