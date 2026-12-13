//! **The state entry's two other writes of the order flags** (wave 5's
//! R19s; `RULE` version 77 and ADR 0099's section 6, placeholders; the
//! owner, asked whether to build both builds' two writes R19r left out: "Yes,
//! build those too as a recovery.").
//!
//! **A recovery, in both presets.** Both builds' state change
//! (`0x1000AF67`) runs one function for the exit and the entry, 16-bit
//! `0x1000A5E5` and 8-bit `0x10007000`, called with the actor and the state it
//! enters. Between the exit (the dormant bit's test at its head) and the
//! entry's switch (`0x1000A9FB`, 8-bit `0x100072B4`, thirteen entries indexed
//! by the state plus one) it makes two writes to the order flags, `+0x17E`,
//! that this project did not:
//!
//! - **the lance mask**: when the state entered is not `attack` (3) and the
//!   actor's group (`+0x08`) is the local player's object's
//!   (`[0x1025F2E0 + [0x100AEA48] * 4] + 0x08`, 8-bit `0x10195BA0` and
//!   `0x1008B9D0`), `+0x17E &= 3` (16-bit `0x1000A61C`-`0x1000A651`, 8-bit
//!   `0x10007027`-`0x1000704C`). It keeps bits 0-1, the two the reactive
//!   acquisition, the reactive search and the group's engage-on-sighting
//!   read, and clears every other: `0x10`, an order's bit, which the exit
//!   arms of `target`, `recon` and `patrol` test before report 10 (16-bit
//!   `0x1000A57E`, `0x1000A532`, `0x1000A4B5`; 8-bit `0x10006F34`-`0x10006FAE`),
//!   and `0x40`, the record's, which the acquisition's preset path tests on
//!   the peer that already claims the attacker (16-bit `0x10008B1C`, 8-bit
//!   `0x10005854`); `0x20`, the engage-on-sighting's, has no reader in either
//!   build. **No reader of those bits is built in this project**: report
//!   10's arm is empty and unbuilt, and the acquisition's preset path (actor
//!   `+0x1A8`, [`crate::pilot::BehaviourPreset::field_1a8`]) is not built, so
//!   the mask changes the flags this project carries and nothing an actor
//!   does;
//! - **`dead`'s latch**: state 11's arm writes `+0x17E = 1`, whole, and falls
//!   into `shutdown`'s (16-bit `0x1000A78E`, 8-bit `0x10007130`), as `flee`'s
//!   does (R19r, [`crate::player_attack::PlayerAttack::latches_flee`]). The
//!   reactive acquisition returns on bit 0 before its scan (16-bit
//!   `0x10008A5E`, 8-bit `0x100057D7`), and the reactive search (opcode 7)
//!   and the engage-on-sighting refuse an actor on bits 0-1. What follows the
//!   entry decides whether the bit lasts: **the player's Shutdown order**
//!   writes the flags to 0 before the change and `|= 0x12` after it (16-bit
//!   `0x1000B6EA`, `0x1000B77D`-`0x1000B789`; 8-bit `0x10007CAD`,
//!   `0x10007D01`-`0x10007D09`), so a lancemate ordered to shut down holds
//!   `0x13` and **stays deaf to whoever attacks it until it is ordered
//!   again**; a record change to kind `0x800` or `0x10` clears bits 0-1 and
//!   sets the record's after the change (`0x1000BC46`), so a group a record
//!   holds in state 11 keeps the record's bits and wakes when shot as
//!   before; a table rule into 11 keeps it.
//!
//! The mask runs before the entry's switch, so `flee`'s and `dead`'s writes
//! of 1 stand after it in both builds, as here.
//!
//! **This project's rule before** ([`EntryFlags::Before`]): neither write.
//! Every recording made before `RULE` version 77 and
//! `MERCS_ENTRY_FLAGS=before`.

use crate::ai::AiState;
use crate::mission_runtime::MissionRuntime;

/// Whether the state entry makes both builds' two writes of the order flags.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum EntryFlags {
    /// This project's rule before: neither write. Every recording before
    /// `RULE` version 77 (a placeholder), and `MERCS_ENTRY_FLAGS=before`.
    Before,
    /// **Both builds'**: the lance mask and `dead`'s latch. Both columns.
    #[default]
    BothBuilds,
}

/// The order flags `dead`'s entry writes, whole: bit 0, which the reactive
/// acquisition returns on.
pub const DEAD_ORDER_FLAGS: u16 = 1;

/// The bits the lance mask keeps: the two the acquisition, the reactive
/// search and the engage-on-sighting read.
pub const LANCE_ENTRY_MASK: u16 = 3;

impl EntryFlags {
    /// Whether entering state 11 writes [`DEAD_ORDER_FLAGS`].
    #[must_use]
    pub fn latches_dead(self) -> bool {
        matches!(self, Self::BothBuilds)
    }

    /// Whether a member of the player's group entering any state but
    /// `attack` keeps only [`LANCE_ENTRY_MASK`] of its flags.
    #[must_use]
    pub fn masks_lance(self) -> bool {
        matches!(self, Self::BothBuilds)
    }
}

/// **Both writes, per opportunity**, counted under either rule from the same
/// flight: what each write would do and what the actor did next.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Tally {
    /// Entries into state 11, every route (a record, an order, a rule).
    pub dead_entries: u64,
    /// Of those, by a member of the player's group.
    pub dead_entries_lance: u64,
    /// Of those, entries that wrote [`DEAD_ORDER_FLAGS`] (the rule in force).
    pub dead_latched: u64,
    /// Actor-ticks an AI actor spent in state 11 at its reactive
    /// acquisition.
    pub dead_ticks: u64,
    /// Of those, ticks its bit 0 was set: deaf to the acquisition.
    pub dead_ticks_deaf: u64,
    /// **Ticks an actor in state 11 was attacked**: the acquisition's scan
    /// finds an actor in `attack` against it, on another side (whatever its
    /// flags, so both rules count the same opportunities).
    pub dead_attacked: u64,
    /// Of those, by the player.
    pub dead_attacked_by_player: u64,
    /// Of those, on a member of the player's group.
    pub dead_attacked_lance: u64,
    /// Of those, refused on bit 0: it stayed in 11.
    pub dead_refused: u64,
    /// Of those, the acquisition took it out of 11 into `target`.
    pub dead_reacted: u64,
    /// The group's engage-on-sighting sent an actor in state 11 to `target`.
    pub dead_dispatched: u64,
    /// Exits from state 11, every route.
    pub dead_exits: u64,
    /// Entries by a member of the player's group into a state other than
    /// `attack`: the mask's opportunities.
    pub mask_entries: u64,
    /// Of those, entries where the mask (applied or not) would change the
    /// flags: some bit above bit 1 was set.
    pub mask_would_change: u64,
    /// Of those, entries where it did (the rule in force).
    pub mask_changed: u64,
    /// Every bit the mask would have cleared, ORed.
    pub mask_bits: u16,
}

/// Where and when an event happened: the tick, the AI actor's index and its
/// group.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct At {
    pub tick: i32,
    pub actor: usize,
    pub group: u8,
}

/// One traced event, for the report's examples.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Example {
    pub at: At,
    pub what: Event,
    /// The order flags before and after the event.
    pub flags: (u16, u16),
}

/// What an [`Example`] records.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Event {
    /// Entered state 11 from the state given.
    EnteredDead(i16),
    /// Attacked in state 11; `true` when by the player; `reacted` when the
    /// acquisition took it out.
    AttackedInDead { by_player: bool, reacted: bool },
    /// The engage-on-sighting sent it out of 11.
    Dispatched,
    /// Left state 11 for the state given.
    LeftDead(i16),
    /// The lance mask cleared these bits, entering the state given.
    Masked { state: i16, cleared: u16 },
}

/// The tally and the first examples of each kind.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Marks {
    pub tally: Tally,
    pub examples: Vec<Example>,
}

/// How many examples of each kind a run keeps.
const EXAMPLES: usize = 24;

impl Marks {
    fn note(&mut self, example: Example) {
        let kind = std::mem::discriminant(&example.what);
        let kept = self
            .examples
            .iter()
            .filter(|e| std::mem::discriminant(&e.what) == kind)
            .count();
        if kept < EXAMPLES {
            self.examples.push(example);
        }
    }

    /// An actor in state 11 at its reactive acquisition, `attacker` naming
    /// what the scan finds (`Some(true)` the player).
    pub fn dead_tick(&mut self, at: At, lance: bool, flags: u16, attacker: Option<bool>) {
        self.tally.dead_ticks += 1;
        let deaf = flags & 1 != 0;
        if deaf {
            self.tally.dead_ticks_deaf += 1;
        }
        let Some(by_player) = attacker else {
            return;
        };
        self.tally.dead_attacked += 1;
        if by_player {
            self.tally.dead_attacked_by_player += 1;
        }
        if lance {
            self.tally.dead_attacked_lance += 1;
        }
        if deaf {
            self.tally.dead_refused += 1;
            self.note(Example {
                at,
                what: Event::AttackedInDead {
                    by_player,
                    reacted: false,
                },
                flags: (flags, flags),
            });
        }
    }

    /// The acquisition took an attacked actor out of state 11.
    pub fn dead_reacted(&mut self, at: At, by_player: bool, flags: u16) {
        self.tally.dead_reacted += 1;
        self.note(Example {
            at,
            what: Event::AttackedInDead {
                by_player,
                reacted: true,
            },
            flags: (flags, flags),
        });
    }

    /// The engage-on-sighting sent an actor in state 11 to `target`.
    pub fn dead_dispatched(&mut self, at: At, flags: u16) {
        self.tally.dead_dispatched += 1;
        self.note(Example {
            at,
            what: Event::Dispatched,
            flags: (flags, flags),
        });
    }

    /// One line, for a replay check's log and the census.
    #[must_use]
    pub fn summary(&self) -> String {
        let t = &self.tally;
        format!(
            "entries into 11 {} (lance {}, latched {}); ticks in 11 {} (deaf {}); attacked in 11 {} (by the player {}, lance {}; refused {}, reacted {}); dispatched from 11 {}; exits from 11 {}; lance mask: entries {}, would change {}, changed {}, bits {:#06x}",
            t.dead_entries,
            t.dead_entries_lance,
            t.dead_latched,
            t.dead_ticks,
            t.dead_ticks_deaf,
            t.dead_attacked,
            t.dead_attacked_by_player,
            t.dead_attacked_lance,
            t.dead_refused,
            t.dead_reacted,
            t.dead_dispatched,
            t.dead_exits,
            t.mask_entries,
            t.mask_would_change,
            t.mask_changed,
            t.mask_bits,
        )
    }

    /// The examples, one a line.
    #[must_use]
    pub fn report(&self) -> String {
        let mut out = String::new();
        for e in &self.examples {
            out.push_str(&format!(
                "entry flags: tick {} AI {} group {} {:?} flags {:#06x} -> {:#06x}\n",
                e.at.tick, e.at.actor, e.at.group, e.what, e.flags.0, e.flags.1
            ));
        }
        out
    }
}

/// **The entry's two writes**, in both builds' place: after the exit and
/// before the entry's arms, so `flee`'s write of 1 stands after the mask.
/// Called from the state change with the state the actor left and the one it
/// enters (the same for a re-entry, which both builds treat as a change).
pub(crate) fn enter(runtime: &mut MissionRuntime, index: usize, left: i16, state: i16) {
    let rule = runtime.entry_flags;
    let group = runtime.ai[index].group;
    let at = At {
        tick: runtime.tick,
        actor: index,
        group,
    };
    let lance = group == runtime.pilots[0].group;
    let before = runtime.ai[index].order_flags;
    let mut flags = before;
    let marks = &mut runtime.entry_flag_marks;
    if lance && state != AiState::Attack as i16 {
        marks.tally.mask_entries += 1;
        let cleared = flags & !LANCE_ENTRY_MASK;
        if cleared != 0 {
            marks.tally.mask_would_change += 1;
            marks.tally.mask_bits |= cleared;
            if rule.masks_lance() {
                marks.tally.mask_changed += 1;
                flags &= LANCE_ENTRY_MASK;
            }
            marks.note(Example {
                at,
                what: Event::Masked { state, cleared },
                flags: (before, flags),
            });
        }
    }
    let dead = AiState::Dead as i16;
    if left == dead && state != dead {
        marks.tally.dead_exits += 1;
        marks.note(Example {
            at,
            what: Event::LeftDead(state),
            flags: (before, flags),
        });
    }
    if state == dead {
        marks.tally.dead_entries += 1;
        if lance {
            marks.tally.dead_entries_lance += 1;
        }
        if rule.latches_dead() {
            marks.tally.dead_latched += 1;
            flags = DEAD_ORDER_FLAGS;
        }
        marks.note(Example {
            at,
            what: Event::EnteredDead(left),
            flags: (before, flags),
        });
    }
    runtime.ai[index].order_flags = flags;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_writes_are_both_builds_and_neither_before() {
        assert!(EntryFlags::BothBuilds.latches_dead());
        assert!(EntryFlags::BothBuilds.masks_lance());
        assert!(!EntryFlags::Before.latches_dead());
        assert!(!EntryFlags::Before.masks_lance());
        assert_eq!(EntryFlags::default(), EntryFlags::BothBuilds);
        // The mask keeps exactly the bits the acquisition, opcode 7 and the
        // engage-on-sighting read, and `dead`'s value sets the one the
        // acquisition returns on.
        assert_eq!(
            LANCE_ENTRY_MASK,
            crate::acquisition::REACTIVE_SUPPRESSING_FLAGS
        );
        assert_eq!(DEAD_ORDER_FLAGS & 1, 1);
        assert_eq!(DEAD_ORDER_FLAGS, crate::player_attack::FLEE_ORDER_FLAGS);
    }
}
