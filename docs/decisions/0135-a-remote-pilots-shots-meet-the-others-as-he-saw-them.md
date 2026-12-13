# ADR 0135: A remote pilot's direct-fire shots meet the others as his client drew them (lag compensation)

- Status: **Accepted**, 2026-11-03, built by the fleet's `net-lag` lane
  (round three). The owner's answer: lag compensation "on in both presets"
  (project notes, *Questions for the owner*,
  5), and "Classic too" again on 2026-11-03. A net game's server, not a
  ruleset's rule: no `RULE` version. **Protocol 16** on its branch: the
  input packet says how far behind his input the pilot saw the others;
  merged after ADRs 0132 and 0133 as **protocol 18** (the round's
  candidate; `PROTOCOL_VERSION`'s doc comment keeps the steps).
- Related: [ADR 0129](0129-every-pilots-mech-has-its-part-boxes.md) (every
  pilot's part boxes on the server; its `hit_sections` test, whose measure
  this extends to a moving target), [ADR 0112](0112-the-network-layer.md)
  (the server, the input clock), [ADR 0114](0114-the-windowed-client-joins-a-match.md)
  (the client's own shots stopped on the others as drawn),
  project notes
  item 4 and group 5.

## Context

A client draws every other actor behind the snapshots (its interpolator's
delay, at least 100 ms) while its own input leads the server by half a
round trip and a little more (`ServerClock::lead`). Its own shots fly from
its predicted Mech and are stopped where they enter another actor **as
drawn** (`net_shots::OwnShots`). The server swept them through the actors
**as they stand**, so a shot aimed at a walking Mech's leg as he saw it
passed where the Mech had stood that long ago: behind it, or through
another part. ADR 0129 fixed the standing case (24 of 24 at a standing
pilot's leg) and left the moving one.

**In this simulation every weapon flies.** Lasers are bolts of 280 units a
tick, the machine guns and autocannon 220 to 300, the PPC 88, the Gauss
rifle 150, the flamer's fire 20, the missiles 70 to 100 (the recovered
weapon records, `weapon_catalog`). None is a hitscan beam. So the rewind is
not one test at the trigger: it is every step of a shot's flight, against
the actors as the shooter drew them for that step.

## What was measured (before)

`mercs-server`'s archive test `lag_hits` (`tests/lag_hits.rs`): FRE2 as
`mercs-server --map FRE2 --pilots 4` assembles it, stepped as the server
steps it, with the shooter's client modelled from the client's own parts in
simulated time on a link of a fixed one-way delay: its `ServerClock` (the
lead, from the round trip and the snapshots), its `Interpolator` (the
others drawn behind 30 snapshots a second), a frame every 1/60 s stamping
the ticks its input clock reached and, for each, sampling the others at
that step's moment as `net_play` does. The shooter (pilot 0, a `cat00std`)
stands 40 m off the target's path and fires his torso medium laser (weapon
type 1, 280 units a tick, held) at the **drawn** target's left leg, led by
its drawn velocity over the shot's flight. The target (pilot 1, a
`cat00std`) walks at full throttle across the line of fire (the shooter
moved up beside it every 3 s), or walks a circle at full throttle and full
turn. 40 s each, 48 shots. Per shot: the section of the Mech **as his
client drew it** that his drawn shot entered first (each step's move of
the shot against the target as drawn for that step, its volume at the
drawn place and heading, then the hit resolver at that pose), against the
section the server damaged, or a miss. The three torsos count as one: a
line that meets the body takes its torso by the resolver's salted roll,
in single player too.

The "before" is the rewind off on the same build (the server's shot views
empty, which is the plain projectile update exactly). Round trips 0, 50,
100 and 200 ms; the view lag is the client's own (input tick less render
tick), mean over the run:

| Target | Round trip | View lag | Shots that struck the drawn Mech | Server damaged the drawn section | Another section | Missed |
| --- | --- | --- | --- | --- | --- | --- |
| Crossing | 0 ms | 21.4 ticks (118 ms) | 25 | **8** | 1 | 16 |
| Crossing | 50 ms | 30.4 (167 ms) | 25 | **4** | 1 | 20 |
| Crossing | 100 ms | 39.6 (217 ms) | 25 | **3** | 1 | 21 |
| Crossing | 200 ms | 57.7 (317 ms) | 24 | **1** | 1 | 22 |
| Circling | 0 ms | 21.4 (118 ms) | 40 | **25** | 9 | 6 |
| Circling | 50 ms | 30.4 (167 ms) | 38 | **18** | 12 | 8 |
| Circling | 100 ms | 39.6 (217 ms) | 39 | **17** | 12 | 10 |
| Circling | 200 ms | 57.7 (317 ms) | 36 | **10** | 13 | 13 |

**Even on a loopback the shooter sees the others 118 ms behind**: the
interpolator's 100 ms and the lead's send interval and buffer. A Mech at
full throttle (8.24 units a tick, 15 m/s) is 1.8 m on by then, so two shots
in three that struck the crossing Mech as he drew it missed it on the
server, and the rest of what he hit was the leg behind the one he aimed at.

## Decision

1. **The server keeps the actors as shots met them** for the cap and a
   tick more (`mercs_server::rewind::ShotHistory`), recorded after each step
   from `MissionRuntime::hit_poses`: per placed actor, the box the
   projectile update sweeps and the pose the resolver places its part boxes
   by (feet, heading, armour facing heading, body pitch, torso twist about
   the chassis's pivot). The part boxes are the chassis's and do not move;
   lost nodes are the present's.
2. **The input packet says the pilot's view lag** (`InputPacket::view_lag`,
   protocol 16): its newest tick less the render tick the client drew the
   others at for the step of that input, in whole ticks (the client at that
   step's moment, as its frame samples them; the bot at its frame).
   `InputQueue` keeps it with each input (the first packet that brought
   it), a repeated tick the last one's.
3. **Before each step, each remote pilot's view**: the actors but himself
   as they stood his lag before the step's tick, within the cap
   (`MissionRuntime::shot_views`), written by the host and cleared after.
   **The cap is 200 ms** (36 ticks; the plan's suggested window),
   `HostConfig::rewind_cap`, `mercs-server --rewind-ms` (0: off). A match
   younger than the lag takes its oldest tick.
4. **The simulation takes the poses as data** and keeps no history:
   `ProjectilePool::update_seen` sweeps a shot of a rewound kind from a
   source with a view through that view's boxes in place of the listed
   actors' present ones (everything else where it is), and lists those
   impacts (`PoolUpdate::rewound`); the impact loop resolves each one at
   the pose it was met at (`resolve_at_pose`). **The impact is then carried
   onto the actor as it stands**, by the legs' frame, so its effect, the
   impact event every client draws at its tick, and
   `MissionRuntime::step_impacts` have it on the part it struck.
5. **What is rewound** (`projectiles::REWOUND_TYPES`): the direct-fire
   rounds that fly straight at what their pilot aimed at: the lasers (types
   0 to 2), the machine guns and autocannon (5), the PPC (6) and the Gauss
   rifle (7), and only a shot with no seeker target. **Not rewound**: the
   missiles (3, 4, 9, 10, 12), which steer at the server's own present
   target or scatter from the launcher, as the plan says; and the flamer's
   fire (8), the slowest round (20 units a tick, three seconds to its
   reach), a stream a target can walk out of. A shot in flight is swept at
   each step against that step's tick less its shooter's lag, as his drawn
   copy of it flies past the others as he draws them, so a slow bolt is
   judged as he saw it all the way; the PPC is rewound for that reason.
6. **Single player does not move.** Nothing sets `shot_views` outside the
   server; with it empty the update is the plain one (`update_aimed` calls
   `update_seen` with no views) and the resolver reads the present.
   `lane-sp-check` at `85593e94`: the 11 standard replays matched every
   checkpoint (11 of 11), and the soak's fingerprint is unchanged
   (`0x59a0704d2ca632d2`). AI actors' shots are the server's own and meet
   the present.

## Seen (after)

The same test, the rewind on, at `103d6e82`, now asserting (within the cap,
at least 95 in 100 of the shots that struck the drawn Mech damaged the
drawn section; never worse than off):

| Target | Round trip | View lag | Rewound by | Shots that struck the drawn Mech | Server damaged the drawn section | Another section | Missed |
| --- | --- | --- | --- | --- | --- | --- | --- |
| Crossing | 0 ms | 21.4 ticks | the lag | 26 | **26** | 0 | 0 |
| Crossing | 50 ms | 30.4 | the lag | 27 | **27** | 0 | 0 |
| Crossing | 100 ms | 39.6 | 36 (the cap) | 26 | **22** | 0 | 4 |
| Crossing | 200 ms | 57.7 | 36 (the cap) | 24 | **5** | 1 | 18 |
| Circling | 0 ms | 21.4 | the lag | 48 | **48** | 0 | 0 |
| Circling | 50 ms | 30.4 | the lag | 48 | **48** | 0 | 0 |
| Circling | 100 ms | 39.6 | 36 (the cap) | 46 | **46** | 0 | 0 |
| Circling | 200 ms | 57.7 | 36 (the cap) | 44 | **30** | 7 | 7 |

Within the cap every shot that struck the Mech as he drew it damaged the
section he drew on its line. Past it, the shot meets the target as it stood
36 ticks back while he saw it more: at a 100 ms round trip 3.6 ticks short
(30 cm at full throttle), at 200 ms 22 ticks short (1.8 m), which is the
loss the crossing case shows. One shot within the cap that missed the
drawn Mech by a hair struck it on the server (the crossing, on the
loopback): the drawn pose is interpolated between snapshots six ticks apart
where the history is each tick's, and the lag is rounded to a tick.

Run m5, on the tree `c887f96e` commits, gave both measures' numbers again,
shot for shot.

**Through a real loopback** (`lag_hits`' third test, run m7, the test as
`cb78062e` has it): the host on bet1scn1 and a bot flying the standard
run's Catapult through a link of 50 ms each way, 60 s, the cap at 200 ms
and then at nothing. The bot said a view lag of 43.4 ticks (each second's
last, from its sixth second); the server took 43.4 over 9,971 ticks and
built his view 36.0 ticks back (the cap). With the cap at nothing: said
43.6, taken 43.7, rewound by 0, none met as seen. **No shot was met as
seen in either run, because none could be**: the standard flight's
scripted fire (31 to 56 s) put 36 shots out, and its only hits on an
actor were 2 LRMs, which are not rewound; the medium lasers' 4 impacts
struck nothing. So this run shows the lag and the view reaching the host,
and that every direct-fire hit of his on an actor (0 here) was met as
seen. It does not show a rewound hit through the host itself. The two
measures above show that, stepping the session as the host steps it. A
bot that aims at what it draws would close the gap.

The view lag costs the input packet one byte (its presence bit and a
one-byte var for a lag under 128 ticks): a keyboard packet of one frame is
13 bytes, 780 B/s at 60 Hz.

**The cap counts the whole view lag**, of which the client's own
interpolation is 100 ms and the lead's send interval and buffer another
25: a 200 ms cap covers a round trip up to about 75 ms in full. Whether it
should be larger is a question for the owner (questions file, net-lag).

## Not done here

- The rewind does not move a Mech for a collision, a splash or a missile;
  only the swept boxes and the resolver's pose of a rewound shot.
- A part lost within the lag (a leg blown off 100 ms ago) is gone from the
  rewound Mech too: the lost nodes are the present's.
- The torso twist is not carried with the impact onto the present Mech
  (only the legs' frame), so an effect on a torso part of a Mech twisting
  fast may sit a little off it.
- No test lands a rewound hit through the running host: the bot flies a
  scripted flight that aims at nothing, and its lasers strike no actor. A
  bot that aims at the others as it draws them would test it end to end;
  until then the evidence is the two measures, plus a flight.
