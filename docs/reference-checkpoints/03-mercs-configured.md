# Checkpoint 03: Mercenaries configured

- Created: 2026-08-14
- State: Powered off cleanly and verified
- Purpose: Authoritative installed/configured legacy-game baseline
- Proprietary contents: local and ignored; this manifest contains metadata only

## Emulated machine

| Setting | Value |
|---|---|
| Emulator | 86Box 6.0, build 9001 |
| Motherboard | AOpen AX6BC |
| CPU | Pentium II Deschutes, 300 MHz |
| RAM | 64 MB |
| Graphics | 3dfx Voodoo3 3000 AGP |
| Sound | Sound Blaster 16; system MIDI output |
| Input | PS/2 keyboard and mouse |
| Hard disk | Dynamic VHD, IDE primary master |
| CD-ROM | Toshiba XM-5702B, 12x, IDE primary slave |
| Network | Disabled |
| Guest | Windows 98 Second Edition |

## Cold checkpoint verification

The checkpoint configuration references its own VHD. The live source VHD and
checkpoint VHD were byte-identical when the checkpoint was created.

| Component | Bytes | SHA-256 |
|---|---:|---|
| Checkpoint VHD | 420,053,504 | `C001D48D91AD7196F38C95165B4F9924232224F89D6940C94B796957689B797E` |
| Checkpoint `86box.cfg` | 1,239 | `DF871D56F0624DE6D14E39995381E9C7F334ED7EF524DF6B9BE3DB8D95489BF5` |
| `nvr/ax6bc.bin` | 262,144 | `A2F2DD357CB842058FE94EBCA222F983B8D786C752DC7A860D1C49CDEB38971B` |
| `nvr/ax6bc.nvr` | 256 | `EA239823752ED301C616BB1ECDB1A095B5E63067546B035E026B557DE5CD066E` |
| `nvr/p6bxt.bin` | 262,144 | `842147565B10A29438089D1306ACF8E3D6CE0E11C17138089D16D255E294E924` |
| `nvr/p6bxt.nvr` | 256 | `97E4052DB1BFC7F866A46251B16C83F6D7CA8FDC5E9B7D8F4ED0990B1326EC80` |

## Mounted game media

| Component | Bytes | SHA-256 |
|---|---:|---|
| `TITAN_MERCS.mdf` | 601,133,328 | `D372874985E8325E402BFF25614C0681AC9652EC4D89E9E7F3853123493B2E6D` |
| `TITAN_MERCS.mds` | 2,348 | `5F2A009F6AD98915DAEE04E3AFE1BA8D5B02F4EE248C64785DFE2D62F50462D7` |
| `TITAN_MERCS.log` | 12,671 | `C9129949F8D57DE882BF7712C855835021218E7A3A74EAC690634081053AA495` |

## Installed game

- Guest path: `C:\Program Files\Activision\Mercenaries Titanium`
- Status: Playable in the authoritative VM
- Export method: 7-Zip 26.02 full engine, reading the cold VHD without mounting
- Exported files: 676
- Exported bytes: 174,738,575

Selected installed-file hashes:

| File | SHA-256 |
|---|---|
| `mercswin.exe` | `A83085DE72B606662451B1644D6167508FA3BF264C2215610282703F07E638C8` |
| `mercsw.dll` | `0E3D7CCCB004EB7DC9FF8F6E9935AE1A9A71DEE3A69E52DBFD1CF42543662376` |
| `MW2SHELL.DLL` | `3216B2F1FFD752796CBDCE831F1DE87EE4C969600FA92695DAC3AADCB25828D3` |
| `MW2.PRJ` | `1F4410C0B80F5AB62BFF64F1919B44E9123D8822365C4E77FD0D10A7FA178985` |
| `DATABASE.MW2` | `6F04FC958C88E6BDFEFEA9A43FF8624B6EEB99FDD8454A943B7D0234FFD7435E` |

The installed core hashes match the 16-bit-color source-media baseline. The
installed tree additionally contains generated configuration/log files and the
complete runtime directory organization needed by host-side research tools.
