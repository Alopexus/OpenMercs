# ADR 0049: The world's own assets remade in Blender, keyed by name and geometry

- Status: **Proposed**, 2026-10-03, drafted with W3s (the terrain sheets'
  detail pass) in wave 2 of the Enhanced world and VR batch
  (the plan, stream W). **Packages are
  built and nothing uses them**: sig2scn1's five structures and their wrecks
  (W3, [detail.md](../world-assets/detail.md)) and its nine terrain sheets
  (W3s, [sheets.md](../world-assets/sheets.md)) are on the share. Nothing
  collides with them until W5. Unflown.
- **W4** (wave 2, stage C), built, **not yet flown**: the GPU world draws
  the packages in place of the original's faces at every placement,
  standing and destroyed, behind `MERCS_WORLD_ASSETS=remade`, off by
  default ([drawn.md](../world-assets/drawn.md); section 6). The geometry
  key moved to `mercs_assets::geometry_key`.
- **W5** (wave 3, stage A), built, **not yet flown**: under the ground
  relief rule, with `MERCS_WORLD_ASSETS=remade`, a remade sheet takes its
  original's place in the support and the scenery, in chunks, and the
  flight records which (section 7;
  [collision.md](../world-assets/collision.md)). By default a remade sheet
  is drawn exactly where the flight collides with it (the owner's answer 7
  to wave 2: the carved sheets draw only with ground relief on).
- Departs from the original: it draws geometry the archive does not carry in
  place of the archive's own blocks. Extends [ADR 0043](0043-remade-mechs.md)'s
  package convention (a remake filed by name and a hash of the original's
  decoded data, never by an archive number) to world blocks.
- Builds on [ADR 0048](0048-ground-relief.md): a remade sheet's collision
  changes only under its relief rule, and its border meets the relief's
  floor.
- Enhanced only, as all the owner's world requests are; Classic stays the
  original.

## Context

**The owner's item 5** (2026-10-02, with his answer 10): every hand-built
terrain sheet given a proper look and more geometry where it suits, and the
structures (buildings, walls, Mech bays and the rest) a detail pass, using
Blender through its MCP server. His answer 10 of wave 1 (2026-10-03): the
structures as W3 built them, to be taste-tested in game against the Mechs.

**What the original collides with is its own geometry**, read in both
simulation builds. One dispatch serves shots, the AI's probes and an actor's
own collision solver
(collider dispatch): a table
of three pointers per node kind, a point test, a swept test and a support
query.

| | 16-bit `mercsw.dll` | 8-bit (unpacked) |
| --- | --- | --- |
| the table | `0x1008FAF0` | `0x1006E9B0` |
| kinds 0 and 1: one box, measured once from the node's own vertices (W3) | swept `0x10017F60`, box `0x10019E70` | swept `0x10011010`, box `0x10012700` |
| kind 5: the sheet's own faces, through a tree at node `+0x4C` | swept `0x100183D6` into `0x1001AAA0`, which recurses through `0x1001AC96` and tests each face at `0x1001AC7B` with `0x10019109` | swept `0x10011370` into `0x10012EC0`, which recurses through `0x10013040` and tests faces at `0x10013004` with `0x10011DB0` |
| the face test kinds 2 and 7 use | `0x1001855C` calls `0x10019109` | `0x100114B0` calls `0x10011DB0` |
| the support query's column | kind 0 `0x10017E21`, kind 5 `0x100183F8`, every other kind none | kind 0 `0x10010F00`, kind 5 `0x10011390`, every other kind none |

So in both builds a sheet's collision is its own faces, by the same per-face
test as a face set, and a sheet is ground (it carries the support entry) where
nothing but kind 0 also is. A remade mesh handed to the simulation would
change where a shot stops and a Mech stands; drawn alone, it changes nothing
in play.

**The floor is flat** and the relief is zero over every sheet's footprint
(ADR 0048: the sheets are masked with no clearance, `MaskRules::V1`). **A
sheet's block is shared**: sig2scn1's eight canyon walls and its hill are the
same resources in sig3scn1 and sig4scn1, whose reliefs have other seeds.

## Decision

### 1. Blender, headless and committed

The archive's blocks go out as glTF in their own placement axes
(`mercs-remake world-export`, W2, proved to round-trip every one of the
1,030 blocks exactly). The detail passes run headless,
`blender -b --python <script>`, from committed scripts and recipes
(`tools/remake/world_structure_detail.py`, `world_sheet_detail.py`,
`world_detail/*.json`), so every package can be rebuilt; a second run of
W3s's pass writes every package byte for byte the same. The Blender MCP is
for interactive work and review, one worker at a time.

### 2. Keyed by `POLY` name and geometry key

A package is filed under `packages/<poly>-<first 16 digits of its key>/`
and carries the `POLY` name and the full **geometry key**
(`mercs_assets::geometry_key`, which `world_export` re-exports; it moved
below both the tool and the client in W4: SHA-256 over the block's decoded positions,
texels, faces, bindings, chain and linkage; [detail.md](../world-assets/detail.md),
*The key*). No archive number. A loader that finds no package for a block,
or one whose key is not the archive's, draws the original.

### 3. Materials by pixel key

Every material slot is named by its image's pixel key (stream T's
`mercs_texgen::pixel_key`). A package carries **no images**: the client
binds the player's own image, or stream T's remake of it, by that key. The
original image is the placeholder albedo in the review `.blend` files only.

### 4. Structures inside their boxes (W3)

Every cut goes inward from the original surface and stays within the
original's collision box (tolerance 0.01 m, one archive unit;
`mercs-remake world-box-check`). The collider stays the box **measured from
the archive's geometry**, never from a remake (the box is a measurement of
whatever vertices the node holds, in both builds). Structures collide as the
original's in every case (W5).

### 5. Terrain sheets under the relief rule (W3s)

- **The border is the original's.** Every open edge and every edge on the
  floor is pinned; an edge on the border is only split at its midpoint, so
  the remade border is the original's polyline. Where it lies on the floor,
  the relief there is zero at every strength and in every scene, so the
  sheet and the floor round it meet with no seam. **Zero is the only height
  a shared block's border can meet in every scene that places it**, which is
  why the masks keep coming from the original sheets' polygons, not the
  remake's. `mercs-remake world-sheet-check` proves it per placement against
  `mercs_terrain`'s own function, with a control that must find a gap.
- **Carved inward only.** Every vertex moves straight back along the
  original surface's normal, never out, so a remade sheet lies on or behind
  the original's faces.
- **Collision.** With the relief rule off, a sheet collides as the
  original's and only its drawing changes. Under the rule (G3's `Rules`
  field, ADR 0048), W5 replaces the original's support and scenery polygons
  with **the remade sheet's own triangles**; each package records what they
  are (`remake.json`, `collision`), and the check prints their count and the
  SHA-256 of their positions.

### 6. The lever (W4)

An Enhanced *World assets* option draws the packages where they exist and
the original elsewhere, so the stream lands asset by asset;
`MERCS_WORLD_ASSETS=original|remade` for a flight. Classic always draws the
original. W4 adds the option, the lever and the divergences entry's lever
line.

**As W4 built it** ([drawn.md](../world-assets/drawn.md)): the lever, off by
default, and no option yet. The lever is a flight's, over any presentation,
as `MERCS_MECHS` is; the *World assets* option with Classic refusing it
would be a presentation field (a new ruleset version), and is left for the
owner (questions below). `MERCS_WORLD_ASSETS_DIR` names the packages'
folders; `MERCS_WORLD_ASSETS_SHEETS=always|relief|never` offers the answers
to open questions 1 and 2 without deciding them; `MERCS_WORLD_ASSETS_MARK=1`
colours each package for review.

- **Only the GPU world draws a package.** The CPU stage, the software
  renderer, the radar's plan and the image enhancement view draw the
  archive's faces, and the log says so.
- **Paired and proved.** The archive's `POLY` of the package's name is
  decoded as the world decodes it and keyed; only a match is drawn. Each
  placement's drawn blocks are found again in the world's faces and proved
  to the bit against the placement's own transform before the remake takes
  their place, placed by the same arithmetic.
- **In the original's place in the frame.** The remade block is drawn
  wherever the frame would have drawn the original's run, through the same
  carry: the cull, a path task, a destroyed form revealed where its object
  died, a thrown wreck piece. Its images are the mission's own by pixel key
  (so stream T's material slots reach it), its light the original's flat
  term a triangle.
- **The device's limits.** sig2scn1's remade world is about 456 MB of
  corners, past wgpu's default buffer limits; the client now asks the
  adapter for its own two buffer ceilings, and a world past even those is
  refused at upload and drawn as the archive's. **Since wave 3 (H2) the
  world is measured before it is built** (`hardware::world::measure`): the
  vertices and indices are counted from the faces, a world past the limits
  is refused with nothing allocated for it, and one that fits is built into
  vectors reserved once and written straight into its mapped buffers. Until
  then the vertices were pushed one at a time and only then checked, so a
  refused remade world first grew its `Vec` to exactly 800 MiB, the
  allocation that ended the owner's first VR flight. The VR session's
  device now asks for the same ceilings (ADR 0046, section 9).

### 7. Collision under the relief rule (W5)

Built in wave 3 ([collision.md](../world-assets/collision.md)).

- **When.** Under the ground relief rule (G3's `Rules::ground_relief`,
  which already changes the ground), with `MERCS_WORLD_ASSETS=remade` (the
  owner's answer 6 to wave 2: the world assets stay a lever) and the
  sheets' lever not `never`, every remade sheet package that pairs with the
  mission's archive collides in its original's place. With the rule off, or
  the lever off, the original's collision stands. Structures keep their
  original boxes in every case.
- **What.** `mercs_app::sheet_collision`: each placement proved against the
  world's own triangles to the bit, the original's triangles taken out of
  the support polygons and out of its kind-5 scenery target, the remade
  sheet's put in, in the support as polygons and in the scenery as kind-5
  targets contributing support **in chunks** of at most 4,096 triangles,
  each with its own box and sphere so shots and the AI test only what they
  come near. The first chunk takes the original target's index. A sheet with
  any placement refused keeps the original's everywhere. The relief's masks
  are built before, from the archive's sheets. **No change inside
  `mercs-sim`**, and no mission crate reads a package: the client reads it
  and hands over triangles.
- **Determinism: the flight records its sheets.** The packages are not in
  git, so a recording's header carries every remade sheet it collided with
  by `POLY`, geometry key, the digest of its collision triangles
  (`mercs_assets::geometry_key::collision_digest`), triangles, placements
  and chunk size (recording format 2). A replay collides with exactly that
  set whatever its own levers say, refuses when it cannot find a recorded
  sheet with the same digest, and flies a recording with none over the
  original's. No `Rules` field changes, so no ruleset version. The
  alternatives (a `Rules` field or a package release; a committed collision
  mesh; regenerating the carve at load) and their costs are in
  collision.md, and the choice is the owner's (open question 3).
- **The chunks are part of the rule.** An AI's avoidance probe meets a chunk
  as one obstacle and steers by its box's middle, as it does a relief tile,
  so the chunk size is recorded and the split (halves at the median along
  the axis whose halves' boxes have the least surface) is pinned by a test.
- **Drawing follows collision.** `MERCS_WORLD_ASSETS_SHEETS` defaults to
  `relief`: a remade sheet is drawn exactly where the flight collides with
  it (the owner's answer 7 to wave 2), so the 21.7 m between the drawn and
  the collided surface no longer happens by default; `always` keeps W4's old
  behaviour as a review lever.

## Consequences

- **Drawing only, with the rule off.** The soak fingerprint and every
  replay are unchanged by any package (W5's acceptance).
- **With the rule off, a carved sheet draws behind where it collides.** The
  carving reaches 21.6 m on the canyon walls (mean 6.1 to 7.0 m), so a shot
  at a gully stops on the original's plane in front of it, and a Mech
  stands against air it cannot see into. The foot of each wall, where a
  Mech walks, is pinned and the carving rises over 16 m from it.
- **Triangles.** sig2scn1's nine sheets go from 1,556 triangles to about
  1.38 million (the canyon walls from 210 to 275,420 each). W4 draws them
  through the resident renderer (F) as they are, with no level of detail
  (the world draws its nearest alternative at every distance, and W4 the
  same); what that costs is measured in [drawn.md](../world-assets/drawn.md),
  *The cost*. Under the rule, W5 decides whether the simulation takes them
  as they are or a reduced set.
- **Overhangs.** Carving inward on a wall leaning back can take a vertex
  past the footprint's edge seen from above (up to 18.8 m, high on the
  wall). Nothing stands on it and the floor's mask is the original's, so it
  changes no height; it is reported, not refused.
- **A rule that reads packages.** Under W5 a sheet's collision is a
  package's triangles, so every player of a shared game needs the same
  package. The geometry key identifies the original; nothing yet identifies
  the remake. See *Open questions*. *W5*: the collision digest identifies
  the remake, and a recorded flight carries it (section 7).
- **W5: the drawn surface is the collided one under the rule.** A shot at
  a gully stops on the drawn surface, a Mech stands on it to the centimetre
  (the `sheet-*` probes). The carving's steps and gullies steeper than 45°
  are walls to a walking Mech (a contact under the recovered
  `GROUND_CONTACT_NORMAL_Y`), where the original's smooth face was not: 2 of
  the 12 greatest climbs onto sig2scn1's sheets stopped short.
- **W5: the simulation's step costs about 2.5 times the original's** on
  sig2scn1 under the rule (98 to 243 µs a tick on a shared machine), all of
  it the scenery's targets; the support's polygons cost almost nothing.

## Verification

- `cargo test -p mercs-remake`: `world_sheet_check` (the border rule, open
  and floor edges; sampling; a remade wall meeting the relief and its
  control; a lifted, nudged and halved border each caught; a placement and
  its inverse; the relief exactly zero on a footprint at four strengths; the
  floor class from G1's table), and W3's `world_box_check` and geometry key.
- The archive: `world-sheet-check` on sig2scn1, 9 of 9 placements meet the
  relief within 0.01 m at strength 1 and at the cap, the border kept to
  0.0002 m both ways, nothing under the floor; the control (no sheet or road
  masks) finds gaps of 4.2 to 13.5 m, at every placement.
- `world-box-check` (W3): 10 of 10 structures and wrecks within 0.01 m.
- The review sheets on the share, original beside remade from the same
  cameras with the relief: [sheets.md](../world-assets/sheets.md) and
  [detail.md](../world-assets/detail.md).
- W4 ([drawn.md](../world-assets/drawn.md)): `cargo test -p mercs-assets`
  (the geometry key, pinned in its new crate), `-p mercs-client`
  (`world_assets`: the levers, the materials, the drawn blocks found and
  proved; `resident_world`: a remade run in the original's place, a thrown
  piece's carry); with the lever off every self-test frame the base's to
  the pixel under both renderers and both presets; the in-flight review
  (`world_assets::review`), standing and destroyed, with its anchor.
- W5 ([collision.md](../world-assets/collision.md)): `cargo test -p
  mercs-app` (`sheet_collision`: the swap, a refused swap changing nothing,
  the chunks and their pinned split), `-p mercs-assets` (the collision
  digest, pinned and reproduced in Python), `-p mercs-client` (the sheets'
  drawing policy, the recording's header); the archive with the packages
  (`MERCS_WORLD_ASSETS_DIR`): the remade sheets face as the originals, a
  recorded flight over them replays every checkpoint and drifts without
  them, a tampered digest is refused, a fight over them fights (with its
  cost); the `sheet-stand`, `sheet-shot` and `sheet-climb` probes; with the
  rule off the soak's fingerprint and the standard run's replays unchanged.

## Open questions

1. **Draw a carved sheet with the rule off?** The plan says only the
   drawing changes; the carving then sits up to 21 m behind the surface
   shots stop on. The alternatives: draw the remade sheets only under the
   relief rule, or carve less. *Answered* (the owner's answer 7 to wave 2):
   only with ground relief on, the default since W5.
2. **The triangle budget** per sheet and per map, for drawing (W4) and for
   collision under the rule (W5). *W5* takes them as they are, at 2.5 times
   the original's step on sig2scn1; the levels of detail (W5b) are for
   drawing.
3. **Which remake a shared game uses.** A replay or a future multiplayer
   game under the rule needs the packages' own hashes recorded beside the
   rule, or a package fixed per release. *W5* records them in the flight's
   header (section 7); a `Rules` field or a package release is the owner's
   call once packages ship.
4. **The far levels of detail** stay the original's (W3); W4 decides.
   *W4*: the world never selects a far alternative (it draws the nearest at
   every distance), so a remake replaces what is drawn and no far level is
   drawn by either; levels of detail for the remade sheets are not built.
5. **The option** (W4): a presentation field, the *World assets* option
   on under Enhanced and refused under Classic, or a Graphics option, or
   the lever alone until more of the world is remade? *Answered for the
   sheets* (the owner's Q28 of stage 4, 2026-10-18: "We'll refuse remade
   sheets under classic."): a flight whose look is Classic's draws and
   collides with no remade sheet, even with the lever forced on (W10,
   below); the lever stays the switch otherwise, and no presentation field
   or Graphics option is added. Closed.
6. **The light** (W4): a remade face takes the original's flat term from
   its own triangle; the packages' smoothed normals are not read. Smooth
   shading, or T4's normal maps, would show the carving differently.
7. **The CPU stage under the rule** (W5): with the lever on it collides with
   the remade sheets and draws the original's. Should remade world assets
   switch the GPU world on, as remade textures do?
8. **The carving's steep steps** (W5) stop and jolt a walking Mech. Keep
   them, smooth the walkable regions in the recipes (W3u, W5b), or collide
   with a smoothed surface that parts from the drawn one?

### A3: renderer selection and load provenance after the stage A flight

Owner D4 resolves question 7: requesting remade world assets selects GPU,
as requesting remade textures does. `MERCS_WORLD_RENDERER=cpu` is an explicit
diagnostic override for both requests. A saved CPU preference is preserved
on disk; remade content temporarily selects GPU when there is no explicit
CPU override. The CPU stage draws archive geometry even when relief sheet
collision is remade, so the client logs a conspicuous warning about that
mismatch. The software renderer also continues to draw archive faces.

Package defaults are anchored in the executable's compile-time worktree,
not the caller's directory. Missing `imports/remake/world/packages` was
silently skipped. X: is not required by the loaders. Review launchers must
set absolute `MERCS_WORLD_ASSETS_DIR` and `MERCS_REMAKE` paths and verify
actual per-package use, rather than infer activation from the levers.

### W3u: UV-only replacement packages after the stage A flight

Owner D5 retains the steep carved walls and their collision; the UV pass
changes no geometry. The existing W3 batch gets bounded angle-based cliff
charts and repaired collapsed/stretched small structure reveals. Meaningful
facade/window/door mappings remain. The 16-metre cliff repeat is an explicit
review candidate, not an owner-approved texture direction.

Blender calculates charts headless. A GLB writer preserves ordered triangle
position bits, winding, transforms and bindings while allowing UV seam
vertices. W5 collision digests consequently remain identical even though
GLB hashes change. The existing package-directory lever selects the result;
no Classic/runtime code changes. Old packages stay available. Reproduction,
checks and review limitations: [UV pass](../world-assets/uvs.md). This ADR
remains Proposed.

### W5b: visual sheet levels after the UV pass

Carved sheets may carry visual-only endpoint-collapse levels in sidecars.
The full-resolution model and collision digest remain unchanged. Sheet,
material and UV-chart boundaries are pinned; analytical orientation guards
reject geometry or UV folds anywhere during each geomorph. One shared-eye
distance chooses one drawing level and a continuous morph fraction for both
eyes. No double-draw fade or simulation rule is introduced.

`MERCS_WORLD_SHEET_LOD=off` restores the prior full drawing path; sidecars
are used by default where present under the existing opt-in world-assets
and relief policies. Current runtime face-normal lighting is retained;
GLB smooth normals are still ignored, explicitly handed to G4b. Details,
resource costs, checks and owner review limits are in
[visual sheet levels](../world-assets/lods.md). This ADR remains Proposed.

*Amended by L12* ([ADR 0077](0077-the-remade-ground-drawn-coarser-with-distance-cell-by-cell.md),
a placeholder): the distance is now each of L13's cells' to its own box,
not the whole sheet's, each cell at its own level, the cells' shared
vertices pinned by the builder (sidecar version 2); a version 1 sidecar
takes the sheet's level in every cell.
### G4b: smooth remade-sheet shading, unchanged walls

The previous world asset path ignored GLB NORMAL and uploaded each triangle's
face normal at all corners (question 6 above). The L1 worker report's phrase
about retained smooth remade world normals was inaccurate for this path.
G4b reads the sheet's authored normals and interpolates them for Enhanced
linear-filtered shading; original sheets, structures and nearest Classic keep
their existing flat path. `MERCS_SHEET_NORMALS=flat` is the comparison lever.
Packages without a NORMAL attribute use an explicitly logged geometric normal
fallback. No corner moves. Source and endpoint normals use W5b's spare vertex
fields, preserving its 100-byte stride. Coarse normal arrays share exact endpoint
values across levels; full-resolution sheets without sidecars use an identity
morph. Culling and geometry still use the actual triangle plane. L1 lighting
and its separate ground law remain. Appearance awaits the owner's flight.

### N02: two corrections to the archive world's drawn faces

Wave 4, from the owner's sig2scn1 flight: two flat rectangles over the
cooling towers and the turrets standing off the two vehicles beside the
player. Both lived in the world's assembly, not in the packages or the
renderers. The account, with both builds' addresses, is
[sig2-towers-and-vehicles.md](../world-assets/sig2-towers-and-vehicles.md).

1. **A textured world face whose image identifier nothing binds draws
   nothing, in both presets.** A correction towards the original, not a
   departure: both builds' class 5–7 submitters return without drawing
   when the registry entry was never bound, and this project drew the face
   in its class colour. S1 made the same correction for the backdrop. It
   leaves out `sig2scn1`'s two smoke cards and 19 faces in 14 mission
   scenes in all. `MERCS_WORLD_UNBOUND=flat` restores the flat drawing.
2. **`V_BFLEEF`'s standing hull is drawn at its vehicle's frame
   (Enhanced).** A departure: the archive authors the hull's geometry 723
   units along its length, 44 lower and 108 to one side of the frame its
   roof parts, light mount, stub and wreck share, and both builds draw it
   there. The offset is
   measured from those parts, not chosen. The faces move; the collider,
   support box, body sphere and solid triangles do not, so nothing the
   simulation reads changes. `MERCS_WORLD_REALIGN=off|on`; unset, on unless
   the flight's presentation is the Classic preset. One table entry, keyed by
   name and geometry key (`mercs_app::world_repairs::REALIGNMENTS`).

Owner questions: whether the realigned hull's collider and target volume
should follow the drawn hull (a simulation change), and whether Classic
keeps correction 1. This section stays Proposed.

#### A5 (wave 5): the realignment in both presets, the volumes with it

The owner answered N02's questions on 2026-10-12. Q2: "Kept in classic,
those unbound world faces were never supposed to show as they did I
believe", so correction 1 stays in both presets. Q1, on the hull's volumes:
"they should follow the drawn hull." Q3: "the realignment should be on
across the board ... it should be fixed for both versions", and, told that
both Titanium builds draw the hull as authored: "They may have been
misaligned in titanium, if so, that was a bug. I'm pretty sure that they
were correct in the original mercenaries so it's likely a mistake left by
the developers that wasn't fixed before the game was shipped. We don't need
to go digging to be sure, we know that we're right about this so we'll lock
it in and move on."

2. (amended) **`V_BFLEEF`'s standing hull stands at its vehicle's frame, in
   both presets**, a correction of a data bug Titanium shipped rather than a
   presentation choice. The table entry is unchanged. **Its vertices move
   before anything is built from them**, so the faces, the solid triangles,
   the support box, the scenery collider, the body sphere and the wreck
   parts' pivots (it has none) all take the shift; the placement's frame and
   origin, which are already the wreck's and the roof parts', do not. The
   eleven placements are `sig2scn1`'s two, `sig4scn1`'s, `mcc4scn1`'s and
   `mcc7scn1`'s. `AssembleOptions` defaults to the correction
   (`realign_volumes`, with `AssembleOptions::AUTHORED` for Titanium's
   world), so every caller of `world::assemble`, the soak and the fights
   included, builds the corrected world.
3. **It is a rule so a recording says which world it flew.**
   `Rules::hull_alignment` (`HullAlignment::Realigned` in both columns,
   `Authored` Custom) is stored in the `RULE` chunk at version 16. A career
   saved before it takes the column; **a recording made before it replays with the
   hull's volumes authored** and drawn as wave 4 drew it (realigned unless
   the presentation was Classic), as `decode_ruleset` sets a version-14
   recording's missile lock back. A version past this build's is refused by
   name. `MERCS_WORLD_REALIGN=off` sets the rule to `Authored` and draws the
   hull authored: the control. `on` realigns whatever the rules say.
4. **No other vehicle is authored off its frame.** A census of every
   standing static against its wreck (measured in the stub's frame, which
   the reveal lays over the standing one) and the statics authored on it,
   over all 108 mission scenes
   ([vehicle-alignment-census.md](../world-assets/vehicle-alignment-census.md),
   `mercs-app` `vehicle_alignment`), flags 17 models. Of the vehicles,
   `V_BFLEEF` alone has wreck parts and companions agreeing on one offset;
   `V_BAPRTA`'s 17 m against `VCEAPRTA` is one wreck part authored 37 m from
   the other five, which hang inside its footprint, and the others are
   DropShips' sections, a shorter wreck and rubble.

This section stays Proposed until the owner has flown it.

#### A6 (wave 5, stage 2): a stray wreck part and a road scaled off the floor

Two more data faults both Titanium builds draw as authored, corrected in
both presets on the owner's answers of 2026-10-14 (a placeholder addendum;
the coordinator numbers it at integration).

5. **`V_BAPRTA`'s wreck hangs all its parts inside the truck** (his Q23 of
   stage 1, "correct it."). `VCEAPRTA`, the wreck of the supply vehicle
   (`dom1scn1` and five more placements), hangs five of its six parts
   inside the truck's footprint and the sixth, `vc6aprta_0` (a 4 m piece
   the shape of `vc3aprta_0`), from `(2416, 261, -3739)` in its own axes,
   44 m from the truck's middle; both archives hold the same bytes. The
   correction moves that part's vertices and linkage by **the least move
   that puts the whole part inside the truck's footprint**, `(-965, 0,
   3118)`, to the corner no other part takes (a rule of this project's;
   the owner is shown it). It is made to the placed instance, so the
   model's geometry key and any remade package keyed by it are untouched
   (`world_repairs::PART_MOVES`, `gather_parts`). **It reaches the
   simulation**: the removal throws each part from where it hangs and a
   thrown part is struck and splashed (`MissionRuntime::throw_wreck`), and
   the wreck's body sphere feeds the relief's masks. So it is a rule,
   `Rules::wreck_parts` (`Gathered` in both columns), stored at `RULE`
   version 23 (a placeholder): a recording made before it replays with the
   part authored, and `MERCS_WRECK_PARTS=authored` is the control. A
   census of every wreck part against its standing model over the 108
   mission scenes
   ([wreck-parts-census.md](../world-assets/wreck-parts-census.md),
   `wreck_parts_and_roads`) finds no other vehicle's wreck with one part
   hung away from the rest: `V_BFLEEF`'s parts are out only under its
   mis-authored hull (correction 2), and the DropShips' wrecks are hull
   sections laid about their footprints, most of them out, as authored.
6. **`tra1scn1`'s and `tra2scn1`'s road lies on the ground** (his Q12 of
   stage 2, "it should be on the ground"). `TL1ROADI`, placed by
   `TRA1ARE1#0` and `TRA2ARE1#0` (the same record in both), is one flat
   face 6,028 units up its model; its block scales every placement
   `(1, 5, 1)`, the dunes beside it included, and its translation, -5,913,
   cancels the model's height at a scale of 1 (115 units) and not at 5
   (24,227: 242 m up). Both builds scale vertices by the build scale as the
   model is built (16-bit `0x10073BB5` and `0x100741D4`-`0x10074214`; 8-bit
   `0x10065AB0` and `0x10065E20`-`0x10065E32`) and add the translation
   unscaled (16-bit `0x1005E93D`-`0x1005E9A2` and `0x10070843`; the 8-bit
   instantiation, `0x100469C3`-`0x100469D4`, hands the same instance
   record's scale to its setter), as this project does,
   so this is the archive's placement, not a misreading. The correction
   builds that placement at `(1, 1, 1)` (`world_repairs::RESCALES`,
   fingerprinted by its authored scale and translation). Drawing only: node
   kind 4 has no support and no collider, and the road's sphere reaches the
   floor's band either way, so the relief's masks are the same shapes
   (`tra1s_and_tra2s_road_lie_on_the_ground`); no `RULE` version.
   `MERCS_WORLD_ROAD=authored` is the control. Over every placement whose
   `y` scale is not 1 (375), no other model is lifted off the floor this
   way (`the_road_is_the_one_placement_its_scale_lifts`). `sig1scn1`'s
   runway line, `TL1LINEB` at `SIG1ARE1#21`, is placed at a scale of 1 on
   the floor (0.32 m up) and needs nothing.

#### E5 (wave 5): what the 8-bit build draws on the 19 faces

Correction 1's "both builds draw nothing" holds for Titanium's 16-bit
build over its own archive only. The 8-bit build's submitter was read
right; it reads an archive of its own (`Install/8bit/MW2.PRJ`), whose map
libraries bind all 19 faces: the smoke and fire cards to looping 19-frame
animations (`A9SMO3*` over the sig2 towers, `A9FIR8*` on the fire cards),
the road line, the road and the billboard to palette images. Wave 5 binds
them as the 8-bit libraries do where the closure leaves them unbound: the
cards under Classic only, the scenery in both presets; see
[ADR 0054](0054-effect-cards-and-scenery-images.md) (number a placeholder)
and [effect-cards.md](../world-assets/effect-cards.md). Correction 1 still
leaves out what stays unbound (the cards under Enhanced).

#### W9 (wave 5): the city towers' crown bands (Enhanced; to fly)

The owner's flight note of 2026-10-16: "the roofs of buildings being higher
than the highest outer wall level of the building textures ... the outer
walls need the texture to conclude correctly at the top of the building
geometry". **Read**: every city tower (912 placements on bet1-5, lut1, lut2,
lut5, mcc4, mcc7; `crown_census`) is a `FLOORn` storey to 6 m, `WINDOWn`
walls to its height (`V` rising 63 texels a storey), a 6 m crown band of
four faces bound to `ROOFn`, and a `ROOFTOP0` cap. `ROOF1`-`ROOF6` are mode
3 (the alpha-carrying upload, `docs/formats/cel.md`), 4,092 of their 4,096
texels at a transparency of 240 or more, which all three 16-bit devices
draw clear (Glide keeps the rim at 15 in 255). So the 16-bit build draws the
band as nothing, and this project did too, in both presets: from above the
cap floats 6 m over the walls with the street showing through the gap. The
8-bit build reads an archive of its own whose towers are other models
(`BET1ARE2#1` a single box, four walls and a top) and whose image group has
no `ROOFn`, `WINDOWn` or `FLOORn`.

**Built** (`mercs_app::tower_crowns`, `AssembleOptions::tower_crowns`): each
crown face takes its tower's `WINDOWn` image and channel, each corner the
texels of the wall's top corner beneath it, `V` carried on up the band at
the wall's own rate (`window`, the default under any look but Classic's: the
window grid runs one storey more, to the cap), or held half a texel inside
the wall's last row (`wall`: a plain parapet in the wall's colour). Classic
keeps the archive's band (`clear`) until the owner says otherwise. *(W10:
he did, his Q8 of stage 4, "yes, this was a mistake on the part of the
developers. Classic gets the fix too.", and his Q9, "Windows all the way up
is fine.": `window` is the default in every preset now, a correction; see
the W10 section.)*
`MERCS_TOWER_CROWNS=window|wall|clear` chooses in any preset. Drawing only:
images and texels move, nothing the simulation reads; no `RULE` version.
The census asserts every crown face finds its wall (3,648 faces, none kept
as authored).

#### L8 (wave 5, stage 4): ground sheets, lut4scn1's valley (a placeholder section)

The owner's Q2 of stage 3 and his T7 (a) of 2026-10-16: lut4scn1's simple
geometric faces ("pyramids") overhauled as sig2's canyon was, as detailed
sheets on the same footprint; collision follows the new surface under the
relief rule (Enhanced); Classic keeps the original's geometry; lut4 is the
pilot for the other geometric maps. The account is
[lut4-valley.md](../world-assets/lut4-valley.md).

7. **The valley is two remade sheets and one kept.** `TL1LUTRA` and
   `TL1LUTRB`, the valley's sides, are remade; `TL1LUTRC`, the floor between
   them, lies wholly on the floor plane and stays the original's (carved
   inward it could only go under the floor). The blocks are shared:
   `lut3scn1` and `lut6scn1` place the same two, so the remake applies to all
   three scenes, as sig2's did to sig3 and sig4.
8. **A ground style** in the detail pass (`world_sheet_detail.py`,
   `carve_ground`; recipes `world_detail/lut4.json`), under section 5's rules
   unchanged (the border pinned, carved inward only, the masks the
   original's): gullies and ridges down each face's fall line, ledges and
   broken rock past 45°, broad hollows, scree and roughness, kept clear of
   every marker and spawn of every scene that places the block (the new
   `world-sheet-check --markers`), with crests dropping at most 8 m. **A
   walkable face stays walkable**: a triangle of an original face under the
   AI's 40° stays at or under 39.5°, one of a face under the 45° a Mech's feet
   hold at or under 44.5°. The refinement is by slope and by the distance
   from the play; 828 archive triangles become 644,663.
9. **Checked as section 5 and 7 ask**, with two additions to the check:
   an original's zero-width cracks (T-junctions the archive never joined) are
   not border a remake must keep, and every marker over a sheet is measured
   (each stands where it stood). `sheet_collision` takes the sheets as they
   are; no `mercs-sim` change and no `Rules` field; a flight records them as
   W5's do.

What it changes for a fight is measured, not ruled: 5 to 5.5% of the sight
lines across the valley between fixed points change (more close than open),
and in one fight per scene no update ends against the world. Questions to
the owner: whether the steepest walkable faces (which can take only shallow
detail under 40°) may become real cliffs, as his T4 (c) allows; whether
detail may stand proud of the original surface (an outward rule this ADR
does not have); the valley floor. This section stays Proposed until he has
flown it.

#### M9 (wave 5, stage 5): M8's variety on the remade sheets only (a placeholder section)

The owner's Q15 of stage 4 (2026-10-18), asked whether M8's variety should
reach the hill faces and sheets: "Yes, but only for the original hill
faces and sheets that we have (or will have) remade/enhanced, the originals
remain as they were." So the relief ground's material by height, shape and
patch, its turned cells against tiling, its slow colour drift and P8's
variant tone per family (ADR 0048 section 14) are drawn on the remade
terrain sheets (sig2's canyon, the lut3/lut4/lut6 valley, and every sheet
the geometric rollout remakes), and the archive's own faces and sheets, the
remade structures and every structure dressed in a ground image draw as
they did. Enhanced only, as M8: Classic draws no materials, so a remade
sheet the world-assets lever forces on under it (until Q28's refusal is
built) takes none. The account is in `resident_world/sheet_variety.rs`.

10. **Selected by the draw, never by the image.** A sheet's images are the
    archive's ground images by pixel key, and the same image, its material
    and its bind group dress archive faces and structures, so no rule keyed
    by the image can tell them apart. A package says it is a terrain sheet
    (`remake.json`'s role `terrain-sheet`, `Package::sheet`, the same flag
    W5's collision reads). The resident world hands the device the face
    ranges its sheets' runs and visual levels occupy (`Upload::sheets`), and
    a draw of such a run carries a word in its record (`Draw.gate.w`, free
    until now): 1 draws the variety, 2 marks the sheet for a debug view
    only, 0 on every other draw. A draw is one run of one placement, so a
    sheet's draw holds sheet faces alone. `world.wgsl` declares M8's two
    variety vectors (the block was already eight vectors long) and takes the
    variety only where the word is 1, the material is paired and carries
    M8's terms, and the steep rock leaves any of the shallow layer: in place
    of the paired layer's one sample, as the relief ground does.
11. **What the variety reads on a sheet.** The patches, the cells and the
    macro drift are functions of world `x` and `z` in the relief ground's own
    frame (`frame.blend_origin`, `frame.slope_origin`), so a sheet continues
    the relief ground's pattern across their seam. Height and shape cannot
    come from the relief's field (under a sheet the relief's masks hold the
    ground flat and its field reads no open ground). They come from **the
    sheet's own surface rasterised into a field of the relief field's frame
    and texel**: 512 x 512 texels over 12.8 km about the start, each the
    highest point of the sheets in it (their surface at its centre and
    every corner in it, so a steep wall, whose footprint is a sliver,
    still marks its texels), the relief's height where no sheet reaches;
    then M8's terms over that surface, the height less its mean over about
    200 m and the bulge over its neighbours 25 m away, normalised by their
    90th and 95th percentiles over the sheets' open texels with M8's floors
    (4 m, 0.25 m). Its alpha, the sheets' open ground, grows with their
    lowest point in the texel from 0 on the floor's plane to 1 at 10 m. A
    sheet meets the relief ground only on the floor's plane (section 5:
    its border there, where the relief is zero), and the relief field's
    alpha is zero round a sheet too (the masks hold the ground flat), so at
    the seam height and shape are out on both sides and only the
    world-fixed parts meet. A first version faded by the distance from the
    sheets' edge in texels: on sig2's canyon, whose sheets are walls a texel
    or two wide in plan, it left 798 of 9,400 texels open. The
    field lies behind the relief's in the same storage binding (texels
    `512²` on), so no binding is added and the relief ground reads the same
    bytes. The shape was not derived from the sheet's per-vertex normals or
    its charts: a 25 m field matches the scale M8's shape reads on the
    relief ground, and needs no new vertex storage.
12. **Levers.** `MERCS_SHEET_VARIETY=off` (the launcher's `-SheetVariety
    off`) is today's sheets; M8's levers set the parts' strengths on both
    surfaces, and `MERCS_TERRAIN_VARIETY=off` turns both off.
    `MERCS_TERRAIN_VARIETY_DEBUG=sheets` draws the sheets alone in one colour
    (the relief ground as drawn), and `weights` and `samples` cover the
    sheets too (`samples` blue 1 on a sheet).

**Checked** (M9's report and `imports/remake/world/m9/` on the share; RGB,
alpha ignored, against the base build of the same commit). With the lever
off, 0 pixels on every self-test (sig2, lut3, lut4, bet1) and review frame
(sig2, lut3, lut4). With it on, every changed pixel lies on the remade
sheets (the `sheets` view's reach): lut4's review frames 23.5 M pixels
changed, 0 outside; lut3's 23.5 M, 0 outside; sig2's 237 k, 0 outside;
lut4's self-test 2.4 M, 1 outside (one level, an edge pixel). bet1 (no remade
sheets) and Classic 0 pixels. **On sig2 it hardly shows**: of the canyon's
15.3 M sheet pixels on the review frames, 1.6% take the variety; the rest
lie past the sheets' steep band (5 to 12 degrees), which draws the map's
rock in place of the shallow layer as before. The census per flight names
every image a sheet wears (sig2: the `SIG1CLIF` key, its shallow `SIG1GROU`;
lut3/lut4: `LUT3GRO1`) and found no archive face or remade structure wearing
them in those scenes. **Cost, counted** (`samples` over the sheets' pixels of
the review frames): a sheet pixel took 6.75 texture samples on lut4 before
(p50 4, p95 13) and 10.42 with the variety (p50 11, p95 20, at most 30);
sig2 12.90 and 12.98. No pass, draw, copy, binding or bind group is added;
the field is 1 MiB more in each paired material's storage buffer, and the
draw record's free fourth gate word carries the mark.

This section stays Proposed until the owner has flown it.

#### W10 (wave 5, stage 5): Classic's crowns, no remade sheets under Classic, sig2's power plant settled (a placeholder section)

The owner's answers of 2026-10-18 (stage 4's Q8, Q9 and Q28, and his
flight note on sig2scn1 with its follow-up).

13. **The towers' crown bands take the window wall in both presets.** Q8:
    "yes, this was a mistake on the part of the developers. Classic gets the
    fix too."; Q9: "Windows all the way up is fine." W9's `window` is the
    default under every look (`world_repair::tower_crowns`, no longer keyed
    to Classic's look); `MERCS_TOWER_CROWNS=clear` is the original's band,
    the control, and `wall` the parapet. Drawing only, no `RULE` version.
    The review launcher's Classic block never pinned the crowns, so a Classic
    flight takes the default. `AssembleOptions::default()`, which the soak,
    the fights and the archive tests build, keeps `Crowns::Clear`, the
    archive's faces, as it did: only the client's flights choose the crowns.
14. **Classic refuses remade sheets** (Q28: "We'll refuse remade sheets
    under classic."; open question 5, closed). A new flight whose look is
    Classic's (`dressing::classic_look`) collides with no remade sheet and
    draws none, whatever `MERCS_WORLD_ASSETS`, the relief or
    `MERCS_WORLD_ASSETS_SHEETS` (`always` included) say
    (`sheet_collision::refused_under_classic`, `SheetDraw::classic`); the
    archive's faces draw and collide where the sheets would have, and the
    relief's masks were the archive's sheets' already. The look, not the
    rules' preset, decides, because a Classic flight with the relief forced
    on is Custom by its rules and was the one case that took the sheets.
    Remade structures (drawn only, their boxes the original's) still draw
    under the lever. **A recording keeps what it flew**: a replay collides
    with the sheets its header names whatever its look, so a Classic flight
    recorded with remade sheets replays over them (none of the committed
    flights names any). Tests: `classic_draws_no_remade_sheet_it_does_not_collide_with`
    (`world_assets`; since 2026-12-08 a block of
    `a_sheet_draws_by_the_collision_policy_and_classic_refuses_the_rest`) and, archive-backed,
    `classic_refuses_remade_sheets_and_a_recording_keeps_them`
    (`sheet_collision`): a new Classic flight on sig2scn1 with the lever and
    the relief on collides with 0 sheets against the control's 9 (1,556
    support polygons against 1,380,800), and a Classic recording naming the
    nine replays on 1,380,800.
15. **sig2scn1's power plant stands on the ground, in both presets**
    (`world_repairs::SETTLEMENTS`, `AssembleOptions::settle_structures`,
    `Rules::structure_footing`; his note: "we should fix it and have them
    properly settled on the ground", and "yes, they should be fixed for
    classic too."). `sig2are2` places its two cooling towers (`S_BNUCTR`,
    #1 and #7, "Nuclear Reactor"), its transformer (`S_BNUCBA`, #3, "Power
    Transformer") and their stubs (#0, #6, #2) at `-858` in a block at
    `y = 1000`, every model's base at its origin (the transformer's at -3),
    so they stand 142 units (139) over the floor in both archives, and both
    builds place a static by its block and settle nothing (the coordinator's
    research of 2026-10-18, question 3). The correction lowers the six
    roots' translations by 142 before the resource is assembled, guarded by
    the authored numbers (the resource's name, its block's translation and
    unrotated unit scale, each root's key, model and translation, eleven
    placements with geometry all hanging from a root); the wrecks (#4, #5,
    #8) and smoke cards (#9, #10) follow their parents. The faces, support,
    colliders, bodies and the statics' positions (`MissionWorld::install`
    moves each settled static's contact to its built placement) follow;
    the remade world assets' proof places a settled placement where the
    world built it (`world_assets::pair`, through `world_repairs::settled`;
    no package of the plant's models exists yet). **A rule** because the
    colliders move: settled in both columns at `RULE` version 31, authored for a recording that predates it,
    `MERCS_WORLD_SETTLE=authored` the control. Measured
    (`structure_footing`, archive-backed): the eleven move by exactly
    (0, -142, 0) and the towers' and stubs' lowest drawn vertex goes from
    142 to 0, the transformer's from 139 to -3; over all 108 mission scenes
    no other placement, face, support polygon or collider moves; the
    relief's mask shapes are the same (66 boxes, 32 spheres, 71 roads); the
    turrets AI 5 and 7 keep their spawns at (16200, 0, 101300) and (22000,
    0, 101300) and the ground under them; the plant's six statics (the two
    reactors, the transformer and their three wrecks) move down by 142,
    every other static is untouched. **Nothing is
    buried**: the nearest corner of a remade canyon sheet lies 124 m from
    the plant's drawn footprints, the nearest archive face 54 m
    (`the_remade_canyon_leaves_the_power_plants_floor_open`). Under
    Enhanced the relief is exactly zero inside the plant's clearances, so
    it adds nothing.

#### W11 (wave 5, stage 6): every floating structure settled, Classic refusing remade structures (a placeholder section)

The owner's answers of 2026-10-18, evening (stage 5's Q4, Q19 and Q20), on
the coordinator's stage 6 research (`stage6-buz1-footings-turrets.md`,
sections 1(c) and 2).

16. **Classic refuses remade structures too** (Q19: "Yes."). Under
    Classic's look (`dressing::classic_look`) `world_assets::pair` leaves
    every structure package unmatched, whatever `MERCS_WORLD_ASSETS` says,
    and logs `<poly>: a structure, left the original's (Classic refuses
    remade structures ...)` (`SheetDraw::refuses_structure`), so Classic
    draws the original world entirely. A structure was drawn only, with the
    archive's box for its collision, so nothing else it brought changes: no
    recording names one and a replay is the same. Any other look draws them
    as before. Tests: `classic_draws_no_remade_structure` (`world_assets`)
    and, archive-backed, `classic_draws_no_remade_structure_and_any_other_look_does`
    (`sheet_collision`'s W11 module; sig2scn1 and gra1scn1).
17. **Every structure the census finds off the ground stands on it, in both
    presets** (Q20: "check through the maps to find any other floating
    structures and properly settle them upon the ground also"; Q4, buz1's
    headquarters and power supply, "in both classic and enhanced modes").
    `world_repairs::SETTLEMENTS` is now a list of roots per resource, each
    with its own drop and its destroyed form (`SettledRoot`, `SettledStub`),
    each guarded by its own fingerprint: the resource's name, its block's
    translation (unrotated, unit scale; `[0; 3]` also takes an unscoped
    root), the root's key, `POLY` name and translation, and its stub's key,
    `POLY` name and translation. A root whose numbers differ is left as it
    is; W10's "every placement hangs from a root" guard is gone (buz1are1
    holds seven sheets and a guard tower beside its two roots). sig2are2's
    entry is W10's six placements written as three roots with their stubs,
    and gives exactly W10's world. The census's **68 roots in sixteen
    resources** follow it (the research's `w11-rows.md` less wol1, wol3 and
    wol5's trees): buz1are1 (headquarters 199, power supply 196), dow2are1,
    gra1are1/2/3, iva3are1, iva5are1, lut3/4/6are1, med1are1, out1are3,
    rog1are1, sur1are1, tra1are1 and tra2are1, each drop the root's least
    gap in the 16-bit archive. `AssembleOptions::settle_structures` is a
    `Footings` (`Authored`, `Sig2`, `Census`; each table takes in the ones
    before it), the default `Census`. **The rule**: `StructureFooting`
    gains `SettledAll`, both columns' at `RULE` version 33 (a placeholder;
    version 31's byte takes the value 2, no byte appended); `Settled` keeps
    meaning sig2 alone, what a recording made at 31 or 32 flew, and a
    career saved then takes the column. `MERCS_WORLD_SETTLE=authored` is
    the control, `sig2` the older recordings' world. Measured
    (`structure_footing`, archive-backed): over all 108 mission scenes the
    default world against `AssembleOptions::AUTHORED` moves the placement
    origins of exactly the table's roots, their stubs and everything hung
    from them, each by `(0, -drop, 0)`, 194 drawn placements in fifteen
    scenes and nothing else; every one of the table's 71 roots is found and
    settled; a scene with no entry is the same face for face, support
    polygon for support polygon and collider for collider. Settled, every
    root's least gap to the ground under it (the floor or the archive's
    sheet) is 0 but lut3/4/6's scrap, 0.2 on its sloping sheet (12.8 at its
    high corner), and the -3/+4 of a model's own base (sig2's and rog1's
    transformers, buz1's, tra1's and tra2's power plant). Under
    `Footings::Sig2` only sig2are2's eleven move, as under W10. On buz1,
    med1, rog1 and tra1 every AI actor keeps its spawn and the support under
    it, and each settled static's position moves with its placement
    (`MissionWorld::install`, W10's re-seating). **Against the remade
    sheets**: of the sheet-standing rows only lut's scrap stands on a sheet
    a package remakes (`TL1LUTRA`, L8's valley); gra1's, iva's and buz1's
    sheets have none (`the_remade_valley_under_luts_settled_scrap`). **The
    remade valley lies 6.9 to 7.0 m under the standing scrap** where the
    archive's sheet lies 0.2 to 12.8 cm under it once settled, so with the
    remade sheets drawn and collided (Enhanced, the world assets on) the
    scrap stands 7 m up, before W11 and after; its stub, authored 11.5 m
    into the archive's slope, is 5 m into the remade one. Settling against
    the remade surface would be a rule by the flight's sheets, not the
    archive's numbers: the owner's question. The remade water tank
    (`S_1BSTNK`, batch-01) is proved and drawn at gra1's settled tanks,
    since the proof lowers a settled resource as the world does.
    `mission_fight` (med1scn1, whose facility settles 2.9 km from the
    fight) passes unchanged, and the soak (lut4scn1, whose scrap settles)
    keeps its anchor `0x34f2504efea29458`: nothing in either run meets the
    settled structures. **Not settled**, the owner's to decide with their renders: the
    raised pipes, the hovering DropShips and their shadow cards, the
    Aerotechs 416 m up, the crash pieces, out1's ramps, mcc4's platform,
    gra1's boat, the wol1/wol3/wol5 trees, and every sunk structure.
18. **The Enhanced target card names what the actor is** (his note,
    "Turrets on mcc1scn1 show as 'panther' when targeted."; not a world
    change, recorded here with the lane's work): `designations::of_actor`
    finds the chassis from the actor's chassis resource through
    `mercs_campaign::catalog::CHASSIS` (its stem's first eight characters,
    case aside; a configuration of any row of that stem is its own, so the
    campaigns' starting Commando, `ply00std`, reads as before); a chassis
    with no catalog entry is named by its authored label with no
    designation, as both originals' readout names it, and a Mech on another
    chassis's loadout reads its own chassis, `CUSTOM`. Over the archive's
    spawns this renames the stage 6 research's thirteen and two more:
    dom1's Jenner on a Jenner IIC's loadout reads JENNER, `CUSTOM`, and the
    Elementals' battle armour (`BODYARMR`, the catalog's non-Mech row,
    which the table does not hold) its label, `SJ ELEMENTAL`.
    Presentation only, Enhanced, no `RULE`. See `docs/behavior/hud.md`'s
    target readout.

These stay Proposed until the owner has flown them.

#### L9a (wave 5, stage 6): the geometric rollout's first half, tra1, gra4, iva3, iva5, gra1 (a placeholder section)

The owner's Q19 and Q25 of stage 4 (2026-10-18): L8's depth is the standard
and the rollout takes every map on T8's sheet ("All of them."). This lane
takes tra1, gra4, iva3, iva5 and gra1; the account is
[geometric-rollout.md](../world-assets/geometric-rollout.md). Section 5's
rules and L8's recipe stand unchanged: the border pinned, carved inward only,
the masks the original's, a walkable face kept walkable (under 40° to at
most 39.5°, 40-45° to at most 44.5°), every marker and spawn of every
placing scene clear.

19. **The blocks and where they reach.** tra1's ground is 25 dunes
    (`TLADUNA` to `TLADUNY`), each placed once in tra1scn1 to tra4scn1;
    gra4's is `TL1GRAVB`, placed in gra4scn1 and gra2scn1; iva3's and iva5's
    are `TL1IVAME` and `TL1IVAMF`, the same in both; gra1's is `TL1GRAVA`.
    A package is keyed by its block, so the remake reaches every placing
    scene (tra2 to tra4 and gra2 with these). Flat road strips stay the
    original's.
20. **Four things L8's sheet had not met**, each added to the ground style
    and absent from L8's recipe and markers files (the edited pass writes
    lut4's two `model.glb` byte for byte as L8 did):
    - **structures stand on the original ground**: every structure over a
      sheet in any placing scene (node kinds 0, 1, 2, 7) keeps 10 m round its
      footprint uncarved, the carve coming in over 20 m and the mesh refined
      to 4 m there, because W11 settles structures against the original
      surface; `world-sheet-check --markers` lists them and fails a remake
      that moves the ground under one by more than 0.01 m;
    - **a road painted on a sheet stays its plane** (`keep_images`, iva's
      `ASPHALTI`);
    - **a build scale is carved as placed**: the dunes stand five times as
      high as authored (`[1, 5, 1]` in every scene), so they are carved and
      charted at that scale and the package stays in model space;
    - **a floor that crosses a sheet keeps its line**: six dunes dip under
      the floor and gra2scn1 sinks `TL1GRAVB` by 10 m, so the floor meets
      them along a line across faces, not along an edge; every triangle
      such a line crosses keeps the original's surface (pinned, as the
      border is), nothing above it is carved below it, and the check takes
      that line as border the remake must keep. Where other masks hold the
      floor flat round a sheet as well (16 dune placements in tra1's and
      tra2's clearings), the check's control with no masks at all must find
      the gap.
21. **Collision and the simulation as section 7**: under the relief rule,
    with the world assets lever on, each remade sheet collides on its own
    triangles in its original's place, and a recorded flight names them.
    No `mercs-sim` change, no `Rules` field, no RULE version.

Checked (L9a's report; `imports/remake/world/l9a/` on the share): 2,563
archive triangles become 1,378,580 in 29 packages; 107 of 107 placements
meet the relief within 0.01 m with the border kept; 100 markers and spawns
and 81 structure rows over the sheets stand on ground moved 0.000 m. Seven
steep dunes keep almost plain faces under the walkable rule, as lut4's
steepest pyramid faces did (a question to the owner). This section stays
Proposed until he has flown it.

#### L9b (wave 5, stage 6): the geometric rollout's second half, iva1, sur1, mou1; gra2; spa3 surveyed (a placeholder section)

The rest of T8's sheet under the same answers (stage 4's Q19 and Q25); the
account is [geometric-rollout.md](../world-assets/geometric-rollout.md),
section *The second half*. Section 5's rules, L8's recipe and L9a's
additions stand unchanged: one recipe per map (`world_detail/iva1.json`,
`sur1.json`, `mou1.json`), the border pinned, carved inward only, the
walkable limits, every marker, spawn and structure of every placing scene
clear.

22. **The blocks and where they reach.** iva1's ground is three ridges
    (`TL1IVAMA` to `TL1IVAMC`), sur1's ten hills (`TLBMTNXA` to `TLBMTNZB`),
    each placed once in its own scene; mou1's is the mountain `T_1DSHLD` and
    five blocks rec1scn1 places too (`TLAMNTNB`, `TLAMNTND`, `TLBMNTNJ`,
    `TLBMNTNK`, `TMAMNTNA`), so the remake reaches rec1scn1, at the same
    heights. gra2scn1's only sheet is `TL1GRAVB`, L9a's: nothing more to
    build there. rec1scn1's own two sheets and mou1's dish stay the
    original's.
23. **Three things the second half met**, each in `world-sheet-check`
    (no change to the detail pass, so L9a's and L8's packages stand):
    - **a sheet left the original's stands on a remade one as a structure
      does**: mou1's dish (`T_1MNDSH`, a 500 m metal mesh, not ground) sits in
      the crater of the remade mountain; any sheet the packages folder does
      not remake is now listed among the structures over a remade sheet, its
      footprint kept clear by L9a's `structure_clear`, its ground checked at
      0.000 m;
    - **a sheet placed over the floor meets it at its lift**: sur1scn1 places
      all ten hills 0.28 m higher than authored, so six stand 0.28 m over
      the floor on their open foot edges (and `TMAMNTNA` lies 1 cm up); the
      check had no floor border to measure there. A sheet whose original
      lies wholly over the floor band is measured at its own lowest level,
      the seam its original keeps; a sheet touching the floor is measured as
      before. sur1's four other hills dip 2 cm under the floor and keep
      that line (`floor_levels` [-0.28], L9a's rule);
    - **a point on an open edge is on it**: the dish meets the crater rim
      along an open edge, where the original's triangle and the remake's,
      the same line split at its midpoint, rounded a sample to opposite
      sides (456 m of "moved" ground where nothing moved); a point within
      1e-4 archive units of a triangle's plan now counts as on it.
24. **spa3 surveyed, not built.** Its ice (`SPAICE1`) is the station's own
    sheets: a 1.9 by 1.2 km slab whose top is the deck 107.76 m over the
    floor plane (`T_1IBTRE`), four ice crags on it and the plate
    `T_1YFBSC`, all shared with spa1scn1 and spa2scn1 (where the deck stands
    1,997.76 m up with the station's buildings on it), and two blocks of its
    own under the deck. A remake under these rules would reach spa1 and spa2
    too; the station has no relief (amplitude 0), so the check has nothing
    to measure the border against, and spa3 places the slab 95 m below its
    authored floor, which the floor-level rule assumes at the model's zero.
    The choice is the owner's (L9b's report); nothing is built.

Checked (L9b's report; `imports/remake/world/l9b/` on the share): 2,203
archive triangles become 1,132,967 in 19 packages; 25 of 25 placements in
five scenes (iva1, sur1, mou1, rec1, and gra2 with L9a's block) meet the
relief within 0.01 m with the border kept (moved and lost at most 0.0008 m,
gra2's); 19 markers and spawns over the sheets dropped 0.000 m; 13 structure
rows on mou1's mountain (the dish, the HPG station, the focal mount and its
four arms) stand on ground moved at most 0.0004 m. No `mercs-sim` change, no
`Rules` field, no RULE version. This section stays Proposed until he has
flown it.

#### W12 (wave 5, stage 6): buz1scn1's mesa 100 m tall, its top one surface (a placeholder section)

The owner's Q4 of stage 5 and his words in the session after the
coordinator's research (`stage6-buz1-footings-turrets.md`, section 1):
"I checked the original and it really is all the way up there ... I think
making it just a hundred or so meters high", and of the presets, "lets make
it both ... I'll own that choice." Both archives author `buz1scn1`'s play
area as the flat top of a mesa 1,859 m tall (`buz1are1`'s five sheets,
`TL1CRCLA` to `E`, keys 21 to 25, the top at 185,904), and no other scene
places `buz1are1`. `mercs_app::buz1_mesa`.

25. **The mesa 100 m tall, the play lowered with its top, in both presets**
    (`Mesa::Lowered`, `AssembleOptions::buz1_mesa`, `Rules::buz1_mesa`, `RULE`
    version 34, a placeholder). The top stands at **10,000** (the owner's
    "a hundred or so meters"; it keeps the class 2 craft 88 m over the top as
    authored and puts them 188 m over the plain, 137 m over its highest
    relief under their flights), so everything comes down by **175,904**.
    Found by fingerprints (`SHEETS`: key, `POLY`, translation, the 301 degree
    rotation, unit scale; `ON_TOP`, `PATHS`, `MARKERS`); a resource whose
    numbers differ is left as it is.
    - **The walls keep their shape.** A uniform scale of the heights would
      have laid the walls (foot 66 to 70 degrees, wall about 78, cliff about
      85) back to 8 to 32 degrees, a hill anyone walks up. Instead each wall
      vertex is drawn towards the rim above it (its column's anchor: the
      mean of the anchors of the vertices one ring up it shares an edge
      with, a rim vertex its own; the five sheets' seams merged by position)
      by 10,000/185,904, its height scaled the same, so `y = 0` stays on the
      floor, every wall face keeps its slope (65.8 to 87.7 degrees before
      and after; the most any one face changes is 17.9 degrees, a fan of one
      ring vertex to three rim vertices on `TL1CRCLA`) and its texture's
      density (its texel pairs scaled the same way about the anchor's), and
      the foot comes in towards the top by at most 464 m. 175 wall and 308
      top vertices move. The pits (184,925, 9.79 m deep; 185,479 in the
      8-bit archive) keep their depth: everything at or above 180,000 comes
      down by the drop.
    - **Everything on the top comes down by the drop**, after
      `world_repairs`' footings and found by its authored numbers, so the
      two compose: the sixteen unparented placements (the headquarters and
      its stub, the runway's three strips and two lines, the power supply
      and its stub, the guard tower's two stubs, body and four legs) and the
      five hung from them. The headquarters stands at 10,000, flush; the
      power supply at 10,003 (its base 3 under its origin), flush.
    - **The seven path tasks** (the six Aerotechs' launches, 186,000 to
      206,000, and the DropShip's descent, 188,000 to 266,000), **all nine
      markers** (the start, the four `AIRCRFTQ` groups' spawns and their
      direct legs, `Nav Alpha`, the goals' placeholders, `BUZ1LVE1`), **the
      actors** (the player, the four craft, any lancemate) and **the class 2
      craft's held height** (`MGEO` field 0's 195,000, with `rest_height`, so
      the root's offset is kept; `buz1scn1` alone). One translation for the
      whole play keeps every distance a rule reads between its pieces as
      authored: a group's spawn stays 1,547 m under the height its first
      update holds it at and `Nav Alpha` 1,548 m under the top, as authored.
      The floor plane, the plain and its relief, and the sky's dome
      (re-centred with `y` at 0) do not move.
    - **Measured** (`buz1_mesa::`, archive): the support under the start
      185,904 to 10,000; every placement, static, path point, marker and
      actor of the scene where the tall world has it, less the drop, and
      nothing else; over all 108 mission scenes only `buz1scn1` differs.
      The four craft hold 18,828 (19,096 less the root's 268) and fly and
      strafe the player as on the tall mesa; tick for tick their tracks part
      by a metre from tick 12,283 (rounding at a lower height), shots 100 to
      80 and the player's death tick 14,352 to 14,441 over 20,000 ticks. A
      craft killed by its head falls 188 m, lands on tick 1,119 at 33.3 a
      tick and comes apart (V10's rule; it fell 1.95 km before). R9's 35.06
      degree cell lies 792 m past the new foot, beyond recipe 4's 500 m
      rise, and reads 22.61 degrees: the window's steepest off the risers is
      now 30.61 degrees (at (86000, 190800), 1.1 km south of the mesa) and
      recipe 5's 29.89. The walls stay cliffs (past the 45 degree ground contact):
      the top's only way down is off its edge, as on the tall mesa, and no
      spawn or marker is walled in (the AI on `buz1scn1` is the four craft).
    - A recording before version 34 replays on the tall mesa;
      `MERCS_BUZ1_MESA=authored` is the control (Custom).
26. **One surface where two of the top's sheets coincide, in both presets**
    (`Overlaps::OneSurface`, `AssembleOptions::buz1_overlaps`; a correction,
    drawing only, no `RULE`). Four overlaps of upward faces in one plane,
    one image (`0x5D4A`), two texel mappings: `TL1CRCLB` over `D` (4,109
    m2), `A` over `D` (1,888), `A` over `B` (529), `C` over `D` (504). Both
    builds' depth is 16-bit and compares `LESSEQUAL`, so the tie resolves by
    draw order, steadily; this project's finer buffer resolves it pixel by
    pixel and the rock shimmers. Each earlier sheet's face (in placement
    order) is cut down to what the later sheet's coplanar faces leave
    uncovered, piece by piece within each triangle of its fan, so each
    piece's texel pairs are that triangle's mapping at its corners
    (`clip_overlaps`): 10 faces become 50, 7,031 m2 is no longer drawn
    twice, and on a 2.5 m grid the top covered twice goes from 6,962 m2 to
    none with the area covered at all unchanged (609,194 m2), on the
    lowered mesa and the tall one alike. `instance.triangles`, from which
    the support and the colliders are built, is left as it was (equal with
    and without). **Which face the original shows is not read**: the grid
    pass draws an unflagged node at once in its list's order (`0x100560BF`,
    *frame-draw-reach.md*), and the world's root takes a new child at the
    front of its list at instantiation (`0x10049273`-`0x100492B1`), which
    if that is the drawn list would show the earlier sheet; the face kept
    here is the later sheet's. Either way the overlap shows one copy of the
    same rock, the two differing by a shift of up to 11.5 m in its pattern.
    `MERCS_BUZ1_OVERLAPS=authored` draws both, the control.

Checked (W12's report; `imports/remake/world/w12/` on the share). This
section stays Proposed until he has flown it.

#### W13 (wave 5, stage 7): the wol trees and gra1's boat settled, buz1's runway in its own image (a placeholder section)

The owner's answers of 2026-10-19 (stage 6's Q14) and his flight note 2 of
the same flights.

27. **The wol trees and gra1's boat stand on the ground, in both presets**
    (Q14, of the census's doubtful rows: "yes, the wol trees and gra1's
    boat need to be settled."; the other doubtful rows stay as authored,
    and Q15 leaves the sunk ones). Read first: the trees, `S_BTREEA` ("Tree"),
    are statics of the archive with a `GT` contact and a stub (`SA1TREEA`)
    each, not the Enhanced dressing's trees; `wol1are1` places two 1.76 m
    over the marsh's sheets (`TLAWOLMA`, `TLAWOLMD`, at 1,901), `wol3are1`
    two and `wol5are1` three 11.76 m over sheets at the same height (their
    resources place the same trees 1,000 units higher). The boat,
    `S_1BOATA` ("Boat", gra1are1 #11, stub #10), stands on gra1's floor, the
    dry seabed `GRA1GRO1` (Gravenhague's dry ocean, `world-lore.md`; no water
    is drawn there), its own model starting 73 cm over its origin; its
    sister `S_1BOATB` sinks 52 to 70 cm and stays (Q15). No remade sheet lies
    under any of them (no package remakes wol's sheets; the boat stands on
    the floor, not `TL1GRAVA`). `world_repairs::SETTLEMENTS` gains four
    entries at `Footings::Doubtful`, each root guarded by W11's fingerprint
    and lowered with its stub by its least gap (176, 1,176, 1,176 and 73);
    gra1are1 has an entry in two tables, so `settled` takes the roots of
    every entry the footing takes in (`settlements`), and `world_assets`
    proves a remade structure on the table whose moved placements are the
    world's. **The rule**: `StructureFooting::SettledDoubtful`, both
    columns' at `RULE` version 35 (a placeholder; version 31's byte takes the
    value 3, no byte appended); `SettledAll` keeps meaning W11's table, what
    a recording made at 33 or 34 flew. `MERCS_WORLD_SETTLE=census` gives
    that world, `authored` the archive's (the control).
28. **buz1's runway draws its own image under Enhanced** (his note 2: "The
    runway on buz1scn1 is current wearing the regular enhanced ground
    texture, not the runway texture, lets fix that."). Read: the strips
    `TL1STRPR`, `TL1STRPS` and `TL1STRPQ` (buz1are1 #2-#4, kind 5, flat, 92
    units over the mesa's top) bind word `0x5DE3`, registry `0x1E3`, which
    `BUZ1MAP1` binds to `BUZ1GRO3`, the pale pitted stone both builds draw
    them in against the top's `BUZ1GRO1` (`0x14A`); the lines `TL1LINEC`
    (`ASPHALT0`, `0x1E4`) and `TL1LINEB` (`0x1E5`, unbound in Titanium's
    archive, so drawn by neither 16-bit build) lie 32 units over the strips.
    **The cause**: D13's slope materials are chosen by the image's key, and
    the BUZ pair makes `BUZ1GRO3`'s remade texture as its shallow `BUZ1GRO2`,
    world-mapped, with `BUZ1GRO3` blended in only on steep faces
    (`textures.rs`, `job.recipe = base`), so under Enhanced with the remade
    textures the flat strips drew the top's own cracked dirt. Not the
    relief's ground material (the relief stands on the floor, not the
    mesa's top), not M9's variety (remade sheets only; buz1 has none) and
    not P9's table (it names `BUZ1GRO3` a ground image, which is what it
    is). Under the original textures, under Classic and under the nearest
    filter no material is drawn and the strips were always their image.
    `BUZ1GRO3` also dresses the mesa's pits, which are ground and keep the
    pair, so the choice is made per placement, not per image:
    `resident_world::markings` takes a placement whose faces are all flat,
    each in an image whose pair turns a flat face into another material,
    each within 2 m over another placement's face, as a marking, and gives
    its faces a copy of their image (`MissionWorld::image_aliases`, the same
    texels) whose texture key is the image's turned (`own_key`); the
    remade textures make that copy from the image's own recipe and pixels,
    mapped by the face's texels, with no pair. Only where the slope
    materials reach (a look other than Classic's, the remade textures, the
    slope materials on); `MERCS_SHEET_MARKINGS=ground` is the control.
    **The others**: over the 108 mission scenes the rule finds buz1's three
    strips alone (`the_markings_are_buz1s_strips_alone`, and the stage's
    census of every kind-5 sheet in both images and height); iva's
    `ASPHALTI` (`TL1IVARD`, `TL1TVAPD`, and the roads inside the remade
    `TL1IVAMF`), bet's streets (`STREET00`, `STREET01`, `SIDEWAL0`), mcc4's
    strips (the same `TL1STRP*` models bound to `STREET00` there) and sig4's
    road (`ASPHALTS`) are paved images no pair names, which draw their own
    recipe already. Drawing only.

Checked (W13's report; `imports/remake/world/w13/` on the share). This
section stays Proposed until he has flown it.
#### L10 (wave 5, stage 7): the 45-50 degree faces smoothed, every remade ground re-carved, lut4 rebuilt; the terrain sheets drawn whole (a placeholder section)

The owner's Q9 of stage 6 ("agreed, smooth them"), Q13 and Q22 (lut's scrap
and lut4's valley under its town: "yes", "yes") and his note 5 (the terrain
"sometimes gets culled while it should still be visible on screen at long
distance"). The account is
[geometric-rollout.md](../world-assets/geometric-rollout.md), section *L10*;
the AI's half of Q10 is ADR 0048's section 17.

29. **A face of 45 to 50 degrees carved smooth** (the ground style's third
    band: `walkable.smooth_limit` 50, `smooth_excess` 3, in every ground
    recipe). Every triangle made from such a face stays within 3 degrees of
    its slope either way and never under 45, with the band's own gradient
    budget on its edges, so the wall reads as one and no facet or foothold
    opens on it; faces under 45 and past 50 are carved as before. Every
    remade ground sheet is re-carved with it, the recipes' seeds unchanged:
    the sheets with no such face come out as flown to the pixel in the clay
    review. A recipe without the band carves as before, the owner's flown
    `model.glb` of all eight recipes byte for byte.
30. **lut4's valley under L9a's structure rule** (`lut4.json`:
    `structure_clear`, with `over_sheet_only`, `close_t_junctions` and
    `refine.max_rounds` 24, three ground-style options only this recipe
    takes): the ground under every structure and wreck of lut3, lut4 and
    lut6 stays the original's, which settles the town's buildings, the scrap
    and the dead Mechs on the remade surface. `over_sheet_only` counts a
    footprint sample only where it lies over the sheet off the floor (the
    valley floor `TL1LUTRC`, a sheet left the original's, lies beside both
    sheets, its samples on their pinned border); `close_t_junctions` joins
    the archive's zero-width T-junction cracks before the carve, which the
    4 m mesh round the town had otherwise opened into a real gap (0.3 m,
    along 1 km of `TL1LUTRB`'s plateau edge).
31. **The terrain sheets drawn to their whole extent under Enhanced**
    (`reach::DrawReach::whole_sheets`, `MERCS_SHEET_REACH=view` for the
    reading). The frame culls a body past the `VIEW` record's far distance
    and a face whose every corner is past it (the original's rules); on
    gra4scn1 (far 800 m, no fog) that took the crags whole from 1.2 km, and
    on iva3scn1 the fogged crests past 1.25 km, archive and remade sheets
    alike, a remade sheet's small triangles more than the archive's large
    faces. A node kind 5 body is culled by the frustum's sides only and
    drawn in the far scenery's pass (no far distance at its faces, the fog
    as read); the radar's plan, the shadow cascades and the image
    enhancement view keep the reading, and so does Classic. A presentation
    rule, not a `Rules` field: nothing the simulation reads moves.

Checked (L10's report; `imports/remake/world/l10/` on the share). The flights'
folder `l10/uv-2026-10-19c/packages` holds every remade ground sheet (L8's,
L9a's and L9b's blocks, re-carved), so a flight takes it in place of their
three. This section stays Proposed until he has flown it.

#### W14 (wave 5, stage 8): buz1's western wall closed, its pits one surface, its runway on the ground (a placeholder section)

The owner's Q9 of stage 7, after flying W12's mesa: "I'm noticing some
broken and unclosed geometry along the western side of the mesa, and some
of the pits on top of the mesa have flat planes overlapping ramped lips of
the pit. can we correct these small anomalies as well? the runway can also
be lowered a bit (it's hovering a bit high off the ground currently, instead
it can be just a few centimeters off the ground plane, enough that we don't
have any Z-fighting)." (The paved runway and the remade '07' decal in the
same answer are a later lane's.) Both presets, `Mesa::Mended`
(`mercs_app::buz1_mesa`), the default, at `RULE` version 44 (a placeholder:
version 34's byte takes the value 2). Read first by drawing the five sheets
flat, each in its own colour, with every open edge marked, from outside the
walls and from the top's edge, in both archives as authored, in W12's
lowered world and in the mended one.

32. **The western wall closed.** Two faults, one W12's and one the
    archive's. *W12's*: `TL1CRCLB`'s and `TL1CRCLC`'s copies of their shared
    seam lie 1.01 units apart in both archives (a unit on `x` and on `z`),
    outside W12's half-unit merge, so `reshape` drew each copy in towards
    its own sheet's rim and the seam on the western wall (`+x`, the HUD's
    west) opened 21 m wide from the foot to the rim; in the tall mesa the
    same copies sit a centimetre apart, invisible. Each copy is now drawn
    in as before and the copies within 2 units of each other as authored
    are then set together at the mean of where they came to (every
    cross-sheet copy lies within 1.01 units of its twin, and no two
    distinct vertices of the mesa within 42). *The archive's*: at five
    notches where a pit breaks through the rim (two on the western wall,
    `TL1CRCLB`/`C`'s and `TL1CRCLB`'s south-western one; the others on `A`
    and `E`) the outer walls' notch corners stand at the 8-bit archive's
    pit depth (4.25 m under the top) while the 16-bit archive cut its pits
    to 9.79 m beside them, leaving a slit 5.54 m tall between the wall's
    notch and the pit's floor; the 8-bit archive's walls and pits meet.
    `close_notches` brings the sixteen notch corners down to the pits'
    floor (none moves in the 8-bit archive). The five sheets' open edges
    reaching under the top go from W12's 49 to none; every wall face stays
    a cliff (the least 65.1 degrees; the most one face moves from W12's
    slope is 20.0 degrees, `TL1CRCLC`'s face over the seam's notch).
33. **The pits one surface, drawn and stood in.** The sheets overlap on the
    top and each carries its own pits, so where one has a pit another's
    flat top runs straight over it (`TL1CRCLD`'s band over `TL1CRCLB`'s and
    `TL1CRCLA`'s pits, over `TL1CRCLC`'s), and `TL1CRCLA` and `TL1CRCLD`
    lay their own flat top over some of their own pits' ramps: a plane at
    the top's height across a pit's lip, the ramp coming out from under it.
    The sheets' undersides at the same height (faces facing down, culled
    from above) close the same pits like a lid from inside, and the support
    stood on all of them, so a Mech walked over part of a pit on nothing it
    could see. Both archives author it (7,355 m2 of upward plane and 7,132
    m2 of underside over pits in the 16-bit archive; the same outlines,
    shallower, in the 8-bit). `clip_pits` cuts every flat face at the top's
    height down to what the pits' faces (the sheets' upward faces at or
    under the top reaching between half a metre and 10 m under it) leave
    uncovered, in the drawn faces and in the collision triangles alike: 20
    faces and 24 triangles into 313 pieces, 14,444 m2 no longer laid over a
    pit. Measured over the lowered top: no flat face at the top's height
    over a pit (W12's 14,444 m2), the top covered where it was on a 2 m
    grid, and at every grid point over a pit the support is the pit that is
    drawn (W12's held a Mech at the top's height over 6,944 m2 of pit).
34. **The runway 3 cm over the top.** The strips (`TL1STRPR`, `S`, `Q`)
    lay 92 cm over the top and the lines (`TL1LINEB`, `TL1LINEC`) 32 cm
    over the strips; they now lie 3 cm over the top and 3 cm over the
    strips, coming down by 89 and 118 units after the drop (their image,
    W13's, unchanged). The world's depth is `f32` over a projection from
    100 to 4,000,000 units (desktop and headset alike): two surfaces `h`
    apart seen from an eye `e` over them at a distance `r` differ by about
    `h r / e` in depth while the buffer resolves about `1.2e-7 r^2 / 100`
    there, so they separate while `h > 1.2e-9 r e`: 0.3 units for an eye
    20 m up at 1.2 km, the top's whole width. 3 units is ten times that.
    The strips are support (kind 5), so a Mech on the runway stands 89
    units lower than on W12's.

A recording made at version 34 to 43 replays on W12's lowered mesa
(`Mesa::Lowered`); `MERCS_BUZ1_MESA=w12` is the control (the flight reads
Custom), `authored` the tall mesa as before. Nothing else of the scene
moves: every other placement's faces and origin, the paths, the markers,
the actors and the statics are W12's.

Checked (W14's report; `imports/remake/world/w14/` on the share). This
section stays Proposed until he has flown it.

#### L11 (wave 5, stage 10): the space station's ice remade, spa1, spa2 and spa3 (a placeholder section)

The owner's Q11b of stage 6 ("(b)": the station's deck remade as L9b
surveyed it, spa1 and spa2 changing too, its artefacts fixed first) and
Q11 (the darker ice: "we'll wait for the station's remake"); his Q18 and
Q28 of stage 9 (spa3 "takes place inside a cave of the station itself";
the cave's walls, fixed by W15 in both presets, held as they are). The
account is [geometric-rollout.md](../world-assets/geometric-rollout.md),
section *L11*. The blocks: the deck `T_1IBTRE` (a slab whose top stands
107.76 m up in spa3scn1 and 1,997.76 m up in spa1scn1 and spa2scn1), the
crags `T_1IBTRA`-`D` and the plate `T_1YFBSC` on it, and spa3's cave under
it, its walls and roof `T_1IBNON` and its floor `T_1ICEFL`. One recipe,
`world_detail/spa3.json`, L8's depth with L9a's and L10's rules.

35. **Sheets that stack** (the ground style's per-sheet fields, each absent
    from every earlier recipe, which rebuild byte for byte). A marker,
    spawn or structure stands on the sheets of its own scenes only
    (`marker_scenes`, `structure_scenes`): spa3's actors stand in the cave,
    106 m under the deck, whose clearings round them were the survey's
    round rims; the deck's own clearings (spa1's and spa2's markers, the
    station's buildings, the crags' feet) fall off over 120 m, under 2.3
    degrees, where they rose at up to 14.8. A
    remade sheet standing on another keeps its carve clear as a structure
    does (`keep_under`, in space, not plan): the crags' feet floated up to
    7.3 m over the survey's carved deck, the thin dark slivers of its
    renders. Two sheets carved toward each other bound each other's room
    (`room_with`): the survey's cave roof came through its carved deck by
    up to 1.6 m. A neighbour's model frame comes to the sheet's by an offset
    read from the placements. The plate is refined, not carved
    (`carve_scale` 0); the cave's flat floor, the deck where spa3's floor
    plane crosses its underside, the walls' foot and the crags' feet keep
    their floor levels (`floor_levels`, `floor_line_touch` on both sides).
36. **The cave keeps W15's rule** (`keep_facing`): no remade face of the
    walls and roof turns past the horizontal from its original face's, so
    every overhang still faces into the cave and down, and RULE 55 (an
    actor stands only on a face that faces up; a Mech meets a wall from the
    side it faces) holds over the remade cave as over the original's. L8's
    carve unheld turned 6,151 of the survey's wall triangles (60,000 m²)
    to face up, ground inside the rock; the ledges and rock blocks are left
    out of the walls' carve, whose steps the rule would hold back into
    teeth.
37. **world-sheet-check over a mission with no relief.** The space
    missions' relief has no amplitude, so the control that keeps the check
    from proving nothing elsewhere finds no gap there; such a placement is
    judged by its floor border against the plane, its border kept, its
    lowest point, its markers and its structures, and a sheet the scene
    lifts wholly off the plane meets nothing. A floor line is kept where
    its points lie on the other's surface, and a structure more than the
    support's band over a sheet's ground does not stand on it.

**L11b's amendment (wave 5, stage 13): the seams inside a border.** The
owner's Q11 of stage 10: "there is one region not far from where the player
spawns with a narrow unfilled face that looks through the surface. It looks
to be an improperly closed seam between two geometry sections." Two seams
of spa3's cave, 54 to 124 m from the start on the ramps down from the spawn's
ledge, had opened: the walls' foot rests on the floor's ramp inside the
ramp's border (112 m of it), and the ramp's side rests on the walls' face
inside theirs (72 m). Each sheet pinned its own border, as item 35's
fields and L8's rule do, but carved the surface under its neighbour's, so
the walls' foot hung up to 1.52 m over the carved ramp and the ramp's side
stood up to 1.57 m off the carved wall: from the start they read as light
slits across the ramp. The archive's cave is closed there (its widest gap
1.4 cm, as now).
A sheet's `keep_seams` names the neighbours whose open edges may rest on it:
where one lies within 2 cm of its original surface and off its own border,
every triangle under it keeps the original's surface and the carve comes in
over the border's falloff, as from the border; the level-of-detail sidecars
pin those corners too (remake.json's `stats.seam_held_positions`), so no
level or morph between levels moves them. The walls and the floor name
each other; nothing else on spa1-spa3 had a seam open (a world-space audit
of every open edge against every other block, before and after). The
remade triangles are the cave's collision under Enhanced, so the seams were
in the collision too; W15's walks and jumps over the corrected packages are
in L11b's report.

Classic draws and collides with the original's ice (W10's refusal). Checked
(L11's report; `imports/remake/world/l11/` on the share). This section stays
Proposed until he has flown it.

#### terrain-1 (round twenty-four): the out maps' craters and mountains remade (a section; terrain-2 adds its own)

The owner, 2026-11-14: "redo the 3D geometry of any scenes that feature
bespoke 3D geometry originally (mountains, craters, etc) on maps such as
out1scn1, out2scn1, etc that have not yet had these assets improved." The
account is [geometric-rollout.md](../world-assets/geometric-rollout.md),
section *terrain-1*. Section 5's rules, L8's recipe and L9a's, L9b's and
L10's additions stand unchanged: one recipe (`world_detail/out1.json`), the
border pinned, carved inward only, the walkable limits and the 45-50
degree band, every marker, spawn and structure of every placing scene
clear.

- **The blocks and where they reach.** out1scn1 to out4scn1 place the same
  381 pieces: 17 pairs of crater pieces (a rim and its bowl) and 17
  mountains. 35 blocks are remade: nine crater pairs and the mountains. The
  mountains are shared with dom1scn1, rog1scn1, med1scn1 and myb1scn1
  (terrain-2's batch, which takes these packages and builds none of them),
  so the remake reaches those four scenes at the heights they place them.
  The eight small crater pairs (26 to 73 m across, under 4 m high: 242 of
  each out map's pieces) stay the original's, since the carve cannot reach
  them (a trial carved at most 0.4 m).
- **A sheet's own floor levels.** L9a's `floor_levels`, as a field of one
  sheet: the foot of a sheet authored over the floor (six of them, 1 cm to
  0.54 m up), so the carve takes nothing above it below it, and the line
  out1scn1's and dom1scn1's floor crosses two mountains placed lower than
  authored. Absent from every earlier recipe, so their packages are
  unchanged.
- **A sheet meeting the floor at points** (`world-sheet-check`): a crater
  bowl that comes down to one corner on the floor has no floor edge, and
  the check had nothing to measure. Where an original has no floor edge
  and no floor crossing and the relief needs a floor border, its corners
  on the floor are floor borders of no length, sampled, kept and measured.
  Every earlier sheet has a floor edge, a crossing or no relief, so its
  check is unchanged (nine flown scenes compared row for row).

Checked (terrain-1's report; `imports/remake/world/terrain-1/` on the
share): 2,773 archive triangles become 139,897 in 35 packages; 455 of 455
placements in eight scenes meet the relief within 0.01 m with the border
kept (moved and lost 0.0000 m); 16 markers and spawns over the sheets
dropped 0.000 m; 9 structure rows (a building on two mountains in out1 to
out3, the dropship wreck on a crater rim in out3) stand on ground moved
0.0000 m. The random areas that place ten of the mountains are not
checked. No `mercs-sim` change, no `Rules` field, no RULE version, no
client change; the out maps are not added to the scenes a game played
draws remade by default. Classic draws and collides with the original's
(W10's refusal). This section stays Proposed until he has flown it.

The evidence (lane terrain-1b; the rollout's *In the client*, *The clay
review* and *The GTX 960*): the level-of-detail sidecars built
(`lods-2026-11-14b`, the flights' folder now); the clay review of all 35
sheets passes its checks; the client's frames change on every placing
scene (0.24 M to 8.27 M px from the fixed cameras), and not at all on
out1 as flown today, under Classic with the lever forced on, or on sig2
with the folder added. On the GTX 960, out1's whole frame goes from 16.3
to 20.9 ms at the start and from 21.7 to 25.7 ms stood at a marker: the
GPU adds 0.9 and 0.3 ms, the CPU 2.7 and 3.5 ms, most of it L12e's
per-view cull of the relief under the 139 sheet placements, which on out1
leaves out nothing the GPU notices (`MERCS_RELIEF_UNDER_SHEETS=drawn`
gives 2.5 ms back with the same picture). Whether to make that cull pay
its way is the owner's question (terrain-1b, Q2); nothing here changes it.
*(Answered the same night by lane relief-cull, ADR 0077's amendment: the
cull asks a grid of the open borders once a map, 0.02 ms a frame on out1
on the GTX 960 instead of 2.49, the picture identical in RGB.)*

#### terrain-2 (round twenty-four, 2026-11-14): the rest's census; batch 1, sig1, dom1, med1, myb1, rog1

The owner's ask of that evening: "redo the 3D geometry of any scenes that
feature bespoke 3D geometry originally (mountains, craters, etc) on maps
such as out1scn1, out2scn1, etc that have not yet had these assets
improved." Section 5's rules, L8's recipe and L9a's, L9b's and L10's
additions stand unchanged. The account is
[geometric-rollout.md](../world-assets/geometric-rollout.md), section
*The rest: the census (terrain-2)*.

**The census.** 65 scenes and random areas outside `REMADE_SCENES` place a
terrain sheet; by the blocks they share they fall into 30 groups, and into
six batches of about five maps each, the cheapest first. sig3 and sig4
place only sig2's remade canyon; bet1 to bet5 and the airport only flat
city blocks and strips; everything else has relief of its own. The out maps'
17 mountains (`TLAMTN*`) are placed in dom1, med1, myb1 and rog1 too, so
one lane builds them (terrain-1, carved clear of all eight scenes) and the
other takes them (the lanes' notes, 18:45 and 19:05). Solaris's arenas,
gra3's and gra5's hull, mcc4's and mcc7's pad and buz1's mended caldera are
architecture or structures in sheet form, or carry a rule of their own: a
survey before any build. The random areas are not checked: the check takes
a mission scene, and no random contract launches without its source data.

**Batch 1: sig1's mesas, the mountains of med1, dom1, myb1 and rog1, rog1's
spire.** Three recipes (`world_detail/sig1.json`, `med1.json`, `rog1.json`)
carve batch 1's own 26 blocks; terrain-1's 17 mountains stand beside them in
every check and render. Nothing new in the detail pass or the check; two of
the existing rules decide what moves:

- **A foot above the model's zero is the floor.** `TLAMTNGA`, `GB` and `IA`
  rest on a foot 0.15 m up their own model. Pinning only the model's zero,
  the carve took the foot 14 cm down and the check failed them in all three
  scenes that place them (their border moved 6.8 to 9.6 m); L10's
  `close_t_junctions` did not hold `GA`'s apron. L9a's `floor_levels`
  [0.15] does: the foot is pinned and nothing under it is carved.
  `TLAMTNAA` to `AD`, which the scenes place at two heights 0.28 m apart,
  keep both lines as sur1's hills did ([-0.28]).
- **A sheet left the original's holds the remade one under it** (L9b's
  rule): med1's flat road `TL1IVARD` runs under five mountains (`AA`,
  `AD`, `GD`, `LA`, `LC`), hidden there in the original, and stays
  uncarved with 10 m round it in all four scenes; rog1's five ledges stand
  on the spire, which is refined but carved at most 0.68 m. Both are the
  owner's to choose (`notes\questions.md`, terrain-2, 2 and 3).

sig3 and sig4 place only sig2's canyon and hill, but those were carved for
sig2's markers alone, and two of their spawns land 2 to 3 m lower on them;
they are not checks only, and the choice is the owner's (question 1).

Checked (terrain-2's and terrain-2b's notes; `imports/remake/world/terrain-2/`
on the share): 2,793 archive triangles become 696,434 in 26 packages; 105 of
105 placements in five scenes meet the relief within 0.01 m with the border
kept (moved and lost 0.0000 m); the 25 markers and spawns over the sheets
dropped 0.000 m on ground of the same slope; 22 structure rows (dom1's ATV
and mobile HQ, med1's road, rog1's ledges) stand on ground moved 0.000 m. The
flights' folder is `lods-2026-11-14e` (the packages with L12's
level-of-detail sidecars). **On the GTX 960 sig1's mesas cost about 6 ms a
frame** at the start (whole frame 20.6 -> 26.5 ms: the GPU 3.8 ms, the
simulation's step 1.5 ms, the relief's cull under the sheets 0.8 ms) and
med1's mountains 2.8 ms; the sidecars save 1.1 ms of sig1's GPU. In the
client (checklist 22's build, the flight environment): the remade sheets
draw, collide and take M9's variety in all five scenes, every self-test
passes, and the controls change nothing (sig1 with the lever and only the
flown roots, Classic on sig1 and med1 with the folders forced in, bet1:
0 px). No client or `mercs-sim` change, no `Rules` field, no RULE version: the
packages draw and collide only with the world assets lever on and their
folder in the roots, under Enhanced's relief. This section stays Proposed
until he has flown it.

**Batch 2 (terrain-3, 2026-11-15): dou1, rec2 and wou1's mountains, iva2's
and iva4's snow ridges.** Two recipes (`world_detail/dou1.json`,
`iva2.json`) carve the 16 blocks the five scenes place; nothing else stands
there but flat roads. Twelve of dou1's 13 mountains are batch 1's and
terrain-1's shapes authored again, so their floor levels carry over, with
one correction and one new rule
([geometric-rollout.md](../world-assets/geometric-rollout.md), *Batch 2*):

- **The foot is on all four.** `TLAMTNQA` to `QD` (med1's `IA` to `ID`
  again) all rest on the 0.15 m foot batch 1 found on `IA`; the check failed
  `QD` without it (and `QC` at a coarser trial), so all four take
  `floor_levels` [0.15].
- **A split between two floor levels is raised to the upper one**
  (`floor_split_up`, a new field of the detail pass, absent from every
  earlier recipe, whose packages come out byte for byte as before: rog1's
  spire and med1's `GA` and `AA` rebuilt as the control). `TLAMTNWA`'s apron
  lies between the model's zero and corners 1 cm under it, the scenes'
  floor; split there, its midpoints sat in the check's floor band and the
  check counted their edges as floor border up to 27 m from the original's.

**A frame budget, met at L8's density.** After batch 1's sig1 cost the GTX
960 about 6 ms, the orchestrator set about 2 ms a frame per scene, with the
level-of-detail sidecars. L8's refinement and a trial with every edge 1.5
times as long were both built, checked and timed at the starts of dou1 and
iva2 before the sidecars: L8's cost 1.75 and 1.25 ms of the whole frame (the
trial 1.10 and 0.85), so the standard density is kept.

Checked (terrain-3's notes; `imports/remake/world/terrain-3/` on the share):
1,993 archive triangles become 266,425 in 16 packages (107,104 in each of
dou1, rec2 and wou1; 159,321 in each of iva2 and iva4); 48 of 48 placements
in five scenes meet the relief within 0.01 m with the border kept (moved
and lost 0.0000 m, `WA`'s raised apron 0.0087 m); the one marker over
`TL1IVAMD` in each iva scene stands where it stood. The flights' folder is
`lods-2026-11-15e`. No client or `mercs-sim` change, no `Rules` field, no
RULE version; none of the five joins `REMADE_SCENES`. This section stays
Proposed until he has flown it.

#### out1-world (2026-11-21): the out maps' craters and mountains made anew (Proposed)

The owner, on checklist 23, of terrain-1's craters and mountains: "still much
too angular and sharp [...] create something new from the base assets rather
than simply applying a modifier to the existing asset [...] The intention of
the assets matters more than accuracy of retaining the old geometry. The
approximate shape and size should be loosely maintained". He chose out1scn1 as
the map to settle the new baseline on, and agreed its scope and tolerances in
session on 2026-11-21. The account is
[terrain-anew.md](../world-assets/terrain-anew.md).

**Section 5's two rules do not hold for a sheet made anew, and are replaced for
it.** A carve keeps the original's border and lies behind its faces; a mesh
grown from the original's measures (`tools/remake/world_terrain_synth.py`) has
its own outline and heights. What it must keep instead, checked by
`mercs-remake world-sheet-check --outline new` (the default mode, for every
carved package, is unchanged to the byte):

- **Inside the footprints.** No border and no corner over the ground lies
  outside the union of the scene's original sheet footprints: the relief is
  exactly zero only there, and section 5's reason stands (zero is the only
  height a shared block can meet in every scene).
- **Seated or joined.** Every border sample is on the ground or in it (never
  over it by more than 1 cm, never under it by more than 0.6 m), or lies on
  another sheet's border within 1 cm. A group of sheets whose borders join is
  meshed once and cut, so a seam's corners are shared.
- **On the plane, not under it.** The outline lies exactly on the reference
  scene's floor; where another scene's floor is lower, a wall goes straight
  down to it. A surface under the plane is what a Mech stands on there (the
  support takes a sheet wherever one lies under it), so a buried foot is a fall
  at every outline: the first build had one, and the climb probe found it.
- **No structure buried deeper than it was** (`--structure-rise`, 1 cm by
  default). Every structure over these sheets stands on the floor; a mountain
  is drawn back from one, a crater passes under one as the original's did.
- **What the AI could walk stays walkable in kind**: ground the original let
  it walk (faces under 40 degrees) is capped under 40, and one spur from the
  floor to each mountain's shoulder is kept under it. Markers and spawns over a
  sheet get gentle ground and stand on the new surface (ADR 0067); their
  heights are not held.

Sections 6 and 7 stand unchanged: the lever, Classic drawing and colliding with
the original's, collision with the package's own triangles under the relief
rule, the flight recording each sheet by its digest. No `mercs-sim` change, no
`Rules` field, no RULE version, no client change but the climb probe's own test
(`b6039d81`: it held a walk's feet to the top's height though the walk stops
4 m short). The out maps do not join `REMADE_SCENES`.

Built (`imports/remake/world/out1-world/lods-7` on the share): all 51 sheets of
the out maps, 17 mountains in eight groups and 17 crater shapes, the eight
small ones terrain-1 left the original's among them; 2,547 archive triangles
become 161,557; out1scn1 draws 249,828 at the full level over 381 placements.
Summits within 6% of the original's, craters 4 to 16% narrower (a round outline
inside the octagon), every range with more ground under 40 degrees than it
had. Checked: 381 of 381 placements on each out map and every placement on
dom1, rog1, med1 and myb1 (one structure allowance: out3's dropship wreck over
a crater whose rim is 2.4 m higher under it at one point); the self-test, the
stand and climb probes, Classic identical in RGB with the folder forced. On the
GTX 960 the GPU pays what terrain-1's set cost it (10.28 ms the original, 11.15
terrain-1's, 11.29 anew at out1's start) and the CPU 0.85 ms more than
terrain-1's, for 242 more placements drawn remade.

**Not decided here, and the owner's:** whether the craters' slope band and the
ground's cover on a sheet (the surface, his second step) are built as lane
out1-surface previews them; whether the small craters are worth their CPU on
the GTX 960; the same method on the other maps. This section stays Proposed
until he has flown it.

**Amended 2026-11-27 (`fleet/fixes-35`): a sheet's back may dive under the
ground, behind its face.** The mcc maps' canyon walls (`TL1MCCIW` on mcc2scn1,
`TL1MCRVA` and `TL1MCRVB` on mcc3scn1 and mcc6scn1) are one-sided ribbons
leaning back over a band 10 to 119 m deep; play is in front of each, nothing is
placed behind. Asked what should stand behind a face made anew, the owner
chose "A tableland" (a plateau about 350 m deep), and of the ways to build it
within these rules, "B: tableland, back dives under": the relief behind the
walls rises and falls -58 to +51 m at strength 20 and differs between mcc3scn1
and mcc6scn1 behind the same wall, so no outline back there can lie on the
ground in both scenes, at every strength. Two rules above are therefore set
aside **in a region the package names and nowhere else**: `remake.json`'s
`beyond` (polygons of `[x, z]` in metres in the sheet's model frame). In it a
corner may stand over the ground outside every footprint, or lie deeper than
`--bury` under it; a border sample there that is neither seated nor joined
passes as *dived* when it lies under the ground at both strengths, at any
depth, and one that stands over the ground still fails
(`world_sheet_check::measure_outline`, its tests
`a_back_that_dives_under_the_ground_passes_only_in_its_beyond_region` and
`a_packages_beyond_is_read_in_metres_from_its_remake_json`). Outside the region
the face, its foot and its ends are judged as any sheet's: the first and last
rules are not loosened by a command-line limit. A package without the field is
checked exactly as before (the boulders and the butte: the same rows).

What the client does with such a sheet was read, not changed: the relief's
masks stay the archive's (`relief_masks::from_world`), so the ground behind is
the relief's own and the back's cliff meets it where it crosses; the relief
under the top is left out only where the sheet wholly covers it a metre or more
over it (`relief_under_sheets`), never over the buried part of the back; the
back's cliff must not stand exactly upright (`world_assets::wall_tops`,
`buried`). The tops are bare of the world dressing's props (the owner: "No
props on top").

**Amended 2026-12-12 (world-remake-13, lane decksnow4): a material may carry
an albedo tint.** Section 3 holds: a package carries no images and binds the
mission's by pixel key. The owner, of the iva bridge's deck snow (checklist
10, E12): "dulling the snow on the deck a bit to match the dulled snow look on
the asphalt of the road". A package cannot do it with an image (the iva
missions bind one snow pair; `docs/world-assets/detail.md`, lane decksnow3's
amendment), so a GLB material's `extras` may now hold `albedo_tint`, `[r, g,
b]`, each in `[0, 1]`: where the remade textures are drawn (a look other than
Classic's), the Enhanced client gives that material's faces a copy of their
image (`MissionWorld::image_tints`, beside W13's `image_aliases`) whose remade
texture is the image's own recipe with its albedo multiplied by the tint in
linear light, and with no slope pair (W13's rule for a copy). The copy keeps
the image's texels, so wherever the remade textures are not drawn the faces
draw as the image. A material without the field draws as before; one whose
field is not three numbers in `[0, 1]` is drawn untinted and the load log
says so (`world_assets::tint_of`); `MERCS_WORLD_ASSETS_TINT=off` draws every
tinted material untinted (the control). The tinted albedo is made from the
recipe's texels and its BC7 blocks are kept by those texels, never under the
recipe. A client older than this reads the material by the first 64 digits of
its name (`<key>.tint`) and ignores the field: it draws the material as the
key's, untinted. Nothing a server or the collision reads changes.
