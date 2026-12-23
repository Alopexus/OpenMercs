# ADR 0339: The credits roll after the story's last mission

- Status: **built, unflown** (2026-12-24). Both presets. No `RULE`, no save, recording or protocol change.
- Related: [campaign event movies](../behavior/campaign-cinematics.md), [ADR 0327](0327-an-abort-is-not-the-end-of-a-career.md),
  [ADR 0030](0030-the-shell-music.md).

## Context

The original has no credits after its campaign: the story's last contract plays `MEND`, a retirement `MRICH` or
`MPOORW`, and the shell goes back to its menu. OpenMercs names its makers, its testers and the original's team in About
alone.

## Decision

1. **What it says** is `mercs_shell::credits`, in one place and in one order: the wordmark, who made it, the sound
   library, the testers, the original's team, two closing thanks and the rights notice. The team, the notice and the
   soundtrack's line are About's own constants.
2. **When it plays: once the story's last contract is behind the company** (campaign selector 4: `LUT4CAM1`, and
   `Novice36` in the linear mode).

   | How the story ends | The credits come | Then |
   | --- | --- | --- |
   | Retired, rich or poor | after `MRICH` or `MPOORW` | the ending's page |
   | `LUT4CAM1` lost, Enhanced | after `MPOORW` | the ending's page |
   | Won, and in debt | after `MPOORW`, which disbands the unit | the main menu |
   | The company plays on | after the choice is saved | the Bridge |
   | The linear mode's last mission won | after `MEND` | the main menu |
   | Retired later, from free play | after `MRICH` or `MPOORW` | the ending's page |

   Not after a defeat on another contract, in free play or before it, a company that goes under elsewhere, a career that
   ended before the story did, nor a pilot killed, whose death film ends the session and leaves his last save. MAIN MENU
   or BACK while the ending's film plays leaves the film and not the credits. BACK on the ending leads to the main menu, as
   MAIN MENU does; it led to the Bridge of a career that was over.
3. **Nothing is saved for it.** What the save keeps already says whether the story is over and how the career ended, so
   a finished career opened again shows its film and the credits after it. The choice to play on is saved before they
   start: a game closed during them opens on the Bridge.
4. **Its track is the remade "Opening Cinematic", once**, at the music level, whether or not the shell's own music plays.
   The shell's music goes quiet and waits, and comes back where it was. The roll's speed is the track's: the last line
   leaves over the top as it ends, 163.2 seconds. A level of nought is silence.
5. **By time, never by frames, and it always ends.** The roll keeps its own clock and leans on the track's while that
   moves. With no track, no output device or one that dies, it rolls in silence for the same time.
6. **Two presses skip it.** Any key, click, tap or button of a pad, a flight device or a headset's hands, or Android's
   Back, shows "Press again to skip" for three seconds, and a second leaves. The films' own SKIP VIDEO is one press of a
   button on the screen, which a press of anything cannot be: the key that skipped the film would skip the credits too.

## Consequences

The roll is `Cinematic::Credits`, so it has the films' one-shot exit and their guards: no saving, no tab and no other
page until it is over. `mercs-client`'s `credits.rs` draws it and `music::Music::start_credits` plays it.

**To take it away**: the three places in `shell/cinematics.rs` that play `Cinematic::Credits`: after an ending's film
(`roll_the_endings_credits`), on the choice to play on (`finish_story`), and before the session ends
(`CreditsThenEndSession`).
