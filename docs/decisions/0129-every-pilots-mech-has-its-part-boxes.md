# ADR 0129: Every pilot's Mech has its chassis's part boxes, so a shot on another pilot lands where it struck

- Status: **Accepted**, 2026-11-03, the owner's answer of that day ("MP hit
  sections, if the cause is in the net path: Classic too"), built by the
  fleet's `net-hits` lane. Both presets: a net game's assembly, not a
  ruleset setting. No `RULE` version and no wire change (protocol 15
  still): single player seats one pilot and assembles as before; the wire
  already carried every section as the server damaged it.
- Related: [ADR 0120](0120-another-pilots-damage-on-the-client.md) (another
  pilot's damage on the client; its `net_play::take_throw_lists`, which this
  replaces), [ADR 0113](0113-many-pilots.md) (many pilots, the bots' seats),
  `docs/behavior/damage-resolution.md` (the struck part's own section).

## Context

The owner's flight of `fleet/main` (`df30113c`, 2026-11-03;
`Fly-Fleet.ps1 -Net -Map FRE2`: a server, three `mercs-bot`s and his
client, protocol 15), reading the damage off the target's doll on the
TARGET page:

> the section of an enemy mech that is registering damage when shot seems
> to not always be accurate ... bot mechs were dying far sooner than they
> should have ... the cockpit was taking damage at a disproportionate rate
> ... firing only at a bot mech's leg ... the damage seemed to be applying
> sometimes to one leg, sometimes to the other leg (unusual) and frequently
> also to the cockpit (not being struck at all).

**The cause.** The hit resolver (`MissionRuntime::resolve_impact`, its
`struck_section`) finds the section from the first part box a shot's line
meets in the struck Mech's own frame, the boxes being the chassis's tagged
parts that `mercs_session::assembly::configure` hands the runtime (each
section's throw list, and the torso pivot the boxes turn about). Where a
Mech has **no** box, the resolver falls back to its replay-safe spread:
`salt % 8 + 1`, a location code uniform over all eight (the head one in
eight, each leg one in eight, the torsos by a further roll), with the salt
the tick times 31 plus the shot's ordinal.

`configure` gave those boxes (and the scatter list, the torso pivot and the
two landing nodes) to **pilot 0 alone**, single player's one pilot. In a
net game every other pilot's Mech had none on the server. The owner joins
first (`Fly-Fleet.ps1` starts the bots 8 s after his client), so he is
pilot 0 and **every bot he shot at was a Mech with no part box**: each of
his hits on one took the spread. The head, the smallest store of armour
and structure, took one hit in eight wherever he aimed, so the bots died
early, by the head.

## What was measured (before)

`mercs-server`'s archive test `hit_sections` (FRE2 as `mercs-server --map
FRE2 --pilots 4` assembles it, four `cat00std`, stepped as the server steps
it): one Mech stands still, another stands 30 m from it (the first bearing
in its front and left arcs with a clear line) and fires one medium laser at
the drawn centre of the target's left leg's largest part (the placement's
own part box, which the client draws there). Per shot: the server's
damaged section, the section the drawn Mech has on the shot's line (the
resolver asked with the placement's boxes and pivot) and the sections the
snapshot then calls damaged (the two bits a section the doll reads). The
target is restored whole before every tick.

| Target | The server's boxes for it | 24 shots at the left leg: the server damaged | Drawn | The wire as the server |
| --- | --- | --- | --- | --- |
| Another pilot (pilot 1, a bot's seat) | 0 nodes, no pivot | HD 6, LT 6, LA 6, LL 6 | LL 24 | 24 of 24 |
| Pilot 0 | 24 nodes | LL 24 | LL 24 | 24 of 24 |
| An AI actor in a bot's seat | 24 nodes | LL 24 | LL 24 | 24 of 24 |

The second pair twists the target's torso 60 degrees (its pilot's pan,
or the AI's ramp) and aims at the drawn cockpit, placed through the twist
about the chassis's pivot as the client poses it:

| Target | 24 shots at the twisted cockpit: the server damaged | Drawn | The wire as the server |
| --- | --- | --- | --- |
| Another pilot (pilot 1) | LT 6, RT 6, RA 6, RL 6 | HD 24 | 24 of 24 |
| Pilot 0 | HD 24 | HD 24 | 24 of 24 |
| An AI actor (from its left; its left arm stands before the twisted cockpit) | LA 24 | LA 24 | 24 of 24 |

So **the wire and the doll were right** (they show what the server
damaged, section for section), **single player's resolver was right** (the
AI actor, and pilot 0), and **the network path's server was wrong**: it
resolved another pilot's hits with no geometry. The spread here cycles four
codes because the laser recycles on a fixed beat (the salt steps by the
same amount each shot); in a flight, with every weapon's beat and the
trigger's, it reaches all eight.

## Seen (after)

The same test at `49325594` (`the pilots' part boxes: [24, 24, 24, 24]
nodes, by pilot` on the console), now asserting what it measures:

| Target | Left leg: the server damaged | Drawn | Twisted cockpit: the server damaged | Drawn | The wire as the server |
| --- | --- | --- | --- | --- | --- |
| Another pilot (pilot 1) | **LL 24** | LL 24 | **HD 24** | HD 24 | 48 of 48 |
| Pilot 0 | LL 24 | LL 24 | HD 24 | HD 24 | 48 of 48 |
| An AI actor in a bot's seat | LL 24 | LL 24 | LA 24 | LA 24 | 48 of 48 |

**Single player, the control** (the same file's third test): bet1scn1
assembled as a single-player flight (`assembly::assemble`, one pilot, the
launch's `cat00std`), the player 30 m in front of its first AI Mech, 24
shots at its left leg: **LL 24**, drawn LL 24, the wire's bits LL 24. The
original's own rule is not the spread: single player hits the part struck,
and now a net game does too.

Not measured here: a moving target. The server resolves a shot where the
server has the target, and the client draws the others about 100 ms behind
it, so a walking Mech's hits can still fall a step off the drawn part; that
is lag compensation's (below), not this.

## Decision

1. **Every pilot's Mech takes its own chassis's part boxes, scatter list,
   torso pivot and landing nodes** in `assembly::configure`, as every AI
   actor's does: pilot `p`'s chassis is the player's for pilot 0 (as
   before) and the report's `pilot_chassis[p]` for the others (as the hit
   volumes already took it, `mercs_app::geometry`). The console says the
   pilots' box counts when there is more than one pilot (`the pilots' part
   boxes: [24, 24, 24, 24] nodes, by pilot`).
2. **The client's copy gets them from the same place**: its build runs the
   same `configure`, so `net_play::take_throw_lists` (ADR 0120, which copied
   the placements' throw lists into the other pilots after the build) is
   gone, with the start hook's census of which placements' pilots fly the
   placed chassis.
3. **Nothing on the wire changes**, nor the doll, the pane or the resolver.

## Consequences

- **Single player does not move**: one pilot, assembled as before. The
  fleet's check at `49325594`: the 11 standard replays matched every
  checkpoint, the soak's fingerprint `0x59a0704d2ca632d2` unchanged.
- On the server, another pilot's Mech now does what pilot 0's and an AI's
  always did: a hit lands on the part struck (and on the head only through
  the cockpit), a section's destruction throws its parts (a part that stops
  later shots, ADR 0120's last consequence), a twisted torso carries its
  boxes, and a fall tests its two body nodes against the ground.
- **A pilot in a slot other than 0 falls as pilot 0 does.** His Mech had
  no landing nodes on the server, nor in his own prediction (the
  `mercs_netclient::predict::Predictor` flies his slot of a copy assembled
  as the server's, so it lacked them alike); both now test his chassis's two
  body nodes against the ground, as single player's Mech does.
- Lag is untouched: the server resolves a shot against the target where
  the server has it, while the client draws others about 100 ms behind.
  A moving target's hits can still land off the drawn part by that much;
  that is the gaps doc's lag compensation (its group 5), its own work.
- `Fly-Fleet.ps1` needs nothing: the server, the bots and the client from
  one build carry the fix.
