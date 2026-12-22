# Primary Mech movement

Status: control ramps and axis ownership, chassis movement, ground and jump
steering, articulated presentation, collision query/response, and landing
damage confirmed; **the throttle's centring and its `1/64` full scale are
recovered, and the HUD's speed conversion — which the decompiler drops — is
recovered with it**

## Source identity

- Simulation module: `mercsw.dll`
- SHA-256:
  `0E3D7CCCB004EB7DC9FF8F6E9935AE1A9A71DEE3A69E52DBFD1CF42543662376`
- Primary physical movement update: preferred address `0x1003880D`
- Per-Mech control/gameplay update: `0x1003A449`
- Timestamped ramp helper: `0x100253ED`
- Collision solver: `0x10034470`
- Collision damage paths: `0x100350FB`, `0x1003519E`, `0x100353AF`
- Chassis construction: `0x1002F9E0`
- HUD speed consumer: `0x100696CB`
- Throttle neutral `1/64`: `0x10087F48`; continuous throttle write:
  `0x1003AA34`–`0x1003AA46`; full-throttle shortcuts: `0x1003A9CC`,
  `0x1003AA0A`; centred dead zone `1/2048`: `0x10087F3C`; reverse
  halve/negate: `0x10087F64`, `0x10087FDC`
- HUD speed conversion, three x87 operations at `0x10069740`–`0x1006974C` on
  `0x100883A8` (`63356`), `0x100883AC` (`10002`) and `0x100883B0` (`1.5`)
- Evidence type: `static`, two instrumented captures, and independently written
  Rust edge-case tests

Addresses apply only to the exact module hash above.

## The command block runs in state 2 alone

`0x1003A57E` gates the whole pilot command block — `0x1003A58B`–`0x1003AA92`,
the throttle, the reverse, the turn, the **torso**, the jump and the fire
writes — on the lifecycle `+0xDD4 == 2`, [`movement::power::RUNNING`]. Every
actor takes that gate, so:

- a Mech that has not finished its spawn start-up commands nothing for the six
  to eight seconds it takes, and
- a Mech that has shut down — the heat update writes `+0xDD4 = 3` itself —
  holds every ramp target where the shutdown found it, torso included.

`MechState::step` asks `power.running() && !heat.shut_down`: the module has one
field because the heat update writes the lifecycle, and this project has two
that must agree. Built 2026-09-07 after the owner flew a shutdown and found the
torso still panning and a starting Mech driving off; the soak moved to
`0x84005f2c97a6ddf3` on the AI half of it, measured by spawning AI actors
running and watching the old fingerprint come back.

## Control-to-motion pipeline

Movement does not feed raw input directly into the world transform. The Mech
state contains five adjacent 16-byte ramp records:

```text
Ramp {
    i32 last_absolute_tick
    f32 target
    f32 current
    f32 duration_ticks
}
```

The physical update invokes the same helper for all five records before reading
current control values. Their exact ownership is torso pan, torso tilt, signed
speed, leg/world yaw rate, and normalized throttle, respectively. The speed
path is:

```text
raw normalized movement input
    -> normalized-control ramp
    -> subtract neutral value 1/64
    -> multiply by chassis movement capacity
    -> signed-speed ramp
    -> ground-drive velocity target
```

The ramp update is:

```text
difference = target - current

if abs(difference) < 1e-7:
    current = target
else:
    step = (absolute_ticks - last_tick) * difference / duration_ticks
    current = current + step, clamped to target if the step would overshoot

last_tick = absolute_ticks
```

This is exponential-like when called repeatedly because each step uses the
remaining difference, not the original transition span.

**The signed-speed ramp's duration is `90.5` ticks — half a second at 181 — and
it is the ordinary running value, not a MASC one.** This paragraph previously
named only MASC-active control as setting it, which read as though `90.5`
belonged to MASC. Reference run 0005 logged movement `+0x30` directly and
settles it: `36.2` from spawn until the first drive command, then **`90.5` for
the remaining 6,556 records**, on a run that never engaged MASC at all — the
boost charge held `1810` and its control byte `0` for all 8,145 records. MASC
also multiplying the speed target by `1.5` is unaffected and stands.

**That duration is the whole of how much momentum a Mech appears to have**, and
this project had it at 45. The owner flew the reverse and reported the
transition from full forward carrying less momentum than they expected; the
capture says by how much. The original crossed zero **58 ticks** after the
target flipped, where a 90.5-tick ramp predicts **56.1** and a 45-tick one
predicts **27.9**. Corrected in `movement::SIGNED_SPEED_RAMP_TICKS`.

The `45` this project used is a *control-ramp* figure and a **minimum** at that,
and it was never measured — reference run 0003
lists "drive response >= 45 ticks" under **Not measured**, because the throttle
segment it would have come from was compromised by its marker key. Conflating
the control ramp with the speed ramp is what made a Mech turn its speed around
twice as fast as the original does.

What swaps `36.2` for `90.5` is **the walk cycle** (read 2026-12-23, [MASC](masc-timing.md)):
the block that writes `90.5` runs only while the cycle stands on a key flagged
`0x010` (`actor[+0x80]` bit 1, `0x1003B02E`), so the first such key of the first
stride writes it, and nothing writes `36.2` back. It was never the lifecycle state,
which reached `2` at tick 1,129 while the duration held until tick 5,311.

## Chassis movement capacity

Construction converts the serialized MEK movement integer to runtime `f32`:

```text
movement_capacity = f32(serialized_movement) * f32(105.49)
```

**The capacity is neither the speed nor even fixed per chassis.** Mission setup
divides the stored capacity by the planet's gravity multiplier, once:

```text
FLD  float ptr [ECX + 0xDB8]   ; capacity, as the constructor wrote it
FDIV float ptr [0x1009014C]    ; / gravity multiplier
FSTP float ptr [EDX + 0xDB8]   ; written back, so every later reader sees it
```

`0x1009014C` is the multiplier itself, computed at environment setup as
`per_map_gravity / 0.0296` and therefore one of the six authored values from
`0.3` to `1.2`. **Low gravity makes a Mech faster, in inverse proportion**: a
movement-5 chassis reading `78 kph` on a standard world reads `261` on a `0.3`
world. That is a headline property of light maps, not a rounding effect, and it
means a speed measured in one mission cannot be compared with one from another
without knowing both planets.

**Every actor's, not only the player's** (read 2026-10-20 for wave 5's G9).
The division is in the spawn path both the player and every AI actor take,
right after the actor's AI configuration is copied (16-bit `0x10038545`,
after `0x10007F35`; 8-bit `idiv [0x1006EE34]` at `0x10028EEB`, after
`0x100050B0`), and the physical update reads one per-map gravity for every
actor's fall (16-bit `[0x10090148]`, 8-bit `[0x1006EE30]`). This project's
assembly gave the AI actors the map's gravity before it installed them, so
until `RULE` version 43 every AI actor ran on 1.0 and 100,000: spa2's
movement-4 fighters crossed their 3 km at 6.59 units a tick where both builds
fly them at 21.98. Corrected in both presets (`mercs_sim::actor_gravity`,
ADR 0065).

**The space stations run at both builds' pace, and spa3's cave does not**
(read 2026-10-24 for wave 5's R17; ADR 0097, a placeholder). spa1 to spa3
author 19,660, 0.299988 g, in both builds' arithmetic (16-bit
`0x10070F49`-`0x10070F58` and `0x1001F56E`-`0x1001F57A`; 8-bit
`0x1006404D`-`0x10064061` and `0x10015F5F`-`0x10015F73`), and the
multiplier has no reader in either build but this division and the debris
throw (16-bit `0x10014BDF`, 8-bit `0x1000EB56`). Neither build changes its
tick pace by map: the clock update's eight-times modifier is a console
toggle and its quarter-speed flag has no writer (16-bit `0x10015F3D`, 8-bit
`0x1000FB55`). So on a station a movement-4 chassis runs 40.00 m/s (16-bit)
or 39.99 (8-bit) where it runs 12.00 at 1 g, its acceleration with it (the
90.5-tick ramp is per chassis), its jets 100 m/s in plan, and it falls and
its jets fight at 2.942 m/s²; this project measures the same (40.00, 1.46 s
to 90%, a second of jets at a run carrying it 583 m). **Since `RULE`
version 69 (both presets) spa3scn1 alone divides every actor's movement by
1.0 g instead** (`mercs_sim::spa3_pace`, `MechState::pace_gravity`; the
owner's exception for "the tiny cave of spa3"): 12.00 m/s, 7.4 m/s², 175 m,
the fall and a jump's rise unchanged. `MERCS_SPA3_PACE=original` is both
builds'.

Then the control update centres the throttle before scaling it, and that whole
computation is four lines:

```text
centred   = throttle_ramp_current - 1/64      ; neutral, f32 at 0x10087F48
if centred < 1/2048: centred = 0              ; ONE-SIDED here, f32 at 0x10087F3C
commanded = centred * movement_capacity
if commanded != 0 and actor_mode == 2:        ; reverse
    commanded = commanded / 2.0 * -1.0
```

The centred control travels **`1/64`** at full throttle, so a movement-5 chassis
commands `527.45 / 64 = 8.2414` units a tick. Full throttle is
`movement * 1.6483` units a tick, which is **`movement * 300` world units a
second** — see [how the `1/64` was pinned](#how-the-164-was-pinned-and-what-it-costs-in-metres).

Two consequences that are easy to miss:

- **The dead-zone test is one-sided**, confirmed at instruction level: `FCOMP`
  against `+1/2048` and `TEST AH,0x1`, the less-than flag, with no `fabs`
  anywhere near it. Every negative centred value — every reverse demand —
  becomes zero, so **this path never commands a negative speed**. This is
  specific to the control update; the physical update's band on the signed speed
  at `+0x2C` is **symmetric**, using the same constant and its negation at
  `0x10087F40`. Two dead zones, two quantities — do not generalize this one.
- **Reverse is the actor-mode branch**, `commanded / 2.0 * -1.0`, and reaching it
  needs actor movement mode `2`. See below: on this reading **a Mech never
  does** — and see [the second observation against that](#a-second-observation-against-a-mech-never-reaches-mode-2),
  which is collision rather than speed and points the same way.
- The value is **converted** before it is displayed as kph, by a factor of
  `9.5015`; see below.

### The display converts, and the conversion is invisible to the decompiler

**This section previously said the opposite, and that error cost this project a
tenfold speed fault.** It is corrected in place rather than removed, because the
reasoning that produced it is the interesting part.

The HUD speed consumer computes `sqrt(vx² + vy² + vz²)` over the world velocity
at object `+0xE28/+0xE2C/+0xE30`, converts it, calls `ftol`, and prints with
`"%d kph"`. The decompiled C reads

```c
sqrt(...);
local_8 = ftol();
```

which shows no conversion at all. The instruction stream shows three:

```text
1006973d  FST   float ptr [EBP + -0x50]
10069740  FMUL  float ptr [0x100883a8]     ; 63356.0
10069746  FDIV  float ptr [0x100883ac]     ; 10002.0
1006974c  FMUL  float ptr [0x100883b0]     ; 1.5
10069752  CALL  ftol
```

The value is on the FPU stack across all three, so Ghidra drops them — the same
hazard [`trig_partner`'s missing `fadd`](ai-targeting-and-navigation.md) was, in
the same document, recorded as a method note, and repeated anyway.

Each of the three constants has **exactly one reference in the whole image**,
this one, so the conversion belongs to the display and nothing else reads it.
Their product is `63356 / 10002 * 1.5 = 9.50150`, and the order is preserved in
the reimplementation because it is three separate `f32` roundings.

So **an on-screen reading is `velocity * 9.5015`, not the velocity**. Every
inference in this project that equated the two is void; they are listed under
[how the `1/64` was pinned](#how-the-164-was-pinned-and-what-it-costs-in-metres).

`mercs_sim::movement::classic_displayed_speed` is that path.

The **sign** is applied separately, and is not part of this magnitude: the same
function negates the figure and turns the indicator blue when `+0x2C` falls below
`0.0`. So a negative on-screen reading is still a magnitude measurement — the
sign is a display convention keyed on a different field. See
[the observation that pins it](#the-observation-that-pins-it-and-the-threshold-that-makes-it-binding).

### How the `1/64` was pinned, and what it costs in metres

**Three independent readings, and they agree.** None of them is a screen
reading, which is deliberate: the screen converts, and fitting a constant to a
converted figure is what produced the `5/32` this replaces.

*From the module.* The continuous throttle path is four instructions and names
its own scale:

```text
1003aa34  FLD   float ptr [ECX + 0x8]      ; the device axis
1003aa37  FMUL  float ptr [EDX + 0xde4]    ; a damage multiplier, 1.0 undamaged
1003aa3d  FADD  float ptr [0x10087f48]     ; + 1/64, the neutral
1003aa46  FSTP  float ptr [EAX + 0x48]     ; the throttle ramp's target
```

**And `+0xDE4` has a second reader, which is a gate rather than a scale.**
`0x1003AC95`, in the ground steering arm, tests it against zero — see
*The standstill steering guard* below.

So the centred control **is** that axis. `+0xDE4` is not a scale to recover: the
movement spawn path seeds it to `1.0` and the actuator handlers drop it to `0.4`,
`0.2` or `0` as legs are damaged. And two "throttle to maximum" shortcuts —
forward at `0x1003A9CC`, reverse at `0x1003AA0A`, differing only in the
`REVERSE_DIRECTION` byte they set first — write `1/32` to the ramp's target *and*
its current. `1/32 - 1/64 = 1/64`.

*From the AI, which writes the same field.* The AI's throttle rule produces
`0.015625` at its fastest, `0.0125` when closing — four fifths — and `0.0015625`
as its floor, a tenth. Those are literal values for the same axis, so the AI's
maximum **is** the axis maximum, and it is `1/64`. See
[AI targeting and navigation](ai-targeting-and-navigation.md). The avoidance
crawl is `1/256`, a clean quarter of full throttle on this scale and an
implausible 2.5 % on the old one.

*From the world.* `capacity/64` per tick is

```text
105.49 * 182.0167 / 64 = 300.0 world units a second, per movement point
```

and the gravity constant fixes a world unit independently: `0.0296` units per
tick squared is `0.0296 * 182.0167² = 980.65` units a second squared, which is
`9.8065 m/s²` **exactly when a world unit is a centimetre**. On that scale full
throttle is `movement * 3 m/s` — BattleTech's walking rate of one movement point
per 30-metre hex per ten-second turn, reproduced to three figures. The same
scale makes a Timber Wolf's 1,155-unit model 11.55 m, and the weapon catalogue's
implied ranges 108 m for a flamer through 1,784 m for an `ArrowIV`.

Three constants — `105.49`, `0.0296` and `1/64` — lock together against one unit
and one tick rate. That is what makes this a recovery rather than a fit.

### The residual: bounded, and split in two

The compiled arithmetic predicts a **displayed** figure of `movement * 15.661`,
and every reported on-screen reading is about 4.7 % above it:

| Chassis | Movement | World | Predicted | Read |
| --- | ---: | ---: | ---: | ---: |
| Timber Wolf `TBR00STD` | 5 | 1.0 | 78 | **82** |
| Jenner `JEN*` | 7 | 1.0 | 109 | **114** |
| Zeus `ZEU00STD` | 4 | 0.8 | 78 | **79–81** |
| Bombardier `BMB00STD` | 4 | 0.8 | 78 | **81** |

The movement values are **confirmed from the archive** rather than assumed —
`TBR00STD` is 5, every `JEN*` is 7, and `ZEU00STD` and `BMB00STD` are both 4 —
so the premise of the table holds and the gap is real.

**Inverting the two exact readings bounds the factor the original must be
applying.** A display truncates, so a reading of `82` on a movement-5 chassis
puts the factor in `[82/8.2414, 83/8.2414)` and a reading of `114` on a
movement-7 one puts it in `[114/11.538, 115/11.538)`:

```text
movement 5, reads 82     factor in [9.9498, 10.0711)
movement 7, reads 114    factor in [9.8804,  9.9671)
intersection                       [9.9498,  9.9671)
```

That window is the useful product of this section, because it refutes candidates
rather than merely failing to confirm them:

| Candidate factor | Value | Inside the window |
| --- | ---: | --- |
| compiled `63356 / 10002 * 1.5` | `9.50150` | **no** |
| `65536 / 10002 * 1.5`, the transposition below | `9.82843` | **no** |
| true kph × 1.5, `182.0167 * 3.6 / 100 * 1.5` | `9.82890` | **no** |

**Two hypotheses this document previously offered are therefore dead**, and both
were mine: the transposition does not reach the readings, and neither does the
run-speed reading it was derived from. They fall 1.3 % short of the window rather
than the 4.7 % the compiled constant falls short by, which is progress on the
*constant* and not on the *observation*.

**Gravity is ruled out too.** The authored multipliers are six values — `0.3`,
`0.7`, `0.8`, `1.0`, `1.1`, `1.2` — 25 % apart, and closing a 4.7 % gap would
need `0.954`. No authored value is within reach of it.

So the residual is two separate things:

- **3.3 %, in the compiled constant.** See the transposition below. This is a
  property of the original, not of the reading.
- **1.3 %, between even the corrected constant and the readings.** Nothing in the
  traced path supplies it, and static analysis is now exhausted of candidates.

The likeliest home for the last 1.3 % is **the observation, not the arithmetic**:
the physical update's slope term at `0x100397FE` adds `gravity * slope / dt` to
the signed speed on any gradient past the limit, in the direction that makes a
reading come in *high*. A reading taken while walking downhill reads above the
commanded speed by construction.

~~**The next attempt should be a controlled reading, not more decompiling**~~ —
**that reading has been taken, and it locates the residual.**

Reference run 0005, flat ground,
throttle held to a plateau, every term logged. Evidence type `dynamic`.

```text
+0xDB8  = 383.60318  =  105.49 * movement 4 / multiplier 1.1  =  383.600
axis    = 1082/65536 =  0.01651001, held on 4,170 records
speed   = 6.33329 units a tick
HUD     = trunc(6.33329 * 9.5015) = trunc(60.176) = 60        <-- operator read 60
```

**The window above is refuted.** This section inverted two play readings to bound
the display factor in `[9.9498, 9.9671)` and ruled the compiled `9.50150`
outside it. That inversion held the *movement-to-world* half fixed and charged
the whole gap to the display. With the world speed measured directly, the
compiled factor reproduces the indicator exactly. **The display path is not where
the residual lives**, and `105.49` is confirmed to five figures besides — along
with the map multiplier dividing, which the `World` column above assumed.

**The residual is the full-scale throttle.** The derivation assumes full throttle
centres the control at `1/64 = 1024/65536`; the measured axis reaches
`1082/65536`, **5.66 % higher**. Applied to the table above, a Timber Wolf goes
from a predicted 78 against a read 82 to a predicted **82**. Every row was low by
4 to 5 in one direction; corrected, they are within 0 to 2 with no consistent
sign.

**It is located, not yet attributed, and the kernel constant does not move.** The
axis rests at `-120/65536` rather than at zero, which is an input device's
calibration signature and not a designed control; and the keyboard's
throttle-to-maximum shortcuts write `1/32` to the ramp directly, centring to
exactly `1/64` and bypassing the axis. This run measured the analogue path only.


### The throttle is two controls, and only one of them was measured

The shipped key maps name three throttle controls, and they do not share a path:

| Map | Control | Key | Path |
| --- | --- | --- | --- |
| `INPUTW.MAP` | `throttle_plus` / `throttle_minus` | `=` / `-` | incremental; ramps the axis at `drive + 0x08` |
| `GAMEKEY.MAP` | `THROTTLE_STOP` … `THROTTLE_FULL` | `1` … `0` | discrete; `throttle_set` |

Run 0005's operator **held `=`**, so the capture measured the incremental path
only, and `1082/65536` is where that ramp landed.

**The discrete path names the full scale outright.** The handler at `0x10027656`:

```text
if step != -1:
    [0x100A7AF0] = f32(step) * [0x100872D4]      /* 0x1002765C - 0x10027665 */
    throttle_set = 1                              /* 0x1002766B */
```

and `[0x100872D4]` is **`0.0017361111` — exactly `1/576`**. That constant is
not arbitrary: **`576 = 64 x 9`**, so a nine-step scale from stop reaches
`9/576 = 1/64` at its top. The step size *is* the documented full scale divided
into nine positions, which is a fourth independent line for `1/64` and the
cleanest of them.

**So the incremental control overshoots the discrete one.** `1082/65536` is
`9.51/576` — about half a step past the top of the nine-position scale. The
4.7 % residual in the play readings is that overshoot, and those readings were
taken the same way this capture was.

**What is not yet pinned** is whether `THROTTLE_FULL`'s step index is `9` or
`10`; the derivation sits in a region that a linear sweep will not resync
through, and it was not chased. That makes the remaining test sharper rather
than weaker, because it separates three hypotheses at once.

**Press `0` — `THROTTLE_FULL` — and read the indicator. Three outcomes, and they
are exhaustive:**

| Reading | Means | Consequence |
| ---: | --- | --- |
| **56** | step index 9, full scale `9/576 = 1/64` | `CLASSIC_THROTTLE_FULL_SCALE` is right; the residual is the `=` ramp overshooting, and the old readings inherit it |
| **63** | step index 10, full scale `10/576` | the constant becomes `10/576`, and the `=` ramp sits between the two |
| **60** | the discrete and incremental paths agree | both land on `1082/65536`, and that becomes the constant |

It is one key press on a Mech already standing on flat ground.

**It was 4.7 % against a tenfold error, and the tenfold error is the one that was
making Mechs unplayable.**

#### The transposition, which explains the constant and not the reading

The recovered walking speed is `movement * 10.8 kph`, which for a movement-5
Timber Wolf is **54 kph — the canonical BattleTech walking speed for that chassis,
exactly**. And the display's third constant is `1.5`, which is BattleTech's own
run-to-walk ratio. So the HUD shows a **running** speed: `walking kph * 1.5`.

On that reading the first two constants should convert units a tick into kph,
which is `182.0167 * 3.6 / 100 = 6.5526`. The compiled pair gives
`63356 / 10002 = 6.3343`, 3.3 % short. **`65536 / 10002 = 6.5523`** agrees to five
figures, and `63356` is a digit transposition of `65536`.

The agreement is close enough that the *intent* is settled — the display means
`true kph * 1.5` — while the readings above show the corrected value still does
not reach them. So this explains why the compiled constant is what it is, and
does not explain the observation.

Two things follow either way:

- **The engine's "kph" is a run-speed figure, not the Mech's actual ground speed.**
  A Mech displaying 78 is travelling 54 kph.
- **A shipped constant can be wrong in the original.** `63356` reaches the screen
  in every copy of the game; reproducing it is fidelity, and "correcting" it to
  `65536` would be a divergence. This project reproduces `63356`.

### Three withdrawn readings, recorded so they are not repeated

Four attempts at one number, which is why this document warns about it so much.

- **`capacity` itself.** `throttle * capacity` for the whole of the project's
  early life, making every Mech 6.4 times too fast. Nothing caught it because no
  other recovered quantity was in units per tick to compare against; recovering
  **projectile speed** supplied the first cross-check and it failed immediately,
  a Mech outrunning its own laser bolt.
- **`capacity / 64`, withdrawn wrongly.** This was correct, and it was discarded
  because it "put a Timber Wolf at 8 kph". It did not: it puts one at 78 on the
  HUD, and the 8 came from reading the raw magnitude as the displayed figure.
  **The withdrawal, not the reading, was the error.**
- **`capacity * 5/32`.** What replaced it, on two legs that both broke. The
  screen leg assumed the display applies no conversion. The module leg was the
  compiled `0.15625` at `0x10087FE4`, which has one reference — and reading it
  shows it divides a per-chassis accumulator at `+0xDC4` scaled by `+0xDD0`:

  ```text
  1003b2a0  FLD   float ptr [EAX + 0x4c]     ; throttle current
  1003b2a3  FSUB  float ptr [0x10087f48]     ; - 1/64
  1003b2ac  FMUL  float ptr [ECX + 0xdd0]    ; a per-chassis rate
  1003b2b2  FDIV  float ptr [0x10087fe4]     ; / (5/32)
  1003b2bb  FADD  float ptr [EDX + 0xdc4]    ; into an accumulator
  ```

  A divisor in an unrelated accumulation is not a control's full scale. **"One
  reference, and it divides the same quantity" is a coincidence of shape, not
  evidence of meaning.**

`5/32` is exactly **ten** times `1/64`, and the HUD's conversion is `9.5015`.
Their ratio is `1.05`, which is why the reimplementation's *displayed* speed
looked very nearly right for the whole period its world speed was tenfold wrong.
**Two errors nearly cancelling in the one place anybody looks is the reason this
survived five sessions of play-testing.**

### What gates the drive block, which is not the lifecycle state

The control update seeds a local flag to `1` at `0x1003A479` and clears it at
`0x1003A4C7` under exactly one condition: bit `0x1` of the **actor's** flags word
`+0x14`. That flag is tested at `0x1003AF9B`, and clearing it jumps over the
whole drive block — the commanded-speed write at `0x1003AFD7` included.

**`+0xDD4` is not consulted in that path.** The lifecycle state gates the
collision solver's eligibility and the jump block's third guard; it does not gate
driving. An actor therefore *does* move during the six-to-eight-second start-up
the state machine steps through, while being ineligible for its own collision
sweep — which looks like an oversight and is what the code says.

What bit `0x1` of `+0x14` means is unattributed. It is not the lifecycle state:
the start-up arms write the same word at `0x1003B481`, `0x1003B57F` and
`0x1003B5BC`, and they touch bits `0x2000` and `0x10`, never bit `0x1`.

### Reverse is a class-4 behaviour, and on these rules a Mech has none

The throttle-band helper classifies the ramped control and, at the end, does two
things:

```text
if REVERSE_DIRECTION:            reverse_state = 2
if raw_class == 4:               movement_mode = reverse_state
```

`REVERSE_DIRECTION` is input-object byte `+0x30`, named by the installed maps and
written by the control update's two throttle shortcuts — one sets it, the other
clears it. It sets the reverse **state** for every class.

> **Confirmed at instruction level, and the addresses are now here.**
> `0x10028BA5` reads drive byte `+0x30` and `0x10028BB0` sets actor `+0x88` to
> `2` from it; `0x10028BBD` tests the raw class against `4` and `0x10028BCE`
> copies `+0x88` into `+0x84`. The consumer is `0x1003AFF2`, which tests actor
> `+0x84` against `2` before the halve at `0x1003B001` and the negate at
> `0x1003B013` — and `0x10087FDC`, the `-1.0`, has exactly one reference in the
> module, so that is the only negation there is.
>
> **A previous revision of this note claimed no reader of `+0x30` existed in the
> drive path. That was a bad sweep, not a finding**, and it is withdrawn: the
> reader is in the `0x10028???` range, which the sweep enumerated and the reading
> of it skipped. The block above stands as written.
>
> The byte **cannot** simply be wired to negate a Mech's speed even so:
> manoeuvre 8 sets it too, and that arm demonstrably closes. See
> [the unstick](ai-targeting-and-navigation.md#arm-10-the-unstick-and-the-one-thing-in-it-that-could-free-anybody).

**Only raw class 4 copies that state onward to the actor's movement mode**, and
the drive's halve-and-negate tests the *mode*, not the state. Raw class 4 is
tanks and one vehicle family; a Mech is raw class 1.

So on the recovered rules, for a Mech:

- the commanded speed is non-negative, because the dead zone is one-sided; and
- nothing negates it, because the movement mode is never `2`.

Which says a Mech has no reverse — and **the project owner confirms a Mech
visibly reverses in the original.** The observation is not in doubt, so the trace
is incomplete: **there is a path to a negative signed speed that this reading did
not find.**

### ~~A second observation against "a Mech never reaches mode 2"~~ — withdrawn

**This section rested on two different fields being one field, and they are not.**
The reverse rule above tests `actor->[0x84]`. The collision gate below tests
`movement->[0xDD4]`, which is not a movement mode at all: it is the actor's
lifecycle state, stepped on a timer by the control update's eight-way dispatch at
`0x1003B41E`, and every actor reaches `2` six to eight seconds after it spawns.

So the collision observation was never evidence about reverse, and the argument
this section built from it does not stand. The section is kept because the two
mechanisms it ruled out were ruled out correctly and a later reader would
otherwise re-check them. See project notes.

The original text follows, with only this correction added.

`0x1003450A` runs the **collision solver** only for the player's actor or for one
whose ~~movement mode~~ **lifecycle state** is `2` or `4`; every other actor has
its collision counter cleared without any test being run. ~~On the reading above,
no AI Mech would ever collide with anything.~~ **Every live AI Mech satisfies it
once it has finished starting up**, which is the whole of why AI Mechs collide,
and the labelled inference `mercs_sim` carried for it has come off.

**The project owner reports that AI Mechs collide with one another and cannot
intersect**, and the two mechanisms that could deliver that without mode `2` were
both checked and neither survives:

- **not the avoidance pass.** Its per-hit dismissal at `0x10064806` takes one
  argument and no target, so an actor's probes really do treat every other actor
  as an obstacle — but AI states 1, 9 and 10 run no avoidance pass at all, and
  the interpenetration this project measured on `dou1scn1` was between two actors
  both in state 10.
- **not manoeuvre 8's abandon condition** at `0x10063A7B`, which reads the
  collision counter off the AI actor's own movement object and would be dead code
  under a gate that never lets an AI actor set it.

~~So two independent observations — a Mech that visibly reverses and Mechs that
visibly collide — both require a path into movement mode `2` that this reading
has not found.~~ **Only one does.** Mechs colliding is explained by the lifecycle
state and needs no unfound path; a Mech that visibly reverses still does, and it
is now alone. The offset-search blind spot below remains why an offset search
cannot find the write.

`mercs_sim` runs the sweep on the recovered test rather than on an inference. See
[actor collision](actor-collision.md).

#### The observation that pins it, and the threshold that makes it binding

`0x100696CB` reads the player's movement object as
`actor_table[player] + 0x20` and does two separate things:

```c
shown = ftol(sqrt(v.x² + v.y² + v.z²));        /* +0xE28, +0xE2C, +0xE30 */
if (_DAT_100883b4 <= *(float *)(movement + 0x2c)) {
    colour = 0xe;                               /* normal */
} else {
    shown  = -shown;                            /* sign applied at display time */
    colour = 6;                                 /* blue */
}
```

**The magnitude and the sign come from different fields.** The number is the
velocity vector's magnitude, which is never negative; the minus sign and the blue
indicator come from a comparison on `+0x2C`. An earlier revision of this section
described the display as showing "the signed speed at `+0x2C`" and denied it was a
display convention. It *is* one — laid over a magnitude.

That would leave the observation ambiguous, except that the threshold is
measured: **`_DAT_100883b4` is `0.0` exactly.** So the display goes negative
precisely when `+0x2C < 0`, and the project owner's reading of "-39 kph", blue,
bar in the lower segment, does establish that **`+0x2C` genuinely goes negative**.
The conclusion survives; only the reasoning needed repair.

It also tells us what reverse must do: drive `+0x2C` negative *and* produce a
backward velocity vector. The second follows from the first, since the physical
update forms velocity as `speed × forward_basis`.

#### The physical update's dead zone is two-sided

The one-sided dead zone above is the **control update's**, applied to the centred
throttle. The **physical update** applies a different one to the signed speed
itself:

```c
speed = movement[+0x2C];
if (speed < +1/2048 && -1/2048 < speed) speed = 0;   /* symmetric */
velocity_x = speed * basis_x;
velocity_z = speed * basis_z;
```

`_DAT_10087F3C` is `+4.8828125e-4` and `_DAT_10087F40` is `-4.8828125e-4` —
`+1/2048` and its negation, measured. **A symmetric band around zero only makes
sense if `+0x2C` is expected to go negative**, so the engine is built to carry a
signed speed. That does not identify the writer, but it removes the temptation to
treat reverse as something the code never anticipated.

#### What has been ruled out

Recorded so the next attempt does not repeat it. All checked at instruction level:

| Candidate | Result |
| --- | --- |
| The commanded-speed path negating | No. One-sided dead zone, `FCOMP` + `TEST AH,0x1`, no `fabs`. Checked three times. Note this is the **control** update's dead zone on the centred throttle; the **physical** update's band on `+0x2C` is symmetric. |
| Another writer of the actor movement mode | No. `+0x84` takes the class-4 line only; every other site is a different object or writes `0`/`-1`. |
| The forward basis flipping | No. `sin(heading)` and `sin(heading + 90)`, no reverse term. |
| The physical update negating the speed | Partly. Its only write to `+0x2C` is a gravity-scaled slope term — but that term **can subtract**, so it is a real route to a negative speed on a gradient. Not a reverse command. |
| The ramp helper overshooting into negative | No. `0x100253ED` clamps to the target on overshoot, in both directions. |
| Another writer of `+0x28` | Enumerated **exhaustively**, with no object-type assumption: control update, replication `0x10021376`, autopilot `0x1001D4CD`, constructor. None is a player reverse, and no negative float immediate reaches `+0x28` or `+0x2C` anywhere in the module. |
| A writer reached through the *record* pointer | **Not ruled out, and not reachable by offset search.** See [why offset searches cannot settle this](#why-offset-searches-cannot-settle-this-however-wide-the-net). |
| `actor+0x88` reverse_state carrying reverse to a non-class-4 drive | No. All 37 accesses enumerated; its only player-specific consumer is a gait-change **sound** trigger. |
| A caller of the ramp **initializer** `0x10025396` passing a negative target | No. All six callers identified; the two that touch a speed record belong to classes 3 and 7. |
| The network replication handler driving the player | No. `0x10021376` requires the packet's sender to differ from the local player. |
| A Mech being raw class 4 after all | No. Checked against the archive: all 67 Mech chassis are class 1; class 4 is six tanks and one vehicle. |

#### The layout is verified, so the contradiction is real

The suspect assumption was that `+0x28` and `+0x2C` are the target and current of
one ramp record. **They are.** The physical update calls the ramp helper five
times, on records at `+0x04`, `+0x14`, `+0x34`, `+0x44` and `+0x24` — the speed
record is the one at `+0x24`, updated **last**, giving `+0x24` last-tick, `+0x28`
target, `+0x2C` current, `+0x30` duration. An earlier note here doubted this
because the helper's *other* callers cluster elsewhere in the image; that was a
sampling artefact of reading only the first page of call sites.

Reading the control update's speed block in full also completes the write list.
`+0x28` is written five times there and nowhere else in that function:

| Site | Operation |
| --- | --- |
| `0x1003AFD7` | `centred * capacity` — non-negative |
| `0x1003B00A` | `/ 2.0`, movement mode 2 only |
| `0x1003B01C` | `* -1.0`, movement mode 2 only |
| `0x1003B16E` | `* 1.5` — MASC, the player's alone, on the stride's flagged keys ([MASC](masc-timing.md)); the `90.5` just before it is every Mech's |
| `0x1003B2F5` | `= 0` |

So the ramp converges to a target that only movement mode `2` can make negative,
and only raw class 4 sets that mode. The contradiction with an observed reversing
Mech stands.

#### The enumeration, redone without an object-type assumption

The earlier claim rested on intersecting the offset's writers with the 48
functions touching a distinctive offset of this object (`0xDB8`, `0xE40`, `0xDD4`,
`0xDCC`), whose gap was any function touching none of the four.

That intersection is no longer needed. Ghidra renders negative displacements as
`[EBP + -0x28]`, so searching instruction text for the substring `+ 0x28]`
**excludes every stack local by construction**, and appending a comma —
`+ 0x28],` — keeps only instructions where the offset is the *destination*. That
makes an exhaustive module-wide sweep cheap and free of any type assumption.

Module-wide there are only **9** float stores to `+0x28` and **6** to `+0x2C`.
After discarding the ray/geometry cluster at `0x10051xxx`, which uses the same
offsets for an unrelated structure:

| Offset | Writers on this object |
| --- | --- |
| `+0x28` (target) | control update `0x1003A449` (4 float sites; only movement mode 2 negates), replication `0x10021376`, constructor `0x1002F9E0` |
| `+0x2C` (current) | replication `0x10021376`, and the physical update's gravity slope term |

`0x1001D4CD` used to appear in this list, described as "the objective autopilot".
**It is class 7's control update** — see
[the class dispatch table](non-mech-movement-classes.md#dispatch-boundary) — so its
`+0x28` write lands on a class-7 object where that offset means something else. It
was never a Mech writer and is removed.

`0x10021376` is the **network replication handler**. It writes both `+0x28` and
`+0x2C` from a signed packet field, which is independent evidence that the design
carries a signed speed — but it is gated on
`DAT_100AEA48 != *(byte *)(packet + 2)`, so the sender must not be the local
player. It can only drive *remote* actors and cannot explain the player's Mech.

And across **every** write form, integer and float: **no negative float immediate
is stored to either offset anywhere in the module.**

The slope term at `0x100397FE` is worth stating exactly, because it is a genuine
non-class-4 route to a negative speed:

```text
if |slope| > LIMIT:                       ; 0x10099FEC, two-sided test
    movement[+0x2C] += gravity * slope / dt
```

with `gravity` the per-map global at `0x10090148`. It can subtract, so a Mech can
reach a negative `+0x2C` by sliding down a gradient with no reverse command at
all. That is almost certainly not the -39 kph observation, but it does explain why
the dead zone above is symmetric.

**Its terms, read for ADR 0168** (2026-11-06, static, both builds). In the 16-bit
build (`0x1003974B`-`0x100397FE`) it runs only on the ground and only over a face
whose normal (`[0x100A66F0..F8]`, copied by the support query `0x100186B1` from
the winning face's plane; the bare ground plane leaves it zero, so the term never
acts there) has a horizontal part. `slope` is `heading_z * normal_z + normal_x`:
the x part has no heading factor, so on a face falling along world x it acts alike
whichever way the Mech faces. `LIMIT` is `0.125` compiled (`sin` 7.2 degrees for a
unit normal), replaced by `PLNT +0x34` only where that is positive (one planet's
0.1). `dt` is not a time: it is `[0x100A6644]`, the frame's whole ticks, divided
by. Uphill the term subtracts. The ramp helper takes back `n / 90.5` of the gap to
the target each frame, so a steady walk settles `gravity * slope * (90.5 - n) / n^2`
units a tick from its commanded speed, the same at any throttle (and a Mech
standing on a steeper face creeps): going up 20 degrees at gravity 1.0, 3.0% of the
Catapult's half-throttle 594 u/s at three ticks a frame, 6.9% at two, 27.8% at one.
The 8-bit build (`0x10029CA0`-`0x10029D15`, the full dot product, limit `0x2000`)
multiplies by the tick count as a 16.16 value, so the term rounds to zero below 34
to 98 ticks a frame (30 to 10 degrees): none at a playable rate. `mercs_sim` carries
neither build's term (ADR 0168, *The original's slope term*). The full
derivation (the ramp helper's arithmetic, the clock, the loader, the unit
normal, what the term was meant to do) is in
[The slope term, derived](#the-slope-term-derived). What the term was meant
to do, free of the frame rate, is **the slope pull** of ADR 0174 (`RULE`
version 99, both presets): the drive's command shifted by `gravity * s *
90.5` on the face under the Mech.

#### Why offset searches cannot settle this, however wide the net

The ramp helper `0x100253ED` writes the current speed and **does not appear in
that exhaustive list.** It receives a pointer to the *record* at object `+0x24`,
so inside it the fields are `[reg+4]` and `[reg+8]`.

**Any function handed a record pointer is invisible to an object-relative offset
search.** This is the previous gap in a new disguise, and it is structural: no
widening of the offset set can fix it, because the offsets in question are `+4`
and `+8` on a pointer that could be anything.

At reference level, eight functions call `0x100253ED`: `0x1003880D` (5 calls — the
Mech physical update, matching the five records), `0x10022B1A` (6), `0x100237C0`
(3), `0x1000E89E` (3), `0x1001D398` (3), `0x10023D89` (2), `0x10058A32` (2),
`0x10023EE7` (1).

`0x10022B1A` was briefly taken for a second movement update because it drives six
records. **It is not.** It interpolates six *global* records into
`PTR_DAT_1009E90C` with a keyframe index and per-key durations — the cockpit's
**hit jolt** (read 2026-10-02; this said "a scripted camera path"):
[external-camera.md](external-camera.md), *Mode 0: the hit jolt*. `0x10023D89`
is the glance, and `0x100237C0` the free camera. Recorded so the
count of six is not read as significance again.

#### The writer that no offset search can see

Advancing a ramp is not the only way to set one. `0x10025396` is a ramp
**initializer**:

```c
bool FUN_10025396(record, target, current, double duration_seconds)
{
    record[1] = target;                        /* both taken from arguments */
    record[2] = current;
    record[3] = duration_seconds * TICKS_PER_SECOND;
    record[0] = now;
    return record[3] > epsilon;
}
```

**Target and current arrive as arguments.** A caller sets either to a negative
value by passing an immediate, emitting no float store of its own — so it appears
in no search for writes to `+0x28`, to `[reg+4]`, or to anything else. The
"exhaustive" enumeration above was exhaustive over the wrong universe.

With this the net finally closes. Every way the speed target can be written is
one of: an object-relative float store (9 module-wide, enumerated), an integer
store (enumerated), or a call to `0x10025396`. That last set has six members:

| Caller | Calls | Identified as |
| --- | ---: | --- |
| `0x1000E89E` | 9 | three-channel interpolator on an unrelated object |
| `0x100380D0` | 6 | the movement spawn/reset — sets the speed target to `0` |
| `0x10022C9F` | 6 | camera keyframe advance |
| `0x10022F20` | 6 | camera |
| `0x1001D130` | 3 | **class 7's** reset — seeds class 7's three XYZ ramps from the actor's world position |
| `0x100587E0` | 2 | **class 3's** reset — zeroes the torso pan and tilt records only |

Every member is now identified, and the last two belong to other actor classes.
**No member of the closed net writes a negative speed target for a Mech.**

`0x100380D0` is worth keeping for a second reason: it initializes the throttle
record with target and current `0x3C800000`, which is `1/64`. That is an
**independent confirmation of the throttle neutral** recovered elsewhere in this
document, arriving from a different function by a different route.

#### Two search idioms that produced false negatives

Recorded because both cost a round and both will recur:

- **Record pointers are computed with `ADD reg,0x24`, not `LEA`.** A sweep for
  `LEA reg,[reg + 0x24]` returns one unrelated hit and looks like a clean negative
  result. It is not; it is the wrong idiom. `0x1003880D` computes all five records
  as `MOV reg,[EBP-0x54]` then `ADD reg,0x??`.
- **`actor+0x88` is reverse_state**, set to `2` on `REVERSE_DIRECTION` for *every*
  class, so it looks like the obvious carrier of a non-class-4 reverse. All 37
  accesses module-wide were enumerated. Its only player-specific consumer,
  `0x10028C64`, compares `+0x84` against `+0x88` and a cached previous value to
  **trigger a gait-change sound**. Reverse state never reaches the drive.

#### The class premise, checked against the archive rather than assumed

The last premise standing was that a Mech is raw class 1 — the value the
throttle-band helper tests with `if (*param_1 == 4)`. If any Mech chassis were
class 4, reverse would be explained outright, because class 4 shares the Mech's
control update and couples `REVERSE_DIRECTION` straight into movement mode 2.

The raw class is **authored per chassis** in the BWD `GP` chunk, so this is a
question about data, answerable without the decompiler. Resolving every shipped
chassis through `mercs_assets::chassis::actor_data_from_bwd`:

| Class | Count | Chassis |
| ---: | ---: | --- |
| 1 | 67 | every Mech — `ATLAS`, `JENNER`, `TIMBRWLF`, `ZEUS`, `BOMBADER`, `DIREWOLF`, … and the battle-armour records `ELEMENTA`, `ELEMENTL`, `BODYARMR` |
| 2 | 24 | aircraft and most `VEHICLE*` |
| 3 | 13 | `BUILDING`, `SAMSITE`, `TURRETA`–`TURRETJ` |
| 4 | **6** | `TANKA`, `TANKB`, `TANKC`, `TANKE`, `TANKG`, `VEHICLEG` |
| 5 | 13 | aircraft and submersibles |
| 8 | 2 | `AIRCRFTC`, `DROPZ` |

**Every Mech is class 1 and no Mech is class 4.** The premise holds. The list
includes the exact chassis whose on-screen speeds pinned the throttle scale
(`TIMBRWLF`, `JENNER`, `ZEUS`, `BOMBADER`), so these are unambiguously the things
being driven when the reversing figure was read. The histogram also reproduces the
published counts exactly, which cross-checks the reader against a figure derived
independently through the disassembly.

#### Status: **solved by measurement.** Reverse is the recovered rule, and a Mech reaches it

Reference run 0005, 8,145
records over 155 mission seconds on the reference machine. Evidence type
`dynamic`, confidence **`confirmed`**.

**`actor->[0x84]` reaches `2` on a Mech**, and the halve-and-negate then produces
the signed speed exactly:

```text
  rec  cls  rdir  +0x88  +0x84        ccur       +0x28       +0x2C
 3636    1     1      2      2   0.0304294     5.67903     2.45441
 3637    1     1      2      2   0.0305237    -2.85759     2.52567

(0.0305237 - 0.015625) * 383.60318 / 2.0 * -1.0  =  -2.85767   vs  -2.85759
```

Checked on every record where `+0x84 == 2`: **2,598 matches of 2,601**, the three
being frames where the field changed between the control update and the physical
update's entry. On the 5,544 records where `+0x84 != 2`, the plain rule
reproduces `+0x28` with **zero** error.

**Reverse tops out at exactly half forward speed** — `+0x28` ranged
`-3.16665 .. +6.33329` — which measures the `/ 2.0` arm rather than assuming it.

So the specification below was right in every part except one: the claim that a
Mech never reaches movement mode `2`. **`classic_reverse_command` is the rule and
the Mech path should call it.**

### Two things the measurement added

**`REVERSE_DIRECTION` is necessary and not sufficient.** The throttle-band helper
bails out before the copy whenever the commanded throttle is at or below the
threshold at `0x100872F8`:

```text
if actor->[0x20]->[0x4C] <= [0x100872F8]:     /* 0x10028AD1 */
    0x10028A5A(actor)                          /* sets +0x88 = -1 */
    goto 0x10028BD4                            /* skips the copy entirely */
```

`actor->[0x20]` is the movement object, the back-pointer to `movement->[0]`. In
the capture the operator held reverse for 38 seconds from a standstill and the
Mech **did not move**: `+0x88` and `+0x84` both sat at the `-1` sentinel and
`+0x28` stayed `0.0`. A Mech reverses only with the throttle open.

**The dead zone is one-sided and it works.** 2,266 records carried a centred
throttle below neutral — an idle throttle rests fractionally under `0.015625` —
and every one clamped to a speed target of exactly `0.0`. The symmetric reverse
`classic_commanded_speed` carries is an invention that is now **measured out**,
not merely labelled.


### `+0x84` is the **gait** mode, and it is not a copy of `+0x88`

**This corrects a claim this project published, and the refutation came out of
its own capture.** The reading was that `0x10028BCE` is the only instruction
module-wide that can write `1` or `2` to `actor->[0x84]`, so a Mech reaching `2`
had to mean the class-4 gate somehow passed. Both halves were wrong in an
instructive way:

- **`actor->[0x00]` really is the raw class.** It is written once, from a
  register, at `0x10071E4A`, out of a 9-entry class-descriptor table at
  `0x1008F3E0` indexed by the second `i16` of the `GP` chunk — the archive class.
  The gate at `0x10028BBD` is read correctly and genuinely never passes for a
  Mech. The observation that no site stores the immediate `4` to `[reg+0]` was
  not evidence of anything: no immediate store was ever expected.
- **There is a second writer**, `0x1000DC68`, and it is the one a Mech goes
  through. It writes `actor->[0x84]` through a timed-action record's `+0x0C`,
  which is bound to the actor at `0x1000D3AF`. It was in this project's own
  twelve-writer enumeration and was dismissed as "a different object" after its
  context was read but its base was not traced.

`0x1000DC68` belongs to an **animation sequencer** at `0x1000D2C0`, registered
from a BWD text chunk and ticked every frame. So `+0x88` is the **requested**
gait and `+0x84` is the **current** one, and the second follows the first through
the animation rather than by assignment.

The 4x4 table at `0x10090618` is the independent static corroboration: the
gait-change sound is indexed `base + (actor->[0x84]+1)*0x10 + (actor->[0x88]+1)*4`,
which only makes sense over `{-1, 0, 1, 2}` squared. Two of its four rows would
be dead for every Mech under the copy-only reading.

#### What the capture says, and it is decisive

Reference run 0005, 8,145 records, raw class `1` on every one:

| | |
| --- | ---: |
| `+0x84` changes | **17** |
| `+0x88` changes | **16** |
| transitions whose new `+0x84` is neither the current nor previous `+0x88` | **4 of 17** |
| direct `1 <-> 2` transitions | **0** |
| `+0x84 == 0` | 508 records |
| `+0x88 == 0` | 68 records |

A same-frame verbatim copy gives equal change counts, zero lag, and can never
produce a value neither side held. The observed sequence is

```text
-1, 0, 1, 0, -1, 0, 2, -1, 0, 1, 0, 2, -1, 0, 1, 0, 2, -1
```

— **every** transition passes through an intermediate `0` that the request field
barely visits.

#### The behaviour a player feels: reverse waits for the gait

This is the part that matters for play, and nothing in this project had it.

```text
  rec   tick  rdir  +0x88  +0x84      +0x28      +0x2C
 5185  17715     1      2      0    2.18639    2.15374
 5200  17761     1      2      0    5.28752    2.97719
 5240  17900     1      2      0    6.31382    5.49297
 5254  17952     1      2      2    6.32890    5.85973
 5260  17966     1      2      2   -3.16513    4.82261
```

The operator held reverse with the throttle open from record 5185. The request
was already `2`. **The Mech kept accelerating forward** — the speed target
climbing to its full `+6.329` — for 237 ticks, until the gait reached the reverse
node, and only then snapped to `-3.165`.

Measured request-to-arrival lags across the run, in ticks:

```text
1, 3, 3, 84, 122, 233, 234, 243, 244, 261, 262, 289, 387, 434, 445
```

**Variable, so it is phase-dependent on the animation cycle and not a timer.**
Between a fraction of a second and two and a half seconds.

#### What this does and does not change

**The drive rule is untouched.** `classic_reverse_command` — halve, then negate —
is confirmed by measurement to five significant figures and none of that moves.
What moves is its **trigger**: not "class 4 copies the reverse state", but "the
gait animation has reached the reverse node".

**~~What is not established~~ — the entry tables are now read, and they predict
this measurement.** The 8-byte entries behind `0x102846E0` are the `ANIM`
resource's key array, and it is a state machine: three per-gait segments with
loop heads, loop-back conditions and jump keys. See
the walk cycle.

A Jenner's only jump-to-state-2 sits at key `0`, **outside** its walk loop, so a
Jenner holding reverse must first fail the loop condition at key 8, play the
wind-down keys 9 through 11, hit `END`, restart at key 0, and only then jump —
about nine key intervals, and at 42 ticks a key on the normal tempo that is
roughly **378 ticks**. Mad Dog is quicker: its jump sits one key past the loop
exit.

The measured lags above run **1 to 445**, and the predicted figure sits inside
that range near its top. A static reading of the key array and a live capture of
the drive, arrived at independently, agree on the magnitude of a delay neither
could have produced alone.

### ~~What is still open, and it is narrow~~ — resolved above; the text is kept

`0x10028BCE` is the only instruction module-wide that can write `1` or `2` to
`+0x84` — enumerated across 64 sweep phases against the resync trap that has
caught this project before, and it is twelve writers in every phase. It is gated
at `0x10028BBD` on `cmp dword ptr [edx], 4`, with `edx` the actor. **The
instrument read that same dword as `1` on all 8,145 records.**

The identifications on either side are hard. `0x10028C40` runs the same
player-identity test against `0x100AEA48` that the instrument uses, on the same
`[ebp+8]`, and its caller at `0x1003AA95` passes `movement->[0]`; `+0x88` behaves
exactly as the recovered helper says, which proves the helper runs on this actor;
and `+0x84` then follows `+0x88`.

So what fails is **the identification of the operand**. `actor->[0x00]` was
called the raw class on the strength of the archive histogram below and a Mech
reading `1` there — the gate was never checked at runtime against that field.
Either the field is mutable within a frame, or `0x10028BBD` tests something else.
Against the second reading: no site in the module stores the immediate `4` to
`[reg+0]`, while fifteen store `1`.

**This does not weaken the result.** The consumer, the arithmetic and the
threshold are confirmed; what is unattributed is the name of the field that lets
a Mech in.

#### The original status note, kept

~~Both ends of the contradiction are now established, and they still disagree:~~

- **Every writer of the speed target is enumerated and attributed** — object-relative
  float stores, integer stores, and callers of the ramp initializer. All are
  identified; none produces a negative target for class 1.
- **The class assignment is confirmed from the archive**, not assumed.
- **The engine nonetheless expects a signed speed**: a symmetric `±1/2048` dead
  zone in the physical update, a signed speed on the replication wire, and a HUD
  sign test against exactly `0.0`.

~~So the mechanism is **unrecovered**~~ — the mechanism is recovered and
confirmed; see the status note above. What the static search could not reach was
not the rule but the gate, and the reason it could not is now visible: the search
was for a *writer of the speed*, and the answer was that the writer everyone had
already found does run, on an actor everyone had already ruled out.

**The next attempt should be dynamic, not static.** A debugger breakpoint on
writes to movement-object `+0x28` and `+0x2C` while reversing a Mech would name
the writer in one observation, and would cost less than any further decompiling.
Nothing in this document should be re-derived first; the eliminations above are
what a dynamic attempt gets to skip.

**That attempt is now scheduled, and it needs no debugger.** The telemetry
instrument logs the whole chain from version 6 — the raw axis at drive `+0x08`,
both ramps, `REVERSE_DIRECTION`, the reverse state and the reverse mode, and the
signed speed — so a capture names the link that carries the sign rather than
confirming one guess.
Reference run 0005
pre-registers four exhaustive outcomes and what each one authorises next. A
breakpoint remains the fallback if the capture lands outside all four.

#### What the kernel does meanwhile — **now superseded by the measurement**

`classic_commanded_speed` keeps a **symmetric** reverse, and that is an invention
stated as one. Implementing the recovered rules literally would make a Mech unable
to back up, which is a known-wrong behaviour; an approximation that moves in the
right direction is better than a faithful reproduction of an incomplete trace.
The forward half is exact and unaffected. `classic_reverse_command` holds the
recovered class-4 halve-and-negate and nothing in the Mech path calls it.

> **The measurement has overtaken this.** The symmetric reverse is now known to
> be wrong in three separate ways: the dead zone really is one-sided and clamps
> every negative command to zero; reverse is **half** speed, not mirrored;
> and it requires an open throttle, which a symmetric command does not model at
> all. `classic_reverse_command` is the rule, and wiring the Mech path to it is
> the outstanding change. It alters what a player sees, so it wants a flight.

Reversing is **half speed** for the vehicles that do it, which is a real gameplay
figure and not a rounding detail.

### The captures do not measure top speed

Reference runs 2 and 3 log velocity, and it is tempting to read their plateaus —
8.7083 and 10.8854 units a tick — as top speeds. **They are not.** The median
speed in both runs is zero: the Mech stands still for most of the session and
the plateaus are around a tenth of full throttle, which is what a capture aimed
at heat, weapons and boost looks like. A plateau is evidence that a throttle was
*held*, not that it was *full*.

The two runs are nonetheless related by exactly `1.25`, and run 3's per-record
gravity is `0.8` — which is `1/0.8`. That was set aside as indistinguishable from
two different held throttles, and the capacity rescale now explains it: the
throttles were the same fraction and the *worlds* differed. It is a real
confirmation of the gravity scaling even though it is no measurement of top
speed.

### A consequence: the speed factor is dead for a Mech, by construction

The steering envelope's speed factor is `sin(min(speed / 10_000, 80) + 90)`, and
**every constant in it is confirmed**: the divisor `10_000` at `0x10087FC4`, the
clamp `80` at `0x10087FC8`, the envelopes `180`/`90` at `0x10087FA0`/`0x10087FA4`
and the leg-pan range `1024` at `0x10087FC0`. The operand is the signed-speed
ramp's own *current*, which is the drive's actual speed.

The sine is a **table indexed by a truncated whole degree** — the helper folds the
angle into a quadrant, calls `ftol`, and indexes an `f32` array. So the index only
moves off degree 90 once `speed / 10_000` reaches 1, which needs **10,000 units a
tick**. A movement-5 chassis tops out at 8.24, a factor of 1,213 short; the
aerospace classes are slower still, at `capacity * 0.015625 * 2.5`. **Every speed
this engine can produce returns exactly `1.0`.**

That is a property of the table's granularity, not of `f32` rounding, and it
would hold at any precision. Nothing here is a scale error and nothing is
outstanding: the original carries a speed term that its own reachable speed range
never engages. The reimplementation reproduces the truncation rather than eliding
the rule, so the fact stays visible.

It was hidden until now because at 6.4× the speed the factor came out
0.9999996 — negligible, but no longer exactly one — and a test asserted a strict
inequality on it.

## Ground-drive target and integration

The movement object retains a heading-derived horizontal forward basis. With a
signed commanded speed `s`:

```text
if -1/2048 < s < 1/2048:
    s = 0

target_x = s * forward_x
target_z = s * forward_z
response = max(frame_delta_ticks, 45)

acceleration_x = (target_x - velocity_x) / response
acceleration_z = (target_z - velocity_z) / response
```

### The ground drive runs only on the ground, and not under thrust

Two guards stand in front of the whole block above, and each branches *past* it
rather than around one part of it:

```text
if object->[0x78] == 0:            /* 0x10038965, not supported last update */
    no ground drive
if jump_input != 0 and charge > 0: /* 0x10038977 and 0x10038989 */
    no ground drive
```

**So the throttle does not steer a jump.** A Mech in the air keeps the horizontal
velocity it left the ground with, and the only thing that changes it up there is
the directional jump thrust in
[Articulated controls and jump jets](articulated-controls-and-jump-jets.md) —
which is a separate control, on its own four-way selector, and applies the
aerodynamic drag correction alongside it. A reimplementation that drives from the
throttle every update gives the player free flight while the jets burn.

The same two guards decide where the update goes next: falling out of either of
them is what reaches the vertical suppression below, which is why that rule needs
no condition of its own for jumping.

The same acceleration integrator is then applied independently to X, Y, and Z:

```text
position = position + velocity * delta + 0.5 * acceleration * delta^2
velocity = velocity + acceleration * delta
```

The legacy expression evaluates in `f32` as:

```text
position = ((delta * acceleration * 0.5 + velocity) * delta) + position
```

Horizontal velocities within the strict interval `(-0.0625, 0.0625)` are
snapped to zero after integration, at `0x10038efa` and `0x10038f21`, and the
snapped locals reach the working velocity at `0x100398bc` rather than only the
`+0xE34` triple the collision impact speed is measured from. **This project
recovers the rule and does not apply it**, for an interaction recorded in
`mercs_sim::mech`: with it on, a contact that leaves a velocity under a sixteenth
becomes a step of exactly zero, and the solver's step-of-nothing arm then holds
the contact for ever. Vertical acceleration begins at the negated
per-map gravity magnitude, seeded at `0x10038940`, and is suppressed while
supported with zero vertical velocity. Jump jets use an independently timed
1,810-tick fuel store, apply vertical or directional horizontal thrust, and add a
recovered horizontal speed correction.
See [Articulated controls and jump jets](articulated-controls-and-jump-jets.md).

### The slope term, derived

Both builds carry a term that slows a Mech going uphill and speeds it up
going down. **This project carries neither build's term**; before `RULE`
version 99 its drive had no slope input at all, so Classic matched the
8-bit build, where the term rounds to nothing.
[ADR 0174](../decisions/0174-a-slope-pull-free-of-the-frame-rate.md)
(*accepted*) derives what the term was meant to do, a per-tick law that does
not depend on the frame rate, and the drive takes it in both presets under
`RULE` version 99 (the owner's word, 2026-11-07): each update on the ground
and off the jets, the drive asks the support for the face under the Mech
(`SupportSurface::normal_at`) and shifts its command by
`mercs_sim::slope_pull::drive_command`. `mercs_sim::slope_pull` holds the
law and both builds' arithmetic. `MERCS_SLOPE_PULL=level` flies the drive
as before. Read statically from both DLLs (Python and capstone,
2026-11-07).

**The 16-bit build, once a frame.** A frame is `n` whole ticks of the 182 Hz
clock. `[0x100A6644]` is the clock less its reading at the last frame
(`0x10016022`), clamped to zero when not positive (`0x100160BE`). The physical
update `0x1003880D` does three things in order.

1. **It steps the signed-speed ramp** at movement `+0x24` (`0x10038905`, helper
   `0x100253ED`). The record is `{+0 last clock, +4 target, +8 current,
   +0xC duration}`. The step is:

   ```text
   gap = target - current
   if |gap| < 1e-7 ([0x100872C8]):        current = target
   else:
       step = (clock - last) * gap / duration    ; = n * gap / 90.5
       if step reaches or passes gap:     current = target
       else:                              current += step
   last = clock
   ```

   The duration is `seconds * 181.0` (`0x100254CF`, `[0x100872C0]`), which is
   90.5 ticks once the Mech is driven (`SIGNED_SPEED_RAMP_TICKS`). It is the
   same for every chassis.
2. **It drives along the heading** at `current` (`0x1003898F`-`0x100389DE`).
   The velocity's target is `current * [actor+0xBC]` in `x` and
   `current * [actor+0xB8]` in `z`, the heading's sine and cosine. The
   45-tick lag above follows. It sets how fast the Mech reaches the speed,
   not where it settles.
3. **After the support query, it adds the slope term to `current`**
   (`0x1003974B`-`0x100397FE`):

   ```text
   if (|nx| >= 1e-7 or |nz| >= 1e-7)      ; [0x10087F50]
      and actor[+0x78] != 0:              ; on the ground
       s = actor[+0xB8] * nz + nx         ; heading_z * nz + nx
       if s > L or s < -L:                ; strict, both ways
           movement[+0x2C] += g * s / n   ; fidiv [0x100A6644]
   ```

   The normal is the winning face's (`0x100186B1` copies `[0x100A66E4..EC]`
   to `[0x100A66F0..F8]` at `0x100187B3`, `0x1001880D`, `0x1001892A`). It is
   unit length: the loader's face pass (`0x10003DF0` calls `0x10004127` on every
   face, which calls `0x10046339`) stores `-(a x b) / |a x b|` from the face's
   vertices. A box top gives `(0, 1, 0)` (`0x10017E60`), so the term never acts
   on a box or on the bare floor plane. `L` is `[0x10099FEC]`, `0.125`
   compiled (`sin` 7.18 degrees). The planet loader overwrites it with
   `PLNT +0x34 * 2^-16` only where that is positive (`0x1007105B`-`0x10071070`).
   Of the 68 records only `SPA1PLT1` authors one: `6553`, which is 0.1
   (5.74 degrees). `g` is the map's gravity, `[0x10090148] = PLNT +0x08 *
   2^-16 * 0.0296` (`0x10070F46`-`0x10070F58`), in units a tick a tick.

**The heading's `x` is missing.** The drive multiplies `x` by `+0xBC`
(`0x100389C7`), but the term adds `nx` bare. On a face that falls along world
`z` the term reads correctly whichever way the Mech faces. On a face that falls
along world `x` it reads `nx` in every heading. Going up the face it is right.
Going down, the Mech is slowed as if climbing. Crossing the face along `z`, it
is slowed although the ground is level along its heading.

**Where it settles.** The next frame's ramp starts from the pulled speed and
takes back `n / 90.5` of the gap. The fixed point of
`D = D + q + n (T - D - q) / 90.5`, with `q = g s / n`, is the speed the
drive moves at:

```text
D = T + g * s * (90.5 - n) / n^2
```

That offset is the same for every chassis and every throttle. A Mech standing
on a face steeper than the limit creeps, because nothing gates the term on the
command. At gravity one, 20 degrees and the Catapult's half throttle
(594 u/s), it is 3.0% at three ticks a frame, 6.9% at two and 27.8% at one,
the same added going down. Relative to the one-tick offset the frame keeps
`(90.5 - n) / (90.5 n^2)` of it: 0.99 at one tick, 0.24 at two, 0.11 at
three, 0.026 at six and 0.006 at twelve. ADR 0040 puts period hardware at
six to twelve ticks a frame and the VM captures at one to four. On the
machines it shipped for, the term was 0.4% to 2% of a half-throttle
Catapult's speed at 20 degrees, and smaller than the horizontal velocity snap
(`1/16` a tick) can hold a standing Mech against.

**The 8-bit build** (`0x10029C99`-`0x10029D15`) forms the full dot product
(`[+0xB8] * nz + [+0xBC] * nx`, both through `fixmul`) and tests it against
`[0x10078C3C]`, which is `0x2000` (0.125). It then adds
`fixmul(fixmul(g, s), n)` to `+0x2C`. `n` is the clock's whole count
(`[0x100836B4]`, written at `0x1000FB4D`) **as a plain integer**, which the
16.16 multiply divides by 65,536. At gravity one, `g` is `0x794`, and the term
rounds to zero below 98, 50 and 34 ticks a frame on 10, 20 and 30 degrees. No
playable rate reaches that.

**What the term was meant to do.** `g` is an acceleration and `s` the sine of
the slope along the heading, so `g * s` is gravity's component along the
ground. The only dimensionally sound use of the frame's ticks is to multiply
by them. That is what the 8-bit build writes; it treats the count as a 16.16
fraction. The 16-bit port divides. At one tick a frame the division and the
multiplication agree, and both builds then say the same thing: **gravity's
pull along the slope, `g * s` a tick, fought by the drive's half-second
ramp**. Per tick that is `v += (T - v) / 90.5 + g s`, which settles at
`T + g s * 90.5`:

| slope | `s` | offset at gravity one, u/tick | u/s | HUD kph |
| ---: | ---: | ---: | ---: | ---: |
| 7.2 (the limit) | 0.125 | 0.336 | 61 | 3.2 |
| 10 | 0.174 | 0.465 | 85 | 4.4 |
| 15 | 0.259 | 0.693 | 126 | 6.6 |
| 20 | 0.342 | 0.916 | 167 | 8.7 |
| 25 | 0.423 | 1.132 | 206 | 10.8 |
| 30 | 0.500 | 1.339 | 244 | 12.7 |
| 40 | 0.643 | 1.722 | 313 | 16.4 |

It reaches the offset in the drive's own time: 63% in half a second, 95% in
1.5 s (271 ticks). Gravity scales it, and low gravity also raises every
chassis's top speed (`classic_movement_capacity`), so on a 0.3 g map the pull
is 0.3 times the table against 3.3 times the speed.
ADR 0174 gives the proposal built on this law and its effect on the game's
ramps.

### The vertical suppression, exactly

`0x10038e7c`, immediately before the three integrator calls:

```text
if vertical_velocity == 0.0                 /* 0x10038e82, C3: an exact equality */
   and object->[0x78] != 0:                 /* 0x10038e94, supported last update */
    vertical_acceleration = 0               /* 0x10038e9a */
```

**A Mech at rest is not falling and being caught.** Without this a standing actor
accelerates downward on every update and is snapped back on every update, which
leaves it with a vertical velocity that is never quite zero and a candidate
position that never equals where it stands.

The equality is exact rather than a band, and that is not fragile: the only thing
that writes an exactly-zero vertical velocity is the ground snap at `0x1003971b`,
so the test really asks "did the ground catch me, and has nothing moved me
since". `+0x78` is the same arm's flag — cleared at `0x100395aa` every update and
set at `0x10039645` when `feet_above_ground <= 0` — so it always carries the
*previous* update's answer, which is the only one available where the
acceleration is seeded.

**There is no fourth condition for jumping, and none is needed.** The suppression
is reached only by falling out of the jump block's three entry guards — the jump
input byte at `0x10038bbf`, a positive charge at `0x10038bcf`, and the
**lifecycle state** being `2` at `0x10038bdf` — each of which branches straight
to it. A Mech that enters
the block leaves at `0x10038e7a`, which jumps over the suppression. That matters
because on the first tick of a jump the vertical velocity is still exactly zero
and the actor is still supported: both of the stated conditions hold, and only
the structure keeps a jumping Mech off the ground.

~~Movement mode `2` is the same unfound path as reverse and the collision
eligibility gate, so a reimplementation that assumes a Mech reaches it should say
so.~~ **Withdrawn.** That guard reads `movement->[0xDD4]`, the lifecycle state,
not the reverse mode at `actor->[0x84]`. It means *a Mech can jump once it has
finished starting up*, which every live Mech satisfies, and it needs no label.

### Vertical acceleration is authored per map

The magnitude previously recorded here as a flat `-0.0296` per tick is the
multiplier-1.0 case of an authored per-map parameter. The world data supplies a
32-bit integer and the environment handler computes:

```text
magnitude = f32(authored) * 2^-16 * 0.0296     # in this order, in f32
vertical_acceleration_seed = -magnitude
```

Twenty-one of the 68 shipped maps author the multiplier 1.0 and therefore
reproduce `-0.0296` exactly. The other 47 author multipliers between 0.299988
and 1.199997, stored truncated rather than rounded, so the stored integer must
be carried into the two multiplies above rather than recovered as a decimal
first. The record, its complete authored distribution, and an override path that
can pre-empt the authored value are specified in
[BWD per-map environment records](../formats/bwd-environment-records.md).

Nothing else in this document is affected: the integrator, the suppression rule
and the landing thresholds are unchanged, and `0.0296` is still the correct
compiled factor. What changes is that the resulting magnitude is world data and
must be supplied to the movement kernel rather than compiled into it. The same
magnitude is reused by the jump-thrust arithmetic in
[Articulated controls and jump jets](articulated-controls-and-jump-jets.md),
which still records it as a flat constant and has not been narrowed here.

## Heading and articulated orientation

World yaw updates separately from translation:

```text
heading_degrees += frame_delta_ticks / 181.0 * current_yaw_rate
heading_degrees = fmod(heading_degrees, 360.0)
```

The signed remainder is retained, so negative headings are not automatically
normalized into `0..360`. A lookup-based sine helper refreshes the forward
basis after the update.

Torso pan is a relative yaw clamped to a per-chassis symmetric limit decoded
from the BWD `MGDF` model definition. Torso tilt is halved for presentation and
suppressed when the actor is unpowered. The feet-to-torso input rotates the
leg/world heading at 55 degrees per legacy second while counter-rotating torso
pan to retain its world-facing direction. Exact fields, dead bands, model
joints, class-specific yaw envelopes, and jump controls are specified in
[Articulated controls and jump jets](articulated-controls-and-jump-jets.md).

## Collision pipeline

**All three of the solver's questions are now specified**; see
[actor collision](actor-collision.md), which owns them along with the
consecutive-collision counter at `+0xDD8` and the manoeuvre the counter ends.
Two corrections to what follows come out of that work:

- the object/terrain branch tests **only node kind `6`**, which the archive never
  authors, so it is dead on shipped data. What stops a Mech at a wall is the
  line/volume query;
- the quarter-speed reversed response described below belongs to **that** query
  rather than to the object branch. The description is right; this says which one
  it is about.

The actor branch is implemented. The line/volume query is implemented and
switched off, for a reason recorded in the specification.

The integrator first produces a displacement and candidate endpoint. The
collision solver tests actor/object collision, terrain/world collision, and a
line/volume query in sequence. On the recovered world-query branch it:

- records the collider and increments a consecutive-collision counter;
- uses the collision normal to construct a deflected velocity;
- gives that response one quarter of the incoming approximate speed magnitude,
  with reversed sign;
- clips the endpoint to the hit point or a normal-offset continuation;
- retries the clipped displacement once in the primary movement update.

If the retry still collides, the legacy update doubles each pre-retry velocity
component. This surprising rule is preserved as observed behavior rather than
described as conventional restitution. Collision sound/effect selection is
separate from the solver.

Collision damage uses approximate relative velocity magnitude. Ordinary impact
damage begins above `2.0`:

```text
damage = (approximate_speed - 2.0) / 148.0 * 3.0
```

The contact normal and relative bearing select head, torso, arm, or leg damage
locations. A network/session-gated collision-category `0xB0` branch instead
applies exactly `50.0` damage to both legs and removes the static collider.
Category `0xB0` is absent from all 18,903 shipped BWD `OBJ` records, so it
remains a numeric compatibility identity rather than a named gameplay object.
See [Collision damage and object categories](collision-damage.md).

## Support and landing damage

After collision and ground-height queries, downward contact zeroes vertical
velocity and snaps Y to the support height plus the Mech clearance.

**Both halves of that sentence are load-bearing for a reimplementation, and this
project had each of them wrong.** The ground-height query is formed at
`0x10039200` from the **candidate** — `support = 0x100186B1(candidate_x, y,
candidate_z)` — so it is asked about where the step landed and not about where it
began; settling to the support under the previous position leaves a Mech on a
slope permanently one step of travel low, which is enough to put its body inside
the hillside it is walking on and to put its muzzle below the terrain. And the
snap comes **after** the solver, so it is the response to what the swept
collision query found rather than part of the path that query tests; sweeping to
the settled position instead puts a whole ground snap inside one segment. See
[actor collision](actor-collision.md).

**The query's height argument is the higher of the two origins** (read for ADR
0124, 2026-11-02): the call is at `0x100391ED` in the contact branch and
`0x1003957B` otherwise (`0x10039200` is the subtraction that forms `feet`), and
the `y` it passes is the greater of the old origin height (`+0x54`) and the
candidate's, with the candidate's `x` and `z` (8-bit `0x10029862`,
`0x10029B34`). The query keeps the highest surface within 1,000 of that height,
above or below, and failing that the highest strictly below it.

### A jump off a rising slope

**Neither build lets a Mech walking up a slope leave it on its jets**, read for
ADR 0124. The snap zeroes the vertical velocity on every `feet < 0` with no test
of its sign or of the jets (16-bit `0x100395A5`-`0x10039745`, 8-bit
`0x10029B77`-`0x10029C86`), the swept ground rule plants an upward contact the
same way, and nothing after the integration reads the jump byte, the charge or
the thrust. From rest an update raises the Mech `a·N²/2` while the ground under
its step rises `r·N`, so it leaves only for `N ≥ 2r/a`: a degree or two at a
walk at the original's 2.5 ticks a frame, nothing at this project's one tick.
**Corrected in both presets** (`mercs_sim::jump_lift`, `RULE` 89, the owner's
call; a recording made before 89 keeps the original's snap): while
the jets push the Mech up, the snap keeps its positive climb, and the Mech
leaves the slope once its climb outpaces the ground's rise.

### Off an edge: no band, and a fall by the map's gravity

**Read in both builds for wave 5's V10** (the owner's Q3 of stage 5). The
support test has no band: the update forms `feet = candidate_y - field 0 -
support`, writes `+0x78 = 0`, and marks the object supported only for `feet
<= 0` (16-bit `0x10039594`-`0x10039645`, the constant at `0x10087F38` is
`0.0`; 8-bit `0x10029B62`-`0x10029BD9`, integer), snapping it, with the
landing arms, only for `feet < 0` (16-bit `0x1003971B`-`0x10039745`, 8-bit
`0x10029C6E`-`0x10029C86`). An actor whose ground drops away under its step,
by any amount, is unsupported on that update with its vertical velocity zero,
and from the next it falls by the map's gravity alone, its horizontal
velocity kept (the drive is gated off while unsupported, `0x10038965`). That
is exactly how a Mech whose jump has spent its fuel falls (`0x10038940` seeds
the vertical acceleration with the negated gravity and nothing else runs
without thrust), so **in the original a walk-off and a jump's descent from
the same height fall the same.** It also means the original drops off every
descent and is caught again further down: the moon-skipping that
`movement::GROUND_FOLLOW_BAND` exists to prevent (its documentation measures
it on `lut4scn1`).

**This project's band held a Mech to a cliff's face.** Measured on
`bet1scn1`'s recipe 6 (`relief_cliffs::a_walk_off_falls_as_a_jump_s_descent`,
a 12.4 m riser, the Catapult at 8 units a tick): supported on all 186 ticks
from 10 m short of the riser to the low ground, its vertical velocity zero,
dropping 5.1 to 12.6 units a tick from the face's first tick, the drop covered
in 125 ticks, where the jump's descent from the same height starts from rest
and took 277. **Since `RULE` version 32 (a placeholder; `mercs_sim::walk_off`,
ADR 0057 section 2) the band follows a descent only as steep as the swept
query's 45-degree ground contact** (`collision::GROUND_CONTACT_NORMAL_Y`): a
supported actor whose ground drops more than its step's horizontal travel in
one update has walked off an edge and is unsupported, as in both builds, and
until it next stands on something the band catches nothing
(`MechState::off_edge`), so it lands on reaching the ground, as the original
lands. The same walk then leaves the face and falls tick for tick as the
jump's descent does. Walkable descents keep the band, which stays a labelled
divergence for them; a recording made before version 32 replays with the band
following the face (`MERCS_WALK_OFF=follow`).

### The clearance is recomputed every update from the leg pose

**`+0xE00` is not a constant, and a reimplementation that treats it as one cannot
follow terrain.** It is initialised from `MGEO` field 0 at construction,
`0x10021554`, and it is the term every support test subtracts —
`feet_above_ground = candidate_y - clearance - support`, formed at `0x10039214`
and `0x10039200`. **The physical update then rewrites it twice**, at `0x10039E46`
and `0x1003A113`, and both take the `Y` output of the same helper `0x100317CF`.
Those are the only writers besides construction.

The surrounding block is the foot-contact pass, and it is gated on `+0xE42 & 4`
— **which only the section-destruction handler's leg arm sets** (`0x10036779`,
`0x1003689F`, on a leg loss that sticks), so this block is the legged Mech's
topple and not a pass every Mech takes; see *The topple* below, read on
2026-09-05 after the first reading here took it for a general lean:

```text
for each of the two foot nodes, actor->[0xD90] and actor->[0xD94]:
    resolve the node's world position
    support = 0x100186B1(foot_x, foot_y, foot_z)   /* asked under the foot */
    if foot_y <= support:
        actor->[0xE42] &= ~4;  actor->[0xE42] |= 8
        a_foot_is_down = 1

if not a_foot_is_down:                    /* 0x10039B70 */
    displace the body: object[0x50] += dx, [0x54] += dy, [0x58] += dz
    actor->[0xE00] = dy-family output of 0x100317CF
```

So the ground query is asked **under each foot** rather than only at the actor
origin, and an actor with neither foot down has its body moved onto its legs and
its clearance re-derived.

**The clearance term is the fall's, and the first reading of it here was wrong.**
The value it is derived from is `+0xE44`, an angle the same block integrates
with `+0xE50` as its rate; the first reading took `0x10087F98` and `0x10087F9C`
(`-5.0`, `5.0`) for a clamp and called it a five-degree body lean. They are
not a clamp: they gate the *write* of the new angle and rate, and the write goes
ahead regardless while the rate keeps its sign. The angle is a topple, and
runs to ninety.

### The standstill steering guard

Read 2026-09-06, from `0x1003AC4F`–`0x1003AD5E`, after the owner reported a
legged and toppled hostile still turning on the ground to face them as they
circled it.

The control update's ground steering arm — the one a Mech that is not jumping
takes — writes the leg-yaw ramp's target at `+0x38`, and it does not always
write a turn:

```text
if obj->[0x80] & 4:                       goto no_turn_unless_autopilot
if not active:                            goto no_turn_unless_autopilot   /* [ebp-0x30] */
speed = movement->[0x2C] / 10000.0        /* the signed-speed ramp's current */
if speed == 0.0:
    if not is_local_player:               movement->[0x38] = 0; done
    if movement->[0xDE4] <= 0.0:          movement->[0x38] = 0; done
if speed > 80.0: speed = 80.0
envelope = (kind is 8 or 2 ? 180.0 : 90.0) * command->[0x0C] / 1024.0
movement->[0x38] = envelope * sin(speed + 90.0)
```

`is_local_player` is `obj->[4] == [0x100AEA48]`, computed once at the update's
head (`0x1003A4A1`–`0x1003A4B4`); `+0xDE4` is the leg damage multiplier the
throttle path multiplies by, `1.0` undamaged and `0.0` on a leg loss that
sticks. **Two things follow, and only the first was reported.**

- **A legged Mech cannot turn where it lies.** Its multiplier is zero, so it
  has no throttle either; the signed speed runs down to exactly zero and both
  arms of the guard then refuse the turn. It faces where it fell.
- **An AI actor cannot turn on the spot at all**, at any damage level: its yaw
  command reaches `+0x38` through this same write — the AI's drive record
  `+0x0C` is the `command->[0x0C]` above — and the local-player test sits in
  front of it. An AI Mech turns by walking.

The jump arm at `0x1003AC21` has no such guard, which is consistent: a Mech
under thrust is not turning on its legs.

`mercs_sim::movement::classic_legs_may_turn` is the guard and
`MechState::is_local_player` the flag it reads, defaulted to `true` for a Mech
built without a mission around it and cleared by `AiActor::new`, the same
shape the power state uses. **The soak's fingerprint moved on the second
point and not the first**: with the AI treated as the local player it holds at
`0xa4d2e58155c27148`, and with the recovered test it is
`0xcdc445440332ff1f` — same shots, same impacts, same AI states, different
headings. No leg comes off in the soak, so the first point is invisible to it.

### The topple

**There are two builds of this code, and this project follows the 8-bit
one** (the owner's decision, 2026-10-01). The Titanium media ships two
simulation DLLs: the 16-bit-colour tree's `mercsw.dll` (732,672 bytes, SHA-256
`0e3d7ccc…2376`, 24 March 1998), which every other reading in this document is
taken from, and the 8-bit tree's `Install/8bit/MERCSW.DLL` (431,576 bytes,
SHA-256 `2cf44b08…0764`, 17 December 1997), a fixed-point build of the same
simulation packed with the Lee Hasiuk compressor; unpack it in memory before
reading it (the 8-bit launcher loads it, not `MW2.DLL`). Its physical update
is `0x10029070`–`0x1002A430`, slot 3 of the class table at `0x1006E2D0`.

The owner reported, from the original, a crash when a toppled Mech meets the
ground and no hang when a leg goes in mid-air, and remembered the fall as slow
and always forward. **The 16-bit build can do none of those** (its reading
follows this section, and both of its differences are measured to the
instruction); **the 8-bit build does all three**. The 16-bit build reads as a
float port of the 8-bit one that kept the constants and lost their scale.

**The 8-bit build's topple, read 2026-10-01** (`MechState::step_fall`,
`MechState::right_in_air`, `mercs_sim::mech::Fall`):

- **Units.** The angle `+0xE44` is degrees in 16.16 (taken modulo `0x1680000`,
  banded at `±0x50000`); the rate `+0xE50` carries sixteen more fractional
  bits, degrees times 2³² a tick. The integrator is inlined at `0x10029F5F`
  and `0x1002A394`: `rate += a·t`, then `angle += ((old_rate + a·t/2)·t) >> 16`
  (`imul`, `sar`, `shrd`), `t` the frame's whole ticks from `[0x100836B4]`.
  Every sum wraps as a 32-bit register.
- **The seed** (`0x10027BC4`–`0x10027BDF`): bit 4 set, rate
  `(draw << 16) / 1024` from the Gaussian draw, rounded toward zero — about a
  sixty-five-thousandth of a degree a tick.
- **The gate** (`0x10029DE1`–`0x10029E1A`): bit 4, and `+0x78` set or
  `|y − support − clearance| <= 100` in integer world units. **Bit 4 is never
  cleared** in this build (its only writers are the seed, spawn and reset, and
  the network decode), and **nothing freezes the body**: move and collide
  (`0x10025F30`) run for a toppling Mech as for any other, with `+0xDE4` at
  zero.
- **The landing test runs every update** (`0x10029E20`–`0x10029F03`), on the
  two body nodes as below, and sets only a local. While a node is down there
  is no turn; if bit 8 is clear, **`MECHFALL` (`0xEE`) plays and bit 8 is
  set** (`0x1002A2C0`–`0x1002A304`, the play at `0x1002A2FC` through
  `0x100046F0`, this build's `0x100071C8`).
- **The turn**, while no node is down: acceleration `0x640000`, `100 << 16`,
  so **about 300 ticks (1.7 s) to the ground, and always forward**, the seed
  being negligible against it; the pair is written only if the rate kept its
  sign or the old angle lies strictly inside ±5°; the pitch `+0x5C` is set to
  the angle with **no wrap at 90 or 270**; the body is displaced about the
  feet and `+0xE00` rewritten (`0x10029F5F`–`0x1002A0F8`).
- **The rate's register wraps**: after 327 ticks from rest it is
  2,143,027,200, and the next tick's `+6,553,600` carries it negative, which
  the sign test refuses. **No fall passes 81.58°** (`50·327²` in 16.16); a
  chassis whose torso would land beyond that holds there, without the crash.
  This is arithmetic, not a reading of intent.
- **In the air** (`0x1002A310`–`0x1002A420`; bit 4, `+0x78` clear, angle not
  zero): the rate forced to `0xFFE70000`, `−25 << 16`, unless already
  negative; an angle at or below zero set to zero, one above integrated under
  `0xFF9C0000`, `−100 << 16`, with no modulo; the pitch set to the angle;
  `+0xE00` rewritten; **bit 8 cleared**. The body is not moved.

**What follows, built and pinned in `mercs-sim`'s tests:** a leg lost in the
air leaves the Mech upright (the in-air arm does nothing at an angle of exactly
zero) and it falls, lands, and topples forward from there. **A fallen Mech
that jumps rises** (the jump is not gated by the topple or `+0xDE4`,
`0x1002A840`–`0x1002A8FF`); within the first hundred units its nodes leave the
ground and the turn resumes forward at the rate it landed with; above a
hundred **it rights itself over about 300 ticks** from seventy-odd degrees;
and the rate that leaves is negative, so back within a hundred the turn runs
**backward**, decelerating, by about as far again — onto its back with the
crash a second time, or held short where the turn runs out more than five
degrees from upright. A short hop that never clears a hundred units never
rights at all.

**Not settled:** the 16.16 reading of the rate is inferred from the shift and
agrees with the owner's memory of a slow fall; one telemetry capture on the
8-bit build would pin it (the shim's addresses are the 16-bit build's; the
8-bit hook sites are the update `0x10029070`, the sound player `0x100046F0`
and the leg arm in `0x10026E20`).

**The 16-bit build's topple**, read from `0x10039966`–`0x10039F91` and the
handler's leg arm, 2026-09-05, and corrected 2026-10-01, is kept below as a
reading of that binary. **Two things it does that the 8-bit build does not,
both measured to the instruction:** the physical update skips move and collide
and all grounding while `+0xE42` has bit 4 or bit 8 set (`0x10038FAE`–
`0x10038FD1`) and writes back the position it read, so a toppling or fallen
Mech is frozen in place — on the ground, and in the air if the leg goes there;
and the landing clears bit 4 and sets bit 8 before the tail tests bit 8, so
**the crash at `0x10039F58` is unreachable** (`0x10039B70` is the only branch
to `0x10039EFF`; no other site pushes `0xEE`).

- **The seed.** A leg loss that sticks (`docs/behavior/damage-resolution.md`,
  *Section destruction cascade*) writes `+0xDE4 = 0.0`, sets `+0xE40 & 0x20`,
  and for the common actor class sets `+0xE42 & 0x4` and writes `+0xE50` from
  the Gaussian table over 1,024 (`0x100516E9` then `fdiv [0x10087F18]`): a
  standard normal deviate, so about a degree a tick, either way. `+0xE44` is
  left as it was, which is zero for a Mech on its feet.
- **The gate**, `0x10039972`–`0x100399A4`: `+0xE42 & 4`, and either `+0x78`
  **set** or `|y - support - clearance| <= 100.0` (`0x10087F94`; the local
  is `fabs(+0x54 - +0x74 - +0xE00)` stored at `0x1003995E`), and in a
  network game the local actor. An earlier reading had the flag test the
  other way about; the in-air arm below is the gate's other side, an
  unsupported body more than a hundred units above its support.
- **The landing test**, `0x100399AA`–`0x10039B6C`: for each of the two body
  nodes at `+0xD90` and `+0xD94` — the chassis's first two `THNG`
  registrations, the torso node and the arm mount, not the feet (see
  [`THNG`](../formats/bwd-model-states.md#thngs-payload-is-an-instance-key--closed))
  — the radius of the node's model is read (`0x1005A6E1`, `0x10003C5E`),
  the node's own world position overwrites the sphere centre the same call
  returned (`0x1005A74F`), half the radius is taken off its `Y`, and the
  support under it is asked (`0x100186B1`); a node at or below its support
  clears bit `4`, sets bit `8` and marks the body down. **So the fall ends
  when the torso reaches the ground**: the torso node's origin sits 560 to
  780 units above the feet on the shipped chassis with a model sphere of
  210 to 510, which lands a forward fall between sixty-six and eighty-two
  degrees, an Atlas at seventy-three and a half; the bare mount, higher and
  with no sphere, never lands first.
- **The turn**, `0x10039B76`–`0x10039EFA`, when no foot is down: the angle
  and rate integrate through the axis helper `0x100060A0` with acceleration
  `0x38D1B717` = `1.0e-4` a tick a tick and the frame's ticks, the angle is
  `fmod` 360 (`0x10086600`, the second argument a double `360.0` pushed as
  two dwords), and the new pair is written only if the rate kept its sign or
  the old angle lay strictly inside `(-5.0, 5.0)`. On a write the object's
  `+0x5C` — the first of the rotation triple `+0x5C/+0x60/+0x64` the camera
  reads, the pitch — is set to the angle through `0x1005AB08(node, delta,
  0, 0, 0)`, the body is displaced by the difference between the height
  vector `(0, +0xE68, 0)` turned by the new and the old angle (`0x100322FF`,
  `0x100317CF`), which keeps the point that far below the origin fixed —
  the feet — and `+0xE00` is rewritten from that vector's `Y`; then `+0x5C`
  is wrapped: in `(90, 180)` it becomes `90.0` (`0x42B40000`), in
  `[180, 270)` it becomes `270.0` (`0x43870000`). A fall that keeps its
  direction therefore runs to ninety degrees or its foot, whichever comes
  first; a seed that decelerates through zero more than five degrees from
  upright freezes where it is.
- **Down**, `0x10039EFF`: the tail would play
  `0x100071C8(x, y, z, 0xEE, 0)` at the body's position relative to the
  listener at `[0x1009E90C]` — the crash — and set bit `8`, **but only if bit
  `8` is clear, and the landing test has just set it** (`0x10039A7D`,
  `0x10039B5E`, then `0x10039F10`). The play is unreachable in this build;
  this bullet first read it as reached (corrected 2026-10-01). The 8-bit
  build's landing test does not touch the bits, and its crash plays.
- **In the air**, `0x10039F96`–`0x1003A1BC`, read to the instruction on
  2026-09-05: with bit `4` set, `+0x78` clear (`0x10039FB2`), the angle
  `+0xE44` not exactly zero (`0x10039FBF`, against `[0x10087F38]` = `0.0`)
  and, in a network game, the local actor: the rate `+0xE50` is forced to
  `-25.0` (`0xC1C80000`) unless already negative (`0x1003A011`–
  `0x1003A027`); an angle at or below zero has the object's `+0x5C`
  reduced by it and is set to zero (`0x1003A047`–`0x1003A063`), and one
  above zero integrates through the axis helper `0x100060A0` with the
  same `1.0e-4` and the frame's ticks (`0x1003A06F`), with no `fmod`; the
  difference between the angle and `+0x5C` is added to `+0x5C`, which sets
  the pitch to the angle (`0x1003A096`–`0x1003A0C0`); the height vector
  `(0, +0xE68, 0)` is turned by the angle (`0x100322FF`, `0x100317CF`) and
  its `Y` written to `+0xE00` (`0x1003A113`), with no displacement of the
  body; the node is turned by the difference (`0x1005AB08`, `0x1003A12F`);
  `+0x5C` is wrapped as in the fall (`0x1003A137`–`0x1003A19C`); and bit
  `8` is cleared (`0x1003A1A3`). Bit `4` is left set. **This arm is all
  but unreachable in this build** (corrected 2026-10-01): it needs bit 4,
  which the landing clears, and a body more than a hundred units above its
  support, which the freeze at `0x10038FAE` prevents once bit 4 is set — a
  leg lost in the air leaves the angle at zero, so the arm does nothing and
  the Mech hangs there. The earlier conclusion here, that a legged Mech
  carried off an edge rights itself at twenty-five degrees a tick and
  topples again, was this arm read without the gate before it; it is what
  this client did until 2026-10-01, and it is the "stands upright at once"
  the owner flew. The 8-bit build's arm is the same shape at a sixty-five
  thousandth of the speed.

**Nothing lifts a landed body, and that is a measurement rather than a
reading (2026-09-07)**, of the 16-bit build; the "ordinary integration" site
below writes back an unchanged position while the topple bits are set, which
this paragraph did not say (2026-10-01). The question the owner's report raised — whether a
fallen Mech is meant to come to rest *on* the ground rather than half in it —
is answered by the whole update rather than by any one arm. The physical
update is one function, `0x1003880D`–`0x1003A448`, and a sweep of it for every
reference to the object's `+0x50`, `+0x54` and `+0x58` finds exactly two write
sites: the ordinary integration at `0x1003984D`–`0x10039866`, and the topple's
own displacement at `0x10039E5F`–`0x10039E8B` above. The tail at `0x10039EFF`
reads the position to place the crash and writes none; the in-air arm writes
angles, `+0xE00` and `+0xE42` and no position; and the only call in either that
takes the object rather than a node is `0x1006DC4A`, the local player's
obstruction query, which stores nothing. **So a Mech that has fallen straddles
the ground plane in the original too**, its origin at the support and half its
depth below it, and this project's fallen hit volume is faithful. Do not add a
lift.

**Why the two agree even though the fields differ.** The original's position is
the body origin, a clearance above the feet; this project's is the feet. In the
original the topple moves the origin around the arc *and* collapses `+0xE00`
from `+0xE68` to `+0xE68·cos θ`, and the `Y` of the displacement is the same
number as the change in the clearance — so `y − clearance`, the feet, never
moves. Here the feet are the field and hold still while the drawn body and the
volume turn about them. Both put the body origin at
`(x + h·sin θ, support + h·cos θ, z)`.

**What this project builds of it.** `mercs_sim::mech::MechState` carries the
impairment, the pitch and a `Fall`; the runtime's leg arm writes `0.2` or
`0.0` to the impairment and seeds the fall from its Gaussian stream after the
throw, as the arm orders it; the drive multiplies the throttle command by the
impairment (`0x1003AA34`); **since 2026-10-01 the fall is the 8-bit
build's** (above): `mercs_sim::mech::Fall` holds the 16.16 angle and the
rate as the integers that build keeps, `Fall::seeded` the leg arm's seed,
and `MechState::step_fall` runs the landing test on every update and the
turn on a Mech the gate passes — supported, or within `FALL_AIRBORNE_HEIGHT`
of its support — with that build's integrator, modulo, sign band and no
wrap, and takes the in-air arm (`MechState::right_in_air`) for one higher
than that; the client draws the body pitched about its feet before the
heading. The landing test asks the two nodes the client measured from the
chassis's `THNG` registrations (`ChassisModel::landing_nodes`: the node's
position and its geometry's sphere), turned with the body and each asked its
own support through the existing `GroundContactNode`. A Mech given no nodes —
the soak's — never lands, and stops at 81.58° where the rate wraps. A
toppling or fallen Mech moves as any other, as in the 8-bit build: the
16-bit freeze is not built. **The hit volume turns with the body** (2026-09-05, the
unattended block's item 2): `ActorVolume::in_world` takes the pitch and
turns the box and the sphere about the feet on the chassis's `X` before the
heading, as `MechState::body_point` places a point, so a body at ninety
degrees is swept along its length and not above it; and the hit resolver
(`MissionRuntime::struck_section`) carries the pitch into the Mech's frame
the same way, so a line through a fallen body meets the parts where they
lie. The thrown parts' targets and the throw points are placed by the
heading alone. **The cockpit camera pitches with the body** (item 4):
`ViewSubject::body_pitch_degrees` carries `MechState::pitch_degrees` and
`camera::place` puts the cockpit's eye where the aim node — the `EYEO`
marker's, which the original positions its view at — lands on the pitched
body and tips the aim down by the pitch, the torso's own pitch on top, as
the camera's rotation triple is filled from the subject's `+0x5C`
(`docs/formats/poly.md`, `0x100235E1`); the chase view is unchanged.
**The crash sound `0xEE` is requested** on the update a node meets the
ground with the crash's latch clear, as the 8-bit build plays it
(`MechState::crash_pending`, taken by the runtime into its per-step
`sounds`; ADR 0011). **Not built, and labelled in the code**:
`+0xE00`'s rewrite from the turned height vector, which this project holds
static. **What that costs is now exact** (2026-09-07): the clearance is the
lift `MissionRuntime::sweep_world` puts on its segment to reach the original's
frame, so a Mech lying on its face is swept a full `vertical_extent` above
where the original sweeps it, which by ninety degrees is nearly the whole
body. It is inert while the standstill steering guard keeps a legged Mech
where it fell, and it is the piece to build if a fallen Mech ever travels —
**which, under the 8-bit build's rules, it now can, on its jump jets**.

The clearance term `+0xE00` this block rewrites is otherwise what the
foot-contact pass below leaves it, and **this project does not follow it**: it
holds the clearance static as the chassis's `vertical_extent` and asks the
support query once, at the actor origin, so a walking Mech's feet are wherever
the fixed offset says. `mercs_sim::movement`'s `GROUND_FOLLOW_BAND` stands in
for the whole mechanism and is labelled as a divergence; the faithful form needs
the model's leg nodes, which is the same node walk the fire-origin limb chain
wants — and the same nodes the landing test above asks.

### This pass is not what makes the walk cycle's root channel invisible

**Corrected 2026-09-18.** This section said the pass above resolves the
animated feet every update and so cancels the walk cycle's root bias. It does
not run every update: it is gated on `+0xE42 & 4`, the topple, as the section
before says. **Nor is the physical update's overwrite** (`0x1005A79B` and
`0x1005AACC` on `obj->[0x40]`): read 2026-09-18, `obj->[0x40]` is each
chassis's key 0, the top node, and the root tracks drive key 1 beneath it, so
the walk cycle's bob survives in the original. What does cancel the bias is
still open, and why a Mech's origin one clearance above its support does not
float it is now part of the same question; see
the walk cycle.
`mercs_assets::pose::foot_contact_lift` stays the stand-in.

Two strict vertical-velocity thresholds are used:

- below `-5.384613`, a landing/fall state helper runs;
- below `-16.15384`, when the relevant gameplay option is enabled, both legs
  receive damage.

The per-leg damage is:

```text
damage = ((vertical_velocity - -16.15384) / -32.30768) * 50.0
```

Therefore the threshold itself produces no damage because the comparison is
strict, and a velocity of `-48.46152` produces approximately `50` damage to
each leg. This direct physical-update path is distinct from the separately
documented state classifier at `0x100642D5`.

### Confirmed by measurement

Evidence type `dynamic`, confidence `confirmed`. Source: a capture of eight
landings at controlled impact velocities on one chassis, logging vertical
velocity and all eight sections every frame.

| Impact `vel_y` | Predicted per leg | Measured, location 7 | Measured, location 8 |
| ---: | ---: | ---: | ---: |
| −7.67 | 0 | **0.000** | **0.000** |
| −11.69 | 0 | **0.000** | **0.000** |
| −15.77 | 0 | **0.000** | **0.000** |
| −17.93 | 2.742 | 2.889 | 2.889 |
| −34.80 | 28.861 | 28.934 | 28.934 |
| −35.75 | 30.327 | 30.473 | 30.473 |
| −35.80 | 30.400 | 30.473 | 30.473 |

All three claims hold. **The threshold is exact**: a landing at −15.77, only 0.38
short of it, produces precisely zero. **The slope is right**: the four damaging
landings agree within 0.15, and the residual is uniformly positive, which is what
sampling one frame before contact predicts — the true impact velocity is slightly
more negative than the logged one. **The legs are identical** to the last
representable digit on every event, with a maximum asymmetry of `0.0000`.

### One landing above the threshold did no damage

The first descent of the mission, at an impact velocity of **−21.62**, should
have cost 8.46 per leg and cost **nothing**; both legs stayed at a full 92.0.
Every later landing obeyed the rule, including one only 1.8 below the threshold.

The circumstances are specific and point one way: it was the mission's **first**
descent, beginning about five seconds in and from a starting altitude the player
never commanded, which is the signature of the initial insertion drop rather than
a jump. The reasonable reading is that landing damage is suppressed during
mission-start insertion.

That reading is **not confirmed** — it rests on one observation, and the
alternative that the gameplay option gating this path initialises late is not
excluded. A reimplementation should not suppress insertion damage on the strength
of this alone. One capture that jumps deliberately before any other descent would
settle it.

**The cause, read 2026-10-02 in both builds.** The landing's damage goes
through the dispatcher `0x10037B59` (location 8, then 7), and the dispatcher
refuses everything while `[0x100AD36C]`, the damage master flag, is clear.
That flag is set when the first Mech's start-up reaches `RUNNING`
(`0x1003B594`), six to eight seconds in, so a drop landing five seconds in
costs nothing. It is the second explanation above, the gate opening late,
and nothing about insertion. Built; see [damage-resolution.md](damage-resolution.md),
*The damage master flag*.

## Reimplementation consequence

Classic movement needs integer absolute ticks for ramps, raw frame-delta ticks
for physics, ordered `f32` operations, a 45-tick minimum drive response, a
181-tick heading divisor, and a vertical acceleration magnitude injected from
world data rather than compiled in.

**The jump-jet path now takes gravity as an input.** `mercs-sim` exposes a
`ClassicGravity` value built from the authored `16.16` integer through
`from_authored`, which applies `f32(stored) * 2^-16 * 0.0296` in that order so
that the truncated authoring is preserved; a caller that recovers a decimal
multiplier first diverges on 47 of the 68 shipped maps. The vertical integrator
and the landing thresholds still read the compiled default and are the remaining
consumers to thread. Input devices should map into modern
normalized actions before entering these compatibility rules. Collision queries
should be an injected world interface, allowing the deterministic
control/ramp/integrator core to remain testable without a renderer or physics
library.

The `mercs-sim` movement module implements the confirmed ramp, chassis scaling,
ground and jump acceleration, jump fuel, yaw targets, torso articulation,
feet-to-torso transition, axis integration, heading, and landing-damage rules.
Collision geometry remains an injected boundary. Ordinary collision damage,
contact locations, and the exceptional category are now deterministic kernels;
the authored meanings of the other collision categories remain follow-up work.

Raw classes 2, 4, 5, and 8 share this physical/control family. Their bounded
vertical, throttle, reverse-mode, and presentation differences are specified
in [Non-Mech movement classes](non-mech-movement-classes.md).

## The sounds the movement asks for

Read to the instruction on 2026-09-05, with the one-shot's placement, in
the audio middleware interface;
the movement's own cues are collected here.

- **The gait change**, `0x10028C64`, run every update for the player's actor
  by the class-4 control helper: a 4×4 table at `0x10090618`, rows the gait the
  cycle has reached (`+0x84`, idle, walk, run, reverse) and columns the gait
  the selector asks for (`+0x88`). Off the diagonal is the sound a newly asked
  gait starts with — `STOP2WLK` from idle, `WLK2STOP` from a walk, `RUN2WLK`
  from a run, `REV2STOP` from a reverse — and the diagonal is the arrival:
  `WALK2RUN` on reaching a run, `STOP2REV` on reaching a reverse. A per-actor
  cache at `0x102500A0` holds the reached gait once a request has sounded and
  `-2` once it is met, so each change sounds once; a walk reached from a
  settled reverse plays `STOP2WLK`. Built as `mercs_sim::audio::classic_gait_sound`,
  run by the client from its walk cycle for the player.
- **The landing**, `0x10032C4E` from the landing arm at `0x1003969B`: on an
  impact below `−5.38` a tick (`[0x10087F80]`), `MECMTNHD` below `−16.15`
  (`[0x10087E70]`, the hard sound's threshold; the damage arm reads its own,
  `[0x10087F84]`, the same −16.15) and `MECMTNSF` otherwise, at
  the actor; a destroyed actor is removed instead. Built as
  `MechState::landing_impact`, marked in the snap and taken by the runtime.
- **The jets**, the boost helper `0x10032ADC` the control update runs while
  the jets are commanded with fuel: effect `0x19` at each leg's fire origin
  (`+0xD98 + 6*4`, `+7*4`), then for the player `MECJJRXX` at the leg while
  the fuel before the update is above `0x1C4`, `MECJFUEL` non-positional once
  it is not; both carry a concurrency limit, which is what a request every
  update relies on. Built as `MissionRuntime::request_jump_jets` from
  `MechState::jets_firing`.
- **The crash**, above under *The topple*, and **the start-up and shutdown
  cues** of the lifecycle dispatch, in the interface document's table.
