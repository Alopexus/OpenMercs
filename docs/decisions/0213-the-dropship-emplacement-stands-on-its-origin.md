# ADR 0213: The DropShip emplacement stands on its origin, both presets

- Status: **Built**, 2026-11-22 (lane dropships, branch
  `fleet/dropship-places`, over `fleet/basin-landing`). **Unflown.** `RULE`
  106, both presets.
- The owner's words. His checklist 25 notes (2026-11-21): "that dropship
  appears to be offset quite substantially from where it should be sitting
  on the map [...] I can see a flat patch of ground nearby that I think it
  is supposed to be sitting on top of [...] out4scn1 also has this problem,
  the geometry of the dc dropship is offset substantially from where it's
  'target lock' reticle resides and the geometry of the dropship is partly
  embedded in the terrain relief so we'll want to resolve this bug at both
  places and perhaps check to see if it exists anywhere else in the other
  maps/scenes too". And in the session, shown what was found: "TURRETE can
  be moved to it's origin, classic too. It's likely a bug, lets just make
  sure that the fix doesn't result in the actor being placed in incorrect
  locations on any maps as well, in case the developers adjusted for it in
  some scenes, but not others."

## In short

**The DropShip of `out3scn1` and `out4scn1` is an actor, `TURRETE`, whose
model is authored 93 m from its own origin; it now stands on its origin, in
both presets.** Its hull, its hit volume and its muzzles move the 93 m
together, onto the spot the scene is authored round: where it is spawned,
where its group's marker stands, where the target box is drawn and where
Enhanced's relief holds the ground flat. Every other
chassis is untouched. A recording made before `RULE` 106 and
`MERCS_CHASSIS_ROOTS=authored` keep the archive's placement.

## What was found

`crates/mercs-app/tests/integration/dropship_places.rs` (an instrument and
this rule's test; the archive, no terrain package loaded):

- **Not a structure.** `out4scn1` places no static object at all. Both
  scenes spawn `turrete` with the loadout `drp20std`, named "DC Dropship":
  a class 3 emplacement (`docs/behavior/class-3-emplacements.md`). They
  are the only two spawn records in the archive that name it. (`out3scn1`
  also places a structure `V_BDROPC`, the wreck over crater M; it is drawn
  on its collider and is not this.)
- **Its root is authored off its origin.** The chassis's root (authored
  key 1, which the 13 parts and both `THNG` nodes hang under) carries the
  translation `(-8382, 1805, 4020)` off key 0, the actor's own node, which
  a chassis does not place. In the chassis's frame that is 92.9 m in plan.
- **So drawn as authored it stands 93 m from where it is spawned.** Its
  volume's centre lies 9,293 units from the actor's position on both
  scenes: on `out4scn1` (origin (-7700, 0, 120000), heading 270) at
  (-11720, 128378), inside the box of a terrain sheet (`OUT4ARE1` #215),
  the surface under the hull's square 1.6 to 7.7 m high; on `out3scn1`
  (origin (120000, 0, -70000), heading 180) at (111622, -74020), on open
  floor, which Enhanced's relief raises 4.8 to 11.0 m there.
- **Nowhere else.** Over the 108 mission scenes no other actor's volume
  stands more than 4.1 m from its origin, and no other flown chassis's root
  more than 4.2 m (most Mechs under half a metre).

## Did the developers adjust for it? (his question)

No, on either scene. If a scene had been adjusted, its spawn point would
have been moved so that the hull, 93 m off, landed on the spot meant for
it; then the spot meant for it would lie at the hull, not at the spawn
point. What each scene holds:

| | At the spawn point (the origin) | At the authored hull, 93 m off |
|---|---|---|
| `out4scn1` | the group's own marker (marker 3, group 3) exactly on it; flat floor under the whole 34 m square; a terrain sheet's box (`OUT4ARE1` #215) begins 26.6 m from it | nothing authored for it; the whole square lies on that terrain sheet, 1.6 to 7.7 m up it; the player's own spawn 93 m away |
| `out3scn1` | the group's own marker (marker 5, group 5, radius 100 m) exactly on it; flat floor under the whole square | nothing authored for it; open floor; 93 m from the centre of its own 100 m marker |

The same offset turned by two different headings (270 and 180) lands the
hull in two unrelated places, one of them in the side of a terrain sheet. Both spawn
points are the places the scenes are built round. So the move puts the
hull where each scene means it, and there is no third scene to check.

## What the original does: not settled

This project draws a chassis's root at its authored translation over the
actor's position in plan, and at the actor's position in height
(`ChassisSpec::rest_height`). Its own notes read the original two ways:
`target_anchor` has both builds centring an actor's box on the object's
position, "which is where the model's root is drawn" (`0x1003985B`);
`chassis_model::root_height` has the physical update writing key 0 at the
origin, with "why that does not float every Mech by its hip height"
unread. If the original overwrites the root's whole translation, it draws
this hull on its origin and the 93 m was this project's fault in both
presets; if it adds it, the original shows the hull 93 m off too, on
`out4scn1` in the side of a terrain sheet. A read of the original's code settles
it, and would also say whether every chassis's root (0 to 4.2 m off)
belongs on its origin. The owner's decision does not wait for it, and the
rule is held to this one chassis until it is read.

## Decision

**Under the rule the chassis `mercs_assets::chassis_model::ROOTS_ON_ORIGIN`
names, `TURRETE` alone, is resolved with its root's translation zeroed in
`x` and `z`** (`chassis_model::geometry_placed`, `RootPlace::OnOrigin`),
before anything is composed from it. Every part hangs under that one
placement, so the parts, the node origins, the bounds, the fire origins
and the mount all move with it; its authored height stays (its lowest part
is on the floor as before). The models a mission measures
(`mercs_app::geometry::measure_actors`: the volumes, the muzzles, the
floors) and the client's own loads of a chassis (the wreck's level, the
cockpit's) ask one place for the rule (`mercs_app::geometry::root_place`,
from `MissionRuntime::chassis_roots`), so what is drawn, what a shot is
tested against and where its shots leave from agree.

**Both presets**, on the owner's word: nothing here is Enhanced's alone.

**Plumbing**, after RULE 105's at every site: `Rules::chassis_roots`
(`ChassisRoots::{Authored, OnOrigin}`), `OnOrigin` in both columns; one
byte at version 106 after 105's, 0 authored and 1 on the origin: a career
saved before it takes its column's and keeps its preset, a recording
before it replays the archive's placement (`decode_ruleset`).
`FlightRules::chassis_roots` onto `MissionRuntime::chassis_roots` in the
session's configure, before the models are measured (its line "chassis
roots: ..."); the runtime defaults to the archive's, so the soak and every
harness measure the models they always did.
`MERCS_CHASSIS_ROOTS=authored|original|off` or `origin|on`; the shell's
overrides, preset_restart's votes and restart. No lever in the Classic
blocks (Classic takes it too), no options row. The net game carries the
byte in the welcome's ruleset, so the protocol stays 24.

## Before and after

`cargo test -p mercs-app --release --features instruments --test integration
dropship_places::the_dropship -- --ignored --nocapture` (the feature since 2026-12-08):

| Scene | Before (as authored) | After (`RULE` 106) |
|---|---|---|
| `out3scn1` | the volume's centre 9,293 units from the origin; the ground under the hull's square 4.8 to 11.0 m high (Enhanced's relief) | 4 units from the origin; the ground under its square flat (0 to 0) |
| `out4scn1` | 9,293 units from the origin; the surface under its square 1.6 to 7.7 m high (a terrain sheet) | 4 units; flat (0 to 0) |

The box is the same size and stands at the same height; every other
actor's volume on both scenes is the same to the bit; `timbrwlf`, loaded
under both, is the same model.
