# ADR 0254: A burning wreck's pops are drawn at its flying parts, then on the ground under it (Enhanced)

- Status: **Built**, 2026-12-08 (branch `fleet/wr7-pops`). **Unflown.** The
  picture only: no rule, no ruleset field, nothing of the simulation moved;
  every recording replays as before.
- The owner's words (the go-live plan, item 7): "after a Mech dies and falls,
  the explosions keep popping in the air where its body was." He said the
  plan's small items were in scope; he has not said whether Classic changes.
- Related: ADR 0118 (the wreck's fire kept); ADR 0239 (the debris's impact
  pictures and their levers); the wreck rule and its test
  (`a_wingman_on_a_fresh_wreck_walks_out_under_the_wreck_rule`, cleared on
  2026-12-08: the simulation's `an_ai_mech_walks_out_of_a_burning_wreck_only_under_the_wreck_rule`
  stands for it).

## The cause (seen)

`EffectPool::burn_wrecks` places each pop of a burning wreck at the wreck's
position (the classic origin, the hips) jittered in `x` and `z` only, for
`WRECK_BURN_TICKS` (1,810 steps, ten seconds). A pop is effect 3 (a small
explosion) or a burst of four, and effect 3 spawns a burst of four on top of
itself. Enhanced's `Debris::observe` draws each pop as an explosion fixed at
the card's spawn point, and the burst's pieces thrown from it. The thrown
parts, meanwhile, are tracked bodies that fall and land.

A replay of the owner's `sig2scn1` flight (20261208-002134, the Catapult;
the diagnostic `probe::pops_review`): the Mech that died at tick 2,916 popped
21 times, every one **532 units (5.3 m) over the ground** for the whole ten
seconds (the first at +0.08 s, the last at +9.7 s), while its 18 thrown parts
flew up to 84 m up and 50 m away and had all landed by +9.4 s. The Mech that
died at tick 14,799 popped 14 times at 603 to 625 over the ground for 6.3
seconds. Vehicles (the origin at the ground) and emplacements (50 over) pop
near the ground already; the fault is the Mechs'.

## What moved (the client's picture)

New `crates/mercs-client/src/debris/pops.rs`. A new card of effect 3, or a
burst card, standing within 700 units of a burning wreck and at no impact of
the step, is the wreck's pop. It is drawn:

- **at a thrown part that still flies** and is within 3,000 units (30 m, in
  all three axes) of the burn's place, the part chosen by an integer mix of
  the step and the wreck's handle (every card of one pop agrees; the same on
  every machine and every replay, no float hash); a part thrown farther
  carries no pop (the measured fault: the last part to land, 50 m away and
  80 m up, would take every late pop of the burn);
- **on the ground under the wreck** (20 units over it) once none flies, at
  the simulation's own jitter in `x` and `z`.

The pop keeps what it struck at the hips (burnt armour: no dust, no ground
mark), so it looks as before where it is drawn.

## What did not move

The burn's position, its damage and its credit, the cards and the pool, the
pops' sounds and light registration in the simulation, the wreck rule and its
test, the soak and the recordings. **The damage stays at the burn.** While the
parts fly, the picture of a pop can stand up to 30 m from the place its damage
is applied (the pop's splash is at the hips, with its jitter); on the ground
it stands as far from it as the hips are high (4.4 to 8.9 m). So a pilot can
be hurt by a burn he sees drawn elsewhere, by the burn's own splash around the
hips, as before; the picture is never farther from it than that (the splash's
radius was not measured here).

## The lever

`MERCS_WRECK_POPS=fixed` (or `original`) draws the pops where the simulation
put them, as before. Unset, the new picture under Enhanced's debris. The log
says which (`debris: a burning wreck's pops are drawn ...`).

**Classic keeps today's picture** by construction: its debris is off, so it
draws the original's cards at the simulation's place (as does
`MERCS_DEBRIS=cards`, and the CPU stage, which draws no pieces). **The owner's
question: does Classic take it?** The plan's guess is no. If he says yes, the
card loop in `Client::world_seen` would take the same `pops::place` for
effect-3 and burst cards; Classic's launcher block would need no lever (the
default would be the new picture) and a test would pin the card's drawn place
on a Classic client.

## Checked

`debris::tests::a_wrecks_pop_is_drawn_at_a_part_while_they_fly_and_on_the_ground_after`
(a pop on one of the parts, the same on two runs; on the ground under the
card's own `x`, `z` with none flying; `fixed` and a missile's card beside the
wreck stay put; the burn's place and the card's are the simulation's). The
numbers are in the lane notes.

## Not measured

Whether it reads better in flight: the stills (`notes\wr7-pops.md`) are
cluttered by the death's own plume and the small pops (150 wide). Cost (a
pop is a lookup of the parts). A death in water, on a steep slope, or of a
flyer or a vehicle; two more chassis only briefly. The GTX 960 and the M2.
