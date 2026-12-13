# ADR 0204: Launchers fired together add up, Enhanced

- Status: **Built**, 2026-11-13 (round twenty-two's lane weapons, after
  the second draft of item 14's proposal). **Unflown.** `RULE` 101,
  Enhanced only; Classic keeps the original's spawner.
- The owner's words (2026-11-13, on the second draft's judgement calls):
  "The LRM 5 stays strong for it's weight on it's own. That's fine.
  Several launchers fired together should actually stack up correctly,
  not do less than their sum in enhanced mode. Lets fix that."

## In short

**Under Enhanced, each launcher's splash is what it would be fired
alone, and a volley's is the sum of its launchers'.** What is drawn, lit
and heard stays the original's. Every launcher alone is unchanged to the
bit, so every single-launcher figure in `docs/BALANCE_PROPOSAL_RANGE.md`
stands; a volley now does the sum of its launchers within the harness's
noise (*Before and after*). Classic, every recording made before `RULE`
101 and `MERCS_SPLASH_CROWD=shared` keep the original's one crowd.

## What the original does

The effect spawner (16-bit `0x10011EA8`) puts every spawn of an index
through two tests before it places a card:

1. **The crowd** (`0x10012218`): a fourth live effect of the index within
   500 units (5 m) of the point is refused (`CROWD_LIMIT` 3 of
   `CROWD_RADIUS`, `mercs_sim::effects`). Muzzle flashes and records with
   the exempt flag (`0x2`: the flamer's fire, the Arrow IV's impact, the
   nuke) skip it.
2. **The slots**: the world binds each index a fixed number of slots (eight
   for the missile impact, six for the PPC's,
   `docs/formats/bwd-effect-bindings.md`), and a spawn with none free is
   refused.

Neither test asks who fired. A missile's impact (effect 3) splashes 7.41
points into a Mech in reach over its 253 ticks, a PPC's (effect 6) 16.96,
and a refused card splashes nothing (ADR 0199, *The splash*). One
launcher's salvo is capped by its own ripple: an LRM 20's twenty missiles
arrive while its first three bursts live, so it places three. Launchers
fired together share the one crowd, so their later bursts are refused:
measured under Enhanced (`volleys_of_equal_tonnage`, the second draft),
two LRM 10s fired together did 64.47 a volley on a standing Mech where
each alone does 54.47, and five LRM 5s 47.24 where each alone does 27.24.

## The rule

**`SplashCrowd::PerLauncher`** (`mercs_sim::splash_crowd`, Enhanced's
column):

- A shot's impact still goes to the original's spawner, unchanged
  (`EffectPool::spawn_on`), so the cards, their slots, the bursts of
  debris after them, their lights, their sounds and their draws from the
  shared stream are the original's.
- **Its splash is decided per launcher** (`EffectPool::spawn_from`). A
  launcher is the shot's source and the weapon slot it left from
  (`FiredShot::slot`, noted beside the projectile pool's entry by
  `ProjectilePool::spawn_from`). The spawn is put to the spawner's two
  tests again, against that launcher's own live splashes alone: a fourth
  of the index within 5 m is refused, and it takes the first slot bound to
  the index that none of its own holds, or is refused. Where both pass, a
  `LaunchedSplash` is placed at the point for the record's life, reaching
  as far as that slot's model, whether or not the card was drawn.
- The card, where one was drawn for such a spawn, carries the launcher
  (`Effect::launcher`) and splashes nothing itself. Each tick the
  launchers' splashes are merged into the cards' by the slot each holds
  (`EffectPool::advance`), so a launcher firing alone has its splashes
  come in the turns its cards' did, with the same location draws.
- **Which records**: those that splash and that the crowd test governs
  (`EffectPool::carried_by_launcher`): the missile impact 3, the PPC's 6,
  the torpedo's 34, and the damaging records no weapon selects. Not the
  Arrow IV's 35 or the nuke's 22 (exempt already), not the flamer's fire
  (exempt, and set on the Mech it struck), not a death or a wreck's fire,
  which no launcher fires.
- **Whose shots**: every launcher's, the player's, an AI's at him, another
  pilot's in a net game (the server's runtime runs the rule from the
  welcome's ruleset; the clients draw the original's picture as before).

**Why this form.** The brief offered two readings: the crowd counted per
firing launcher, or a refused burst's damage landing while its picture
stays capped. The choice went by what reproduces each launcher alone to
the bit and adds volleys exactly:

- **The crowd counted per launcher, every burst drawn**, adds volleys up
  only while the index's slots last, and they are few. Five LRM 5s fired
  together want fifteen bursts at once against eight slots, so seven would
  still be refused, and the volley would fall short of its sum (and three
  launchers of an LRM 15 or 10 too). It would also draw more bursts in one
  place than the original ever drew.
- **Every refused burst's damage landing** would lift the cap from a
  single salvo: an LRM 20's seventeen refused bursts would splash, 168
  points a salvo on a standing Mech rather than 42.24, and every
  single-launcher figure in the proposal would move.
- **Each launcher's splash as if it fired alone, the picture the
  original's**, keeps the cap on a launcher's own salvo (its own crowd and
  its own copy of the slots) and lifts it between launchers. Where one
  launcher fires alone the two tests see exactly what the original's do,
  so it places the same splashes in the same slots and the same order:
  the same bits (`one_launcher_alone_splashes_as_the_original_to_the_bit`).
  A volley's splashes are its launchers' alone, tick by tick
  (`a_volley_splashes_the_sum_of_its_launchers_alone`), past the eight
  slots too (`five_launchers_add_up_past_the_index_slots`).

So it is the second reading made exact: a refused card's splash lands,
but only where its own launcher would have placed it alone.

**Not a classic path.** The recovered spawner (`spawn`, `spawn_on`) and
the projectile pool's creator are unchanged; the departure is a wrapper
and a ledger beside them, and the original's rule runs whenever no
launcher is handed over, which the runtime does only under the rule.

## Plumbing

`Rules::splash_crowd` (`mercs_campaign::ruleset::SplashCrowd`): `Shared` in
Classic's column, `PerLauncher` in Enhanced's; one byte at `RULE` version
101 after 100's (`RULESET_VERSION` 101): a career saved before it takes its
column's, a recording before it replays the original's one crowd. The save
fixture's fingerprint `0x7f23_116a_9264_fa6a`; the client's recording
fixtures cut one byte more; `appended_since` 101 => 1; the footing's
distance 57 from 101. `FlightRules::splash_crowd` onto
`MissionRuntime::splash_crowd` in the session's `configure` (its line
"splash crowd: ..."); the shell's `Overrides` and `Shell::set_splash_crowd`;
`MERCS_SPLASH_CROWD=shared|original|classic|off` or `launcher|per-launcher|on`;
`preset_restart`'s votes, restart and lever list; the standard run's
old-rule sets share one crowd; `Launch-WorldReview.ps1`'s Classic block
and `census960.ps1`'s Classic set. The options page's row under Combat,
beside the missile rows: "Launchers fired together each splash in full, as
each would alone (off: their bursts share one crowd and a volley splashes
less than its sum, as the original)". The protocol is unchanged: the
welcome's ruleset carries the byte, and nothing drawn changes.

## Before and after

With item 15's harness (`mercs-session`'s `locked_lrms`, ADR 0199): the
mission assembled as the client assembles it under each column's flight
rules, the player mounting the launchers from their records; standing
against four target weights, four facings, two lines and two saved random
states (192 salvos a row); in a fight, a Jenner and a Timber Wolf walking
at 14.5 m/s closing, opening and crossing (the mean of the three). Run at
`f7bed130`, release, logs in `<lane-scratch>\weapons\rule101\`; no
control missed (every direct hit an impact on the target, the splash 7.5/256
a tick for every burst and Mech the sweep paired).

**Each launcher alone is unchanged, to the bit.** `salvo_totals_by_launcher`
under Classic and Enhanced, every one of the 13 launchers the proposal
weighs: all 620 result lines are identical to the run before the rule
(`87d59de2`, `<lane-scratch>\weapons\salvo\`), every count and every
figure. A few, points a salvo, standing and in a fight, Enhanced:

| Launcher | Standing, before | after | Fight, before | after |
| --- | ---: | ---: | ---: | ---: |
| LRM 20 | 42.24 | 42.24 | 52.97 | 52.97 |
| LRM 15 | 59.47 | 59.47 | 59.36 | 59.36 |
| LRM 10 | 54.47 | 54.47 | 51.01 | 51.01 |
| LRM 5 | 27.24 | 27.24 | 25.58 | 25.58 |
| SRM 6 | 41.65 | 41.65 | 34.96 | 34.96 |
| PPC | 31.96 | 31.96 | 22.28 | 22.28 |

**A volley is the sum of its launchers alone.** `volleys_of_equal_tonnage`
flies each set's volley (every launcher opened in one tick by the alpha
strike) under `enhanced-shared` (Enhanced with `MERCS_SPLASH_CROWD=shared`,
the column before the rule) and under Enhanced, and under Enhanced each
launcher of the set alone from the same mounts, ranges, courses and random
states. The `enhanced-shared` column's 238 result lines are identical to
the second draft's run (`096f89bd`, `<lane-scratch>\weapons\draft2\`).
Points a volley:

| Set | Standing, before | after | sum alone | Fight, before | after | sum alone |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| One LRM 20 | 42.24 | 42.24 | 42.24 | 53.0 | 53.0 | 53.0 |
| Two LRM 10s | 64.47 | 108.95 | 108.94 | 75.5 | 102.0 | 102.0 |
| Five LRM 5s | 47.24 | 136.18 | 136.20 | 57.9 | 127.9 | 127.9 |
| Two LRM 15s | 74.47 | 118.95 | 118.94 | 77.3 | 118.7 | 118.7 |
| Two SRM 6s | 61.06 | 83.30 | 83.30 | 62.9 | 70.4 | 70.4 |
| Three SRM 4s | 46.24 | 90.71 | 90.72 | 49.3 | 71.0 | 71.4 |
| Six SRM 2s | 46.24 | 112.95 | 112.92 | 37.8 | 73.8 | 73.5 |

Standing, every volley is its launchers' sum to the rounding of the
per-launcher figures (five LRM 5s place fifteen bursts a volley, the
original's spawner drawing three of them). In a fight the volleys of
guided launchers match the sum to the tenth; the unguided SRMs, aimed by
the pilot and scattered by the shared stream, sit within half a per cent,
the scatter's noise (their launchers alone already differ by that much
from one another: an SRM 2 12.0 to 12.5). The drawn picture is the same
before and after: the volley rows report the same cards placed and refused
in both columns (five LRM 5s: 576 placed, 4,224 refused).

**Classic is unchanged**: its column keeps the shared crowd, and its 178
result lines in `salvo_totals_by_launcher` are among the identical ones.
The 11 standard replays and the soak (`0x59a0704d2ca632d2`) are unchanged
(`lane-sp-check`, at `f7bed130`), as is `mercs-app`'s `mission_fight` (5
of 5), which flies no flight rules (memory `fight-suites-fly-no-flight-rules`).

## Consequences

- **The proposal's single-launcher figures stand** and are now a set's
  too: under Enhanced, equal tons of one launcher fired together do what
  the launchers do one by one, so a launcher's share of the line is its
  share in any number. The second draft's "together" figures (ten tons of
  LRMs 53 to 76 a volley in a fight) describe the rule before.
- **Many small launchers are as strong as one alone, per ton.** Five LRM
  5s now do 127.9 a volley in a fight against an LRM 20's 53.0 for the
  same ten tons: the LRM 5 places three bursts with its five missiles, and
  now so does each of five. The owner kept the LRM 5 strong "on it's own";
  in numbers it is the same per ton (`notes\questions.md`, *weapons, fifth
  agent*).
- **The AI's volleys at him add up too**, as every launcher's: an AI Mech
  with several launchers hits harder under Enhanced than before.
- **Four PPCs or more fired at one Mech** now add up as well (three bursts
  of the PPC's effect already lived together).
- **Damage from bursts not drawn**: a big volley splashes from up to every
  launcher's three bursts while the original's spawner draws three in one
  place. Drawing more would need more slots than the world binds; the
  picture is left as the original's.
- **A net game**: the server's runtime runs the rule from the welcome's
  ruleset; clients draw the original's picture as before, so nothing on
  the wire changes.
- **The cost**: a launcher's live splashes are a short list beside the
  pool (at most eight an effect a launcher), tested on each impact and
  stepped each tick; none under the original's rule.
