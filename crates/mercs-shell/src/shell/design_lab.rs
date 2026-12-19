//! **A design's working copy in the campaign's own Mechlab** (tester
//! feedback item 31, the owner on 17 December 2026: "match the way that the
//! mechlab works in the campaign shell within the mech bay, not adding an
//! entirely new mechlab design").
//!
//! Instant Action and the multiplayer page edit a copy of a Mech outside any
//! career. This is the co-op player's lab's way of doing it ([`Shell::coop_lab`]):
//! a shell over a scratch career that holds only that Mech, opened at the
//! MechLab, its tab bar hidden, so the room and the Mechlab screen are the
//! career's own. The scratch career flies in Mercenary mode, where the lab
//! charges nothing and fitting a part does not use it up, so its inventory is
//! a catalogue. The edits made are recorded as every lab's are
//! ([`Shell::lab_edits`]); the client keeps them as the design.
//!
//! The screen's bottom bar is the working copy's thin frame: APPLY, SAVE AS,
//! IMPORT and CANCEL are asked for here ([`Shell::ask_design_lab`]) and
//! answered by the client, which owns the design and its files.

use super::*;

/// What the working copy's frame asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DesignAsk {
    /// Put this copy in the slot it was opened for.
    Apply,
    SaveAs,
    Import,
    /// Leave, asking first when there are edits.
    Cancel,
}

/// The state of a shell made by [`Shell::design_lab`].
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DesignLab {
    /// Whose slot the copy is for: YOU, FRIEND 1, YOUR PREFERENCE.
    pub slot: String,
    /// The stock design it was made from, by name.
    pub base: String,
    asked: Option<DesignAsk>,
}

impl Shell {
    /// **A design's working copy**: a shell over a scratch career holding
    /// `mech` alone and `inventory` as its parts, opened at the MechLab on
    /// that Mech, its tab bar hidden. Nothing here is committed or saved;
    /// its saves go to `store`, the caller's own folder.
    #[must_use]
    pub fn design_lab(
        store: SaveStore,
        mech: Mech,
        inventory: Vec<mercs_campaign::career::Item>,
        slot: &str,
        base: &str,
    ) -> Shell {
        let mut career = Career::new(Mode::Mercenary, "working copy", "Working copy", "Pilot", 0);
        career.inventory = inventory;
        career.hangar = vec![mech];
        let mut shell = Shell::new(store);
        shell.career = Some(career);
        shell.screen = Screen::MechLab;
        shell.selection.mech = 0;
        shell.lab_choosing = false;
        shell.design_lab = Some(DesignLab {
            slot: slot.to_owned(),
            base: base.to_owned(),
            asked: None,
        });
        shell.begin_mechlab();
        shell
    }

    /// The working copy's state, when this shell is one.
    #[must_use]
    pub fn design_lab_state(&self) -> Option<&DesignLab> {
        self.design_lab.as_ref()
    }

    /// The frame's button pressed. Nothing happens here: the client takes it.
    pub fn ask_design_lab(&mut self, ask: DesignAsk) {
        if let Some(lab) = &mut self.design_lab {
            lab.asked = Some(ask);
        }
    }

    /// What the frame asked for, taken once.
    pub fn take_design_ask(&mut self) -> Option<DesignAsk> {
        self.design_lab.as_mut().and_then(|lab| lab.asked.take())
    }

    /// **An edit made again on the working copy**, as the Mechlab makes one:
    /// how a design opened for more editing reaches the state it was saved
    /// in, with its edits on record from the first.
    pub fn lab_replay(&mut self, edit: mercs_campaign::coop::LabEdit) -> Result<(), String> {
        let before = self.lab_edits.len();
        // A stored edit is done again under the rules it was made under
        // (`WorkingCopy::first_sink_deciding`, `kind_cleared_by_hand`); the
        // player's own are not.
        if let Some(working) = &mut self.lab_working {
            working.set_first_sink_deciding(true);
            working.set_kind_cleared_by_hand(true);
        }
        let _ = self.mutate_lab(edit);
        if let Some(working) = &mut self.lab_working {
            working.set_first_sink_deciding(false);
            working.set_kind_cleared_by_hand(false);
        }
        if self.lab_edits.len() == before + 1 {
            Ok(())
        } else {
            Err(self
                .notice
                .take()
                .unwrap_or_else(|| "The lab refused an edit of this design.".to_owned()))
        }
    }

    /// The Mech on the lab's bench as it stands, edits and all.
    #[must_use]
    pub fn lab_bench(&self) -> Option<&Mech> {
        self.lab_working.as_ref().map(|working| &working.mech)
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{NoSource, bay};
    use super::*;

    /// **BACK in a design's working copy is its CANCEL** (Escape, a pad's B,
    /// Android's Back): the frame is asked, which leaves at once or asks
    /// about the edits first. It never takes the lab's scratch career to its
    /// own Starport, which left the player on a career that is nobody's,
    /// with the working copy still holding the player's own shell.
    #[test]
    fn back_in_a_working_copy_asks_its_cancel() {
        let mut bay = bay(0, 1);
        let mech = bay.contract.take().unwrap().offered.mechs.remove(0);
        let store = SaveStore::new(std::env::temp_dir().join("mercs-design-lab-back"));
        for edited in [false, true] {
            let mut lab = Shell::design_lab(store.clone(), mech.clone(), Vec::new(), "YOU", "Base");
            if edited {
                let _ = lab.lab_group_fire(1, true);
                assert_eq!(lab.lab_edits().len(), 1);
            }
            let _ = lab.back();
            assert_eq!(
                lab.screen,
                Screen::MechLab,
                "edited {edited}: still the lab"
            );
            assert_eq!(lab.take_design_ask(), Some(DesignAsk::Cancel));
            assert_eq!(lab.lab_edits().len(), usize::from(edited), "the edits kept");
            assert!(lab.lab_bench().is_some());
            assert!(lab.notice.is_none(), "{:?}", lab.notice);
            assert!(!lab.mechlab_view(&NoSource).choosing);
        }
    }
}
