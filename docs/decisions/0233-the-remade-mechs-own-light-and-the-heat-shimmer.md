# ADR 0233: The remade Mechs' own light (the eyes, the overheat glow) and the heat shimmer (Enhanced)

- Status: **Accepted** (2026-12-05, the owner's checklist 3; see the last amendment): the eyes
  off but for **the Atlas's red eye dots**, **the heat glow (0.2, red-orange, the paint's share
  0.1) and the shimmer (0.5 since checklist 6) on by default** in a game played, behind one Options row, *Heat glow
  and shimmer*. Proposed 2026-12-05 (lane `emissive`, branch `fleet/emissive` from `97773ff7`),
  built with every lever off. No `RULE`, no protocol, no save field; nothing in the simulation
  changes (the heat is only read).
- The plan: design notes, section 4, item 2, and the owner's answer
  ("a mild orange glow to the metal sections of a mech when it's overheating (along with a heat
  shimmer) that could also benefit from a mild bloom effect"; Enhanced only); his standing glow
  plan (2026-11-22): "a subtle glow to a Mech's eyes (the glass), for every chassis, not only the
  Atlas", "a Mech's metal elements starting to glow slightly as it approaches critical heat", an
  engine feature for all. Lights placed on Mechs are **not** this ADR: a later procedure with him.
- Builds on ADR 0043 (the remade Mechs' pipeline) and ADR 0230 (bloom in flight, its effects'
  glow).

## Context

The remade Mechs draw in the world's pass by their own pipeline (`hardware/remade.rs`,
`remade.wgsl`): the livery, the mission's light law per pixel, the coated windscreen. Nothing in
them gave light of its own. The bloom (ADR 0230) reads an `Rgba8Unorm` frame of display values and
takes the effects' light from a glow they are drawn again into (`bloom::encode_glow`, the
`EffectGlow::Also` bracket); its `Hardware::feed_bloom_emissive` was left for this lane.

## Decision

**One module**, `hardware/mech_glow.rs` (levers, the shader's patch, the latch, the shimmer), the
shimmer's shader `hardware/heat_shimmer.wgsl`, and the client's reading of the heat in `main.rs`.

**How the eyes are found: one rule, from the data.** A remade package's glass is the archive's
windscreen part, the part whose name ends `WINSH` (`remake::Part::glass`, ADR 0043). All eight
packages in the tree name one (`AT1WINSH`, `CP1WINSH`, `CM1WINSH`, `CR1WINSH`, `IJ1WINSH`,
`KF1WINSH`, `PR1WINSH`, `TW1WINSH`; each chassis's package test holds exactly one), and the device
already marks each of its corners (`remade::GLASS`, the shader's `in.glass`). No chassis lacks it;
no chassis is marked by hand. The Centurion is not in this branch; its package on
`fleet/centurion` names `CT1WINSH`, so the same rule finds its glass when it merges.

**The emissive term** (`mech_glow::patched`, applied to the shader's text only when a lever is
on): `Draw` gains one row (`glow`: x the heat's glow, y the eyes' strength) and the lit colour adds
`mech_glow(...)` in linear light before the fog, so it reads as bright texels without bloom.
- The eyes: the glass gives `EYES_RADIANCE` (0.12) of linear light times `MERCS_MECH_EYES` in the
  coating's own tint (`draw.tint`, the player's choice kept; a clear coating glows its pale cast),
  or one colour for all (`MERCS_MECH_EYES_COLOUR=r,g,b`); a little less at a glancing view. A
  wreck's eyes are dark.
- The overheat glow: `HEAT_COLOUR` (linear 1, 0.32, 0.06, a dull orange) times `HEAT_RADIANCE`
  (0.12) times `MERCS_HEAT_GLOW` times the heat's ramp, on bare metal (the package's metallic map,
  `orm.b`) fully and on painted armour by `MERCS_HEAT_GLOW_PAINT` (0.35); a slow value noise
  crawling up the hull mottles it (0.55 to 1). Never on the glass. The markings (number,
  insignia) glow with the plate under them: they are paint on the metal, and cutting them out
  would leave cold rectangles on a glowing plate.
- The ramp (`mech_glow::heat_ramp`): nothing under `MERCS_HEAT_GLOW_FROM` of the heat scale (0.6
  of 100, the HUD's last threshold), a smoothstep to full at 100. Every remade Mech, the player's
  and the enemies': the client reads each Mech's `heat.current` (`Client::heat_look`, read-only).
- **A wreck latches** (memory `a-wreck-keeps-taking-damage`): `Client::note_heat_deaths`, after
  each simulation step, latches a Mech's heat the step it is first seen destroyed
  (`mech_glow::Latch`); the wreck is drawn with that heat cooling to nothing over 8 s, whatever its
  own heat does after.

**Into the bloom.** Where the bloom feeds its effects' glow (`MERCS_BLOOM` on and
`MERCS_BLOOM_EFFECTS` not off) and a light lever is on, the remade Mechs' draws are bracketed
`EffectGlow::Also`, and `bloom::encode_glow` replays each glowing Mech's `Command::Resident` by a
glow-only pipeline (`fs_glow`: the emissive alone times `GLOW_FEED` 1, added, tested against the
glow's depth and not written): the glass alone (`Held::glass`, the parts' runs) for a Mech that is
not hot, the whole Mech for a hot one, nothing for its sparks. Its cost is in bloom-2's row,
`bloom: effects' glow`. `Hardware::feed_bloom_emissive` is not used: the bloom reads one feed, and
the effects' glow already is one at the scene's depth.

**The heat shimmer** (`MERCS_HEAT_SHIMMER`, the cheapest honest form found): for each hot Mech
(the same ramp times the strength) the client hands the device a haze (`Device::heat_haze`, a new
trait method, a no-op elsewhere): its body's middle about the eye and a reach, from its feet
and its height (the livery's `fit` row, `remake_mission::Draw::height`): 0.6 and 0.75 of it. The device projects it through the view in force, its radii on the screen from the lengths of the view matrix's first two rows, the lens's scales (until 2026-12-19 they were one entry of each, `clip[0]` and `clip[5]`, which carry the view's heading and pitch: the haze was its right size only facing down the world's z, level, narrowed by the cosine of the heading off it, gone facing down its x, and shortened by the cosine of a pitch; `MERCS_SELFTEST_HAZE` stages one from any heading and prints what the shader is given); at the scene's end, before the SMAA
and the bloom (`finish_scene`), it copies the rectangle the hazes cover into the other frame
texture and draws it back over the current one (scissored), each pixel moved by a rising wave
within a soft ellipse, up to 1.2 % of the Mech's height on the screen at strength 1 (held to 8
pixels), only where the scene lies at or behind the haze's front and never on the cockpit's
pixels (depth in its slice), nor reading one. An unmoved pixel is read at its own centre: its own
value. Its GPU row is its own, `heat shimmer`. Not round the player's own Mech from the seat; not
for a view of two side by side (a headset's eyes or `MERCS_VIEWS=2`): there is no per-eye form,
and a shimmer offset in screen pixels would differ between the eyes.

**Enhanced only** (`Client::mech_glow_on`): a lever on, the Enhanced HUD, not Classic's look
(`image_look::classic_images`, which also keeps the shader's text unpatched), not the eight-bit
look. Classic is untouched at any lever.

**Off is today's.** Every lever unset: the remade shader's text is unchanged (the patch is not
applied), no glow pipeline is built, nothing is marked or drawn again, no haze is asked, and the
frame is the base build's (see *Evidence*). The draw's block carries one more row (zeros;
`remade::CONSTANTS` 21 to 22, `DRAW_SIZE` 1872 to 1888 bytes, the same 2048-byte slot), which
the unpatched shader does not read.

**Levers** (beside their reader, `hardware/mech_glow.rs`):
- `MERCS_MECH_EYES=<strength>` (unset, `0`, `off`: none; 0.5, 1, 2 the stills'; held to 4).
- `MERCS_MECH_EYES_COLOUR=<r>,<g>,<b>` (sRGB bytes; unset: each coating's own).
- `MERCS_HEAT_GLOW=<strength>`; `MERCS_HEAT_GLOW_FROM=<share>` (0.6); `MERCS_HEAT_GLOW_PAINT=<share>`
  (0.35).
- `MERCS_HEAT_SHIMMER=<strength>`.
- Self-test only: `MERCS_SELFTEST_MECH_HEAT=<heat>` holds every remade Mech's drawn heat (the
  simulation's untouched), for stills and timing.

## Evidence

**Stills** (`<lane-scratch>\emissive\stills\`, `00-contact-sheet.png` first; runs in
`<lane-scratch>\emissive\runs\<set>-<shot>-<variant>`): the debris review's AI Mech of a remade chassis stood 25 m
ahead facing the seat (`--probe debris-review`, `MERCS_DEBRIS_REVIEW_TARGET=mech`, `_CHASSIS`),
3 s after a small burst on its body; scenes by chassis from `docs/reference-scenes.md` (the
Catapult on gra1scn1, the Atlas on big1scn1, the Kit Fox on dom1scn1, the Commando on bet1scn1,
the Jenner on bet2scn1 by night); the heat held at 95 by `MERCS_SELFTEST_MECH_HEAT`.
- The eyes (set a, `a-1-eyes-crop.png`): found and lit on all four chassis by day and the
  Jenner by night, at 0.5, 1 and 2. A clear coating (every AI's) glows its own pale cast, which by
  day reads as the glass going milky more than as a light; at night as a soft white lamp, and
  with `MERCS_BLOOM=auto` a halo. One colour for all (`b-3-eye-colours.png`,
  `b-4-eye-colours-night.png`): amber and cyan read as lit eyes.
- The overheat glow (set b, `b-1-heat-day.png`, `b-2-heat-night.png`): by day at 0.5 the dark
  metal warms toward tan, at 2 it is plainly orange; by night the Mech stands out orange at 0.5
  (the region's mean red 8 -> 28 -> 37 -> 49 at 0, 0.5, 1, 2); with the bloom's auto at night
  (strength 8) 1 gives a soft orange halo, 2 a strong one. Set a's first radiance (0.35, with a
  feed of 2) was not mild: 0.5 was already full orange and the night's bloom blazed, so the
  radiance is 0.12 and the feed 1.
- The shimmer (`b-shimmer-crop.png`): at 1 and 2 about 112,000 pixels move in the Mech's ellipse
  (rows 232 to 786 of 1080), the edges of its legs and the ground behind wavering by a few
  pixels; a still shows little of what is a motion. Nothing outside the ellipse or on the
  cockpit changes.
- The player's own Mech from the chase camera, everything on (`b-5-chase-own.png`): its metal
  glows. Every other still is from the seat (an AI Mech facing it); from the seat the player's
  own body shows little, and it is never shimmered there.
- **Off is today's**: this build with every lever unset against the base build (`97773ff7`,
  built from a detached worktree): byte-equal in both frames of each shot, by day (gra1scn1), by
  night (bet2scn1), and by night with `MERCS_BLOOM=auto`; and two runs of this build equal each
  other. **Classic at every lever** (`MERCS_MECH_EYES=2`, `MERCS_HEAT_GLOW=2`,
  `MERCS_HEAT_SHIMMER=2`, `MERCS_BLOOM=auto`, heat held at 95) is byte-equal to Classic unset.
- The patched shader (and its welded form) validates under naga (`mech_glow`'s test); the
  shimmer's shader too; the unpatched text holds none of it.

**The GTX 960** (the R2, `tools/perf/census960`, 2 repeats, 20 s; the city: bet1scn1's self-test
walk from the cockpit; the fight: the debris review's staged fight, three Mechs killed 30 m
ahead). GPU rows in ms, mean of the two repeats; `e2` is this branch at `98c446b1`, `base` the
build of `97773ff7`. Results `<lane-scratch>\emissive\r2\20261205-064748-emissive-t2` and
`...-070441-emissive-t3` (`<lane-scratch>\emissive\scripts\table.py`).

| case | build, levers | remade Mechs | bloom: effects' glow | bloom in all | heat shimmer |
| --- | --- | --- | --- | --- | --- |
| city | base, unset | 0.043 | - | - | - |
| city | e2, unset | 0.043 | - | - | - |
| city | e2, `MERCS_MECH_EYES=1` | 0.043 | - | - | - |
| city | e2, heat 95, `MERCS_HEAT_GLOW=1` | 0.044 | - | - | - |
| city | e2, heat 95, `MERCS_HEAT_SHIMMER=1` | 0.043 | - | - | 0.009 |
| city | base, `MERCS_BLOOM=auto` | 0.043 | 0.075 | 0.357 | - |
| city | e2, `MERCS_BLOOM=auto` | 0.043 | 0.074 | 0.355 | - |
| city | e2, all four on (eyes 1, heat glow 1, shimmer 1, bloom auto) | 0.044 | 0.105 | 0.397 | 0.008 |
| fight | base, unset | 0.966 | - | - | - |
| fight | e2, unset | 0.964 | - | - | - |
| fight | e2, `MERCS_MECH_EYES=1` | 0.976 | - | - | - |
| fight | e2, heat 95, `MERCS_HEAT_GLOW=1` | 0.979 | - | - | - |
| fight | e2, heat 95, `MERCS_HEAT_SHIMMER=1` | 0.966 | - | - | 0.096 |
| fight | base, `MERCS_BLOOM=auto` | 0.966 | 0.607 | 0.921 | - |
| fight | e2, `MERCS_BLOOM=auto` | 0.966 | 0.607 | 0.921 | - |
| fight | e2, all four on | 0.980 | 0.617 | 0.959 | 0.096 |

With the levers off the remade Mechs' row is the base build's (0.043 and 0.964 against 0.043 and
0.966: the shader's text is unchanged, so no shape moved). The emissive term costs the remade
pass about 0.012 to 0.015 ms in the fight, nothing measurable in the city; drawing the Mechs'
light again into the bloom's glow 0.03 ms in the city (the player's own body and the far Mechs)
and 0.01 in the fight (a quarter-size glow); the shimmer 0.01 ms with Mechs far off and 0.10 ms
with three Mechs filling the middle of the screen 30 m ahead. Every row repeats within 0.002 ms.
The frames' sums move by run-to-run noise (±0.4 ms between repeats of the same case).

## For the owner to pick

- Whether each is on, and its strength: the eyes (0.5, 1, 2), the heat glow (0.5, 1, 2), the
  shimmer (1, 2), alone and with `MERCS_BLOOM=auto`.
- The eyes' colour: each coating's own (the default: every AI wears clear, a pale glow that by
  day reads as milky glass) or one colour for all (`MERCS_MECH_EYES_COLOUR`; amber and cyan
  shot).
- Where the heat glow starts (`MERCS_HEAT_GLOW_FROM`, 0.6 of 100) and how much painted armour
  glows against bare metal (`MERCS_HEAT_GLOW_PAINT`, 0.35).
- The constants not on a lever, taken here: the glow's orange (linear 1, 0.32, 0.06), the eyes'
  0.12 and the heat's 0.12 of linear light at strength 1, the feed of 1 into the bloom's glow, a
  wreck cooling over 8 s, the shimmer's 1.2 % of the Mech's screen height (at most 8 pixels).

## Not done

- No default: every lever is the owner's.
- No lights on Mechs (his later procedure), no vehicles (not remade).
- The archive's Mechs (no package) neither glow nor shimmer.
- The glow fed to the bloom is not fogged (the frame's term is).
- VR: the eyes and the heat glow draw in a headset (they are the shader's); the shimmer does not.
- The phone is not timed.

## Amendment: the owner's looks (2026-12-05, checklist 3)

The owner flew `p25-3-75cf3e4e` and answered:
- the eyes: "Not a fan of the glowing glass on the mechs, leave it out. The only exception to
  this should be the glowing red dots at the centre of each eye on the Atlas"; asked what the dots
  were (the remade Atlas's eye panes carry none), "New red point lights";
- the heat: "I tuned this a bit and liked the result with `MERCS_HEAT_GLOW='0.2'`,
  `MERCS_HEAT_SHIMMER='0.3'`, `MERCS_BLOOM='auto'`, `MERCS_HEAT_GLOW_PAINT='0.1'`" and "The glow
  should be more of a red with a hint of orange than an amber"; one Options row for both.

What changed:
- **The eyes stay off** (`MERCS_MECH_EYES` unset is none, as built).
- **The Atlas's eye dots** (`MERCS_ATLAS_EYES=<strength>`, `MERCS_ATLAS_EYE_SIZE=<share>`,
  `MERCS_ATLAS_EYE_COLOUR=<r>,<g>,<b>`; `mech_glow::EYE_DOTS` names the chassis, the Atlas
  alone): a small red light at the middle of each of its two eye panes. The panes are found from
  the glass (`AT1WINSH`: two mirrored pieces of 452 corners each, either side of the middle in
  `x`); each pane's middle is its triangles' area-weighted centroid in the device's vertex space
  (`mech_glow::eye_dots_of`, `remake_mission::eye_dots`), handed to the patched shader as
  constants with the upload (`remade::Upload::eye_dots`). A glass fragment within the radius
  (0.12 of the smaller pane width) of either middle glows `EYE_DOT_COLOUR` (sRGB 255, 24, 16) at
  `EYE_DOT_RADIANCE` (2 linear, over the frame's white) times the strength in the glow row's `z`,
  with a soft edge; replayed into the bloom's glow as the eyes are. On (1) in any game played
  (no Options row), none in a run under no settings unless its lever asks; dark on a wreck.
- **The heat glow's colour**: sRGB 255, 72, 24 (`HEAT_COLOUR`, a red with a hint of orange; the
  lane's linear 1, 0.32, 0.06 was sRGB 255, 154, 69), `MERCS_HEAT_GLOW_COLOUR` over it.
- **The paint's share**: 0.1 (`DEFAULT_PAINT`; 0.35 before).
- **The Options row *Heat glow and shimmer*** (`graphics.json`'s `heat_glow`, DISPLAY, from the
  next flight, greyed under Classic's look): on by default, and a file from before the row takes
  it on. ON with the levers unset is the glow at 0.2 (`DEFAULT_HEAT`) and the shimmer at 0.3
  (`DEFAULT_SHIMMER`); `MERCS_HEAT_GLOW` and `MERCS_HEAT_SHIMMER` each win for their own, `off`
  included. A run under no settings draws neither unless asked.
- **Settled per flight** (`mech_glow::settle`, from `build_mission`): the remade Mechs' shader is
  patched (or not) as they are uploaded.

**Checklist 4** (the owner, 2026-12-05): the heat glow's red "255,72,24 is good"; the Atlas's dots
"a little bit closer together", their size 0.12 "the right size": `MERCS_ATLAS_EYE_INSET`
(a share of the way from each pane's middle to the middle between the two, then put back on its
pane at the nearest point, since the panes are slanted and a point slid across one leaves the
glass); from the stills of 0 to 0.4 (`<lane-scratch>\looks\stillstlas-dots-inset.png`):
"perhaps inset0.3 and lower them just a little bit as well": `DEFAULT_EYE_DOT_INSET` 0.3 and
`MERCS_ATLAS_EYE_DROP` (`DEFAULT_EYE_DOT_DROP` 0.08 of the pane's height, before the same
projection). Bloom and the heat glow on by default on the phone too, its timing owed.

**Checklist 5** (the owner, 2026-12-06): the Atlas's eyes "looking pretty good, however I've
decided that we should make them a bit more like I had originally designed", his design
`<pictures>\Guess_Who2.png`: two thin red slits, not dots. Measured from
it (461 by 465): each slit 52 pixels long and about 6 thick in a socket about 127 wide, its middle
line falling about 5.5 pixels toward the nose, both ends cut on one lean (the top edge about 10
pixels outward of the bottom over 8 of height), a soft red round it fading over about 15 pixels.
Built as `MERCS_ATLAS_EYE_SHAPE` (`slit` by default; `dot` checklist 5's dots):
- each pane's own axes from its glass (`mech_glow::pane_axes`: the area-weighted normal, the vertex
  space's up laid onto the pane, across it toward the other pane) and its width and height along
  them (`EyeDots::across`, `up`, `extents`);
- the slit centred where the dot was (the inset and drop kept), its line tipped
  `MERCS_ATLAS_EYE_SLANT` degrees down toward the nose (`DEFAULT_SLIT_SLANT` 20, the owner's pick from the
  stills of 6 to 30, `<lane-scratch>\looks\stillstlas-slits.png` and `atlas-slants.png`:
  "slant 15 is closer to what we want", then "Go with 20 as the default"; the design's 6 face
  on, but from a cockpit below the head the panes, wrapping back, tip a level line up toward the
  nose; slant 6 read -1.4 degrees on the review's still from 25 m, 20 reads about 19 there), its length
  `MERCS_ATLAS_EYE_LENGTH` of the pane's width (`DEFAULT_SLIT_LENGTH` 0.41, the design's 52 of
  127), its thickness `MERCS_ATLAS_EYE_THICKNESS` of the pane's height (`DEFAULT_SLIT_THICKNESS` 0.08: the design's
  8 to 1 on the Atlas's 118.7 by 75.8 panes),
  its ends leaning `SLIT_SHEAR` (1.2 of its thickness) outward at the top;
- a halo on the glass round it, `MERCS_ATLAS_EYE_HALO` of the slit's light at its edge
  (`DEFAULT_SLIT_HALO` 0.1; 0.2 turned the whole pane purple), falling by e over `SLIT_HALO_FALL` (2) half thicknesses.
The colour, strength and the dark on a wreck as the dots'. The shimmer's default 0.6
(`DEFAULT_SHIMMER`; "it ramps up to its greatest intensity at a heat level of 100", as
`heat_ramp` already did: from 60 to full at 100).

**Checklist 6** (the owner, 2026-12-06, flight build `p25-8-8080eb1f`): the slits "Looking great
now" and "They're great now"; the shimmer "Looking good. Maybe drop it back to 0.5", then "0.5 is
good": `DEFAULT_SHIMMER` 0.5. Its cost on the GTX 960 and on Android is still to be timed (his
word: "Still want to check how heavily it hits the frame time on the 960 and Android"). He floated
a dark glass for the Atlas by default to match the slits ("We might want to"); built after,
below.

**The Atlas's dark glass** (the owner, 2026-12-06: "Yes, build the dark glass that way with
stills", then "Go with 0.05 and keep the halo at 0.1"): a coating's tint alone cannot darken the
glass, since a coating is given back its brightness against the clear one's (his note of
2026-09-26; `smoke` differed from `clear` by at most 4 levels on the stills). So a coating takes
a `shade` in `assets/remake/visors.json` (0 to 1, 1 where unset), the reflection kept at that share
after the give-back (`remade.wgsl`'s `draw.tint.w`, the livery row's spare channel, 1 for every
other coating, so their pixels are unchanged): **`dark`**, smoke's tint at shade **0.05**. And the
file names a chassis's own default coating (`chassis`, by package name): **the Atlas's `dark`**,
worn by every Atlas with no choice, the AI's, the market's and the player's alike (a choice in the
MechLab, `clear` included, is kept: "no choice" stays `None` until the chassis is known,
`remake::default_visor_for`). Levers: `MERCS_ATLAS_GLASS=<coating>` (`clear` the look before) and
`MERCS_GLASS_DARK_SHADE=<share>`. Stills `<lane-scratch>\looks\stills\atlas-glass.png` and
`atlas-glass-darker.png` (shades 0.5 to 0.05; at 0.25 and 0.12 the slits' halo washed the pane
purple). The halo kept at 0.1.
