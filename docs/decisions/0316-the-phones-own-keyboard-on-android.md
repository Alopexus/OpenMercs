# ADR 0316: The phone's own keyboard on Android

- Status: **built** (2026-12-21), not yet tried on a device. Presentation and input only: no `RULE`, no protocol
  (31), ruleset (146), save, design-file or recording change. Android only; the desktop, the headset and the pad
  are unchanged.
- Related: `crates/mercs-client/src/osk_system.rs` (new), `crates/mercs-client/src/osk.rs` (`offer_with`,
  `open_numbers`, `Keyboard::show_touch`, `Out::Replace`), `crates/mercs-client/src/android.rs` (`SystemEntry`,
  `KEYBOARD_LEVER`), `crates/mercs-client-android/java/` (`TextEntry.java`, `TextEntryRules.java` new; `Game.java`,
  `Launcher.java`), `tools/android/TextEntryTests.java`, ADR 0034 (the on-screen keyboard).

## Context

On the phone every text field of the touch shell was typed on the game's own keyboard (`osk.rs`,
`Keyboard::show_touch`), drawn by the shell. Typing on it was slow and dropped letters: a key registers on a
toolkit click, which costs at least three passes of a shell held to 30 frames a second on Android; the touch
translation follows one finger only (a second thumb is discarded); and a letter queued in the same pass as the
next press can be lost to the field's focus being surrendered and handed back. It also offered none of what a
phone's keyboard does: swipe typing, corrections, another language's letters.

The obvious repair does not work. The game is a `NativeActivity`. Raising the system keyboard over its window
(`show_soft_input`, what winit's `set_ime_allowed` does) shows a keyboard, but the window has no input
connection: winit's Android backend turns key events into input and never an IME commit, and android-activity's
NativeActivity text input is a no-op. Most keyboards commit text through an input connection, so their letters
would never arrive.

## Decision

1. **A finger's tap on a text field opens a text entry of the game's activity.** `TextEntry.java` shows a small
   `Dialog` docked at the top of the screen (its own window, so it has a view hierarchy and an input connection)
   with the field's label, one `EditText` and the field's last key as a button, and raises the keyboard for it.
   The game draws on behind it, not dimmed, so a search's list filters as it is typed and Find Mech's suggestions
   follow.
2. **The entry follows the field's kind** (`TextEntryRules.inputType`, `imeOptions`): a name (Company name,
   Commander, Callsign, Mech name) starts with a capital and is never corrected; a search and an address
   (Direct connect) are never corrected, the address on the URI layout; a password (the multiplayer password, the
   lobby password) is masked and not learnt by the keyboard; a stepper's value takes figures; a chat line is
   corrected sentences; anything else is plain text. The keyboard's action key is the field's last key (NEXT, DONE,
   SEND). **Never the keyboard's full-screen editor** (`IME_FLAG_NO_EXTRACT_UI`, `IME_FLAG_NO_FULLSCREEN`): in
   landscape it would cover the game, and the point of typing live into a search is seeing the list.
3. **The client calls the activity; the activity never calls the client.** In the game's process (`:game`) the
   library is loaded by NativeActivity, not by `System.loadLibrary`, so a Java `native` method there has no binding
   to count on (an unbound one throws on the UI thread). The client calls `Game.textEntryOpen`, `textEntryTake`
   and `textEntryClose` by name through JNI on its own thread; what the entry says (each change of its whole
   text, its last key with the text, a dismissal with the text, or that it could not be shown) waits in an inbox
   and is taken once a shell pass (`osk_system::pass`). Calls by name on the activity object need nothing of the
   app's identity: the Java package is `com.openmercs.review.gl1` in every APK.
4. **A field's text is replaced whole** (`osk_system::replacement`): select all, then the text as a paste (a delete
   for none), to the focused field as the toolkit's own events. It does not depend on the cursor, a page cannot
   tell it from typing, and the field keeps the focus while the entry is up (the entry's window takes every touch,
   and the pad rests while the game's window is not in front; the pass asks for the focus again each time).
5. **The last keys do what the game's keyboard's do.** NEXT puts the text in the field and opens the entry on the
   next field; DONE, Back, a tap outside and the game going to the background put the entry away with the text
   kept; SEND puts the line in the field followed by Enter (the page sends it, as with the game's SEND) and keeps
   the entry up, emptied, for the next line.
6. **The game's own keyboard stays**: for the pad's A on a field (a pad cannot type on the phone's keyboard); for
   any entry that cannot be had (the call fails or throws, the entry says it could not be shown, the inbox cannot
   be read), when it opens on that field with one line in the log; and for a player who chooses it, in the
   launcher's Controllers page (*Built-in keyboard*, off by default), which reaches the game as
   `MERCS_ANDROID_KEYBOARD=own`, as a developer may set it.
7. **The entry goes with the game**: it is dismissed in the activity's `onPause` and `onDestroy`, and it puts itself
   away if the client stops taking its inbox for three seconds (a screen that ended under it). The game's window
   is set never to resize for the keyboard, and the entry's window hides the system bars as the game does.
8. **A password's text is never logged**, on either side: the Java logs nothing, and the client's printed forms of
   a request and a note show a text's length only.

## Consequences

- Every field that offers itself to the touch keyboard (`osk::offer`, `offer_with`) is reached through one path;
  a stepper's typed value (`osk::open_numbers`) too, as a number entry with a keyboard's decimal comma read as the
  point.
- What could not be checked without a device: the dialog's look and position on the phone, whether a given
  keyboard honours "no corrections" for names and searches (some disable swipe typing in such fields), the system
  bars while the entry has the focus, and the three-second watchdog against a slow frame.
- `show_soft_input` on the native window stays unused.
