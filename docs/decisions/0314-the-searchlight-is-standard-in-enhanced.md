# ADR 0314: The searchlight is standard in Enhanced: it lights the foliage and the ground, its lamp shows on the Mech, and it needs no variable

- Status: **built** (2026-12-21). Enhanced only, a local presentation switch: no change to play, protocol (31),
  ruleset (146), save, design-file or recording format. Classic never has it.
- Related: `crates/mercs-client/src/searchlight.rs`, `hardware/shadow_map.rs` (`searchlight_compiled`),
  `hardware/shadow_receive.wgsl` (`searchlight`), `hardware/foliage.wgsl`, `hardware/terrain_ground.wgsl`,
  `keyboard_mouse.rs` (the *Searchlight* row), `flight_touch.rs` (the OPTICS hold), `mercs_render::halo`,
  ADR 0261 (lights on the remade Mechs).

## Context

A torso-mounted searchlight was a local preview behind `MERCS_SEARCHLIGHT`: its term was in the world's shaders
only with the variable set, its key one of `/`, `,` or `.` by the variable's word, and nothing set the variable on
any platform, so every shipped build's key, pad action and the touch overlay's OPTICS hold answered
"unavailable". The beam leaves the cockpit's eye along the torso (not the glance), lights what stands in a cone of
about 10 degrees (full) to 18 degrees (gone) out to 60 m, falling off with the square of the share of its reach,
and borrows the strongest blast's shadow cube, so a wall or a tree in the way shadows what is behind it. Flown
with the variable on 21 December: trees and rocks were lit, the foliage was not, and from outside nothing showed
where the light came from.

## What took the beam, measured

Every fragment that reaches the term was found by painting the term's result white whatever the cone said (a
scratch build, never committed) and comparing frames with and without, on `rog1scn1` at night under the High
level (a self-test plays under no Graphics settings unless `MERCS_QUALITY` gives it one, and then draws the
original's ground images and no dressing). Before this record:

| Drawn thing | Shader | Took the beam |
|---|---|---|
| The dressing's trees, shrubs and rocks (and a low plant drawn into the ground) | `instanced.wgsl` | yes |
| The remade Mechs | `remade.wgsl` | yes |
| The world's faces (buildings, props of the map, archive Mechs) | `world.wgsl` | yes, by the fragment; the ground's sheets excluded |
| The relief ground with a material | `terrain_ground.wgsl` (`with_material`) | yes |
| The relief ground drawing the floor's own image (a grassland's ground at night, under its plants) | `terrain_ground.wgsl` (`shade_enhanced`, no material) | **no** |
| The foliage's grass and small plants | `foliage.wgsl` | **no** |
| The water, the plumes and particles, the craters, the sky | their own | no point light of any kind either |
| The cockpit | `interior.wgsl` | no, as wanted |

What a pilot called "the foliage" at night is the last two rows together: a grassland's plants and the ground
between them, both dark inside a pool that lit the trees and rocks.

## Decision

1. **The plants take the beam** (`foliage.wgsl`, `vs_foliage`): the plants' light is made at the vertex, so the
   term is added there, at the plant's middle (where its key light's shadow is already read), by the ground's
   normal under it (`placed.up`), the normal the plant takes the sun and the moon by. A blade is a thin card in
   every turn; by the ground's normal a plant is as bright in the pool as the ground it stands on, darker toward
   its root as by day, with no pattern by its turn and the same from the seat and from the side. The same cone,
   falloff, shadow (the cube, one comparison set a plant) and fog as every other pass.
2. **The ground's image path takes it too** (`terrain_ground.wgsl`, `shade_enhanced`): added to the light the
   floor's image is lit by, by the face's plane, before the image is lit; the material path keeps its own.
3. **A lamp shows where the beam leaves the Mech**, from outside only: a lens and a soft glow
   (`mercs_render::halo`, the street lamps' and the masts' beacons' lenses: depth-tested, unfogged, into the
   bloom's glow), standing a few centimetres proud of the hull's face where a line from the cockpit's eye along the
   torso leaves the body: the nearest face ahead of the eye, found once a chassis from its triangles at rest (the
   remade package's where the Mech is drawn remade, the archive model's otherwise), and carried with the torso
   (its turn and its tilt) as the beam is. The beam's own geometry is unchanged: it leaves the eye and passes
   through the lamp. Dark while the Mech is shut down or destroyed, while another Mech is watched, and from the
   seat. Not ADR 0261's spots: those are patched into the remade shader only under that record's variable, keyed
   by chassis and picked spot by spot, and draw nothing on an archive Mech; a lens at a point serves both.
4. **Standard in Enhanced**: the term is compiled into the world's receivers unless `MERCS_SEARCHLIGHT=off`
   (the way back to a build without it); an Enhanced flight has the switch, dark until switched; Classic never.
   `MERCS_SEARCHLIGHT=lit` starts it lit (for stills and timing).
5. **The key is `Shift+L`**, a default, not a decision: free in the original's `GAMEKEY.MAP` and `INPUTW.MAP`
   (no `SHIFT+l`; its `l` is `INFRARED`, light amplification here) and in this client's table; beside `L`, as
   the touch overlay's OPTICS button holds both. A row *Searchlight* under *Systems and view*, rebindable; a
   profile that had put `Shift+L` to another use keeps it and the searchlight comes unbound there. The pad
   action has no default: every button of both layers is taken.
6. **Where the device has no shadow map** (the Low level, or `MERCS_SHADOWS=off`) there is no cube and no
   receiving shader, so no beam: the switch says so (`SEARCHLIGHT UNAVAILABLE` on the touch overlay) and a key
   press does nothing. Every other level, Android's included, has the map.

## Cost

By the GPU's own timers (`MERCS_SELFTEST_PROFILE=1`), `rog1scn1` at night under the High level with the dressing
on, from the cockpit, 20 s a run, each case twice with the order reversed; the term compiled out
(`MERCS_SEARCHLIGHT=off`, what every build drew before), compiled in and dark (the new default), and lit.
Sum of the rows, mean ms a frame:

| Machine | Size | Off | Dark | Lit |
|---|---|---|---|---|
| GTX 960 | 1920x1080 | 13.251 | 13.450 (+0.199) | 13.508 (+0.257) |
| GTX 960 | 1280x720 | 9.939 | 10.118 (+0.179) | 10.192 (+0.253) |
| RTX 3090 | 1920x1080 | 2.144 | 2.124 | 2.128 (the second round; the first ran 0.3 to 0.6 ms higher in every case, the card settling) |
| RTX 3090 | 1280x720 | 1.764 | 1.771 (+0.007) | 1.776 (+0.012) |

**The term costs something dark**: on the GTX 960 about 0.18 to 0.20 ms a frame at either size, the price every
Enhanced pilot pays there, nearly all of it in the props' row (the trees, rocks and the foliage drawn with them:
5.93 to 6.11 ms at 1080p), the relief ground's row 0.016 ms more. It does not grow with the size, so it is the
plants' vertex stage carrying the term, not their pixels. Lit, the props' row rises another 0.17 ms and the ground's
falls back; the shadow map's row falls by 0.09 ms (the beam's cube stands in for a blast's). A pilot who wants
the 0.2 ms back sets `MERCS_SEARCHLIGHT=off`. A way to take the dark cost away later: two foliage pipelines, the
term in only the one drawn while the beam shines.

## Evidence

- **Light off, the frames before and after**: the build before (no variable, the term compiled out) against this
  one (no variable, compiled in), `rog1scn1` at night and `gra1scn1` by day, from the seat and outside, every
  frame the self-test writes: the end frames identical to the bit in every pairing. The timed stills of
  `rog1scn1` from outside vary from run to run in both builds (the build before twice in four runs gave another
  frame); this build dark reproduced the build before's frames to the bit (two of its four runs of each still),
  and with its term compiled out it varied the same way. `gra1scn1`'s too, on a second run.
- **The control that must differ**: this build lit against dark, `rog1scn1` outside: 11,021 to 59,698 pixels a
  frame.
- **The lamp's place**: the Timber Wolf's 1.64 m ahead of the eye on its remade hull, 1.58 m on the archive's
  (its canopy's nose); seen from the chase camera and from 120 m ahead.
- **Tests**: `searchlight_term_is_compiled_unless_switched_off`, `searchlight_reaches_the_foliage`,
  `searchlight_reaches_the_ground_with_no_material`, `searchlight_lights_a_plant_in_its_cone_and_none_outside`
  (GPU), `searchlight_is_enhanceds_with_no_variable_and_never_classics`,
  `searchlight_shines_only_for_a_live_local_pilot`,
  `searchlight_lamp_shows_from_outside_while_lit_and_not_from_the_seat_or_shut_down`,
  `searchlight_lamp_sits_on_the_nearest_face_ahead_of_the_eye`, `searchlight_is_shift_l_beside_light_amplification`,
  `flight_touch_optics_hold_lights_the_searchlight_with_no_variable`; each failed before the change.
- Not built or timed on Android.
