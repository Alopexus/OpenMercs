# ADR 0034: Game controllers, through `gilrs`, in the client alone

- Status: Accepted
- Date: 2026-09-19
- Extends [ADR 0010](0010-windowing-layer.md), which put every device in
  `mercs-client` and kept `mercs-app` headless.
- Plan: project notes.

## Context

The owner asked for game controller support on Windows and macOS, with Linux
and Android to follow. `winit`, the window layer, has none. The original game
had joystick and throttle-stick maps (`JOYSTICK.MAP`, `FLTSTCK.MAP`) and no
gamepad support, so this is a new device rather than a recovered one: no
recovered rule changes, and nothing in the simulation learns what a pad is.

## Decision

**`gilrs` 0.11, in `mercs-client` only**, with its default backend
(Windows.Gaming.Input on Windows, IOKit on macOS, evdev on Linux).

- It is pure Rust, MIT/Apache-2.0, and carries SDL's controller database, so a
  known pad reports one standard layout everywhere.
- **The pad becomes the `ActionState` the keyboard makes**, in the client,
  before the session sees it. `mercs-app`, the replay format and the soak
  stay device-free, as ADR 0010 requires.
- **Only one module talks to `gilrs`** (`mercs_client::pad`). It fills a
  device-neutral snapshot, and the bindings, the menus and the settings page
  read that. **Android**, which `gilrs` does not support, would fill the same
  snapshot from the activity's input events.
- **Bindings are the player's, not the career's**: `controls.json` beside the
  saves, overridden by `MERCS_CONTROLS`.
- **The on-screen keyboard** (`crate::osk`) types the shell's text fields with
  a pad. 2026-12-21: on Android a finger's tap on a field types with the
  phone's own keyboard instead (ADR 0316); the on-screen keyboard stays for
  the pad's A and whenever the phone's cannot be had.
- **The pad drawings on the Controls page are the owner's own**, from the
  Phaethon project, drawn from their SVG paths by a small reader in the client
  rather than through an SVG library.

## Consequences

- The architecture test's pinned list for `mercs-client` gains `gilrs`.
- A Linux build needs the `libudev` development headers.
- A Windows pad that only XInput sees would need `gilrs`'s `xinput` feature;
  Windows.Gaming.Input covers Xbox and PlayStation pads, so it stays off until
  a pad is found that needs it.
