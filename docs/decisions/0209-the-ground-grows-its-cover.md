# ADR 0209: The ground grows its cover

- Status: **Proposed**, 2026-11-15, the fleet's `foliage` lane (round
  twenty-five); **flown and accepted by the owner on 2026-11-16** ("this
  is precisely what I was hoping to achieve"), who then had it turned **on
  by default** and the carpet removed, and asked for sections 10 to 12.
  `MERCS_FOLIAGE=off` places the meadow as before. Enhanced's dressing
  only, a per-machine graphics option (ADR 0050): nothing the simulation
  reads, no `RULE`, no protocol change. Classic draws nothing new. The
  grassland's maps only.
- Supersedes [ADR 0206](0206-a-carpet-of-low-cover-to-the-horizon.md)
  sections 1 to 5 (the carpet's cells, its thinning by rank, its levels)
  and section 7 (the baked far shadows), which are removed from the code
  (`fleet/foliage`, 2026-11-16). Section 6's fanned recipes stay: they are
  the plants drawn here. Under `MERCS_FOLIAGE=off` the meadow (ADR 0201)
  draws as `cc372d8c` drew it.
- Related: [ADR 0050](0050-world-dressing.md), [ADR 0201](0201-the-grasslands-ground-cover.md),
  [ADR 0189](0189-quality-levels.md); the lane's notes
  `<lane-notes>\foliage.md` and scratch
  `<lane-scratch>\foliage\`.

## Context

The owner, flying checklist 23: "Visible pop-in distance of vegetation is
still much too close currently, as is the pop-in distance of vegetation
shadows", and a brief for a fresh attempt "ensuring that the result is
lush and rich even out to longer view distances (no noticable pop-in of
foliage), and computationally efficient." His reference
(`<downloads>\grass_mech4_example.png`, another team's game,
used for the look only) is a chase view over a coastal grassland.

What the reference does that neither of ours does (measured in
`notes\foliage.md`, *Step 1*):

1. **Its ground is two things.** Sandy earth, and green only where plants
   stand. Cover and bare earth contrast at every distance, and past the
   last plant that can be told apart the hills still carry the same
   patches, as the ground's own colour. Our ground is one green, so a
   plant shows only as a slightly different green, and where the plants
   stop nothing marks where they stood.
2. **No plant leaves while it can be seen.** The meadow ends its grass
   at 80 m, where a tuft is still 12 pixels tall. The carpet thins by
   rank from 30 m, so at 60 m plants 15 pixels tall are growing in and
   out. Easing does not hide a change in something that size.
3. **Its clumps are dense**: about a plant a square metre, overlapping,
   with nothing between the clumps.

From the chase camera the ground past 100 m is a band about 110 pixels
tall at 1080p, and past 200 m about 40. A plant 1 m tall is 31 pixels at
30 m, 9 at 100 m and 4.7 at 200 m.

The owner chose, on the first stills (2026-11-15, `notes\questions.md`,
*foliage*): the earth between the cover, about half the ground covered;
and the plants' shadows projected on the ground.

## Decision

### 1. One cover field, read by the ground and by the plants

A scalar field over the ground says where cover grows
(`mercs_dressing::foliage`): value noise over an integer hash at 64, 16
and 4 m (patches, their lobes, clumps) and at 1 m (a plant-sized break in
every edge), thresholded. It wraps every 640 m and is **laid out once as
a table** of 1280 by 1280 texels, half a metre each.

Two readers of the same bytes:

- **The ground's shader** (`terrain_ground.wgsl`, `foliage_cover` and
  `foliage_ground`) reads the table as a texture from the eye's place
  modulo the wrap, so no world coordinate reaches it, and draws bare
  earth where the field is under its threshold and the cover's colour
  where it is over: near the eye the earth in the plants' shade (the
  green there is the plants' own; on a dark green the plants were lost
  and the cover read as paint), and from 40 m to 170 m easing to the
  plants' mean colour, which is what is left where they are too small to
  draw. The table's mip levels soften
  the field with distance and the edge is never sharper than the pixel,
  so the far ground does not shimmer. This is the layer that carries the
  cover to the horizon.
- **The placement** reads the table bilinearly as the sampler does and
  stands plants only where the field is over its threshold, densest in a
  patch's body and loose at its rim.

So wherever a plant stands the ground under it is already the plants'
colour, and wherever the ground is that colour, near enough to tell,
there are plants on it.

The table rides in the texture the carpet's bake used (ADR 0206 section
7; the foliage bakes nothing, and the field wraps where that window
does), so the ground's shader gains no binding. The layer is compiled in
as a constant, as `LINEAR_LIGHT` is: with the lever unset the shader
holds none of it. It draws in the materials' path and in the original
images' path alike. It is its own lever (`MERCS_FOLIAGE_GROUND=off`), so
the plants can be judged on today's ground; without it a plant's root
takes the floor's colour.

The first build hashed the four octaves in the fragment; that cost the
GTX 960 1.45 ms a frame. The texture read costs 0.12 ms.

### 2. A plant stays until it is too small to see

A plant is drawn at full size until it is 312 times its height away,
where it is 3 pixels tall at 1080 lines and 60 degrees, and sinks into
the ground over the last fifth of that. What it leaves is the ground's
cover colour, which was under it all along. Nothing is thinned by rank
and nothing is grown to make up for thinning: the change happens at the
size where it cannot be seen, which is the only place it can be hidden.
The vertex stage also sinks a plant under 2.2 to 3.2 pixels by the view's
own projection, whichever comes first.

Four classes, each with its own share of that reach
(`scatter::carpet::FOLIAGE_CLASSES`):

| Class | Kinds | Stands | A candidate to | Share of the reach | Gone by |
| --- | --- | --- | --- | --- | --- |
| tufts | the grasses, rosettes, flowers, weeds | to 0.9 m | 1.1 m² | 0.65 | 180 m |
| knee-high | docks, seed heads, thistles, spikes, ferns | to 1.3 m | 4.6 m² | 0.85 | 345 m |
| large ferns | the large fern, 1.5 to 2.2 times as wide as tall | to 1.4 m | 24 m² | 1 | 437 m |
| bushes | the leafy shrub, the three bushes | to 1.6 m | 34 m² | 1 | 500 m |

The tufts are most of the plants and leave soonest: far off they are
specks on ground of their own colour. The large kinds carry the far
field. Nothing stands over 1.6 m (the Catapult's foot, ADR 0206 section
3). A species grows in drifts: a slow field picks a patch's kind.

**2026-11-23: the shares made the sink show, and the reach became a row.**
The owner, checklist 29: "Foliage visibly 'grows/expands' as the player
gets close to it. I assume this is an LoD feature but it either needs to
happen at 4x the distance (maybe more) or not happen at all." The sink is
meant to happen "at the size where it cannot be seen", 3 pixels. The
classes' shares broke that for the plants there are most of: a tuft's 0.65
puts its sink between 162 and 203 times its height, where it stands 5.8 to
4.6 pixels tall at 1080 lines, so a band of the low cover rose out of the
ground 30 to 120 m ahead of a walking Mech.

The cure is distance, and distance costs. Measured on out1scn1 over 20 s
(the RTX 3090 at 1920 by 1080; the GTX 960 at its start and by a hill,
medians of four runs):

| Every class stands to | A tuft enters at | Plants, cells a view | RTX 3090: `world: props`, CPU `lit` | GTX 960, whole frame: start, hill |
| --- | --- | --- | --- | --- |
| as built (203 to 312 heights) | 4.6 px | 18,830 in 265 | 0.08 ms, 1.70 ms | 19.80 ms, 23.70 ms |
| 468 heights | 2.0 px | 70,921 in 716 | 0.18 ms, 1.94 ms | 22.20 (+2.40), 25.50 (+1.80) |
| 624 heights | 1.5 px | 119,650 in 1,205 | 0.29 ms, 2.98 ms | 24.65 (+4.85), 28.00 (+4.30) |

On the 960 half of it is the GPU (`world: props` 0.77 ms to 1.92 and
3.07) and half the CPU, about 2.4 microseconds a cell drawn. His word on
that: "That's a substantial cost on the foliage reach for the 960, so
we'll keep the existing setting for low and medium quality presets and the
farther reach can be a high & max preset default, perhaps with a slider to
adjust manually in the graphics settings."

So how far the plants stand is **the Foliage distance row**
(`graphics_settings::foliage_distance`, percent of the reach as first
built, 30 to 400, on the title's Graphics page and in the mission menu;
`MERCS_FOLIAGE_DISTANCE` over it), which a quality level suggests as it
does the render scale:

| | Low | Medium | High | Max |
| --- | --- | --- | --- | --- |
| Foliage distance | 30% | 75% | 150% | 200% |
| Every class stands to | as before the row | as before the row | 468 heights | 624 heights |

- **Up to 100 percent** the whole reach is scaled and each class keeps its
  own share, which is what Low (0.3) and Medium (0.75) were as shares of a
  level: they draw the plants they drew, to the bit (1,685 and 11,080 a
  view on out1scn1 before and after).
- **Past 100** the classes' shares are closed up: by 150 every class
  stands to 1.5 times the built reach for its height, and from there to
  the row's (`foliage::class_share`). The vertex stage's own sink by
  pixels follows it down (`foliage::pixels_at`), so it does not cut a
  plant off first.
- **High takes the nearer step** because High is a fresh install's level
  and what the GTX 960 has been timed at; it is one number
  (`Quality::foliage_distance`).
- **A file from before the row** (0) takes the suggestion of the level its
  other rows make, so a machine kept at Low keeps Low's reach; a custom set
  takes High's, as it took High's share before.
- **A run under no settings** (a self-test, a review, the GTX 960's
  census) draws the reach as first built, so every earlier measurement
  still compares.

A cheaper far ring (cells four times as coarse past the old reach and a
plant of two triangles there) would cut that cost to about a quarter; it
is not built.

### 3. Made once a cell, drawn with no work a plant

The ground is cut into cells by class (32 m for the tufts and knee-high
kinds, 64 m for the ferns and bushes). A cell's plants are made once:
the hash, the field, the scatter's mask (roads, structures), and the
support under each (the relief and the authored sheets, read at run time
through `support::Ground`, so a remade out1 needs nothing rebaked).
They are packed tallest first into 32 bytes a plant and held on the GPU
until the eye is two cells past their reach.

**Off the frame.** The relief's height function costs about 27 µs a
vertex, so a cell reads each vertex under it once, through a store the
classes share, and cells are made by up to four threads that take the
nearest cell the frame still wants. A view waits only for a cell within
60 m of the camera (a map's first view, or a cut): 10 to 32 ms, once.
A cell that comes after that grows its plants in over 0.6 s of the
mission's time, counted from the view before the one that took it, so
past 60 m a cut's cover rises and does not appear, and a gap between
views (a pause, a self-test's stills) leaves it grown. No view waits
for a cell past half its class's reach. A walk's cells are made at
their reach, where their plants are nothing yet, long before they
matter.

**Each frame** the CPU tests the cells in reach against the view and
issues one draw each, with the count of the cell's plants tall enough to
stand at its nearest point (they are held tallest first, so that is a
prefix). The fade, the sway and the blasts' push are computed in the
vertex stage. Nothing walks the plants.

About 110,000 plants are held round the eye, 3.5 MB, and nothing is
placed over the map at load: the meadow's 1.6 million copies, 6.3 s and
290 MB go, as under the carpet.

### 4. One mesh buffer, one material, one cheap shader

The plants are the library's own props (the fanned recipes he accepted),
at two of their levels, laid out corner by corner at one unit of height
in one buffer the vertex stage reads (`dressing::foliage`'s `Library`).
A class's kinds are padded to that class's largest, so any kind in a
cell is the same draw, and a tuft is not drawn with a bush's corners:
4 triangles a plant for the first three classes at the coarse level, 16
for a bush.

Within 30 m a cell draws the fine level (6 to 12 triangles, 48 for a
bush), which slides onto the coarse one over the last two fifths of that
distance by the library's own morph targets, so the two draw the same
shape where the cell changes level.

The shader is its own (`foliage.wgsl`, appended to the instanced
module so it shares the dressing's frame block and atlas): one atlas
read a fragment; the light by the vertex, as the ground at the plant's
foot is lit, darker toward the root; the key light's shadow read once a
vertex at the plant's middle, so a Mech's or a tree's shadow falls
across the cover; the root drawn into the ground's cover colour; the fog
by the vertex. No normal map, highlight, point light or per-pixel shadow
filter.

### 5. A plant's shadow is the plant, laid on the ground

The plants are not drawn into the shadow map. Each cell near enough is
drawn a second time, before the plants, through a pipeline that moves
every corner along the key light onto the ground's plane at the plant's
foot and multiplies the ground by what the key light's loss leaves. The
shadow has the plant's own outline, as sharp as the plant, and sways
with it. It fades out between 0.18 and 0.3 of the plant's reach, by the
same law the cells stop drawing shadows by, so none ends at a cell's
edge and there is no 25 m seam, no ring and nothing to bake. A plant
standing in another shadow casts none.

`MERCS_FOLIAGE_SHADOWS=off` draws none. The comparison with real casters
within 25 m was the carpet preview itself, at `cc372d8c` and before
(`MERCS_DRESSING_CARPET=on MERCS_DRESSING_PLANT_SHADOWS=near`; removed
since).

### 6. Its settings

The Options' *World dressing* density scales the candidates that stand.
The quality levels scale the reach (`dressing::foliage::level_share`):
Medium three quarters, High the whole, Max a quarter more. Low is three
tenths of the reach and six tenths of the candidates, with no shadows.
It draws the ground's layer since the owner asked for "the dry
grass/earthy patches present in the low preset" (2026-11-16; before, its
plants stood in their clumps on the floor as it was, to hold Low at the
meadow's cost: the layer costs Low 0.17 ms on the GTX 960, the table
below). Where there is no shadow map the frame hands the ground its
window itself. The software renderer draws none: a device that takes no
foliage library is handed no cells.

### 7. Levers

- `MERCS_FOLIAGE=off`: none of it; the meadow's grass and shrub layers
  placed over the map as before (ADR 0201). Then nothing here is made:
  no shader constant, module, pipeline, buffer or thread, and the
  dressing's bind group layout is as it was. On unless set off (since
  2026-11-16; before, off unless set on).
- `MERCS_FOLIAGE_GROUND=off`, `MERCS_FOLIAGE_SHADOWS=off`: the ground
  layer and the shadows apart from the plants.
- `MERCS_FOLIAGE_TREAD=off`, `MERCS_FOLIAGE_HITS=off`,
  `MERCS_FOLIAGE_BLASTS=off`: sections 10, 11 and 12 each apart. With all
  three off the plants read no wear at all.
- `MERCS_FOLIAGE_LEAN=off`: the plants upright whatever their ground, as
  before section 13 (the control). `MERCS_FOLIAGE_LEAN=<low>:<stalks>:<bushes>[:<foot>]`:
  the three tiers' shares of the way to the ground's normal, and the
  foot's, in place of the built `1:0.75:0.5:1`. Read once, at start.
  `MERCS_FOLIAGE_LEAN_TRACE=<degrees>` (an instrument): each cell made
  prints its steepest plant's place and ground where that is steeper.
- `MERCS_FOLIAGE_TUNE=`: `earth=r:g:b`, `amount=`, `under=r:g:b`,
  `canopy=r:g:b`, `far=a:b` (the ground layer; compiled in, so read at
  start); `span=`, `dry=r:g:b`, `leaf=r:g:b` (the moisture, section 8;
  `span=0` is the same share of cover everywhere); `reach=` (to 4),
  `classes=0` (every class to the row's whole distance), `pixels=a:b`,
  `root=`, `shadow=`, `sway=` (the plants); `spring=` and
  `burn=` (seconds), `spread=` (the fire's edge, metres a second),
  `flat=` (the share of its height a trodden plant loses), `fire=` and
  `clear=` (the fires' and the clearings' radii over the built) (the
  wear). Looks, each to be shown him, none derived.
- `MERCS_SELFTEST_ACT=<second>:<throttle>,<turn>,<pan>,<tilt>,<fire>[,<weapon>];...`
  (an instrument): a self-test's held inputs changed at those seconds, to
  walk into cover, stop, fire at the ground and watch it.

### 8. Lush parts and dry (the owner on the build's stills)

The owner, 2026-11-15: the shares of cover and earth "are looking pretty
good", and they could vary across a map, "some parts of the ground being
more lush and full of life and other parts being drier and mostly bare
earth/dirt and perhaps the foliage that is present in the more barren
areas could be more tan than green".

**A moisture** over the ground, 0 dry to 1 lush
(`mercs_dressing::foliage::moisture`): four sines with wavelengths of
690 m to 1.3 km, so a lush or a dry part is a few hundred metres across,
each a whole number of cycles in 7.68 km, so the pattern does not repeat
within a map. About a fifth of the ground is wholly dry and a fifth
wholly lush. The placement computes it in `f64`, the ground's shader
from the eye's place modulo the 7.68 km (in the bake's thinning's row),
so no world coordinate reaches the shader here either.

What it moves:

- **Where the cover begins** in the cover field, by a tenth either way
  (`GroundLook::span`): about three quarters of a lush part is covered
  and a quarter of a dry one. The ground's shader and the placement move
  it alike, so the plants still stand on the cover. A wholly dry part
  also stands six tenths of its candidates; from the middle of the
  moisture up every candidate stands, so the average ground is as dense
  as the ground he approved.
- **A plant's colour.** Each plant carries how dry it is (the spare byte
  of its colour): none from the middle of the moisture up, so the plants
  of average ground are as green as the lush ground's, rising to tan
  where the ground is wholly dry (its own brightness in `GroundLook::leaf`,
  0.85 of the way at most).
- **The far cover's colour** on the ground, by the same law
  (`GroundLook::dry`), so a dry part's far field is tan where its plants
  were.

### 9. The dust in the ground's colour

The owner, the same day: the dust thrown up by a Mech's footsteps was
"still a bright green even when the steps are on the earthy ground".
Every dust plume, footstep's kick and shock ring took the map's one
ground colour, the floor image's mean. Where the foliage draws the
ground, a plume that carries that colour now takes the ground's colour
at the place it rises (`Dressing::dust_over`, applied to the view's
plumes just before they are drawn): the earth's, and three tenths of the
way to the cover's colour over cover. The clods and the craters' dirt
are not changed here (the craters' dirt is drawn by the ground's shader
from the albedo the layer has already coloured).

### 10. Trodden flat, and springing back

The owner, having flown the build (2026-11-16): "when stepped on, could we
have foilage flatten for a while and slowly spring back up over the next
20 seconds or so?", and two more (sections 11 and 12). He called them "a
few small changes"; the look, the moisture and the dust stand as built.

**What the cover has been through is kept as times, over the ground.** A
plant has no state a frame can change: its cell is made once and held on
the device (section 3). So the state lies over the ground instead
(`mercs_dressing::wear`), in the cover field's own texels, half a metre
each: a texel holds **when it was last trodden** and **when it caught
fire or was cleared**. The plants' vertex stage reads the texel under a
plant's foot (`foliage.wgsl`, `foliage_place`) and makes the pose from
the frame's clock, so nothing is written while a plant springs back or
burns. Only an event writes: the few 16 m blocks a footprint, a crater
or a blast's ring touches.

- **For the plants**, a texture of the foliage's own group (binding 2,
  two `u16` a texel, 1,280 a side, no levels, 6.5 MB), read with
  `textureLoad` and never filtered. A stamp counts tenths of a second
  from a zero the client moves up on a long mission; 0 is never.
- **For the ground**, the green and blue channels of the window the
  field's table already rides in (they were copies of the red): how bare
  and how charred. `terrain_ground.wgsl`'s `foliage_cover` takes them
  from the sample it already made, so cleared ground shows its earth and
  burnt ground its char under the plants.
- **Kept by place, shown by window.** The record is kept by the ground's
  true blocks for the whole mission. The device holds a torus of 40 by 40
  blocks about the eye; a slot shows the one true block of its residue
  nearest the eye and is written again when the eye's walk brings another
  into its place. So a stamp is never seen 640 m from where it was made
  (the field repeats there; the wear must not), and a place burnt and
  left is burnt when the player comes back. The wear is read to 290 m
  from the eye and no farther: past that the plants stand and the ground
  is as it grew. The owner took this over the alternative, every burnt
  patch also drawn a wrap away.

The alternative weighed was a short list of discs in the cell's block,
looped in the vertex stage as the blasts' push is: no texture and no
window, but a busy fight makes more discs than a loop holds, and a loop a
vertex is what cost the GTX 960 in the first build. The texture's read
costs nothing that shows (the table below).

**Underfoot.** Each foot that comes down (the footprints' sole, ADR 0200,
followed for the foliage whether or not the floor takes a print) stamps
its sole and 60 cm round it. A plant there is pressed down at once,
splayed along its own turn, and keeps **a quarter of its height** (the
owner: "leave them about a quarter of their height"; pressed flatter it
read as bare ground from the chase camera); it stays down for five
seconds and rises over the next fifteen. A vehicle on the ground stamps
its box each metre it drives (the owner agreed; not the flyers).

### 11. Weapons fire: cleared and thrown aside, or set alight

The owner: "when hit with weapons fire, could we have the foliage be
destroyed? I'm thinking that it could be throwing pieces of foilage aside
when blasted by missile or autocannon fire and clear away to reveal the
craters left by the weapons, or in the case of laser fire, setting the
foilage alight within a circular radius around the laser impact site and
burning to the ground over the following 20 seconds or so?"

- **A crater clears the cover about it** (ADR 0125's: an LRM's, an SRM's,
  an AC/10's and AC/20's, a PPC's, a Gauss slug's, a torpedo's, Arrow
  IV's): a disc 1.6 times the bowl's radius and 60 cm, its rim ragged by
  the texel. The plants in it are gone within a quarter of a second, the
  ground under them bare, and the crater draws its own scorch and dirt.
  A small autocannon's burst (an AC/2's, an AC/5's), which leaves no
  crater, clears as a crater two fifths of its fireball's width would.
- **The pieces thrown aside** are the debris's (`debris::Surface::Cover`):
  scraps of leaf 12 to 45 cm, in the leaves' colour at that place (tan
  where the ground is dry), thrown up and outward from all over the
  clearing, tumbling, and lying flat where they come down, as a hit's
  clods do. As many as the cover that stood there: 0.45 a square metre,
  3 to 28 a clearing, and none where nothing stood or it had already
  gone.
- **A laser's hit on the ground sets a disc alight**: 4 m in radius for
  a large laser, 3 m for a medium, 2.2 m for a small. A flamer's or an
  inferno's fire on the ground lights 3 m (the owner agreed). The fire's
  edge runs out from the hit at 1.5 m a second, each texel catching a
  moment sooner or later, so it spreads and does not appear. A burning
  plant chars from its tips down behind a band of ember, stands black,
  and from eleven seconds sinks to nothing by twenty; the ground under it
  chars and bares as it goes. Flames (the fire plumes the burning trees
  use) stand over the burning cover, one to about 9 m², 2 to 12 a fire
  and 32 at most at once (past it the oldest go out; the plants go on
  burning), each over cover that stands and only there.
- Every hit lights or clears, by the owner's word; a long fight burns a
  great deal of a field.

### 12. An exploding Mech or vehicle

The owner: "An exploding mech or vehicle in a patch of foliage should
also blast the nearest foliage aside and set other nearby foliage within
a circular radius of the explosion on fire."

A death (the explosion drawn for effect 13) within 12 m of the ground
clears a disc half its fireball's width in radius (7 m), throws its
pieces as a crater does, scorches the ground it bared, and lights a ring
from there out to 1.3 times the width (18 m), the fire running outward
from the blast. The blasts' push (the trees', `dressing::blast_push`)
already shoves the plants round it and lets them spring back.

**Presentation only.** None of this is read by the simulation, the AI or
collision, and nothing goes over the wire: each client draws the wear of
the events it already draws, so two players see the same clearings and
fires only as far as they saw the same hits.

### 13. A plant leans with the ground it stands on

The owner on checklist 25 (2026-11-21): "our foliage details all point
directly upward irrespective of the slope of the ground that they're
place on top of, so we might need to make a modification to that to have
our foliage details place relative to the ground normals that they're
placed upon or something similar."

The scatter's props already did: every copy that is not a tree takes its
support's normal as its up (`dressing/placing.rs`), so on every other
biome the tufts and shrubs follow their ground and the trees stand
upright. The foliage took the grassland's grass and shrub layers over and
placed each plant upright in its vertex stage. Its record already held
the ground's normal under the plant (for its light and for the plane its
shadow is laid on), and two bytes spare after it.

Those two bytes are now two shares, 0 to 1, and `foliage_place` places a
plant's corner by them:

- **its foot** (the second): how far the plant's foot plane, the `x` and
  `z` of its mesh, is laid on the ground's plane, by the least turn that
  takes `+y` to the ground's normal. 1 for every kind: the foot lies on
  the slope, so no root shows in the air on the downhill side and none is
  buried on the uphill one. Upright, a plant half a metre across on a 30
  degree slope hung 14 cm clear of the ground downhill and stood as deep
  in it uphill;
- **its axis** (the first): how far the plant's own `+y` turns toward the
  ground's normal. By the kind's tier (`mercs_dressing::foliage`'s
  `LEAN_TIERS`): **1 for the low cover** (the short grasses and tufts,
  the rosette, the weed, the flowers and both ferns: blades and fronds
  that fan from the foot, which read as lying with their ground, and as
  the scatter's tufts follow theirs); **0.75 for the stalks** (thistle,
  seed and tall grass, flower spikes, dock: knee-high stems that reach
  for the light); **0.5 for the four bushes** (a shrub's foot follows the
  slope and its body grows more upright than its ground). The foliage has
  no trees: they are the scatter's props, and stay upright.

With the foot wholly on its ground and the axis short of the normal the
plant is sheared, not turned: it stands on the slope and grows up from
it. With both shares 1 it is turned whole. With both 0 the corner is
`foot + stood * tall` to the bit (1 and 0 multiply exactly), which is
`MERCS_FOLIAGE_LEAN=off`. A plant stands only on ground under 30 degrees
(`dressing/carpet.rs`), so none leans further.

What rides on the placing is unchanged and follows the plant: a trodden
plant is pressed in its own frame before it is placed, so it lies flat
along its slope; cleared and burning plants scale as before, by the
stamps under the foot; the root's ground colour (ADR 0206's plants drawn
into the ground) goes by the mesh's own height, so it follows the foot's
plane; the plant's shadow is each placed corner carried along the key
light onto the ground's plane at the foot, the same plane, so the foot's
corners, now on that plane, do not move; the light is the ground's at the
foot, as before.

**Cost.** The record keeps its 32 bytes and nothing is done a frame on
the CPU: the shares are packed when a cell is made (a table read a
plant). The vertex stage takes two square roots, a division and nine
multiplies more a corner. **Presentation only**: nothing the simulation
reads, so no `RULE`; Enhanced only, as the foliage is.

**Shown and checked** (2026-11-22, `notes\foliage-lean.md`). On out1scn1
with the terrain made anew and the cover on its sheets, 46% of the plants
stood over a review's views stand on ground steeper than 5 degrees, a
quarter of those on sheets; on bet1scn1 46%, all on the relief. Stills of
a crater's apron, a mountain's flank and bet1's relief, upright against
leaning, are on one sheet
(`<lane-scratch>\foliage-lean\sheets\foliage-lean-contact-sheet.png`).
A shading review's single views do not repeat with the foliage on (its
clock stands still, so a cell that comes late from its maker never grows
in, and which come late is the threads' timing); a review's clip steps
the mission, and from its fourth frame on the base build repeats itself
to the pixel. There, on three cameras, the lever off is the base to the
pixel (15 frames of 15) and the lever on differs by 0.8 to 1.4 million
pixels a frame. The cells' making took 1.08 to 1.40 ms a cell of their
threads with the lever off, on and in the base alike: the runs' own
spread hides whatever the two bytes cost.

### 14. The big ferns and the bushes are drawn whole at every distance

Amended 2026-11-24 (`fleet/fixes-31`). **Built, unflown.** The owner, of
flight build 30: "the big ferns and bushes that only emerge from the ground
gradually as the player approaches at about a 10 meter distance, these need
to be fixed and should not grow in as they do currently. I suspect it may
be LOD." (His first note of it was taken for the plants' reach, and the
Foliage distance row was the answer to that; of the row: "Keep the slider
though, It's still handy to have.")

It is the two levels of section 4. The fine level morphs onto the coarse
over the last two fifths of 30 m, 18 to 30 m from the eye, a fixed distance
no setting moves. The library's coarse level does not reshape a plant: it
drops cards, and a dropped card sinks to a point on the ground. A large
fern (class 2, `fern_large`, 0.8 to 1.4 m tall and about 6 m across as
drawn) keeps two of its three fronds, and the third's tip travels 3.3 to
9.9 m; a bush (class 3) keeps 8 of 24 leaf cards, the rest shrinking to
their feet. Walked toward, each grew a frond out of the ground.

Classes 2 and 3 are now drawn whole: the fine level's corners in both
regions, each corner's morph target itself (`dressing/foliage.rs`,
`WHOLE`, `unmorphed`). No change to the shader, the device, the library or
its cache; no draw more. `MERCS_FOLIAGE_WHOLE=off` is the two levels as
they were, and a list of classes (`1,2,3`) names others: the knee-high fern
of class 1 has the same build at a smaller size and was left as it was in
build 31 (below: whole from build 32).

- **Seen**: his own out1scn1 flight replayed both ways (the 150 checkpoints
  matched each time), stills at nine moments: the two differ wherever a
  large fern or a bush stands past 18 m, by up to 63,198 pixels of a frame
  (`<lane-scratch>\fixes-31\look\ferns-whole-compare.png`).
- **The cost**: past 30 m these two classes draw three times their
  triangles (12 for 4 a fern, 48 for 16 a bush). **On the GTX 960**
  (2026-11-25, out1 and out1-hill, two runs of 20 s a variant, the lever
  off against the default): 0.30 to 0.38 ms of GPU a frame at the 960's own
  Foliage distance and 0.66 to 0.71 ms at High's 150%, all of it in the
  props' row; the CPU does not move.

**The knee-high plants too** (amended 2026-11-25, `fleet/fixes-32`; built,
unflown). The owner flew build 31: "this completely resolves the problem
for the ferns", and "the smaller size frond (there's more than one design
also affected) should also get the same fix"; "a few of the smaller bushes
and plants have the same issue". Read from the cached library: **every
kind of classes 0 and 1 drops cards at the coarse level** but two of the
thistle's three variants. Class 1's `fern`, `dock` and `grass_tall` are
three cards of which one sinks, the fern's tip travelling 0.9 to 4.7 m;
class 0's tufts and rosettes lose 1 to 4 of 3 to 6 cards, by 0.3 to 2.6 m.

Class 1 was made whole first (`WHOLE`) and class 0, four times the plants,
left for him to choose. Shown the three looks and their cost, the owner
(2026-11-25): **"whole."** So every class is whole and no plant draws its
coarse level. On the GTX 960, the same census, each step against the one
before:

| | At the 960's own distance | At High's 150% |
|---|---|---|
| class 1 whole | +0.07 to +0.19 ms | +0.38 to +0.44 ms |
| class 0 whole as well | +0.02 to +0.14 ms | +0.50 to +0.82 ms |

Against build 31 that is +0.09 to +0.33 ms of GPU a frame at the 960's own
Foliage distance and +0.94 to +1.20 ms at High's.
`MERCS_FOLIAGE_WHOLE=2,3` is build 31's look, `1,2,3` leaves the tufts on
their two levels, `off` is the levels as they were.
His own out1scn1 flight of build 31 replayed three ways, every checkpoint
matched each time: the stills differ by 0.5 to 3.5% of their pixels at each
step (`<lane-scratch>\fixes-32\look\plants-whole.jpg`). A still does
not show a card growing; that is to fly.

## Measured on the GTX 960

The R2, bet1's city flight (the owner's recording replayed), the GPU's
frame by its timers, two runs a variant, mirrored, agreeing within
0.02 ms (`<lane-scratch>\foliage\r2\20261115-234948-mp1`, the build
of `99809f7f`, with the moisture):

| | GPU frame | props row | shadow map | ground row | CPU, all props | placed | commit |
| --- | --- | --- | --- | --- | --- | --- | --- |
| meadow (`cc372d8c`) | 13.06 | 0.42 | 0.67 | 6.09 | 1.71 | 6.39 s | 948 MB |
| carpet preview | 14.21 | 1.35 | 0.75 | 6.23 | 3.98 | 0.85 s | 656 MB |
| **foliage** | **13.95** | 1.11 | 0.64 | 6.33 | 1.25 | 0.85 s | 658 MB |
| foliage, no shadows | 13.76 | 0.93 | 0.64 | 6.33 | 1.24 | 0.86 s | 658 MB |
| this build, lever unset | 13.08 | 0.42 | 0.67 | 6.10 | 1.71 | 6.39 s | 949 MB |
| foliage at Low | 7.34 | 0.33 | none | 2.44 | 0.57 | 0.85 s | 658 MB |
| meadow at Low | 7.28 | 0.27 | none | 2.45 | 0.68 | 6.38 s | 949 MB |

20,115 plants in 246 cells a view at High, 2,223 in 44 at Low: the
flight crosses ground a little on the dry side. Before the moisture
(`1915688d`, the same share of cover everywhere) it was 14.04 ms and
24,350 plants; the moisture's four sines cost the ground 0.08 ms. The
field's table is made in 160 ms while the map loads; the first view
waits 18 ms for its near cells, once. At Low the foliage is 0.06 ms of
GPU over the meadow and 0.11 ms of CPU under it; the whole frame is the
same (11.86 against 11.84 ms). Medium, measured on an earlier build of
the same plants: 10.86 ms against the meadow's 10.26; a quarter of the
density 13.23 against 12.97.

**With the wear, on by default, the carpet removed** (`6e6543bc`,
2026-11-16; the same flight, two runs a variant, mirrored,
`<lane-scratch>\foliage\r2\20261116-040643-mz2`; the first two rows
are `cc372d8c`'s exe in the same run):

| | GPU frame | props row | ground row | CPU, all props |
| --- | --- | --- | --- | --- |
| meadow (`cc372d8c`) | 13.09 | 0.42 | 6.09 | 1.67 |
| carpet preview (`cc372d8c`) | 14.20 | 1.35 | 6.23 | 3.92 |
| **foliage (nothing set)** | **13.90** | 1.12 | 6.26 | 1.27 |
| foliage, the three wear levers off | 13.90 | 1.11 | 6.26 | 1.25 |
| `MERCS_FOLIAGE=off` (the meadow) | 12.87 | 0.42 | 5.88 | 1.73 |
| foliage at Low, its ground layer on | 7.45 | 0.34 | 2.53 | 0.57 |
| meadow at Low (`cc372d8c`) | 7.28 | 0.27 | 2.45 | 0.70 |

- **The wear's read costs nothing that shows**: the frame is the same
  with the three levers off (the plants then read no texel). That flight
  has 16 footfalls and 15 clearings in it.
- **Low's ground layer** costs 0.11 ms over Low without it (7.34 above);
  Low is 0.17 ms of GPU over the meadow at Low, the whole frame 11.96 ms
  against 11.87.
- **Fires.** The Mech blown up in cover (12 flames, 28 pieces thrown):
  15.16 ms against 15.17 with `MERCS_FOLIAGE_BLASTS=off`; the explosion's
  own plumes are 4.9 ms a frame for the twelve seconds after, either way
  (`r2\20261116-023642-f1`). A laser's fire faced from the cockpit, three
  flames in view: the plumes' row 0.095 ms against 0.010
  (`r2\20261116-041739-gz2`), **about 0.03 ms a flame in view**. So the
  fires hold 32 flames at once: faced close, all of them would be about a
  millisecond.
- **The ground's shader answers to its shape on that card.** Taking the
  carpet's baked shadows out of it (lines behind a test that was never
  true) raised the ground's row from 6.09 to 6.84 ms, with the foliage
  and without. Read from a file and timed a variant at a time
  (`r2\20261116-034738-x1`, `r2\20261116-035416-x2`), any write to the
  shadow's visibility after its lookup brought it back; it is now held
  to 1 there, which it never passes, and the row is 5.88 ms: the meadow
  under `MERCS_FOLIAGE=off` is 0.2 ms faster than `cc372d8c`'s. The line
  carries a comment; time the row there before changing it.

The first build was 16.80 ms. What each step took off is in the notes:
the field as a texture (1.45 ms to 0.12), a class's kinds padded to
their own class, the ferns and bushes apart and no cell over 64 m, and
the tufts' shorter reach.

## Consequences

- The grassland's ground changes character under the lever: earth
  between the cover instead of grass everywhere. That is the reference's
  look and the largest part of the difference; the owner chose it on the
  first stills, and it keeps its own lever.
- The relief ground alone takes the layer. Plants stand on authored
  sheets, but a sheet keeps its own colour under them. bet1, out1 and
  rev1 stand on the relief; if out1's remade mountains are sheets with
  cover on them, the sheets' shader needs the same read.
- A plant's shadow falls on the ground only, not on other plants or on a
  Mech's foot, and where two overlap the ground is darkened twice.
  Inside a clump the plants hide the ground; the cover colour carries
  their shade.
- The plants take no point light: a blast lights the ground under them
  and not them.
- The cover field repeats every 640 m. The patches' layout repeats with
  it; the plants on them do not (their hash is the map's own), and the
  moisture over it does not within a map (section 8).
- Where a mission starts is as lush or as dry as the moisture makes that
  place: rev1's start stands in a wholly dry part.
- The carpet is removed (2026-11-16, on the owner's word): its selection
  by rank, its baked shadows (`dressing::plant_shade`, the ground
  shader's reader of them), and the levers `MERCS_DRESSING_CARPET`,
  `MERCS_DRESSING_CARPET_TUNE` and `MERCS_DRESSING_PLANT_SHADOWS`. What
  the foliage stood on stays under the generator's name
  (`dressing::carpet::Carpet`, `mercs_dressing::scatter::carpet`: the
  kinds, the mask, `foliage_cell`), and the window's texture, binding and
  frame rows keep the bake's names (`PlantShade`, `plant_shade_map`).
- The wear (sections 10 to 12) is each client's own picture. It is kept
  for the mission and shown within 290 m; a mission begun again starts
  clean. It takes no light of its own: the flames are plumes, and a fire
  at night lights nothing round it.
- The plants take the wear only where the foliage draws (the relief
  ground's cover). A tree, a shrub of the scatter's or a rock is broken
  and burnt by the dressing's own rules (item 10), as before.

## Evidence

In `notes\foliage.md`: the first stills the design was chosen on
(`<lane-scratch>\foliage\look\proto-2\`), the five censuses, and
the identity of the lever unset and of Classic with `cc372d8c` in RGB.
The stills and clips of the build against the reference and the two
controls are listed there as they are made.

For sections 10 to 12 (the notes' *Second session*): clips of each, with
its lever off beside it, staged in out1's lush part
(`<lane-scratch>\foliage\clips\wear-fa1979be-<what>-out1scn1.mp4`:
`tread`, `laser`, `lrm`, `death`, and `<what>off`); the identity of
`MERCS_FOLIAGE=off`, of Classic and of a desert map with `cc372d8c` in
RGB; the single player's replays and soak; and the GTX 960's censuses
above.
