# AMD FidelityFX Super Resolution 1.0

`crates/mercs-client/src/hardware/fsr.wgsl` is a port to WGSL of two
functions, `FsrEasuF` and `FsrRcasF`, and of the constant setups
`FsrEasuCon` and `FsrRcasCon` (in `hardware/scene_scale.rs`,
`fsr_constants`), from AMD's `ffx_fsr1.h`, version v1.20210629, with the
two low-precision approximations the port keeps from `ffx_a.h`.

- Source: `https://github.com/GPUOpen-Effects/FidelityFX-FSR`, branch
  `master`, `ffx-fsr/ffx_fsr1.h` and `ffx-fsr/ffx_a.h`, read 2026-11-10.
- Licence: MIT, `LICENSE.txt` beside this file (the repository's
  `license.txt`). The notice is also at the head of `fsr.wgsl`, and
  `tools/package-client.ps1` copies it into a package's `licences/`.
- None of AMD's files are in this repository: only the port.
- Where the port departs from the header is listed at the head of
  `fsr.wgsl`. See ADR 0186.
