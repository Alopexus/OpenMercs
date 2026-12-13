# ADR 0000: Open foundation decisions

- Status: Open
- Date: 2026-08-14

## Decisions required before runtime implementation

### Distribution and legal posture

Resolved in ADR 0001: private-first. A possible later public release would
contain only the new engine and an importer for user-owned media. Select a
public project license only after a publication review. Original content will
never be committed.

### First target

Resolved in ADR 0001: single-player Mercenaries Titanium on Windows first,
using the 16-bit-color source assets where possible while retaining import
support for the 8-bit variant. Multiplayer and first-class Linux/macOS support
are deferred. Web remains a possible later target.

### Runtime stack

Rust has been selected for tools and engine code. Rendering, window/input/audio,
and other supporting libraries remain open and will be selected with small
prototypes after initial format discovery.

### Vertical slice

Choose a mission after the archive browser can report dependencies. Prefer a
short mission with terrain, multiple unit types, objectives, briefing/debrief,
and no known Titanium crash. Do not assume the first campaign mission is the
best technical slice.

### Fidelity contract

Classic is a separately selectable reference ruleset. Enhanced is the primary
experience and may improve AI, balance, economy, and mission behavior. Define
numerical tolerances for Classic and name/version intentional Enhanced changes.
Preserve original atmosphere and cockpit readability at higher visual fidelity.

**What Classic means numerically is now settled** in
[ADR 0007](0007-classic-numerical-behaviour.md): Classic reproduces the
original's rules but not artefacts of the original's frame rate, so a quantity
truncated per frame carries its remainder instead. Tolerances still need
defining, and they must be stated per quantity, because reference captures are
the authority for rule-derived values and not for artefact-affected ones.

### Enhanced options deferred until Classic is complete

The owner's standing position (2026-09-04) is that Enhanced changes wait until
the Classic implementation is complete, and are recorded as they are noticed
rather than built. The list so far:

- **The debris cap.** The shipped effect library binds thirty-two slots to
  the ballistic impact, and a burst that finds no dead slot places nothing,
  so in a chaotic scene new hits throw no debris while old cards lie about
  for their ten seconds. Classic keeps that. The Enhanced shapes recorded in
  the earlier project notes are more bound slots than the
  library authors, or the oldest card's slot taken for a fresh burst; either
  needs the ruleset switch the project has not yet introduced, named and
  versioned as the fidelity contract asks.

### A fixed simulation step

**Settled** in [ADR 0008](0008-fixed-simulation-step.md): a fixed step of one
logical tick, 5,494 µs, decoupled from the render rate, with presentation
interpolated between simulation states.

The cost was measured rather than assumed. The axis integrator is step-size
invariant to 0.0001 percent, so physics costs nothing; the control ramps are
step-sensitive by up to 36 percent mid-transient. The decisive point is that the
ramps were **already** frame-rate dependent in the original — the same ramp
spans 0.98329 to 0.98560 across the frame deltas the reference machine actually
produced — so there is no single faithful curve, and reproducing one would be
reproducing an artefact.
