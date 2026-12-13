# ADR 0243: A scripted craft that lands comes to rest on the ground, Enhanced

- Status: **Built**, 2026-12-07 (branch `fleet/wr5-landing`). **Unflown.** `RULE`
  121, Enhanced's column only.
- The owner's word: "Yes" on checklist 3 to lane cars' note that
  `lut2scn1`'s and `lut5scn1`'s shot-down hull and wing "come to rest 43 to 61
  m under the relief". Two diagnoses (world-remake-5's `d-lut` and `d-rec2`)
  found that nobody sees lut's hull and wing at rest (a cinematic sends them
  4 km off at 2.3 km/s, past the mission's leave markers), and that the same
  fault where a player does see it is `rec2scn1`'s four DropShips.
- Related: [ADR 0235](0235-a-scripted-ground-vehicle-rests-on-the-relief.md)
  (`RULE` 114, a ground vehicle rests on the relief; this rule sits beside it
  in `mercs_sim::path_ground` and at its call site);
  [ADR 0220](0220-a-flying-path-clears-the-terrain.md) (`RULE` 109, the lift
  over the terrain and the fly-on of a one-shot that ends in flight);
  `docs/formats/bwd-path-tasks.md` (the recovered path task).

## In short

**Four `V_BDROPE` DropShips land in `rec2scn1` as one-shot path tasks, each an
optional objective the player may walk up to inspect, and none stands on the
ground.** Two causes, both seen:

1. **Every craft ends short of its last point.** A one-shot path task ends
   once the time of its last point but one has passed (`0x1000EFC6`,
   `path_motion.rs`'s `PathMode::OneShot` arm), and the object keeps the
   pose its eased filters last made. The eased node trails the interpolated
   point by the last segment's speed times 53.3 ticks, so rec2's ships stop
   **4.39 to 4.92 m** over their last points (the gap equals the speed times
   53.3 ticks to the centimetre), big1scn1's 2.93 m, wol1scn1's two 4.50 m
   over an archive sheet. That is recovered from the original, so the
   original most likely left them hovering too (*inferred*: no moving task
   has been compared against the reference game).
2. **Enhanced's relief stands the ground over or under the plane they were
   authored on.** The relief's route corridor is laid mirrored in z (ADR
   0220, lane d-corridor) and its masks leave a path-moved piece out, so
   nothing holds the landing places level.

As flown before this rule (the lowest foot's gap to the ground under it, and
the highest foot's; negative in the ground):

| Ship | Lowest foot | Highest foot |
|---|---|---|
| `REC2ARE3` (-51, -373) | +4.92 m | +6.96 m |
| `REC2ARE4` (526, -451) | -8.64 m | -6.80 m |
| `REC2ARE5` (-51, 30), level ground | +4.39 m | +4.39 m |
| `REC2ARE6` (603, 88) | -6.48 m | -3.48 m |

**From `RULE` 121, under Enhanced, a craft whose path ends coming down near
the ground comes to rest on it**: on its last stretch it is held out of the
ground, and once its task has ended it goes on down (or is held up) at the
speed of its last stretch, eased over the last metre, until the highest
ground under it meets its lowest point. Upright; its colliders and statics go
with it.

## The rule

`mercs_sim::path_ground::Landing`, `RULE` version 121, one byte after 120's:

- **`Hover`**: both builds'. Classic's column, every recording made before
  121, the soak and the harnesses (the runtime's default);
  `MERCS_LANDING=hover` (`authored`, `original`, `classic`, `off`).
- **`OnGround`**: Enhanced's column (`MERCS_LANDING=ground` or `on`).

**Which tasks** (`path_ground::descent`, asked once, the first tick the task
is on its last stretch or has ended): a one-shot that does not drive (`RULE`
114's `drives` is false), whose piece has a body (a solid collider: smoke,
the lasers and a death card have none), whose last stretch comes down, and
whose body, posed as it is and put at its path's last point, stands within
**10 m over or 60 m under the ground** there. The band, from the census:
every craft taken has its last point between 13.19 m under the ground
(`REC2ARE4`) and 0.99 m over it (wol1's two, over their sheet), and lut's
falling right wing 50 m under it; the nearest left is buz1scn1's `V_BDROPE`,
whose last point is 20.96 m up (it ends 32.38 m up, coming down: a craft
authored to end in the air, at the fly-on's own height, 20 m). Nothing that
comes down on its last stretch ends lower than the wing.

**What "the ground" is** (`SupportSurface::landing_ground`): the relief's
surface where its cell is raised, else the floor plane, or **a terrain sheet**
(a static kind-5 polygon, as the support test takes its facing, not removed)
no more than 20 m over the point, whichever is highest. **Not a box's top**:
big1scn1's DropShip has two of its feet over a box 11.77 m tall (and one
over one 3.80 m tall), and standing it on them would hang the rest 11.77 m in
the air; both builds stand it through them, and so does this rule. Not a
surface a path task moves (the craft's own colliders). Under rec2's four
ships the query sees the relief alone (no sheet within 20 m of any foot); under
wol1's two an archive sheet at 19.01 m; under lut's wing the scar sheet at
1.34 m beside the plane.

**"Its base"**: the piece's own drawn mesh at load
(`MovingPlacement::body`, filled by `MissionWorld::install`: every corner of
the faces its placement and what hangs off it drew, less a craft's shadow
sheet and a destroyed form, hidden until the static dies; merged on a 10 cm
grid; a DropShip's 144 of its subtree's 478), not its box. Its gap is the
least of every body point's height over the ground under it as the craft
stands (`path_ground::base_gap`); for a DropShip that point is one of its
thirteen feet, which lie flat at its node; for the tumbling wing, its lowest
edge. **"Highest ground under its base"**: so no foot is in the ground; on
rec2's three slopes the others stand 0 to 3.00 m clear, which is accepted (a
landed ship on uneven ground). **Upright**: only its height moves.

**How it gets there** (`path_ground::land`, after `RULE` 114's `settle` in
`MissionRuntime::step_path_tasks`):

- on its last stretch, each tick its step moves it, the gap its path leaves
  is eased onto the ground (`path_ground::eased`: the gap itself a metre or
  more up, nothing a metre or more down, and between them the curve that
  comes down that last metre at a steady deceleration), so **a craft whose
  path goes into the ground touches down where it meets it** and stays
  there while the path goes on under it (rec2's `ARE4` and `ARE6`); not
  asked while the body stands more than 2 m over the highest ground under
  its last point;
- **once its task has ended** (on ticks its step no longer moves it), its
  gap goes on falling from where the path left it at its last stretch's
  descent (world units a tick), eased the same way, until it is on the
  ground; there it rests and nothing more is asked.

So the landing reads as one motion: no tick moves it further than its last
stretch did (the census's greatest step is the path's own). Its colliders and
the statics on it are carried by the transform, as a path task carries them,
on every tick the rule moves it.

**Not touched**: the recovered end in `path_motion.rs` (the task still ends
where both builds end it; the departure lives above it); a task whose
placement is destroyed is not run (the original's), so a craft shot down on
its last stretch stops where it was, as before; a destroyed ship after it has
rested keeps its rest.

## The census

`mercs-session`'s `scripted_landing` (`scripted_landings_census`, an ignored
archive test; the table `<lane-scratch>\world-remake-5\landing\census5\landings.tsv`):
every path task of the 108 mission scenes, the scene started as a flight
under Enhanced starts it, each task flown alone through its path and 40 s
past it as its path leaves it and under the rule. **87 path tasks; 9 land**,
asserted by name:

| Scene | Task | Last point's gap | Ended as its path leaves it (lowest, highest foot) | Under the rule | Settles in |
|---|---|---|---|---|---|
| rec2scn1 | `REC2ARE3` `V_BDROPE` | +0.04 m | +4.92, +6.96 m | 0.00, +2.04 m | 0.35 s after its end |
| rec2scn1 | `REC2ARE4` `V_BDROPE` | -13.19 m | -8.64, -6.80 m | 0.00, +1.84 m | at rest about 0.49 s before its end (*inferred*: the 7.6 m its path goes on under the ground, at 8.6 cm a tick) |
| rec2scn1 | `REC2ARE5` `V_BDROPE` | 0.00 m | +4.39, +4.39 m | 0.00, 0.00 m | 0.36 s after |
| rec2scn1 | `REC2ARE6` `V_BDROPE` | -10.87 m | -6.48, -3.48 m | 0.00, +3.00 m | at rest about 0.37 s before its end (*inferred*: 5.5 m at 8.2 cm a tick) |
| big1scn1 | `BIG1ARE2` `V_BDROPE` | 0.00 m | +2.93, +2.93 m | 0.00, 0.00 m | 0.39 s after |
| wol1scn1 | `WOL1ARE3`, `WOL1ARE4` `V_BDROPC` | +0.99 m | +4.50, +4.50 m | 0.00, 0.00 m | 0.46 s after |
| lut2scn1, lut5scn1 | `LUT2ARE2` key 3 `S_1RWING` | -49.99 m (lut5: -50.06) | +9.42, +10.10 m | 0.00, +0.68 m | 0.04 s after (its last stretch comes down at 248 m/s) |

Left, and asserted unchanged to the bit: every other task. Of the one-shots
that do not drive, buz1scn1's `V_BDROPE` (its last point 20.96 m up); the
carriers `S_1CRIER` of rec2scn1 (30 m up), dou1scn1 and dom1scn1, and lut's
hull, left wing and chip, whose last stretch is level (no descent); the
fighters, the cages, the harpoons, spa2's boxes and the `V_BAEROA`, which
climb; and smoke (`SMO1_3`), the lasers and the death card, which have no
body. No loop or repeat is asked. lut4scn1 (the soak's mission) holds three
`V_BAEROA` one-shots, none selected.

## Tests

- `path_ground`'s unit tests: a craft that ends 1.33 m short comes down onto
  level ground in 93 ticks, never into it and never faster than its path; a
  craft whose path goes 8 m into a slope touches down where it meets it,
  its highest foot on the ground; a craft that ends 30 m up, one whose last
  stretch is level, one with no body and a ground vehicle are left.
- `scripted_landings_census` (above).
- `ships_come_to_rest` (`LANDING_SCENE`, `LANDING_FILTER`, `LANDING_SECONDS`):
  the scene flown as a flight flies it under Enhanced against
  `MERCS_LANDING=hover`, each craft's feet measured as drawn (its body's
  corners, gathered in plan as lane d-rec2's probe gathered them): the
  highest foot's gap 0.00 m and no foot in the ground on the way, for rec2's
  four, big1's, wol1's two and lut2's wing.

## Seen in the client

From lane d-rec2's cameras, as the launcher's dry run flies `rec2scn1`
(assets remade, relief recipe 11): today (the flight build
`wr4-1-4600bbff`) against this branch's release build, each ship from 60 m
on two sides at rest and its landing in three frames, and a 1:1 crop of its
feet: `<imports-share>\remake\world\world-remake-5\landing\rec2-ships-today-rule.png`
and `rec2-feet-1to1.png`. Today `ARE3` and `ARE5` hang with sky under their
base ring and `ARE4` and `ARE6` show no base ring at all (it is in the
ground); under the rule every ring stands on the ground, `ARE4`'s with a
sliver of the slope showing under its low side.

## Checks

`cargo clippy --workspace --all-targets -- -D warnings` exit 0; the tests of
the touched crates exit 0 (`mercs-sim` 1,385, `mercs-app` 222,
`mercs-campaign` 279, `mercs-shell` 89, `mercs-session` 2, the client's
1,877); the fleet's `sp` phase: 11 of 11 replays, the soak's fingerprint
`0x59a0704d2ca632d2` unchanged (its harness runs `Hover`, and `lut4scn1`'s
three `V_BAEROA` one-shots climb or fly level: none would be selected); the
self-tests of `rec2scn1` and `big1scn1` with and without
`MERCS_LANDING=hover` pass with equal fingerprints (182 steps: no ship has
ended by then); the `mercs-server` suite last and alone, exit 0 (136
passed).

## What was not measured

- **The inspect objective.** rec2's four ships are each bound to a
  `TARGETS_DISCOVERED` objective. Identification asks the horizontal distance
  from the player to the ship's static (`classic_static_is_identifiable`),
  which the rule does not change (it moves the craft only up and down; the
  static moves with it, seen: at -0.04 m at rest against 4.88 m hovering).
  The test put the player 60 m off each ship and held the ship's static, but
  the player's validator refuses it in both rows alike (flags 0; the reason
  not traced), so the objective stays Active with the rule and without it.
  That it completes when a player walks up to a settled ship is not shown.
- The original: no moving task has been compared against the reference
  game, so that Classic's ships hover 4.4 m over the plane is inferred from
  the recovered end.
- A craft destroyed on its last stretch or while it settles (not seen in an
  idle flight).

## For the owner

- Classic keeps the recovery: its ships most likely hover 4.4 to 4.9 m over
  the plane (they did in the original, by the recovered end). **Should
  Classic land them too?**

## Consequences

- The soak (`lut4scn1`, harness default `Hover`) and every recording made
  before 121 are unchanged.
- A net game carries the rule in the welcome's ruleset; the server lands the
  craft and sends the transform.

## Amendment, 2026-12-08: Classic lands them too (`RULE` 128)

The owner, checklist 4, D12, whether Classic should land the craft on the
ground as Enhanced does (`RULE` 121): **"Yes."** A departure he chose for
Classic in words.

**From `RULE` version 128 Classic's column of `landing` is `OnGround`**, as
Enhanced's. Version 128 appends no byte; nothing in `mercs_sim::path_ground`
or the recovered end in `path_motion.rs` changes.

- **Before** (121 to 127): Classic left the craft where its task ended, 4.4
  to 4.9 m over the plane (both builds' end). **After**: it comes to rest on
  the ground, which under Classic is the flat floor or a terrain sheet (no
  relief).
- **A career** saved before 128 that is Classic but for the end it stored
  (its column then) takes the landing and still reads as Classic
  (`save::take_corrections`, `classic_landing_of`); one whose other rules
  are not Classic's keeps what it stored. **A recording** replays as flown:
  a Classic one made from 121 to 127 hovers.
- **The lever**: `MERCS_LANDING=hover`, and `classic`, keep their meaning
  (both builds' end); under Classic they make the flight Custom, which is how
  the hover is flown for a comparison. `ground` or `on` is both columns.
  `preset_restart`'s Classic list and the launcher's Classic block no longer
  set `MERCS_LANDING`.

**One landing under Classic** (`ships_come_to_rest` with
`LANDING_PRESET=classic`, `rec2scn1`'s four `V_BDROPE`; the highest foot's gap
to the ground at rest, Classic before 128 against Classic from 128):

| Ship | Classic before 128: every foot over the plane | Classic from 128: every foot | Settles |
| --- | --- | --- | --- |
| `REC2ARE3` | +4.88 m | 0.00 m | 0.35 s after its task ends |
| `REC2ARE4` | +4.56 m | 0.00 m | 0.35 s after |
| `REC2ARE5` | +4.39 m | 0.00 m | 0.35 s after |
| `REC2ARE6` | +4.39 m | 0.00 m | 0.35 s after |

Under Classic the ground is the flat floor, so all thirteen feet of each ship
come to rest at once (no slope), at no more than the speed its last stretch
came down (0.082 to 0.092 m a tick, as hovering), and none goes into the
ground on the way. `REC2ARE4` and `REC2ARE6`, which under Enhanced's relief
stood in the ground, hover over Classic's plane like the other two before 128.
