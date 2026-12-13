# ADR 0082: sol1's billboard drawn from its strokes, in a sliver of video memory, with a halo (Enhanced)

- Status: **Built**, 2026-10-22, wave 5's P12; unflown. The number is a
  placeholder until integration. **No `RULE` byte**: drawing only. Nothing
  the simulation reads, no recording's replay and no save changes. It
  replaces how [ADR 0047](0047-remade-textures.md) decision 26 (P11) puts
  the billboard's remade frames on the device. It keeps P11's recipes and
  E7's glow ([ADR 0081](0081-sol1s-beacons-stronger-and-all-four-shown-the-billboard-glowing.md)).
  The space missions' round moons, built in the same lane, are
  [ADR 0074](0074-the-space-missions-celestial-images-remade.md)'s
  amendment.
- The owner's words (stage 9's questions, design review notes,
  "2026-10-21, night"):
  - Q4, P11's 32 frames at 1,024 texels taking 170 MB of video memory:
    "That's extremely inefficient. Perhaps we need to write a new tool to
    draw this a bit more pratically? I don't want to be spending more than
    50 MB of video memory on it (even that much would be very excessive
    honestly)."
  - Q3, the billboard's glow: "Yes" (E7 built it).
  - In the session, on E7's question about a halo round the billboard:
    "lets see how the billboard looksk with a halo after P12."

## 1. What the billboard spent, and what it is made of (measured)

- **On the device, P11's way**: each of the 32 frames was its own
  1,024-texel RGBA8 albedo with its levels, made by the remade textures
  and bound for the stage (`hardware::stage_albedo`). That is
  32 x 1,024 x 1,024 x 4 x 4/3 = **178,956,928 bytes (170.7 MiB)**.
  sol1's load log on the base build agrees: "32 albedos on the stage's
  actor images, 170 MiB". The 32 archive frames (128 texels) stay resident
  as the mission's images under either way.
- **On disk**: the texture cache took 402,655,744 bytes of made frames.
  On a player's first Enhanced sol1 flight, making them took 55.6 s with
  the self-test's wait (base log).
- **What P11's frames are made of**
  (`imports/remake/world/p12/measure-1.json`, read from the committed
  recipes):
  - The 32 recipes lay **504 distinct round-ended strokes**. Each frame is
    a subset: 55, 84, ... 504 at frame 16, then down to 18 at frame 31,
    and none at frame 32.
  - **Every stroke shows over exactly one run of frames**: written on,
    later wiped off.
  - A frame's colour is **one red per column**, its bands laid by column
    from four palette entries.
  - A 3 % paint grain lies over it.
- **How much a frame differs**: the lettering covers 19.6 % of the image.
  At 1,024 a frame differs from the one before in 4,794 to 88,915 texels
  (0.5 to 8.5 % of the image). Every texel that ever differs lies in the
  lettering.

So the frames are one drawing, the strokes, with a first and last frame
per stroke and a colour per column per frame. That is a few kilobytes of
numbers. Holding 32 images of it is the waste he saw.

## 2. Decision: the device draws the strokes themselves

Under exactly the conditions where P11's frames are drawn: the remade
textures, a look that is not Classic's, the linear filter, the GPU world,
and the stage sampling by its levels (`Hardware::stage_takes_world_albedo`).

1. **The drawing** (`hardware::stage_strokes::Drawing`, built at load
   from P11's committed recipes by `Drawing::from_recipes`). It holds:
   - each stroke's two ends and half width, in the image's units, with its
     first and last frame;
   - each frame's colour by column (128 columns, sRGB), from the recipe's
     band layer;
   - a 64 by 64 grid of cells, each listing the strokes that come within
     the halo's reach of it (at most 23 a cell).

   A recipe that is not of this shape, or a stroke that shows over two
   runs, refuses the drawing, and P11's frames are made as before.
   No tool output is committed. The recipes are the source, so a re-run
   of `tools/remake/remade_lranim.py` carries through.
2. **On the device** (`Hardware::draw_stage_strokes`) it is three storage
   buffers: the strokes (16,128 bytes), the grid with its lists
   (83,836 bytes) and the colours (16,384 bytes). Each frame also gets a
   256-byte uniform slot naming the frame and the halo (8,192 bytes).
   That makes **124,544 bytes in all (0.12 MiB)**, about 1/1,437 of
   P11's 170.7 MiB and 1/400 of his 50 MB ceiling. No image is made,
   cached or uploaded for the 32 frames, and the load makes nothing (the
   base made the 32 frames for 55.6 s).
3. **The stage's shader reads the frame's texel from the strokes.** The
   device's Enhanced shader is compiled a second time with its
   `sample_image` renamed and `stage_strokes.wgsl` appended. Everything
   else in `shade_enhanced` acts as it does for an image: the stage's
   light, or E7's full colour (`0x1F2` in the stage's full colour, so the
   glow holds); the modern shadows; the fog; the key; the blend. The
   pipelines are the device's own kinds, built from the same descriptor
   (`Gpu::pipeline_with`). Per fragment the shader:
   - takes the cell's strokes that the frame shows;
   - covers the point by the share of the pixel's own footprint that lies
     across the nearest stroke (a box filter of the band, so it is sharp
     at any distance, and fades as a level would where a stroke is
     narrower than a pixel);
   - colours it the frame's red for its column, with the grain (an
     integer hash, no sine).
4. **The frame is the image the stage draws.** Each of the 32 frame
   images gets its own group, whose uniform names its frame. So the
   animation is the restored registry's clock, frame for frame, as before
   (`Command::Draw`, `stage_albedo::Held::drawn`). The archive's frames
   and P11's are untouched as images.
5. **Levers.**
   - `MERCS_BILLBOARD=frames` draws P11's 32 remade frames, about
     170 MiB, exactly as before (the control).
   - `MERCS_REMADE_DECALS=off` draws the archive's frames.
   - Classic draws the archive's frames at full colour (K6), unchanged.

## 3. The halo for him to judge

`MERCS_BILLBOARD_HALO`: `on`, the default, at **0.55**; `off`; or a
strength from 0 to 1. Beyond the lettering's edge, the same fragment lays
a soft red glow:

- **It follows the strokes the frame shows**, not the board. A blank
  board (frame 32) and the half-wiped words glow only where words are.
- It falls off as a square over 2.5 of the original's texels
  (0.02 of the image; the strokes are 1 to 10 texels across).
- It is as bright as its column's red, so the dark end of the fade
  glows little.
- It is drawn on the face, so the board's edge clips it. It is held at
  full colour with the lettering, and the fog covers it.

On by default: he asked to see it, and the clip shows it with and
without. One lever turns it off. **He chose it** after the pick: "yes to
billboard halo at 0.55". The same answer rounds the space missions'
planets too: `MERCS_SPACE_BODIES_ROUND`'s default is now `all` (ADR 0074's
amendment, its follow-up).

## 4. Evidence

See P12's report (earlier test records) and the share,
`imports/remake/world/p12/`:

- self-tests, base against head;
- the billboard close up (25 m, a jump's height), at 50 m, from the floor
  and from the start, P11's frames against the strokes, as stills and
  1:1 crops;
- the 33-shot clip of one cycle, base, head, and head without the halo,
  Enhanced and Classic;
- the device's GPU test against the CPU law
  (`stage_strokes::tests::the_device_draws_the_frames_strokes`).

## 5. Consequences

- sol1 under Enhanced holds 0.12 MiB for the billboard instead of
  170.7 MiB. Its first flight makes nothing for it and writes nothing to
  the texture cache. The 32 frames with `MERCS_BILLBOARD=frames` still
  make and cache P11's.
- **Cost.** One shader module and 8 pipelines more on sol1 (the
  device's textured kinds). The billboard's fragments read their cell's
  strokes (at most 23) rather than one texel. Two faces draw it.
- `resident_world::stage_world`'s P11 log line counts no remade frames on
  sol1. A `stage strokes (P12)` line says what was drawn.
- `stage_albedo::Held` holds the drawing across `expect_stage_albedo`,
  and a new mission's images (`upload_images`) drop it.
- Hot file: `hardware.rs` (the module line, `pipeline_with` split out of
  `build_pipeline`, and `Command::Draw` taking the drawing's pipeline and
  group).
