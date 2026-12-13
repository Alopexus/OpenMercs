# ADR 0164: A stop's tick off the ground is no leap

- Status: **Built**, 2026-11-06, by the fleet's `net-feet` lane (round
  nine). Drawing only, Enhanced's planted walk only: no `RULE` version,
  nothing the simulation reads, no wire change (protocol 22), no new
  crate. Classic draws the recovered cycle, which never reads the support,
  and is unchanged.
- Related: [ADR 0114](0114-the-windowed-client-joins-a-match.md) (the
  player's own Mech in a net game is the prediction's), the planted walk
  (design plan, round four's leap: `Tuning::leap`), the
  walk-off rule (`mercs-sim/src/walk_off.rs`, `RULE` 32), and the memory
  notes `instrument-before-fixing` and `diagnostic-and-flight-differ`.

## Context

The owner's report (`FLIGHT_CHECKLIST_8.md`, his list's item 5): in a net
game, about three seconds after his Mech came to a stop, its feet shook,
the footstep played every frame and dust kicked up for about half a
second, then the feet settled.

## What was measured

**The instrument.** `MERCS_OWN_WALK_TRACE=1` (`feet_trace::own`, kept):
a line every presented frame for the player's own walk (where the Mech
stands, its velocity, the simulation's support and throttle; what the walk
was fed and raised: its plants, its feet down, settled, in the air,
skating) and in a net game the prediction's pose and counts; and a line
for every footstep, with its source (the walk's plants or the recovered
cycle's keys).

**The reproduction.** A loopback server on this PC (127.0.0.1) on FRE2,
three bots, the windowed client with the launcher's own environment
(`Fly-Fleet.ps1 -Net -Map FRE2 -DryRun`), flying a scripted flight. Three
straight walk-and-stop flights showed nothing. A flight of six phases (a
walk, a run, a walk while turning, the keys' throttle up and down, a
reverse, a run cut at once), the Mech turned to 46 degrees in the third,
showed four bursts, each 3 to 4.5 s after a stop: 39 footstep events (68
footsteps, both feet at once) in the four standing windows. The
prediction agreed with the server on 2,927 states of 2,927, no
correction: the server's Mech did the same.

**The cause, in the simulation** (a scratch test stepping the same
sandbox the predictor steps, through the same flight: 26 ticks
unsupported in four bursts, one tick each). As a stop's crawl dies away
the Mech creeps on at under a thousandth of a unit a tick. On a slope the
snap to the ground then leaves its feet one rounding of their height
above it (0.00098 at a height of 8,354, an `f32`'s step there), and the
walk-off rule (`walk_off::walked_off`: the feet above the ground under
the step against the step's travel, 45 degrees) reads that against a
travel that has fallen just below it (0.00097): a walk-off. The Mech is
unsupported for one tick, lands on the next (shifted 0.2 units, 2 mm, as
it lands), and does it again every few ticks until the crawl stops,
about half a second. The same under Classic's rules.

**What the walk made of it.** The client told the player's walk the
simulation's support as it stood: unsupported, the walk drew the Mech in
the air (the leap, `Tuning::leap`); supported again, it landed, setting
both feet down: two plants, which are the footsteps, and two footholds,
which are the dust; the legs drawn in the air between. Every few frames
for half a second.

## Decision

**The walk is told a Mech stands on its ground** when the simulation
says it is supported, or when it is within `STANDING_UNITS` (one unit, a
centimetre) of the ground under it with its jets not firing
(`walk_supported` in `main.rs`, `Client::step_mech_gaits`). A net game's
puppet keeps its own rule (its height, 20 units: the wire carries no
support). A real walk-off clears a centimetre in its first tick; a jump
fires its jets; a fall from a height is far above it.

It is the walk's reading of the support that changed, not the
simulation: the one-tick losses still happen, and play is as it was. The
walk-off rule's reading of a rounding is a question for the owner (below).

## Single player

The same in single player: both halves are shared (the simulation's step,
and the walk's feed of the player and of every AI Mech, which reads the
simulation's support there too). Not seen in a single-player flight of
eight stops at eight headings on `bet1scn1`: no tick off the ground there
(FRE2 cannot be flown in single player). The fix applies wherever the
walk runs. The 11 replays and the soak are the simulation's and do not
move: `lane-sp-check.sh` at `74351ec8`, 11 of 11 replays matched every
checkpoint, the soak's fingerprint `0x59a0704d2ca632d2` unchanged.

## Evidence

Logs in `<lane-scratch>\net-feet\` (`before-e4`, `after-e4`,
`before-c4`, `after-c4`, `scratch2.log`, `scratch-classic.log`):

| Run (FRE2, three bots, the phases flight) | Footstep events standing (footsteps) | Walking | Frames the simulation unsupported | Frames the walk told unsupported | In the air |
| --- | --- | --- | --- | --- | --- |
| Enhanced, before | 39 (68) | 53 | 40 | 40 | 145 |
| Enhanced, after | 0 (0) | 50 | 41 | 0 | 0 |

(Of about 14,350 frames each; "walking" counts the footstep events
outside the four standing windows, one foot each before and after.)

Classic, before and after: footsteps from the recovered cycle's keys
only, every one while walking (36 and 34 events; none standing), no
dust (the atmospherics are Enhanced's).

The test `mech_gait::tests::a_stops_tick_off_the_ground_sets_no_foot_down`
(archive): the player's Commando standing on `bet1scn1`, a frame in four
told the simulation's tick off the ground. Before the fix (the rule put
back for the run) it failed: 40 frames of 40 drawn in the air. After: no
foot set down, no frame in the air, and the control (lifted 2 m,
unsupported) drawn in the air. And
`a_walk_stands_within_a_centimetre_of_its_ground_off_the_jets` for the
rule itself.

## The question left (in `notes\questions.md`)

The walk-off rule reading a rounding of the height as a walk-off is the
simulation's, both presets, in single player too. Its effect on play is
a 2 mm shift a tick; it changes nothing seen now. Leave it, or make the
test ignore the height's rounding (a new `RULE`: it would move the
flights where a Mech crawls to a stop on a slope), Enhanced only or
Classic too? The lane recommends leaving it.
