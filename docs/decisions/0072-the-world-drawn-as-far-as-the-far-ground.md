# ADR 0072: Under Enhanced the world is drawn as far as the far ground, and what the frame hands the device is culled to the view

- Status: **Built**, 2026-10-21, wave 5's L13; unflown. The number is a
  placeholder until integration. **No `RULE` byte**: every rule here is
  presentation (what is drawn and how it is handed to the device); nothing
  the simulation reads, no recording's replay, no collision.
- The owner's words: stage 8's Q15 note, of bet4 ("the buildings on bet4
  don't actually render on-screen until the player is about 500 m from them
  or closer. we'll need to increase that render distance for sure. same goes
  for buildings on other maps"); stage 7's Q14 ("the DC Dropshio on gra4scn1
  still only appears at a distance of about 850 m or closer, so we'll
  probably want to increase the view distance on that and other assets
  generally as well"); stage 7's Q15 ("Are we also culling any triangles and
  objects not visible within the frustum per-frame currently? if not, we
  should be."). Recorded in design review notes, "2026-10-19,
  night" and "2026-10-20". Enhanced only: Classic keeps the original's reach.
- Extends [ADR 0049](0049-world-assets-remade.md)'s L10 section (the terrain
  sheets drawn to their whole extent) to everything else the world pass
  draws. The reading it departs from, and the measurements, are in
  the frame's reach, *L13*.

## 1. What cut each thing short (measured before anything changed)

The instrument is new: `--probe shading-review` with `MERCS_REVIEW_CENSUS=1`
(`crates/mercs-client/src/probe/reach_census.rs`) lists every placed body,
actor and path task, then for every fixed camera counts, per kind of mesh,
the draws and triangles the frame hands the device, those wholly past the
world pass's far distance, and those the view's frustum holds. The cameras
are `MERCS_REVIEW_VIEWS` long-range views (L10's renders-cull pattern),
rendered with the base build (a24d2d6a), its unculled control
`MERCS_DRAW_DISTANCE=far`, and the census build (whose frames are the
base's to the pixel).

**The one rule behind both reports is the far distance**, the mission's
`VIEW` record's, raised under Enhanced only to reach the tuned fog (N11).
bet4scn1 authors **500 m** and gra4scn1 **800 m**, and neither authors a fog
(a zero `density`, which Enhanced keeps clear), so nothing raises them. The
original applies it twice, and so does this project (`reach::cull`, the
stage's emitter, the world shader):

- **Structures and world placements** (the node cull, `0x1006AD7B`): a body
  is dropped once its bounding sphere lies past the far distance. bet4's
  city is 147 placements of 10 to 110 m radius whose nearest edge is 1.1 km
  from the spawn: at the 1.5 km skyline view the census counts 147 bodies
  beyond the far distance and none drawn. gra4's DropShip is the placements
  `GRA4ARE2` #1 (46 m radius, 191 faces) and #2 (62 m, 187 faces), 1.6 km
  north of the spawn: dropped once its centre is past 800 m plus its
  radius, **about 850 m**, which is the owner's figure. Its frames at 800,
  850, 900 and 1,200 m: drawn at 800, gone from 850 (base), drawn at every
  one with the unculled control.
- **Remade structures** (W4's packages) are drawn in place of the original's
  run whenever the original's body passes the same cull: the same rule.
- **Actors** (the archive's: bet4's tanks, SAM sites and its Crab; gra4's
  Jenners, Cicada, Assassin) are not culled whole at all; the stage's
  emitter drops each face whose every corner is past the far distance. bet4
  at 1.5 km: 1,120 of the actors' 1,598 triangles past it. The remade Mechs
  have no far test, then or now.
- **Statics on a path task** (and W8's turbines) are culled by their carried
  sphere against the same far distance: bet4's rescue craft (`BET4ARE2` #1)
  is missing from the skyline view.
- **The dressing** draws to the lesser of the world pass's far distance and
  the fog's, then its layers' own reaches (trees 2.5 km, rocks 450 m,
  shrubs 200 m, grass 80 m) within its 2 million triangle budget: bet4's
  trees stop at 500 m.
- **Effects** (sprites): the stage drops one whose anchor and marker are
  both past the far distance (`mercs_render::submit`).

**Not the cause**, each checked: the fog (none authored on either map; on a
fogged map the far distance already reaches the tuned fog, 1.25 km, iva3's
raised from 800 m); the far scenery's pass (neither map places a category
`0x90` body); a level of detail swapping to nothing (the client draws a
placement's first block, and no flown remade sheet carries L8's sidecars);
a cell or the grid (the original's wedge is dead, the gather is the whole
list); the packages' bounds.

**The control that shows it**: `MERCS_DRAW_DISTANCE=far`, the unculled
world, draws every frame the head draws, to 4 pixels over bet4's 10 frames
and 0 over gra4's 29.

## 2. Decision: the world as far as the sheets (Enhanced)

Under Enhanced (`dressing::classic_look` false, as L10's sheets), with
`MERCS_WORLD_REACH` anything but `view` (`reach::DrawReach::whole_world`):

- every placed body the frustum's sides keep is drawn, past the far
  distance (`DrawReach::body_far`), in the lit world's pass as before (a
  terrain sheet stays in the far scenery's, L10);
- a path task's and a turbine's node the same;
- the world pass's faces take no far distance (`DrawReach::world_reach`):
  the actors', the effects', the remade structures', and the dressing's
  limit becomes its own reaches and budget;
- **the fog as read**: a map with fog fogs them as it fogs the sheets, so
  past the fog's distance they stand in its colour, as L10's crests do.

The image enhancement view (`DrawReach::enhancement_far`, as L10 left its
sheets), the radar's plan and the shadow cascades (a plan's slabs) keep the
reading. **Classic keeps the original's reach**: its frames are the base's
to the pixel on both maps. `MERCS_WORLD_REACH=view` restores the reading
under Enhanced, and its frames are the base's to the pixel (10 and 29). The
self-test frames from the spawn change on bet4 (14 of 16: the city on the
horizon, behind the mission menu too) and gra4 (2 of 16, the chase view),
and not on sig2 or lut4 (whose far distances already reached past their
worlds); Classic's are the base's on bet4, gra4 and sig2.

**What it costs**, counted (no timings here; the coordinator takes those):
on bet4, at most 137 more draws and 3,862 more triangles a view (the city's
placements in view, the rescue craft, and the actors' faces past 500 m),
and the dressing draws up to four times the copies within the same budget
(836 against 205 at 1.5 km; 6,700 triangles against 5,438); on gra4 2 draws and 371 triangles (the DropShip);
on iva3 up to 5 draws and 520 triangles; lut4 none (its record's fog
already reached 2.56 km). Nothing calls for a level-of-detail rule: the
world's bodies are the archive's few faces. Where remade structures stand
(sig2's reactors, the W5b batch), each is drawn wherever its original's
body is, as before, now at any distance.

## 3. Decision: the frustum cull, at the granularity the counts asked for

The census per kind, before L13 (granularity read from the code):

| Kind | Culled against the frustum | By |
| --- | --- | --- |
| Archive placements, remade structures | whole, a sphere | the node cull's side planes (`reach::cull`) |
| Terrain sheets, archive and remade | whole, a sphere | the same (L10: the sides alone) |
| Path-task and turbine nodes | whole, the carried sphere | the same |
| Archive actors, parts, shots | not before the stage | the stage drops back, near and far faces; the device clips the sides |
| Remade Mechs | **not at all** | — |
| Dressing | its 100 m cells' boxes | its frustum planes (`dressing::select`) |
| Relief ground | its tiles' boxes, per view | `views::View::sees_box` |

Two kinds were handed to the device whole while mostly outside the view:

- **A remade terrain sheet** is one run, and a sheet's sphere is nearly
  always in view, so every view handed the device the whole package: lut4's
  two sheets 1,032,716 triangles with 0 to 88% of them in the frustum over
  22 views, iva3's 805,105 at 0 to 77% over 24, gra4's 331,865 at 1 to 91%
  over 29 (3% looking at the DropShip from 600 m). **Now each remade sheet without levels of detail is put in
  the device's list cell by cell**, an 8 by 8 grid over its ground plan by
  each triangle's middle, each cell boxed, and a frame records only the
  cells whose box the frustum can see (`reach::Frustum::sees_box`,
  `resident_world::sheet_parts`), adjacent cells merged into one draw. The
  shadow cascades take the cells by their slabs the same way. Over the 75
  views the sheets' submitted triangles fall by 5 to 97% a view (lut4's
  valley looking west 584,453 to 201,127; gra4's DropShip at 850 m 331,865
  to 87,636), the in-frustum counts the same on every view, for 0 to 12
  more draws a view.
  `MERCS_SHEET_PARTS=whole` is the control.
- **A remade Mech** was drawn in every view whatever its place: 40,012
  triangles for the player's Catapult in every review view, most with none
  of them in the frustum. **Now a view leaves out a remade Mech whose reach
  (25 m about its position, `modern_shadows::MECH_REACH`) lies behind it
  or past a side** (`views::View::sees_box`, per eye in a headset). The
  shadow cascades keep their own cull, so an unseen Mech still casts.
  `MERCS_REMADE_CULL=off` is the control.

Both are presentation only and both presets (Classic draws no remade sheet
and flies the archive's Mechs unless asked). **The pictures**: on gra4 and
lut4 the frames are the whole sheets' to the pixel (29 and 22); on iva3 43
single pixels along two lines over 4 of 24 frames differ, and the
census's own control finds no in-frustum triangle any cell's cull left out
on any view: the hypothesis (unproven) is overlapping triangles in the
remade carve whose depth tie the new draw order resolves the other way.
With `MERCS_SHEET_PARTS=whole` the frames are the whole sheets' to the
pixel.

## Consequences

- bet4's city stands on the horizon from the spawn, gra4's DropShip from
  1.6 km, and the archive's actors, effects and trees are drawn to the
  extent the ground is. On a fogged map past the fog's distance everything
  stands in the fog's colour against the sky, as the far crests have since
  L10; whether that should fade to the sky instead is L10's open question.
- What a view hands the device is now nearer what it can see: the census
  (`MERCS_REVIEW_CENSUS=1`) is the instrument for the next lane, including
  the level-of-detail sidecars L8 and L10 left owed, which would cut the
  in-frustum counts that remain (lut4's 776,219 looking along the valley).
- **Levers**: `MERCS_WORLD_REACH=view`, `MERCS_SHEET_PARTS=whole`,
  `MERCS_REMADE_CULL=off`.
