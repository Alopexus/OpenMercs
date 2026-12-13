//! The combat-manoeuvre selector: a second state machine, nested inside `attack`.
//!
//! `attack` computes no steering of its own. It clears the two fire controls and
//! delegates to `0x10062270`, which is where circling, closing, flanking and
//! withdrawing live. This module is that function, its selection at `0x10062AA8`,
//! its initialisation at `0x10062DD7` and its teardown at `0x10063171`.
//!
//! **Selection is a Markov chain over a table compiled into the module**, not a
//! chosen heuristic. Each row names a manoeuvre and lists the manoeuvres that may
//! follow it, with repetition carrying the weight — `0` may be followed by
//! `[0, 1, 2, 3, 4, 4]`, so `4` is twice as likely as any other. The table is
//! selected by the actor's raw `GP` class, which this project already reads
//! through `mercs_assets::chassis::actor_data_from_bwd`, so nothing new has to be
//! decoded from the archive to make the selection faithful.
//!
//! See `docs/behavior/ai-targeting-and-navigation.md`.

use crate::random::ClassicRandom;

/// No manoeuvre is running. The selector runs on the next update.
pub const NONE: i16 = -1;

/// How many arms the dispatch has, `0x100627D2`'s table length.
///
/// Every id the tables name is below this, so it is also the width of a
/// per-arm tally.
pub const ARM_COUNT: usize = 14;

/// One row: a manoeuvre and what may follow it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ManoeuvreRow {
    pub id: i16,
    /// Successors, **with repetition**. The draw is uniform over this slice, so a
    /// repeated entry is a weight. The record stores seven slots and a count;
    /// only the counted prefix is kept here.
    pub successors: &'static [i16],
}

/// One class's manoeuvre table.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ManoeuvreTable {
    pub rows: &'static [ManoeuvreRow],
    /// Rows excluded from the **opening** draw.
    ///
    /// The record carries this as a second count and the opening draw is over
    /// `rows - excluded_from_opening` entries, so the tail of the table is
    /// reachable only as somebody's successor or through a special case. For a
    /// Mech that leaves the opening draw over `0..=4` and keeps `5..=11` for
    /// later.
    pub excluded_from_opening: usize,
}

impl ManoeuvreTable {
    /// Rows the opening draw may pick from.
    #[must_use]
    pub fn opening_rows(&self) -> &'static [ManoeuvreRow] {
        let count = self.rows.len().saturating_sub(self.excluded_from_opening);
        &self.rows[..count]
    }

    /// The row for a manoeuvre id, by search rather than by index: the tables for
    /// classes 2 and 8 carry ids `2, 3, 7, 13`, which are not their positions.
    #[must_use]
    pub fn row(&self, id: i16) -> Option<&'static ManoeuvreRow> {
        self.rows.iter().find(|row| row.id == id)
    }
}

/// Classes with no manoeuvres at all.
const NO_MANOEUVRES: ManoeuvreTable = ManoeuvreTable {
    rows: &[],
    excluded_from_opening: 0,
};

/// Every static class — buildings, turrets, tanks, submersibles — shares one row
/// that leads only to itself.
const STATIONARY: ManoeuvreTable = ManoeuvreTable {
    rows: &[ManoeuvreRow {
        id: 0,
        successors: &[0],
    }],
    excluded_from_opening: 0,
};

/// Raw class 1: every Mech, and the battle-armour records.
const MECH: ManoeuvreTable = ManoeuvreTable {
    rows: &[
        ManoeuvreRow {
            id: 0,
            successors: &[0, 1, 2, 3, 4, 4],
        },
        ManoeuvreRow {
            id: 1,
            successors: &[0, 1, 2, 3, 4],
        },
        ManoeuvreRow {
            id: 2,
            successors: &[7, 8, 4],
        },
        ManoeuvreRow {
            id: 3,
            successors: &[7, 8],
        },
        ManoeuvreRow {
            id: 4,
            successors: &[5, 5, 8],
        },
        ManoeuvreRow {
            id: 5,
            successors: &[7, 8],
        },
        ManoeuvreRow {
            id: 6,
            successors: &[6],
        },
        ManoeuvreRow {
            id: 7,
            successors: &[0, 1, 8],
        },
        ManoeuvreRow {
            id: 8,
            successors: &[0, 1, 2, 3, 4],
        },
        ManoeuvreRow {
            id: 9,
            successors: &[0, 8, 7],
        },
        ManoeuvreRow {
            id: 10,
            successors: &[7, 7, 4],
        },
        ManoeuvreRow {
            id: 11,
            successors: &[3, 1],
        },
    ],
    excluded_from_opening: 7,
};

/// Raw classes 2 and 8: aircraft and most vehicles. Four manoeuvres, and the only
/// table that reaches `13`.
const AIRCRAFT: ManoeuvreTable = ManoeuvreTable {
    rows: &[
        ManoeuvreRow {
            id: 2,
            successors: &[7, 13],
        },
        ManoeuvreRow {
            id: 3,
            successors: &[7, 13],
        },
        ManoeuvreRow {
            id: 7,
            successors: &[13, 2, 3],
        },
        ManoeuvreRow {
            id: 13,
            successors: &[13, 2, 3],
        },
    ],
    excluded_from_opening: 2,
};

/// The tenth descriptor, taken when the movement object's `+0xE18` is `1`.
///
/// The same twelve manoeuvres as [`MECH`] with **more aggressive successor
/// lists** — `0` reaches `4` three times over rather than twice, and `2` and `3`
/// gain a second `4`. It sits one slot past the class-indexed array, so a
/// class-9 actor would reach it by index as well; none exists.
const AGGRESSIVE: ManoeuvreTable = ManoeuvreTable {
    rows: &[
        ManoeuvreRow {
            id: 0,
            successors: &[0, 1, 2, 3, 4, 4, 4],
        },
        ManoeuvreRow {
            id: 1,
            successors: &[0, 1, 2, 3, 4, 4],
        },
        ManoeuvreRow {
            id: 2,
            successors: &[7, 8, 4, 4],
        },
        ManoeuvreRow {
            id: 3,
            successors: &[7, 8, 4, 4],
        },
        ManoeuvreRow {
            id: 4,
            successors: &[5, 5, 8],
        },
        ManoeuvreRow {
            id: 5,
            successors: &[7, 8],
        },
        ManoeuvreRow {
            id: 6,
            successors: &[6],
        },
        ManoeuvreRow {
            id: 7,
            successors: &[0, 1, 2, 8, 4],
        },
        ManoeuvreRow {
            id: 8,
            successors: &[0, 1, 2, 3, 4, 4],
        },
        ManoeuvreRow {
            id: 9,
            successors: &[0, 8, 7],
        },
        ManoeuvreRow {
            id: 10,
            successors: &[7, 7, 4, 4],
        },
        ManoeuvreRow {
            id: 11,
            successors: &[3],
        },
    ],
    excluded_from_opening: 7,
};

/// The class-indexed descriptor array at `0x100A0470`, stride 8.
///
/// Index 9 is [`AGGRESSIVE`], which the reset reaches by address rather than by
/// class; it is included so the array is the array.
pub const TABLES: [&ManoeuvreTable; 10] = [
    &NO_MANOEUVRES,
    &MECH,
    &AIRCRAFT,
    &STATIONARY,
    &STATIONARY,
    &STATIONARY,
    &STATIONARY,
    &STATIONARY,
    &AIRCRAFT,
    &AGGRESSIVE,
];

/// The table an actor of this raw `GP` class uses.
///
/// `aggressive` is the movement object's `+0xE18 == 1` case, which overrides the
/// class entirely.
#[must_use]
pub fn table_for(raw_class: i32, aggressive: bool) -> &'static ManoeuvreTable {
    if aggressive {
        return &AGGRESSIVE;
    }
    match usize::try_from(raw_class) {
        Ok(index) if index < TABLES.len() => TABLES[index],
        _ => &NO_MANOEUVRES,
    }
}

/// Ticks in the legacy second the deadlines are quoted in, `0xB5`.
pub const DEADLINE_SECOND_TICKS: i32 = 0xB5;
/// The deadline every manoeuvre gets before its own arm overrides it: `0x235A`,
/// about fifty seconds.
pub const DEFAULT_DEADLINE_TICKS: i32 = 0x235A;

/// Ticks between reversals of the circle-strafe, `0x21F` — 2.98 seconds.
pub const CIRCLE_FLIP_TICKS: i32 = 0x21F;
/// The yaw one circle-strafe tick adds, before its sign: `450 << 16`.
///
/// **This constant is absurd, and it is what the instructions say.** Read at
/// instruction level rather than from the decompiler:
///
/// ```text
/// 10062488  MOV   ECX,[EAX + 0x1d4]    ; the direction, exactly +1 or -1
/// 1006248e  IMUL  ECX,ECX,0x1c2        ; * 450
/// 10062494  SHL   ECX,0x10             ; << 16
/// 1006249a  FILD  dword ptr [EBP-0x14]
/// 1006249d  FADD  float ptr [EDX + 0xc]
/// 100624a6  FSTP  float ptr [EAX + 0xc]
/// ```
///
/// The destination is the drive control's **leg-yaw** field, whose full scale is
/// `1024`: the control update forms the yaw rate as `field / 1024 * envelope`
/// with **no clamp anywhere in the path**. So this adds 28,800 times full
/// deflection, and a Mech running it would take a yaw target of some 2.6 million
/// degrees a second — its heading would be noise.
///
/// The reconciliation is the gate: arm 3 survives selection only when the torso
/// limit clears [`CIRCLING_TORSO_LIMIT_RAW`], and **no store in the module writes
/// that field a non-zero value**. An unreachable arm is exactly how a constant
/// like this survives shipping.
///
/// That is also the answer to the project owner's original complaint, and it is
/// half fidelity and half not: **the original's actors do not circle-strafe**,
/// and they are not supposed to stand still either — they run the closing,
/// backing-off and flanking arms on the chain around it.
pub const CIRCLE_YAW: f32 = (0x1C2 << 16) as f32;

/// The standoff arm 0 closes to, and the default of the per-object field
/// `+0x1FE` it is read from.
pub const DEFAULT_STANDOFF: f32 = 15_000.0;
/// Arms 2 and 3 close to this instead, which is a much tighter fight.
pub const CLOSE_STANDOFF: f32 = 5_500.0;
/// Arm 0 asks for manoeuvre 10 once it is closer than `min(standoff, 4500)`.
pub const ARM0_REQUEST_DISTANCE: f32 = 4_500.0;

/// Arms 2 and 3 give up once inside `max(speed / 7.7, 1.0) * 8000`.
///
/// The divisor is the same `7.7` the avoidance lookahead uses, so the give-up
/// range grows with speed. **At the tenfold speed this project ran at until the
/// throttle scale was corrected, a movement-5 chassis produced `82.4 / 7.7 =
/// 10.7`, and `10.7 * 8000` is 85,600 units — well outside the 35,000 the
/// engagement itself starts at, so these two arms would have abandoned on their
/// first update.** At the recovered speed it is about 8,560.
pub const GIVE_UP_SPEED_DIVISOR: f32 = 7.7;
/// Floor on that ratio.
pub const GIVE_UP_RATIO_FLOOR: f32 = 1.0;
/// Scale on it.
pub const GIVE_UP_DISTANCE: f32 = 8_000.0;

/// The torso-pan limit a chassis needs before the circle-strafe survives
/// selection, as the module compares it: `655360.0`.
///
/// **This is `10 << 16`, and reading it needs a decision the evidence does not
/// make.** The comparison is against movement object `+0xE14`, which the control
/// update uses as the **symmetric torso-pan clamp** — it writes the limit and its
/// negation straight into the pan target. The authored field is `16.16`, so if the
/// runtime keeps it raw the gate is *ten degrees* and every shipped Mech passes.
/// If the runtime keeps degrees, as this project's own decoder produces, then no
/// chassis reaches `655360` and **arm 3 is dead code**.
///
/// The two readings answer the project owner's question — does the original
/// circle-strafe? — in opposite directions, and nothing recovered settles it. No
/// object-relative store in the module writes `+0xE14` a non-zero value at all;
/// the only write is the AI reset zeroing it. See
/// `docs/behavior/ai-targeting-and-navigation.md`.
pub const CIRCLING_TORSO_LIMIT_RAW: f32 = 655_360.0;
/// The same threshold read as degrees, which is what this project stores.
pub const CIRCLING_TORSO_LIMIT_DEGREES: f32 = 10.0;

/// The skill byte at AI object `+0x187`, clamped as the reset clamps it.
///
/// **One is best and six is worst**: every derived flag is a `<` test, so a low
/// value sets more of them.
#[must_use]
pub fn clamp_skill(skill: i8) -> i8 {
    skill.clamp(1, 6)
}

/// The flag word the reset derives from the skill byte, at `+0x1F2`.
///
/// Only the bits the manoeuvre layer consults are named. Bit 3 is the one that
/// matters most: when it is clear the reset **zeroes the torso-pan limit**, so a
/// Mech piloted at skill 6 cannot twist its torso and never circles.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SkillFlags {
    /// Bit 1, `skill < 4`. Gates the in-range special case and manoeuvre 4.
    pub bit1_precise: bool,
    /// Bit 3, `class == 1 && skill < 6`. Clear zeroes the torso-pan limit.
    pub bit3_torso: bool,
    /// Bit 5, `class == 1 && skill < 2`. Clear forces the withdrawal request.
    pub bit5_elite: bool,
}

impl SkillFlags {
    #[must_use]
    pub fn derive(raw_class: i32, skill: i8) -> Self {
        let skill = clamp_skill(skill);
        Self {
            bit1_precise: skill < 4,
            bit3_torso: raw_class == 1 && skill < 6,
            bit5_elite: raw_class == 1 && skill < 2,
        }
    }
}

/// One actor's manoeuvre state, which is six fields on the AI object.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ManoeuvreState {
    /// `+0x1C4`. [`NONE`] runs the selector.
    pub current: i16,
    /// `+0x1C6`. What the selection's Markov step keys off, and what the teardown
    /// writes. [`NONE`] until the first manoeuvre ends.
    pub previous: i16,
    /// `+0x1CC`. The absolute tick the manoeuvre is abandoned at. Zero means none.
    pub deadline_tick: i32,
    /// `+0x1D0`. The circle-strafe's next reversal, and arm 1's slot re-claim.
    pub next_flip_tick: i32,
    /// `+0x1D4`. The arm's own parameter: the circle-strafe's sign, arm 1's
    /// formation slot, arm 13's draw.
    pub parameter: i32,
    /// `+0x1D8`. The arm's phase, and arm 1's "slot not yet claimed" `-1`.
    pub phase: i32,
    /// `REVERSE_DIRECTION`, drive-record byte `+0x30`, which lives on the drive
    /// record rather than on the AI object but has exactly this lifetime: arms 8
    /// and 10 set it at initialisation and their shared teardown clears it.
    ///
    /// It is carried here because this project has no drive record — the arms
    /// write [`crate::mech::MechInput`] directly — and because the two things
    /// that read it, [`suppresses_avoidance`] and
    /// [`collision_forces_unstick`], are both manoeuvre-layer decisions.
    pub reverse_direction: bool,
    /// `+0x1C8`. A manoeuvre another path has asked for, taken on the next
    /// selection. Zero means none.
    ///
    /// **It is the first thing the selection looks at and it short-circuits
    /// everything**, `0x10062AE4`: a non-zero request is taken as the manoeuvre
    /// outright, cleared, and returned without the forced unstick, without the
    /// jump gate, without the draw and **without the substitutions** — which is
    /// how manoeuvre 9's queued [`JUMP_ATTACK`] survives, since the actor is
    /// back on the ground by the time the next selection runs and
    /// [`substitute`] would refuse it there.
    ///
    /// `-2` is not a manoeuvre: it is the **withdrawal**, and the selection's
    /// own arm for it changes the actor's state to `flee` instead of picking an
    /// arm. See [`WITHDRAWAL_REQUEST`] and [`last_resort`].
    pub request: i32,
    /// `+0x1EE`. **The distance the closing rate is measured against**, which
    /// manoeuvre 5 is the only reader of.
    ///
    /// `0x10064D32` answers `(previous - current) / elapsed` and then stores
    /// the current distance here, so it is a per-tick rate and positive while
    /// the gap shrinks. The manoeuvre initialiser clears the field for every
    /// arm at `0x10062DFF` and manoeuvre 5's own case calls the helper once and
    /// throws the answer away (`0x10062F95`), which seeds it with the distance
    /// at selection — without that the arm's first rate would be measured
    /// against zero and come out hugely negative.
    pub previous_distance: f32,
    /// Where a repositioning arm is driving to, in world `x`/`z`.
    ///
    /// The original does not keep this on the AI object: [`SLOT_ROSE`]'s helper
    /// plants a **temporary navigation marker** at the point and sets the actor's
    /// persistent target to it, so the destination lives in the marker table and
    /// the actor holds a handle. This project has no marker allocator, so the
    /// point is carried here instead. The arithmetic that produces it is the
    /// recovered one; only where it is stored differs.
    pub destination: Option<(f32, f32)>,
    /// **The enemy the arm started on**, `+0x17A`, for the one arm that moves
    /// the working target away from it.
    ///
    /// The manoeuvre initialiser copies `+0x178` into `+0x17A` at `0x10062DDB`
    /// for **every** arm and the common teardown copies it back at `0x1006331F`,
    /// so an arm is free to point the working handle anywhere it likes and the
    /// selector's next customer gets the enemy back. Only manoeuvre 12 takes
    /// that freedom: it drives at markers.
    ///
    /// **This project does not reproduce the copy for every arm**, and the
    /// reason is scope rather than fidelity. `+0x17A` here is
    /// `RuleActor::targets.persistent`, which the transition-rule layer owns and
    /// reads through its own selector; writing it on every manoeuvre selection
    /// would change what those rules see on an actor that is not navigating
    /// anywhere, which is a change to the rule layer and not to this one. For
    /// every arm but 12 the copy and the copy-back are a no-op anyway, because
    /// nothing moves `+0x178` while the arm runs.
    ///
    /// `None` while no arm has saved one.
    pub saved_enemy: Option<crate::ai::TargetHandle>,
    /// The target the running arm last ran against, for a teardown that runs
    /// **after** a state entry has replaced the working target: the state exit
    /// arm, whose siege release needs the sector's target. The original's exit
    /// runs before the entry and reads `+0x178` itself; this project applies
    /// the exit once the change is made. `None` until an arm has run.
    pub target: Option<crate::ai::TargetHandle>,
}

impl Default for ManoeuvreState {
    fn default() -> Self {
        Self {
            current: NONE,
            previous: NONE,
            deadline_tick: 0,
            next_flip_tick: 0,
            parameter: 0,
            phase: 0,
            reverse_direction: false,
            request: 0,
            previous_distance: 0.0,
            destination: None,
            saved_enemy: None,
            target: None,
        }
    }
}

impl ManoeuvreState {
    #[must_use]
    pub fn running(&self) -> bool {
        self.current != NONE
    }
}

/// The sixteen directions a placement slot can name, as the divisor pairs the
/// original stores them in at `0x1009FE70`.
///
/// **The offset is `radius / divisor` per axis, not `radius * factor`**, and a
/// zero divisor means a zero offset rather than a division. Storing the rose as
/// divisors of small integers — `1:0`, `1:2`, `1:1`, `2:1` and their reflections
/// — is how a 1995 engine gets sixteen headings with no trigonometry, and it is
/// why the angles are `0, 26.6, 45, 63.4, 90 …` rather than even 22.5° steps.
///
/// The pair is `(x, z)` and the frame is the **reference object's own**, so the
/// point is rotated by that object's heading before it reaches the world.
pub const SLOT_ROSE: [(f32, f32); 16] = [
    (0.0, 1.0),
    (2.0, 1.0),
    (1.0, 1.0),
    (1.0, 2.0),
    (1.0, 0.0),
    (1.0, -2.0),
    (1.0, -1.0),
    (2.0, -1.0),
    (0.0, -1.0),
    (-2.0, -1.0),
    (-1.0, -1.0),
    (-1.0, -2.0),
    (-1.0, 0.0),
    (-1.0, 2.0),
    (-1.0, 1.0),
    (-2.0, 1.0),
];

/// One slot's offset in the reference object's own frame.
#[must_use]
pub fn slot_offset(slot: i16, radius: f32) -> (f32, f32) {
    let Some((x, z)) = SLOT_ROSE.get(slot as usize).copied() else {
        return (0.0, 0.0);
    };
    let axis = |divisor: f32| {
        if divisor == 0.0 {
            0.0
        } else {
            radius / divisor
        }
    };
    (axis(x), axis(z))
}

/// The radius manoeuvre 7 repositions at.
pub const REPOSITION_RADIUS: f32 = 10_000.0;
/// The distance manoeuvre 7's slot choice switches on, and the standoff its
/// throttle uses, and the range it abandons at. **One constant, three jobs** —
/// `0x100882E8` is the switch and `0x10088314` is the other two, and they happen
/// to differ: `4000` decides the angle, `3000` is the standoff and the arrival.
pub const REPOSITION_SWITCH_DISTANCE: f32 = 4_000.0;
/// Manoeuvre 7's standoff and its arrival range.
pub const REPOSITION_STANDOFF: f32 = 3_000.0;

/// The radius manoeuvre 13 plants its next point at, `0x100641E9`.
///
/// Arm 13 is arm 7's body at this radius instead of [`REPOSITION_RADIUS`], and
/// it is more than twice as far: a leg of the patrol is a march rather than a
/// sidestep.
pub const PATROL_RADIUS: f32 = 22_500.0;

/// The rose slot manoeuvre 13 plants at, and **it is a literal `1`**.
///
/// Read off `0x100641EE`, which pushes the immediate. Manoeuvre 13's
/// initialiser draws `random_mod(16)` into the arm parameter `+0x1D4` at
/// `0x10063122`, and the natural reading — that the draw picks the first
/// direction from the sixteen-entry rose — is wrong: the body never reads
/// `+0x1D4`, and neither does the placement helper, which takes its slot as an
/// argument. Every leg of the patrol goes to slot 1, `+26.6°` off the actor's
/// own heading, for as long as the arm runs.
///
/// **The draw is still reproduced**, because it consumes the shared random
/// stream and everything downstream of it moves if it does not happen. See
/// [`initialise`].
pub const PATROL_SLOT: i16 = 1;

/// The slot manoeuvre 7 picks, which depends on how far the target is.
///
/// Beyond [`REPOSITION_SWITCH_DISTANCE`] it takes a shallow diagonal, slot **3**
/// or **15**; inside it, a square sidestep, slot **4** or **12**.
///
/// **The far pair is not symmetric and is reproduced as it is.** Slot 3 is
/// `+63.4°` and slot 15 is `−26.6°`, where the mirror of 3 would be 13 and the
/// mirror of 15 would be 1. The near pair is symmetric, `±90°`. The asymmetry
/// comes straight out of the two constants the branch adds — `-12 + 15` against
/// `-8 + 12` — so it is arithmetic rather than a reading.
#[must_use]
pub fn reposition_slot(target_distance: f32, random: &mut ClassicRandom) -> i16 {
    let far = target_distance >= REPOSITION_SWITCH_DISTANCE;
    let drew = random.modulo(2) != 0;
    match (far, drew) {
        (true, true) => 3,
        (true, false) => 15,
        (false, true) => 4,
        (false, false) => 12,
    }
}

/// The radius manoeuvre 1 besieges at.
pub const SIEGE_RADIUS: f32 = 14_976.0;
/// Manoeuvre 1's travelling standoff, phase 0.
pub const SIEGE_STANDOFF: f32 = 4_000.0;
/// How far manoeuvre 1 lets an actor drift from its slot before it travels
/// again, phase 1 back to phase 0.
pub const SIEGE_DRIFT: f32 = 4_500.0;
/// How often manoeuvre 1 re-asserts its claim, in ticks. The same `0x21F` the
/// circle-strafe reverses on, and the same field carries it.
pub const SIEGE_RECLAIM_TICKS: i32 = 0x21F;
/// Sectors around a target, and the width of the occupancy array each actor
/// carries at `+0x1F6`.
pub const SIEGE_SECTORS: usize = 8;

/// Which of eight sectors around a target an actor stands in.
///
/// `bearing` is the actor's bearing **in the target's frame**, normalised to
/// `0..360`, and the sector is
///
/// ```text
/// sector = ftol(bearing / 45.0 + 0.5)      ; >= 8 wraps to 0
/// ```
///
/// so it is the nearest octant of the target's own facing, with sector 0 dead
/// ahead of it.
///
/// **The divide and the rounding term are both invisible to the decompiler**, for
/// the third time in this subsystem: they sit between a `CALL` and the `ftol`
/// with the value on the FPU stack, so the C output shows a raw bearing being
/// compared against `8`. Read that way the whole eight-sector machinery looks
/// dead, because only a bearing under 8° would ever produce a non-zero sector.
/// It is not dead; it is an octant.
#[must_use]
pub fn sector_of(bearing_in_target_frame: f32) -> usize {
    let normalised = bearing_in_target_frame.rem_euclid(360.0);
    let sector = (normalised / 45.0 + 0.5).trunc() as i32;
    if sector >= SIEGE_SECTORS as i32 {
        0
    } else {
        sector as usize
    }
}

/// Pick the sector manoeuvre 1 will besiege from, and the rose slot it becomes.
///
/// The rule keeps a besieger **out of the target's frontal arc** and off a sector
/// another actor already holds:
///
/// - sector 0, dead ahead, draws randomly between the two flanks, 2 and 6;
/// - sectors 1 and 7, the front quarters, fall back to 3 and 5;
/// - anything else scans **from the flank inward** — `2, 3, 4` when the actor is
///   on the target's right, `6, 5, 4` when it is on the left — and takes the
///   first unclaimed sector, or sector 4 if all three are held.
///
/// The scan starts at the flank rather than at the actor, so the actor's own
/// sector chooses only which side it approaches from: an actor already directly
/// behind the target is still sent to the flank when the flank is free.
///
/// `occupancy` is the target's own eight-byte array at `+0x1F6`, which every
/// besieger increments while it holds a sector and decrements when it lets go.
///
/// **One reproduced defect.** The dead-ahead branch tests occupancy on the
/// *besieger's* array rather than the target's — `param_1` where every other read
/// uses the target — so its "if that flank is taken, use the other" almost never
/// fires, an actor's own array being zero unless something is besieging *it*. It
/// is reproduced because it is what the original computes.
///
/// The returned slot is `sector * 2`, which is the even half of [`SLOT_ROSE`] —
/// eight bearings at 45°, in the target's frame.
#[must_use]
pub fn claim_sector(
    sector: usize,
    target_occupancy: &[u8; SIEGE_SECTORS],
    own_occupancy: &[u8; SIEGE_SECTORS],
    random: &mut ClassicRandom,
) -> (usize, i16) {
    let chosen = match sector {
        0 => {
            let first = if random.modulo(2) != 0 { 2 } else { 6 };
            // The defect: the original reads its own array here.
            if own_occupancy[first] != 0 {
                if first != 2 { 2 } else { 6 }
            } else {
                first
            }
        }
        1 => 3,
        7 => 5,
        s if s < 5 => (2..5).find(|c| target_occupancy[*c] == 0).unwrap_or(4),
        _ => (4..=6)
            .rev()
            .find(|c| target_occupancy[*c] == 0)
            .unwrap_or(4),
    };
    (chosen, (chosen as i16) << 1)
}

/// Whether an arm holds a claimed sector around its target.
#[must_use]
pub fn besieges(manoeuvre: i16) -> bool {
    manoeuvre == 1
}

/// Whether an arm drives at a derived point rather than at its target.
#[must_use]
pub fn repositions(manoeuvre: i16) -> bool {
    manoeuvre == 7
}

/// **Whether an arm patrols**: arrives, plants somewhere else to be, and never
/// ends itself.
///
/// **Only manoeuvre 13**, `0x10064111`, and it is manoeuvre 7's body with a
/// different ending. The shared part is the same six calls in the same order —
/// aim at the saved enemy, take the working handle, run the avoidance pass, and
/// where it clears nothing ask the throttle helper at
/// [`REPOSITION_STANDOFF`] and throw a steering yaw away. Arm 7 then returns
/// *arrived* and the arm ends; arm 13 returns zero always, and its dispatch
/// case at `0x1006262B` tests no return value at all, so the only thing that
/// ends it is the hundred-second deadline its initialiser sets.
///
/// **What it does on arrival is alternate**, `0x100641C1`-`0x1006422C`:
///
/// ```text
/// if distance_to_the_working_target <= 3000:
///     release the actor's own markers            /* 0x1000B046 */
///     if the working handle is still the enemy:
///         plant one at slot 1, radius 22,500     /* 0x10063390 */
///     else:
///         drive at the enemy again               /* +0x178 = +0x17A */
/// ```
///
/// So an actor marches out [`PATROL_RADIUS`] on [`PATROL_SLOT`], comes back to
/// the enemy, and marches out again — with the guns on the enemy the whole
/// time, because the aim is taken from the saved handle before the drive
/// target is. It is the widest-ranging arm in the table and **no Mech can
/// reach it**: `13` appears only in the aircraft-and-vehicle table, as a
/// successor of `2`, `3`, `7` and itself.
///
/// This project keeps the destination as a point on the manoeuvre state rather
/// than as an allocated marker — the storage difference manoeuvre 7 already
/// records — so *the working handle is still the enemy* is
/// `ManoeuvreState::destination` being `None`, and the release has nothing to
/// release.
///
/// One call of arm 7's the patrol does **not** make: the secondary aim at
/// `0x10064D7B`, which arms 7 and 12 run and 13 does not.
#[must_use]
pub fn patrols(manoeuvre: i16) -> bool {
    manoeuvre == 13
}

/// **Whether an arm navigates**: drives at a marker it planted itself rather
/// than at its enemy, and steps to the next one on arrival.
///
/// **Only manoeuvre 12**, `0x10063FE5`, and it is the third ending on the body
/// arms 7 and 13 share. What separates it from both is where its destination
/// lives: arm 7's is a point and arm 13's is a point, and arm 12's is a **real
/// marker in the world**, because the thing that chooses the next one is the
/// contact ring and a ring can only walk objects that exist.
///
/// Its initialiser plants a cross of four around what it is driving at and seats
/// the cursor on one. Its body then does three things the shared part does not:
///
/// ```text
/// every 0x5A8 ticks, if the enemy is further than 15,000 away:
///     release this actor's own markers and plant a fresh cross
/// on arrival, +0xC0 <= 3,000 against the marker:
///     step the cursor to the next marker this actor owns and drive at that
/// and never return arrived
/// ```
///
/// So the actor circulates four waypoints around its enemy with the guns on the
/// enemy throughout, re-scattering them every eight seconds while it is still
/// far out, and runs its hundred-second deadline down.
///
/// **The cursor admits only markers the actor owns**, which is the option word
/// `0x10067E4C` builds for this caller and not for the player's navigation key —
/// so *walks the mission's navigation points in order* was the wrong reading and
/// the arm cannot reach an authored marker at all. See
/// `docs/behavior/ai-targeting-and-navigation.md`, *Arms 12 and 13*.
///
/// **And nothing in the module selects it.** See [`NOTHING_SELECTS_THE_NAVIGATOR`].
#[must_use]
pub fn navigates(manoeuvre: i16) -> bool {
    manoeuvre == NAVIGATOR
}

/// The navigating arm, `12`.
pub const NAVIGATOR: i16 = 12;

/// **Manoeuvre 12 has no route into it anywhere in the module**, and this is the
/// search that says so rather than an impression of one.
///
/// It is the **fifth** of item 5's arms to turn out unreachable and the emptiest
/// reason yet: the other four each had a route that something else closed, and
/// this one has no route at all. Three searches, and they have to agree:
///
/// - **no table names it.** The class-indexed descriptor array at `0x100A0470`
///   holds ten descriptors over four distinct row arrays, and a second array at
///   `0x100A04C0` holds eight more that the **pilot records** at `0x1008B2F8`
///   select by the actor's skill byte — a second source of `+0x202` that this
///   project did not know about. Every one of those eight is the Mech table.
///   Read out of `.data`, the complete set of ids is `0..=11` and `13`, and no
///   row lists `12` as a successor either;
/// - **nothing writes it into the pending request.** `+0x1C8` is the only field
///   whose value the selection takes outright, and a byte-level scan of `.text`
///   for the displacement finds fifteen references, all of them accounted for:
///   the writes are `4`, `5`, `0xA`, `0xB`, `0`, the withdrawal `-2`, and one
///   computed value at `0x1006270D` that is `-2` or `6`;
/// - **nothing writes it into `+0x1C4` directly.** The only store of a chosen
///   manoeuvre is the selection's own at `0x100627AC`; the other two are the
///   teardown's `-1` and the reset's.
///
/// So the dispatch's case 12 and its body at `0x10063FE5` are live code with no
/// caller, the way arm 13's are — but arm 13 at least has a table row, and is
/// unreachable here only because this project builds no non-Mech actor. Arm 12
/// is unreachable in the **original**.
///
/// It is built anyway, and asserted by a runtime test that forces it, for the
/// reason arm 13 was: the arm is the last of item 5, the reading is complete,
/// and *built and provably unreachable* is a different and more useful state
/// than *not built*.
pub const NOTHING_SELECTS_THE_NAVIGATOR: () = ();

/// **How often manoeuvre 12 re-scatters its waypoints**, `0x5A8` at
/// `0x10064055` — eight seconds, on its own timer at `+0x1D0`.
///
/// The timer is the circle-strafe's and the siege's field, and the common
/// initialiser clears it, so the first re-pick is on the arm's opening tick.
pub const NAVIGATOR_REPICK_TICKS: i32 = 0x5A8;

/// **How far out the enemy has to be for a re-pick to happen**, `15,000` at
/// `0x10088328`.
///
/// Measured against the **enemy** and not the marker: the body retargets to the
/// saved enemy before it asks, which is what puts the enemy's distance in
/// `+0xC0` for this one test and the marker's in it for the arrival test lower
/// down.
pub const NAVIGATOR_REPICK_DISTANCE: f32 = 15_000.0;

/// **How close manoeuvre 12 has to get to a waypoint to step to the next**,
/// `3,000` at `0x10088314`.
///
/// The same figure as [`REPOSITION_STANDOFF`] and the same field, which is why
/// the arm arrives exactly where the throttle rule has already tapered it to a
/// stop.
pub const NAVIGATOR_ARRIVAL: f32 = REPOSITION_STANDOFF;

/// Draw the next manoeuvre from the table.
///
/// The two arms of the chain, both recovered:
///
/// - **no previous manoeuvre** — draw uniformly over the table's opening rows and
///   take the row's own id;
/// - **a previous one** — find its row, draw uniformly over that row's successors.
///   A previous manoeuvre the table does not list falls back to **row zero**
///   rather than to no manoeuvre.
///
/// Returns [`NONE`] for a table with nothing to draw from, which is every class
/// with no manoeuvres.
#[must_use]
pub fn draw(table: &ManoeuvreTable, previous: i16, random: &mut ClassicRandom) -> i16 {
    if previous == NONE {
        let rows = table.opening_rows();
        if rows.is_empty() {
            return NONE;
        }
        let index = random.modulo(rows.len() as i32).max(0) as usize;
        return rows[index.min(rows.len() - 1)].id;
    }
    let row = match table.row(previous) {
        Some(row) => row,
        None => match table.rows.first() {
            Some(first) => first,
            None => return NONE,
        },
    };
    if row.successors.is_empty() {
        return NONE;
    }
    let index = random.modulo(row.successors.len() as i32).max(0) as usize;
    row.successors[index.min(row.successors.len() - 1)]
}

/// The two substitutions the selection applies to a drawn manoeuvre.
///
/// - **3 becomes 2** when the torso-pan limit is below the circling threshold —
///   the same manoeuvre without the strafe;
/// - **5 becomes 0 when the actor is standing on the ground**, `0x10062D5A`:
///   `if chosen == 5 and actor[+0x78] != 0: chosen = 0`.
///
/// **The second one has nothing to do with jump jets, and this note said twice
/// that it did.** It first named `ai[0x1E]`, corrected 2026-09-11 to `+0x78`
/// with the meaning left open; `+0x78` is **the ground flag** — cleared at
/// `0x100395AA` and set at `0x10039645` whenever the feet were at or below the
/// support, which is [`crate::mech::MechState::supported`] and has been
/// documented as that offset in `mech-movement.md` the whole time. Read the
/// sense off the branch rather than off the name and everything falls into
/// place: manoeuvre 5 survives the draw **only for an actor that is already in
/// the air**, its own body ends the moment the actor lands, and the one thing
/// that asks for it is manoeuvre 9's jump, one time in four, at the tick it
/// leaves the ground.
///
/// So *the actor carries no jump jets* was never a condition of this
/// substitution, and `StandIns::ai_actors_have_jump_jets` — a mission-wide
/// `false` written to stand in for it — was standing in for something that does
/// not exist. Whether an actor may jump is asked by [`can_jump`], out of its
/// own chassis, every time an arm wants the jets.
///
/// The two remaining substitutions in the recovered code are conditions on the
/// *target solution* rather than on the actor and belong to the caller: manoeuvre
/// 4 is refused outright when the actor is not within its close range or its
/// skill flag is clear, and becomes 0 when the bearing exceeds the torso limit.
#[must_use]
pub fn substitute(drawn: i16, torso_pan_limit_degrees: f32, actor_is_supported: bool) -> i16 {
    let mut chosen = drawn;
    if chosen == 3 && torso_pan_limit_degrees < CIRCLING_TORSO_LIMIT_DEGREES {
        chosen = 2;
    }
    if chosen == JUMP_ATTACK && actor_is_supported {
        chosen = 0;
    }
    chosen
}

/// What the unstick's own state looks like at the moment it is initialised,
/// `0x1006308F`.
///
/// The three fields are the three conditions of arm 10's branch and nothing
/// else, which is why this is a parameter rather than something
/// [`initialise`] could work out.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct UnstickContext {
    /// Movement `+0xDD8` is non-zero: the actor is still in contact.
    pub still_colliding: bool,
    /// `+0x1C6` is `10`: the arm that ended last was already the unstick, so
    /// this is a second attempt rather than a first.
    pub retrying: bool,
    /// The collision partner handle at actor `+0x7C` is `-1`, so what was hit
    /// was **world geometry and not another actor**. The handle is cleared at
    /// the top of every update, at `0x10038FA2`, before anything reads it.
    pub partner_is_world: bool,
}

/// The unstick's first deadline, `0x5A8` — 1,448 ticks, about eight seconds.
/// The attempt that reverses.
pub const UNSTICK_REVERSE_TICKS: i32 = 0x5A8;
/// Its second, `0x2D4` — half as long, and forwards. See [`initialise`].
pub const UNSTICK_RETRY_TICKS: i32 = 0x2D4;

/// What [`initialise`] settles for a freshly chosen manoeuvre.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct ManoeuvreInit {
    pub deadline_tick: i32,
    pub parameter: i32,
    pub phase: i32,
    /// Whether the arm sets `REVERSE_DIRECTION`, the drive record's byte
    /// `+0x30`. **Arms 8 and 10 both do**, at `0x10062FDF` and `0x100630BC`,
    /// and their shared teardown case at `0x10063294` clears it. See
    /// [`suppresses_avoidance`] for what the byte is actually read for.
    pub reverse_direction: bool,
    /// Whether the arm zeroes the drive's throttle before it starts, drive
    /// `+0x08`. **Only manoeuvre 4**, `0x10062EDC`.
    pub zeroes_throttle: bool,
    /// Whether the arm zeroes the drive's leg yaw, drive `+0x0C`. **Manoeuvres
    /// 4, 9 and 11**, at `0x10062EE9`, `0x10063076` and `0x10062F2B`.
    pub zeroes_yaw: bool,
    /// Whether the arm holds the jump button down from the moment it starts,
    /// drive `+0x1D` through `0x100643D0`.
    ///
    /// **Manoeuvres 4 and 11 do**, at `0x10062F03` and `0x10062F73`, which is
    /// the half of those two arms this project left out when it built them:
    /// *stand and shoot* is really *jump and shoot*. Manoeuvre 4 asks for no
    /// direction at all, so it goes straight up; manoeuvre 11 takes
    /// [`Self::jump_direction`] with it.
    pub requests_jets: bool,
    /// The directional jet the arm latches, drive bytes `+0x1E`..`+0x21`.
    ///
    /// **Only manoeuvre 11**, and always the same one. `0x10062F42` picks the
    /// right jet when the arm parameter is `0` or `2` and the forward jet
    /// otherwise — and the initialiser has **already cleared the parameter** at
    /// `0x10062E0C`, thirty instructions earlier and before the dispatch, so
    /// the forward arm is unreachable and every actor in manoeuvre 11 jumps to
    /// its right.
    pub jump_direction: Option<crate::movement::JumpDirection>,
    /// Whether the arm seeds [`ManoeuvreState::previous_distance`] from the
    /// distance at selection. **Only manoeuvre 5**, `0x10062F99`.
    pub seeds_closing_rate: bool,
    /// Whether the arm plants its cross of waypoints at selection rather than
    /// waiting for its own timer. **Only manoeuvre 12**, `0x10063105`.
    ///
    /// Its case does two things and this is the second: the deadline, then
    /// `0x1000B101` outright, with no distance test in front of it. The eight
    /// -second test in the body only governs the *re*-pick, so an actor picks up
    /// a route the moment the arm is selected however close its enemy is.
    pub plants_a_cross: bool,
}

/// How long a freshly chosen manoeuvre may run, and what its parameter starts at.
///
/// Every arm gets [`DEFAULT_DEADLINE_TICKS`] first and then overrides it, so an
/// arm with no case of its own runs for fifty seconds. The two arms that draw
/// here consume the random table, which is why this takes it.
///
/// **The unstick is two attempts and not one**, which this project ran without
/// until the arm was read out of `0x1006308F`. The first backs out for
/// [`UNSTICK_REVERSE_TICKS`]. If that ends with the actor **still colliding**,
/// with the previous manoeuvre **already the unstick**, and with the thing it is
/// against **not an actor**, the second runs half as long and does *not* set
/// `REVERSE_DIRECTION` — it goes the other way. Against a wall that is the whole
/// idea: backing out of one face can press you into another, so the retry drives
/// forward instead.
#[must_use]
pub fn initialise(
    manoeuvre: i16,
    tick: i32,
    random: &mut ClassicRandom,
    unstick: UnstickContext,
) -> ManoeuvreInit {
    let mut init = ManoeuvreInit {
        deadline_tick: tick + DEFAULT_DEADLINE_TICKS,
        ..ManoeuvreInit::default()
    };
    match manoeuvre {
        0 => init.deadline_tick = tick + (random.modulo(5) + 8) * DEADLINE_SECOND_TICKS,
        1 => {
            init.deadline_tick = tick + 0xE24;
            init.phase = -1;
        }
        // The circle's direction: `(rand_mod(2) != 0 ? 2 : 0) - 1`, so exactly
        // plus or minus one, drawn once and kept until the manoeuvre ends.
        3 => init.parameter = if random.modulo(2) != 0 { 1 } else { -1 },
        4 => {
            init.deadline_tick = tick + 0x389;
            init.zeroes_throttle = true;
            init.zeroes_yaw = true;
            init.requests_jets = true;
        }
        JUMP_ATTACK => init.seeds_closing_rate = true,
        8 => {
            init.deadline_tick = tick + (random.modulo(11) + 10) * DEADLINE_SECOND_TICKS;
            init.reverse_direction = true;
        }
        UNSTICK => {
            if unstick.still_colliding && unstick.retrying && unstick.partner_is_world {
                init.deadline_tick = tick + UNSTICK_RETRY_TICKS;
            } else {
                init.deadline_tick = tick + UNSTICK_REVERSE_TICKS;
                init.reverse_direction = true;
            }
        }
        JUMP_OVER => init.zeroes_yaw = true,
        11 => {
            init.deadline_tick = tick + 0x16A;
            init.zeroes_yaw = true;
            init.requests_jets = true;
            init.jump_direction = Some(crate::movement::JumpDirection::Right);
        }
        NAVIGATOR => {
            init.deadline_tick = tick + 0x46B4;
            init.plants_a_cross = true;
        }
        13 => init.deadline_tick = tick + 0x46B4,
        _ => {}
    }
    if manoeuvre == 13 {
        init.parameter = random.modulo(16);
    }
    init
}

/// The unstick, and the arm a collision forces.
pub const UNSTICK: i16 = 10;

/// The request value that is **not** a manoeuvre: withdraw, `0x10062729`.
///
/// The selection's request arm dispatches on it at `0x10062AF0` and takes the
/// other branch entirely — `0x1000AF67(actor, 4, the saved enemy, 0)`, a change
/// into AI state `4`, *flee*, with `+0x17E = 1` beside it. So the field carries
/// two kinds of thing and the sentinel is how they are told apart.
pub const WITHDRAWAL_REQUEST: i32 = -2;

/// The odds the last resort tries one more attack before it gives up, `0x4` at
/// `0x100626A0`.
pub const LAST_RESORT_ATTACK_ODDS: i32 = 4;
/// The range the last resort's withdrawal roll is drawn over, `0x64` at
/// `0x100626EB`.
pub const LAST_RESORT_ROLL: i32 = 100;

/// What an actor decides when it has nothing left to shoot with.
///
/// **This is the only route to manoeuvre 6 and to the withdrawal**, and it runs
/// after the arm has been dispatched rather than during the selection —
/// `0x1006263C`-`0x10062733`, on the tail of `0x10062270`. Its own guards are
/// the caller's: the movement gate is not zero, the Mech **has weapons and none
/// of them can fire** ([`crate::mech::MechState::is_out_of_ammunition`]), the
/// running arm does not [`commits_to_its_move`], the running arm is not already
/// the suicide run, and the actor is not already fleeing.
///
/// Then:
///
/// ```text
/// if rand_mod(4) != 0 and previous != 5 and can_jump(actor, heat < 40):
///     request = 4            /* jump and shoot, one more time */
///     phase   = 1            /* which makes the selection after that one pick 5 */
/// else:
///     request = rand_mod(100) <= withdrawal_threshold ? -2 : 6
///     if the pilot is not elite:  request = -2
/// ```
///
/// **So a dry Mech either jumps in for one more pass, runs, or rams.** The
/// jump-and-shoot arm is three times in four, and the `+0x1D8 = 1` beside it is
/// what queues the close jump behind *that* — a second route into manoeuvre 5,
/// separate from manoeuvre 9's.
///
/// `elite` is the skill flag bit 5, [`SkillFlags::bit5_elite`], and a clear one
/// forces the withdrawal: **the worst pilots always run**, where a good one may
/// ram. `withdrawal_threshold` is the actor's own `+0x1AC`.
#[must_use]
pub fn last_resort(
    previous: i16,
    may_jump: bool,
    elite: bool,
    withdrawal_threshold: i32,
    random: &mut ClassicRandom,
) -> (i32, bool) {
    if random.modulo(LAST_RESORT_ATTACK_ODDS) != 0 && previous != JUMP_ATTACK && may_jump {
        return (4, true);
    }
    let roll = random.modulo(LAST_RESORT_ROLL);
    let asked = if roll <= withdrawal_threshold {
        WITHDRAWAL_REQUEST
    } else {
        i32::from(SUICIDE_RUN)
    };
    (if elite { asked } else { WITHDRAWAL_REQUEST }, false)
}

/// **The suicide run, manoeuvre 6**: close flat out and set the self-destruct.
///
/// `0x100639A8`, and it is three lines:
///
/// ```text
/// retarget(actor, target)
/// if the avoidance pass cleared, or what it is avoiding IS the target:
///     steer(actor)                              /* computed and discarded */
///     drive[+0x08] = throttle(actor, 0.0)       /* no standoff at all */
/// if the range to the target <= 2000:
///     drive[+0x44] = 1                          /* SELF_DESTRUCT */
///     return 1                                  /* and the arm ends */
/// ```
///
/// **The throttle's standoff is zero**, where every other steering arm hands
/// the helper a distance to taper to, so this one closes the whole way in. And
/// the avoidance condition is the opposite shape to everybody else's: the arm
/// drives *through* whatever the pass found when the thing it found is the
/// target itself, which is what it means to ram something.
///
/// **`drive[+0x44]` is `SELF_DESTRUCT`.** `0x1003A593` reads it in the control
/// update's `RUNNING` arm, arms `+0xDBC = now + 0x16A` and puts the lifecycle
/// into [`crate::movement::power::SELF_DESTRUCTING`]; two seconds later
/// `0x1003B425` runs the destruction handler. So the arm's ending is the Mech
/// blowing itself up next to what it was shooting at.
///
/// **No table can draw it.** Its only successor is itself and the opening draw
/// cannot reach it, so the sole route in is the last-resort block — see
/// [`last_resort`].
pub const SUICIDE_RUN: i16 = 6;

/// The range manoeuvre 6 sets the self-destruct at, `[0x10088310]` at
/// `0x10063A1A`.
///
/// **The same constant as [`HOLD_GIVE_UP_MARGIN`]**, put to a second job: two
/// thousand is arm 4's height above its target and manoeuvre 6's range to it.
/// Named twice because they are two rules, and `0x10088310` is one word.
pub const SUICIDE_TRIGGER_RANGE: f32 = 2_000.0;

/// The standoff manoeuvre 6 hands the throttle helper: none.
pub const SUICIDE_STANDOFF: f32 = 0.0;

/// Whether an arm rams its target rather than stopping short of it.
#[must_use]
pub fn rams(manoeuvre: i16) -> bool {
    manoeuvre == SUICIDE_RUN
}

/// The close jump, manoeuvre 5, and the only arm the selection can refuse for a
/// reason about the actor rather than about the draw. See [`substitute`].
pub const JUMP_ATTACK: i16 = 5;
/// The jump over, manoeuvre 9: jets, hold, land. The only thing that ever asks
/// for [`JUMP_ATTACK`].
pub const JUMP_OVER: i16 = 9;

/// **Whether an arm flies rather than walks.** Manoeuvres 5 and 9, and neither
/// writes a throttle or a leg yaw at any point — see [`holds_its_drive`].
#[must_use]
pub fn jumps(manoeuvre: i16) -> bool {
    matches!(manoeuvre, JUMP_ATTACK | JUMP_OVER)
}

/// The jump charge an arm needs before it will ask for the jets, `0x10064EAB`.
///
/// The charge is [`crate::mech::MechState::jump_fuel`], the movement object's
/// `+0xDF4`, and the comparison is against the raw figure rather than a
/// fraction of it.
pub const JUMP_CHARGE_MINIMUM: i32 = 6;

/// How much jump thrust a chassis has to have for [`can_jump`] to say yes,
/// `[0x100882F4]` at `0x10064ECE`.
///
/// The test is `fabs(+0xE20) >= 1e-7`, and `+0xE20` is
/// [`crate::mech::MechState::jump_acceleration`] — derived from the rating at
/// construction, reduced a jet's share at a time by a critical and zeroed
/// outright when the gyro goes. **So this is the "does this actor have working
/// jets" test**, and it answers no for a chassis whose rating is zero and for
/// one that has lost them, neither of which a mission-wide flag could.
pub const JUMP_IDLE_THRUST: f32 = 1.0e-7;

/// The heat an actor has to be under before it will jump, `0x28` at
/// `0x10063BD8` and `0x10063EED`.
pub const JUMP_HEAT_LIMIT: i32 = 0x28;
/// And the tighter one it has to be under before manoeuvre 9 will queue
/// [`JUMP_ATTACK`] behind itself, `0x14` at `0x10063C25`.
pub const JUMP_FOLLOW_UP_HEAT_LIMIT: i32 = 0x14;

/// **Whether an actor may fire its jets at all**, `0x10064E99`, which is three
/// conditions and the one place the question is asked.
///
/// ```text
/// charge >= 6  and  fabs(thrust) >= 1e-7  and  ftol(heat) < limit
/// ```
///
/// The heat truncates rather than rounds, because the original converts it with
/// `ftol` before the comparison.
#[must_use]
pub fn can_jump(jump_fuel: i32, jump_thrust: f32, heat: f32, heat_limit: i32) -> bool {
    jump_fuel >= JUMP_CHARGE_MINIMUM
        && jump_thrust.abs() >= JUMP_IDLE_THRUST
        && (heat as i32) < heat_limit
}

/// **How far above an actor its target has to be before manoeuvre 9 will
/// jump**, `[0x10088330]` at `0x10064296`.
///
/// A height rather than a range; see [`TARGET_POSITION_FIELDS`].
pub const JUMP_OVER_MARGIN: f32 = 800.0;

/// **Whether manoeuvre 9's opening phase asks for the jets**, `0x1006423A`, and
/// what it is jumping *over*.
///
/// ```text
/// the working target is an actor        /* +0xDC's family is 0x200 */
/// and the line to it is blocked         /* 0x10064B58 says no */
/// and target_y - 800 > actor_y
/// and the jump charge is not the negative sentinel
/// ```
///
/// **`0x10064B58` is a segment cast and the arm wants it to fail.** It casts
/// from the actor out to the target's range and answers *clear* when it meets
/// nothing at all or when the first thing it meets **is** the target — anything
/// else in the way is a `0`. So the arm fires its jets when something stands
/// between it and an enemy it is well inside its standoff of, which is what
/// makes it a jump *over* rather than a jump *at*.
#[must_use]
pub fn jumps_over_an_obstacle(
    target_is_an_actor: bool,
    line_is_clear: bool,
    target_height: f32,
    actor_height: f32,
    charge_is_operable: bool,
) -> bool {
    target_is_an_actor
        && !line_is_clear
        && target_height - JUMP_OVER_MARGIN > actor_height
        && charge_is_operable
}

/// **The one way an actor ever reaches manoeuvre 9**, `0x10062B6A`-`0x10062C0D`,
/// which sits in front of the table draw and replaces it outright.
///
/// No row of any shipped table lists `9` as a successor and the opening draw
/// cannot reach it, so without this block the jump is unselectable — which is
/// how it stayed unbuilt without anyone noticing it was also unreachable.
///
/// ```text
/// if the saved enemy is not an actor:            return 0
/// if can_jump(heat < 20) and skill bit 1
///    and jumps_over_an_obstacle(...)
///    and the line at the target's height is clear:
///        chosen = previous == 0 ? 9 : 0
///        if chosen == 0 and rand_mod(2) != 0:  chosen = 8
///        return chosen
/// ```
///
/// **The two line casts are at different heights and want opposite answers**,
/// which is the part that only makes sense once the fields are heights: the
/// jump-over test casts level with the **actor** and wants something in the
/// way, and this one casts level with the **target** and wants nothing. Together
/// they are *blocked down here, clear up there* — which is what a thing worth
/// jumping over looks like.
///
/// `previous` is [`ManoeuvreState::previous`], so the jump follows manoeuvre 0
/// and nothing else; after any other arm the same conditions give a coin flip
/// between standing off and charging.
#[must_use]
pub fn jump_gate(
    saved_enemy_is_an_actor: bool,
    may_jump: bool,
    precise: bool,
    jumps_over: bool,
    line_at_target_height_is_clear: bool,
    previous: i16,
    random: &mut ClassicRandom,
) -> Option<i16> {
    if !saved_enemy_is_an_actor {
        return Some(0);
    }
    if !(may_jump && precise && jumps_over && line_at_target_height_is_clear) {
        return None;
    }
    if previous == 0 {
        return Some(JUMP_OVER);
    }
    Some(if random.modulo(2) != 0 { 8 } else { 0 })
}

/// How long manoeuvre 9 holds the jets once phase 0 has let go, `0xB5` at
/// `0x10063C58` — the same legacy second the deadlines are quoted in.
pub const JUMP_HOLD_TICKS: i32 = DEADLINE_SECOND_TICKS;
/// The draw that queues [`JUMP_ATTACK`] behind the jump: one in four,
/// `0x10063C37`.
pub const JUMP_FOLLOW_UP_ODDS: i32 = 4;

/// The range manoeuvre 5 stops jetting at, `[0x1008831C]` at `0x10063E63`.
///
/// **The comparison is the other way round from the way this arm was first
/// written up.** `test ah, 0x41` after the compare branches to the *other* arm
/// when the distance is at or under the constant, so the jets-and-direction
/// block is the one that runs while the target is **further** than 1,000 units
/// and the cut-the-jets block runs once the actor is inside it. Manoeuvre 5 is
/// therefore a jump *approach* — fly at the enemy and stop on arrival — rather
/// than the close-in attack the range made it look like.
pub const JUMP_ATTACK_RANGE: f32 = 1_000.0;

/// The multiple of the torso-pan limit manoeuvre 5's direction band closes at,
/// `[0x10088318]`.
pub const JUMP_ATTACK_WIDE_MULTIPLE: f32 = 3.0;

/// The range manoeuvre 5 switches its closing-rate threshold at,
/// `[0x10088320]`.
///
/// Inside the switch the bar is low and beyond it four times higher, so the
/// same closing speed reads as *fast* near the enemy and *slow* far from it.
/// **Both arms are live**, which they would not be if the range test above were
/// the way round it was first read: inside a thousand units the `6,000`
/// comparison could only ever take one of them.
pub const JUMP_ATTACK_SWITCH_DISTANCE: f32 = 6_000.0;
/// The closing rate manoeuvre 5 calls fast inside
/// [`JUMP_ATTACK_SWITCH_DISTANCE`], `0x10063EA2`.
pub const JUMP_ATTACK_CLOSING_NEAR: i32 = 9;
/// And beyond it, `0x10063E99`.
pub const JUMP_ATTACK_CLOSING_FAR: i32 = 0x24;

/// **Whether manoeuvre 5 is still flying at its target**, `0x10063E63`.
///
/// A rule rather than a comparison at the call site because the polarity is the
/// correction: the arm jets while the target is **beyond**
/// [`JUMP_ATTACK_RANGE`] and cuts them inside it, where its first write-up had
/// it the other way about and called it a close-in attack.
#[must_use]
pub fn jump_attack_is_flying(distance: f32) -> bool {
    distance > JUMP_ATTACK_RANGE
}

/// **Which way manoeuvre 5 points its jets**, `0x10063E1C`-`0x10063ED7`.
///
/// `wide` is a band rather than a threshold: the bearing has to sit **outside**
/// the torso's own pan reach and within [`JUMP_ATTACK_WIDE_MULTIPLE`] times it,
/// which is the case where turning the whole Mech with the jets beats panning
/// the torso. The direction is then `wide` when the gap is closing faster than
/// the range's threshold and its opposite when it is not, and it is the
/// **forward/backward** pair of jets rather than the sideways one —
/// `0x10064D0F` writes drive bytes `+0x20` and `+0x21`, which
/// [`crate::movement::JumpDirection`] names `Forward` and `Backward`.
///
/// `closing_rate` is units per tick and positive while the gap shrinks; see
/// [`ManoeuvreState::previous_distance`].
#[must_use]
pub fn jump_attack_is_forward(
    bearing_degrees: f32,
    torso_pan_limit_degrees: f32,
    distance: f32,
    closing_rate: f32,
) -> bool {
    let yaw = bearing_degrees.abs();
    let limit = torso_pan_limit_degrees;
    let wide = yaw > limit && JUMP_ATTACK_WIDE_MULTIPLE * limit > yaw;
    let threshold = if distance <= JUMP_ATTACK_SWITCH_DISTANCE {
        JUMP_ATTACK_CLOSING_NEAR
    } else {
        JUMP_ATTACK_CLOSING_FAR
    };
    if (threshold as f32) < closing_rate {
        wide
    } else {
        !wide
    }
}

/// **The height manoeuvre 9's landing hold stops working above**,
/// `[0x10088334]` at `0x10064326` — the actor's own `+0x54`, not a range.
pub const DESCENT_HOLD_CEILING: f32 = 20_000.0;
/// Fall faster than this and the jets go back on, `[0x10088338]`.
pub const DESCENT_HOLD_SPEED: f32 = -13.730_763;
/// Rise past this and they come off, `[0x10088340]`.
pub const DESCENT_RELEASE_SPEED: f32 = -12.115_379;

/// **The landing hold**, `0x100642D5`, which is what makes a jumping actor come
/// down softly instead of dropping.
///
/// Given the jets' current request it answers what the request should become:
/// on while the descent is faster than [`DESCENT_HOLD_SPEED`], off once it is
/// slower than [`DESCENT_RELEASE_SPEED`], and unchanged in the band between —
/// so the two constants are a hysteresis rather than one threshold. Beyond
/// [`DESCENT_HOLD_CEILING`] it leaves the request alone entirely.
///
/// The caller runs it only for an actor with thrust to spend and a jump under
/// way; the original's guards for that are the charge not being the negative
/// sentinel and `+0xE20` being non-zero, and it returns the ground flag either
/// way, which is how manoeuvre 9's last phase knows it has landed.
///
/// **Three other arms call it and throw the answer away.** Dispatch cases 7, 8
/// and 12 run it before their bodies (`0x1006257D`, `0x100625AA`,
/// `0x10062605`); none of the three ever asks for the jets, so for them it is
/// dormant, and it is not reproduced there.
#[must_use]
pub fn landing_hold(requested: bool, actor_height: f32, vertical_speed: f32) -> bool {
    if actor_height >= DESCENT_HOLD_CEILING {
        return requested;
    }
    if vertical_speed < DESCENT_HOLD_SPEED {
        return true;
    }
    if vertical_speed > DESCENT_RELEASE_SPEED {
        return false;
    }
    requested
}

/// **Arms that write no drive command at all**, so an actor in one holds
/// whatever throttle and yaw the previous arm left it.
///
/// **Arms 4, 5, 9 and 11**, and none of them asks the throttle helper
/// `0x1000A20B` or runs the avoidance pass `0x100643E1`, where every other
/// steering arm does both. Manoeuvre 9's middle phase and manoeuvre 6 both
/// *compute* a steering yaw and drop it on the floor, which is not the same
/// thing and is why this is a list rather than a test of what they call.
///
/// Arms 4 and 11, `0x10063CD3` and `0x10063D30`, are the same three calls:
/// retarget, take the raw bearing (`0x1000AC7D`, not the steering helper), and
/// aim and fire. Arms 5 and 9 add the jets and nothing that touches the legs.
///
/// **The four are exactly [`commits_to_its_move`]'s four**, which is worth
/// stating because the two lists come from different places — this one from
/// what the bodies call, that one from the initialiser's own jump table — and
/// agreeing is the evidence rather than the definition. What the four have in
/// common is now plain: **all four fire the jump jets.** Arms 4 and 11 hold the
/// button from their initialiser and arms 5 and 9 work it from their bodies, so
/// an actor in any of them is in the air or trying to be, and the legs having
/// nothing to say about it is the point.
///
/// Both of the short ones end early as well as on their deadline: arm 4 once
/// the gap has opened past its standoff by [`HOLD_GIVE_UP_MARGIN`], arm 11
/// never — it runs its `0x16A` out.
///
/// **Cases 5 and 11 are out of order in the dispatch and in their bodies'
/// address order**, and arm 11's body is a near-identical twin of arm 4's, so a
/// reading that walks either column in order swaps them. See
/// `docs/behavior/ai-targeting-and-navigation.md`, *The arm map*.
#[must_use]
pub fn holds_its_drive(manoeuvre: i16) -> bool {
    matches!(manoeuvre, 4 | JUMP_ATTACK | JUMP_OVER | 11)
}

/// **How far above its target arm 4 climbs before it gives up**,
/// `[0x10088310]` at `0x10063D10`.
///
/// The comparison is `target_y + 2000 <= actor_y`, and this constant was read
/// as a **range** margin until the two fields it compares were settled from
/// their writer — see [`TARGET_POSITION_FIELDS`]. Arm 4 holds the jump button
/// down from its initialiser, so what ends it early is the actor having flown
/// two thousand units above what it is shooting at, which is a ceiling and not
/// a standoff.
///
/// Reading it as a range made the arm abandon on the tick it was selected
/// whenever the actors started far apart, which is what
/// `manoeuvre_diagnostic` measured as four opportunities in twenty thousand
/// ticks across eleven actors.
pub const HOLD_GIVE_UP_MARGIN: f32 = 2_000.0;

/// **What the AI object's `+0x50`/`+0x54`/`+0x58` and `+0xC8`/`+0xCC`/`+0xD0`
/// are**, settled 2026-09-11 from the routine that writes them.
///
/// `0x10067040`-`0x100670B9` forms the target's position minus the actor's,
/// hands the difference to `0x10067CFF`, and files the answers:
///
/// ```text
/// actor[+0xC8], [+0xCC], [+0xD0] = the target's x, y, z
/// actor[+0x50], [+0x54], [+0x58] = the actor's own x, y, z
/// actor[+0xC0] = the distance between them
/// actor[+0xC4], [+0xD4] = the bearing and the elevation
/// ```
///
/// **Three arms and one selection gate were read against the wrong meaning.**
/// The note on arm 4 had `+0xCC` as a standoff drawn from an authored family
/// and `+0x54` as a gap, both marked *probable*; they are the target's **height**
/// and the actor's own. The authored family was real but belongs to a different
/// object: `0x1006EA10` bulk-converts a spawn template's `+0xBC`..`+0xE8` with
/// `fild`, and the live actor's copies of those offsets are overwritten by the
/// target solution on every retarget.
///
/// Everything that reads them reads as a height once they are heights: arm 4
/// stops when it is [`HOLD_GIVE_UP_MARGIN`] above its target, manoeuvre 9 jumps
/// when its target is [`JUMP_OVER_MARGIN`] above it, and the landing hold runs
/// below [`DESCENT_HOLD_CEILING`].
pub const TARGET_POSITION_FIELDS: () = ();

/// Arms that commit to a move and decline to be interrupted by a collision.
///
/// `+0x1EA` on the actor, cleared by the manoeuvre initialiser at `0x10062DD7`
/// for every arm and set to `1` by four of them -- **4, 5, 9 and 11**, read off
/// the initialiser's own jump table rather than guessed. Two of the four are the
/// jump-jet arms and one zeroes both drive controls before it starts, so what
/// they have in common is that they are driving themselves through something.
///
/// Both readers of the field use it the same way: decline to interfere. That is
/// as far as the name goes here, because the field has no store outside these
/// four arms to argue from.
#[must_use]
pub fn commits_to_its_move(manoeuvre: i16) -> bool {
    matches!(manoeuvre, 4 | 5 | 9 | 11)
}

/// Whether a standing collision ends the running manoeuvre and forces the
/// unstick, `0x10065453`.
///
/// **This is the consequence manoeuvre 8 was missing.** The charge sets the
/// throttle to the axis maximum with no reference to distance, and the only
/// thing that ends it short of its ten-to-twenty-second deadline is running into
/// something. Its own body returns the collision counter as its result at
/// `0x10063A7B`, so the arm abandons itself; and the selector calls this from two
/// places, one that ends whatever is running (`0x1006273F`) and one inside the
/// draw that replaces the drawn arm with `10` (`0x10062B53`).
///
/// Four conditions, and the three guards each stop a different loop:
///
/// - the collision counter is not zero;
/// - the drive is **not already reversing**, `+0x30` on the drive control --
///   the unstick reverses, so an actor already backing out is left to it;
/// - the running arm has not [`commits_to_its_move`];
/// - the running arm **is not already the unstick**, or a collision that lasts
///   longer than one update would restart it on every one of them and it would
///   never get far enough to unstick anything.
///
/// Both call sites first test the actor's raw class against `1`, so **only a
/// Mech is unstuck this way**; every other class runs its arm to the deadline.
#[must_use]
pub fn collision_forces_unstick(collided: bool, reversing: bool, current: i16) -> bool {
    collided && !reversing && !commits_to_its_move(current) && current != UNSTICK
}

/// Whether an arm ignores its standoff and runs the throttle wide open.
///
/// **Only manoeuvre 8 does**, and it is four instructions: aim with the yaw rule,
/// then store `1/64` — the axis maximum — into the drive's throttle field with no
/// reference to the target's distance at all. Every other steering arm asks the
/// throttle rule, which tapers to zero inside the standoff.
///
/// So this is the charge, and it is the arm an engaged actor reaches most: the
/// Mech table lists 8 as a successor of 2, 3, 4, 5 and 7, which is most of the
/// chain.
///
/// **Its init also sets `REVERSE_DIRECTION`**, and so does the unstick's, and
/// in both builds that byte reverses a Mech's drive through its gait: the
/// charge walks backward from its target at half speed, facing it (lane
/// r-standoff's read, 2026-12-07). This project hands it the drive under
/// `RULE` 124 ([`crate::ai_backoff`]); under the rule before it drives
/// forward, and the byte only does what [`suppresses_avoidance`] says.
///
/// **The unstick runs wide open too**: its body `0x10063F54` stores the same
/// `1/64` at `0x10063FCE`. So arms 8 and 10 command the identical throttle, and for a Mech
/// on the recovered rules they differ only in what they *decline* to do — the
/// unstick asks for no jump, runs no avoidance, and does not abandon on contact.
#[must_use]
pub fn runs_wide_open(manoeuvre: i16) -> bool {
    matches!(manoeuvre, 8 | UNSTICK)
}

/// Whether `REVERSE_DIRECTION` being set switches the obstacle-avoidance pass
/// off, which is **the only thing in the simulation that reads the byte for
/// steering**.
///
/// A resynced sweep of the whole of `.text` finds three **steering-side** reads
/// of drive byte `+0x30`:
///
/// - `0x10064437`, the head of the avoidance pass `0x100643E1`, which returns
///   "nothing avoided" outright when the byte is set;
/// - `0x10063F6F`, the unstick's own body, taking the same decision inline;
/// - `0x1006546B`, the forced-unstick test, declining to re-force an arm on an
///   actor that is already backing out.
///
/// There is a fourth read and it is **not** steering: `0x10028BA5`, in the
/// throttle-band helper, which sets the actor's reverse state `+0x88` to `2`
/// from it — and then copies `+0x88` into the reverse mode `+0x84` **only for
/// raw class 4**, at `0x10028BCE`. That is the coupling
/// `docs/behavior/mech-movement.md` describes, confirmed at instruction level.
///
/// **That last sentence's conclusion was wrong** (lane r-standoff, 2026-12-07,
/// both builds): for a Mech the requested gait `+0x88` is what the walk cycle
/// carries into `+0x84` (`0x1000DC68`, reference run 0005), so the byte does
/// reach a Mech's drive, once the cycle reaches its reverse node, and the drive
/// halves and negates the speed at `0x1003AFF2`. This project hands the byte to
/// the drive under `RULE` 124; see [`crate::ai_backoff`].
#[must_use]
pub fn suppresses_avoidance(reverse_direction: bool) -> bool {
    reverse_direction
}

/// Whether an arm ends itself on contact, out of its **own body's** return
/// value rather than through [`collision_forces_unstick`].
///
/// **Only the charge, and the two paths are not interchangeable.** Arm 8's body
/// reads the collision counter at `0x10063A7B`, returns it, and the dispatch case
/// at `0x100625C3` sets the abandon flag on a non-zero result. The selector's own
/// test at `0x1006273F` cannot do this job for it: that test declines whenever
/// `REVERSE_DIRECTION` is set, and arm 8's init sets it — so the charge is
/// permanently outside the forced unstick and would never end on contact at all
/// if its body did not end itself.
///
/// This project ran both through one call until the reversing guard was wired,
/// at which point the charge stopped ending on collisions outright — which is
/// what separated them. Arm 10's dispatch case at `0x100625EE` tests no return
/// value, so the unstick never ends itself: it runs its deadline out.
#[must_use]
pub fn abandons_on_contact(manoeuvre: i16) -> bool {
    manoeuvre == 8
}

/// The throttle demand manoeuvre 8 writes, on this project's normalised scale.
///
/// The original stores `1/64` into the drive field, which is that axis's maximum
/// — see [`crate::ai::AI_FULL_THROTTLE`] — so normalised it is exactly one.
pub const WIDE_OPEN_THROTTLE: f32 = 1.0;

/// **How far out a planted cross of markers sits**, `0x1000B101` reading
/// `0x1000A18F`, and the constant is not the one the routine looks like it
/// answers.
///
/// `0x1000A18F` switches on the handle's family and is meant to answer a
/// preferred distance per family: a marker's own radius, `15,000` for an actor,
/// `10,000` for a static. **The actor arm has no jump at the end of it.** It
/// writes `0x466A6000` into the local and falls straight into the static arm,
/// which overwrites it with `0x461C4000` — so an actor and a static both answer
/// `10,000` and the fifteen-thousand store is dead. Read as a `switch` it says
/// one thing and executed it says another, which is the whole of why the
/// constant is checked rather than its shape.
///
/// Two things sit on top of it, both from the callers rather than the helper:
/// `0x1000B101` **overwrites** the answer with `25,000` on the static arm, so a
/// cross around a building is wider than one around a Mech; and the helper
/// floors whatever it produced at `100`, which is also what a handle in no
/// family answers.
#[must_use]
pub fn marker_cross_radius(family: Option<crate::ai::TargetFamily>, marker_radius: f32) -> f32 {
    let radius = match family {
        Some(crate::ai::TargetFamily::NavigationMarker) => marker_radius,
        // The fall-through: both arms end on the static's constant.
        Some(crate::ai::TargetFamily::Actor) => CROSS_RADIUS_FALLING_THROUGH,
        // And the static's caller replaces it outright, which is the one place
        // the two families differ.
        Some(crate::ai::TargetFamily::StaticWorldObject) => CROSS_RADIUS_STATIC,
        None => CROSS_RADIUS_FLOOR,
    };
    radius.max(CROSS_RADIUS_FLOOR)
}

/// What `0x1000A18F` answers for an actor **and** for a static, `0x461C4000` at
/// `0x1000A1DD`. See [`marker_cross_radius`] for why there is only one.
pub const CROSS_RADIUS_FALLING_THROUGH: f32 = 10_000.0;
/// What `0x1000B101` puts in its place on the static arm, `0x46C35000` at
/// `0x1000B195`.
pub const CROSS_RADIUS_STATIC: f32 = 25_000.0;
/// The floor `0x1000A18F` clamps every answer to, `0x42C80000`, and what a
/// handle in no family answers outright.
pub const CROSS_RADIUS_FLOOR: f32 = 100.0;

/// The distance an arm closes to. Arms with no standoff of their own take the
/// per-object default.
#[must_use]
pub fn standoff(manoeuvre: i16, object_standoff: f32) -> f32 {
    match manoeuvre {
        2 | 3 => CLOSE_STANDOFF,
        1 => SIEGE_STANDOFF,
        // Arms 12 and 13 share arm 7's body, so they share the standoff the
        // body hands the throttle helper — `0x453B8000` at `0x100640A9` and
        // `0x10064183`, the same immediate arm 7 pushes at `0x10063B0F`.
        7 | NAVIGATOR | 13 => REPOSITION_STANDOFF,
        // **Manoeuvre 6 hands the helper nothing to taper to**, `0x100639FA`,
        // which is what makes it a ram rather than another approach.
        SUICIDE_RUN => SUICIDE_STANDOFF,
        _ => object_standoff,
    }
}

/// The range arms 2 and 3 stop closing at, which grows with the actor's speed.
#[must_use]
pub fn give_up_distance(horizontal_speed: f32) -> f32 {
    let ratio = horizontal_speed / GIVE_UP_SPEED_DIVISOR;
    let ratio = if ratio < GIVE_UP_RATIO_FLOOR {
        GIVE_UP_RATIO_FLOOR
    } else {
        ratio
    };
    ratio * GIVE_UP_DISTANCE
}

/// The circle-strafe's yaw contribution this tick, and whether it reverses.
///
/// The reversal is on the clock rather than on the geometry: the sign flips every
/// [`CIRCLE_FLIP_TICKS`] regardless of where the target is, which is what makes
/// the path a weave around the target rather than an orbit of it.
pub fn circle_yaw(state: &mut ManoeuvreState, tick: i32) -> f32 {
    let yaw = state.parameter as f32 * CIRCLE_YAW;
    if state.next_flip_tick <= tick {
        state.parameter = -state.parameter;
        state.next_flip_tick = tick + CIRCLE_FLIP_TICKS;
    }
    yaw
}

/// End the running manoeuvre, remembering it as the one the next draw keys off.
///
/// **`REVERSE_DIRECTION` is cleared here for every arm, and in the original it
/// is not.** `0x10063294` is a teardown case reached only by manoeuvres 8 and
/// 10 — the two that set it — so clearing unconditionally is the same thing:
/// no other arm can have set it, and both of the arms that can share that case.
/// Stated because the shapes differ even though the outcome does not.
pub fn abandon(state: &mut ManoeuvreState) {
    state.previous = state.current;
    state.current = NONE;
    state.deadline_tick = 0;
    state.next_flip_tick = 0;
    state.parameter = 0;
    state.phase = 0;
    state.reverse_direction = false;
    state.previous_distance = 0.0;
    state.destination = None;
}

#[cfg(test)]
mod tests {
    use super::*;

    /// **The charge's missing half.** Arm 8 closes flat out and nothing else
    /// ends it early; a collision does, and the arm that follows is the unstick.
    #[test]
    fn a_collision_ends_the_charge_and_forces_the_unstick() {
        assert!(collision_forces_unstick(true, false, 8));
        assert!(
            !collision_forces_unstick(false, false, 8),
            "no collision, no interruption -- the charge runs to its deadline"
        );
    }

    /// Each guard stops a different loop, so each is asserted on its own.
    #[test]
    fn the_three_guards_each_refuse_for_their_own_reason() {
        // Already reversing: the unstick is itself a reverse.
        assert!(!collision_forces_unstick(true, true, 8));

        // Already unsticking: without this a contact lasting more than one
        // update restarts the arm on every one and it never backs out.
        assert!(!collision_forces_unstick(true, false, UNSTICK));

        // An arm driving itself through something is left alone. Four of the
        // fourteen, read off the initialiser's jump table.
        for arm in [4, 5, 9, 11] {
            assert!(commits_to_its_move(arm), "arm {arm} sets +0x1EA");
            assert!(!collision_forces_unstick(true, false, arm));
        }
        for arm in [0, 1, 2, 3, 6, 7, 8, 10, 12, 13] {
            assert!(!commits_to_its_move(arm), "arm {arm} does not set +0x1EA");
        }
    }

    /// The unstick is reachable from the table as a successor too, so forcing it
    /// is an addition to the chain rather than the only way in — and its own
    /// successors, `[7, 7, 4]`, are what put an actor back into the fight.
    #[test]
    fn the_unstick_keeps_its_place_in_the_chain() {
        let row = MECH.row(UNSTICK).expect("the Mech table lists 10");
        assert_eq!(row.successors, &[7, 7, 4]);
        assert!(
            MECH.opening_rows().iter().all(|row| row.id != UNSTICK),
            "the unstick is never an opening draw"
        );
    }

    /// **The sector is an octant, not a bearing**, and the arithmetic the
    /// decompiler drops is the whole difference.
    ///
    /// Read from the C output the comparison is `bearing >= 8`, which no ordinary
    /// geometry fails — every actor would land in sector 0 and the eight-sector
    /// rule would be dead code. The `FDIV 45.0` and `FADD 0.5` between the call
    /// and the `ftol` make it a rounded octant.
    #[test]
    fn a_sector_is_the_nearest_octant_of_the_targets_facing() {
        assert_eq!(sector_of(0.0), 0, "dead ahead of the target");
        assert_eq!(sector_of(44.0), 1);
        assert_eq!(sector_of(90.0), 2, "the target's right flank");
        assert_eq!(sector_of(180.0), 4, "directly behind it");
        assert_eq!(sector_of(270.0), 6, "its left flank");

        // Rounding, not truncation: 22.5 is the boundary between 0 and 1.
        assert_eq!(sector_of(22.0), 0);
        assert_eq!(sector_of(23.0), 1);

        // The top half-sector wraps to 0 rather than becoming an out-of-range 8.
        assert_eq!(sector_of(338.0), 0);
        assert_eq!(sector_of(359.9), 0);

        // Negative bearings normalise, because the original takes `fmod` of the
        // bearing plus a full turn before it divides.
        assert_eq!(sector_of(-90.0), 6);
        assert_eq!(sector_of(-180.0), 4);
    }

    /// **A besieger is kept out of the target's frontal arc**, and off a sector
    /// somebody already holds.
    #[test]
    fn the_siege_avoids_the_front_and_avoids_stacking() {
        let mut random = ClassicRandom::new();
        let empty = [0u8; SIEGE_SECTORS];

        // The front quarters fall back to the rear quarters, deterministically.
        assert_eq!(claim_sector(1, &empty, &empty, &mut random).0, 3);
        assert_eq!(claim_sector(7, &empty, &empty, &mut random).0, 5);

        // Dead ahead draws between the two flanks and reaches both.
        let mut seen = std::collections::BTreeSet::new();
        for _ in 0..64 {
            seen.insert(claim_sector(0, &empty, &empty, &mut random).0);
        }
        assert_eq!(seen.into_iter().collect::<Vec<_>>(), vec![2, 6]);

        // From the right, the scan runs toward the rear and takes the first free
        // sector; a held one is stepped over.
        let mut held = [0u8; SIEGE_SECTORS];
        held[2] = 1;
        assert_eq!(claim_sector(3, &held, &empty, &mut random).0, 3);
        held[3] = 1;
        assert_eq!(claim_sector(3, &held, &empty, &mut random).0, 4);
        // Every sector held falls back to 4 rather than refusing.
        held[4] = 1;
        assert_eq!(claim_sector(3, &held, &empty, &mut random).0, 4);

        // And from the left it scans the other way.
        let mut left = [0u8; SIEGE_SECTORS];
        assert_eq!(claim_sector(6, &left, &empty, &mut random).0, 6);
        left[6] = 1;
        assert_eq!(claim_sector(6, &left, &empty, &mut random).0, 5);

        // **The scan starts at the flank, not at the actor.** An actor already
        // directly behind the target — sector 4 — is still sent to sector 2 when
        // 2 is free: its own sector only chooses which side to scan from. That is
        // what the original computes and it is worth pinning, because "walk
        // outward from where you are" is the natural misreading.
        assert_eq!(claim_sector(4, &empty, &empty, &mut random).0, 2);
        assert_eq!(claim_sector(5, &empty, &empty, &mut random).0, 6);

        // The slot is the sector doubled, which is the even half of the rose.
        let mut behind = [0u8; SIEGE_SECTORS];
        behind[2] = 1;
        behind[3] = 1;
        assert_eq!(claim_sector(4, &behind, &empty, &mut random), (4, 8));
        let (dx, dz) = slot_offset(8, SIEGE_RADIUS);
        assert_eq!((dx, dz), (0.0, -SIEGE_RADIUS), "sector 4 is behind");
    }

    /// **The slot rose is divisors, not factors**, and the difference shows on
    /// every slot whose pair is not `1`.
    #[test]
    fn a_slot_offset_divides_the_radius_and_guards_the_zero() {
        // The four square directions, where one divisor is zero.
        assert_eq!(slot_offset(0, 10_000.0), (0.0, 10_000.0), "straight ahead");
        assert_eq!(slot_offset(4, 10_000.0), (10_000.0, 0.0), "square right");
        assert_eq!(slot_offset(8, 10_000.0), (0.0, -10_000.0), "straight back");
        assert_eq!(slot_offset(12, 10_000.0), (-10_000.0, 0.0), "square left");

        // A `2` divisor halves that axis rather than doubling it, which is the
        // whole point of storing the rose this way.
        assert_eq!(slot_offset(3, 10_000.0), (10_000.0, 5_000.0));
        assert_eq!(slot_offset(15, 10_000.0), (-5_000.0, 10_000.0));

        // Sixteen headings, and the ones a factor table would have produced are
        // not these: 26.6, 45, 63.4 rather than 22.5, 45, 67.5.
        let angle = |slot: i16| {
            let (x, z) = slot_offset(slot, 10_000.0);
            x.atan2(z).to_degrees()
        };
        assert!((angle(1) - 26.565).abs() < 0.01);
        assert!((angle(2) - 45.0).abs() < 0.01);
        assert!((angle(3) - 63.435).abs() < 0.01);

        // Out of range is a zero offset rather than a panic; the original indexes
        // a fixed table and nothing clamps the caller.
        assert_eq!(slot_offset(16, 10_000.0), (0.0, 0.0));
        assert_eq!(slot_offset(-1, 10_000.0), (0.0, 0.0));
    }

    /// **Manoeuvre 7's far pair is asymmetric, and that is the data.**
    ///
    /// Slot 3 is `+63.4°` and slot 15 is `−26.6°`; the mirror of 3 is 13 and the
    /// mirror of 15 is 1, and neither is used. The near pair is a clean `±90°`.
    #[test]
    fn the_reposition_slots_switch_on_range_and_are_not_mirrored_when_far() {
        let mut random = ClassicRandom::new();
        let mut far = std::collections::BTreeSet::new();
        let mut near = std::collections::BTreeSet::new();
        for _ in 0..64 {
            far.insert(reposition_slot(REPOSITION_SWITCH_DISTANCE, &mut random));
            near.insert(reposition_slot(
                REPOSITION_SWITCH_DISTANCE - 1.0,
                &mut random,
            ));
        }
        assert_eq!(far.into_iter().collect::<Vec<_>>(), vec![3, 15]);
        assert_eq!(near.into_iter().collect::<Vec<_>>(), vec![4, 12]);

        // The near pair mirrors; the far pair does not.
        let angle = |slot: i16| {
            let (x, z) = slot_offset(slot, 1_000.0);
            x.atan2(z).to_degrees()
        };
        assert!((angle(4) + angle(12)).abs() < 0.01, "near is symmetric");
        assert!(
            (angle(3) + angle(15)).abs() > 30.0,
            "far is not, and is reproduced that way"
        );

        // The switch is inclusive at the boundary: `>=` takes the far pair.
        assert!(repositions(7));
        assert!(!repositions(0));
        assert_eq!(standoff(7, DEFAULT_STANDOFF), REPOSITION_STANDOFF);
    }

    /// **A dry Mech either jumps in once more, runs, or rams.**
    #[test]
    fn the_last_resort_is_three_answers_and_a_skill_gate() {
        let mut random = ClassicRandom::new();
        // Nothing else can select the suicide run: it is its own only
        // successor and the opening draw cannot reach it.
        assert_eq!(
            MECH.row(SUICIDE_RUN).map(|row| row.successors),
            Some(&[6][..])
        );
        assert!(
            MECH.rows
                .iter()
                .filter(|row| row.id != SUICIDE_RUN)
                .all(|row| !row.successors.contains(&SUICIDE_RUN)),
            "something other than 6 leads to 6"
        );
        assert!(MECH.opening_rows().iter().all(|row| row.id != SUICIDE_RUN));

        // **The worst pilots always run.** With the elite flag clear every
        // answer that is not the jump is the withdrawal, whatever the roll.
        let mut seen = std::collections::BTreeSet::new();
        for _ in 0..512 {
            let (asked, _) = last_resort(0, false, false, LAST_RESORT_ROLL, &mut random);
            seen.insert(asked);
        }
        assert_eq!(
            seen.into_iter().collect::<Vec<_>>(),
            vec![WITHDRAWAL_REQUEST]
        );

        // **A threshold of 100 also always runs**, because the roll is over
        // `0..=99` and the comparison is inclusive — which is the whole of what
        // the third behaviour preset does.
        let mut seen = std::collections::BTreeSet::new();
        for _ in 0..512 {
            let (asked, _) = last_resort(0, false, true, LAST_RESORT_ROLL, &mut random);
            seen.insert(asked);
        }
        assert_eq!(
            seen.into_iter().collect::<Vec<_>>(),
            vec![WITHDRAWAL_REQUEST]
        );

        // At the Mech presets' own `0x21` an elite pilot reaches both.
        let mut seen = std::collections::BTreeSet::new();
        for _ in 0..512 {
            let (asked, _) = last_resort(0, false, true, 0x21, &mut random);
            seen.insert(asked);
        }
        assert_eq!(
            seen.into_iter().collect::<Vec<_>>(),
            vec![WITHDRAWAL_REQUEST, i32::from(SUICIDE_RUN)]
        );

        // **The jump is three times in four**, and it needs jets and a previous
        // manoeuvre that was not already the close jump.
        let mut jumps = 0;
        for _ in 0..1_024 {
            let (asked, queued) = last_resort(0, true, true, 0x21, &mut random);
            if asked == 4 {
                assert!(queued, "the jump-and-shoot request carries its flag");
                jumps += 1;
            }
        }
        assert!(
            (600..900).contains(&jumps),
            "the jump came up {jumps} times in 1,024, and it should be about three quarters"
        );
        // Coming out of the close jump, it never asks for another.
        for _ in 0..64 {
            let (asked, _) = last_resort(JUMP_ATTACK, true, true, 0x21, &mut random);
            assert_ne!(asked, 4);
        }
    }

    /// **The suicide run closes the whole way in**, which is one constant doing
    /// two jobs and one standoff that is not a standoff.
    #[test]
    fn the_suicide_run_has_no_standoff_and_shares_its_range_with_arm_four() {
        assert!(rams(SUICIDE_RUN));
        assert!(!rams(0) && !rams(8));
        assert_eq!(standoff(SUICIDE_RUN, DEFAULT_STANDOFF), 0.0);
        assert!(standoff(SUICIDE_RUN, DEFAULT_STANDOFF) < CLOSE_STANDOFF);
        // `0x10088310` is one word, read as a height by arm 4 and as a range
        // by this one.
        assert_eq!(SUICIDE_TRIGGER_RANGE, HOLD_GIVE_UP_MARGIN);
        // It writes a drive, unlike the four arms that hold theirs, and a
        // collision does not take it off its run.
        assert!(!holds_its_drive(SUICIDE_RUN));
        assert!(!commits_to_its_move(SUICIDE_RUN));
    }

    /// **The jets are asked for out of the chassis**, and all three conditions
    /// refuse on their own.
    #[test]
    fn an_actor_jumps_on_its_own_charge_thrust_and_heat() {
        let thrust = 0.1184;
        assert!(can_jump(60, thrust, 0.0, JUMP_HEAT_LIMIT));

        // A chassis with no rating derives no thrust, which is the condition
        // that replaced a mission-wide flag.
        assert!(!can_jump(60, 0.0, 0.0, JUMP_HEAT_LIMIT));
        // A spent charge, and the boundary is inclusive at six.
        assert!(can_jump(JUMP_CHARGE_MINIMUM, thrust, 0.0, JUMP_HEAT_LIMIT));
        assert!(!can_jump(
            JUMP_CHARGE_MINIMUM - 1,
            thrust,
            0.0,
            JUMP_HEAT_LIMIT
        ));
        // The negative sentinel a lost jet writes fails it too.
        assert!(!can_jump(-2, thrust, 0.0, JUMP_HEAT_LIMIT));

        // **Heat truncates**, because the original converts it with `ftol`
        // before the comparison, so 39.9 still jumps and 40.0 does not.
        assert!(can_jump(60, thrust, 39.9, JUMP_HEAT_LIMIT));
        assert!(!can_jump(60, thrust, 40.0, JUMP_HEAT_LIMIT));
        // And the follow-up asks the same question at half the heat.
        assert!(can_jump(60, thrust, 19.9, JUMP_FOLLOW_UP_HEAT_LIMIT));
        assert!(!can_jump(60, thrust, 20.0, JUMP_FOLLOW_UP_HEAT_LIMIT));
    }

    /// **Manoeuvre 5 flies while its target is far and stops when it is near**,
    /// which is the way round the arm was first read backwards.
    #[test]
    fn the_close_jump_flies_outside_its_range_and_not_inside_it() {
        assert!(jump_attack_is_flying(JUMP_ATTACK_RANGE + 1.0));
        assert!(!jump_attack_is_flying(JUMP_ATTACK_RANGE));
        assert!(!jump_attack_is_flying(0.0));

        // **Both closing-rate arms are live**, which is the consequence: read
        // the other way the arm ran only inside a thousand units, where the
        // six-thousand comparison could never take its far branch.
        assert!(jump_attack_is_flying(JUMP_ATTACK_SWITCH_DISTANCE + 1.0));
        const { assert!(JUMP_ATTACK_SWITCH_DISTANCE > JUMP_ATTACK_RANGE) };

        // The band, which is a band: outside the torso's reach and inside
        // three times it. A bearing the torso can cover is not wide.
        let limit = 30.0;
        let closing = JUMP_ATTACK_CLOSING_NEAR as f32 + 1.0;
        let near = JUMP_ATTACK_SWITCH_DISTANCE;
        assert!(!jump_attack_is_forward(10.0, limit, near, closing));
        assert!(jump_attack_is_forward(45.0, limit, near, closing));
        assert!(!jump_attack_is_forward(100.0, limit, near, closing));
        // It is taken on the magnitude, so either side reads the same.
        assert_eq!(
            jump_attack_is_forward(-45.0, limit, near, closing),
            jump_attack_is_forward(45.0, limit, near, closing)
        );
        // And a gap that is not closing fast enough inverts the answer.
        let slow = JUMP_ATTACK_CLOSING_NEAR as f32;
        assert_ne!(
            jump_attack_is_forward(45.0, limit, near, slow),
            jump_attack_is_forward(45.0, limit, near, closing)
        );
        // The threshold is four times higher beyond the switch, so the same
        // closing speed reads as slow out there.
        assert_ne!(
            jump_attack_is_forward(45.0, limit, near, closing),
            jump_attack_is_forward(45.0, limit, near + 1.0, closing)
        );
    }

    /// **The landing hold is a hysteresis**, so a descent inside the band keeps
    /// whatever the jets were doing.
    #[test]
    fn the_landing_hold_keeps_its_band() {
        let low = 0.0;
        assert!(
            landing_hold(false, low, DESCENT_HOLD_SPEED - 1.0),
            "falling fast"
        );
        assert!(
            !landing_hold(true, low, DESCENT_RELEASE_SPEED + 1.0),
            "slowed"
        );
        // Between the two it is unchanged, which is what makes it a band.
        let between = (DESCENT_HOLD_SPEED + DESCENT_RELEASE_SPEED) / 2.0;
        assert!(landing_hold(true, low, between));
        assert!(!landing_hold(false, low, between));
        // And above the ceiling it does nothing at all.
        assert!(landing_hold(
            true,
            DESCENT_HOLD_CEILING,
            DESCENT_HOLD_SPEED - 1.0
        ));
        assert!(!landing_hold(
            false,
            DESCENT_HOLD_CEILING,
            DESCENT_HOLD_SPEED - 1.0
        ));
    }

    /// **The gate is the only way to manoeuvre 9**, and it is the shape of a
    /// refusal that matters as much as the answer.
    #[test]
    fn the_jump_gate_is_the_only_route_to_the_jump() {
        // No shipped table offers it, which is why the gate has to exist.
        for table in [&MECH, &AGGRESSIVE, &AIRCRAFT, &STATIONARY] {
            assert!(
                table
                    .rows
                    .iter()
                    .all(|row| !row.successors.contains(&JUMP_OVER)),
                "a table lists 9 as a successor, so the gate is not the only route"
            );
        }

        let mut random = ClassicRandom::new();
        // A target that is not an actor short-circuits to manoeuvre 0 before
        // anything is asked about jumping.
        assert_eq!(
            jump_gate(false, true, true, true, true, 0, &mut random),
            Some(0)
        );
        // Any one of the four conditions failing hands the draw back.
        for (may, precise, over, clear) in [
            (false, true, true, true),
            (true, false, true, true),
            (true, true, false, true),
            (true, true, true, false),
        ] {
            assert_eq!(
                jump_gate(true, may, precise, over, clear, 0, &mut random),
                None
            );
        }
        // **And it only jumps after manoeuvre 0.**
        assert_eq!(
            jump_gate(true, true, true, true, true, 0, &mut random),
            Some(JUMP_OVER)
        );
        let mut seen = std::collections::BTreeSet::new();
        for _ in 0..64 {
            seen.insert(jump_gate(true, true, true, true, true, 8, &mut random));
        }
        assert_eq!(
            seen.into_iter().flatten().collect::<Vec<_>>(),
            vec![0, 8],
            "after any other arm it is a coin flip between standing off and charging"
        );
    }

    /// **The patrol is the reposition without the ending**, and everything it
    /// shares with manoeuvre 7 is asserted as shared rather than restated.
    #[test]
    fn the_patrol_is_manoeuvre_sevens_body_at_a_wider_radius() {
        assert!(patrols(13));
        assert!(
            !patrols(7),
            "7 ends on arrival; 13 is the one that does not"
        );
        assert!(!patrols(12), "12 is the nav route, and it is not built");

        // The body is arm 7's, so the standoff it hands the throttle helper is
        // arm 7's — one immediate, pushed from two places.
        assert_eq!(standoff(13, DEFAULT_STANDOFF), REPOSITION_STANDOFF);

        // And none of the other arm rules reach it: it writes a drive, it does
        // not run wide open, a collision interrupts it, and its own body never
        // returns anything its dispatch case looks at.
        assert!(!holds_its_drive(13));
        assert!(!runs_wide_open(13));
        assert!(!commits_to_its_move(13));
        assert!(!abandons_on_contact(13));

        // **The leg is a march, not a sidestep.** Slot 1 at 22,500 is 26.6°
        // off the actor's own heading and over 25,000 units away, where
        // manoeuvre 7's furthest slot is 10,000.
        let (dx, dz) = slot_offset(PATROL_SLOT, PATROL_RADIUS);
        assert_eq!((dx, dz), (11_250.0, 22_500.0));
        assert!((dx.atan2(dz).to_degrees() - 26.565).abs() < 0.01);
        assert!((dx * dx + dz * dz).sqrt() > 2.5 * REPOSITION_RADIUS);
    }

    /// **The parameter manoeuvre 13 draws is never read, and it is still
    /// drawn.**
    ///
    /// `0x10063122` draws `random_mod(16)` into `+0x1D4` and the arm's body
    /// never touches the field — the placement call at `0x100641EE` pushes a
    /// literal `1`. Reproducing the draw is not cosmetic even so: it is the
    /// shared random stream, and everything downstream of it moves if a draw
    /// stops happening. So this asserts the draw's *effect on the stream*
    /// rather than the value it lands on.
    #[test]
    fn the_patrols_drawn_parameter_is_dead_and_the_draw_is_not() {
        let unstick = UnstickContext::default();

        let mut with = ClassicRandom::new();
        let init = initialise(13, 0, &mut with, unstick);
        assert_eq!(init.deadline_tick, 0x46B4, "a hundred seconds");
        assert!((0..16).contains(&init.parameter));

        // The arm that shares 13's deadline and draws nothing leaves the stream
        // where it found it, so the next draw differs — which is the whole
        // reason the dead draw has to be kept.
        let mut without = ClassicRandom::new();
        let _ = initialise(12, 0, &mut without, unstick);
        assert_ne!(
            with.modulo(1024),
            without.modulo(1024),
            "manoeuvre 13's draw has to consume the stream"
        );
    }

    /// **No Mech ever patrols**, which is why the soak's own scene cannot guard
    /// this arm however long it runs.
    #[test]
    fn the_patrol_belongs_to_the_aircraft_table_alone() {
        assert!(
            MECH.row(13).is_none() && AGGRESSIVE.row(13).is_none(),
            "13 is not in either twelve-row Mech table"
        );
        assert!(
            MECH.rows
                .iter()
                .chain(AGGRESSIVE.rows)
                .all(|row| !row.successors.contains(&13)),
            "and no Mech row leads to it either"
        );

        // In the table that does carry it, it is reachable from everything but
        // the opening draw — a successor of 2, 3, 7 and itself.
        assert!(AIRCRAFT.row(13).is_some());
        assert!(
            AIRCRAFT.opening_rows().iter().all(|row| row.id != 13),
            "the opening draw reaches 2 and 3 only"
        );
        for id in [2, 3, 7, 13] {
            let row = AIRCRAFT.row(id).expect("the aircraft table lists it");
            assert!(row.successors.contains(&13), "{id} can lead to the patrol");
        }
        // And the two classes that take that table are the ones a patrolling
        // actor has to be: aircraft and most vehicles.
        for class in [2, 8] {
            assert_eq!(table_for(class, false).rows, AIRCRAFT.rows);
        }
        for class in [0, 1, 3, 4, 5, 6, 7] {
            assert!(table_for(class, false).row(13).is_none());
        }
    }

    /// **Manoeuvre 8 is the charge, and it is the one an actor reaches most.**
    ///
    /// The Mech table lists it as a successor of 2, 3, 4, 5 and 7, so most of the
    /// chain leads to it — which is why it is worth having distinct from arm 0
    /// rather than folded into the same approach.
    #[test]
    fn the_charge_ignores_its_standoff_and_is_reachable_from_most_of_the_chain() {
        // **Two arms run wide open, not one**: the charge and the unstick both
        // store the axis maximum, at `0x10063A3F`'s store and `0x10063FCE`. What
        // separates them is the unstick's avoidance suppression and its refusal
        // to abandon on contact, not the throttle.
        assert!(runs_wide_open(8) && runs_wide_open(UNSTICK));
        for other in [0i16, 1, 2, 3, 4, 5, 6, 7, 9, 11] {
            assert!(!runs_wide_open(other), "manoeuvre {other}");
        }

        // The axis maximum, normalised. The original stores 1/64 directly.
        assert_eq!(WIDE_OPEN_THROTTLE * crate::ai::AI_FULL_THROTTLE, 1.0 / 64.0);

        // Reachability, read off the table rather than asserted from memory.
        let table = table_for(1, false);
        let leads_to_eight: Vec<i16> = [2i16, 3, 4, 5, 7]
            .into_iter()
            .filter(|id| {
                table
                    .row(*id)
                    .is_some_and(|row| row.successors.contains(&8))
            })
            .collect();
        assert_eq!(leads_to_eight, vec![2, 3, 4, 5, 7]);
    }

    /// The tables as they are compiled into the module, checked against the
    /// counts the descriptors carry rather than against the lists alone.
    #[test]
    fn the_tables_match_their_descriptors() {
        assert_eq!(MECH.rows.len(), 12);
        assert_eq!(MECH.excluded_from_opening, 7);
        assert_eq!(AIRCRAFT.rows.len(), 4);
        assert_eq!(AIRCRAFT.excluded_from_opening, 2);
        assert_eq!(AGGRESSIVE.rows.len(), 12);

        // A Mech opens on 0 through 4 and never on 5 through 11.
        let opening: Vec<i16> = MECH.opening_rows().iter().map(|r| r.id).collect();
        assert_eq!(opening, vec![0, 1, 2, 3, 4]);

        // The aircraft table is the only one that reaches 13, and its ids are not
        // its positions — which is why the lookup searches.
        let aircraft: Vec<i16> = AIRCRAFT.rows.iter().map(|r| r.id).collect();
        assert_eq!(aircraft, vec![2, 3, 7, 13]);
        assert_eq!(AIRCRAFT.row(13).unwrap().successors, &[13, 2, 3]);
        assert!(AIRCRAFT.row(0).is_none());

        // Every successor names a row that exists, in every table. A table that
        // named a manoeuvre it does not carry would fall back to row zero
        // silently for the rest of the fight.
        for table in TABLES {
            for row in table.rows {
                for successor in row.successors {
                    assert!(
                        table.row(*successor).is_some(),
                        "successor {successor} of {} is not a row",
                        row.id
                    );
                }
            }
        }
    }

    /// **Repetition is weight.** The draw is uniform over the successor slice, so
    /// a repeated id is twice as likely, and that is how the table expresses a
    /// preference rather than through any weight field.
    #[test]
    fn a_repeated_successor_is_drawn_twice_as_often() {
        let row = MECH.row(0).unwrap();
        assert_eq!(row.successors, &[0, 1, 2, 3, 4, 4]);
        assert_eq!(row.successors.iter().filter(|s| **s == 4).count(), 2);

        let mut random = ClassicRandom::new();
        let mut counts = [0usize; 5];
        for _ in 0..6_000 {
            let drawn = draw(&MECH, 0, &mut random);
            counts[drawn as usize] += 1;
        }
        // Four is about twice each of the others. The bounds are loose: the draw
        // walks a 127-entry table, so it is periodic rather than random.
        let four = counts[4];
        for (id, count) in counts.iter().enumerate().take(4) {
            assert!(
                four > count * 3 / 2,
                "4 drawn {four} against {id} drawn {count}"
            );
        }
    }

    /// The opening draw never reaches the excluded tail, and every later draw
    /// stays inside the previous manoeuvre's successors.
    #[test]
    fn the_chain_stays_inside_the_table() {
        let mut random = ClassicRandom::new();
        for _ in 0..500 {
            assert!(draw(&MECH, NONE, &mut random) <= 4);
        }
        let mut previous = 0i16;
        for _ in 0..2_000 {
            let drawn = draw(&MECH, previous, &mut random);
            assert!(
                MECH.row(previous).unwrap().successors.contains(&drawn),
                "{previous} -> {drawn}"
            );
            previous = drawn;
        }
    }

    /// **Manoeuvre 6 is a trap, and that is the table, not a bug.** Its only
    /// successor is itself, so an actor that reaches it never leaves — the main
    /// selector's own exclusion of `6` from the withdrawal request is the tell
    /// that this is deliberate.
    #[test]
    fn manoeuvre_six_only_leads_to_itself() {
        assert_eq!(MECH.row(6).unwrap().successors, &[6]);
        let mut random = ClassicRandom::new();
        for _ in 0..100 {
            assert_eq!(draw(&MECH, 6, &mut random), 6);
        }
    }

    /// A class with no table draws nothing rather than defaulting to a manoeuvre.
    #[test]
    fn a_class_without_manoeuvres_draws_none() {
        let mut random = ClassicRandom::new();
        assert_eq!(draw(&NO_MANOEUVRES, NONE, &mut random), NONE);
        assert_eq!(table_for(0, false).rows.len(), 0);
        assert_eq!(table_for(99, false).rows.len(), 0);
        assert_eq!(table_for(-1, false).rows.len(), 0);
        // Every static class shares one self-looping row.
        for class in 3..=7 {
            assert_eq!(table_for(class, false).rows.len(), 1);
            assert_eq!(draw(table_for(class, false), NONE, &mut random), 0);
        }
        // And the aggressive table overrides the class outright.
        assert_eq!(table_for(1, true).rows[0].successors.len(), 7);
    }

    /// The substitutions, which are why an actor that draws a circle-strafe may
    /// not perform one — and why one that draws the close jump almost never
    /// performs that.
    #[test]
    fn the_substitutions_gate_circling_and_jumping() {
        // A chassis that can twist keeps the strafe; one that cannot gets the
        // same close-in manoeuvre without it. The second argument is the torso
        // limit and the third is the ground flag, which the strafe ignores.
        assert_eq!(substitute(3, 90.0, false), 3);
        assert_eq!(substitute(3, CIRCLING_TORSO_LIMIT_DEGREES, false), 3);
        assert_eq!(substitute(3, 9.9, false), 2);

        // **In the air, or manoeuvre 0** — and this assertion used to read the
        // other way round, under the name `has_jump_jets`. `+0x78` is the
        // ground flag, so an actor standing on its feet cannot take the close
        // jump at all; only manoeuvre 9, which queues it while airborne, ever
        // puts an actor where the draw survives.
        assert_eq!(substitute(JUMP_ATTACK, 90.0, false), JUMP_ATTACK);
        assert_eq!(substitute(JUMP_ATTACK, 90.0, true), 0);

        // Nothing else is substituted, standing or flying.
        for id in [0, 1, 2, 4, 6, 7, 8] {
            assert_eq!(substitute(id, 0.0, false), id);
            assert_eq!(substitute(id, 0.0, true), id);
        }
    }

    /// **The skill byte runs one to six with one the best**, and bit 3 is the one
    /// that decides whether a Mech can twist its torso at all.
    #[test]
    fn skill_one_is_the_best_and_six_loses_its_torso() {
        assert_eq!(clamp_skill(0), 1);
        assert_eq!(clamp_skill(9), 6);
        assert_eq!(clamp_skill(3), 3);

        assert!(SkillFlags::derive(1, 1).bit5_elite);
        assert!(!SkillFlags::derive(1, 2).bit5_elite);
        assert!(SkillFlags::derive(1, 3).bit1_precise);
        assert!(!SkillFlags::derive(1, 4).bit1_precise);

        // Bit 3 clear is what zeroes the torso-pan limit, and only skill 6 clears
        // it — so the worst pilots are the ones that cannot circle.
        for skill in 1..=5 {
            assert!(SkillFlags::derive(1, skill).bit3_torso, "skill {skill}");
        }
        assert!(!SkillFlags::derive(1, 6).bit3_torso);
        // It is a Mech-only flag; a tank never has it.
        assert!(!SkillFlags::derive(4, 1).bit3_torso);
    }

    /// The circle reverses on the clock, not on the geometry.
    #[test]
    fn the_circle_reverses_every_five_hundred_and_forty_three_ticks() {
        assert_eq!(CIRCLE_FLIP_TICKS, 543);
        let mut state = ManoeuvreState {
            current: 3,
            parameter: 1,
            next_flip_tick: 100,
            ..Default::default()
        };

        // Before the flip tick the sign stands.
        assert_eq!(circle_yaw(&mut state, 50), CIRCLE_YAW);
        assert_eq!(state.parameter, 1);

        // On it, this tick still takes the old sign and the next takes the new.
        assert_eq!(circle_yaw(&mut state, 100), CIRCLE_YAW);
        assert_eq!(state.parameter, -1);
        assert_eq!(state.next_flip_tick, 100 + CIRCLE_FLIP_TICKS);
        assert_eq!(circle_yaw(&mut state, 101), -CIRCLE_YAW);

        // And the magnitude is far past any yaw clamp, which is the arm
        // commanding full authority rather than a proportional turn.
        assert_eq!(CIRCLE_YAW, 29_491_200.0);
        // Times full leg-yaw deflection, which is the whole reason the arm is
        // reproduced but its yaw is not applied by default.
        let deflections = CIRCLE_YAW / crate::movement::LEG_PAN_INPUT_RANGE;
        assert_eq!(deflections, 28_800.0);
    }

    /// The deadlines, which is what makes the chain step at all.
    #[test]
    fn every_manoeuvre_carries_a_deadline() {
        let mut random = ClassicRandom::new();
        let fresh = UnstickContext::default();
        for id in 0..14 {
            let init = initialise(id, 1_000, &mut random, fresh);
            assert!(init.deadline_tick > 1_000, "manoeuvre {id} has no deadline");
        }

        // Arm 0 is eight to twelve legacy seconds; arm 8 is ten to twenty.
        for _ in 0..200 {
            let deadline = initialise(0, 0, &mut random, fresh).deadline_tick;
            assert!((8 * 181..=12 * 181).contains(&deadline), "{deadline}");
            let deadline = initialise(8, 0, &mut random, fresh).deadline_tick;
            assert!((10 * 181..=20 * 181).contains(&deadline), "{deadline}");
        }

        // The circle's direction is drawn once and is exactly ±1.
        for _ in 0..100 {
            let parameter = initialise(3, 0, &mut random, fresh).parameter;
            assert!(parameter == 1 || parameter == -1, "{parameter}");
        }

        // Arm 1 starts with its formation slot unclaimed.
        assert_eq!(initialise(1, 0, &mut random, fresh).phase, -1);
    }

    /// **The unstick is two attempts, and the second is not a reverse.**
    ///
    /// The branch at `0x1006308F` needs all three of its conditions, so the
    /// three near-misses are worth as much as the hit: a first contact, a repeat
    /// that is not against world geometry, and a repeat with the collision
    /// already cleared all take the reversing attempt.
    #[test]
    fn the_unstick_reverses_first_and_goes_forward_on_a_second_try() {
        let mut random = ClassicRandom::new();
        let against_a_wall_again = UnstickContext {
            still_colliding: true,
            retrying: true,
            partner_is_world: true,
        };
        let retry = initialise(UNSTICK, 0, &mut random, against_a_wall_again);
        assert_eq!(retry.deadline_tick, UNSTICK_RETRY_TICKS);
        assert!(
            !retry.reverse_direction,
            "the second attempt drives the other way"
        );

        for near_miss in [
            UnstickContext {
                still_colliding: false,
                ..against_a_wall_again
            },
            UnstickContext {
                retrying: false,
                ..against_a_wall_again
            },
            UnstickContext {
                partner_is_world: false,
                ..against_a_wall_again
            },
        ] {
            let init = initialise(UNSTICK, 0, &mut random, near_miss);
            assert_eq!(init.deadline_tick, UNSTICK_REVERSE_TICKS, "{near_miss:?}");
            assert!(init.reverse_direction, "{near_miss:?}");
        }
    }

    /// Both wide-open arms set the byte, and it is the only thing that reads as
    /// steering state anywhere in the simulation.
    #[test]
    fn the_charge_and_the_unstick_both_set_reverse_direction() {
        let mut random = ClassicRandom::new();
        let fresh = UnstickContext::default();
        assert!(initialise(8, 0, &mut random, fresh).reverse_direction);
        assert!(initialise(UNSTICK, 0, &mut random, fresh).reverse_direction);
        for quiet in [0, 1, 2, 3, 4, 5, 7, 11, 12, 13] {
            assert!(
                !initialise(quiet, 0, &mut random, fresh).reverse_direction,
                "manoeuvre {quiet}"
            );
        }
        assert!(runs_wide_open(8) && runs_wide_open(UNSTICK));
        assert!(suppresses_avoidance(true) && !suppresses_avoidance(false));
    }

    /// **The give-up range grows with speed, and the throttle fault used to put
    /// it outside the engagement.** This is the arithmetic that says the two
    /// closing manoeuvres were unreachable while every Mech ran ten times too
    /// fast, so it pins both the constant and the consequence.
    #[test]
    fn the_give_up_range_is_inside_the_engagement_at_the_recovered_speed() {
        // A movement-5 chassis at full throttle, as recovered.
        let recovered = give_up_distance(8.2414);
        assert!(
            (8_400.0..8_700.0).contains(&recovered),
            "give-up range {recovered}"
        );
        assert!(
            recovered < 35_000.0,
            "the arm has to be able to close before it gives up"
        );

        // The same chassis at the tenfold speed this project used to run.
        let tenfold = give_up_distance(82.414);
        assert!(tenfold > 35_000.0, "give-up range {tenfold}");

        // And a stopped actor takes the floor rather than zero.
        assert_eq!(give_up_distance(0.0), GIVE_UP_DISTANCE);
    }

    /// Teardown remembers the manoeuvre, which is the whole input to the next
    /// draw. Forgetting it would restart the chain from the opening rows every
    /// time and no actor would ever reach manoeuvres 5 through 11.
    #[test]
    fn abandoning_remembers_what_was_running() {
        let mut state = ManoeuvreState {
            current: 4,
            previous: 0,
            deadline_tick: 500,
            next_flip_tick: 200,
            parameter: -1,
            phase: 1,
            reverse_direction: true,
            request: 0,
            previous_distance: 9_000.0,
            destination: Some((1.0, 2.0)),
            saved_enemy: None,
            target: None,
        };
        abandon(&mut state);
        assert_eq!(state.previous, 4);
        assert_eq!(
            state.previous_distance, 0.0,
            "and the closing rate's memory with it"
        );
        assert_eq!(
            state.destination, None,
            "the teardown drops the destination"
        );
        assert_eq!(state.current, NONE);
        assert!(!state.running());
        assert_eq!(state.deadline_tick, 0);
        assert_eq!(state.parameter, 0);
        assert_eq!(state.phase, 0);

        // And the tail of the table is reachable only through that memory: 5 is
        // not an opening row, and 4 is the only manoeuvre that leads to it.
        assert!(!MECH.opening_rows().iter().any(|r| r.id == 5));
        assert!(MECH.row(4).unwrap().successors.contains(&5));
    }
}
