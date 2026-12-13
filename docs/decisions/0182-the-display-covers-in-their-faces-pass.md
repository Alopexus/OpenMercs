# ADR 0182: The display covers drawn in their faces' own pass

- Status: **Built, not adopted**, 2026-11-09 (lane cockpit-covers, round
  thirteen): behind `MERCS_COCKPIT_COVERS=pass`, `layer` (the glass layer)
  the default. It keeps the look but costs the GTX 960 more than it saves
  (*Evidence*). No `RULE` (drawn only). Classic draws the
  archive's cockpit (its block sets `MERCS_MECHS=archive`) and never draws
  these covers.
- **The code is parked** on branch `fleet/cockpit-covers` at `026bf2ae` and is not on
  `fleet/main` (the orchestrator, round thirteen): with the glass layer the default
  it would only grow every cockpit vertex from 64 to 80 bytes. The lever
  `MERCS_COCKPIT_COVERS` and the pieces exist on that branch alone; a cheaper cut
  (*Consequences*) starts from it.
- From lane mcc7-fight's census (`docs/perf/GTX960_FRAME_CENSUS.md`,
  *mcc7's staged fight against mcc4's*): the glass over the Timber Wolf's
  dash displays cost 2.5 ms of GPU in mcc7's staged fight on the R2's
  GTX 960 (34.51 ms with it, 31.93 without), 1.5 in a quiet Timber Wolf
  flight and 0.9 in the Catapult's; the canopy 0.1. The owner's goal on
  the 960 is 30 fps at 1080p in a heavy fight.

## Context

A display cover is glass whose triangle's centre lies within 2.5 units of
a lit face's (`remake_cockpit::covers`, marked `COVER`). The glass pass
draws it over the face behind it, blended, and each of its fragments runs
the interior's whole light walk (`light_at`: the sun's tile, the world's
shadow map, each light of its cell with its GGX and shadow tile) for the
pixel whose face has just run the same walk.

mcc7-fight proposed marking each lit face a cover lies over, by the
2.5-unit rule turned round, and adding the cover's reflection in that
face's `fs_main`. **Whole faces do not fit the covers' outlines.** Seen
from the eye (`<lane-scratch>\cockpit-covers\coversgeo.py`,
`fixedpoint.py`), marking whole faces, by that rule, by the eye's ray
through each face's centre, or by a share of seven points of each face,
leaves 7 to 14% of the covers' pixels wrong at their edges, where large
faces (the bezels, the panels round a lamp) lie partly behind a cover;
and no set of whole faces and whole covers is consistent (a cover over
any face not wholly covered must stay glass, which unmarks the faces
under it, and it runs through every connected cover to none). The covers
are not flat panes either: the Timber Wolf's 1,774 cover triangles lie in
787 planes (its lamps' domed lenses), the Catapult's 384 in 119.

## Decision

**Each face behind a cover is cut, at load, into the pieces of it each
cover lies over as the eye sees it**
(`remake_cockpit::pieces_under_covers`): the cover triangle cast onto the
face's plane from the eye, the face clipped by its three sides and by the
cover's own plane (only the part behind the cover), where the cover lies
at most `COVER_GAP` (5 units) in front at each of the piece's corners. A
piece's corners are the face's own corners' blend (position, normal, the
occlusion and decal UVs, the glow; the face's word and so its surface,
part and channel), so the piece shades exactly as the face would at each
of its points, and each corner carries the cover's normal where the eye's
ray through it crosses the cover and the cover's share of that ray
(`Vertex::cover`, a new attribute; the vertex is 80 bytes).

**The pieces are drawn after the faces in their own pipelines**
(`covered`, `covered_depth`), in the depth pass and the shaded pass alike,
with a depth bias toward the eye (`PIECE_BIAS` -16, `PIECE_SLOPE` -0.5):
the piece and the face lie at one depth to a rounding, so under a piece the
face fails its depth test and each pixel is still shaded once. The pieces
cast no shadow and take no part in the paint's bake.

**The piece's `fs_main` adds the cover in the same light walk**
(`COVERED`, an override, false in every other pipeline, so those compile
as before; `light_at`'s `Cover`): beside the face's own highlights, each
light's highlight off the cover at the cover's point and normal, with
`fs_glass`'s finish for a cover (GGX at `COVER_ROUGH`, f0 0.04, no sky,
no near occlusion); each shadow tile and the world's map read once for
both, at the face's point. Then the cover over the face as the glass pass
blends it (`cover_over`, which `fs_glass` now calls too: the Fresnel, the
dim mirror and the highlights making the alpha). The face's own sums are
taken in the same operations as before. Each cell's box is grown over its
pieces' cover points, so a piece's cell holds every light that reaches
its cover.

**A cover not wholly over its own pieces stays glass**
(`over_its_pieces`: the eye's rays through its centre, toward its corners
and toward its sides' middles must each meet one of them) and gives no
pieces: one over the world outside, or over a face part of which lies past
the gap. The canopy is glass as before.

**The lever**: `MERCS_COCKPIT_COVERS=pass|layer`, read at the cockpit's
load. `layer` is today's glass layer, the control. mcc7-fight's diagnostic
`MERCS_COCKPIT_GLASS=canopy|none` leaves the covers out under `pass` too.

## Evidence

**The look** (the 3090, mcc7's staged fight at frames 60 and 180, the
dressing off, mcc7-fight's method; `<lane-scratch>\cockpit-covers\stills\`,
`rgbdiff.py`, crops and maps in `diffs\`): `pass` against `layer` in RGB,
the Timber Wolf 189k pixels changed (frame 180: 201k), 367 by more than 2
levels (398), 94 by more than 8 (95), at most 21; the Catapult 160k (170k),
126 (150), 46 (56), at most 60. All on the dash (rows 797 to 1079); the
larger ones single pixels along the pieces' outlines, the rest 1 or 2
levels of the blend's rounding. Night was not stilled: the cover's terms
are the same function of the lights by day and night.

**The cost** (the R2's GTX 960, 1080p, the dressing off, each case eight
times, alternate passes reversed; `<lane-scratch>\cockpit-covers\r2\`,
`runs.sh`, `pairdiff.py`). Per-pass timers (run cc1), busy median, ms:

| Case | layer | pass | opaque pass | glass pass |
| --- | --- | --- | --- | --- |
| mcc7's fight, Timber Wolf | 34.38 | **35.70 (+1.32)** | 3.15 -> 6.41 | 2.52 -> 0.50 |
| the city's held walk, Timber Wolf | 10.65 | **11.32 (+0.67)** | 2.03 -> 3.96 | 1.61 -> 0.33 |
| the city's held walk, Catapult | 11.04 | **11.02 (-0.02)** | 3.40 -> 4.29 | 0.98 -> 0.11 |

In a flight's frame (submissions timers, the plumes' Dynamic half, the
dressing on; run cc1s) mcc7's fight reads 31.65 ms (p95 34.30) as a layer
and 32.82 (p95 35.68) in the pass. **The glass pass saves what the census
said, 2.0 ms in the fight; the opaque pass grows by 3.3.** The pieces are
many and small where the covers are (the Timber Wolf's 55,111, cut by its
lenses' 1,833 small triangles; the Catapult's 12,424 under flat panes, where
the two nearly cancel), each drawn twice, and the pieces' shader carries
two highlights a light through one loop. Which of these costs the 3.3 was
not split.

**Classic**: its block sets `MERCS_MECHS=archive`; under that column
mcc7's fight draws the archive's shell, no remade cockpit and no covers
(`stills\classic-tbr\`, its log; `diffs\classic-vs-enhanced-060.png`).

## Consequences

- **Not the default**: the glass layer stays. The pass is kept as built and
  tested for a cheaper cut (fewer, larger pieces: one per face and cover
  plane rather than per cover triangle; or the pass only where the covers
  are flat panes, as the Catapult's) to be measured against the same lever.

- One more vertex attribute for every interior corner (16 bytes), and the
  pieces' corners: the Catapult 12,424 piece triangles, the Timber Wolf
  55,111, drawn twice (depth and shaded), never cast.
- The pieces read the shadow tiles and the world's map at the face's point,
  which lies 0.13 to 1.1 units behind the cover along the eye's ray.
- Where two covers lie over one face along a ray (the front and back of a
  domed lens), one piece wins the pixel: one cover's tint, where the glass
  layer blended both.
