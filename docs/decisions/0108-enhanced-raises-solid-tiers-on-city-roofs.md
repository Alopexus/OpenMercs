# ADR 0108: Enhanced raises solid tiers on the city's roofs

- Status: **Built**, 2026-10-29, unflown; `RULE` version 82 (one byte after
  81's). **An Enhanced departure** in the rules group of
  [ADR 0019](0019-the-ruleset-switch.md); Classic keeps the roofs as
  authored.
- The owner's decisions: design plan, "Raised tiers".

## Context

The city uplift's layer 3 dresses the roofs of bet1, bet2 and bet4 with
drawn clutter ([ADR 0050](0050-world-dressing.md)'s path). On his first
look the owner found them "still a bit sparsely populated" and asked for
"a few raised blocks on the roof tops", the clutter placed on them too;
then: "the simulation will need to be aware of these also as the player
needs to be able to stand on top of the blocks as well. It shouldn't impact
the AI, the one exception being the building that the rescue helicopter
lands on top of." His picks: solid like a building, the AI's cover kept,
switched by Enhanced's rule, Enhanced only.

## Decision

Under `Rules::roof_tiers` (`RoofTiers::{Bare, Raised}`, Raised in
Enhanced's column):

1. **The layout** (`mercs_terrain::roofs`, `TIER_VERSION` 1, in a crate both
   the simulation's side and the dressing may read, exact across machines:
   integer draws, the flat test's cosine a literal): each roof found from
   the world's drawn triangles (a 50 cm grid from above, level within 5
   degrees, 3 m up or more) takes a few tiers by its area: plant plinths
   (1.2 m, the widest 1.5), machine rooms (3.5 m, the largest 4) and setback
   storeys (6 and 7 m), 3 m in from its edge and each other, square to the
   world's axes; a setback or the widest plinth may carry a machine room.
   bet1 324, bet2 323, bet4 327 at the first layout; at the second (the
   owner after his flight: "about twice the size"; `TIER_VERSION` 2),
   every tier twice its footprint and height (plinths 2.4-3 m, machine
   rooms 7-8 m, setbacks 12-14 m), bet1 331, bet2 312, bet4 308.
2. **No tier where it would mislead**: none on a roof a path task comes
   within 30 m over (bet4's rescue helicopter, `BET4ARE2` #1, comes down
   3 m over an 80 m roof), nor on one whose support lies more than 10 cm
   off its drawn height (bet2's 76 and bet4's 5 small rooftop tops, none of
   150 m² or more).
3. **Solid as a building** (`mercs_app::roof_tiers::install_into`, after
   the world's install, the relief and the sheets): a support box at each
   tier's top and a boxed scenery target of the same box, joined to the
   building under it (its static link, so a hit on a tier is a hit on the
   building, and its subtrees, so the building's destruction takes its
   tiers out of the support and the sweep). Every Mech's sweep stands above
   a plinth, so it steps up; at the second layout a machine room (7-8 m) is
   a wall to all but the tallest and a setback (12-14 m) to every one. A
   tier stops shots, and so blocks the AI's line of fire as a building
   does (cover, the owner's pick). Nothing in `mercs-sim` or
   `classic_*` changes.
4. **Drawn from the same layout** under the rule, whatever the street
   props' lever, from the small `mercs-dressing-tiers/1` package in
   `assets/remake/city-tiers` (as a Mech's is), never broken; the roof
   clutter (`MERCS_DRESSING_ROOFS`) stands on the tiers' tops.

The byte is 0 bare, 1 raised. **The layout** a flight raised them by is
its recording's header's `roof_tiers` (`crate::roof_tier_layout`, as the
relief's recipe is recorded): a replay pins it, and one that names none
(the first build of the tiers, `a0a88e07`) raises the first. Every layout
stays buildable (`mercs_terrain::roofs::tier_scale`). A career saved
before version 82 takes its column's value and keeps its preset; a
recording that predates it replays bare.
`MERCS_ROOF_TIERS=bare` (or `original`, `classic`, `off`) makes a flight
Custom, as `raised` (or `on`) does in Classic's column.

## Consequences

- The fight suites, the soak and the 11 standard replays fly no tier: they
  take no `FlightRules`, or were recorded before version 82.
- The AI on these maps is unchanged on the ground; a player on a roof
  behind a tier is in cover from it. An AI that jumps onto a roof meets the
  tiers as it would a building.
- The layout's map is about 9.5 million cells on each city (0.1 s at load,
  about 130 MB while laid out); watch the Mac.
- If the dressing draws nothing (off, or the Classic presentation over a
  Custom rule), the tiers stand solid and undrawn; the client says so.
  **Since round twelve** ([ADR 0173](0173-bet3-and-bet5-detailed-and-the-city-packages-shipped.md),
  amended) the GPU world draws them under Enhanced's look whatever the
  dressing's switch says (alone with it off); they stand undrawn only
  under Classic's look, on the CPU world or without their package, and
  the client says why.
- Census: `mercs-app`'s ignored `roof_tiers::the_city_roofs_tiers_are_solid`.
