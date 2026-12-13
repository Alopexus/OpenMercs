# ADR 0268: A net game's bot turns on the pilot who hits it (RULE 136)

Status: built, unflown (2026-12-10, lane wr10-botrule). `RULE` version 136, both columns: one byte after 132's,
`Rules::bot_react`, `BotReact::Pilot` (1) in both, `BotReact::Kept` (0) the rule before. A net game alone; a
single-player mission is not touched.

## His words

Checklist 8 (2026-12-09), item 32, asked whether bots destroying bots in a free-for-all net game is wanted: **"Yes,
Bots should target and destroy other bots in a free-for-all net game, though perhaps they should prioritize
players over other bots if a player opens fire on them."**

## What the bots did (lane botdiag, 2026-12-09; seen again here)

A net game's bots are AI actors in the simulation, seated in empty pilot seats (ADR 0113, D11). A bot that is not
engaged is sent at the nearest live Mech its group sees as hostile (`step_bot_work`), a pilot or another bot; after
that the ordinary AI runs, and the original's reactive acquisition (`reactive_acquire`, `attacker_of`) is what turns
an actor on whoever attacks it.

**No bot ever turned on a pilot because he hit it.** Lane botdiag's instrument (FRE2, four seats, two pilots and two
bots, a scripted pilot firing on bot B for 6 s; four layouts, either pilot as the shooter) showed B keeping its
target, another bot or the other pilot, from the first hit until one of them died. The cause, proved by a control
that changes one thing: `attacker_of` skips any attacker whose own allegiance equals the asking actor's, and in a
net game every world actor's own allegiance is `Some(Opposing)`, so it found no attacker at all. With the pilots'
allegiance changed in the test alone, B turned on the shooter one tick after the first hit in all three cases.
Here, at the plumbing commit, the instrument printed its 24 summaries byte for byte as at botdiag's commit.

## The rule

**A bot struck by a human pilot turns on that pilot**, for a hold after his last hit that lands:

- **Who is taken** (`MissionRuntime::pilot_attacker_of`, asked by a bot's reactive acquisition in a net game): an
  actor marked the player (a pilot) in `attack` against the bot (the original's attack mark, which a pilot's hit
  sets), whom the bot's own group sees as opposing by the net game's relations (`World::allegiance_seen_by`, where
  `attacker_of` reads the actor's own allegiance), and whose last blow on the bot landed within the hold. A bot or a
  mission AI attacking it is not taken there, so a bot's choice among bots stays the nearest, and **a pilot who
  opens fire comes before a bot whatever the object table's order**. With no such pilot the bot asks
  `attacker_of` as before (it finds none on a MercNet map).
- **The hold**: `bot_react::HOLD_TICKS`, **10 s** (1,820 ticks), `player_threat::THREAT_WINDOW_TICKS`: the window
  in which a net game's AI actor already keeps each pilot's landed blows for its `PlayerActor` (ADR 0113, D2). Its
  clock is the pilot's last blow that landed (`PlayerThreats::last_blow`), not his attack mark, which has no clock
  (botdiag saw B still on the shooter 25 s after he stopped).
- **After the hold** (`step_bot_work`): the bot chooses as before the rule, the nearest live Mech its group sees as
  hostile, and is sent at it unless that is the same pilot. The bot remembers whom it turned on (`Bot::turned_on`)
  so a bot that chose a pilot as its nearest is never let go by this rule.
- **Two pilots striking one bot**: it keeps the one it already works while his hold lasts (so two pilots firing
  together do not swap it every tick), then takes the one whose hit landed last, the lower slot on a tie.
- **Untouched**: single player (no relations); every AI actor that is not a bot (a scene's net game keeps its
  mission AI as before); a fleeing bot (order bit 0, as the original).

### A team game

On a team map every squad shares a group, and the group relations make a squadmate friendly: a pilot of the bot's
own team is not seen as opposing, so nothing changes for him. An enemy pilot who hits a bot now draws it, which is
his words ("if a player opens fire on them") in a team game too; no other change.

### Recovery and wish

The relation-read is a mend of the original's reactive acquisition for a net game: the original ran one machine
per player and each machine's AI saw its own player as the opposing side, so "an attacker of another side" meant
something there; on one server with every actor's own allegiance the same it means nothing. Taking a pilot before a
bot, and the hold, are his wish. A net game's bots are the port's own (the original has none), so both presets take
the whole rule: **both columns**.

## The measure

`net_game.rs`'s `a_net_game_s_bot_turns_on_the_pilot_who_hits_it` (archive-backed, ignored; lane botdiag's
instrument turned into one test): cases 1 to 4 with the rule, either pilot as the shooter (not case 4 with pilot 1,
whose scripted fire never lands), and cases 1 and 3 under `BotReact::Kept`. Seen in the run of 2026-12-10:

| case | shooter's first hit | B on him | the hold let go | B then on |
| --- | --- | --- | --- | --- |
| 1, P0 (B walks at C) | 2345 | 2 ticks after | 4820 (last hit 3000 + 1820) | P0, its nearest |
| 1, P1 | 2405 | 2 ticks after | 4520 (last hit 2700 + 1820) | P1, its nearest |
| 2, P0 (B fights P1) | P1 landed first, 1273 | on P1 1 tick after | B destroyed at 2870 | - |
| 2, P1 | 2389 | 2 ticks after | B destroyed | - |
| 3, P0 (B and C each other's nearest) | 2345 | 2 ticks after | 4224 (last hit 2404 + 1820) | C |
| 3, P1 | 2404 | 2 ticks after | 4778 | P1, its nearest |
| 4, P0 (nobody else near) | 2250 | on him already | not reached | - |

Case 2 with pilot 0 as the shooter is two pilots striking B: pilot 1 landed first, pilot 0 from 2390 on, and B kept
pilot 1 while his hold lasted, until B was destroyed. Under `Kept` (cases 1 and 3, either shooter) B is never on the
shooter while C stands, as before the rule. The test asserts: the turn within two ticks of the first landed hit; B
on the first pilot to land at every tick his last hit is within the hold (two ticks' margin); the other pilot once
the first's hold is over and his is on; the bot let go once every hold is over, then on the nearest live Mech; the
lever's bot never on the shooter while C stands.

## Recordings, careers, the lever

A career saved before 136 takes its column's (the turn); a recording that predates it replays as flown, the bot
keeping its target. The save fixture's fingerprint moves with the version (`0x3f48_836a_e8ac_c48c` to
`0xac1e_a3f9_feb5_f7b7`).

`MERCS_BOT_REACT=off` (or `kept`, `keep`, `before`) gives today's bots; `pilot` (or `pilots`, `turn`, `on`) the
column. A net match's ruleset is the server's, and the launcher strips every `MERCS_` variable from the server's
environment, so the server takes the lever as an argument: **`--bot-react off`** (with the launcher,
`-ServerExtra '--bot-react','off'`); the match then reads Custom. A client's `MERCS_BOT_REACT` sets its own
flights' ruleset (a career, a single-player mission, where nothing reads it).

## Not built, not measured

- **Not flyable on today's server** (seen in the code, 2026-12-10): `mercs-server` assembles a MercNet match with
  `assemble_map`, which seats no bot (`assemble_match` with no bot seats); only the tests seat AI bots
  (`two_bots_and_two_pilots_fly_the_same_match_twice` and this rule's test). The launcher's `-Bots 3` starts three
  `mercs-bot` wire clients, which are pilots in the simulation (each flies a recorded flight and picks no target),
  so the rule does not act on them. Seating AI bots in a server's empty seats is a change of its own (a server
  option calling `assemble_match` with the bot seats), not built here.
- Not flown.
- Two pilots both landing on a bot past the first's hold (the scripted second pilot's fire did not land in time).
- A human's real aim: the scripted pilot is turned at the bot every tick.
- What counts as a landed blow is the threat record's: any damage the dispatcher credits to the pilot, a collision
  included (case 3 with pilot 1 recorded a blow at 6359, long after his burst, inferred to be the two Mechs meeting).
