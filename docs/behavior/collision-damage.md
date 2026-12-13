# Collision damage and object categories

Status: ordinary actor/world impact arithmetic and locations confirmed;
category `0xB0` exceptional behavior confirmed but absent from the shipped
Titanium BWD object corpus. **Both halves are built** (2026-10-02): the
actor half names the other actor as the attacker
(`MissionRuntime::deliver_collision`), and the world half damages the Mech that
ran into the world, with nobody credited (the original passes `-2`), on the
approximate magnitude; see [actor collision](actor-collision.md). **Since
2026-10-20 (wave 5's D8, a correction in both presets) the world half
credits the last unit whose damage reached the Mech, else nobody**, as a
landing is credited (the owner's Q5 of stage 8, "yes, for consistency with
falls"; `mercs_sim::kill_credit::CollisionCredit`,
`MERCS_COLLISION_CREDIT=nobody` the original's `-2`; see
[damage-resolution.md](damage-resolution.md), *Kill attribution*). Every blow
goes through the dispatcher, so the damage master flag
([damage-resolution.md](damage-resolution.md), *The damage master flag*) gates
both. The network-only category `0xB0` arm is not built.

**The 8-bit build differs** (read 2026-10-02, `0x10026BE0`, `0x10026CA0`,
`0x10026E20`): in 16.16 fixed point the gate is about `3.05` and the amount
about three per `19.8` of speed, and the head's mass factor is `4` where the
16-bit build's is `2`. The bands, the wrap and the front facing are the
same.

## Source identity

- Simulation module: `mercsw.dll`
- SHA-256:
  `0E3D7CCCB004EB7DC9FF8F6E9935AE1A9A71DEE3A69E52DBFD1CF42543662376`
- Actor-to-actor impact entry: `0x100350FB`
- Ordinary contact-location resolver: `0x1003519E`
- World-object impact entry: `0x100353AF`
- Static-object damage/removal: `0x10013010` / `0x10012E9D`
- Primary physical-update caller: `0x1003880D`
- Compiled BWD loader and `OBJ`/`XPLO` ingestion: `0x10070E92`
- Object-descriptor construction: `0x10070785`
- Evidence type: `static`, full local BWD corpus, independently written Rust
  edge-case tests

Addresses apply only to the exact module hash above.

## Identity namespaces

Three numbers that happen to describe physical actors must remain separate:

- BWD `GP` raw class selects movement callbacks and class-specific control
  rules.
- The low collision-category nibble is `(object_flags & 0x00F0)` and travels
  from a compiled BWD `OBJ` record into the runtime 3D-object descriptor.
- Damage location is the anatomical index 1 through 8 consumed by the general
  Mech damage dispatcher.

The exceptional comparison is therefore not a movement-class test and `0xB0`
is not a body-location value.

## What finds the collision

This document describes what an impact *does*. What finds it is the collision
solver's actor sweep, specified in [actor collision](actor-collision.md) — which
also owns the contact normal these bands read, the collision radius the sweep
measures with, and the counter a collision leaves behind.

Two things from there change how the arithmetic below behaves and are easy to
miss:

- **the "approximate" magnitude is a real approximation**, `max + (mid + min)/4`
  over the absolute components, and it runs up to thirteen per cent *low* off an
  axis. So an oblique collision does less damage than its true closing speed
  would give, and one just over the `2.0` gate may produce nothing;
- **damage lands on the actor that ran the sweep**, with the other credited as
  the attacker. The other actor takes its own damage when it runs its own sweep.

## Ordinary impact severity

Actor collisions use approximate relative velocity magnitude. World collisions
use the moving actor's approximate velocity magnitude. Both enter the same
strict threshold and ordered `f32` arithmetic:

```text
if approximate_speed > 2.0:
    damage = (approximate_speed - 2.0) / 148.0 * 3.0
```

At exactly `2.0` no impact damage is produced; `150.0` produces `3.0`.
For world collisions, the gameplay option gates damage to the moving actor but
does not gate damage sent to a runtime object marked with bit `0x0200`.

## Ordinary contact locations

The global collision normal's Y component divides contact into three bands.
The comparisons and boundary ownership are exact:

| Normal Y | Result |
| ---: | --- |
| `< -0.866` | head |
| `-0.866 .. 0.7071` | side hit selected by relative bearing |
| `> 0.7071` | half damage to each leg |

For a head hit against another actor, damage is mass-weighted:

```text
target_mass = max(target_mass, 1)
head_damage = max(base_damage,
                  base_damage * 2 * collider_mass / target_mass)
```

A world contact retains base damage. Side contacts subtract world heading and
torso pan from the contact bearing, then adjust once into the signed
`-180..180` neighborhood. Their locations are:

| Relative bearing | Location |
| ---: | --- |
| `[-135, -45]` | right arm (6) |
| `(-45, 0]` or `< -135` | right torso (4) |
| `(0, 45)` or `> 135` | left torso (2) |
| `[45, 135]` | left arm (5) |

The ordinary resolver does not select center torso. Its high-normal branch
splits the already computed damage equally between left and right legs.

## Category `0xB0` exception

When the engine's network/session mode is nonzero and a world collider exists
with `(flags & 0x00F0) == 0xB0`, `0x100353AF` bypasses the ordinary path:

- speed is not tested;
- the ordinary collision-damage option is not tested;
- left leg (7) receives exactly `50.0`;
- right leg (8) receives exactly `50.0`;
- effect 13 is emitted at the collider position;
- the collider's static-object slot is removed directly.

When network/session mode is zero, a category-`0xB0` object follows the
ordinary speed path. If runtime bit `0x0200` is also set, `0x10013010` reduces
its hit points directly to zero and uses effect 13 on destruction. Other
damageable categories subtract the truncated impact amount and use the normal
static-object destruction effects after hit points reach zero.

**The ordinary speed path reaches the object too** (read 2026-09-05,
`0x100354CF`–`0x1003550E`): with the node's bit `0x200` set — every node a
`GT\0\0` record names — the same `(speed - 2) / 148 * 3` the Mech's own
arm computes is handed to `0x10013010` at the node's position, truncated
there, so a Mech at walking pace scratches nothing and a hard enough
arrival flattens what it hits. `mercs_sim::mission_runtime` builds it on
the world-collision branch with the actor's velocity as the update found
it; the hit points come from `GT +0x18`, see
effect records, *Static objects*.

The binary gives no trustworthy semantic name to category `0xB0`, so the
reimplementation retains the numeric name.

## Shipped-data result

The read-only `prj-bwd-object-corpus-info` probe scanned all 2,569 resources in
the Titanium `MW2.PRJ` BWD group. One resource is not a BWD file. The remaining
resources contain 18,903 compiled `OBJ` records with these authored category
counts:

| Category | Records |
| ---: | ---: |
| `0x00` | 13,943 |
| `0x10` | 8 |
| `0x60` | 28 |
| `0x70` | 4,214 |
| `0x90` | 386 |
| `0xA0` | 65 |
| `0xC0` | 259 |

No record authors category `0xB0`, and no record authors bit `0x0200`. The
latter can still be attached to a collision record during runtime static-object
construction; it must not be treated as proof that shipped objects cannot take
damage. The zero `0xB0` result is stronger: the loader copies the authored
category into the descriptor, and the full shipped archive contains no such
authored category. Loose installed BWD files were also checked locally and add
no `0xB0` object.

Consequently the exceptional branch is preserved as implemented compatibility
behavior, but it should not be given a fabricated mine, building, or vehicle
identity. Dynamic multiplayer testing is optional unless another data source or
runtime write is found that can create category `0xB0`.

## Reimplementation consequence

Classic mode should keep severity calculation, body-location resolution,
category handling, and static-object damage as separate stages. The Rust kernel
returns explicit actor and collider plans so the gameplay option cannot
accidentally disable object damage, and so the dormant network exception does
not contaminate normal collision behavior. Enhanced physics may replace impact
severity and contact selection behind configuration while retaining the same
damage-event boundary.
