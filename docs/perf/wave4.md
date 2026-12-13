# Wave 4 performance figures

Taken 2026-10-06 with `tools/world-review/quiet_wave4.py`, seven blocks driven by
`scratch-coordinator-4/kit/quiet_run.sh` and summarised by
`tools/world-review/summarize_wave4_perf.py`. The machine is unchanged from
wave 3: AMD Ryzen 7 5800X, 32 GiB, RTX 3090, driver 596.36.

**Every block is a background-load figure, none is quiet.** All seven are
valid:
- the client exited 0, with no renderer errors or retries;
- every replay checkpoint matched;
- props were drawn;
- Windows Search was Stopped and Disabled before and after;
- no compiler or other client ran.

Others' CPU went above the unchanged 5% quiet criterion somewhere in each
block (ranges below), with the owner's applications still open. The owner
had closed what he could and left the machine. Three blocks passed their
idle gate as quiet and only went over 5% during the runs. The harness
rejected those three without the background-load allowance, and they are
labelled here by the same rule as the others. Compiler activity would
invalidate a block; none was seen.

These are offscreen fixed-flight figures of the standard SIG2 Catapult run,
not displayed frame rate or headset latency. Headset figures from the owner's
flights are in the N01b record. GPU mean
and p95 are the two frame runs' frame span. CPU compose and whole frame are
from the hold-off run, as in [wave 3](wave3b.md).

| Block | Resolution | GPU mean ms | GPU p95 ms | CPU compose ms | Whole median ms | Whole p95 ms | Others CPU | Condition | GPU repeat spread |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| w3-stereo-on | 2364x2364 x2 | 5.781 | 6.957 | 10.24 | 10.4 | 13.5 | 5.0-10.5% | background-load | 0.8% |
| w4-stereo-on | 2364x2364 x2 | 8.373 | 10.872 | 11.13 | 11.8 | 15.2 | 4.9-11.1% | background-load | 0.3% |
| w4-stereo-on-draped | 2364x2364 x2 | 5.900 | 7.050 | 8.42 | 8.8 | 11.6 | 4.2-11.0% | background-load | 0.4% |
| w3-full-on-4k | 3840x2160 | 4.018 | 4.666 | 8.57 | 8.8 | 11.5 | 4.8-6.0% | background-load | 0.5% |
| w4-full-on-4k | 3840x2160 | 6.397 | 7.542 | 9.28 | 9.9 | 12.4 | 4.9-11.3% | background-load | 0.1% |
| w3-original-classic-4k | 3840x2160 | 1.649 | 1.986 | 2.52 | 2.5 | 3.7 | 4.8-16.1% | background-load | 0.1% |
| w4-original-classic-4k | 3840x2160 | 1.659 | 1.993 | 2.52 | 2.5 | 3.6 | 4.5-5.3% | background-load | 0.4% |

## What the blocks compare

- **Builds.**
  - w3: the reviewed wave 3 build `head-wave3b-final.exe`, SHA256 `D1A92CB8...6349`.
  - w4: the final wave 4 build `head-wave4-final.exe`, code `fb01f1b5`, SHA256
    `A9EBB4FFDFC2759040EAA189DB2E538201D4F5FFE9DF524AFB2A30456FCF2AD5`.
- **Content, pinned identically.** Remade assets, textures and Mechs, props
  on, the original sky, authored scene lights and sRGB light. Full content
  uses the reviewed 19 packages, and "full-on" runs at ground detail 1.
- **Each build at its own defaults otherwise.**
  - w3 takes wave 3's review settings: fog x1.5 and dither transitions.
  - w4 takes wave 4's: fog to 1.25 km on the smooth curve with the far
    raised to meet it, relief recipe 3, morphing props at 1.3x, the horizon
    fog band, and modern shadows.
  - The draped block is w4 with `MERCS_SHADOWS=draped`.
- **Stereo** is two views of 2364x2364 in one 4728x2364 frame: the owner's
  headset's recommended eye. Wave 3's own figures used 2016x2240.
- **Classic** is original content under the Classic preset.

## Reading

- **Classic is unchanged.** At 4K, 1.659 against 1.649 ms GPU mean, with the
  same CPU and whole frame, inside the blocks' repeat spread.
- **Modern shadows are wave 4's GPU cost.** At 2364x2364 per eye:
  - wave 4 against wave 3: +2.59 ms GPU mean, +3.92 p95;
  - wave 4 with draped shadows: +0.12 mean, +0.09 p95 over wave 3, for all
    of its other content (longer fog and far, recipe 3 relief, larger
    morphing props, the fog band).
  - At 4K, modern shadows account for most of the +2.38 ms.
  - The owner's headset flights agree: about 2.7 ms, 1.2 for the map and 1.5
    for the world's receivers.
- **N08's CPU work holds.** CPU compose is 8.42 ms with draped shadows
  against wave 3's 10.24 ms at the same eye size. Modern shadows add back
  2.7 ms of CPU (11.13): the casters and their recording.
- **Spikes are kept, not hidden.** Every full-content block has a worst
  whole frame of 615-740 ms, its first frame, as in wave 3 (452 ms then).
  Classic's worst is 25 ms.
- **Against the headset target.** The plan proposes an app GPU p95 at or
  under 9 ms. w4-stereo-on is at 10.87 ms p95 and the draped control at
  7.05. N19 brings the modern shadows' cost down. Headset acceptance follows
  it.

Evidence: `<lane-scratch>\quiet-wave4\`, with each block's folder,
preflight, postflight and acceptance JSON, `run.log` and `summary.md`.
