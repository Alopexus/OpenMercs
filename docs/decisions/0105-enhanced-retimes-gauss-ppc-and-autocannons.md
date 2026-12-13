# ADR 0105: Enhanced retimes the Gauss rifle, the PPCs and the autocannons

- Status: **Built**, 2026-10-26, unflown; `RULE` version 81 (a placeholder,
  one byte after 78's; 79 and 80 append none). **An Enhanced departure** in
  the rules group of [ADR 0019](0019-the-ruleset-switch.md); Classic keeps
  every weapon record as recovered.
- The owner's decisions: design review notes, "The projectiles'
  rework", "Weapon cooldowns" and "The autocannons' cooldowns, tier 1".

## Context

The original's Gauss slug flies at 150 units a tick (272 m/s), slower than
an autocannon shell (240, 434 m/s), and its PPC bolt at 88 (159 m/s). The
owner: "The gauss slug is actually quite small in battletech lore ... and
is accelerated by the rifle at immense speed." Its autocannons cycle in a
quarter to a third of a second whatever their calibre (an AC/20's full
cycle 0.31 s), "a total mess in MW2"; he asked for MechWarrior 5's balance
instead. A weapon's full cycle is its recycle plus its cadence, the
original's measured cycle (`docs/behavior/weapons-and-projectiles.md`, "The
full cycle is both fields").

## Decision

Under `Rules::weapon_pace` (`WeaponPace::{Recovered, Retimed}`, Retimed in
Enhanced's column), every mounted weapon class, the player's and each AI
actor's (lance mates and vehicles among them), takes the class
`mercs_sim::weapons::paced` derives, applied once when the mission is
built (`MissionRuntime::set_weapon_pace`, after the launch seats them all):

1. **Gauss rifles** (`GAUSS`, `cGAUSS`, weapon type 7) and **PPCs** (`PPC`,
   `erPPC`, `cerPPC`, type 6): three times the speed over a third of the
   lifetime, rounded to the tick, so the reach stands (Gauss about 815 m/s,
   PPC about 480 m/s). A shot's step is swept whole, so a faster round
   passes through nothing.
2. **Autocannons** (plain, Ultra and LB-X, type 5 with impact effect 11;
   not the machine guns and AMS): the full cycle MechWarrior 5's tier-1
   cooldown for the round's damage, 2: 0.6 s (109 ticks), 5: 1.5 s (272),
   10: 3.0 s (543), 20: 4.8 s (869); each class keeps its cadence and takes
   the cycle less it as its recycle. (His first numbers were 1, 1.5, 3 and
   6 s; he chose tier 1 after a table of both tiers.)
3. **Nothing else changes**: lasers, missiles, the machine guns, AMS, the
   flamer and NARC keep their records. Their cooldowns wait for his flight
   of this (MechWarrior 5's own by tier are in his answers).

The recovered catalog and every `classic_*` function are untouched; the
rule is laid over the class a mount holds. Everything that reads a mounted
class sees the paced one: the shot's spawn, the recycle, the AI's weapon
preference (its modulus reads the recycle, so it moves for the
autocannons), the lead prediction, the HUD's recycle bar and the weapon
list (`weapon_figures` now reads the mount, not the catalog).

The byte is 0 recovered, 1 retimed. A career saved before version 81
takes its column's value and keeps its preset; a recording that predates
it replays recovered. `MERCS_WEAPON_PACE=recovered` (or `original`,
`classic`, `off`) makes a flight Custom; `retimed` (or `on`) the reverse.

## Evidence

fmt, clippy, the sim, campaign, shell, client and app tests (the version's
own, `the_weapon_pace_loads_from_its_own_version`, and the catalog-wide
`retiming_changes_only_gauss_ppcs_and_autocannons`); the 11 replays
unchanged; the soak unchanged (`0x59a0704d2ca632d2`, it builds no
`FlightRules`). The ignored fight suites pass but **do not fly the rule**
(they build their runtimes without `FlightRules`), so how an Enhanced
fight changes is for the owner's flight; `MERCS_WEAPON_PACE=recovered` is
its control. (`mission_collision`'s strength-20 test fails on a stale
relief-recipe pin, V6 against `Recipe::CURRENT` V7 since `bb982c0e`,
unrelated.)

## Consequences

Autocannons hit far less often per second (an AC/20 once in 4.8 s against
about three times a second); the Gauss and PPC reach a moving target
sooner and hit it more often. Fights between autocannon Mechs lengthen;
the AI is armed the same way, so it is slowed alike.
