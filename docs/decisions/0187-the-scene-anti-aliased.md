# ADR 0187: The scene anti-aliased, SMAA over a flight's finished scene

- Status: **Built**, 2026-11-10, item 2 of the next ten.
  Drawing only: no `RULE` version, nothing the simulation reads, no wire
  change. The hardware renderer, under either look and in a headset. **On
  by default for a game played** (the owner, 2026-11-10, below); none for
  a run that never reads the machine's settings, so a self-test's frame is
  the frame drawn before, to the byte. Unflown.
- Related: [ADR 0186](0186-a-render-scale.md) (the render scale and FSR,
  which this runs before).

## Context

The flight draws one sample a pixel and has never had anti-aliasing, so
every edge that is not level or upright is a staircase. With the render
scale that matters more: FSR sharpens a staircase along with everything
else, and AMD's own guidance is to hand FSR 1 an anti-aliased picture. The
owner (2026-11-10), making FSR the default filter: "We don't yet have
Anti-Aliasing implemented so it may be worth doing that also and then
evaluating the look with FSR at 67% render resolution at a 1080p target
resolution."

Three kinds were open.

- **Multisampling.** Every one of the scene's 26 pipelines and both of its
  depth readers would change, it smooths the edges of faces and not the
  edges inside a keyed texture (a tree's leaves, a fence), and it
  multiplies the pixels a card writes, which is the one thing the GTX 960
  cannot afford.
- **A temporal resolve.** The best picture, and the one the shell's rooms
  already have. It needs each pixel's motion, which the flight does not
  produce (ADR 0186, *FSR 2, 3 and 4*): a plan item of its own.
- **A post-process over the finished scene.** It reads the colour alone,
  so it smooths every edge whatever drew it, costs a few passes at the
  scene's size, and fits the seam the render scale made. This is the one
  built.

Of the post-process methods, SMAA keeps text sharper than FXAA, since it
blends only along the edges it finds and by the shape of each staircase,
and its reference is under a plain MIT licence. FXAA's reference was not
found under one.

## Decision

**What it is.** SMAA 1x at the reference's HIGH preset, colour edge
detection. Three full-screen passes over a flight's finished scene: the
edges between unlike neighbours into a two-channel target; for each edge
pixel, how far the staircase runs each way and what crosses its ends,
looked up in the reference's two tables as how much of the pixel the line
covers; then each pixel blended with its neighbour across the edge by that
much.

**Where it runs.** `Device::finish_scene`, where the tail ends the scene:
after the fade, the flash and the vignette, before the render scale's
scale-up and before the panes and the HUD. It works at the scene's size,
the window's at 100 percent and the smaller scene's below it, so FSR is
handed a smoothed picture. The HUD, its panes and the menus are drawn
after and are untouched.

**The port** (`hardware/smaa.wgsl`, `hardware/smaa.rs`).
`SMAAColorEdgeDetectionPS`, `SMAABlendingWeightCalculationPS` and
`SMAANeighborhoodBlendingPS` and what they call from the reference
`SMAA.hlsl`, in WGSL, their arithmetic kept line for line. The two tables
are the byte arrays of the reference's `AreaTex.h` and `SearchTex.h`
written out unchanged (`third_party/smaa/AreaTex.bin`, 160 by 560 texels of
two bytes, and `SearchTex.bin`, 64 by 16 of one) and compiled into the
client. MIT: the notice is at the shader's head, the licence and a
provenance note are in `third_party/smaa`, and `tools/package-client.ps1`
copies the licence into a package's `licences/`. Departures, listed at the
shader's head: the offsets the reference's vertex shaders hand on are
worked out in the fragment stage; no predication, reprojection or stencil;
the last pass blends the frame's stored values as they are.

**The device.** A frame asks after it begins (`Hardware::anti_alias_scene`;
`begin_frame` forgets the asking). Where the scene ends, what is recorded
goes to its frame, then the three passes take the scene from the frame
texture it stands in to the other, as the fade and the vignette do. The
edges' and the weights' targets are made at the scene's size on the first
asking and made again when it changes.

**The setting.** `Graphics::anti_aliasing`, `off` or `smaa`, **SMAA by
default** (a file from before the row takes it); the lever
`MERCS_ANTI_ALIASING` over it; the row "Anti-aliasing", OFF or SMAA, under
the Upscaling row. At once. **A run that never read the file draws none**
unless the lever names it (`anti_aliasing` answers `off` there), so the
self-tests and the archive suites draw the frames they always have.

**Who asks.** A flight's frame under the hardware renderer: the desktop's
under either look, and a headset's eyes. The full-screen map, the shell's
rooms (which have their own temporal pass) and the software renderer do
not.

**The owner's answers** (2026-11-10, after the stills: "That looks great
to me"): on by default, "Yes, lets have it on by default"; Classic,
"Classic gets SMAA too"; the headset, "Yes". As first built it was off by
default and asked only by a desktop flight not under Classic's look.

## Measured on the GTX 960

The R2 over SSH, 1920x1080, Enhanced, the census's cases `city` and
`fight`, two repeats with the second in reverse order, within 0.04 ms
(`<lane-scratch>\frame960\results\20261110-230319-smaa1\`). GPU busy,
ms:

| Case | Scene | No AA | SMAA | SMAA's cost |
| --- | --- | ---: | ---: | ---: |
| City, cockpit | 100% | 11.89 | 12.84 | 0.95 |
| | 67%, FSR | 7.89 | 8.36 | 0.47 |
| Heavy fight | 100% | 30.64 | 31.72 | 1.08 |
| | 67%, FSR | 17.04 | 17.56 | 0.52 |

SMAA costs about a millisecond at the window's size and about half of one
at 67 percent, where it works on under half the pixels. The heavy fight at
67 percent with FSR and SMAA is 17.56 ms of GPU (57 frames a second)
against 30.64 at the whole with neither (33).

## What it looks like

`bet1scn1`, Enhanced, the dressing on, 1920x1080, the cockpit still, 1:1
crops in `<lane-scratch>\quality\compare\`:

- `aa-100.png`: 100 percent without and with SMAA. The roofs against the
  sky and the trees' outlines lose their staircases; the dash's text reads
  as before. 1.2 to 2.1 percent of the three hardware stills' pixels
  differ, all along edges, and the software renderer's stills, the
  mission menu's pages and the two atlases not at all.
- `aa-67-fsr.png`: 100 percent with neither over 67 percent with FSR over
  67 percent with FSR and SMAA. With SMAA the buildings' edges at 67
  percent are cleaner than without it.

## Tests

- On a device (`smaa_smooths_a_staircase_and_leaves_flat_and_upright_alone`,
  ignored without an adapter): a white-over-black staircase laid over the
  frame comes back with in-between values on 40 or more texels, all within
  two texels of the diagonal, and every texel away from it as it went in;
  a flat frame and an upright edge come back as they went in; a frame that
  does not ask comes back as it went in.
- Without one: the shader validates and carries the reference's notice;
  the tables are the reference's sizes; the setting is off until chosen
  and the lever wins.
- Client 1,486 passed, none failed, 267 ignored. Clippy and fmt clean.

## Consequences

- With the setting off nothing is drawn and nothing changes: `bet1scn1`'s
  16 stills are identical in RGB to the flight build `4d1788ae`'s.
- The cockpit and its displays are part of the scene, so the dash's text
  takes the pass too. It stays readable in the stills, slightly softer at
  its diagonal strokes.
- SMAA 1x smooths the edges of one frame. It does nothing for an edge that
  crawls as the view moves or for a thin line that breaks up at a distance:
  those are what a temporal resolve is for.
- The device holds two more targets at the scene's size while a flight
  asks (about 12 MiB at 1920x1080) and the two tables (176 KiB).

## Not yet checked

- **In a headset.** The eyes are drawn side by side in one frame, so the
  pass runs over both at once and the column where they meet is an edge to
  it. An upright edge is left alone, so nothing should cross, but no
  headset has flown it and its cost at the eyes' size is unmeasured.
- **Under Classic's look in a flight.** `bet1scn1` under Classic with the
  lever passes its self-test and differs from Classic without it only along
  edges; the owner has not flown it.
