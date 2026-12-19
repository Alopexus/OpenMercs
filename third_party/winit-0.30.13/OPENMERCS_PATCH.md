# winit 0.30.13, patched

winit 0.30.13 from crates.io (Apache-2.0, see `LICENSE`), used through the
workspace's `[patch.crates-io]`, with three changes. The first is in
`src/platform_impl/macos/app_state.rs` (marked "OpenMercs"): on macOS an
event loop's run ending no longer closes every window. The game runs its shell
and each flight as runs of one loop and hands the one window and its Metal
device between them (`crates/mercs-client/src/handover.rs`). A window still
closes when it is dropped, and every window still closes when the application
terminates.

A second change, in `src/platform_impl/linux/mod.rs` (marked "OpenMercs"): on
X11 an event loop is refused with an error that names the library when
`libxkbcommon` or `libxkbcommon-x11` cannot be loaded. Unpatched, the first
use of either panics inside the event loop's constructor, and a player who
started the game from a menu sees nothing at all.

A third change, on Wayland (marked "OpenMercs"; the new file
`src/platform_impl/linux/wayland/alive.rs`, and the lines that reach it in
`wayland/mod.rs`, `wayland/state.rs`, `wayland/event_loop/mod.rs` and
`src/platform/wayland.rs`): a compositor's `xdg_wm_base.ping` can be answered
while the event loop's thread is busy. A compositor offers to end a program as
"not responding" when a ping goes unanswered for a few seconds, and winit
answers on the event loop's thread, which in the game also loads a mission for
tens of seconds. The shell global now sits on an event queue of its own. The
event loop's thread dispatches that queue as it turns, as before. Between
`winit::platform::wayland::busy_for(lease)` and `busy_done()` a second thread
reads the connection and answers instead. Outside a lease only the event
loop's thread answers, so a program that has stopped without saying so is
still found out. `tools/release/linux-ping.py` times the answers.

To move to a newer winit, take the release's source, make the same changes, and
update the `[patch.crates-io]` entry; drop the patch once winit offers a way to
keep windows across runs.
