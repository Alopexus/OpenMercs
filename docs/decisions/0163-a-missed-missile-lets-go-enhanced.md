# ADR 0163: A missed missile lets go (Enhanced)

- Status: **Built**, 2026-11-06, unflown; `RULE` version 94 (one byte after
  93's, before 95's), a placeholder. **A departure, Enhanced only**:
  Classic keeps both builds' crawl.
- Found by round nine's missile-hang lane, on the owner's report: "Streak
  SRMs will sometimes sit still in space after having just missed a target
  for multiple seconds before disappearing" (`FLIGHT_CHECKLIST_8.md`). His
  answer to its question (`notes/questions.md`, missile-hang), option (a):
  "a miss lets go". Built by round nine's missile-let-go lane.

## Context

Both builds' seeker (16-bit `0x10011A5E`, 8-bit `0x1000C370`) writes a
guided shot's acceleration each update as the unit vector to its target
less the unit vector along its flight (`mercs_sim::projectiles::seek`).
That is zero on the line and brakes the shot everywhere off it; it only
ever turns a missile. A missile that passes its target is braked while it
turns round and, once pointed back at it, is never sped up again: it
crawls at under a unit a tick until its life ends (a Streak's 543 ticks,
3.0 s; an LRM's 724). Nothing in either build's projectile update removes a
slow shot (the update is the impact, the ground below `y = 0`, the expiry,
then the seeker), so the original's missiles hang the same way: wave 5's
MC7 in `docs/behavior/weapons-and-projectiles.md`, *A missile that turns
round is left crawling, under either law*.

Against a target that crosses the line the pursuit lags it, so the missile
passes a few metres off and hangs. missile-hang's census
(`mercs-app` `missile_aim_comparison::streaks_at_a_crossing_target`, on
`sig2scn1`, a light and a medium Mech walked across the line, Streak 6 and
Streak 2 at 60, 120 and 200 m, 192 missiles a cell): standing, 192 of 192
strike; crossing at 8 units a tick, 13 to 29 strike and 157 to 172 hang.

## Decision

`Rules::missile_let_go` (`MissileLetGo::{Crawl, LetGo}`), **Crawl in
Classic's column, LetGo in Enhanced's**; `mercs_sim::missile_let_go`,
`MissionRuntime::missile_let_go`, handed to the pool
(`ProjectilePool::let_go`) before every update.

**What "lets go" means.** Where the seeker runs, before it writes its pull
(`projectiles::guide`, called by the pool's `steer`), a shot whose velocity
and vector to the point it steers at have a negative dot product, its
target more than 90 degrees off its flight, has passed it. Under `LetGo`
it **drops the lock as both builds drop a dead target's**: its
acceleration zeroed and its target cleared (`release_locks`' own arm, now
`drop_lock`). From that update it is an unguided shot: it flies straight
at the velocity it had (the update that lets go already flies it), it is
swept against every target and the scenery as any shot is (so it can still
strike something it meets, its target among them), the ground and the
expiry end it as they end any shot, and it never takes the lock again. Its
life is not shortened: it flies on until it ends. Abeam, exactly 90
degrees, is not past.

**Which missiles.** Every shot that carries a target. A target is latched
only by a guided launcher (`record+0x28`): every LRM, every Streak, both
NARCs, `cTorpedo` and both Arrow IVs, a player's, an AI's or another
pilot's, under whatever lock it took (the reticle's or a beacon's). None is
excluded: each of them crawls the same way after a miss, and the torpedo's
lagged arm is not built (every guided shot takes the plain arm). The plain
SRMs carry no target and are untouched, as are the lasers, cannons and
every other unguided shot. A shot that **arrives** (the seeker's metre
under the original's aim, `Aim::Position`) is taken at the next update
before it can pass, so the arrival is unchanged. A missile launched with
its target already behind it (a lock latched as the cycle opened, the torso
then turned away) lets go on its first update and flies where it was aimed.

**A net game's client.** Others' shots are drawn from the server's events
(`mercs-client`'s `net_shots::OthersShots`), each guided one steering at
its target as drawn. Its seeker now calls `projectiles::guide` with the
match's rule (`MissionRuntime::missile_let_go` on the client's copy, set by
the same assembly from the match's ruleset bytes), so another's missed
missile lets go on the client as on the server and flies on straight
rather than turning round. A drawn shot the server ends with an impact
after it let go carries no target, so `end_at` ends it at the impact's
distance along its straight line (`ends_in`), the arm an unguided shot
takes. The player's own shots fly in the predicted pool, which runs the
simulation's update and lets go there.

`Crawl` is both builds' rule, bit for bit (the seeker runs as before); it
is `MissionRuntime`'s and the pool's default, so every harness that sets
no rule (the soak among them) flies as before, and it is what a recording
made before `RULE` version 94 and `MERCS_MISSILE_LET_GO=crawl` give.
`MERCS_MISSILE_LET_GO=let-go` gives the let-go under Classic.

## Evidence

The crossing census rerun (`missile_aim_comparison::streaks_let_go_at_a_crossing_target`,
each preset under its own column's rule, against
`streaks_at_a_crossing_target`, every preset under the crawl, the
control; log `<lane-scratch>\missile-let-go\census\run.log`, tables
beside it). 192 missiles a cell (Streak 6 and 2, a light and a medium Mech,
60, 120 and 200 m, both sides of two lines); "hung" is a missile that flew
under 10 units a tick for a tick or more; "other" a strike on the ground or
the scenery.

| Enhanced, aim, crossing speed | Crawl: struck / hung (mean s) | Let-go: struck / hung / let go / other | Let go: flew on (mean, max) |
| --- | --- | --- | --- |
| original, standing | 192 / 0 | 192 / 0 / 0 / 0 | |
| original, 8 u/t | 13 / 172 (1.61) | 9 / 3 / 174 / 105 | 118 m, 234 m; 69 to the end of their life |
| original, 15 u/t | 84 / 68 (1.10) | 84 / 66 / 9 / 2 | 21 m, 116 m |
| sphere, standing | 192 / 0 | 192 / 0 / 0 / 0 | |
| sphere, 8 u/t | 27 / 160 (1.57) | 27 / 4 / 159 / 119 | 88 m, 212 m; 40 to the end of their life |
| sphere, 15 u/t | 106 / 46 (1.15) | 105 / 47 / 8 / 0 | 0 m (let go on their last tick) |

At 8 units a tick, the owner's case (the pursuit passes the target and
turns round), the hang goes from 160 to 172 missiles to 3 or 4: the
missiles that passed fly on for 90 to 120 m on average, most of them into
the ground (the shot leaves the launcher pitched down onto the target), the
rest until their life ends. Strikes are within a few missiles (the original
aim's 13 to 9: four that turned round and blundered back into the target
under the crawl now fly on). **At 15 units a tick the let-go changes
almost nothing**: 46 to 68 missiles still fly slower than 10 units a tick,
1.1 s each, but they never pass their target. The target outruns the
pursuit, so the missile trails it at under 90 degrees, the seeker braking
it the whole way (the pull's along-flight term is `cos θ - 1`), and it
creeps after the target until its life ends. That is a slow chase, not the
turned-round hang the owner reported, and the rule as he gave it does not
release it; whether a slow chase should also let go is asked of him
(`notes/questions.md`, missile-let-go).

**Classic is unchanged to the missile**: its 72 lines in the let-go run are
the control's, and both are missile-hang's log
(`<lane-scratch>\missile-hang\crossing\run.log`) line for line; the
Enhanced control is too, so the harness is unchanged.

Unit tests: `mercs-sim` `missile_let_go::tests::a_target_is_passed_past_ninety_degrees`,
`projectiles::tests::seeker::a_missile_that_passes_its_target_lets_go_and_flies_on_straight`
(released only once passed, at the speed it had, then straight and
unguided; the crawl keeps the lock and slows under 10 units a tick);
`mercs-client` `net_shots::tests::a_drawn_missile_that_passes_its_target_lets_go_as_the_servers_does`;
the columns in `mercs-campaign` (`the_missile_let_go_parts_the_columns`)
and the lever and the recordings in `mercs-client`
(`the_missile_let_go_is_the_columns_unless_the_lever_or_the_recording_says`).
Since 2026-12-08 the two tests are rows of `every_rule_has_its_column_values_and_moving_one_makes_custom`
and of `every_rule_by_preset_and_lever_words` and `every_rule_by_recording_version`.

## Consequences

- Under Enhanced a missile that misses flies on past its target and out of
  the fight, or into the ground or a building, instead of hanging where it
  turned. A missile that strikes is unchanged.
- Classic is unchanged to the missile (the census's Classic lines are case
  7's, line for line); the 11 standard replays and the soak are unmoved
  (recorded before 94, or no rule set).
- A career saved before 94 takes its column's value and keeps its preset; a
  recording that predates it replays the crawl.
- **The ruleset stays at version 95; 95's byte now stands after 94's.** A
  save or recording written at version 95 by a build without 94's byte
  (`fleet/cand-r10` at `12872443`, the candidate this was built on) carries
  one byte fewer than version 95 now reads, and does not load. No release
  wrote one.
- The wire is unchanged (protocol 22): the match's ruleset bytes carry
  their own version, and server, bots and client fly from one build.
