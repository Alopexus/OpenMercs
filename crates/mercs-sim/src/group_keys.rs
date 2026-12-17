//! **The player's group keys, `;` and the trigger promoted under group fire
//! sweep every ready weapon of the group** (Classic's column, `RULE` version
//! 129, ADR 0241; the owner on checklist 4, D4): a recovery.
//!
//! The port fired one weapon a group key press and stepped the cursor on the
//! press ([`GroupKeys::Walk`], the runtime's default: Enhanced's column, every
//! recording made before 129 and `MERCS_GROUP_KEYS=walk`). Under
//! [`GroupKeys::Sweep`] the player's keys do what both builds' do; under
//! [`GroupKeys::Cursor`] (`RULE` 133, ADR 0260) the chain trigger and the
//! weapon cursor do too; under [`GroupKeys::Toggle`] (`RULE` 134, Classic's
//! column from 134, ADR 0266) a group's fire button follows the chain fire
//! and group fire toggle; under [`GroupKeys::Groups`] (`RULE` 135, Enhanced's
//! column from 135, ADR 0267) the walk has a fire mode a group; under
//! [`GroupKeys::Together`] (`RULE` 137, Enhanced's column from 137, ADR 0272)
//! every held group key fires its own group in its own mode; under
//! [`GroupKeys::Shared`] (`RULE` 142, Enhanced's column from 142, ADR 0282)
//! a weapon may be in several groups or in none, set from a grid cursor.

/// Whether the player's group keys, `;` and the promoted trigger sweep every
/// ready weapon of the group (`RULE` version 129), whether the chain
/// trigger and the weapon cursor are the original's (`RULE` version 133),
/// and whether a group's fire button follows the toggle (`RULE` 134).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum GroupKeys {
    /// The port's before 129: one weapon a press, the cursor stepped on the
    /// press (`MERCS_GROUP_FIRE`'s volley under group fire), one chain fire
    /// and group fire toggle for the whole Mech. Enhanced's column to 134,
    /// every recording made before `RULE` version 129 and every Enhanced one
    /// made before 135, `MERCS_GROUP_KEYS=walk`, a net game under Classic
    /// (and under Enhanced before protocol 30), and the runtime's default
    /// (harnesses, the soak).
    #[default]
    Walk,
    /// The original's: a group key selects into its group and opens every
    /// ready weapon of it; `;` and the promoted trigger sweep the cursor's
    /// group. Classic's column from 129 to 132; `MERCS_GROUP_KEYS=sweep`,
    /// every Classic recording made at 129 to 132, and a net game under
    /// Classic (the wire carries no cursor, ADR 0260).
    Sweep,
    /// **`RULE` 133, the sweep with the original's chain trigger and one
    /// cursor** (Classic's column at 133, ADR 0260; the owner on
    /// checklist 6, D3 and D4): everything [`Self::Sweep`] does, and the
    /// chain trigger shares the Mech's fire latch with the group keys (a
    /// press opens the cursor's slot only if it is ready then, a press on a
    /// weapon that is not ready opens nothing for as long as it is held and
    /// raises the busy sound `0x15D`, the release steps the cursor), and the
    /// simulation's cursor is the one the trigger fires, the number keys and
    /// Tab write and every HUD reads (`MechState::group_cursor`, mirrored
    /// into the pilot's controller by the session). `MERCS_GROUP_KEYS=cursor`
    /// and every Classic recording made at 133.
    Cursor,
    /// **`RULE` 134, 133's cursor with a group's fire button following the
    /// toggle** (Classic's column from 134, ADR 0266; the owner on
    /// checklist 8, block 1; lane read-chain's proposal): everything
    /// [`Self::Cursor`] does, except that under chain fire a group key
    /// selects into its group and then acts as the original's chain trigger
    /// on it (the cursor's slot opens if it is ready at the press, else the
    /// busy sound once; the release steps the cursor within the group): one
    /// weapon a press, the group marched through press by press. Under group
    /// fire a group key sweeps its group as [`Self::Sweep`] does. `;` and the
    /// trigger are 133's.
    Toggle,
    /// **`RULE` 135, the walk with a fire mode a group** (Enhanced's column
    /// from 135, ADR 0267; the owner, 2026-12-09: "could we have a key for
    /// fire-mode toggle of the selected group and have it reflected in the
    /// weapon group selection number squares as it is in Mechwarrior 5"):
    /// everything [`Self::Walk`] does, except that each of the five groups
    /// is in chain fire or group fire by itself
    /// (`PilotRecord::group_fire_by_group`, every group in chain fire at the
    /// start) and the toggle flips the group of the selected weapon. A group
    /// key follows its own group's mode, the trigger the selected weapon's
    /// group's. `MERCS_GROUP_KEYS=walk` (or `mech`) is the one toggle for
    /// the whole Mech, as Enhanced flew it to 134. A net game and a co-op
    /// mission fly a mode a group too from protocol 30 (tester feedback
    /// item 32: each pilot's own status tells him his groups' modes, which
    /// his prediction reconciles with); before, they took the walk.
    Groups,
    /// **`RULE` 137, 135's modes with every held group key firing its own
    /// group** (Enhanced's column from 137, ADR 0272; the owner on
    /// checklist 9, block 8: "group 1 is on group fire, the player is
    /// holding down left click to keep all weapons in group 1 firing
    /// constantly, and then they also press fire for weapon group 2 ...
    /// weapon group 1 should continue firing and weapon group 2 (in either
    /// group fire or chain fire mode, as it is currently set) should then
    /// also fire"): everything [`Self::Groups`] does, except that each
    /// group key has its own press and hold (`MechInput::fire_groups`,
    /// `MechState::key_latches`), so a key pressed while another is held is
    /// a press of its own group in that group's mode. Under 135 the Mech
    /// had one latch for every group key and the client named one held
    /// group a frame in turn, so a chain fire group pressed while another
    /// key was held never fired. `MERCS_GROUP_KEYS=groups` is 135's.
    Together,
    /// **`RULE` 142, 137's keys with a weapon in several groups or in
    /// none** (Enhanced's column from 142, ADR 0282; tester feedback item
    /// 29, as in MechWarrior Online and MechWarrior 5): everything
    /// [`Self::Together`] does, except that a weapon's groups are a set of
    /// five ([`crate::weapons::WeaponSlot::groups`], a bit a group) rather
    /// than its mount's one group, and the Mech has a cell cursor
    /// ([`crate::mech::GridCursor`], weapon and group) that the grid inputs
    /// move and toggle (`MechInput::group_grid`). A group key fires every
    /// member of its group, a weapon in two held groups once; chain fire
    /// walks a group's own members; `\` flips the cursor's group; the
    /// trigger fires the selected weapon's group when it is in one, the
    /// cursor's group when it is in several and the cursor's group is one
    /// of them (else its lowest), and the weapon alone when it is in none.
    /// `MERCS_GROUP_KEYS=together` is 137's.
    Shared,
}

/// The weapon groups a Mech's slots are put in: five, the original's
/// `ADD_WEAPON_TO_GROUP_1`...`_5`.
pub const WEAPON_GROUPS: usize = 5;

/// **The grid inputs** (`RULE` 142, `MechInput::group_grid`), a bit a
/// request: each acts on its press (the runtime's request edges).
/// The cell cursor one weapon up the list.
pub const GRID_UP: u8 = 1;
/// The cell cursor one weapon down the list.
pub const GRID_DOWN: u8 = 1 << 1;
/// The cell cursor one group left.
pub const GRID_LEFT: u8 = 1 << 2;
/// The cell cursor one group right.
pub const GRID_RIGHT: u8 = 1 << 3;
/// Put the cursor's weapon in the cursor's group, or take it out.
pub const GRID_TOGGLE: u8 = 1 << 4;
/// Every grid input.
pub const GRID_ALL: u8 = GRID_UP | GRID_DOWN | GRID_LEFT | GRID_RIGHT | GRID_TOGGLE;

/// The set of one group `group` under the rules before 142, a bit a group;
/// empty for a group past the fifth (the archive's walk reaches fourteen).
#[must_use]
pub fn set_of(group: u8) -> u8 {
    if usize::from(group) < WEAPON_GROUPS {
        1 << group
    } else {
        0
    }
}

impl GroupKeys {
    /// Whether the player's group keys sweep the group ([`Self::Sweep`],
    /// [`Self::Cursor`] and [`Self::Toggle`]; under the toggle, the runtime
    /// narrows it to group fire).
    #[must_use]
    pub fn sweeps(self) -> bool {
        matches!(self, Self::Sweep | Self::Cursor | Self::Toggle)
    }

    /// Whether the chain trigger and the weapon cursor are the original's,
    /// one cursor ([`Self::Cursor`] and [`Self::Toggle`]).
    #[must_use]
    pub fn one_cursor(self) -> bool {
        matches!(self, Self::Cursor | Self::Toggle)
    }

    /// Whether each weapon group has its own fire mode ([`Self::Groups`],
    /// `RULE` 135, and [`Self::Together`], 137).
    #[must_use]
    pub fn per_group(self) -> bool {
        matches!(self, Self::Groups | Self::Together | Self::Shared)
    }

    /// Whether each held group key fires its own group whatever other group
    /// keys are held ([`Self::Together`], `RULE` 137, and [`Self::Shared`],
    /// 142).
    #[must_use]
    pub fn together(self) -> bool {
        matches!(self, Self::Together | Self::Shared)
    }

    /// Whether a weapon's groups are a set, moved by the grid cursor
    /// ([`Self::Shared`], `RULE` 142).
    #[must_use]
    pub fn shared(self) -> bool {
        self == Self::Shared
    }
}
