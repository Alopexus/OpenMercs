//! Sound **policy**: which request gets a voice, at what rate, and what it
//! displaces.
//!
//! No device state lands here and none ever should. There is no mixer, no
//! middleware shim and no playback path in this crate — that boundary is
//! deferred by `audio-middleware-interface.md` and the deferral stands. What is
//! deterministic is the part above it: a per-sound policy table, a concurrency
//! gate, a rate fallback and a stealing rule, all of which decide the same way
//! every run and none of which need a sound card to test.
//!
//! See `docs/reverse-engineering/audio-middleware-interface.md`.

use mercs_maths::Maths;

/// One line the computer or a lancemate speaks: `0x1000FEC0(head, tail, -1)`.
///
/// **A line is one thing, not two sounds**, and that is the whole of why this
/// type exists. The original commits a line to a **single voice** at
/// `0x10010329`: it enqueues the head through `0x10006687`, keeps the returned
/// handle in `[0x100A65B4]`, and then registers the **tail on that same voice**
/// through three `[0x102EC718]` calls — so the tail begins when the head ends,
/// and the pair is one utterance. The queue pump `0x100105C5` starts the next
/// line by first **stopping** whatever `[0x100A65B4]` holds (`[0x102EC738]`), so
/// **only one line is ever speaking**.
///
/// This project used to ask for each clip as an independent sound the moment it
/// was posted. Two consequences, and the owner flew both: *All points* spoke its
/// two pilots **simultaneously** instead of one after the other, and orders given
/// in quick succession **layered**, several copies of a line starting
/// milliseconds apart.
///
/// **What is built from that reading and what is not.** The single channel and
/// the head-then-tail ordering are built, because they are the two properties
/// that reading settles outright. The **queue** is not: `[0x100A65B0]` is a
/// singly-linked list through each entry's `+0x4F`, and the pump's decision to
/// speak now or wait reads a duration at `+0x04` and a priority at `+0x18`
/// against `0x50` — an entry layout only partly recovered. So a line supersedes
/// the one speaking here where the original would sometimes have queued it
/// behind. That is a stated divergence, not an oversight.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SpokenLine {
    /// The `SNDS` resource of the line's first clip.
    pub head: i32,
    /// Its second clip, if the line has one — the suffix of a computer message,
    /// or the second pilot's voice in an *All points* answer.
    pub tail: Option<i32>,
}

impl SpokenLine {
    /// A line from a head and an optional tail, dropping clips the archive
    /// leaves unset.
    ///
    /// A non-positive resource plays nothing (`0x1006C311`'s rule, shared by
    /// every sound path), and the committer's own head/tail shuffle at
    /// `0x1000FEF0` promotes a tail to head when the head is absent — so a line
    /// with only a suffix still speaks.
    #[must_use]
    pub fn new(head: i32, tail: i32) -> Option<Self> {
        let (head, tail) = match (head > 0, tail > 0) {
            (true, true) => (head, Some(tail)),
            (true, false) => (head, None),
            (false, true) => (tail, None),
            (false, false) => return None,
        };
        Some(Self { head, tail })
    }
}

/// Entries the compiled descriptor table carries.
pub const DESCRIPTOR_ENTRIES: usize = 140;

/// Entries the runtime array holds, indexed by resource identifier.
pub const POLICY_SLOTS: usize = 0x4B0;

/// The rate every one-shot plays at.
///
/// It is a single compiled scalar, and it is also the rate the output device is
/// opened at, so nothing on that path resamples. It happens to equal pitch-table
/// entry 5, which is what made an earlier reading mistake the table for this
/// fallback; they are different constants reached by different code.
pub const DEFAULT_PLAYBACK_RATE: i32 = 11_025;

/// The priority substituted for an undescribed sound.
///
/// Fifty, not the `-1` the runtime array holds. The request path replaces the
/// sentinel before it builds an options word, so `-1` never reaches the
/// comparison below from either side — which is what stops the mixed-domain
/// read there from mattering on any traced path.
pub const DEFAULT_REQUEST_PRIORITY: u16 = 0x32;

/// The looping ambient emitter's ten rates, in hertz.
///
/// **Only** that emitter consumes them, and it picks an index at random per
/// voice. Nothing on the one-shot path reads this table; carrying its index
/// forward as a tuning knob produces pitch variation the original does not
/// have.
///
/// Every entry is `round(11025 × k)` for `k` stepping by 0.02, and the five
/// products landing on a half all resolve to the even value — a generated
/// table, not a typed one. The span is 0.90 to 1.08, which is **not** symmetric
/// about the default. Recorded, not corrected.
pub const PITCH_TABLE: [i32; 10] = [
    9_922, 10_143, 10_364, 10_584, 10_804, 11_025, 11_246, 11_466, 11_686, 11_907,
];

/// The index whose rate matches the device, and the default.
pub const PITCH_TABLE_NATURAL_INDEX: usize = 5;

/// The sentinel every field of an undescribed sound reads.
pub const POLICY_ABSENT: i16 = -1;

/// The crash a toppling Mech makes on the update it lands: `0xEE`,
/// `MECHFALL`, played at the body's position by the 8-bit build's fall
/// (`0x1002A2FC`, `0x100046F0(x, y, z, 0xEE, 0)`), whose topple this
/// project follows; the 16-bit build's call at `0x10039F72` is unreachable
/// (`docs/behavior/mech-movement.md`, *The topple*).
pub const CRASH_SOUND: i32 = 0xEE;

/// A wreck coming apart, `0xA9` `KICKCHNK`: `0x1003551A` throws the whole
/// model and then plays it at the wreck, `0x100071C8(x, y, z, 0xA9,
/// [0x100A6E48])` (`0x100355CB`). Its descriptor is `(169, -1, 1)`. See
/// `docs/behavior/actor-collision.md`, *A wreck in the sweep*.
pub const SCATTER_SOUND: i32 = 0xA9;

/// `JETTISON_AMMO`'s cue: `0xA7`, and the jettison asks for it **twice**.
///
/// `0x1006D1F8` and `0x1006D20D` are the same non-positional call with the
/// same resource and the same volume, differing only in the priority they
/// pass — `0x50` and then `0x32`. Both are made; that is the code as read.
/// See `docs/behavior/hud.md`, *`JETTISON_AMMO`*.
pub const JETTISON_SOUND: i32 = 0xA7;

/// The cue a navigation marker's discovery enqueues: `0xFC`.
///
/// The non-positional call `0x10007134(0xFC, 100, 0x40, 5, 0x50)`, made by
/// both marker arms that write a discovery bit — the identification step's
/// arrival arm (`0x100677F0`) and the proximity predicate's (`0x10040C4E`).
/// See `docs/behavior/player-command-block.md`.
pub const MARKER_REACHED_SOUND: i32 = 0xFC;

/// `MECBEJXX`, the ejection: resource `0xD6`, played non-positionally by the
/// eject action when the pilot gets out (`0x10037FD6`,
/// `0x10007134(0xD6, 100, 0x40, 5, 0x32)`); the auto-eject skips it. See
/// `docs/behavior/external-camera.md`, *Mode 4: the ejection*.
pub const EJECT_SOUND: i32 = 0xD6;

/// **MASC's three sounds**, played non-positionally at volume 100, priority
/// `0x50` (`0x10007134(id, 100, 0x40, 5, 0x50)`): engaged (`0x1003B9F3`),
/// disengaged (`0x1003B9C6`) and the malfunction (`0x1003B0DB`). See
/// [`crate::masc`].
pub const MASC_ON_SOUND: i32 = 0xDC;
/// See [`MASC_ON_SOUND`].
pub const MASC_OFF_SOUND: i32 = 0xDB;
/// See [`MASC_ON_SOUND`].
pub const MASC_MALFUNCTION_SOUND: i32 = 0xDA;

/// `VIEWZOOM`, SNDS 347 (`0x15B`): played non-positionally whenever the
/// view's zoom changes (`0x100233C1`, `0x10007134(0x15B, 100, 0x40, 5,
/// 0x50)`), which the camera update reaches every frame: the cockpit's zoom
/// key, the ordnance view's 2.0 and back, the outside camera's 1.0 from a
/// zoomed cockpit. See `docs/behavior/external-camera.md`.
pub const VIEW_ZOOM_SOUND: i32 = 0x15B;

/// `MECHUDON`, the HUD tone: resource `0xF0`, played non-positionally by the
/// pane keys and by the target readout when an inspection resolves inside its
/// range (`0x10065AFF`, `0x10007134(0xF0, 100, 0x40, 5, 0x32)`). See
/// `docs/behavior/hud.md`, *The readouts*.
pub const HUD_ON_SOUND: i32 = 0xF0;

/// `WEPNBUSY`, SNDS 349 (`0x15D`, 0.372 s): a chain trigger press on a
/// weapon that is not ready (`0x1006C00A`, 8-bit `0x10060861`,
/// `0x10007134(0x15D, 100, 0x40, 5, 0x32)`), once a press, behind the fire
/// latch; a destroyed weapon included. Played under `RULE` 133 (Classic's
/// one cursor, ADR 0260).
pub const WEAPON_BUSY_SOUND: i32 = 0x15D;

/// `MECWPTG1`, SNDS 274 (`0x112`, 0.209 s): every press of the weapon cycle,
/// `weapon_cycle` (`0x1003B8EF`-`0x1003B92E`, before `0x1006CD92`), at
/// volume 50, also when the cursor stays where it is. Both presets (the
/// owner, 2026-12-08: "The weapon cycle sound goes in."; ADR 0260);
/// `MERCS_CYCLE_SOUND=off` for the silence before.
pub const WEAPON_CYCLE_SOUND: i32 = 0x112;

/// The weapon cycle's volume, `0x10007134`'s second argument.
pub const WEAPON_CYCLE_VOLUME: i32 = 50;

/// `ENEMYFIR`, resource `0x5C`: an AI actor has granted itself a missile
/// lock and its target is the player (`0x10005C42`,
/// `0x10007134(0x5C, 100, 0x40, 5, 0x32)`). See
/// `docs/behavior/ai-weapon-decisions.md`, *The AI's missile lock*.
pub const ENEMY_FIRE_SOUND: i32 = 0x5C;

/// The ammunition explosion's cue for the local player: `0xCD`
/// (`0x10036F4B`; `docs/behavior/damage-resolution.md`, *The critical
/// handler*).
pub const AMMUNITION_EXPLOSION_SOUND: i32 = 0xCD;

/// `MECCHIN1`, `0xE1`: the critical handler's cue for the local player in
/// lifecycle 2, with each critical it announces (a weapon's, an
/// equipment's, the ammunition explosion's; `0x10036C87` and thirteen
/// more), not placed (`docs/behavior/damage-resolution.md`, *What the
/// player sees of a blow*).
pub const CRITICAL_SOUND: i32 = 0xE1;

/// `MECRDWA1`, `0x101`: the dispatcher's cue for the local player in
/// lifecycle 2 when a section's armour is first breached (`0x10037DB6`),
/// once a section by its `+0x26 & 0x4000`, not placed.
pub const BREACH_SOUND: i32 = 0x101;

/// One sound the runtime asks its host to play, as the original's one-shot
/// call `0x100071C8(x, y, z, resource, options)` asks the middleware.
///
/// **The simulation never sees a device.** The runtime collects these per
/// step in `MissionRuntime::sounds`, the way `last_shots` carries shots, and
/// a host drains them through the policy in this module into whatever plays
/// them. Nothing here is simulation state: the soak's fingerprint does not
/// see a request, by design.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SoundRequest {
    /// The `SNDS` resource identifier. Always positive here: the firing
    /// path's rule that a non-positive resource plays nothing is applied
    /// before a request is made.
    pub resource: i32,
    /// The caller's options word, whose high byte the request path keeps
    /// and whose low byte it replaces with the policy's priority
    /// ([`classic_request_options`]).
    pub options: u16,
    /// Where the sound is made, in world units, or `None` for a request made
    /// at the listener's own position with no placement at all — the
    /// non-positional call `0x10007134`.
    pub position: Option<crate::movement::Vector3>,
    /// What the request builder made of the position: the delay, the
    /// volume and the pan. See [`classic_placement`].
    pub placement: Placement,
    /// **What the sound is of**, for a host that plays a sound of its own in
    /// the resource's place ([`SoundCue`]). Nothing in the simulation reads it.
    pub cue: SoundCue,
}

/// **What a request is the sound of**, beside the resource that names its
/// sample: for a host that plays another sample in the archive's place (ADR
/// 0208, the remade sound library, Enhanced only). The resource cannot say:
/// every Inner Sphere autocannon fires resource 622 and every Clan LB-X and
/// Ultra fires 646 whatever its size, and 267 is both a Mech's death blast
/// and the HUD's cue for the player's own Mech going down.
///
/// **Presentation, not simulation**: set where a request is made and read
/// by nothing in the simulation, as the request itself is not
/// ([`SoundRequest`]); the wire's server-made sounds carry none and are
/// [`SoundCue::Unnamed`] on a client.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SoundCue {
    /// Any other sound: the host plays the resource.
    #[default]
    Unnamed,
    /// A weapon firing: its record in `crate::weapon_catalog::CATALOG`.
    Weapon { catalog: u32 },
    /// A Mech's death blast at its body (`crate::effects::DEATH_INDEX`'s
    /// sound, the spawner's tail).
    MechDeath,
    /// A reactor starting up ([`STARTUP_SOUND`]): the actor's world handle,
    /// so a host can tell its first start-up in the mission from a restart.
    ReactorStart { actor: u32 },
    /// A reactor shut down by its power key ([`SHUTDOWN_SOUND`]).
    ReactorShutdown,
    /// The death blast of a vehicle (a tank, a hovercraft, a helicopter, a
    /// fighter): [`Self::MechDeath`]'s request, at a body that is not a
    /// Mech's or a DropShip's.
    VehicleDeath,
    /// The death blast of a DropShip (`crate::craft_patrol::is_dropship`).
    DropShipDeath,
    /// **An arm or a leg blown off** (the owner's D4, 2026-12-11), at the
    /// limb's place as its parts are thrown: a request the archive has no
    /// sound for, played only where a library has a pool
    /// ([`Self::library_only`]).
    LimbLost { leg: bool },
    /// A missile's blast on the ground: effect 3's sound (227) where a shot
    /// struck the ground or the scenery (the relief's tiles, the terrain's
    /// sheets, a building) rather than a body or a thrown part.
    GroundBlast,
    /// **A piece of scenery destroyed** (`damage_static`), by its index in
    /// the runtime's scenery: library-only, as the limb's.
    Structure { scenery: u32 },
    /// The nuke's blast (effect 22's sound, 226): the scripted nuke's and
    /// the `cNUKE`'s impact.
    Nuke,
    /// The nuke's shockwave, a moment after its blast: made by a host, never
    /// by the simulation; library-only.
    NukeShockwave,
}

impl SoundCue {
    /// **A request only a library plays** (ADR 0208, 2026-12-12): the
    /// archive has no sound for it, so a host with no pool for it plays
    /// nothing, and its resource only chooses the recovered policy its
    /// voice is given.
    #[must_use]
    pub fn library_only(self) -> bool {
        matches!(
            self,
            Self::LimbLost { .. } | Self::Structure { .. } | Self::NukeShockwave
        )
    }

    /// A shot of the weapon in `catalog`'s record, or nothing to name where
    /// the class was built by hand.
    #[must_use]
    pub fn of_weapon(catalog: Option<u32>) -> Self {
        catalog.map_or(Self::Unnamed, |catalog| Self::Weapon { catalog })
    }
}

/// What the one-shot request builder `0x10007081` derives from a sound's
/// position relative to the listener, and the mixer-side update
/// `0x1000635D` then applies to the voice.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Placement {
    /// Ticks the voice waits before it starts: the sound's travel time,
    /// [`DELAY_TICKS_PER_UNIT`] times the horizontal distance, added to the
    /// slot's start tick when it exceeds the frame's own delta.
    pub delay_ticks: i32,
    /// The volume the slot is given, `0..=100`, from [`classic_volume`],
    /// halved when the caller's options word is non-zero.
    pub volume: i32,
    /// The pan the slot is given, in the middleware's `0..=127` with `64`
    /// centre, from [`classic_pan`]; `64` for a non-positional request.
    pub pan: i32,
}

/// The centre pan, `0x40`, which a non-positional request passes outright.
pub const PAN_CENTRE: i32 = 64;
/// The pan clamp the bearing law applies, `0xF` and `0x6F` at
/// `0x10007220`–`0x10007235`.
pub const PAN_MIN: i32 = 15;
pub const PAN_MAX: i32 = 111;
/// Travel-time ticks per world unit, `0x10090144`: about a tick per 182
/// units, which at a hundred units a metre is 331 metres a second — the
/// speed of sound at the tick rate.
pub const DELAY_TICKS_PER_UNIT: f32 = 0.005_49;
/// World units a metre, `0x10087084`, the divisor the builder scales the
/// distance by before the range gate and the volume law.
pub const UNITS_PER_METRE: f32 = 100.0;
/// The distance in metres beyond which the volume law returns nothing,
/// `0x1008708C`.
pub const VOLUME_CUTOFF_METRES: f32 = 50_000.0;
/// The full volume, and what a non-positional request is given.
pub const FULL_VOLUME: i32 = 100;
/// The level the firing path gives the player's own shot in the cockpit
/// view, `0x32` at `0x1006C38D` and `0x1006C3AC`: that request is not
/// placed at all — no position, no delay — and carries this volume with a
/// pan by the weapon's body location instead.
pub const COCKPIT_SHOT_VOLUME: i32 = 50;

/// The pan the firing path gives the player's own shot in the cockpit, by
/// the firing slot's body location (`+0x28`, zero-based over the `MEK`
/// order: head, left torso, centre torso, right torso, left arm, right
/// arm, left leg, right leg). The jump table at `0x1006C540` covers
/// locations `2..=6` and everything else takes the centre.
///
/// **Read as compiled**: the centre torso and the right arm pan to `0x4F`,
/// the right torso to the centre, the left arm and the left leg to `0x2F`.
/// The torsos' entries look one off from what a designer would write, and
/// they are reproduced rather than corrected.
#[must_use]
pub fn classic_cockpit_shot_pan(location: Option<u8>) -> i32 {
    match location {
        Some(2 | 5) => 0x4F,
        Some(4 | 6) => 0x2F,
        _ => PAN_CENTRE,
    }
}

/// The placement of the player's own shot in the cockpit view: no delay,
/// [`COCKPIT_SHOT_VOLUME`], and the location's pan — what the firing path
/// hands `0x1000716C` directly at `0x1006C39A` and `0x1006C3B7`, bypassing
/// the request builder.
#[must_use]
pub fn classic_cockpit_shot_placement(location: Option<u8>) -> Placement {
    Placement {
        delay_ticks: 0,
        volume: COCKPIT_SHOT_VOLUME,
        pan: classic_cockpit_shot_pan(location),
    }
}

/// The volume law `0x10007648`, for a distance in metres: nothing beyond
/// [`VOLUME_CUTOFF_METRES`], otherwise `100` less the square of the distance
/// in hectometres, times a hundred, over `250,000`, in integers.
///
/// **It is flat in practice.** At five kilometres the reduction is one
/// percent, so every sound in a mission plays at full volume until the
/// cutoff. Reproduced rather than tuned, because it is what the original
/// does and a host that attenuates by ear would be inventing a law.
#[must_use]
pub fn classic_volume(metres: f32) -> i32 {
    if metres > VOLUME_CUTOFF_METRES {
        return 0;
    }
    let hectometres = metres / UNITS_PER_METRE;
    #[allow(clippy::cast_possible_truncation)]
    let squared = (hectometres * hectometres).trunc() as i32;
    FULL_VOLUME - squared.wrapping_mul(100) / 250_000
}

/// The pan law `0x100071E9`: the sine of the listener's heading less the
/// sound's bearing, scaled by `10,000` (`0x10087088`), offset to the centre
/// and clamped to [`PAN_MIN`]..=[`PAN_MAX`].
///
/// **The scale saturates it.** Ten thousand times a sine leaves the clamp
/// for any bearing more than a third of a degree off the listener's axis, so
/// a sound is heard hard left, hard right, or — dead ahead or dead astern —
/// centred, and never between. Reproduced as read; the middleware's `0` is
/// left and `127` right.
#[must_use]
pub fn classic_pan(listener_heading_degrees: f32, bearing_degrees: f32) -> i32 {
    let difference = (listener_heading_degrees - bearing_degrees).to_radians();
    #[allow(clippy::cast_possible_truncation)]
    let scaled = (difference.sine() * 10_000.0).trunc() as i32;
    (scaled + PAN_CENTRE).clamp(PAN_MIN, PAN_MAX)
}

/// The request builder's placement of a one-shot.
///
/// `relative` is the sound's position less the listener's, in world units,
/// or `None` for the non-positional call, which is given full volume, the
/// centre pan and no delay. The bearing is `atan2(x, z)` on this project's
/// heading convention and the distance is the full one — `0x10067CFF`
/// decomposes the offset into a bearing, a horizontal distance and an
/// elevation, and the builder takes the horizontal over the elevation's
/// cosine. The range gate at `[0x100A6BBC]` is `CLIM +0x0C` in metres,
/// zero on 67 of the 68 planets; it is not carried and reads as unlimited.
/// `halve` is the builder's own flag argument, which every caller fills
/// from the view flag at `[0x100A6E48]` — set in the cockpit view — and
/// which halves the volume; it is not the options word. `None` when the
/// volume law leaves nothing to play, which the builder skips before it
/// allocates.
#[must_use]
pub fn classic_placement(
    relative: Option<crate::movement::Vector3>,
    halve: bool,
    listener_heading_degrees: f32,
) -> Option<Placement> {
    let Some(relative) = relative else {
        return Some(Placement {
            delay_ticks: 0,
            volume: FULL_VOLUME,
            pan: PAN_CENTRE,
        });
    };
    let distance = (relative.x * relative.x + relative.z * relative.z).sqrt();
    let bearing = relative.x.arctangent2(relative.z).to_degrees();
    let mut volume = classic_volume(distance / UNITS_PER_METRE);
    if volume <= 0 {
        return None;
    }
    if halve {
        volume >>= 1;
    }
    #[allow(clippy::cast_possible_truncation)]
    let delay_ticks = (distance * DELAY_TICKS_PER_UNIT).trunc() as i32;
    Some(Placement {
        delay_ticks,
        volume,
        pan: classic_pan(listener_heading_degrees, bearing),
    })
}

/// The gait-change sounds, the table at `0x10090618` the player-only helper
/// `0x10028C64` indexes by the gait the cycle has reached and the gait the
/// selector asks for, each offset by one: idle, walk, run, reverse.
///
/// Rows are the current gait, columns the requested one. Off the diagonal
/// is the sound a newly requested gait starts with — `STOP2WLK` from idle,
/// `WLK2STOP` from a walk, `RUN2WLK` from a run — and the diagonal is the
/// sound a gait makes when it is reached, `WALK2RUN` on running and
/// `STOP2REV` on reversing. `-1` is silence.
pub const GAIT_TRANSITION_SOUNDS: [[i32; 4]; 4] = [
    // idle:    to idle, walk, run, reverse
    [-1, 339, 339, -1],
    // walk
    [352, -1, -1, 352],
    // run
    [294, 294, 348, 294],
    // reverse
    [293, 293, 293, 338],
];

/// The cache value the helper leaves once a requested gait has been
/// reached, `-2` at `0x10028D7E`.
pub const GAIT_SOUND_CACHE_SETTLED: i32 = -2;

/// One update of the gait-change sound helper `0x10028C64`, for the
/// player's actor: `current` is `actor->[0x84]` and `requested`
/// `actor->[0x88]`, and `cache` the per-actor word at `0x102500A0` that
/// remembers which change has already sounded.
///
/// A request that differs from the reached gait sounds once, when it first
/// differs from the cache; the cache then holds the reached gait until the
/// request is met, when the diagonal's arrival sound plays and the cache
/// settles. The one special case is the original's: a walk reached from a
/// settled reverse plays `STOP2WLK` rather than the diagonal's silence.
#[must_use]
pub fn classic_gait_sound(current: i8, requested: i8, cache: &mut i32) -> Option<i32> {
    let current_i = i32::from(current);
    let requested_i = i32::from(requested);
    let play = if current_i != requested_i {
        current_i != *cache
    } else {
        *cache != GAIT_SOUND_CACHE_SETTLED
    };
    if !play {
        return None;
    }
    let sound = if current_i == 0 && *cache == 2 {
        GAIT_TRANSITION_SOUNDS[0][1]
    } else {
        let row = usize::try_from(current_i + 1).ok()?;
        let column = usize::try_from(requested_i + 1).ok()?;
        *GAIT_TRANSITION_SOUNDS.get(row)?.get(column)?
    };
    *cache = if current_i != requested_i {
        current_i
    } else {
        GAIT_SOUND_CACHE_SETTLED
    };
    (sound != -1).then_some(sound)
}

/// The jump landing's two sounds, `0x10032C4E` from the physical update's
/// landing arm: `MECMTNHD` when the vertical speed at the impact is below
/// [`LANDING_HARD_SPEED`], `MECMTNSF` otherwise, for an impact below
/// [`LANDING_SOUND_SPEED`] at all.
pub const LANDING_HARD_SOUND: i32 = 250;
pub const LANDING_SOFT_SOUND: i32 = 251;
/// `0x10087F80`, units a tick.
pub const LANDING_SOUND_SPEED: f32 = -5.384_613;
/// `0x10087E70`, units a tick — the landing-damage threshold too.
pub const LANDING_HARD_SPEED: f32 = -16.153_84;

/// **The power key's shutdown cue**, `MECSHTD1`, played at the player as
/// the power arm sets the lifecycle state (`0x1003BB43`), which runs only
/// when `SHUTDOWN_MECH` has set `[0x100AD364]` to −1 (`0x1003BA39`). **The
/// heat shutdown plays nothing** (corrected 2026-10-02:
/// `docs/behavior/heat.md`, *The shutdown cue*).
pub const SHUTDOWN_SOUND: i32 = 263;

/// `MECOVHW1`, the cue the heat update plays beside *Shutdown sequence
/// initiated* when the overheat latch is taken (`0x10035D7C`).
pub const OVERHEAT_WARNING_SOUND: i32 = 254;

/// `MECBSOXX`, the cue the player pass plays beside *Shutdown sequence
/// overridden* when `OVERRIDE_SHUTDOWN` is answered (`0x10017943`).
pub const SHUTDOWN_OVERRIDE_SOUND: i32 = 222;
/// The start-up cues at the `OFF` arm of the lifecycle dispatch
/// (`0x1003B448`): `NONPSTRT` for an opposing actor starting while the
/// player's reactor is up, nothing for one starting while it is not, and
/// `MECTURX2` for every other actor and the player.
pub const STARTUP_OPPOSING_SOUND: i32 = 283;
pub const STARTUP_SOUND: i32 = 268;

/// **The cue the player pass makes when the Mech's lifecycle changes**, from
/// the tail of `0x10017C5C` (`0x10017D60`–`0x10017DCC`), the helper the HUD
/// pass `0x100176CB` calls at `0x1001798D` — between the shutdown override's
/// arm and the draw-set dispatch that reads `[0x1025F1A8]`. So the cue is
/// made on the same frame the HUD changes sets, which is what makes it read
/// as the HUD's own sound.
///
/// ```text
/// 10017d63   ecx = [0x100A66D0]          /* the state last seen */
/// 10017d69   cmp ecx, mech[+0xDD4];  je  /* unchanged: nothing */
/// 10017d91   0x10007134(0xDF, 100, 0x2F, 5, 0x32)    /* 2, running */
/// 10017da8   0x10007134(0x10B, 100, 0x40, 5, 0x32)   /* 0 off, 4 destroyed */
/// 10017dc6   [0x100A66D0] = mech[+0xDD4]
/// ```
///
/// States `1` (starting) and `3` (shutting down) fall to the switch's default
/// and are silent; the start-up's own cue is [`STARTUP_SOUND`], made an arm
/// earlier.
///
/// **`0xDF` = 223, `MECBSYRX`, is the run of beeps**, and that is a reading of
/// the sample rather than of the name: 0.42 s of a 3.3 kHz tone pulsed about
/// every 25 ms, 90 ms of silence, then a single 1.5 kHz tone of 90 ms.
pub const LIFECYCLE_RUNNING_SOUND: i32 = 223;
/// `0x10B` = 267, `MECTRDXX`, for lifecycle `0` and `4`. The effect table
/// names it too, as a Mech's death.
pub const LIFECYCLE_DOWN_SOUND: i32 = 267;
/// **The lock tones from the same helper**, `0x10017CF9` and `0x10017D4C`,
/// which are the missile lock's two audible steps and are read against the
/// lock's own lifecycle in `docs/behavior/weapons-and-projectiles.md`.
///
/// - `0x113` = 275, `MECXLOCK`, on `+0xE40 & 0x80` — **the lock is made** —
///   with the selected weapon slot in its ready phase (`slot[+0x08] == 1`).
/// - `0xE0` = 224, `MECBYHLX`, on `+0xE40 & 0x40` — **the dwell is live**,
///   which the aim entering the ±16° cone starts and 362 ticks of holding it
///   turn into the lock above.
///
/// The arms are exclusive: `0x10017D01` jumps past the dwell arm whenever the
/// lock bit is set, so the dwell tone's latch is left untouched by a made
/// lock rather than cleared.
pub const LOCK_MADE_SOUND: i32 = 275;
pub const LOCK_DWELL_SOUND: i32 = 224;
/// Wide right and wide left, either side of the lifecycle cues.
pub const LOCK_MADE_PAN: i32 = 0x5F;
pub const LOCK_DWELL_PAN: i32 = 0x1F;

/// The pan argument each of the two passes, which is the non-positional
/// call's third and is [`PAN_CENTRE`] for almost every other caller. The
/// running cue is authored a little left of centre; the down cue is centred.
pub const LIFECYCLE_RUNNING_PAN: i32 = 0x2F;
pub const LIFECYCLE_DOWN_PAN: i32 = PAN_CENTRE;

/// The torso servo loop, `0x155` = 341, `TORSLOOP`.
///
/// **The lifecycle dispatch's common tail plays it**, `0x1003B6F4` — which
/// every one of the eight arms jumps to, not just the two that have no body
/// of their own. So the servo whines in whatever state the Mech is in, and
/// `docs/behavior/damage-resolution.md`'s reading of it as "the arm for modes
/// `5` and `6`" was reading the fall-through as a case.
///
/// Three conditions, all of them the tail's:
///
/// - the actor is the **local player** (`0x1003B6FC`);
/// - the torso-pan ramp's current is more than
///   [`TORSO_SERVO_THRESHOLD`] from its target — two `fcomp`s at
///   `0x1003B70E` and `0x1003B727` that together are `|current - target| > 2`;
/// - the **cockpit view flag** `[0x100A6E48]` is set (`0x1003B73A`), which is
///   also passed as the request's options word, so it is halved in volume by
///   the same flag that permits it.
///
/// It is **placed at the actor** and asked for **every tick** the condition
/// holds. That is not a mistake: `TORSLOOP`'s descriptor is
/// `(341, request 0, limit 1)`, so the concurrency gate refuses every request
/// after the first while one is playing, and its request priority of `0` —
/// one of only two zeroes in the whole table — makes it the first thing
/// stolen when the pool fills.
pub const TORSO_SERVO_SOUND: i32 = 0x155;
/// How far the torso-pan ramp's current must be from its target,
/// `[0x10087F64]`.
pub const TORSO_SERVO_THRESHOLD: f32 = 2.0;

/// The jump jets' sounds from the boost helper `0x10032ADC`, for the
/// player: `MECJJRXX` at the leg while the jets fire with fuel above
/// [`JUMP_FUEL_WARNING_TICKS`], `MECJFUEL` at the listener once the fuel
/// is at or below it.
pub const JUMP_JET_SOUND: i32 = 243;
pub const JUMP_FUEL_WARNING_SOUND: i32 = 242;
/// `0x1C4`, the fuel level the warning takes over at.
pub const JUMP_FUEL_WARNING_TICKS: i32 = 0x1C4;
/// The effect the boost helper spawns at each leg's fire origin while the
/// jets fire, `0x19` at `0x10032B28`.
pub const JUMP_JET_EFFECT: i32 = 0x19;
/// How often the jets' roar is asked for again while they fire, in ticks:
/// just under `MECJJRXX`'s own 1.22 s (13,440 samples at 11,025 Hz, 219
/// ticks), so one copy's tail overlaps the next's start. **A stand-in** for
/// the original's per-frame re-request; see `MissionRuntime::request_jump_jets`.
pub const JUMP_JET_ROAR_RETRIGGER_TICKS: i32 = 200;

/// One resource's policy, as the runtime array holds it.
///
/// Four `i16` fields at an eight-byte stride. Three are copied from the
/// compiled table; the fourth is live state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SoundPolicy {
    /// Priority, and the value whose low byte is OR'd into the options word.
    pub request: i16,
    /// Concurrent voices allowed for this resource.
    pub limit: i16,
    /// Playback rate override. It is `-1` in all 140 shipped entries, which is
    /// the fact [`DEFAULT_PLAYBACK_RATE`] rests on.
    pub rate_override: i16,
    /// Voices currently live for this resource.
    ///
    /// Zeroed by the copy for a described sound and left at `-1` by the memset
    /// for every other, which is why the concurrency gate tests it against the
    /// sentinel before comparing.
    pub active: i16,
}

impl Default for SoundPolicy {
    /// What the memset leaves: every field absent.
    fn default() -> Self {
        Self {
            request: POLICY_ABSENT,
            limit: POLICY_ABSENT,
            rate_override: POLICY_ABSENT,
            active: POLICY_ABSENT,
        }
    }
}

/// One entry of the compiled descriptor table.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SoundDescriptor {
    pub resource: i16,
    pub request: i16,
    pub limit: i16,
    pub rate_override: i16,
}

/// The compiled descriptor table, all 140 entries, in **source order**.
///
/// Recovered from `mercsw.dll` at preferred address `0x1008B900`: a 140-entry,
/// 8-byte-stride array of four `i16` — resource identifier, request byte,
/// concurrency limit, playback-rate override — installed by `0x1000FE10`.
///
/// **The order is load-bearing and this array must not be sorted.** The install
/// loop ascends and does not de-duplicate, so where two entries name the same
/// resource the later one wins. Exactly one does; see
/// [`SOUND_DESCRIPTORS_DUPLICATE_RESOURCE`].
///
/// Every entry's rate override is `-1`, which is why
/// [`classic_playback_rate`] has only one live arm on this data. The table is
/// stored without that column and [`sound_descriptors`] supplies it, so a
/// future table that overrides a rate cannot be added here without the column
/// coming back and the reader noticing.
///
/// The identity in the record is the numeric `SNDS` identifier and nothing
/// else: the record carries no name and no string.
const COMPILED_DESCRIPTORS: [(i16, i16, i16); 140] = {
    const fn d(resource: i16, request: i16, limit: i16) -> (i16, i16, i16) {
        (resource, request, limit)
    }
    [
        d(8, 80, 1),
        d(7, 80, 1),
        d(59, 80, 1),
        d(347, 10, 1),
        d(116, 80, -1),
        d(98, 80, -1),
        d(100, 80, -1),
        d(101, 80, -1),
        d(111, 80, -1),
        d(115, 80, -1),
        d(59, 80, -1),
        d(70, 80, -1),
        d(9, 80, -1),
        d(57, 80, -1),
        d(63, 80, -1),
        d(4, 80, -1),
        d(280, 80, -1),
        d(202, 80, -1),
        d(246, -1, -1),
        d(214, 100, 1),
        d(169, -1, 1),
        d(91, 100, -1),
        d(93, 80, -1),
        d(252, 80, -1),
        d(257, 80, -1),
        d(225, 100, -1),
        d(275, 80, -1),
        d(254, 80, -1),
        d(261, 80, -1),
        d(217, 80, -1),
        d(270, 80, -1),
        d(273, 80, -1),
        d(277, 80, -1),
        d(243, 0, -1),
        d(341, 0, 1),
        d(226, 80, 2),
        d(227, 80, 2),
        d(228, 80, 2),
        d(267, 80, 2),
        d(256, 80, 2),
        d(205, 80, 2),
        d(306, 80, 2),
        d(307, 80, 2),
        d(248, 100, 4),
        d(772, 80, -1),
        d(770, 80, -1),
        d(771, 80, -1),
        d(761, 80, -1),
        d(759, 80, -1),
        d(760, 80, -1),
        d(736, 80, -1),
        d(732, 80, -1),
        d(731, 80, -1),
        d(733, 80, -1),
        d(734, 80, -1),
        d(735, 80, -1),
        d(766, 80, -1),
        d(763, 80, -1),
        d(764, 80, -1),
        d(765, 80, -1),
        d(762, 80, -1),
        d(789, 80, -1),
        d(788, 80, -1),
        d(787, 80, -1),
        d(813, 80, -1),
        d(810, 80, -1),
        d(811, 80, -1),
        d(809, 80, -1),
        d(808, 80, -1),
        d(806, 80, -1),
        d(807, 80, -1),
        d(805, 80, -1),
        d(748, 80, -1),
        d(746, 80, -1),
        d(747, 80, -1),
        d(745, 80, -1),
        d(786, 80, -1),
        d(782, 80, -1),
        d(783, 80, -1),
        d(784, 80, -1),
        d(785, 80, -1),
        d(804, 80, -1),
        d(801, 80, -1),
        d(802, 80, -1),
        d(803, 80, -1),
        d(800, 80, -1),
        d(726, 80, -1),
        d(728, 80, -1),
        d(730, 80, -1),
        d(725, 80, -1),
        d(727, 80, -1),
        d(821, 80, -1),
        d(819, 80, -1),
        d(820, 80, -1),
        d(769, 80, -1),
        d(767, 80, -1),
        d(768, 80, -1),
        d(779, 80, -1),
        d(778, 80, -1),
        d(781, 80, -1),
        d(780, 80, -1),
        d(758, 80, -1),
        d(755, 80, -1),
        d(818, 80, -1),
        d(815, 80, -1),
        d(816, 80, -1),
        d(817, 80, -1),
        d(814, 80, -1),
        d(795, 80, -1),
        d(790, 80, -1),
        d(791, 80, -1),
        d(792, 80, -1),
        d(793, 80, -1),
        d(794, 80, -1),
        d(754, 80, -1),
        d(749, 80, -1),
        d(750, 80, -1),
        d(752, 80, -1),
        d(753, 80, -1),
        d(724, 80, -1),
        d(723, 80, -1),
        d(744, 80, -1),
        d(737, 80, -1),
        d(738, 80, -1),
        d(739, 80, -1),
        d(740, 80, -1),
        d(741, 80, -1),
        d(743, 80, -1),
        d(742, 80, -1),
        d(722, 80, -1),
        d(716, 80, -1),
        d(717, 80, -1),
        d(718, 80, -1),
        d(777, 80, -1),
        d(774, 80, -1),
        d(773, 80, -1),
        d(775, 80, -1),
        d(776, 80, -1),
        d(345, 80, -1),
        d(346, 80, -1),
    ]
};

/// The one resource the compiled table describes twice.
///
/// Index 2 gives it a concurrency limit of `1` and index 10 gives it `-1`. The
/// install loop ascends and overwrites, so **at runtime it is unlimited**.
///
/// This matters beyond the one sound. The specification records that sixteen
/// resources carry a finite limit, which is true of the compiled table and
/// false of the array the game actually consults — there are **fifteen**. A
/// reimplementation that de-duplicates while loading, or that sorts the table
/// for a binary search, silently gives this resource a limit the original does
/// not enforce.
pub const SOUND_DESCRIPTORS_DUPLICATE_RESOURCE: i16 = 59;

/// The compiled descriptor table as [`SoundDescriptor`]s, ready for
/// [`PolicyTable::install`].
#[must_use]
pub fn sound_descriptors() -> Vec<SoundDescriptor> {
    COMPILED_DESCRIPTORS
        .iter()
        .map(|&(resource, request, limit)| SoundDescriptor {
            resource,
            request,
            limit,
            // Uniform across all 140 entries in the shipped table.
            rate_override: -1,
        })
        .collect()
}

/// The runtime policy array.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PolicyTable {
    entries: Vec<SoundPolicy>,
}

impl Default for PolicyTable {
    fn default() -> Self {
        Self::new()
    }
}

impl PolicyTable {
    /// An array in the state the memset leaves it: every sound undescribed.
    #[must_use]
    pub fn new() -> Self {
        Self {
            entries: vec![SoundPolicy::default(); POLICY_SLOTS],
        }
    }

    /// Copy a compiled descriptor table in.
    ///
    /// The window is `0 < identifier < 0x4B0` and an entry outside it is
    /// **silently skipped**, not clamped and not an error — which is what stops
    /// a malformed table writing out of bounds, and is why an implementation
    /// that validates instead would reject data the original accepts.
    ///
    /// The active count is set to zero for every entry the copy accepts. That
    /// is the only field the copy writes that the compiled table does not
    /// supply, and it is what distinguishes a described sound from an
    /// undescribed one at the concurrency gate.
    pub fn install(&mut self, descriptors: &[SoundDescriptor]) -> usize {
        let mut written = 0;
        for descriptor in descriptors {
            let id = i32::from(descriptor.resource);
            if id <= 0 || id >= POLICY_SLOTS as i32 {
                continue;
            }
            self.entries[id as usize] = SoundPolicy {
                request: descriptor.request,
                limit: descriptor.limit,
                rate_override: descriptor.rate_override,
                active: 0,
            };
            written += 1;
        }
        written
    }

    /// The policy for a resource, or `None` when the identifier is outside the
    /// array.
    #[must_use]
    pub fn get(&self, resource: i32) -> Option<SoundPolicy> {
        if resource <= 0 || resource >= POLICY_SLOTS as i32 {
            return None;
        }
        Some(self.entries[resource as usize])
    }

    /// Note a voice starting.
    ///
    /// An undescribed sound is **not** counted: the increment is guarded by the
    /// sentinel, so its active count stays `-1` forever and its concurrency
    /// gate can never trip.
    pub fn voice_started(&mut self, resource: i32) {
        if let Some(entry) = self.entry_mut(resource)
            && entry.active != POLICY_ABSENT
        {
            entry.active += 1;
        }
    }

    /// Note a voice ending.
    ///
    /// Guarded by `0 < active`, so the sentinel is preserved and a stray end
    /// cannot drive a described sound's count negative.
    pub fn voice_ended(&mut self, resource: i32) {
        if let Some(entry) = self.entry_mut(resource)
            && entry.active > 0
        {
            entry.active -= 1;
        }
    }

    fn entry_mut(&mut self, resource: i32) -> Option<&mut SoundPolicy> {
        if resource <= 0 || resource >= POLICY_SLOTS as i32 {
            return None;
        }
        Some(&mut self.entries[resource as usize])
    }
}

/// The priority a request carries, before the option bits are added.
///
/// A resource below one, or one the table does not describe, takes
/// [`DEFAULT_REQUEST_PRIORITY`]. Otherwise the request byte is widened
/// **unsigned** and its low byte OR'd into the options word.
#[must_use]
pub fn classic_request_priority(policy: Option<SoundPolicy>) -> u16 {
    match policy {
        Some(policy) if policy.request != POLICY_ABSENT => policy.request as u16 & 0x00ff,
        _ => DEFAULT_REQUEST_PRIORITY,
    }
}

/// Build the options word a request carries.
///
/// The caller's high bits survive and the low byte is replaced, which is why
/// the priority and the option flags share one sixteen-bit value — and why the
/// stealing comparison below sees the flags as part of the number.
#[must_use]
pub fn classic_request_options(caller_options: u16, policy: Option<SoundPolicy>) -> u16 {
    (caller_options & 0xff00) | classic_request_priority(policy)
}

/// Whether the concurrency gate refuses a request.
///
/// Three conditions, all required:
///
/// - the resource is described, so its active count is not the sentinel;
/// - its limit is not the sentinel, which means *unlimited*;
/// - **the limit is less than or equal to the active count.**
///
/// That last comparison rejects on equality. Writing the strict form allows one
/// more simultaneous voice than the original for each of the sixteen resources
/// carrying a finite limit, which is a difference no test of a single sound
/// would show.
#[must_use]
pub fn classic_concurrency_refuses(policy: Option<SoundPolicy>) -> bool {
    let Some(policy) = policy else { return false };
    policy.active != POLICY_ABSENT && policy.limit != POLICY_ABSENT && policy.limit <= policy.active
}

/// The rate a voice plays at.
///
/// The override is consulted only for a described resource, and is `-1` in
/// every shipped entry, so this returns [`DEFAULT_PLAYBACK_RATE`] for every
/// sound in the archive.
#[must_use]
pub fn classic_playback_rate(policy: Option<SoundPolicy>) -> i32 {
    match policy {
        Some(policy) if policy.rate_override != POLICY_ABSENT => i32::from(policy.rate_override),
        _ => DEFAULT_PLAYBACK_RATE,
    }
}

/// The options word a **spoken line** is enqueued with, `0x150`.
///
/// `0x10010451` and `0x10010504` hand `0x10006687` this where an ordinary sound
/// passes its caller's `0x32` or `0x432`, and the two bits it carries are what
/// make the voice channel a channel:
///
/// - [`option::EXCLUSIVE`] (`0x0100`). A resident holding it is **skipped
///   entirely** by the allocator — neither taken nor stolen from — so a weapon
///   or an explosion cannot cut a line off part way; and a request carrying it
///   is refused while another resident holds it, which is the serialisation
///   itself. The pump frees the speaking voice before committing the next line,
///   so a line that is meant to cut in still can.
/// - The high bit also makes the request **outrank every ordinary resident**:
///   [`classic_outranks`] compares the resident's signed priority byte against
///   the incoming *whole* word, so `0x150` reads as 336 against a resident's
///   0, 10, 80 or 100. A line therefore always finds a slot, however busy the
///   pool is.
///
/// The low byte, `0x50`, is the priority the caller asks for and
/// [`classic_request_options`] replaces it with the policy's — so it is carried
/// here for fidelity and has no effect.
///
/// **Both halves were missing** and the owner flew each: without the exclusive
/// bit a line could be stolen mid-word by a louder sound or refused outright
/// when sixteen voices were busy, which is *lines going missing on occasion*.
pub const SPOKEN_LINE_OPTIONS: u16 = 0x0150;

/// Option bits carried in the high byte of a request's options word.
pub mod option {
    /// A resident holding this bit blocks; a request carrying it is refused
    /// rather than stealing.
    pub const EXCLUSIVE: u16 = 0x0100;
    /// Restart: a resident on the same resource is ended and its slot reused.
    pub const RESTART_SAME_RESOURCE: u16 = 0x0200;
    /// Refuse: a resident on the same resource makes the request fail.
    pub const REFUSE_SAME_RESOURCE: u16 = 0x0400;
    /// Chain the queued follow-on resource rather than clearing it at
    /// end-of-stream.
    pub const CHAIN_ON_END: u16 = 0x1000;
}

/// Why a request could not be given a voice.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RequestRefused {
    /// The resource is already at its concurrency limit, or a resident holds
    /// [`option::REFUSE_SAME_RESOURCE`] against it.
    Concurrency,
    /// A resident holds [`option::EXCLUSIVE`].
    Exclusive,
    /// Every slot is busy and none was stealable.
    NoSlot,
}

/// One voice slot, as the allocator sees it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VoiceSlot {
    /// Whether the slot is currently playing.
    pub busy: bool,
    /// The options word the resident was admitted with. Its low byte is the
    /// resident's priority and its high byte the option flags.
    pub options: u16,
    /// The resource the resident is playing.
    pub resource: i32,
}

/// What the allocator decided.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Allocation {
    /// An idle slot was taken.
    Idle(usize),
    /// A resident was displaced.
    Stolen(usize),
    Refused(RequestRefused),
}

/// Whether an incoming request outranks a resident.
///
/// **The two sides are not read in the same domain.** The resident's priority
/// is loaded as a *signed 8-bit* value from the low byte of its stored options;
/// the incoming side is the *whole unsigned 16-bit* options word, option bits
/// included. So a request carrying any high option bit compares as at least 256
/// and outranks every resident whose priority byte is under 128.
///
/// Reproduced deliberately. On the four priorities the shipped table carries —
/// 0, 10, 80 and 100 — the signed read agrees with an unsigned one, and the
/// `-1` sentinel that would have diverged never reaches here because
/// [`classic_request_priority`] substitutes for it first. The asymmetry is
/// therefore invisible in shipped data and would still change behaviour under
/// any table that used a priority above 127.
#[must_use]
pub fn classic_outranks(resident_options: u16, incoming_options: u16) -> bool {
    let resident = (resident_options & 0x00ff) as u8 as i8;
    i32::from(resident) < i32::from(incoming_options)
}

/// Choose a slot for a request.
///
/// The scan is a single pass and the order matters. A slot with no option bits
/// set is considered directly; one with them is filtered first, and two of
/// those filters can end the whole request rather than merely skipping the
/// slot. The first idle slot wins outright; otherwise the **last** stealable
/// resident encountered is displaced, because each candidate overwrites the
/// previous rather than being compared against it.
#[must_use]
pub fn classic_allocate(
    slots: &[VoiceSlot],
    resource: i32,
    incoming_options: u16,
    policy: Option<SoundPolicy>,
) -> Allocation {
    if classic_concurrency_refuses(policy) {
        return Allocation::Refused(RequestRefused::Concurrency);
    }

    let mut victim = None;
    for (index, slot) in slots.iter().enumerate() {
        let flags = slot.options & 0xff00;
        if flags != 0 {
            if slot.options & option::EXCLUSIVE != 0 {
                if incoming_options & option::EXCLUSIVE != 0 {
                    return Allocation::Refused(RequestRefused::Exclusive);
                }
                // A resident holding the exclusive bit is skipped entirely: it
                // is neither taken nor stolen from.
                continue;
            }
            if slot.options & option::REFUSE_SAME_RESOURCE != 0
                && incoming_options & option::REFUSE_SAME_RESOURCE != 0
                && slot.resource == resource
            {
                return Allocation::Refused(RequestRefused::Concurrency);
            }
            // The restart bit ends the resident, and the slot then falls
            // through to the idle test below and is taken.
            if slot.options & option::RESTART_SAME_RESOURCE != 0
                && incoming_options & option::RESTART_SAME_RESOURCE != 0
                && slot.resource == resource
            {
                return Allocation::Stolen(index);
            }
        }

        if !slot.busy {
            return Allocation::Idle(index);
        }
        if classic_outranks(slot.options, incoming_options) {
            victim = Some(index);
        }
    }

    match victim {
        Some(index) => Allocation::Stolen(index),
        None => Allocation::Refused(RequestRefused::NoSlot),
    }
}

#[cfg(test)]
mod tests {

    /// **A line drops the clips the archive leaves unset**, and a line with only
    /// a suffix still speaks — the committer's own head/tail shuffle at
    /// `0x1000FEF0`.
    #[test]
    fn a_line_promotes_a_lone_suffix_and_refuses_an_empty_pair() {
        assert_eq!(
            SpokenLine::new(618, 634),
            Some(SpokenLine {
                head: 618,
                tail: Some(634)
            })
        );
        assert_eq!(
            SpokenLine::new(618, 0),
            Some(SpokenLine {
                head: 618,
                tail: None
            })
        );
        assert_eq!(
            SpokenLine::new(0, 634),
            Some(SpokenLine {
                head: 634,
                tail: None
            }),
            "a suffix with no head becomes the head"
        );
        assert_eq!(
            SpokenLine::new(0, 0),
            None,
            "and a pair of nothing is not a line"
        );
        assert_eq!(
            SpokenLine::new(-1, -2),
            None,
            "a non-positive resource plays nothing, as every sound path has it"
        );
    }
    use super::*;

    /// The compiled table reproduces the distributions the specification
    /// publishes, which is what says the extraction found the right array.
    ///
    /// The specification gives the shape of this table without giving the
    /// table, so these five counts are the only independent check there is on
    /// 140 rows of recovered data. If a row is ever edited by hand, this is
    /// what catches it.
    #[test]
    fn the_compiled_table_matches_the_published_distributions() {
        let table = sound_descriptors();
        assert_eq!(table.len(), 140);

        let count = |f: fn(&SoundDescriptor) -> i16, value: i16| {
            table.iter().filter(|d| f(d) == value).count()
        };

        assert_eq!(count(|d| d.request, 80), 131);
        assert_eq!(count(|d| d.request, 100), 4);
        assert_eq!(count(|d| d.request, 10), 1);
        assert_eq!(count(|d| d.request, 0), 2);
        assert_eq!(count(|d| d.request, -1), 2);

        assert_eq!(count(|d| d.limit, -1), 124);
        assert_eq!(count(|d| d.limit, 2), 8);
        assert_eq!(count(|d| d.limit, 1), 7);
        assert_eq!(count(|d| d.limit, 4), 1);

        assert!(
            table.iter().all(|d| d.rate_override == -1),
            "every shipped entry leaves the rate alone"
        );
    }

    /// The duplicate resolves the way the ascending install loop resolves it.
    ///
    /// Sixteen entries carry a finite limit; **fifteen resources do**, because
    /// one is described twice and the second description removes its limit.
    /// This is the test that fails the day someone sorts or de-duplicates the
    /// table for convenience.
    #[test]
    fn the_duplicated_resource_ends_up_unlimited() {
        let table = sound_descriptors();
        let duplicated: Vec<&SoundDescriptor> = table
            .iter()
            .filter(|d| d.resource == SOUND_DESCRIPTORS_DUPLICATE_RESOURCE)
            .collect();
        assert_eq!(
            duplicated.len(),
            2,
            "exactly one resource is described twice"
        );
        assert_eq!(duplicated[0].limit, 1, "the earlier entry limits it");
        assert_eq!(duplicated[1].limit, -1, "the later entry does not");

        let finite_entries = table.iter().filter(|d| d.limit != -1).count();
        assert_eq!(finite_entries, 16, "sixteen rows carry a finite limit");

        let mut installed = PolicyTable::new();
        installed.install(&table);
        let finite_resources: Vec<i16> = table
            .iter()
            .map(|d| d.resource)
            .collect::<std::collections::BTreeSet<_>>()
            .into_iter()
            .filter(|&r| installed.get(i32::from(r)).is_some_and(|p| p.limit != -1))
            .collect();
        assert_eq!(
            finite_resources.len(),
            15,
            "but only fifteen resources do once installed: {finite_resources:?}"
        );
        assert!(
            !finite_resources.contains(&SOUND_DESCRIPTORS_DUPLICATE_RESOURCE),
            "the duplicated resource is not among them"
        );
    }

    fn described(request: i16, limit: i16) -> SoundPolicy {
        SoundPolicy {
            request,
            limit,
            rate_override: POLICY_ABSENT,
            active: 0,
        }
    }

    fn slot(busy: bool, options: u16, resource: i32) -> VoiceSlot {
        VoiceSlot {
            busy,
            options,
            resource,
        }
    }

    #[test]
    fn the_pitch_table_is_generated_and_asymmetric() {
        assert_eq!(PITCH_TABLE.len(), 10);
        assert_eq!(
            PITCH_TABLE[PITCH_TABLE_NATURAL_INDEX],
            DEFAULT_PLAYBACK_RATE
        );
        // Every entry is round-half-to-even of 11025 * k, k stepping by 0.02
        // from 0.90. Asserting the generator rather than the ten numbers is
        // what makes this a test of the table's provenance.
        for (index, &entry) in PITCH_TABLE.iter().enumerate() {
            let k = 0.90 + 0.02 * index as f64;
            let product = f64::from(DEFAULT_PLAYBACK_RATE) * k;
            let rounded = if (product.fract() - 0.5).abs() < 1e-9 {
                let floor = product.floor() as i64;
                if floor % 2 == 0 { floor } else { floor + 1 }
            } else {
                product.round() as i64
            };
            assert_eq!(i64::from(entry), rounded, "entry {index}");
        }
        // It reaches ten percent below natural pitch and only eight above.
        assert_eq!(PITCH_TABLE[0], 9_922);
        assert_eq!(PITCH_TABLE[9], 11_907);
    }

    #[test]
    fn the_install_window_skips_rather_than_clamping() {
        let mut table = PolicyTable::new();
        let written = table.install(&[
            SoundDescriptor {
                resource: 0,
                request: 80,
                limit: 1,
                rate_override: -1,
            },
            SoundDescriptor {
                resource: -5,
                request: 80,
                limit: 1,
                rate_override: -1,
            },
            SoundDescriptor {
                resource: POLICY_SLOTS as i16,
                request: 80,
                limit: 1,
                rate_override: -1,
            },
            SoundDescriptor {
                resource: 42,
                request: 80,
                limit: 2,
                rate_override: -1,
            },
        ]);
        assert_eq!(written, 1, "three entries fell outside the window");
        assert_eq!(table.get(42), Some(described(80, 2)));
        assert_eq!(table.get(0), None);
    }

    /// An entry the table does not mention reads the sentinel in every field,
    /// which is what the memset leaves behind.
    #[test]
    fn an_undescribed_sound_reads_the_sentinel_everywhere() {
        let table = PolicyTable::new();
        let policy = table.get(700).expect("inside the array");
        assert_eq!(policy, SoundPolicy::default());
        assert_eq!(
            classic_request_priority(Some(policy)),
            DEFAULT_REQUEST_PRIORITY
        );
        assert_eq!(classic_playback_rate(Some(policy)), DEFAULT_PLAYBACK_RATE);
        assert!(!classic_concurrency_refuses(Some(policy)));
    }

    /// The 94 descriptor entries naming identifiers above the shipped range
    /// pass the window and are written, and no request can reach them.
    #[test]
    fn entries_above_the_shipped_range_install_and_stay_inert() {
        let mut table = PolicyTable::new();
        let written = table.install(&[SoundDescriptor {
            resource: 800,
            request: 80,
            limit: 1,
            rate_override: -1,
        }]);
        assert_eq!(written, 1);
        assert_eq!(table.get(800), Some(described(80, 1)));
    }

    #[test]
    fn the_concurrency_gate_refuses_on_equality() {
        let mut policy = described(80, 2);
        policy.active = 1;
        assert!(!classic_concurrency_refuses(Some(policy)));
        policy.active = 2;
        assert!(
            classic_concurrency_refuses(Some(policy)),
            "equal is refused, not allowed"
        );
        policy.active = 3;
        assert!(classic_concurrency_refuses(Some(policy)));

        // An unlimited resource never trips it.
        let mut unlimited = described(80, POLICY_ABSENT);
        unlimited.active = 99;
        assert!(!classic_concurrency_refuses(Some(unlimited)));
    }

    #[test]
    fn only_described_sounds_are_counted() {
        let mut table = PolicyTable::new();
        table.install(&[SoundDescriptor {
            resource: 42,
            request: 80,
            limit: 2,
            rate_override: -1,
        }]);

        table.voice_started(42);
        assert_eq!(table.get(42).unwrap().active, 1);
        table.voice_ended(42);
        assert_eq!(table.get(42).unwrap().active, 0);
        // A stray end cannot drive it negative.
        table.voice_ended(42);
        assert_eq!(table.get(42).unwrap().active, 0);

        // An undescribed sound keeps the sentinel through both.
        table.voice_started(700);
        assert_eq!(table.get(700).unwrap().active, POLICY_ABSENT);
        table.voice_ended(700);
        assert_eq!(table.get(700).unwrap().active, POLICY_ABSENT);
    }

    #[test]
    fn the_options_word_keeps_the_callers_flags_and_replaces_the_priority() {
        let policy = described(100, POLICY_ABSENT);
        let options = classic_request_options(option::EXCLUSIVE | 0x00ff, Some(policy));
        assert_eq!(options, option::EXCLUSIVE | 100);

        // An undescribed sound takes fifty rather than the sentinel, which is
        // why -1 never reaches the stealing comparison.
        let options = classic_request_options(option::EXCLUSIVE, None);
        assert_eq!(options, option::EXCLUSIVE | DEFAULT_REQUEST_PRIORITY);
    }

    /// The two sides are read in different domains, and this is the case that
    /// shows it: an option bit alone outranks any shipped priority.
    #[test]
    fn the_stealing_comparison_reads_the_two_sides_differently() {
        // On the four shipped priorities, both readings agree.
        for priority in [0u16, 10, 80, 100] {
            assert!(classic_outranks(priority, priority + 1));
            assert!(!classic_outranks(priority + 1, priority));
        }
        // The incoming side carries its option bits into the number.
        assert!(classic_outranks(100, option::EXCLUSIVE));
        // A resident priority above 127 reads negative and is always outranked.
        assert!(classic_outranks(0x0080, 0));
        assert!(!classic_outranks(0x007f, 0));
    }

    #[test]
    fn the_first_idle_slot_wins_outright() {
        let slots = [slot(true, 80, 1), slot(false, 0, 0), slot(false, 0, 0)];
        assert_eq!(classic_allocate(&slots, 5, 80, None), Allocation::Idle(1));
    }

    /// Each stealable candidate overwrites the previous rather than being
    /// compared against it, so the **last** one encountered is displaced — not
    /// the lowest-priority one.
    #[test]
    fn the_last_stealable_resident_is_displaced_not_the_weakest() {
        let slots = [slot(true, 0, 1), slot(true, 70, 2)];
        assert_eq!(classic_allocate(&slots, 5, 80, None), Allocation::Stolen(1));
    }

    #[test]
    fn a_full_rank_of_stronger_residents_refuses_the_request() {
        let slots = [slot(true, 100, 1), slot(true, 100, 2)];
        assert_eq!(
            classic_allocate(&slots, 5, 80, None),
            Allocation::Refused(RequestRefused::NoSlot)
        );
    }

    #[test]
    fn the_concurrency_gate_runs_before_the_slot_scan() {
        let mut policy = described(80, 1);
        policy.active = 1;
        let slots = [slot(false, 0, 0)];
        assert_eq!(
            classic_allocate(&slots, 5, 80, Some(policy)),
            Allocation::Refused(RequestRefused::Concurrency),
            "an idle slot does not rescue a request over its limit"
        );
    }

    #[test]
    fn the_exclusive_bit_refuses_only_a_request_that_also_carries_it() {
        let slots = [slot(true, option::EXCLUSIVE | 80, 1), slot(false, 0, 0)];
        assert_eq!(
            classic_allocate(&slots, 5, option::EXCLUSIVE | 80, None),
            Allocation::Refused(RequestRefused::Exclusive)
        );
        // Without the bit, the request simply skips that slot.
        assert_eq!(classic_allocate(&slots, 5, 80, None), Allocation::Idle(1));
    }

    #[test]
    fn the_same_resource_bits_refuse_and_restart_respectively() {
        let refusing = [slot(true, option::REFUSE_SAME_RESOURCE | 80, 5)];
        assert_eq!(
            classic_allocate(&refusing, 5, option::REFUSE_SAME_RESOURCE | 80, None),
            Allocation::Refused(RequestRefused::Concurrency)
        );
        // A different resource escapes the refusal — and is then stolen from,
        // because the incoming word carries its `0x400` bit into the stealing
        // comparison while the resident's is read as a bare priority byte. Two
        // requests with identical priorities, and the newcomer wins.
        assert_eq!(
            classic_allocate(&refusing, 6, option::REFUSE_SAME_RESOURCE | 80, None),
            Allocation::Stolen(0)
        );

        let restarting = [slot(true, option::RESTART_SAME_RESOURCE | 80, 5)];
        assert_eq!(
            classic_allocate(&restarting, 5, option::RESTART_SAME_RESOURCE | 80, None),
            Allocation::Stolen(0)
        );
    }

    #[test]
    fn both_sides_must_carry_a_same_resource_bit_for_it_to_apply() {
        let slots = [slot(true, option::REFUSE_SAME_RESOURCE | 100, 5)];
        // The resident carries it and the request does not, so the slot is just
        // a stronger resident and the request is refused for want of a slot.
        assert_eq!(
            classic_allocate(&slots, 5, 80, None),
            Allocation::Refused(RequestRefused::NoSlot)
        );
    }
}

#[cfg(test)]
mod placement_tests {
    use super::*;
    use crate::movement::Vector3;

    /// The volume law is flat to the cutoff: a hundred at the listener, a
    /// hundred at a kilometre, ninety-nine at five kilometres, nothing past
    /// fifty.
    #[test]
    fn the_volume_law_is_flat_to_the_cutoff() {
        assert_eq!(classic_volume(0.0), 100);
        assert_eq!(classic_volume(1_000.0), 100);
        assert_eq!(classic_volume(5_000.0), 99);
        assert_eq!(classic_volume(50_000.0), 0);
        assert_eq!(classic_volume(50_001.0), 0);
    }

    /// The pan law saturates: dead ahead is the centre, a degree off either
    /// way is the clamp, and the sides come out as the middleware's left
    /// and right.
    #[test]
    fn the_pan_law_saturates_off_the_axis() {
        assert_eq!(classic_pan(30.0, 30.0), PAN_CENTRE);
        assert_eq!(
            classic_pan(30.0, 210.0),
            PAN_CENTRE,
            "dead astern is centred too"
        );
        assert_eq!(classic_pan(0.0, 1.0), PAN_MIN);
        assert_eq!(classic_pan(0.0, -1.0), PAN_MAX);
        assert_eq!(
            classic_pan(0.0, 90.0),
            PAN_MIN,
            "a bearing toward +X pans left"
        );
    }

    /// A placement carries the travel time in ticks and the listener's
    /// own request carries none; a caller's options halve the volume.
    #[test]
    fn a_placement_delays_by_the_distance_and_halves_on_options() {
        let at = Some(Vector3 {
            x: 0.0,
            y: 0.0,
            z: 18_215.0,
        });
        let placed = classic_placement(at, false, 0.0).expect("in range");
        assert_eq!(placed.delay_ticks, 100, "18,215 units is a hundred ticks");
        assert_eq!(placed.volume, 100);
        assert_eq!(placed.pan, PAN_CENTRE);
        let halved = classic_placement(at, true, 0.0).expect("in range");
        assert_eq!(halved.volume, 50);
        let here = classic_placement(None, false, 123.0).expect("always");
        assert_eq!(
            (here.delay_ticks, here.volume, here.pan),
            (0, 100, PAN_CENTRE)
        );
        let far = Some(Vector3 {
            x: 6_000_000.0,
            y: 0.0,
            z: 0.0,
        });
        assert!(
            classic_placement(far, false, 0.0).is_none(),
            "past the cutoff"
        );
    }

    /// The player's own shot in the cockpit: half level, no delay, and the
    /// jump table's pan by location as compiled, the centre for the rest.
    #[test]
    fn the_cockpit_shot_is_half_level_and_panned_by_its_location() {
        let arm = classic_cockpit_shot_placement(Some(4));
        assert_eq!((arm.delay_ticks, arm.volume, arm.pan), (0, 50, 0x2F));
        assert_eq!(classic_cockpit_shot_pan(Some(5)), 0x4F);
        assert_eq!(classic_cockpit_shot_pan(Some(2)), 0x4F);
        assert_eq!(classic_cockpit_shot_pan(Some(3)), PAN_CENTRE);
        assert_eq!(classic_cockpit_shot_pan(Some(6)), 0x2F);
        for other in [Some(0), Some(1), Some(7), None] {
            assert_eq!(classic_cockpit_shot_pan(other), PAN_CENTRE);
        }
    }

    /// The gait helper, walked through the original's own sequence: a walk
    /// asked for from idle sounds once, its arrival is silent, a run asked
    /// for sounds nothing and its arrival is `WALK2RUN`, a stop from a run is
    /// `RUN2WLK`, and a walk reached from a settled reverse is `STOP2WLK`.
    #[test]
    fn the_gait_helper_sounds_a_request_once_and_an_arrival_once() {
        let mut cache = GAIT_SOUND_CACHE_SETTLED;
        assert_eq!(classic_gait_sound(-1, 0, &mut cache), Some(339), "STOP2WLK");
        assert_eq!(classic_gait_sound(-1, 0, &mut cache), None, "asked once");
        assert_eq!(
            classic_gait_sound(0, 0, &mut cache),
            None,
            "a walk arrives silently"
        );
        assert_eq!(cache, GAIT_SOUND_CACHE_SETTLED);
        assert_eq!(
            classic_gait_sound(0, 1, &mut cache),
            None,
            "walk to run asks silently"
        );
        assert_eq!(
            classic_gait_sound(1, 1, &mut cache),
            Some(348),
            "WALK2RUN on arrival"
        );
        assert_eq!(classic_gait_sound(1, -1, &mut cache), Some(294), "RUN2WLK");
        assert_eq!(classic_gait_sound(-1, -1, &mut cache), None);
        assert_eq!(
            classic_gait_sound(-1, 2, &mut cache),
            None,
            "idle to reverse is silent"
        );
        assert_eq!(
            classic_gait_sound(2, 2, &mut cache),
            Some(338),
            "STOP2REV on arrival"
        );
        cache = 2;
        assert_eq!(
            classic_gait_sound(0, 0, &mut cache),
            Some(339),
            "a walk out of reverse"
        );
    }
}
