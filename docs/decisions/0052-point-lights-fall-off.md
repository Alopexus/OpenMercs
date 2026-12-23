# ADR 0052: Point lights fall off with distance under Enhanced

- Status: **Accepted and built**, 2026-10-12. The decision is the owner's:
  he asked for it in the wave 4 review (Q8) and chose it after flying both
  laws in the headset the same day. It is a presentation departure under
  [ADR 0019](0019-the-ruleset-switch.md), and Classic keeps the original.

## Context

A missile, a shot that carries a light and an effect such as an explosion
each register a point light: a position, a colour and a radius, 20,000
units (200 m) for an effect (`mercs_sim::effects::EFFECT_LIGHT_RADIUS`).
**The original lights by a box**: its dynamic pass (16-bit `mercsw.dll`,
`0x1002EC0A`, loops `0x1002F1C9` and `0x1002F359`) adds a light's colour,
by the cosine to the light, to every face whose test point lies inside the
light's box (its centre `±` the radius), at full, with no falloff
(`raster::PointLight::term`; ADR 0045's N04 for the mesh gate).

On the original's small models that reads as a flash on what is near. On
the remade world it does not: a 216,000-triangle canyon wall or the raised
ground is one mesh, so one impact lit a 400 m box of wall, or the whole
relief floor, at full strength. The owner saw it as "geometric shading" on
`sig2scn1`'s slopes and as a yellow flood across the ground under missiles.

The owner's answer to Q8 (accept the whole-wall flash, or an Enhanced
distance falloff?): "Lets opt for an enhanced departure on this, a distance
falloff on point lights makes more sense here." After flying the box (case
M) and the falloff (case F) of `falloff-lights.exe` on 2026-10-12: "I
preferred the falloff result, certainly. Lets make that the enhanced
default."

## Decision

**Under Enhanced a point light weighs `(1 - (d / r)²)²` at distance `d`
from it**, one at the light, zero at its radius `r` and beyond, smooth at
both ends (`raster::falloff_weight`). The colour, the cosine and the radius
are the original's; only the box's full-strength reach is replaced. Classic
keeps the box.

Where a light is evaluated, the same law everywhere (built in `e9dad278`):
the CPU stage's per-face term; the GPU world's per-face, per-fragment and
gated paths, at the fragment; the remade Mechs; the cockpit interior; and
the relief ground, which under the falloff takes the lights by the pixel
rather than as one share for the whole floor. A light's radius is packed
negative for the falloff (`PointLight::packed_radius`), so the remade's and
the interior's shaders read either law from one float. The world's shader
is built with one law's lines only (`hardware::world::select_law`): as two
branches in one shader its row cost 1.4 ms more with no light lit.

## Consequences

- `Presentation::light_law` (`LightLaw::Box` for Classic, `Falloff` for
  Enhanced), a checkbox in the options page's Presentation group, and
  `MERCS_LIGHT_FALLOFF=off` or `on` over it for a flight. The flight's law
  is set when its mission is built (`hardware::world::set_career_law`); the
  lights' packing and the world's shader, built with each mission's world,
  both read it (`light_falloff`), and the world upload's log line names
  the law drawn.
- The career save's `RULE` chunk is version 15; an older chunk loads in its
  preset's column. The standard run's recordings predate it and are Custom
  (the remade Mechs), so they take the falloff, as they take the faces' fan;
  its Classic presets set `MERCS_LIGHT_FALLOFF=off` (`gpu_passes.PRESETS`,
  the review launcher's Classic case), and the dressing's `classic_look`
  sets the law aside with the fan.
- Presentation only: no light reaches the simulation, a replay's
  checkpoints or a save's play.
- **Cost.** With the law chosen in the shader's text the world row cost the
  same either way (2.45 ms, alternated builds on the stand-in, 2026-10-12).
  In the owner's flights the GPU's busy time was 5.99 / 6.90 / 7.54 ms (p50
  / p95 / p99) under the falloff against 6.11 / 7.78 / 8.73 under the box,
  different fights, so not a saving either
  ([owner-flight-2026-10-11.md](../perf/owner-flight-2026-10-11.md)).
- **What it allows.** A light now reaches nothing past its radius, so a
  draw whose mesh lies wholly outside the sphere can be left out of the
  light's work on the CPU and the GPU; that cull is built separately.
- Tests: `a_falling_light_weighs_by_distance_and_ends_at_its_radius`
  (`mercs-render`), the world shader's laws carrying only their own lines,
  `the_light_law_loads_from_its_own_version` (`mercs-campaign`), and
  `the_light_law_is_the_career_s_and_the_lever_overrides_it`
  (`mercs-client`; since 2026-12-08 a row of
  `each_look_is_the_career_s_and_its_lever_overrides_it`).

## Amended 2026-12-23: trees and plants beside a blast

The ground holds its light at full; the dressing (trees, plants, cars, street furniture) added every flash to the last
without an end, so at night a tree beside a blast took several times its own colour and burnt to flat yellow and white (the
action shots of that day; the owner: "I do agree with the faults"). Up to full nothing changes. Past it the light now eases
off toward 1.8, its colour kept (`instanced.wgsl`, `shouldered`). Every light still weighs what it did.
