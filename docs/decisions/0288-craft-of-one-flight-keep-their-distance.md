# ADR 0288: craft of one flight keep their distance (RULE 145)

Status: built, unflown (2026-12-19, tester feedback item 48). `RULE` version 145, **Enhanced's column**: one
byte appended after 143's, `Rules::craft_spacing`, 0 `Off` (Classic's, and every recording made before 145), 1
`Kept`. **A departure**, the plan's proposed default for item 48: "Enhanced only, a new RULE. Classic flies as
the original does. The distance comes from measuring the two fighters, and is yours to change."

## The report

A tester: in `spa2scn1` "the two mercenary fighters do not respect each other's space"; they fly through or on
top of each other.

## Measured

[The behaviour note](../behavior/craft-spacing.md) holds the trace. In short, flown idle by the client's archive
diagnostic `spa2_spacing_tests::spa2_fighters_spacing_diagnostic`, both presets alike: the two fighters of group
4 (`SPA2ENS4`, AI slots 3 and 4, raw class 2, spheres of 15 m) wait 120 m apart on their patrol circles; released
at tick 22,600 into `target`, both at the one station on headings 2 degrees apart, they close from 81 m to 35 m
in 40 s and fly abreast at 32 to 36 m between centres for 45 s; in `attack` they cross at the target as close as
30 m. Over 60,000 ticks the least distance is 30.1 m, the spheres touching, in both presets; 16 contact ticks in
Classic, 29 in Enhanced.

**Why they close**: one record sends both at one target, on courses that meet there, and nothing in either
build keeps two AI craft apart but their collision spheres. An AI actor's avoidance pass looks across its path,
not beside it; a group's formation offsets place it at the start and nowhere after. Classic keeps exactly that.

## Decision

`mercs_sim::craft_spacing`. Once an update, before any AI actor moves (`MissionRuntime::read_craft_spacing`),
every fighter (`craft_patrol::is_fighter`: raw class 2 or 8, smaller than a DropShip) that an AI state runs is
read where it stands and as it moves. A pair of one group gives way when it is within the **reach**, a quarter
wider than the distance (`MARGIN`), or its straight courses would bring it there inside three seconds
(`closes_within`, the closest approach over `LOOKAHEAD_TICKS`). Of the two, **one gives way**: never the one its
orders hold still (no throttle: waiting, or on its patrol circle); the one on its attack run (in `target` or
`attack`, its target within 30 degrees of its nose and 200 m in plan) keeps its run against one that is not;
otherwise the later AI slot, a wingman to its leader. Inside the reach the other gives way too, unless held or
on its run. A craft giving way to several gives way to the nearest. Giving way (`steer`) is a turn by the AI's
own yaw law: straight away from the other when it is abeam or behind; square across the line between them, the
throttle eased to half, when it is ahead. It is an overlay on that update's integration alone, as the wreck
clearance's legs (ADR 0036) are, never written to the actor's input: state, target and orders are untouched. No
`classic_*` routine is edited.

**The distance**: 60 m between centres (`craft_spacing::DISTANCE`, 6,000 units), twice the 30 m at which spa2's
fighters' spheres touch, so a clear sphere's width lies between them. A stand-in for the owner:
`MERCS_CRAFT_SPACING_DISTANCE` (metres, 10 to 500) sets another, read once as a mission is built, sealed in a net
game, not saved or recorded (as the strafe's numbers, ADR 0283).

**Built in five steps, each measured on the four scenes** (the census below). Giving way at the distance with
the wingman alone, read one second ahead on the closing speed: spa2's least distance 56.7 m. With the craft
behind the other turning aside and dropping back rather than turning about, two seconds ahead: 47.1 m, the
leader's own `attack` manoeuvre turning it into the wingman. With both giving way inside the distance: 46.0 m.
With the closest approach over three seconds: 59.2 m. With the reach a quarter wider: **64.5 m**, none under 60.
A turn moves a craft only after its yaw ramp, and its velocity trails its heading by half a second.

## Plumbing

As `RULE` 143's: `mercs-campaign` `ruleset.rs` (the enum, the field, both columns, its row) and `save.rs`
(`RULESET_VERSION` 145 and its doc, the byte written and read, `decode_ruleset`'s `version < 145`, the career
corrections, the version tests' rows, the footing's `after`, the legacy pop, the save fixture's fingerprint
repinned); `mercs-shell` `ruleset.rs` (`Overrides`); `mercs-session` `rules.rs` (`FlightRules`), `assembly.rs`
(the runtime's field, the distance, the load-log line `craft spacing:`), `levers.rs` (the distance lever); the
client's `campaign.rs` (the lever `MERCS_CRAFT_SPACING=off|classic|none|before|original` or `kept|on|enhanced`,
its lever and recording rows), `preset_restart.rs`, `standard_run.rs`; `tools/world-review/Launch-WorldReview.ps1`'s
Classic block. A save that predates 145 takes its column's; a recording that predates it replays as flown. No
protocol change: a net game's server and clients build the same runtime from the same rules.

## Verification

The client's archive tests in `spa2_spacing_tests` (the scene built as a launch builds it, the player idle):

- `spa2_s_fighters_keep_their_distance_in_enhanced_alone`: 60,000 ticks. **Enhanced**: least distance **64.5 m**
  (tick 34,156), no tick under 60 m (12,879 before), no contact (29 before), both fly their attack table, the
  station (`spa2are1`, their group's record 1) destroyed at tick 49,866 (49,522 before), neither dies.
  Since `RULE` 157 (2026-12-24) the scene's Mechs move otherwise and so does the fight: least 57.9 m, 110 ticks
  under 60 m, no contact; the test allows a second under it, and never 55 m.
  **Classic**: 30.1 m, 16 contact ticks, as before. Failed first with the overlay disabled (least 30.1 m).
- `allied_craft_census`: every scene with two or more fighters in one group, 40,000 ticks each:

| Scene | Least distance, Classic (unchanged) | Enhanced before | Enhanced after | Ticks under 60 m, Enhanced before / after |
| --- | --- | --- | --- | --- |
| `out2scn1` | 14.4 m | 14.7 m | 63.3 m | 2,539 / 0 |
| `spa1scn1` | 30.1 m | 30.1 m | 48.0 m | 15,980 / 739 |
| `spa2scn1` | 30.1 m | 30.1 m | 64.5 m | 10,005 / 0 |
| `wol2scn1` | 26.6 m | 16.2 m | 63.8 m | 4,782 / 0 |

  spa1's 48 m is the rule yielding as decided: one fighter on its attack run (its target on its nose, 90 m
  away) keeps it, and the other, giving way at full turn, cannot clear it in time. Every Classic
  fingerprint (each scene's flight folded each second: every actor's place and heading, every record's status)
  is the same before and after, and, with the turn disabled, every Enhanced one too: the plumbing alone changes
  nothing.

No standard run flies these four scenes, and every recording made before 145 decodes `Off`.
