# ADR 0277. Text chat in multiplayer and co-op missions

Accepted 2026-12-12 for Classic and Enhanced. No simulation, save or protocol change.

## Flying

Press **Enter** or **numpad Enter** during a match to write to everyone.
**Shift+Enter** starts a team line. In free-for-all each pilot is their
own team. Use all-chat there. The editor labels the destination.
Backspace edits, Enter sends and Escape discards. A blank line closes
the field. Alt+Enter still switches fullscreen outside the editor.
The mission menu and command computer keep their keys while open.

The match keeps running. Opening chat releases flight controls, preserving
the reverse setting. Losing focus discards the draft. The last eight lines
stay on this connection. After twelve seconds a line disappears from the
HUD until chat reopens. The panel limits the visible rows so long messages
leave room for the view. The counter measures UTF-8 bytes, up to 200.
Only messages echoed by the server appear in the history.

Set **MERCS_CHAT=off** on a client to disable match chat and restore the
previous flight input. Solo missions and the co-op lobby are unchanged.

## Delivery

The co-op commander and the lance join the mission through the same
match host as other network pilots. The co-op lobby has a separate
connection and audience. During flight the client uses the existing
ordered reliable ChatSend and ChatRelay messages. The host takes the
sender slot from the authenticated connection. It sends to in-game
connections only, including the sender. Team delivery compares pilot
groups and excludes watchers. In co-op the whole lance is one team. The receiver resolves the slot against
the latest ordered score board immediately so seat reuse cannot rename
a past line. The slot remains visible beside remote callsigns.

The decoder bounds lengths. The host rejects blank or unsafe lines,
including embedded controls and directional overrides. Each connection
can send three lines in a burst, then one per second. Excess lines are
dropped. The receiver checks text from the host too. The editor uses
keyboard text and the HUD font. Character coverage depends on that font.
Chat never enters a flight recording or a simulation order.

## Verification

The client tests under `match_chat` exercise the keyboard, bounded history
and HUD canvas. The loopback test uses two authenticated clients and a
small in-memory session. It reverses seating for co-op, checks team
visibility across groups, and checks sender echo and delivery to the peer.
