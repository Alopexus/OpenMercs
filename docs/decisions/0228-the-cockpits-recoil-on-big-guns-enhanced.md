# ADR 0228: The cockpit's recoil on big guns (Enhanced)

- Status: **Proposed; the strength and the shapes are the owner's to pick** (built 2026-12-04 on
  `fleet/recoil`, from `36b3e7c1`). On by default under the Enhanced HUD at strength 1 on the
  desktop, off in a headset. `MERCS_RECOIL=<strength>` scales every kick (`0` or `off` none);
  `MERCS_VR_RECOIL=on` (or the VR tab's *Recoil* row) turns it on in a headset. **Unflown.** No
  `RULE`, no protocol, no save field; nothing in the simulation changes.
- **Amended 2026-12-04, night** (`fleet/recoil-2`, from `de4de651`): the owner's calls on the
  list, see *Amendment 1* below: the AC/5 and Ultra AC/5 a light tap, the SRM-6 and Streak SRM-6
  a salvo kick, Arrow IV a big thump, a tube ripple on every SRM and LRM launcher as each missile
  leaves (`MERCS_RECOIL_RIPPLE=<strength>`, `0` or `off` none), never a laser, never the Clan
  nuke. Unflown.
- The plan: design notes, section 2, *Recoil*. The owner's answer
  under it (2026-12-04): "We'll iterate on this to decide how hard weapons should kick. The
  weapon list that you've given looks good to me, LBX Autocannons and matching clan weapons
  should also get the recoil. If you suggest any others that we should consider, I'll give you
  my thoughts. Enhanced only. Classic stays as it is."

## Context

Hits already move the cockpit view: the original's hit jolt (`hit_jolt`, ADR-less, the
recovered keys), sized and turned under the Enhanced HUD, and the displays' shake
(`cockpit_instruments`, `shaken`). An Enhanced explosion near the eye shakes the camera too
(`debris::shake`). Firing moved nothing: an AC/20 left the view as still as a small laser.

## Decision

`crates/mercs-client/src/recoil.rs`, read by the cockpit view alone.

### Which weapons kick

From the records (`mercs_sim::weapon_catalog`), not the names, but for the light LB-X:

| Class | Rule on the record | Records |
|---|---|---|
| AC/20 | autocannon type (5), 20 damage a shot | `AC20`, `cLBAC20`, `cuAC20` |
| AC/10 | autocannon type, 10 damage a shot | `AC10`, `LBAC10`, `cLBAC10`, `cuAC10` |
| light LB-X | autocannon type, an `LBAC` name | `cLBAC2`, `cLBAC5` |
| PPC | type 6 | `PPC`, `erPPC`, `cerPPC` |
| Gauss | type 7 | `GAUSS`, `cGAUSS` |
| heavy salvo | launcher type (4), a cycle of at least 15 damage | `LRM15`, `LRM20`, `cLRM15`, `cLRM20` |

An LB-X record holds nothing a plain autocannon's does not (`AC10` and `LBAC10` differ in their
heat alone), so the light LB-X are known by name. The archive has no plain Clan AC/10 or AC/20:
the Clan's are the LB-X and the Ultra (`cuAC10`, `cuAC20`), both taken as the equivalents.
**A heavy salvo** is the LRM-15 and LRM-20: an SRM-6's or a Streak-6's 12 is under the line, and
the Clan nuke (`cNUKE`, one missile) is not a salvo. Every other record is still. The census is
the test `recoil::tests::the_census_kicks_the_owners_list_and_nothing_else` (it prints each
record's line).

### The kick

A named `Shape` a class: the view pitched up, a little yaw toward the side that fired and a roll
away from it (none from the centre torso or the head), the eye pushed back along the torso, a
quarter-sine rise and a smooth return (`1 − 3t² + 2t³`). At strength 1:

| Class | Pitch up | Yaw | Roll | Push | Rise | Settle |
|---|---|---|---|---|---|---|
| AC/20 | 1.6° | 0.5° | 0.6° | 6 cm | 50 ms | 320 ms |
| AC/10 | 0.9° | 0.3° | 0.35° | 3.5 cm | 50 ms | 250 ms |
| light LB-X | 0.35° | 0.12° | 0.12° | 1.2 cm | 40 ms | 180 ms |
| PPC | 0.8° | 0.25° | 0.4° | 2.5 cm | 60 ms | 250 ms |
| Gauss | 1.2° | 0.4° | 0.3° | 9 cm | 35 ms | 360 ms |
| heavy salvo (LRM-20) | 0.7° | 0.2° | 0.5° | 2 cm | 100 ms | 400 ms |

An LRM-15 is three quarters of the LRM-20's. A salvo kicks once, at its first missile (as the
rumble does). The first shots of one step are summed into one kick (an alpha strike's sides'
yaws and rolls cancel); a kick within 9 ticks (50 ms) of the last one's start joins it; later
kicks add to those still playing. Every channel is held under the cap (3°, 1.2°, 1.5°, 15 cm at
strength 1) by a soft knee from 60 % of it, so a single AC/20 is untouched and a held trigger
never passes it. The lever scales the kicks and the cap together.

### What moves, and what does not

- **The seat's camera** (`Client::placement`, the cockpit view only): the pitch and yaw as the
  hit jolt's, the push on the eye, the roll on the view's up. Never `Client::viewer_eye`, so the
  simulation is told of no kick; never the shadows' steady frame (`steady_placement`).
- **The cockpit with it.** The cockpit's pass is drawn from the camera less the kick's turn
  (`Client::cockpit_pass_of`), the interior and the remade torso about the eye the push moved, the
  archive's shell moved by the push, and the player's own remade body (its arms) from the eye
  before the push. So the dash, its displays and the arms stay put on the screen and the world
  kicks behind them. Under a hit's jolt the cockpit still swims as the original's does; the
  recoil's turn alone is taken back.
- **The HUD** stays on the screen. Its reticle is the simulation's aim projected through the drawn
  camera (`Client::reticle`), so it moves with the world and still marks where the shots go (the
  review's lines give its pixel and where the middle would have left it).
- **The displays' shake** on a hit (`cockpit_instruments`) is beside it and unchanged: a recoil
  does not shake the displays, and the two add when a hit lands mid-kick (the camera's kick plus
  the displays' own).
- **The outside views** (chase, the external cameras) never kick.
- **Whose shots.** The player's own Mech's (`pilots[0].mech.last_shots`, the step's): in a net
  game the prediction's, and a step whose first shots are the last step's again (the prediction
  presented twice between its steps) kicks nothing. While a downed co-op player watches another
  pilot (pilot 0 is then the watched one) nothing kicks; a remote pilot's firing never does.
  A replay kicks as its pilot fired.

### Classic and the headset

**Classic has none** at any lever value (`recoil::in_force`, the Enhanced HUD's switch). **A
headset has none** unless asked: `graphics_settings::Graphics::vr_recoil`, off by default, shown
as the VR tab's *Recoil* row (title Graphics and the mission menu, under the Enhanced HUD only),
`MERCS_VR_RECOIL` over it. On, the kick's turn throws the cockpit round the head as the jolt's does
(`vr_head`, under `MERCS_VR_JOLT`'s rule), its roll on the cockpit's up; the push is the
desktop's alone.

## Evidence

- Unit tests (`recoil::tests`): the census; the curve (a peak at the rise's end, half the kick in
  a third of the rise, a monotone return, nothing after the settle); kicks adding under the cap;
  an alpha strike as one kick, a prediction's repeat and a laser kicking nothing; Classic never
  kicking at any lever value; the headset's setting off by default; the held kick; the turn back.
  `graphics_settings`' test of the new field; the mission menu's VR tab.
- Stills (`--probe recoil-review sig2scn1 --mech catapult|commando`, the seat with the Enhanced
  HUD, 1920x1080, built at `b58e52b4`): `<lane-scratch>\recoil\stills\00-contact-sheet.png`
  (rest and the AC/20, PPC, Gauss and LRM-20 peaks at strengths 0.5, 1 and 2, both cockpits) and
  `00-contact-sheet-strip.png` (an AC/20 every 33 ms over 400 ms). Every kicked picture differs
  from the rest; the cockpit and the arms stand still on the screen and the world moves. The
  reticle stood on the unkicked aim in every picture (an AC/20 at strength 1 moves it 26 pixels
  down and 8 left, with the world). **The control**: the same run with the Enhanced HUD off
  (`<lane-scratch>\recoil\classic-control\`) drew every kick as the rest's picture, to the
  pixel.

## Cost

A few matrix operations a frame while a kick plays; and while it plays the player's own remade
body is drawn in a pass of its own (as a headset's eye draws it). Not timed.

## Amendment 1 (2026-12-04, night): the owner's calls on the list

His words on the first lane's report: "Yes, a light tap for the LB-X 2 and 5. ... a light tap for
the AC/5 and Ultra AC/5 seems appropriate too. SRM-6 and Streak SRM-6, yes perhaps even a slight
bit of cockpit shake as each missile leaves the tube as any size of SRM or LRM launcher is
firing. Arrow IV, big thump, yes. The Clan nuke can't be fired by a mech as far as I know. Lasers
shouldn't have any kick, ever." The strength stays his to pick on a flight (`MERCS_RECOIL` as it
was).

### The classes now

Still from the records, the lasers asked first:

| Class | Rule on the record | Records |
|---|---|---|
| **never** | a laser's type (0, 1, 2), whatever else it carries | every laser, standard, ER and pulse, and any future one |
| AC/20 | autocannon type (5), 20 damage a shot | `AC20`, `cLBAC20`, `cuAC20` |
| AC/10 | autocannon type, 10 damage a shot | `AC10`, `LBAC10`, `cLBAC10`, `cuAC10` |
| light autocannon | autocannon type, 5 damage a shot, or an `LBAC` name | `AC5`, `uAC5`, `cuAC5`, `cLBAC5`, `cLBAC2` |
| PPC | type 6 | `PPC`, `erPPC`, `cerPPC` |
| Gauss | type 7 | `GAUSS`, `cGAUSS` |
| **Arrow IV** | type 10 | `ArrowIV`, `cArrowIV` |
| heavy salvo | a launcher (type 3 or 4) of more than one missile, a cycle of at least 15 damage | `LRM15`, `LRM20`, `cLRM15`, `cLRM20` |
| **salvo** | the same, a cycle of at least 12 | `SRM6`, `cSRM6`, `cSSRM6` |

The AC/2s (`AC2`, `cuAC2`) stay still, as do the machine guns, the AMS, the flamers, NARC, the
torpedo and **the Clan nuke** (`cNUKE`: one missile, so neither a salvo nor a ripple; his reason,
"can't be fired by a Mech"). Every class above is the same under each pace the simulation lays
on a mount (the records, the retimed, the balance pass's and the range pass's, Enhanced's from
`RULE` 103), so what flies is what the census says.

| Class | Pitch up | Yaw | Roll | Push | Rise | Settle |
|---|---|---|---|---|---|---|
| Arrow IV | 1.75° | 0.55° | 0.75° | 8 cm | 70 ms | 500 ms |
| salvo (SRM-6) | 0.42° | 0.12° | 0.3° | 1.2 cm | 60 ms | 300 ms |
| tube pulse (each step's missiles) | 0.12° | 0.04° | ±0.10° | 0.4 cm | 12 ms | 70 ms |

Arrow IV is at or above the AC/20 on every channel and settles slower; a single one stays under
the cap's knee. The SRM-6's salvo is under an LRM-15's (three quarters of the LRM-20's) on every
channel. The AC/5s take the light LB-X's tap as it was built.

### How a salvo's missiles leave the tube

**One at a time, never together.** The simulation's firing loop (`weapons::update_slot`, the
original's cadence loop) lets one projectile go each `cadence_ticks` of the slot's class, and
the client steps one tick at a time, so each missile is a `FiredShot` of the step it leaves on,
the cycle's first marked `first_of_cycle`. The first leaves one cadence after the trigger. Under
Enhanced (the range pass) the launchers' cadences are:

| Launcher | Missiles | Apart | The salvo's span, first to last |
|---|---|---|---|
| LRM-20, Clan LRM-20 | 20 | 11 ticks (61 ms) | 1.15 s |
| LRM-15, Clan LRM-15 | 15 | 11 ticks (the records' 22, rippled as the LRM-20 under L-B) | 0.85 s |
| LRM-10, Clan LRM-10 | 10 | 11 ticks (the records' 45) | 0.55 s |
| LRM-5, Clan LRM-5 | 5 | 45 ticks (249 ms) | 0.99 s |
| SRM-6, Clan SRM-6 | 6 | 60 ticks (331 ms) | 1.66 s |
| SRM-4, SRM-2, Clan SRM-4 and -2 | 4, 2 | 45 ticks | 0.75 s, 0.25 s |
| Streak SRM-2, -4, -6 (Clan) | 2, 4, 6 | 45 ticks | 0.25 to 1.24 s |
| the inferno SRMs and Streaks (`Inf SRM`, `InfSSRM`, `cInfSRM`, `cInfSSRM`) | 2 | 60 ticks | 0.33 s |

So **nothing is staggered in presentation**: a pulse starts on each missile's own step.

### The ripple

`recoil::ripples`: every launcher of type 3 or 4 with more than one missile a cycle, the
infernos with them (they are SRM launchers); not the Clan nuke, NARC, the torpedo or Arrow IV.
Each step's departing missiles start **one tube pulse** (`recoil::TUBE`; two launchers fired
together sum), never joined to a kick or another pulse, its yaw toward the side that fired and
its **roll changing side each pulse**, so a salvo shakes rather than leans. At an LRM's 61 ms the
pulses run together into a buzz under the salvo's kick; at an SRM-6's 331 ms each stands apart.
The salvo's kick (where its class has one) still starts once, with the first missile, and its
first pulse rides on it. The pulses add to the kicks before the soft cap, so the sum never
passes it. `MERCS_RECOIL_RIPPLE=<strength>` scales the ripple alone, on top of `MERCS_RECOIL`
(1 unset; `0` or `off` drops the shake and keeps the kicks).

A step whose shots are all the last step's again (a net game's prediction presented twice)
starts nothing; the comparison now takes the step's every shot, not only the cycles' first, so a
ripple's later missile is not started twice either.

### Evidence (amendment 1)

- Unit tests (`recoil::tests`, 14, at `b094a3ba`): the census (the printed table; the kicking set
  and the rippling set exact; every class the same under all four paces; the nuke neither); the
  new classes' sizes against his words; **lasers never** (all thirteen laser records under the
  records' and Enhanced's pace, fired through a whole cycle, start nothing; a made-up laser of an
  AC/20's damage, twenty beams and an LB-X's name neither); **each missile ripples as it leaves**
  (every SRM and LRM launcher under the records and Enhanced: the missiles leave `cadence_ticks`
  apart, one pulse a missile on its own tick, the salvo's kick once); one LRM-20 salvo tick by tick
  (each of the 19 later missiles lifts the view off the kick alone, neighbouring pulses' rolls
  lean opposite ways, under the cap, still at the end, the ripple's lever at 0 keeps the kick
  alone); an SRM-6's six pulses 60 ticks apart; Classic plays nothing for the new classes or the
  ripple at any lever.
- Stills (`--probe recoil-review sig2scn1 --mech atlas`, the AS7-D Atlas: AC/20, LRM-20, SRM-6,
  four medium lasers; the seat with the Enhanced HUD, 1920x1080, built at `8ac34921`):
  `<lane-scratch>\recoil\r2\stills\00-contact-sheet.png` (rest; the AC/5, SRM-6, Arrow IV
  and LRM-20 peaks at strength 1; the Classic control beside each),
  `00-contact-sheet-strip-crops.png` (one LRM-20 salvo every 17 ms, a frame at 60 Hz, from its
  first missile to 1394 ms, 1:1 crops round the middle; the frames' crops in
  `atlas\strip-crops\`), and `01-lrm20-ripple-trace.png` (the same salvo's pitch and roll each
  tick, with the ripple and without). The review's checks: 88 of 88 pictures written, 76 of 76
  kicked pictures differ from the rest, the reticle on the unkicked aim in 88 of 88. At the
  peaks the reticle stands 6 pixels below the middle for the AC/5, 7 for the SRM-6, 13 for the
  LRM-20 and 28 for Arrow IV (the AC/20's was 26). Through the ripple, once the salvo's kick has
  settled (500 to 1200 ms), it moves between 0 and 2 pixels down and 0 to 1 left, missile by
  missile: slight, as asked; `MERCS_RECOIL_RIPPLE=2` doubles it. **The Classic control** (the
  Enhanced HUD off) drew every kick as the rest's picture, to the pixel.
- The review's strip frame at 0 ms (no kick yet) differs from `rest.png` in the radar display's
  corner alone (33,477 pixels in 1508..1920 x 0..294: its map texture refreshed between the two
  frames), as in the first lane's strip; not the kick.
