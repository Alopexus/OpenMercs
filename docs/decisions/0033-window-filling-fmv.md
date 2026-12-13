# ADR 0033: movies fill the window

Selected by the owner on 2026-09-21: all FMV playback fills the game window,
including fullscreen, with the picture **stretched to the window's shape**.

Playing and paused briefing, takeoff, landing, pilot-event and ending movies
own the viewport. Controls overlay the image and hide after inactivity;
moving the pointer or approaching the lower edge reveals them. There are no
new global keybindings. Skip/completion reveals the briefing text or ending
summary, or completes the event's existing transition. The 8-pixel audio-only
letter continues to show text. Unavailable movies retain the text/transition
fallback.

**Amended 2026-09-23 by the owner: briefings are the exception.** A mission
briefing's movie plays in the briefing screen's transmission panel, beside
the orders and journal, not over the window. This matches the original:
`0x1005A59A` case 3 opens the briefing movie in a window at (377, 26) on the
briefing screen, and the text panels stay up. Takeoff, landing, pilot-event,
story and ending movies still fill the window as above. The rule lives in
`movie_fills_window` in the client.

`MERCS_FMV_ASPECT=original` preserves the decoded frame's aspect ratio with
black bars. The default stretches without cropping. This changes presentation
only: palette, decoded pixels, audio and source frame intervals are unmodified.
The low-resolution original is already enlarged with linear sampling; this is
not AI restoration. An optional installation-time restoration cache is deferred.
