# ADR 0010: The windowing layer, and the project's first runtime dependency

- Status: Accepted
- Date: 2026-08-17
- Extends [ADR 0006](0006-in-repository-rendering.md), which authorised rendering
  in this repository but said nothing about a window.
- Depends on [ADR 0008](0008-fixed-simulation-step.md), whose loop the client
  drives, and [ADR 0009](0009-mission-aggregate-ownership.md), whose intent seam
  the client's controller fills.

## Context

After ADR 0009 there was an aggregate, an assembler, a fixed-step loop, a session
state machine with pause and debrief, a software renderer and a controller — and
still no way to see any of it. What was missing was a window and a device.

That is not a mechanical step, for one reason: **the workspace had three
third-party dependencies in total** — `serde`, `serde_json`, `sha2` — and none of
them at runtime in the engine path. `mercs-render` is a software rasteriser
depending only on `mercs-assets`, and its tests write PNGs to disk.
`crates/mercs-app/tests/integration/architecture.rs` asserts the **exact** internal and
external dependency set of every crate and fails the build when any of them
changes, deliberately.

So a window is the project's first runtime dependency of consequence, and where
it goes decides what it can reach.

## Evidence

The placement was already decided, in `mercs-app`'s own module documentation:

> **It is deliberately headless.** The loop, the input contract and the replay
> format carry no window or graphics dependency, so determinism is provable
> before anything is drawn — which is the cheapest point at which to fix it. A
> windowing layer sits above this and produces `input::ActionState`; it does not
> change how the simulation advances.

That property is worth more than the convenience of putting a window in
`mercs-app`. Determinism is currently provable with no window, no device and no
graphics driver anywhere in the dependency graph — the soak proves it at 327,630
steps in a plain `cargo test`. A windowing dependency inside `mercs-app` would
make every determinism test transitively depend on a display stack.

## Decision

**A new crate, `mercs-client`, is the windowing layer, and it is the only crate
permitted a windowing dependency.**

- It depends on `mercs-app`, `mercs-assets`, `mercs-render`, `mercs-sim`, and on
  **`winit` 0.30** for window and input and **`softbuffer` 0.4** to present a CPU
  pixel buffer.
- Every other crate's dependency set is **unchanged**. The architecture test
  gained one row and no existing row was edited, which is the evidence that this
  cost nothing below it.
- `mercs-sim` still depends on nothing at all.

`winit` and `softbuffer` were chosen over the alternatives because they match
what this project already is: a software rasteriser producing an RGBA buffer.
`softbuffer` presents exactly that, with no GPU stack and no native SDK to
install, so a contributor needs nothing but a Rust toolchain. `sdl2` would have
brought better HOTAS support — which Phase 3 does want — at the price of a native
library that has to be present to build; that trade can be revisited when device
support is the actual task, and revisiting it touches one crate.

**The client contains no rules.** It turns a device into `ActionState`, calls
`Session::frame`, and blits a `Framebuffer`. Anything else it appears to do is a
call into a crate below it.

## Consequences, including what it costs

**Determinism stays provable without a display.** This is the property the crate
split exists to protect, and it is now enforced by the architecture test rather
than by intention.

**The client is not testable the way everything else is.** A window cannot be
opened in CI or over a terminal session, and "it compiles" is not evidence that
the wiring runs. So the client carries a `--selftest` mode that drives the whole
path — assembly, controller, session, runtime — with no window and no device, and
asserts what it reached. That is a weaker check than a unit test and it is
honest about being one.

**Two stand-ins are now duplicated.** The client needs `StandIns` and a weapon
catalog, and it has its own copies of the soak's. They are labelled in both
places. Sharing them would mean a crate deciding a not-recovered number on a
caller's behalf, which ADR 0009 deliberately avoided; carrying two labelled
copies is the lesser problem, and it disappears when the real values are
recovered.

**Input coverage is partial and says so.** Directional jump intent is unbound —
the engine resolves priority between simultaneous directions itself, so binding
it is a key-map decision rather than a behaviour one — and `feet_to_torso` cannot
be reached from any device at all, because `ActionState` has no field for it.
That gap is recorded in `mercs_app::controller` rather than papered over.

**No 3D scene is drawn yet.** The client clears the framebuffer and draws the
HUD. Putting the world in it means the camera and scene path the `render_scene`
and `render_cockpit` tests already exercise, which is the next piece of work and
needs no further decision.

## What must be tested

1. The architecture test passes with `mercs-client` added and **no existing row
   edited**, proving nothing below the client gained a dependency.
2. `mercs_sim_depends_on_nothing` still passes.
3. The soak's fingerprint is unchanged, proving the client's arrival did not
   perturb the simulation.
4. `--selftest` assembles a real mission from `MW2.PRJ`, steps it, and reports a
   coherent result.

### How it came out

All four hold. The architecture test passes with one added row.
`mercs_sim_depends_on_nothing` passes. The soak still reports
`0x354a8f06502b7b3b` over 327,630 steps.

`--selftest` assembles scene `bet1scn1` with 7 actors, builds `timbrwlf` from
configuration `tbr00std`, and runs **182 steps for one wall second** — which is
the recovered 182.0167 Hz arriving independently — reaching a throttle ramp of
`0.9833`, close to the `0.98` ADR 0008 predicts after several time constants, and
3.94 heat from held fire.

## Related

- [ADR 0006: In-repository rendering](0006-in-repository-rendering.md)
- [ADR 0008: Fixed simulation step](0008-fixed-simulation-step.md)
- [ADR 0009: What owns a mission at runtime](0009-mission-aggregate-ownership.md)
- [Primary Mech movement](../behavior/mech-movement.md) — why device input is
  normalised before it reaches a rule
