# ADR 0337: A lancemate has his chassis's part boxes, throws and pivots, as every other Mech does

- Status: **Accepted for its own branch**, 2026-12-23, on the owner's word ("go
  ahead with the fix in it's own branch please"); merged on his word after he
  has seen it. Both presets: a career launch's assembly, not a ruleset setting.
  No `RULE` version and no wire change, as [ADR 0129](0129-every-pilots-mech-has-its-part-boxes.md)
  had none for the same fault in a net game's pilots.
- Related: ADR 0129 (every pilot's Mech has its part boxes), ADR 0321 (the hired
  aerotech, seated the same way), `docs/behavior/damage-resolution.md`.

## Context

While the launch trailer was filmed, every Mech blown up vanished in its
explosion with none of its pieces thrown. The owner: "it's important that it's
chunks and pieces are destroyed normally as they are supposed to in the game, not
simply disappearing and being replaced by an explosion." The film seats its cast
as a career launch seats the lance.

`MissionRuntime::new` makes seven tables as long as the mission's own actors:
what each section throws, what a wreck scatters, which throws carry a muzzle, the
torso's and an emplacement's pivots, the landing nodes and the nodes thrown so
far. `mercs_session::launch` seats the career's lance (and the hired aerotech)
afterwards, and `mercs_session::coop` its people. Each grew the placements, the
handles and the report's lists, and none of the seven. `assembly::configure` then
fills them by `get_mut`, which passed over every index past the end, silently.
`launch::tables_agree`, the check against exactly this, did not know them.

A person's own Mech in co-op keeps its tables on his pilot (ADR 0129), so there
the gap reached only the lance the AI flies.

## What was measured

`crates/mercs-session/tests/lancemates_come_apart.rs`: `bet1scn1` as a career
launch, the player and two lancemates in a `cmd00std`. An arm's structure and then
the centre torso's taken to zero, and the pieces with a drawn part counted; and 24
lines at the middle of the left leg's largest part, with the spread's 24 draws.

| | Pieces with the arm | Pieces at the death | 24 shots at the left leg |
| --- | --- | --- | --- |
| Lancemate, before | 0 | 0 | HD 3, LT 4, CT 1, RT 4, LA 3, RA 3, **LL 3**, RL 3 |
| Lancemate, after | 1 | 12 | **LL 24** |
| The mission's own enemy (the control) | 1 | 12 | |
| The player (the control) | | | LL 24 |

The pieces are the same under Classic. So a lancemate's Mech took each hit in a
section drawn at random, its head as often as any other (the resolver's spread for
a Mech with no part box), lost no limb to be seen, and left nothing at its death.

## Decision

1. `MissionRuntime::seat_actor` adds a Mech after the mission is built: the
   placement, the handle and an empty place in every table. The launch and the
   co-op seating both use it, and nothing else pushes to `actors`.
2. `tables_agree` reads the runtime's tables too (`MissionRuntime::actor_tables`),
   so one missed again is said at the launch and stops a debug build.
3. **The hired aerotech's fighter keeps what he had**, empty places
   (`MissionRuntime::clear_actor_tables` in `assembly::configure`). `RULE` 150's
   conduct and the seven maps he is lost on were measured with the spread, his own
   hit area is being decided with it (ADR 0322), and a recording of `RULE` 149 holds
   the second he is lost: with part boxes, 45 on `gra2scn1` and not 48.

## Consequences

- A lancemate is struck where the shot lands, his limbs come off and stop later
  shots, his torso carries its boxes as it turns, a weapon whose muzzle went with
  an arm goes with it (`RULE` 95), a fall tests his two body nodes, and his death
  throws his pieces. He no longer loses his head to a shot at his leg.
- The hired aerotech's fighter still takes his hits by the spread and throws no
  pieces, until his hit area is decided. (It was on 24 December: from `RULE` 150 he is struck where he is hit, in his own
  fighter, [ADR 0322](0322-the-hired-fighter-answers-craft-and-flies-in-classic.md); a recording from before keeps this.)
- A flight recorded with a lance before this can part from its recording once a
  lancemate is hit. Flights with no lance do not move.
- In co-op both sides must be the same build, as they must already.

## Checked

The committed standard runs replay to every checkpoint, and the recorded flight
exactly. The career tests, the lance and formation tests, the hired aerotech's on
his maps, the co-op seating and MASC pass, with the crates' own tests. The full
archive suites were not run.
