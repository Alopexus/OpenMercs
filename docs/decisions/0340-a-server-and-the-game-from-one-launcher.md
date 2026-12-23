# ADR 0340: A server and the game from one launcher

- Status: **Built**, 2026-12-24, on a player's request. Desktop launcher.
  No `RULE`, protocol or save change.
- Related: [ADR 0159](0159-the-dedicated-server-in-a-window.md) (the server's
  window), [ADR 0280](0280-launcher-integrity-checks.md) (the launcher's
  checks), [ADR 0338](0338-a-message-in-the-launcher.md).

## Context

A player asked to start a dedicated server from the launcher and then the game
from the same launcher, on one computer. The launcher held one child, the game
or the server's window, and rested every control while it had one. The server's
window opens no graphics device (ADR 0159), so nothing about the two programs
themselves stood in the way.

## Decision

1. **Two children, a lease each.** The game holds `game.lock` as before; the
   server's window holds `host.lock`, the lease `mercs-server` takes when it is
   started by hand from an installation on Windows. At most one of each. The
   updater already asks for both, and is refused while either is held.
   `mercs-client --server-window` takes no lease itself when a launcher
   supervises it.
2. **The server holds up only what would change it.** PLAY, SteamVR, joining
   and the settings pages stay ready beside it, and a running game does not keep
   a server from being started. Installing an update, repair, roll back, a look
   for updates, texture preparation, ADDONS and the choice of other game files
   wait for both, and the page says which to close. A download already under way
   goes on.
3. **The launcher goes down for the game alone** and comes back when the game
   ends, whether or not a server runs. The server's start and end move no window.
   The launcher closes when neither runs; until then its × minimises it, as it
   did for the game, and it says which it stays open for.
4. **The window tells the launcher how it stands in a file**,
   `launcher.server.json`, named by `MERCS_SERVER_STATE`: settings, starting,
   open or ended, and while open the address a game on this computer joins, the
   certificate's fingerprint and whether a password is asked. The password is not
   in it. A file, because the match's threads print to standard output, and a
   print into a pipe whose reader has gone ends the thread: a server would fall
   with its launcher. No listener is added.
5. **JOIN MY SERVER** starts the game with `--connect` and `--fingerprint`. A
   server bound to every address is joined over the loopback, one bound to a
   single address at that address. The named certificate lets a server with a
   fresh one in, and leaves the player's book of servers alone. A password is
   typed on the Multiplayer page and kept until the server ends.
6. **SHOW SERVER WINDOW** writes `show` to the window's standard input. Under
   Wayland a program may not raise its own window, so there it may do nothing.

## What the two share

Both run on one profile. No file is written by both:

| | The game | The server's window |
|---|---|---|
| Settings, bindings, saves, designs | reads and writes | neither |
| `identity.key`, `servers.txt`, `multiplayer.txt` | reads and writes | neither |
| `server.cfg`, `server.cert`, `bans.txt` | neither | reads and writes |
| Logs and crash reports | its own, a file a start | none, unless `--log` names one |
| Pipeline cache, remade textures | reads and writes | neither: no graphics device |
| The ADDONS profile | reads | reads |
| Sound device, controllers | opens | neither |

A server window opened running (`--server-window-start`) was taken for a game by
the log keeper, and would have pushed one of the game's ten logs out. It keeps
none now, as the other form did.

Both do want one port when the game hosts a co-op lobby: 47100, where the
server's default is the same. The second to ask is refused and says so. The
manual tells the host to give the server another.

## Not covered

- Linux and macOS run the same code, but `mercs-server` started by hand takes no
  lease there, so a second server is stopped by the busy port alone.
- A server window started by hand, without the launcher, still holds the
  launcher's settings, as a game started so does, and the launcher waits for it.
