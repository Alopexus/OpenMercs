# The VR frame budget (N08)

Task N08 of the next-phase plan:
where a headset frame's time goes, and the first two measured
corrections. The design and the levers are in
[ADR 0046, section 16](../decisions/0046-vr-through-openxr.md).

**Every figure on this page is a background-load engineering figure**,
taken on the stand-in (`MERCS_VR=stand-in`, 2364x2364 an eye, 90 Hz, the
owner's machine with other work running). None is a quiet figure and none
is an acceptance figure. Quiet figures and the headset flight are the
coordinator's, at the end of wave 4.

## What the owner's flight already says

The owner's wave 3 log
(`<lane-scratch>/scratch-owner-review/vr-20261005-024756-cca444/remade/stdout.log`)
prints a line every five seconds. In 41 of its 47 lines the runtime's
predicted display period is 22.22 ms: SteamVR ran that flight at 45 Hz,
showing each frame twice. The client's work from the wait's return to
the frame handed back was 12 to 18 ms a frame (at 90 Hz the whole stereo
frame has 11.11). Missed periods, reprojected, are N07's leading
hypothesis for the jitter; this log supports it for the frame rate. The
headset trace of N01b is still needed for the poses.

## The instrument

`MERCS_GPU_TIMERS=parts` with `MERCS_VR_TRACE=<file>` (launcher:
`-GpuTimers parts -VrTrace on`). `vr_trace_report.py <trace>` gives
`frame_budget`:

| Field | Meaning |
| --- | --- |
| `cpu_wall_clock_ms.*` | the CPU between the trace's moments: the wait, the steps, the composition (`compose_to_composed`), the window's present, the hand-back |
| `cpu_composition_ms.*` | the composition's phases (`FrameProfile`): `gather`, `lit`, `cockpit`, `hud` and the rest; and the device passes' `pass_uploads`, `pass_record`, `pass_submit` |
| `gpu_busy_ms` | the GPU's time on the frame: its span less the gaps in which it waited for the CPU |
| `gpu_work_span_ms` | the frame's first submission to its last, gaps included |
| `gpu_span_ms` | the frame's start mark to its last submission |
| `gpu_rows_ms.*` | each row's mean and p95, and `eye0_mean`/`eye1_mean` where a stereo frame's pass drew one eye's rectangle |
| `gpu_frames_busy_over_the_period`, `..._over_9ms` | counts |

The pacing section (N07's) gives `frames_whose_work_exceeded_the_period`
and `frames_after_a_skipped_period`.

## Attribution, before the corrections

sig2scn1, the remade Catapult, the reviewed packages
(`scratch-w5b/batch-01/packages`), dressing on, ground detail 1, GPU
world renderer, `MERCS_VR_HEAD=sway`, 30 s, the first 300 frames left out.
Means over about 2,200 frames (`ab-2-relief-1`, variant A).

| Where | ms a frame |
| --- | --- |
| CPU: composition, p50 / p95 / p99 | 7.7 / 10.9 / 12.6 |
| of which the status HUD (`hud`) | 2.6 |
| of which `gather` (the world's lists, the Mechs' draped shadows) | 2.5 |
| of which `cockpit` (the instruments' update 1.1, two passes' encoding 0.4) | 1.7 |
| of which `lit` | 0.9 |
| CPU: wait's return to handed back, p50 / p99 | 8.3 / 13.5 |
| GPU busy, p50 / p95 | 4.6 / 5.2 |
| of which the world, eye 0 / eye 1 | 1.4 / 1.4 |
| of which the interior's lit opaque pass, eye 0 / eye 1 | 0.7 / 0.7 |
| of which glass, glow, shadow tiles, HUD, dash | about 0.4 together |
| of which the eyes' copy / the window mirror | 0.07 / 0.03 |
| GPU span, p50 / p95 / p99 | 9.1 / 11.5 / 13.1 |
| frames whose work outran 11.11 ms | about 140 of 2,270 |

The GPU idles about half its span waiting for the CPU. Two CPU costs
were duplicated or misplaced work, found by timing inside the phases:

- **The draped shadows' support queries**: 2.1 of `gather`'s 2.5 ms.
  With ground detail on, the remade terrain sheets put 1.38 million
  triangles into the support's 48 by 48 index; a query walks some 480
  candidates (most in the index's `everywhere` list), and each of eleven
  Mechs asks 81. With ground detail off the same queries cost 0.04 ms.
- **The status HUD laid out twice**: 1.0 ms an eye for the same canvas.

## After the corrections

Interleaved A (both control levers off) and B (the defaults), three
runs each, same window (`ab-2-relief-1`):

| | A p50 | A p95 | A p99 | B p50 | B p95 | B p99 |
| --- | --- | --- | --- | --- | --- | --- |
| CPU composition | 7.4-7.8 | 10.6-11.1 | 12.3-12.9 | 4.6-4.8 | 6.2-6.4 | 7.1-7.5 |
| CPU wait to handed back | 8.0-8.4 | 11.4-11.9 | 13.3-13.7 | 5.2-5.4 | 6.9-7.1 | 7.9-8.8 |
| GPU busy | 4.6 | 5.2 | 5.3-5.5 | 4.6 | 5.2 | 5.3-5.5 |
| GPU span | 9.0-9.2 | 11.1-11.6 | 12.7-13.3 | 7.0-7.1 | 8.9-9.0 | 9.3-9.5 |
| frames over the period | 132-151 | | | 4-6 | | |

Ground detail off (`ab-3-relief-off`; no remade sheets in the support,
so only the HUD's correction applies):

| | A p50 | A p95 | A p99 | B p50 | B p95 | B p99 |
| --- | --- | --- | --- | --- | --- | --- |
| CPU composition | 5.3-5.5 | 6.9-7.6 | 7.7-9.0 | 4.4-4.5 | 5.8-6.1 | 6.4-7.0 |
| CPU wait to handed back | 5.7-5.9 | 7.7-8.8 | 10.1-13.1 | 4.8-4.9 | 6.3-7.1 | 7.0-10.8 |
| GPU busy | 3.5-3.6 | 3.8-4.0 | 4.0-4.2 | 3.4-3.6 | 3.8-3.9 | 4.0-4.3 |
| GPU work span | 3.9 | 4.4-4.9 | 5.1-5.9 | 3.8-4.0 | 4.3-4.5 | 4.7-4.8 |
| GPU span | 5.9-6.0 | 7.4-8.2 | 8.1-9.3 | 5.9 | 7.3-7.5 | 7.9-8.0 |
| frames over the period | 8-35 | | | 0-20 | | |

The frozen reviewed build (`head-wave3b-final.exe`) against this
branch's, interleaved, no trace and no timers, ground detail on, the
client's own five-second lines (`frozen-vs-head-relief-1`): wait to
handed back 7.4-7.6 ms against 4.7-5.5 ms in the two quieter rounds,
8.2-10.0 against 5.2-9.1 in the round under 18-19% CPU load.

## What is left, measured

- the cockpit instruments' update, once a frame: about 1.1 ms CPU;
- the status HUD's one layout: about 1.0 ms CPU;
- the stage's lit faces for two eyes: 0.8 ms CPU;
- the device passes' recording and submission: about 0.4 ms CPU;
- the GPU's world (2.8 ms) and interior lit pass (1.4 ms), per eye by
  nature;
- the simulation's own support queries walk the same coarse index under
  the remade sheets.
