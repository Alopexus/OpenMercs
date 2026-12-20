# ADR 0300: A pad's A on a store row opens a window to buy or sell that many

Status: built, unflown (2026-12-20). The owner's proposal of 19 December, his words: "For controller input,
it may be worth having a modal on-screen when an item from the list is selected that allows the user to confirm
quantity easily and either buy one or more (directional pad to increment up or down with the total price
updated in the modal accordingly) then either X on Dualsense or A on Xbox controller to confirm, or circle/B to
cancel and return to the list." He chose it for the pad only: the mouse, the keyboard and touch keep BUY ONE,
BUY FIVE, SELL ONE and SELL FIVE as they are. Presentation only: no `RULE`, no save, protocol, design-file or
recording change. The original game has no controller in its shell, so this departs from nothing of it.

## What was wrong

With a pad, buying three of a row was: A on the row, a walk (or RT) to BUY ONE, A three times, with the total
read off the quote beside the list one press at a time; BUY FIVE takes five or nothing in between.

## The rule

1. **A (Cross) on a market row opens the window to buy that row's item; A on an owned row opens it to sell.**
   The row is picked as A always picked it. The window opens on one.
2. **It shows** the action (BUY or SELL), the item's name, how many the row holds and the price (or credit) of
   one, the quantity with its range ("of 1 to N"), how the D-pad steps it, the bound when it is at one, and the
   funds, the total (CHARGE or CREDIT) and the balance after. Its two actions are CANCEL and the commit, which
   names the quantity (`BUY 3`, `SELL 2`).
3. **The D-pad steps the quantity**: Up and Down by one, Right and Left by five; held, they repeat at the menu's
   rate (0.4 s, then every 0.12 s). The quantity is held between one and the most the row allows as things
   stand: the market's copies (or the copies owned), the funds and the storage, run one copy after another on a
   copy of the career exactly as BUY FIVE runs them (`Shell::stock_run`). A step past a bound stops at it; at
   the most the window says which bound it is ("That is all the market holds.", "That is every one you own.",
   "Your funds allow no more.", "Storage allows no more."), and a step down at one says "One is the least."
4. **A confirms**: that many through BUY FIVE's call (`Shell::transact_stock_up_to`), so the same purchase or
   sale, at each copy's own price, with the same notice ("Bought 3, -120,000 C-bills."). **B (Circle) cancels**,
   and so does a click or a touch anywhere outside the window. Either way the window goes and the ring comes
   back to the list's selected row, brought into view: the row it was opened from, or the row that took its
   place when the last copy went.
5. **Nothing to be had**: with no funds for one, or the market shut, the window says why (the store's own
   refusal) and offers BACK alone; A or B puts it away.
6. **It holds the pad** while it is up (the controller's traps' rule, `ui::hold_pad`): the D-pad steps the
   quantity rather than moving the ring, LT and RT jump nowhere, Menu does nothing. Its commit (or BACK) wears
   the ring.
7. **Where**: on the desktop in the other half of the screen from the row (over the owned list for a market
   row, over the market for an owned row); on the touch frame over the quote, right of the list. The rest of
   the screen is dimmed; the row it was opened from stays lit and ringed in amber. The window never covers it.
8. **The pad alone opens it.** A click or a touch on a row and Enter on it pick the row as before; the four
   buttons are unchanged and the pad still reaches them. The window is the shell's: it is drawn wherever the
   store is, the touch frame with a pad and the VR panel included, routed with the rest of the shell's pad
   (`route_pad_steps`).

## Checked

- `shell::stock::tests::a_stock_run_counts_to_the_first_bound`: each count's total to the row's six, the stock
  as the bound; three and the funds with 30,000; one and the storage when full but for one copy; an owned row's
  every copy; asking moves nothing.
- `controller_traps_a_on_a_store_row_opens_its_quantity_window` (archive-backed, the review career's market, at
  1280x720 and on the touch frame, a market row and an owned row): a click and Enter open nothing; A opens it on
  1, naming the item, clear of the row; RT moves nothing; Up, Up, Down, Right, Left give 2, 3, 2, the most (4
  to buy, 6 to sell) and 1; Down at 1 says the least; at the most it says the bound and prints the total and
  the balance after that the store's own single presses give; B spends nothing and the ring is on the row,
  whole; Up held 0.7 s gives 4 steps; A at 3 buys or sells three with BUY FIVE's notice, and the ring is on the
  selected row; a click outside is a cancel; with no funds the window gives the refusal and BACK alone.
- `every_store_action_keeps_the_selection_in_view`, unchanged, passes.
- `controller_traps_a_trigger_jumps_between_panels` and `controller_traps_a_walk_off_a_store_list_settles_on_its_commit`
  now pick their store row as a pad does now: A, then B to put the window away. Their counts are unchanged.

## Not settled

- An owned row's quantity can exceed the row's count: SELL ONE on an intact row sells a damaged copy of the
  same item first (its standing rule), so the review career's "Medium laser x 5" sells six. The window shows
  "5 owned" and "of 1 to 6". The commit's figures are right; the owner may want the words.
- The two actions are plain labelled controls; the button pictures (A, B; Cross, Circle) are a later item's.
