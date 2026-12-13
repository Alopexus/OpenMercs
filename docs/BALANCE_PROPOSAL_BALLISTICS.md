# Balance proposal: autocannons and Gauss rifle under Enhanced

- Status: **built** 2026-11-07, unflown: [ADR 0176](decisions/0176-enhanced-weapons-rebalanced-record-by-record.md),
  `RULE` 96, the rows of `mercs_sim::weapons::REBALANCED` (round eleven's
  lane balance). Written 2026-11-06 for tonight's balance pass. The owner approved the autocannon numbers ("your proposal looks solid
  to me") and asked for the Gauss to be balanced alongside them.
- Scope: **Enhanced only.** Classic keeps every recovered record. Nothing here
  edits `weapon_catalog.rs` or a `classic_*` function; every change is laid
  over the mounted class, as ADR 0105's retiming is.
- Baseline: `fleet/main` at `ac32dc60`, Enhanced at `RULE` version 81's
  weapon pace (`WeaponPace::Retimed`, ADR 0105). The weapon files are
  unchanged from `main`'s `d1dec1f9`. The ruleset is at 93. **`RULE` 96 is
  reserved for the balance pass** by the fleet session (2026-11-06). The pass
  builds this proposal and `docs/BALANCE_PROPOSAL_OTHER_WEAPONS.md` together
  under it.

## The changes in one table

| Weapon | Today (Enhanced) | Proposed |
| --- | --- | --- |
| AC/2, all types and bases | 2 a round, 0.60 s cycle | unchanged |
| AC/5, all types and bases | 5 a round, 1.50 s cycle | unchanged |
| AC/10, all types and bases | 10 a round, 3.00 s cycle | **15 a round** |
| AC/20, all types and bases | 20 a round, 4.80 s cycle | **28 a round** |
| Gauss rifle, damage and cycle | 15 a round, 4.12 s cycle | unchanged |
| Gauss rifle, offered range | 1,820 m (`182000` units) | **967 m, its reach** |
| Gauss ammunition | a critical hit cooks off the bin and destroys the Mech | **inert: the bin is lost, nothing explodes** |

"All types and bases" means the standard, Ultra and LB-X guns, Inner Sphere and
Clan. Cycles, heat, projectile speed, lifetime and rounds per ton are not
changed for any of them.

## Why the autocannons need it

ADR 0105 gave the autocannons MechWarrior 5's tier-1 cooldowns, which are a
full cycle of 0.6, 1.5, 3.0 and 4.8 s by calibre. They kept MW5's damage of 2,
5, 10 and 20, so every calibre now does about the same damage a second, and a
heavier gun buys nothing for its weight:

| IS gun | Tons | Dmg/s today | Dmg/s per ton today | Proposed dmg/s | Proposed per ton |
| --- | ---: | ---: | ---: | ---: | ---: |
| AC/2 | 6 | 3.32 | 0.55 | 3.32 | 0.55 |
| AC/5 | 8 | 3.33 | 0.42 | 3.33 | 0.42 |
| AC/10 | 12 | 3.33 | 0.28 | 5.00 | 0.42 |
| AC/20 | 14 | 4.17 | 0.30 | 5.83 | 0.42 |

Today an AC/5 and an AC/2 (14 t together) do 6.65 a second, against an
AC/20's 4.17 at the same weight. The AC/10 gives 12 tons for an AC/2's
output.

**The rule:** no autocannon delivers less sustained damage per ton of gun
than the AC/5. The AC/2 and AC/5 keep MW5's damage, which their reach and
volume of fire pay for. The AC/10 and AC/20 rise until they match the AC/5's
0.42 a second per ton, which gives 15.0 and 28.0 exactly.

Checks on the result:

- **Ammunition stays balanced.** At the new cycles, one ton of ammunition
  lasts 27, 30, 30 and 24 s of fire by calibre. It holds 90, 100, 150 and 140
  damage (90 to 100 today). Rounds per ton stay at tabletop's 45/20/10/5,
  which suits this game's tabletop armour of 16 points a ton. MW5 and MWO give
  more rounds because they double armour; this game doesn't.
- **It reproduces MW5's balance between ballistics.** In MW5 (tier 1) an
  AC/10 does 1.33 times a Gauss rifle's damage a second and an AC/20 1.67
  times. Under this proposal they do 1.37 and 1.60 times this game's Gauss.
  Today they do 0.92 and 1.14.
- **The alpha stays sane.** A 28-point hit is 1.4 times tabletop's AC/20. It
  can take a light Mech's arm in one hit, but not a heavy Mech's centre torso.
- **Clan guns keep their advantage of being lighter.** Damage goes by
  calibre, so a 12-ton Clan Ultra AC/20 does what a 14-ton IS AC/20 does.

### Every autocannon record

Cycle ticks are at 181 a second. The 14 records were each fired for 10 s
with the trigger held through `weapons::update_slot`, under both paces, and
the gaps between rounds were even. Tons come from the shell's weapon table
(`mercs-campaign/src/catalog.rs`). Rounds per ton come from the sim's
catalog, which is what sizes a mission's bins.

| Record | Index | Base | Type | Tons | Rounds/t | Heat/shot | Cycle (ticks) | Damage today | Proposed |
| --- | ---: | --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| `AC2` | 45 | IS | standard | 6 | 45 | 0.5 | 109 | 2 | 2 |
| `AC5` | 46 | IS | standard | 8 | 20 | 0.5 | 272 | 5 | 5 |
| `AC10` | 47 | IS | standard | 12 | 10 | 1.5 | 543 | 10 | **15** |
| `AC20` | 48 | IS | standard | 14 | 5 | 3.5 | 869 | 20 | **28** |
| `uAC5` | 49 | IS | Ultra | 9 | 10 | 0.5 | 272 | 5 | 5 |
| `LBAC10` | 50 | IS | LB-X | 11 | 10 | 1.0 | 543 | 10 | **15** |
| `cLBAC2` | 12 | Clan | LB-X | 5 | 45 | 0.5 | 109 | 2 | 2 |
| `cLBAC5` | 13 | Clan | LB-X | 7 | 20 | 0.5 | 272 | 5 | 5 |
| `cLBAC10` | 14 | Clan | LB-X | 10 | 10 | 1.0 | 543 | 10 | **15** |
| `cLBAC20` | 15 | Clan | LB-X | 12 | 5 | 3.0 | 869 | 20 | **28** |
| `cuAC2` | 16 | Clan | Ultra | 5 | 45 | 0.5 | 109 | 2 | 2 |
| `cuAC5` | 17 | Clan | Ultra | 7 | 20 | 0.5 | 272 | 5 | 5 |
| `cuAC10` | 18 | Clan | Ultra | 10 | 10 | 1.5 | 543 | 10 | **15** |
| `cuAC20` | 19 | Clan | Ultra | 12 | 5 | 3.5 | 869 | 20 | **28** |

The IS Ultra AC/5's bins hold 10 rounds a ton, from the sim's catalog. The
shell's table lists 20, so the store and mechlab show 20 for it. That
disagreement is in the recovered data and is not part of this pass.

## The Gauss rifle

| Record | Index | Base | Tons | Damage | Cycle | Dmg/s | Rounds/t | Heat/shot | Enhanced speed x lifetime |
| --- | ---: | --- | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| `GAUSS` | 44 | IS | 15 | 15 | 746 ticks (4.12 s) | 3.64 | 8 | 0.5 | 450 x 215 = 96,750 units (967 m) |
| `cGAUSS` | 11 | Clan | 12 | 15 | 746 ticks (4.12 s) | 3.64 | 8 | 0.5 | 450 x 215 = 96,750 units (967 m) |

### Keep its damage and cycle

With the autocannons rebalanced, MW5's ratios put the Gauss at 3.5 to
3.75 damage a second: AC/20 5.83 / 1.67 = 3.50, and AC/10 5.00 / 1.33 =
3.75. It already does 3.64. Its lower damage per ton (0.24 IS, 0.30 Clan,
against the autocannons' 0.42) is paid for elsewhere:

- the longest reach of any ballistic (967 m, against the AC/2's 794 m);
- 815 m/s against an autocannon's 434 m/s;
- almost no heat (0.12 a second);
- after this pass, ammunition that can't kill its own Mech.

MW5 pays for the Gauss the same way, at an even lower damage per ton (0.17).
Two alternatives were considered and rejected:

- MW5's own Gauss cooldown (6.0 s) would drop it to 2.5 a second, well under
  MW5's ratio to the new autocannons.
- Raising it to the autocannons' 0.42 per ton would give a long-range
  AC/20+ that runs cold.

### Offer it only as far as it flies

Both Gauss records carry a maximum range of `182000` units (1,820 m).
Tabletop's long range is 660 m (22 hexes), and the IS shell row says 660. The
slug dies at 967 m under Enhanced (969 m recovered). `WeaponClass::offers_at`
is the recovered classifier at `0x10005309`: the AI's weapon selection, the
alpha strike and the lock all read it, and the HUD shows it as the weapon's
band (`mercs-app/src/hud.rs`). So an AI Gauss is offered at targets up to
1,820 m and wastes its slug on them. Under the new pace, set the Gauss's
`maximum_range_units` to its reach, `projectile_speed x lifetime_ticks` of
the paced class (96,750). That keeps the owner's "3x faster, same range".

Five autocannon records also offer past their reach: `cLBAC2`, `cLBAC5`,
`cuAC2`, `cuAC5` and `uAC5`. Leave them for now; the gap is smaller, and it
is not what this pass is about. It is noted here so nobody rediscovers it.

### Make Gauss ammunition inert

`MissionRuntime::ammunition_explosion` cooks off any bin with rounds in it:
rounds times the class's damage, off the section's structure. On the
ordinary critical path (`CriticalPolicy::Unforced`) it then destroys the
whole Mech (`[0x10099FB4] = 1`, mode 5). So today one critical hit on a Gauss
bin kills a 15-ton-gun Mech outright. In BattleTech, Gauss ammunition is a
slug and does not explode. Under the new pace, a critical hit on a bin whose
class has `weapon_type == 7` should empty the bin and do nothing else: no
damage, no effect 7, no destruction. Keep the cue and the message, because
the pilot still lost the ammunition.

Not proposed tonight: tabletop's other half, where a critically hit Gauss
rifle discharges 20 damage into its own section. That is a new mechanic. It
is an option if the inert ammunition makes the Gauss too safe.

## How to build it

1. **A new pace, not a changed one.** Recordings made at `RULE` 81 to 84
   under `WeaponPace::Retimed` must replay as they were. Add
   `WeaponPace::Rebalanced` (byte 2) in both `mercs_sim::weapons` and
   `mercs_campaign::ruleset`, and move Enhanced's column to it under
   **`RULE` 96**, which the fleet session reserved for this pass. One pace
   carries both proposals, this one and
   `docs/BALANCE_PROPOSAL_OTHER_WEAPONS.md`. Accept `MERCS_WEAPON_PACE=rebalanced`;
   `retimed` and `recovered` remain the controls. `Rebalanced` includes
   everything `Retimed` does.
2. **`weapons::paced` sets the damage.** Extend `RETIMED_AUTOCANNON_CYCLES`
   to `(recovered damage, cycle, rebalanced damage)` with `(2, 109, 2)`,
   `(5, 272, 5)`, `(10, 543, 15)` and `(20, 869, 28)`. **The table is matched
   on `damage_per_projectile`**, so look up from the class as passed in, then
   write the new damage. Confirm `paced` is only ever applied to a recovered
   class (`MissionRuntime::set_weapon_pace`, `mech.rs` around line 1112,
   `probe/debris_review.rs`). A second application would find no row for 15
   or 28 and silently leave the class alone.
3. **The Gauss arm of `paced`** also sets
   `maximum_range_units = projectile_speed * lifetime_ticks` after the
   speed and lifetime change.
4. **Re-key the Gauss strike in the client.** `mercs-client/src/debris.rs`
   chooses the Gauss impact with `is_gauss(damage)`, which means exactly 15.
   **An AC/10 at 15 would strike like a Gauss slug.** Key it on the weapon
   type (7) instead. The round needs to carry it, so find where `round.damage`
   is filled. The fleet's hit chunks, craters and holes already do this:
   `debris/chunks.rs` `Class::of` names the Gauss by `weapon_type == 7` from
   the impact, so follow it. Don't dodge the collision by choosing 14 or 16. The pin test
   `the_gauss_rifles_alone_do_the_gauss_damage_among_the_ballistics` iterates
   the recovered catalog, so it would still pass while the live path broke.
   Rewrite it against the paced classes. The shell fireball steps (2, 5, 10
   and 20 in `SHELLS`) need nothing: 15 still draws the AC/10's and 28 the
   AC/20's. Nor do the chunks, craters and holes, whose `Class::of` steps at
   `damage >= 10` and `>= 20`, so 15 and 28 stay an AC/10 and an AC/20.
5. **Autocannon cook-off damage.** `ammunition_explosion` reads the
   recovered catalog's damage a round (`weapon_catalog::class(class)`), so an
   AC/20 bin would cook off at 20, not 28. Take the paced damage, for
   consistency. The stakes are low: on the ordinary path the Mech is
   destroyed either way, and only the heat override's
   `CriticalPolicy::Survivable` cook-off feels the difference.
6. **The Gauss inert rule** goes in `ammunition_explosion`, gated on the
   pace. The runtime holds it as `weapon_pace`.
7. **Things already following the mounted class**, which need no change:
   the shot's damage (`mech.rs`, `FiredShot`), a network shot's damage
   (`net_shots.rs`), the HUD's weapon figures and the AI's preference.
   Nothing in the AI reads damage.

## Checks before the flight

- `fmt`, `clippy`, then the sim, campaign, client (`--bin mercs-client`),
  shell, app and server tests.
- Update `retiming_changes_only_gauss_ppcs_and_autocannons` and
  `retiming_names_its_classes`. They assert that an autocannon changes "only
  its recycle", which `Retimed` keeps and `Rebalanced` does not. Add a test
  per record for the table above, one for the Gauss's offered range, and one
  each for the inert Gauss bin (and that it still explodes under `Recovered`
  and `Retimed`).
- The replays, unchanged. The soak builds no `FlightRules`, so its
  fingerprint should not move; verify it at HEAD.
- The ignored fight suites, which **do not fly flight rules**: green there
  says nothing about Enhanced. Pin any fight test that a default change moves
  to its pace, as `d246b13c` did for `RULE` 81.
- This changes Enhanced's default, so run `coord_verify archive --packages`
  before the flight build.

## What to watch in the flight

- Fights between autocannon Mechs: time to kill should fall from today's
  Enhanced toward something between today and Classic.
- An AC/20 or AC/10 hit's impact draws the shell fireball, not the Gauss's
  white-blue strike.
- AI Gauss Mechs hold fire past about 970 m instead of lobbing slugs into
  the ground.
- A critical on a Gauss bin: the ammunition is lost and the Mech survives.
- Control: `MERCS_WEAPON_PACE=retimed` gives today's Enhanced, and
  `recovered` gives Classic.

## Deferred, and why

- **The standard and ER lasers' cooldowns.** The missiles, machine guns,
  pulse lasers and PPCs are now proposed in
  `docs/BALANCE_PROPOSAL_OTHER_WEAPONS.md`, built in the same pass. The
  standard and ER lasers stay at MW2's cycles as the anchor: an Enhanced
  medium laser cycles in 0.83 s for 6 damage a second, limited by heat. Ten
  heat sinks shed about 1.38 heat a second, and one medium laser makes 1.81.
  If the lasers later take MW5's cycles, revisit this table.
- **Ultra and LB-X identity.** By calibre they now match the standard gun.
  MW5 gives the Ultra a double tap (0.75 s minimum cooldown, with a jam
  chance) and the LB 10-X 13 damage spread as a cluster. Neither mechanic
  exists here.
- **The Clan sample's clipping** (`SNDS 646`, 3.5% of samples at full scale).
  This is a sound question, not balance.

## Sources

- MechWarrior 5 tier-1 figures: [Sarna, *MechWarrior 5: Mercenaries/Equipment*](https://www.sarna.net/wiki/MechWarrior_5:_Mercenaries/Equipment).
  Autocannons 2/5/10/20 damage at 100, 40, 20 and 12.5 rounds a minute,
  6/8/12/14 t. Gauss rifle 15 damage at 10 a minute, 15 t, 660 m. Ultra AC/5
  minimum cooldown 0.75 s. LB 10-X 13 damage, 11 t. Medium laser 5 damage at
  12 a minute. PPC 10 damage at 12 a minute.
- MW5 ammunition per ton: no reliable source was found; player reports
  conflict. MWO's 75/30/15/7 (a community sheet) is cited only to show that
  modern entries scale ammunition with doubled armour.
- This game: `mercs-sim/src/weapon_catalog.rs`, `weapons.rs` (`paced`,
  `update_slot`, `offers_at`), `mission_runtime.rs`
  (`ammunition_explosion`, `CriticalPolicy`), `mercs-campaign/src/catalog.rs`
  (`SHELL_WEAPONS` tonnage), `mercs-client/src/debris.rs` (`is_gauss`,
  `SHELLS`), `docs/behavior/heat.md`, ADR 0105, and
  design review notes ("Weapon cooldowns" and "The autocannons'
  cooldowns, tier 1").
- The audit and the interactive proposal behind these numbers (the owner's
  artifacts): https://claude.ai/artifact/NNCcjoFhcyaJW5kkYYfg9n and
  https://claude.ai/artifact/AaEMwjds3nm5pmpbfiCate
