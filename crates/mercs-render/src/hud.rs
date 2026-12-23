//! The minimum HUD: throttle, heat, jump fuel and a damage silhouette.
//!
//! Everything it draws arrives through [`HudState`], which is **plain
//! presentation data with no simulation types in it**. ADR 0006 keeps
//! `mercs-render` from depending on `mercs-sim`, and the mapping from a
//! `MechState` belongs to the layer that owns both — which also means the HUD
//! can be exercised without a simulation at all.
//!
//! The layout is this implementation's. Nothing about the original's HUD
//! geometry is recovered, and reproducing it is a Phase 4 question about
//! authored shell resources rather than something to infer from a screenshot.
//! What is recovered is what the numbers *mean*: the heat thresholds and the
//! two boost sentinels come from the behaviour specifications, and this draws
//! them rather than inventing its own bands.

use crate::overlay::{Overlay, Rect};
use crate::raster::Framebuffer;

/// Heat levels the recovered rules react at.
///
/// From `docs/behavior/heat-and-shutdown.md`, drawn as ticks on the heat bar so
/// the gauge shows the rule rather than a decorative gradient. The bar is
/// scaled against the last of them.
pub const HEAT_THRESHOLDS: [f32; 4] = [40.0, 65.0, 80.0, 100.0];

/// One body location's remaining armour and internal structure, as fractions
/// of what the chassis was built with.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SectionState {
    /// Front and rear armour together, as a fraction of what the section
    /// was built with.
    pub armour: f32,
    /// Internal structure, as a fraction of what it was built with.
    pub internal: f32,
    /// **The section record's own figures**, which the two damage displays
    /// need and the fractions above cannot carry.
    ///
    /// The HTAL bars scale every bar by the largest section's front armour
    /// at full (`0x10060F2C`), so a bar's height says how much armour the
    /// section carries against the rest of the Mech and not merely what
    /// share of its own it has left; and the three torsos draw their rear
    /// armour as a second bar beside the front one (`0x10061495`). Both
    /// want points, not fractions. `+0x00` and `+0x04` of the record, with
    /// what each was built with.
    pub front_armour: f32,
    pub front_built: f32,
    pub rear_armour: f32,
    pub rear_built: f32,
    /// `+0x26 & 0x2000`: the section is gone. The original tests this bit
    /// rather than reading the structure to nothing, and it is what makes
    /// a section draw in the destroyed colour.
    pub destroyed: bool,
    /// **The four-bit damage appearance level**, `0` untouched and `15`
    /// stripped, exactly as `0x10021376` computes it and as the model draw
    /// consumes it.
    ///
    /// It is carried rather than derived here because the arithmetic needs
    /// the section metadata word's reference nibbles, which are the chassis
    /// record's and not this view's:
    /// `mercs_sim::damage::damage_appearance_level`. Three displays read the
    /// one number — the wireframe's overlays, the target pane's shading, and
    /// the parts of the Mech itself.
    pub damage_level: u8,
}

impl Default for SectionState {
    fn default() -> Self {
        Self {
            armour: 1.0,
            internal: 1.0,
            front_armour: 1.0,
            front_built: 1.0,
            rear_armour: 0.0,
            rear_built: 0.0,
            destroyed: false,
            damage_level: 0,
        }
    }
}

/// The eight body locations in the dispatcher's order: head, left/centre/right
/// torso, left/right arm, left/right leg.
pub const SECTIONS: usize = 8;

/// Weapon slots a Mech can carry.
///
/// **Recovered**: the firing loop walks up to fourteen slots of `0x40` bytes
/// each. The readout is sized to that rather than to whatever the current
/// chassis happens to hold, so the row does not change shape between Mechs.
pub const WEAPON_SLOTS: usize = 14;

/// One weapon slot, as the readout draws it.
///
/// **This exists because the weapon catalog is bound.** While every Mech fired
/// one representative energy weapon there was nothing to choose between and
/// nothing to show; now a Timber Wolf carries ten weapons that differ in range,
/// heat and cadence, and a player who cannot see which one is selected or
/// whether it has recycled is flying blind.
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct WeaponState {
    /// Whether the chassis carries a weapon in this slot at all.
    pub present: bool,
    /// Ready to fire, as against firing or waiting out its recycle.
    pub ready: bool,
    /// The slot the trigger is currently wired to.
    pub selected: bool,
    /// Rounds left in the bin this slot draws on, or `None` for a weapon that
    /// draws none.
    ///
    /// **`None` means "does not apply", not "empty".** A laser has no bin and an
    /// exhausted launcher has zero, and a readout showing both the same would hide
    /// the one a pilot needs to see.
    pub rounds: Option<i32>,
    /// The catalog name, NUL-padded, for the original's weapon column.
    pub name: [u8; WEAPON_NAME],
    /// The slot's fire group, which the original's column colours by.
    pub group: u8,
    /// Where the slot is in its cycle, for the column's colour.
    pub phase: WeaponPhase,
    /// **What the Enhanced HUD's weapons table reads** besides, which the
    /// recovered columns do not: the chassis's own slot this is (the
    /// columns are laid out by location, the table in the chassis's order),
    /// the band a target is offered to it in, nearest and furthest, in
    /// metres (`WeaponClass::offers_at`, which the reticle tests too), the
    /// seconds of its recycle still to run and the share of it spent, and
    /// whether a critical hit has destroyed it (`WeaponSlot::destroyed`;
    /// such a slot's phase reads `Absent` above).
    pub slot: u8,
    pub band_m: [f32; 2],
    /// Where nothing is left of its shot, metres, under the fall-off
    /// (`RULE` 160): twice the band's far edge, or where the shot dies if
    /// that is nearer. 0 where no rule has it fall off.
    pub nothing_m: f32,
    pub recycle_left_s: f32,
    pub recycle_spent: f32,
    pub destroyed: bool,
}

/// A weapon slot's cycle state as the original's column colours it
/// (`0x1006B8A0`: the slot's `+0x08`).
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum WeaponPhase {
    #[default]
    Absent,
    Ready,
    Firing,
    Recycling,
}

/// The longest weapon name the readout will draw.
///
/// The catalog's identifiers are eight bytes, so this is their bound rather than
/// a layout choice.
pub const WEAPON_NAME: usize = 8;

/// How the original relates an object to the player (`0x1002A7C1`).
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum Relation {
    Friendly,
    #[default]
    Enemy,
    Neutral,
}

/// What the heat readout's label reads, from the two bits the heat update
/// keeps (`docs/behavior/hud.md`, *The heat bar*).
///
/// **It is the overheat latch, not the shutdown.** The recovered rule is
/// `Shutdown...`/`Overridden` by `+0xE40 & 4` and `& 8` — the first of which
/// is taken the moment the heat passes the overheat threshold, six seconds
/// *before* the Mech goes. This client keyed it off the shutdown itself
/// until 2026-09-07, so the warning the label exists to give never appeared.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum HeatWarning {
    /// `Heat`: below the overheat threshold, `+0xE40 & 4` clear.
    #[default]
    None,
    /// `Shutdown...`: the overheat latch is taken and a shutdown is due.
    Imminent,
    /// `Overridden`: the pilot answered it, `+0xE40 & 8`.
    Overridden,
}

/// What kind of object a target or a contact is, which picks its art.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum TargetKind {
    #[default]
    Actor,
    Static,
    NavPoint,
}

/// Where the target's box goes on the frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TargetScreen {
    /// On screen, centred at the point, with the box's half-size in pixels.
    OnScreen { x: i32, y: i32, half: i32 },
    /// Off screen, at the edge point the original clamps to.
    OffScreen { x: i32, y: i32 },
}

/// The longest target name the readout draws.
///
/// A **marker's** bound, `mercs_sim::world::MARKER_NAME`: the loader keeps
/// `0x15` bytes of a `NAVP` name and forces a terminator past them
/// (`0x10072B4C`), which is the longest of the three families the readout
/// takes a name from. It was 16 while only an actor's name reached here.
pub const TARGET_NAME: usize = 0x15;

/// The player's target, as the readout and the box draw it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TargetState {
    pub relation: Relation,
    pub kind: TargetKind,
    /// **The readout's one line of text**, already resolved by the caller:
    /// the target's name, its per-family fallback, `Unknown`, or what an
    /// inspection swapped in for two seconds. The readout's buffer is a
    /// single `strncpy` (`0x10014991`), so there is never a second name line.
    pub name: [u8; TARGET_NAME],
    /// Distance in world units, for the readout's metres and kilometres.
    pub distance_units: f32,
    pub screen: Option<TargetScreen>,
    /// The target's eight sections for the target pane, where it is a Mech
    /// whose damage the player can see.
    pub sections: Option<[SectionState; SECTIONS]>,
    pub destroyed: bool,
    /// The `0x20` flag bit: identified, and for a navigation marker,
    /// **reached**. The target pane draws a marker by it (`0x10066249`).
    pub identified: bool,
}

/// **The target's inspection as the Enhanced cockpit's scratchpad shows
/// it**: what the readout would draw with no swap running (its name line),
/// what an inspection swaps in once the target is identified (an actor's
/// pilot, `+0x126`; a static's contents, `+0x2A`; empty where the record
/// authored none), and whether the last inspection found it out of range
/// while that swap still shows (the readout's two seconds,
/// `mercs_sim::mission_runtime::InspectionReadout`). Presentation only.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Inspection {
    pub name: [u8; TARGET_NAME],
    pub contents: [u8; TARGET_NAME],
    pub out_of_range: bool,
}

/// **The lock-on flourish: three rectangles that spin and shrink onto a new
/// target**, recovered from `0x10033783`.
///
/// # What the module does, and the thing to know first
///
/// `0x10033783` keeps three ten-dword records — the current rectangle at
/// `0x10099EF0`, the one it held last tick at `0x10099F18`, and the tick before
/// at `0x10099F40` — and each tick copies the chain along by one, so the three
/// are the same rectangle at three ages. It then spins them and calls a draw
/// with each: the newest and the middle by **15** degrees a tick
/// (`add eax, 0xF` against `idiv 0x168`), the oldest by **30**
/// (`add eax, 0x1E`). The newest also shrinks, its width and height each
/// reduced by `base * [0x100A6644] >> 16`, and the whole animation runs while
/// that height is still above zero.
///
/// A target change is what seeds it: `0x10033790` compares the handle it is
/// given against `[0x10099F14]` and, when they differ, loads the rectangle from
/// `[0x1025F058]` and `[0x1025F05C]` and sets the running flag. Those two are
/// **BSS** — written at video initialisation, not compiled in — which is what
/// the HUD note means by *shrunk from the screen*: the rectangle starts at the
/// display's own size and closes onto the target.
///
/// # **The draw is a stub in this build, and that is the awkward part**
///
/// `0x10033779`, the function all three calls reach, is six instructions:
/// `push ebp; mov ebp, esp; sub esp, 8; mov esp, ebp; pop ebp; ret`. It takes
/// the rectangle and does nothing with it. So Mercenaries Titanium computes
/// this animation every frame and **draws none of it**.
///
/// The owner reported the flourish as *present in the original game*, and he is
/// the authority on what he has seen; the reference build is the one that
/// cannot be showing it to him. The likeliest reading is that the draw was live
/// in an earlier release and stubbed for this one, which is a thing that
/// happens to an effect late in a port.
///
/// So: **the geometry here is recovered and the pixels are this project's.**
/// Every number — three records, the fifteen and the thirty, the shrink, the
/// seed from the screen, the run-while-positive gate — is out of
/// `0x10033783`. What no binary can supply is what the rectangles looked like,
/// because the function that would have said is empty.
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct LockOn {
    /// The three rectangles, newest first. `None` where the chain has not
    /// filled yet, which is the first two ticks of a flourish.
    pub rings: [Option<LockOnRing>; LOCK_ON_RINGS],
}

/// One rectangle of [`LockOn`], in the module's own terms.
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct LockOnRing {
    /// Where it is centred, in frame pixels: the record's `+0x00` and `+0x04`,
    /// which the module refreshes from the target's projection every tick.
    pub centre: (i32, i32),
    /// Half-width and half-height: `+0x08` and `+0x0C`.
    pub half: (i32, i32),
    /// Its spin, in degrees: `+0x14`.
    pub angle: f32,
}

/// How many rectangles the module keeps. Three, and the count is structural:
/// the copy chain is two `rep movsd` of ten dwords each.
pub const LOCK_ON_RINGS: usize = 3;

/// The spin a tick adds to the newest two rectangles, in degrees.
pub const LOCK_ON_SPIN_DEGREES: f32 = 15.0;

/// The spin a tick adds to the oldest, in degrees. Twice the others, which is
/// what separates the three as they close.
pub const LOCK_ON_TRAIL_SPIN_DEGREES: f32 = 30.0;

/// How long a flourish takes, in seconds.
///
/// **Not recovered.** The module's rate is `base * [0x100A6644] >> 16` a tick
/// against a BSS scale written at run time, so the shrink's speed is not in the
/// image. This is the duration chosen instead, and it is a presentation choice
/// on an effect whose draw the module does not have.
pub const LOCK_ON_SECONDS: f32 = 0.42;

impl LockOn {
    /// Seed a flourish on a new target, as `0x1003379B` does: the rectangle
    /// starts at the frame's own size, unspun, and closes from there.
    #[must_use]
    pub fn opened(frame: (u32, u32)) -> Self {
        let ring = LockOnRing {
            centre: (frame.0 as i32 / 2, frame.1 as i32 / 2),
            half: (frame.0 as i32, frame.1 as i32),
            angle: 0.0,
        };
        Self {
            rings: [Some(ring), None, None],
        }
    }

    /// Whether anything is still running, which is the module's
    /// *height above zero* gate.
    #[must_use]
    pub fn running(&self) -> bool {
        self.rings.iter().flatten().any(|ring| ring.half.1 > 0)
    }

    /// One tick: copy the chain along, spin each rectangle, shrink the newest,
    /// and put the newest back on the target.
    ///
    /// `closing` is how much of the flourish this tick spends, `0..=1` of the
    /// whole; the module's own rate is not in the image, so the caller sets it
    /// from [`LOCK_ON_SECONDS`].
    pub fn advance(&mut self, centre: (i32, i32), closing: f32, frame: (u32, u32)) {
        // The copy chain, oldest first so nothing is overwritten before it
        // moves. `rep movsd` twice, in the module.
        self.rings[2] = self.rings[1];
        self.rings[1] = self.rings[0];

        let spins = [
            LOCK_ON_SPIN_DEGREES,
            LOCK_ON_SPIN_DEGREES,
            LOCK_ON_TRAIL_SPIN_DEGREES,
        ];
        for (ring, spin) in self.rings.iter_mut().zip(spins) {
            if let Some(ring) = ring {
                ring.angle = (ring.angle + spin) % 360.0;
            }
        }

        let Some(newest) = self.rings[0].as_mut() else {
            return;
        };
        let step = (
            (frame.0 as f32 * closing) as i32,
            (frame.1 as f32 * closing) as i32,
        );
        newest.half.0 = (newest.half.0 - step.0).max(0);
        newest.half.1 = (newest.half.1 - step.1).max(0);
        // **The centre follows the target**, which is the module refreshing
        // `+0x00` and `+0x04` from the projection every tick: the rectangle
        // closes *onto* a moving Mech rather than onto where it was.
        newest.centre = centre;
        if newest.half.1 <= 0 {
            self.rings[0] = None;
        }
    }
}

/// Which reticle the original draws (`0x100333E1`).
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum ReticleKind {
    /// The selected weapon is not ready: `RCLINOP`.
    Inoperative,
    /// A direct-fire weapon with nothing in its band: `RETICLE`.
    #[default]
    Plain,
    /// A direct-fire weapon on a target in its band: `RCLTGT`.
    Target,
    /// A class-3 weapon with nothing in its band: `RCLNOLK`.
    MissilePlain,
    /// A class-3 weapon on a target in its band: `RCLLOCK`.
    MissileLock,
    /// A lock weapon with the group lock: `RCLGLOC`.
    GroupLock,
    /// A lock weapon with the partial lock: `RCLPLOC`.
    PartialLock,
    /// A lock weapon with no lock: `RCLNOLK`.
    NoLock,
}

/// One radar contact, in the player's own frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Contact {
    /// World units to the player's right.
    pub east: f32,
    /// World units ahead of the player.
    pub north: f32,
    pub relation: Relation,
    pub is_target: bool,
    pub kind: TargetKind,
    /// **Which way it faces**, degrees clockwise from the radar's up (the
    /// player's own facing, or north on the map), for the Enhanced HUD's
    /// turned marks; `None` for a static. The recovered HUD does not read
    /// it.
    pub facing_degrees: Option<f32>,
    /// **Which contact it is**: its target handle's raw value (an actor's,
    /// or a structure's slot's), steady while it lives, so the Enhanced
    /// HUD can tell a contact newly on the radar (its detection ring). The
    /// recovered HUD does not read it.
    pub id: u16,
}

/// How many nav points the Enhanced HUD marks.
pub const NAV_POINTS: usize = 16;

/// How many incoming missiles the Enhanced HUD marks.
pub const INCOMING: usize = 8;

/// **A missile coming at the player** (E7; one that targets him, ADR
/// 0119), for the Enhanced HUD's warning: where it is in the legs' frame,
/// as a [`Contact`] is, and how far off in world units, in three
/// dimensions. The recovered HUD does not read it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Incoming {
    pub east: f32,
    pub north: f32,
    pub distance: f32,
}

/// **A nav point, for the Enhanced HUD's compass and radar**: where it
/// stands in the radar's frame (as [`Contact`]), its authored name (*Nav
/// Alpha*), whether it has been reached (the marker's `0x20`), and whether
/// it is the target. These are the player's own, the markers its group
/// owns; the recovered radar draws its own list, [`RadarNav`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NavMark {
    pub east: f32,
    pub north: f32,
    pub name: [u8; TARGET_NAME],
    pub reached: bool,
    pub is_target: bool,
}

/// How many nav points the recovered radar can draw: every slot of the
/// marker table (`mercs_sim::sensors::MARKER_TABLE_CAPACITY`), which its
/// marker loop walks to the live count (`0x100504B4`).
pub const RADAR_NAV_POINTS: usize = 128;

/// **A nav point on the recovered radar**: where it stands in the radar's
/// frame, as a [`Contact`] does, and whether it has been reached (the
/// marker's `0x20`, which picks its shape). The radar's marker loop
/// (`0x100504B4`) draws every one of [`HudState::radar_nav_points`], and its
/// target draw (`0x10050131`, the marker arm) the held one,
/// [`HudState::radar_nav_target`]. See `docs/behavior/hud.md`, *The radar*.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RadarNav {
    /// World units to the player's right.
    pub east: f32,
    /// World units ahead of the player.
    pub north: f32,
    pub reached: bool,
}

/// How many contacts the radar can draw: every slot of the actor table (60)
/// and of the static table (254), which is what the radar pass walks
/// (`0x1004FF5A`). The original draws every eligible one; so does this.
pub const CONTACTS: usize = 60 + 254;

/// How many multi-function panes the HUD has.
pub const PANE_COUNT: usize = 7;

/// The panes' opening modes, as the constructor gives them and `MFDS_RESET`
/// (`0x1003E67B`) restores them: the wireframe, the target pane, the speed,
/// the altitude, nothing, the heat dial and `dH/dT`, for the elements
/// [`crate::hud_original::PANES`] lists in that order.
pub const PANE_OPENING_MODES: [u8; PANE_COUNT] = [1, 8, 9, 10, 0, 12, 13];

/// How many content modes a pane cycles through: `0x1003E654` steps the
/// mode and wraps it at 14.
pub const PANE_MODE_COUNT: u8 = 14;

/// The player's Mech's lifecycle state, which picks the draw set
/// (`0x1001799E`): see `docs/behavior/hud.md`, *The start-up and shutdown
/// sets*.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum Lifecycle {
    /// State 1: the start-up set.
    Starting,
    #[default]
    Running,
    /// Every state but 1, 2, 4 and 5 — off, shutting down, self-destructing:
    /// the shutdown set.
    Shutdown,
    /// States 4 and 5, which draw nothing but the tracking text.
    Dead,
}

/// **Element 20's line at the ending's viewpoint hold** (`0x10068F04`,
/// phase `[0x100A70B4] = 1`): `Tracking: %s %s`, the tracked actor's name
/// and `(dead)` when its flags carry `6`, in 14 for a friend and 11 for
/// anything else (`0x1002A7C1`). See `docs/behavior/hud.md`, *Element 20*.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TrackingLine {
    pub name: [u8; TARGET_NAME],
    pub dead: bool,
    pub relation: Relation,
}

/// How the start-up or shutdown set draws the radar or a pane this frame,
/// as the client's transitions decide it (`mercs_app::hud_transitions`).
/// The running set ignores it.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum ElementDraw {
    /// As the running set draws it.
    #[default]
    Normal,
    /// Into this rectangle instead of its own: a transition's.
    At(crate::overlay::Rect),
    /// Not at all.
    Hidden,
}

/// How many lines the message bar holds: the two slots of `0x1009C668`, the
/// top of the frame and the bottom.
pub const MESSAGE_LINES: usize = 2;
/// Bytes a message-bar line keeps, the module's own `strncpy` length.
pub const MESSAGE_BYTES: usize = 0xFF;

/// The message bar's two lines, top first.
///
/// Empty is a line the bar is not showing. See `mercs_sim::message_bar`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MessageLines {
    pub lines: [[u8; MESSAGE_BYTES]; MESSAGE_LINES],
    pub shown: [bool; MESSAGE_LINES],
}

impl Default for MessageLines {
    fn default() -> Self {
        Self {
            lines: [[0; MESSAGE_BYTES]; MESSAGE_LINES],
            shown: [false; MESSAGE_LINES],
        }
    }
}

impl MessageLines {
    /// Put a line on a slot, truncated to the buffer.
    pub fn set(&mut self, slot: usize, text: &str) {
        let Some(line) = self.lines.get_mut(slot) else {
            return;
        };
        *line = [0; MESSAGE_BYTES];
        for (byte, source) in line.iter_mut().zip(text.bytes()) {
            *byte = source;
        }
        self.shown[slot] = true;
    }

    /// A slot's text, or `None` when the bar is not showing it.
    #[must_use]
    pub fn line(&self, slot: usize) -> Option<&[u8; MESSAGE_BYTES]> {
        self.shown
            .get(slot)
            .copied()
            .unwrap_or(false)
            .then(|| &self.lines[slot])
    }
}

/// Lines of the objectives pane.
pub const OBJECTIVE_LINES: usize = 24;
/// Bytes per objectives line.
pub const OBJECTIVE_LINE: usize = 128;

/// Rows the Command Computer can show at once: six entries, and the two the
/// point submenus add above them.
pub const COMMAND_ROWS: usize = 8;

/// One line of the Command Computer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CommandRow {
    /// The number that picks it, or `0` for a line that is only a readout.
    pub key: u8,
    /// The left column — the authored label.
    pub label: &'static str,
    /// The right column: a point's current order at the root, its status
    /// inside its own submenu, and nothing on an order line.
    pub detail: &'static str,
    /// A greyed row: a point nobody stands in, which the module labels
    /// `NOT AVAILABLE`.
    pub available: bool,
}

/// **The Command Computer**, as the frame should draw it.
///
/// The labels are the module's own (`mercs_sim::command_computer`); which rows
/// are present is the client's menu state. `None` on [`HudState`] means the
/// menu is closed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CommandComputer {
    /// `COMMAND COMPUTER`, or `COMMAND POINT n` inside a submenu.
    pub title: &'static str,
    pub rows: [Option<CommandRow>; COMMAND_ROWS],
    /// `(Esc to exit)`, the authored footer.
    pub footer: &'static str,
    /// The row a game controller has chosen, an index into `rows`, drawn in
    /// reverse. `None` while the menu is worked from the keyboard, which
    /// picks by number and draws no choice, as the original's does not.
    pub highlighted: Option<usize>,
}

/// **How many lancemates the Enhanced HUD lists**: formation slots 1 to 4,
/// the menu's Points 2 to 5 (`mercs_sim::command_computer`).
pub const LANCEMATES: usize = 4;
/// The longest chassis or pilot name a lancemate's row keeps.
pub const LANCE_NAME: usize = 16;

/// The order a lancemate was last given, as its row reads it: the menu's
/// orders but Engage at Will, which is a standing permission and has its
/// own flag.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum LanceOrder {
    #[default]
    None,
    Attack,
    Formation,
    Defend,
    Disengage,
    Shutdown,
}

/// **One lancemate, for the Enhanced HUD's lance list**: its point number
/// (its key is `CTRL+F` and that, the shipped `GAMEKEY.MAP`'s), chassis
/// and pilot, its health (each section's armour and structure against
/// what it was built with, averaged, a lost section nothing), its order,
/// whether it engages at will, and whether it is destroyed.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Lancemate {
    pub point: u8,
    pub chassis: [u8; LANCE_NAME],
    pub pilot: [u8; LANCE_NAME],
    pub health: f32,
    pub order: LanceOrder,
    pub engage_at_will: bool,
    pub destroyed: bool,
}

/// How many objectives the Enhanced HUD lists.
pub const OBJECTIVE_ROWS: usize = 8;

/// An objective's state, the mission's own five.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum ObjectiveStatus {
    #[default]
    NotStarted,
    InProgress,
    Complete,
    Failed,
    OutOfTime,
}

/// **One objective, for the Enhanced HUD's list**: its authored line,
/// whether it is required (primary) or optional (secondary), and its state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Objective {
    pub text: [u8; OBJECTIVE_LINE],
    pub primary: bool,
    pub status: ObjectiveStatus,
    /// **How many of the things it asks to be identified are** (kind `0x8`
    /// or `0x20`, or the identifications that complete it by a control), of
    /// how many: the list's line carries it while the objective is open.
    pub identify: Option<IdentifyCount>,
}

/// How many things of the player's identification objectives the Enhanced
/// HUD marks at once (the largest census count is well under it).
pub const IDENTIFY_MARKS: usize = 24;

/// **One thing an identification objective names**, for the Enhanced HUD's
/// mark: its target handle's raw value (a [`Contact::id`]), whether the
/// objective's own question, *has the player's group identified it?*, now
/// answers yes, and the count of the objective it belongs to. Presentation
/// only: it reads what the simulation holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IdentifyMark {
    pub id: u16,
    pub identified: bool,
    pub count: IdentifyCount,
}

/// **How many of an identification objective's things are identified**, of
/// how many there are.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IdentifyCount {
    pub done: u8,
    pub total: u8,
}

/// The objectives pane's lines.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ObjectiveText {
    pub lines: [[u8; OBJECTIVE_LINE]; OBJECTIVE_LINES],
    pub count: u8,
}

impl Default for ObjectiveText {
    fn default() -> Self {
        Self {
            lines: [[0; OBJECTIVE_LINE]; OBJECTIVE_LINES],
            count: 0,
        }
    }
}

impl ObjectiveText {
    /// Add a logical line, bounded by the presentation buffer capacity.
    pub fn push(&mut self, text: &str) {
        let index = usize::from(self.count);
        if index >= OBJECTIVE_LINES {
            return;
        }
        for (slot, byte) in self.lines[index].iter_mut().zip(text.bytes()) {
            *slot = byte;
        }
        self.count += 1;
    }
}

/// **Classic's speed needle** (`0x10029B8A`–`0x10029C90`): the pilot's
/// throttle lever, which the recovered speed gauge reads, and the needle as
/// eased toward it (`0x100256B5`; `hud_original::NeedleEase`).
///
/// **Not [`HudState::throttle`]**, which is the drive ramp's: the lever
/// times the legs' impairment, approached by a forty-fifth of the gap a
/// tick. The Enhanced HUD, the cockpit's instruments and the minimum HUD
/// read that one; only the recovered gauge reads this (round fifteen, the
/// owner: "from the lever, as the original"). See `docs/behavior/hud.md`,
/// *The speed and jets gauges*.
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct SpeedNeedle {
    /// The pilot's throttle lever, `0..=1` of full scale: the original's
    /// command block `+0x08` over its `1/64`, the field the throttle keys
    /// write before the drive ramp reads it (here the step's input
    /// throttle, before the impairment).
    pub lever: f32,
    /// The command block's `+0x30`, `REVERSE_DIRECTION`: the pilot's
    /// reverse, which halves the needle and turns it downward.
    pub reverse: bool,
    /// The needle as eased, a signed share of the gauge's height, toward
    /// [`Self::target`].
    pub eased: f32,
    /// **Whether the ease last moved it up.** The original eases in 16.16
    /// with a shift that rounds down, so it stops one unit short of a target
    /// above it and lands exactly on one below: a needle risen to its lever
    /// draws one row less than one fallen to it.
    pub rising: bool,
}

impl SpeedNeedle {
    /// The needle at rest on the lever, no ease outstanding, as one fallen
    /// to it: a test case's, or a HUD built once.
    #[must_use]
    pub fn settled(lever: f32, reverse: bool) -> Self {
        let mut needle = Self {
            lever,
            reverse,
            ..Self::default()
        };
        needle.eased = needle.target();
        needle
    }

    /// Where the ease takes it, as a share of the gauge's height: the lever
    /// forward, half of it downward in reverse (`0x10029BB1`–`0x10029BC3`).
    #[must_use]
    pub fn target(self) -> f32 {
        let lever = self.lever.clamp(0.0, 1.0);
        if self.reverse { -lever / 2.0 } else { lever }
    }
}

/// Everything the HUD draws, as plain values.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HudState {
    /// Signed throttle in `-1..=1`; negative is reverse.
    ///
    /// The drive ramp's, which the Enhanced HUD, the cockpit and the minimum
    /// HUD read; the recovered speed gauge reads [`Self::speed_needle`].
    pub throttle: f32,
    /// **Classic's speed needle**: the pilot's lever and its ease.
    pub speed_needle: SpeedNeedle,
    /// Heat in the simulation's own units, not a fraction.
    pub heat: f32,
    /// What the heat readout's label says instead of `Heat`.
    pub heat_warning: HeatWarning,
    /// Remaining boost charge in `0..=1`, or `None` for a chassis that has
    /// none.
    ///
    /// `None` rather than zero, because the two non-operational sentinels mean
    /// *no jump capability at all* and a zero bar would read as a chassis that
    /// has jets and has spent them.
    pub jump_fuel: Option<f32>,
    pub sections: [SectionState; SECTIONS],
    /// One entry per weapon slot, in the chassis's own order.
    pub weapons: [WeaponState; WEAPON_SLOTS],
    /// **Each weapon group's fire mode** under `RULE` 135 (Enhanced's
    /// column, ADR 0267): `true` a group in group fire, `false` in chain
    /// fire, group 1 first; `None` under every other rule, where one toggle
    /// is the whole Mech's and the Enhanced HUD's group squares draw as
    /// before.
    pub group_fire_by_group: Option<[bool; 5]>,
    /// **Each weapon's groups under `RULE` 142** (tester feedback item 29,
    /// ADR 0282), a bit a group, by the chassis's slot
    /// ([`WeaponState::slot`]): the Enhanced HUD's GROUP column lights every
    /// group a weapon is in. `None` under every other rule, where a weapon is
    /// in its [`WeaponState::group`] alone.
    pub weapon_groups: Option<[u8; WEAPON_SLOTS]>,
    /// **The grid cursor's cell under `RULE` 142**: the chassis slot of its
    /// row and its group from zero, which the GROUP column rings. `None`
    /// before the cursor has a row, and under every other rule.
    pub group_cell: Option<(u8, u8)>,
    /// The selected weapon's catalog name, NUL-padded and blank where none is
    /// selected.
    ///
    /// A fixed buffer rather than a `String`, so `HudState` stays `Copy` and the
    /// render layer keeps its freedom from allocation.
    pub selected_name: [u8; WEAPON_NAME],
    /// Where the torso's aim projects on the frame, in pixels, or `None`
    /// when it points behind the camera. The reticle is drawn there.
    ///
    /// **The aim, not a convergence point.** The original fires every muzzle
    /// of a Mech along one torso direction — the aim node's pitch under the
    /// movement object's yaw — so shots do not meet at a point; at range the
    /// muzzle offsets are small next to a Mech, and the reticle is where the
    /// centre line of that parallel fire points. In the cockpit the camera
    /// looks along the same direction and the reticle sits at the centre.
    pub reticle: Option<(i32, i32)>,
    /// **The lead marker's pixel** (the Enhanced HUD's; `mercs_sim::lead`):
    /// where the selected weapon's shot meets the target, while it is ready,
    /// unguided and the target an actor on the move. The original drew one
    /// only under a cheat code.
    pub lead: Option<(i32, i32)>,
    /// The lock-on flourish, where one is running. See [`LockOn`].
    pub lock_on: LockOn,
    /// **How far the missile lock's dwell has run**, `0..=1`, 1 with the
    /// lock made and 0 with no dwell live (`mercs_sim::target_lock`), for
    /// the Enhanced HUD's lock drawing itself; the recovered HUD reads only
    /// [`Self::reticle_kind`].
    pub lock_progress: f32,
    /// **Seconds until the heat shuts the Mech down**, while the overheat
    /// latch is held and not overridden: the latch's stamp plus its gate
    /// (`mercs_sim::heat::SHUTDOWN_GATE_TICKS`), for the Enhanced HUD's
    /// countdown. The recovered HUD shows only the warning.
    pub shutdown_in_s: Option<f32>,
    /// Where the player's own projectiles in flight project on the frame,
    /// in pixels, for the first [`SHOT_MARKS`] of them; `None` past the last.
    /// Each is drawn as a small cross, so a flight shows a shot's miss
    /// against the reticle in pixels and which way it goes. **An
    /// instrument, not the original's HUD**: a caller that wants the plain
    /// picture leaves them empty.
    pub shot_marks: [Option<(i32, i32)>; SHOT_MARKS],
    /// The legs' heading, **rising to the pilot's left** as this client's
    /// headings do. The compass strip turns with the torso, this plus
    /// [`Self::torso_twist_degrees`], and reads it as a bearing, which rises
    /// to the right: the negative. The radar's map cone reads it alone.
    pub heading_degrees: f32,
    /// The torso's pan off the legs, positive to the left: on the compass's
    /// bearing strip the legs lie this far to the right of the torso, where
    /// its band and markers point; the radar cone reads it too.
    pub torso_twist_degrees: f32,
    /// The torso's tilt, for the compass's pitch arrows.
    pub pitch_degrees: f32,
    /// The speed readout, already converted to the original's `kph`.
    pub speed_kph: i32,
    /// **The chassis's top speed** on the same readout, at full throttle
    /// under the mission's gravity, for the Enhanced HUD's speed scale; 0
    /// where no chassis is known. The recovered HUD does not read it.
    pub top_speed_kph: i32,
    /// Whether the signed chassis speed is negative, which colours the
    /// readout.
    pub reverse: bool,
    /// The altitude readout in the original's metres.
    pub altitude_m: f32,
    /// Heat change per tick, for `dH/dT`.
    pub heat_rate: f32,
    /// **Heat sinks lost to critical hits**: the chassis's authored cooling
    /// less what its dissipation gives now, whole; 0 with its cooling whole.
    /// A heat-sink critical is the only thing that lowers the dissipation
    /// (`MissionRuntime::critical_hit`). Presentation: the Enhanced HUD's
    /// warning; the recovered HUD reads none of it.
    pub heat_sinks_lost: i32,
    /// **The share of its dissipation the water it stands in adds** (item
    /// 11, `mercs_sim::water_cooling`), 0 out of the water: the Enhanced
    /// HUD's cooling cue; the recovered HUD reads none of it.
    pub water_cooling: f32,
    /// `MASC` while it is engaged (`[0x100AD350]`, `0x10069897`).
    pub masc: bool,
    /// Whether the Mech has a MASC that works, engaged or not (`RULE` 147):
    /// the cockpit pages' and the touch controls'; the recovered HUD reads
    /// only [`Self::masc`].
    pub masc_fitted: bool,
    /// Whether it had one and lost it to damage, under the rule by which it
    /// can (`RULE` 148).
    pub masc_lost: bool,
    /// **The MASC's gauge** (`RULE` 148), `0..=1`; zero under the original's
    /// rule, which has none. The Enhanced HUD draws it while it is above
    /// zero.
    pub masc_charge: f32,
    /// Whether the gauge is at the threshold or over it, where an active
    /// MASC damages the legs.
    pub masc_over: bool,
    pub autopilot: bool,
    /// **The kills line** (element 29, `Kills: %i`, `0x10069512`, network
    /// games only, `[0x100AD338]`): the player's own count, as the server's
    /// score says it; `None` in single player, where nothing draws it.
    pub kills: Option<i32>,
    pub lifecycle: Lifecycle,
    pub reticle_kind: ReticleKind,
    pub target: Option<TargetState>,
    /// **What inspecting the target has found**, for the Enhanced cockpit's
    /// scratchpad (see [`Inspection`]); with the target, none without one.
    /// The recovered HUD reads none of it: its readout's two-second swap is
    /// already in [`TargetState::name`].
    pub inspection: Option<Inspection>,
    pub contacts: [Option<Contact>; CONTACTS],
    /// **The AI actor holding a missile lock on the player**, the nearest
    /// where several do (E7), in the legs' frame as a [`Contact`] is: the
    /// Enhanced HUD's LOCKED ON. The original says so once, as the lock is
    /// made (`ENEMYFIR`); the recovered HUD reads none of it.
    pub locked_on: Option<[f32; 2]>,
    /// **Missiles coming at the player**, nearest first (E7; see
    /// [`Incoming`]): a live missile of another team's, within 50,000 units
    /// and closing (the test the original's AI reads, `0x1000CC95`), that
    /// **targets him** (ADR 0119): steered at him, or steering at nothing
    /// on a path that passes through his hit sphere. A missile steered at
    /// anyone else is not his. The recovered HUD reads none of it; the
    /// Enhanced HUD, the VR HUD and the remade cockpits' pages do, under
    /// either preset.
    pub incoming: [Option<Incoming>; INCOMING],
    /// The player's nav points, for the Enhanced HUD (see [`NavMark`]).
    pub nav_points: [Option<NavMark>; NAV_POINTS],
    /// **The nav points the recovered radar draws** (`0x100504B4`): every
    /// marker in use that the player's group owns (`+0xC` against
    /// `[0x10090698]`) and that is not an actor's temporary one (the flag
    /// word's bit 0), in the marker table's order. See [`RadarNav`]. **Empty
    /// under the Enhanced HUD** (the client's `hud_original`), which marks
    /// nav points its own way, its map included.
    pub radar_nav_points: [Option<RadarNav>; RADAR_NAV_POINTS],
    /// **The held nav point**, for the recovered radar's target draw
    /// (`0x10050131`'s marker arm): the marker the player targets, `None`
    /// while he holds no marker, and under the Enhanced HUD. See [`RadarNav`].
    pub radar_nav_target: Option<RadarNav>,
    /// The radar's range in world units across its pane.
    pub radar_range: f32,
    /// The radar mode: 0 off, 1 small, 2 large, 4 the full-screen map.
    pub radar_mode: u8,
    /// Whether the frame already carries the world's plan in the radar's
    /// pane, so the radar draws its cone and blips over it rather than
    /// over a fill. The client renders the plan before the HUD; see
    /// `docs/behavior/hud.md`, *The radar*.
    pub radar_pane_rendered: bool,
    /// Each of the seven panes' content mode (`+0x30`), in
    /// [`crate::hud_original::PANES`] order: the opening modes until a key
    /// cycles or toggles one. Modes 3 to 7 are the camera views and the
    /// map, which the client renders into the pane before the HUD draws;
    /// see `docs/behavior/hud.md`, *The panes*.
    pub pane_modes: [u8; PANE_COUNT],
    /// **Which panes sensor damage blanks this frame**, in
    /// [`crate::hud_original::PANES`] order: the pane shows the blank's
    /// static and not its content. See `docs/behavior/hud.md`, *The element
    /// state*; the client decides it from the element states and the blink.
    pub pane_blanked: [bool; PANE_COUNT],
    /// **Which frame of the blank's static a blanked pane shows**: the image
    /// table's entry 0, `SNOWCLR`, at `(now − start) / 18` modulo its ten
    /// frames, the start being the first blank drawn in the mission, one for
    /// every pane. See `docs/behavior/hud.md`, *What a blank pane shows*.
    pub snow_frame: usize,
    /// **The radar's draw this frame**, where a transition moves it: the
    /// start-up's and the shutdown's (*The start-up and shutdown sets*) and
    /// the damaged map's static (*The map's damaged draw*). Unlike the other
    /// two below it is read in every set, because the map's static runs
    /// while the Mech runs.
    pub radar_draw: ElementDraw,
    /// Each pane's draw under the start-up and shutdown sets, in
    /// [`crate::hud_original::PANES`] order.
    pub pane_draws: [ElementDraw; PANE_COUNT],
    /// Which weapon slots the start-up set labels: a slot's name alone,
    /// once the mission clock passes its element's period (`0x1006BAE9`).
    pub weapon_labels: [bool; WEAPON_SLOTS],
    /// Element 20's tracking line, while the ending's viewpoint hold is up.
    pub tracking: Option<TrackingLine>,
    /// **The HUD flag**, `[0x10099F98]`: off, the HUD pass does not run and
    /// only what the frame's end draws — the message bar, the Command
    /// Computer — is left. The damaged map's static frames switch it off
    /// (`0x100513A7`).
    pub hud_on: bool,
    /// **Targeting**, `[0x10099F9C]`: the reticle and the lead marker. The
    /// map saves it and switches it off while it is up (`0x1004F6D6`).
    pub targeting: bool,
    /// **The target box**, `[0x10099FA0]`, likewise off under the map
    /// (`0x1004F6EC`).
    pub target_box: bool,
    /// Whether the frame already carries the target's rendered picture in
    /// the target pane (mode 8), as the original draws it on an
    /// accelerated device: the target alone on black from a camera three
    /// chassis extents away along the bearing. The HUD then outlines the
    /// pane rather than drawing the software path's wireframe.
    pub target_pane_rendered: bool,
    /// The objectives pane, when it is shown.
    pub objectives: Option<ObjectiveText>,
    /// **The Enhanced HUD's lance and objectives**, always carried (the
    /// recovered pane's text above only while it is toggled up): the
    /// lancemates by point, the visible described objectives in the
    /// mission's order, and the mission's clock and its deadline, seconds.
    pub lance: [Option<Lancemate>; LANCEMATES],
    /// The player's own chassis, for the lance list's first row (the
    /// reference lists the player first, without a key).
    pub player_chassis: [u8; LANCE_NAME],
    pub objective_rows: [Option<Objective>; OBJECTIVE_ROWS],
    /// **The Enhanced HUD's mark for what an identification objective
    /// names** (ADR 0250): each such thing of the player's star by its
    /// handle, with whether it is identified; empty with
    /// `MERCS_IDENTIFY_MARK=off` and where the star has none. The recovered
    /// HUD reads none of it.
    pub identify_marks: [Option<IdentifyMark>; IDENTIFY_MARKS],
    /// The held target's mark, where it is one of those things.
    pub identify_held: Option<IdentifyMark>,
    pub mission_seconds: i32,
    pub deadline_seconds: Option<i32>,
    /// **The Command Computer**, when it is open. Drawn over everything, like
    /// the message bar, because it is a panel rather than a HUD element.
    pub command_computer: Option<CommandComputer>,
    /// The message bar's two lines, which are **not** part of any draw set:
    /// the module draws them from `0x1001C1C8`, outside the HUD pass, so a
    /// dead or powered-down Mech still shows them.
    pub messages: MessageLines,
    /// The weapon columns' display toggle.
    pub show_weapons: bool,
    /// **The Enhanced HUD draws over this one** (E8): the recovered pass
    /// leaves out every element the Enhanced HUD replaces (the weapon
    /// columns, the panes and their bars, the compass, the reticle and the
    /// lock-on flourish, the target box, the target readout, whose
    /// inspection swap the Enhanced target box writes from
    /// [`TargetState::name`], the radar's pane, MASC) and keeps the rest (the
    /// Command Computer, the objectives pane, AUTOPILOT, the full-screen map; the client empties the message bar's lines under the
    /// Enhanced HUD before they get here). `false`, the original's HUD whole,
    /// wherever the Enhanced HUD is off.
    pub enhanced: bool,
}

/// How many of the player's live projectiles the HUD marks; a machine gun's
/// burst is longer, and the oldest are the ones furthest out.
pub const SHOT_MARKS: usize = 16;

impl Default for HudState {
    fn default() -> Self {
        Self {
            throttle: 0.0,
            speed_needle: SpeedNeedle::default(),
            command_computer: None,
            heat: 0.0,
            heat_warning: HeatWarning::None,
            jump_fuel: None,
            sections: [SectionState::default(); SECTIONS],
            weapons: [WeaponState::default(); WEAPON_SLOTS],
            group_fire_by_group: None,
            weapon_groups: None,
            group_cell: None,
            selected_name: [0; WEAPON_NAME],
            reticle: None,
            lead: None,
            lock_on: LockOn::default(),
            lock_progress: 0.0,
            shutdown_in_s: None,
            shot_marks: [None; SHOT_MARKS],
            heading_degrees: 0.0,
            torso_twist_degrees: 0.0,
            pitch_degrees: 0.0,
            speed_kph: 0,
            top_speed_kph: 0,
            reverse: false,
            altitude_m: 0.0,
            heat_rate: 0.0,
            heat_sinks_lost: 0,
            water_cooling: 0.0,
            masc: false,
            masc_fitted: false,
            masc_lost: false,
            masc_charge: 0.0,
            masc_over: false,
            autopilot: false,
            kills: None,
            lifecycle: Lifecycle::Running,
            reticle_kind: ReticleKind::Plain,
            target: None,
            inspection: None,
            contacts: [None; CONTACTS],
            locked_on: None,
            incoming: [None; INCOMING],
            nav_points: [None; NAV_POINTS],
            radar_nav_points: [None; RADAR_NAV_POINTS],
            radar_nav_target: None,
            radar_range: 200_000.0,
            radar_mode: 1,
            radar_pane_rendered: false,
            pane_modes: PANE_OPENING_MODES,
            pane_blanked: [false; PANE_COUNT],
            snow_frame: 0,
            radar_draw: ElementDraw::Normal,
            pane_draws: [ElementDraw::Normal; PANE_COUNT],
            weapon_labels: [false; WEAPON_SLOTS],
            tracking: None,
            hud_on: true,
            targeting: true,
            target_box: true,
            target_pane_rendered: false,
            objectives: None,
            lance: [None; LANCEMATES],
            player_chassis: [0; LANCE_NAME],
            objective_rows: [None; OBJECTIVE_ROWS],
            identify_marks: [None; IDENTIFY_MARKS],
            identify_held: None,
            mission_seconds: 0,
            deadline_seconds: None,
            messages: MessageLines::default(),
            show_weapons: true,
            enhanced: false,
        }
    }
}

const FRAME: [u8; 4] = [120, 200, 150, 190];
const LABEL: [u8; 4] = [150, 225, 175, 230];
const BACKING: [u8; 4] = [10, 20, 16, 130];
const NOMINAL: [u8; 4] = [90, 210, 130, 230];
const CAUTION: [u8; 4] = [230, 190, 70, 230];
const CRITICAL: [u8; 4] = [230, 80, 60, 235];
const ABSENT: [u8; 4] = [70, 80, 78, 200];

/// Draw the HUD over a finished frame.
///
/// Laid out relative to the frame's size so the same call works at any
/// resolution; the scale is derived from the height rather than fixed.
pub fn draw(target: &mut Framebuffer, state: &HudState) {
    let width = target.width as i32;
    let height = target.height as i32;
    let scale = (height / 240).max(1);
    let margin = 8 * scale;
    let bar_height = 8 * scale;
    let bar_width = (width / 5).max(40 * scale);
    // Each bar's label sits above it, so the gap between bars has to clear a
    // whole glyph and then some. A gap chosen for the bars alone puts every
    // label on top of the bar above it, which the first render showed.
    let gap = (crate::overlay::GLYPH_HEIGHT as i32 + 2) * scale;
    let mut overlay = Overlay::new(target);

    // The reticle: a cross with a gap at its centre and a small box, at the
    // aim's projection, so the crossing is left clear to see through.
    if let Some((x, y)) = state.reticle {
        let arm = 10 * scale;
        let gap = 3 * scale;
        overlay.line((x - arm, y), (x - gap, y), NOMINAL);
        overlay.line((x + gap, y), (x + arm, y), NOMINAL);
        overlay.line((x, y - arm), (x, y - gap), NOMINAL);
        overlay.line((x, y + gap), (x, y + arm), NOMINAL);
        overlay.stroke_rect(Rect::new(x - gap, y - gap, 2 * gap + 1, 2 * gap + 1), FRAME);
    }

    // The shot marks: a small plain cross where each live projectile of the
    // player's projects, in the caution colour so it reads apart from the
    // reticle it is measured against.
    for (x, y) in state.shot_marks.iter().flatten().copied() {
        let arm = 4 * scale;
        overlay.line((x - arm, y), (x + arm, y), CAUTION);
        overlay.line((x, y - arm), (x, y + arm), CAUTION);
    }

    // Throttle, bottom left. It is signed, so the bar grows either way from a
    // centre mark rather than from the left edge — a reversing Mech showing a
    // bar that looks like forward motion is worse than no bar.
    let throttle_box = Rect::new(margin, height - margin - bar_height, bar_width, bar_height);
    labelled_bar(&mut overlay, throttle_box, scale, "THR");
    let centre = throttle_box.x + throttle_box.width / 2;
    let reach = (state.throttle.clamp(-1.0, 1.0) * (throttle_box.width / 2 - 1) as f32) as i32;
    let inner = throttle_box.inset(1);
    if reach >= 0 {
        overlay.fill_rect(Rect::new(centre, inner.y, reach, inner.height), NOMINAL);
    } else {
        overlay.fill_rect(
            Rect::new(centre + reach, inner.y, -reach, inner.height),
            CAUTION,
        );
    }
    overlay.line(
        (centre, throttle_box.y),
        (centre, throttle_box.y + throttle_box.height - 1),
        FRAME,
    );

    // Heat, above it, with the recovered thresholds marked.
    let heat_box = Rect::new(
        margin,
        throttle_box.y - bar_height - gap,
        bar_width,
        bar_height,
    );
    labelled_bar(&mut overlay, heat_box, scale, "HEAT");
    let ceiling = HEAT_THRESHOLDS[HEAT_THRESHOLDS.len() - 1];
    let heat_fraction = (state.heat / ceiling).clamp(0.0, 1.0);
    let inner = heat_box.inset(1);
    overlay.fill_rect(
        Rect::new(
            inner.x,
            inner.y,
            (inner.width as f32 * heat_fraction) as i32,
            inner.height,
        ),
        heat_colour(state.heat),
    );
    for threshold in HEAT_THRESHOLDS {
        let x = heat_box.x + (heat_box.width as f32 * (threshold / ceiling)) as i32 - 1;
        overlay.line(
            (x, heat_box.y),
            (x, heat_box.y + heat_box.height - 1),
            FRAME,
        );
    }
    if state.heat_warning != HeatWarning::None {
        overlay.text(
            heat_box.x + heat_box.width + 4 * scale,
            heat_box.y + scale,
            scale,
            "SHUTDOWN",
            CRITICAL,
        );
    }

    // Jump fuel, above that. A chassis with no jets says so rather than
    // showing an empty gauge, which would read as jets already spent.
    let jump_box = Rect::new(margin, heat_box.y - bar_height - gap, bar_width, bar_height);
    labelled_bar(&mut overlay, jump_box, scale, "JUMP");
    match state.jump_fuel {
        Some(fraction) => {
            let inner = jump_box.inset(1);
            overlay.fill_rect(
                Rect::new(
                    inner.x,
                    inner.y,
                    (inner.width as f32 * fraction.clamp(0.0, 1.0)) as i32,
                    inner.height,
                ),
                NOMINAL,
            );
        }
        None => {
            overlay.text(
                jump_box.x + 3 * scale,
                jump_box.y + scale,
                scale,
                "NONE",
                ABSENT,
            );
        }
    }

    silhouette(
        &mut overlay,
        Rect::new(
            width - margin - 22 * scale,
            height - margin - 30 * scale,
            22 * scale,
            30 * scale,
        ),
        scale,
        &state.sections,
    );

    // The weapon row, above the throttle bar's label. Only the slots the chassis
    // actually carries are drawn: a fixed fourteen boxes with eleven of them
    // blank would read as eleven broken weapons.
    let weapon_box = Rect::new(margin, jump_box.y - bar_height - gap, bar_width, bar_height);
    weapons(&mut overlay, weapon_box, scale, &state.weapons);

    // **The selected weapon by name, and its rounds.** Cells alone say which slot
    // is live and nothing about what it is; with ten weapons across four families
    // that is most of what a pilot needs to know.
    selected_label(&mut overlay, weapon_box, scale, state);
}

/// The selected weapon's name, and its remaining rounds where it has any.
fn selected_label(overlay: &mut Overlay, area: Rect, scale: i32, state: &HudState) {
    let end = state
        .selected_name
        .iter()
        .position(|byte| *byte == 0)
        .unwrap_or(WEAPON_NAME);
    let Ok(name) = core::str::from_utf8(&state.selected_name[..end]) else {
        return;
    };
    if name.is_empty() {
        return;
    }
    let mut text = name.to_ascii_uppercase();
    if let Some(rounds) = state
        .weapons
        .iter()
        .find(|slot| slot.selected)
        .and_then(|slot| slot.rounds)
    {
        use core::fmt::Write as _;
        let _ = write!(text, " {rounds}");
    }
    overlay.text(
        area.x + area.width + 4 * scale,
        area.y + scale,
        scale,
        &text,
        LABEL,
    );
}

/// The weapon row: one cell per carried slot, filled when ready.
///
/// **The selected slot is marked by a frame rather than by colour alone**, so it
/// stays distinguishable when it is also recycling — which is exactly when a
/// player is looking at it.
fn weapons(overlay: &mut Overlay, area: Rect, scale: i32, slots: &[WeaponState; WEAPON_SLOTS]) {
    let carried = slots.iter().filter(|slot| slot.present).count();
    if carried == 0 {
        return;
    }
    labelled_bar(overlay, area, scale, "WPN");
    let inner = area.inset(1);
    let cell = inner.width / carried as i32;
    if cell <= 0 {
        return;
    }
    for (index, slot) in slots.iter().filter(|slot| slot.present).enumerate() {
        let x = inner.x + index as i32 * cell;
        let box_rect = Rect::new(x, inner.y, cell - 1, inner.height);
        if slot.ready {
            overlay.fill_rect(box_rect, NOMINAL);
        } else {
            overlay.fill_rect(box_rect, ABSENT);
        }
        if slot.selected {
            overlay.stroke_rect(box_rect, LABEL);
        }
    }
}

fn labelled_bar(overlay: &mut Overlay, box_rect: Rect, scale: i32, label: &str) {
    overlay.fill_rect(box_rect, BACKING);
    overlay.stroke_rect(box_rect, FRAME);
    overlay.text(
        box_rect.x,
        box_rect.y - (super::overlay::GLYPH_HEIGHT as i32 + 1) * scale,
        scale,
        label,
        LABEL,
    );
}

/// Bar colour by the band the heat is in, so the gauge shows the rule.
fn heat_colour(heat: f32) -> [u8; 4] {
    if heat >= HEAT_THRESHOLDS[2] {
        CRITICAL
    } else if heat >= HEAT_THRESHOLDS[0] {
        CAUTION
    } else {
        NOMINAL
    }
}

/// The damage silhouette: eight boxes in the shape of a Mech, shaded by what
/// is left of each.
///
/// Laid out in the dispatcher's order, so the box that lights up is the one
/// the damage dispatcher named. Getting that mapping wrong shows the wrong
/// limb taking hits and still looks like a working display.
fn silhouette(overlay: &mut Overlay, area: Rect, scale: i32, sections: &[SectionState; SECTIONS]) {
    let unit = scale.max(1);
    let w = area.width;
    let h = area.height;
    let limb = w / 5;
    let torso = w - limb * 2;
    let boxes = [
        // Head: centred above the torso.
        Rect::new(area.x + w / 2 - limb / 2, area.y, limb, h / 6),
        // Left, centre and right torso, from the viewer's left.
        Rect::new(area.x + limb, area.y + h / 6, torso / 3, h / 3),
        Rect::new(area.x + limb + torso / 3, area.y + h / 6, torso / 3, h / 3),
        Rect::new(
            area.x + limb + 2 * (torso / 3),
            area.y + h / 6,
            torso / 3,
            h / 3,
        ),
        // Arms, outboard of the torso.
        Rect::new(area.x, area.y + h / 6, limb, h / 3),
        Rect::new(area.x + w - limb, area.y + h / 6, limb, h / 3),
        // Legs, below it.
        Rect::new(area.x + limb, area.y + h / 2, torso / 2, h / 2),
        Rect::new(area.x + limb + torso / 2, area.y + h / 2, torso / 2, h / 2),
    ];
    for (section, box_rect) in sections.iter().zip(boxes) {
        overlay.fill_rect(box_rect.inset(unit / 2), section_colour(*section));
        overlay.stroke_rect(box_rect.inset(unit / 2), FRAME);
    }
}

/// Armour first, then structure. A section with armour gone but structure
/// intact is critical rather than destroyed, and the two must be
/// distinguishable — that difference is what the damage dispatcher's overflow
/// rule is about.
fn section_colour(section: SectionState) -> [u8; 4] {
    if section.internal <= 0.0 {
        ABSENT
    } else if section.armour <= 0.0 {
        CRITICAL
    } else if section.armour < 0.5 {
        CAUTION
    } else {
        NOMINAL
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame() -> Framebuffer {
        let mut fb = Framebuffer::new(320, 240);
        fb.clear([0, 0, 0, 255]);
        fb
    }

    fn painted(fb: &Framebuffer) -> usize {
        fb.colour.iter().filter(|c| **c != [0, 0, 0, 255]).count()
    }

    /// The HUD writes colour and never depth, so the render tests' coverage
    /// figure stays a measurement of the geometry.
    #[test]
    fn the_hud_leaves_the_depth_buffer_alone() {
        let mut fb = frame();
        draw(&mut fb, &HudState::default());
        assert_eq!(fb.covered_fraction(), 0.0);
        assert!(painted(&fb) > 0, "but it did draw something");
    }

    /// It must draw at any frame size without panicking, including sizes far
    /// smaller than the layout assumes.
    #[test]
    fn the_hud_draws_at_any_frame_size() {
        for (width, height) in [(1u32, 1u32), (64, 48), (320, 240), (1920, 1080)] {
            let mut fb = Framebuffer::new(width, height);
            fb.clear([0, 0, 0, 255]);
            draw(&mut fb, &HudState::default());
        }
    }

    /// Each bar's label sits above it, so the bars have to be spaced to clear a
    /// whole glyph. The first render put every label on top of the bar above
    /// it — legible enough to miss in counts and obvious in the image, which is
    /// the class of fault a render is admissible for.
    ///
    /// Asserted as geometry: the three bars and their labels are laid out from
    /// the same constants the drawing uses, and no two may overlap.
    #[test]
    fn no_bar_label_lands_on_the_bar_above_it() {
        for height in [240u32, 480, 720, 1080] {
            let scale = (height as i32 / 240).max(1);
            let bar_height = 8 * scale;
            let gap = (crate::overlay::GLYPH_HEIGHT as i32 + 2) * scale;
            let label_height = crate::overlay::GLYPH_HEIGHT as i32 * scale;
            let label_top_offset = (crate::overlay::GLYPH_HEIGHT as i32 + 1) * scale;
            // A label's top, measured up from the bar it belongs to, must clear
            // the bottom of the bar above.
            assert!(
                label_top_offset + label_height - bar_height <= gap + bar_height,
                "at height {height} a label overlaps the bar above it"
            );
            assert!(
                gap >= label_top_offset,
                "at height {height} the gap of {gap} cannot hold a label \
                 reaching {label_top_offset} above its bar"
            );
        }
    }

    /// A reversing Mech must not show a bar that looks like forward motion, so
    /// the throttle grows either way from a centre mark.
    #[test]
    fn reverse_throttle_draws_on_the_other_side_of_centre() {
        let side_weights = |throttle: f32| {
            let mut fb = frame();
            draw(
                &mut fb,
                &HudState {
                    throttle,
                    ..HudState::default()
                },
            );
            // The throttle bar's own row, at the bottom of the frame.
            let row = 240 - 8 - 4;
            let bar_width = 320 / 5;
            let centre = 8 + bar_width / 2;
            let left = (8..centre)
                .filter(|x| fb.colour[row * 320 + *x] != BACKING_OVER_BLACK)
                .count();
            let right = (centre..8 + bar_width)
                .filter(|x| fb.colour[row * 320 + *x] != BACKING_OVER_BLACK)
                .count();
            (left, right)
        };
        let (forward_left, forward_right) = side_weights(1.0);
        let (reverse_left, reverse_right) = side_weights(-1.0);
        assert!(
            forward_right > forward_left,
            "forward drew {forward_right} right of centre and {forward_left} left"
        );
        assert!(
            reverse_left > reverse_right,
            "reverse drew {reverse_left} left of centre and {reverse_right} right"
        );
    }

    /// The backing colour as it lands over a black frame, which is what an
    /// undrawn part of a bar looks like.
    const BACKING_OVER_BLACK: [u8; 4] = [
        (10 * 130 / 255) as u8,
        (20 * 130 / 255) as u8,
        (16 * 130 / 255) as u8,
        255,
    ];

    /// The heat bar shows the recovered bands rather than a gradient of its
    /// own, so a Mech at 39 and one at 41 read differently.
    #[test]
    fn the_heat_bar_changes_colour_at_the_recovered_thresholds() {
        assert_eq!(heat_colour(0.0), NOMINAL);
        assert_eq!(heat_colour(39.9), NOMINAL);
        assert_eq!(heat_colour(40.0), CAUTION, "the first threshold is 40");
        assert_eq!(heat_colour(79.9), CAUTION);
        assert_eq!(heat_colour(80.0), CRITICAL, "the third threshold is 80");
        assert_eq!(HEAT_THRESHOLDS, [40.0, 65.0, 80.0, 100.0]);
    }

    /// A chassis with no jets says so. An empty bar would read as a chassis
    /// that has them and has spent them, and the two are different states —
    /// the sentinels mean no capability at all.
    #[test]
    fn a_chassis_without_jets_reads_differently_from_one_with_none_left() {
        let render = |fuel| {
            let mut fb = frame();
            draw(
                &mut fb,
                &HudState {
                    jump_fuel: fuel,
                    ..HudState::default()
                },
            );
            fb.colour
        };
        assert_ne!(render(None), render(Some(0.0)));
        assert_ne!(render(Some(0.0)), render(Some(1.0)));
    }

    /// Armour gone with structure intact is critical, not destroyed. The
    /// damage dispatcher's overflow rule is exactly that difference, and a
    /// display collapsing the two hides it.
    #[test]
    fn a_stripped_section_reads_differently_from_a_destroyed_one() {
        let intact = SectionState::default();
        let stripped = SectionState {
            armour: 0.0,
            internal: 0.6,
            front_armour: 0.0,
            ..SectionState::default()
        };
        let destroyed = SectionState {
            armour: 0.0,
            internal: 0.0,
            front_armour: 0.0,
            destroyed: true,
            ..SectionState::default()
        };
        assert_eq!(section_colour(intact), NOMINAL);
        assert_eq!(section_colour(stripped), CRITICAL);
        assert_eq!(section_colour(destroyed), ABSENT);
        assert_ne!(section_colour(stripped), section_colour(destroyed));
    }

    /// Each of the eight locations must move its own box. A silhouette wired
    /// to the wrong index shows the wrong limb taking hits and still looks
    /// like a working display, so every index is checked to be distinct.
    #[test]
    fn each_body_location_lights_its_own_part_of_the_silhouette() {
        let baseline = {
            let mut fb = frame();
            draw(&mut fb, &HudState::default());
            fb.colour
        };
        let mut seen: Vec<Vec<usize>> = Vec::new();
        for index in 0..SECTIONS {
            let mut state = HudState::default();
            state.sections[index] = SectionState {
                armour: 0.0,
                internal: 0.0,
                front_armour: 0.0,
                destroyed: true,
                ..SectionState::default()
            };
            let mut fb = frame();
            draw(&mut fb, &state);
            let changed: Vec<usize> = fb
                .colour
                .iter()
                .zip(&baseline)
                .enumerate()
                .filter(|(_, (a, b))| a != b)
                .map(|(i, _)| i)
                .collect();
            assert!(!changed.is_empty(), "location {index} drew nothing");
            for (other, previous) in seen.iter().enumerate() {
                assert!(
                    previous.iter().all(|texel| !changed.contains(texel)),
                    "locations {other} and {index} share texels"
                );
            }
            seen.push(changed);
        }
    }
}

#[cfg(test)]
mod lock_on_tests {
    use super::*;

    /// **The three spins are the module's own**, and they are not all the
    /// same: `add eax, 0xF` for the newest two and `add eax, 0x1E` for the
    /// oldest, both against `idiv 0x168`. The oldest turning at twice the rate
    /// is what makes three copies of one rectangle read as three rings rather
    /// than as one drawn thrice.
    #[test]
    fn the_oldest_ring_spins_at_twice_the_rate_of_the_others() {
        assert_eq!(LOCK_ON_SPIN_DEGREES, 15.0);
        assert_eq!(LOCK_ON_TRAIL_SPIN_DEGREES, 30.0);
        assert_eq!(LOCK_ON_TRAIL_SPIN_DEGREES, LOCK_ON_SPIN_DEGREES * 2.0);

        let mut lock_on = LockOn::opened((640, 480));
        // Three ticks, so all three records are filled and each has spun.
        for _ in 0..3 {
            lock_on.advance((320, 240), 0.05, (640, 480));
        }
        let rings: Vec<LockOnRing> = lock_on.rings.iter().flatten().copied().collect();
        assert_eq!(rings.len(), 3, "the chain should have filled");
        // The oldest has taken one 30-degree step where it was a 15; the exact
        // totals follow from the order the chain copies in, so what is asserted
        // is that they differ rather than a transcription of the arithmetic.
        assert!(
            rings[2].angle != rings[1].angle,
            "the oldest ring is spinning at the same rate as the middle one"
        );
    }

    /// **The angle wraps at 360**, which is the `idiv 0x168`.
    #[test]
    fn the_spin_wraps_at_a_full_turn() {
        let mut lock_on = LockOn::opened((640, 480));
        for _ in 0..64 {
            lock_on.advance((320, 240), 0.0, (640, 480));
        }
        for ring in lock_on.rings.iter().flatten() {
            assert!(
                (0.0..360.0).contains(&ring.angle),
                "an angle left the turn: {}",
                ring.angle
            );
        }
    }

    /// **It starts at the frame's size and closes onto the target**, which is
    /// the module seeding from the two BSS words the video mode writes and
    /// refreshing the centre from the projection every tick.
    #[test]
    fn the_flourish_closes_from_the_frame_onto_the_target() {
        let frame = (640u32, 480u32);
        let mut lock_on = LockOn::opened(frame);
        let opened = lock_on.rings[0].expect("seeded");
        assert_eq!(opened.half, (640, 480), "it should start at the frame");

        lock_on.advance((100, 90), 0.25, frame);
        let closing = lock_on.rings[0].expect("still running");
        assert!(closing.half.0 < opened.half.0, "it should be closing");
        assert_eq!(
            closing.centre,
            (100, 90),
            "the newest ring should sit on the target rather than where it opened"
        );
    }

    /// **And it ends.** The module runs while the height is above zero; a
    /// flourish that never finished would leave a rectangle on the HUD for the
    /// rest of the mission.
    #[test]
    fn the_flourish_stops_running() {
        let frame = (640u32, 480u32);
        let mut lock_on = LockOn::opened(frame);
        assert!(lock_on.running());
        for _ in 0..64 {
            lock_on.advance((320, 240), 0.1, frame);
        }
        assert!(!lock_on.running(), "the flourish never closed");
    }

    /// A fresh HUD state has no flourish on it, so a caller that never seeds
    /// one draws nothing.
    #[test]
    fn a_hud_state_opens_with_no_flourish() {
        assert!(!HudState::default().lock_on.running());
    }
}
