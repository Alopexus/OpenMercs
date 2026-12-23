# ADR 0327: Aborting a last-chance mission is not the end of the career

- Status: **built, unflown** (2026-12-23). Enhanced; Classic keeps the original's rule. No `RULE` (the simulation is
  not touched), no protocol, save or recording change.
- Related: [campaign event movies](../behavior/campaign-cinematics.md),
  [contract progression](../behavior/campaign-contract-progression.md), *The ending*.

## Context

A player aborted `SIG2CAM1` and was shown the film of a company that retires rich. `SIG2CAM1` and `SIG3CAM1` name
`DEATH` as what follows a failure. An abort returns outcome code 0, which the shell's selector (`0x1001D1D3`) takes for
a failure, and `DEATH` posts the ending (`0x1001EC9A`), which picks `mrich` or `mpoorw` by the company's worth alone:
15,000,000 or more is rich, whatever ended the career. So the original does this, and so did this project. The mission
menu said "Counts as a failed mission" and nothing of the career.

The original's own shell does not mean such a contract to be abandoned. Aboard the DropShip it refuses to cancel one,
where the contract's abort name or its first failure successor is `DEATH` (`0x10023F12`, "You cannot abort this
campaign"), and this project refuses it there too.

Eleven definitions a career reaches end it on a failure: `SIG2` to `SIG5CAM1`, `GRA4CAM1`, `IVA3CAM1`, `IVA5CAM1`,
`MASBCAM1`, `SPA1CAM1`, `SPA2CAM1` and, with the story, `LUT4CAM1`.

## Decision

Decided 23 December 2026: in Enhanced an abort puts the player back before the mission, to fly it again; a real
defeat ends the career with the death film, `MDEATH`, not the rich or the poor one; Classic keeps the original's rule.

1. **An abort of a mission whose failure would end the career goes back to before it.** Nothing is settled, paid,
   charged, damaged or counted, as a restart under the other preset already does it. The contract waits aboard the
   DropShip and the autosave holds it there. The way out of the contract is to fly it, or an earlier save.
2. **The mission menu says so**, on the abort's row and in the abort's and the quit's questions.
3. **A mission lost, or out of time, there still ends the career**, on `MDEATH`, and the ending says the company was
   defeated in place of what it was worth. Retiring once the story is over is judged by worth, as it was.
4. **By the data, not by name.** The rule reads the failure successor, so it covers all eleven, not `SIG2` and `SIG3`
   alone. `LUT4CAM1`'s abort goes back too, where it played the story's completion; a defeat there keeps the
   original's rule, which is that film for either result. In free play its abort stays a failure, which opens the board.
5. **Co-op is not changed**: a commander's abort there settles as it did, since the lobby tells every player its
   result. The death film is the commander's all the same.

## Consequences

Which of the two a finished career was is read from what its save already keeps, so one that ended in defeat before
this shows the death film when it is opened again under Enhanced.

**To put the original's behaviour back**: `ending::abort_flies_again` and `ending::defeat_plays_the_death_film`, one
line each.
