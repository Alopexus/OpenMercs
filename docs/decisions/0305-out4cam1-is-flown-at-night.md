# ADR 0305: OUT4CAM1 is flown at night, in both presets, under out3's night and its dome

Status: built, unflown (2026-12-20). **A departure in both presets**, Classic and Enhanced, on the owner's
decision of 20 December 2026 ("Yes, after MAS4 is approved"; he approved MAS4's night in both presets from ADR
0292's sheets the same day). Drawing only: no `RULE` version, no save, protocol or recording change. The
simulation reads none of it (its fingerprint is the same by day and by night, below).

## What was found

A read of both Titanium builds' day clock and planet records found two planets where every original file except
the 16-bit `SKYGND.PAR` says night: rog1 (MAS4CAM1, ADR 0292) and out4.

- **`out4scn1`**, flown by the contract `OUT4CAM1`, is on planet record `out4plt1`, whose `INIT` authors start
  phase 3 in both archives: a 19:00 start, the night stage, palette slot 8. Its palette group is `gr0npal1`
  (slots `16 16 16 16 17 17 17 17 18 18 18 18`), which names `GREE0NNI` at slot 8. Its day is 1,000,000 seconds,
  so nothing turns in flight.
- **The 8-bit build's `SKYGND.PAR`** gives `out4` exactly the numbers of its `night` template
  (`globalintensity=50 grounddelta=40 shadowtable=7 gclip=1500,20000,50000`). The briefing says "Night".
- **The 16-bit build's `SKYGND.PAR`** gives `out4` the daylight record twenty other keys share
  (`amb=30,30,35 wa=255,255,200 wb=155,155,155 sky=64,64,255`, no fog), and its dome draws what out4's registry
  binds: a day cloud sheet (`OUT1CLOU` on `0x18C`), the sun (`MCC1SUN` on `0x17D`), a moon (`SIG1MOON` on
  `0x17C`) and a sunlit ring of mountains (`OUT1MNTE`, `N`, `S`, `W`, mean RGB 131 to 148, 144 to 162, 190 to
  214). This project flew it by day in both presets.

## Which night: the candidates, measured

No 16-bit night record exists for out4, so it borrows one, as rog1 borrows mcc2's. The candidates are the eight
scenes the 16-bit file flies at night. Each was measured on eight counts (the palette groups, phases and 8-bit
records from the day-clock census; the records from the shipped `SKYGND.PAR`; the domes from each scene's own
registry, `environment::night_census_tests::the_night_candidates_for_out4`, whose outline column is the share of
texels whose coverage agrees with out4's own image on the channel):

| Candidate | Palette group | Start | 8-bit record | `gclip` | `globalintensity`, `shadowtable` | Fog | Moon on `0x17C` | Ring outline vs out4's | Shares |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| out4 itself | `gr0npal1` | 19:00 | night | 15000,500000,500000 | 60, 7 | none | `SIG1MOON` | 100% | |
| **out3** | **`gr0npal1`** | 17:00 | dawn/dusk | **15000,500000,500000** | **60, 7** | **none** | **`SIG1MOON`** | **95 to 100%** | **6** |
| gra5 | `tb0npal1` | **19:00** | **night** | 5000,500000,500000 | **60, 7** | **none** | none | **94 to 99%** | **5** |
| gra2 | `tb0npal1` | **19:00** | day | 5000,500000,500000 | **60, 7** | **none** | none | **94 to 99%** | 4 |
| tra3 | `t30npal1` | 07:00 | **night** | **15000,500000,500000** | **60, 7** | density 0,0,40000 | `TRA3MOON` (63%) | **95 to 99%** | 4 |
| sol3 | `s20npal1` | **19:00** | **night** | 5000,500000,500000 | **60, 7** | **none** | `TRA3MOON` (63%) | no ring | 4 |
| bet2, bet4 | `cy0npal1` | 05:00 (8-bit 19:00) | own (50, 40, 7) | 5000,500000,500000 | **60, 7** | **none** | `BET2MOON` (63%) | **95 to 99%** | 3 |
| mcc2 (MAS4's) | `br0npal1` | **19:00** | **night** | 1500,500000,500000 | 130, 15 | `0,0,10`, complete at 128,000 | `MCC2MOON` (73%) | 81 to 86% | 2 |

**out3 is chosen.** It is the only scene in out4's palette group (`gr0npal1`); every key of its 16-bit record a
night does not lend is out4's own word for word, and it has no fog where out4 has none, so out4 by night differs
from out4 by day only in its ambient, its two lights and its fill; it binds out4's moon image; and its ring of
mountains (`OUT3MNTE`, `N`, `S`, `W`) is out4's ring painted at night (95 to 100% of out4's outline, mean RGB
37 to 51 against 131 to 148). It differs in two ways: its planet starts at 17:00 (the 8-bit build's dusk record),
and its registry binds no cloud sheet and no sun, so out4 by night has neither.

**The runner-up is gra5** (19:00 and the 8-bit `night` numbers, the same light as out3's word for word, a ring
94 to 99% of out4's outline; but another palette group, another `gclip`, no moon, and a ring painted dark brown
under a brown fill, `7,5,1`). mcc2, the night MAS4 borrows, shares only the start and the 8-bit numbers.

## The rule

1. **The table.** `mercs_app::environment::BORROWED_LOOKS` holds every scene flown under another's record, each
   row with its scene key, its contract, its own lever, its default record and its kind (a night; a twilight
   would be a second kind). ADR 0292's rog1 is its first row and goes through the same code; `MERCS_MAS4_NIGHT`
   answers exactly as before. No scene outside the table moves.
2. **The record.** `out4scn1` flies under out3's light and sky by default (`amb=0,0,0`, `wa=55,55,55`,
   `wb=25,35,25`, `fog=0,0,0`, `density=0,0,0`, `sky=0,0,15`, `skyAnim=.01,.05`), its ground keys its own.
3. **Classic's sky: the night's dome**, lent as ADR 0292 lends it (`lend_night_dome`): out4's dome takes out3's
   images channel by channel, 17 faces lent, the sun's and the cloud sheet's faces set aside (`0x17D`, `0x18C`),
   as out3's own assembly sets them aside. The result is out3's dome face for face and image for image
   (`out4_at_night_draws_out3s_dome`).
4. **Enhanced** draws its own sky (the modern sky with out4's recipe and the night's terms: a moon and stars
   where the light reads as night).
5. **The lever:** `MERCS_OUT4_NIGHT` unset is the new default; `off` (or `day`) is the day as flown before; a
   record's key (`gra5`) flies that scene's night, record and dome.

**Where this departs from the 8-bit record**: as for MAS4, its night is black above the horizon with no dome and
its light a level through the night palette; here the light is out3's 16-bit RGB record and the sky out3's
16-bit dome.

**What it looks like** (self-tests of `out4scn1` at 5, 40 and 75 s, seat and chase, the reviewed package's
remade world and plants on). Classic: a navy sky (`0,0,15`) with no clouds over out4's own ring of mountains,
painted dark blue-grey, its tall western spire where it was; the ground near black; the HUD, the radar and the
target pane clear; the player's Mech from outside a dark but readable silhouette, the targets dark shapes.
Enhanced: an overcast night sky with stars, the ring dark blue, the ground dark green, the Mech and the targets
dark, the HUD clear. Nothing foreign stands on the horizon. Under `MERCS_OUT4_NIGHT=gra5` Classic's ring is gra2's
(dark brown and red) under a brown-black fill; in Enhanced gra5's night differs from out3's by at most 11 levels a
channel (mean 1.8), since their lights are the same record. At 75 s the self-test's Mech has left the mission
area in Classic ("Exiting Mission Area... Mission failed"), its Mech lies wrecked with fires round it, and the
ground near the camera is lit as by day, the same within one level in the day and both night rows (the light's
source was not traced; it is neither the record nor the dome).

**Measured against the build before** (75 s, 13,651 steps): the simulation's fingerprint is the same by day, at
the new default, under `off` and under gra5: Classic `0x76e35d956604d694`, Enhanced `0x19c06bec3377681c`. Every
frame of `MERCS_OUT4_NIGHT=off` equals the build before (25 Classic, 27 Enhanced). rog1 at its default and under
`MERCS_MAS4_NIGHT=off`, both presets, equals the build before frame for frame (25 and 27 each; fingerprints
Classic `0xcaa6c7376830e87f`, Enhanced `0x76b6b5d98b1dad8c`, ADR 0292's). Under Classic, the donor `out3scn1`
and the day scenes `out1scn1` and `gra1scn1`: 0 of 24 frames differ each. Controls that must differ do (out4's
day against the new default: 21 of 25 Classic, 21 of 27 Enhanced; the new default against gra5: 19 of 25).

## What does not change

- The simulation, every save, recording and the protocol. The day clock still starts every mission at noon.
- Every scene but rog1's and out4's, in both presets.
- The windscreens still reflect out4's own cloud sheet flattened onto the night's fill.

## Tests

`mercs-app` `environment::out4_night_tests`: `out4_takes_out3s_night_and_keeps_its_ground`,
`the_default_is_out3s_night_and_the_lever_keeps_the_day`, `out4_flies_at_night_by_default_and_no_other_scene_moves`,
`every_row_has_its_own_scene_and_its_own_lever`, and against the archive `out4_at_night_draws_out3s_dome` and
`every_rows_default_is_a_shipped_night_and_leaves_its_ground`; the measurement,
`environment::night_census_tests::the_night_candidates_for_out4` (`--include-ignored`, `MERCS_PRJ`). ADR 0292's
tests pass unchanged.

## To put the original's behaviour back

`MERCS_OUT4_NIGHT=off` (or `day`): out4 by day under its own record and its own dome, as the 16-bit build draws
it and as this project flew it before. `MERCS_OUT4_NIGHT=gra5` flies the runner-up's night (record and dome).
