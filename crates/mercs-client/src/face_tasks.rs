//! **The face tasks drawn** (G8; the owner's aside under stage 6's Q11: "the
//! mercenary carrier moves to several visible large cubes ... I believe they
//! are supposed to be invisible (recovery might be needed)").
//!
//! A face task (`TSK\0` type 1) rewrites its node's face surface words on a
//! period, in both original builds (`mercs_formats::face_task`). Every word a
//! shipped task writes is class 0, which the original draws flat in the
//! palette entry the surface filter folds out of it
//! ([`mercs_formats::face_task::class0_palette_index`]): spa2's six cage
//! tasks write entry 0, black, so the cages vanish against spa2's black sky;
//! the star clusters of seven maps twinkle through entries 88 to 95; a few
//! lights blink. This client ran no type 1 task, so it drew the cages as
//! grey boxes and the stars never twinkled. **A recovery, both presets.**
//!
//! Drawn only: the face's colour is taken from the mission's base palette at
//! the mission clock (the dispatcher reads the float palette `0x102880C0`,
//! which the original's fades and flashes darken; here those are drawn over
//! the whole frame, so the base palette keeps them from darkening these
//! faces twice); nothing in the simulation reads a face's word, so no rule and no
//! recording sees it. `MERCS_FACE_TASKS=off` draws the faces as authored,
//! the control. The device's copy of the world leaves these faces to the
//! stage (`resident_world`), as it does an animated restored card.

use std::sync::OnceLock;

use mercs_app::world::MissionWorld;
use mercs_render::raster::Face;

/// `MERCS_FACE_TASKS`: `off` draws every face as authored.
pub const LEVER: &str = "MERCS_FACE_TASKS";

/// Whether the face tasks are drawn: yes unless `MERCS_FACE_TASKS=off`.
#[must_use]
pub fn wanted() -> bool {
    static WANTED: OnceLock<bool> = OnceLock::new();
    *WANTED.get_or_init(|| {
        !std::env::var(LEVER).is_ok_and(|v| {
            matches!(
                v.trim().to_ascii_lowercase().as_str(),
                "off" | "0" | "none" | "false" | "authored"
            )
        })
    })
}

/// **World face `index` as its face task draws it at `clock`**: flat, in
/// the palette entry the word it carries names, from `palette` (asked only
/// for a face a task rewrites). Every other face as it is.
#[must_use]
pub fn shown(
    world: &MissionWorld,
    face: Face,
    index: usize,
    clock: i32,
    palette: impl FnOnce() -> [[u8; 3]; 256],
) -> Face {
    if !wanted() {
        return face;
    }
    recoloured(world, face, index, clock, palette)
}

/// [`shown`] without the lever, for a test.
fn recoloured(
    world: &MissionWorld,
    mut face: Face,
    index: usize,
    clock: i32,
    palette: impl FnOnce() -> [[u8; 3]; 256],
) -> Face {
    let Some(word) = world.face_tasks.word(index, clock) else {
        return face;
    };
    let entry = mercs_formats::face_task::class0_palette_index(word);
    face.image = None;
    face.albedo = palette()[usize::from(entry)];
    // **Drawn as Classic draws a class 0 word** (E6), at its entry whatever
    // the light, under Classic's look and where Enhanced glows (a face the
    // world's colouring already gave a word: `crate::palette_world`).
    if face.palette_word.is_some() || crate::palette_world::tasks_held() {
        face.palette_word = Some(word);
    }
    face
}

/// One line for the load log: how many tasks bound, to how many faces, and
/// which did not.
#[must_use]
pub fn describe(world: &MissionWorld) -> Option<String> {
    let tasks = &world.face_tasks;
    if tasks.bound.is_empty() && tasks.unbound.is_empty() {
        return None;
    }
    let mut resources: Vec<&str> = tasks.bound.iter().map(|b| b.resource.as_str()).collect();
    resources.dedup();
    Some(format!(
        "face tasks: {} bound to {} faces ({}), {} unbound{} ({LEVER}=off draws them as authored{})",
        tasks.bound.len(),
        tasks.face_count(),
        resources.join(", "),
        tasks.unbound.len(),
        if tasks.unbound.is_empty() {
            String::new()
        } else {
            format!(
                ": {}",
                tasks
                    .unbound
                    .iter()
                    .map(|(resource, key)| format!("{resource}#{key}"))
                    .collect::<Vec<_>>()
                    .join(", ")
            )
        },
        if wanted() { "" } else { "; off" }
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use mercs_render::math::Vec3;

    fn world_with_a_cage() -> MissionWorld {
        let name = "SPA2ARE5".to_string();
        let mut body = 1i16.to_le_bytes().to_vec();
        body.extend_from_slice(&10i16.to_le_bytes());
        body.extend_from_slice(&0i16.to_le_bytes());
        body.extend_from_slice(b"3;0\0");
        let mut chunk = b"TSK\0".to_vec();
        chunk.extend_from_slice(&(8 + body.len() as u32).to_le_bytes());
        chunk.extend(body);
        let mut content = b"BWD\0".to_vec();
        content.extend_from_slice(&(12 + chunk.len() as u32).to_le_bytes());
        content.extend_from_slice(&0x1000u32.to_le_bytes());
        content.extend(chunk);
        let mut world = MissionWorld::default();
        world
            .placement_faces
            .insert(("SPA2ARE5".to_string(), 3), 1..7);
        world.face_tasks =
            mercs_app::face_tasks::FaceTasks::bind(&[(name, content)], &world.placement_faces);
        world
    }

    /// A cage's six faces draw palette entry 0, flat; the face before them
    /// keeps its own colour and image.
    #[test]
    fn a_cage_face_draws_palette_entry_0_flat() {
        let world = world_with_a_cage();
        let mut palette = [[200u8, 200, 200]; 256];
        palette[0] = [0, 0, 0];
        let face = Face {
            albedo: [146, 138, 100],
            image: Some(3),
            ..Face::triangle(
                [
                    Vec3::new(0.0, 0.0, 0.0),
                    Vec3::new(1.0, 0.0, 0.0),
                    Vec3::new(0.0, 1.0, 0.0),
                ],
                [146, 138, 100],
            )
        };
        for index in 1..7 {
            let drawn = recoloured(&world, face, index, 1234, || palette);
            assert_eq!((drawn.albedo, drawn.image), ([0, 0, 0], None), "{index}");
            // Lit as any face, unless the world's colouring held it (E6).
            assert_eq!(drawn.palette_word, None);
            let held = Face {
                palette_word: Some(0x0FF0),
                ..face
            };
            assert_eq!(
                recoloured(&world, held, index, 1234, || palette).palette_word,
                Some(0)
            );
        }
        let other = recoloured(&world, face, 0, 1234, || panic!("not asked"));
        assert_eq!((other.albedo, other.image), ([146, 138, 100], Some(3)));
    }
}
