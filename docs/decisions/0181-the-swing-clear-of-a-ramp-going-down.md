# ADR 0181: The swing clear of a ramp going down

- Status: **Proposed**, 2026-11-08 (the levers built at 0, so nothing
  changes; no candidate met the bar below; the owner's eye is asked,
  `notes\questions.md`, round twelve, catapult-descent), unflown; no `RULE` (drawn only: the
  simulation's movement is as it was). **An Enhanced departure** in the
  planted walk of [ADR 0109](0109-enhanced-plants-a-mechs-feet.md), on
  [ADR 0168](0168-enhanced-strides-steady-on-a-ramp.md)'s ramp walk;
  Classic draws the original's animations and never reads it.
- The owner's note on round eleven's build (`85e91a8f`, 2026-11-08, under
  the slope pull's items in `FLIGHT_CHECKLIST_10.md`): "The catapult is
  still a bit odd when walking at full speed down a steep decline, but
  otherwise this seems to be working well." The remade Catapult under
  Enhanced, on iva1scn1's 734 m ramp at 20 degrees (his flight is
  recorded) and in a net game on FRE5. He did not say what looked odd;
  this ADR names it with numbers. **He judges the look.**

## Context

**What looked odd, measured** (the IK lab under the simulation's own drive
with the slope pull on, `tools/ik-lab/descent.mjs ... --pull`; round nine's
module and this one agree to the bit at the defaults): at full throttle
down a 20-degree ramp the remade Catapult's speed, cadence (1.12 plants a
second), stride (2,059), duty (0.29), pelvis (567 to 740 over the ground)
and body pitch move as on the flat, as ADR 0168 left them. **Its swinging
feet do not**: each rides the slope for 0.39 to 0.40 s of its 1.24 s swing
(a swinging sole within 3 units of the ground, "the skim"; 0.05 s on the
flat), 0.22 s at 10 degrees, 0.34 at 15, 0.47 at 25 (0.27 at 30, where 4%
of frames clamp); at half throttle 0.36 s down 20 against 0.07 on the flat;
the same at the owner's 144 frames a second. It is the foot's heel, the
front toe part's underside behind the ankle, that rides
(`<lane-scratch>\catapult-descent\sil\sheet2.png`).

**Why**: through the swing the foot keeps the seed's attitude, set for
level ground (laid to the ground only at the lift-off and the landing),
and the swing's height is its lift over the line between the ground it
left and the ground it lands on, as on the level. Going down, the ground
behind the ankle rises; the heel reaches it, and the swing's tip check
(`tip_clearance`) scales the seed's tip back only until the tip touches,
so the heel slides down the slope about 0.4 s every step before the foot
plants. **It is the Catapult's**: the remade Commando 0.03 to 0.12 s, the
Timber Wolf 0.39 to 0.29 (its flat walk skims too), the IS Jenner 0.07 to
0.18; the archive's Atlas and Crab none. **It predates ADR 0168** (round
nine's ramp walk all off: 0.33 s), hence the owner's "still". Going up the
Catapult's toe rides the rising slope ahead too (0.26 s at full throttle,
0.52 at half), which he has not remarked on.

**In his own flight** (`1794119579-iva1scn1.flight.json`, replayed at this
branch's gait with `mech_gait::descent`, 315 of 315 checkpoints matched):
his straight full-throttle descents are 12 to 15 degrees (106.8 to 110.1 s
and 173.4 to 176.5 s; the steeper ones, 19 to 21 degrees, only in hard
turns), and on each the swinging left sole rides the slope for 42 to 46
frames at 144 a second (0.29 to 0.32 s) a swing; on the flat 0.00 to
0.02 s. The client's own side stills of both, the skim's frames marked:
`<lane-scratch>\catapult-descent\sheet-owner-flight-107s.png` and
`sheet-owner-flight-174s.png`.

## Decision (proposed)

**Nothing changes yet.** `Tuning::ramp_lift_down` (lever
`MERCS_MECH_GAIT_RAMP_LIFT_DOWN`) and `Tuning::ramp_tilt_down`
(`MERCS_MECH_GAIT_RAMP_TILT_DOWN`) stay at 0, where the walk is round
eleven's to the bit. What is built, for the owner to judge and a later
round to finish: going down a ramp, a swinging foot whose lowest tip is
nearer the ground than `ramp_lift_down` x the ramp's rise under its heel
(its heel's reach back x the slope's tangent), by the swing's lift and
progress, is raised by what it lacks, after the tip check, in the pose
stage; no nearer the hip than the solve's own fold with 5% to spare
(`solve::fold_room`, measured where the solve clamps: the target, or a stub
chain's ankle), and kept only where the leg then reaches it unclamped.
Flat ground and going up never reach it (`descending` is 0).

The bar a default must meet (all 63 archive and 4 remade chassis, flat and
10 to 30 degrees down, throttles 0.5, 0.75 and 1, the slope pull on): the
Catapult's skim near the flat's; no case worse on clamps; **no case's
peak swinging-sole kick (its second difference over a 60 Hz frame) above
its own baseline by more than 8 units and 25%**; the flat rows identical
in `check.mjs`, `stress.mjs`, `jets.mjs` and `ramps.mjs`.

## Measured

What was tried (the lab's sweeps; `<lane-scratch>\catapult-descent\`,
`r2\` and `r3\`):

- **The seed's swing turned with the slope** (`ramp_swing`, both ways):
  full throttle down 20 0.39 to 0.05 s, but down 25 and 30 only 0.21 and
  0.19, and the half-throttle walk up 20 0.52 to 0.63. Dropped. Down only,
  its 25 and 30 degrees stand (those are descents).
- **The swing's tip eased** (`ramp_tilt_down` 0.5): every Catapult case at
  or under 0.09 s, but the Commando, Timber Wolf and IS Jenner skim more
  (the Jenner at full throttle down 30, 0.13 to 0.41): their seed's tip is
  what lifts their toes. Any value from 0.1 worsens them.
- **A raise added to the swing's target** (round twelve's first build):
  every Catapult skim at 0.03 to 0.18, but it folds the swing passing
  under the hip: 350 of 1,206 cases worse (326 by clamps); faded in from
  the swing's middle 153; capped at the fold 51.
- **The pose-stage floor** (the built mechanism, fold cap aside): 0 of
  1,206 cases worse in skim or clamps, 852 better, the flat 201 of 201
  identical, the Catapult 0.03 to 0.07 s everywhere (base 0.22 to 0.49);
  **but the soles kick**: dropped where the raise clamped, it flipped on
  and off mid-swing (the Catapult at full throttle down 30, 23 to 183; the
  Timber Wolf down 20, 18 to 191). Eased by the swing's progress: 83 and
  99. Capped by the drawn leg's end: the Timber Wolf's stub chain still
  flipped (152).
- **Capped by the solve's own fold** (the tree, `ramp_lift_down` 1;
  `r3\sw-r1-remade.json`, `r3\sw-r1-full.json`, `r3\verdict-r1-full.txt`):
  see the numbers below. The Timber Wolf's flips are gone (its kicks
  within 5 of its base). What is left: as a low hip's swing nears its fold
  from the side, the room under the fold falls fast, and the raise with
  it: the Catapult's sole 51 to 8 over the slope in one 60 Hz frame
  running down 30 (`r3\kt-cat30-*.txt`). A soft minimum of the raise and
  the room (within a fifth of the leg) changed nothing (the room falls
  faster than any softening spreads): dropped.

**The best candidate, `ramp_lift_down` 1 on this tree** (1,206 cases: 67
chassis, 0/10/15/20/25/30 degrees down, throttles 0.5, 0.75 and 1, the
slope pull on; `r3\sw-r1-full.json`, `scripts\verdict.mjs`):

- the flat 201 of 201 identical; **0 cases worse on clamps; 0 worse on
  skim**;
- the remade Catapult's skim 0.04 to 0.07 s at every throttle and angle
  (base 0.23 to 0.49; the flat's 0.05 to 0.07);
- **278 cases' peak kick past the bar** (+8 and +25%): among the remade,
  the Catapult at full throttle down 30, 23 to 48; the Commando at half
  down 30, 34 to 51, at 0.75 down 30, 33 to 72; the IS Jenner at 0.75 down
  30, 42 to 72; the Timber Wolf at 0.75 down 25, 25 to 41; on the archive's
  chassis up to double (the Executioner at 0.75 down 30, 200 to 418; the
  Zeus 242 to 416; the Fire Moth 96 to 268). The Catapult at full throttle
  down 20 (the owner's case nearest): 21 to 27.

**It fails the bar** on the kick alone; so the lever stays at 0.

## Consequences

- The branch is a no-op at its defaults: the lab's module, the replay
  diagnostic (`mech_gait::descent`), the sweep and contact-sheet scripts,
  and the two levers at 0 for the owner's eye.
- What would finish it: the raise eased toward its cap before the fold
  binds (the room's fall anticipated from its rate, per foot), or a raise
  along the slope's normal rather than straight up, so it does not close on
  the hip; either measured against the bar above.
- Going up, the Catapult's toe rides the rising slope (0.28 s at full
  throttle up 20, 0.53 at half; flat 0.05 and 0.07): left as it is, asked.
