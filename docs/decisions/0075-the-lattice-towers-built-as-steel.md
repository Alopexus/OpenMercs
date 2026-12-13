# ADR 0075: Under Enhanced, mcc1's and mcc2's lattice towers are built as steel

- Status: **Built**, 2026-10-21, wave 5's V13; unflown. The number is a
  placeholder until integration. **No `RULE` byte and no stored setting**:
  drawing only, by the flight's look (Enhanced builds the steel, Classic
  keeps the keyed image) and one lever; nothing the simulation reads, no
  recording's replay, no collision.
- The owner's words, his Q16 of stage 8 (design review notes,
  "2026-10-20"), of the towers V12 drew as see-through lattices with the
  archive's keyed image: "fine for classic, lets redo the lattice for
  enhanced, perhaps with real geometry to get a better look as the lattice
  image was a cheap solution for era computers, while we can do a bit better
  now." His flights draw the archive's world assets
  (`MERCS_WORLD_ASSETS=original`), so the steel must reach a flight with
  that setting.
- Amends [ADR 0064](0064-the-rotor-spins-down-and-the-world-s-class-2-faces.md)
  section 3 and its Consequences ("a class 2 world face casts no modern
  shadow"): under Enhanced the towers' lattice is no longer a class 2 face
  but steel, which casts one. Draws through
  [ADR 0049](0049-world-assets-remade.md)'s substitutes (W4).

## Context: what the archive draws (measured first)

Step 1's sheets and frames are on the share
(`imports/remake/world/v13/look-1`): the three models, both images 1:1 and
enlarged, each lattice face unwrapped with the image laid on it as the
renderer lays it, and the towers as the base build draws them in mcc1scn1
(day) and mcc2scn1 (night, and under the stand-in daylight).

**The towers.** mcc1scn1 places one control tower (`MCC1ARE3`), mcc2scn1
two (`MCC2ARE2`, `MCC2ARE4`, the second turned 270 degrees), each three
placements: the standing tower `S_ATFBSI` (#3 or #4, a `GT` target, "Control
Tower" / "Con Tower"), its stump `SAATFBSI` (#2 or #3, kind 7, shown when the
tower is destroyed) and seven thrown parts `SCFTFBSI` (#7 or #10, attached
to the stump). The standing tower's drawn block (`s-1tfbsi_1`; its far
alternative is never drawn) is a frustum of four lattice panels, **51.63 m
tall, 40.8 m square at the ground and 29.3 m at the top**, under the tank
(11 faces, `0x54C4`/`0x54C5`, kept as they are) and its pipe, each panel
drawn twice: an outer face and a reversed twin 5 cm inside it whose texels
run the image twice up the panel. The stump is 14 crumpled triangles, the
parts 83 faces in seven lumps; 105 lattice faces a tower in all, word
`0x24C6`, channel `0x1C6`.

**The image.** `0x1C6` binds one 64 x 64 keyed image here, `M1TWLEGS` on
mcc1 (a dark red-brown, its painted texels' mean `[37, 21, 22]`) and
`UTRWLD13` on mcc2 (`[46, 33, 20]`), the same alpha texel for texel, 55.5%
clear (the 8-bit archive binds its own `STRWLD13`, another drawing, which
this client never reads). It is a trapezoid frame narrow at the top row,
an X drawn corner to corner of the trapezoid, and a horizontal through the
crossing (rows 25-27). Mode 2: the face's texels are rebased on their
lowest `v`, so **the image lies upside down on the panel** (its narrow end
at the panel's wide foot) and wraps a texel sideways: drawn, the panel
shows a top bar (1.6 m), a bottom bar (0.9-1.7 m), a horizontal 2.55 m deep
whose middle is 0.43 of the way up, the X from the panel's top corners
down onto the feet, and legs that are a thin band (1.4-2.4 m) at the top and
widen below about 23 m into wedges 3.1 m wide 21 m up, 3.6 m at 16 m, 4.8 m
at 10 m and 6.0 m at 5 m. Members are 2.2-2.7 m across. The base build
draws the panels keyed, with no shadow (ADR 0064).

## Decision

### 1. Built at load in Rust from the archive's own faces, not a Blender package

`mercs-client`'s `lattice_towers` builds the steel when the mission loads,
from the decoded `POLY` and the image's measured bars, and hands it to the
GPU world as [ADR 0049](0049-world-assets-remade.md) substitutes: a
substitute for every drawn block that carries a lattice face, at every
placement the world drew, proved against the world's faces to the bit
(`world_assets::block_runs`), wearing the block's other faces as the archive
draws them and the steel last. Why not a Blender package: the owner flies
`MERCS_WORLD_ASSETS=original`, which reads no package; a package for three
`POLY`s would need its own finding and shipping path and its own geometry
key check for nothing the archive's faces do not already say; the geometry
is a few hundred boxes a tower, every one of them a function of a face's
corners and texels and a table measured from the image; and the substitutes
already carry everything the towers need: the destroyed form's reveal, a
thrown part's flight and carry, the frustum cull, the reach census and the
modern shadow pass. Nothing is written to disk and no asset is committed.

### 2. The standing tower as a structure

A drawn block whose lattice faces hold four outer panels about a vertical
axis (`frustum`: two corners at the lowest height and two at the highest
each, the outermost of each side, the reversed twins left) is built as a
structure whose outer surfaces lie in the archive's panel planes, so its
silhouette is the archive's:

- **four L-angle legs** on the frustum's edges, a flange in each panel's
  plane 0.45 m thick, 2.2 m across at the ground tapering to 1.5 m at the
  top; below 24 m each flange widens into a **gusset foot**, 7 m across at
  the ground (the archive's wedges); the second flange starts behind the
  first, so no two faces share a plane;
- on each panel **a top ring** (1.6 m, flush with the top), **a bottom ring**
  (1.3 m, on the ground), **the X** from the legs under the top ring down
  onto the feet 6.2 m in from the corners (2.3 m across), and **a mid ring**
  (2.5 m) through the X's crossing, about half way up; each a T section, a
  flange 0.35 m thick in the panel's plane and a 0.9 m stem behind it, each
  kind set back behind the one before it (legs, rings, mid ring, one
  diagonal, the other), so no two members' faces coincide;
- every corner held between the ground and the top, so a member set back
  behind a leaning panel does not reach under the ground or into the tank.

640 triangles a tower (four legs, twenty braces), in place of eight keyed
faces.

### 3. The stump and the thrown parts as the image's bars

Every other lattice face (the stump's 14, the parts' 83, and a standing
block that holds no frustum) is built as **its image's bars**: seven
centrelines measured on the 64 x 64 image (the top and bottom bars, the
horizontal, the frame's two sides, the X; `BARS`), laid on the face
through its own texels as the game normalises them (mode 2), tile by tile,
fan triangle by fan triangle, clipped to the face, each a box 0.35 m deep
behind the face as wide as the face stretches the bar (held to 0.25-3 m).
A crumpled panel shows bent, broken members where it showed their picture:
the stump 2,880 triangles, the parts 5,016, drawn only once the tower is
destroyed.

### 4. Painted steel

Every member wears **the face's own keyed image with its clear texels
filled**, ring by ring, from their painted neighbours (`painted_steel`):
opaque, mode 0, the archive's colour and its weathering texel for texel,
appended once to the mission's images, laid along each member 8 m a repeat
from a per-member offset. Enhanced filters, mipmaps and lights it as the
rest of the world (one flat term a triangle from its own normal, the
mission's own light).

### 5. Where it applies

Enhanced only, by the flight's look: **Classic keeps V12's keyed faces**,
as the owner said. `MERCS_WORLD_LATTICE=keyed` keeps them under Enhanced
(the control). The GPU world draws the steel; the CPU stage, which draws no
substitute, keeps the keyed faces (the load log says so). A remade package
of a tower's `POLY` (none exists) would be drawn in the steel's place.

## Consequences

- **The towers cast a real shadow** under Enhanced, from the modern shadow
  pass, where the keyed faces cast none; Classic's frames are unchanged.
- The picture changes only where a tower is in view, Enhanced, GPU world
  (V13's review cameras: every other view, every self-test frame of sig2,
  mcc1 and mcc2, Classic, the CPU stage and the lever are the base's to the
  pixel). The load log: "lattice: 3 placements' lattices built as geometry,
  105 keyed faces in place of 8536 triangles of painted steel" (mcc1scn1;
  mcc2scn1 6, 210 and 17,072).
- Collision is unchanged: a structure collides with its box measured from
  the archive's vertices, as before (ADR 0049 section 4); a shot passes
  between the members where the box says it stops, as it did through the
  keyed panels.
- No simulation change: the standard run's replays, the soak and the fights
  are untouched.
- Cost, counted by L13's reach census on every review camera that sees a
  tower: **the same number of draws** (the tower's placement moves from the
  archive's placements to the remade structures) and **624 more triangles**
  a standing tower (658 remade, the steel's 640 and the tank's 18, for the
  archive placement's 18 and the stage's 16 keyed triangles). A destroyed
  tower's stump and parts are 2,880 and 5,016 triangles; all three are held
  on the device from load (8,536 triangles a tower) and drawn only as the
  archive's would be.
