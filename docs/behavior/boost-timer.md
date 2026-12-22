# The shared boost timer

Status: **the shared field, its sole update function, the drain/recovery
selector, the sentinels and the diagnostic path are confirmed; the apparent
non-recovery of jump fuel is resolved by measurement — recovery runs, and integer
truncation discards 96 percent of it at one frame rate and only 39 percent at
another, with the truncation model predicting both to within one percent**

## MASC does not use it (2026-12-23)

**The charge is the jump jets' alone.** Everything below about the field, its update, its sentinels and its recovery
stands; every sentence that gives a share of it to MASC does not. The control byte `+0x1D` that selects the drain is
the jets' own key (`jumpjet_enabled` in `INPUTW.MAP`), and MASC, a toggle
kept in a word of the module, `[0x100AD350]`, never reads or writes `0xDF4`. A Mech with both spends nothing of its
jets on MASC. See [MASC](masc-timing.md).

## Why this document exists

Two accepted specifications described what they called different timers:
[MASC timing](masc-timing.md) and the jump-jet fuel section of
[articulated controls and jump jets](articulated-controls-and-jump-jets.md).
Both reported a capacity of 1,810 ticks, both reported recovery by integer
`delta / 4`, and both referred to a level or rating of 3.

They are **one field with one update function**. This document owns the shared
mechanism; the two documents above keep the parts that genuinely differ.

~~A reimplementation that builds two independent timers gives a jump-capable Mech a
free MASC charge, and a MASC-equipped Mech free jump fuel. That is the practical
reason this reconciliation matters.~~ There is one timer, and it is the jets': MASC
has none (above).

## Source identity

- Simulation module: `mercsw.dll`
- SHA-256:
  `0E3D7CCCB004EB7DC9FF8F6E9935AE1A9A71DEE3A69E52DBFD1CF42543662376`
- Mech construction: preferred address `0x1002F9E0`
- Sole drain/recovery update: preferred address `0x1003A449`
- Threshold-crossing helper: preferred address `0x10032ADC`
- Sentinel writer: preferred address `0x10036AA9`
- Evidence type: `static`

## The field

| Object offset | Type | Meaning |
| ---: | --- | --- |
| `0xDF4` | `i32` | boost charge in ticks, or a sentinel |
| `0xDF8` | `i32` | level/rating; the diagnostic path writes `3` |
| `0xE20` | `f32` | derived acceleration |

Mech construction writes `0xDF4` in exactly three ways, and this table is
complete for that function:

| Authored condition | `0xDF4` | Meaning |
| --- | ---: | --- |
| rating zero | `-2` | non-operational sentinel |
| rating negative | `-1` | non-operational sentinel |
| rating positive | `1810` | full charge |

The two negative values are **distinct** non-operational sentinels and are not
interchangeable: the diagnostic path below tests for `-2` specifically.

### Search boundary for the "one field" claim

An operand scan for the immediate `0xDF4` across the module finds writes in only
three functions: construction, the update at `0x1003A449`, and a sentinel writer
at `0x10036AA9` that stores `-2`. Every other site reads. **`0x1003A449` is
therefore the only function that drains or recovers the charge.**

That scan would not catch an access through a register-computed offset. No such
access is expected for a fixed structure field, but the boundary is stated
rather than assumed.

## The update

Evaluated once per Mech update, in this order:

```text
if charge < 0:
    do nothing                        # both sentinels fall out here
else if control_byte != 0 and mode == 2:
    if not (diagnostic_global != 0 and player_flag != 0):
        charge -= frame_delta_ticks
    if charge <= 0:
        charge = 0
else:
    if charge < 1810:
        charge += frame_delta_ticks / 4       # may overshoot 1810
    else:
        charge = 1810                         # snapped back on the next update
```

where:

- `control_byte` is the byte at `+0x1D` of the record reached through the
  object's class pointer at `+0x4C`;
- `mode` is the `i32` at object offset `0xDD4`;
- `frame_delta_ticks` is the shared clock delta at `0x100A6644`;
- `diagnostic_global` is `0x100AD344`;
- the division is a signed shift with the usual bias, so for positive deltas it
  is integer `delta / 4`.

Three details are easy to get wrong.

**The drain and the recovery are mutually exclusive arms of one selector**, not
two independent rules. Whether a Mech drains or recovers on a given update
depends entirely on `control_byte` and `mode`.

**Recovery is not a `min`.** The guard `charge < 1810` is tested *before* the
addition, so the result can exceed 1,810 by up to `frame_delta / 4 - 1`; the
following update takes the other arm and snaps it back to exactly 1,810.
[MASC](masc-timing.md) once described this as `min(1810, charge + delta/4)`,
which is not what the original computes, and that statement is corrected there.
[Articulated controls and jump jets](articulated-controls-and-jump-jets.md)
already described the two-update behaviour correctly, which is corroboration
from a second reading of the same code.

**Only the drain arm clamps to zero**, and it clamps on `charge <= 0`, not
`< 0`.

## The diagnostic path

Before the selector, one branch fires when the charge holds the `-2` sentinel and
a byte in the same class record is nonzero:

```text
charge       = 1810
level        = 3
acceleration = 3.0 * gravity_magnitude
```

The multiplier is the compiled `f32` `3.0` at `0x10087F30`, and the gravity
operand is the **per-map gravity global at `0x10090148`**, not a constant. This
settles a caution recorded in
[articulated controls and jump jets](articulated-controls-and-jump-jets.md): the
`0.0296` that document spelled inline in this expression is the same authored
per-map quantity described in
[BWD environment and planet records](../formats/bwd-environment-records.md), and
it is exactly `0.0296` only on the 21 of 68 maps whose multiplier is one.

A second diagnostic, gated on `0x100AD344`, suppresses the drain for the player.
Both are compiled into the shipped build.

## Timing

At the confirmed 5,494-microsecond tick period:

```text
full charge          = 1810 * 5494 us =  9.94414 s
ideal empty-to-full  = 1810 * 4 * 5494 us = 39.77656 s
threshold crossing   =  452 * 5494 us =  2.483288 s
```

Recovery is described as *ideal* because truncation happens on every update
rather than after accumulating fractional quarter-ticks, so many small deltas
recover less than one large delta of the same total. Classic mode must keep the
update-boundary effect.

The 452-tick downward crossing is detected for the player-controlled object by
`0x10032ADC`, which emits an effect call. It reads the same `0xDF4`.

## Resolved: recovery runs, and integer truncation annihilates it

The open item below is **settled by measurement**, and the answer was not one of
the three causes it proposed. Recovery is reachable, the arm executes thousands
of times per mission, and the charge does rise. It rises so little that it is
invisible in play.

Evidence type `dynamic`, confidence `confirmed`. Source: the first instrumented
reference capture, 10,626 samples over 203 mission seconds on the Windows 98
reference machine, decoded by `tools/telemetry-shim/decode.py`.

### The asymmetry

The two arms treat the frame delta differently, and only one of them truncates:

```text
drain:     charge -= frame_delta            # whole delta
recovery:  charge += frame_delta / 4        # integer, truncating
```

For any frame delta below four, `frame_delta / 4` is **zero**. The drain has no
such floor.

### Measured

| Observation | Value |
| --- | ---: |
| Frames sampled in the recovery arm below full charge | 3,827 |
| Frame delta of 1, 2 or 3 among them | 3,741 (97.8%) |
| Frame delta of 4 or more | 86 (2.2%) |
| Recovery predicted by `sum(delta / 4)` | **86 units** |
| Recovery nominal, were there no truncation | 2,182 units |
| **Fraction of nominal actually recovered** | **3.9%** |

Observed rises numbered 85 against a prediction of 86, with per-rise gains of
one unit in 76 cases. The frame-delta distribution over the whole capture was 1
in 1,893 frames, 2 in 4,204, 3 in 4,280 and 4 or more in only 232.

At full charge that is 1,810 units drained in under ten seconds and returned at
roughly four percent of the documented rate — which is indistinguishable, in
play, from never returning at all.

### The consequence, which is larger than one Mech system

**This behaviour is frame-rate dependent, and nothing about it is specific to
this release.** The same arithmetic on a machine slow enough to produce frame
deltas of four or more recovers normally. A faster machine truncates the
recovery away while leaving the drain untouched.

That is a complete explanation for the project owner's report that other
MechWarrior 2 and Mercenaries releases refill jump fuel and this one does not,
**without requiring any code difference between them.** It predicts that the
same build, run slowly enough, refills its jump fuel.

### The prediction was tested, and it holds

Evidence type `dynamic`, confidence **`confirmed`**. The test did not need a
throttled processor. **Changing the renderer was enough**, and it is a cleaner
experiment: the CPU, the clock, the simulation and the chassis are all identical,
and only the frame rate moves.

The engine binds one of three renderer plugins dynamically. The first three
captures ran under `dx5draw.dll`; a fourth ran the same chassis and map under
`zglide.dll`, which on the reference machine renders substantially slower and
therefore yields larger frame deltas.

| | DirectDraw | Glide |
| --- | ---: | ---: |
| Mean frame delta | ≈ 2.0 | **3.63** |
| Frames with delta ≥ 4 | 2.2% | **55.7%** |
| Recovery predicted by `sum(delta // 4)` | 86 units | **1,901 units** |
| Recovery observed | 85 units | **1,881 units** |
| **Observed ÷ predicted** | **0.988** | **0.989** |
| Recovered fraction of nominal | **3.9%** | **61.3%** |

The two right-hand columns are the result. The recovered fraction moves by a
factor of **sixteen** between renderers, and in both cases the truncating
integer divide predicts the observed recovery to **within about one percent**.
The same arithmetic law holds across the whole range, which is what distinguishes
a confirmed mechanism from a fitted coincidence.

Recovery is therefore **not broken in this release**. It is a frame-rate
artefact of `delta / 4` truncation, and the release-to-release difference needs
no code difference to explain it.

**A caution worth carrying beyond this subsystem: the renderer changes
simulation-visible behaviour.** Nothing in the render path touches the boost
charge, but it sets the frame rate, and every quantity computed by a *nonlinear*
function of the frame delta inherits that. Quantities accumulated as linear sums
of the delta — heat, weapon cadence, boost drain, gravity — are unaffected.
Captures taken under different renderers are comparable on those and not on
this one.

The frame-delta figures above were summed over **reconstructed frames, not over
records**. The instrument logs on change, so frames whose delta repeated the
previous one are absent — 28.4% of them in the Glide capture. Summing `delta / 4`
over records alone understates the prediction by about a quarter and makes a
correct model look wrong by that margin.

### What a reimplementation must do

Classic mode must reproduce the truncation, because it is the shipped behaviour
and because a Classic run at a modern frame rate that quietly refilled would
diverge from every recorded reference. Enhanced mode should carry the remainder
between updates rather than discarding it, which restores the documented
`delta / 4` rate at any frame rate without changing the rate itself.

The project owner's position — that a divergence which is an artefact rather
than a design choice is a defect to fix — is well supported here. This is not a
gameplay decision anyone made. It is an integer division interacting with a
frame rate nobody anticipated.

## Superseded: the original open item

> **Nothing below is an open question, and no capture should be flown for it.**
> The three readings here were proposed *before* the measurement above, and the
> measurement's answer was not one of the three — it was the truncating divide.
> [ADR 0007](../decisions/0007-classic-numerical-behaviour.md) decided what
> Classic does about it. The section is kept because the readings were reasonable
> and because reading 1's failure is a useful lesson about the operand-scan
> boundary, not because anything here is waiting.
>
> A later session promoted this section's discriminator back onto the task list
> as a live item. It was not one. If you are here from a task list, that entry is
> stale; see project notes.

The project owner reports, from play, that **in the Titanium edition jump-jet
fuel spent during a mission is not regained, while in other MechWarrior 2 and
Mercenaries releases it refills gradually when the jets are idle.**

Evidence type `observation`, confidence `probable`. It is admissible here for the
same reason operator identification of rendered models is admissible in
model identification: it
answers a question static analysis has not reached, and it is recorded as a
report rather than as a traced fact.

It matters because the recovery arm above is plainly present in this build. The
static reading and the observation therefore disagree, and one of them is
incomplete. The candidates, in order of how cheaply they can be discriminated:

1. ~~**`mode` at `0xDD4` is not `2` for jump-capable Mechs**, so they always take
   the recovery arm.~~ **Falsified statically, and no capture is needed for it.**
   `0xDD4` is a lifecycle state the control update steps through on a timer: the
   spawn path writes `0` at `0x10038271`, mode 0's case seeds `+0xDBC` to
   `now + 0x43E + rand(0x16A)` and writes `1`, and mode 1's case waits for that
   timer and writes `2` at `0x1003B56C`. At 181 ticks a second every actor
   reaches `2` **six to eight seconds after it spawns**, jump-capable or not.

   The reading was a reasonable one and this document's own weak point — the
   operand-scan boundary — is exactly where it failed: the writes are in the
   control update's eight-way dispatch at `0x1003B41E`, not near the boost code.
   It is also why `0xDD4` acquired the name *boost mode* here and in the
   telemetry shim: `0x1003AB0E` gates the charge drain on `mode == 2`, so from
   the outside the field looks like a boost state. It is not one. See
   project notes.
2. **`control_byte` latches rather than tracking current input**, so a Mech that
   has thrust once never returns to the recovery arm for the rest of the
   mission. This would match the observation exactly and would be the kind of
   single-line regression that distinguishes one release from its siblings.
3. Recovery runs but is cancelled by another writer not found by the operand
   scan.

**The discriminator is cheap and does not need a decompiler**, and it is now a
two-way rather than a three-way. Log `0xDF4`, `0xDD4` and the control byte for
the player Mech across one mission with jump jets. Reading 2 predicts the control
byte stays nonzero after the first thrust; reading 3 predicts the charge falls
while both inputs sit in the recovery arm. Reading 1 is closed, and `0xDD4`
should now be logged as a **check** rather than as a candidate: it should read
`0` for the first six to eight seconds and `2` thereafter, and anything else
means the state machine above is misread.

Until it is settled, **do not encode either behaviour as Classic.** The
specification records the arms and the selector, which are confirmed, and leaves
which arm shipped Mechs actually take as the open question.

## Reimplementation

Store the charge as integer ticks in one field per actor, with the two distinct
negative sentinels preserved. Perform the division once per legacy-style update,
keep the pre-check overshoot, and keep the zero clamp on the drain arm only.
Test deltas of 1, 3 and 4, a multi-update sequence against one equivalent large
update, both sentinels, and the exact 452-tick crossing.

**The non-recovery behaviour is a strong Enhanced-mode candidate.** The project
owner's position is that a divergence unique to this release, against every
sibling release, is a defect to fix rather than parity to preserve. That is
consistent with the Classic/Enhanced split this project already requires: record
the shipped behaviour once it is established, reproduce it under Classic, and
let Enhanced restore gradual recovery. Neither mode should be chosen silently.

## The gravity chain, confirmed end to end

Recorded here rather than only in the environment specification because the jump
expressions in this subsystem consume the same quantity.

A capture on a map whose planet record authors a **0.8** multiplier logged the
runtime gravity global at `0.02367964`, and free fall on that map measured the
acceleration actually applied to the player Mech at `0.02367973` per tick over
257 unthrusted descent samples — **a ratio of 1.0000**.

That closes the whole chain in one measurement: an authored `16.16` value of
52,428 in the planet record, multiplied by the compiled `0.0296`, reaching the
runtime global, and appearing as the observed vertical acceleration. Evidence
type `dynamic`, confidence `confirmed`.

It also demonstrates why the multiplier could not be read from a capture header.
The header samples gravity at process attach, before any mission loads, and
reported `1.000` — the compiled default — on a map that actually authors `0.8`.
Only per-record sampling distinguishes them.

## Related specifications

- [MASC](masc-timing.md), which does not use it
- [Articulated controls and jump jets](articulated-controls-and-jump-jets.md)
- [Legacy simulation clock](simulation-clock.md)
- [Primary Mech movement](mech-movement.md)
- [BWD environment and planet records](../formats/bwd-environment-records.md)
