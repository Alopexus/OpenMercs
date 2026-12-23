//! One player-controllable Mech, composed from the recovered kernels.
//!
//! This is the aggregate M3 needs: chassis specification in, normalised intent
//! per tick, deterministic state out. It **composes** the kernels rather than
//! restating them, so a rule has exactly one home.
//!
//! Everything the chassis contributes arrives as plain data through
//! [`ChassisSpec`]. Nothing here reads an archive, and nothing here knows what
//! a renderer or a window is.

use crate::damage::{self, DamageResolution, ResolvedHit, SectionDurability};
use crate::heat::{self, HeatState};
use crate::movement::{
    self, AxisMotion, ClassicGravity, ClassicRamp, DRIVE_RESPONSE_TICKS, ForwardBasis,
    JumpJetControls, Vector3,
};
use crate::support;
use crate::weapons::{self, WeaponSlot};
use mercs_maths::Maths;

/// The eight body locations, in the dispatcher's order.
pub const SECTION_COUNT: usize = 8;

/// One projectile a step emitted, for a caller to put into the world's pool.
///
/// The pool is a **world** resource of 255 entries shared by every actor, not
/// something a Mech owns, so this kernel reports what it fired and does not
/// hold projectiles.
///
/// **The muzzle is not here.** This reports the actor's own position, which is the
/// point its feet stand on, and the shot's real origin is the fire origin the
/// chassis authors for the body location [`Self::slot`] is mounted in — see
/// [`crate::projectiles::FireOrigins`]. The kernel has no chassis geometry, so the
/// runtime moves the origin on the way to the pool.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FiredShot {
    /// Index into [`MechState::slots`].
    pub slot: usize,
    /// The target the slot latched when this cycle opened, if any. See
    /// [`crate::weapons::WeaponSlot::latched_target`].
    pub target: Option<u32>,
    pub origin: Vector3,
    /// Unit vector along the torso's aim.
    pub direction: Vector3,
    /// Launch velocity: the weapon's recovered speed along [`Self::direction`].
    ///
    /// Carried here rather than left to the caller because the speed **is**
    /// recovered — weapon record `+0x3C` — and the original's projectile creator
    /// computes exactly this at the moment of firing. A caller that scaled the
    /// direction itself would be choosing a range the catalog already fixes.
    pub velocity: Vector3,
    /// Constant acceleration: the per-map gravity for a weapon whose record sets
    /// the fall flag, and zero for every other. Vertical only.
    pub acceleration: Vector3,
    pub damage: f32,
    pub heat_payload: f32,
    /// The effect this shot spawns where it lands, and the two it flashes at the
    /// muzzle now. Weapon record `+0x14`, `+0x18` and `+0x1C`; see
    /// [`crate::effects`].
    ///
    /// They ride on the shot rather than being looked up from the slot later,
    /// because the original decides all three at the muzzle: the impact index is
    /// copied onto the projectile at creation and the two muzzle effects are
    /// spawned immediately after the firer's hardpoint node is set.
    pub impact_effect: i32,
    pub muzzle_effects: [i32; 2],
    /// The record's projectile lifetime, before the cadence adjustment.
    pub lifetime_ticks: i32,
    /// The slot's cadence remainder at the moment this shot was emitted.
    pub cadence_remainder: i32,
    /// The record's weapon type, `+0x10`, which chooses the projectile's
    /// pool slot and so its authored model. See `WeaponClass::weapon_type`.
    pub weapon_type: i32,
    /// **Whether a Streak fired it**: its mount's record is named `SSRM`
    /// ([`crate::weapon_catalog::is_streak`]). See
    /// [`crate::projectiles::Projectile::streak`].
    pub streak: bool,
    /// **The point this shot converges on**, taken on the tick it left, or
    /// `None` under `Convergence::Classic`.
    ///
    /// Each projectile has its own, as the original's creator aims each one
    /// (`0x1006C940`); see `WeaponSlot::latched_aim_point`. Turning it into a
    /// direction needs the
    /// muzzle, which is decided a layer up in
    /// `mission_runtime::muzzle_origin`, so this is carried rather than
    /// applied here. See [`crate::convergence`].
    pub aim_point: Option<Vector3>,
    /// Whether this shot is the first projectile of its firing cycle.
    ///
    /// The firing routine sets `[0x100B1958]` at `0x1006C1C0` when the slot's
    /// projectiles-remaining still equals the record's per-cycle count, and
    /// clears it after the callback that fires the first (`0x1006C2E3`); the
    /// creator tests it at `0x1006CABC` and registers a light for the
    /// projectile only while it is set. So an LRM20's first missile lights
    /// the world and the other nineteen do not, and a laser's every shot does.
    pub first_of_cycle: bool,
}

/// How many groups [`MechState::next_weapon_group`] walks before it gives up.
///
/// **Fourteen, which is the slot count rather than a group count** — the
/// original's `0x1006CEF7` takes the next group modulo `0xE`. Its neighbours
/// bound the same field to `0..=2` and `0..=4`; see that method.
pub const GROUP_WALK_MODULUS: u32 = 14;

/// The `+0xDF4` sentinel for a Mech that **cannot** jump: rating zero at
/// construction, and what the last jump jet or the gyro going writes
/// (`0x10037418`, `0x1003763B`).
///
/// Distinct from `-1`, the sentinel for a negative rating, and the difference
/// is load-bearing: the diagnostic path tests for `-2` specifically. See
/// `docs/behavior/boost-timer.md`.
pub const NO_JUMP_RATING: i32 = -2;

/// **The raw actor class of an emplacement**: the class 3 callback family
/// (`0x10058E16`, `0x100587E0`, `0x10058A32`, `0x10058B17`) that the
/// `BUILDING`, `DUMBTURT`, `SAMSITE` and `TURRETA`–`TURRETJ` chassis install.
/// It aims, fires, heats and dies as a Mech does and has no legs, no drive
/// and no fall. See `docs/behavior/class-3-emplacements.md`.
pub const EMPLACEMENT_CLASS: i32 = 3;

/// **The raw actor class of every Mech**, battle armour included: all 67
/// shipped Mech chassis author class 1 and nothing else does. See
/// `docs/behavior/non-mech-movement-classes.md`.
pub const MECH_CLASS: i32 = 1;

/// **The raw actor class whose reverse is coupled to its throttle band**:
/// `0x10028ABB` copies the reverse state into the movement mode for this class
/// alone (`0x10028BBD`). Its chassis are `TANKA`, `TANKB`, `TANKC`, `TANKE`,
/// `TANKG` and `VEHICLEG`; the number is a compatibility ID, not a vehicle
/// type. See `docs/behavior/non-mech-movement-classes.md`.
pub const REVERSE_COUPLED_CLASS: i32 = 4;

/// An emplacement's pan and tilt ramps are built with gain `0.8`
/// (`0x10058814`), so `0.8 · 181` ticks where a Mech's take
/// [`movement::DRIVE_RESPONSE_TICKS`]: a turret slews about three times
/// slower than a torso twists.
pub const EMPLACEMENT_AIM_RAMP_TICKS: f32 = (0.8f64 * 181.0) as f32;

/// Chassis data a caller supplies, already decoded.
#[derive(Debug, Clone, PartialEq)]
pub struct ChassisSpec {
    pub tonnage: i32,
    /// Serialized movement value, converted by the movement kernel.
    pub movement: i32,
    /// Jump rating. Zero or negative means no jump capability, and the boost
    /// charge holds a sentinel for the whole mission.
    pub jump: i32,
    pub base_cooling: i32,
    /// Raw actor class, which selects the yaw envelope.
    pub actor_class: i32,
    /// Symmetric clamp on the torso-pan **target**, in degrees.
    ///
    /// Per-chassis and not part of the `MEK` configuration; a caller decodes it.
    /// The shipped values are 0, 15, 45, 90, 361 and 720 — the last two exceed a
    /// full turn and are how a free-rotating mount is authored, so this is not
    /// clamped to 180 on the way in.
    pub torso_pan_limit_degrees: f32,
    /// The radius the collision sweep measures this chassis by, in world units.
    ///
    /// Authored per chassis, in the same `MGEO` record as the torso-pan limit
    /// and two fields along from it. The sweep compares the distance between two
    /// actors against the **sum** of their radii, so this is a half-width and not
    /// a diameter. See `mercs_assets::chassis::COLLISION_RADIUS_FIELD`.
    pub collision_radius: f32,
    /// The extent the swept collision query uses for **vertical** travel, in the
    /// same units.
    ///
    /// The query lengthens an actor's path by its own size before testing it and
    /// blends the two extents by how vertical the travel is, so neither is ever
    /// used alone. See `mercs_assets::chassis::VERTICAL_EXTENT_FIELD`.
    pub vertical_extent: f32,
    /// **How far above its support this actor's position rests**, in the same
    /// units: `MGEO` field 0 less the height the chassis authors its model's
    /// root at. Zero for a Mech, whose position is its feet.
    ///
    /// The original rests an actor's origin `+0xE00` (field 0) above its support
    /// and draws the model's root node there. On a Mech and a tank that is the
    /// root's own authored height, so the feet land on the ground and this
    /// project keeps the origin at the feet instead. On an aircraft it is not:
    /// `AIRCRFTB` authors field 0 as 10,000 and its root at 104, so it hovers.
    /// This project keeps such an actor's position at its model's frame, root
    /// height below the original's origin, so the position is where the model
    /// is drawn. See `docs/behavior/non-mech-movement-classes.md`, *Height*.
    pub rest_height: f32,
    /// **The lowest vertex of the chassis's model over its frame**, in the
    /// same units, at the nearest detail level: where the model starts above
    /// this project's position. Zero until a caller measures the model
    /// (`mercs_app::geometry::measure_actors`), and about zero for a Mech or
    /// a tank, whose wheels and feet stand on the frame. `AIRCRFTA`, whose
    /// frame is on the ground and whose root is authored at 10,000, draws
    /// from 10,031. [`MechState::flies`] reads it.
    pub model_floor: f32,
    /// **The lowest vertex of the chassis's wreck model over its frame**, in
    /// the same units: [`Self::model_floor`] at the second detail level, which
    /// the death rebuilds the actor from and the client draws a wreck at
    /// (or the first, for a chassis with no second). Zero until a caller
    /// measures the model (`mercs_app::geometry::measure_actors`). A flyer's
    /// wreck falling under [`crate::flyer_wrecks::FlyerWrecks::Fall`] rests by
    /// it ([`MechState::wreck_falls`]): `AIRCRFTA`'s `AA2_*` draws from
    /// 10,031 over its frame, as its first level does.
    pub wreck_floor: f32,
    pub sections: [SectionDurability; SECTION_COUNT],
    /// The ammunition the chassis was built with, one bin per class that needs
    /// one. Empty for a chassis of energy weapons.
    pub ammunition: Vec<crate::ammunition::Bin>,
    /// What the chassis mounts, in slot order.
    ///
    /// Mounts rather than bare classes, because a class does not identify its
    /// catalog record and because the fire group lives here.
    pub weapons: Vec<weapons::WeaponMount>,
    /// Each section's active critical assignments, the `MEK` body record's
    /// twelve codes over its active count (`docs/formats/mek.md`): a weapon's
    /// equipment code below 7,000, installed equipment to 9,999, and
    /// ammunition at `10,000 + the linked weapon code`. A breach's critical
    /// attempts pick one of these; see `MissionRuntime::critical_hit`.
    pub critical_slots: [Vec<u16>; SECTION_COUNT],
    /// Each section's serialized metadata word, the body record's final
    /// word, which initialises the runtime section's `+0x26`. Bit `0x100`
    /// is CASE: an ammunition explosion in that section transfers nothing
    /// inward (`0x1003705D`); the two low nibbles are the front and rear
    /// **references the damage appearance is measured against**, see
    /// [`crate::damage::damage_appearance_level`].
    pub section_metadata: [u16; SECTION_COUNT],
    /// What [`scale_durability`] multiplied this chassis by, `1.0` for the
    /// archive's own numbers.
    ///
    /// **Recorded so that the balance lever cannot change the picture.** The
    /// metadata word's reference nibbles are authored against the archive's
    /// armour and structure, so a doubled chassis measured against them
    /// would not begin to look damaged until it was down to what the
    /// archive calls full. The damage appearance divides it back out; see
    /// ADR 0014 and [`crate::damage::damage_appearance_level`].
    pub durability_scale: f32,
    /// What the original's difficulty multiplied this chassis's front and
    /// rear armour by when it spawned, `1.0` for none
    /// ([`crate::difficulty::scale_armour`]; ADR 0061, a placeholder).
    /// Structure is never multiplied by it. Recorded for the readers that
    /// divide it back out, as the original's do: the damage appearance, the
    /// lance's return and the salvage.
    pub armour_multiplier: f32,
}

impl ChassisSpec {
    /// A section's armour over the chassis's own figure: the durability
    /// lever and the difficulty's multiplier together.
    #[must_use]
    pub fn armour_scale(&self) -> f32 {
        self.structure_scale() * positive_or_one(self.armour_multiplier)
    }

    /// A section's structure over the chassis's own figure: the durability
    /// lever alone.
    #[must_use]
    pub fn structure_scale(&self) -> f32 {
        positive_or_one(self.durability_scale)
    }
}

fn positive_or_one(factor: f32) -> f32 {
    if factor.is_finite() && factor > 0.0 {
        factor
    } else {
        1.0
    }
}

/// **How far clear of its support a shared-family vehicle's model must be
/// drawn to be a flyer** ([`MechState::flies`]), in world units: one metre,
/// the length of the ground-follow band ([`movement::GROUND_FOLLOW_BAND`]).
/// Not a recovered number: the original has no flyer class at all, and this
/// one only sorts the placed chassis. Every placed flyer is drawn 4,359 or
/// more clear of its support (`STUKA` the lowest, `AIRCRFTA` 10,031) and
/// every placed ground vehicle at 0 (`TANKA`, `TANKB`, `TANKC`, `TANKE`);
/// the census is `mercs-app`'s archive test
/// `helicopters::the_flyers_are_the_craft_drawn_off_the_ground`.
pub const FLYER_CLEARANCE: f32 = 100.0;

/// **Which actors are flyers**, the class ADR 0041's give-way reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FlyerClass {
    /// This project before `RULE` version 30: a position resting above its
    /// support, [`MechState::flies_by_rest_height`]. `AIRCRFTA`, whose frame
    /// is on the ground, is not one.
    RestHeight,
    /// A model drawn clear of its support, [`MechState::flies`].
    #[default]
    Drawn,
}

/// **The weapon grid's cell cursor** (`RULE` 142, ADR 0282; tester feedback
/// item 29): a weapon row and a group column over the weapon list, which
/// Up and Down move through the weapons, Left and Right through the five
/// groups, and whose toggle puts the row's weapon in the column's group or
/// takes it out. The simulation's own, so a recording holds it: the inputs
/// that move it are recorded and it is stepped from them.
///
/// **The row follows the selection**: when the selected weapon (the number
/// keys' and Tab's slot, else the group cursor) changes, the row moves to
/// it, and the column to the weapon's lowest group unless the weapon is in
/// the column's group already (a weapon in none leaves it), so a weapon in
/// one group puts `\` on its group as under `RULE` 137. Up and Down move the
/// row alone, and the selection stays.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct GridCursor {
    /// The weapon row, a slot index; `None` until a selection or a step.
    pub row: Option<usize>,
    /// The group column, `0..5` (group 1 first).
    pub column: u8,
    /// The selection the row last followed.
    pub followed: Option<usize>,
}

impl GridCursor {
    /// **One step of the grid inputs** (`buttons`, a bit a press:
    /// [`crate::group_keys::GRID_UP`] and the rest) over `slots` weapons,
    /// after the row has followed `selected` (`set_of` a slot's groups).
    /// Up from no row is the last weapon, Down the first; both wrap, as Left
    /// and Right do over the five groups. Returns the cell the toggle asks
    /// for, if it was pressed and there is a row.
    pub fn step(
        &mut self,
        buttons: u8,
        slots: usize,
        selected: Option<usize>,
        set_of: impl Fn(usize) -> u8,
    ) -> Option<(usize, u8)> {
        use crate::group_keys::{
            GRID_DOWN, GRID_LEFT, GRID_RIGHT, GRID_TOGGLE, GRID_UP, WEAPON_GROUPS,
        };
        let selected = selected.filter(|slot| *slot < slots);
        if selected != self.followed {
            self.followed = selected;
            if let Some(slot) = selected {
                self.row = Some(slot);
                let set = set_of(slot) & ((1 << WEAPON_GROUPS) - 1);
                if set != 0 && set & crate::group_keys::set_of(self.column) == 0 {
                    self.column = set.trailing_zeros() as u8;
                }
            }
        }
        if self.row.is_some_and(|row| row >= slots) {
            self.row = None;
        }
        if slots > 0 {
            if buttons & GRID_UP != 0 {
                self.row = Some(self.row.map_or(slots - 1, |row| (row + slots - 1) % slots));
            }
            if buttons & GRID_DOWN != 0 {
                self.row = Some(self.row.map_or(0, |row| (row + 1) % slots));
            }
        }
        let groups = WEAPON_GROUPS as u8;
        if buttons & GRID_LEFT != 0 {
            self.column = (self.column % groups + groups - 1) % groups;
        }
        if buttons & GRID_RIGHT != 0 {
            self.column = (self.column % groups + 1) % groups;
        }
        (buttons & GRID_TOGGLE != 0)
            .then_some(self.row)
            .flatten()
            .map(|row| (row, self.column % groups))
    }
}

/// Normalised intent for one tick. Produced from devices well before it gets
/// here; the compatibility rules never see a device.
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct MechInput {
    /// Drive demand, `0..=1`. **Not signed** — see [`Self::reverse`].
    pub throttle: f32,
    /// `REVERSE_DIRECTION`, latched by the caller.
    pub reverse: bool,
    pub turn: f32,
    pub torso_pan: f32,
    pub torso_tilt: f32,
    /// **The sideways drive's signed demand**, `-1..=1`, left positive as
    /// [`Self::turn`] is (`RULE` 143, ADR 0283; tester feedback item 30): read
    /// only by a pilot's Mech the runtime armed for it
    /// ([`MechState::hover_strafe`], a hovercraft seat under Enhanced). `0`
    /// in every recording made before the field, and for every AI actor.
    pub strafe: f32,
    pub jump: bool,
    /// Fire the next weapon of a group.
    ///
    /// **A separate command from [`Self::fire`]**, and the original has both: the
    /// ordinary trigger fires whatever is selected and holds it down, while a
    /// group command advances within its group and fires **one** weapon per
    /// press. Holding a group key does nothing after the first shot, because the
    /// original latches the command and only the release clears it - which is
    /// what makes tapping a group key ripple through its weapons.
    ///
    /// **No bound is imposed here, and the module has three different ones.**
    /// Its group *select* clamps to `0..=2` (`0x1006CFF2`), its assignment
    /// writes `0..=4` (`ADD_WEAPON_TO_GROUP_1`…`_5`) and its advance walks
    /// `0..=13` (`0x1006CEA4`). A caller that offers five groups is taking the
    /// widest of the module's own three rather than inventing one; see
    /// `docs/divergences-from-the-original.md`.
    pub fire_group: Option<u8>,
    /// **Every group key held this tick, a bit a group** (bit 0 group 1),
    /// read only under `RULE` 137 ([`MechState::groups_together`], ADR
    /// 0272), where each held key fires its own group. [`Self::fire_group`]
    /// names one held group a frame in turn (the client's `next_group`), as
    /// every recording before 137 holds it; under 137 its group is taken as
    /// held too, so an input that names only it means that one key. `0` in
    /// every recording made before the field existed.
    pub fire_groups: u8,
    /// **The weapon grid's inputs this tick, a bit a request** (`RULE` 142,
    /// ADR 0282): [`crate::group_keys::GRID_UP`], `GRID_DOWN`, `GRID_LEFT`,
    /// `GRID_RIGHT` and `GRID_TOGGLE`. Each acts on its press; the runtime
    /// consumes them ([`GridCursor`]) and the Mech never reads them. `0` in
    /// every recording made before the field, and ignored under every other
    /// rule.
    pub group_grid: u8,
    pub jump_direction: JumpJetControls,
    pub fire: bool,
    /// Index into the chassis's weapons, or `None` for no selection.
    pub selected_weapon: Option<usize>,
    /// The target a **made** missile lock names, or `None`.
    ///
    /// The original samples the Mech's own `+0xE40` bit `0x80` inside the
    /// firing path; this project keeps the lock on the runtime
    /// (`crate::target_lock`), so it arrives with the rest of the
    /// control update's intent. A guided weapon latches it when its cycle
    /// opens; see `crate::weapons::WeaponSlot::latched_target`.
    pub missile_lock: Option<u32>,
    /// The discrete `FEET_TO_TORSO` action, which turns the legs to face where
    /// the torso is pointing.
    ///
    /// It is an **edge**, not a held state: a press latches a transient the
    /// update clears when the action completes. Holding it is the same as
    /// pressing it once.
    pub feet_to_torso: bool,
    /// **`TOGGLE_MASC`** (`RULE` 147, ADR 0319), `v` in the original's map:
    /// ask for the MASC to be engaged, or disengaged. An **edge**, which the
    /// runtime spends ([`crate::masc`]); the Mech never reads it. `false` in
    /// every recording made before the field, and ignored under
    /// [`crate::masc::Masc::Absent`].
    pub toggle_masc: bool,
    /// **Fire every ready weapon at once**, the alpha strike.
    ///
    /// An **edge**, not a held state, because the original's is: the command
    /// sits on control block `+0x2D` and the dispatch clears it the moment it
    /// handles it (`0x1006BE0A`), where the three group commands are held keys
    /// gated by the Mech-wide fire latch. Holding the key is the same as
    /// pressing it once. See [`crate::weapons::alpha_strike`].
    pub fire_all: bool,
    /// **`FIRE_WEAPON_GROUP` as the original binds it**: fire the next weapon
    /// of the group the cursor is already in, whichever that is.
    ///
    /// Control block `+0x27`, action `0xB4`, `;` in the shipped `GAMEKEY.MAP`.
    /// Distinct from [`Self::fire_group`], which names a group outright: the
    /// original has **one** fire key and a separate
    /// key that moves between groups. Both reach the same select-advance-fire
    /// (`0x1006D4F2`), so a Mech cannot tell them apart.
    ///
    /// It is also what a held trigger becomes while group fire is engaged —
    /// see [`MechInput::chain_fire`].
    pub fire_current_group: bool,
    /// **`NEXT_WEAPON_GROUP`**, control block `+0x2B`, action `0xB3`, `'` in
    /// the shipped map: move the weapon cursor to the next group that has a
    /// selectable weapon in it.
    ///
    /// An **edge** here. It is not one in the original, and that is a defect
    /// rather than a design — see [`MechState::next_weapon_group`].
    pub next_weapon_group: bool,
    /// **`ADD_WEAPON_TO_GROUP_1`…`_5`**, actions `0xB0`, `0xB1`, `0xB2`,
    /// `0xC2`, `0xC4`, `SHIFT+1`…`SHIFT+5`: put the **currently selected**
    /// weapon into this group, `0..=4`.
    ///
    /// `0x1006D38A(group)` is three instructions — the local player's Mech,
    /// the slot its weapon cursor points at, and the group written to that
    /// slot's `+0x0C`. There is no bound check and no message.
    pub assign_weapon_group: Option<u8>,
    /// **Whether *group fire* is engaged**, the complement of the module's
    /// global `[0x100A1128]`.
    ///
    /// `0x1006BD26`: with that flag **clear** — group fire — the dispatch
    /// copies the trigger byte `+0x25` into the group-fire byte `+0x27` and
    /// clears the trigger, so the held trigger walks the group. With it **set**
    /// — chain fire — the promotion is skipped and the trigger fires the
    /// selected weapon alone. `TOGGLE_GROUP_FIRE` flips it and posts *Chain
    /// fire engaged* setting it, *Group fire engaged* clearing it.
    ///
    /// **Carried as the positive of group fire so the default is the shipped
    /// state.** `.data` opens `[0x100A1128]` at `1`, chain fire, so a
    /// `MechInput::default()` must mean chain fire — and it does, because a
    /// `bool` defaults to `false`. Carried the other way round, every caller
    /// that did not think about it (the AI's input, and every test that builds
    /// a default) would silently be in group fire.
    ///
    /// **It also decides whether a group command volleys**, which is this
    /// project's own rule; see [`crate::weapons::group_volley`].
    ///
    /// It is state rather than intent and lives on
    /// `MissionRuntime::chain_fire`; it arrives here because the promotion
    /// happens inside the weapon dispatch, which is this crate's.
    pub group_fire: bool,
    /// **`TOGGLE_GROUP_FIRE`**, control block `+0x2C`, action `0x62`, `\` in
    /// the shipped map: flip [`Self::chain_fire`] and say which state it
    /// entered.
    ///
    /// An edge, as the request byte is. The runtime owns the flag and consumes
    /// this before the Mech sees the input; see
    /// `MissionRuntime::step_weapon_group_commands`.
    pub toggle_group_fire: bool,
    /// **The point a shot leaving this tick converges on** — a cycle opening,
    /// or the next shot of one already firing — or `None` when nothing is
    /// latched, which fires along the aim.
    ///
    /// It arrives on the input for the same reason the missile lock does: it
    /// is simulation state rather than intent, and the controller could not
    /// supply it — finding it means casting a ray at the world, which this
    /// crate's mission runtime owns and a `MechState` does not. The runtime
    /// fills it in exactly where it fills the lock in. See
    /// [`crate::convergence`] and
    /// [`crate::weapons::WeaponSlot::latched_aim_point`].
    pub aim_point: Option<Vector3>,
}

/// Multiply every section's armour and structure by `factor`.
///
/// **A balance lever, not a recovered rule** — see
/// `docs/decisions/0014-durability-scale.md`. The authored figures are what
/// `mercs_assets::chassis::from_mek` produces and they are left alone; the
/// scale is applied to the built spec at mission assembly, so the live
/// sections and the authored maxima the HUD and the leg rule read move
/// together and every ratio inside a chassis is preserved.
///
/// A factor of `1.0` is the archive's own numbers. Non-positive or
/// non-finite factors are ignored, because a Mech with no structure is not a
/// balance choice.
pub fn scale_durability(spec: &mut ChassisSpec, factor: f32) {
    if !factor.is_finite() || factor <= 0.0 {
        return;
    }
    spec.durability_scale = factor;
    for section in spec.sections.iter_mut() {
        section.front_armor *= factor;
        section.rear_armor *= factor;
        section.internal *= factor;
    }
}

/// The topple a stuck leg loss starts, **as the 8-bit build has it**
/// (`Install/8bit/MERCSW.DLL`, December 1997; the owner's choice,
/// 2026-10-01): the section-destruction handler's leg arm sets
/// `+0xE42 & 0x4` for good and seeds the rate (`0x10027BC4`–`0x10027BDF`),
/// and the physical update turns the body until a body node meets the
/// ground; see [`MechState::step_fall`] and `docs/behavior/mech-movement.md`,
/// *The topple*.
///
/// **The 8-bit build is fixed point, and so is this.** The angle is a 16.16
/// count of degrees (the update takes it modulo `0x1680000`, 360, and bands
/// it at `±0x50000`, 5); the rate carries sixteen more fractional bits than
/// the angle, because the integrator shifts the product back by sixteen
/// (`0x10029F73`). The 16-bit build's float port of the same code keeps the
/// constants and loses that scale, which is why it falls and rights in a
/// fraction of the time.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Fall {
    /// The angle the update integrates, `+0xE44`: degrees in 16.16.
    pub angle: i32,
    /// Its rate, `+0xE50`: degrees times 2³² a tick.
    pub rate: i32,
    /// `+0xE42 & 0x8`, **the crash's latch**: set on the update a body node
    /// first meets the ground, when sound `0xEE` plays, and cleared only by
    /// the in-air arm. Nothing else reads it, and it does not stop the
    /// topple: the landing test runs every update and the turn waits only
    /// while a node is on the ground.
    pub down: bool,
}

impl Fall {
    /// The topple the leg arm seeds from one Gaussian draw:
    /// `(draw << 16) / 1024`, rounded toward zero (`0x10027BD0`–
    /// `0x10027BDC`). About a sixty-five-thousandth of a degree a tick, so
    /// the update's own acceleration takes over at once and **every fall
    /// goes forward**.
    #[must_use]
    pub fn seeded(draw: i32) -> Self {
        Self {
            angle: 0,
            rate: draw.wrapping_shl(16) / 1024,
            down: false,
        }
    }

    /// The angle in degrees, which is the object's pitch.
    #[must_use]
    pub fn angle_degrees(self) -> f32 {
        self.angle as f32 / FALL_ANGLE_ONE as f32
    }

    /// The rate in degrees a tick.
    #[must_use]
    pub fn rate_degrees_per_tick(self) -> f32 {
        (f64::from(self.rate) / (FALL_ANGLE_ONE as f64 * FALL_ANGLE_ONE as f64)) as f32
    }
}

/// One degree of fall angle, `1 << 16`.
pub const FALL_ANGLE_ONE: i32 = 1 << 16;

/// One update of the 8-bit build's fall integrator, inlined at `0x10029F5F`
/// and `0x1002A394`: `rate += a·t`, then `angle += ((old_rate + a·t/2)·t)
/// >> 16`, on 32-bit registers with the product taken to 64 bits (`imul`,
/// `sar`, `shrd`) and every sum wrapping as the registers do.
fn integrate_fall(angle: &mut i32, rate: &mut i32, acceleration: i32, ticks: u32) {
    let ticks = ticks as i32;
    let gained = acceleration.wrapping_mul(ticks);
    let old_rate = *rate;
    *rate = rate.wrapping_add(gained);
    let mean = (gained >> 1).wrapping_add(old_rate);
    let step = ((i64::from(mean) * i64::from(ticks)) >> 16) as i32;
    *angle = angle.wrapping_add(step);
}

/// One of the two body nodes a fall tests against the ground, as the client
/// measured it from the chassis: the node's position in the chassis's axes
/// lifted onto the feet, and its geometry's bounding-sphere radius. See
/// [`MechState::step_fall`] and `mercs_assets::chassis_model::LandingNode`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LandingNode {
    pub offset: Vector3,
    pub radius: f32,
}

/// The fall's angular acceleration on the ground, `0x640000` at
/// `0x10029F5F`: `100 << 16` in the rate's units, a hundred
/// sixty-five-thousandths of a degree a tick a tick. From upright that
/// is about 300 ticks to the ground, 1.7 seconds at the mission clock's 181.
pub const FALL_ACCELERATION: i32 = 100 << 16;
/// The in-air arm's, `0xFF9C0000` at `0x1002A394`: the same, toward
/// upright.
pub const FALL_RIGHTING_ACCELERATION: i32 = -(100 << 16);
/// The rate the in-air arm forces on a body that is not already turning
/// back, `0xFFE70000` at `0x1002A369`: `-25 << 16`, a negligible start the
/// acceleration then carries.
pub const FALL_RIGHTING_RATE: i32 = -(25 << 16);
/// The band about upright inside which the update keeps writing the angle
/// after the rate changes sign, `0xFFFB0000`/`0x50000` at `0x10029FAF`:
/// five degrees either way, exclusive.
pub const FALL_SIGN_BAND: i32 = 5 << 16;
/// The full turn the angle is taken modulo, `0x1680000` at `0x10029F7C`.
pub const FALL_FULL_TURN: i32 = 360 << 16;
/// How far above its support a toppling body must be for the update to
/// take the in-air arm rather than the ground's, `cmp eax, 0x64` at
/// `0x10029E08`: the gate passes a supported body, or an unsupported one
/// within this of its support. The 8-bit build compares integer world
/// units; the 16-bit build kept the same hundred as a float.
pub const FALL_AIRBORNE_HEIGHT: f32 = 100.0;

#[derive(Debug, Clone, PartialEq)]
pub struct MechState {
    pub spec: ChassisSpec,
    pub gravity: ClassicGravity,
    /// **The gravity its movement capacity is divided by, where that is not
    /// the one it falls by** (wave 5's R17, spa3's pace; `RULE` 69, a
    /// placeholder): `None`, the map's [`Self::gravity`], as both builds
    /// divide every actor's capacity at spawn. Set by the runtime every
    /// step from `MissionRuntime::pace_gravity`; see [`crate::spa3_pace`]
    /// and [`Self::pace_gravity`].
    pub pace: Option<ClassicGravity>,
    /// Whether this Mech carries a **beacon**, the target's `+0xE42` bit `1`.
    ///
    /// **It locks the carrier instantly**, skipping the range band, the aim
    /// cone and the two-second dwell together
    /// (`0x1006D8A6`–`0x1006D923`). It is set at projectile impact
    /// (`0x10011213`) when the striking projectile's `+0x04` carries bit
    /// `0x80`, and `+0x04` is the weapon class's `+0x08` copied whole
    /// (`0x1006C846`) — which sets that bit on **`cNARC` and `NARC` and
    /// nothing else** in the catalog. So this is the NARC beacon, authored
    /// rather than invented. See `crate::target_lock`.
    ///
    /// **Set by the runtime's impact pass** (wave 5's F6; until then
    /// nothing set it), and only cleared where the original clears the
    /// whole flags word, at the Mech's initialisation: see
    /// `MissionRuntime::plant_beacon` and
    /// `mission_runtime::StandIns::narc_plants_beacon`.
    pub beacon: bool,

    pub throttle_ramp: ClassicRamp,
    /// `REVERSE_DIRECTION`, the drive record's byte `+0x30`.
    ///
    /// A separate channel from the throttle, as in the original: `GAMEKEY.MAP`
    /// binds it to Backspace and backquote while the throttle sits on `=`/`-`
    /// and the number row. It sets the reverse *state* for every class, and the
    /// drive negates on it — see [`movement::classic_reverse_command`], whose
    /// reachability from a Mech is measured in reference run 0005.
    ///
    /// **The original also clears this byte from its forward throttle shortcut**
    /// at `0x1003A9C5`, and that is deliberately not reproduced here: the
    /// shortcut is a control this project does not carry, and inventing a
    /// clearing rule around it would be invention. The caller owns the latch.
    pub reverse_direction: bool,
    /// The throttle band the control update classifies the ramped throttle
    /// into (`actor->[0x8C]`), `0` at or below the open threshold. Only raw
    /// class [`REVERSE_COUPLED_CLASS`] reads it back, to hold a band `3` at
    /// `2`. See [`movement::classic_class4_state`].
    pub throttle_band: i32,
    /// **The movement mode the drive reverses on** (`actor->[0x84]`), for raw
    /// class [`REVERSE_COUPLED_CLASS`] alone.
    ///
    /// `0x10028ABB` copies its reverse state here for class 4, and the drive
    /// halves and negates a nonzero command while it is `2` (`0x1003AFF2`).
    /// A Mech reaches `2` through its gait instead, which this project stands
    /// in for with [`Self::reverse_direction`]; a Mech's value stays `-1`.
    pub movement_mode: i32,
    /// **The walk cycle's gait state machine** (`RULE` version 130, ADR
    /// 0256; [`crate::animation::GaitCycle`]), stepped after the drive every
    /// update as the original's task is after its control update. `None` for
    /// a chassis whose resource has no reverse node (a vehicle's or an
    /// aircraft's) and for one built without its archive (a harness). Read
    /// only under [`Self::reverse_by_cycle`].
    pub gait_cycle: Option<crate::animation::GaitCycle>,
    /// **Whether the drive reverses on the walk cycle's gait** rather than on
    /// [`Self::reverse_direction`] (`RULE` 130: an AI actor's under
    /// `AiBackoff::Cycle`, which the runtime sets every update). Without a
    /// cycle it never reverses. Raw class [`REVERSE_COUPLED_CLASS`] reverses
    /// on its movement mode either way.
    pub reverse_by_cycle: bool,
    pub yaw_ramp: ClassicRamp,
    pub torso_pan_ramp: ClassicRamp,
    pub torso_tilt_ramp: ClassicRamp,
    /// Whether this Mech is the actor at `[0x100AEA48]`, the local player.
    ///
    /// One rule reads it — the ground steering arm's standstill guard, see
    /// [`movement::classic_legs_may_turn`] — and it is a property of the
    /// mission around the Mech rather than of the Mech, so the default is
    /// `true` and `AiActor::new` is the one place that clears it, exactly as
    /// [`Self::power`] is defaulted to *running* and spawned down there. A
    /// `MechState` built without a mission around it is the pilot's.
    pub is_local_player: bool,

    pub position: Vector3,
    /// Where this step's integration put the Mech, **before the ground settled
    /// it**.
    ///
    /// **The swept collision query tests the integrated path, not the settled
    /// one**, and the two differ by however far the ground snap moved the Mech.
    /// `docs/behavior/mech-movement.md` places the snap *after* the solver — "after
    /// collision and ground-height queries, downward contact zeroes vertical
    /// velocity and snaps Y to the support height" — so the segment the original
    /// sweeps ends at the candidate and the snap is part of the *response* to what
    /// the sweep found, not part of the path it tests.
    ///
    /// This project settles inside the integration, because a single-pass runtime
    /// resolves every actor's collision together after they have all moved. So the
    /// candidate is recorded here instead of being reconstructed, and
    /// [`crate::mission_runtime::MissionRuntime`] sweeps to it. Sweeping to the
    /// settled position instead makes a spawn that starts below its own support
    /// hurl itself the whole height of the snap in one update, along a segment that
    /// enters the supporting object through its **underside**.
    pub integrated_position: Vector3,
    /// Whether the ground caught this Mech on the **previous** update, `+0x78`.
    ///
    /// Written once per physical update at its tail — cleared at `0x100395aa` and
    /// set at `0x10039645` when the actor's feet were at or below the surface —
    /// and read at the *top* of the next one, by
    /// [`movement::classic_vertical_acceleration_is_suppressed`]. So it always
    /// carries the previous update's answer, which is the only thing available at
    /// the point the acceleration is seeded.
    ///
    /// In this project's frame an actor's origin is its feet, so the original's
    /// `candidate_y - clearance <= support` is simply `position.y <= support` —
    /// which is exactly the condition [`MechState::settle_on_ground`] snaps on.
    /// The flag is therefore written where the snap decision is made rather than
    /// recomputed, so the two cannot disagree.
    pub supported: bool,
    /// The rising-jump correction's divisor, authored per map at `PLNT +0x28`.
    ///
    /// **Held beside [`MechState::gravity`] because it is the same kind of thing**
    /// — a world parameter the movement update reads out of a global that the
    /// planet record overwrites — and because it is what actually bounds a jump:
    /// the climb stops accelerating at `divisor / 3620` units a tick whatever the
    /// chassis. Fifty-seven of the sixty-eight shipped maps author `50,000`, and
    /// the compiled default of `100,000` is reached by no shipped map at all.
    pub climb_divisor: f32,
    /// This actor's lifecycle state, movement-object `+0xDD4`, and the timer
    /// that steps it.
    ///
    /// **Defaults to running.** A `MechState` built without a mission around it
    /// has no spawn to start up from; a runtime that spawns actors calls
    /// [`movement::PowerState::at_spawn`] and steps them. See
    /// [`movement::PowerState`].
    pub power: movement::PowerState,
    /// Whether the recovered post-integration horizontal snap runs. **Off, and
    /// it is a reproducer rather than an option.**
    ///
    /// `0x10038EFA` and `0x10038F21` zero an `X` or `Z` velocity strictly inside
    /// `±0.0625` after the integrator and `0x100398BC` writes the snapped locals
    /// back, so it is a real rule and not a copy taken for the impact-speed
    /// measurement. Applying it welds an actor to a building, and every link in
    /// that chain is recovered: the collision push leaves a velocity under a
    /// sixteenth, the snap makes it exactly zero, the actor's step becomes
    /// exactly zero, and the solver's step-of-nothing arm at `0x1003464B`
    /// re-counts the standing contact for ever.
    ///
    /// **It stays off, by decision** ([ADR 0040](../../../docs/decisions/0040-the-horizontal-snap-stays-off.md)).
    /// Nothing is missing: the weld is the step size. The original ran this
    /// update once a frame, six to twelve ticks at a time, where a drive's
    /// first gain from rest (`target × dt / 90.5`) clears the sixteenth at any
    /// walking speed; this project runs it once a tick, where it never does.
    /// That is a frame-rate artefact under ADR 0007. The field stays as the
    /// recovered rule's reproducer; `mission_collision::the_snap_still_welds`
    /// is the record of what it does here.
    pub horizontal_velocity_snap: bool,
    pub motion_x: AxisMotion,
    pub motion_y: AxisMotion,
    pub motion_z: AxisMotion,
    pub heading_degrees: f32,
    /// The damage impairment the drive multiplies the throttle by, `+0xDE4`:
    /// seeded `1.0` at spawn (`0x1001D165`), written `0.2` by a first leg
    /// loss the handler restores and `0.0` by one that sticks
    /// (`0x1003670B`, `0x1003674F`), and taken down **a tenth at a time** by
    /// the mobility criticals with a floor of `0.4`
    /// (`0x1003798A`-`0x100379C3`). See
    /// [`movement::CLASSIC_THROTTLE_NEUTRAL`]'s account of `0x1003AA34`, and
    /// `MissionRuntime::equipment_critical`.
    ///
    /// **The note that used to sit here said the criticals step it to `0.4`,
    /// `0.2` or `0.0`**, which is wrong in a way worth keeping: the floor and
    /// the leg arm's `0.2` are different rules, and no equipment critical can
    /// reach `0.2` at all.
    pub impairment: f32,
    /// The body's pitch, the object's `+0x5C`, in degrees: zero standing,
    /// and what [`Fall`] has turned it to. Positive tips the top forward.
    pub pitch_degrees: f32,
    /// The topple a stuck leg loss starts, `+0xE42 & 0x4`; `None` for a Mech
    /// on its feet. See [`Fall`].
    pub fall: Option<Fall>,
    /// The two body nodes the fall tests against the ground, `+0xD90` and
    /// `+0xD94`, in the chassis's axes lifted onto the feet; the client
    /// measures them from the chassis's `THNG` registrations, and a Mech
    /// with none never lands. See [`LandingNode`].
    pub landing_nodes: [Option<LandingNode>; 2],
    /// **How far along its aim the second aim node elevates to**: the two
    /// ramps the actor record carries at `+0x98` and `+0xA8`, stepped by each
    /// reticle ray cast. See [`crate::aim_distance`].
    pub aim_distance: crate::aim_distance::AimDistance,
    /// Which sections the section-destruction handler has run for and not
    /// since restored: the section flag `+0x26 & 0x2000` the handler sets on
    /// entry, ignores a section for, and clears when it restores a leg or a
    /// head or when a side torso has cascaded. Structure at or below zero
    /// with the mark clear is what runs the handler, whichever path took it
    /// there — a shot, a splash, a collision or a hard landing.
    pub destroyed_marks: [bool; SECTION_COUNT],
    /// **Each section undamaged**, its armour and structure at the durability
    /// scale: the spec's at construction, and for a career Mech launched
    /// with damage what its repair would restore, which the launch sets
    /// (the spec holds the damage it launched with). **What "full" means
    /// wherever this project measures damage** (the owner's, 2026-10-02):
    /// the damage appearance's derived references, the HUD's section
    /// shares, the cockpit displays' wear, and this project's own rules
    /// that take a share of a section — the heat override's third of the
    /// centre torso and the two-stage leg's hold. The original keeps only a
    /// coarse reference per section, frozen at the Mech's first launch
    /// (`docs/behavior/damage-resolution.md`, *A Mech launched damaged*).
    pub undamaged: [SectionDurability; SECTION_COUNT],
    /// **Which sections the loadout authors empty and nothing has reached
    /// yet** (wave 5, A7): no armour, rear armour or structure at
    /// construction, as `TUR00MLA` authors both side torsos and both legs.
    /// Cleared when a damage path takes the section's structure below zero
    /// or the section handler runs for it. Under
    /// [`crate::empty_sections::EmptySections::Standing`] the catch-all
    /// settle leaves such a section standing, as neither original build has
    /// a sweep that would take it. See [`crate::empty_sections`].
    pub unstruck_empty: [bool; SECTION_COUNT],
    /// Which legs have already been held once by the two-stage leg rule.
    ///
    /// **This project's, not the module's.** The module has no such mark: its
    /// leg arm draws afresh every time a leg is emptied, which is what makes
    /// the cost of a leg a hit count rather than an amount of damage. Under
    /// `LegLoss::TwoStage` a leg holds the first time and goes the second, and
    /// this is what remembers which one it is. Only the two leg indices are
    /// ever set; the array is the full eight so it indexes like
    /// [`Self::destroyed_marks`] beside it. See
    /// `mercs_sim::mission_runtime::LegLoss`.
    pub hobbled: [bool; SECTION_COUNT],
    /// The Mech's death, which is a mark and not a section at zero: what
    /// full-unit destruction (`0x10035EF6`) leaves on the object — `+0x14 |=
    /// 6`, the two lifecycle bits, and the mode `+0xDD4 = 4` — reached from
    /// the centre torso's tail after its throw and from the head's one draw
    /// in five, which throws nothing. The runtime lights the death (effect
    /// 13, the burning wreck, the world's destruction flags) from this mark
    /// wherever it was set: a shot, a splash, a collision or a landing.
    ///
    /// **And it gates the step**: with the mark set, the pilot's command
    /// block and the weapon update do not run — both are state-`2` gated in
    /// the control update — so the ramp targets hold and nothing fires. See
    /// [`Self::step_over_support`].
    pub destroyed: bool,
    /// **The sections as they stood when the Mech died**, for its salvage
    /// record. Full-unit destruction (`0x10035EF6`) adds the Mech to the
    /// salvage list through `0x10059A10`, which copies the section table into
    /// the list's node there and then. So what the burning wreck, a later
    /// splash or a nuke does to it never reaches the record, and a Mech
    /// killed through the head is recovered nearly whole. `None` while it
    /// lives; set once by `MissionRuntime::light_death`.
    pub sections_at_death: Option<[SectionDurability; SECTION_COUNT]>,
    /// **The wreck has come apart**, `+0xE40 & 0x100`, set by `0x1003551A`
    /// when the whole model is thrown: nothing of the actor is left to draw,
    /// to strike or to run into, its physical update returns at once
    /// (`0x10038861`) and every later sweep skips it (`0x100349E9`). See
    /// `MissionRuntime::scatter_wreck`.
    pub scattered: bool,
    /// Set on the update a **wreck** lands harder than
    /// [`crate::audio::LANDING_SOUND_SPEED`]: the physical update's landing
    /// arm calls `0x1003551A` for a lifecycle-`4` actor in place of the
    /// touchdown (`0x10039673`–`0x10039683`), so the wreck comes apart where
    /// it lands, with no sound of landing and no damage. The runtime takes
    /// it.
    pub scatter_pending: bool,
    /// **A flyer's wreck let go to fall** (wave 5, V10; ADR 0057, a
    /// placeholder): set once by [`crate::flyer_wrecks::release`] under
    /// [`crate::flyer_wrecks::FlyerWrecks::Fall`]. From then on it rests by
    /// its wreck model's lowest vertex ([`ChassisSpec::wreck_floor`]) rather
    /// than by [`ChassisSpec::rest_height`], so it comes down until the drawn
    /// wreck meets the ground, it asks the support there, and its class's
    /// vertical rule (class 2's absolute height, class 8's controller) no
    /// longer holds it up. Set too for a living fighter without its engines
    /// ([`crate::engine_loss`], `RULE` 153), and never for anything else.
    pub wreck_falls: bool,
    /// **Who shot this fighter's engines out** (`RULE` 153): the last unit
    /// whose damage reached it when it was let go to fall, credited with the
    /// kill where it lands. `None` for every other actor.
    pub engines_shot_by: Option<u32>,
    /// **Whether the ground-follow band follows a descent steeper than 45
    /// degrees** (wave 5, V10): the runtime sets it from its own rule on
    /// every integration. See [`crate::walk_off`].
    pub walk_off: crate::walk_off::WalkOff,
    /// **Whether the ground snap keeps a lifting jet's climb** (ADR 0124):
    /// the runtime sets it from its own rule on every integration. See
    /// [`crate::jump_lift`].
    pub jump_lift: crate::jump_lift::JumpLift,
    /// **Whether the runtime drives this Mech's anti-missile slots** (`RULE`
    /// 112, [`crate::anti_missile`]): the runtime sets it from its rule
    /// every step. While it is set the weapon loop below leaves an `AMS`
    /// slot alone (its cycles are the runtime's, and fire no projectile);
    /// clear, an `AMS` is an ordinary gun, as before 112.
    pub ams_driven: bool,
    /// **The jets are pushing this Mech up on this update**: thrusting, with
    /// a positive vertical acceleration (straight up, no direction held).
    /// Written by every step, read by the snap ([`crate::jump_lift`]).
    pub jets_lifting: bool,
    /// **Whether a walk-off is pushed out from the face it left** (Enhanced,
    /// `RULE` version 93): the runtime sets it from its own rule on every
    /// integration. See [`crate::walkoff_push`].
    pub walkoff_push: crate::walkoff_push::WalkOffPush,
    /// **The push a walk-off took** (`RULE` 93), horizontal units a tick,
    /// held through its fall and taken back out of its velocity on the update
    /// it stands again, so it lands at the speed it walked off at rather than
    /// skating off the push. `None` but between the two.
    pub walkoff_pushed: Option<(f32, f32)>,
    /// **Whether the drive feels the slope it walks on** (`RULE` version
    /// 99, ADR 0174, both presets): the runtime sets it from its own rule on
    /// every integration. See [`crate::slope_pull`].
    pub slope_pull: crate::slope_pull::SlopePull,
    /// **The map's slope limit**, the heading's slope past which the pull
    /// acts ([`crate::slope_pull::slope_limit`]: the planet's `+0x34` where
    /// positive, else the compiled 0.125): the runtime sets it with
    /// [`Self::slope_pull`].
    pub slope_limit: f32,
    /// **The pull's shift of the drive's command on this update**, units a
    /// tick along the heading (ADR 0174): zero off the ground, under thrust,
    /// on a face within the limit, for a flyer, and under
    /// [`crate::slope_pull::SlopePull::Level`]. Written by every step and
    /// read only by [`Self::commanded_speed`], for the presentation; the
    /// drive forms its command afresh each update from the face under it.
    pub slope_shift: f32,
    /// **The sideways drive's numbers, where this Mech has one** (`RULE`
    /// 143, ADR 0283): `Some` only for a pilot seated in a hovercraft under
    /// Enhanced's column, which the runtime arms at seating
    /// ([`crate::hover_strafe`]); `None` for every other actor, Classic and
    /// every recording made before 143, which never read
    /// [`MechInput::strafe`].
    pub hover_strafe: Option<crate::hover_strafe::StrafeTuning>,
    /// **The sideways command on this update**, units a tick along the
    /// pilot's left (negative to his right): what [`MechInput::strafe`] has
    /// built to ([`crate::hover_strafe::step_command`]). Zero for every
    /// Mech [`Self::hover_strafe`] leaves unarmed.
    pub strafe_command: f32,
    /// **A pilot's MASC** (`RULE` 147 and 148, ADRs 0319 and 0320;
    /// [`crate::masc`]): seated by the runtime on a pilot's Mech built with
    /// it, under a rule that works it. `None` on every other, every AI Mech
    /// among them, and the drive is then what it was.
    pub masc: Option<crate::masc::MascState>,
    /// **Whether the chassis is a Clan design**, by the archive's name for
    /// it (`mercs_assets::chassis::CLAN_CHASSIS`): which marks its MASC is
    /// of. `false` for a Mech built without its archive.
    pub clan: bool,
    /// **How fast a class 8 craft's height may move** (wave 5, R13): the
    /// runtime sets it from its own rule on every AI step. See
    /// [`crate::craft_climb`].
    pub craft_climb: crate::craft_climb::CraftClimb,
    /// **A class 8 craft's cruise raised by its route** (`RULE` 126, ADR
    /// 0248, [`crate::craft_routes`]): world units its class's vertical rule
    /// works over, the ground it settles on and the frame of the controller
    /// both moved up by it, so the controller's own cruise comes out this much
    /// higher and it climbs and comes down to it at its own rate. The runtime
    /// sets it every AI update; 0 by default and under every other rule, when
    /// the arithmetic is the recovered rule's exactly. A hired aerotech's
    /// class 2 fighter carries his height over the ground in it too (`RULE`
    /// 149, [`crate::hired_fighter`]).
    pub craft_lift: f32,
    /// **Off an edge**: set on the update a supported actor walks off a
    /// descent steeper than the band follows under
    /// [`crate::walk_off::WalkOff::Fall`], and cleared when it next stands on
    /// something. While it is set the band catches nothing: the actor lands
    /// only on reaching the ground, as both original builds land everything.
    pub off_edge: bool,
    /// Heading at the end of the previous step.
    ///
    /// Feet-to-torso subtracts the heading change from the torso pan, which is
    /// what keeps the torso world-facing while the legs turn underneath it. That
    /// needs the previous heading, so it is state rather than a local.
    pub previous_heading_degrees: f32,

    /// The latched `FEET_TO_TORSO` transient, cleared when the action completes.
    pub feet_to_torso_active: bool,
    /// Set for the one step feet-to-torso completed on.
    ///
    /// The original zeroes its own input object's torso-pan field here and
    /// requests a refresh. This kernel does not own the input object — intent
    /// arrives per tick from a caller — so the equivalent is to tell the caller
    /// its accumulated torso-pan intent is stale. Without it the next tick
    /// re-commands the pan the action just wound out, and the action looks like
    /// it did nothing.
    pub torso_pan_reset_requested: bool,

    pub heat: HeatState,
    pub jump_fuel: i32,
    /// **How many jump jets are left**, `+0xDF8`, seeded from the chassis's
    /// jump rating.
    ///
    /// Carried rather than derived because the critical handler's jump-jet arm
    /// takes them off one at a time (`0x100373F7`), and the last one going
    /// writes the non-operational sentinel into [`Self::jump_fuel`]
    /// (`0x10037418`). `boost-timer.md` names it *level/rating*; it is the
    /// count, and each jet is worth `1 / rating` of the thrust.
    pub jump_jets: i32,
    /// **The jump thrust the jets deliver**, `+0xE20`, seeded at construction
    /// from [`movement::classic_jump_acceleration`].
    ///
    /// Stored rather than recomputed each tick for the same reason as
    /// [`Self::jump_jets`]: a jet critical takes one jet's share of it off
    /// (`0x100373B8`-`0x100373D6`, `capacity - capacity / jets`), and the gyro
    /// arm zeroes it outright (`0x10037645`). With every jet intact it is
    /// exactly what the derivation gives, so nothing moves until a critical
    /// lands.
    pub jump_acceleration: f32,
    /// Remainder carried by the boost recovery, per ADR 0007.
    ///
    /// The original discards it, which at a high frame rate annihilates
    /// recovery — 3.9 percent of nominal at one measured frame rate and 61.3
    /// at another, from the truncation alone. Classic reproduces the rules and
    /// not that artefact, so the remainder is carried here.
    pub jump_recovery_remainder: i32,
    pub slots: Vec<WeaponSlot>,
    pub sections: [SectionDurability; SECTION_COUNT],
    pub ticks: i32,
    /// **A hard landing's damage this step, each leg's**, which the runtime
    /// delivers through the dispatcher
    /// (`MissionRuntime::step_landing_damage`); the Mech does not write its
    /// own legs.
    pub last_landing_damage: Option<f32>,
    /// **The last unit whose damage reached this Mech** (wave 5's D7): the
    /// attacker of the last blow the dispatcher applied, a shot's, a splash's,
    /// a collision's or a critical's, never the Mech's own. A landing is
    /// credited to it, else to nobody (`crate::kill_credit`, the owner's Q5
    /// of stage 7). Neither original build keeps one; written by
    /// `MissionRuntime::deliver` and read by its landing damage alone.
    pub last_damaged_by: Option<u32>,
    /// Whether this Mech's **next** ground contact is its spawn arrival, and so
    /// charges no impact damage.
    ///
    /// A stand-in for the original's landing-damage gate, which stays shut
    /// until the first Mech's start-up is running, rather than anything
    /// recovered — see
    /// [`crate::mission_runtime::StandIns::spawn_fall_is_harmless`], which is
    /// what sets it (moot since `RULE` 46 sets spawns on their ground,
    /// [`crate::spawn_drop`]). Consumed by the first [`Self::snap_to`] whether or not it
    /// had damage to suppress, so a Mech that spawns already standing on its
    /// support spends it immediately and pays for every later fall in full.
    ///
    /// Opens `false`: a `MechState` with no mission around it has not spawned
    /// into a world with holes in it.
    pub spawn_landing_grace: bool,
    /// Shots this step emitted, cleared at the start of the next.
    ///
    /// Reusing the allocation rather than returning a fresh vector keeps a
    /// firing Mech from allocating every tick, and the replay contract sees the
    /// same contents either way.
    pub last_shots: Vec<FiredShot>,
    /// Set on the update a toppling body lands — the fall's `+0xE42` bit `8`
    /// newly set — which is the update the original plays the crash on
    /// (`0x10039EFF`, [`crate::audio::CRASH_SOUND`]). The runtime takes it
    /// and clears it; nothing in the Mech reads it.
    pub crash_pending: bool,
    /// The vertical speed a landing snapped from, when it was below
    /// [`crate::audio::LANDING_SOUND_SPEED`]: the physical update's landing
    /// arm plays a touchdown on it (`0x1003969B`). The runtime takes it.
    pub landing_impact: Option<f32>,
    /// Set when the pilot's power key shuts the reactor down, for the cue
    /// the power arm plays (`0x1003BB43`); never by the heat. The runtime
    /// takes it.
    pub shutdown_pending: bool,
    /// **The pilot has shut the reactor down** (`SHUTDOWN_MECH`; see
    /// `MissionRuntime::request_power_toggle`): the lifecycle's shut-down
    /// state `3` reached by the key rather than by the heat's latch. Cooling
    /// doubles in it as in a heat shutdown (`docs/behavior/heat.md`: the
    /// multiplier reads the lifecycle, `2 if state == 3`), and the heat's own
    /// exit does not end it: only the key does.
    pub powered_down: bool,
    /// **The share of its dissipation the water it stands in adds** (item
    /// 11, [`crate::water_cooling`]): set by the runtime from the water's
    /// depth over its feet before each step, zero out of the water.
    pub water_cooling: f32,
    /// **A net game's unlimited ammunition** (the match options' `+0`,
    /// [`crate::match_options::MatchOptions::unlimited_ammunition`]): the
    /// round-taking skips this Mech and an empty bin no longer stops it
    /// firing (`0x1000CF2E`, `0x1006C5D4`). Set by the runtime on every
    /// pilot before each step; never on an AI actor, and never in single
    /// player.
    pub unlimited_ammunition: bool,
    /// **A net game's heat tracking off** (the match options' `+4` clear):
    /// the heat update holds this Mech's heat at zero (`0x10035A9B`). Set by
    /// the runtime on every pilot before each step, as above.
    pub heat_held: bool,
    /// Whether the jets fired on this update: commanded, with fuel to burn.
    pub jets_firing: bool,
    /// The fuel before this update spent any, for the boost helper's
    /// warning threshold.
    pub jump_fuel_before: i32,
    /// Rounds remaining, one bin per class, spent as the Mech fires.
    pub ammunition: Vec<crate::ammunition::Bin>,
    pub ammunition_loads: Vec<crate::ammunition::Load>,
    /// The slot a group command last advanced to, mirroring the original's
    /// Mech-object `+0xDE0`.
    ///
    /// **Separate from [`MechInput::selected_weapon`], and that is a divergence.**
    /// The original keeps one cursor and drives it from both the group keys and
    /// the weapon-cycle key; this project's ordinary trigger takes its slot from
    /// the input every tick, which is a contract several callers rely on. Keeping
    /// the group cursor here lets both exist without either overwriting the other,
    /// and from the pilot's seat the two behave the same.
    pub group_cursor: Option<usize>,
    /// The fire latch, the original's Mech-object `+0xE40` bit 0.
    ///
    /// Set when a group command is taken and cleared only when no group command is
    /// held, so one press yields one shot however long the key is down.
    pub group_latched: bool,
    /// **Firing cycles the alpha strike has opened over this Mech's life.**
    ///
    /// A command that reaches the weapons and a command that is swallowed by a
    /// key handler look identical from the cockpit, and this is what tells
    /// them apart. See [`crate::weapons::alpha_strike`].
    pub alpha_strikes: u32,
    /// **Firing cycles a group volley has opened over this Mech's life**, the
    /// counterpart to [`Self::alpha_strikes`] and counted for the same reason:
    /// a command that reaches the weapons and one swallowed by a key handler
    /// look identical from the cockpit.
    pub volleys: u32,
    /// Whether a group command fires its whole group at once while group fire
    /// is engaged.
    ///
    /// **This project's own rule** — the module walks the group one weapon at a
    /// time whatever the toggle says. `false` is `MERCS_GROUP_FIRE=classic`.
    /// See [`crate::weapons::group_volley`].
    pub group_volleys: bool,
    /// **This actor's trigger is the current group's, control byte `+0x27`**
    /// (`RULE` 119, ADR 0241): an AI pilot whose record has a mode, which the
    /// original's aim routines send there (`0x10005540`, `0x100057BE`). Its
    /// fire flag then sweeps every ready weapon of the cursor's group
    /// ([`crate::ai_group_fire::sweep`]) where it otherwise fires the
    /// cursor's slot. Set by the runtime each AI tick; `false` for the
    /// player, under the rule before 119 and `MERCS_AI_GROUP_FIRE=cursor`.
    pub group_trigger: bool,
    /// The fire latch for [`Self::group_trigger`], the original's `+0xE40`
    /// bit 0 as the AI reaches it: set by a sweep, cleared on an update whose
    /// fire flag is clear (`0x1006C021`). Separate from
    /// [`Self::group_latched`], which the player's group keys clear on every
    /// update none is held.
    pub group_trigger_latched: bool,
    /// **Firing cycles the group trigger's sweep has opened over this Mech's
    /// life**, counted as [`Self::alpha_strikes`] is.
    pub group_sweeps: u32,
    /// **The player's group keys, `;` and the promoted trigger sweep the
    /// group** (`RULE` 129, Classic's column; [`crate::group_keys`]): set by
    /// the runtime each step for a seated pilot from its `group_keys`; `false`
    /// (the walk) for an AI actor, under the rule before 129 and
    /// `MERCS_GROUP_KEYS=walk`. The sweep's cycles count in
    /// [`Self::group_sweeps`].
    pub group_sweep: bool,
    /// **The slots the held press has opened**, a bit a slot (`RULE` 129):
    /// the sweep's, and each one the held key has re-opened since. While the
    /// key is held a repeating one of them re-opens at its recycle, the
    /// original's state 3 (`0x1006C454`-`0x1006C4D5`, `0x1006C113`); nothing
    /// else opens, so a weapon that was recycling at the press stays silent
    /// until the next. Cleared on the release.
    pub swept_slots: u32,
    /// **The chain trigger shares the fire latch and fires the cursor's
    /// slot only if it is ready at the press** (`RULE` 133, Classic's
    /// column; [`crate::group_keys::GroupKeys::Cursor`]): set by the runtime
    /// each step for a seated pilot; `false` for an AI actor and under every
    /// other rule. See [`Self::sweep_group_keys`].
    pub one_cursor: bool,
    /// **A group key under chain fire is the chain trigger on its group**
    /// (`RULE` 134, Classic's column; [`crate::group_keys::GroupKeys::Toggle`]
    /// with chain fire engaged): its press selects into the group and then
    /// opens the cursor's slot only if it is ready (else the busy sound), its
    /// release steps the cursor, as the trigger's do. Set by the runtime each
    /// step for a seated pilot; `false` for an AI actor, under group fire and
    /// under every other rule. See [`Self::sweep_group_keys`].
    pub group_key_trigger: bool,
    /// **Each held group key fires its own group in its own mode** (`RULE`
    /// 137, Enhanced's column; [`crate::group_keys::GroupKeys::Together`]):
    /// set by the runtime each step for a seated pilot; `false` for an AI
    /// actor and under every other rule. See [`Self::fire_groups_together`].
    pub groups_together: bool,
    /// **The groups in group fire, a bit a group** (bit 0 group 1), the
    /// pilot's `group_fire_by_group` handed in by the runtime each step under
    /// [`Self::groups_together`]; read nowhere else.
    pub group_modes: u8,
    /// **Each group key's own fire latch** under [`Self::groups_together`],
    /// a bit a group: set by the key's press, cleared on an update it is not
    /// held. [`Self::group_latched`] stays the trigger's and `;`'s.
    pub key_latches: u8,
    /// **The weapon each held chain fire group key fired on its press**
    /// under [`Self::groups_together`], re-fired while that key is held as
    /// the walk's held key re-fires the cursor's; `None` when the key is up.
    pub key_slots: [Option<usize>; crate::group_keys::WEAPON_GROUPS],
    /// **A weapon's groups are a set** (`RULE` 142, Enhanced's column;
    /// [`crate::group_keys::GroupKeys::Shared`], ADR 0282): every group
    /// membership test reads the slot's
    /// [`crate::weapons::WeaponSlot::groups`] instead of its mount's one
    /// group. Set by the runtime for a seated pilot at assembly and each
    /// step; `false` for an AI actor and under every other rule.
    pub shared_groups: bool,
    /// **The grid's cell cursor** (`RULE` 142): the weapon row and the
    /// group column the grid inputs move and toggle, and the group `\`
    /// flips. Moved by the runtime; unread under every other rule.
    pub grid_cursor: GridCursor,
    /// **The group the trigger fires under `RULE` 142** (`FIRE_WEAPON_GROUP`
    /// and the promoted trigger): the selected weapon's group as the runtime
    /// reads it each step (one group, the cursor's of several, none).
    /// Unread under every other rule, where the cursor's slot's group is.
    pub trigger_group: Option<u8>,
    /// **A trigger press found the cursor's slot not ready** (`RULE` 133):
    /// the original's busy sound, `0x15D`, once a press. Set by the weapon
    /// update, which has no sound list; the runtime takes it after the
    /// update and asks for the sound.
    pub busy_press: bool,
    /// Each section's live critical assignments, from
    /// [`ChassisSpec::critical_slots`] and shrinking as critical hits remove
    /// them (`0x10037A7F`: the hit slot removed and the prefix shifted).
    pub critical_slots: [Vec<u16>; SECTION_COUNT],
}

/// Unit vector for a heading and a pitch, both in degrees.
///
/// Heading zero points along `+Z` and pitch is positive upward, matching the
/// forward basis the drive uses. Pitch is the **presentation** torso pitch —
/// the halved one — because that is where the torso is actually pointing.
fn aim_direction(heading_degrees: f32, pitch_degrees: f32) -> Vector3 {
    let heading = heading_degrees.to_radians();
    let pitch = pitch_degrees.to_radians();
    let horizontal = pitch.cosine();
    Vector3 {
        x: heading.sine() * horizontal,
        y: pitch.sine(),
        z: heading.cosine() * horizontal,
    }
}

fn ramp(duration_ticks: f32) -> ClassicRamp {
    ClassicRamp {
        last_tick: 0,
        target: 0.0,
        current: 0.0,
        duration_ticks,
    }
}

impl MechState {
    /// **Whether this Mech has weapons and not one of them can fire**,
    /// `0x10064C70`.
    ///
    /// The original walks the slot array and asks `0x10006032` of each — which
    /// is [`crate::ammunition::Supply::available`], reproduced here already —
    /// and answers *yes* only when nothing passed **and the Mech had slots to
    /// begin with**. The second half matters: a chassis with no weapons at all
    /// is not "out of ammunition", it was never armed, and the original is
    /// careful to say so.
    ///
    /// A slot a critical destroyed cannot fire either, which the original
    /// expresses through the same array; this reads the flag directly.
    ///
    /// Its one caller is the manoeuvre selector's last-resort block, so this is
    /// the test that decides whether an actor rams or runs.
    #[must_use]
    pub fn is_out_of_ammunition(&self) -> bool {
        if self.slots.is_empty() {
            return false;
        }
        !self.slots.iter().any(|slot| {
            if slot.destroyed {
                return false;
            }
            let Some(class) = slot.mount.catalog_index else {
                return true;
            };
            if !crate::ammunition::needs_a_bin(class) {
                return true;
            }
            self.ammunition
                .iter()
                .any(|bin| bin.class_index == class && bin.has_rounds())
        })
    }

    /// **Whether the weapon in `slot` can fire**, as
    /// [`Self::is_out_of_ammunition`] asks it of each slot: not destroyed by a
    /// critical, and an energy weapon or one whose bin still has rounds.
    /// `false` for a slot the Mech does not have.
    #[must_use]
    pub fn can_fire(&self, slot: usize) -> bool {
        let Some(slot) = self.slots.get(slot).filter(|slot| !slot.destroyed) else {
            return false;
        };
        let Some(class) = slot.mount.catalog_index else {
            return true;
        };
        !crate::ammunition::needs_a_bin(class)
            || self
                .ammunition
                .iter()
                .any(|bin| bin.class_index == class && bin.has_rounds())
    }

    /// The four-bit level a section's parts are **drawn** at, `0` untouched
    /// and `15` stripped.
    ///
    /// Nothing in the simulation reads it: it is computed for the picture, and
    /// its inputs are the section's own durability and the chassis record's
    /// metadata word. See [`crate::damage::damage_appearance_level`].
    #[must_use]
    pub fn damage_appearance_level(&self, section: usize) -> u8 {
        let code = u16::try_from(section).unwrap_or(u16::MAX).saturating_add(1);
        let Some(location) = crate::damage::BodyLocation::from_runtime_index(code) else {
            return 0;
        };
        // Against the section undamaged, so a Mech launched damaged shows
        // its damage from the first frame (the owner's, 2026-10-02; the
        // 8-bit build's spawn sweep paints it, `0x10029030`).
        crate::damage::damage_appearance_level_scaled(
            &self.sections[section],
            &self.undamaged[section],
            self.spec.section_metadata[section],
            location,
            self.spec.armour_scale(),
            self.spec.structure_scale(),
        )
    }

    /// **Re-time every mounted weapon** (`RULE` 81, [`weapons::paced`]): the
    /// spec's mounts and the slots' copies take the class `pace` derives from
    /// the one they hold. For a Mech or vehicle as built, before it fires; a
    /// mount built by hand takes it the same way.
    pub fn set_weapon_pace(&mut self, pace: weapons::WeaponPace) {
        for mount in &mut self.spec.weapons {
            mount.class = weapons::paced(mount.class, mount.catalog_index, pace);
        }
        for slot in &mut self.slots {
            slot.mount.class = weapons::paced(slot.mount.class, slot.mount.catalog_index, pace);
        }
    }

    /// **A machine gun's rounds a unit** (`RULE` 138,
    /// [`crate::machine_gun_rounds`]): every `MGun` and `cMGun` slot takes
    /// `rounds`' count; every other weapon keeps one. For a Mech or vehicle
    /// as built, before it fires.
    pub fn set_machine_gun_rounds(&mut self, rounds: crate::machine_gun_rounds::MachineGunRounds) {
        for slot in &mut self.slots {
            if slot
                .mount
                .catalog_index
                .is_some_and(crate::machine_gun_rounds::is_machine_gun)
            {
                slot.rounds_a_unit = rounds.rounds_a_unit();
                slot.round_spacing_ticks =
                    if rounds == crate::machine_gun_rounds::MachineGunRounds::Cycle {
                        (slot.mount.class.cycle_ticks() / slot.rounds_a_unit).max(1)
                    } else {
                        crate::machine_gun_rounds::ROUND_SPACING_TICKS
                    };
                slot.rounds_owed = 0;
            }
        }
    }

    #[must_use]
    pub fn new(spec: ChassisSpec, gravity: ClassicGravity) -> Self {
        let sections = spec.sections;
        let ammunition = spec.ammunition.clone();
        let aim_ramp_ticks = if spec.actor_class == EMPLACEMENT_CLASS {
            EMPLACEMENT_AIM_RAMP_TICKS
        } else {
            DRIVE_RESPONSE_TICKS as f32
        };
        let beacon = false;
        let critical_slots = spec.critical_slots.clone();
        let slots = spec.weapons.iter().copied().map(WeaponSlot::new).collect();
        let heat = HeatState::new(spec.base_cooling);
        // Construction writes the charge one of exactly three ways: a full
        // charge when the rating is positive, and two distinct non-operational
        // sentinels otherwise. The two negatives are not interchangeable.
        let jump_fuel = match spec.jump {
            j if j > 0 => movement::JUMP_FUEL_CAPACITY,
            0 => -2,
            _ => -1,
        };
        // The derived thrust, once, and the jets that deliver it. A chassis
        // with no rating has neither; a movement value of zero would divide by
        // zero, so a non-finite derivation is taken as none.
        let jump_jets = spec.jump.max(0);
        let jump_acceleration = if jump_jets > 0 {
            let derived = movement::classic_jump_acceleration(spec.movement, spec.jump);
            if derived.is_finite() { derived } else { 0.0 }
        } else {
            0.0
        };
        Self {
            beacon,
            spec,
            gravity,
            pace: None,
            alpha_strikes: 0,
            volleys: 0,
            group_volleys: true,
            group_trigger: false,
            group_trigger_latched: false,
            group_sweeps: 0,
            group_sweep: false,
            swept_slots: 0,
            one_cursor: false,
            group_key_trigger: false,
            groups_together: false,
            group_modes: 0,
            key_latches: 0,
            key_slots: [None; crate::group_keys::WEAPON_GROUPS],
            shared_groups: false,
            grid_cursor: GridCursor::default(),
            trigger_group: None,
            busy_press: false,
            throttle_ramp: ramp(DRIVE_RESPONSE_TICKS as f32),
            reverse_direction: false,
            throttle_band: 0,
            movement_mode: -1,
            gait_cycle: None,
            reverse_by_cycle: false,
            yaw_ramp: ramp(DRIVE_RESPONSE_TICKS as f32),
            torso_pan_ramp: ramp(aim_ramp_ticks),
            torso_tilt_ramp: ramp(aim_ramp_ticks),
            is_local_player: true,
            position: Vector3::default(),
            integrated_position: Vector3::default(),
            // A freshly placed actor has not been caught by anything yet, which
            // is the zeroed field the original spawns with. It falls on its first
            // update, and every scene in the archive that drops its actors in from
            // altitude depends on that.
            supported: false,
            climb_divisor: movement::CLIMB_CORRECTION_DIVISOR,
            power: movement::PowerState::default(),
            horizontal_velocity_snap: false,
            motion_x: AxisMotion {
                position: 0.0,
                velocity: 0.0,
            },
            motion_y: AxisMotion {
                position: 0.0,
                velocity: 0.0,
            },
            motion_z: AxisMotion {
                position: 0.0,
                velocity: 0.0,
            },
            heading_degrees: 0.0,
            impairment: 1.0,
            pitch_degrees: 0.0,
            fall: None,
            landing_nodes: [None; 2],
            aim_distance: crate::aim_distance::AimDistance::default(),
            destroyed_marks: [false; SECTION_COUNT],
            undamaged: sections,
            unstruck_empty: sections.map(|s| {
                crate::empty_sections::authored_empty(s.front_armor, s.rear_armor, s.internal)
            }),
            hobbled: [false; SECTION_COUNT],
            destroyed: false,
            sections_at_death: None,
            scattered: false,
            scatter_pending: false,
            wreck_falls: false,
            engines_shot_by: None,
            walk_off: crate::walk_off::WalkOff::Fall,
            jump_lift: crate::jump_lift::JumpLift::Climb,
            ams_driven: false,
            jets_lifting: false,
            walkoff_push: crate::walkoff_push::WalkOffPush::Recovered,
            walkoff_pushed: None,
            slope_pull: crate::slope_pull::SlopePull::Level,
            slope_limit: crate::slope_pull::CLASSIC_SLOPE_LIMIT,
            slope_shift: 0.0,
            hover_strafe: None,
            strafe_command: 0.0,
            masc: None,
            clan: false,
            craft_climb: crate::craft_climb::CraftClimb::PerUpdate,
            craft_lift: 0.0,
            off_edge: false,
            previous_heading_degrees: 0.0,
            feet_to_torso_active: false,
            torso_pan_reset_requested: false,
            heat,
            jump_fuel,
            jump_jets,
            jump_acceleration,
            jump_recovery_remainder: 0,
            slots,
            sections,
            ticks: 0,
            last_landing_damage: None,
            last_damaged_by: None,
            spawn_landing_grace: false,
            last_shots: Vec::new(),
            crash_pending: false,
            landing_impact: None,
            shutdown_pending: false,
            powered_down: false,
            water_cooling: 0.0,
            unlimited_ammunition: false,
            heat_held: false,
            jets_firing: false,
            jump_fuel_before: 0,
            ammunition,
            ammunition_loads: Vec::new(),
            group_cursor: None,
            group_latched: false,
            critical_slots,
        }
    }

    /// Horizontal forward basis derived from the current heading.
    #[must_use]
    pub fn forward(&self) -> ForwardBasis {
        let radians = self.heading_degrees.to_radians();
        ForwardBasis {
            x: radians.sine(),
            z: radians.cosine(),
        }
    }

    #[must_use]
    pub fn jump_capable(&self) -> bool {
        self.jump_fuel >= 0
    }

    /// `JETTISON_AMMO`, `0x1006D162`: dump **the selected weapon's own bin**.
    ///
    /// Not every bin. The recovered function takes the selected weapon
    /// (`mech[+0xDE0]`), finds its slot, resolves the bin at
    /// `mech + 0x1A4 + slot[+0x20] * 0xDA` when `slot[+0x20]` is inside
    /// `mech[+0x1A0]`, and works on that one. Reading it to its end — the
    /// earlier reading stopped at `0x1006D1CD` — gives four refusals and four
    /// effects.
    ///
    /// It refuses when nothing is selected, when the selected weapon resolves
    /// no bin, when the class's **projectiles per cycle** (`catalog +0x2C`) is
    /// not positive, and when the bin already holds nothing. That third one is
    /// the surprise: the field the guard reads is the cycle count, not the
    /// ammunition figure, so it is a test that the class fires anything at all
    /// rather than a test that it uses rounds.
    ///
    /// When it proceeds it asks for sound `0xA7` **twice** — once at priority
    /// `0x50` and once at `0x32`, which is the code as read and not a
    /// transcription slip — posts message `0x22`, disables **every weapon slot
    /// of the bin's class** by writing `-1` into the slot state
    /// `slot[+0x08]`, clears the bin's registered ammunition records, and
    /// zeroes the rounds.
    ///
    /// `-1` is outside the slot state machine, whose states are `1` ready, `2`
    /// firing and `3` auto-repeat recycle, so a jettisoned weapon never fires
    /// again — the same field and the same value a critical hit writes
    /// (`0x10036C99`), which is why [`WeaponSlot::destroyed`] carries both.
    /// The cause differs and the state does not.
    ///
    /// Physical loads are emptied with the aggregate; the return writer removes
    /// their records and critical cells, while retaining the weapon mounts.
    ///
    /// Returns whether anything was dumped, which is the original's own
    /// return value.
    pub fn jettison_ammunition(&mut self, selected: Option<usize>) -> bool {
        // `mech[+0xDE0] == -1`: nothing selected.
        let Some(index) = selected else {
            return false;
        };
        let Some(slot) = self.slots.get(index) else {
            return false;
        };
        // The bin, resolved by class exactly as the firing path resolves it.
        let Some(class) = slot
            .mount
            .catalog_index
            .filter(|class| crate::ammunition::needs_a_bin(*class))
        else {
            return false;
        };
        if slot.mount.class.projectiles_per_cycle <= 0 {
            return false;
        }
        let Some(bin) = self
            .ammunition
            .iter()
            .position(|bin| bin.class_index == class)
        else {
            return false;
        };
        // An empty bin is nothing to dump, and so is an unlimited one: the
        // test is `> 0`, and [`crate::ammunition::UNLIMITED`] is `-1`.
        if self.ammunition[bin].rounds <= 0 {
            return false;
        }
        self.ammunition[bin].rounds = 0;
        for load in self
            .ammunition_loads
            .iter_mut()
            .filter(|l| l.class_index == class)
        {
            load.rounds = 0;
        }
        for slot in &mut self.slots {
            if slot.mount.catalog_index == Some(class) {
                slot.destroyed = true;
            }
        }
        true
    }

    /// Torso pitch, yaw and roll for presentation, from the ramps as they
    /// currently stand.
    ///
    /// The actor heading is the leg yaw and the torso pan stays relative to it,
    /// so this is the articulation a model receives and **not** a world-space
    /// facing. Pitch is halved and a shut-down Mech's torso levels, both of
    /// which are the recovered rule and live in the movement kernel.
    #[must_use]
    pub fn torso_articulation(&self) -> movement::TorsoArticulation {
        if self.is_emplacement() {
            // `0x10058A82`–`0x10058AFA`: the tilt node takes the tilt ramp's
            // current value whole, and the pan node the pan's, whatever the
            // lifecycle state.
            return movement::TorsoArticulation {
                pitch: self.torso_tilt_ramp.current,
                yaw: self.torso_pan_ramp.current,
                roll: 0.0,
            };
        }
        movement::classic_torso_articulation(
            self.torso_tilt_ramp.current,
            self.torso_pan_ramp.current,
            !self.heat.shut_down && !self.powered_down,
        )
    }

    /// Whether this actor is an emplacement, raw class
    /// [`EMPLACEMENT_CLASS`].
    #[must_use]
    pub fn is_emplacement(&self) -> bool {
        self.spec.actor_class == EMPLACEMENT_CLASS
    }

    /// **Whether this actor runs the Mech's callbacks without being a Mech**:
    /// raw classes 2, 4, 5 and 8. Its model's root is drawn at the original's
    /// origin, so it stands on [`ChassisSpec::rest_height`] rather than on its
    /// lowest vertex.
    #[must_use]
    pub fn is_shared_family_vehicle(&self) -> bool {
        matches!(self.spec.actor_class, 2 | 4 | 5 | 8)
    }

    /// **Whether this actor is a flying craft**: a shared-family vehicle
    /// whose model is drawn clear of its support, its position's rest
    /// height ([`ChassisSpec::rest_height`]) and its model's lowest vertex
    /// over that position ([`ChassisSpec::model_floor`]) together more than
    /// [`FLYER_CLEARANCE`]. Every placed helicopter, fighter and DropShip of
    /// the archive is one, `AIRCRFTA` included, whose frame rests on the
    /// ground with its root authored 10,000 up; a tank or a submarine is
    /// drawn on its support and a Mech is not one of the family. ADR 0041 is
    /// the reader that decides anything; the contact trace and the client's
    /// census of drawn chassis name it.
    ///
    /// Until `RULE` version 30 (placeholder) the class was the rest height
    /// alone, [`Self::flies_by_rest_height`], which left `AIRCRFTA` out; a
    /// recording made before it replays with that ([`FlyerClass`]).
    #[must_use]
    pub fn flies(&self) -> bool {
        self.is_shared_family_vehicle()
            && self.spec.rest_height + self.spec.model_floor > FLYER_CLEARANCE
    }

    /// The flyer class before `RULE` version 30: a shared-family vehicle
    /// whose position rests above its support.
    #[must_use]
    pub fn flies_by_rest_height(&self) -> bool {
        self.is_shared_family_vehicle() && self.spec.rest_height > 0.0
    }

    /// Whether this actor is a flyer under `class`.
    #[must_use]
    pub fn flies_under(&self, class: FlyerClass) -> bool {
        match class {
            FlyerClass::RestHeight => self.flies_by_rest_height(),
            FlyerClass::Drawn => self.flies(),
        }
    }

    /// **How far above this project's position the original's origin is**:
    /// `MGEO` field 0 less [`ChassisSpec::rest_height`]. The original rests
    /// an actor's origin field 0 over its support and draws its model's root
    /// there (`0x1003985B`); a vehicle's position here is its model's frame,
    /// the root's authored height below that, and a Mech's is its feet.
    ///
    /// **It is where both original builds centre the target box**, which
    /// projects the object's own position (`0x10033E92`, the 8-bit
    /// `0x10025A90`). On a helicopter whose root is authored high in its
    /// frame (`AIRCRFTA` at 10,000) it is the only height on the model: the
    /// frame is on the ground. Presentation reads it; nothing in the
    /// simulation does.
    #[must_use]
    pub fn origin_lift(&self) -> f32 {
        self.spec.vertical_extent - self.spec.rest_height
    }

    /// Whether this actor is a Mech, raw class [`MECH_CLASS`]: the only kind
    /// the player flies.
    #[must_use]
    pub fn is_mech(&self) -> bool {
        self.spec.actor_class == MECH_CLASS
    }

    /// **Whether this actor's aim turns its chassis's first `THNG` node**
    /// rather than the node this project names a Mech's torso: every class
    /// but a Mech. The original turns that node for every class (`+0xD90`),
    /// and the name rule a Mech is posed by agrees with it on 62 of 67 Mech
    /// chassis and on no other. See `mercs_assets::pose::mount_torso_channels`.
    #[must_use]
    pub fn turns_about_mount(&self) -> bool {
        !self.is_mech()
    }

    /// Where the torso points in world terms: the leg heading plus the pan.
    ///
    /// This is what a weapon fires along, and it is derived rather than stored
    /// so the two can never drift apart.
    #[must_use]
    pub fn torso_heading_degrees(&self) -> f32 {
        self.heading_degrees + self.torso_pan_ramp.current
    }

    /// **The gravity its movement capacity is divided by**: the map's
    /// ([`Self::gravity`], both builds' one division at spawn) unless the
    /// runtime has set another ([`Self::pace`], spa3's pace, wave 5's R17).
    /// What falls, climbs on its jets or drops a shot keeps
    /// [`Self::gravity`]; only what [`movement::classic_movement_capacity`]
    /// scales reads this.
    #[must_use]
    pub fn pace_gravity(&self) -> ClassicGravity {
        self.pace.unwrap_or(self.gravity)
    }

    /// **Whether a drive that is not raw class 4's reverses this update**:
    /// the walk cycle's current gait under `RULE` 130 (never, without a
    /// cycle), the reverse byte otherwise.
    fn reverses_by_gait(&self) -> bool {
        if self.reverse_by_cycle {
            self.gait_cycle
                .as_ref()
                .is_some_and(crate::animation::GaitCycle::reversing)
        } else {
            self.reverse_direction
        }
    }

    /// **Whether `input` commands a jump**, as the drive and the MASC read
    /// it: the reactor up, a pilot, the key, and a charge that is no
    /// sentinel. The thrust needs charge left as well.
    #[must_use]
    pub fn jump_commanded(&self, input: &MechInput) -> bool {
        self.power.running()
            && !self.heat.shut_down
            && !self.destroyed
            && input.jump
            && self.jump_fuel >= 0
    }

    /// **The speed the drive commands**, units a tick along the heading,
    /// negative in reverse: the throttle as the drive reads it (centred,
    /// through its dead zone, halved and negated in reverse, raw class 4
    /// reversing on its movement mode), which a collision's shove or a wall
    /// does not change. Read-only, for the presentation (the planted gait's
    /// brace against what stops it); the drive in [`Self::step_supported_by`]
    /// forms the same from the same fields, which
    /// `the_commanded_speed_is_the_drives` holds it to.
    #[must_use]
    pub fn commanded_speed(&self) -> f32 {
        let capacity = movement::classic_movement_capacity(self.spec.movement, self.pace_gravity());
        let forward_command =
            movement::classic_commanded_speed(self.throttle_ramp.current, capacity);
        let reversing = if self.spec.actor_class == REVERSE_COUPLED_CLASS {
            self.movement_mode == 2
        } else {
            self.reverses_by_gait()
        };
        let command = if reversing && forward_command != 0.0 {
            movement::classic_reverse_command(forward_command)
        } else {
            forward_command
        };
        // And MASC's factor, when the last update's drive took it.
        let command = match self.masc {
            Some(masc) if masc.pushing => command * masc.speed_factor(),
            _ => command,
        };
        // And the slope pull's shift on the last update (ADR 0174): the
        // drive's command, which a Mech walking up or down a ramp settles on.
        if self.slope_shift == 0.0 {
            command
        } else {
            command + self.slope_shift
        }
    }

    /// **The drive's command under the slope pull** (`RULE` version 99, ADR
    /// 0174), from `commanded`, the throttle's: shifted by gravity's pull
    /// along the heading's slope on the face under the Mech, which `slope`
    /// answers ([`Self::step_over_sloped_support`]). Unshifted under
    /// [`crate::slope_pull::SlopePull::Level`], for a flyer (a craft
    /// standing on the air over a hillside feels none of it), on a level
    /// face and within the map's limit. Records the shift in
    /// [`Self::slope_shift`].
    fn slope_pulled_command<S>(
        &mut self,
        commanded: f32,
        forward: ForwardBasis,
        slope: &mut S,
    ) -> f32
    where
        S: FnMut(Vector3) -> Option<Vector3>,
    {
        self.slope_shift = 0.0;
        if self.slope_pull != crate::slope_pull::SlopePull::Pulled || self.flies() {
            return commanded;
        }
        let Some(normal) = slope(self.support_query()) else {
            return commanded;
        };
        let s = crate::slope_pull::heading_slope(forward.x, forward.z, normal);
        let pull = crate::slope_pull::pull_per_tick(self.gravity.magnitude(), s, self.slope_limit);
        let driven = crate::slope_pull::drive_command(commanded, pull);
        self.slope_shift = driven - commanded;
        driven
    }

    /// **The sideways command under the slope pull** (`RULE` 143 over
    /// `RULE` 99): `command`, units a tick along `left`, shifted by gravity's
    /// pull along `left`'s slope on the face under the Mech, as
    /// [`Self::slope_pulled_command`] shifts the forward command along the
    /// heading's. Unshifted where that is; it leaves [`Self::slope_shift`],
    /// the forward command's, alone.
    fn slope_pulled_side<S>(&self, command: f32, left: ForwardBasis, slope: &mut S) -> f32
    where
        S: FnMut(Vector3) -> Option<Vector3>,
    {
        if self.slope_pull != crate::slope_pull::SlopePull::Pulled || self.flies() {
            return command;
        }
        let Some(normal) = slope(self.support_query()) else {
            return command;
        };
        let s = crate::slope_pull::heading_slope(left.x, left.z, normal);
        let pull = crate::slope_pull::pull_per_tick(self.gravity.magnitude(), s, self.slope_limit);
        crate::slope_pull::drive_command(command, pull)
    }

    /// Advance one logical tick over the ground plane at `Y = 0`.
    ///
    /// **That is the recovered fallback, not a stand-in.** The support query
    /// returns the compiled constant `0.0` when its walk finds no candidate, and
    /// that constant is exactly the plane the renderer draws — so a caller with no
    /// scene is not approximating one, it is in the case the original is in for
    /// most of every map. A caller that has a scene wants
    /// [`MechState::step_supported_by`].
    pub fn step(&mut self, input: &MechInput, delta_ticks: u32) {
        self.step_supported_by(input, delta_ticks, support::GROUND_PLANE);
    }

    /// Advance one logical tick standing on `support_height`, wherever the step
    /// lands.
    ///
    /// **A fixed height is the caller who has no scene to ask.** A Mech's support
    /// changes every tick it moves and the original queries it at the endpoint the
    /// step reached, so a caller with a scene wants
    /// [`MechState::step_over_support`]; this is the flat-ground case written as
    /// the constant it is.
    pub fn step_supported_by(&mut self, input: &MechInput, delta_ticks: u32, support_height: f32) {
        self.step_over_support(input, delta_ticks, |_| support_height);
    }

    /// Advance one logical tick, taking the support from **where the step landed**.
    ///
    /// The query is handed the integrated endpoint, which is the original's own
    /// argument: `docs/behavior/mech-movement.md` records the physical update
    /// forming `support = query(candidate_x, y, candidate_z)` at `0x10039200`, on
    /// the candidate and not on where the Mech stood before it moved.
    ///
    /// **The difference is a whole step of horizontal travel, and on a slope that
    /// is a height.** Settling to the support under the *previous* position leaves
    /// a Mech walking uphill permanently one step low — far enough into the
    /// hillside that the swept collision query reports its body as embedded in the
    /// face it is walking on, and throws it out.
    ///
    /// The height stays a **parameter rather than a field**: it is a value two
    /// subsystems have to agree about, and passing it in makes a stale one
    /// impossible to write.
    pub fn step_over_support<F>(&mut self, input: &MechInput, delta_ticks: u32, support: F)
    where
        F: FnMut(Vector3) -> f32,
    {
        self.step_over_sloped_support(input, delta_ticks, support, |_| None);
    }

    /// [`Self::step_over_support`], with **the slope of the face under a
    /// point** for the drive's pull (`RULE` version 99, ADR 0174): `slope`
    /// answers the unit normal of the face the support stands a point on,
    /// facing up, or `None` where that face is level
    /// ([`crate::support::SupportSurface::normal_at`]). Asked once an update,
    /// where the Mech stands, and only while the drive runs under
    /// [`crate::slope_pull::SlopePull::Pulled`]; with the rule off this is
    /// [`Self::step_over_support`] exactly.
    pub fn step_over_sloped_support<F, S>(
        &mut self,
        input: &MechInput,
        delta_ticks: u32,
        mut support: F,
        mut slope: S,
    ) where
        F: FnMut(Vector3) -> f32,
        S: FnMut(Vector3) -> Option<Vector3>,
    {
        self.ticks += delta_ticks as i32;
        self.last_landing_damage = None;
        self.jets_lifting = false;
        self.last_shots.clear();
        self.torso_pan_reset_requested = false;
        // **A destroyed Mech is not piloted.** The control update runs its
        // weapon update only in lifecycle state `2` (`0x1003A4D1`) and its
        // whole command block — the throttle, reverse, turn, torso, jump and
        // fire writes — only in state `2` as well (`0x1003A57E`), and the
        // death puts the Mech in `4`, or `5` for the local player. So the ramp
        // **targets hold** at whatever they were: nothing writes them again,
        // and nothing reads the input. The physical update integrates a wreck
        // only until it is supported (its exit at `0x1003884D` is for mode
        // `4`, which a player who did not eject is at too); an ejected
        // player's, at `5`, runs on. The runtime applies that half. See
        // `docs/behavior/damage-resolution.md`, *What still runs*.
        let piloted = !self.destroyed;
        if input.feet_to_torso && piloted {
            self.feet_to_torso_active = true;
        }

        // **The whole pilot command block runs in lifecycle state `2` alone.**
        // `0x1003A57E` gates `0x1003A58B`–`0x1003AA92` — the throttle, the
        // reverse, the turn, the torso, the jump and the fire writes — on
        // `+0xDD4 == 2`, which is [`movement::power::RUNNING`].
        //
        // **This used to read `!self.heat.shut_down`**, which is a narrower
        // thing and left two faults the owner flew: the torso still panned
        // while the Mech was shut down, and a Mech that had begun its start-up
        // could drive off before the reactor was up. A Mech is `RUNNING` or it
        // commands nothing.
        //
        // **And the heat's own shutdown with it.** The module has one field:
        // the heat update writes `+0xDD4 = 3` itself, so the lifecycle *is*
        // the shutdown. Here they are two, and a `MechState` with no runtime
        // around it has no one to keep them in step — so both are asked, and
        // either one closes the block.
        let powered = self.power.running() && !self.heat.shut_down;

        // The jump *command* and jump *thrust* are different conditions. The
        // command needs a non-sentinel charge only; thrust needs charge left.
        // The command is what drains the charge and what widens the steering
        // envelope, so a Mech holding jump at zero fuel neither steers on the
        // ground rule nor starts recovering.
        let jump_command = self.jump_commanded(input);
        // **Three guards, and the third is no longer a stand-in.** `0x10038BBF`
        // is the jump input byte, `0x10038BCF` a positive charge, and
        // `0x10038BDF` tests the movement object's `+0xDD4` against `2` — which
        // is this actor's lifecycle state, not the mode the drive reverses on.
        // So a Mech that has not finished starting up cannot jump, and one that
        // has shut down or been destroyed cannot either.
        let thrusting = jump_command && self.jump_fuel > 0 && self.power.running();

        // **An emplacement has none of what follows**: the class 3 physical
        // update `0x10058A32` steps two ramps and poses two nodes and never
        // translates, so there is no throttle, no leg yaw, no drive, no jump
        // and no fall. Its aim is [`Self::step_emplacement_aim`].
        if self.is_emplacement() {
            self.step_emplacement_aim(input, powered && piloted);
        } else {
            // `0x1003AA34`: the axis times the damage impairment. A legged Mech
            // with nothing left to walk on commands nothing.
            if piloted {
                self.throttle_ramp.target = if powered {
                    input.throttle * self.impairment
                } else {
                    0.0
                };
                // Carried rather than ramped: the original's byte is a state, and
                // the drive tests it on the update it is read. A powered-down Mech
                // holds no reverse for the same reason it holds no throttle.
                self.reverse_direction = powered && input.reverse;
            }

            // Steering. The envelope belongs in the ramp *target*, because ramp 3
            // carries the leg yaw rate in degrees per legacy second and not a
            // normalised command — applying the envelope after the ramp would
            // reshape the transient. The speed factor narrows the envelope as the
            // chassis runs, and the jump branch drops it entirely.
            let legs_pan = if powered {
                input.turn * movement::LEG_PAN_INPUT_RANGE
            } else {
                0.0
            };
            // **Divided by the planet's gravity multiplier**, which mission setup
            // does once to the stored capacity. Low gravity makes a Mech faster: a
            // 0.3 world is a 3.33x top speed. **spa3's pace** (R17) hands
            // it another gravity to divide by, its fall unchanged.
            let capacity =
                movement::classic_movement_capacity(self.spec.movement, self.pace_gravity());
            if !piloted {
                // The held target, as above.
            } else if jump_command {
                self.yaw_ramp.target = movement::classic_jump_yaw_target(legs_pan);
            } else {
                // The speed factor takes the **signed chassis speed**, which is the
                // commanded speed and so is centred like the drive's. It read the
                // uncentred product before, which was the same missing 1/64. The
                // factor is within 4e-7 of one at either scale — the angle divisor is
                // 10,000 and neither figure approaches it — so this corrects the
                // quantity rather than the behaviour.
                let signed_speed =
                    movement::classic_commanded_speed(self.throttle_ramp.current, capacity);
                // **And the arm's own guard, which comes before the envelope**
                // (`0x1003AC7E`): a chassis at a standstill turns only if it is the
                // local player and its legs still work. A legged Mech has neither
                // the throttle to move nor a working multiplier, so once its speed
                // has run down it can no longer turn — which is what the owner
                // reported a toppled hostile still doing. See
                // [`movement::classic_legs_may_turn`], which also carries the other
                // half: an AI actor turns by walking and never on the spot.
                self.yaw_ramp.target = if movement::classic_legs_may_turn(
                    signed_speed,
                    self.is_local_player,
                    self.impairment,
                ) {
                    movement::classic_ground_yaw_target(
                        self.spec.actor_class,
                        legs_pan,
                        movement::classic_yaw_speed_factor(signed_speed),
                    )
                } else {
                    0.0
                };
                // A quarter more turn under MASC (`RULE` 148, ADR 0320).
                if self.masc_boosts(jump_command) {
                    self.yaw_ramp.target *= crate::masc::TURN;
                }
            }

            // Torso intent, clamped symmetrically to the chassis limit. The clamp is
            // on the target: the current value is wound to it by the ramp, and a
            // clamp applied to both would also truncate a wind-down from outside the
            // limit rather than letting it run in.
            //
            // **And it is part of the command block**, so it takes the same gate as
            // the drive: a shut-down Mech's torso holds where the shutdown found it.
            if piloted && powered {
                let limit = self.spec.torso_pan_limit_degrees.abs();
                self.torso_pan_ramp.target = input.torso_pan.clamp(-limit, limit);
                self.torso_tilt_ramp.target = input.torso_tilt;
            }

            // Feet-to-torso overrides both the leg-yaw command and the torso pan,
            // and it does so from the *previous* step's ramp values, before this
            // step's update winds them on.
            if self.feet_to_torso_active {
                let action = movement::classic_feet_to_torso_step(
                    self.heading_degrees,
                    self.previous_heading_degrees,
                    self.torso_pan_ramp.target,
                    self.torso_pan_ramp.current,
                );
                self.yaw_ramp.target = action.yaw_target;
                self.torso_pan_ramp.target = action.torso_pan_target;
                self.torso_pan_ramp.current = action.torso_pan_current;
                if action.complete {
                    // The helper already returns zero for the three values above.
                    // Only the leg-yaw *current* is left, which it does not own.
                    self.yaw_ramp.current = 0.0;
                    self.feet_to_torso_active = false;
                    self.torso_pan_reset_requested = true;
                }
            }

            let throttle = self.throttle_ramp.update(self.ticks);
            let yaw = self.yaw_ramp.update(self.ticks);
            self.torso_pan_ramp.update(self.ticks);
            self.torso_tilt_ramp.update(self.ticks);

            self.previous_heading_degrees = self.heading_degrees;
            self.heading_degrees =
                movement::integrate_classic_heading(self.heading_degrees, yaw, delta_ticks);

            // Horizontal drive along the heading. The demand is **centred**, which
            // is a factor of 1/64 and not a detail: without it a Mech runs sixty-four
            // times too fast and outpaces its own weapons.
            //
            // **Only while the ground is under it and it is not under thrust**, which
            // is two guards rather than one: `0x10038965` tests the supported flag and
            // `0x10038989` tests a held jump against a positive charge, and either
            // sends the update past the whole drive. A Mech in the air keeps the
            // velocity it left the ground with — the throttle does not steer a jump,
            // and the only thing that moves it horizontally up there is the
            // directional jump thrust.
            let forward = self.forward();
            // Reverse is a second channel rather than a negative throttle, and it is
            // applied **after** the dead zone: the original's guard at `0x1003AFE0`
            // runs the halve-and-negate only on a nonzero command, which is also the
            // open-throttle precondition the throttle-band helper early-outs on. A
            // Mech holding reverse with the throttle at rest does not move.
            //
            // **Raw class 4 reverses on its movement mode**, which the band helper
            // `0x10028ABB` writes on every control update (`0x1003AA98`), powered or
            // not, from the same ramped throttle the drive reads below with nothing
            // stepping the ramp between them. The helper's throttle is uncentred;
            // this project's is centred on the helper's own neutral.
            let reversing = if self.spec.actor_class == REVERSE_COUPLED_CLASS {
                let state = movement::classic_class4_state(
                    self.spec.actor_class,
                    movement::CLASS4_THROTTLE_NEUTRAL
                        + throttle * movement::CLASSIC_THROTTLE_FULL_SCALE,
                    self.throttle_band,
                    self.movement_mode,
                    self.reverse_direction,
                );
                self.throttle_band = state.throttle_band;
                self.movement_mode = state.movement_mode;
                // `0x1003B2E0`: a chassis not running has its band cleared and
                // keeps its mode.
                if !self.power.running() {
                    self.throttle_band = 0;
                }
                self.movement_mode == 2
            } else {
                self.reverses_by_gait()
            };
            let mut commanded = {
                let forward_command = movement::classic_commanded_speed(throttle, capacity);
                if reversing && forward_command != 0.0 {
                    movement::classic_reverse_command(forward_command)
                } else {
                    forward_command
                }
            };
            // **MASC** (`RULE` 147, ADR 0319): the target after the reverse,
            // times 1.5, on the keys of the stride that push
            // (`0x1003B01F`-`0x1003B16E`); under `RULE` 148's (ADR 0320) times
            // the mark's factor on every update. See [`crate::masc`].
            let pushing = self.masc_acts(jump_command);
            if let Some(masc) = self.masc.as_mut() {
                masc.pushing = pushing;
                if pushing {
                    commanded *= masc.speed_factor();
                }
            }
            // **The walk cycle steps after the drive** (`RULE` 130, ADR 0256):
            // the control update's selector (`0x10028AC8`) and drive
            // (`0x1003AFF2`) run before the task walk (`0x10047370`) in a
            // frame, so a reverse node reached on this update reverses the
            // drive on the next. The selector reads the ramped throttle and
            // the reverse byte.
            if let Some(cycle) = self.gait_cycle.as_mut() {
                cycle.select(movement::classic_select_gait(
                    movement::classic_gait_throttle(throttle),
                    cycle.current_gait(),
                    self.reverse_direction,
                ));
                cycle.step(i32::try_from(delta_ticks).unwrap_or(i32::MAX));
            }
            // **The sideways command** (`RULE` 143, ADR 0283): built toward
            // the pilot's demand on an armed hovercraft seat, powered and
            // piloted as the throttle is, and zero on every other Mech.
            if let Some(tuning) = self.hover_strafe {
                let demand = if piloted && powered {
                    input.strafe * self.impairment
                } else {
                    0.0
                };
                self.strafe_command = crate::hover_strafe::step_command(
                    self.strafe_command,
                    demand,
                    crate::hover_strafe::full_speed(capacity),
                    tuning,
                    delta_ticks,
                );
            } else {
                self.strafe_command = 0.0;
            }
            let (mut horizontal_x, mut horizontal_z) = if self.supported && !thrusting {
                // **The slope pull** (`RULE` version 99, ADR 0174, both
                // presets): the command shifted by gravity's pull along the
                // heading's slope over the drive's response, which the drive
                // then carries the Mech to as it carries any command. The
                // turn gate above read the throttle's command, unpulled.
                let driven = self.slope_pulled_command(commanded, forward, &mut slope);
                let drive = match self.hover_strafe {
                    // A sideways command (`RULE` 143): the target along the
                    // heading and the pilot's left together, the sideways
                    // part pulled by the slope along its own direction.
                    Some(tuning) if self.strafe_command != 0.0 => {
                        let side = self.slope_pulled_side(
                            self.strafe_command,
                            crate::hover_strafe::left_of(forward),
                            &mut slope,
                        );
                        crate::hover_strafe::drive_acceleration(
                            (self.motion_x.velocity, self.motion_z.velocity),
                            driven,
                            side,
                            forward,
                            tuning.total_share * crate::hover_strafe::full_speed(capacity),
                            delta_ticks,
                        )
                    }
                    // Otherwise the original's drive, exactly.
                    _ => movement::classic_drive_acceleration(
                        self.motion_x.velocity,
                        self.motion_z.velocity,
                        driven,
                        forward.x,
                        forward.z,
                        delta_ticks,
                    ),
                };
                // **MASC's quicker drive** (`RULE` 148, ADR 0320): the same
                // law, its rate multiplied, one figure for a target faster
                // than the Mech and one for a slower. The slope pulls no
                // harder than it did, so a face moves the Mech's speed by the
                // rate's share of what it would: with the pull quickened too,
                // the readout swung with every rise of the ground.
                if self.masc_boosts(jump_command) {
                    let along =
                        self.motion_x.velocity * forward.x + self.motion_z.velocity * forward.z;
                    let rate = crate::masc::drive_rate(along, commanded);
                    let pull = self.slope_shift * (rate - 1.0) / movement::SIGNED_SPEED_RAMP_TICKS;
                    self.slope_shift /= rate;
                    (
                        drive.0 * rate - pull * forward.x,
                        drive.1 * rate - pull * forward.z,
                    )
                } else {
                    drive
                }
            } else {
                self.slope_shift = 0.0;
                (0.0, 0.0)
            };

            // Vertical: jump thrust when commanded and fuelled, gravity otherwise.
            // **From the stored thrust, not the chassis**, because the jet and
            // gyro criticals take it down; with everything intact the two agree.
            let jump_acceleration = if thrusting {
                self.jump_acceleration
            } else {
                0.0
            };
            // **From the velocities as this update found them.** The original reads
            // all three off the movement object at `0x1003890f` and integrates every
            // axis together at the end, so the drag and the directional thrust see the
            // step's starting speed rather than a half-integrated one.
            let acceleration = movement::classic_jump_jet_acceleration(
                Vector3 {
                    x: self.motion_x.velocity,
                    y: self.motion_y.velocity,
                    z: self.motion_z.velocity,
                },
                capacity,
                jump_acceleration,
                self.gravity,
                self.climb_divisor,
                forward,
                0.0,
                input.jump_direction,
            );
            // Zero unless a jump direction is held; see the helper.
            horizontal_x += acceleration.x;
            horizontal_z += acceleration.z;
            // **A Mech at rest is not falling and being caught every tick.** The
            // physical update zeroes the vertical acceleration outright for an actor
            // that is already resting, so its candidate for the update is where it
            // stands. Without it a standing Mech accelerates downward and is snapped
            // back on every update, which is a vertical velocity that is never quite
            // zero and a collision segment that dips below its own feet.
            let vertical = if movement::classic_vertical_acceleration_is_suppressed(
                thrusting,
                self.motion_y.velocity,
                self.supported,
            ) {
                0.0
            } else {
                acceleration.y
            };
            self.jets_lifting = thrusting && vertical > 0.0;
            // **All three together, and after every acceleration is known**, which is
            // the original's order at `0x10038ea1`.
            movement::integrate_classic_axis(&mut self.motion_x, horizontal_x, delta_ticks);
            movement::integrate_classic_axis(&mut self.motion_y, vertical, delta_ticks);
            movement::integrate_classic_axis(&mut self.motion_z, horizontal_z, delta_ticks);

            // **The post-integration horizontal snap is recovered and deliberately
            // not applied.** `0x10038efa` and `0x10038f21` zero an `X` or `Z` velocity
            // strictly inside `±0.0625` after the integrator, and `0x100398bc` writes
            // the snapped locals back to the working velocity, so it is not merely a
            // measurement copy. Applying it welds an actor to a building: the
            // collision push leaves a velocity under a sixteenth, the snap makes it
            // exactly zero, the actor's step becomes exactly zero, and the solver's
            // step-of-nothing arm at `0x1003464b` then re-counts the standing contact
            // for ever. On `bet3scn1` that took sustained contacts from 5,760 to
            // 54,798 and stopped the charge being selected at all.
            //
            // Every part of that chain is recovered, and no piece is missing: the
            // original stepped this update six to twelve ticks at a time, where the
            // drive's first gain clears the sixteenth, and this project steps it
            // one. It stays off under ADR 0040. See
            // [`Self::horizontal_velocity_snap`].
            if self.horizontal_velocity_snap {
                for motion in [&mut self.motion_x, &mut self.motion_z] {
                    if motion.velocity.abs() < movement::HORIZONTAL_VELOCITY_SNAP {
                        motion.velocity = 0.0;
                    }
                }
            }

            self.update_jump_fuel(jump_command, delta_ticks);

            let current_y = self.position.y;
            self.position = Vector3 {
                x: self.position.x + self.motion_x.velocity * delta_ticks as f32,
                y: self.position.y + self.motion_y.velocity * delta_ticks as f32,
                z: self.position.z + self.motion_z.velocity * delta_ticks as f32,
            };
            // The candidate, before the ground answers it. See `integrated_position`.
            self.integrated_position = self.position;
            let query = self.support_query();
            // The step's horizontal travel, which the walk-off rule measures
            // the ground's drop against.
            let travel =
                self.motion_x.velocity.hypotenuse(self.motion_z.velocity) * delta_ticks as f32;
            let was_supported = self.supported;
            let ground = support(query);
            // A routed class 8 craft's raised floor (`RULE` 126): the ground
            // it settles on stands its lift higher. See `Self::craft_lift`.
            if self.craft_lift != 0.0 && self.flies() {
                self.settle_on_ground(ground + self.craft_lift, travel);
            } else {
                self.settle_on_ground(ground, travel);
            }
            // **Enhanced's push off the face** (`RULE` 93): on the update a
            // supported actor's ground drops away under its step, its jets
            // not lifting it, never again in the fall.
            if was_supported && !self.supported && !thrusting && self.motion_y.velocity <= 0.0 {
                self.push_off_edge(query, ground, &mut support);
            }
            self.apply_vertical_rule(input, current_y);
            self.step_fall(delta_ticks, &mut support);
            if self.supported
                && let Some(pushed) = self.walkoff_pushed.take()
            {
                self.absorb_walkoff_push(pushed);
            }
        }

        // A group command moves the cursor before anything fires, because the shot
        // it produces is aimed at wherever it lands.
        // **The group commands the original binds, in the dispatch's own
        // order** (`0x1006BC88`-`0x1006BDB7`). The assignment and the group
        // advance both move the cursor, and they run before anything reads it.
        if powered && piloted {
            if let Some(group) = input.assign_weapon_group {
                // **The slot the pilot has selected**, which in this client is
                // the number keys' `selected_weapon` and falls back to the
                // group cursor — the same expression the jettison and the
                // player pass's cues use for *the selected weapon*. The
                // original has one cursor at `mech+0xDE0` and both reach it;
                // this project has two fields and they have to be joined.
                let slot = input.selected_weapon.or(self.group_cursor);
                self.assign_weapon_group(slot, group);
            }
            if input.next_weapon_group {
                self.next_weapon_group();
            }
        }
        // **The group volley, while group fire is engaged.** The toggle means
        // nothing to a group command in the module — it gates only the held
        // trigger — and this is the departure that gives it the meaning its own
        // message claims: with the flag clear, a group command fires the whole
        // group together instead of walking it one weapon at a time. See
        // [`weapons::group_volley`] and `MERCS_GROUP_FIRE=classic`.
        //
        // It shares the fire latch with the one-at-a-time path, so one press is
        // one volley however long the key is held.
        //
        // **No AI actor reaches this**: nothing in the AI ever sets
        // `fire_group`, which is a player command, so the arm is the player's
        // whatever `MechInput::chain_fire` defaults to. An AI pilot whose
        // record has a mode does press a group trigger, the original's
        // `+0x27`, under `RULE` 119: its sweep is below, after the alpha
        // strike (`crate::ai_group_fire`).
        //
        // **The reading of the module above is wrong** (ADR 0241, read
        // 2026-12-07): `0x1006D4F2` loops (`jne 0x1006D51E` at `0x1006D5FF`)
        // and opens the cycle of every ready weapon of the cursor's group,
        // so the module's group commands do fire a group at once. What that
        // means for the player's keys and `MERCS_GROUP_FIRE` is a question
        // for the owner, not changed here.
        //
        // **Under `RULE` 129 (Classic's column) none of the walk or the volley
        // runs for the player**: a group key, `;` and the promoted trigger
        // sweep the group as both builds' do ([`Self::sweep_group_keys`]),
        // whatever the toggle and `MERCS_GROUP_FIRE` say.
        //
        // **Under `RULE` 137 the group keys leave this path** (Enhanced's
        // column, ADR 0272): each held key fires its own group below
        // ([`Self::fire_groups_together`]), with its own latch, and what
        // follows sees no group key, so the trigger and `;` act as they do
        // with none held (135's), whatever keys are held beside them.
        let held_keys = if self.groups_together {
            input.fire_groups
                | input
                    .fire_group
                    .and_then(|group| 1u8.checked_shl(u32::from(group)))
                    .unwrap_or(0)
        } else {
            0
        };
        let together_input;
        let input = if self.groups_together {
            together_input = MechInput {
                fire_group: None,
                fire_groups: 0,
                ..*input
            };
            &together_input
        } else {
            input
        };
        let sweeping = self.group_sweep;
        let volleying = !sweeping && powered && piloted && self.group_volleys && input.group_fire;
        // **The group a volley is sustaining this update**, which every slot of
        // that group takes as its trigger below. That is the module's own rule
        // and not a new one: its slot loop re-fires a weapon whose recycle has
        // elapsed whenever **any** group command byte is held
        // (`0x1006C113`-`0x1006C196`), and the only reason a pilot never saw a
        // group do it is that the module never puts more than one weapon of a
        // group into the cycle. Narrowed to the held group here, where the
        // module tests the four bytes without asking which — with one weapon in
        // flight the two are the same, and with a volley in flight narrowing is
        // the only sensible reading.
        let volley_group = if volleying { input.fire_group } else { None };
        let group_shot = if sweeping {
            self.sweep_group_keys(input, powered && piloted);
            None
        } else if volleying {
            match input.fire_group {
                Some(group) => {
                    if !self.group_latched {
                        self.group_latched = true;
                        self.volleys += weapons::group_volley(
                            &mut self.slots,
                            group,
                            self.shared_groups,
                            input.missile_lock,
                            input.aim_point,
                        ) as u32;
                    }
                }
                None => self.group_latched = false,
            }
            None
        } else {
            self.resolve_group_fire(input, powered && piloted)
        };
        // **`FIRE_WEAPON_GROUP`**, `+0x27`: the same select-advance-fire on
        // whichever group the cursor is already in. The runtime promotes a
        // held trigger into this while group fire is engaged, which is the
        // dispatch's own `+0x25` → `+0x27` copy.
        let group_shot = group_shot.or_else(|| {
            (!sweeping && powered && piloted && input.fire_current_group)
                .then(|| self.resolve_current_group_fire())
                .flatten()
        });

        // **A held group command keeps the weapon it selected in the cycle,
        // under chain fire too.**
        //
        // The module's slot loop re-fires a weapon whose recycle has elapsed
        // whenever any group command byte is held (`0x1006C113`-`0x1006C196`),
        // and it does not ask which state the group-fire flag is in — that flag
        // gates the *promotion* of the held trigger and nothing else
        // (`0x1006BD26`). `volley_group` above reproduces the re-fire for group
        // fire. Chain fire had no counterpart, so a held group button fired one
        // weapon once and then went quiet until it was released and pressed
        // again, which is what the owner reported on 2026-09-12.
        //
        // **Narrowed to the cursor rather than to the group**, and the
        // narrowing is the same one `volley_group`'s note argues for: the
        // module never puts more than one weapon of a group into the cycle, so
        // re-firing "the group" and re-firing "the weapon the press selected"
        // are the same thing there, and here — where a group may hold several —
        // the second is the only reading that keeps chain fire meaning one
        // weapon at a time.
        //
        // It is the cursor *after* `resolve_group_fire` ran, so it is the slot
        // the press actually fired. The latch inside that function still stops
        // the press from advancing the cursor again, so a held button stays on
        // one weapon instead of walking the group.
        let held_chain_shot =
            (powered && piloted && !volleying && !sweeping && input.fire_group.is_some())
                .then_some(self.group_cursor)
                .flatten();
        // **The sweep's held key sustains what it opened** (`RULE` 129): a
        // repeating weapon the press opened re-opens at its recycle while
        // any of the three inputs is held; a weapon of another class fires
        // once a press, and a Ready one is not reached (no late opening).
        let sweep_held = sweeping
            && powered
            && piloted
            && (input.fire_group.is_some()
                || input.fire_current_group
                || (self.one_cursor && input.fire));
        // `RULE` 137: the slots each held group key fires this update.
        let key_shots = if self.groups_together {
            self.fire_groups_together(held_keys, input, powered && piloted)
        } else {
            0
        };

        // **The alpha strike, before the cycle below reads any phase.** It
        // opens a cycle on every ready weapon, and the loop then runs those
        // cycles as it runs any other — the heat, the cadence and the
        // ammunition all follow from the phase it left behind.
        //
        // **One departure from the dispatch, and it is deliberate.** The
        // original's five weapon commands are an if-else chain, so handling
        // `+0x2D` skips the held trigger for that tick; here they both run. The
        // exclusivity is unobservable for a weapon the alpha strike opened,
        // because it is already firing when the trigger is examined, and
        // reproducing it would mean either dropping the trigger's arming edge
        // or re-arming a held trigger. What it costs is one tick: a trigger
        // held through the press keeps its own shot here where the original
        // drops it.
        if powered && piloted && input.fire_all {
            self.alpha_strikes +=
                weapons::alpha_strike(&mut self.slots, input.missile_lock, input.aim_point) as u32;
        }

        // **An AI pilot whose record has a mode presses `+0x27`, the current
        // group's trigger** (`RULE` 119, ADR 0241): on the press (the fire
        // flag after an update without it) `0x1006D4F2` opens the cycle of
        // every ready weapon of the cursor's group and puts the cursor back;
        // an update without the flag clears the latch (`0x1006C021`). The
        // weapon update runs none of it with the cursor at `-1`
        // (`0x1006BCF0`). See [`crate::ai_group_fire`].
        if powered
            && piloted
            && self.group_trigger
            && let Some(cursor) = input.selected_weapon.filter(|c| *c < self.slots.len())
        {
            if !input.fire {
                self.group_trigger_latched = false;
            } else if !self.group_trigger_latched {
                self.group_trigger_latched = true;
                let group = self.slots[cursor].mount.group;
                let visited = crate::ai_group_fire::visited(cursor, self.slots.len(), |from| {
                    self.advance_from(from, group)
                });
                self.group_sweeps += crate::ai_group_fire::sweep(
                    &mut self.slots,
                    &visited,
                    input.missile_lock,
                    input.aim_point,
                ) as u32;
            }
        }
        // The cursor's own trigger, `+0x25`, which a group-trigger actor does
        // not press. Under `RULE` 133 the latch's press opens it instead
        // ([`Self::sweep_group_keys`]), so a weapon not ready at the press
        // never fires on it.
        let cursor_trigger = input.fire && !self.group_trigger && !self.one_cursor;

        // Weapons, then heat, so this update's firing heat is included. **A
        // destroyed Mech's weapon update does not run** (`0x1003A4D1`, state
        // `2` only): a wreck fires nothing, however its trigger is held.
        if powered && piloted {
            let origin = self.position;
            let direction = self.aim_direction();
            for index in 0..self.slots.len() {
                // **An anti-missile slot is the runtime's** under `RULE` 112:
                // its cycle (opened by its detector or an alpha strike) is
                // run there, and fires no projectile.
                if self.ams_driven
                    && self.slots[index]
                        .mount
                        .catalog_index
                        .is_some_and(crate::weapon_catalog::is_ams)
                {
                    continue;
                }
                // A weapon a critical hit destroyed never fires again.
                let trigger = !self.slots[index].destroyed
                    && ((cursor_trigger && input.selected_weapon == Some(index))
                        || group_shot == Some(index)
                        || held_chain_shot == Some(index)
                        || u32::try_from(index)
                            .ok()
                            .and_then(|bit| 1u64.checked_shl(bit))
                            .is_some_and(|bit| key_shots & bit != 0)
                        || volley_group.is_some_and(|group| {
                            self.slots[index].in_group(group, self.shared_groups)
                        })
                        || (sweep_held
                            && self.swept(index)
                            && self.slots[index].phase == weapons::SlotPhase::Recycling
                            && self.slots[index].mount.class.repeats_on_hold));
                // The bin a slot draws from is found by class, and an energy weapon
                // has none at all — which is the case the original expresses as a
                // null pointer and skips every check for.
                let wants = self.slots[index]
                    .mount
                    .catalog_index
                    .filter(|class| crate::ammunition::needs_a_bin(*class));
                let held = wants.and_then(|class| {
                    self.ammunition
                        .iter()
                        .position(|bin| bin.class_index == class)
                });
                let (slots, ammunition) = (&mut self.slots, &mut self.ammunition);
                let unlimited = self.unlimited_ammunition;
                let mut supply = match (wants, held) {
                    (None, _) => crate::ammunition::Supply::NotRequired,
                    // A net game's unlimited ammunition: the round-taking
                    // skips the Mech, so a bin, empty or none, fires.
                    (Some(_), _) if unlimited => crate::ammunition::Supply::NotRequired,
                    (Some(_), Some(bin)) => crate::ammunition::Supply::Tracked {
                        bin: &mut ammunition[bin],
                        loads: &mut self.ammunition_loads,
                    },
                    (Some(_), None) => crate::ammunition::Supply::Missing,
                };
                let slot = &mut slots[index];
                let outcome = weapons::update_slot(
                    slot,
                    trigger,
                    self.ticks,
                    delta_ticks,
                    &mut supply,
                    input.missile_lock,
                    input.aim_point,
                );
                self.heat.add_input(outcome.heat);
                let emitted = outcome.shots;
                let per_cycle = slot.mount.class.projectiles_per_cycle.max(1);
                for (ordinal, remainder) in outcome
                    .shot_remainders(slot.accumulator, slot.mount.class.cadence_ticks)
                    .enumerate()
                {
                    // How many the cycle still had before this shot left it:
                    // the count after the update plus the shots emitted after
                    // this one, and a multiple of the cycle's count is a
                    // cycle's first.
                    let before = slot.projectiles_remaining + (emitted - ordinal as i32);
                    self.last_shots.push(FiredShot {
                        slot: index,
                        // The cycle's target, and the point taken on this
                        // shot's own tick.
                        target: slot.latched_target,
                        aim_point: slot.latched_aim_point,
                        origin,
                        direction,
                        velocity: slot.mount.class.launch_velocity(direction),
                        acceleration: slot.mount.class.launch_acceleration(self.gravity),
                        // A machine gun's unit's first round carries its
                        // share under `RULE` 138; every other shot the
                        // record's damage.
                        damage: crate::machine_gun_rounds::round_damage(
                            slot.mount.class.damage_per_projectile,
                            0,
                            slot.rounds_a_unit,
                        ),
                        // The target's payload, not the firer's heat. See
                        // `WeaponClass::target_heat_payload`.
                        heat_payload: slot.mount.class.target_heat_payload,
                        impact_effect: slot.mount.class.impact_effect,
                        muzzle_effects: slot.mount.class.muzzle_effects,
                        lifetime_ticks: slot.mount.class.lifetime_ticks,
                        cadence_remainder: remainder,
                        weapon_type: slot.mount.class.weapon_type,
                        streak: slot
                            .mount
                            .catalog_index
                            .is_some_and(crate::weapon_catalog::is_streak),
                        first_of_cycle: before % per_cycle == 0,
                    });
                }
                // **A machine gun's owed rounds** (`RULE` 138,
                // [`crate::machine_gun_rounds`]): a unit's first round is
                // the cycle's projectile above. The other two use the
                // slot's spacing, each aimed and placed on its own tick
                // as the first was, with its share of the unit's damage. A
                // destroyed gun owes nothing. One round a unit owes none.
                if slot.rounds_a_unit > 1 {
                    if slot.destroyed {
                        slot.rounds_owed = 0;
                    } else if emitted > 0 {
                        slot.rounds_owed = slot.rounds_a_unit - 1;
                        slot.next_round_tick = self.ticks + slot.round_spacing_ticks;
                    } else {
                        while slot.rounds_owed > 0 && self.ticks >= slot.next_round_tick {
                            let round = slot.rounds_a_unit - slot.rounds_owed;
                            slot.rounds_owed -= 1;
                            slot.next_round_tick += slot.round_spacing_ticks;
                            if input.aim_point.is_some() {
                                slot.latched_aim_point = input.aim_point;
                            }
                            self.last_shots.push(FiredShot {
                                slot: index,
                                target: slot.latched_target,
                                aim_point: slot.latched_aim_point,
                                origin,
                                direction,
                                velocity: slot.mount.class.launch_velocity(direction),
                                acceleration: slot.mount.class.launch_acceleration(self.gravity),
                                damage: crate::machine_gun_rounds::round_damage(
                                    slot.mount.class.damage_per_projectile,
                                    round,
                                    slot.rounds_a_unit,
                                ),
                                heat_payload: slot.mount.class.target_heat_payload,
                                impact_effect: slot.mount.class.impact_effect,
                                muzzle_effects: slot.mount.class.muzzle_effects,
                                lifetime_ticks: slot.mount.class.lifetime_ticks,
                                cadence_remainder: 0,
                                weapon_type: slot.mount.class.weapon_type,
                                streak: false,
                                first_of_cycle: false,
                            });
                        }
                    }
                }
            }
        }
        // **The heat shutdown sounds nothing** (`0x10035BF1` writes the
        // state and posts *Shutting down*): `MECSHTD1` is the power key's,
        // pushed only from the arm `[0x100AD364] == -1` selects
        // (`0x1003BA39`, `0x1003BB43`), which `SHUTDOWN_MECH` alone sets.
        // Corrected 2026-10-02; this used to set `shutdown_pending` here.
        // **The water's cooling** (item 11), above the recovery: the share
        // of this update's dissipation it adds, shutdown's doubling with it,
        // as a negative input the update takes with the rest.
        if self.water_cooling > 0.0 {
            let doubled = if self.heat.shut_down || self.powered_down {
                heat::SHUTDOWN_COOLING_MULTIPLIER
            } else {
                1.0
            };
            self.heat.add_input(
                -doubled * self.water_cooling * self.heat.dissipation_per_tick * delta_ticks as f32,
            );
        }
        heat::update(&mut self.heat, self.ticks, delta_ticks, self.powered_down);
        // **Heat tracking off** (a net game's option, `0x10035A9B`): the
        // update holds the Mech's heat at zero.
        if self.heat_held {
            self.heat.current = 0.0;
        }
    }

    /// **An emplacement's aim**, the torso half of its control update and the
    /// whole of its physical update.
    ///
    /// Running, `0x10058C07`–`0x10058CE7`: the tilt target is the input's
    /// tilt. A pan limit of 360 or more — every turret's `361` — turns freely:
    /// the target is the input's pan, and the current value is rewritten to lie
    /// within half a turn of it, so the ramp takes the short way round. Below
    /// 360 the target is only clamped to the limit, and **nothing writes it
    /// from the input**, so such an emplacement never pans. Not running,
    /// `0x10058CEC`: both targets are zeroed, where a Mech's hold.
    ///
    /// Then `0x10058A32`: both ramps step and the actor stays where it stands.
    fn step_emplacement_aim(&mut self, input: &MechInput, running: bool) {
        if running {
            let limit = self.spec.torso_pan_limit_degrees;
            if limit >= 360.0 {
                let mut behind = input.torso_pan - self.torso_pan_ramp.current;
                // The loops below never end on an infinity; the original's
                // would not either, and no input this project makes is one.
                if !behind.is_finite() {
                    behind = 0.0;
                }
                while behind > 180.0 {
                    behind -= 360.0;
                }
                while behind < -180.0 {
                    behind += 360.0;
                }
                self.torso_pan_ramp.target = input.torso_pan;
                self.torso_pan_ramp.current = input.torso_pan - behind;
            } else if self.torso_pan_ramp.target > limit {
                self.torso_pan_ramp.target = limit;
            } else if -limit > self.torso_pan_ramp.target {
                self.torso_pan_ramp.target = -limit;
            }
            self.torso_tilt_ramp.target = input.torso_tilt;
        } else {
            self.torso_pan_ramp.target = 0.0;
            self.torso_tilt_ramp.target = 0.0;
        }
        self.torso_pan_ramp.update(self.ticks);
        self.torso_tilt_ramp.update(self.ticks);
        self.motion_x.velocity = 0.0;
        self.motion_y.velocity = 0.0;
        self.motion_z.velocity = 0.0;
        self.integrated_position = self.position;
        self.supported = true;
    }

    /// Take a group command, if one is held and the latch allows it.
    ///
    /// Returns the slot to fire this tick. The order is the original's, at
    /// `0x1006BE13` and its two siblings: **select into the group, then advance
    /// within it, then fire whatever the advance landed on.**
    ///
    /// That order has a visible consequence worth stating rather than smoothing
    /// over: on the *first* press against a group of several weapons, the select
    /// moves the cursor to the group's first slot and the advance then steps past
    /// it, so the first shot comes from the second weapon. `0x1006CC81` refuses to
    /// return the slot it started from, which is what produces it. A group of one
    /// is unaffected, because the advance finds nothing and leaves the cursor where
    /// the select put it.
    fn resolve_group_fire(&mut self, input: &MechInput, powered: bool) -> Option<usize> {
        let Some(group) = input.fire_group else {
            self.group_latched = false;
            return None;
        };
        if self.group_latched || !powered {
            return None;
        }
        self.group_latched = true;

        // The select is skipped when the cursor already sits in the group, which is
        // what lets successive presses walk it forward instead of resetting it.
        if !self.cursor_is_in(group) {
            self.group_cursor = self.first_selectable_in(group);
        }
        if let Some(next) = self.advance_within(group) {
            self.group_cursor = Some(next);
        }
        self.group_cursor
    }

    /// **Every held group key fires its own group in its own mode** (`RULE`
    /// 137, Enhanced's column, ADR 0272; the owner on checklist 9, block 8).
    /// `held` is the keys held this update, a bit a group; the mode of each
    /// is [`Self::group_modes`]. Each key has its own latch
    /// ([`Self::key_latches`]): a key not held clears its bit and its slot;
    /// a held key's press (its bit clear) sets it and then
    ///
    /// - **group fire** (and [`Self::group_volleys`], `MERCS_GROUP_FIRE`'s
    ///   volley): opens every ready weapon of the group
    ///   ([`weapons::group_volley`]); held, every weapon of the group takes
    ///   the trigger, so each re-opens as its recycle ends, the walk's
    ///   `volley_group`;
    /// - **chain fire**: the walk's select-advance-fire on its group
    ///   ([`Self::resolve_group_fire`]'s: the select into the group unless
    ///   the cursor is in it, the advance, the weapon stepped to), which
    ///   moves the one cursor there as a press always has; held, the weapon
    ///   its press fired ([`Self::key_slots`]) takes the trigger, so a
    ///   repeating one re-fires at its recycle, the walk's held chain shot.
    ///
    /// Returns the slots to trigger this update, a bit a slot. Nothing is
    /// opened or latched while `live` is false (a press waits for power, as
    /// the walk's does).
    fn fire_groups_together(&mut self, held: u8, input: &MechInput, live: bool) -> u64 {
        let mut shots = 0u64;
        for (group, kept) in (0u8..).zip(0..crate::group_keys::WEAPON_GROUPS) {
            let bit = 1u8 << group;
            if held & bit == 0 {
                self.key_latches &= !bit;
                self.key_slots[kept] = None;
                continue;
            }
            if !live {
                continue;
            }
            let pressed = self.key_latches & bit == 0;
            self.key_latches |= bit;
            if self.group_modes & bit != 0 && self.group_volleys {
                if pressed {
                    self.volleys += weapons::group_volley(
                        &mut self.slots,
                        group,
                        self.shared_groups,
                        input.missile_lock,
                        input.aim_point,
                    ) as u32;
                }
                for (index, slot) in self.slots.iter().enumerate() {
                    if slot.in_group(group, self.shared_groups)
                        && let Some(slot_bit) =
                            u32::try_from(index).ok().and_then(|i| 1u64.checked_shl(i))
                    {
                        shots |= slot_bit;
                    }
                }
            } else {
                if pressed {
                    if !self.cursor_is_in(group) {
                        self.group_cursor = self.first_selectable_in(group);
                    }
                    if let Some(next) = self.advance_within(group) {
                        self.group_cursor = Some(next);
                    }
                    self.key_slots[kept] = self.group_cursor;
                }
                if let Some(slot_bit) = self.key_slots[kept]
                    .and_then(|slot| u32::try_from(slot).ok())
                    .and_then(|i| 1u64.checked_shl(i))
                {
                    shots |= slot_bit;
                }
            }
        }
        shots
    }

    /// `FIRE_WEAPON_GROUP` (`+0x27`): select, advance and fire within
    /// **whichever group the cursor is in**.
    ///
    /// The original has one fire key and a separate key that moves between
    /// groups, where this client has three keys naming a group each. Both end
    /// at `0x1006D4F2`, so the same select-advance-fire runs and the same
    /// first-press-fires-the-second-weapon consequence follows.
    ///
    /// It shares [`Self::group_latched`] with the three group keys, because
    /// the latch is the Mech's own `+0xE40` bit `0` and the dispatch sets it
    /// for either path (`0x1006BD94`).
    fn resolve_current_group_fire(&mut self) -> Option<usize> {
        if self.group_latched {
            return None;
        }
        self.group_latched = true;
        let group = self.cursor_group()?;
        if let Some(next) = self.advance_within(group) {
            self.group_cursor = Some(next);
        }
        self.group_cursor
    }

    /// **The player's group keys, `;` and the promoted trigger under `RULE`
    /// 129** (Classic's column), both builds' weapon update for `+0x27` and
    /// `+0x28`-`+0x2A` (`0x1006BD79`, `0x1006BE13` and its two siblings; the
    /// 8-bit build's `0x10060720`-`0x100607E2`).
    ///
    /// **The press** (the latch, `+0xE40` bit 0, clear): set the latch; a
    /// group key selects into its group first (`0x1006CFF2`: the cursor kept
    /// if it is in the group, else the group's first slot that is not
    /// destroyed and is selectable; none, and nothing fires); `;` and the
    /// promoted trigger, `+0x27`, take the cursor's group and win over a
    /// group key held with them, the original's order. Then `0x1006D4F2`:
    /// every member whose slot is ready opens its cycle
    /// ([`crate::ai_group_fire::visited`], [`crate::ai_group_fire::sweep`],
    /// RULE 119's own), and the cursor stays where the select left it. No
    /// heat, range, ammunition or lock test.
    ///
    /// **The release** (none of the three held, the latch set; the
    /// no-command branch `0x1006C021`): clear the latch and step the cursor
    /// one slot within its group (`0x1006CC81(mech, 0)`, [`Self::advance_from`]:
    /// wraps, passes a destroyed or unselectable slot, not one that is
    /// recycling; a group of one stays). Observable here where the client's
    /// `selected_weapon` is `None` (a pilot who has pressed no number key):
    /// the HUD's selected weapon, the lock, the jettison, the group assignment
    /// and the reticle read the group cursor then.
    ///
    /// **Under `RULE` 133** ([`Self::one_cursor`], Classic's column from
    /// 133) the chain trigger, `+0x25`, is the latch's last command, as in
    /// the original's order: its press (`0x1006BF29`, 8-bit `0x100607E7`)
    /// opens the cursor's slot if it is ready then, else opens nothing and
    /// raises [`Self::busy_press`] (`0x15D`, `0x1006C00A`); held, a repeating
    /// class re-fires at its recycle, a weapon that comes ready never opens;
    /// its release steps the cursor as a group key's does, whether or not the
    /// press fired.
    ///
    /// **Under `RULE` 134** ([`Self::group_key_trigger`], Classic's column
    /// from 134 with chain fire engaged) a group key's press is the select
    /// above and then the chain trigger's press on the cursor's slot
    /// ([`Self::press_cursor_trigger`]): one weapon a press, the busy sound
    /// on one not ready, the release's step marching the group. The owner's
    /// correction on checklist 8 (ADR 0266): in both builds a group key
    /// sweeps under either state of the toggle and the trigger is what
    /// follows it (lane read-chain); here his fire buttons are the group
    /// keys. `;` (and the promoted trigger, under group fire) still sweep.
    ///
    /// Not built (put to the owner): `;` swallowed under group fire, and an
    /// empty bin clearing the latch.
    fn sweep_group_keys(&mut self, input: &MechInput, live: bool) {
        let trigger = self.one_cursor && input.fire;
        if input.fire_group.is_none() && !input.fire_current_group && !trigger {
            if self.group_latched {
                self.group_latched = false;
                self.swept_slots = 0;
                if let Some(cursor) = self.group_cursor
                    && let Some(group) = self.cursor_group()
                    && let Some(next) = self.advance_from(cursor, group)
                {
                    self.group_cursor = Some(next);
                }
            }
            return;
        }
        if self.group_latched || !live {
            return;
        }
        self.group_latched = true;
        if input.fire_group.is_none() && !input.fire_current_group {
            self.press_cursor_trigger(input);
            return;
        }
        let group = if input.fire_current_group {
            self.cursor_group()
        } else if let Some(group) = input.fire_group {
            if !self.cursor_is_in(group) {
                let shared = self.shared_groups;
                let found = self.slots.iter().position(|slot| {
                    slot.in_group(group, shared)
                        && slot.mount.class.player_selectable
                        && !slot.destroyed
                });
                // Under the one cursor a group with no selectable weapon
                // leaves the cursor where it is and opens nothing: the
                // original's `0x1006CFF2` writes `+0xDE0` only on a find
                // (`0x1006D107`; ADR 0260, 2026-12-08). The sweep (`RULE`
                // 129) keeps its `None`.
                if found.is_none() && self.one_cursor {
                    return;
                }
                self.group_cursor = found;
            }
            self.group_cursor.map(|_| group)
        } else {
            None
        };
        let (Some(cursor), Some(group)) = (self.group_cursor, group) else {
            return;
        };
        // `RULE` 134: a group key under chain fire, the trigger on the slot
        // the select left the cursor on (`;` keeps the sweep).
        if self.group_key_trigger && !input.fire_current_group {
            self.press_cursor_trigger(input);
            return;
        }
        let visited = crate::ai_group_fire::visited(cursor, self.slots.len(), |from| {
            self.advance_from(from, group)
        });
        for &index in &visited {
            if let Some(slot) = self.slots.get(index)
                && slot.phase == weapons::SlotPhase::Ready
                && !slot.destroyed
                && !slot.parked
                && let Some(bit) = u32::try_from(index).ok().and_then(|i| 1u32.checked_shl(i))
            {
                self.swept_slots |= bit;
            }
        }
        self.group_sweeps += crate::ai_group_fire::sweep(
            &mut self.slots,
            &visited,
            input.missile_lock,
            input.aim_point,
        ) as u32;
    }

    /// **The chain trigger's press under `RULE` 133**: the cursor's slot opens
    /// if it is ready (`slot+0x08 == 1`), else nothing opens and the busy
    /// sound is asked for once. No cursor (the original's `-1`), nothing.
    fn press_cursor_trigger(&mut self, input: &MechInput) {
        let Some(cursor) = self.group_cursor.filter(|slot| *slot < self.slots.len()) else {
            return;
        };
        let opened = crate::ai_group_fire::sweep(
            &mut self.slots,
            &[cursor],
            input.missile_lock,
            input.aim_point,
        );
        if opened == 0 {
            self.busy_press = true;
        } else if let Some(bit) = u32::try_from(cursor).ok().and_then(|i| 1u32.checked_shl(i)) {
            self.swept_slots |= bit;
        }
    }

    /// Whether the held press has opened `index` ([`Self::swept_slots`]).
    fn swept(&self, index: usize) -> bool {
        u32::try_from(index)
            .ok()
            .and_then(|i| 1u32.checked_shl(i))
            .is_some_and(|bit| self.swept_slots & bit != 0)
    }

    /// The group the weapon cursor's slot belongs to; under `RULE` 142 the
    /// trigger's group ([`Self::trigger_group`]), since a slot may be in
    /// several or none.
    #[must_use]
    fn cursor_group(&self) -> Option<u8> {
        if self.shared_groups {
            return self.trigger_group;
        }
        self.group_cursor
            .and_then(|slot| self.slots.get(slot))
            .map(|slot| slot.mount.group)
    }

    /// `ADD_WEAPON_TO_GROUP_1`…`_5`, `0x1006D38A(group)`: put the **selected**
    /// weapon into `group`.
    ///
    /// Three instructions in the original and three here. There is no bound
    /// check on the group — the five key arms pass `0` through `4` and nothing
    /// else can reach it — and no message, so a pilot's only confirmation is
    /// what the group keys then fire.
    ///
    /// **The original has one weapon cursor and this project has two**, which
    /// is why the slot arrives as an argument rather than being read here.
    /// `mech+0xDE0` is moved by the group commands *and* by the pilot's
    /// selection; here the number keys write
    /// [`MechInput::selected_weapon`] and the group commands write
    /// [`Self::group_cursor`], and nothing joins them but the caller.
    ///
    /// **That split is what made this do nothing when it landed.** It read the
    /// group cursor alone, which is `None` until a group key is pressed, so a
    /// fresh mission assigned nothing at all. The owner found it by flying —
    /// the weapon list's colour never changed, because the group never did.
    ///
    /// **Under `RULE` 142** ([`Self::shared_groups`]) the weapon's set
    /// becomes the one group, as the press moves it today, and a grid cursor
    /// on the weapon moves to that group; the grid's toggle adds and removes
    /// ([`Self::toggle_weapon_group`]).
    pub fn assign_weapon_group(&mut self, slot: Option<usize>, group: u8) {
        let Some(index) = slot else {
            return;
        };
        let shared = self.shared_groups;
        if let Some(slot) = self.slots.get_mut(index) {
            slot.mount.group = group;
            if shared {
                slot.groups = crate::group_keys::set_of(group);
                // The cursor on that weapon goes to its group, so `\`
                // then flips the group it was put in, as under `RULE` 137.
                if self.grid_cursor.row == Some(index)
                    && usize::from(group) < crate::group_keys::WEAPON_GROUPS
                {
                    self.grid_cursor.column = group;
                }
            }
        }
    }

    /// **The grid's toggle** (`RULE` 142, ADR 0282): put weapon `slot` in
    /// `group` (`0..5`) or take it out. The mount's one group, which a rule
    /// without sets and the saved configuration read, stays a member while
    /// the weapon has one: when the toggle takes it out, the lowest group
    /// left. A weapon in no group keeps its mount's group, unread under this
    /// rule. Returns whether the weapon is now in the group; `None` for no
    /// such slot or group.
    pub fn toggle_weapon_group(&mut self, slot: usize, group: u8) -> Option<bool> {
        if usize::from(group) >= crate::group_keys::WEAPON_GROUPS {
            return None;
        }
        let slot = self.slots.get_mut(slot)?;
        slot.groups ^= 1 << group;
        if slot.groups != 0 && slot.groups & crate::group_keys::set_of(slot.mount.group) == 0 {
            slot.mount.group = slot.groups.trailing_zeros() as u8;
        }
        Some(slot.groups & (1 << group) != 0)
    }

    /// Whether slot `index` is in `group`: its set under `RULE` 142, else
    /// its mount's group ([`crate::weapons::WeaponSlot::in_group`]).
    #[must_use]
    pub fn slot_in_group(&self, index: usize, group: u8) -> bool {
        self.slots
            .get(index)
            .is_some_and(|slot| slot.in_group(group, self.shared_groups))
    }

    /// `NEXT_WEAPON_GROUP`, `0x1006CEA4`: move the weapon cursor to the first
    /// selectable weapon of the **next group that has one**.
    ///
    /// The walk starts at the group after the cursor's own and steps
    /// cyclically **modulo fourteen**, stopping when it comes back round. The
    /// candidate tests are the same four the chain-fire advance uses: the slot
    /// carries a weapon, it is in the candidate group, a critical has not
    /// destroyed it, and its record is player-selectable.
    ///
    /// **Fourteen is the module's own bound and it disagrees with its
    /// neighbours.** The group-select helper `0x1006CFF2` clamps a group to
    /// `0..=2`, `ADD_WEAPON_TO_GROUP` writes `0..=4`, and this walks `0..=13`.
    /// Three bounds on one field; fourteen is the slot count.
    ///
    /// **One divergence, and it is a repair.** The original's `+0x2B` has two
    /// writers, both setting it, and **no clear anywhere in the module** — so
    /// one press of `'` leaves it set for the rest of the mission, advancing
    /// the group on every update and permanently suppressing the trigger
    /// promotion at `0x1006BD26`. That is the same shape as the two
    /// `RESET_GAMETHING`/`RESET_GAMEPIECE` arms `player-command-block.md`
    /// records as the original's own defect, and worse in consequence. Here it
    /// is an edge, so one press advances one group.
    pub fn next_weapon_group(&mut self) {
        let Some(current) = self.cursor_group() else {
            return;
        };
        let count = u8::try_from(GROUP_WALK_MODULUS).unwrap_or(u8::MAX);
        for step in 1..GROUP_WALK_MODULUS {
            let candidate = ((u32::from(current) + step) % GROUP_WALK_MODULUS) as u8;
            if candidate == current {
                break;
            }
            let shared = self.shared_groups;
            let found = self.slots.iter().position(|slot| {
                slot.in_group(candidate, shared)
                    && slot.mount.class.player_selectable
                    && !slot.destroyed
            });
            if let Some(index) = found {
                self.group_cursor = Some(index);
                // `RULE` 142: the grid's column goes with it, so `\` and
                // the trigger then act on the group stepped to.
                if shared {
                    self.grid_cursor.column = candidate;
                    self.trigger_group = Some(candidate);
                }
                return;
            }
        }
        let _ = count;
    }

    /// Whether the group cursor points at a slot of this group.
    fn cursor_is_in(&self, group: u8) -> bool {
        self.group_cursor
            .and_then(|slot| self.slots.get(slot))
            .is_some_and(|slot| slot.in_group(group, self.shared_groups))
    }

    /// The first slot of a group a pilot may select.
    ///
    /// **Public because the AI's alpha strike selects a group too.** It is
    /// `0x1006CFF2`'s scan, which the group key press and the mode-1 and
    /// mode-2 weapon routine both reach; see
    /// `MissionRuntime::alpha_strike_weapons`.
    #[must_use]
    pub fn first_selectable_in(&self, group: u8) -> Option<usize> {
        self.slots.iter().position(|slot| {
            slot.in_group(group, self.shared_groups) && slot.mount.class.player_selectable
        })
    }

    /// The next selectable slot of a group after the cursor, wrapping.
    ///
    /// `None` when the group holds nothing else — the original refuses to return
    /// the slot it started from, so a group of one never advances.
    fn advance_within(&self, group: u8) -> Option<usize> {
        let start = self.group_cursor?;
        self.advance_from(start, group)
    }

    /// The next selectable slot of `group` after `from`, wrapping, refusing
    /// `from` itself.
    ///
    /// **`0x1006CC81`, the chain-fire advance**, taking its cursor as an
    /// argument rather than reading the player's. The AI keeps its cursor on
    /// its own input, so the mode-1 and mode-2 routine needs the walk without
    /// the player's field; see `MissionRuntime::alpha_strike_weapons`.
    ///
    /// Whether a slot is a candidate is the original's four tests: it carries
    /// a weapon, it is in the group, a critical has not destroyed it, and its
    /// record is player-selectable.
    #[must_use]
    pub fn advance_from(&self, from: usize, group: u8) -> Option<usize> {
        let count = self.slots.len();
        (1..count).map(|step| (from + step) % count).find(|index| {
            let slot = &self.slots[*index];
            slot.in_group(group, self.shared_groups)
                && slot.mount.class.player_selectable
                && !slot.destroyed
        })
    }

    /// Resolve one projectile impact against this Mech.
    ///
    /// The recovered order is exact and both halves matter: the heat payload
    /// reaches the heat-input accumulator **first**, then the general damage
    /// dispatcher runs. A hit that destroys a section still delivers its heat.
    ///
    /// The hit location arrives resolved because choosing it is a random roll,
    /// and random selection stays outside the deterministic kernels.
    pub fn receive_impact(
        &mut self,
        heat_payload: f32,
        damage: f32,
        hit: ResolvedHit,
    ) -> DamageResolution {
        self.heat.add_input(heat_payload);
        damage::apply_classic_damage(
            &mut self.sections[hit.location.section_index()],
            hit.facing,
            damage,
        )
    }

    /// Recover or drain the shared boost charge.
    ///
    /// The drain and the recovery are mutually exclusive arms of one selector,
    /// not two independent rules. Both sentinels fall out immediately.
    ///
    /// The selector is the jump **command**, not thrust. At zero charge the
    /// command stays active while thrust stops, and selecting on thrust would
    /// take the recovery arm and refill the charge under a held jump key.
    fn update_jump_fuel(&mut self, jump_command: bool, delta_ticks: u32) {
        self.jump_fuel_before = self.jump_fuel;
        self.jets_firing = false;
        if self.jump_fuel < 0 {
            return;
        }
        if jump_command {
            self.jets_firing = self.jump_fuel > 0;
            self.jump_fuel -= delta_ticks as i32;
            if self.jump_fuel <= 0 {
                self.jump_fuel = 0;
            }
            self.jump_recovery_remainder = 0;
        } else if self.jump_fuel < movement::JUMP_FUEL_CAPACITY {
            // ADR 0007: carry the remainder rather than truncating it.
            let pool = self.jump_recovery_remainder + delta_ticks as i32;
            self.jump_fuel += pool / 4;
            self.jump_recovery_remainder = pool % 4;
        } else {
            self.jump_fuel = movement::JUMP_FUEL_CAPACITY;
            self.jump_recovery_remainder = 0;
        }
    }

    /// One update of the topple a stuck leg loss started, **as the 8-bit
    /// build has it** (`0x10029DE1`–`0x1002A0FB`, `0x1002A2C0`–
    /// `0x1002A30B`; see [`Fall`]).
    ///
    /// **The gate** (`0x10029DF0`–`0x10029E1A`): the ground's arm runs for a
    /// supported body, or an unsupported one within [`FALL_AIRBORNE_HEIGHT`]
    /// of its support; a body higher than that takes the in-air arm,
    /// [`Self::right_in_air`]. Bit 4 is never cleared in this build, so a
    /// Mech that has fallen goes through the gate on every update for the
    /// rest of its life.
    ///
    /// **The landing test runs every update**, before the turn: either body
    /// node (`+0xD90`, `+0xD94`) — the node's position, turned with the body,
    /// less half its geometry's radius — at or below the support asked under
    /// it (`0x10029E20`–`0x10029F03`). While a node is down there is no turn;
    /// if the crash's latch is clear the crash plays and the latch is set
    /// (`0x1002A2C0`–`0x1002A304`), **so it plays once on the first landing
    /// and again after every spell in the air**. The nodes are the chassis's
    /// first two `THNG` registrations, the torso and the arm mount; on the
    /// shipped chassis the torso lands between sixty-six and eighty-two
    /// degrees. A Mech given no nodes (the soak's) never lands and never
    /// crashes; its fall stops where the rate wraps, below.
    ///
    /// **The turn**, while no node is down: the angle and rate integrate
    /// under [`FALL_ACCELERATION`] (see `integrate_fall`), the angle is
    /// taken modulo [`FALL_FULL_TURN`] with the sign of the dividend, and the
    /// pair is written only if the rate kept its sign or the old angle was
    /// strictly inside [`FALL_SIGN_BAND`]. On a write the pitch is set to the
    /// angle, **with no wrap**. A rate that turns through zero more than five
    /// degrees from upright is never written, so the same update repeats and
    /// the body holds that pitch until a node touches.
    ///
    /// **And the rate is a 32-bit register**: after 327 ticks of falling from
    /// rest it is 2,143,027,200, the next tick's gain carries it past
    /// `i32::MAX` into the negative, and the sign test then refuses the
    /// write. **So no fall in the 8-bit build passes 81.58 degrees**
    /// (`50·327²` in 16.16); a chassis whose torso would land beyond that
    /// stops there in the air, without the crash.
    ///
    /// The turn also displaces the body about the feet and rewrites the
    /// clearance `+0xE00` from the turned height vector (`0x1002A0D7`–
    /// `0x1002A0F8`); this project's position is the feet, which hold still,
    /// and it holds the clearance static.
    ///
    /// **Nothing raises a fallen body.** The body origin rides the arc about
    /// the feet, so a Mech that has fallen straddles the ground plane, half
    /// its depth below the surface, and the hit volume that follows it is
    /// faithful (read from the 16-bit build's whole update, 2026-09-07).
    /// **The fall's own update alone** ([`Self::step_fall`]), for a
    /// presentation: a net game's client topples a Mech the server says
    /// has fallen, which its copy of the match holds as a puppet and never
    /// steps (ADR 0114). The crash's latch is left for the caller, as the
    /// runtime's step takes it. No simulation calls it.
    pub fn topple<F>(&mut self, delta_ticks: u32, mut support: F)
    where
        F: FnMut(Vector3) -> f32,
    {
        self.step_fall(delta_ticks, &mut support);
    }

    fn step_fall<F>(&mut self, delta_ticks: u32, support: &mut F)
    where
        F: FnMut(Vector3) -> f32,
    {
        if self.fall.is_none() {
            return;
        }
        if !self.supported {
            let above = self.position.y - support(self.position);
            if above.abs() > FALL_AIRBORNE_HEIGHT {
                self.right_in_air(delta_ticks);
                return;
            }
        }
        // The landing test first, on the nodes where the last update left
        // them, and no turn while a node is down.
        let nodes = self.landing_nodes.map(|node| {
            node.map(|node| movement::GroundContactNode {
                position: self.body_point(node.offset),
                child_sphere_radius: node.radius,
            })
        });
        let Some(fall) = self.fall.as_mut() else {
            return;
        };
        if movement::classic_any_ground_node_down(nodes, &mut *support) {
            if !fall.down {
                fall.down = true;
                self.crash_pending = true;
            }
            return;
        }
        let (old_angle, old_rate) = (fall.angle, fall.rate);
        let (mut angle, mut rate) = (old_angle, old_rate);
        integrate_fall(&mut angle, &mut rate, FALL_ACCELERATION, delta_ticks);
        let angle = angle % FALL_FULL_TURN;
        let same_way = (rate > 0 && old_rate > 0) || (rate < 0 && old_rate < 0);
        let near_upright = old_angle > -FALL_SIGN_BAND && old_angle < FALL_SIGN_BAND;
        if !(same_way || near_upright) {
            return;
        }
        fall.angle = angle;
        fall.rate = rate;
        self.pitch_degrees = fall.angle_degrees();
    }

    /// `0x1002A310`–`0x1002A420`: the arm a fallen body takes in the air,
    /// more than [`FALL_AIRBORNE_HEIGHT`] above its support with `+0x78`
    /// clear — a fallen Mech that jumps, or one that loses its leg in the
    /// air. Nothing happens while the angle is exactly zero, so a leg lost
    /// in the air leaves the Mech upright until the ground's arm has it.
    /// Otherwise the rate is forced to [`FALL_RIGHTING_RATE`] unless already
    /// negative (`0x1002A352`–`0x1002A369`); an angle at or below zero is
    /// set to zero at once (`0x1002A36F`–`0x1002A37A`), and one above zero
    /// integrates under [`FALL_RIGHTING_ACCELERATION`] with no modulo
    /// (`0x1002A37F`–`0x1002A3AC`); the pitch is set to the angle, with no
    /// wrap; and the crash's latch is cleared (`0x1002A417`). `+0xE00` is
    /// rewritten from the turned height vector, which this project holds
    /// static; the body is not displaced.
    ///
    /// **So a fallen Mech rights itself slowly on a long jump**, about 300
    /// ticks from where it lay, and the rate the righting leaves is negative:
    /// back in the ground's arm the body turns the other way, backward,
    /// decelerating, and lands on its back with the crash again — or, if the
    /// turn runs out more than five degrees from upright, holds there.
    fn right_in_air(&mut self, delta_ticks: u32) {
        let Some(fall) = self.fall.as_mut() else {
            return;
        };
        if fall.angle == 0 {
            return;
        }
        if fall.rate >= 0 {
            fall.rate = FALL_RIGHTING_RATE;
        }
        if fall.angle <= 0 {
            fall.angle = 0;
        } else {
            integrate_fall(
                &mut fall.angle,
                &mut fall.rate,
                FALL_RIGHTING_ACCELERATION,
                delta_ticks,
            );
        }
        self.pitch_degrees = fall.angle_degrees();
        fall.down = false;
    }

    /// The direction every one of this Mech's shots leaves along: the torso's
    /// heading and its presentation pitch, turned by the body's own pitch, as
    /// a unit vector.
    ///
    /// **One direction for every muzzle, which is the original's.** Its
    /// direction helper (`0x1006DE54`) reads the aim node's world rotation
    /// as angles (`0x1005A70F` → `0x1003232A`), replaces the yaw with the
    /// movement object's own, and turns a unit forward vector by the result;
    /// the creator then places each projectile at its own muzzle with that
    /// velocity. Shots are parallel, not converged on a point, and a reticle
    /// is where this direction points. See
    /// `docs/behavior/weapons-and-projectiles.md`.
    ///
    /// **The pitch it reads is the aim node's in the world, not the torso's**,
    /// and those come apart the moment the body is not upright: the node hangs
    /// off a torso that hangs off the body, so a legged Mech lying on its face
    /// aims its guns into the ground. That is why the helper has a topple arm
    /// at all (`0x1006DEA5`, `+0xE42 & 4`). This project composes the direction
    /// rather than reading a matrix, so the body's pitch is applied here, about
    /// the same axis the muzzle takes; see
    /// [`crate::projectiles::body_pitched`]. A Mech on its feet has a pitch of
    /// exactly zero and this is the expression it always was.
    #[must_use]
    pub fn aim_direction(&self) -> Vector3 {
        crate::projectiles::body_pitched(
            self.upright_aim_direction(),
            self.heading_degrees,
            self.pitch_degrees,
        )
    }

    /// The aim as the tilt and the pan make it, before the body's pitch.
    fn upright_aim_direction(&self) -> Vector3 {
        let pitch = if self.is_emplacement() {
            self.torso_tilt_ramp.current
        } else {
            self.torso_tilt_ramp.current * movement::TORSO_TILT_PRESENTATION_SCALE
        };
        aim_direction(self.heading_degrees + self.torso_pan_ramp.current, pitch)
    }

    /// Whether the body is toppling, the module's `+0xE42 & 4`: **any fall,
    /// down or not**, because the 8-bit build sets the bit at the leg loss
    /// and never clears it (the 16-bit build clears it at the landing).
    #[must_use]
    pub fn toppling(&self) -> bool {
        self.fall.is_some()
    }

    /// **The share of the Mech's structure gone**, `0` whole to `1` none
    /// left: its sections' structure now (none below zero) against
    /// [`Self::undamaged`], so a section lost counts its whole. Armour does
    /// not enter it (the owner's choice for the cockpit displays' lasting
    /// damage, E6 stage 4).
    #[must_use]
    pub fn structure_lost_share(&self) -> f32 {
        let whole: f32 = self.undamaged.iter().map(|s| s.internal.max(0.0)).sum();
        if whole <= 0.0 {
            return 0.0;
        }
        let left: f32 = self
            .sections
            .iter()
            .zip(&self.undamaged)
            .map(|(section, full)| section.internal.clamp(0.0, full.internal.max(0.0)))
            .sum();
        (1.0 - left / whole).clamp(0.0, 1.0)
    }

    /// **The aim the second node's ray is built along** (`0x1006DDD8`), which
    /// is [`Self::aim_direction`] except while the body topples.
    ///
    /// The direction helper (`0x1006DE54`) builds its pitch from the tilt
    /// `+0x1C` alone on a Mech that stands, and adds the aim node's world
    /// pitch — the fall — to it while `+0xE42 & 4` is set (`0x1006DEA5`).
    /// Around this one ray build the physical update takes that same world
    /// pitch off the tilt (`0x1003A202`–`0x1003A243`, restored at
    /// `0x1003A277`), so the two cancel and the ray goes out as if the body
    /// were upright. The reticle ray, cast just before (`0x1003A1C8`), keeps
    /// the fall, and so do the shots. The 8-bit build has the same pair
    /// (`0x1002A123`–`0x1002A177`, the helper's test at `0x10061C78`), and
    /// there the bit stays set once a Mech has fallen, so the ray stays
    /// upright for as long as it lies.
    #[must_use]
    pub fn elevation_ray_direction(&self) -> Vector3 {
        if self.toppling() {
            self.upright_aim_direction()
        } else {
            self.aim_direction()
        }
    }

    /// A point given in the chassis's axes, lifted onto the feet, placed in
    /// the world as the body stands: pitched about the feet, then turned to
    /// the heading, then moved to the position — the order the client draws
    /// the model in.
    #[must_use]
    pub fn body_point(&self, offset: Vector3) -> Vector3 {
        let (pitch_sin, pitch_cos) = self.pitch_degrees.to_radians().sine_cosine();
        let (y, z) = (
            offset.y * pitch_cos - offset.z * pitch_sin,
            offset.y * pitch_sin + offset.z * pitch_cos,
        );
        let (sin, cos) = self.heading_degrees.to_radians().sine_cosine();
        Vector3 {
            x: self.position.x + offset.x * cos + z * sin,
            y: self.position.y + y,
            z: self.position.z - offset.x * sin + z * cos,
        }
    }

    /// **The original's object position** (`obj+0x50..+0x58`), placed in
    /// this project's frame: the body origin, which rests `MGEO` field 0 —
    /// less [`ChassisSpec::rest_height`] — over this project's position, and
    /// which a topple carries round its arc (`0x10039E5F`). On a standing
    /// Mech that is about its hips, 440 to 890 units over the soles.
    #[must_use]
    pub fn classic_origin(&self) -> Vector3 {
        self.body_point(Vector3 {
            x: 0.0,
            y: self.spec.vertical_extent - self.spec.rest_height,
            z: 0.0,
        })
    }

    /// **How far above its support this actor's position rests**:
    /// [`ChassisSpec::rest_height`], or, for a flyer's wreck let go to fall
    /// ([`Self::wreck_falls`]), its wreck model's lowest vertex below it, so
    /// the drawn wreck comes to rest on the support.
    #[must_use]
    pub fn resting_height(&self) -> f32 {
        if self.wreck_falls {
            -self.spec.wreck_floor
        } else {
            self.spec.rest_height
        }
    }

    /// **Where this actor asks the support what is under it**, at its
    /// position as it stands.
    ///
    /// **A vehicle asks at its origin**, as the original asks for every
    /// actor (`0x10039200`, the candidate): its position is its model frame,
    /// `MGEO` field 0 less its rest height below the origin, and the query
    /// only answers within a thousand units of the height it is asked at. A
    /// Mech keeps asking at its feet, which this project has always done and
    /// which is within the band of its origin.
    ///
    /// **A flyer's falling wreck asks where its drawn wreck is lowest**
    /// (V10): that is what comes down onto the ground, and its origin may be
    /// far from it.
    #[must_use]
    pub fn support_query(&self) -> Vector3 {
        if self.wreck_falls {
            Vector3 {
                y: self.position.y + self.spec.wreck_floor,
                ..self.position
            }
        } else if self.is_shared_family_vehicle() {
            Vector3 {
                y: self.position.y + self.spec.vertical_extent - self.spec.rest_height,
                ..self.position
            }
        } else {
            self.position
        }
    }

    /// **Set this actor down on `support_height`, at rest** (wave 5's G10,
    /// [`crate::spawn_drop`]): its position on the surface by
    /// [`Self::resting_height`], as [`Self::snap_to`] puts it, supported,
    /// with no vertical velocity, and so with no impact to charge or sound.
    /// For a spawn that the start sets on its ground before its first
    /// update; nothing else calls it.
    pub fn set_down(&mut self, support_height: f32) {
        let rest = support_height + self.resting_height();
        self.position.y = rest;
        self.motion_y.velocity = 0.0;
        self.motion_y.position = rest;
        self.supported = true;
        self.off_edge = false;
    }

    /// Ground contact, on the surface the caller's scene query answered with.
    ///
    /// **The engine has no heightfield** — the drawn ground is one flat quad at
    /// `Y = 0` and every other elevation is a placed world object. So this takes
    /// a height rather than computing one: what is under a position is a
    /// scene-graph walk, it is specified in [`crate::support`], and a kernel that
    /// may not decode an archive is the wrong place to do it.
    ///
    /// A caller with no scene passes [`support::GROUND_PLANE`] and gets exactly
    /// the behaviour that predates this, which is also exactly what the original
    /// does wherever its own walk finds nothing.
    fn settle_on_ground(&mut self, support_height: f32, travel: f32) {
        // **The flag is the snap's own condition**, `+0x78` at `0x10039645`, and
        // it is what the next update's gravity suppression reads. Set before the
        // early return rather than after the snap, because the original sets it on
        // `feet_above_ground <= 0` while the snap itself runs on the strict `< 0` —
        // an actor standing exactly on its surface is supported and has nothing to
        // move.
        //
        // **The tolerance is a labelled divergence** and
        // [`movement::GROUND_FOLLOW_BAND`] carries the whole argument: the
        // original's own threshold is exactly zero, a one-metre band is a real
        // quantity elsewhere in the same update, and without a band here a Mech
        // cannot walk down a hill. The snap that follows is what tracks the
        // surface, so this also means the snap now plants from *above* within the
        // band where the original only catches from below.
        //
        // **Except off an edge** (V10, [`crate::walk_off`]): under
        // [`crate::walk_off::WalkOff::Fall`] the band follows the ground down
        // no steeper than the swept query's 45-degree contact. A supported
        // actor whose ground drops faster than that under its step has
        // walked off an edge and is unsupported, as both builds have it; and
        // until it stands on something again the band catches nothing, so it
        // lands as the original lands everything, on reaching the ground.
        let feet = self.position.y - self.resting_height() - support_height;
        let was_supported = self.supported;
        self.supported = movement::classic_actor_is_supported(feet, self.motion_y.velocity);
        if self.supported
            && feet > 0.0
            && self.walk_off == crate::walk_off::WalkOff::Fall
            && !self.flies()
            && (self.off_edge || (was_supported && crate::walk_off::walked_off(feet, travel)))
        {
            self.supported = false;
            self.off_edge = true;
        }
        if !self.supported {
            return;
        }
        self.snap_to(support_height);
    }

    /// **Enhanced's push off the face a walk-off left** (`RULE` version 93,
    /// [`crate::walkoff_push`]): under
    /// [`crate::walkoff_push::WalkOffPush::Clear`], the least outward speed
    /// that lands this actor's collision radius clear of the face, added to
    /// its horizontal velocity on the update it walks off. `query` is the
    /// step's support query, `ground` the support it answered. Not for a
    /// flyer or a wreck let go to fall, nor off a face lower than
    /// [`crate::walkoff_push::least_drop`].
    fn push_off_edge<F>(&mut self, query: Vector3, ground: f32, support: &mut F)
    where
        F: FnMut(Vector3) -> f32,
    {
        if self.walkoff_push != crate::walkoff_push::WalkOffPush::Clear
            || self.flies()
            || self.wreck_falls
        {
            return;
        }
        let top = self.position.y - self.resting_height();
        if top - ground < crate::walkoff_push::least_drop(self.spec.vertical_extent) {
            return;
        }
        let radius = self.spec.collision_radius;
        // **How far it falls before it lands**: to the ground off an edge
        // the walk-off rule flagged, which the band no longer catches; to
        // the band's metre above it otherwise, where the support rule
        // catches every fall.
        let fall = if self.off_edge {
            top - ground
        } else {
            top - ground - movement::GROUND_FOLLOW_BAND
        };
        let Some(edge) = crate::walkoff_push::find_edge(query, top, ground, radius, support) else {
            return;
        };
        if let Some((x, z)) = crate::walkoff_push::push(
            edge,
            self.motion_x.velocity,
            self.motion_z.velocity,
            radius,
            fall,
            self.gravity.magnitude(),
        ) {
            self.motion_x.velocity += x;
            self.motion_z.velocity += z;
            self.walkoff_pushed = Some((x, z));
        }
    }

    /// **The landing takes the push back out** (`RULE` 93): of the
    /// velocity it lands with, along the push, as much of the push as is
    /// still there and no more, so a fall the world's collision slowed is
    /// never turned back toward the face.
    fn absorb_walkoff_push(&mut self, (x, z): (f32, f32)) {
        let size = x.hypotenuse(z);
        if size <= 0.0 {
            return;
        }
        let (along_x, along_z) = (x / size, z / size);
        let along = self.motion_x.velocity * along_x + self.motion_z.velocity * along_z;
        let taken = along.clamp(0.0, size);
        self.motion_x.velocity -= taken * along_x;
        self.motion_z.velocity -= taken * along_z;
    }

    /// **The raw class's vertical rule**, after the ground has answered the
    /// candidate and before the position is installed (`0x10039801`).
    ///
    /// Class 2 replaces the candidate `Y` with `MGEO` field 0 (`0x10039817`), an
    /// absolute height; class 8 passes it through the controller `0x100090A7`,
    /// which also slews the body's pitch. Both work on the original's origin,
    /// which sits [`ChassisSpec::rest_height`] below field 0 over this project's
    /// position, so the value goes out and comes back through that offset.
    /// Every other class keeps its candidate.
    ///
    /// **The controller's throttle is the input's raw axis** (`+8` off the
    /// input object, `0x100090C7`), the same value the control update scales
    /// into the throttle target at `0x1003AA34`, before the impairment.
    fn apply_vertical_rule(&mut self, input: &MechInput, current_y: f32) {
        // **Not for a flyer's wreck let go to fall** (V10): neither class
        // rule tests the lifecycle in either build, which is half of what
        // holds a dead flyer up; the correction lets the wreck go.
        if self.wreck_falls {
            return;
        }
        let rule = movement::classic_vertical_rule(self.spec.actor_class);
        // **A routed class 8 craft works its rule in a frame raised by its
        // lift** (`RULE` 126, ADR 0248): the recovered controller is handed
        // the heights less the lift and its answer is put back up by it, so
        // the cruise it holds over the raised floor (`settle_on_ground`'s) is
        // its own, that much higher. 0 for every other craft and rule.
        // A class 2 craft's is a hired aerotech's (`RULE` 149): his pinned
        // height, over the ground.
        let lift = if rule == movement::ClassicVerticalRule::Integrated {
            0.0
        } else {
            self.craft_lift
        };
        let root = self.spec.vertical_extent - self.spec.rest_height - lift;
        let step = movement::apply_classic_vertical_rule(
            self.spec.actor_class,
            true,
            current_y + root,
            self.position.y + root,
            self.spec.vertical_extent,
            input.throttle * movement::CLASSIC_THROTTLE_FULL_SCALE,
            self.pitch_degrees,
        );
        if rule == movement::ClassicVerticalRule::Integrated {
            return;
        }
        // **Class 8 at its climb rate** (R13, both presets): the
        // controller's step held to the craft's rate; its aim and its pitch
        // are the controller's.
        let stepped = if rule == movement::ClassicVerticalRule::Class8Controlled {
            crate::craft_climb::limit(
                self.craft_climb,
                current_y + root,
                step.position_y,
                crate::craft_climb::climb_rate(self.spec.movement, self.pace_gravity()),
            )
        } else {
            step.position_y
        };
        self.position.y = stepped - root;
        self.motion_y.position = self.position.y;
        self.pitch_degrees = step.pitch;
    }

    /// Plant this Mech on a surface it is **in contact with**, `0x1003937a`.
    ///
    /// The ground rule's other half. When the swept query returns an upward-facing
    /// contact within the height band, the physical update does not consult the
    /// ground-height query at all: it forces `feet_above_ground` to `-1.0` and
    /// jumps straight to the support test, which that value passes
    /// unconditionally. So the actor is marked supported and snapped onto the
    /// surface **every update it is touching one**.
    ///
    /// **That is what keeps a Mech attached to a slope**, and without it walking
    /// downhill is a fall. The vertical suppression freezes a supported actor's
    /// `Y`, so the ground drops away under it within one update; gravity then has
    /// to re-accelerate from an exact zero after every landing, and the horizontal
    /// drive at `0x10038965` is gated off for the whole of that. Measured on a 5%
    /// grade before this existed: supported on 12 updates in 300, with the
    /// velocity pointing *behind* the Mech.
    ///
    /// Shares [`Self::snap_to`] with [`Self::settle_on_ground`] so a hard landing
    /// onto a slope still damages the legs on the same threshold as a hard landing
    /// onto anything else. Walking does not come near it: the rule wants
    /// `-16.15` and a Mech tracking a 30% grade descends at about `2.5`.
    pub fn plant_on_ground(&mut self, support_height: f32) {
        self.supported = true;
        self.snap_to(support_height);
    }

    /// Zero the vertical velocity, put the feet on the surface, and charge for
    /// the impact. `0x1003971b`, and the landing-damage arm above it.
    fn snap_to(&mut self, support_height: f32) {
        // Standing on something again (V10).
        self.off_edge = false;
        let impact = self.motion_y.velocity;
        let rest = support_height + self.resting_height();
        self.position.y = rest;
        // **A lifting jet's climb stands** under the correction (ADR 0124):
        // the feet go onto the surface, and the climb the jets have built is
        // kept rather than zeroed, so a Mech walking up a slope leaves it once
        // its climb outpaces the ground's rise. Zero otherwise, as both
        // builds' snap writes it.
        self.motion_y.velocity =
            crate::jump_lift::velocity_after_snap(self.jump_lift, self.jets_lifting, impact);
        self.motion_y.position = rest;
        // **A wreck that lands hard comes apart instead** (`0x10039676`): the
        // arm leaves the update before the touchdown and the damage. It also
        // leaves before the endpoint is installed, so the original's wreck
        // is scattered a step above the ground where this one is set on it;
        // nothing of it is drawn either way.
        if self.destroyed && impact < crate::audio::LANDING_SOUND_SPEED {
            self.scatter_pending = true;
            self.spawn_landing_grace = false;
            return;
        }
        // The touchdown's sound, on the same impact the damage reads
        // (`0x1003969B`): below the sound's own threshold, which is softer
        // than the damage's.
        if impact < crate::audio::LANDING_SOUND_SPEED {
            self.landing_impact = Some(impact);
        }
        // **The spawn's own arrival is free, when the caller says so.** The
        // grace is spent on the first contact either way, so it covers the drop
        // out of an unsupported spawn and nothing after it.
        let arriving = std::mem::take(&mut self.spawn_landing_grace);
        // Both legs, the whole amount each, delivered by the runtime through
        // the dispatcher as the original's are (until 2026-10-02 written
        // here, past the breach, its sound and the criticals).
        if let Some(per_leg) = movement::classic_landing_damage(impact, true).filter(|_| !arriving)
        {
            self.last_landing_damage = Some(per_leg);
        }
    }
}

impl MechState {
    pub fn ammunition_in(&self, code: u16) -> i32 {
        self.ammunition_loads
            .iter()
            .find(|l| l.code == code)
            .map_or_else(
                || {
                    self.ammunition
                        .iter()
                        .find(|b| b.class_index == u32::from(code).saturating_sub(10000) / 100)
                        .map_or(0, |b| b.rounds)
                },
                |l| l.rounds,
            )
    }
    pub fn empty_ammunition(&mut self, code: u16) {
        if let Some(load) = self.ammunition_loads.iter_mut().find(|l| l.code == code) {
            if let Some(bin) = self
                .ammunition
                .iter_mut()
                .find(|b| b.class_index == load.class_index)
            {
                if bin.rounds >= 0 {
                    bin.rounds = (bin.rounds - load.rounds.max(0)).max(0);
                }
            }
            load.rounds = 0;
        } else if let Some(bin) = self
            .ammunition
            .iter_mut()
            .find(|b| b.class_index == u32::from(code).saturating_sub(10000) / 100)
        {
            bin.rounds = 0;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::damage::ArmorFacing;

    fn section() -> SectionDurability {
        SectionDurability {
            front_armor: 100.0,
            rear_armor: 30.0,
            internal: 50.0,
        }
    }

    fn spec(jump: i32) -> ChassisSpec {
        ChassisSpec {
            ammunition: Vec::new(),
            tonnage: 70,
            movement: 5,
            jump,
            base_cooling: 32,
            actor_class: 1,
            // The value 61 of the 67 class-1 chassis are authored with.
            torso_pan_limit_degrees: 90.0,
            collision_radius: 750.0,
            vertical_extent: 760.0,
            rest_height: 0.0,
            model_floor: 0.0,
            wreck_floor: 0.0,
            sections: [section(); SECTION_COUNT],
            critical_slots: Default::default(),
            section_metadata: [0; SECTION_COUNT],
            durability_scale: 1.0,
            armour_multiplier: 1.0,
            weapons: vec![weapons::WeaponMount::ungrouped(weapons::WeaponClass {
                recycle_ticks: 108,
                cadence_ticks: 60,
                projectiles_per_cycle: 1,
                heat_per_shot: 6.0,
                target_heat_payload: 0.0,
                damage_per_projectile: 8.0,
                lifetime_ticks: 1_000,
                projectile_speed: 280.0,
                minimum_range_units: 0.0,
                maximum_range_units: f32::MAX,
                falls_under_gravity: false,
                guided: false,
                ammunition_per_ton: -1,
                player_selectable: true,
                repeats_on_hold: true,
                // A fixture weapon is silent: the recovered rule is that a
                // non-positive resource means the firing path plays nothing.
                sound_resource: 0,
                sound_once_per_cycle: true,
                // A fixture spawns no effect; -1 is what NARC authors.
                impact_effect: -1,
                muzzle_effects: [-1, -1],
                weapon_type: 0,
            })],
        }
    }

    /// **Water cools a Mech by its share** (item 11): over the same ticks
    /// from the same heat, a Mech whose feet stand 2 m under water sheds 60%
    /// more than one on dry ground, shut down by hand or not; with no share
    /// the update is the recovered one, to the bit.
    #[test]
    fn water_adds_its_share_of_the_dissipation() {
        for powered_down in [false, true] {
            let mut dry = mech(0);
            dry.heat.current = 60.0;
            dry.powered_down = powered_down;
            let mut wet = dry.clone();
            wet.water_cooling = crate::water_cooling::share(200.0);
            let mut control = dry.clone();
            for _ in 0..181 {
                dry.step(&MechInput::default(), 1);
                wet.step(&MechInput::default(), 1);
                control.step(&MechInput::default(), 1);
            }
            let (shed_dry, shed_wet) = (60.0 - dry.heat.current, 60.0 - wet.heat.current);
            assert!(shed_dry > 0.0);
            assert!(
                (shed_wet / shed_dry - 1.6).abs() < 1e-3,
                "{shed_wet} against {shed_dry}, down {powered_down}"
            );
            assert_eq!(dry.heat.current.to_bits(), control.heat.current.to_bits());
        }
    }

    fn mech(jump: i32) -> MechState {
        MechState::new(spec(jump), ClassicGravity::from_authored(52_428))
    }

    fn emplacement(limit: f32) -> MechState {
        MechState::new(
            ChassisSpec {
                actor_class: EMPLACEMENT_CLASS,
                torso_pan_limit_degrees: limit,
                ..spec(0)
            },
            ClassicGravity::from_authored(52_428),
        )
    }

    /// **An emplacement stands where it was put**, whatever it is told to do
    /// with a throttle or a turn, and it still fires.
    #[test]
    fn an_emplacement_never_moves_and_still_fires() {
        let mut turret = emplacement(361.0);
        turret.position = Vector3 {
            x: 100.0,
            y: 50.0,
            z: -20.0,
        };
        turret.heading_degrees = 30.0;
        let input = MechInput {
            throttle: 1.0,
            turn: 1.0,
            jump: true,
            fire: true,
            selected_weapon: Some(0),
            ..MechInput::default()
        };
        let mut shots = 0;
        for _ in 0..400 {
            turret.step_supported_by(&input, 1, -5_000.0);
            shots += turret.last_shots.len();
        }
        assert_eq!(
            turret.position,
            Vector3 {
                x: 100.0,
                y: 50.0,
                z: -20.0
            }
        );
        assert_eq!(turret.heading_degrees, 30.0);
        assert!(shots > 0, "an emplacement's weapon update runs");
        assert_eq!(turret.torso_pan_ramp.duration_ticks, 144.8);
    }

    /// A free turret takes the short way round: from 170 to -170 is twenty
    /// degrees through 180, not three hundred and forty back through zero.
    #[test]
    fn a_free_turret_pans_the_short_way_round() {
        let mut turret = emplacement(361.0);
        turret.torso_pan_ramp.current = 170.0;
        turret.torso_pan_ramp.target = 170.0;
        let input = MechInput {
            torso_pan: -170.0,
            torso_tilt: 12.0,
            ..MechInput::default()
        };
        turret.step(&input, 1);
        assert_eq!(turret.torso_pan_ramp.target, -170.0);
        assert!(
            turret.torso_pan_ramp.current < -189.0,
            "rewritten to -190 and stepped towards -170: {}",
            turret.torso_pan_ramp.current
        );
        assert_eq!(turret.torso_tilt_ramp.target, 12.0);
        // The tilt node takes the tilt whole.
        assert_eq!(
            turret.torso_articulation().pitch,
            turret.torso_tilt_ramp.current
        );
    }

    /// Below 360 the target is clamped and never written from the input, and
    /// an emplacement that is not running zeroes both targets.
    #[test]
    fn a_limited_emplacement_never_pans_and_a_stopped_one_levels() {
        let mut limited = emplacement(90.0);
        let input = MechInput {
            torso_pan: 45.0,
            torso_tilt: 10.0,
            ..MechInput::default()
        };
        limited.step(&input, 1);
        assert_eq!(limited.torso_pan_ramp.target, 0.0);
        assert_eq!(limited.torso_tilt_ramp.target, 10.0);

        let mut stopped = emplacement(361.0);
        stopped.power = movement::PowerState::at_spawn();
        stopped.torso_pan_ramp.target = 40.0;
        stopped.torso_tilt_ramp.target = 5.0;
        stopped.step(&input, 1);
        assert_eq!(stopped.torso_pan_ramp.target, 0.0);
        assert_eq!(stopped.torso_tilt_ramp.target, 0.0);
    }

    #[test]
    fn a_jump_capable_chassis_starts_with_a_full_charge() {
        assert_eq!(mech(5).jump_fuel, movement::JUMP_FUEL_CAPACITY);
        assert!(mech(5).jump_capable());
    }

    /// The two non-operational sentinels are distinct and must not be collapsed.
    #[test]
    fn the_two_non_operational_sentinels_are_kept_apart() {
        assert_eq!(mech(0).jump_fuel, -2);
        assert_eq!(mech(-1).jump_fuel, -1);
        assert!(!mech(0).jump_capable());
    }

    #[test]
    fn a_sentinel_charge_never_moves() {
        let mut m = mech(0);
        for _ in 0..1_000 {
            m.step(&MechInput::default(), 1);
        }
        assert_eq!(m.jump_fuel, -2);
    }

    /// ADR 0007: recovery carries its remainder, so a frame delta below four
    /// still recovers. The original truncates and recovers nothing at all.
    #[test]
    fn boost_recovery_carries_its_remainder() {
        let mut m = mech(5);
        m.jump_fuel = 0;
        for _ in 0..400 {
            m.step(&MechInput::default(), 1);
        }
        assert_eq!(
            m.jump_fuel, 100,
            "a delta of one must still recover; truncation would give zero"
        );
    }

    #[test]
    fn recovery_stops_at_capacity() {
        let mut m = mech(5);
        m.jump_fuel = movement::JUMP_FUEL_CAPACITY - 1;
        for _ in 0..100 {
            m.step(&MechInput::default(), 4);
        }
        assert_eq!(m.jump_fuel, movement::JUMP_FUEL_CAPACITY);
    }

    #[test]
    fn thrust_drains_the_whole_delta() {
        let mut m = mech(5);
        let input = MechInput {
            jump: true,
            ..MechInput::default()
        };
        m.step(&input, 10);
        assert_eq!(m.jump_fuel, movement::JUMP_FUEL_CAPACITY - 10);
    }

    /// One large laser on a cooling-32 chassis, against the **measured** ramp
    /// rate of 2.19 heat per second rather than the steady-state prediction of
    /// 2.06.
    ///
    /// The two differ because the first shot of a burst arrives after the
    /// cadence alone — the counting phase — and not after a whole cycle. That
    /// front-loads one shot, and it is visible in the capture: the pre-
    /// registered 2.06 assumed a period from the first tick, and the run
    /// measured 2.19. The kernel reproduces the measurement.
    ///
    /// The Mech also shuts down without ever reaching 100 heat, which is what
    /// made the fixed-gate reading distinguishable from a heat-level one.
    #[test]
    fn a_held_laser_reproduces_the_measured_path_to_shutdown() {
        let mut m = mech(5);
        let input = MechInput {
            fire: true,
            selected_weapon: Some(0),
            ..MechInput::default()
        };
        let mut crossed_eighty = None;
        let mut shut_down_at = None;
        for tick in 0..12_000 {
            m.step(&input, 1);
            if crossed_eighty.is_none() && m.heat.current > 80.0 {
                crossed_eighty = Some(tick);
            }
            if shut_down_at.is_none() && m.heat.shut_down {
                shut_down_at = Some(tick);
                break;
            }
        }
        let crossed = crossed_eighty.expect("heat should cross the threshold");
        let shutdown = shut_down_at.expect("the Mech should shut down");

        // Wall seconds, at the recovered 5,494-microsecond tick.
        let seconds = crossed as f32 * 5_494e-6;
        let ramp = 80.0 / seconds;
        assert!(
            (ramp - 2.19).abs() < 0.05,
            "ramp {ramp} heat/s over {seconds} s; the capture measured 2.19"
        );
        // And the gate is the fixed interval, not a heat level.
        assert_eq!(shutdown - crossed, crate::heat::SHUTDOWN_GATE_TICKS + 1);
        assert!(
            m.heat.current < 100.0,
            "one laser reached {} heat; the measurement peaked near 92",
            m.heat.current
        );
    }

    #[test]
    fn a_shut_down_mech_ignores_drive_and_weapon_intent() {
        let mut m = mech(5);
        m.heat.shut_down = true;
        m.heat.current = 90.0;
        let input = MechInput {
            throttle: 1.0,
            fire: true,
            selected_weapon: Some(0),
            ..MechInput::default()
        };
        for _ in 0..200 {
            m.step(&input, 1);
        }
        assert_eq!(m.throttle_ramp.target, 0.0);
        assert_eq!(m.slots[0].phase, weapons::SlotPhase::Ready);
    }

    /// **A destroyed Mech is not piloted**: the command block and the weapon
    /// update are state-`2` gated in the control update, so the ramp targets
    /// hold where the death found them — a throttle mid-run stays commanded,
    /// a torso pan stays asked for — and nothing fires however the trigger
    /// is held. It is not the shutdown, which zeroes the throttle.
    #[test]
    fn a_destroyed_mech_holds_its_ramps_and_fires_nothing() {
        let mut m = mech(5);
        let driving = MechInput {
            throttle: 0.5,
            torso_pan: 20.0,
            ..MechInput::default()
        };
        for _ in 0..50 {
            m.step(&driving, 1);
        }
        assert_eq!(m.throttle_ramp.target, 0.5);
        assert_eq!(m.torso_pan_ramp.target, 20.0);
        m.destroyed = true;
        let wild = MechInput {
            throttle: 1.0,
            reverse: true,
            turn: 1.0,
            torso_pan: -40.0,
            torso_tilt: 10.0,
            jump: true,
            fire: true,
            selected_weapon: Some(0),
            feet_to_torso: true,
            ..MechInput::default()
        };
        for _ in 0..400 {
            m.step(&wild, 1);
            assert!(m.last_shots.is_empty());
        }
        assert_eq!(m.throttle_ramp.target, 0.5, "held, not zeroed or driven");
        assert_eq!(m.torso_pan_ramp.target, 20.0);
        assert_eq!(m.torso_tilt_ramp.target, 0.0);
        assert!(!m.reverse_direction);
        assert!(!m.feet_to_torso_active);
        assert_eq!(m.slots[0].phase, weapons::SlotPhase::Ready);
        assert!(m.jump_fuel >= 0, "no jump command drained it");
    }

    /// **A legged Mech cannot turn where it lies.** The owner reported a
    /// toppled hostile still turning on the ground to keep facing them as they
    /// circled it. The ground steering arm refuses the turn at a standstill
    /// unless the actor is the local player *and* its leg damage multiplier is
    /// above zero (`0x1003AC7E`–`0x1003ACA9`), and a legged Mech fails both —
    /// it has no throttle to move on either, so its speed runs down to exactly
    /// zero and stays there.
    #[test]
    fn a_legged_mech_cannot_turn_where_it_lies() {
        let mut m = mech(5);
        for _ in 0..10 {
            m.step(&MechInput::default(), 1);
        }
        let turning = MechInput {
            turn: movement::LEG_PAN_INPUT_RANGE,
            ..MechInput::default()
        };
        // On its feet and standing still, the pilot's Mech turns.
        let before = m.heading_degrees;
        for _ in 0..200 {
            m.step(&turning, 1);
        }
        let healthy = m.heading_degrees - before;
        assert!(
            m.yaw_ramp.target > 0.0 && healthy > 20.0,
            "an undamaged pilot turns on the spot: {healthy} degrees"
        );

        // The leg comes off. The command is unchanged and the target goes to
        // zero at once; the ramp's own wind-down is what takes a moment.
        m.impairment = 0.0;
        m.step(&turning, 1);
        assert_eq!(m.yaw_ramp.target, 0.0, "and a legged one commands nothing");
        // What is left is the yaw ramp winding its own rate down, which is the
        // same wind-down any released turn command gets and is not this rule's.
        for _ in 0..2_000 {
            m.step(&turning, 1);
        }
        let settled = m.heading_degrees;
        for _ in 0..200 {
            m.step(&turning, 1);
        }
        let residual = (m.heading_degrees - settled).abs();
        assert!(
            residual < 0.05,
            "its heading should have come to rest, not moved {residual} degrees \
             where a healthy Mech moves {healthy}"
        );
    }

    /// **And an AI actor turns by walking, never on the spot.** The same guard
    /// tests the local player before it tests the damage, so a healthy AI Mech
    /// at a standstill has its leg-yaw target zeroed too — it must be moving
    /// for the envelope to open at all.
    #[test]
    fn an_ai_actor_turns_only_while_it_is_moving() {
        let mut standing = mech(5);
        standing.is_local_player = false;
        let mut walking = mech(5);
        walking.is_local_player = false;
        for _ in 0..10 {
            standing.step(&MechInput::default(), 1);
            walking.step(&MechInput::default(), 1);
        }
        let turn_only = MechInput {
            turn: movement::LEG_PAN_INPUT_RANGE,
            ..MechInput::default()
        };
        let turn_and_walk = MechInput {
            throttle: 1.0,
            ..turn_only
        };
        for _ in 0..40 {
            standing.step(&turn_only, 1);
            walking.step(&turn_and_walk, 1);
        }
        assert_eq!(
            standing.yaw_ramp.target, 0.0,
            "a standing AI has nothing to turn on"
        );
        assert!(
            walking.yaw_ramp.target > 0.0,
            "a walking one turns: {}",
            walking.yaw_ramp.target
        );
    }

    /// **The balance lever moves armour and structure together** (ADR 0014),
    /// so every ratio inside a chassis — and the breach criticals and the leg
    /// rule that read them — is what the archive authored. A factor that is
    /// not a positive number leaves the chassis alone rather than making a
    /// Mech out of paper.
    #[test]
    fn the_durability_scale_moves_armour_and_structure_together() {
        let authored = spec(5).sections;
        let mut doubled_spec = spec(5);
        scale_durability(&mut doubled_spec, 2.0);
        let doubled = doubled_spec.sections;
        assert_eq!(
            doubled_spec.durability_scale, 2.0,
            "the factor is recorded, so the damage appearance can divide it out"
        );
        for (before, after) in authored.iter().zip(doubled.iter()) {
            assert!((after.front_armor - before.front_armor * 2.0).abs() < 1e-3);
            assert!((after.rear_armor - before.rear_armor * 2.0).abs() < 1e-3);
            assert!((after.internal - before.internal * 2.0).abs() < 1e-3);
            // The ratio the damage model reads is untouched.
            assert!(
                (after.front_armor / after.internal - before.front_armor / before.internal).abs()
                    < 1e-4,
                "the armour-to-structure ratio moved"
            );
        }

        let mut one = spec(5);
        scale_durability(&mut one, 1.0);
        assert_eq!(
            one.sections, authored,
            "a factor of one is the archive's own"
        );

        for bad in [0.0, -2.0, f32::NAN, f32::INFINITY] {
            let mut refused = spec(5);
            scale_durability(&mut refused, bad);
            assert_eq!(
                refused.sections, authored,
                "a factor of {bad} is not a balance choice"
            );
            assert_eq!(refused.durability_scale, 1.0);
        }
    }

    /// **A Mech commands nothing until it is running**, which is the whole
    /// pilot command block's own gate (`0x1003A57E`, `+0xDD4 == 2`). The owner
    /// flew two faults of this: the torso panned while the Mech was shut down,
    /// and a Mech that had begun its start-up drove off before the reactor was
    /// up.
    #[test]
    fn nothing_is_commanded_until_the_lifecycle_is_running() {
        let input = MechInput {
            throttle: 1.0,
            turn: movement::LEG_PAN_INPUT_RANGE,
            torso_pan: 30.0,
            torso_tilt: 10.0,
            ..MechInput::default()
        };

        for state in [movement::power::OFF, movement::power::STARTING] {
            let mut m = mech(5);
            m.power = movement::PowerState {
                state,
                timer_tick: i32::MAX,
            };
            for _ in 0..40 {
                m.step(&input, 1);
            }
            assert_eq!(m.throttle_ramp.target, 0.0, "state {state} drove");
            assert_eq!(m.yaw_ramp.target, 0.0, "state {state} turned");
            assert_eq!(m.torso_pan_ramp.target, 0.0, "state {state} panned");
            assert_eq!(m.torso_tilt_ramp.target, 0.0, "state {state} tilted");
        }

        // The heat's own shutdown closes the same block, on a Mech whose
        // lifecycle a caller has not moved.
        let mut m = mech(5);
        m.heat.shut_down = true;
        for _ in 0..40 {
            m.step(&input, 1);
        }
        assert_eq!(
            m.torso_pan_ramp.target, 0.0,
            "a shut-down torso still panned"
        );

        // And running, it does all four.
        let mut m = mech(5);
        for _ in 0..40 {
            m.step(&input, 1);
        }
        assert!(m.throttle_ramp.target > 0.0);
        assert!(m.torso_pan_ramp.target > 0.0);
    }

    #[test]
    fn a_mech_at_rest_stays_on_the_ground_rather_than_sinking() {
        let mut m = mech(5);
        for _ in 0..500 {
            m.step(&MechInput::default(), 1);
        }
        assert_eq!(m.position.y, 0.0);
        assert_eq!(m.motion_y.velocity, 0.0);
    }

    /// A Mech on its feet, settled, with a fall seeded as the leg arm seeds it.
    fn fallen(draw: i32) -> MechState {
        let mut m = mech(5);
        for _ in 0..10 {
            m.step(&MechInput::default(), 1);
        }
        assert!(m.supported);
        m.impairment = 0.0;
        m.fall = Some(Fall::seeded(draw));
        m
    }

    /// The torso node a seventy-three-and-a-half-degree landing needs: seven
    /// hundred up with a radius of four hundred lands when 700 cos θ = 200.
    fn atlas_node() -> [Option<LandingNode>; 2] {
        [
            Some(LandingNode {
                offset: Vector3 {
                    x: 0.0,
                    y: 700.0,
                    z: 0.0,
                },
                radius: 400.0,
            }),
            None,
        ]
    }

    /// Holds a Mech `height` above the ground with nothing under it, as a
    /// jump would, for one update.
    fn step_held_up(m: &mut MechState, height: f32) {
        m.position.y = height;
        m.motion_y.velocity = 0.0;
        m.supported = false;
        m.step(&MechInput::default(), 1);
    }

    /// **The 8-bit build's integrator, exactly.** From rest under `100 << 16`
    /// a tick a tick, one tick at a time, the angle after `n` ticks is
    /// `50 n²` in 16.16 — every step `((k - ½)·100·65536·1) >> 16` with no
    /// remainder — so a hundred ticks is 7.63 degrees and nothing is fitted.
    #[test]
    fn the_fall_integrates_as_the_8_bit_build_does() {
        let mut m = fallen(0);
        for _ in 0..100 {
            m.step(&MechInput::default(), 1);
        }
        let fall = m.fall.unwrap();
        assert_eq!(fall.angle, 50 * 100 * 100);
        assert_eq!(fall.rate, 100 * FALL_ACCELERATION);
        assert_eq!(m.pitch_degrees, fall.angle_degrees());
        assert!((m.pitch_degrees - 7.629_394_5).abs() < 1e-5);
    }

    /// **The structure lost is measured against the undamaged**, not the
    /// spec a damaged Mech launched with: whole reads nothing, a section
    /// lost counts its whole, armour does not count, and a launch's
    /// undamaged figures reach damage carried in.
    #[test]
    fn the_structure_lost_is_measured_against_the_undamaged() {
        let mut m = mech(5);
        assert_eq!(m.structure_lost_share(), 0.0, "whole");
        for section in &mut m.sections {
            section.front_armor = 0.0;
        }
        assert_eq!(m.structure_lost_share(), 0.0, "armour does not count");
        let whole: f32 = m.undamaged.iter().map(|s| s.internal).sum();
        let lost = m.sections[4].internal;
        m.sections[4].internal = -10.0;
        assert!(
            (m.structure_lost_share() - lost / whole).abs() < 1e-6,
            "a lost section, its whole"
        );

        // A Mech launched damaged: its spec holds the damage, the launch
        // its undamaged figures.
        let mut launched = mech(5);
        for section in launched
            .spec
            .sections
            .iter_mut()
            .chain(&mut launched.sections)
        {
            section.internal *= 0.5;
            section.front_armor *= 0.5;
        }
        launched.undamaged = launched.spec.sections;
        assert_eq!(launched.structure_lost_share(), 0.0, "as the spec reads it");
        let clean = launched.damage_appearance_level(2);
        for full in &mut launched.undamaged {
            full.internal *= 2.0;
            full.front_armor *= 2.0;
        }
        // **And it is drawn from the first frame** (the owner's, 2026-10-02):
        // the appearance measures against the undamaged too.
        assert!(
            launched.damage_appearance_level(2) > clean,
            "worn at launch: {} against {clean}",
            launched.damage_appearance_level(2)
        );
        assert!(
            (launched.structure_lost_share() - 0.5).abs() < 1e-6,
            "as the launch sets it"
        );
    }

    /// A stuck leg loss: no drive, and the body topples **forward, whatever
    /// the seed's sign**, over about 1.7 seconds, until a body node meets the
    /// ground; the crash is requested once; and a restored leg walks at a
    /// fifth.
    #[test]
    fn a_legged_mech_commands_nothing_and_topples_forward() {
        let input = MechInput {
            throttle: 1.0,
            ..MechInput::default()
        };
        // The largest deviate either way still falls forward: the seed is
        // `(draw << 16) / 1024`, a sixty-five-thousandth of the first
        // tick's gain.
        for draw in [3_000, 0, -3_000] {
            let mut m = fallen(draw);
            m.landing_nodes = atlas_node();
            let mut down_at = None;
            for tick in 1..=600 {
                m.step(&input, 1);
                assert_eq!(m.throttle_ramp.target, 0.0, "nothing to walk on");
                if m.fall.unwrap().down {
                    down_at = Some(tick);
                    break;
                }
            }
            let tick = down_at.expect("down within six hundred ticks");
            // 50 n² / 65536 = 73.4 at n = 310.
            assert!((300..=320).contains(&tick), "draw {draw}: down at {tick}");
            assert!(
                (73.0..76.0).contains(&m.pitch_degrees),
                "draw {draw}: forward, where the node met the ground: {}",
                m.pitch_degrees
            );
            assert!(m.crash_pending, "the crash on the landing");
            let ground = m.body_point(Vector3 {
                x: 0.0,
                y: 700.0,
                z: 0.0,
            });
            assert!(
                ground.y - 200.0 <= 0.0 && ground.y - 200.0 > -20.0,
                "{ground:?}"
            );

            // Down stays down, and the crash is not asked for again.
            m.crash_pending = false;
            let rested = m.fall.unwrap();
            for _ in 0..50 {
                m.step(&input, 1);
            }
            assert_eq!(m.fall.unwrap(), rested, "a body that is down stays down");
            assert!(!m.crash_pending, "one crash a landing");
            assert!(m.toppling(), "and the bit stays set for good");
        }

        // A Mech given no nodes never lands: the rate's register wraps after
        // 327 ticks and the sign test holds the body at 50·327² in 16.16,
        // 81.58 degrees, for good, with no crash.
        let mut bare = fallen(0);
        for _ in 0..1_000 {
            bare.step(&MechInput::default(), 1);
        }
        let fall = bare.fall.unwrap();
        assert_eq!(fall.angle, 50 * 327 * 327, "{fall:?}");
        assert!(!fall.down && !bare.crash_pending);
        assert!((bare.pitch_degrees - 81.58).abs() < 0.01);

        // A restored leg drives at a fifth.
        let mut limping = mech(5);
        limping.impairment = 0.2;
        limping.step(&input, 1);
        assert!((limping.throttle_ramp.target - 0.2).abs() < 1e-6);
    }

    /// **A rate that turns through zero away from upright is never
    /// written**, so the body holds that pitch for as long as no node
    /// touches.
    #[test]
    fn a_fall_that_turns_back_away_from_upright_holds() {
        let mut m = fallen(0);
        m.landing_nodes = atlas_node();
        m.fall = Some(Fall {
            angle: 20 * FALL_ANGLE_ONE,
            rate: -1,
            down: false,
        });
        m.pitch_degrees = 20.0;
        let held = m.fall.unwrap();
        for _ in 0..100 {
            m.step(&MechInput::default(), 1);
        }
        assert_eq!(m.fall.unwrap(), held);
        assert_eq!(m.pitch_degrees, 20.0);
    }

    /// **A leg lost in the air leaves the Mech upright on the way down**:
    /// the in-air arm does nothing to an angle of exactly zero, and the
    /// Mech still moves, so it falls to the ground and topples from there.
    #[test]
    fn a_leg_lost_in_the_air_falls_upright_and_topples_on_the_ground() {
        let mut m = fallen(500);
        m.landing_nodes = atlas_node();
        m.position.y = 5_000.0;
        m.supported = false;
        m.motion_y.velocity = 0.0;
        let seed = m.fall.unwrap();
        let mut grounded_at = None;
        for tick in 1..=2_000 {
            m.step(&MechInput::default(), 1);
            if m.supported {
                grounded_at = Some(tick);
                break;
            }
            if m.position.y > 200.0 {
                assert_eq!(m.fall.unwrap(), seed, "untouched in the air");
                assert_eq!(m.pitch_degrees, 0.0);
            }
        }
        grounded_at.expect("it falls: nothing holds it in the air");
        for _ in 0..400 {
            m.step(&MechInput::default(), 1);
        }
        assert!(m.fall.unwrap().down);
        assert!(
            (73.0..76.0).contains(&m.pitch_degrees),
            "{}",
            m.pitch_degrees
        );
    }

    /// **A fallen Mech that jumps rights itself slowly in the air, and back
    /// on the ground it turns the other way.** The in-air arm forces the
    /// rate to `-25 << 16` and accelerates it at `-100 << 16`, so from
    /// seventy-three degrees it is upright after about 310 ticks, the
    /// crash's latch cleared; the rate it leaves is negative, and the
    /// ground's arm decelerates it from there, backward, by about as far
    /// again — onto its back, or held short of it where the turn runs out.
    #[test]
    fn a_fallen_mech_that_jumps_rights_slowly_and_turns_backward() {
        let mut m = fallen(0);
        m.landing_nodes = atlas_node();
        for _ in 0..400 {
            m.step(&MechInput::default(), 1);
        }
        let lying = m.fall.unwrap();
        assert!(lying.down);
        m.crash_pending = false;

        // The first update in the air: forced, then accelerated.
        step_held_up(&mut m, 5_000.0);
        let first = m.fall.unwrap();
        assert_eq!(first.rate, FALL_RIGHTING_RATE + FALL_RIGHTING_ACCELERATION);
        assert!(!first.down, "the crash's latch is cleared in the air");
        assert!(first.angle < lying.angle);

        // Not instant: still well over half way down after a hundred ticks.
        for _ in 1..100 {
            step_held_up(&mut m, 5_000.0);
        }
        assert!(m.pitch_degrees > 55.0, "{}", m.pitch_degrees);
        let mut upright_at = None;
        for tick in 100..=500 {
            step_held_up(&mut m, 5_000.0);
            if m.fall.unwrap().angle == 0 {
                upright_at = Some(tick);
                break;
            }
        }
        let tick = upright_at.expect("upright within five hundred ticks");
        assert!((290..=330).contains(&tick), "upright at {tick}");
        assert_eq!(m.pitch_degrees, 0.0);
        let leaving = m.fall.unwrap().rate;
        assert!(leaving < 0);
        step_held_up(&mut m, 5_000.0);
        assert_eq!(m.fall.unwrap().rate, leaving, "nothing more at zero");

        // On the ground: backward, decelerating, by about as far again.
        m.position.y = 0.0;
        m.motion_y.velocity = 0.0;
        for _ in 0..700 {
            m.step(&MechInput::default(), 1);
        }
        let fall = m.fall.unwrap();
        assert!(
            m.pitch_degrees < -60.0 && m.pitch_degrees > -80.0,
            "on or nearly on its back: {fall:?}, pitch {}",
            m.pitch_degrees
        );
        assert_eq!(
            fall.down, m.crash_pending,
            "a crash exactly when a node came down"
        );
    }

    /// Within a hundred units of the support the ground's arm runs, and a
    /// body that is down stays down.
    #[test]
    fn a_fallen_mech_just_off_the_ground_stays_down() {
        let mut m = fallen(0);
        m.landing_nodes = atlas_node();
        for _ in 0..400 {
            m.step(&MechInput::default(), 1);
        }
        let lying = m.fall.unwrap();
        let mut low = m.clone();
        step_held_up(&mut low, 50.0);
        assert_eq!(low.fall.unwrap().rate, lying.rate, "no righting this low");
        assert!(low.fall.unwrap().down);
    }

    /// A gentle landing must cost nothing; the threshold comparison is strict.
    #[test]
    fn a_landing_below_the_threshold_costs_no_armour() {
        let mut m = mech(5);
        m.position.y = 1.0;
        m.motion_y.velocity = -10.0;
        m.step(&MechInput::default(), 1);
        assert_eq!(m.last_landing_damage, None);
        assert_eq!(m.sections[6].front_armor, 100.0);
        assert_eq!(m.sections[7].front_armor, 100.0);
    }

    /// A hard landing damages **both legs equally**, which is the part of the
    /// rule most easily lost.
    #[test]
    fn a_hard_landing_damages_both_legs_by_the_same_amount() {
        let mut m = mech(5);
        m.position.y = 1.0;
        m.motion_y.velocity = -35.0;
        m.step(&MechInput::default(), 1);
        let per_leg = m.last_landing_damage.expect("should have damaged the legs");
        assert!(per_leg > 0.0);
        // The runtime delivers it; the Mech writes nothing itself.
        assert!(m.sections.iter().all(|s| s.front_armor == 100.0));
    }

    /// **The spawn's own arrival is free, and only the first one.**
    ///
    /// A stand-in for the support gap and not a recovered rule — see
    /// [`crate::mission_runtime::StandIns::spawn_fall_is_harmless`]. What this
    /// pins is its scope: the grace covers one contact, so a Mech that survives
    /// its arrival pays for every later fall exactly as before.
    #[test]
    fn the_spawn_grace_covers_one_landing_and_no_more() {
        let mut m = mech(5);
        m.spawn_landing_grace = true;
        m.position.y = 1.0;
        m.motion_y.velocity = -35.0;
        m.step(&MechInput::default(), 1);
        assert_eq!(
            m.last_landing_damage, None,
            "the arrival should have cost nothing"
        );
        assert_eq!(m.sections[6].front_armor, 100.0);
        assert_eq!(m.sections[7].front_armor, 100.0);
        assert!(!m.spawn_landing_grace, "and the grace is spent");

        // The next hard landing is charged in full.
        m.position.y = 1.0;
        m.supported = false;
        m.motion_y.velocity = -35.0;
        m.step(&MechInput::default(), 1);
        assert!(
            m.last_landing_damage.is_some_and(|d| d > 0.0),
            "the second landing is the Mech's own"
        );
    }

    /// A Mech that spawns already standing spends the grace on its first
    /// contact, which costs nothing because there was no fall to charge for.
    /// **A fallen body's elevation ray is built upright** (`0x1003A202`; the
    /// 8-bit build's `0x1002A123`): the fall is taken off the tilt for that
    /// one ray, while the reticle and the shots keep it — and in the 8-bit
    /// build the bit that selects the arm stays set once down, so it still
    /// applies to a body lying on the ground.
    #[test]
    fn the_elevation_ray_leaves_the_fall_out_while_fallen() {
        let mut m = mech(5);
        m.torso_tilt_ramp.current = 6.0;
        let standing = m.aim_direction();
        assert_eq!(m.elevation_ray_direction(), standing, "a Mech on its feet");

        for (degrees, down) in [(30, false), (73, true)] {
            m.fall = Some(Fall {
                angle: degrees * FALL_ANGLE_ONE,
                rate: FALL_ACCELERATION,
                down,
            });
            m.pitch_degrees = degrees as f32;
            let upright = m.elevation_ray_direction();
            assert!(
                (upright.x - standing.x).abs() < 1e-6
                    && (upright.y - standing.y).abs() < 1e-6
                    && (upright.z - standing.z).abs() < 1e-6,
                "fallen to {degrees}: the ray is the upright aim, {upright:?} against {standing:?}"
            );
            assert!(
                (m.aim_direction().y - standing.y).abs() > 0.1,
                "while the reticle's aim carries the fall"
            );
        }
    }

    #[test]
    fn a_mech_that_spawns_on_its_feet_spends_the_grace_immediately() {
        let mut m = mech(5);
        m.spawn_landing_grace = true;
        m.position.y = 0.0;
        m.step(&MechInput::default(), 1);
        assert!(!m.spawn_landing_grace);
        assert_eq!(m.last_landing_damage, None);
    }

    #[test]
    fn throttle_drives_the_mech_along_its_heading() {
        let mut m = mech(5);
        let input = MechInput {
            throttle: 1.0,
            ..MechInput::default()
        };
        for _ in 0..600 {
            m.step(&input, 1);
        }
        // Heading zero points along +Z, so motion is along Z and not X.
        assert!(m.position.z > 1.0, "z {}", m.position.z);
        assert!(m.position.x.abs() < m.position.z.abs() * 0.01);
    }

    #[test]
    fn turning_changes_the_forward_basis() {
        let mut m = mech(5);
        let input = MechInput {
            turn: 1.0,
            ..MechInput::default()
        };
        for _ in 0..400 {
            m.step(&input, 1);
        }
        assert!(m.heading_degrees.abs() > 1.0, "{}", m.heading_degrees);
        let forward = m.forward();
        assert!((forward.x * forward.x + forward.z * forward.z - 1.0).abs() < 1e-4);
    }

    /// The chassis limit clamps the **target**, so a command beyond it is
    /// truncated rather than ignored and the torso still reaches the limit.
    #[test]
    fn a_torso_command_past_the_chassis_limit_stops_at_the_limit() {
        let mut m = mech(5);
        assert_eq!(m.spec.torso_pan_limit_degrees, 90.0);
        let input = MechInput {
            torso_pan: 200.0,
            ..MechInput::default()
        };
        for _ in 0..1_200 {
            m.step(&input, 1);
        }
        assert_eq!(m.torso_pan_ramp.target, 90.0);

        // The ramp never lands exactly, and the reason is arithmetic rather
        // than a missing snap. Its step is the remaining gap over the 45-tick
        // duration, so once the gap falls to roughly `duration x half an ulp of
        // the target` the addition no longer changes the value and it stalls
        // there — well above the ramp's own snap epsilon. At 90 degrees that is
        // under a thousandth of a degree. Asserting equality here would be
        // asserting against `f32` itself, so the bound is derived from it.
        let stall = DRIVE_RESPONSE_TICKS as f32 * (f32::EPSILON * 90.0) / 2.0;
        let gap = (m.torso_pan_ramp.current - 90.0).abs();
        assert!(
            gap <= stall,
            "torso stopped {gap} short, beyond the {stall} the arithmetic implies"
        );
    }

    /// The clamp is symmetric, and it is taken from the chassis rather than
    /// assumed. A turret chassis authored at 361 degrees must not be held to a
    /// Mech's 90.
    #[test]
    fn the_clamp_is_symmetric_and_per_chassis() {
        let mut narrow = MechState::new(
            ChassisSpec {
                torso_pan_limit_degrees: 15.0,
                ..spec(5)
            },
            ClassicGravity::from_authored(52_428),
        );
        let mut free = MechState::new(
            ChassisSpec {
                torso_pan_limit_degrees: 361.0,
                ..spec(5)
            },
            ClassicGravity::from_authored(52_428),
        );
        let input = MechInput {
            torso_pan: -200.0,
            ..MechInput::default()
        };
        narrow.step(&input, 1);
        free.step(&input, 1);
        assert_eq!(narrow.torso_pan_ramp.target, -15.0);
        assert_eq!(free.torso_pan_ramp.target, -200.0);
    }

    /// Pitch is halved for presentation and roll is always zero. A shut-down
    /// Mech's torso levels while its pan stays where it was.
    #[test]
    fn the_torso_articulation_halves_pitch_and_levels_when_shut_down() {
        let mut m = mech(5);
        let input = MechInput {
            torso_pan: 30.0,
            torso_tilt: 20.0,
            ..MechInput::default()
        };
        for _ in 0..400 {
            m.step(&input, 1);
        }
        let live = m.torso_articulation();
        assert!((live.yaw - 30.0).abs() < 0.01, "yaw {}", live.yaw);
        assert!((live.pitch - 10.0).abs() < 0.01, "pitch {}", live.pitch);
        assert_eq!(live.roll, 0.0);

        m.heat.shut_down = true;
        let dark = m.torso_articulation();
        assert_eq!(dark.pitch, 0.0, "an unpowered torso levels");
        assert_eq!(dark.yaw, live.yaw, "but keeps its pan");
    }

    /// The torso heading is the leg heading plus the pan, which is what a
    /// weapon fires along. Storing it separately would let the two drift.
    #[test]
    fn the_torso_heading_is_the_leg_heading_plus_the_pan() {
        let mut m = mech(5);
        let input = MechInput {
            turn: 1.0,
            torso_pan: 30.0,
            ..MechInput::default()
        };
        for _ in 0..400 {
            m.step(&input, 1);
        }
        assert!(m.heading_degrees.abs() > 1.0, "the legs should have turned");
        assert_eq!(
            m.torso_heading_degrees(),
            m.heading_degrees + m.torso_pan_ramp.current
        );
    }

    /// Feet-to-torso is a latched edge: one press runs the action to
    /// completion, and completion clears the transient and asks the caller to
    /// drop the torso-pan intent it accumulated.
    #[test]
    fn feet_to_torso_latches_from_one_press_and_clears_itself() {
        let mut m = mech(5);
        let hold = MechInput {
            torso_pan: 60.0,
            ..MechInput::default()
        };
        for _ in 0..400 {
            m.step(&hold, 1);
        }
        assert!(m.torso_pan_ramp.current > 50.0, "the torso should be out");

        // One press, then the command is released as a player's would be.
        let press = MechInput {
            feet_to_torso: true,
            ..MechInput::default()
        };
        m.step(&press, 1);
        assert!(m.feet_to_torso_active, "the press should latch");
        assert_eq!(
            m.yaw_ramp.target,
            movement::FEET_TO_TORSO_YAW_RATE,
            "the legs should be commanded toward the torso"
        );

        let mut completed_on = None;
        for tick in 0..1_000 {
            m.step(&MechInput::default(), 1);
            if m.torso_pan_reset_requested {
                completed_on = Some(tick);
                break;
            }
        }
        let tick = completed_on.expect("the action should complete");
        assert!(!m.feet_to_torso_active, "the transient should be cleared");
        assert_eq!(m.torso_pan_ramp.current, 0.0);
        assert_eq!(m.torso_pan_ramp.target, 0.0);
        assert_eq!(m.yaw_ramp.current, 0.0);
        assert_eq!(m.yaw_ramp.target, 0.0);
        assert!(
            m.heading_degrees.abs() > 1.0,
            "the legs should have turned, not just the torso wound back"
        );

        // The request lasts exactly the step it happened on.
        m.step(&MechInput::default(), 1);
        assert!(!m.torso_pan_reset_requested, "step {tick} left it set");
    }

    /// The point of the action: the heading change is taken off the torso pan,
    /// so the torso stays roughly world-facing while the legs turn under it.
    ///
    /// Asserted by comparing against the same run without the action, because
    /// the pan ramp is winding at the same time and an absolute figure would be
    /// testing the ramp rather than the subtraction.
    #[test]
    fn feet_to_torso_takes_the_heading_change_off_the_torso_pan() {
        let run = |action: bool| {
            let mut m = mech(5);
            let hold = MechInput {
                torso_pan: 90.0,
                ..MechInput::default()
            };
            for _ in 0..400 {
                m.step(&hold, 1);
            }
            let held = MechInput {
                feet_to_torso: action,
                ..hold
            };
            m.step(&held, 1);
            for _ in 0..200 {
                m.step(&hold, 1);
            }
            m
        };
        let with = run(true);
        let without = run(false);
        assert!(
            with.heading_degrees.abs() > 1.0,
            "the legs should have turned"
        );
        assert_eq!(
            without.heading_degrees, 0.0,
            "and only because of the action"
        );
        assert!(
            with.torso_pan_ramp.current < without.torso_pan_ramp.current,
            "pan {} should have been wound back below the untouched {}",
            with.torso_pan_ramp.current,
            without.torso_pan_ramp.current
        );
    }

    /// A torso panned the other way turns the legs the other way. Sharing one
    /// sign would send the legs away from the torso for half the cases and the
    /// action would never converge.
    #[test]
    fn the_leg_command_follows_the_side_the_torso_is_on() {
        let leg_command = |pan: f32| {
            let mut m = mech(5);
            let hold = MechInput {
                torso_pan: pan,
                ..MechInput::default()
            };
            for _ in 0..400 {
                m.step(&hold, 1);
            }
            m.step(
                &MechInput {
                    feet_to_torso: true,
                    ..MechInput::default()
                },
                1,
            );
            m.yaw_ramp.target
        };
        assert_eq!(leg_command(60.0), movement::FEET_TO_TORSO_YAW_RATE);
        assert_eq!(leg_command(-60.0), -movement::FEET_TO_TORSO_YAW_RATE);
    }

    /// **The speed factor is inert at Mech speeds, by construction**, and this
    /// test records that rather than the opposite.
    ///
    /// It used to assert that a running Mech turns strictly more slowly than a
    /// standing one, and it passed only because the throttle was missing its
    /// centring and every Mech ran 6.4 times too fast.
    ///
    /// The reason is the original's sine **table**, which is indexed by a
    /// truncated whole degree. The steering angle is `speed / 10_000`, so it takes
    /// 10,000 units a tick to move that index by one degree — against a
    /// movement-5 chassis's full-throttle 82.4, a factor of 121. Every reachable
    /// speed indexes degree 90 and gets exactly `1.0`. This is the original's
    /// behaviour and not a scale error: every constant in the expression is
    /// confirmed, and the operand is the signed-speed ramp's own current.
    ///
    /// The narrowing is asserted where it is real, on the factor itself, and the
    /// inertness is asserted here so a future change to either scale fails
    /// loudly.
    #[test]
    fn the_speed_factor_does_not_narrow_the_envelope_at_mech_speeds() {
        let heading_after = |throttle: f32| {
            let mut m = mech(5);
            let input = MechInput {
                throttle,
                turn: 1.0,
                ..MechInput::default()
            };
            // Long enough for the throttle ramp to reach its target, so the
            // speed factor is the settled one rather than a transient.
            for _ in 0..600 {
                m.step(&input, 1);
            }
            m.yaw_ramp.target
        };
        let standing = heading_after(0.0);
        let running = heading_after(1.0);
        assert_eq!(
            running, standing,
            "the narrowing is below f32 resolution at the recovered scale"
        );

        // The factor itself does narrow — the rule is right, and the speed handed
        // to it is what never reaches the range where it bites. The clamp needs
        // 800,000 units a tick; one degree of narrowing needs 10,000.
        assert!(movement::classic_yaw_speed_factor(800_000.0) < 0.2);
        assert!(movement::classic_yaw_speed_factor(100_000.0) < 1.0);
        assert_eq!(movement::classic_yaw_speed_factor(0.0), 1.0);
        // Exactly one, not approximately: the table index is a truncated degree,
        // so everything below 10,000 units a tick lands on degree 90.
        assert_eq!(movement::classic_yaw_speed_factor(82.414_06), 1.0);
        assert_eq!(movement::classic_yaw_speed_factor(9_999.0), 1.0);
        assert!(movement::classic_yaw_speed_factor(10_000.0) < 1.0);
        assert!(
            (standing - movement::STANDARD_YAW_ENVELOPE).abs() < 0.01,
            "at rest the factor is one, so the target is the whole envelope: {standing}"
        );
    }

    /// The jump command widens the envelope to 180 degrees and drops the speed
    /// factor, so a Mech steers harder in the air than on the ground.
    #[test]
    fn a_jumping_mech_steers_on_the_wider_envelope() {
        let mut m = mech(5);
        let input = MechInput {
            turn: 1.0,
            jump: true,
            ..MechInput::default()
        };
        m.step(&input, 1);
        assert_eq!(m.yaw_ramp.target, movement::WIDE_YAW_ENVELOPE);
    }

    /// The charge must not refill under a held jump key. The command stays
    /// active at zero fuel while thrust stops, and selecting the fuel arm on
    /// thrust would quietly recover instead.
    #[test]
    fn a_held_jump_at_zero_charge_does_not_start_recovering() {
        let mut m = mech(5);
        let input = MechInput {
            jump: true,
            ..MechInput::default()
        };
        for _ in 0..3_000 {
            m.step(&input, 1);
        }
        assert_eq!(m.jump_fuel, 0, "the charge should be spent and stay spent");
    }

    /// A shot is reported once per projectile, with the origin and aim the
    /// torso had when it left.
    #[test]
    fn firing_reports_one_shot_per_projectile() {
        let mut m = mech(5);
        let input = MechInput {
            fire: true,
            selected_weapon: Some(0),
            ..MechInput::default()
        };
        let mut total = 0;
        for _ in 0..400 {
            m.step(&input, 1);
            total += m.last_shots.len();
        }
        assert!(total > 2, "only {total} shots in 400 ticks");
        assert!(
            m.last_shots.iter().all(|s| s.slot == 0),
            "shots must name the slot they came from"
        );
    }

    /// Each shot of a multi-shot update carries **its own** cadence remainder,
    /// not the slot's final one. A projectile's lifetime is adjusted by it, so
    /// sharing one value would give every projectile of a burst the same range.
    #[test]
    fn every_shot_of_a_burst_carries_its_own_cadence_remainder() {
        let mut m = MechState::new(
            ChassisSpec {
                weapons: vec![weapons::WeaponMount::ungrouped(weapons::WeaponClass {
                    projectiles_per_cycle: 5,
                    cadence_ticks: 11,
                    recycle_ticks: 2_534,
                    heat_per_shot: 0.0,
                    target_heat_payload: 0.0,
                    damage_per_projectile: 4.0,
                    lifetime_ticks: 724,
                    // cLRM20's own recovered figures.
                    projectile_speed: 100.0,
                    minimum_range_units: 0.0,
                    maximum_range_units: f32::MAX,
                    falls_under_gravity: false,
                    guided: false,
                    ammunition_per_ton: -1,
                    player_selectable: true,
                    repeats_on_hold: true,
                    // A fixture weapon is silent: the recovered rule is that a
                    // non-positive resource means the firing path plays nothing.
                    sound_resource: 0,
                    sound_once_per_cycle: true,
                    // A fixture spawns no effect; -1 is what NARC authors.
                    impact_effect: -1,
                    muzzle_effects: [-1, -1],
                    weapon_type: 0,
                })],
                ..spec(5)
            },
            ClassicGravity::from_authored(52_428),
        );
        let input = MechInput {
            fire: true,
            selected_weapon: Some(0),
            ..MechInput::default()
        };
        // One update long enough to emit the whole cycle at once.
        m.step(&input, 1);
        m.step(&input, 100);
        assert_eq!(m.last_shots.len(), 5, "the whole cycle in one update");
        let remainders: Vec<i32> = m.last_shots.iter().map(|s| s.cadence_remainder).collect();
        // The accumulator carries one tick in from the first step and gains 100
        // here, so it stands at 101 and five shots take 55 off it. They are
        // reported oldest first, each a cadence further past the threshold than
        // the next: 101 - 11, then 101 - 22, down to the final 46.
        assert_eq!(remainders, vec![90, 79, 68, 57, 46]);
        assert_eq!(
            *remainders.last().unwrap(),
            m.slots[0].accumulator,
            "the last shot's remainder is the slot's final accumulator"
        );
    }

    /// The aim is the torso's, not the legs'. A Mech with its torso panned
    /// fires where the torso points.
    #[test]
    fn shots_leave_along_the_torso_rather_than_the_legs() {
        let mut m = mech(5);
        let input = MechInput {
            fire: true,
            selected_weapon: Some(0),
            torso_pan: 90.0,
            ..MechInput::default()
        };
        let mut aim = None;
        for _ in 0..1_500 {
            m.step(&input, 1);
            if let Some(shot) = m.last_shots.first() {
                aim = Some(*shot);
            }
        }
        let shot = aim.expect("something should have fired");
        // Heading zero points along +Z, so a 90-degree pan points along +X.
        assert!(shot.direction.x > 0.99, "aim {:?}", shot.direction);
        assert!(shot.direction.z.abs() < 0.01);
        let length =
            (shot.direction.x.powi(2) + shot.direction.y.powi(2) + shot.direction.z.powi(2)).sqrt();
        assert!((length - 1.0).abs() < 1e-5, "aim should be a unit vector");
    }

    #[test]
    fn a_shut_down_mech_emits_nothing() {
        let mut m = mech(5);
        m.heat.shut_down = true;
        let input = MechInput {
            fire: true,
            selected_weapon: Some(0),
            ..MechInput::default()
        };
        for _ in 0..400 {
            m.step(&input, 1);
            assert!(m.last_shots.is_empty());
        }
    }

    /// The recovered order on impact: heat reaches the accumulator **first**,
    /// then the damage dispatcher runs. A hit that destroys a section still
    /// delivers its heat.
    #[test]
    fn an_impact_delivers_its_heat_before_its_damage() {
        let mut m = mech(5);
        m.sections[0].front_armor = 1.0;
        let before = m.heat.input;
        let resolution = m.receive_impact(
            7.5,
            50.0,
            ResolvedHit {
                location: damage::BodyLocation::Head,
                facing: ArmorFacing::Front,
            },
        );
        assert_eq!(m.heat.input, before + 7.5);
        assert!(resolution.applied);
        assert!(resolution.armor_breached, "1 armour against 50 damage");
        assert_eq!(m.sections[0].front_armor, 0.0);
    }

    /// The location code is one-based and the array is zero-based. An
    /// off-by-one here damages the wrong body part and still looks like working
    /// damage, so each of the eight is checked.
    #[test]
    fn every_location_reaches_the_section_its_code_names() {
        for code in 1u16..=8 {
            let mut m = mech(5);
            let location =
                damage::BodyLocation::from_runtime_index(code).expect("code should resolve");
            m.receive_impact(
                0.0,
                5.0,
                ResolvedHit {
                    location,
                    facing: ArmorFacing::Front,
                },
            );
            let damaged: Vec<usize> = (0..SECTION_COUNT)
                .filter(|i| m.sections[*i].front_armor < 100.0)
                .collect();
            assert_eq!(damaged, vec![code as usize - 1], "code {code}");
        }
    }

    /// The whole path, from a held trigger to armour gone: fire, the shots
    /// reach the world pool, the pool sweeps them into a target, and the
    /// impacts resolve as damage. This is the M3 gate's firing half.
    #[test]
    fn a_held_trigger_puts_projectiles_through_the_pool_and_into_armour() {
        use crate::projectiles::{ProjectilePool, Spawn, Target};

        let mut shooter = mech(5);
        // A weapon that **does** cook its target, so the impact heat path is
        // exercised. The default weapon carries no payload, because a target
        // payload is a different quantity from the firer's per-shot heat and only
        // flamer-like weapons have one — see `WeaponClass::target_heat_payload`.
        shooter.spec.weapons[0].class.target_heat_payload = 4.0;
        for slot in &mut shooter.slots {
            slot.mount.class.target_heat_payload = 4.0;
        }
        let mut victim = mech(5);
        let mut pool = ProjectilePool::new();
        // 200 units downrange along +Z, which is where heading zero points.
        let target = Target::cube(
            2,
            Vector3 {
                x: 0.0,
                y: 0.0,
                z: 200.0,
            },
            12.0,
        );
        let input = MechInput {
            fire: true,
            selected_weapon: Some(0),
            ..MechInput::default()
        };

        let mut landed = 0;
        for _ in 0..2_000 {
            shooter.step(&input, 1);
            for shot in &shooter.last_shots {
                pool.spawn(Spawn {
                    target: None,
                    position: shot.origin,
                    // The shot carries its own velocity now: speed is recovered,
                    // so this test no longer picks one. At the laser family's
                    // 280 units a tick the projectile clears a 200-unit target
                    // inside a single update, which is exactly why the pool
                    // sweeps the segment instead of testing the endpoint.
                    velocity: shot.velocity,
                    acceleration: shot.acceleration,
                    damage: shot.damage,
                    heat_payload: shot.heat_payload,
                    source: 1,
                    impact_effect: shot.impact_effect,
                    lifetime_ticks: shot.lifetime_ticks,
                    cadence_remainder: shot.cadence_remainder,
                    weapon_type: shot.weapon_type,
                    streak: false,
                    carries_light: shot.first_of_cycle,
                });
            }
            for impact in pool.update(1, &[target]).impacts {
                landed += 1;
                victim.receive_impact(
                    impact.heat_payload,
                    impact.damage,
                    ResolvedHit {
                        location: damage::BodyLocation::CenterTorso,
                        facing: ArmorFacing::Front,
                    },
                );
            }
        }

        assert!(landed > 2, "only {landed} projectiles reached the target");
        assert_eq!(pool.refused_spawns, 0);
        assert!(
            victim.sections[2].front_armor < 100.0,
            "the centre torso should have taken damage"
        );
        assert!(victim.heat.input > 0.0, "impacts carry a heat payload");
        assert!(
            shooter.heat.current > 0.0,
            "and firing heats the shooter too"
        );
    }

    /// The whole state must be reproducible from the same input, since the
    /// replay contract depends on it.
    #[test]
    fn stepping_the_same_input_twice_produces_identical_state() {
        let run = || {
            let mut m = mech(5);
            for tick in 0..900 {
                let input = MechInput {
                    throttle: if tick % 3 == 0 { 1.0 } else { -0.5 },
                    turn: if tick % 5 == 0 { 0.75 } else { 0.0 },
                    jump: (100..300).contains(&tick),
                    fire: tick % 7 == 0,
                    selected_weapon: Some(0),
                    ..MechInput::default()
                };
                m.step(&input, 1);
            }
            m
        };
        assert_eq!(run(), run());
    }
    /// A chassis whose weapons are spread across two groups, for the group tests.
    ///
    /// Slots 0, 1 and 2 are in group 0; slot 3 is in group 1; slot 4 is in group 0
    /// but is an `AMS`-like mount a pilot may not select.
    fn grouped_spec() -> ChassisSpec {
        let class = |repeats| weapons::WeaponClass {
            recycle_ticks: 108,
            cadence_ticks: 1,
            projectiles_per_cycle: 1,
            heat_per_shot: 0.0,
            target_heat_payload: 0.0,
            damage_per_projectile: 8.0,
            lifetime_ticks: 1_000,
            projectile_speed: 280.0,
            minimum_range_units: 0.0,
            maximum_range_units: f32::MAX,
            falls_under_gravity: false,
            guided: false,
            ammunition_per_ton: -1,
            player_selectable: repeats,
            repeats_on_hold: true,
            // A fixture weapon is silent: the recovered rule is that a
            // non-positive resource means the firing path plays nothing.
            sound_resource: 0,
            sound_once_per_cycle: true,
            // A fixture spawns no effect; -1 is what NARC authors.
            impact_effect: -1,
            muzzle_effects: [-1, -1],
            weapon_type: 0,
        };
        let mount = |group, selectable| weapons::WeaponMount {
            catalog_index: None,
            group,
            location: None,
            original_location: None,
            class: class(selectable),
            equipment_code: 0,
        };
        ChassisSpec {
            weapons: vec![
                mount(0, true),
                mount(0, true),
                mount(0, true),
                mount(1, true),
                mount(0, false),
            ],
            ..spec(5)
        }
    }

    fn group_input(group: Option<u8>) -> MechInput {
        MechInput {
            fire_group: group,
            ..MechInput::default()
        }
    }

    /// Which slots fired on one step, read off the emitted shots.
    fn fired_slots(mech: &MechState) -> Vec<usize> {
        mech.last_shots.iter().map(|shot| shot.slot).collect()
    }

    /// **One press, one shot, until the weapon has recycled.**
    ///
    /// The command latches, so a held key does not walk the group — that is
    /// what makes *tapping* a group key ripple through its weapons. What a held
    /// key does do is keep the weapon it selected in the cycle, so the same
    /// slot fires again the moment its recycle elapses; see
    /// `a_held_group_command_keeps_re_firing_the_weapon_it_selected`.
    ///
    /// **This test used to hold for twenty ticks and call that "does nothing
    /// after the first tick".** The fixture's recycle is 108, so it was
    /// measuring the recycle and reporting the latch, and it went on passing
    /// when the re-fire was added. The window it checks is now named as the
    /// recycle it is.
    #[test]
    fn a_held_group_command_does_not_walk_the_group() {
        let mut mech = MechState::new(grouped_spec(), ClassicGravity::default());
        let held = group_input(Some(0));
        let recycle = mech.slots[0].mount.class.recycle_ticks;

        mech.step(&held, 1);
        let first = fired_slots(&mech);
        assert_eq!(first.len(), 1, "the press should fire once");

        for tick in 0..recycle - 2 {
            mech.step(&held, 1);
            assert!(
                mech.last_shots.is_empty(),
                "tick {tick} fired again inside the recycle of {recycle}"
            );
        }
    }

    /// **A held group command re-fires the weapon it selected**, which is what
    /// the owner asked for on 2026-09-12: *holding down the fire button while
    /// in chain fire mode doesn't repeatedly fire the last fired weapon until
    /// it's released*.
    ///
    /// It is a repair rather than a new rule. The module's slot loop re-fires a
    /// weapon whose recycle has elapsed whenever any group command byte is held
    /// (`0x1006C113`-`0x1006C196`) and does not ask what state the group-fire
    /// flag is in. Group fire reproduced that through `volley_group`; chain
    /// fire had no counterpart, so a held button fired once and went quiet.
    ///
    /// **The same weapon, not the next one.** The latch still stops the press
    /// from advancing the cursor, so holding is one weapon repeating and
    /// tapping is the group walking — which is the distinction chain fire is
    /// for.
    #[test]
    fn a_held_group_command_keeps_re_firing_the_weapon_it_selected() {
        let mut mech = MechState::new(grouped_spec(), ClassicGravity::default());
        let held = group_input(Some(0));
        let recycle = mech.slots[0].mount.class.recycle_ticks;

        mech.step(&held, 1);
        let first = fired_slots(&mech);
        assert_eq!(first.len(), 1);

        let mut again = Vec::new();
        for _ in 0..recycle * 3 {
            mech.step(&held, 1);
            again.extend(fired_slots(&mech));
        }
        assert!(
            !again.is_empty(),
            "holding the button never re-fired in three recycles"
        );
        assert!(
            again.iter().all(|slot| *slot == first[0]),
            "holding walked the group instead of repeating one weapon: \
             first {first:?} then {again:?}"
        );
    }

    /// **Two held groups taking turns both cycle** (the owner, 2026-12-01:
    /// two fire groups held at once should both fire). The update takes one
    /// group command, so the client names the held groups in turn, a frame
    /// each (`mercs-client`'s `next_group`); under group fire that command is
    /// each of the group's weapons' trigger, so each group fires as often,
    /// within one shot, as it does held alone.
    #[test]
    fn two_held_groups_taking_turns_both_cycle() {
        let recycle = grouped_spec().weapons[0].class.recycle_ticks;
        // The shots of each group over four recycles, the command chosen by
        // the tick: three ticks a frame, as a 60 Hz client steps this.
        let run = |command: &dyn Fn(i32) -> Option<u8>| {
            let mut mech = MechState::new(grouped_spec(), ClassicGravity::default());
            let mut shots = [0usize; 2];
            for tick in 0..recycle * 4 {
                let input = MechInput {
                    fire_group: command(tick),
                    group_fire: true,
                    ..MechInput::default()
                };
                mech.step(&input, 1);
                for slot in fired_slots(&mech) {
                    shots[usize::from(mech.slots[slot].mount.group)] += 1;
                }
            }
            shots
        };
        let first_alone = run(&|_| Some(0))[0];
        let second_alone = run(&|_| Some(1))[1];
        assert!(
            first_alone > 1 && second_alone > 1,
            "held alone, each repeats"
        );
        assert_eq!(run(&|_| Some(0))[1], 0, "held alone, the other is silent");
        let turns = run(&|tick| Some(u8::from((tick / 3) % 2 == 1)));
        assert!(
            turns[0] + 3 >= first_alone && turns[1] + 1 >= second_alone,
            "in turns {turns:?}; alone {first_alone} and {second_alone}"
        );
    }

    /// **And only a weapon whose record says it repeats.** `+0x20` is the
    /// recovered per-weapon flag — every laser, autocannon, machine gun and
    /// flamer repeats; every missile launcher, gauss rifle and PPC does not —
    /// and the held group command goes through the same slot update as the
    /// held trigger, so it takes the same answer without asking again.
    #[test]
    fn a_held_group_command_does_not_re_fire_a_weapon_that_does_not_repeat() {
        let mut spec = grouped_spec();
        for mount in &mut spec.weapons {
            mount.class.repeats_on_hold = false;
        }
        let recycle = spec.weapons[0].class.recycle_ticks;
        let mut mech = MechState::new(spec, ClassicGravity::default());
        let held = group_input(Some(0));

        mech.step(&held, 1);
        assert_eq!(fired_slots(&mech).len(), 1);
        let mut again = Vec::new();
        for _ in 0..recycle * 3 {
            mech.step(&held, 1);
            again.extend(fired_slots(&mech));
        }
        assert!(
            again.is_empty(),
            "a non-repeating weapon fired again on a held button: {again:?}"
        );
    }

    /// Releasing clears the latch, so the next press fires again — and lands on a
    /// **different** weapon, because each press advances the cursor.
    #[test]
    fn tapping_a_group_walks_through_its_weapons() {
        let mut mech = MechState::new(grouped_spec(), ClassicGravity::default());
        let mut seen = Vec::new();
        for _ in 0..3 {
            mech.step(&group_input(Some(0)), 1);
            seen.extend(fired_slots(&mech));
            mech.step(&group_input(None), 1);
        }
        assert_eq!(seen.len(), 3, "three presses should give three shots");
        let distinct: std::collections::BTreeSet<usize> = seen.iter().copied().collect();
        assert_eq!(
            distinct.len(),
            3,
            "each press should land on a different weapon: {seen:?}"
        );
    }

    /// **The group is a filter.** Group 0 never reaches slot 3, and group 1 reaches
    /// nothing else.
    #[test]
    fn a_group_command_only_ever_fires_its_own_group() {
        let mut mech = MechState::new(grouped_spec(), ClassicGravity::default());
        let mut seen = Vec::new();
        for _ in 0..12 {
            mech.step(&group_input(Some(0)), 1);
            seen.extend(fired_slots(&mech));
            mech.step(&group_input(None), 1);
        }
        assert!(!seen.is_empty());
        assert!(
            !seen.contains(&3),
            "slot 3 is in group 1 and must not fire from group 0: {seen:?}"
        );

        let mut other = MechState::new(grouped_spec(), ClassicGravity::default());
        let mut only = Vec::new();
        for _ in 0..6 {
            other.step(&group_input(Some(1)), 1);
            only.extend(fired_slots(&other));
            other.step(&group_input(None), 1);
        }
        assert!(!only.is_empty(), "group 1 has a weapon and should fire it");
        assert!(
            only.iter().all(|slot| *slot == 3),
            "group 1 holds only slot 3: {only:?}"
        );
    }

    /// **A mount a pilot may not select is never reached**, which is the record
    /// flag doing its job: slot 4 is in group 0 and still never fires.
    #[test]
    fn an_unselectable_mount_is_never_reached_by_a_group_command() {
        let mut mech = MechState::new(grouped_spec(), ClassicGravity::default());
        let mut seen = Vec::new();
        for _ in 0..20 {
            mech.step(&group_input(Some(0)), 1);
            seen.extend(fired_slots(&mech));
            mech.step(&group_input(None), 1);
        }
        assert!(!seen.is_empty());
        assert!(
            !seen.contains(&4),
            "slot 4 is not player-selectable and must never fire: {seen:?}"
        );
    }

    /// A group with nothing in it fires nothing rather than falling through to
    /// another group, which is what the original's missing fallback argument means.
    #[test]
    fn an_empty_group_fires_nothing() {
        let mut mech = MechState::new(grouped_spec(), ClassicGravity::default());
        for _ in 0..8 {
            mech.step(&group_input(Some(2)), 1);
            assert!(
                mech.last_shots.is_empty(),
                "group 2 is empty and must fire nothing"
            );
            mech.step(&group_input(None), 1);
        }
    }

    /// A group of one keeps firing that one weapon: the advance refuses to return
    /// the slot it started from, so the cursor stays where the select put it.
    #[test]
    fn a_group_of_one_fires_the_same_weapon_every_press() {
        let mut mech = MechState::new(grouped_spec(), ClassicGravity::default());
        let mut seen = Vec::new();
        for _ in 0..4 {
            mech.step(&group_input(Some(1)), 1);
            seen.extend(fired_slots(&mech));
            // Long enough to clear the 108-tick recycle.
            for _ in 0..120 {
                mech.step(&group_input(None), 1);
            }
        }
        assert_eq!(seen, vec![3, 3, 3, 3], "group 1 holds one weapon");
    }

    /// **Dead-Eye's loadout as the mode routine leaves it**, for the group
    /// trigger (`RULE` 119): slot 0 a launcher in group 1, slots 1 to 4 four
    /// lasers in group 1, slot 5 a laser the routine left in group 0. Every
    /// shot leaves on the tick its cycle opens (a cadence of one).
    fn swept_spec() -> ChassisSpec {
        let mut spec = grouped_spec();
        let laser = spec.weapons[0];
        spec.weapons = vec![laser; 6];
        for (index, mount) in spec.weapons.iter_mut().enumerate() {
            mount.group = if index == 5 { 0 } else { 1 };
        }
        spec.weapons[0].class.guided = true;
        spec.weapons[0].class.recycle_ticks = 2_340;
        spec
    }

    /// The AI's fire flag on its cursor, as the runtime leaves it.
    fn ai_fire(cursor: usize, fire: bool) -> MechInput {
        MechInput {
            fire,
            selected_weapon: Some(cursor),
            ..MechInput::default()
        }
    }

    /// A Mech of [`swept_spec`] whose launcher, slot 0, is recycling.
    fn launcher_recycling() -> MechState {
        let mut mech = MechState::new(swept_spec(), ClassicGravity::default());
        mech.group_trigger = true;
        mech.step(&ai_fire(0, false), 1);
        mech.slots[0].phase = weapons::SlotPhase::Recycling;
        mech.slots[0].recycle_started = mech.ticks;
        mech
    }

    /// **The group trigger fires the four ready lasers with the cursor on a
    /// recycling launcher** (`RULE` 119, `0x1006D4F2`): every ready weapon of
    /// the cursor's group opens its cycle on the press; the launcher, not
    /// ready, is skipped; slot 5, outside the group, does not fire; and the
    /// cursor is where it was (the sweep restores it, and neither the input's
    /// nor the group keys' cursor moves).
    #[test]
    fn the_group_trigger_fires_every_ready_weapon_of_the_cursors_group() {
        let mut mech = launcher_recycling();
        let press = ai_fire(0, true);
        mech.step(&press, 1);
        let mut fired = fired_slots(&mech);
        fired.sort_unstable();
        assert_eq!(
            fired,
            vec![1, 2, 3, 4],
            "the four lasers, not the launcher nor slot 5"
        );
        assert_eq!(mech.group_sweeps, 4);
        assert_eq!(press.selected_weapon, Some(0));
        assert_eq!(
            mech.group_cursor, None,
            "the group keys' cursor is untouched"
        );
        assert_eq!(mech.slots[0].phase, weapons::SlotPhase::Recycling);
        assert_eq!(mech.slots[5].phase, weapons::SlotPhase::Ready);
    }

    /// **The sweep's order and a cursor on any member**: from a laser the
    /// sweep starts at the next member and still covers the group, the
    /// cursor's own slot among them.
    #[test]
    fn the_sweep_visits_the_whole_group_from_any_member() {
        let mech = MechState::new(swept_spec(), ClassicGravity::default());
        let visit = |cursor: usize| {
            let group = mech.slots[cursor].mount.group;
            crate::ai_group_fire::visited(cursor, mech.slots.len(), |from| {
                mech.advance_from(from, group)
            })
        };
        assert_eq!(visit(0), vec![1, 2, 3, 4, 0]);
        assert_eq!(visit(2), vec![3, 4, 0, 1, 2]);
        // A group of one is its one slot.
        assert_eq!(visit(5), vec![5]);
    }

    /// **The latch gives one sweep a press** (`+0xE40` bit 0, cleared by the
    /// no-command branch `0x1006C021`): for an AI a press is a tick whose
    /// fire flag is set after a tick without it. Held past the lasers'
    /// recycle it sweeps no more; released for one tick and set again, it
    /// sweeps again.
    #[test]
    fn the_group_trigger_sweeps_once_a_press() {
        let mut mech = launcher_recycling();
        let recycle = mech.slots[1].mount.class.recycle_ticks;
        mech.step(&ai_fire(0, true), 1);
        assert_eq!(fired_slots(&mech).len(), 4);
        for tick in 0..recycle + 20 {
            mech.step(&ai_fire(0, true), 1);
            assert!(mech.last_shots.is_empty(), "tick {tick}: the latch holds");
        }
        assert_eq!(mech.slots[1].phase, weapons::SlotPhase::Ready);
        mech.step(&ai_fire(0, false), 1);
        mech.step(&ai_fire(0, true), 1);
        let mut fired = fired_slots(&mech);
        fired.sort_unstable();
        assert_eq!(fired, vec![1, 2, 3, 4], "the next press sweeps again");
        assert_eq!(mech.group_sweeps, 8);
    }

    /// **A pilot without a mode fires the cursor's slot only**, as every AI
    /// pilot did before `RULE` 119 (and does under it with
    /// `MERCS_AI_GROUP_FIRE=cursor`, which leaves the flag clear).
    #[test]
    fn without_the_group_trigger_the_cursors_slot_fires_alone() {
        let mut mech = launcher_recycling();
        mech.group_trigger = false;
        mech.step(&ai_fire(0, true), 1);
        assert!(
            fired_slots(&mech).is_empty(),
            "the cursor's launcher is recycling"
        );
        mech.step(&ai_fire(2, false), 1);
        mech.step(&ai_fire(2, true), 1);
        assert_eq!(
            fired_slots(&mech),
            vec![2],
            "the cursor's laser and no other"
        );
        assert_eq!(mech.group_sweeps, 0);
    }

    /// **A destroyed weapon of the group is not swept**, and a shut-down Mech
    /// sweeps nothing (the weapon update runs only for a running Mech).
    #[test]
    fn the_sweep_passes_a_destroyed_weapon_and_a_shut_down_mech() {
        let mut mech = launcher_recycling();
        mech.slots[3].destroyed = true;
        mech.step(&ai_fire(0, true), 1);
        let mut fired = fired_slots(&mech);
        fired.sort_unstable();
        assert_eq!(fired, vec![1, 2, 4]);

        let mut cold = launcher_recycling();
        cold.heat.shut_down = true;
        cold.step(&ai_fire(0, true), 1);
        assert!(cold.last_shots.is_empty());
        assert_eq!(cold.group_sweeps, 0);
    }

    /// A shut-down Mech takes no group command, the same as it takes no trigger.
    #[test]
    fn a_shut_down_mech_ignores_a_group_command() {
        let mut mech = MechState::new(grouped_spec(), ClassicGravity::default());
        mech.heat.shut_down = true;
        mech.step(&group_input(Some(0)), 1);
        assert!(mech.last_shots.is_empty());
    }
    /// A chassis with one ballistic weapon and a small bin, for the ammunition
    /// tests. Slot 0 draws rounds; slot 1 is an energy weapon and never does.
    fn supplied_spec(rounds: i32) -> ChassisSpec {
        let ballistic = weapons::WeaponMount {
            // `AC20`, which needs a bin.
            catalog_index: Some(crate::weapon_catalog::index_of("AC20").unwrap()),
            group: 0,
            location: None,
            original_location: None,
            class: crate::weapon_catalog::CATALOG
                [crate::weapon_catalog::index_of("AC20").unwrap() as usize]
                .class,
            equipment_code: 0,
        };
        let energy = weapons::WeaponMount {
            catalog_index: Some(crate::weapon_catalog::index_of("MLAS").unwrap()),
            group: 0,
            location: None,
            original_location: None,
            class: crate::weapon_catalog::CATALOG
                [crate::weapon_catalog::index_of("MLAS").unwrap() as usize]
                .class,
            equipment_code: 0,
        };
        ChassisSpec {
            ammunition: vec![crate::ammunition::Bin {
                class_index: crate::weapon_catalog::index_of("AC20").unwrap(),
                rounds,
            }],
            weapons: vec![ballistic, energy],
            ..spec(5)
        }
    }

    fn hold(slot: usize) -> MechInput {
        MechInput {
            fire: true,
            selected_weapon: Some(slot),
            ..MechInput::default()
        }
    }

    /// **A weapon that draws rounds runs out.** Two rounds, a held trigger, and a
    /// long enough run that recycles cannot be what stops it.
    #[test]
    fn a_ballistic_weapon_stops_when_its_bin_is_empty() {
        let mut mech = MechState::new(supplied_spec(2), ClassicGravity::default());
        let mut shots = 0;
        for _ in 0..4_000 {
            mech.step(&hold(0), 1);
            shots += mech.last_shots.len();
        }
        assert_eq!(shots, 2, "two rounds should buy exactly two shots");
        assert_eq!(mech.ammunition[0].rounds, 0);
    }

    /// **The jettison dumps the selected weapon's bin and takes the weapon
    /// with it.** Not every bin, and not just the rounds: every slot of the
    /// bin's class has `-1` written into its state, which is outside the state
    /// machine, so it never fires again.
    #[test]
    fn jettisoning_empties_the_selected_weapons_bin_and_disables_it() {
        let mut mech = MechState::new(supplied_spec(50), ClassicGravity::default());
        assert!(mech.jettison_ammunition(Some(0)));
        assert_eq!(mech.ammunition[0].rounds, 0);
        assert!(mech.slots[0].destroyed, "the ballistic weapon is gone");
        assert!(
            !mech.slots[1].destroyed,
            "the energy weapon does not draw on that bin"
        );

        let mut shots = 0;
        for _ in 0..4_000 {
            mech.step(&hold(0), 1);
            shots += mech.last_shots.len();
        }
        assert_eq!(shots, 0, "a jettisoned weapon never fires again");
    }

    /// The four refusals, each one a separate arm of the original: nothing
    /// selected, a slot that is out of range, an energy weapon with no bin at
    /// all, and a bin that already holds nothing.
    #[test]
    fn the_jettison_refuses_where_the_original_refuses() {
        let mut mech = MechState::new(supplied_spec(50), ClassicGravity::default());
        assert!(!mech.jettison_ammunition(None), "nothing selected");
        assert!(!mech.jettison_ammunition(Some(7)), "no such slot");
        assert!(
            !mech.jettison_ammunition(Some(1)),
            "an energy weapon resolves no bin"
        );
        assert_eq!(mech.ammunition[0].rounds, 50, "and none of that spent it");

        let mut empty = MechState::new(supplied_spec(0), ClassicGravity::default());
        assert!(
            !empty.jettison_ammunition(Some(0)),
            "an empty bin is nothing to dump"
        );
        assert!(!empty.slots[0].destroyed, "so the weapon survives");
    }

    /// **And an energy weapon does not**, on the same Mech and the same run, which
    /// is what says the limit is the bin rather than anything the trigger does.
    #[test]
    fn an_energy_weapon_on_the_same_chassis_keeps_firing() {
        let mut mech = MechState::new(supplied_spec(2), ClassicGravity::default());
        let mut shots = 0;
        for _ in 0..4_000 {
            mech.step(&hold(1), 1);
            shots += mech.last_shots.len();
        }
        assert!(shots > 10, "an energy weapon should keep firing: {shots}");
        assert_eq!(
            mech.ammunition[0].rounds, 2,
            "and must not spend the ballistic weapon's rounds"
        );
    }

    /// Rounds come off one per projectile, which is what the firing callback does.
    #[test]
    fn each_projectile_costs_exactly_one_round() {
        let mut mech = MechState::new(supplied_spec(50), ClassicGravity::default());
        let mut shots = 0;
        for _ in 0..4_000 {
            mech.step(&hold(0), 1);
            shots += mech.last_shots.len();
        }
        assert!(shots > 0);
        assert_eq!(
            mech.ammunition[0].rounds,
            50 - shots as i32,
            "{shots} shots should have cost {shots} rounds"
        );
    }

    /// A chassis built with no bin for a class that needs one cannot fire it at
    /// all. That is the honest reading of a missing bin rather than a free pass:
    /// the original resolves a null bin only for the energy classes.
    #[test]
    fn a_ballistic_weapon_with_no_bin_at_all_never_fires() {
        let mut spec = supplied_spec(0);
        spec.ammunition.clear();
        let mut mech = MechState::new(spec, ClassicGravity::default());
        for _ in 0..2_000 {
            mech.step(&hold(0), 1);
            assert!(mech.last_shots.is_empty());
        }
    }

    /// **The support is asked where the step landed, not where it started.**
    /// `0x10039200` forms it from the candidate, and on a slope the difference is
    /// a whole step of travel expressed as a height — which is exactly the amount
    /// a Mech would be left buried in the hill it is walking up.
    ///
    /// The surface here is a step: zero behind the origin and a thousand ahead of
    /// it. One tick of forward travel has to land on the thousand.
    #[test]
    fn the_support_is_taken_from_where_the_step_landed() {
        let mut mech = mech(5);
        mech.motion_z.velocity = 40.0;
        let mut asked = Vec::new();
        mech.step_over_support(&MechInput::default(), 1, |at| {
            asked.push(at);
            if at.z > 0.0 { 1_000.0 } else { 0.0 }
        });
        assert_eq!(asked.len(), 1, "the query runs once per step");
        assert!(
            asked[0].z > 0.0,
            "the query was asked at {:?}, which is where the step began",
            asked[0]
        );
        assert_eq!(
            mech.position.y, 1_000.0,
            "the Mech settled on the surface behind it rather than the one it              walked onto"
        );
    }

    /// **The candidate survives the settle**, because the swept world query tests
    /// the path the integration produced and the snap is the response to what that
    /// path found rather than part of it. Without this a Mech spawned below its own
    /// support sweeps the whole height of the snap in one update.
    #[test]
    fn the_integrated_endpoint_is_kept_apart_from_the_settled_one() {
        let mut mech = mech(5);
        mech.step_over_support(&MechInput::default(), 1, |_| 5_000.0);
        assert_eq!(mech.position.y, 5_000.0, "the snap did not run");
        assert!(
            mech.integrated_position.y < 1.0,
            "the candidate was overwritten by the snap: {:?}",
            mech.integrated_position
        );
    }

    /// **A Mech standing on the ground stops moving vertically at all.** Before
    /// the suppression it fell by a tick of gravity every update and was snapped
    /// back every update, which is a candidate position that never equalled where
    /// it stood.
    #[test]
    fn a_resting_mech_does_not_fall_and_get_caught_every_tick() {
        let mut mech = mech(5);
        // The first update is the catch: it spawns unsupported and falls onto the
        // surface, which is what sets the flag.
        mech.step_supported_by(&MechInput::default(), 1, 0.0);
        assert!(mech.supported, "the ground did not catch it");

        for tick in 0..500 {
            mech.step_supported_by(&MechInput::default(), 1, 0.0);
            assert_eq!(
                mech.motion_y.velocity, 0.0,
                "tick {tick}: a resting Mech accumulated vertical velocity"
            );
            assert_eq!(
                mech.integrated_position.y, 0.0,
                "tick {tick}: the candidate dipped below the surface"
            );
        }
    }

    /// **The suppression must not trap a Mech on the ground**, and the original
    /// avoids that structurally rather than with a fourth condition: the jump
    /// block's three guards each branch *to* the suppression when they fail, and
    /// the block's own exit jumps over it. On the first tick of a jump the
    /// velocity is still exactly zero and the actor is still supported.
    #[test]
    fn a_jump_leaves_the_ground_from_exactly_the_state_the_suppression_matches() {
        let mut mech = mech(5);
        mech.step_supported_by(&MechInput::default(), 1, 0.0);
        assert!(mech.supported && mech.motion_y.velocity == 0.0);

        let jump = MechInput {
            jump: true,
            ..MechInput::default()
        };
        mech.step_supported_by(&jump, 1, 0.0);
        assert!(
            mech.motion_y.velocity > 0.0,
            "the suppression swallowed the thrust: {}",
            mech.motion_y.velocity
        );
    }

    /// **Falling is untouched.** The flag is the previous update's, so an actor
    /// that has left its surface accelerates on every update until something
    /// catches it — which is how every scene in the archive that drops its actors
    /// in from altitude works.
    #[test]
    fn an_actor_above_its_surface_still_falls() {
        let mut mech = mech(5);
        mech.position.y = 5_000.0;
        for _ in 0..10 {
            mech.step_supported_by(&MechInput::default(), 1, 0.0);
            assert!(!mech.supported, "nothing should have caught it yet");
        }
        assert!(
            mech.motion_y.velocity < 0.0 && mech.position.y < 5_000.0,
            "it did not fall: {} at {}",
            mech.motion_y.velocity,
            mech.position.y
        );
    }

    /// The three conditions, at the boundary. A velocity that is merely near zero
    /// is not zero: the original tests `C3` after `fcomp`, which is an exact `f32`
    /// equality, and only the snap writes that exact value.
    #[test]
    fn the_suppression_takes_all_three_conditions() {
        use movement::classic_vertical_acceleration_is_suppressed as suppressed;
        assert!(suppressed(false, 0.0, true));
        assert!(!suppressed(true, 0.0, true), "under thrust");
        assert!(!suppressed(false, 0.0, false), "not supported");
        assert!(!suppressed(false, -0.000_001, true), "not exactly at rest");
    }

    /// **The throttle does not steer a jump.** Two guards send the update past the
    /// whole ground drive — the supported flag at `0x10038965` and a held jump
    /// against a positive charge at `0x10038989` — so a Mech in the air keeps the
    /// horizontal velocity it left the ground with.
    #[test]
    fn the_throttle_does_nothing_to_a_mech_in_the_air() {
        let mut mech = mech(5);
        // On the ground, at rest, pointing along +Z.
        mech.step_supported_by(&MechInput::default(), 1, 0.0);
        assert!(mech.supported);

        // Straight up off a surface that then falls away, so it is airborne with
        // no horizontal velocity at all.
        let jump = MechInput {
            jump: true,
            ..MechInput::default()
        };
        mech.step_supported_by(&jump, 1, 0.0);
        for _ in 0..20 {
            mech.step_supported_by(&MechInput::default(), 1, -100_000.0);
        }
        assert!(!mech.supported, "it should be falling");
        let (before_x, before_z) = (mech.motion_x.velocity, mech.motion_z.velocity);

        let walk = MechInput {
            throttle: 1.0,
            ..MechInput::default()
        };
        for _ in 0..100 {
            mech.step_supported_by(&walk, 1, -100_000.0);
        }
        assert_eq!(
            (mech.motion_x.velocity, mech.motion_z.velocity),
            (before_x, before_z),
            "the throttle moved a Mech that was in the air"
        );
    }

    /// The same guard, the other way round: a Mech **on** the ground under thrust
    /// takes no drive either, which is the second of the two branches.
    /// **What a five-second burn is worth with nothing in the way**, which is
    /// the control for a flight report and the number this project had never
    /// written down.
    ///
    /// The owner flew `lut4scn1` and saw no AI Mech jump. Two of them did — each
    /// a single burn of manoeuvre 4's whole five-second deadline — and they rose
    /// **610 units**, all of it the hill they walked up. This is the same
    /// command on the same thrust with no world around it, and it climbs
    /// thousands: so the arms are asking for the jets correctly and something
    /// between the thrust and the ground is holding the Mech down. See
    /// `crates/mercs-app/tests/integration/manoeuvre_diagnostic.rs`, the jump ledger.
    ///
    /// What is asserted is the shape rather than a figure: it leaves the
    /// ground, it approaches [`movement::classic_terminal_climb`] without
    /// passing it, and a burn is worth orders of magnitude more than a mission
    /// currently delivers.
    #[test]
    fn a_five_second_burn_lifts_a_mech_thousands_of_units() {
        // The rating three of `lut4scn1`'s eleven actors carry.
        let mut mech = MechState::new(spec(3), ClassicGravity::default());
        mech.power.state = movement::power::RUNNING;
        mech.supported = true;
        let ground = mech.position.y;

        let held = MechInput {
            jump: true,
            ..MechInput::default()
        };
        // Manoeuvre 4's deadline, which is how long its initialiser holds the
        // button down for.
        let burn = 0x389;
        let mut peak_rise = 0.0f32;
        let mut airborne = 0;
        let mut previous = mech.position.y;
        for _ in 0..burn {
            mech.step(&held, 1);
            let rise = mech.position.y - previous;
            if rise > peak_rise {
                peak_rise = rise;
            }
            if !mech.supported {
                airborne += 1;
            }
            previous = mech.position.y;
        }
        let climb = mech.position.y - ground;

        assert!(mech.jets_firing, "the fuel should outlast a single burn");
        assert!(
            airborne > burn - 8,
            "it spent only {airborne} of {burn} ticks off the ground"
        );
        // **It approaches the terminal climb and does not pass it**, which is
        // what makes the height a rate times a duration rather than a runaway.
        let terminal = movement::classic_terminal_climb(mech.climb_divisor);
        assert!(
            peak_rise > terminal * 0.5 && peak_rise <= terminal,
            "climbed at {peak_rise} a tick against a terminal rate of {terminal}"
        );
        // And the whole burn is worth thousands of units, against the 610 a
        // mission produces today and the zero the player gets there.
        assert!(
            climb > 10_000.0,
            "a {burn}-tick burn gained only {climb} units"
        );
    }

    #[test]
    fn the_throttle_does_nothing_while_the_jets_are_burning() {
        let mut mech = mech(5);
        mech.step_supported_by(&MechInput::default(), 1, 0.0);

        let walk_and_burn = MechInput {
            throttle: 1.0,
            jump: true,
            ..MechInput::default()
        };
        // One step: still supported from the previous update, and thrusting.
        mech.step_supported_by(&walk_and_burn, 1, 0.0);
        assert_eq!(
            mech.motion_z.velocity, 0.0,
            "the throttle drove a Mech whose jets were lit"
        );
    }

    /// And it still drives on the ground, or the guard above would be asserting
    /// that a Mech cannot walk.
    #[test]
    fn the_throttle_still_drives_a_mech_on_the_ground() {
        let mut mech = mech(5);
        let walk = MechInput {
            throttle: 1.0,
            ..MechInput::default()
        };
        for _ in 0..200 {
            mech.step_supported_by(&walk, 1, 0.0);
        }
        assert!(
            mech.motion_z.velocity > 1.0,
            "a Mech on the ground did not accelerate: {}",
            mech.motion_z.velocity
        );
    }

    /// One tick of a slope trace: supported, the position, the climb.
    type SlopeTick = (bool, Vector3, f32);

    /// **A Mech on a plane** (ADR 0124): the plane rises `degrees` along
    /// `+z` (`way` 1, uphill: the heading), against it (`-1`, downhill) or
    /// along `+x` (`0`, across); five seconds at `throttle`, then `jets` for
    /// a second with the throttle held, then nine seconds more, under
    /// `rule`. Every tick's reading from the burn on.
    fn on_a_slope(
        rule: crate::jump_lift::JumpLift,
        degrees: f32,
        way: i32,
        throttle: f32,
        jets: MechInput,
    ) -> Vec<SlopeTick> {
        let rise = degrees.to_radians().tan();
        let ground = move |at: Vector3| match way {
            1 => at.z * rise,
            -1 => -at.z * rise,
            _ => at.x * rise,
        };
        let mut mech = mech(5);
        mech.power.state = movement::power::RUNNING;
        mech.supported = true;
        mech.jump_lift = rule;
        let walk = MechInput {
            throttle,
            ..MechInput::default()
        };
        for _ in 0..905 {
            mech.step_over_support(&walk, 1, ground);
        }
        (0..1810)
            .map(|t| {
                let input = if t < 181 {
                    MechInput { throttle, ..jets }
                } else {
                    walk
                };
                mech.step_over_support(&input, 1, ground);
                (mech.supported, mech.position, mech.motion_y.velocity)
            })
            .collect()
    }

    fn straight_up() -> MechInput {
        MechInput {
            jump: true,
            ..MechInput::default()
        }
    }

    /// **A jump while walking up a slope leaves it under the correction**,
    /// where both original builds' snap holds it on the ground for the whole
    /// burn: the ground under a run up twenty degrees rises faster a tick
    /// than the jets add climb a tick, so the snap zeroed the climb every
    /// tick. Under [`crate::jump_lift::JumpLift::Climb`] the climb stands
    /// and outpaces the slope within a fraction of a second.
    #[test]
    fn a_jump_while_walking_up_a_slope_leaves_it() {
        use crate::jump_lift::JumpLift;
        let probe = mech(5);
        let thrust = probe.jump_acceleration - probe.gravity.magnitude();
        let held = on_a_slope(JumpLift::Recovered, 20.0, 1, 1.0, straight_up());
        let lifted = on_a_slope(JumpLift::Climb, 20.0, 1, 1.0, straight_up());
        // The case is the bug's: the ground outruns the jets' first ticks.
        let rise = held[1].1.y - held[0].1.y;
        assert!(
            rise > thrust * 4.0,
            "the slope rises {rise} a tick against {thrust} of thrust"
        );
        assert!(
            held.iter().all(|t| t.0 && t.2 == 0.0),
            "the recovered snap let the Mech off the slope"
        );
        let off = lifted.iter().position(|t| !t.0).expect("it never left");
        assert!(off < 90, "it left the slope only after {off} ticks");
        let over = lifted
            .iter()
            .map(|t| t.1.y - t.1.z * 20.0_f32.to_radians().tan())
            .fold(0.0, f32::max);
        assert!(over > 300.0, "it stood only {over} over the slope");
        // And it lands: supported again by the end, its climb spent.
        assert!(lifted.last().unwrap().0, "it never came down");
    }

    /// **Nothing else parts the two rules**: walking up a slope without
    /// jets, a skate up it, a jump standing on it, a jump on flat ground,
    /// down a slope and across one, each tick for tick the same under the
    /// correction as under the recovered snap.
    #[test]
    fn only_a_lifting_jet_on_a_rising_slope_parts_the_two_rules() {
        use crate::jump_lift::JumpLift;
        let skate = MechInput {
            jump: true,
            jump_direction: movement::JumpJetControls {
                forward: true,
                ..Default::default()
            },
            ..MechInput::default()
        };
        let cases = [
            ("walk up, no jets", 20.0, 1, 1.0, MechInput::default()),
            ("skate up", 20.0, 1, 1.0, skate),
            ("standing on the slope", 20.0, 1, 0.0, straight_up()),
            ("flat", 0.0, 1, 1.0, straight_up()),
            ("down", 20.0, -1, 1.0, straight_up()),
            ("across", 20.0, 0, 1.0, straight_up()),
        ];
        for (label, degrees, way, throttle, jets) in cases {
            let recovered = on_a_slope(JumpLift::Recovered, degrees, way, throttle, jets);
            let climb = on_a_slope(JumpLift::Climb, degrees, way, throttle, jets);
            assert_eq!(recovered, climb, "{label}: the correction moved it");
        }
        let recovered = on_a_slope(JumpLift::Recovered, 5.0, 1, 0.5, straight_up());
        let climb = on_a_slope(JumpLift::Climb, 5.0, 1, 0.5, straight_up());
        assert_ne!(recovered, climb, "a walk up five degrees was not the case");
    }

    /// **Raw class 4 reverses through its movement mode**, which the band
    /// helper writes from the ramped throttle: held reverse with the throttle
    /// open sets mode `2` and the drive runs backwards at half speed, and
    /// releasing it puts the mode back to a forward band. A Mech never
    /// touches the mode.
    #[test]
    fn class_4_reverses_on_the_movement_mode_its_band_helper_writes() {
        let mut tank = MechState::new(
            ChassisSpec {
                actor_class: REVERSE_COUPLED_CLASS,
                ..spec(0)
            },
            ClassicGravity::from_authored(52_428),
        );
        let forward = MechInput {
            throttle: 1.0,
            ..MechInput::default()
        };
        for _ in 0..2_000 {
            tank.step_supported_by(&forward, 1, 0.0);
        }
        // A throttle opening from rest passes band 2, which then holds the
        // proposed band 3 at 2; the reverse state is the band 3 one.
        assert_eq!(tank.throttle_band, 2);
        assert_eq!(tank.movement_mode, 1, "band 3 without reverse is state 1");
        let top = tank.motion_z.velocity;
        assert!(top > 1.0, "{top}");

        let backward = MechInput {
            reverse: true,
            ..forward
        };
        for _ in 0..2_000 {
            tank.step_supported_by(&backward, 1, 0.0);
        }
        assert_eq!(tank.movement_mode, 2);
        assert!(
            (tank.motion_z.velocity + top / 2.0).abs() < 0.01,
            "{} against {top}",
            tank.motion_z.velocity
        );

        // Closing the throttle and then letting go of reverse keeps the mode:
        // at rest the helper writes the band and not the mode, and the dead
        // zone stops the drive anyway.
        let closing = MechInput {
            reverse: true,
            ..MechInput::default()
        };
        for _ in 0..2_000 {
            tank.step_supported_by(&closing, 1, 0.0);
        }
        for _ in 0..100 {
            tank.step_supported_by(&MechInput::default(), 1, 0.0);
        }
        assert_eq!(tank.throttle_band, 0);
        assert_eq!(tank.movement_mode, 2, "an idle throttle keeps the mode");

        let mut mech = mech(0);
        for _ in 0..400 {
            mech.step_supported_by(&backward, 1, 0.0);
        }
        assert_eq!(mech.movement_mode, -1);
        assert!(mech.motion_z.velocity < -1.0, "a Mech still reverses");
    }

    fn flyer(class: i32, field_0: f32, rest: f32) -> MechState {
        MechState::new(
            ChassisSpec {
                actor_class: class,
                vertical_extent: field_0,
                rest_height: rest,
                model_floor: 0.0,
                ..spec(0)
            },
            ClassicGravity::from_authored(52_428),
        )
    }

    /// **A vehicle rests its model frame above its support.** A class 5
    /// aircraft has no vertical rule, and its position settles at the rest
    /// height over whatever it stands on, which is where the original's origin
    /// draws its root.
    #[test]
    fn a_vehicle_rests_at_its_rest_height_over_its_support() {
        let mut helicopter = flyer(5, 10_000.0, 9_896.0);
        for _ in 0..10 {
            helicopter.step_supported_by(&MechInput::default(), 1, 250.0);
        }
        assert_eq!(helicopter.position.y, 250.0 + 9_896.0);
        assert!(helicopter.supported);
    }

    /// **Class 2 flies at `MGEO` field 0, whatever is under it**: `0x10039817`
    /// replaces the candidate `Y` with it, so the model frame stands field 0
    /// less the root's height above the world's zero, over high ground or low.
    #[test]
    fn class_2_holds_its_origin_at_field_0() {
        let mut fighter = flyer(2, 195_000.0, 194_732.0);
        let full = MechInput {
            throttle: 1.0,
            ..MechInput::default()
        };
        for support in [0.0, 185_904.0, -4_000.0] {
            for _ in 0..50 {
                fighter.step_supported_by(&full, 1, support);
                assert_eq!(fighter.position.y, 194_732.0, "over {support}");
            }
        }
    }

    /// **Class 8 climbs to its rest through the controller**, no more than 300
    /// units an update, pitching one degree an update towards ten and back
    /// level once it is there (`0x100090A7`).
    #[test]
    fn class_8_climbs_to_its_rest_three_hundred_units_an_update() {
        let mut fighter = flyer(8, 10_000.0, 9_732.0);
        let mut previous = fighter.position.y;
        for _ in 0..32 {
            fighter.step_supported_by(&MechInput::default(), 1, 0.0);
            assert_eq!(fighter.position.y - previous, 300.0);
            previous = fighter.position.y;
        }
        assert_eq!(fighter.pitch_degrees, -10.0);
        for _ in 0..20 {
            fighter.step_supported_by(&MechInput::default(), 1, 0.0);
        }
        assert_eq!(fighter.position.y, 9_732.0);
        assert_eq!(fighter.pitch_degrees, 0.0);
    }

    /// **The drive response is `1/45`, not a round two hundredths.** The original
    /// divides the demand by `max(delta_ticks, 45)` at `0x100389f4`, and this
    /// project had a hand-rolled `0.02` next to the recovered helper that was
    /// never called. It is a transient rather than a top speed — the two settle to
    /// the same commanded speed — so what it changes is how briskly a Mech gets
    /// there.
    #[test]
    fn the_drive_response_is_the_recovered_divisor() {
        let mut mech = mech(5);
        let walk = MechInput {
            throttle: 1.0,
            ..MechInput::default()
        };
        mech.step_supported_by(&walk, 1, 0.0);
        mech.step_supported_by(&walk, 1, 0.0);
        let capacity = movement::classic_movement_capacity(mech.spec.movement, mech.gravity);
        let commanded = movement::classic_commanded_speed(mech.throttle_ramp.current, capacity);
        let expected = movement::classic_drive_acceleration(0.0, 0.0, commanded, 0.0, 1.0, 1).1;
        assert!(
            (mech.motion_z.velocity - expected).abs() < 1e-6,
            "one step of drive gave {} where the recovered divisor gives {expected}",
            mech.motion_z.velocity
        );
    }

    /// **The commanded speed is the drive's**: held forward, half, and in
    /// reverse, the drive's velocity along the heading settles on
    /// [`MechState::commanded_speed`].
    #[test]
    fn the_commanded_speed_is_the_drives() {
        for (throttle, reverse) in [(1.0, false), (0.5, false), (1.0, true)] {
            let mut mech = mech(5);
            let input = MechInput {
                throttle,
                reverse,
                ..MechInput::default()
            };
            for _ in 0..4_000 {
                mech.step_supported_by(&input, 1, 0.0);
            }
            let commanded = mech.commanded_speed();
            assert!(
                commanded.abs() > 1.0,
                "{throttle} {reverse}: it should move"
            );
            assert_eq!(commanded < 0.0, reverse, "{throttle} {reverse}: the sign");
            let forward = mech.forward();
            let along = mech.motion_x.velocity * forward.x + mech.motion_z.velocity * forward.z;
            assert!(
                (along - commanded).abs() < commanded.abs() * 1e-3,
                "{throttle} {reverse}: the drive settled on {along}, the accessor says {commanded}"
            );
        }
    }

    /// The first projectile of a cycle carries the light and the rest do
    /// not: a two-shot pulse laser lights on its first and not its second,
    /// and each cycle starts again.
    #[test]
    fn the_first_shot_of_a_cycle_carries_the_light_and_the_rest_do_not() {
        let class = weapons::WeaponClass {
            recycle_ticks: 20,
            cadence_ticks: 4,
            projectiles_per_cycle: 2,
            heat_per_shot: 0.0,
            target_heat_payload: 0.0,
            damage_per_projectile: 1.0,
            lifetime_ticks: 100,
            projectile_speed: 100.0,
            minimum_range_units: 0.0,
            maximum_range_units: 1_000.0,
            ammunition_per_ton: -1,
            falls_under_gravity: false,
            guided: false,
            player_selectable: true,
            repeats_on_hold: true,
            impact_effect: -1,
            muzzle_effects: [-1, -1],
            weapon_type: 1,
            sound_resource: 0,
            sound_once_per_cycle: true,
        };
        let mut spec = spec(0);
        spec.weapons = vec![weapons::WeaponMount::ungrouped(class)];
        let mut mech = MechState::new(spec, ClassicGravity::from_authored(52_428));
        let input = MechInput {
            fire: true,
            selected_weapon: Some(0),
            ..MechInput::default()
        };
        let mut lights = Vec::new();
        for _ in 0..80 {
            mech.step(&input, 1);
            for shot in &mech.last_shots {
                lights.push((shot.weapon_type, shot.first_of_cycle));
            }
            mech.last_shots.clear();
        }
        assert!(lights.len() >= 4, "{lights:?}");
        assert_eq!(lights[0], (1, true));
        assert_eq!(lights[1], (1, false));
        assert_eq!(lights[2], (1, true), "the next cycle's first");
        assert_eq!(lights[3], (1, false));
    }

    /// **A walk-off off a sheer face, recovered and pushed** (`RULE` 93,
    /// [`crate::walkoff_push`]): a Mech walks at a steady throttle off a
    /// top `drop` high whose face is the plane `z = 0`, and lands; this is
    /// where its centre lands from the face, against its collision radius.
    /// Under `Recovered` nothing moves it from the face (it lands where its
    /// walking speed carries it); under `Clear` it lands its collision
    /// radius out, or where it would have landed when that is already
    /// further.
    fn walk_off_landing(
        radius: f32,
        movement: i32,
        throttle: f32,
        drop: f32,
        push: crate::walkoff_push::WalkOffPush,
    ) -> (f32, u32, f32) {
        let mut mech = MechState::new(
            ChassisSpec {
                collision_radius: radius,
                movement,
                ..spec(0)
            },
            ClassicGravity::from_authored(52_428),
        );
        mech.walkoff_push = push;
        mech.position.z = -2_000.0;
        mech.set_down(drop);
        let walk = MechInput {
            throttle,
            ..MechInput::default()
        };
        let face = |at: Vector3| if at.z < 0.0 { drop } else { 0.0 };
        let mut speed = 0.0;
        let mut dropped = None;
        for tick in 0..40_000u32 {
            let before = mech.motion_z.velocity;
            mech.step_over_support(&walk, 1, face);
            match dropped {
                None if !mech.supported => {
                    speed = before;
                    dropped = Some(tick);
                }
                Some(at) if mech.supported => {
                    // The landing takes the push back out: no faster than
                    // it walked off.
                    assert!(
                        mech.motion_z.velocity <= speed + 0.05,
                        "landed at {} from a walk of {speed}",
                        mech.motion_z.velocity
                    );
                    return (mech.position.z, tick - at, speed);
                }
                _ => {}
            }
        }
        panic!("never landed: {:?}", mech.position);
    }

    #[test]
    fn a_slow_walk_off_is_pushed_clear_of_the_face_under_enhanced_only() {
        use crate::walkoff_push::WalkOffPush::{Clear, Recovered};
        // The collision radii of the corpus's sizes (`docs/behavior/
        // actor-collision.md`), at movement ratings of their class.
        let sizes = [
            ("battle armour", 125.0, 3),
            ("Assassin", 510.0, 7),
            ("Catapult", 640.0, 4),
            ("Timber Wolf", 700.0, 5),
            ("Atlas", 810.0, 3),
        ];
        // A face lower than the chassis's vertical extent: no push.
        for throttle in [0.1, 0.5] {
            let (was, _, _) = walk_off_landing(640.0, 4, throttle, 500.0, Recovered);
            let (now, _, _) = walk_off_landing(640.0, 4, throttle, 500.0, Clear);
            assert_eq!(now, was, "a 5 m face at {throttle}");
        }
        for drop in [1_000.0, 3_000.0] {
            for (name, radius, movement) in sizes {
                for throttle in [0.1, 0.15, 0.25, 0.5] {
                    let (was, ticks, speed) =
                        walk_off_landing(radius, movement, throttle, drop, Recovered);
                    let (now, now_ticks, _) =
                        walk_off_landing(radius, movement, throttle, drop, Clear);
                    println!(
                        "drop {drop:>5} {name:<13} r {radius:>4} throttle {throttle:<4}: walk {speed:>5.2} u/tick, fall {ticks} ticks; lands {was:>6.1} from the face recovered, {now:>6.1} pushed",
                    );
                    assert_eq!(ticks, now_ticks, "the push changes no fall");
                    // Recovered: the walk alone carries it.
                    // (Its speed still settling over the drop's own update.)
                    assert!(
                        (was - speed * ticks as f32).abs() <= 2.0 * speed + 1.0,
                        "{was}"
                    );
                    if was >= radius {
                        assert_eq!(now, was, "a walk-off already clear is not pushed");
                    } else {
                        assert!(
                            now >= radius - 0.5 && now <= radius + 1.0,
                            "pushed to {now} against a radius of {radius}"
                        );
                    }
                }
            }
        }
    }

    /// A plane rising `degrees` toward `+z` through the origin: its height
    /// under a point, and its unit normal, facing up.
    fn rising_z(degrees: f32) -> (impl Fn(Vector3) -> f32 + Copy, Vector3) {
        let (sin, cos) = degrees.to_radians().sin_cos();
        let tan = sin / cos;
        (
            move |at: Vector3| at.z * tan,
            Vector3 {
                x: 0.0,
                y: cos,
                z: -sin,
            },
        )
    }

    /// `mech` stood on the plane at `z`, facing `heading`, under `pull`.
    fn on_the_plane(
        mut mech: MechState,
        degrees: f32,
        z: f32,
        heading: f32,
        pull: crate::slope_pull::SlopePull,
    ) -> MechState {
        let (height, _) = rising_z(degrees);
        mech.slope_pull = pull;
        mech.position.z = z;
        mech.heading_degrees = heading;
        mech.previous_heading_degrees = heading;
        mech.set_down(height(mech.position));
        mech
    }

    /// The velocity along the heading.
    fn along(mech: &MechState) -> f32 {
        let forward = mech.forward();
        mech.motion_x.velocity * forward.x + mech.motion_z.velocity * forward.z
    }

    /// **The pull settles a Mech on its pulled command, up and down**
    /// (`RULE` 99, ADR 0174): on 10, 20 and 30 degrees, facing up the plane
    /// and down it, full throttle and half, the velocity along the heading
    /// settles on the throttle's command plus `gravity * s * 90.5`, which is
    /// [`MechState::commanded_speed`] too; under `Level` it keeps the
    /// throttle's command whatever the slope.
    #[test]
    fn the_slope_pull_settles_on_the_pulled_command() {
        use crate::slope_pull::SlopePull::{Level, Pulled};
        let input = |throttle| MechInput {
            throttle,
            ..MechInput::default()
        };
        let g = mech(0).gravity.magnitude();
        for degrees in [10.0_f32, 20.0, 30.0] {
            let (height, normal) = rising_z(degrees);
            for (heading, sign) in [(0.0, -1.0_f32), (180.0, 1.0)] {
                for throttle in [1.0, 0.5] {
                    let mut pulled = on_the_plane(mech(0), degrees, 0.0, heading, Pulled);
                    let mut level = on_the_plane(mech(0), degrees, 0.0, heading, Level);
                    for _ in 0..3_000 {
                        pulled.step_over_sloped_support(&input(throttle), 1, height, |_| {
                            Some(normal)
                        });
                        level.step_over_sloped_support(&input(throttle), 1, height, |_| {
                            Some(normal)
                        });
                    }
                    assert!(pulled.supported && level.supported, "{degrees} {heading}");
                    let throttles = level.commanded_speed();
                    let s = sign * degrees.to_radians().sin();
                    let expected = throttles + g * s * movement::SIGNED_SPEED_RAMP_TICKS;
                    let what = format!("{degrees} deg, heading {heading}, throttle {throttle}");
                    assert!(
                        (along(&level) - throttles).abs() < 1e-3,
                        "{what}: level {}",
                        along(&level)
                    );
                    assert!(
                        (along(&pulled) - expected).abs() < 1e-3,
                        "{what}: pulled {} against {expected}",
                        along(&pulled)
                    );
                    assert!((pulled.commanded_speed() - expected).abs() < 1e-4, "{what}");
                    assert!(
                        (pulled.slope_shift - g * s * movement::SIGNED_SPEED_RAMP_TICKS).abs()
                            < 1e-4,
                        "{what}"
                    );
                }
            }
        }
    }

    /// **The level rule is the step as it was**: under `Level`, and under
    /// `Pulled` on a face within the limit (5 degrees), the sloped step
    /// leaves a Mech exactly where the height-only step does, every field;
    /// and it never asks for the slope under `Level`.
    #[test]
    fn a_level_rule_steps_exactly_as_before() {
        use crate::slope_pull::SlopePull::{Level, Pulled};
        let input = MechInput {
            throttle: 0.8,
            turn: 0.3,
            ..MechInput::default()
        };
        for (degrees, pull) in [(20.0, Level), (5.0, Pulled), (5.0, Level)] {
            let (height, normal) = rising_z(degrees);
            let mut before = on_the_plane(mech(0), degrees, 0.0, 0.0, pull);
            let mut now = before.clone();
            for _ in 0..2_000 {
                before.step_over_support(&input, 1, height);
                now.step_over_sloped_support(&input, 1, height, |_| {
                    assert_eq!(pull, Pulled, "asked under Level");
                    Some(normal)
                });
            }
            assert_eq!(before, now, "{degrees} {pull:?}");
            assert_eq!(now.slope_shift, 0.0);
        }
    }

    /// **A slow walk up a steep face stalls; it never slides back, and a
    /// Mech standing still stays put** (ADR 0174, the clamp). Backing slowly
    /// up it stalls the same way.
    #[test]
    fn a_slow_walk_up_a_steep_face_stalls_and_never_slides() {
        use crate::slope_pull::SlopePull::Pulled;
        let (height, normal) = rising_z(35.0);
        for (heading, throttle, reverse) in
            [(0.0, 0.05, false), (0.0, 0.0, false), (180.0, 0.1, true)]
        {
            let mut walker = on_the_plane(mech(0), 35.0, 0.0, heading, Pulled);
            let input = MechInput {
                throttle,
                reverse,
                ..MechInput::default()
            };
            let mut lowest = walker.position.z;
            for _ in 0..3_000 {
                walker.step_over_sloped_support(&input, 1, height, |_| Some(normal));
                assert!(walker.position.z >= lowest - 1e-3, "{heading} {throttle}");
                lowest = lowest.max(walker.position.z);
            }
            assert!(
                walker.motion_z.velocity.abs() < 1e-4,
                "{heading} {throttle}"
            );
            assert_eq!(walker.commanded_speed(), 0.0, "{heading} {throttle}");
        }
    }

    /// **The turn gate reads the throttle, not the pull** (ADR 0174): an AI
    /// Mech stalled on a steep face by the pull still turns, as the
    /// original's arm turns a walking actor; the pull is in the drive's
    /// command alone.
    #[test]
    fn a_stalled_ai_mech_still_turns() {
        use crate::slope_pull::SlopePull::Pulled;
        let (height, normal) = rising_z(35.0);
        let mut walker = on_the_plane(mech(0), 35.0, 0.0, 0.0, Pulled);
        walker.is_local_player = false;
        let input = MechInput {
            throttle: 0.05,
            turn: 1.0,
            ..MechInput::default()
        };
        for _ in 0..400 {
            walker.step_over_sloped_support(&input, 1, height, |_| Some(normal));
        }
        assert!(
            walker.heading_degrees.abs() > 10.0,
            "{}",
            walker.heading_degrees
        );
    }

    /// **A flyer feels no pull**: a craft held over a hillside walks on the
    /// air, and the slope is not asked for.
    #[test]
    fn a_flyer_feels_no_pull() {
        use crate::slope_pull::SlopePull::Pulled;
        let flyer = MechState::new(
            ChassisSpec {
                actor_class: 2,
                rest_height: 2_000.0,
                ..spec(0)
            },
            ClassicGravity::from_authored(52_428),
        );
        assert!(flyer.flies());
        let (height, _) = rising_z(20.0);
        let mut flyer = on_the_plane(flyer, 20.0, 0.0, 0.0, Pulled);
        let input = MechInput {
            throttle: 1.0,
            ..MechInput::default()
        };
        for _ in 0..500 {
            flyer.step_over_sloped_support(&input, 1, height, |_| {
                panic!("a flyer's slope was asked for")
            });
            assert_eq!(flyer.slope_shift, 0.0);
        }
    }

    /// The full-throttle forward command of `m`'s chassis, units a tick:
    /// what the sideways drive's shares are of (`RULE` 143).
    fn full_of(m: &MechState) -> f32 {
        crate::hover_strafe::full_speed(movement::classic_movement_capacity(
            m.spec.movement,
            m.pace_gravity(),
        ))
    }

    /// The velocity across the heading, positive to the pilot's left.
    fn across(mech: &MechState) -> f32 {
        let left = crate::hover_strafe::left_of(mech.forward());
        mech.motion_x.velocity * left.x + mech.motion_z.velocity * left.z
    }

    /// A Mech armed for the sideways drive at the stand-ins (`RULE` 143).
    fn hover(jump: i32) -> MechState {
        let mut m = mech(jump);
        m.hover_strafe = Some(crate::hover_strafe::StrafeTuning::STAND_IN);
        m
    }

    /// **A hovercraft seat strafes with its heading unchanged** (`RULE`
    /// 143, ADR 0283): a held demand builds a sideways velocity to the
    /// stand-in's half of full along the pilot's left, signed, nothing along
    /// the heading, and it decays when let go.
    #[test]
    fn a_hover_seat_strafes_with_its_heading_unchanged() {
        let mut m = hover(0);
        m.heading_degrees = 30.0;
        m.previous_heading_degrees = 30.0;
        let full = full_of(&m);
        assert!(full > 0.0);
        let left = MechInput {
            strafe: 1.0,
            ..MechInput::default()
        };
        for _ in 0..1_000 {
            m.step(&left, 1);
            assert_eq!(m.heading_degrees, 30.0, "the heading holds");
        }
        let side = across(&m);
        assert!(
            (side - 0.5 * full).abs() < 0.005 * full,
            "half of full {full} to the left: {side}"
        );
        assert!(
            along(&m).abs() < 1e-3 * full,
            "nothing ahead: {}",
            along(&m)
        );
        for _ in 0..1_000 {
            m.step(&MechInput::default(), 1);
        }
        assert!(across(&m).abs() < 1e-3 * full, "decayed: {}", across(&m));
        assert_eq!(m.strafe_command, 0.0, "the command at rest, exactly");
        let right = MechInput {
            strafe: -1.0,
            ..MechInput::default()
        };
        for _ in 0..1_000 {
            m.step(&right, 1);
        }
        assert!(across(&m) < -0.49 * full, "to the right: {}", across(&m));
        assert_eq!(m.heading_degrees, 30.0);
    }

    /// **Every other Mech ignores the demand** (`RULE` 143): unarmed, a
    /// Mech held to strafe steps bit for bit as one that is not.
    #[test]
    fn an_unarmed_mech_steps_as_before_whatever_the_strafe() {
        let mut held = mech(0);
        let mut plain = mech(0);
        let drive = MechInput {
            throttle: 0.7,
            turn: 0.4,
            ..MechInput::default()
        };
        let strafing = MechInput {
            strafe: 1.0,
            ..drive
        };
        for _ in 0..600 {
            held.step(&strafing, 1);
            plain.step(&drive, 1);
            assert_eq!(held.position.x.to_bits(), plain.position.x.to_bits());
            assert_eq!(held.position.z.to_bits(), plain.position.z.to_bits());
            assert_eq!(
                held.heading_degrees.to_bits(),
                plain.heading_degrees.to_bits()
            );
        }
        assert_eq!(held.strafe_command, 0.0);
        // And an armed one never asked to strafe drives as the original.
        let mut armed = hover(0);
        let mut unarmed = mech(0);
        for _ in 0..600 {
            armed.step(&drive, 1);
            unarmed.step(&drive, 1);
            assert_eq!(armed.position.x.to_bits(), unarmed.position.x.to_bits());
            assert_eq!(armed.position.z.to_bits(), unarmed.position.z.to_bits());
        }
    }

    /// **Forward and sideways together stay within the stated total**:
    /// full throttle and a full strafe settle on a velocity no longer than
    /// the total's share of full, with both components.
    #[test]
    fn forward_and_sideways_together_stay_within_the_total() {
        let mut m = hover(0);
        let full = full_of(&m);
        let both = MechInput {
            throttle: 1.0,
            strafe: 1.0,
            ..MechInput::default()
        };
        let mut fastest: f32 = 0.0;
        for _ in 0..2_000 {
            m.step(&both, 1);
            fastest = fastest.max(m.motion_x.velocity.hypot(m.motion_z.velocity));
        }
        assert!(fastest <= full * 1.0001, "{fastest} against {full}");
        assert!((fastest - full).abs() < 0.005 * full, "settles on the cap");
        assert!(along(&m) > 0.8 * full && across(&m) > 0.4 * full);
    }

    /// **Strafing up a slope is pulled as driving up it** (`RULE` 99 along
    /// the sideways direction): on 20 degrees, a hovercraft facing across
    /// the plane and strafing up it settles on the speed one facing up the
    /// plane settles on at the same command; on the level it does not.
    #[test]
    fn strafing_up_a_slope_is_pulled_as_driving_up_it() {
        use crate::slope_pull::SlopePull::Pulled;
        let (height, normal) = rising_z(20.0);
        // Facing +X, the pilot's right is up the plane (+Z).
        let mut across_it = on_the_plane(hover(0), 20.0, 0.0, 90.0, Pulled);
        // Facing up the plane, at half throttle: the stand-in's sideways top.
        let mut up_it = on_the_plane(hover(0), 20.0, 0.0, 0.0, Pulled);
        let right = MechInput {
            strafe: -1.0,
            ..MechInput::default()
        };
        let half = MechInput {
            throttle: 0.5,
            ..MechInput::default()
        };
        for _ in 0..2_000 {
            across_it.step_over_sloped_support(&right, 1, height, |_| Some(normal));
            up_it.step_over_sloped_support(&half, 1, height, |_| Some(normal));
        }
        let climbing = across_it.motion_z.velocity;
        let driving = up_it.motion_z.velocity;
        let level = 0.5 * full_of(&across_it);
        assert!(climbing > 0.0, "it climbs: {climbing}");
        assert!(
            (climbing - driving).abs() < 0.01 * level,
            "strafing up {climbing}, driving up {driving}"
        );
        assert!(
            climbing < 0.97 * level,
            "the pull slows it: {climbing} of {level}"
        );
        assert_eq!(across_it.heading_degrees, 90.0);
    }
}
