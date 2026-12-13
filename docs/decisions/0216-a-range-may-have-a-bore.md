# ADR 0216: A range made anew may have a bore, a package may be some scenes' own, and four more scenes fly remade by default

- Status: **Built**, 2026-11-23 (branch `fleet/fixes-29`). **Unflown.** No
  `RULE`: nothing in the simulation changes.
- The owner's words. Checklist 27: "we still need to clear the way for the
  roads. I think a tunnel through range A for the road will be good enough,
  it should allow enough vertical clearance for the tallest mech to walk
  through. Additionally, clearing a gap in ranges G and L for the road to
  pass through." Checklist 28, to making dom1scn1, rog1scn1, med1scn1 and
  myb1scn1 default scenes: "After the tunnel." Checklist 29: "We'll build
  it, however technically neither the player, nor the NPCs never actually
  pass through it or should have a reason to go near it in the mission. We
  might make this map a multiplayer selection option for various gamemodes
  however, and for that purpose I'd like to make the tunnel real."

## In short

**med1scn1's road runs through range A in a tunnel a Mech walks through.**
The original lays the road under three ranges and lets it end in the
mountainside. Ranges G and L were opened in `fleet/fixes-28`; range A, 95 m
of rock over 370 m of road, has a bore: an arch 32 m wide and 22 m high,
318 m long, with a cutting and a headwall at each end.

**The other three scenes that place range A have no road under it and keep
the range whole.** So the same sheet now has two packages, and a package
says which scenes it is for. One set of package folders serves every scene.

**dom1scn1, rog1scn1, med1scn1 and myb1scn1 draw the remade world by
default**, as the out maps do: 28 scenes in all.

## The bore

The terrain synthesis is one height over each point, and a tunnel is not.
So the bore is cut, not grown (`tools/remake/terrain_synth/bore.py`,
`bore_blender.py`):

1. The range is synthesised and meshed exactly as before.
2. Its mesh is closed underneath into a solid.
3. Three solids are taken out of it by Blender's exact boolean, which the
   chain already depends on for the UVs and the levels of detail: the bore
   and a cutting at each end.
4. Everything under the floor is cut away, the result is put on the whole
   centimetre and in one order whatever order Blender wrote it in, and it
   goes on through the chain as any range does. A second run writes the
   same bytes.

**Its shape** (`bore.DEFAULTS`; a recipe names only the structure the bore
follows): 32 m wide at the floor, the walls leaning in to 31.2 m at 13 m,
an elliptical arch to 22 m at the crown, in rings 8 m apart. The tallest
chassis's box stands 17.8 m, and 4 m from a wall the roof is still 18.7 m
up. The cuttings are 36 m wide at the floor with sides at 72 degrees.

**Where the portals stand is measured.** The bore runs where the
mountain's own surface stands at least 8 m over the roof across the bore's
whole width, and never less than 12 m over the floor; the cuttings take
the ends where it does not. On range A: 318 m of bore, 8.2 m of rock at
its thinnest and 97 m at its thickest, a cutting of about 24 m at each
end.

Three things about it come from how the game reads a sheet:

- **A roof holds nothing, so the rock over it must be out of reach.** The
  simulation stands an actor on the highest face that looks up within 10 m
  of its feet (`mercs_sim::support`, `RULE` 55's facing). A roof looks down.
  A Mech in the bore therefore stands on the floor as long as no face
  looking up comes within 10 m of any height its feet can reach under the
  roof. With 8 m of rock that holds even for battle armour 2.6 m tall
  jumping to the roof (10.6 m). A Mech's own rise is stopped by the roof:
  the sweep that stops it at a wall tests the same faces.
- **The walls lean in and the headwall leans out over the cutting**, by
  1.8 degrees and by 1. Both then look down a little and are no face an
  actor can be put on, so the only faces looking up over the bore are the
  mountain's own. A headwall leaning back would have been a face 80
  degrees steep looking up directly over the mouth.
- **Nothing stands exactly upright.** The client takes a vertex that no
  triangle with area in plan uses, standing exactly under another corner
  of its own triangle, for the foot of the wall under an outline, and
  draws it collapsed on a seated sheet (`world_assets::wall_tops`, the
  black line of checklist 28). An upright wall's feet would be taken for
  that.

The wall under an outline (for the scenes whose floor lies lower) is made
for a bored range from every open edge on the floor, so the bore's walls
and the cuttings' sides are closed the same way.

## What had to learn a roof

- **`world-sheet-check`** judged the ground under a structure by the
  highest remade face over each of its footprint samples: under a bore, the
  mountain 95 m up. It now counts the faces over a sample above the
  structure's own lowest corner. An even number means the lowest is a roof
  with rock over it: the structure stands in the space under it and the
  ground there is the floor (`TopIndex::over`; by the count and not by
  which way a face looks, so it asks nothing of a package's winding). A
  sheet of one height over each point has no roof and is judged as before.
- **The mountains' look** chose soil or rock by a face's slope alone, so
  the roof's crown, level and looking down, drew as a band of soil, and
  the foot's ground climbed the walls as streaks (its layers are mapped in
  plan). A mountain's face whose normal looks down is now rock all over and
  takes no foot (`mountain_look.rs`, `LOOKS_DOWN`). No mountain of one
  height over each point has such a face.
- **Nothing in the simulation.** A remade sheet's triangles arrive as
  ordinary polygons (`sheet_collision`), and the support's and the sweep's
  rules already do the right thing with a roof and a wall.

## A package may be some scenes' own

Range A is placed by four scenes and only med1scn1 has a road under it;
the same is true of ranges G and L and their gaps. A package is found by
its sheet's `POLY` and geometry key, so two packages of one sheet could
only be told apart by which folder a flight was pointed at.

- **The recipe** holds what one scene wants as a variant
  (`ranges-anew.json`'s `variants.med1scn1`: its `scenes` and the `groups`
  it lays over the recipe's own). `world_terrain_synth.py build ...
  --variant med1scn1` builds those groups alone and writes the scenes into
  each package's `remake.json` as `only_scenes`. Without `--variant` the
  recipe builds the ranges every scene shares, as it did before the gaps.
- **The client** (`world_assets::package_dirs`, `for_scene`) reads the
  packages of the flight's scene first and leaves another scene's own out.
  Its readers take the first package of a `POLY` and key, so a scene's
  variant stands in for the shared one wherever both are found, whatever
  the order of the roots. One set of roots, and a packaged build's
  `world-packages`, serve every scene.

## Four more default scenes

`world_assets::REMADE_SCENES` gains dom1scn1, rog1scn1, med1scn1 and
myb1scn1 (28 scenes). They are the four that share the out maps' mountains
and the five ranges of `ranges-anew.json`; the owner flew them in
checklists 27 to 29 (the seat, the feet, row 6 on every mountain, the gaps)
and held the default until the tunnel was built. As for every scene of the
list, it is the default of a single-player game played with its packages
found, and Classic's look draws the archive's world whatever it says.

**Amended 2026-11-24 (the owner's answers to checklist 30, `fleet/fixes-31`).**
He flew the four and held one back: "rog1 has these large geometric tree-like
structures near Nav Beta, we will need to remake those assets before we ship
that as the new default ... but otherwise the rest are ready to be set as
defaults." So rog1scn1 leaves the list until those structures are remade (it
flies remade by the lever meanwhile), and dom1scn1, med1scn1 and myb1scn1
stay. On the same answers rec2scn1 and wou1scn1 join, their thirteen
mountains made anew (`docs/world-assets/terrain-anew.md`, *dou1, rec2 and
wou1's thirteen*): "Yes, rec2 and wou1's can be defaults in build 31."
dou1scn1, which shares the thirteen, joins with them once mended: "dou1
needs correction still", its mountains drawn without the ground on them
because its floor image, `GRASS00`, carries no alpha and the sheets' cover
took that for no floor (`debris::mean_colour_drawn`). The list is 31 scenes.

**Amended 2026-11-25 (the owner's answers to checklist 31, `fleet/fixes-32`).**
"We'll remake those spires and then rog1scn1 is ready to be included as
default." The three spires are made anew as rock pinnacles, their five
ledges benches of the rock ("the s5 spires (not s5 slim)";
`docs/world-assets/terrain-anew.md`, *rog1scn1's three spires made anew*),
so rog1scn1 rejoins the list. The list is 32 scenes. iva2scn1 and iva4scn1,
their ice made anew as first shapes, stay out of it until he has weighed
what the ice costs the GTX 960.

**Amended 2026-11-27 (the owner's answers to checklist 33, `fleet/fixes-34`).**
Asked whether the ice made anew should be the default on iva2scn1 and
iva4scn1, about 3.2 ms over the original stood by the pillars on the GTX 960
with the mountains' look's noises baked (ADR 0219): "(a) make it the
default." Both join the list (`docs/world-assets/terrain-anew.md`, *iva2 and
iva4's ice a default*). The list is 34 scenes.

**Amended 2026-11-27 (the owner's answers to checklist 34, `fleet/fixes-35`).**
Asked whether the mcc maps' dunes and flat tops, flown by the lever in
checklist 34, should be defaults on mcc1scn1, mcc2scn1, mcc3scn1, mcc5scn1 and
mcc6scn1: "Yes." The five join the list (`docs/world-assets/terrain-anew.md`,
*The mcc maps' dunes and flat tops defaults*). The list is 39 scenes.

**Amended 2026-11-28 (the owner's word in the fixes-36 session, `fleet/fixes-35`).**
Shown dow2scn1's berm made anew beside the original's from fixed cameras, before
he had flown it: "Accept look, fix check", a default once the ground under its
wreck passed the sheet check, which it then did. dow2scn1 joins the list
(`docs/world-assets/terrain-anew.md`, *dow2scn1's berm*). The list is 40 scenes.

**Amended 2026-11-29 (the owner's word in the world-remake session, `fleet/fixes-35`).**
Shown wol1scn1 to wol5scn1's 24 low hills made anew beside build 35 from fixed
cameras (two takes; "Slabs 1, knolls 1, hills 2, swells 1"), then their cost on
the GTX 960 and a lighter mesh of the same shapes, before he had flown them:
"Use the lighter mesh (if it looks about the same it's still the better choice),
and make wol1 to wol5 defaults." The five join the list
(`docs/world-assets/terrain-anew.md`, *wol1 to wol5's low hills*). **This one
changes play, on his answer**: wol1, wol3 and wol5's slabs, which no Mech could
walk onto, each have a ramp. The list is 45 scenes.

**Amended 2026-12-06 (the owner's word at the end of the uplift's first session, `fleet/world-remake-3`).**
Shown sig2scn1's canyon made anew beside the October carve from fixed cameras on
sig2scn1, sig3scn1 and sig4scn1, before he had flown it: "spectacular results.
your new canyon is excellent and it shall be the new default." sig2scn1 was on
the list already (as the carve); sig3scn1 and sig4scn1, which place the same nine
sheets and drew the archive's, join it (`docs/world-assets/terrain-anew.md`,
*sig2scn1's canyon*). The list is 47 scenes. Two things he should know:

- His earlier answer for the two (the uplift's step 0) was that they join once
  flown. They were added in the unattended night on the strength of the later
  word, and taking the two names out of the list again is the whole of a reversal.
- **The list alone does not bring the canyon.** A flight's roots (the launcher's,
  a packaged build's `world-packages`) must hold `sig2-anew`'s nine packages ahead
  of the October carve's; until they do, sig2scn1 still draws the carve, and
  sig3scn1 and sig4scn1 would draw the carve too, which he never accepted for
  them (it moved a spawn of sig3scn1's onto a 73 degree face). The roots, a
  flight build and the archive suites were left for his word.

## What it does not do

- **A net game does not have the tunnel.** A net game's ground is the
  server's, which holds no packages (`world_assets::default_of`), so on
  med1scn1 in multiplayer the road still ends in the mountainside. The
  owner's purpose for the tunnel is a multiplayer map: the server reading
  the packages a match's scene needs is the piece that waits.
- **The AI is not taught the tunnel.** The mission sends nobody through it.
  An AI that walks into the bore is held by its walls as the player is; it
  has no rule for finding a portal.
- **The bore has no light of its own.** It is lit by the scene's ambient
  light and is dark in the middle.
- **A bore follows a straight structure.** `bore.plan` refuses a road whose
  edges wander more than 1.5 m under the range.

## Checks

On `fleet/fixes-29` (2026-11-23; the commands are in the session's log,
`<lane-notes>\fixes-29.md`):

- **The terrain tool's tests**: 11 pass, four of them the bore's (the
  portals' place on a made-up ridge, the roof's section, the cutters closed
  and nothing of them upright, the cut's one order and the wall at every
  foot).
- **The packages, read as the game reads them** (`bore_check.py`): over
  8,736 points of the bore's and the cuttings' floor the lowest face
  looking up is 26.0 m; the least clearance over the highest feet (the
  roof less 2.6 m) is 11.4 m; 120 rays up from the floor all meet a face
  looking down at the roof's height; the client's wall rule takes only the
  skirt's corners.
- **`world-sheet-check`** on dom1scn1, rog1scn1, med1scn1 and myb1scn1:
  exit 0 at the default allowance, where range A had needed
  `--structure-rise 14.44`. On med1scn1 2,902 of the road's footprint
  samples over range A lie under a roof, the lowest 14.19 m over the road,
  and 604 on the floor in the cuttings; nothing rises.
- **In the client**, med1scn1 with the bore: `sheet-stand` and
  `sheet-climb` pass.
- **Flown** (`--probe sheet-bore`, the Catapult): walked through both ways
  along the middle and a line each side, its feet at the floor's height
  throughout, no wall met, no landing; walked at each wall, stopped with
  its middle 9.4 m across the bore (the wall at 16 m); under its jets for
  eight seconds its feet rise 8.9 m in the middle (7.8 and 8.2 m beside
  the walls just inside the portals), the roof stops it and it comes down
  on the floor inside; walked at the rock beside each mouth, stopped 6.5 m
  short of the headwall. Thirteen checks, all passed.

**Amended 2026-12-06 (the owner's flown checklist of the uplift's unattended night, `fleet/world-remake-3`).**
He flew sol5scn1 and sol6scn1 with their four hills made anew in two takes and wrote, of the low rock hills:
"Take H is perfect. We're using this one. Lets just make sure that mech footprints show up on the terrain
(they currently don't) and then it's ready to go." The two scenes had no remade ground and were not on the
list; they join it (`docs/world-assets/terrain-anew.md`, the sol section; the recipe
`tools/remake/world_detail/sol-hill-anew.json`). The list is 49 scenes. A flight's roots must hold that take's
packages (`world-remake-3/sol/hill-lods-1`), or the two draw the archive's hills in the remade world. The
footprints he asked for are ADR 0200's *On the remade sheets*. The same day he gave the terrain made anew in
November its defaults back in the launcher ("Yes, restore them": no build since `390cfee8` had flown them by
default) and accepted every other group of the night as flown; the launcher's entry for the flight build
that carries them names the roots.
