# ADR 0326: A won contract hands over the list its definition carries

- Status: **built, unflown** (2026-12-23). Both presets. No
  `RULE` (the simulation is not touched), no protocol, save, design-file or recording change.
- Related: [contract progression](../behavior/campaign-contract-progression.md), *What a won contract hands over*;
  [the definition format](../formats/campaign-definition.md), `SWNL` and `SMHL`;
  [ADR 0308](0308-a-player-salvages-only-mechs.md).

## Context

A player reported that `GRA5CAM1` should reward the company with four Clan ER medium lasers, an ER large laser, an
ER PPC and a large pulse laser, and that none arrived. The definition does carry exactly that list, in `SWNL`, and
three Mechs in `SMHL`. This project read both chunks as *starting* lists, used once when a career is founded, and
dropped them on every later load.

**That reading was half of it.** The two lists are the definition's **salvage**. The DOS shell still holds the
compiler its authors used, and it names the blocks: `salvageweapons_begin`, `salvageweapons_end`,
`salvagemechs_begin`, `salvagemechs_end`. Founding a career moves `CAMP`'s own lists over whole, which is the only use
Titanium still makes of them.

| | DOS (`MW2SHELL.EXE`) | Titanium (`MW2SHELL.DLL`) |
| --- | --- | --- |
| the roll, on a won commander's debrief | `0x3BD9C` | `0x1001CE81`, runs |
| *Salvaged weapons* in the debrief | `0x3C3A4` | `0x1001D4EC`; its body, after `0x1001D5B8`, is jumped over |
| *Salvaged Mechs* in the debrief | `0x3C668` | `0x1001D923`; jumps to its end at `0x1001D93D` |
| the hand-over, as the debrief is left | `0x3BE9C` | `0x1001CF7F`; jumps to its end at `0x1001CF9A` |

Titanium still makes all four calls. The whole of each routine is in the module, unreached: the salvage screen
(`Salvage.cpp`, the wrecks the player shot down) took their place, and `OUT3CAM1`'s one certain Mech, the Kodiak, was
written into that screen's loader instead. The DOS shell has no salvage screen.

So the DOS release pays `GRA5CAM1`, and Titanium pays nothing for any contract. The won debrief both releases show
(`GRA5DBFS`) speaks of the weapons as the company's own: "We can use them ourselves, or sell them off."

## Decision

1. **A won contract hands over its list as the DOS release does**, for every contract that carries one
   (`mercs_campaign::awards`): both chunks, each record at its own chance, for the selector's cases 1, 2 and 3, in the
   career mode only.
2. **Both presets**, decided 23 December 2026: every contract that carries a list, the way the DOS release pays it,
   its chances included. Titanium's switched-off routines are the later release's change.
3. **Beside the salvage screen**, not in its place: a contract may give both its list and the pile.
4. **The Kodiak comes once**, on the pile, as it did.
5. **A Mech needs a berth.** The original counts nothing; here a Mech past the bay's twelve is left behind, and the
   debrief and the notice say so. The bay's limit is what a purchase and the co-op lobby rely on.
6. **Paid as the debrief is left, in the same save that moves the campaign on.** A career saved at the debrief and
   loaded again is paid when it continues, and never twice. The rolls come from the settled career, so the debrief
   lists what the company will get, and loading it again does not roll again.

## Consequences

- `docs/behavior/campaign-contract-progression.md` has the table of what each contract can give.
- A listed Mech is a wreck its authors made by hand (`CEN50STD` has lost a torso and its missile rack), so it arrives
  damaged, with its chassis's stock configuration as what a repair restores.
- **To give nothing again**, as Titanium does: have `awards::of` return `Awards::default()`.
