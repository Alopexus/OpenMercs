# The remade sound library: Kh0rnz's recordings

**Provided by Kh0rnz for OpenMercs** (delivered to the owner 2026-11-14).
Kh0rnz is a professional foley artist who made the sounds of MechWarrior
Living Legends among other projects. He gave them to the project free of
charge (the owner, checklist 23), and the owner will credit him in the
OpenMercs credits before release.

These are Enhanced's default (the owner, checklist 23). Under Enhanced they
play in place of the original's sounds for the weapons and events their
pools name, and everything else plays the original's. *Weapons, Mech deaths
and the reactor* set to ORIGINAL on the Options page's Presentation tab
(or `MERCS_AUDIO_LIBRARY=original` for a run) plays the original's
throughout. Classic always plays the original's. ADR 0208 has the catalogue
of every file he sent, how each was converted, and why each pool is what it
is.

## What is here

- The weapons' pools are **the owner's selections of 2026-12-10** from
  Kh0rnz's second delivery (26 samples): the AC/2, AC/5, AC/10 and AC/20
  three `HQ` takes each (the Ultra and LB-X autocannons borrow the pool of
  their size), the two Gauss takes, three LRM 5 files for the LRM 5 and 10
  and three LRM 20 files for the LRM 15 and 20, one SRM file a size (the
  Streaks take their size's), and three Arrow IV takes. Each is cut where
  the shot goes quiet: 200 ms after its last 10 ms above -45 dB of its own
  peak, faded over those 200 ms (his note: "Shorten the files, they run
  much longer than they need to").
- The lasers, the PPC, the five Mech death blasts and the reactor's three
  are checklist 23's picks, cut 50 ms after the last 10 ms above -60 dB of
  the sample's own peak, with a 30 ms fade. The owner took none of the
  second delivery's lasers (2026-12-10). After checklist 10 (2026-12-11)
  the large pulse and medium pulse keep these (they are his `MW2 LP` and
  `MW2 MPL`), the small pulse plays `mw2-spl.ogg` (`MW2 SPL.wav`, pool
  `small_pulse`), and the large laser and every other laser play the
  archive's.
- All are mono Ogg Vorbis at 44.1 kHz, quality 5, a gain and nothing else
  (no EQ, no compression). Each pool is set as near the original sound it
  replaces, by their loudest 400 ms (EBU R128 momentary loudness), as a
  true-peak ceiling of -1 dBTP allows. The leading silence is trimmed.
- `library.json`, the manifest the game reads: the pools (their files, a
  playback `gain_db`, `rate`, `pitch_spread` and `max_voices`), which weapon
  records take which pool (the catalog's own names,
  `mercs_sim::weapon_catalog`), and which events.
- `library-checklist-23.json`, the library as flown before 2026-12-10 (one
  recording a weapon pool, checklist 23's picks), and the eleven files only
  it names (`ac-5-8-v2.ogg`, `ac-10-1-v4.ogg`, `ac-20-shot-1-v2.ogg`, the
  `uac*` and `lbx*` files, `mw-2-gauss-1.ogg`, `mw-2-lrm-20-2.ogg`,
  `mw-2-srm-1.ogg`). `MERCS_AUDIO_LIBRARY_MANIFEST=library-checklist-23.json`
  plays it for a run.

## The held loops (ADR 0275)

- `lmg-loop-hq.ogg` and `hmg-loop-hq.ogg`, his machine gun loops for the
  `MGun` and the `cMGun` (pools `mgun` and `cmgun`): a loop of about 2.8 s
  each, cut where its ends meet; played from a burst's first shot round and
  round while the shots come, and let go with a short fade when they stop.
- `jump-jets.ogg` and `jump-jets-end.ogg` (pool `jump_jets`): the player's
  jets, **stereo** (his exception of 2026-12-10: heard from the cockpit),
  played from the start as they light, round from 5.25 s while they burn,
  and the end once as they stop.
- `fire-large.ogg` (pool `wreck_fire`): a burning wreck's fire, held at the
  wreck while it burns, at the original fire cards' level and range.
- A pool's `held` says how it is held (`hold_s`, `least_s`, `release_s`,
  `fade_in_s`, the `tail`), a sample's `loop_start` where it goes round
  from (in its samples), a pool's `stereo` that its files keep two
  channels. `MERCS_AUDIO_LOOPS=off` plays the machine guns, the jets and a
  wreck as flown.
- **Since lane sfxc (2026-12-12)**: `mg-loophq.ogg` (pool `mgun_together`,
  his `MG loopHQ`, 3.0 s of loop): a burst of two or more `MGun` of one
  place firing on one frame (the held block's `together` on `mgun`); the
  Clan gun keeps its own. The vehicles' engines, mono, cut by the same
  method: `tank-hq.ogg` (`engine_tank`: `TANKA`, `TANKC`),
  `tank-heavy-hq.ogg` (`engine_tank_heavy`: `TANKE`), `wheeled-tank-hq.ogg`
  (`engine_wheeled`: `TANKB`), `hover-vehicle-hq.ogg` (`engine_hover`:
  `SAVANNA`, `PEGASUS`, `VEHICLEI`) and `helicopter-hq.ogg`
  (`engine_helicopter`), each placed at its vehicle while it is alive and
  within 500 m, the six nearest placed loops sounding. The manifest's
  `vehicles` names a chassis's engine; its `sound_tasks` a sound task's
  sound the library plays in its place (`helicptr`, the helicopter's own
  rotor task, and `mecfire1`, the fire cards, which take `wreck_fire`).
  `MERCS_AUDIO_LOOPS=off` plays these as flown too: the archive's rotor and
  crackle, the ground vehicles silent, the guns' own loops.

## The gait changes and the landings (ADR 0208, 2026-12-11 and 2026-12-12)

- The player's gait changes are the archive's (his word on checklist 10:
  "The gait change sounds can change back to the game's originals").
  `mech-acclerate-to-walk.ogg`, `mech-acclerate-to-run.ogg` and
  `mech-stop.ogg` (pools `gait_walk`, `gait_run`, `gait_stop`, stereo) are
  named only by `library-checklist-10.json`.
- `mech-impact-land-cockpit-1.ogg` to `-4` (pools `land_hard_cockpit`,
  `land_soft_cockpit`): the player's own landing heard from the cockpit
  view, **stereo** and unplaced, the four takes as alternates.
- `mech-impact-land-1.ogg` to `-4` (pools `land_hard`, `land_soft`): a
  landing heard from outside (another Mech's, or his own in another view),
  mono at its place.
- Hard (250) or soft (251) is the archive's own choice by the impact's
  speed; the soft pools are the hard ones' files 1.5 dB softer.
  `MERCS_AUDIO_LIBRARY_MANIFEST=library-checklist-23.json` plays all of
  these as the archive's again.
- `landing_floor` (world units a tick, downward): a Mech touching down
  faster than this, where the archive asks for no sound (slower than its
  -5.38), takes the soft landing too (an Enhanced departure; the client's
  `audio_landings`). Absent, only the archive's landings sound.

## The reactor's start-up (ADR 0208, 2026-12-12)

- `mw-2-reactor-start-up-new.ogg` (pool `reactor_cold_start_own`, event of
  the same name): a Mech's first start-up in a mission, the player's own,
  **stereo** and unplaced; `mw-2-reactor-start-up-new-mono.ogg` (pool
  `reactor_cold_start`) the same take folded to one channel for another
  Mech's, at its place. The hot start and the shutdown are as before.

## The explosions (ADR 0208, 2026-12-12)

The owner's selection report of 2026-12-11, every file mono and placed at
its event, each cut 200 ms after its last 10 ms above -45 dB of its own
peak (a 200 ms fade) and set against the archive sound it replaces (or the
nearest) under the -1 dBTP ceiling:

- `mech-explosion-hq-1.ogg` to `-10` (pool `mech_explosion`, event
  `mech_death`): a Mech's death blast, his ten for every Mech (D2; the
  five `mech-explosion-mid-*` files stay for the flown manifests).
- `vehicle-explosion-sharp-1.ogg` to `-10` (`vehicle_explosion`, event
  `vehicle_death`): any vehicle's death blast at the vehicle (D17).
- `dropship-explosion-1-hd.ogg` to `-4` (`dropship_explosion`,
  `dropship_death`): a DropShip's.
- `mech-arm-explosion-*-hq.ogg`, `mech-leg-explosion-*-hq.ogg` (`mech_arm`,
  `mech_leg`; events `mech_arm_lost`, `mech_leg_lost`): an arm or a leg
  blown off a Mech still standing, at the limb (D4). The archive has no
  sound there: only a library plays it.
- `generic-explosion-smaller-1.ogg` to `-12` (`ground_explosion`,
  `ground_blast`): a missile's blast on the ground or the scenery (the
  relief's tiles and the terrain are scenery), in place of 227 (D16); a hit
  on a Mech keeps the archive's.
- `building-destroy-bank-1-hd.ogg` to `-4` (`building_bank`,
  `structure_bank`): the Inner Sphere bank's floors (bet1scn1, bet4scn1)
  and a building smaller than 2,500 units across its bounding radius;
  `building-destroy-*-hd.ogg`, seven (`building_destroy`,
  `structure_large`): a larger one (D19). A piece under 750 (a prop) has
  none. Only a library plays these.
- `nuke-*-close.ogg`, `nuke-*-mid.ogg`, `nuke-dist-*.ogg` (`nuke_close`,
  `nuke_mid`, `nuke_dist`): the nuke's blast within 500 m, within 1.5 km,
  farther; `nuke-shockwave-*.ogg` (`nuke_shockwave`) a moment later, by its
  travel at 200 m/s and at least half a second after the blast (D18). One
  gain for all thirteen, so his balance between the distances stays.

A manifest that names none of these events plays them as flown: a vehicle's
and a DropShip's blast take `mech_death`'s pool, the rest the archive's (or
nothing where the archive has no sound).

## The manifests

- `library.json`: the library the game plays.
- `library-checklist-10.json`: as flown on checklist 10 (build
  `wr12-1-f1420375`), kept byte for byte;
  `MERCS_AUDIO_LIBRARY_MANIFEST=library-checklist-10.json` plays it.
- `library-checklist-23.json`: as flown before 2026-12-10.
- **A new pool** goes under `pools` (its files, `gain_db`, `rate`,
  `pitch_spread`, `max_voices`, and `held` or `stereo` where it needs
  them); **a weapon** takes it by a line under `weapons` (the catalog's
  name); **an event** by a line under `events`, whose name the client
  knows (`EVENTS` in `crates/mercs-client/src/sound_library.rs`: a new
  event is a new name there and the code that asks for it). An event or a
  weapon a manifest does not name plays the archive's sound.

## Changing it

- **A pool's level**: its `gain_db` (decibels, at playback, up to +12).
  `MERCS_AUDIO_LIBRARY_GAIN=<dB>` adds to every pool's for one run.
- **A pool's speed and pitch**: its `rate`, 1 as recorded, quicker and
  higher above it (0.5 to 2). In the flown manifest the AC 2 is the AC 5's
  recording at 1.06 and -2 dB, his "a little quicker, slightly increased
  pitch and slightly softer"; the selections gave the AC 2 its own takes.
- **Variety**: `pitch_spread` draws each play's rate that fraction either
  way of the pool's (at most 0.25). Every weapon pool has 0.02, his "a
  couple percent"; the events none.
- **A sample in or out of a pool**: its line in the pool's `samples`.
- **A new library**: a new folder beside this one with its own
  `library.json`; the Options row lists every folder that has one.

His original WAVs are not in the repository; the conversion scripts and
their measurements are named in ADR 0208.

## The main menu's fire loop

`menu-fire-large.ogg` is Kh0rnz's `fire_large.wav` (his "building
destruction" set; the owner's pick of 2026-12-10), converted as the rest
(mono at the source, 44.1 kHz, quality 5) with a gain of +7.3 dB (a true
peak of -1.2 dBTP, -15.2 LUFS). It belongs to no pool: the shell's
main-menu bed plays it in place of the archive's item 49 by default
(`crate::shell_sound`, `MENU_FIRE_LARGE_TRIM_DB` lifts it +4.7 dB as it
loads, to the level of the loop below). Its ends meet as delivered, so it is
wrapped as it is (ADR 0030's amendment of 2026-12-11 gives the measures).

`menu-fireloop.ogg` is Kh0rnz's `fireloop.WAV` (the same set), the loop
flown on checklist 9: converted as the rest and held at the library's -1
dBTP ceiling (a gain of +5.5 dB); `MENU_FIRE_TRIM_DB` lifts it +5.0 dB as it
loads, to the original loop's level. It is cut as a loop and is wrapped as
it is. `MERCS_MENU_FIRE=fireloop` plays it; `MERCS_MENU_FIRE=original`
plays the archive's loop again. Both provided by Kh0rnz for OpenMercs, as
the others.
