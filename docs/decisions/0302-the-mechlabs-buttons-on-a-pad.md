# ADR 0302: The Mechlab's buttons on a pad: LB and RB the section, X strips, Y fits, Menu applies, View discards

Status: built, unflown (2026-12-20). The owner's choice of 19 December (the controller proposal's option B,
"panels with a memory", its step 2) and of 20 December: "Step 2 of the controller proposal: the Mechlab's
buttons". Presentation only: no `RULE`, no save, protocol, design-file or recording change; every button
makes the shell call its on-screen control makes. The original game has no controller in its shell, so this
departs from nothing of it.

## What was wrong

A pad's buttons in the Mechlab were the D-pad, A and B alone (and, since ADR 0301, LT and RT). Measured with
the shell's pad routing over the Titanium archive's review career, from the ring on the HEAD card, as the
fewest presses a search over the walk finds:

| Task (the ring on the HEAD card) | 1280x720 | Touch frame |
| --- | --- | --- |
| Strip the right arm's first part that comes off (slot 5) | 7: Down, Down, A, Left, Up, Right, A | never: from the right arm's card the walk reaches 25 stops and none of its parts. The four fixed actuators open the arm, their `-` are dark (no stops on the touch frame), and the two rows the slots show hold only them |
| Fit an inventory row (SRM 6 ammo, 4th of 7) into a section it fits (desktop the right torso, touch the right arm) | 7: Down, A, Down, Down, Down, Down, A | 10: Down, A, Right, Right, A (ADD EQUIPMENT), Down, Down, Down, Down, A |

And **A on a desktop inventory row's FIT lost the ring**: the item went into the section, and the ring was
gone (the next Down started again from the STARPORT tab), so a second item took the whole walk again.

## The rule

1. **In the Mechlab** (a career's, a design's working copy, a co-op player's), with a Mech open:
   - **LB and RB** (L1 and R1) select the section before and after, round, in the order the frame lays the
     cards out: on the desktop down the left column and then down the right (HEAD, RIGHT TORSO, RIGHT ARM,
     RIGHT LEG, CENTRE TORSO, LEFT TORSO, LEFT ARM, LEFT LEG: the Mech stands between the columns); on the
     touch frame the grid's rows, left then right (HEAD, CENTRE TORSO, RIGHT ARM, LEFT ARM, RIGHT TORSO, LEFT
     TORSO, RIGHT LEG, LEFT LEG). The same call as a press on the card.
   - **X** (Square) on a fitted part strips it, as its `−` does (`remove_part`, the same refusal and its
     log line; a part the lab will not let go is refused with the lab's sentence).
   - **Y** (Triangle) on an inventory row fits it into the selected section, as its FIT does
     (`Shell::lab_place`; a row that cannot go in is refused with the lab's sentence).
   - **Menu** is the bar's ACCEPT (a working copy's APPLY, a co-op lab's SEND). Where the bar's button is dark
     its reason is said, and nothing is applied.
   - **View** is the bar's DISCARD & RETURN: with work pending it puts up the discard question the bar's button
     puts up (the controller's traps), its focus on KEEP EDITING; with none it returns to the owned Mechs at
     once (the touch bar's OWNED MECHS). In a working copy it is CANCEL, which asks when there are edits. In
     a co-op player's lab it does nothing: that bar's BACK TO LOBBY leaves without asking.
2. **"The ringed item"** is the stop the ring stands on: a fitted part's `−` or its words, an inventory row's
   FIT or its words. The lab names each stop for what it stands for as it draws it
   (`mechlab_screen::ringed`), and the shell's pad routing reads the ring's (`screens::lab_button`). A button
   with nothing of its kind under the ring (X on a card, Y on a part) does nothing and says nothing.
3. **The ring stays in the lab after an edit.** After X, Y, or A on FIT or `−`, the ring goes to the stop now
   at the same place among the rows of its kind (the next part, the next row), the last of them if fewer are
   left, else the selected section's card (`ring_after`, `settle_ring`). LB and RB with the ring on a part keep
   it on the new section's parts. This mends the lost ring of A on a desktop FIT.
4. **The panels a part is reached by** (ADR 0301's, named for these buttons): the desktop's right column
   starts on the selected section's first part that comes off, so a fresh RT stands on it; the touch frame's
   LOADOUT declares two panels, the section grid (from the chosen section) and the slots (from the first part
   that comes off, brought into view under the slots' fold). ADR 0301 left the touch Mechlab without panels;
   these two are on one page and change no D-pad walk.
5. **An open window or question holds the pad**: behind the Weapon groups or Fitting costs window, the touch
   keyboard or any question, none of the six acts. On DISCARD's question (and a working copy's), **View
   answers as B does, keeping the work**: View opens the question and View again puts it away.
6. Keyboard, mouse and touch are unchanged, and no layout moved. The buttons are fixed, as A and B are
   (the proposal's question 1, its recommendation). The VR hand controllers give them too: their face buttons
   are a pad's, their grips the bumpers.

## What each button meant before, where the Mechlab is reached from

| Button | Before, in the Mechlab | Before, elsewhere in the shell | In flight (unchanged) |
| --- | --- | --- | --- |
| LB / L1 | nothing | nothing | the pad's own binding (the flight's layers) |
| RB / R1 | nothing | nothing | the pad's own binding |
| X / Square | nothing | nothing | the pad's own binding |
| Y / Triangle | nothing | nothing | the pad's own binding |
| Menu / Options | nothing | LAUNCH on the Instant Action page (ADR 0274), from which a working copy is opened; the on-screen keyboard's DONE while it is up | the mission menu |
| View / Create | nothing | nothing | the pad's modifier (`pad_bindings::MODIFIER`) and autopilot |
| LT and RT | the panel jump (ADR 0301) | the panel jump | unchanged |
| Right stick | turns the Mech | turns the Mech, scrolls the reading panes | unchanged |

The shell lets go of a button held across the change between shell and flight (`HandoverLatch`), so none of
these fires in flight from a press in the lab. In a working copy, Menu is APPLY, not the Instant Action
page's LAUNCH: the page under the copy is not the shell's screen while the copy is open.

## For the button pictures (item 80): screen, button, action

| Screen | Button | Action | The control it drives (where a badge goes) |
| --- | --- | --- | --- |
| Mechlab (desktop and touch) | LB | the section before | the section cards (desktop: `lab-card-rect` cards; touch: `("touch-lab-section", index)`) |
| Mechlab (desktop and touch) | RB | the next section | as LB |
| Mechlab (desktop and touch) | X | strip the ringed part | the ringed part's `−` (desktop: the part's stops, `Ringed::Fitted`; touch: `("touch-lab-remove", section, slot)`) |
| Mechlab (desktop and touch) | Y | fit the ringed row into the selected section | the ringed row's FIT (desktop: `Ringed::Stock`; touch: `("touch-lab-fit", index)`) |
| Mechlab, a career's | Menu | ACCEPT | the bar's ACCEPT (touch: `touch-lab-accept`) |
| Mechlab, a working copy | Menu | APPLY | the bar's APPLY TO ... (touch: `touch-lab-accept`) |
| Mechlab, a co-op player's | Menu | SEND TO COMMANDER | the bar's SEND (touch: `touch-lab-accept`) |
| Mechlab, a career's | View | DISCARD & RETURN (asks with work pending; else OWNED MECHS on touch) | the bar's DISCARD & RETURN (touch: `touch-lab-owned`) |
| Mechlab, a working copy | View | CANCEL (asks with edits) | the bar's CANCEL (touch: `touch-lab-owned`) |
| Mechlab, a co-op player's | View | nothing (BACK TO LOBBY leaves without asking) | none |
| Mechlab's DISCARD question | View | KEEP EDITING (as B) | the question's KEEP EDITING |
| every shell screen with panels (ADR 0301) | LT, RT | the panel before, the next panel | the panels' titles |
| Instant Action page | Menu | LAUNCH (ADR 0274) | LAUNCH |
| every shell screen | A, B | press, back | the bar's line |

The desktop bar's buttons have no fixed id: find them by their words, as the tests do. The stops X and Y act
on are listed each pass by `mechlab_screen::ringed_at`.

## Checked

- `the_labs_buttons_are_steps_of_their_own` (a press of LB, RB, X, Y and View, on a gamepad and on the VR
  hands, is its step once; held two seconds, no more).
- `controller_traps_the_labs_buttons` (archive-backed; 1280x720 and the touch frame, a career's lab and a
  working copy): LB and RB walk the sections in order and round; X and Y on a card do nothing and say
  nothing; X strips, Y fits, the ring kept; Y on a desktop row that cannot go in says the lab's refusal; View
  asks with work pending and a second View keeps the work; behind the question LB, X, Y and Menu do nothing;
  Menu accepts (APPLY in a working copy, the refusal said where the bar's button is dark); View with nothing
  pending returns to the owned Mechs; behind the Weapon groups window none of the six acts.
- `controller_traps_the_labs_buttons_press_counts` (archive-backed): the counts above, and where the ring
  rests after A and Y on FIT and A and X on `−`, on both frames.
- Item 78's `controller_traps_a_trigger_jumps_between_panels` and the store's guard
  `every_store_action_keeps_the_selection_in_view` pass unchanged.

## The counts after

| Task (the ring on the HEAD card) | 1280x720 | Touch frame |
| --- | --- | --- |
| Strip the right arm's first part that comes off | **4**: RB, RB, RT, X (was 7) | **4**: RB, RB, RT, X (was never) |
| Fit the inventory row into the section | **6**: RB, LT, Down, Down, Down, Y (was 7): three presses and one a row | **10**: RB, RB, Right, Right, A, Down, Down, Down, Down, Y (was 10) |
| A on a desktop row's FIT, then Down | the ring on the next row's FIT, and Down walks on from it (was: the ring gone, Down at the STARPORT tab) | the ring on the next row that fits, else on TO THE SLOTS, the page's start |

Each walk is the fewest presses a search over the walk found, pressed again on a fresh lab before it was
counted. The proposal asked for 3 to 5 presses (a fit "about 3, plus 1 per row"): strip is 4 on both frames,
fit on the desktop 3 and one a row. **The touch
frame's fit is no shorter**: ADD EQUIPMENT is a page of its own and the walk to it and down its list is the
same, and LB and RB cost what the walk to the card and A did. The right arm's strip on the touch frame was
not possible with a pad before; RT now reaches the part (below).
