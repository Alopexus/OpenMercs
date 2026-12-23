# ADR 0303: Button pictures in the shell: badges on the controls a pad's buttons press

Status: built, unflown (2026-12-20). The owner's choice of 20 December: "Step 4 of the controller proposal:
button pictures, the automatic choice of set, the Options setting". Presentation only: no `RULE`, no save,
protocol, design-file or recording change; the setting is a new field of the controls file, which reads as
before without it. The original game has no controller in its shell, so this departs from nothing of it.

## What was wrong

The shell's new pad buttons (ADR 0300 to 0302: A and B in the store's quantity window, LT and RT between
panels, the Mechlab's LB, RB, X, Y, Menu and View, A and B on DISCARD's question, and Menu on Instant
Action's LAUNCH since ADR 0274) were nowhere on screen. A player had to know them.

## The rule

1. **A badge on the control a button presses**, while the pad was the last thing used. The badges are
   drawn by the program, in the shell's own type: no image file and no maker's artwork is added.
   - Xbox: a filled disc in the pad's colour with its letter (A green, B red, X blue, Y yellow).
   - PlayStation: a dark disc with the shape outlined in the pad's colour, drawn as strokes (the cross two
     lines, the circle a ring, the square a box, the triangle a closed line), since the shell's typefaces
     carry none of the four.
   - The shoulders, the triggers and the two small buttons: a grey lozenge with the button's name in the
     condensed bold face (LB, RB, LT, RT, View, Menu; L1, R1, L2, R2, Create, Options).
   - The VR hand controllers: their printed letters (A, B, X, Y) on plain grey discs, and the grips (the
     shell's bumpers) as L GRIP and R GRIP. Their Menu is the lasers' back and their triggers the lasers'
     clicks (ADR 0301, the VR shell note), so they get no Menu, LT or RT badge; their View is composed by
     the session's scheme and has no printed label, so it gets none either.
   The colours follow the proposal's mock-up (`mock-button-sets.png`), the proposal's question 6 having
   been left open.
2. **Which set**: a setting on the Controls page (the Options page's CONTROLS tab, desktop and touch):
   Automatic, Xbox, PlayStation, Off. Automatic takes the pad in hand's kind as the input code already
   knows it (`PadKind::detect`, ADR 0034): Sony's USB maker number 0x054C, or a name with DualSense,
   DualShock, PlayStation, PS4, PS5 or Sony in it, is PlayStation; anything else is Xbox. Android's pads
   are told the same way (`pad_android`). The setting is saved in `controls.json` with the other pad
   settings (`button_pictures`); a file from before it reads Automatic.
3. **When**: after a pad's step in the shell (any button the shell takes) until a key, a click, a touch,
   the wheel, or the mouse moved more than 4 pixels from where it stood (the proposal's section 3 and its
   question 7, the proposal's own recommendation); the next step brings them back. Not while the pad types
   in a field or the touch keyboard is up (A and B type there), nor while the devices' first-connect prompt
   takes the steps. A step from a flight device's hat or a script alone brings none. The amber ring keeps
   its own rule (a key, a click or a touch).
4. **Where**, read from the routing's own tables so that a badge cannot disagree with what the button does:
   | Place | Button | On | Read from |
   | --- | --- | --- | --- |
   | Store's quantity window | A | the commit (`BUY 3`); BACK when nothing can be had | ADR 0300: A commits, B cancels whatever the ring is on |
   | Store's quantity window | B | CANCEL (BACK) | ADR 0300 |
   | Any screen with panels | LT, RT | the panel each jumps to, at its top-right | `UiHost::panel_jumps`, the jump's own choice (`jump_target`) |
   | Mechlab | LB, RB | the section's card each selects | `mechlab_screen::bumper_sections`, which the routing reads too |
   | Mechlab | X | the ringed part's `−` | the lab's ringed stops (`ringed`) |
   | Mechlab | Y | the ringed inventory row's FIT | the same |
   | Mechlab | Menu | ACCEPT, APPLY, SEND | while a Mech is open, as the routing acts |
   | Mechlab | View | DISCARD & RETURN, CANCEL; the touch bar's left button | none in a co-op lab |
   | DISCARD's question | B | KEEP EDITING | B and View keep the work |
   | DISCARD's question | A | the answer the ring is on | A presses the ringed control |
   | Instant Action's page | Menu | LAUNCH | ADR 0274 |
   The Mechlab's six show only while they act: none behind a window, a question or the chooser
   (`screens::lab_pad`, the gate the routing reads). LT and RT show only where a jump would move the ring.
5. **Nothing moves**: a badge is painted over space its control already has, astride the control's top
   edge at its top-right corner (its lower half over the control's top margin, above words the control
   centres), or wholly inside the top-right corner of a card, a touch cell or a panel. Nothing is laid out
   for it. A badge is 26 points high on the desktop (17 pixels at 720 lines) and 18 units on the touch
   frame. LT and RT, drawn after the screen, move left past a badge already in their corner (the
   Mechlab's section panel shares its corner with the top card, where LB or RB may stand).
6. Keyboard, mouse and touch are unchanged. The flight's HUD and its bindings page are untouched.

## Checked

- `pad_badges::tests::the_set_follows_the_pad_and_the_setting`: Xbox, DualSense by name, a Sony pad by its
  maker number, an 8BitDo; each setting over each; the hands' set and its missing buttons.
- `pad_badges::tests::the_pictures_show_only_while_the_pad_was_last_used`: a step brings them; a key or a
  click, a move past 4 pixels (not a jitter of 2) take them away; the next step brings them back.
- `pad_badges::tests::a_badge_sits_on_its_control_and_lays_out_nothing`: the rects of a pass are the same
  with and without badges; each badge astride its control's top edge, inside its width.
- `pad_bindings::tests::the_button_pictures_setting_is_saved_and_an_older_file_reads_automatic`.
- `button_pictures_sit_on_the_controls_they_press` (archive-backed, the review career, 1280x720 and the
  touch frame, each of the three sets): LB and RB on the cards of the sections the routing's order gives;
  Menu over ACCEPT and View over DISCARD & RETURN (OWNED MECHS on the touch bar), none of either for the
  hands; no X or Y with the ring on a card; LT and RT inside the panels `panel_jumps` names, and RT then
  lands in RT's panel (on the touch LOADOUT, from HEAD, RT moves nothing and has no badge); X on the ringed
  part's `−`; Y over the ringed row's FIT; on DISCARD's question A and B over KEEP EDITING (the ring's) and
  nothing of the lab's; in the quantity window A over `BUY 1`, B over CANCEL; Menu over Instant Action's
  LAUNCH (none for the hands); no two badges overlapping; and every widget's id and rect the same with the
  pictures on and off in the lab, the window and Instant Action. Each badge is read against the words of
  the control under it, on that control's own layer. The setting's row is in view and was looked at on
  the Controls page of each frame.

## Added on 2026-12-24

- **A on a number's row away from its default returns it** (the Options page's volumes and every track of
  its Graphics tab, which share one row). Left and Right step such a row, so a pad had no way onto its
  DEFAULT key; the key is the pointer's now, Enter and A on the row do its work, and A's picture stands on
  the key while they would. The touch row has no such key: under its figure A's picture and the word
  DEFAULT show instead, while the pictures do. Test:
  `controller_traps_a_returns_a_moved_value_to_its_default`.

## Not done

- The proposal's line in the bottom bar explaining A and B, and a D-pad picture in the quantity window's
  hint line: both would add or change words in a layout.
- Badges on the rest of the shell (the proposal's step 5, not chosen), on the working copy's own CANCEL
  question, and on the other touch questions.
- Nintendo and plain sets: the setting is the four the owner named.
- Moving the mouse does not hide the amber ring (its rule is unchanged); the proposal's question 7 asked
  about both.
- On the desktop's Controls page at 720 lines the pad's walk does not reach the checkboxes below the fold
  (nor this row): they do not bring themselves into view. That is older than this row.
