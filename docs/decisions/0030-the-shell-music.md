# ADR 0030: the shell music

- Direction selected 2026-09-20, on the owner's answers to three questions
  put before any code was written: the track assignment, the decoder, and
  whether the music ships in the repository.
- Implemented the same day: the vendored decoder, the container reader, the
  room beds and the player.
- **Flown and confirmed 2026-09-20**, the same day: *"flown and working well… this is pretty good"*. The office's single track is the one thing he named as possibly changing — *"I might add another track to the office but for now, this is fine"* — so that is a preference held open, not an outstanding fault.
- Carries out the music item in
  the earlier project notes and the
  owner music direction in
  the scene and deployment plan
  section 6.

## Decision

Play the owner's own eight instrumental tracks in the shell, **one bed per
room**, decoded by a **vendored libopus** linked into `mercs-client`, from
`.opus` files **committed to the repository**. `MERCS_MUSIC=off` turns it off
and `MERCS_MUSIC_VOLUME` sets the level.

The original played CD audio tracks. This is an addition to what the module
does, so it takes a row in
[the divergence register](../divergences-from-the-original.md) and an off
switch, as every departure does.

### The assignment

The owner's, given 2026-09-20 over the intended uses in
the prompt pack. Three of the eight
delivered titles were never named there; he placed two of those himself, with
a rule rather than a room.

| Room | Screens | Tracks |
| --- | --- | --- |
| MechBay | Hangar, MechLab, Repair | 01 Idle Giants, 03 Before Rollout |
| Office | Contracts, Personnel, Store | 06 Terms of Service |
| Starport | Bridge, MercNet, Departure | 07 Last Shuttle |
| Dropship | the deployed screens, Briefing | 02 Awaiting Orders, 08 Union Class |

and two rules that are about the situation rather than the room:

- **04 Preemptive Tension** joins the Dropship rotation *between the missions
  of a multi-mission deployment*.
- **05 Repair and Rearm** takes over, fading in, *while the player is making
  MechLab changes or repairs on deployment*.

The rooms are the four `shell_environment::route` already returns, so the bed
follows the room the client is showing and does not restart as the player
moves between tabs within it. The assignment itself is one readable module,
`mercs_client::music::beds`, and is tested with no audio device.

### What was read into the owner's words, and how

Three readings were needed, and each was resolved toward something he can
check by flying to it:

1. **"On occasion" is eligibility, not chance.** 04 joins the Dropship's
   rotation when the deployment is already under way, and is then one of
   three tracks there. Nothing else in this client rolls dice for
   presentation, and a track that appeared unpredictably would be one he
   could not confirm by playing.
2. **"While on deployment in the dropship" is the situation, not the scene.**
   While deployed, the MechLab and Repair screens route to the *MechBay*
   scene, not the Dropship one. A rule keyed on the room would never have
   fired. It is keyed on deployment and the screen, and is checked ahead of
   the room.
3. **"Faded into" is a settling, not a crossfade.** A bed fades out over 1.4 s
   and the next fades in; the two do not overlap. A true crossfade means
   decoding two tracks at once for a transition nobody stays to hear. Music
   ducks faster than it changes rooms — 0.35 s — so that a briefing that has
   started talking is not competed with.

Tracks are identified by **the number their filename opens with**, never by
title. He renamed two of them between giving the assignment and this build,
and expects to revise their metadata again; a rule written against a title
would already have broken.

## The decoder, and why it is this one

The owner chose to vendor libopus and keep the `.opus` files, over
re-encoding to Ogg Vorbis for a pure-Rust decode and over shipping WAV.

libopus **1.5.2**, BSD 3-clause, pinned and recorded in
[`third_party/libopus/PROVENANCE.md`](../../third_party/libopus/PROVENANCE.md)
with its hash and the two hosts it was checked against. 307 files, none of
them modified; `dnn/`, the upstream tests, the documentation and the build
systems are left out, and the build compiles the sources directly from the
release's own `*_sources.mk` manifests.

**It is linked, where libsmacker under [ADR 0026](0026-local-smacker-media-and-native-playback.md)
is a separate executable.** Two reasons, and they are not the same reason:

- libsmacker is LGPL, and the replacement facility that licence requires is
  easiest to honour when the library is not in this program at all. libopus is
  BSD 3-clause and carries no such obligation — a notice, which
  [`COPYING`](../../third_party/libopus/COPYING) and
  [`AUTHORS`](../../third_party/libopus/AUTHORS) supply.
- A movie is converted once. A bed decodes continuously under a live output
  stream, for as long as the player is in the room. Piping that through a
  helper process would buy nothing and cost a process.

The Ogg container is **not** libopus's job here: `libopusfile` and `libogg`
would have been two more trees to vendor. Pages, the segment table, `OpusHead`
and the CRC are read in Rust in `mercs_audio::ogg`, which is where this
project reads every other format, and which keeps the container testable with
no C and no device. The reader refuses what it cannot account for — a failed
checksum, a chained file, an unterminated packet — rather than playing part of
a file.

`mercs-audio` gains no dependency from any of this. It parses; the client
decodes. That is the same line ADR 0006 draws everywhere else, and the reason
`mercs-client` is still the only crate with a native dependency.

## Shipping

The `.opus` files are committed, about 24 MB. They are the owner's own music,
so unlike the game media that ADR 0026 keeps out of the repository there is no
licence reason to withhold them, and a clone with no sound is a worse default
than 24 MB. The WAV masters, 273 MB, stay untracked as editing masters.

A missing, renamed or unreadable file is **silence**, reported once on stderr,
never a refusal to start the game. A machine with no output device is silence
too. `MERCS_SHELL_MUSIC` moves the directory, as `MERCS_SHELL_ASSETS` moves
the rooms.

## How to hear it without flying

`--selftest-music` drives the real player, the real device and the real files
through one situation per bed and reports what each chose:

```powershell
cargo run --release -p mercs-client -- --selftest-music
```

```text
selftest-music: the starport          music: 07 Last Shuttle (187s) at 0.55 | 27841 frames queued
selftest-music: the office            music: 06 Terms of Service (143s) at 0.55 | 26401 frames queued
selftest-music: the MechBay           music: 01 Idle Giants (Götterdämmerung Cover) (253s) at 0.55
selftest-music: the Dropship, just departed       music: 02 Awaiting Orders (140s) at 0.55
selftest-music: the Dropship, between missions    music: 02 Awaiting Orders (140s) at 0.55
selftest-music: repairs on deployment             music: 05 Repair and Rearm (169s) at 0.55
selftest-music: a briefing starts
selftest-music: music: silent at 0.00
```

**It exists because `--selftest-shell` does not reach this player**: that one
draws every screen without building the window handler the music belongs to,
so it ran green over a player that had never been constructed. The lengths it
reports are read from each file's own granule position and agree with
`assets/shell-music/README.md` to the second, which is the container reader
and the decoder checking each other.

The Dropship is deliberately shown twice. Its two forms are one bed, so the
second does **not** restart the track — 02 plays on, and 04 arrives when the
rotation reaches it.

## Consequences

- The client links a C library for the first time. `build.rs` compiles 190
  sources on a clean build, about a minute.
- A decode is about 2.5 seconds for all eight tracks, so the per-frame cost is
  not a question; the player decodes a tenth of a second at a time on the
  frame thread and never on the audio callback.
- The gain ramp lives on the render side, in `MusicQueue::render`, not in the
  frames as they are queued. A fade written into queued samples cannot begin
  until those samples have played, so a duck would have lagged by the length
  of the buffer.
- No mission audio changes. The player is owned by the shell's window handler,
  which is dropped before a mission is built, so a mission silences the music
  by construction and there is no rule about missions anywhere in it.
  **Amended 2026-10-13**: missions now play their own CD track
  ([the mission-music ADR](0053-the-mission-music.md)), with a player of their
  own; the bed fades out over the duck's 0.35 s as this one is dropped, and
  its level is the machine's music level (`sound_settings`), which the
  mission menu steps, `MERCS_MUSIC_VOLUME` still over it.

## What is not decided here

- **Loop points.** Each track plays through and the bed moves to the next;
  a single-track bed rewinds. Nothing trims to a musical loop, because nothing
  in the delivery marks one. The music README asks for loop points as future
  editing work.
- **An Options row.** The level and the off switch are environment levers. If
  the Options page should carry them, they belong with the other levers at
  `overrides_from_env`.
- **A second office track.** The owner flew the beds and kept them. He
  raised the office, which holds one 2:23 track in the room a player reads in
  the longest, as something he *might* add to later. Adding one is a one-line
  change to `beds::OFFICE`; nothing else moves. The track is his to choose.

## The roll into a second track (wave 5, M10, an amendment)

- Status: **Built 2026-10-25, unflown; the list ships empty**, so nothing
  is heard to change until the owner fills it. An amendment, no new
  number; no `RULE` byte or version.
- The owner, on stage 1's questions: "We might add a second track for the
  current mission to roll into after the first track ends (enhancement)."
  On stage 10's: "I'll
  probably need to author a list of tracks that are allowed to pair with
  other tracks, as there's a decent bit of variance in their style and
  we'll want to match similar tracks. You can author the function to do it
  now and we'll craft the list seperately to be added later."
  (design review notes, *The second music
  track*.)

**Where it acts.** A mission's track ([ADR 0053](0053-the-mission-music.md))
loops: under Enhanced's seamless loop the decoder rewinds the moment it
runs out, so the end runs into the start; under Classic's disc loop it
stops, and the next two-second poll plays it again, as the original's CD
does. The roll takes the seamless loop's rewind only: **where the pairing
list names followers for the track that ended, one of them plays on
instead**, and its own line chains on the same way. A track with no line
loops as before, and the code path is the one it was
(`music::mission::MissionMusic::feed`). The disc loop never rolls (the
original plays the same track again), nor does a player's original under
`MERCS_SOUNDTRACK=originals` (the list names the remade set's numbers). So
the music already differs by preset, and the roll rides Enhanced's columns
of it: no new preset field.

**The list** is the owner's to author: `pairing.txt` in the remade
soundtrack's folder, so it is found as that folder is (B15:
`MERCS_MISSION_MUSIC`, else `soundtrack` beside the exe, else the build
tree's `assets/soundtrack`) and travels in the package with it;
`MERCS_MUSIC_PAIRING=<file>` reads another. One line per track, its
number, `->`, then the numbers that may follow it, separated by commas;
anything after a number up to the next comma is a label, so
`08 Glittering Gold -> 03 Dawn Witch, 11 Trojan Horse` is `08 -> 03, 11`;
`#` starts a comment. A track may name itself, and a follower named twice is
twice as likely. Tracks are the files' numbers, as everywhere in the music.
The shipped file is its comment block, which explains the format by
example. **A line it cannot read, a track given two lines, an unreadable
or missing file: each is the empty list**, said on the log with the line
and why, never a crash. A follower the set lacks is never chosen (the log
names it at the mission's build), and one that will not open is passed
over for the rest of the mission.

**The choice** is the music's own SplitMix64 (`music::pairing::Chooser`),
seeded from the clock when the mission's player is made, or from
`MERCS_MUSIC_SEED`; the seed is on the log, so a flight's rolls can be
heard again. Nothing in the music reads the simulation's random stream, or
writes anything the simulation reads: `MissionMusic::update` takes whether
the mission is live, whether it is held, and the frame's real seconds. No
recording, checkpoint or frame moves.

**The join**: the track plays to its own last frame, as the loop's did, and
the follower comes in from its first over the 0.03 s a track takes at
go-live (`START_SECONDS`), linear, written into its first frames as they
are queued: the queue's own ramp acts on what is heard now, up to two
seconds before the join, so it cannot place a fade there. Nothing is lost
or doubled at a join (the feeder's tests count every frame).

**Levers**: `MERCS_MUSIC_ROLL=off` (also `0`, `none`, `classic`) is the
loop as before whatever the list says; `MERCS_MUSIC_PAIRING=<file>`;
`MERCS_MUSIC_SEED=<integer>`; and an instrument, `MERCS_MUSIC_TAIL=<seconds>`,
which starts every track that many seconds before its end (at go-live, at
each loop, at each roll) so an end and what follows it are heard, and
dumped (`MERCS_MUSIC_DUMP`), in seconds. The log says what it read
(`music: the pairing list <file> is empty, so no track rolls into
another`, or `...: 3 tracks with followers (03 -> 08; 08 -> 03 11; ...)`),
the plan's line adds `rolls on by the pairing list (N tracks listed)` where
it rolls, each roll is a line (`music: rolled from remade 08 Glittering
Gold into remade 03 Dawn Witch (185 s), by the pairing list (roll 1)`),
and the mission's last music line adds the order played.

**`--selftest-music`** now ends with a mission's track: sig2scn1's CD track
9 (remade 08) under Enhanced on the real device and files, the list and
levers as set, each track from 3 s before its end (`MERCS_MUSIC_TAIL` over
that), for 14 s: with the list empty, `looped seamlessly` as before; with a
list naming followers, the rolls and their chain.

**Not decided here**: the list itself (his); whether Classic should ever
roll (the original never does); whether a roll should cross-fade rather
than join (each track's own ending is its outro, so a join was built).

## The main menu's track and fire loop (2026-12-10, an amendment)

- Status: **Built 2026-12-10, unflown.** An amendment to this ADR, no new
  number; no `RULE` byte or version, no wire change. It touches the shell's
  presentation only: the simulation, the replays and the soak do not see it.
- The owner, 2026-12-09 (about 23:55): "the new fireloop audio under the
  building destruction directory can also be used for our fireloop at the
  main menu screen. (i've been thinking that we may also add
  `01 Idle Giants (Götterdämmerung Cover).opus` to that main menu screen as
  well, so I'd like to do that too." And of every sample of Kh0rnz's:
  "everything in here will need to be converted to single channel ogg vorbis
  audio before it goes into our actual project files." (The stereo exception
  he offered at 00:02 he withdrew: the WAV is one channel.)
- **What the main menu played before**: the original's own fire loop, the
  archive's `DATABASE.MW2` item 49 (3.52 s, 11,025 Hz, 8-bit, mono; the
  recovered room bed of the main menu, `shell_sound::bed`), looped by the
  shell's bed with a plain join, at level 30 of 127 times the shell's master,
  behind the room curtain's 0.35 s fades; and **no music**: `beds::cue` gave
  the title no room and so silence.
- **The fire loop** is now Kh0rnz's `fireloop.WAV`, converted by
  [ADR 0208](0208-a-remade-sound-library.md)'s method (one channel, 44,100 Hz,
  Ogg Vorbis quality 5, no EQ, no compression) to
  `assets/sounds/remade/menu-fireloop.ogg` beside the library's files, which
  its format test walks (it is not named by a pool: the shell's bed reads it
  by name). The file is held at the library's ceiling (a gain of +5.5 dB, -1
  dBTP; it measures -15.5 LUFS integrated against item 49's -10.5), and the
  bed lifts it the remaining +5.0 dB as it loads (`shell_sound::MENU_FIRE_TRIM_DB`),
  so the bed's own level 30 puts it where today's loop sits. It is cut as a
  loop: the step from its last sample to its first is 0.009 against a
  99th-percentile step of 0.037 inside it, so the bed wraps it as it is and
  **no crossfade was made**. Same placement, level and fades as item 49's
  bed. Credit: provided by Kh0rnz for OpenMercs, as the library's.
  **`MERCS_MENU_FIRE=original`** plays item 49 again.
- **The track** is 01 Idle Giants, which the title now asks the shell's music
  for (`beds::MAIN_MENU`, `Situation::main_menu`): the title and its Options
  page (the pages the fire loop already carries on under), under the player's
  music level and `MERCS_MUSIC` exactly as every shell bed. It is one track,
  so it **loops** by the shell's one-track rule (the decoder rewinds at the
  end, as `Cue::Single`'s other user does); there is no playlist at the title
  to go on to. Narration still outranks it. **`MERCS_MENU_MUSIC=off`** gives
  the title its silence again.
- **Together**: the fire loop plays at about -23 LUFS integrated at the
  device (item 49's -10.5 less 12.5 dB for level 30 of 127, at the master 1.0)
  and Idle Giants (-14.0 LUFS integrated) at about -19 LUFS at the music
  level's default 0.55, so the fire sits near 4 LU under the music. Both
  follow their own master (`MERCS_SHELL_SOUND_VOLUME`, `MERCS_MUSIC_VOLUME`).

## After checklist 9: the feed between frames, the first play, `fire_large` (2026-12-11, an amendment)

- Status: **Built 2026-12-11, unflown, and heard by nobody** (the lane that
  built it could not listen; the run log is its evidence). An amendment, no
  new number; no `RULE` byte or version, no wire change; the simulation, the
  replays and the soak do not see it.
- The owner, flying checklist 9 on 2026-12-10. Block 9, the title: "Sounding
  good. We might have Idle giants fade in from it's 19 second mark for the
  main menu to skip the intro on the first play. Upon looping, it can play
  from the start." Block 7.1, the title with the touch shell on: "The music
  playback seems to be stuttery and stops playing properly while when the
  user is in the options menu." His audio selections the same day:
  "fire_large.wav may actually be the better option for our fire loop sound
  on the main menu and in the game." (The game's fires are another part's.)

**The stutter, and its cause.** The shell's music is decoded on the shell's
own thread and handed to the output half a second ahead (`AHEAD`), and it
was fed only from the shell's drawing (`Music::update`, called once a drawn
frame). The shell draws a settled page on input alone; it draws every frame
only while a room, the live title, a movie or a scripted run asks for it.
The desktop's Options page from the title is drawn over the title, which
asks for every frame, so its music was fed. **The touch shell's Options page
covers the whole frame and draws no title behind it**, so from the moment it
opened no frame was drawn without input, the decoder was not fed, the queue
ran out after half a second, and the music came back for half a second each
time a move of the pointer or a press drew a frame: "stuttery", and stopped.
Nothing in the page itself is at fault (it applies no setting every frame,
and it owns no second player). **The mend**: the shell's event loop, which
runs every pass whether a frame is drawn or not, keeps the decoder fed
(`Music::keep_fed`, at most every 10 ms, feeding only: the cue, the fade and
the level still change with a drawn frame). Every page with no room and no
title behind it gains the same, the touch shell's or the desktop's.
**`MERCS_MUSIC_FEED=frames`** feeds on drawn frames alone, as flown. The run
log now says when the queue runs dry while a track plays (`music: the queue
ran dry ...`, at most every two seconds) and, when a player goes, how many
times it did and the longest wait between two feeds.

**Idle Giants' first play.** The first time the main menu's track starts in
a run of the program it starts at 19.0 s (`beds::MAIN_MENU_FROM_SECONDS`)
and rises over 0.3 s (`MAIN_MENU_FADE_IN_SECONDS`): the track is quiet from
about 16 s and its next phrase opens on a hit at 19.33 s (about -30 dBFS in
20 ms windows from 18.8 s to 19.32 s, then -16 to -11), so the fade passes
through that third of a second and the hit lands at the full level. The
frames before the mark are decoded and dropped (`Track::start_at`), so the
decoder arrives there in the state a play from the start leaves it in.
**"The first play" is the program's**, not the player's: the shell makes a
fresh player for each window handler (the title's, a career's, the shell
after a mission), so the mark is spent once a run. Every later start (back to
the title from the saves, from a career or after a mission) and every loop
plays it from its start; the log names each start (`from 19.0 s, fading in`
or `from its start`) and each loop (`looped to its start (0.0 s)`).
**`MERCS_MENU_MUSIC=start`** plays it from its start every time, as flown;
`MERCS_MENU_MUSIC_FROM=<seconds>` takes the first play from another mark (an
instrument as well: a mark near the end hears the loop).

**`fire_large` for the main menu's fire loop.** Kh0rnz's `fire_large.wav`
(mono at the source, 44,100 Hz, 9.78 s) converted by ADR 0208's method to
`assets/sounds/remade/menu-fire-large.ogg`: +7.3 dB in the file (a true peak
of -1.2 dBTP; at +7.4 the encoder's overshoot read -0.9), -15.2 LUFS
integrated, and a trim of +4.7 dB as it loads
(`shell_sound::MENU_FIRE_LARGE_TRIM_DB`) so it sits where the flown loop sat
(-10.5 LUFS before the bed's level 30 of 127). **Its ends meet as
delivered**, measured on the decoded file: the step from its last sample to
its first is 0.0043 against a median step of 0.0097 inside it (the 99th
percentile 0.075), the second difference at the join 0.012 against 0.066;
and the level of the quarter second either side of the join differs by
1.3 dB, where the file's own quarter seconds step by a median 0.6 dB and up
to 2.2 dB. So the bed wraps it as it is: nothing was cut and no crossfade was
made. (The staging document's "ends do not meet" was said of the machine-gun
loops, not of this file.) **`MERCS_MENU_FIRE=fireloop`** plays checklist 9's
loop; `original` the archive's item 49, as before.

**Seen on the run log** (three silent title runs of the built client, both
controller levers off, the pad's script walking to OPTIONS and opening it at
frame 879, then nothing touched for about 30 s): with the touch shell and
every lever here at its flown value, the queue ran dry 0.56 s after the page
opened and was still unfed 28.6 s later, and the log named `menu-fireloop.ogg`
and Idle Giants `from its start`; with the touch shell and the defaults, no
dry line, `from 19.0 s, fading in over 0.3 s` and `menu-fire-large.ogg`
(9.78 s, trim +4.7 dB); on the desktop's Options page with the feed as
flown, no dry line (the live title draws every frame behind it), item 49,
and from `MERCS_MENU_MUSIC_FROM=245` the loop's `looped to its start (0.0 s)`
eight seconds in. **Not established**: how any of it sounds (nobody
listened); Android (inferred: the same event loop runs there).
