# ADR 0022: The shell may carry authored geometry; a mission may not

- Status: **Accepted**, 2026-09-12, with all four open questions answered by
  the owner and built the same session. The direction is his, given after
  flying the archive-assembled hall: the game's own Mech bays are "a bit hammy"
  and he wants one "more akin to the one in MechWarrior 5", authored by this
  project. **Unflown**; nothing below is confirmed until he has flown it.
- Extends [ADR 0021](0021-the-shell-ui-system.md), which made every
  interaction-heavy screen new work rather than a reproduction, and
  [ADR 0015](0015-hardware-rendering.md), whose device seam the hangar pass
  draws through.
- Supersedes the asset choice recorded in
  the campaign plan's milestone 3 and built in
  `aedba8c`, which composed the hall from `S_BMHGRA` and `S_BMHGRC`.

## Context

**This project has never drawn a polygon it did not decode.** Every model, every
texture, every placement on screen comes out of `MW2.PRJ`, and the register of
deliberate departures in
[divergences-from-the-original.md](../divergences-from-the-original.md) is a
register of *rules* changed, never of *content* added. That is not an accident
of scope. It is what lets a corpus test measure the archive rather than this
project's opinion of it, and it is why a flight report about geometry has always
been answerable by reading a record.

The shell is already an exception in one direction. ADR 0021 accepted that every
campaign screen is new work on a modern toolkit, because the original's shell is
a different program with a different renderer and reproducing it was never the
goal. The P0 design board went further and asked for "a glass shell over the
game's own rendered hangar" — new interface, original scenery.

`aedba8c` built that hangar out of the archive and the owner has now flown it.
The scenery half of the board's sentence is the half that does not hold up: the
game's Mech bays are period set-dressing, sized for a mission seen at speed from
a cockpit, and a UI that a player will sit in front of asks more of them than
they were drawn to give.

## The measurement that constrains any answer

**The renderer is flat-shaded, per face.** `mercs_render::submit` computes one
normal, one Lambert term and one dynamic term per face, from the face's own
winding and its centre, and writes that single intensity to every vertex of the
fan. There are no vertex normals in the pipeline and no smooth shading anywhere
in it, because the original has none.

That is the fact any MechWarrior 5 comparison has to start from, and it rules
out the obvious plan. MW5's bay reads the way it does because of soft shading,
shadowing and material response. **None of those can be had by authoring better
geometry for this renderer.** What authored geometry *can* buy here is:

- **form**, since flat shading makes every facet legible — density of geometry is
  the only modelling tool that works;
- **texture**, which does the work shading cannot: panel lines, grime, wear, and
  bright strips that read as emissive because nothing else in the frame is;
- **point lights**, which do work — `Lighting::dynamic` is honoured by both
  backends, per channel, with a box radius. But they are evaluated **at face
  centres**, so a light falls off across a surface only if the surface is
  subdivided. A floor of one quad takes one light value.

So there is a second decision hiding inside the first, and it was taken
deliberately rather than discovered: **whether the hangar pass may use a shading
path the mission pass does not.** The hangar is not a mission and reproduces
nothing; giving it per-vertex lighting touches no recovered law. It is, however,
the first place where the two backends' shared submission stage grows a second
mode, and that stage's single implementation is what ADR 0015 bought. Question 3
below is the answer and the three conditions it was taken under.

## Decision

**Accepted:**

1. **The shell may draw geometry this project authored.** The hangar is
   presentation, it is reached only from the shell, and no mission, no
   simulation and no corpus test may depend on it.
2. **A mission may not.** Every polygon in a mission stays the archive's. This
   is the line that keeps the recovery honest, and it is the whole content of
   this decision; everything else is how.
3. **The archive-assembled hall stays runnable**, as every departure in this
   project does, behind a lever — `MERCS_HANGAR=archive` — so that what
   `aedba8c` built is a comparison rather than a deletion.
4. **Authored content lives in the repository and is licensed with it**, and no
   archive texture is copied into it. Authored geometry **may wear** archive
   textures, resolved by name from the player's own archive at load; see
   question 2 below for what that does and does not mean.

## What this costs, stated before it is accepted

- **The corpus-test property weakens for the shell.** `corpus_hangar_parts`
  measures the archive and no longer describes what is drawn. It has been
  **narrowed rather than deleted**: which of the archive's bays are finished and
  which were never textured is a fact about `MW2.PRJ` and stays true whatever
  the shell draws, and it is still the check on the parts
  `MERCS_HANGAR=archive` assembles.
- **Something has to author the content.** This project had no asset pipeline,
  no importer, and no dependency that could become one. What it has now is a
  scene language of its own — five hundred lines of parser and tessellator, no
  dependency, no binary asset — and a text file that is the hall. That is a
  thing to maintain that did not exist before.
- **A flight report about the hangar stops being answerable by reading a
  record**, which is the property that has made every other geometry fault in
  this project findable. What stands in for it is that the hall is a text file
  with named parts: a report about a thing in the bay is answerable by reading
  the line that put it there.

## How the line is held

`architecture::no_mission_crate_knows_the_authored_scene_format` scans the
sources of `mercs-app`, `mercs-assets`, `mercs-sim` and `mercs-formats` for the
names that only exist because something authored geometry, and fails if one
appears. `mercs-render` is deliberately not on that list: it carries the smooth
path, which is a way to shade geometry and not a way to author it.

## The four questions, and the answers taken

**1. How authored geometry enters the build: a declarative scene the client
reads.** `assets/bay/mech-bay.scene`, parsed by `mercs_client::bay::scene`.
Boxes with a transform, a surface, a subdivision count and a side set; named
images, point lights, camera numbers, and a `define`/`repeat` pair so a stall is
written once and stood seven times. It is read at load and `MERCS_BAY_SCENE`
points at another copy, so the hall's proportions, its tiling and the reach of
its practicals can be changed and looked at without a Rust toolchain. That was
the argument for this answer over the other two and it is the property to
protect.

**2. Where the textures come from: the archive's own, on authored geometry.**
A scene names an image by its `CEL` symbol — `SLMETSPC`, `SSMESH`, `SLIGHT` —
and the client resolves it from the player's own `MW2.PRJ` at load through the
same decoder and the same two gates a mission's face image goes through. **No
archive bytes are in this repository.** What is here is the name and the
geometry. `--selftest-surfaces <prefix>` writes a contact sheet of a family, so
choosing a surface is a thing somebody can do by looking.

This is the murkier of the two lines the context named and it stays murky: the
geometry is authored *against* art the repository does not carry, and a bay
built against an archive that will not give an image up is a bay with a grey
panel in it. That is counted (`Bay::unbound`), named (`Bay::missing`) and
printed by the self-test rather than hidden.

**3. The hangar pass gets its own shading path: yes.**
`mercs_render::submit::Stage::faces_smooth` over `raster::SmoothFace`, which
carries a normal at every corner and evaluates the light there rather than at
the face's centre. `device::VertexShading` is what a submission says with, and
it is **the first second mode in the stage both backends share** — the thing
this ADR said would be a cost and is. What it bought is the measurement above:
a pool of light now falls off across a quad without the quad being a grid.

Three things keep the cost contained, and they were the condition for taking
this answer:

- **`VertexShading::Flat` is the default and every mission pass issues it.** A
  device that ignored the field would draw every mission exactly as before.
- **No vertex record changed.** `DeviceVertex` already carried a per-vertex
  intensity; both devices took the first vertex's, the software one by reading
  `vertices[0]` and the hardware one by declaring the varying `flat`. The
  smooth path changes the interpolation, not the data.
- **`Face` did not grow.** Corner normals are ninety-six bytes on a record a
  mission moves by the hundred thousand, so `SmoothFace` is a second type that
  only the bay builds.

One thing did change in the recovered law's shape, and it is labelled rather
than buried: `Lighting::directional` scales the directional half of
`ambient + (1 − ambient) × lambert`. It is **one** for every mission and for
every corpus test, where the expression is the recovered one exactly. The bay
turns it down because a hall is indoors and the recovered expression has no
handle for that — the term runs to full on any surface square to the light and
its `abs` lights both sides, so an axis-aligned room has a floor at nine tenths
of full whatever its ambient is, and every pool laid on that floor is clipped
away by the clamp. The first flight of the authored bay looked exactly like
that.

**4. What "more akin to MechWarrior 5" means:** written down in
the brief before anything was modelled, as the table of
what the reference asks for against what this renderer can give. What was built
is the **yes** and **partly** rows: an enclosed hall rather than an open row, a
Mech in a stall between two service towers, catwalks at two heights, crane rails
and a hoist overhead, machinery along the back wall, grated pads, painted floor
markings and bay edges, lit ceiling panels, and warm pools under the practicals
against a cool fill. The **no** rows were not attempted.

## Still open

- **The hall has not been flown.** Everything above is a picture from
  `--selftest-hangar` and `--selftest-shell`, and this project's rule is that
  the owner flies a change and reports.
- **A point light's reach is a box with a hard edge**, because the recovered law
  has no distance falloff. The scene answers it by splitting the surfaces a
  light lands on and by keeping every radius small enough that the edge falls in
  shadow, and it does not answer it completely.
- **Whether the bay should be tuned further is a scene-file question**, not a
  code one, which is the whole point of answer 1.
