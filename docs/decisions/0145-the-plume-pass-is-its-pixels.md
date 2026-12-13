# ADR 0145: The plume pass is its pixels, and their noise is hashed once

- Status: **Built**, 2026-11-04, by the fleet's `plumes-cost` lane (round
  five). Drawing only: no `RULE` version, nothing the simulation reads, no
  wire change. The plumes' look is kept: the lattice's table gives the
  same frames to the bit; the two hoists move at most 2 levels in about
  0.2% of a heavy fight's pixels. **Amended** the same day by the
  `plumes-octa` lane: the octagon puffs, built behind a lever and off (no
  time saved on the 960), a blast mark's number rounded, and the half
  path's stills and its 8 ms on the 960 for the owner's decision; and
  again by the `plumes-dynamic` lane: the particles' resolution a Graphics
  setting, Full, Half or **Dynamic, the default** (half only while the GPU's
  own frame is over the budget and the plumes heavy; on the 960's heavy
  fight it saves Half's 8 ms and comes back as the fire dies down).
- Related: [ADR 0100](0100-enhanced-plumes-of-smoke-and-fire.md) (the
  plumes), [ADR 0118](0118-a-wrecks-fire-goes-out.md) (the debris review's
  cost run, its part two), the memory notes `puffs-lead-the-plume-pass` and
  `time-gpu-work-by-the-gpus-timers`.

## Context

The owner's floor for the GTX 960 (the R2): 30 fps at 1080p in a heavy
fight, 60 most of the time. This morning's run on the 960
(`results-fleet-bba1d5ce\20261104-080529`) put the whole plume pass in the
staged heavy fight (`--probe debris-review bet1scn1`,
`MERCS_DEBRIS_REVIEW_COST=1`, `_COST_FIRE=1`) at 21.26 ms of a 64 ms frame
span, 1.16 with the debris left out. The half-resolution path
(`MERCS_PLUMES_HALF=on`) changed nothing (21.18 ms).

The brief proposed, in order: find where the time goes; skip what cannot
be seen (off-screen or sub-pixel plumes, distant smoke merged); work each
puff out once (a compute pass for the shape the vertex stage works out
per corner). Step one was to choose between them.

## What was measured (step one)

Instruments, all off by default (`hardware/plumes.rs`):
`MERCS_PLUMES_PROBE=collapse` (every corner worked out, then laid outside
the view: the vertex stage alone), `=flat` (the pixels covered and
blended, unshaded), `=quiet` (shaded, the noise's lattice a constant: no
hashes); `MERCS_PLUMES_CENSUS=on` (each draw's plumes by kind, the run
drawn one billboard each against the tail drawn 48 each; and on the device
each fragment counted by its plume's kind: shaded, inside the disc, adding
nothing to an eight-bit frame, of a colourless puff); and
`MERCS_DEBRIS_REVIEW_COST_STILLS` (the cost run's frames written).

The staged fight at 1920x1080, "world: plumes and trails" (ms):

| | GTX 960 | RTX 3090 |
| --- | --- | --- |
| as it is | 21.26 | 2.03 |
| collapse (vertex stage) | 0.34 | 0.04 |
| flat (raster and blend) | 1.91 | 0.58 |
| quiet (no hashes) | 10.48 | 0.93 |

- **The vertex stage is a sixtieth of the pass.** Vulkan's pipeline
  statistics on the 3090: 238k vertex invocations a frame (single run 7,446
  plumes, tail 671), 18k triangles out of the clipper, and **68M
  fragments**, 33 times the screen.
- **What can't be seen is almost nothing**: colourless puffs (faded at the
  eye, or at their lives' ends) are 0.07% of the fragments; pixels that add
  nothing to the frame 9%, and those only once their noise is worked out.
  Off-screen puffs shade no pixels; sub-pixel ones a pixel at most.
- **Whose pixels**: of 77M fragments a frame (the census counts each before
  the depth test), 44M are one-billboard puffs (the brands' and thrown
  parts' smoke, the trails, the atmospherics), 16M an explosion's smoke,
  8.6M a fire's smoke, 2.1M the jets', 2.0M the fireballs'. Nearly all
  are shaded as a ball of smoke.
- **Half of a smoke pixel's work is its noise's integer hashes**: two
  value-noise lattices a pixel, each four `pcg` hashes of three steps; on
  the 960 (Maxwell) a 32-bit integer multiply takes several instructions.
- **Why the half path saved nothing**: `plumes_at_half()` is off while the
  GPU timers mark inside passes, as `time960-fleet.ps1`'s do; its run never
  drew at half (no "drawn at half resolution" line in its stdout). At the
  timers' frame level, where it does engage, the device's wait in the
  staged fight is 59.78 ms full against **42.67 ms** half.
- An ordinary fight (a 30 s self-test on bet1scn1): the plumes 0.09 ms of a
  21.27 ms frame span on the 960.

## Decision

Neither proposed step: their reach is the vertex stage (0.34 ms) and the
unseen pixels (a few percent), and a cull of sub-pixel puffs or a merge of
distant ones would change pixels to save almost nothing. The pass is its
smoke pixels' shading, so the work taken out is theirs, keeping the look:

1. **The lattice's hashes worked out once** (`plumes.wgsl`, `hashes`): a
   128 by 128 `R32Float` table of `random(u32(x + 4096), u32(y + 4096),
   7u)` from lattice point -16, made on the CPU by the shader's `pcg` to
   the bit (`plumes.rs`, `lattice_hash`), read with one `textureGather` a
   lattice cell rather than four hashes. Every puff's noise falls inside it
   (offsets under 40, a sear's rim at most 9 out); an explosion's churn runs
   on with the clock and hashes as before outside it. The frames are the
   same to the bit.
2. **A puff's texture's offset and turn at its corners** (`spin_of`, a flat
   varying): the offset's two `fract`s and the turn's `cos` and `sin` were
   worked out at every pixel from values the same at every corner.
3. **The view's sides and the sun's light through a rim at the corners**
   (flat varyings `right` and `up`): `across()`'s normalise and two cross
   products, and a `pow`, were the same for every pixel of every puff.

Flat varyings carry the corner's value exactly where the interpolated
`look` carried it to within rounding, so 2 and 3 move at most 2 levels in
about 0.2% of the pixels.

## Consequences

The 960, the staged fight (ms, "world: plumes and trails"):

| build | plumes | device wait | frame span |
| --- | --- | --- | --- |
| as it is (`probe4`, two runs) | 21.27, 21.27 | 59.88, 59.70 | 64.4, 64.5 |
| 1, the table (`hash1`) | 13.80, 13.80 | 50.92, 50.10 | 60.1, 55.4 |
| 1 and 2 (`spin1`) | 13.63, 13.64 | 50.14, 49.84 | 59.3, 55.3 |
| 1, 2 and 3 (`sides1`) | 13.09, 13.08 | 49.61, 49.16 | 58.8, 54.5 |
| the debris left out | 0.74 | 34.71 | 39.9 |

**21.27 to 13.09 ms, 38% of the pass, 8.2 ms**; the device's wait 59.8 to
49.4 ms. `MERCS_PLUMES_HALF=on` with all three, timers at frame level:
the device's wait 41.17 ms (34.57 with the debris left out), against 42.67
before them. An ordinary fight (the 30 s self-test): the plumes 0.09 to
0.06 ms, frame span 21.3 either way. Results on the R2:
`C:\OpenMercs\package\results-plumes-cost\` (`*-s1-*` step one,
`*-hash1`, `*-spin1`, `*-sides1*`, `*-probe4-again`).

The 3090 (its runs vary by about 0.1 ms, the frame not bound by its GPU):
2.03, 1.46 and 1.51 (1), 1.33 and 1.49 (1 and 2), 1.37 (1 to 3).

- **The pass alone cannot bring the heavy fight to 30 fps on the 960**: with
  the debris left out its frame span is 40 ms (relief ground 14.3, shadow
  map 4.6, and 14 ms between submissions). `MERCS_PLUMES_HALF=on` takes the
  most of what is left of the pass and is unchanged here (it draws the same
  shader, so the table and hoists reach it).
- The stills (the cost run's frames 10, 40, 70, 100, 140, 200, 280 and 350
  on the 3090, `<lane-scratch>\plumes-cost\stills\`): the table
  against today's build 0 pixels in all eight; the hoists at most 2 levels
  in 1,544 to 5,040 pixels a still; a control (the quiet probe) moves 1.2M
  to 1.6M pixels by up to 227 levels, and today's build against itself
  differs in frame 10 only (71,200 pixels: that frame's own variation run
  to run).
- Classic draws the same shader: the table moves none of its frames; the
  hoists move a plume's pixels as above.
- The census found the bolts' missile smoke (364 puffs a frame) in the
  pass's tail, drawn 48 times each (memory `puffs-lead-the-plume-pass`):
  105k of the 238k vertex invocations, a fraction of a millisecond; moving
  them to the front would change the order they blend in, so they stay.

## Amendment: the octagons, and the half path's stills (plumes-octa, round five)

The `plumes-octa` lane, 2026-11-04, on the owner's word: draw each puff as
an octagon fitted about its visible disc ("an excellent suggestion ... I'd
like to see that on the next particle lane"), and put the half-resolution
path's frames beside the full ones for him to decide on. Drawing only, no
`RULE`.

### The octagons: built, measured, and off by default

- **Nothing a puff draws lies outside it, for every kind.** `fs_main`
  discards every fragment whose corner lies outside the unit disc before
  any kind's branch (smoke, flames, sparks, marks, sears, beams, bolts,
  trails and glows alike), and every kind's corners are placed affinely
  (the billboards, the streaks stretched along their way, the marks lying
  on the ground), so the octagon about that disc (the quad's square with
  its corners cut at tan 22.5 degrees, `plumes.wgsl`'s `octagon`) holds
  every pixel, and no kind needed to keep its quad.
- **Drawn** as eight corners a puff joined by an index buffer of six
  triangles (the four cut corners, then the square inside them: the
  triangulation with the shortest inner edges); a puff whose radius on the
  screen is under `MERCS_PLUMES_OCTAGON_FROM` pixels keeps its quad (the cut
  corners laid flat on the square's corners, the quad's own two triangles).
- **The fragments fell by 17%, the time did not.** The census (3090, the
  staged fight, a draw's mean): 77.37M fragments to 64.17M with every puff
  an octagon (64.41M from 16 pixels), the disc's own 60.85M the same to a
  handful. The 960, the plume row (ms, two runs each, `octa1`):

  | build | plumes | device wait | frame span |
  | --- | --- | --- | --- |
  | the base (726d1187) | 13.08, 13.09; again 13.09 | 49.45, 49.10, 49.11 | 59.4, 54.5, 54.8 |
  | octagons from 0 px | 13.10, 13.10 | 48.97, 49.09 | 54.6, 54.5 |
  | from 8 px | 13.09, 13.09 | 49.10, 48.92 | 54.7, 54.9 |
  | from 16 px | 13.09, 13.10 | 49.49, 49.43 | 59.1, 55.1 |
  | from 32 px | 13.12, 13.12 | 49.06, 48.92 | 54.7, 54.6 |
  | every puff its quad | 13.09, 13.09 | 49.13, 49.08 | 54.7, 54.8 |

  The 3090 (its numbers ride the machine's other work, 1.1 to 1.6 ms):
  the octagons from 0 at 1.147 between two runs of every puff its quad at
  1.141 and 1.120; earlier 1.45 and 1.47 against the base's 1.58 and 1.30. **Why**: the cut corners are the fragments
  `fs_main` discards on its first two lines, before the noise and the light
  that are the pass's cost (step one: shading 19 of the 21 ms); taking them
  away takes almost nothing, and the inner edges' doubled 2x2 blocks cost
  about as little. What a puff costs is the 60.85M fragments inside its
  disc.
- **So off by default** (`OCTAGON_FROM` infinite, every puff its quad: the
  quads as the index buffer draws them were the base's to the bit, 0 pixels
  in all eight stills, before the marks' fix below), the lever kept for a GPU where a discarded fragment
  costs more (a tiled GPU such as the M2's, where a shader that discards is
  dearer; not measured here).
- **The stills** (3090, the cost run's eight frames, RGB): the octagons from
  0 pixels against the quads, both with the fix below, move 6,000 to 13,500
  pixels a still, all but 9 to 41 of them by 1 or 2 levels, and 0 to 3
  pixels a still by more than 8 (up to 71: a pixel on a scrape's or a
  ring's hard edge falling the other side by a rounding); the base against
  itself 0 pixels in all eight.
- **A blast mark's number, rounded** (`u32(round(in.look.y))`, was
  `u32(in.look.y)`): it is the same at every corner, but interpolated
  across a triangle it can land a rounding under itself, and the cut number
  is another mark's: its scrapes are drawn speckled with another's. The
  base's own quads did it too: the fix moves 1,000 to 6,500 pixels a still
  of the default frames, 760 to 4,100 of them by more than 2 levels (up to
  67), all on the marks' scrapes: dots of another mark's scrapes gone,
  hardly to be seen under the smoke at 1:1.
- **Classic** draws no plume in the cost run (its debris are the cards,
  "most plumes 0"); its eight stills are the same to the bit before and
  after. Where Classic draws a plume at all its frames move only as the
  default's do (the marks' fix; the octagons are off).

### The half path's still pair

For the owner to decide whether `MERCS_PLUMES_HALF=on` becomes a default or a
setting for slow GPUs (nothing here makes it either): the cost run's frames
40, 140, 280 and 350 at 1920x1080 on the 3090, as it is beside half, this
build (the octagons off), in `<lane-scratch>\plumes-octa\sheets\`:

- `half-pair-whole.png`: the whole frames, shown at half size;
- `half-pair-crops.png`: seven 480x270 crops at 1:1, smoke and fire against
  the buildings and the Mechs, the brands' trails against the sky and a
  building, fireballs and smoke edges over the ground;
- `half-pair-zoom.png`: three edges enlarged three times (the Mech's
  outline through its smoke, a trail over a building, a thrown torso
  against the fire).

What the stills show: the smoke's soft body is nearly the same; the fire's
fine licks and a trail's ragged flames lose their finest grain (each half
pixel four of the frame's); the edges against what stands in front stay
put (`fs_half` tests each of the four depths and keeps the share in
front), softened by a pixel rather than stepped. RGB against full
resolution: 0.3M to 1.5M pixels a still differ, 30k to 57k of them by more
than 8 levels, up to 217.

**Its saving on the 960** (the staged fight, the GPU timers at the frame
level, where the half path engages: its stdout says "drawn at half
resolution"; the `octa2` build, whose octagons from 16 pixels cost and save
nothing, as above):

| | device wait | frame span |
| --- | --- | --- |
| full resolution (three runs) | 48.88, 48.74, 48.62 | 58.5, 54.6, 54.3 |
| `MERCS_PLUMES_HALF=on` (two runs) | 40.92, 40.64 | 47.1, 45.7 |

**8.0 ms of the device's wait** (48.75 to 40.78), and the frame span 55.8 to
46.4 (the first full run's span, 58.5, a slow start; without it 54.5 to
46.4, 8.1 ms). The heavy fight is still under 30 fps with it (the debris
left out its span was 40 ms before the half path, ADR above). An ordinary
fight (the 30 s self-test on bet1scn1) gives the plumes 0.057 ms (the base)
and 0.056 (`octa2`) of a 21.3 ms frame span: the half path is for the heavy
fights alone. Results on the R2: `C:\OpenMercs\package\results-plumes-cost\`
(`*-octa-*`).

## Amendment: the particles' resolution, Full, Half or Dynamic (plumes-dynamic, round five)

The `plumes-dynamic` lane, 2026-11-04, on the owner's word after the half
path's stills: "Could we have it dynamically fall back to the particles'
half-resolution path if the system is struggling to maintain 60fps? Could
also exist as a graphics setting (Full, Half, Dynamic)." Drawing only, no
`RULE`, both presets (Classic draws the same shader).

### The setting

- **Options, Graphics, Detail: "Particle resolution: smoke and fire"**, FULL,
  HALF or DYNAMIC, kept in `graphics.json` as `particle_resolution`
  (`"full"`, `"half"`, `"dynamic"`); **Dynamic by default**, and a file from
  before the row reads Dynamic. It takes effect at the next frame.
- **`MERCS_PLUMES_HALF=off|on|dynamic`** over it, as today's lever was (`0`
  and `full`, `1` and `half` too; any other word is full resolution, said
  once). `hardware/plumes_dynamic.rs` holds the choice; `graphics_settings`
  hands it over at an interactive start and at each change.
- A self-test or a review reads no file (`graphics_settings`), so it draws
  Dynamic unless its lever says otherwise; **where no GPU timer runs** (a
  self-test or a review without the profile, a device with no timestamps)
  **Dynamic draws at full throughout**, so those frames are what they were
  (the archive suites draw with no timer; they were not run here). A profile at
  `MERCS_SELFTEST_PROFILE_GPU=frame` or `submissions` now runs Dynamic: a
  timing of full resolution there needs `MERCS_PLUMES_HALF=off`.

### What Dynamic judges by

**The GPU's own time for the whole frame**: the timers' span, first
timestamp to last, less every gap between two submissions (the GPU idle
while the CPU records), `Timed::busy`. Not the frame's interval: vertical
sync holds that at the display's period whether the GPU is short of it or
not, and a CPU-bound frame is slow for reasons half plumes do not touch.

The timers' marks inside a render pass cannot be used: the half path ends
the frame's render pass at a view's plumes and begins it again, and a mark
inside the broken pass would be lost, which is why `plumes_at_half` refuses
the half path while the timers mark inside passes (`parts` on a device with
timestamps inside passes). That stays: `MERCS_GPU_TIMERS=parts` or the
profile's default still draws at full. **A new level, `submissions`**,
writes every submission's edges and the encoder's marks between passes and
none inside one: the busy time, and the half passes as a row of their own
(`world: plumes and trails`, marked between the world pass's halves). A
window makes its timers at that level for Dynamic where no lever asks for
timers (four query sets read back without waiting, as `MERCS_GPU_TIMERS`
does; no five-second line). The profile's own timers feed it where they run
at `frame` (the span, gaps included) or `submissions`.

### The rule and its thresholds

The budget is **the display's period, never under 60 fps's** (16.67 ms;
`winit`'s refresh rate for the window's monitor; a headless device takes
60): a 144 Hz display is not asked to hold 144 with the half path, a 50 Hz
one 20 ms. `MERCS_PLUMES_BUDGET_MS` over it, for a test.

| | to half | back to full |
| --- | --- | --- |
| window | the last **0.5 s** of timed frames at full | the last **3 s** at half |
| the frames' test | **3 in 4** over the budget | **9 in 10** with their estimated full cost within **85%** of the budget (14.17 ms) |
| the plumes | the median frame draws **20,000 puffs** or more | or every frame under **10,000** |
| hold | at least **2 s** since it last came back | at least **5 s** since it went |
| fewest frames | 6 | 6 |

A puff is one billboard: a single-billboard plume (a mark, a trail's or a
bolt's puff) one, every other plume 48.

**The estimated full cost** of a frame drawn at half is its busy time with
the half passes scaled up: `busy + (4 - 1) * plumes`, `plumes` the half
passes' own row. Four is the most the full pass can cost against the half
passes (four times their pixels, the same corners); the 960's staged fight
puts the truth near 2.3 (the plumes 6.30 ms at half, and 8.0 ms saved), so
the estimate errs high and Dynamic stays at half longer than it need. An
estimate that erred low would bring it back to a full resolution that
cannot hold the budget, and send it to half again: the flicker the holds are
there to stop. A ratio measured across each switch (the full frames before
it against the half frames after) was built first and dropped: the fight's
plumes grow across the switch, and the 960 measured 1.00.

**Why these numbers**: the puffs are a census of both kinds of fight on the
3090 (the profile's trace, `MERCS_PLUMES_DYNAMIC_TRACE=1`): the ordinary
30 s self-test on bet1scn1 draws a median 2,891 puffs a frame and at most
6,611; the staged heavy fight 15,600 to 92,300 while it burns, 30,000 at its
end, and falls under 20,000 about ten seconds of play on and under 10,000
about eighteen (the cost run run on to 1,800 frames). Heavy from 20,000 is
three times the ordinary fight's most; light under half of it leaves a gap
the plumes must cross both ways, so a fight on the edge holds its state. The
0.5 s and three in four are the brief's "a short while": a single slow frame
(a bake, a load) never meets them. The 3 s, nine in ten and 85% are its
"with margin for a longer while"; the holds are the least time either way,
so the fastest a switch can follow a switch is 2 s, and a cycle takes 7 s at
the least.

### What a switch looks like

A switch changes one frame to the next: the frame before is drawn at full
resolution and the next at half, nothing faded. What changes is what the
half path changes (the octagons' amendment above): the smoke's body nearly
the same, the fire's fine licks and a trail's ragged flames a pixel softer,
the sparks' thin streaks dimmer and wider, the edges against what stands in
front softened by a pixel and not stepped. At a cut in a heavy fight it
reads as the fire going a little softer; nothing jumps.

The pair, on the 3090 at 1920x1080 (the cost run with `MERCS_PLUMES_BUDGET_MS=2`
so that the 3090 switches, stills of every frame, the switch at the cost
run's frame 25, "dynamic to HALF at 1.54 s ... (frame 26)" in the timer's
count from one), in `<lane-scratch>\plumes-dynamic\sheets\`:

- `switch-pair-24-25.png`: frames 24 (full) and 25 (half, the frame it
  switched), whole at half size and three 480x270 crops at 1:1 shown at
  twice their size (the fireball with the thrown torsos, the Mech in its
  smoke, a fire on the ground at the left);
- `same-frame-25-full-half.png`: frame 25 drawn at full and at half (the
  `MERCS_PLUMES_HALF=off` and `on` runs), the switch's own change without
  the frame's motion.

Dynamic's frame 24 is the Full run's to the bit and its frame 25 the Half
run's to the bit (0 pixels each). Frame 25 at half against full: 577,714
pixels differ, 32,008 of them by more than 8 levels, up to 217; the motion
from frame 24 to 25 moves 1.80M pixels (1.79M from 23 to 24, both full), so
at the frame's own pace the switch is lost in the fight's motion.

### On the GTX 960

The staged heavy fight (`--probe debris-review bet1scn1`, the cost run
with its volleys, `time960-plumes-cost.ps1 -Only plumes`, the profile's
timers at `submissions`, the hold off), this build (`d778bb2a`'s drawing,
the `fleet-plumes-dynamic-3a17b662.exe` client), two runs each, ms:

| | device wait | frame span | the half passes |
| --- | --- | --- | --- |
| Full (`MERCS_PLUMES_HALF=off`) | 36.16, 36.42 | 45.1, 41.6 | (in the world's pass) |
| Half (`on`) | 28.39, 28.32 | 34.7, 34.0 | 6.31, 6.30 |
| **Dynamic** | **28.37, 28.36** | 34.3, 34.2 | 6.24, 6.24 |

**Dynamic saves what Half does, 8.0 ms of the device's wait** (36.29 to
28.37), the same 8 ms as at the octagons' amendment, from a lower base:
the round's other lanes (the cockpit's paint, the lights' cull) took the
full fight from 48.75 to 36.3. In both runs it went to half at the fight's
27th frame: "dynamic to HALF at 0.95 s: the GPU's frame 17.41 ms (mean of
14 frames in 0.5 s, 11 of them over the 16.67 ms budget), 34362 puffs a
frame (heavy from 20000) (frame 27)"; 26 frames at full (busy 15.9 and 16.7
ms), 333 at half (24.6).

**And back**: the cost run run on to 1,500 frames
(`MERCS_DEBRIS_REVIEW_COST_FRAMES=1500`) went to half at 0.92 s (frame 27,
17.42 ms) and came back at 47.17 s: "dynamic to FULL at 47.17 s: the GPU's
frame 17.98 ms at half, full estimated 20.36 ms (ratio 4; mean of 88 frames
in 3.0 s, 0 of them within 14.17 ms); the plumes light, 9707 puffs a frame
(frame 1153)". The 960 never holds 60 in this fight, so it is the plumes'
fading that brings it back, not the fit; after it, 346 frames at full,
busy 14.2 ms on the mean, 57 of them over the budget with the plumes light,
and no switch: what is left of the frame is not the plumes'. The device's
wait over the whole run 25.33 ms.

**An ordinary fight** (the 30 s self-test on bet1scn1, `-Only fight`):
1,800 frames, all at full, no switch; the GPU's frame 11.07 ms on the mean,
never over the budget, the plumes at most 6,611 puffs; the frame span 16.79
ms.

Results on the R2: `C:\OpenMercs\package\results-plumes-cost\`
(`*-pd2-full`, `*-pd2-half`, `*-pd2-dyn`, `*-pd2-dynlong`, `*-pd2-fight`;
`*-pd1-*` the first build's, the same within 0.4 ms); the switch lines in
each run's `stdout.log` (every frame's sample beside them, the trace on),
copied to `<lane-scratch>\plumes-dynamic\pd2\`.

### On the 3090

Dynamic never switches (the profile's trace on, the first build,
`5495f156`, whose rule to half is this one's): the staged fight's GPU frame
2.7 to 3.9 ms (the most 12.2, a first frame), 359 frames at full; the
ordinary self-test's 1.56 on the median and 12.4 at most, 1,800 frames at
full. **A window** (this build, `--scene` of the 960 census's bet1-cockpit
flight, 60 s, vertical sync on at 144 Hz): "gpu timers: the submissions'
edges for the particles' Dynamic resolution, 4 query sets read back without
waiting", the budget 16.67 ms (the display's 6.94 is under 60 fps's), 5,074
frames timed and fed, the GPU's frame 1.38 ms on the mean and 14.07 at most,
all at full.
