# ADR 0259: a face of a drawn piece holds a Mech up only from above (designed, not built)

Status: designed, not built (2026-12-08, lane wr7-piers). No `RULE` version. A question for the owner.

## His words

Checklist 5, D5, of `RULE` 123's next families (gra1's piers next by size; then the families left boxed): "Go
on." The handover's section 9: the support cannot take both sides of a drawn piece; `V_BCRSHD` (the crashed
ship of `sig2scn1` to `sig4scn1`) and `V_BDROPA` (a DropShip of `rog1scn1`) stay boxed because a Mech walking
or jumping under their roofs would be stood on them.

## Where the support is decided today

`mercs_sim::support::SupportSurface::banded_height` (and `normal_at`, `actor_ground_at`, `shot_ground_at`,
`height_below`): the highest candidate under `(x, z)` within `SUPPORT_BAND` (10 m) of the height asked, above
it or below. Candidates are a kind-0 box's top, a kind-5 polygon facing up, a drawn piece's upward faces
(`RULE` 113, 120, 122, 123, 131) and the relief. The 10 m reach above the feet is the original's climb: a Mech
walking into a box is stood on its top, because its world sweep (one level segment 6.30 to 8.18 m over its
feet) passes over a lower piece. A Mech's vertical motion (a jump's rise, a fall, a let-down) is swept against
nothing: it meets only the support's answer. So a Mech whose feet come within 10 m under a drawn roof's top is
stood on that top, whether it walked or jumped there.

## The design

A face of a drawn piece holds a Mech up only from above:

- **Walking**: a drawn piece's face holds the Mech when it is within the climb over the feet **and no downward
  face of the same piece lies between the feet and it** in that column. The climb onto a step (`S_BWNDPR`'s
  5 m arms, a tank's top let down onto) is unchanged; a Mech under a hull edge or a roof has the piece's
  underside between, and is not stood on the top.
- **Falling, let down from a DropShip**: held where the feet came down through the face this tick (previous
  feet at or over it, new feet under it), which is what the band gives a falling Mech today.
- **Jumping**: rising, the Mech's top (feet plus its `MGEO` height) is swept up against the drawn pieces'
  downward faces in its column; one met stops the rise, and the Mech falls back onto what is under it. It is
  never lifted through to the top.
- Boxes, terrain sheets and the relief keep the band as it is (both builds').

What it would do to the pieces rules 113, 120, 122, 123 and 131 draw: their selection is unchanged; each of
their support faces gains the "underside between" gate. A sealed shell has none between the feet and its top
for a Mech beside it, so a climb is as now; an open shell's turned-over underside is exactly the gate. The
measure is their own tests with their switches on and off (`dish_arms`, `slender_boxes`, `sealed_boxes`,
`sealed_floor`, `open_boxes`, `open_floor`, `dropships`, `turned_boxes`; the server's `freb_bridges`), the
whole `mercs-server` suite, the 11 replays and the soak (unmoved: no recording's ruleset reaches it).

Cost a tick: one column query per Mech over the drawn pieces' downward faces under its plan (the same
candidates the support walks, a few hundred triangles inside a drawn piece's box), and one vertical segment
test while it is airborne. Not measured; the support's own walk is the bound.

## Why it is not built

It changes the support every actor, shot ground and spawn reads (`shot_ground`, `actor_ground`, `spawn_clear`,
`spa2_repairs`, `fighter_start`, the AI's ground probe), as a new rule in both presets, and adds a vertical
sweep the movement has never had. Its four conditions (every earlier box rule's tests on and off; the server
suite whole; replays and soak unmoved; the support under and on `V_BCRSHD` and `V_BDROPA` at a walk, a jump and
a fall) could not all be met inside this lane's stopping point beside `RULE` 131 and 132. `V_BCRSHD` and
`V_BDROPA` stay boxed.

## The question

Build "a drawn face holds a Mech up only from above" as a rule of its own (both presets, a lever back), so
that the crashed ship and rog1's DropShip can be drawn? It touches every Mech's support, not only theirs.
