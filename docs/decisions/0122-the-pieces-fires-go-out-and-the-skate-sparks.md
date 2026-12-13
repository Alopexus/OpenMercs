# ADR 0122: The brands', the flamers' and the map's fires go out as a wreck's does; a skating Mech's soles throw sparks and light

- Status: **Built**, 2026-11-02, the fleet's `fx-fires` lane (parts one
  and two; the owner flew part one: "Much better. Good."); part three
  2026-11-03, the fleet's `fires-out` lane; its amendments 2026-11-04
  (`flamer-smoke`, a Mech's smoulder) and 2026-11-05 (`flamer-place`, a
  flamer's fire on a Mech where it struck; `flamer-classic`, the same for
  Classic's card, and Classic's flamer sheet a flame's colour;
  `flamer-net`, a fire riding every pilot's Mech on a server), unflown.
  **Three Enhanced departures** in the presentation group of
  [ADR 0019](0019-the-ruleset-switch.md). Classic draws none of the
  three: under Classic's look there are no brands, no ground fires, no
  flamers' plumes, no dressing and no atmospherics. **Two Classic
  corrections**, the owner's (part three's third amendment): Classic's
  flamer card on a Mech drawn where it struck, and the sheet under a
  flamer's stream orange, not the original's teal. No `RULE` version:
  nothing here reaches the simulation.
- **Part three's fourth amendment** (2026-11-05, the fleet's `flamer-net`
  lane, unflown) is the exception: a correction of the simulation in a
  net game, **both presets**, the original's own rule. A flamer's fire
  rides every pilot's Mech on a server, not pilot 0's alone. Single player
  has pilot 0 alone and does not move; no `RULE` version and no wire
  change (protocol 22 still).

## Part one: the brands' ground fires go out instead of shrinking

The owner (2026-11-02), after flying ADR 0118: "the main wreck flame is
doing this properly now, but all of the little chunk fires that blow off
the main wreck are still shrinking rather than going out. We need to fix
those ones too."

### Context

Those fires are the **brands' ground fires** (`debris.rs`,
`Blast::ground_fire`, item 13 of the round of four): every explosion
throws burning brands (a Mech's death blast the most, each pop of a
burning wreck two), and one brand in `GROUND_FIRE_SHARE` (0.3) starts a
small fire where it lands, item 9's fire 1.2 to 2.2 m across, burning 5
to 10 s. Each was drawn as a plain `PlumeKind::Fire` scaled by
`min(t / 0.8 s, (burns - t) / 0.8 s, 1)`: over its last 0.8 s the whole
fire, flames and smoke, **shrank to nothing**, and its smoke was gone with
it. They were drawn from their blast, so one still burning when its blast
was let go (`EXPLOSION_SECONDS`, 21 s) was cut off at once.

The wreck's fire itself (ADR 0118) and the brands' flames in flight (a
streak thinning as the brand cools, never to nothing) were already right.

### Decision

1. **Each ground fire is a `GroundFire`** (`debris.rs`): the same place,
   size, seed, catching and burn as before, in ticks, from
   `Blast::ground_fire_out`. It catches over `GROUND_FIRE_EASE` as before
   and then stands **full size to its end**, going out exactly as a
   wreck's fire does: the plain `PlumeKind::Fire` until 2 s before its
   end, then `PlumeKind::FireOut(out)`, whose flames thin out over the
   last second and whose smoke is born on for 2.5 s and lives out its 4 to
   6 s (`plumes.wgsl`'s ADR 0118 path, unchanged). ADR 0118's three rules
   are now shared functions (`out_kind`, `out_done`, `out_light`), the
   wreck's fire calling them as before.
2. **Kept past its blast**: a fire still burning or smoking when its blast
   is let go moves to `Debris::ground_fires` and is drawn from there until
   its last smoke is done (at most `MAX_GROUND_FIRES`, 96, the oldest
   going first). A culled blast's go with it, as before.
3. **The light follows the flames**: a main blast's first four lit
   fires light the ground as before, full until a second before the end
   and gone with the last flame (`out_light`), its own and its kept ones.
4. **The same lever**: `MERCS_WRECK_FIRE=shrink` brings back the brands'
   fires as they were, exactly (the old code path, untouched), with the
   wreck's.

### Evidence

- Tests (`debris.rs`): `a_brands_ground_fire_goes_out_where_it_shrank`
  (the same fire as the shrinking one, full size where the old one shrank,
  going out at its burn's end and drawn until its last smoke is done),
  `a_ground_fire_can_outlast_its_blast` (still smoking when its blast is
  let go, so kept on its own), `the_going_out_is_the_wreck_fires` (the
  wreck's fire's going out, now shared, as ADR 0118 had it).
- **Stills** (the 3090, 1280x800): `--probe wreck-fire-review bet1scn1`
  with the fires alone (`MERCS_DEBRIS_COST_OFF=blasts,flames,dust,trails,marks,pieces`),
  a frame every 30 ticks from 4 s to 26 s after the death, this build
  (`out-a`) against `MERCS_WRECK_FIRE=shrink` (`shrink-a`). Before the
  wreck's own fire reaches its end (8.45 s) only the ground fires can
  differ, and they do: from 7.6 s (tick 1380) a cluster left of the
  wreck differs by 800 to 1,500 pixels a frame (more than 8 levels),
  nearly all brighter in `out-a`. At 2x (`fires-out-vs-shrink-c-x2.png`)
  the fire behind the falling piece stands full at 7.8 s where the
  control's has already shrunk; at 8.5 s and 8.8 s the left fire still
  burns, thinning, under its rising smoke column, where the control
  keeps a faint wisp. From 8.45 s the wreck's fire differs as in ADR
  0118. (The frame at 5.1 s also differs, in the dash's tactical display
  alone, as in ADR 0118's pair; and the probe's own verdict prints
  `FAIL` for its mid-jump check, as there, since these runs kill the
  Mech on the ground.)
- **The cost** (the 3090 at 1920x1200, `MERCS_WRECK_FIRE_TIMED=1` with
  `MERCS_SELFTEST_PROFILE=1`, every debris kind drawn, 965 frames from
  4 s to 20 s, four runs in the order new, old, old, new): the GPU's row
  "world: plumes and trails" mean 0.195 and 0.181 ms against 0.176 and
  0.164 ms; every row moved with run order (the frame span 1.946,
  1.867, 1.771, 1.826 ms), so as a share of the frame span the plumes
  are 10.0 and 9.9 % against 9.4 and 9.3 %: about **+0.012 ms**, the
  fires drawn full to their ends and their smoke after. **The GTX 960's
  measurement is owed.**

### Not changed

The flamers' and infernos' fires (`Debris::flamer_fires`, a card's
905 ticks) and the map's fires (the burning trees in `dressing.rs`, the
authored plumes of ADR 0100) still die down. The same path would serve
them: each knows its end ahead (the card's ticks left, the tree's burn),
so each could be a record like `GroundFire` drawn as `FireOut(out)` and
kept until `out_done(out)`; the flamer's needs its records kept past the
card, the tree's past its burn's flames. (Part three, 2026-11-03, does
so.)

## Part two: sparks and light under a skating Mech's soles

The owner (2026-11-02), approving the skate's pose
(design notes, round four, item 1): "All we're lacking
now is the occasional sparks and lighting from the feet during the
skate." Round four's item 4.

### Context

The skate (`mech_gait.rs`, `GaitFrame::skating`) holds a Mech's planted
feet on the ground while the jets push it along: the walk drags the soles
rather than stepping. Nothing showed the drag but the pose. The
atmospherics (`atmospherics.rs`, the four touches' Enhanced effects
around the Mechs) already draw a muzzle's sparks (`PlumeKind::Gauss`
with its height below zero, a short spray of hot points) and light the
ground under a jet's flames.

### Decision

1. **Each dragged sole throws bursts of sparks** (`Atmospherics::scrape`,
   fed each step from the walk's own frame through `main.rs`'s
   `skate_of`: `Gaits::fed`'s `skating`, the feet `down` and their
   `footholds`, and the Mech's velocity): none below 400 units a second,
   rising to 5 bursts a second a sole from 2,800 u/s, each a muzzle's
   spark spray (cone 0.5) thrown back along the drag and 0.6 up, wider the
   faster the drag (55 to 120). A burst's record is kept a second; at most
   64 at once. None while the Mech wades.
2. **One flickering warm light a skating Mech**, midway between its
   dragged soles and 60 over them, reach 1,400, warm (1.0, 0.6, 0.26):
   its strength is the drag's share of full speed times 0.9 by
   `debris::erratic` squared (the flicker), plus 1.4 at a burst fading
   over 0.12 s. The nearest **two** skating Mechs are lit. The light joins
   the frame's point lights after the debris's; it is **not** the
   shadowing light (`shadowing_light`), so it casts no shadow.
3. **Its lever**: `MERCS_SKATE_SPARKS=off` leaves both out (the control).
   The self-test's `MERCS_SELFTEST_SKATE=<from>,<to>` holds the jets with
   the forward jet and no turn between those seconds (a grounded Mech
   skates), and the self-test prints `the skate's sparks N bursts, its
   light M steps`.

**One light, not two.** The owner asked for "lighting from the feet". One
light between the soles costs one point light a skating Mech rather than
two and, at a reach of 1,400, it lights the ground round both soles (the
stills below). A light a sole is his call.

### Evidence

- Tests (`atmospherics.rs`): `a_skating_mechs_soles_throw_sparks_by_speed`
  (now and then, more the faster the drag, none below the least speed;
  from the soles, back along the drag and up, a muzzle's sparks; none in
  the water, none with the lever off), `the_skate_lights_the_soles_the_nearest_two`
  (one light between the dragged soles, flickering and flashing at a
  burst, the nearest two skating Mechs lit, none when the skate stops).
- **The self-test skates** (`--selftest bet1scn1 --mech catapult`,
  `MERCS_MECH_GAIT=planted`, `MERCS_SELFTEST_SKATE=1.2,<end>`): over a
  4 s run the Catapult travelled from (14,744, 74,126) to (8,327, 73,185),
  about 6,500 units, and printed `the skate's sparks 25 bursts, its light
  462 steps` (a 3 s run: 15 bursts, 280 steps); with
  `MERCS_SKATE_SPARKS=off` 0 and 0. The simulation's fingerprint is the
  same either way (`0xb5362f18808a5061` at 4 s, `0x97c2aba767194410` at
  3 s): nothing here reaches it. The run's held turn before the window
  must turn the Mech (`MERCS_SELFTEST_HELD=1,0.5,0,0`): the self-test
  asserts the player turned, and a run held at no turn panics there.
- **Stills** (the 3090, 1280x800, the HUD off, the chase still at the
  run's end, mid-skate; on against off): at 4 s, 252 pixels brighter by
  more than 8, the sparks, flung back from both soles toward the camera
  (`skate-4h-chase-diff.png`), and about 32,000 pixels brighter by 1 to
  8, the light on the ground round the soles and on the legs
  (`skate-4h-soles-on-off-diffx16.png`, the difference 16 times); at
  3 s, caught at a burst's flash, 125,422 pixels brighter (2,625 by more
  than 8), the ground lit face by face round the soles and the insides of
  the legs lit from below (`skate-3h-soles-on-off-diffx16.png`). No
  pixel is darker in either. In daylight the steady light is faint; the
  flash is what shows.
- **The cost** (the 3090 at 1280x800, `MERCS_SELFTEST_PROFILE=1`, the 4 s
  run, 240 frames, skating from 1.2 s, four runs on, off, off, on): the
  GPU's row "interior: opaque (lights per fragment)" mean 0.177 and
  0.178 ms against 0.173 and 0.173 ms (**+0.004 ms**, the one light);
  "world: plumes and trails" 0.013 ms in all four; the frame span 1.084
  and 1.085 against 1.079 and 1.076 ms. **The GTX 960's measurement is
  owed.**

## Part three: the flamers' and the map's fires go out too

The night's question 7 (2026-11-02): "The flamers', brands' and the
map's fires still shrink at their ends. Should they go out like the
wreck's, once you have flown the wreck's?" The owner: "Likely yes. I'll
let you know what I think once I've flown the new version and we'll
decide from there." Built 2026-11-03 by the fleet's `fires-out` lane,
on by default with a lever for today's end, for him to compare in
flight; unflown.

### Context: every fire the client draws, by where it comes from

| Fire | Where it is drawn | Its end before | Burns out in a mission? | Where it appears |
| --- | --- | --- | --- | --- |
| A wreck's fire | `debris.rs`, `WreckFire` | goes out (ADR 0118) | yes | wherever a Mech or vehicle dies |
| A brand's ground fire | `debris.rs`, `GroundFire` | goes out (part one) | yes | round every explosion that throws brands |
| **A flamer's or an inferno's fire** | `debris.rs`, effect 10's card | **shrank** over its last 0.6 s | yes | wherever a flamer or an inferno strikes |
| **A burning tree or shrub** | `dressing.rs`, `Dressing::fires` | **shrank** from 22 s to 28 s (a shrub at twice the pace) | yes | every dressed map with trees (the 68 maps but the Solaris arenas and the space station), struck by a laser or a flamer |
| **A burnt street wreck** (a car, a container, a tank, a cabin, a tent) | `dressing.rs`, `Dressing::fires` | **shrank** as a tree's | yes | the city's street props: `bet1scn1`, `bet2scn1`, `bet4scn1` under `MERCS_DRESSING_URBAN` |
| An authored fire card's plume (`A9FIR*`, ADR 0100) | `plumes.rs` | none: it stands the whole mission | no | the scenes that author one |
| The original's cards (Classic) | the recovered cards | as the original | as the original | Classic draws them unchanged |

Three of them shrank. **The flamers and infernos** share effect 10 (its
card "impact, flamer and inferno"; ADR 0092: `cInfSRM` and `cInfSSRM`
select the same impact as the flamer). Nine of the 108 scenes field a
flamer (a Flashman each: dou1, gra3, gra5, iva2, sig3, sig4, sol5, spa2,
spa3, ADR 0092's census); no placed actor carries an inferno, but the
player can mount either anywhere. **The simulation sets the card's life
by what it struck** (`mercs_sim::effects::spawn_on`, the spawner's
`0x10011EA8`): on a Mech it rides the Mech for the record's 905 ticks
(5 s); on the ground or a building it burns where it fell for
`UNANCHORED_FIRE_TICKS`, 181 ticks, one legacy second. Before, a ground
fire stood full for 0.4 s and shrank away over the next 0.6 s, a flicker;
a Mech's stood full until its last 0.6 s. The client draws both on the
ground under the card.

### Decision

1. **A flamer's or an inferno's fire is a `FlamerFire`** (`debris.rs`),
   kept by its card's generation: catching over `FLAMER_FIRE_EASE` as
   before, then full size until its card ends, going out there by the
   shared `out_kind` (the plain fire until 2 s before its end, then
   `FireOut(out)`), and kept past its card until `out_done` (its last
   smoke). Its light (the first `FLAMER_FIRE_LIGHTS`, 3) follows
   `out_light`; one gone dark takes no light. A card cut short goes out
   the tick it went. At most `MAX_FLAMER_FIRES` (96) are kept, the oldest
   gone out going first: a stream on the ground lays a fire a blob, each
   now smoking some nine seconds after its one second.
2. **A burning tree's, shrub's or street wreck's flames**
   (`dressing.rs`, `flames_at`, through `debris::map_fire_out`) catch as
   before (`BURN_GROW`), then stand full size where they died down and go
   out at `BURN_OUT` (28 s; a shrub's 14 s), the tick the old flames
   reached nothing, drawn until their last smoke is done. Their lights
   follow `out_light`. The tree's and the wreck's own smoke plumes, which
   rise as the flames die and thin away by `BURN_SMOKE`, are unchanged.
3. **The lever** `MERCS_FIRE_END=shrink` (`debris::FIRE_END_LEVER`)
   brings back both as they were, by their old code, exactly. It is apart
   from `MERCS_WRECK_FIRE`, which keeps the wreck's and the brands' fires;
   both set to `shrink` give every fire as before ADR 0118. The debris
   and the dressing each say which at load.

### Evidence

- Tests: `a_flamers_fire_goes_out_at_its_cards_end` (`debris.rs`:
  catching, full size to its card's last tick, going out there, kept
  where it was and dropped once its last smoke is done; a card cut short
  goes out when it goes; at most 96 kept, the oldest gone out first) and
  `a_map_fire_goes_out_where_it_shrank` (`dressing.rs`: for a tree and a
  shrub, the lever's flames the old ones exactly; catching as before; full
  size where the old ones are under a quarter, going out at the tick they
  reach nothing; unlit once the last flame is out; drawn 1,540 ticks on).
- **Stills** (the 3090, 1280x800, this build against
  `MERCS_FIRE_END=shrink`, the new on the top row of each strip), in
  `<lane-scratch>\fires-out\sheets\`:
  - `flamer-ground-strip.png`: `--probe debris-review bet1scn1` with
    `MERCS_DEBRIS_REVIEW_WEAPON=FLAMER`, one blob on the ground 20 m
    ahead (it lands 0.65 s after the shot and burns 181 ticks), 1.2 s to
    7 s after the shot. The old fire is small by 1.45 s and gone by
    1.55 s; the new stands full to 1.65 s, thins to 2.1 s, and its smoke
    column rises and thins away to 5.5 s. The frames are the same bytes
    again by 9.5 s.
  - `flamer-mech-strip.png`: the same with
    `MERCS_DEBRIS_REVIEW_TARGET=mech`, the blob on the Commando (its card
    rides it 905 ticks), 3 s to 9.5 s. The same until its last moments;
    at 5.3 s the old has shrunk to a lick where the new stands full,
    thinning to 5.8 s; its smoke rises mostly behind the Mech.
  - `tree-strip.png`: `--probe tree-break-review bet1scn1` with
    `MERCS_TREE_BREAK_MODE=struck:8` (one flamer shot through a 10.4 m
    tree's trunk; it falls burning), a frame every 30 ticks from 25.4 s
    after it caught. The new burns full to 27.7 s and is out by 28.2 s,
    under a thicker column; the old has shrunk to two licks by 26.8 s.
    Its smoke column then lives on, the frames the same bytes again from
    37.6 s. The fire's light, full until its last second, lights the
    whole ground round it more than the old dying one (about 490,000
    pixels differ a little from 25.4 s).
  - `shrub-strip.png`: the same with `MERCS_TREE_BREAK_TARGET=shrub`
    (a 1.6 m shrub, its burn at twice the pace), from 11.9 s: the new
    full to 13.8 s, thinning at 14.1 s, out by 14.4 s, smoke after; the
    old shrinking from 11.9 s.
  - The street wrecks' fires are drawn by the same `flames_at` as the
    trees' (pace 1); no still of them was taken.
- **The cost** (the 3090 at 1920x1200, the debris review's cost run with
  the projectiles' volleys, `MERCS_DEBRIS_REVIEW_COST=1
  MERCS_DEBRIS_REVIEW_COST_FIRE=1 MERCS_SELFTEST_PROFILE=1`: three
  Mechs killed 30 m ahead, six missile salvos, and every quarter second
  for 3 s a volley with five flamer blobs among them, 360 frames; four
  runs in the order new, old, old, new): the GPU's row "world: plumes
  and trails" mean 1.759 and 1.735 ms against 1.682 and 1.678 ms (p95
  2.641 and 2.579 against 2.551 and 2.529); the frame span 3.618 and
  3.577 against 3.525 and 3.520 ms; the lit rows unchanged (0.300 and
  0.298 against 0.298 and 0.297). About **+0.07 ms**, the flamers' sixty
  fires standing full and smoking on. The trees' fires add a few seconds
  of one fire's plume each; not timed apart. **The GTX 960's measurement
  is owed.**

### Not changed

The authored fire cards' plumes (they stand the whole mission), Classic
(the original's cards), and the trees' and street wrecks' own smoke
plumes.

## Part three's amendment: a Mech smoulders after a flamer's fire on it goes out

The owner, 2026-11-04: "The flamer's fire on a mech can keep smoking for
a little while after it goes out." Built by the fleet's `flamer-smoke`
lane (round five); unflown.

### Context: why a Mech's fire left no smoke

A flamer's card on a Mech rides it (`effects.follow`, the Mech's feet),
and the client draws its fire on the ground under it (`height_below`).
The fire's own smoke (`plumes.wgsl`, `FIRE_SMOKE_FROM` 0.25 of the
fire's height to `FIRE_SMOKE_RISE` 1.2 more, about 160 to 940 units
over the feet) therefore rises at the Mech's centre, inside its body,
and the body hides it. A blob on the ground stands in the open, so its
column is seen (part three's `flamer-ground-strip.png`). The stills
below confirm it: `fleet/main`'s client shows nothing over the Mech
once its fire is out.

### Decision

A Mech whose flamers' fires have all gone out **smoulders**
(`debris.rs`, `MechSmoulder`, kept by `keep_smoulders` from the kept
`FlamerFire`s, each now carrying its card's `anchor`):

- From the tick its last riding fire goes out, for
  `MECH_SMOULDER_SECONDS` (4 s), a puff every `TRAIL_STEP` (0.06 s) where
  the Mech then is (`smoulder_place`: pilot 0 or the AI Mech the
  anchor names), at `MECH_SMOULDER_HIGH` (1.0) of its hit box's height
  over its feet (its body origin where no box was measured).
- Each puff is the strike puff's grey (`MECH_SMOULDER_GREY` =
  `PUFF_GREY`), covering `MECH_SMOULDER_COVER` (1.0) times
  1 - (time since going out) / 4 s, so the last puffs are thin, to
  nothing; each rises `MECH_SMOULDER_RISE` (140 units/s), swells from
  `MECH_SMOULDER_SIZE` (160) to 4 times that and thins away over
  `TRAIL_SECONDS` (2.5 s). Smoke is seen for about 6.5 s after the
  flames.
- A fire caught on it again stops the puffs until that one goes out.
- Drawn as `PlumeKind::Puff` among the marks beside the part trails: no
  shader or plume-pass change. Nothing under `MERCS_FIRE_END=shrink`
  (no `FlamerFire` is kept there).

**Tuned by its stills.** As first built, the puffs were the brands'
trail murk (`MURK`, 58/54/50) at `TRAIL_COVER` (0.6) from 0.8 of the
box. A trace showed the smoulder made and its 41 puffs placed, but
against `fleet/main` they changed some 500 pixels by about 20 (the side
camera) and 300 by about 10 (the cockpit), unseen against the Solaris
arena's dark wall and the Mech's own dark body. The strike puff's grey
at full cover from the top of the box changes some 3,000 pixels by about
33 in the cockpit at +9 s, a grey column over the Mech's head.

### Evidence

- Test `a_mechs_flamer_fire_smoulders_after_it_goes_out` (`debris.rs`:
  a Mech's smoulder alone, none while one of its fires burns, from the
  last going out, riding the Mech, spaced and thinning to nothing; each
  puff rising, swelling and thinning away; let go once its last puff is
  done; a fire caught again stops the puffs).
- **Stills** (the 3090, 1280x720, `--selftest sol5scn1 --mech fla00std`
  with the missile clip's flamer at a 75 t Mech pinned 50 m out; the
  trigger at frame 180, its fire out at about +6.5 s), in
  `<lane-scratch>\flamer-smoke\sheets\`:
  - `smoulder-vs-main-cockpit.png` and `smoulder-vs-main-side.png`: this
    build (top) over `fleet/main`'s client (bottom), +3 s to +12 s.
    The same while it burns (no pixel more than 8 apart at +3 s and
    +6 s); from +7 s a grey column rises clear over the Mech's head,
    thickest at +9 s, thinning to +11 s, gone at +12 s (no pixel more
    than 8 apart again). The bottom row shows nothing over the Mech
    once its fire is out: the cause.
  - `smoulder-vs-shrink-cockpit.png`: this build over
    `MERCS_FIRE_END=shrink` (the old shrinking fire, no smoulder).

### Not changed

The fire's own smoke (still rising inside the body), the ground blobs'
fires and smoke, the wreck's and the brands' fires, the shaders and the
plume pass, Classic, the simulation.

## Part three's second amendment: a flamer's fire on a Mech burns where it struck

The owner flew round five (Enhanced, `Fly-Fleet.ps1 -ArchiveMech fla00std
-Scene sol5scn1`): "any mech set alight with the flamer has the flames
appear on the ground at the center-point beneath the mech rather than
upon the location hit by the flamer." Built by the fleet's
`flamer-place` lane (round six); unflown.

### Context: where the original puts it, and where we drew it

Read from the 16-bit `mercsw.dll`:

- **The original throws the hit point away.** In the spawner
  `0x10011EA8`, the tracking arm (record `+0x28` bit 0, record 10 alone)
  takes the struck object when it carries the actor flag `0x100` (and
  not `0x400`) and a node (`0x1000466D`, the object's own `+0x18`: a
  Mech's root node, not a part's). It then **zeroes its position
  arguments** (`0x1001244F`-`0x1001245F`), parents the effect's node to
  that node (`0x1005B0A8`, which keeps the world placement as a local
  one), and the common path sets the node's local translation to the
  zeroed position (`0x1005A79B` at `0x100124F3`). The effect sits at the
  Mech's root origin.
- **So its card and its damage pulse sit at the Mech's feet.** The pool
  update reads the effect node's world translation (`0x1005A74F` at
  `0x100128A6`) into the instance's position before the damage block. A
  Mech's root origin is at its feet (the cockpit's eye is that origin
  plus `mech+0xE04`, [the cockpit](../behavior/cockpit.md)).
- **Ours does the same**: `EffectPool::follow` sets the position to the
  struck Mech's `mech.position`, its feet; Classic's card is drawn at
  that position (`mercs_app::effects::push_instance`), as the original's
  is. Enhanced drew its plume on the ground under it (part three). The
  owner's report is the original's own look.
- **A net game's copy never runs `follow`**: there the card stays where
  the shot struck, in the world, and does not ride the Mech.
- **The hit point is not on the Mech.** A shot meets a Mech's sweep, its
  collision sphere, some metres out: the Flashman's flamer met its
  target's 4.7 m in front of its feet at 2.7 m up, between its legs, a
  place no part box holds (measured in the self-test below).

### Decision

1. **The simulation keeps where it struck, for the renderer**:
   `Effect::struck_place`, in the struck Mech's own frame
   (`effects::into_body`: less its position, turned back by its heading),
   noted at the spawn (`MissionRuntime::note_struck_place`, from
   `spawn_effect_along` with the shot's course, and from `present_impact`
   in a net game's copy, level towards the Mech). The hit point is carried
   onto the Mech's part boxes (`onto_part_boxes`, its legs' frame, the
   twist and pitch not undone): along the shot's course to the first box
   it meets; else level towards the upright axis; else (a course between
   the legs) the nearest point of the body over the legs (a box centred
   at least `ABOVE_THE_LEGS`, 0.4, of the boxes' top up: a leg strides
   under the drawn fire); else the nearest box's. **Nothing the fight
   reads**: the pulse, `follow`, the damage and Classic's card are
   unchanged, and the field is outside the soak fingerprint.
2. **Enhanced draws the fire there, riding the Mech** (`debris.rs`):
   each step a `FlamerFire` with a place on its Mech (`FlamerFire::on`)
   is put at the Mech's position and heading by it (`on_mech`,
   `effects::out_of_body`), burning and gone out with its smoke
   (`ride_flamer_fires`); it stays where last seen once no Mech holds it.
   The Mech is found among every pilot and the AI (`struck_mech`), so a
   net game's other pilots too. A ground or building fire is unchanged.
3. **The Mech's smoulder** (the first amendment) rises from where its last
   fire burnt on it (`MechSmoulder::on`), and from the top of its box as
   before where that fire had no place.
4. **`MERCS_FLAMER_AT=feet`** gives the old place back (the ground under
   the feet), said once on the console.

The fire rides the body's frame, not the struck part's posed place: a
fire on a leg does not follow the leg's stride (the posed part is only
had for the remade chassis' pose, not in the debris pass). The missile
clip gained `MERCS_SELFTEST_MISSILE_CLIP_WALK=<m/s>,<deg/s>`, sliding
and turning its pinned target, for the stills.

### Evidence

- Tests: `a_struck_place_is_kept_in_the_mech_s_frame_and_not_followed`
  (`effects.rs`: set on a fire on a Mech, refused off one, the pulse still
  at the feet, `into_body`/`out_of_body` round trip and a turn);
  `a_hit_point_is_carried_onto_the_mech_s_part_boxes` (`mission_runtime`:
  along the course, level, between the legs onto the body, legs only, no
  boxes); `a_flamers_fire_on_a_mech_rides_where_it_struck` (`debris.rs`:
  riding, gone out still riding, last seen, a ground fire put, the
  smoulder from the fire's place).
- `lane-sp-check`: the 11 standard replays matched every checkpoint, the
  soak's fingerprint `0x59a0704d2ca632d2` unchanged.
- **Stills** (the 3090, 1280x720, `--selftest sol5scn1 --mech fla00std`,
  the missile clip's flamer at a 75 t Mech pinned 50 m out, the trigger
  at frame 180), in `<lane-scratch>\flamer-place\sheets\`; the
  "before" row is `fleet/main`'s client (d890ce31's flight build):
  - `flamer-on-mech-vs-before-cockpit.png` and `...-side.png`, +0.5 s to
    +10 s: before, the fire burns on the ground between the Mech's feet;
    after, on the front of its hips where the stream met it, its smoke
    rising from there, the smoulder after it. (At +0.5 s both rows show a
    blob that fell short burning on the ground in front: unchanged.)
  - `flamer-on-mech-walking-cockpit.png` (`_WALK=3,45`, from +1 s): the
    Mech slid across the line of fire and turning 45 degrees a second,
    the fire staying on its hips as it moves and turns, out of sight
    behind it once it has turned away; the pinned run below.
  - `flamer-on-mech-vs-feet-lever-cockpit.png`: over
    `MERCS_FLAMER_AT=feet` (the ground under the feet, as before).
  - The first try kept the raw hit point: riding it, the fire hung in
    the air 4.7 m in front of the Mech and swung round it as it turned
    (`first-try-walking-cockpit.png`, `first-try-vs-before-cockpit.png`;
    the trace `<lane-scratch>\flamer-place\trace1\stdout.log`): the
    reason for carrying it onto the boxes.

### Not changed

The simulation's pulse and `follow`, Classic's card (both as the
original), the ground and buildings' flamer fires, the shaders and the
plume pass, the wire.

## Part three's third amendment: Classic's flamer card where it struck, and its sheet a flame's colour

The owner's answers of 2026-11-05: "Classic too" for the card (the
damage pulse stays at the feet, as the original's), and "The flamer's
ground lighting sheet in classic is currently a teal rather than a flame
yellow or orange, so we might want to fix that also." Built by the
fleet's `flamer-classic` lane (round six); unflown.

### Context: what is teal

- **Classic's card** is pushed at the effect's position
  (`Client::world_seen`, `mercs_app::effects::push_placed`): for a fire
  on a Mech, the Mech's feet (the second amendment's Context).
- **The teal is the sheet under the stream, and it is the original's.**
  Classic draws a glow on the ground under every projectile (the mark
  pool's kind 2, registered by the projectile creator at `0x1006CC1F`;
  dynamic lighting, *The
  ground glows*; `Client::ground_glows`). Its colour is the shot's
  model's flat first face's palette entry, or, where that face is not
  flat-coloured (the creator's class test, `and 0xF000; cmp 0x4000` at
  `0x1006CB66`), the default word the registrar writes, `0x404000`
  (`mov [mark+0x34], 0x404000` at `0x1005C555`, read again for this
  amendment), which the eight-bit pack `b << 16 | g << 8 | r` reads as no
  red and a quarter green and blue
  (`mercs_app::projectiles::DEFAULT_GLOW_COLOUR`). The flamer's model is
  an animated sprite, so its sheet takes the default: the self-test's
  census prints weapon type 8's glow as `[0, 64, 64]` (as the PPC's,
  the Gauss's and the ballistic rounds'). So the original's own colour,
  as this project reads it, is a dim teal; the owner's memory of the
  original is a flame's colour. His correction is built, behind a lever.
- **Not the lead in the brief**: `bolts.rs`'s `(JET_LIGHT,
  EXHAUST_COLOUR)` is Enhanced's light for a flamer's stream, already
  orange (`1.0, 0.62, 0.3`), and Enhanced draws no sheet (`bolts`
  replaces it with the shots' own lights). Enhanced is right and is left
  as it is. Classic's point light for a flamer's first blob is the
  original's grey at a fifth (its model gives no flat face), not teal,
  and is unchanged.

### Decision

1. **Classic's card at the struck place, riding the Mech**: the card of
   effect 10 is pushed at `Debris::flamer_on_mech` (Enhanced's place:
   `Effect::struck_place` put on the struck Mech's position and heading
   now, `on_mech`) where that answers, else at its position as before
   (off a Mech, a ground or building fire, once no Mech holds it). The
   pulse is the simulation's and stays at the feet.
   `MERCS_FLAMER_AT=feet` brings the card back to the feet under Classic
   too; the console says once where the card is drawn.
2. **The sheet under a flamer's shot is a flame's orange**:
   `bolts::FLAMER_GLOW`, sRGB `176, 100, 24`, wherever the sheet is drawn
   (Classic, and Enhanced under `MERCS_BOLTS=original`).
   `MERCS_FLAMER_GLOW=original` gives the original's teal back and
   `MERCS_FLAMER_GLOW=<r>,<g>,<b>` another colour; said once. The
   strength is chosen to read as the original's other sheets do (its
   lasers' entries run to 100 and 116 a channel): a full `255, 140, 30`
   lit the ground under the stream a blinding orange (the sheet
   `glow-strengths` below), `128, 72, 16` reads brown. The owner's number
   replaces it after he flies it.

### Evidence

- Test: `a_flamer_s_sheet_is_a_flame_s_colour_unless_the_original_s`
  (`bolts.rs`: the lever's words, the default warm, other weapons none).
- **Stills** (the 3090, 1280x720, Classic: `Fly-Fleet.ps1 -Case C
  -ArchiveMech fla00std -Scene sol5scn1`'s dry-run environment,
  `--selftest sol5scn1 --mech fla00std`, the missile clip's flamer at a
  75 t Mech pinned 50 m out, the trigger at frame 180), in
  `<lane-scratch>\flamer-classic\sheets\`:
  - **The controls agree**: this build under `MERCS_FLAMER_AT=feet
    MERCS_FLAMER_GLOW=original` and the client before this lane (the
    flamer-place lane's release build) drew every one of the 81 clip
    frames the same (0 pixels differing by more than 8 on any channel).
  - `classic-card-side.png`, `classic-card-cockpit.png`: after, the card
    burns on the Mech's torso where the stream met it, its base at the
    front of the hips; before, on the ground between its feet.
  - `classic-card-walking.png` (`_WALK=3,45`): the Mech slid across the
    line of fire and turning, the card staying on it; over the feet
    lever.
  - `classic-sheet.png`: the sheet under the stream, orange after, teal
    before; `glow-strengths.png`: `255, 140, 30`, `176, 100, 24`,
    `128, 72, 16` and the original's teal.
  - **No night still**: the clip did not stage on `sol3scn1`,
    `tra3scn1` or `bet2scn1` (the self-test ends on its turning check
    with no clip frames); `sol5scn1` is a dim scene (ambient `30, 30,
    35`), its sheets shown against its dark ground.

### Not changed

The simulation, the pulse, every other weapon's sheet and light,
Enhanced's flamer light and fire, the wire.

## Part three's fourth amendment: a flamer's fire rides every pilot's Mech on a server

Found by the `flamer-place` lane reading `follow`'s caller; the owner:
"fix it, both presets". Built by the fleet's `flamer-net` lane (round
six); unflown.

### Context: whose Mech the step found

The step's effect update (`MissionRuntime::step_effects`) moves every
tracking effect (record 10 alone: a flamer's or an inferno's fire) to the
place of the Mech it is set on (`EffectPool::follow`, by
`Effect::anchor`, the struck Mech's handle in the shot sources'
numbering), before the pool's damage block reads it. The original's pool
update reads the effect's node, parented to whichever actor the shot
struck (`0x10012881` reads it with `0x1005A74F`), so its fire rides any
actor. **Ours listed pilot 0's Mech and the AI actors' alone**: on a
server, a fire on pilot 1 or later stayed where the stream struck him,
and its pulse burnt there.

Measured before (`crates/mercs-server/tests/fires.rs`,
`a_flamer_s_fire_rides_another_pilot_s_mech`, at `0f334996`'s
simulation; `<lane-scratch>\flamer-net\fires-before.log`): the
match as `mercs-server --map FRE2 --pilots 4` assembles it, a shooter's
first mount made a `FLAMER` and pulled once at a target 25 m ahead on
level ground, the target then walking off at full throttle; **the
pulse's heat delivered for the measure** (`SplashHeat::Delivered`: under
the recovery's `Unread`, both presets', a splash's heat reaches no Mech,
so the pulse shows as nothing wherever it stands). Enhanced and Classic
alike:

| Second | Pilot 1 (set alight by pilot 0): the fire | its pulse's heat | Pilot 0 (by pilot 1, the control) | its pulse's heat |
| --- | --- | --- | --- | --- |
| 0 | 8.7 m off his Mech (the hit point, 84 m up) | 0 | 0.0 m off | 0 |
| 1 | 12.1 m off | 21.0 | 0.0 m off | 21.0 |
| 2 | 24.6 m off | 8.3 | 0.0 m off | 22.6 |
| 3 | 39.2 m off | 0 | 0.0 m off | 22.6 |
| 4 | 54.2 m off | 0 | 0.0 m off | 22.6 |

Pilot 1's fire stood at `[-50.0, 84.0, 472.1]` m for its 905 ticks while
he walked 54 m off; its pulse lost him in his third second.

### Decision

1. **The step finds every pilot's Mech** (`MissionRuntime::follow_tracking_effects`,
   which `step_effects` calls where the list was built): each pilot by
   `shot_source(p)`, then each AI actor by `ai_shot_source`, the first a
   handle names where several pilots share the unplaced fallback. **Both
   presets**: a correction to the original's rule, not a departure.
   Single player has pilot 0 alone, so its list, and every replay, is the
   one it was.
2. **A net game's client runs it on its copy** (`net_play`, before it ages
   the copy's pool), the others posed as drawn: the copy's fires stand
   where the server's do. Enhanced already drew a fire on another pilot
   where it struck, riding him (`debris.rs`'s `struck_mech` finds every
   pilot); the copy's own fire place, which `MERCS_FLAMER_AT=feet` and
   Classic's card read, stayed at the hit point and now rides his feet.
   Classic's drawing of the card is unchanged (the `flamer-classic` lane's).
3. **A reseat lets go of the fires on him** (`EffectPool::release_wreck`,
   a regeneration's and a newcomer's seat on the server, and the copy's
   `present_whole`): a fire set on a wreck burns on where the wreck was,
   as its burn does (ADR 0144), rather than riding the whole Mech to his
   start. A net game's alone.
4. **No wire change** (protocol 22): the server's step carries play; an
   impact already names the Mech it struck.
5. **A test's lever**: `HostConfig::flames` (`WorldView::flame`) sets a
   fire on a Mech as a flamer's shot does, credited to nobody, and sends
   it as a flamer's impact; the truth keeps every fire on a Mech and each
   pilot's heat a tick (`Truth::fires`, `Truth::heat_taken`). No command
   line option (the `server-tui` lane is rewriting the binary's).

### Evidence

- **The same test after** (`<lane-scratch>\flamer-net\fires-after.log`),
  Enhanced and Classic alike: pilot 1's fire stands on his Mech, **0.0 m
  off every second** while he walks the same 78 m as before, and its
  pulse's heat is pilot 0's to the thousandth (21.0, then 22.6 a second to
  its end; 92.1 from his second second on, where it was 8.3). Pilot 0's
  rows are unchanged.
- **On a loopback server** (`fires.rs`,
  `on_a_loopback_server_the_fire_rides_every_pilot`): a host on
  `127.0.0.1:0` over FRE2, two bots flying the standard run's
  `bet1scn1-enhanced` flight, a fire set on each pilot's Mech 12 s in
  (`HostConfig::flames`), the host's truth held to each Mech's place every
  tick. Enhanced and Classic alike: each fire burnt 904 ticks on its
  Mech, **at most 0.00 m from it**, while pilot 0 walked 73.9 m and
  pilot 1 74.3 m, and each pulse gave its pilot the same 8.47 heat from
  its second second on. (This test was run after the fix only; the
  in-process test above is the before.)
- **A client's copy** (`fires.rs`,
  `the_client_s_copy_moves_another_pilot_s_fire_with_him`;
  `<lane-scratch>\flamer-net\copy1.log`): pilot 1 set alight and
  walking as above, a second copy of the match posed from the server's
  pilots each step and given its impacts as `net_play` gives them
  (`present_impact`), then aged a tick. The copy's oldest fire on pilot 1
  against his posed Mech, Enhanced and Classic alike: **71.5 m off at
  most without the copy's follow** (the client as it was: the place stays
  where it struck) and **0.0 m with it**; fires burnt on him in the copy
  933 ticks either way.
- `lane-sp-check` at `328d120c`: the 11 standard replays matched every
  checkpoint, the soak's fingerprint `0x59a0704d2ca632d2` unchanged.
- Unit tests: `a_fire_rides_every_pilots_mech_as_the_ais`
  (`mission_runtime`: pilots 0, 1 and 2 and an AI actor, each fire on its
  own Mech after all four walk off) and
  `a_reseat_lets_go_of_the_fires_on_him_alone` (`effects.rs`).

### Not changed

Single player (pilot 0 alone: the replays and the soak below), the pulse
itself, the fire's place on a Mech (its feet, as the original's),
`Effect::struck_place` and every drawing of the fire, the wire.

## Consequences

- Every brand's ground fire now goes out as a wreck's does, its smoke
  living on; with ADR 0118 every fire a death leaves goes out the same
  way. The flamers' fires and the map's burning trees still die down
  (part one, Not changed): the next fires to move to the same path.
  Part three moved them too: every fire that burns out in a mission now
  goes out the same way, unless `MERCS_FIRE_END=shrink`.
- **A flamer on the ground now leaves smoke.** Its fire was a flicker of
  one second; it is now a full fire for that second and a smoke column
  for some nine more, up to 96 at once. The owner's to judge in flight:
  the lever gives the flicker back.
- A ground fire can outlive its blast; up to 96 are kept on their own.
- A skating Mech is lit by **one** light, not one a sole as "lighting from
  the feet" might read; the light casts no shadow. Both are the owner's
  to change after he flies it: a light a sole costs a second point light
  a skating Mech.
- None of the three reaches Classic, the simulation or a replay
  (part three's `lane-sp-check`: the 11 standard replays matched every
  checkpoint, the soak's fingerprint `0x59a0704d2ca632d2` unchanged); the
  shaders are unchanged. Part three's second amendment adds a field to
  the simulation's effect, `Effect::struck_place`, that only the renderer
  reads; the replays and the soak did not move.
- **Classic too** (the owner, 2026-11-05): Classic's card now takes the
  drawn place as well, the pulse staying at the feet, and Classic's sheet
  under a flamer's stream is orange (part three's third amendment). Both
  depart from the original's look, as his corrections, each behind its
  lever (`MERCS_FLAMER_AT=feet`, `MERCS_FLAMER_GLOW=original`).
- **Part three's fourth amendment reaches the simulation, in a net game
  only**: a fire on any pilot's Mech now rides him and its pulse goes with
  him, under both presets, as pilot 0's always did. Its heat reaches no
  Mech under either preset's `SplashHeat::Unread`, so in play today the
  difference is where the fire stands (the server's, and the copy's feet
  place); under `MERCS_SPLASH_HEAT=delivered` it is the heat too.
