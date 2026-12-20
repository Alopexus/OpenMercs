# ADR 0311: A trigger pull holds the laser's point

- Status: **built, unflown** (2026-12-20). The VR shell's lasers only. No `RULE`, no protocol (31), save,
  design-file or recording change. A mouse, a touch, a gamepad and a VR flight are untouched.
- Related: `docs/vr-controllers.md`, *In the VR shell (2026-12-20)* and *A laser click lands the first time
  (2026-12-20)*; ADR 0301 (a trigger never jumps a panel); `vr_shell/pull.rs`, `vr_shell/pull_model.rs`.

## Context

The owner, 20 December: "pressing on buttons in VR with the laser pointers can still require a few trigger pulls
to do successfully, this may be due to the slight wobble of the direction of the pointers as they're being
triggered."

**What existed.** Since 1.0 the trigger pressed at 0.65 of its travel and released at 0.35 (hysteresis), re-armed
only below 0.35, with a 1.25-point dead band on the resting point. On 14 December (`TRIGGER_SLOP`) the point was
held at the press point while the aim stayed within 16 points of it; beyond that the gesture became a drag.

**The measurement** (`pull_model`, no headset: the shell's own `Pointers::update` driven frame by frame at 90 Hz by a
modelled hand whose aim dips with the trigger's travel and trembles, the events run through the toolkit on the
modelled clock). One degree of the hand's pitch is 15.9 points on the panel (1920 x 1080 points, one a pixel, 1.45 m
from the eye, the hand 0.35 m ahead and 0.3 m below). The toolkit clicks when the release is at most 6 points
from the press and within 0.8 s. A steady pull (0.12 s down, 0.10 s held, 0.12 s up) is 20 frames from press to
release. The trigger never chattered: a finger trembling 0.05 about either threshold gave one press and one release.
The other hand on the panel changed nothing. Every modelled pull pressed.

**The cause:** the point was held from the press, and the press comes at 0.65 of the travel, after about 0.65 of
the squeeze's dip, so the press lands 10 points below the aimed spot per degree of dip: off a 28-point button from a
2-degree dip at its centre, on the next row of a list at 2 degrees; from 2.5 degrees the rest of the dip also passes
the 16-point hold and the toolkit takes the pull for a drag. A pull begun just above a row clicked the row.

## Decision

1. **The pull holds the point** from the last frame the trigger rested (below 0.1 of its travel) until it opens
   again: the press and the release land where the hand aimed before it squeezed. A quick second pull before the
   trigger rests lands on the same spot.
2. **A deliberate turn lets it go**: when the aim turns more than 3 degrees from the pull's spot (measured from the
   hand, so a moved arm counts too), the point follows the aim, catching up over a 0.08 s time constant rather
   than jumping. Pressed, that is a drag; unpressed, the pull is spent and the next press is taken where the aim
   is.
3. **A pull that waits** more than 0.5 s unpressed (a finger resting part-way on the trigger) lets go the same way.
4. **The thresholds are unchanged** (press 0.65, release 0.35).
5. **Each number is a lever**, read once at start: `MERCS_VR_POINTER_PRESS`, `MERCS_VR_POINTER_RELEASE`,
   `MERCS_VR_POINTER_PULL`, `MERCS_VR_POINTER_HOLD_DEG`, `MERCS_VR_POINTER_PULL_SECONDS`,
   `MERCS_VR_POINTER_CATCH_UP`. A value out of range, or thresholds out of order, keeps the default and says so on
   the log.

## Consequences

- **The model, before and after** (400 random pulls a control: aimed within the control, dip 0.5 to 2.5 degrees,
  tremor 0.05 to 0.3 degrees at 6 to 12 Hz, 0.06 to 0.2 s down and up, held up to 0.25 s, the trigger's own
  tremor up to 0.03; the same seeded pulls both times; the same with the other hand resting on the panel):

  | Control | Clicked before | Clicked after | Before: wrong control / drag / pressed off |
  | --- | --- | --- | --- |
  | small button 28 x 28, alone | 61.2% | 100% | 0% / 0.2% / 38.5% |
  | list row 400 x 40, rows 2 apart | 62.2% | 100% | 27.0% / 4.0% / 6.8% |
  | tab 150 x 48, tabs 4 apart | 73.8% | 100% | 0% / 9.5% / 16.8% |

  A steady pull aimed at a control's centre now presses within 3 points of it for dips up to 3 degrees; at 4
  degrees the hold lets go and the toolkit takes a drag (the lever's case). Two quick pulls are two clicks, with
  the trigger opened fully or only to 0.2; a pull begun 10 points above a row no longer clicks it.

- A drag (a slider, a list, a preview's turn) starts only after 3 degrees, about 48 points, where it started
  after 16 points before; the point then catches up without a jump (the longest one-frame step while dragging was
  19 points before and is now below 12).
- The marker stays on the pull's spot while the trigger closes, a little apart from the beam's end when the hand
  dips; it shows where the click will land.
- To put the earlier behaviour back without a build: `MERCS_VR_POINTER_PULL=0.65` (the hold starts at the press)
  with `MERCS_VR_POINTER_HOLD_DEG=0.8` (about 16 points at the hand's distance).
