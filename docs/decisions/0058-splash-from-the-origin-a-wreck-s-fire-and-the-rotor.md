# ADR 0058: A splash measures from the origin; a wreck's fire follows it and a falling flyer's burns until it lands; the rotor drawn; soft panning in Classic

- Status: **Built**, 2026-10-19, wave 5's V11; unflown. The number is a
  placeholder until integration, as is `RULE` version 36 (W13 holds 35
  beside it; in V11's branch 36 follows 34 directly). Every decision is the
  owner's (stage 6's note 1, note 3, Q2, Q3 and Q19, and his answers after
  the stage 7 research read), and every one applies in **both presets** but
  the rotor, which differs by preset as he asked.

## 1. A splash measures its reach from the object's origin (a recovery, both presets)

### Context

The owner's note 3 of stage 6: "LRMs seem to be a bit less effective
against helicopters than they probably should be, 8 volleys of LRM 15 fire
were required to kill the helicopter on bet1scn1 on my last test run with
all shots landing." The stage 7 research
(`scratch-coordinator-6/research/stage7-spa2-rotor-lrm-space.md`, section 3)
found the splash never reached `AIRCRFTA`, and he agreed to measure it from
the craft's origin as both builds do ("Agreed.").

**Both builds**, read again here: the splash sweep takes each actor's node
and subtracts the burst from its `+0x50..+0x58`, the object's origin, before
comparing the length with the effect's radius plus the actor's collision
radius (`+0xE1C`, `MGEO` field 6). 16-bit `0x10012B59`: the three
subtractions at `0x10012BBE`-`0x10012BDF`, the radius sum at `0x10012BE5`,
the length `0x100461FE`, strictly less at `0x10012C05`. 8-bit `0x1000D0B0`:
the same three at `0x1000D104`-`0x1000D11D`, `+0xE1C` at `0x1000D11F`, and
the fixed-point build's own approximate length, `(4 max + mid + min) / 4`
(`0x1000D139`-`0x1000D15F`), against it. The origin is `MGEO` field 0 over
the support, the model's root (`MechState::classic_origin`).

**This project measured from `actor.position`**, the actor's frame on the
ground: a Mech's soles, 440 to 890 units under its origin, and for a flyer
the frame its model hangs over (`AIRCRFTA`'s position is on the ground and
its model 10,031 up), so a missile bursting on the helicopter's model never
reached it with its splash, in either preset.

### Decision

`Rules::splash_centre`, `SplashCentre::Origin` in both columns
(`mercs_sim::splash_centre`): `MissionRuntime::apply_splash` measures the
player and every AI from `classic_origin()` (which a topple carries round
its arc, as the original's node is). The effect's radius (this project's
893 for effect 3, ADR 0036's "pop", where the original stores about 564
about the model's box centre) is unchanged, a separate small divergence.
**Amended 2026-10-20** (wave 5's D7, `RULE` version 40, a placeholder;
[ADR 0062](0062-splash-by-the-stored-sphere-a-landing-s-credit-and-a-custom-career-s-2.md)):
the radius is now each model's stored sphere, 564.3 for effect 3, in both
presets, still measured from the burst's point to the origin. **The census
below ran with no effect radius bound**: its harness never calls
`BoundEffects::give_radii_to`, which only the client does, so every slot
reached 0 and only the actors' own collision radii counted. ADR 0062's
census binds both radii.

`SplashCentre::Position` is this project's rule before; a recording made
before `RULE` version 36 replays under it, and `MERCS_SPLASH_CENTRE=position`
(or `feet`, `off`) is the control; the flight reads Custom.

### Measured

**Per opportunity** (`splash_centre::the_splash_centre_census_per_opportunity`,
the archive suite: all 108 mission scenes, 3,000 ticks each, the player
idle, the fight driven from the origin, both centres asked of the same state
at every actor the sweep tested):

| Kind | Tests | Reached from both | From the position alone | From the origin alone |
| --- | ---: | ---: | ---: | ---: |
| Mech | 994,652 | 6,278 | 1,227 | 52,191 |
| ground vehicle | 113,271 | 2,430 | 0 | 744 |
| flyer | 41,114 | 0 | 0 | 0 |

**A Mech's answer moves on most of the bursts that reach it, not few**: a
shot bursts on a Mech's body, and a reach of the effect's radius plus the
Mech's collision radius measured from its soles misses most bursts on its
torso, which the same reach from its origin, 440 to 890 units higher, takes.
Before, 7,505 bursts reached a Mech in the census; from the origin 58,469
do (7.8 times), 1,227 that reached the feet no longer do. The brief's
expectation that a Mech, its origin near its position, would barely move is
wrong by that measure: this project's Mechs had been nearly immune to the
splash of shots that hit them, which both builds deal. Ground vehicles move
on 744 of 3,174. No flyer was in a burst's reach either way in the idle
corpus (nobody fires at one); bet1's helicopter below is.

The archive test `splash_centre::a_burst_on_bet1_s_helicopter_reaches_it_from_its_origin`:
effect 3 spawned 200 units over `AIRCRFTA`'s origin (`MGEO` field 0, 10,000
over its frame) damages it from the origin and not from the position.

**bet1's helicopter and the Catapult's LRM 15s** (`--probe lrm-review
bet1scn1 --mech catapult`: the craft held on its post, the player 400 m off
with only its two LRM 15s, firing as each comes ready; one sample each, the
shared random stream rolling each missile's location). Killed outright at
five ranges, five phases of the location rolls (volleys of fifteen
missiles; the owner's "8 volleys" counted presses of a group that fired one
launcher each):

| Rules | Splash from | 300 m | 350 m | 400 m | 450 m | 500 m | Mean |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Enhanced (durability 2: centre torso 12 + 22) | the origin | 4 | 4 | 6 | 2 | 2 | 3.6 |
| Enhanced | the position (before) | 6 | 10 | 4 | 8 | 4 | 6.4 |
| Classic (durability 1: 6 + 11) | the origin | 2 | 2 | 2 | 2 | 2 | 2.0 |
| Classic | the position (before) | 4 | 6 | 4 | 2 | 4 | 4.0 |

Held (`MERCS_LRM_REVIEW_HOLD=8`: the craft made whole after every tick, so
the same 120 missiles fly, hit and roll alike under both rules), eight
volleys took from the craft 274 points under the origin against 118-120
under the position (the splash 2.3 times the direct hits, over all its
sections), and 44-45 from its centre torso against 37-38. The splash census
of the craft: every one of its 2,093 to 6,031 tests reached it from the
origin alone, none from the position.

## 2. Every wreck's fire follows it (a recovery, both presets)

### Context

V10 found it on the way, and the owner's Q3 of stage 6 decided it: "yes,
lets recover that for every wreck." **Both builds**: a Mech's destroyed arm
calls the burn on every update while its deadline (`+0xDBC`, `now + 0x712`)
is clear (16-bit `0x1003B677`-`0x1003B6ED`, the call at `0x1003B6D3`; 8-bit
`0x1002AF7E`-`0x1002AFC6`, the call at `0x1002AFBE`), and the burn spawns
effect 13 and every pop at the object's position as it is then (16-bit
`0x1003292E` reads `+0x50..+0x58`; 8-bit `0x100247B0` the same). A wreck that
moves after its death takes its fire with it. This project's pool kept each
burn where the death lit it, and V10 moved only a falling flyer's.

### Decision

`Rules::wreck_burn`, `WreckBurn::Follows` in both columns
(`mercs_sim::wreck_burn`): on every update of a wreck (an AI's destroyed
branch, the player's wreck) its burn is moved to its origin
(`EffectPool::burn_at`). A wreck that has not moved since its death is
where the death lit it, so nothing changes for it; a Mech killed in mid-jump
brings its fire down with it, as does anything else that moves a wreck.

## 3. A falling flyer's wreck burns until it lands (a correction, both presets)

### Context

V10's question 2: a class 2 craft killed 2 km up fell about twenty seconds
and its burn, ten seconds long, went out halfway down. The owner's Q2 of
stage 6: "Yes, burn until it lands."

### Decision

Under `WreckBurn::Follows`, a flyer's wreck let go to fall
(`mercs_sim::flyer_wrecks`) holds its burn open on every update it is in the
air (`EffectPool::hold_burn` sets its ticks left back to `0x712`). **The
rule**: the deadline is held while the wreck falls and runs its own `0x712`
ticks from the update it lands or comes apart, as a wreck on the ground
burns its ten seconds from its death. The original's deadline runs from the
death and its flyer never falls, so there is no original remainder to keep;
the low kill (his Q1, "We'll keep the original's break-up threshold") stays
whole as built.

`WreckBurn::AtDeath` is V10's rule (only a falling flyer's fire follows it,
and it lapses after its ten seconds); a recording made before `RULE` version
36 replays under it, and `MERCS_WRECK_BURN=at-death` (or `stays`, `off`) is
the control; the flight reads Custom.

### Measured

**A Mech killed in mid-jump** (`--probe wreck-fire-review bet1scn1`, the
first AI Mech, a Commando, lifted 30 m and rising and killed by its head):
it came down in 554 ticks; under `Follows` its burn came down the whole
3,003 units with it and sat at its origin (0 off) when it landed; under
`AtDeath` the burn stayed 3,003 units up where it died (frames `fire-2` on
the share; the pops by the wreck on the ground in the first, none in the
second). The sim tests `a_wreck_s_fire_follows_it_down_from_a_jump`.

**A falling flyer** (`--probe flyer-fall-review`, `wreck burn` both ways):
`bet1scn1`'s `AIRCRFTA`, 10,031 up, lands on tick 818 burning and its burn
goes out on tick 2,627, 1,809 ticks after; `buz1scn1`'s class 2 `AIRCRFTQ`
over W12's lowered mesa, 188 m up, lands on tick 1,120 burning and burns to
tick 2,929 (1,809 after), where under `AtDeath` its burn went out on tick
1,804, 684 ticks after landing; and over the authored 1.95 km mesa
(`MERCS_BUZ1_MESA=authored`) it lands on tick 3,621 **burning** under
`Follows` and burns to 5,430, where under `AtDeath` its burn was out half
way down (the burn came down 48,405 of 194,732). The sim test
`a_falling_flyer_burns_until_it_lands`: a craft 60,000 up falls longer than
`0x712` ticks and burns its own `0x712` from the landing, to two ticks.

## 4. The rotor, drawn (drawing only; Classic the 8-bit build's, Enhanced a new one)

### Context

The owner's note 1 of stage 6: "Helicopter blades not currently showing,
just a grey circle." After the research: "The rotor under classic can be the
8-bit original path. For enhanced I think we can replace it with something
new and modern."

A rotor is a flat disc of class 2 faces, word `0x2447`: on `AIRCRFTA` and
`AIRCRFTE`-`H` (`AA1BLADE`..`AA4BLADE`) two seven-sided faces of opposite
windings, radius about 2,450 units, whose texels map one whole 64×64 image;
on `AIRCRFTB`, `X`, `Y` and `Z` (`AB1BLADE`..`AB4BLADE`) a twelve-face fan
about 12 m across. Its channel names registry id `0x147`, which 68 of the 71
16-bit map libraries (67 of 70 8-bit) bind to the nine frames `A9HELE01`-`09`
(CEL 468-476), a mostly clear grey blur. **The 8-bit build draws it**: its
dispatcher `0x1003D000` has a class 2 arm at `0x1003D125` (read here: `cmp edx,
0x2000`, gated on the textures-on flag `[0x1007D6CC]`, channel `word & 0xFF`,
shade `(word >> 8) & 0xF`, the texels rescaled as class 5's, then
`0x10001090(channel, n, verts, shade, 0, 1, 0)` at `0x1003D1E4`), and the
submitter adds the `0x100` bias and shows the identifier's current frame.
**The 16-bit build draws nothing**: its dispatcher `0x10053040` tests 0x1000,
0, 0x4000, 0x3000, 0x6000, 0x5000, 0x8000, 0x7000, 0x9000 and 0xA000 and class
2 falls through to the exit `0x100536EE` (read here). **This client drew an
opaque grey disc**: the resolver refuses class 2 (`Unbound::NeverDrawn`) and
`bind_face` draws a refused face in the actors' flat fallback colour, which
is neither build's picture. (ADR 0047 and `texture-families.md` named the
rotor's images `A9HELI01`-`05`; those are another set, which only `MW2_MAP2`
binds, to `0x128`. Corrected.)

**The census** (both archives the same): 452 class 2 faces over four words
in 23 `POLY` resources. `0x2447`, 104 faces: the eight blade discs above,
`S_1AHUEY` (a parked helicopter placed in `BET4ARE2` and `WOL1ARE5`),
`V_BHELOB`, `V_BRADB` and their `VA1HELOB`, `VA1RADB` (a radar the `LUT3`,
`LUT4` and `LUT6` areas place). `0x2070`, 212: the force fields `TL1HEXGA`
to `D` and `TL1SHIEL`. `0x24C6`, 134: `S_ATFBSI`, `SAATFBSI`, `SC7TFBSI`,
`SCFTFBSI` (`MCC1ARE3`, `MCC2ARE2`, `MCC2ARE4`). `0x24EC`, 2: `S_1MOONA`.
**What this draws**: only a chassis's class 2 faces, the actors' rotor
discs; `bet1scn1` logs "4 class 2 faces over aircrfta, aircrfta@wreck, words
0x2447 x4". The world's class 2 faces (the parked helicopter, the radar, the
force fields, the moon, the `TFBSI` panels) keep their flat fallback as
before; whether they should take the same path is put to the owner.

**Amended by [ADR 0064](0064-the-rotor-spins-down-and-the-world-s-class-2-faces.md)**
(V12): the census of placements above is not what the scenes place.
`S_1AHUEY` is not parked: both placements are flown by one-shot path tasks
(bet4's is its rescue helicopter). No resource of either archive places the
radar (`V_BRADB`, `VA1RADB`), the helicopter vehicles (`V_BHELOB`,
`VA1HELOB`), the force fields or the moon; the `TFBSI` models are mcc1's and
mcc2's lattice towers. ADR 0064 draws the world's class 2 faces and spins a
wreck's spun rotor down.

### Decision

`Presentation::rotor` (`Rotor::{Flipbook, Spun, Blur}`), Classic's column
`Flipbook`, Enhanced's `Spun`, stored at `RULE` version 36 (a third byte, the
presentation group's; a save that predates it takes its look's column, as
the sky and the falls do), lever `MERCS_ROTOR=flipbook|spun|blur`
(`mercs-client`'s `rotor`):

- **`Flipbook`, Classic's: the 8-bit build's path.** Each class 2 face of a
  chassis binds the frame of its biased channel (`0x147`) that the mission's
  registry clock is on (`RegistryClock::shown_frame`, the same clock that
  animates the restored cards), keyed through the alpha path as any
  mode-nonzero image is, on both devices. Where the mission binds no frame
  to the channel the face is left out (given no corners), as the textured
  submitter rejects a failed lookup without drawing; never the flat disc.
  The 16-bit archive's `A9HELE` frames are drawn (the client never reads the
  8-bit archive at run time); their shapes are the 8-bit ones.
- **`Spun`, Enhanced's: a new rotor.** The disc's faces turn about the hub
  of their part (the mean of its class 2 corners, about the disc's upward
  normal) at two turns a second (720 degrees over 181 ticks, less than half a
  blade's spacing a frame at 60 frames a second, so it never seems to run
  backwards), textured with a generated 256×256 keyed image: four blades,
  each a strip of even chord whose coverage smears back from its leading
  edge over 90 degrees, over a faint disc (44 of 255), the hub covered, clear
  past 0.86 of the radius so no straight edge of the seven-sided disc cuts
  it. The texels keep their authored map, scaled to the larger image, and
  the face's own map decides which way it turns so the blades lead with
  their sharp edge. A wreck's blades stand still and crisp (a second
  generated image with no blur and no disc), as does a thrown part's.
- **`Blur`, the other look offered**: the archive's nine frames redrawn at
  four times their resolution (bilinear over their premultiplied colour,
  then a three-tap box), cycling every 18 ticks.

**Why `Spun`**: rendered side by side (`rotor-2`, `rotor-3` on the share),
the remade blur keeps the archive frames' streaks, which at 64 texels across
read as blocky stripes however they are smoothed, and its flipbook cycle
reads as flicker rather than motion; the spun blades read as a rotor
turning, from below against the sky and from above against the ground, and
stop on a wreck.

## 5. Soft panning in Classic too (a correction)

The owner's Q19 of stage 6: "the hard panning of the original doesn't sound
good. we'll keep our soft panning for both and consider it a bug-fix."
`Rules::CLASSIC.sound_pan` is `SoundPan::Soft`, as Enhanced's (ADR 0011's
soft law). A Classic career saved before `RULE` version 36, which stored the
hard pan as its column, takes the soft law (`save::take_corrections`), and is
still read as Classic when a later setting takes its column; a career whose
other rules are not Classic's keeps the pan it stored; a recording keeps
what it was flown with. The review launcher's Classic block no longer sets
`MERCS_AUDIO_PAN=classic`; that lever still gives the hard-over law (the
flight reads Custom).

## Plumbing

`RULE` version 36 (placeholder) appends three bytes after version 34's mesa:
the splash centre (0 position, 1 origin), the wreck burn (0 at death, 1
follows), both 1 in both columns, and the rotor (0 flipbook, 1 spun, 2
blur), Classic's 0 and Enhanced's 1. A career saved before it takes the
columns and keeps its preset; a recording that predates it replays from the
position with V10's fire (`save::decode_ruleset`). `mercs_shell::Overrides`
carries all three; `mercs-client`'s `FlightRules` and `overrides_from` read
`MERCS_SPLASH_CENTRE`, `MERCS_WRECK_BURN` and `MERCS_ROTOR`; `build_mission`
hands the two rules to `MissionRuntime::splash_centre` and
`MissionRuntime::wreck_burn` and binds the rotor (`rotor::Rotors::bind`), and
the flight log says which ("splash centre: Origin, wreck burn: Follows",
"rotor: Spun ..."). The review launcher's Classic block sets
`MERCS_ROTOR=flipbook`. No options row. Probes, named only:
`--probe lrm-review`, `--probe wreck-fire-review`, `--probe rotor-review`;
`--probe flyer-fall-review` also says whether the wreck was burning when it
came down and when its burn went out.

## Consequences

- **Splash now reaches a Mech hit on its body**, as both builds' does: in the
  idle corpus 7.8 times the bursts reach a Mech that did before. Fights with
  missiles, PPCs and the other splashing impacts deal more damage, to the
  player too. The owner should fly a missile-heavy mission in both presets
  (a question below).
- **bet1's helicopter dies to fewer LRM volleys**: 3.6 on average against
  6.4 under Enhanced, 2 against 4 under Classic.
- **The soak's fingerprint moves** from `0x34f2504efea29458` to
  `0x8253d5c6f34217da`, and **the splash centre alone moves it**: run with
  `MERCS_SOAK_SPLASH_CENTRE=position` it prints the old anchor exactly, with
  `MERCS_SOAK_WRECK_BURN=at-death` alone the new one (no wreck moves after
  its death in its thirty minutes). On `lut4scn1` the AI's impacts on the
  player's Timber Wolf now splash it: the run spawns 49 effects against 47,
  and the player ends destroyed at heat 0.00 against 44.70. Its splash census:
  204,732 tests of a Mech, 14 reached from both centres, 796 from the
  position alone, 6,882 from the origin alone.
- **`emplacements::a_turret_aims_fires_and_dies_and_its_objective_completes`**
  measured a turret's aim on the player's last living tick; from the origin
  the player standing still dies on tick 1,995 to the turrets' splash while
  the first turret is still turning onto it (1.0 degree off), from the feet
  it lives the 2,600 ticks. The test keeps its aim under the old centre, with
  the runtime's own rule as its control (`MERCS_EMPLACEMENT_SPLASH=origin`).
- `mission_fight` passes (5), as do `flyer_wrecks`, `helicopters`,
  `aircraft`, `wreck_debris`, `airborne_targets`, `scripted_nuke`,
  `mission_collision` and `tanks`; the standard run's eleven recordings,
  made before version 36, replay to every checkpoint.
- A wreck's burn, a falling flyer's included, ends ten seconds after the
  wreck comes to rest; the pops and their splash follow a moving wreck.
- Classic's helicopters show the 8-bit blur; Enhanced's turn; neither is a
  grey disc. The world's class 2 faces are unchanged.
- Classic careers and the launcher's Classic flights play the soft pan.
