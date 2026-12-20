# ADR 0292: MAS4CAM1 is flown at night, in both presets, under mcc2's night and its dome

Status: built, unflown (2026-12-20). Since ADR 0305 (out4's night) this is the first row of the general table
`mercs_app::environment::BORROWED_LOOKS`, through which rog1's and out4's nights both go; `MERCS_MAS4_NIGHT`
answers as before. **A departure in both presets**, Classic and Enhanced, on the owner's
decision of 20 December 2026. Drawing only: no `RULE` version, no save, protocol or recording change. The
simulation reads none of it (its fingerprint is the same by day and by night, below).

## What was found

A tester's report: "The original mission actually took place at night in MW2 DOS/Win95 and titanium might have
changed it to a day time mission." The read (item 43, `docs/formats/palette.md`, *The base slot and the day
clock*):

- **The planet says night in both Titanium builds.** `rog1plt1`'s `INIT` authors start phase 3, which both
  builds' day clock turns into a 19:00 start (16-bit `0x10071264`, `0x1001F546`; 8-bit `0x100642D4`,
  `0x10015F3D`): stage 3, palette slot 8. rog1's palette group (`br0npal1`, slots `4 4 4 4 5 5 5 5 6 6 6 6`,
  which mcc2 shares) names `BROW0NNI` there, whose entries 96 to 111 are black or nearly (`0,0,0` to `4,0,8`).
- **The 8-bit build's `SKYGND.PAR`** (dated 15 September 1996) gives `rog1` exactly the numbers of its `night`
  template (`globalintensity=50 grounddelta=40 shadowtable=7 gclip=1500,20000,50000`), the same as its `mcc2`.
  It authors no light, fog or sky colour (its parser reads none): night comes from the palette, and its sky is
  one fill above the horizon in palette entry 96 (ADR 0089 §4), black under `BROW0NNI`. So the 8-bit build
  opened MAS4 at night, with a black sky. Nobody has watched it run; no DOS or Windows 95 file is on this PC.
- **The 16-bit build's `SKYGND.PAR`** gives `rog1` the daylight record twenty other keys share
  (`amb=30,30,35 wa=255,255,200 wb=155,155,155 fog=200,200,200 sky=64,64,255`), and its dome draws what rog1's
  registry binds: a day cloud sheet (`ROG1CLOU`), the sun (`MCC1SUN` on `0x17D`) and a sunlit ring of mountains
  (`ROG1MNTE`, `N`, `S`, `W`). This project, which starts every mission's day clock at noon and lights by the
  16-bit records in both presets, flew MAS4 by day.

## The decision

The owner, 20 December: "Night in both presets", under **mcc2's night** (the only scene with a 16-bit night
record that shares rog1's palette group, its start phase 3 and its 8-bit `night` numbers), with a lever for the
day and for bet2's night; Classic's sky to be darkened as part of it, a look for him to approve.

## The rule

1. **The record.** `rog1scn1` flies under mcc2's light, fog and sky by default (`amb=10,10,10`,
   `wa=35,35,55`, `wb=0,0,30`, `fog=0,0,10`, `density=0,0,64000`, `sky=0,0,20`, `skyAnim=.01,.05`), its
   ground keys its own (`mercs_app::environment::lay_mas4_night`). No other scene's record moves.
2. **Classic's sky: the night's dome.** Measured on the build before, under the lever: the record changed the
   frame's fill (`0,0,20`) and the light, but Classic's dome, drawn unlit as the original draws it, kept rog1's
   day images (both scenes' domes draw 18 faces on the same registry channels; each scene's registry binds its
   own images). mcc2's registry binds the night's counterparts: the same ring of mountains painted at night
   (`MCC2MNTE`, `N`, `S`, `W`, mean RGB 3 to 7 against rog1's 106 to 121, 121 to 137 and 165 to 184), its two
   moons (`MCC2MOON` on `0x17C`, a channel rog1 leaves unbound), no sun, and the cloud sheet `MCC1CLOU`. So
   wherever the original's dome is drawn (Classic; and Enhanced only under `MERCS_SKY=original`), rog1's dome
   takes the night scene's images channel by channel (`mercs_app::environment::lend_night_dome`): the sun's
   face is set aside as mcc2's own assembly sets it aside, and the moons' face, which rog1's assembly had set
   aside for want of an image (`MissionWorld::backdrop_omitted`, new, drawn by nothing), is drawn. The result is
   mcc2's dome face for face and image for image (`rog1_at_night_draws_mcc2s_dome`). Nothing is lit anew.
3. **Enhanced** draws its own sky (the modern sky with rog1's recipe and the night's terms), as item 43 showed
   it; its frames under the new default are those of the build before under `MERCS_MAS4_NIGHT=on`.

**Where this departs from the 8-bit record** (the one Titanium build whose MAS4 night is known to be drawn):
its night is black above the horizon with no dome, no clouds and no moons; its light is a per-face level of
`globalintensity` 50 through the night palette's ramps. Here the light is mcc2's 16-bit RGB record (D7 chose
the 16-bit build's authored lights for both presets), and the sky is mcc2's 16-bit dome. Classic's sol1 took
the 8-bit build's black on the owner's word (ADR 0089 §4); MAS4's sky follows mcc2's, which the owner named.

**What it looks like** (self-tests of `rog1scn1` at 5, 40 and 75 s, seat and chase, with the reviewed package's
remade world and plants): Classic's sky is now navy (`0,0,20`) under grey cloud streaks, over mcc2's ring of
dark mountains whose peaks catch a warm light, above near-black ground; the moons sit faint behind the clouds
to the south. The ring's outlines are mcc2's, not rog1's: rog1's tall blue spire to the west becomes a broader
dark mass. The HUD, the radar and the target pane read as before; the scene's structures are black outlines
against the dark ring, and the Mechs are dark under mcc2's light, as Enhanced's are. Under
`MERCS_MAS4_NIGHT=bet2` Classic's ring is bet2's own, which paints a city's towers on rog1's horizon.

**Measured against the build before** (75 s, 13,651 steps): the simulation's fingerprint is the same by day, at
the new default and under bet2, on both builds: Classic `0xcaa6c7376830e87f`, Enhanced `0x76b6b5d98b1dad8c`
(item 43's numbers). Every frame of `MERCS_MAS4_NIGHT=off` equals the build before unset, both presets (25 and
27 frames); every Enhanced frame at the new default equals the build before under `MERCS_MAS4_NIGHT=on` (27);
Classic's frames at the new default differ from that night only above the horizon (rows 0 to 302 of 600, none
below). `mcc2scn1`, `gra1scn1` and `tra1scn1` under Classic: 0 of 24 frames differ each.

## What does not change

- The simulation, every save, recording and the protocol. The day clock still starts every mission at noon
  (the other 27 planets that do not start at noon are item 74's question, not this one).
- Every other scene, in both presets, to the pixel (below).
- The windscreens still reflect rog1's own cloud sheet flattened onto the night's fill (`0,0,20`), as before
  under the lever.
- The briefing: the archive's text is not this project's to change, and neither it (as far as it can be found
  as text) nor the player manual says the mission is flown by day.

## Tests

`mercs-app` `environment::mas4_night_tests`: `the_default_is_mcc2s_night_and_the_lever_keeps_the_day`,
`rog1_flies_at_night_by_default_and_no_other_scene_moves`,
`a_lent_dome_takes_the_nights_images_and_sets_aside_what_it_leaves_unbound`, and, against the archive,
`rog1_at_night_draws_mcc2s_dome` (`--include-ignored`, `MERCS_PRJ`).

## To put the original's behaviour back

`MERCS_MAS4_NIGHT=off` (or `day`): rog1 by day under its own record and its own dome, as the 16-bit build draws
it and as this project flew it before. `MERCS_MAS4_NIGHT=bet2` flies bet2's bluer night (record and dome).
