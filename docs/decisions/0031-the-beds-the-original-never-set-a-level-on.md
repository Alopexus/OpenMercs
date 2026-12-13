# ADR 0031: Three room beds get the level the original forgot to set

- Status: **Accepted**, 2026-09-20, as part of step 3 of the owner's audio
  request. Unflown; the owner's calibration pass is what confirms or moves it.
- Narrows [ADR 0007](0007-classic-numerical-behaviour.md), which draws the line
  every departure crosses on purpose.
- Sits beside [ADR 0023](0023-recovered-defects-the-campaign-does-not-reproduce.md),
  which covers recovered defects omitted with **no** lever back. This one has a
  lever, and the reason it does is the whole argument below.

## Context

The recovery is in [shell-audio.md](../behavior/shell-audio.md), *A recovered
defect*. Twenty-six of the original's shell screens each construct one looping
room bed and start it as the screen comes up. Twenty-two of them then set a
level on it. **Three do not**, and one of the three is the Starport.

The level matters because the original's sound object defaults it to `1` on a
scale of `0`–`127`, and that level reaches the mixer unscaled — the shell's
master multiplier ships at exactly `1.0`. So those three rooms play an
eight-second bed about 42 dB under what every other room uses. It is not quiet;
it is inaudible.

Three things make *omission* the reading rather than intent:

- every other bed construction in the module sets a level, and the three that
  do not are otherwise ordinary;
- the item they share is a normal, well-levelled recording, so this is not a
  loud file being held down;
- the counting was done module-wide, on the object's own storage slot, not
  inside the constructing function — so "no level is ever set on it" is a
  closed statement rather than an absence of evidence.

**The owner asked for exactly these rooms.** His request of 2026-09-20 names
"the mechlab, starport, dropship and office". Reproducing the defect answers
one of the four with silence, and would look like the feature not working.

## Decision

**The three beds play at level 20.** The first build used 30, which is what
the other twenty-two rooms overwhelmingly use and what the office and
Dropship beds sit at; the owner flew the Starport the same day and asked for
it softer, and 20 is his number.
`MERCS_SHELL_BED_UNSET=classic` restores the original's `1`.

This is a departure and takes the full treatment — this ADR, the lever, and a
row in [the divergences register](../divergences-from-the-original.md) — rather
than ADR 0023's no-lever omission.

## Why this one keeps its lever

ADR 0023 removed the lever from two defects on the transaction surface: a
busy-wait that can hang, and a prompt that cannot be dismissed. Its argument
was the owner's — *a switch for a defect nobody wants is dead code* — and it
turned on both defects costing the player **time or control** and giving
nothing back. Neither is a thing anyone could prefer, so a switch to restore
them would never be thrown.

This is not that. A silent room is a thing a player could genuinely prefer, and
more to the point it is a thing a *listener* has to be able to check: the whole
question of what the original sounded like in the Starport is answerable only
by hearing it as the original had it. The lever is what keeps the recovery
runnable, which is the reason the project has levers at all.

It is also the narrowest possible departure. It changes one number in three
rooms. It does not touch which item plays, or the loop, or any of the
twenty-two levels the original does set — those are carried through exactly,
including the repair bay's `17`, which is the only level in the original that
is not a round number and which nothing here rounds.

## Consequences

- Three of this client's rooms hum where the original's are silent. A player
  who wants the original throws one switch.
- The chosen `20` is **not** recovered and is not claimed to be. It started as
  the modal level of the beds that do set one and became the owner's own
  after he heard it in the room. Moving it again is one constant,
  `UNSET_BED_LEVEL`.
- `shell_sound::RoomBed::level_supplied` is true for exactly these three, so
  the self-test prints which rooms are running on a supplied level and the flag
  cannot quietly spread to a fourth.
- **What would retire this ADR entirely**: nothing in the binary — the reading
  is closed. Only the owner deciding he wants the silence.
