# ADR 0006: In-repository rendering and input

- Status: Accepted
- Date: 2026-08-16
- Supersedes the "no in-repository rendering backend" and "no real-time or
  interactive rendering" clauses of
  [ADR 0004](0004-model-viewer-and-importer.md) and
  [ADR 0005](0005-scene-viewer.md). Everything else in both decisions stands,
  including the falsification rule and the offline viewers themselves.

## Context

ADR 0004 and 0005 authorised offline model and scene rendering **outside** this
repository and closed the gate on anything in-repository, real-time or
interactive. That boundary was right for archaeology: the viewers exist to
refute, GPU and driver layers can introduce errors of their own, and keeping
them out protected the research from being contaminated by engine convenience.

Phase 3 milestone M3 is a sim sandbox — *drive and fire in a test arena*. It
needs interactive rendering and input, and **cannot honour that boundary**. The
handover has flagged this for two waves as needing its own decision rather than
being settled by the first commit that adds a windowing crate.

The archaeology those ADRs protected is finished for what a slice needs. Both
Phase 2 criteria are met without qualification, no archive group of consequence
is undecoded, and the Phase 1 capture session has closed the dynamic-evidence
gap. What remains to protect is narrower and sharper than "keep rendering out":
it is that the deterministic kernels stay free of engine concerns.

## Decision

**Authorise interactive rendering and input as new crates in this repository.**

- Two new workspace members: a rendering crate and an application crate. Names
  are an implementation detail; the boundary is not.
- **`mercs-sim` takes no dependency on either, and no GPU, window, input or
  asset-decoding code enters it.** This is unchanged from ADR 0004 and is the
  clause that actually matters. It is now enforced by the crate graph rather
  than by a repository boundary, which is a stronger guarantee than a policy
  because a violation fails the build.
- `mercs-formats` likewise takes no rendering dependency. Dependencies run one
  way: application → rendering → formats and sim.
- No decoded asset payload is committed, published or attached, exactly as
  before. Rendering code is original work; game content stays in ignored
  storage.

### Why in-repository rather than a separate repository

A separate repository would protect the research posture more strongly, and it
was seriously considered. It was not chosen because the cost lands on every
kernel change: the slice and the kernels will co-evolve rapidly through M3, and
cross-repository version churn would tax exactly the work Phase 3 is for.

The protection a repository boundary offered is substantially recoverable from
the crate graph, which is checkable and mechanical. The protection it offered
*that the crate graph does not* — an accidental publication or licensing
posture change — is addressed by the unchanged rule that no decoded content is
committed.

### Why not extend the offline renderer

The offline software rasteriser is deliberately GPU-free, driver-free and
shader-free, because a tool whose purpose is falsification must not have a layer
that can introduce errors of its own. That property is worth keeping, and it is
incompatible with being a real-time client. Growing it into one would destroy
the thing that makes it useful.

**The offline viewers remain authorised and unchanged under ADR 0004 and 0005.**
They stay outside this repository, and they remain the falsification tool. A
finding that a real-time client suggests must still be traced to static evidence
before it is recorded.

## Hazards

- **The falsification rule does not transfer to the interactive client.** A
  slice that looks and feels right confirms nothing, and it is far more
  persuasive than a still image. Evidence rules are unchanged: static analysis
  and instrumented capture establish facts, and operator impressions of a
  running client are evidence type `observation` at most.
- **Engine convenience will pull at the kernels.** The pressure to add a field
  to `mercs-sim` because the renderer wants it will be constant and will always
  look reasonable in isolation. The crate graph stops a dependency; it does not
  stop a bad type. Kernel changes should still be justified by recovered
  behaviour, not by what is convenient to draw.
- **A rendering backend can mask a decode error.** The offline viewers found
  real defects precisely because they were austere. Keep using them for asset
  questions rather than eyeballing the client.

## Consequences

- The architecture gate is now **open for interactive rendering and input inside
  this repository**, and closed for rendering or asset decoding inside
  `mercs-sim`.
- ADR 0004's and 0005's authorisation of offline viewers outside this repository
  is unaffected.
- The handover's standing statement that "no importer crate, scene viewer, or
  rendering backend exists in this repository" is superseded by this decision
  and must be read as of its date.

## Related

- [ADR 0004: Model viewer and importer](0004-model-viewer-and-importer.md)
- [ADR 0005: Scene viewer](0005-scene-viewer.md)
- [ADR 0007: Classic numerical behaviour](0007-classic-numerical-behaviour.md)
- the project plan, Phase 3 and milestone M3
