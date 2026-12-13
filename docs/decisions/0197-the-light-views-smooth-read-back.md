# ADR 0197: The light view's smooth read-back, behind a lever for the owner's choice

- Status: **Built**, 2026-11-13. Proposed behind `MERCS_THERMAL_READ=smooth`
  the same night; the owner flew both (checklist 19) and answered "Smooth as
  enhanced's default. Agreed.", so the smooth read-back is Enhanced's
  default and Classic's look keeps the nearest one. Presentation only:
  nothing the simulation reads, no `RULE` version, no wire change.
- Related: [ADR 0063](0063-classic-s-cockpit-and-the-thermal-view-through-the-glass.md)
  (the thermal view through the glass under Enhanced);
  [ADR 0019](0019-the-ruleset-switch.md) (the light view as the whole
  picture read back through its palette); `mercs_render::palette` (the
  read-back, "this reproduction's, not the original's").

## Context

His note at the foot of checklist 17: "Night time fog looks strange in
thermal optics mode, might need to skip the fog elements in the thermal
optics shader pass perhaps?"

What the stills say (`<lane-scratch>\answers\thermal\`, the flight
build `8e8b77b9` self-tested on bet2scn1 and bet4scn1 at night, Enhanced,
the dressing on, the light amplification pressed at tick 10 and held):

- **Under the light view the whole night scene breaks into contour rings**:
  the modern sky's cloud sheet and the lit ground become red and dark-red
  blotches with hard edges. That is most likely what read as strange fog.
- **The fog is not the cause.** bet2 and bet4 author no distance fog
  (`sky-weather.csv`: "air clear"). Enhanced's night mist is drawn there,
  but with it left out (`MERCS_ATMOSPHERICS=weather`) under 2% of the
  thermal frame's pixels change by more than 32 levels; the rings stay.
- **The read-back is.** The light view recolours the finished true-colour
  frame: each pixel's 5-bit cell is read back to the nearest entry of the
  night's base palette (slot 0 here, palette 113) and shown as that entry
  of the light amplification's (slot 12, palette 108). Recreated offline
  from the plain still, that reproduces the client's thermal still on 83% of
  the pixels within 8 levels (the rest is the HUD and the glass's glow).
  Slot 12 is no function of brightness: sorted by the base entries'
  luminance, neighbouring entries' slot-12 luminances differ by 54 levels
  on average, and 109 of 255 steps exceed 40. The original never met this:
  its pixels were palette indices, so a ramp of shades stayed a ramp. A
  true-colour gradient lands on entries from different ramps, which slot 12
  sends far apart.

## Decision

**A smoothed read-back for the light view, behind a lever, for him to
fly.** `PaletteRemap::smoothed_toward(slot 12)` gathers the held palette's
colours for the base entries near each luminance into one 256-step ramp (a
Gaussian of 6 levels), and a cell takes the ramp's colour at its own
luminance. It is cross-faded from the cell's own colour by how far the
display palette has gone from the base toward slot 12 (its projection on
that line), so the 181-tick fade in, and the fade back, start and end at
the frame. The device's shader is unchanged: it looks up the same 32,768-cell
table, filled differently.

- `MERCS_THERMAL_READ=smooth` turns it on; `nearest` (the default) is the
  read-back as it was.
- **The light view alone**: the client builds the smoothed table beside the
  nearest one when the base palette changes, and hands it to the device only
  while the light view holds or fades back. A flash's read-back is
  untouched. So is the software device's (the period option).
- Both presets for the review. Whether Classic keeps the nearest read-back,
  which is the look the original's palette trick produced on its indexed
  picture, is part of the question to him.

Measured alternatives, offline on the same still
(`<lane-scratch>\answers\thermal-readback-bet2-*.png`): the six
nearest entries blended (still swirls in the sky); the ramp added to each
pixel as an offset (keeps the night's own hues: a purple sky, green tints);
the k-th darkest base entry paired with the k-th darkest slot-12 colour
(keeps the night too dark, and slot 12's few blue entries leak in). The
luminance ramp is the smoothest that still reads as the light view.

## Checked

- `the_smoothed_read_back_goes_by_luminance_and_fades` (`mercs-render`):
  at the base every cell keeps its own colour; at the held palette every
  pair of cells of one luminance takes one colour; halfway is halfway within
  2 levels; the nearest read-back is untouched.
- Self-tests of this branch's build on bet2scn1 and bet4scn1 at night with
  each lever value, the light view held
  (`<lane-scratch>\answers\thermal-smooth\`, and
  `thermal-smooth-sheet.png` beside it): `nearest` shows the rings as
  checklist 17's build did; `smooth` shows none, the sky's clouds and the
  ground as soft red-orange gradients and the cockpit kept as the glass
  keeps it; its contrast is lower and the fires read less yellow.

## Consequences

- A look change awaiting his choice: the smooth view is softer and a little
  lower in contrast than the nearest one, and keeps no rings. If he takes it,
  the default moves and this ADR becomes Built; if not, the lever can go.
- The 5-bit cells remain, so a very slow gradient can still show steps of
  one cell (8 levels of a channel), much finer than the rings.

## After the owner's flight (checklist 19, 2026-11-13)

His words: "The thermal read smooth setting does look better across the
board (this should be the new default), however the strange banding effect
around the fog spheres on the night scene maps is still present, just
different now, so I wouldn't call that particular detail resolved yet." And
to question 1: "Smooth as enhanced's default. Agreed."

**The banding was the table's cells.** The device keys a pixel to its 5-bit
cell (32 levels a channel) and takes that cell's colour. Under the nearest
read-back that hid behind the rings; under the smooth one it showed. A
night's dark gradients (the cloud sheet, the edges of the night mist's soft
banks, his "fog spheres") span only a few cells, so they came out as flat
steps. Cropped at full resolution from bet2's cockpit still, it is
posterisation (`<lane-scratch>nswers\mist-crop-bet2-Cockpit.png`),
with and without the mist alike. Recreated offline, blending the eight cells
round each colour by where it falls among their centres removes the steps
(`mist-trilinear-offline.png`).

**Built:**

- **Read between the cells.** The smoothed table marks itself with a clear
  alpha (`composed_smooth`). The tail's `fs_remap` and the glass's
  `remapped` then read it with `between_cells`: eight lookups blended
  trilinearly. A nearest table, alpha 255, is read as before, one cell.
  Both shaders validate under naga with no device
  (`the_read_back_shaders_validate`).
- **Smooth is Enhanced's default.** `thermal_glass::set_career` takes
  whether the flight's look is Classic's: smooth unless it is.
  `MERCS_THERMAL_READ=smooth|nearest` decides either way
  (`the_read_backs_lever_names_either_way`). The client says which at the
  mission's start.

