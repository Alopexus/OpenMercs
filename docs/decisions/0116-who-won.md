# ADR 0116: Who won: the server sends the match's scores, the HUD draws the kills line, and the end says the result

- Status: **Accepted**, 2026-11-02, as group 1 of
  project notes
  (*A suggested order*; item 1, "Nobody is told who won"), built by the
  overnight fleet's `net-a` lane under
  [ADR 0107](0107-multiplayer-is-planned.md). No `RULE` version: nothing
  here reaches a single-player flight or the simulation's step.
  **Amended** 2026-11-03 by the fleet's `net-score` lane: the kills line
  and the score count different things, and the end says so when his
  differ (section 5); no wire change.
- Related: [ADR 0112](0112-the-network-layer.md) (the wire; protocol 10),
  [ADR 0113](0113-many-pilots.md) (the match's end),
  [ADR 0114](0114-the-windowed-client-joins-a-match.md) (the windowed
  client, its message bar and its end).

## Context

The simulation keeps a net game's score as the original did
(`mercs_sim::score`, `docs/behavior/netmech.md`, *The score*): the kill
matrix, each player's score, the HUD's kills line and the leader. Nothing
outside its own tests read it. No message carried a score,
`ServerReliable::MatchEnded` said only *objectives* or *host*, the server's
console named no kill, the HUD drew no kills line, and two players finished
a match with no result.

Two more things stood between the end and the player:

- A `--connect` client has no launch, so it flies the Enhanced
  presentation, and the Enhanced HUD empties the message bar (the owner,
  2026-10-01: its lines are spoken instead). The network client's lines
  are not spoken, so "The match is over" was never on the screen.
- The server closes every connection a second after the end, and a
  disconnect ended the client at once, so its five-second hold of the end
  was cut to about one.

## Decision

### 1. The wire: `ServerReliable::Scores` (protocol 10)

A `ScoreBoard` on the reliable stream (tag 5): one `ScoreLine` per pilot
seat that has been flown (slot, display name, score, kills line; the two
figures zig-zag variable-length, a name at most `MAX_NAME_BYTES`, at most
`MAX_PLAYERS` lines), and the leader (`None`, a slot, or a tie). Sent to
every client in the match whenever a figure or a name changes, and to a
client on its joining. The stream is ordered, so the last board before
`MatchEnded` is the final one; `MatchEnded` itself is unchanged.

Every player's kills line travels, not only the receiver's: it is a count
of what each destroyed, which the original's score list (the objectives
key's second press) shows anyway; the client draws only its own.

### 2. The server's tally (`mercs-server/src/score.rs`)

The server reads the simulation's own tally after every step
(`WorldView::tally`: the matrix, the kills lines, the players' groups,
each pilot's wire id, `killed_by`) and only names it:

- **The board** lists every pilot slot among the matrix's eight that has
  had a client or has a figure other than nought, with the name its client
  last gave (kept after a leave). **The leader** is the simulation's rule
  (`Score::leader`: the best score, a tie when shared, none in a team game)
  over the board's lines, not over seats nobody flies.
- **The console** (`config.log`): `server: kill: Ann (slot 0) killed Bob
  (slot 1) at tick T` for each rise of a matrix cell (a team kill says "his
  teammate", a pilot's own death "destroyed his own Mech"), `server: kill:
  Ann (slot 0) destroyed actor 1234 (+1 on his kills line)` for a kills
  line's move no player's death explains, `server: scores: Ann 1, Bob 0;
  leader Ann` when a score changes, and at the end, after "the match
  ended", `server: final scores: ...; winner Ann (1)` (or `a tie at 2:
  Ann, Bob`, or `a team game names no winner`). At its start the server
  prints each pilot slot's actor id.
- **A self-test's lever**: `mercs-server --weaken <id>@<seconds>`
  (`HostConfig::weakens`, `WorldView::weaken`) leaves the actor no armour
  and a sliver of structure, so the next shot kills it and the death is
  scored to the shooter. `--kill`'s deaths have no attacker and score
  nothing.

### 3. The client

- **The kills line**: `HudState::kills` (`None` in single player), drawn
  by the recovered HUD's pass as `Kills: %i` in element 29, in the running
  set only, beside `AUTOPILOT` and `MASC`, so under the Enhanced HUD too
  (which keeps those). The figure is his own slot's line on the newest
  board, nought before any.
- **The end**: at `MatchEnded` the message bar is emptied and takes two
  lines, the reason ("The match is over: the host ended it.") and the
  result ("Bob wins with 1. You 0." / "A tie at 2: Ann, You." / a team
  game's "Scores: ..."; "You" for his own line, at most four more names).
  The console says `net: scores: ...` on each new board and `net: final
  scores: ...` at the end.
- **Under the Enhanced HUD** (the orchestrator's decision for the owner,
  2026-11-02): the Enhanced HUD has no message surface of its own, so in a
  net game the lines the network client put on the bar (his ending, the
  end and the result) stay on it, and nothing else does. (Since ADR 0134
  the Enhanced HUD draws them and the kills line itself, in a band under
  the compass.)
- **The hold** (decided likewise): ten seconds from the end, which a
  disconnect no longer cuts; the bar's banner lasts as long
  (`VOICE_DURATION_TICKS`, 1,810 ticks).

### 4. Not taken

- **Pilots past the eighth score nothing**: the original's matrix is eight
  by eight, and `mercs_sim::score` keeps it so. Enhanced seats up to
  sixteen; scoring them is a later Enhanced departure (a wider matrix
  above the recovery), decided by the owner.
- The in-flight score list (the objectives key's second press, `hud.md`
  element 19) and kill lines on the message bar (group 2's `presented`
  lines bring the latter).

### 5. The kills line and the score count different things (amended 2026-11-03)

The fleet's `net-lines` lane saw `KILLS 1` on the HUD and "A tie at 0" at
the end of a bet1scn1 net game (four pilots, the server's `--weaken
513@50`). Measured again by `net-score` from `91945835`'s release build
(`<lane-scratch>\net-score\run-before`): the pilots were actors 512,
516, 517 and 518 (`server: the pilots' actor ids`); **513 is one of the
scene's three AI actors**. `server: kill: Client (slot 0) destroyed actor
513 (+1 on his kills line) at tick 15946`; the matrix did not move, so
every score stayed 0.

Neither is wrong. They are the original's two counts (`docs/behavior/
netmech.md`, *The score*), kept as it kept them:

- **The kills line** (`0x10035EF6`, `Score::count_on_line`): +1 for any
  victim hostile to him, -1 for one of his own group, whatever it is, an
  AI actor included.
- **The score** (`0x10021F74`, `Score::scores`): the kill matrix, the
  Mechs of players alone.

On a MercNet map they always agree: each of the thirteen places only its
pilots (4 actors for 4 pilots, `mercs-server --map <id> --pilots 4`,
`<lane-scratch>\net-score\census`). They part only on a
single-player scene flown as a net game (`--scene`, `Fly-Fleet.ps1 -Net`'s
default bet1scn1), which the original never did. Whether the scene's AI
should count toward the win changes what a match scores, so it is the
owner's (`notes/questions.md`, net-score); nothing scores differently.

**The display fix, both presets**: when his kills line and his score
differ, the end's result line says what was not scored, "A tie at 0: You,
Bot1, Bot2, Bot3. Your 1 AI kill is not scored." (`net_play::unscored`:
the difference is his kills of things that are not players, the scene's
AI); the console's `net: scores:` and `net: final scores:` give each
differing line its kills, "You 0 (kills 1)". With no difference, as on
every MercNet map, the lines are as before. The HUD's kills line keeps the
original's count and words.

Seen working (2026-11-03, `bc23032d`'s release build, the same bet1scn1
game, `<lane-scratch>\net-score\run-after`): `server: kill: Client
(slot 0) destroyed actor 513 (+1 on his kills line) at tick 15902`; the
console `net: final scores: You 0 (kills 1), Bot1 0, Bot2 0, Bot3 (left
early) 0`; the band under the compass (960x600) held `KILLS 1` over "The
match is over: the host ended it." and "A tie at 0: You, Bot1, Bot2, Bot3
(left early). Your 1 AI kill is not scored." (`crop-after-end.png`
beside the run).

## Consequences

- Server, bots and client are flown from one build: protocol 10 refuses 9.
- `mercs-server`'s world-view rule holds: `score.rs` reads only the
  `Tally` that `world_view` hands it.
- The message bar under the Enhanced HUD is no longer empty in a net game
  when the network client has posted; single player is unchanged (no
  `NetPlay`, so nothing is let through).

## Seen working (2026-11-02)

The windowed client's self-test (`tools/perf/net-client-selftest.sh`) on
the MercNet map FRE2 (`--map FRE2 --pilots 4 --regeneration`, the server
`--weaken 513@20 --end-after 110`, the client `--net-lock 2 --net-fire 1
--net-face 513`), once under each HUD: the client's missiles killed the
weakened Bot1 at tick 13961 (`server: kill: Client (slot 0) killed Bot1
(slot 1)`), the kills line went from `Kills: 0` to `Kills: 1`, and at the
end the bar held "The match is over: the host ended it." and "You win
with 1. Bot1 0, Bot2 0, Bot3 0." through the server's disconnect until the
window closed ten seconds later (`present` runs on after the end: the
input clock stamps ticks with no server). On bet1scn1 the pilots start
1.4-1.7 km apart and no lock was made in two minutes; the end showed "A
tie at 0: You, Bot1, Bot2, Bot3.".

Left for the owner's look: under the Enhanced HUD the bar's top line is
drawn over the compass tape (the bar keeps the recovered HUD's place); under
the recovered HUD the bottom line's end runs under the radar's range
figure.
