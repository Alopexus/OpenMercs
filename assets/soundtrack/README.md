# OpenMercs mission soundtrack (remade)

The owner's remake of the original's CD soundtrack, delivered 2026-10-13 as
21 tracks of **Opus in `.m4a`, 48 kHz stereo** (1 h 6 min 48 s, 64.2 MB):
"Yours to integrate into the project" and "You can commit the remade set to
the repository" (design review notes, *The soundtrack*).

These `.opus` files are the delivered packets **remuxed into Ogg, not
re-encoded**, by [`tools/soundtrack/remux_soundtrack.py`](../../tools/soundtrack/remux_soundtrack.py):

```text
ffmpeg -i <m4a> -map 0:a -c:a copy -map_metadata 0 <opus>
```

The tool decodes each source and its remux with the same ffmpeg and holds
every sample of the Ogg file's declared length (its last granule less the
pre-skip) to identity; all 21 passed, and a deliberately mismatched pair
(01's source against 02's remux) was refused at its first frame. Each MP4
decode runs 648 frames past the Ogg length (its edit list ends a packet
later); those frames are the encoder's padding and are not played.
[`manifest.json`](manifest.json) records each source's and output's SHA-256,
the pre-skip, the frame count and the check.

## Which mission plays which

A mission plays the CD track its scene's `MUSI` names (2 to 22; training
none), as the original did. The owner, 2026-10-13: "Track 1 was the data
track on the original disk, and then all of the music was from track 2
onwards, in which case, Scalpel is CD TRACK 2, Snake City is CD TRACK 3,
etc." So **remade track NN plays for CD track NN+1**. The client identifies a
track by the number its file name opens with, never by title.

| File | CD track | Length |
| --- | ---: | ---: |
| 01 Scalpel | 2 | 3:29.96 |
| 02 Snake City | 3 | 3:09.60 |
| 03 Dawn Witch | 4 | 3:04.80 |
| 04 Final Strike | 5 | 3:06.32 |
| 05 Phoenix Dawn | 6 | 3:18.00 |
| 06 Homestead | 7 | 3:16.80 |
| 07 Freedom Fight | 8 | 2:25.76 |
| 08 Glittering Gold | 9 | 2:33.56 |
| 09 Back Door | 10 | 3:19.96 |
| 10 Exodus | 11 | 3:01.20 |
| 11 Trojan Horse | 12 | 2:57.20 |
| 12 Tick Tock | 13 | 3:18.68 |
| 13 Crystal Storm | 14 | 3:39.08 |
| 14 Night Wolf | 15 | 3:15.80 |
| 15 Leg-Breaker | 16 | 3:18.80 |
| 16 Dust River | 17 | 3:22.32 |
| 17 Dragon's Teeth | 18 | 3:14.40 |
| 18 Berzerker | 19 | 3:22.00 |
| 19 Götterdämmerung | 20 | 3:37.04 |
| 20 Starlight Hunt | 21 | 3:13.56 |
| 21 Opening Cinematic | 22 | 2:43.20 |

Track 19 (18 Berzerker) is named only by the 8-bit media's multiplayer
`FRE6.MWM`, so no mission in this archive reaches it yet. The research read
behind the rule is `<lane-scratch>/scratch-music/research/original-music.md`; the
decision is [the mission-music ADR](../../docs/decisions/0053-the-mission-music.md)
(a placeholder number), beside ADR 0030.

`MERCS_MISSION_MUSIC` moves this directory, as `MERCS_SHELL_MUSIC` moves the
shell's beds.

## Which track may follow which: `pairing.txt`

Under Enhanced a mission's track loops with no gap. [`pairing.txt`](pairing.txt)
lets a track roll on into another when it ends, instead of starting again:
one line per track, its number, `->`, then the numbers that may follow it,
separated by commas. The follower is chosen at random among them and chains
on by its own line; a track with no line loops as before.

```text
# a comment
08 -> 03, 11
03 -> 08
```

A title after a number is a label and is ignored, so the first line may be
written `08 Glittering Gold -> 03 Dawn Witch, 11 Trojan Horse`; a track may
name itself;
a follower named twice is twice as likely; one line per track. **It ships
with no lines, so nothing rolls until the owner writes them.** A line the
game cannot read, or a missing file, is the empty list, and the log says
which line and why. Classic's disc loop never rolls (the original plays the
same track again). `MERCS_MUSIC_ROLL=off` switches the roll off,
`MERCS_MUSIC_PAIRING=<file>` reads another list, `MERCS_MUSIC_SEED` fixes the
choice (the log gives each mission's seed), and `MERCS_MUSIC_TAIL=<seconds>`
starts every track that near its end, to hear the joins quickly. The
decision is ADR 0030's amendment, *The roll into a second track* (wave 5,
M10).
