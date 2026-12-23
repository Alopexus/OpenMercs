# ADR 0327: Aborting a last-chance mission is not the end of the career

- Status: **built, unflown** (2026-12-23). Enhanced; Classic keeps the original's rule. No `RULE` (the simulation is
  not touched), no save or recording change; the lobby's notice of an abort is in protocol 34.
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

Decided 23 December 2026: in Enhanced an abort puts the player back before the mission, to fly it again, in co-op too;
a real defeat ends the career, on `SIG2CAM1` with the death film, and on each of the eleven with the film that fits how
the career ended there; Classic keeps the original's rule.

1. **An abort of a mission whose failure would end the career goes back to before it.** Nothing is settled, paid,
   charged, damaged or counted, as a restart under the other preset already does it. The contract waits aboard the
   DropShip and the autosave holds it there. The way out of the contract is to fly it, or an earlier save.
2. **The mission menu says so**, on the abort's row and in the abort's and the quit's questions.
3. **A mission lost, or out of time, there still ends the career, on the ending that fits it** (the table below), in
   place of what the company was worth, and also when the balance is below zero, where the original disbands the unit
   first. Retiring once the story is over is judged by worth, as it was. **Never a victory's film for a defeat.**
4. **By the data, not by name.** The rule reads the failure successor, so it covers all eleven. A definition outside the
   table, as an add-on's, takes the poor ending's film. A pilot killed has his death film at once and goes to the main
   menu, as before, so it never plays twice.
5. **`LUT4CAM1` is one of them.** Its abort goes back, and losing it ends the career: the original gives the story's end
   (`MEND`, then the choice of free play or retirement) to a defeat too. `MEND` is a victory: the Battle of Tukayyid, at
   Dinju Pass, and a Mech standing over the Clans' wrecks at its end. In free play the contract ends on the board, won,
   lost or aborted, as it did.
6. **A co-op commander's abort goes back too**, for every player: nothing is settled, paid, charged or counted, the
   lobby stays open and tells everyone the mission was called off and can be flown again (protocol 34's `CalledOff`),
   and a player without a Mech is lent his hovercraft again. A match that ends with no outcome is an abort if the
   commander left it while he, or a player still connected, was flying. If it ended because nobody was, it is a defeat.
   A guest who leaves ends nothing for the others. The mission menu says whose mission each of them ends.

### How each defeat ends

Each contract's own report of the loss (`DBFF`) says what became of the pilot, whether an objective failed, the time ran
out or he left the area; the shell tells these apart nowhere, so neither does the ending. The one difference it can
show is whether he came out in his Mech or ejected, and its line does where that matters.

| Contract | How it is lost | What its report says | Film | The ending's line |
| --- | --- | --- | --- | --- |
| `SIG2CAM1`, `SIG5CAM1` (`sig2scn1`) | the area left; ejected | "YOU ARE EXECUTED": a bondsman of Clan Wolf broke his oath | `MDEATH` | Recaptured on Sigurd. Clan Wolf executes a bondsman who breaks his oath. |
| `SIG3CAM1`, `SIG4CAM1` | the pirates' DropShip destroyed; the area left; ejected | "YOU ARE EXECUTED" | `MDEATH` | Left behind on Sigurd. Clan Wolf executes a bondsman who breaks his oath. |
| `GRA4CAM1` | the area left; ejected | "YOU ARE MAROONED": held for a ransom the Combine will not pay | `MPOORW` | Marooned on Gravenhague. The Combine would not pay your ransom. |
| | ejected | the same | `MPOORW` | On foot on Gravenhague, the last DropShip gone, and nobody to pay your ransom. |
| `IVA3CAM1`, `IVA5CAM1` (`iva3scn1`) | the area left | "YOU ARE CAPTURED": twenty years of hard labor | `MPOORW` | Captured on New Ivaarsen. Twenty years of hard labor, and no company left. |
| | ejected | the same | `MPOORW` | Taken on foot on New Ivaarsen. Twenty years of hard labor, and no company left. |
| `MASBCAM1` (`dou1scn1`) | out of time (850 s); ejected | "YOU ARE DEAD": sold into slavery, killed two years later | `MDEATH` | Ambushed on Pitkin and sold into slavery. You were dead in two years. |
| `SPA1CAM1`, `SPA2CAM1` | the command center lost (also `SPA1`'s engines, `SPA2`'s harpoons left standing for 300 s); the area left; ejected | "YOU DIE IN SPACE WHEN YOUR OXYGEN RUNS OUT" | `MDEATH` | The Ice Ship falls into the sun. Your air ran out long before. |
| `LUT4CAM1` | the city lost; the area left | "MISSION FAILED"; others turn the Jaguars back | `MPOORW` | The Jaguars broke your line. Luthien was held without you. |
| | ejected | the same | `MPOORW` | Your Mech lost and the line with it. Luthien was held without you. |
| any other | | | `MPOORW` | Defeated. The company did not survive its last mission. |

`MDEATH` is a wounded pilot on the ground whom a man finds and shoots, so it fits an execution as it stands. `MPOORW`
is a man alone in a dark room with a beer, watching Mechs fight on a screen: alive, and out of it.

## Consequences

What a finished career ended in is read from what its save already keeps, so one that ended in defeat before this shows
its own ending when it is opened again under Enhanced. A career that lost `LUT4CAM1` no longer reaches free play: the
way back is the save from before the battle.

**To put the original's behaviour back**: `ending::abort_flies_again` and `ending::defeat_has_its_own_ending`, one line
each. To give a lost `LUT4CAM1` alone its story's end again: the one line of `ending::defeat_is_the_end`.
