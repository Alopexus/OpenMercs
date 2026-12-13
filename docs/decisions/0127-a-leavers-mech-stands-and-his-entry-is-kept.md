# ADR 0127: A leaver's Mech stands through his rejoin grace, and his entry is kept for the report while the slot's next pilot starts afresh

- Status: **Accepted**, 2026-11-02, the owner's two decisions of that day
  on group 3b's known gap (ADR 0114, *Joining and leaving, second half*),
  built by the fleet's `net-leave` lane under
  [ADR 0107](0107-multiplayer-is-planned.md). Both presets: the server's
  rule, not a ruleset setting. No `RULE` version: nothing here reaches a
  single-player flight; the simulation gains one net-game-only entry
  (`MissionRuntime::seat_newcomer`) that single player never calls.
  Protocol 15. **Amended** 2026-11-03 by the fleet's `left-early` lane
  after the owner's flight: the match's end closes a leaver's entry
  still inside his grace (section 3); no wire change.
- Related: [ADR 0114](0114-the-windowed-client-joins-a-match.md) (group
  3b: the leaver, the kept slot, `HostConfig::rejoin_grace`),
  [ADR 0116](0116-who-won.md) (the board, `mercs-server`'s `score.rs`),
  [ADR 0113](0113-many-pilots.md) (the silent bits, section 12; the
  regeneration, phase 2's D5).

## Context

Group 3b built the original's leaver: his Mech destroyed with no attacker
as he leaves (`0x100208AB`; not once the match's end is latched), `'Name'
exited the game.` on every bar, and, ours, his slot kept for his identity
for 60 s. Its known gap: after the grace, the next player to join took
the slot's wreck and its row of the kill matrix, so he started dead and
with another man's score.

The owner decided (2026-11-02):

1. **A leaver's Mech stands through the rejoin grace**: where he left it,
   standing, for the 60 s; if he rejoins he takes it back as it was; if
   he does not, it is destroyed (with no attacker, as before) when the
   grace ends. A silent pilot (connected but quiet) keeps standing as
   before.
2. **A leaver's row of the kill matrix is kept for the end report**,
   marked as having left early, and **the next player to join gets a new
   entry of his own** rather than the leaver's row or wreck.

## Decision

### 1. The leaver's Mech stands, silent, through his grace

`Host::leave` with a grace (his identity known and
`HostConfig::rejoin_grace` above nought) no longer queues his Mech for
destruction. The Mech steps neutral input (no client flies it, as an
unflown slot's), and the server sets the simulation's silent bits on it
(`MissionRuntime::set_pilot_silent`, ADR 0113 section 12): off the radar,
passed through by the collisions, no target, as a pilot who stopped
sending is after 910 ticks: nobody can lock it or select it, and Mechs
walk through it. **A shot aimed at it by hand still lands** (the bits
skip the movement sweep, the radar and the target keys, not the shots'
hits; the original took a silent Mech off every other machine's drawn
world instead, which the server here does not), so it can be destroyed
meanwhile, the kill the shooter's, and he comes back to its wreck: asked
of the owner in the fleet's questions. The board says he is gone and
every bar that he exited, as before.

- **He rejoins** (his identity, within the grace): the bits are cleared
  as he is welcomed into his slot, and he flies his Mech from where it
  stands.
- **The grace runs out** (`Host::expire`): the bits are cleared and his
  Mech destroyed with no attacker (`WorldView::kill`, which the kill
  matrix does not count, as the original's killer -2); his entry is
  closed (section 2) and the slot marked vacated. Not once the match's
  end is latched: then his Mech stands to the end, as group 3b's did.
- **No grace** (`--rejoin-grace 0`, or no identity): as the original, his
  Mech destroyed as he leaves, and his entry closed then.

`HostReport::departures`' third field now says whether his Mech was
destroyed *at* his leaving (false through a grace);
`HostReport::expiries` lists each grace run out (the pilot, the tick, and
whether his Mech was destroyed).

**A departure from the original**, which destroyed a leaver's Mech at
once (it had no rejoining to keep it for). Recorded in
[divergences-from-the-original.md](../divergences-from-the-original.md).
Back to the original's rule: `mercs-server --rejoin-grace 0`.

### 2. His entry closed and kept; the slot's next pilot afresh

**The score is the server's record, beside the simulation's matrix,
which does not change.** The simulation's kill matrix stays the
original's eight by eight by pilot slot; the server's `Scorer` (ADR 0116)
already names its rows. It now also keeps, per slot, a **base**: the
score and kills line that the slot's closed entries took with them. When
a pilot's entry closes (his grace ran out, or he left with none),
`Scorer::close` keeps his line as it stood (his name, his score and kills
line less the slot's base) as a **closed entry**, sets the slot's base to
the tally's figures, and clears the slot's name. The slot's live line
then counts from nought: the next pilot in it is scored by the matrix's
rises from there, not from the leaver's row. Kills *of* the slot's pilots
are the killers' and stay theirs.

- **On the wire** (protocol 15): a closed entry is a `ScoreLine` with
  `Presence::Left` (the presence field's fourth value), after the live
  lines; `ScoreBoard::line(slot)` passes such lines, so a slot's live
  line is still found by its slot. At most eight closed entries are kept
  (`score::CLOSED_KEPT`: the board's sixteen lines less the matrix's
  eight), the oldest dropped.
- **The leader** is the sim's rule (`Score::leader`) over every listed
  line, closed ones too: in the original a leaver's row stood to the end
  and could lead. A closed entry leading is `ScoreLeader::Left(index)`,
  the board's line at that index (the leader field's fourth value);
  `ScoreBoard::leader_line` finds either kind.
- **Said so**: the server's console and final line write `Name (left
  early)`; the client's final scores and result line too, and a closed
  entry in his own slot is never "You". No bar says he exited again when
  his entry closes.
- **The end closes every leaver's entry** (amended 2026-11-03; section
  3): as the match ends, before the end's board and `MatchEnded` are
  sent, `Scorer::close_leavers` closes the entry of each pilot slot
  whose pilot left and is not back, so the end's report names him `Name
  (left early)` wherever it is read.

**His Mech is the newcomer's own.** When a pilot is welcomed into a
vacated slot, the server seats him afresh (`WorldView::seat_newcomer`,
`MissionRuntime::seat_newcomer`) before the welcome is sent: the slot's
pilot seated again from his first pass's copy, as a regeneration seats
him (his Mech whole at his start, his actor's flags reset, his death
forgotten, his group's objectives started again), whatever the match's
regeneration option and whether or not the Mech is down, but keeping
nothing of the leaver's (his kills, view, chain-fire toggle and fire
groups); what the slot is told goes on. `MissionRuntime::regenerate` and
it share `seat_again`, the regeneration keeping what it kept. The
simulation's entry returns false outside a net game.
`HostReport::fresh_seats` lists each.

The same identity coming back after his grace is a newcomer: a new entry
and a new Mech (his old entry stays closed).

### 3. The end inside a grace (amended 2026-11-03)

The owner flew `-Net -Map FRE2 -BotTest leave` (build `0083b769`), typed
`end` in the server's window after Bot1 left, and read "Bot1", not
"Bot1 (left early)". Every test passed because each ended the match
after the leaver's grace had run out. A leaver's entry closed only when
his grace ran out (`Host::expire`), or at once with no grace; inside the
60 s grace his live line was only `Presence::Gone`, and `Host::expire`
closes nothing once the end is latched. An `end` typed within a minute
of the leave, as his checklist invited, sent that `Gone` line as the
end's board, and the server's final line, the client's final scores and
his result line all named him plainly. The client and the wire were
right: a `Left` line reads "(left early)" in each.

**As the match ends** (`Host::run`, the step the sequencer's end is
seen, before the end's board and `MatchEnded` are sent on the ordered
stream), `Scorer::close_leavers` closes the entry of every pilot slot
whose pilot left and is not back: gone with his name kept, which is a
leaver inside his grace or one who left once the end was latched (a
slot never flown has no name; a silent pilot is still connected and is
not closed). Each is closed as `Scorer::close` closes one (his line kept
as it stood, `Presence::Left`, after the live lines; the leader rebuilt
over them), and the board sent again if it changed. His Mech is not
touched: it stands to the end, as before. The console says `server:
slot N's pilot left early: his entry closed for the end's report`.

No wire change (protocol 15 stays): the end's board already carried
`Left` lines. A host stopped without an end (`quit`, the tests' `stop`)
keeps its board as it stood: there is no end report there.

## Consequences

- A leaver who comes back within the minute finds his Mech where he left
  it, as he left it unless someone shot it by hand meanwhile.
- A late joiner never starts in a wreck or with another's kills, and the
  end report still shows what the leaver scored.
- An empty Mech stands silent for up to a minute: other pilots walk
  through it and their radar omits it, as a quiet pilot's.
- Single player is unchanged: `seat_newcomer` is never called there and
  refuses outside a net game; `regenerate` keeps exactly what it kept.

## Seen working

Tests (loopback, `MERCS_PRJ`, release): `mercs-server/tests/leaving.rs`:

- `a_leavers_mech_stands_and_his_slot_is_kept_for_him`: Ann leaves at
  tick 731, her Mech stands (departure `(0, 731, false)`), pilot 0 never
  leaves `Flying`, her identity rejoins slot 0 at tick 2093, the Mech
  0.00 apart from where she left it (the bots stand still in their first
  9 s, so this is the standing, not a walk stopped), nobody scores, Bob's
  board saying here, gone, here.
- `a_kept_slot_is_freed_after_its_grace` (a 2 s grace): Ann leaves at
  tick 549, standing; the grace runs out at tick 914 (`expiries [(0, 914,
  true)]`), pilot 0 `Down` at 916; a newcomer under her name is seated
  afresh in slot 0 at tick 1184 (`fresh_seats`), flying at 1185, at the
  slot's start; the last board has her closed line (slot 0, `Left`) and
  the newcomer's live one.
- `score.rs`: `a_closed_entry_is_kept_and_the_next_pilot_starts_afresh`
  (Ann's two kills kept on her closed line and leading as `Left(1)`; Cid
  in her slot scores one for one kill, not three). `mercs-net`:
  `a_closed_line_beside_the_live_one`, the board's round trip with
  `Left` lines and leader, a `Left` leader naming a live line or no line
  refused. Client: `a_closed_entry_is_not_the_newcomers_and_says_it_left`.

A self-test (`<lane-scratch>
et-leave\stD\selftest2.sh`, release
builds of `5667b2c0`, bet1scn1, `--rejoin-grace 20 --end-after 70`,
loopback; frames in `<lane-scratch>
et-leave\stDll`):

- The bot Cid left at tick 1667 (`his Mech stands through his grace`);
  Ann's bar said `'Cid' exited the game.`; at tick 5308 his slot was no
  longer kept, his Mech destroyed with no attacker at 5309 and his entry
  closed.
- Ann (the windowed client) walked from her start (`window-a120`) toward
  the city (`window-a1200`), left at tick 4659 and rejoined at 5839: her
  first frames (`window-b330`) are where she had walked to, near the
  city, not her start, the Mech whole and standing.
- Dan (another windowed client, another identity) joined at tick 8308:
  "Dan takes slot 1, which its pilot left: a Mech of his own at the
  slot's start"; his frames (`window-d660` to `d2220`) are a whole Mech
  flying, not a wreck.
- The end report: the match ended at tick 13106; the server's final line
  `Dan 0, Cid (left early) 0, Ann (left early) 0; a tie at 0: ...` (Ann's
  own grace ran out at 11862), and Dan's bar `A tie at 0: You, Cid (left
  early), Ann (left early).` (`bars.png`).
- **Not in a frame**: another pilot's view of a leaver's standing Mech.
  On bet1scn1 and FRE2 the pilots' starts are beyond the radar's 1,000 m
  of each other, and a silent Mech is off the radar, so `--net-seek`
  never brought one into view; the standing is shown by the leaver's own
  rejoin and the tests above.

### The end inside a grace (section 3, 2026-11-03)

The owner's flight scripted from the fleet's `left-early` lane
(`<lane-scratch>\left-early\repro.sh`, after `Fly-Fleet.ps1 -Net
-Map FRE2 -BotTest leave`: the server on FRE2 with four pilot slots,
regeneration, Enhanced, on 127.0.0.1; the windowed client, nobody
flying; three bots, Bot1 flying 60 s; `end` fed to the server's input
20 s after Bot1 left, inside his 60 s grace, or 5 s after his grace
ran out). Debug server and bots of `df30113c` unfixed and of `7d8068b3`,
the release client between them (no client change); the runs'
logs and last frames under `<lane-scratch>\left-early\cl-*`:

- **Unfixed, `end` inside the grace** (the owner's flight):
  `server: final scores: Pilot 0, Bot1 0, Bot2 0, Bot3 0`, the client's
  `net: final scores: You 0, Bot1 0, Bot2 0, Bot3 0` and its bar `A tie
  at 0: You, Bot1, Bot2, Bot3.` (`cl-unfixed-grace\frames\window-14040.png`).
- **Unfixed, `end` after the grace**: already `Bot1 (left early) 0` on
  the server's final line (`srv-unfixed-after\server.log`), which is
  where every test had ended.
- **Fixed, `end` inside the grace**: `server: slot 1's pilot left early:
  his entry closed for the end's report`; `server: final scores: Pilot
  0, Bot2 0, Bot3 0, Bot1 (left early) 0`; the client's `net: final
  scores: You 0, Bot1 (left early) 0, Bot2 0, Bot3 0` and its bar `A tie
  at 0: You, Bot2, Bot3, Bot1 (left early).`
  (`cl-fixed-grace\frames\window-14160.png`).
- **Fixed, `end` after the grace**: the same final line and bar
  (`cl-fixed-after\frames\window-20580.png`).

Tests: `score.rs`'s `the_end_closes_a_leaver_inside_his_grace` (a gone
pilot with a name closed, here, silent and unflown slots not, closed
once); `leaving.rs`'s `the_end_inside_a_leavers_grace_says_she_left_early`
(loopback, `MERCS_PRJ`: Ann leaves at 3 s, the host ends the match at
8 s with no expiry, and the board Bob last had before the end is the
host's, Bob here and Ann `Left`).
