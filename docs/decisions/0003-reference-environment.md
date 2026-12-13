# ADR 0003: Legacy reference environment

- Status: Accepted
- Date: 2026-08-14

## Decision

Use 86Box with a licensed Windows 98 Second Edition installation and emulated
period hardware as the authoritative environment for original-game behavior.

Maintain an optional Windows 11 compatibility lane using an untouched copy of
the installed game plus one well-documented compatibility wrapper at a time.
This lane is for quick access, captures, and diagnosis. It does not define
Classic timing or rendering behavior unless it agrees with the authoritative
environment.

Do not build a custom compatibility adapter during Phase 0. First determine
whether existing wrappers can provide a convenient local run. New adapter code
is justified later only when it yields unique observability or compatibility
needed by the reimplementation.

## Rationale

- The game targets Windows 95-era DirectX and hardware-specific rendering APIs.
- Low-level emulation provides a fixed period CPU, graphics, audio, and timing
  profile instead of exposing the game directly to a modern processor and OS.
- Windows 9x support and graphics integration are limited in mainstream desktop
  hypervisors.
- Compatibility wrappers deliberately translate graphics/input/audio behavior;
  this makes them useful but unsuitable as the sole behavioral oracle.
- Two lanes let us distinguish original quirks from emulator or wrapper quirks.

## Consequences

- The project owner supplies licensed Windows and game media and performs the
  interactive guest installation.
- VM disks, firmware, media images, installed files, and captures remain local
  and uncommitted.
- Every reference run records emulator version, machine configuration, guest
  state, game variant, renderer, and source hashes.
- 86Box checkpoints are powered-off machine clones or verified cold copies, not
  assumed hypervisor snapshots.
- Important observations should be repeated on the second lane or another
  configuration before being marked confirmed.
