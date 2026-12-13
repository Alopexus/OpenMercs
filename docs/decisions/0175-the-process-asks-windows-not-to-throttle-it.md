# ADR 0175: The process asks Windows not to throttle it, behind a lever

- Status: **Accepted, the lever stays off by default** (2026-11-08: the
  owner's desk measurement on the R2 shows nothing a process may ask
  reaches its clock; see *The desk's result*). Built 2026-11-07 by the
  fleet's `power-throttle` lane (round ten). No
  `RULE` version, nothing the simulation reads, no wire change, no new
  crate: a `windows-sys` feature (`Win32_System_Threading`) on
  `mercs-server`, which already had the crate; `git diff Cargo.lock` shows
  no new package.
- Related: `docs/perf/GTX960_CPU_FRAME.md` (*The rest of the desk's slow
  frames*), the R2 desk session's files
  `<worktrees>\R2_DESK_SESSION.md` (the power plan
  test) and `...\R2_DESK_SESSION_2.md` (this lever's test), and the
  comparer `<lane-scratch>\glow960\slowshare.py`.

## Context

At the R2's desk (the GTX 960 PC, an i7-6700T, 1080p) the owner flew the
same census twice with round eight's client, under Windows' Balanced plan
and under High performance (results
`<lane-scratch>\glow960\desk\20261106-145459-deskbal` and
`...\20261106-165606-deskhp`, `slowshare.py`, means of two repeats):

| Case | Plan | CPU work median | p95 | frames over 16.7 ms of work |
| --- | --- | --- | --- | --- |
| bet1 cockpit | Balanced | 9.78 ms | 19.93 ms | 6.8% |
| bet1 cockpit | High performance | 9.69 ms | 12.50 ms | 0.1% |
| bet1 chase | Balanced | 8.71 ms | 18.58 ms | 6.3% |
| bet1 chase | High performance | 8.61 ms | 11.58 ms | 0.1% |

The median is the same, so most frames run at full speed; about one in
fifteen runs 2 to 3 times slower in every part. The frame rate is the
same today because the GPU sets the pace. The owner, asked whether the
game should ask Windows not to throttle its own process: "Yes, we'll
measure it at the R2's desk." Changing the user's power plan is out: that
is the machine's setting, not the process's.

**What differs between the R2's two plans** (`powercfg /qh` over SSH,
2026-11-07, AC values; Windows 11 22H2, build 22621): only the processor's
performance-state engine. Energy performance preference (`PERFEPP`) 33
against 0; the minimum processor state 5% against 100%; the boost policy
60 against 100; the increase and decrease thresholds 60/20 against 30/10,
their policies, and the check interval 30 ms against 15. **Core parking is
not in it**: the minimum unparked cores (`CPMINCORES`) is 100% under both
plans, so no core is parked on the R2 under Balanced. Its processor runs
autonomous (HWP, `PERFAUTONOMOUS` 1). The likely story: between frames the
frame thread waits on the GPU, the processor's own controller (with EPP
33 and a 5% floor) lets the clock fall, and a frame that starts on a low
clock runs slow until it climbs again.

## What a process may ask, without administrator rights

From Microsoft's documentation (*Quality of Service*,
`SetProcessInformation`, *Multimedia Class Scheduler Service*, *Processor
power management options*, `PerfLatencyHint`):

- **The process's power throttling** (`SetProcessInformation`,
  `ProcessPowerThrottling`, `PROCESS_POWER_THROTTLING_EXECUTION_SPEED` in
  the control mask and out of the state mask): Microsoft's documented way
  of tagging a process **HighQoS**. Windows otherwise infers a thread's QoS:
  High for a window in focus or a process playing sound, Medium for a
  visible window out of focus, Low for a minimized or hidden one, Utility
  for background services, Eco when asked. HighQoS runs under the plan's
  own settings (its profile alias is `Default`, the plan itself); the lower
  levels may run with other settings ("on battery, selects most efficient
  CPU frequency and schedules to efficient cores"), and on battery Windows
  may lower a foreground window to Medium after a while with no input.
  **What it does for the R2's desk: little.** The census's window is in
  focus and plays sound, so it is HighQoS already, and HighQoS is exactly
  the Balanced plan's settings: it does not raise the floor or the EPP. It
  keeps the client HighQoS when its window is out of focus (a second
  screen, a stick-only flight with no keyboard input on battery) and keeps
  a windowless, silent dedicated server from being taken for background
  work. Windows 10 1709 on; EcoQoS is Windows 11's.
- **The threads' power throttling** (`SetThreadInformation`,
  `ThreadPowerThrottling`): the same tag on one thread. The process's tag
  covers its threads, so it adds nothing here. Left out.
- **The timer-resolution flag** (`PROCESS_POWER_THROTTLING_IGNORE_TIMER_RESOLUTION`)
  **and `timeBeginPeriod`**: Windows 11 may ignore a hidden, silent
  window's timer-resolution request unless the flag is cleared. Neither is
  relevant: the client never asks for a timer resolution and paces by the
  swap chain's present (`ControlFlow::Poll`, Fifo or no vsync), and the
  server's tick sleeps through `std::thread::sleep`, which Rust runs on a
  high-resolution waitable timer (the host's comment on the R2's 15.6 ms
  bursts). A timer resolution changes when a sleep wakes, not the clock a
  frame runs at. Left out.
- **MMCSS** (`AvSetMmThreadCharacteristicsW("Games")`, `avrt.dll`): the
  thread joins the Multimedia Class Scheduler's Games task. MMCSS raises
  its priority while the game is in the foreground (the R2's Games task:
  scheduling category Medium, priorities 16 to 22, above every normal
  thread and above cpal's audio thread at time-critical 15), and since
  Windows 10 2004 it tags the threads of its tasks with its own QoS levels,
  **Media** ("CPU frequency reduced for efficient batch processing") and
  **Deadline** ("high performance to meet media deadlines"). Deadline runs
  at the plan's latency-sensitivity performance (`LATENCYHINTPERF`, 99% on
  the R2's Balanced): "the performance is raised system-wide to the
  specified performance level". **This is the one request a process can
  make that reaches the performance-state engine**, the part that differs
  between the R2's plans. Microsoft does not document which tasks' threads
  are Deadline and which Media (its examples are audio), so whether the
  Games task raises the clock, lowers it, or does nothing for it is for the
  desk to say.
- **The power request API** (`PowerCreateRequest`, `PowerSetRequest`):
  `PowerRequestDisplayRequired` keeps the display on,
  `PowerRequestSystemRequired` keeps the machine from sleeping,
  `PowerRequestExecutionRequired` keeps a process running under Modern
  Standby. None touches the processor's frequency or its parked cores.
  Left out (a later step might take `PowerRequestDisplayRequired` for a
  flight flown with a stick alone, if a screen turns off mid-flight: not
  reported).
- Out of reach of a process: the Game Mode profile (an OEM's opt-in on
  laptops, engaged by Windows' Game Mode for a game it recognises), the
  power-mode slider (`PowerSetActiveOverlayScheme`, the machine's setting)
  and the plan itself.

## Decision

1. **`MERCS_POWER_THROTTLE`**, read once at the start of the client and of
   the dedicated server (`crates/mercs-server/src/power.rs`, shared: the
   client depends on `mercs-server` already):
   - `off`, empty or unset (**the default this round**): nothing asked;
     unset, nothing printed either (today's behaviour). `off` set prints
     `power: MERCS_POWER_THROTTLE=off: nothing asked of Windows`.
   - `qos`: the process tagged HighQoS.
   - `mmcss`: the client's frame thread (its main thread, which steps,
     draws and presents every frame) joins MMCSS's Games task for the
     process's life.
   - `on`: both.
   - another word: a line saying so, nothing asked.
2. **One line at the start** says what was asked and whether Windows
   accepted, with the process's throttling read back
   (`GetProcessInformation`) and MMCSS's task index, e.g.
   `power: MERCS_POWER_THROTTLE=on: the process tagged HighQoS
   (execution-speed throttling off): accepted, read back control 0x1 state
   0x0; the frame thread in MMCSS's Games task: accepted, task index
   16627` (the index is MMCSS's own number for the thread's place; two
   joins in a row on this PC gave 16626 and 16627).
   The client prints it to standard output; the server says it (its log
   too).
3. **The server**: `qos` and `on` tag it HighQoS; it joins no MMCSS task
   (no frame thread; its line says so). A dedicated server owns no window
   and plays no sound, which is the work Windows' heuristics exist to
   throttle; on a hosting laptop on battery, or a hybrid processor's
   efficient cores, Low or Utility QoS would slow its tick. One call, so
   it is in. The census's server is not given the lever (its environment
   is the archive alone), so the desk test measures the client.
4. **Other platforms**: compiled out; the lever's line says there is
   nothing to ask on this platform. A later step for macOS might hold an
   `NSProcessInfo` activity (`beginActivityWithOptions:` with
   `NSActivityUserInitiated | NSActivityLatencyCritical`) to keep App Nap
   away, and run the frame thread at `QOS_CLASS_USER_INTERACTIVE`
   (`pthread_set_qos_class_self_np`); the main thread of a focused app is
   user-interactive already, so the same caution as Windows' HighQoS holds.

## Recommended default

**`on` for the client, if the desk shows it**: the share of frames over
16.7 ms of work under Balanced falling well below `off`'s (6.3 to 6.8%) with
the median no higher, and no crackle in the sound. `qos` alone is expected
to match `off` at the desk (the window is HighQoS already); it stays in
`on` as cheap insurance for a window out of focus. If `on` matches `off`,
the Games task does not reach the clock on the R2, and the default stays
`off`: the remaining fix is the player's own (High performance, or
Windows' power mode at Best performance), which the game could suggest
but not make. **The server: `on`** whatever the desk says of the client:
it costs one call and only ever keeps Windows from treating it as
background work. This round both stay `off` until the owner's numbers.

## Evidence

- **This PC** (Windows 11, build 26200; `cargo test -p mercs-server
  power`): Windows accepts the HighQoS tag and reads it back as control
  `0x1`, state `0x0`; MMCSS takes the test thread into its Games task (index
  16626); `ask(Some("on"), true)` says both accepted; the server's form
  says no task is asked for; the throttling is given back
  (`let_windows_decide`, control read back `0`). The lever's words, unset
  and `off` asking nothing, and a bad word refused: tests of their own.
- **The R2** (Windows 11 22H2, build 22621, over SSH in session 0; the
  release build `29a8754f`, staged in `C:\OpenMercs\fleet-power-29a8754f`):
  the client with `MERCS_POWER_THROTTLE=on` printed `power:
  MERCS_POWER_THROTTLE=on: the process tagged HighQoS (execution-speed
  throttling off): accepted, read back control 0x1 state 0x0; the frame
  thread in MMCSS's Games task: accepted, task index 149`; `qos` and
  `mmcss` each their half, accepted; `off` "nothing asked of Windows"; a
  bad word refused; unset, no line. The server with `on`: accepted, no
  task asked.
- **The desk** (`R2_DESK_SESSION_2.md`, the census under Balanced with
  `base`, `qos` and `on`, two runs each; results
  `20261108-175239-deskpow`, copied to
  `<lane-scratch>\power-throttle\desk\20261108-175239-deskpow\`;
  2026-11-08). The share of frames with more than 16.7 ms of CPU work:

  | Case | base | qos | on |
  | --- | --- | --- | --- |
  | bet1 cockpit | 6.4% | 6.1% | 6.2% |
  | bet1 chase | 5.8% | 5.8% | 5.4% |
  | net FRE2 | 1.1% | 3.9% | 1.1% |

  The medians did not move (cockpit 9.8 ms, chase 8.8, net 5.6). High
  performance on 2026-11-06 gave 0.1% for bet1. Windows accepted all 12
  requests (each window's `power:` line says `accepted`).

## The desk's result

Read by the desk session's own table (*How to read it*): `on` and `qos`
are both about `base`, so **nothing a process may ask for reaches the
R2's clock under Balanced**. The Games task does not raise it (`on` is
not below `base`) and does not lower it (`on` is not above); HighQoS was
expected to match `base` because the census's window is in focus, and it
does. Net FRE2's `qos` 3.9% is the one figure off the pattern: its `on`
runs, which carry the same tag, read 1.1% with `base`, so it is noise in
that case, not an effect of the tag.

**The default stays `off`** (*Recommended default*'s second branch). The
fix for those one-in-fifteen slow frames is the player's own: Windows'
High performance plan, or the power mode at Best performance, which a
process cannot set. The lever stays in the build for a window out of
focus and a hosting server (the server's `on`, one call, as decided
above), asked for by `MERCS_POWER_THROTTLE`; no default moves, and no
code changed with this result. The game could suggest the plan to a
player (a text on a settings page); that is not built and not asked.

## Consequences

- The client's main thread at MMCSS priority (16 to 22 on the R2) runs
  ahead of every normal-priority thread, the off-thread bakes (relief,
  dressing) and cpal's audio thread (time-critical, 15) among them, while
  the game is in the foreground. With four cores and eight threads the
  frame thread holds one; a frame thread that never waits could starve the
  sound, which is why the desk session asks the owner to listen.
- `Win32_System_Threading` is compiled into `windows-sys` for
  `mercs-server` and so for the client (no new package).
