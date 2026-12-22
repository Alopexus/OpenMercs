# ADR 0318: The picture follows the card on the desktop too

- Status: **built** (2026-12-23), on the owner's word on 1:1 stills. No change to protocol, ruleset, save or
  recording format. Classic's flights are drawn as before.
- Related: [ADR 0186](0186-a-render-scale.md) (the render scale), [ADR 0310](0310-the-preview-studio.md);
  `hardware/scale_dynamic.rs`, `hardware/scene_scale.rs`, `hardware/shell_world.rs`.

## Context

The goals for the slowest PC the project measures on, a GTX 960 at 1920 x 1080: 60 frames a second most of the time,
never under 30 in a heavy fight, at least 30 in the menu rooms. Measured there on High with the shipped data:

| | GPU time a frame |
| --- | ---: |
| A city flight | 13.0 ms, 13 % of its frames over 16.7 |
| The staged heavy fight | 35.0 ms |
| A menu room with a Mech | 39.9 ms, and 47 ms of the processor's |

Android already had what the fight needed: a render scale that steps down while the GPU cannot hold 60 and back up
when it can, scaled up by FSR. Its rooms are drawn at 67 % in one FSR pass. But on the phone each step paused the
flight for 25 to 80 ms, because every surface of the scene's size was made again inside that frame.

## Decision

1. **Dynamic scale is on by default on Windows and Linux**, down to 67 %, as on Android. macOS keeps it off. Every
   settings file is written whole, so an OFF written while OFF was the default says nothing of the player: it takes the
   default once, and an OFF chosen after that stays.
2. **A step makes nothing.** The surfaces for every scale the rule can choose are made with the first frame and kept for
   the flight. The menus let them go. The scale climbs the rungs it came down (67, 70, 80, 90, 100).
3. **A menu room starts at the frame's size** and goes to 67 % with FSR's one pass when 18 of 24 timed frames, after its
   first second, take the GPU over 16.7 ms. It stays there until the game is closed, so no room changes twice.
4. **A lamp's glow in a room keeps the width it has at the frame's size** wherever FSR enlarges the room, on Android too.

## Consequences

| GTX 960 | Before | After |
| --- | ---: | ---: |
| City flight, frames over 16.7 ms | 13 % | 4 % |
| Staged heavy fight | 35.0 ms | 22.7 and 23.7 ms |
| Menu room | 39.9 ms | 21 ms |

On the phone (Dimensity 9500, High) the longest frame of a `sig2scn1` flight fell from 83 ms to 35, with the
simulation's own pause gone as well (its triangle list is given its room at once). Frame rates are unchanged.

- The kept surfaces cost memory during a flight, most at large windows.
- A slow card's first menu room changes size once. FSR's pass is made with the room and the temporal pass is kept, so
  the frame that changes takes 24 to 26 ms there (70 and 106 before they were, both shaders built inside that frame).
- With no GPU timers, neither rule acts and everything draws at the size asked for.
- Gathering a fight's lights to four, Android's other saving, was tried on the GTX 960 (35.0 to 31.9 ms) and left out: it
  lit distant buildings white.
- A measurement that wants the full size now has to ask for it: `MERCS_RENDER_SCALE_DYNAMIC=off`,
  `MERCS_SHELL_RENDER_SCALE=1`.
