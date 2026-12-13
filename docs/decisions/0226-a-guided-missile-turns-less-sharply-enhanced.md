# ADR 0226: A guided missile turns less sharply (Enhanced)

- Status: **Accepted**, 2026-12-04, **flown** (`missiles1-3c625b5d`); `RULE`
  version 111 (one byte after 110's). **A departure, Enhanced only**: Classic
  keeps both builds' seeker to the bit. **The value is the owner's**: a gain of
  0.35 within the last second. His flight: "I was able to evade incoming LRMs
  and ARROW IV using the jump jets with the Jenner. The value seems solid."
  Of the AI's missiles landing less: "The AI's missile's should get worse
  too."
- The owner (2026-12-04, design notes, section 1):
  "Fix seeking missiles maneuverability (too accurate currently) reducing
  missile maneuverability just enough that a mech using it's jump jets can
  successfully juke an incoming stream of LRMs or an ARROW IV warhead would
  be perfect." "Enhanced only. All seeking missile behaviour in classic should
  be identical to the original game's behaviour." "Which missiles: All except
  for Streak SRMs, which should remain nimble."

## Context

Both builds' seeker (16-bit `0x10011A5E`, 8-bit `0x1000C370`) writes a
guided shot's acceleration each update: the unit vector to the point it
steers at (times 0.95 inside 3,000 units, 16-bit) less the unit vector along
its flight (`mercs_sim::projectiles::seek`). Across the flight that is about
0.95 times the angle between them, so an LRM at 100 units a tick turns its
heading onto its line of sight with a lag of about 105 ticks (0.6 s).

Enhanced already steers that pull at **where the target will be** when the
shot arrives (`RULE` 100, ADR 0199), refreshed every update. Measured with
the new instrument (`mercs-session`'s `missile_juke`, below), that is what
makes the missiles "too accurate": under the original's pursuit a Jenner's
sideways jet push already makes most of an LRM 20's stream miss (2 to 35 per
cent hit, by the moment), and a Mech running across the line is never hit;
under the lead the same push is hit 82 to 92 per cent and every Arrow IV
lands.

## Decision

`Rules::missile_agility` (`MissileAgility::{Recovered, Sluggish}`),
**Recovered in Classic's column, Sluggish in Enhanced's**;
`mercs_sim::missile_agility`, `MissionRuntime::missile_agility`, handed to the
pool (`ProjectilePool::agility`) before every update.

**What "sluggish" means.** After the seeker has written its pull (and after
`RULE` 94's let-go and `RULE` 100's lead have chosen the point), a guided shot
whose time to go (its range to the point it steers at over its own speed) is
under `SLUGGISH_WITHIN_TICKS` (181, one second) has that acceleration scaled
by `SLUGGISH_GAIN` (0.35). Farther out it steers as recovered, so a salvo
launched along the crosshair still swings onto a target walking straight, or
onto the lead; in the last second its heading lags the line of sight about
three times as long (1.7 s), so a change of the target's course in that
second (a jump jet's push across the line) leaves it behind. The braking term
along the flight is scaled with the pull. `seek` and `guide` are untouched:
the scale is applied where the pool's `steer` returns
(`missile_agility::damp`), never inside a recovered function.

**Which missiles.** Every shot that carries a target but a Streak's: the
LRMs, both NARCs, `cTorpedo`, both Arrow IVs, a player's, an AI's or another
pilot's. **The Streaks share the LRMs' weapon type** (4; the infantry
Streaks' is 3), so the type cannot part them: a shot now carries whether a
Streak fired it (`Projectile::streak`, set where the shot is made from its
mount's record, `weapon_catalog::is_streak`, a record named `SSRM`: six of the
nineteen guided records). The plain SRMs carry no target and are untouched.

**The net game.** The rule travels in the welcome's ruleset; the client
damps the drawn copies of others' guided shots the same way
(`net_shots::steer_drawn`, from the mount it already fires them from), so
the wire is unchanged and the protocol stays.

## The table (the owner picks the value)

`missile_juke`: `sig2scn1`, a Jenner (`jen00std`) flying a path recorded on
its own chassis, the player's launcher locked over a two-second dwell, two
lines in the open, two saved random states; a skate is jump with the right
jet held for a second (a push across the line, no lift), a hop is straight
up for half a second, then the right jet; `@s` is the moment, seconds before
the salvo's expected arrival. Percentage of missiles that struck.

LRM 20 at 500 m:

| motion | Classic | Enhanced, lead (before) | gain 0.5 whole flight | 0.5 within 1.0 s | **0.35 within 1.0 s** | 0.25 within 1.0 s |
| --- | --- | --- | --- | --- | --- | --- |
| stand | 100 | 100 | 100 | 100 | **100** | 100 |
| walk toward | 100 | 100 | 100 | 100 | **100** | 100 |
| walk across, half throttle | 0 | 100 | 100 | 100 | **100** | 100 |
| run across, full throttle | 0 | 100 | 50 | 100 | **100** | 100 |
| skate @1.5 | 55 | 100 | 86 | 78 | **68** | 48 |
| skate @1.0 | 15 | 92 | 45 | 58 | **45** | 38 |
| skate @0.8 | 2 | 85 | 28 | 40 | **25** | 20 |
| skate @0.5 | 15 | 85 | 25 | 30 | **18** | 12 |
| skate @0.3 | 35 | 85 | 32 | 35 | **28** | 28 |
| run, then skate @0.8 | 22 | 82 | 25 | 26 | **18** | 18 |

Arrow IV at 500 and 800 m (one warhead a salvo; four salvos a cell): under
the lead every motion is struck. At 0.35 within 1.0 s every straight motion
(stand, walk toward, walk or run across) is still struck, and a skate or a
hop at 1.0, 0.8 or 0.5 s before impact clears it every time; at 0.3 s it is
too late and lands. NARC at 150 and 250 m behaves the same way: a timed skate
dodges the pod, a walking target is still marked.

The whole runs: `<lane-scratch>\missiles\juke4` (whole-flight gains
0.7, 0.5, 0.35, 0.25), `juke5` (the windows), `juke6` (the recommendation as
plumbed, beside Classic and the lead).

## Consequences

- **The AI's missiles follow the rule, and land less** on a pilot who never
  jets (`missile_juke::the_ais_guided_missiles_at_the_player`: six scenes,
  two minutes each, the player standing or walking a circle, every guided
  shot at him followed to its end). The AI's LRMs: standing, 421 of 462
  (91 per cent) under the lead, 298 of 402 (74) at 0.35 within a second,
  302 of 420 (72) at 0.5, 343 of 470 (73) at 0.25; walking a circle, 450 of
  501 (90), 330 of 488 (68), 429 of 470 (91), 384 of 470 (82). The fights
  diverge once missiles land differently, so the circle's figures do not
  order by gain; the standing drop is steady, most of it `buz1scn1`'s
  aircraft firing from close in. **A shot fired from under about 180 m
  (one second of an LRM's flight) is sluggish for its whole flight.** The
  Streaks and the unguided missiles are unchanged.
- A lofted salvo (the torso pitched up over a crest) turns down onto its
  target as before until its last second, then less sharply.
- Classic, every recording made before `RULE` 111 and
  `MERCS_MISSILE_AGILITY=recovered` keep the original's seeker.
- The 11 standard replays were recorded at ruleset versions 11 and 12; they
  decode `RULE` 111 as recovered and replay as flown (11 of 11, the soak's
  fingerprint unchanged). The owner's newest flight at version 110
  (`rec1scn1`, 2026-12-04) replays 146 of 146, and moved to 111 with the
  rule's byte still 146 of 146: no guided missile flies in it.
- Not measured: the torpedo (it needs water), a target other than a Jenner,
  a lock taken by a beacon, the client's drawn copies against the server's
  in a real net game.
