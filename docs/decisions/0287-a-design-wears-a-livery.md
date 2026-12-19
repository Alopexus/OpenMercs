# ADR 0287: A design wears a livery, and every player sees it

Status: built, unflown (2026-12-20). The owner's word of 19 December 2026: "Instant Action and Multiplayer mech
lab should also provide options to select camo and canopy colour." Departs from nothing: the original has no
design lab and no remade Mechs. No `RULE` version: paint is not the simulation. **Protocol 31.**

## What there was

A career's Mechlab draws a PAINT block (ADR 0043): SCHEME, NUMBER and VISOR, each `<` and `>` about its value,
kept per owned Mech in the career (`Career::liveries`). A design's working copy is the same Mechlab over a
scratch career (ADR 0222's way, item 31), so the block was in its code, but:

| | desktop | touch |
|---|---|---|
| drawn in a design's lab | no: a stock copy has no identity, and the block needs one | no paint in the touch lab at all |
| kept in the design | no: the design is the lab's edits done again, and paint is no edit | no |
| saved in the design file | no | no |
| shown in the Instant Action and multiplayer previews | no | no |
| flown | no: an Instant Action seat wears no livery | no |
| sent to other players | no | no |

## The rule

1. **The copy's Mech is the scratch career's own** (`Shell::design_lab` gives a stock copy an identity), so
   the Mechlab's PAINT block is drawn in a design's lab and sets its livery as a career's does: free, at once,
   and not a refit (no lab edit). The touch lab of a design's copy has a fifth step, PAINT, whose three rows
   SCHEME, NUMBER and VISOR step as the desktop's `<` and `>` do. A pad steps both with Left and Right. A
   career's own touch lab is unchanged.
2. **The choices are the career's**: the camouflage schemes and the windscreen coatings the client's authored
   files offer (`assets/remake/schemes.json`, `visors.json`), the number 00 to 99. No new art.
3. **The design keeps its livery** (`Draft::livery`). Saving writes it, APPLY puts it on the Instant Action
   seat (`LanceSlot::livery`, the company's scheme and the seat's place filled in for what is left at its
   default), so the preview and the flight draw it as a career's Mech is drawn. A change of paint is unsaved
   work, as an edit is.
4. **Only what the game offers.** A design's livery is held to the schemes and coatings the game offers
   (`mercs_campaign::livery::SCHEMES`, `VISORS`, which a client test holds to the authored files): the copy
   refuses another, and so does the file's reader, which is the server's judge of a joiner's design.
5. **Every player sees it.** A server that seats a joiner's design tells every client what it wears with the
   Mech record it derived (`SlotDesign::livery`), in the welcome and in the match; each client draws that
   pilot's remade Mech in it, his side's insignia on it.

## On record

- **Design file version 5** (`OMDES05`) carries the livery after the lab byte: the scheme's name (one byte of
  length, 0 for the default, then its bytes), the number (one byte, `0xFF` for the default), the coating's name
  (as the scheme's). Version 5 is written where a design has a switch (ADR 0286) or a livery; a version 5 file
  with a switch and no livery carries the three defaults. A design with neither is written as versions 1 to 4
  as before, and those still read and write back the same bytes. No version 5 file existed before this record.
- **Protocol 31**: `SlotDesign` gains the livery, each of its three choices or its default; a protocol 30
  client cannot read it, so the two are refused each other at the hello. The release tools name 31.
- No save-format change: a career's liveries are untouched, and the Instant Action launch already carried a
  seat's livery.
- Classic draws the archive's Mechs, which wear no livery; the block is not drawn there, as before.
