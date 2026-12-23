//! The Command Computer: the menu that commands a lance, and what an order is.
//!
//! **Recovered 2026-09-07.** `b` opens an on-screen menu — `COMMAND COMPUTER`,
//! six entries, `(Esc to exit)` — that lists each point with the order it was
//! last given *and the state it is actually in*. The tree and its three tables
//! are authored in the module's data at `0x1008A958`, `0x100895F0`,
//! `0x10089568` and `0x10089678`; see `docs/behavior/command-computer.md`.
//!
//! **The menu and the `ALT` keys are one system.** The six command handlers
//! write an index into `0x1008AC90[point]` and the menu displays that index
//! through [`COMMANDS`], so a key is a shortcut into the state the menu shows.
//! [`LanceCommands`] is that array.
//!
//! **An order is a state change**, not a separate machine: `0x1000B57F` walks
//! the actors a selector yields and drives each through the same transition
//! rules the AI drives itself with — the current state's exit arm, the target,
//! the new state, the merged list. So this module owns the tables and the
//! refusals, and [`crate::ai_rules`] owns the entry it delegates to.

use crate::ai::AiState;

/// One order the menu offers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Order {
    /// The value stored in [`LanceCommands`], and the index into [`COMMANDS`].
    /// It is the number the `ALT` handler writes, not the state.
    pub command: usize,
    /// The short label, as the menu lists a point's current order.
    pub label: &'static str,
    /// The long label, as a point's own submenu offers it.
    pub menu_label: &'static str,
    /// The **state** the order enters, which is the `order` argument of
    /// `0x1000B57F`. `None` for *Engage at Will*, which changes no state.
    pub state: Option<i16>,
    /// What the lancemate says, an index into
    /// [`crate::lance_voices::report_line`]. `None` for *Engage at Will*.
    pub report: Option<i32>,
    /// The selector the order aims at, `0x1000B7AA`'s per-arm word.
    pub target: Aim,
}

/// What an order is aimed at, as the order dispatch's switch builds it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Aim {
    /// The player's own current target, the command block's `+0xDC`.
    PlayersTarget,
    /// A selector resolved through the acquisition search with an unbounded
    /// range — `0x100094AA` sends anything with a high nibble to
    /// `0x100098FF(actor, selector, -3, …)`.
    Selector(u16),
    /// No target at all.
    None,
}

/// The six orders, in the order [`COMMANDS`] lists them.
///
/// **This table is complete.** Every column is recovered: the command index
/// from the `ALT` handlers' writes into `0x1008AC90`, the state and the aim
/// from `0x1000B7AA`'s ten-entry dispatch, the report from `0x100109E2`'s.
pub const ORDERS: [Order; 6] = [
    Order {
        command: 1,
        label: "Engage at Will",
        menu_label: "Engage at Will",
        // The one order that enters no state: it toggles the actor's standing
        // permission to acquire for itself. See [`LancePoint::engage_at_will`].
        state: None,
        report: None,
        target: Aim::None,
    },
    Order {
        command: 2,
        label: "Attack",
        menu_label: "Attack My Target",
        state: Some(AiState::Target as i16),
        report: Some(1),
        target: Aim::PlayersTarget,
    },
    Order {
        command: 3,
        label: "Join Formation",
        menu_label: "Join Formation",
        state: Some(AiState::Follow as i16),
        report: Some(2),
        target: Aim::Selector(0x2201),
    },
    Order {
        command: 4,
        label: "Defend",
        menu_label: "Defend My Target",
        state: Some(AiState::Patrol as i16),
        report: Some(3),
        target: Aim::PlayersTarget,
    },
    Order {
        command: 5,
        label: "Disengage",
        menu_label: "Disengage",
        state: Some(AiState::GoDirect as i16),
        report: Some(4),
        target: Aim::Selector(0x2100),
    },
    Order {
        command: 6,
        label: "Shutdown",
        menu_label: "Shutdown",
        // State 11, which this crate calls `Dead` and the module's own status
        // table calls *Shutdown*. The naming is under review and the number is
        // not: `STARMATE_SHUTDOWN` issues `11`.
        state: Some(11),
        report: Some(9),
        target: Aim::None,
    },
];

/// The command names, `0x100895F0`, indexed by the value a point holds.
pub const COMMANDS: [&str; 8] = [
    "Change Formation",
    "Engage at Will",
    "Attack",
    "Join Formation",
    "Defend",
    "Disengage",
    "Shutdown",
    "No Cmd",
];

/// What a point holds before it has been given anything: `No Cmd`.
pub const NO_COMMAND: usize = 7;

/// The formation names, `0x10089568`.
///
/// Which `FTBL` templates these select is **not recovered**, so nothing here
/// resolves them; they are the labels the menu shows.
/// The label for a group holding no formation this table can name: the last of
/// the seven, and what *Current Form:* draws for an unresolved name.
pub const NO_FORMATION: &str = "No Formation";

/// How many of the seven the *Change Formation* submenu actually offers.
///
/// Six. `No Formation` is a state the label can report and not a thing the menu
/// lets a player choose — the submenu at `0x100899C8` lists `Echelon Left`
/// through `Wedge` and nothing else.
pub const SELECTABLE_FORMATIONS: usize = 6;

pub const FORMATIONS: [&str; 7] = [
    "Echelon Left",
    "Echelon Right",
    "Line Abreast",
    "Line Astern",
    "V Form",
    "Wedge",
    "No Formation",
];

/// The status names, `0x10089678`, indexed by the actor's state **plus one**.
///
/// Index `0` is *None*, for a point with no actor in it. See the document for
/// why the shift is inference and what supports it — nine of the thirteen
/// agree name-for-name with the states this crate derived independently.
pub const STATUS: [&str; 14] = [
    "None",
    "Idle",
    "Avoiding",
    "Targeting",
    "Engaging",
    "Disengaging",
    "In Formation",
    "Reconning",
    "Defending",
    "En Route",
    "Disengaging",
    "Silent",
    "Shutdown",
    "Destroyed",
];

/// The status label for an actor in `state`, or for an empty point.
#[must_use]
pub fn status_label(state: Option<i16>) -> &'static str {
    let Some(state) = state else {
        return STATUS[0];
    };
    usize::try_from(state)
        .ok()
        .and_then(|state| STATUS.get(state + 1))
        .copied()
        .unwrap_or(STATUS[0])
}

/// The lance points the menu addresses, as **formation slots**.
///
/// **The label is one above the slot, and this project had them equal**
/// (2026-09-07). Each point's submenu record carries the addressee it commands
/// at its own `+0x08`, and reading the five of them out of `.data` settles it
/// outright:
///
/// | Menu row | Submenu | Addressee at `+0x08` |
/// |---|---|---:|
/// | `COMMAND ALL` | `0x10089C60` | `0` |
/// | `COMMAND POINT 2` | `0x10089EF8` | `1` |
/// | `COMMAND POINT 3` | `0x1008A190` | `2` |
/// | `COMMAND POINT 4` | `0x1008A428` | `3` |
/// | `COMMAND POINT 5` | `0x1008A6C0` | `4` |
///
/// **The player is Point 1**, standing at slot `0` — his group's first appended
/// spawn, because the leader branch that would move him to slot `4` tests for
/// actor class `2` or `8` and a Mech is class `1`. So his first wingman is slot
/// `1` and the menu calls it *Point 2*.
///
/// Three things corroborate it and one flight found it. The per-point command
/// array `0x1008AC90` opens `[7, 7, 7, 7, 7]` — five entries at
/// [`NO_COMMAND`] — and its reader `0x1000795F` indexes it **by the slot
/// directly**, `[slot * 4 + base]` for `slot < 8`, not by `slot - 1`.
/// [`crate::lance_voices::ADDRESSEES`] accepts `0`, `1`, `2` and
/// [`LEADER_SLOT`], which are *All points*, *Point 2*, *Point 3* and the
/// leader — the same numbering. And the owner, flying a lance of two seated at
/// slots `1` and `2`, could address *Point 2* and not *Point 3*: the rows were
/// asking after slots `2` and `3`, so the first wingman had no row at all and
/// the second answered to the wrong one.
pub const ADDRESSEES: [i32; 5] = [ALL_POINTS, 1, 2, 3, 4];

/// The number the menu prints for a formation slot: the player is Point 1.
#[must_use]
pub const fn point_number(slot: i32) -> i32 {
    slot + 1
}

/// The formation slot the menu's *Point n* row commands, for `n` in `2..=5`.
///
/// `None` for a number the menu does not offer — `1` is the player, who takes
/// no orders from himself.
#[must_use]
pub const fn slot_for_point_number(number: i32) -> Option<i32> {
    if number >= 2 && number <= point_number(LEADER_SLOT) {
        Some(number - 1)
    } else {
        None
    }
}

/// *Command All*, which the menu offers and which fans the order out.
pub const ALL_POINTS: i32 = 0;

/// The formation slot the group's leader stands in, which every order refuses.
///
/// The same slot [`crate::lance_voices::LEADER_SLOT`] names, and refused here
/// for a different reason: an aerotech takes its orders from its own two keys.
pub const LEADER_SLOT: i32 = 4;

/// Points a lance can hold: formation slots `0..=4`, the player at `0`.
pub const POINTS: usize = 5;

/// **What each point was last told**, `0x1008AC90`.
///
/// Five entries, one per formation slot `0..=4`, each opening at
/// [`NO_COMMAND`] — the array's own `.data` is `[7, 7, 7, 7, 7]`.
/// `0x1000795F` reads it back by the slot itself and answers `No Cmd` for a
/// slot at or above 8.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LanceCommands {
    points: [usize; POINTS],
}

impl Default for LanceCommands {
    fn default() -> Self {
        Self::new()
    }
}

impl LanceCommands {
    /// Five points holding `No Cmd`, as `.data` opens the array.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            points: [NO_COMMAND; POINTS],
        }
    }

    /// What point `slot` was last told.
    ///
    /// **Indexed by the slot itself**, `0x10007973`: the reader is
    /// `[0x1008AC90 + slot * 4]` under a single `slot < 8` bound, and the array
    /// opens with five entries at [`NO_COMMAND`]. This project indexed it by
    /// `slot - 1`, which is the same off-by-one [`ADDRESSEES`] carried.
    ///
    /// The original's bound admits slots `5`, `6` and `7`, which read the zeros
    /// past the array and answer with `COMMANDS[0]`; the menu addresses `0..=4`
    /// alone, so that arm is unreachable and is not reproduced.
    #[must_use]
    pub fn get(&self, slot: i32) -> usize {
        usize::try_from(slot)
            .ok()
            .and_then(|point| self.points.get(point))
            .copied()
            .unwrap_or(NO_COMMAND)
    }

    /// Record an order against a point. A slot outside `0..=4` records nothing.
    pub fn set(&mut self, slot: i32, command: usize) {
        if let Ok(point) = usize::try_from(slot)
            && let Some(entry) = self.points.get_mut(point)
        {
            *entry = command;
        }
    }

    /// The label the menu shows for a point.
    #[must_use]
    pub fn label(&self, slot: i32) -> &'static str {
        COMMANDS.get(self.get(slot)).copied().unwrap_or("No Cmd")
    }
}

/// **Whether one candidate takes an order**, the refusals inside
/// `0x1000B57F`'s walk.
///
/// Everything the walk knows about a candidate, so that the rules stay
/// together and testable rather than spread through the runtime.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Candidate {
    /// The actor's formation slot, its `+0x0C`.
    pub slot: i32,
    /// Whether this candidate is the local player, who is never ordered.
    pub is_local_player: bool,
    /// The actor's current state; `12` is skipped.
    pub state: i16,
    /// Whether one of the actor's three rule layers declares the ordered
    /// state — `0x1000AEEA`. An order into a state no layer declares is
    /// refused, so what a lancemate accepts is authored per actor.
    pub declares_state: bool,
}

/// Why a candidate did not take an order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    /// The order was aimed at this very actor.
    IsTheTarget,
    /// The candidate stands in the group's [`LEADER_SLOT`].
    Leader,
    /// The local player is never ordered.
    LocalPlayer,
    /// The actor is in the state nothing runs in.
    Unassigned,
    /// No rule layer declares the ordered state.
    Undeclared,
}

/// **The two orders the leader's slot takes** when addressed alone: attack
/// (`AEROTECHSTRIKE`, `ALT+X`) and join (`AEROTECHSTRIKE_JOIN`, `ALT+C`). An
/// aerotech stands there.
#[must_use]
pub const fn leader_takes(order_state: Option<i16>) -> bool {
    matches!(order_state, Some(2) | Some(5))
}

/// Apply the walk's refusals in the original's order.
///
/// `force_wide` is whether the order was addressed to the whole force
/// (`0x4200`) rather than to one actor, which is the only thing that changes:
/// the leader is refused **always**, except for orders `2` and `5`, where it
/// is refused only when the order was force-wide.
#[must_use]
pub fn refusal(
    candidate: Candidate,
    order_state: Option<i16>,
    force_wide: bool,
    is_the_target: bool,
) -> Option<Refusal> {
    if is_the_target {
        return Some(Refusal::IsTheTarget);
    }
    if candidate.slot == LEADER_SLOT && (force_wide || !leader_takes(order_state)) {
        return Some(Refusal::Leader);
    }
    if candidate.is_local_player {
        return Some(Refusal::LocalPlayer);
    }
    if candidate.state == crate::ai::UNASSIGNED_STATE {
        return Some(Refusal::Unassigned);
    }
    if !candidate.declares_state {
        return Some(Refusal::Undeclared);
    }
    None
}

/// The order flag bits an applied order leaves behind, `+0x17E`.
///
/// Every order clears the word first. The arms are keyed on the **state**, so
/// *Attack* (state `2`) sets `0x11` and stops, *Join Formation* (state `5`)
/// sets `0x11` and then `0x12`, and everything else sets `0x12`.
/// *Engage at Will* takes neither path — it clears the low two bits of
/// whatever is there and sets nothing.
#[must_use]
pub fn order_flags_after(order_state: Option<i16>) -> u16 {
    match order_state {
        Some(2) => 0x11,
        Some(5) => 0x11 | 0x12,
        Some(_) => 0x12,
        None => 0,
    }
}

/// Look an order up by the command index a point holds.
#[must_use]
pub fn order_for_command(command: usize) -> Option<&'static Order> {
    ORDERS.iter().find(|order| order.command == command)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The tables are the module's, transcribed whole, and their lengths are
    /// what a re-dump is checked against.
    #[test]
    fn the_tables_are_the_lengths_the_module_holds() {
        assert_eq!(COMMANDS.len(), 8);
        assert_eq!(FORMATIONS.len(), 7);
        assert_eq!(STATUS.len(), 14);
        assert_eq!(COMMANDS[NO_COMMAND], "No Cmd");
        // Every order's command index names itself in the command table, which
        // is the join between the menu and the `ALT` keys.
        for order in &ORDERS {
            assert_eq!(COMMANDS[order.command], order.label);
        }
    }

    /// **A point opens at `No Cmd` and remembers what it was told.**
    ///
    /// Indexed by the **formation slot**, `0..=4`, not by the number the menu
    /// prints beside it — see [`ADDRESSEES`].
    #[test]
    fn a_point_remembers_its_order() {
        let mut commands = LanceCommands::new();
        for slot in ADDRESSEES {
            assert_eq!(commands.label(slot), "No Cmd");
        }
        commands.set(1, 2);
        assert_eq!(commands.label(1), "Attack", "the first wingman, Point 2");
        assert_eq!(commands.label(2), "No Cmd", "one point at a time");
        // Outside `0..=4` nothing is recorded and nothing panics.
        commands.set(-1, 2);
        commands.set(9, 2);
        assert_eq!(commands.get(-1), NO_COMMAND);
        assert_eq!(commands.get(9), NO_COMMAND);
    }

    /// **The menu's label is one above the slot it commands**, which is the
    /// whole of the point numbering: the player is Point 1 at slot `0`, so his
    /// first wingman is slot `1` and the menu calls it *Point 2*.
    ///
    /// Read from the five submenu records' own `+0x08`, and corroborated by
    /// `0x1008AC90` opening five entries indexed by the slot itself and by
    /// [`crate::lance_voices::ADDRESSEES`] accepting the same numbers.
    #[test]
    fn the_menu_numbers_a_point_one_above_the_slot_it_commands() {
        assert_eq!(point_number(0), 1, "the player is Point 1");
        assert_eq!(point_number(1), 2, "and his first wingman is Point 2");
        assert_eq!(point_number(LEADER_SLOT), 5);

        assert_eq!(slot_for_point_number(2), Some(1));
        assert_eq!(slot_for_point_number(3), Some(2));
        assert_eq!(slot_for_point_number(4), Some(3));
        assert_eq!(slot_for_point_number(5), Some(LEADER_SLOT));
        assert_eq!(
            slot_for_point_number(1),
            None,
            "Point 1 is the player and takes no orders from himself"
        );
        assert_eq!(slot_for_point_number(6), None);

        // Every addressable point round-trips, and the set is the slots.
        for slot in ADDRESSEES {
            if slot == ALL_POINTS {
                continue;
            }
            assert_eq!(slot_for_point_number(point_number(slot)), Some(slot));
        }
        // The two the voice path accepts are the first two wingmen, which the
        // menu calls Point 2 and Point 3.
        for slot in [1, 2] {
            assert!(crate::lance_voices::ADDRESSEES.contains(&slot));
            assert!(ADDRESSEES.contains(&slot));
        }
    }

    /// The status table is indexed by the state plus one, and an empty point
    /// reads `None`.
    #[test]
    fn the_status_label_follows_the_state() {
        assert_eq!(status_label(None), "None");
        assert_eq!(status_label(Some(AiState::Idle as i16)), "Idle");
        assert_eq!(status_label(Some(AiState::Target as i16)), "Targeting");
        assert_eq!(status_label(Some(AiState::Attack as i16)), "Engaging");
        assert_eq!(status_label(Some(AiState::Follow as i16)), "In Formation");
        // The two that name the orders they answer.
        assert_eq!(status_label(Some(AiState::Patrol as i16)), "Defending");
        assert_eq!(status_label(Some(AiState::GoDirect as i16)), "En Route");
        assert_eq!(status_label(Some(12)), "Destroyed");
        assert_eq!(status_label(Some(99)), "None", "past the table");
        assert_eq!(status_label(Some(-1)), "None");
    }

    /// **The leader is refused, and `Attack` and `Join` are the exception.**
    #[test]
    fn the_leader_slot_is_refused_except_when_addressed_directly() {
        let leader = Candidate {
            slot: LEADER_SLOT,
            is_local_player: false,
            state: AiState::Idle as i16,
            declares_state: true,
        };
        // Force-wide: refused for every order.
        for order in &ORDERS {
            assert_eq!(
                refusal(leader, order.state, true, false),
                Some(Refusal::Leader),
                "{}",
                order.label
            );
        }
        // Addressed directly, `Attack` (2) and `Join Formation` (5) reach it.
        assert_eq!(refusal(leader, Some(2), false, false), None);
        assert_eq!(refusal(leader, Some(5), false, false), None);
        assert_eq!(
            refusal(leader, Some(7), false, false),
            Some(Refusal::Leader)
        );
    }

    /// The other four refusals, in the order the walk applies them.
    #[test]
    fn the_walk_refuses_in_its_own_order() {
        let ordinary = Candidate {
            slot: 1,
            is_local_player: false,
            state: AiState::Idle as i16,
            declares_state: true,
        };
        assert_eq!(refusal(ordinary, Some(2), false, false), None);
        assert_eq!(
            refusal(ordinary, Some(2), false, true),
            Some(Refusal::IsTheTarget),
            "nothing is ordered to act against itself"
        );
        let player = Candidate {
            is_local_player: true,
            ..ordinary
        };
        assert_eq!(
            refusal(player, Some(2), false, false),
            Some(Refusal::LocalPlayer)
        );
        let dead = Candidate {
            state: crate::ai::UNASSIGNED_STATE,
            ..ordinary
        };
        assert_eq!(
            refusal(dead, Some(2), false, false),
            Some(Refusal::Unassigned)
        );
        let unprofiled = Candidate {
            declares_state: false,
            ..ordinary
        };
        assert_eq!(
            refusal(unprofiled, Some(2), false, false),
            Some(Refusal::Undeclared),
            "a lancemate only accepts states its own layers declare"
        );
    }

    /// The order flags each arm leaves, including the one that sets none.
    #[test]
    fn the_order_flags_follow_the_arm() {
        assert_eq!(order_flags_after(Some(2)), 0x11, "attack");
        assert_eq!(order_flags_after(Some(5)), 0x13, "join formation, both");
        assert_eq!(order_flags_after(Some(7)), 0x12, "defend");
        assert_eq!(order_flags_after(Some(11)), 0x12, "shutdown");
        assert_eq!(order_flags_after(None), 0, "engage at will sets none");
    }

    /// Every order is reachable by the index a point stores.
    #[test]
    fn an_order_is_found_by_its_command_index() {
        for order in &ORDERS {
            assert_eq!(
                order_for_command(order.command).map(|found| found.label),
                Some(order.label)
            );
        }
        assert!(
            order_for_command(0).is_none(),
            "Change Formation is not one"
        );
        assert!(order_for_command(NO_COMMAND).is_none());
    }
}
