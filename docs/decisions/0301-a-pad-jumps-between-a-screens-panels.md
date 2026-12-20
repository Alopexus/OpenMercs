# ADR 0301: A pad's LT and RT jump between a shell screen's panels, each panel coming back to its own row

Status: built, unflown (2026-12-20). The owner's choice of 19 December (the controller proposal's option B,
"panels with a memory", its step 3) and his word of 20 December: "the panel jump should be built as well, in
my opinion." Presentation only: no `RULE`, no save, protocol, design-file or recording change. The original
game has no controller in its shell, so this departs from nothing of it.

## What was wrong

Since a pad walks a long list past its fold (the controller's traps), the walk from a row it picked to the
commit beside the list passes every remaining row. Measured with the shell's pad routing over the Titanium
archive's review career, from row 29 of the store's 59-row market: 30 presses of Down to BUY ONE and 3 of Up
back at 1280x720; on the touch frame Down never reached BUY ONE (it stopped on BUY FIVE) and 4 of Up came back.
On the desktop Mechlab, Right from an inventory row never reached a section's card.

## The rule

1. **A screen declares its panels** as it draws them (`ui::pad_panel`, `ui::pad_panel_from`): an ordered list
   of places on the screen, each a scroll area's view or a group of controls, on its layer. One panel may stand
   in several areas (the Mechlab's two columns of section cards are one).
2. **LT and RT** (L2 and R2 on a DualSense) move the focus ring to the previous and the next panel, round from
   the last to the first. A pull is one jump; a held trigger does not repeat. From a control in no panel, RT
   goes to the first panel and LT to the last.
3. **Each panel remembers the control the ring last stood on in it**, however it came there (pad, keyboard,
   click), noted after every pass. A jump returns there and brings it into view, even when the list was
   scrolled away from it since. A panel never visited takes the control the screen named for it, or else its
   top-most, then left-most, stop on screen. A panel with no stop is passed over. The memory is kept from screen
   to screen, so a screen opened again comes back to its rows.
4. **A jump never lands on a control another layer covers**, and **an open window or question still holds the
   pad**: the triggers do nothing behind it (the controller's traps), nor while the touch keyboard is up, nor on
   the first-connect prompt, nor in the mission menu or the flight's command menu.
5. **Not the VR hand controllers' triggers.** In the VR shell each hand's trigger is its laser click, and the
   hands are also the pad's second source there. The pad state read from the hands is marked
   (`PadState::hands`, set by `PadState::from_xr`) and the shell takes no jump from it. The laser reaches any
   panel directly, so nothing is lost. A gamepad used in the VR shell jumps as on the desktop.
6. Keyboard, mouse and touch are unchanged, and no screen's layout moved.

## The panels declared

| Screen | Panels, in order |
| --- | --- |
| Store (desktop) | the market list, the BUY quote under it, the owned list, the SELL and REPAIR quotes |
| Store (touch) | the mode's list, the bottom bar (starting on its commit, BUY ONE or SELL ONE) |
| Mechlab (desktop) | the inventory list, the section cards (both columns), the right column |
| Personnel (desktop) | the company roster, the Mech assignment column, the hiring hall |
| Saved games (both) | the list, the footer's buttons (starting on LOAD: DELETE acts at once) |
| Mech selector (Instant Action and multiplayer, both) | the results, the footer (starting on USE FOR while it can be used) |

Not declared: the touch Mechlab, whose inventory and sections are separate pages (a page change, not a walk;
the shoulder buttons are the Mechlab's own work); the touch Personnel page; every screen with one panel or a
short walk.

## Checked

- `ui::tests::a_trigger_jumps_between_panels_and_back_to_the_row` (a synthetic two-panel screen: the jumps,
  each panel's memory, the wrap, a list scrolled away and brought back, a window holding the pad, a covered
  control passed over, a screen with no panels).
- `the_hands_triggers_jump_no_panel` (the hands' pull gives no step and moves no ring; a gamepad's jumps).
- `controller_traps_a_trigger_jumps_between_panels` (archive-backed: the store at 1280x720 and on the touch
  frame, the desktop Mechlab and Personnel), with the counts below.
- `every_store_action_keeps_the_selection_in_view` passes unchanged.

## The counts after

With the same fixture and the shell's pad routing, each press's look settled:

| From | To | 1280x720 | Touch frame |
| --- | --- | --- | --- |
| row 29 of the market, picked with A | BUY ONE | 1 RT (was 30 Down) | 1 RT (was: never reached) |
| BUY ONE | the picked row, shown whole | 1 LT (was 3 Up) | 1 LT (was 4 Up) |
| BUY ONE, after the return | BUY ONE again | 1 RT | 1 RT |
| inventory row 3 of 7 (desktop Mechlab) | a section's card (HEAD) | 1 RT (Right never reached one) | (pages) |
| the card | the right column | 1 RT | (pages) |
| the right column | the inventory row | 2 LT | (pages) |
| nothing focused (Personnel) | the company roster; then the Mech assignment column; then back | 1 RT, 1 RT, 1 LT | (not declared) |
| nothing focused (saved games) | LOAD, never DELETE | 2 RT (the list, then the footer) | 2 RT |

The walks by the D-pad are unchanged.
