# ADR 0026: local media conversion and native Smacker playback

- Direction selected 2026-09-14 under the owner's request to choose a media
  strategy, following their libsmacker suggestion.
- Implemented: conversion/inspection tools and briefing-resource extraction.
- Implemented 2026-09-14: native process adapter, briefing/ending playback,
  authored ORDR text, controls, PCM device path and full corpus parity.
  See M7 review.
- Supersedes the bespoke-Smacker-decoder choice in campaign milestone 7.

## Decision

Use **FFmpeg as an external local conversion/research tool** and target
**libsmacker for native playback of the user's original SMK files**. Do not make
transcoding the whole installation a requirement for playing the game. MP4s are
convenient for review and Blender reference; making them the runtime source
would also require an MP4/H.264/AAC playback stack that OpenMercs does not have.

Ship code and any correctly packaged decoder dependency, never the user's game
videos, extracted audio, original background upscales or converted derivatives.
The original install remains the authority. Converted caches are local and
regenerable. `.gitignore` protects development artefacts; release packaging must
explicitly exclude them too.

## Evidence and dependency boundary

[libsmacker's documentation](https://libsmacker.sourceforge.net/) identifies
v1.1.1r35, describes a C decoder exposing indexed frames, palettes and PCM audio,
and states LGPL 2.1 licensing since January 2020. It does not support Bink audio.
Its ring-frame handling can loop automatically. Pin and inspect the actual
release source before integration; do not use the obsolete non-commercial
release or treat website example code as a verified binding.

The local FFmpeg census found 185 SMK2 files with 68 Smacker-audio streams, no
Bink audio and no ring/vertical-scale flags. This supports libsmacker as a
candidate for this corpus, but **is not a libsmacker compatibility test**. All
185 files passed FFmpeg conversion and output decoding; libsmacker must still
pass its own corpus and malformed-input checks before it ships.

The converter calls a user-installed FFmpeg executable without linking or
bundling it. The tested build enables GPL components including libx264; its
packaging terms cannot be assumed to be those of an LGPL-only build. Consult
[FFmpeg's license guidance](https://ffmpeg.org/legal.html) if a future installer
bundles it. For libsmacker packaging, retain notices, provide the corresponding
library source/modifications and the replacement/relinking facilities applicable
to the chosen LGPL linkage. Document that packaging choice before distribution.

## Milestone 7 implementation contract

Implementation boundary: a separately replaceable `mercs-smacker` helper owns
libsmacker 1.1.1r35 with two documented patches. It copies indexed frames,
palettes and all PCM tracks through a bounded protocol. The client build uses
`cc` only to build this helper; there is no decoder FFI in Rust or dependency in
the simulation/formats crates. The client does not link the LGPL library.
Complete helper source/modifications, licence and a standalone rebuild script
are included alongside the helper executable. `MERCS_SMACKER_HELPER` can select
a rebuilt helper; the adjacent executable is preferred over the development
build path. [Provenance and packaging](../../third_party/libsmacker/UPSTREAM.md).

The r35 release rejects MLETTER's omitted header tree. Constant-zero omitted
trees and propagation of payload decode errors are the two local changes;
[PATCHES.md](../../third_party/libsmacker/PATCHES.md) records their evidence.
All 18,883 frames and 68 PCM tracks from the 185 local clips match FFmpeg exactly.

Runtime limits: 64 MiB encoded file; 2048-square dimensions in four-pixel blocks;
100,000 frames; frame intervals from 1 ms to 10 s; 8 MiB tree data and per-frame
PCM; two queued decoder events; 256 MiB native process memory and 30 seconds CPU.
A ten-second no-progress watchdog stops the helper. OS limits and child-process
ownership contain failure without claiming a security sandbox. Bink audio and
vertical-scale flags are visibly refused; neither appears in the local corpus.
Declared ring frames cannot extend a once-only iteration beyond its frame count.

Playback uses audio consumption as its presentation clock while PCM is queued,
and monotonic time for silent clips or absent/exhausted audio. `mercs-audio`
owns the bounded PCM queue/resampling; CPAL remains in the client. Pause retains
the queue; resume preserves position; replay/skip/navigation stop the previous
stream. End of video drains the remaining PCM. The local corpus carries one
audio track per audio-bearing clip; playback selects the first authored track,
while the decoder/corpus protocol retains every track.

Briefing uses the contract's first authored presentation reference for both
ORDR lookup and case-insensitive same-stem SMK resolution. The 68 ORDR resources
yield 58 videos and ten text fallbacks. Ending uses the existing recovered
`mrich`/`mpoorw`/`mend` selector. Both request once-only playback with endpoint
hold. The controller's explicit loop path is tested but no ambient or door
playback is enabled without a shell request; Blender integration remains separate.

1. Put native playback behind a client-owned media boundary. Keep decoder FFI,
   threads and native libraries out of simulation and archive-format parsers.
   A small isolated adapter should own a decoder handle and copy/expand its
   borrowed frame/audio buffers before advancing or freeing it.
2. Resolve SMK names case-insensitively from the user's configured installation.
   Do not hardcode this development machine's path. Check dimensions, frame and
   audio sizes before allocation, bound work/queues and handle corrupt/missing
   files visibly without breaking the shell.
3. Preserve per-frame palette changes, native frame intervals, audio channel
   layout and sample rate. Drive playback with a monotonic clock, synchronise
   audio through `mercs-audio`, and present textures through both render devices.
   Pause, skip, replay and screen changes must stop/drain audio correctly.
4. Use explicit playback policies: briefing/cinematic once; door actions once
   with endpoint hold; ambient clips loop only where the shell requests it.
   Bound native ring-frame iteration by declared frame state. Do not wait for an
   end signal that an automatically looping decoder will never return.
5. Resolve actual authored briefing references. Import/export has recovered
   68 ORDR texts and 58 matching video candidates; missing videos need text
   fallback. The tiny MLETTER video must not prevent its audio being heard.
6. Test source-frame/palette/audio parity against the local reference decode,
   complete playback of all 185 files, silent/audio-bearing cases, duplicate
   aliases, malformed inputs, A/V sync and both device backends. No copyrighted
   fixtures enter portable tests. Keep local corpus tests opt-in.
7. Record decoder version, licence/source provenance, runtime limits and package
   contents. Native playback closes only when the user can watch a briefing in
   OpenMercs; MP4 conversion does not close that milestone.

Until these gates pass, the existing shell presentation remains available. A
hand-written Smacker decoder is not required merely to reproduce a capability
already supplied by an appropriate focused library.

## Amendment (2026-11-29): the helper on Android

The android lane's phase C, on the owner's word (the plan's decision 6, again on
2026-11-29): **the helper stays a separate process on Android.** An app may run
a program only from its native library folder, and the installer puts there
only files named `lib*.so`. So the APK carries the helper as
`lib/arm64-v8a/libmercs_smacker.so` (`tools/android/build-apk.ps1` takes the
build script's aarch64 build); the installer extracts it executable, and
`crates/mercs-client/src/android.rs` sets `MERCS_SMACKER_HELPER` to it. The
protocol and the client's adapter (`media/native.rs`) are unchanged.

**The memory bound on Android is `RLIMIT_DATA`, not `RLIMIT_AS`.** Android's
allocator (Scudo) reserves address space far beyond 256 MiB, so the desktop's
`RLIMIT_AS` made the helper abort at its first allocation (seen on Android 16).
`RLIMIT_DATA` at the same 256 MiB bounds what it writes; the largest clips
(MEND.SMK, 17.8 MB, 1258 frames) decode under it. The CPU limit and the size
checks are as on the desktop.

Open for a player's build (phase F): the LGPL's replacement facility on Android.
The helper is a separate file in the APK, as on the desktop; a player who
replaces it must re-sign the APK. The package's licences and the helper's
source go into the APK's release as they do into the desktop's package.
