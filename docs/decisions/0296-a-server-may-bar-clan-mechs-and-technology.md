# ADR 0296: A server may bar Clan Mechs and technology

- Status: **built, unflown** (2026-12-20). No `RULE` (the simulation is not touched), no protocol change (30), no
  save, design-file or recording change: a server's option, what its LAN reply says, and what its join refuses.

## Context

The owner, 19 December: "An additional toggle setting for multiplayer servers might be one for enabling/disabling
clan mechs and tech to keep games fair as well."

The original's MercNet kept the sides apart by the squad's logo: a Clan logo flew only Clan Mechs, an Inner Sphere
or mercenary logo only Inner Sphere Mechs (`docs/behavior/netmech.md`, *Players and Mechs*). OpenMercs' servers seat
either side for anyone, and since protocol 30 a joiner may bring a Mechlab design, which the lab lets carry Clan
weapons on an Inner Sphere chassis. The model followed here is that change's host switch, "servers stay stock only
unless the host turns it on": a server option (`--custom-designs`), the server window, the LAN reply's byte, the
client's multiplayer page and Mech selector, and the join's check in `mercs_server::design`.

## The census the switch decides by

Taken over the shipped archive (`design::tests::the_census_of_clan_chassis_and_parts_over_every_shipped_mech`):

- **The weapons table** (66 rows): technology base 0 (the Clan's) on 35, 1 (the Inner Sphere's) on 31; of the 48
  rows with ammunition, 27 Clan and 21 Inner Sphere.
- **The chassis table** (71 rows): 0 on 20, 1 on 43, 2 (the aerospace rows) on 8.
- **The archive's configurations** (295): 97 on a Clan chassis, 123 on an Inner Sphere one, 3 on an aerospace row,
  72 with no chassis row (vehicles, buildings, turrets, dropships).
- **Mixed**: one stock Inner Sphere configuration mounts a Clan part (`urb50std`, a mission's UrbanMech, with a Clan
  ER small laser); no Clan configuration mounts an Inner Sphere weapon.
- **Equipment**: the refit table (heat sinks, CASE, jump jets, MASC) carries no technology, so no equipment is Clan
  by the data. The weapons table's own equipment rows (AMS, NARC, the flamers) are judged by their row, Clan's
  `cAMS` among them.
- The configurations' own display names are unreliable ("Primary Config", "TRAINING CONFIG"), so a sentence names a
  Mech by its code.

## Decision

1. **A host's switch, CLAN MECHS AND TECHNOLOGY: allowed by default.** `mercs-server --no-clan` (a config file's
   `no-clan`; the server window's switch, on unless turned off) bars them. A server nobody touched behaves exactly as
   before; no recording or replay changes.
2. **What is Clan comes from the data** (`mercs_server::design`): a chassis whose technology base in the chassis
   table is 0; a weapon or a ton of ammunition whose weapons-table row's base is 0 (a configuration's weapons by
   class, its ammunition by `weapon_code / 100`). The aerospace base (2) is not the Clan's.
3. **Refused at the join**, before a place is found, as `RefuseReason::Design` with one sentence beginning "This
   server bars Clan Mechs and technology":
   - a stock Mech asked for whose chassis is the Clan's: "This server bars Clan Mechs and technology, and TBR00STD
     is a Clan Mech.";
   - a stock Mech or a design that mounts a Clan weapon or ammunition, judged on the Mech the server built (a design
     after its edits are done again under the lab's rules): "This server bars Clan Mechs and technology, and CAT00STD
     mounts Clan ER large laser."
   The server's report keeps each sentence with the refused designs.
4. **Bots obey it.** The host's own Mechs (each pilot slot's and each AI bot's seat) are judged at the start: a
   server barring Clan technology will not start with a Clan Mech in either, and says which seat and why (`--no-clan:
   Bot 1 (seat 1) flies TBR00STD. ...`). A scene's own AI enemies are the mission's, not seats, and are not judged.
5. **The listing.** The LAN reply carries the flag in a byte after the custom designs' one (`ServerInfo::no_clan`);
   a reply without it (every server before) reads as allowed, and a reader before it ignores the byte, as it did
   the custom designs' byte. Nothing else crosses: the welcome is unchanged (the rule has no effect inside a match),
   and the master's listing is not touched, so a game found on the internet says nothing of it until its join
   answers.
6. **The client.** The LAN list says NO CLAN beside a game's rules. The Mech selector opened for a game whose reply
   bars them, or after a refusal that said so, shows every Mech it would refuse as unavailable, with the server's
   sentence, and will not choose it; nothing is hidden. The refusal's panel reads NO CLAN TECHNOLOGY, says the
   sentence, and offers FLY ITS BASE only where a design's base is itself allowed. The server window has the switch
   under the match's options, says what it does when off, and marks a Clan chassis among the Mechs offered.
7. **Co-op is not touched**: a co-op host never sets the switch; the commander's career decides its Mechs.

## Old and new builds

- *A new server barring Clan technology, an older client*: its list shows nothing of the rule (the byte is
  ignored); its join of a Clan Mech or a design with a Clan part is refused with the design's reason, and the
  older page shows the refusal as a refused design with the server's sentence in brackets.
- *A new client, an older server*: no byte, so allowed, which is what an older server does.

## Not done

The original's logo rule (each squad to its own side) is not brought back; the master server's listing does not
carry the flag; a match's AI enemies on a scene are not judged.
