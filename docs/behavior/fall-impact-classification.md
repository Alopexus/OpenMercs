# Fall-impact classification

Status: separate state classifier tentative; primary landing-damage path now
confirmed

## Claim

The simulation contains a landing/fall handler that classifies a candidate
vertical-motion scalar, writes a one-byte state to the controlled object's
record, and separately emits a diagnostic for a more-negative value. The state
is consumed elsewhere; this function does not itself calculate or apply damage.

## Static evidence

- Edition module: `mercsw.dll`
- SHA-256:
  `0E3D7CCCB004EB7DC9FF8F6E9935AE1A9A71DEE3A69E52DBFD1CF42543662376`
- Handler address in the preferred image base: `0x100642D5`
- State-writer address: `0x100643D0`
- Handler size recovered by Ghidra: 251 bytes
- State-writer size recovered by Ghidra: 17 bytes
- Evidence type: `static`
- Confidence: tentative

Recovered constants used by the handler:

| Value | Current interpretation |
|---:|---|
| `20000.0` | A separate gate on another object scalar; semantic meaning unknown |
| approximately `-13.730763` | Candidate impact-classification boundary |
| approximately `-12.115379` | Candidate impact-classification boundary |
| approximately `-16.15384` | Boundary associated with an excessive-fall-speed diagnostic |

The negative scalar is probably vertical velocity or a closely related motion
term, but its field type, coordinate convention, units, and time basis are not
yet proven. The boundaries must not be implemented as damage constants yet.

The primary physical movement update has since established the runtime Y
velocity field and a separate direct landing-damage rule. It calls a landing
state helper below `-5.384613`; with the applicable gameplay option enabled it
also damages both legs below `-16.15384` using the formula documented in
[mech-movement.md](mech-movement.md). That evidence does not by itself assign
the byte written by this separate classifier.

## Next falsifiable steps

1. Find every reader and writer of the candidate motion field and the one-byte
   state field.
2. Trace the state consumer to the actual damage application path.
3. Recover the coordinate/unit conversion used by the main movement update.
4. Compare a controlled jump-jet landing immediately above and below each
   boundary if static cross-references do not resolve the semantics.
5. Promote the claim to `probable` only after the state meanings and units are
   corroborated.
