# ADR 0067: Spawns set on their ground

- Status: **Built**, 2026-10-20, wave 5's G10; unflown. The number is a
  placeholder until integration, as is `RULE` version 46 (D7 holds 40, B12
  41, G9 43, W14 may take 44, P10 45; in G10's branch 46 follows G9's 43
  directly). **Both presets**: the coordinator's call under the owner's
  "we should fix this either way", to be confirmed in his next questions.
- Builds on [ADR 0065](0065-spa2s-drop-finished-and-the-ai-on-its-map-s-gravity.md)
  (G9: every AI actor on its map's gravity; spa2's cage drops) and
  [ADR 0060](0060-spa2s-cages-carrier-and-jumpship.md) (G8: spa2's cage
  plates).

## Context

His note 1 after his stage 7 flights: "On gra1scn1 all enemy mechs and
vehicles fall out of the sky at mission start, about 300 m up. Is this a
bug? we should fix this either way, and for any other missions that exhibit
this behaviour also."

The stage 8 research read (`scratch-coordinator-6/research/stage8-gra1-spawns-sides.md`)
found it is the original's own behaviour on Titanium's data:

- **Both builds' group placement writes the marker's height and asks for no
  ground.** 16-bit `0x10040733` passes the marker's `+0x18/+0x1C/+0x20/+0x14`
  to `0x1002A44B`, which stores the anchor's `X, Y, Z` and heading and gives
  every member the marker's `Y` through `0x1002A57C`, `0x1005A79B`,
  `0x1005AACC` and `0x1005AF3D`; 8-bit `0x1002E5C0` into `0x1001DFE0`, `Y`
  stored to `+0x54` for every member. No support query in either.
- **The physical update runs from the first frame** (its entry gates are a
  supported wreck and the removal flag, neither on a spawn), its support
  test supports only feet at or under the surface, and a candidate counts
  only within ten metres of the query, so an actor placed higher falls by
  the map's gravity until it lands.
- **Titanium raised the markers.** gra1's three enemy markers stand at
  28,000 (the 8-bit archive's 8,000) over a 33.6 m plateau; gra2, gra4, iva3
  and mou1 were raised by 200 to 300 m likewise, and the 40 `mis` scenes'
  player start from 0 to 100 m. The reason is not in the data.

This project reproduced the drop exactly (the research predicted all eight of
gra1's landing ticks in his flight from the marker heights). Its arrival was
free under the spawn grace (`StandIns::spawn_fall_is_harmless`), whose note
said the original never drops a spawn; that was wrong, and is corrected.

## Decision: set every ground actor and the player on its support before its first update

`mercs_sim::spawn_drop::SpawnDrop::OnSupport`, both presets' column. On the
mission's first step, after the path tasks have put their moving surfaces
where the first tick has them (spa2's cage plates) and before anything
integrates, every **ground actor** and the player whose feet stand more than
the ground-follow band (100 units) over the surface under it is set down on
that surface at rest: supported, no vertical velocity, no impact charged or
sounded.

- **The surface is the runtime's own support query**
  (`SupportSurface::settling_height`): the highest candidate within the
  support band of the query point when there is one (what the support test
  catches it on), else the highest candidate under it (what a fall from there
  reaches first, since a falling actor does not move across), else the floor
  plane. The query point is the one the integration asks at
  (`MechState::support_query`: a Mech's feet, a vehicle's origin). So the
  remade sheets, the ground relief (its tiles are built on demand) and G8's
  cage plates all count, and **a settled actor stands exactly where its fall
  would have landed it** (the census below, to the unit, in every scene).
- **Down only, and only an actor that would fall.** One within the band of
  its surface, or under a surface in band, is left to the runtime's rule as
  before, so a scene with no raised spawn starts bit for bit as it did.
- **Ground actors** are every raw class whose height gravity integrates and
  that translates: all but class 2 (aircraft: their height is `MGEO` field
  0), class 8 (DropShips: their own controller) and class 3 (emplacements,
  which never translate). A path task's craft is not an actor and is not
  touched. A class 5 helicopter's frame rests on the ground like a vehicle's
  and would be set down too; none is raised in the archive.
- **spa2's Merc Mechs stay in their cages.** They stand on their cage plates
  (in band), so the settle leaves them; G9's drop is untouched (`spa2_drop`
  and `spa2_paths` pass unchanged: caged until 2,731 / 4,551 / 6,735, landed
  3,812 / 5,632 / 7,816).

`SpawnDrop::Fall` leaves every spawn where its marker put it: both builds'
drop, `MERCS_SPAWN_DROP=fall`, and every recording made before version 46.

### The spawn grace

`StandIns::spawn_fall_is_harmless` (on in the client unless
`MERCS_SPAWN_FALL=harmful`) stands in for the original's landing-damage
gate, which stays shut until the first Mech's start-up is running
(`0x1003B594`), not for the support's coverage. Under the settle it is moot:
every grace is spent on the first tick's contact with no impact. It stays,
for the drop and older recordings.

## The census (the archive test `spawn_ground`)

All 108 scenes with a `STAR`, assembled as the client assembles them (the
player at his spawn, the world installed, the actors measured, the relief
off), flown idle under both rules:

- **Under the drop**: 151 ground actors and players start more than the band
  over their support, **148 of them more than 3 m, in 63 scenes**; 52 of the
  151 are players (the 40 `mis` scenes at 100 m, and gra4, iva3, iva5, lut3,
  lut4, lut6, sol1, sol2, sol5, sol6, spa1, spa2). Each falls at its map's
  gravity (G9) and lands where `settling_height` says, on the tick a free
  fall from rest predicts: gra1's Crab, Hunchback, Catapult and two MBTs
  246.4 m on tick 1,228, the Sentinel 60.9 m on 607, the Assassin 72.3 m on
  662, the third MBT 262.7 m on 1,268; gra2's five 239 to 251 m on 1,209 to
  1,239; gra4's four 321 and 387 m on 1,402 and 1,539 (its player 40.1 m on
  490); iva3's six 241.6 m on 1,426 (the player 29.6 m on 492); mou1's Clint
  370.8 m on 1,767; myb1's two 178 and 222 m; the `mis` players 100 m on
  818. The full table is the test's output.
- **Under the settle**: every one of them is supported on tick 1, none falls
  in the first 300 ticks, and each stands at the height its fall lands at.

The research's script census (149 over 3 m in 62 scenes) differs in a few
rows it counted apart or by its mirrored formation slots; this one is the
runtime's own.

## Plumbing

One `RULE` version, 46 (a placeholder), **one byte**: `Rules::spawn_drop`
(`SpawnDrop::{Fall, OnSupport}`), **OnSupport in both columns**, so no
preset differs by it and a career saved before keeps its preset. A
recording made before version 46 decodes Fall and replays as flown (every
standard-run recording). Lever `MERCS_SPAWN_DROP=fall` (or `off`,
`original`, `authored`; `support`, `on`, `ground` the other way); against the
column a flight is Custom. The places version 46 touches: `mercs-campaign`
`ruleset.rs` (the enum, the field, both columns, a test) and `save.rs`
(`RULESET_VERSION` and its doc, `write_ruleset`'s byte, `decode_ruleset`'s
`version < 46`, `read_ruleset_as_stored`'s default, read and both `Rules`
builds, the import, `appended_since`'s `44 | 45 => 0` and `46 => 1`, the
legacy pop's first pop, the twenty rest-as-recorded restores, G9's version
test (its restore of the settle, its no-value bytes before 46's), the two
as-flown closures, W11's footing `after` (`46.. => 14`, `43..=45 => 13`),
`FIXTURE_FINGERPRINT` `0x4bd3_ca14_3225_995a`, the version's own test);
`mercs-shell` `ruleset.rs` (`Overrides`); the client's `campaign.rs`
(`FlightRules`, the lever, `flight_rules_over`, the sixteen strip counts +1,
a test), `preset_restart.rs`, `standard_run.rs` (two literals), `runlog.rs`
(the set-down lines) and `main.rs` (the runtime's field and the load-log
line); `mercs-sim` `mission_runtime.rs` (three fields, the settle in
`step`), `spawn_drop.rs`, `support.rs` (`settling_height`), `mech.rs`
(`support_query`, `set_down`).

## Consequences

- No actor or player falls at a mission's start in either preset: gra1's
  Dread Legion and the town's tanks stand in the town from the first frame,
  as do gra2's, gra4's, iva3's, mou1's and the rest; the `mis` scenes'
  player starts on the floor.
- Enemies that used to spend 2 to 10 seconds in the air now stand on their
  ground while their reactors start (six to eight seconds, as before); in
  the original's drop most landed before running anyway. Their AI is
  unchanged.
- The soak's fingerprint does not move (lut4's eleven raised AI land before
  any start-up finishes; every counter the run prints is the same either
  way, `MERCS_SOAK_SPAWN_DROP=fall` the control); `mission_fight` holds.
- Classic departs from both builds here, at the owner's "either way".

## Verification

`mercs_sim::spawn_drop`'s unit tests (a raised spawn set on the surface its
fall lands on, a ledge in band before the plateau below; the band, a
flyer, a DropShip and an emplacement left alone; a vehicle and a helicopter
set down; a spawn over nothing to the floor); `mercs_campaign`'s version
test and column test; the client's lever test; the archive test
`spawn_ground` (both rules, all 108 scenes); `spa2_drop` and `spa2_paths`
unchanged; the soak and its control; the standard run's replays (as
recorded); gra1 from the player's start and from the town at ticks 50 to
350 on the base and the head under both presets (on the share,
`imports/remake/world/g10/`).
