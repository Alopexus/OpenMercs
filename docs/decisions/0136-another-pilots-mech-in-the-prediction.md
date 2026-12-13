# ADR 0136: Another pilot's Mech stands in the prediction's sandbox when near, so walking into one and being pushed by one are predicted

- Status: **Accepted**, 2026-11-03, the multiplayer gaps' group 4
  (design notes, item 5: "Mech against Mech
  is not predicted"), built by the fleet's `net-mech` lane under
  [ADR 0107](0107-multiplayer-is-planned.md). No `RULE` version: the
  prediction is the client's drawing of the server's truth, and nothing
  the server steps changes. **No wire change** (protocol 16 as the base
  left it): the snapshot's view already carries every other Mech's place,
  velocity, heading and drawn states. `mercs-sim` is untouched.
- Amended 2026-11-05 by round six's `net-meet` lane: the instrument's
  bots fly the server's time, so a loaded machine no longer stops them
  meeting (*The bots always meet*, below). Nothing the prediction, the
  server or the wire does changed.
- Related: [ADR 0112](0112-the-network-layer.md) (*Prediction and
  reconciliation*), [ADR 0117](0117-what-the-server-knows-of-him.md) (his
  damage, blows, jolts and dips told to the sandbox: group 2),
  [ADR 0114](0114-the-windowed-client-joins-a-match.md) (the windowed
  client and its puppets).

## Context

The client predicts his own Mech in a sandbox: the match as the client
assembled it, every AI actor taken out and **every other pilot's Mech
taken out of the collision table** (`Predictor::new`), stepped with the
simulation's own step and reconciled with the server's exact movement
state at each snapshot. What the server does that touches his Mech and
the sandbox cannot step:

- **Another Mech's collision.** The simulation's collision pass
  (`MissionRuntime`, the actor sweep `0x10034973`) runs every pilot's
  Mech as a mover, in the actor table's order; the first of two that
  finds the other inside its sphere is put back on the sphere's surface
  and its velocity *replaced* by a push along the normal. So walking into
  a standing Mech either stops the walker or shoves the other along,
  whichever the table asks first; either way the sandbox, holding no
  other Mech, walked on through it.
- **A knockdown.** The simulation's only fall is a leg lost while the
  other stands (`Fall::seeded` in the leg arm of the damage dispatcher);
  a collision knocks nobody down but through a lost leg.
- **A hit's shove.** There is none: a hit damages, heats and may impair
  the drive (a critical, a hobbled leg), and its jolt is the cockpit's
  (ADR 0117 tells it), but nothing in the simulation pushes a Mech for a
  hit.

## Measured first (the instrument)

`crates/mercs-server/tests/mech_contact.rs` (archive, release; the
`net-mech` lane's instrument kept as the record's test): a loopback host
on FRE2 with two seats (the Timber Wolf in slot 0, the Catapult in slot
1), each a bot predicting its own Mech, on a clear link and at a 100 ms
round trip (`latency=50ms` each way). The bots' new levers
(`BotConfig::seek`, `mercs-bot --seek`): walk into the nearest other
Mech drawn at full throttle and keep pushing. Three cases, 80 s, 80 s
and 24 s of the server's time (*The bots always meet*):

- **contact**: slot 0 walks into slot 1's standing Mech (the spawns are
  1,000 m apart; they meet about 61 s in) and pushes it along about
  125 m; slot 0's corrections are *walking into one*, slot 1's *being
  pushed by one*;
- **rammed**: the roles changed, slot 1 walking into slot 0 (the
  Catapult, slower: they meet about 73 s in);
- **hits**: slot 0 flies the standard run's flight and the host strikes
  him (`HostConfig::strikes`): his right torso's armour emptied 8 s in
  (a heavy hit), his right leg emptied at 12 s (hobbled, Enhanced's
  two-stage loss) and again at 16 s (lost: he falls).

Each correction is put to its cause by its window (the two Mechs within
a metre of touching, by the server's exact positions; a strike; a
repeated input). The drawn pose of each frame is set against the
server's exact position at the same tick: the error drawn, and the
drawn pose's jump from one frame to the next beyond the server's own
motion over those ticks (the snap as seen).

| case (control, before) | link | corrections (at once / eased) | largest drawn correction | largest error drawn | largest jump beyond the server's |
| --- | --- | --- | --- | --- | --- |
| walking into one (contact, slot 0) | clear | 26 (0 / 26) | 163.8 cm | 163.8 cm | 61.0 cm |
| | 100 ms | 28 (0 / 28) | 463.2 cm | 463.2 cm | 93.6 cm |
| pushed by one (contact, slot 1) | clear | 26 (0 / 26) | 78.2 cm | 78.2 cm | 29.5 cm |
| | 100 ms | 28 (0 / 28) | 215.2 cm | 215.2 cm | 47.9 cm |
| rammed, standing (rammed, slot 0) | clear | 5 (0 / 5) | 50.3 cm | 50.3 cm | 24.2 cm |
| | 100 ms | 5 (0 / 5) | 150.9 cm | 150.9 cm | 30.9 cm |
| ramming (rammed, slot 1) | clear | 5 (0 / 5) | 122.0 cm | 122.0 cm | 49.6 cm |
| | 100 ms | 5 (0 / 5) | 427.6 cm | 427.6 cm | 101.4 cm |
| heavy hit, hobble, knockdown (hits, slot 0) | clear | 3 (3 / 0) | 0.0 cm, body pitch 0.01 deg | 0.1 cm | 0.1 cm |
| | 100 ms | 3 (3 / 0) | 4.4 cm, body pitch 0.48 deg | 3.9 cm | 3.9 cm |

No heading moved in any case (a push replaces the velocity, never the
heading). The hits' three corrections are the heavy hit (its fields the
sections, weapons and criticals: no movement), the hobble (the drive's
impairment) and the fall, each one round trip late and drawn at once:
the fall starts from rest (it reaches 81.6 degrees over 327 ticks, from
an acceleration), so a round trip's worth of it is under half a degree
of the body's pitch at 100 ms.

## Decision

**Walking into another pilot's Mech and being pushed by one: closed.**
The other pilots' Mechs stand in the sandbox's collision table while they
are near his (`mercs_netclient::predict`):

- `Predictor::new` keeps each other pilot's actor index and wire id, and
  its Mech as the sandbox built it, before taking it out of the table as
  before.
- `Predictor::tell_others(tick, view)`: every snapshot's view, before its
  `reconcile`, tells each other pilot's place, velocity (the wire's,
  world units a second, taken a tick) and heading at the snapshot's tick.
  One the view does not hold, or holds destroyed or scattered, stands
  nowhere (the server's mover scatters a wreck and goes on). An older
  snapshot than one told already is not taken.
- `Predictor::tell_silent(f)`: the score board's presence; a pilot the
  server no longer hears (silent, gone, left early) stands nowhere, as
  the server's sweeps pass through a silent pilot's Mech (its
  multiplayer-slot bits). Found by the instrument: after the first bot
  left, the other walked into his standing Mech, which the server passed
  through and the sandbox, told only the view, stood.
- Each step of the sandbox (`stand_others`, at the head of every step,
  the replay's among them) stands each heard one whose place, carried on
  by its velocity from the snapshot's tick to the step's, is within
  `OTHERS_REACH` (10 m) of touching his Mech: its Mech put back as the
  sandbox built it, at that place, with that velocity and heading, and
  its actor index restored, so the collision pass asks it in the table's
  order, as the server's does. Every other is out of the table, as
  before. `PredictStats::others_stood` counts the steps with one stood.
- **Stood afresh every step**, not carried on by the sandbox's own step.
  Tried and measured (a temporary lever, gone): carried on from where the
  step before left it while touching, the sandbox's own pushes and its
  idle drive's slowing replaced the heard motion, and walking into one on
  a clear link drew 55.4 cm at most against 29.1 cm stood afresh.
- Both the windowed client (`net_play`, at the snapshot and at the score
  board) and the bots (`bot.rs`, the same; `BotConfig::tell_others`, on
  by default, off for the control) tell it.

The reach keeps the others out of everything else the sandbox does: his
shots in the sandbox strike only what stands in it, and that is a Mech
within 10 m of touching his.

**The knockdown and the heavy hit: measured too small to matter; nothing
built.** Each is one correction a round trip late, drawn at once: at
100 ms, 4.4 cm and half a degree of the body's pitch at most. Group 2's
telling of the damage (ADR 0117) already carries the leg lost and the
drive's impairment; the fall the server seeds is in the movement state
(`OwnMotion::fall`), and the sandbox steps it on from the correction.

`Correction::size_pitch_deg` (new): how far the body's pitch moved with a
correction, which the drawn pose's easing does not carry (a fall's tip).

## Seen working (2026-11-03)

**The instrument, control and told from one build** (`c8a05a5a`,
`BotConfig::tell_others` off and on; `<lane-scratch>\net-mech\run2.log`;
the table above is its first run, `run1.log`, whose control figures
differ by the moment each correction met: 124.7 against 163.8 cm walking
into one, clear). Corrections in contact only, before the first pilot
left; *largest drawn* is the largest correction as drawn, *jump* the
largest jump of the drawn pose between two frames beyond the server's
own motion:

| case | link | control: corrections, largest drawn, jump | told: corrections, largest drawn, jump |
| --- | --- | --- | --- |
| walking into one (contact, slot 0) | clear | 26, 124.7 cm, 62.4 cm | 25 (12 at once), 24.4 cm, 11.9 cm |
| | 100 ms | 25, 494.8 cm, 109.3 cm | 26, 72.2 cm, 17.9 cm |
| pushed by one (contact, slot 1) | clear | 26, 59.3 cm, 30.1 cm | 30 (5 at once), 27.6 cm, 17.1 cm |
| | 100 ms | 25, 230.7 cm, 55.7 cm | 31, 87.6 cm, 21.5 cm |
| ramming one (rammed, slot 1) | clear | 5, 130.4 cm, 49.6 cm | 4 (3 at once), 13.1 cm, 14.0 cm |
| | 100 ms | 5, 379.4 cm, 88.8 cm | 4, 14.7 cm, 14.5 cm |
| rammed, standing (rammed, slot 0) | clear | 5, 44.4 cm, 18.7 cm | 6, 38.4 cm, 15.2 cm |
| | 100 ms | 5, 150.9 cm, 30.8 cm | 5, 125.2 cm, 27.9 cm |
| heavy hit, hobble, knockdown | clear | 3 at once, 0.1 cm, body 0.02 deg | 3 at once, 0.1 cm, body 0.03 deg |
| | 100 ms | 3 at once, 3.4 cm, body 0.37 deg | 3 at once, 3.9 cm, body 0.40 deg |

The test asserts what it measured: the two met; told, the walker's
largest correction drawn is under half the control's on each link; the
strikes' corrections are under 15 cm and 1.5 degrees of the body's
pitch (a third sample, the server suite's run: at 100 ms the hobble drew
8.7 cm, eased, and the fall 0.73 degrees).

**The windowed client** (`<lane-scratch>
et-mech\client-case.sh
walk`, FRE2, clear loopback: the client walks into a standing bot with
`--net-seek --net-stand-off 0`, half throttle inside 300 m, meets it 90 s
in and pushes for 21 s; the debug client with its stack raised, the
server and the bot each from the client's own build; summed by
`client_sum.py`): before (`933890c0`'s tree, the radar lane's `bin4`),
41 corrections, 29 of them drawn over 5 cm, the largest drawn 40.7 cm;
after (this build), 60 corrections, 13 over 5 cm, the largest 10.6 cm.

**What is left, and why.** The other Mech is told by its public state:
its place to a centimetre, and the velocity of its last step's
displacement, not its drive's. A Mech walking into a standing one and
stopped is stepped in the sandbox nearly as on the server (ramming:
13-15 cm, most drawn at once). A Mech the server shoves along, or one
that rams and is pushed back, moves by the server's push, which the
sandbox does not have: it carries the other on by the wire's velocity
from the snapshot's tick, so over a 100 ms lead the walker who shoves
another draws up to 72 cm, and **the one rammed while standing is
little better than before** (125 against 151 cm at 100 ms): the rammer,
carried on through him at its heard speed, pushes him harder in the
sandbox than the server's rammer, stopped at the first touch, does. To
close it, the server would send another Mech's drive (its movement
state, as it sends his own), which is a wire change and its bytes for
every pilot near another; not done.

## The bots always meet (2026-11-05)

Round five's final run failed the instrument once, at `rammed` on the
100 ms link: the two never met (`<lane-scratch>\checks\r5final2\server.log`;
it passed alone twice after). **The cause is the run's clock, not the
bots' paths.** The spawns are 1,000 m apart, and in `rammed` the
Catapult comes within a metre of touching at tick 13,315 (73.2 s) in
every run, with the first pilot leaving at about tick 14,575: 7 s to
spare. The bots counted their 80 s on their own clocks, and a host more
than `host::MAX_BEHIND` (250 ms) behind its schedule drops the time
rather than catch up. In that run the first pilot left at tick 12,047,
not about 14,600: the host had dropped some 14 s of the 80, and the
Catapult stopped 104 m short after walking 896 m. Reproduced on this
build by suspending the test's process for 700 ms in every 3 s
(`<lane-scratch>\net-meet\stall.ps1`; `repro-stalled.log` there):
14,615 ms dropped, 12,074 ticks stepped, the Catapult 115.6 m short
after 884 m, and the same failure. The steering is not it: the walker's
only inputs at no throttle were its first 20 ticks, before anything was
drawn, and quiet runs walk the same 1,053 to 1,060 m every time.

**Built: the bots fly the server's time.** `BotConfig::make_up_drops` (a
test's lever, off by default; `mercs-server`'s bot only): each tick the
host dropped since the bot's first snapshot (`Snapshot::dropped` counts
them) moves the flight's end on by a tick, up to `seconds` more, so the
server steps the whole flight. The instrument sets it for every case. A
host that drops nothing changes nothing: the flight ends at `seconds` on
the bot's clock, as before, so a quiet machine's figures are the same
measurement as the tables above. Under the same stalls
(`fixed-stalled.log`): 18.0 and 18.7 s dropped, both bots flew 98 s,
the first pilot left at ticks 14,581 and 14,632, the Catapult walked
1,054 and 1,060 m, and the two were within a metre of touching on 242
ticks, as in every quiet run. The instrument also prints, per case, the
host's ticks, late steps and time dropped, each bot's time flown, the
first tick within a metre of touching, and how many of the host's drops
fell while the two touched.

**Three runs of the instrument at `58990839`** (release; `fixed-run1.log`
to `fixed-run3.log` in `<lane-scratch>\net-meet\`; 751 s each; the
second and third beside other sessions' release builds and the server
suite, up to 1,853 steps late in a case, nothing dropped): every case
met at the same ticks (contact at 10,841, rammed at 13,315), the first
pilot left at ticks 14,572 to 14,625, and the figures fall within the
spread of the net-mech lane's own two runs. The largest correction drawn
in contact, control against told, against the table above (`run2.log`):

| case | link | `run2.log` | run 1 | run 2 | run 3 |
| --- | --- | --- | --- | --- | --- |
| walking into one (contact, slot 0) | clear | 124.7 / 24.4 cm | 163.8 / 25.9 | 183.0 / 26.6 | 183.0 / 21.1 |
| | 100 ms | 494.8 / 72.2 | 479.1 / 81.1 | 479.1 / 81.7 | 510.4 / 86.6 |
| pushed by one (contact, slot 1) | clear | 59.3 / 27.6 | 87.5 / 33.8 | 68.8 / 31.4 | 87.5 / 33.8 |
| | 100 ms | 230.7 / 87.6 | 230.7 / 92.9 | 238.3 / 92.3 | 223.0 / 90.5 |
| ramming one (rammed, slot 1) | clear | 130.4 / 13.1 | 101.4 / 0.3 | 101.4 / 0.3 | 115.9 / 0.3 |
| | 100 ms | 379.4 / 14.7 | 394.9 / 14.7 | 427.6 / 10.7 | 394.9 / 14.8 |
| rammed, standing (rammed, slot 0) | clear | 44.4 / 38.4 | 56.1 / 37.3 | 50.3 / 28.7 | 47.5 / 37.3 |
| | 100 ms | 150.9 / 125.2 | 146.1 / 136.6 | 144.7 / 125.2 | 146.1 / 153.7 |
| hits, slot 0 | 100 ms | 3.4 / 3.9 | 4.9 / 4.9 | 4.4 / 3.5 | 9.4 / 3.9 |

Ramming one, told, on the clear link draws 0.3 cm (4 corrections, all
at once) in all three, as in the lane's `run1.log`; 13.1 cm was its
second run. The hits' 9.4 cm in run 3 is the hobble eased, as in the
server suite's sample above (8.7 cm).

**What a loaded machine still does.** A stall while the two touch makes
corrections of its own, and they count as contact: under the injected
stalls the ramming Catapult at 100 ms drew 1,123.5 cm against 379 to
428 cm on a quiet machine. The two still meet, but that case's figures
measure the machine as much as the prediction, and the drops line says
so. The whole instrument under the same stalls
(`fixed-stalled-full.log`): contact and rammed met (7 and 2 of the
host's drops while the two touched; walking into one drew 738.5 cm),
and then `hits` on the clear link failed its own bound. The fall's
correction replayed 96 ticks (3 or 4 in a quiet run) and drew 41.5 cm
and 7.63 degrees of the body's pitch against the bound of 15 cm and
1.5 degrees: the fall was drawn half a second late because of the
stall. A loaded machine can still fail the instrument's size bounds,
not its meeting. Putting corrections whose replay spans one of the
host's drops under a cause of their own would keep the stalls out of
the measured figures. That changes the instrument's attribution, so it
is left for a decision; nothing here changes it.

## Not taken

- **The AI's Mechs** (a campaign scene's): the sandbox holds no AI actor
  (`Predictor::new` clears them), and an AI Mech walked into is still
  stepped through and snapped back. Standing them in would need the AI's
  slots in the sandbox's table as the server orders them; the instrument
  covers pilots alone (FRE2 holds no AI).
- **Another Mech's exact movement state on the wire**, above.
- **A hit's shove**: there is none in the simulation to predict.
