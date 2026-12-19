# ADR 0286: A design's armour and structure are switches, as its heat sinks are

Status: built, unflown (2026-12-19). The owner's word of 19 December 2026: "We also don't seem to have options in
the Instant Action and Multiplayer mechlab for swapping between standard and ferro fibrous armour, or standard
and endo steel structure. Both should also be toggle options, similar to the Double Heatsinks toggle." No `RULE`
version: the lab is not the simulation. The original has no design lab, so this departs from nothing; a
career's lab is unchanged.

## What a career's lab does (`docs/behavior/campaign-lab-transactions.md`, *distributed refit*)

The *Ferro-fibrous armour* kit (action 7, critical 9500) and the *Endo steel* kit (action 8, critical 9000) are
placed, and the player then assigns their criticals one at a time, to a section of his choice, each to that
section's first empty slot: 7 on the Clan technology base, 14 on the Inner Sphere's. The kit is refused when the
eight sections hold fewer empty slots than that. Endo steel makes the internal structure a twentieth of the
chassis's tonnage instead of a tenth; ferro-fibrous makes the armour 19.2 points a ton on the Clan base and 17.92
on the Inner Sphere's instead of 16, and when the last critical is assigned the points allowance is set from the
armour's tonnage at the new rate. Removing any one critical outside the assignment clears them all and returns
the kit; for ferro-fibrous the allowance's tonnage is then the armour's standard mass and the points stay.

## The rule

1. **A design's working copy has two switches beside the heat-sink one** (ADR 0285): ARMOUR, standard or
   ferro-fibrous, and STRUCTURE, standard or endo steel. On the desktop they are rows of the Whole Mech panel,
   SWITCH TO FERRO-FIBROUS / SWITCH TO ENDO STEEL / SWITCH TO STANDARD; on the touch lab they are rows of the
   ENGINE step, TO FERRO / TO ENDO STEEL / TO STANDARD.
2. **On, a switch does in one edit what the kit and its assignment do.** The 7 or 14 criticals are put one at a
   time in the first empty slot of the section with the most empty slots, the first of equals in the lab's
   section order. The count test is the kit's. On the archive's 212 shipped Mechs a career's lab that fits the
   kit and assigns the same sections makes the same configuration, allowance and all.
3. **A switch without room is refused with the counts and changes nothing**, as the XL engine is: "Cannot fit
   endo steel. Need 14 free slots. 9 free." The row shows it in place of its figures.
4. **Off, every critical of the kind is cleared**, as removing one does, and **no kit comes into the lab's
   stock**: this lab holds none. Thrown on and off, the Mech is the one it was.
5. **No tonnage test at the switch**, as for every other lab edit: switching back to standard can leave the copy
   over its chassis's tonnage, which the panel shows, and APPLY and SAVE AS refuse it until armour or equipment
   comes off.
6. **A career's lab refuses both edits and names the kit**, so a co-op crew member cannot send them past the
   host.

## On record

- Two lab edits of their own, `LabEdit::FerroFibrous` and `LabEdit::EndoSteel`, wire kinds 11 and 12, each a
  word 1 (on) or 0 (off); any other word refuses the whole refit.
- **A design file that holds either is version 5** (`OMDES05`), laid out as version 4, lab byte and all. It is
  written only where a design used one of the switches, so every other design is written as version 1 to 4 as
  before, and versions 1 to 4 still read and write back the same bytes. A build from before this decision
  refuses a version 5 file by its version, and its server refuses a joiner's version 5 design the same way.
- **Nothing was added to the design lab's parts.** A stored design names a part by its place in the lab's stock.
- The server judges a switched design as it judges any: the edits done again under the lab's rules, then the
  tonnage.

## The touch ENGINE step scrolls

The heat-sink switch's row (ADR 0285) was drawn at 352 to 408 on the 440 frame, under the bottom bar, which
starts at 360. With three more rows the step's rows now scroll above the bar, three to the 440 frame, as the
ARMOUR step's do. Each stop brings the next row into view when the pad comes to it, and a refused button is
still a stop (ADR 0034) so the pad's walk through the rows never ends at a dark one. A career's lab still has its
three rows, unscrolled and where they were.

## Tests

- `a_designs_lab_switches_armour_and_structure_as_the_kits_do`, `a_switch_without_room_is_refused_with_the_counts`
  (`mercs-campaign`).
- `shipped_mechs_switch_armour_and_structure_as_a_careers_kit_does` (the archive): all 212 shipped Mechs, each
  switch thrown off, on and back, against a career's kit.
- `every_edit_crosses_the_wire_and_back`, `a_malformed_edit_is_refused_and_spoils_the_refit` (`mercs-server`).
- `a_design_with_switched_armour_or_structure_is_version_5_and_older_ones_still_load` (the archive): a version 5
  round trip, the server's judgement, version 4's header refused on it, and versions 4 and 2 as before.
- `a_design_working_copy_is_the_careers_lab_and_commits_nothing` (`mercs-shell`): both switches recorded, the
  tonnage moved, a career's lab refusing.
- `a_designs_engine_step_reaches_its_switches_above_the_bar` (the client): the rows above the bar, the pad's
  walk to each switch, a refused one passed through.

## To take it out

`switch_distributed` in `crates/mercs-campaign/src/lab/edit/refit.rs`, `set_ferro_fibrous` and `set_endo_steel`
in `crates/mercs-campaign/src/lab/edit.rs`; the rows in `mechlab_screen.rs` and `shell_touch_lab.rs`. A design
file of version 5 would then be refused when read.
