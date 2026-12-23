# ADR 0315: A Linux load turns the window's event loop

- Status: **built** (2026-12-21). Linux only. No change to the vendored winit, to how the Wayland or X11
  connection is read, to the mission that is built, or to protocol (31), ruleset (146), save, design-file or
  recording format. Windows, macOS and Android compile an empty `breathe` and a lease that does nothing.
- Amended 2026-12-24: on macOS the loading picture moves (below, "The picture on macOS"). Built, not yet run on a
  Mac.
- Related: `crates/mercs-client/src/flight_loading.rs`, `flight_loading/breathing.rs`, `App::fill_ahead` and
  `App::open_device` in `main.rs`, `campaign.rs` (`run`, `fly_restarting`, `selftest_flight`), `net_play.rs`
  (`enter_match`), `reporting.rs` (`note_loading`), `mercs-session`'s `WorldHooks::between`,
  `tools/release/LINUX.md`.
- Amended the same day after the first trial (below, "Cold loads").

## Context

A flight is assembled between two runs of the window's event loop: the shell's run ends, `build_mission`
assembles the mission and `App::resumed` (the flight run's first callback) opens and fills the device. For all of
that the window's thread read nothing from the display. A Wayland compositor asks each window's program whether it
is alive (`xdg_wm_base.ping`) when the player touches the window, and GNOME offers to force the game closed when no
answer comes in five seconds (`org.gnome.mutter check-alive-timeout`, 5000 ms). An X11 window manager does the
same with `_NET_WM_PING`. A player could take the game for crashed.

Measured on Ubuntu 26.04 (GNOME on Wayland, a GTX 1050 Ti) with a pass-through that pings the client four times a
second, before this change:

| Load | Longest unanswered ping | Longest pieces of the stay |
| --- | --- | --- |
| Career launch (`--selftest-campaign`, `tra1scn1`) | 11.4 s to 11.6 s (31.6 s with cold caches) | relief ground tiles 5.2 s, remade Mechs' upload 2.9 s, remade Mechs' load 1.2 s |
| Instant Action, `ran0scn1`, seed 384643 | 9.8 s (36.7 s the first time its sheets were built) | the world's upload (27.4 s that first time), remade sheets' collision 3.3 s, relief 2.7 s |
| Multiplayer join, loopback server, `bet1scn1` | 13.9 s | relief 3.5 s, remade Mechs' upload 3.0 s, remade Mechs' load 1.5 s |

Only the last stage (the device's fill, inside `resumed`) touches the device. The rest is computation on the window's
thread.

After it, the same loads: the longest unanswered ping 0.60 s to 0.88 s (campaign), 0.86 s (Instant Action), 0.78 s
(join); the longest stay away from the loop 0.77 s to 1.04 s, each time the session's assembly of the mission before
its first hook, one call in `mercs-session`. The loads took as long as before, within the runs' spread of half a
second.

## Decision

1. **A load lends the event loop.** Where a flight is assembled between two runs (a career launch, Instant Action, a
   restart as the other preset, a multiplayer or co-op join, the campaign self-test), a `flight_loading::Breathing`
   lease borrows the loop for the load.
2. **The load breathes.** `flight_loading::breathe()` is called at every stage change and inside the load's long
   loops (relief tiles, sheet packages, remade chassis and models, the world's faces). Once 100 ms have passed since
   the last turn it runs winit's own `run_app_on_demand` with a handler that exits after its first poll: winit
   reads the connection and answers the ping itself, on the window's thread, exactly as on every other screen.
3. **The device is filled before the flight's loop runs** (`App::fill_ahead`), under the same lease, by the code
   `resumed` ran (now `App::open_device`); `resumed` takes the device as it is. Not under VR, and not for a flight
   named on the command line, whose window is first made in `resumed`.
4. **Nothing of a turn reaches the game.** Keys, clicks, the pointer, the wheel, touch, redraw requests and the rest
   are dropped. The last focus, the modifiers, a resize (as the window's size when the flight starts) and a close
   request are held and given to the flight at its first turn, as they would have arrived before.

The flight's log says how the load went: `loading: the window's loop turned N times in T s, the longest stay away
M ms (Mission a, Terrain b, Mechs c, Renderer d), from <file:line> to <file:line>`, the places in the code where the
longest stay began and ended (`breathe` is `#[track_caller]`). The same line is written as a `report:` line into the
game's own log file, where a game the launcher started keeps it; it rides along in a crash or problem report.

## Cold loads (amendment)

The first trial still raised GNOME's prompt on an Instant Action launch. Every warm load had been measured; the
cold ones had not. With a cache folder of its own (`XDG_CACHE_HOME`, which also holds NVIDIA's shader disk cache)
the Instant Action launch left one ping unanswered for 28.1 s: the world's upload compiles some 25 pipelines of a
shader variant the driver had never compiled (0.5 to 1.9 s each), all inside one stay, and the indexed meshes'
another 8.2 s. The dressing's library for a new biome (`burnt_forest`, 5.2 s) is built on its own thread while the
flight starts and never held the window's thread.

So `breathe` is now also called before each of the world's pipelines and each indexed-mesh pipeline, between the
remade Mechs' pipelines, in the props' upload (meshes, pipelines, materials), between the warm-up's terrain and
ground pipelines, per sample of the flight's sound library, and at three new points of the session's assembly
(`WorldHooks::between`, a default method that does nothing for the server). The census, on the same machine, every
cache cold and then warm (longest unanswered ping; longest stay and where):

| Load | Cold before | Cold after | Warm after |
| --- | --- | --- | --- |
| Career launch (`--selftest-campaign`) | not measured cold with the first build | 1.92 s; ground pipeline 1.93 s | 0.33 s |
| Instant Action, `ran0scn1` | 28.1 s; the world's pipelines, one stay of 28.2 s | 1.82 s; ground pipeline 1.95 s | 0.56 s |
| Multiplayer join | not measured cold with the first build | load: ground pipeline 2.42 s; 4.3 s in the flight's first frame (below) | 0.83 s |

What is left cold is one pipeline compiled by the driver for the first time, which no loop can cut: up to about two
seconds on this machine, once per shader variant per machine, until the driver's cache holds it. And the flight's
first frame makes the pipelines it draws with (the plumes, the sky, the spires and the rest) inside the frame's own
callback, outside any load: cold, about 1.5 s (Instant Action), 1.8 s (career) and 4.3 to 4.6 s (join) on this machine, once; the window still shows the loading card meanwhile.
Making those at load as well is the next step if a slower machine shows the prompt there.

## The picture on macOS (amendment)

A tester's loading screen stood still on macOS. The turns above are not what moves the picture: they answer the
desktop, and on Linux the card stays as the shell left it. On Windows the light moves because the shell's device is
of no further use and is handed to a thread that shows the picture every 66 ms (`flight_loading`'s `presenter`)
while the window's thread assembles the mission. On macOS the shell's window and device are the flight's own
(`handover.rs`: a flight drawing through a second Metal layer in the process drew wrongly), so they waited in their
slot through the load, and nothing drew.

There, now, a thread is lent the window's **surface** alone (`hardware/lent_surface.rs`, `flight_loading/moving.rs`),
with a second hold on the device and queue, which `wgpu` shares between threads. The device stands meanwhile as an
Android app's does off the screen, and is filled as ever, so the picture moves through all four stages; on Windows it
stands still through the last, since the flight opens a surface of its own there. `App::resumed` takes the surface
back when the device is filled; a launch that no flight took up gives it back when it ends.

- **What stays on the window's thread**: the window, its events, and the surface's making and resizing. The lent
  surface never asks the window its size or scale. `CAMetalLayer`'s `nextDrawable` and a drawable's present may be
  called from any thread, and `wgpu`'s Metal surface is not shown in a Core Animation transaction, so a picture does
  not wait for the window's thread.
- **A thread that does not give the surface back** within five seconds is stuck in the driver: the flight says so and
  makes another surface.
- **The log says how it went**, a line a load on the console and in the game's own log: `loading: the picture was
  drawn N times in T s (Mission a, Terrain b, Mechs c, Renderer d), M missed, the longest wait between two W ms`. A
  Metal layer has at most three images and gives one again only once the display is done with it, so a count well
  over three is a picture that reached the display. `MERCS_LOADING_PICTURE=still` is the control.
- **Not done on macOS: the turns.** The window's thread still answers nothing during a load there, so the pointer
  may turn into the wait cursor. winit allows the same turns there; they are left until this has been seen on a Mac.

## Why not the earlier way

`a89f013b` patched the vendored winit to keep the shell global on its own event queue and answered pings from a
second thread during a load. Every build with it read the mouse and keyboard late, often by seconds, from the first
screen, and the mechanism was never found; it was reverted (`d96544ea`). This decision leaves winit and the
connection as they are: one thread, the loop's own dispatch, no second queue or reader, and outside a load not one
line of the input path runs differently.

Also rejected: **assembling the mission on a worker thread** while the window's thread waits in the loop. The
build reads and writes thread-locals of the window's thread (a net game's pending build, the pinned sheets of a
replay or match, the image look) and would need an audit of every one of them to assemble the same mission.
**`pump_app_events` with a timeout**: in winit's Wayland backend it starts a thread that watches the connection
(`PumpEventNotifier`) for the rest of the process, a second reader. **Repainting the loading card** during the load:
on Linux the card stays as the shell left it, as before.

## Costs and limits

- Each turn costs a dispatch and a round trip to the compositor, about a millisecond; at one a tenth of a second the
  load is about 1% longer.
- A single call that is not cut keeps the loop waiting for its whole length: a pipeline compiled for the first time
  (up to about 2.4 s cold here), a net game's sandbox pieces in `mercs-server` (about 0.6 s each), a remade
  chassis's package (about 0.5 s), and the device's open.
- A flight named on the command line (a scene or a replay) still opens its window and fills the device inside
  `resumed`; its restarts are covered.
- The network is not read during a load, as before: a joining client's server sees the same silence, about as long.
