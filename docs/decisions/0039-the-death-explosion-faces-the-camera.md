# ADR 0039: The death explosion faces the camera

- Status: **Accepted and built**, 2026-09-23. The decision is the owner's. It
  is an Enhanced departure in the presentation group of
  [ADR 0019](0019-the-ruleset-switch.md), and Classic keeps the original.
- **Amended 2026-11-06 (round nine): Classic takes it too.** See
  [Classic too](#classic-too-2026-11-06) below.
- **Amended 2026-11-07 (round eleven): the self-lit card is reverted.** Both
  presets' turned card is lit as any face is. See
  [The self-lit card reverted](#the-self-lit-card-reverted-2026-11-07) below.

## Context

On the reticle flight the owner saw a Mech's main explosion fail to turn
toward the camera, while the smaller fires around the wreck did turn.

The small fires, and nearly every other explosion, are class-3 sprite tags,
drawn as screen-aligned squares, so they face the camera by construction.
**The death explosion, effect 13, is a single textured class-`0x7000` card**
playing a 32-frame set (identifier 332 or 333, one per slot). Its corners,
relative to the effect's origin, are `(-1532, 1455, 0)`, `(1430, 1455, 0)`,
`(1430, -945, 0)` and `(-1532, -945, 0)`. That is a vertical card about
30 m × 24 m, standing off its origin, and its winding's normal points down
`-Z`. The renderer draws it from that side only: edge-on from the side it
covers nothing, and from behind it is culled.

**The original, as read, draws it fixed too.** The spawner `0x10011EA8` sets
the node's rotation from its caller's angles (`0x1005AACC`). The three
wrappers that call it (`0x10011D40`, `0x10011E0B`, `0x10011E79`) pass zeros,
and the one that passes angles (`0x10011E40`) has no direct caller. The update
`0x1001280E` never rotates a node, the `OBJ` flag word has no such bit, and
the draw arm (`0x100536B5` → `0x10001081`) works on corners already projected.
The owner remembers the explosion facing the camera and chose to build that.
The owner's words: "the design of the effect will suit this just fine".

## Decision

**Under Enhanced, the death explosion's card is a full billboard.** Each
frame, it turns about the effect's origin so that its drawn side faces the
eye. It tilts when seen from above as well as turning about the vertical. It
keeps its authored offset from the origin, so the fireball stays where the
wreck is. Seen level, the card turns about the vertical only, and its height
above the wreck does not change.

The rotation carries one right-handed frame onto another, so its determinant
is one and the animation is never drawn mirrored. The first frame is the
card's: its winding normal and the world's up. The second is the eye's: the
direction to the eye and the world's up. Straight overhead, where there is no
nearest up, the world's `+X` is taken as right.

**The rule is chosen by what the model is, not by effect index.** An
*explosion card* is a model of one polygon face and no sprite tags whose
texture is the slot's own frame set, the one the spawner rewinds. The card is
the explosion itself, not a flicker riding beside one. Over all 108 scenes
that is effect 13's two slots and nothing else. The near miss is the muzzle
flash, effect 23: seven of its models are also one animated card with no tags.
Each of those plays a two-frame identifier of its own (383–389), while its
slot's `XPLO` names another (334), so it is left alone. The handover said
effects 23 and 25 were crossed pairs only. That is true of 25 and of sixteen
of 23's models, but not of the other seven.

## Consequences

- `Presentation::death_card` (`DeathCard::Fixed` for Classic, `FacesCamera`
  for Enhanced), an options-page checkbox, and `MERCS_DEATH_CARD=classic` for
  a flight. When this was built the renderer read only the lever and the
  page only recorded the career's choice, like the rest of the presentation
  group. The career's setting has reached the flight since 2026-09-24; see
  ADR 0019's presentation group.
- The career save's `RULE` chunk is version 6. The byte comes after version
  5's reticle byte, so every version stays an exact prefix of the next, and it
  is read into the presentation group. An older chunk takes Classic's value
  when the rest of its presentation group is Classic's, and Enhanced's
  otherwise.
- `BoundEffects::explosion_cards` marks the slots, and
  `BoundEffects::instance_orientation` returns the instance's own rotation or
  the turned one. The client's `world_seen` passes each view's eye, so the
  radar pane's overhead view sees the card from above as well.
- The card is lit by its normal, as it was when fixed. Seen from overhead it
  catches more of the key light and reads a little brighter than from the
  side. From 2026-11-06 to 2026-11-07 the turned card lit itself in both
  presets; that was reverted. See *Classic too* and *The self-lit card
  reverted* below.
- Presentation only: nothing in the simulation reads it, and the soak
  fingerprint does not move.
- Tests: `an_explosion_card_turns_its_face_to_the_eye_and_classic_keeps_it_fixed`
  in `mercs-app` checks seven eyes, including straight overhead and below.
  The archive suite adds `only_the_death_explosion_draws_an_explosion_card`,
  the census over all scenes, and
  `the_death_explosion_faces_the_camera_from_every_side`. In that render, with
  the back-face test on, the fixed card draws nothing from behind, the side or
  above, and the turned one covers the same 2,105 pixels from every view.

## Classic too (2026-11-06)

The owner, flying Classic in round eight: "Centre explosion card for a mech
explosion in classic mode displays on an arbitrary yaw axis rather than
facing the player's view. Lets fix that."

**What the original does, read again in both builds.** The card is fixed in
the world. In the 16-bit build every spawn of effect 13 (the Mech's death at
`0x1003292E`, a category-`0xB0` object destroyed at `0x100130E1`, a Mech
striking one at `0x10035442`) goes through the wrapper `0x10011E0B`, which
passes zero angles and no struck object, so `0x10011EA8` gives the node the
identity rotation (`0x1005AACC` into `0x10031EC9`). Record 13's `+0x28` is 0,
so the node is never parented to the dying Mech (`0x1005B0A8` needs bit 0 and
a struck object), and the library's `DEATH0_0`/`DEATH0_1` placements are
unparented with no authored rotation. Every corner goes through the node's
world matrix (`0x1005AB44` → `0x10004934`) and then the eye's view matrix,
with a back-face cull that has no bypass. The class-`0x7000` arm
(`0x100536B5`) moves no corner. Nothing in the effect pool's seven functions
reads the camera or writes a rotation. The 8-bit build matches one for one:
the wrapper `0x1000C680` passes zeros into the spawner `0x1000C730`; the
emitter `0x100410F9` culls; the arm `0x1003D4C8` → `0x10001090` moves no
corner. Its own archive's card is the same, vertex for vertex. So the card
always faces the world's `-Z`, whatever the Mech's heading or the eye.
`0x10011E40`, the wrapper that passes angles, and its 8-bit counterpart
`0x1000C6C0` have no callers by all three searches. That is static reading
and was not run, but every link is measured, so confidence is high. The
"arbitrary yaw" the owner saw is the original's fixed `-Z`.

**Decision: Classic takes the turned card as a correction.** It is the
owner's call, as the effect depth was. This ADR's full billboard is reused
unchanged in Classic's column, `Presentation::CLASSIC.death_card =
FacesCamera`. The original's fixed card stays as the control,
`MERCS_DEATH_CARD=classic`, along with the options page's box. Enhanced is
untouched: on the GPU world it draws its own lit-particle explosion in place
of the card (`debris::hides`), and on the CPU world it already turned the card.

**The card is not the look's era.** The death card is now set aside wherever
a look's era is compared, as the corrections of 2026-10-14 are:

- `Presentation::look_preset`, which routes the world's assembly;
- `classic_look` in `mercs-session`;
- `save::read_ruleset_as_stored`'s reading of a career's column;
- `corrected_classic`.

A Classic flight or career with the fixed card therefore keeps Classic's
look, world and columns. `Presentation::CLASSIC_UNCORRECTED` keeps the fixed
card, Classic's card when that column was written. A Classic career saved
before version 22 takes the turned card with the other corrections. **One
saved from version 22 to 93 keeps the fixed card it recorded**, and its
options page shows Custom until the box is ticked. Telling Classic's column
of then from a card the player chose needs a `RULE` version, and this round
gave none. That question is in the fleet's questions file.

The review launcher's Classic block no longer sets `MERCS_DEATH_CARD`.
`MERCS_SELFTEST_DEATH_CARD=<forward>,<bearing>,<distance>,<height>[,<ticks>]`
stages effect 13 for a self-test still from any side and prints the drawn
normal against the direction to the eye. Tests:

- `both_columns_turn_the_death_card_to_the_eye` (`mercs-campaign`);
- `a_classic_career_with_the_fixed_death_card_is_still_classic_s` (the save);
- the Classic look's test in `dressing.rs`.

**The stills (2026-11-06).** Release clients flew the archive Flashman on
`sol5scn1` under Fly-Fleet case C's Classic levers, with
`MERCS_SELFTEST_DEATH_CARD=80,<bearing>,20,1,24`. That puts the card 80 m
down the aim and the eye 20 m off and 1 m over its middle, with the frame set
24 ticks on. Each was taken at bearings 0, 90, 180 and 270.

- *Before* is `ac32dc60` with the staging lever and the old launcher's
  `MERCS_DEATH_CARD=classic`.
- *After* is `b21da333` with the new launcher's levers.
- *The control* is `b21da333` with `MERCS_DEATH_CARD=classic`.

The 1280×720 chase and cockpit frames were diffed in RGB, alpha ignored:

| Bearing | Fixed card's dot with the eye | Before draws | Before against after, chase / cockpit (box) | Before against the control |
| --- | --- | --- | --- | --- |
| 0 | 0.865 | the card 30° off, dark | 61,995 / 61,995 px (419,221)–(794,461) | 0 px |
| 90 | 0.470 | an edge-on strip | 59,404 / 59,484 px (430,208)–(794,467) | 0 px |
| 180 | −0.865 | nothing (culled) | 57,327 / 56,954 px (430,221)–(794,440) | 0 px |
| 270 | −0.470 | nothing (culled) | 58,145 / 58,145 px (430,221)–(794,440) | 0 px |

Every differing pixel lies in one region: the fixed card's silhouette joined
to the turned card's. At 0 there is a second blob of 7 pixels beside the
reticle, inside the same box. The HUD, the ground, the sky and the Mech behind
do not change. In every *after* still the card faces the eye (the printed dot
is 1.0000) and shows its fireball (24 ticks on is the opening flash, about
frame 1 of 32; see the 2026-11-07 stills). It is lit by its normal, so its
shade now follows the eye: cream at 0 and 270, grey at 90 and 180. The card
lit itself for a day after this; see below. The frames are
`before-b*`, `after-b*`, `ctl-b*` and the 1:1 crops `sheets\b*.png` under
`<lane-scratch>\classic-card\`.

The same still without `MERCS_DEATH_CARD` shows the set-aside at work. From
`ac32dc60` (`nolever-b*`) the flight read as Custom and drew Enhanced's world:
its fog, its reach and its lit pieces. From `b21da333` it stays Classic's.

Bearing 270 tripped the self-test's check that a pitched body changes what the
cockpit sees, in all three clients. The review camera draws every view from
its own eye, so the check is now skipped while a still's camera is staged.

**The turned card lights itself (2026-11-06; reverted 2026-11-07).** The owner, seeing the shade
follow the eye: "lets also fix the lighting of classic's explosion card as
well please."

*What the original does.* A class-`0x7000` face takes its shade from the
surface filter (`0x1001AFB0`). The filter replaces the word's mid-nibble with
the level `0x1002F543` computes: the directional term, the face's normal
against the scene's light, plus each dynamic light whose box the mesh
reaches, with the fog subtracted. This is the read in
[the surface word](../formats/poly-surface-word.md), *Where the shade level
comes from*, and in dynamic lighting,
*One-sided in both builds*. It is neither unlit nor emissive. The card is
fixed facing `-Z` (above), so the original shows one shade, the `-Z` face's
under the scene's light, from every side it can be seen from.

*First answer, replaced.* `2109bb14` lit the turned card by that fixed
normal. On `sol5scn1` it came out (30, 28, 30) at every bearing, matching the
fixed card seen from its front to a level, and near black. The owner, looking
at it: "The explosion card should be self-illuminating (it's literally an
explosion) so fully lit or close to it makes sense to me."

*Decision, since reverted: a departure.* The turned card is drawn at full light: the
texture's own colours at the top shade level, from every side, on every map.
`Face::self_lit` is drawn as a `Stage::full_colour` channel is. The scene's
light, the point lights and the damage appearance leave it at full; the fog
still covers it. It is a `bool` where `light_normal` was, so `Face` does not
grow, and the back-face test is unchanged. The client sets it on the card's
faces whenever the card is turned to the eye (`death_card_faces_eye`). That
covers both presets: Enhanced's turned card on the CPU world comes down the
same path and takes the same light. On the GPU world Enhanced draws its own
explosion in place of the card. The fixed card (`MERCS_DEATH_CARD=classic`,
`CLASSIC_UNCORRECTED`) is lit as the original lights it. Test:
`a_self_lit_card_draws_at_full_colour_from_every_side` in `mercs-render`.

*The stills.* These were taken as above, from `fd02a60c` (`after3-b*`, and
`ctl3-b*` with `MERCS_DEATH_CARD=classic`). The card's mean colour is taken
over one silhouette: where `before` and `after` differ at both 180 and 270,
eroded 2 px, 54,767 chase pixels. `after` is the card lit by its own turned
normal, from the first stills.

| Bearing | `after3` against `after`, chase / cockpit | Card's mean, `after` | Card's mean, `after3` | `ctl3` against `before` |
| --- | --- | --- | --- | --- |
| 0 | 56,848 / 56,848 px | (124, 118, 101) | (213, 203, 202) | 0 px |
| 90 | 57,654 / 57,734 px | (92, 87, 89) | (213, 203, 202) | 0 px |
| 180 | 58,147 / 57,774 px | (56, 53, 55) | (213, 203, 202) | 0 px |
| 270 | 55,959 / 55,959 px | (185, 176, 145) | (216, 206, 203) | 0 px |

Every changed pixel is inside the box the card draws in, (430,221)–(794,440).
The few hundred that fall more than 2 px outside the eroded silhouette are the
card's own fringe. The ground, sky, HUD and the Mech behind do not change.
The card is now a little brighter than the cream it showed at 270, and
neutral where that was warm: two 80 × 80 patches of its body give (243, 242,
241) and (244, 243, 242) at every bearing, against (207, 206, 170) and
(208, 207, 171) at 270 before. The warm tint came from the scene's light; the
self-lit card shows the texture's own white and pink.

On a day map, `bet1scn1` at bearing 0 (`day-after3-b0`), the same patches
give (251, 250, 249) and (251, 251, 250): the same card, a little lighter
under that map's paler fog. Its control (`day-ctl3-b0`) draws no card, because
the fixed card is seen from behind there. The 1:1 crops are `sheets3\b*.png`
(`after` | `after3` | the mask) under `<lane-scratch>\classic-card\`.

## The self-lit card reverted (2026-11-07)

The owner, after flying round nine's build (`c34754da`): "It's better, I
think our full-bright lighting on the explosion's centre card is resulting in
some odd illumination of the pixels at the bottom of the explosion card so we
might want to revert that particular change. The explosion itself creates a
lot of light that would also illuminate the card anyway, so I don't think
that will be an issue."

**Decision.** `fd02a60c` is reverted by hand in `de7df440`. `Face::self_lit`
and the stage's branch for it are gone. Both presets' turned card is lit by
its turned normal and the scene's lights, point lights included, as every
face is. `2109bb14`'s `Face::light_normal` is not brought back: the owner
wants the scene's light, not a fixed shade. The facing stays, and
`MERCS_DEATH_CARD=classic` still draws the original's fixed card. Test:
`a_turned_card_is_lit_by_its_own_normal_and_the_scene_s_lights` in
`mercs-render`. It checks that a light on the eye's side of the turned card
brightens it and the same light behind its plane adds nothing.

**What lit the bottom oddly.** The card's 32 frames (images 372–403 on
`sol5scn1`, 64 × 64 texels over the card's 24 m) were read out of the
archive. The effect's origin falls at texel row 38.8, so on flat ground rows
39–63 are under the ground, and the ground cuts every frame at that row. In
every frame, the rows just above the cut (32–38) are the brightest band of
the fireball. In frame 16 they average (233, 210, 150), against
(129, 55, 26) for rows 0–19.

Self-lit, that band was drawn at the texture's own colour with nothing to
darken it. In the mid-blast still below (`50e89e3f`, bearing 0, the hardware
frame), the card's bottom 8 rows read (212, 196, 153), against
(176, 147, 109) for the card as a whole. They end in a one-row step, y 400 to
401, onto ground of (126, 102, 63), and the ground beside them stays unlit.
The card's brightest band, cut flat and standing on dark ground, is the odd
illumination at the bottom. The other suspects fail on the numbers:

- the fog is 0% at that range (the log's fog table);
- the keyed texels are black at alpha 0, and the ones that fringe the
  fireball's bottom are in the buried rows;
- one row separates the card from the ground, so no filter seam or fringe
  lies there.

After the revert, the same rows read (113, 104, 71) with no light near the
card. They scale with the rest of the card and no longer stand out from the
ground beside them.

**The explosion's own light, under Classic.** Effect 13 registers no light
(`LIT_INDICES` is 3, 6, 34 and 35, read at the spawner). What can light the
card is a lit spawn near it:

- the killing shot's impact, if it was a missile (index 3, 253 ticks, 1.4 s),
  a PPC (6, 579 ticks, 3.2 s, the card's whole life), a torpedo or an
  Arrow IV;
- the burning wreck's pops (index 3).

A laser or ballistic kill brings none. Classic's point light is a box with no
falloff, and one-sided by the face's normal. The card is turned to the eye,
so a light on the eye's side of its plane lights it, and a light in or behind
its plane adds nothing. A pop at the wreck's own origin lies 2.55 m under the
card's middle, in its plane, and adds nothing (measured below).

**The stills.** Release clients flew under Classic: Fly-Fleet case C's
environment without `MERCS_DEATH_CARD`, the archive Flashman, `sol5scn1`.
`MERCS_SELFTEST_DEATH_CARD=80,<bearing>,40,1,240` puts the card 80 m down the
aim and the eye 40 m off and 1 m over its middle. The frame set is 240 ticks
on, mid-blast at about frame 16 (24 ticks, as in the stills above, is the
opening flash). The light is a missile impact staged with
`MERCS_SELFTEST_EXPLOSION`:

- *none*: 1 km under the player, out of reach;
- *shot*: 3 m from the card's origin toward the eye and 2 m up, the killing
  missile's hit on the Mech's front as its shooter sees it;
- *pop*: at the card's origin, a burning wreck's pop.

*Before* is `50e89e3f` (self-lit), *after* is `de7df440`. The means are over
the card's silhouette in the hardware frame (36,803 px, eroded 2 px); the
software frame agrees within 2 levels.

| Bearing | Before, no light | After, no light | After, pop | After, shot |
| --- | --- | --- | --- | --- |
| 0 | (176, 147, 109) | (93, 78, 50) | (93, 77, 50) | (174, 144, 68) |
| 90 | (176, 147, 109) | (82, 68, 53) | (82, 68, 52) | (174, 144, 71) |
| 180 | (176, 148, 110) | (52, 44, 35) | (53, 44, 35) | (150, 124, 54) |
| 270 | (180, 150, 111) | (145, 121, 75) | (145, 120, 75) | (178, 147, 92) |

Before against after, about 40,000 pixels change at each bearing. With no
light, 140–610 of them lie more than 4 px outside the silhouette (the card's
own soft edge); with the shot, 0–104 do. The ground, the sky and the HUD do
not change. The self-lit card is the same with or without a light, but for
the few levels the impact's own sprite takes off where it covers the card.

What the stills show:

- **With no lit spawn on the eye's side, the shade swings strongly with the
  bearing again**, from (52, 44, 35) at 180 to (145, 121, 75) at 270, 2.8
  times. The card reads olive-grey under the night's light at 0 and 90 and
  near black at 180. This is the round-nine complaint, and it returns for
  every death that has no lit spawn on the eye's side: a laser or ballistic
  kill, a missile kill's card after its impact's 1.4 s, and a kill seen from
  the far side. A pop at the wreck changes nothing.
- **With the killing shot's light, the card is close to even and close to
  the self-lit look.** Red and green clamp at full at 0, 90 and 270 and reach
  (150, 124) at 180. Blue stays lower (54–92 against 105–111 self-lit),
  because the light's colour is (0.6, 0.6, 0.2), so the card reads yellower.
- The ground under the card reads the same with and without the staged light,
  (126, 102, 63) at bearing 0, in both frames. Why the ground takes nothing
  from a light 2 m over it was not looked into.

**Enhanced.** In Fly-Fleet case E's environment with the relief off, so the
ground does not hide the card:

- On the GPU world, Enhanced's flight renderer, the card is hidden for
  Enhanced's own explosion (`debris::hides`). Before and after are identical,
  0 pixels changed at every bearing. The staged spawn is not a death, so these
  frames show no explosion at all.
- On the CPU world (`MERCS_WORLD_RENDERER=cpu`) the card is drawn and changes
  as Classic's does. With the shot it goes from (213, 182, 134) to
  (213, 182, 87) at 0 and from (185, 154, 113) to (160, 132, 57) at 180, over
  the changed pixels. With no light, after reads (114, 99, 64), (101, 87, 68),
  (57, 47, 37) and (185, 165, 105) at 0, 90, 180 and 270.

The frames are `before-*-b*`, `after-*-b*`, `ctl-none-b*` (the fixed card)
and `enh-*-b*` under `<lane-scratch>\card-lit\`, with the numbers in
`analyze.out` and `analyze_enh.out`. The 1:1 sheets are in `sheets\`:

- `classic-none.png` and `classic-eye.png`: before (top) and after (bottom)
  at 0, 90, 180 and 270;
- `enhanced-cpu.png` and `enhanced-gpu.png`;
- `bottom-before-b0-x3.png` and `bottom-after-b0-x3.png`: the bottom rows at
  three times;
- `frames-sheet.png`: the 32 frames over magenta, with the origin's row
  marked.

How the swing is answered, if it is, is the owner's question. It is in the
fleet's questions file.
