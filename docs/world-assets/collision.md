# The remade terrain sheets' collision (W5)

Stream W's fifth task (design plan, *W5*): under
the ground relief rule, a remade terrain sheet (W3s, [sheets.md](sheets.md))
collides as it is drawn, in its original's place; with the rule off the
original's collision stands and, by default, the original is drawn too. The
decision is [ADR 0049](../decisions/0049-world-assets-remade.md), section 7.
Built and measured on 2026-10-03/04 against the reference archive and W3s's
packages (`imports/remake/world/w3s/detail-2026-10-03a/packages`). **Nothing
here is flown.**

```text
MERCS_RELIEF=1 MERCS_WORLD_ASSETS=remade \
MERCS_WORLD_ASSETS_DIR=<W3s's packages> mercs-client sig2scn1 --mech catapult
```

## What collides, and when

Under **all** of: the relief rule on (`Rules::ground_relief`, G3, ADR 0048;
`MERCS_RELIEF` for a flight), `MERCS_WORLD_ASSETS=remade` (the owner's
answer 6 to wave 2: the world assets stay a lever), and the sheets' lever
not `never`, every remade sheet package found under the packages' folders
that pairs with the mission's archive collides in its original's place.
Otherwise nothing changes: the rule off, the lever off, or no package.
**Structures keep their original boxes in every case** (ADR 0049, section
4).

What the simulation holds for a swapped sheet (`mercs_app::sheet_collision`):

- **the support**: the original placement's triangles taken out of the
  support polygons (as a multiset of their exact bits, so nothing else is
  touched), the remade sheet's in; the relief under the support is kept;
- **the scenery**: the original placement's one kind-5 target becomes the
  remade triangles **in chunks** of at most 4,096 (`CHUNK_TRIANGLES`), each
  a kind-5 target contributing support, its box the chunk's corners with a
  unit of slack and its sphere the box's. The first chunk takes the
  original target's index, so every index the world installed (a static's
  link, a subtree's colliders) keeps its meaning; the others follow the
  world's targets, carrying the original's static link, and a subtree that
  held the original holds them all.

**Nothing inside `mercs-sim` changes**: the triangles arrive as ordinary
kind-5 polygons, as G3's relief tiles do. **Nothing in a mission crate reads
a package**: the client reads it (the same reader that draws it,
`world_assets::read_package`) and hands `mercs-app` each sheet's triangles in
its blocks' own archive units.

**Paired and proved.** A sheet pairs with the archive's `POLY` of its name
and geometry key; each placement of that `POLY` must be placed as kind 5, not
moved by a path task, have exactly one kind-5 target in the world, and that
target's triangles must be the original's placed by the placement's own
matrix and build scale **to the bit**; every block the world draws must have
a remade one. A sheet with any placement refused keeps the original's
collision everywhere, so no sheet collides half remade. The remade triangles
are placed by the same arithmetic (`place_point`, the build scale then the
`f64` matrix, rounded) as `world_assets::place` draws them.

**The masks stay the original's.** The relief is installed first, its masks
built from the archive's sheets (`relief_masks`, from the world, never the
runtime), so a remade border meets the relief at zero exactly as W3s proved
(`world-sheet-check`).

**Facing.** A shot meets a polygon only from the side its winding faces.
The packages keep the original's winding (W2's export keeps it, W3s's carve
moves vertices only): from in front of a sample of every remade triangle on
sig2scn1, a ray back along its facing meets the original's surface from the
front 81,009 times and from behind 178 (the folds of a carved step), on all
nine sheets (`sheet_collision::tests::the_remade_sheets_face_where_the_originals_face`).

## Determinism: the flight records what it collided with

The packages are on the share, not in git, so a flight's collision must not
rest on a machine happening to hold them. The options:

| Option | What it costs |
| --- | --- |
| **The flight records its sheets (built)** | A recording's header carries every remade sheet it collided with: `POLY`, geometry key, the digest of its collision triangles (`mercs_assets::geometry_key::collision_digest`, SHA-256 over every corner's bits, in order and winding), its triangles, placements and chunk size. A replay pins that set and collides with exactly it, whatever its own levers say; a recorded sheet it cannot find with the same digest **refuses the replay** with the reason and the folders it looked in. A recording with none (every one made before W5, and every one with the rule off) flies over the original's sheets. A recording with sheets is format 2, so a client older than W5 refuses it rather than drifting. No `Rules` change, so no ruleset version. The cost: a replay of such a flight needs the packages. |
| A `Rules` field naming the set, or a package release | The set travels in the career save and the `Launch` too (ADR 0019's whole list, a ruleset version), so a future shared game agrees on it before it starts. The same refusal when a player lacks the packages; worth it once packages ship with releases. |
| A committed collision mesh | sig2scn1's nine sheets are 1.38 million triangles, about 50 MB of positions, and every other map's sheets would follow; a reduced mesh small enough to commit would no longer be the drawn surface, which is the point of W5. |
| Regenerated at load from the committed recipes | The carve is a Blender pass (NumPy noise over a refined mesh); a Rust port that matched it to the bit is a project of its own. |

**The chunks are part of the collision.** An AI's avoidance probe meets a
chunk as one obstacle and steers by its box's middle
(`ActorObstacles::probe` in `mercs-sim`), as it does a relief tile, so
another split or limit can fly another fight: on sig2scn1's fight, chunks of
4,096, 1,024 and 16,384 fly the same fight, where the first split tried
(halves along the longest side) at 512 parted from 2,048's at tick 12,000.
So a recording carries its chunk size and a replay chunks as it did; the
split is pinned by a test (`the_chunking_is_pinned`), which must fail before
it can change.

## Drawing follows collision (the owner's answer 7)

`MERCS_WORLD_ASSETS_SHEETS` now defaults to **`relief`**: a remade sheet is
drawn exactly when the flight collides with it, so with the rule off the
original is drawn (and collided with), and under it the drawn surface is the
surface a shot stops on and a Mech stands on. `always` (W4's old default)
draws every package found whatever collides, a review lever; `never` draws
structures alone and collides with no remade sheet. A replay collides with
its recording's sheets whatever its levers say, and draws them where the
lever is on; with the lever off it draws the original's over the remade
collision, as a flight on the CPU stage does.

**Only the GPU world draws a package** (W4). With the CPU stage chosen and
the lever on, the flight still collides with the remade sheets under the
rule, and the log says the stage draws the archive's: the drawn and the
collided surfaces part there (*Open questions*).

## The probes

`--probe sheet-stand|sheet-shot|sheet-climb` (and `all` when
`MERCS_WORLD_ASSETS=remade`; named without the lever, they fail). Each pins
the relief rule on at the relief probes' strength, finds the remade sheets
the flight draws, and checks each is in place of the original's collision.

- **sheet-stand**: every 16 m over every drawn sheet where the sheet is the
  highest surface, the support equals the drawn height (the drawing's own
  triangles, `world_assets`' faces): 22,965 points, largest difference 0.00
  cm; the original's surface stood up to 122 m above the drawn one there (a
  steep wall carved back). Dropped 4 m above the walkable spot carved
  deepest, the Mech lands on the drawn surface and stands on it to the
  centimetre, where the original's surface was 54 m above (it would have
  stood on the floor).
- **sheet-shot**: a ray cast as a shot is at the deepest carving (23.6 m
  behind the original's surface on `TL1SIGCD`) stops on the drawn surface,
  where against the original's target it stops 22.5 m out; and the player's
  own shots, fired level from 60 m at a carving 14.6 m deep at a cockpit's
  height, are seen up to 1.6 m behind the original's surface (the gully's
  sides take most of them).
- **sheet-climb**: the greatest climbs from the relief onto a sheet whose
  ground never rises faster than 45° every 25 cm (three lines a Mech's
  breadth apart), walked up and down at full throttle: the first a Mech
  climbs, 13.5 m over 124 m, is followed by the log, ends on the drawn sheet
  and back on the relief, with no landing, wall or hard landing. **2 of the
  12 greatest stopped short**: the carving's steps and gullies are walls to
  a Mech that walks into them (a contact's normal under 45°,
  `GROUND_CONTACT_NORMAL_Y`). The share of each sheet's upward surface a
  Mech's feet meet as ground, remade (original): TL1SIGCA 15% (5%), CB 39%
  (44%), CC 14% (0%), CD 24% (16%), CE 38% (39%), CF 21% (6%), CG 12% (0%),
  CH 29% (19%), TL1WHAMO 78% (71%).

## The cost

The simulation's step on sig2scn1's fight (`mission_fight`'s, 20,000 ticks,
`a_fight_over_the_remade_sheets_fights_and_what_it_costs`), the faster of two
interleaved runs, **on a machine shared with eight other workers' builds**
(take the ratios, not the figures):

| Collision | µs a tick | targets |
| --- | ---: | ---: |
| the original's sheets | 98 | 419 |
| remade, chunks of 1,024 | 320 | |
| **remade, chunks of 4,096 (built)** | **243** | |
| remade, chunks of 16,384 | 596 | |
| remade in the support only | 106 | 419 |
| remade in the scenery only, chunks of 4,096 | 221 | |

**The scenery is the cost, the support almost none**: every shot, ray and
avoidance probe walks every target's sphere, then tests every triangle of
each box it enters, so small chunks add sphere tests and large ones add
triangle tests. 4,096 was the least of the sizes tried; the least-surface
split took the step at 2,048 from 3.4 to 3.0 times the original's against
splitting along the longest side. At 181 ticks a second, 243 µs is about
4.4% of one core, against 1.8% over the original's sheets.

**In the standard run** (`tools/perf/baseline.py`, Enhanced at 3840x2160,
the GPU world, mips off, one repeat; two rounds interleaved in one sitting
with others' CPU at 34-50%, so every run is marked under load and only the
CPU steps row is steady enough to quote; `imports/remake/world/w5/perf-1/`),
the CPU's simulation steps a frame, ms:

| Run | round 1 | round 2 |
| --- | ---: | ---: |
| the base build, ground detail off | 0.35 | 0.35 |
| this branch, ground detail off | 0.36 | 0.34 |
| this branch, ground on, sheets drawn over the original's collision (`always`, the committed ground-on flight) | 0.60 | 0.54 |
| this branch, ground on, the remade sheets collided with (its own recording) | 1.04 | 0.93 |

So the collision adds about 0.4 ms of simulation a frame at 60 frames a
second (three ticks a frame), as the fight's per-tick figures say. The GPU
rows moved by up to three times between rounds of the same build and are
not quoted; the quiet figures are the coordinator's at the end of the wave.

## Recorded flights

- In the tests: a 30 s flight over the remade sheets (walking, turning, the
  torso swept, every weapon fired) recorded and replayed: **all 30
  checkpoints match**; the same recording with its sheets taken out of the
  header replays over the original's and **drifts at 18.0 s** (so the
  flight met them); one whose sheet's digest is not the package's is
  **refused** (`a_flight_over_the_remade_sheets_replays_and_only_over_them`).
- **The standard run over the remade sheets**: the Enhanced script on
  sig2scn1 with ground detail on and the lever on, recorded by
  `--record-standard-run` (`imports/remake/world/w5/standard-run-2/`,
  format 2, nine sheets, chunks of 4,096). It parts from the committed
  ground-on flight at its 41st checkpoint, where the sheets first matter.
  `--replay-check` with the lever off replays **all 70 checkpoints**; with
  the packages' folder empty it is refused, naming the nine sheets and the
  folder; the base build refuses it as format 2.

## The evidence

On 2026-10-04, at this branch's head, the machine shared with eight other
workers.

- **The workspace's tests**: 2,948 passed, 0 failed; clippy `-D warnings`
  clean; `cargo fmt --check` and `git diff --check` clean.
- **Rule off, nothing moves**: the soak's fingerprint with
  `MERCS_WORLD_ASSETS=remade` is `0x34f2504efea29458`, its anchor; the
  committed standard-run flights, ground detail on and off, replay 70 of 70
  each with the lever on (a recording with no remade sheet flies over the
  original's).
- **The probes**, `--probe all sig2scn1 --mech catapult` under both world
  renderers, ground detail on and off, the lever off and on: all pass (62
  checks with the lever off, 85 or 86 with it on, the sheets' probes
  among them).
- **The frames** (`imports/remake/world/w5/renders-1`, 13 self-test frames
  each, compared in RGB with the base build): with the lever off, 0 pixels
  differ under both renderers and both presets, ground detail on and off;
  the nearest-filter control differs by 4.26 million. With the lever on and
  the rule off no sheet is drawn (0 pixels against the lever off; the base
  build drew them, 1.14 million pixels apart). With the rule on the sheets
  are drawn (1.28 million pixels against no lever), alike to the base
  build's under Classic (0) and under Enhanced but for the cockpit's
  topography screen, which is drawn from the support and now shows the
  remade sheets' contours (136,506 pixels over the cockpit frames).
  `MERCS_WORLD_ASSETS_SHEETS=always` with the rule off draws as the base
  build's default did (0 pixels).
- **The archive suites** (`--ignored` with `MERCS_PRJ` and
  `MERCS_WORLD_ASSETS_DIR`): the sheets' three tests pass; the failures are
  the known ones (`hud_parity`, the two `corpus_*`, `pending_salvage`,
  `a_mech_behind_a_wall`, the composition shader, the order-dependent
  wingman) and `remake_mission::drawing_remade_mechs_leaves_the_flight_as_it_was`,
  which passes alone: it sets `MERCS_MECHS` for the process while other
  tests pin a ruleset for theirs (H2's process-wide switches).
  `mission_fight` with `MERCS_SCENE=sig2scn1` fails on the scene, not the
  rule, with the rule on or off: its player is a Pegasus whose lowest fire
  origin is 71 units, which the test reads as a muzzle on the floor; the
  fight over the remade sheets is the client's test above.
- **Memory**: a probe run with the sheets collided peaks at about 0.9 GB of
  private bytes; the swap adds the remade triangles once to the support and
  once to the scenery (about 100 MB on sig2scn1) and its indices.

## Open questions

1. **What the flight records** (above): the header (built), or a `Rules`
   field and a package release once packages ship.
2. **The lever, not the renderer**: under the rule with the lever on, the
   CPU stage collides with the remade sheets and draws the original's.
   Should remade world assets switch the GPU world on, as remade textures do
   (the owner's answer 3)?
3. **The carving's steps are walls to a walking Mech.** Strata steps and
   gullies steeper than 45° stop and jolt a Mech that walks into them where
   the original's smooth face let it slide; 2 of the 12 greatest climbs onto
   sig2scn1's sheets stopped short. Keep (the surface is what is drawn),
   smooth the walkable regions in the recipes (W3u, W5b), or collide with a
   smoothed surface (which would part from the drawn one)?
4. **The step's cost**, 2.5 times the original's on sig2scn1 under the rule.
   A finer support index or a two-level scenery would need `mercs-sim`; the
   levels of detail (W5b) do not reduce collision.
