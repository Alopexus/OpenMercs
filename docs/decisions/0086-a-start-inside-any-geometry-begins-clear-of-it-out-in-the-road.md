# ADR 0086: A start inside any geometry begins clear of it; a start beside a building stands out in the road; an AI jump is kept from a gap it cannot turn in

- Status: **Built**, 2026-10-22, wave 5's R12; unflown. The number is a
  placeholder until integration, as is `RULE` version 60 (appended after
  D9's 59; 58, G13's placeholder, appends nothing). **Both
  presets** (a correction), the owner's words below.
- The owner's answers to stage 10 (earlier test records,
  recorded in design review notes, "2026-10-22"): Q4, "Noticed an
  issue on sig3, the player actually spawns inside authored terrain
  geometry. We'll want to fix that."; in the session, "I checked sig3
  briefly in classic and it has the same spawn geometry issue as enhanced",
  and asked "Classic too?", "Yes, classic too."; Q15, "the bet3 panther
  does still seem to wedge itself between two close buildings though, lets
  perhaps place it out on a main road."
- Builds on [ADR 0080](0080-a-start-inside-a-building-beside-it-and-classics-clear-side.md)
  (R11: a start inside a building's box beside it, `RULE` 54) and
  [ADR 0067](0067-spawns-set-on-their-ground.md) (G10: the first step's
  settle), and reads the support's facing rule of
  [ADR 0079](0079-a-destroyed-static-is-gone-and-a-polygon-is-stood-on-from-above.md)
  (W15).

## 1. sig3's start, measured

**Where it is.** `sig3scn1` places the player at (-240.0, 0.0, -2100.0) m,
heading 180 (south), in both presets. That point lies inside the placement
`SIG3ARE1` key 5, `POLY` `TL1WHAMO`: a closed hill of 92 polygons, its box
x -635.1 to -48.0 m, z -2415.9 to -1731.5 m, 26.0 m tall, with a base that
faces down. From the point his swept query starts at (the position lifted
by the Catapult's clearance, 5.5 m) **every ray meets the hill's faces from
behind**: straight up face 65 at 7.6 m (normal -0.58, 0.64, -0.50, a slope
falling to the south-west), the eight level rays at 6.4 m (south-west) to
240 m (south-east), straight down its base. So the hill's surface stands
**13.1 m over his feet**, more than the support's band (ten metres): the
support has no candidate in band and stands him on the floor plane, inside
the hill (his flights' logs: "the player stands on the floor plane"). The
swept query meets a face only from the side it faces, so he walks out
through the faces he is behind; a few metres on, the slope comes within
the band and the support lifts him onto it ("the player's ground is 999, a
placed surface at 999" at tick 1,459 and 1,319 in his two Enhanced
flights), and he walks down it. The archive test
`start_inside::sig3s_start_measured` prints all of this; walking ahead from
the start it rises to 9.7 m at 4.4 m and drops back to the floor further
on, as the slope falls away. Classic's flight (the ground relief off) and
Enhanced's (relief on, the floor plane at the start) stand on the same
archive geometry; his flights' recordings name no remade sheet
(`MERCS_WORLD_ASSETS=original`). The remade `TL1WHAMO`
(`l12/lods-sig2-20261021`) replaces this hill's collision only under
`MERCS_WORLD_ASSETS=remade` with the relief on: there (a self-test in his
Enhanced environment with the remade ground, its run log) its surface,
which lies on the original's or under it, stands **10.1 m** over his feet,
still beyond the band, and he stands on the floor plane inside it as
before. The rule below reads whatever polygons the flight collides with:
over the remade hill it moves him 1.0 m, onto its slope at 9.95 m.

**What the original does, both builds.** The mission loader (16-bit
`0x100465AE`) places every group, the player's included, through
`0x10040733` (its one call, `0x10046DAB`), which reads objective 0's
navigation marker and calls `0x1002A44B`; that writes the marker's
`X, Y, Z` and heading through `0x1002A57C`, `0x1005A79B`, `0x1005AACC` and
`0x1005AF3D`, whose own callees are matrix and grid bookkeeping
(`0x10048C94` re-cells the node), never the support query (`0x100186B1`)
or the swept query (`0x10018CEC`). 8-bit: `0x10033437` calls `0x1002E5C0`
(`0x10033AFA`) into `0x1001DFE0`, whose callees `0x1001E0E0`,
`0x10043610`, `0x100438A0`, `0x10043BD0` likewise test nothing. The support
band is ten metres in both (`mercs_sim::support`). **So the original starts
him inside the hill too**, on Titanium's archive. **The 1997 8-bit
archive does not**: its marker for the same start stands at (0, 0,
-2015) m, 255 m east of Titanium's, outside the same `TL1WHAMO` (identical
there), 0.5 m under `TL1SIGCB`'s surface, which lifts him to 6.3 m on his
first update. Titanium moved the marker into the hill, as it raised gra1's
markers (ADR 0067). A correction, then, in both presets.

## 2. The census: every start inside geometry

The archive test `start_inside::every_start_inside_geometry_is_found_and_moved_clear`
(all 108 `STAR` scenes, assembled as the client does, the relief off) names
every ground actor and player that starts inside a building's box (R11's
test) or **under a polygon surface it is behind, more than the support's
band over its feet** (the lowest face straight over its swept query's start
faces up, by the support's own facing test), so the support would never
lift it out, **and is not in a hollow it can stand in** (section 6).
**12 in 9 scenes**: R11's five boxes and seven under a surface (gra3's two,
first counted here, stand inside the shipwreck as authored: section 6).

| scene | actor | in (`POLY`) | depth | as authored, 30 s idle |
| --- | --- | --- | --- | --- |
| sig3scn1 | the player | `TL1WHAMO`, a hill | 13.1 m | stays inside |
| dom1scn1 | 2 Unknown Mech (Jenner) | `TLAMTNAB`, a mountain | 45.7 m | out at tick 2,379 |
| dom1scn1 | 3 Unknown Mech (Phantom) | `TLAMTNAB` | 49.4 m | stays inside |
| out1scn1 | 1 GB Man O War | `TLAMTNJA` | 13.6 m | stays inside |
| out3scn1 | 6 GB Kodiak | `TLAMTNEA` | 12.4 m | stays inside |
| out3scn1 | 8 GB Dasher | `TLAMTNEA` | 27.5 m | stays inside |
| tra1scn1 | 1 RoughRider Thug | `TLADUNM` | 17.1 m | out at tick 3,869 |

Depth is the surface's height over the feet. Ten more starts lie under a
surface **within** the band (tra1-4's players at 9.2 m, Dead-Eye at 8.2 m,
sig3's and sig4's pirate Flashman at 6.3 m): the support lifts each onto it
on the first update, in both builds and here, and they are left alone. The
1997 8-bit archive (`MERCS_PRJ` pointed at it) has the same starts under
the same surfaces in dom1, gra3, out1, out3 and tra1, and not sig3's. A
first census by rays per collider also counted spa3's cave, which lies
inside the ice slab `T_1IBTRE` (the cave's own ceiling, met first, faces
down into it: the rule's lowest face over the point is not fooled), and
spa3's actor 3, a "Boom" (`DUMBFUCK`): **a scripted nuke's invisible
anchor**, authored in the ice where its nuke goes off; it is never moved.

## 3. Decision: clear of it, on its ground

`mercs_sim::spawn_clear::SpawnClear::{Buildings, Geometry}`,
`Rules::spawn_clear`, **Geometry in both columns**. It acts with R11's
`SpawnPlacement::Beside` (both columns), on the first step, in G10's settle
block, before the settle:

- **A start under a surface** is put at the nearest spot clear of every
  collider (rings round its start every metre out to 300 m, every five
  degrees, R11's search), **on the ground the support holds it on there**
  (the settle's surface from its authored height, then up the band while a
  surface lies within it), **facing as authored**. Clear means R11's test
  (no box round its body within its radius and a metre, no other actor in
  reach) and no upward face over its swept query's start. sig3's player:
  **3.0 m to (-241.3, 9.9, -2102.7) m**, on `TL1WHAMO`'s slope 9.9 m up,
  facing south, down it. dom1's two: 50 and 80 m, onto the mountain's foot
  (9.5 and 8.2 m up); out1's Man O
  War 11 m, out3's Kodiak 5 m and Dasher 56 m, tra1's Thug 27 m (each 9.6 to
  10 m up the slope it was under). In 30 s none is inside anything; nobody
  else moves.
- **A start in a box** (section 4).

`SpawnClear::Buildings` is R11's rule alone: every recording made before
version 60, and `MERCS_SPAWN_PLACEMENT=beside`. `MERCS_SPAWN_PLACEMENT=authored`
still starts every actor where its marker puts it.

## 4. bet3's Rebel Panther: out in the road

**Why it wedged** (his flight `wave5-stage10-e-bet3scn1-20261022-173238`
replayed through R10's instrument, 215 of 215 checkpoints matched; the
Panther traced per tick; a plan in `r12/measure-1/bet3-map-1.png`): R11's
spot is (67.0, 94.5) m, 6.1 m off the north face of its building
(`BET2ARE4` #29) on bet3's main east-west road, 63.5 m wide to the next
building north (#149); the road is open east and west. **The start is not
where it wedges.** It stands there until 72 s, walks east along the road,
jumps at 83 s toward its target to the south-east, meets the side of
building #30 (90 m tall) 21.9 m up at 87.8 s, drops into the **12.1 m
alley between #32 and #30** (its own width 10.2 m) and presses there at
full throttle from 88 to 101 s (contacts every second, 0.4 m/s), until it
jumps out at 104 s and is destroyed at 110 s.

**The rule** (the brief's "a start beside a building needs room to drive
away"): a start leaving a box goes by R11's nearest face, straight out
**into the middle of the room in front of it**: half the run to the next
box that stands round its body in a strip its own width
(`spawn_clear::room_ahead`), no nearer the face than R11's radius and a
metre, no further than **30 m** (`ROAD_MIDDLE_LIMIT`, half of bet3's main
road; an open face keeps a road's half-width), and back toward the face a
metre at a time while something stands there. bet3's Panther: **(67.0,
118.4) m**, 23.9 m further out than R11's, the middle of the main road,
facing north as authored.

**Its reach over R11's census** (every start it moves): bet2's Rebel
Jenner 18.4 -> 31.9 m from its start (13.5 m further out from the same
face), bet3's Panther 17.5 -> 41.4 m, bet4's Armored Scout 30.6 -> 44.6 m
(to (374.0, -170.6) m), bet4's SRM Carrier 12.6 -> 36.6 m (to (459.0,
-77.6) m), bet5's Panther 17.5 -> 37.4 m (to (67.0, 114.4) m: 4 m short of
the middle, which is not clear in bet5). Each leaves by the same face as
under R11's rule; none starts or stands inside anything in 30 s.

**What it changes in his flight** (the same replay with the new start, a
trial: the checkpoints part on tick 181, as they must): the Panther jumps
along the road at 75 s and lands on it, fights along the road's south side
(44 box contact ticks against #32's and #30's north faces) and never enters
the alley (0 ticks there, 3,255 as flown); it is still standing when his
flight ends (it died at 110 s as flown). One trial, after the replay parted: the jump that dropped it into
the alley is the AI's, not the start's, and may still land another actor
in a gap (questions for the owner).

## 5. Plumbing

`RULE` version 60 (a placeholder), **one byte**: `Rules::spawn_clear`
(`SpawnClear::{Buildings, Geometry}`), **Geometry in both columns**, so no
preset differs by it and a career saved before keeps its preset; a
recording made before decodes Buildings and replays as flown (the 11
standard flights and his stage 10 flights). The lever is
`MERCS_SPAWN_PLACEMENT`: `beside` R11's rule alone, `clear` (or `on`) this
one, `authored` the original's start. The places version 60 touches:
`mercs-campaign` `ruleset.rs` (the enum, the field, both columns, a test)
and `save.rs` (`RULESET_VERSION` and its doc, `write_ruleset`'s byte,
`decode_ruleset`'s `version < 60`, `read_ruleset_as_stored`'s default, read
and both `Rules` builds, the import, `appended_since`'s `60 => 1` after
D9's `58 => 0` and `59 => 1`, the legacy pop's first pop (before D9's),
the 30 rest-as-recorded restores, D9's version test's restore and its
no-value offset `appended_since(59)`, the two as-flown closures, the
footing's `after` (`60.. => 24`, `59 => 23`), `FIXTURE_FINGERPRINT`
`0xabba_f72d_e89d_da4c`, the version's own test, which cuts to 59 and keeps D9's
byte); `mercs-shell`
`ruleset.rs` (`Overrides`); the client's `campaign.rs` (`FlightRules`, the
lever's words, `flight_rules_over`, 33 strip counts and mesa offsets +1, a
test), `preset_restart.rs`, `standard_run.rs` (two literals), `runlog.rs`
(the start lines) and `main.rs` (the runtime's field and the load-log
line); `mercs-sim` `mission_runtime.rs` (the field, the call in `step`),
`spawn_clear.rs`.

`RULE` version 62 (a placeholder, appended after G13's 61),
**one byte**, `Rules::jump_landing` (`JumpLanding::{Anywhere, Open}`,
**Open in both columns**), after 61's, in the same places: the byte last
in `write_ruleset` and popped first by the legacy pop, before G13's;
`appended_since`'s `62 => 1`; the footing's `62.. => 26`, `61 => 25`,
`60 => 24`; a restore after each of 61's, and in G13's own version test,
whose third-value offset is now `appended_since(61)`; version 60's test's
no-value offset `appended_since(60)`; its own test cutting by
`appended_since(61)`, its byte last; `FIXTURE_FINGERPRINT`
`0x9f56_71dd_414f_d50f`; the client's 35 strip counts and mesa offsets +1
(`... and 62's one`), G13's lever test cutting 2, and its lever
`MERCS_AI_JUMP=anywhere|open`; `main.rs`'s `AI jump landing:` line;
`mercs-sim` `jump_landing.rs` and `mission_runtime.rs`'s field and one
call in `set_jump_direction`.

## 6. A hollow it can stand in is not solid ground (the follow-up)

The owner on gra3's DL Centurion and Crab, which the first rule moved
110 and 101 m out of `TL1WREKB`: "They are meant to be inside the
shipwreck there, yes." (design review notes, "R12's questions").
What the rays and the support find (`start_inside::sig3s_start_measured`
with `MERCS_R12_SLOT`): at the Centurion's start (387.0, 0.0, -80.0) m the
lowest face over it is the hull's top 220-222 m up (normal `y` 0.97), the
support has nothing under it but the floor plane it stands on, and the
eight level rays meet the hull's sides from behind 103 to 217 m off, every
one a wall: normal `y` -0.63 to 0.02, leaning out over the floor. At every
other start under a surface the faces round it are the ground's own
slopes: sig3's hill 0.64 to 0.82, dom1's mountain 0.59 to 0.98, out1's
0.81 to 0.98, out3's 0.57 to 0.99, tra1's 0.94 to 0.98, the nearest 6 to
97 m off. **The rule** (`spawn_clear::in_a_hollow`): a start under a
surface is in a hollow, and left where it is, when the surface over it
stands more than twice its height over its feet and every face the level
rays meet is a wall (normal `y` under 0.25, `WALL_NORMAL_Y`, steeper than
about 75 degrees) further off than its radius and a metre. gra3's two are;
the other seven are not. Idle 60 s the two stand where authored at 0.0 m,
never lifted (`start_inside::gra3s_two_stand_and_walk_inside_the_wreck`);
the player's Mech put at the Crab's spot walks 233 m west inside the hull
on its floor (0.0 to 8.3 m, over a step), staying inside it; put at the
Centurion's it meets the Centurion itself, which stands there. In the
1997 8-bit archive the player starts at the Centurion's spot, inside the
wreck, and the Crab beside it.

## 7. gra3's DL Flashman stands where it was authored

The owner, then: "if the flashman on gra3 is supposed to be on top of the
ship, that's also fine, lets just make sure of it". **Its placement**
(`start_inside::a_scene_s_starts_listed`, both archives): group 1, the
three `gra3ens1` members (the player's group 0's record 1, "Clear the ship
of Enemies", binds all three as targets), is placed at marker 1, (387.0,
0.0, -80.0) m, in the `spread` formation, whose slots are (0, 0) heading
270, (50 m, 0) heading 270, **(600 m, 0) heading 90**, (0, 50 m) and
(100 m, 0). The Flashman is its third member, slot 2: **(987.0, 0.0, -80.0)
m facing east, on the open floor 340 m east of the hull's box** (x 20.3 to
646.7 m), in Titanium's archive and the 8-bit one alike (marker, formation
and slot the same). Both builds' placement writes that point (section 1);
nothing over it (the support from 300 m up finds the floor). Here it stands
there at tick 1 in both presets and under every rule (no start rule
touches it), and walks west toward the ship in its first 30 s ((781.4, 0.0,
-74.3) m as authored). **Neither inside the ship nor on top of it: where
its authors' formation puts it, so nothing changes.** The 600 m slot is
the one outlier in `spread`'s five (the others 0 to 100 m), which may be an
authoring slip for 60 m; both builds read it as it is.

**Corrected by R14** ([ADR 0091](0091-every-formation-member-at-its-authored-side-and-heading.md),
`RULE` version 64, placeholders): the point above is this project's
misread, not both builds'. The marker's heading is 180 in both archives;
both builds turn the 600 m slot by it in the archive's frame, so the
Flashman stands 600 m **west** of the Centurion, at (-213.0, 0.0, -80.0) m
in this project's frame, **inside `TL1WREKA`, the wreck's other half**,
facing east toward its open end (and the Crab at (337.0, 0.0, -80.0) m,
still inside `TL1WREKB`). It stands there in both presets; the runtime's
start test leaves it, every face round it met from its front (the roof
faces down into the hull), so section 6's hollow rule is never asked.

## 8. An AI jump kept from a gap it cannot turn in (the follow-up)

The owner on R12's first question (should the AI's jumps also be kept from
landing in a gap narrower than it can turn in): "Yes, I think that makes
sense also." **The landing choice**: there is none. Manoeuvre 4 burns the
jets straight up; manoeuvre 5 latches the forward or backward jet toward
its target (`0x10064D0F`) every tick it flies, manoeuvre 9 and 11 theirs,
and the movement update pushes the actor that way; nothing asks where that
ends. bet3's Panther (section 4) went up under 4 at 83 s, jetted forward
under 5 at 87 s at 29 m/s into building #30's side 21.9 m up and dropped at
its foot into the 12.1 m alley.

**How often over the corpus** (`start_inside::every_ai_jump_s_landing`: 108
scenes idle three minutes, every AI flight from leaving its support to
standing again): **76 jumps; none lands in a corridor narrower than its
turn width** (twice its radius and a metre each side); three meet a box's
side in the air (bet5's Panther twice 2 m up, rec2's Quickdraw 48 m up),
none landing narrow. So the case is the owner's fight, not an idle one.

**The rule** (`mercs_sim::jump_landing`, `Rules::jump_landing`, **Open in
both columns**, `RULE` version 62, a placeholder): before an AI actor's
directional jet is latched, its flight is forecast by its own movement
update for up to three seconds (`landing_point`) under that jet, under no
jet and under the opposite one: where its body runs into a building's face
it drops at its foot, else where it touches down (or where it is at three
seconds). Where the arm's jet would bring it down in a corridor narrower
than its turn width (at its centre or a radius to either side), it
latches no directional jet if that brings it down clear, else the opposite
one if that does, else the arm's own. **Its reach**: over the corpus' 76
jumps, none (the census is identical with the rule on). **The control**,
his bet3 flight replayed through R10's instrument with the rule alone
(`MERCS_R10_JUMP=open`, a trial; the replay parts at tick 15,747, where the
rule first refuses the jet), traced per tick: from 86.5 s the forward jet
is refused (its forecast came down in the alley, the straight-up one in the
road), but the Panther drifts on at 6 m/s with its jets burning straight
up, and at 88.8 s the forward jet's forecast comes down on #30's corner at
the alley's mouth, which reads clear: it latches it and falls into the
alley, **1,795 ticks there against 3,255 as flown** (pressing 92 to 99 s
against 88 to 101 s). With the road start as well (both rules, as both
presets ship them) it never enters the alley (0 ticks). **So the rule
alone narrows the case but does not close it**: a landing forecast at a
building's corner is read as clear, and the drift under a refused jet is
not steered. `JumpLanding::Anywhere` is both builds': every recording made
before version 62 and `MERCS_AI_JUMP=anywhere`.

**Amended by [ADR 0093](0093-a-cheap-jump-test-and-bet2s-tank-on-its-way.md)**
(R15, `RULE` 66, placeholders; the owner: "A cheaper version is
preferable."): both columns now read each jet's landing off a straight line
instead of stepping its flight (`JumpLanding::Probed`). The forecast stays
for every recording made at 62 to 65 and `MERCS_AI_JUMP=exact`; over the
corpus and his stage 11 bet3 flights the two latch the same jets, and at
#30's corner in his stage 10 flight the probe holds the Panther straight up
(217 ticks on its feet in a gap it cannot turn in, against the forecast's
1,267).

## 9. bet3's Panther is an enemy

G13's reading, checked here: bet3's (and bet5's) Rebel Panther is group 1,
allegiance 1 (opposing), and the player's group 0's record 2 (key
`bet3ens1`, `bet5ens1` on bet5) binds it as a target to destroy; R11's
ADR 0080 called it the player's ally (corrected there). The road start is
a rule of geometry, so its side changes nothing about it.

## Consequences

- sig3's player starts on the hill's slope, 10 m up, facing down it, in
  both presets, instead of inside the hill; seven AI actors elsewhere
  start clear of the mountains and hills they were authored inside; gra3's
  DL Centurion and Crab stay inside the shipwreck, as authored.
- An AI jump's jet is not latched where its forecast brings it down in a
  gap it cannot turn in; over the corpus' opening three minutes no jump
  does, so only fights like bet3's in the owner's flight change, and that
  one only in part (section 8).
- bet2-bet5's starts inside buildings stand out in their roads, 13 to 24 m
  further from their buildings than R11's.
- The soak's fingerprint does not move (its scene, lut4, has no start
  inside anything, and the runtime's default is R11's rule).

## Verification

`mercs_sim` unit tests (`mission_runtime/spawn_clear_tests.rs`: a start
deep under a roof found and moved clear under Geometry alone; one within
the band left to the support; a start in a building out in the road, and in
a street's middle); `mercs_campaign`'s version and column tests; the
client's lever test; the archive tests `start_inside` (the census, sig3's
measurement, bet3's Panther) and R11's `spawn_beside` (unchanged); R10's
replay instrument with `MERCS_R10_PLACEMENT=clear` (a trial); frames of
sig3's and bet3's starts on the share (`imports/remake/world/r12/`).
