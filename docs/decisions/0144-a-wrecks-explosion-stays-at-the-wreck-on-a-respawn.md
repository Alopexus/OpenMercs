# ADR 0144: A wreck's explosion stays at the wreck on a respawn

- Status: **Accepted**, 2026-11-04, built by the fleet's `net-respawn` lane
  (round four). A net game's client, not a ruleset's rule: no `RULE`
  version, no lever, and **no wire change** (protocol 21 still).
- Related: [ADR 0120](0120-another-pilots-damage-on-the-client.md) (another
  pilot's death on the client; its *regeneration* paragraph),
  [ADR 0118](0118-a-wrecks-fire-goes-out.md) (a wreck's fire),
  [ADR 0122](0122-the-pieces-fires-go-out-and-the-skate-sparks.md) (the
  brands' fires), [ADR 0114](0114-the-windowed-client-joins-a-match.md)
  (the windowed client's copy and its puppets), `mercs_sim::wreck_burn`
  (V11: a wreck's fire follows the wreck).

## Context

The owner's flight of `6592c5df` (`Fly-Fleet.ps1 -Net -Map FRE2`,
regeneration on): "A destroyed mech that then respawns has the last few
moments of it's previous wreck's explosion finish at the location where it
has respawned rather than the explosion concluding where the wreck was."

A regenerated pilot's actor is reused: the server seats the same actor
again whole at its start (`MissionRuntime::regenerate`), and lets the old
wreck's burn go where it fell (`EffectPool::release_wreck`) in the same
step. The client's copy is posed from the interpolated picture each step
and presents the death from it (`presented::Deaths`): while the pose says
dead the burn follows the wreck's origin (`WreckBurn::Follows`, both
presets, as both original builds' burn reads the object's position each
update); when the pose says alive again the burn is let go.

### What was measured (before)

A client instrument, `MERCS_NET_BURNS=1` (`NetPlay::trace_burns`): a
`net: burn` line each time a burning wreck's burn moves a metre or lets go
of its wreck, with the wreck's place as drawn and as the copy poses it, and
a `net: pop` line for each death's blast and burn's pop the copy spawns.
The self-test on FRE2 (`tools/perf/net-client-selftest.sh`, four pilots,
three bots that regenerate at the offer, the client walking to 60 m of
Bot2, 514; the server's `--kill 514@100`). The bot is seated again about
1,095 ticks after its death, with 717 of its burn's 1,810 ticks left.

Enhanced (`<lane-scratch>\net-respawn\before-e\burns.txt`):

```
net: burn 0 at [455, 155, -36] m, 1810 ticks left, of 514: drawn at [455, 148, -36] dead, copy at [455, 155, -36] dead (tick 18239)
net: burn 0 at [460, 157, -33] m, 717 ticks left, of 514: drawn at [460, 150, -33] dead, ... (tick 19325)
net: burn 0 at [467, 160, -27] m, 716 ticks left, of 514: drawn at [467, 153, -27] dead, ... (tick 19326)
...
net: burn 0 at [497, 172, -2] m, 712 ticks left, of 514: drawn at [497, 166, -2] dead, ... (tick 19330)
net: burn 0 at [497, 172, -2] m, 711 ticks left, let go (tick 19331)
```

and every pop after it at `[491..503, 172, -16..1]`, about the Mech's start
`[500, 167, 0]`, 55 m from the wreck, for the burn's last 4 s.

- **The wreck slid to its start, still dead.** The interpolator
  (`mercs_net::interp`) interpolates a position between two snapshots and
  takes the flags of the earlier ("flags step at the snapshot that changed
  them"). Between the last dead snapshot (the wreck where it fell) and the
  first alive one (the Mech whole at its start), one snapshot's span (6
  ticks at 30 Hz), the pose was the wreck, flagged dead, gliding the 55 m
  to the start. The copy's burn followed the wreck along the glide, as it
  must follow a wreck that moves, and was let go at the glide's end, a
  metre or two short of the start. **So the burn's pops, the Enhanced
  wreck fire and its light, which all stand on the burn's place, finished
  at the respawn.** The death's blast, the thrown parts and their brands
  stay where they were spawned and were never moved.
- **Classic is the same** (`MERCS_ENHANCED_HUD=0`, the archive's Mechs,
  `--rules classic`; the burn follows its wreck under both presets): one
  run's burn slid 60 m over 6 ticks (`before-c2`); another's did not
  (`before-c`: let go at the wreck; the trace does not say which
  snapshots that step was drawn between). The slide does not hang on the
  preset.
- **His own Mech is clean** (`--kill 512@100`, `before-own`): his copy is
  his prediction's, not the interpolated picture's, and its burn was let go
  where he fell on the step he was seated again.
- **Single player never respawns**: a regeneration and a newcomer's seat
  are a net game's alone (`MissionRuntime::step_pilot_seat`,
  `seat_newcomer`), and no AI actor is ever seated again. The original's
  explosion stays at its wreck; nothing on single player's path changes.

## Decision

1. **A reseat is not a move** (`mercs_net::interp::InterpConfig::reseat_flags`):
   from a state carrying any of these flags to one carrying none, the
   interpolator draws the earlier state until the later's tick, and then
   the later; nothing in between. `mercs_net` does not name the flags (a
   later layer does), so the default is none and the bot and the server's
   tests keep their interpolation; the windowed client sets its
   `FLAG_DESTROYED`. A death (the flag coming) is interpolated as before.
2. **The burn's binding stays as it was**: it follows its wreck while the
   pose says dead and is let go when the pose says alive, now on the step
   the wreck is seated again, at the wreck. Anchoring every burn at its
   death instead would undo V11 (a wreck that moves takes its fire).
3. **The instrument stays**, behind `MERCS_NET_BURNS`.

## Seen (after)

The same self-test from the fix's build (`<lane-scratch>\net-respawn\`):

| Run | The burn at the reseat | The Mech seated again at |
| --- | --- | --- |
| Enhanced (`stills-after-e`) | let go at the wreck, `[448, 153, -19]`, 718 ticks left | `[500, 167, 0]`, 55 m off |
| Enhanced, from 150 m (`stills2-after-e`) | let go at the wreck, `[450, 154, -20]`, 721 ticks left | `[500, 167, 0]`, 54 m off |
| Classic (`after-c`) | let go at the wreck, `[454, 154, -37]`, 712 ticks left; its pops at `[445..459, 154, -42..-31]` | `[500, 167, 0]`, 59 m off |
| His own (`after-own`) | let go at the wreck, `[472, 164, -4]` | his start, `[0, 84, 500]` |

No `net: burn` line between the death and the reseat in any of them: the
burn never moved. The before build on the 150 m run (`stills2-before-e`)
slid its burn 25 m toward the start before letting it go.

Stills from that pair (the client 150 m off, facing Bot2;
`<lane-scratch>\net-respawn\`): `after-e-reseat+0.9s.png` and
`after-e-reseat+2.8s.png`, the burn's fire, pops and smoke on the wreck's
pieces at the left while the Catapult seated again stands and walks at the
wall in the middle; `before-e-reseat+0.9s.png` and
`before-e-reseat+2.8s.png`, the same moments from the before build, the
fire and pops gone from the pieces to beside the Catapult.

## Consequences

- A reseated wreck is drawn at its wreck until the reseat's tick, then at
  its start: the one-span glide across the map is gone with the burn's.
- `InterpConfig` has a new field (`reseat_flags`, default 0).
- The client's console takes `MERCS_NET_BURNS=1` for the trace.
