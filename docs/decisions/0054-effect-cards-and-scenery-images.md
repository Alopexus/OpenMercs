# ADR 0054: Classic draws the smoke and fire cards as the 8-bit build binds them; both presets draw the road line and the billboard

- Status: **Proposed, built**, 2026-10-13, unflown. Numbered at
  integration, with the `RULE` version it adds, 19 (F5's sight line took 18).
- The decisions are the owner's, given 2026-10-12
  (design review notes, Q2). The
  rule they draw on is recovered, in both Titanium builds, and the data from
  the 8-bit build's own archive.
- Wave 5, task E5. The account, with the census, is
  [`docs/world-assets/effect-cards.md`](../world-assets/effect-cards.md).
  It amends N02's first correction ([ADR 0049](0049-world-assets-remade.md),
  *N02*) for 19 faces.

## Context

N02 (wave 4) left out every textured world face whose registry identifier
nothing binds, because Titanium's 16-bit build submits nothing for one: 19
faces in 14 mission scenes, among them the two flat sheets over `sig2scn1`'s
cooling towers. It reported "both builds draw nothing"; that read the 8-bit
build's code against the 16-bit archive. The 8-bit build reads its own
archive (`Install/8bit/MW2.PRJ`), whose map libraries bind two blocks the
16-bit archive's leave out:

- **the effect cards, `0x196..0x1B8`**: looping fire and smoke frame sets,
  five aliases each at their own periods, one-to-one with the archive's 30
  cards `FIR0_0..FIR2_4` and `SMO0_0..SMO2_4`, four of them placed (the
  sig2 towers' smoke columns, the crashing aircraft's smoke in
  `lut2scn1`/`lut5scn1`, the fire in `mcc1scn1` and `lut4scn1`);
- **the scenery, `0x1E5..0x1EE` and `0x1F2`**: the road line `TL1LINEB`
  (8 scenes), the road `TL1ROADI` (2) and the billboard `S_1BILLB`
  (`sol1scn1`, a 32-frame animation).

The binding code is the same in both builds: the `BMID` binder, whose one
caller is the world loader, run once at load, and the per-update pass
`0x10001C74` that steps every bound identifier.

The owner, on the cards: "For enhanced mode I would like to actually
recreate these with modern smoke and fire effects if possible (volumetrics,
lighting, etc) ... For classic mode the smoke plumes and fire cards should
be displayed as we've now recovered them", then "particle plume* is
actually the correct way to go ... for enhanced." On the rest: "Yes, we
should restore the road line and the billboard."

## Decision

1. **Classic draws the effect cards as the 8-bit build binds them.** Each
   identifier of the card block that a mission's own closure leaves
   unbound is bound to its frame set, period and mode as the 8-bit map
   library in that closure binds it, from a table generated from the 8-bit
   archive by a committed tool
   (`mercs-tool restored-image-table`, `mercs_app::restored_images::table`),
   and animated by the registry's frame clock at the authored period in
   mission ticks. The frames come from the 16-bit archive the client loads,
   by name (hi-colour 64×64 there); a card texelled over its whole 8-bit
   frame is mapped onto the whole 16-bit frame, as Titanium's artists
   re-authored the fire cards. Back faces are culled, as both builds'
   emitters cull every model face before the class dispatch.
2. **Enhanced leaves them out** until the Enhanced effects stream
   recreates them as lit particle plumes. `Presentation::effect_cards`:
   `Recovered` in the Classic column, `Omitted` in Enhanced's, a checkbox in
   the Options page's Picture group, `RULE` version 19 (an older chunk takes
   its preset's column), `MERCS_WORLD_EFFECT_CARDS=recovered|off` over it
   for a flight. Presentation only: nothing simulated reads a drawn image.
3. **Both presets draw the road line, the road and the billboard** the same
   way, a correction: their images are palette (class A) images in both
   archives, decoded through the scene's palette (`PALG` slot 0, the base
   the day clock holds from its first stage) with index 255 clear, as the
   8-bit build's span loop keys it. `MERCS_WORLD_UNBOUND=omit` leaves them
   out as Titanium does (the control).

## Consequences

- `mercs_app::world_repairs::AssembleOptions` gains `effect_cards` (off by
  default, the Enhanced column) and `scenery_images` (on);
  `AssembleOptions::AUTHORED`, Titanium's world, has both off. The world
  built by `world::assemble` (the soak, the fights) draws the scenery and
  no cards; nothing it simulates changes (the archive test asserts it).
- Restored images are appended after every image the world had, so no
  existing image index moves; a mission with nothing to restore loads the
  same images. Restored animated faces are drawn by the stage, not held by
  the resident world, which holds one image a face (`ResidentWorld::of`).
- The restored identifiers join the mission's registry
  (`MissionWorld::registry`), so the effects' clock advances them.
  `MissionWorld::restored` lists them for the draw and the load log.
- A recording or career saved before version 19 takes its preset's column.
  The standard run's recordings are Custom and take Enhanced's (omitted);
  `dressing::classic_look` sets the cards aside with the fan and the light
  law.
- **Not done**: the fire cards' `mecfire1` sound (a type-4 task, which this
  client did not run; played since S8, [ADR 0055](0055-the-sound-tasks.md));
  an actor's or an effect's face on one of these
  identifiers binds through the closure's own registry and is not restored
  (not censused).
- Tests: `mercs-app` `restored_images` (unit), the archive suite
  `restored_images::` (the table regenerated from the 8-bit archive, the
  sig2 cards, the lut2 path, the census), `mercs-campaign`
  `the_effect_cards_load_from_their_own_version`, `mercs-client`
  `world_repair` (the levers).

## Amendment (wave 5, stage 2, K6, 2026-10-14): the cards face the viewer; Classic's fire and billboard glow

Proposed and built 2026-10-14, unflown. The owner, on Q11 and Q12 after
flying the cards: "the cards don't rotate to face the player currently, I
feel that they should (like other cards do)" and "Fire cards are also not
turning to face the player, they should. Lets fix that." Q12's
recommendation, the fire and the billboard at full colour as the 8-bit
display showed them, was not objected to.

4. **Every restored smoke and fire card turns to face the eye**, a
   correction of what both builds draw (decision 1 kept them as fixed faces,
   culled from behind). Each frame, after any path has carried it, the
   card's corners turn about the vertical through their centre so that its
   drawn side faces the eye's bearing (`restored_images::facing`, from
   `Client::world_seen`): its base stays where it is and level, its
   texels, frames and periods are its own, and the rotation's determinant is
   one, so it is never mirrored and the back-face cull keeps it from every
   side and from above; straight overhead it is edge-on and covers nothing.
   **Cylindrical, not a full billboard**: a card is a column standing on a
   source (a tower's top, the ground, a crashing aircraft's path), and a
   vertical axis keeps it upright on its source from every side; turned
   about its base towards an eye above, a column would lean its top off its
   source towards the eye. The cards the owner means by "other cards" are
   the class-3 sprite tags (the small fires, smoke and explosions), squares
   drawn facing the screen by construction, and under Enhanced the death
   explosion's card, a full billboard about its origin
   ([0039](0039-the-death-explosion-faces-the-camera.md)); seen level, the
   turn here is that card's. Wherever the cards are drawn: Classic, and
   `MERCS_WORLD_EFFECT_CARDS=recovered` under Enhanced; both world
   renderers, where the stage draws the animated restored faces, and the
   CPU stage. No lever: a correction.
5. **Under Classic, the fire cards and the billboard are drawn at full
   colour**, whatever the scene's light or the point lights, as the 8-bit
   build shows them (the stage's `full_colour`, filled by
   `world_repair::full_colour` from `restored_images::glows`: the fire
   cards' fifteen identifiers `0x196..=0x1A4` and the billboard's `0x1F2`).
   Read for this amendment: the 8-bit build's textured submitter
   (`0x10001090`) loads the light table its world names and copies the row
   of the face's light level to `0x1007FD48` (`0x10001215` →
   `0x10050DC9`), through which the span loop remaps every texel; the table
   is named by the world loader's `LTBL` arm (`0x100641A1`, into
   `[0x10083220]`), which the maps' `<map>PLT1` libraries carry: `STANDARD`
   on 45, `FOG` on 23 (`lut4scn1` and `mcc1scn1` among them). Both hold
   entries 16 to 47 at their own colour at every level. The 8-bit fire
   frames are painted only in 16 to 30 (`A9FIR4*` 16-30, `A9FIR2*` 16-29,
   `A9FIR8*` 17-29), the billboard's `LRANIM*` in 8, 9, 10 and 47, of which 8
   and 47 are held (84% of its painted texels). The fog still covers them,
   as the 16-bit device fogs every face (the 8-bit `FOG` table holds them
   through its fog too). **The smoke stays lit** (the owner, Q11: "This
   smoke looks ok"), although its 8-bit frames (`A9SMO2*` 80-87, `A9SMO3*`
   88-95, `A9SMO6*` 81-87) are held at every level too: a question for the
   owner. Enhanced lights every face; its plumes are the effects stream's.

Consequences: nothing simulated changes (the turn and the light are drawn
only). Tests: `mercs-app` `restored_images`
(`a_card_turns_about_its_base_to_face_the_eye`,
`only_the_restored_cards_turn_and_only_fire_glows`,
`the_fire_cards_are_the_fire_frame_sets`), `mercs-render` `submit`
(`a_channel_held_at_full_colour_ignores_the_light`).
