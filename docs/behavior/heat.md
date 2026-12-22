# Heat accumulation and shutdown timing

Status: core accumulator, dissipation, construction source, threshold arithmetic
and the **overheat latch's full lifecycle** confirmed; the shutdown constant's
dynamic shortfall is open and is now an analysis question rather than a
decompiler one; several flag and effect meanings remain unnamed

## Source identity

- Simulation module: `mercsw.dll`
- SHA-256:
  `0E3D7CCCB004EB7DC9FF8F6E9935AE1A9A71DEE3A69E52DBFD1CF42543662376`
- Heat update: preferred address `0x10035A9B`
- Shutdown-inhibit announcement, which sets the gate's second flag:
  `0x100176CB`, setting at `0x10017966`
- Flag word: object `+0xE40`; overheat latch bit `0x4`, gate inhibit bit `0x8`
- Per-Mech update/reset: preferred address `0x1003880D`
- Mech construction: preferred address `0x1002F9E0`
- Evidence type: `static`

The player options path contains an explicit heat-tracking toggle. Its byte is
consumed by the recovered heat update, providing direct evidence for the
subsystem classification.

## Stored values

The recovered Mech state uses 32-bit floating-point fields for:

- a per-update heat-input accumulator at object offset `0xDC4`;
- current heat at offset `0xDCC`; and
- heat dissipation per tick at offset `0xDD0`.

This corrects the earlier working interpretation that these were integers.
Decompiler-inferred pointer types obscured the storage type; the underlying x87
instructions access all three as `float ptr` using `FLD`, `FSTP`, `FADD`, or
`FMUL`.

The input accumulator is reset to floating-point zero during the surrounding
Mech update. Confirmed producers include weapon fire, projectile impact, area
heat sources, the jump jets (`0x1003ABEA`, which an earlier version of this list
called MASC's), and an engine/movement-related path that is not yet fully
classified.

### What a shot heats its target by, and what a splash does not

Read 2026-10-22 in both builds (wave 5's D9, after the owner's flamer note).

**A projectile heats the Mech it strikes once, by its class's `+0x48`**, when
it dies on it: the hit dispatch adds the shot's `+0x58` (copied from the
class's `+0x48` at creation) to the struck Mech's `+0xDC4` before it calls the
damage dispatcher (16-bit `0x100114BA`-`0x100114D0`; 8-bit
`0x1000BF70`-`0x1000BF7E`, where both are 16.16 fixed point and the flamer's
record holds `0x30000`, 3.0, as the 16-bit record holds the float 3.0). Six
records carry it: both flamers 3, the three PPCs 3.5, `cNUKE` 50. **The order
of the frame makes it land**: the 16-bit frame calls every actor's `+0x2C`
method (`0x1003880D`, the physical update, which zeroes `+0xDC4` at
`0x1003887F`) at `0x10047329`, the projectile walk `0x10010EB7` at
`0x1004732E`, then every actor's `+0x30` method (`0x1003A449`, which adds its
own movement heat and calls this update at `0x1003B3FD`, reading `+0xDC4` at
`0x10035B55`) at `0x10047333`, the first behind the frame's running bit
(`[0x100AEAA0]` bit 31); the 8-bit frame does the same in the same order
(`0x1000F5D0`, whose `+0x2C`, `0x10029070`, zeroes `+0xDC4` at `0x100290BA`;
`0x1000BAD0`; `0x1000F610`, whose `+0x30`, `0x1002A430`, reads it at
`0x1002A90A`; called from `0x10033E27`-`0x10033E31`, the first behind
`[0x1008BA24]` bit 31). So
a flamer's cycle of ten projectiles, four ticks apart, heats its target by
**3 per projectile that strikes, 30 for a cycle that all strikes**, over the
cycle's 37 ticks; a held trigger repeats the cycle at its recycle, 181 ticks.

**A splash's heat goes nowhere.** The splash sweep (16-bit `0x10012B59`, 8-bit
`0x1000D0B0`) adds the effect record's `+0x24` times the frame's ticks to the
struck Mech's **`+0xDC8`**, and nothing else in either build names that field
(effect records).
So the persistent fire a flamer's or an inferno's shot sets (effect 10, 1/64
a tick for 905 ticks, riding on the Mech it struck) heats nobody, nor does the
nuke's blast (22). This project delivered that heat to the struck Mech's input
until `RULE` version 59 (a placeholder): 14.1 heat over each fire's life, a
fire for each of a cycle's ten projectiles as far as the scene's bound fire
slots allow (eight on the scenes measured), so one trigger pull of a flamer
heated its target by 143 rather than 30 and took it past 100. See
[ADR 0085](../decisions/0085-a-splash-s-heat-reaches-no-mech.md) (a
placeholder).

**This project caps a flamer's and a PPC's heat at 90, in both presets** (a
departure; wave 5's D10, the PPCs from D10b, `RULE` version 65 and
[ADR 0092](../decisions/0092-a-flamer-brings-a-mech-s-heat-no-higher-than-90.md),
placeholders; the owner's Q1 of stage 11, and of the PPCs "Yes, cap them at
90 if so also. The nuke, no"). Both builds add a flamer projectile's 3 and a
PPC bolt's 3.5 whatever the struck Mech's heat. Here a projectile of weapon
type 8 (`FLAMER`, `cFLAMER`) or 6 (`PPC`, `erPPC`, `cerPPC`) adds its
payload only up to 90, counted with what the Mech's input already holds
that update, and nothing to a Mech at or above 90; the Mech's own weapons,
its movement, terrain and the nuke's 50 are untouched, so a Mech can still
pass 90 by its own doing. **The
90 is the heat the cockpit shows**, which is `+0xDCC` itself: the 16-bit heat
bar draws `int(heat) * width / 100.0` (`0x10029747`; the divisor
`[0x10087314]` = 100.0 at `0x100297D5`) and its dial `heat * 65536 * count /
100` (`0x10029521`, `0x10029593`-`0x1002959F`); the 8-bit bar and dial
(`0x1001D4C0`, `0x1001D650`) multiply the 16.16 heat by the width and divide
by `0x64` (`0x1001D501`-`0x1001D508`, `0x1001D6B4`-`0x1001D6BB`). The
thresholds below (40, 65, 80, 100) are on the same scale, and this
project's HUDs show `HeatState::current` unchanged. So the cap is 90.0 of
internal heat: ten past the overheat latch's 80, ten short of the severe
band. `MERCS_FLAMER_HEAT_CAP=off` (or `MERCS_TARGET_HEAT_CAP=off`, the
same lever by a name that covers the PPCs) restores both builds' rule for
both weapons (every recording made before version 65 replays with it), and
a number tries another cap.

During Mech construction, the chassis configuration's integer `heat` value is
converted to a float, multiplied by a scalar, and stored at `0xDD0`. The
configuration is retrieved through the simulation's archive resource API from the
`MEK` resource group. The `heat` value is therefore the base cooling-capacity
input, consistent with installed heat sinks, rather than a value copied from the
shell's equipment-price catalog.

### The scalar is a constant, and the stored value is exactly `base_cooling / 1310.72`

Evidence type `dynamic`, confidence `confirmed` for the arithmetic, `probable`
for the constant's exact form. Source: five instrumented captures.

```text
dissipation_per_tick = base_cooling * 100 / 131072        # 131072 = 2^17
```

Every capture's logged dissipation resolves to an integer `base_cooling` that
exists in the archive, across four distinct chassis:

| Logged dissipation | Implied `base_cooling` | Configurations in the archive |
| ---: | ---: | --- |
| 0.007629 | 10 | 85 |
| 0.019836 | **26** | **exactly one** |
| 0.021362 | 28 | 13 |
| 0.024414 | 32 | 7 |

The unique case identifies its chassis outright, and that chassis carries no jump
capability — which the same capture confirms independently by holding the `-2`
boost sentinel throughout. **Any capture therefore identifies its own chassis**
through `dissipation × 1310.72`.

### Cooling is not environment-dependent

An earlier revision called the scalar environment-dependent. **Two captures of
the same chassis on two different planets — gravity multipliers 0.8 and 1.1 —
store bit-identical dissipation**, `0x3CC80000` in both, exactly
`base_cooling × 100 / 2^17` with no residue.

The environment-dependent characterisation is therefore **withdrawn** for the
planets tested. It is not disproved in general: two maps do not exhaust the
environment space, and a climate or temperature field could still key it. But
nothing observed requires an environmental term, and a reimplementation should
use the constant until something does.

The project owner independently reports, from extended play across the game's
maps, that heat dissipation behaves identically regardless of planet. Evidence
type `observation`, admissible here as corroboration of a measured result rather
than as its basis — it agrees with the two-planet measurement and widens the
informal coverage well beyond the two maps actually instrumented.

## Per-update arithmetic

For a normal active Mech:

```text
cooling_multiplier = 2 if state == 3, otherwise 1

net_heat = heat_input
         - cooling_multiplier
         * dissipation_per_tick
         * float(frame_delta_ticks)

current_heat = current_heat + net_heat
current_heat = max(current_heat, 0.0)
```

State `3` is consistent with thermal shutdown: entry is controlled by the
overheat path and cooling doubles while it is active. That name remains
probable until the state table or runtime transition is independently checked.

There is no float-to-integer conversion at the update boundary. Fractional
weapon heat and fractional dissipation remain representable and accumulate in
the Mech state.

When player heat tracking is disabled, both current heat and the input
accumulator are forced to zero. The option does not globally disable heat for
non-player Mechs.

## Thresholds and time gates

The four confirmed heat boundaries are `40`, `65`, `80`, and `100`. All four are
stored as **doubles**, at `0x10087F10`, `0x10087F08`, `0x10087F00` and — the one
exception — `0x10087EFC` as an `f32`. The three doubles read `0.0` as `f32`,
which is the hazard this project has hit before; read the width off the
instruction.

The update evaluates them as an **exclusive cascade**, and the exclusivity is
load-bearing:

```text
heat > 100          -> severe branch, and nothing below it runs
80 < heat <= 100    -> take the overheat latch, if it is not already held
65 < heat <= 80     -> the player warning latch
heat <= 65          -> the clear paths
```

- Above `65`, a positive net-heat update can set the player warning latch.
- **In the band `(80, 100]`** the main overheat flag is set and its transition
  tick is stored — *only* there, and only when the flag is not already held.
- After the latch has been held for more than `1,086` ticks, state `3` is
  entered. See [the gate reads the latch, not the heat](#the-gate-reads-the-latch-not-the-heat).
- State `3` exits at or below `65`, after more than `724` ticks from its own
  transition timestamp, **and that is the only path that clears the overheat
  flag**.
- Below `40`, a separate player warning latch can clear after more than `724`
  ticks from its warning timestamp.
- Above `100`, the band splits on **the shutdown override**, and **both
  halves end in the Mech's destruction**. Not overriding and above `100` for
  more than `3,620` ticks destroys it; overriding substitutes a delta-scaled
  random trial that cooks off one live ammunition bin — and, finding none,
  destroys it too. The trial cannot be won at thirty frames a second or
  better, which is why overriding appears to cost nothing. See *The severe
  band* below.

Note that the severe gate reads the **same stored timestamp** the latch uses,
and entering state `3` overwrites that field with the shutdown tick. The severe
gate therefore restarts on shutdown rather than running from the overheat
crossing.

### The severe band: destruction, or the override's ammunition lottery

Read 2026-09-11, on the owner's report that overriding a shutdown costs
nothing, and **corrected twice**. First the two branches were the wrong way
round; then, on 2026-09-11, the override's branch was found to end in the same
destruction the other one does, and the trial that reaches it was found to be
unwinnable at any playable frame rate. The second correction is what actually
answers the owner, and both are kept below because both are mistakes a reading
of this routine would make again.

```text
heat > 100:
    if mech is the player AND [0x100AEA44]->[+1] != 0:   skip the whole band
    if mech+0xE40 & 8:                                   ; the override is held
        if [0x100A6644] != 0 and random_mod(0xFA0 / [0x100A6644]) < 3:
            0x10035915(attacker, mech)                   ; cook off one live bin
    else:                                                ; not overriding
        if now - mech+0xDBC > 0xE24:                     ; 3,620 ticks
            0x10035EF6(attacker, mech)                   ; FULL-UNIT DESTRUCTION
```

**Not overriding is fatal.** `0x10035EF6` is full-unit destruction, which this
project recovered on 2026-09-05 and documents in
[damage-resolution.md](damage-resolution.md); it is the same routine a Mech
reaches by losing its centre torso. So twenty seconds above `100` heat kills a
Mech outright, whatever it is carrying. **An AI actor can only ever take this
branch**, because bit `8` is set by an announcement routine that runs for the
player's Mech alone.

**And overriding is fatal too.** This is the correction of 2026-09-11, and it
reverses the conclusion this section carried for a day. `0x10035915` was read
as an ammunition lottery that does nothing to a Mech carrying no ammunition.
Its walk really is that lottery — the eight body locations, skipping one
already marked destroyed (`+0x26 & 0x2000`), for a critical assignment above
`10,000` whose ton record links a bin with rounds left, handed to the critical
damage handler `0x10036AA9` with the no-explosion flag clear, one bin a visit —
but **the walk is only the first half of the routine**. Every path that finds
nothing converges on `0x10035A6A`, which announces to the local player
(`0x10010AB9(0, -1)`) and then calls `0x10035EF6`. A Mech with no ammunition at
all does not even reach the walk: `0x10035931` and `0x10035941` test
`mech+0x5C` and `mech+0x1A0`, the ton-record pointer and the bin count, and
jump straight to that tail.

So **a laser boat that overrides is destroyed on the first trial it wins**, and
the whole routine is gated on `[0x100AD36C]`, the live-mission damage master
flag the general damage dispatcher reads too (the twenty-second heat death
`0x10035CCF` is not; see [damage-resolution.md](damage-resolution.md), *The
damage master flag*). There is no gap and no reprieve:
overriding trades a deterministic twenty seconds for a memoryless trial, and it
is the shorter of the two on average.

### The trial cannot be won at a playable frame rate, and that is why overriding costs nothing

The trial is `random_mod(0xFA0 / delta) < 3`, taken once an update, and it is
delta-scaled so the *rate* is per unit time — one event per `4000 / 3` ticks,
about **7.4 seconds** at 181 ticks a second. That is the arithmetic. It is not
what happens.

`random_mod` is a cursor over a **fixed 127-entry table** built once from
`rand()` after `srand(0)` — see [`mercs_sim::random`] and
`ai-weapon-decisions.md`. So a trial's chance is not `3 / bound`; it is the
count of table entries satisfying `entry % bound < 3`, over 127. Counted
against the recovered table:

| Update delta | Frames a second | Bound | Winning entries of 127 |
| --- | --- | --- | --- |
| 1 to 6 | 30 and above | 4,000 down to 666 | **0** |
| 7 | 26 | 571 | 1 |
| 11 | 16 | 363 | 2 |
| 12 | 15 | 333 | 2 |

**At any frame rate at or above thirty a second the override's arm can never
run.** That is the answer to the owner's report of 2026-09-11: *there is no
penalty for overriding an emergency heat shutdown*. There is one written down,
and the module's own random source cannot deliver it. It becomes winnable only
below about twenty-six frames a second, at one or two entries in 127 — which is
period hardware in software rendering, and is presumably where whatever memory
of internal damage comes from.

### The player exemption is a cheat code, and it ships clear

Read 2026-09-11; this is the read that decided whether item 8 was a repair or a
departure, and the answer is **repair**.

`[0x100AEA44]` is not a Mech and not an options word. It is a **23-byte buffer**
the loader at `0x10024CF0` allocates and fills from a file: `mw2dif.cfg` in a
single-player game, `MW2NET.CFG` in a network one (`0x10046990`,
`0x100469CA`). The shipped `mw2dif.cfg` is exactly 23 bytes and reads

```text
00 00 01 01 01 01 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00
```

so **byte `+1` is zero**, and the loader's network arm writes it to zero
explicitly (`0x10024D7F`).

What the byte means is settled by its readers. Besides the severe band and the
destruction routine's own repeat of the guard (`0x10035F1A`), the third reader
is the **general damage dispatcher's opening guard** (`0x10037BC6`): if the
damaged object's actor index is `[0x100AEA48]`, the local player, and this byte
is set, the dispatcher jumps to its epilogue and applies nothing at all. It is
**player invulnerability**. Its only setter is a typed **cheat code**, one of
sixteen records at `0x10090360` — a trigger string and two message strings per
record, all XOR `0xA` obfuscated, matched against a 63-character rolling buffer
of typed keys (`0x10025B60`, `0x10025BA3`, `0x10025CE4`).

So nothing is exempt in a shipped game, there is no options toggle to model,
and this project builds no lever for it.

### What this project builds

Both halves, and one departure. See `mercs_sim::mission_runtime`'s
`step_severe_heat` and item 8 of project notes.

- **Not overriding**: the twenty-second gate and full-unit destruction, from
  the stamp the latch wrote or the shutdown overwrote. Where the module reads
  that field **uninitialised** — a Mech carried from at-or-below `80` to above
  `100` in one update never latches, and an alpha strike from a cold start does
  exactly that — this project declines to start the clock rather than reading
  the zero. The module's zero makes the gate true on any tick past 3,620 and
  destroys the Mech on the spot; that is a latent defect, not a rule.
- **Overriding, with ammunition**: the recovered walk, and the explosion's own
  **death arm skipped** — the owner's call of 2026-09-11, *cook the bin, don't
  kill*, which the module has no counterpart for. The damage still lands, so a
  bin that empties the section still kills through the section handler. Without
  it a loaded Mech died on its first episode where a laser boat got three.
- **Overriding, with none**: the departure. **A third** of the centre torso's
  live maximum internal structure per episode — a quarter until 2026-09-11,
  when the owner asked for harsher on learning the module kills outright —
  routed through the ordinary section damage, so the third episode empties the
  section and reaches full-unit destruction by the path an emptied centre torso
  already has. `MERCS_HEAT_OVERRIDE_SHARE` moves the share and
  `MERCS_HEAT_OVERRIDE=classic` restores the module's arm, which kills on the
  first episode instead.
- **The rate**: the shipped rule keeps the *interval* the module's two
  constants describe, `4000 / 3` ticks, and drops the table that cannot deliver
  it. `classic` keeps the draw, unwinnable and all, because that is the
  recovery.

## The gate reads the latch, not the heat

Source: `0x10035A9B`, decompiled and read as instructions. This section replaces
an earlier reading in which the overheat condition cleared whenever heat fell to
the caution threshold.

The shutdown gate is evaluated **before** the threshold cascade, on every update,
and its four conditions are the overheat flag being set, a second flag being
clear, the state not already being `3`, and `1086 < now - stamp`. **None of them
reads heat.**

The flag is cleared in exactly one place. At `0x10035E08` the clear is guarded by
`CMP dword ptr [ECX + 0xdd4],0x3` — the shutdown state — and then by
`CMP EAX,0x2d4` on the elapsed time. A module-wide search for writes to the flag
word at object offset `0xE40` finds 122 accesses; the only ones that clear this
bit are the two in this function, and the only other writers zero the whole word
during construction and reset.

Three consequences, all of which a reimplementation gets wrong by default:

- **Crossing `80` commits the Mech to a shutdown.** Stop firing at `81`, cool to
  zero, and state `3` is still entered on the first update past the gate — about
  six seconds later, at whatever heat the Mech has reached by then. Cooling is
  not an escape.
- **An update that jumps from below `80` to above `100` latches nothing**, because
  the severe branch is exclusive with the latch branch. An alpha strike from a
  cool start therefore does not start the clock; the Mech latches later, when it
  cools back into the band, and the gate runs from *that* moment.
- **The captured interval and the gate are not the same quantity.** The capture
  measured from the `80` crossing; the gate measures from the latch. They agree
  only when the latch was taken on that crossing, which is why the measured range
  does not bound the constant.

`mercs_sim::heat` implements all three, and the second and third are asserted in
its tests.

At 5,494 microseconds per logical tick:

```text
 724 ticks =  3.977656 s
1086 ticks =  5.966484 s
3620 ticks = 19.888280 s
```

The comparisons are strict (`elapsed > threshold`), so transition occurs on
the first update after the stated tick count rather than at equality.

## Shutdown is a fixed tick gate, not a heat level

Evidence type `dynamic`, confidence `confirmed` for the mechanism, `probable`
for the exact constant. Source: a capture that drove heat to shutdown six times
at three different ramp rates on one chassis.

Two readings were pre-registered against each other. A **fixed 1,086-tick gate**
predicts the interval from the 80 crossing to shutdown is constant while peak
heat scales with the ramp rate. A **heat-level trigger** predicts the reverse.

| Ramp, heat/s | Interval, ticks | Peak heat |
| ---: | ---: | ---: |
| 2.19 | 1,017 | **92.98** |
| 2.18 | 1,018 | **92.90** |
| 7.62 | 1,086 | 123.69 |
| 7.50 | 1,069 | 123.68 |
| 5.42 | 1,050 | 230.05 |
| 7.76 | 1,064 | 195.05 |

**The interval varies by 7 percent while peak heat varies by 148 percent.** The
fixed-gate reading is confirmed and the heat-level reading is refuted. The slow
ramp is the decisive pair: its peak heat of 92.9 matches the 92.3 that a
1,086-tick gate predicts, and is nowhere near the ~129 a level trigger would
require.

**The constant itself is not confirmed dynamically.** Measured intervals run from
1,017 to 1,086 with a mean of 1,051, a systematic shortfall against 1,086 that
correlates weakly with ramp rate and is far larger than the ±4-tick sampling
granularity. The two slow reps reproduce each other to a single tick, so it is
not noise.

**The decompiler read this asked for has been done.** It asked specifically which
event stores the transition timestamp, and the answer is above: the first update
whose post-update heat lands in `(80, 100]`, when the flag is not already held.
The comparison is a strict `1086 < now - stamp` on the tick counter, confirmed
as instructions. So the shortfall is **not** an unread comparison.

What it wants now is the captured intervals **re-derived from the raw capture**
with that stamping rule in hand, since the analysis measured from the `80`
crossing and the gate measures from the latch. That is an analysis task, not
another decompiler read and not another capture.

**That re-derivation cannot be done from the captures now on hand.** The three
preserved `M2MTLM` files contain no shutdown at all: run 1 peaks at heat 48.29,
run 3 at 5.80, and run 2 — the only one that gets warm — takes exactly **one**
latch and never shuts down. The six-shutdown session this table reports is not
among them.

### The gate has a condition this specification does not name

Run 2 is nonetheless worth more than the re-derivation would have been, because
it **refutes the gate as currently stated**.

Its heat lands in `(80, 100]` at tick 31,554, which is the latch, and the flag is
cleared only by completing a shutdown. So from tick 32,640 the recovered
comparison `1086 < now - stamp` is satisfied — and stays satisfied. What happens
next:

| Observation | Value |
| --- | ---: |
| Ticks elapsed after the latch | 15,500 |
| Weapon firings **after** the gate expired | 44 |
| Last such firing | tick 44,580 |
| Peak heat after the latch | 105.77 |
| Distinct dissipation values, whole run | **1** |

The Mech kept firing for twelve thousand ticks with the gate's tick condition
continuously true, and dissipation never changed. **No shutdown occurred.**

### The second flag, identified

It is **bit `0x8` of the same flag word at `+0xE40`** that carries the overheat
latch at bit `0x4`. The gate reads, in full:

```text
(flags & 4) != 0        ; the overheat latch is held
(flags & 8) == 0        ; and this bit is clear
state != 3              ; and shutdown is not already running
0x43E < now - stamp     ; and 1,086 ticks have passed
```

Its whole lifecycle is now recovered:

- **Set** in exactly one place, `0x10017966`, guarded by the overheat flag being
  set and this bit not already being set. The same block emits a message and a
  sound before setting it, so it is a **one-shot announcement**, not a state
  poll.
- The routine holding it, `0x100176CB`, runs **only for the player's Mech** —
  it compares the object's identity against the player global and returns
  otherwise — and only when the module global `0x10099F98` is nonzero. It has a
  single caller.
- **Cleared** in exactly one place at this offset: the heat update's `heat <= 65`
  branch. A second `AND 0xFFF7` two instructions away in the per-Mech update acts
  on `+0xE42`, a **different** halfword, and is not this bit.

So while that announcement path runs, a player's Mech latches, announces, and is
then held out of shutdown until its heat returns to `65` — which is precisely
what run 2 shows.

### The second flag is the shutdown override, and it is an action

The full guard on the setting block — the earlier reading stopped one condition
short — is:

```text
DAT_100A708C != 0        ; a one-frame command latch
and displayed state != 3 ; not already shut down
and (flags & 4) != 0     ; the overheat latch is held
and (flags & 8) == 0     ; and not already overridden
    -> message, sound, flags |= 8
DAT_100A708C = 0         ; consumed unconditionally, on every pass
```

`DAT_100A708C` is set in exactly one place, `0x100272D9`: a bare case arm in the
input dispatcher's jump table, which does nothing but store `1`. So the chain is
**player command -> one-frame latch -> cockpit routine -> override bit -> gate
blocked**, and the bit clears when heat returns to caution.

Three properties follow, and they are what make the rule usable:

- **It is an action, not a setting.** The latch is consumed and cleared every
  pass whether or not it fired, so an override is one press.
- **Pressing it while cool does nothing**, because the overheat latch must
  already be held.
- **One press buys one overheat's worth of suppression**, because the only clear
  is heat returning to caution.

**And the paradox of the previous revision dissolves.** In ordinary play nobody
presses override, the latch stays zero, bit `0x8` is never set, and the gate fires
normally 1,086 ticks after the latch. Reference run 2's operator was driving heat
to 105 on purpose for a heat capture and pressed override, which is why that run
shows twelve thousand ticks of firing and no shutdown.

`mercs_sim::heat` now carries it as `HeatState::shutdown_inhibited`: a **caller**
sets it on the player's command, and the kernel owns only the clear — which is
the original's division exactly.

### `0x10099F98` is the view mode, and merely gates the cockpit routine

It is **three-valued**, and one site cycles it:

```text
DAT_10099F98 = (DAT_10099F98 + 1) % 3
```

Mission start sets it to `2`. It is exposed through an id-keyed getter as option
`0x2A`, and it is the **outer** condition on a cluster of adjacent globals —
`0x10099F9C`, `0x10099FA0`, `0x10099FA4` — that the cockpit drawing helpers test
individually inside it. A three-state mode that gates HUD drawing and is cycled
by a key is a **view mode**.

So the announcement path, and with it the shutdown inhibit, is active whenever
the player is in a HUD-bearing view and not in mode `0`.

So `0x10099F98` decides only whether the cockpit routine runs at all. It is
**not** the override — an override would not be three-valued, would not be cycled
modulo three, and would not gate HUD drawing. The override is the command latch
above, and mistaking the routine's *enabling* condition for its *triggering* one
is what produced a revision of this document claiming the player could never shut
down.

**The reimplementation now carries the condition** as
`HeatState::shutdown_inhibited`, defaulting to `false`. That reproduces the
current behaviour rather than changing it: the gate has the shape the original
has and a caller can drive it, but nothing sets it, because setting it on every
overheat would stop the player ever shutting down and that is its own wrong
answer. The soak's shutdown count remains an upper bound.

Do not treat 1,086 as settled dynamically. The **mechanism** is, from both sides:
statically it is a tick comparison with no heat operand, and dynamically the
interval varied 7 percent while peak heat varied 148.

## Reimplementation consequence

Classic mode should retain `f32` heat storage and operation ordering, strict
time comparisons, the environment-adjusted cooling capacity, and the doubled
shutdown cooling rate. Tests should include fractional weapon heat, a
multi-shot update, and exact/equal/one-past threshold ticks.

Enhanced mode can use higher precision and configurable shutdown rules, but
those changes should be explicit rather than accidental consequences of a
modern fixed-step loop.

## The shutdown cue

**The heat shutdown sounds nothing** (corrected 2026-10-02, in both builds).
Its arm (`0x10035BF1`; 8-bit `0x1002741C`) writes the lifecycle state `3`
and posts *Shutting down* (entry 13), and that is all. `MECSHTD1` (`0x107`,
`0x1003BB43`) is **the power key's**: the player's power arm in `0x1003B7DD`
plays it only when `[0x100AD364]` is −1 (`0x1003BA39`), which
`SHUTDOWN_MECH` (action 85, `0x1002728A`) alone sets, then writes state `3`
(8-bit `0x1002B308`). This said the heat's arm played it, from the one-shot
enumeration of 2026-09-05, and the runtime played it on every Mech's heat
shutdown; now `MechState::shutdown_pending` is set by the power key alone.

**What the original shows for the heat** (read 2026-10-02, both builds,
every reader of `+0xDCC` and of `+0xE40 & 4` and `& 8` listed): the HUD's
bar, dial and label, steady, never blinking; *Heat level critical* once as
the heat rises past 65 (re-armed only after 724 ticks below 40); *Shutdown
sequence initiated* with `MECOVHW1` once as the latch is taken; and on the
override `MECBSOXX` with *Shutdown sequence overridden*. **No palette fade,
tint or flash reads the heat, the latch, the override or the shutdown, and
nothing loops or repeats**; above 100 it is silent until the destruction.
The 8-bit build compares the 16.16 heat's integer part (`> 100`, `> 80`,
`<= 65`, `< 40`), so its bands begin a degree later. **The latch's other
clear**: an overridden Mech that cools to 65 clears `& 4` with `& 8`
(`0x10035E82`; 8-bit `0x100275DB`), which `heat.rs` already does.
