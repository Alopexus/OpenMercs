# ADR 0156: The world's depth prepass on by default

- Status: **Built**, 2026-11-06, by the fleet's `prepass-on` lane (rounds
  seven and eight). Drawn only: no `RULE` version, nothing the simulation
  reads, no wire change (protocol 22), no new crate.
- Related: the prepass itself is lane city-gpu's (round six, `6079b446`,
  `MERCS_WORLD_PREPASS`, off by default then; `docs/FLEET_REPORT.md`,
  *Round six*); the cockpit's own depth pass (`MERCS_COCKPIT_PREPASS`,
  `hardware/interior.rs`) is the pattern it follows.

## Context

On the GTX 960, replaying the owner's relief flight on bet1scn1, the slow
frames from about 40 s in are the GPU's, the world's faces about 7 ms of
them as the street's buildings come into view. Lane city-gpu drew the
resident world's opaque faces' depth first, with no colour, and then shaded
them against it, so each pixel's nearest face is the only one shaded there
(`hardware/world.rs`, `PREPASS_LEVER`; `hardware.rs`,
`encode_world_depth_first`). On the 960 in the city (36 to 45 s of the
flight) the world's faces went from **7.09 to 6.55 ms**, the GPU's busy
time 26.78 to 26.21 ms, the prepass itself 0.02 ms. The cost there is the
material's shading of about one layer, not overdraw, so the saving is
small, but it is free.

It is exact but for z-fighting edges: with the depth test less-or-equal
the face that wins a pixel is the last of those nearest the eye either
way. The two passes must put every corner at the same depth to the bit, so
the shader's position is `@invariant` while the prepass is on, and that
moves a few edge pixels where two faces fight. city-gpu's three stills at
45 s on the 960 differed in 4 of 6.2 million pixels (one by 36 levels).

It landed off, a question for the owner. His answers:

- 2026-11-05 (round six's questions): "On by default."
- The prepass is gated on the GPU world's **enhanced shader variant**
  (`world.rs`, the upload's `world_variant_enhanced(materials) &&
  prepass_on()`), not on the Enhanced preset. `world_variant_enhanced`
  (`image_look.rs`) is a filter other than nearest and mips, linear light or
  the materials; Classic has sampled with the linear filter since
  2026-10-14 and takes the machine's mips (on by default), so **a Classic
  flight on the GPU device draws through the prepass too**. The lane
  confirmed it with a Classic self-test on bet1scn1 (round seven, release
  build of `80ea3683`): its console says `world prepass: the opaque faces'
  depth drawn first, then shaded against it`. Classic on the 8-bit software
  device never draws `world.rs`. Asked "Enhanced only, or Classic too?",
  2026-11-06 (`FLIGHT_CHECKLIST_7.md`): "Classic too."

## Decision

**The world's depth prepass is on by default, under both presets**,
wherever the GPU world draws its enhanced variant. `MERCS_WORLD_PREPASS=off`
(or `0`) gives the old way: the shader as it was, without `@invariant`,
every face shaded as it comes, no `world_prepass` row on the GPU timer.
Any other word, or none, is on (`world::prepass_from`). The console says
which once, on the world's first upload.

Nothing else changed: the gate, the pipeline and the pass are city-gpu's.
No preset gate was added (Classic too). A world that does not take the
enhanced variant (the nearest filter, or Classic with mips off and no
materials) draws without it, as before.

## What was seen

The release client at the change (`a0ce9152`), on this PC (RTX 3090),
city-gpu's census case: a self-test on bet1scn1 replaying the owner's
relief flight to 45 s (`tools/perf/census960/flights/bet1scn1-relief.flight.json`),
in the launcher's Enhanced environment and with the census's Classic
levers over it (`census960.ps1`, `$classic`). Each preset run with no
lever (the new default) and twice with `MERCS_WORLD_PREPASS=off`; the
three hardware stills (1920x1080) compared in RGB. Recipe and stills:
`<lane-scratch>\prepass-on\stills8.sh`, `r8\`.

| Pair | Cockpit | Cockpit pitched | Chase |
| --- | --- | --- | --- |
| Enhanced, default against `off` | 0 | 2 (one by 36 levels, one by 1) | 0 |
| Enhanced, `off` against `off` (control) | 0 | 0 | 0 |
| Classic, default against `off` | 1 (by 1) | 6 (one by 57, one by 38, four by 1) | 0 |
| Classic, `off` against `off` (control) | 0 | 0 | 0 |

The pixels that move by more than one level sit on the dark edge line
between two of the street's paving faces (Enhanced and Classic both at
x 1027 y 64; Classic also at x 808 y 684): where two faces fight for the
pixel the other one wins. At 1:1 the crops cannot be told apart by eye.
The console says `world prepass: the opaque faces' depth drawn first, then
shaded against it` with no lever in both presets, and `off, every face
shaded as it comes` with `off`. The must-differ pair (the Chase still
against the Cockpit still of one run) differs in 2,069,120 pixels
(Enhanced) and 2,061,985 (Classic), so the comparison reads pixels. The
Enhanced default's stills are the same to the byte as round seven's
`MERCS_WORLD_PREPASS=on` stills at `80ea3683` (`base\on`).

**The archive suites did not move.** Every ignored test of the client
(the archive suite's GPU phase, `archive-one.sh`, release, one thread, the
suite's `--skip`) at `a0ce9152`: 250 passed, 5 failed in 1947 s, the same
counts and the same five by name as round seven's final run
(`r7final2`): `a_mech_behind_a_wall_holds_fire_under_the_line_of_fire_rule`
(cleared on 2026-12-08; ADR 0035 says what stands for it),
`pending_salvage_survives_a_quit_and_relaunch_from_the_autosave`,
`n21_snag_instances_and_triangles`,
`the_composition_matches_the_reference_shader`,
`the_stand_ins_eyes_see_one_remade_sky` (its count unchanged, 4753). A
passing test's console is captured, so 28 tests that draw the GPU world
were then run one a process with `--nocapture` to see which draw through
the prepass: 17 do (the eleven of `world_materials.rs`, among them those
held against the CPU stage's pixels on both renderers;
`the_device_draws_the_world_the_stage_draws`; the two of `shadow_map.rs`;
`two_eyes_drawn_at_once_are_each_eye_drawn_alone`,
`the_world_stays_put_as_the_head_turns`,
`the_stand_ins_eyes_are_each_eye_drawn_alone`), and all 28 pass. The
others draw the plain variant, or no resident world, and never reach the
gate. Logs: `<lane-scratch>\prepass-on\archive8\`, `which8\`.

## Consequences

- A flight build from here draws the city's world faces about 0.5 ms
  quicker on the 960, both presets, and a few z-fighting edge pixels may
  resolve to the other face.
- To compare against the old drawing, fly with
  `-Levers @{ MERCS_WORLD_PREPASS='off' }`.
