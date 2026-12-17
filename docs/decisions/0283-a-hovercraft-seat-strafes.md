# ADR 0283: A hovercraft seat strafes (RULE 143)

Status: built, unflown (2026-12-17, tester feedback item 30, lane b5-fire). `RULE` version 143, Enhanced's
column: one byte appended after 141's, `Rules::hover_strafe`, 0 `Off` (Classic's, and every recording made
before 143), 1 `Strafe` (Enhanced's). **A departure**, Enhanced's only. Its speed and build-up were committed as
stand-ins; **the owner flew them on 2026-12-18 and kept them as they are**.

## The ask

Tester feedback item 30 (`docs/PLAN_TESTER_FEEDBACK_03_2026-12-17.md`, *30 · Strafing in the Pegasus*):
`sig2scn1` seats the player in a hovercraft with no torso to twist, so A and D should slide it left and right
and the look controls (the mouse, the right stick) turn it. The owner's proposed defaults, taken: **a
hovercraft the player is seated in, the Pegasus on `sig2scn1` and its co-op copies; no Mech, tank or
aircraft**; **Enhanced only**; the sideways speed and its build-up are a look, set by a lever.

## The seat as it was (measured, `docs/behavior/hover-strafe.md`)

The Pegasus (`peg00std`, 35 t, movement 8) authors class 1 and runs the Mech's movement law. Its torso pan limit
is 0 degrees, so the pan input asked for nothing and the mouse's horizontal, keypad 4 and 6 and the pad's right
stick moved nothing. Top speed 16.48 units a tick (29.8 m/s); reverse half; A and D turned the hull at 90
degrees a second; the velocity trailed the heading by 37.7 degrees through a held turn at full throttle; nothing
moved it sideways. The original has no sideways drive for any actor.

## The rule

- **Which seats.** A pilot (the player, a co-op guest, a net game's pilot) whose chassis is one of the archive's
  three hover hulls, `PEGASUS`, `SAVANNA` and `VEHICLEI` (ADR 0275's `engine_hover` row;
  `mercs_sim::hover_strafe::is_hover_chassis`): all three author class 1, as every Mech does, so a name is the only
  thing that tells them. Only `sig2scn1` seats a pilot in one. The session arms each such pilot's Mech at
  `install_world` (`MechState::hover_strafe`), which every flight goes through: single player, a co-op host's
  assembly, a net game's server and each client's prediction. No AI actor is armed, and nothing else reads the
  input.
- **The input.** `MechInput::strafe` / `ActionState::strafe`, a signed demand in `-1..=1`, left positive as the
  turn is. A held level, not a press.
- **The law** (`mercs_sim::hover_strafe`, `MechState`'s drive). The demand times the legs' impairment, powered
  and piloted as the throttle is, is the sideways command's target, `demand × side_share × full` units a tick
  (`full` the chassis's full-throttle forward command). The command moves to its target at `side_share × full /
  build_ticks` a tick: it builds from rest to full over `build_ticks` and decays at the same rate when let go.
  The drive's target velocity is the forward command along the heading plus the sideways command along the
  pilot's left (the heading turned a quarter, never a direction from positions), its length held to
  `total_share × full`; the velocity is carried to it over the forward drive's own 90.5-tick response. Only on
  the support and not under thrust, as the forward drive. The sideways command takes `RULE` 99's slope pull along
  its own direction. The integration, the support at the landed point, the collision sweep and water read the
  velocity and the position the drive leaves, whichever way it points, so walls, slopes and water meet a strafe
  as they meet a forward run.
- **With the sideways command at zero the drive is the original's** (`classic_drive_acceleration`), exactly.
  A seat never strafing, every other seat, Classic and every older recording step as before.

## The numbers: stand-ins and their lever

| Number | Stand-in | Lever (single player; read once as the mission is built) |
| --- | --- | --- |
| Sideways top speed, a share of full forward | `0.5`: 8.24 units a tick, 14.9 m/s in the Pegasus, its reverse's speed | `MERCS_STRAFE_SPEED` |
| Build-up, rest to full (and decay) | 45 ticks, a quarter second: the throttle's own ramp. With the drive's response, 90 % of the sideways top 231 ticks (1.28 s) after A goes down | `MERCS_STRAFE_BUILD`, in seconds |
| Forward and sideways together, a share of full forward | `1.0`: never more than a straight run | `MERCS_STRAFE_TOTAL` |

The levers are the session's (`mercs_session::levers`), not a rule's: they are not saved with the career and
not recorded. **A recording flown with a lever set replays as flown only with the same lever set**, and a net
game builds its mission with the levers sealed, so its server and every client fly the stand-ins. The client
logs the numbers it flies (`hover strafe: ...`). The rule's own lever is `MERCS_HOVER_STRAFE=off` (or `classic`)
for none, `strafe` (or `on`) for the drive; either against the column makes a flight Custom.

## The controls (the client; defaults, not decisions)

In a seat the runtime armed, and only there: **A and D strafe** (left and right; they turn every other seat);
**the look controls turn the hull** (the mouse's horizontal, keypad 4 and 6, the pad's right stick across, a
bound device's pan, the touch look area): the degrees they would have panned are asked of the hull, turned at
up to the class's 90 degrees a second and the rest carried; **the pad's left stick across strafes**; W and S,
the throttle keys and reverse drive as before. With `SPACE` held, A and D are the side jets as everywhere.

**A way to turn from the keys: keypad 4 and 6**, the pan keys ("Pan left", "Pan right"), because in this seat
the look turns the hull and they are the keyboard's look; they keep their names and their profile entries, and no
default moved. A bound stick's twist (the legs' turn) still turns the hull.

The player is told on the controls page (a note under *Movement and look*) and on the message bar in the
cockpit's first seconds.

## On the wire and in a recording

Protocol 30, not bumped: `InputState::strafe`, a fifth axis after `torso_tilt`, two bits at rest
(`write_axis`), in `bits_eq`; `OwnMotion::strafe`, the sideways command, written last (two bits at zero in full,
one bit when it is the baseline's), compared by the prediction ("strafe"). A recording writes `strafe` only on
the ticks it is not a positive zero, so an older recording is the text it was; the input fingerprint folds it
only when it is not a positive zero, so an input without it folds as before.

## Consequences

- Classic, every other seat and every recording made before 143 behave as before; the eleven standard runs
  replay.
- The owner flew the three numbers on 2026-12-18 and kept the committed values. The levers stay for a later
  change of mind.
