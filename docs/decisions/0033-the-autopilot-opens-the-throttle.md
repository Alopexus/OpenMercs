# ADR 0033: Engaging the autopilot opens the throttle, once

- Status: **Accepted**, 2026-09-19, at the owner's direction the same day,
  after they checked the original in a Windows 98 VM. Built in
  `MissionRuntime::step_autopilot` behind `autopilot_throttles_up`. **Flown
  2026-09-19**: engaging, the pilot's throttle after it, the stop at the
  last nav point and the obstacle avoidance all as expected.
- Relates to [ADR 0032](0032-aircraft-fly-on-past-their-path.md), the other
  departure of the session, and to the throttle latch in
  [player-command-block.md](../behavior/player-command-block.md), *The
  autopilot*, which carries it.

## Context

The original's autopilot steers and nothing else. The steer `0x1000A3B9`
writes the turn alone, and the drive `0x100355E0` writes the throttle only
to crawl round an obstacle and to stop at the last nav point. The owner
remembered it controlling the throttle, checked the original, and found it
does not: engaged at a standstill, it turns toward the nav point and waits
for the pilot to open the throttle.

The owner asked for a small change: engaging should get the Mech moving.

## Decision

**Engaging the autopilot sets the throttle to full, once.** It is written as
the lever's new position, the same way the stop at the last nav point
writes zero (`MissionRuntime::player_throttle_latch`, `throttle_set` in the original). It stands
until the pilot moves the throttle, and from then the throttle is the
pilot's again. The autopilot does not touch it again until it stops the
Mech at the last nav point.

**Back to the original:** `MERCS_AUTOPILOT_THROTTLE=classic`. The runtime's
own default is the original's (`autopilot_throttles_up: false`); the client
turns it on.

## Consequences

- Re-engaging opens the throttle again, whatever the pilot had set.
- An autopilot toggled off by the pilot's turn leaves the throttle where it
  was, full if it was never moved.
