# The standard run: the performance baseline

Task B3 of the Enhanced world and VR plan.
Every stream that could cost frame time reports this run against the figures
below. F3 is the first to do so.

## What the run is

It is one scripted Catapult flight on `sig2scn1`, seventy seconds long
(`crates/mercs-client/src/standard_run.rs`). Nobody can fly it now, so a
script flies it:

- 0 to 9 s: the reactor's start-up, since a mission opens powered down;
- 9 to 22 s: a walk straight ahead, then a turn left at a walk;
- 22 to 30 s: the torso swept right, left and right again across the world
  (the twist is a rate, so a second of it reaches the stop);
- 31 to 42 s: the nearest hostile targeted, then the first weapon fired in
  bursts and the second while turning right at full throttle;
- 43 to 51 s: looking up, left, down, right and level again;
- 51 to 58 s: the third weapon fired in bursts on a gentle left turn;
- 58 to 62 s: backing off at half throttle;
- 62 to 70 s: standing still and looking round.

The script fires 20 shots, and the Catapult is alive at the end.

`--record-standard-run <file>` steps the script with no window and writes an
ordinary recorded flight (`flight_record`). Its frames are the self-test's:
sixty a second of 16,667 µs each. So a profiled replay steps exactly what was
recorded and ends on the recording's last tick (12,741).

`--selftest sig2scn1 --replay <file>` replays the flight with the self-test.
Under a replay the self-test leaves the simulation to the recording:

- it selects no weapon, powers nothing up and takes no lock;
- it hands the effects no viewer of its own;
- it draws the reactor's start-up;
- it runs as long as the flight unless `MERCS_SELFTEST_SECONDS` says otherwise.

With `MERCS_SELFTEST_PROFILE`, the self-test composes the cockpit view of
every frame offscreen at `MERCS_RESOLUTION` and reports B1's per-pass GPU
timers and the CPU's phases (project notes, the profile). The
replay's last line says whether every checkpoint matched.

**Why the self-test and not the window.** A window cannot be 3840×2160 or
2016×2240 on an arbitrary monitor. A window's frames also follow the
presentation clock, so two runs would not draw the same frames. Under the
self-test every run draws the same 4,200 frames at the same ticks.

### The recordings

The recordings are committed in `tools/perf/standard-run/`. They use the
client's own format and hold no archive data. Each is about 45 KB.

| file | sha256 | checkpoints |
| --- | --- | ---: |
| `classic.flight.json` | `30e72be1a523dc477a8681473a9fb51611095c491f3b32bbc2bb4e8ee264f27e` | 70 |
| `enhanced.flight.json` | `cfce06cfb9ae4800602d9fee1df1b7c9ce141309b6ee4678f216c613af2cfb93` | 70 |
| `classic-rules.flight.json` | `80502bf0dc37e47da0df77505dd3ae268f880d84829c65255384b42362ad7fe7` | 70 |
| `lut4scn1-classic-rules.flight.json` | `150bfc8474b0de85a996f4a2282eb57a5fa33a18fe96e78739429a9385956ac7` | 70 |
| `bet1scn1-classic-rules.flight.json` | `dd11e9b8b1f927a407b5841774855b1c6ef0522111127f3f5d086778550469cc` | 70 |

The last three are the Classic-rules run (below); `lut4scn1`'s and
`bet1scn1`'s Classic and Enhanced recordings are F3's.

A replay pins the ruleset the flight was recorded under, including its
presentation. That is why each preset has its own recording.

**The rules are Enhanced in both recordings; only the presentation differs.**
B1's Classic preset also sets the ruleset's levers (durability, leg loss,
facing, convergence, the AI's line of fire and wrecks, flyers, the reticle,
the pan). Under the Classic durability the scripted Catapult is destroyed
25 s in, and the rest of the run would measure a wreck. With the rules held
at Enhanced, the two recordings have the same actions and the same 70
checkpoint hashes. So the Classic and Enhanced columns are one flight drawn
two ways. Their recorded eyes differ slightly, because the Classic view
pitch is level.

### The Classic-rules run (B3c, 2026-10-03)

The owner's answer to wave 1's Q13 was to add a run under the Classic rules.
It is a third preset in `baseline.py`, `classic-rules`: B1's Classic preset
whole, the rules' levers and the presentation's, so it is the Classic
presentation over the Classic rules. Its Catapult flies its own script,
`standard_run::CLASSIC_RULES_LEGS`, recorded with
`MERCS_STANDARD_RUN_SCRIPT=classic-rules` (which `baseline.py record` sets).

**Why a script of its own.** The standard script's first walk, from 9 to
16 s, leads west on `sig2scn1`, toward the map's hostiles. Two pairs of
Mechs (groups 6 and 7) stand still about 160 m north-west of the spawn, and
a third (group 1) sets off toward the player 21 s in, from 310 m west. Under
the Classic rules the armour is the authored amount, not doubled. Three hits
from the west, all on the rear, destroyed the Catapult at tick 4,628
(25.4 s), about 100 m from the standing pairs, before it had fired a shot:
the last one breached the centre torso and took both side torsos and arms
with it. On `lut4scn1` and `bet1scn1` the standard script lives under the
Classic rules; only `sig2scn1` needed the change.

**What changed: three turns, so the walk heads east, away from them.** A
turn at full throttle is about 90° a second.
- 9 to 11 s: the walk opens with a half turn right, then goes straight.
- 16 to 22 s: the left turn is one circle (4 s), then 2 s straight. The
  standard's six seconds are one and a half circles, which end facing back.
- 37 to 43 s: the right turn while firing is one circle (4 s), then
  straight, for the same reason.

Everything else is the standard script's, at the same seconds: the start-up,
the torso's sweeps, the three weapons in bursts, the looks up and down, the
reverse, the look round standing still, and the same seven keys. The unit
test `the_classic_rules_script_differs_only_in_three_turns` holds the two
scripts to that.

**What it records.** On `sig2scn1` the Catapult ends with 229 of its 264
points. The fire from the west between 24 and 31 s, from 260 to 300 m,
breaches the centre torso's rear (structure 21 to 18), and nothing reaches
it after that. On `lut4scn1` and `bet1scn1` it ends untouched. Each run
fires 36 shots. Every recording has 70 checkpoints and the Catapult alive at
the end. `--record-standard-run` prints the armour, the structure and the
nearest other group's standing Mech every ten seconds, and ends on whether
the Catapult is alive. `record` refuses a recording whose Catapult was
destroyed. The client refuses to record the Classic-rules script under any
rules but the Classic ones, and refuses a script name it does not know.

These are not one flight drawn two ways, as the other two presets are. The
column measures another flight under other rules, on the same maps over the
same seventy seconds. Compare it with itself across builds, not with the
Classic column.

**To regenerate them**, run this from the project root with `MERCS_PRJ` set:

    python tools/perf/baseline.py record --exe <mercs-client.exe> --out <new folder>

The same build writes the same bytes. Two further recordings from 3f8f064's
build, and one from B1's build with the hook, were identical to the
committed files. B3c's build, with the script lever added, recorded all six
Classic and Enhanced flights on the three maps byte for byte as committed.
`record --scene <map>` records all three presets on a map; `--presets`
narrows it.

**When a replay drifts**, the simulation has changed since the recording, and
the figures fly a different flight. The script then exits 2 and the summary
says DRIFTED. Record the flights again with the new build, and say so beside
the figures. The ignored test
`standard_run::tests::the_committed_standard_runs_replay_to_every_checkpoint`
checks that the committed recordings still replay at a commit. A control
recording with the second weapon's selection removed drifted at 38 s, as it
must. It covers the Classic-rules recordings too: their ruleset must decode
as the Classic rules and presentation (the remade Mechs aside), and the
Catapult must be alive at the end. A control that put the standard script's
Classic-rules recording, whose Catapult dies, in place of
`classic-rules.flight.json` failed it on "sig2scn1 classic-rules: alive at
the end".

## How to run it

From the project root, with `MERCS_PRJ` set:

    python tools/perf/baseline.py run --exe <mercs-client.exe> --out <new folder> --label "<commit>"

It takes the build to measure as an argument. Any commit that carries the hook
can be measured: 53e2822 and 3f8f064, or their cherry-picks onto an older
commit, as was done for B1 below.

For each resolution (3840×2160, and 2016×2240, the per-eye size B1 and B2
used) and each preset (Classic, Enhanced and, since B3c, Classic rules), the
script runs:

- the profile's `parts` and `frame` levels alternately, `--repeats` times each
  (2 by default), with the hold on;
- one run with the hold off, for the CPU's phases and the whole frames.

This is what `tools/profile/gpu_passes.py` does, with its parsers.

The environment belongs to the script. Every inherited `MERCS_` variable is
dropped, then these are set:

- `MERCS_MECHS=remade`, `MERCS_RENDERER=hardware`, `MERCS_RESOLUTION` and
  `MERCS_SELFTEST_PROFILE`;
- for Enhanced: `MERCS_TEXTURE_FILTER=linear` and `MERCS_ENHANCED_HUD=1`;
- for Classic: `MERCS_TEXTURE_FILTER=nearest`, `MERCS_FADES=lookup`,
  `MERCS_EIGHT_BIT=1`, `MERCS_DAMAGE_SHADE=classic`,
  `MERCS_EFFECT_DEPTH=classic`, `MERCS_DEATH_CARD=classic`,
  `MERCS_CORNER_MARKS=classic`, `MERCS_VIEW_PITCH=level` and
  `MERCS_ENHANCED_HUD=0`;
- for Classic rules: the Classic preset's levers above and the rules'
  (`MERCS_DURABILITY=1`, and `classic` for `MERCS_LEG_LOSS`,
  `MERCS_ARMOUR_FACING`, `MERCS_CONVERGENCE`, `MERCS_AI_LINE_OF_FIRE`,
  `MERCS_AI_WRECKS`, `MERCS_FLYERS`, `MERCS_RETICLE` and
  `MERCS_AUDIO_PAN`).

A self-test reads no `graphics.json`, so nothing on the machine changes these
settings.

It writes these files into `--out`, which must not exist yet:

- `summary.md`, with a headline table and every GPU row;
- `summary.json`;
- every run's log and per-frame CSV.

`python tools/perf/baseline.py compare <before>/summary.json <after>/summary.json`
prints the headline figures side by side, with their change.

**Load.** The script samples the machine's CPU once a second while each run
lasts, with the client's own share taken out. Every ten seconds it lists
cargo, rustc, the linker, Blender and any other client. A run is marked
"under load" if a build is going (cargo, rustc or the linker), or if more
than 5% of the machine is busy outside the client. An open Blender or
another client counts only by the CPU it uses. A run that exits with an access violation (0xC0000005, which B2
saw now and then) is retried up to twice, and the retries are counted.

**Ground detail on and off.** The plan asks every task, from G3 on, to measure
both. `GROUND_DETAIL` in `baseline.py` holds `off`, the original's flat floor
and every preset's default, and `on`, the ground relief at its starting
strength (`MERCS_RELIEF=1`, G3, [ADR 0048](../decisions/0048-ground-relief.md)).
The relief is a `Rules` field, so it is recorded in a flight and pinned on
replay. Ground detail on therefore has its own recordings
(`record --ground-detail on`, committed as `<preset>-ground-on.flight.json`;
G3 recorded `classic` and `enhanced`, and `classic-rules` has none yet).
Ground detail off must go on replaying the committed ones; if it does not,
the soak fingerprint has moved as well.

**Other maps, and the world renderer** (F3, 2026-10-03):

- `record --scene <map>` flies the same script on another map
  (`MERCS_STANDARD_RUN_SCENE`). Its flights are named
  `<map>-<preset>.flight.json`; `lut4scn1`'s and `bet1scn1`'s are committed.
  `run --scene <map>` replays them, and checks that each flight names that
  map.
- `run --world-renderer cpu|gpu` sets `MERCS_WORLD_RENDERER` for every run
  and checks the client's own line that the world was made resident.
  Without it, the build's default draws the world.
- F3's figures are in [world-renderer.md](world-renderer.md).

## The machine

- **CPU:** AMD Ryzen 7 5800X, 8 cores and 16 threads, 32 GB of RAM.
- **GPU:** NVIDIA GeForce RTX 3090, driver 596.36, power limit 350 W. It
  runs through `wgpu` 26 on Vulkan, with timestamps inside passes.
- **OS:** Windows 11 Pro 10.0.26200.

## The figures, quiet window (2026-10-03, the coordinator)

**These replace the figures under load below.** Taken at the end of wave 1
with no build or worker running; other processes (the desktop and an idle
Blender) used 5.3% to 9.9% of the machine, so every run reads "under load"
against the default threshold and was run with `--quiet-threshold 10`. Every
run matched all 70 of its recording's checkpoints, exited 0, and drew the
remade Catapult from its package (20 of 20 logs each).

**The builds.**
- **Before B2:** B1's 8f2cf12 with the hook (521c177), rebuilt by the
  coordinator in a worktree that is kept (`<worktrees>/b1-before`, build in
  `<worktrees>/target-b1before`).
- **After:** `enhanced-world` at 28848f7, the end of wave 1: B2's cockpit,
  and the world renderer at its default, the CPU stage.

The folder is `<imports-share>/remake/world/integration/quiet-perf-1/`:
`sig2-before-b1-rerun`, `sig2-after-head`, `sig2-compare-rerun.md`. (Its
`sig2-before-b1` is void: that exe was built in a worktree since removed, and
an exe finds the remade packages through its source tree's path, so it drew
the archive's Catapult. See *Reporting against it*.)

| configuration | GPU frame before / p95 | after / p95 | interior opaque before | after | CPU compose before | after | cockpit phase after | whole frame median / p95 before | after |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- | --- |
| Classic 3840×2160 | 5.201 / 6.122 | 1.508 / 1.845 | 4.648 | 0.886 | 6.55 | 2.92 | 0.76 | 6.5 / 8.5 | 2.9 / 4.1 |
| Enhanced 3840×2160 | 5.431 / 6.128 | 1.845 / 2.274 | 4.432 | 0.858 | 9.98 | 8.02 | 4.33 | 9.9 / 12.8 | 8.1 / 10.5 |
| Classic 2016×2240 | 3.043 / 3.603 | 0.960 / 1.200 | 2.623 | 0.552 | 4.33 | 2.41 | 0.74 | 4.4 / 5.7 | 2.4 / 3.4 |
| Enhanced 2016×2240 | 3.284 / 3.717 | 1.219 / 1.522 | 2.593 | 0.532 | 8.34 | 8.15 | 4.38 | 8.2 / 11.3 | 8.4 / 11.4 |

What it says, quietly:
- **B2 took two thirds off the GPU frame** at every size and preset: 1.5 to
  1.8 ms at 4K and 1.0 to 1.2 ms per eye.
- **Under Classic the CPU frame halves with it**, since the device's wait was
  the GPU's frame.
- **Under Enhanced the CPU's cockpit phase is now the frame**: 4.3 to 4.4 ms
  at any resolution, unchanged by B2 (the dash's screens redrawn every frame).
  Enhanced per eye did not get faster as a whole frame; that phase is what to
  cut next, and VR draws two views.

## The Classic-rules column (B3c, 2026-10-03, under load)

**Taken under heavy load; not yet a baseline.** Ten other workers were
building and running clients throughout: others used 21% to 80% of the
machine on average per run (up to 99.8%), with cargo and rustc seen in
every sig2scn1 run, and other clients shared the GPU. The Classic
column, run between them on the same build, reads three to twelve times its
quiet figure, so neither column here says what the Classic rules cost. They
record that the column runs: every run matched all 70 checkpoints, exited 0
with no retries, drew the remade Catapult from its package (18 of 18 logs),
and had no "glyph atlas filled" or "reported an error" line. The coordinator
should re-take the column in a quiet window.

**The build:** `enhanced-world` at 66e3720 with B3c's script lever (the
drawing code unchanged: 13 self-test frames identical in RGB to 66e3720's),
built in the kept worktree `<worktrees>/b3c`. One repeat of each level
(`--repeats 1`) to fit the load, so each GPU figure is one `parts` and one
`frame` run. The folders are under
`<imports-share>/remake/world/b3c/`:
`run-3-sig2-classic-rules`, `run-3-sig2-classic`, `run-3-lut4-classic-rules`
and `run-3-bet1-classic-rules`. (`run-1-sig2` is a full matrix stopped
unfinished; in `run-2-*` a client hung after its last frame and once at
start-up, with the GPU contended. Neither has a summary.)

| configuration | GPU frame / p95 | interior opaque | world fans | CPU compose | cockpit phase | steps | whole frame median / p95 | others' CPU |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | --- | --- |
| sig2scn1 Classic rules 3840×2160 | 4.809 / 6.835 | 1.372 | 0.292 | 7.39 | 1.27 | 0.37 | 7.4 / 10.4 | 49-80% |
| sig2scn1 Classic, same load, 3840×2160 | 8.753 / 24.12 | 3.068 | 0.730 | 8.94 | 1.24 | 0.34 | 7.2 / 19.9 | 41-64% |
| sig2scn1 Classic, quiet (above) | 1.508 / 1.845 | 0.886 | 0.195 | 2.92 | 0.76 | 0.21 | 2.9 / 4.1 | 5-10% |
| sig2scn1 Classic rules 2016×2240 | 2.862 / 3.937 | 1.578 | 0.339 | 9.14 | 1.78 | 0.51 | 6.6 / 23.9 | 61-79% |
| sig2scn1 Classic, same load, 2016×2240 | 12.11 / 27.03 | 2.243 | 0.422 | 10.49 | 1.59 | 0.45 | 8.4 / 25.5 | 30-74% |
| lut4scn1 Classic rules 3840×2160 | 13.49 / 34.31 | 4.080 | 0.924 | 21.57 | 1.37 | 0.43 | 21.5 / 35.8 | 45-50% |
| bet1scn1 Classic rules 3840×2160 | 13.95 / 33.24 | 3.676 | 0.779 | 18.82 | 1.14 | 0.26 | 18.4 / 35.5 | 21-44% |

The commands, from the worktree's root with `MERCS_PRJ` set:

    python tools/perf/baseline.py run --exe <worktrees>/target-b3c/b3c.exe --repeats 1 --presets classic-rules --out <run-3-sig2-classic-rules>
    python tools/perf/baseline.py run --exe <worktrees>/target-b3c/b3c.exe --repeats 1 --presets classic --out <run-3-sig2-classic>
    python tools/perf/baseline.py run --exe <worktrees>/target-b3c/b3c.exe --repeats 1 --scene lut4scn1 --presets classic-rules --resolutions 3840x2160 --out <run-3-lut4-classic-rules>

and the same for `bet1scn1`.

## The figures (2026-10-03, under load)

**Superseded by the quiet window above.** Kept for the record.

**Preliminary: these figures were taken under load.** Other workers' sessions
were running throughout:

- Blender processes through the first pass and B1's second;
- cargo and rustc builds during the first pass.

In the second pass, which the tables below quote, other processes used 7% to
23% of the machine during each run, and no build was seen. The script marks
every run "under load", because its threshold is 5%.

On this machine the desktop alone (editors, the other sessions' consoles)
may read near that threshold. The coordinator should first run the script
on a machine with nothing else going and note what "others" reads, then
re-run both builds and replace these tables.

**The builds.** Both have the standard run's hook:

- **Before B2:** B1's commit 8f2cf12, with the hook cherry-picked (4d7f522
  and 521c177, from 53e2822 and 3f8f064), built in a worktree of its own.
- **After B2:** B2's tip 8b07ca6 with the hook (53e2822 and 3f8f064).

Each build ran the full matrix twice:

| pass | build | folder on the share | minutes | others' CPU per run | builds seen |
| --- | --- | --- | ---: | --- | --- |
| first | B1 | `r1-b1-8f2cf12` | 36.3 | 16% to 97% | cargo and rustc in 5 of 20 runs |
| first | B2 | `r2-b2-8b07ca6` | 15.9 | 9% to 25% | none |
| second | B1 | `r3-b1-8f2cf12` | 20.7 | 8% to 23% | none |
| second | B2 | `r4-b2-8b07ca6` | 16.0 | 7% to 17% | none |

All four folders are under
`<imports-share>/remake/world/b3/`.

The GPU figures agree between the two passes to within 0.1 ms: 5.31 and
5.39 ms for B1, 1.56 and 1.54 for B2, at Classic 4K. The CPU figures do not
agree: B1's first pass at 4K ran at up to 97% load. The tables quote the
second pass.

Every one of the 80 runs matched all 70 of its recording's checkpoints, and
every run exited 0 with no retries. Each run's log had 0 lines saying
"reported an error". "glyph atlas filled" appeared 5 times per Enhanced
run at the per-eye size (25 per configuration) and once per Enhanced run at
4K (5), the same in both builds. B2 also saw it per eye, and it predates B2.

The commands were:

    python tools/perf/baseline.py run --exe <worktrees>/target-b/b3-b1/mercs-client.exe --out <imports-share>/remake/world/b3/r3-b1-8f2cf12 --label "B1, 8f2cf12 with the standard run's hook (4d7f522, 521c177), second pass"
    python tools/perf/baseline.py run --exe <worktrees>/target-b/b3-head/mercs-client.exe --out <imports-share>/remake/world/b3/r4-b2-8b07ca6 --label "B2, 8b07ca6 with the standard run's hook (53e2822, 3f8f064), second pass"
    python tools/perf/baseline.py compare <r3>/summary.json <r4>/summary.json

They used the defaults: 3840×2160 and 2016×2240, Classic and Enhanced, 2
repeats of each level, ground detail off. `MERCS_PRJ` was the install
tree's `MW2.PRJ`.

### The GPU's frame, milliseconds (mean of the `frame` runs, hold on)

| configuration | before B2 | p95 | after B2 | p95 | change |
| --- | ---: | ---: | ---: | ---: | ---: |
| Classic 3840×2160 | 5.385 | 6.784 | 1.541 | 2.171 | −71% |
| Enhanced 3840×2160 | 5.621 | 6.545 | 1.869 | 2.335 | −67% |
| Classic 2016×2240 | 3.107 | 4.076 | 0.981 | 1.403 | −68% |
| Enhanced 2016×2240 | 3.375 | 4.050 | 1.225 | 1.531 | −64% |

### Where the GPU's frame goes, after B2 (`parts` runs, mean ms)

| row | Classic 4K | Enhanced 4K | Classic per eye | Enhanced per eye |
| --- | ---: | ---: | ---: | ---: |
| interior: shadow tiles | 0.043 | 0.043 | 0.042 | 0.042 |
| interior: opaque | 0.914 | 0.867 | 0.558 | 0.538 |
| interior: glass | 0.201 | 0.200 | 0.108 | 0.109 |
| interior: glow cards and sparks | 0.042 | 0.040 | 0.026 | 0.026 |
| dash: uploads | 0.008 | 0.093 | 0.008 | 0.092 |
| dash: canvas redraws | 0.002 | 0.041 | 0.002 | 0.042 |
| dash: 3D models | n/a | 0.014 | n/a | 0.013 |
| dash: atlas levels | 0.003 | 0.014 | 0.003 | 0.014 |
| world: uploads | 0.044 | 0.043 | 0.041 | 0.039 |
| world: fans | 0.201 | 0.171 | 0.116 | 0.102 |
| remade Mechs | 0.001 | 0.004 | 0.000 | 0.003 |
| HUD panes and radar plan | 0.032 | 0.026 | 0.028 | 0.023 |
| post: fade, flash, vignette | n/a | 0.002 | n/a | 0.001 |
| HUD: uploads | 0.067 | 0.066 | 0.049 | 0.067 |
| HUD: draws | 0.011 | 0.262 | 0.009 | 0.139 |
| **sum of rows (the frame's span)** | 1.568 | 1.886 | 0.988 | 1.250 |

Before B2 the interior's opaque pass was 4.719, 4.573, 2.727 and 2.655 ms,
in the same order. Every other row changed by less than 0.01 ms.

### The CPU, hold off, milliseconds a frame

| configuration | compose before | after | cockpit phase before | after | HUD before | after | steps after | whole frames, median / p95 before | after |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- | --- |
| Classic 3840×2160 | 6.89 | 2.88 | 0.86 | 0.75 | 0.67 | 0.61 | 0.20 | 6.8 / 8.7 | 2.9 / 4.0 |
| Enhanced 3840×2160 | 11.23 | 7.90 | 5.21 | 4.25 | 1.42 | 1.19 | 0.23 | 11.2 / 13.9 | 8.1 / 9.4 |
| Classic 2016×2240 | 4.79 | 2.63 | 1.01 | 0.84 | 0.54 | 0.48 | 0.24 | 4.9 / 6.6 | 2.6 / 3.8 |
| Enhanced 2016×2240 | 8.05 | 9.71 | 4.28 | 5.21 | 1.21 | 1.42 | 0.26 | 8.1 / 9.6 | 10.0 / 12.1 |

"Compose" is the whole frame's composition on the CPU. It includes the
device's wait, which is how B2's GPU saving reaches the frame: the device
phase at Classic 4K fell from 4.42 to 0.69 ms.

The Enhanced per-eye CPU figures went the wrong way between these two runs,
with no code change on that path. That is the load's noise, and it is why
these figures have to be retaken quietly. The first pass read 8.50 before
and 7.97 after.

### What the baseline says

- **The GPU frame after B2:** 1.5 to 1.9 ms at 4K and 1.0 to 1.3 ms per eye.
  A 90 Hz eye has 11.1 ms and a 60 Hz 4K frame has 16.7.
- **The CPU is the larger cost under Enhanced.** The `cockpit` phase (the
  dash's screens drawn on the canvas each frame) is 4.3 to 5.2 ms, at any
  resolution. Under Classic the whole CPU frame is under 3 ms.
- **The world is small in this run.** Its fans are 0.10 to 0.20 ms and their
  uploads about 0.04 ms. This is what F3's resident renderer will be
  measured against.

## Reporting against it

Run the script on your build, then `compare` its `summary.json` with the
quiet window's `sig2-after-head/summary.json` (above). Report these:

- the headline table;
- the rows your work moved;
- the load line;
- the checkpoints column, which must read `matched`.

If the build changes the simulation, record the flights again, and report
the before figures on the new recordings too, so the two sides fly the same
flight.

**Measure an exe whose source tree still exists.** The client finds the
remade packages through `CARGO_MANIFEST_DIR`, the path of the tree it was
built from (`MERCS_REMAKE` overrides it, but the script drops inherited
`MERCS_` variables). An exe kept after its worktree is removed silently draws
the archive's models and measures a different cockpit. Check its logs for
`catapult drawn from its package`.

From G3 on, report ground detail off and on. Off must still match the
committed recordings.

### Recording geometry settings (Wave 3 stage B)

Use the same world-package and relief settings for recording and replay.
A recording pins its collision geometry and remade-sheet digests; enabling
remade assets only while profiling an original-sheet recording does not
measure remade collision. `baseline.py run --record` now forwards its world
and extra lever settings to both phases. Check the recording header and all
70 replay checkpoints before publishing figures. Existing ground-on files
without remade-sheet digests remain original-sheet controls.