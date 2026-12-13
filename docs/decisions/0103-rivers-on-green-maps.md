# ADR 0103: Rivers and lakes on green maps, cut into the relief (recipe 7)

- Status: **Built for the pilot, `bet1scn1`**, 2026-10-25, item 11 of
  the remaining tasks; unflown. The channel, its
  valley and its lakes are a relief recipe (7), so in the simulation; the
  water, the riverbed's material and the dressing kept off them are drawn
  only. **The water cools a Mech** and **a hot veteran or elite AI walks to
  it** (section 4, 2026-10-26), in the simulation with no `RULE` version;
  the heat bar's cue, the spray and the splash are drawn and heard only.
  **Twelve more green maps** take a river (2026-10-26, "The other green
  maps" below, from the owner's course sheet), eight of them lakes; six
  take none.
- The owner's decisions (design review notes, "2026-10-25, night:
  item 11's first questions" and what follows it): his Q56 of wave 4
  ("we might go so far as to add rivers on some of the greener maps as
  well ... It's our playground now") and T10 of the terrain round
  ("after"); then this session:
  - **What a river is**: "Channel + water, and lakes".
  - **Whether water affects play**: "Cools the Mech"; then (2026-10-26)
    "Up to +60%, by depth"; the AI: "Seek it when hot ... only ... AI mechs
    with veteran or elite AI values. Regular or lower skip this
    behaviour."; the player: "Heat bar cue + splashes".
  - **Where**: "Through the play area", never through a structure, spawn,
    nav marker or objective clearing.
  - **Which maps**: "One pilot, then a sheet": `bet1scn1` first.
  - From the design sheets: **course A**, **a valley** rather than a gorge,
    **about 20 m wide**; the water **reflecting the sky**; **a riverbed
    material** of its own; **the width varied** a little, smoothed; **lakes
    1, 2 and 3**, each **120 m in radius and 4 m deep**.
- Departs from the original, which has no water: Enhanced only, as the
  relief is (Classic draws the flat floor).

## Context

The relief (ADR 0048, recipe 6) is noise with no drainage: its troughs are
short winding lines, and its broad forms sink to pits and rise to ridges
tens of metres apart. No line across it holds water without the ground
being shaped for it. And the relief is a rule in the simulation: a Mech
stands on it and the AI steers over it, so any channel is a simulation
change, where water drawn over the ground is not.

## Decision

### 1. A course is data, chosen from candidates

`mercs-tool river-preview <prj> <scene> <dir>` routes candidate courses
over recipe 6's ground on a 10 m grid (Dijkstra): never within recipe 5's
clearances plus 20 m of what a mission placed, fording roads and vehicle
routes at a cost, cheap on low ground and dear on steep, kept from crowding
what is placed, wandering by a seeded noise in the cost; each through the
play area's best free low point, from one side of the play area's square to
another, then (`--extend`) carried on to the floor's 6 km. The owner picks
one from the sheet; its control points (the grid's cells every third,
simplified to within 5 m) are committed in `mercs_terrain::rivers::COURSES`.
`bet1scn1`'s is course A: 117 points, 16.5 km.

### 2. Recipe 7: the channel and its valley

`Recipe::V7` is recipe 6 to the bit with `RiverField` applied on top
(`mercs_terrain::rivers`; `Relief::height_parts` cuts it, so the
simulation's tiles and the drawn ground take it alike). On a scene with no
course it is recipe 6 everywhere.

- **The course** is the control points rounded by Chaikin's corner cutting
  (four rounds) and walked every 20 m.
- **The level** falls along it and never rises: recipe 6's ground at each
  step, from the end whose tenth stands higher, fitted by the closest
  non-increasing profile in least squares (pool adjacent violators), then
  averaged 100 m either way. A running minimum (the first try) held the
  whole play area at the lowest pit upstream, 50 m down; a fill-and-spill
  walk was captured by pits too. On `bet1scn1` the fit holds the water
  between -12.6 m and -0.7 m over 16.5 km, and at -0.7 m through the play
  area, whose held-flat ground is at 0.
- **Across it**, `d` from the course, `w` the bed's half width:
  `W - D + (D + F)(d/w)^2` over the bed (`D` 2 m at the average width,
  scaled with it, `F` 0.3 m), so the bank at its edge is 24.7°; past it the
  ground eases from `W + F` to recipe 6's by a smoothstep over the valley's
  width `V`, wide enough that its sides rise no faster than 20° over the
  height they take up (at the course and at the point itself, the higher),
  60 m to 300 m, averaged 300 m along.
- **The bed's width** varies ±25% along the course (two octaves of seeded
  value noise, 150 m and 60 m, averaged 40 m either way): 15 m to 25 m.
- **Blended across the course**: the level, the valley and the width are
  each a weighted blend over every segment nearly as near as the nearest
  (within 10 m plus half the distance), so nothing jumps inside a bend (the
  nearest segment alone made a 7 m step beside the pit).
- **Held off the clearings**: the change is multiplied by a ramp from 0 on
  every clearing to 1 over 100 m past it.
- **Lakes** (`LAKES`): a centre on the course and a radius; the shore
  varied ±15% round it (noise over 120 m read on the shore); the level the
  river's there, and the river's held to it across the lake's span; the bed
  shelving to 4 m over 30 m; **a lip** 0.3 m over the water for 6 m past
  the shore, however low the ground beyond, then the banks easing out as
  the valley's sides do. Round a lake the ground takes the lake's shape;
  within the river's bed, the lower of the two, so the river runs in and
  out through a gap in the lip (its level held to the lake's through the
  lake and its lip). The first build took the lower everywhere, and where
  the ground round the big lake lay below the water the lip went with it:
  the owner saw the ground under the water's edge (`v4-lakes`); the test
  `a_lake_holds_the_river_level_and_is_deep_in_the_middle` now walks the
  lip over ground 50 m low, and fails under the old rule.

Bit-identical on every machine, as the rest of the crate: `+ - * /` and
`sqrt` in `f64`, a fixed order.

**Recordings** pin their recipe, so every recorded flight replays over its
own ground; a client before this one refuses a recording of recipe 7. The
launcher's `-ReliefRecipe` takes 7 and defaults to it; `-ReliefRecipe 6`
is the ground before.

### 3. The water, the riverbed and the dressing (drawn only)

- **The water** (`crate::river_water`, `hardware/water.rs`, `water.wgsl`):
  a flat sheet at the level, five corners across the course every 20 m and
  a disc of 72 spokes for each lake, built once a mission in `f64` with
  each corner's depth over the ground, handed to the device about the eye
  each view (within 3 km), a lake's disc reaching 2% past its shore so it
  ends under the lip, after the world's shadows and under the plumes,
  tested against the world's depth and not written to it, so the banks hide
  its edges. It reflects the sky's own zenith and horizon (the modern sky's
  terms, else the mission's fill and fog) by Fresnel's law, glints in the
  sun, darkens with depth and clears to nothing at the shore, and its
  ripples (two octaves of value noise on an integer hash) ride downstream at
  0.8 m/s, a lake's drifting at a sixth of that. `MERCS_WATER=off` leaves it
  undrawn.
- **The riverbed** (`terrain_ground.wgsl`): the slope's stone lying flat,
  wet, silted and smoother, across the bed and fading 4 m up its banks and
  a lake's shore; where the floor has no material, its image darkened and
  silted. Its share rides in the terrain vertex's slope record: `[dh/dx,
  dh/dz, cliffs, bed]`, the cliffs' two slopes now two half floats in one
  word (`terrain_tiles::pack_halves`), read by the shader as integers, since
  a packed word can be a subnormal float a load may flush.
- **The dressing** places no prop whose footprint reaches the bed, a lake
  or their wet banks (3,409 on `bet1scn1` for the river, 6,870 with its
  lakes).

### 4. The water cools, the best AI pilots seek it, and the player sees and hears it

- **Cooling** (`mercs_sim::water_cooling`): a Mech's dissipation rises by
  `0.6 × min(depth / 2 m, 1)`, `depth` the water over its feet as it starts
  the step (none in the air), stacked with shutdown's doubling. Above the
  recovery: the runtime's one step for every actor (`integrate`) sets the
  Mech's `water_cooling` share from the relief's water
  (`ReliefSource::water`, none on any source without it), and the Mech's
  step puts it in as a negative heat input before the recovered
  `heat::update`, which is untouched.
- **The AI** (`mercs_sim::water_seeking`): an AI Mech of skill 1 or 2
  (elite, veteran) starts seeking at the caution band's 65 and keeps on
  until it is under the warning band's 40; it walks to the nearest water
  within 300 m (`ReliefSource::water_near`: the course's steps and the
  lakes' centres), at half throttle within 20 m, and stands once its feet
  are 1.5 m in. A target it is turning on or attacking within 300 m presses
  it, and it fights instead, wherever it is. Legs only, over the tick's
  integration after the wreck clearance (ADR 0036), which keeps the right
  of way; its input, state and targets are its own. Regular and lower never
  seek, but they cool when they cross water. A held Mech, shut down until
  woken, cannot walk and cools where it stands.
- **No `RULE` version**: there is water only on ground recipe 7 cuts, under
  ground detail, on a scene with a course; Classic has none, and every
  recording pins its recipe. A change to these numbers is a new recipe.
- **The player** (drawn and heard only): a blue rule up the heat bar's left
  side and *COOLING* over it, where no warning stands, while the Mech's
  water share is above nothing (`HudState::water_cooling`; the heat's trend
  takes the share); spray thrown up round the feet of any Mech wading 30 cm
  or more at 3 km/h or more (a plume of the new `PlumeKind::Spray`: short
  arcs of white water, higher the faster it wades); and a splash on each
  footstep in the water (`assets/sounds/wade.wav`, a placeholder until the
  owner supplies his); then the owner's own `water_splash.ogg`: whole on a
  Mech's first footstep into the water, and on each wading step after, 1.2
  s of it at 55%, starting 0 to 0.2 s in by the depth (all of it at 2 m),
  faded over 0.4 s, its tempo by the Mech's speed and its pitch ±8% a
  step (`assets/sounds/README.md`, *The wading splash*).
- **Splashes** (the owner's next answers, the same day): a shot landing in
  the water (`runtime.step_impacts`, at or under the surface) throws a
  column of white water sized by its weapon (`wading::shot_splash`: the
  machine gun's 2.5 m, the lasers' and the flamer's 3 to 4 m, the
  autocannons', the PPCs' and the gauss rifles' 6.5 m, the missiles' 9 m,
  the torpedo's and the Arrow IV's 14 m), heard by his splash's first
  0.45 s pitched by its size; a jump's landing into the water and a Mech
  falling into it (a topple's crash, a wreck going down) throw a heavy
  splash heard whole; a Mech standing in the water stirs a low froth. A
  splash is a plume of the new `PlumeKind::Splash` thrown once, its tick in
  the plume's seed so the instance layout is unchanged; each droplet rides
  its share of a column thrown up that falls back, with froth spreading at
  its foot.

## The review

`--probe river-review <scene>` (named only; the launcher's `-ProbeName
river-review`) renders the river from views chosen along its own course
near the spawn: a Mech's eye on the bank, from above along the course,
across it, the widest valley, the nearest lake from either shore, and an
AI Mech set wading. `--probe river-cooling <scene>` flies section 4: the
player standing in the river against dry ground, a hot veteran sent from
200 m off on the stretch farthest from every actor, and a regular as the
control. The owner's stills are
on the share, `imports/remake/world/item11/` (`bet1-courses-1`, the
candidate courses; `v1-water`; `v2-full` with the remade textures, the
dressing and the shipped cache; `v3-width`; `lakes-1`, the candidate
lakes; `v4-lakes`; `v5-lip`, the big lake before and after the lip, and
from its far shore; `v6-wading`, an AI Mech wading, its spray;
`v7-splashes`, a row of splashes by weapon and a landing's).

## Evidence

- `river-preview --census` (every 4 m cell recipe 7 moves on `bet1scn1`,
  182,113 of them with the lakes): off the cliffs' risers the steepest
  triangle is 24.8°, the bed's own edge; 3.2% past 20°; what is past 30°
  (0.4%) is recipe 6's cliffs, which the valley eases where it reaches them.
  The deepest cut 32 m, the highest fill 54 m (across the pit at the play
  area's west edge).
- `rivers::tests`: the level never rises; the bed and the banks where the
  rule puts them, and recipe 6's ground to the bit past the banks; a 4 m
  sweep over a made-up course and lake stays under 30°; a lake holds the
  river's level and is 4 m deep in its middle.
- With the river (`bb982c0e`): fmt, clippy, the terrain, app, render, tool
  and client tests; the 11 standard replays match; the soak stays
  `0x59a0704d2ca632d2`.

- `--probe river-cooling bet1scn1`: the player in 1.99 m of water sheds
  24.25 heat in 5 s against 15.19 on dry ground, x1.597 (the share 0.597);
  a veteran from 75 heat 200 m off walks in within 15 s (the water's share
  0.49 on arrival) and lets go at 40; a regular never wades. The first
  runs found the probe's own faults (a placement taken from 10 km up, a
  veteran sent into a lancemate's fight and one still held shut down), each
  read from the log before anything changed.
- `water_cooling`'s and `water_seeking`'s tests, and the Mech's: at 2 m of
  water, shut down or not, exactly 60% more shed; with no share the update
  is the recovered one to the bit.
- **The plumes' shader is now parsed and validated in the tests**, with no
  device (`plumes::tests`, `water::tests`): the spray's first build named a
  value `from`, a WGSL reserved word, the device refused the plumes'
  pipeline, and every plume, item 9's too, went undrawn with only a line
  on the log.

## The other green maps (2026-10-26)

- **The course sheet**: `river-preview` on the 18 other grassland maps of
  `mercs_dressing::biome::SCENES`, four candidates each (an Artifact,
  "Green Maps River Courses"; `imports/remake/world/item11/sheet-1/` and
  `sheet-2/` on the share). The first had 12 of 72 candidates faulty (nine
  ran back along themselves from the waypoint, three repeated another,
  wol2's all went round its play area); the owner had them fixed first
  (`c61c7aa0`: a course's second half shut out of a 40 m band round its
  first, cells near an earlier candidate three times as dear, the waypoint
  sought in the middle 60% of the play box first), and `--extend` no longer
  lets both ends leave by one way (`4939dca0`; wol4 and wol5 had closed
  into a loop). bet1scn1's committed course reproduces point for point.
- **His picks** (design review notes, "2026-10-26: item 11's course sheet"):
  bet2 B, bet3 B, bet4 D, bet5 A, dou1 C, out1 B, out3 D, rev1 C, sur1 A,
  wol4 A, wol5 D, wou1 D, carried on to 6 km either way; none on out2,
  out4, rog1, wol1, wol2 or wol3. Lakes from `--lakes`: bet2's 8, bet4's 5,
  bet5's 3, dou1's 4, out1's 1 and 4, out3's 3 and 7, sur1's 5, wol4's 1.
- **A lake beside a clearing stood a step.** A lake's shape is built over
  the river's height, but on a clearing's guard ramp it was blended back to
  the uncut ground, so where its banks ended inside the river's valley the
  ground jumped (out3's lake 7: the river's 5.4 m and the lake's 5.4 m gave
  8.1 m, a 3 m step at 50°; dou1 39°, out1 44°). It now blends back to the
  river's height, which its own guard already holds to the ground; the
  same at no guard and at full guard. `rivers::tests::
  a_lake_beside_a_clearing_has_no_step` fails without it.
- **Evidence**: `--census` off the cliffs' risers, within the play area's
  reach, 25.1° to 29.7° (bet1 24.8° unchanged); wol4's 41° and wol5's 59°
  lie 5 to 6 km out, past where the drawn ground holds the channel.
  `--probe river-review` on all 12 (an Artifact, "Green Maps Rivers
  Review"; `imports/remake/world/item11/review-sheet/`): every view
  written, the water's length and lakes as committed; sur1's ground, from
  the remade sheets' map, cuts and draws as the others.

## Recipe 10: the broads (2026-11-25; built, and the recipe a flight takes)

The owner (the water lane's brief, 2026-11-25): "The paths on each map are
fine as they are; broaden them at some points ... No major change to the
world generation." A bed 15 to 25 m wide everywhere, smoothly, was the
blandness he saw.

- **Shown before it was built.** `mercs-tool river-preview --widths` measures
  the committed river (each 20 m step's point, level, half width, valley and
  guard, how wide a bed keeps the guard at one on both banks, the ground
  across; three rasters), and the water lane's `plan.py` drew each of the
  thirteen scenes in plan, as it is over the proposal, with the width along
  the course under it and each broad close up
  (`imports/remake/world/water/plans/widths-1/` on the share). His answers:
  "It looks about right to me", "Keep the depth", "Happy with your
  selection".
- **The rule** (`rivers.rs`, `BROADS`, `swell`, `RiverField::broadened`): at
  a broad the bed's half width is the river's own times `1 + gain × B`, `B`
  one across the middle `flat` share of the broad's length and a smoothstep
  down to nothing at its ends. The course, the level, the valley's width and
  the lakes are the river's as they were. The water at a broad's middle is
  as deep as the river's own width there makes it (1.5 to 2.5 m), so a broad
  is a pool a Mech cools in and its banks shelve more gently; a bed that
  deepened with its width would have stood 3 to 7 m deep.
- **The broads are data**, as the courses and the lakes are: 166 on the
  thirteen scenes (10 to 16 each), a centre on the course, half a length
  (120 to 320 m), a gain (0.8 to 2.0: a bed 31 to 70 m wide) and a flat
  share each. They were chosen by a rule, not by hand: the course cut into
  windows of 1.33 km (half that within 500 m of the play area's box), and in
  each the candidate with the lowest banks beyond the widened bed and the
  most level water, near a length and a gain drawn by the window's seed; a
  candidate only where the guard is one on both banks of the widened bed
  with 10 m to spare (so a broad never meets a clearing's ramp, nothing a
  mission placed moves, and no water is drawn where the simulation has
  none), clear of the lakes and of the course's ends. `out1scn1` and
  `bet4scn1` take one by the play area: their clearings hem the river in.
- **Recipes 7 to 9 keep their river to the bit.** `RiverField::new` builds
  it as before; `rivers::tests::recipes_7_to_9_keep_their_rivers_to_the_bit`
  pins each scene's field by a fingerprint taken before recipe 10 was
  written (`29e6b1dc`). A recording pins its recipe, so a flight recorded
  under 7, 8 or 9 replays over the river it flew. `Recipe::V10` was built
  as `NEWEST` with `CURRENT` still 9 and shown to him built (bet1's broad 5
  from the water review's cameras under 9 and under 10, a walk across and a
  walk down its middle; every scene's built river in plan,
  `imports/remake/world/water/show5/` and `plans/recipe10-built/`). **His
  yes (2026-11-25): recipe 10 is `CURRENT`**; `MERCS_RELIEF_RECIPE=9` flies
  the river before the broads.
- **What it changes, for flights under it only**: where a Mech stands and
  the AI walks at a broad, where it cools (a broad is as deep as the river,
  so the cooling's share is the river's across more ground), where the props
  stand along its banks (`RiverField::reaches` follows the width, and so do
  the placements' digests), and the water's mesh (`river_water.rs` reads the
  field's widths).
- **Evidence**: the river as built against the plan it was built from, on
  all thirteen scenes: 1.8 mm at most (the measurements are rounded to a
  millimetre), no step narrower than recipe 9's, the course, level, valley
  and guard the same (`built_vs_plan.py`). `mercs-terrain`'s tests: recipe 10
  opens the bed at its broads and nowhere else, each middle as deep as the
  river's and water past the river's own bed; a broad three times the bed
  keeps the 4 m triangles within a degree of the river without it; recipe
  10 is recipe 9 to the bit on a scene with no river and away from one.
  Recipe 9 on the real scenes: `river-preview --widths --recipe 9` by the
  tool with recipe 10 against the tool before it, every step's numbers
  equal and the shaded ground, the water and the guard the same to the
  pixel on all thirteen. The standard run recorded under recipe 9 on
  `bet1scn1` and `out1scn1` by the client before recipe 10 replays under
  the client with it, every checkpoint matched (those flights meet no
  broad: they match under 10 as well).

## Recipe 11: the rivers mended (2026-11-25; built, and the recipe a flight takes)

The owner flew checklist 32 (build 32, recipe 10) on dou1scn1 and out1scn1:
"a strange kink in the stream just after the lake nearby the player's spawn
location and the stream on the far side of the lake also ends abruptly ...
and then resumes on the other side of the terrain lifted section, that needs
to be fixed. Likely a problem in other maps too", and "several positions
where the river just terminates and then continues a little beyond the
termination point ... strange sudden directional changes near lakes".

- **None of it was recipe 10's.** Measured on all thirteen scenes from
  `river-preview --widths` (the fixes-33 lane's `gap_census.py`,
  `turn_census.py`), the same under recipe 9: **16 gaps** (dou1 2, out1 6,
  out3 6, bet3 1, wou1 1; 3.7 km of course with no water), every one where
  the course passes within 100 m of a clearing, whose ramp (`GUARD`) eased
  the cut to nothing so the bed rose out of the water; **24 turns tighter
  than a 60 m radius** on 11 courses (dou1's 81 degrees in 40 m past its
  lake; wol4's course doubling back on itself twice, its legs 7 m and 47 m
  apart); and the water missing over a bed cut to full depth where the guard
  stood at 0.999 (`RiverField::water` draws only where it is one).
- **His choices** (asked with the measurements): "Short ramp + nudge",
  "Round to 80 m radius", "Cut both spurs" (wol4's), and of the elbows that
  move most (dou1's 133-degree bend, bet3's 132-degree one), round them all.
- **The rule** (`rivers.rs`, `RiverField::mended`): the course walked as
  before, then **eased** (`ease_turns`: every step whose circle with its
  neighbours is tighter than `TURN_RADIUS`, 80 m, moved with them halfway to
  its neighbours' middle, re-walked at 20 m, until none is; a spur that
  doubles back closer than 160 m shrinks from its tip until it is cut at its
  base), then **nudged** (`nudge_clear`: a step whose guard is under one
  within `NUDGE_REACH`, 15 m, either side is pushed 2 m a round toward the
  side that falls short less, the pushes eased over 100 m, the course
  re-walked and re-eased, at most 40 rounds). The river is **held off the
  clearings over `GUARD_SHORT`, 25 m**, not 100. A broad whose centre the
  eased course has left by more than 150 m (wol4's on the spurs) is not
  built. The level, the valley, the width's noise and the lakes are worked
  out as before over the mended course, and the lakes stand where they were
  (dou1's centre 21 m from the new course, its radius 60 m; wol4's 41 m, 120
  m).
- **What it gives** (`river-preview --widths --recipe 11`): **no gap** on
  any of the thirteen, **no turn under 80 m**, no step whose water a ramp
  narrows (33 under recipe 10). The course moves 5 to 35 m on most scenes;
  dou1 60 m at most (42 m in its play area), wol4 82 m and 4.1 km shorter.
  The plans, recipe 10 against 11: `imports/remake/world/rivers-33/plans/`
  on the share; stills from the same cameras: `rivers-33/review/`.
- **Recipes 7 to 10 keep their river to the bit**: `RiverField::new` and
  `broadened` build it as before (the pins of 7 to 9; recipe 10's measured
  by this build the same as the water lane's, step for step, and pinned now
  beside recipe 11's: `recipes_10_and_11_keep_their_rivers_to_the_bit`).
  `Recipe::V11` was built as `NEWEST` with `CURRENT` still 10 (`c4155abf`)
  and shown to him built: the plans of all thirteen, recipe 10 against 11,
  and stills of dou1, out1, out3, bet3, wol4 and bet2 at the places he
  flew and the places that moved most, recipe 10 as flown beside recipe 11
  from the same cameras (the water review's `views` act). **His yes
  (2026-11-25, "Make it the default"): recipe 11 is `CURRENT`**;
  `MERCS_RELIEF_RECIPE=10` flies the rivers before, and the review launcher
  and the GTX 960's census take 11.
- **Tests**: recipe 11 eases every turn to 80 m and keeps the course's ends;
  wol4's spurs cut and their broads not built; the nudge clears a bed of a
  marker's ramp and leaves a course no ramp reaches unchanged; recipe 11 is
  recipe 10's ground to the bit on scenes with no river and away from
  either river.

## Not built

- **Far away**: the drawn ground's coarser levels past about 1 km lose the
  20 m channel, so the water is drawn within 3 km only.
- **The radar's map** does not show the water.
