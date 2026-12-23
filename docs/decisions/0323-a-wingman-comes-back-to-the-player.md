# ADR 0323: A wingman comes back to the player after a kill (RULE 151)

- Status: **built, unflown** (2026-12-23), both presets. `RULE` version 151, one byte after 150's. No protocol and no
  save-format change.
- **Open for the owner**: the same correction for enemies' groups, which the original has and this limits to the
  player's (below).
- Related: [AI transition rules](../behavior/ai-transition-rules.md#the-leaders-selector),
  [ADR 0214](0214-a-rule-taken-state-entry-clears-the-saved-slot.md) (the same entry's other two steps).

## Context

The owner, 23 December 2026, was asked: "May I fix an older wingman fault? With two wingmen, the second one walks to the
wrong place after a kill instead of back to you." His answer: "yes to all".

`DEFLT` sends an actor whose target is gone to *follow* `0x2201`, the leader of its group. The original expands that
word as it enters the state, to the player for the player's group. This project kept the word, and read as a handle it
is the actor in world slot 1. The first wingman did not show it: as his group's first AI member he was turned to *idle*,
as a leader told to follow himself is, and then sent back to the player.

It needs a kill from the attack itself. A wingman whose target dies while he is still closing on it goes back to what he
was doing before, which is following the player.

## Decision

**In the player's group the word is the player**, for every wingman, in both presets. It is expanded where the rules take
the entry, beside `RULE` 107's group home, and gives no target where the player cannot be resolved. A net game's bots are
left as they are.

**The other groups keep the raw word.** The original expands theirs by the same step, and building that moves enemies,
which the owner was not asked. The census: each of the 108 scenes flown for five minutes, everybody armed, the player
kept whole and walking at the nearest hostile Mech, his two wingmen sent at it.

| Rule | Scenes where a wingman follows the raw word | Where another group's actor does |
| --- | ---: | ---: |
| before 151 (`slot`) | 38 | 12 |
| the player's group (`lance`, **the columns**) | 0 | 13 |
| every group (`every`) | 0 | 0 |

On those 13 the other group's follower heads for whoever stands in world slot 1 where it would go to its own leader:
for a few seconds on most, for nine minutes of actors' time on `mcc6scn1` (two of group 5) and three to four on
`lut2scn1`, `out2scn1` and `wol2scn1`. Expanding every group's ends six scenes' five minutes with other Mechs down or
other records complete: `bet5scn1`, `mcc6scn1`, `mou1scn1`, `out2scn1`, `sig3scn1` and `wol3scn1`.

The leader's succession (`0x1000930C`, `0x10009417`) is not built. Under `every` a group's leader is its first member
still standing.

## Measured

`bet1scn1`, two wingmen sent at one Mech some 1,400 m off, which is brought down as both attack it, three minutes later:

| | First wingman | Second wingman |
| --- | --- | --- |
| before | with the player | following world slot 1, 275 m off |
| at 151 | with the player, 94 m | with the player, 86 m |

Classic the same.

## To put it back

`MERCS_LEADER_SELECTOR=slot`; `every` for the original's reach. Either makes a flight Custom.
