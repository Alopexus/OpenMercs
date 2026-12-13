# ADR 0005: Scene viewer

- Status: Accepted
- Date: 2026-08-15
- Supersedes the scene-viewer clause of
  [ADR 0004](0004-model-viewer-and-importer.md); everything else in that
  decision stands unchanged.

## Context

ADR 0004 authorised a model viewer and explicitly withheld a scene viewer,
giving one reason: a placement's geometry identifier could not be resolved, so
nothing could connect a scene to the models it draws.

That blocker is gone. The identifier is a `POLY` resource id addressing the
group's `INDX` table directly, confirmed by trace and by five corpus tests
including an in-archive name table that reproduces the symbol table on all 9,155
entries. Alongside it, the placement language, the transform algebra, the
identifier namespaces, the scene graph, the spatial grid and the flat ground
plane are all decoded and accepted.

A whole scene is therefore assemblable for the first time. It is also the last
step to the Phase 2 exit gate, which requires that tools can **preview** the
assets a mission needs, not merely enumerate them.

## Decision

**Authorise a scene viewer**, on the same terms as the model viewer.

- It lives outside this repository and consumes `mercs-formats`. No GPU, window
  or input code enters this repository, and nothing enters `mercs-sim`.
- Its purpose is falsification. It has a far larger surface than a model viewer:
  placement transforms, block matrices, composition order, identifier
  namespaces and the ground plane have never been executed.
- The falsification rule from ADR 0004 is unchanged and applies in full. A scene
  that looks right confirms nothing. A scene that is visibly wrong proves
  something in the chain is wrong, and any finding it prompts must be traced to
  static evidence before it is recorded.
- Operator identification of scene content remains evidence type `observation`.

## Hazards specific to scene assembly

Each is a way to produce a plausible-looking scene that is wrong.

- **Rotation composition order and handedness are not established.** The
  accepted resolver takes the order as a required argument precisely because no
  default is supported by evidence. A viewer must expose it as a flag, must
  record the chosen convention in its output, and must not present one as
  correct. This is the single most likely source of a scene that looks *nearly*
  right.
- **The build scale is a per-axis vector applied exactly once.** 555 of 1,092
  non-unit placements are anisotropic. Applying it in both the vertex data and a
  placement transform squares it; applying it in neither renders anisotropic
  objects at unscaled proportions.
- **An additive per-axis bias shares that expression**, with a zero default and
  an untraced producer. Neither traced build path writes it.
- **Rotations are 16.16 fixed-point degrees** and every shipped value is a whole
  number of degrees. Translations are raw world units with no scale factor.
- **Two identifier namespaces coexist.** Instance keys and attachment references
  are rebased by the `MON`/`MOFF` mechanism; geometry identifiers are not.
- **Block matrices compose up the ancestor chain**, and the original
  double-applies at nesting depth two or more. Shipped data never exceeds depth
  one, so that path is untested and must be reported rather than reproduced.
- **Node kind 4 means detached from the world list.** Authored kind `-1` clamps
  to it, and it is the most common authored value.
- **One placeholder dominates.** A one-vertex resource named `DUMMY` accounts
  for 4,217 of 18,903 placements — 22 percent — and with `STAR` for 28 percent.
  A scene will be full of them. They must be handled deliberately and reported,
  not silently drawn as degenerate geometry.
- **Y is up**, confirmed on three independent lines. The ground is a single flat
  quad at world `Y = 0` recentred on the camera.

## Consequences

- The viewer must record, for every render, the rotation convention and the up
  axis it used, so no image is ever ambiguous about its own assumptions.
- If a scene renders incoherently, that is the expected and valuable outcome of
  a first run, not a failure of the task.
- This decision is revisited if a real-time or interactive renderer is proposed;
  it authorises offline scene rendering only.
