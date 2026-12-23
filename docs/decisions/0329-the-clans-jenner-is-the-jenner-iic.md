# ADR 0329: The Clans' Jenner is the Jenner IIC (RULE 155)

Status: built, unflown (2026-12-23). `RULE` version 155, **both columns**: one byte appended after 154's,
`Rules::clan_jenner`, 0 `InnerSphere`, 1 `Iic`. A correction of the original's data.

## The report

A player: "MAS6CAM1 has the enemy lance using an inner sphere jenner instead of a Jenner IIC. Lets fix this. There
may be other missions in which the player fights the clans and the clans field an IS Jenner instead of a Jenner IIC,
so we should fix it in those missions as well."

## What the archives hold

A spawn names a chassis (the model, its hit shapes, its gait) and a configuration (the weapons, the armour, the
engine). There are two Jenners: the Inner Sphere's, chassis `isjenner` with configurations `jen..`, and the Clans'
Jenner IIC, chassis `jenner` with `jnr..`.

`MAS6CAM1` flies `dom1scn1`. Its group 3 (`DOM1ENS3`, "Unknown Mech") carries the Jenner IIC's `jnr00std` on the Inner
Sphere's `isjenner`, in the DOS release and in both of Titanium's archives. So the report is the original's own
behaviour, in every release: a Mech that looks like the Inner Sphere's and fights like the Clans'.

**It is the only one.** Of the 14 spawns on `isjenner` in the archive, the other 13 carry `jen00std` and belong to
rebels, pirates, the Free Rasalhague Republic, the Dread Legion, the Draconis Combine or the Federated Commonwealth.
No spawn stands on `jenner`.

**Generated contracts are right already.** From 3050 on the enemy is always a Clan and its Mechs come from the one
list that holds `jnr` with `jenner`. Before 3050 it never is, and the lists hold `jen` with `isjenner` (the shell
library's tables at `0x100B5C08` and `0x100B5FA8`). Instant Action and multiplayer take the chassis from the chassis
table, which pairs them the same way.

## The decision

Under `Iic` a spawn of a `jnr..` configuration on `isjenner` stands on `jenner` (`mercs_sim::clan_jenner`). Its
weapons, armour, orders and label stay. What goes by the chassis follows it: the model, the hit shapes, the gait, the
target page's picture and name, and the wreck's record, which was an Inner Sphere Jenner's and is now a Jenner IIC's.
(`MAS6CAM1` itself offers no salvage.)

The Inner Sphere's Jenner has a remade model and the Jenner IIC has none, so under Enhanced it is drawn with the
archive's own.

**The name stays hidden** where the campaign hides it: the label is still "Unknown Mech" and the unit "Unknown".

A save that predates 155 takes its column's. A recording that predates it replays as flown.

## Measured

`crates/mercs-session/tests/clan_jenner.rs`, `dom1scn1` assembled as a launch builds it:

| | before | after |
| --- | --- | --- |
| chassis | `isjenner` | `jenner` |
| configuration, label | `jnr00std`, "Unknown Mech" | the same |
| weight, sections, weapons | 35 t, 3 weapons | the same, to the point |
| collision radius | 6.3 m | 5.5 m |
| the wreck's record, the player's kill | `jen00` | `jnr00` |

`dom1scn1` is the one scene of the 108 whose roster changes.

## To put the original's behaviour back

`MERCS_CLAN_JENNER=isjenner`, or `clan_jenner` in `Rules::CLASSIC` and `Rules::ENHANCED`.
