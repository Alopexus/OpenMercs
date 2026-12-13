# ADR 0171: The fires' glow on the world's faces summed cheaper, behind a lever

- Status: **Built; `tight` the default in both presets**, 2026-11-06, by
  the fleet's `glow-cheap` lane (round nine). Drawing only: no `RULE`
  version, nothing the simulation reads, no wire change, no new crate.
  The lane built it off by default; the owner made `tight` the default
  the same day ("we'll make tight the default across the board"), after
  the numbers below. Classic's lights have no falloff, so it draws as
  before there. `MERCS_WORLD_GLOW=exact` draws as before round nine.
- Related: [ADR 0161](0161-the-city-faces-shaded-without-what-they-cannot-use.md)
  (the city's faces' exact cuts; the light loop's 2.5 ms named a look
  question), [ADR 0147](0147-point-lights-culled-per-tile-and-per-copy.md)
  (the ground's and the props' lights culled), [ADR 0052](0052-point-lights-fall-off.md)
  (the falloff), the census `docs/perf/GTX960_FRAME_CENSUS.md` (*The
  fires' glow on the city's faces*), and the memory notes
  `attribute-a-pixel-before-patching-it`, `a-struct-handed-per-light` and
  `time-gpu-work-by-the-gpus-timers`.

## Context

Round nine measured the fires' glow on the city's world faces on the GTX
960 (the R2, 1080p): in the owner's relief city flight (`city-flight`,
`bet1scn1-relief.flight.json`) from about 30 s the street burns, and the
world's material faces (`world_material`, `MERCS_WORLD_TIMERS=kinds`)
cost 5.82 ms against 3.34 with the light loop left out
(`MERCS_WORLD_PROBE=2`); busy 23.75 against 21.12. Leaving it out turns
the sun-shadowed walls and the plaza from orange to near-black. The owner:
"Keep it as is, however if there's something that we can do to cheapen
the lighting effect for a similar results on the 960, I'd consider that
instead."

## What the 2.5 ms is

**The frame's lights** (a dump of the frame's list at 45 s on this PC):
23 point lights, every one a fire (the debris's and the plumes' fires, one
hue, `[0.8, 0.45, 0.16]` times a strength 0.03 to 0.72), radius 200 m
under the falloff, all within about 100 m of the eye and most within 40
m, scattered over the plaza about the player at ground height. One of
them, the brightest near the eye, is the light whose shadow cube is drawn
(`shadowing_light`), so `blast_lit` reads that cube for its term.

**Every light reaches every pixel**: a fire's reach (200 m) holds the
whole view, and a census build that counted each material pixel's lights
in reach, marked by its draw's gate, and adding a term, saturated past 16
on the chase still's plaza. No cull, per piece, per tile or per pixel,
can leave a light out exactly (memory `census-the-reach-before-a-cull`).

**Where the time goes** (R2 run `attrib`, `<lane-scratch>\glow-cheap\r2\20261106-181333-attrib`,
the city flight at 62 s, each variant twice in reversed order, the
world's material faces' mean over 38-62 s, ms; the two runs agreed within
0.01):

| Variant | world_material | less than the default |
| --- | --- | --- |
| default | 5.81 | |
| the loop left out (probe bit 2, the look gone) | 3.34 | 2.47 |
| only the first half of the lights (bit 4194304) | 4.53 | 1.28 |
| the blast's cube left out of the loop (bit 65536, its shadows gone) | 4.87 | 0.94 |
| the blast's cube read once, not tested a light (bit 8388608, exact) | 5.49 | 0.32 |
| `tight` (below, exact) | 5.00 | 0.81 |
| `merged` at 12 m (below, near) | 4.52 | 1.29 |

- **The loop's length**: half the lights cost half the loop's time (1.28
  of 2.47), so the time is each light's work at each pixel, not the
  code's size or its registers (the cause round eight's probe was read
  for, memory `a-struct-handed-per-light`).
- **The blast's cube**: 0.94 in all, of which 0.32 is every light
  testing whether it is the cube's light and the rest, about 0.62, the
  cube's one read (a face's matrix by the pixel's own index and four
  compares) for the shadowing fire, a part of the look (its shadows).
- **Each light's maths** (the falloff's division, a square root and a
  division for the cosine, two branches): the rest, about 1.5 ms for 23
  lights.
- Unlikely to be the light data's fetch (a uniform array indexed by the
  loop's counter, one address across a warp) or divergence (every branch
  but the reach's is per light, so uniform across a warp, and the reach's
  is failed by no pixel in view); `tight` keeps the fetch and drops the
  branches and still takes a third, which the arithmetic it drops
  accounts for. Not timed apart.

## Decision

**`MERCS_WORLD_GLOW=exact|tight|merged[:<metres>]`** (`world.rs`'s
`GLOW_LEVER`, `glow`, `merged_lights`; `world.wgsl`'s `GLOW_TIGHT` and
`gated_glow`). `tight` is the default (the owner's word, 2026-11-06);
`exact` draws as before round nine.

1. **`tight`: the same terms, summed with less work** (exact to a
   rounding). On a material face of a gated draw (the city's buildings
   and plaza: an ordinary draw's, and the remade sheets'), under the
   falloff:
   - each light's term is `colour × max(n·d, 0) × inverseSqrt(d·d) × k²`,
     `k = max(1 − d·d / r², 0)`, with `1 / r²` packed on the CPU into the
     light's colour row's spare `w` (read nowhere else): one inverse
     square root for a square root and two divisions, and no branch;
   - the blast's cube factor is the same for every light within 8 units
     of its centre and 1 for every other (`blast_lit`'s own test), so the
     lights are summed in two parts and the cube read once, for the near
     part, rather than once a light.
   The shader's override `GLOW_TIGHT` builds it in; only under the
   falloff (the box law's shader is untouched).
2. **`merged`: `tight`, with the fires gathered** (near, not exact). Of
   the frame's first 32 lights, the falloff lights that stand in one
   cube of a world-anchored grid `<metres>` on a side (default 12) and
   share a reach and a colour's hue are drawn on the world's faces as one
   light at their strength-weighted middle, their colours summed; the
   shadowing light stays alone so its cube still finds it. The groups
   depend only on where the fires stand, never on the list's order (the
   frame's pick reorders it as the eye moves), so they do not change from
   frame to frame while the fires stay; a group's place moves only with
   its fires' flicker, within its cube. Weighted by strength, a group's
   term differs from its lights' sum only at second order in their
   spread over the distance to the pixel: far from a group the two are
   the same; within a few metres of one its pool takes the middle's
   shape. Only the world's faces' frame block takes the merged list (the
   gate's bits are made over it); the ground and the props keep theirs.
3. **Not built**, weighed:
   - per-piece or per-tile light lists: every light reaches every pixel
     here (above);
   - a coarse light field (a top-down grid of directional irradiance):
     a constant cost, but its error is largest beside the fires, where
     the plaza's orange is strongest (a fire inside a cell, its direction
     lost; an L1 harmonic gives a lone light's back faces a quarter of
     its front's light), and it needs a new pass and binding in every
     world pipeline; the merge takes most of what it would save with the
     error far smaller where it is seen;
   - the glow by the vertex: the city's faces are the original's large
     quads, a pool on a plaza quad would become a ramp between corners;
   - the glow at a lower rate: a pass of its own and an upsample, edges
     to mend; not needed for these numbers.

## Evidence

**The GTX 960** (R2 run `final`, `<lane-scratch>\glow-cheap\r2\20261106-190423-final`,
the build `79d073db` as `C:\OpenMercs\fleet-glow-cheap\glow-79d073db.exe`
with the flight build's packages (`-Fleet C:\OpenMercs\fleet-4c228106`),
`census960.ps1 -Cases city-flight,fight -Seconds 97 -Repeats 2`, each
variant twice in reversed order, the GPU's own timers; ms, medians of
busy, means of the material faces, the two runs within 0.06):

| Case, stretch | default | `tight` | `merged` (12 m) | `merged:20` |
| --- | --- | --- | --- | --- |
| City, 38-62 s (the street burning): busy | 23.75 | **22.78** | **22.40** | 22.18 |
| world_material | 5.81 | **5.00** | **4.72** | 4.50 |
| City, 38-62 s: busy p95 | 31.71 | 30.53 | 30.21 | 29.84 |
| City, 30-97 s: busy | 17.72 | 17.68 | 17.67 | 17.67 |
| world_material | 4.17 | 3.83 | 3.72 | 3.63 |
| City, 5-30 s (no fires): busy | 12.02 | 12.04 | 12.05 | 12.05 |
| Heavy fight (debris review cost run): busy | 33.93 | 33.93 | 33.96 | 33.96 |
| world_material | 0.48 | 0.48 | 0.48 | 0.48 |

Against the light loop's 2.47 ms (round nine's ceiling, 3.34): `tight`
takes 0.81 of it (a third) and costs the busy frame 0.97 less; `merged`
1.09 and 1.35. The fight's world faces hold no fire light worth the name;
nothing moved there. The R2's own stills of every run (at 97 s, the fires
out) are the default's to the pixel.

**The look** (this PC's 3090, the same flight replayed by the self-test,
`<lane-scratch>\glow-cheap\stills\`, `stills.sh` and `cmp.py`; RGB,
against the default; the lit pixels are those the light loop's absence,
probe bit 2, changes by more than 8 levels):

| Still | default again | `tight` | `merged` (12 m) | `merged:20` | the loop gone |
| --- | --- | --- | --- | --- | --- |
| 45 s cockpit: px changed / max / mean over lit | 0 / 0 / 0 | 0 / 0 / 0 | 592,045 / 39 / 1.40 | 936,338 / 84 / 6.28 | 1,240,864 / 194 / 48.0 |
| 45 s pitched | 0 | 6 / 1 / 0.00 | 773,766 / 7 / 0.81 | 1,083,144 / 78 / 19.9 | 1,098,405 / 201 / 83.5 |
| 45 s chase | 0 | 0 | 287,392 / 54 / 0.56 | 581,475 / 72 / 1.63 | 1,299,661 / 193 / 41.5 |
| 55 s cockpit | 0 | 0 | 618,494 / 35 / 3.39 | 754,216 / 80 / 7.23 | 1,127,565 / 180 / 47.0 |
| 55 s pitched | 0 | 5 / 1 / 0.00 | 1,281,713 / 42 / 4.77 | 1,378,411 / 68 / 11.6 | 1,397,745 / 186 / 68.0 |
| 55 s chase | 0 | 1 / 1 / 0.00 | 297,299 / 47 / 0.30 | 367,417 / 75 / 0.60 | 1,551,637 / 195 / 41.5 |
| 70 s (one faint fire left) | 0 | 0 | 0 | 0 | max 4 |

The lit pixels' mean colour: 45 s cockpit `[114.0, 91.3, 66.1]` default,
the same under `tight` and `merged`, `[112.7, 92.1, 66.6]` at 20 m,
`[66.5, 63.6, 55.2]` with the loop gone; 55 s pitched `[110.6, 82.3,
58.8]`, `merged` `[112.8, 83.9, 59.4]`, the loop gone `[42.6, 44.1,
45.0]`. Side by side the `merged` stills read as the default's; the
amplified difference is a smooth patch about a pair of fires on the
plaza, no seam, band or edge (`look\f45-cockpit-merged-diff.png`). At
20 m the pools near the player change shape and the plaza darkens (55 s
pitched: 0.85 M pixels by more than 8): too coarse. A first version of
the merge, grouping each light with the first group within 12 m in the
list's order, differed more (45 s pitched: mean over lit 8.9, max 83) and
would have regrouped as the frame's pick reordered the lights; the grid
replaced it.

**The shader** validates in a device-free test with `GLOW_TIGHT` on
(`the_tight_glow_shader_validates`, since 2026-12-08 a block of
`every_shader_of_this_module_validates`), and every pipeline built on the 3090
and the R2 (no "will not draw" in any run's log; each run said its mode
once, `world glow: ...`).

## Consequences

- `tight` changes no pixel beyond a rounding and costs less wherever the
  falloff's lights reach the world's material faces; it could be the
  default for both presets that draw the falloff, the owner's call.
  Classic draws the box law: neither mode changes it (the lever is read
  only under the falloff).
- `merged` is a look change near clustered fires, for the owner to see.
- The M2: both are fewer instructions of the same kind (a uniform array,
  no storage-buffer pattern, no new binding or pass); the merge is a
  CPU pass over at most 32 lights a world call.
- A new light loop on a material face must take `GLOW_TIGHT`'s path or
  be added to `gated_glow`, or the lever leaves it as it was.
