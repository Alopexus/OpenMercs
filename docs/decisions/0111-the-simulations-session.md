# ADR 0111: The simulation's session is a library, a net game's input is its match, and its cosmetic draws are its own

- Status: **Accepted**, 2026-10-31, as the multiplayer plan's phase 1
  (project notes, *Phase 1: a headless
  session*), under [ADR 0107](0107-multiplayer-is-planned.md). Built on the
  multiplayer night by the `session` lane. `RULE` version 84 (one byte
  after 83's).
- Related: [ADR 0019](0019-the-ruleset-switch.md) (the ruleset resolved in
  one place, and its version list), [ADR 0006](0006-in-repository-rendering.md)
  (the crate boundaries the architecture test keeps),
  [ADR 0049](0049-world-assets-remade.md) (the remade sheets, which stay
  the client's).

## Context

A dedicated server runs the simulation with no window, no sound device and
no GPU, and every player's simulation must be the server's. Three things
stood in the way (the plan's *What stands in the way*):

- **The simulation lived in the client's binary.** `build_mission`, the
  `Client` that holds the runtime and the simulation half of `Client::step`
  were in `mercs-client`, beside `wgpu`, `winit` and `cpal`, interleaved
  with the presentation: prop breakage, debris, wading, rotors, the walk
  cycles, the run log.
- **Settings arrived from the environment.** The assembly read `MERCS_*`
  levers into the runtime at some forty places (the lance, the speech, the
  credits, the review levers, the relief's recipe, the world's repairs),
  and the ruleset took the environment's overrides. In a net game only the
  server's match settings may reach the simulation.
- **The camera fed the simulation.** Both builds place a trail cloud only
  within the viewer's range and pay for it from the simulation's uniform
  stream: sixty jitter draws a cloud, and a rise draw a cloud every few
  ticks. That stream is the one every AI decision and every bounce's coin
  takes, so where a player's camera stands moves the AI's next decision. A
  single player's flight records its camera (`SimInput::Viewer`) and
  replays with it; a server has no camera, and eight players have eight.

## Decision

### 1. `mercs-session`, the simulation's library

A new crate, `mercs-session`, holds everything **whose state feeds the next
tick or the checkpoint hash**; the client wraps it and keeps everything that
only reads it to draw, sound or log it. Its dependencies are the engine's
headless crates (`mercs-app`, `mercs-assets`, `mercs-campaign`,
`mercs-formats`, `mercs-render`'s software types, `mercs-sim`,
`mercs-terrain`) and `serde`; no window, sound, GPU, UI or network crate.
It checks clean for `x86_64-unknown-linux-gnu`, the server's target, and
the architecture test keeps its dependencies.

- **`Session`**: the runtime, the controller, the last actions and the
  flight being recorded or replayed. `Session::step` is one tick: a
  replay's due inputs, the controller's intent, the runtime's step, a
  checkpoint every 181 ticks. `Session::sim_input` is the pilot's orders.
  `Client` holds it as `sim` and derefs to it.
- **`assembly`**: `build_mission`'s simulation, as phases the client calls
  in its old order with its presentation between them (`start`,
  `bind_effects`, `configure`, `install_world`, `install_roof_tiers`,
  `review_levers`), and `assemble`, every phase back to back, for a server,
  the tests and the headless replay. `WorldHooks` lets the client report the
  world and prepare it for drawing inside the scene loop, where it always
  did.
- Moved with them: the flight record (`flight_record`), the relief's
  recipe, the roof tiers' layout, `FlightRules` and its making from a
  resolved ruleset, the launch's application, the world's assembly options
  (`world_repair`).
- **`mercs-headless --replay-check <flight>`** flies a recorded flight's
  mission with no window, as the client's `--replay-check` does, and says
  the same last line (`replay`).

What stays in the client, each because nothing in the next tick or the
hash reads it: the rotors' death latch, the dressing's prop breakage, the
wading's splashes, Enhanced's debris pieces, the relief built ahead on its
thread (it builds the tiles the step would), the step-stall line, the HUD's
hit list, the missiles' smoke, the HUD's static, the hit jolt, the heat
edge, the lightning, the boot watch, the run log, the mission's verdict,
the contact trace, the cockpit's bob, the shot tally, the chase camera and
the glance, every walk cycle with its footsteps and gait sounds (the
runtime clears the sounds it was asked for at the next step and reads none
of them back), the sound host, and the rumble. **The remade terrain
sheets' collision stays in the client too**: their packages are found
beside it (ADR 0049), so a mission the session assembles alone collides
with the original's sheets, as every flight recorded without them does,
and the headless replay refuses a recording that names any.

### 2. A net game's single input: its match

`net_game::MatchSettings` is a net game's simulation's one input: the
`Launch`, which names the scene, the player's Mech, the lance and the
ruleset, carried as bytes by the career save's launch codec.
`net_game::assemble` builds the mission from it with **the levers
sealed**: every lever the session reads goes through `levers::var`, which
is the environment's variable in a single-player flight and nothing while
a `levers::Seal` lives on the thread, and the rules are the match's
ruleset with no override. Single player reads every lever exactly as
before.

### 3. `RULE` 84: a net game's cosmetic draws are the presentation's

`Rules::cosmetic_draws` (`RULE` version 84, one byte):
**`Simulation`** in both columns, the original's draws, and every save
and recording made before 84; **`Presentation`** set only by a net game's
settings (`MatchSettings::ruleset`), by no preset, option or lever. Under
it the effect pool's trail clouds (a missile's, a debris card's) and their
rises draw from a stream of the pool's own beside the simulation's, and a
pool with no viewer (a server's) places no cloud at all, a tracer's
included. The recovered spawns and updates (`Cloud::spawn`,
`Cloud::spawn_missile`, `Cloud::update`) are not edited; the pool hands
them the other stream (the project's rule for departures). The viewer
still says which clouds a client sees, so a client's sky shows its own
clouds. It is not part of a preset's identity (`Rules::preset` sets it
aside, as it does the difficulty): a net game on Enhanced's rules is
Enhanced.

## Consequences

- **Measured on 2026-10-31.** After each of the four steps the eleven
  standard replays matched every checkpoint and the soak's fingerprint
  stayed `0x59a0704d2ca632d2`. `mercs-headless` matches all 70
  checkpoints of each of the eleven standard flights, under the client's
  replay environment and with only `MERCS_PRJ` set, flying each 70 s
  flight in 0.2 to 1.2 s in release (the archive test
  `replay::tests::every_standard_flight_replays_with_nothing_drawn`).
- **The levers** (`net_game`'s `a_net_game_takes_the_match_settings_and_no_lever`):
  with nineteen levers set (the lance, the speech, the path's end, the
  credits, the corrections, the review levers, the relief's recipe, the
  world's repairs...) a net game on bet1scn1 is the session built with
  none, at its start and at six checkpoints; the same launch assembled
  unsealed is moved by them.
- **The viewer** (`a_net_games_simulation_is_the_same_wherever_its_viewer_stands`):
  an Atlas firing each weapon in turn for ten seconds on bet1scn1. Under
  single player's draws a viewer near places 1,855 missile clouds and one
  far none, and their checkpoints part. Under a net game's, no viewer, a
  viewer near, one far and one swinging between the two fly the same ten
  checkpoints; near places the 1,855 clouds from the pool's own stream
  (975 swinging), and no viewer places none.
- The client's diff is mostly re-exports and `self.sim.runtime` where a
  function borrows the runtime beside another field.
- A single-player flight's log gains one line, `cosmetic draws:
  Simulation`.
- Phase 2 (many pilots) builds on `Session` and `assembly`; the network
  (ADR 0112) carries `MatchSettings` and the pilots' actions and orders.
- **The seal covers what goes through `levers::var`.** A lever read
  directly with `std::env::var` somewhere on the assembly's path would
  pass it; the session's own reads all go through `levers::var`, and the
  levers test sets the nineteen above. A new lever the session reads must
  go through it too.
