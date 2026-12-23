# ADR 0043: Remade Mechs are drawn in place of the archive's, over the archive's simulation

- Status: **Accepted**, 2026-09-26; **steps 1 to 3 of the build order are
  built** (the package; the remade Commando in the bay under
  `MERCS_MECHS=remade`; a scheme and a number per Mech in the MechLab, saved
  as `LVRY`), and **step 4 is built** (*How missions draw it*, *The
  settings*)
  (*How missions draw it*); **all unflown**. The design was proposed the
  same day and the owner answered its seven questions; the answers are
  recorded under *The owner's answers* and folded into the decision. The
  remade Mech is the owner's project, and its look has the owner's pass stage by stage
  (the earlier project notes).
- **Amended by [ADR 0071](0071-enhanced-flies-the-remade-mechs-and-the-thermal-glow-at-1-5.md)**
  (a placeholder; wave 5's B13, the owner's Q13 of stage 8, 2026-10-20:
  "yes"): **Enhanced's column draws the remade Mechs wherever a chassis has
  a package**, the archive's elsewhere, before every chassis is remade;
  Classic keeps the archive's. Section 2 and *The settings* below are
  amended by it.
- **Amended by [ADR 0083](0083-older-enhanced-careers-take-the-remade-mechs-and-packages-beside-the-exe.md)**
  (a placeholder; wave 5's B14, the owner's Q22 and Q26 of stage 9): an
  Enhanced career saved before `RULE` version 51 takes the remade Mechs on
  load, and **section 3's packages are found** through `MERCS_REMAKE`, then
  a `remake` folder beside the executable, then the build tree's
  `assets/remake`.
- **Amends [ADR 0022](0022-authored-geometry-for-the-shell.md)'s second
  decision**, *a mission may not [draw authored geometry]*, for Mechs and only
  for Mechs, and only behind a presentation setting.
- Extends [ADR 0015](0015-hardware-rendering.md) (the device seam),
  [ADR 0029](0029-shell-world-rendering.md) (the shell's world renderer) and
  [ADR 0027](0027-company-insignia-import.md) (the company crest). Adds an
  entry to the presentation group of [ADR 0019](0019-the-ruleset-switch.md) and
  a chunk to the career save ([ADR 0017](0017-career-save-format.md),
  [ADR 0020](0020-the-campaign-crate-and-its-save.md)).

## Context

**The remake pipeline makes a Mech this engine cannot yet draw.** The
Commando trial ([`tools/remake/`](../../tools/remake/README.md)) ends in a
20,035-triangle model cut into the original's 15 parts and hung on its 26
nodes, with seven 2048² maps: albedo, a normal map, occlusion-roughness-metal,
a paint mask, camouflage fields, the unit number's slots and the insignia's
slots. Camouflage, the unit number and the team's insignia are drawn by a
shader at run time, and the glass reflects the mission's sky.
`tools/remake/camo_preview.py` is that shader, written in Blender, and it is
the reference for what the engine must draw.

Four facts decide the shape of the answer.

**1. The mission renderer is flat-shaded, per face, with no material maps.**
Every mission submission is `VertexShading::Flat`
(`mercs-render/src/submit.rs:152`, `:182`, `:399`), and the hardware device
reads its light `@interpolate(flat)` (`mercs-client/src/device.wgsl`). A
remade Mech's detail is in its maps, and none of them has anywhere to go on
that path. **The shell already has one:** `shell_world.wgsl` binds albedo,
normal and ORM maps (`:36-39`) and shades them physically, and the bay stands
the roster's archive Mechs in it today (`shell_model.rs`, with one flat normal
per face and default maps).

**2. The simulation reads the archive's rig, not the drawn one.** Fire origins
(`chassis_model.rs:1666-1735`), the cockpit eye (`geometry.rs:144-204`), the
torso pivot (`chassis_model.rs:1061`), the per-part hit boxes
(`part_bounds`, `:833-865`), thrown parts (`:698-741`) and the landing nodes of
a topple (`:880-897`) all come from the archive's model at mission build, most
of them from `node_origins`. The drawn pose is composed separately
(`pose::compose`, `mercs-assets/src/pose.rs:179-235`, conjugating each
channel by `node_worlds`). The two already disagree in one documented place:
a Timber Wolf's head node sits 91 units higher and 174 further forward in one
than the other (`chassis_model.rs:359-367`).

**3. The remade Mech moves some hinges.** The owner decided that hinges sit on
the new model's joints, capped at 40 units, each moved node recording its
original pivot. On the Commando **seven of 26 nodes moved**: the toes 29 to 30
units, the knees 12, and **the torso pivot 9.2** (the Commando's torso part is
its head and cockpit, `CM1_HEAD`). **The arms, the fire origins and the eye
did not move**: a node's place is its own, so moving a hinge moves where its
part turns and nothing hung below it at rest. But everything hung below it
turns about the moved hinge.

**4. Nothing from the archive is committed.** The project is private-first
with no licence yet (ADR 0001, README), and every archive byte stays in the
player's installation. The pipeline's intermediates are the archive's or
derived from it: renders of the original, its measurements (`parts.json`,
`original.obj`), the scheme colours measured from its `PLATE` images, the `TH*`
insignia. What it ends in is new: a new mesh, procedural paint, and the
owner's own schemes, markings and emblem.

## Decision

### 1. A remade Mech changes what is drawn, and nothing else

**The simulation keeps the archive's model for everything it reads**: fire
origins, the eye, the torso pivot, hit boxes, thrown parts, landing nodes and
bounds. A remade Mech is presentation. So:

- the soak fingerprint does not move, and Classic *rules* are untouched;
- no corpus test changes meaning;
- **what the drawn and simulated rigs disagree on is bounded by the fit**, and
  the fit is checked for it (below).

**What will visibly disagree**, stated before it is accepted: a shot leaves
from the archive's muzzle, not the remade barrel; the cockpit camera sits at
the archive's eye; a hit registers on the archive's part boxes; a thrown part
launches from the archive's part centre. On the Commando the fire origins and
the eye are exact at rest; what differs is where the torso, the knees and the
toes turn, by 9 to 30 units, and a thrown knee's or toe's launch point. **The
torso is the one that reaches the guns**: the arms, the muzzles and the eye
turn with it, about a pivot 9.2 units from the simulation's, so under a torso
twist the drawn barrel drifts from the simulated muzzle, by up to about 13
units at 90 degrees.

**The rig check**, in the export stage (`tools/remake/export.py`): every
node against the archive's, and for each fire origin and the eye, **the node
and every hinge it turns about** (its ancestors). **A chassis where any of
those moved more than 10 units** (a tenth of a metre; the owner's answer 7)
is refused until the fit is fixed by hand; the package records the check. The
Commando passes: its fire origins and eye moved 0, and the most a hinge above
them moved is the torso's 9.2. The
alternative, a simulation that takes the remade rig, is rejected: it would
make the rules depend on which models are installed.

### 2. A presentation setting, off until the roster is remade

**A new entry in ADR 0019's presentation group: *Mech models*, archive or
remade.** Classic draws the archive's. **Enhanced also draws the archive's
until every chassis has a remade package**, and then the default moves to
remade (the owner's answer 2); until then a player turns them on. The lever
is `MERCS_MECHS=archive|remade`. **Amended 2026-10-21** (ADR 0071, the
owner's Q13 of stage 8): Enhanced's column is the remade now, the per
chassis fallback below making a mixed roster normal; `RULE` version 51 (a
placeholder) marks it, and a career saved before it keeps what it stored.

- **Per chassis.** A chassis with no remade package, or one that fails
  validation, draws the archive's and says why once in the log. A mission of
  mixed models is normal while the roster is being remade.
- **The software device always draws the archive's.** It is the period option
  (ADR 0015) and has no material maps; a remade Mech is a hardware-only
  picture, as the shell's world already is.
- **The first-person cockpit stays the archive's** (amended by [ADR
  0044](0044-the-pilot-sits-inside-the-remade-mech.md): the player's remade
  body is drawn from the cockpit, less its head, inside the archive's
  cockpit shell). Only the external model is
  remade; the cockpit is a different model (detail level 5) and a different
  question.
- **ADR 0022's line is amended, not dropped:** every polygon in a mission is
  the archive's unless the player turns on remade Mechs, and the only
  polygons that setting admits are Mechs'.

### 3. The package is authored work, committed with the repository

**The owner's answer 1: a remade Mech is authored work, committed**, as the
shell's rooms and the store's props are. Each chassis is a directory under
`assets/remake/<chassis>/`, written by a new export stage at the end of the
pipeline, and the client reads it from there (`MERCS_REMAKE` points at another
copy, as `MERCS_SHELL_ASSETS` does for the rooms). **A copied build** reads a
`remake` folder beside its executable, laid out as `assets/remake`, where
`MERCS_REMAKE` is unset (B14, ADR 0083); the build tree's path is the last
resort.

| File | From | Holds |
| --- | --- | --- |
| `model.glb` | the export stage | each drawn part's geometry in its own node's frame, named as the archive's part; flat armour and smooth glass normals; no nodes, no materials |
| `albedo.png`, `orm.png`, `normal.png` | `material.py`, `bake.py` | the paint, weathered and marked; roughness and metal; the baked detail |
| `paint_mask.png`, `camo.png` | `material.py` | where camouflage goes; its fields |
| `number.png`, `insignia.png` | `markings.py` | the number's slots; the insignia's slots and wear |
| `remake.json` | the export stage | chassis, format, each part's node and whether it is drawn, the moved nodes' positions, triangle count, map sizes, the rig check |

**The package carries no archive numbers.** A part's geometry is stored in its
own node's frame, and an unmoved node's position is **not** in the package: the
client takes it from the player's archive at load, as the bay's scene names an
archive image rather than carrying it (ADR 0022). What the package holds is
names, new geometry, the owner's moved hinges and the owner's maps. **The
insignia plates are listed and not packaged**: they are the original's cards,
moved by the fit, and the remade Mech paints its insignia on instead. **Nor is
the Mech's height**, which is the archive's. **The
intermediates stay local and ignored**: everything under `imports/remake/`
except what the export stage writes, which it writes into `assets/`.

**Validated at load, bounded like the crest (ADR 0027):** the part set must be
exactly the archive chassis's, every node key must exist, the triangle count
and map sizes have ceilings (60,000 triangles, 4096² maps), and a failure falls
back to the archive's model. **The format is the client's**: the architecture
test that keeps authored scenes out of `mercs-app`, `mercs-assets`,
`mercs-sim` and `mercs-formats` gains the package's names.

The README and ADR 0001 ask for legal advice before anything is *published*.
Committing to this private repository is the owner's call and is taken; a
public release goes through that review with everything else.

### 4. The shell first, then missions

1. **The bay.** The shell's world renderer already shades maps. The roster and
   the bay preview draw the remade model there, with the camouflage, number,
   insignia and glass shading added to `shell_world.wgsl` (or a sibling
   pipeline). This is where the owner sees it in the game first, and it
   touches no mission law.
2. **Missions.** A second mission pipeline in the hardware device, for remade
   Mechs only, with the same shading. It is **the first mission pass that is
   not flat-shaded**, which is the cost ADR 0022 set its conditions against;
   those conditions carry over: every other mission pass keeps
   `VertexShading::Flat`, `Face` does not grow (remade geometry is its own
   vertex buffer, uploaded once per chassis), and the software device never
   sees it.

### 5. The rig

**The walk data drives the remade parts through the archive's channels, about
the remade pivots.** `pose::compose` conjugates each channel by the node's
world matrix; for a remade chassis a moved node's translation comes from the
package and every other node's from the archive. The fit leaves nodes
unrotated, so only translations change. Section hiding, thrown parts and the
damage appearance go by part index, and the remade parts are the archive's
parts by name, so those carry over.

**A hinge past the 40-unit cap, by the owner's call (amended 2026-11-15, the
Panther).** The Panther's knees are round cylinders at the back of its
shins, 62.6 units from the archive's knee hinges. Turned about the
archive's hinge, the shin swings off the thigh at the walk's 90-degree
bends; turned about the cylinder, the knee stays seated and the drawn foot
parts from the simulated one by about `2 x 62.6 x sin(angle / 2)`. The
owner moved them onto the cylinders: Enhanced's IK animation plants the
feet with the package's moved pivots, and Classic draws the original Mech,
so the drift does not show. `export.py --force` packaged it, its rig check
keeping every fire origin, the eye and every hinge they turn about at 0.0
(`rig_check.forced` true in `remake.json`). The client's guard
(`remake::load`) takes a moved node to `FORCED_MOVE_CAP`, 80 units, only
from a package so forced whose watched points all stayed within the
10-unit `RIG_LIMIT`; every other package keeps the fit's cap.

**The planted walk's timing past the cap (2026-11-15, the Panther's second
pass).** Enhanced's planted gait times each loop (stride, duty, touch-downs,
foot homes, hips) from the original's animation played on its rig. Played
about the Panther's moved knees it measured a foot path the original never
drew (walk stride 388 for 853), and the Panther stepped three times as often
as the original. A chassis with a hinge past the fit's cap has its loops
timed on the archive's hinges and its legs solved on the moved ones
(`GaitRig::with_hinges`, `mech_gait::timed_on_archive`); a chassis within
the cap keeps its own timing, the walk the owner approved
(`MERCS_MECH_GAIT_TIMING=moved|archive` overrides either way). Classic is
untouched: it draws the original Mech and walk. Its knees likewise: a remade
leg past the cap may rest on the other side of its hip-to-ankle line from
the cycle's knee (the Panther's, bent back 37 degrees), so such a chassis's
knees stand on their rest side and change sides only through a straight leg
as it sets off and stops (`GaitRig::set_knee_follows_seed`; the owner,
2026-11-16; `MERCS_MECH_GAIT_KNEE=fixed` for one side). Setting off from
standing every remade chassis takes its first step from where its feet stand
(`GaitRig::set_first_step_to_feet`: the clock set to the feet, at the
body's own pace until a foot comes down, that step no longer than the leg
reaches as the body stands; else the Jenner's first stance trailed 443 for a
steady 250 and lunged 155), and such a chassis's knees come forward without
the body rising: its crouch held off while a knee stands on its rest side, a lifted
leg kicked out straight (the owner, 2026-11-16: "an odd hop and the right
knee seemingly bending back"; `MERCS_MECH_GAIT_FIRST_STEP=before`).

**A hinge the owner moves past the rig limit (amended 2026-11-15, the
Panther's torso).** The Panther's torso hinge was the archive's, 51 ahead of
the remade waist's middle (the Meshy body sits about 50 further back than
the archive's), so its torso slid across its hips as it twisted: 39 units
at a 45-degree twist. The owner moved it onto the waist, (0, 577, -27),
accepting that the drawn eye and every drawn muzzle, all of which turn
about it, part from the simulation's by `2 x 51 x sin(angle / 2)` as the
torso turns (26 at a 30-degree twist, 39 at 45, 72 at 90; 18 at a 20-degree
tilt). The simulation is untouched; the cockpit camera follows the
simulation's eye. `export.py --owner-hinge <authored key>` names such a
hinge: the rig check records it (`rig_check.owner_hinges`) and holds every
watched point to the 10-unit limit over every other hinge it turns about
(`hinges_moved_but_the_owners`), and the client's guard
(`forced_with_muzzles_kept`) holds a forced package to the same. The hinge
still answers to `FORCED_MOVE_CAP`.

**A hinge that turns nothing watched (amended 2026-11-22, the Atlas).** The
owner moved the Atlas's heel hinges 117.2 onto the remade feet's pins, past
`FORCED_MOVE_CAP`. No fire origin and not the eye hangs from a heel, so its
move parts no shot and no view from the simulation's; the owner chose to
let such a hinge go further rather than raise the cap for every hinge. The
client's guard takes a forced package's moved node that lies in no fire
origin's chain and not the eye's (`ChassisModel::fire_origin_chain`,
`eye_chain`) to `FORCED_LEAF_MOVE_CAP`, 120 units; a hinge any of them turns
about keeps `FORCED_MOVE_CAP`, and an unforced package keeps the fit's cap
(`remake::move_cap`, tested by
`a_forced_hinge_with_nothing_watched_below_it_takes_the_leaf_cap`). A model
that authors no chains is read as every node turning one.

**A shot drawn from the remade barrel (amended 2026-11-16, the Panther's
PPC).** Section 1 accepted that a shot leaves from the archive's muzzle, not
the remade barrel. On the Panther that came to 87.9 units once the owner
shortened the PPC forearm (61.5 behind the origin, 63 outboard), and he
asked for the shots to come from the barrel with the simulation unmoved.
The package may now name **a drawn muzzle**: the remade barrel's tip for a
fire origin (`remake.json`'s `drawn_muzzles`, `export.py --drawn-muzzle
<authored key>=<x>,<y>,<z>`), on that origin's node, within 150 of it
(`remake::DRAWN_MUZZLE_REACH`), on a drawn part. The fire origin itself is
not moved and the rig check is unchanged. Under Enhanced, a PPC bolt or
Gauss slug fired from that origin is drawn from the tip as the drawn rig
poses it, easing onto the simulation's shot over its first 30 m
(`bolts::DRAWN_MUZZLE_EASE`): its trail's tail at the barrel, its head, ball,
arcs and light on the simulation's shot from 30 m out. The simulation fires,
flies and hits as before. Classic draws the archive's Mech and shot.
`MERCS_DRAWN_MUZZLES=off` is the before. Lasers, missiles and tracers still
start where the simulation has them.

**An arm of several barrels (amended 2026-12-22, the Warhawk).** Each of the
Warhawk's arms has two barrels, one fire origin and, as standard, two PPCs.
The owner asked for one from each barrel, and for any other weapons mounted
there to be split between the two. An entry of `drawn_muzzles` may now name
more tips after its first (`more`), each on the same terms. The weapons at that
fire location take them in turn, in the order the Mech carries them
(`remake::barrel_of`), by the slot the projectile pool already notes for each
shot (`ProjectilePool::launcher`); another pilot's shot in a net game brings its
slot with it (`place_from`). On such an arm every weapon is drawn from its
barrel: lasers, tracers, flamers and missiles, with their lights, smoke and
sparks, as well as PPCs and Gauss slugs. An origin with one drawn muzzle keeps
to PPCs and Gauss slugs, as above. The simulation is not touched.

**Eight more (2026-12-23).** The Stalker, the Nova, the Flashman, the Javelin, the Hunchback, the Awesome, the Assassin
and the Summoner are drawn from packages of their own, each with a first cockpit; the owner flew them that day and passed
them. A shaft runs through each of the Nova's thighs from its hip's cylinder to its arm (`tools/remake/axle_core.py`, run
after every export), since its hips are fastened to its torso and its thighs turn (ADR 0109).

**Barrels that recoil and heat (amended 2026-12-23, the Warhawk).** The owner,
after flying it: "Could we have each of the weapon (PPC) barrels recoil on each
shot before resetting to their correct position half a second later? ... We
could also add a slight red glow and heat effect to the ends of the barrels
that gets more exaggerated with repeated firings without enough time to cool
between shots". A package may name **barrels** (`remake.json`'s `barrels`,
`export.py --barrels <part>=<z>`): each a mesh of its own on its arm's node,
standing for one drawn muzzle. Under Enhanced the barrel a shot is drawn from
slides back along its bore (60 units for a PPC; further for a Gauss rifle or an
AC/20, less for the lighter guns, none for lasers and missiles), and is home 0.5
s after the shot. Each shot also heats it by the weapon's heat; the heat falls by
e in 5 s. One shot leaves a faint red at the tip, and a PPC fired each time it is
ready brings it to orange and further back along the barrel in about five, with
heat haze round it. The shots are read off the projectile pool, so AI Mechs,
other pilots in a net game and replays show the same. The simulation is not
touched, and the shots leave from where they left before. `MERCS_BARREL_RECOIL`
sets the slide and `MERCS_BARREL_GLOW` the glow (`off` for the before); the glow
and the haze follow the Options row *Heat glow and shimmer*.

**Every weapon from its barrel, and seen to leave it (amended 2026-12-23).**
Pictures of the nine new Mechs showed an autocannon's round starting above its
gun and PPC bolts starting on a chest or over a canopy. The owner: "if it's able
to fix up a few of the shot origin locations as it goes that would also be
appreciated". Two causes, measured:

- **A location with one drawn muzzle served only PPCs and Gauss slugs.** It now
  serves every weapon there, as a location of several does: lasers, tracers,
  flamers and missiles, with their lights, smoke and sparks.
- **The PPCs' bolts did start at their barrels, but could not be seen there.** A
  bolt's light fades to nothing at its tail, and while it leaves, its tail is at
  the muzzle: the first metres were dark. While a bolt is within 50 m, a beam of
  its colour now runs from the bore along its first 12 m, thinning away
  (`bolts::leaving`). It is a quarter of the bolt's thickness and a deep blue,
  because it lies over the bolt's own light: at first it was 0.45 and the whole
  colour, a white cone wider than the barrel.

And as they were found:

- A shot's tail stays on the barrel **as drawn now**. The shift was taken from
  where the simulation's origin is now, so the tail stood where the barrel had
  been when it fired, and a Mech that walked or jumped on left its bolt beside
  its gun. It is taken from where the shot was fired. A missile's is not (it
  leaves no tail but its smoke).
- A shot that still reaches back to its barrel starts 60 units inside it, so it
  leaves the bore while the barrel is slid back; and a laser's beam, 13.2 m long
  and drawn half behind its shot, no longer reaches back through the Mech for its
  first 6.6 m.
- **A launcher's salvo leaves its tubes in turn** (`remake::tube_of`), at a
  location that names several muzzles and has no gun barrels cut: the Stalker's,
  the Javelin's and the Summoner's. The Warhawk's arms keep one barrel a weapon.

A shot with no drawn muzzle is drawn as before, and so is everything under
Classic and under `MERCS_DRAWN_MUZZLES=off`. The simulation is not touched.

### 6. Camouflage

**The shader is `camo_preview.py`'s, line for line**:
`albedo * mix(1, scheme / PAINT, paint_mask)`, the scheme picked from
`camo.png`, then the number, then the insignia (the handover's *The runtime
shader, in one line*). **Every scheme is authored**: the owner's, committed as
data. The eight measured from the archive are a reference for the tools only
and are never drawn by the engine.

- **AI Mechs** (the owner's answer 3): the mission's `CAMO` table picks one of
  the original eight per team, as `mercs_assets::camouflage` builds it today
  (`main.rs:9932-9979`), and **a mapping in the schemes data turns each of the
  eight into an authored scheme**. The mapping is the owner's to set; the
  first cut pairs each original with its nearest authored scheme.
- **The player's Mech and every Mech in the player's lance**: **the player chooses a
  scheme per Mech in the MechLab**, and it is saved with the career. **A Mech
  with no choice wears the company's scheme, roughriders**, in the bay and in
  missions alike. (The proposal had it take the AI rule for the player's
  team; the shell has no mission to take that rule from, so the bay could not
  show what a mission would draw. Amended 2026-09-26, building step 3.)
- **A Mech nobody owns** (the market) wears the scheme an unremapped archive
  Mech shows, the original's scheme 0 through the mapping, with no number and
  no insignia.
- **A dark face for the bright schemes** (amended 2026-11-22, the Atlas): the
  owner's ivory skull face did not stand out on the bright schemes, so a
  package may carry a second albedo, `albedo_dark.png` (listed in
  `remake.json`'s maps; `export.py --dark-face`, which refuses unless the dark
  painting's orm, paint mask and camouflage are the painting's to the texel).
  A scheme marked `"face": "dark"` in `schemes.json` (desert, winter, tiger
  desert, industrial, urban, naval, savanna) wears it; a package without one
  wears its own albedo under every scheme. The bay composes from it
  (`remake::Package::albedo_for`); a mission holds it as a second device model
  sharing the first's geometry and every other map, so the shader is
  unchanged (`device::Upload::variants`).

### 7. The unit number

The shader draws two digits from a digit strip into `number.png`'s slots. The
original has no unit numbers, so the source is new (the owner's answer 4):

- **the player's company: the Mech's roster slot**; everyone else: **its lance
  position** within its group;
- **the player may override a Mech's number in the MechLab**, saved with the
  career.

### 8. What the career saves

**One new optional chunk, `LVRY`** (livery), version 1: a record count, then
per record the Mech's identity (`i32`), its number (255 for the default), and
its scheme's name as a length and bytes (0 for the default). Only choices are
written, and only for Mechs still owned, so a sold Mech's goes with it and a
career with no choices writes no chunk and saves byte for byte as before; an
older reader keeps the chunk as unknown. A record with nothing chosen, an
invalid name (1 to 32 bytes of lowercase letters, digits, spaces and hyphens)
or a duplicate identity is refused. A scheme name the build does not know
keeps the name and is drawn as the company's, so a save outlives a renamed
scheme without losing the choice. `mercs_campaign::livery`.

**Version 2 adds the windscreen's coating** (built 2026-09-26, the owner's
request): after the scheme, a length and a coating's name (0 for the
default), named as a scheme is. It is written only when some Mech has a
coating chosen, so a career without writes version 1 byte for byte, which a
build before coatings reads. The coatings are authored data,
`assets/remake/visors.json`, eight kept by the owner: each tints what the
coated glass reflects, not what shows through it; AI Mechs wear the default,
clear. The MechLab steps through them per Mech, the bay's canopy takes the
tint, and the launch carries it (`LanceSlot::livery`) to the mission.

### 9. The insignia

**The team's insignia, as the original does it**: registry `0x13F + team`
binds the team's `TH*` image, painted into `insignia.png`'s slots under the
paint. **The owner's redrawn insignia replace them** where present, committed
as the owner's own work under `assets/remake/insignia/<TH name>.png`. **The company
crest goes on the player's company**, as `company_faces` does today
(`main.rs:10199-10213`); the slots fit any aspect, so the crest's transparent
padding costs nothing. A crest needs its own transparency (the Roughriders
emblem as supplied has none).

### 10. The glass

**Coated glass reflecting the mission's sky**, the owner's choice ("B"): the
mission's cloud sheet flattened onto its sky colour (the client already makes
it for the archive's canopies, `main.rs:9889-9930`), the mission's ground
colour (its ground image's mean, computed at load), the mission's sun, and
`camo_preview.py`'s constants. It is unlit, as a reflection is.
`mercs-remake skies` is the reference for the inputs; the engine derives them
itself at load, and nothing it writes is committed.

### 11. Wrecks

**A wreck is the remade model with every section at its worst damage
appearance** (the owner's answer 5), not the archive's detail-level-2 wreck.
The shader takes each part's section and damage level, as the shell's world
already does for battle wear (`shell_world.wgsl`), so a wreck is the same
geometry drawn at the far end of the scale.

### 12. Texture size

**The bay draws the full 2048² maps; missions draw them at 1024² by default**,
with a graphics setting to draw them full size (the owner left this to the
implementation, as a setting if it matters). Seven maps are about 37 MB per
chassis at 1024² and about 150 MB at 2048², uncompressed with mipmaps, and a
mission multiplies that by its distinct chassis; the bay draws a handful. The
package stores 2048²; the client downsamples at load. **Block compression is
deferred** until a measurement says memory is the limit: it wants an encoder
the project does not have.

## What this costs

- **ADR 0022's line gets an exception**, and a flight report about a remade
  Mech's shape stops being answerable by reading a record. What stands in for
  it is the pipeline: every stage's output is a file, and every rule is in a
  tool's header.
- **A second mission pipeline, not flat-shaded.** The device grows a pass;
  `--compare` does not cover it, because the software device has no
  counterpart and is not meant to.
- **Memory**, bounded by section 12's default.
- **Drawn and simulated rigs disagree** by what the fit moved (section 1).
- **Every chassis is a pipeline run with hand steps** (a concept, a Meshy
  model, sometimes a hand fix). The engine must be happy with a roster that is
  partly remade for a long time, which the per-chassis fallback is for.
- **The career save grows a chunk**, and the MechLab two controls.

## What must be tested

- **The soak fingerprint does not move** with remade Mechs on (they are
  presentation).
- **Validation**: a package with a missing or extra part, an unknown node, or
  an oversized map is refused, and the chassis draws the archive's.
- **No archive numbers in a package**: the Commando's `model.glb` holds no
  unmoved node's position, and the client composes the same rest pose from
  the package plus the archive as `finalise.py` did.
- **The rig check**: for the Commando, the drawn fire origins and eye equal
  the simulated ones at rest, every moved node is within the 40-unit cap, and
  every hinge above a muzzle or the eye is within 10.
- **The shader against the reference**: the bay's render of the Commando in a
  scheme, with a number, an insignia and glass, against `camo_preview.py`'s
  render of the same, within a recorded tolerance.
- **The save**: `LVRY` round-trips, an unknown scheme keeps its name, and a
  career with no liveries is byte-identical to one written before the chunk
  existed.
- **The architecture test** keeps the package format out of the mission
  crates.
- **Classic draws the archive's**, whatever is installed.

## Build order

1. **The export stage and the rig check**, and the Commando's package
   committed under `assets/remake/commando/`, with the owner's new schemes as
   data and the scheme mapping's first cut. **Built 2026-09-26.**
2. **The bay**: load and validate a package, compose the rest pose with the
   archive, draw the remade Commando in the shell's world with paint, one
   scheme, the number, the insignia and the glass. The owner looks at it here
   first. **Built 2026-09-26**; see *How the bay draws it*.
3. **The MechLab and the save**: a scheme and a number per Mech, `LVRY`.
   **Built 2026-09-26**; see *How the MechLab chooses*.
4. **Missions**: the remade pipeline in the hardware device, the scheme
   mapping for AI Mechs, liveries for the player's lance, wrecks, the texture
   size setting.
5. **The second chassis**, which is the test of every rule fitted on one
   example. **The Catapult is packaged and drawn remade, 2026-09-27**
   (`assets/remake/catapult/`; flown by the owner): no hinge moved, so its rig check
   reads 0; a mission's chassis names are taken without case.
6. **The third chassis, the Timber Wolf**, the most placed in the missions
   (114 times): packaged and drawn remade, 2026-10-30
   (`assets/remake/timbrwlf/`; reviewed in the bay and missions, not flown).
   No hinge moved, the rig check reads 0. It needed a stage before the fit
   (`tools/remake/regroup_pieces.py`) and fixes to rules fitted on two Mechs
   centred at x = 0; the earlier project notes has them.
7. **The fourth chassis, the JR7-D Jenner**, `isjenner` (the one placed in
   12 missions; the unused `jenner` is different): packaged, validated and
   drawn in the bay and `rec1scn1` on 2026-10-31 under
   `assets/remake/isjenner/`, 11 drawn parts and 41,999
   triangles. Six leg hinges moved, at most 29.2 units; the fire origins,
   eye and their ancestor hinges remain exact (rig check 0.0). The owner's
   finish and preserved Meshy cuts are recorded in
   the earlier project notes.

## How the bay draws it

Built 2026-09-26, step 2 of the build order. `crate::remake` in the client.

- **The package is read and validated** against the archive's chassis at
  detail level 1, and a failure says why once and draws the archive's.
  `model.glb` is read by a reader of exactly what the export writes (one
  triangle primitive per part, unmoved nodes), not a general glTF loader.
- **The rest pose**: each part's mesh plus its node's place, the package's for
  a moved node and [`node_origin`] otherwise, the most-detailed-level table
  `parts.json` was measured from, then turned into the preview's axes as the
  archive's faces are. `Model::upload` then centres, scales and turns it as it
  does the archive's, so the stands, the cameras and picking are unchanged,
  and the sections take ADR 0024's side mirroring.
- **The livery is composed on the CPU, into the albedo, at load**, by the
  runtime shader's own arithmetic, rather than in a new fragment shader: the
  shell's world shader and its material layout, which every room depends on,
  are untouched. The cost is that the number and the insignia are drawn at the
  atlas's resolution (the insignia about 89 texels across), which is more than
  the bay shows them at. **Measured against `camo_preview.py`'s shader baked
  into the atlas**: a mean difference of 0.026 levels in 255 over 1,819,134
  texels, the number exact, 94 texels more than 8 apart, at the insignia's
  cut-out edges (an ignored test, `the_composition_matches_the_reference_shader`).
  Missions, where every actor has its own livery, may still want the shader.
- **The glass in the bay is the shell's canopy material**, the room's
  reflection probe on dark metallic glass (the owner's "oakleys", 2026-09-20),
  since a bay has no mission sky; the sky-reflecting glass of section 10 is
  for missions.
- **Stand-ins until step 3**, which retired them: the scheme was `MERCS_REMAKE_SCHEME` (roughriders
  by default) and the number `MERCS_REMAKE_NUMBER` (07 by default); the
  insignia is the player's team's, the owner's redrawn one where it is
  committed (`assets/remake/insignia/THHANSON.png`) and the archive's
  otherwise, and the company crest where the career has one.
- **The digit strip is committed** as `assets/remake/digits.png`, drawn by
  `decals.py` from Windows' Bahnschrift like the stencils baked into the
  albedo.
- `--selftest-remake-bay` draws the Commando in the MechBay and the MechLab
  headless (`MERCS_REMAKE_REVIEW` for the folder, `MERCS_REMAKE_REVIEW_TURN`
  in degrees to show its sides). The architecture test now keeps
  `crate::remake`, `MERCS_REMAKE` and the package format out of the mission
  crates, and registers `mercs-remake`, which it had failed on since
  `da1e1b9`.

## How the MechLab chooses

Built 2026-09-26, step 3 of the build order.

- **The MechLab's panel has a PAINT section** where the Mech is drawn remade:
  the scheme steps through the company default and every authored scheme,
  and the number steps from the roster slot with DEFAULT to forget it, in the
  shell's own step and glass controls. A change applies at once
  (`Shell::set_livery`), outside the refit's accept and discard: it is
  cosmetic and free.
- **The default number is the Mech's place among the owned Mechs**, from 1
  (`livery::roster_number`), so selling one renumbers the rest unless they
  were given numbers.
- **The bay, the roster and the MechLab dress each owned Mech from its
  livery**, carried to them through the UI's context as the crest is
  (`remake::cache_liveries`), and keyed by it, so a change redraws at once.
  A remade Mech now composes its albedo the first time it is drawn, since it
  is dressed twice (livery, then crest) before it is drawn once. The step-2
  stand-ins `MERCS_REMAKE_SCHEME` and `MERCS_REMAKE_NUMBER` are retired.
- `--selftest-remake-bay` takes `MERCS_REMAKE_REVIEW_LIVERY=scheme:number`,
  set through the shell on the career's selected Mech and worn by the
  Commando on the stand.

## How missions draw it

Built 2026-09-26, step 4 of the build order; its settings are *The
settings*, below.
`crate::remake_mission`, `hardware::remade` and `remade.wgsl` in the client.

- **The rig** (section 5): every node's pivot is the remade rig's, the
  package's for a moved node and `node_origin` otherwise, and each frame's
  axes the archive's (`mercs_assets::pose::compose_about`), fed the channels
  the archive's pose is composed from. So which level `node_worlds` kept does
  not matter. On the Commando the two tables agree on every node a drawn part
  or a channel uses, and every frame is unrotated. The feet stand on the
  remade soles (`pose::contact_lift`).
- **The pipeline** (section 4): each chassis resident once (its rest pose,
  one vertex a corner carrying its part, seven maps at 1024² with mips), drawn
  in the world's own render pass after the opaque world and against its
  depth, through a device hook that defaults to nothing
  (`Device::holds_resident`, `draw_resident`), so the software device and
  `--compare` are handed the archive's faces. **Placements reach the shader
  about the eye, in `f64`**: the first mission path to hand world geometry to
  a shader, where coordinates reach 164,677. The cockpit, the panes and the
  shadows keep the archive's.
- **The light**: the mission's law (`raster::intensity_channels`) per
  fragment with the normal map and the occlusion, **clamped at the
  terminator** where the recovered law takes `abs`, and **the sun's highlight
  off the paint** from the ORM map: the owner's choice from four renders, a
  departure for the divergences document.
- **The livery in the shader**, not composed into the albedo as the bay's is:
  one set of maps per chassis whatever the number of actors, and the number
  and insignia drawn at the screen's resolution. The shader's `livery` is
  `remake::compose` line for line, and a test draws it in the atlas's space
  against `compose` (worst 1 level in 255, three liveries).
- **The glass** (section 10): `camo_preview.py`'s coated glass over the
  mission's cloud sheet, sky and ground and the renderer's fixed sun, **at
  half the reference's reflection**, the owner's choice after the full one
  read pale beside a mission's darker armour (measured as contrast, not a
  fault). A per-Mech coating tints the reflection (section 8's version 2).
- **Who wears what** (sections 6, 7, 9): the player and each lance mate
  their career livery, carried by the launch (`LanceSlot::livery`; a mate is
  found by the actor it was spawned as); other Mechs of the player's group the
  company's scheme and their place; an AI Mech its team's `CAMO` scheme through
  the mapping, its formation slot plus one, its team's insignia (the owner's
  where committed, else the archive's plate image), and a clear windscreen.
- **Damage, wrecks and thrown parts** (section 11; built 2026-09-26, the
  bring-up's step 5): a damaged section wears **the bay's battle wear**,
  `shell_world.wgsl`'s `worn` and pitting copied line for line into
  `remade.wgsl` (a test holds the lines equal), at its damage level over 15,
  on the lit colour as the bay puts it and fixed to the hull in the bay's own
  model space, so a Mech scorches where it does in the bay. It replaces the
  archive's `DamageAppearance` on a remade Mech rather than stacking on it. The
  part word carries the section in its third byte; a draw carries the eight
  wears and the hull's offset (`CONSTANTS` 21). **A wreck is the chassis's
  remade model with every section at 1**, posed and hidden by its first
  level (which shares the second's node tree), where the archive draws its
  second detail level; the local player is never a wreck, as in the
  selector. **A thrown part is drawn remade**, one part placed and the rest
  left out, about the archive part's centre the mover carries, at its worst;
  a part the package does not carry (the insignia plates) draws nothing.
  Shadows and the panes stay the archive's. The review is
  `MERCS_REMAKE_REVIEW_SET=damage` (`damage3`).
- **The owner's notes on step 5** (2026-09-26): the worst read too dark, and
  a damaged part wanted detail. So in a mission **the wear is lifted 0.35
  toward the clean paint** (`WEAR_LIFT`, `MERCS_REMAKE_WEAR_LIFT`; chosen
  from 0, 0.2, 0.35 and 0.5 in `damage6`, the bay's own wear unchanged), and
  a badly hurt section carries **the damage's detail**
  (`MERCS_REMAKE_DAMAGE_DETAIL=off` for none): where the charring runs
  deepest the plating is torn open on dark insides crossed by cables, its
  edge bare steel; the plating round it is buckled (a crumpled height turned
  into the normal); near the worst the insides glow with embers; and
  **sparks** (past wear 0.4) **and flames with smoke** (past 0.7) come off
  five anchors a section, stateless billboards placed by the mission's clock
  and their seeds, so nothing is stepped and the simulation never sees them.
  All of it rides the part it is on, so a wreck and a thrown part burn.
  Hanging armour and wedged metal as geometry would want authored pieces
  per part from the pipeline, and are not built.
- **The windscreen coatings keep their brightness** (the owner's note: gold
  and emerald read nearly black under a blue sky): a coating reflects as much
  light as the clear coating does, its hue kept (`VISOR_KEEP` 1,
  `MERCS_REMAKE_VISOR_KEEP`; chosen from 0, 0.5, 0.8 and 1 in
  `visor-keep1`). Clear is unchanged.
- **COOLANT is back** (the owner's note: the knee rebuild reshuffled the
  stencils and took it off the thigh): `markings.py` places it first, uses
  each stencil at most once and one to a plate, and keeps stencils off the
  plates by the insignia. The package's albedo and paint mask were
  re-exported (`marked4`, `painted5`, `camo6`); its mesh and slots are
  unchanged.
- **The knees were recut** before the package was rebuilt
  (`tools/remake/split_knee.py`): the thigh keeps the outer disc, the shin's
  top above the hinge and the mechanism before the disc. 21,512 triangles.
- **Reviews**, headless: `--selftest-remake-mission` (the player's Mech,
  `MERCS_REMAKE_REVIEW_SET=glass` and `=ai`) and `--selftest-remake-lance` (a
  career's lance through a launch).

## The settings

Built 2026-09-26, the last of step 4, with the Options page's overhaul (the
owner's call: "overdue"; the mockup `options-mockup1` had his pass).

- **The presentation entry, *Mech models*** (section 2): `MechModels` in the
  presentation group, archive in both presets until every chassis is remade
  (since `RULE` version 51, ADR 0071: the remade under Enhanced, the
  archive's under Classic), `RULE` version 9, `Shell::set_mech_models`, a switch on the Presentation
  tab. `MERCS_MECHS=remade` or `=archive` is its lever, through
  `campaign::overrides_from` like every other. `remake::enabled` reads the
  lever and otherwise the career's setting, which the shell sets each frame
  from its ruleset and a flight from its resolved rules
  (`remake::set_career_models`). ADR 0019's table carries it.
- **The texture size** (section 12) is **this machine's**, on the new
  Graphics tab: `graphics_settings`, `graphics.json` beside the saves as
  `controls.json` is, with the renderer, the resolution, the window, vertical
  sync and the texture filter (moved there from the presentation group, where
  it was recorded only). Each lever still wins while set and the row names
  it. The resolution and the window change at once; the Mech textures from
  the next flight; the renderer, the filter and vertical sync at the next
  start. Only an interactive start reads the file, so a self-test draws what
  its levers say. `hardware.rs` takes the file's words through
  `set_machine_defaults`, since the examples include it by path.
- **The Options page is four tabs**: Gameplay (the ruleset, grouped Combat,
  The AI, Sound), Presentation (Mechs, Picture), Graphics, and Controls,
  which is the controls page it had behind a button.
- **The soak with remade Mechs on**: the soak runs in `mercs-app`, which the
  architecture test keeps free of the remake, so it cannot see them. The
  client's `drawing_remade_mechs_leaves_the_flight_as_it_was` flies
  `bet1scn1` twice, drawing the remade Mechs every frame on the hardware
  device and not, with an AI Commando shot to a wreck, and the simulation's
  state folds to the same bits; a third flight with the turn nudged by a
  hundredth folds differently, the control.

## The owner's answers

Given 2026-09-26, to the seven questions the proposal asked.

1. **Distribution:** authored work, committed with the repository.
2. **The default:** remade Mechs become the default once they are all authored
   and available.
3. **Schemes:** AI Mechs take the mission's `CAMO` table, mapped to the new
   authored schemes; the player's Mech and each Mech in the player's lance take a
   scheme the player selects per Mech in the MechLab, persisted.
4. **Unit numbers:** the roster slot for the player's company and the lance
   position for everyone else, with a player override in the MechLab.
5. **Wrecks:** the remade model with every section at its worst damage
   appearance.
6. **Texture size:** left to the implementation, as a setting if memory or
   performance makes it one.
7. **The rig threshold:** 10 units.

## Related

- the earlier project notes and
  [`tools/remake/README.md`](../../tools/remake/README.md).
- Camouflage remap, *What the
  team ramp draws*.
- [Divergences from the original](../divergences-from-the-original.md): an
  entry is due when the bay draws the first remade Mech.
