# ADR 0119: The incoming-missile warning shows only the missiles that target the player

- Status: **Accepted**, 2026-11-02, by the orchestrator of the fleet night
  on the `alert` lane's plan; the owner's answer: **Enhanced and Classic
  too**. Built by the `alert` lane. No `RULE` version and no lever: it
  fixes a presentation reading that nothing in the simulation reads back.
- **Amended 2026-11-02 by [ADR 0123](0123-the-incoming-missile-warning-shows-missiles-passing-near.md)**,
  on the owner's answer: any hostile missile, guided or not, whose course
  passes near him warns as well as one aimed at him (a 1,000-unit margin,
  the lever `MERCS_INCOMING_NEAR`). This ADR's rule is that lever's
  negative value, `hud::IncomingRule::TargetsHim`; its measurement below
  stands.
- Related: project notes, E7 (the
  warning, and answer 3: "the incoming-missile triangles can be found from
  each missile's path"); `docs/behavior/ai-weapon-decisions.md`
  (`ENEMYFIR`); `docs/behavior/weapons-and-projectiles.md` (what a missile
  carries, how an unguided one flies).

## Context

The owner, flying: missiles fired at other targets raise the "incoming
missile" warning; only missiles that target him may.

The warning is chosen in one place for every preset and every surface,
`mercs_app::hud::incoming` (`HudState::incoming`, eight at most, nearest
first), and drawn by the Enhanced HUD (arcs, triangles, MISSILE), the VR
HUD, the remade Inner Sphere cockpits' pages and the remade Clan cockpit
(its light bar's INCOMING, its TAC map's chevrons and its `INCOMING n`
line; the Clan cockpit draws them under any HUD style). Classic's
recovered HUD draws no warning at all.

Its test was borrowed from the original's AI, which walks the projectile
pool for itself (`0x1000CC95`): a live missile (the five types that shed a
trail), of another team's, within 50,000 units, closing (its velocity runs
toward him). **Nothing asked where the missile was going**: a volley at a
lancemate beside him, or at an enemy ahead of him from behind, closes on
him for most of its flight, and warned.

The original draws no such warning. Its one cue is `ENEMYFIR`, played once
when an AI makes its missile lock **and its persistent target is the
player**: a target test. And the AI's own `0x1000CC95` is not built in the
simulation (its addresses appear only in the HUD's doc comments), so
nothing the AI does reads this test.

What a missile carries: `Projectile::target`, the handle id a guided
class's seeker steers at, copied from the firing slot's latched target (the
pilot's missile lock); the same id space as `Projectile::source` and
`MissionRuntime::player_shot_source`, and in a net game the wire's
`FireEvent::target`, which the client's copy hands on unchanged. A plain
SRM never carries one; a guided volley fired without a lock carries none
and flies straight; a missile whose target dies has it cleared in flight
and flies on ballistically. Gravity bends the paths of the classes that
fall (Streaks, NARC): about 0.03 units a tick squared, 3,700 units over
500 ticks.

## Decision

**A missile is incoming when it targets the player**
(`mercs_app::hud::targets_player`), among the missiles today's test
already keeps (`hud::closing_missiles`: the trail types, another team's,
within 50,000 units, closing):

1. **One carrying a target warns only when that target is the player**
   (`player_shot_source`), wherever it flies. A missile steered at anyone
   else never warns, even one whose path crosses him.
2. **One carrying none** (a plain SRM, a volley fired without a lock, a
   missile whose target died) **warns when its own path passes within his
   hit sphere plus a margin**: the path carried forward from where it is
   with its velocity and its constant acceleration (gravity included; the
   projectile update's own law, exact for a constant acceleration) over
   the ticks it has left to live (`hud::closest_approach`, at most 6,000);
   his sphere the broad-phase sphere of the very volume a shot is swept
   through (`MissionRuntime::pilot_target`: his chassis' own, measured to
   its furthest vertex), or his chassis' `collision_radius` about his feet
   while he is unplaced. The margin, `hud::INCOMING_MARGIN`, is measured
   (below).

One plain fix of the borrowed test, computed once for every preset:
every surface that draws the warning, under Enhanced and under Classic,
reads the fixed `HudState::incoming`. No `RULE` (nothing in the simulation
reads `HudState`; the fingerprint and the replays cannot move), no lever.

`MissionRuntime::pilot_target` is the one change on the simulation's path:
the per-actor part of `world_targets_along` factored out as `actor_target`
and shared, the same assembly as before (the single-player check:
11 of 11 replays, soak `0x59a0704d2ca632d2`).

### The margin, measured: none

`mercs-app/tests/integration/incoming_alert.rs` (archive, ignored) flies
`med1scn1`, `buz1scn1`, `lut1scn1` and `mcc1scn1` for 40,000 ticks each,
the player standing and then walking a wide circle with his trigger held,
and follows every hostile missile from its first closing tick to its end:
what it carried on that tick, whether the old test and the new rule
warned on each tick, what it struck, and for a missile carrying no target
how far its path ran from his sphere's edge (`excess`, negative inside).
His sphere's radius is 760 on all four. Summed over the eight runs:

| What it carried, what it struck | missiles | warned (new) | closing ticks (old test) | warned ticks (new) |
| --- | ---: | ---: | ---: | ---: |
| guided at him, struck him | 71 | 71 | 13,745 | 13,745 |
| guided at him, struck another actor in the way | 35 | 35 | 5,658 | 5,658 |
| guided at him, struck the world (cover) or expired | 1,521 | 1,521 | 213,693 | 213,693 |
| guided at him, still flying at the end | 10 | 10 | 744 | 744 |
| guided at another, struck that other (`lut1scn1`) | 24 | **0** | 5,694 | **0** |
| unguided, struck him | 37 | 37 | 2,475 | 2,475 |
| unguided, struck another | 1 | 1 | 79 | 79 |
| unguided, struck the world | 106 | 96 | 12,658 | 11,364 |

- **Every missile that struck him warned**, on every one of its closing
  ticks, from the first. Of the 49 that struck him carrying no target on
  some closing tick (the 37 unguided, and 12 guided ones whose target had
  been cleared), the one whose path came nearest his sphere's edge on any
  such tick still ran **153 units inside it**. So `INCOMING_MARGIN` is
  **0**: the sphere alone keeps every such warning up, standing or
  walking.
- **What the old test alone warned of struck someone else or nothing**:
  the 24 guided missiles at a lancemate (5,694 ticks of warning, now
  none), and 10 unguided ones on `buz1scn1` whose paths passed 2,500 to
  8,400 units wide of him.
- The unguided missiles that warned and struck the world: those the
  tally prints (paths more than 300 units inside his sphere, up to 670)
  were stopped by scenery 12,000 to 27,000 units short of him: cover, which the warning does not foresee (nor did
  the test it replaces). `buz1scn1`'s guided missiles at him all struck its
  mesa's scenery the same way.

## Consequences

- A volley at a lancemate, at an enemy he is facing, or at anyone else no
  longer raises MISSILE, the triangles, the Clan bar or its chevrons.
- **A guided missile at someone else whose path crosses him gave no
  warning** (the decision: only missiles that target him). The owner
  wanted those too: ADR 0123 warns of them by their course, the line to
  where the seeker steers.
- An unguided missile aimed at a neighbour standing within about one hit
  sphere of him warns; it may well strike him.
- A missile's warning can come up later in its flight than before: an
  unguided one when its path first runs through his sphere.
- The self-test's log line now counts, over the run, the frames on which a
  hostile missile was closing on him (the old warning) and those on which
  one targeted him (the warning now); `MERCS_SELFTEST_UNTIL_INCOMING`
  waits for the latter.
- **Left for the net lanes**: `closing_missiles` finds a firer's team
  through `runtime.ai` only, so in a net game another *pilot*'s missiles
  read as team `None` and pass the team filter, a teammate's included. The
  target test now removes his guided ones aimed elsewhere; an unguided
  teammate's missile whose path crosses him still warns. Not changed here:
  which team another pilot is on in a net game is the net lanes' to say.
