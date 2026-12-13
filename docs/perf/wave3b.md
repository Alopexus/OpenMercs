# Wave 3B performance figures

Machine: AMD Ryzen 7 5800X 8-Core Processor, 32 GiB RAM, 16 logical CPUs; GPU/driver: NVIDIA GeForce RTX 3090, 596.36, 3, 350.00 W.

0 of twenty blocks met the unchanged 5% quiet criterion. The remaining 20 are explicitly qualified background-load figures, authorized by the owner after closing Discord while retaining VS Code and Notepad. Compiler activity still invalidates a block. All blocks have two parts runs, two frame runs and one hold-off run; all replay checkpoints matched. Search remained Disabled/Stopped with no guard intervention during each block.

GPU mean and p95 are averages of the two independent frame-run means and p95s, not a pooled percentile. CPU compose and whole-frame figures come from the hold-off run. These are offscreen fixed-flight measurements, not displayed frame rate or real-headset latency.

Stereo uses two views of 2016x2240 in a 4032x2240 frame. Full content uses remade world textures, verified SIG2 models and props; ground-on recordings contain the nine remade collision sheets. The explicit CPU diagnostic draws archive world faces and is not a visual-equivalence comparison.

All blocks use the standard SIG2 Catapult flight, original sky and sRGB lighting. Classic presentation holds Enhanced gameplay rules for matched opportunities; classic-rules uses its own recorded Classic-rules script. Full-content textures are 2048 with the explicit package roots recorded in the evidence.

Original-content Stage A/final pairs isolate integrated changes with matching requested content. Ground-on and ground-off geometry can change trajectory; do not interpret their difference as a pure rendering-cost delta. LoD-off is a separate diagnostic.

Background-load figures may include contention and are not quiet acceptance figures. GPU repeat spread is the difference between the two run means divided by their average; large spread weakens any comparison. These samples do not establish statistical significance. Review raw repeated-run evidence before interpreting small differences. Rejected attempts are excluded and retained in coordinator scratch.

Renderer-error reports: 0; crash retries: 0. Instrument glyph-atlas reset notices: 210, retained separately from errors. Matched original-world Stage-A/final notice counts agree: True.

Whole-frame spikes are retained, not hidden by the percentiles. Largest case (final-full-on / enhanced / 2016x2240): 4200 frames: median 8.2 ms, p95 10.6, p99 12.4, worst 451.6; 4 over 16.7 ms (0.1%); worst at frames 0 (452 ms), 2506 (19 ms), 2 (19 ms), 1434 (18 ms), 2525 (14 ms).

The LoD control measured GPU means 4.303ms with LoD enabled and 4.593ms disabled. The disabled block had higher background load and 4.6% GPU repeat spread; this does not establish a clean causal speedup. Collision recordings are identical.

| Configuration | GPU mean ms | GPU p95 ms | CPU compose ms | Whole median ms | Whole p95 ms | Background CPU range | Condition | GPU repeat spread |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| final-cpu-diagnostic / enhanced / 3840x2160 | 2.168 | 2.655 | 7.560 | 7.800 | 10.600 | 7.1-9.0% | background-load | 0.0% |
| final-full-off / enhanced / 2016x2240 | 2.176 | 2.821 | 4.150 | 4.100 | 5.500 | 7.6-10.7% | background-load | 2.0% |
| final-full-off / enhanced / 3840x2160 | 3.569 | 4.280 | 5.480 | 5.500 | 6.700 | 7.5-10.2% | background-load | 1.1% |
| final-full-on / enhanced / 2016x2240 | 2.803 | 3.370 | 7.860 | 8.200 | 10.600 | 6.9-9.1% | background-load | 0.5% |
| final-full-on / enhanced / 3840x2160 | 4.303 | 5.046 | 8.630 | 8.900 | 11.500 | 6.5-10.2% | background-load | 0.3% |
| final-lod-off / enhanced / 3840x2160 | 4.593 | 5.571 | 9.790 | 10.000 | 13.500 | 8.9-14.1% | background-load | 4.6% |
| final-original / classic / 2016x2240 | 1.156 | 1.524 | 1.910 | 1.900 | 2.900 | 6.8-10.2% | background-load | 1.6% |
| final-original / classic / 3840x2160 | 1.776 | 2.231 | 2.540 | 2.600 | 3.700 | 5.9-10.4% | background-load | 0.3% |
| final-original / classic-rules / 2016x2240 | 1.147 | 1.502 | 1.820 | 1.800 | 2.700 | 5.5-8.9% | background-load | 0.6% |
| final-original / classic-rules / 3840x2160 | 1.760 | 2.188 | 2.450 | 2.500 | 3.500 | 7.6-11.0% | background-load | 0.5% |
| final-original / enhanced / 2016x2240 | 1.466 | 1.867 | 3.630 | 3.600 | 4.700 | 7.2-10.4% | background-load | 0.6% |
| final-original / enhanced / 3840x2160 | 2.171 | 2.688 | 3.800 | 3.800 | 4.900 | 7.3-10.8% | background-load | 0.8% |
| final-stereo-off / enhanced / 2016x2240 | 3.899 | 4.878 | 5.800 | 5.900 | 7.100 | 7.2-9.9% | background-load | 0.5% |
| final-stereo-on / enhanced / 2016x2240 | 5.211 | 6.163 | 9.410 | 9.600 | 12.300 | 7.3-9.4% | background-load | 0.1% |
| stage-a-original / classic / 2016x2240 | 1.161 | 1.535 | 1.910 | 1.900 | 2.900 | 6.7-9.1% | background-load | 1.7% |
| stage-a-original / classic / 3840x2160 | 1.773 | 2.228 | 2.530 | 2.500 | 3.700 | 6.9-10.2% | background-load | 0.9% |
| stage-a-original / classic-rules / 2016x2240 | 1.136 | 1.464 | 1.830 | 1.900 | 2.800 | 4.9-10.7% | background-load | 0.1% |
| stage-a-original / classic-rules / 3840x2160 | 1.753 | 2.130 | 2.440 | 2.400 | 3.500 | 5.9-7.6% | background-load | 1.1% |
| stage-a-original / enhanced / 2016x2240 | 1.440 | 1.848 | 3.530 | 3.600 | 4.600 | 6.6-11.1% | background-load | 0.3% |
| stage-a-original / enhanced / 3840x2160 | 2.125 | 2.648 | 3.780 | 3.800 | 4.900 | 7.1-11.7% | background-load | 0.1% |

## Final versus Stage A

Percent change; negative is lower time.

| Original-content final vs Stage A | GPU mean change % | GPU p95 change % | CPU compose change % | Whole median change % | Whole p95 change % |
| --- | --- | --- | --- | --- | --- |
| classic / 2016x2240 | -0.4% | -0.7% | +0.0% | +0.0% | +0.0% |
| classic / 3840x2160 | +0.2% | +0.2% | +0.4% | +4.0% | +0.0% |
| classic-rules / 2016x2240 | +0.9% | +2.6% | -0.5% | -5.3% | -3.6% |
| classic-rules / 3840x2160 | +0.3% | +2.7% | +0.4% | +4.2% | +0.0% |
| enhanced / 2016x2240 | +1.8% | +1.0% | +2.8% | +0.0% | +2.2% |
| enhanced / 3840x2160 | +2.2% | +1.5% | +0.5% | +0.0% | +0.0% |


## Evidence and interpretation

Completed 2026-10-05 (Australia/Sydney). Twenty blocks, one hundred measured
replays, 7,000 matching checkpoints, zero renderer-error reports and zero crash
retries. All five freshly recorded ground-on flights match G5's complete file
SHA256 `27c98a4b6411da32404527162dfc428b60344e7b10b1539a97d08b0aaa727505`.

Frozen Stage A: source `11e3dafb`, executable SHA256
`169B1F3262D5216FC1FB16A8DBB87A0B09D80F75CD3B44286CFEB59140380A05`.
Frozen final: source `9e3415b0`, executable SHA256
`D1A92CB8CD4ADE86441677E60E8BC4B14466984CFEAD1D13ABD52013796B6349`.
Later integration commits change tests, tools or documentation, not this runtime.

Portable evidence: `<lane-scratch>/scratch-coordinator-3b/performance-final-2`;
320 hashed source files include every measured CSV/log, flights, summaries and
pre/post/acceptance records. Rejected early attempts remain outside this bundle.
The baseline's short SHA labels are checked against the full pinned acceptance
hashes; the first assembly refused that format mismatch before it was corrected.

The original-world Enhanced GPU means are about 2% above Stage A, with whole-frame
results near the controls at reported precision. Classic GPU differences are
smaller. No statistical significance is claimed under this background load.
Full-content relief-on CPU gather averages 2.47ms at 4K, versus 0.34ms with relief
off; this is a useful follow-up measurement, not an isolated cause attribution.
First-frame stalls and occasional later spikes remain. Actual headset acceptance
and the owner's visual choices are still required.
