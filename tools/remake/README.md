# Remaking a Mech

Tools for replacing an original chassis with a modern model that the original's
animation, damage and weapons still drive. The Commando was the trial.

Nothing these write belongs in the repository. They read the player's own
archive, and everything downstream of it carries the archive's shapes or skin.
Work goes in `imports/remake/<chassis>/`, which is ignored.

## The stages

| Stage | Tool | Writes |
| --- | --- | --- |
| 1. Draw the original from six sides, and list what a remodel must fit | `cargo run --release -p mercs-remake -- turnaround <MW2.PRJ> <chassis> imports/remake --glass 40,110,220` | `turnaround.png`, `view-*.png`, `parts.json`, `original.obj` |
| 2. Reimagine it (by hand, in ChatGPT) | the sheet and `prompt.txt` | `concept.png` in the same layout |
| 3. Check the concept | `compare_sheets.py concept.png turnaround.png`, `pivot_overlay.py concept.png parts.json` | silhouette overlap, mirroring, hinges on the concept |
| 3b. Where the concept replaced a thin form that sets the archive's box alone (the Centurion's whip antenna: its tip the highest and rearmost point), leave it out of the box the model is aligned on | `python fit_bounds.py parts.json original.obj --leave-out-at <x,y,z> --why "<text>"` | `fit_bounds` in `parts.json`, beside `bounds` |
| 4. Find the glass | `visor_mask.py <concept front view> parts.json visor-mask.png` | the concept's visor as a mask |
| 5. Model it (by hand, in Meshy: multi-image to 3D, auto-split on, no remesh, texture or rig) | the front, left, back and right views | `meshy.glb` |
| 5b. Where one side came out worse than the other, replace it with the good side mirrored (the Catapult's right pod) | `blender -b --factory-startup --python mirror_piece.py -- meshy.glb meshy-fixed.glb --replace <piece> --with <piece>` | `meshy-fixed.glb` |
| 5c. Where Meshy cut a rigid part into several pieces (the Timber Wolf's pods off its body, each arm in four), gave one piece another's geometry (a slab of torso on each upper arm), made a piece lopsided (a socket at one toe's root) or left the glass in the body: join, cut, symmetrise, mirror and take the glass out | `blender -b --factory-startup --python regroup_pieces.py -- meshy.glb meshy-regrouped.glb --join <name>=<piece>,<piece>... [--cut <piece>:<into>:x<0.0224] [--symmetrise <piece>:-x] [--mirror <from>:<to>] [--glass <piece> visor-mask.png parts.json [--glass-painted <sheet.png> <cameras.json>]]` (the glass painted red by hand on a review sheet, where the rules miss) | `meshy-regrouped.glb` |
| 6. Fit it to the rig | `blender -b --factory-startup --python fit_parts.py -- meshy.glb parts.json original.obj <dir> 20000 --visor-mask visor-mask.png` | `fitted.blend`, `fitted.glb` |
| 7. Check it | `blender -b --factory-startup --python render_views.py -- <dir>/fitted.blend <dir> [--pose ...] [--grey]` | six-view sheets, posed or at rest |
| 8. Fix what the fit could not (by hand, in Blender), saved under a new name | | `fitted_fixed.blend` |
| 8b. Recut each knee about its round joint: the outer disc, the shin's top and the mechanism in front of the disc to the thigh (measured per chassis) | `blender -b --factory-startup --python split_knee.py -- fitted_fixed.blend fitted_knee.blend [--radius 34] [--front 20] [--armour 78:262,30:290]` | `fitted_knee.blend` |
| 9. Normalise, check and export | `blender -b --factory-startup --python finalise.py -- fitted_fixed.blend parts.json <dir>` | `final.blend`, `final.glb` |
| 10. Bake the full detail into the game mesh | `blender -b --factory-startup --python bake.py -- final.blend <dir> [--dense PART:x0,x1,z0,z1:FACTOR]` (the last opt-in: one region's islands FACTOR times denser, the rest a little coarser; the Atlas's face `AT1_HEAD:-165,160,1165,1420:3` for the owner's skull) | `normal.png`, `ao.png`, `curvature.png`, `baked.blend`, `bake.json` |
| 11. Read the material zones off the concept, and round holes (launcher tubes) off the model | `blender -b --factory-startup --python zones.py -- baked.blend parts.json <concept views prefix> <dir>` (opt-in: `--bright N` for a concept all one grey, `--hole-reach N` for holes wider than 40, `--hole-depth N` to drop shallow pockets; the Atlas's `60`, `60`, `100`; none on the earlier chassis) | `zones.png` (armour, machinery, cavity), `read.png` (which view read each texel), `zones.json` |
| 12. Mark it: stencils, plates, signs, hazard bands, the number's and the insignia's slots; lenses the concept draws (the Catapult's, `--lens`); the insignia plates moved by hand where the original's place straddles a fold (`--insignia-forward`) | `blender -b --factory-startup --python markings.py -- <baked dir> zones.png <decals dir> <dir> [--insignia-forward 60] [--lens x,y,z] [--mirror-exact]` (the last puts each twin at its marking's mirrored place; the Atlas on) | `markings.png`, `number.png`, `insignia.png`, `lens.png` (with `--lens`), `markings.json` |
| 13. Paint it | `blender -b --factory-startup --python material.py -- <baked dir> zones.png <dir> --markings markings.png [--lens lens.png]` | `albedo.png`, `orm.png`, `paint_mask.png`, `camo.png`, `painted.blend` |
| 14. Try camouflage schemes on it | `blender -b --factory-startup --python camo_preview.py -- <painted dir> schemes.json <dir> [--number 07 --slots number.png --digits digits.png] [--insignia <team>.png --insignia-slots insignia.png] [--skies <skies dir> --mission <scene>] [--view left]` | `camo-<scheme>.png`, `camo-sheet.png` |
| 15. Package it for the engine, and check its rig (ADR 0043) | `blender -b --factory-startup --python export.py -- <baked dir> <painted dir> <marked dir> parts.json assets/remake/<chassis>` | `model.glb`, the seven maps, `remake.json` |

Stage 1's `--glass` draws the windscreen as glossy blue glass rather than
the mission's sky channel, which on a grey cloud sheet reads as more armour
to an image model (the owner's call on the Catapult, 2026-09-27). The prompt
then says the blue only marks the glass, and asks for the matte dark pane
`visor_mask.py` looks for.

Stage 12 places the kit `decals.py` draws once for the whole roster
(`python tools/remake/decals.py imports/remake/decals`, with PIL and a system
font, so the kit is output and never committed). `atlas.py` is not a stage: it
is what zones, markings and paint share, the per-texel geometry and the
plates, so the three number them alike.

Stage 14's glass reflects a mission's sky, which `mercs-remake` reads out of
the archive once for every mission:
`cargo run --release -p mercs-remake -- skies <MW2.PRJ> imports/remake` writes
`imports/remake/skies/` (each mission's cloud sheet flattened onto its sky
colour, and `skies.json` with its sky and ground colours).

Pass every path to Blender absolute, or relative to where it is run: a path
relative to anything else is resolved against the open `.blend`.

`render_views.py --materials` renders a `baked.blend` or `painted.blend` lit, which
is how stages 10 to 12 are judged. `--texture <map.png>` draws one atlas map flat
on the model (the zones, `read.png`, a mask), and `--hide CM1R,CM1_RARM` leaves
parts out, so the inner faces of the legs and arms can be seen from the side:
that is where the zones go wrong, because no concept view reaches them.

## Camouflage

Camouflage is applied by the game's shader at run time, not baked per team
(decided by the owner, 2026-09-26): one set of maps per Mech, and every Mech
takes every scheme without any work of its own. The original's is a remap of
eight schemes, chosen per team by each mission's `CAMO` table
(`docs/reverse-engineering/camouflage-remap.md`); each scheme is six plate
textures, `PLATEA` to `PLATEH`, and what distinguishes them is colour:

- 0 to 2: a patchwork, each plate tan, maroon or blue steel;
- 3 to 6: tiger stripes, blue on grey, green on black, dark on grey, ice on
  white;
- 7: charcoal.

So a scheme is a handful of colours, and a remade Mech carries the shapes they
are drawn in: `camo.png` holds each plate's random value (the patchwork), a
tiger-stripe field and two blotch fields, all made in the Mech's own space and
baked, so they run on across UV seams and from part to part. The shader
chooses the colour from them and tints the paint with it:
`albedo * mix(1, colour / PAINT, paint_mask)`. `camo_preview.py` is that
shader in Blender. Its `schemes.json` is colours only; the original eight are
measured from the archive, so that file lives in `imports/remake/`. A scheme
may set its own stripe and blotch cuts.

## Markings

Stencils, a data plate, warning signs and hazard bands are baked into the
paint (under the wear, so they chip and gather dust, and out of the paint
mask, so camouflage does not tint them). They are placed by rule, on flat
upright armour plates where they fit, mirrored across the Mech, hazard bands
on the plate below each joint; `markings.py`'s header has the rule.

The unit number is not baked. `number.png` marks its slots (one on each side,
the same plate mirrored if one fits both) with each texel's place in the
slot, and the shader draws the actor's own number from the kit's digit strip,
as `camo_preview.py --number` does.

Each tool's header says how it decides what it does and which Commando
measurement each constant comes from.

For a chassis whose paired number candidates are covered by other parts, use
`markings.py --check-number-pairs`: it accepts a pair only after both numbers
were placed, then continues searching or falls back to separate sides. This
is opt-in so older approved markings reproduce unchanged. The Jenner uses it
with `--unpaired-plates`.

## What is committed

Everything these tools write stays in `imports/` except stage 15's package,
which is the remade Mech the engine draws and is committed as the owner's
authored work under `assets/remake/<chassis>/` ([ADR 0043](../../docs/decisions/0043-remade-mechs.md)).
It carries no archive numbers: each part in its own node's frame, only the
moved hinges' positions, no insignia plates, no height. The unit number's
digit strip is committed once for every Mech as `assets/remake/digits.png`,
copied from the kit. The schemes the engine draws are
`assets/remake/schemes.json`, the owner's eleven and the mapping from the
original's eight; the eight measured from the archive stay in
`imports/remake/schemes.json` beside them, for the tools only.

**Stage 15 refuses a Mech whose rig moved too far**: a fire origin, the eye,
or any hinge they turn about, more than 10 units from the archive's, because
the simulation keeps the archive's rig and the difference is where the drawn
barrel and the shot part company.

## Insignia

Each team's insignia is painted on the armour at run time, where the
original hangs its insignia plates (the `DECL` parts): an 80-unit square on
each outer thigh on the Commando, the original's size and place (decided by
the owner, 2026-09-26, over a taller plate for the company's shield). The
image is fitted inside the square without stretching and drawn only where it
is opaque, so a shield reads as a shield and a disc as a disc; it reads the
right way round on both sides (`atlas.insignia_frame`).

It is painted on rather than drawn on the plate card (the owner's choice,
2026-09-26, from a clean card and three levels of wear), so it wears: it sits
under the paint mask and takes the paint's shading, as the unit number does,
and flakes and scratches on top of that (`markings.py`'s
INSIGNIA_CHIP and INSIGNIA_SCRATCH, cut at `camo_preview.py`'s
INSIGNIA_WEAR: light wear). `markings.py` writes the slots, `insignia.png`;
`camo_preview.py --insignia` paints one as the shader will. The plate cards
are not drawn.

The original's are 64 x 64 hi-colour images, `TH*`, one per team; the team's
insignia is the camouflage remap's `0x3F + team`
(`docs/reverse-engineering/camouflage-remap.md`). Redrawn ones go in
`imports/remake/insignia/<TH name>.png`, with transparency.

## What a remade Mech is

The original's rig, with new parts on it. A Mech here is a tree of rigid parts
that the walk data turns about their hinges; there is no skinning. So the new
model is cut into the original's parts (15 on the Commando), each hung on the
original's node. The walk data supplies the angles, and the sim keeps finding
the muzzles, the cockpit eye and the section each part falls off with.

Two departures from the original, both decided by the owner on 2026-09-26:

- **Hinges sit on the new model's joints.** Where a part is cut from its parent,
  its hinge moves to the cut, or to the centre of a round joint when the model
  has one (the Commando's knee discs). Moves are capped at 40 units and each
  node records its original pivot.
- **Legs are made exactly symmetric** by mirroring one side, because generation
  draws the two separately. Arms and torso are not: weapons make them
  asymmetric on purpose.

**The box a model is aligned on.** Every tool that puts a generated model on
the archive (the fit's step 1, the `boxes` and `surface` gates, and the share's
review scripts that copy them) scales it to the
archive's height and centres it on the archive's box. That box is `parts.json`'s
`fit_bounds` where `fit_bounds.py` wrote one, else `bounds`. The Centurion
needed it (2026-12-03): its whip antenna, three triangles, is the archive's
highest and rearmost point, and its concept draws a short mast instead, so on
the whole box every Meshy piece stood about 85 units too far back and the
`boxes` gate failed both upper legs. A tool that draws into the turnaround's or
the concept's pixels (the pivot overlay, the visor mask, the zones) keeps
`bounds`: the sheet's camera was centred on it, and the concept is drawn in that
frame. So does a tool that lays the model on the concept's visor mask (the
regroup's `--glass`, the fit's glass pane, which undoes step 1's `fit_bounds`
for it, and the share's `glass_cameras.py`): on the fit's box the Centurion's
scripted pick took the bevel above its visor, on the whole box the plate where
the concept draws the slot (2026-12-03). Leave a form
out only where the concept replaced it, and check by the `boxes` gate (and
`compare_models.py`'s least-squares refit against the archive, which asked for
the same scale: 0.986 against the box's 0.985).

## The windscreen

The glass is coated glass reflecting the mission's sky (the owner's choice,
2026-09-26, from six looks and then shinier steps of the coated one): the
archive's canopies are the mission's cloud sheet, and the remake keeps that
sheet as what the glass reflects, with the sky colour toward the horizon and
the mission's ground below it. It faces forward and down, so from level or
above it mostly reflects the ground and reads dark, as the concept draws it;
the sky shows looking up at it. `camo_preview.py`'s header has the shader and
its constants; `finalise.py` shades the glass smooth (`atlas.smooth_glass`) so
the reflection grades across the visor.

## The knee

`fit_parts.py` cuts a knee flat just above its disc and gives the disc to the
shin, and as the knee bends the shin's flat top and its front mechanism swing
out under the thigh. `split_knee.py` recuts it as a real knee is built (the
owner's choice, 2026-09-26, from mock-ups): the thigh keeps the outer disc,
which stays still while the shin turns behind it, everything above the hinge
outside the disc, and the mechanism in front of the disc above the shin's
front armour; the shin keeps the inner disc, the core and everything below.
The circle is traced, not capped, since the two parts share it and it turns
onto itself; every plane cut is capped where it closes one part against the
other. Its constants are the Commando's: the disc's radius, where the front
mechanism begins and where the front armour's top edge runs, read off a
gridded orthographic view. Another chassis measures its own before running it.

## A joint far from the original's hinge

A generated model can put a joint well away from the original's hinge. The
Panther's knees are round cylinders at the back of its shins, 62.6 units
behind the original's knee, past `fit_parts.py`'s round-joint search (30
units), which then finds nothing. Turned about the original's hinge, the
shin swings off the thigh at the walk's 90-degree bends; turned about the
cylinder, the knee stays seated but the drawn foot parts from the simulated
one by about `2 x offset x sin(angle / 2)`. The owner moved the Panther's
knees onto the cylinders past the 40-unit cap (2026-11-15): Enhanced's IK
plants the feet with the package's moved pivots, and Classic draws the
original model, so the drift does not show. `export.py` must then be
forced. Read a chassis's real joint angles before deciding (`mercs-assets`'
`anim_diagnose` prints a walk tick by tick) and pose the fitted model at
them, not at a guessed pose.

**A torso hinge off the remade waist.** The fit keeps the archive's torso
hinge, centred on the archive's hips; a generated body that sits further
back turns about a point ahead of its own waist, and its base slides across
the hips as it twists (the Panther's, 51 ahead: 39 units at a 45-degree
twist). Measure the waist's middle (the hips' top and the torso's bottom
band) and render the twist from above before judging it. Moving that hinge
swings every muzzle and the eye on another arc than the simulation's
(`2 x offset x sin(angle / 2)`), which the rig check refuses; the owner
accepted it for the Panther (2026-11-15). Move it in the export source with
the rest pose kept (the Panther's `move_torso_hinge_panther.py`), and export
with `--force --owner-hinge <authored key>`: the rig check then holds every
watched point to the limit over every *other* hinge, records the owner's
hinge in `rig_check.owner_hinges`, and the client takes the package on the
same terms.

## A barrel that ends away from its fire origin

The simulation fires from the archive's fire origin, whatever the remade
barrel looks like (ADR 0043). Where the drawn barrel ends well away from it
(the Panther's PPC, 87.9 off once the owner shortened the forearm), measure
the bore's centre at the barrel's front on the package
(`session-scripts\measure_ppc_tip.py` in the Panther's folder on the share)
and export with
`--drawn-muzzle <authored key>=<x>,<y>,<z>` (the origin node's authored key,
`parts.json`'s axes). It only adds `drawn_muzzles` to `remake.json`; the
origin and the rig check stay as they were. Under Enhanced the PPC's bolt
and a Gauss slug are then drawn from the tip, easing onto the simulation's
shot over 30 m; the client refuses a tip more than 185 from its origin.

**A barrel that recoils is cut from its arm by the export** (the owner, of
the Warhawk, 2026-12-23): `--barrels <part>=<z>`, once for each arm, `z` the
plane across the barrels where they leave their housing (`parts.json`'s
axes; the Warhawk's 352). Everything ahead of the plane becomes a mesh for
each of that arm's drawn muzzles (`<part>@barrel<n>`), the housing is capped
behind them, and `remake.json`'s `barrels` names each one's part, mesh,
muzzle, tip and root. The client slides each back on its own shots and heats
its end (`crates/mercs-client/src/barrels.rs`); a package without them draws
as before. The barrels need `--drawn-muzzle` for their tips. Look at one
fully back (`cockpit_in_game.sh`'s `recoil`), from the seat and from outside:
the throw must stay short of the barrel's own length ahead of the housing,
and the housing must show no hole.

**Every bore the chain cuts gets one when its mouth stands over 10 from
its origin** (the owner, flying the Crab, 2026-12-01: "Remade crab will
need to have muzzle positions adjusted"). The `muzzles` gate measures each
bore's mouth, given the chain's `low_bores.py` entries (`--bore`), and its
FIX names the `--drawn-muzzle` flag; the chassis's chain keeps the bores
and the drawn muzzles in one list for the gates and the export (the Crab's
`chain_from_regroup.ps1`, `$Bores` and `$DrawnMuzzles`). The mouth is the
front of the drawn rim round the bore, not the bore's own start: the
Crab's tube has its bore recessed 50 inside a lip.

**A dark face for the bright schemes** (the Atlas, 2026-11-22; ADR 0043
section 6): paint the Mech a second time with the darker face (the same
markings, zones and everything else) and export with `--dark-face <that
painted dir>`. The package then carries `albedo_dark.png`, worn under every
scheme `schemes.json` marks `"face": "dark"`. The export refuses unless the
second painting's `orm.png`, `paint_mask.png` and `camo.png` match the
first's to the texel, since the client shares them. When a rebuilt atlas
carries an approved finish across (`keep_approved_maps.py`), carry
`albedo_dark.png` with the albedo.

## Closing a joint's gap in motion

Where two parts meet along a flat face hinged at one end (the Panther's
shin stands on its foot along about 120 units, the ankle hinge at the
front edge), any turn opens a wedge at the far end, there about 2.2 units a
degree. The owner's way to close it (2026-11-15, on the Panther): a
chamfered block from the underside of one part into the other, inside the
other at rest, so it shows only once the joint opens past a few degrees
and keeps the two looking joined. Size it to the walk's real angles: deep
enough to span the gap one way, and short enough that its deepest corner
stays inside the other part at the opposite extreme. Keep it inside any
detail lying across the joint: the Panther's feet carry a ribbed bar
lengthways across it, and a block wider than the bar's core showed in its
grooves at rest. What did not work: a flat wedge as deep as the gap (a
visible fin, and out through the heel when the foot tipped the other way)
and round knuckles that rose above the bar at rest. The Panther's scripts
are on the share (`imports/remake/panther/session-scripts/`:
`add_ankle_protrusion.py`, `walk_frames.py`).

**A drum on the hinge** (the Atlas's knees and torso, 2026-11-22, the
owner's ask after a flight): a solid of revolution about the hinge's own
axis is the same shape at any angle about it, so it fills the joint however
far the parts swing, where a block sized to the walk runs out. Size it to
the room at rest: the least distance from the hinge to the two parts' outer
surface, in every direction, column by column across the joint
(`joint_room.py`, rays from outside toward the hinge; for a drum on a torso
that twists, also against the part under it turned through the twist), less
a margin, stepped as the room is. Mount it on the part whose own motion
turns it about its axis (the thigh for a knee; the torso, not the hips, for
a torso that also twists over them). Check it hidden by rendering the rest
pose with and without it, through the twist, and comparing pixels
(`rest_views.py`): what differs should lie only in seams that were already
open. The Atlas's scripts are on the share
(`imports/remake/atlas/session-scripts/`: `pose_voids.py`, `joint_room.py`,
`build_joint_drums.py`, `rest_views.py`). The drums take texture room (the
Atlas's atlas about 8% coarser), and adding them reruns the chain from the
bake: carry the approved finish across with `keep_approved_maps.py`.

## A thin neck between two bodies

A generated arm can be two bodies joined by almost nothing. Each of the Kit
Fox's arms is a weapon housing ahead of a wrist block, and Meshy joined the
two by a knuckle alone: on the left 23 by 31 at its thinnest across a gap 30
long, the housing 95 by 111. From the side the gap shows (the owner,
2026-11-30: "very little material holding the wrists of the mech and their
respective arms together").

The owner's way, read back from his own Blender pass on that chassis
(`imports/remake/kitfox/arm-edit1/notes.txt` on the share has every number):
**one plug, fused in by a boolean union.** It is smaller than both bodies,
about 55 to 60% of the housing's end each way, so it reads as a neck and not
as a filler; widest in its middle and tapered with rounded shoulders to both
ends, the end at the smaller body about a third of the housing's width; set
about 9 units into the housing and ending on or a little inside the other
body's face; centred across, and pulled a little toward the knuckle it backs.
A union leaves one shell with no seam and no buried faces. What did not
satisfy him: a plain chamfered box two thirds of the housing's size, laid
through both bodies as a shell of its own.

A part that does not move in the walk (an arm on an unanimated node) needs
the plug to fit only at rest; on a moving joint see *Closing a joint's gap
in motion*.

**Give the owner the piece as a `.blend` when a clean-up is a matter of
look**, and read his edit back, on the share's
`imports/remake/review-scripts/meshy-replay/`: `make_part_edit_file.py`
(the piece in the fit's frame, its original and the reference parts beside
it), `read_part_edit.py` (the objects and unapplied modifiers he left, what
was added and removed), `apply_part_edit.py` (his piece put back into the
regrouped model). He leaves his booleans unapplied and his cutters in the
file. **His cutters can be inside out** (a default cube scaled by -20): the
FLOAT solver gives what he saw, EXACT and MANIFOLD read such a cutter as a
hollow. Where FLOAT leaves edges shared by more than two faces (the Kit
Fox's left arm, 266), MANIFOLD on the cutters baked into the scene and
turned right side out gave his surface within 0.03 units as one closed
shell. `apply_part_edit.py` prints every choice against the saved one before
writing.

**A barrel on the wrong arm.** The concept's side view shows the far arm's
barrel past the near pod, and Meshy gives the barrel to both arms: expect
it on any chassis whose arms differ. The Kit Fox's left barrel was cut off
(the owner's word), first 10 ahead of the breech and bored as a muzzle; in
his pass he cut that stub away and filled its bore, leaving a flat pad on
the breech. **That pad is that arm's alone** (his word, 2026-11-30), not a
rule for cut barrels.

**A muzzle is a simple bore.** Meshy models a muzzle as a deep cavity with
detail nobody sees: the Kit Fox's left arm had a hole 37 across and 159
deep opening into a chamber of 436,000 cubic units, 6,038 faces of it. The
owner: "needlessly intricate and detailed inside so we can probably remove
almost all of that internal geometry within that arm as well and bore a
simple muzzle instead." `simple_bore.py` (the share's
`review-scripts/meshy-replay/`; `probe_front.py` finds the cavities) closes
the mouth with a disc by a boolean union, deletes the void that is then a
shell of its own inside the solid, and cuts a plain flat-floored cylinder:
the Kit Fox's 18 in radius and 60 deep. The MANIFOLD solver throughout; the
piece stays one closed shell. **The fit's reduction then mangles the bore**
(48 sides came out as five or six, as the Jenner's laser ports and the
Atlas's launcher bores did): `low_bores.py`, after the fit, does the same
to the reduced part with 16 sides, reading the mouth off the full part, and
prints the full wall against the reduced one (0.31 units apart at most on
the Kit Fox).

## Hand fixes on the Commando

- The windscreen: separated by hand from the head, in both the game mesh and
  the full detail. The automatic rule picks the brow's front face; the real
  glass is recessed under it.
- The insignia plates: moved by hand.

`finalise.py` hangs anything a hand edit moved back on its own node; the
separated windscreen had inherited the torso's.

## The cockpit (ADR 0044)

The interior the pilot sits in, per chassis, from one kit
(design plan). Two tools, each with its rules in its
header:

| Stage | Command | Output |
| --- | --- | --- |
| The kit | `blender -b --factory-startup --python cockpit_kit.py -- <dir> [--only <piece>,..] [--turnaround <piece>,..]` | `kit.blend`, a tile a piece, `kit-sheet.png`; a clay turnaround of each `GRIP_` part for its image-model prompt |
| The layout | `blender -b --factory-startup --python cockpit_layout.py -- imports/remake/<chassis> cockpits/<chassis>.json <dir> [--step 0.5]` | `cockpit.blend`, the coverage check (`coverage.png`, `coverage.json`, PASS or FAIL in the log), renders from the eye and from outside |
| The bake | `blender -b --factory-startup --python cockpit_bake.py -- <layout dir> <dir>` | the light build (about 69,000 triangles on the Catapult), `cockpit.glb` (in the archive's axes: the interior, the throttle's lever and the stick's grip, the glass; per-face `_SURFACE`, `_EDGE`, `_CHANNEL`, `_GLOW`), `cockpit-ao.png`, `cockpit-decals.png`, `cockpit.json` (the eye, the movers' pivots and axes, the surfaces, channels and screens), and renders of the shader's recipe from the eye |
| The rebake's check | `cockpit_rebake.sh <chassis dir> <layout.json> <fresh dir> <package dir>` (Git Bash, absolute paths) | the layout and the bake without renders, then `cockpit.glb`, `cockpit-ao.png`, `cockpit-decals.png` and `cockpit.json` compared byte for byte with the package's: four "identical" at the commit before a change, in about a minute |

The kit reads the owner's designed grips from `imports/remake/cockpit-assets/`
when they are there (Meshy models, not committed) and builds lofted stand-ins
when not. The layout fits a tub to the chassis's glass (walls hung from the
sill, where the pilot stops seeing out) and places the kit from the layout
file; it passes when every direction from the eye meets the interior or
leaves through the canopy. Check a finished layout at `--step 0.5`.
**The surface is painted by the interior's shader, not an atlas** (the
owner's decision, 2026-09-28: one 2048² atlas is six times too coarse at a
cockpit's distances): the bake keeps the chamfers and hardware as geometry
and stores, per face, what the shader paints from.

**A cupola on its own hull** (the Crab, 2026-12-02): where the head part is
the whole hull and the pilot looks out over it, the cabin is a room
(`fit.room`: a band of glass round a front and sides is a room's window; a
vault reads glass as a canopy seen from above), `fit.over_hull` a reach (30:
the glass laid 3 proud of Meshy's surface is hull, the deck 60 beyond is
not), and the room's front stands outside the glass all the way up, or
Meshy's surface under the glass stays drawn across the window. The room
writes `cabin.json` and the export's `--cockpit-cut` keeps the hull drawn
from the seat less the cabin. The layout's renders hide the head, so look
from the seat with it drawn as the game draws it
(`crab\session-scripts\seat_views.py`), and the board's first row is an
in-game still from the last flight build (`seat_still.sh`,
`MERCS_SELFTEST_STILLS_AT`).

**A pane that leans out past the cabin** (the Warhawk, 2026-12-22): Meshy's
surface lies whole behind its glass, ahead of any cabin's front, so the cut
takes it too (`fit.clear_behind_glass`, how near the pane, 9 there). It takes
only what lies within 42 degrees of the pane: at 45 it took two triangles of
the roof's underside with it, and the pilot looked through the hole at the
inside of the roof (the owner: "an odd polygon visible towards the top of the
windshield"). Every gate passed. `warhawk\session-scripts\hull_holes.py`
casts a ray each half degree from the seat and counts those that meet the hull
from behind: 138 before, 7 after. **A layout's coverage says PASS with its
window uncut**: read its `glass` count, where 0 is a failure.

**Displays over the window** (the kit's `clan overhead`; the owner,
2026-12-23): three designs, `hoods`, `ribbon` and `keystone` (`OVERHEAD`), for
a cockpit whose own roof hides the world above its window. The Warhawk has the
keystone; he keeps the other two for other Mechs, so they stay in the kit. The
layout names its design (`"overhead"`), the bake writes it into
`cockpit.json`, and the client lays its pages out by it
(`clan_pages::overhead`), refusing a design that has none: only the keystone
has them so far. They end 31 degrees out, beside the HUD's weapons table,
which stands at the top right where the band is below the window. The scope's
figure is cut from the Mech's own model, so another chassis shows its own.

## Gates and standing rules

The Kit Fox (2026-11-30 and 12-01) was the first chassis taken through the
stages by an agent between the owner's gates. He stepped in about a dozen
times. This section is what those times taught: the measurements that would
have caught a fault without him (`gates.py`), the rules he gave that now
stand for every chassis, and what stays his.

**The gates** (`gates.py`; its header has each gate's rule and the fault it
came from). Run with `blender -b --python-exit-code 1 <file.blend> --python
gates.py -- <gate> ...`; a run exits 1 when a gate fails, and prints the mend
after each failure. Each was run on the Kit Fox's own faulty artifact and on
the mended one:

| Gate | On | Fails on | Passes on |
| --- | --- | --- | --- |
| `boxes <model.glb> <parts.json> <votes or piece map>` | Meshy's split or a regrouped model (no .blend) | the Crab's raw split: the body 139 further below than above (the far arm's claw drawn under the nose); the Kit Fox's: its left arm with the right's barrel (160) | the Kit Fox's `regrouped17` (77); the body's own look (`--body-look 40`): the Crab's `regrouped9` a LOOK at its chin lobe (46 below), its `regrouped13` (16) and the Kit Fox's body (29) pass |
| `surface <model.glb> <parts.json> <votes or piece map>` | the same | a LOOK: the Crab's raw right arm, "a bit scuffed" (39.5% of its surface wavy, against its left arm's 25.6% and the large pieces' median 30.8%) | the Crab's `regrouped13` and the Kit Fox's split and `regrouped17` |
| `muzzles <parts.json> --bore <low_bores entry>.. [--drawn <remake.json>] [--drawn-muzzle ..]` | the fitted chassis with its bores, and the drawn muzzles its export carries | the Crab's package as flown (`crab1-f4d058a2`): each bore's mouth 43.9 (claw), 46.1 (the tube's lip) and 21.0 (nose) from its fire origin with no drawn muzzle; the first version, the nearest drawn point to an arm's origin, passed it (41); with no bore given, the claw arm drawn short, 284 off (`fit-preview3`) | the package exported with the three `--drawn-muzzle` the gate's FIX names; lengthened (42); the Kit Fox's final (71, 74) |
| `pairs <parts.json> [--accept-pairs <pairs.json>]` | the fitted or painted chassis | the left arm given the right's barrel (`--control-copy KF1_RARM KF1_LARM`: the archive's left is 0.59 of its right, the remade 1.00) | the finished model (0.60); a pair the owner passed with its reading (`accepted/<chassis>-pairs.json`) passes until it strays further. Read a pair's fault against the CONCEPT before calling it a design: the Centurion's "hand" at 0.95, passed on my word, was Meshy's copy of the autocannon built ahead of the fist (the concept's hand 98 short of the cannon, Meshy's 19; 2026-12-03) |
| `necks <parts.json>` | the same | a LOOK, not a FAIL: the left wrist before its plug | the left arm after it; it misses the right wrist, and flags each foot's heel |
| `walk <walk-ticks.txt> <run-ticks.txt> --accept accepted/kitfox-joints.json` | the fitted chassis with its rig | the knees and the ankles: a round form 34 from the knee's hinge with Meshy's knee piece joined to the thigh (`fitted-40k2`), 40 with it on the shin (`fitted-40k3`), the ankle's 35 off in both | the final model: knees and ankles 0.0 from their discs, the six joints the owner passed off a round form as he passed them |
| `cabin-sweep <parts.json> <layout.json>` | the painted chassis | the layout before `hidden_from_seat`: each hip housing in the cabin from 20 degrees of twist | the layout that hides them |
| `window-trim` | the layout's `cockpit.blend` | layout round 22: 84 directions of glass past the trim at the two rear tips | round 24 (`fit.smoothing` 0) |
| `window-fold [--limit 1]` | the same | the Centurion's rounds 1, 3, 5 and 8: 60 to 80 seen faces of the inner glass turned from the eye, in diagonals to the window's corners (`flat_front` 40 over `flat_blend` 12 and the like) | round 9 on (36/16); every flown cockpit, the Kit Fox's a LOOK (4 faces, 0.15 square degrees) |
| `hud-clear [<layout.json>]` | the same | the Timber Wolf's band over the window: under the compass strip, the heading box and the speed and heat boxes; with the layout, the Warhawk's first displays, 36 degrees out, under the weapons table | the brow strip; the Warhawk's at 31 |
| `mounts <layout.json>` | the same | round 22: the key rail to 50 degrees on a blade of 35 | round 24; the Warhawk's, its rail's ends on the Timber Wolf's `clan band fin`s |

**The runner** (`run_gates.py`) runs the gates as a step of the stages:
`python run_gates.py <parts.json> <fresh dir> [--meshy <glb> <map>] [--fitted ..] [--walk .. ..]
[--accept ..] [--pending ..] [--painted ..] [--layout ..] [--cockpit ..]`. Each gate runs
where its inputs are given, and one whose inputs are missing is named as not
run. It prints every FAIL and LOOK with its FIX, writes each gate's log and
findings and `gates.json`, and exits 1 when a gate failed or broke. On the
Kit Fox, all seven gates on the finished model: none failed, two to look at
(each foot's heel), 48 passed, in a little over three minutes; on its faulty
artifacts together, 8 failed.

A chassis's own stage scripts call it twice (the Kit Fox's, in
`imports/remake/kitfox/session-scripts/`): the chain, after the fit, its
joints and the reduced model's bores (`--fitted`, `--walk` with the walk and
the run, `--accept`), stopping there on a failure before anything is baked;
and each cockpit layout round (`--painted`, `--layout`, `--cockpit`, about a
minute), which throws on a failure. A new chassis's scripts start from those
two calls.

A chassis's gates are not done until each has been seen to fail on a control
(`pairs`' `--control-copy`, a layout round before the mend), since a gate
that cannot fail passes everything.

**Standing rules**, each the owner's word on the Kit Fox, to be applied
without asking on the next chassis:

- **The concept is made in the ChatGPT app by the owner**, with 6.1 Sol and
  never 6.2 Sol ("it completely botches the result"); the API bills each
  image on top of his subscription.
- **A Mech is symmetric but for its arms**: after Meshy, one side is
  mirrored about the body's own plane in Blender; the arms are left as they
  are.
- **Where the archive's arms differ, expect Meshy to give both the larger
  form** (the concept's side view shows the far arm past the near one): the
  `pairs` gate, and the barrel cut back and bored.
- **A round form at a joint is the pivot**, and a pair of discs is one
  part's outer and the other's inner. Before joining Meshy's pieces at a
  joint, render them close up, each in a colour (*The knee*); the hinge
  goes onto the disc.
- **The glass is the owner's to paint.** Give him the paint sheet (four
  panels: front, left, right, top; pure red is glass) and the `.blend`
  straight after the regroup, with the scripted pick as a start. Three
  scripted cuts failed where the dome runs into the nose's top plate.
- **A muzzle is a plain bore 60 deep**, its cavity's inner detail removed;
  a reduced model's bores are rebuilt with 16 sides.
- **A weapon's front face takes the camouflage**, its bores kept as
  machinery: the zones read a weapon's whole face as machinery otherwise.
- **A thin neck is plugged his way** (*A thin neck between two bodies*).
- **A tool that edits one piece writes the others as it read them**: a
  round trip through other units moved the Kit Fox's feet by a last bit and
  opened the toe cut's cap.
- **A part the archive makes one-sided is not mirrored** (the Crab's cupola,
  71 to the Mech's left, 2026-12-01): the symmetry pass keeps Meshy's own
  surface over its mirror image, and the glass is taken as painted
  (`take_glass.py --keep none`).
- **Mend the smallest piece at fault and keep Meshy's surface where it is
  sound** (the Crab, 2026-12-01: "go back to the meshy right arm and just
  remove its wonky gun barrel and replace it"): find which feature is at
  fault on a close-up and offer that narrow mend first, never a whole part
  rebuilt (the rebuilt claw arm's 2,796 triangles were cut to 48 by the
  fit's one ratio).
- **What is changed after the concept is zoned by hand**: the zones are
  read off the concept, so a cut (the Crab's chin panel) or a replaced
  feature (its claw barrel) reads what is no longer there. Each is given its
  zone in the chain (`zone_region.py`: a box or a barrel, a facing; the
  gutter carried), and the camouflage is looked at round it at 2048 before
  the board (the owner caught both at his finish gate, 2026-12-01).
- **A replaced feature stands on the part's own mount for it** (the Crab's
  claw cannon, 2026-12-01: "correctly positioned over the old hole's starting
  position on the arm"): the socket, collar or hole the original grew from,
  found on a front depth map (`front_map.py`) and a grey close-up from the
  front, never on a measurement of the faulted feature (Meshy's crooked rod,
  measured where it climbed, put the first replacement 14 inboard and 16
  above the collar). Cut the old feature wide enough that nothing of it shows
  once the new one stands elsewhere, and zone the new one with it (a barrel
  in the camouflage along its length, machinery at its tip and bore).
- **The glass is taken whole**: compare the take against the painted sheet
  from above (`closeup_from.py`, the glass in a colour); a sheet of his
  painting under `take_glass.py`'s `--min-area` is dropped (the Crab's 382,
  the side band's foot, kept at 300).
- **A weapon's front face is its housing's**: where a thin barrel stands
  out of its housing, `zone_faces.py` takes the band from the housing's face
  (`<part>:<zone>:<depth>:<from>`), not from the barrel's tip.
- **The cockpit's display stands clear of the HUD**, or the HUD is given
  another place by his word; **parts that turn through the cabin are hidden
  from the seat** (`hidden_from_seat`); **the trim lies on the window's own
  outline**.
- **A hinge moved past the owner's 10 above a fire origin is put to him
  with the drift it stands for**, not the hinge's move: 2 d sin(angle / 2),
  d the move and the angle the widest the chassis's own walk and run turn
  that hinge (the walk ticks), against his 10 (the Crab's shoulders,
  2026-12-01: moved 14.2 and 18.7, the arms swinging 13.9 degrees at most,
  4.6; he passed them, `--owner-hinge`). Where the origin has a drawn
  muzzle the shot is drawn from the bore anyway and eased onto the
  simulation's line, so the drift is what the ease covers.
- **A remade Mech's walk tuned to its own geometry ships in its package**
  (`export.py --gait <field>=<value>`, `remake.json`'s `gait`), never in the
  defaults every Mech shares (the Crab, 2026-12-02, tuned with the owner in
  the IK lab: legs standing near straight sank the body 134 on a walking
  stride, and a long run swung its rear thigh flaps into the hull and lost
  its footing in a drifting turn; `stride=0.7 bob=0.4 run_stride=1.71
  lead=0.65 drift_step=0.6`). Trace each fault in the lab before tuning
  (`crab\session-scripts\rest_trace.mjs`, `walk_trace.mjs`, `turn_trace.mjs`,
  `flap_clear.mjs`, `pelvis_by_speed.mjs`), and check every other package
  walks as before (`tools/ik-lab/check.mjs --remade`). The Warhawk's
  (2026-12-23, after the owner's flight: "over extending a little bit", and
  legs clipping) shortens the stride and the run's lift and rise until the
  leg stays under 97 percent of its length on the flat: `stride=0.75
  lead=0.65 bob=0.6 run_lift=0.6 run_rise=0.03 run_compress=0.08
  run_stride=1.5 run_duty=0.36`. **Look at a new chassis's walk in the lab
  before its first flight**: add it to `lab.js`'s `REMADE` and step a cycle
  from the side and the front.
- **A walk is judged by its stride's time as well as its reach** (the owner,
  2026-12-23, of three Mechs tuned only to keep a leg under 97 percent:
  "Lots of short small footsteps"). Short quick steps pass every reach check.
  A full stride at half throttle takes about 1.2 to 2 s on a heavy or assault
  Mech and 0.8 to 1 s on a light or medium one; the ones he passed measured
  1.1 to 2.2. Where the leg has no room for it, lower the body (`crouch`,
  0.03 to 0.1 so far) before shortening the step, and at a run keep both feet
  off the ground for less of it the heavier the Mech. Measure uphill too.
- **A Mech whose arms hang outside its legs on the hips' axle** (the Nova)
  sets `--gait hips_lock=1`: its hips are drawn as one piece with its torso
  and its thighs turn in their own hip joints. `axle_core.py` (with the Nova)
  then runs a shaft through each thigh to the arm; `drift_hips=0.5` keeps the
  knee out of the arm in a hard turn.
- **Measure a walk backwards and in a hard turn too, under the simulation's
  own drive** (the owner, 2026-12-23: "The summoner bobs up and down strangely
  when reversing"): the lab's `setDrive({simulated: true})`, throttle -1 (half
  the top speed) and the stick hard over. A stride lengthened for the walk
  needs `reverse_stride`, `reverse_lead`, `reverse_centre`, `reverse_duty` and
  `reverse_bob` of its own, and often `turn_stride` 0.2 to 0.4; neither moves
  the walk straight ahead. The body should not move more than about 5 percent
  of the leg in one frame, or 15 in a stride.
- **A dash's top row stands together** (the owner, 2026-12-23, of the Awesome
  and the Hunchback: "could be closer together"): displays about 1 to 2
  degrees apart from the eye, both dials in view looking straight ahead. **A
  wall's panels are read in a glance**: the lance display and the scanner
  whole in the picture at 70 degrees to the side, 10 down.
- **A cockpit's window is symmetric about the eye's own plane and smooth,
  its front's top and foot straight**, whatever the Mech's glass is (the
  Crab, 2026-12-02: "symmetrical smooth and flat along the top and bottom of
  the cut on the front facing cut"): `fit.symmetric`, `clean_window` with
  `flat_front`. The mirror about the Mech's plane that a one-sided part is
  spared is a different thing: the Crab's one-sided cupola still has a
  symmetric window about its own eye.
- **Stage 1 names an ambiguous arm end neutrally** (the Centurion,
  2026-12-03). The archive's left forearm is a square block with a recess
  and a fire origin ahead of it; the prompt called it a laser box, and the
  owner meant a hand actuator. A fire origin says a shot leaves there, not
  what the arm ends in: where the low-poly end does not show a barrel or a
  hand, the prompt says "the forearm's end" and the turnaround's notes put
  the question to him at his concept gate, rather than pinning a reading
  that every later stage then builds on.
- **A `boxes` LOOK, or a `pairs` fault, is read against the concept before
  it is called a design** (the Centurion, 2026-12-03, the tally's one
  intervention). The gate measures a piece against the ARCHIVE's box, and a
  remake is meant to reach past the archive where the concept draws it, so
  a LOOK there proves nothing either way. Before recommending that the owner
  keep it: measure the same reach on the concept (its side view: the
  Centurion's hand stands 98 short of the autocannon's muzzle, Meshy's 19
  short; the gate had flagged the box 90 ahead at stage 4), and look at the
  piece close up from the side, in a colour. Meshy copies the larger arm's
  form onto the smaller one (*A barrel on the wrong arm*); where the
  concept's reach and the model's differ, the piece is Meshy's to mend
  (the Centurion's `session-scripts\cut_false_box.py` on the share), not
  the owner's to accept.

**What stays the owner's**: the concept's go, the glass, the finish's go,
the cockpit's seat and display (put to him as a board with the game's own
HUD laid over each choice, his last-seen look as its first row), and the
flight.

**The `walk` gate judges a joint by its round form**, found by the fit's own
detector: a hinge more than 3 from a round form within 55 of it fails. That
is the owner's own rule ("that circular section at the knees is the pivot
point") and needs no threshold tuned to a chassis; the first version failed
on how far a joint's seat swung, past a 36 that only the Kit Fox set. The
detector takes any round form in reach, though, and he passes some joints
off theirs: on the Kit Fox the upper legs (their discs 64 off, past the
fit's cap of 40), the hip housings (the body's round form, 55 off) and the
toes (30 off; the hinge moved onto it seated the toe a quarter better only,
where the knee's went from 40 to 8). So the working order on a new chassis
is: run the gate; move each failing hinge onto its round form within the cap
(`align_joints.py`) and keep the move only where the seat's reading falls by
half or more; put what is left to the owner at the posed gate with its
numbers; and once he passes it, record those joints with their why
(`--write-accept`, into `accepted/<chassis>-joints.json`), after which
`--accept` fails a joint only if it has got worse.

**The halving rule has two exceptions** (the Crab, 2026-12-01). Where the
seat already reads under the look (16), the reading cannot halve: judge the
move by a posed close-up at the joint's deepest bend (`walk_pose.py --scale
420 --centre-z <joint>`), and keep it when the part's cap stays round the
disc (the Crab's knees, 10 before and 11 after, right by eye). And past the
cap a move is the owner's either way: put both readings and both close-ups
to him (the Crab's hips, 87 to 50, he moved them; its rear toes, 35 to 13
with the front plate 16 to 26, he left them).

**The gate's PASS does not apply the halving rule** (the Centurion,
2026-12-03). A hinge on its round form passes whatever its seat reads: the
Centurion's rear toes, moved 35.6 onto the shin's drum, passed with their
seats at 34 and 28 (52 and 54 before, not halved), and the owner at his
posed gate: "still pretty rough ... add some extra geometry between the top
of the foot and the ankle". A LOOK on every seat past the look was tried
against the logs and rejected: it would flag joints he has flown and passed
(the Centurion's own knees at 35 and upper legs at 17 in chain 13, the Kit
Fox's feet at 20). So the halving rule stays the agent's to apply: keep each
move's seat before and after it in the chain's notes, and a move that does
not halve goes to him as a pair of posed close-ups at its worst tick
(`walk_pose.py`), with the mend the fault suggests (a gap that opens as the
part pitches wants geometry across it: the Centurion's ankle, built on his
word as an arc about the drum), never on the gate's PASS.

**Joints put to him and not yet passed** go into the chassis's own
`pending-owner-joints.json` (`--pending`): a LOOK at those readings or
better, a FAIL if worse, so the chain runs on to the camouflage sheets the
same board shows. `accepted/` holds only what he has passed.

**Not measured yet**: a muzzle's cavity, and the lettering's size on a
display. The steep-ground gait he noted in the
Kit Fox's flight is every chassis's and not a remake's.

## World blocks (stream W)

The world's own terrain sheets and structures, out of the archive and into
Blender (design plan, *Stream W*;
`docs/world-assets/export.md` has the file's layout and the proofs).

| Stage | Command | Output |
| --- | --- | --- |
| The worklist | `mercs-remake world-census <MW2.PRJ> <new dir>` | `census.json`, contact renders (`docs/world-assets/census.md`) |
| Export | `mercs-remake world-export <MW2.PRJ> <new dir> <block>... [--scene <scene>]` (or `--all`) | `<group>/<id>-<name>.glb` per block, `export.json` |
| Prove the export | `mercs-remake world-roundtrip <MW2.PRJ> <new dir> [--per-group 4]` | `roundtrip.csv` (every block), `summary.json`, sample `glb/` and `sheets/` |
| Through Blender and back | `blender -b --factory-startup --python world_block_roundtrip.py -- <glb or folder> <new dir> [--blend]` | the same files re-exported by Blender, and `.blend` files with `--blend` |
| Check Blender's return | `mercs-remake world-compare <exported glb or folder> <returned> --csv <file>` | per file: triangles missing, extra, or with another material; whether it still reads back as the archive's mesh |
| Detail the structures (W3) | `blender -b --factory-startup --python world_structure_detail.py -- world_detail/recipes.json <exports dir> <families.csv> <new dir> [--only <poly>,...]` | `packages/<poly>-<key>/model.glb` and `remake.json`, `blend/<structure>.blend`, `renders/`, `summary.json` |
| Hold them to their boxes | `mercs-remake world-box-check <exports dir> <new dir>/packages --csv <file>` | per remake: the largest reach past the original's box, and how far it falls short of it |
| Review them | `python world_detail_sheet.py <new dir>` | `sheets/<structure>.png` (original and remade, intact and destroyed, three views) and `sheets/checks.json` |
| Detail the terrain sheets (W3s) | `blender -b --factory-startup --python world_sheet_detail.py -- world_detail/sheets.json <exports dir> <families.csv> <new dir> [--only <poly>,...]` | `packages/<poly>-<key>/model.glb` and `remake.json`, `blend/<poly>.blend`, `summary.json` |
| Meet the floor's relief | `mercs-remake world-sheet-check <MW2.PRJ> <scene> <new dir>/packages --csv <file> --views <new dir>/views` | per placement: the largest gap between the remake's floor border and the relief, the border kept, the control; `views/<poly>/` cameras and relief patches |
| Review them | `blender -b --factory-startup --python world_sheet_review.py -- <detail dir> <views dir> <new dir>`, then `python world_sheet_review_sheet.py <new dir>` | `renders/<poly>/`, `sheets/<poly>.png` (original and remade, flat floor and relief, textured and clay) and `sheets/checks.json` |

A block's file is its `POLY` resource at build scale one, in the archive's
placement axes (Blender's `+y` is the authored front, `+z` up), in metres to
Blender through a root scaled 0.01 while the mesh data keeps archive units.
Its images are those of the scene named in the root's extras: images follow
the scene. `world_block_roundtrip.py` checks the axes and scale of every file
against the file's own JSON before exporting it back.

The detail pass (`docs/world-assets/detail.md`) works only inward from the
original surface: what each image paints (windows, bands, trim, vents) is cut
in through the face's own texture mapping and recessed, large plain faces
take a panel grid, roofs a parapet and a sunk deck, and the sharp edges a
bevel. `world_detail/recipes.json` says what each image paints and which
structures make the batch. Its exports must come from a `world-export` that
writes the `geometry_key` (W3 and later): the packages are keyed by it.

The sheets' pass (`docs/world-assets/sheets.md`) refines each terrain sheet
and carves it straight back along the original surface's normal: strata,
erosion gullies, broad recesses and roughness, from a seeded noise. Its
border (every open edge and everything on the floor) is pinned, so it stays
the original's polyline, where the floor's relief is zero (ADR 0048);
`world-sheet-check` proves that against `mercs_terrain` itself.

## Static models: vehicles and structures (DropShips first)

A world block remade as a model with its own maps, drawn through the remade
Mechs' pipeline at every placement of its `POLY` (`crates/mercs-client/src/remade_statics.rs`).
The turnaround and concept stages are the Mech's, from
`mercs-remake world-turnaround` (every standing block's six views and the
actor census); the set and its prompts live on the share under
`imports/remake/nonmech/`. A static is one part, so the rig stages are
skipped and the rest take opt-in switches whose defaults keep every Mech's
output byte for byte (checked on the Kit Fox's chain 9):

| Stage | Command |
| --- | --- |
| The original as a reference | `mercs-remake world-export <MW2.PRJ> <dir> <POLY>`, then `blender -b --factory-startup --python block_reference.py -- <block.glb> <dir>` (the nearest detail level's `original.obj` and its box) |
| Ready for the bake | `blender -b --factory-startup --python prepare_static.py -- <meshy.glb> <reference parts.json> <dir> [--yaw 90]` (scaled to the original's height on its box; a ~30k game mesh with no edge over 3% of the largest extent, wrapped onto the detail: long chords on a round hull leave texels unbaked) |
| Bake | `bake.py <final.blend> <dir> --reach-at faces` (the reach measured at the triangles' centres too) |
| Zones | `zones.py ... --no-holes --bright 55` (no round-hole search: its map is gigabytes on a 139 m hull; `--bright` from the concept's hull luminance) |
| Paint | `material.py ... --recipe dropship --palette olive` (`vehicle` or `dropship`; palettes `olive`, `green`, `grey`, `tan`; see its constants) |
| Package | `blender -b --factory-startup --python export_static.py -- <baked dir> <world-export block.glb> assets/remake/statics/<poly> olive=<painted> green=<painted> grey=<painted>` |

`material.py`'s vehicle recipes size their weathering by the world (a
10 m Mech's scale), not the hull's height; colour the hull in a palette with
a patchwork of plates, diagonal bands, red-oxide primer in the seams and
chips, and rust; and `dropship` adds thruster soot from the base,
heat-tempered machinery near the engines and a burnt heat shield underneath.
The owner approved the look on `V_BDROPE` (2026-12-01) and asked for all
three palettes spread between a scene's placements of one DropShip.
