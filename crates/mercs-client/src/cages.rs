//! **spa2's cages unseen, and what stands in them** (wave 5's G9; the
//! owner's Q20 of stage 7: "the cubes containing them are still visible
//! before the dropship 'drops' them off. So we still need to hide those
//! cubes").
//!
//! Both builds run spa2's six face tasks (`"3;0"` to `"8;0"`, every 10
//! ticks), which draw both parts of each cage flat in palette entry 0,
//! black (G8, [`crate::face_tasks`]): a black box against spa2's black sky,
//! and the Merc Mech standing on the plate inside it hidden by its faces.
//! This client draws the stars of the void behind (S10) and Titanium's
//! nebula panels, so a black box hides them and is seen, a square of night
//! in front of the nebula from the player's start. **Unseen in both
//! presets, drawing only**:
//! - a face whose face task paints it palette entry 0 on every frame is not
//!   drawn. Over the archive that is exactly spa2's six tasks, the 36 faces
//!   of its three cages (`face_task_census`); the collider, the support and
//!   the path are untouched, so the plate still holds its Mech up;
//! - and an actor standing on a cage that still holds it
//!   (`mercs_sim::spa2_repairs::CageDrops::caged`) is not drawn, as the
//!   black box around it hid it: each Merc Mech is first seen as it falls
//!   from under the carrier.
//!
//! `MERCS_CAGES=black` draws both as G8 left them (the control).

use std::sync::OnceLock;

use mercs_app::world::MissionWorld;
use mercs_formats::face_task::class0_palette_index;
use mercs_sim::mission_runtime::MissionRuntime;

/// `MERCS_CAGES`: `black` draws the cages black and their Mechs in them.
pub const LEVER: &str = "MERCS_CAGES";

/// Whether the cages and what they hold go unseen: yes unless
/// `MERCS_CAGES=black`.
#[must_use]
pub fn unseen() -> bool {
    static UNSEEN: OnceLock<bool> = OnceLock::new();
    *UNSEEN.get_or_init(|| {
        !std::env::var(LEVER).is_ok_and(|v| {
            matches!(
                v.trim().to_ascii_lowercase().as_str(),
                "black" | "off" | "drawn" | "g8"
            )
        })
    })
}

/// **Mark every face a face task paints the void's black as skipped**:
/// palette entry 0 on every frame.
pub fn skip_faces(world: &MissionWorld, skipped: &mut [bool]) {
    if !unseen() {
        return;
    }
    for range in void_faces(world) {
        if let Some(faces) = skipped.get_mut(range) {
            faces.fill(true);
        }
    }
}

/// The world faces of every face task whose frames all draw palette entry
/// 0.
fn void_faces(world: &MissionWorld) -> impl Iterator<Item = std::ops::Range<usize>> + '_ {
    world
        .face_tasks
        .bound
        .iter()
        .filter(|bound| {
            bound
                .task
                .frames
                .iter()
                .all(|&word| class0_palette_index(word) == 0)
        })
        .map(|bound| bound.faces.clone())
}

/// **Whether the placed actor at `index` is left undrawn**: it stands on a
/// cage that still holds it.
#[must_use]
pub fn hides_actor(runtime: &MissionRuntime, index: usize) -> bool {
    unseen() && runtime.cage_drops.caged(index)
}

/// One line for the load log, when the mission has such faces.
#[must_use]
pub fn describe(world: &MissionWorld) -> Option<String> {
    let faces: usize = void_faces(world).map(|range| range.len()).sum();
    (faces > 0).then(|| {
        format!(
            "cages: {faces} faces painted the void's black {}, and what stands in a cage that \
             holds it {} ({LEVER}=black draws them)",
            if unseen() { "not drawn" } else { "drawn" },
            if unseen() { "unseen" } else { "drawn" },
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn world_with(frames: &str) -> MissionWorld {
        let name = "SPA2ARE5".to_string();
        let mut body = 1i16.to_le_bytes().to_vec();
        body.extend_from_slice(&10i16.to_le_bytes());
        body.extend_from_slice(&0i16.to_le_bytes());
        body.extend_from_slice(format!("3;{frames}\0").as_bytes());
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

    /// A cage's six faces, painted entry 0 on its one frame, are skipped;
    /// the face before them and a blinker's faces are not.
    #[test]
    fn a_face_painted_the_void_s_black_is_skipped() {
        let world = world_with("0");
        let mut skipped = vec![false; 8];
        skip_faces(&world, &mut skipped);
        assert_eq!(
            skipped,
            [false, true, true, true, true, true, true, false],
            "the cage's six"
        );
        let blinker = world_with("0,63");
        let mut skipped = vec![false; 8];
        skip_faces(&blinker, &mut skipped);
        assert!(skipped.iter().all(|s| !s), "a blinker is drawn");
        assert!(describe(&world).is_some_and(|line| line.starts_with("cages: 6 faces")));
        assert!(describe(&blinker).is_none());
    }
}
