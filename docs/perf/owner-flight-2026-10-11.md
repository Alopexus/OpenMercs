# Headset flights on `early-depth.exe`, 2026-10-11

The owner flew `..\target-integration\early-depth.exe` (code `cf4622b9`: wave
4, N19's shadows, BC7 material maps, the load settle and the relief ground's
early depth test) in his Steam Frame, launched by
`scratch-owner-review/Fly-EarlyDepth.ps1`. The setup is the 6 October flight's
case A: sig2scn1, the remade Catapult, full content, ground detail 20,
SteamVR at 90 Hz and 120%. This is the first item of the
[audit's "Next"](audit-2026-10-11.md#next).

## The owner's words (verbatim)

After case M:

> Ok, I've just concluded the M playtest framerate was solid 90fps most of
> the time, though I did find a few specific triggers for dips as low as
> 45fps, it's the yellow lighting on the ground that flares up when missiles
> collide with the surfaces or mechs explode by the looks of it. everything
> else seems to be alright. GPU frametime at most times (while holding
> 90fps) was 9.5 to 10ms and CPU frametime was about 7ms according to fpsVR,
> the BC7 compression is absolutely fine and I didn't see any gaps or holes
> in the raised ground. I did notice a few late frame 'hitches' early on,
> looking around the cockpit before I got moving, possibly late assets
> loading in or something? unsure on that but there were a few of them early
> on, then seemingly none after the first few minutes. Case L has not been
> flown yet.

After case L:

> Case L complete. Performance was better, though the framerate still
> dipped a bit while LRMs were in-flight it seems. Also, I noticed that
> physically leaning my head to different positions around the cockpit
> seemed to trigger single very long frame time stutters at particular
> thresholds. that might need to be looked into, it seemed to happen when
> leaning in all directions (front, back, left or right). It could be a
> wireless networking defect, but I doubt it as I'm sat right next to the
> router I'm using with the headset on.
> Lastly, I'll note that missile locking in VR doesn't appear to be working
> currently, the active weapon can be the LRMs and the target is under the
> crosshair, but the missile lock never seemingly engages at the moment, I
> think this is a regression as it used to work in VR I'm pretty sure (I
> might be misremembering that).

## The flights

| folder (`scratch-owner-review/`) | case | frames traced |
| --- | --- | ---: |
| `early-depth-m-20261011-233034` | M, the defaults: a close fight, about 70 s | 6,313 |
| `early-depth-m-20261011-233940` | M, about 3 minutes | 15,829 |
| `early-depth-l-20261011-235350` | L, the lighting option off: point lights and glows (`-Lights off`) | 12,744 |

## What the traces say

`vr_trace_report.py --skip 300`, as on 6 October. The traces are beside
each flight; the reports (`reports\`) and the scripts that split them
(`split.py` by effects, `stages.py` by wall-clock stage, `lean.py` and
`lean2.py` against the head) are in
`<lane-scratch>\owner-flight-2026-10-11\`, with findings 2 and 4's
timing and pixel runs under `depth-cull\`.

| | 6 Oct, A | today, M (3 min) | today, M (close fight) | today, L |
| --- | ---: | ---: | ---: | ---: |
| App GPU busy p50 / p95 / p99, ms | 9.28 / 12.05 / 12.95 | 6.72 / 8.15 / 9.02 | 7.28 / 11.21 / 12.47 | 6.41 / 7.69 / 8.49 |
| GPU busy over 9 ms | 57% | 1.1% | 22% | 0.3% |
| Frames whose work exceeded the period | 10.6% | 1.8% | 4.2% | 1.3% |
| World row, mean ms | 5.55 | 3.51 | 3.79 | 3.21 |
| Interior opaque row, mean ms | 2.03 | 2.03 | 2.55 | 2.12 |
| Shadow map row, mean ms | 1.21 | 0.62 | 0.76 | 0.58 |

- **The plan's 9 ms p95 is met in ordinary flight.** fpsVR's 9.5–10 ms adds
  SteamVR's compositor and the wireless stream to the app's GPU time, as on
  6 October.
- **The 45 fps dips are the lighting option on the GPU, plus the effects on
  the CPU.** The lighting option is the point lights and the ground glows
  together: `-Lights off` (`MERCS_LIGHTS=off`) leaves out both, as the
  original's option does. Split by whether the frame drew ground glows or
  particles (`cpu_glows_ms`, `cpu_particles_ms` above 0.05 ms), GPU busy
  p95:

  | | quiet | particles | glows | both |
  | --- | ---: | ---: | ---: | ---: |
  | M, close fight | 9.20 | 8.61 | 12.45 | 10.84 |
  | M, 3 min | 7.63 | 7.26 | 8.96 | 8.76 |
  | L (lights off) | 7.86 | 7.28 | no glows | no glows |

  With the lights on, the world row rises 1.0–1.7 ms on a glow frame. With
  them off, a particle frame costs the GPU no more than a quiet one. What
  is left in L is the CPU: on particle frames the composition's p95 is
  9.5 ms and its p99 10.9 ms against an 11.1 ms period (5.6 and 7.7 on
  quiet frames), with the particles' own phase up to 8 ms in the M fight.

  **Which half, measured on the desktop the next day.** A lever leaves out
  one half (`MERCS_LIGHTS=no-points`, `no-glows`). Full 70 s stereo replays
  of the standard run, whose 20 shots fall between 31 and 58 s, alternated
  twice each on one exe with a warm driver cache; GPU row means over the
  whole run:

  | | world row | interior opaque |
  | --- | ---: | ---: |
  | everything on | 2.553, 2.551 ms | 1.217, 1.219 ms |
  | no glows | 2.512, 2.546 | 1.204, 1.220 |
  | no point lights | 2.429, 2.452 | 1.184, 1.199 |
  | both off | 2.442, 2.435 | 1.197, 1.197 |

  **The GPU's share is the point lights**: about 0.11 ms of the world row
  and 0.03 of the interior's over the run, against about 0.02 for the
  glows, with only one or two lights live at once (the fight in the
  headset had many more). The glows cost the CPU instead: 0.1–0.65 ms a
  frame in the shots' window, worst 1.9 ms, nine support queries each and
  rebuilt for each eye.
- **The early hitches are in the simulation step, not the drawing.** In
  every flight the 20–55 ms frames at 20–40 s spend 11–44 ms between the
  wait's return and the steps' end (`wait_end_ns` to `stepped_ns`; normally
  0.7 ms at p50), with compose and GPU ordinary. They continue less often
  later (47–136 s in L). Most come with the head still. Not yet attributed;
  see below.
- **The relief ground re-chooses its tiles on a 6,400-unit grid.** In L, a
  6–10 ms spike in the composition's `lit` phase falls on every crossing of
  a level-0 tile's edge as the Mech walks (x = −22, −6,422, −12,798, ...),
  head still or not. `relief_ground.rs` `ReliefGround::chosen` relists the
  prefetch and makes the newly chosen tiles on the frame.
- **BC7 and the raised ground are approved in flight** (no visible
  compression, no gaps or holes).

## Open

- **The lean stutters.** Not seen in the client's own record. In L, where
  the owner leaned, the frames that missed their display period are 0–3% at
  every lean from 0 to 22 cm, with no rise toward any distance, and the lean
  never reached the volume's clamp (`lean_clamped` 0 on every frame). A read
  of the code found one threshold on the head's position that does work on
  the frame: past the clamp the comfort fade starts drawing
  (`vr_comfort.rs`), and its first draw builds the VR panel's pipeline,
  which the load's warm-up does not make. That happened once, in the first
  M flight at 15.8 s: a 14.6 ms composition, about 8 ms of it outside every
  timed phase. So the stutters he felt are either outside the client
  (SteamVR, the stream) or invisible to this trace; a still-Mech lean test
  separates the two.
- **The step stalls.** The leading reading is the simulation making relief
  tiles on demand along its long rays (`mercs-sim/src/relief.rs`
  `ensure_relief_along`); it needs its own column in the trace.
- **Missile lock in VR: built, unflown.** The owner fired the LRMs by
  trigger. `step_missile_lock` took "guided" from the selected weapon alone,
  while firing, the jettison and the lock tones take the selected weapon or
  the fire group's cursor, as the original's one cursor (`mech+0xDE0`); a
  fire group selects no weapon, so no lock started. Repaired for both
  rulesets (`3ea571f7`). The owner then asked for a lock for any launcher
  aboard whatever is selected under Enhanced, as later MechWarrior games
  have it: [ADR 0051](../decisions/0051-a-lock-for-any-launcher.md)
  (`626602bf`). Both are in `..\target-integration\lock-any.exe`, flown by
  `scratch-owner-review/Fly-LockAny.ps1`.

## A second flight, 2026-10-12, on `glows-index.exe`

`glows-index.exe` (`71d36374`) adds to `early-depth.exe` the cockpit's depth
drawn first, the relief culled per eye, the missile lock's repair and rule,
the glows built once a frame from the finer support index, and the
interior's per-tile shadow cache. Case M, launched by
`scratch-owner-review/Fly-GlowsIndex.ps1`; folder
`glows-index-m-20261012-043231`, 46,386 frames.

The owner's words (verbatim):

> Ok, flight complete. You can check the logs on that one. we still had
> framerate dips during combat but overall I think it was running a bit
> better? The hud FOV at 55 looks good with horizon mode on.

| | M, 2026-10-11 (3 min) | M, 2026-10-12 |
| --- | ---: | ---: |
| App GPU busy p50 / p95 / p99, ms | 6.72 / 8.15 / 9.02 | 5.79 / 6.99 / 7.58 |
| GPU busy over 9 ms | 1.1% | 9 frames of 46,086 |
| Frames whose work exceeded the period | 1.8% | 2.1% |
| World row, mean ms | 3.51 | 2.46 |
| Glows' CPU, p99 / worst, ms | | 0.13 / 0.96 |
| Particles' CPU, p99 / worst, ms | | 1.62 / 4.92 |

- **The GPU is no longer what drops frames.** On effects frames its busy
  p95 is 6.7–7.8 ms.
- **The combat dips are the CPU**: first the simulation's step stalls,
  12–98 ms between the wait's return and the steps' end on the worst
  frames; then the particles, about 4 ms on the frames missiles fill.
- **The step stalls are the relief built on demand.** With the instrument
  of `5e5a4546`, every step of 5 ms or more on the standard run's replay
  builds relief tiles: 157 in 47 ms on the first step, then 21 to 28
  (8,000 to 12,800 scenery polygons) in 5 to 8 ms every 22 ticks while the
  Mech turns at full throttle and its reticle ray sweeps new ground. The
  headset's 98 ms is the same work over more ground.
- The pauses of 0.8–1.7 s (74–153 periods) fall on frames with no step,
  the mission menu's.

## A third flight, 2026-10-12, on `falloff-lights.exe`, case M

`falloff-lights.exe` (`e9dad278`) adds to `glows-index.exe` the
simulation's relief built ahead on a thread, the particles' one-record
vertex encoding, the recorded-flight lock fix and the falloff behind its
lever. Case M (the box law, the lever off), launched by
`scratch-owner-review/Fly-Falloff.ps1`; folder
`falloff-m-20261012-141245`, 21,495 frames (about 4 min). The folder
`falloff-m-20261012-140852` is a launch that failed in `xrCreateInstance`
(SteamVR not ready) and holds no flight.

The owner's words: "So far I have tried case M ... the hud distance at 10
meters is my preference off the back of that run too." He tried the head
HUD at 0.75, 1, 1.5, 2, 3, 5 and 10 m in flight; the answer is Q14's
(design review notes).

| | M, `glows-index.exe` | M, `falloff-lights.exe` |
| --- | ---: | ---: |
| App GPU busy p50 / p95 / p99, ms | 5.79 / 6.99 / 7.58 | 6.11 / 7.78 / 8.73 |
| GPU busy over 9 ms, after frame 300 | 9 | 90, 87 of them in the first 30 s |
| Frames whose work exceeded the period | 2.1% | 2.3% |
| Steps of 5 ms or more (wait's return to steps' end) | 75, worst 98 ms | 4: two at load, one 55-step catch-up, one 8.3 ms |
| Particles' CPU, p99 / worst, ms | 1.62 / 4.92 | 0.98 / 2.85 |
| Glows' CPU, p99 / worst, ms | 0.13 / 0.96 | 0.12 / 0.45 |
| Combat frames (particles over 0.5 ms): count, missed | 1,138, 50.6% | 977, 37.7% |
| Combat frames: work p50 / p95, ms | 10.83 / 16.77 | 10.16 / 15.17 |
| Quiet frames: missed, work p50 | 5.9%, 8.26 ms | 6.8%, 8.52 ms |

"Missed" is a display time more than 1.5 periods after the last; "work" is
the wait's return to the frame handed back. Both counts leave out frames
with no step (the menu's) and the first 300.

- **The step stalls are gone in flight**, as on the replay.
- **The combat dips remain, smaller, and they are the composition's CPU.**
  In the worst fight (ticks 10,160–10,950, frames 4,500–4,700) 190 of 200
  frames missed, composition averaging 11.1 ms against 6.7 quiet: the
  particles about 1.5–2 ms, the lit and cockpit phases about 0.5–0.8 ms
  each, and the catch-up steps after each miss (405 steps per 100 frames
  against 220). The quiet frame's work already takes 8.5 of the 11.1 ms
  period, so a fight's 2–4 ms more misses it. What would buy headroom: the
  particles batched (one draw, not one a particle), the cull by radius the
  falloff allows (for the lit and cockpit phases' light lists), and the
  composition off the frame thread.
- **The GPU's first 30 s are heavier than the last flight's, and not
  attributed.** The world row there averages 3.42 ms against 2.62, the
  interior 2.58 against 2.10. The paths differ: he walked further west in
  that time (to x 18,500 against 26,000) with his head about 3.5° higher.
  The GPU p99 stays under 9 ms, so it drops no frames; a same-path A/B on
  the stand-in would separate build from path if it matters.
- 971 of the 1,459 missed frames after frame 300 did their work inside the
  period: they are the frame after a late one, or SteamVR's own halving
  (the runtime reported a 22.2 ms period on 1,473 frames).

## Case F, the same day: the falloff on

Folder `falloff-f-20261012-145916`, 10,931 frames (about 2 min), the head
HUD at 10 m throughout. The owner's words (verbatim):

> Ok, I ran case F. The missiles didn't seem to hurt performance while in
> flight, but upon impact with the ground or a mech, the framerate dipped
> substantially. There was a period where we lost multiple frames but I
> believe that was due to wireless issues, not the game.

| | M | F |
| --- | ---: | ---: |
| App GPU busy p50 / p95 / p99, ms | 6.11 / 7.78 / 8.73 | 5.99 / 6.90 / 7.54 |
| GPU busy over 9 ms, all frames | 152 | 12 |
| Frames whose work exceeded the period | 2.3% | 2.4% |
| Combat frames: count, missed | 977, 37.7% | 999, 50.5% |
| Combat frames: work p50 / p95, ms | 10.16 / 15.17 | 10.82 / 15.29 |
| Combat frames: compose, particles, lit, cockpit, ms | 8.40, 0.97, 2.06, 2.65 | 8.61, 1.26, 1.95, 2.56 |
| Combat frames: GPU busy, ms | 6.81 | 6.17 |
| Quiet frames: missed, work p50 | 6.8%, 8.52 ms | 7.9%, 8.50 ms |

- **The falloff costs the GPU nothing in flight**; its busy time is lower
  in F on combat frames and overall (different fights and paths, so not a
  saving either).
- **The impact dips are the composition's CPU, in both cases.** The worst
  in F is AI 2's death (tick 10,572): frames 4,590–4,690, about 1.2 s at
  half rate, composition 10.4–13.0 ms per ten frames against 7.5 before,
  the GPU flat at 5.4–6.1 ms. In it the particles take about 2.2 ms (an
  explosion's, more than a missile's trail), the lit phase rises about
  2 ms and the cockpit and HUD phases 0.5–1 ms each. **Corrected the same
  day:** this record first named the light gate (`light_gate.rs`) as the
  lit phase's rise. Measured (`99a73f17`), the gate gates no draw under
  these settings; the lit phase's spikes are the shadow casters drawing the
  relief ground (the fourth flight, below). The combat miss rates of M and F differ by the fights: the
  work p50 sits within 0.3–1 ms of the period in both, so a small change
  in the fight flips many frames.
- **The wireless loss is not in this trace.** The longest wait for the
  runtime is 15.1 ms anywhere in the flight, and every 5 s with many misses
  has the client's own work over the period. Frames lost on the link after
  the compositor are invisible to the client, which fits the owner's reading.
- The steps of 5–6 ms at frames 7,700–7,774 are 4–5 catch-up steps after
  missed frames, not relief; frame 4,591's 29.8 ms is 64 steps after a gap.

## A fourth flight, 2026-10-12, on `falloff-default.exe`, recorded

`falloff-default.exe` (`142b939f`): the falloff as Enhanced's default, the
head HUD at 10 m, and the particles in runs with the pass's vertex memory
kept. Launched by `scratch-owner-review/Fly-FalloffDefault.ps1`, the first
flight recorded (`-RecordFlights`); folder
`falloff-default-20261012-170539`, 10,229 frames, 133 s recorded, two AI
Mechs killed (ticks 4,103 and 15,995). The owner: "the flight is complete.
That should be full of useful data."

| | M | F | this flight |
| --- | ---: | ---: | ---: |
| App GPU busy p50 / p95 / p99, ms | 6.11 / 7.78 / 8.73 | 5.99 / 6.90 / 7.54 | 6.11 / 7.54 / 8.51 |
| Particles' CPU, p99 / worst, ms | 0.98 / 2.85 | 2.23 / 2.97 | 0.70 / 1.15 |
| Combat frames: count, missed | 977, 37.7% | 999, 50.5% | 500, 59.8% |
| Combat frames: work p50, ms; lit, cockpit, HUD | 10.16; 2.06, 2.65, 2.04 | 10.82; 1.95, 2.56, 2.17 | 11.67; 2.46, 2.84, 2.22 |
| Quiet frames: missed, work p50 | 6.8%, 8.52 ms | 7.9%, 8.50 ms | 18.9%, 9.33 ms |
| Runtime's period doubled (SteamVR) | 7% | 12% | 20% |

- **The particles' cost fell as measured** (worst 1.15 ms against 2.85–2.97).
- **Every quiet phase is 10–20% slower than in M and F**, the lit phase
  1.95 against 1.64 ms and the cockpit 2.46 against 2.2, and SteamVR
  halved the rate on 20% of frames against 7–12%; the owner had updated the
  Steam Frame's software since F. **Not attributed**: the paths differ, and
  a build before the particles cannot replay a recording of this version.
  The next flight on the same machine state tells.
- **The lit phase spikes to 7–10 ms on single frames.** Replayed on the
  stand-in at 2364x2364 an eye (all 132 checkpoints matched) under the lit
  phase's split (`MERCS_LIT_SPLIT`, `a41f9856`) and the shadow profile: the
  spikes are the modern shadows' casters, 3–7 ms on 52 of the 56 frames
  past 4 ms, 1.1 ms a frame on average once the Mech walks; within them the
  relief ground, 0.8 ms a frame. The point lights' gather is 0.002 ms.
- **The cause, fixed** (`0cee18b7`): the relief ground chose its tiles
  again every frame the camera rose or fell (its key kept the eye's height,
  which the choice does not read), and made the tiles ahead within a 1 ms
  budget read only between tiles; the casters draw the ground first, so
  they were charged. Now chosen by the 16 m square, the tiles ahead made on
  a thread. Replayed: the casters 0.46–0.50 ms a frame, frames past 4 ms
  56 to 24, no frame making its own tiles; the self-test's frames
  pixel-identical. Left: 1–2 ms about once a second as a new square
  uploads 17–36 tiles (about half only restitched), and 1.4 ms on entering
  another 64 m tile, listing the tiles ahead.
- Not yet looked into: the cockpit (2.84 ms on combat frames) and HUD
  (2.22) phases, the next largest after lit.

## A fifth flight, 2026-10-12, on `ground-thread.exe`, recorded

`ground-thread.exe` (`0cee18b7`): the fourth flight's build plus the relief
ground's tiles chosen by the 16 m square and the tiles ahead made on a
thread. `scratch-owner-review/Fly-GroundThread.ps1`; folder
`ground-thread-20261012-184753`, 7,147 frames, 84 s recorded, two AI Mechs
killed (ticks 3,061 and 12,987).

| | M | F | fourth | fifth |
| --- | ---: | ---: | ---: | ---: |
| Combat frames: count, missed | 977, 37.7% | 999, 50.5% | 500, 59.8% | 393, 34.9% |
| Combat frames: work p50 / p95, ms | 10.16 / 15.17 | 10.82 / 15.29 | 11.67 / 15.29 | 10.36 / 13.40 |
| Combat frames: lit, cockpit, HUD, ms | 2.06, 2.65, 2.04 | 1.95, 2.56, 2.17 | 2.46, 2.84, 2.22 | 1.66, 2.70, 2.16 |
| Quiet frames: missed, work p50 | 6.8%, 8.52 ms | 7.9%, 8.50 ms | 18.9%, 9.33 ms | 7.7%, 8.50 ms |
| Quiet frames: lit, ms | 1.64 | 1.64 | 1.95 | 1.35 |
| Runtime's period doubled (SteamVR) | 7% | 12% | 20% | 9% |

- **The fewest missed combat frames of the five flights**, and the worst
  combat frames 2 ms shorter (p95 13.40 against 15.2–15.3). The lit phase
  is below every earlier flight's, quiet and in combat.
- **The fourth flight's slow quiet frames were not the build.** This build
  holds everything the fourth did, and its quiet frames are M's and F's
  again (8.50 ms) with the lit phase lower still; SteamVR halved the rate
  on 9% of frames against the fourth's 20%.
- **The cockpit phase is now what drops frames**: of the frames missed past
  the first 300, 38 for the cockpit's composition against 8 for the lit
  and 8 for the HUD (411 more did their work within the period: the frame
  after a late one, or SteamVR's halving).
- 185 of the 193 frames whose GPU was busy past 9 ms fall in the first
  10 s, while the world settles after the load.

## A sixth flight, 2026-10-12, on `radar-map.exe`, recorded

`radar-map.exe` (`d3642cd5`): the fifth flight's build plus a held ground
tile restitched in place and the dash radar's contours drawn once into a
map. Folder `radar-map-20261012-220211`, 78 s recorded, two AI Mechs
killed. The owner: "The result was good. However while I was jumpjetting
through the air on my way to blast the Uller, we had a few large frame
stutters which were abnormal, otherwise the results seemed much better
during the firefight and the map looked great."

| | fifth | sixth |
| --- | ---: | ---: |
| Combat frames: missed, work p50 / p95 ms | 34.9%, 10.36 / 13.40 | 15.1%, 9.40 / 11.79 |
| Combat frames: lit, cockpit, HUD ms | 1.66, 2.70, 2.16 | 1.60, 1.97, 2.14 |
| Quiet frames: missed, work p50 ms | 7.7%, 8.50 | 3.7%, 7.76 |

- **The best of the six**: combat misses less than half the fifth's, the
  cockpit phase 0.7 ms lighter as the radar's map measured.
- **The stutters are real and outside the game's frame.** Airborne from
  29.5 s to 49 s, up to about 62 m and 36 m/s, three gaps of 565, 275 and
  336 ms (35.0, 36.1 and 37.6 s) fell between one frame handed back and the
  next one's wait, where the trace times nothing; the frames either side
  were ordinary (17-24 ms catching up 52-64 steps). The same fight replayed
  on the stand-in (`frame-gaps` driver, all checkpoints matched) had no gap
  over 30 ms, so it is not the frame's own work, the relief, the shadows or
  the radar's maps (two drawn in both). The controllers' sync and rumble run
  inside the traced frame. What sits in the gap: the window's events and the
  loop's other work, and the runtime's event pump (`xrPollEvent`), which
  runs before the wait's timestamp. `285cc46d` says on the log which, past
  20 ms; it caught the stand-in's own eye shots at frame 90 (497 ms) as the
  control. The next flight on it tells.
