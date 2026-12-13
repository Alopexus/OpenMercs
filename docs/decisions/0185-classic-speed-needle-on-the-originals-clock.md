# ADR 0185: Classic's speed needle, from the lever, on the original's clock

- Status: **Accepted**, 2026-11-09 (round fifteen's classic-lever): **the
  recovered HUD, wherever it is drawn**; drawn, no `RULE`. The owner, after flying round
  fourteen's build, asked whether the gauge should read the lever with the
  original's easing: "Yes, from the lever, as the original." His word covers
  Classic.
- The facts: `docs/behavior/hud.md`, *The speed and jets gauges*.

## Context

The recovered HUD's speed gauge (`0x10029B8A`–`0x10029C90`) draws the
pilot command block's throttle `[[mech+0x4C]+8]` (the player's
`0x100A7AF0`, which the throttle keys write) as a share of the gauge's
height, halved and turned down in reverse by the block's `+0x30`, and
eases the length by half its gap each draw (`0x100256B5`, a shift of 1
on 16.16 integers). Round fourteen (classic-throttle) made the needle the
throttle, but read the drive ramp's current: the lever times the legs'
impairment, approached by 1/45 of the gap a tick. So the needle took about
1.2 s to fill after a step to full, and stopped at two fifths or a fifth of
the box at full throttle on impaired legs. The original's needle reaches
the lever in a few draws and ignores the legs.

Two things had to be decided: where the lever comes from, since the
simulation keeps no copy of it, and how fast to ease, since the original's
ease is per draw and this client draws at its own rate.

## Decision

**The lever is the input the last step took.** `HudState` gains
`speed_needle` (`mercs_render::hud::SpeedNeedle`: the lever, the reverse
byte, the eased share and which way it last moved), read by the recovered
gauge alone. `mercs_app::hud::speed_needle_lever` builds it from the
actions the step took (the session's, a replay's in a replay; a net game's
pilot's own, since its copy is never stepped), through the controller's
clamp, with the autopilot's latched `throttle_set` write in their place
while it stands (`ThrottleLatch`), as `step_autopilot` substitutes it.
`HudState::throttle` keeps the drive ramp's value for every other reader:
the Enhanced HUD's speed bar shows the speed by design, and the cockpit's
instruments and the minimum HUD are unchanged. Nothing in the simulation
changes.

**The ease halves the gap every 2.5 ticks of simulation time**
(`hud_original::NEEDLE_HALF_GAP_TICKS`), however many draws those ticks
are spread over: `1 − 0.5^(ticks / 2.5)` of the gap is closed at each HUD
build, by the ticks since the last. 2.5 ticks is the original's spacing of
draws as measured: the owner's four reference captures run 2.28 to 2.73
ticks a frame (`[0x100A6644]`; memory note *a threshold is per update*).
The original's rounding is kept: a needle rising to its lever stops one row
short, one falling to it lands exactly, and the reverse byte (not the
length's sign) picks the branch, so the needle vanishes while it eases
across the zero. `Client` keeps the ease (`NeedleEase`) in a cell, moved
by `hud_original()`; a second build on the same tick does not move it.

## Why this rate

- **Per draw at this client's rate** would make the gauge's speed a
  property of the monitor: at 60 Hz the half-gap would take 16.7 ms, at
  144 Hz 7 ms, against the original's 13.7 ms. ADR 0007 does not reproduce
  frame-rate artefacts, and the needle is a reading the owner remembers.
- **Per tick** (a shift every tick) would settle in 7 ticks, 38 ms, two and
  a half times quicker than the original ever drew it.
- **Per 2.5 ticks as a time constant** keeps the original's settling time
  at any frame rate, and at one build every 2.5 ticks reproduces its
  16.16 rows draw for draw (`hud_original`'s test
  `the_speed_needle_eases_half_its_gap_every_two_and_a_half_ticks`). The
  measured range moves it little: at 2.28 and 2.73 ticks a draw the
  settling below changes by under 10%.

## Measured

On a gauge 102 rows high (1920x1080), by the unit test against the
original's arithmetic simulated at 2.5 ticks a draw: closed to full reaches
the top row in **17 ticks, 93 ms** (six frames at 60 Hz, 100 ms; the
original 7 draws, 17.5 ticks, 96 ms); full to half settles in **15 ticks,
82 ms** (the original 6 draws, 82 ms). Round fourteen's ramp took about
1.2 s to fill. The self-test stills (*Evidence* below) show the same in
the client.

## Evidence

`<lane-scratch>\classic-lever\` (scratch, not committed):
`classic-gauge-before-after.png`, Classic's speed gauge through the first
frames of a full, a half and a full reverse throttle held from a standing
start on the Catapult on `bet1scn1` (stills at 0.05 s to 4.5 s, the needle's
rows measured under each), with the runs' logs in `stills\`, each still's
needle printed with its tick. On the first frame the HUD shows (tick 9), a
full lever's needle covers 95 of 103 rows, the ramp's 20; it reaches the top
by tick 24, the ramp's after about a second. A full reverse now reaches the
row over the floor. The Enhanced HUD's stills are the same to the pixel
before and after, and so is the world in Classic's (the simulation is
untouched).

## Not carried

- The autopilot's avoidance pass writes the lever for its own update,
  inside the step; the needle does not show those writes.
- A lever moved within one row's worth (an analogue stick's wobble) may
  turn a risen needle into a fallen one and draw one row more than the
  original, whose rows are decided in whole pixels.
