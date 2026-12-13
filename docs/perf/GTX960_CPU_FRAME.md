# The GTX 960's CPU frame (fleet round six, lane cpu960)

The owner's goal for the R2 (i7-6700T, 4 cores at 2.8 GHz, 35 W; GTX 960):
**60 fps most of the time at 1920x1080.** His desk census of 2026-11-04
(bet1scn1 with the relief ground, windowed) read the CPU's frame as nearly
as heavy as the GPU's: cockpit CPU 15.0-15.7 ms against GPU 16.6, chase
13.0 against 14.6, the net client on FRE2 12.8. This document says where
the CPU's frame goes on the 6700T, part by part, and what would cut each
part. **It is a measurement: nothing drawn or played changed.** The lane
added timers (the CPU split below) and fixed the census script.

Builds timed: this lane's `fleet/cpu960` on `fleet/main` d890ce31, the
same game as the flight build 8b2d6dc8 plus the timers (r1 at cf4bc8b8, r2
at 5dfbf504, r3 at e525254b; each only finer timers than the last). On the
R2 over SSH (session 0, no desktop) the self-tests and replays run; a
window draws nothing there, so the windowed numbers are the owner's desk
census (`<lane-scratch>\frame960\results\20261104-233955\`,
`20261104-235050\`, `20261104-130403\`) and this PC's. This PC: a Ryzen 7
5800X with an RTX 3090, shared with the fleet's other lanes' builds while
it was timed.

Raw logs: `<lane-scratch>\cpu960\r2results\` (the R2: cpuA, cpuB,
cpuC, cpuD) and `<lane-scratch>\cpu960\census\results\` (this PC: pcA,
pcB). Notes and every invocation: `<lane-notes>\cpu960.md`.

## The answer first

1. **The census's CPU column is not the CPU's work.** A window's
   `compose_ms` runs from the frame's start to the present being asked
   for, and holds `acquire_ms`, the wait for the window's next image
   (`Hardware::begin_frame`, `surface.get_current_texture()`), which is
   where a GPU two frames behind holds the CPU. At the owner's desk the
   wait was 4.7 ms median in the cockpit, 3.8 in the chase view and 6.4 on
   FRE2. **The CPU's own work** (compose less the wait) was **9.7 ms**
   median in the cockpit, **8.8** in the chase view and **6.2** on FRE2,
   not 15.0, 13.0 and 12.8. The frames were the GPU's: the cockpit's
   interval (15.3 ms median) is the GPU's span (15.3). `census960.py` now
   prints `work` beside `cpu`.
2. **The 95th percentile's 33 ms frames are the GPU's.** In the cockpit
   run's 524 frames over 25 ms the GPU was busy 26.4 ms (median), the CPU
   worked 12.3. They come from 40 s into the owner's flight, as it walks
   into the city: the world's faces 1.6 to 7.4 ms of GPU, the props 1.0 to
   2.5, the plumes 0.1 to 2.2, the ground 4.0 to 5.9 (the chase view: the
   props 0.9 to 7.2, the faces 1.5 to 9.7). That is a GPU census's
   question, not this one's.
3. **But 8% of the desk's frames had more than 16.7 ms of CPU work, and in
   them every part of the frame was two to three times slower**: per
   simulation step 0.24 to 0.62 ms, the lit phase 2.5 to 7.7, the HUD 1.4
   to 3.2, the cockpit 3.1 to 6.5, the window's frame before the drawing
   0.45 to 1.9. They are spread through the run (10 to 44 a 5 s window),
   not in the city alone. Work that grows evenly in every part is the CPU
   running slower, not more work. The R2's self-tests in session 0 do not
   show it; a candidate is the R2's **Balanced** power plan (minimum
   processor state 5%) with the CPU idle in the acquire's wait every
   GPU-bound frame, unproven. See *The slow frames* and the desk check
   that would settle it.
4. **The CPU's own frame on the 6700T is about 8 to 10 ms**, of which no
   single part is more than 1.5 ms. And **every line printed stalls a frame
   about 24 ms on the R2** (two a flight every 5 s: *The slow frames*),
   but only under the census's own redirect, which round seven replaced:
   the census's runs no longer pay it, and the launcher's flights never did.
   The largest parts of the work: the Enhanced HUD redrawn
   every frame (1.4-1.8 ms), the cockpit's instruments (1.4-1.8, most of
   it the dash radar redrawn every frame), the simulation's three steps a
   frame (0.8-0.9 for the simulation, three quarters of it the relief's;
   1.1 with the client's share), the
   props and the shadow map's casters (about 1.6 together), the Mechs'
   planted walks (0.3-0.6), the device's recording and submits (0.5-0.8).
   *The ranked list* gives each.

## How to read the numbers

- **The CPU split** (`MERCS_LIT_SPLIT`, `crates/mercs-client/src/lit_split.rs`):
  marks through the CPU's frame, each part the time since the mark
  before. Before this lane it covered the lit phase, the cockpit's, the
  props', the device's pass and the original HUD's tail; this lane added
  the steps (`step:`), a net game's (`net:`), the window's frame before
  the drawing (`predraw:`), the gather (`gather:`, the image's wait left
  out), the sprites phase (`sprites:`), the shadow map's casters
  (`casters:`, `props casting:`) and the Enhanced HUD element by element.
  Every 900 frames (`MERCS_LIT_SPLIT_EVERY`) it prints each part's mean a
  frame. `census960.py --split <results>` reads the lines, the first left
  out (the loading), and groups the parts by prefix. A part is a mean over
  every frame, so a part that runs once in ten frames shows a tenth.
- **The self-test** (`--selftest <map>`, `MERCS_SELFTEST_PROFILE`, hold
  off) composes the cockpit view, steps the simulation at 60 frames a
  second of simulated time (three steps a frame, as a 60 fps flight does)
  and waits for the GPU after each frame (the device phase, which the CPU
  columns leave out: memory `selftest-device-phase-is-the-gpu-wait`). The
  `*-replay` cases replay the standard run's script (70 s: walking,
  firing, turning, standing) recorded again with the relief
  (`record_relief.py`), so the ground is the one a flight draws. Its CPU
  is the CPU's work alone: what it does not have is the window's own
  work (the interpolation's poses, the acquire) and the owner's flight's
  walk into the city.
- **The split's parts sum** to the profile's phases plus steps and the
  gaits, which the profile's phases do not time (city replay: parts 8.2
  ms; steps and compose 7.7 ms, the gaits 0.6).
- Two repeats, the second in reverse order, agreed to within 0.15 ms in
  every group on the R2.

## The census

The R2 (6700T) against this PC (5800X), CPU ms a frame (self-tests: steps
plus compose less the device's wait; windows: compose less acquire,
median), and the GPU's busy time.

| Case | R2 CPU | R2 GPU busy | PC CPU | R2 / PC |
| --- | --- | --- | --- | --- |
| City self-test (bet1scn1, cockpit) | 7.55 | 10.79 | 5.50 | 1.37 |
| Desert (gra3scn1) | 6.29 | 10.35 | 4.95 | 1.27 |
| Canyon (sig2scn1) | 7.89 | 10.93 | 6.57 | 1.20 |
| Base (lut4scn1) | 6.63 | 8.57 | 5.57 | 1.19 |
| City replay (relief) | 7.72 | 10.60 | 6.24 | 1.24 |
| Canyon replay (relief) | 8.06 | 11.24 | 6.64 | 1.21 |
| Base replay (relief) | 7.07 | 9.62 | 6.06 | 1.17 |
| City, Classic preset | 1.94 | 1.16 | - | - |
| Heavy fight (debris review cost run) | 10.38 compose | 30.73 | 7.4 compose | 1.40 |
| Owner's flight, cockpit, window (desk) | **9.7** work | 16.6 | 5.3 (at 171 fps) | - |
| Owner's flight, chase, window (desk) | **8.8** work | 14.6 | 4.6 (at 195 fps) | - |
| FRE2 net client, cockpit (desk) | **6.2** work | 12.5 | 2.0 (at 390 fps) | - |

This PC's self-tests were timed while other lanes built (pcA); its
second run (pcB, quieter; its windows and the fight are pcB's) put the
same city replay at 5.42 ms, R2 / PC 1.42. **What scales with the CPU**: the HUD's and the cockpit's drawing,
the simulation and the gaits, 1.3 to 1.85 times this PC's (`hud: weapons`
1.85, `hud: compass` 1.82, `gather: world lists` 1.55, `step: simulation`
1.46). **What does not**: the device's recording and submits
(`device: record` 1.24, `device: submit` 1.03), the cockpit's screens
handed to the device (0.9-1.35) and the relief ground's recording (1.0-1.2)
are the driver's and the memory's, as fast on the 6700T as on the 5800X.

A window at the PC's 171-195 fps steps the simulation less than once a frame;
at 60 fps it steps three times, so the window's `step:` parts are a third or less
of the R2's in this table's PC column.

## Where it goes

The city replay on the R2 (cpuB, r2 build; mean of two; ms a frame):

| Group | ms | Its largest parts |
| --- | --- | --- |
| The cockpit's instruments | 1.44 | instruments update 0.67 (the dash radar's page 0.42 of it, redrawn every frame: 3% of frames unchanged, never served from the screens' cache; every other page is served 83-89% of frames), handed to the device 0.43, readings 0.16, Mech cards 0.08 |
| The Enhanced HUD | 1.43 | weapons table 0.74, Mech cards 0.21, handed to the device 0.21, compass 0.15, centre 0.09 (canyon: the lance 0.18, the Mech cards 0.36) |
| The simulation's steps | 1.06 | the simulation 0.79, the client's share 0.15, the props struck 0.07, Enhanced's pieces 0.04 (three steps a frame) |
| The device's recording | 0.81 | record 0.35, submit 0.11, before 0.11, the uploads (water 0.06, terrain, instanced, world) |
| The shadow map's casters | 0.66 + 0.32 + 0.15 | the far casters (G7) 0.35, the ground's 0.18, the faces 0.07, the world's 0.05; the props cast 0.31 (select 0.22, the fit 0.06, refitted 0.94 times a frame); the layers ended 0.12 |
| Before the drawing | 0.64 | the Mechs' planted walks (gaits) 0.64 |
| The sprites phase | 0.53 | the river's water 0.39 (its triangles rebuilt about the eye every frame), the plumes gathered 0.11 |
| The lit phase | 0.43 | the relief ground 0.17, the world 0.14, the dressing 0.08 |
| The props in view | 0.37 | select 0.20, instances 0.15, the fit 0.01 (refitted 0.02 times a frame) |
| The gather | 0.30 | the world's lists 0.25 |
| Sound | 0.03 | |
| **Sum** | **8.2** | |

On the canyon replay the props weigh more (1.3) and the HUD's and
cockpit's elements more (1.8 each); on the desert less of everything
(6.2). Under the Classic preset (the 8-bit world, no relief, the
original HUD) the CPU frame is 2.1 ms: the original HUD 0.53, the gaits
0.39, the world's lists 0.28, the simulation 0.16.

**The simulation with and without the relief** (cpuD: round five's
flat-floor recordings of the same script, `*-replay-flat`, against the
relief ones): `step: simulation` 0.19 ms a frame flat against 0.79 with
the relief on bet1scn1, 0.29 against 0.92 on sig2scn1. **The relief is
three quarters of the simulation's CPU**, about 0.6 ms a frame (0.2 ms a
step). The flat recordings are of an older ruleset (round five's), so a
little of the difference may be other rules; the relief is the one that
changes what every step queries (the support's heights under each Mech
and the relief's tiles). The whole CPU frame: 6.05 ms flat
against 8.20 with the relief on bet1scn1.

**The windowed flight** adds what a self-test does not have. On this PC's
window (the owner's relief flight, cockpit, pcB) the props and their
casters were 1.2 ms (the props in view 0.53, their casting 0.33, the far
casters 0.34), against 0.97 in the PC's city replay: the flight walks into
the city's props. The window's frame before the drawing was 0.30 ms (the
gaits 0.27, the interpolation and cameras the rest). At the desk the
6700T's windowed phases (medians, cockpit) were: the steps 0.70 (3
steps), the frame before the drawing 0.48, the gather 0.71 (its image's
wait left out), the lit phase 2.6, the sprites 0.52, the HUD 1.39, the
cockpit 3.1 (which holds the world pass's recording and submit: the
device's work at the frame boundary is charged there, which is why the
chase view's cockpit phase is still 1.5 ms). The desk split, part by part
on the 6700T's window, is the desk script's (below).

**The net client** (FRE2, this PC, the lane's own server and three bots on
loopback): the network's parts are small. The socket pumped and the
snapshots decoded, the inputs stamped, the prediction and the others
sampled come to 0.06 ms a frame at 360 fps, 0.09 ms a simulation step,
so about 0.4 ms on the 6700T at three steps a frame; 1756 of 1756 server
states agreed. FRE2's frame is the HUD's and the cockpit's: no floor, no
props. The desk's FRE2 CPU work of 6.2 ms is that: the HUD 1.8, the
cockpit 2.2 (the world pass's submit inside it), the steps 0.6 (2 steps).

**The heavy fight** (`--probe debris-review bet1scn1`, the cost run's
360 frames of a staged fight with its fires, cpuC, r3 build): the split,
which times the probe's steps too, sums **14.8 ms** a frame on the R2,
against the GPU's 30.7 busy: the HUD 2.3 (the weapons table 1.4, every
weapon cycling), the sprites phase 1.9 (the plumes gathered 1.2, the
water 0.5, the plumes drawn 0.2), the device 2.0 (record 1.1, before
0.4-0.5), the steps 1.9 (the simulation 1.33, the client's share 0.29),
the lit phase 1.4 (the world 0.5, the dressing 0.5, the ground 0.3), the
cockpit's instruments 1.3, the casters 1.2, the props 1.0 and their
casting 0.8, the gather 0.6 (the world's lists 0.5). The fight is the
GPU's at 30 fps; its CPU is half the GPU's frame. The plumes' gathering
(`client.plumes.about`, the dressing's fires, the sprays, the bolts and
the missile trails spliced into one list every frame) is the one part the
fight multiplies by ten.

## The slow frames

**Every line printed held the frame about 24 ms on the R2.** The desk's
cockpit run has a frame whose steps took 24 ms at every whole 5 s (10.0,
15.0, 20.0, ... s: the `frame:` rate line, printed in `App::redraw` before
the steps) and another whose frame before the drawing took 24 ms a third
of a second later (10.3, 15.3, 20.3, ...: the `mech gait:` cost line,
printed by `Client::step_mech_gaits` every 5 s of simulation). The R2's
self-test (cpuC, `spikes`: `MERCS_LIT_SPLIT=11` prints each frame whose
parts pass 11 ms) shows the same: the gaits 24 ms on every 300th frame
(the same line), and 24-26 ms in `device: before` or `step: client` on
the frames where other lines print. On this PC (pcC, the same build and
the same redirect) those frames cost 0.2-4 ms more than their neighbours,
not 24. A direct test on the R2 of twenty single-line writes to a held
file (`tools/perf/census960/writetest.ps1`) took 0.05 ms each, but one of them 23.7 ms; so the
stall is the R2's write path for the redirected stdout (an on-access
scan, or the file's growth: not proven which), not the formatting. The
launcher reads a flight's stdout through a pipe too
(`Launch-WorldReview.ps1`, `ReadToEndAsync`); whether a launcher flight's
prints stall the same is a desk question. In an ordinary flight two lines
print every 5 s: **two frames of 24 ms or more every 5 s, a dropped frame
each at 60 fps.** The lever is in *The ranked list* (item 0).

**The cause, and the census fixed (round seven, lane census-redirect).**
Round six's lane print-stall found the cause on the R2
(`<lane-notes>\print-stall.md`): the stall is
PowerShell's `Start-Process -RedirectStandardOutput`, the census's way of
starting the client. The file it hands the client behaves as one written
through to the disk: 25 ms a line when lines are 200 ms or more apart
(the same in a Defender-excluded folder, and the same for a file the
program opens itself with `FILE_FLAG_WRITE_THROUGH`). A .NET pipe, as the
launcher reads a flight's output (`Launch-WorldReview.ps1`), costs 0.05 ms
a line, cmd's `>` 0.07, the console 0.04. So the owner's launcher flights
never paid it, and the census's every run did. The owner's word: fix the
census, not the client (the client's writer thread waits, parked, on
`fleet/print-stall`). `census960.ps1` now starts the client, and the net
case's server and bots, through pipes (`Start-Logged`): .NET's thread pool
copies each pipe into the same `stdout.log`, `stderr.log`, `server.log`,
`bot<n>.log` files, the bytes as the program wrote them (UTF-8, no BOM).
The cases, the results' layout, `-Exe`, the timeouts and the kills are as
they were. One difference: the console's `exit` line now gives the client's
exit code (`exit 0`), where `Start-Process`'s object gave none (`exit ,`).

Measured on the R2 over SSH (`fleet-2164d0a8.exe`, round six's flight build;
`city-replay`, 60 s, 3600 frames; `base`, and `spikes` with
`MERCS_LIT_SPLIT=11`, which prints every frame whose parts pass 11 ms).
Round six's script (80ea3683, `census960-80ea3683.ps1` on the R2) and the
new one, interleaved, twice each:

| | old 1 | old 2 | new 1 | new 2 |
| --- | --- | --- | --- | --- |
| `spikes`: frames with one part of 15 ms or more (frames 2-3589) | 21 | 32 | 1 | 0 |
| `spikes`: gait-line frames (every 300th) with `predraw: gaits` 24-25 ms | 10 | 12 | 0 | 0 |
| `spikes`: frames over 11 ms printed | 79 | 118 | 52 | 37 |
| `base`: whole frames median / p95 / p99 ms | 16.6 / 24.6 / 27.4 | 16.6 / 25.0 / 29.3 | 16.6 / 24.5 / 26.6 | 16.6 / 24.5 / 26.6 |
| `spikes`: whole frames median / p95 / p99 ms | 16.6 / 24.6 / 28.3 | 16.7 / 24.8 / 31.1 | 16.7 / 24.5 / 26.9 | 16.6 / 24.5 / 26.5 |

Under the old launch every print-line frame carried one part of 23.5-28
ms (`predraw: gaits` at the `mech gait:` line's frames, `device: before`
or `step: client` where other lines print), its whole split 31-56 ms
against the 8-10 ms of its neighbours. Under the new launch none does:
the one frame of new 1 over 15 ms (frame 1044, `step: client` 15.5) is on
no printed line's frame. The median and the p95 do not move (this
self-test is the GPU's: 16.6 and 24.5 ms either way); the p99 falls 1-4
ms, and fewer frames pass 11 ms because each spike line no longer stalls
the frame after it. Logs and the summary:
`<lane-scratch>\census-redirect\results\` (`summary.txt`,
`summarise.py` beside it); on the R2
`C:\OpenMercs\package\census960\results\*-redir-*`.

So the census's frames before round seven carry these stalls (every
print-line frame of a cockpit, chase or self-test run, cpu960's tables
above included); a census from round seven on does not. The parts' means
above are high by up to about a tenth of a millisecond for it (one 24 ms
gait frame in 300 is 0.08 ms on the gaits' mean).

**The rest of the desk's slow frames** (8% with more than 16.7 ms of CPU
work, every part two to three times slower, spread through the run) did
not show in the R2's self-tests in session 0: there, apart from the
prints and the self-test's last frames (where it writes its images), the
frames over 11 ms had each part within 1.1-1.6 times its mean, 81 and 89
frames of 3600 in two runs. So they belong to the desk's window: the
desktop session (its compositor, the windowed present), the power plan
on a window's frames (Balanced, the minimum processor state 5%; a
window's acquire waits asleep, which may let the clock fall more than a
self-test's wait does: unproven), or another process on the desk. The
desk script's `spikes` variant prints them part by part, and a second
run under High performance tells the power plan's share.

## The ranked list

Each cost in ms on the 6700T (the R2's self-tests; the window's where
said), what would cut it, an honest guess of the saving, and the risk.
Ranked by the saving expected; the simulation (4) is placed by its size,
its saving unknown until it is profiled. None is a large win alone: the
CPU's frame is about 8 to 10 ms of many parts. Together the first five could take 3 to 4 ms off it, which buys
headroom for the heavy fight and for the slow frames, not frame rate
today (the GPU holds the frame at 15-17 ms).

0. **The prints (24 ms, twice every 5 s in a flight; more where a
   message prints).** Each `println!` on the frame's thread waits for the
   redirected stdout's write, which on the R2 took about 24 ms every time
   it was timed. **Lever**: the client's log lines through a writer thread
   (a channel; the lines kept in order, flushed at exit and on a panic),
   or the periodic lines (`frame:`, `mech gait:`, the frame log's) only
   under a lever. **Saving**: the hitches themselves, two dropped frames
   every 5 s. **Risk to the look**: none; a crash's last lines must still
   reach the log (flush on panic). Replays and soak untouched. Check it at
   the desk first: the launcher's pipe may not stall as the census's
   redirect does. **Done another way (round seven):** the launcher's pipe
   does not stall (print-stall: 0.05 ms a line); the census's redirect
   did, and the census now starts the client through pipes too: every
   print-line stall gone (*The slow frames*). The client is unchanged;
   the writer thread stays parked on `fleet/print-stall`.
1. **The Enhanced HUD, redrawn every frame (1.4-1.8 ms; 2.3 in the heavy
   fight).** Every frame
   lays out every element's text and shapes into the instrument canvas
   (`enhanced_hud::draw_placed`), packs them and hands them to the device,
   though most frames show what the last showed. The weapons table alone
   is 0.74 ms. **Lever**: the cockpit's screens' cache (task B4,
   `PageKey`) for the HUD's elements: each element's instances kept with a
   key of the readings it draws (rounded as it draws them), drawn again
   only when the key moves; the `Check` mode the screens have (draw both,
   say when the cache would have been stale) proves the keys. **Saving**:
   about 0.8-1.2 ms (the HUD's own 1.2 less what moves each frame: the
   blinking, the sweep). **Risk to the look**: none where the keys are
   complete; a missing reading draws a stale element, which `Check`
   finds. **Replays and soak**: untouched (drawing only).
2. **The cockpit's dash radar, redrawn every frame (about 0.4 ms of the
   instruments' update, and most of the 0.43 ms handed to the device).**
   Its page is never served from the screens' cache (3% of frames
   unchanged); every other page is. **Lever**: draw the radar's page at
   30 Hz (its contacts move a few pixels a frame), or move its moving parts
   (the sweep, the contacts) into the screen shader over the still
   contours `radar_map` already keeps. **Saving**: 0.3-0.5 ms. **Risk**:
   at 30 Hz the radar's contacts step at half the frame rate, visible to
   someone watching the dash closely; the shader route has none, but is
   more work. Drawing only.
3. **The shadow map's casters (about 1.1 ms: the far casters 0.35, the
   props cast 0.31, the ground's 0.18, the faces and the world's 0.12,
   the layers ended 0.12).** Each cascade gathers its casters every frame;
   the props' casting fit is refitted at every call (0.94-1.44 times a
   frame), because the cascades share one kept fit and each asks for its
   own reach (`Dressing::draw_with`, the fit's stamp holds the limit).
   **Lever**: a kept fit per cascade (the refit's select then runs about
   once a second); the far casters' copies kept per cascade while its box
   moves less than a cell. **Saving**: 0.1 (the fit) plus 0.2-0.3 (the far
   casters). **Risk**: none for the fit (the same selection); the far
   casters kept a frame or two can lag a shadow by that much at a
   cascade's far edge, unseen at that range. Drawing only.
4. **The simulation's steps (0.8-0.9 ms for three steps; 1.06-1.18 with the
   client's share).** The recovered simulation, 0.26-0.31 ms a step. About
   0.6 ms of it is the relief's (0.19 ms flat, 0.79 with the relief on
   bet1scn1: *Where it goes*). **Lever**: a profile inside `mercs-sim`
   (the AI's sight lines, the support's height queries against the relief
   tiles, the collision) and a cache where a query repeats within a step;
   the results must be bit for bit the same. **Saving**: unknown until
   profiled; the relief's share is the candidate. **Risk to the look**:
   none; **to the replays and the soak**: the whole risk is there, and
   `lane-sp-check.sh` is the gate.
5. **The props in view and their instances in the window's city (about
   1.5 ms in the owner's flight on the 6700T, from this PC's 1.2 ms at the
   measured 1.25 ratio; 0.37 in the city replay's self-test).** The
   selection walks the dressing's cells and copies each frame
   (`select_with`). **Lever**: keep each cell's selection between frames
   while the eye stays within a fraction of the cell's nearest LOD band,
   and select again only the cells whose band the eye crossed. **Saving**:
   0.3-0.6 ms in the city. **Risk**: none if the bands are the same
   test; a missed crossing draws a prop at its last detail for a frame.
6. **The Mechs' planted walks (0.3-0.64 ms).** Every walking Mech's legs
   are solved each frame on the distance ladder (`mech_gait::solve_every`),
   seen or not. **Lever**: solve a Mech outside every view's frustum (and
   the shadow's) at the ladder's slowest rate. **Saving**: 0.2-0.4 where
   most Mechs are behind or far. **Risk**: a Mech turned into view walks
   a frame or two from a stale stride: the feet's slide on the first
   frames. Drawing only (the simulation does not read the gaits).
7. **The river's water (0.39 ms in the city, plus 0.06 to upload).**
   `river_water::triangles_about` rebuilds every vertex about the eye each
   frame. **Lever**: upload the river once about a fixed origin and hand
   the eye's offset to the shader. **Saving**: about 0.4 ms where a river
   is drawn. **Risk**: none (the same vertices, f32 precision about an
   origin within the river's reach). Drawing only.
8. **The device's recording and submits (0.5-0.8 ms).** Does not scale
   with the CPU (the driver's). Two passes a frame. **Lever**: fewer
   submissions (the cockpit's screens and the world in one encoder).
   **Saving**: 0.1-0.2. **Risk**: none; the order of the passes is kept.
9. **The world's lists and the floor's sort (0.25-0.3 ms)**, and **the
   plumes gathered (0.11-0.19)**: small, each a per-frame rebuild of a list.

What is not on the list: the net client's own parts (0.4 ms at most on
the 6700T), sound (0.03), the toolkit (egui draws nothing in a flight:
the `ui` phase is 0), the gather's adoptions and views (0.01).

## Running it again

`tools/perf/census960/census960.ps1` runs on the R2 (or, with `-Root`,
`-Here`, `-Fleet` and `-Remake`, on another PC's copies). Every run now
sets `MERCS_LIT_SPLIT=1000` and `MERCS_COCKPIT_SCREEN_PROFILE=1`, so its
`stdout.log` carries the split and the screens' table; `python -I
census960.py --split <results>` prints them. The R2's census folder
(`C:\OpenMercs\package\census960\`) has `flights\` holding
`tools/perf/standard-run/*.flight.json` and
`tools/perf/census960/flights/*.flight.json`. This lane's copy there is
`census960-cpu960.ps1`, its builds in `C:\OpenMercs\fleet-cpu960\`
(`fleet-cpu960-r3.exe` with its own `mercs-server.exe` and
`mercs-bot.exe`: a net case needs the server and bots of the client's
own build).

**Since round seven** the R2's `census960.ps1` is the repo's copy, which
starts the client, the server and the bots through pipes (*The slow
frames*); the R2's earlier `census960.ps1` is kept beside it as
`census960-pre-redirect.ps1`, and round six's repo copy as
`census960-80ea3683.ps1`. The other copies there (`census960-cpu960.ps1`,
`-gv`, `-gv2`, `-cp`, `-lc`, `-shadow`, `-old`, `-pre-flight6`) still start
the client with `Start-Process -RedirectStandardOutput` and pay about 25 ms
at every printed line: run `census960.ps1`, which takes their arguments.

**The relief.** A replay builds its mission under the recording's ruleset
and relief recipe, so round five's standard-run recordings drew the flat
floor in every bet1, lut4 and sig2 window case and every `*-replay` case
(flight6). The bet1 windows now replay the owner's relief flight
(`flights/bet1scn1-relief.flight.json`); the lut4 and sig2 windows and the
`*-replay` self-tests replay `<map>-standard-relief.flight.json`, the
standard script recorded headless with `record_relief.py`
(`--record-standard-run` under the census's Enhanced environment: relief
recipe 7, this build's Enhanced ruleset; the Catapult alive at the end of
each). The `*-replay-flat` cases keep round five's recordings. Each run
that drew no relief says `NO RELIEF GROUND`. The new recordings carry no
roof tiers in their header (the standard run's recorder writes none): the
city replay builds them at layout 1 (`roof tiers: 324 made solid ... at
layout 1`), the owner's flight at layout 2.

**The desk script** (the window's split on the 6700T, which SSH cannot
draw), at the R2's desk (a desktop session), in PowerShell:

    cd C:\OpenMercs\package\census960
    powershell -NoProfile -ExecutionPolicy Bypass -File census960.ps1 -Exe C:\OpenMercs\fleet-cpu960\fleet-cpu960-r3.exe -Fleet C:\OpenMercs\fleet-cpu960 -Remake C:\OpenMercs\fleet-8b2d6dc8\remake -Cases bet1-cockpit,bet1-chase,net-fre2 -Variants 'base|spikes:MERCS_LIT_SPLIT=14' -Tag cpudesk

Twelve windows of about a minute each (the owner's relief flight in the
cockpit and outside, the FRE2 net client against a loopback server and
three bots), about 15 minutes; leave the desk alone while they fly. The
`spikes` variant prints every frame whose split passes 14 ms with its
parts (the slow frames' own split). Then `r2cpu.sh`'s copy step (or
`tar` the `results\<stamp>-cpudesk` folder back) and `census960.py
--split`. To test the power plan's part in the slow frames, run it again
under High performance (`powercfg /setactive SCHEME_MIN`, `-Tag
cpudeskhp`) and set Balanced back after (`powercfg /setactive
SCHEME_BALANCED`): the owner's choice, a setting of his machine.
