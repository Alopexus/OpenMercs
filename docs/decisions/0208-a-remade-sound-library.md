# ADR 0208: A remade sound library: Kh0rnz's weapons, Mech deaths and reactor

- Status: **Built**, 2026-11-14 (round twenty-four, lane audio). **Enhanced's
  default since 2026-11-15** (the owner, after auditioning: "Remade as
  enhanced's default"; *His picks*, below). Enhanced only:
  Classic plays the original's sounds whatever is chosen. No `RULE` version
  and no wire change: the simulation's state and the replays are untouched;
  one presentation-only field rides the simulation's sound requests.
  **Amended 2026-12-10** (lane sfxwire): the weapons' pools are the owner's
  selections from Kh0rnz's second delivery (*The owner's selections*); the
  library as flown before is a lever. **Amended 2026-12-11** (lane
  sfxcockpit): his gait changes and landings, stereo from the cockpit (*The
  gait changes and the landings*).
- Credit: **the sounds are Kh0rnz's, provided by Kh0rnz for OpenMercs.**
  The owner, checklist 23: "Kh0rnz is happy to provide these assets to the
  project free of charge. I'll be crediting him within the OpenMercs Credits
  (which don't yet exist) before release."
- Related: [ADR 0011](0011-sound-device.md) (the sound host and its policy);
  `assets/sounds/README.md` and `assets/sounds/remade/README.md`;
  `crate::sound_library` and `crate::audio` in the client.

## Context

The owner, 2026-11-14: "We have a bunch of new audio that's been provided to
us by a new contributor to the project, Kh0rnz, who previously worked as a
foley artist for MechWarrior Living Legends and several other projects. [...]
the general plan is to take these, convert them to ogg vorbis, single
channel, 44.1KHz audio at a reasonable bitrate and have a small catalog of
audio samples to play at random (with distribution evening over time) for
each given weapon size. This would be available as an enhanced mode audio
selection option (original audio, remade audio) and potentially other audio
library options in future, but these to start with."

He sent 57 WAVs (45 MB), unsorted, in `assets/Kh0rnz_audio` of his checkout
(not committed). Every file was probed for its format, length, loudness
(EBU R128 by ffmpeg's `ebur128`: integrated, the loudest 400 ms momentary,
true peak), a hash, the stereo channels' correlation, and its shape
(attack, tail, spectral centroid); pairs that looked alike were
cross-correlated at a common rate.

## What he sent

- **Formats vary**: 11,025 Hz to 96 kHz, 16- and 24-bit, every one stereo.
  The two channels are positively correlated in all 57 (0.38 to 0.99), so a
  plain `(L+R)/2` downmix cancels nothing: against the 3 dB a coherent pair
  loses, the mono's integrated loudness is at most 1.1 dB under
  (`MW2 MPL.wav`), within 0.5 dB for most.
- **Duplicates**: the three `AC 10 single shot V1/V2/v3` are byte-identical
  to `AC 10  V1/V2/v3`. The seven 11,025 Hz `AC 20 v...` files are the same
  audio as their `(1)` namesakes at 44.1 kHz (correlation 1.000, 2.0 dB
  down): the `(1)` files are the masters.
- **Takes and revisions**: `AC 10  V4` (44.1 kHz) is a revision of `AC 10  V1`
  (11,025 Hz; 0.965 correlated, 19 ms apart). `AC 10  V2` and `v3` exist only
  at 11,025 Hz. `AC 20 v2 - 1` and `- 2` are near-twins (0.963); the other
  same-named pairs are different takes (`AC 5 V2` and `AC 5 V2 (1)`: 0.40).
- **Unclear names**: `AC 2 WIP AFTER` (the only AC/2, marked WIP); `AC v1`,
  `v2`, `v3` (no size: the shortest and sharpest shots, 1.2 to 1.3 s, a 5 to
  15 ms attack, so pooled with the AC/2).
- **His sounds are more dynamic than the originals**: the archive's 8-bit
  samples sit at full scale with a small crest factor, his peak 4 to 7 dB
  over their loudest 400 ms. A gain alone cannot bring most of his to the
  original's loudness without clipping (see *Levels*).

The whole catalogue, every file:

| File | Format | Length | I / M max / TP | Mono loss | SHA-256 (12) | Pool | Gain |
| --- | --- | ---: | --- | ---: | --- | --- | ---: |
| `AC 10  V1.wav` | 11.025 kHz 2 ch 24-bit | 2.00 s | -13.9 / -9.1 LUFS / -1.1 dBTP | -0.2 dB | `613865b9391a` | ambiguous (ac10) → `ac-10-v1.ogg` (not shipped) | +0.0 dB |
| `AC 10  V2.wav` | 11.025 kHz 2 ch 24-bit | 5.88 s | -15.4 / -10.6 LUFS / -0.1 dBTP | -0.2 dB | `b7615296c71b` | ambiguous (ac10) → `ac-10-v2.ogg` (not shipped) | -0.5 dB |
| `AC 10  v3.wav` | 11.025 kHz 2 ch 24-bit | 5.88 s | -15.4 / -10.4 LUFS / -1.1 dBTP | -0.1 dB | `728d65d3552e` | ambiguous (ac10) → `ac-10-v3.ogg` (not shipped) | +0.4 dB |
| `AC 10  V4.wav` | 44.1 kHz 2 ch 24-bit | 2.02 s | -12.8 / -8.7 LUFS / -0.6 dBTP | -0.3 dB | `1676644e769c` | ac10 → `ac-10-v4.ogg` | -0.3 dB |
| `AC 10 1 v4.wav` | 48 kHz 2 ch 16-bit | 7.10 s | -9.7 / -4.7 LUFS / +1.8 dBTP | -0.8 dB | `6e5e067e1a79` | ac10 → `ac-10-1-v4.ogg` | -3.9 dB |
| `AC 10 single shot V1.wav` | 11.025 kHz 2 ch 24-bit | 2.00 s | -13.9 / -9.1 LUFS / -1.1 dBTP | -0.2 dB | `613865b9391a` | left out: byte-identical to `AC 10  V1.wav` | |
| `AC 10 single shot V2.wav` | 11.025 kHz 2 ch 24-bit | 5.88 s | -15.4 / -10.6 LUFS / -0.1 dBTP | -0.2 dB | `b7615296c71b` | left out: byte-identical to `AC 10  V2.wav` | |
| `AC 10 single shot v3.wav` | 11.025 kHz 2 ch 24-bit | 5.88 s | -15.4 / -10.4 LUFS / -1.1 dBTP | -0.1 dB | `728d65d3552e` | left out: byte-identical to `AC 10  v3.wav` | |
| `AC 2 WIP AFTER.wav` | 44.1 kHz 2 ch 16-bit | 4.10 s | -9.6 / -6.4 LUFS / +0.1 dBTP | -0.1 dB | `b1feaf69ffc6` | ac2 → `ac-2-wip-after.ogg` | -2.0 dB |
| `AC 20 shot 1 v2.wav` | 48 kHz 2 ch 16-bit | 4.37 s | -12.5 / -6.9 LUFS / +0.1 dBTP | -0.4 dB | `a91f093f3238` | ac20 → `ac-20-shot-1-v2.ogg` | -1.7 dB |
| `AC 20 v1 (1).wav` | 44.1 kHz 2 ch 24-bit | 3.16 s | -11.3 / -8.1 LUFS / -0.7 dBTP | -0.1 dB | `60bbe7a68501` | ac20 → `ac-20-v1-hq.ogg` | -0.6 dB |
| `AC 20 v1.wav` | 11.025 kHz 2 ch 24-bit | 3.16 s | -13.6 / -10.0 LUFS / -2.6 dBTP | +0.0 dB | `bd53355d1489` | left out: the 11,025 Hz rendition of `AC 20 v1 (1).wav` | |
| `AC 20 v2 (1).wav` | 44.1 kHz 2 ch 24-bit | 3.16 s | -11.2 / -8.0 LUFS / -0.6 dBTP | -0.1 dB | `8cef74bf7971` | ac20 → `ac-20-v2-hq.ogg` | -0.7 dB |
| `AC 20 v2 - 1 (1).wav` | 44.1 kHz 2 ch 24-bit | 4.14 s | -11.5 / -7.6 LUFS / -0.1 dBTP | +0.1 dB | `337c7dee991a` | ac20 → `ac-20-v2-1-hq.ogg` | -1.1 dB |
| `AC 20 v2 - 1.wav` | 11.025 kHz 2 ch 24-bit | 4.14 s | -14.1 / -9.4 LUFS / -2.1 dBTP | +0.2 dB | `2fc3cd9baefa` | left out: the 11,025 Hz rendition of `AC 20 v2 - 1 (1).wav` | |
| `AC 20 v2 - 2 (1).wav` | 44.1 kHz 2 ch 24-bit | 4.14 s | -11.5 / -7.6 LUFS / -0.2 dBTP | +0.2 dB | `56c1c3dc7aee` | ac20 → `ac-20-v2-2-hq.ogg` | -1.1 dB |
| `AC 20 v2 - 2.wav` | 11.025 kHz 2 ch 24-bit | 4.14 s | -14.1 / -9.6 LUFS / -2.2 dBTP | +0.1 dB | `3d36c9525784` | left out: the 11,025 Hz rendition of `AC 20 v2 - 2 (1).wav` | |
| `AC 20 v2 - 3 (1).wav` | 44.1 kHz 2 ch 24-bit | 4.14 s | -11.9 / -7.8 LUFS / -0.5 dBTP | +0.5 dB | `4667cbd178ba` | ac20 → `ac-20-v2-3-hq.ogg` | -0.9 dB |
| `AC 20 v2 - 3.wav` | 11.025 kHz 2 ch 24-bit | 4.14 s | -14.2 / -9.6 LUFS / -2.5 dBTP | +0.2 dB | `656984d94dda` | left out: the 11,025 Hz rendition of `AC 20 v2 - 3 (1).wav` | |
| `AC 20 v2 - 4 (1).wav` | 44.1 kHz 2 ch 24-bit | 7.19 s | -11.9 / -7.2 LUFS / -0.2 dBTP | +0.1 dB | `0aaca9537d9c` | ac20 → `ac-20-v2-4-hq.ogg` | -1.5 dB |
| `AC 20 v2 - 4.wav` | 11.025 kHz 2 ch 24-bit | 7.19 s | -14.3 / -9.1 LUFS / -2.2 dBTP | -0.1 dB | `9e3dc4f32696` | left out: the 11,025 Hz rendition of `AC 20 v2 - 4 (1).wav` | |
| `AC 20 v2.wav` | 11.025 kHz 2 ch 24-bit | 3.16 s | -13.5 / -9.9 LUFS / -2.6 dBTP | -0.1 dB | `d70454de0eed` | left out: the 11,025 Hz rendition of `AC 20 v2 (1).wav` | |
| `AC 20 v3 (1).wav` | 44.1 kHz 2 ch 24-bit | 3.16 s | -11.4 / -8.3 LUFS / -0.5 dBTP | +0.0 dB | `02ca713adac0` | ac20 → `ac-20-v3-hq.ogg` | -0.4 dB |
| `AC 20 v3.wav` | 11.025 kHz 2 ch 24-bit | 3.16 s | -13.6 / -10.2 LUFS / -2.5 dBTP | -0.1 dB | `71d45d3c5f01` | left out: the 11,025 Hz rendition of `AC 20 v3 (1).wav` | |
| `AC 5 8 v2.wav` | 48 kHz 2 ch 16-bit | 3.01 s | -14.3 / -9.6 LUFS / -0.3 dBTP | -0.7 dB | `c4cfe2ce2fc4` | ac5 → `ac-5-8-v2.ogg` | -1.2 dB |
| `AC 5 V1.wav` | 44.1 kHz 2 ch 24-bit | 3.69 s | -15.7 / -11.7 LUFS / -3.0 dBTP | +0.0 dB | `56f378b89a25` | ac5 → `ac-5-v1.ogg` | +0.7 dB |
| `AC 5 V2 (1).wav` | 44.1 kHz 2 ch 24-bit | 4.68 s | -15.5 / -11.1 LUFS / -2.1 dBTP | -0.1 dB | `d270568cd3c6` | ac5 → `ac-5-v2-hq.ogg` | +0.3 dB |
| `AC 5 V2.wav` | 44.1 kHz 2 ch 24-bit | 4.89 s | -12.7 / -8.9 LUFS / -0.6 dBTP | -0.1 dB | `f10e003782df` | ac5 → `ac-5-v2.ogg` | -1.9 dB |
| `AC 5 v3.wav` | 44.1 kHz 2 ch 24-bit | 3.70 s | -15.5 / -11.3 LUFS / -1.4 dBTP | -0.1 dB | `ef16350728c4` | ac5 → `ac-5-v3.ogg` | +0.5 dB |
| `AC 5.wav` | 44.1 kHz 2 ch 16-bit | 4.26 s | -8.4 / -5.6 LUFS / -0.7 dBTP | -0.3 dB | `a285ae836bb6` | ac5 → `ac-5.ogg` | -5.1 dB |
| `AC v1.wav` | 44.1 kHz 2 ch 24-bit | 1.32 s | -13.8 / -10.2 LUFS / -2.9 dBTP | -0.1 dB | `271130b23319` | ac2 → `ac-v1.ogg` | +1.8 dB |
| `AC v2.wav` | 44.1 kHz 2 ch 24-bit | 1.28 s | -13.9 / -10.2 LUFS / -2.9 dBTP | -0.2 dB | `919aead7996b` | ac2 → `ac-v2.ogg` | +1.8 dB |
| `AC v3.wav` | 44.1 kHz 2 ch 24-bit | 1.22 s | -14.1 / -10.3 LUFS / -2.9 dBTP | -0.2 dB | `c9417ecdb591` | ac2 → `ac-v3.ogg` | +1.9 dB |
| `LBX 10 1.wav` | 48 kHz 2 ch 16-bit | 2.79 s | -9.8 / -5.4 LUFS / +0.2 dBTP | -0.8 dB | `8dc07c118913` | lbx10 → `lbx-10-1.ogg` | -0.8 dB |
| `LBX 5 4.wav` | 48 kHz 2 ch 16-bit | 2.94 s | -11.4 / -7.3 LUFS / +0.2 dBTP | -0.6 dB | `7e516809aece` | lbx5 → `lbx-5-4.ogg` | -0.6 dB |
| `Mech explosion mid 1.wav` | 44.1 kHz 2 ch 16-bit | 7.21 s | -8.3 / -4.2 LUFS / +0.1 dBTP | -0.3 dB | `de5622dc4a70` | mech_explosion → `mech-explosion-mid-1.ogg` | -5.5 dB |
| `mech explosion mid 2.wav` | 44.1 kHz 2 ch 16-bit | 3.25 s | -13.2 / -8.8 LUFS / +0.0 dBTP | +0.0 dB | `9ef84b98f631` | mech_explosion → `mech-explosion-mid-2.ogg` | -1.0 dB |
| `mech explosion mid 3.wav` | 44.1 kHz 2 ch 16-bit | 2.81 s | -8.7 / -5.5 LUFS / +0.1 dBTP | -0.3 dB | `ca0d03b8da85` | mech_explosion → `mech-explosion-mid-3.ogg` | -4.4 dB |
| `mech explosion mid 4.wav` | 44.1 kHz 2 ch 16-bit | 3.21 s | -8.9 / -5.4 LUFS / +0.2 dBTP | -0.3 dB | `619cca3928ce` | mech_explosion → `mech-explosion-mid-4.ogg` | -4.4 dB |
| `mech explosion mid 5.wav` | 44.1 kHz 2 ch 16-bit | 2.67 s | -8.8 / -5.3 LUFS / +0.1 dBTP | -0.5 dB | `38dfbff901f7` | mech_explosion → `mech-explosion-mid-5.ogg` | -4.3 dB |
| `Mech power cold start V4.wav` | 48 kHz 2 ch 16-bit | 13.50 s | -12.3 / -9.1 LUFS / -0.8 dBTP | -0.2 dB | `b948173f00dd` | reactor_cold_start → `mech-power-cold-start-v4.ogg` | -0.2 dB |
| `MW 2 AC 10.wav` | 44.1 kHz 2 ch 16-bit | 4.04 s | -9.5 / -4.7 LUFS / +0.4 dBTP | -0.5 dB | `5955766f346b` | ac10 → `mw-2-ac-10.ogg` | -4.3 dB |
| `MW 2 AC 20.wav` | 44.1 kHz 2 ch 16-bit | 7.29 s | -8.3 / -4.4 LUFS / +0.7 dBTP | -0.7 dB | `f1626dadb739` | ac20 → `mw-2-ac-20.ogg` | -3.9 dB |
| `MW 2 Gauss 1.wav` | 48 kHz 2 ch 16-bit | 7.73 s | -9.9 / -4.8 LUFS / +0.7 dBTP | -0.5 dB | `cef0f855f693` | gauss → `mw-2-gauss-1.ogg` | -1.5 dB |
| `MW 2 LL.wav` | 96 kHz 2 ch 16-bit | 3.20 s | -8.3 / -6.6 LUFS / +0.1 dBTP | -1.0 dB | `2396f85a3ca9` | large_laser → `mw-2-ll.ogg` | -1.1 dB |
| `MW 2 LRM 20- 2.wav` | 22.05 kHz 2 ch 16-bit | 3.25 s | -4.7 / -2.9 LUFS / +1.4 dBTP | -0.9 dB | `3b62cf4210d6` | lrm → `mw-2-lrm-20-2.ogg` | -2.4 dB |
| `MW 2 PPC 1.wav` | 96 kHz 2 ch 16-bit | 3.54 s | -10.8 / -8.0 LUFS / +0.0 dBTP | -0.6 dB | `5372e2804161` | ppc → `mw-2-ppc-1.ogg` | -1.0 dB |
| `MW 2 SRM - 1.wav` | 44.1 kHz 2 ch 16-bit | 3.91 s | -9.5 / -7.1 LUFS / +0.1 dBTP | -0.2 dB | `f8867dd7b45e` | srm → `mw-2-srm-1.ogg` | -1.1 dB |
| `MW2 LBX.wav` | 44.1 kHz 2 ch 16-bit | 3.71 s | -9.6 / -5.1 LUFS / +0.7 dBTP | -0.2 dB | `4996ce707269` | lbx10 → `mw2-lbx.ogg` | -1.3 dB |
| `MW2 LP.wav` | 96 kHz 2 ch 16-bit | 3.20 s | -6.0 / -4.1 LUFS / +0.2 dBTP | -0.9 dB | `0bea89dd05ad` | large_pulse → `mw2-lp.ogg` | -1.2 dB |
| `MW2 MPL.wav` | 96 kHz 2 ch 16-bit | 2.02 s | -5.4 / -4.1 LUFS / +0.1 dBTP | -1.1 dB | `d8fbc5715972` | medium_pulse → `mw2-mpl.ogg` | -1.3 dB |
| `Reactor hot start  V2.wav` | 96 kHz 2 ch 16-bit | 5.13 s | -9.5 / -7.9 LUFS / +0.0 dBTP | -0.3 dB | `d84b03b9c506` | reactor_hot_start → `reactor-hot-start-v2.ogg` | -1.0 dB |
| `Reactor shutdown coc V2.wav` | 96 kHz 2 ch 16-bit | 4.05 s | -16.4 / -13.2 LUFS / -3.9 dBTP | -1.0 dB | `71234b83d8f9` | reactor_shutdown → `reactor-shutdown-coc-v2.ogg` | +3.4 dB |
| `UAC10 2 b.wav` | 48 kHz 2 ch 16-bit | 4.15 s | -10.3 / -5.8 LUFS / +1.2 dBTP | -0.8 dB | `7ec9271a4ee7` | uac10 → `uac10-2-b.ogg` | -1.3 dB |
| `UAC20 1 b.wav` | 48 kHz 2 ch 16-bit | 7.36 s | -11.4 / -7.0 LUFS / +1.3 dBTP | -0.3 dB | `0b97e40a87c0` | uac20 → `uac20-1-b.ogg` | -1.1 dB |
| `UAC20 shot 2 v2.wav` | 48 kHz 2 ch 16-bit | 7.38 s | -12.0 / -5.4 LUFS / +1.2 dBTP | -0.2 dB | `27d628829014` | uac20 → `uac20-shot-2-v2.ogg` | -3.0 dB |
| `UAC5 1 IS.wav` | 48 kHz 2 ch 16-bit | 2.95 s | -10.5 / -6.6 LUFS / +1.1 dBTP | -0.6 dB | `01fb3521d2b8` | uac5 → `uac5-1-is.ogg` | -1.7 dB |

*I / M max / TP* are the stereo file's integrated loudness, loudest 400 ms
and true peak. *Mono loss* is the `(L+R)/2` mono's integrated loudness
against the stereo's less 3.01 dB: near zero is a coherent pair, -3 an
uncorrelated one. *Gain* is what the conversion applied to the mono.

## Decision

1. **Pools** (`assets/sounds/remade/library.json`), by the weapon records'
   own names (`mercs_sim::weapon_catalog::CATALOG`):

   | Pool | Samples | Plays for | Set against |
   | --- | ---: | --- | --- |
   | `ac2` | 4 | `AC2`; `cuAC2` and `cLBAC2` by size | 622 |
   | `ac5` | 6 | `AC5` | 622 |
   | `ac10` | 3 | `AC10` | 622 |
   | `ac20` | 9 | `AC20`; `cLBAC20` by size | 622 |
   | `uac5` | 1 | `uAC5`, `cuAC5` | 646 |
   | `uac10` | 1 | `cuAC10` | 646 |
   | `uac20` | 2 | `cuAC20` | 646 |
   | `lbx5` | 1 | `cLBAC5` | 646 |
   | `lbx10` | 2 | `LBAC10`, `cLBAC10` | 646 |
   | `gauss` | 1 | `GAUSS`, `cGAUSS` | 276 |
   | `large_laser` | 1 | `LLAS`, `erLLAS`, `cerLLAS` | 616 |
   | `large_pulse` | 1 | `LPLAS`, `cLPLAS` | 617 |
   | `medium_pulse` | 1 | `MPLAS`, `cMPLAS` | 623 |
   | `ppc` | 1 | `PPC`, `erPPC`, `cerPPC` | 584 |
   | `lrm` | 1 | every LRM, both sides | 618 |
   | `srm` | 1 | `SRM6`, `SRM4`, `SRM2`, `cSRM6`, `cSRM4`, `cSRM2` | 609 |
   | `mech_explosion` | 5 | a Mech's death blast | 267 |
   | `reactor_cold_start` | 1 | a Mech's first start-up in the mission | 268 |
   | `reactor_hot_start` | 1 | any later start-up of the same Mech | 268 |
   | `reactor_shutdown` | 1 | the power key's shutdown | 263 |

   Everything else plays the original's: the machine guns, the flamers, the
   medium and small lasers, the small pulse laser, the Streaks, NARC, AMS,
   the Arrow IV, the torpedo, the nuke, every impact, the wreck's pops, the
   HUD's cues. *By size* marks a Clan record with no pool of its own kind
   (there is no Ultra AC/2, LB 2-X or LB 20-X sample) taking the plain
   autocannon of its size, a choice for the owner.

2. **The events** (where the game makes them, all in the simulation's
   request paths, tagged there):
   - *Mech death*: the death blast, effect 13 (`DEATH_INDEX`), the spawner's
     tail asking for its sound 267 at the body (`light_death` → the pool's
     pending sounds). Only that request: the wreck's pops (227, the same
     samples) and the HUD's down cue for the player's own Mech (267, the
     lifecycle cue at state 0 or 4) keep the original's.
   - *Reactor start*: `STARTUP_SOUND` (268, `MECTURX2`), the `OFF` arm of the
     lifecycle dispatch, for the player (`step_power`) and for every actor
     that is not opposing (`request_startup_sound`). Every Mech opens a
     mission powered down, so its first start-up is the **cold start**; a
     second start-up of the same Mech (after the power key or a heat
     shutdown) is the **hot start**. The host tells them apart by the
     actor's world handle, which the cue carries. The cold start's swell
     peaks at 8.2 s, which is about where the player's six to eight seconds
     of `STARTING` end. **A start-up asked for again within 6.0 s of the
     same Mech's last is that start-up** and takes its pool
     (`SAME_START_UP_SECONDS`, `STARTUP_TICKS` at 181 a second: a Mech must
     run and be shut down before it can start again). Added after the
     self-tests (*Evidence*): on bet1scn1 each friendly Mech's start-up is
     asked for twice, one to four ticks apart, and counting requests put
     the hot start over the cold at every opening.
   - *Reactor shutdown*: `SHUTDOWN_SOUND` (263, `MECSHTD1`), the power key's
     shutdown, at the Mech. The heat shutdown plays nothing in the original
     and nothing here.

3. **The conversion** (`<lane-scratch>\audio\tools\convert.py`, run
   once; Python with numpy, scipy and soundfile, and ffmpeg 8.1's
   libvorbis): the stereo file read as floats, `(L+R)/2`, resampled to
   44.1 kHz by a polyphase filter (scipy's `resample_poly`, Kaiser window,
   beta 8.6), **the leading silence trimmed** (to 2 ms before the first
   sample within 60 dB of the file's peak: 0 to 40 ms; nothing else cut, the
   tails kept whole), one gain, and encoded as **Ogg Vorbis quality 5**
   (VBR). Quality 5 because it is the brief's upper choice and Vorbis's
   quality scale is perceptual: on these mono files it lands at 42 to
   93 kbit/s (the dark, low cannons least, the bright lasers most), which is
   about what 128 kbit/s stereo spends on each channel; quality 6 would cost
   a fifth more for a library of 1.7 MB. No EQ, no compression, no limiting.

4. **Levels**. Within a pool the samples are matched to each other by
   their loudest 400 ms (EBU R128 momentary loudness), not by integrated
   loudness, because his takes differ mostly in their tails (a 1.2 s shot
   and a 7.2 s burst with the same crack would be told apart by the tail
   alone). Each pool is set against **the original it replaces as the game
   plays it**: the archive's resource decoded as the client's voice reads it
   (8-bit at 11,025 Hz, unity gain; `mercs-tool snds-export`), measured the
   same way. Both then go through the same placement (volume, pan, falloff),
   so matching them at unity matches them in the mix. But a gain only, under
   a true-peak ceiling of -1 dBTP, **cannot reach most originals**: the
   pool's level is the original's or the loudest its peakiest sample allows,
   whichever is lower.

   | Pool | Original | Original M max | Pool M max | Under it by |
   | --- | --- | ---: | ---: | ---: |
   | `ac2` | 622 | -7.6 | -11.6 | 4.0 |
   | `ac5` | 622 | -7.6 | -14.1 | 6.5 |
   | `ac10` | 622 | -7.6 | -12.4 | 4.8 |
   | `ac20` | 622 | -7.6 | -11.8 | 4.2 |
   | `uac5` | 646 | -7.1 | -11.6 | 4.5 |
   | `uac10` | 646 | -7.1 | -10.9 | 3.8 |
   | `uac20` | 646 | -7.1 | -11.5 | 4.4 |
   | `lbx5` | 646 | -7.1 | -11.1 | 4.0 |
   | `lbx10` | 646 | -7.1 | -9.8 | 2.7 |
   | `gauss` | 276 | -9.5 | -9.7 | 0.2 |
   | `large_laser` | 616 | -10.6 | -11.5 | 0.9 |
   | `large_pulse` | 617 | -6.5 | -9.0 | 2.5 |
   | `medium_pulse` | 623 | -7.2 | -9.4 | 2.2 |
   | `ppc` | 584 | -8.8 | -12.5 | 3.7 |
   | `lrm` | 618 | -9.2 | -9.2 | 0.0 |
   | `srm` | 609 | -7.8 | -11.4 | 3.6 |
   | `mech_explosion` | 267 | -8.9 | -13.2 | 4.3 |
   | `reactor_cold_start` | 268 | -9.3 | -12.6 | 3.3 |
   | `reactor_hot_start` | 268 | -9.3 | -12.0 | 2.7 |
   | `reactor_shutdown` | 263 | -13.1 | -15.1 | 2.0 |

   (LUFS, the loudest 400 ms.) So the files hold his dynamics whole and sit
   2 to 6.5 LU under the originals, and the manifest gives each pool a
   playback `gain_db` (0 shipped, up to +12) that lifts it at the voice, over
   full scale if asked; the mixer's bus clamps the sum as it always has, so
   a lifted pool can clip where its peaks pass full scale. In the cockpit
   (where the original halves every placed sound and the player's own shots)
   that is 6 dB away. `MERCS_AUDIO_LIBRARY_GAIN=<dB>` adds to every pool's
   for one run, for setting the level in flight.

5. **The cue** (`mercs_sim::audio::SoundCue`, a field on `SoundRequest`):
   the request's resource cannot say which weapon fired (every Inner Sphere
   autocannon fires 622 and every Clan LB-X and Ultra 646, whatever the
   size) or which 267 is a death, so each request names what it is the
   sound of: `Weapon { catalog }` (the mount's catalog record), `MechDeath`,
   `ReactorStart { actor }`, `ReactorShutdown`, else `Unnamed`. It is set at
   the request sites above and read by nothing in the simulation, as no
   request is (the soak's fingerprint does not see requests). Server-made
   sounds on the wire carry none: in a net game the client's own requests
   and his view of others' shots (`present_shot_sound`) carry it, and what
   the server tells him plays the original's.

6. **Playing** (`crate::audio::SoundHost`, `crate::sound_library`): a
   request whose cue has a pool goes through **the recovered policy exactly
   as before** (the concurrency gate, the sixteen-slot scan and its
   stealing, the host's yield, the falloff), and the slot it wins plays the
   pool's sample whole at 16-bit depth and 44.1 kHz in place of the
   resource's 8-bit stream, at the placement's volume and pan times the
   falloff's gain times the pool's gain. So a remade shot is placed, panned,
   delayed by its travel, faded with distance and stolen as the original's
   is. The slot is freed when the sample has played out.
   - **The choice**: a shuffle bag per pool: every sample once, in a random
     order, before any repeats; a refilled bag never opens with the one the
     last closed on. A pool of one plays its one; a pool of two alternates.
     The library's own random stream (seeded from the clock, or
     `MERCS_AUDIO_LIBRARY_SEED`), nothing the simulation's or the
     presentation's draws share.
   - **A pool's voices** (`max_voices`, 4 shipped, 2 for the death blast as
     the original limits 267): an autocannon fires every 45 ticks (a quarter
     of a second) and a remade shot rings for 2 to 7 s, so one held trigger
     would otherwise hold 8 to 29 of the fight's sixteen voices; the
     original's 1.6 s shot reaches six or seven. A request past the limit
     takes its own pool's oldest voice, whose tail the new shot's crack
     covers, instead of a voice of the fight's.

7. **The option** (Options, Presentation, after *Music*: section *Weapon and
   Mech sounds*, the row *Weapons, Mech deaths and the reactor (Enhanced)*,
   ORIGINAL or REMADE): this machine's setting in `sound.json` (`library`),
   as the music level is, beside the Lightning and Motion rig rows' kind of
   choice. The row lists `original` and every folder of the sounds bundle
   that holds a `library.json`, so a later library is another folder and
   manifest. `MERCS_AUDIO_LIBRARY=original|remade` decides for a run. Under
   Classic's look (`classic_look`) the original's sounds play whatever is
   chosen, and the row says so. **Default: ORIGINAL** until the owner has
   auditioned (`notes\questions.md`).

8. **Credit**: Kh0rnz is named in the library's manifest (`credit`), its
   README, `assets/sounds/README.md`, the Options row's note, the start-up
   log's library line, and here: "provided by Kh0rnz for OpenMercs". The
   game has no credits screen; the packaged build carries the sounds folder
   whole, its README included (`tools/package-client.ps1`).

## For the owner to audition

`<lane-scratch>\audio\audition.html` (plain HTML, no network): every
pool with the original it replaces first (exported 8-bit at 11,025 Hz as the
game plays it), then its samples as the game plays them, each with its file,
its source, its length and its loudness; the three ambiguous files in their
own group at the level of the pool they would join; the left-out files and
why.

## His picks (amended 2026-11-15)

He auditioned the page and flew the library in checklist 23, and chose one
recording a pool: "AC2 (ac-5-8-v2.ogg but a little quicker, slightly
increased pitch and slightly softer), AC5 (ac-5-8-v2.ogg), AC10
(ac-10-1-v4.ogg), AC20 (ac-20-shot-1-v2.ogg), UAC5 (uac5-1-is.ogg), UAC10
(uac10-2-b.ogg), UAC20 (uac20-shot-2-v2.ogg), LBX5 (lbx-5-4.ogg), LBX10
(lbx-10-1.ogg), Gauss (mw-2-gauss-1.ogg), Large Laser (mw-2-ll.ogg), Large
Pulse (mw2-lp.ogg), Medium Pulse (mw2-mpl.ogg), PPC (mw-2-ppc-1.ogg), LRM
(mw-2-lrm-20-2.ogg), SRM (mw-2-srm-1.ogg)", the five death blasts, and the
three reactor recordings as they were. "For the various weapon sounds,
perhaps add a slight +/- randomness to the sound pitch of a couple percent."
"Several of the audio samples have a long silence in them currently, we can
remove the silent tails." Four voices a pool stay ("probably plenty with the
tails shortened").

- **One recording a pool**, 23 in all (44 before). The 21 no pool takes are
  gone from the folder; his WAVs keep them. Each pool is still set against
  the original it replaces under the -1 dBTP ceiling. A pool of one is no
  longer held down by a quieter sibling, so a few sit nearer their
  original: the AC 5 at -13.3 LUFS momentary (-14.1 before), the AC 10 at
  -10.6 (-12.4), the AC 20 at -11.1 (-11.8).
- **The tails.** Each recording is cut 50 ms after its last 10 ms window
  above -60 dB of its own peak, with a 30 ms raised-cosine fade. Measured on
  his WAVs first: the AC 5, UAC 5 and LBX 5 fall below -60 dB by 1.6 s of
  about 3 s; the large and pulse lasers by 1.7 to 1.9 s of 3.2; the cold
  start by 11.7 s of 13.5. As cut: the AC 5 (and AC 2) 2.97 to 1.59 s, UAC 5
  2.95 to 1.64, UAC 10 4.15 to 2.58, LBX 5 2.93 to 1.59, the large laser 3.20
  to 1.96, the large pulse 3.20 to 1.79, the LRM 3.25 to 2.68, the cold start
  13.50 to 11.73, the hot start 5.13 to 4.48. A faint echo above -60 dB
  stays: the AC 10 (6.55 s), the Gauss (6.92 s) and the SRM's last second are
  sound, not silence. Two of the death blasts and the shutdown end above
  -60 dB and are as they were.
- **The AC 2** is the AC 5's recording at a playback `rate` of 1.06 (6%
  quicker and a semitone higher, together, as a faster tape) and a pool
  `gain_db` of -2.
- **The variety**: every pool a weapon takes has a `pitch_spread` of 0.02,
  each play's rate drawn evenly within 2% either way of the pool's from the
  library's own stream; the events have none, so a death blast and the
  reactor play as recorded. The voice runs at the sample's rate times the
  play's (`crate::audio`), and the mixer steps any rate.
- **Enhanced's default** is `remade` (`sound_library::DEFAULT_LIBRARY`): a
  `sound.json` that names no library plays it, one that names `original`
  keeps the original's, and `MERCS_AUDIO_LIBRARY=original` flies the
  original's for a run, his control.
- The conversion: `<lane-scratch>\fixes-25\sounds\convert2.py` (the
  audio lane's `convert.py` with his pools and the tail), its measurements in
  `work\catalogue2.json`; the tails measured by `tails.py` beside it.

## A start-up plays once (amended 2026-11-15)

The lane found the simulation asking for each friendly Mech's start-up
twice, one to four ticks apart from one place (*Evidence*), and kept the
library from playing the hot start over the cold, but both requests still
played: the original's `MECTURX2` twice in every build, and the library's
cold start twice. The owner, asked whether a later lane should first check
what the original game does: "Lets just fix it and have it play once rather
than twice, consider it a bug-fix. No recovery required."

So the sound host (`SoundHost::repeated_start_up`, `crate::audio`) plays a
Mech's start-up once: a start-up asked for again by the same actor within
`SAME_START_UP_SECONDS` (the start-up's own six seconds) of the first is
not requested of the pool, through either entry, and is counted in the
flight's closing audio line. A restart comes later than that and plays. A
new flight forgets them. It applies to **both presets**, as a fix, since
the doubled sound is no part of either look. The simulation's requests are
unchanged, so the replays and anything else the simulation carries do not
move. `MERCS_AUDIO_STARTUP_TWICE=on` plays the repeat as before, his
control.

Why the simulation asks twice is not looked into, on his word. The likely
place is the wake of a dormant AI actor (`mission_runtime.rs`, the rule
change's exit sets the lifecycle `OFF` and the entry `OR`s it), which can
take a lancemate from `OFF` to `STARTING` twice. Changing it would move the
simulation. An opposing Mech's start-up (`NONPSTRT`, no cue) is not covered;
at a mission's start it is silent anyway.

## The owner's selections (amended 2026-12-10)

Kh0rnz sent a second delivery (284 WAVs, 2026-12-09; the census and mono
staging are lane sfxsort's,
`<imports-share>\audio\kh0rnz-staging-2026-12-09\staging.md`).
The owner answered its decisions and listed his selections at its end
(2026-12-10). His rules: no file marked LQ goes in; everything is one
channel of Ogg Vorbis; "Shorten the files, they run much longer than they
need to and can be truncated once they go quiet after the shot"; D6, repeat
this ADR's pass: "Yes."; D7, the Ultra and LB-X autocannons: "Borrow the AC
pools."; D10, the Gauss: "Both as alternatives."; D13, the Streaks take the
SRMs': "Yes." His selections for the weapons wired here:

- "AC/2 shots: AC 2 HQ 1.wav, AC 2 HQ 2.wav, AC 2 HQ 3.wav" (and the same
  three `HQ` takes for the AC/5, AC/10 and AC/20);
- "Gauss Rifle: Gauss 1 HQ.wav, Gauss 2 HQ.wav";
- "LRMs: My D12 LRM sizes rule applies to all 6 samples, the MW 2 LRM
  20-1.wav, MW 2 LRM 20-2.wav, MW 2 LRM 20-3.wav files can apply to LRM20 and
  LRM15 (clan and regular) and the MW 2 LRM 5- 1.wav, MW 2 LRM 5- 2.wav, MW 2
  LRM 5- 3.wav files can be used for LRM5 and LRM10 (clan and regular).";
- "SRMs: SRM2 gets MW 2 SRM-2 HQ.wav, SRM4 gets MW 2 SRM-4 HQ.wav, SRM6 gets
  MW 2 SRM-6 HQ.wav.";
- "Arrow IV: Arrow IV HQ 1.wav, Arrow IV HQ 2.wav, Arrow IV HQ 3.wav (all
  three for ArrowIV and cArrowIV)";
- the lasers: "I think we'll keep the game's original archive laser sounds
  for now. Not entirely happy with the new ones yet."

The machine guns, the jump jets, the fire loops, the reactor, the landings,
the explosions, the vehicles and buildings are wired separately; the
footsteps are set aside ("We'll set Kh0rnz samples aside for the moment on
these ones").

**The pools** (`library.json`): one pool a size, his takes as alternates in
the shuffle bag, each pool's `rate` 1.0, `pitch_spread` 0.02 and four
voices as before. The AC 2's sped-up AC 5 (`rate` 1.06, -2 dB) goes: the
AC 2 has its own takes. The `uac*`, `lbx*`, `lrm` and `srm` pools go: the
Ultra and LB-X records take the AC pool of their size (a Clan LB 2-X, LB 20-X
and Ultra AC/2 as before), the LRMs two pools by size, the SRMs and Streaks
three. The infantry's SRMs (`InfSRM`, `InfSSRM` and their Clan pair) are in
no selection and keep the archive's.

| Weapon records | Pool | File (source) | Length before → after | Gain |
| --- | --- | --- | ---: | ---: |
| `AC2`; `cuAC2`, `cLBAC2` | `ac2` | `ac-2-hq-1.ogg` (`AC 2 HQ 1.wav`) | 5.08 → 1.46 s | -0.4 dB |
|  |  | `ac-2-hq-2.ogg` (`AC 2 HQ 2.wav`) | 5.14 → 1.47 s | -1.1 dB |
|  |  | `ac-2-hq-3.ogg` (`AC 2 HQ 3.wav`) | 5.19 → 1.50 s | -0.9 dB |
| `AC5`; `uAC5`, `cuAC5`, `cLBAC5` | `ac5` | `ac-5-hq-1.ogg` (`AC 5 HQ 1.wav`) | 3.67 → 1.89 s | -1.5 dB |
|  |  | `ac-5-hq-2.ogg` (`AC 5 HQ 2.wav`) | 3.67 → 1.89 s | -1.5 dB |
|  |  | `ac-5-hq-3.ogg` (`AC 5 HQ 3.wav`) | 3.67 → 1.89 s | -1.6 dB |
| `AC10`; `cuAC10`, `LBAC10`, `cLBAC10` | `ac10` | `ac10-hq-1.ogg` (`AC10 HQ 1.wav`) | 4.18 → 2.51 s | -1.6 dB |
|  |  | `ac10-hq-2.ogg` (`AC10 HQ 2.wav`) | 4.19 → 2.51 s | -1.6 dB |
|  |  | `ac10-hq-3.ogg` (`AC10 HQ 3.wav`) | 4.14 → 2.54 s | -1.8 dB |
| `AC20`; `cuAC20`, `cLBAC20` | `ac20` | `ac20-hq-1.ogg` (`AC20 HQ 1.wav`) | 7.16 → 5.35 s | -2.2 dB |
|  |  | `ac20-hq-2.ogg` (`AC20 HQ 2.wav`) | 7.42 → 5.93 s | -2.1 dB |
|  |  | `ac20-hq-3.ogg` (`AC20 HQ 3.wav`) | 7.42 → 5.93 s | -1.9 dB |
| `GAUSS`, `cGAUSS` | `gauss` | `gauss-1-hq.ogg` (`Gauss 1 HQ.wav`) | 7.73 → 3.01 s | -2.1 dB |
|  |  | `gauss-2-hq.ogg` (`Gauss 2 HQ .wav`) | 7.73 → 2.67 s | -2.1 dB |
| `LRM5`, `LRM10`, `cLRM5`, `cLRM10` | `lrm5` | `mw-2-lrm-5-1.ogg` (`MW 2 LRM 5- 1.wav`) | 3.02 → 2.16 s | -2.4 dB |
|  |  | `mw-2-lrm-5-2.ogg` (`MW 2 LRM 5- 2.wav`) | 3.02 → 2.16 s | -2.1 dB |
|  |  | `mw-2-lrm-5-3.ogg` (`MW 2 LRM 5- 3.wav`) | 3.02 → 2.18 s | -2.6 dB |
| `LRM15`, `LRM20`, `cLRM15`, `cLRM20` | `lrm20` | `mw-2-lrm-20-1.ogg` (`MW 2 LRM 20-1.wav`) | 3.25 → 2.50 s | -2.6 dB |
|  |  | `mw-2-lrm-20-2-recut.ogg` (`MW 2 LRM 20- 2.wav`) | 3.25 → 2.46 s | -2.4 dB |
|  |  | `mw-2-lrm-20-3.ogg` (`MW 2 LRM 20- 3.wav`) | 3.25 → 2.46 s | -2.0 dB |
| `SRM2`, `cSRM2`; `SSRM2`, `cSSRM2` | `srm2` | `mw-2-srm-2-hq.ogg` (`MW 2 SRM-2 HQ.wav`) | 3.91 → 1.64 s | +0.9 dB |
| `SRM4`, `cSRM4`; `cSSRM4` | `srm4` | `mw-2-srm-4-hq.ogg` (`MW 2 SRM-4 HQ.wav`) | 3.91 → 2.62 s | +0.9 dB |
| `SRM6`, `cSRM6`; `cSSRM6` | `srm6` | `mw-2-srm-6-hq.ogg` (`MW 2 SRM-6 HQ.wav`) | 3.91 → 2.73 s | +0.9 dB |
| `ArrowIV`, `cArrowIV` | `arrow_iv` | `arrow-iv-hq-1.ogg` (`Arrow IV HQ 1.wav`) | 3.91 → 3.20 s | -2.3 dB |
|  |  | `arrow-iv-hq-2.ogg` (`Arrow IV HQ 2.wav`) | 3.91 → 3.09 s | -2.2 dB |
|  |  | `arrow-iv-hq-3.ogg` (`Arrow IV HQ 3.wav`) | 3.91 → 3.17 s | -2.6 dB |

*Before* is the source's length at 44.1 kHz, *after* the shipped Ogg's;
*gain* is the conversion's, a gain only. The sources are his WAVs under
`openMercs SFX/weapons/ballistic/` and `.../missile/`, read only; the
staged mono Oggs beside `staging.md` are the raw conversions of the same
files (no trim, no gain), not these. `MW 2 LRM 20- 2.wav` is the flown
library's `mw-2-lrm-20-2.ogg` cut by the older rule; its new cut is named
`mw-2-lrm-20-2-recut.ogg` so the flown manifest still finds its own.

**The tail** (his "truncated once they go quiet after the shot"): the
shot's end is the last 10 ms window whose RMS is above **-45 dB of the
file's own peak**; the file **holds 200 ms past it**, faded over those
200 ms by a raised cosine, and ends there. Measured before choosing
(`tails.out`): at -60 dB, this ADR's earlier rule, the Gauss keeps 6.8 s of
7.7 and the SRM-2 3.4 s of 3.9, an echo 50 to 60 dB down; at -40 dB the
AC 20 is still 4.4 to 4.7 s and the Gauss 2.3 to 2.6 s. The AC 20 rings
longest by far: above -45 dB until 5.2 to 5.7 s. The lead is trimmed as
before (2 ms before the first sample within 60 dB of the peak: 0 ms on all
26). The 26 files hold 70.9 s of sound in all, from 118.6 s.

**Levels**, as section 4: each pool against the archive original its
records play in the Inner Sphere's catalog (622 for every autocannon, 276,
618 for both LRM pools, the SRMs by size 595, 608, 609, and 281 for the
Arrow IV, both sides'; exported again with `mercs-tool snds-export`, the
seven the audio lane had are byte for byte its exports), at the original's
loudest 400 ms or as near as the pool's peakiest take allows under
-1 dBTP:

| Pool | Original | Original M max | Pool M max | Under it by |
| --- | --- | ---: | ---: | ---: |
| `ac2` | 622 | -7.6 | -13.5 | 5.9 |
| `ac5` | 622 | -7.6 | -11.9 | 4.3 |
| `ac10` | 622 | -7.6 | -9.8 | 2.2 |
| `ac20` | 622 | -7.6 | -9.9 | 2.3 |
| `gauss` | 276 | -9.5 | -9.5 | 0.0 |
| `lrm5` | 618 | -9.2 | -9.2 | 0.0 |
| `lrm20` | 618 | -9.2 | -9.2 | 0.0 |
| `srm2` | 595 | -9.8 | -11.2 | 1.4 |
| `srm4` | 608 | -10.1 | -10.5 | 0.4 |
| `srm6` | 609 | -7.8 | -9.9 | 2.1 |
| `arrow_iv` | 281 | -12.3 | -12.3 | 0.0 |

The ceiling holds on the float signal before encoding; Vorbis overshoots
it on decoding, as it did for the first library: the decoded files' true
peaks are -2.1 to -0.1 dBTP (the SRM-4 and SRM-6 -0.1, the AC 5's -0.2 and
-0.6). The pools' `gain_db` stay 0.

**What keeps its sound.** The lasers: the large laser (`LLAS`, `erLLAS`,
`cerLLAS`), the large pulse (`LPLAS`, `cLPLAS`) and the medium pulse
(`MPLAS`, `cMPLAS`) **play Kh0rnz's checklist 23 recordings under Enhanced
today, not the archive's**, and are left so (his "keep the game's original
archive laser sounds" read as: take none of the new laser files); the
medium, small and small pulse lasers play the archive's. The PPC keeps its
library recording (only LQ files came for it). The archive's play, as
before: `MGun`, `cMGun`, `FLAMER`, `cFLAMER`, `MLAS`, `SLAS`, `SPLAS`,
`cerMLAS`, `cerSLAS`, `cSPLAS`, `NARC`, `cNARC`, `AMS`, `cAMS`, `cNUKE`,
`cTorpedo`, `InfSRM`, `cInfSRM`, `InfSSRM`, `cInfSSRM`. The death blasts and
the reactor are as they were. Classic plays the archive's throughout.

**The flown library is a lever**: the manifest as flown up to
`wr11-1-2bfa78f4` is kept byte for byte as `library-checklist-23.json`, with
the eleven files only it names (`ac-5-8-v2`, `ac-10-1-v4`,
`ac-20-shot-1-v2`, `uac5-1-is`, `uac10-2-b`, `uac20-shot-2-v2`, `lbx-5-4`,
`lbx-10-1`, `mw-2-gauss-1`, `mw-2-lrm-20-2`, `mw-2-srm-1`; unchanged, so
they add nothing to the repository).
`MERCS_AUDIO_LIBRARY_MANIFEST=library-checklist-23.json` plays it for a run
(`sound_library::MANIFEST_LEVER`, a file name in the library's folder and
nothing else); the start-up log's library line names the manifest when it is
not `library.json`.

**Size**: the 26 new files are 738,162 bytes (721 KB); the folder holds 50
Oggs (the 49 the two manifests name, and the menu's fire loop).

The conversion: `<lane-scratch>\world-remake-12\sfxwire\scripts\`
(`convert3.py` with `selections.py`, the audio lane's `convert.py` and
`probe.py` copied beside them; `manifest3.py` composes the manifest),
its measurements in `work\catalogue3.json`.

**Checked** (at `8eaafde09`; nobody listened: the checks are headless).
Self-tests on bet1scn1, 50 s, chain-firing every weapon of the Mech
(`MERCS_SELFTEST_CHAIN`), seed 24, the library's trace on, both controller
levers off (`selftest.sh` and `analyze.out` in the lane's scratch, logs in
`selftest\`). Each run's library line: 19 pools, 38 samples, 46 weapon
records. The trace names every new pool's files:

| Mech (`--mech`) | Pools played (plays by file) |
| --- | --- |
| Atlas `atl00std` | `ac20` 2/3/3, `lrm20` 1/1/1, `srm6` 4 (its medium lasers the archive's) |
| Orion `ori00std` | `ac10` 4/3/4, `lrm20` 1/1/1, `srm4` 5 |
| Mauler `mau00std` | `ac2` 30/30/30, `lrm20` 3/2/3, `large_laser` 46 |
| Cauldron-Born `cau00std` | `ac5` 11/11/12 (its LB 5-X, 646), `gauss` 6/6 (629), `lrm5` 2/1/1 (its LRM 10, 634), `srm2` 8 (644) |
| Warhawk A `whk01std` | `ac10` 2/3/2 (its LB 10-X), `lrm20` 1/0/1 (its LRM 15), `srm6` 4 (its Streak 6), `large_laser` 32, `medium_pulse` 32 |
| Naga `nga00std` | `arrow_iv` 2/2/2 (281) |

The flown lever against the flown build (`wr11-1-2bfa78f4`, the same
self-test with `MERCS_AUDIO_LIBRARY=remade`) on the Atlas and the
Cauldron-Born: the library's trace lines are identical (18 and 60 lines),
and every audio, step and fingerprint line is the same as a set but for the
build tree's path. Classic (the 51 levers the launcher's Classic dry run
sets over its Enhanced one) on the Atlas, the Cauldron-Born and the Naga:
`sound library original: Classic plays the original's`, no library play;
the Atlas's against the flown build's Classic run, every audio line the
same as a set but the path. Under Classic the Atlas fired only its AC/20
(622) in the 50 s, as the flown build's did. Replays and the soak
(`fleet-checks2.sh ... sp`): 11 of 11, fingerprint `0x59a0704d2ca632d2`
unchanged. The client's suite: 1,701 passed, 0 failed, 220 ignored.

## The gait changes and the landings (amended 2026-12-11)

His words (staging.md, 2026-12-10): D20, `accelerate to walk/run` and `Mech
stop` against the gait-change sounds: "Yes."; D21, the four `impact land`
and the four `impact land cockpit` for the hard and the soft landing (the
archive's 250 and 251), the cockpit set when the view is the cockpit:
"Yes."; and in his selections, "The mech accelerate to run, to walk and mech
stop sounds can be used." and "The mech gait, jump and landing impact sounds
should probably remain stereo files as they will be heard non-directionally
from the cockpit, same goes for the new reactor startup sound."

**What plays** (Enhanced's library; Classic plays the archive's):

| The archive's sound | When | Plays |
| --- | --- | --- |
| 339 `STOP2WLK` | his own Mech from a stand to a walk (or a run) | `gait_walk`: `Mech acclerate to walk`, stereo, unplaced |
| 348 `WALK2RUN` | his own walk reaching a run | `gait_run`: `Mech acclerate to run`, stereo, unplaced |
| 352 `WLK2STOP` | his own walk asked to stop (or to reverse) | `gait_stop`: `Mech stop`, stereo, unplaced |
| 294 `RUN2WLK`, 293, 338 (the reverse's) | his run slowing, his reverse | the archive's: no file of his |
| 250 `MECMTNHD`, 251 `MECMTNSF` | his own landing, the cockpit view | `land_hard_cockpit`, `land_soft_cockpit`: the four `impact land cockpit` takes as alternates, stereo, unplaced |
| 250, 251 | his own landing in another view; another Mech's landing | `land_hard`, `land_soft`: the four `impact land` takes as alternates, mono at the landing's place (its placement, falloff and voice as the archive's) |

- **Whose and which view.** The gait-change sounds are the player's alone in
  the original (the helper `0x10028C64`, `GAIT_TRANSITION_SOUNDS`): no other
  Mech makes one, here or there, so another Mech's gait change stays
  silent. The landing's sound is every Mech's, made by the simulation at the
  Mech's place (`request_body_sounds`' landing arm). The host takes a
  request within a metre of the listener (`OWN_REACH_UNITS`, the networked
  client's own `HIS_REACH`) as his own Mech's, and the view from
  `Pilot::cockpit_view` (what `V` sets, and what the requests' halving
  already reads). No new cue rides the simulation's requests: the library
  picks these by the resource (`Library::body_event`).
- **Hard against soft** is the archive's own choice, unchanged: 250 when
  the vertical speed at the impact is under `LANDING_HARD_SPEED` (-16.15
  units a tick, the landing-damage threshold), 251 otherwise, nothing under
  `LANDING_SOUND_SPEED`. The four takes of a set are alternates in the
  shuffle bag for both; the soft pool plays them 1.5 dB under the hard, the
  difference of 251's loudest 400 ms under 250's (the hard pool cannot reach
  250's own level under the ceiling, so the soft keeps the originals'
  difference below it rather than meeting 251's).
- **A stereo one-shot** plays on a held voice (ADR 0275), once, both
  channels, at the request's own volume times the pool's gain, centred: the
  jets' tail's path. It takes none of the archive's 24 slots.
- **The levels** (this ADR's pass, the weapons' tail cut, -1 dBTP): `gait_run`
  -12.9 LUFS against 348's -12.6, `gait_stop` -16.8 against 352's -16.8;
  `gait_walk` reaches -14.3 against 339's -9.1 (5 LU under: the take's peak
  holds it); the landings' cockpit four -10.5 and outside four -11.2 against
  250's -8.8 (soft -1.5 dB). `MERCS_AUDIO_LIBRARY_GAIN` lifts the library
  in flight.
- **The lever**: `MERCS_AUDIO_LIBRARY_MANIFEST=library-checklist-23.json`
  (the flown manifest) names none of these events, so every gait change and
  landing is the archive's again. `MERCS_AUDIO_LOOPS=off` is the loops' own
  and leaves these as they are.
- **Not here**: the reactor's new start-up (his D22 "Yes." does not say
  which of the cold start, the hot start or a new alternate of the cold
  start it is); the footsteps (set aside); the jump jets (ADR 0275).

**Size**: 11 Oggs, 274,639 bytes (the three gait files and the four cockpit
takes stereo, the four outside takes mono). The conversion is
`<lane-scratch>\world-remake-12\sfxcockpit\scripts\cockpit.py` (with
`manifest.py`), its figures in `work\cockpit.json`.

**Checked** (at `51ff62e2a`; nobody listened: the checks are headless).
Self-tests on bet1scn1 in the Executioner (`exe00std`), seed 24, the
library's trace and `MERCS_GAIT_TRACE` on, both controller levers off
(`selftest.sh`, `analyze.out` and the logs in
`<lane-scratch>\world-remake-12\sfxcockpit\`). Two self-test levers
came with it: `MERCS_SELFTEST_JUMP` takes several windows apart by `;`, and
`MERCS_SELFTEST_CHASE=<from>,<to>` sets the chase view's sound flag. The
trace's lines, from the runs:

- walk, run, walk, stop in the cockpit view: `gait_run once
  mech-acclerate-to-run.ogg for 348 ... 2 channels, unplaced, level 0.500
  (volume 50 ...)`, and `gait_stop` the same for 352; in the chase view the
  same two at volume 100 (the view's halving is the archive's own). 294 was
  the archive's both times.
- the jets burned 0.4 s: no landing sound (the impact under
  `LANDING_SOUND_SPEED`, as the archive's); 1.5 s and 4 s: `land_soft_cockpit
  once mech-impact-land-cockpit-3.ogg for 251 ... 2 channels, unplaced` in the
  cockpit view, `land_soft placed mech-impact-land-1.ogg for 251 ... 1
  channel, pan 25, volume 100` in the chase view; burned to the fuel's end
  (9.93 s): `land_hard_cockpit once ... for 250 ... 2 channels, unplaced` in
  the cockpit view, `land_hard placed mech-impact-land-3.ogg for 250 ... 1
  channel` in the chase view. The four takes drew in the bag's order.
- **339 (`STOP2WLK`) was asked for in no run**, this build's, the flown
  build's or Classic's: the gait trace goes from `current -1 requested -1`
  to `current 0 requested 0` in one update (tick 368), as
  `ChassisAnimation`'s `advance` sets the request and revives the stopped
  cycle at walk in the same call, so the gait helper never sees a stand
  asking for a walk. So `gait_walk` is wired (the library test resolves it)
  and is not heard today: a recovery question for the gait helper's order,
  both presets, not this amendment's.
- the flown manifest on this build against the flown build `wr11-1-2bfa78f4`
  (walk, run, walk, stop, one 4 s jump): the library's trace lines identical
  (2), and the audio lines the same as a set but the library's start-up line
  (the manifest's name). Classic on this build against the flown build's
  Classic: every audio line the same (11), no library line, and 348, 352,
  294 and 251 the archive's in both.
- replays and the soak (`fleet-checks2.sh ... sp`): 11 of 11, fingerprint
  `0x59a0704d2ca632d2` unchanged.

Not run: another Mech's landing (no AI Mech jumps on bet1scn1; the library
test resolves it to `land_hard` and `land_soft`), and a reverse (293, 338).

## After checklist 10 (amended 2026-12-12)

His words (the uplift's checklist 10, flown on `wr12-1-f1420375`, and the
report he saved from the selection page): 7.1, "we'll remove the new
accelerate to run, accelerate to walk and mech stop sounds though, they're
just not quite what I was going for"; 7.3, "The gait change sounds can
change back to the game's originals, I prefer them. The landing sounds are
fine though didn't seem to trigger all that consistently upon landings,
even from very high drops."; E2, "The pulse lasers can stay as they
currently are."; E14, "Decided that I prefer the originals, we'll revert
these for now."; the report: `mech/jump-jets-end.ogg` IN ("Plays when jump
jets stop firing."), the three gait files OUT, `stereo-move`,
`stereo-land` and `stereo-reactor` "keep it stereo (use the stereo WAV,
not the mono Ogg)", D22 "the cold start (a new first start-up)", and in
`laser_beam` `mw2-lp`, `mw2-mpl` and `mw2-spl` IN, `mw-2-sl`, `mw2-ll`
and `mw2-ml-3` OUT, every bolt OUT.

**What changes** (`library.json`; Classic plays the archive's throughout):

- **The gait changes are the archive's** (339, 348, 352): the three gait
  pools and events leave the manifest.
- **The lasers**, compared by their audio (`compare_lasers.py`, each folded
  to one channel at 44.1 kHz, the best normalised cross-correlation over
  the first 2 s): the large pulse's `mw2-lp.ogg` is his `MW2 LP.wav`
  (0.992) and the medium pulse's `mw2-mpl.ogg` his `MW2 MPL.wav` (0.995),
  so they stay; the large laser's `mw-2-ll.ogg` is checklist 23's `MW 2
  LL.wav`, **not** the staged `MW2 LL.wav` (0.179 against it; envelope
  0.77), which he left OUT. The large laser (`LLAS`, `erLLAS`, `cerLLAS`)
  plays the archive's again. The small pulse (`SPLAS`, `cSPLAS`) takes
  `mw2-spl.ogg` (`MW2 SPL.wav`, pool `small_pulse`): folded to one channel,
  cut 200 ms after its last 10 ms above -45 dB of its peak (1.85 to 1.08 s),
  levelled against the medium pulse's original 623 (-7.2 LUFS momentary
  maximum; the take reaches -11.5 under the ceiling; SPLAS's own original
  was not read). After it: the large pulse and the medium pulse play his,
  the small pulse his `MW2 SPL`; the large, medium and small lasers (and
  their ER and Clan records) the archive's.
- **The jets' end** was already `Jump jets end.wav` as the jets' tail
  (ADR 0275): stereo, unplaced, 1.94 s, from the stereo WAV (two channels,
  the WAV's whole length), played as the jets stop. Unchanged.
- **The cold start** (D22): `MW 2 reactor start up  new.wav`, cut 6.82 to
  6.00 s and set at -10.6 LUFS against 268's -9.3 (-1.1 dB, the ceiling
  holds it): `mw-2-reactor-start-up-new.ogg`, **stereo** and unplaced, for
  the player's own Mech's first start-up (a new event,
  `reactor_cold_start_own`, chosen where the request is within a metre of
  him, `Hearing::own`); its fold to one channel,
  `mw-2-reactor-start-up-new-mono.ogg`, for another Mech's, at its place.
  The hot start and the shutdown are as before.
- **The landings and the jets are from the stereo WAVs**: the four cockpit
  takes and both jets' files are two channels, their WAVs' own (not the
  staged mono Oggs); the four outside takes are one channel by design (heard
  from a place).
- **Every landing heard** (7.3), below.
- **The flown library is a lever**: the manifest as flown on checklist 10
  is kept byte for byte as `library-checklist-10.json`;
  `MERCS_AUDIO_LIBRARY_MANIFEST=library-checklist-10.json` plays it (the
  checklist 23 manifest still loads).

**The landings that did not sound.** His four flights in the Executioner
(`<flight-runs>\fleet-e-bet1scn1-20261211-212042`, `-212206`,
`-212416`, `-212642`) replayed headless on the flight build with the
library's trace (`--replay-check`, every checkpoint matched): eight
landings in the run logs (`the player lands at`), seven in `-212416` and
one in `-212642`, none in the other two. **Five asked for a sound and the
library played all five** (four `land_soft_cockpit`, impacts -7.84,
-10.01, -9.12 and -6.59 units a tick; one hard, -18.80). **Three asked for
nothing**: the simulation's landing arm asks for 250 or 251 only on an
impact faster than `LANDING_SOUND_SPEED`, -5.38 units a tick (`0x1003969B`,
the recovery's reading; about 9.7 m/s, a free fall of about five metres
under bet1's gravity, the ground-follow band catching the last metre).
No request was missing from the library's lookup, its one-metre test or a
stolen voice in those replays. The original asks for no sound on those
landings either, so a sound on them is **an Enhanced departure in the
library's layer**: the client (`audio_landings`) watches every Mech's
touch-down (unsupported the step before, supported now, not a wreck), takes
its impact as the vertical speed the step before left it, and where the
manifest's `landing_floor` is passed and the simulation asked for nothing
within a metre of it, asks for 251 at the Mech's place as the simulation's
request is made, so the library plays the soft set by whose it is and the
view. Nothing of the simulation reads it. Classic has no library; the flown
manifests have no floor.

**The set-off sound, recovered** (both presets; the orchestrator's step 7,
on the read `read339.md` of the original): the original asks for
`STOP2WLK` (339) once, for the player's own Mech, in the update the
throttle opens from a settled stand, its control update running the gait
helper `0x10028C64` before the sequencer revives the walk cycle. Here
`ChassisAnimation::advance` wrote the request and revived the cycle in one
call before the helper ran, so the helper saw a walk asked of a walk (ADR
section above: 339 was asked for in no run). The client now hands the
helper the gait the cycle had reached before the update
(`gait_set_off`); every other gait change sounds one update (5.5 ms)
later, the original's order. **He has never heard 339 in this engine**: a
2.07 s sound on setting off from a full stop. `MERCS_AUDIO_SET_OFF=silent`
gives the flown silence back, in both presets.

**The levers**, for the library as flown on checklist 10:
`MERCS_AUDIO_LIBRARY_MANIFEST=library-checklist-10.json` with
`MERCS_AUDIO_SET_OFF=silent`. `MERCS_AUDIO_LOOPS=off` keeps its meaning.

**Size**: three Oggs, 182,792 bytes (`mw2-spl.ogg` 15,093, one channel;
`mw-2-reactor-start-up-new.ogg` 104,309, two; its fold 63,390, one). The
conversion is `<lane-scratch>\world-remake-13\sfxa\scripts\sfxa.py`
(with last night's `convert.py`, `probe.py` and `cockpit.py` beside it),
the manifest `manifest.py` there, the figures in `work\sfxa.json`.

**Checked** (at `85c0bc3b1`; nobody listened: the checks are headless; both
controller levers off on every run; logs under
`<lane-scratch>\world-remake-13\sfxa\`):

- **His flights replayed** on this build (`replay\b1-212416`, `-212642`,
  every checkpoint matched): the trace's `audio landing` lines give the
  eight touch-downs' impacts: the five the simulation asked for (-7.81,
  -9.98, -9.09, -6.56, -18.77) played as before; at tick 8286 (a drop of
  about 4.5 m, -4.12) the floor added 251 and `land_soft_cockpit` played;
  at ticks 9328 and 9628 the Mech touched the ground **with its jets
  burning**, rising (+0.01, +0.02): under the floor, silent. The floor is
  -2.00 units a tick, a free fall of about 0.7 m past the ground-follow
  band's metre at the compiled gravity (bet1's multiplier not read).
- **The flown levers against the flight build** (`compare1.out`): his
  flight `-212416` replayed, the library's trace the same, 74 lines, and
  the run log's landings and jolts (11 lines); the set-off self-tests
  below, Enhanced and Classic, the library's trace, the gait trace (73
  lines) and the census the same.
- **The set-off** (`selftest\b1-*`, bet1scn1, the Executioner: a stand,
  a walk from 2 s, a stop at 8 s, a run from 14 s, a stop at 20 s): 339
  asked for and opened at 2.02 s and at 14.00 s, twice in all, in Enhanced
  and in Classic, not again while walking or running; 348 once, 352
  twice, 294 once, the archive's (no gait line of the library). The flight
  build and this build under `MERCS_AUDIO_SET_OFF=silent`: no 339.
- The library's tests (7, with the set-off's) and the client's suite: 1,705
  passed, 0 failed, 220 ignored. Clippy over all targets clean. Replays and
  the soak (`fleet-checks2.sh wr13-sfxa sp`): 11 of 11, fingerprint
  `0x59a0704d2ca632d2` unchanged.
- **The format test** knows the stereo files by their pools' `stereo` in
  any of the three manifests: a file of a stereo pool must be two
  channels, every other file one.

Not run: a reverse (the self-test's negative throttle walks forward, so
the read's inferred stand-to-reverse, 352 then 338 an update later than
before, and reverse-to-walk's 339 are not measured); another Mech's
landing or cold start in flight (the library's test resolves them: the
mono fold at its place).

## The explosions (amended 2026-12-12)

His words (`selection-report.txt`, 2026-12-11 22:37): D2 "Replace the
library's five mech explosions with the ten Mech explosion HQ, for
Enhanced"; D4 "When a mech's arm is blown off, a selection from this pool
should play from the destroyed arm's location" and "When a leg is blown off
a mech, one of the samples from this pool is played at the destroyed leg's
location"; D16 "one pool of twelve for all of them"; D17 "one pool for all
vehicles", "Any vehicle exploding (after that vehicle's death)", "To be
played at the position of a dropship at the time of it's destruction", and
the eleven `close` files OUT ("we already have enough"); D18 "The distances
for the nuke's close, mid and dist sets are left to us; the shockwave is a
second sound a moment later"; D19 "The bank files: the IS bank building
mission (the 3rd floor) and smaller buildings with glass windows; the other
destroy files: larger buildings"; D24 SRM "goes (the new files replace
it)". D3 (one death pool or by weight) is unanswered: **one pool of ten for
every Mech** is the orchestrator's reading (the page's default).

**The files** (`<lane-scratch>\world-remake-13\sfxb\scripts\convert4.py`,
last night's trim rule and this ADR's pass; figures in
`work\catalogue4.json`, `convert4.out`): 80 mono Oggs, 4.4 MB.

| Pool (event) | Files | Set against | Original M max | Pool M max |
| --- | ---: | --- | ---: | ---: |
| `mech_explosion` (`mech_death`) | 10 | 267 | -8.9 | -10.9 |
| `vehicle_explosion` (`vehicle_death`) | 10 | 267 | -8.9 | -9.7 |
| `dropship_explosion` (`dropship_death`) | 4 | 267 | -8.9 | -11.6 |
| `mech_arm` (`mech_arm_lost`) | 10 | 205 | -7.9 | -11.2 |
| `mech_leg` (`mech_leg_lost`) | 10 | 205 | -7.9 | -13.9 |
| `ground_explosion` (`ground_blast`) | 12 | 227 | -8.9 | -10.6 |
| `building_bank` (`structure_bank`) | 4 | 267 | -8.9 | -10.7 |
| `building_destroy` (`structure_large`) | 7 | 267 | -8.9 | -11.0 |
| `nuke_close`, `_mid`, `_dist`, `_shockwave` | 4, 3, 3, 3 | 226 | -6.7 | -11.2 (close) |

205 is the thrown part's explosion (effect 7), the nearest the archive has
to a limb; 267 and 227 are the same samples. The nuke's thirteen take one
gain (0.0 dB: the ceiling holds the loudest close take), so his balance
between the distances stays (mid about 1.5 LU under close, dist about 3,
the shockwave about 2.5). The cuts: the death blasts keep 2.1 to 3.3 s
whole; the limbs lose about 0.9 s; the bank takes 8.4 to 10.5 s down to 4.7
to 5.4; the nuke's 20.6 s to 17.6 to 18.1.

**The events** (each a cue on the simulation's request, `SoundCue`,
read by nothing in the simulation, as no request is):

- *A Mech's, a vehicle's, a DropShip's death blast*: the one request
  `light_death` already made (267, effect 13), now naming whose:
  `MechDeath` for a Mech, `DropShipDeath` for a class 2 or 8 craft as wide
  as `craft_patrol::DROPSHIP_RADIUS`, `VehicleDeath` for any other
  (`death_cues`, matched to the pool's pending sound by the place it was
  lit). Until now every actor's blast was `MechDeath`: the five death
  takes played for tanks and helicopters too. **A manifest with no
  vehicle or DropShip event plays the Mech's death pool for them**, as
  flown.
- *An arm or a leg blown off*: **a new request**, at the first of the
  limb's thrown parts as it sat on the chassis, once its parts have flown
  (`throw_section`), on a Mech that is still standing: the limbs a death
  takes (the centre torso's cascade, a second leg's) are the death blast's
  moment. The archive has no sound here, so it is **library-only**
  (`SoundCue::library_only`): its resource (205) chooses only the policy
  its voice takes, and a host with no pool for it plays nothing.
- *A missile's blast on the ground*: the request effect 3's spawn already
  makes (227) where the shot met the ground (`GROUND_TARGET`) or the
  scenery (not shot down), named `GroundBlast`. The scenery is in because
  Enhanced's ground is mostly scenery: the relief's tiles and the
  terrain's sheets are scenery pieces, and a first self-test with the
  ground alone heard 39 missile blasts and named none. A building struck is
  in too (a smaller explosion not on a body). A shell has no archive sound
  on the ground (effect 11's burst authors none) and gets none; a missile
  on a Mech or a thrown part keeps the archive's 227.
- *A building's fall*: **a new, library-only request** at the piece's
  middle as `damage_static` destroys it, naming its scenery index. The
  host chooses (`structure_kind`, by the placement and the collider's
  bounding radius): the bank's set for the Inner Sphere bank's ten floors
  (`BET1ARE1` and `BET4ARE1` keys 1 to 19, `S_1FLRAA` to `S_1FLRAJ`, 3,558
  units: bet1scn1's "Destroy 3rd Floor of Bank", key 5, and bet4scn1's same
  building) and for a building under 2,500 units; the seven for a larger
  one; nothing for a prop under 750 (crystals, pods, lamps, as before); and
  the DropShip's set for the 31 placements of a DropShip model as scenery
  (26 scenes). **No data tells glass windows** (no destructible name or
  model names a window or glass but `S_BAPGLS`, 779 units, in sig1scn1), so
  "smaller" is size alone; the breaks are the census's (771 destructible
  placements in 52 scenes; 22 between 750 and 999, 22 between 2,500 and
  3,499).
- *The nuke*: the request effect 22's spawn already makes (226, the
  scripted nuke's and the `cNUKE`'s), named `Nuke`: the close set within
  500 m of the listener (the blast's own reach, 50,680 units), mid within
  1.5 km, dist beyond. **Its shockwave** is a second request the client
  makes (`NukeShockwave`, library-only), held as a travelling sound is,
  `shockwave_delay_ticks`: its travel at 200 m/s, and at least 0.5 s after
  the blast's own arrival (the archive's placement already delays the
  blast at about 330 m/s). 226 is exempt from the falloff, so both are
  heard at any distance.
- The old SRM file had already left the pools (`srm2`, `srm4`, `srm6` hold
  the HQ takes alone since 2026-12-10; `mw-2-srm-1.ogg` is named only by
  `library-checklist-23.json`). The AC/2, AC/5, AC/10, AC/20 and Gauss
  pools are as last night's lane built them (the three HQ takes each, the
  Gauss two), the D24 questions on them unanswered.

**Net games** (RULE 84): the server tells a client only the sounds of
`mercs_netclient::told`'s lists, none of these; a served match's client
hears its own copy's pending sounds through `present_effect_sounds`, which
asks every one unnamed, so in a net game a death blast plays the archive's
267 (as it did for `MechDeath` before), and no limb, building or ground
cue reaches a client. The protocol is not opened.

**Classic** has no library and every request the archive made is made as
before; the two new requests play nothing without a pool.

**Checked** (nobody has listened: the checks are headless; both controller
levers off on every run; logs under
`<lane-scratch>\world-remake-13\sfxb\`, `analyze1.out`):

- **Self-tests** on bet1scn1 (`selftest.sh`: chain fire, seed 24, every
  Mech's left arm emptied by `MERCS_SELFTEST_DAMAGE=1`, record 0.2 destroyed
  by `MERCS_SELFTEST_DESTROY_BOUND`, a nuke ahead at frame 900), the
  Executioner and the Atlas, at `58027e229`: the bank's 3rd floor (scenery
  5) to `building_bank` at 3.30 s, 1.07 km off (past the falloff's 300 m,
  so traced, not heard); the nuke to `nuke_close` at 15.45 s, 146 m off,
  and its shockwave to `nuke_shockwave` 0.50 s later; arms blown off to
  `mech_arm` (five in the Executioner's run, three in the Atlas's), of
  which one and two played: **the rest were refused at 205's concurrency
  limit** (the policy the limb's voice takes), held by the thrown parts the
  nuke's sweep set off at the same moment (39 and 45 requests of 205, 35
  and 42 at the limit). A limb lost in an ordinary fight meets fewer; a
  resource of its own for the policy is the mend if he hears one missing.
  The nuke's sweep killed
  three Mechs a run, each to `mech_explosion` (HQ takes 1, 8, 9: no
  repeat). No vehicle died in a run (the tanks were out of reach; a run
  locked on bet1scn1's Armored Scout did not kill it in 45 s), so the
  vehicle's and the DropShip's blasts are traced by the simulation's test
  alone. That locked run heard 39 missile blasts and named none
  `GroundBlast`: the ground is scenery (the change above). At `f2e6ac4d2`
  (`analyze3.out`) the Atlas's run named 30 `GroundBlast`, 4 played
  (`generic-explosion-smaller-5`, `-7`, `-9`, `-10`), the rest past the
  falloff or at 227's concurrency limit (279 requests of 227, 242 at it,
  as the archive's own are); the Executioner's run, with no missiles,
  as at `58027e229`.
- **As flown**: the checklist 10 manifest on this build against the flight
  build `wr12-1-f1420375`, the same self-tests: the library's lines equal,
  76 of 76 in the Executioner and 16 of 16 in the Atlas, the three death
  blasts the five `mid` takes as flown; the same again at `f2e6ac4d2`.
- **Classic**: no library line.
- The simulation's suite 1,383 passed and the campaign's 153 (the death
  blast's whose, a vehicle's and a DropShip's, and the arm blown off with
  its request); the library's test of every event and both flown
  manifests; the format test over the 80 new files; the client's suite
  1,706 passed, 0 failed, 220 ignored. Replays and the soak
  (`fleet-checks2.sh wr13-sfxb sp`, `wr13-sfxb-2 sp`): 11 of 11,
  `0x59a0704d2ca632d2` unchanged.

**Nobody has heard any of these.** For the owner to listen, Enhanced,
default command: a Mech's death, a limb, a ground blast and the bank, on
bet1scn1 in the Atlas (`atl00std`): fire LRMs and SRMs into the ground
(the twelve), shoot an arm off the DC Crab or the Sentinel (the arm ten)
and kill it (the death ten), destroy the bank's 3rd floor (the bank four);
a leg: shoot a leg off twice (it holds once). A vehicle: bet1scn1's Armored
Scouts (the Sharp ten). A DropShip: sig4scn1's Pirate Dropship, a static
of 25 hit points (the four). A large building: any building over 25 m
across (the seven). The nuke: lut1scn1, standing still, about 13 s in
(project notes), then the shockwave. As flown:
`MERCS_AUDIO_LIBRARY_MANIFEST=library-checklist-10.json`.

## Evidence

**Single player unmoved** (`lane-sp-check.sh cue1` at `98924e45`): 11 of
11 replays matched, the soak's fingerprint unchanged (`0x59a0704d2ca632d2`).

**Tests.** At `98924e45`: the sim's cue tests (the start-up's, the death
blast's, the shutdown's in
`every_pilots_lines_and_bar_are_his_and_every_pilot_hears_the_world`), the
client's `sound_library` (3), `sound_settings` (2) and `audio` (2) tests,
and the three archive audio tests. The client's whole suite at `4b0339be`
(the code of `98924e45`) and again with the start-up fix (`12ccbd6c`):
1,576 passed, 0 failed, 276 ignored (the archive's), each time; clippy over
the workspace with all targets clean at both.

**The self-tests** (release, the code of `98924e45`; bet1scn1; 180 s unless
said; the player holding the trigger on slot 0; seed 24,
`MERCS_AUDIO_LIBRARY_TRACE=on` and `MERCS_AUDIO_CENSUS=1`; logs in
`<lane-scratch>\audio\selftest2`, the spread by
`<lane-scratch>\audio\tools\spread.py`):

| Run | Mech | Library plays | By pool |
| --- | --- | ---: | --- |
| `remade-bet1` | Timber Wolf (bet1's own) | 152 | `large_laser` 137 (118 the player's ER large laser, 632; 19 others', 616), `reactor_hot_start` 7, `ac5` 4, `reactor_cold_start` 3, `srm` 1 |
| `remade-bet1-cat` | Catapult `cat00std` | 15 | `large_laser` 8, `ac5` 2, `reactor_cold_start` 2, `reactor_hot_start` 2, `lrm` 1 |
| `remade-bet1-hch` | Hunchback `hch00std` (AC/20 in slot 0) | 22 | `ac20` 10, `large_laser` 7, `reactor_cold_start` 2, `reactor_hot_start` 2, `ac5` 1 |
| `remade-bet1-mau` | Mauler `mau00std`, chain-firing (`MERCS_SELFTEST_CHAIN`) | 271 | `large_laser` 145, `ac2` 90, `lrm` 24, `reactor_hot_start` 7, `reactor_cold_start` 3, `ac5` 2 |
| `remade-bet1-death` | Timber Wolf, destroyed 10 s before a 40 s run's end | 36 | `large_laser` 31, `reactor_cold_start` 2, `reactor_hot_start` 2, `mech_explosion` 1 |

- **The shuffle's spread**: the Mauler's four AC/2s played `ac2` 90 times
  over three minutes, its four samples 23, 22, 23 and 22 times, never one
  twice running, each of the 22 whole bags every sample once (`3 2 4 1 | 4
  1 2 3 | 1 3 2 4 | ...`). The Hunchback's AC/20 played `ac20` 10 times
  before its ammunition ran out: `6 4 3 7 2 8 9 1 5 | 4`, the bag of nine
  whole, the refill not opening on the 5 it closed on. The others' AC/5s
  (622 for an Inner Sphere autocannon, told apart by the cue) drew `ac5`'s
  samples 3, 4, 5, 6 in the Timber Wolf's run.
- **What is left to the archive**: the Catapult's salvo of 15 missiles asks
  for 618 once, as the original does, and `lrm` plays once; its medium
  lasers, the impacts, the wreck's pops and the HUD's cues play the
  original's.
- **The death blast**: the player's Mech destroyed at 30.2 s plays
  `mech-explosion-mid-1.ogg` (`mech_explosion`, sample 1 of 5); 267 was
  asked for twice and opened twice, the other the HUD's down cue, which
  keeps the original's.
- **The simulation does not see the library**: each remade run's steps,
  fingerprint and shots equal those of the original's run on the same exe
  and rules (`*-ranged.log` for the Catapult and the Mauler), and so do the
  host's request counts: the Timber Wolf's 867 requests, 514 voices
  opened, 137 refused, 216 out of range under both; the Mauler's 1,093,
  638, 172 and 283, its one request refused for want of a slot (an impact,
  272) the original's too. No other request was refused for a slot.
- **The pool's voice limit at work**: a remade voice lives longer (622's
  mean life 1.60 s under the original, 3.96 s remade, in the Timber Wolf's
  run; 632's 1.75 s and 3.07 s; 268's 4.83 s and 7.93 s), so a pool past
  its four voices takes its oldest. In the Timber Wolf's run 16 of the
  player's 118 ER large laser shots and 14 of the others' 19 large laser
  shots were cut short so; chain-firing, the Mauler's 86 of 92 AC/2 shots
  (mean life 0.95 s, against 1.59 s for the original's) and 121 of 145
  large laser shots, against 6 and 6 under the original. A player holding
  the trigger hears each new crack over the last's cut tail: a question
  for him in flight (`max_voices` in `library.json`).
- **Found and fixed (the reactor's start-up)**: the Timber Wolf's run drew
  the hot start 7 times and the cold 3, two of the hot within the first
  second. The host's trace of 268 (`MERCS_AUDIO_TRACE=268`, with
  `MERCS_AUDIO_FALLOFF=0.01` so each request is dropped with its place
  printed; `trace268-bet1-dropped.log`) shows the opening's four requests
  as two Mechs, each asked for twice from the same place: (15000, 0, 90000)
  twice at 0.32 s and (6500, 0, 98500) at 0.53 and 0.55 s. Under the
  original both copies play, as they always have. The library counted
  requests, so each Mech's second copy was a "restart" and played the hot
  start over its cold start. The rule is now the start-up's own length (the
  decision's *Reactor start*; `12ccbd6c`), with a test of the doubled
  opening. Run again on its release exe
  (`<lane-scratch>\audio\exe\mercs-client-12ccbd6c.exe`;
  `remade-bet1-fix.log`, `remade-bet1-death-fix.log`): the opening's four
  requests all play the cold start, a later Mech's first start-up the
  cold, and the five restarts after the Timber Wolf's heat shutdowns the
  hot (5 and 5, where the count was 3 and 7); the death's run plays 4 cold
  starts and no hot; every other pool's plays, sample by sample, and the
  steps and fingerprint are unchanged; the original's control on the new
  exe is again identical to the flight build's.

**The original's control** (the kept exe under `MERCS_AUDIO_LIBRARY=original`
against the flight build `<flight-builds>\c6898e83\mercs-client.exe`,
the same mission, Mech, seconds and levers;
`<lane-scratch>\audio\tools\control.py`): for the Timber Wolf, the
Hunchback, the Catapult, the chain-firing Mauler and the death, **every
audio line is identical**: the host's summary, the sound tasks, the
per-resource census (compared as a set: its ties print in no fixed order),
the steps, the fingerprint and the shots; and no library line. The check
can fail: the remade Timber Wolf against the flight build differs in 184
lines. The rest of the logs differ only by what the round's base
(`c6898e83` to `ec4b9e1e`) changed (RULE 103's weapon pace, the footprints'
96 a Mech, the low cover's blend), the build tree's paths, the wall clock's
step stalls, and this library's own start-up line. The Catapult's and the
Mauler's LRMs run on RULE 103's cycles at `ec4b9e1e`, so their controls ran
the kept exe with `MERCS_WEAPON_PACE=rebalanced`, the flight build's rule.

**Not run in a self-test**: the power key's shutdown (no self-test lever
presses it; the sim's test above checks its cue) and a hot start from the
power key (the heat shutdown's restart is the one heard).

## Consequences

- Under *Original*, and under Classic, nothing a player hears changes: the
  cue is carried and not read, and every request takes the archive's path.
- A remade weapon's voice holds its slot longer than the original's did
  (2 to 7 s against 1 to 4 s); the pool's voice limit keeps one weapon from
  taking the fight's voices, and the falloff and the host's yield still
  rule between sounds.
- The library is 44 files, 1.7 MB; each is decoded whole at the flight's
  start (about 7 MB of 16-bit samples in memory).
- His WAVs stay out of the repository; the conversion is a script in the
  lane's scratch and its measurements a JSON beside it
  (`<lane-scratch>\audio\work\catalogue.json`, `probe.json`,
  `originals.json`).

## After checklist 11 (2026-12-12)

The ten HQ Mech explosions stay in one pool. Their names give no size and their first-second
RMS levels overlap, from -10.2 to -8.9 dBFS. The owner accepts one pool without a clear split.

The four close blasts peak between -1.11 and -0.87 dBFS in the decoded Oggs. A straight gain
increase could clip. For review, `MERCS_AUDIO_NUKE=lift` raises the close and middle sounds at
library load (linear gain 1.6 and 1.25 with a smooth knee at half scale and a ceiling of 0.89).
The distant pool and shockwave stay as heard. The limit applies to one sample before mixing.
The default stays at the recorded level pending a listen.
