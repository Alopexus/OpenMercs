# ADR 0030: The HUD draws through a canvas, and a device may draw it

- Status: **Accepted**, 2026-09-16, with the owner, who chose a GPU HUD over
  keeping the CPU layer and agreed the design in
  project notes. Stage 1, the canvas and its CPU
  backend, is built. So is stage 2, the device backend
  (`crates/mercs-client/src/hardware/hud.rs`), which matches it on all 528
  layers. So is stage 3: the hardware device draws the flying HUD through it,
  **unflown**, with `MERCS_HUD_DEVICE=cpu` for the old layer.
- Extends [ADR 0015](0015-hardware-rendering.md), whose device seam the HUD
  already crossed as a layer, and settles the question
  project notes §5 row 12 left open.

## Context

The recovered HUD (`crates/mercs-render/src/hud_original.rs`) drew straight
into a `Framebuffer` through `Overlay`. On the software rasteriser that
framebuffer is the frame. On the hardware device it is a transparent,
frame-sized layer that is cleared, drawn, uploaded and composited every frame.
At 3360×2100 on the owner's M2 that took 4.4–4.7 ms. Drawing was well under
1 ms of it; the rest was a 28 MB, mostly empty upload. It was the largest cost
left in a frame and the one that grew with resolution.

Two ways out were rejected:

- **A HUD shader.** Computing the HUD per pixel in WGSL costs every pixel of
  the frame rather than the HUD's, cannot express authored bitmap art better
  than sampling it, and would copy the recovered behaviour and its citations
  into a second language that drifts from the first.
- **Uploading less of the layer.** HUD content covers most rows of the frame
  (1,366 of 2,100 rows, in five bands), and finding those rows cost more than
  uploading them.

## Decision

**The HUD's logic stays in Rust, once, and draws through
`mercs_render::hud_canvas::HudCanvas`.** Everything it puts on the frame
reduces to three primitives, each in **palette indices** with an optional clip:

- a **span**: a solid rectangle. Fills, outlines, bars, and every line, which
  the pen walks on the CPU (Bresenham unclipped, the pen's own step clipped)
  and hands over as horizontal runs;
- a **shape**: archive art sampled into a destination rectangle, magnified
  about an origin by `hud_canvas::sample` or stretched, in its own indices or a
  tint;
- a **glyph**: one archive-font character, magnified by the same rule.

`hud_canvas::sample` is **the** sampling rule. Any backend that reimplements it
repeats its arithmetic exactly.

`FramebufferCanvas` is the CPU backend. The software rasteriser, every test and
the hardware device's current layer draw through it. `hud_original::draw` and
`draw_map_overlay` keep their signatures on top of it, and `draw_on` and
`draw_map_overlay_on` take any canvas.

**Parity is the rule, not a tolerance.** `crates/mercs-render/src/hud_cases.rs`
is the matrix of HUD states, and `crates/mercs-app/tests/integration/hud_parity.rs` draws
it at 960×600, 1920×1080 and 3360×2100, at the art's own scale, at 1 and at a
fractional 1.37, in three palettes: 528 layers. A backend that differs from
`FramebufferCanvas` by one pixel on one layer is wrong.

## Consequences

- The split changed no pixel. The 528 layers drawn before it match after it,
  byte for byte. The software self-test frames of `lut4scn1` match their
  checksums, and `render_cockpit` and the inspection tests pass. The harness
  was shown to fail: a 0.01 change to the sampling offset moved 62 layers.
- It cost no time. The HUD phase measured 4.40–4.72 ms after against
  4.59–4.74 before on the hardware device at 3360×2100, 0.42–0.44 against
  0.44–0.45 at 960×600, and 0.05 against 0.06 on the software rasteriser at
  960×600. `FramebufferCanvas` writes texels rather than blending them (every
  HUD colour is opaque), fills a span a row at a time, and samples each column
  once per draw.
- A GPU backend needs only the three primitives, the art as indices and a
  256-entry table. Stage 2 built one. It never divides a float on the GPU:
  the CPU evaluates `sample` into a table, because Metal compiles with
  fast-math. It matches `FramebufferCanvas` on every layer, and moving its
  sample offset by one pixel moved 520. In stage 3 the hardware device
  switched to it through `Device::draw_hud`, and the layer, its clear and its
  upload went. At 3360×2100 the HUD phase fell from 4.18–4.74 ms to
  0.10–0.16 ms, and the whole frame's median roughly halved.
- The host overlay (`hud.rs`, `MERCS_HUD=host`) still draws through `Overlay`
  and is not part of this.
