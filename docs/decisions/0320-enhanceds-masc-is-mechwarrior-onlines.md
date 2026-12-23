# ADR 0320: Enhanced's MASC is MechWarrior Online's, and Classic's the original's (RULE 148)

- Status: **built, unflown** (2026-12-23), on the owner's word. `RULE` version 148: a third value of 147's byte, no byte
  appended. **Protocol 33.** No other change to the save's or the recording's layout.
- Related: [ADR 0319](0319-a-pilots-masc-is-the-originals.md) (the original's rule), [MASC](../behavior/masc-timing.md),
  [ADR 0174](0174-a-slope-pull-free-of-the-frame-rate.md) (the slope's pull).

## Context

The owner flew [0319](0319-a-pilots-masc-is-the-originals.md)'s MASC, 23 December 2026: "MASC seems to be a little bit
flakey currently, the speed indicator jumps around all over the place with it engaged like it's fighting against it's own
setting, also I think we should have the max speed indicator on the HUD increase to the MASC limit while it's active and
revert to it's default max when MASC is disabled. I think we should follow Mechwarrior Online's rules for MASC". And, to
the question 0319 left open: "Yes, classic gets MASC too."

What he saw is the original's rule itself. It pushes on two of a stride's six keys, so the speed rises and falls twice a
stride: 108 to 120 km/h on the readout at a steady throttle on flat ground.

## The figures

MechWarrior Online's patch notes 1.3.405.0, 16 June 2015, which agree with the rule he described.

| Mark | For | Top speed | Damage to each leg, a half second |
| --- | --- | --- | --- |
| Inner Sphere I | 20 to 25 t | +10 % | 0.72 to 0.88 |
| II | 30 to 45 t | +10 % | 1.08 to 1.32 |
| III | 50 to 65 t | +12 % | 1.98 to 2.42 |
| IV | 70 to 85 t | +17 % | 2.70 to 3.30 |
| V | 90 to 100 t | +20 % | 3.24 to 3.96 |
| Clan I | 20 to 35 t | +10 % | 0.72 to 0.88 |
| II | 40 to 60 t | +10 % | 1.26 to 1.54 |
| III | 65 to 85 t | +15.5 % | 2.34 to 2.86 |
| IV | 90 to 100 t | +18.5 % | 3.06 to 3.74 |

Every mark: acceleration +175 %, deceleration +150 %, turn rate +25 %. The gauge fills by 10 % a second while MASC is on
and drains by 2 % a second while it is not. At 75 % or over while on, the legs are damaged at once and every half second.

**The equipment's tonnes and slots are not changed.** The original's lab already charges a twentieth of an Inner Sphere
Mech's weight and a twenty-fifth of a Clan one's, rounded, in tonnes and slots alike, and those round to the marks above
at every weight. A test holds the two together. A Mech is Clan by its chassis.

## Decision

`Masc::Online`, Enhanced's column. While MASC is on:

- **Speed.** The drive's target is the mark's share above the throttle's, forward and in reverse, on every tick. No
  stride, no roll.
- **Acceleration and deceleration.** This drive closes on its target by `(target - speed) / 90.5` a tick. +175 % is that
  rate times 2.75 while the target is the faster, +150 % is times 2.5 while it is the slower or the other way. The
  throttle's own lever is the pilot's hand and keeps its 45 ticks.
- **The slope pulls as hard as it did**, no harder. The pull is an acceleration of its own beside the drive's, so a
  drive 2.75 times as strong gives way less: with MASC on, a hill takes and gives less speed. With the pull quickened
  too, the readout moved 11 km/h within a second on `bet1scn1`'s hills, against 7 with MASC off, which is the fault he
  reported in another place.
- **Turning.** The legs' turn rate asked for is 1.25 times itself. *Align legs to torso* turns at its own rate as before.
- **Jump jets.** A commanded jump leaves all of this out until the key is up, as the original's rule does: the drive does
  nothing in the air. The gauge goes on filling, because MASC is still on.
- **The gauge** counts while the switch is on, standing still too. A shutdown switches MASC off and the gauge drains.
- **It is equipment.** A critical hit on any of its slots, or its section lost, ends it for the mission.

**The damage is a share of a leg.** MechWarrior Online's legs hold twice the board game's structure, so its points mean
nothing here by themselves. Each half second takes the share of a leg it would take there (3.06 to 3.74 of 40 points for
the 95-ton Executioner, 7.7 to 9.4 %) from this Mech's own legs, armour untouched, a draw a leg from the mission's shared
random stream. It then goes the way any loss of structure goes: Enhanced holds a leg that fails once, at half its
structure with the Mech limping, and takes it the next time. It rolls no critical hits.

**It switches itself off as a leg gives way** (his word, 23 December 2026: "yes to both, auto shut-off and structural leg
damage"; not MechWarrior Online's as far as its patch notes say). The damage that empties a leg switches MASC off there
and then, before the other leg is struck, and it is heard to stop. For a second after that a press of the key is spent
and switches nothing on: a pilot reaching for it at that moment means to switch it off. After that he may switch it on
again on purpose, and the same rule applies, at once while the gauge is still past the mark. **With a leg lost, MASC is
gone**, whoever took the leg. So MASC can cost one leg and never the Mech.

**How long that takes**, from an empty gauge and whole legs, the key pressed once. The first 7.5 seconds cost nothing.
The spread is over the weights of each mark:

| Mark | Switches itself off, the Mech limping |
| --- | --- |
| Inner Sphere I | 12.0 to 14.5 s |
| II | 13.0 to 16.5 s |
| III | 12.5 to 14.0 s |
| IV | 12.0 to 13.0 s |
| V | 12.5 to 13.0 s |
| Clan I | 12.0 to 17.0 s |
| II | 14.5 to 17.0 s |
| III | 13.0 to 14.0 s |
| IV | 13.0 to 13.5 s |

Switched on again with a full gauge it goes off again within half a second, as the second leg gives way, and a third
press costs the leg after 1.5 to 4 seconds. Going 7.5 seconds in every 45 costs nothing at all.

**The own Mech's figure shows the structure.** The Enhanced HUD coloured it by armour, which MASC's damage does not
touch, so the legs stayed green until one failed. Each section now takes the colour of the worse of its armour and its
structure, in the colours and steps it had, an ammunition explosion's damage among it. The dash's DAMAGE and status
pages and the Clan cockpit's follow. The numbers beside the figures, the target's figure and the Classic HUD do not.

**Classic's column is the original's MASC**, on his word: 0319 in full, the surge with the stride included, because that
is the original. A lost slot takes nothing from it and there is no gauge.

**What the pilot sees and hears under Enhanced.** The speed bar's scale and its top figure are the MASC's while it is on.
A narrow gauge stands along the bar's inner side while it holds any charge, ticked at 75 %, amber, red from there; the
word over the bar turns red with it, and the dash's lamp. The Clan cockpit's systems page gives the per cent. The touch
button stands beside PAUSE, out of the way of JUMP (his word: "it's not a toggle that needs to be reached often"), carries
the gauge along its foot, and is there only while the Mech has a MASC that works. The warning at 75 % is
the original's own malfunction sound (`0xDA`), which this rule has no other use for.

## The net game

The gauge joins the switch in the pilot's own movement state, and his prediction steps it as the server does. The server
draws the damage; it reaches him with the rest of his Mech's damage, which is put over his Mech with no replay. The
stride is not compared under this rule, since nothing reads it. A protocol 32 build could not read the state.

## What replays

A recording replays the rule it stored: none before 147, its column's at 147 (the original's in Enhanced, none in
Classic). A Classic or Enhanced career saved at 147 moves with its column; a Custom one keeps its value.

## Checked

- **Against 147's rule first**: the tests of the readout, the drive and turn, the gauge, the legs and the lost slot fail
  under it. The readout's says why it was changed: 108 to 120 km/h over ten strides, where MASC off holds 97.
- **On the flat** the readout holds one figure over ten strides with MASC on, 115 km/h, 1.185 times the speed without.
  Nine tenths of the speed comes in 75 ticks and not 208, a tenth of it in 83 and not 208, by the drive alone.
- **On `bet1scn1`'s hills**, the Executioner Prime, 25 seconds at full throttle: 347 m against 287 m, and the readout
  moves at most 4 km/h within a second, against 7 with MASC off. The jets' charge is untouched.
- **The legs**, on the same Mech and in a test over every weight: the times above, a late press spent, one leg lost at the
  most however often the key is pressed, the Mech never destroyed.
- **The net game, left on**: it switches itself off in one correction, the limp, the switch and the second's wait being
  the server's, and no snapshot after it differs.
- **The net game** (`mercs-server/tests/masc.rs`): ten seconds of MASC and ten without, past the threshold for two and a
  half: 606 of 607 snapshots agree, the other being a MASC slot shot away on the server. The same under Classic's rule,
  the other there being its malfunction.
- A Mech without MASC, and a recording's ruleset from before 147, step a pressed key bit for bit as none. The kept
  recordings replay every checkpoint.

## To put it back

`MERCS_MASC=original` for the original's in Enhanced, `online` for this in Classic, `off` for none.
