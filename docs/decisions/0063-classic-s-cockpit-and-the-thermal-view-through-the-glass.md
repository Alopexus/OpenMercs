# ADR 0063: Classic flies the archive's Mechs and cockpit; the thermal view falls through the glass under Enhanced

- Status: **Built**, 2026-10-20, wave 5's B12; unflown. The number is a
  placeholder until integration, as is `RULE` version 41 (D7 holds 40
  beside it; in B12's branch 41 follows 39 directly). Both decisions are the
  owner's: his notes 4 and 3 of stage 7, and his "Agreed, Enhanced only" of
  note 3 in the session after them.
- **Amended by [ADR 0071](0071-enhanced-flies-the-remade-mechs-and-the-thermal-glow-at-1-5.md)**
  (a placeholder; wave 5's B13, the owner's Q13 and Q12 of stage 8):
  Enhanced's column draws the remade Mechs where a chassis has a package,
  so a player without the launcher flies them (*What a player without the
  launcher gets*, below, describes B12's build), and the glow's default is
  1.5 (decision 3 of section 2).

## 1. Classic flies the archive's Mechs and the archive's cockpit

### Context

The owner's note 4 of stage 7: "In classic mode, the classic cockpit should
be default on, not our new enhanced cockpit, and the classic mech models
should also be used in classic mode, not the new enhanced mechs."

**What selects each, read before building:**

- **The Mechs.** `Presentation::mech_models` reads `MechModels::Archive` in
  **both** columns (`mercs-campaign`'s `ruleset.rs`; Enhanced's "until every
  chassis has a remade package", the owner's answer 2 to ADR 0043). A
  flight's mission sets the career's switch from its resolved presentation
  (`remake::set_career_models`, `build_mission`), the shell sets it each
  frame from the career's, and `remake::enabled` reads `MERCS_MECHS=remade`
  or `archive` over it. `remake_mission::Mission::load` draws nothing remade
  where it is off. The Options page's *Mechs drawn as the remade models
  where one exists* row is the career's setting.
- **The cockpit has no setting of its own.** The remade interior is loaded
  only for a player drawn remade whose package carries one
  (`Mission::with_cockpit`: `interior_enabled() && draws(player)`;
  `MERCS_COCKPIT_INTERIOR=off` refuses it), and the cockpit view draws it in
  the archive shell's place only while the device holds it
  (`compose_world_views`, `Client::interior_drawn`); otherwise the archive's
  cockpit shell is drawn. So the cockpit follows the Mech models.
- **What he flew.** The review launcher set `MERCS_MECHS=remade` on every
  flight, Classic's included (`Launch-WorldReview.ps1`), so his Classic
  flights drew the remade Catapult and its interior. The shell's Classic
  preset (`presets::presentation_for`, `Presentation::CLASSIC`) already drew
  the archive's.
- **A restart as the other preset** (X1) kept every lever that departs from
  the launch preset's own column. Both columns are the archive's, so
  `MERCS_MECHS=remade` departed from both and was kept into Classic; and
  `remake::enabled` read the lever over a restarted flight's own ruleset.

### Decision

1. **The launcher's Classic block sets `MERCS_MECHS=archive`**; its
   Enhanced flights keep `remade`. Its Catapult check asks for the package
   only where the Mechs are remade, and otherwise for the archive Catapult's
   own `flying ... (cat00std on catapult)` line. `-Levers @{
   MERCS_MECHS='remade' }` draws the remade under Classic for a comparison.
2. **A restart as Classic flies the archive's Mechs** (`preset_restart`'s
   `restart_ruleset`), whatever drew the remade on the launch's Enhanced side;
   a restart as Enhanced keeps the launch's departure, as before. A
   restarted flight reads its own ruleset's Mech models
   (`remake::set_lever_resolved`), not the lever the launch was flown with.
3. **No `RULE` byte**: the stored columns already say the archive's for
   Classic. The cockpit needs no change: it follows the Mechs.

### What a player without the launcher gets

**The remade Mechs reach Enhanced only through the launcher** (or the
Options row). A player who starts the game, Enhanced or Classic, flies the
archive's Mechs and the archive's cockpit, because Enhanced's column is the
archive's too. Whether Enhanced's column should take the remade Mechs (and
with them the remade cockpit) is the owner's call (B12's questions); it
would be a `RULE` version, since the setting is stored, and it would also
make a restart from a Classic launch into Enhanced draw them.

## 2. The thermal view falls on the world through the glass, under Enhanced

### Context

The owner's note 3 of stage 7: "With thermal optics running, lets only apply
the thermal optics filter to anything visible through the cockpit glass,
not the rest of the cockpit, it can add a slight orange glow (proportionate
to what's visible through the glass) to the cockpit as ambiance, however."
Of Classic: "Agreed, Enhanced only."

**What the thermal view is.** The original's `INFRARED` key (`l`; the
computer's *Light amplification*, `0x100272F7` through `0x1001F733`) fades
the display palette to slot 12 over 181 ticks and holds it
(`PaletteState::set_light_amplification`). The original's display shows
every pixel of its eight-bit picture through that palette. This client
composes in true colour and reads the finished picture back through the
palette on display (the divergences' *Vision modes*, 2026-09-18): **one
full-screen pass over the whole frame**, after the world's passes (the
cockpit's among them) and before the HUD, `compose_tail`'s
`Device::remap` (`tail.wgsl`'s `fs_remap` on the hardware device), desktop
and headset alike. Not a palette swap per face.

### Decision

1. **`Presentation::thermal`** (`Thermal::Whole`, Classic's column;
   `Thermal::Glass`, Enhanced's), `RULE` version 41 (a placeholder). A save or
   recording that predates it takes its look's column, as the rotor does;
   `look_preset` and `classic_look` set it aside. `MERCS_THERMAL=whole|glass`
   over a flight.
2. **Under `Glass`, while the light amplification holds or fades back and
   the remade interior is drawn this frame**, the read-back falls on the
   world alone: `Device::remap_through_glass` (`hardware::thermal_glass`). A
   pixel whose depth lies under the cockpit pass's slice of the range (0.01,
   `COCKPIT_DEPTH_RANGE`) is the cockpit's: the interior's opaque faces write
   that slice and its glass is tested and not written, so what is seen
   through the glass keeps the world's depth. The world's pixels take the
   read-back exactly as `fs_remap` does.
3. **The interior glows in proportion to what the glass shows**: each
   cockpit pixel takes `colour + glow * mean * (0.25 + colour)`, where `mean`
   is the recoloured world's mean colour over a 64 by 36 grid of the whole
   frame, the cockpit's samples counting as black, so the glass's share of
   the view weighs it and the glow is the thermal palette's own orange. It is
   measured on the GPU in the same frame (one compute dispatch of one
   workgroup) and nothing is read back to the CPU. `MERCS_THERMAL_GLOW`
   (default 0.6, 0 to 4) sets the strength; two strengths were rendered.
   **1.5 since B13** (ADR 0071), the strength the owner chose in the
   headset (his Q12 of stage 8).
4. **Everything else is as before**: a palette flash with the view off (an
   impact's, the nuke's) and every frame with no remade interior (the chase
   view, the archive's cockpit, Classic) read back the whole picture; the
   software device does too (`Device::remap_through_glass`'s default). The
   HUD draws after it, as before.

## Consequences

- Classic's flights from the launcher, the shell and a restart draw the
  archive's Mechs and cockpit; Enhanced's from the launcher are unchanged.
- The hardware device's depth buffer gains `TEXTURE_BINDING` usage, which
  the read-back through the glass samples.
- A frame through the glass costs one compute dispatch (1 workgroup, 2,304
  samples) and one full-screen pass, where the whole picture's read-back is
  one full-screen pass.
- A world fragment within about 1% of the world's near plane (100 to 101
  units from the eye) has a depth under the cockpit's slice and is treated
  as the cockpit's; the player's own remade body is drawn past the near
  plane, so at most a sliver.
- `MERCS_THERMAL_AT=<tick>` presses the key once at a tick (a test hook,
  for frame sequences).

## Related

[ADR 0019](0019-the-ruleset-switch.md) (the presentation group, version
41), [ADR 0043](0043-remade-mechs.md), [ADR
0044](0044-the-pilot-sits-inside-the-remade-mech.md), [ADR
0031](0031-the-mission-menu.md) (the restart), the divergences' *Vision
modes*.
