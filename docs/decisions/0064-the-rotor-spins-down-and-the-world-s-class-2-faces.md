# ADR 0064: A wreck's rotor spins down; every rotor craft draws its rotor; the world's class 2 faces drawn

- Status: **Built**, 2026-10-20, wave 5's V12; unflown. The number is a
  placeholder until integration. **No `RULE` version**: everything here is
  drawing, and each look rides a setting that already exists (the rotor's
  look, `Presentation::rotor`, `RULE` version 36's third byte; the
  texture filter and Classic's images). Amends
  [ADR 0058](0058-splash-from-the-origin-a-wreck-s-fire-and-the-rotor.md)
  section 4, whose census of where the class 2 models are placed this
  corrects.
- **Amended by [ADR 0075](0075-the-lattice-towers-built-as-steel.md)**
  (V13, 2026-10-21, a placeholder): under Enhanced, mcc1's and mcc2's
  lattice towers (section 3) are built as steel, which casts the modern
  shadow (Consequences); Classic keeps the keyed panels drawn here, and
  `MERCS_WORLD_LATTICE=keyed` keeps them under Enhanced.
- **Amended by [ADR 0089](0089-sol1s-beacons-out-of-step-its-night-sky-and-the-rotor-about-its-hub.md)**
  (E8, 2026-10-23, a placeholder): every rotor disc, an actor's and the
  world's, has its texels moved at load so its hub falls on the centre of
  what it draws (the blur's own centre, or the spun blades' middle), in
  both presets; the spin's pivot (the disc's corners' mean) is unchanged.
  `MERCS_ROTOR_CENTRE=authored` the control.

## Context

The owner's answers to stage 7's questions (design review notes,
2026-10-19, night):

- **Q6**, Enhanced's spun rotor: "This is great, the only detail that I
  would change is that on a wreck they should spin down from speed to
  standing still over several seconds. Other than that, excellent."
- **Q8**, the world's other class 2 faces (asked as "a parked helicopter's
  rotor discs on bet4 and wol1, a radar on lut3, lut4 and lut6, the force
  fields, the moon, mcc1/mcc2's panels"; Classic the 8-bit build's images,
  Enhanced its own): "Yes."
- **Q21**, bet4's rescue helicopter: "the spinning helicopter blades weren't
  present on the rescue helicopter".

### What the 8-bit build does with a wreck's rotor

Its class 2 arm (`0x1003D125`) hands the texture submitter `0x10001090` the
face's channel; the submitter shows the frame in the identifier record's
`+2` (`0x101DD600`, stride 14). That frame is written by one routine,
`0x10001280`, called once an update from `0x10033E73`: it walks all 512
records and advances each by the time since its last step against the
mission clock `[0x100836AC]` (a mode 2 record stops when it wraps). Nothing
of the craft reaches it, so **a wreck's disc keeps cycling the blur**
exactly as a flying one's. Classic's flipbook already does that (V11 never
checked for a wreck in that arm) and stays as it is.

### Why bet4's rescue helicopter showed no blades

It is not an actor. bet4scn1's actors are a Catapult, a Crab, tanks and a
SAM site; its log says "rotor: Spun, 0 class 2 faces". The helicopter is the
world placement `BET4ARE2` #1, model `S_1AHUEY`, flown by a one-shot path
task (in from 140 km out, down to 83 m over the city for about 50 seconds,
then out). `S_1AHUEY` is a tandem craft: its four `0x2447` faces are two
seven-sided discs (two windings each), about 30 m apart. `rotor::Rotors`
binds a chassis's faces only, so the world assembled these four as any
refused class 2 face, opaque in class 2's flat colour (a blue-grey,
`[96, 118, 134]`): two large flat plates over the craft, no blades (the
flat control's frames, `v12/sequences-1/bet4-e-flat`). `WOL1ARE5` #1 on wol1scn1 is the
same craft on a one-shot path task (three landings at 25 m), drawn the same
way. Neither is parked: the census below finds no parked rotor craft.

### The census (both archives, all 108 scenes)

Every `OBJ` record of every resource of both archives, and every scene
assembled as the client assembles it (`mercs-app`'s archive test
`class2_census`, which asserts what follows):

| Kind | Word, channel | Where | Binding (this archive) |
| --- | --- | --- | --- |
| `AIRCRFTA`'s rotor (actor) | `0x2447`, `0x147` | bet1, bet2, bet5, iva2, iva4, sur1 | 9 frames `A9HELE01`-`09`, period 45 |
| `S_1AHUEY` (world, path task) | `0x2447`, `0x147` | `BET4ARE2` #1, `WOL1ARE5` #1 | the same |
| lattice towers `SAATFBSI`, `S_ATFBSI`, `SCFTFBSI` (world, placed) | `0x24C6`, `0x1C6` | `MCC1ARE3` #2, #3, #7; `MCC2ARE2`, `MCC2ARE4` #3, #4, #10 | 1 frame: `M1TWLEGS` (mcc1), `UTRWLD13` (mcc2); the 8-bit archive: `STRWLD13` on both |
| radar and helicopter vehicles `V_BRADB`, `VA1RADB`, `V_BHELOB`, `VA1HELOB` | `0x2447` | **placed nowhere** | |
| force fields `TL1HEXGA`-`D`, `TL1SHIEL` | `0x2070`, `0x170` | **placed nowhere** | 2 frames `A9WLAF01`-`02`, the explosion library's ring |
| moon `S_1MOONA` | `0x24EC`, `0x1EC` | **placed nowhere** | unbound here; `MOON2`/`PLANET0` in some 8-bit libraries |

The world draws 323 class 2 faces in all (`0x2447` 8, `0x24C6` 315), on
four scenes. Of the rotor craft only `AIRCRFTA` is ever an actor
(`AIRCRFTB`, `E`-`H`, `X`, `Y`, `Z`, `CHOPPERA` carry rotors but no scene
places them). The contact sheets of every bound image are on the share
(`v12/images-1`): the towers' images are a braced lattice panel, 55% clear,
keyed (mode 2); the force field's two frames a thin yellow ring, 89% clear.

## Decision

### 1. A wreck's rotor spins down (Enhanced; drawing only)

Under `Rotor::Spun`, a rotor craft's death is latched on the update it is
first seen destroyed (`Rotors::note_deaths`, after every step). From that
tick its rotor's speed falls evenly from the flying rate (720 degrees a
second) to still over `MERCS_ROTOR_SPIN_DOWN` seconds, **5 by default** (the
coordinator's pick of "several seconds"), so its angle eases out: past the
angle it died at by `rate × (τ − τ²/2T)`, half a flying second's turn per
second of spin-down in all, and it stands where it stopped. Its image is
the one of eight (`SPIN_LEVELS`) nearest its speed, from V11's full blur
(a 90-degree trail over a faint disc) to V11's crisp still blades, the
trail and the disc shrinking with the speed and the blades' cap rising
from 0.85 to whole (`spun_blades_at`, equal to V11's two images texel for
texel at its ends). `MERCS_ROTOR_SPIN_DOWN=0` stops a wreck's rotor at once
and unturned, V11's picture. A wreck's thrown part keeps V11's still image.
**Classic** keeps cycling the blur, as the 8-bit build does (see Context).

### 2. Every rotor craft draws its rotor (both presets)

The world's rotor discs (channel `0x147`) take the flight's rotor look as
an actor's do (`mercs-client`'s `class2_world`): **Classic** the frame of
`0x147` the registry clock is on, keyed, the 8-bit build's path;
**Enhanced** V11's spun blades, each disc turned about its own hub (the
discs are told apart as the faces of one placement that share a corner, so
the tandem craft's two turn about their own centres) while a path task
flies its craft, and standing still, crisp, where no path task carries it
(a parked craft; none in the shipped scenes); `Blur` the remade blur. The
turn is taken in the world as baked, before the path task's carry.

### 3. The world's other class 2 faces (both presets)

Any other class 2 face of the world shows the frame its channel's registry
clock is on, keyed through the alpha path, as the 8-bit build's class 2 arm
draws it: the towers' one-frame `0x1C6` is that image, so mcc1's and mcc2's
towers become open lattices where they were solid slabs. Under Enhanced the
image is filtered, mipmapped and lit as every world image is; under Classic
it is drawn as Classic draws the world's images. The images are this
archive's, as for every world face (the client never reads the 8-bit
archive at run time): `M1TWLEGS` and `UTRWLD13`, where the 8-bit build
would show its own `STRWLD13`, the same lattice in its palette. **A face
whose channel binds no frame is left out**, in both presets, as the 8-bit
submitter draws nothing for a failed lookup; none in the shipped scenes.

The radar, the force fields and the moon are placed by no scene of either
archive, so **nothing of them is drawn and no look was designed for them**
(the brief's two force-field looks were not rendered: there is no mission
to put one in). Should a later lane place them, the same path draws them:
the force field's ring cycling its two frames, the moon its channel's image
or nothing.

Class 2 world faces are drawn by the stage on both devices (the resident
world leaves them to it, as it does a restored card and a face task's), so
a disc's frame and turn are the tick's. Lever `MERCS_WORLD_CLASS2=flat`
leaves them as assembled: the control, the picture before V12.

## Plumbing

`mercs_app::class2_faces` records each drawn class 2 face and its word at
assembly (`MissionWorld::class2`; two lines in `world.rs`'s face loop, one
at each extend). `mercs-client`'s `class2_world::WorldClass2::bind` runs in
`build_mission` after the actors' rotors and shares their spun images
(`Rotors::spun_levels`, made only when a rotor is drawn); `Client::world_face`
shows a face through it after the face tasks. `rotor::Rotors::drawn` takes
the actor's index (`ActorBody::actor`). The load log says what was bound:
"rotor: ... a wreck's spun rotor spins down over 905 ticks" and "world class
2: N faces over [...], words [...]; rotor look ..., D discs, S spinning; L
left out". Probes, named only: `--probe rotor-review` takes
`MERCS_ROTOR_REVIEW_VIEWS` (`wreck` alone films a kill and its spin-down);
`--probe class2-review <scene>` films one class 2 placement
(`MERCS_CLASS2_REVIEW_PLACEMENT`, `_SKIP`, `_OFF`, `_UP`, `_EVERY`,
`_FRAMES`).

## Consequences

- An Enhanced helicopter killed in the air slows its blades to a stop over
  five seconds where V11 stopped them at once; Classic's keeps cycling.
- bet4's rescue helicopter and wol1's craft show their rotors in both
  presets (Enhanced turning, Classic the blur) instead of two flat plates.
  At night (bet4) Enhanced's dark blades over the dark city are faint.
- mcc1's and mcc2's three lattice towers are open frameworks, keyed, in
  both presets, instead of solid slabs.
- **A class 2 world face casts no modern shadow**: the stage draws it, and
  the modern shadow pass takes the world's casters from the device. The
  plates and slabs it replaces cast solid shadows. Measured on bet4scn1's
  self-test: its Chase frame differs from the base build's by 3,820 pixels
  (at most 20 levels) on the GPU world, and not at all with
  `MERCS_SHADOWS=off` on both builds, nor between the spun and flipbook
  looks; every other frame of sig2, mcc1 and bet4 matches. A keyed caster
  (through the alpha test) is left for a later lane. (Under Enhanced the
  towers now cast theirs as steel, ADR 0075; the rotor discs still cast
  none.)
- No simulation change: the replays, the soak and the fights are untouched
  (nothing in the simulation reads a face's image or corners).
- ADR 0058's census lines that call `S_1AHUEY` parked and place the radar on
  the lut maps are corrected here.
