# ADR 0123: The incoming-missile warning also shows the missiles that pass near the player

- Status: **Accepted**, 2026-11-02, on the owner's answer to ADR 0119's
  consequences, **both presets**: "If a missile is projected to travel
  nearby or through the player, it should also warn. Unguided missiles
  (SRMs) should also trigger this alert." Built by the fleet's
  `alert-near` lane. No `RULE` version (nothing in the simulation reads
  the warning); one lever, `MERCS_INCOMING_NEAR`.
- Amends: [ADR 0119](0119-the-incoming-missile-warning-targets-the-player.md)
  (its rule stays as the lever's `TargetsHim` value).
- Related: project notes, E7;
  `docs/behavior/weapons-and-projectiles.md` (how a seeker steers).

## Context

ADR 0119 made the warning show only the missiles that target the player:
a guided one when its target is he, one carrying no target when its own
path runs through his hit sphere. A guided volley at a lancemate never
warned, even one whose path crossed him, and an unguided missile that would
pass a few metres wide did not warn either.

The owner wants both: whatever is aimed at him, and **any hostile missile,
guided or not, projected to pass near him or through him**.

## Decision

**A closing missile warns when it is aimed at him, or when its course
passes within his hit sphere plus a margin** (`mercs_app::hud::warns_of`
under `IncomingRule::PassesNear`), among the missiles the warning already
considers (`hud::closing_missiles`: the trail types, another team's,
within 50,000 units, closing). Under Enhanced and Classic alike, for every
surface that draws the warning (`HudState::incoming`).

1. **Aimed at him** (a guided missile whose target is `player_shot_source`):
   warns wherever it flies, as under ADR 0119.
2. **Any other**: its course, `hud::course_approach`, against his hit
   sphere (`MissionRuntime::pilot_target`'s, radius 760 on the four scenes
   measured) widened by the margin:
   - **a guided missile with a target the HUD can place**: the line from
     where the missile is to the point its seeker steers at
     (`MissionRuntime::seek_point`, the same point the projectile update
     steers it toward). Not its own path carried straight on: a seeker
     still turning toward a lancemate 186 m from him pointed straight
     through his sphere on some ticks (the path 422 units inside it) of
     missiles that passed 179 m beyond it. Under the straight path 6 of
     `lut1scn1`'s 24 missiles at a lancemate flashed the warning at a
     1,000 margin (65 ticks, 11 a missile); under the course, none.
   - **an unguided missile, or a guided one whose target is gone or not
     placeable**: its own path with its gravity, as ADR 0119 computed it
     (`hud::closest_approach`).
3. **The margin**, `hud::INCOMING_NEAR`, **1,000 units (10 m) beyond his
   sphere's edge**: a course within 17.6 m of his sphere's centre warns.
   The lever `MERCS_INCOMING_NEAR=<units>` sets it for a flight; any
   negative value (`MERCS_INCOMING_NEAR=-1`) gives ADR 0119's rule exactly
   (`IncomingRule::TargetsHim`). The value is read once and echoed on
   stderr when set.

### The margin, measured

`mercs-app/tests/integration/incoming_alert.rs` (archive, ignored) flies
`med1scn1`, `buz1scn1`, `lut1scn1` and `mcc1scn1` for 40,000 ticks each,
standing and walking, and follows every hostile missile from its first
closing tick: what it carried, its course's least distance beyond his
sphere's edge (`path`), the least the missile itself came (`pass`), and
whether each rule warned on each closing tick, ADR 0119's and ADR 0123's
at eight margins. Summed over the eight runs (missiles warned; closing
ticks warned in brackets):

| What it carried, what it struck | missiles | ADR 0119 | 0 to 2,000 | 3,000 | 5,000 |
| --- | ---: | ---: | ---: | ---: | ---: |
| guided at him (struck him, another, the world; expired; flying) | 1,637 | all | all | all | all |
| guided at a lancemate 184 to 186 m away, struck it (`lut1scn1`) | 24 | 0 | 0 | 0 | 2 (86) |
| unguided, struck him | 37 | 37 | 37 | 37 | 37 |
| unguided, struck another actor | 1 | 1 | 1 | 1 | 1 |
| unguided, struck the world | 106 | 96 (11,364) | 96 (11,364) | 97 (11,493) | 100 (11,882) |

- **Every missile that struck him warned** under every rule, as before.
- **No margin up to 2,000 changes a warning in these fights.** The 96
  unguided missiles that struck the world and warned ran paths through his
  sphere and were stopped by cover (as under ADR 0119). Only one missile
  that missed him truly passed near: an unguided one at another actor in
  `mcc1scn1`, 8 m beyond his sphere's edge, whose path ran 650 inside it;
  it warns under every rule.
- **The first warnings a wider margin adds are false**: at 3,000 an
  unguided miss in `buz1scn1` whose path ran 2,573 beyond his sphere's
  edge and which, stopped by cover, came no nearer than 99 m beyond it; at
  5,000 four such (paths 2,573 to 4,578 beyond) and two guided missiles at
  the lancemate (courses 4,690 and 4,903 beyond) that passed 179 m beyond
  it. So false alarms begin between 2,000 and 2,573.
- **A volley's spread around its target**: the guided strikes on the
  lancemate fell 671 to 701 units from its feet (within its own sphere); an
  SRM's spawn scatters by up to 100 units. A 1,000 margin is a Mech's
  width beside his own sphere: a missile whose course runs there is one a
  sidestep or the volley's spread could bring onto him.

The fights hold no volley at a lancemate standing close to him, so what
the margin decides there is geometry, below.

### What 1,000 warns of, and what it does not

His course test is against 760 + 1,000 = 1,760 units from his sphere's
centre (a target's seek point is its body origin, roughly level with his
sphere's centre).

- **A volley at a lancemate 15 m to his side** (the firer ahead): its
  course passes about 15 m from his centre (600 beyond his sphere's
  edge): **warns** (`hud::tests::a_guided_missile_at_a_neighbour_warns_when_it_passes_near`;
  unguided, `an_unguided_near_miss_warns_and_a_far_one_does_not`).
- **A volley at a lancemate 30 m or 50 m to his side**: its course passes
  30 or 50 m off: **no warning**. To warn of a volley at a lancemate 50 m
  to his side the margin must be about 4,300
  (`MERCS_INCOMING_NEAR=4300`), and at that margin the fights above warn
  falsely of four wide unguided misses.
- **A volley at a lancemate behind him on the firer's line**, at any
  distance: its course runs through him: **warns**.
- **A volley at a lancemate between him and the firer**: a guided one's
  course ends at that lancemate, so it warns only when the lancemate stands
  within 17.6 m of him; an unguided one's path runs on past its aim point
  and warns when that line passes within 17.6 m of him.
- **An unguided miss at him**: warns when its path runs within 10 m of his
  sphere's edge; the wide misses in `buz1scn1` (26 to 59 m beyond) do not.
- **A guided missile whose seeker is still turning**: judged by where it
  steers, not where it points (`a_turning_seeker_is_judged_by_its_course`).

### In the client

The self-test (release client at the rule's commit, frames in
`<lane-scratch>lert-near\st\`):

- `mcc1scn1`, `MERCS_SELFTEST_SECONDS=5 MERCS_SELFTEST_UNTIL_NEAR=240`, the
  default margin: stops at frame 7,334 with two missiles warning, **one of
  them only by passing near him**; the arcs, two triangles and the Clan
  bar's INCOMING 2 drawn.
- `lut1scn1`, `MERCS_SELFTEST_UNTIL_ELSEWHERE=240` (the control): frame
  783, one missile closing, none warning, nothing drawn, as under ADR 0119;
  the same frame with `MERCS_INCOMING_NEAR=-1`, whose value the client
  echoes (`TargetsHim`).
- `buz1scn1`, `MERCS_SELFTEST_LOCK=1 MERCS_SELFTEST_UNTIL_INCOMING=60`:
  frame 3,642, two missiles warning (545 frames closing, all 545 warning),
  as under ADR 0119.
- At `MERCS_INCOMING_NEAR=5000`: `buz1scn1` stops at frame 8,626 with five
  warning, two only passing near; `lut1scn1` finds none only passing near
  in 245 seconds.

## Consequences

- A guided missile at a lancemate that will pass near him, or through him
  on its way, raises MISSILE, the triangles, the Clan bar and its
  chevrons; so does an unguided missile whose path will pass within 10 m of
  his sphere. One aimed at him warns as before.
- The owner can tune the margin in flight with `MERCS_INCOMING_NEAR`
  (the launcher's `-Levers`), and get ADR 0119's rule back with `-1`.
- Nothing in the simulation reads the warning: the AI's behaviour, the
  replays and the soak fingerprint cannot move (the single-player check:
  11 of 11, `0x59a0704d2ca632d2`).
- The self-test's log line counts the frames a missile was closing, warned,
  and warned only by passing near him (`hud::IncomingCensus`);
  `MERCS_SELFTEST_UNTIL_NEAR=<seconds>` stops on a frame where a missile
  warns only by passing near; `MERCS_SELFTEST_UNTIL_ELSEWHERE` now stops
  where one closes and none warns.
- A seeker's course is a straight line to its target's point of the
  moment; a target that moves fast across his front shifts it each frame.
  The warning can then come and go as the line sweeps past his margin.
- Unchanged from ADR 0119: in a net game another pilot's missiles read as
  team `None` and pass the team filter, a teammate's included; now a
  teammate's missile at a target near him warns too. Which team another
  pilot is on is the net lanes' to say.
