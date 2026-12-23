# Balance proposal: every weapon by its effective range, under Enhanced

- Status: **answered and built**, 2026-11-14: his answers (checklist 22,
  `2f6f540f`) are L-B, S-A, P-B, G-A and the LRM 5 kept, built under
  `RULE` 103 ([ADR 0205](decisions/0205-weapons-paced-by-their-range.md),
  round twenty-four's lane weapons-rows; unflown), and R-B, his fall-off,
  as its own item later (reach untouched, the five short autocannons'
  rounds with it). Until then: **proposed, second draft**, 2026-11-13
  (evening), for the owner. The first draft (`3b8fe1ac` to `c8ffb09a`) went back with his
  notes (`18f3ddcf`). No weapon record changes. One rule it found is
  built since, on his word of the same evening: **under Enhanced,
  launchers fired together add up** (`RULE` 101, [ADR
  0204](decisions/0204-launchers-fired-together-add-up.md); *Launchers
  fired together*), so every figure a launcher below is a set's too.
  Round twenty-two's lane weapons, item 14 of design plan. His
  words that opened it, after checklist 20: "Weapon further rebalancing.
  LRMs cycle too quickly now, effective weapon range of all weapons needs
  to be considered and factored in for damage values, cycle times, DPS,
  etc."
- Scope: **Enhanced only.** Classic stays as recovered, his answer.
- Measured against Enhanced as built: [ADR 0176](decisions/0176-enhanced-weapons-rebalanced-record-by-record.md)
  (`RULE` 96, `WeaponPace::Rebalanced`) and [ADR 0199](decisions/0199-locked-lrms-against-dumbfired.md)
  (`RULE` 100, the seeker's lead). Every "fight" figure is the lead's.
  Baseline `fleet/weapons` at `18f3ddcf`.

## What changed since the first draft, and why

His answers to the first draft (checklist 21 and his notes in it,
2026-11-13), in his words:

- "I want to keep the splash damage from missles and PPCs as is, we'll
  rebalance based on the other values that we can adjust (cycle time,
  damage, etc)." On the first draft's eighth: "feels excessive. I'm
  willing to go half at most, any other balance adjustments should be made
  elsewhere." Buildings and scenery keep the original's splash.
- "The different cycle times for the different LRM launchers matters, I'm
  inclined to suggest that we align them more closely with the original."
- The SRMs and Streaks at tabletop's heat a salvo: "That seems reasonable
  to me. Yes."
- The AC/20 at 4.0 s and the LB-X AC/10 at 3.5 s: "Hmm. Maybe. This feels
  like we're pulling them in too close again."
- "Their reach is supposed to be double their specified range with damage
  fall-off to 0 at that double distance, right?"
- "Classic as recovered."
- "There are other levers that we can pull here, so lets consider this
  more first."

So this draft:

1. **Keeps the splash whole in every first option.** The half splash, on
   Mechs and vehicles only, comes last in each family as the bounded
   lever. The eighth is withdrawn.
2. **Gives each LRM a cycle of its own, from the original's.**
3. **Answers the reach question from the code**: there is no fall-off,
   and the reach is not twice the offered range (*Reach and fall-off*).
   His rule is offered as an option with its cost.
4. **Measures two things the first draft did not.** Identical launchers
   fired together shared one target's splash, so a single launcher's
   figure a ton was the most its tons could do; on his word that is built
   away under Enhanced (`RULE` 101), and a launcher's figure is now a
   set's (*Launchers fired together*). And a salvo's ripple, the ticks
   between its missiles, decides how many bursts it places: a record
   lever that orders the LRMs by size without touching the splash
   (*LRMs*).
5. **Rereads the PPC.** ADR 0176 raised the bolt from 10 to 15 counting
   no splash. With the splash counted, the recovered bolt puts it in line.
6. **Takes the SRMs' and Streaks' tabletop heat as decided**, and works
   their cycle around it.
7. **Leaves the AC/20 and LB-X AC/10 by default**, after his "pulling them
   in too close again".

Still standing from the first draft: every measured salvo (*The splash,
measured*), the census of every record by range, the yardstick and its
line of 11.97, and the five-fight sensitivity table (the model's two
numbers move the line, not the verdicts; at `18f3ddcf`). Gone: the splash
rule at an eighth, one 5.0 s cycle for every LRM, and the guns' cycles as
the recommendation.

## In short

- **Reach.** Nothing falls off. A shot does its record's full damage
  wherever it strikes until its life runs out, then vanishes without a
  burst. The offered range only tells the AI, the lock and the HUD where
  to fire. Reach runs from 0.83 to 2.8 times the offered range, by
  family: the lasers and PPCs about twice and more, the autocannons,
  missiles and Gauss rifle a little past it, five autocannons short of it.
- **Launchers fired together add up** (built, `RULE` 101, his word).
  Before it, identical launchers fired together placed about the bursts
  one of them would: two LRM 10s did 75.5 in a fight against twice one LRM
  10's 102.0, five LRM 5s 57.9 against 127.9. Under Enhanced now each
  launcher's splash is its own, and the volleys measure 102.0 and 127.9;
  one LRM 20 does 53.0.
- **LRMs.** The original's own cycles (15.2, 13.8, 12.5 and 9.2 s; Classic
  flies them) with the splash whole put the LRM 20 on the line (1.06) and
  the smaller launchers over it, the LRM 15 out-damaging the LRM 20 as in
  the original. Ripple the LRM 15 and 10 as the LRM 20 ripples and each
  salvo goes by its size again: 53.0, 46.0, 34.7 and 25.6 points in a
  fight for the LRM 20, 15, 10 and 5, the LRM 15 at 1.36 and the LRM 10
  at 1.49 of the line. The LRM 5 stays high (3.05), two tons that place
  three bursts, and since `RULE` 101 five of them fired together sit there
  too (question 6).
- **SRMs and Streaks**, at tabletop's heat: 1.6 to 2.6 times the line at
  MechWarrior 5's cycles, 1.1 to 2.0 at the original's.
- **PPCs.** The recovered bolt (10; the Clan ER PPC 15) puts the PPC at
  1.12 and the ER PPC at 1.00 of the line, splash and all. Today's 15 sits
  at 1.45 and 1.29.
- **Guns.** The AC/20 reads under the line (0.73) and the LB-X AC/10 over
  it (1.32); left as he approved them unless he wants them moved.

**Recommended, with no splash change**: the LRMs at the original's cycles
with the ripple (L-B), the SRMs and Streaks at the original's cycles with
tabletop's heat (S-A), the PPCs at the recovered bolt (P-B), the guns as
approved (G-A), reach as it is (R-A) with the five short autocannons' rounds
living to their band. *The sets* has every weapon's figure under it, and
under the half splash beside it.

## Reach and fall-off

**No.** In this game a shot does the damage its record gives it wherever
it strikes, from the muzzle to the end of its life, and then it is gone.
Nothing falls off, under Classic or Enhanced. A weapon has three numbers,
and the code reads them like this:

1. **The offered range** is the record's `+0x50`, `maximum_range_units`
   (`crates/mercs-sim/src/weapons.rs:109-126`): BattleTech's long range at
   30 m a hex (`docs/behavior/weapons-and-projectiles.md:681-727`). The
   Enhanced HUD's weapons table prints it as the weapon's range and turns
   the row yellow when the target stands past it
   (`crates/mercs-client/src/enhanced_hud.rs:2298`, `:2324`). The AI's
   weapon choice reads it (`crates/mercs-sim/src/mission_runtime.rs:9219`),
   as do the AI's alpha strike (`:9305`), the missile lock (`:5499`, through
   `weapons.rs:347-349`) and the reticle (`crates/mercs-app/src/hud.rs:632`).
   **The player's trigger never reads it**: a pilot can fire any weapon at
   any distance.
2. **The reach** is speed times lifetime (`weapons.rs:294-302`). A shot
   counts its life down every update (`crates/mercs-sim/src/projectiles.rs:1690-1691`,
   less the cadence overshoot at the muzzle, `:355-365`). When the life
   runs out before it strikes anything, the pool drops it with no damage
   and no burst (`:1875-1877`; the original's death without its effect,
   `:1571-1580`). So a missile or PPC bolt that dies of age splashes
   nothing either.
3. **The damage** is copied onto the shot as it leaves (the field at
   `projectiles.rs:169-170`, set at the spawn, `:1347`) and handed on
   unchanged at a hit (`:1848-1859`; the ground, `:1861-1874`).
   A Mech takes it through the damage dispatcher (`mission_runtime.rs:17052`,
   `deliver` at `:12486-12527`), a building through `damage_static`
   (`:16910-16916`). Nothing on that path reads the distance flown or the
   shot's age.

Enhanced moves reach in two places only. The retiming flies the PPCs and
Gauss rifles three times as fast for a third of the life, so the reach is
the same (`weapons.rs:1113-1120`, ADR 0105). The balance pass offers the
Gauss rifle to its reach (`:1106-1108`, ADR 0176).

**The reach is not twice the offered range.** It is whatever the record's
speed and lifetime make it (`balance_census::every_record_by_effective_range`):

| Weapon | Offered m | Reach m | Reach / offered |
| --- | ---: | ---: | ---: |
| Medium laser | 270 | 507 | 1.88 |
| Large laser | 450 | 1,014 | 2.25 |
| ER large laser | 570 | 1,014 | 1.78 |
| Small, medium, large pulse laser | 90, 180, 300 | 202, 403, 809 | 2.24, 2.24, 2.70 |
| PPC, ER PPC | 540, 690 | 1,500 | 2.78, 2.17 |
| AC/2, AC/5, AC/10, AC/20 | 720, 540, 450, 270 | 794, 694, 593, 446 | 1.10, 1.29, 1.32, 1.65 |
| Ultra AC/5, LB-X AC/10 | 600, 540 | 497, 593 | 0.83, 1.10 |
| Clan LB-X AC/2 and AC/5, Clan Ultra AC/2 and AC/5 | 900, 720, 810, 630 | 794, 694, 695, 596 | 0.88, 0.96, 0.86, 0.95 |
| Gauss rifle | 968 (the record offers 1,820) | 968 | 1.00 |
| LRMs | 630 | 724 | 1.15 |
| SRM 4 and 6, Streak SRM 2 | 270 | 380 | 1.41 |
| SRM 2 | 270 | 543 | 2.01 |

What he describes is the later games' rule (MechWarrior Online's and
MechWarrior 5's): full damage to a weapon's range, then less, down to
nothing at a maximum beyond it. This game never had it. Three ways to go:

- **R-A. Leave it** (recommended for this pass). The band is where the AI
  fights and what the HUD reads. A pilot who knows can fire past it at full
  damage, to 1,014 m with a large laser and 1,500 m with a PPC; an
  autocannon's round dies a little past its band.
- **R-B. His rule, Enhanced's fall-off.** A direct hit does its full damage
  to the offered range, then a straight line down to nothing at twice it.
  **Built 2026-12-24 as `RULE` 160** ([ADR
  0335](decisions/0335-damage-falls-off-with-distance-and-the-ai-answers.md)),
  with a PPC's splash fading too and every lifetime as it was.
  What it costs:
  - a `RULE` (a save byte, a lever, the options page's row) and one change
    on the hit path: the distance the shot has flown scales its damage
    before the dispatcher. The shot already carries its age
    (`projectiles.rs:167`), so the distance is its speed times that for a
    straight shot; a steered missile would need its muzzle point carried;
  - new lifetimes: every weapon whose round dies before twice its band
    must live to it (every autocannon, the LRMs and SRMs, the Gauss rifle,
    the medium and ER large lasers). Those that outlive it (the PPCs, the
    large and pulse lasers) can keep their life and do nothing past it;
  - the splash stays whole, as he asks, so a missile or PPC burst at 1.9
    times the band still does its 7.41 or 16.96. Missiles, mostly splash,
    would hardly feel the rule;
  - the AI fires only inside its band (`mission_runtime.rs:9219`, `:9305`),
    so the fall-off is the player's alone;
  - the yardstick changes with it. Crossing a second band at 20 m/s at
    half damage on average is worth the band over 40 m/s of full-damage
    fight time: 6.8 s more for a medium laser (on its 29), 18 s for an
    AC/2 (on its 52). The long-ranged weapons gain most, the line moves,
    and I would rebuild every table under the rule before choosing a
    record by it.
- **R-C. Reach to twice the band, no fall-off.** Lifetimes only, full
  damage to twice the band: an AC/2 hits for its full 2 at 1,440 m, for
  the player alone. Not recommended.

**Five autocannons are offered past their reach**: the Ultra AC/5 (600 m
offered, its round dies at 497), the Clan LB-X AC/2 (900 against 794) and
AC/5 (720 against 694), and the Clan Ultra AC/2 (810 against 695) and AC/5
(630 against 596). The AI fires them at Mechs they cannot reach, as it
fired the Gauss rifle before ADR 0176. Two fixes:

- **(a) Offer each to its reach**, the first draft's, as ADR 0176 did the
  Gauss rifle. The HUD then reads 497 for the Ultra AC/5.
- **(b) Let the round live to its band** (recommended). Each lifetime
  rises 4 to 21%, the HUD keeps tabletop's figure, and R-B would need it
  anyway. On the yardstick the Ultra AC/5 moves from 0.98 to 1.11; the
  four Clan guns (1.27 to 1.48 today) move to 1.39 to 1.53, their Clan
  tonnage's lead as before.

## The yardstick, kept

The first draft's, unchanged. **Damage a fight per ton** is a weapon's
sustained damage a second per ton of weapon plus the single heat sinks it
needs to fire without stopping (a sink sheds 0.138 heat a second,
`docs/behavior/heat.md`), times the seconds its target is in range in a
fight: two Mechs close at 20 m/s from beyond every weapon's reach to 90 m,
then trade for 20 s, so a weapon whose range is R (its offered range, cut
to its reach where the round dies first) fights for (R - 90) / 20 + 20
seconds. **The line** is the median of the approved weapons with no
splash (the standard, ER and pulse lasers, the autocannons and the Gauss
rifle as ADR 0176 built them): **11.97 a ton**. Within about a fifth of it,
0.8 to 1.25, is in line. A figure called a **share** below is a weapon's
damage a fight per ton over the line.

**A launcher's salvo is its measured one, splash and all**: standing, and
**in a fight**, the mean of a Mech walking at 14.5 m/s closing, opening
and crossing, locked with the lead for a guided launcher and led by the
pilot for an unguided one.

## Launchers fired together

**Built: under Enhanced they add up** (`RULE` 101, [ADR
0204](decisions/0204-launchers-fired-together-add-up.md)). His word on
this draft: "Several launchers fired together should actually stack up
correctly, not do less than their sum in enhanced mode. Lets fix that."

**What it was.** The spawner refuses a fourth live burst of one effect
within 5 m of a point (`CROWD_LIMIT`, `mercs_sim::effects`), **whoever
fired it**, and a refused burst splashes nothing. So the splash a Mech
took from missiles was capped at the target, about three bursts at a time,
and identical launchers fired together placed about the bursts one of
them would: their direct hits added up, their splash hardly did. Ten tons
of LRMs fired together did 53 to 76 a volley in a fight however they were
split, where the single-launcher figures promised 53 to 128.

**What it is.** Each launcher's splash is now counted among its own, as
if it fired alone (its own three bursts within 5 m and its own copy of
the effect's slots), and the bursts drawn stay the original's. Measured
again with the same harness (`volleys_of_equal_tonnage`, Enhanced, the
same targets, ranges and courses, each set opened by the alpha strike,
and each launcher of a set fired alone beside it), points a volley:

| Set | Tons | Direct | Standing: before | after (sum alone) | Fight: before | after (sum alone) |
| --- | ---: | ---: | ---: | --- | ---: | --- |
| One LRM 20 | 10 | 20 | 42.24 | 42.24 (42.24) | 53.0 | 53.0 (53.0) |
| Two LRM 10s | 10 | 20 | 64.47 | 108.95 (108.94) | 75.5 | 102.0 (102.0) |
| Five LRM 5s | 10 | 25 | 47.24 | 136.18 (136.20) | 57.9 | 127.9 (127.9) |
| Two LRM 15s | 14 | 30 | 74.47 | 118.95 (118.94) | 77.3 | 118.7 (118.7) |
| Two SRM 6s | 6 | 24 | 61.06 | 83.30 (83.30) | 62.9 | 70.4 (70.4) |
| Three SRM 4s | 6 | 24 | 46.24 | 90.71 (90.72) | 49.3 | 71.0 (71.4) |
| Six SRM 2s | 6 | 24 | 46.24 | 112.95 (112.92) | 37.8 | 73.8 (73.5) |

Every volley is the sum of its launchers alone, the unguided SRMs in a
fight within the scatter's half a per cent. Each launcher alone is
unchanged to the bit (`salvo_totals_by_launcher`: every figure in this
document identical before and after). So **a launcher's share is now a
set's**: equal tons of one launcher fired together sit where the one
launcher does, and the tables below give one share a weapon. Classic
keeps the original's crowd; `MERCS_SPLASH_CROWD=shared` flies it under
Enhanced.

## The splash, measured

Unchanged from the first draft (`salvo_totals_by_launcher`). Every
missile's impact (effect 3) splashes 7.41 points a burst into a Mech in
reach and every PPC's (effect 6) 16.96, against a missile's 1 or 2 points
of hit. Points a salvo, Enhanced, one launcher:

| Launcher | Direct | Standing: splash | Standing: total | Bursts placed of missiles | Closing | Opening | Crossing | Fight |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| LRM 20 | 20 | 22.24 | 42.24 | 3 of 20 | 65.5 | 44.5 | 48.9 | 53.0 |
| LRM 15 | 15 | 44.47 | 59.47 | 6 of 15 | 71.9 | 51.7 | 54.5 | 59.4 |
| LRM 10 | 10 | 44.47 | 54.47 | 6 of 10 | 66.9 | 40.6 | 45.5 | 51.0 |
| LRM 5 | 5 | 22.24 | 27.24 | 3 of 5 | 33.4 | 20.3 | 23.0 | 25.6 |
| SRM 6 | 12 | 29.65 | 41.65 | 4 of 6 | 46.2 | 30.4 | 28.3 | 35.0 |
| SRM 4 | 8 | 22.24 | 30.24 | 3 of 4 | 30.8 | 20.3 | 21.1 | 24.1 |
| SRM 2 | 4 | 14.82 | 18.82 | 2 of 2 | 15.4 | 10.1 | 11.0 | 12.2 |
| Streak SRM 2 | 4 | 14.82 | 18.82 | 2 of 2 | 15.4 | 10.1 | 11.2 | 12.2 |
| Clan Streak 4 | 8 | 22.24 | 30.24 | 3 of 4 | 30.8 | 20.3 | 22.2 | 24.4 |
| Clan Streak 6 | 12 | 22.24 | 34.24 | 3 of 6 | 46.2 | 30.4 | 33.2 | 36.6 |
| PPC, ER PPC | 15 | 16.96 | 31.96 | 1 of 1 | 23.8 | 21.2 | 21.9 to 22.2 | 22.3 |
| Clan ER PPC | 22.5 | 16.96 | 39.46 | 1 of 1 | 31.3 | 28.7 | 29.4 | 29.8 |

A burst lives 253 ticks (1.4 s). How many a salvo places is the crowd
rule against the ripple, the ticks between missiles: 11 on an LRM 20, 22
on an LRM 15, 45 on an LRM 10 or 5, the 2- and 4-packs and the Clan Streak
6, 60 on an SRM 6. The LRM 20's twenty arrive inside the first three
bursts' life, so it places three. The LRM 15 and 10 place three, wait for
them to die and place three more. That is why an LRM 15 salvo out-damages
an LRM 20's, and it is the original's behaviour too.

## LRMs

**Today** every LRM fires every 4.0 s (MechWarrior 5's), and with the
splash counted they sit at 2.5 to 4.5 times the line: "LRMs cycle too
quickly now" is right. **The original's cycles** come from one rule: a
recycle of 8.0 s for an LRM 5 and 2.0 s more for every five tubes
(1,448 ticks, plus 362 a five), then the salvo's ripple, so 9.2, 12.5,
13.8 and 15.2 s for the LRM 5, 10, 15 and 20.

Each option keeps the missiles' count, their damage (1), the heat ADR 0176
gave them (2, 4, 5 and 6 a salvo) and their rounds a ton (24, 12, 8 and 6
salvos, tabletop's 120 missiles), unless it says otherwise. A share is
a launcher's alone and, since `RULE` 101, as many of it fired together.

| Option | | LRM 20 | LRM 15 | LRM 10 | LRM 5 |
| --- | --- | ---: | ---: | ---: | ---: |
| Today | cycle s | 4.00 | 4.00 | 4.00 | 4.00 |
| | salvo, fight (standing) | 53.0 (42.2) | 59.4 (59.5) | 51.0 (54.5) | 25.6 (27.2) |
| | dmg/s, fight | 13.24 | 14.84 | 12.75 | 6.39 |
| | share | 2.49 | 3.63 | 4.09 | 4.46 |
| **L-A**, the original's cycles | cycle s | **15.22** | **13.82** | **12.49** | **9.24** |
| | dmg/s, fight | 3.48 | 4.30 | 4.08 | 2.77 |
| | share | **1.06** | 1.75 | 2.19 | 3.05 |
| **L-B**, L-A and the 15 and 10 rippled as the 20 | cycle s | 15.22 | 13.82 | 12.49 | 9.24 |
| | ripple, ticks | 11 | 22 → **11** | 45 → **11** | 45 |
| | salvo, fight (standing) | 53.0 (42.2) | 46.0 (37.2) | 34.7 (32.2) | 25.6 (27.2) |
| | dmg/s, fight | 3.48 | 3.33 | 2.78 | 2.77 |
| | share | **1.06** | **1.36** | **1.49** | 3.05 |
| **L-C**, the original's ratios at 0.6, the splash halved | cycle s | 9.13 | 8.29 | 7.49 | 5.54 |
| | salvo, fight (standing) | 36.5 (31.1) | 37.2 (37.2) | 30.5 (32.2) | 15.3 (16.1) |
| | dmg/s, fight | 4.00 | 4.48 | 4.07 | 2.76 |
| | share | 1.06 | 1.55 | 1.80 | 2.35 |

**L-A, the original's cycles.** The rows drop the cycle ADR 0176 gave them
and keep its heat. The LRM 20 lands on the line (1.06) by itself: the
original's cycle for it already pays for its splash. The smaller launchers
stay over it as in the original: 1.75 to 3.05, alone or several fired
together. The LRM 15 still does more a second than the LRM 20 (4.30
against 3.48). An LRM boat fires about a quarter as often as he flew it.

**L-B, the ripple.** The LRM 15's and 10's missiles leave 11 ticks apart,
as the LRM 20's do, so all of a salvo arrives while its first three bursts
live and it places three. The cycle, first missile to first missile, stays
the original's (the recycle takes the difference: 2,337 and 2,150 ticks).
Measured (`salvos_at_another_ripple`): an LRM 15 salvo does 46.0 in a
fight (37.2 standing) where it did 59.4, an LRM 10's 34.7 (32.2) where it
did 51.0. Each salvo then goes by the launcher's size (53.0, 46.0, 34.7,
25.6), and so, nearly, does damage a second (3.48, 3.33, 2.78, 2.77). A
ton of the small launchers still does more than a ton of the LRM 20
alone (1.36, 1.49, and the LRM 5's 3.05: it already places three bursts,
so its ripple cannot cut it). The salvo also leaves faster (an LRM 15's in 0.9 s rather
than 1.8, an LRM 10's in 0.6 rather than 2.5), which is what a pilot sees.
The other way round, the LRM 20 rippled at the LRM 15's 22 ticks, places
six bursts and does 81.7 a salvo in a fight (64.5 standing; 1.64 of the
line on its 15.2 s): the order by size again, at the top
rather than the middle, and a heavier LRM 20 than the original's.

**L-C, the half splash.** If the cycles must stay nearer MechWarrior 5's,
the half splash is what lets them: the original's ratios at 0.6 of its
pace put the LRM 20 on the line again at 9.1 s. Without the splash cut,
the same cycles put it at 1.54 and the LRM 5 at 3.93.

**Cycles to the line, for comparison.** With the splash whole, each LRM
alone sits on the line at 16.5, 28.1, 34.3 and 43.0 s (LRM 20, 15, 10,
5): the first draft's "not proposed", the small launchers slowest, the
original's order upside down. With the splash halved, 10.0, 15.7, 18.2 and
22.8 s.

## SRMs and Streaks

Tabletop's heat a salvo is decided: 4 for the SRM 6 and Clan Streak 6, 3
for the SRM 4 and Clan Streak 4, 2 for the SRM 2 and both Streak 2s (the
records carry 1 a missile on the 4- and 6-packs, 2 on the 2-packs). Less
heat means fewer sinks, so it raises every share, and the cycle has to
carry it. The original's recycles go 6.0, 7.0 and 8.0 s for the SRM 2, 4
and 6, and 8.0 s for the Streaks but the Clan Streak 6's 6.0.

| Option | | SRM 6 | SRM 4 | SRM 2 | Streak 2 | Clan Streak 6 | Clan Streak 4 |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Today, record heat | cycle s | 3.40 | 3.40 | 2.80 | 2.40 | 3.40 | 3.40 |
| | share | 1.58 | 1.63 | 0.93 | 0.91 | 1.91 | 1.91 |
| Tabletop heat, MW5's cycles | share | 2.16 | 2.04 | 1.71 | 1.64 | 2.61 | 2.39 |
| **S-A**, tabletop heat, the original's cycles | cycle s | **9.99** | **7.99** | **6.50** | **8.50** | **7.49** | **8.99** |
| | dmg/s, fight | 3.50 | 3.01 | 1.87 | 1.44 | 4.89 | 2.72 |
| | share | 1.44 | 1.54 | 1.41 | 1.09 | 1.99 | 1.72 |
| **S-B**, tabletop heat, MW5's cycles, the splash halved | share | 1.44 | 1.35 | 1.13 | 1.09 | 1.73 | 1.59 |
| **S-C**, tabletop heat, the original's cycles, the splash halved | share | 0.96 | 1.02 | 0.93 | 0.72 | 1.32 | 1.14 |

A share is a launcher's alone and, since `RULE` 101, as many of it fired
together.

**S-A** is the no-splash-change choice: the SRMs fire as the original's
did, and with tabletop's heat they sit 1.1 to 2.0 times the line, alone
or fired together: short weapons that hit hard. The Clan Streak 6 is the
high one, offered 360 m and on the original's quicker 7.5 s; on the SRM 6's 10.0 s it would still sit at
1.74, for its 360 m. To bring the SRMs onto the line by cycle alone with
the splash whole would take 18 s for an SRM 6 and 10 s for a Streak 2,
slower than the original, so I do not offer it.

**S-B and S-C** are the half splash: on MechWarrior 5's cycles it leaves
the SRMs 1.1 to 1.7 over, on the original's it puts most of them in line
(0.72 to 1.32).

## PPCs

A PPC's splash is one burst a bolt, 16.96 on a standing Mech and about 7
on a walking one, so 22.3 a bolt in a fight on today's 15 of hit. ADR 0176
raised the bolt from the recovered 10 to 15, counting no splash.

| Option | PPC | ER PPC | Clan ER PPC |
| --- | ---: | ---: | ---: |
| Today: 15, 15, 22.5 a bolt, 2.62 s, heat 5, 7.5, 7.5 | 1.45 | 1.29 | 1.78 |
| **P-B**, the recovered bolt: 10, 10, 15 | **1.12** | **1.00** | **1.33** |
| P-C, tabletop's heat a bolt: 10, 15, 15 | 0.87 | 0.74 | 1.00 |
| P-D, the splash halved | 1.21 | 1.07 | 1.56 |
| Cycle to the line, the splash whole | 6.1 s | 5.6 s | 11.7 s |

**P-B** (recommended): the bolt goes back to the record's, which with its
splash puts the PPC and ER PPC in line; the Clan ER PPC keeps the 1.5 to 1
over the PPC that he chose. A bolt does 17.3 on a walking Mech and 27.0 on
a standing one, where it does 22.3 and 32.0 today. Cycle, speed, heat and
the 3.5 heat a bolt puts into its target stay.

**P-C** is the heat lever: the game carries half of tabletop's firing heat
on every direct-fire weapon (the medium laser 1.5 against tabletop's 3,
the PPC 5 against 10, the AC/20 3.5 against 7), so tabletop's full figure
on the PPCs alone would make them the hottest weapons by a margin no other
has. Shown for completeness.

## AC/20 and LB-X AC/10

The range yardstick reads the AC/20 under the line (0.73; 0.70 to 0.82
under every fight in the first draft's table) and the LB-X AC/10 over it
(1.32; 1.28 to 1.53): the AC/20 is a 270-m gun, the LB-X lighter and
cooler than the AC/10 and offered further.

| Option | AC/20 | LB-X AC/10 |
| --- | ---: | ---: |
| **G-A**, as he approved them: 4.80 s and 3.00 s | **0.73** | **1.32** |
| G-B, the first draft: 4.00 s and 3.50 s | 0.83 | 1.16 |
| G-C, half-way: 4.40 s and 3.25 s | 0.78 | 1.24 |

**G-A** (recommended, after his note): each gun keeps its character, the
AC/20's punch at short range and the LB-X's lightness, and the family is
not pulled tighter. The Clan ones follow their Inner Sphere rows under any
option.

## Levers that barely move a missile

- **Damage a missile.** The direct hits are under half of an LRM salvo in
  a fight (20 of 53 on the LRM 20, 10 of 51 on the LRM 10). Half a point
  a missile would take 10 points off the LRM 20's salvo and 5 off the LRM
  10's, the wrong way round. Not offered.
- **Heat a salvo.** The LRMs already carry tabletop's full heat, twice the
  game's own scale (above). Putting the LRM 10 on the line at its
  original cycle by heat alone would take 19 a salvo. Not offered.
- **Rounds a ton.** Endurance, not damage a second. A ton holds, in a
  fight with the splash whole and today's salvos: LRM 20 318, LRM 15 475, LRM 10 612, LRM 5
  614, SRMs 524 to 612; an autocannon's ton 90 to 150 (AC/2 90, AC/5 100,
  AC/10 150, AC/20 140), the Gauss rifle's 120. The records hold
  tabletop's. **A-1**, if he wants missile boats to run dry sooner: the
  LRM 15, 10 and 5 to 5, 6 and 12 salvos a ton (each ton then holds what
  an LRM 20 ton holds, about 300), the SRMs to half. Its cost: a row field
  the shell must read when it sizes a bin (the shell then needs the
  preset), and a salvo's price doubles. Not recommended before the cycles
  are flown.

## The sets

**With no splash change** (recommended: L-B, S-A, P-B, G-A, R-A and the
five autocannons' rounds to their band), and **with the splash halved on
Mechs and vehicles** (L-C, S-C, the PPCs as built, G-A), each weapon's
share, alone or (since `RULE` 101) as many fired together:

| Weapon | Today | No splash change | Splash halved |
| --- | ---: | ---: | ---: |
| LRM 20 | 2.49 | 1.06 | 1.06 |
| LRM 15 | 3.63 | 1.36 | 1.55 |
| LRM 10 | 4.09 | 1.49 | 1.80 |
| LRM 5 | 4.46 | 3.05 | 2.35 |
| SRM 6 | 1.58 | 1.44 | 0.96 |
| SRM 4 | 1.63 | 1.54 | 1.02 |
| SRM 2 | 0.93 | 1.41 | 0.93 |
| Streak SRM 2 | 0.91 | 1.09 | 0.72 |
| Clan Streak 6 | 1.91 | 1.99 | 1.32 |
| Clan Streak 4 | 1.91 | 1.72 | 1.14 |
| PPC | 1.45 | 1.12 | 1.21 |
| ER PPC | 1.29 | 1.00 | 1.07 |
| Clan ER PPC | 1.78 | 1.33 | 1.56 |
| AC/20 | 0.73 | 0.73 | 0.73 |
| LB-X AC/10 | 1.32 | 1.32 | 1.32 |
| Ultra AC/5 | 0.98 | 1.11 | 1.11 |
| Medium laser, the anchor | 1.04 | 1.04 | 1.04 |

Before `RULE` 101, ten tons of LRMs and six tons of SRMs fired together
sat lower than these figures (under the recommended set two LRM 15s 1.14,
five LRM 5s 1.38, two SRM 6s 1.29, six SRM 2s 0.73); now they sit on them
(*Launchers fired together*). The LRM 5 is the one figure far off the
line in the recommended set: two tons that place three bursts a salvo,
alone or five together (question 6). Alone it does 2.8 a second, the
family's least; five of them fired together do 13.8.

The lasers, pulse lasers, the other autocannons, the Gauss rifle and the
machine guns do not change in either set: the standard and ER lasers stay
the anchor, the large and ER large lasers read low (0.75 and 0.61) but
are capped by their heat and reach past their band, the large pulse
(0.56) is capped by its heat.

## What Classic keeps

Every record as recovered, the splash at its full 7.41 and 16.96, the crowd
rule and the original's seeker. Classic's LRMs already fire on L-A's cycles
(it is their record), with no firing heat, and its LRM 15 and 10
out-damage its LRM 20 a salvo, as the original's did. Nothing here touches
Classic.

## How to build it

1. **A fourth weapon pace**, as ADR 0176 laid its rows over `Retimed`:
   `WeaponPace::Ranged` (a value of 81's byte, 3) is everything
   `Rebalanced` does, then its own rows by catalog index. Enhanced's column
   moves to it under a new `RULE` version; `Rebalanced` stays as the
   control, and a recording made before replays as flown.
2. **What the rows change**, for the recommended set: the eight LRMs drop
   their cycle (back to the record's) and keep their heat; the LRM 15s and
   10s take an 11-tick ripple with the recycle taking the difference (a
   new row field, the cadence); the ten SRMs and Streaks with damage (the
   Clan SRMs on the Inner Sphere's figures, as before) take the record's
   cycle and tabletop's heat a salvo; the three PPCs drop their damage,
   back to the recovered bolt; the five short autocannons take a lifetime
   that reaches their band (a new row field). Nothing else.
3. **No splash rule** unless he chooses the half. If he does, the first
   draft's rule at a half: `MissionRuntime::apply_splash` scales a pulse
   from effect 3 or 6 on a pilot's Mech or an AI actor, the static
   objects' half untouched, its own lever and save byte.
4. **R-B**, if he wants it, is its own `RULE` and its own item, after the
   tables are rebuilt under it.
5. **Things that read these fields**: the AI's weapon preference reads the
   recycle (slower LRMs and SRMs move its choices), its heat projection a
   shot's heat, the HEAT AND WEAPONS page the cycle; the ripple changes how
   a salvo looks and nothing the wire carries (a net shot's damage and type
   come from the client's copy of the mount; the server applies the
   splash). The debris classes, the shell fireball and the cook-offs read
   damage a round: under P-B a PPC bolt is 10 again, as it was before ADR
   0176.

## What to watch in the flight

- **LRM boats**: an LRM 20 salvo every 15 s, an LRM 5's every 9 s, each
  salvo as hard as he flew it. The LRM 15 and 10 now hit for less than the
  LRM 20 a salvo, and their missiles leave in a quicker ripple.
- **SRM brawls**: a salvo every 6.5 to 10 s, cooler (an SRM 6 4 heat).
- **PPCs**: 10 a bolt and the burst, 27 on a standing Mech.
- **The AI's missiles at him** take the same cycles.
- **Volleys** (built already, `RULE` 101): several launchers fired
  together at one Mech now do their sum, the AI's at him too, while the
  bursts drawn stay the original's three in one place.
  `MERCS_SPLASH_CROWD=shared` for the rule before.
- **Control**: `MERCS_WEAPON_PACE=rebalanced` flies tonight's records.

## Questions for the owner

1. **LRMs**: the original's cycles with the LRM 15 and 10 rippled as the
   LRM 20 (L-B, recommended), the original's cycles alone (L-A, the
   original's inversion kept), or the original's ratios at 0.6 of its pace
   with the splash halved (L-C)?
   > L-B.
2. **SRMs and Streaks**: the original's cycles with tabletop's heat (S-A,
   recommended), or the splash halved on MechWarrior 5's (S-B) or the
   original's (S-C) cycles?
   > S-A.
3. **PPCs**: the recovered bolt, 10 and the Clan ER PPC's 15 (P-B,
   recommended), or as built?
   > P-B.
4. **Reach**: leave it without a fall-off (R-A, recommended), or build his
   rule as its own item (R-B)? And the five short autocannons: their
   rounds live to their band (recommended), or their band cut to their
   reach?
   > R-B.
5. **The AC/20 and LB-X AC/10**: as he approved them (G-A, recommended)?
   > G-A.
6. **The LRM 5 in numbers** (new with `RULE` 101): he kept it "strong for
   it's weight on it's own"; with volleys adding up, five of them fired
   together are as strong a ton (3.05 of the line, 127.9 a volley in a
   fight where an LRM 20 does 53.0 for the same ten tons). Keep it so
   (recommended: it is his word, and a boat of five pays in criticals and
   ammunition), or lengthen the LRM 5's cycle?
   > Keep it.

## How it was measured

- **One launcher**: `mercs-session`'s `locked_lrms` harness (ADR 0199's),
  `salvo_totals_by_launcher` (`87d59de2`): the mission assembled as the
  client assembles it under each preset's column, the player mounting 13
  launchers from their records with a bin that never runs dry; standing
  against four target weights, four facings, two lines and two saved random
  states, 192 salvos a launcher; walking, a Jenner and a Timber Wolf at
  14.5 m/s closing, opening and crossing. A shot that lands does its point;
  the rest of a section's loss is splash. Log
  `<lane-scratch>\weapons\salvo\salvo_totals_by_launcher.log`.
- **Launchers fired together and the ripple** (this draft):
  `volleys_of_equal_tonnage` and `salvos_at_another_ripple`, the same
  harness, Enhanced's column, the player mounting one set alone and
  opening it with the alpha strike (`fire_all`); a rippled launcher's
  cadence set on its mount, the recycle taking the difference. Every
  salvo or volley is flown alone, from a rearmed Mech, until its last
  burst is gone, so the cycle never enters a salvo's figure. The
  controls: the LRM 20's volley repeats its single salvo, and every
  volley's direct hits equal the step's impacts on the target, its splash
  7.5/256 a tick for every (burst, Mech) pair. Logs in
  `<lane-scratch>\weapons\draft2\` (`run2-*.log`): the ripple test
  177 s, the volleys 410 s in release, no control misses, and the volleys'
  238 result lines identical to a first run made before the two tests
  shared their loop.
- **`RULE` 101, before and after** (`f7bed130`): `salvo_totals_by_launcher`
  again under Classic and Enhanced (620 result lines, every one identical
  to the run above; 821 s), and `volleys_of_equal_tonnage` flying each set
  under `enhanced-shared` (the rule off: its 238 lines identical to the
  second draft's) and Enhanced, with each launcher of a set fired alone
  beside it (1,156 lines, no control misses, 1,458 s). Logs in
  `<lane-scratch>\weapons\rule101\`, tables by its `tables.py`.
- **The records**: the census (`cargo test -p mercs-app --test
  integration balance_census::every_record -- --nocapture`, no archive)
  under Enhanced, Classic's cycles beside them; tonnage and rounds a ton
  from `mercs-campaign`'s shell catalog.
- The figures were worked by scratch scripts, not committed:
  `<lane-scratch>\weapons\draft2\draft2.py` (each family's options),
  `sets.py` (the volleys and ripples), `sets_table.py` (*The sets*), and
  the first draft's
  `<lane-scratch>\weapons\proposal.py` and `sens.py`.

## Sources

- The salvos: `crates/mercs-session/tests/locked_lrms.rs`; ADR 0199 (the
  splash, the crowd rule, the lead); ADR 0204 (launchers fired together,
  `mercs_sim::splash_crowd`).
- The records: `mercs-app`'s `balance_census::every_record_by_effective_range`,
  `crates/mercs-sim/src/weapon_catalog.rs`, `mercs_sim::weapons::REBALANCED`
  (ADR 0176), `crates/mercs-campaign/src/catalog.rs`.
- Reach and damage: the file:line references in *Reach and fall-off*.
- The splash: `mercs_sim::effects` (`TABLE` rows 3 and 6, `CROWD_LIMIT`,
  `0x10012218`), `MissionRuntime::apply_splash`.
- Heat: `docs/behavior/heat.md`. Tabletop heat a salvo: SRM 2, 4 and 6 at
  2, 3 and 4 (the same Streaks); LRM 5 to 20 at 2 to 6 (ADR 0176).
