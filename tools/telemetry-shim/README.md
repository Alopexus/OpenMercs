# Guest-side telemetry shim

A research instrument for the reference runs. It reads the simulation's state
from inside the guest so that measurements come from the engine's own counters
rather than from a stopwatch against a video capture.

It produces the records defined in
[the telemetry record format](../../docs/telemetry-record-format.md). It is not
part of the engine and nothing here is a step toward one.

## Status: both stages built, and four captures flown

**Stage 1 is the `probe` target: a forwarding proxy that installs nothing, reads
nothing and hooks nothing**, beyond writing a marker file naming where each
module landed. Its only job is to prove two things before any code that touches
the game runs:

1. the build toolchain produces a DLL Windows 98 will actually load;
2. proxying the timer middleware is a viable injection vector.

**Stage 2 is the `shim` target: the instrument** — a hook on the per-Mech update,
the watched-value reads, the change-triggered ring buffer, and the flush. It is
built, and four captures have been decoded from it. Between them they settled the
clock model, the gravity chain, the area-damage share structure and the jump-fuel
question.

Stage 1 exists separately because every stage-2 failure would otherwise be
ambiguous between "the hook is wrong" and "the DLL never loaded at all". **Run
the probe first in a guest the instrument has never run in**; a guest that has
already carried a good capture does not need it again.

### Record format version 6

The current format is **version 6, 256 bytes**, and it adds the reverse chain —
the raw throttle axis, both ramps, `REVERSE_DIRECTION`, the reverse state and
mode, the signed speed, and a census of the actors the instrument does not log.
It **appends only**, so every offset through `+0xBF` is the version 5 layout and
`decode.py` still reads all four earlier captures.

The run it was built for is
reference run 0005,
which pre-registers what each outcome means. Read that before flying it; the
predictions are not to be edited afterwards.

`RECORD_SIZE` is checked against the struct at compile time. The size is written
into the header and every decoder trusts it, so a disagreement would otherwise
surface only after a capture had been flown.

## What has and has not been verified

Verified on the build host, by `verify_proxy.py`, twelve checks:

- OS and subsystem version 4.0, matching the shipped module
- subsystem and export count identical to the original
- all 104 exports present, ordinals preserved, every one a forwarder
- each forwarder targets its own name, all in one target module
- image base does not collide with a game module

**Not verified, and not verifiable from the host: that Windows 98 loads it and
the game runs normally.** That check requires the guest and is the operator's
first step. Nobody should assume this works because the host checks pass.

## Build

```powershell
powershell -NoProfile -File tools\telemetry-shim\build.ps1
```

Requires MSVC with x86 support and Python. `-Clean` removes build output.

The build is **freestanding**: `/NODEFAULTLIB`, `/GS-`, a custom entry point, and
no C runtime. Three constraints drive that, and each one matters:

- **`/arch:IA32`.** The reference machine is a Pentium II with no SSE, and modern
  MSVC targets SSE2 for x86 by default.
- **No CRT.** A modern C runtime will not initialise on Windows 98.
- **`/BASE:0x30000000`.** `mercsw.dll` prefers `0x10000000` and the original
  `WAIL32` prefers `0x20000000`. A proxy landing on either would relocate that
  module and **silently invalidate every hardcoded address the instrument
  depends on.** The verifier fails the build if the base is reserved.

The linker cannot emit a Windows 9x subsystem version — it reports `LNK4010` and
substitutes a modern one. That warning is expected. `pe_target_win9x.py` rewrites
the affected optional-header fields afterwards and reports each change.

## Deploy

**Work on a clone of the guest. Never the frozen checkpoint, and never the
authoritative installed tree.** Deployment renames a shipped file, which is a
modification of the original installation; doing it anywhere but a disposable
copy is outside this project's stop conditions.

1. Clone the VM, or take a snapshot you are willing to discard.
2. In the guest's game directory, rename `WAIL32.DLL` to `WAIL32R.DLL`. Keep the
   original byte-for-byte; the proxy forwards every export to it, so if it is
   missing or altered nothing will run.
3. Copy the built `WAIL32.DLL` into that directory.
4. Start the game.

**Expected result for stage 1: the game behaves exactly as before.** Same
startup, same audio, same timing. Any difference at all is a stage-1 failure and
must be resolved before the instrument is worth running.

**The instrument writes its capture on process detach**, to `C:\M2MTLM.BIN`. The
game must be exited normally through its own menus; a crash or a hard kill loses
the run.

### Rollback

Delete the proxy and rename `WAIL32R.DLL` back to `WAIL32.DLL`. Nothing else is
touched: the shim writes no registry keys, no configuration, and no files.

Confirm the restored file's SHA-256 is
`2A2134551AD7CC20F66172571B07D1650703DB389B30DC6543FFF1DA1A761D85`.

## Why proxy the timer middleware

The simulation binds it dynamically and it is the source of the logical clock, so
it loads early and sits naturally on the tick path. It is also the smaller of the
two audio modules and belongs to the simulation half rather than the campaign
shell, which is where every quantity of interest lives.

The instrument needs more than the proxy gives, because **there is no global
pointer to the player's Mech** in any traced path — the game finds it by testing
each object as it updates it. So it hooks a function that already receives the
object and applies the game's own test. See
[the telemetry record format](../../docs/telemetry-record-format.md) for the
addresses, the test, and the two pointer hops that reach the actor and the drive
record from the hooked update's single argument.

## Regenerating the export list

`wail32_proxy.def` is generated from the shipped module's export table and should
not be hand-edited. If the module is ever replaced, regenerate it rather than
patching it, and re-run the verifier.

## Files

| File | Role |
| --- | --- |
| `shim.c` | the instrument: hook, sampling, record format, flush |
| `probe.c` | stage 1 load probe; hooks nothing, writes a marker file |
| `decode.py` | decodes and validates a capture; run it before interpreting one |
| `wail32_proxy.def` | 104 generated forwarding exports |
| `build.ps1` | compile, link, retarget, verify |
| `pe_target_win9x.py` | rewrites the optional header for a 9x loader |
| `verify_proxy.py` | twelve checks; the build fails if any fails |

No binary is committed and no capture belongs here.
