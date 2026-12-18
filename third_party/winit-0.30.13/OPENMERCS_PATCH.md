# winit 0.30.13, patched

winit 0.30.13 from crates.io (Apache-2.0, see `LICENSE`), used through the
workspace's `[patch.crates-io]`, with two changes. The first is in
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

To move to a newer winit, take the release's source, make the same changes, and
update the `[patch.crates-io]` entry; drop the patch once winit offers a way to
keep windows across runs.
