# Phase 2 census: the one player, before many pilots

The reading project notes's phase 2 needs
before anyone edits: every field that is the player's, every law that asks
"is this the player?", every reader of `World::multiplayer` and the
original's network branches, the size of the mechanical first commit, and
an order of commits. Read at `net/main` c966c0f2 (2026-10-31). Line
numbers are that tree's; `mr:` is `crates/mercs-sim/src/mission_runtime.rs`.

Nothing here was changed. The decisions the phase needs are marked **D1**
to **D15** and gathered in *Decisions* at the end.

## How this was counted

Scripts in `<lane-scratch>\census\` (not committed): `census.py`,
`pilotcount.py`, `byfn.py`, `rows.py`, over every `.rs` under `crates/`.

- **Test or code.** A line is a test line when its file is under a
  `tests/` directory or named `*_tests.rs`, or it sits in a
  `#[cfg(test)]` block (found by brace counting). `mr:` is code up to line
  15896; its `mod tests` runs from 15897.
- **Receivers.** `mech`, `collision`, `previous_position`, `aim`,
  `sounds`, `spoken`, `messages`, `message_bar`, `mission_end`,
  `cockpit_view`, `chain_fire`, `speech`, `lance_*`, `killed_by` and
  `damage_live` are common names, so they are counted only on a
  `MissionRuntime` receiver: `self.` inside an `impl MissionRuntime` file
  (`mission_runtime.rs`, `mission_runtime/{lock_sight,relief_ai}.rs`,
  `relief.rs`, `disable_on_leg.rs`; `impl AiActor`, mr:2274-2341, excluded),
  or `runtime.`, `rt.`, `_rt.` anywhere (which takes in
  `client.runtime.`, `self.runtime.`, `probe.client.runtime.`). The
  `player_*` names and the rest are counted on any receiver.
- **Writers** are assignments (`=`, `op=`) to the field or a sub-field,
  `&mut` borrows (including `std::mem::take(&mut ...)`) and calls of a
  listed set of mutating method names (`push`, `clear`, `insert`, `take`,
  `step*`, `set_*`, `mark`, `reset`, ...). A mutation through any other
  method name is not listed as a writer; that matters for `mech` (its
  methods), `collision.begin_update()` (mr:14099), `player_missile_lock`,
  `lance_voices.assign`, `message_bar`, `mission_end`. The initialiser in
  `MissionRuntime::new` (mr:3599-3830) writes every field once and is not
  listed.
- **Readers** are every other use, as *code/tests* per crate.
- **False positives kept in the counts, named here**: `.player_group`
  also matches `MissionState::player_group` (`mission.rs:414`, 3 code
  uses in mercs-sim) and `GroupAssembly::player_group`
  (`mercs-assets/src/groups.rs`, `mercs-tool/src/texture_census/walk.rs`);
  `.confirmed_kills` matches the campaign's own handoff structs
  (`mercs-campaign/src/settlement.rs`, `debrief.rs`,
  `mercs-shell/src/shell/career_records.rs`); `.player_attack` matches the
  campaign ruleset's lever of the same name (`mercs-campaign/src/save.rs`,
  `mercs-shell/src/ruleset.rs`). `stand_ins.*` counts include the
  `player_actor:` lines of the 54 `StandIns` literals in mercs-app's tests.
- **Grepped for** (besides the fields): `Struck::Player`, the
  `None`-is-the-player idiom (`None => &self.mech`, `map_or(Struck::Player`,
  "`None` is the player"), `player_actor_index`, `player_group`,
  `PLAYER_GROUP`, `stand_ins.player_actor`, `stand_in_actor`,
  `player_shot_source`, `player_world_slot`, `handle_of(Struck`,
  `is_wreck(Struck`, `listener()`, `ai_locked_on_player`,
  `player_lifecycle`, `is_local_player`, `is_player`,
  `group_leader_is_player`, `is_player_group`, `is_player_object`,
  `multiplayer`, `PlayerActor`, `PlayerForceActors`, `PlayerAligned`,
  `allegiance_of`, `LOCAL_PLAYER_*`, `ACTOR_MULTIPLAYER_SLOT`,
  `NETWORK_UPDATED`, `IDENTIFIED`, `mark_discovered`, every
  `fn *player*`, every `pub fn ...(&mut self` of `MissionRuntime`, the
  callers of `runtime.step(`, and each address of netmech.md's network
  branches (`0x100739F9`, `0x10020D25`, `0x1004FF5A`, `0x10035FAB`,
  `0x10069557`, `0x100410DC`, `0x10024CF0`, `0x10037BF7`, `0x100A6C3C`,
  ...) in the code.

## 1. The player's state

### 1.1 The proposed `Pilot`

`MissionRuntime` (mr:2376-3422) holds 204 fields. Fifty-seven are one
player's and move into a `Pilot`; the fields of 1.3 read the player but
stay with the mission, and those of 1.4 need a decision. Grouped, with the new names
(the `player_` prefix dropped):

```rust
/// One person's (or bot's) Mech and everything the runtime keeps for it.
pub struct Pilot {
    // The body
    pub mech: MechState,                          // mech
    pub group: u8,                                // player_group
    pub actor_index: Option<usize>,               // player_actor_index
    pub collision: ActorCollisionState,           // collision
    pub previous_position: Vector3,               // previous_position
    pub section_throws: SectionThrows,            // player_section_throws
    pub scatter_throws: Vec<PartThrow>,           // player_scatter_throws
    pub landing_nodes: [Option<LandingNode>; 2],  // player_landing_nodes
    pub torso_pivot: Option<Vector3>,             // player_torso_pivot
    thrown_nodes: BTreeSet<i32>,                  // player_thrown_nodes
    avoidance: steering::AvoidanceState,          // player_avoidance
    // The controls and their request bytes
    request_edges: RequestEdges,                  // request_edges
    pub chain_fire: bool,                         // chain_fire
    pub autopilot: bool,                          // player_autopilot
    autopilot_request: bool,                      // autopilot_request
    autopilot_turn: f32,                          // player_autopilot_turn
    pub throttle_latch: Option<ThrottleLatch>,    // player_throttle_latch
    pub navpoint: Option<TargetHandle>,           // player_navpoint
    pub pending_inspect: bool,                    // pending_inspect
    pub pending_jettison: bool,                   // pending_jettison
    pub pending_eject: bool,                      // pending_eject
    pending_shutdown_override: bool,              // pending_shutdown_override
    power_request: i32,                           // power_request
    // Targeting and the lock
    pub lock: Option<TargetHandle>,               // player_lock
    pub reticle_node: Option<TargetHandle>,       // reticle_node (D4)
    pub reticle_contact: Option<TargetHandle>,    // reticle_contact
    pub restriction_bypass: bool,                 // restriction_bypass
    pub acquisition_result: AcquisitionResult,    // acquisition_result
    pub inspection_readout: Option<InspectionReadout>, // inspection_readout
    pub missile_lock: TargetLock,                 // player_missile_lock
    pub missile_lock_conditions: LockConditions,  // player_missile_lock_conditions
    pub lock_sight: LockSight,                    // player_lock_sight
    missile_entry: Option<usize>,                 // player_missile_entry
    pub attack_target: Option<TargetHandle>,      // player_attack_target
    pub attack_marks: player_attack::Marks,       // player_attack_marks
    // Damage and fate
    breached: u8,                                 // player_breached
    pub hud_element_states: [i16; HUD_ELEMENT_COUNT], // hud_element_states
    ejected: bool,                                // player_ejected
    ejected_by_key: bool,                         // player_ejected_by_key
    fate: Option<PilotFate>,                      // pilot_fate
    confirmed_kills: u32,                         // confirmed_kills (D9)
    end_view_mode: Option<i32>,                   // end_view_mode (D5)
    // Presentation cues, drained by this pilot's client
    pub cockpit_view: bool,                       // cockpit_view (D6)
    pub hits: Vec<PlayerHit>,                     // player_hits
    pub jolts: Vec<PlayerJolt>,                   // player_jolts
    pub contacts: Vec<PlayerContact>,             // player_contacts
    jolt_contact_latch: bool,                     // jolt_contact_latch
    palette_dip_asked: bool,                      // palette_dip_asked
    pub palette_dips: u32,                        // palette_dips
    pub palette_dip_ticks: i32,                   // palette_dip_ticks
    heat_warned: Option<i32>,                     // heat_warned
    shutdown_announced: bool,                     // shutdown_announced
    overheat_announced: bool,                     // overheat_announced
    lock_tone_announced: bool,                    // lock_tone_announced
    dwell_tone_announced: bool,                   // dwell_tone_announced
    announced_lifecycle: i32,                     // announced_lifecycle
    jet_roar_started: Option<i32>,                // jet_roar_started
}
```

Names to mind: `mercs_sim::pilot` is already the AI's pilot-record module
(`pilot::record`, `PilotRecord`), `PilotFate` is mr:875, and
`mercs_app::held_watch::Pilot` (`held_watch.rs:25`) is an enum. A
`mission_runtime/pilot.rs` holding `Pilot` keeps them apart.

### 1.2 Every per-pilot field

*Reads* are code/tests per crate (sim, client, app, assets, tool, ...).
*Writers* are code sites (see *How this was counted*).

#### The body

| Field (mr:) | Type | Meaning | Writers | Reads |
| --- | --- | --- | --- | --- |
| `mech` (2377) | `MechState` | The player's Mech. AI Mechs are `ai[i].mech`. | sim: 27 assignment and `&mut` sites, mr:4520, 7919, 7959, 9139, 9147, 9446, 9887, 9986-9988, 10003-10004, 10666, 10932, 12260, 12288, 13090, 13885, 14376, 14986, 15000, 15046, 15091, 15155, 15226; `spawn_beside.rs:301`, `spawn_clear.rs:539`; plus its own methods. assets `mission_runtime.rs:1484-1522` (7, `assemble`); app `held_watch.rs:195-202,356`, `buz1_mesa.rs:1416`, `objective_census.rs:382`; client 135 (probes, `campaign.rs`, `missile_clip.rs`, `main.rs` 9) | sim 142/420, client 226/173, app 18/401 |
| `player_group` (3082) | `u8` | The player's group: "the group whose resolution ends the mission, and therefore the player force". | assets `mission_runtime.rs:1546` (`assemble`) | sim 24/4, client 27/21, app 6/11, assets 1/5, tool 1/0 (counts include `MissionState`'s and `GroupAssembly`'s fields of the same name) |
| `player_actor_index` (3090) | `Option<usize>` | Which entry of `actors` the player occupies; the join to `actor_handles`, `actor_muzzles`, the world slot. | assets `mission_runtime.rs:1574` | sim 18/45, client 32/3, app 3/15, tool 1/0 |
| `collision` (3099) | `ActorCollisionState` | The player's contact streak and partner; `AiActor::collision` is the rest. | mr:14099 (`begin_update`), 14310 | sim 6/15, client 2/14, app 0/11 |
| `previous_position` (3101) | `Vector3` | Where the player stood before this update integrated. | mr:15009; client 11 probes (`probe.rs:389`, `probe/*_review.rs`, `hull_shot.rs:233`) | sim 2/0, client 0/3, app 0/10 |
| `player_section_throws` (2966) | `SectionThrows` | What the player's eight sections throw, from the chassis. | client `main.rs:16707` (`build_mission`) | sim 1/0, client 1/0, app 0/3 |
| `player_scatter_throws` (2974) | `Vec<PartThrow>` | The player's scatter. | client `main.rs:16708` | sim 1/0 |
| `player_landing_nodes` (2980) | `[Option<LandingNode>; 2]` | The two body nodes a fall tests; copied onto the Mech each step (mr:15046). | client `main.rs:16779` | sim 1/0 |
| `player_torso_pivot` (2991) | `Option<Vector3>` | Where the player's torso turns. | client `main.rs:16735` | sim 1/0, app 0/1 |
| `player_thrown_nodes` (2998, private) | `BTreeSet<i32>` | Nodes already thrown off the player. | mr:13133, 13160 (`throw_listed`) | sim 1/0 |
| `player_avoidance` (3240, private) | `AvoidanceState` | The autopilot's probe state on the player's object. | mr:4908 (`step_autopilot`) | sim 1/0 |

#### The controls

| Field (mr:) | Type | Meaning | Writers | Reads |
| --- | --- | --- | --- | --- |
| `request_edges` (3061, private) | `RequestEdges` | The player's request inputs true last step (group fire, next group, assign). | mr:9421 | sim 1/0 |
| `chain_fire` (2527) | `bool` | The module global `[0x100A1128]`: the held trigger fires the selected weapon alone. The local player's. | mr:9435 | sim 3/12 |
| `player_autopilot` (3233) | `bool` | `mech[+0x20][+0xDF0]`, the autopilot flies the Mech. | mr:4809, 4875 | sim 9/7, app 1/0 |
| `autopilot_request` (3237, private) | `bool` | The toggle's request byte. | mr:4164, 4413, 4451, 4766, 4806, 4808 | none beyond the writers' own tests |
| `player_autopilot_turn` (3245, private) | `f32` | `cmd[+0xC]` while the autopilot holds it. | mr:4823, 4924 | sim 1/0 |
| `player_throttle_latch` (3248) | `Option<ThrottleLatch>` | A throttle the autopilot wrote, standing until the pilot moves his. | mr:4802, 4933 | sim 1/1, client 1/0 |
| `player_navpoint` (3263) | `Option<TargetHandle>` | `mech[+0x104]`, the selected nav point. | mr:4158, 4852, 4876 | sim 3/7 |
| `pending_inspect` (3363) | `bool` | `INSPECT_TARGET`'s request byte. | mr:4471, 4587 (`take`) | sim 0/1 |
| `pending_jettison` (3370) | `bool` | `JETTISON_AMMO`'s request `[0x100AD348]`. | mr:4479, 4532 | sim 0/1 |
| `pending_eject` (3374) | `bool` | `EJECT`'s request. | mr:4485, 4503 | none |
| `pending_shutdown_override` (3342, private) | `bool` | `OVERRIDE_SHUTDOWN` pressed and not spent. | mr:9926, 9882 | none |
| `power_request` (3346, private) | `i32` | `[0x100AD364]`, the pilot's power request. | mr:9944, 9989, 10005 | sim 1/1 |

#### Targeting and the lock

| Field (mr:) | Type | Meaning | Writers | Reads |
| --- | --- | --- | --- | --- |
| `player_lock` (3147) | `Option<TargetHandle>` | The targeting record's `+0xDC`: the held target. | mr:4155, 4399, 4406, 4448, 4460, 4617, 12536; client 12 (`main.rs:19152,19177`, `compare.rs:1198`, `missile_clip.rs:313`, 8 probes) | sim 12/32, client 14/4, app 0/11 |
| `reticle_node` (3159) | `Option<TargetHandle>` | `[0x100B1954]`, what the aim ray last named. **Also cleared by any AI actor's aim-ray miss** (mr:5156, `0x1006DD2A`), by a static's death (mr:11280) and a Mech's (mr:12539). | mr:5076, 5078, 5156, 11280, 12539 | sim 3/3 |
| `reticle_contact` (3162) | `Option<TargetHandle>` | What this tick's reticle ray met. | mr:5071 | sim 1/1 |
| `restriction_bypass` (3173) | `bool` | `[0x100B18CC]`, the last acquisition gesture (one module global for every observer in the original). | mr:4145, 4442, 4454; client `compare.rs:1199` | sim 1/11, client 0/2, app 0/3 |
| `acquisition_result` (3381) | `AcquisitionResult` | `[0x100B18C8]`, published only for the local player. | mr:4627, 4704 | sim 0/6, client 0/2, app 0/1 |
| `inspection_readout` (3386) | `Option<InspectionReadout>` | `[0x100B18B0]`, the readout's timed swap. | mr:4596, 4751 | sim 1/5, client 0/1, app 1/0 |
| `player_missile_lock` (3355) | `TargetLock` | The player's missile lock: cone, dwell, the HUD's three bits. | mr:5353 (`step_missile_lock`) | sim 3/26, client 5/0, app 2/5 |
| `player_missile_lock_conditions` (3393) | `LockConditions` | An instrument: what the lock last decided from. | mr:5354 | sim 0/2, client 1/0, app 0/1 |
| `player_lock_sight` (3396) | `LockSight` | An instrument: the lock's sight line. | `lock_sight.rs:112-116` | sim 0/5, client 1/0 |
| `player_missile_entry` (3335, private) | `Option<usize>` | `[0x1008EB70]`, the player's newest missile (the ordnance camera). | mr:15219 | sim 1/3 |
| `player_attack_target` (3123) | `Option<TargetHandle>` | What the player attacks, as the AI's reactive scan and peer claim see it (his `+0x17A`). | mr:4069, 4087, 12527, 12532 | sim 2/3, client 1/0, app 0/1 |
| `player_attack_marks` (3131) | `player_attack::Marks` | Both builds' mark and the per-opportunity count. | mr:12530; `player_attack.rs:394`; client `main.rs:18545` | sim 8/6, client 2/0, app 0/20 |

#### Damage and fate

| Field (mr:) | Type | Meaning | Writers | Reads |
| --- | --- | --- | --- | --- |
| `player_breached` (2428, private) | `u8` | Sections whose armour is breached (`+0x26 & 0x4000`), for the first-breach sound. | mr:11598 | sim 1/0 |
| `hud_element_states` (3155) | `[i16; 34]` | Each HUD element's damage state, stepped by the cockpit's own damage. | mr:11683; client `main.rs:17366,19688` | sim 1/3, client 5/0 |
| `player_ejected` (3308, private) | `bool` | `+0xDD4 == 5`. | mr:4516, 12075, 12558 | sim 7/10, client 8/0 (through `player_ejected()`) |
| `player_ejected_by_key` (3312, private) | `bool` | Ejected by the key, for the Enhanced HUD's failure box. | mr:4517, 12559 | sim 1/3, client 2/0 |
| `pilot_fate` (3317, private) | `Option<PilotFate>` | What the death wrote for the pilot, once (the campaign reads it). | mr:9697 | sim 3/5, client 1/0 |
| `confirmed_kills` (3225, private) | `u32` | Kills the player is credited with (`0x10036145`-`0x1003625B`, narrowed). | mr:12583 | sim 1/15, client 3/4, app 0/8 (+ campaign/shell false positives) |
| `end_view_mode` (3339, private) | `Option<i32>` | The view mode the ending forces (`0x10023385`). | mr:9750 | sim 1/1 |

#### Presentation cues

None of these draws from a random stream (checked: `request_sound`,
`request_panned_sound`, `post_message`, `post_report`, `report_lancemate`,
`request_body_sounds`, `step_player_pass_cues` read no `random`), so none
can move a fingerprint.

| Field (mr:) | Type | Meaning | Writers | Reads |
| --- | --- | --- | --- | --- |
| `cockpit_view` (2470) | `bool` | `[0x100A6E48]`, the camera is the cockpit's; halves and gates sound requests. Set by the client. | client 17 (`main.rs:14024,14271,14617,14624,14766-14789,14905`; 8 probes) | sim 7/10, client 2/0 |
| `player_hits` (2394) | `Vec<PlayerHit>` | Blows the player took this step. | mr:11558, 14953 | sim 0/5, client 6/1, app 0/4 |
| `player_jolts` (2405) | `Vec<PlayerJolt>` | Cockpit jolts asked for. | mr:10537, 14955 | sim 0/4, client 2/0 |
| `player_contacts` (2408) | `Vec<PlayerContact>` | The player's contacts, for the flight log. | mr:10554, 14364, 14956 | client 1/0 |
| `jolt_contact_latch` (2412, private) | `bool` | `[0x100AD340]`, the collision jolt's once-a-contact latch. | mr:10569, 14306 | sim 1/0 |
| `palette_dip_asked` (2416, private) | `bool` | `[0x100A66CC]`. | mr:9757, 11603, 12022 | none |
| `palette_dips` (2422) | `u32` | `[0x100A66DC]`, dips this mission. | mr:9758 | sim 1/5, client 4/4 |
| `palette_dip_ticks` (2424) | `i32` | The last dip's length. | mr:9759 | sim 0/2, client 2/3 |
| `heat_warned` (3278, private) | `Option<i32>` | `[0x100AD330]`/`[0x100AD33C]`. | mr:9905, 9912 | sim 1/0 |
| `shutdown_announced` (3281, private) | `bool` | The shutdown line said. | mr:9897 | sim 1/0 |
| `overheat_announced` (3284, private) | `bool` | `+0xE40 & 4`. | mr:9873 | sim 1/0 |
| `lock_tone_announced` (3289, private) | `bool` | `[0x100A66D4]`. | mr:9788, 9795 | sim 1/0 |
| `dwell_tone_announced` (3291, private) | `bool` | `[0x100A66D8]`. | mr:9798, 9805 | sim 1/0 |
| `announced_lifecycle` (3301, private) | `i32` | `[0x100A66D0]`, the lifecycle the player pass last saw. | mr:9766 | sim 1/0 |
| `jet_roar_started` (2544, private) | `Option<i32>` | When the jets' roar was last asked for. | mr:10716, 10763 | sim 1/0 |

### 1.3 Fields that read the player but stay per mission

| Field (mr:) | Type | Why it stays | Writers | Reads |
| --- | --- | --- | --- | --- |
| `alpha_strikes` (3041), `selection_counts` (3045), `alpha_strike_heat_closest` (3064), `alpha_strike_in_band` (3066) | instruments | The **AI's** weapon-selection counters (`select_ai_weapon`, `alpha_strike_weapons`), differenced around the player's fire in `step` (mr:15070-15072, 15345-15356) but never the player's own. | mr:8791-8991, 15345-15356 | sim 2/0 each, app tests |
| `handoff_kills` (3230) | `[u32; 2]` | The career handoff's `+0x1E`/`+0x4A`, enemy kills **by anyone** (opposing is relative to the player: D1). | mr:12598 | sim 2/0, client 1/4, app 0/6 |
| `killed_by` (3200) | `BTreeMap<u16, Option<u32>>` | Per victim, `[obj+0x13C]`. The score's input (section 3). | mr:12492 | sim 1/0, client 1/0, app 0/5 |
| `damage_live` (3330) | `bool` | `[0x100AD36C]`, set when **any** Mech's start-up reaches `RUNNING`. | mr:9631, 14010 | sim 4/7, client 3/0 |
| `startup_random` (3420) | `ClassicRandom` | One generator; `step_power` draws the player's jitter first, then the AI's (mr:13885 on). Per pilot it would change the draws; it stays, drawn in slot order. | mr:13880 | sim 1/0 |
| `player_attack` (3128), `autopilot_throttles_up` (3255), `weapon_pace` (3140), `landing_credit` (2694) | rule levers | Per match, not per pilot. | client `build_mission`/`replay_mission` | see 1.2's note on false positives |
| `announced_records` (3020), `group_announced` (3021) | announcement latches | "Only the player's group is ever announced" (mr:15679-15727, by `mission.player_group`): per announcing group. | mr:15682, 15727 | sim 1/0 |
| `aim` (3037) | `Vector3` | Where the **stand-in target** sits on the player's firing line (`world_targets_along`, mr:14718). A harness device; it stays with pilot 0 (D14). | mr:15107 | sim 3/7, app 0/3 |

### 1.4 Fields that need a decision

| Field (mr:) | Type | Meaning | Writers | Reads | |
| --- | --- | --- | --- | --- | --- |
| `sounds` (2387) | `Vec<SoundRequest>` | Requests placed against **one listener**, `listener()` = the player's Mech (mr:9080), halved by `cockpit_view`. | mr:9098, 9470, 10585, 10671, 10686, 10697, 10854, 14952, 15180, 15183; client `main.rs:3453` | sim 1/31, client 1/0, assets 5/0 | D6 |
| `spoken` (2461) | `Vec<SpokenLine>` | Lines the computer and the lance spoke to the player. | mr:10067, 14957, 15711, 15743; client `main.rs:3450` | sim 0/31, client 0/1, app 0/3 | D6 |
| `messages` (3267) | `Vec<Posted>` | The computer's messages, posted by player laws and by kill announcements (`announce_kill`, mr:12688). | mr:10039, 14958 | sim 0/35, client 1/0 | D6 |
| `message_bar` (2554) | `MessageBar` | The two lines across the frame. | mr:15854 (+ `commit_line`) | sim 4/9, client 3/0, app 1/0 | D6 |
| `speech` (2451) | `bool` | `[0x1008B8A8] & 2`, a user option: spoken or printed. | client `main.rs:16163,17895` | sim 3/1, client 1/1, app 0/1 | D6 |
| `mission_end` (2551) | `MissionEnd` | How the mission stops when **the player's Mech** is destroyed or ejects (`step_player`, `mission_end.rs:157`), and the objectives' latch. | mr:9750, 15823 | sim 2/4, client 5/2, app 0/1 | D5 |
| `lance_voices` (3271), `lance_commands` (3274) | lance state | The player's lance: who stands in each point and what each was told. Assigned for the player's group only (assets `mission_runtime.rs:1553`). | `assign` (assets), `issue_order`, `change_formation` | sim 1/16 and 3/1, client 3/2 | D7 |
| `group_formation` (2436) | `BTreeMap<u8, usize>` | Per group already; *Change Formation* writes the player's group's (mr:10118). | mr:10118 | | D7 |

### 1.5 The player outside `MissionRuntime`

| Where | What | Per pilot? |
| --- | --- | --- |
| `StandIns::player_actor` (mr:79, `u32`) | The fallback shot source when the player is unplaced (`player_shot_source`, mr:8748-8752). Set to 0 by every client (`mercs-client/src/main.rs:728`, `mercs-remake/src/world_sheet_check.rs:587`, `mercs-tool/src/relief_preview.rs:212`). Code reads: sim 1. | D10 |
| `StandIns::stand_in_actor` (mr:101) | The phantom target on the player's firing line; `None` in every client. | pilot 0 only (D14) |
| `StandIns::place_player_at_spawn` (mr:179) | Whether the player starts where his group placed him (assets `mission_runtime.rs:1480`). | a match setting; every pilot |
| `MissionState::player_group` (`mission.rs:414`) | The group whose star ends the mission and is exempt from reach sequencing (`player_star`, `reach_sequencing_blocks` `mission.rs:666`). Written by `for_player_group` (`mission.rs:479`) from `assemble`. | D12 |
| `ActorObject::is_player`, `group_leader_is_player` (`world.rs:116-117`) | The player's world actor, and every actor of his group. Written at assembly (assets `mission_runtime.rs:1367,1381`) and by `publish_ai_targets` (mr:4002). Read by `World::player_slot` (`world.rs:496`), `actor_group_leader_is_player` (`world.rs:806`), `resolve_handle` (`world.rs:728`). | every pilot's actor (D2, D3) |
| `MechState::is_local_player` (`mech.rs:614`) | Already per Mech: true from `MechState::new` (`mech.rs:1137`), false for AI (`AiActor::new`, mr:2300); read by `classic_legs_may_turn` via `step_over_support` (`mech.rs:1594`). | already per pilot |
| `StepReport` (mr:979) | `fired` (987, the player's cycle), `shut_down` (1097, "the Mech"), `actor_collisions` (1314), `collision_damage` (1316), `player_landing` (1319): the player's. | per pilot, or summed (D6) |
| `flamer_heat_cap::FlamerHeat` tally (`flamer_heat_cap.rs:138-140`) | `player` and `ppc_player` counts, `admit(on_player, ...)` from mr:15551. | instrument; "on a pilot" |
| `entry_flags::Tally::dead_attacked_by_player` (`entry_flags.rs:111`) | Instrument fed by `reactive_acquire` (mr:6255-6297). | instrument; "by a pilot" |
| `difficulty::Standing::Player` (`difficulty.rs:68`) | Armour x4 and the player's cooling factor, applied at spawn (assets `mission_runtime.rs:1190`, client `campaign.rs:5099`). | every pilot (the original applies it to each machine's own Mech) |
| Assembly (`mercs-assets/src/mission_runtime.rs:1180-1580`) | **The player is the first spawn that is a Mech** (1184); its group is `player_group`, its member is `player_actor_index`; `engage_at_will = group != player.group` (1251); lance voices for its group (1553). | N pilots to N starts (commit 6) |
| `AiActor` (mr:2137) | The AI's Mech and brain. `group` (2142) decides friend from foe "per `classic_is_player_force_candidate`"; `engage_at_will` (2159) is "not in the player's group"; `input: MechInput` (2169) is already the AI's intent. | D11 |

## 2. Every law that asks "is this the player?"

A `classic_*` function is a recovered law and is not edited. Every one
found here already takes the player-ness as an **argument**, so phase 2
changes only its callers:
`classic_is_player_force_candidate` (`ai.rs:443`), `classic_next_candidate`
(`acquisition.rs`, which calls it at 249-258), `classic_range_clamp_accepts`
(`sensors.rs:530`), `classic_legs_may_turn` (`movement.rs:1603`),
`classic_slot_for_spawn` (`formation.rs:255`), `classic_next_refresh_tick`
(`steering.rs:249`), `classic_avoidance_pass` (`steering.rs:506`).
(`classic_palette_dip_ticks`, mr:959, and `classic_actor_flag_reset`,
`sensors.rs:139`, are on the player's path but ask nothing about him.)

### 2.1 The dispatch on who was struck (mechanical)

`enum Struck { Player, Ai(usize) }` (mr:1340) has **58 code sites** of
`Struck::Player` (55 in tests). An older idiom, an `Option<usize>` whose
`None` is the player, holds **22** code sites: mr:7876, 7919, 7934, 7959,
7976, 7988, 11157, 14004, 14137, 14153, 14181, 14241, 14376, 14433 (the
power loop's 13888 and the collision table's 14104 say so in a comment);
`spawn_beside.rs:293,301`, `spawn_clear.rs:531,539`;
`steer_round.rs:174,302,423`; `ActorObstacles::probe` (mr:1939). Six of
them (7988, 11157, 14004, 14181, 14241, 14433) turn the `Option` into a
`Struck` and are among the 58. Each becomes "pilot *p*"
(`Struck::Pilot(usize)`, an enum `Who` for the `Option`s) with no change
of meaning, pilot 0 throughout until commit 5. The `Option`s also reach
the reports: `spawn_beside::MovedBeside` (`spawn_beside.rs:68`, "`None`
for the player") and `relief_ai` (`relief_ai.rs:131`).

The accessors on the dispatch, mechanical: `mech_of_ref` (12251),
`mech_of` (12258), `set_internal` (12286), `actor_class_of` (12295),
`internals_of` (12303), `section_throws_of` (12312), `handle_of` (12435),
`allegiance_of` (12657), `scatter_wreck` (13051), `is_wreck` (13075),
`throw_listed` (13109-13160), `torso_twist_of` (13479), `thrown_nodes_of`
(13583), `section_point` (12097), `seek_point` (5241), `own_source`
(11011), `place_actor` (10929), `struck` (10952).

The actor-index-to-player mappings, each "is this actor index the
player's?": `elevation_channel` (5170), `probe_impact` (13426),
`torso_twist_of_actor` (13464), `actor_pitch_degrees` (13565),
`actor_scattered` (14688), `step_collisions` (14111), the muzzle lookup in
`step` (15132, 15142, 15294); in the client, 32 sites, 27 of them in `main.rs` (2.9).
They become a lookup over every pilot's `actor_index`.

### 2.2 The player's identity

| Site | In | Asks | With many pilots |
| --- | --- | --- | --- |
| mr:8748-8752 | `player_shot_source` | the player's shot source: his handle, else `stand_ins.player_actor` | per pilot: `shot_source(p)`; the fallback D10. 35 code sites call it (`own_source`, `cast_reticle_ray`, `sweep_world_for`, `roll_ai_missile_lock`, `ai_locked_on_player`, `step_landing_damage`, `request_jump_jets`, `acquire_ordnance`, `step_effects`, `ammunition_explosion`, `plant_beacon`, `light_death`, `throw_listed`, `step_collisions`, `presentation_aim_ray`, `player_convergence_point`, `step` 15130 and 15468; client `main.rs:5155,5190,5210`; app `hud.rs`) |
| mr:3957 | `player_world_slot` | the player's world slot | per pilot; 10 call sites (`player_power_flag` 3964, `publish_ai_targets` 3977, `cycle_contacts` 4137, `player_accepts` 4288, `step_player_lance_orders` 5442, `reactive_acquire` 6255/6289, `allegiance_of` 12659, `advance` 14014, `ActorObstacles::probe`) |
| mr:10906 | `publish_player_position` | writes the player's Mech into his placement and world object | every pilot, slot order |
| mr:3977-4033 | `publish_ai_targets` | the player is the one actor no transition pass writes: `is_player = true`, his `ai_state`/`working_target` from `player_attack_target` | every pilot's world actor |
| `world.rs:496` | `World::player_slot` | the **first** actor with `is_player` | D2 |
| assets `mission_runtime.rs:1356-1382` | `assemble` | marks the player's actor `is_player` and his group's `group_leader_is_player` | every pilot (commit 6) |

### 2.3 The player's pass in `step` (each becomes "for each pilot, in slot order")

`step(&mut self, input: &MechInput)` (mr:14950) runs the player's whole
pass before `step_ai` (mr:15243). In order:

| mr: | Law | Player state it touches |
| --- | --- | --- |
| 14952-14958 | clear the step's cues | `sounds`, `player_hits`, `player_jolts`, `player_contacts`, `spoken`, `messages` |
| 14986 | `spa3_pace::apply(pace, &mut self.mech, &mut self.ai)` | the player first, then the AI |
| 14996-15002 | `spawn_clear::place`, `spawn_drop::settle(.., &mut self.mech, &mut self.ai)` | the player as `None` |
| 15009 | `previous_position` | then each AI's |
| 15019 | `step_power` (13876): `step_power_request` (9977), `step_heat_shutdown_power` (9133), the player's start-up draw, then the AI's, `advance` (13881) | `power_request`, `mech`, `startup_random` order |
| 15025 | `step_self_destruct` | |
| 15028 | `step_torso_servo` (9587) | `mech`, `cockpit_view` |
| 15032 | `cast_reticle_ray` (5064) | `reticle_contact`, `reticle_node` |
| 15039 | `step_identification` (4576) | `pending_inspect`, `inspection_readout`, `player_lock`, `acquisition_result`, `player_group` |
| 15045 | `step_missile_lock(input, 1)` (5274), `lock_sight_gate` (`lock_sight.rs:86`) | `player_missile_lock*`, `player_lock_sight` |
| 15046 | landing nodes onto the Mech | `player_landing_nodes` |
| 15050 | `step_autopilot` (4797), `write_player_throttle` (4931) | the autopilot fields, `player_navpoint`, `player_avoidance` |
| 15067 | `step_weapon_group_commands` (9415) | `request_edges`, `chain_fire` |
| 15068 | `player_convergence_point` (14645), `a_cycle_could_open` (14570) | the enumerating predicate of memory `enumerating-predicates-rot`; per pilot's input |
| 15076-15087 | the input's `missile_lock` and `aim_point` | `player_missile_lock`, `player_lock` |
| 15089-15100 | integrate unless a grounded wreck; the wreck's burn | `mech`, `is_wreck(Struck::Player)` |
| 15107 | `aim` follows the first shot | stand-in (D14) |
| 15115-15128 | `step_jettison` (4531), `step_eject` (4502), `step_computer_messages` (9864), `step_player_pass_cues` (9753), `step_player_end` (9748) | pending bytes, the cue latches, `mission_end`, `end_view_mode` |
| 15130-15229 | the player's shots: muzzles by `player_actor_index`, `listener()`, `request_jump_jets` (10714), scatter (draws `self.random` per shot), cockpit or placed sound, `player_missile_entry` | `mech.last_shots`, `cockpit_view` |
| 15234 | `publish_player_position` (10906) | `player_actor_index`, `mech` |
| 15239 | `mark_player_attack` (4034) | `player_attack_target`, `player_attack_marks` |

The random draws in this pass are the shot scatter (`Self::scatter(&mut
self.random, ..)`) and the start-up jitter; in slot order they keep a
single pilot's sequence exactly.

### 2.4 Shared laws that list "the player, then the AI"

| mr: | Law | Becomes |
| --- | --- | --- |
| 9197-9199 | `step_severe_heat`: `who.push(Struck::Player)` | every pilot, then the AI |
| 10619-10650 | `step_landing_damage`: `landed = vec![Struck::Player]`; `report.player_landing` for the player | every pilot; the report per pilot (D6) |
| 10651-10700 | `request_body_sounds`: `once(&mut self.mech).chain(ai)` (10666) | every pilot |
| 12416-12432 | `settle_launch_damage`: the player and the AI of `player_group` ("on the player's side", `0x1003855C`) | every pilot and every pilot group's AI |
| 12372-12380 | `empty_section_now`: swept at start for the player and the AI of `player_group` (A7) | the same |
| 12748-12755 | `settle_every_mech` | every pilot |
| 13088-13091 | `step_landing_scatters` | every pilot |
| 14098-14440 | `step_collisions`: the actor table in table order with the player as `None` | each pilot at its own table index (order is by actor index already) |
| 15272-15273 | `publish_ai_positions`, then `publish_player_position` again after the collisions | every pilot after the AI |
| 7866-8000 | `sweep_world_for` (`None` the player) | per pilot |
| 434 (`relief.rs`) | `ensure_relief_for_tick`: tiles near the player and each AI | near every pilot |
| 14807-14819 | `step_path_tasks`: `path_fly_on` measured from the player's position | from the nearest pilot? (D13) |
| 1936-2000 | `ActorObstacles::probe`: the player as an obstacle and the autopilot's prober | every pilot |
| 8699 | `set_weapon_pace`: the player's Mech and the AI's | every pilot |

### 2.5 Friend and foe

| Site | In | Asks | With many pilots | |
| --- | --- | --- | --- | --- |
| `ai.rs:443-449` | `classic_is_player_force_candidate` (**classic**) | candidate's group leader is the player, or (multiplayer and allegiance 0) | unchanged; its inputs come per pilot (`group_leader_is_player` on every pilot's group; allegiance per D1) | D3 |
| `acquisition.rs:245-258` | `classic_next_candidate` (**classic**) | selector `0x2200` `PlayerActor` -> `world.singleton` -> `World::player_slot` (`world.rs:821`); `0x4200` `PlayerForceActors` -> the candidate test above with `world.multiplayer()` | `PlayerActor` names one actor: which pilot? | D2 |
| mr:12657-12666 | `allegiance_of` | the struck actor's **absolute** allegiance (`PlayerAligned` = the player's side) | relative to a pilot | D1 |
| mr:12688-12697 | `announce_kill` | posts the kill line when the victim is `Opposing` | to every pilot the victim was hostile to | D1, D6 |
| mr:4063 | `mark_player_attack` | the collision partner is marked unless `PlayerAligned` | hostile to this pilot | D1 |
| mr:5000, 5013 | `player_aimed_at` | under the reticle and not `PlayerAligned`, not in `player_group` | hostile to this pilot | D1 |
| `sensors.rs:214-222` | `ContactOptions::required_allegiance`: an option word's `REQUIRE_PLAYER_ALIGNED` or `REQUIRE_OPPOSING` | absolute allegiance | relative to the observer | D1 |
| `difficulty.rs:82` | `Standing::of` | `PlayerAligned` is friendly | at spawn; per pilot's side | D1 |
| app `hud.rs:373-378` | `relation_of` | the radar/HUD icon by absolute allegiance | per viewing pilot | D1 |
| mr:5419-5492 | `step_group_orders` (5421), `step_player_lance_orders` (5441), `install_lance_profile` (5492) | the player's group's lance follows his objective changes; its coordinator | per pilot group | D7 |
| mr:6247-6297 | `reactive_acquire` | an attacker that is the player; the victim in the player's lance | "a pilot", "a pilot's lance" (instruments `entry_flag_marks`, `player_attack_marks.reacted_actor`) | |
| `entry_flags.rs:296` | `enter` | `lance = group == runtime.player_group` (R19s, both writes of the order flags) | any pilot's group | |
| mr:10114-10194 | `change_formation`, `current_formation`, `lancemate_at`, `issue_order` | the player's group's formation and lancemates | the commanding pilot's group (D7); command methods take a pilot | |
| mr:10452 | `report_lancemate` | only the player's group reports | per pilot group (D7) | |
| `command_computer.rs:369` | `refusal` | `candidate.is_local_player` refused as an addressee | per pilot (each pilot refused by his own menu) | |
| `formation.rs:255-259` | `classic_slot_for_spawn` (**classic**) | the player's group seats a leader | caller passes per pilot group | |
| assets `mission_runtime.rs:1251` | `assemble` | `engage_at_will = spawned.group != player.group` | any pilot's group | |
| mr:15679-15727 | `step` | announce only `mission.player_group`'s records | per announcing group (D12) | |

### 2.6 Sensors and the lock: one observer

The sensor laws already take the observer as a value
(`ContactObserver { actor_index, group_index, is_local_player,
restriction_bypass_mode }`, `sensors.rs:309`), so they serve any pilot; the
runtime builds it for the player only.

| Site | In | With many pilots |
| --- | --- | --- |
| mr:4137-4170 | `cycle_contacts`: observer = the player (`is_local_player: true`, `player_group`), writes `restriction_bypass`, `player_lock`, `player_navpoint`, `autopilot_request` | per pilot |
| mr:4288-4300 | `player_accepts` | per pilot |
| mr:4321-4460 | `step_target`, `reset_target`, `target_friendly`, `target_nearest_enemy` (4371), `target_at_reticle` (4437), `clear_target` (4459) | per pilot (they are called by the client, not from the input: 2.9) |
| mr:4576-4730 | `step_identification`: `published_acquisition_result` (`sensors.rs:874`) for the local player | per pilot |
| mr:4936-4941 | `mark_identified(handle, player_group)`: sets the world flag `IDENTIFIED` and `discovered_by` for the group | D8 |
| mr:5064-5080 | `cast_reticle_ray` | per pilot |
| mr:5148-5157 | `cast_ai_aim_ray`: an AI miss clears the player's latch | D4 |
| mr:5274-5360 | `step_missile_lock` | per pilot |
| mr:9044-9053 | `roll_ai_missile_lock`: the warning sound when the AI's target is the player | the targeted pilot (to his `sounds`) |
| mr:9059-9071 | `ai_locked_on_player` (read by app `hud.rs:1011`, client `main.rs:19822`) | `ai_locked_on(p)` |
| `sensors.rs:513-534, 602, 683, 727` | `player_visibility_gate`, `classic_range_clamp_accepts` (**classic**), `actor_state_gate`, validators: `observer.is_local_player` | already per observer |
| `sensors.rs:557` | `marker_ownership_gate`: `NETWORK_UPDATED` markers compared with the observer's handle | already per observer |
| `world.rs:728` | `resolve_handle`: `is_local_player: caller.is_player` | already per caller |
| `steering.rs:249-252, 506, 531`; `steer_round.rs:584` | `is_player_object`: the autopilot's probe cadence and pass (mr:4886 true, 8629 false) | per pilot (autopilot) |

### 2.7 Damage, death and kill accounting

| Site | In | Asks | With many pilots | |
| --- | --- | --- | --- | --- |
| mr:11557-11580 | `deliver` | a blow on the player fills `player_hits`; a breach calls `player_breach` (11592) | per struck pilot | |
| mr:11676-11683 | `damage_hud_elements` | only the player's cockpit | per struck pilot | |
| mr:11736 | `critical_hit` | announces only the player's | per struck pilot | |
| mr:11859 | `equipment_critical` | the player's | per struck pilot | |
| mr:11985-12075 | `ammunition_explosion` | the player's palette dip and `AUTO_EJECT` (mr:1709) | per struck pilot | |
| mr:12461-12600 | `light_death` | the player's fate (12465); his attack marks reset (12529); his lock and the reticle latch let go of the victim (12536, 12539); the ejected player's line (12549); **`confirmed_kills` when `by == player_shot_source()` and the victim is `Opposing`** (12579-12583); `handoff_kills` by anyone (12594-12598) | the fate per victim pilot; every pilot's lock and latch let go; the kill to the pilot whose source is `by`, if hostile to *him* | D1, D9 |
| mr:9640-9650 | `strike_player` (a probe's tool) | | pilot 0 | |
| mr:10619-10650 | `step_landing_damage` | `LandingCredit::Player` credits "the local player" (`kill_credit.rs:100-115`) whoever landed | under that lever: the landing pilot himself? (default `LastDamager` is unaffected) | D9 |
| mr:13075-13082 | `is_wreck` | an ejected player's Mech is not a grounded wreck | per pilot | |
| mr:15551-15572 | `step` | `flamer_heat.admit(struck == Struck::Player, ..)`; a projectile jolts the player | per pilot | |
| mr:15468-15469, 4078 | `mark_player_hit` | the player's own shot marks his attack target | the shooting pilot | |
| `mission_end.rs:157` via mr:9748 | `step_player_end` | the player's death or ejection ends the mission | D5 | |
| mr:9556 | `player_lifecycle` | | per pilot | |
| mr:9693 | `record_pilot_fate` | | per pilot | |

### 2.8 Feedback the simulation fills for the player

`player_hits`, `player_jolts` (`jolt`, mr:10535), `player_contacts`
(`player_struck_solid`, mr:10551), `palette_dips`/`palette_dip_ticks`,
`hud_element_states`, `acquisition_result`, `inspection_readout`
(`announce_inspection`, mr:4732), `player_missile_lock` and its two
instruments, `player_missile_entry` (`acquire_ordnance`, mr:9711, the
ordnance camera), `pilot_fate`, `player_ejected_by_key`, `confirmed_kills`,
`end_view_mode`, the cue latches of 1.2, and `sounds`, `spoken`,
`messages`, `message_bar` (D6). With the `StepReport` fields of 1.5, they
are what a client of pilot *p* reads; a server needs none of them.

### 2.9 The client and the app (counted by file, not read deeper)

Another lane is moving `build_mission` and the simulation half of
`Client::step` out of `mercs-client/src/main.rs`, so the client is counted
here and not read. Its "is this the player?" sites:

- `player_actor_index`, 32 code sites: `main.rs` 27 (`break_props` 2687,
  `push_hit_volumes` 3360, `player_extent` 3599, `is_company_actor` 4020,
  `walker_of` 4487, `step_mech_gaits` 4564, `player_channels` 4645,
  `live_placement_with_pitch` 4693, `damage_of_actor` 4787,
  `mech_of_actor` 4827, `hidden_parts_on` 4900, `is_wreck` 4933,
  `remade_dress` 4952, `debris_surface` 5043, `actor_of_handle` 5155,
  `team_of_actor` 5167, `team_of_handle` 5190, `chassis_of_handle` 5210,
  `remade_actor_draw` 5674, `world_seen` 6731/6754/7083, `tracked_actor`
  8624, `tracked_other` 8653, `compose_world_views` 10727, `build_mission`
  16134, `main` 19478); `campaign.rs:5032`, `debris.rs:2218`,
  `missile_clip.rs:198`, `modern_shadows.rs:307`,
  `remake_mission_review.rs:302`.
- `player_group`, 27 uses of `.player_group` (33 lines with locals): `main.rs` (`seat_lance_with` 616-704,
  `is_company_actor` 4025, `team_of_actor` 5168, `player_team` 5182,
  `note_combat` 5938, `mech_cards` 12463, `build_mission` 15376/16961,
  `main` 19186), `campaign.rs` (5187-5309 `spawn_lance`,
  `mission_recovery` 5473, `pilot_reports` 5553, `mission_return` 5633),
  `compare.rs:1183`, `remake_mission_review.rs` 4, `runlog.rs:1456`,
  `standard_run.rs:479`, 6 probes. App: `held_watch.rs:63,112`,
  `hud.rs:836,879,1031`, `objective_census.rs:326`.
- The commands the client calls on the runtime between steps, outside
  `MechInput` (they are `SimInput` events in the flight record,
  `flight_record.rs:46`): `request_inspect`, `request_jettison`,
  `request_eject`, `request_autopilot_toggle`, `request_power_toggle`,
  `request_shutdown_override`, `step_navpoint`, `step_target`,
  `target_nearest_enemy`, `target_at_reticle`, `target_friendly`,
  `clear_target`, `address_point`, `issue_order`, `change_formation`,
  `acquire_ordnance` (all `main.rs`, through `Client::apply_input` at
  5507), `strike_player` (`probe.rs`). Each needs a pilot index, and
  `SimInput` a pilot (and `SimInput::Viewer`, the effects' viewer, is the
  camera feeding the simulation: D15).

## 3. `World::multiplayer` and the original's network branches

### 3.1 Every reader of `multiplayer` today

| Site | What |
| --- | --- |
| `world.rs:171` | `pub multiplayer: bool` on `World` |
| `world.rs:195` | `World::new` sets it `false` |
| `world.rs:813-815` | `AcquisitionWorld::multiplayer` for the runtime's view returns it |
| `acquisition.rs:164` | the trait method |
| `acquisition.rs:252` | `classic_next_candidate` hands it to the player-force test (selector `0x4200`) |
| `ai.rs:443-448` | `classic_is_player_force_candidate`: `multiplayer && candidate == PlayerAligned` widens the force |
| tests | `acquisition.rs:667` and `703-704` (a fixture's field and impl), `acquisition.rs:808-821` (`the_player_force_walk_widens_in_multiplayer`, the only writer of `true`) |

**No code writes it true.** Three code comments name the network flag
`[0x100A6C3C]` as a condition this project takes as zero:
`player_struck_solid` (mr:10549, an arm for an actor met from above),
`destroy_section`'s full-unit destruction "for the local player or with
`[0x100A6C3C]` zero" (mr:12963, 13010), and `reach_sequencing_blocks`
(`mission.rs:658`, the networked proximity predicate "not traced").

In the original the flag is a **player count**, not a boolean
(netmech.md, *The network flag*). A `bool` serves every reader found; the
score and start-up readers want the count, which the session has.

### 3.2 The branches of netmech.md

| Branch (netmech.md) | Original | Here today | Where it would go |
| --- | --- | --- | --- |
| Allegiance rewrite | `0x100739F9` at mission start (`0x10046CB7`): the local player's group friendly (0), every other group hostile (1); a start-of-mission census before it | **Not implemented**; no code cites the address. Allegiance is authored per `STAR` (assets `mission_runtime.rs:826`) | At assembly, after the world is built (`mercs-assets/src/mission_runtime.rs` near 1356-1382), or a `World` method the session calls. On one server it cannot be "the local player's group": it becomes a relation between groups (D1) |
| Remote player silent | `0x10020D25` sets `0x800 | 0x4000` on `+0x14` after 910 clock units without a packet; `0x100209D6` clears | The bit is named `ACTOR_MULTIPLAYER_SLOT` (`sensors.rs:101`), cleared by the actor reset (`ACTOR_RESET_PRESERVE`, `sensors.rs:111`), read by app `hud.rs:362` (`next_viewpoint`), the radar filter's `0x4816` (app `hud.rs:685`), and documented as a collision skip (`collision.rs:90`, `collidable`; mr:13600 "nothing here sets any of the three"). **No writer** | The server sets it on a pilot's actor when his connection goes silent and clears it on resume (phases 3-4); the readers stay. The collision skip is a `collidable` caller to wire then |
| Difficulty record from `MW2NET.CFG` | `0x10024CF0`; network game forces `+1 = 0`, `+5 = 2` | The record exists only as single-player constants: splash `+2` "every damaging record splashes" (`effects.rs:30-50`, `SPLASH_INDICES` kept for `+2 = 0`), collision `+3` (mr:7970), `+1` invulnerability (mr:9160-9175), difficulty `+5` (`difficulty.rs`) | A match-options record in `mercs-sim` (no networking), set by the session from the server's match settings, read where each byte's law is: |
| - regeneration `+8` | Spacebar respawns; objectives reset (`0x1005200A`); weapon record `+0xC` kept | not implemented | a respawn law per pilot (new) |
| - unlimited ammo `+0` | round-taking skips the local Mech | not implemented | `weapons.rs` round-taking, per pilot |
| - heat tracking `+4` | `0x10035A9B` holds the local Mech's heat at 0 | not implemented | `heat.rs`, per pilot |
| - splash `+2` | `0x10012953` | hard-wired on | `effects.rs` splash test |
| - collision `+3` | collision and landing gate | hard-wired on | mr:7970, `step_landing_damage` |
| - radar `+9` | gates the whole radar in a net game | not implemented | the HUD (mercs-app/render) |
| - team game `+0xA` | message box lines, "Target:" label, the leader by score | not implemented | HUD and the score |
| - time of day `+0xB`, gravity `+0xF`, temperature `+0x13` | replace the planet's | not implemented; gravity from `PLNT` (assets `planet_environment`) | assembly |
| Team radar | `0x1004FF5A`: every actor but the local one with `0x1400` and none of `0x800`, `0x4000`, `0x16`, in the circle; icon by group hostility (`0x1002A7C1`); nav points of the player's group | The flag rule is in app `hud.rs:634-700` (`contacts`), **over `runtime.ai` only**, so another pilot would not show; icon by absolute allegiance (`relation_of`, `hud.rs:373`); nav points by `player_group` (`hud.rs:836`) | `contacts` over every pilot but the viewer, relation per viewer (D1), the `+9` gate |
| The score | Kill matrix 8x8 at `0x101FD732`, added by the victim's machine (`0x10035FAB`); score = kills of other groups less kills in one's own; HUD kills line (`0x10069557`); the leader (`0x100410DC`); `SU` on success | **Not implemented.** `killed_by` (mr:3200, written by `light_death` 12492) holds the killer per victim; `confirmed_kills` is single-player's narrowed tally | A per-match score in `mercs-sim` fed from `light_death` (killer, victim, groups), or computed by the session from `killed_by`; the HUD line per pilot |
| Each machine the authority for its own Mech | about twenty readers: damage, heat, section loss, ammunition, controls, jump jets only for the local Mech | n/a | **Not reproduced**: the server runs every pilot's Mech, so every pilot is "local" to these laws (each pilot's `MechState::is_local_player` stays true) |
| Input and chat | keys dropped before the start bit; STARMATE lance orders and AEROTECHSTRIKE do nothing; STARMATE menus address players; no cheats | not implemented | the session's input path (orders: refuse in a net game) |
| Start-up and session | no pause (the simulation steps with the menu open); waiting for remote players; `netmech` launch animation; no x8 clock | not implemented | session and client |
| Objectives | a network twin of the proximity predicate with no group leader (`0x10040CA3`); a dead leader does not fail the group (`0x100420CA`); a respawn resets the group's objectives; `SU` | not implemented; `mission.rs:658` names the flag | `mission.rs`/`objectives.rs`, behind `multiplayer` |
| AI and messages | no leader re-election (`0x100363EB`), no "lancemate lost" (`0x100364BD`) | not implemented; no code cites either | behind `multiplayer` in the death path (mr:12461 on) |
| `NETWORK_UPDATED` (`0x0001`) | marker ownership | `marker_ownership_gate` (`sensors.rs:557`), planted markers carry it (`world.rs:56,293`) | already per observer |

## 4. The size of the mechanical first commit

`self.mech` becomes the pilot's Mech. Counts of uses (reads and writes),
*code/tests*, by the receiver rules of *How this was counted*.

### 4.1 Per crate

| Crate | `mech` | the other 56 per-pilot fields of 1.2 | all `player_*` identifiers |
| --- | --- | --- | --- |
| mercs-sim | 170 / 418 | 240 / 260 (3 code are `MissionState::player_group`) | 386 / 236 (66 code are `player_selectable` in `weapon_catalog.rs`) |
| mercs-client | 361 / 173 | 171 / 62 | 326 / 97 |
| mercs-app | 25 / 401 | 13 / 105 | 23 / 344 |
| mercs-assets | 7 / 0 | 4 / 5 (2/5 are `GroupAssembly::player_group`) | 19 / 10 |
| mercs-tool | 0 / 0 | 2 / 0 (1 is `GroupAssembly`) | 6 / 0 |
| mercs-campaign, mercs-shell | 0 | 3/1 and 1/1, all false positives | their own `player_*` fields |
| **Total** | **563 / 992** | **about 425 / 430** | |

The plan's estimate (about 150 `self.mech` in the simulation, 430
`runtime.mech` in the client) holds: 157 in `mission_runtime.rs` code
(145 lines, all in `impl MissionRuntime`), 361 client code plus 173 test.

### 4.2 The simulation, by file (code / tests)

| File | `mech` | other fields |
| --- | --- | --- |
| `mission_runtime.rs` | 157 / 412 | 231 / 238 |
| `mission_runtime/lock_sight.rs` | 0 | 4 / 0 |
| `mission_runtime/steer_round.rs` | 3 / 0 | 0 |
| `mission_runtime/lock_sight_tests.rs` | 0 / 6 | 0 / 21 |
| `result.rs` (tests) | 0 | 0 / 1 |
| `spawn_beside.rs` | 4 / 0 | 0 |
| `spawn_clear.rs` | 3 / 0 | 0 |
| `relief.rs` | 2 / 0 | 0 |
| `player_attack.rs` | 1 / 0 | 1 / 0 |
| `entry_flags.rs` | 0 | 1 / 0 |
| `mission.rs` | 0 | 3 / 0 (`MissionState`'s own; not moved) |

### 4.3 The client, by file (code / tests)

| File | `mech` | other fields |
| --- | --- | --- |
| `main.rs` | 104 / 0 | 91 / 0 |
| `probe.rs` | 48 / 0 | 5 / 0 |
| `campaign.rs` | 15 / 0 | 9 / 0 |
| `probe/turret_review.rs` | 14 / 0 | 9 / 0 |
| `remake_mission_review.rs` | 13 / 0 | 5 / 0 |
| `probe/helicopter_review.rs` | 12 / 0 | 3 / 0 |
| `probe/hull_shot.rs` | 11 / 0 | 3 / 0 |
| `probe/gait_review.rs` | 11 / 0 | 1 / 0 |
| `missile_clip.rs` | 11 / 0 | 3 / 0 |
| `probe/rotor_review.rs` | 10 / 0 | 2 / 0 |
| `probe/vr_box_review.rs`, `probe/actor_box_review.rs`, `probe/debris_review.rs` | 9 / 0 each | 3, 3, 0 |
| `probe/vr_classic_review.rs`, `probe/target_review.rs` | 8 / 0 each | 3, 5 |
| `probe/static_box_review.rs`, `probe/river_cooling.rs`, `lock_sight_probe.rs` | 7 / 0 each | 3, 0, 3 |
| `runlog.rs`, `probe/lrm_review.rs` | 5 / 0 each | 8, 0 |
| `compare.rs` | 4 / 0 | 5 / 0 |
| `contact_trace.rs`, `standard_run.rs`, `probe/ground_review.rs`, `probe/river_review.rs`, `world_assets/sheet_lod_review.rs` | 3 each | 1, 2, 0, 0, 0 |
| `bolts.rs`, `wading.rs`, `relief_log.rs`, `interpolation.rs`, `dressing/review.rs`, `probe/shading_review.rs` | 2 each | 0 |
| `flight_record.rs`, `debris.rs`, `world_assets_review.rs`, `probe/{class2,flyer_fall,tree_break,wreck_fire}_review.rs` | 1 each | 2, 1, 0, 0 |
| `modern_shadows.rs` | 0 / 4 | 1 / 0 |
| `combat_tests.rs` | 0 / 45 | 0 / 19 |
| `sheet_collision/*_tests.rs` (9 files) and `sheet_collision.rs`'s tests | 0 / 101 | 0 / 24 |
| `mission_verdict.rs`, `opening_fade_tests.rs`, `inspection_tests.rs`, `standard_run.rs`, `vr_*` tests, 4 more | 0 / 23 | 0 / 19 |

mercs-app: `held_watch.rs` 11/0 and 2/0, `hud.rs` 10/0 and 7/0,
`geometry.rs` 1/0 and 3/0, `objective_census.rs` 2/0 and 1/0,
`buz1_mesa.rs` 1/0; its `tests/integration/` 51 files hold 401 and 105.
mercs-assets: `mission_runtime.rs` 7/0 and 2/0. mercs-tool:
`relief_reach.rs` 0 and 1/0.

### 4.4 How to make it mechanical

- **Use the field, not a method, inside the simulation.**
  `self.pilots[0].mech` borrows only `self.pilots`, so sites like
  `Self::integrate(&mut self.mech, input, &self.support, self.walk_off)`
  (mr:15091), `crate::spa3_pace::apply(.., &mut self.mech, &mut self.ai)`
  (14986) and `std::iter::once(&mut self.mech).chain(self.ai.iter_mut()..)`
  (10666) still compile; a `self.pilot_mut(0)` would borrow all of `self`
  and break each of them. Two `pilots[0]` places in one call (one `&mut`)
  will not compile either; the compiler is the enumerator, and a
  `let pilot = &mut self.pilots[0];` at the head of such a site is the fix.
- `MissionRuntime::new(mech, ...)` keeps its signature (pilot 0 from the
  `mech`), so the 421 callers of `runtime.step(` and every constructor in
  the tests stay. A `pilot(0)`/`pilot_mut(0)` accessor is for the client
  and the tests, where a whole-`self` borrow costs nothing.
- `impl AiActor` (mr:2274-2341) has no `self.mech` use, so a replace of
  `self.mech` within `impl MissionRuntime` touches the player's alone; the
  other `impl MissionRuntime` files hold 1 (`relief.rs`). In other files
  the receivers are `runtime.mech`/`rt.mech` (and `self.runtime.mech` in
  `ActorObstacles`, mr:1939, and `world.runtime.mech` in `steer_round.rs`).
- The fingerprints cannot move: no order, draw or value changes. Check
  with `tools/lane-sp-check.sh` (11 of 11, soak `0x59a0704d2ca632d2`) and
  the archive suites (memory `a-default-change-needs-the-archive-suites`).

## 5. A proposed order of commits

Each commit below must leave every single-player fingerprint unchanged
until commit 10, whose new behaviour is gated by `World::multiplayer`.

1. **`Pilot { mech }` and `pilots: Vec<Pilot>`** (one pilot from `new`).
   `self.mech` -> `self.pilots[0].mech` in mercs-sim (170 code, 418 test
   uses), `runtime.mech` -> `runtime.pilots[0].mech` elsewhere (client 361
   and 173, app 25 and 401, assets 7). Purely mechanical.
2. **The rest of 1.2 into `Pilot`**, renamed (about 425 code and 430 test
   uses). Mechanical; may be split by 1.2's groups (body, controls,
   targeting, fate, cues) to keep each diff reviewable. 1.3 and 1.4 stay.
3. **`Struck::Pilot(usize)`** for `Struck::Player` (58 sites) and a `Who`
   for the 18 `None`-is-the-player sites (2.1); the accessors of 2.1 take
   it. Still pilot 0 everywhere. Mechanical.
4. **Identities per pilot** (2.2): `shot_source(p)`, `world_slot(p)`,
   `publish_position(p)`, the actor-index lookups of 2.1 over every pilot,
   `ai_locked_on(p)`. The client's 32 `player_actor_index` sites (27 in `main.rs`) move to a
   `pilot_of_actor(index)` lookup (with the session lane's code, wherever
   it then lives).
5. **The pass over every pilot, in slot order** (2.3): `step_pilots(&mut
   self, inputs: &[MechInput])`, with `step(&input)` =
   `step_pilots(std::slice::from_ref(input))`. The pass of 2.3 runs for
   each pilot in turn, then `step_ai`; the shared lists of 2.4 become
   "every pilot in slot order, then the AI". The command methods of 2.9
   take a pilot index, and `SimInput` gains a pilot (in whichever crate
   holds it after the move). With one pilot the order of draws is
   unchanged, so the fingerprints are.
6. **Assembly of N pilots**: pilot slots to spawns in
   `mercs-assets/src/mission_runtime.rs` `assemble` (today "the first spawn
   that is a Mech", 1184): `is_player` on each pilot's actor,
   `group_leader_is_player` on each pilot's group, `Standing::Player` on
   each, `engage_at_will` against any pilot's group. The MercNet maps'
   starts (eight start files on free-for-all maps, two on team maps;
   netmech.md *Maps*) are where they stand. Single-player assembles one.
7. **The per-pilot laws answered**, one commit each, in this order, each
   after its decision: D1 relations (`allegiance_of` and its readers in
   2.5, the HUD's `relation_of`); D2/D3 the AI's `PlayerActor` and
   player-force selectors; D4 the reticle latch; D9 kill credit
   (`confirmed_kills` per pilot); D5 a pilot's death and the mission's
   end; D6 the presentation cues per pilot; D7/D12 the lance and the
   announcing group; D8 identification; D13 `path_fly_on`; D15 the
   effects' viewer. Each records which predicate it answered, with a test
   that walks every pilot (memory `enumerating-predicates-rot`).
8. **The AI pilot** (D11): a pilot slot driven by the AI.
9. **Two and eight pilots from recorded inputs** (the plan's first test):
   headless, in mercs-sim's tests (two `MechState`s on the test harness's
   flat runtime, `stand_ins()` at mr:15919) and as an archive test on a
   MercNet map (`FRE2` Sandbox, eight starts; `#[ignore]`d, `MERCS_PRJ`'s
   `Missions\`). Each pilot replays its own recorded `Actions` and
   `SimInput` stream; the run is stepped twice and must hash the same, and
   pilot 0 alone must reproduce the single-player fingerprint.
10. **`World::multiplayer` set for a net game** and the branches of 3.2 in
    this order: the relation rewrite (with D1), the match-options record
    (splash, collision, heat, ammunition, radar, gravity, temperature, time
    of day), the silent-player bit's writer, the objectives' network
    twins, no leader re-election and no "lancemate lost", the score (kill
    matrix, scores, the HUD kills line, the leader), regeneration.
11. **The split-input test** (the plan's last): two keyboards' worth of
    recorded input on one machine, two pilots in different groups facing
    each other on one map; it passes when both take damage from the
    other's fire and a kill is credited to the survivor's pilot (and, after
    commit 10, his score).

## Decisions

- **D1 Relations.** Allegiance is absolute today (`ActorAllegiance`,
  0 = the player's side), and the original rewrote it **per machine**
  around the local player (`0x100739F9`). One server cannot: friend and
  foe become a relation between the observer's group and the candidate's.
  Recommendation: keep `ActorAllegiance` for single player and add a
  group-pair hostility the assembly fills for a net game (a pilot's own
  group friendly, every other hostile, as `0x100739F9` leaves it for each
  machine); `allegiance_of` callers ask "hostile to pilot *p*".
- **D2 The AI's `PlayerActor` selector** (`0x2200`, `World::player_slot`,
  the first `is_player` actor). Recommendation: the nearest live pilot to
  the asking actor; in the original each machine's AI would name its own
  local player, so no single answer is faithful.
- **D3 The player force** (`0x4200`): `group_leader_is_player` on every
  pilot's group, and the multiplayer widening to allegiance 0 read through
  D1. No `classic_*` edit.
- **D4 The reticle latch** (`reticle_node`). The original clears it on any
  non-local caster's miss (`0x1006DD2A`); on a machine every remote
  player's shot was such a caster. Recommendation: each pilot's latch is
  cleared by every other shooter's miss, AI or pilot.
- **D5 A pilot's death.** Single player ends the mission on it
  (`MissionEnd::step_player`). A net game respawns with regeneration
  (`+8`) or spectates, and ends by objectives (`SU`) or the host.
  Recommendation: `MissionEnd`'s player half and `end_view_mode` per
  pilot; the mission's end per match.
- **D6 Presentation per pilot**: `sounds` (one listener today),
  `spoken`, `messages`, `message_bar`, `speech`, `cockpit_view`, the
  `StepReport` player fields. None draws randomness. Recommendation: per
  pilot, each pilot's client draining its own; a server may skip them.
- **D7 The lance.** `lance_voices`, `lance_commands`, the formation and
  the lance orders are the player's group's. Net games drop lance orders;
  the co-operative career needs them per commanding pilot.
  Recommendation: keyed by group, commanded by the group's first pilot.
- **D8 Identification.** `IDENTIFIED` is one world flag and
  `discovered_by` a group mask; one pilot's inspection identifies for all.
  Recommendation: keep it by group (squadmates share), and decide whether
  enemies should share it.
- **D9 Kill credit.** `confirmed_kills` per pilot (`by` is his source,
  the victim hostile to him); `handoff_kills` stays the career's; the net
  score is new (3.2). `LandingCredit::Player` (a lever off by default)
  credits "the local player": the landing pilot himself is the faithful
  reading.
- **D10 The unplaced fallback** `stand_ins.player_actor` is one id (memory
  `a-constant-can-be-a-routing-key`). Recommendation: a net game places
  every pilot or refuses; the fallback stays pilot 0's.
- **D11 The AI pilot.** Either a bot is an `AiActor` standing in a pilot's
  slot (every AI law already runs on it; it scores as a pilot), or a
  `Pilot` whose input comes from an AI brain (`AiActor::input` is already
  a `MechInput`, but the AI laws write `ai[i]` directly).
  Recommendation: the first.
- **D12 The mission's group.** `MissionState::player_group` decides which
  star ends the mission and is announced. Team maps carry two mission
  tables. Recommendation: one per team, the match ending as netmech.md
  describes.
- **D13 `path_fly_on`** measures from the player's position (mr:14819).
  Recommendation: the nearest pilot.
- **D14 The stand-in target** (`aim`, `stand_in_actor`): pilot 0 only.
- **D15 The effects' viewer** (`SimInput::Viewer`, the plan's *The camera
  feeds the simulation*): one viewer drawing from the simulation's random
  streams. Not phase 2's to solve, but a two-pilot replay must carry one
  viewer (pilot 0's) to stay deterministic.
