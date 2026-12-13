# ADR 0203: A turned box collides as it is drawn on a MercNet map: FREB's bridges

- Status: **Built**, 2026-11-13; not yet flown. The owner's report on
  checklist 21 (a net game on FREB under Enhanced). The first build changed
  what a net game collides with on FREB under rules other than Classic's,
  so **protocol 24**, with no `RULE` version. **Amended the same night by
  `RULE` 102** (the owner's "Classic too", "Yes, the campaign too" and,
  after the census, "Standing 26 now, moving later"): a standing turned box
  is measured in its own frame **in both presets, in the campaign and in
  every net game**; a recording made before 102 replays the world box; a
  box a path task moves keeps its world box (a later step). See *`RULE`
  102* below; the sections before it say what the first build did.
- Related: [ADR 0198](0198-the-mercnet-maps-join-the-world.md) (the MercNet
  maps' ground; how a map is laid beneath the archive);
  [ADR 0079](0079-a-destroyed-static-is-gone-and-a-polygon-is-stood-on-from-above.md)
  (the support takes a polygon only from above);
  `docs/behavior/weapons-and-projectiles.md` (*The geometry: a slab test
  against an AABB*); `docs/reverse-engineering/scene-graph.md` (*Support
  height*).

## Context

The owner, checklist 21: "FREB seems to have some invisible platforms that
block weapon fire and can be stood upon by players along the sides of the
bridges between the plateaus. That may need to be looked into." FREB is
Curious Gorge: plateaus 149 m up, joined by bridges over a gorge.

## Measured

FREB's match as `mercs-server --map FREB` assembles it, under each ruleset
(a diagnostic dumping every collider, support box and drawn face; the
top-down plot `<lane-scratch>\freb\freb-zoom-ne.png`):

- **Nothing on FREB is hidden.** The map places no static objects (no
  destroyed forms), all 58 of `FREBARE1`'s placements are drawn, and the
  scene's 815 faces are all drawn at load. The colliders are 16 terrain
  sheets (kind 5, their own polygons, drawn) and **42 bridge decks**.
- **The decks are kind-0 boxes**: 30 x 60 x 1 m slabs (each draws six
  quads, its own box), their top at 148.91 m, 12 cm under the plateaus'.
  16 lie on the world's axes; **26 are turned** 20, 30, 40 or 50 degrees
  about `y`. A kind-0 node's collider and support are the box of its
  vertices **in world axes**, so each turned deck is boxed at up to 62 x 65
  m (4,016 m² against its 1,800 m²) and the box reaches **up to 29.5 m
  beside the deck** it draws, on both sides, at the deck's height: a floor
  in the air along every turned bridge, that stops a shot and holds a Mech
  up. That is his report.
- **Classic is the same.** Neither ruleset changes a box; the 42 boxes are
  identical under both. The relief (Enhanced only) is far below.
- **The census** (`freb_bridges::turned_box_colliders_census`, both
  archives' 121 worlds): 76 box colliders are turned, in 16 worlds, 72 of
  them overhanging by over a metre. **FREB is the only MercNet map with
  any** (its 26). The campaign has 50 in 15 scenes, most small (bet2's
  4.2 m, the med1 and buz1 pieces 3.5 to 5.2 m), some large (`lut4scn1`
  26.2 m, `rec2scn1` 22.2 m, `wol1scn1` 20.0 m, `tra2scn1` 18.2 m,
  `wol2scn1` and `wol4scn1` 15.0 m, `sig1scn1` 13.8 m). The overhang is
  measured along the frame's two ground-plane axes, so a piece also tilted
  off `y` reads larger than it stands (`LUT4ARE3`'s three, turned 8 degrees,
  whose world and own footprints are within a square metre of each other);
  the campaign's figures are a census to look at, not a finding.
- The 8-bit build's `FREBARE1` is byte for byte the 16-bit build's.

## What the original does

**Both builds box a kind-0 or kind-1 node by its turned vertices' world
box, for shots, a Mech's movement and the support alike** (a research read
of both binaries, every step read at the instruction):

- 16-bit: `0x10004934` writes each vertex's world position, the node's whole
  matrix (`node+0x3C` through `0x1005AB44`) applied, turn included, into the
  vertex record's `+0x0C`..`+0x14`; `0x10019E70` takes the box at the
  object's `+0x4C` over those slots (refreshed by `0x10019D1F`). The slab
  test `0x10017F60` (kinds 0 and 1) runs three world-axis slabs over it; the
  projectile walker `0x10018AD5` and the Mech's swept query `0x10018CEC`
  both reach it (slot `+4` of the collider table through `0x10018EE2`). The
  support query `0x100186B1` hard-codes kinds 5 and 0; its kind-0 arm
  (`0x10017E21` into `0x10017E85`) tests the point's `x` and `z` against
  the same box, both ends inclusive, and answers its top.
- 8-bit: the same in 16.16: `0x1001FF40` (the transform, from `0x10043920`
  with `node+0x3C`), `0x10012700` (the box, refreshed by `0x10012630`),
  `0x10011010` (the slab test, kinds 0 and 1), the swept query `0x10011AB0`
  (from the solver at `0x10026107`), the projectile walker `0x10011930`,
  and the support query `0x100115D0`, whose kind-0 arm `0x10010F70` tests
  `x` and `z` alone and answers the top.

So in the original a point beside a turned FREB deck but inside its world
box **stops a shot** and **blocks a Mech** (once the shot or the move meets
the deck's bounding sphere, the gate both builds run first: a 33.5 m
radius round the deck's middle, which trims the box's far corners), and
**holds a Mech up** at the deck's top (the support has no sphere gate). This
project reproduced it exactly, sphere gate included. **The platforms are the
original's**; the owner plays the original and is asked whether he remembers
them (`notes\questions.md`).

## Decision

**On a MercNet map, under rules other than Classic's, a box collider
turned off the world's axes is measured in its own frame**
(`mercs_app::turned_boxes`, `TurnedBoxes::OwnFrame`): the box of its
vertices along the node's own axes, which for FREB's decks is exactly the
slab each draws.

- **Shots and a Mech's movement** meet it as twelve outward faces (its own
  box's six sides), under its world box as the root the descent starts
  from, as a kind-5 node's polygons are (`Target::polygons`); the sphere
  gate, the key, the category and the world box itself are unchanged.
- **The support** takes its upward faces (the deck's top, two triangles)
  in place of the world box's top.
- **The relief's masks** keep its world box's footprint
  (`relief_masks::from_world` reads `MissionWorld::turned_boxes`), so the
  ground under it is the ground it was.
- **A box on the world's axes** (unturned, or a quarter or half turn) is
  its own world box already and is left alone; so is a box a path task
  moves.

**Who chooses** (the first build; since `RULE` 102 the ruleset's own
column, the own frame under Classic's rules too: see below). A net game's
simulation takes the match's settings alone (levers are sealed), so the
ruleset is the lever:
`mercs_session::net_game::turned_boxes` gives both builds' world box under
Classic's rules (`Rules::preset() == Classic`) and the own frame's under
any other, Enhanced's or a Custom set. The server and every client
assemble the match through `assemble_match` from the same settings, so
their worlds agree. The load prints `turned boxes: OwnFrame, 26 measured in
their own frame (ADR 0203)` on FREB (`World, 0` under Classic, `OwnFrame,
0` on the other twelve maps).

**The campaign does not move** (the first build; since `RULE` 102 its 26
standing turned boxes do, below). `world_repair::options`, every mission's,
kept `TurnedBoxes::World`; only `assemble_match` set it. The campaign's
50 turned boxes are a question for later, with a `RULE` version and a
replay of the owner's flights over them, if he wants them too.

**Protocol 24.** No message changes; the shared world's collision does
under Enhanced on FREB, and a client before 24 would predict a Mech held up
or a shot stopped beside a bridge where the server's world has nothing.

## Classic too? Answered: yes

He asks for a correction he approved in both presets more often than not
(the towers' crowns, the settled structures, the realigned hull). This one
is a departure from both builds, so it was built as Enhanced's, and the
question was put with the recommendation **Classic too**. He answered
"Classic too": `RULE` 102 below.

## Found on the way

- `docs/reverse-engineering/scene-graph.md`, *Support height*: the kind-0
  "top of the node's axis-aligned box" is the world box of the node's
  transformed vertices (`+0x4C`), tested on `x` and `z` alone, and the query
  hard-codes kinds 0 and 5 (the pointers are the table's). Corrected there.
- ADR 0079 and `docs/behavior/actor-collision.md` place the 8-bit build's
  swept query "inline in `0x1000F400` from `0x10011AF9`": `0x1000F400` ends at
  `0x1000F4FE`, and the swept query is its own function at `0x10011AB0`
  (no frame pointer, so `q8.py`'s `start_of`, which walks back to the last
  `push ebp`, misplaces it and any function like it). Recorded here, not
  rewritten there.

## Checked

At `c54661e3` (`fleet/freb`):

- `mercs-server`'s `freb_bridges` (archive, release), 3 of 3: beside
  each of the 26 turned decks, 20 m across from its middle over the gorge,
  Classic's world holds a Mech up at 148.91 m and the deck's collider stops
  a shot along it, Enhanced's holds nothing (0.00 m) and stops nothing; on
  each deck both hold at 148.91 m and stop a shot dropped through it. Pilot
  0 stood beside deck 23 and stepped two seconds: 148.91 m under Classic
  (standing on air), 133.27 m and falling under Enhanced; stood on the
  deck, 148.91 m under both. The census: 76 turned box colliders in 16 of
  121 worlds, 72 over a metre, FREB's 26 the only MercNet ones. The load
  prints `turned boxes: OwnFrame, 26` (Enhanced), `World, 0` (Classic).
- `mercs-app`'s three `turned_boxes` unit tests (a 40-degree deck is its
  1,800 m² slab, not its 4,016 m² world box; every face wound out; a box
  on the world's axes is left alone).
- `cargo clippy --workspace --all-targets -- -D warnings`; `cargo fmt
  --all -- --check`; `mercs-app`, `mercs-session`, `mercs-net`,
  `mercs-master` 383 passed; `mercs-server` 65 passed.
- `lane-sp-check.sh c54661e3`: the 11 standard replays matched every
  checkpoint and the soak's fingerprint is unchanged (`0x59a0704d2ca632d2`).
- Loopback net games on FREB (a `mercs-server` on `127.0.0.1`, four seats,
  a client flying the standard run's inputs for 22 s;
  `<lane-scratch>\freb\net\`): before, the `a661e8f8` flight build
  (Enhanced, four stills, no correction); after, this branch's release
  build under Enhanced and Classic: server and client each print the same
  `turned boxes:` line (`OwnFrame, 26` and `World, 0`), the client is
  welcomed at protocol 24 and its prediction agreed with no correction.
  The after client drew about a frame a second on this machine and took no
  stills (under Classic too, where nothing of this change acts; not
  looked into); where he stood is the server-side test above.

## The owner's answers, and the campaign's turned boxes (second build)

After the first build he answered (2026-11-13): **"Classic too"** (Classic
loses the turned decks' platforms as well) and **"Yes, the campaign too"**
(the same for the campaign's turned boxes, under both presets, a new `RULE`
so a recording made before replays as flown, with **stills of each scene's
turned pieces first**). This section is that census. The rule itself is
`RULE` 102 (below).

### The census, measured honestly

`mercs-session`'s `turned_boxes::the_campaigns_turned_boxes` (archive)
assembles every campaign scene as a flight does (`world_repair::options`,
both presets' columns, which turn the same pieces) and takes every box
collider (kind 0 or 1) whose placement frame has an axis off a world axis
(`own_box`'s own test). For each it measures the box of the piece's drawn
faces along its own axes, and against it: **the reach**, the farthest the
world box's footprint lies outside that box's footprint in the ground plane
(its eight corners' hull, so a tilted piece is not read larger, as the
first census did: its `LUT4ARE3` 26 m was its upright axis read as a ground
one); **the lift**, the most the world box's top stands over the piece's
own top anywhere over its footprint (a tilted piece's); and at the world
box's farthest corner, 30 cm in, what holds a Mech up under each measure.

**The 50 turned boxes in 15 scenes are two kinds**:

- **24 move** (a path task carries them; `bet2`, `buz1`, `lut4`'s
  `LUT4ARE3` three, `med1`, `rec2`, `sig1`, `tra2`, `wol1`): police cars
  (`V_BCOP`, 4.2 m reach), fleeing vehicles (`V_BFLEEA`, 5.2 m), a train's
  cars (`S_1REIVR`, 18.2 m), the aerospace craft and DropShips
  (`S_1STING` 3.5 to 4.5 m, `V_BAEROA` 2.7 to 2.9 m and tilted 3.5 degrees,
  `S_1CHIPE` 13.8 m, `S_1AHUEY` 20.0 m, `S_1CRIER` and its `S_1CRSDW` 21 to
  22 m). Their box is measured afresh each tick from their moved vertices,
  and the own frame, as built for FREB, leaves every moving box alone. **They
  are not changed**: see *Not decided* below.
- **26 stand** in 8 scenes, and these are what the own frame changes:

| Scene | Pieces | What | Turn | Own box (m) | Reach |
| --- | --- | --- | --- | --- | --- |
| `dow2scn1` | `DOW2ARE1:0`, `:2` | the landed DropShip's parts (`V_1DRPW`, `V_1DROPX`) | 1 degree off | 34 x 11 x 16; 86 x 55 x 65 | 0.6 m; 1.4 m |
| `lut3scn1`, `lut6scn1` | `LUT3ARE2:1`, `:4`, `:7` (and `LUT6ARE2`'s) | three aerospace fighters in formation (`V_BAEROA`), placed 420 m up with nothing drawn beneath | 80 degrees | 15 x 7 x 25 | 3.3 m |
| `lut4scn1`, `mcc1scn1`, `mcc5scn1` | `LUT4ARE2:3`, `:4` (`MCC1ARE4`'s, `MCC5ARE4`'s) | a tank wreck and its turret (`V_1DTANK`, `V_1DTRRT`) | 121 and 43 degrees | 27 x 6 x 22; 8 x 1.3 x 4.6 | 1.0 m; 2.7 m |
| `wol2scn1`, `wol4scn1` | `WOL2ARE1:64`, `:69` (and `WOL4ARE1`'s) | a low building (`S_1BSBLD`) | 52, 53 degrees | 21.5 x 5.1 x 15.5 | 10.3 m |
| | `:66`, `:80` | storage tanks on their side (`S_1BSTNK`) | 48 degrees | 12.5 x 10 x 33.7 | 12.2 m |
| | `:74`, `:76` | the hangar's blocks (`S_BMHGRC`, `S_BMHGRA`) | -33, 147 degrees | 33 x 17 x 21; 34 x 21 x 10 | 15.0 m; 14.9 m |

None of the 26 is tilted (lift 0), so each change is the floor and wall
beside it: at each one's far corner the world box held a Mech at its top
(5.1 to 21.0 m over the ground at `wol2`, 423.9 m in the air beside
`lut3`'s fighters) and the own frame holds it on what is below (the ground,
or nothing). The plots, the world box red and hatched over the piece as
drawn (its faces in their own colours), its own box green, the far corner a
yellow cross: `<lane-scratch>\freb\census2\<scene>.png`, one per
scene, the moving pieces at their first place.

### The support stays within the world box

The census found what FREB's slabs could not show: **a piece that is not
itself a box reaches past its world box with its own box**. `wol2`'s
storage tanks are cylinders on their side, and their own box's flat top
reaches up to about 4 m past the box of their vertices at two corners; 19
of the 26 reach past at a corner. A shot and a Mech's movement meet the own
faces only inside the world box (the root the descent starts from), but the
support had no such root, so unclipped the own frame would have held a Mech
up beside a tank where both builds hold nothing. **The own frame's support
is clipped to the world box's footprint** (`OwnBox::upward_within`), so it
only ever takes floor away; FREB's decks are their whole top either way
(`turned_boxes::the_support_stays_within_the_world_box`; the census asserts
nothing is held up at any of those corners).

### The 24 that move: later (his answer)

After the census and its plots he answered **"Standing 26 now, moving
later"**: `RULE` 102 changes the 26 standing pieces, and the 24 moving
boxes keep both builds' world box until a later step and `RULE` of their
own. What that step needs, as the census found it:

They were in the 50 he answered for. The own frame for a moving box needs
its twelve faces carried with it each tick (the path tasks carry a moving
kind-5 piece's polygons already) and its upward faces in the moving
support, and it reaches every moving box, not only those turned at load: a
car that turns a corner turns its box. The question is in
`notes\questions.md` (freb) with the recommendation: leave them to a later
`RULE` if he wants them, since they are vehicles and craft he shoots rather
than stands beside, except `tra2`'s train and `rec2`'s and `wol1`'s
DropShips, whose 18 to 22 m reach is the size of FREB's.

## `RULE` 102: both presets, the campaign's standing 26 (third build)

**The rule.** `Rules::turned_boxes` (`mercs_campaign::ruleset::TurnedBoxes`,
`World` or `OwnFrame`) is **`OwnFrame` in Classic's column and in
Enhanced's**, so it parts nothing and has no row in ADR 0019's table. It
is one byte at `RULE` version 102, after 101's: 0 the world box, 1 the own
frame. A career saved before 102 takes the own frame and keeps its preset;
**a recording made before 102 replays the world box** (`decode_ruleset`),
so the 11 standard replays fly as they were flown. `FlightRules::of` maps
it onto `mercs_app::turned_boxes::TurnedBoxes`, and
`world_repair::options` hands it to the world's assembly, so a campaign
mission, a replay and a net game each take their own rules' value; a
world assembled with no rules (`AssembleOptions::default`, the soak, the
harnesses, the fight suites) keeps the world box. `MERCS_TURNED_BOXES=world`
(or `original`, `off`) gives both builds' box in a flight and makes it
Custom; `own` (`own-frame`, `drawn`, `on`) the own frame. Every assembly
prints `turned boxes: <rule>, <n> measured in their own frame`.

**Who chooses, now.** A net game's turned boxes are its ruleset's column
(`net_game::turned_boxes`, through `FlightRules::of`), so **a Classic net
game loses FREB's platforms too**; the server and every client assemble
the match from the same settings as before. Only a Custom ruleset whose
byte is the world box keeps them (`freb_bridges`' control). The protocol
stays 24: the welcome's ruleset carries the byte, and both ends of a match
are one build.

**Standing, not moving.** `mercs_app::world` measures a kind-0 or kind-1
instance in its own frame only when no path task moves it: `moved_by`
(its placement in a path task's subtree, `world.path_tasks[..].subtree`)
is `None`. That is the same test that keeps a moving piece out of the
support; the first build already had it, so the campaign's 24 moving
turned boxes keep both builds' world box under `OwnFrame` and the 26
standing ones change. The census asserts it scene by scene (the own frame
measures every standing turned box and no other).

### Checked (`RULE` 102)

At `0a36d1f7` (the rule) and `ac733073` (the self-test's probe), on
`fleet/freb`:

- `lane-sp-check.sh ac733073`: the 11 standard replays matched every
  checkpoint (each recorded before 102, so each replays the world box) and
  the soak's fingerprint is unchanged (`0x59a0704d2ca632d2`).
- `mercs-server`'s `freb_bridges` (archive, release), 3 of 3: beside each
  of the 26 turned decks, over the gorge, Classic's and Enhanced's worlds
  hold nothing up and stop no shot, the world-box control (a Custom
  ruleset, `TurnedBoxes::World`) holds a Mech at 148.91 m and stops the
  shot; on each deck all three hold and stop. Pilot 0 stood beside deck 23
  for two seconds: 133.27 m and falling under Classic and under Enhanced,
  148.91 m on the world box; on the deck, 148.91 m under all three. The
  loads print `turned boxes: OwnFrame, 26` (Classic, Enhanced) and `World,
  0` (the control). The census of 121 worlds unchanged (76 in 16).
- `mercs-session`'s `the_campaigns_turned_boxes` (archive): 50 turned
  boxes in 15 scenes, 24 moved by a path task and left as they are, 26
  standing in 8 measured in their own frame under both presets' columns.
- The fight suites (`archive-one.sh ... mercs-app --test integration --
  mission_fight`): 5 of 5 (they fly no flight rules, so the world box).
- `cargo clippy --workspace --all-targets -- -D warnings`; `cargo fmt
  --all -- --check`; `mercs-campaign` 243 passed, `mercs-shell` 78,
  `mercs-session`'s and `mercs-app`'s library and tests, the client's
  `campaign`, `preset_restart`, `standard_run`, `menu_pages` and
  `world_repair` tests (118 passed); `mercs-server` 65 passed, run alone.

### Where he stood, in the client (`RULE` 102's evidence)

A self-test instrument, `MERCS_SELFTEST_STAND_AT=<x>,<z>,<y>` (metres;
`mercs-client`'s `stand_probe`), stands the player's Mech at a point a
second in and prints where he is every half second. The release client at
`ac733073`, held still (`MERCS_SELFTEST_HELD=0,0.05,0,0`), stood at a
standing turned box's far corner, 30 cm inside its world box, at the world
box's top; the control is the same build under `MERCS_TURNED_BOXES=world`,
both builds' box and the code path before 102 (`<lane-scratch>\freb\r102\st\`):

| Scene, piece | Stood at (m) | World box (the control) | Own frame (the rule) |
| --- | --- | --- | --- |
| `wol2scn1`, `WOL2ARE1:76`'s corner (the hangar's block, inside `:74`'s world box too) | (-92.6, 21.0, -121.6) | held at 21.00 m for 4.5 s | fell: 19.67 m at 0.5 s, 8.91 at 1.5 s, the ground (0.00) at 2.0 s, 2.9 m out |
| `mcc1scn1`, `MCC1ARE4:3`'s corner (the tank wreck) | (-251.6, 5.85, -469.9) | held at 5.85 m for 4.5 s | fell: 4.88 m at 0.5 s, the ground at 1.5 s, 4.9 m out from the wreck |

The load printed `turned boxes: OwnFrame, 6 measured in their own frame`
on `wol2scn1` and `OwnFrame, 2` on `mcc1scn1` (`World, 0` under the
lever), the census's standing counts.

## Consequences

- A net game on FREB, under Classic's rules or Enhanced's: nothing beside
  a turned bridge holds a Mech up or stops a shot; a Mech that walks off a
  deck's edge falls into the gorge where before it walked on air; the
  decks themselves, the axial bridges and the plateaus are as they were.
  A Custom ruleset with the world box keeps the original's platforms.
- The campaign, both presets: the 26 standing turned pieces in `dow2`,
  `lut3`, `lut4`, `lut6`, `mcc1`, `mcc5`, `wol2` and `wol4` stop shots and
  hold a Mech up where they are drawn, not 1 to 15 m beside them (423.9 m
  in the air beside `lut3`'s and `lut6`'s fighters). The 24 moving ones
  are unchanged.
- No other MercNet map changes (none has a turned box).
- A recording made before `RULE` 102 replays as it was flown.
- Servers, bots and clients fly from one build at protocol 24.
