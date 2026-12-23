# ADR 0053: the mission music

- Status: **Accepted and built**, 2026-10-13, unflown. Numbered at
  integration, with the `RULE` version it adds, 17 (A5's hull took 16).
- The decisions are the owner's, given 2026-10-13
  (design review notes, *The
  soundtrack*), and one is the coordinator's (the seamless loop under
  Enhanced). The rule they apply to is recovered, in both Titanium builds.
- Wave 5, task M5. Beside [ADR 0030](0030-the-shell-music.md), the shell's
  beds, which it does not change except to let them go with a fade.

## Context

No mission music played in this client. The original plays one CD audio
track a mission. A research read of both builds
(`<lane-scratch>/scratch-music/research/original-music.md`; spot-read again for
this ADR at the start, the sequence slot and the table-of-contents check)
found the whole rule, and that it is small:

- **Which track.** The scene's root carries a 24-byte `MUSI` chunk naming a
  `MUS` record ([`bwd-audio-records.md`](../formats/bwd-audio-records.md));
  the record's first integer is the CD track
  ([`mus-and-xmid.md`](../formats/mus-and-xmid.md)). 104 of the archive's
  108 scenes carry one, selecting tracks 2 to 22 (19 only on the 8-bit
  media's `FRE6.MWM`); the four training scenes carry none and are silent.
  `TRACK0` fails the start's check against the disc's table of contents
  (16-bit `0x1000FA51` calling `0x10052F6E`, first to last track) and plays
  nothing.
- **When.** The start (16-bit `0x1000F9A7`, 8-bit `0x1000AB00`) runs once a
  mission, latched (`[0x100A6310]`, 8-bit `[0x10083380]`), called from the
  frame loop the first time the launch state is ready (16-bit `0x1004726B`;
  the 8-bit build's log calls it `GoLaunch == GO_READY`). Nothing else
  writes the playing track, so **no event changes it**.
- **The loop.** `MCI_PLAY` from the track's start to the next track's, with
  no notify. A tick every frame (`0x1000FB6D`) polls the CD's mode every 362
  ticks, two seconds at the project's measured 181 Hz, and on a change plays
  the same track again: the same track, never the next, restarted 0 to 2 s
  after its end. The disc's tracks end in about 4 s of mastered silence
  (measured on the image), so the audible gap was 4 to 6 s.
- **Held.** The frame loop's pause block (`0x10047A1D`) pauses the CD
  (`0x1000FAB2`, `MCI_PAUSE`) and resumes it after (`0x1000FAFF`,
  `MCI_RESUME`) while the in-mission menu is open, `PAUSE_GAME` has paused
  the mission, or the window has lost the activation; never in a network
  game.
- **The end.** Victory, defeat, death and ejection do not touch it: the track
  plays on through the end sequence until the simulation leaves its loop,
  and the shutdown (`0x1000FD09`) stops the CD and closes it.
- **The level.** The sim's own *Audio Ctrl* menu has a **Music** slider,
  option 2 (`[0x1008B8A4]`, `0..0x10000`), applied with `auxSetVolume`;
  **zero is off** (it clears the CD-music flags and nothing starts; raising
  it starts the music, `0x1000F6D0`). It is kept with the sound settings in
  `mw2snd.cfg`.
- **The shell plays none.** `MW2SHELL.DLL` imports no MCI function; its XMIDI
  sequence class (`0x10071AF0`) is never constructed. The opening movie
  carries its own audio.

The owner remade the soundtrack, 21 tracks, and gave three answers: "Track 1
was the data track on the original disk, and then all of the music was from
track 2 onwards, in which case, Scalpel is CD TRACK 2, Snake City is CD TRACK
3, etc."; "You can commit the remade set to the repository"; and the
originals from a folder the player points at, "in Ogg Vorbis format (we may
want to support a few different formats ...), ... hopefully track 1 or
filename starting 01 should be scalpel". On the decoder: "Symphonia should
be fine given that we'll be open-source as well."

## Decision

1. **The rule is the original's in both presets** (`music::mission`,
   `mercs_assets::mission_music`). The scene root's `MUSI` names the CD
   track; it starts once at the mission's first simulation step, loops the
   same track for the whole mission, is held while the mission menu is open,
   the mission is paused on `P`, or the window is not the player's (the
   headset's session focus counts as the window's, as the rumble's rule has
   it), resumes from where it was held, plays on through the ending, and
   stops, faded over 80 ms, when the mission's window handler closes. No
   `MUSI` and `TRACK0` play nothing, so training is silent in both presets.
   The selection is not elaborated: a richer Enhanced selection is a later
   design with the owner.
2. **The recording is the preset's**, a presentation setting with a Classic
   column, `Presentation::soundtrack`:
   - **Enhanced, `Remade`**: the owner's set in `assets/soundtrack`, **remade
     track NN for CD track NN+1**, 01 Scalpel for CD 2 to 21 Opening
     Cinematic for CD 22 (lut1 and sig1).
   - **Classic, `Originals`**: the player's own copy of the original's tracks
     from a folder they name (the Options page's *Original soundtrack
     folder*, saved in `sound.json` beside the saves; `MERCS_ORIGINAL_MUSIC`
     over it). **With no folder set, Classic plays the remade set and says
     so** on the log and on the Options page; likewise for a CD track the
     collection lacks or refuses.
3. **The loop is the preset's**, `Presentation::music_loop`: Classic's
   `Disc` is the original's (played to its end, its own tail included, then
   restarted at the next two-second poll counted from the start while not
   held); Enhanced's `Seamless` runs the end straight into the start. The
   coordinator's call: the original's 4 to 6 s gap is the disc's mastered
   silence, not a choice.
4. **The level** is this client's music level, which the shell's beds play
   at too: the original's Music slider, kept in `sound.json`
   (`sound_settings`), stepped from the mission menu's options page
   (*Music*: Off, 10, 25, 40, 55, 70, 85, 100 %) and set on the shell's
   Options page; zero is off, and a mission that goes live at zero starts
   its track when the level is raised, as `0x1000F6D0` does.
   `MERCS_MUSIC_VOLUME` stays the lever over it and `MERCS_MUSIC=off` the
   switch.
5. **The originals' ordering.** A file's number is its track-number tag,
   else the number its file name opens with. A collection holding a 1 is
   numbered from one (01 Scalpel is CD 2). A collection with no 1 and a 22 is
   a rip that kept the disc's numbers (02 Scalpel is CD 2). **Anything else
   is refused on the log rather than guessed**: 02 to 21 could be either; 01
   beside 22 is neither; two files on one number leave that track unplayed.
6. **The decoders sit behind one seam**, `music::decode::Decode`: the
   vendored libopus (ADR 0030) for the remade set and an original in Opus;
   `symphonia` 0.5.5 (MPL-2.0, pure Rust) for Ogg Vorbis, FLAC, MP3 and WAV,
   its features limited to those four, in `mercs-client` only (the
   architecture test names it). Replacing either is a module.
7. **The remade set is a lossless remux** of the owner's delivery, Opus
   packets moved from MP4 into Ogg unchanged
   ([`tools/soundtrack/remux_soundtrack.py`](../../tools/soundtrack/remux_soundtrack.py)),
   every track checked sample-identical to its source over the Ogg length;
   64 MB, committed, `-text`.
8. **The shell's beds fade out** (0.35 s, the duck's time) when the shell's
   window handler is dropped for a mission, rather than being cut, and a new
   player brings them back in the shell. The mission's track starts only at
   go-live, after the load, so the two never overlap.
9. **The opening movie is unchanged.** The owner has not decided whether its
   embedded track is used.

## Consequences

- `Presentation` gains `soundtrack` and `music_loop`; the `RULE` chunk's
  version 17 appends them, and an older save takes its
  preset's column. **Sound is set aside from the look**: `Presentation::
  look_preset` is the preset with the two left out, and the shadows' choice,
  the world's repairs and the dressing's `classic_look` read it, so choosing
  the soundtrack never changes a picture. The page's preset (Classic,
  Enhanced, Custom) still counts them.
- Levers: `MERCS_SOUNDTRACK=remade|originals` (also `enhanced`, `classic`),
  `MERCS_MUSIC_LOOP=seamless|disc` (also `gap`), `MERCS_ORIGINAL_MUSIC=<dir>`,
  `MERCS_MISSION_MUSIC=<dir>` (the remade set's directory),
  `MERCS_MUSIC_VOLUME`, `MERCS_MUSIC=off`, and `MERCS_MUSIC_DUMP=<file>`, an
  instrument writing the music's output as raw `f32` at the device's rate.
- Every mission build says what it chose, self-test and probe alike:
  `music: sig2scn1 TRACK9, CD track 9: remade 08 Glittering Gold, looped
  seamlessly`. A flight says when it started, each hold and resume, the
  first loops, and at the end what was heard.
- Sound only: nothing reaches the simulation, a replay's checkpoints or a
  frame. The standard run's recordings predate version 17 and take the
  default column.
- `symphonia` adds ten crates to the lock (160 lines, no version of an
  existing crate moved; `gpu-allocator` still resolves `windows 0.58.0`).
- Tests with no device: the census of all 108 scenes against the research
  read (`corpus_mission_music`, archive-backed), the `MUS` group's records,
  the ordering rules, the transport's start, disc loop and hold, the queue's
  hold and rates, the levers, the version, and the WAV decode behind the
  seam; the remux's own per-track check.

## What is not decided here

- **Classic with no folder plays the remade set.** The owner may prefer
  silence there, as the original with no disc; a question for him.
- **The gap under Classic with the remade set** is the poll alone (0 to
  2 s): the remade tracks carry no 4 s tail. Whether Classic should add the
  disc's silence to a remade track is his.
- **Which remade title is which CD track** is his rule (NN for NN+1); the
  research found the briefing codenames do not map one to one, and track 19
  (18 Berzerker) is reached by no mission in the 16-bit data.
- **A richer Enhanced selection** (per situation, per contract) is a later
  design. (Wave 5, M10: under Enhanced a track that ends may now roll into
  a follower the owner's pairing list allows, the list shipped empty; ADR
  0030's amendment, *The roll into a second track*. The scene's choice of
  the first track is unchanged.)
- **The opening movie's track.**

## "Track NN" names, and the owner's own folder (wave 5, M6)

- Status: **Built 2026-10-15, unflown.** The owner's Q19 of stage 1: "Yes.
  And if the track number metadata is present, that can be used too."; his
  Q9 of stage 2: "the originals that are playing (if pulled from the CD ROM)
  are inferior (shortened). The good versions are at
  <music>\Mech2Mercs so lets load those (if we aren't
  already)."

**The ordering takes a third number.** A file's number is its track-number
tag, else the number its file name opens with, else **the number after the
word "Track"** in its name (`MW2 Mercenaries - Track 02.flac`, `track_9`,
`Track-12 Tick Tock`; the word must stand alone, so `Soundtrack 2` is not
one, and the last such word counts). The numbering rules of item 5 are
unchanged: a rip named `Track 02` to `Track 22` with no tags is numbered as
the disc.

**Where the tag and the name disagree, the tag wins**, as item 5 already
had it for a leading number, and the collection's summary line on the log
and the Options page says how many did (`; 21 whose tag and name disagree,
ordered by the tag`). The tag is the one number a player's tagger wrote on
purpose; a name may be a ripper's own order. Tested both ways
(`music::originals`): a `Track 02`..`22` set tagged 1..21 is numbered from
one by its tags, and a file named `05` tagged 1 plays for CD track 2.

**His folder was not loaded, and its numbering was already right.** His
Classic flights set no folder, so they played the remade set (the log's
`no original soundtrack folder is set`). The folder holds 21 Ogg Vorbis
files `01 Scalpel.ogg` to `21 Opening Cinematic.ogg`, tagged `TRACKNUMBER`
1 to 21 with `TRACKTOTAL` 21, so tags and names agree and the collection is
numbered from one: **`08 Glittering Gold.ogg` plays for `sig2scn1`'s
`TRACK9`**, as the remade set's 08 does (the ignored test
`the_owners_folder_plays_08_glittering_gold_for_cd_track_9`, with
`MERCS_ORIGINAL_MUSIC` naming it; since 2026-12-08 a block of
`a_real_collection_orders_onto_the_disc_and_decodes`). No rule changed for it. The review
launcher's Classic block now sets `MERCS_ORIGINAL_MUSIC` to
`-OriginalMusic`, which defaults to that folder and is set only when the
folder exists (a warning says so otherwise; `-OriginalMusic ''` leaves it
unset).

**Both kinds of folder exist, and both are handled without asking him**:
files numbered like the remade set (01 for CD track 2, his folder) and
files numbered by the disc (02 to 22, his FLAC rip on D:), told apart by
whether the set holds a 1 or a 22, as item 5 has it.

## Net games (2026-12-24)

**No net flight played its mission's track**, a co-op commander's and
guest's and a pilot's on a server alike. The track started at the session's
first step, and a net flight's ticks are the server clock's
([ADR 0114](0114-the-windowed-client-joins-a-match.md)): its session never steps,
so the count it waited for stayed at none.

- **It starts at the player's own first tick**, so a player who joins late
  or comes back hears it from the top as he goes live.
- **It is not held** while the menu is up or the window has lost the focus:
  the mission goes on, and the original never holds the disc in a network
  game (`[0x100A6C88]`, tested by the pause block at `0x10047A1D`). The
  mission's sounds are still held there, as they were.
- **The recording and the loop are the player's**, from his own shell's
  Options, and the level his machine's. They were read from the match's
  launch, which is the host's career's.
