# ADR 0065: spa2's drop finished (the landed Mechs on the radar, the cages unseen, the carrier leaving level at its cruise) and every AI actor on its map's gravity

- Status: **Built**, 2026-10-20, wave 5's G9; unflown. The number is a
  placeholder until integration, as is `RULE` version 43 (D7 holds 40,
  B12 41 and V12 42 beside it; in G9's branch 43 follows 39 directly).
  Every decision applies in **both presets**: the owner's Q20 of stage 7
  and his "Yes, classic gets the merc mechs on radar as well"; the
  carrier's departure and the fighters' arrival are bugs, fixed in both
  (the coordinator's call, stated to him in the session).
- Builds on [ADR 0060](0060-spa2s-cages-carrier-and-jumpship.md) (G8).

## Context

His Q20, after his stage 7 flights on `wave5-stage7.exe`: "Show them once
they land. Also, the cubes containing them are still visible before the
dropship 'drops' them off. So we still need to hide those cubes. also, the
dropship flying off after dropping the last mech currently does so by
tilting to a very strange angle and then flying off at an impossible
speed. lets fix that too. The last two aerotech fighters also take a very
long time to get to the fight currently, that might need to be improved as
well." His flight `wave5-stage7-e-spa2scn1-20261019-223145`
(1792409506, Enhanced, a Timber Wolf) replays on G9's build with every one
of its 325 checkpoints matched; `MERCS_ACTOR_TRACE=30` (extended here with
each AI actor's drive, gravity and contact flags, and each path task's
angles) is the instrument.

## 1. The landed Mechs on the radar and the target keys (a correction of both builds)

spa2scn1's three Merc Mechs (groups 1 to 3, `GPS +0x22` = `0x0C00`) are
excluded from the player in both builds for the whole mission: no
instruction of either clears bit `0x0800` of an actor's contact word (G8,
ADR 0060 section 2). **Decision: once a Merc Mech its cage let go stands on
something a support band (1,000 units) below the plate it was dropped
from, bit `0x0800` is cleared, and nothing else** (`0x0400`, which every
spawn authors and which takes the player's validators past their
visibility gate, stays; the reset mask `0xBFF8` keeps the cleared bit
cleared). The readers that change, all the player's: the radar's actor
pass (`mercs_app::hud`, `0x1004FF76`), the player's validators
(`sensors::player_visibility_gate`: the cycle keys, the nearest-enemy key,
the identification step) and the external view's viewpoint walk
(`hud::next_viewpoint`). No AI validator tests the bit. Which actors: those
`mercs_sim::spa2_repairs::CageDrops` sees standing on one of G8's releasing
cages (`spa2_cages::CAGES`) while it holds, so spa2's three and nothing
else; the sixteen `DUMBFUCK` emitters that also author `0x0C00` are never
caged. A rule because the target keys reach the simulation (the player's
lock).

Measured (the owner's flight brought to version 43, and `spa2_drop` over the
archive with the player at his spawn): the three are caged until their
cages rise (2,730, 4,550, 6,734), fall about 1,080 ticks at spa2's 0.3 g
(section 4) and are shown on the tick they land (3,811, 5,631, 7,815 in his
flight), the player's validators refusing them before and taking them
after.

## 2. The cages unseen, and the Mechs in them (drawing only)

G8's face tasks draw both parts of each cage flat in palette entry 0, as
both builds do. That is a black box against the original's black sky, and
its faces hid the Merc Mech standing on the plate inside it. This client
now draws S10's stars and Titanium's nebula panels behind it, so the box
was seen as a starless square of night in front of the nebula from the
player's start (rendered from his start on the base build: `spa2-base-1/eye`).
**Decision: a face its face task paints palette entry 0 on every frame is
not drawn** (over the archive exactly spa2's six tasks, the 36 faces of its
three cages; `face_task_census`), **and an actor standing on a cage that
still holds it is not drawn** (`CageDrops::caged`), as the black box hid it:
each Merc Mech is first seen as it falls from under the carrier. The
colliders, the support and the path are untouched, so the plate still holds
its Mech up. Drawing only, so no rule; `MERCS_CAGES=black` draws the cages
black and the Mechs in them, G8's look (the control). The client's
`cages` module.

## 3. The carrier leaves level (the 8-bit build's), at its own cruise speed (a correction of Titanium's data)

`droper`'s point 6 authors angles `(90, 180, 0)` for its `rotate` segment
that climbs 95,000 over 546,500. **The two builds part here.** The 16-bit
build's float `asin(95000 / 65536)` is not a number, so the carrier is
unposed (unseen) for ticks 7,826 to 9,646 and reappears 6 km off, past
spa2's far of 200,000: it vanishes at its last cage. **The 8-bit build's
`asin` saturates**: its tick passes `dy << 13` (`0x1000A305`) to the table
`asin` `0x1002070D`, which answers 90 degrees (`0x5A0000`) for any
argument of `0x20000000`, a sine of one, or more (`0x10020748`-`0x10020751`;
a fall is negated), so the pitch is 90 less 90: **the 8-bit carrier climbs
away level**, at its authored speed. G8 pitched the segment by `atan2`,
9.9 degrees, which the authored 90 turns into **80.1 degrees**, the
carrier on its tail, and it flies at its authored **305 units a tick (552
m/s)** from a hover, then **2,198 (about 4 km/s)** on the last leg and the
fly-on: the owner's "a very strange angle ... an impossible speed"
(traced in his flight; `spa2-base-1/carrier`).

**Decision, two rules, both in `mercs_sim::path_motion`:**
- **A climb steeper than the divisor is pitched by `asin` of its sine
  clamped to one** (`SteepClimb::Clamped`), ahead of G8's `atan2`: **the
  8-bit build's own rule, recovered** (the 16-bit build's not-a-number
  being the fault), the steepest climb the arithmetic can carry, 90
  degrees, which the authored 90 cancels exactly, so the carrier climbs
  away level. It meets only `droper` (G8's census: one `rotate` path climbs
  past the divisor). Under G8's rules before (`PathRepairs::Before`) the
  climb stays not a number, as recorded.
- **The segments after the carrier's last hold are flown no faster than
  its fastest leg between the cages** (`departure_plan`,
  `PathMotion::cruise_departure`; named by `spa2_cages::CARRIER`): 39.7
  units a tick (72 m/s), the speed it flew from cage 2 to cage 3, so 13,984
  ticks for the climb and 10,084 for the last leg instead of 1,820 and 182.
  The route, the turn and the position filter are the authored ones; the
  fly-on carries it on at the same speed. A correction of both builds
  (neither changes a path's speed). Chosen over an acceleration or a fade
  because it is the path's own speed, it needs no constant the data does
  not carry, and it reads as the carrier flying away as it flew in: it
  passes spa2's far of 200,000 about 28 s after it turns. The last leg's
  authored about-face (yaw 270, no 180 added) happens 5.5 km out, past the
  far, unseen.

Measured: level (within 1 degree) and never faster than 40 units a tick
from 300 ticks into its departure (`spa2_drop`, the owner's flight traced).
A rule because its colliders move.

## 4. Every AI actor on its map's gravity (a recovery; the fighters' arrival)

Read in both builds: the physical update takes one per-map gravity for
every actor's fall (16-bit `[0x10090148]` at `0x10038940` and its
siblings; 8-bit `[0x1006EE30]` at `0x10029128` and its siblings), the
spawn path divides **every** actor's movement capacity by the map's
multiplier once, right after it copies the actor's AI configuration
(16-bit `fdiv [0x1009014C]` at `0x10038545` after `0x10007F35`, on the
path both the player and the AI take; 8-bit `idiv [0x1006EE34]` at
`0x10028EEB` after `0x100050B0`), and the jump's terminal climb is the
per-map `PLNT +0x28` global. This project keeps both on each Mech, and the
assembly set them on the AI actors before it installed them (`runtime.ai =
ai` follows the loop, since `cd75eab4` of 2026-08-22), so **every AI actor
ran on the compiled 1.0 and 100,000** while the player ran on the map's.
Demonstrated by the trace: on spa2scn1 (0.3) all five AI actors read
gravity 1.000 from tick 30.

spa2's two fighters (`SPA2ENS4`, `shilonea` and `stingrab` on `ARO02STD`,
movement 4, class 2, so full throttle whatever the range) spawn at
`spa2ST41`, authored (200000, 210000, -200000), 3 km from the station,
held by group 4's record 2 (kind `0x400`, 120 s) and then sent at the
station (record 1, `spa2are1`). In his flight: released at 21,901
(121 s), moving at 23,000 after the reactor's start-up, at **6.59 units a
tick** (12 m/s); still about 1 km out when he went to meet them and killed
them at 56,840 and 58,592 (314 and 324 s). Both builds fly them at
**21.98** (movement 4 at 0.3 g): in his flight brought to version 43 they
attack at 33,870 and 34,740 (187 and 192 s). The hold and the 3 km are
authored, both builds; nothing else is changed for them.

**Decision: every AI actor runs on the map's gravity and climb divisor**
(`mercs_sim::actor_gravity::ActorGravity::Map`; the runtime hands them
each step before anything integrates, the career's lance included), both
presets. **It reaches every AI actor on the 47 of 68 maps whose multiplier
is not 1.0** (the `PLNT` census: 1.0 on 21, 0.8 on 28, 1.1 on 10, 0.7 on 4,
0.3 on spa1 to spa3, 1.2 on 2): its top speed is the original's (1/g: 3.33x
on the stations, 1.25x at 0.8, 0.91x at 1.1), and it falls at the map's
gravity (spa2's dropped Mechs take 1,080 ticks, not 591). **And every AI
jump on 67 of the 68 maps**: a jump's terminal climb is the map's climb
divisor over 3,620, and only one map authors the compiled 100,000 (57
author 50,000, the rest 5,000 to 400,000). The soak (lut4, gravity 1.0)
moves by that half alone: `MERCS_SOAK_ACTOR_CLIMB=compiled` gives the
anchor before. The player was already on the map's.

## Plumbing

One `RULE` version, 43 (a placeholder), **two bytes**:
`Rules::actor_gravity` (`ActorGravity::{Standard, Map}`) and
`Rules::spa2_repairs` (`Spa2Repairs::{Before, Corrected}`), **Map and
Corrected in both columns**, so no preset differs by them and a career
saved before keeps its preset. A recording made before version 43 decodes
Standard and Before and replays as flown (all eleven standard-run
recordings and the owner's). Levers: `MERCS_ACTOR_GRAVITY=standard` and
`MERCS_SPA2_REPAIRS=before` (each against the column makes a flight
Custom); `MERCS_CAGES=black` for section 2. The places version 43 touches:
`mercs-campaign` `ruleset.rs` (the two enums, the fields, both columns, a
test) and `save.rs` (`RULESET_VERSION` and its doc, `write_ruleset`'s two
bytes, `decode_ruleset`'s `version < 43`, `read_ruleset_as_stored`'s
defaults, read and both `Rules` builds, the imports, `appended_since`'s
`40..=42 => 0` and `43 => 2`, the legacy pop's two pops, the eighteen
rest-as-recorded restores and the two as-flown closures, the "no value"
offsets of the rotor's, L10's, D6's and G8's tests, W11's footing `after`
(`43.. => 11`), `FIXTURE_FINGERPRINT` `0xf55d_a708_5684_feb3`, the
version's own test); `mercs-shell` `ruleset.rs` (`Overrides`); the
client's `campaign.rs` (`FlightRules`, the two levers, `flight_rules_over`,
the sixteen strip counts +2, a test), `preset_restart.rs`,
`standard_run.rs` (two literals) and `main.rs` (the runtime's two fields
and the load-log line); `mercs-sim` `mission_runtime.rs` (four fields, the
gravity's hand-over, the carrier's rule on each path task, the cage drops'
step).

## Consequences

- spa2's Merc Mechs are unseen in their cages, fall from under the
  carrier, and are on the radar and the target keys once they land; the
  carrier turns away level and flies off at the pace it flew in; the
  fighters reach the station about two minutes sooner. Both presets.
- **Every AI actor on a map whose gravity is not 1.0 now moves and falls as
  both builds have it**, faster on the light maps and slower on the 1.1 and
  1.2 ones, **and every AI jump climbs at its map's ceiling** (half as fast
  on the 57 maps of 50,000). Every fight on those maps changes; the soak's
  fingerprint moves (`0x7f6202edb456bef7` to `0xd6e4b94567691382`), and
  `mission_fight` holds. The owner's flights are the check.
- The carrier's fly-on now runs at its cruise; the original never shows it.

## Verification

`mercs_sim` unit tests (`actor_gravity`, `spa2_repairs`, `path_motion`'s
clamped climb and cruise departure); `mercs_app::spa2_cages` (the carrier
named, nothing else); the client's `cages` (the void-black faces skipped, a
blinker drawn) and the levers' test; `mercs_campaign`'s version test; the
archive test `spa2_drop` (both rules: caged, fall, shown, the validators,
the carrier's pitch and speed, the fighters' speed and attack ticks); the
owner's flight replayed as recorded (every checkpoint matched) and brought
to version 43 with the trace; spa2 from fixed cameras on the base and the
head build (`spa2-base-1`, `spa2-head-*` on the share).
