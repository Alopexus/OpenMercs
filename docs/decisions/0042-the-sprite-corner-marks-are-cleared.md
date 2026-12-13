# ADR 0042: The sprite corner marks are cleared

- Status: **Accepted and built**, 2026-09-25. The decision is the owner's. It
  is an Enhanced departure in the presentation group of
  [ADR 0019](0019-the-ruleset-switch.md), and Classic keeps the original.

## Context

On a `Wol1Cam1` flight the owner saw "little notches in each of the four
corners" of the PPC bolt in flight, and took it for a masking fault.

**It is in the art.** Every frame of the bolt's sets `0x52` and `0x53` has its
four corner texels black at transparency 238, with every texel beside them
fully clear. A census of the 711 distinct images across all 108 mission scenes
found the same mark on 121 images, on all four corners, and 500 corner texels
in all. All are 32 × 32 or 64 × 64. It is too regular to be drawing, and it
is most likely the conversion tool's.

**The original draws it.** The shipped device keeps the high nibble of the
transparency, `15 - (238 >> 4) = 1`, so each mark is one level in fifteen: a
faint dark dot at each corner of the sprite. The Glide device's full byte
gives the same seven per cent. The PPC's model stacks two sprite tags, so its
dots reach about thirteen per cent. See [the `CEL` format](../formats/cel.md),
*Four corner texels just short of clear*. This project draws them exactly as
the device does, so nothing was masked wrongly.

The owner's words: "they're there by accident so we'll fix them up", and he
asked for any other instance in the image set to be caught.

## Decision

**Under Enhanced, a corner texel at transparency 238 with nothing the device
draws beside it is cleared when the mission's images load.**

**Only the corners.** The same census found 153 more isolated texels at
transparency 238: 21 on an edge and 132 inside an image. They are not
cleared. Transparency 238 is also the art's own faintest level: one explosion
frame draws 130 texels at it in its glow. A stray fringe texel inside a
drawing cannot be told from a mark, and a corner alone at that value can.
Every other isolated texel in the archive is brighter and varied, which is
drawing.

## Consequences

- `Presentation::corner_marks` (`CornerMarks::Kept` for Classic, `Cleared` for
  Enhanced), an options-page checkbox, and `MERCS_CORNER_MARKS=classic` for a
  flight.
- The career save's `RULE` chunk is version 8. The byte comes after version
  7's flyer byte and is read into the presentation group. An older chunk takes
  Classic's value when the rest of its presentation group is Classic's, and
  Enhanced's otherwise.
- `mercs_app::corner_marks::clear` runs on the flight's `MissionWorld::images`
  in `build_mission`, before any effect, projectile or device binds an image.
  The recovered decoders are untouched and still produce what the archive
  holds.
- Presentation only: nothing in the simulation reads it, and the soak does not
  move.
- Tests: `corner_marks` in `mercs-app` clears the four stamped corners. It
  keeps a corner the art reaches, a faint texel inside, and a corner of another
  value. It does not count a neighbour the device drops. The archive census is
  a scratch measurement, recorded here and in `cel.md`. Run through
  `clear` over every scene's distinct images, it clears exactly those 500
  texels, on 128 images (the 121 with four marks and 7 with fewer), and
  changes nothing off a corner. A PPC bolt rendered 700 units from the eye
  over a pale sky then has no dark pixel near any corner.
