# ADR 0079: a destroyed static is gone, and a polygon is stood on from above

- Status: **Built**, 2026-10-22, wave 5's W15; unflown. The number is a
  placeholder until integration, as is `RULE` version 55 (W15's placeholder
  53, renumbered after G12's 52 and R11's 54; 53 appends nothing).
  **Both presets**: the owner, of spa3's and mcc1's bugs, "I tested
  classic as well and was able to push out-of-bounds there too. So classic
  needs the fix too."
- Corrects what [actor collision](../behavior/actor-collision.md) and
  `mercs_sim::support` left unread: what a destroyed static leaves to
  collide with, and which faces the support descent stands an actor on.

## Context

The owner's notes to stage 9 (design review notes, 2026-10-21,
night). Q19: "destroyed wall sections of the base on mcc1scn1 continue to
block the player (and other mechs) from traversing even once they are gone.
Should be fixed too." Q18 (spa3 takes place inside a cave of the station):
"it is currently possible to push through the walls of the cave, which is
not supposed to happen. The AI can seemingly do this too, and some times
shifts to the platform above the cave, this should also be prevented." Q28:
"spa3's wall collision issues can be resolved alongside it's other next
stage work." His flights: `wave5-stage9-e-mcc1scn1-20261021-211955`,
`wave5-stage9-e-spa3scn1-20261021-211646` and, in Classic,
`wave5-stage9-c-spa3scn1-20261021-215521`.

## 1. A destroyed static is gone (a recovery, both presets)

**Measured.** mcc1's base walls are `MCC1ARE1`'s "Fortified Wall" statics,
each a kind-0 box 5.3 m thick, 87 m long and 53.6 m tall, 150 hit points,
whose destroyed form is a one-triangle stub (nine units across, at the
ground): nothing of the wall is meant to stand once it dies. The owner's
flight replayed with no window (the client's ignored `w15_walls_tests`,
273 of 273 checkpoints matched) names every world contact's collider: from
tick 46,729 he pressed against `MCC1ARE1` key 31, which he had destroyed,
62 times, held 6.4 m (his Catapult's radius) off its box. The archive test
`world_collision::mcc1s_destroyed_wall_lets_a_mech_through` destroys the
same section with the runtime's own removal (the review hook
`MissionRuntime::destroy_static_for_review`, beside `damage_static`) and
walks a Mech west into it: held at x -8,859 with 1,279 contacts, exactly as
when it stands.

**Cause.** `damage_static`'s removal put the section's colliders in
`scenery_removed`, which a shot, a splash, the target list and a drawing
client honour; the swept world query (`sweep_world`) never asked it, and
the support kept the box's top. **Both builds delete the node**: the
removal (16-bit `0x1005F301`, 8-bit `0x10046630`) sets the node's `0x200`
and `0x800`, the slot's bit 4, ends its tasks, and frees the standing
node at `+0x1C` through `0x100046E3` (8-bit `0x10002DC0`), which unlinks it
from its grid cell's list (`0x100490B2`, 8-bit `0x10035500`: the `+0x0C` /
`+0x10` links the walkers follow) before freeing it; then it reveals the
destroyed form. The swept query (`0x10018CEC`; 8-bit inline in
`0x1000F400` from `0x10011AF9`) and the support query (`0x100186B1`) walk
exactly those cell lists, so the standing object neither stops nor holds up
anything once it dies. Its destroyed form collides as its own geometry
does (the reveal calls `0x1005F729` on it, which by its use rebuilds the
node a hidden child lost; not traced further here).

**Built.** Under `WorldCollision::Recovered` the swept query skips a piece
in `scenery_removed`, and every removal (`damage_static`, a registered
child's, a thrown wreck's) goes through `MissionRuntime::remove_scenery`,
which also takes a supporting piece's box top or polygons out of the
support (`SupportSurface::remove`, matched by value through the index).

**The reach** (`world_collision::the_destructible_statics_that_collide`,
every mission scene): 770 destructible statics with colliders in 52 scenes
(823 colliders), 400 of them over 10 m tall; 415 have a destroyed form
that collides over a metre tall, which stays solid once revealed.

## 2. A polygon is stood on from above (a recovery, both presets)

**Measured.** spa3's cave is `SPA3ARE1` key 5 (its floor at 137 units and
the ramps to the spawn's ledge) inside key 7 (the ice slab, its top the
deck 107.76 m up, its underside about 9.4 m under the floor plane) with key
6, the walls: 163 of their 168 triangles lean in over the floor and face
down into the cave. In the owner's Enhanced flight (81 of 81 checkpoints
matched in the trace) his Mech walked the floor at 137 until tick 12,576,
when the support set it on 1,100: wall triangle 128 of key 6, normal (0.70,
-0.35, -0.62), within the support's ten-metre band over the floor. He then
walked down that plane out through the wall it belongs to with no contact
(the sweep meets a wall face only from the side it faces), off its edge to
the floor plane and onto the slab's underside, also facing down, where he
walked at -9.6 m to the end. His Classic flight did the same at tick 6,173
(137 to 1,133). The AI: one Enhanced actor set on 1,135 at tick 7,517, two
Classic ones likewise, and Classic's AI 0 climbed an overhang tick by tick
from the floor to 46 m (ticks 3,568 to 3,593) and walked on across the
cave in the air. The nuke marker spa3 places at (-26,700, -20,000) was set
down on the slab's underside at its spawn.

**Cause.** `SupportSurface`'s polygon test took a polygon of either facing.
**Both builds' support descent takes a face only where its plane normal
points up**: the kind-5 leaf (16-bit `0x1001AED5`-`0x1001AEE6`) loads the
face's normal `y` (`+0x18`) and skips the face unless it is greater than
`0.0` (`0x100871F8`); the 8-bit build's (`0x1001321D`-`0x10013222`, from
its kind-5 support entry `0x10011390`, dispatch table `0x1006E9B0`) tests
the 16.16 value `jle`. So an overhang, a ceiling or a body's underside is
never ground.

**Built.** `SupportSurface::set_from_above`: a polygon answers only where
its winding normal points up (the face's own plane normal the collider
already culls by). The runtime sets it every step from the rule.

**The reach** (`world_collision::the_support_s_downward_polygons`): 2,151
support polygons face down or stand on edge in 39 mission scenes, 1,274 of
them reaching the band over the surface under them at their middle or near
a corner (out1 to out4 119 each, sol3 91, sol1 84, mcc4 and mcc7 75 each,
spa3 71, gra3 and gra5 49 each, lut2 and lut5 48, buz1 40); none on lut4,
the soak's scene.

## Plumbing

One `RULE` version, 55 (a placeholder), **one byte**:
`Rules::world_collision` (`WorldCollision::{Before, Recovered}`),
**Recovered in both columns**, so no preset differs by it and a career
saved before keeps its preset. A recording made before version 55 decodes
Before and replays as flown. The lever `MERCS_WORLD_COLLISION=before` (or
`off`, `kept`; `recovered`, `on`), against the column a flight is Custom.
The places version 55 touches: `mercs-campaign` `ruleset.rs` (the enum, the
field, both columns, a test) and `save.rs` (`RULESET_VERSION` and its doc,
the import, `write_ruleset`'s byte, `decode_ruleset`'s `version < 55`,
`read_ruleset_as_stored`'s default, read and both `Rules` builds, the
legacy pop's pop, `appended_since`'s `55 => 1` (R11's `53 => 0` kept),
W11's footing `after` (`55.. => 20`, `54 => 19`), R11's no-value offsets
(now `- appended_since(54)`), G12's and R11's rest-as-recorded restores,
the 26 rest-as-recorded restores in all and the two as-flown closures, `FIXTURE_FINGERPRINT` `0x8cf9_8653_39cb_a065`, the
version's own test); `mercs-shell` `ruleset.rs` (`Overrides`); the client's
`campaign.rs` (`FlightRules`, the lever, `flight_rules_over`, the 30 strip
offsets +1 of those taken before a truncate, a test), `preset_restart.rs`,
`standard_run.rs` (two literals) and `main.rs` (the runtime's field and its
load-log line); `mercs-sim` `world_collision.rs`, `support.rs` and
`mission_runtime.rs` (the field, the sweep's skip, `remove_scenery`, the
support's facing each step, the review hook).

## Consequences

- A destroyed wall, building or vehicle no longer stops or holds up a Mech
  where it stood; its destroyed form, where it has one, does. Both presets.
- No actor is set on an overhang's underside, a ceiling or a body's
  underside: spa3's cave holds the player and the AI (400 walks from its
  floor into its walls: 15 escaped before, none now), and a downward
  polygon anywhere else no longer lifts an actor. Both presets.
- **For L11 (spa3's deck remade)**: the fix reads only the facing of each
  support polygon (its winding normal's `y`) and the swept query against
  the cave's walls from the side they face. A remade cave must keep its
  floor wound up, its walls and overhangs wound to face into the cave
  (down where they lean in), and no upward face inside the walls' rock
  within ten metres over the floor's edge; and if a remade sheet replaces
  the original's collision (the relief rule's `sheet_collision`), the same
  holds of its triangles.
- The soak's fingerprint does not move (`0xd6e4b94567691382`: lut4 has no
  downward support polygon and no destroyed static is met); the eleven
  standard-run recordings replay as recorded, and replay all their
  checkpoints under the recovery too; `mission_fight` holds. The owner's
  stage 9 flights replay as recorded; brought to version 55, his mcc1
  flight drifts at 259 s (the destroyed wall, 258 s) and his spa3 flights
  at 1 s (the marker no longer set on the slab's underside).

## Verification

`mercs_sim::world_collision`'s test; `support`'s
`only_an_upward_polygon_holds_an_actor_up_from_above` and
`a_removed_surface_holds_nothing_up`; `mercs_campaign`'s version test and
both presets' column test; the client's lever test; the archive tests
`world_collision::` (the mcc1 walk under both rules, the spa3 walks under
both, the two censuses); the client's ignored measurement
`w15_a_recorded_flight_against_the_world` (`W15_FLIGHT`, `W15_RULE`,
`W15_OUT`); stand-in clips of the owner's three flights, base as recorded
and head brought to version 55, on the share.

## Amendment (wave 5's W16, 2026-10-25; no `RULE` byte, nothing changed): the walk-and-jump check on the census's flagged maps

**The question.** The owner's condition on section 2 ("as long as it
doesn't allow the player or AI to go out of bounds") was checked on spa3
alone; his Q19 of stage 10 asked for the same check where W15's census of
steep upward faces (normal `y` above 0 and under 0.7071, within the
support's band over the surface under them) flagged other maps: mcc2,
out1 to out4, lut2, lut5, mcc5, buz1, mcc1, rec1, wol1, wol3 and wol5.
The census faces were found again exactly (307, 289 x 4, 59 x 2, 58, 55,
51, 47, 43 x 3).

**The instrument** (the client's ignored test `w16_walls_elsewhere`,
`sheet_collision/w16_walls_elsewhere_tests.rs`). Each flagged face is a
wall (one collider's faces within a 40 m cell); from 20 m and 50 m out
along its facing, head on and 30 degrees either side, a Mech walks into it
900 ticks, hops at it three times, runs W15's jump sequence and takes a
running jump at it; it then waits until it has stood on something for 60
ticks and walks away (four directions). Cases: Classic (archive geometry),
Enhanced with its relief over the archive's geometry, and Enhanced over the
remade sheets where any are placed (rec1 alone among these maps). Chassis:
the player's Catapult and every distinct AI Mech chassis of the scene, with
the map's gravity and climb divisor, through the integration and world
sweep the AI's tick uses. A run escapes when the actor is inside geometry
(R12's test, a box only inside its broad-phase sphere, or behind any upward
face more than the band over its feet), under the ground (more than a metre
under the relief or floor plane with no upward surface under its feet) or
out of an enclosure; none of these maps is walled in plan. The AI's own
decisions: each mission run 60,000 ticks with the player set beside each
AI actor in turn. **Controls**: per scene and case the inside test fires
under an upward face and in a box (out2 to out4 and spa3 have no box);
on spa3 at both builds' pace under the rules before version 55 the same
harness lets 5 of 504 face runs and 79 to 83 of 896 floor runs out per
chassis, and under the recovery none of the face runs.

**The table** (runs over both presets and every chassis; the last
Enhanced chassis on out1, out2 and out4 was stopped unfinished when the
swarm ended):

| Map | Walls | Runs | Escaped | Stuck | Highest stood |
|---|---|---|---|---|---|
| mcc2 | 24 | 5,280 | 0 | 0 | 32.0 m |
| rec1 (+ remade) | 30 | 16,260 | 0 | 2 | 65.6 m |
| buz1 | 55 | 2,640 | 0 | 0 | 46.7 m |
| mcc1 | 51 | 12,240 | 0 | 1 | 43.3 m |
| mcc5 | 58 | 8,352 | 0 | 3 | 43.0 m |
| out1 | 126 | 19,692 | 0 | 1 | 71.9 m |
| out2 | 126 | 19,740 | 0 | 0 | 71.9 m |
| out3 | 126 | 16,920 | 0 | 0 | 71.9 m |
| out4 | 126 | 14,100 | 0 | 0 | 115.2 m |
| lut2 | 12 | 1,728 | 0 | 0 | 15.8 m |
| lut5 | 12 | 1,728 | 0 | 3 | 15.8 m |
| wol1 | 42 | 8,064 | 0 | 2 | 23.2 m |
| wol3 | 42 | 10,080 | 0 | 2 | 19.2 m |
| wol5 | 42 | 10,080 | 0 | 1 | 19.4 m |

146,904 runs, **none escaped**. The stuck runs are the parked AI walking
back across thousands of runs and standing in the way: lut5 rerun with the
AI re-parked before every run reads 0 stuck and is otherwise identical.
The high stands are hill and mountain tops (out4's 115 m is a walk up
`TLAMTNMA`'s slopes), in bounds. The AI's own fights: none out on any of
these maps but one Enhanced mcc2 fight, where a jump-jetted AI that shut
down from heat in the air came to rest 4 m inside the box of a lattice
tower (`MCC2ARE2#4`) on a hangar roof. **Both builds** run no collision
test for a non-player actor in lifecycle 3 (16-bit `0x1003450A`, 8-bit
`0x10025F85`-`0x10025FA0`: only states 2 and 4) and still move it (the
physical update leaves early only for a supported wreck or a scattered one:
16-bit `0x1003884D`-`0x10038875`, 8-bit `0x1002908F`-`0x100290AA`), so a
shut-down Mech coasts through anything. Not changed; a question.

**spa3, beyond the list.** Floor starts on the spawn ledge's ramp (not
among W15's flat floor points) find a way out under the recovery: walking
or hopping into the cave wall at bearing 22.5, the collision response
slides the Mech into the plan of wall face 95 of `SPA3ARE1` key 6 (normal
`y` 0.19, a steep upward face), the support lifts it onto the face a few
metres at a time, it climbs to the face's top edge at 69.6 m and walks off
into the ice slab's interior, where it falls to the floor plane. At the
column's pace (R17) 1 of 896 runs of the Commando's chassis in each preset
and none of the Catapult's; at both builds' pace 2 and 6. The AI's own
fights on spa3 never take it; over L11's remade cave the Catapult's 896
runs did not (the AI chassis' were stopped unfinished). **Both builds**
lift an actor onto the greatest candidate within 1,000 units of its query
(16-bit `0x100187CF`-`0x10018800`, 8-bit `0x1001169C`-`0x100116B6`), take
any face whose plane points up (section 2), and ask at the actor's origin,
above its feet, where this project asks at its feet (W15), so the original
reaches at least as high. Not changed; a question.
