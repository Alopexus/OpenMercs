# ADR 0295: A career's ferro-fibrous and endo steel slots are reserved and make way

Status: built, unflown (2026-12-19). **A departure in both rulesets**, Classic and Enhanced, as ADR 0285's
heat-sink rule is: a decided change to the original's Mechlab, not a ruleset column. No `RULE` version (the
lab is the career's, not the simulation), no protocol change, no new save chunk or file version. In co-op the
host's lab judges a crew member's refit, so the host's build decides.

## The owner's word

Asked on 19 December 2026 whether the design lab's reserved slots (ADR 0286, *Reserved slots that make way*)
should reach a career's Mechlab: "I believe so, unless you think otherwise?" The orchestrator agreed. The kit
stays the way a career changes the kind.

## The original (`docs/behavior/campaign-lab-transactions.md`, *distributed refit*)

Fitting the *Ferro-fibrous armour* kit (action 7) or the *Endo steel* kit (action 8) opens an assignment: the
player places each of its 7 (Clan) or 14 (Inner Sphere) criticals by hand, one at a time, each in the first empty
slot of a section of his choice; the lab cannot be left until the last, which takes the kit from the stock
(Commander mode) and, for ferro-fibrous, sets the points allowance. The criticals then stay where he put them:
they can block an XL engine or a weapon, and taking any one out clears the whole kind and hands the kit back.

## The rule

1. **The kit is bought, stocked, fitted and handed back as before.** Its price, its stock, its fitting charge on
   accept and the stock's capacity gate are unchanged.
2. **Fitting it reserves its slots in the one edit**, by ADR 0286's order: the centre torso, the side torsos,
   the legs, the arms, never the head; within a rank the section with more free slots, the left of equals; a
   slot held for a repair (item 55) never. The kit leaves the stock as the last assignment took it. Too little
   room is refused with the counts ("Cannot fit endo steel. Need 14 free slots. 9 free."). A kit of a kind the
   Mech already has is refused (the original would have opened a second assignment).
3. **They make way**, as a design's do: a part, a heat sink or the XL engine is tried as the Mech stands; only
   when refused for room are the reserved slots lifted and the edit tried again, each going back where it was if
   still free, else to a free slot of its own section, else to the next by the order. The edit is refused only at
   the whole Mech's limit, with the numbers ("Need 3 slots. The Mech has 1 free besides ferro-fibrous armour's
   14."). Removing a part leaves them where they are. A stock Mech's own ferro-fibrous or endo steel slots make
   way the same.
4. **Shown as what they are**: a reserved slot reads as its kind, dimmed and marked "moves", on the desktop and
   the touch lab, takes a dropped part, and the section's count says how many it holds.
5. **Not taken out by hand.** The refusal names the control. **RETURN KIT**, a row of the Whole Mech panel
   (desktop: ARMOUR FERRO and STRUCTURE ENDO on one line, each with RETURN KIT, shown only for a kind the Mech
   has) and of the touch lab's ENGINE step (a pad stop each), clears every slot of the kind and hands the kit back
   to the stock, as taking one out did: the same capacity gate, and for ferro-fibrous the allowance's tonnage
   becomes the armour's standard mass with the points kept. It is the lab edit a design's switch to standard
   already is (`LabEdit::FerroFibrous { on: false }`, `EndoSteel { on: false }`, wire kinds 11 and 12), which a
   career's lab now accepts; to ferro-fibrous or endo steel is still refused there and names the kit.

## Careers already saved

- **Hand-placed slots** are where the player put them when the career loads, and from then on they are reserved
  slots that make way. Nothing in the save changes. (A career saved by the build before this, endo steel in its
  left torso eleven and its right three, refused the XL engine, "Left 0 free"; it loads with the fourteen where
  they were and takes the engine.)
- **A kit caught mid-assignment.** A save is refused while the lab holds work, so this build's saves never hold
  one; the original's live record can (it edits the Mech in place, the kit still in the stock until the last
  assignment). A Mech carrying fewer of a kind's criticals than its kit gives is that state: every shipped Mech
  that carries a kind carries the kit's whole count (the archive's 136, none short). On load
  (`Shell::install`, `lab::finish_partial_refits`) the reservation is finished by the order and the kit, if the
  stock holds one, taken as the last assignment takes it (Commander mode): the Mech the player was making, with
  nothing he owned lost. With too little room the kind is cleared instead and the kit is in the stock, handed
  back if it was not. Nothing new is written in the save.

## The desktop lab's right column at 1280 by 720

Item 62's design lab drew the selected section's panel taller by two explanatory lines and a footnote a kind,
and pushed the Whole Mech panel under the bottom bar at 1280 by 720 (1080 points): its points line and COST
DETAILS were drawn over by the bar's notice and buttons. A career's lab adds RETURN KIT rows and its funds. The
two lines are now one line on how reserved slots behave and one naming what removes them (the footnotes a
kind go), and the column scrolls in the room above the bar: with both kinds fitted, a section of reserved slots
selected and a notice in the bar, a career's column measured 138 points taller than that room. Every row is a
control or beside one, so a pad's walk scrolls it. The touch lab's section head counts reserved slots as the
desktop's does ("0 / 12 free · 10 reserved").

## Recorded edits

A co-op crew member's refit travels as recorded lab edits, which the host does again (`coop::judge_refit`).
One recorded before this may hold the kit's assignment (`LabEdit::AssignRefit`) and a slot taken out by hand;
one recorded since holds neither, since this lab refuses both. So the host does a refit again with a slot taken
out by hand clearing its kind (`WorkingCopy::kind_cleared_by_hand`, item 62's flag) always, and with the kit
assigned by hand (`WorkingCopy::refits_assigned_by_hand`) exactly when the refit holds an assignment. Every edit
that fits as the Mech stands does what it did, so an older refit gives the Mech it gave. A design's stored edits
are unchanged: a design's lab still opens the assignment for a kit, as its stored edits need, and holds none of
its own. An assignment by hand is never helped by reserved slots making way: a kit refused for room is refused as
the original refuses it, so no assignment opens that the Mech could not finish (the archive's census of shipped Mechs found a case
where it would have).

A build from before this, as a host, refuses a newer crew member's RETURN KIT and a part fitted by making way.
Protocol 30 is unchanged; crew members are expected to run the host's build.

## The simulation and recordings

A recording carries its own Mech, and the lab runs only in the shell. The eleven standard flights
(`tools/perf/standard-run`) replay to every checkpoint.

## Tests

- `a_careers_kits_reserve_their_slots_and_an_xl_engine_fits`, `a_weapon_fits_where_a_careers_reserved_slots_sit`
  (the refusal's numbers), `a_careers_kit_comes_back_by_its_row_and_not_a_slot`, `slots_held_for_repair_take_no_part`,
  `a_kit_assigned_by_hand_is_refused_where_only_reserved_slots_are_free` (`mercs-campaign`).
- `a_crew_refit_recorded_with_slots_assigned_by_hand_replays_as_made`,
  `a_crew_members_kit_reserves_its_slots_and_its_row_hands_it_back` (`mercs-campaign`, co-op).
- `a_career_saved_with_slots_placed_by_hand_keeps_them_and_they_make_way`,
  `a_career_saved_mid_assignment_loads_with_the_reservation_finished` (`mercs-shell`, on two careers saved by the
  build before this, `crates/mercs-shell/tests/fixtures`).
- `the_right_column_ends_above_the_bar_and_a_reserved_slot_takes_a_drop` (the client, the archive: a career's lab
  with both kits and a design's with both switches, a notice in the bar; a part dropped on a reserved slot).
- `a_designs_engine_step_reaches_its_switches_above_the_bar` (a career's RETURN KIT rows by pad and tap),
  `the_touch_section_head_counts_reserved_slots` (the client).
- The archive: `shipped_refits_keep_cooling_stock_and_distributed_slots_together` and
  `shipped_mechs_switch_armour_and_structure_into_reserved_slots` (a career's kit on every shipped Mech, against
  the assignment by hand), `shell_walk`'s refit walk (fitted, saved, reloaded, the XL engine taken).

## To put the original's behaviour back

`fit_kit` in `crates/mercs-campaign/src/lab/edit/refit.rs` (its caller in `place_inner` goes back to
`start_distributed`), the career's arm of `set_kind` and of `remove_inner` in `lab/edit.rs`, and the `design`
gate `making_way` used to carry; the rows in `mechlab_screen.rs` and `shell_touch_lab.rs`.
