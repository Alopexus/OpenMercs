# Local Smacker conversion and inspection

Converts the user's original game videos into a local review cache. No Smacker,
MP4, WAV, extracted frame or original background image belongs in a release.
`asset-cache/`, `ref_env/`, `images/` and `out/` are ignored. The converter also
writes a cache-local `.gitignore`. Shipping scripts is separate from shipping
their generated output; future packaging must exclude these directories too.

Requirements: Python 3.10+, FFmpeg/ffprobe with Smacker decoding and libx264/AAC
encoding. `--sheets` and the motion inspector need Pillow. The tested machine
has FFmpeg 8.1. Executable paths can be supplied with `--ffmpeg` / `--ffprobe`.
No FFmpeg binaries are downloaded, bundled or linked by this tool.

From the repository root:

```powershell
python tools/smacker/convert.py 'ref_env/installed-tree/Program Files/Activision/Mercenaries Titanium/SMK' --sheets --audio --jobs 4
python tools/smacker/inspect.py
cargo run --release -p mercs-tool -- export-briefings 'ref_env/installed-tree/Program Files/Activision/Mercenaries Titanium/MW2.PRJ' asset-cache/briefings
```

Open `asset-cache/smacker/index.html` for a searchable catalogue with embedded
MP4 controls, six-frame sheets and separate audio-track links. Local browsers
may require clicking Open MP4 if playback through a file URL is restricted.
Briefing videos are under `asset-cache/smacker/briefings/`; readable mission
orders are under `asset-cache/briefings/orders/`.

Selective use:

```powershell
python tools/smacker/convert.py 'C:/Games/Mercenaries/SMK' --output 'C:/Users/Me/OpenMercs-cache' --select 'OFFDOOR*.SMK' 'OMON.SMK' --sheets --audio
python tools/smacker/inspect.py --select 'OFFDOOR*.SMK' 'SMON.SMK'
```

For the owner's separate 3D store-prop modelling task:

```powershell
python tools/smacker/export_asset_references.py 'ref_env/installed-tree/Program Files/Activision/Mercenaries Titanium/SMK'
```

This writes `asset-cache/store-asset-references/` and
`out/OpenMercs-store-asset-references.zip`: all 60 native frames from each of 22
laser, ballistic, missile, ammunition and equipment clips; twelve 4x views per
clip; labelled contact sheets; and an HTML frame viewer with adjustable display
brightness. The five family displays are not 22 distinct weapon models.
Source PNG pixels remain unchanged. The pack is local reference material.

Conversion preserves native frame count/timing and every audio track. It uses
H.264 CRF 16, yuv420p, AAC and MP4 faststart, without upscaling, interpolation,
audio mixing or forced 30/60 FPS. Odd dimensions are padded at right/bottom by
one pixel for H.264 compatibility; the source dimensions remain in the manifest.
These lossy MP4s are review copies, not lossless masters or alpha overlays.
Original SMKs and source-decoded PNG frames remain the animation reference.
PCM WAV extraction comes directly from each source audio track, not the AAC.

Each conversion checks output codec, frame count, dimensions, video duration and
audio-track count, then decodes the complete MP4 with errors fatal. Files are
published after the batch for that clip succeeds. A per-clip failure is recorded
without aborting other clips; the command exits nonzero if any fail. The
manifest is checkpointed as jobs finish. Rerunning skips only entries with the
same source hash/tool version/options and intact output hashes.

The inspector extracts **every frame** of 22 identified scene-relevant clips
at original timing. It records luminance/change measurements, a changed-pixel
box, first/last difference and first/dimmest/brightest/last contact sheets under
`motion/<clip>/`. `frame-00001.png` is source frame zero. Timing in `motion.json`
uses zero-based frames and the exact rational rate. Changed-pixel boxes include
palette/dither noise; they are not recovered screen-placement rectangles.
The default selection and filename classifications are research aids, not game
routing rules. See the authored scene report.

The briefing exporter uses the existing bounded PRJ/BWD/campaign readers. It
preserves the complete BRF resources, exact ORDR payloads and layout-expanded
text with unresolved player placeholders. Readable text uses a Latin-1 byte
mapping; raw bytes are authoritative. It also exports campaign presentation
names for resolving resource associations. Same-stem video names are labelled
as candidates, including whether the adjacent install contains that file.
It does not invent videos for missing resources or implement runtime playback.

Verification on the local installation, 2026-09-14:

- 185/185 SMKs converted and fully decoded successfully; all are SMK2.
- 58 briefing videos, 81 A-prefixed catalogue clips, 46 other shell/cinematic
  clips. All 68 source audio tracks were retained and extracted.
- 135 BRF resources, 68 ORDR texts and 173 campaign definitions exported.
- No source ring-frame/vertical-scale flags were set in this corpus.

```powershell
python -m unittest discover -s tools/smacker -v
cargo test -p mercs-tool
```

The four converter regression tests cover overlap protection, discovery, media
validation and corrupt-cache rejection. The local 185-file run supplies codec
coverage; the tests contain no original game fixtures. FFmpeg capability and
distribution details are documented by [FFmpeg](https://ffmpeg.org/general.html)
and its [license page](https://ffmpeg.org/legal.html). Runtime direction is in
[ADR 0026](../../docs/decisions/0026-local-smacker-media-and-native-playback.md).
