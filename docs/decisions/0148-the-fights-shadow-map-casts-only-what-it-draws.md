# ADR 0148: The fight's shadow map casts only what it draws, exactly

- Status: **Built**, 2026-11-04, by the fleet's `shadow-fight` lane (round
  five). Drawing only: no `RULE` version, nothing the simulation reads, no
  wire change. Every shadow map layer the heavy fight draws is the same
  to the bit as the base build's, and the stills move no pixel.
- Related: [ADR 0045](0045-the-resident-world-renderer.md) and N18/N19 of
  design plan (the modern shadows), the city
  uplift's blast cube (`mercs_render::shadow::BlastShadow`), the census
  `docs/perf/GTX960_FRAME_CENSUS.md` (its item 5), ADRs 0145 to 0147 (the
  round's other GTX 960 work).

## Context

The owner's floor for the GTX 960 (the R2): 30 fps at 1080p in a heavy
fight (33.3 ms), 60 most of the time. After ADRs 0145 to 0147 the staged
heavy fight (the debris review's cost run on `bet1scn1`) was 34.8 ms of
GPU busy, just over the floor. The census's item 5: the fight's shadow map
costs 4.56 ms (0.93 in the quiet city) and does not shrink with the
resolution, so it is geometry, not pixels. It named two suspects, the
remade Mechs' triangles in each cascade and the blast's shadow cube, and
did not split them.

## The split (measured first)

A lever splits the GPU timers' shadow map row (`MERCS_SHADOW_TIMERS`,
`hardware/shadow_map.rs`; off by default, nothing drawn changes):
`layers` (each layer's pass), `faces` (the cube's six tiles), `kinds` or
`kinds:<layer>` (the casters by kind). `MERCS_SHADOW_CENSUS=1` now also
says the cube's calls and triangles by tile. The 960, the heavy fight, two
runs each in reversed order (`sf-S1`, `sf-B1`), ms of GPU time a frame:

| Row | ms |
| --- | --- |
| The whole map | 4.55 |
| Layer 0 (cascade 0) | 0.62 |
| Layer 1 (cascade 1) | 0.66 |
| Layer 2 (cascade 2, drawn every other frame) | 0.51 |
| **Layer 3 (the blast's cube)** | **2.77** |
| The cube's faces | 0.41 to 0.46 each |
| By kind: **the remade Mechs** | **3.86** (2.69 of it in the cube) |
| the relief ground | 0.46 |
| the props, the world's faces, the stage's faces | 0.07 together |
| `MERCS_BLAST_SHADOWS=off` (no cube) | 1.79 (busy 31.18) |

The 3090's pipeline statistics (`MERCS_GROUND_TALLY_GPU`, the same run, a
frame's mean): the Mechs ran 989k vertex invocations into each of the
first two cascades and 5.59M into the cube, where the clipper took 1.88M
of their triangles and passed on 128k. The shadow map's work was the
Mechs: 8.1M of 8.5M vertex invocations. The three remade Mechs and the
player are 334k to 356k triangles a cascade (the census's 76k was a quiet
first frame), and each model is a corner a triangle's corner (989k
invocations for 333k triangles).

## Decision

**Two exact cuts, both in what reaches the vertex stage; the look is the
same to the bit.**

1. **The cube draws a remade Mech only into the faces its parts reach**
   (`modern_shadows::record_casters`). Each part's sphere at rest
   (`remake_mission`'s `Chassis::spheres`: its vertices' box's middle and
   the farthest from it), carried by the part's rows and grown by their
   largest scale (`Mission::draw_spheres`), is tested against each face's
   frustum (`BlastShadow::face_reaches`: the near and far planes and the
   four sides of the clip volume, conservative at its edges). A face a Mech
   is left out of would have clipped all of its triangles. A Mech beside a
   blast is drawn into the two or three faces that see it, not six.
   `MERCS_BLAST_CUBE_CULL=off` is the control.
2. **The Mechs cast from a mesh of their own** (`hardware/remade.rs`,
   `caster_mesh`): the model's corners welded where their place (to the
   bit) and their part's slot agree, a place and a slot each (16 bytes),
   the triangles in their own order over them, drawn through `vs_caster`,
   which is `vs_main`'s placing and nothing else. The vertex stage places a
   corner from its place and its part's rows alone, so a welded corner is
   where each corner it stands for was. `MERCS_REMADE_CASTER=full` draws
   from the model's own corners through `vs_main` (the control).

**Why these and not the brief's other paths.** The split put the cost on
the Mechs, not the scenery: caching the static scenery's depth per cascade
would save at most the ground's 0.46 ms and pay a layer copy for it, and
the cascades follow the eye. Lower-detail shadow meshes would change the
shadows' outline and need a simplifier (no new dependency this round);
the weld takes more than half of the Mechs' vertex work with no change at
all. A lower-resolution cube where the light is weak would change pixels,
and the cube's cost was not its pixels (its fragments are depth only).
Culling per face was exact and took most of the cube.

## Evidence

- **The maps**: `MERCS_SHADOW_DIGEST` on the 3090 hashes every layer of
  every pass of the cost run (360 passes, the cascades' and the cube's):
  the cull, the cull with the weld, and the cull's control
  (`MERCS_BLAST_CUBE_CULL=off`) each hash every line the same as the base
  build's.
- **The work** (the 3090's pipeline statistics, a frame's mean): vertex
  invocations 8.46M (base), 3.89M (the cull; the cube's Mechs 5.59M to
  1.03M), 1.94M (with the weld; each cascade's Mechs 989k to 439k).
- **The 960** (the heavy fight, 1920x1080, the launcher's Enhanced set,
  two runs each in reversed order; `tools/perf/census960/census960.ps1`
  as it is here, sent to the R2 as `census960-shadow.ps1`; run `sf-T1`):

| Build | shadow map | GPU busy |
| --- | --- | --- |
| base `ce830386` | 4.556 | 34.77 |
| the cube's cull (`aa94d4a3`) | 2.342 | 32.65 |
| the cull and the weld (`c4650fb9`) | **1.031** | **31.31** |
| the same, `MERCS_REMADE_CASTER=full` | 2.312 | 32.54 |

  The repeats agreed within 0.13 ms busy. The heavy fight is now 2.0 ms
  under the 30 fps floor on the GPU. What is left of the map (run
  `sf-S2`): the layers 0.25, 0.30, 0.34 and the cube 0.13; by kind the
  relief ground 0.44 (now the largest, most of it cascade 2's 99k
  triangles), the Mechs 0.38, the rest 0.24 (the layers' clears among it). The split instrument itself costs
  nothing measurable (busy 34.77 to 34.81 with any split).
- **The stills** (the 3090; the cost run's frames 10, 40, 70, 100, 140,
  200, 280 and 350, and the city self-test's cockpit, pitched and chase
  frames; RGB, `<lane-scratch>\shadow-fight\stills\`): the base run
  twice, 0 pixels apart (the control); the final build against the base,
  0 pixels in all 11. A positive control (`MERCS_BLAST_SHADOWS=off`)
  moves 308 to 332,288 pixels a fight frame and 12,829 to 21,691 in the
  city's, so the diff sees the cube's shadows. Under Classic's
  presentation (the archive's Mechs, the draped shadows) the 11 frames are
  the same too.
- **The quiet city** on the 960 (the `bet1scn1` cockpit self-test, run
  `sf-Q1`): the map 0.933 to 0.657 ms (the player's own Mech and the
  city's, welded), GPU busy 13.37 to 13.08; its three stills the same to
  the pixel.

## Consequences

- The cube's cost now follows the Mechs its faces see, and the cascades'
  the Mechs' welded corners: a fight with more Mechs pays about 0.44M
  invocations a cascade per three Mechs, not 1M.
- The welded caster holds a second, smaller vertex and index buffer per
  model (16 bytes a welded corner and 4 an index), only where the map is
  drawn.
- `MERCS_SHADOW_TIMERS` stays as an instrument: the GPU timers' rows grow
  by 16 (`world: shadow map, layer N`, `... blast face k`, `... the
  remade Mechs` and so on, and their frame-log columns), shown only where
  they are timed.
- Not done: the cockpit interior's own shadow tiles (`interior: shadow
  tiles`, 357k vertex invocations for 251k triangles a frame in the fight
  on the 3090) are their own path and are untouched here.
