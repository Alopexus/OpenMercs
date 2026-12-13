//! **A mission's face tasks, bound to the faces they rewrite** (G8): every
//! `TSK\0` of type 1 its resources carry, and the run of
//! [`crate::world::MissionWorld::faces`] its node drew. spa2's six cage
//! tasks write surface word 0 (palette entry 0, black against spa2's black
//! sky), 324 star tasks on seven maps twinkle a star through palette entries
//! 88 to 95, and fifteen more blink lights. This project ran no type 1 task
//! before, so the cages were drawn as grey boxes and the stars never
//! twinkled: a missed recovery, in both presets.
//!
//! The text is `mercs_formats::face_task`; the client draws the word each
//! face carries at the mission clock. Drawing only: nothing in the
//! simulation reads a face's word. See `docs/behavior/face-tasks.md`.

use std::collections::HashMap;
use std::ops::Range;

use mercs_formats::face_task::{self, FaceTask};
use mercs_formats::{anim, bwd};

/// The type 1 tasks one resource carries, with their chunk offsets and
/// intervals (the chunk's `+0x0A`, the low half of the task parameter), in
/// chunk order.
#[must_use]
pub fn face_tasks_of(content: &[u8]) -> Vec<(u64, i32, FaceTask)> {
    let Ok(file) = bwd::parse(content) else {
        return Vec::new();
    };
    file.chunks
        .iter()
        .filter(|chunk| chunk.tag == "TSK\0")
        .filter_map(|chunk| {
            let start = usize::try_from(chunk.offset).ok()?.checked_add(8)?;
            let end = start.checked_add(usize::try_from(chunk.size).ok()?.checked_sub(8)?)?;
            let task = anim::parse_task(content.get(start..end)?).ok()?;
            if task.task_type != face_task::FACE_TASK_TYPE {
                return None;
            }
            let interval = i32::from(task.task_parameter as u16 as i16);
            face_task::parse_face_task(&task.text).map(|parsed| (chunk.offset, interval, parsed))
        })
        .collect()
}

/// One face task bound to its node's faces.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BoundFaceTask {
    /// The resource, upper-cased, and the node's authored key.
    pub resource: String,
    pub key: i16,
    pub interval: i32,
    /// Ticks added to the clock before the task reads it: 0 as both builds
    /// run it; set only by [`FaceTasks::retime`] (wave 5, E8: Enhanced
    /// blinks sol1's beacons out of step).
    pub phase: i32,
    pub task: FaceTask,
    /// The node's own faces in the world, face `i` of its model at
    /// `faces.start + i`.
    pub faces: Range<usize>,
}

/// **Every face task of a mission, bound**, with a face index's task found
/// in one lookup. Empty for a mission with none, which is every mission but
/// 21 resources' scenes.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FaceTasks {
    pub bound: Vec<BoundFaceTask>,
    /// Tasks whose node drew no face in the world (hidden at load, a
    /// backdrop placement, or no such node).
    pub unbound: Vec<(String, i32)>,
    /// World face index to its task in [`Self::bound`]; a later task on the
    /// same node writes over an earlier one, as the original's ticks do in
    /// list order.
    by_face: HashMap<usize, usize>,
}

impl FaceTasks {
    /// Bind every type 1 task in `closure` to the faces `placement_faces`
    /// says its node drew.
    #[must_use]
    pub fn bind(
        closure: &[(String, Vec<u8>)],
        placement_faces: &HashMap<(String, i16), Range<usize>>,
    ) -> Self {
        let mut tasks = Self::default();
        for (name, content) in closure {
            let resource = name.to_ascii_uppercase();
            for (_, interval, task) in face_tasks_of(content) {
                let faces = i16::try_from(task.node_key)
                    .ok()
                    .and_then(|key| placement_faces.get(&(resource.clone(), key)).cloned());
                match faces {
                    Some(faces) if !faces.is_empty() => {
                        let at = tasks.bound.len();
                        for index in faces.clone() {
                            tasks.by_face.insert(index, at);
                        }
                        tasks.bound.push(BoundFaceTask {
                            resource: resource.clone(),
                            key: task.node_key as i16,
                            interval,
                            phase: 0,
                            task,
                            faces,
                        });
                    }
                    _ => tasks.unbound.push((resource.clone(), task.node_key)),
                }
            }
        }
        tasks
    }

    /// Whether a face task rewrites world face `index`.
    #[must_use]
    pub fn covers(&self, index: usize) -> bool {
        self.by_face.contains_key(&index)
    }

    /// **The surface word world face `index` carries at `clock`**, or
    /// `None` for a face no task rewrites.
    #[must_use]
    pub fn word(&self, index: usize, clock: i32) -> Option<u16> {
        let bound = self.bound.get(*self.by_face.get(&index)?)?;
        Some(bound.task.word_at(
            clock.saturating_add(bound.phase),
            bound.interval,
            index - bound.faces.start,
        ))
    }

    /// **The task that rewrites world face `index`**, if any.
    #[must_use]
    pub fn task_of(&self, index: usize) -> Option<&BoundFaceTask> {
        self.bound.get(*self.by_face.get(&index)?)
    }

    /// **Retime the task that rewrites world face `index`**: its `interval`
    /// (at least one tick) and a `phase` added to the clock it reads. A
    /// presentation departure the client asks for (wave 5, E8: sol1's
    /// beacons out of step under Enhanced); both builds run every task at its
    /// authored interval on the mission clock. Whether a task covers the face.
    pub fn retime(&mut self, index: usize, interval: i32, phase: i32) -> bool {
        let Some(&at) = self.by_face.get(&index) else {
            return false;
        };
        let Some(bound) = self.bound.get_mut(at) else {
            return false;
        };
        bound.interval = interval.max(1);
        bound.phase = phase;
        true
    }

    /// How many world faces the tasks rewrite.
    #[must_use]
    pub fn face_count(&self) -> usize {
        self.by_face.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tsk(text: &str, task_type: i16, interval: i16) -> Vec<u8> {
        let mut body = task_type.to_le_bytes().to_vec();
        body.extend_from_slice(&interval.to_le_bytes());
        body.extend_from_slice(&0i16.to_le_bytes());
        body.extend_from_slice(text.as_bytes());
        body.push(0);
        let mut chunk = b"TSK\0".to_vec();
        chunk.extend_from_slice(&(8 + body.len() as u32).to_le_bytes());
        chunk.extend_from_slice(&body);
        chunk
    }

    fn resource(chunks: &[Vec<u8>]) -> Vec<u8> {
        let body: Vec<u8> = chunks.concat();
        let mut content = b"BWD\0".to_vec();
        content.extend_from_slice(&(12 + body.len() as u32).to_le_bytes());
        content.extend_from_slice(&0x1000u32.to_le_bytes());
        content.extend(body);
        content
    }

    /// A resource's face tasks are its type 1 chunks, with their intervals;
    /// a spin task and a sound task beside them are not.
    #[test]
    fn a_resources_face_tasks_are_its_type_1_chunks() {
        let content = resource(&[
            tsk("3;0", 1, 10),
            tsk("8;0,0,90,1.0", 0, 0),
            tsk("4;50000,windmill,10", 4, 0),
            tsk("12;88,92,93,94,95", 1, 13),
        ]);
        let tasks = face_tasks_of(&content);
        assert_eq!(tasks.len(), 2, "{tasks:?}");
        assert_eq!((tasks[0].1, tasks[0].2.node_key), (10, 3));
        assert_eq!((tasks[1].1, tasks[1].2.frames.len()), (13, 5));
    }

    /// Bound, each face of the node carries its own frame; a face of
    /// another node carries none, and a task whose node drew nothing is
    /// unbound.
    #[test]
    fn bound_faces_carry_their_frames() {
        let name = "BET2STAR".to_string();
        let content = resource(&[tsk("1;88,92,93,94,95", 1, 10), tsk("9;8,10", 1, 5)]);
        let mut placements = HashMap::new();
        placements.insert(("BET2STAR".to_string(), 1i16), 40..42);
        placements.insert(("BET2STAR".to_string(), 2i16), 42..43);
        let tasks = FaceTasks::bind(&[(name, content)], &placements);
        assert_eq!(tasks.bound.len(), 1);
        assert_eq!(tasks.unbound, vec![("BET2STAR".to_string(), 9)]);
        assert_eq!(tasks.face_count(), 2);
        assert!(tasks.covers(41) && !tasks.covers(42));
        assert_eq!(tasks.word(40, 0), Some(0x580));
        assert_eq!(tasks.word(41, 0), Some(0x5C0));
        assert_eq!(tasks.word(40, 20), Some(0x5D0));
        assert_eq!(tasks.word(42, 0), None);
    }

    /// **A retimed task** reads the clock its phase moves at its new
    /// interval; a face no task covers is not retimed; as bound, a task's
    /// phase is 0 (both builds').
    #[test]
    fn a_retimed_task_reads_its_own_clock() {
        let name = "SOL1ARE2".to_string();
        let content = resource(&[tsk("1;0,0,0,0,0,0,0,0,63,63,63,63,63,63,63,63", 1, 3)]);
        let mut placements = HashMap::new();
        placements.insert(("SOL1ARE2".to_string(), 1i16), 101..102);
        let mut tasks = FaceTasks::bind(&[(name, content)], &placements);
        assert_eq!(
            tasks.task_of(101).map(|t| (t.interval, t.phase)),
            Some((3, 0))
        );
        // As authored: dark for 24 ticks, lit (entry 63, word 0x3F0) from 24.
        assert_eq!(tasks.word(101, 23), Some(0));
        assert_eq!(tasks.word(101, 24), Some(0x3F0));
        assert!(tasks.retime(101, 5, 29));
        assert!(!tasks.retime(100, 5, 29));
        // (11 + 29) / 5 = 8: lit from tick 11, dark again from 51.
        assert_eq!(tasks.word(101, 10), Some(0));
        assert_eq!(tasks.word(101, 11), Some(0x3F0));
        assert_eq!(tasks.word(101, 50), Some(0x3F0));
        assert_eq!(tasks.word(101, 51), Some(0));
        assert!(tasks.retime(101, 0, 0));
        assert_eq!(tasks.task_of(101).map(|t| t.interval), Some(1));
    }
}
