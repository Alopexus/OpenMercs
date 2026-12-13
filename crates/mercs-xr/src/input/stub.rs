//! **Where the session's reading comes in.** The OpenXR session's reader is
//! `session::controllers::SessionReader`; [`ScriptedReader`] stands in for
//! it, so the map, the schemes and the client's seam are tested end to end
//! without a headset.

use super::mapping::ActionSnapshot;
use std::collections::VecDeque;

/// **What reads the action set once a frame**: `xrSyncActions` on the
/// [`ACTION_SET`](super::ACTION_SET), then each action's state into an
/// [`ActionSnapshot`], stamped with the reader's clock. The OpenXR session
/// implements it (`session::controllers::SessionReader`); a test uses
/// [`ScriptedReader`].
pub trait ActionReader {
    fn read(&mut self) -> ActionSnapshot;
}

/// **The stand-in session**: plays its snapshots back one a read, then holds
/// the last one, as a player holding still would.
#[derive(Debug, Clone, Default)]
pub struct ScriptedReader {
    frames: VecDeque<ActionSnapshot>,
    last: ActionSnapshot,
}

impl ScriptedReader {
    #[must_use]
    pub fn new(frames: impl IntoIterator<Item = ActionSnapshot>) -> Self {
        Self {
            frames: frames.into_iter().collect(),
            last: ActionSnapshot::default(),
        }
    }

    /// Queue another snapshot after those still waiting.
    pub fn push(&mut self, snapshot: ActionSnapshot) {
        self.frames.push_back(snapshot);
    }
}

impl ActionReader for ScriptedReader {
    fn read(&mut self) -> ActionSnapshot {
        if let Some(next) = self.frames.pop_front() {
            self.last = next;
        }
        self.last.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::super::{Action, ActionValue};
    use super::*;

    #[test]
    fn plays_back_then_holds_the_last() {
        let mut pressed = ActionSnapshot::connected();
        pressed
            .set(Action::South, ActionValue::Boolean(true))
            .unwrap();
        let mut reader = ScriptedReader::new([ActionSnapshot::connected(), pressed.clone()]);
        assert_eq!(reader.read(), ActionSnapshot::connected());
        assert_eq!(reader.read(), pressed);
        assert_eq!(reader.read(), pressed);
        reader.push(ActionSnapshot::default());
        assert!(!reader.read().connected);
    }

    #[test]
    fn an_empty_script_reads_disconnected() {
        assert_eq!(ScriptedReader::default().read(), ActionSnapshot::default());
    }
}
