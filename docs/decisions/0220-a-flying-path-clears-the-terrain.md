# ADR 0220: A scripted flight authored through the terrain is lifted over it, both presets

- Status: **Built**, 2026-11-25 (branch `fleet/fixes-32`). **Unflown.** `RULE`
  109, both presets.
- The owner's words (his checklist 30 notes, 2026-11-24, of `dou1scn1`): "the
  dropship flies directly through the mountains, that may be it's path in
  the original game, but we'll need to fix it for the enhanced version and
  possibly classic as well, as it reads like a bug if it goes directly
  through a mountain in classic as well." Asked how, with the options
  written out: "General rule" (every flying scripted path holds a margin
  over the terrain under it, smoothed); Classic: "Classic too". Checklist
  31, of the same ship: "the moving dropship also has a shadow cast beneath
  it (possibly actual geometry placed beneath it or a sheet layered on the
  ground, either way we should remove it in enhanced mode). The same
  dropship also casts this shadow on rec2scn1". Asked what that sheet does
  under Classic when the ship is lifted: "Stays on the floor".

## In short

**The original flies three scripted craft through mountains, and so did
this project.** A path task writes its path's point to its object with no
question asked of the ground. `dou1scn1`'s carrier is authored on a
straight line 30 m up through two mountains and spends half a minute
inside them; `dom1scn1`'s passes 37 m under a summit; `lut4scn1`'s first
fighter ends its path inside a hill and flies on through it.

From `RULE` 109 a path that flies and is authored through a terrain sheet
carries a **lift**: the craft rises before the slope, crosses 20 m clear of
the rock under its whole footprint, and comes back down to its authored
line. Its timing, its heading and its end are the original's. Every other
scripted object in the archive is carried exactly as before.

The carrier's black shadow sheet stays on the floor where the archive lays
it, and a view that casts real shadows does not draw it.

`MERCS_PATH_CLEARANCE=authored` and every recording made before `RULE` 109
keep the authored paths.

## What was measured before anything was built

The census (`mercs-app`'s `tests/integration/path_clearance.rs`, against
the archive) builds the rule's profile for every path task of the 108
mission scenes and flies each lifted one tick by tick, held and as
authored. **87 path tasks.** What they are decided the rule's shape:

| What | Where | How it is authored | So |
|---|---|---|---|
| A carrier through two mountains | dou1scn1 | its line 68 m under the surface, its footprint 90 m, 33.7 s inside | lifted |
| A carrier under a summit | dom1scn1 | 37 m under, 49 m by its footprint, 3.0 s | lifted |
| A fighter into a hill | lut4scn1, the first of three | 40 m under at its end and on its fly-on | lifted |
| Trucks, cars, taxiing craft | 25 paths | never 10 m off the floor; med1scn1's trucks drive 20 to 39 m under a mountain, through its tunnel | not flyers |
| Beams, smoke, explosions | 19 paths | no collider; sol1scn1's lasers sweep 10.7 m under a sheet | not craft |
| A wreck's wing | lut2scn1, lut5scn1 | authored to 50 m under the floor | left |
| A shot-down hull and wing | lut2scn1, lut5scn1 | come to rest 2.2 and 2.8 m inside their hill | left: they crash there |
| Craft standing on a sheet | buz1scn1's six fighters, sig1scn1's, wol1scn1's DropShip | 0.3 m inside, or 1.5 m over | left: they stand there |
| A carrier among its cages | spa2scn1 | its line clear by 22 m; a deck's lip 13 m over it inside its footprint | left: lifted, it would leave its cages |
| Craft that pass close | lut4scn1's third fighter, wol1scn1's helicopter | clear by 5 and 6 m | left |
| A carrier that hangs in one place | rec2scn1 | two points in one place | goes nowhere |

The first cut of the rule held the margin on every flying path. It raised
spa2scn1's carrier 33 m off its choreography, the third fighter 14 m, and
six standing craft by centimetres. None of those is the fault he saw, so
the rule is narrower than its first wording: **it mends a path the archive
flies through terrain, and nothing else.**

**The owner, shown the results and told of the narrowing** (2026-11-25):
"RULE 109's results look good to me. spa2's carrier should get an exception,
near-miss fliers get an exception, as long as they don't actually collide."
So the three numbers stand (20 m, 1 in 4, 100 m), and the exceptions are
checked by what he asked: every flyer the rule leaves alone is flown with
its own hull, every vertex of its colliders, against the terrain. **Of the
37, none collides.** One has a vertex under the terrain at all: sig1scn1's
fighter, 0.3 m into its apron while it stands and taxis, as authored.
spa2scn1's carrier never touches: the deck's lip is inside the 80 m disc
the rule would have held clear, not in the hull's way. The census asserts
it (no exempt hull more than 5 m in the terrain).

## The rule

`mercs_sim::path_clearance`, whose module comment is the specification.

**Which paths.** A path task is lifted when

- it flies: a point of it is 10 m or more over the floor plane, none is
  under it, and its first point is not under a surface;
- its placement has a collider (a beam or a card cannot be flown into
  anything);
- and **its own line passes more than 5 m under a terrain sheet** somewhere
  along it, the fly-on of a one-shot included.

**Terrain** is the static kind-5 polygons a Mech stands on
(`SupportSurface::terrain_top`): not a building's box, not something
another path task moves, not the floor plane, and not the Enhanced relief
(below).

**The lift**, worked out once a path (`Profile::build`), a station every
5 m along it:

1. the highest terrain across the footprint's width at each station, and
   over the whole footprint at each of the path's points; the footprint is
   the furthest reach of the placement's colliders about its node, 80 m at
   most (the carrier's is 55 m);
2. where that stands more than 5 m over the node, the station needs the
   terrain's height and the margin, less the authored height; elsewhere it
   needs nothing;
3. the need is spread 100 m each way, held to a slope of 1 in 4 in both
   directions, and averaged over 100 m each way.

The result is never under the need: after the spread every station within
100 m of a station holds at least that station's need, the slope limit
only raises, and the average is of values none of which is under it.

**The margin** is 20 m, less where the path's own points were given less:
each point keeps the clearance its author gave it, up to 20 m, and between
two points the margin runs evenly. A point authored inside the terrain was
not placed there on purpose and holds the 20 m. In the archive every
lifted path holds 20 m throughout.

**In the step** (`MovingPlacement::step`) the lift is read where the eased
placement is, which trails the path's point (a fighter at 400 m/s by over
100 m), and added to the carried transform's height. Nothing else of the
transform changes, so the colliders, the hit box, the surface a Mech can
stand on, the plumes and the sounds all go with the hull.

The three numbers (20 m, 1 in 4, 100 m) are `Tuning::RULE`.
`MERCS_PATH_MARGIN=<metres>[,<slope>[,<ease metres>]]` flies others, to
choose them by; a recording does not carry it.

## What it moves

The census under the rule, each path flown to its end and 60 s on:

| Path | As authored | Held |
|---|---|---|
| dou1scn1's carrier | 90.4 m under the surface at worst, 33.7 s under it | 19.2 m clear at worst, never under; lifted by up to 110.3 m over 1,804 m of its path, 3.2 cm a tick at most |
| dom1scn1's carrier | 49.4 m under, 3.0 s | 19.6 m clear; up to 69.1 m over 1,220 m, 13.7 minutes into the mission |
| lut4scn1's first fighter | 43.4 m under, 0.3 s of its path and then its fly-on | 20.0 m clear; up to 63.4 m over 955 m |

(The measure asks the terrain at 17 points of the footprint, the profile
along lines 5 m apart, so a "20 m" reads as 19.2 where a crest lies
between them.)

**The other 84 path tasks are carried exactly as before**: their profile
holds no lift at all.

## The carrier's shadow sheet

`S_1CRSDW` is a flat black sheet, 101 by 110 m, hung 30 m under the carrier
`S_1CRIER` so that it lies on the floor while the hull flies at 30 m: the
original's shadow. It is a node of kind 0, so it is also **a collider and a
surface a Mech stands on**. Five carriers have one: three on a path task
(dou1scn1, dom1scn1, rec2scn1) and two standing (rec1scn1, sur1scn1). No
other craft in the archive carries a shadow sheet
(`world_repairs::GROUNDED_SHEETS`; every `OBJ` record scanned).

- **It stays at its authored height** when its hull is lifted
  (`MovingCollider::grounded`, `MovingPlacement::grounded`), in the
  simulation and drawn: on the floor over open ground, as the original
  draws it, and inside the mountain while the ship crosses one. Lifted
  with the hull it would have been a floor in the air.
- **A view that casts real shadows does not draw it**
  (`Client::modern_shadows`; `grounded_sheet_faces` in `world_seen` and the
  target pane), moving or standing: under them it lay under the real
  shadow and cast one of its own. Classic, and Enhanced where it falls
  back to the draped shadows, draw it as the original does. Its collider
  is the same either way.

## Why the relief is not counted

Under Enhanced the ground relief is terrain too, and on some maps it
stands far higher than a low flight (iva2scn1's reaches 195 m). The relief
answers for path tasks its own way: it keeps a level corridor along every
path's route (`mercs_app::relief_masks`). Counting it here as well would
lift every taxiing craft off a ground the corridor is meant to keep flat.

**That corridor is laid mirrored in z** (measured 2026-11-25: the mask is
handed a path's points without the z flip the placement makes,
`relief_masks.rs:157-170`). On the seven scenes measured, recipe 9 at the
flown scale, the mask is level along every route taken with z as authored
and not along the routes the nodes really take: iva2scn1's second truck
runs 4.1 m under the relief, med1scn1's fifth 27.9 m, wol2scn1's 9.1 m,
bet2scn1's cars 7.8 m; the relief under dou1scn1's carrier reaches 4.7 m,
25 m under it. Mending it is a new relief recipe, since the relief is
simulated ground and a recording pins its recipe. **The owner, shown the
measure** (2026-11-25): "I'm not too worried about it at the moment. I
don't think it's a big issue overall so we'll put it on the backburner for
now." So no recipe is taken, and a scripted vehicle can still drive into
the relief under Enhanced.

## Off by default in the simulation, on in a flight

`MissionRuntime::path_clearance` is `Authored` by default, so the soak, the
harnesses and every recording made before `RULE` 109 step as they did. A
flight's rules set it (`mercs_session::assembly::install_world`): `Held` in
both presets' columns, the authored path for an older recording and under
the lever. The profiles are made there, at load, against the terrain just
installed; a runtime nobody prepared makes them on its first step.

**A profile is its terrain's.** The client installs the remade mountains'
collision after the world's, so the support carries a stamp of its
polygons (`SupportSurface::terrain_stamp`) and the runtime makes every
profile again when the stamp is another
(`MissionRuntime::prepare_path_clearance`). On dou1scn1 the carrier's lift
is 110.3 m at most over the archive's mountains and 108.1 m over the ones
made anew. The first filming found this: the lifts under Enhanced were
Classic's to the decimal.

A net game's server lifts its tasks and sends the lifted transform, which
a client presents as it is.

The fight suites of the archive fly the simulation's defaults, so their
passing says nothing of this rule.

## Not built

- The craft is not pitched as it climbs: it rises level.
- A net game's client does not know the lift, only the lifted transform,
  so on a client the shadow sheet rides with its hull. No carrier flies on
  a multiplayer map today.
- A path that passes under an arch or a bridge on purpose would be lifted
  over it. The archive has none.

## Checks

On `fleet/fixes-32` (2026-11-25; the commands are in the session's log,
`<lane-notes>\fixes-32.md`):

- **The census under the rule**, against the archive
  (`path_clearance::every_path_task_under_the_clearance_rule`, an ignored
  test): 87 path tasks; 3 lifted, 37 that fly and are clear, 25 on the
  ground, 19 with no collider, 2 under the floor, 1 that goes nowhere; the
  three flown held and as authored, the figures above; the slowest scene's
  profiles made in 4 ms.
- **The simulation's own tests**: the profile (`path_clearance::tests`,
  nine), the lift in a task's step, the terrain query and its stamp.
- **Filmed in the client on dou1scn1** (the review probe's clip, 18 frames
  5 s apart, `MERCS_REVIEW_PATHS=1` printing the ship's place, lift and
  clearance with each; held against `MERCS_PATH_CLEARANCE=authored`, the
  same cameras): under Enhanced on the mountains made anew the ship is
  24.0 m clear of the terrain at its nearest frame where the authored path
  is 79.1 m under it; under Classic on the archive's, 21.4 m where 88.9 m
  under. Classic's shadow sheet lies on the floor under the lifted ship;
  Enhanced draws none.
- **The fleet's checks** on `3060d31d`: clippy and fmt clean, 5,196 tests
  passed and none failed, 11 of 11 replays matched every checkpoint, the
  soak's fingerprint unchanged (they fly the authored paths: a recording
  pins its ruleset and the soak the simulation's default).
- **Not checked**: the archive suites (a simulation crate changed, so the
  full suites are due before a flight build). dom1scn1 and lut4scn1 were
  flown in the census, not filmed. No flight.

## Amended 2026-12-08: relief recipe 12 lays a driving corridor where the vehicles drive, by a lever

*Why the relief is not counted* above found the corridor laid mirrored in z
and left it on the owner's word. Since then `RULE` 114 (ADR 0235) rests a
scripted ground vehicle on the relief, so the mirror shows: med1scn1's
trucks climb the cliffs. Of that he said (checklist 3) "For the scope of the
mission, I think our fix is good enough and otherwise, this result is
fine", and "Yes" to the corridor laid where the vehicles drive (asked again
on checklist 4: "Yes."). So the mend is built as **a relief recipe he can
fly and compare, never the default.**

**The cause** (lane wr5 d-corridor, seen): `relief_masks::from_world` lays
each path task's points as `space.apply([x, y, z])`; the simulation drives
the node at `space.apply([x, y, -z])` (`MovingPlacement::placed_point`).
All 87 path tasks of the 25 scenes that have any are mirrored, since the
mask's first commit (`bd48cc08`, 2026-10-03). No MercNet map has a path
task.

**Recipe 12** is recipe 11 with one difference: the corridor of a path task
that drives (`path_ground::drives`, the simulation's own test) and whose
route has length is laid at the points the simulation drives, through
`placed_point` itself (`relief_masks::mask_inputs_under`, over
`MissionWorld::path_placements`, the builder `install` uses). A flying
route's strip and a stationary task's stay where recipe 11 lays them. Seven
scenes change: bet2, iva2, iva4, med1, tra3, wol2, wol4. The readers of the
routes take the installed recipe: the relief's install, the client's
dressing (its keep-clear strip), `world-sheet-check --recipe`,
`relief-preview` and `river-preview` by their `--recipe`.

- **A lever only**: `MERCS_RELIEF_RECIPE=12`. `Recipe::CURRENT` stays 11.
  A recording made under 12 carries 12 in its header and replays under it.
  No rule number and no ruleset change: a recording pins its relief recipe,
  and the soak flies no relief.
- **A net game** takes the match settings and no lever
  (`net_game::a_net_game_takes_the_match_settings_and_no_lever` sets
  `MERCS_RELIEF_RECIPE` among them), and no MercNet map has a path task.

**Measured** (a scratch probe over the session's own assembly, Enhanced,
strength 20; `<lane-notes>\wr7-corridor.md`):

| scene | driving routes laid | worst tilt, recipe 11 | recipe 12 | ground changed by > 1 m |
|---|---|---|---|---|
| med1scn1 | 6 | 55.3° (lifted up to 67.9 m) | 0.0°, lift 0.00 | 1,004.8 ha, up to 78.7 m |
| bet2scn1 | 2 | 21.0° | 0.0° | 164.4 ha |
| tra3scn1 | 6 | 13.5° | 0.0° | 457.1 ha |
| wol4scn1 | 1 | 36.8° | 0.0° | 101.3 ha |
| iva4scn1 | 3 | 21.9° | 0.0° | 234.5 ha |
| iva2scn1 | 3 | 20.1° | 0.0° | 198.0 ha |
| wol2scn1 | 1 | 19.1° | 0.0° | 168.5 ha |

**Recipe 11 is byte for byte**: the relief's tile heights within 5 km
(FNV-1a over their bits, built as the session installs it) on the seven
scenes and on lut2scn1 (flying routes), tra2scn1 (driving tasks that do not
move) and sig2scn1 (no task) are equal built from `aa5b2554e` and from this
change; under recipe 12 the last three keep recipe 11's hash. The test
`scripted_ground::recipe_12_lays_the_corridor_where_the_trucks_drive`
holds med1scn1's six trucks (off the driven points and up to 55.3° under
11; at the driven points, tilt 0 and lift 0 under 12), and lut2scn1 and
tra2scn1 as recipe 11 lays them.

**Checked** on `fleet/wr7-corridor` (`d1e4f28a`; the commands in
`<lane-notes>\wr7-corridor.md`): clippy over the workspace's targets with
warnings denied, clean; the tests of mercs-terrain, -app, -session,
-remake and -tool, 484 passed, none failed; the client's suite, 1,909
passed, none failed; the fleet's `sp` phase, 11 of 11 replays matched every
checkpoint and the soak's fingerprint `0x59a0704d2ca632d2` unchanged;
`world-sheet-check --outline new` on med1scn1's six package folders, exit 0
under both recipes, every sheet seated as before (only the control without
the sheets moves). In the client (the shading review, the launcher's dry
run, build `wr6-1-b469ecce` for recipe 11): med1scn1's fifth truck at tick
14,845 is inside the cliff under recipe 11 and on level ground under 12
(`<imports-share>\remake\world\world-remake-7\corridor\sheet-med1-corridor.jpg`;
bet2scn1 beside it). Seen under 12: med1scn1's hill keeps its cliff line
but the line stops short where the corridor crosses it. **Not checked**:
the archive suites; no flight.
