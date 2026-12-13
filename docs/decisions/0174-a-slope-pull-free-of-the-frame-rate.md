# ADR 0174: a slope pull free of the frame rate

- Amended 2026-11-07 (round eleven's wreck-slope): *The wreck test*, the
  archive's one new failure under the rule traced to the fight's course,
  not the rule; the test pinned level and given a pulled half.
- Status: **Accepted**, 2026-11-07 (round eleven's slope-pull): **both
  presets, `RULE` version 99**. Asked "Enhanced only, or Classic too?" (the
  proposal recommended Enhanced only), the owner answered: "Yes for both
  Enhanced and Classic." Proposed the same day (round ten's slope-term).
  *How it is built* below says what the drive does and where; *Measured,
  built* what it did.
- The owner's word (round nine's answers): "I think we might actually want
  to infer what the math should be based on the 16-bit build behaviour then
  work out what a sensible modernization of that should be that isn't tied
  to the frame rate. We'll likely want to have it."

## Context

Both builds of the original slow a Mech going uphill and speed it up going
down. `docs/behavior/mech-movement.md`, *The slope term, derived*, gives the
arithmetic with its addresses. In short:

- **The 16-bit build** adds `g * s / n` to the signed speed once a frame.
  `g` is the map's gravity in units a tick a tick. `s` is
  `heading_z * n_z + n_x`, read from the face's unit normal, and the term acts
  only past `|s| > 0.125`, or past `PLNT +0x34` where that is positive.
  `n` is the frame's whole ticks. Each frame the signed-speed ramp takes
  back `n / 90.5` of the gap to the command, so the drive settles at
  `T + g s (90.5 - n) / n^2`. That offset depends on the frame rate by
  `1/n^2`: 28% of a half-throttle Catapult's speed at 20 degrees at one tick a
  frame, 3% at three, under 1% on period hardware.
- **The 8-bit build** multiplies by `n` through its 16.16 fixed-point
  multiply, which reads the whole count `n` as `n / 65536`. So the term
  rounds to zero at every playable frame rate.
- **This project** carries neither, so Classic matches the 8-bit build and
  the owner's memories of the game.

A term that is an acceleration times `n` is what the 8-bit build writes.
A term divided by `n` has no physical reading. At one tick a frame the two
agree, and they then say one thing: gravity's pull along the slope, `g * s`
each tick, fought by the drive's half-second ramp. The simulation steps one
tick at a time, so that law needs no frame rate at all.

## Decision

**The law.** Each tick, wherever the drive runs (on the ground, not under
thrust), the drive's commanded speed after its dead zone becomes

```text
s       = forward_x * n_x + forward_z * n_z      ; the full heading slope
pull    = g * s            if |s| > limit, else 0
command = T + pull * 90.5  kept on T's side of zero; T = 0 stays 0
```

The drive then carries the velocity to that command with its own 90.5-tick
response, as it carries any command. This is the per-tick law
`v += (T - v) / 90.5 + g s` written as a target, so it settles on the command
exactly, 63% of the way in half a second and 95% in 1.5 s. At gravity one the
offset is `2.68 * s` units a tick: 0.47 at 10 degrees, 0.92 at 20, 1.34 at
30. It is the same for every chassis and every throttle, so a light Mech loses
a smaller share of its speed than an assault Mech. It equals the 16-bit build
at one tick a frame, except that the 16-bit drive reads the speed one tick's
pull earlier (`T + g s * 89.5`, 1.1% less offset).

**The limit stays the original's.** `|s|` strictly past 0.125 (7.18
degrees), with the planet's `+0x34` replacing it where positive (only
`SPA1PLT1`, 0.1). The step at the limit is a 0.34 unit-a-tick shift of the
target (3.2 HUD kph), and the drive spreads it over half a second. A smooth
start (pulling by `|s| - limit`) would remove the step, but it would cut the
pull by 37% at 20 degrees. It is left as an option for the owner and not
proposed.

**The heading's `x` is fixed.** The 16-bit build's `heading_z * n_z + n_x`
is a slip: the 8-bit build forms the full product, and the 16-bit drive
earlier in the same update multiplies by the heading's `x` (`+0xBC`,
`0x100389C7`). Kept, it slows a Mech walking down a face that falls along world `x`, as if the Mech
were climbing. It also slows a Mech crossing such a face on level footing.
The census below counts how often that happens on the game's ramps. Nothing
about the game depends on the slip, and no player could learn it as a rule.

**The command keeps its side of zero.** The 16-bit build at one tick a
frame lets a standing Mech creep downhill (166 units a second on 20 degrees)
and lets a slow walk slide backwards. The proposal clamps the shifted command
at zero. A slow walk uphill stalls, a slow reverse up a slope stalls the
same way, and a Mech standing still stays put. **The turn gate must not read the pulled command.** An AI
Mech turns only while its command is nonzero (`classic_legs_may_turn`, which
reads this project's commanded speed), and the AI drops to a tenth of its
throttle in a hard turn (`classic_ai_throttle_command`). Fed the pulled
command, an AI turning on a steep slope would stall, stop turning, and keep
its low throttle for ever. The pull belongs in the drive's target only.

**It meets the walk with no change.** Round nine's planted walk (ADR 0168)
gives a Mech on a ramp flat-length strides. Its cadence is the simulation's
speed over the stride, so a Mech slowed uphill takes proportionally fewer
steps a second, and one sped up downhill takes more. The gait reads the
speed and needs no input of its own.

## How it is built

- **The rule.** `mercs_sim::slope_pull::SlopePull`: `Level`, no pull (this
  project before `RULE` version 99, every recording made before it, the
  runtime's default, so every harness and the soak fly as before), and
  `Pulled`, both columns'. `MissionRuntime::slope_pull` hands it to every
  actor's integration with the map's limit (`MissionRuntime::slope_limit`,
  `PLNT +0x34` through `slope_limit`; the record's field is now read,
  `PlanetRecord::slope_limit`, and `planet_slope_limit` gives it to the
  assembly). `MERCS_SLOPE_PULL=level` flies the drive as before.
- **The ruleset** (`RULE` version 99, one byte after 98's, the `MEK`
  join's, which filled the placeholder 99 left it): `Rules::slope_pull`
  (`mercs_campaign::ruleset::SlopePull`), `Pulled` in both columns, so it
  parts nothing. A career saved before 99 takes the pull and keeps its
  preset; a recording made before 99 replays `Level` (`decode_ruleset`).
  `FlightRules::slope_pull` carries it, and the session's `configure` sets
  `MissionRuntime::slope_pull` from it (its line: `slope pull: Pulled`).
  The lever is `MERCS_SLOPE_PULL=level|original|classic|off` or
  `pulled|pull|on` (`mercs_shell::ruleset::Overrides::slope_pull`);
  `level` makes a flight Custom. The launcher's Classic block sets no lever
  for it, as Classic's column is Enhanced's here.
- **The face's normal.** `SupportSurface::normal_at(x, z, y)` walks the
  same candidates as `height_at` and keeps the same one, the first of the
  greatest heights in band, and answers its face: a polygon's plane turned
  to face up, the relief's triangle under the point
  (`ReliefTile::normal_at`, the triangle `height_at` interpolates on), or
  nothing for a box's top, the ground plane, or nothing in band, which are
  level. `height_at` is unchanged to the bit (its walk now carries the face
  and drops it).
- **Asked by the drive, where the Mech stands.** In
  `MechState::step_over_sloped_support` (the runtime's integration; the
  height-only `step_over_support` is it with no slope), each update that
  the drive runs (supported, not under thrust) under `Pulled`, the drive
  asks the support for the normal at the Mech's own support query point,
  then forms its command with `slope_pull::drive_command`: the throttle's
  command through the drive's dead zone, shifted by `gravity * s * 90.5`
  past the limit, kept on its side of zero. `classic_drive_acceleration` is
  handed that command and is untouched. Nothing is carried from one update
  to the next: the face is asked afresh where the last update and the
  collision left the Mech.
- **The turn gate reads the throttle's command, unpulled**, as above: the
  pull is in the drive's call alone.
- **A flyer feels none of it** (`MechState::flies`): a craft held over a
  hillside stands on the air. A ground vehicle drives on the same ground
  and takes the pull as a Mech does.
- **What the presentation reads.** `MechState::slope_shift` keeps this
  update's shift of the command, and `MechState::commanded_speed` (the
  planted walk's `commanded`) adds it: the walk's brace ("pushing against
  what stopped it") and its skate ("landed faster than the throttle asks")
  compare the speed with the drive's command, and a Mech settled on a ramp
  at its pulled speed is neither braced uphill nor skating down. The step
  never reads the shift.
- **The net game.** The welcome carries the match's ruleset
  (`save::encode_ruleset`, the `RULE` chunk), and the client's prediction
  steps its Mech through the same `Session` assembly (`FlightRules::of`),
  so the server and the prediction run the same rule over the same
  support. The drive keeps no state for it, so the movement state the
  snapshots carry (`OwnMotion`) is unchanged and the reconciliation's
  comparison needs nothing new. The wire's messages are unchanged:
  protocol 22, as for `RULE`s 94 and 95, whose bytes the ruleset also
  carries.

## What it changes, measured

The census `mech_gait::slope_census::what_the_slope_pull_would_do` ran over all
108 scenes under each preset in 388 s. Its log is
`<lane-scratch>\slope-term\census-full.log`. The four chassis cover the
movement values that matter, since the pull's offset is the same for all of
them. At gravity one and full throttle they are the Commando (movement 6,
93 HUD kph), the Crab (5, 78), the Catapult (4, 62) and the Atlas (3, 46).

**The ground.** Under Enhanced the walk's ramp census finds 32,556 ramps
(1,496 km), as round nine's did. Under Classic it finds 9,439 ramps (668 km)
on the placed terrain sheets, the original's own sloped ground. Along 36
rays of 2 km from each scene's start, the share of metres past the limit in
the ray's heading is 9.9% under Enhanced (median scene 7.5%, most 31.3%) and
5.1% under Classic (median scene 0.5%, most 31.1%). Steep ground (30 degrees
and more) is the sheets' in both presets: 1,240 ramps under Enhanced and 1,239
under Classic.

**Speed on the ramps, Enhanced, full throttle.** The settled column is the
proposal's speed once it has settled, at the band's median slope and
gravity one. The measured columns are each ramp's mean speed against flat,
walked up and then down by the stepped law, entering at flat speed (the
median over the band's ramps, at each scene's own gravity). Classic's rows
are within a point of these.

| mean slope (median) | ramps | settled, Commando / Crab / Catapult / Atlas | measured, Commando | measured, Atlas | Atlas at half throttle |
| --- | ---: | --- | --- | --- | --- |
| 8-12 (9.8) | 17,247 | ±5 / 6 / 7 / 9% | -2.4 / +2.4% | -5.9 / +5.7% | -12.7 / +12.4% |
| 12-16 (14.0) | 8,418 | ±7 / 8 / 10 / 13% | -3.3 / +3.2% | -7.7 / +7.5% | -16.9 / +16.2% |
| 16-20 (17.3) | 2,447 | ±8 / 10 / 12 / 16% | -4.2 / +4.1% | -9.5 / +9.2% | -20.4 / +19.5% |
| 20-25 (22.2) | 1,843 | ±10 / 12 / 15 / 20% | -5.2 / +5.0% | -11.8 / +11.3% | -25.5 / +23.9% |
| 25-30 (27.2) | 1,361 | ±12 / 15 / 19 / 25% | -6.1 / +5.9% | -13.9 / +13.3% | -29.9 / +28.2% |
| 30-41 (33.7) | 1,240 | ±15 / 18 / 23 / 30% | -7.5 / +7.3% | -16.7 / +16.2% | -36.2 / +34.1%, 2 stalls |

The measured change is about half the settled one. Most ramps are crossed in
less time than the drive's 1.5 s to settle, so a Mech spends much of a ramp
still slowing. In HUD kph at 20 degrees the offset is 8.7 kph either way. At
22 degrees (the 20-25 band's median) a settled Catapult at full throttle
reads 53 going up and 72 coming down, against 62 on the flat. The only stalls are an Atlas at half throttle on two of the 1,240
steepest ramps, where the clamp holds it at zero instead of sliding it back.

**The 16-bit law, flown the same way.** At one tick a frame it gives a little
less than the proposal on average (Catapult at 20-25 degrees: -6.8 / +6.4%
against -8.5 / +8.2%). On 38.7% of ramp metres under Enhanced (37.7% under
Classic) its slope differs from the true one: the Mech is pulled the other
way, or the pull acts where it should not, or it does not act where it
should. At three ticks a frame no band moves by more than 1.6%.

**Travel across a scene.** Walking the 36 rays out and back at full throttle
takes longer by 0.05% for the Commando, 0.08% for the Crab, 0.13% for the
Catapult and 0.25% for the Atlas over every scene under Enhanced (0.04%,
0.06%, 0.10% and 0.20% under Classic). By scene the Atlas's median is +0.09%,
its 90th percentile +0.72%, and the worst +2.0% (`gra4scn1`, 1.1 g; Classic
+1.94%). Going up and coming down cancel to first order. What remains is the
second-order cost: the slow half of a ramp takes more time than the fast half
gives back. So the AI's routes, its arrival times and the fight suites'
closing distances barely change. The pull is felt on a ramp, not across a
map. On `spa1scn1` (0.3 g) nothing moves: the pull there is 0.3 times
gravity one's, against Mechs 3.3 times as fast.

## Measured, built

Logs under `<lane-scratch>\slope-pull\` (`walks\w2-*.log`,
`walks\w3-catapult-gait60.log`, `ai\a1-*.log`, `pred2.log`).

**Up and down iva1scn1's 734 m ramp** (the client's own walk,
`mech_gait::ramps::what_the_walk_does_on_a_ramp`, the remade Mechs, the
planted walk at its shipped tuning, `MERCS_RAMP_PULL=level,pulled`). No
self-test lever stands the player on a ramp, so this walk is the ramp's
self-test: the client's step and its gait, headless, the player set 15 m
before the ramp's foot (or past its top) and walked straight along it,
against the same walk with the pull off. iva1scn1 is a 0.8 g map. On the
ramp's far half the drive's own face averages 16.8 degrees going up and
17.5 going down (the ground over 4 m reads 19.2 and 21.1). Full throttle,
the HUD's speed unrounded:

| chassis | level, up and down | pulled, up | pulled, down | the law on the same faces |
| --- | ---: | ---: | ---: | --- |
| Atlas | 58.73 | 52.85 (-10.0%) | 64.87 (+10.5%) | 52.86 / 64.87 |
| Catapult | 78.31 | 72.43 (-7.5%) | 84.44 (+7.8%) | 72.44 / 84.44 |
| Crab | 97.88 | 92.01 (-6.0%) | 104.02 (+6.3%) | 92.01 / 104.02 |
| Commando | 117.46 | 111.58 (-5.0%) | 123.60 (+5.2%) | 111.59 / 123.60 |

The HUD shows 58, 52 and 64 for the Atlas. The shift is the same for
every chassis, -5.87 and +6.14 kph: the table above's 8.7 kph at 20
degrees and gravity one is 5.88 at 16.8 degrees and 0.8 g. Every walk
settles on the law over the faces it stood on, to 0.01 kph.

**The walk on the ramp** (stride, units; the time between one foot's
plants; the share of frames clamped; the pelvis over the ground, a share
of the leg; each over the whole ramp, level against pulled):

| walk | up | down |
| --- | --- | --- |
| Atlas, full | 1222 / 1.09 s / 4.2% → 1160 / 1.15 s / 4.4% | 1218 / 1.09 s / 6.2% → 1278 / 1.04 s / 7.1% |
| Catapult, full | 2285 / 1.53 s / 2.2% → 2203 / 1.60 s / 2.2% | 2278 / 1.53 s / 2.8% → 2363 / 1.48 s / 2.8% |
| Catapult, half (57 s) | 1128 / 1.51 s / 0% → 1128 / 1.78 s / 0% | 1119 / 1.50 s / 0% → 1121 / 1.31 s / 0% |
| Commando, full | 1745 / 0.78 s / 22.7% → 1702 / 0.80 s / 21.9% | 1741 / 0.78 s / 8.1% → 1783 / 0.76 s / 9.0% |
| Commando, half | 816 / 0.73 s / 15.4% → 773 / 0.77 s / 15.1% | 814 / 0.73 s / 10.3% → 854 / 0.69 s / 12.5% |
| Crab, full | 2664 / 1.43 s / 15.3% → 2582 / 1.47 s / 14.8% | 2655 / 1.43 s / 32.4% → 2733 / 1.39 s / 32.5% |

The pelvis does not move (Atlas 1.10 and 1.02 against 1.10 and 1.03,
Catapult 0.77 and 0.79-0.80 throughout, Commando 0.99/0.93 and
0.95/0.88 both ways). The walk takes the speed's change in its stride and
its cadence as it does on the flat: the Catapult at half throttle keeps
its stride and steps 18% slower up and 13% faster down (its speed -15%
and +16%); at full throttle the others split it about half and half. The
Commando's clamped share going down at half throttle, 12.5%, is within
its own walk's on level ground (14-16%). **Round nine's ramp tuning
(`ramp_stride`, `ramp_shift`, `ramp_level`, `ramp_crouch`,
`ramp_shift_down` 0.5) still holds**: nothing it was set against moves,
and nothing is retuned. (The Catapult's 150 s half-throttle walks met the
mission's AI, which ejected the player; the table's are the same walks cut
to 60 s, before the AI arrives.)

**The AI** (mercs-app's controlled drive,
`relief_ai::measure_the_ai_driving_over_the_relief`, every AI Mech sent on
one leg to its group's farthest nav marker for two minutes, eight scenes,
the original's ground and recipe 6 at 20, `MERCS_RELIEF_AI_PULL=pulled`
against the level drive): 14 legs a case. No leg fails that did not fail
level, and none stalls longer. mcc1scn1 arrives both legs pulled (63 s)
against one level (87 s; the other failed); tra1scn1 3 of 4 both ways
(70 s against 67 s), stalled 1 s against 2 s; out1scn1 5 of 6 both ways
(33 s), stalled 57 s against 82 s, world contacts 1,053 against 1,424;
rog1scn1 the same to the second. No AI Mech stalls or turns about at a
ramp's foot.

**The net game's prediction** (mercs-server's
`the_slope_pull_is_predicted_as_the_match_steps_it`: the match as the
server steps it and a `Predictor` over the match as a client assembles it,
the standard runs' flights, reconciled every 6 ticks 30 ahead): the pull
acted on 8,329 of lut4scn1's 12,741 ticks under Enhanced, 1,683 under
Classic and 3,119 of bet1scn1's. Every server state agreed bit for bit
except the start's spawn landing at tick 6 on lut4scn1, which the level
control corrects too (and two hits on the control's own path): 2,122 of
2,123 compared pulled against 2,120 level on lut4scn1 Enhanced, 2,122
against 2,122 under Classic, 2,123 of 2,123 on bet1scn1. A loopback
between a server and a client process needs the ruleset to carry the
rule, which its `RULE` 99 byte does.

**A loopback between real processes** (round eleven's slope-pull2, the
release `mercs-server` and windowed `mercs-client` built at `e5178bc1`,
bound to `127.0.0.1`; `<lane-scratch>\slope-pull\net\`). The client
flew one net flight, 50 s at full throttle with a gentle turn every 7 s,
against a server at `--rules enhanced` (its line: `slope pull: Pulled`)
and against the control, `--rules custom` from Enhanced's ruleset with the
byte at 0 (`slope pull: Level`). The prediction agreed exactly with every
server state in all four runs, with no correction: on FRE2 (Sandbox,
rolling hills) 1,467 of 1,467 pulled and 1,497 of 1,497 level; on FRE5
(Lost Hills) 1,460 of 1,460 and 1,474 of 1,474. The pull acted: binned by
the grade the client's own walk trace climbed over 12 frames, FRE2's walk
went down grades of 0.126 to 0.2 at 8.48 units a tick pulled against 8.22
level, up them at 7.93 against 8.20, and up steeper at 7.55 against 8.03,
with flat ground the same (8.20 and 8.23); its top speed was 8.52 against
the control's 8.24. FRE5's walk mostly climbed (up 0.126 to 0.2 at 8.00
against 8.23, steeper at 7.86 against 8.24).

**The runtime's own slope test, walking its slope**
(`mission_runtime::tests::a_mech_walking_down_a_slope_keeps_its_drive`,
round eleven's slope-pull2). Its ramp's polygons were wound facing down,
so once the support stood an actor only on an upward face (W15) its Mech
walked the flat ground plane under the ramp and the test measured nothing
about a slope. Wound up, the Mech walks the ramp (asserted: on its face,
with a face under its support point) under both rules. On a 10% grade
(5.7 degrees, under the limit) `Level` and `Pulled` are one walk to the
bit: 10.30 units a tick down it, then through a hard turn at full
throttle the velocity at cos +0.79 to the heading, supported on 600 of
600 updates. On a 20% grade (11.3 degrees, past it) `Pulled` walks down
at 10.72 against `Level`'s 10.30, and through the turn at cos +0.80
against +0.79, 600 of 600. No landing charged the legs in any of the
four walks. So the drive is kept down a slope with the pull on, as off.

## The wreck test

Round eleven's candidate (`cand-r12`) ran the archive suites with the rule
wired in, and one test failed outside the known nine:
`campaign::combat_tests::a_wingman_on_a_fresh_wreck_walks_out_under_the_wreck_rule`
(ADR 0036's wreck rule, on the owner's Defend contract; the test was cleared
on 2026-12-08 and the simulation's `an_ai_mech_walks_out_of_a_burning_wreck_only_under_the_wreck_rule`
stands for it). Under the
original's rule the placed Centurion should die in the Javelin's burn. It
ended 1,005 units from the wreck with 144.8 damage and lived. With
`MERCS_SLOPE_PULL=level` it passed. Round eleven's wreck-slope lane traced
both drives, pulled against level, tick by tick through the fight and the
burn (`<lane-scratch>\wreck-slope\probe-level.tsv` and
`probe-pulled.tsv`).

**The rule is not at fault, and it never acts in the burn.** On all 1,810
burn ticks the pull shifts none of the Centurion's commands
(`slope_shift` zero on every one). The faces it stands on are inside the
limit: |s| along its heading is at most 0.062 against 0.125. Its command
runs down into the dead zone by about tick 120. Its AI stays `idle`, with
the throttle and the input at zero throughout, so nothing new reaches the
drive. A standing Mech stays put, as *Decision* says.

**What the pull changes is the fight before the Centurion is placed.** The
lance walks to the Javelin over the relief, and the pull shifts the AI's
drive on 1,527 updates of that fight, an update being one AI Mech for one
tick (level: none). The Javelin dies at tick 9,786 instead of 7,519, at
(-54,427, 1,423, 42,556) instead of (-44,688, 839, 47,604): 10,969 units
(about 110 m) from where it fell on level drive, and 5.8 m higher. The test then puts the Centurion 500 units from the wreck.
`MissionRuntime::place_actor` moves it but keeps its walk's velocity and
throttle ramp, so the Mech is not held still as the test's comment says.
It is moving at 8.1 units a tick on level drive (5.75 commanded) and 4.5
pulled (4.36 commanded). On level drive it is placed heading 305 degrees,
coasts in to 315 units of the wreck, comes to rest at 797, and dies on tick
1,567 of the burn (450.6 damage). Pulled, it is placed heading 65 degrees,
coasts away, comes to rest at 1,005, and lives (144.8 damage).

**So the test's premise changed, not the owner's rule.** The test is a
probe of the wreck rule, so it now pins `SlopePull::Level`, as it already
pins the recovered weapons and the standard gravity, with a comment saying
why (memory `a-correction-can-starve-a-control`). A second half records
what the pull does there. Under `Pulled` the AI's drive is pulled during
the fight, the Javelin dies on another tick, and the Centurion is pulled on
none of the burn's updates. It prints the outcome (144.8 damage at 1,005
units, alive) without asserting it. Its first half, on level drive, reads
the original's Centurion 450.6 damage at 797 units, dead, and the Enhanced
one 63.8 at 5,574, alive (with the pull the Enhanced half read 20.8 at
6,782). `MERCS_SLOPE_PULL=level` overrides the second
half too, so with the lever set that half's first assertion fails, as it
should. Nothing in the rule changes, and no figure above moves.

## Consequences

- `RULE` version 99 and one call where the drive forms its command in
  `mercs_sim::mech` (`classic_drive_acceleration`'s caller), with the face's
  normal from the support (`SupportSurface::normal_at`; the support answered
  only heights before). The relief's tiles and the placed polygons both
  hold triangles, so the normal is the winning triangle's, as the
  original's is.
- Every replay and the soak keep their fingerprints with the rule off. With
  it on, any flight that walks a face steeper than 7.2 degrees moves.
- The fight suites stand on flat ground under Classic and on the relief
  under Enhanced. A green suite says nothing about the rule (memory
  `fight-suites-fly-no-flight-rules`). The evidence for it is a self-test
  walk up and down a ramp with the rule on, against its control.
