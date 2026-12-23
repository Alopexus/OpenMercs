# ADR 0286: A design's armour and structure are switches, as its heat sinks are

Status: built, unflown (2026-12-19); revised the same day by the owner's word on reserved slots (below,
*Reserved slots that make way*). The owner's word of 19 December 2026: "We also don't seem to have options in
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
   ferro-fibrous, and STRUCTURE, standard or endo steel. On the desktop they share one line of the Whole Mech
   panel, TO FERRO / TO ENDO / TO STANDARD (rows of their own with longer words until 2026-12-23); on the touch lab they are rows of the
   ENGINE step, TO FERRO / TO ENDO STEEL / TO STANDARD.
2. **On, a switch reserves the kit's 7 or 14 slots in one edit**, each in the next free slot by the reserved
   slots' order (below), never the head. On the archive's shipped Mechs a career's lab that fits the kit and
   assigns the same sections makes the same configuration, allowance and all.
3. **A switch without room is refused with the counts and changes nothing**, as the XL engine is: "Cannot fit
   endo steel. Need 14 free slots. 9 free." The free slots counted are every section's but the head's. The row
   shows it in place of its figures.
4. **Off, every critical of the kind is cleared**, as removing one does, and **no kit comes into the lab's
   stock**: this lab holds none. Thrown on and off, the Mech is the one it was.
5. **No tonnage test at the switch**, as for every other lab edit: switching back to standard can leave the copy
   over its chassis's tonnage, which the panel shows, and APPLY and SAVE AS refuse it until armour or equipment
   comes off.
6. **A career's lab refuses both edits and names the kit**, so a co-op crew member cannot send them past the
   host. (Since ADR 0295 a career accepts the edit to standard: its row's RETURN KIT, which hands the kit back.)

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

## Reserved slots that make way (tester feedback item 62)

As first built, the switches placed their slots where the most room was and left them there, which filled the
side torsos: a Commando with both switches thrown refused an XL engine ("Left 1 free, right 2 free"). The
owner, 19 December 2026: "The ferro-fibrous and endo steel slots should probably be fit around what else the
player tries to assign, preventing them from placing anything more if there are insufficient slots available
to 'move' the FF or ES slots into ... The defaults should probably be the three torso positions, then the
legs, then the arms."

1. **The order.** The centre torso, then the two side torsos, then the legs, then the arms; never the head.
   Within a rank the section with more free slots takes the next one, the left of equals first, so a rank's two
   sections fill evenly. A slot held for a repair (item 55) is never free.
2. **They make way.** In a design's lab every critical of the two families, a switch's or one the stock Mech
   ships with, is a reserved slot. A part, a heat sink or the XL engine is tried as the Mech stands; only when
   that is refused for room are the reserved slots lifted and the edit tried again. Each reserved slot then
   goes back where it was if that slot is still free, else to a free slot of its own section, else to the next
   free slot by the order. A stock Mech's are where its file puts them until something needs their slot.
3. **The limit is the whole Mech's**, with the numbers: "Need 3 slots. The Mech has 2 free besides
   ferro-fibrous armour's 14." Nothing changes. Free here is every section's but the head's, held slots apart.
4. **Removing a part leaves them where they are.** Nothing moves back towards the order: a removal does
   exactly what it did, so a stored design's removals replay unchanged.
5. **Shown as what they are**: a reserved slot reads *Endo steel* or *Ferro-fibrous armour*, dimmed and marked
   "moves", on the desktop and the touch lab, takes a dropped part, and the section's count says how many it
   holds.
6. **Not removed by hand**: the refusal names the switch. A design saved before this may have taken one out by
   hand, which cleared the kind and put the kit in the lab's stock; a stored design's edits are always done
   again under that rule (`WorkingCopy::kind_cleared_by_hand`, turned on with `first_sink_deciding` in
   `Shell::lab_replay` and the server's `Draft`). No design made since can hold such a removal, so this changes
   nothing for them.
7. **Every edit that fits as the Mech stands does what it did**, so designs of versions 1 to 4 replay exactly
   as before (a stored design holds only edits its lab accepted). Version 5's switches now place by the new
   order; no version 5 file has left the machine it was made on. No new file version, wire kind or `RULE`.
8. **A career's lab was unchanged** here: there the kit and its slot-by-slot assignment were the original's.
   ADR 0295 (the same day) brings the reserved slots to a career, the kit still the way in and RETURN KIT the
   way out.

The census of the shipped Mechs, the head no longer counted: switched Clan/IS [ferro, endo] [[89, 91], [111,
109]] (was [[91, 91], [111, 109]]), refused for room [[4, 2], [8, 10]] (was [[2, 2], [8, 10]]): two Clan Mechs
whose seven free slots included the head's. With both switches thrown, the XL engine is taken by 11 Clan and 73
Inner Sphere Mechs that had none, every Commando variant among them; 20 Inner Sphere Mechs lack the room in
all, and 3 the room in their side torsos.

## The touch ENGINE step scrolls

The heat-sink switch's row (ADR 0285) was drawn at 352 to 408 on the 440 frame, under the bottom bar, which
starts at 360. With three more rows the step's rows now scroll above the bar, three to the 440 frame, as the
ARMOUR step's do. Each stop brings the next row into view when the pad comes to it, and a refused button is
still a stop (ADR 0034) so the pad's walk through the rows never ends at a dark one. A career's lab still has its
three rows, unscrolled and where they were.

## Tests

- Item 62: `a_part_fitted_where_reserved_slots_sit_moves_them`,
  `a_part_beyond_the_whole_mechs_room_is_refused_with_the_numbers`, `an_xl_engine_fits_after_both_switches`,
  `a_reserved_slot_is_not_removed_by_hand` (`mercs-campaign`); `shipped_mechs_switch_armour_and_structure_into_reserved_slots`
  (the archive, replacing `shipped_mechs_switch_armour_and_structure_as_a_careers_kit_does`);
  `an_older_design_that_removed_a_reserved_slot_by_hand_still_loads` (`mercs-server`, the archive).

- `a_designs_lab_switches_armour_and_structure_as_the_kits_do`, `a_switch_without_room_is_refused_with_the_counts`
  (`mercs-campaign`).
- `shipped_mechs_switch_armour_and_structure_into_reserved_slots` (the archive): all 212 shipped Mechs, each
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
