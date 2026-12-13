# ADR 0261: Lights on the remade Mechs: a `lights` block, drawn as the Atlas's eyes are, and the sheets he picks from

Status: built, unflown (2026-12-08, lane wr8-mechlights); **amended 2026-12-09 (lane wr9-lightfront)**: the
candidates' rule's front, a spot that lit its plate's far face, a glass spot inside its canopy, and the cost
(*The amendment of 2026-12-09*, at the end). **No chassis carries a light by default; nothing he flies
changes.** The picture only: no rule, no ruleset version, no shipped package touched. Extends
[0233](0233-the-remade-mechs-own-light-and-the-heat-shimmer.md) (the Mechs' own light, the Atlas's eyes).

## His words

The go-live plan's item 4 (2026-12-07), "Lights on some Mechs and vehicles": a `lights` block, each entry a part
name, a position, a colour, a size and a shape; drawn as the Atlas's eyes are, emissive with a bloom pickup, so
the cost is a few shader terms and no new light; a still tool that renders a chassis with numbered candidate
spots so he can pick by number. His standing answer of 2026-12-04: **remade Mechs only for now, placed by a
procedure worked out with him.** His glow plan: glowing eyes, hot metal, lights, an engine feature for all.
He has picked no chassis and no spot.

## What is built

**The block** (`crates/mercs-client/src/hardware/mech_lights.rs`, `block_of`), the same object a package's
`remake.json` would carry later:

```json
{"lights": [
  {"part": "AT1_HEAD", "at": [0, 1530, 140], "colour": [255, 170, 60], "size": 8,
   "shape": "disc", "state": "reactor", "number": 3},
  {"part": "AT1_LARM", "at": [310, 1100, 80], "shape": "bar", "along": [0, 1, 0], "length": 60}
]}
```

- `part`: the archive part's name (`AT1_HEAD`, `CP1_LARM`, `TW1LULEG`); a cockpit variant of that part
  (`<part>@cockpit`) carries it too. A name the chassis has not is said and left out.
- `at`: the place at rest, in the frame the client reads a package's parts in (`remake::Part::positions`:
  archive units, a hundredth of a metre, `y` up, the Mech facing `-z`; **not** `remake.json`'s `axes`, whose
  Mech faces `+z`: the first candidates' run had front and back swapped by that). The part's own pose carries
  it (the torso's twist, an arm, a leg). The still tool writes these numbers; nobody types them.
- `colour` (sRGB, `255,170,60` where left out), `size` (archive units: a disc's radius, a bar's half
  thickness; 10), `shape` (`disc`, or `bar` with `along` and `length`), `state` (`reactor`: while the reactor
  runs, dark while it is shut down by the heat or the pilot; or `always`: while the Mech lives), `number` (the
  still tool's; mirrored spots share one).

**Where it comes from this session**: `MERCS_MECH_LIGHTS=<file>`, a file `{"<chassis>": {"lights": [...]},
...}` keyed by the packages' folders (`atlas`, `timbrwlf`); a key starting `_` is a note. No shipped package
gains a field: the remake's gates hold every package to its bake byte for byte. `MERCS_MECH_LIGHTS=candidates`
is the still tool's (below).

**How it is drawn: as the Atlas's eyes are.** The remade shader is patched as it is made (`remade.rs`
`upload_remade`), on top of ADR 0233's patch (which gives `Draw` its glow row): the part's slot is handed to
the fragment (`Varyings::slot`, flat), and `mech_lights(slot, hull)` is added beside `mech_glow(...)` in the
frame's colour before the fog and in `fs_glow`, the glow-only fragment the bloom's glow draws. Each light is
one unrolled branch: its chassis's light set, its part's slots, its state, a disc's or a bar's distance in the
hull's frame (`in.hull`, the rest pose, so it stays on the part as it moves), a core with a soft edge and a
faint halo on the surface round it (`HALO` 0.12, falling by e over a radius), times `RADIANCE` 2.5 times its
linear colour. The draw says which set it is and its state in the glow row's last cell (`mech_lights::who`:
its set, negative while the reactor is down, 0 on a wreck), which ADR 0233 left at 0. Where the bloom feeds
its effects' glow, a Mech with lights is drawn again into the glow whole (as a hot one is). **A light lights
nothing**: no light in the picker, no surface but its own spot.

**Gone with its part, dark on a wreck.** A light is drawn on its part's triangles alone: a part shot off takes
its lights with it, and a wreck's word is 0.

**Unset is today's.** With `MERCS_MECH_LIGHTS` unset (or empty, or `off`) nothing is read: the shader's text is
what ADR 0233's levers make it (the lights' patch is not applied; ADR 0233's patch only where its own levers
ask, as before), `Client::mech_glow_on` and the glow pass are as before, and the glow row's last cell stays 0.
See *Evidence* for the frames.

## Why not a light

A real light would go through the point lights' picker: at most 32 lights a frame reach the world's and the
Mechs' shaders, the frame's weapon flashes, fires, explosions and the impact flash (ADR 0255) competing for
them; each is a box with no falloff (memory `point-light-is-a-box`), so a lamp on a knee would light every face
whose middle lies in its box, flat across a building's side, not a pool; every lit fragment of the world loops
over every picked light, and on the GTX 960 a light handed per fragment has cost whole milliseconds (memory
`a-struct-handed-per-light`, 14 ms for one struct by value); and six Mechs with three lamps each would take 18
of the 32 places before the fight's own. An emissive spot costs a few terms on the Mech's own fragments and
nothing anywhere else. A lamp that lights the ground before it (a searchlight) is the plan's item 5, not this.

## The still tool he picks from

`tools/remake/mech_lights_sheet.py` over the client's own frames: the shading review (`--probe shading-review`)
gains `MERCS_REVIEW_TURNAROUND=<views>` (the player's own Mech from `front`, `quarter-a` and `quarter-b`, 45
degrees either side of its front, `side`, `back`, at 1.6 times its height; `far<metres>` from that far, 8 m up,
a seat's height; `seat`, from its own seat) and `MERCS_REVIEW_LIGHT_PASSES=<passes>` (each view drawn again:
`flown`, `none`, `all`, and `bits`, five frames each lighting the spots whose number has that bit). A spot's
number on the sheet is read from the frames themselves (the `all` frame against `none` finds the spots the view
sees; the five bit frames spell each one's number), so a spot behind the Mech is never marked and no camera is
derived twice.

- `candidates`: the candidates' sheet, a row by day (gra1scn1) and one at dusk (mcc4scn1), five views, every
  candidate lit in cyan with its number; the legend lists each number's part and why the rule chose it.
- `pick <stdout.log> <chassis> <numbers> <r,g,b> <state> <file>`: a pick file from his numbers.
- `look`: the picked look's sheet from runs with the pick file.

## The rule that proposes candidates (`mech_lights::propose`)

From the part names and the mesh, never by hand a chassis:

1. **The glass** (the part whose name ends `WINSH`): its panes' middles, a pane each side where both sides
   hold a quarter of its area (one number), else its middle, each moved onto the middle of the glass's nearest
   triangle facing the front (amended: a curved canopy's middle is inside it). The eyes.
2. **Where lamps sit, by the part's name** past the chassis's three letters: `_HEAD` the body (the cockpit's
   housing, the chest, the back's exhausts), `_HIPS`, `_LARM`/`_RARM`, `LULEG` the thigh (its knee housing,
   low on it), `LLLEG` the shin (the knee high on it, the ankle low). The feet, the toes and the decal plates
   take none.
3. **Small flat patches**: a part's triangles joined across shared edges where their planes lie within 12
   degrees; a patch of a lamp's size for the Mech (150 to 9000 square units at a Mech 10 m high, scaled by the
   square of its height, and at least 8 units across), facing out (the front is the parts' frame's `-z`,
   amended: see below) the way the region's lamps face (the body front, back and sides; the hips
   front and back; the arms front and sides; the legs front), never up or down.
4. **Scored up where it is set into a housing** (the triangles across its edges stand in front of its plane,
   by a share of its size) **and where it is painted as a lamp** (its albedo's texels lighter than its part's,
   or colourful).
5. The best of each region, kept 9% of the Mech's height apart, to a quota (body 6, hips 2, arms 3, thigh 1,
   shin 2); **a spot whose mirror across `x` is also a patch** (on the other side's part, or on the middle
   part) **takes one number for both**; the arms are left free to differ. A patch three times as long as it
   is wide is a bar. Numbered from the top of the Mech down, at most 31.
6. (Amended.) **A spot that would light its plate's far face is left out**: where its light, at the point of
   any of its part's triangles turned more than 105 degrees from it nearest the spot, passes
   `BEHIND_LIMIT` (0.03 of its core's, the halo's at about two radii), it is not a candidate.
7. (Amended.) **A spot must be seen from the way it is said to face** (`seen_from`): a sight line from just
   off it along its facing (the front `-z`, the back `+z`, a side `x`), or 30 degrees to either side or above,
   must meet none of the Mech's own triangles at rest. A patch whose corners' normals are turned inward is
   said to face the other way, and this leaves it out; so is a spot deep in a claw or a housing.

Where it fails is in *Evidence*.

## Evidence

Runs in `<lane-scratch>\world-remake-8\mechlights\runs\`, sheets in
`<imports-share>\remake\world\world-remake-8\mechlights\`. Every run: his last launch's
environment (`fleet-e-iva3scn1-20261208-125132`) with the dressing off, the packages from this branch, a copy of
his graphics file, no flight recorded, both controller levers off.

- **Unset is today's, whole frames**: this build with `MERCS_MECH_LIGHTS` unset against the flown build
  `wr7-1-785c7d49`, gra1scn1, the Atlas and the Catapult, six frames each (the review's overview and two Mech's
  eye views, and fixed cameras before, beside and behind the spawn by `MERCS_REVIEW_VIEWS`): **byte-equal, 12 of
  12** (`runs\base-gra-*`, `runs\mine-gra-*`). The shader's text with no lights: the lights' patch is applied only
  where `mech_lights::on()`, and the test holds that the patch needs ADR 0233's text and changes nothing else
  (`a_block_is_read_placed_and_patched_and_unset_is_nothing`: the lever unset, `off` or empty reads no file; the
  patched text validates under naga, welded too).
- **The candidates' sheets** (`candidates-<chassis>.png`): the Atlas and the Catapult by day (gra1scn1) and at
  dusk (mcc4scn1), the other seven by day. Each spot's number is spelled by the five bit frames, so a number
  on a sheet is the client's own.
- **The worked example: the lane's own pick, not his** (`look-atlas-lanes-pick.png`, `look-catapult-lanes-pick.png`;
  the pick file `<lane-scratch>\world-remake-8\mechlights\lanes-pick.json`): the Atlas's 8 (the forearms'
  housings, bars) and 14 (the knees), amber, while the reactor runs; the Catapult's 2 and 9, red, always. By
  day near they read as small lamps; at night as amber lines and points with no blob round them; by day at
  150 m (one to one) they are not seen.

**Where the rule failed on 2026-12-08** (seen on the sheets; the first two are mended by the amendment below):
- **The Mech's front is wrong on the Commando**: the rule takes the front as the side of the box's middle the
  glass's place lies on, and the Commando's glass lies behind it (its arms reach forward), so its body, arm and
  leg candidates are its back's patches, labelled front-facing (`candidates-commando.png`: the back view
  carries them). The Centurion shows some of the same (2, 3, 6 and 14 read from behind). The mend, not made
  this session: the front from the glass's own normals, not its place.
- A glass candidate sits at its panes' middle, which on a curved canopy is inside the glass, not on it: the
  Catapult's 5 lights nothing a view sees.
- A candidate on a patch the Mech's own parts cover is never seen (the Atlas's 2, the Catapult's 10); the sheet
  says which.
- The albedo of the remade packages is grey under the livery, so "painted as a lamp" seldom scores: the rule
  runs on the housings' shapes.
- The first run had the front and back swapped (the parts' frame faces `-z`); and with the frames' threshold at
  14 levels the bloom's halos made extra labels on the Atlas's chest (its sheet was made then; the others with
  40).
- The far views at night (bet2scn1) stood in the ground and behind a building: their eye is 8 m over the
  Mech's own base, not over the ground under the eye.

## The cost

**Measured 2026-12-09** (lane wr9-lightfront), by the GPU's own per-pass timers, the staged fight
(`--probe debris-review rec1scn1` with `MERCS_DEBRIS_REVIEW_COST=1`, `MERCS_DEBRIS_REVIEW_COST_MECHS=6`,
`MERCS_DEBRIS_REVIEW_COST_KILLS=0`, no volleys): six Mechs standing 30 to 45 m ahead, those drawn remade first.
rec1scn1 has three remade AI Mechs (the Commando, the Centurion, the Jenner) and no scene was found with six:
**three lit Mechs in view, not six**, beside three of the archive's. Unset against a pick file of three numbers
a chassis (six spots each; 18 lights in the shader), runs off, lit, lit, off:

| machine | resolution | remade Mechs' pass, off | lit | difference | GPU busy, off | lit | difference |
|---|---|---|---|---|---|---|---|
| GTX 960 (R2) | 1920x1080 | 0.859, 0.860 | 1.101, 1.102 | **+0.242 ms** (spread 0.001) | 10.130, 10.124 | 10.359, 10.367 | +0.236 ms (spread 0.008) |
| RTX 3090 | 5120x1440 | 0.286, 0.263 | 0.281, 0.300 | +0.016 ms, inside the spread (0.023) | 7.954, 7.956 | 7.126, 8.402 | clock noise |

The 3090's pass staged the scene's first six Mechs, mostly chassis with no package (its stills show the
archive's models): **the lit Mechs were not in view, so the 3090 has no figure for lit Mechs**; the pass with
the remade Mechs staged first was not run before the lane's stopping point. Its first pass shows only that the
patched shader costs nothing measurable where no lit Mech is drawn.

**The cost is the remade Mechs' pass's alone** (every other row within 0.002 ms on the 960); no row of its
own for the bloom's glow. About 0.08 ms a lit Mech in view on the 960; six lit would be about half a
millisecond (inferred, not measured). Not split: the terms run against the patched shader's size (memory
`a-struct-handed-per-light`: time a same-shader run with no light lit before blaming the terms). By night
not measured (the terms do not depend on the light; the glow's redraw might).

## What he decides

- **Which chassis and where**, from the candidates' sheets: "Atlas: 3, 4 and 9, amber". Most should have none
  (the plan's author agrees). The Atlas's eye slits stay as they are; a candidate on its glass is a separate
  choice.
- **A colour and a state** for each pick (always, or while the reactor runs).
- **Whether a light can be shot out with its part**: as built it goes with its part, and every light is dark on
  a wreck.
- **Whether vehicles wait for their remake**, as he said before (this builds remade Mechs alone).
- Before any chassis gets a light by default: the GTX 960's figure (above, three lit Mechs: +0.24 ms) is his
  to weigh, and six lit Mechs in one view were not staged.

## The amendment of 2026-12-09 (lane wr9-lightfront)

**What was wrong.** The front: the first rule took the side of the box's middle the glass lies on, which is
wrong on the Commando, the Crab and the Panther (their glass sits behind the middle: -81 against -85, +252
against -25, -33 against -129; the arms and guns reach forward). The mend named on 2026-12-08, the glass's own
normals, is wrong on the Catapult (its glass's mean outward normal is (0.92, -0.31, 0.26): one side's corner
normals turn inward). The Centurion's front was right under both: its 2, 3, 6 and 14 read from behind because
a spot lights its part's triangles by distance and those plates are thinner than its reach (the far face lit
at up to 0.28 of the core).

**What the rule is now** (`mech_lights::RULE`): the front is the parts' frame's `-z` (`FrontBy::Frame`), the
archive's world axes every package is validated onto, in which every chassis faces the way the simulation
walks and aims it; steps 6 and 7 above (a spot lit behind its plate, a spot not seen from its side) and the
glass spot on the glass. The table (`every_remade_chassis_faces_its_frames_way`, ignored, needs `MERCS_PRJ`):
a row a chassis, the front as the turnaround's views show it (`-z` on all nine), the rule's, the first rule's
and the glass normals' reading, each as seen.

**The sheets made again**, all nine by day at threshold 40, in
`<imports-share>
emake\world\world-remake-9\lightfront\candidates-<chassis>.png`. Faults
left (each chassis: what the candidates are; what is wrong)

- **Atlas** (14): the chest's housings, forearm bars, hips, knees and shins, the glass (3). Its knees (13) still
  read on the back view at the legs' inner edge, though nothing measures them lit behind or hidden: inferred
  the bloom's halo spilling round the silhouette (not proven); 7 seen in no view.
- **Catapult** (15): the racks' faces (1, 3), the cockpit's sides, hips, knees, ankles. The glass (6) is seen in
  no view (its inward normals put the spot on an inside face); 13 (reversed knees) reads on the back.
- **Centurion** (14): front, back and arm housings, hips, knees, ankles. Clean: the back view carries only the
  back-facing 2, 5 and 10 (on 2026-12-08 it carried the front-facing 2, 3, 6 and 14).
- **Commando** (14): the glass (1), torso, arms, hips, knees, ankles. Clean: nothing on the back view, every
  number seen.
- **Crab** (15): the glass, the body's front, the claws, hips, knees. 6 (deep in the right claw) reads on the
  back; 3 and 4 seen in no view; 13, 14 and 15 crowd one knee.
- **Jenner** (13): the nose, the arm pods' faces, hips, thighs. 13 (thighs, front-facing) reads only on the
  back and 8 (arm pods) on the back too; 1 and 9 seen in no view.
- **Kit Fox** (14): the canopy's frame, the glass, hips, the claws, thighs, shins. 8 (body, front-facing) reads
  on the back; 10 (deep in a claw) seen in no view.
- **Panther** (13): the glass, the torso's front and back, arms, hips, thighs. 12 (hips, front-facing) reads on
  the back; 7 (a large back plate) blooms as a blob.
- **Timber Wolf** (15): the missile pods' faces, the glass, the torso, arms, hips, knees, ankles. Its sheet was
  made with the rule before the sight lines (the run with the rule as it stands was stopped at the stopping
  point): 13 (thighs) reads on the back.

The same-looking fault left on five chassis (a front-facing spot read on the back view with nothing measuring
it lit behind or hidden) is not explained; the frames were deleted with each sheet, so it is not proven
whether it is the bloom's halo or the reading. **Unset is today's** was not taken again this session: the
amended code runs only under `MERCS_MECH_LIGHTS=candidates` and the probe's two new levers, and the shader's
patch is unchanged (2026-12-08's 12 of 12 frames stand by construction, not by a new run).
