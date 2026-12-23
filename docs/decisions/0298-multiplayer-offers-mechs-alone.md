# ADR 0298: Multiplayer offers Mechs alone; a scene's own seats are left alone

- Status: **built, unflown** (2026-12-20). No `RULE` (the simulation is not touched), no protocol change (31), no
  save, design-file or recording change: what the multiplayer page and the server window list, what a server starts
  with, and how its join reads an ask.
- Related: [ADR 0141](0141-the-titles-multiplayer-gets-a-second-person-in.md) (a joiner's ask is a preference),
  [ADR 0296](0296-a-server-may-bar-clan-mechs-and-technology.md) (the nearest refusal with a sentence),
  `docs/behavior/netmech.md`, *Players and Mechs*.

> **One exception since, 2026-12-23**: a co-op player the commander has no Mech for flies `sva00std` for the mission
> ([ADR 0332](0332-a-player-without-a-mech-is-lent-a-savannah-master.md)). No list offers it and nobody asks for it.

## Context

The multiplayer page's Mech selector and the server window's chips offered every configuration the archive's own
spawns fly through a Mech's records (`spawnable_mechs`): 55. Seven of them have no row in the chassis table and are
no Mech, and the selector showed three as "This design cannot be read.":

| Configuration | What the spawns fly it as |
| --- | --- |
| `elm00std` | the Elementals' battle armour (`bodyarmr`), lut1, lut4, wol3, wol5 |
| `sva00std` | a Savannah Master hovercraft, iva1 |
| `com00std` | Luthien's scripted "Dummy Mech" on an Atlas |
| `lbt00std` | scouts, trucks and tanks, the bet and mcc scenes |
| `mbt00std` | main battle tanks, and the "Crippled Atlas" and "Damaged Orion" |
| `peg00std` | a Pegasus, sig2's "Escaping POW", in the player's group |
| `tur00drp` | the "Boom" turrets |

A server started with `--mech` on one of them started, and a joiner asking for one was seated in it (the census of
20 December, `crates/mercs-server/tests/offered_mechs.rs`). With `--pilots max`, ten scenes' own slots fly one of
the seven, and sig2scn1's first slot always flies its Pegasus.

**The original.** NetMech offered a chassis and one of its standard variants, or an Instant Action Mechlab design,
and its legality checks refused Elementals (`netmech.md`, *Players and Mechs*). It hosted MercNet maps, not the
campaign's scenes, so it had no scene's own seat to keep.

**The owner's decisions, 20 December:** "Remove all seven" (the lists offer only Mechs, and a server's chosen Mech,
its bots and a joiner's request refuse the seven) and "Leave scene seats alone" (sig2scn1 stays hostable and its
first pilot flies the Pegasus).

## Decision

1. **One predicate** (`mercs_server::a_player_may_fly`): a configuration is a Mech a player may fly when its
   three-letter key has a row in the chassis table, the table a campaign buys, repairs and values its Mechs by.
   No list of names: the seven are what the archive's spawns fly that the table does not know, and a new one would
   be caught the same way. The roster built from it (`mercs_server::offered_mechs`: the spawns' configurations that
   pass, one row each, lightest first) is the one both lists read.
2. **The lists.** The multiplayer page's selector (`net_shell::offered`) and the server window's chips
   (`server_window::Catalogue`) list `offered_mechs`: 48 Mechs, where they listed 55. No row reads "This design
   cannot be read." Instant Action's roster is its own and is not changed.
3. **A server's Mech and its bots.** `--mech` (or a config file's `mech` line) naming one of the seven anywhere in
   its list stops the start with a sentence that names it; on a MercNet map each seat is judged first, so an AI
   bot's seat is named as a bot's:
   - `--mech elm00std: ELM00STD is not a Mech a player may fly. Offer Mechs alone (--mech).`
   - `--ai-bots: Bot 1 (seat 1) would fly ELM00STD. ELM00STD is not a Mech a player may fly. Offer Mechs alone
     (--mech).`

   A sentence names the configuration by its code: what the configurations call themselves misleads (the Savannah
   Master's says "UM-R60 UrbanMech", the Dummy Mech's and the turrets' "Primary Config"). A code no spawn flies
   keeps the errors it had.
4. **A joiner's ask** for one of the seven is no ask, as ADR 0141 reads a code the server does not offer: he is
   seated in the first free slot, never refused. The console says so (`server: <name> asked for peg00std, which is
   not a Mech a player may fly; slot 0, peg00std`).
5. **A scene's own seats are not judged.** A scene started with `--scene sig2scn1` seats its first pilot in the
   Pegasus whatever `--mech` says, and `--pilots max` on the ten scenes seats what each scene casts. A joiner may be
   seated in such a slot as its first free slot.

## Where each side gets its answer

The chassis table is compiled into every build (`mercs_campaign::catalog::CHASSIS`, recovered from the original's
shell), and the spawns are read from the archive, which a joiner must share with the host (the handshake compares
its hash). So the host and a joiner reach the same list each on its own, and nothing new crosses the wire:

- **A new client against an old server**: the page offers the 48; the server's own `--mech` list may still hold one
  of the seven (an old server starts with it), and a joiner is seated as before.
- **An old client against a new server**: the old page still lists the seven; an ask for one is no ask and he is
  seated in the first free slot, and the match's first line says which Mech he flies, as for any ask not met.

## Consequences

- A host who named one of the seven in `--mech` or a saved server-window setting must choose a Mech; the start says
  which.
- Flying the Elemental in multiplayer, with its own scale, weapons and cockpit, is a later item.
