# ADR 0102: The dressing's props break, read from the simulation

- Status: **Built**, 2026-10-25, item 10 of
  the remaining tasks; unflown. Contact (a Mech or
  a vehicle topples a tree, flattens a shrub or a tuft, breaks a small
  rock), the weapons' breaks (sections 6 to 10: a tree burning,
  splintering into a stump, its branches and splinters), the rocks
  (section 11), the shrubs burning or shredded (section 12), and their
  sounds. No `RULE` version: the breaks are drawn
  from what the simulation already says and reach nothing it reads.
- **Amended 2026-11-09** (round fourteen, the owner's note after flying
  round thirteen): a laser no longer tints a detail rock's chunks; a
  street prop's still glow. See
  [the amendment](#amendment-2026-11-09-no-red-hot-tint-on-a-detail-rock-a-laser-shatters).
- **Amended again 2026-11-09** (round fifteen, the owner after flying
  round fourteen: "Yes, take it off them too"): nor a street or roof
  prop's; one lever, `MERCS_LASER_SHATTER_GLOW=on` (or its first name,
  `MERCS_LASER_ROCK_GLOW=on`), brings both back. See
  [the second amendment](#amendment-2026-11-09-round-fifteen-no-laser-tint-on-a-street-props-chunks-either).
- The owner's decisions: his note of wave 5 (design review notes,
  lines 945-951: "I'd like to make small detail objects (trees, rocks, etc)
  destructible (destroyed via mech contact or weapon fire)"), and this
  session's question round (2026-10-25):
  - **Scope**: the dressing's props, in the presentation. The archive's own
    trees (`S_BTREEA`, 62 copies on the wol maps) are already destructible
    statics that weapon fire brings down to a stump (ADR 0079).
  - **What breaks a prop**: any Mech's contact, ground vehicles' contact,
    and weapon impacts.
  - **A tree** topples, pivoting at its foot, away from what hit it. "If
    it's hit by an energy weapon (laser, or flamer) it should also burst
    into flame and burn as it topple over, eventually buring up on the
    ground. If hit by a missile, autocannon, gauss rifle or PPC, it should
    splinter out and scatter to bits at the trunk."
  - **Rocks shatter, shrubs and tufts flatten.**
  - From the first stills: the fall's speed (about two seconds for a
    ten-metre tree), its 85° rest and its direction approved; "perhaps the
    fall speed can be influenced by the speed at which the mech or vehicle
    that runs into it is moving? for falls caused by weapon fire, the
    approximate 2 seconds default should be fine."
  - His sound, `assets/sounds/tree_fall.ogg`: "pitched up and sped up a
    little bit for smaller trees and pitched down a bit and slowed down for
    big trees perhaps"; and "We should probably move the thunder sound
    effects into the sounds directory as well."
  - The sound and a fast push: "speed up the sound when a fast mech knocks
    a tree over, but for larger trees, keep the pitch low, for smaller
    trees, the pitch can be higher."
  - The weapons: "it should require a few hits from the MG to splinter the
    tree. Not many though. A single small laser hit sets a tree burning,
    but perhaps doesn't knock it down, hitting it with the small laser a
    second time knocks it down as well, wereas a medium or large laser hit
    sets it on fire and knocks it down in one hit." A shot breaks only
    what is within a short reach of where it lands (agreed).
  - The burn's look approved from the stills. The splinters: "there should
    be branches and wood splinters sent off it all directions, broken off
    from the tree itself when it's hit"; then "60 seconds and then sinking
    sounds fine ... if the debris is outside of the player's field of view
    for greater than 15 seconds, it can then also be culled"; and the
    stump: "Yes, if we can have it, I'd like to have the stump option as
    well please."
  - The rocks: "machine guns take a few hits (three or four) to break
    rocks, sparks on all hits. lasers (all types) break rocks, but also
    make them glow as they break up. chunks thrown a short distance by
    small lasers, chunks thrown far by large lasers"; a Mech's contact
    breaks small rocks; the chunks stay where they settle, under a puff of
    dust. From the stills: "The glow orange is fine, however I'd reduce
    it's intensity to less than half"; the sound, from the archive's,
    "SMLEXPL2-307.wav played at double speed at it's standard pitch (plus
    or minus 5%) and volume reduced should be ok."
  - The shrubs: "lasers and flamers should set the shrubs burning and heavy
    weapons fire should shread them. Grass tufts still only flattening is
    fine."

## Context

The dressing's shrubs, trees, rocks and tufts
([ADR 0050](0050-world-dressing.md)) are drawn only: no collider, nothing
in `mercs-sim` or `mercs-app`, a per-machine graphics option off by
default, Enhanced and the GPU world renderer only. Each frame rebuilds every
drawn copy's transform (`dressing::select`), so a broken prop is a
different transform, with no change to the device or the library.

## Decision

1. **Presentation only.** After each simulation step the client hands the
   dressing every live actor's collision box (`Client::break_props`): the
   player's from `runtime.mech`, the rest from `runtime.ai`
   (`runtime.actors` is only where they spawned), each box the simulation's
   own `ActorVolume`, turned with its heading. A destroyed actor breaks
   nothing; a flyer's box is above the props. Nothing is written back:
   replays, the soak, the fight suites and a recording are the same with
   the dressing on or off, and a replay breaks the same props because it
   drives the same actors.
2. **The test** (`Dressing::touch`, `dressing/breakage.rs`): a body is
   tested again only once it has moved 20 units; against the trees, shrubs
   and tufts in the 100 m squares its box reaches (an index of the cells
   made at the first test); a tree breaks when the box meets its trunk
   (40 units at the copy's scale), a shrub or tuft when the box meets half
   its spread, and the heights overlap. **A prop breaks once**, however
   many steps a body stands in it.
3. **A tree topples** away from the body (from its feet to the tree's foot,
   along the ground), turning about the horizontal axis across the fall
   through its foot, like a rod pushed over: `lean = 85° × (0.2u + 0.8u²)`
   over its fall, then a small rebound off the ground that dies away; it
   lies at 85° for the rest of the mission, a crown holding the trunk off
   the ground. **The fall** is `0.5 √metres + 0.6` seconds (2.2 s for a
   ten-metre tree), **times the body's pace**: the body's speed along the
   ground, measured by the client from its own positions step to step and
   smoothed over about ten steps, gives `√(10.9 / speed)`, the speed held
   between 4 and 30 m/s, so the review's walk the owner approved (6 units a
   step, 10.9 m/s) keeps its fall, a 98 kph run brings the tree down in 0.6
   of it, a nudge in up to 1.65. A weapon's fall will take the default. A
   fallen tree is drawn as its mesh, never its card (which faces the eye
   upright), and does not sway; its shadow falls with it (the shadows draw
   through the same selection).
4. **A shrub or tuft is pressed** to a quarter of its height in a fifth of
   a second, and stays so, without sway.
5. **A tree's fall is heard** (`dressing/fall_sound.rs`): the owner's
   `tree_fall.ogg`, 2.9 s, a crack at its start and the crash at 2.3 s,
   started as the tree breaks, from its foot. **Its pitch by the tree's
   size**: one rate, the default fall of a tree of its height against the
   crash's time, held between 0.75 and 1.35 (5 m ×1.34, 10 m ×1.05,
   15 m ×0.91, 20 m ×0.81). **Its tempo by the fall**: stretched in time at
   its own pitch (WSOLA: 1,024-sample Hann frames every 512, each shifted
   up to 256 to match what followed the last) so the crash lands with the
   tree at any pace, held between 0.7 and 2.0 in steps of 0.05, each made
   once. The fight's distance law (full level to 30 m, none past
   300 m) from the listener, the host's pan, on the project's own three
   voices shared with the thunder. **The project's own sounds share one
   folder**: `assets/sounds` (the bundle `bundled::SOUNDS`, `sounds/`
   beside a copied exe, `MERCS_SOUNDS`), the thunder moved there from
   `assets/thunder` (`MERCS_THUNDER_SOUNDS` is gone).
6. **What a shot does** (`breakage::Weapon`), by the projectile's weapon
   type and, among type 5, whether it falls (the machine gun; the AMS
   falls too, and no shipped Mech carries one): a large or medium laser
   (types 0, 1) or a flamer (8) sets a tree burning and topples it; a small
   laser (2) sets it burning, and its second hit topples it; a machine gun
   splinters it at its third hit; an autocannon (5, flat), a PPC (6), a
   gauss rifle (7) or a missile (3, 4, 9, 10) splinters it at once; a NARC
   (12) breaks nothing. A weapon's tree falls at the default pace, along
   the shot, or away from where a shot landed beside it. A tree already
   down that a laser or flamer hits catches fire.
7. **Which shots** (`Client::shoot_props`): the simulation now keeps the
   step's impacts for the presentation (`MissionRuntime::step_impacts`,
   cleared each step as `player_hits` is; the fingerprint and the replay
   hash do not read it). The client notes each shot in flight before a
   step and follows it to where it is, or to where it struck: **a shot's
   path passes a trunk** within its reach (50 units, 80 for a missile, a
   PPC, a torpedo or an Arrow IV, beside the trunk's 40) between its foot
   and three quarters up; **a landing reaches** a prop within its weapon's
   splash (80 units for a small laser, 120 a medium, 150 a large, 50 a
   machine gun, 150 an autocannon or a gauss slug, 200 a flamer, 250 an SRM
   or a PPC, 300 an LRM, 400 a torpedo, 600 an Arrow IV), and presses the
   shrubs and tufts in it. **The shot flies on**: the props have no
   collider, so a bolt that fells a tree still strikes what is behind it.
   `MERCS_TREE_BREAK_TRACE=1` says each tree a shot hits and what came of
   it.
8. **A burning tree** (`breakage::burn_at`): two of item 9's fire plumes
   along its trunk, at two fifths and seven tenths of its height as it
   leans, sized by the tree; flames growing over 2 s, full to 22 s, down by
   28 s; one smoke plume from its middle to 43 s. It chars to 16% of its
   colour over 10 s and is consumed (its coverage thinned to nothing)
   between 12 and 24 s, then not drawn. Its fire lights the ground round
   it, flickering, as the plumes' fires do (`plumes::fire_light`, shared);
   the newest six burning trees light the scene, after every other light.
   `MERCS_PLUMES=off` leaves the flames out. (Since ADR 0122's part three
   the flames stand full to 28 s and go out there as a wreck's fire does,
   their smoke living on; `MERCS_FIRE_END=shrink` brings back their dying
   down.)
9. **A splintered tree's burst** (`dressing/splinters.rs`): 48 splinters
   and 8 branches for a heavy weapon, half as many for the machine gun's
   last hit. A splinter is a six-sided stick made in code
   (`splinters::chip_mesh`, the last of the uploaded meshes), 0.5 to 1.7 m
   long and 4 to 10 cm thick, in the tree's bark at 1.8 times its
   brightness (split wood is pale); a branch is the tree's own level 1 at a
   fifth to a third of its size, from the crown's edge. Each flies any way
   along the ground, leaning up (splinters at 10 to 25 m/s, branches at 6
   to 13) and pushed along the shot, tumbling; falls to the tree's ground;
   settles flat over a quarter second; lies 60 s and sinks away over 3 s.
   Stateless: placed by the burst, its number and the clock alone. **A
   burst the player has not seen for 15 s is culled for good**
   (`Dressing::saw`, from the views the player sees, not the shadows').
10. **The stump**: a splintered tree breaks where it was hit (the shot's
    height on the trunk, between a tenth and three fifths of the tree, or
    a third up for a shot that landed beside it; `Break::cut`). It is
    drawn twice from its one mesh: the stump upright, kept below the cut,
    and the top kept above it (`ResidentInstance::keep`, a band of the
    mesh's own heights; the instanced shader discards outside it, in its
    colour and its shadow passes, after its maps are read; every other
    copy keeps all heights). The top falls as a tree of its own length
    would, pivoting at the break, its broken end sliding off the stump to
    the ground as it comes down (`splinters::top_rows`). Six splinters
    stand jagged round the stump's rim and four hang from the top's broken
    end (`splinters::spikes`).
11. **A rock shatters** (`dressing/rubble.rs`): a machine gun's fourth
    round (each round throwing seven glowing sparks that die in a third of
    a second), any laser, an autocannon, a gauss rifle, a PPC or a missile;
    a flamer or a NARC does not; and a Mech's or a vehicle's contact, for a
    rock under a metre tall **or shorter than the body's own box**
    (`rubble::contact_breaks`; 2026-11-23, the owner's checklists 24 and
    29: "the mech just walks through them and the rocks remain there [...]
    They should break when stood on as well", "Likely impacts other solid
    props too (ice crystals, bones)": the libraries' boulders, ice
    clusters, shards and ribcages stand 1.1 to 5.2 m, so under the first
    rule alone none of them broke underfoot). The rock is gone; four to six smaller copies
    of its own model, a third to a half of its size and turned every way,
    are thrown along the push and every way about it (3 m/s from a small
    laser, 6 a medium, 10 a large, 4 the machine gun's last round, 8 an
    autocannon, gauss slug or PPC, 10 an SRM or LRM, 14 a torpedo or Arrow
    IV, 2 a Mech's contact), tumble, and stay where they settle, under a
    low puff of dust (1.5 s, a smoke plume). **A laser's chunks glow**, in
    a hot rock's orange at 0.4 over their lit colour, cooling to a third in
    1.2 s (`ResidentInstance::glow`, added by the instanced shader before
    the fog; every other copy's is 0). *Since 2026-11-09 no chunks take
    it, a detail rock's (round fourteen) or a street prop's (round
    fifteen), but under the lever (the amendments below).*
    They are culled with the bursts,
    once unseen for 15 s. **Heard** as the archive's `SMLEXPL2` (307), made
    once into a copy at twice its speed at its own pitch (the tree fall's
    stretch), played at its pitch give or take 5% by the rock, at half
    volume, by the fight's distance law, on the project's own voices
    (`SoundHost::archive_sound`). The sparks are silent: the ricochets
    `MECRICX1`/`MECRICX2` were offered and not chosen.
12. **A shrub burns or is shredded** (`Breakage::strike_shrub`), struck as
    a rock is (a shot through it, or landing within its weapon's reach): a
    laser or a flamer sets it burning where it stands, through the trees'
    timeline at twice the pace (one fire plume over its middle, half a
    tree's light; charred and consumed by about 12 s); a missile, an
    autocannon, a gauss rifle or a PPC shreds it at once, a machine gun at
    its second round: it is gone, its fire with it, in a burst of 16 twigs
    (15 to 45 cm) and 5 leafy pieces of itself (a third to a half of its
    size), thrown 2 to 8 m/s so they land within a few metres, lying and
    culled as a tree's burst. A Mech's contact still presses it flat, and a
    grass tuft still only flattens.

## The review

`--probe tree-break-review <scene>` (named only; the launcher's
`-ProbeName tree-break-review`) walks the scene's first AI Mech through the
nearest tree at least 6 m tall on the ground, from 15 m short of it to
10 m past it, at `MERCS_TREE_BREAK_PACE` units a step (6), and writes a
frame every `MERCS_TREE_BREAK_EVERY` steps (45) from the player's cockpit
35 m to the side; it passes when the tree broke, and says at which step,
at what pace and why. `MERCS_TREE_BREAK_MODE=fire` has the player fire a
volley at it from 40 m instead; `struck:<type>` (`5m` for the machine
gun) hands the dressing one shot of that weapon type through the trunk
(`MERCS_TREE_BREAK_HITS`, `_AGAIN`, `_TICKS` for more and longer). The
owner's stills are on the share, `imports/remake/world/item10/`
(`v1-contact`, `v2-pace`, `v4-volley`, `v6-laser-burn`,
`v10-missile-splinters`, `v11-stump`, `v13-rocks`, `v15-shrubs`,
`sound-preview`: the
fall sound at four sizes, resampled as the mixer plays it, and
`rock-sounds`: the archive's candidates, with `as-played`).
`MERCS_TREE_BREAK_TARGET=rock` aims at a rock under a metre tall instead
(`shrub`, a shrub; the review then also passes when its target caught fire),
and `MERCS_TREE_BREAK_SIDE` sets the camera's distance to the side.

## Evidence

- bet1scn1, a Commando through a 10.4 m tree: broken at step 201 of the
  walk, pace ×1.00; at 15 units a step, broken at step 81, pace ×0.60.
- **Nothing broken draws as before**: bet1scn1's self-test with the
  dressing on, 16 of 16 frames identical in RGB to `385a1f1d`'s exe, at
  the contact step and again with the weapons, the burn, the bursts and the
  instance's `keep` band; the must-differ control
  (`MERCS_TEXTURE_FILTER=nearest`) changes 14. The self-test's views draw
  few props (at most 69 a view), so the check is thin; the arithmetic of
  an unbroken copy's transform is unchanged.
- A Timber Wolf's volley at a tree from 40 m (the trace): a machine gun
  round hit it first (one of three), an LRM splintered it; the lasers,
  from their own mounts, passed a tree 7 m aside, the medium setting it
  burning and down; the LRMs' spread passed a third.
- The scatter's placement digest is unchanged (`64281fe7de87b5d0` on
  bet1scn1).

## Amendment (2026-11-09): no red-hot tint on a detail rock a laser shatters

Built 2026-11-09 (round fourteen, lane rock-glow), unflown. The owner,
after flying round thirteen's build: "I've also decided that the 'red hot
glow' tint that we apply to detail rocks when they're shot and shattered
with lasers reads a bit strangely, so we'll remove the colour change on
them when hit with lasers I think."

- **A laser shatters a detail rock as any other weapon does**: the rock is
  gone, its four to six chunks are thrown as hard as before (3 m/s a small
  laser, 6 a medium, 10 a large), tumble and settle under the same dust,
  heard as before; **their colour is the rock's own**, with no glow
  (`rubble::rock_glows`, chosen at the rock's strike in `dressing.rs`;
  section 11's glow is now a street prop's only).
- **Only the detail rocks.** A street or roof prop that shatters
  (`urban::strike`, `Style::Shatter`: every kind with no wreck that does
  not topple) still takes `rubble::glows`, so a laser's chunks of a bin, a
  bench or a barrier glow and cool as section 11 says. Whether they should
  lose it too is a question for the owner (round fourteen's questions,
  rock-glow 1; he answered yes, the amendment below). Trees, shrubs and the desert's snags never took this glow:
  a laser sets them burning (sections 6 and 12).
- **The lever** `MERCS_LASER_ROCK_GLOW=on` (`rubble::ROCK_GLOW_LEVER`, read
  once) brings the old tint back on detail rocks for a run, the stills'
  control; off by default.
- **Enhanced only**: Classic's look draws no dressing
  (`dressing::classic_look`, pinned by
  `the_classic_look_draws_no_dressing_whatever_its_mechs_and_fan`), so a
  Classic flight never had the tint and is unchanged.
- Presentation only, no `RULE`: nothing the simulation reads.

**Evidence.** `dressing::urban::tests::a_laser_glows_a_street_props_chunks_and_not_a_rocks`:
each laser (types 0 to 2) leaves a rock's chunks at glow 0, the lever
gives it back, and a bin the same laser shatters still glows; no other
weapon glows a rock, lever or not. Stills from the release client at
`a6284668`, `--probe tree-break-review bet1scn1` with
`MERCS_TREE_BREAK_TARGET=rock`, `MERCS_TREE_BREAK_MODE=struck:0` (one
large laser's shot), `MERCS_TREE_BREAK_SIDE=8`, `MERCS_TREE_BREAK_EVERY=15`
and `MERCS_JOYSTICKS=off`, the default against the lever on: a 1.0 m rock
shattered at tick 31 in both; the frames before the shot are identical in
RGB; 15 steps after it (`break-045.png`) 127,556 pixels differ, the
chunks' mean colour (73, 73, 63) by default against (145, 104, 70) with
the old tint, the dust drawn in both. The runs and the side-by-side
are in `<lane-scratch>\rock-glow\stills\` (`bet1-llas-default`,
`bet1-llas-old`, `pair-break-045.png`).

## Amendment (2026-11-09, round fifteen): no laser tint on a street prop's chunks either

Built 2026-11-09 (round fifteen, lane prop-glow), unflown. The owner,
after flying round fourteen's build, to "The laser's glow on the city's
street and roof props too?": "Yes, take it off them too."

- **A laser shatters a street or roof prop as any other weapon does**:
  every kind that shatters (`urban::strike`, `Style::Shatter`; on bet1
  the bins, benches, hydrants, wheel stops, crates, barriers, sandbags,
  fountains, planter boxes, huts, and the roofs' cowls and skylights) is
  gone into chunks thrown, tumbling, settling and heard as before, **in
  the prop's own colours over the rock's**, with no glow. Section 11's
  glow is now no chunk's.
- **One rule for both**: `rubble::shatter_glows(weapon_type, lever)`
  (round fourteen's `rubble::rock_glows`, renamed) is chosen at the rock's
  strike in `dressing.rs` and in `urban::strike`'s `Style::Shatter` arm.
  `rubble::glows` (the lasers, types 0 to 2) is the old rule, read now
  only through it.
- **The lever**: `MERCS_LASER_SHATTER_GLOW=on` (`rubble::SHATTER_GLOW_LEVER`)
  brings the old glow back on rocks and props alike for a run; its first
  name, `MERCS_LASER_ROCK_GLOW=on` (`rubble::ROCK_GLOW_LEVER`, the owner's
  checklists), does the same. Either `on` turns it on; read once
  (`rubble::shatter_glow_lever`); off by default.
- **Nothing else changes.** The glow path's only writers are these two
  sites: a body's contact never glowed (`urban::strike`'s `By::Body`, the
  contact-broken rock in `dressing.rs`), nor any weapon but a laser (a
  flamer is type 8, a machine gun 5); a Mech's own pieces, its blasts'
  sparks and the machine gun's sparks off rocks are `debris.rs`'s and
  `rubble::Spark`'s, which never read this. Trees, shrubs and snags burn
  as before.
- **Enhanced only**, as before: Classic's look draws no dressing
  (`dressing::prepare` returns none under `classic_look`).
- Presentation only, no `RULE`.

**Evidence.** `dressing::urban::tests::a_laser_glows_neither_a_rocks_chunks_nor_a_street_props`:
each laser leaves a rock's chunks and a bin's at glow 0, the lever gives
it back, no other weapon nor a body's contact glows them;
`a_bin_shatters_into_chunks_of_its_size` takes the lever's word for its
laser. A review instrument: `--probe tree-break-review` takes
`MERCS_TREE_BREAK_TARGET=prop`, the nearest street prop that shatters,
its kind's name holding `MERCS_TREE_BREAK_PROP` (`Dressing::street_shatters`).
Stills from the release client built from this change, `bet1scn1` with
`MERCS_TREE_BREAK_TARGET=prop`, `MERCS_TREE_BREAK_PROP=bin`,
`MERCS_TREE_BREAK_MODE=struck:0` (one large laser's shot),
`MERCS_TREE_BREAK_SIDE=6`, `MERCS_TREE_BREAK_EVERY=15`, the default
against `MERCS_LASER_ROCK_GLOW=on`: a 1.0 m green bin shattered at tick
31 in both; the frames before the shot are identical in RGB; 15 steps
after it (`break-045.png`) 14,499 pixels differ, the chunks' mean colour
(42, 47, 41), the bin's dark green, by default against (129, 84, 49)
with the old tint. At `break-090.png` the chunks differ as before and
the cockpit's moving tactical map differs between the runs. The runs and
the side-by-sides, cropped 1:1, are in
`<lane-scratch>\prop-glow\stills\` (`bet1-bin-default`,
`bet1-bin-old`, `pair-break-045-crop.png`, `pair-break-030-crop.png`;
`still.sh` and `pair.py` beside them make them).
