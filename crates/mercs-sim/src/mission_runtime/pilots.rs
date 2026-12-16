//! **One pilot's state**: phase 2 of `docs/PLAN_MULTIPLAYER.md` (*many
//! pilots*) gathers the player's Mech and the fields the runtime keeps for
//! him into a [`Pilot`], and the runtime holds them as
//! [`super::MissionRuntime::pilots`], in slot order. Single player is
//! exactly one pilot, pilot 0.
//!
//! The census of what moves here is
//! `docs/multiplayer/phase-2-census.md` (section 1). The module is
//! `pilots`, not `pilot`, because `crate::pilot` is the AI's pilot record
//! (`PilotRecord`), which `mission_runtime` already imports by that name.

use super::{
    HUD_ELEMENT_COUNT, InspectionReadout, LegAlign, PartThrow, PilotFate, PlayerContact, PlayerHit,
    PlayerJolt, RequestEdges, SectionThrows, ThrottleLatch, lock_sight,
};
use crate::ai::TargetHandle;
use crate::collision::ActorCollisionState;
use crate::mech::MechState;
use crate::movement::{self, Vector3};
use crate::steering;

/// **What one pilot is told** (phase 2's D6): the sounds asked for him, the
/// lines spoken to him, the computer's messages and his message bar, each
/// what the runtime's own fields of the same names are for pilot 0.
///
/// **Pilot 0's are the runtime's** ([`super::MissionRuntime::sounds`],
/// `spoken`, `messages`, `message_bar`, `speech`), which single player and
/// the client (its local pilot) read directly, so pilot 0's `Presented`
/// stays empty; every other pilot's are here, for his own client to drain.
/// The lists are cleared at the head of each step as the runtime's are, and
/// the bar steps with the runtime's. Not simulation state: nothing reads
/// them back, none draws randomness, and the fingerprint does not see them.
/// A server may leave them undrained.
#[derive(Debug, Clone)]
pub struct Presented {
    /// The sounds asked for him this step, placed against his own listener
    /// (his Mech) and halved by his own cockpit view.
    pub sounds: Vec<crate::audio::SoundRequest>,
    /// The lines spoken to him this step.
    pub spoken: Vec<crate::audio::SpokenLine>,
    /// The computer's messages posted to him this step.
    pub messages: Vec<crate::messages::Posted>,
    /// His two lines of text across the frame.
    pub message_bar: crate::message_bar::MessageBar,
    /// His client's speech option (`[0x1008B8A8] & 2`, which `.data` opens
    /// set): a line is spoken to him rather than printed on his bar.
    pub speech: bool,
}

impl Default for Presented {
    fn default() -> Self {
        Self {
            sounds: Vec::new(),
            spoken: Vec::new(),
            messages: Vec::new(),
            message_bar: crate::message_bar::MessageBar::default(),
            speech: true,
        }
    }
}

/// **One pilot's part of a step's report** (phase 2's D6): the
/// [`super::StepReport`] fields that are the player's, for every pilot.
/// Pilot 0's are also the report's own (`fired`, `shut_down`,
/// `collision_damage`, `player_landing`), which single player reads.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct PilotReport {
    /// Shots his weapon cycle emitted this step.
    pub fired: u64,
    /// Whether his Mech is in thermal shutdown after this step.
    pub shut_down: bool,
    /// Impact damage he took from collisions this step.
    pub collision_damage: f32,
    /// His hard landing this step, each leg's share.
    pub landing: Option<f32>,
}

/// **A bot** (phase 2's D11, the census's recommendation): an AI actor
/// standing in a match's empty seat, every AI law already its own. It
/// scores as a pilot does (D9): its own shots' deaths of what its group
/// sees as hostile.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Bot {
    /// Its actor: an index into [`super::MissionRuntime::ai`].
    pub ai: usize,
    /// Its confirmed kills, by a pilot's rule.
    pub confirmed_kills: u32,
    /// **The pilot it turned on because he hit it** (`RULE` 136, his world
    /// slot), while it works him: held while his last hit on it is within
    /// [`crate::bot_react::HOLD_TICKS`], then it chooses as before the rule.
    pub turned_on: Option<u8>,
    /// **The tick its Mech was first seen down** (ADR 0269), while it is:
    /// its regeneration's clock under the match's option.
    pub down_since: Option<i32>,
}

impl Bot {
    /// The bot standing as AI actor `ai`, with no kills.
    #[must_use]
    pub fn new(ai: usize) -> Self {
        Self {
            ai,
            confirmed_kills: 0,
            turned_on: None,
            down_since: None,
        }
    }
}

/// One person's Mech and everything the runtime keeps for it.
/// Cloned once, in a net game, as the pilot was seated: his regeneration
/// ([`super::MissionRuntime::request_regeneration`]) seats him again from it.
#[derive(Debug, Clone)]
pub struct Pilot {
    // The body
    /// The pilot's Mech. AI Mechs are `ai[i].mech`.
    pub mech: MechState,
    /// The group whose resolution ends the mission, and therefore the player
    /// force.
    pub group: u8,
    /// Which entry of [`super::MissionRuntime::actors`] the player occupies, if the player's spawn
    /// was placed.
    ///
    /// Needed for two reasons that both bite. The player's placement has to track
    /// the player's Mech, or **every AI shot is aimed at a stale ghost of the spawn
    /// point**; and an impact has to be attributable to the player so that their
    /// own armour takes it.
    pub actor_index: Option<usize>,
    /// The player's collision state: how many updates in a row have ended in
    /// contact, and who with.
    ///
    /// Every actor has one; this is the player's, and [`super::AiActor::collision`]
    /// carries the rest. The recovered gate at `0x1003450A` would restrict the
    /// whole solver to the player and to movement mode `2` or `4`, and
    /// `MissionRuntime::step_collisions` argues at length for not reproducing
    /// that. See [`crate::collision`].
    pub collision: ActorCollisionState,
    /// Where the player's Mech stood before this update integrated.
    pub previous_position: Vector3,
    /// What this pilot's eight sections throw, from the chassis the client
    /// assembled (the AI's are [`super::MissionRuntime::section_throws`]).
    pub section_throws: SectionThrows,
    /// What this pilot's **scatter** throws (the AI's are
    /// [`super::MissionRuntime::scatter_throws`]).
    pub scatter_throws: Vec<PartThrow>,
    /// Which sections' throws carry this pilot's muzzles (the AI's are
    /// [`super::MissionRuntime::muzzle_carriers`]).
    pub muzzle_carriers: crate::thrown_muzzles::MuzzleCarriers,
    /// The two body nodes a fall tests against the ground, copied onto the
    /// pilot's Mech at its step (the AI's are
    /// [`super::MissionRuntime::landing_nodes`]).
    pub landing_nodes: [Option<crate::mech::LandingNode>; 2],
    /// Where this pilot's torso twist turns (the AI's are
    /// [`super::MissionRuntime::torso_pivots`]).
    pub torso_pivot: Option<Vector3>,
    /// The nodes already thrown off this pilot's Mech.
    pub(super) thrown_nodes: std::collections::BTreeSet<i32>,
    /// The player's own avoidance state, for the autopilot's probe
    /// (`0x100643E1` on the player's object).
    pub(super) avoidance: steering::AvoidanceState,
    // The controls and their request bytes
    /// **The player's request inputs that were already true last step.**
    ///
    /// The original's dispatch reads these as *request bytes* and clears each
    /// one the moment it handles it, so a press does its thing once however
    /// long the key is held. This project cannot clear the caller's field â€” the
    /// input arrives by value â€” so it remembers instead, and a request only
    /// acts on the step where it goes from false to true.
    ///
    /// **Without it a single press acts about three times.** The simulation
    /// runs at 181 ticks a second and a client at sixty frames steps it three
    /// times a frame with one input; the client holds a request latch for the
    /// whole frame, on purpose, so that a press during a paused frame is not
    /// thrown away. Both halves are right and the product was that `\`
    /// toggled group fire three times a press and said all three state names.
    /// See [`super::MissionRuntime::step_weapon_group_commands`].
    pub(super) request_edges: RequestEdges,
    /// **Whether the held trigger fires the selected weapon alone**, the
    /// module's global `[0x100A1128]`.
    ///
    /// **The shipped `.data` opens it at `1`**, which is *chain fire* in the
    /// module's own naming and is what a pilot starts a mission in: the
    /// trigger fires the selected weapon and nothing else. Clearing it â€” which
    /// `TOGGLE_GROUP_FIRE` does, saying *Group fire engaged* â€” makes the
    /// dispatch copy the trigger byte `+0x25` into the group-fire byte `+0x27`
    /// and clear the trigger, so a held trigger then walks the cursor's group
    /// one weapon per press.
    ///
    /// **Reading the compiled default off `.data` rather than assuming a
    /// zeroed global is the whole of this field.** At zero every existing
    /// firing test in this crate changes behaviour, because the trigger stops
    /// firing what the pilot selected.
    ///
    /// **A global in the module and not per Mech**, because only the local
    /// player's dispatch reads it â€” four references in the whole module, three
    /// of them the toggle itself. See
    /// [`super::MissionRuntime::step_weapon_group_commands`].
    pub chain_fire: bool,
    /// **Each weapon group's fire mode** under `RULE` 135
    /// ([`crate::group_keys::GroupKeys::Groups`], Enhanced's column, ADR
    /// 0267): `true` a group in group fire, `false` in chain fire, every
    /// group in chain fire at the start (the shipped state). The toggle
    /// flips the selected weapon's group; under every other rule it is
    /// unread and [`Self::chain_fire`] is the whole Mech's. The simulation's
    /// own record, so a recording (which holds the toggle's press and the
    /// selection) replays it.
    pub group_fire_by_group: [bool; crate::group_keys::WEAPON_GROUPS],
    /// **The autopilot is flying the Mech**: `mech[+0x20][+0xDF0]`, which
    /// `TOGGLE_AUTOPILOT` flips. See [`super::MissionRuntime::step_autopilot`].
    pub autopilot: bool,
    /// `mech[+0x4C][+0x43]`, the toggle's request byte: set by the key, by
    /// touching the turn control or `FEET_TO_TORSO` while the autopilot flies,
    /// and by the acquisition keys (`docs/behavior/player-command-block.md`).
    pub(super) autopilot_request: bool,
    /// **The command block's turn, `cmd[+0xC]`, while the autopilot holds
    /// it.** Off the autopilot the pilot's turn is copied in every update
    /// (`0x1003A974`); on it, only the drive writes it, and an update where
    /// nothing does keeps the last.
    pub(super) autopilot_turn: f32,
    /// **A throttle the autopilot wrote, `cmd[+8]`, standing until the pilot
    /// moves theirs.** See [`ThrottleLatch`].
    pub throttle_latch: Option<ThrottleLatch>,
    /// The legs-to-torso alignment's hold on the pan command (item 21). See
    /// [`LegAlign`].
    pub leg_align: LegAlign,
    /// The navigation point the nav-point keys select, the original's
    /// `mech[+0x104]`.
    ///
    /// **Written by the same cycle that writes the target handle**, and only
    /// when the cycle lands on a marker. So the two are not independent: a
    /// nav-point key retargets, and a target key that happens to land on a
    /// marker also moves the navigation point.
    pub navpoint: Option<TargetHandle>,
    /// `INSPECT_TARGET`'s request byte: the command block's `+0x3B`, which
    /// for the local player is the global `[0x100A7B23]` the key handler
    /// writes.
    ///
    /// A one-shot. The identification step reads it, clears it, and only then
    /// identifies; see [`super::MissionRuntime::step_identification`] and
    /// `docs/behavior/player-command-block.md`.
    pub pending_inspect: bool,
    /// `JETTISON_AMMO`'s request, the original's `[0x100AD348]`.
    ///
    /// **Not part of the command block.** The key handler `0x10026E30` writes
    /// a global of its own and the per-Mech update tests and clears it at
    /// `0x1003B95D`, one of three such globals in a row. See
    /// [`super::MissionRuntime::request_jettison`].
    pub pending_jettison: bool,
    /// `EJECT`'s request: the original's key handler `0x100271B8` calls the
    /// eject action at once; here the step spends it, after the jettison and
    /// before the player-only pass. See [`super::MissionRuntime::request_eject`].
    pub pending_eject: bool,
    /// `OVERRIDE_SHUTDOWN` pressed and not yet spent. See
    /// [`super::MissionRuntime::request_shutdown_override`].
    pub(super) pending_shutdown_override: bool,
    /// **The pilot's power request**, `[0x100AD364]`: `-1` to shut the
    /// reactor down, `1` to start it up, `0` none. See
    /// [`super::MissionRuntime::request_power_toggle`].
    pub(super) power_request: i32,
    // Targeting and the lock
    /// The target the player holds, the targeting record's `+0xDC`: what the
    /// HUD's box, readout and pane draw and what the reticle's band tests.
    /// Set by the acquisition keys; dropped by the identification step when
    /// its validator refuses it.
    pub lock: Option<TargetHandle>,
    /// **What the aim ray last named**, `[0x100B1954]`: the object whose node
    /// the reticle ray met, for `TARGET_AT_RETICLE`. See
    /// [`super::MissionRuntime::cast_reticle_ray`] for when it changes and when it does not.
    pub reticle_node: Option<TargetHandle>,
    /// The actor or static this tick's reticle ray met, whatever the latch
    /// kept.
    pub reticle_contact: Option<TargetHandle>,
    /// **The restriction-bypass latch**, `[0x100B18CC]`: which acquisition
    /// gesture the player made last. The contact cycle clears it at its head
    /// for the local player (`0x10066C17`) and `TARGET_AT_RETICLE` sets it as
    /// its last statement (`0x10067CF1`). While it is set, the actor and
    /// static validators skip the player's visibility gates, so a target taken
    /// under the crosshair stays held where one taken by cycling would not.
    ///
    /// The original's latch is module-scope and survives a mission; this one
    /// lives with the mission and opens clear. See
    /// `docs/behavior/sensor-contacts-and-target-lock.md`.
    pub restriction_bypass: bool,
    /// The acquisition result the identification step publishes,
    /// `[0x100B18C8]`, and only for the local player.
    ///
    /// Cleared at the top of every step that reaches a valid target, so it
    /// reports the step it was produced in rather than the last one that said
    /// anything.
    pub acquisition_result: crate::sensors::AcquisitionResult,
    /// The target readout's timed swap, `[0x100B18B0]`: what an inspection
    /// put in place of the target's name, and until which tick.
    ///
    /// `None` until an inspection resolves; see [`InspectionReadout`].
    pub inspection_readout: Option<InspectionReadout>,
    /// The player's **missile lock** on that target: the cone, the dwell
    /// and the three bits the HUD draws.
    ///
    /// Distinct from [`Self::lock`], which is the target *handle* â€”
    /// the original's `obj[+0xDC]`, what the targeting keys select and what
    /// the HUD's box frames. This is the original's `+0xE40` lock bits and
    /// its `+0xDBC` dwell, which are earned on top of a held target and only
    /// by a guided weapon. See [`crate::target_lock`].
    pub missile_lock: crate::target_lock::TargetLock,
    /// What the lock last decided from.
    ///
    /// **An instrument**, and kept because a lock that does not come has
    /// four possible reasons and the state alone tells you none of them:
    /// no guided weapon, no lockable target, out of the range band, or
    /// outside the cone. See `MERCS_SELFTEST_TRACE_LOCK`.
    pub missile_lock_conditions: crate::target_lock::LockConditions,
    /// What the lock's sight line found on the last update that asked it
    /// ([`lock_sight`]; an instrument, as the conditions are).
    pub lock_sight: lock_sight::LockSight,
    /// **The lock is told, not earned** (a net game's client, ADR 0114):
    /// the step leaves [`Self::missile_lock`] as it was written, the
    /// server's, since the client's prediction holds no other actor to earn
    /// one on; the tones and the firing path read it as they read an
    /// earned one. Never set in single player.
    pub lock_told: bool,
    /// **The player's newest shot, when it is a missile** (`[0x1008EB70]`):
    /// the creator writes the entry for the player's shot of a missile type
    /// and clears it for any other (`0x1006CC2D`â€“`0x1006CC70`), so a laser
    /// fired after a missile leaves the ordnance camera nothing to take.
    pub(super) missile_entry: Option<usize>,
    /// What the player is attacking, as the reactive acquisition and the peer
    /// claim see it: the player's own `+0x17A` while his `+0x176` is 3.
    ///
    /// **Both builds' attacker mark under [`PlayerAttack::Struck`]** (R19,
    /// `RULE` 71, a placeholder; [`crate::player_attack`]): the actor his
    /// shot last struck or the opposing actor he last touched, until another
    /// or his death. **Under [`PlayerAttack::Aimed`], this project's
    /// stand-in** before it: what lay under his reticle on a tick his
    /// weapons emitted a shot, and nothing on any other tick.
    ///
    /// It is what makes an AI actor **shoot back** at the player specifically. The
    /// work-assignment path engages the player without it.
    ///
    /// [`PlayerAttack::Struck`]: crate::player_attack::PlayerAttack::Struck
    /// [`PlayerAttack::Aimed`]: crate::player_attack::PlayerAttack::Aimed
    pub attack_target: Option<TargetHandle>,
    /// Both builds' mark, kept under either rule, and the per-opportunity
    /// count of both rules beside it.
    pub attack_marks: crate::player_attack::Marks,
    // Damage and fate
    /// The player's sections whose armour has been breached, a bit a
    /// section: the runtime section's `+0x26 & 0x4000`, which keeps
    /// [`crate::audio::BREACH_SOUND`] to the first breach.
    pub(super) breached: u8,
    /// **Each HUD element's damage state**, the word at `+6` of the
    /// thirty-four objects at `0x1025F080`: 0 at creation (`0x10017537`),
    /// stepped by one by the cockpit's own damage
    /// ([`super::MissionRuntime::damage_hud_elements`]) and never lowered. A pane blinks at 1,
    /// draws normally at 2 and shows its outline alone above that
    /// (`0x1003E960`â€“`0x1003EA5D`); the radar's, element 0, refuses light
    /// amplification at 1 or more (`0x1001F753`).
    pub hud_element_states: [i16; HUD_ELEMENT_COUNT],
    /// The player left the Mech before it died: the module's `+0xDD4 == 5`.
    ///
    /// Kept beside [`crate::mech::MechState::destroyed`] rather than in
    /// [`crate::movement::PowerState`] for the same reason the death is â€”
    /// this project never writes a destroyed state into the power word, and
    /// the module's one field carries both. See [`super::MissionRuntime::player_lifecycle`].
    pub(super) ejected: bool,
    /// **The pilot ejected by the key** ([`super::MissionRuntime::step_eject`]) rather than
    /// the auto-eject; the module keeps no such distinction, and the
    /// Enhanced HUD's failure box reads it.
    pub(super) ejected_by_key: bool,
    /// **What the death wrote for the pilot, once** ([`PilotFate`]).
    /// [`super::MissionRuntime::player_ejected`] is the lifecycle and can still turn to `5`
    /// after the death, when the wreck's own fire cooks off a bin; the
    /// status cannot. See [`super::MissionRuntime::record_pilot_fate`].
    pub(super) fate: Option<PilotFate>,
    /// **Kills the player is credited with**, the narrowed form of the
    /// original's attacker-gated tally block at `0x10036145`â€“`0x1003625B`.
    ///
    /// Bumped by [`super::MissionRuntime::light_death`] after the announcement, on the two
    /// conditions the original joins there: the recorded attacker is the
    /// player's own shot source ([`super::MissionRuntime::player_shot_source`], the gate at
    /// `0x1003614E`) and the victim's allegiance is
    /// [`crate::ai::ActorAllegiance::Opposing`] (relation `1`, the same test
    /// [`super::MissionRuntime::announce_kill`] applies). Read through
    /// [`super::MissionRuntime::confirmed_kills`].
    ///
    /// **It is the sum of the original's two relation-`1` tallies inside that
    /// gate**, `0x101FD6E7` for a victim of class `1` and `0x101FD724` for
    /// every other class; the break-down by class, the six further tallies
    /// behind `[obj+0x14] & 0x1400` â€” which are *not* behind the attacker gate
    /// â€” and the score `[0x100AD338]` are not built. The kill table at
    /// `0x101FD732` is dead code in the original. See
    /// `docs/behavior/damage-resolution.md`, *Kill attribution*.
    ///
    /// **The class-`1` half is the one salvage wants.** The candidate link
    /// `0x10059A10` sits on the class-`1` relation-`1` arm alone, so an enemy
    /// *vehicle* the player kills counts here and is not a salvage candidate
    /// in the original. A consumer that needs the distinction has to take it
    /// from [`super::MissionRuntime::killed_by`] and the victim's class, not from this number.
    pub(super) confirmed_kills: u32,
    /// The view mode the ending forces this tick, if it forces one:
    /// `0x10023385`'s argument. Kept rather than acted on, because the kernel
    /// owns no camera. See [`super::MissionRuntime::step_player_end`].
    pub(super) end_view_mode: Option<i32>,
    /// **His own ending in a net game** (phase 2's D5): down, watching, and
    /// whether he may regenerate. Single player's is the mission's
    /// ([`super::MissionRuntime::mission_end`]). See
    /// [`crate::mission_end::PilotEnd`].
    pub(super) end: crate::mission_end::PilotEnd,
    /// The regeneration asked for (the viewpoint hold's `SPACEBAR` under the
    /// match's regeneration), spent at his next pass.
    pub(super) pending_regeneration: bool,
    /// **The pilot as he was seated**, kept at his first pass in a net game:
    /// what a regeneration seats again (his Mech whole, at his start).
    pub(super) start: Option<Box<Pilot>>,
    // Presentation cues, drained by this pilot's client
    /// Whether the view is the cockpit's: the flag at `[0x100A6E48]` the
    /// camera writes `1` at `0x10023C69`, which every placed request's
    /// caller hands the builder as its halving flag, and which the firing
    /// path reads to give the player's own shot its non-placed, half-level
    /// request. **A stand-in for the camera's own write**: the simulation
    /// has no camera, so the client sets it from its view, and it starts
    /// as the cockpit. Not simulation state: nothing but the sound requests
    /// read it.
    pub cockpit_view: bool,
    /// **The hits the player took this step** (`docs/PLAN_ENHANCED_HUD.md`,
    /// E6's *Scanlines and damage on the displays*): every blow the damage
    /// dispatcher ([`super::MissionRuntime::deliver`]) was handed for the player's Mech — a
    /// shot, a splash, a collision — cleared at the start of the next step,
    /// as `sounds` is. A presentation event: nothing reads it back, and the
    /// fingerprint does not see it.
    pub hits: Vec<PlayerHit>,
    /// **The jolts of the cockpit view asked for this step**, cleared at
    /// the start of the next as [`Self::hits`] is: a presentation
    /// event the fingerprint does not see.
    pub jolts: Vec<PlayerJolt>,
    /// **The player's contacts this step and what came of each**, cleared
    /// as [`Self::jolts`] is; for the flight log.
    pub contacts: Vec<PlayerContact>,
    /// The collision jolt's once-a-contact latch, `[0x100AD340]`: set by
    /// any contact the player's update takes in the cockpit, cleared by an
    /// update with none. Presentation: it gates a jolt and a sound only.
    pub(super) jolt_contact_latch: bool,
    /// **The palette dip asked for**, `[0x100A66CC]`: set by a blow on a
    /// breached head or centre torso and by an ammunition explosion, taken
    /// by the player pass ([`super::MissionRuntime::step_player_pass_cues`]).
    pub(super) palette_dip_asked: bool,
    /// **The dips asked for this mission**, `[0x100A66DC]`, which nothing
    /// in the original resets; each lengthens the next
    /// ([`super::classic_palette_dip_ticks`]). A host compares it with the count
    /// it has seen, as it does [`super::MissionRuntime::nukes_fired`], and fades to
    /// [`super::PALETTE_DIP_SLOT`] for [`Self::palette_dip_ticks`].
    pub palette_dips: u32,
    /// The last dip's length in ticks.
    pub palette_dip_ticks: i32,
    /// The tick `Heat level critical` was last said on, or `None` while the
    /// line is armed: `[0x100AD330]` and `[0x100AD33C]` together. See
    /// [`super::MissionRuntime::step_computer_messages`].
    pub(super) heat_warned: Option<i32>,
    /// Whether the shutdown line has been said for the shutdown now in force.
    /// See [`super::MissionRuntime::step_computer_messages`].
    pub(super) shutdown_announced: bool,
    /// Whether the overheat warning has been given for the latch now in
    /// force: the module's `+0xE40 & 4`.
    pub(super) overheat_announced: bool,
    /// `[0x100A66D4]`: `MECXLOCK` has been played for the lock now held.
    /// Cleared when the lock drops, and — like the pass's other two latches —
    /// **frozen while the view is external**. See
    /// [`super::MissionRuntime::step_player_pass_cues`].
    pub(super) lock_tone_announced: bool,
    /// `[0x100A66D8]`: `MECBYHLX` has been played for the dwell now live.
    pub(super) dwell_tone_announced: bool,
    /// The player's lifecycle word as the player pass last saw it,
    /// `[0x100A66D0]`. **Opens at `OFF`**, which is the recovered initial
    /// value and not a choice: the address falls in the uninitialised tail of
    /// `.data` — virtual size `0x2629B0` against `0x1D200` of raw — and the
    /// module has no initialiser for it, only the read at `0x10017D63` and
    /// the store at `0x10017DC6`. The player spawns `OFF` too, so the pass's
    /// first frame sees the start-up's `STARTING`, which has no cue, and a
    /// mission opens on the running cue **at the end of its start-up**, six
    /// to eight seconds in. See [`super::MissionRuntime::step_player_pass_cues`].
    pub(super) announced_lifecycle: i32,
    /// The tick the jets' roar was last asked for, while they fire; `None`
    /// once they stop, so the next jump starts its roar at once. See
    /// `request_jump_jets`. Not simulation state.
    pub(super) jet_roar_started: Option<i32>,
    /// **What he is told** (phase 2's D6), every pilot's but pilot 0's,
    /// whose are the runtime's own fields. See [`Presented`].
    pub presented: Presented,
    /// **His part of the step's report**, every pilot's, pilot 0's
    /// included. See [`PilotReport`].
    pub report: PilotReport,
}

impl Pilot {
    /// A pilot in his Mech, as the runtime's constructor seats pilot 0.
    #[must_use]
    pub fn new(mech: MechState) -> Self {
        Self {
            mech,
            group: 0,
            actor_index: None,
            collision: ActorCollisionState::default(),
            previous_position: Vector3::default(),
            section_throws: SectionThrows::default(),
            scatter_throws: Vec::new(),
            muzzle_carriers: Default::default(),
            landing_nodes: [None; 2],
            torso_pivot: None,
            thrown_nodes: std::collections::BTreeSet::new(),
            avoidance: steering::AvoidanceState::default(),
            request_edges: RequestEdges::default(),
            chain_fire: true,
            group_fire_by_group: [false; crate::group_keys::WEAPON_GROUPS],
            autopilot: false,
            autopilot_request: false,
            autopilot_turn: 0.0,
            throttle_latch: None,
            leg_align: LegAlign::default(),
            navpoint: None,
            pending_inspect: false,
            pending_jettison: false,
            pending_eject: false,
            pending_shutdown_override: false,
            power_request: 0,
            lock: None,
            reticle_node: None,
            reticle_contact: None,
            restriction_bypass: false,
            acquisition_result: crate::sensors::AcquisitionResult::NotResolved,
            inspection_readout: None,
            missile_lock: crate::target_lock::TargetLock::default(),
            missile_lock_conditions: crate::target_lock::LockConditions::default(),
            lock_sight: lock_sight::LockSight::default(),
            lock_told: false,
            missile_entry: None,
            attack_target: None,
            attack_marks: crate::player_attack::Marks::default(),
            breached: 0,
            hud_element_states: [0; HUD_ELEMENT_COUNT],
            ejected: false,
            ejected_by_key: false,
            fate: None,
            confirmed_kills: 0,
            end_view_mode: None,
            end: crate::mission_end::PilotEnd::default(),
            pending_regeneration: false,
            start: None,
            cockpit_view: true,
            hits: Vec::new(),
            jolts: Vec::new(),
            contacts: Vec::new(),
            jolt_contact_latch: false,
            palette_dip_asked: false,
            palette_dips: 0,
            palette_dip_ticks: 0,
            heat_warned: None,
            shutdown_announced: false,
            overheat_announced: false,
            lock_tone_announced: false,
            dwell_tone_announced: false,
            announced_lifecycle: movement::power::OFF,
            jet_roar_started: None,
            presented: Presented::default(),
            report: PilotReport::default(),
        }
    }
}
