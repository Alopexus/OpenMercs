# Instrumentation and telemetry record format

Status: **implemented and validated against three captures; the record is at
version 5 and the instrument is in `tools/telemetry-shim`**

This document defines what a guest-side instrumentation shim must produce so
that a reference run yields tick-accurate measurements. It is a contract, not an
implementation.

## Scope and non-goals

The instrument exists to answer questions that screen capture answers badly:
exact tick counts, values that are never displayed, and quantities whose whole
interest is the relationship between two of them.

It is **not** part of the engine. No shim, hook, or telemetry code enters
`mercs-formats`, `mercs-sim`, or `mercs-tool`.

Its **source** is committed, under `tools/telemetry-shim`. An earlier revision of
this document placed it in ignored storage alongside the Ghidra helper scripts;
that was wrong, and the reason is worth stating. The instrument contains no
proprietary content â€” it is original code whose only game-derived values are
addresses this project already publishes in its specifications â€” and every
measurement in every reference run depends on its correctness. Something that
load-bearing has to be reviewable and has to have a history. `mercs-tool` sets
the precedent for committed research tooling.

Its **build output and its captures** stay out of the repository, as does every
decoded payload.

It does not modify the game's behaviour, does not write to game memory, and does
not persist anything into the installed tree. It reads and it logs.

## The perturbation rule

The instrument shares a CPU with the thing it measures, on a 300 MHz Pentium II
with 64 MB of RAM. Work added to the simulation path is work added to the exact
quantity under test.

Three rules follow, and they are not optional:

1. **No formatting in the hot path.** Copy raw 32-bit words into a preallocated
   buffer. Text conversion, arithmetic and I/O happen outside the tick path or
   after the mission.
2. **No allocation and no file I/O during a mission.** Preallocate at load,
   flush at the end.
3. **Every instrumented run has a matching uninstrumented run.** If the two
   disagree on any duration, the instrument is the suspect, not the finding.

A run should also include a **null pass**: shim loaded, logging disabled. The
difference between the null pass and the clean run is the shim's own cost, and it
should be stated in the run record rather than assumed to be zero.

## Architecture

Two components, because no single hook reaches everything.

**Globals** are reachable from any per-tick hook. The simulation's logical clock
is a middleware timer callback, so a proxy for the timer DLL that forwards every
export to the renamed original gives a natural per-tick vantage with no patching
of the game module.

**Per-actor fields** are not reachable that way. There is **no global pointer to
the player's Mech** in any path traced so far; the game finds it by testing each
object as it updates it. The instrument must therefore hook a function that
already receives the object â€” the per-Mech update at preferred address
`0x1003880D` is the natural choice â€” and apply the game's own test:

```text
is_player  =  *(i32*)( *(i32*)object + 4 )  ==  *(i32*)0x100AEA48
```

### Base resolution comes first

Every address below is a **preferred** address assuming the module loads at
`0x10000000`. The loader does not honour that on the reference guest.

**Measured: `mercsw.dll` loads at `0x011F0000`, a delta of `-0x0EE10000`.** This
is the first time the module's runtime base has been observed rather than
assumed, and it means *every* address recovered by static analysis is displaced
at run time. The proxy's own preferred base was honoured in the same process, so
this is specific to the game module rather than a blanket refusal.

The instrument must therefore resolve the module base at startup, compute the
delta, apply it to every address, and **write the delta into the header record**.
A nonzero delta is the normal case, not an error; what voids a run is a base that
could not be resolved, or addresses used without the delta applied.

**The base is stable across launches.** All three retained captures report
`0x011F0000` in their headers, from three separate game launches on the reference
guest. Evidence type `dynamic`, confidence `confirmed` for this guest
configuration. An earlier revision recorded this as unestablished and proposed
comparing two runs; three runs were already available and agree.

That stability is a convenience, not a licence. The instrument still resolves the
base at startup and still records the delta, because a guest configuration change
or a different loader order could move it, and a hardcoded address would then read
arbitrary memory and report plausible nonsense.

## Watched values

Addresses verified in the decompiler are marked. Those taken from an accepted
specification without independent re-verification are marked too, because a
reader should know which is which.

### Globals

| Field | Address | Width | Source |
| --- | --- | --- | --- |
| raw tick counter A | `0x100A0B14` | `u32` | verified |
| raw tick counter B | `0x100A0B18` | `u32` | verified |
| counter inhibit bits | `0x100A0910` | `u32` | verified |
| adjusted current ticks | `0x100A663C` | `i32` | verified |
| frame delta ticks | `0x100A6644` | `i32` | verified |
| clock mode | `0x100A6648` | `i32` | verified |
| mission seconds | `0x10200650` | `i32` | verified |
| per-map gravity | `0x10090148` | `f32` | verified |
| local player identity | `0x100AEA48` | `i32` | verified |
| drain-bypass diagnostic | `0x100AD344` | `i32` | verified |

### Player Mech object fields

| Field | Offset | Width | Source |
| --- | ---: | --- | --- |
| heat input accumulator | `0xDC4` | `f32` | specification |
| current heat | `0xDCC` | `f32` | specification |
| heat dissipation per tick | `0xDD0` | `f32` | specification |
| lifecycle state | `0xDD4` | `i32` | verified |
| boost charge | `0xDF4` | `i32` | verified |
| boost level/rating | `0xDF8` | `i32` | verified |
| derived jump acceleration | `0xE20` | `f32` | verified |

The three heat offsets should be spot-checked against a live value before a run
is trusted, since they are the only entries not re-verified.

**`0xDD4` was called the boost mode here through five capture formats, and it is
not one.** It is the actor's lifecycle state, stepped on a timer by the control
update's eight-way dispatch at `0x1003B41E`: spawn writes `0`, mode 0's case
seeds the timer at `+0xDBC` and writes `1`, mode 1's case waits for it and writes
`2`. Every actor reaches `2` six to eight seconds after it spawns. It looked like
a boost state only because `0x1003AB0E` gates the charge drain on it being `2`.
A capture should now read it as a **check**: `0` for the first six to eight
seconds and `2` after, and anything else means the state machine is misread. See
[the shared boost timer](behavior/boost-timer.md).

**The boost control byte** is not a fixed object offset. It is the byte at `+0x1D`
of the record reached through the object's class pointer at `+0x4C`.

### The three objects, and the two hops between them

Every field here comes off one of three objects, and the instrument reaches all
three from the hooked update's single argument:

```text
movement = the hooked update's argument      /* 0xDD4, 0xDF4, 0x28, 0x2C, ... */
actor    = movement->[0]                     /* 0x00, 0x14, 0x84, 0x88, 0x50  */
drive    = actor->[0x4C]                     /* 0x08, 0x1D, 0x30, 0x46, 0x47  */
```

That `movement->[0]` is the actor is confirmed at `0x1003AFF0`, which loads it
that way immediately before testing `actor->[0x84]`. It is the same pointer the
player identity test already compares at `+0x04` and the same one position is
read from at `+0x50`.

### The reverse chain

Logged from version 6, because these fields carry a question no static reading
has closed: a Mech visibly reverses in the original and the recovered rules say
it cannot. See [primary Mech movement](behavior/mech-movement.md) and
reference run 0005.

| Field | Object | Offset | Width | Source |
| --- | --- | ---: | --- | --- |
| raw class | actor | `0x00` | `i32` | verified — `1` is a Mech, `4` a tank |
| actor flags | actor | `0x14` | `i16` | verified — bit `0x1` set **suppresses** the drive block |
| reverse mode | actor | `0x84` | `i32` | verified — the halve-and-negate tests this |
| reverse state | actor | `0x88` | `i32` | verified — set to `2` for every class |
| throttle axis | drive | `0x08` | `f32` | verified |
| `REVERSE_DIRECTION` | drive | `0x30` | `u8` | verified — named by the installed maps |
| forward shortcut latch | drive | `0x46` | `u8` | verified |
| reverse shortcut latch | drive | `0x47` | `u8` | verified |
| speed ramp stamp | movement | `0x24` | `i32` | specification |
| speed target | movement | `0x28` | `f32` | verified |
| speed current | movement | `0x2C` | `f32` | verified — the field the HUD signs on |
| speed ramp duration | movement | `0x30` | `f32` | verified |
| commanded target | movement | `0x48` | `f32` | verified |
| commanded current | movement | `0x4C` | `f32` | verified |
| top speed scale | movement | `0xDB8` | `f32` | verified |
| throttle axis scale | movement | `0xDE4` | `f32` | verified |

The chain the control update at `0x1003A449` walks, in order:

```text
if drive->[0x46]:   drive->[0x30] = 0; movement->[0x48] = movement->[0x4C] = 1/32
elif drive->[0x47]: drive->[0x30] = 1; movement->[0x48] = movement->[0x4C] = 1/32
else:               movement->[0x48] = drive->[0x08] * movement->[0xDE4] + 1/64

centred = movement->[0x4C] - 0.015625                    /* 0x1003AFA8 */
if centred < 0.00048828125:  centred = 0                 /* 0x1003AFB4, ONE-SIDED */
movement->[0x28] = centred * movement->[0xDB8]           /* 0x1003AFD7 */
if actor->[0x84] == 2:                                   /* 0x1003AFF2 */
    movement->[0x28] = movement->[0x28] / 2.0 * -1.0     /* 0x1003B001, 0x1003B013 */
```

Two things make this worth logging in full rather than watching one field.
`0x10087FDC`, the `-1.0`, has **exactly one reference module-wide**, so the last
line is the only negation there is — and `0x10028BCE` reaches it only when
`actor->[0] == 4`. So a capture that sees a negative `movement->[0x2C]` on a raw
class 1 actor names the link that carries the sign, wherever that turns out to
be.

**Both shortcut latches write the same positive `1/32`** and differ only in
`REVERSE_DIRECTION`, so a reverse commanded through the shortcut does not arrive
as a negative commanded value. The latches are consumed in the frame they are
read, so at physical-update entry they normally read zero; a nonzero reading is
itself an update-ordering finding, and the decoder reports the count.

### The non-player census

The last two fields are run-level aggregates rather than per-record values, and
they answer a separate question for free. **That the control update runs for AI
actors as well as for the player has never been shown directly** — its entry has
no direct caller, so the identification rests on the state machine sitting in the
same function as the control update's own throttle shortcuts.

`0xDD4` is written only by that dispatch, and only mode 1's case at `0x1003B56C`
writes `2`. So a non-player object ever observed at `2` demonstrates the dispatch
ran for it. The instrument reads that one field off every object the hook
receives before the player test rejects it, and keeps the maximum and a count.

They repeat on every record because the header is written at process attach and
cannot carry them; take the last record's value.

## Record format

Little-endian throughout, matching the guest. Fixed-width fields only; no
strings in sample records.

### Header, written once at mission start

| Offset | Type | Meaning |
| ---: | --- | --- |
| `+0x00` | `char[8]` | `M2MTLM\0\0` |
| `+0x08` | `u32` | format version, currently `6` |
| `+0x0C` | `u32` | module base actually observed |
| `+0x10` | `i32` | base delta from `0x10000000`; nonzero is normal, see above |
| `+0x14` | `u32` | record size in bytes |
| `+0x18` | `u32` | status bits: hooked, buffer, base resolved, overflow |
| `+0x1C` | `u32` | raw tick counter A at mission start |
| `+0x20` | `f32` | per-map gravity for this mission |

### Sample record

Version 6, 256 bytes. Versions 1 through 5 were 44, 80, 184, 188 and 192 bytes,
and all remain decodable: the first capture is version 1 and is still the only
dynamic evidence for the jump-fuel result.

Two versions inserted fields rather than appending them, so a decoder must branch
on the version rather than assume a trailing layout. Version 4 inserted the
weapon table index ahead of the cadence accumulator, and version 5 inserted
per-record gravity ahead of the damage block. **Version 6 appends only**, so
every offset through `+0xBF` is the version 5 layout unchanged and the decoder
shares each index.

| Offset | Type | Meaning | Version |
| ---: | --- | --- | ---: |
| `+0x00` | `u32` | raw tick counter A | 1 |
| `+0x04` | `u32` | raw tick counter B | 1 |
| `+0x08` | `i32` | adjusted current ticks | 1 |
| `+0x0C` | `i32` | frame delta ticks | 1 |
| `+0x10` | `i32` | mission seconds | 1 |
| `+0x14` | `i32` | boost charge | 1 |
| `+0x18` | `i32` | lifecycle state (called the boost mode in versions 1–5) | 1 |
| `+0x1C` | `u8` | boost control byte | 1 |
| `+0x1D` | `u8` | record reason; see below | 1 |
| `+0x1E` | `u16` | reserved, zero | 1 |
| `+0x20` | `f32` | current heat | 1 |
| `+0x24` | `f32` | heat input accumulator | 1 |
| `+0x28` | `f32` | heat dissipation per tick | 1 |
| `+0x2C` | `f32[3]` | world position, x/y/z | 2 |
| `+0x38` | `f32[3]` | velocity as read by the update | 2 |
| `+0x44` | `f32[3]` | velocity as written back | 2 |
| `+0x50` | `i32` | selected weapon slot, `-1` when none | 3 |
| `+0x54` | `i32` | that slot's index into the compiled weapon table, `-1` when none | 4 |
| `+0x58` | `i32` | that slot's cadence accumulator, `-1` when none | 3 |
| `+0x5C` | `f32` | per-map gravity, sampled per record | 5 |
| `+0x60` | `f32[8]` | front armour, locations 1 through 8 | 3 |
| `+0x80` | `f32[8]` | rear armour, meaningful only on torso sections | 3 |
| `+0xA0` | `f32[8]` | internal structure | 3 |
| `+0xC0` | `i32` | actor raw class | 6 |
| `+0xC4` | `i32` | actor flags `+0x14`, sign-extended from `i16` | 6 |
| `+0xC8` | `i32` | reverse mode, actor `+0x84` | 6 |
| `+0xCC` | `i32` | reverse state, actor `+0x88` | 6 |
| `+0xD0` | `u8` | `REVERSE_DIRECTION`, drive `+0x30` | 6 |
| `+0xD1` | `u8` | forward shortcut latch, drive `+0x46` | 6 |
| `+0xD2` | `u8` | reverse shortcut latch, drive `+0x47` | 6 |
| `+0xD3` | `u8` | reserved, zero | 6 |
| `+0xD4` | `f32` | throttle axis, drive `+0x08` | 6 |
| `+0xD8` | `f32` | throttle axis scale, movement `+0xDE4` | 6 |
| `+0xDC` | `f32` | commanded target, movement `+0x48` | 6 |
| `+0xE0` | `f32` | commanded current, movement `+0x4C` | 6 |
| `+0xE4` | `i32` | speed ramp stamp, movement `+0x24` | 6 |
| `+0xE8` | `f32` | speed target, movement `+0x28` | 6 |
| `+0xEC` | `f32` | speed current, movement `+0x2C` | 6 |
| `+0xF0` | `f32` | speed ramp duration, movement `+0x30` | 6 |
| `+0xF4` | `f32` | top speed scale, movement `+0xDB8` | 6 |
| `+0xF8` | `i32` | highest lifecycle state seen on any non-player actor | 6 |
| `+0xFC` | `i32` | non-player samples observed at lifecycle state `2` | 6 |

Offsets are the version 5 layout. The weapon table index exists because a
version 3 capture could measure a cadence but not say which compiled record it
belonged to, which left an otherwise exact static-to-dynamic correspondence at
`probable`.

**Gravity is sampled per record and not only in the header.** The header is
written at process attach, before any mission loads, so it can only ever report
the compiled default — it reported `1.000` on a map that authors `0.8`. Only
per-record sampling distinguishes them.

**Two velocity triples are recorded deliberately.** The per-Mech update reads
velocity from one and writes the integrated result to the other, and which a
reader should treat as *the* velocity is not settled. Logging both lets a
capture decide it rather than a guess. The decoder reports how often they agree.

Position is not an object field. It lives in the record reached through the
object's first pointer â€” the same record whose `+0x04` carries the identity the
player test compares â€” and the update reads it, integrates, and writes it back.

### Coverage against the reference run

| Segment | Covered |
| --- | --- |
| A, clock | yes |
| B, drive response | yes, from version 6: the raw axis, both ramps and the signed speed |
| C, boost timer | yes |
| D, heat | heat yes; the shutdown state flag is not located |
| E, weapon cadence | yes, for the selected weapon |
| F, damage and mission events | yes, per location |
| G, gravity airtime | yes, from the position and velocity Y components |

**Damage** is addressed as the dispatcher addresses it: section `n` sits at
`*(u32 *)(object + 0x58) + (n - 1) * 0x28`, carrying front armour, rear armour
and internal structure as three leading floats. Rear armour is only meaningful
on the three torso sections; it is logged for all eight because a uniform record
is simpler than a conditional one, and the decoder says so.

**Weapons** log the selected slot and its cadence accumulator only. The slot
array is at `*(u32 *)(object + 0x54)` with a `0x40` stride, but the slot **count
is not established**, so walking the array would be unbounded. The reference
run''s cadence segment selects one weapon at a time by design, so this is
sufficient rather than a compromise. A falling accumulator marks a shot.

Two gaps remain: the throttle input field itself, and the heat shutdown state
flag. The shutdown flag is inferable from what is logged — heat crossing 100
with dissipation doubling — but is not read directly. **The throttle is no longer
among them**: version 6 reads the raw axis off the drive record at `+0x08` and
both ramps off the movement object, so segment B measures the input rather than
inferring it from the response.

### Record reason

| Value | Meaning |
| ---: | --- |
| `0` | heartbeat |
| `1` | boost charge changed direction, or crossed 0, 452, or 1810 |
| `2` | lifecycle state or boost control byte changed |
| `3` | heat crossed 40, 65, 80, or 100 |
| `4` | mission seconds advanced |
| `5` | frame delta differed from the previous sample |
| `6` | operator marker |
| `7` | total structure changed, so the Mech took or repaired damage |
| `8` | `REVERSE_DIRECTION`, the reverse state or the reverse mode changed |
| `9` | the signed speed at `+0x2C` changed sign |

Reasons are evaluated in a fixed order and the most specific one wins, so a
record carries the single most informative reason rather than a set. Heat and
boost charge are compared **by band** rather than by value — heat is continuous
and would otherwise log every frame — so reasons `1` and `3` mark threshold
crossings, not arbitrary movement.

**Reasons `8` and `9` sit above every other reason but the operator marker**,
because they are the ones the reverse question is asked with and a reverse buried
under a frame-delta reason is a reverse that has to be found again afterwards.
Reason `9` bands the signed speed as negative, exactly zero, or positive; exact
zero is its own band so that a Mech starting and stopping does not read as a
crossing.

### Why change-triggered rather than every tick

At 182 Hz a 44-byte record every tick is about 8 KB/s, which is 9.6 MB over a
twenty-minute mission and more than a serial link will carry. Most watched values
change slowly.

Log a record **only when a watched value changes**, plus one heartbeat per
mission second. That preserves every transition â€” which is what the measurements
actually need â€” while collapsing a typical mission to a few hundred kilobytes.

The heartbeat is what makes a quiet period distinguishable from a stalled
instrument, so it is not optional.

### Operator marker

**Caps Lock only, and the reason is a defect worth keeping.** The backquote key
was offered as a second marker on the grounds that it is not a MechWarrior 2
binding. It is: the shipped `GAMEKEY.MAP` binds it to `REVERSE_DIRECTION`,
alongside Backspace. A marker key that is also a game binding perturbs the very
run it is marking, which is the one thing
[the perturbation rule](#the-perturbation-rule) exists to prevent.

**This was found once already and not acted on.**
Reference run 0003 lists
the drive response under *Not measured* precisely because of it — the marker
toggled drive direction at every mark and cost that session its throttle
segment. The finding was recorded and the instrument was left alone, so the same
trap was still armed for run 0005. **A defect found in a run record has to reach
the tool**, or it is only a note. **Check a candidate marker key against
`GAMEKEY.MAP` before adding one.**

Reason `6` exists so the operator can stamp the log at a known moment â€” the
start of a measurement segment, a deliberate input, a visible event. It is what
makes a video capture and a telemetry log alignable after the fact.

**Caps Lock** and the **backquote** key both stamp a marker. Two keys, because
the traditional choices for this â€” Scroll Lock, Pause, Num Lock â€” are absent
from compact modern keyboards or buried on a function layer.

**Use Caps Lock. The backquote key is not safe.** An earlier revision of this
document asserted that neither key is a MechWarrior 2 binding. That is **wrong**:
the shipped `GAMEKEY.MAP` binds

```text
REVERSE_DIRECTION               `
REVERSE_DIRECTION               BSP
```

so stamping a marker with the backquote reverses the Mech's drive direction. On
any movement, boost or idle segment that silently contaminates the measurement,
and on an idle segment it also sets the control byte the boost selector reads.
Caps Lock appears nowhere in the file and is safe.

The instrument polls both keys and cannot be changed without a rebuild, so this
is an operating restriction rather than a defect to fix in code. An operator who
wants the second key back can unbind it in `GAMEKEY.MAP`, which is a plain text
file the game reads at startup — but only on a disposable clone, never in the
authoritative installed tree.

The marker is a **convenience, not a requirement**. Every state transition
already carries its own reason code, so a run with no markers at all is still
fully interpretable; markers only make it easier to align the log with what the
operator believed they were doing at the time.

## Transport

**Preferred: an in-memory ring buffer flushed to a guest file at mission end.**
No I/O during the mission, no baud ceiling, and the file is copied out after the
guest shuts down normally.

### The capture ceiling, and what it means operationally

The implementation holds **30,000 records**, which at version 5 is 5.76 MB. The
three retained captures ran 10,626, 12,175 and 11,691 records, so the observed
rate is about **52 records per second and the ceiling is about 9.6 minutes of
in-mission time**. Between 96 and 99 percent of every capture is frame-delta
records; that is where the budget goes, and it is not reducible without losing
the per-frame sampling the weapon-phase and free-fall gravity results depend on.

**Overflow truncates rather than wrapping.** Once full the instrument stops
recording and sets the overflow status bit, so early data survives and late data
is lost. Check the bit before interpreting a long capture.

Three consequences an operator needs:

- **Sampling only happens inside the per-Mech update**, so menu, briefing and
  loading time cost nothing. The ceiling is mission time, not wall time.
- **The flush is on detach and writes `C:\M2MTLM.BIN` with `CREATE_ALWAYS`.**
  Each flush overwrites the last file, so rename between captures.
- **A capture ends at the mission boundary, not only at game exit.** Returning to
  the shell and entering a second mission produced a file containing only the
  *second* mission: the first had already been flushed and was then overwritten.
  The instrument handles `DLL_PROCESS_DETACH`, which fires on DLL unload as well
  as on process exit, so whatever the shell does between missions is enough to
  detach the proxy, flush, and re-run `startup()` with a zeroed counter.
  **Rename after every mission, not merely after every game exit.** A session
  that flies two maps and renames once loses the first one silently — the file
  that survives looks perfectly valid, because it is.
- **Do not enlarge the buffer to buy a longer window.** The guest has 64 MB, and
  an allocation pushing toward swap would perturb the exact frame timings under
  test — which is the one thing the perturbation rule forbids. Take more, shorter
  captures instead.

**Alternative: an emulated serial port bound to a host file.** Useful for live
monitoring and immune to a guest crash losing the buffer, but a serial link will
not carry full-rate output. If used, decimate deliberately and record the
decimation factor in the header rather than discovering it later from gaps.

Networking stays disabled either way.

## Validation before the data is trusted

1. The header's base delta is zero.
2. Raw counter A advances monotonically, and its total over the run divided by
   elapsed host seconds is within tolerance of 182.0167 Hz.
3. `mission_seconds == adjusted_ticks / 181` holds on every record. If it does
   not, either the clock model or the address map is wrong, and nothing else in
   the run should be interpreted until that is resolved.
4. Adjusted ticks and raw counter A diverge only where clock mode is nonzero.
5. The null pass differs from the clean run by less than the stated tolerance.

Check 3 is the cheapest and the most load-bearing: it validates the address map
and the clock model at once, on every single record.

## Related specifications

- [Legacy simulation clock](behavior/simulation-clock.md)
- [Mission and objective timing](behavior/mission-objective-timing.md)
- [The shared boost timer](behavior/boost-timer.md)
- [Heat accumulation and shutdown timing](behavior/heat.md)
- [Reference run record template](reference-run-template.md)
