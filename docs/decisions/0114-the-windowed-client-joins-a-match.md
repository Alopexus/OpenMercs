# ADR 0114: The windowed client joins a match: it predicts its own Mech and poses every other actor from the server's snapshots

- Status: **Accepted**, 2026-11-01, as the step of the multiplayer plan's
  phases 3 and 4 that puts the owner in a match
  (project notes, *What a client predicts
  and what it is told*), under [ADR 0107](0107-multiplayer-is-planned.md).
  Built on the multiplayer night by the `client` lane. No `RULE` version:
  nothing here reaches a single-player flight or the simulation.
- Related: [ADR 0111](0111-the-simulations-session.md) (the client wraps
  `mercs_session::Session`), [ADR 0112](0112-the-network-layer.md) (the
  wire, the clock, the interpolation, the bot and the prediction this
  client is built from), [ADR 0113](0113-many-pilots.md) (a pilot's death,
  regeneration and the match's end).

## Context

Everything a networked client needs exists headless: the dedicated server
(`mercs-server`), the transport and the wire (`mercs-net`), the clock that
leads a client's input and the interpolation that draws others behind the
snapshot stream, the prediction of a pilot's own Mech with the simulation's
own step (`mercs-netclient`), and a bot that flies a recorded flight
through all of it (`mercs-server`'s `bot`). The windowed client could not
join any of it: it builds a single-player mission and steps it.

The client's presentation is written against a `MissionRuntime` and reads
the player as **pilot 0** (about 150 places in `main.rs` alone, and the
HUD's state below it): the cockpit, the HUD, the radar, the walk cycles,
the sound, the effects' animation. A net game's client must keep all of
that and give it the server's world.

## Decision

### 1. The client builds the match locally from the welcome, twice

`mercs-client --connect <host[:port]>` (47100 by default) or `--find
[seconds]` (the first server LAN discovery finds) connects, says hello
with **the player's own identity** (`Identity::load_or_create`, the file
`identity.key` in the client's settings directory beside `graphics.json`),
and waits for the welcome. From the welcome's settings
(`MatchSettings::decode` of its launch; on a MercNet map its seats, the map
found beside the archive and checked against the welcome's hash) it
assembles the match **as the server did**, twice:

- **The prediction's sandbox** (`mercs_netclient::predict::Predictor`,
  as the bot does): `net_game::assemble_pilots` (a scene, `slot + 1`
  pilots) or `net_game::assemble_map` (every seat), the AI taken out, the
  other pilots out of the collision table, the relief built ahead on a
  thread.
- **The presentation's copy**: the client's own `build_mission`, with the
  same assembly underneath (`assembly::start_on` with the map's files laid
  beneath the archive and the seats as the server's, the levers sealed for
  the assembly, the match's rules for the simulation's part and the
  client's own presentation), then the match's options, friend and foe and
  `World::multiplayer` as `net_game` sets them. Everything the client draws
  (the world, the models, the HUD, the sound bank, the effects' table) is
  built by the code that builds it in single player. **This copy is never
  stepped.**

The presentation reads the player as pilot 0, so when the welcome's slot
is not 0 the copy's pilot 0 and the slot's pilot are exchanged (their
`Pilot` records and controllers). A wire id is the actor's world handle
(`shot_source(p)` for a pilot, the AI actor's handle otherwise), which
travels with the record, so the copy's table of who is who is read after
the exchange, as `world_view::mechs` reads the server's.

### 2. What the client predicts, what it poses, what it is told

- **Its own Mech is predicted**: each tick the clock stamps, the sandbox
  steps once with the frame's actions and the orders given on it, after the
  input packet is away (the bot's order). The presentation's pilot 0 takes
  the predicted Mech's whole movement state each tick (position, legs,
  torso, jump, fall, lifecycle) through the drawn pose, which eases a
  correction out (`Predictor::drawn`).
- **Every other actor is a puppet**: posed every presentation step from
  the interpolated snapshots (`mercs_net::interp`, 100 ms behind on a clear
  link) by its wire id: position, heading, torso yaw and pitch, the walk
  cycle's speed from the snapshot's velocity, the jets lit, shut down,
  destroyed, and each section's visible damage (a destroyed section hidden
  as single player hides it). **No AI, physics or weapon of the copy is
  ever stepped**: an actor the snapshots do not name is not drawn.
- **Told, from the server's messages only**: the player's own heat,
  ammunition, armour and structure and each weapon's cycle (`OwnStatus`),
  written over the predicted Mech's before each presentation step, so the
  HUD and the cockpit's instruments show the server's figures; the locked
  target and its pane (`TargetStatus`: the lock set to its id, the pane's
  fractions over that actor's undamaged sections); others' shots and
  impacts (fire and impact events: an impact's effect spawned in the
  copy's effect pool, which alone of the copy's state is advanced each step,
  on its own stream, with no splash applied); the player's own ending
  (`OwnStatus::ending`: down, watching, offered regeneration, flying), and
  the match's end (`ServerReliable::MatchEnded`).
- **Never held**: another actor's heat, ammunition, internal damage or
  weapon state. The copy's own values for other actors are the assembly's
  and are not shown: the pane is the server's, the radar and the lock read
  positions and the lock only.

### 3. Input

The frame's `ActionState` from the devices (keys, mouse, pad, as single
player builds it) is stamped on every tick the `ServerClock` reaches
(`input_tick_floor`) since the last, sent in an `InputPacket` with the
unacknowledged ticks before it (up to `MAX_INPUTS_PER_PACKET`), and handed
to the prediction. A frame's one-shot presses (alpha strike, next group,
group fire, assign) are cleared after a frame that stamped a tick, as
single player clears them after a frame that stepped. **Discrete orders**
(the targeting keys, weapon selection, nav points, autopilot, power,
override, jettison, eject, the lance's orders) go through the client's one
entry for them (`Client::sim_input`): in a net game each becomes an
`Order` stamped with the next tick, sent reliably and given to the
prediction on that tick; the effects' viewer stays home. **Space** while
the server offers regeneration sends `Order::Regenerate`.

### 4. What stays the client's

The presentation's levers (graphics, HUD, sound, the cockpit, VR) are the
client's own, read as in single player. No lever reaches the match: the
sandbox is assembled sealed, and the copy's simulation is never stepped. A
net game does not pause (the server does not), records no flight, and has
no mission menu's restart.

### 5. Single player is untouched

The network mode is entered only by `--connect` or `--find`. Its code is
in its own modules (`net_play` and below); `main.rs` gains hooks only, each
a branch on `Client::net` being set, which is `None` on every other path:
the step's simulation call, the frame's stepping call, the one order entry,
the mission build's assembly call and rules, and the entry in `main`.
Every single-player path, replay and self-test runs as before (the eleven
standard replays and the soak's fingerprint are the check).

## Consequences

- The client depends on `mercs-net` and `mercs-netclient` (path
  dependencies; the architecture test's entry gains them). It does not
  depend on `mercs-server`: the mapping between the wire's input and
  orders and the simulation's is the bot's (`mercs_server::convert`),
  which the client repeats field for field (with its own round-trip test).
- **Known approximations**: the walk cycle's phase is the client's own
  (the wire's is 0); a puppet's fall is drawn standing (the wire says
  fallen but not the fall); others' beams and projectiles are not drawn
  from fire events yet: their shots are heard at the shooter and their
  impacts drawn (section 2); the player's own shots are the sandbox's,
  which holds no other Mech, so a shot of his flies on through the Mech
  it struck while the server's impact is drawn there; the radar shows
  what the copy holds, posed. Each is a later step.

## As built (2026-11-01)

The decisions stand as written; the code added three things the design
did not name.

- **The frame's blend is the input clock's.** The client's
  interpolation draws between the last two steps by the step
  accumulator's alpha; a net game's steps are the server clock's ticks,
  so its alpha is how far the input clock is into the tick after the
  newest stamped (`net_play::alpha`), and each step poses the puppets at
  that step's own moment on the input clock, so the blend between the
  last two moves them as smoothly as the player's own Mech.
- **Another pilot's Mech is walked and aimed as an AI Mech is**: the walk
  cycle, the planted walk and the torso's articulation took `runtime.ai`
  alone, so a puppet seated as a pilot in the copy (one in a slot before
  the player's) slid in its rest pose. Single player seats one pilot, so
  nothing there changes.
- **What the player's own Mech makes heard** (his weapons, jets,
  warnings) is the sandbox's step's for his pilot, copied into the copy
  each step; others' shots are heard at the shooter from the fire events;
  a Mech's death is drawn once where the server says it died (single
  player's `ignite`); the player's ending and the match's end go on the
  message bar; seated again, the death's presentation is undone and the
  camera is back in the cockpit.

**Seen working** (`tools/perf/net-client-selftest.sh`: a loopback server,
the windowed client flying `bet1scn1-enhanced` through the network path,
three bots; bet1scn1, four pilots): the client in slot 0 for 25 s, 745 of
745 server states agreed exactly; with `--net-seek` (the legs turned
toward the nearest Mech drawn) 45 s, 1308 of 1314, the six corrections
under 0.01 cm, other pilots' Mechs walking in the cockpit view at 30-70
m, impacts and missile trails on them; with `--net-eject 20` and the
server's `--regeneration`, 60 s: down, offered regeneration, seated
again, the cockpit's critical damage, the camera on the wreck's explosion
and burn, back in the cockpit. In slot 1 (a bot connected first; the
copy's pilot 0 and slot 1's exchanged, the Commando's cockpit) 718 of 720
agreed; on FRE2 (four seats, the map read beside the archive and its hash
checked) 724 of 729, all three others drawn. **Not traced**: the
corrections are torso yaw and heading differences under a thousandth of
a degree, one every 455 or 607 ticks, and come only with `--net-seek`
(whose turn changes every tick); without it the client agreed on every
state, and the bots on the same servers agreed on every state and heard
no input repeated. An input the server repeated because it came late is
the likeliest cause; the client does not yet log the snapshots' repeat
count to say so.

### After the owner's flight of `f337866a`

He flew it (the server, three bots and his client on this PC): it works.
What he found, and what changed:

- **The target boxes stood where the Mechs and vehicles started.** The
  target box and its lock diamond, the target pane's range and its
  camera, the tracking line and the viewpoint camera read another actor's
  world record (`World::position`, the record's heading), not its Mech;
  only the simulation's step publishes the record, and the copy is never
  stepped. Each presentation step now publishes every actor's posed place
  and heading to its placement and its world record, as the step's
  `publish_ai_positions` and `publish_position` do (`net_puppet::publish`;
  the player's own too). The radar and the lock's warning read the Mechs
  and followed already. Seen: with the nearest enemy locked every 3 s
  (`--net-lock`), the line a second's lock range by the record and by the
  drawn Mech agreed to the decimetre every second, a Mech (class 1)
  walking between 1,661 and 1,728 m and a vehicle (class 5) closing from
  1,624 to 1,415 m; the box over a Commando at 1,661 m, and with a friend
  locked (`--net-lock-friendly`) over a Mech walking at 30-60 m.
- **Others' shots were heard, not drawn.** Each fire event of another
  pilot or an AI actor now flies as single player draws a shot
  (`net_shots`): from the shooter's posed muzzle (the simulation's muzzle
  rule over the copy's fire origins) toward the event's aim at the weapon's
  speed and fall, with its muzzle flashes, its tracer and its missile
  trail on the presentation's stream (RULE 84); it is put in the drawn
  pool beside the prediction's own shots (`ProjectilePool::place`, added
  for this; no simulation calls it), so the bolts, missiles, rounds and
  flames are drawn by the code that draws his. It ends where the server's
  impact for it lands: of the shooter's shots in flight of the impact's
  kind, the one whose line passes nearest, on reaching it. **Both wait for
  the others' render tick** (they are drawn about 100 ms behind the
  server): a shot leaves the Mech as it is drawn firing, and its impact
  lands on the Mech as it is drawn struck; an impact on the player himself
  is drawn on arrival (his Mech is predicted, ahead), and his own shots'
  impacts too. Seen (45 s, four pilots): 32 others' shots launched,
  lasers, SRMs and autocannon rounds, 25 ended at their impacts, none
  unmatched, none refused a pool entry; with his own shots left undrawn
  (`--net-hide-own-shots`, a control), the frames show the Crab ahead
  firing its lasers, each bolt leaving its arm's muzzle.
- **His own shot flew through a Mech it struck** (the prediction holds no
  other Mech). The drawn copy of the prediction's pool now loses a shot
  of his whose last move entered another actor's volume as drawn (the
  copy's measured volumes, posed; `net_shots::others_volumes`), or that has
  reached where the server's impact for it landed, and keeps it out while
  it lives in the prediction (`ProjectilePool::take`, added for this; no
  simulation calls it). The prediction's simulation still sees no other
  actor. Seen (45 s, a friend locked and walked up to): 4 of his shots
  stopped in a Mech's volume and 16 at the server's impacts; **not yet
  seen in a frame** (the run's frames were set past its end).
- **A fallen Mech was drawn standing.** The wire's fallen flag (the
  server's `MechState::fall`) now begins a fall from upright on the
  puppet, toppled each step by the simulation's own fall update
  (`MechState::topple`, a public face of `step_fall` for a presentation)
  over the copy's ground, its crash heard where it lands; one first seen
  fallen is laid down at once, and a regeneration stands it up (a test:
  forward, steadily, to the 8-bit integrator's 81.58 degrees with no
  landing nodes). A destroyed puppet was already its wreck (the destroyed
  flag, the second detail level, its lost sections hidden). **Not yet seen
  in a frame**: `BOT_EXTRA="--eject 15"` gives the self-test a wreck; no
  run here has made a Mech fall.
- **The corrections with `--net-seek`.** Each correction's line now gives
  the server's count of this client's inputs it stepped repeated (late or
  lost) and how many since the last correction; the line a second gives
  that second's repeats and the frames' longest gap. Across seven runs the
  corrections go with the server repeating this client's input after the
  start: 9 to 27 corrections in the runs with 15 to 24 such seconds, none
  in the three with 1 to 3; the bots, on the same servers, had no repeats
  and no corrections. **So they are a late input repeated by rule**, and
  the prediction agrees whenever the input is on time; why the windowed
  client's input was late in some runs and not others (frames under 17 ms
  in the run without) is not yet traced: a run with corrections and the
  new lines would say whether a long frame comes before each.
- **The start-up was very loud, as if played many times.** It was: the
  presentation took the prediction's last step's sounds every
  presentation step, and in the first second and a half the prediction
  did not step (its clock behind the server's), so the start-up of its
  idle step was played 330 times (client3's count, `<lane-scratch>\client\run7`).
  The presentation's copy asked for none of its own, no puppet asks for
  any, and no other list held one. His sounds and spoken lines are now
  taken once a step of the prediction (a step it did not take, or a
  correction's replay, takes nothing again): **one** start-up, at the
  start, as single player's. Others' start-ups are not heard: the wire
  carries no start-up, and at the moment he joins the others are already
  running, which is what single player hears of AI start-ups then (an
  enemy's is silent while his reactor is down); one restarting after a
  shutdown is silent (a known approximation).

### After the owner's flight of `4f10b6c6`: missile locks

**No missile lock formed in a net game.** Found before fixing, each by
measurement (`crates/mercs-server/tests/lock.rs`, archive tests; a target
held 45 m dead ahead of pilot 0's aim with his target on it, then every
weapon fired and the target stepped aside):

- **The server never locked another pilot.** `step_missile_lock` read the
  held target through `target_mech`, which searches the AI alone; a bot or
  another player held dead ahead gave the conditions `guided: true,
  target: false` (errors 0.0) and no lock in any number of ticks. An AI
  actor did lock (366 ticks) and its missiles homed. Another pilot's Mech
  now counts as an AI actor's does (single player's one pilot never holds
  his own handle, so its path is unchanged).
- **The wire carried no lock.** `OwnStatus` had no lock field, so his HUD's
  copy kept a default lock: no lock reticle, no progress. It now carries
  the server's (`OwnLock`: the dwell and the three bits the HUD draws), and
  a fire event a guided shot's seeker target (`FireEvent::target`, the id
  its weapon latched from its pilot's lock, which anyone who sees the
  missile sees it turn toward). Protocol 8.
- **The client's prediction holds no other actor to earn a lock on**, so
  its lock tones never sounded and his guided shots, fired by it, latched
  no target and flew straight. Its pilot's lock is now **told**
  (`Predictor::tell_lock`, `Pilot::lock_told`, never set in single
  player): before each predicted step it takes the server's lock and held
  target (its step then neither recomputes the lock nor drops a target it
  has no record of), and whether he looks from the cockpit; its own step
  then sounds the dwell and lock tones (`MECXLOCK`) as single player's
  does, and latches the target onto a guided weapon's shots. It is also
  told where the held target is drawn (`Predictor::tell_target_at`: the
  placement his shots strike by its volume, the world record at the body
  origin a seeker steers at), so his missiles steer at it by the
  simulation's own seeker and end where they strike it.
- **Others' guided shots are drawn steering** at their target as the copy
  poses it (`projectiles::seek`, the seeker's pull, made public from the
  pool's `steer`; `MissionRuntime::seek_point` public), and end on
  reaching where the server says they struck.
  **Each impact ends a shot of its own** (round nine's missile-hang): the
  impact goes to the shooter's shot of its kind whose line passes nearest
  it among those not yet sent to an impact. Before, a guided shot already
  sent to one could be taken again, since a salvo's missiles fly side by
  side; the salvo's other missile was then left with no end, flew through
  the target as drawn (nothing else ends a drawn shot), turned round under
  the seeker and hung there for the rest of its life. The client's line a
  second counts the impacts whose nearest shot was already ended (the
  earlier rule's retakes) and the shots whose life ran out with no impact,
  and how many of those were hovering (under 10 units a tick).

Streaks: this project's single player has no rule that a Streak waits for
a lock (`weapons.rs`: `guided` latches the lock's target when a cycle
opens; nothing gates the trigger on it), so a Streak fires unlocked in
both, unguided; locked, it now homes in a net game as in single player.

Seen (the tests, before and after): another pilot held ahead, before the
fix `target: false` and no lock; after it, locked in 442 ticks and his
missiles strike that Mech stepped 8 m aside (5 hits under the enhanced
rules, 1 under classic, which locks the selected launcher alone), 0 with
no target held (the control, the same volley); an AI actor stepped 20 m
aside, 5 and 4 against 0; his status tells the lock. The prediction told
the lock sounds `MECXLOCK` on the next step (not told: none), its guided
shots carry the target's id and strike it where it was told it stands 8
m aside (2 against 0). In the self-test (bet1scn1, three bots, a friend
locked with `--net-lock-friendly`): the console's `missile lock made`
and `lost` as the lock came and went, the lock mark and `MISSILE LOCK` on
a Crab at 72 m, and with `--net-fire` his LRM volley, each missile's seeker
on the Crab (`he fired weapon 1 ..., its seeker on 517`), arcing down from
his launcher and bursting on it.

### After the owner's flight of `4f10b6c6`: a vehicle's death

**A helicopter he killed simply disappeared, and its explosion appeared
under where it was.** Found before fixing, each by measurement
(`crates/mercs-server/tests/wrecks.rs`, archive tests on bet1scn1's
`AIRCRFTA`, its frame on the ground and its body 100 m up, killed on the
server through its centre torso and by its head, and a tank, class 4,
through its centre torso; the server steps single player's simulation, so
what it draws is what single player draws):

- **Its parts were hidden and none thrown.** A section the server calls
  destroyed hides the nodes on its throw list (the renderer's rule), and a
  vehicle's centre torso lists nearly its whole body; single player's
  section handler *throws* those nodes, which fly, tumble and burn out (6
  parts off the helicopter, 9 off the tank), but nothing throws a part in
  the copy, which is never stepped. So the model went and nothing flew.
- **The death was lit at the model's frame.** Single player lights the
  blast and the burn at the body origin (`classic_origin`, y 10,000 on the
  helicopter); the client lit them at the actor's position, its frame, y 0:
  100 m under it (the tank's, 2.9 m under).
- **A wreck's coming apart was not on the wire.** A flyer killed with its
  centre torso whole falls whole and comes apart where it lands (V10): the
  helicopter killed by its head fell 100 m and came apart 819 ticks later
  (4 parts, `KICKCHNK`). The server sent the fall, but its flags (8,
  destroyed, every tick) never said it came apart, so the client would have
  drawn the whole wreck on the ground.
- **The burn did not follow a falling wreck** (single player's came down
  the 100 m with it), **and the blast was silent**: single player's step
  asks at its end for the pool's own sounds (a death's blast, a thrown part
  exploding, a wreck's pop), and nothing asked for the copy's.

**The fix** (`mercs_sim::mission_runtime::presented`, which single player
never calls; `Deaths` keeps each actor's last state as the server said it):
a section newly destroyed throws its nodes through the handler's own
thrower in the handler's order, its parts on the first model or the
wreck's as single player's (the death marked where the handler reaches the
head: the head's forced sweep takes the cockpit); a new death is lit at the
body origin (an emplacement's smoulders, as single player's); a flyer
killed whole is let go as single player's step lets it go, and its burn
follows its body down, held open while it falls; the server's new flag
`FLAG_SCATTERED` (16; protocol 8 still, no layout changed) throws the rest
of the model, with `KICKCHNK`, on the tick the server's wreck came apart;
a section lost before the client first saw the actor is taken off
unthrown; a regenerated Mech is whole again, its old burn left where it
fell. The pool's own sounds are asked for once a presentation step, heard
by the player. Where the copy seats other pilots as pilots (a MercNet
map, or a client in a later slot; on a scene they are its AI actors, which
have their lists), each now holds its chassis's throw lists (the assembly
gives pilot 0 his alone), so a lost arm flies there too. Self-test levers
for this (`tools/perf/net-client-selftest.sh`): `mercs-server --kill
<id>@<seconds>[:head]` kills an actor on the server; the client's
`--net-face <id>` walks toward it (`--net-seek` now walks at full throttle
beyond 300 m), and `--net-fire <seconds>` presses the trigger that often
while his missile lock is made.

Seen (the tests, before and after): the copy, posed from the server's
picture alone, throws the same parts as single player (node, section and
model alike: 6 on the helicopter, 9 on the tank), lights the death where
single player does (to the wire's quantum: 0 units off), its burn within
0.5 units of single player's every tick of the 100 m fall, comes apart on
tick 819 as the server's did with the same 4 parts, and hears the blast.
In the self-test (bet1scn1, three bots, the client walking toward the
helicopter with `--net-face 513`, the server killing it with `--kill`):
killed through its centre torso about 390 m off, the console's `513
(class 5) died ..., 6 parts thrown, lit 100 m over its frame`, and the
frames show the craft in the sky, the blast at it, and a second later its
rotor, tail and body tumbling out of the fire where it flew. Killed by its
head, it died whole, lost two parts to the shots still striking it on the
way down (the server's losses, thrown as they came) and came apart on
the server's tick where it landed, throwing the other 4; those frames
missed it (`--net-seek` wobbles about its stand-off and turned away).

### After the owner's report of 2026-11-02: others' shots silent

**In a net game other players' shots were silent, and so were the server's
AI Mechs' and vehicles'.** Measured before fixing
(`crates/mercs-server/tests/shot_sounds.rs`, an archive test: a match on
`bet1scn1`, `iva1scn1` and `lut4scn1`, 6,000 ticks each, a second pilot
firing at pilot 0 and every AI actor put 250 m round him, which between
them fire as another pilot, AI Mechs, tanks, a helicopter and turrets).
The server steps single player's simulation, so what it asks pilot 0 to
hear (`MissionRuntime::sounds_of`) is single player's for the same shots
from where he stands; each request was attributed to the fire event or
impact that made it and held against what the client's copy asked for,
given the step's events as they reach the client (numbered as the host
numbers them, in a snapshot encoded and decoded):

- **Every impact was silent: 0 of the 323 impact sounds single player
  asks for** (another pilot's 115, AI Mechs' 125, tanks' 32, the
  helicopter's 11, turrets' 40). The copy spawned each server impact
  straight into its effect pool (`EffectPool::spawn`), and an impact's
  sound is the spawner's tail (`spawn_effect`'s `spawn_sound`), which a
  copy never runs. Those include **the hits on his own Mech**, heard in
  single player at full level where he stands, the loudest thing in a
  fight; most of what he heard as silence.
- **His own shot's impact on another Mech was heard behind it**, or not at
  all: the prediction holds no other actor, so its shot flew on through
  the Mech and its impact sound was where it struck the ground beyond,
  while the server's impact on the Mech was silent.
- **The firing sounds were asked for, but not as single player asks**:
  once a presentation step for each weapon that fired, where single player
  sounds a weapon once a cycle, for the cycle's first projectile
  (`FiredShot::first_of_cycle`; an LRM, SRM, pulse laser or flamer
  salvo leaves over several ticks), and at the shooter's frame, not his
  muzzle (a helicopter's frame is 100 m under it): 405 against single
  player's 290 for another pilot, 287 against 129 for AI Mechs, 16 against
  4 for the helicopter, 48 against 27 for turrets, 35 against 26 for tanks.
  The wire did not say which shot was a cycle's first. In the owner's build
  (`0e0bd889`, the self-test on `bet1scn1` with three bots, the trace of
  a bot's weapon sound `625`) they reached the device: 6 opened, at gains
  0.11 to 0.16 (50 to 60 m off: the falloff's, as single player's).
- **Nothing in flight**: single player asks for no sound while a missile or
  a round flies (nothing in `projectiles` or the step's pass over them
  does), so none is missing.
- **Not shots, and still not heard** (counted, not fixed): an AI's missile
  lock made on him (`ENEMY_FIRE_SOUND`, 92; 7 on `lut4scn1`) and an AI's
  start-up (`STARTUP_OPPOSING_SOUND`, 283); neither is on the wire.

**The fix** (`mercs_sim::mission_runtime::presented`, which single
player never calls): `present_shot_sound` hears a fire event as single
player's step hears another's shot, the weapon's sound at its muzzle as
the copy poses it (`posed_muzzle`, the simulation's muzzle rule, which
`net_shots::muzzle` now calls) for the shot its weapon sounds for
(`classic_shot_is_heard`, through the new `classic_cycle_is_heard`);
`present_impact` spawns an impact's effect as the step's `spawn_effect`
does (`spawn_on`, owned by the shooter and set on the actor it struck, so
a flamer's fire rides on him) and asks for its record's sound where the
pool placed it (a burst, a crowded or an unbound spawn is silent in
both), its chance drawn on the presentation's stream. The fire event
carries `first_of_cycle` (protocol 9, one bit), which also lights the
drawn shot as single player's creator lights it (it was the first of its
weapon's a step). The client presents every impact through
`present_impact`, his own shots' too, and leaves out of the prediction's
sounds the ones its own impacts asked for (`net_shots::without_impacts`):
each impact of his is heard once, where the server says it struck. His
own firing stays the prediction's, at once; the server's fire events of
his were never presented. The console says a second what was heard
(`net: heard: fire heard 3 of 3 (Mech 3/3), impacts heard 4 of 4, pool
0, his impacts left to the server 0`), the game's total on leaving, and
the sound host's summary (with `MERCS_AUDIO_CENSUS=1`, each resource's
requests, opened and out of range) as a flight's close prints them.
"Mech" there is one the copy holds as an AI actor: an AI Mech, or on a
scene another pilot, whom the copy seats in the scene's AI lancemate's
place (the wire does not tell them apart).

Seen (the test, after): the copy asks for exactly single player's firing
sounds for every kind of shooter (290, 129, 26, 4, 27), every impact's
but one (124 of 125 of the AI Mechs': on `lut4scn1`'s tick 5,625 the
copy's pool had no free slot for the effect, its wrecks' pops drawn on
the presentation's stream at other moments than single player's), each at
single player's volume (0 off in 807 compared). In the self-test (the
release build, three bots): on `bet1scn1` 27 of 32 fire events heard (the
others a salvo's later projectiles), 39 of 55 impacts (the rest a
ballistic burst, silent in both, or out of earshot), 19 of his impact
sounds left to the server's; the device opened 2 missile and 8 laser
impact sounds (`227`, `272`; 25 more were past the falloff's 300 m) and
the bots' weapons (`616`, `625`, `622`: 20). On `lut4scn1` (eight AI Mechs) 74 of 77 fire events heard and 76
of 77 impacts.

## For the owner's flight

**One build for all three**: the server, the bots and the client from the
same commit (the handshake refuses another protocol, and the prediction
agrees with the server only when both step the same simulation), each
with `MERCS_PRJ` at the same `MW2.PRJ` (the handshake refuses another
archive). From a tree with this ADR's commits: `cargo build --release -p
mercs-client`, then `cargo build --release -p mercs-server --bins`
(`mercs-server` and `mercs-bot`).

**A server on this PC** (the owner has allowed it through the firewall;
should Windows ask about a new exe, allow private networks only):

```text
mercs-server --scene bet1scn1 --pilots 4 --regeneration --bind 0.0.0.0 --port 47100
```

or a MercNet map, `--map FRE2 --pilots 4 --regeneration` (its `.MWM` from
`Missions\` beside the archive; the client reads the same file there and
checks its hash against the server's). `end` on the server's console ends
the match (every client is told), `quit` stops it.

**Or on the R2** (wired, `192.168.7.32`): the two binaries sent from this
PC's build, the server started in a held SSH session:

```text
cd <target dir>/release
ssh -o HostName=192.168.7.32 -o HostKeyAlias=192.168.7.224 <test-pc> "if not exist C:\OpenMercs\net\client mkdir C:\OpenMercs\net\client"
tar -cf - mercs-server.exe mercs-bot.exe | ssh -o HostName=192.168.7.32 -o HostKeyAlias=192.168.7.224 <test-pc> "tar -xf - -C C:\OpenMercs\net\client"
ssh -o HostName=192.168.7.32 -o HostKeyAlias=192.168.7.224 <test-pc> "C:\OpenMercs\net\client\mercs-server.exe --prj \"C:\OpenMercs\package\game\Program Files\Activision\Mercenaries Titanium\MW2.PRJ\" --scene bet1scn1 --pilots 4 --regeneration --bind 0.0.0.0 --port 47100"
```

(the archive there must hash as this PC's, or the handshake refuses him).

**Some bots** (they take the slots after his when he connects first; each
predicts its own Mech and asks to be seated again):

```text
mercs-bot --server <host>:47100 --flight tools/perf/standard-run/bet1scn1-classic.flight.json --count 3 --seconds 900 --predict --regenerate
```

**His client**: `mercs-client --connect <host>` (`127.0.0.1` for the
server on this PC, `192.168.7.32` for the R2; port 47100 unless named),
or `mercs-client --find` for the first server LAN discovery answers;
`--name <his name>` for the lobby. The first to connect flies slot 0, the
scene's player Mech. Space asks to be seated again when the server offers
it; Esc, then Quit, leaves.

**What to look at**:

- His own Mech answers the stick, keys and throttle at once (predicted);
  the console's line a second says how many server states agreed exactly,
  and each correction is printed with the fields that differed.
- The other pilots' Mechs walk (legs in stride), turn their torsos and
  move smoothly, about 100 ms behind the server on a clear link; an actor
  beyond the server's relevance (1,750 m) is not drawn at all.
- His heat, ammunition, armour and weapon cycles on the HUD and the
  cockpit's instruments are the server's figures; a locked target's pane
  is the server's.
- **Missile locks** (since `13ad5527`): hold an enemy, a bot's Mech or a
  vehicle in the reticle with LRMs or Streaks aboard: the dwell tone, the
  lock reticle filling, then the lock tone and the lock mark, as single
  player shows them (the lock is the server's, so it comes a round trip
  later than his aim). Fired locked, his missiles turn after the target
  and strike it; a bot's or an AI's locked missiles are drawn turning
  after theirs. A Streak fires unlocked too, straight, as in single player.
- **Lock a moving Mech and a moving vehicle** (enemy and friend): the box,
  its diamond and the pane's range stay on it as it moves (they stood
  where it started in `f337866a`).
- Shots: his own leave his Mech at once; **others' are drawn now**, beams,
  missiles with their trails, rounds and flames, leaving the other Mech's
  muzzles as it is drawn firing and ending where they strike; every
  impact, theirs and his, is drawn where the server says it struck. His
  own shot stops in a Mech it strikes (it flew through in `f337866a`).
- **The start-up once**, at about normal loudness, as in single player
  (it was very loud in `f337866a`); the console says `his start-up heard`
  once.
- A Mech that loses a leg topples and lies; a destroyed one is its wreck.
- **A vehicle's death** (since this ADR's vehicle-death commit): kill a
  helicopter and it comes apart where it flew, its parts flying and
  falling, the blast and the fire at the craft (they were on the ground
  under it), the blast heard; one killed without its body destroyed
  falls burning and comes apart where it strikes the ground. A tank's
  parts fly where it died and its fire burns there. A Mech's lost arm or
  leg flies off.
- **Others' shots heard** (since this ADR's shot-sounds commit; they were
  silent): near a bot, an AI Mech, a tank, a helicopter or a turret
  firing, each weapon's sound once a salvo from its muzzle, every impact
  heard where it lands, **the hits on his own Mech loud**, a missile's
  burst; his own shots' impacts on a Mech heard on the Mech (they were
  heard on the ground behind it, if at all). As in single player, past
  about 300 m nothing (the falloff), and quieter from 30 m. The console's
  `net: heard:` lines count what was asked for, a second.
- Each correction on the console now ends with the server's count of his
  inputs it repeated; a correction should come only with that count
  rising.
- Dying: the cockpit's failure, the camera on the wreck; "Press Space to
  fly again" on the message bar when the server offers it; Space seats
  him again, in the cockpit.
- The match's end on the message bar, the window closing five seconds
  later.

## Joining and leaving (group 3a, 2026-11-02)

The fleet's `net-a` lane, from the multiplayer gaps' group 3
(design notes, items 6, 7 and 8 and section
3's watcher crash). Protocol 11.

- **A real build id.** Both ends said `openmercs 0.1.0`, so a friend on
  another commit with the same protocol joined and predicted against a
  server that stepped otherwise; this ADR assumed a strict match.
  `mercs_net::BUILD` is now `openmercs 0.1.0 <commit>[-dirty]`: mercs-net's
  build script takes ten digits of the commit from `git`, with `-dirty`
  when tracked files held changes as the id was taken, and runs again when
  `HEAD` or its reflog moves (not at every edit: a build after an edit to a
  clean tree keeps the commit's id until the next commit).
  `MERCS_BUILD_ID` names it instead; with neither it says `nogit`. The
  server, the bot and the client say the one constant, and the server and
  the client print it at start (`mercs-server: build`, `net: build`). The
  id fills discovery's 32 bytes exactly with `-dirty`.
- **A default name of his own.** Without `--name` he joins as `Pilot` and
  four hex digits of his identity key's hash (`net_play::default_name`):
  the same at every join from one computer, unlike another's. A bare
  `Pilot` was refused as taken to the second person who forgot `--name`.
  Two windowed clients on one computer share the identity file, so share
  the default; each needs a `--name` there.
- **Why, in a window** (`net_notice`). A refusal, a server that cannot be
  reached, a map missing beside the archive, no welcome within 10 s, or the
  connection lost before the match's end is told in a window of its own
  that waits for Enter, Escape or its close button, as well as on the
  console. It is drawn on the CPU (`softbuffer`, the shell's Barlow face),
  so it needs no device, on the net game's one event loop (winit makes one
  a process): before the game's window opens, or after it closes. Each
  refusal says what the server refused (`RefuseReason::explain`), its
  particulars (the two builds, the taken name, the seats) and what to do;
  a lost connection reads QUIC's reason as words (`timed out`, `closed by
  peer: <why> (code N)`, `reset by peer`). The match's own end, `Esc` then
  quit and `--net-seconds` show none. Under `MERCS_WINDOW_SHOT` with
  `MERCS_RENDER_OUT` it writes `notice.png` and closes itself after 1.5 s.
- **A watcher is told, not crashed.** The server seats a client past its
  pilot slots as a watcher (pilot 0's picture, no Mech). The windowed
  client built and predicted a pilot's Mech regardless: on a full MercNet
  map the predictor asserted the slot was a pilot's, and on a scene the
  match did not assemble. The welcome now carries the match's pilot slots
  (`ServerWelcome::pilot_slots`, `watching()`); a watcher leaves with a
  notice that the match is full and that this client cannot watch yet.
  The bot predicts nothing as a watcher. **Watching itself** (a view
  without a Mech of his own) stays phase 6's.

### Seen working

A self-test of each case (`<lane-scratch>\net-a\selftest3a.sh`,
loopback only, release builds; each notice's frame is `notice.png` in the
run's `frames`):

- `taken` (server and client of `dbd46ffc`): a bot joined as `Taken`, the
  client asked for `Taken`: "The server refused to seat you", the name
  explained, "(Taken is taken)" and the `--name` advice.
- `watcher` (the same build): FRE2 with one pilot slot, a bot in it; the
  client, joining without `--name` as `Pilot 7E1B`, was welcomed as slot 1
  and showed "The match is full" (the case that asserted before).
- `dropped` (the same build): the client flew bet1scn1 and the server was
  killed 15 s in; the window closed on QUIC's idle timeout (10 s) and the
  notice said "The connection to the server was lost: the server stopped
  answering".
- **Two builds**, by accident: a client rebuilt at `f112a147` (with this
  section uncommitted) against the server of `dbd46ffc`: refused, "The
  server runs a different build of the game; both must match. (server
  openmercs 0.1.0 dbd46ffc82, client openmercs 0.1.0 f112a147a5-dirty)".

## Joining and leaving, second half (group 3b, 2026-11-02)

The fleet's `net-a` lane, from the multiplayer gaps' group 3 (item 9 and
section 3's "Direct connect pins nothing", "The server's certificate
changes on every start" and "Identity is proven and then unused"), with
the original read again for its leaver and its silent player
([netmech.md](../behavior/netmech.md), *Transport and synchronisation*,
corrected the same day: the 910 units are ticks of the 182 Hz network
clock, measured; `SS` is the leaving notice). Protocol 12.

- **A stalled pilot steps neutral, then goes silent.** The server repeated
  a late pilot's held input until QUIC's idle timeout, ten seconds of
  throttle and a held trigger. It now steps his held input for half a
  second past his last own input (`host::STALL_HOLD`, 91 ticks; ours: the
  original had no server stepping another's Mech, and on every other
  machine a quiet Mech stood at its last state), then neutral input. After
  910 ticks with no packet from him (`host::SILENT_AFTER`, the original's
  `0x10020D25`) the server sets the simulation's silent bits
  (`MissionRuntime::set_pilot_silent`, ADR 0113 section 12, which until now
  had no caller): off the radar, passed through, no target. His next input
  clears them, as the original's next `DA` did (`0x100209D6`). The
  original also took a silent Mech off the drawn world; here the server
  still sends him, standing.
- **Presence on the board** (protocol 12): each score line says whether
  its pilot is in the match (`ScoreLine::presence`: `Here`, `Silent`,
  `Gone`), sent whenever it changes. The client marks the silent pilots on
  its copy (his radar drops them, `0x1004FF76`).
- **A leaver's Mech destroyed, and everyone told.** When a pilot's
  connection goes (closed, or timed out), the server destroys his Mech with
  no attacker (`WorldView::kill`, which the kill matrix does not count, as
  the original's killer -2), unless the match's end is latched
  (`WorldView::ending_latched`, the original's `[0x100A70B0]`). Every
  client's bar says `'Name' exited the game.` (`net_play::exited`), at the
  original's priority `0x50` for its 1,810 ticks. A stalled client that
  never comes back is silent at 5 s and leaves at QUIC's 10 s, as the
  original's ANet dropped a silent player after its own timeout.
- **A leaver's slot kept for his identity** (`HostConfig::rejoin_grace`,
  60 s; `mercs-server --rejoin-grace`, 0: none). Nobody else is seated in
  it meanwhile, another identity under his name is refused, and his own
  identity rejoining takes it again with his score and his Mech as his
  leaving left it (a wreck: with regeneration he flies again by Space).
  A second connection of an identity already in the match (a client that
  crashed and started again within the idle timeout) closes the first,
  which leaves, and takes its slot. After the grace the slot is free: the
  next joiner inherits the wreck and the slot's kill matrix row (known;
since ADR 0127 the leaver's Mech stands through the grace, is destroyed
as it ends, and the next joiner has a Mech and a score of his own).
  Ours: the original had no joining after launch.
- **The server's certificate kept.** Without `--cert` the server loads or
  makes `server.cert` in the settings directory (`%APPDATA%\Mercs`, else
  `$XDG_DATA_HOME/Mercs`, else `~/.local/share/Mercs`) and prints its
  path; `--fresh-cert` makes a throwaway one.
- **Direct connect pinned on first use.** `--connect` without
  `--fingerprint` looks the address up in the client's book
  (`servers.txt` beside `identity.key`, `mercs_net::book::ServerBook`,
  which had no caller): a first connection records the certificate's
  fingerprint, a later one must match it. A mismatch
  (`transport::certificate_refused`) is told in a notice window, "The
  server's certificate has changed", with `--net-forget-certificate` to
  accept a reinstalled server.

### Seen working (group 3b)

Tests (loopback, `MERCS_PRJ`): `mercs-server/tests/leaving.rs`, three
archive tests: a bot quiet for seven seconds is stepped with its held
input for the hold and neutral after it, silent 906 ticks after the first
tick it did not cover and heard again at its next input; a leaver's Mech
destroyed with no attacker (pilot 0 `Down` the tick after), nobody
scored, the other pilot's board saying here, gone, here; a newcomer
seated past the kept slot, another key under the leaver's name refused,
the leaver's key seated in his slot again; a kept slot free after a
two-second grace. `mercs-net`: the presence round trip and a fourth
value refused; the book's pin test reads the refusal by
`certificate_refused`. Client: `exited` names who went.

A self-test of each case (`<lane-scratch>\net-a\selftest3b.sh`,
release builds, loopback only, the client's settings directory in the
run's own `appdata`):

- `stall` (`st3b-stall2`): the bot Bob quiet from 15 s to 23 s of its
  flight: the server marked him silent after 911 ticks and heard him
  again 549 ticks later; Ann's client set the copy's bits ("radar passes
  him") and cleared them; when Bob left, her bar said `'Bob' exited the
  game.` (`frames\window-4044.png`, the bottom line) and the server
  destroyed his Mech with no attacker. The radar's drop itself is not in
  a frame: Bob stood beyond the radar's 1,000 m.
- `suspend` (`st3b-suspend`): the windowed client itself suspended for
  seven seconds 15 s in: silent at 911 ticks, heard again on resuming,
  no disconnect (QUIC's idle timeout is 10 s); the client caught up with
  one correction and flew on (`frames\window-2820.png`).
- `rejoin` (`st3b-rejoin`, `--regeneration`): Ann flew 15 s and quit,
  her Mech destroyed and slot 0 kept; she joined again 3 s later with the
  same identity, was seated in slot 0 at her wreck, offered regeneration
  and seated again (`frames2\window-300.png`: "Press Space to fly
  again.", "Seated again: fly.").
- `pin` (`st3b-pin`, the server on 127.0.0.1:47150): the first connection
  pinned the kept certificate; a restarted server presented the same one
  ("the certificate is the one pinned"); a `--fresh-cert` server was
  refused in the window "The server's certificate has changed"
  (`frames3\notice.png`); `--net-forget-certificate` connected and pinned
  the new one.
