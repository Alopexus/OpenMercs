# ADR 0133: Sixteen pilots in a net match under both presets: every pilot scores, and a free-for-all map's seats past its starts fly in groups of their own

- Status: **Accepted**, 2026-11-03, the owner's answer of 2026-11-02 ("We'll
  want 16 pilot support for Enhanced and Classic multiplayer modes, so
  it'll be a change for both"), built by the fleet's `pilots16` lane under
  [ADR 0107](0107-multiplayer-is-planned.md). Both presets: the match's
  rule, not a ruleset setting. **No `RULE` version**: the kill matrix is
  not saved, recorded or folded into any fingerprint (the soak's and the
  replays' folds read no score), single player keeps none (it is written
  only when `World::multiplayer`), and the groups given past a map's
  starts are a net game's assembly alone. Protocol 16 (the board's bound)
  on its branch; merged with ADR 0132's 16 as **protocol 17** (the
  round's candidate; `PROTOCOL_VERSION`'s doc comment keeps the steps).
- Related: [ADR 0113](0113-many-pilots.md) (the starts and star files,
  section 1; friend and foe over the sixteen groups, section 2; the score,
  section 15), [ADR 0116](0116-who-won.md) (the board; its *Not taken*
  "pilots past the eighth score nothing" is this), [ADR 0127](0127-a-leavers-mech-stands-and-his-entry-is-kept.md)
  (the closed entries), design notes section 6
  group 10 and section 2's *Max players*.

## Context

A match seats sixteen (`mercs_net::msg::MAX_PLAYERS`), but:

- **The kill matrix counted eight** (`mercs_sim::score::PLAYERS`, the
  original's eight by eight at `0x101FD732`), so pilots 9 to 16 scored
  nothing: no matrix cell, no kills line, no board line.
- **The board's bound was sixteen lines**, and ADR 0127's closed entries
  (a leaver's line kept for the report) were kept only in the eight lines
  the matrix left over.
- **On a MercNet map past its starts**, `mercs_server::map_seats` puts
  seat `p` at start `p % starts`, so with sixteen on a free-for-all map of
  eight starts the ninth pilot stood in the first's group: his friend, a
  kill between them a team kill. Every scene includes only `en00star` to
  `en07star`, one per start, so a seat cannot simply be written into a
  ninth star file.
- Classic's cap (8 players, 4 on the arenas, each map's `lim0`) was never
  enforced; the owner wants sixteen under both, so there is no cap to add.

The census (the lane's notes, `<lane-notes>\pilots16.md`):
nine free-for-all maps with eight starts each (FAL1, FRE1, FRE2, FRE3,
FRE5, FRE7, FRE8, FREA, FREB; `lim0` `FREE`, FRE7 and FRE8 `MAXPLAYERS
4`), four team maps with two (BAS1 to BAS4, `TEAM`, `MAXPLAYERS 8`).

## Decision

1. **The matrix is sixteen by sixteen** (`mercs_sim::score::PLAYERS = 16`),
   both presets. The first eight's cells, scores and kills lines are the
   original's arithmetic unchanged; the rest are the same rule over more
   seats. `MissionRuntime::kills_line_of` answers for all sixteen.
2. **The board carries 32 lines** (`mercs_net::msg::MAX_SCORE_LINES =
   2 * MAX_PLAYERS`, protocol 16): sixteen live and up to sixteen closed
   entries (`mercs_server::score::CLOSED_KEPT = 16`, the oldest dropped
   past them). `Scorer` lists every one of the sixteen slots.
3. **A free-for-all map's seats past its starts fly in groups of their
   own, 40 m ahead of their start** (`mercs_assets::mwm::own_groups` and
   `mercs_session::net_game::give_seats_their_groups`, a **labelled
   stand-in** until the owner places real extra starts). Seats are still
   written into the start's star file (the scenes include only eight), and
   each seat after the first of his start's group is given the next group
   from 8 to 15, in seat order: with sixteen on eight starts the seats are
   groups `0, 8, 1, 9, ... 7, 15`, every pilot every other's enemy
   (`GroupRelations::every_group_hostile` covers the sixteen groups). On a
   team map every seat keeps his squad's group (eight and eight, the map's
   formation 40 m apart). **Measured first**: the assembly stands a
   free-for-all map's second Mech of a start's group exactly on the first
   (all nine maps, both presets), facing away from him, so such a seat is
   stood `PAST_THE_START` (40 m, the team maps' spacing) along his start's
   first's heading, facing as he does; the first step sets him on his
   ground. `MercNetMap::free_for_all` reads `lim0`'s mode word. Both
   `assemble_match` (the server, the bots' prediction, the client's
   sandbox) and the client's own build of the match (`net_play::start`,
   before the slot's pilot is made pilot 0) apply it, from the same map and
   seats, so the wire carries nothing new for it. A match of no more seats
   than starts is untouched.
   **Its known cost** (the archive test's census five seconds on, both
   presets alike): FRE3, FRE5, FRE8, FREA and FREB clean; FRE2's seats
   stand up to 15 m above or below their start on its hills; FAL1's starts
   are raised, and all eight of its seats past them drop 7 to 42 m off the
   start's ledge; FRE1's seat 3 is pushed 44 m and FRE7's seats 5, 11, 13
   and 15 up to 117 m (walls ahead). Better than standing on the start, as
   the assembly did before; the owner's real starts replace it.
4. **`--pilots`** stays 1 to 16 on a map (`max`: one per start) under
   either `--rules`.

## Not taken

- **The real extra starts**: the owner places them with the maps; the
  question is in `<lane-notes>\questions.md`
  (pilots16). The stand-in puts two hostile pilots 40 m apart at each
  start, and on FAL1 and FRE7 off a ledge or against a wall.
- **A campaign scene with fewer Mech spawns than seats** still refuses
  (`assemble_seats` returns `None`; only lut1scn1 seats sixteen or more):
  the multiplayer modes are the MercNet maps', and a co-operative scene's
  extra seats would need spawns the scene does not author.

## Consequences

- Server, bots and client are flown from one build: protocol 16 refuses
  15.
- Single player cannot see any of it: no score is kept and no group is
  given outside a net game; the eleven standard replays and the soak are
  unchanged.
- The tests: `mercs_sim::score::tests` (the ninth's and thirteenth's
  kills, nothing past the sixteenth), `mercs_server::score::tests::the_ninth_and_later_pilots_score`
  (slot 9's kill on the console, the board and the final line; sixteen
  closed beside sixteen live across the wire), `mercs_assets::mwm::tests::seats_past_the_starts_fly_in_groups_of_their_own`,
  `mercs_net::msg::tests::scores_round_trip`, and the archive tests
  `mercs-server/tests/sixteen.rs`: `every_map_seats_sixteen_under_both_presets`
  (all thirteen maps, Classic and Enhanced: sixteen pilots, sixteen groups
  or two squads of eight, each pilot's actor in his group, every pair's
  relation, none standing on another, each seat past the starts 40 m ahead
  facing as his start's first, and the census of where they stand five
  seconds on; the eight-seat control) and
  `a_kill_by_a_pilot_past_the_eighth_is_scored` (slot 12 kills slot 3 on
  Sandbox under both presets: the matrix, the kills line, the console, the
  board, the final line).
