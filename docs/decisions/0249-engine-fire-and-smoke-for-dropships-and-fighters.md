# ADR 0249: Engine fire and smoke for the DropShips and the aerospace fighters, Enhanced

- Status: **Built**, 2026-12-08 (branch `fleet/wr6-fx-engines`). **Unflown.** The
  picture only: no rule, no ruleset field; every recording replays as before.
- The owner's words (flight checklist 4, 2026-12-07), under rec2scn1: "I'd like
  to add engine fire and smoke effects under the dropship's engines as they
  come into land (same goes for other scenes featuring dropships that land
  vertically or take off vertically). It can reuse our existing fire and
  smoke effects, perhaps slightly adjusted for this usecase." Under buz1scn1:
  "My comments earlier about the dropships engine fire and smoke can also
  apply to the engines of aerotech fighters that are in the air (engine fire
  and smoke trails). And the aerotech fighters on the mesa that take off one
  after the other can turn on their engines and afterburners as they each go
  to take off along the runway as well." Ordered in words: **on by default
  under Enhanced**, `MERCS_ENGINE_FX=off` the control. Classic keeps the
  original's picture.
- Related: [ADR 0243](0243-a-scripted-craft-that-lands-comes-to-rest-on-the-ground.md)
  (`RULE` 121, the DropShips that land come to rest on the ground); ADR 0239
  (dust in the ground's colour); the atmospherics (`atmospherics.rs`, a Mech's
  jump-jet flames and exhaust, change 4 of the four touches); the plume pass
  (`hardware/plumes.wgsl`).

## The craft

A census of all 108 scenes (420 s idle each, Enhanced; lane notes
`notes\wr6-fx-engines.md`, its table) found every craft that flies: 87 path
tasks and the AI actors of raw class 2 or 8 (and the class 5 helicopters).
With engines here: **path tasks** `V_BDROPE` (rec2's four, big1's, buz1's),
`V_BDROPC` (mcc1's, mcc4/mcc7's, wol1's two), `S_1CRIER` (the carrier: rec2,
dom1, dou1), `S_1STING` (buz1's six Stingrays on the mesa), `S_1CHIPE`
(sig1, lut2, lut5), `V_BAEROA` (iva2, iva4, lut4); **actors** `DROPZ`/`DROPA`
(one mesh: sig3's and sig4's pirate ship, wol1, gra2, sig1, iva3, iva5,
rev1), `AIRCRFTC`/`AIRCRFTQ` (one mesh: big1, buz1, out2, dow2, wol2),
`SHILONEA`, `CHIPPEWB`, `STINGRAB` (spa1, spa2: in space), `STUKA` (mcc5).
Left out: the helicopters (`AIRCRFTA`, class 5, and `S_1AHUEY`: rotors, no
jet), spa2's JumpShips (`V_1JMID`, `V_1MNLTH`), lut2's shot-down hull and wings
(a wreck, smoking by its cards), and everything that is not a craft.

## The engine table

`engine_fx::MODELS`: per model, its frame (a path task's node frame, whose `z`
the placement mirrors against the archive's; an actor's chassis axes), how it
flies, and each nozzle's place, way out and radius, metres. Found from the
geometry, one sheet a model with the points marked and numbered
(`imports\remake\world\world-remake-6\fx-engines\points\`):

| model | frame | build | nozzles | where |
|---|---|---|---|---|
| V_BDROPE | node | lander | 4, r 6 m, down | the four hollow pentagonal bells under its base |
| V_BDROPC | node | lander | 9, r 4-4.5 m, down | nine bells under its base (one in the middle, eight round it; its red pad `V_AFLAMC` hides them from below) |
| S_1CRIER | node | jet | 2, r 2.8 m, aft | the two hexagonal nozzles in its tail |
| DROPZ, DROPA | chassis | jet | 4, r 5 / 3.5 m, back | the rear plate's two halves (`PA1RUENG`, `PA1LUENG`), the lower pods (`PA1RLENG`, `PA1LLENG`) |
| AIRCRFTC, AIRCRFTQ | chassis | jet | 1, r 1.1 m | `AC1ENGIN`'s rear face |
| STINGRAB / S_1STING | chassis / node | jet | 2, r 1 m | `SG1ENGIN`'s rear face |
| STUKA | chassis | jet | 2, r 0.6 m | the nacelles `ST1RENGN`, `ST1LENGN` |
| SHILONEA, CHIPPEWB / S_1CHIPE | chassis / node | jet | 2, r 1-1.1 m | the fuselage's rear face |
| STINGRAY, SHILONE, CHIPPEWA (2026-12-24) | chassis | jet | as STINGRAB, SHILONEA, CHIPPEWB | the same meshes, flown by a hired aerotech pilot ([0322](0322-the-hired-fighter-answers-craft-and-flies-in-classic.md)) |
| REIVER (the same day) | chassis | jet | as CHIPPEWB | the same fuselage: the grille in its rear face |
| SLAYER (the same day) | chassis | jet | 2, r 0.65 m | the grilles in the wings' rear faces, 5.6 m out |
| THRUSH, SHOLAGAR (the same day) | chassis | jet | 2, r 0.3 / 0.35 m | the fuselage's back plate, between the fins; neither draws a nozzle |
| V_BAEROA | node | jet | 1, r 1.2 m | its rear face (its nose is `+z` in its node frame) |

## What is drawn

Read from each craft's motion alone, each step (`Client::observe_engines`):
the craft's own frame placed as it is drawn (a path task's carried transform
times its baked node; an actor's `body_point`), and the ground under its lowest
nozzle (`Support::height_below`). A held craft unseen until it moves, an
unposed task and a destroyed actor burn nothing.

- **A lander** (`V_BDROPE`, `V_BDROPC`): a flame down from each nozzle, as
  long as 4.5 nozzle radii at full and never further than the ground and 3 m;
  full lifting, from 0.6 to full coming down as it nears the ground (within
  80 m), half hovering still in the air; once it stops on the ground the
  engines die down over about two seconds (a half-second fall) and stop.
  Smoke rolls off the flames' tips (a puff every 8 ticks, 4 s), and within
  70 m of the ground dust and smoke are thrown out along it in the ground's
  colour (a puff every 8 ticks, 3.5 s), with a ring of dust every 70 ticks.
  **One light a ship**, 8 m over the ground under it, reaching a box 55 m to
  each side, warm and flickering, as strong as the engines (through the
  frame's light picker; none higher than 140 m).
- **A jet**: unlit until it first moves or is seen in the air (buz1's parked
  Stingrays); idling (0.35) as it taxis, holds or hangs still; on its take-off
  roll (15 m/s or faster on the ground) and for **8 s after** it last rolled,
  full with the **afterburner** (the flame 9 nozzle radii long against 4, a
  hot core within it); then cruising (0.8). A thin trail of smoke behind it
  (a puff every 6 ticks, 2.8 s), none while idling, none in space.

All of it is the plume pass's own kinds: the flames are `Streak`s (the jump
jets' flame), the smoke and the ground's wash `Puff`s (one billboard each,
spliced to the front of the pass), the ring a `Shock`. No shader changed.

## The levers

- `MERCS_ENGINE_FX=off` leaves it all out (Enhanced's default is on; Classic
  never draws it).
- `MERCS_ENGINE_FX_TUNE=flame=<x>,smoke=<x>,dust=<x>,light=<x>`: each a scale,
  0 to 4, 1 the committed look: the flames' length, the smoke's amount (how
  often a puff leaves), the ground's dust, the light.
- `MERCS_SELFTEST_CAMERA=<ex>,<ey>,<ez>,<tx>,<ty>,<tz>` (archive units): a
  self-test's every view from one fixed camera, so the profile's GPU rows
  time what it looks at.

## The cost

Timed on this machine (RTX 3090) with the GPU's own timers (the self-test's
profile, `MERCS_SELFTEST_PROFILE`, its GPU rows, the hold on), from one fixed
camera (`MERCS_SELFTEST_CAMERA`, the chase view), as the launcher flies each
scene, the effect on and off (`MERCS_ENGINE_FX=off`); 1,500 frames (rec2scn1's
first 25 s: four DropShips coming down, the first landing at 20 s) and 2,700
(buz1scn1's first 45 s: the first Stingray taxiing, rolling, lifting off).
The frame span's mean, ms, on / off:

| run | plumes at half resolution (Dynamic, the default) | at full resolution (`MERCS_PLUMES_HALF=off`) |
|---|---|---|
| rec2scn1, 500 m off (one ship landing in view, one overhead) | 1.201 / 1.123 | 1.109 / 1.108 |
| buz1scn1, beside the runway | 0.894 / 0.888 | 0.931 / 0.946 |
| rec2scn1, 120 m from a ship landing, 9 m up (the seat's view) | | 1.028 / 0.934 (the plume row 0.027, p95 0.118) |

The row "world: plumes and trails" reads 0.003 to 0.010 ms on and off alike:
on Vulkan the timestamps fall at the bottom of the pipe, so the plumes' work
overlaps the draws before it and is charged to them ("world: relief ground"
0.517 against 0.471 in rec2's first pair). The frame span is the measure: the
effect costs under 0.1 ms here (0.094 ms at its worst, from beside a landing ship), and the frame-to-frame noise between two runs
of the same flight is as large. Inside the 0.5 ms the brief allows for four
ships landing; nothing was cut. Not timed on the GTX 960 or the M2 Mac (the
floor): the blended area is what costs there, a lander's smoke and wash at most
about 170 puffs a ship alive (a puff every 8 ticks each, living 3.5 to 4 s),
a jet's trail about 85, and every flame a 16-puff streak.

The self-test's fingerprints are the same with the effect on and off (rec2scn1
`0x85abcca33489250a`, buz1scn1 `0xd771e95d865523e7`), and the 11 replays and
the soak (`0x59a0704d2ca632d2`) are unchanged.

## Seen

Stills from the shading-review probe as the launcher flies each scene, row one
the flown build `wr5-1-1ecd2d34`, row two this branch
(`imports
emake\world\world-remake-6\fx-engines\sheets\`): rec2scn1 from
a seat 120 m from a ship (at 30 m, touchdown, 2.6 s after) and from 285 m, and
a dozen frames of that landing; sig3scn1's pirate ship from behind and from
low beside it; buz1scn1's second Stingray parked, taxiing, rolling, lifting
off, climbing; mcc1scn1's DropShip on the ground and lifting. The weak parts:
the ground's wash is darker than the remade ground round it (it takes the floor
image's mean); the light under a ship does not show in daylight; the jets'
smoke trails are faint; the flames light only as a craft moves.

## What is not done

- The engines spool up only once the craft moves: a DropShip on the ground
  lights as it lifts, not before (the simulation says nothing of an engine
  start).
- The dust takes the floor image's mean (`Debris::soil`, recoloured by the
  dressing on grassland), not a remade sheet's own colour as ADR 0239's shot
  dust does.
- The helicopters, the JumpShips and the static DropShips are left out.
- Not timed on the GTX 960 or the M2 Mac.

## Amendment, 2026-12-08: more smoke under a DropShip near the ground

The owner flew rec2scn1, buz1scn1 and mcc1scn1 on `wr6-1-b469ecce` (checklist
5): the DropShips' engines "Excellent", the fighters "Excellent", mcc1's
lift-off "Very good", and of the look as a whole "Looking great, could maybe
use a bit more smoke for the dropships when they're closer to the ground or
just starting to take off. Otherwise excellent." Only that grows; flames,
fighters, a ship at height, the dust, the light and the trails stay as flown.
The picture only (no rule): the simulation is not read differently or written.

**How the smoke was decided.** A lander's exhaust puff left every 8 ticks from a
random nozzle, 4 s, across 1.6 to 6 nozzle radii, cover 0.35, at any height
while the engines burned; the wash (the ground's colour, smoke and dust) every 8
ticks within 70 m of the ground, 3.5 s, its strength rising linearly as the ship
came down. Nothing grey was thrown along the ground, and the ground's thin,
brown wash was the only smoke seen low down: gone about 3 s after touchdown,
no more than a quarter of a ship's height, none at all above about 40 m
(rec2scn1's landing seen from 120 m, mcc1scn1's lift-off from 250 m).

**The function.** `engine_fx::ground_grow(over, level, ground)`: a smooth step of the
lowest nozzle's height over the ground, 1 within `GROUND_FULL` (10 m) falling to
0 at `GROUND_FADE` (60 m), times the engines' level (up to 1) times the tune's
`ground`. 60 m is where today's smoke already reads: the wash's own strength is
under 0.15 there and rises to 0.5 only by 35 m, and the exhaust's puffs have
cleared the ship's base. At `g` = 1 the exhaust's puffs are 60 % wider at their
end (30 % at their start), live 60 % longer (6.4 s) and cover 50 % more (the
cover capped at 0.9); and a grey smoke is thrown out along the ground from the
nozzles (a new `Look::Billow`: a chance of `g` every 4 ticks, so about 45 a
second at most, 5 s, 14 to 52 m across, thrown 16 to 30 m/s with a 1.4 s drag
and rising 3 m/s). Fading is by chance and by size, never by a switch, so
nothing pops with height. Above 60 m every puff is the flown puff exactly, and
a lander at rest on the ground (engines out) spawns nothing, as before. Jets,
flames, dust, rings and lights are untouched.

**The key.** `MERCS_ENGINE_FX_TUNE=ground=<x>` (0 to 4, default 1; the load
log's line says it). `ground=0` is the flown build's smoke exactly; every
other key means what it meant.

**Proof the rest is unchanged.** One test
(`a_landers_smoke_grows_near_the_ground_and_fades_to_the_flown_amount`): at 1 m
`ground=1` has billows and grown puffs, `ground=0` has none and only flown
puffs, `ground=2` has more than `ground=1`, halfway up fewer, and above 60 m the
held puffs of `ground=1` and `ground=0` are equal as a whole (positions,
velocities, looks). The self-test's fingerprint for rec2scn1 is
`0x85abcca33489250a` flown, at `ground=0` and at the default; the 11 replays
matched every checkpoint and the soak is `0x59a0704d2ca632d2`.

**Cost** (RTX 3090, the GPU's timers, rec2scn1's first 25 s from the fixed camera
120 m from the landing ship, plumes at full resolution), frame span mean:
flown 1.062 ms, `ground=0` 1.045, default 1.071 (p95 1.95, 1.98, 2.02); the
plumes row 0.026, 0.026, 0.050 ms. The same at the default half-resolution
plumes: 1.028 flown, 1.064 default; two more runs of each at full resolution:
1.028 flown, 1.050 default; `ground=2` 1.073 (the plumes row 0.063). The self-test's
fingerprint is `0x85abcca33489250a` in all eight runs. The smoke is alpha: by
the rates above (an estimate, not counted in the run) a ship's puffs alive at the
very bottom go from about 170 to about 400 at most (exhaust 22.6 a second living
6.4 s, wash 79, billows up to 45 a second living 5 s), the billows the widest (up
to 52 m), so the overdraw about doubles round a ship's base and is the flown one
elsewhere. Not timed on the GTX 960 or the M2 Mac.

**Seen.** Stills (the shading-review probe as the launcher flies the scene, the
owner's checklist-5 launch environment), row one `wr6-1-b469ecce`, row two this
build at the default, row three `ground=2`: rec2scn1's landing from a seat 120 m
off and from 285 m, mcc1scn1's lift-off from 250 m
(`imports\remake\world\world-remake-7\smokefx\sheets\`). At the default the
base gains a grey haze that lingers after touchdown and a denser bank along the
ground, plainly from the seat and the lift-off, faint from 285 m; `ground=2` is
clearly more. None hid the ship from the seat, none showed through the ground,
none popped with height at the frames' spacing. The weak parts of the first
build stay and are the checklist's: the dust darker than the remade ground, no
light under a ship in daylight, faint jet trails, engines dark until a craft
moves.

## Amendment, 2026-12-17: only a craft the world draws burns, and a destroyed one stops at the event (Batch 5, item 26)

**The report.** A tester on Rebel Evac (`mcc4scn1`; `mcc7scn1` places the same
craft): a DropShip's engine flames played from an empty place, and went on in
the air after it was destroyed (his still: flame plumes over a rooftop, no
ship, a debris burst in the sky).

**Measured first** (`MERCS_ENGINE_FX_TRACE=1`, a line from the client's step
each second and on any change; the table and its runs are the lane's
`26a-craft.md`). The flames see one craft on each scene, `MCC4ARE4` #1
(`V_BDROPC`), and no actor. It waits 63 m over the support, unseen (G12), for
72,800 ticks; first moves at tick 72,802, its flames lighting on that tick
and not before; lifts to 1,945.8 m by 424 s and hangs there burning at the
hover's half. **Destroyed** (a self-test lever, below), its task stops where
it was and the world hides it, but the flames asked only whether the task was
unposed or held unseen: they burned on at the hover's half where it died, to
the end of the mission (stills: nine flames in the empty sky among the
wreck's pieces, the tester's picture). It never lands; the hold is in the air,
so it stays unseen until it moves (the plan's default).

**The rule.** `Client::observe_engines` hands the flames a craft only where the
world draws it, by the same questions the drawing asks: a path task's object
neither `held_craft::hidden` (unposed, or a held craft not yet moving: the
three pictures of a carried object now ask this one function) nor
`held_craft::destroyed` (a static on it carries the destruction bit, as the
runtime's `step_path_tasks` and the sound tasks ask), and an actor neither
destroyed nor hidden in spa2's cages (`cages::hides_actor`, as the world's
actor loop skips it; no actor with engines is caged in the corpus). A craft
destroyed is handed over as dead: `EngineFx::observe` lets it go on that step
(no flame, light, wash or new smoke; the puffs already thrown clear within
seconds) and **latches** it, so it is never seen again whatever its wreck does
after. Presentation only: nothing is written to the simulation, so no
recording moves; Classic draws none of it.

**Levers.** `MERCS_ENGINE_FX_TRACE=1`, the trace. `MERCS_SELFTEST_DESTROY_TASK=
<task>@<second>,...`: under `--selftest`, the object path task `<task>`
carries destroyed at that second of the run's frames
(`destroy_static_for_review`, as a hit that takes its last hit point), for a
still of a craft's death; nothing in a flight reads it.

**Tests.** `engine_fx::tests::rebel_evacs_dropship_burns_only_while_it_is_drawn`
(archive, ignored): on both scenes, no flame while held, nine flames and one
light lifting (the control), none from the step it is destroyed and for
30 s after; it failed before the rule ("mcc4scn1: no flame from the step it
died"). `a_dead_craft_stops_burning_on_its_step_and_stays_out`: the latch,
with a second craft burning on beside it.
