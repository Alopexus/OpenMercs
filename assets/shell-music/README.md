# OpenMercs shell soundtrack

The owner supplied eight completed WAV tracks. Converted on 2026-09-14 to
**Ogg Opus (`.opus`), 128 kbps target VBR, 48 kHz stereo**, the chosen project
delivery format. The original filenames and WAV sources are preserved.

Encoding uses FFmpeg's `libopus`, audio application mode and compression level
10. No level normalization, trimming, fades or loop edits were applied. Actual
container-average bitrates are approximately 130-137 kbps with VBR and overhead.

| Track | Playback length |
| --- | --- |
| 01 Idle Giants (Götterdämmerung Cover) | 4:13.08 |
| 02 Awaiting Orders | 2:20.00 |
| 03 Before Rollout (Götterdämmerung Reprise) | 4:08.00 |
| 04 Preemptive Tension | 2:08.52 |
| 05 Repair and Rearm | 2:48.80 |
| 06 Terms of Service | 2:23.12 |
| 07 Last Shuttle | 3:07.40 |
| 08 Union Class | 2:34.80 |

Total playback: **23:43.72**. The Opus files total **23,849,427 bytes**
(23.85 MB), compared with 273,464,960 bytes for the WAV sources.

All eight outputs passed complete decode checks. Decoded sample-frame counts
match their respective source playback lengths exactly; source SHA-256 hashes
were checked before and after conversion. Encoding remains lossy, as expected
for Opus. Detailed conversion settings, sizes and source/output hashes are in
`out/shell-music-opus-conversion.json` at the workspace root.

Tracks 04 and 05 were renamed by the owner on 2026-09-20, from *Reactor Online*
and *Sensors Online*. The delivered titles and numbering are authoritative and
differ from the earlier prompt suggestions. Further metadata revision is
expected, so **nothing in the client matches on a title**: the player
identifies a track by the number its filename opens with.

## In the game, since 2026-09-20

The `.opus` copies are what the client plays, under
[ADR 0030](../../docs/decisions/0030-the-shell-music.md). The WAVs remain the
editing masters and are not committed.

| Room | Tracks |
| --- | --- |
| MechBay — Hangar, MechLab, Repair | 01 Idle Giants, 03 Before Rollout |
| Office — Contracts, Personnel, Store | 06 Terms of Service |
| Starport — Bridge, MercNet, Departure | 07 Last Shuttle |
| Dropship — the deployed screens, Briefing | 02 Awaiting Orders, 08 Union Class |

04 Preemptive Tension joins the Dropship rotation between the missions of a
multi-mission deployment. 05 Repair and Rearm fades in while the player works
in the MechLab or at repairs on deployment. `MERCS_MUSIC=off` silences the
shell; `MERCS_MUSIC_VOLUME` sets the level.

**Loop points, trims and level normalization are still not applied**, and no
track is edited for looping: a bed plays through and the next begins. A
single-track bed rewinds to its start.

Related documents: scene/deployment plan
and original prompt pack.
