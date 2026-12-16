# The connection troubleshooter

Written 2026-12-16 for tester feedback item 22. This is OpenMercs's own feature; the original has
no joining after launch and nothing to diagnose.

## What a failed join carries

Beside its words (`net_notice::Notice`), each failed join carries a diagnosis
(`net_diagnosis::Diagnosis`): the step it failed at (`Phase`, nine of them, in the order a join
takes them), a reason code (`Reason`, 27 codes) and, where the attempt was timed, how long it had
run. The diagnosis is set where the failure is detected in `net_play.rs` and is never read back
out of a sentence. A server's refusal keeps the server's own reason.

The MULTIPLAYER page, the standalone notice window and the console print the same diagnosis. The
notice window grows to hold it (`net_notice::height_for`), so the step and the advice stay clear
of the closing hint.

## What it claims

Only what the attempt showed. A connection that got no reply says so and stops there: a stopped
server, a wrong address, a closed port and a firewall look the same from the client, and the
advice names what to check without choosing one.

## The page's three buttons

- **TROUBLESHOOT** opens a panel under the notice: the step that failed, the panel's two actions,
  what is known and what to try. A failure that a retry cannot change says so.
- **RETRY** runs the same join again to the game still selected, with the Mech, callsign and
  password as they stand, and asks for the seat afresh (the seat is reviewed again, as JOIN
  does). It is not offered after a co-op mission's join, which the lobby owns.
- **BACK** puts the notice away and keeps the selection, the Mech and the password.

The panel's actions sit above its reading text. A pad's step goes only to a control on screen,
and on a phone's height the reading alone is taller than the screen.

## CHECK AGAIN

Offered only where the question is whether the server answers at all (no reply, no welcome, a
lost connection, an unknown failure). It opens one connection to the selected game's own address
on a thread of its own, limited to four seconds, and closes it at once (`net_play::probe`). It
sends no hello, so the host gives it no seat; it reads the book of servers and never writes it,
so no certificate is recorded or forgotten; nothing else is contacted. CANCEL CHECK, closing the
panel, BACK, a changed selection and closing the page all drop its answer.

## COPY SUMMARY

Copies, on the press and at no other time, a summary built from this module's fixed words: the
build, the step, the elapsed time, the reason code, what is known, the advice and the check's
result. No address, name, password, proof, key or path can be in it, because nothing the attempt
was given is copied into it. Nothing is sent anywhere.

## What it never does

It scans no other address, changes no system setting, forgets no certificate and sends no report.
A changed certificate is refused as before; the advice is to compare fingerprints with the host,
and the existing `--net-forget-certificate` flow is the only way to accept a new one.

## Tests

- Unit: `net_diagnosis` (every reason, the plan's advice table, redaction), `net_shell` (RETRY,
  BACK, the check with a stand-in probe: once, cancelled, outlived by its selection, past its
  limit; the summary of a page holding a password), `net_notice` (the diagnosed window),
  `net_page` (the panel worked by pointer; the touch frame on three displays, with the pad's walk).
- Against a real host on the loopback (`net_play::tests`, ignored, archive-backed; they need
  `MERCS_PRJ`, a disposable settings directory and `MERCS_NET_IDENTITY`, one test at a time):
  a silent address checked and joined once its server starts, and a changed certificate; a wrong
  password corrected, a full server waited out, a full server offering a watcher's place; an offer
  ended during review, READY, a reconnect to the place the server kept, and a server gone during
  review. Every address a join goes to is asserted to be the loopback's.

Not covered by a test: the loss of a connection inside the match's own window (the page is
handed the notice the window makes), and a join failure between two machines.
