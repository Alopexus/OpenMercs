# ADR 0092: A flamer or a PPC brings a Mech's heat no higher than 90

- Amended 2026-10-24, wave 5's D10b: **the PPCs too**, under the same
  `RULE` 65 byte (no new version: the rule was not yet flown). The owner,
  asked whether the PPCs' 3.5 a bolt should be capped: "Do PPCs raise their
  target's heat level? Yes, cap them at 90 if so also. The nuke, no, if you
  get caught in a nuke, that's probably it for you." And of the cap's
  height: "No, 90 is good as forcing a thermal shutdown is a valid
  strategy". See *D10b: the PPCs* below.
- Status: **Built**, 2026-10-23, wave 5's D10; unflown. The number is a
  placeholder until integration (R15 may take 0093 and G15 0094 beside
  it), as is **`RULE` version 65** (R15 may take 66 and G15 67). A
  **departure from both original builds, in both presets**, from the
  owner's Q1 of stage 11 (design review notes, "2026-10-23,
  night"): "It does. However we should set a maximum cap of 90 for how high
  a flamer is able to bring another mech's heat. if the mech being hit is at
  or above a heat level of 90, no additional heat may be added by the
  flamer." In the session: "Yes, classic too for the flamer's 90 cap."
- Builds on [ADR 0085](0085-a-splash-s-heat-reaches-no-mech.md) (D9, a
  placeholder: a flamer heats its target by its projectiles' 3 each, its
  fire by nothing). Adds to [heat](../behavior/heat.md) ("What a shot heats
  its target by"). Amends [ADR 0019](0019-the-ruleset-switch.md) (version
  65).

## Context

D9 found the flamer heating its target once per projectile, as both
originals do: a cycle of ten projectiles four ticks apart, 3 heat each for
the Mech it strikes, 30 a trigger pull that all strikes, and a held trigger
repeats at the recycle (181 ticks). Both builds add that payload to the
struck Mech's heat input `+0xDC4` whatever the Mech's heat (16-bit
`0x100114BA`-`0x100114D0`, 8-bit `0x1000BF70`-`0x1000BF7E`), so held fire
from a Flashman takes a Mech past 80 (the overheat latch, a shutdown six
seconds later) and past 100 (the severe band). The owner confirmed D9's 30
and asked for a ceiling.

## Which 90

The heat the cockpit shows is the Mech's current heat `+0xDCC` itself, over
a scale whose full width is 100, in both builds (Python and capstone,
nothing committed):

- **16-bit**: the heat bar `0x10029747` loads `+0xDCC` (`0x1002976F`),
  truncates it (`0x100865DC`), multiplies by the bar's width and divides by
  `[0x10087314]` = 100.0 (`0x100297C8`-`0x100297D5`); the dial `0x10029521`
  loads it (`0x10029549`) and draws `heat * [0x1008730C] (65536) * count /
  100.0` (`0x10029593`-`0x1002959F`).
- **8-bit**: the bar and dial (`0x1001D4C0`, `0x1001D650`) load the 16.16
  heat (`0x1001D4F2`, `0x1001D685`), multiply it by the width and divide by
  `0x64` (`0x1001D501`-`0x1001D508`, `0x1001D6B4`-`0x1001D6BB`).
- The heat update's thresholds, 40, 65, 80 and 100, are on the same scale
  ([heat](../behavior/heat.md), *Thresholds and time gates*), and so is the
  flamer's payload (the 16-bit record's float 3.0, the 8-bit's `0x30000`).
- This project's HUDs read `HeatState::current` unchanged: the Enhanced
  HUD's number is it rounded and its bar it over 100
  (`mercs_render::hud::HEAT_THRESHOLDS[3]`), Classic's cockpit gauge it over
  100 (`cockpit_instruments::heat_share`), both fed by
  `mercs_app::hud::state_from_mech`'s `heat: mech.heat.current`.

So **the owner's 90 is 90.0 of internal heat**: what his HUD reads as 90,
ten past the overheat latch's 80 and ten short of the severe band's 100,
and 30 of a flamer's 3s from cold.

## Where it applies

A projectile of weapon type 8 that strikes a Mech: `FLAMER` and `cFLAMER`
are the only two records of that type, so the type the projectile carries
names a flamer's shot. **Since D10b also weapon type 6**: `PPC`, `erPPC` and
`cerPPC`, the only three records of that type, each 3.5 for what it
strikes (`mercs_sim::flamer_heat_cap::Capped::of`; `weapon_catalog`'s
`the_capped_records_are_the_flamers_and_the_ppcs` lists exactly these five
as capped, and `cNUKE`, type 4, as the one record carrying a target heat
left uncapped). The player's flamer or PPC on an AI, an AI's on the player
and an AI's on another AI alike: the cap is applied in the impact loop
every projectile strike passes through (`MissionRuntime::step`'s impacts,
before `deliver`).

- **A hit below the cap adds heat only up to it; at or above it, none.**
  The Mech's heat is counted with what its input already holds that update
  (`current + input`), so two flamer hits in one update cannot pass 90
  together. In this project the impacts land after every Mech's own update
  (its weapons, movement and heat update), so the input then holds only
  the update's earlier impacts.
- **Nothing else is capped.** The Mech's own weapons' heat, its movement
  and terrain heat, and `cNUKE`'s 50, the other payload on the same path,
  are added whole (D10 left the PPCs whole too, the owner's "flamer" not
  naming them; D10b caps them on his answer, and keeps the nuke whole on
  it). So a Mech can still pass 90 by its own doing, and a flamer or a PPC
  then adds nothing until it has cooled below 90.
- **The infernos** (`cInfSRM`, `cInfSSRM`) share the flamer's impact effect
  (10, the persistent fire) but carry no projectile heat, and the fire's
  heat reaches no Mech in either build (ADR 0085), so nothing of theirs
  heats a Mech to cap. No placed actor and no player chassis in the corpus
  carries one.
- **The 16-bit build's area source** D9 found (`0x10013254`, heat to every
  Mech near a world object of category `0x10`) is not a flamer's and is
  untouched; this project does not build it.

## Decision

`mercs_sim::flamer_heat_cap::FlamerHeatCap::At(90.0)`, `Rules::flamer_heat_cap`
in both columns (`RULE` version 65, a placeholder: one byte, 0 uncapped,
otherwise the cap in whole heat). Built above the recovery: no `classic_*`
function changes; the runtime's impact loop hands `deliver` the admitted
payload (`MissionRuntime::flamer_heat`, the rule and a per-side tally, the
diagnostic the census and the replay check read).

`FlamerHeatCap::Uncapped` is both builds' rule and this project's before:
a recording made before version 65 replays with it (`decode_ruleset`), and
`MERCS_FLAMER_HEAT_CAP=off` makes a flight Custom with it.
`MERCS_FLAMER_HEAT_CAP=<n>` (1 to 255) tries another cap, `on` the owner's
90. A career saved before it takes the column and keeps its preset. Since
D10b the lever covers the PPCs as well, and `MERCS_TARGET_HEAT_CAP` is the
same lever by a name that says so (the same words; it wins when both are
set; the old name keeps working).

## Measured

### Per trigger pull, at each heat

`mercs-app` `flamer_heat::the_player_s_flamer_at_each_heat` (dou1scn1, D9's
trial: the player's first mount a `FLAMER`, a weaponless AI Mech 30 m
ahead, alone) and `flamer_heat::an_ai_flashman_s_flamer_at_each_heat`
(spa3scn1's attacking Flashman, the player stood 30 m from it each tick,
the Flashman kept cool), MEDIUM. The struck Mech's heat is held at the
start value until the first flamer hit lands on it at exactly that value
(`pin`), then left to run. One pull: the player's trigger for one step,
watched 400 ticks; the Flashman's first cycle that strikes, watched 120
ticks after its first hit. Sustained: the player's trigger held 1,810 ticks
(nine cycles, 50 of their 90 projectiles striking the target as it
moved), watched 2,010; the Flashman 3,620 ticks (four cycles opened, one
struck, as D9 measured). The trials run once per rule: the owner's 90 is
both presets' value, and nothing on the flamer's path reads a rule the two
presets set differently (both columns' durability is 1.0, the difficulty
MEDIUM). "Peak" is the struck Mech's highest heat from the first hit on;
"cut" counts the hits the cap shortened (under the rule before, the hits it
would have), "refused" those it refused whole.

| who fires, how long | start | before: heat let in, peak | after (90): heat let in, peak | after: hits cut, refused |
| --- | ---: | --- | --- | --- |
| the player, one pull | 0 | 30.0, 29.4 | 30.0, 29.4 | 0, 0 |
| | 60 | 30.0, 89.4 | 30.0, 89.4 | 0, 0 |
| | 85 | 30.0, 114.4 | 5.6, 90.0 (89.98) | 9 of 10, 0 |
| | 90 | 30.0, 119.4 | 0.6, 90.0 | 10, 1 |
| | 120 | 30.0, 149.4 | 0, 120.0 (its own) | 10, 10 |
| the player, sustained | 0 | 150.0, 135.6 | 104.4, 90.0 (89.98) | 17 of 50, 0 |
| | 60 | 150.0, 195.6 | 44.4, 90.0 (89.98) | 39, 0 |
| | 85 | 150.0, 220.6 | 19.4, 90.0 (89.98) | 49, 0 |
| | 90 | 150.0, 225.6 | 14.4, 90.0 | 50, 1 |
| | 120 | 150.0, 255.6 | 0, 120.0 (its own) | 50, 50 |
| the Flashman on the player, one pull | 0 | 30.0, 29.4 | 30.0, 29.4 | 0, 0 |
| | 60 | 30.0, 89.4 | 30.0, 89.4 | 0, 0 |
| | 85 | 30.0, 114.4 | 5.6, 90.0 (89.98) | 9 of 10, 0 |
| | 90 | 30.0, 119.4 | 0.6, 90.0 | 10, 1 |
| | 120 | 30.0, 149.4 | 0, 120.0 (his own) | 10, 10 |
| the Flashman, sustained (one cycle struck) | 0 to 120 | as one pull | as one pull | as one pull |

A hit at 90 exactly is refused whole; the Mech then cools a little
between the projectiles four ticks apart, and each later projectile tops it
back up to 90, which is the 0.56 to 0.60 let in at 90 (the cooling over the
cycle's 36 ticks): never past 90. Under sustained fire from
cold the target sits at 90 and every projectile tops it up there (104.4
of the 150 carried let in), where before it reached 135.6 and, from 60,
195.6. At 120 the Mech's heat is its own and the flamer adds nothing. Under
the rule before the trials repeat D9's 30 a pull exactly.

### Over the corpus

`flamer_heat::the_flamer_cap_over_the_corpus`: every mission scene whose
player or AI carries a flamer (9 of the 108, a Flashman each: dou1, gra3,
gra5, iva2, sig3, sig4, sol5, spa2, spa3; the other 99 carry none, so
nothing there can be capped), 60,000 ticks, the player walking and firing
his first weapon (`mission_fight`'s pilot), MEDIUM, the effect radii
bound, once under each rule; the two flights part at the first hit the cap
cuts. Under the rule before, "cut" counts the hits the 90 would have cut.

| run | flamer hits on the player: carried, let in, cut, refused | on AI: carried, let in, cut | the player's peak, ticks over 90, over 100 (before / after) |
| --- | --- | --- | --- |
| throttle 1.0, before | 64 hits: 192.0, 192.0, (55), (52) | 10 hits: 30.0, 30.0, (0) | 144.7, 119,023, 53,160 |
| throttle 1.0, after | 64 hits: 192.0, 97.3, 34, 11 | 10 hits: 30.0, 30.0, 0 | 102.6, 68,469, 2,164 |
| throttle 0.6, before | none | 20 hits: 60.0, 60.0, (0) | 109.0, 30,147, 2,769 |
| throttle 0.6, after | none | 20 hits: 60.0, 60.0, 0 | 109.0, 30,147, 2,769 |

**Where it binds**: at full throttle the player walks into the Flashmen of
iva2, sol5 and spa3. On spa3 every one of the 28 flamer hits he took found
him at or above 90 under the rule before (his own weapon holds him there),
and his heat reached 144.7 and stayed over 100 for 49,109 ticks; with the
cap 29.2 of the 84.0 got in, his peak was 102.3 (his own weapon's) and he
spent 192 ticks over 100. iva2: 125.7 to 102.3, 2,500 ticks over 100 to
421, 42.3 of 78.0 let in. sol5: 25.7 of 30.0, peak 101.4 either way. **On
AI Mechs it never binds** in these runs: every flamer hit on an AI (gra3's,
sol5's and spa3's Flashmen on other AI) found it below 87, and no AI passed
90 under either rule. The player's peaks just over 100 in the other scenes
are his own weapon's (unchanged by the rule, and by design: a Mech passes
90 by its own doing).

### His stage 11 spa3 flights

His eight spa3scn1 flights on `wave5-stage11.exe` (seven Enhanced, one
Classic, 2026-10-23 19:58 to 20:17), each replayed as recorded (made at
`RULE` 64, so uncapped: every checkpoint matches, and the replay's tally
counts the flamer hits the 90 would have cut) and as a copy at `RULE` 65
with the cap (its ruleset's version word set to 65 and the cap's byte, 90,
appended, which is what `encode_ruleset` writes for the same rules):

| flight | flamer hits on him (would be cut, refused) | at 65 |
| --- | --- | --- |
| c 20:17:08 (Classic) | 10, 30.0 heat (5, 4) | drifts at 44.0 s, the first cut hit; 17.4 of 30.0 let in |
| e 19:58:11 | none | every checkpoint matches |
| e 19:58:50 | 99, 297.0 heat (59, 54) | drifts at 75.0 s; then its own fight (59 hits, 155.7 of 177.0 let in) |
| e 20:03:15 | none on him; 2 on an AI, uncut | every checkpoint matches |
| e 20:04:25 | none | every checkpoint matches |
| e 20:07:58 | 10, 30.0 heat (2, 1) | drifts at 31.0 s; 24.2 of 30.0 let in |
| e 20:09:24 | none | every checkpoint matches |
| e 20:10:26 | none | every checkpoint matches |

So in three of his eight flights the cap would have held a Flashman's
flamer off him, and in his 19:58:50 flight more than half of the 99 hits he
took found him at or above 90 already. Where the cap does not bind, the
flight is the same to the tick. A replay past its drift is the recorded
inputs in a different fight, so its later counts are not his.

## D10b: the PPCs

Asked whether the PPCs' 3.5 a bolt (and the nuke's 50) should be capped
too, the owner: "Yes, cap them at 90 if so also. The nuke, no, if you get
caught in a nuke, that's probably it for you." Asked whether 90 should be
lower so a flamer cannot force a shutdown on its own: "No, 90 is good as
forcing a thermal shutdown is a valid strategy, and at 90 if the player
being hit with the flamer knows what they're doing, they'll stop firing
heat generating weapons and override the shutdown, then reposition to get
out of harm's way." So the same cap at 90, under the same `RULE` 65 byte
(the rule was not yet flown, and no recording at 65 exists to replay
otherwise), now covers weapon type 6 as well as 8. Nothing in a hot file
moved: the impact loop already hands every payload through
`FlamerHeat::admit`.

### Per trigger pull, a PPC alone and with a flamer

`flamer_heat::the_player_s_ppc_at_each_heat` (D10's trial on dou1scn1, the
target held at the start heat until the first capped hit and stood in its
place every tick so no later bolt misses it). A PPC fires once a press and
does not repeat on a held trigger, so "sustained" presses it every other
tick for 1,810 ticks: four bolts at its recycle. With a flamer the
trigger alternates between the two every tick.

| loadout, how long | start | before: let in, peak | after (90): let in, peak | after: hits cut, refused |
| --- | ---: | --- | --- | --- |
| PPC, one bolt | 0 / 60 / 85 | 3.5 each; 3.5 / 63.5 / 88.5 | the same | 0 |
| | 90 | 3.5, 93.5 | 0, 90.0 | 1, 1 |
| | 120 | 3.5, 123.5 | 0, 120.0 (its own) | 1, 1 |
| PPC, sustained (4 bolts) | 0 / 60 / 85 | 14.0 each; peaks 3.5 / 63.5 / 88.5 | the same (it cools between bolts) | 0 |
| | 90 | 14.0, 93.5 | 10.5, 90.0 | 1, 1 |
| | 120 | 14.0, 123.5 | 0, 120.0 | 4, 4 |
| PPC and flamer, one pull | 0 | 33.5, 31.6 | 33.5, 31.6 | 0, 0 |
| | 60 | 33.5, 91.6 | 31.9, 90.0 (89.98) | 1, 0 |
| | 85 | 33.5, 116.6 | 6.9, 90.0 (89.98) | 10, 0 |
| | 90 | 33.5, 121.6 | 1.9, 90.0 | 11, 1 (the bolt) |
| | 120 | 33.5, 151.6 | 0, 120.0 | 11, 11 |
| PPC and flamer, sustained (4 bolts, 90 flamer hits) | 0 | 284.0, 249.8 | 124.2, 90.0 (89.98) | 59, 1 |
| | 60 | 284.0, 302.6 | 71.3, 90.0 (89.98) | 78, 1 |
| | 85 | 284.0, 325.1 | 48.9, 90.0 (89.98) | 86, 1 |
| | 90 | 284.0, 330.1 | 43.9, 90.0 | 87, 2 |
| | 120 | 284.0, 373.7 | 0.25, 120.0 | 94, 90 |

A bolt only binds on a Mech above 86.5; together the two hold the target
at 90 as the flamer alone did (the 0.25 let in from 120 is a flamer hit
after the target had cooled below 90 near the end).

### Over the corpus

The census now flies every scene carrying a flamer or a PPC (50 of the
108; the other 58 carry neither), 60,000 ticks, `mission_fight`'s pilot,
MEDIUM, under each rule. PPC hits (the rule before's "cut" counts the hits
the 90 would have cut):

| throttle | PPC hits on the player: before (would cut, refuse) | after (cut, refused, let in of carried) | PPC hits on AI, either rule |
| --- | --- | --- | --- |
| 1.0 | 104, 364.0 heat (32, 27) | 102: 25, 19, 278.7 of 357.0 | 183 / 181, never cut |
| 0.6 | 70, 245.0 heat (15, 13) | 69: 16, 14, 187.3 of 241.5 | 158 / 152, never cut |

The PPC binds on the player only where his own weapon already has him near
90 (gra2, lut2, lut6, mcc7, rog1, sol2, sol5, sol6 and sur1 at full
throttle; gra3, iva5, mcc6, mcc7, mou1, rog1, sol6 and sur1 at 0.6); no PPC hit on an AI found it above 86.5 under either rule. The
flamer's figures are D10's. The player's peak over the 50 scenes at full
throttle is 105.8 after (his own weapon's) and his ticks over 100 fall
from 68,631 to 14,097, flamer and PPC together.

### His stage 11 flights

All 36 of his stage 11 flights (every `wave5-stage11-*` folder) replay as
recorded, every checkpoint matching. PPCs hit him in ten of them (bet3 Classic
20:14:41 and Enhanced 20:11:48, gra3 20:36:14 and 20:39:37, out2 21:02:30,
sol1 21:16:38 and 21:20:12, wol1 20:52:41, 20:55:31 and 20:57:24: 1 to 9
bolts each), and in none at a heat the 90 would cut; PPC hits on AI
Mechs (bet3 20:11:48, sol1 21:16:38, 21:20:12 and 21:22:10, Classic sol1
21:22:51) are never cut either. Replayed at `RULE` 65
(the recording's ruleset word raised and the cap's byte appended), all
twelve with a PPC hit match every checkpoint: **no flight parts from its
recording for a PPC**. The three that part are D10's spa3 flamer flights,
at the same ticks (44.0 s, 75.0 s, 31.0 s).

## Consequences

- A Flashman's flamer can take a Mech to 90 and hold it there, never past;
  at 90 the Mech is ten past the overheat latch, so a long burn still
  commits it to a shutdown six seconds after it crosses 80 (the latch's
  own rule, unchanged), but no flamer takes it into the severe band. The
  owner keeps it so: forcing a shutdown is a valid strategy, and a pilot
  who stops firing and overrides can get clear.
- A PPC's bolt is held to 90 the same way; it binds only on a Mech already
  above 86.5.
- A Mech above 90 by its own weapons takes no flamer or PPC heat until it
  has cooled below 90.
- The player's flamer and PPC are capped on the AI the same way. In the
  census no flamer or PPC hit on an AI came near the cap.
- The nuke's 50 stays whole (the owner: "if you get caught in a nuke,
  that's probably it for you").
- The soak, which flies lut4 (no flamer, no PPC hit), and every recording
  made before version 65 are unchanged; the self-test pictures are
  unchanged.
