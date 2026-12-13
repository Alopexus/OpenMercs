# ADR 0173: bet3 and bet5 detailed, and the city packages shipped

- Status: **Built**, 2026-11-06, unflown. **Amended** 2026-11-08 (round
  twelve): the roof tiers drawn whenever they are solid, whatever the
  World dressing switch says (built and measured, unflown). Enhanced only: Classic draws no
  dressing, so none of the remade city. No `RULE`: the tiers' layout
  version (`TIER_VERSION` 3) carries the change, as layout 2 did
  ([ADR 0108](0108-enhanced-raises-solid-tiers-on-city-roofs.md)).
- Step 1 of [CITY_DETAILING_CENSUS.md](../CITY_DETAILING_CENSUS.md)'s
  order and its decision 2, which the owner agreed on 2026-11-06.

## Context

bet3scn1 and bet5scn1 stand on bet2's own city (`bet2are1`, `bet2are4`):
the same slab, buildings and roofs, 114 towers. The census counted what
the detailing's placers would stand on them unchanged: bet3 9,279 street
props, 315 tiers, 5,393 roof props; bet5 9,425, 301, 5,536; bet2 8,955,
323, 5,539. Two hard-coded lists chose the detailed maps
(`mercs-client`'s `dressing::urban::SCENES` for the street and roof
props, `mercs_app::roof_tiers::SCENES` for the solid tiers), and the
street and roof props reached only the owner's `Fly-City.ps1` flights,
through `MERCS_DRESSING_URBAN` and `MERCS_DRESSING_ROOFS` pointing at the
share. A packaged client showed none.

The census's finding 1: a flight records its tiers' layout in its header
(`Header::roof_tiers`, written only when tiers were raised), but
`roof_tiers::layout` checked the scene list without the version. An
Enhanced recording of bet3 made before this change names no layout (it
raised none); with bet3 listed, its replay would have raised tiers that
the flight never had: solid boxes on the roofs, a different simulation.

## Decision

1. **The packages ship.** `assets/remake/city-props` (the street props,
   `package_props.py`'s package of 2026-10-28, the share's
   `imports/remake/world/city1/props-20261028`: 86 files, 9,858,675 bytes)
   and `assets/remake/city-roofs` (the roof props, `roofs-20261028`: 44
   files, 4,763,365 bytes), copied byte for byte (every file's SHA-256
   compared with the share's). They sit beside `city-tiers` among the
   remade packages, so `tools/package-client.ps1` carries them in
   `remake/` with no change but its header, and the client finds them by
   `crate::remake::root` as it finds the tiers'.
2. **On by default under Enhanced.** `urban::package_folder`: the lever
   unset (or empty), the shipped package; `off`, `0`, `none`, `no` or
   `false`, none; anything else, that folder (the owner's `Fly-City.ps1`
   keeps working). The roof props the same, by `MERCS_DRESSING_ROOFS`,
   read only beside the street props. Classic draws none: the dressing's
   `prepare` returns before any layer under the Classic presentation.
   They are a layer of the world dressing, so they follow its own switch
   (`MERCS_DRESSING`, or Graphics, Detail, World dressing), which every
   launcher flight sets on and which a fresh settings file leaves off
   (`graphics_settings`, "off until the owner has flown it"). That
   default is not changed here (a question for the owner).
3. **bet3 and bet5 listed** in `urban::SCENES` and in
   `roof_tiers::SCENES`.
4. **`TIER_VERSION` 3** (`mercs_terrain::roofs`): the scenes whose roofs
   take tiers are the layout's (`roof_tiers::scenes(version)`: 1 and 2 the
   first three, 3 the five), so a recording replays with the scenes its
   layout raised tiers on. Layout 3 moves no tier of layout 2's
   (`roofs::draws_of(3)` is 2, the same draws and the same size), so bet1,
   bet2 and bet4 keep the tiers the owner flew. `tier_scale(3)` is 2.

## Consequences

- An Enhanced flight of bet3 or bet5 made before this replays bare, as it
  was flown; one made now records layout 3 and replays with its tiers
  (`mercs-session`'s `an_older_enhanced_recording_of_bet3_replays_with_no_tiers`,
  through the replay's own assembly). bet1, bet2 and bet4's recordings at
  layout 2 replay unchanged, and a new flight of them at 3 raises the same
  tiers.
- The repository grows by 14.6 MB of binary maps and models
  (`assets/remake/** -text`).
- A net game on bet3 or bet5 under Enhanced takes the tiers on server and
  client alike (the shared assembly); a server and a client of different
  builds would disagree there, as they would on any rule.
- The fleet launcher's Classic case lays Classic's presentation over the
  career's Enhanced rules (the log: "the flight is Custom"), so on bet3
  and bet5 there, as on bet1, bet2 and bet4 before, the tiers stand solid
  and undrawn ("roof tiers: solid but undrawn"). A Classic career (Bare in
  Classic's rules column) raises none. Unchanged here; the owner's to
  weigh. **Closed in the launcher in round eleven** (lane classic-roofs,
  the owner: "it's blocking mechs on rooftops in classic"): the Classic
  block sets every rules column Classic's differs in, the roofs bare
  first, so `-Case C` raises none and its log names the flight Classic;
  `preset_restart`'s `the_launcher_s_classic_block_flies_classic_s_rules`
  holds it. The game's own paths to tiers solid and undrawn (the World
  dressing off, its default; the CPU world; a Classic presentation over
  Enhanced's rules) are a question in the fleet's notes. **Answered in
  round twelve** (the owner's "Yes"): see *Amended, round twelve* below.

## Amended, round twelve (2026-11-08): the tiers drawn whenever they are solid

The owner answered round eleven's question 1 "Yes": draw the roofs'
raised tiers whenever the simulation has them solid, whatever the World
dressing switch and its density say, on the GPU world under Enhanced's
look. Before this the tiers (RULE 82) were raised by the rules alone
(`assembly::install_roof_tiers`) and drawn by the dressing alone, so a
fresh install's Enhanced career (World dressing off,
`graphics_settings::Graphics::default`) flew bet1 to bet5 with about 300
solid, invisible tiers a map.

1. **The World dressing off** (its default; `MERCS_DRESSING=off`; or a
   map the scatter skips): `dressing::prepare` builds **the tiers alone**
   (`State::Tiers`): the tier package's library (`append_tiers`, the same
   read `build` makes after the street's, its materials numbered from the
   first) and its copies (`stand_tier_copies`, `build`'s own, by the scene's
   seed, so the same tint and the same cells, drawn as far as the
   buildings, hidden by their own buildings), and the splinter's mesh last
   to keep the set's shape. No scatter, no street or roof props, no masks
   made, no library from the per-user cache, no sounds; nothing in it
   breaks, so the step hands it no bodies and no shots
   (`Dressing::breaks`). It is read before the flight's first frame (2.8 MB
   of maps and models) and put on the device by `settle_load`.
2. **A flight's first seconds** with the dressing on: a flight that starts
   bare (no `MERCS_DRESSING_WAIT`, the game's own case) reads the same
   tiers alone before the first frame, and the thread's whole dressing,
   tiers among it, takes their place when it is made (its own key on the
   device, the budget's fit made afresh; the breaking, the lamps and the
   masts read only the whole). If the thread makes nothing the tiers stay
   drawn. A flight that waits draws them in the whole, as before.
3. **A net game**: the client builds its flight through `build_mission`
   with the server's rules, so each GPU client draws the tiers the server's
   rules raised, whatever its own switch.
4. **Left solid and undrawn, and said** (the recommendation the owner
   took): Classic's look over Enhanced's rules (`roof tiers: solid but
   undrawn: ... Classic's look draws the original's world`), the CPU stage
   (`... the CPU stage draws none`, said once when the device adopts), a
   build without the tier package (`... no tier package (<folder>:
   <error>)`), the device refusing them, and the resident world's remade
   sheets falling back under the whole dressing. The Graphics page's
   Display and Detail notes say the tiers are not dressing and that CPU
   and the software renderer leave them unseen; the Presentation page says
   so when Classic's look sits over rules that raise them.

Nothing in the simulation changed: the tiers were already solid in all
of these flights. No RULE, no protocol change, and the replays and the
soak do not move.

The fleet launcher (`tools/world-review/Launch-WorldReview.ps1`) warns as
before when a log says "roof tiers: solid but undrawn", now with the
client's reason; `-Dressing off`, its default, no longer does. It also
warns when an Enhanced GPU flight stands tiers solid and no line says they
were stood for drawing (`roof tiers: N stood` alone,
`dressing: N roof tiers stood` in the whole).

**Evidence** (round twelve, the release client at `9a36b20a`, bet1scn1
through the review launcher, the 3090 at 1920x1080; the lane's notes
`notes\tiers-drawn.md` hold the paths):

- **Self-tests**, each `selftest: ok`. The World dressing off (the
  launcher's default): "roof tiers: 331 stood in 0.06 s, drawn alone
  (World dressing off ...)", 32 views at a mean of 7 tiers and 813
  triangles (at most 15,182), and no launcher warning; its chase frame
  against the bare control (`MERCS_ROOF_TIERS=bare`, "0 solid") differs
  by 20,151 pixels, every one on the far roofs, where the tiers stand.
  The dressing on and waited for: "dressing: 331 roof tiers stood", as
  before. On and not waited for: "roof tiers: 331 stood ..., drawn from
  the first frame while the dressing is made", and the whole in their
  place by the first frame (placement digest `cb299557cbba5c2d`); with a
  fresh library cache the whole was still being made at the end, and the
  frames drew the tiers alone ("the first frame draws 0 of 331 tiers ...
  (alone until the dressing is made)", the same 813 triangles a view). A
  self-test composes its frames at its end, so the swap itself is a
  flight's to see. The CPU stage: "roof tiers: solid but undrawn: 331
  stand, and the CPU stage draws none ...", and the launcher warns with
  that reason. Classic's look over raised tiers: "... and Classic's look
  draws the original's world (a Custom flight; Gameplay's Classic raises
  none)", with both of the launcher's warnings.
- **A Mech on a tier**: `--probe tier-review bet1scn1` passed its five
  checks with the dressing off and on. The nearest larger tier (reach
  2,000) stands at (23790, 7200, 37524), 45,515 units from the start;
  after 362 ticks the Mech's feet are at 8,400, the tier's solid top, its
  drawn top 8,400, the roof 7,200. In `chase-drawn.png` the Mech stands
  on the drawn tier with its shadow on it; in the control
  (`chase-undrawn.png`, the dressing set aside: a flight before this
  change) it stands on air 1,200 units over the roof (467,671 pixels
  differ off, 524,458 on, where the roof props stand on the tier too).
- **The GPU's cost**, by its timers (`MERCS_SELFTEST_PROFILE_GPU=parts`,
  `MERCS_SHADOW_TIMERS=kinds`, 10 s, the tiers alone against bare, run
  in the order alone, bare, bare, alone). At the start (4 tiers and 533
  triangles a view, none in the shadow cascades): "world: props" 0.010
  against 0.006 ms, every other row within 0.002. In a street among the
  towers (`MERCS_PLACE_PLAYER=0`, 15 tiers and 1,861 triangles a view):
  "world: props" 0.015 against 0.005 and "world: shadow map, the props"
  0.046 and 0.045 against no row, so about 0.055 ms a frame (the frame
  span 1.506 against 1.453 ms, means of two). Not measured on the
  GTX 960.
- **Unmoved**: `lane-sp-check` at `9a36b20a`, 11 of 11 replays matched
  and the soak's fingerprint `0x59a0704d2ca632d2` unchanged (the step's
  bodies and shots skip the tiers alone); the archive's
  `the_city_props_are_where_they_were_shipped` and
  `the_placements_are_the_launch_bases` pass with their digests as
  pinned (the tier code was factored out of `build`, not changed); the
  client's tests 1,398 passed, 0 failed, 262 ignored.

## Evidence

- **The census's finding 2** (the tiers search the whole map's tall
  scenery): `city_census` now prints the tiers `roof_tiers::layout`
  raises on each listed scene and those off the slab's box (30 m round
  it). At layout 3: bet1 331, bet2 312, bet3 305, bet5 317, bet4 308, and
  **none off the slab** on any of them, so nothing beside the city on bet3
  or bet5 takes a tier and nothing needed keeping out. bet1, bet2 and
  bet4's counts are layout 2's (`1ca225e5`: 331, 312, 308).
- **Solid**: `mercs-app`'s `the_city_roofs_tiers_are_solid` over the five
  scenes: bet3 202 roofs, 73 bare for their support (worst 9.69 m below
  the drawn roof, bet2's husks; bet2 205 and 76), 305 tiers made solid,
  every one on the building under it; bet5 202, 73, 317.
- **The replay gate**: `an_older_enhanced_recording_of_bet3_replays_with_no_tiers`
  (through `replay::assemble`, the Enhanced ruleset): bet3 and bet5 flown
  now at layout 3 raise tiers; bet3 recorded with no layout replays at
  layout 1, bare; at 2, bare; at 3, tiers; bet5 with none, bare; bet2 at 2
  and with none keeps its tiers.
- **The props**: the client at `5740a1b7` with neither lever set (the
  launcher's flight environment less the two) on bet3: "the street props'
  package read ... (`assets\remake\city-props`), the roofs'
  (`...\city-roofs`)", 20,364 props by rule (15,191 street, 5,173 on the
  roofs), 305 tiers; bet5 20,591 (15,384 and 5,207), 317 tiers; bet2
  20,114 (14,843 and 5,271), 312 tiers. bet3 and bet5 carry 2-4% more
  street props than bet2 and no more than bet1 (the census's placer
  counts: bet1 9,398, bet2 8,955, bet3 9,279, bet5 9,425), so bet1's
  measured frame cost covers them; no new timing was taken.
  `MERCS_DRESSING_URBAN=off`: "no street props for bet3scn1".
- **Classic** (the launcher's Classic case on bet3): "the Classic
  presentation draws the original's world; none drawn"; the street bare.
- **Single player**: `lane-sp-check` at `5740a1b7`: 11 of 11 replays
  matched, soak fingerprint `0x59a0704d2ca632d2` unchanged.
