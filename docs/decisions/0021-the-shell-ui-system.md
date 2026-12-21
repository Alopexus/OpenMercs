# ADR 0021: The shell's UI system, and how a design becomes a screen

- Status: **Accepted**, 2026-09-11, in milestone 0's commit, drafted the
  same day beside the campaign plan. The owner took
  the toolkit and the fonts; the spike built Route A and measured it, and
  the plan's milestone 0 status carries the numbers. **Amended by that
  measurement**: the per-frame CPU composite at 1440p is over the plan's
  threshold, so milestone 3 keeps the screen's layer resident on the
  hardware device and uploads it only when the screen repainted. That is
  the overlay path with an unchanged flag, not Route B, which stays the
  fallback with its three readings recorded in the plan.
- Extends [ADR 0010](0010-windowing-layer.md), which made `mercs-client` the
  only crate permitted a windowing dependency, and
  [ADR 0015](0015-hardware-rendering.md), whose device seam this decision
  draws through.
- Answers the owner's direction of 2026-09-11: every interaction-heavy screen
  is built anew through a modern UI system designed with Claude Design.

## Context

The client owns its window, draws the world through a `Device` trait with a
software and a hardware implementation, and composes the HUD on the CPU as one
premultiplied overlay layer that each device composites once a frame. There is
no text layout, no widget, and no font beyond the archive's bitmap faces and a
3 by 5 glyph set.

A Claude Design canvas is a set of HTML artboards with inline styles, edited
visually in a sandboxed browser page and exported to PNG and PDF. Its working
files stay on disk. It is a design source. Nothing in it can execute inside a
Rust client that owns its own window and its own rasterisers.

## Decision

### The canvas is a reference, and the screen is a hand port

A screen is implemented by hand against its artboard, the way the original's
HUD was implemented from thirty-four recovered rectangles. Four things make
that repeatable rather than a matter of taste.

1. A token sheet, `docs/design/tokens.md`, transcribed into
   `mercs_shell::theme`, is the design system. The design tool's own first
   step is to find and match the project's design system; from the second
   design session on, that is what it finds. A screen needing a value not on
   the sheet adds it to the sheet first.
2. The artboards are committed under `docs/design/<screen>/` as the design
   source of record. They are original work and carry no archive content.
3. Every screen renders headless to a PNG through the software device under
   `MERCS_RENDER_OUT`, to sit beside the artboard's export and to be held by
   the render suites' golden-image discipline once accepted.
4. A screen shows a `mercs-shell` view-model and nothing else. The view-model
   is tested without the toolkit.

No translator from `.dc.html` to Rust is built. It would be a second layout
engine kept in step with a tool whose editor is a preview.

### The toolkit is `egui`, in `mercs-client` only, through the device seam

`egui` enters `mercs-client` and nowhere else: one external row in the
architecture test. Neither `egui-wgpu` nor `egui-winit` enters. The client
converts `winit` events to `egui` input itself, and `egui`'s tessellated
meshes and font atlas reach the screen through the project's own seam, so the
shell draws on both backends and `F10` keeps working under it.

Two routes, tried in order. **Route A** rasterises the meshes on the CPU into
the same overlay layer the HUD draws into; it uses the seam as it is, on both
devices, and a static screen costs nothing after its first frame. **Route B**
turns each triangle into a `Submission` with per-vertex colour and the atlas
as an uploaded texture; it is built only if Route A's cost at 1440p shows in a
profile, and it needs three readings the spike records either way: which mode
of the closed enumeration modulates a texture by vertex colour, whether the
sixteen-level alpha quantisation at decode can be bypassed for an atlas, and
how the atlas behaves under the nearest sampler.

The 3D in a screen is never the toolkit's. The game's own renderer draws a
Mech into a rectangle the screen reserves, through the seam, with the
per-section damage shading it already has; a limb is picked by a hit test
against the projected parts and highlighted by a shade term on its faces.
The toolkit paints the controls over it. And the look is the design's: the
theme is built from the token sheet in full, and a widget the design's
anatomy does not fit is painted through the toolkit's painter rather than
left at its default.

The alternatives, and why not: an in-house immediate-mode UI would need
TrueType rasterisation, text layout, a widget set and drag and drop before its
first screen, and none of that carries a recovered law, which is the reason
the project writes its own renderer. A retained toolkit that owns the window
would fight the client for ADR 0008's loop. Slint's declarative markup sits
closer to an artboard, and it was set aside for its own renderer, its
dependency weight and its licence obligations.

### Fonts

**Built 2026-09-11**: Barlow, Barlow Condensed and IBM Plex Mono are
embedded from `crates/mercs-client/fonts/` under the SIL Open Font
License carried beside them, the toolkit's bundled fonts are off, and
every family a screen names is one of the six faces.

The design system picks its faces from Google Fonts, the one font host the
canvas admits. The client embeds the same faces as TTF data with `egui`'s
bundled fonts disabled. Every face there is under the SIL Open Font License or
Apache 2.0, both of which permit embedding with the licence carried. It is the
project's first embedded third-party asset, and the plan puts it to the owner
beside the option of the archive's own bitmap fonts for the screens that keep
the original's mood.

## Consequences

The 2026-09-13 hangar pacing pass keeps Route A and its existing rasteriser.
The shell now retains static pixels and replays only the regions changed by
meshes, clipping or textures, falling back to a full paint on topology/size
changes. Pixel-equivalence tests cover transparency, motion, resizing and
screen changes. The rotating preview uses one texture and excludes transparent
margins from its UI quad. See the timing report:
1920x1080 CPU preparation fell from about 25 ms to 7.4 ms without a new device
path, dependency or simulation change.

- One external row on the client and no existing row edited, the shape every
  client dependency has taken. The kernels, `mercs-app` and `mercs-shell` gain
  nothing; determinism stays provable with no toolkit in the graph.
- The shell is headless-renderable, which is what lets a screen be judged
  against its design without a flight and lets a design session read the
  project's own tokens rather than a screenshot.
- The mood-carrying screens, whichever the owner names, are drawn by the same
  toolkit from the archive's material. One system, two vocabularies at most.
- What it costs: roughly forty transitive crates, a clean-build lengthening
  the spike measures, and a UI whose look is the design's rather than a
  recovered one. The last is the point.
- **2026-12-21, the Starport page's columns.** Company, The lance and Needs
  attention each take the height the page gives them; under a fixed heading
  their content scrolls by itself when it is the taller (the wheel or a
  trackpad over the column, a finger's drag, the pad's walk through the
  picks and its right stick), with the touch kit's scroll cue at an edge
  with more. Their type, chosen by the owner from two candidates the same
  day: a figure `DATA_DENSE` 14 (was `DATA` 18), a detail line
  `LIST_SUB_DENSE` 12 (was `LIST_SUB` 13), a sentence or a name
  `BODY_SMALL` 15 (was `BODY` 17); headings, row titles, badges and
  section labels as before. The two dense steps were added to the ramp for
  it. The touch shell draws this same page. No screen writes
  "(estimated)" after a date any more (`docs/behavior/campaign-calendar.md`,
  rule 4); a month-precision date is still an estimate in the model.
