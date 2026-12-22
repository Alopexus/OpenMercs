# ADR 0317: The same maths on every platform

- Status: **built** (2026-12-22), on the owner's word. `crates/mercs-maths`. No change to protocol (31), ruleset
  (146), save, design-file or recording format: there is one maths, and no rule chooses it.
- Related: [ADR 0007](0007-classic-numerical-behaviour.md), [ADR 0111](0111-the-simulations-session.md),
  [ADR 0112](0112-the-network-layer.md); `tools/maths/coefficients.py`.

## Context

`f32::sin` and its relatives are the operating system's, and the systems disagree in the last bit. One such bit
turned an obstacle ray's wall hit into a miss and changed an AI Mech's turn. Three of the sixteen recordings drifted
on Ubuntu for reasons of that kind.

It was measured before anything was changed:

| | Differs on |
| --- | --- |
| Windows and Ubuntu | 1 sine in 79 over a turn |
| Windows and macOS | 1 `atan2` in 18 |
| Windows with and without the processor's FMA3 | 1 cosine in 12,110; 1 arcsine in 408 |
| glibc 2.39 and 2.43 | 1 `atan2` in 6 |

So the answer depended on the processor and on the system's version too, not only on which system it was.

## Decision

**The simulation has its own functions**, `mercs_maths::Maths`. The 32-bit ones are worked out in 64 bits with
`+ - * /` and `sqrt`, which IEEE 754 fixes to the last bit, and rounded once. The 64-bit ones are the `libm`
crate's, whose version is pinned.

**Everything switched at once, with no rule.** A rule could have kept the system's functions for old recordings. It
was not taken: 15 of the 16 recordings replay unchanged without it, all seven Classic ones among them, and it would
have kept the platform in the simulation for good.

**The `libm` crate's 32-bit functions were not taken.** They answer the same everywhere too, but not with the
nearest value: `atan2` differs from the correct answer on one real call in seven, and none of the sixteen
recordings survived them.

What switched: 147 calls in `mercs-sim`, 7 in `mercs-session`, 8 in `mercs-server`, 13 in `mercs-app` and 1 in
`mercs-formats`. The last two build the world a mission stands on. Drawing, sound and the client's own estimates
still use the system's.

**It stays so by a lint.** Each of those crates has a `clippy.toml` that refuses the system's functions by type,
and the checks treat a warning as an error. Tests may use them, to measure by.

## Checked

- **Every `f32` there is**, for each function of one argument: the correctly rounded answer, compared with
  double-double arithmetic; 2^27 pairs for `atan2` and `hypot`. `tests/every_input.rs` folds all of them into one
  number a function and passes on Windows, Ubuntu, an arm64 Mac and an arm64 Android phone. A slice of it runs with the ordinary tests.
- **All sixteen recordings** on the same four machines: the state's hash, and every Mech's position and heading,
  are the same on every tick.
- **Speed**, on values taken from real missions, in nanoseconds a call (each waiting for the last):

| | Windows: system, ours | Ubuntu: system, ours | MacBook M2: system, ours |
| --- | --- | --- | --- |
| sine | 13.1, 10.9 | 17.8, 17.6 | 13.0, 14.7 |
| cosine | 8.6, 7.0 | 13.1, 13.4 | 12.6, 8.2 |
| both | 6.5, 5.6 | 9.3, 8.4 | 9.3, 7.9 |
| `atan2` | 13.0, 14.5 | 23.7, 23.2 | 15.9, 21.2 |
| `hypot` | 9.0, 9.8 | 11.3, 12.0 | 10.9, 11.2 |

A tick makes about 390 such calls in the recorded missions. Together they cost about a tenth less than the system's
on Windows, the same on Ubuntu, and 0.2 of a microsecond more on the MacBook, of the 5,525 a tick has. On the phone
they cost 0.3 more where each call waits for the last and 0.3 less where they overlap. Its own `atan2` had been
wrong in the last bit on one real call in seven.

- **The archive suites**, whole: nothing failed that is this change's. Three of the server's tests that play in real
  time failed once on a busy machine; run in turn on the code before and after, they pass on both with the same
  figures.

## Consequences

- `sig2scn1-standard-relief` drifts from its 59th second. Its twin, `sig2scn1-standard-relief-portable`, has the
  same inputs and rules with the new checkpoints. The old file is kept as it was recorded.
- A recording made before this may drift where one of its calls fell on a last bit. Nothing in it says so: the
  ruleset it pins is unchanged.
- Both ends of a net game already have to be the same build, so nothing changes on the wire.
- A new version of the `libm` crate, or a change to an expression's order in `single.rs`, is a change to the
  simulation. The proof says whether an answer moved.
- 66 of the simulation's 148 calls ran in no recording: flying craft, water-seeking and jump landings for the most
  part. Their functions are proven; their missions are not compared.
