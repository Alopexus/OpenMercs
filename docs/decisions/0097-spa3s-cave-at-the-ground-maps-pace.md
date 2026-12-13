# ADR 0097: spa3's cave at the ground maps' pace

- Status: **Built**, 2026-10-24, wave 5's stage 12 lane R17; unflown. The
  number is a placeholder until integration, as is **`RULE` version 69**
  (one byte appended after G15r's 68). **Both presets, spa3scn1 alone.**
- The owner's Q2 of stage 11 (design review notes, "2026-10-23,
  night"): "We may want to do something about the absurd speed that
  everything moves at on spa3 in particular, it also affects spa1 and spa2,
  however it's more agreeable for those missions than it is within the tiny
  cave of spa3, so we may want to make a rule change exception for both
  enhanced and classic modes on that particular map." The stage's decision:
  read both builds first; if the pace is this project's, correct it on every
  space map; if it is the original's, an exception for spa3 alone, both
  presets, spa1 and spa2 unchanged.
- Builds on [ADR 0065](0065-spa2s-drop-finished-and-the-ai-on-its-map-s-gravity.md)
  (every AI actor on its map's gravity, both builds'). Amends
  [ADR 0019](0019-the-ruleset-switch.md) (version 69). Reads
  [mech movement](../behavior/mech-movement.md) ("Chassis movement
  capacity") and [the simulation clock](../behavior/simulation-clock.md).

## 1. What moves fast, measured

The client's own mission build, under both presets, the Catapult the
owner flies (movement 4, jump 4), stepped alone on flat ground from rest
(`r17_pace_tests`, `R17_MODE=table`; a unit is a centimetre, 182.017
ticks a second). Every figure is the same under Classic and Enhanced.

| | spa1 | spa2 | spa3 | sig2 (control) | lut4 (control) |
|---|---:|---:|---:|---:|---:|
| `PLNT` gravity, m/s² (multiplier) | 2.942 (0.3) | 2.942 (0.3) | 2.942 (0.3) | 7.845 (0.8) | 9.807 (1.0) |
| climb divisor (terminal climb, m/s) | 400,000 (201.1) | 50,000 (25.1) | 50,000 (25.1) | 50,000 (25.1) | 50,000 (25.1) |
| Catapult, full throttle, m/s | 40.00 | 40.00 | **40.00** | 15.00 | 12.00 |
| to 90% of it, s (m/s²) | 1.46 (24.6) | 1.46 (24.6) | 1.46 (**24.6**) | 1.46 (9.2) | 1.46 (7.4) |
| turn, deg/s, at rest and at speed | 90.5 | 90.5 | 90.5 | 90.5 | 90.5 |
| jets 1 s from rest: rise, m; in the air, s | 202.5; 23.9 | 74.3; 14.6 | 74.3; 14.6 | 31.1; 6.0 | 25.5; 5.0 |
| jets 1 s at a run: range in plan, m | 957 | 583 | **583** | 91 | 60 |
| a full charge from rest: rise, m; s | 5,851; 109.9 | 340; 33.7 | 340; 33.7 | 270; 21.4 | 261; 19.8 |
| a fall from 30 m: s; landing, m/s | 4.44; 13.0 | 4.44; 13.0 | 4.44; 13.0 | 2.72; 21.3 | 2.43; 23.8 |

The AI (each actor's chassis at full throttle on its map, the jets' top
speed in plan, `capacity × 0.015625 × 2.5`): spa3's Commando 60.0 m/s
(movement 6), Crab 50.0 (5) and Flashman 40.0 (4), with jets in plan at
150, 125 and 100 m/s, where a movement-4 to 6 chassis runs 12 to 18 m/s on
a 1 g map; spa2's Crab, Flashman and Clint (6, jump 6) 50, 40 and 60 m/s;
spa1's and spa2's fighters (`shilonea`, `chippewb`, `stingrab`, class 2,
movement 4) 40 m/s. The projectiles are the weapon table's (`+0x3C`),
which neither build scales by map: lasers 510 m/s, autocannon 437, Gauss
273, LRMs 182, SRMs 127, the Clan ER PPC 160, the flamer 36; the few that
fall (machine guns, Streaks) fall at the map's gravity.

So the speeds that make spa3 "absurd" are the walk and run (3.33 times a
1 g map's: 40 m/s, 144 km/h, for a Catapult; 60 m/s for the Commando),
the acceleration with them (the drive's ramp is 90.5 ticks whatever the
map), and a jump's reach (583 m in plan for a second of jets at a run,
against 60 at 1 g). Falls are slower, not faster (0.3 g), and a jump
rises higher and hangs longer for the same reason.

**What he saw.** His eight spa3 flights of stage 11 (seven Enhanced, one
Classic) replay to every checkpoint here (536 of 536) under the rule as
flown (`R17_MODE=flight`, as `--replay-check` replays them): his Catapult
at up to 38.5 to 82.2 m/s (falls and jumps included), over 20 m/s for 29
to 89% of its moving time; the Commando up to 57.6 to 90.7 m/s, the
Crab 45.4 to 82.7, the Flashman 39.9 to 74.5, each over 20 m/s for 47 to
89% of its moving time; his airborne spells up to 20.2 s and 372 m in
plan, the highest rise 92.6 m.

## 2. What both builds do on a space map

Read with Python and capstone in the 16-bit `mercsw.dll` and the 8-bit
build's unpacked image (`ref_env/analysis/mercsw8`); nothing committed.

- **One gravity for the mission, and its multiplier.** 16-bit: the planet
  handler (`0x10070E92`) writes `f32(PLNT +0x08) * 2^-16 * 0.0296` to
  `[0x10090148]` (`0x10070F49`-`0x10070F58`; a network game's options
  record `[0x100AEA44] +0x0F` pre-empts it at `0x10070F2F`, single play
  never), and environment setup divides it by `0.0296` into the multiplier
  `[0x1009014C]` (`0x1001F56E`-`0x1001F57A`). 8-bit: `PLNT +0x08 * 0x794`,
  rounded 16.16, into `[0x1006EE30]` (`0x1006404D`-`0x10064061`), and
  `(gravity << 16) / 0x794` into `[0x1006EE34]` (`0x10015F5F`-`0x10015F73`).
  The three stations' planets author 19,660 in both archives (S10's
  census of both archives' 68 `PLNT` records, wave 5; no other map
  authors under 45,875): 0.299988 in both builds.
- **Every actor's movement divided by it, once.** The spawn path every
  actor takes divides the movement capacity the constructor wrote
  (16-bit `f32(movement) * 105.49`, `0x10030C76`; 8-bit
  `movement * 0x697E98` rounded, an integer, `0x10022F24`) by the
  multiplier and writes it back (16-bit `fdiv [0x1009014C]` at
  `0x10038545`, after `0x10007F35`; 8-bit `idiv [0x1006EE34]` at
  `0x10028EEB`, after `0x100050B0`). Every reader then sees the divided
  value: the control update's command (16-bit `0x1003AFCE`, 8-bit
  `0x1002AB37`), the jets' drag (`0x10038A89`), the autopilot's drive
  (`0x1001D5FF`), the AI's movement gates (`0x1006263F`, `0x100643FA`,
  tests against zero) and the configuration the mission returns
  (`0x10059701`, below). The multiplier has no other reader in either
  build but the debris throw (below).
- **The map's gravity for every fall and jet.** 16-bit `[0x10090148]` is
  read by the physical update's vertical seed (`0x10038940`), its jet arms
  (`0x10038C13`-`0x10038E2B`) and slope term (`0x100397E3`), the
  diagnostic jet rating (`0x1003AADC`), a falling projectile's
  acceleration (`0x1006C980`) and the debris mover (`0x10014BCA`); the
  8-bit build's `[0x1006EE30]` by the same set (`0x10029128`-`0x100295E9`,
  `0x10029CEF`, `0x1002A85F`, `0x10060E73`, `0x1000EB03`). The climb
  divisor (`PLNT +0x28`, `[0x10099FE8]`) and the slope limit (`PLNT +0x34`,
  `[0x10099FEC]`) are the only other planet fields the movement reads; no
  planet field scales a turn, a ramp or a projectile's speed.
- **No pace by map.** Both builds run the 182.017 Hz timer (divisor
  `0x199C`: 16-bit `0x10015E86`, 8-bit `0x1000F98E`). The clock update's
  eight-times and quarter-speed modifiers are a console toggle and a flag
  nothing writes (16-bit `0x10015F3D`: `[0x100A6650]` written only at
  `0x10027572`, `[0x100A6654]` never; 8-bit `0x1000FB55`: `[0x100836C0]`
  written only at `0x1001BBF4`, `[0x100836C4]` never). This project steps
  one tick at a time where the original steps a frame's 2 to 3, and every
  rate in the table is per tick, so the step size changes none of them.

The same arithmetic in both builds, in m/s at full throttle:

| movement | 16-bit at 0.3 g | 8-bit at 0.3 g | this project at 0.3 g | both builds at 1 g |
|---:|---:|---:|---:|---:|
| 4 (Catapult, Flashman, the fighters) | 40.00 | 39.99 | 40.00 | 12.00 |
| 5 (Crab) | 50.00 | 49.94 | 50.00 | 15.00 |
| 6 (Commando, Clint) | 60.01 | 60.01 | 60.01 | 18.00 |

Gravity: 2.942 m/s² in both (16-bit `0.00887964`, 8-bit `582/65536` a
tick²). **This project's speeds on the space maps are both builds'**: the
pace is the original's, so the owner's exception, not a correction.

## 3. Decision: spa3's actors move as on a 1 g map

`Rules::spa3_pace` (`mercs_campaign::ruleset::Spa3Pace`, carried to
`mercs_sim::spa3_pace::Spa3Pace`), **`Ground` in both columns**. On
`spa3scn1` alone (`mercs_sim::spa3_pace::SCENES`) every actor's movement
capacity, the player's and every AI actor's, is divided by 1.0 g instead
of the station's 0.3 g (`MissionRuntime::pace_gravity`, handed to each
Mech every step as `MechState::pace`; `MechState::pace_gravity` is what
`movement::classic_movement_capacity` is given, a wrap, the recovered
function unchanged). The stated factor is **0.299988, the station's own
multiplier**: every speed it scales is the ground maps' exactly.

What it brings to the ground maps' pace, on spa3 (table after, section
5): **walking and running** (the Catapult 40 to 12 m/s, the Commando 60
to 18, the Crab 50 to 15, the Flashman 40 to 12), **their acceleration**
(24.6 to 7.4 m/s²), **the jets' push in plan** (a jump's reach: 583 to
175 m for a second of jets at a run; the jets' top speed in plan 100 to
30 m/s for movement 4) and **any craft** (spa3 has none; a class 2, 5 or
8 actor's speed is the same capacity). What it leaves as the station
has it: **the fall and a jump's rise and hang time** (0.3 g: they are
slow, not fast; a second of jets still rises 74 m and hangs 14.6 s), the
turn (90.5 deg/s, never per map), and the projectiles (never per map).
spa1, spa2 and every other map keep both builds' pace, as does a random
contract on a station's planet (`spa3plt1` with a generated world, not
spa3's cave).

`Spa3Pace::Original` is both builds' pace (`MERCS_SPA3_PACE=original`);
`Spa3Pace::Percent(p)` is a lever's trial at `p` hundredths of both
builds' speed (`MERCS_SPA3_PACE=2..99`; 30 is within 0.004% of `Ground`).
Against the column, any of them makes a flight Custom.

## 4. Plumbing

`RULE` version 69 (a placeholder) appends **one byte** after G15r's 68:
0 both builds', 1 the ground's, 2 to 99 a share in hundredths, 100 to
255 no value. The same in both columns, so a career saved before it takes
the column and keeps its preset; a recording made before it replays at
both builds' pace (`decode_ruleset`), so his stage 11 spa3 flights replay
as flown. The places version 69 touches:

- `mercs-campaign` `ruleset.rs`: `Spa3Pace`, `Rules::spa3_pace`, both
  columns, `both_presets_move_spa3_at_the_ground_s_pace` (since 2026-12-08 a row of
  `every_rule_has_its_column_values_and_moving_one_makes_custom`).
- `mercs-campaign` `save.rs`: `RULESET_VERSION` and its doc (after
  G15r's 68), `write_ruleset`'s byte (the last, after
  `dependency_repairs`), `decode_ruleset`'s `version < 69`,
  `read_ruleset_as_stored` (its default, its read, both field lists), the
  import; tests: the legacy pop (69's byte first), `appended_since`
  (`69 => 1` after `68 => 1`), the footing (`69.. => 37`, `68 => 36`),
  G15r's no-value byte (less `appended_since(68)`), the pop notes of
  D10's, R15's, R16's and G15r's version tests, 40 "the rest as recorded"
  restores and version 21's two expectations,
  `spa3_s_pace_loads_from_its_own_version` (a career and a recording at
  68; since 2026-12-08 a row of `every_rule_loads_from_its_own_version`), `FIXTURE_FINGERPRINT` (re-pinned in its own commit).
- `mercs-shell` `ruleset.rs`: `Overrides::spa3_pace`, `is_empty`,
  `resolve`.
- `mercs-client` `campaign.rs`: `FlightRules::spa3_pace`,
  `SPA3_PACE_LEVER` (`MERCS_SPA3_PACE`), `spa3_pace_lever`, the mapping,
  41 strip counts and mesa offsets +1 ("and 69's one"), G15r's lever
  test's cut 2,
  `spa3_moves_at_the_ground_s_pace_unless_the_lever_or_the_recording_says`
  (since 2026-12-08 a row of `every_rule_by_preset_and_lever_words` and `every_rule_by_recording_version`);
  `preset_restart.rs` (the vote and the pick); `standard_run.rs` (the
  two recordings' rules: `Original`).
- `mercs-sim`: `spa3_pace.rs` (new), `MechState::pace` and
  `pace_gravity`, the five capacity readers (`mech.rs` twice,
  `craft_patrol.rs`, `jump_landing.rs`, and `mercs-app`'s HUD scale),
  `MissionRuntime::pace_gravity` and its step (`mission_runtime.rs`,
  hot); `main.rs` (hot) sets it from the scene and logs `spa3 pace:`.

## 5. Measured after

Section 1's table on spa3 under the rule (both presets alike; spa1, spa2,
sig2 and lut4 unchanged, line for line):

| spa3 | both builds' pace | the rule |
|---|---:|---:|
| Catapult, full throttle, m/s | 40.00 | **12.00** (lut4's 12.00) |
| to 90%, s (m/s²) | 1.46 (24.6) | 1.46 (**7.4**) |
| Commando, Crab, Flashman, m/s | 60.0, 50.0, 40.0 | **18.0, 15.0, 12.0** |
| jets' top speed in plan (movement 6, 5, 4), m/s | 150, 125, 100 | **45, 37.5, 30** |
| jets 1 s at a run: range, m | 583 | **175** |
| jets 1 s from rest: rise, m; in the air, s | 74.3; 14.6 | 74.3; 14.6 |
| a fall from 30 m: s | 4.44 | 4.44 |
| turn, deg/s | 90.5 | 90.5 |

spa1, spa2, sig2 and lut4 under the column match both builds' pace line
for line (90 lines). And:

- **His eight flights** (recorded at stage 11, before version 69) replay
  as flown, every checkpoint (536 of 536). Under the rule laid over them
  each parts at tick 1,267 (7.0 s, its seventh checkpoint; the six before
  it match); from there his inputs fly another fight.
- **The fight still comes to him.** The player idle at his start
  (`R17_MODE=ending`, both presets): the Commando within 100 m at 6.2 s
  and hitting him at 7.9 s under the rule (7.8 s at both builds' pace);
  the Crab within 100 m at 19.5 and 19.3 s (35.2 and 37.4 s at both
  builds' pace) and the Flashman at 28.4 and 27.7 s (64.2 and 60.9 s):
  slower, they turn into the cave sooner than they overshoot it.
- **G13's ending still comes.** The three hostile Mechs destroyed (the
  player's records 1, 3 and 4) at 2.2 s or at 165 s, the mission succeeds
  on the next tick in both presets at both paces; mercs-app's
  `spa3_and_bet3_end_when_their_enemies_are_dead` passes.
- **The cave holds** (W15's walk and jump runs). The remade cave the
  flight uses (L11's packages, the client's Catapult): **0 of 368 walks
  and 0 of 368 jump runs escape** at the ground pace, under the rules
  before `RULE` 55 too; the highest point 74.2 m. Its control, the
  archive's cave under the rules before 55 at both builds' pace, lets 8
  walks out. The archive's own cave (mercs-app, spa3's own player
  chassis, movement 5 and no jets, `MERCS_SPA3_PACE=ground`): 0 of 400
  walks and 0 of 400 runs escape under the rule, against 1 and 14 under
  the rules before 55 (15 and 37 at both builds' pace). Two of the
  instruments' controls starve at the ground pace, so each now runs at
  both builds' pace: L11's (the archive's cave under the rules before 55
  lets 0 of 400 walks and 0 of 400 runs out at the ground pace) and W15's
  jump guard (spa3's own chassis has no jets and rides the walls to 13.8
  m at the ground pace, 67.8 m at both builds', against its 15 m).
- **Nothing else moves.** The soak (lut4) `0x59a0704d2ca632d2`, unmoved;
  `mission_fight` 5 passed; the eleven standard recordings replay to
  every checkpoint; sig2's self-test 0 px against the stage 11 build in
  RGB with K8's exact levers (16,992 px without them: K8's radar canvas
  and glow trim, not this); spa3's self-test 0 px against it at both
  builds' pace, and at the rule its walk is slower (47 kph against 157
  when the frames are taken) so its views move.

## 6. Found on the way, not built

- **The debris throw is both builds' on a 1 g map only.** Both builds'
  debris mover (16-bit `0x10014B00`/`0x10014BDF`, 8-bit `0x1000EB03`,
  `0x1000EB56`) falls at the map's gravity and throws each card at
  `deviate × 4 / (1024 × multiplier)`; this project's
  (`mercs_sim::effects::MOVER_GRAVITY`, `MOVER_VELOCITY_PER_UNIT`) uses the
  compiled 1 g and no multiplier on every map. On the 47 maps that author
  another gravity a card flies and falls differently from both builds
  (on a station 3.33 times as fast and a third as heavy). A presentation
  difference on every map, outside spa3's exception; recorded for a later
  lane. **Built by stage 13's R17b** (the owner's Q14b of stage 12:
  "Follow both originals."), both presets, every map, spa3 at its 0.3 g:
  [ADR 0101](0101-debris-thrown-and-falling-at-the-map-s-gravity.md) (a
  placeholder) and `RULE` 74; and it is not presentation alone, since the
  movers draw from the simulation's stream.
- **The returned configuration's movement.** 16-bit `0x10059701`-
  `0x10059715` writes `ftol(+0xDB8 / 105.49)` to `+0xEBF` in the mission's
  configuration export (`0x10058F90`), and `+0xDB8` is the capacity the
  spawn divided: after a 0.3 g mission that reads 13 for a movement-4
  chassis. Whether the shell reads `+0xEBF` back as the Mech's movement was
  not read; this project's export (`mercs_campaign::combat::returned_config`)
  keeps the configuration's own movement. Recorded, not built.
