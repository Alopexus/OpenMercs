# ADR 0161: The world's faces built without the light loops no light can enter, and the steep band's normal only where it is read

- Status: **Built**, 2026-11-06, by the fleet's `city960` lane (round
  eight). Drawing only: no `RULE` version, nothing the simulation reads, no
  wire change, no new crate. Exact by construction; every still below is
  the base build's to the pixel.
- Related: [ADR 0045](0045-the-resident-world-renderer.md)'s light gate
  (task N04, `hardware/light_gate.rs`), [ADR 0147](0147-point-lights-culled-per-tile-and-per-copy.md)
  (the ground's and the props' lights culled), [ADR 0052](0052-point-lights-fall-off.md)
  (the falloff), the census `docs/perf/GTX960_FRAME_CENSUS.md` (*The
  city's world faces*), and the memory notes `a-struct-handed-per-light`
  and `time-gpu-work-by-the-gpus-timers`.

## Context

The owner's relief flight over the city (`bet1scn1-relief.flight.json`,
the census's `city-flight`) spends 6.65 ms of the GTX 960's frame on the
world's faces with remade materials (`MERCS_WORLD_TIMERS=kinds`, the
depth prepass on, the 38-62 s stretch). The lane's first agent split that
cost part by part with an override of its own (`MERCS_WORLD_PROBE`,
`68093cae`, off by default): leaving out the point lights' loop saved
**2.50 ms**, the steep band's normal **1.39 ms**, the craters 2.04 ms,
the rest under 0.7 each (the table in the census document).

- **The point lights' loop.** Read as "a loop that adds nothing and still
  costs": the gate's figures (`MERCS_LIGHT_GATE_STATS=1`) had shown 11
  lights a view and no light bit set on any world draw, and every exact
  rewrite of the loop that kept its code cost as much or more. So the
  cure proposed was a build without the loop wherever the gate says no
  light can add.
- **The steep band's normal.** `with_material` computed `steep_normal` for
  every fragment, and for a face whose corners carry their steepness
  (nearly every face) that is `face_steepness`'s walk over the face's
  corners in storage. Its result reaches only `covered` and the slope's
  `weight`, both read only on a paired ground material
  (`material.slope.w > 0.5`).

## Decision

**1. A build of the world's shader without the point lights' fragment
loops, chosen per piece on the CPU where no light can add** (`world.rs`:
`UNLIT_LEVER`, `unlit_draw`, `unlit_slot`, `piece_faces`; `world.wgsl`'s
override `POINT_LIGHTS`).

- The override `POINT_LIGHTS` (true by default) sets the loops' count to
  none in `with_material` (the materials), `smooth_sheet_light` (a remade
  sheet's original albedo) and `ordinary_light` (an image without a
  material, and the flat faces), so the device builds them without the
  loops' code. The lamps (`lamp_light`), the vertex stage's own loop and
  everything else are kept.
- A piece is drawn unlit when **no point light is in the frame** (the
  frame's count, `terms.w`, is 0: every loop runs no iteration), or when
  **its draw's gate is on (`y`), marks no light (`x` 0), and it is not a
  piece of an ordinary draw (`z`) holding the floor's face** (the floor
  keeps the stage's box law on an ordinary draw whatever the gate,
  `floor_kept`). There every iteration adds `gated_light`'s exact zero
  times `blast_lit`'s finite factor (1, or a mean of four depth compares),
  so the sum stays zero and `base + 0` is `base`; `ordinary_light` returns
  its "nothing added" either way. The floor is asked of the piece (its
  index range against the floor face's), not the draw: the city's ordinary
  draw holds the whole static world, the floor among it.
- **Under the falloff** (the shader built with `MERCS_LIGHT_FALLOFF` on,
  Enhanced's law) a marked light adds `... × light_reach`, exactly 0 past
  its reach, so the gate's bits are also asked of the piece's own faces
  (`Bounds::mask` over `piece_faces`, the same 64-face blocks and the same
  box test the draw's gate takes, so no fragment the draw's gate would
  light is left out). Under the original's box law a marked light lights
  the whole mesh, so Classic keeps the draw's bits.
- The unlit builds are the opaque and the keyed ones of the set in use
  (the three kinds' when `MERCS_WORLD_SPLIT` splits them, else the one
  set): six more pipelines under the split. The floor's depth-offset
  pieces and the horizons stay lit. Only under the Enhanced variant (the
  plain variants have no fragment loops); the census's Classic preset
  draws the Enhanced variant too (its city floor and buildings with remade
  materials), so it takes them.
- **Lever**: `MERCS_WORLD_UNLIT=off` draws every piece with the loops built
  in, as before. The profile's `n: draws world unlit`
  (`MERCS_LIT_SPLIT`) counts the pieces drawn by an unlit build.

**2. The steep band's normal only on a paired material** (`world.wgsl`'s
`with_material`): `chosen_by` stays `(0, 1, 0)` unless `paired`. No value
an unpaired material's colour reads changes: `covered` enters only
`varied` and the second shallow material, both under `paired`, and
`weight` is `select(0, ..., paired)`.

**Left alone**: the craters on the faces that face up (2.04 ms, growing
with the flight's shots; no exact cut found: the relief ground's baked
crater field would be near-exact, for later), the normal map's bump (0.69),
the shadow lookup (0.58), the holes (0.14).

## What the measurement found

**The lights reach the city's faces in the stretch that costs.** The
first agent's "no light bit set" held for the gate's figures early in the
flight (about 5-10 s in, 11 lights a view, 0 bits). From about 30 s on,
the flight's fires burn in the street: 10-14 point lights of radius 20000
(200 m) under the falloff, colours 0.03-0.3, and the gate sets 4-13 light
bits a view (the same figures in the first agent's own `P2stats` run, read
past its first windows). A fire's 200 m reach covers most of what the
cockpit sees, so most of the city's material pixels are lit by a light
there, faintly; the 2.5 ms the probe's bit 2 saved is those lights' work,
and leaving it out is a look change (the fires' glow on the walls and
streets gone), not an exact cut. The unlit builds take what is exact: the
pieces no light reaches (most of the flight before the fires, a relief
map's faces away from its lights).

## Evidence

**Exact.** Stills on this PC's 3090 (`<lane-scratch>\city960\stills\`,
`stills.sh` and `run1.sh`-`run4.sh`, counted in RGB by `pixdiff.py`), the
base `68093cae` run twice (the control: 0 pixels in every frame) against
the cuts, the cockpit, pitched cockpit and chase frames each:

| Case | the cuts vs base | must differ |
| --- | --- | --- |
| City flight at 45 s, Enhanced (prepass on) | 0 px; 0 with the unlit builds off | the highlight left out: 516,655 and 376,478 px |
| City flight at 45 s, Classic (the census's `$classic` levers) | 0 px; 0 with the unlit builds off | every light skipped (`MERCS_LIGHTS_SKIP=world`): 1.78 M px |
| City flight at 95 s, Enhanced (6 lights, 13 light bits a view) | 0 px | |
| `bet1scn1` self-test, five blasts staged about the player, Enhanced and Classic | 0 px | |

The Classic city frame is lit by the point lights through its floor and
its buildings (the light loop left out darkens 1.78 M pixels), and its
gate marks about 22 light bits a view there: the lit pieces kept their
loops while the rest took the unlit builds (the profile's count in the
same flight late on: 20-45 of 160-320 pieces a frame kept lit), and not
a pixel moved. The first build asked the floor of the whole draw; the second
(per piece) and the third (under the falloff, the piece's own faces) were
each counted again: 0 pixels.

**The GTX 960** (`census960.ps1 -Cases city-flight,sig2-replay -Seconds 62
-Repeats 2`, the prepass on, the world's faces timed by kind; R2 run U3,
`<lane-scratch>\city960\r2\20261106-040019-U3`, each variant twice
in reversed order; the ceiling from run U2), ms:

| Case, stretch | base `68093cae` | the cuts | unlit builds off | ceiling: the loop gone (look change) |
| --- | --- | --- | --- | --- |
| City, 38-62 s: busy (median) | 24.58 / 24.58 | **23.77 / 23.77** | 23.76 / 23.77 | 21.05 / 21.09 |
| world_material | 6.66 / 6.65 | **5.82 / 5.82** | 5.83 / 5.83 | 3.34 / 3.34 |
| City, 5-30 s: busy | 12.33 / 12.33 | **12.05 / 12.04** | 12.12 / 12.09 | |
| world_material | 0.85 / 0.85 | **0.59 / 0.59** | 0.67 / 0.67 | |
| `sig2scn1` relief replay, 5-62 s: busy | 10.43 / 10.42 | **10.30 / 10.29** | 10.34 / 10.35 | |
| world_material | 2.27 / 2.27 | **2.13 / 2.13** | 2.18 / 2.18 | |

So the steep cut is 0.83 ms of the city's 0.84 (of the probe's 1.39: its
bit 256 also took M8's variety path out of the build), the unlit builds
0.08 ms early in the flight and 0.05 on `sig2scn1`, nothing in the fires'
stretch. Nothing got slower; the 960's own stills of every run are the
base's to the pixel.

## Consequences

- Where a light reaches a piece (a fire's 200 m glow in a city street)
  that piece keeps the loops, as before; its cost is the lights' work.
  Cheapening that is a look question (the fires' reach, or their glow on
  the world's faces), for the owner.
- Six more world pipelines are built when a world is uploaded (two
  without the split): a little more load time on a cold driver cache.
- A new fragment loop over the point lights in `world.wgsl` must sit
  behind `POINT_LIGHTS` too, or the unlit builds stop being unlit; the
  test `the_unlit_shader_validates` (since 2026-12-08 a block of
  `every_shader_of_this_module_validates`) counts the three.
- The piece's gate costs the CPU a box test per piece and marked light
  under the falloff (the draw's own blocks, fewer of them).
