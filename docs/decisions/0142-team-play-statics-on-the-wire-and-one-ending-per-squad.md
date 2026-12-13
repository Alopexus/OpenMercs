# ADR 0142: Team play: the world's scenery on the wire, one ending per squad, the winner

- Status: **Accepted**, 2026-11-03, built by the fleet's `net-team` lane
  (round three). The owner's answer of 2026-11-03: team play under both
  presets ("Classic too"), following the original's team game; a departure
  from the original comes back to him first. A net game's rule, not a
  ruleset's: no `RULE` version. **Protocol 19** on its branch, and 19 as
  merged (the first of the round's three branches that took 19).
- Related: [ADR 0113](0113-many-pilots.md) sections 2, 7 and 13 (friend and
  foe between groups, a pilot's death and the match's end, the objectives'
  network twins), [ADR 0133](0133-sixteen-pilots-under-both-presets.md)
  (eight a squad), [ADR 0114](0114-the-windowed-client-joins-a-match.md)
  (the client's copy, posed and never stepped),
  [netmech.md](../behavior/netmech.md) (*The score*, *Packets*),
  project notes
  item 14, section 2's rows "Free for all, team" and "Team maps' base
  goals", and section 6's group 8; the plan's D12.

## Context

Only Mechs, vehicles, emplacements and craft were on the wire. A building
the server destroyed stood on every client, and moving scenery stood where
the assembly left it, on the client's copy, which is never stepped. The
team maps' goals are statics: each squad's mandatory objective is to
destroy the other's base (BAS1, BAS2, BAS4) or squad A's to destroy the
command post (BAS3). The mode was not settable; every client was told team
0; `MatchOptions::team_game` was never set; and the match's end watched
pilot 0's group's star alone, its announcements his group's alone.

**The team maps' tables** (measured, the archive's four maps seated two a
squad): each squad's star holds a bootstrap, an optional "destroy the
other squad's pilots", a mandatory "destroy these statics", and control
records. On BAS1 and BAS4 the other squad's pilots dead succeeds the
squad's star and fails the other's; on every map a squad's goal met
(either objective, the record's mode "any") fails the other squad's goal
record, so the other's star fails on the same pass or the next. BAS3's
defenders (squad B) have no goal of statics: their mandatory record is a
timed order that only squad A's pilots' deaths complete.

**The original's `SU`** (read for this ADR, `mercsw.dll`): on the local
group's star succeeding (status 2 only) in a network game, the machine
stores its own index as the winner and broadcasts a two-byte `SU`, unless
it has already received one (one guard for both directions). A receiver
posts `'%s' successful.` with the sender's name on the message bar (the
network lines' priority `0x50`, about ten seconds, as `'%s' exited the
game.`) and stores the sender as the winner. **A received `SU` ends nobody's
mission**: each machine's end latch (`0x10042414`) has one setter, its own
group's star going terminal (success, failure or time). The winner index
is read by nothing in flight; the shell's results read it from
`MW2CAR.CFG`.

## Decision

### 1. The world's scenery on the wire

- **A destroyed static** (`ServerReliable::Scenery`): after each step the
  server (`WorldView::destroyed_statics`) names each newly removed scenery
  piece whose static took its last hit point (`damage_static` leaves it at
  0 and marked destroyed), one piece a static; a registered child, a
  wreck's pieces and a static's other pieces fall with it on the client as
  they did on the server. Every client in the match is sent them as they
  fall, and a joining client every one so far. The client destroys each on
  its copy (`MissionRuntime::present_destroyed_static`): the hit's
  effects at the middle of the piece, its removal, its children, its wreck,
  credited to nobody. *The blast is lit at the piece's middle, not where
  the shot struck* (a labelled stand-in).
- **Moving scenery** (`Snapshot::scenery`): each snapshot names the path
  tasks that moved in the last second, at most eight, the latest first,
  and one still task in turn, each as its carried transform's three rows
  (`f32`) and whether its pose is a number (`WorldView::scenery_poses`).
  The client poses its copy's task there and carries its statics and
  colliders with it, as the step's carry does
  (`MissionRuntime::present_path_task`, the carry now one function the
  step shares). A task the server has never moved is never named.

### 2. The team game

- **The mode**: a MercNet map's, its limits' first word (`TEAM` on BAS1 to
  BAS4), as the shell lists a map under one mode alone; `--team` sets it on
  a scene of the archive and is refused on a free-for-all map.
  `MatchOptions::team_game` (the record's `+0xA`) is set, carried in the
  match's settings to every client and bot.
- **Each pilot's team on the wire**: the welcome's `team` and the roster's
  are his group, his squad in a team game (squad A is 0), his own in free
  for all; a team chat reaches his group. Discovery's mode is the shell's
  mode byte, bit 1 a team game (2).
- **Friend and foe by team**: already the groups' (ADR 0113 section 2,
  every group friendly to itself and hostile to every other); a team map's
  seats fill each squad's group in turn (ADR 0133).

### 3. One ending per squad (D12) and the winner

- **The match ends when each squad's goals have ended**
  (`MissionRuntime::team_game`, `team_stars`): every group a pilot or bot
  flies in that has a star, terminal, as each original machine latches its
  own mission on its own group's star. On the team maps both squads' stars
  end on the same pass or the next.
- **Each squad hears its own** (`announces`, `speak_to_group`): a team
  game announces every squad's objectives and result to that squad's
  pilots, each machine its own player's group's; outside a team game the
  mission's group as before.
- **The winner** (`MissionRuntime::winning_team`): the squad whose star
  succeeded. The match's end says it (`MatchEnd::Won(team)`); the client's
  bar's end lines say "The match is over: squad B's goals are met." and
  "Your squad (B) wins." or "Squad B wins." before the scores.
- **`SU`** (`ServerReliable::Success(slot)`): once a match, when a squad's
  goals succeed, the server names that squad's first pilot by slot, and
  every client but his posts `'<his name>' successful.` at the network
  lines' priority, as the original's receiver does. A squad of bots alone
  sends none.
- **A self-test's lever**: `mercs-server --fell <squad>@<seconds>`
  destroys the statics that squad's goal binds, credited to nobody
  (`WorldView::fell_goal`), so a run shows a base fall and the match end
  without a pilot aiming.

## Seen working

Flown on 2026-11-03 with the windowed client, release binaries from
`76b7d349`, on loopback (`127.0.0.1`): the client in slot 0 (squad A) and
five `mercs-bot`s, six pilots in two squads of three, `--fell` 25 s in,
the client's walk turned toward a piece of the base that falls
(`--net-face-scenery <piece> --net-stand-off 120`). Script
`<lane-scratch>\net-team\fly-bas.sh <map> <rules> <piece> [squad]`
(over `tools/perf/net-client-selftest.sh`); logs and frames in
`<lane-scratch>\net-team\fly\<map>-<rules>-fell<squad>[-late|-squadB]\`;
one contact sheet a run (two frames before the fall, the frames after,
the end lines) in `<lane-scratch>\net-team\stills\`.

| Map | Felled | Enhanced | Classic |
| --- | --- | --- | --- |
| BAS1 | squad B's goal: squad A's base, pieces 31, 33, 45 | seen | seen |
| BAS2 | squad B's goal: pieces 7, 9 | seen | seen |
| BAS3 | squad A's goal: squad B's command post, pieces 7, 9, 11 | seen (felled at 145 s; and with the client in squad B) | seen (felled at 145 s) |
| BAS4 | squad B's goal: piece 45 | seen | seen |

In every run the client's own log says:

- **The base falls on the copy**: `net: the server destroyed scenery
  pieces [...]`, then `net: scenery piece N destroyed on the copy at tick
  4556` (4557 on two runs) for each piece, four or five ticks after the
  server's `scenery destroyed at tick 4552`; the stills show the base
  standing before and in pieces, burning, after (BAS1's bunker beside the
  client, BAS2's tower, BAS4's antenna bunker, BAS3's command post).
- **Each squad's ending**: the server tells each squad its own result line,
  spoken head 98 to the losing squad's three pilots and 99 to the winning
  squad's (`server: told pilot N: ... spoken {98: 1}`); the client counts
  the one it was told (`told ... spoken 1`) on the same second. The
  client's log counts the spoken line and does not name it.
- **The success**: `net: success of slot 3: "'Bot3' successful."` and the
  bar's `top "'Bot3' successful."` (BAS1, BAS2, BAS4); on BAS3 the client
  is the succeeding pilot, so its log has `"'Client' successful."` and its
  bar posts nothing, as the original's receiver posts only another
  pilot's `SU`; the BAS3 run with the client in squad B (`BOTS_FIRST=3`,
  slot 3) posts `'Bot1' successful.` on its bar.
- **The winner**: the bar's end lines `"The match is over: squad B's
  goals are met."` and `"Squad B wins. Scores: You 0, ..."` (BAS3: `squad
  A's goals are met.` and `"Your squad (A) wins. ..."`, and `"Squad A
  wins."` for the client in squad B); the server's `squad B wins: its
  goals succeeded` and `the match ended (Won(1))` 364 ticks after the fall.

BAS3 first flown with the fall at 25 s put the command post 1.7 km from
the client, a speck in the frames; flown again with `--fell 0@145` the
client stood about 240 m from it as it fell. BAS3's defenders' win (by
killing squad A's pilots) was not flown: only the attackers' win.
Prediction over the runs: 0 to 3 corrections in 512 to 4,336 server
states compared.

## Consequences

- **Single player is unchanged**: the new paths run only with
  `World::multiplayer` and the match's team game, or are hooks only a net
  game's client calls; the step's carry is the same code moved into one
  function. `lane-sp-check.sh` holds the eleven replays and the soak.
- **Free for all is unchanged**: its end is still the mission's group's
  (pilot 0's) star. Whether a free-for-all map's stars end anything, and
  whether its end should watch every group as the team game's does, is not
  measured (a question for the owner).
- **Not done**: the respawn's objectives reset already runs per group
  (ADR 0113 section 13), but a regenerating pilot on a team map whose squad
  has lost is not measured; BAS3's defenders win only by squad A's pilots'
  deaths, which no run here flew; the results screen and `MW2CAR.CFG`'s
  stats block; squad logos and affiliations.

The tests: `mercs-session` `net_game::tests::on_the_team_maps_each_squad_has_its_ending_and_the_winner_is_named`
(each map, each squad's goal felled, a team game and its control);
`mercs-server` `tests/scenery.rs` (a static destroyed on the server falls
on the copy; moving scenery stands where the server carries it, spa2scn1
and bet2scn1; each with a control told nothing) and `tests/team.rs` (a
loopback match on BAS1, four pilots, squad B's goal felled: the statics,
the success, the winner; the control outside a team game).
