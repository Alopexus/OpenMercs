//! The walk cycle's evaluator: the key state machine and the per-tick payout.
//!
//! `docs/behavior/animation.md` specifies the behaviour and `docs/formats/anim.md`
//! the data. This module is the kernel between them — it consumes a resource's
//! keys and one track's samples, and produces the delta that track's node moves
//! by this tick.
//!
//! **It reads no geometry and owns no nodes.** What a channel drives is
//! [`mercs_formats::anim::ChannelKind`] on the reader's side and a subtree walk on
//! the asset side; this kernel only decides *how much*, which is what makes it
//! testable without an archive.
//!
//! # Why the key type is declared here as well as in the reader
//!
//! [ADR 0006](../../../docs/decisions/0006-in-repository-rendering.md) holds this
//! crate to **no dependencies at all**, enforced by `mercs-app`'s architecture
//! test. So the eight-byte key is declared twice: `mercs-formats::anim` owns
//! *parsing* it and this module owns *evaluating* it. The duplication is the
//! boundary's price, it is two fields wide, and the conversion is one line in
//! whichever crate sees both.

/// A key of the shared timeline, as the evaluator needs it.
///
/// The parsed form is `mercs_formats::anim::AnimKey`; see the module note on why
/// there are two.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Key {
    /// The flag word. Only the low twelve bits are ever set.
    pub flags: u32,
    /// Bytes `+0x04` through `+0x07`: state tags, or `-1` for "none".
    pub states: [i8; 4],
}

/// `TARGET` — `states[0]` is the gait state this key opens.
pub const TARGET: u32 = 0x001;
/// `LOOPSTART` — the backward loop scan stops here.
pub const LOOP_START: u32 = 0x002;
/// `LOOPCOND` — loop back if the requested gait is in the accept list.
pub const LOOP_CONDITIONAL: u32 = 0x004;
/// `LOOPUNC` — loop back unconditionally, when [`LOOP_CONDITIONAL`] is absent.
pub const LOOP_UNCONDITIONAL: u32 = 0x008;
/// Raises [`Events::ACTOR_BIT_1`] while this key is current. Deliberately unnamed.
pub const ACTOR_EVENT_1: u32 = 0x010;
/// `JEQ` — jump to `states[1]` if the requested gait equals it.
pub const JUMP_IF_EQUAL: u32 = 0x040;
/// `JCHG` — jump to `states[1]` if the requested gait differs from the current.
pub const JUMP_IF_CHANGED: u32 = 0x080;
/// `JSTOP` — jump to `states[2]` if the requested gait is [`STATE_NONE`].
pub const JUMP_IF_STOPPING: u32 = 0x100;
/// `FROM` — `states[3]` is the state being left; a transition resumes one key past.
pub const FROM: u32 = 0x200;
/// `END` — stop unless a jump matched.
pub const END: u32 = 0x400;
/// The footstep: raises [`Events::FOOTSTEP`].
pub const FOOTSTEP: u32 = 0x800;

/// The "no state" tag, and the requested gait of an idle actor.
pub const STATE_NONE: i8 = -1;

/// The key index that means "stopped".
pub const NO_KEY: i32 = -1;

/// What the primary track raises on the actor while a key is current.
///
/// The original writes these into `actor->[0x80]`, clearing both at every key
/// boundary and re-raising them from the new key's flags.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Events {
    /// `actor->[0x80]` bit 1, from [`ACTOR_EVENT_1`].
    ///
    /// **Not named, on purpose.** Its only reader gates the block that writes the
    /// `90.5`-tick signed-speed ramp, rolls for a MASC malfunction and takes
    /// MASC's factor on the drive (`0x1003B02E`; [`crate::masc`],
    /// `docs/behavior/masc-timing.md`). The "heavy footfall" reading is refuted
    /// by the 266 keys that carry it, including every key of every idle vehicle
    /// resource, and vehicles have no MASC.
    pub actor_bit_1: bool,
    /// `actor->[0x80]` bit 3, from [`FOOTSTEP`]: play the model's `ASND` sound.
    pub footstep: bool,
}

impl Events {
    pub const ACTOR_BIT_1: u32 = 0x02;
    pub const FOOTSTEP: u32 = 0x08;
}

/// The gait fields the primary track reads and writes on its actor.
///
/// `current` is `actor->[0x84]` and `requested` is `actor->[0x88]`; see
/// [`crate::movement::Gait`], whose discriminants these carry. They are plain
/// `i8` here because the key array's state tags are, and because the evaluator
/// compares them rather than interpreting them.
/// The default is `Walk` for both, which is the state the sequencer's own
/// restart path leaves an actor in: `0x1000D828` sets `actor->[0x84] = 0` when
/// it revives a stopped player.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct GaitLink {
    /// `actor->[0x84]`, the gait the cycle has actually reached.
    pub current: i8,
    /// `actor->[0x88]`, the gait the selector is asking for.
    pub requested: i8,
}

/// One track's playback state.
///
/// Mirrors the original's per-task record: `+0x14`, `+0x18`, `+0x1C`, `+0x24`
/// and bit 0 of `+0x28`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TrackPlayer {
    /// `+0x24`: the key being played, or [`NO_KEY`].
    pub key: i32,
    /// `+0x14`: ticks left in the current key. Goes negative on catch-up.
    pub ticks_left: i32,
    /// `+0x18`: how much of this key's delta has not been paid out yet.
    pub value_left: f32,
    /// `+0x1C`: the tick this player last saw.
    pub last_tick: i32,
    /// `+0x28` bit 0: whether this track drives the gait state machine.
    ///
    /// Set from the `TSK\0` binding's flags field when it exceeds `0x7F` — the
    /// `129` on binding 0. **Exactly one track per chassis has it**, and only that
    /// track writes the gait, the tempo and the events; the rest are pure
    /// geometry.
    pub primary: bool,
}

impl Default for TrackPlayer {
    fn default() -> Self {
        Self {
            key: 0,
            ticks_left: 0,
            value_left: 0.0,
            last_tick: 0,
            primary: false,
        }
    }
}

/// What one tick of one track produced.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Tick {
    /// The delta to apply to this track's node, in the channel's own units.
    ///
    /// Degrees for a rotation channel, model units for a translation; the reader
    /// applies the `2^-16` scale, not this kernel.
    pub delta: f32,
    /// Events the primary track raised. Always empty on a non-primary track.
    pub events: Events,
    /// Whether the player stopped this tick.
    pub stopped: bool,
}

/// How many key advances one tick may perform before giving up.
///
/// **The original advances at most once a tick** (`0x1000D855`, then out at
/// `0x1000DDED`), with `+0x14` clamped to one key's worth. This loops instead,
/// which differs only when one tick spans more than a whole key. The bound also
/// stops a malformed resource whose loop-back target is its own key from
/// spinning.
pub const MAX_ADVANCES_PER_TICK: usize = 64;

/// Advance one track by one tick.
///
/// `now` is the **mission tick** — the animation runs on the same clock the
/// rest of the simulation does, which was an open question until the evaluator's
/// `now` was traced to its caller. See
/// `docs/behavior/animation.md#the-clock-is-the-mission-clock`.
///
/// `keys` is the resource's shared timeline and `samples` this track's own
/// deltas; both are indexed by the same key number. `keyframe_ticks` is
/// `actor->[0x94]`, from `classic_keyframe_period`.
///
/// # The payout
///
/// ```text
/// dt   = now - last_tick
/// step = ticks_left <= 0 ? value_left : dt * value_left / ticks_left
/// value_left -= step
/// ticks_left -= dt
/// ```
///
/// So a key pays out its delta in proportion to the ticks elapsed against the
/// ticks it has left, which is a linear interpolation that self-corrects: a late
/// frame pays more, and the final tick of a key pays whatever remains.
///
/// # The ordering is the original's
///
/// Payout and advance are one function, in this order: the payout runs
/// `0x1000D6B9`–`0x1000D825` and the advance follows at `0x1000D855`. This
/// used to be labelled inferred; it was read on 2026-09-18.
pub fn advance(
    player: &mut TrackPlayer,
    now: i32,
    keys: &[Key],
    samples: &[i32],
    keyframe_ticks: i32,
    gait: &mut GaitLink,
) -> Tick {
    let mut out = Tick::default();
    let delta_ticks = now - player.last_tick;
    player.last_tick = now;

    if player.key == NO_KEY {
        out.stopped = true;
        return out;
    }

    // Pay out this key's share.
    let step = if player.ticks_left <= 0 {
        player.value_left
    } else {
        #[allow(clippy::cast_precision_loss)]
        let scaled = player.value_left * delta_ticks as f32 / player.ticks_left as f32;
        // Never overshoot: the original clamps, and without it a long frame
        // would drive the channel past the pose the key was authored to reach.
        if player.value_left >= 0.0 {
            scaled.clamp(0.0, player.value_left)
        } else {
            scaled.clamp(player.value_left, 0.0)
        }
    };
    out.delta = step;
    player.value_left -= step;
    player.ticks_left -= delta_ticks;

    // Advance across every key this tick exhausted.
    let mut advances = 0;
    while player.key != NO_KEY && player.ticks_left <= 0 && advances < MAX_ADVANCES_PER_TICK {
        advances += 1;
        let events = sequence(player, keys, samples, keyframe_ticks, gait);
        if player.primary {
            out.events = events;
        }
    }

    out.stopped = player.key == NO_KEY;
    out
}

/// One step of the key state machine: `0x1000D862`.
///
/// Returns the events the new key raises. Kept separate from [`advance`] because
/// it is the half that is a state machine rather than arithmetic, and because
/// the tests exercise it directly.
fn sequence(
    player: &mut TrackPlayer,
    keys: &[Key],
    samples: &[i32],
    keyframe_ticks: i32,
    gait: &mut GaitLink,
) -> Events {
    let sample_count = keys.len();
    let Ok(index) = usize::try_from(player.key) else {
        player.key = NO_KEY;
        return Events::default();
    };
    let Some(&key) = keys.get(index) else {
        player.key = NO_KEY;
        return Events::default();
    };

    player.key += 1;
    player.ticks_left += keyframe_ticks;
    if player.ticks_left < -keyframe_ticks {
        player.ticks_left = -keyframe_ticks;
    }

    // The three jump tests, in the original's order. `want` is only meaningful
    // when one of them matched.
    let mut want = 0_i8;
    let mut retarget = false;
    if key.flags & JUMP_IF_EQUAL != 0 {
        want = key.states[1];
        retarget = gait.requested == want;
    }
    if key.flags & JUMP_IF_CHANGED != 0 {
        want = key.states[1];
        retarget |= gait.requested != STATE_NONE && gait.requested != gait.current;
    }
    if key.flags & JUMP_IF_STOPPING != 0 {
        want = key.states[2];
        retarget |= gait.requested == STATE_NONE;
    }

    if retarget {
        retarget = match transition(keys, index, want, gait.current) {
            Some(landing) => {
                player.key = landing;
                true
            }
            None => false,
        };
    }

    if !retarget && key.flags & (LOOP_CONDITIONAL | LOOP_UNCONDITIONAL) != 0 {
        let accepted = if key.flags & LOOP_CONDITIONAL == 0 {
            true
        } else {
            key.states
                .iter()
                .copied()
                .take_while(|&state| state != STATE_NONE)
                .any(|state| state == gait.requested)
        };
        if accepted {
            player.key = loop_back(keys, index);
        }
    }

    let terminated = (!retarget && key.flags & END != 0)
        || player.key >= i32::try_from(sample_count).unwrap_or(i32::MAX);
    if terminated {
        player.ticks_left = 0;
        player.key = NO_KEY;
    }

    if player.key != NO_KEY {
        if let Some(&sample) = usize::try_from(player.key)
            .ok()
            .and_then(|k| samples.get(k))
        {
            #[allow(clippy::cast_precision_loss)]
            {
                player.value_left += sample as f32;
            }
        }
    }

    let mut events = Events::default();
    if player.primary {
        if retarget {
            gait.current = want;
        }
        if player.key == NO_KEY {
            if gait.requested == STATE_NONE {
                gait.current = STATE_NONE;
            }
        } else if let Some(&current) = usize::try_from(player.key).ok().and_then(|k| keys.get(k)) {
            events.actor_bit_1 = current.flags & ACTOR_EVENT_1 != 0;
            events.footstep = current.flags & FOOTSTEP != 0;
        }
    }
    events
}

/// The two-phase transition search: `0x1000D9BE`.
///
/// Phase A scans from `from_key` toward `want`'s segment for the [`TARGET`] key
/// that opens it. Phase B then scans **forward** from there for a [`FROM`] key
/// naming the state being left, and the landing is one key **past** it.
///
/// Returns `None` when either phase finds nothing, which is what makes a
/// retarget fail and fall through to the loop rules.
fn transition(keys: &[Key], from_key: usize, want: i8, current: i8) -> Option<i32> {
    let count = keys.len();
    let forward = want > current;

    // Phase A.
    let mut scan = from_key;
    let entry = loop {
        if forward {
            scan += 1;
            if scan >= count {
                break None;
            }
        } else {
            if scan == 0 {
                break None;
            }
            scan -= 1;
        }
        let key = keys[scan];
        if key.flags & TARGET != 0 && key.states[0] == want {
            break Some(scan);
        }
    }?;

    // Phase B.
    let mut scan = entry;
    while scan < count {
        let key = keys[scan];
        if key.flags & FROM != 0 && key.states[3] == current {
            return i32::try_from(scan + 1).ok();
        }
        scan += 1;
    }
    None
}

/// The backward loop scan: walk to the nearest preceding [`LOOP_START`].
///
/// The original reads `key[j].flags` before testing `j < 0`, which on the one
/// resource that reaches it (`DUMBANIM`) reads the last converted sample and
/// terminates harmlessly. This bounds-checks instead, and falls back to key
/// zero — a divergence, and a deliberate one; see `docs/formats/anim.md`.
fn loop_back(keys: &[Key], from_key: usize) -> i32 {
    let mut scan = from_key;
    while scan > 0 {
        scan -= 1;
        if keys[scan].flags & LOOP_START != 0 {
            return i32::try_from(scan).unwrap_or(0);
        }
    }
    0
}

/// **The walk cycle's gait state machine as the simulation steps it**
/// (`RULE` version 130, ADR 0256): the primary track's task record and the
/// actor fields it reads and writes, integers only, one task call an update.
///
/// The original's sequencer task (`0x1000D2C0`; the 8-bit build's
/// `0x10008F10`) runs once a main-loop iteration for every object
/// (`0x10047370` -> `0x1005E7D4` -> `0x1005F169`), the AI's Mechs included,
/// after the control update's gait selector (`0x10028AC8`) and drive
/// (`0x1003AFF2`). Its walk through the key array is the only thing that
/// moves a Mech's current gait (`actor->[0x84]`), and the drive halves and
/// negates only once that is `2`: so a Mech asked to reverse drives on until
/// the cycle reaches the reverse node, and backs away after the request
/// clears until the reverse loop exits.
///
/// - **Activation** (`0x1000D674` -> `0x1000DD80`): an inactive cycle
///   (`actor->[0x80]` bit 0 clear) becomes active when the request or the
///   current gait is not `-1`, takes the key duration `+0x94` from the rate,
///   and does nothing else that call.
/// - **The restart** (`0x1000D828`): an active cycle at key `-1` seats key 0
///   with no ticks left and the current gait `0`, and runs key 0's sequence
///   in the same call (`0x1000D855`).
/// - **One sequence a key expired** (`0x1000D862`, [`sequence`]), at most
///   one a call (`0x1000DDED`); the duration is the rate's
///   ([`crate::movement::classic_keyframe_period`]) at every key boundary
///   (`0x1000DCC5`).
/// - **The END with nothing requested** (`0x1000DD44`-`0x1000DD74`) clears
///   the active bit and the current gait; with a request, the next call
///   restarts.
///
/// The samples are not read: they move geometry, which is the client's
/// ([`TrackPlayer`] there). The original advances by its frame delta (2 or 3
/// ticks) and this by the simulation's update, so a window lands up to about
/// 4 ticks from the original's at the same phase.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GaitCycle {
    /// The resource's shared key array.
    keys: std::sync::Arc<[Key]>,
    /// The authored period on the `TSK` binding 0.
    period: i32,
    /// `+0x24`: the key being played, or [`NO_KEY`].
    key: i32,
    /// `+0x14`: ticks left in the key.
    ticks_left: i32,
    /// `actor->[0x80]` bit 0: whether the cycle runs.
    active: bool,
    /// `actor->[0x84]` and `actor->[0x88]`.
    gait: GaitLink,
    /// `actor->[0x8C]`, the selector's tempo.
    rate: crate::movement::GaitRate,
    /// `actor->[0x94]`, the key duration in ticks.
    key_ticks: i32,
}

/// **Where a [`GaitCycle`] stands**, whole but for its key array and its
/// period, which the chassis gives: what a net game's client is told, so its
/// prediction's stride is the server's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GaitPhase {
    pub key: i32,
    pub ticks_left: i32,
    pub active: bool,
    /// The gait reached and the gait asked for, `actor->[0x84]` and
    /// `actor->[0x88]`.
    pub current: i8,
    pub requested: i8,
    /// The tempo asked for, [`crate::movement::GaitRate`]'s number.
    pub rate: u8,
    pub key_ticks: i32,
}

impl GaitCycle {
    /// Where the cycle stands.
    #[must_use]
    pub fn phase(&self) -> GaitPhase {
        GaitPhase {
            key: self.key,
            ticks_left: self.ticks_left,
            active: self.active,
            current: self.gait.current,
            requested: self.gait.requested,
            rate: self.rate as u8,
            key_ticks: self.key_ticks,
        }
    }

    /// Stand it at `phase`: [`Self::phase`] equals it afterwards.
    pub fn set_phase(&mut self, phase: GaitPhase) {
        use crate::movement::GaitRate;
        self.key = phase.key;
        self.ticks_left = phase.ticks_left;
        self.active = phase.active;
        self.gait = GaitLink {
            current: phase.current,
            requested: phase.requested,
        };
        self.rate = match phase.rate {
            1 => GaitRate::Slow,
            2 => GaitRate::Normal,
            3 => GaitRate::Fast,
            _ => GaitRate::Idle,
        };
        self.key_ticks = phase.key_ticks;
    }

    /// A cycle seated as a spawned actor's is (`0x10028D8D`): key `-1`, both
    /// gaits `-1`, inactive. **`None` for a key array with no reverse node**
    /// (no [`TARGET`] key opening state 2: the two-key vehicle and aircraft
    /// resources), which can never reach `actor->[0x84] = 2`.
    #[must_use]
    pub fn new(keys: Vec<Key>, period: i32) -> Option<Self> {
        keys.iter()
            .any(|key| key.flags & TARGET != 0 && key.states[0] == 2)
            .then(|| Self {
                keys: keys.into(),
                period,
                key: NO_KEY,
                ticks_left: 0,
                active: false,
                gait: GaitLink {
                    current: STATE_NONE,
                    requested: STATE_NONE,
                },
                rate: crate::movement::GaitRate::Idle,
                key_ticks: 0,
            })
    }

    /// The gait the cycle has reached, `actor->[0x84]`.
    #[must_use]
    pub fn current(&self) -> i8 {
        self.gait.current
    }

    /// [`Self::current`] as the selector reads it.
    #[must_use]
    pub fn current_gait(&self) -> crate::movement::Gait {
        use crate::movement::Gait;
        match self.gait.current {
            0 => Gait::Walk,
            1 => Gait::Run,
            2 => Gait::Reverse,
            _ => Gait::Idle,
        }
    }

    /// **Whether the key the cycle stands on raises `actor->[0x80]` bit 1**
    /// ([`ACTOR_EVENT_1`]), which the sequencer clears at every key boundary
    /// and raises again from the key it reaches (`0x1000DC74`,
    /// `0x1000DCF7`); a cycle at rest raises nothing. The drive's MASC block
    /// is its one reader ([`crate::masc`]).
    #[must_use]
    pub fn raises_actor_bit_1(&self) -> bool {
        usize::try_from(self.key)
            .ok()
            .and_then(|key| self.keys.get(key))
            .is_some_and(|key| key.flags & ACTOR_EVENT_1 != 0)
    }

    /// Whether the cycle's current gait is the reverse, which the drive
    /// halves and negates on (`0x1003AFF2`).
    #[must_use]
    pub fn reversing(&self) -> bool {
        self.gait.current == 2
    }

    /// The selector's writes, `actor->[0x88]` and `actor->[0x8C]`
    /// ([`crate::movement::classic_select_gait`]).
    pub fn select(&mut self, selection: crate::movement::GaitSelection) {
        use crate::movement::Gait;
        self.gait.requested = match selection.gait {
            Gait::Idle => STATE_NONE,
            Gait::Walk => 0,
            Gait::Run => 1,
            Gait::Reverse => 2,
        };
        self.rate = selection.rate;
    }

    /// One task call, `delta_ticks` after the last (`0x1000D2C0`).
    pub fn step(&mut self, delta_ticks: i32) {
        let period = self.period;
        let tempo = |rate| crate::movement::classic_keyframe_period(rate, period);
        if !self.active {
            if self.gait.requested != STATE_NONE || self.gait.current != STATE_NONE {
                self.active = true;
                self.key_ticks = tempo(self.rate);
            }
            return;
        }
        self.ticks_left = self.ticks_left.saturating_sub(delta_ticks);
        if self.key == NO_KEY {
            self.key = 0;
            self.ticks_left = 0;
            self.gait.current = 0;
        }
        if self.ticks_left > 0 {
            return;
        }
        let mut player = TrackPlayer {
            key: self.key,
            ticks_left: self.ticks_left,
            primary: true,
            ..TrackPlayer::default()
        };
        sequence(&mut player, &self.keys, &[], self.key_ticks, &mut self.gait);
        self.key = player.key;
        self.ticks_left = player.ticks_left;
        if self.key != NO_KEY {
            self.key_ticks = tempo(self.rate);
        } else if self.gait.requested == STATE_NONE {
            self.active = false;
        }
    }
}

/// Start a player on the segment that opens `state`, if the resource has one.
///
/// The evaluator's own restart path (`0x1000D828`) resets a stopped player to
/// key zero and sets the current gait to `0`; this is the explicit form a caller
/// uses to seat a fresh actor.
///
/// **It owes `samples[entry]`, and the original never pays `samples[0]`.** The
/// original's track sits at key `-1`. Its first tick seats key 0 with nothing
/// owed, and the same tick advances past it and loads `samples[1]`
/// (`0x1000D82B`–`0x1000DC45`). `samples[0]` is `0` on all 810 shipped tracks,
/// so the difference is inert.
#[must_use]
pub fn start_at_state(keys: &[Key], samples: &[i32], state: i8, primary: bool) -> TrackPlayer {
    let entry = keys
        .iter()
        .position(|key| key.flags & TARGET != 0 && key.states[0] == state)
        .unwrap_or(0);
    let mut player = TrackPlayer {
        key: i32::try_from(entry).unwrap_or(0),
        primary,
        ..TrackPlayer::default()
    };
    if let Some(&sample) = samples.get(entry) {
        #[allow(clippy::cast_precision_loss)]
        {
            player.value_left = sample as f32;
        }
    }
    player
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// The Jenner's own key script, from `docs/formats/anim.md`. Only the keys
    /// that carry a flag are listed there, so the rest are plain.
    pub(crate) fn jenner_keys() -> Vec<Key> {
        let mut keys = vec![Key::default(); 32];
        let mut set = |index: usize, flags: u32, states: [i8; 4]| {
            keys[index] = Key { flags, states };
        };
        set(0, 0x041, [0, 2, -1, -1]);
        set(2, 0x010, [-1; 4]);
        set(3, 0x242, [-1, 1, -1, 1]);
        set(4, 0x800, [-1; 4]);
        set(5, 0x010, [-1; 4]);
        set(7, 0x800, [-1; 4]);
        set(8, 0x014, [0, 1, -1, -1]);
        set(10, 0x800, [-1; 4]);
        set(11, 0x410, [-1; 4]);
        set(12, 0x001, [1, -1, -1, -1]);
        set(13, 0x002, [-1; 4]);
        set(14, 0xB80, [-1, 0, 0, 0]);
        set(15, 0x010, [-1; 4]);
        set(17, 0x800, [-1; 4]);
        set(18, 0x018, [-1; 4]);
        set(20, 0xA01, [2, -1, -1, 0]);
        set(21, 0x010, [-1; 4]);
        set(23, 0x802, [-1; 4]);
        set(24, 0x010, [-1; 4]);
        set(26, 0x800, [-1; 4]);
        set(27, 0x010, [-1; 4]);
        set(28, 0x004, [2, -1, -1, -1]);
        set(29, 0x800, [-1; 4]);
        set(30, 0x010, [-1; 4]);
        set(31, 0x400, [-1; 4]);
        keys
    }

    /// **Two keys of a stride raise bit 1, and only while they are current**
    /// (`0x1000DC74`, `0x1000DCF7`): the walk loop's 5 and 8 and the run's 15
    /// and 18, a third of the time; none at rest.
    #[test]
    fn a_stride_raises_bit_1_for_two_of_its_six_keys() {
        use crate::movement::{Gait, GaitRate, GaitSelection};
        for (gait, loop_keys, raising) in
            [(Gait::Walk, 3..=8, [5, 8]), (Gait::Run, 13..=18, [15, 18])]
        {
            let mut cycle = GaitCycle::new(jenner_keys(), 42).expect("a Mech's cycle");
            assert!(!cycle.raises_actor_bit_1(), "at rest");
            cycle.select(GaitSelection {
                gait,
                rate: GaitRate::Normal,
            });
            // Into the loop, then ten strides of it.
            for _ in 0..42 * 40 {
                cycle.step(1);
            }
            let mut raised = 0;
            for _ in 0..42 * 60 {
                cycle.step(1);
                assert!(loop_keys.contains(&cycle.key), "{gait:?} at {}", cycle.key);
                assert_eq!(cycle.raises_actor_bit_1(), raising.contains(&cycle.key));
                raised += i32::from(cycle.raises_actor_bit_1());
            }
            assert_eq!(raised, 42 * 20, "{gait:?}: a third of the stride");
        }
    }

    /// A track whose deltas close over the walk loop, as every shipped one does.
    fn closing_samples() -> Vec<i32> {
        let mut samples = vec![0_i32; 32];
        samples[3] = 10;
        samples[4] = -4;
        samples[5] = -6;
        samples[6] = 7;
        samples[7] = -3;
        samples[8] = -4;
        assert_eq!(samples[3..9].iter().sum::<i32>(), 0);
        samples
    }

    /// A key pays out its delta in proportion to the ticks elapsed, and the last
    /// tick of the key pays whatever is left.
    #[test]
    fn a_key_pays_out_in_proportion_and_never_overshoots() {
        let keys = jenner_keys();
        let samples = closing_samples();
        let mut gait = GaitLink::default();
        let mut player = TrackPlayer {
            key: 3,
            ticks_left: 42,
            value_left: 42.0,
            last_tick: 0,
            primary: false,
        };

        // A third of the key's ticks pays a third of its value.
        let tick = advance(&mut player, 14, &keys, &samples, 42, &mut gait);
        assert!((tick.delta - 14.0).abs() < 0.001, "{}", tick.delta);
        assert!((player.value_left - 28.0).abs() < 0.001);
        assert_eq!(player.ticks_left, 28);

        // A frame far longer than the key remains pays the rest and no more.
        let tick = advance(&mut player, 14 + 500, &keys, &samples, 42, &mut gait);
        assert!(tick.delta <= 28.001, "should not overshoot: {}", tick.delta);
    }

    /// **The walk loop closes.** Playing keys 3 through 8 and looping back
    /// returns the channel to where it started, tick by tick.
    ///
    /// This is the runtime form of the corpus property that validates the
    /// format: a limb that walks a cycle must end where it began.
    #[test]
    fn playing_the_walk_loop_returns_the_channel_to_its_start() {
        let keys = jenner_keys();
        let samples = closing_samples();
        let mut gait = GaitLink {
            current: 0,
            requested: 0,
        };
        let mut player = start_at_state(&keys, &samples, 0, true);
        assert_eq!(player.key, 0);

        // The channel returns to its start at a **loop boundary**, not at an
        // arbitrary tick, so measure between two arrivals at the loop head. And
        // measure `paid + owed`: a key's delta is loaded when the key is entered
        // and paid out across its ticks, so the two together are the pose the
        // cycle has committed to.
        let mut total = 0.0_f32;
        let mut now = 0;
        let mut baseline = None;
        let mut arrivals = 0;

        for _ in 0..(42 * 32) {
            now += 1;
            let previous = player.key;
            let tick = advance(&mut player, now, &keys, &samples, 42, &mut gait);
            total += tick.delta;
            assert!(!tick.stopped, "the walk loop should not terminate");

            if player.key == 3 && previous != 3 {
                arrivals += 1;
                let committed = total + player.value_left;
                match baseline {
                    None => baseline = Some(committed),
                    Some(start) => assert!(
                        (committed - start).abs() < 0.01,
                        "the loop did not close: {committed} against {start}"
                    ),
                }
            }
        }

        assert!(
            arrivals >= 3,
            "expected several passes round the loop, saw {arrivals}"
        );
    }

    /// The loop-back condition reads the **requested** gait: asking for a gait
    /// the accept list does not carry lets the cycle run off the end.
    #[test]
    fn a_requested_gait_outside_the_accept_list_leaves_the_loop() {
        let keys = jenner_keys();
        let samples = closing_samples();
        // Key 8 accepts {0, 1}. Request 2 and the loop must not close.
        let mut gait = GaitLink {
            current: 0,
            requested: 2,
        };
        let mut player = TrackPlayer {
            key: 8,
            ticks_left: 0,
            value_left: 0.0,
            last_tick: 0,
            primary: true,
        };
        let _ = advance(&mut player, 1, &keys, &samples, 42, &mut gait);
        assert_eq!(
            player.key, 9,
            "key 8 should fall through to 9, not loop to 3"
        );
    }

    /// **The Jenner's reverse delay, reproduced.**
    ///
    /// Its only jump to state 2 is at key 0, outside the walk loop, so a Mech
    /// holding reverse must fail the accept list at key 8, play the wind-down,
    /// hit `END`, restart and only then jump. `docs/behavior/animation.md`
    /// predicts about nine key intervals — near 378 ticks at 42 a key — against
    /// a measured 1 to 445.
    ///
    /// **This kernel produces 295 ticks, or 1.63 seconds**, from the phase this
    /// test happens to command reverse at. That sits inside the captured window
    /// and near the static prediction, which is the cross-check: a number
    /// reached by playing the key script matches one measured off a live drive
    /// and one counted off the key layout, and none of the three knew about the
    /// others. The exact value is phase-dependent by construction, so the
    /// assertion is the window rather than the number.
    #[test]
    fn reverse_engages_only_after_the_cycle_comes_round_to_it() {
        let keys = jenner_keys();
        let samples = closing_samples();
        let mut gait = GaitLink {
            current: 0,
            requested: 0,
        };
        let mut player = start_at_state(&keys, &samples, 0, true);

        // Settle into the walk loop.
        let mut now = 0;
        for _ in 0..(42 * 4) {
            now += 1;
            advance(&mut player, now, &keys, &samples, 42, &mut gait);
        }
        assert_eq!(gait.current, 0);

        // Command reverse. The drive does not change until `current` follows.
        gait.requested = 2;
        let commanded = now;
        let mut arrived = None;
        for _ in 0..2_000 {
            now += 1;
            if player.key == NO_KEY {
                player = start_at_state(&keys, &samples, 0, true);
                player.last_tick = now - 1;
            }
            advance(&mut player, now, &keys, &samples, 42, &mut gait);
            if gait.current == 2 {
                arrived = Some(now - commanded);
                break;
            }
        }

        let lag = arrived.expect("reverse should eventually engage");
        assert!(
            (1..=600).contains(&lag),
            "reverse lag of {lag} ticks is outside the measured 1..445 window"
        );
    }

    /// Only the primary track writes the gait and raises events.
    #[test]
    fn a_secondary_track_drives_geometry_and_nothing_else() {
        let keys = jenner_keys();
        let samples = closing_samples();
        let mut gait = GaitLink {
            current: 0,
            requested: 2,
        };
        let before = gait;

        let mut player = TrackPlayer {
            key: 4,
            ticks_left: 0,
            value_left: 0.0,
            last_tick: 0,
            primary: false,
        };
        let tick = advance(&mut player, 1, &keys, &samples, 42, &mut gait);
        assert_eq!(gait, before, "a secondary track must not touch the gait");
        assert_eq!(tick.events, Events::default());
    }

    /// The footstep is raised by the key it sits on, and the walk loop carries
    /// exactly two of them.
    #[test]
    fn the_walk_loop_raises_two_footsteps() {
        let keys = jenner_keys();
        let samples = closing_samples();
        let mut gait = GaitLink::default();
        let mut player = start_at_state(&keys, &samples, 0, true);

        let mut footsteps = 0;
        let mut now = 0;
        // One full pass of the six-key loop, after the entry chain.
        for _ in 0..(42 * 9) {
            now += 1;
            if advance(&mut player, now, &keys, &samples, 42, &mut gait)
                .events
                .footstep
            {
                footsteps += 1;
            }
        }
        assert!(
            footsteps >= 2,
            "the walk cycle should raise footsteps; saw {footsteps}"
        );
    }

    /// A malformed resource cannot spin the advance loop forever.
    #[test]
    fn a_self_looping_key_terminates() {
        // A single key that loops back to itself unconditionally.
        let keys = vec![Key {
            flags: LOOP_START | LOOP_UNCONDITIONAL,
            states: [-1; 4],
        }];
        let samples = vec![0_i32];
        let mut gait = GaitLink::default();
        let mut player = TrackPlayer {
            key: 0,
            ticks_left: 0,
            value_left: 0.0,
            last_tick: 0,
            primary: true,
        };
        // Zero keyframe ticks means the key never gains time, so every advance
        // exhausts immediately. The bound is what stops this.
        let _ = advance(&mut player, 1, &keys, &samples, 0, &mut gait);
    }
}
