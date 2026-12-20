# ADR 0299: A co-op lobby answers the LAN search

- Status: **built, unflown** (2026-12-20). No `RULE` (the simulation is not touched), **no protocol change (31)**, no
  save, design-file or recording change: a new reply to the LAN search's existing query, which a build before it
  ignores.

## Context

The owner, 20 December, of a co-op lobby on the MULTIPLAYER page's LAN list: "Yes, as a new item". A co-op lobby
(ADR 0222, the commander's career hosted in his client) answered no LAN search and never did: a friend typed the
address the host's CO-OP page shows (ADR 0291, part 2) or found the lobby on the master's internet list. The LAN
list's rows were all versus games, joined by the net game's path (`--connect`), which a lobby does not speak: it
takes a co-op hello (`mercs_net::coop::CoopHello`) and refuses anything else.

He was promised that if a lobby could not be listed without a protocol change, or without a build at protocol 31 that
lacks this change misreading the reply (listing a lobby as a game, then failing to join it), he would be told before
anything was built. Neither is the case, by the reply below.

## Decision

1. **The same query, a reply of its own magic.** A lobby answers the search's unchanged query (`MW2Q`, discovery
   format 2) with a reply whose first four bytes are `MW2L` where a game's are `MW2R`
   (`mercs_net::discovery::ServerInfo::lobby`, `LobbyInfo`). After the magic it carries a game's fields in a game's
   order (its name, map, mode, pilots and seats, rules, protocol, build, port, certificate, families, addresses and
   the two flags' bytes), then the commander's callsign (at most 16 bytes, `MAX_COMMANDER`, so the longest reply
   stays under the query's 256: 254 bytes) and one flags byte (1 locked, 2 a mission in flight). For a lobby the name
   is the company's, the map the contract's scenario (empty before one is chosen), the pilots the commander and
   those admitted and connected, of four.
2. **Builds before it ignore it.** A reader before this change checks the reply's magic first
   (`decode_reply`: `MW2R` and version 2, or `Invalid`); `MW2L` fails that check, and its browser counts the reply
   as one it ignores and lists nothing for it. It does not crash and lists no lobby as a game: a co-op lobby is,
   to it, as absent from the LAN list as before, and is still joined by its typed address or the internet list.
   (`mercs-bot`'s and `--find`'s searches use the same browser.) Nothing else of the query or a game's reply
   changes: **a game's reply is byte for byte as it was** (88 bytes for the test's server, held by
   `a_games_reply_is_byte_for_byte_as_before`), so a build before this reads a newer server as it did, and this build
   reads an older server as before. An older co-op host answers nothing, as before.
3. **Where a lobby answers** (`coop_host::responder_options`): on the discovery port (47199) of every address, IPv4
   and IPv6, as a versus server's responder does, whatever LISTEN ON says, because a broadcast reaches no socket bound
   to one adapter's address on every system; on the loopback alone for THIS COMPUTER ONLY, so only this computer
   finds it. A lobby on one address answers only an asker this machine's route back reaches from that address
   (`discovery::lobby_answers`; a lobby on every address answers anyone on its own networks), and its reply names
   that address, where the row joins it (`LanServer::lobby_address`: the first address the reply names, not the
   address that answered first). A lobby on a free port (the tests') answers on a free port. A lobby whose responder
   cannot start is still hosted and says so in the log.
4. **When it answers.** From HOST CO-OP to STOP (or the client's end): STOP drops the responder first, and its rows
   leave every LAN list within the browser's ten seconds. **It keeps answering while a mission is in flight**, its
   reply marked so: the lobby takes no one then (a new player is refused `MissionUnderWay`, and the commander's own
   pump does not run while he flies), and a friend sees it is busy rather than gone. The launch marks it; the pump
   after the settlement unmarks it. The internet listing still leaves the master's list during the flight (ADR 0222's
   amendment), unchanged.
5. **The row.** The LAN list draws a lobby as the internet list draws a co-op row: its title the company, its figures
   `2 of 4 pilots · 3 ms`, its detail `CO-OP LOBBY · commander Gideon · contract MAS4CAM1 · Enhanced ·
   192.168.7.32:47100` (or `no contract chosen yet`), a padlock when it is locked. Under it, in red, what keeps it
   from a join: another protocol or build, as a game's row says, then `In flight: it takes no one until its mission
   is settled` or `Full: every seat is taken`. Picked, the footer's button reads JOIN CO-OP; it is off while the
   lobby is full, in flight or locked with no password typed, and the footer says why.
6. **The join.** JOIN CO-OP on a LAN lobby is the typed address's co-op join (`coop_remote::Lobby::join`, now
   `join_at` beneath it) at `lobby_address()`, with the row's certificate pinned, and the page's callsign and
   password. JOIN's net game never goes to a lobby: `Page::join` and RETRY refuse a LAN lobby picked, a kept server
   found again as a lobby is one, and the self-test's `found` lever and the two "first server found" searches skip
   lobbies.

## Old and new, said exactly

| Searcher | Host | What the searcher sees |
| --- | --- | --- |
| this build | a lobby of this build | a CO-OP LOBBY row, joined by the co-op join |
| this build | a versus server of either build | its game row, as before |
| this build | a lobby of a build before | nothing (that build's lobby never answered); join by address as before |
| a build before, at 31 | a lobby of this build | nothing: the reply is refused at its magic and counted ignored |
| a build before, at 31 | a versus server of this build | its game row, as before (the reply's bytes unchanged) |

## Out of scope

The internet list and the master server, a versus server's own listing, and item 40's LISTEN ON control are as they
were. The internet list's co-op rows keep their own join and are not newly greyed when full.

## Checked

On the Ubuntu test machine (nothing built on Windows; no second machine searched for a lobby):

- `mercs-net`'s `discovery::tests::a_lobby_reply_round_trips_and_an_older_reader_refuses_it`,
  `a_games_reply_is_byte_for_byte_as_before`, `a_lobby_bound_to_one_address_answers_only_through_it`,
  `a_browser_lists_a_lobby_beside_a_game_and_drops_it_when_it_closes`,
  `a_lobby_is_joined_at_the_address_its_reply_names`.
- `mercs-coop`'s `tests/lan.rs`: a lobby's responder found by a browser and joined by `CoopRemote::connect` at the
  row's address with its certificate pinned (a wrong password refused, the right one past the gate).
- The client's `coop_host::tests::the_lobby_answers_the_lan_search_where_it_listens`,
  `a_hosted_lobby_is_found_on_the_lan_and_leaves_the_list_at_stop`;
  `net_shell::tests::a_lan_lobby_is_the_coop_joins_and_never_the_net_games`;
  `net_page::tests::a_lan_lobby_row_says_the_company_commander_contract_and_seats`.
- Not checked: a lobby found and joined from a second computer on a real LAN; the Windows firewall's prompt for the
  discovery port (the client already listens on every address when it hosts, ADR 0291); a lobby in flight seen from
  another computer.
