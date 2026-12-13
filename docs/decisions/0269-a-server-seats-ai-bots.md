# ADR 0269: A server seats AI bots (`mercs-server --ai-bots N`)

Status: built, unflown (2026-12-10, lane wr10-serverbots). No rule, no ruleset version, no protocol change. A
server option, **off by default**: a server started without it seats, assembles and steps as before.

## Why

RULE 136 (ADR 0268) was built on the owner's words of checklist 8, item 32 ("Bots should target and destroy other
bots in a free-for-all net game, though perhaps they should prioritize players over other bots if a player opens
fire on them"), and nothing of it could be flown: `mercs-server` assembled a MercNet match with `assemble_map`, which
seats no AI bot, and the launcher's `-Bots` are `mercs-bot` wire clients, pilots in the simulation flying a
recording. AI bots (ADR 0113, section 10, D11) were seated only by tests.

## What a seated bot needed (seen first, on the loopback)

The bare option (the last N seats a bot's, through `assemble_match`) on FRE2 with one `mercs-bot` pilot and
`--regeneration`, 120 s (lane notes, look 1):

- **Seated and fighting from the first second**: Bot 1 sent at Bot 2, Bot 2 at the pilot (its nearest). Bot 2
  killed the pilot at 63 s; Bot 1 killed Bot 2 at about 80 s and turned to the pilot.
- **A client draws them**: the wire client's 3,116 snapshots decoded without a fault, the bots' actors among them.
  Every seat is in the welcome, so a client's copy builds a bot's seat as it builds another pilot's and draws it
  from the snapshots (its Mech, its radar contact, the target pane's label from the seat).
- **Not named, not scored where anyone sees it**: no console kill line for either death and no line on the board
  (the server's tally named pilot slots alone), although the simulation's matrix counted both kills.
- **Not seated again**: Bot 2 stood down to the end under `--regeneration` (ADR 0113 section 10: "Not done").
- **Which Mech**: each seat flies `--mech`'s list in turn, the bots' seats too.

## The decision

1. **`--ai-bots N`** (`launch::map_seats`): N bots seated after the pilots on a free-for-all MercNet map. The pilot
   slots are `--pilots` (with `max` or none: the map's starts less the bots, at least one); pilots and bots at most
   sixteen. **The bots are the last seats**, because a client's copy of the match builds every welcome seat as a
   pilot's and takes its own slot as that seat's index: pilot slot `k` must be seat `k`. Each bot's seat is
   labelled `Bot 1`, `Bot 2`... (the star record's label, the board's name). Its Mech is the match's own choice, as
   a pilot seat's: `--mech`'s list in seat order.
2. **A joiner takes a free pilot slot, never a bot's**: the host's slots are the session's pilots
   (`WorldView::pilot_slots`), so a bot never yields; with every pilot slot taken a joiner is offered a watcher's
   place, as before. ADR 0113 says nothing of a bot yielding its seat.
3. **A team map refuses the option**, with a message: the last seats of a team match are one squad's, and sharing
   bots between squads needs a seat order a client does not take. **A scene of the archive refuses it** (no seats).
4. **Named and scored** (`Scorer::with_bots`): bot `b` is the simulation's player `pilots + b`
   (`mercs_sim::score`), so it has that slot's line, named, present from the start; its kills and deaths are the
   board's and the console's kill lines as a pilot's. The tally's shot sources include the bots'.
5. **Seated again under the match's regeneration** (`MissionRuntime::step_bot_seats`, `regenerate_bot`): a bot as it
   stands at its first step is kept; under `--regeneration` a bot down for `BOT_REGENERATE_TICKS` (the networked
   timer, `0x43E`, after which a pilot is offered his; a labelled stand-in) is seated again from it, as a pilot's
   regeneration seats him: the spawn's flag reset, its death forgotten, its wreck's burn left where it fell, its
   kills kept, a pilot it had turned on (RULE 136) let go. Without the option a bot stays down, as before.
6. **The console** says the bots at the start, a `bots:` line every fifth second (each bot's actor, whole or down,
   AI state, the actor it works, its kills line), and the same line under `status`.

No rule: seating bots changes which actors a match holds, and the regeneration path runs only with a bot seated
(`step_group_orders` gates it on `MissionRuntime::bots`); single player, every recording and a match without bots
step as before. No protocol change: the welcome already carries every seat, and the board's lines carry any slot.

## The measure

`mercs-server`'s `tests/ai_bots.rs` (archive-backed, ignored), seen passing on 2026-12-10 (run 6):

- **The control**: without `--ai-bots`, `launch::map_seats` gives `map_seats`'s seats and no bot, and three pilots
  on FRE2 step their first hundred ticks to the same `state_hash` as `assemble_map`'s at every tick (tick 100:
  `0x969e_c8cf_3af5_7cb1`, pinned).
- **A server** started through `launch` with `--ai-bots 2 --pilots 1 --regeneration` on FRE2 and one scripted pilot
  (`mercs-bot`'s `hunt` lever: walk at Bot 1, torso tilted at it, fire within 300 m and 6 degrees): welcomed to slot
  0 of one, the seats `Pilot 0, Bot 1, Bot 2`; both bots drawn; his first landed hit on Bot 1 at tick 6272 while Bot
  1 worked Bot 2; **Bot 1 on him at tick 6276**; Bot 2, downed by the server's kill lever at tick 10939, whole again
  at 12015 (1,076 ticks as 100 ms polls see it; the constant is 1,086); the board `Hunter 1/1, Bot 1 1/1, Bot 2
  0/0`, the console `Bot 1 (slot 1) killed Hunter (slot 0)`.

## Not built, not measured

- Bots' skill (their spawn record's AI halfwords are the defaults), a lobby setting, the master server's listing of
  bots (the listing's slots are the pilot slots), the launcher.
- A team game's bots (refused); a team map's bot as a pilot's lancemate (ADR 0113 D7) is untouched.
- A client's copy builds a bot's seat as a pilot's, so it applies the player's spawn armour to it there; what a
  client draws and its target pane come from the server's snapshots, so this is inferred harmless, not measured.
- A watcher's slot number may equal a bot's line's slot on the board (watchers' slots follow the pilot slots); the
  client today refuses a watcher's place, so nothing reads it.
- The "first hundred ticks as today's" control compares against `assemble_map` at this build, not a build of the
  branch's start; the simulation's change is gated on a bot (seen in code), and the replays and the soak are the
  single-player evidence.
- Not flown.
