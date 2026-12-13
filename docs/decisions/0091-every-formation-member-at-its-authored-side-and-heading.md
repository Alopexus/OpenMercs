# ADR 0091: Every formation member at its authored side and heading

- Status: **Built**, 2026-10-23, wave 5's R14; unflown. The number is a
  placeholder until integration, as is **`RULE` version 64** (one byte,
  appended after R13's 63). **Both presets** (a correction of this
  project's misread, which neither original build shares).
- The owner, told how a formation is placed and what the misread does (the
  side mirrored, a slot heading of 0 facing 180 degrees away, 137 members
  in 51 scenes, his lancemates' seats): "I agree. Lets fix it now as it's
  own lane before the flight build. Thank you for the details." Earlier, of
  gra3's DL Flashman, after checking the DOS release: "the flashman is
  supposed to be placed inside of the other half of the shipwreck, not
  outside the ship. Lets fix this up accordingly" (design review notes,
  "R12's follow-up questions" and "the formation mirror explained").
- Corrects [ADR 0086](0086-a-start-inside-any-geometry-begins-clear-of-it-out-in-the-road.md)
  section 7 (gra3's Flashman "stands where it was authored": it stood
  where the misread put it) and reads the placement recovered in
  [group placement and formations](../behavior/group-placement-and-formations.md).
  The start rules of [ADR 0067](0067-spawns-set-on-their-ground.md),
  [ADR 0080](0080-a-start-inside-a-building-beside-it-and-classics-clear-side.md)
  and ADR 0086 take the corrected starts as they take any.

## 1. What both builds do, read in both

Both builds have one frame, the archive's: the world, the markers and the
formation templates are all read in it, and a slot is turned in it.

- **16-bit** (`mercsw.dll`). The `NAVP` loader (`0x10072A1C`..`0x10072B15`)
  passes a marker's `X`, `Y`, `Z` through the include transform
  (`0x1005EF9F`) into `+0x18`..`+0x20` and its heading, `/65,536`, into
  `+0x14`, nothing negated. The `FTBL` loader (`0x1006FF07`) stores each
  slot's `X` (`+0x18`), `Z` (`+0x1C`) and heading (`+0x20`, `/65,536`) as
  read; the `STAR` path copies a template into the group's storage
  verbatim (`0x1002A29E`, `rep movsd`). Mission start (`0x10040733`) calls
  `0x1002A44B(group, X, Y, Z, heading)` with the marker's fields, which
  writes the anchor's `+0x50`, `+0x54`, `+0x58`, `+0x60`; for every other
  member `0x1002A57C` reads the slot from the group's copy (`+0x10`,
  `+0x30`, `+0x50`) and turns the point `(x, 0, z)` by the anchor's world
  matrix (`0x10031730`: `x' = m0 x + m1 y + m2 z + m9`, rows of three); the
  member's node is set to that point at the group's `Y` (`0x1005A79B`) and
  rotated `(0, slot heading, 0)` (`0x1005AACC` into the builder
  `0x10031EC9`, whose yaw-only arm writes `m0 = m8 = cos`, `m2 = sin`,
  `m6 = -sin`, MSVCRT's `cos` and `sin` of the heading times `pi / 180`).
  So `x' = x cos h + z sin h + X`, `z' = -x sin h + z cos h + Z`, facing
  the slot's heading.
- **8-bit** (`MERCSW.DLL`, unpacked). The `FTBL` loader (`0x10063360`..)
  stores `X`, `Z` and the 16.16 heading as read; the copy and the rebase
  (`0x1001DE74`, `0x1001DF96`..) as the 16-bit's. Mission start
  (`0x1002E5C0`) calls `0x1001DFE0(group, X, Y, Z, heading)` with the
  marker's `+0x18`, `+0x1C`, `+0x20`, `+0x14`; each member's slot is read
  at `0x1001E0E0` and turned at `0x10023A20` (2.29 fixed point, each row's
  sum shifted 29 with its last bit carried in) by the matrix
  `0x100240B0` builds: its yaw-only arm writes `m0 = m8 = cos`
  (`0x100206ED`, the sine of the angle plus 90 degrees), `m2 = sin`
  (`0x10020680`, a table), `m6 = -sin`. The same arithmetic.

This project assembles the world in a frame mirrored in `Z`
(`scene::SCENE_BASIS`) and, since `3383afee` (2026-09-12), takes each
marker into it (`instantiate::marker_position`, `Z` negated;
`marker_heading_degrees`, `h` to `180 - h`). `classic_member_placement`
then turned the **archive's** slot by the **converted** heading. Mirrored
in `Z`, both builds' member is the slot with its `X` negated turned by the
converted heading (the mirror is a reflection and a half-turn), facing
`180 - s` of the slot's `s`; so every member with a slot `X` stood
mirrored across its group's facing, `2 |x|` from both builds' point, and
every member whose slot heading is not 90 or 270 faced otherwise.

## 2. The census, before and after

`mercs-assets` `corpus_mission_groups::the_formation_mirror_census` places
every non-anchor member of every scene, and the campaign's two wingmen of
each player's group, at a test marker at seven headings under each frame
and against both builds' arithmetic mirrored into the scene's frame:

| | Titanium's archive | the 1997 8-bit archive |
| --- | --- | --- |
| members | 151 | 151 |
| apart from both builds' point, the misread | **137 in 51 scenes** (108 by 170 m, 9 by 100, 6 by 240, 4 by 340, 2 by 600, 2 by 150; 8, 16, 24, 200, 680 and 1,200 once each) | 137 in 51 scenes |
| facing otherwise, the misread | **142 in 49 scenes** | 142 in 49 |
| wingmen's seats apart / facing otherwise, the misread | 211 / 214 of 214 | 6 / 8 of 8 |
| **corrected** | **0 and 0; 0 and 0 of the seats** | **0 and 0; 0 and 0** |

Against both builds on six scenes' own records (`mercs-app`
`formation_frame::a_handful_of_openings_against_both_builds_arithmetic`:
gra3, sig2, med1, bet1, mcc1, wol1, every member and both wingmen, the
runtime's own placement, each archive): **25 of 25** within 0.01 cm of the
16-bit build's float arithmetic and 0.5 cm of the 8-bit build's fixed
point (its sine taken exactly, not from its table), facing as both builds
face.

## 3. Decision: the slot goes into the scene's frame with its marker

In both presets a slot is taken into the scene's frame where its marker
is: `instantiate::slot_in_scene_frame` (its `X` negated, its heading `s`
to `180 - s`, under the same `SCENE_BASIS` test as the marker), applied by
the caller, `GroupAssembly::place` and `JoiningFormation::seat` (the
campaign's wingmen), under `GroupAssembly::formation_frame`
(`FormationFrame::Scene`, the default). **The recovered
`classic_member_placement` is not edited**: its arithmetic is both
builds' in either frame; what was wrong is which frame its slot was in,
and that is the conversion's question, answered where the marker's is.

What it moves (Titanium's archive): **137 members' starts in 51 scenes and
142 facings in 49**, and **every campaign wingman's seat** in the 104
scenes his lance flies (211 of 214 seats on another side, every one facing
otherwise). gra3's DL Flashman stands at (-213.0, -80.0) m, **inside
`TL1WREKA`, the wreck's other half**, facing east toward its open end,
where both builds put it (it stood 1,200 m east, outside both halves); its
Crab partner at (337.0, -80.0) m, still inside `TL1WREKB`. sig2's Hover
Truck in the player's group stands 200 m north of where it stood; sig2's two
scripted nukes' anchors ("Boom") and spa3's stand 170 m over, where their
nukes go off in both builds.

## 4. What the corrected starts meet

R11's and R12's censuses run again under both frames
(`spawn_beside::every_start_inside_a_building_is_found_and_moved_beside_it_under_enhanced`,
`start_inside::every_start_inside_geometry_is_found_and_moved_clear`,
`start_inside::every_start_inside_polygon_geometry`, the lever
`MERCS_R14_FRAME=before` in the tests): **11 starts in 9 scenes inside
geometry against 12**, every one placed clear by R11's and R12's rules and
inside nothing at any tick of 30 s. What moves:

- **bet4's SRM Carrier** no longer starts inside a building: its corrected
  seat is outside `S_1BUILI`, so R11's rule leaves it (it was moved 36.6 m
  out into the road).
- **out1's GB Man O War** starts 58.3 m inside `TLAMTNJA` against 13.6 m,
  and R12's rule puts it 92.0 m clear at (-694.4, 9.6, -431.0) m (11.0 m
  before).
- **out3's two GB Dashers** trade places: the one now at (-1685, -1915) m
  is the one inside `TLAMTNEA`, moved the same 56.0 m.
- Within the support's band (lifted on the first update, as both builds):
  sig3's Pirate Flashman at (48.1, -2061.8) m against (202.8, -2205.7),
  0.5 m under `TL1SIGCB`; gra3's Crab inside `TL1WREKB` at 337 m against
  437 m.
- **gra3's DL Flashman inside `TL1WREKA`: never moved, never lifted.**
  The runtime's test does not count it under a surface: every face the
  rays from it meet is met **from its front** (the roof 149.8 m up faces
  down, normal y -0.97; the inner hull 23.1 m south a slope facing it,
  0.63), so the lowest face over it does not face up and the support's
  band never arises. R12's hollow rule is not reached and needs nothing
  for the wreck: R12's second follow-up read the 0.63 slope as a reason
  it would be moved, without the facing that answers it first.
  `start_inside::gra3s_two_stand_and_walk_inside_the_wreck` (now the
  three) asserts it: idle 60 s it stands on the floor (0.0..0.0 m) and
  walks east out of the open end toward the Crab's half ((267.5, 0.0,
  -59.0) m, its orders); the player's Mech put at its spot walks 114 m
  east on the floor and turns there (0.0..0.0 m).

## 5. What it changes in play

- **mission_fight** (med1scn1): 5 of 5 pass; med1's two Unknown Mechs
  trade sides; 140 critical hits against 161 under the control.
- **The soak** (lut4scn1): `0xd6e4b94567691382` to
  **`0x59a0704d2ca632d2`**: seven of lut4's twelve start elsewhere, each
  facing half a turn from before (the Mad Cat's two Lokis and the
  Masakari's two Cauldron-Borns 240 m, the Ryoken's Vulture 240 m, two
  Elementals 170 and 340 m); 145 AI shots against 165, 39 of the player's
  against 37, 30 rear impacts against 43, destroyed either way.
  `MERCS_SOAK_FORMATION_FRAME=before` prints the anchor before.
- **The endings G13 and G14 fixed** (`mission_holds`: spa3, bet3, mcc7,
  mcc4, dom1; `mcc1_ending`): all pass. **`objective_endings`'s sig4**
  relied on the AI's fight about Nav A destroying `sig4ens2` by tick
  59,207; with the Black Hawk 170 m from where the misread put it the
  fight runs otherwise and does not within its 150,000 ticks, so the
  script now destroys it at that tick, and the end the table holds
  follows at 111,418 under both frames.
- **Replays**: the 11 standard flights (70 of 70 checkpoints each) and all
  28 of the owner's stage 10 flights (12 with the remade ground's
  packages) replay as flown under version 63's decode.

## 6. Plumbing

`RULE` version 64 (a placeholder), **one byte**: `Rules::formation_frame`
(`FormationFrame::{Unconverted, Scene}`, **Scene in both columns**), so no
preset differs by it and a career saved before keeps its preset; a
recording made before decodes Unconverted and replays as flown. The lever
is `MERCS_FORMATION_FRAME=before` (or `unconverted`, `off`); `scene` (or
`authored`, `on`). The places version 64 touches: `mercs-campaign`
`ruleset.rs` (the enum, the field, both columns, a test) and `save.rs`
(the import, `RULESET_VERSION` and its doc, `write_ruleset`'s byte last,
`decode_ruleset`'s `version < 64`, `read_ruleset_as_stored`'s default,
read and both `Rules` builds, `appended_since`'s `64 => 1`, the legacy
pop's first pop, the 35 rest-as-recorded restores after each craft
course, the two as-flown closures, the footing's `64.. => 30`,
`63 => 29`, R13's version test's offsets `- appended_since(63)`, the
version's own test cutting to 63, `FIXTURE_FINGERPRINT`
`0x7ac9_4b5f_df4f_098a`); `mercs-shell` `ruleset.rs` (`Overrides`); the
client's `campaign.rs` (`FlightRules`, `FORMATION_FRAME_LEVER` and its
words, `flight_rules_over`, the stacked fallback's frame, 38 strip
counts and mesa offsets +1, a test), `preset_restart.rs`,
`standard_run.rs` (two literals), `main.rs` (the group assembly's frame
and the `formation frame:` line) and `combat_tests.rs` (the lance test's
expectation); `mercs-sim` `formation.rs` (`FormationFrame`);
`mercs-assets` `instantiate.rs` (`slot_in_scene_frame`) and `groups.rs`
(`GroupAssembly::formation_frame`, `JoiningFormation::formation_frame`).

## Consequences

- The default moves every suite that assembles a formation: the soak's
  anchor, the census and the endings above; tests that fly a scene take
  `MERCS_R14_FRAME=before` (or the soak's `MERCS_SOAK_FORMATION_FRAME`)
  as their control.
- The wingmen face as both builds face them: with a slot heading of 0 and
  a marker heading of 180 (gra3) they now face the way the player does.
- A tool that places a group itself (`render_groups`, the client's
  `combat_tests`) takes the slot through `slot_in_scene_frame` or reads
  the archive's frame on purpose.

## Verification

The census (both archives), the openings test (both archives), the start
censuses under both frames, the gra3 wreck test, mission_fight, the soak
and its control, `objective_endings` under both frames, `mission_holds`,
`mcc1_ending`, the 11 standard replays and the owner's 28 stage 10
flights; the plans of five openings from above (gra3, med1, bet1, mcc1,
wol1: every actor and both wingmen before and after) on the share,
`imports/remake/world/r14/`.
