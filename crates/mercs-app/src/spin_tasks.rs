//! **A resource's spin tasks** (W8): every `TSK\0` of type 0 it carries, a
//! node turned about its own axes at a steady rate. The only six in the
//! archive are `iva1are1`'s, the wind turbines' blades.
//!
//! The text is `mercs_formats::spin_task`; the turn `mercs_sim::spin_motion`;
//! the client's `turbines` binds each to its node and draws it. See
//! `docs/behavior/spin-tasks.md`.

use mercs_formats::spin_task::{self, SpinTask};
use mercs_formats::{anim, bwd};

/// The type 0 tasks one resource carries, with their chunk offsets, in
/// chunk order.
#[must_use]
pub fn spin_tasks_of(content: &[u8]) -> Vec<(u64, SpinTask)> {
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
            (task.task_type == spin_task::SPIN_TASK_TYPE)
                .then(|| spin_task::parse_spin_task(&task.text))
                .flatten()
                .map(|parsed| (chunk.offset, parsed))
        })
        .collect()
}

/// `MERCS_SPIN_TASKS`: `authored` turns every spin task as the archive
/// authors it, blade 26 at the original's 1,201 degrees a second.
pub const AUTHORED_LEVER: &str = "MERCS_SPIN_TASKS";

/// **One spin task the authors mistyped, and what they meant** (W9, the
/// owner's Q7 of stage 3: "lets correct it"): the resource, the task as the
/// recovered scan reads it, and the task as corrected.
#[derive(Debug, Clone, PartialEq)]
pub struct Correction {
    pub resource: &'static str,
    pub read: SpinTask,
    pub meant: SpinTask,
    pub why: &'static str,
}

/// **The corrections, both presets.** `iva1are1`'s sixth task,
/// `"26;0,0,1201.0"`, lacks the comma its five siblings carry
/// (`"24;0,0,90,1.0"`), so both builds read 1,201 degrees a period and no
/// period, and blade 26 turns ten times as fast as every other blade. The
/// authors meant `120,1.0`, the rate of the faster blade (6 and 17) on each
/// of the other two turbines. Presentation only: the blades turn as drawn
/// (the owner's Q8), so no collider, save or recording sees it.
#[must_use]
pub fn corrections() -> [Correction; 1] {
    [Correction {
        resource: "IVA1ARE1",
        read: SpinTask {
            node_key: 26,
            degrees: [0.0, 0.0, 1201.0],
            period_seconds: None,
        },
        meant: SpinTask {
            node_key: 26,
            degrees: [0.0, 0.0, 120.0],
            period_seconds: Some(1.0),
        },
        why: "blade 26's task is authored without its last comma (\"26;0,0,1201.0\"): 120 degrees a second, as meant",
    }]
}

/// Whether the corrections apply: yes unless `MERCS_SPIN_TASKS=authored`.
#[must_use]
pub fn corrections_wanted() -> bool {
    !std::env::var(AUTHORED_LEVER).is_ok_and(|v| {
        matches!(
            v.trim().to_ascii_lowercase().as_str(),
            "authored" | "original" | "classic" | "off"
        )
    })
}

/// A resource's task as this client turns it: the corrected task where
/// [`corrections`] names exactly what was read, with the correction's
/// reason, and the task as read otherwise.
#[must_use]
pub fn corrected(resource: &str, task: SpinTask) -> (SpinTask, Option<&'static str>) {
    corrections()
        .into_iter()
        .find(|c| c.resource.eq_ignore_ascii_case(resource) && c.read == task)
        .map_or((task, None), |c| (c.meant, Some(c.why)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tsk(text: &str, task_type: i16) -> Vec<u8> {
        let mut body = task_type.to_le_bytes().to_vec();
        body.extend_from_slice(&1u32.to_le_bytes());
        body.extend_from_slice(text.as_bytes());
        body.push(0);
        let mut chunk = b"TSK\0".to_vec();
        chunk.extend_from_slice(&(8 + body.len() as u32).to_le_bytes());
        chunk.extend_from_slice(&body);
        chunk
    }

    /// A resource's spin tasks are its type 0 chunks, and only those: a
    /// sound task beside them is not one.
    #[test]
    fn a_resources_spin_tasks_are_its_type_0_chunks() {
        let mut chunks = tsk("8;0,0,90,1.0", 0);
        chunks.extend(tsk("26;0,0,1201.0", 0));
        chunks.extend(tsk("4;50000,windmill,10", 4));
        let mut content = b"BWD\0".to_vec();
        content.extend_from_slice(&(12 + chunks.len() as u32).to_le_bytes());
        content.extend_from_slice(&0x1000u32.to_le_bytes());
        content.extend(chunks);
        let tasks = spin_tasks_of(&content);
        assert_eq!(tasks.len(), 2, "{tasks:?}");
        assert_eq!(tasks[0].0, 12);
        assert_eq!(tasks[0].1.node_key, 8);
        assert_eq!(tasks[1].1.degrees[2], 1201.0);
    }

    /// Blade 26's task, as the scan reads it, is corrected to 120 degrees a
    /// second; its five siblings, the same text on another resource, and a
    /// task that only resembles it are left as read.
    #[test]
    fn blade_26_turns_at_120_degrees_a_second_and_nothing_else_moves() {
        let read = spin_task::parse_spin_task("26;0,0,1201.0").expect("a task");
        assert_eq!(read.ticks_per_period(), spin_task::TICKS_PER_SECOND);
        let (meant, why) = corrected("iva1are1", read.clone());
        assert!(why.is_some());
        assert_eq!(meant.degrees, [0.0, 0.0, 120.0]);
        assert_eq!(meant.ticks_per_period(), spin_task::TICKS_PER_SECOND);
        assert_eq!(meant.node_key, 26);
        for text in [
            "8;0,0,90,1.0",
            "6;0,0,120,1.0",
            "15;0,0,90,1.0",
            "17;0,0,120,1.0",
            "24;0,0,90,1.0",
            "26;0,0,1201.0,1.0",
        ] {
            let task = spin_task::parse_spin_task(text).expect("a task");
            assert_eq!(corrected("IVA1ARE1", task.clone()), (task, None), "{text}");
        }
        assert_eq!(corrected("IVA2ARE1", read.clone()), (read, None));
    }
}
