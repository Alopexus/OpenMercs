# Classic's column, setting by setting

Wave 5, stage 2, task K6, 2026-10-14. For the owner to tick which of
Classic's remaining differences from Enhanced it should take next. **Nothing
in this table was changed by K6**; the three corrections Classic took on
2026-10-14 are listed after it.

Every row is a setting of [ADR 0019](../decisions/0019-the-ruleset-switch.md)
whose Classic column differs from Enhanced's, as `Rules::CLASSIC` and
`Presentation::CLASSIC` (`crates/mercs-campaign/src/ruleset.rs`) hold them
at this task's head. *Kind* says whether Classic's is

- **a rule of the game**: how the original plays, what its designers chose
  (a balance, a control, a display); or
- **an artefact**: something the original does that reads as a fault or a
  limit of its time, kept in Classic on purpose because the original has it.

The levers are the flight's override for each (`MERCS_...`); the Options
page has a row for each but the eight-bit look.

## The rules

| Setting | Classic (the original's) | Enhanced | Kind | Lever | Take it? |
| --- | --- | --- | --- | --- | --- |
| Armour and structure | as authored | doubled | rule: the original's balance (Enhanced's doubling answers its own hit repairs; [0014](../decisions/0014-durability-scale.md)) | `MERCS_DURABILITY=1` | |
| A leg emptied of structure | the per-hit survival draw | holds once, then goes | rule ([0013](../decisions/0013-leg-loss-survival-roll.md)) | `MERCS_LEG_LOSS=classic` | |
| Armour facings follow | the legs | the torso | rule ([0016](../decisions/0016-armour-facing-follows-the-torso.md)) | `MERCS_ARMOUR_FACING=classic` | |
| Weapons | fire parallel, each at the aim distance | converge on the crosshair | rule ([0018](../decisions/0018-weapon-convergence.md)) | `MERCS_CONVERGENCE=classic` | |
| An AI's aim | fixed for each opportunity | closes on its target | rule ([0018](../decisions/0018-weapon-convergence.md)) | `MERCS_CONVERGENCE=classic` | |
| An AI with a wall in the way | fires into it | holds fire | artefact: the AI asks the world nothing ([0035](../decisions/0035-ai-holds-fire-when-the-world-is-in-the-way.md)) | `MERCS_AI_LINE_OF_FIRE=classic` | |
| An AI Mech in a burning wreck's blast | stands where its orders put it | walks out | artefact: nothing in the AI sees an explosion ([0036](../decisions/0036-ai-mechs-keep-clear-of-burning-wrecks.md)) | `MERCS_AI_WRECKS=classic` | |
| A flying craft over a Mech or a vehicle | pushes it into the ground and strikes it | passes over harmlessly | artefact: one sphere test for every pair ([0041](../decisions/0041-flying-craft-give-way-to-the-ground.md)) | `MERCS_FLYERS=classic` | |
| `q` on a structure without a contact bit | refused once after a target cycle, taken on the second press | taken on the first press | artefact: the original validates before it opens the gate ([0038](../decisions/0038-one-press-takes-the-target-at-the-reticle.md)) | `MERCS_RETICLE=classic` | |
| A missile lock | earned only while a guided weapon is selected | earned for any guided launcher aboard | rule ([0051](../decisions/0051-a-lock-for-any-launcher.md)) | `MERCS_MISSILE_LOCK=classic` | |
| A missile lock behind a hill or a building | earned and held as in the open | neither earned nor held | artefact; **already decided**: your Q14 ("Yes, classic too") gives Classic the sight line, built in stage 2's lock lane, not in K6 ([0051](../decisions/0051-a-lock-for-any-launcher.md)) | `MERCS_LOCK_SIGHT=classic` | (yes) |
| Sound panning | soft (hard over before V11) | soft | artefact of the original's sound device ([0011](../decisions/0011-sound-device.md)); **decided** by your Q19 of stage 6, "we'll keep our soft panning for both and consider it a bug-fix": Classic's column took the soft law at `RULE` 36 (V11, ADR 0058) | `MERCS_AUDIO_PAN=classic` | (yes) |

The ground relief (flat in both) and the hull's alignment (realigned in both)
are the same in both columns.

## The presentation

| Setting | Classic (the original's) | Enhanced | Kind | Lever | Take it? |
| --- | --- | --- | --- | --- | --- |
| Palette fades (the nuke's flash, damage dips, light amplification, dusk) | the authored lookup tables, read back | arithmetic, smooth | rule: the original's own fades, stepped as authored | `MERCS_FADES=classic` (or `lookup`) | |
| The eight-bit look | on | off | rule: the software renderer's frame through the display palette. **The hardware device draws in true colour whatever it says**, so a hardware flight shows no difference | `MERCS_EIGHT_BIT=on` | (stays, your brief) |
| The death explosion's card | fixed, edge-on from the side, culled from behind | faces the camera | artefact: the spawner gives it no rotation ([0039](../decisions/0039-the-death-explosion-faces-the-camera.md)) | `MERCS_DEATH_CARD=classic` | yes, round nine (2026-11-06): "Lets fix that" |
| The sprite tool's corner marks | a faint dot at the corners of 121 sprite images | cleared at load | artefact: an accident of the conversion tool ([0042](../decisions/0042-the-sprite-corner-marks-are-cleared.md)) | `MERCS_CORNER_MARKS=classic` | |
| The cockpit view as the torso tilts | level, the reticle riding the tilt | follows the aim, the reticle centred | rule: the original's cockpit ([0044](../decisions/0044-the-pilot-sits-inside-the-remade-mech.md)) | `MERCS_VIEW_PITCH=level` | |
| The HUD | the original's, and the cockpit screens' stand-ins | the Enhanced HUD and the screens' pages | rule: the original's HUD to the pixel | `MERCS_ENHANCED_HUD=0` | |
| A cut face on the GPU world renderer | the original's fan, its texels swimming as the frame's edge crosses it | the face's own triangles | artefact ([0045](../decisions/0045-the-resident-world-renderer.md)) | `MERCS_WORLD_FAN=original` | |
| A missile's, a shot's or an explosion's light | its whole box at full, so one impact lights a whole sheet | fades to nothing at its radius | artefact of the original's law ([0052](../decisions/0052-point-lights-fall-off.md)) | `MERCS_LIGHT_FALLOFF=off` | |
| The smoke and fire cards the 8-bit build binds | drawn, as recovered; since K6 turned to face you, the fire at full colour | left out until the Enhanced effects stream's lit plumes | rule: the 8-bit original's content ([0054](../decisions/0054-effect-cards-and-scenery-images.md)) | `MERCS_WORLD_EFFECT_CARDS=recovered` or `off` | |
| A mission's music | your original CD tracks from a folder (the remade set where none is set) | the remade set | not picture: the original's | `MERCS_SOUNDTRACK=originals` | |
| How a track repeats | to its end, then the CD poll: a 4-6 s gap | seamless | artefact of the disc's mastered silence | `MERCS_MUSIC_LOOP=disc` | |

The Mech models (the archive's in both until every chassis is remade) are
the same in both columns.

### What Classic's look keeps that no setting names

Classic's look (`dressing::classic_look`: Classic's column, its Mech models,
fan, light law, cards and music aside) also keeps, whatever a flight's other
levers ask:

- the archive's world images (no remade textures, materials, glass, lit
  windows or steep-ground blends), the original's sky (no remade or modern
  sky, no horizon fog band), the original's fog range and line (no Enhanced
  1.25 km fog), the remade sheets' flat shading, and no world dressing;
- the original's draped shadows (no modern shadow maps).

Until 2026-10-14 the nearest texture filter kept the first of these, and so
Classic could not have the linear filter without them; it now samples them
with whatever filter the machine's Graphics settings choose.

## What Classic took on 2026-10-14 (K6)

Your corrections, from your flight notes on `wave5-stage1c.exe`; the
original's are kept as the controls:

| Setting | Classic now, as Enhanced | The original's (the control) |
| --- | --- | --- |
| Texture filtering | linear, and mip-mapped if the machine's Graphics *Mip-maps* row is on (it is by default) | `MERCS_TEXTURE_FILTER=nearest` |
| A hurt section's shade | grades down to black on every map | `MERCS_DAMAGE_SHADE=classic` (white on 21 maps, black at once on 47) |
| An effect's depth | sorted against the world and the cockpit | `MERCS_EFFECT_DEPTH=classic` (in front of everything) |

Corrections Classic already carried before: the hull's realignment (A5), the
opening fade (N15, C5), the one-sided point lights (D5), the road line, road
and billboard (E5), and, from the stage 2 lock lane, the lock's sight line.
