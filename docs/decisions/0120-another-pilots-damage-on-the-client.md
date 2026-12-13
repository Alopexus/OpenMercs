# ADR 0120: Another pilot's damage on the client: its throw lists, its doll and its pane

- Status: **Accepted**, 2026-11-02, by the orchestrator of the fleet's
  round two on the `net-fix` lane's findings. Built by the `net-fix` lane.
  No `RULE` version, no lever and no wire change (protocol 14 still): every
  fix is in what the client's copy does with what the wire already carried.
  **Decision 1 is replaced by [ADR 0129](0129-every-pilots-mech-has-its-part-boxes.md)**
  (2026-11-03): the assembly's `configure` gives every pilot his own
  chassis's throw lists, part boxes, pivot and landing nodes, the server's
  as the copy's, and `net_play::take_throw_lists` is gone.
  **Amended 2026-11-05** (the fleet's `net-death` lane, round six, on round
  five's open item *On the client, the player's own death throws no
  parts*): his own section losses and his death throw their parts on his
  own client, as another pilot's do, under both presets (the owner:
  "Classic too"). Drawn only: no `RULE`, no lever, no wire change
  (protocol 22 still). See *Round six* at the end.
- Related: [ADR 0114](0114-the-windowed-client-joins-a-match.md) (the
  windowed client's copy, its puppets, *A helicopter he killed simply
  disappeared*), [ADR 0113](0113-many-pilots.md) (the AI's view of a net
  game's pilots, section 5's bots), [ADR 0117](0117-what-the-server-knows-of-him.md)
  (the server's census lines this one sits beside).

## Context

The owner's flight of `fleet/main` (`be3bdda7`, 2026-11-02; his
`FLIGHT_CHECKLIST.md`), a net game on FRE2 against three bots:

1. "The damage condition of enemy mechs is not being provided to the
   client": the TARGET page's 3D doll shows nothing under Enhanced; under
   Classic the target pane shows the textured Mech, not its damage.
2. "Destroying another mech's arm or leg is not visually replicated."
3. "The destruction of another mech also results in the explosion playing
   out, but the mech simply disappearing."
4. On bet1scn1 in a net game, "AI players are not aiming at me".

ADR 0114 had built every one of these for a puppet that is an AI actor of
the copy (bet1scn1's AI, or a bot on a scene, which the copy seats in an
AI's place). **On a MercNet map every other Mech is a pilot of the copy**
(`MissionRuntime::pilots[1..]`), and that is where each one broke.

### What was measured (before)

A client instrument (a `net: <id> told:` line each time an actor's visible
damage or drawn states change: the sections the wire calls lost and
damaged, its flags, and the copy's marks, death, fall and throw lists) and
the self-test on FRE2 (`tools/perf/net-client-selftest.sh`; the client
walking to 60 m of Bot2, `--net-face 514 --net-stand-off 60`, locking it
every 2 s; the server striking off 514's left arm at 85 s, its left leg at
92 s, and killing it at 100 s):

- **The wire carried every loss**: `lost [4]` at the arm's strike,
  `lost [0, 1, 2, 3, 4, 5]` and the destroyed flag at the death, `lost [..6]`
  and the fallen flag when the wreck's leg went, all on the tick the server
  printed them; the copy marked each section (`marked [4]`, ...) and its
  death. **So the wire was right; the copy could not show it.**
- **Every throw list of every pilot of the copy was empty**:
  `throw lists [0, 0, 0, 0, 0, 0, 0, 0] nodes, scatter 0`, pilot 0's own
  too, though the console said "3 of 3 other pilots' Mechs take their
  placements' throw lists". `net_play::start`, the build's start hook,
  copied the placements' lists into the other pilots **before the build
  filled them** (the build fills them in `configure`, after the hook
  returns). The copy's death threw `0 parts`, its arm `0 parts`.
  - So **an arm shot off vanished** (the renderer hides a section whose
    structure is gone, frame `s-arm-e3.png`: both LRM pods at tick 15,467,
    one at 15,502) **and nothing flew**; and **a dead Mech's centre torso
    and arms were hidden at the blast, with nothing thrown**: the Mech
    "simply disappears". In single player, and for an AI puppet, those
    nodes are thrown and fly, tumble and burn as parts.
- **The target's doll, card and pane looked the target up among the AI
  only**: `mercs_app::hud`'s target `sections` (`runtime.ai`), the client's
  `mech_cards` target (`runtime.ai`), and the Classic pane's damage shade
  (`MissionRuntime::target_mech`, the AI's). A pilot target found none, so
  the TARGET page drew no doll and "NOT SCANNED" (Enhanced), and the pane
  drew the target textured (Classic's display mode 1 shades it by damage).
- **The wreck goes at regeneration, as the original's does**: the bot asks
  to be seated again at the first offer, 6 s after its death (the network
  ending's `0x43E` ticks, `mission_end::NETWORK_ENDING_TICKS`), and a
  regenerated pilot is the same actor reseated whole at its start
  (`MissionRuntime::regenerate`, `0x1005200A`), its burn left where it
  fell. So the wreck stands 6 s and is then gone; his own logs show it
  (Bot2 dead at tick 11,889, seated again at 12,981).

## Decision

1. **The other pilots take their placements' throw lists after the
   build** (`net_play::take_throw_lists`): `start` notes which placements'
   pilots fly the placed chassis, as it did; the lists are copied once
   `build_mission` has returned, with how many and how many nodes on the
   console.
2. **The displays that read another's Mech read another pilot's too**:
   `MissionRuntime::others_mech(index)` (an AI actor's, else another
   pilot's than pilot 0's) and `others_target_mech(handle)` (the AI's
   `target_mech`, else another pilot's), for the target's pane sections
   (`mercs_app::hud`), its card and doll (`mech_cards`) and the Classic
   pane's damage shade (`render_target_actor`). **Never pilot 0's own**,
   and the AI's first: in single player, one pilot, they answer what the
   AI's lookups answered.
3. **Nothing on the wire changes**: protocol 14 carried every section and
   flag the copy needed.

## The AI's targets (item 4)

**The owner never flew bet1scn1 in a net game**: his one run there
(`fleet-net-e-bet1scn1-20261102-143454`) stopped at `Fly-Fleet.ps1`'s
`$bots` error before any client joined (its server log: `pilots 0`), and
every later run was FRE2. **FRE2 has no AI of its own**: the other "AI
players" there are `mercs-bot`s, which replay single player's recorded
bet1scn1 flights (`--flight`), firing where those flights fired and at
nobody in this match. Measured in his own logs: their 214, 81 and 106 shots
(runs `144308`, `145904`, `144618`) did 0.1, 0.8 and 0 damage to him over
161, 114 and 74 s.

**The scene's AI does take a net game's pilot as its target, as single
player's takes the player** (the original's AI, ADR 0113 section 5: each
AI observer sees each candidate by its own group's relation; a pilot is a
world actor like any other, and the hostile walk `0x4201` finds him). Two
measurements:

- `mercs-server`'s archive test
  `ai_targets::the_scenes_ai_engages_a_net_pilot_as_it_engages_the_one_pilot`:
  bet1scn1, pilot 0 put 150 m from the nearest AI actor that sees him
  hostile, standing 60 s. In a four-pilot match that actor names him as its
  target on 10,859 of 10,860 ticks, from the first: exactly as in the
  one-pilot control. (In both it fires nothing at a pilot standing there:
  the scene's own behaviour, not the network's.)
- The server's new `AI targets:` census line, every fifth second, on the
  self-test's bet1scn1 match (three bots, the client walking toward the
  nearest other Mech, which is a bot): the 3 live AI actors that are not
  bots held no pilot in 90 s, and every pilot stood 849 to 1,059 m from the
  nearest of them. He was simply out of their way.

On bet1scn1 the other three seats are groups 4, 5 and 5, the scene's
opposing side (ADR 0113 section 6), so the scene's enemies see those
pilots as friends; pilot 0 (the first to join) is the player's seat.

## Seen (after)

The same self-test, before (this commit's tree with its two fixes taken
out) and after, under Enhanced (the owner's flight environment's Mechs, HUD
and cockpit) and Classic (`MERCS_ENHANCED_HUD=0`, the archive's Mechs,
Classic rules); frames and contact sheets in
`<lane-scratch>\net-fix\evidence\`:

| | Before | After |
| --- | --- | --- |
| The other pilots' throw lists | 0 nodes each | 72 nodes in all (`[1, 0, 13, 0, 1, 1, 4, 4]` and a scatter list of 13 each) |
| 514's left arm struck off (both presets) | hidden, 0 parts thrown | hidden and thrown: 1 part, the LRM pod flying off burning (`s-after-arm-e2.png`) |
| 514 killed (both presets) | 0 parts thrown; after the blast nothing of it on the ground (`s-wreck-before-e2.png`, `s-wreck-before-c.png`) | 12 parts thrown (13 in flight with the arm's); its pieces lying and burning 10 s on (`s-wreck-after-e2.png`, `s-wreck-after-c.png`) |
| TARGET page, Enhanced | "PILOT 2 / NOT SCANNED", no doll (`s-before-doll-e.png`) | "CATAPULT / CPLT-C1", the doll, the struck arm red, then the leg (`s-after-doll-e.png`) |
| Target pane, Classic | the target textured (`s-cpane.png`) | the target shaded by its sections' damage, the lost pod gone (`s-after-cpane.png`) |

With regeneration (the owner's case) the dead bot is seated again about
1,090 ticks (6 s) after its death, and its wreck's place is left to its
burn, before and after alike: that is the original's regeneration.

## Consequences

- The lead marker (`Client::lead_screen`) still reads the AI alone, and a
  puppet's velocity is not written into its Mech (`pose` writes its place
  and its walk's speed): the marker on a puppet, AI or pilot, would sit on
  it. Not reported; left.
- By the code (not measured here), the server's other pilots throw no
  parts either: its assembly gives pilot 0 his lists alone. What flies is
  drawn by each client's copy, so nothing is seen missing, but a part off
  another pilot would not stop a shot on the server as one off an AI does.
- **For the owner**: a bot asks to fly again at the first offer, so its
  wreck stands 6 s. If he wants to watch wrecks longer in a test, that is
  the bots' choice (`mercs-bot --regenerate`), not the game's.

## Round six: the player's own death (2026-11-05)

Round five's report left one item open: **on the client, the player's own
death throws no parts** (seen in both builds, not looked into). The owner
asked for it under both presets ("Classic too").

### The cause

This ADR built another pilot's death from what the wire says of it
(`net_puppet::told`: the visible damage's lost sections, the death, the
wreck come apart, the fall). The player's own Mech never went through
that. Since c48e9d3f (ADR 0114, a vehicle's death drawn as single player
draws it), `net_play`'s presentation told his death as
`Told { destroyed, ..Default::default() }`: no section lost, not come
apart. So `presented::Deaths` never threw a section's nodes when his arm
was struck off, and his death threw nothing of his Mech. After the blast,
nothing of it was left on the ground.

### The fix

1. **`net_puppet::own_told`** reads his death off the **predicted** Mech
   the way `told` reads a puppet's off the wire. A section counts as lost
   when the server's visible damage would call it destroyed (code 2:
   marked destroyed, or its structure gone, as
   `mercs_server::world_view` codes it). The fix also passes on the
   death, the come-apart flag and whether the wreck is coming down faster
   than `presented::DESCENDING`. It reads the predicted Mech because its
   damage is exactly the server's (`OwnDamage`, ADR 0117). The copy's
   pilot 0 holds the status's rounded figures (`own_status`), so it is
   not read.
2. **`net_puppet::present_own`** presents it. The copy's pilot 0 is the
   predicted Mech written over each step, so it has already come apart
   when the server says so, while a puppet comes apart only through its
   presentation. On the first step it is told come apart, the copy's
   flag is cleared so the presentation throws the rest of the model, and
   the presentation sets the flag again. `NetPlay::own_apart` remembers
   the last step's flag.
3. **The death line** names a pilot's section and scatter lists (`its
   section lists N nodes, its scatter list M nodes`), where it printed
   `0` for any pilot before.

Both presets alike, with no gate: the presentation already drew another
pilot's parts under both. Only the client changed (`net_puppet.rs`,
`net_play.rs`); the server, the net and the session crates did not.

### Measured

The windowed self-test (`tools/perf/net-client-selftest.sh`) on FRE2 with
4 pilots and regeneration. The client seeks Bot2 (`--net-face 514
--net-stand-off 60 --net-lock 2`). The server's levers strike the player's
own Mech's left arm at 90 s and kill it at 100 s
(`--strike 512@90:4 --kill 512@100`). Enhanced uses the owner's flight
environment; Classic uses `--rules classic` with the archive's Mechs and
Classic HUD. Before is `d890ce31` (fleet/main) and after is `7726d886`,
each flown with its own build's server and bots (the server refuses a
client from another build). The client's console:

| | Before (both presets) | After, Enhanced | After, Classic |
| --- | --- | --- | --- |
| Arm struck off (server tick 16382) | no line: 0 parts thrown | `lost a section at tick 16383, 1 parts thrown` | `lost a section at tick 16389, 1 parts thrown` |
| Killed (server tick 18203) | `died at tick 18215, 0 parts thrown` (`its scatter list 0 nodes, 0 gone, 0 parts in flight`) | `died at tick 18209, 12 parts thrown` (`its section lists 24 nodes, its scatter list 13 nodes, 12 parts in flight`) | `died at tick 18208, 12 parts thrown` (the same lists) |
| Camera out of the cockpit | 1.81 s (Enhanced), 0.03 s (Classic) after | 1.89 s after | 0.00 s after |

The death's 12 parts match what another pilot's death throws (514 killed,
*Seen (after)* above). The blast and its bursts are unchanged: both builds
pop the blast at the Mech, at about [471, 164, -2] m. The bursts land at
random places around it, so which ones the cockpit sees in its first
second changes from run to run. The death in the stills,
`<lane-scratch>\net-death\evidence\`:

- `sheet-death.png`: four rows (Enhanced before and after, Classic before
  and after), with frames at the death and +0.5, +1, +2, +3 and +5 s.
  Enhanced shows the cockpit to about +1.8 s, then the chase camera;
  Classic shows the chase camera throughout.
- `detail-enhanced.png` (+3 and +5 s): before, only fire and smoke; after,
  the remade Mech's torso and legs lying and burning around the blast.
- `detail-classic.png` (+0.5 and +5 s): before, fire and the blast's
  debris; after, the archive Mech's sections flying past the camera and
  lying on the sand.

His wreck did not come apart in any of these runs (no `came apart` line,
before or after), so only the unit test covers the come-apart path of
point 2.
`net_puppet::tests::the_players_own_death_throws_its_parts_on_his_copy`
covers the old told as its control (his death alone throws 0). It then
checks an arm struck off (1), the death (3), the wreck come apart (2), a
reseat (whole again) and a second arm struck off (1) on a hand-built copy.
