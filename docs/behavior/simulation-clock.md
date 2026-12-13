# Legacy simulation clock

Status: core tick source and frame-delta update confirmed

## Source identity

- Simulation module: `mercsw.dll`
- SHA-256:
  `0E3D7CCCB004EB7DC9FF8F6E9935AE1A9A71DEE3A69E52DBFD1CF42543662376`
- Timer provider: bundled `WAIL32.DLL`
- SHA-256:
  `2A2134551AD7CC20F66172571B07D1650703DB389B30DC6543FFF1DA1A761D85`
- Evidence type: `static`
- Confidence: confirmed for logical tick generation; probable for scheduler
  precision on every supported Windows 9x host

## Tick source

Simulation startup registers a Miles timer callback, sets divisor `0x199C`
(`6556`), and starts the timer. The exact bundled Miles implementation converts
a divisor to a requested timer period using integer arithmetic:

```text
period_microseconds = floor(divisor * 10000 / 11932)
```

For the configured divisor:

```text
period_microseconds = 5494
nominal_frequency_hz = 1,000,000 / 5494
                     = approximately 182.0167455 Hz
```

Each callback increments each enabled 32-bit global tick counter by exactly one.
Separate pause bits can inhibit the two counter domains independently.

This requested period is a logical reference. Actual callback scheduling on a
particular Windows 9x host may contain jitter or coalescing; accumulated integer
ticks are what the game consumes.

## Clock channels

The simulation allocates three channel baselines over two global counter
domains. A channel read returns:

```text
elapsed_ticks = domain_counter - channel_baseline
```

Resetting a channel stores the current domain counter. Setting a channel to a
specific elapsed value rewrites its baseline as:

```text
channel_baseline = domain_counter - requested_elapsed_ticks
```

The primary simulation clock is one of the channels in the domain selected by
flag `0x80`.

## Per-loop update

The main simulation loop calls the clock update before gameplay subsystems. In
normal mode it reads current elapsed ticks and optionally busy-waits until a
configured minimum tick delta has accumulated.

The shared frame delta is:

```text
frame_delta_ticks = current_ticks - previous_ticks
```

Additional recovered modes/modifiers include:

- one mode advances current time by exactly 12 ticks per loop;
- one single-player modifier divides the delta by 4 using integer shift;
- another single-player modifier multiplies the delta by 8;
- adjusted current time is written back into the channel baseline;
- a delta below 1 is clamped to zero and current time is restored to the prior
  value.

The gameplay meanings of the fixed-12-tick mode and the two modifiers are not
yet named; their arithmetic is confirmed.

## Consumption model

Ghidra currently finds:

- 93 references from 42 functions to the shared frame-delta tick value;
- 171 references from 71 functions to the shared absolute tick value.

The original engine therefore exposes raw integer ticks broadly rather than
converting time to seconds once at the loop boundary. Individual subsystem
formulas must be traced in tick units.

## Reimplementation consequence

Classic behavior should use an explicit integer `GameTick` domain and preserve
legacy truncation at formula boundaries. Rendering and modern input may use
high-resolution wall time, but they should not leak nondeterministic floating-
point frame duration into Classic simulation rules.

An Enhanced ruleset may adopt a cleaner fixed-step scheduler, provided its
conversion from Classic data is explicit and deterministic.

## Next work

1. Continue classifying frame-delta consumers for animation and audio. Primary
   Mech movement, MASC, heat, weapons/projectiles, a representative AI firing
   path, damage, and objectives are now specified in this directory.
2. Determine counter wraparound assumptions.
3. Identify the control/configuration paths for the fixed-12, quarter-speed,
   eight-times-speed, and minimum-delta modes.
4. Express recovered subsystem rates as rational values per tick before
   converting them to SI or presentation units.
