# The load's uploads, finished before the first frame

Commit `9cf55f36`, from the performance audit of 2026-10-11 (findings 7 and 8).
Measured the same day with ten seconds of [the standard run](baseline.md)'s
stereo replay, with the old build and the new one side by side.

## What changed

- **Nothing submitted between a mission's load and its first frame.**
  Every upload and its staging copy rode frame 0's first submission and was
  waited for inside that frame. The load now submits and waits once the
  images, Mechs, world and HUD art are up, and logs
  `renderer: the load's uploads finished in N ms`.
- **The world's vertex buffer was mapped at its creation.** Without
  `MAP_WRITE`, `wgpu-core` 26 stages the whole buffer, zeroed, until a
  submission carries it (`device/resource.rs`, the `StagingBuffer` under
  `BufferMapState::Init`). That is one allocation of 962,908,300 bytes,
  beside the built vertices. The vertices and indices are now written in
  runs of at most 64 MiB (`streamed_buffer`), each finished before the next.
- **Each world material settles after its upload**, so its maps' staging
  copies (1,344 MiB on `sig2scn1`) are not all held at once.
- **Two profile instruments.** The device's own CPU time (`profile: gpu
  device cpu: …`) now runs under the profile, not only in a flight. The
  profile's `device` phase is only the wait for the GPU
  (`main.rs`, `device.wait()` after `compose_hardware`). And `profile: worst
  frames:` names the frame each phase's worst was.

## The figures

**This was not a quiet window.** Chrome, VS Code, Telegram and Discord were
open and the machine had about 9 GB of commit headroom. The runs are
`head-wave4-final2.exe` (code `5a061ce9`, SHA256 `4BF38A4F…`) and
`head-audit-settle.exe` (`9cf55f36`, `A235A76B…`), with the wave 4
stereo block's levers (`MERCS_VIEWS=2` at 4728×2364, hold off) and
`MERCS_SELFTEST_SECONDS=10`. Each figure is one run.

There was room for the old build only with the original textures
(`MERCS_TEXTURES=original`), so that is the pair compared.

**Correction, the same day: this pair is not a fair comparison.** The
driver's shader cache was cold for the old build and warm for the new one
(the next section shows how to tell: the dressing's upload took 91.2 ms
against 10.9). Its frame 0 figures overstate the change. The fair figures
are in [the table at the end](#both-changes-together); the settle alone
made frame 0 119 ms faster warm and 44 ms faster cold, not 2.5 times.

| | old | new |
| --- | ---: | ---: |
| frame 0, whole | 482 ms | 190 ms |
| frame 0: lit / gather / cockpit | 219.5 / 93.5 / 88.7 ms | 68.9 / 12.6 / 8.4 ms |
| the dressing's upload | 91.2 ms | 10.9 ms |
| frames over 16.7 ms, of 600 | 16 | 6 |
| median / p95 frame | 9.6 / 11.9 ms | 9.8 / 11.9 ms |
| device phase's worst | 24.5 ms | 29.1 ms, at frame 4 |
| the client's peak commit, as `load_peak.ps1` read it (too low; see below) | 1.51 GB | 1.43 GB |
| the machine's commit, its largest drop | 4.78 GB | 4.65 GB |

The new build with remade textures (`after-2`): frame 0 is 473 ms (lit 207.6,
gather 97.2, cockpit 56.7, all at frame 0), and the device phase's worst is
41.8 ms at frame 1. The machine's commit fell 7.76 GB during the run. Wave 4's old figure, under its own
background load, was 705 ms with 542 of it in the device phase.

## Reading

- **Frame 0 is faster, by less than the table says** (see the
  correction above), and the steady frame is unchanged. The old build paid
  the world buffer's flush in
  whichever phase submitted first: the dressing's upload, the lit pass and
  the cockpit. With remade textures, the texture maps' flush was most of
  wave 4's 542 ms device phase. The new build pays for both during the load.
- **The peak commit hardly fell, 0.13 GB.** The audit estimated 1–1.5 GB,
  and that was wrong. In the old build the staging copies are released at
  frame 0, and the run's peak comes later, once everything is resident. What
  the change removes is the one 963 MB allocation the owner's flight of
  2026-10-06 failed on. No allocation of the world's is now larger than
  64 MiB.
- **Judge a run's memory by the machine's commit.** `load_peak.ps1`'s
  per-process figures read too low (below). Its machine headroom figures
  agree with the committed-bytes counter.
- **Frame 0 is now first-use work**, not uploads: the lit, gather and
  cockpit phases on frame 0, with the worst at 207.6 ms under remade
  textures. That is the audit's finding 6: pipelines and the dressing built
  lazily in the first frame, and no pipeline cache.
- **The device's own CPU time is 0.75–0.84 ms a frame**, over 3 passes, so
  the profile's 3.2–5.9 ms `device` phase is almost all the wait for the GPU.

Every run ends on the self-test's check that the Mech turned
(`main.rs`, "the Mech has to have actually turned"). The flight first turns
after the tenth second, so a ten-second run cannot pass that check. It fires
after the profile has printed, and in both builds.

## The first frame's pipelines, made at load

Commit `21c9e61d`, the audit's finding 6, measured the same way the same day.

### What frame 0 was building

A temporary trace (`trace_first.py` in the evidence folder; reverted) timed
each first use on frame 0. Original textures:

| first use on frame 0 | driver cache cold | warm |
| --- | ---: | ---: |
| the ground's pipeline (inside the casters' terrain) | 167.5 ms | 5.1 ms |
| the dressing's upload | 94.5 ms | 7.3 ms |
| the instruments | 33.6 ms | 1.5 ms |
| the relief ground's first view | 30.4 ms | 30.5 ms |
| the terrain's store | 23.0 ms | 1.3 ms |
| the horizon band's store | 9.5 ms | under 1 ms |
| frame 0, whole | 555 ms | 227 ms |

**The driver's shader cache is keyed by the executable's path.** A build
copied to a new name runs cold: the dressing's upload was 81.8 ms for the
previous build, renamed, against 8.2 ms for the same file run again. Every
build the owner flies under a new name starts cold, and so did every
self-test of a newly named build here. The first table on this page mixed
the two: the old build cold, the new one warm.

### The change

At load, before the uploads settle, the client now adopts the dressing,
then makes the terrain's store and the ground's pipeline (if the mission
draws a relief ground), the horizon band's pipeline (if the band is drawn)
and the instruments' pipeline and atlas. It logs
`renderer: the first frame's pipelines made in N ms, at load`. Each is the
store its first draw would have made, so no frame differs. The terrain's
store takes the shadow map's binding, which is made once with the device.

### The figures

| original textures, frame 0 | before | after |
| --- | ---: | ---: |
| driver cache cold | 438 ms | 162 ms |
| cold: gather / lit | 83.4 / 210.9 ms | 1.1 / 54.7 ms |
| driver cache warm | 168 ms | 136 ms |
| warm: gather / lit / cockpit | 9.4 / 63.7 / 7.4 ms | 1.2 / 55.9 / 5.9 ms |
| time added to the load | | 271 ms cold, 18 ms warm |

"Before" is `head-audit-settle.exe` (`9cf55f36`) copied to a new name;
"after" is `21c9e61d`, also under a new name. Each ran once cold and once
warm. The median and p95 frames did not move (9.0–9.3 and 10.1–10.6 ms).

### Not done, and why

- **A `wgpu` pipeline cache.** It would let a renamed build start warm, but
  only for pipelines whose shaders did not change, and it means passing the
  cache to every pipeline the client makes. With the pipelines made at
  load, a cold cache now costs about 270 ms of loading rather than frame 0.
  Not worth that change yet.
- **The relief tiles' first upload.** About 30 ms of the views' lit phase
  on frame 0, warm or cold, plus most of the shadow casters' remaining
  50 ms: each tile is written to its device slot the first time it is drawn
  (`terrain.rs`, `slot_of`), although the load already prepared 2,134 of
  them on the CPU. Priming the slots at load is the next step for frame 0.
- **Frames 1 to 5** still take 25–66 ms. They were not traced.

### Remade textures and the machine's commit

With remade textures (1,344 MiB of maps), one run of the warm-up's build
lowered the machine's commit headroom by 8.59 GB and was stopped at 0.33 GB.
The next section measures where that goes and cuts it.

## Both changes together

Original textures, frame 0, one run each. Every build was run under a name
the driver had not seen for the cold column, and again for the warm one.

| | `5a061ce9` (wave 4) | `9cf55f36` (the settle) | `21c9e61d` (the warm-up) |
| --- | ---: | ---: | ---: |
| driver cache warm | 287 ms | 168 ms | 136 ms |
| driver cache cold | 482 ms | 438 ms | 162 ms |

Frame 0 is 2.1 times faster warm and 3 times faster cold. The settle did
most of the warm gain, and the warm-up most of the cold.

## The remade textures' memory

Commit `316cce08`, audit finding 9, measured the same day.

### Where the commit goes

`commit_trace.ps1` (in the evidence folder) samples, about once a second,
the machine's `\Memory\Committed Bytes` above its value at launch, the
kernel pools, the client's private bytes, and the client's
`\GPU Process Memory\Total Committed`. At each run's peak, warm-up build:

| | original textures | remade at 1024 | remade at 2048 |
| --- | ---: | ---: | ---: |
| the machine's commit, above idle | 3.07 GB | 3.83 GB | 6.73 GB |
| the client's private bytes | 2.98 GB | 3.90 GB | 6.81 GB |
| the client's GPU memory, committed | 0.72 GB | 2.48 GB | 3.92 GB |
| of it in VRAM (dedicated) | 0.53 GB | 2.16 GB | 3.60 GB |

- **The client's commit is the machine's.** The machine rose by what the
  client's private bytes say, and the kernel pools did not move.
- **Windows charges the client's GPU memory to its commit.** The GPU
  figure is inside the private bytes, so every byte the client puts in VRAM
  also counts against the machine's commit limit. On the owner's machine
  (32 GB of RAM, a fixed 21 GB page file) VRAM use is commit use.
- **The peak is the load's last seconds**, while the materials and the
  world's buffers go up.

**`load_peak.ps1`'s per-process figures were wrong.** It read the client's
private bytes (`PrivateMemorySize64`, and Windows' `PeakPagedMemorySize64`)
at 1.2–1.97 GB in every run. On the build and configuration where
`commit_trace.ps1` read 5.18 GB, it read 1.73 GB, while the machine's
headroom fell 5.93 GB. The cause was not found. The first section's
per-process row and the earlier "3.2 to 4 times" reading are withdrawn; its
machine headroom figures stand.

### What held the maps twice

`textures::prepare` hands the world its materials through a static
registry. The world copied it at upload, and the static kept its hold until
the next mission's `prepare`, so every map's bytes stayed in memory beside
their copy on the device, all mission. The world's 963 MB of meshes were
also built before the materials, so they sat beside the maps while those
went up.

The change: the world takes the registry (every world upload prepares its
own first), each material is dropped once its image is bound, and the meshes
are built after the materials. No frame differs.

### The figures

Remade textures at 2048, ten seconds of the replay, one run each:

| the machine's commit, above idle | warm-up build | the registry taken | each material let go, meshes after |
| --- | ---: | ---: | ---: |
| the load's peak | 6.73 GB | 6.98 GB | 5.02 GB |
| in flight | 6.73 GB | 4.95 GB | 4.73 GB |

So the client costs the machine about 1.7 GB less at the load's peak, and
2.0 GB less for the whole flight. Taking the registry alone moved only what
follows the peak. Every self-test frame of the full 70-second replay is
identical in RGB to the warm-up build's (13 frames, 0 pixels; a control pair
of different frames differs by 11 million), and all 70 replay checkpoints
match.

### What is left

- **The client's GPU memory**, 3.92 GB at 2048, is now the largest part,
  and Windows charges all of it to commit. The remade maps are uncompressed
  (1,344 MiB). Block compression (BC7) would cut them to about a quarter,
  but it changes pixels, so it is the owner's decision. The world's vertex
  buffer is 963 MB of 100-byte corners, three to a face and none shared.
  The audit's finding 3 has a leaner form that leaves pixels alone, but it
  is a redesign.
- **The CPU side at the peak**, about 2.3 GB, has not been broken down.

## The material maps as BC7

Commit `85d2a74d` (ADR 0047 decision 10, the owner's answer to its
question 7), off by default while the look was judged; on by default
since the owner judged it from the review images, the same day.
`MERCS_TEXTURE_COMPRESSION=off` restores the uncompressed maps.

### The encoder, measured first

`block_compression` 0.10's CPU BC7 on the remade Catapult's 2048 maps,
level 0, 16 threads; PSNR against the source:

| preset | time | albedo | normal | ORM |
| --- | ---: | ---: | ---: | ---: |
| opaque ultra fast | 30 ms | 50.7 dB | 34.2 dB | 32.5 dB |
| opaque very fast | 0.5 s | 52.0 dB | 40.5 dB | 40.9 dB |
| opaque basic | 1.8 s | 52.9 dB | 42.2 dB | 42.9 dB |

"Very fast" is the one used: six points better than "ultra fast" on the
data maps, at a time a disk cache pays once.

### Memory

Remade textures at 2048, ten seconds of the stereo replay, `commit_trace.ps1`:

| the machine's commit, above idle | uncompressed (`316cce08`) | BC7, first load | BC7, cached |
| --- | ---: | ---: | ---: |
| the load's peak | 5.02 GB | 4.50 GB | 4.12 GB |
| in flight | 4.73 GB | 3.48 GB | 3.42 GB |
| the client's GPU memory in flight | 3.92 GB | 2.48 GB | 2.48 GB |

The maps are 336 MiB in place of 1,343. The first load encodes 57 maps in
41 s (6 more were byte-identical to maps already encoded); a cached load
reads all 63 and encodes none.

### The look

The full 70-second replay's 13 self-test frames, every checkpoint matched:

- **Lever off against `316cce08`: 0 pixels in all 13.** The change does
  nothing until it is asked for.
- **Lever off against on:** only the GPU world's frames change. The
  software renderer's, the cockpit's screens and the menus are identical,
  as they should be.

| frame | pixels changed | mean | worst | PSNR |
| --- | ---: | ---: | ---: | ---: |
| chase | 40.6% | 0.63 | 84 | 45.1 dB |
| cockpit | 15.1% | 0.21 | 31 | 51.2 dB |
| cockpit, pitched down | 33.1% | 0.63 | 113 | 42.5 dB |
| the shell's spike | 10.5% | 0.14 | 31 | 53.2 dB |

At 1:1 the region of each frame with the most difference shows no visible
change; the difference, amplified eight times, is a fine speckle over the
gravel's highlights. The crops and side-by-sides are in
`bc7-trial\review\` under the evidence folder; the owner judges the look in
flight.

Evidence: `<lane-scratch>\load-settle-2026-10-11\`, holding each run's
log, each sampled series (`*.commit.csv`), and the scripts that drove them
(`load_peak.ps1`, `commit_trace.ps1`); the BC7 trial's frames, crops and
scripts are in its `bc7-trial\` folder.
