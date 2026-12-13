# ADR 0275: A held loop for a weapon and for a state

- Status: **Built**, 2026-12-11 (the night session of 2026-12-10, lane
  sfxloops). Enhanced's sound library only (ADR 0208): Classic plays what it
  played. No `RULE` version and no wire change: nothing here is read by the
  simulation; a loop follows the sound requests and the state the client
  already has.
- Amended 2026-12-12 (lane sfxc): the vehicles' engines, the second
  machine gun loop and the fire cards' `fire_large` (the last section).
- Lever: **`MERCS_AUDIO_LOOPS=off`** plays the machine guns, the jump jets
  and a burning wreck as flown (a sound a shot, the archive's roar, silence),
  the library's other pools as they are.
- Credit: the sounds are Kh0rnz's, provided by Kh0rnz for OpenMercs.
- Related: [ADR 0208](0208-a-remade-sound-library.md) (the remade library
  and the owner's selections); [ADR 0055](0055-the-sound-tasks.md) (the
  sound tasks, whose fire law the wreck's fire borrows); [ADR
  0176](0176-enhanced-weapons-rebalanced-record-by-record.md) (the paced
  machine gun); `crate::held_loops` and `mercs_audio::Mixer::play_held`.

## Context

The owner's selections of 2026-12-10 (the end of
`<imports-share>\audio\kh0rnz-staging-2026-12-09\staging.md`):

- "MGun: Lmg loop HQ.wav (can be shortened to a perfect loop instead of
  playing back the full length, at your discretion)" and "cMGun: HMG Loop
  HQ.wav (...)". D11: "i think we should cut the files at a loop point
  rather than keeping the full length of the machine gun audio and simply
  loop it accordingly".
- "Jump jets.wav is not a looping file, but if it loops back to about the 5
  second mark, i think the loop could work." D20 (the jets a loop, its end a
  tail): "Yes."
- "fire_large.wav may actually be the better option for our fire loop sound
  on the main menu and in the game." (The main menu's is another lane's.)
- "The mech gait, jump and landing impact sounds should probably remain
  stereo files as they will be heard non-directionally from the cockpit".

What the game did (read in the code, 2026-12-11):

- **A machine gun is a sound a shot.** `MGun` and `cMGun` ask for 621 on
  every shot (`sound_once_per_cycle`, one a cycle): 11 ticks apart as
  recovered (61 ms), **60 ticks apart under Enhanced's pace** (0.33 s, ADR
  0176's item 7). 621 is 0.92 s at 11,025 Hz.
- **The jets' roar is the player's only.** `request_jump_jets` asks for 243
  (`MECJJRXX`, 1.22 s) when the jets light and again every 200 ticks while
  they fire (a labelled stand-in for the original's per-frame request), at
  the player's leg, heard by the player. No other Mech's jets make a sound:
  the simulation asks for none, and the original asks for none.
- **A burning wreck makes no sound of its own.** A wreck burns 1,810 ticks
  (10 s, `WRECK_BURN_TICKS`) and its pops ask for the impact's sound; the
  client draws its fire (`debris`, ADR 0118). The one fire that sounds is a
  mission's fire card, `mecfire1` (229) as a sound task on `lut4` and
  `mcc1` (ADR 0055), in both presets.
- **The engine played a sample once.** The mixer's full-depth voices played
  one channel once from the start: no loop, no stereo.

## Decision

**A pool may be held** (`held` in `library.json`): its sample plays from its
start, goes round from its `loop_start` while what makes it goes on, and is
let go with a fade (and, for the jets, a tail). Held loops play on eight
voices of their own after the project's own three
(`mercs_audio::FIRST_HELD_VOICE`), so a loop takes none of the recovered
sixteen and the policy's counts for every other sound are unchanged. **A
pool may be stereo** (`stereo`): its files keep both channels and play
unplaced, each to its own side.

1. **The machine guns** (`mgun`: `MGun`; `cmgun`: `cMGun`). A shot of a held
   pool starts its loop if none of the pool sounds from that place, and
   otherwise keeps it going (the shot is counted and not played again). The
   cockpit's own shot has no place and is the player's loop; a placed shot
   is the loop of its pool within 15 m of it, so a Mech's two guns are one
   loop. **The loop is let go once no shot has come for its hold**: the
   longer of `hold_s` (0.15 s) and a quarter more than the gap between its
   last two shots plus 20 ms (`hold_for`), so the recovered gun (61 ms) lets
   go 0.15 s after its last shot and the paced gun (0.33 s) about 0.44 s
   after; never before `least_s` (0.4 s, longer than the paced gun's gap, so
   a held burst's second shot finds the loop still going), which is also a
   tap's burst; faded over `release_s` (60 ms) along a raised cosine.
2. **The jump jets** (`jump_jets`, event `jump_jets`): from the client's
   reading of the player's `jets_firing` after each step. As they light the
   file plays from its start; while they burn it goes round from its loop
   start; as they stop it fades over 120 ms and the delivered end
   (`jump-jets-end.ogg`) plays once. Both files are stereo and play unplaced
   at full level (his stereo line). The simulation's 243 requests are
   counted and not played while the library holds the jets.
3. **A burning wreck's fire** (`wreck_fire`, event `wreck_fire`): for every
   wreck of the simulation still burning, `fire-large.ogg` held at the
   wreck. **Stand-ins, each labelled**: the level and the range are the
   original's fire cards' (`mecfire1`'s sound task: the emitter law
   `classic_emitter_volume` at full effects, at most 25 of 100, cut past
   its authored 400 m), the file matched to 229's loudness; it rises over
   1 s and fades over 1.5 s as the burn ends (the fire "goes out", ADR 0118);
   at most three fires sound, the first three met.

**What the library holds for another Mech's jets: nothing yet.** No Mech
but the player's asks for a jets sound in the simulation or in the
original. The client has the state (every AI Mech's `jets_firing`), so a
mono copy at its place is a later choice (a departure: the original's are
silent), not wired here.

**The mission fire cards' `mecfire1`** stays the archive's crackle in both
presets: it is a sound task, recovered, and the library does not reach the
sound tasks. Giving it `fire_large` is a further step (the emitter voice
plays 8-bit at the task's rate today).

## The files

Converted from his WAVs (read only, `assets\Kh0rnz_audio\openMercs SFX\`
in the main checkout) by ADR 0208's pass: 44.1 kHz (polyphase, Kaiser 8.6),
the lead trimmed 2 ms before the first sample within 60 dB of the peak, one
gain a file against the archive original under a -1 dBTP ceiling (at the
original's loudest 400 ms, or as near as the ceiling lets), Ogg Vorbis
quality 5. The machine guns and the fire are folded to one channel (heard
from a place); the jets and their end keep two (heard from the cockpit).

**The loop cut** (`loops.py`): a loop start L and an end E are searched on
the mono fold, first on the 1 ms envelope over the crossfade and the 100 ms
before it, every 1 ms of L and E in a window, then on the waveform over the
crossfade with E moved within 2 ms; the file is cut at E and its last C
samples are crossfaded into the C samples before L (linear for the guns,
whose takes correlate, equal power for the jets' and the fire's noise). So
the sample after the file's last is, in the source, the one after L - 1:
the jump back to L continues the recording.

| File (source) | Original | Before → after | Loop start → end (loop) | Crossfade | Gain |
| --- | --- | --- | --- | --- | ---: |
| `lmg-loop-hq.ogg` (`Lmg loop HQ.wav`, 48 kHz stereo) | 621 | 48.99 → 3.54 s, mono | 29,172 (0.6615 s) → 3.5382 s (2.877 s) | 30 ms linear, r 0.79 | -1.5 dB |
| `hmg-loop-hq.ogg` (`HMG Loop HQ.wav`, 48 kHz stereo) | 621 | 40.99 → 3.29 s, mono | 23,364 (0.5298 s) → 3.2921 s (2.762 s) | 30 ms linear, r 0.87 | -5.2 dB |
| `jump-jets.ogg` (`Jump jets.wav`, 44.1 kHz stereo) | 243 | 11.02 → 10.62 s, stereo | 231,308 (5.2451 s) → 10.6205 s (5.375 s) | 200 ms equal power | -0.4 dB |
| `jump-jets-end.ogg` (`Jump jets end.wav`) | 243 | 1.94 → 1.94 s, stereo | the tail, once | | -0.5 dB (the jets' gain) |
| `fire-large.ogg` (`fire_large.wav`, mono) | 229 | 9.78 → 9.59 s, mono | 34,012 (0.7712 s) → 9.5872 s (8.816 s) | 300 ms equal power | +7.5 dB |

The guns' shot period (`period.py`, the 1 ms envelope's autocorrelation):
120 ms in both (r 0.62 and 0.46), so each loop holds about 24 rounds. The
jets' loop start is 0.25 s past the 5 s he named, where the search found the
envelope's best match to the file's end.

**Where the ends meet**, the end's last sample against the sample it
returns to, over the file's peak (`work\loops.json`):

| File | As delivered, last against first | Cut, before encoding | Cut, decoded | One natural step at the loop start, decoded | 10 ms RMS, the loop start's over the end's |
| --- | --- | --- | --- | --- | ---: |
| Lmg | 0.108, 0.091 (L, R) | 0.071 | 0.092 | 0.071 | -2.4 dB |
| HMG | 0.131, 0.074 | 0.051 | 0.044 | 0.058 | +4.0 dB |
| Jump jets | 0.220, 0.192 | 0.001, 0.001 | 0.012, 0.010 | 0.002, 0.001 | -2.5 dB |
| fire_large | 0.006 (mono) | 0.059 | 0.079 | 0.057 | +3.6 dB |

Before encoding the jump is the recording's own step at the loop start, by
construction (the crossfade's last sample is the one before L). Decoded, the
Vorbis noise moves it by up to 0.02 of the peak (the jets' by 0.01 on a
natural step of 0.002). The as-delivered check is of the whole file looped
end to start; fire_large's ends already met (0.006), and its loop is cut
like the others so its crossfade hides the change of texture. The RMS
column is the level of the 10 ms after the jump against the 10 ms before:
the guns' rounds make a 10 ms window swing by more than that at any point.

## Evidence

**Nobody listened.** The checks are headless: the library's trace
(`MERCS_AUDIO_LIBRARY_TRACE=on`), the host's census and the mixer's test.

**The self-tests** (release, `94503a12d`'s client; bet1scn1, 50 s, the
Executioner `exe00std`, the one standard Mech with machine guns, two
`cMGun`, and jump jets; seed 24; both controller levers off in every run's
environment line; standing and turning, the guns (slot 3) held from 2 s to
14 s, a three-frame tap at 16 s and at 18 s, the jets held from 20 s,
destroyed at 36 s; `selftest.sh`, `batch.sh`, `analyze.py` and the logs in
`<lane-scratch>\world-remake-12\sfxloops\`):

| What | The trace |
| --- | --- |
| The held burst | `cmgun` starts at 2.050 s on held voice 27; 36 more shots keep it going (37 in all, 0.33 s apart, the paced gun); round from its loop start 4 times; let go at 14.367 s, 0.450 s after its last shot (its hold: 1.25 times the 0.333 s gap and 20 ms, at the frame), faded over 60 ms; one held voice the whole 12.3 s |
| The two taps | one shot each: a loop of 0.417 s (its `least_s` at the frame), let go with the same fade |
| The jets | `jump-jets.ogg` from its start at 20.000 s (stereo, 2 channels); the jets stop at 29.933 s (their fuel out: the archive's fuel warning 242 played once, as flown); faded over 120 ms and `jump-jets-end.ogg` started on held voice 28 the same frame; the 10 roar requests (243) held, none played. The Executioner's jets burn 9.9 s and the loop's first pass ends at 10.62 s, so in this run the loop did not go round (the mixer's test shows the round) |
| The wreck | the player's wreck burns from 36.016 s: `fire-large.ogg` at its place, rising over 1 s; round from its loop start once; let go at 45.949 s as the burn ended, faded over 1.5 s |
| Voices | at most 2 held voices at once (the jets' fade and their tail); the census: 39 shots of 636 asked for, 3 loops opened |

**The lever back** (`MERCS_AUDIO_LOOPS=off`, the same run): 636 is 39
requested and 39 opened, a sound a shot, 243 is 10 and 10, no loop line;
against the flown build `wr11-1-2bfa78f4` on the same run every audio,
census, step and fingerprint line is the same as a set but the environment
line and the library's description (23 pools, 4 of them held and off,
against 20). **Classic** (the launcher's Classic block): this build's and
the flown build's audio lines are the same, 16 of 16, the library not loaded.

**Replays and the soak** (`fleet-checks2.sh wr12-sfxloops sp`): exit 0, 11
of 11, the soak's fingerprint `0x59a0704d2ca632d2` unchanged.

**Tests**: `mercs-audio` 43 of 43, with the held loop's test (it plays from
its first sample, goes round from its loop start counting each time, a
stereo sound's channels each to its side, the release falls to nothing and
leaves the voice idle). The client's remade library tests: the machine guns
resolve to their held pools and back to the archive's with the loops off,
the jets' pool is stereo with its tail, a stereo pool's files and only
theirs are two channels. The client's whole suite (sixteen threads, the
binary of `94503a12d`): 1,701 passed, 0 failed, 220 ignored. Clippy over
the workspace with all targets and `cargo fmt --all --check`: clean.

**Found and fixed in the first self-test**: each of the paced gun's shots
started a new loop, because a shot matched a loop only within `hold_s`
(0.15 s) of its last before a second shot had shown the gap; a loop not yet
let go is now held (`94503a12d`).

**Not measured**: an Inner Sphere `MGun` (no standard Mech carries one: they
ride vehicles), a placed loop from another Mech's guns (no enemy fired a
machine gun in the run), the jets going round, a fire heard from a distance,
and how any of it sounds.

## Consequences

- A held loop is the library's: under *Original* or Classic nothing here
  runs. `MERCS_AUDIO_LOOPS=off` is the flown behaviour with the library on.
- The test of the remade folder allows two channels only for a stereo
  pool's files.
- Nobody has listened to any of this: the checks are headless.

## Amended 2026-12-12 (lane sfxc): the vehicles' engines, the second machine gun loop, the fire cards

**His words** (his report of 2026-12-11, `selection-report.txt`): group
`vehicle`, five IN, "These loops replace the sounds the vehicles already make
while alive, from the vehicle itself." (D23; which loop for which vehicle
unanswered, so by the names); group `mg`, `MG loopHQ` changed to IN: "This
one is good too. Perhaps use this one if two or more standard machine guns
are being fired in a group simultaniously (clan MG keeps it's own sound in
that scenario)."; `d19-fire`: "yes, both the main menu and the game".
Checklist 10's 7.2 on the held loops: "This is good, ..."; E16 (the gun's
0.45 s tail): "Seems good as is." All by his report: the default.

**What the vehicles made, as seen** (`docs/behavior/sound-tasks.md`'s
census; each mission's `sound tasks:` line in the self-tests below): **only
the helicopter sounds while alive.** `AIRCRFTA` carries its own sound task,
`"0;150000,helicptr,1"` on its root: resource 687 (0.38 s, 8-bit at
11,025 Hz), looped on one of the sound tasks' eight slots from the task's
second pass while within range, levelled by the emitter's law (quartered:
at most 25, nothing at 500 m), its pitch drawn each pass, let go out of
range, at the actor's death (the removal ends its tasks) and at a pause. No
ground vehicle's chassis carries a task and the simulation asks no engine
sound of any actor: the tanks, the scout car, the hovercraft and the hover
truck are **silent while alive** in the original and in the flown build
(their weapons and deaths aside). So "the sounds the vehicles already make"
is true of the helicopter alone: the four ground loops are a departure, an
Enhanced one, by his selection. The DropShips' and the taxiing jets' engines
(`longship` 691, `jettaxi` 689, on path tasks) and the aerospace fighters
(`AIRCRFTC`, `SHILONEA`, `STINGRAB`, silent) are left as they are: his names
do not cover them.

**The game's vehicles by kind** (the spawned chassis: the non-Mech set's
`actors.csv`, with the remake's descriptions; seen):

| His loop | Pool | Chassis (what it is; spawns, scenes, first) |
| --- | --- | --- |
| Tank | `engine_tank` | `TANKA` (tracked main battle tank, "DC MBT"; 6, 4, bet2scn1), `TANKC` (tracked missile carrier, "SRM Carrier"; 8, 4, bet3scn1) |
| Tank heavy | `engine_tank_heavy` | `TANKE` (tracked heavy tank, "Manticore"; 8, 4, gra1scn1) |
| Wheeled tank | `engine_wheeled` | `TANKB` (four-wheeled armoured scout car, "Armored Scout"; 9, 4, bet1scn1) |
| Hover vehicle | `engine_hover` | `SAVANNA` (Savannah Master; 4, 1, iva1scn1), `PEGASUS` (hover tank; 1, sig2scn1), `VEHICLEI` (hover truck; 8, 5, iva2scn1) |
| Helicopter | `engine_helicopter` | `AIRCRFTA` (gunship helicopter; 11, 6, bet1scn1), by its own task `helicptr` |

Not given an engine: the path tasks' scripted vehicles, which are placed
objects and not actors (bet2scn1's armoured cars `V_BCOP`, med1scn1's
trucks, wol2scn1's and wol4scn1's hovercraft `S_1SAVAN`): not done here.
**A scene with moving vehicles of each kind**: mcc7scn1 holds `TANKA`,
`TANKB`, `TANKC` and `TANKE` (13 actors; in the self-test 4 moved from
their spawns, the scout car 361 m, seen); iva2scn1 the hover trucks (seen
moving) and two helicopters; bet1scn1 the scout cars and a helicopter.

**Decision.**

1. **An engine is a placed held loop** (`crate::held_loops`'s
   `hold_placed`, from the sound tasks' runner each frame, heard from the
   camera as the tasks are): for every AI actor alive whose chassis the
   manifest's `vehicles` names, its pool's loop at the actor's place,
   moving with it; levelled as a sound task (the emitter's law at full
   effects, quartered) out to 500 m (`VEHICLE_RANGE_UNITS`, where that law
   reaches nothing; **a stand-in**: no ground vehicle sounds in the
   original), rising over 0.5 s as it starts and fading over 0.5 s as it is
   let go (death, out of range, or no longer among the nearest). Pitch and
   level do not follow the vehicle's speed (built plain).
2. **A sound task the library replaces** (the manifest's `sound_tasks`):
   the runner runs the task as recovered (its first pass, its node, its
   object's destruction) but gives it no slot and hands its place and its
   authored range to the same placed loops. `helicptr` takes
   `engine_helicopter` (so the helicopter is not given a second engine by
   its chassis), and **`mecfire1`, the fire cards, take `wreck_fire`**
   (`fire_large`, as the wreck's fire, at the card's own law and 400 m
   range: the archive card sound's level and range, a stand-in for a loop
   recorded at another loudness).
3. **The nearest sound** (`PLACED_MOST`): of the placed loops in range,
   the six nearest the listener, each pool within its `max_voices` (four an
   engine, three the helicopter, three the fire); the rest wait and take a
   voice as one ahead of them falls silent or moves away. The fire cards: one
   `mecfire1` a scene at most (lut4scn1, mcc1scn1; the census), so the rule
   never turns one away.
4. **The held voices are sixteen** (`mercs_audio::HELD_VOICES`, were
   eight): the machine guns, the jets and their tail, three wrecks' fires,
   the stereo one-shots and six placed loops can sound together. Measured
   (`held_cost`, a scratch example: 20 s of 48 kHz stereo rendered in
   1,024-frame calls, three runs each, the machine compiling for other
   lanes): every voice idle 2.46, 2.60, 2.47 ms of render a second; 8 held
   voices sounding 5.19, 3.87, 3.98; 16 sounding 6.01, 6.28, 5.92: under
   0.7 % of one core with all sixteen.
5. **Two machine guns together** (`held.together` on `mgun`, pool
   `mgun_together`, `mg-loophq.ogg`): a second shot of `mgun` on the frame
   of its loop's last, from within 15 m, is a second gun of that shooter;
   the single gun's loop is let go (its 60 ms fade) and the burst plays
   `MG loopHQ` for as long as it is held, with the same hold, least and
   release (so his E16 tail stands). One gun alone keeps `Lmg loop HQ`;
   `cMGun` has no pair and keeps `HMG Loop HQ` however many fire. It counts
   shots on a frame, not rounds a shot: under Enhanced's pace one gun asks
   every 60 ticks (and under RULE 138's three rounds every 20), so one gun
   never asks twice in a frame above 9 frames a second.

**No `EVENTS` name was added**: the manifest's new maps (`vehicles`,
`sound_tasks`) and the held block's `together` carry it, so no event's
index moves under another lane's new events.

**The files** (`sfxc_loops.py`, last night's `loops.py` with these items;
`work\loops.json` in `<lane-scratch>\world-remake-13\sfxc\`): folded
to one channel, 44.1 kHz, the lead trimmed, one gain under a -1 dBTP
ceiling against the archive's original (621 for the gun; **687, the
helicopter's rotor, for every engine**, the archive's one engine sound, a
stand-in), Vorbis q5.

| File (source) | Before → after | Loop start → end (loop) | Crossfade | Gain | End against loop start, decoded (natural step) |
| --- | --- | --- | --- | ---: | --- |
| `mg-loophq.ogg` (`MG loopHQ.wav`, 48 kHz stereo) | 73.50 → 3.48 s | 21,164 (0.4799 s) → 3.4766 s (2.997 s) | 30 ms linear, r 0.79 | -2.9 dB | 0.004 (0.034) |
| `tank-hq.ogg` (`Tank HQ.wav`, stereo) | 19.08 → 18.90 s | 22,352 (0.5068 s) → 18.9035 s (18.397 s) | 300 ms equal power | -0.1 dB | 0.014 (0.006) |
| `tank-heavy-hq.ogg` (`Tank heavy HQ.wav`, stereo) | 19.08 → 18.62 s | 22,440 (0.5088 s) → 18.6239 s (18.115 s) | 300 ms equal power | -3.1 dB | 0.028 (0.011) |
| `wheeled-tank-hq.ogg` (`Wheeled tank HQ.wav`, stereo) | 9.33 → 9.16 s | 34,892 (0.7912 s) → 9.1613 s (8.370 s) | 300 ms equal power | -0.4 dB | 0.005 (0.003) |
| `hover-vehicle-hq.ogg` (`Hover vehicle HQ.wav`, stereo) | 17.54 → 17.12 s | 18,612 (0.4220 s) → 17.1207 s (16.699 s) | 300 ms equal power | -1.5 dB | 0.039 (0.032) |
| `helicopter-hq.ogg` (`Helicopter HQ.wav`, mono) | 39.59 → 20.11 s | 16,896 (0.3831 s) → 20.1125 s (19.729 s) | 150 ms linear, r 1.00 | -7.3 dB | 0.019 (0.017) |

The helicopter's crossfade correlates at 1.00: the delivered file repeats
itself about every 19.73 s, and the cut takes one whole repeat. The six add
870 KB to the folder and about 7.7 MB of decoded samples to a flight.

**Evidence** (release, `860140c17`'s client; self-tests of 60 s standing
and turning, the scene's own Mech, the library's trace on, seed 24, both
controller levers off in every run's environment line; `selftest.sh`,
`batch.sh` and the logs in `<lane-scratch>\world-remake-13\sfxc\`).
**Nobody has listened to any of it.**

| Run | The trace |
| --- | --- |
| mcc7scn1 (the convoy: 13 actors, four kinds of tank) | `engine_tank` for actor 2 at 48 m (level 0.250) and `engine_wheeled` for actor 1 at 69 m (0.240) from the start; of the four engines alive, two in range at most: **two held voices at the busiest moment**; actor 1 let go at 59.216 s, no longer alive (the trace's reason), having moved from (5000, 0, 145000) to (4018, -1625, 108855) and gone round its loop 6 times |
| iva2scn1 | `engine_hover` for the hover trucks (actors 3 and 4) at 416 and 447 m, levels 0.070 and 0.050, both moving; let go at 16.5 and 22.5 s as they drove out of 500 m; the helicopters' `helicptr` never came in range |
| lut4scn1 | `wreck_fire` for the fire card (`mecfire1` at LUT4ARE2#6) at 153 m, level 0.220 (the law's 90 quartered), one placed in range |
| bet1scn1, mcc1scn1, gra1scn1 | no vehicle and no card within reach of a standing Mech in 60 s: the helicopter, the scout cars, mcc1's hover trucks and card, gra1's Manticores were not measured |
| Classic (bet1scn1, the Classic block) | no library line and no loop; its audio lines equal the flown build's (`wr12-1-f1420375`) but sfxa's set-off line (339, both presets) |

The machine guns together: **no standard Mech or shipped Mech design
carries two Inner Sphere machine guns** (`prj-mek-info`: `MGun` twice or
more only on `CHP00STD`, the helicopter, twice; `BLD00STD`, a building;
`ISB02STD`, Inner Sphere battle armour, four; `BMB00STD`, the Bombardier,
once), and no run put a firing helicopter within reach, so the choice is
held by the unit test below and has not run in a flight.

**Tests**: `held_loops::tests::guns_together_take_their_pair_and_the_nearest_vehicles_sound`
(two `MGun` on one frame take `mgun_together` and keep it on their next
shots; one gun its own; two `cMGun` their own; of eight engines in range
and one past it the six nearest sound, a loop follows its vehicle, the
nearest dying lets the next nearest in, a pool's cap holds, nothing wanted
lets all go); the remade library's test (each chassis's engine, the
helicopter's and the cards' tasks, every new pool held, mono, a loop start
inside it, none with the loops off; the pair's 2 % spread as its gun's).
`mercs-audio` 43 and 42 of their own; the client's whole suite (sixteen
threads, the binary of `860140c17`'s tree): 1,706 passed, 0 failed, 220
ignored. Clippy over the workspace with all targets: clean. Replays and the
soak (`fleet-checks2.sh wr13sfxc sp` at `860140c17`): exit 0, 11 of 11, the
soak's fingerprint `0x59a0704d2ca632d2` unchanged.

**The lever back**: `MERCS_AUDIO_LOOPS=off` (or `library-checklist-10.json`)
gives no engine, no pair and the archive's rotor and crackle on the tasks'
slots. Seen on mcc7scn1 (this build, the loops off): no loop line, no
engine; against the flown build's run its audio lines differ only by
lane sfxa's changes (its set-off line, its landing line, its library's
picks) and the census's slot lives. **Not measured**: the same run on a
build of this branch's base (lane sfxa's kept exe reads its source tree,
where the library no longer loads).

**Proposed, not built**: an engine's rate following its vehicle's speed
(1.0 standing to about 1.15 at its top speed) and its level 2 to 3 dB up
under way, which a ground vehicle's speed and its chassis's top speed
already give the client.

## After checklist 11 (2026-12-12)

Checklist 11 E10 asks for earlier ground engine falloff, especially from the seat.
The Enhanced library now evaluates the existing volume curve at 1.25 times the true distance
for ground vehicle loops heard from the cockpit, bringing the nominal cutoff from 500 to 400 m.
Voice ranking and panning still use true distances. The external view, helicopter task and fire
cards keep the old curve. `MERCS_AUDIO_GROUND_ENGINES=flown` restores the old cockpit range.
