# ADR 0248: A named craft flies its leg through the route table's waypoints, Enhanced

- Status: **Built**, 2026-12-08 (branch `fleet/wr6-route`). **Unflown.** `RULE`
  126, Enhanced's column only.
- The owner, after flying `sig3scn1` on checklist 4: "the pirate dropship on
  sig3scn1 scrapes along the canyon wall on it's way to Nav Alpha. We should
  probably fix that and get it to fly a bit higher and properly in the
  middle of the canyon on it's way to Nav Alpha." Shown the diagnosis's plot
  with a line down the canyon's centre: "That proposed path at the centre of
  the open canyon looks good to me. That's what we'll use."
- The diagnosis: world-remake-6's `d-sig3-drop` (notes
  `wr6-d-sig3-drop.md`, plot `plot-plan2.png` on the share).
- Related: [ADR 0237](0237-an-ai-mech-keeps-off-a-ground-vehicles-path.md)
  (`RULE` 116, whose place beside a vehicle's path is swapped into the
  manoeuvre layer's drive the way this rule swaps a waypoint into the
  pursuit's); `mercs_sim::craft_course` and `mercs_sim::craft_climb` (R13's
  corrections to the same craft's steering and height).

## In short

`sig3scn1`'s pirate DropShip is no path task: it is AI actor slot 1
(`DROPZ`, raw class 8, 79 m across the wings), in go-direct (state 8) to its
goal, navigation marker 14 (Nav Alpha), from tick 25,522. Both builds' pursuit
flies it at its goal's bearing, a straight line at 74 m/s and 26.35 m over
the floor plane, and that line runs along the canyon's right-hand wall: a
wing is inside the rock for 13.0 s of the cruise over the remade canyon
(27.95 m deep), and for 17.8 s over the original's own under Classic (28.53
m). The straight line is the original's.

**From `RULE` 126, under Enhanced, a craft the route table names flies its
leg through the row's waypoints, in order, before it takes up its own
pursuit of the goal.** `sig3scn1`'s and `sig4scn1`'s DropShip fly the line
down the middle of the canyon; `sig4scn1`'s 7 m higher, over its own
relief's hills.

## The rule

`mercs_sim::craft_routes::CraftRoutes`, `RULE` version 126, one byte after
125's:

- **`Straight`**: both builds'. Classic's column, every recording made before
  126 and `MERCS_CRAFT_ROUTES=straight` (or `original`, `classic`, `off`).
- **`Routed`**: Enhanced's column (`MERCS_CRAFT_ROUTES=routed`, `route` or `on`).

**The table** (`craft_routes::TABLE`, above the recovery in its own file): a
row names a scene, the craft by AI slot and chassis, the leg by the marker its
go-direct order drives at, the waypoints (metres, the scene's frame) and a
lift. At load (`install_world`) each row of the scene is checked against the
actor in its slot: a missing slot or another chassis is refused and logged
(`craft routes: ... REFUSED`), never flown. `sig3scn1`'s and `sig4scn1`'s
rows: slot 1, `dropz`, marker 14.

**How it steers.** In go-direct, the generic handler resolves the working
target as before and, for a craft with a leg to that marker and a waypoint
still ahead, hands the recovered pursuit driver (the avoidance pass, then the
throttle, then the yaw) the next waypoint's bearing and, as the distance, what
the route still runs to the marker. Nothing in the driver is edited. A
waypoint is behind the craft once it is within 40 m of it
(`ARRIVAL_RADIUS`) or past the line square to its leg there. Its arrival at
the marker is the rule layer's own, on the marker (400 m), as before; its
other legs are untouched.

**The lift.** A row may raise the craft's cruise (`Row::lift`, metres). Raw
class 8's height is the recovered controller's equilibrium over the floor it
settles on; while the leg is flown the craft's wrapper settles it over a floor
raised by the lift and hands the controller its heights less the lift
(`MechState::craft_lift`, set by the runtime every AI update: the row's lift
in go-direct to the leg's marker with a waypoint ahead, 0 otherwise). The
controller (`movement::classic_class8_vertical_step`) is not edited: it holds
its own cruise, that much higher, and climbs and comes down at its own rate.
At 0 the arithmetic is the recovered rule's exactly.

## The route

The line the owner accepted, in the scene's metres, at the craft's cruise:
(2496,-1288) (2432,-1501) (2374,-1671) (2241,-1862) (2064,-2057)
(1882,-2246) (1793,-2351), then **(1636.5,-2612.7) in place of his
(1663,-2500)**. Flown, his eighth point turned the craft 33 degrees over the
canyon mouth's 4 to 6 m rise. A class 8 craft's turn drops its throttle
(any bearing error past 2.5 degrees takes the yaw command past the linear
window), so it climbs and pitches 8 to 10 degrees, and its tail came within
13.28 m of the ground. The moved point lies past Nav Alpha's arrival circle
on a 10 degree bend at the seventh, so the craft reaches the marker on its
way to it and makes no turn over the rise. (A trial along his own last leg,
(1615.5,-2554.5), flew with no turn and its belly at 15.19 m: within the
limit by 0.19 m, over the same rise.)

## Measured

The probe (`route\probe`, lane d-sig3-drop's `drop` mode on this branch):
the craft flown with the player standing, its hull (the `DROPZ` model's
triangles sampled every 8 m) against the support every 18 ticks over the leg
to Nav Alpha (from its wake to its arrival). "Sheet": the nearest support
polygon to a hull point outside the rock; "belly": the lowest hull point over
the ground's top under it, at cruise.

| Flight | In rock | Deepest | Nearest sheet | Belly | Cruise | Arrival |
|---|---|---|---|---|---|---|
| `sig3scn1` Enhanced, straight (his flight) | 13.0 s | 27.95 m | 0.00 m | in the rock | 26.35 m | 162.33 s |
| `sig3scn1` Classic, the original's canyon | 17.8 s | 28.53 m | 0.00 m | in the rock | 26.35 m | 162.89 s |
| `sig3scn1` Enhanced, routed | 0 | 0 | 47.46 m | 17.76 m | 26.35 m | 164.31 s |
| `sig4scn1` Enhanced, straight | 13.0 s | 27.95 m | 0.00 m | in the rock | 26.35 m | 162.33 s |
| `sig4scn1` routed, no lift | 0 | 0 | 47.46 m | **8.03 m** | 26.35 m | 164.31 s |
| `sig4scn1` routed, lift 7 m (the row) | 0 | 0 | 51.82 m | 15.03 m | 33.35 m | 164.31 s |

- The routed `sig3scn1` craft keeps 140 to 165 m from either wall at its
  height (half its span is 39.4 m) and within 8 m of the open width's centre
  (median; 15 m at the 90th percentile) through the canyon.
- **`sig4scn1`** places the same craft in the same slot on the same leg, and
  its flight equals `sig3scn1`'s to the centimetre; its walls are the same
  sheets, but its floor is its own: its relief stands hills of 6 to 17 m
  across the middle third of the canyon, where `sig3scn1`'s floor lies at
  -11 to +6. At its own cruise the routed line comes within 8.03 m of them
  (3.9 s under 15 m); the straight line within 2.87 m, beside its 13 s in the
  wall. Lifts of 7, 8, 9 and 10 m gave bellies of 15.03, 16.03, 17.03 and
  18.03 m (the cruise moves by the lift exactly); 7 m is the least whole
  lift that holds 15 m. It reaches 33.35 m on its descent from its start at
  141.0 s by 143.7 s, 3.7 s before the first hill (147.4 s; the last is
  passed at 156.0 s), and keeps it to Nav Alpha, where its own rule takes it
  up to 63.85 m as before. The lift changes no arrival.
- Its second leg, to Nav Beta (marker 15), flies straight and at its own
  cruise as before, clear (sheet 43.2 m, belly 21.8 m); routed it starts 2.0
  s later from 255 m further south-east and arrives 1.7 s earlier (206.06 against
  207.75 s).

## What else moves in `sig3scn1`

The DropShip's arrival at Nav Alpha (group 2 record 2, kind `0x100`)
**decides the mission**: record 4 (kind `0x10000`, mandatory) succeeds with
it and the mission ends, successful. Routed, the craft arrives 1.98 s later
(tick 29,741 against 29,383 in his flight), so the mission ends 1.98 s later.
The objective "Defend Pirate Drop-Ship" holds the craft's survival over a
longer leg down the open middle (a shot can now reach it from the canyon
floor on either side); nothing else waits on its place. The trigger that
wakes it (group 2 record 1, at 141 s) is untouched.

## Elsewhere

- **`dou1scn1`**: its path task 0 (`DOU1ARE2` #1, `S_1CRIER`) crosses a
  remade sheet for 8.8 s (28.4 to 56.4 s), 12.50 m deep at the most (55 of
  6,787 hull points, at 55.4 s, (935, 108, -340) m), and **the original's
  terrain for 11.7 s, 11.02 m deep (465 points)**: the original's too. Not
  rerouted (not asked).
- **`dow2scn1`**: its actor 4 (`AIRCRFTC`, class 8) is parked at its start
  1 cm from the remade sheet beside it; the 8.44 m under a support polygon at
  140 s is the same over the original's terrain: not the sheets. Not
  rerouted.

## Tests

- `craft_routes`'s unit tests: a row flies only the actor it names (another
  chassis or an empty slot refused); the leg steers at each waypoint in turn
  and lets go once every waypoint is behind it.
- The client's `r126_route_tests` (archive, the remade sheets):
  `sig3scn1` under Enhanced, the player standing: seven waypoints behind it at
  Nav Alpha, no hull point in rock, the nearest sheet 40 m or more, the belly
  15 m or more, level at 26.35 m; `sig4scn1` the same at 33.35 m; a recording
  at version 125 and Classic fly the straight line, the wing in the rock.

## Checks

All in the release profile, at `927579556`:

- The rule's own test, `r126_route_tests` (his relief recipe, 11, pinned; a
  sample every 18 ticks): `sig3scn1` routed 0 samples in rock, nearest sheet
  47.46 m, belly 17.76 m, 26.35 m, Nav Alpha at tick 29,741; `sig4scn1` 0,
  51.82 m, 15.03 m, 33.35 m; recorded at 125, 131 samples in rock, tick
  29,383; Classic, 176, tick 29,484. Exit 0.
- `cargo clippy --workspace --all-targets -- -D warnings`: exit 0.
- The fleet's `sp` phase: 11 of 11 replays match every checkpoint; the soak's
  fingerprint `0x59a0704d2ca632d2` is unchanged (its harness runs `Straight`).
- The touched crates' tests: `mercs-sim` 1,400, `mercs-campaign` 284,
  `mercs-shell` 89, `mercs-session` 2 (60 archive tests ignored), the
  client's 1,900 (297 ignored); all exit 0.
- **His recording** (`fleet-e-sig3scn1-20261207-203202`, version 121)
  replayed pinned on this build: every one of its 164 checkpoints matched.
  Moved on to 126 with the route on (122 to 125 at their rules before): it
  drifts at 142.0 s as the ship leaves the line (141 checkpoints matched
  before), the mission ends at tick 29,744 (164.3 s, 1.99 s later),
  successful, the same debrief, the same damage to him (armour 191.4); the
  ship's trace equals the probe's routed flight to a tick's travel (0.40 m),
  so the table above is his flight's.
- `missile_juke`'s `the_ais_guided_missiles_at_the_player`, alone, on
  `sig3scn1` (`JUKE_AI_SCENES`): exit 0 (Classic stand: streak 0 of 4,
  unguided 0 of 12; Enhanced stand: streak 1 of 2). Its fights last 120 s
  and the DropShip wakes at 141 s, so the rule cannot reach them; not run
  against the base.

## Seen in the client

The diagnosis's two cameras on this branch's release build, the straight
line (`MERCS_CRAFT_ROUTES=straight`, the same frames as the diagnosis's) in
row one and the route in row two, at tick 28,598 and (from behind, where the
routed ship has not yet come into view at 28,598) 29,141:
`<imports-share>\remake\world\world-remake-6\route\sheet-sig3-drop.png`. Straight, the ship's wing is in the wall; routed, it passes the side
camera mid-canyon with its shadow on the floor and the wall clear behind it,
and from behind it is out in the middle of the canyon.

## For the owner

- **Classic too?** Classic keeps the straight line, the wing in the
  original's own canyon wall for 17.8 s.
- `dou1scn1`'s Crier and `dow2scn1`'s aircraft, above: not rerouted.

## Consequences

- Every recording made before 126 replays the straight line; the soak's
  harness runs `Straight`.
- A net game carries the rule in the welcome's ruleset.
