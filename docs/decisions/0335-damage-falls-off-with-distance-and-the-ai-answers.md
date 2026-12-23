# ADR 0335: Damage falls off with distance, and the AI answers from past its range (RULE 160 and 161)

Status: built, unflown (2026-12-24). `RULE` versions 160 and 161, **Enhanced's column alone**, one byte each:
`Rules::range_falloff` (0 `Whole`, 1 `Falls`) and `Rules::long_fire` (0 `Listed`, 1 `Long`). Classic does not change.
With [ADR 0334](0334-held-mechs-wake-together-and-start-quickly.md)'s two rules it answers one report.

## The report

A player with several ER PPCs destroys Mechs from a kilometre away and more, and those that wake walk up at him without a
shot.

## Why it works in the original

A shot does all of its damage until its life runs out. The listed range (record `+0x50`) tells the AI, the missile lock
and the HUD where to fire, and the player's trigger never reads it. An ER PPC is listed at 690 m and flies 1,500, and the
AI's weapon choice (`0x10005864`, `0x10005A23`) offers a pilot nothing past the listed range
([the range proposal](../BALANCE_PROPOSAL_RANGE.md), *Reach and fall-off*, option R-B).

## The decision

**The fall-off (160)**, for everybody's shots: full damage to the listed range, then a straight line down to nothing at
twice it, on Mechs, vehicles, craft and buildings.

- The distance is from the muzzle to where the shot struck, a steered missile's too.
- **A PPC's splash fades by the same factor, a missile's does not.** The three PPC records are the only ones that spawn
  effect 6, so nothing else fades with it. The heat a shot carries for its target fades with its damage.
- **No round flies farther or less far.** Most die before twice their range, and die there still. Under Enhanced's
  records these 15 of the 66 live to nothing: the PPCs, the large and small laser, the Inner Sphere's pulse lasers, the
  SRM 2s and the four that do no damage by it. What the others have left when they die:

  | Weapon | Listed | Dies at | Left there |
  | --- | ---: | ---: | ---: |
  | Medium laser | 270 m | 507 m | 12% |
  | ER large laser | 570 | 1,014 | 22% |
  | Clan ER large, medium, small laser | 750, 450, 180 | 1,014, 507, 252 | 65, 87, 60% |
  | Clan large, medium, small pulse laser | 600, 360, 180 | 809, 403, 202 | 65, 88, 88% |
  | AC/2, AC/5, AC/10, AC/20 | 720, 540, 450, 270 | 794, 694, 593, 446 | 90, 72, 68, 35% |
  | LB 10-X | 540 | 593 | 90% |
  | Clan LB 10-X, LB 20-X, Ultra AC/10, AC/20 | 440, 360, 440, 360 | 593, 446, 497, 398 | 65, 76, 87, 89% |
  | LRMs | 630 | 724 | 85% |
  | SRM 4 and 6, Streak SRM 2, infernos | 270 | 380 | 59% |
  | Clan Streaks | 360 | 380 | 94% |
  | Machine gun, flamer | 90 | 171, 109 | 10, 79% |
  | Arrow IV | 1,500 | 1,784 | 81% |
  | Gauss rifles; Ultra AC/5; Clan LB 2-X, LB 5-X, Ultra AC/2, AC/5, Arrow IV | | before the listed range | 100% |

- The hit is heard, seen, felt and credited as before. With nothing left it does nothing: no critical is rolled.
- **The HUD's weapons table** has a weapon yellow while the target is past its listed range, as before. Its range now
  turns red, the colour of what is gone, where nothing would be left of the shot. Classic's HUD is not changed.

**The AI's long shot (161).** Where the weapon choice finds nothing to offer, a pilot fires one weapon past its listed
range, if his target has hit him or one of his group; no weapon he can fire is inside its listed range; his heat is under
half of what he puts up with; and the weapon is a laser, a PPC or a Gauss rifle whose shot still does a quarter of its
damage there (1.75 times the listed range) and lives that far. His legs keep their orders, so he closes while he fires.
An ER PPC answers to 1,207 m, an ER large laser to 997, a medium laser to 472. A Gauss rifle's round dies at its listed
range, so it gains nothing.

It is everybody's: enemies, the lance, a hired fighter, and a net game's bots, who fly by the same code under Enhanced's
rules. Its draws are the recovered choice's own, so nobody is quicker at it than inside his range.

## Measured

`lut2scn1`, each rule alone and together, is in ADR 0334. **An ordinary fight** hardly feels them: the same two players on
two maps whose enemies are awake, five starts of five minutes, with 159 to 161 and without:

| Scene | Who | Rules | Killed | He lost |
| --- | --- | --- | ---: | ---: |
| `wol4scn1` | sniper | before | 25 | 2,117 |
| `wol4scn1` | sniper | 159 to 161 | 25 | 1,850 |
| `wol4scn1` | brawler | before | 12 | 222 |
| `wol4scn1` | brawler | 159 to 161 | 11 | 220 |
| `gra5scn1` | sniper | before | 10 | 998 |
| `gra5scn1` | sniper | 159 to 161 | 9 | 1,142 |
| `gra5scn1` | brawler | before | 13 | 397 |
| `gra5scn1` | brawler | 159 to 161 | 14 | 351 |

A PPC dropped on a sleeping Mech from 0.88, 1.18, 1.48, 1.78 and 2.08 times its range does 10.0, 8.2, 5.2, 2.2 and 0
points and splashes 16.9, 13.9, 8.9, 3.7 and 0; an LRM's missile 1.0 to 0.03 and its splash 7.4 at every distance; an
AC/20's round takes 20, 9 and 0 off a building at 0.5, 1.5 and 2.1 times.

## To put it back

`MERCS_RANGE_FALLOFF=whole` and `MERCS_LONG_FIRE=listed`, or `Rules::ENHANCED`'s two fields. To have them in Classic,
`falls` and `long`, or `Rules::CLASSIC`'s.
