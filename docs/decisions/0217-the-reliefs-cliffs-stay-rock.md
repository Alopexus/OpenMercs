# ADR 0217: The relief's cliffs stay rock, and their cells are cut along the contour

- Status: **Built**, 2026-11-23 (branch `fleet/fixes-29`; made by the relief-cliffs agent on
  `fleet/relief-cliffs` and brought across). **Unflown.** No `RULE`: nothing in the simulation
  changes; the 11 replays and the soak are as they were.
- The owner's words. Of sig1scn1, with a screenshot of a grassland's cliff: "a few of the
  ground relief cliffs have some rough aliasing/jagged triangles showing in how they are
  crafted. This also occurs on other maps that feature these smaller cliffs in the ground
  relief ... They also sometimes get the ground relief colour when they should probably stay
  as rocky cliff-sides coloured accordingly." On the comparison sheets and the
  recommendation (the face as the map's rock; the cut on cells too steep to stand on alone;
  a finer lattice left): "I agree with the recommendation based on those images. Lets get the
  recommendations into tonight's build."

## Context

Two faults on the small cliffs of the relief's recipe (risers 8 m wide and 15 m tall), with
two causes. Measured before anything was changed, on out1scn1 and sig1scn1, from fixed
cameras at a Mech's eye 150 m from a riser, the foliage on.

**The colour** was the foliage's ground layer (ADR 0209 section 1), laid wherever the cover
field is covered, whatever the slope. On the relief's rock at weight 1 (196,192 pixels of
one view) the material's albedo is grey, 120, 112, 108; as drawn it was 126, 116, 76, the
layer's bare earth and its cover over the rock, 8.3% of those pixels greener than red. With
`MERCS_FOLIAGE=off` it was 115, 108, 87 and none. The steep rock's weight was 1 on the whole
face, and the variety was not the term. No plant stands on a riser: only the layer painted
it.

**The jaggedness** is the lattice. Within 512 m the drawn ground is the simulation's own, a
vertex every 4 m, so a riser is two cells wide, and every cell was cut along one fixed
diagonal. A riser that runs across that diagonal was drawn as a row of folds, two triangles
of opposite planes a cell (a ripple of 3.6 m along it, in a model of the same formulas,
where the function itself is level). The light takes the smooth normal, so it is not flat
shading; the levels' joins play no part at these distances.

## Decision

Under Enhanced, where the ground's materials are drawn:

1. **The foliage's ground layer is held off a cliff's face**, by the steep rock's weight
   from the cliffs' own slope, so the face is the map's own rock (`MERCS_FOLIAGE_ROCK=bare`,
   the default; `off` the look before; `cliffs`, which leaves the bare earth's tan, and
   `rock`, by the rock's whole weight, kept as levers).
2. **A cliff's cells are cut along the contour**: the diagonal whose corners are nearer in
   height (`MERCS_RELIEF_CELL_CUT=cliffs`, the default; `simulation` the look before;
   `contour` every cell).

**The gate of the cut.** A cell is turned only where the other diagonal's corners are more
than 0.5 m nearer in height and **both of its triangles in the simulation's own cut are
steeper than 45 degrees**: the ground contact's limit, and past the AI's 40. So no face
anything can stand on leaves the simulation's surface. Counted over the tiles the fixed
cameras took up: out1scn1 944 cells turned of 633,883 raised, sig1scn1 542 of 381,576, none
with a face under 40 degrees. Without the gate 94,975 and 63,450 would turn, 93,716 and
62,789 of them with such a face: a foot would float or sink on a hill. Plants refuse ground
past 30 degrees, so none stands on a turned cell either.

The simulation's ground, the tiles' heights and `drawn_height` are untouched. The same
vertices and the same count of triangles; no texture sample added; the ground's shader text
changes (one function and two `mix` on the layer's lines), and with `off` it is the text it
was to the byte.

## Consequences

- **What it mends and what it leaves.** On a riser across the fixed diagonal the folds of
  the face go. A row of one-cell teeth stays at its foot and crest, where a cell has a face
  that can be stood on and so keeps the simulation's cut; and a riser at other bearings (15
  to 30 degrees off an axis) keeps a ripple of about 2 m, which no choice of diagonal mends.
- **Proofs** (the agent's and the orchestrator's, from fixed cameras): under the controls
  the build draws out1scn1, sig1scn1 and sur1scn1 as the build before, to the pixel but for
  the foliage's plants; Classic on out1scn1 is the same in 25 of 25 views; under the default
  no pixel of sur1scn1's hills changes (the layer on a mountain is not the relief's).
- **The GTX 960** (out1scn1, two passes of two 20 s runs): the default against its controls,
  +0.34 ms of GPU time at the start and +0.30 by the hill, all in the row `world: relief
  ground` (3.70 to 4.04 ms; the frame 19.85 to 20.2 and 23.75 to 24.0 ms). It is the layer's
  changed text on every fragment of the ground; the cut costs nothing.
- **Not checked**: a thrown piece of debris coming to rest on a turned cell's face
  (`drawn_height` there is the simulation's cut, not the drawn one); cameras past 512 m,
  where coarser levels draw; VR.

## Left for later

A lattice finer than the simulation's on the risers, for the teeth and the ripple that
remain: 4 or 16 times the triangles on those tiles, and the drawn ground would leave the
simulated one by up to about 0.8 m where a Mech can stand at a riser's edge, which is the
owner's call. And the rock's band narrowed to the riser (the rock's weight is interpolated
from vertex slopes taken across 8 m, the riser's whole width, so the band reaches a cell
past it).
