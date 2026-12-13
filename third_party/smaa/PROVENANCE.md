# SMAA: Enhanced Subpixel Morphological Antialiasing

`crates/mercs-client/src/hardware/smaa.wgsl` is a port to WGSL of three
functions and what they call, `SMAAColorEdgeDetectionPS`,
`SMAABlendingWeightCalculationPS` and `SMAANeighborhoodBlendingPS`, from
the reference `SMAA.hlsl` at its HIGH preset, for SMAA 1x.

`AreaTex.bin` and `SearchTex.bin` beside this file are the reference's two
lookup tables, the byte arrays of its `Textures/AreaTex.h` (160 by 560
texels, two bytes each) and `Textures/SearchTex.h` (64 by 16, one byte
each) written out row by row, unchanged. The client compiles them in
(`hardware/smaa.rs`).

- Source: `https://github.com/iryoku/smaa`, branch `master`, `SMAA.hlsl`,
  `Textures/AreaTex.h` and `Textures/SearchTex.h`, read 2026-11-10.
- Licence: MIT, `LICENSE.txt` beside this file (the repository's). The
  notice is also at the head of `smaa.wgsl`, and
  `tools/package-client.ps1` copies it into a package's `licences/`.
- Where the port departs from the reference is listed at the head of
  `smaa.wgsl`. See ADR 0187.
