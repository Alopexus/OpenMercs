# ADR 0004: Model viewer and importer boundary

- Status: Accepted
- Date: 2026-08-15

## Context

The Wave 5 plan held the architecture gate closed and made it a live decision
only after `SCENE-01` was accepted, against three stated criteria. All three are
now evaluated.

| Criterion | Result |
| --- | --- |
| 1. Zero-residual full-corpus validation for the placement grammar | **Met.** Every shipped chunk of all ten claimed tags is exactly its fixed size and every field the traced consumer reads lies inside it, with one characterised and unreachable exception. |
| 2. A complete, resolved object set for at least one candidate scene | **Met.** The candidate scene resolves to 53 block-scoped placements over 8 open operations with 0 unresolved references, cross-checked by two independently written routes that agree exactly. |
| 3. No accepted specification it depends on has an open contradiction | **Met, after correction.** The per-placement build scale appeared to contradict two accepted specifications. It did not: the scale and the documented default are the same three storage locations with several producers. Both specifications were re-scoped from invariants to defaults. |

Criterion 3 is the one that required work, and it was raised by the
investigation against its own result rather than found afterwards. That is the
behaviour the gate existed to produce.

Seven of the eight pieces needed to assemble a static scene were already
decoded before this wave; placement was the eighth.

## Decision

**Open the gate for a model viewer and its importer. Keep it closed for a scene
viewer and for any rendering backend in this repository.**

Specifically:

1. An importer may be written that turns accepted archive formats into an
   in-memory model: `POLY` geometry, `CEL` images, `PAL` colour tables, the
   surface-word binding, the texture channel table, and the camouflage remap.
2. A model viewer may be built that displays one model at a time. Its purpose is
   falsification and human identification, not confirmation. See below.
3. GPU, window, and input code **does not enter this repository**. The viewer
   lives outside it and consumes `mercs-formats` as a dependency. This preserves
   the repository's dependency surface and its private-first posture, both of
   which have been deliberate since ADR 0002.
4. `mercs-formats` remains free of any drawing interface, and `mercs-sim` gains
   no dependency on either.
5. A scene viewer — placement, blocks, the spatial grid, terrain plane — requires
   a separate decision. Nothing here authorises it.

## The falsification rule

**A viewer cannot confirm anything and must never be cited as evidence.**

The standing rule that "the mesh looks like a Mech" is inadmissible is a rule
about *confirmation*, and it is unchanged. Refutation is different, and is the
entire reason to build one: a model that renders inside-out, or takes the wrong
image, or shows inverted transparency, demonstrates that something in the chain
is wrong. Any finding a viewer prompts must be traced back to static evidence
and recorded on that basis, exactly as though the viewer did not exist.

Human visual identification of a model — "this is a tank, not a helicopter" —
is admissible for **semantic** questions that static analysis has left open, and
is not admissible for field-level correctness. A pilot naming a chassis does not
validate a vertex stride. Such observations are recorded with evidence type
`observation`, a new type introduced by this decision, and never as `static`.

## Known hazards the importer must respect

These are recorded here because each is a way to produce a plausible-looking
result that is wrong, which is precisely what a viewer cannot detect.

- **The build scale is a per-axis vector, not a scalar.** 1,092 of 18,903
  placements are non-unit and **555 of those are anisotropic**. Applying it in
  both the vertex data and a placement transform squares it; applying it in
  neither renders anisotropic objects at unscaled proportions. Apply it in
  exactly one place.
- **An additive per-axis bias shares the same expression** and has its own
  producer. Its default is zero and neither traced build path writes it, but its
  authoring source is not established.
- **The class B image transparency byte is inverse alpha**, `0` fully opaque and
  `255` fully transparent, and its channel order is blue, green, red,
  transparency. A reimplementation that trusts the older "opacity" naming gets
  the polarity backwards.
- **A model face reaches an image through a biased channel**, not a resource
  name; identifiers 256 through 511 only.
- **Camouflage substitutes surface channels before drawing.** A model drawn
  without it shows authored surfaces rather than team colours, which is a
  legitimate difference and not a defect.
- **`POLY` face stride is 12 or 18 bytes** and the stored index slot count
  follows the stride, not the declared count.

## Consequences

- The viewer is a separate repository or workspace and is not covered by this
  project's clean-room rules for evidence, but **is** covered by its content
  rules: no decoded asset payload may be committed, published, or attached
  anywhere.
- If the viewer needs a format capability that `mercs-formats` lacks, that
  capability is added to `mercs-formats` as a bounds-checked reader under the
  normal contribution process, not implemented in the viewer.
- Enhanced rendering choices and Classic asset fidelity remain separate
  interfaces whenever a renderer is eventually specified.
- This decision is revisited when a scene viewer is proposed.
