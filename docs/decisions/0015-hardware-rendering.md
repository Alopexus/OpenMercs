# ADR 0015: Hardware rendering, the third runtime dependency, and the device seam

- Status: **Accepted**, 2026-09-08, with milestone 1 of
  the GPU plan, as ADR 0010 was accepted with the
  client's first commit. Proposed the same day with the plan.
- Extends [ADR 0010](0010-windowing-layer.md) and
  [ADR 0011](0011-sound-device.md), which each put one runtime dependency in
  `mercs-client` behind a trait in a lower crate. This is the third, and it
  takes the same shape for the same reasons.
- Depends on [ADR 0006](0006-in-repository-rendering.md), whose crate graph
  it does not change below the client, and on
  [ADR 0007](0007-classic-numerical-behaviour.md), whose line it draws for
  four device questions.

## Context

At 2560 by 1440 the software rasteriser draws `lut4scn1` at 21 frames a
second and `bet1scn1` at 12, and the router's section 3 records that no
software lever reaches 60: the client is fill-bound and linear in pixels,
with 10 million fragments tested in a city frame. A GPU is built for that
work. The owner has decided two things the plan may not reopen: the hardware
path renders true colour, and the software rasteriser stays reachable at run
time as the period option, hardware being the default once it works.

That second decision makes this a two-backend port, and the question it
raises is where the seam goes so that the recovered laws both backends draw
from are written once.

## Decision

**`wgpu` enters `mercs-client` and nowhere else.** The architecture test
gains one external row and no existing row is edited. `mercs-render` stays
free of any external dependency, `mercs-app` stays headless, `mercs-sim`
still depends on nothing.

**The seam is the original's own device boundary, as a `Device` trait in
`mercs-render`**, with the software rasteriser as one implementation beside
it and the `wgpu` device in `mercs-client` as the other. Above the trait one
shared submission stage does what the original's engine does before it hands
a device a 36-byte vertex. Below it each device rasterises screen-space runs.
The plan's section 1.4 lists which laws sit on which side; the nine that sit
below are pinned by injected constants, one law scene each, and a
two-backend comparison harness.

Three departures from the recovered interface, stated: three intensities per
vertex where the record carries one, because the eight-bit device's lighting
branch keeps three channels; a per-submission depth policy, because depth is
where the three shipped plugins disagree and this project has already decided
by flight what shadows and sprites do; and every image resident from load,
because the original's per-submission stack descriptor has no GPU equivalent.

**Two backends stay live.** `MERCS_RENDERER=software|hardware`, default
`hardware`. The hardware device's whole bring-up is a probe; any failure,
shader compilation included, is printed and the client runs on the software
device. The client asks for what it needs and refuses a device that cannot
give it, and recovers a lost surface on the device's own report. Both are the
conventional pattern, and both are Enhanced choices relative to an original
that requests, is silently reduced, and recovers only on activation. The
plugin interface document asks for this to be said plainly and this is where
it is said.

**The four Classic-or-Enhanced questions**, each an entry in a `device_laws`
table in `mercs-render` rather than in `conformance.rs`, whose own scope note
excludes quantities no capture measured:

| Question | Decision | Class |
|---|---|---|
| Lighting branch | Three channels, both backends; `MERCS_LIGHT_CHANNELS=sum` for the sixteen-bit branch | Recovered, the eight-bit branch, host-selected because a true-colour display is in neither pixel-mode range |
| Alpha levels | Sixteen, at decode, both backends | Recovered and flown; Classic |
| Depth precision | 32-bit float on both; `depth_offset_steps` and `SHADOW_DEPTH_STEPS` carry over and stay load-bearing | Recovered magnitude bridging a finer buffer; Classic in outcome |
| Dithering | Neither backend dithers | Nothing to reproduce on a true-colour path; an eight-bit-look post-pass for the period option is an available lever, not built |

**The palette flash is a shared lookup pass.** A true-colour pixel carries no
index, and class B images carry their own colour tables, so no
quantisation-free flash exists on this path. The hardware device runs the
software path's nearest-entry table as a 3D lookup texture in one full-screen
pass while a flash runs. The invention stays one invention.

**The HUD stays on the CPU** and is composited once per frame as a
premultiplied overlay, which is the original's locked-surface arrangement and
avoids writing three thousand lines of recovered layout a second time. The
panes and the radar are viewports into the frame on both backends, which is
what the original's clip-rectangle state is.

## Consequences, including what it costs

**Determinism stays provable without a display.** Nothing below the client
changes its dependency set, and the soak at `0x248ccfcc64f1df00` is the
proof: a rendering change moves it not at all, and a moved fingerprint means
the port reached into the simulation.

**A contributor still needs only a Rust toolchain.** `wgpu` is pure Rust, its
backends need no SDK, and its shaders compile at run time. The cost is
transitive: about a hundred crates and a longer clean build, measured and
recorded in milestone 0.

**Nine device laws exist twice**, in a Rust fragment loop and in WGSL. That
is the unavoidable price of keeping the software path, and it is bounded:
constants are injected from one definition, each law has a scene that
exercises it alone, and the harness compares whole frames at tolerances
derived from a first measurement rather than chosen.

**The software rasteriser is refactored once**, to consume the same
submissions the hardware device does. That touches flown code, and milestone
1's evidence is a pixel-for-pixel comparison of the `MERCS_RENDER_OUT` frames
before and after with every difference explained.

**The period option does not scale and is not asked to.** It is comfortable
at 960 by 600 and unusable at 1440p, which is what a period-correct renderer
at a period-correct resolution is for.

## What must be tested

1. The architecture test passes with `wgpu` as the only added row.
2. `mercs_sim_depends_on_nothing` still passes.
3. The soak is unchanged at every milestone.
4. The ten `render_*` suites, `ground_quad` and `--selftest` pass on the
   software device through the wrapper entry points, unchanged in what they
   measure.
5. `--compare` renders the law scenes and the frame scenes through both
   devices within its recorded tolerances.
6. The 1440p profile on both maps comes in under 16.7 ms on the hardware
   device.

### How it came out

Items 1 through 4 hold at milestone 1; 5 and 6 wait on the hardware device.
`wgpu` is the one added row, at 26 because the workspace's Rust floor
selects it. The soak held through the spike, the cull and the seam. The
seam refactored the flown rasteriser and the kept frames differ by 1 to 47
pixels of 576,000 on every self-test view, in four classes the client
handover names; two of the plan's items are deferred with their reasons
there, the rectangle clip's placement because moving it changed a flown
picture's fog, and the top-left rule on translucent fans. The profile is
within noise of the commit before, back to back. The four renderer
documents' deferred-implementation sections point at the codec now.

## Related

- The GPU plan
- The brief
- The renderer plugin interface
- [The render vertex record](../formats/render-vertex.md)
