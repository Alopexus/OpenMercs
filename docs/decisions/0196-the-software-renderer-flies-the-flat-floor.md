# ADR 0196: The software renderer flies the flat floor, and says it is not Classic

- Status: **Built**, 2026-11-13, from the owner's note on checklist 18. A
  flight under the software renderer resolves the ground relief's rule to
  the flat floor; no `RULE` version (the column and its values exist), no
  wire change, no new crate. A flight under the hardware device, a replay,
  a net game and every archive suite's run resolve as before. Unflown.
- Related: [ADR 0048](0048-ground-relief.md) (the relief, "the software
  rasteriser draws no terrain and keeps the floor");
  [ADR 0015](0015-hardware-rendering.md) (the software rasteriser kept as
  the period option); [ADR 0031](0031-the-mission-menu.md) and
  [ADR 0192](0192-the-settings-rows.md) (the renderer chosen on the title's
  Graphics page for the next start, no switch in a flight);
  [ADR 0019](0019-the-ruleset-switch.md) (one place resolves a flight's
  rules).

## Context

The owner flew checklist 18 and wrote under the renderer's row: "When
running with the software renderer we should also not run the ground
relief, rivers, lakes or cliffs, as they are not shown in the software
renderer. I would also probably look to clarify that the software renderer
is not the same thing as classic mode (in fact, I would almost suggest
having a warning when selecting the software renderer at this point)."

What a flight under the software renderer did, read from the code at
`b79e9198`:

- **The relief is a rule, and the rule stood.** Under Enhanced the relief's
  column is on (`GroundRelief::Detailed`, strength 20). The session
  installs it into the runtime (`mercs-session` `install_world`,
  `mercs-app` `relief_install`): the Mechs stand on it, shots strike it,
  the cliffs (recipe 6) and the river and lakes (recipe 7) come with it,
  water cools a Mech's heat and draws the AI. The remade sheets' collision
  exists only under it (`sheet_collision`).
- **Nothing of it was drawn.** Every terrain draw waits on
  `device.draws_terrain()`, which the software device answers false; it
  draws the archive's flat floor. So a Mech under the software renderer
  climbed hills, waded rivers and stood on cliffs the screen never showed,
  and its feet left the floor drawn under it.
- **And it was built anyway**: the relief's tiles at load (2,134 of them on
  sig2), the river's water, the ground's variety and texturing, the relief
  that drives ahead of the Mech on its thread.
- **The renderer is known before the mission is built**: the Graphics
  page's row, or `MERCS_RENDERER`, is read at the start
  (`hardware::Renderer::from_env`) and applies from the next start, since a
  flight no longer switches it (ADR 0192's amendment).
- **The renderer is not the preset.** Classic is a career's rules and its
  look (the original's floor, HUD, Mechs and fades); the software renderer
  is how a frame is drawn. Enhanced under the software renderer flew
  Enhanced's rules in the archive's picture. The Renderer row said only
  "SOFTWARE is the 1996 rasteriser: it draws the original Mechs and the
  nearest texels only."

## Decision

**A flight under the software renderer flies the original's flat floor.**
`campaign::overrides_from_env`, where the environment's overrides are read
for every local flight (a career's or Enhanced's without one), sets the
relief's rule to `Flat` when the renderer flying is the software one and
`MERCS_RELIEF` names nothing (`software_floor`). The relief, its cliffs,
its river and lakes, the remade sheets' collision and the relief's drawing
work are then never built, as under Classic. The client says so once:
"renderer: the software renderer draws no terrain, so this flight flies
the original's flat floor ...".

- A `MERCS_RELIEF` that names a value still decides (`on` keeps the relief,
  simulated and unseen), as a lever does.
- The flight's rules differ from Enhanced's in that one column, so the log's
  line reads "the flight is Custom", as any lever's change does. A
  recording keeps the flat floor and replays it under either renderer.
- A net game is untouched: it flies the match's rules, and the server
  simulates the relief (`net_play`, ADR 0114).
- **Not covered: the fallback.** When the hardware device refuses at the
  window, the software rasteriser takes over after the mission was built,
  so that flight keeps the relief undrawn, as before. The fallback's own
  line on the message bar says the renderer changed.
- Classic needed nothing: its floor was flat already.

**The Renderer row says it is not Classic, and warns while it is chosen.**
Its explanation reads: "HARDWARE is the graphics card. SOFTWARE is the 1996
rasteriser: the original's Mechs and nearest texels, none of the remade
world, and the flat floor under a flight. It is not Classic, which is a
career's rules and look." While SOFTWARE is the row's choice an amber line
stands under it, as the field of view's hint does under its row: "SOFTWARE
is not Classic. It draws the original's picture with none of the remade
world: no ground relief, rivers, lakes or cliffs, no remade textures,
trees, props or shadows, and a flight walks the original's flat floor. A
career's Classic or Enhanced is chosen with the career."

## Checked

- `the_software_renderer_flies_the_flat_floor`: under the software
  renderer Enhanced resolves no relief and Classic none as before;
  `MERCS_RELIEF=on` keeps it; the hardware device changes nothing. The
  relief lever's own test passes unchanged.
- The settings rows' tests (every explanation under 260 characters and
  ending with a full stop).
- sig2scn1 under Enhanced, self-tested with `MERCS_RENDERER=software` by
  the `8e8b77b9` flight build and by this branch's dev build
  (`<lane-scratch>nswers\software-floor\`): before, the log built
  the relief (strength 20, 2,134 tiles prepared at load, the relief ahead
  on its thread, the topography) and the Catapult's feet stood under the
  drawn floor; after, it says the flight flies the flat floor, builds none
  of them, and the Catapult stands on the floor drawn
  (`software-floor-sheet.png`).

## Consequences

- A software-renderer flight loads faster and its Mechs walk the floor that
  is drawn. Its AI and heat no longer see water that was never shown.
- What the software renderer still has built for nothing, left as it is
  (the owner asked for the relief): the remade world's packages on the
  twenty scenes that draw them by default, the remade textures, the
  dressing and the plumes, each uploaded to the hardware device that shows
  the software frame. A follow-up could skip those under the same test.
