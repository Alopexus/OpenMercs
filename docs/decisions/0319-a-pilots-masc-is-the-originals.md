# ADR 0319: A pilot's MASC is the original's (RULE 147)

- Status: **built, flown by the owner** (2026-12-23). `RULE` version 147, one byte. **Protocol 32.** No change
  to the save's or the recording's layout beyond the byte; the recording gains an optional field.
- **Amended the same day by [ADR 0320](0320-enhanceds-masc-is-mechwarrior-onlines.md)** (`RULE` 148): this rule is
  **Classic's column** ("Yes, classic gets MASC too"), and Enhanced's is MechWarrior Online's. At 147 it was Enhanced's
  and Classic had none, which a recording made then still replays. What the text below says of Enhanced is of 147.
- Related: [MASC](../behavior/masc-timing.md) (the reading), [ADR 0256](0256-an-ai-mechs-reverse-follows-its-walk-cycle.md)
  (the walk cycle), [the boost timer](../behavior/boost-timer.md).

## Context

A Mech could carry MASC, the dash had its lamp and the Classic HUD its word, and none of it did anything. The owner,
23 December 2026: "Get MASC working in-game".

The notes held a specification to build from, and it was wrong: it gave MASC the jump jets' ten-second charge, their
sound and their heat. The reading was done again, from the key to the drive, in both Windows builds, and
[the document](../behavior/masc-timing.md) is rewritten.

## Decision

**The original's MASC, as read.** The key engages and disengages it. While it is on, the drive's target is 1.5 times
the throttle's on two of the six keys of a stride, which comes to a sixth more speed. About once a second of
running, a roll may put it off and add half the Mech's heat to it. No timer, no charge, no heat of its own; the jets
are untouched; the AI has none.

**Not taken: a steady 1.5.** It is what the constant suggests and what a pilot may expect. It is not what either
build does, so it is a proposal for the owner and not in the code. (He took a steady boost of another size for
Enhanced: ADR 0320.)

**The heat of a malfunction is the 16-bit build's half**, the build this project follows. The 8-bit build adds a
quarter.

**`J` is the default key.** The original's is `v`, which switches the view here. `J` had no plain use (`Alt+J` is the
lance's). A saved profile that had put `J` to another use keeps it, and MASC comes to it unbound. A pad has an action
for it and no default button: every button is taken. The touch controls show a button beside JUMP on a Mech that has
MASC, and nothing on any other.

**What the pilot sees and hears**: the original's three sounds, *MASC engaged* from the computer and silence when it
goes off, *MASC malfunction.* and *Not equipped with MASC.* on the message bar, `MASC` on the Classic HUD, the dash's
lamp, the Clan cockpit's systems page, and `MASC` in amber over the Enhanced HUD's speed bar, where the heat bar's own
warnings stand over it.

**The Enhanced HUD has no message bar** (the owner, 1 October 2026), so under it neither line is seen: a malfunction is
its sound and the word leaving the speed bar, and the key on a Mech without MASC does nothing that shows. Both lines
show under the Classic HUD.

## The net game

A pilot's input carries the press, a one-shot like the others: a repeated input does not press it again and a late one
is carried once. His own movement state carries the switch and his walk cycle's phase, because the push follows the
stride: a prediction whose stride is a key off would be corrected on every snapshot. It is one bit for a Mech with no
MASC. The server rolls the malfunction; the client's copy never does, takes the switch as told, and hears the sound
and reads the line from the server. Neither message could be read by a protocol 31 build, so the number is 32.

## Checked

- Fail-first tests in `mercs-sim` for the key, the speed, the malfunction, the jump and the Mech without it.
- `mercs-session/tests/masc.rs` on the archive: its MASC Mechs, `bet1scn1` with MASC on against off, and the controls
  bit for bit (a Mech without it, Classic, a recording's ruleset from before 147).
- A saved career of before 147 takes its column's; a recording of before replays with none, and the kept recordings
  replay every checkpoint.
- The wire: the press, the state in full and against a baseline, and 31 and 32 refusing each other.

## To put it back

`MERCS_MASC=off` in Classic; `MERCS_MASC=original` gives it to Enhanced. Either makes a flight Custom.
