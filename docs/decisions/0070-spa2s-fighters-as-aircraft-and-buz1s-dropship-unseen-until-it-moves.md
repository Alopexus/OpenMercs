# ADR 0070: spa2's fighters manoeuvre as aircraft at the station, and buz1's DropShip is unseen until it moves

- Status: **Built**, 2026-10-20, wave 5's G11; unflown. The number is a
  placeholder until integration, as is `RULE` version 49 (R10 may take 47
  and D8 48 beside it; in G11's branch 49 follows G10's 46 directly).
  **Both presets**: Q10 is a bug (the owner's "yes", as stage 7's spa2
  calls), and of the DropShip, "Yes, classic too."
- Builds on [ADR 0065](0065-spa2s-drop-finished-and-the-ai-on-its-map-s-gravity.md)
  (G9: the fighters on their map's gravity, which brought them to the
  station, and the cages unseen) and
  [ADR 0060](0060-spa2s-cages-carrier-and-jumpship.md) (G8).
- Amended by [ADR 0078](0078-mcc1-ends-without-the-meeting-an-ammunition-explosion-credited-three-dropships-unseen.md)
  section 3 (G12, the owner's Q25 of stage 9): big1's, mcc4's and mcc7's
  DropShips join buz1's in `held_craft::HELD`, both presets.

## Context

His Q10 of stage 8 (G9's find): "once at the station, those two fighters
circle its engines in their unstick manoeuvre for about a minute, then die
'credited to another actor', and the mission ends in success with you idle.
Read and fix in the next stage?" His answer: "yes." And his note after the
same flights: "The dropship that lands at the end of the mission on
buz1scn1 is visible the whole time up high, lets have it be invisible until
it starts moving."

## 1. spa2's fighters at the station (a recovery, both presets)

**Measured** (the archive test `spa2_fighters`, `spa2scn1` with the player
standing at his spawn, every rule at its flight's value; the owner's flight
brought to version 43 by G9 shows the same). `SPA2ENS4`'s two fighters
(`shilonea` and `stingrab` on `ARO02STD`, raw class 2) are released at
21,902 by their group's record 2 and sent by its record 1 at `spa2are1`:
their target is a **static object**, `SPA2ARE1` #16 on the station's deck
(y 200,025), and then #19. They fly 13,000 units over it. In attack they
took **manoeuvre 0** (at 34,006 and 34,560), which no aircraft table lists;
arm 0's request for the unstick inside 4,500 units sent them into
**manoeuvre 10** at 35,394 and 35,948, and every time the unstick ended, 0
again and 10 again: circling their target. Circling it they ran into each
other on almost every pass, 3,000 units apart (the pair test's radii), 0.3
to 0.7 a contact, each blow credited to the other (the collision's attacker
is the other actor, `obj[0]+4`, both builds; `docs/behavior/collision-damage.md`).
Fighter 1 died at 44,500, credited to fighter 0; fighter 0 at 44,796,
credited to fighter 1, its wreck the last thing it hit: the runlog's
"credited to another actor". That death completed group 0's record 7
(`spa2ens4` destroyed), whose control record 10 (kind `0x100000`) sets
record 1, "Defend Command Center", succeeded: the authors' success, reached
without the player. The station's own collision played no part (no world
contact in the trace); the class 2 swept frame (V10's note, G9's first
suspect) was not it either. The client shows the same with no window: the
owner's stage 7 flight (1792409506, where he stands idle from about 120 s)
brought to version 49 under the rule before replays the fighters in
manoeuvres 0 and 10 and their deaths at 46,131 and 46,133 "credited to
another actor", the command centre defended at 46,133.

**The stage 7 rules do the same at the station**: under the compiled
gravity (`ActorGravity::Standard`) the fighters reach it at 63,472 instead
and die the same way at 79,793 and 80,082, the mission won with the player
idle (the same test's harness). The owner never saw it in stage 7 because
he met them on the way.

**Read in both builds.** The selector (16-bit `0x10062AA8`, 8-bit
`0x10049160`) takes a request first, for every class (`+0x1C8`, 16-bit
`0x10062AE4`, 8-bit `0x10049182`). Then **one test of the raw class against
`1` gates two blocks** (16-bit `0x10062B46`, `cmp dword ptr [ecx], 1; jne
0x10062C12`; 8-bit `0x10049193`, `jne 0x100491F3`): the forced unstick
(`0x10065453`, 8-bit `0x1004AF90`) and the jump gate behind it, whose first
answer is manoeuvre 0 for a saved enemy that is not an actor (`+0x17A &
0x200`, 16-bit `0x10062B6A`-`0x10062B86`, 8-bit `0x100491A9` to
`0x1004935A`). Anything not a Mech goes to the table draw (16-bit
`0x10062C12`, 8-bit `0x100491F3`): an aircraft draws `2, 3`, then `7, 13`
(`manoeuvre::table_for`). Arm 0's request (16-bit `0x100636F0`, 8-bit
`0x10049A13`, inside `min(+0x1FE, 4500)`) is reached only through arm 0.
**This project had the class test on the forced unstick alone**
(`MissionRuntime::unstick_forced`) and asked the jump gate of every class,
so an aircraft attacking a static took manoeuvre 0. The unstick's own entry
and exit are the original's (its deadlines `0x5A8` and `0x2D4`; the request
taken outright); the objective's count is the authored chain above.

**Decision: the jump gate is asked of a Mech alone**
(`mercs_sim::manoeuvre_gate::ManoeuvreGate::Mechs`, both presets), as both
builds test it. After (the same test): the fighters run 3, 7 and 13 (one) and
2, 7 and 13 (the other), strike `SPA2ARE1` #16 and #19 from their patrol
and destroy their group's target at 52,830, and are alive at 60,000; the
command centre is defended only when they die. They brush each other a few
times (six contacts each, 1.9 points). In the client, his stage 7 flight
brought to 49 runs them in 2, 3, 7 and 13, they destroy their target at
50,019 and live. They attack the station, as the
mission authors (their record 1 names `spa2are1`); they are the player's to
kill, and a fighter he kills is his (D7's rules, untouched). What else it
reaches: **any non-Mech AI actor attacking a target that is not an actor**
now draws from its own table instead of manoeuvre 0; for an actor target
the gate answered nothing for a non-Mech already (no jump jets), so nothing
else moves.

## 2. buz1's DropShip unseen until it moves (drawing only, both presets)

`buz1scn1`'s DropShip is `BUZ1ARE8` #1, moved by the one-shot `dropship1`:
it holds at point 0, 801 m over the mesa, for 32,760 ticks (181 s), then
comes down in 5,460 to land (`path_task_holds`, `buz1_dropship`; since 2026-12-08
buz1's is a row of `the_held_dropships_hold_until_their_tasks_move_them` in `held_dropships`). Both
builds draw a held object where its task holds it: the tick writes the
node's position, angles and subtree every tick (16-bit `0x1000EE7F` into
`0x1005A79B`, `0x1005AACC`, `0x1005AF3D`; 8-bit `0x10009FC0` into
`0x10043610`, `0x100438A0`, `0x10043BD0`) and nothing hides it.

**Decision: the craft `mercs_app::held_craft::HELD` names, buz1's alone, is
not drawn until its pose first leaves point 0** (tick 32,762): its faces,
original and remade (they ride the same run), and the target view's
picture. **What changes and what does not**: drawn, yes; targetable, no
change, because its static contact carries no flag the player's target keys
take, held or moving (`buz1_dropship`: none of 40,000 ticks); on the radar,
no change (the radar's static pass, `0x10050041`, draws one whose flags
carry `0x1400`, and its flags are 0); colliding, no change (800 m
up, nothing reaches it, and its colliders keep the task's carry). Nothing of
the simulation reads it, so no rule and no recording changes.
`MERCS_HELD_CRAFT=drawn` draws it from the start (the control). The census
lists 18 other holds (`bwd-path-tasks.md`, *An object held before it
moves*); big1's DropShip 500 m up for 171 s and mcc4's and mcc7's 63 m up
for 402 s are put to the owner; the rest stand on the ground or are spa2's
cages, already unseen.

## Plumbing

One `RULE` version, 49 (a placeholder), **one byte**: `Rules::manoeuvre_gate`
(`ManoeuvreGate::{Every, Mechs}`), **Mechs in both columns**, so no preset
differs by it and a career saved before keeps its preset. A recording made
before version 49 decodes Every and replays as flown. The lever
`MERCS_MANOEUVRE_GATE=every` (against the column a flight is Custom). The
places version 49 touches: `mercs-campaign` `ruleset.rs` (the enum, the
field, both columns, a test) and `save.rs` (`RULESET_VERSION` and its doc,
`write_ruleset`'s byte, `decode_ruleset`'s `version < 49`,
`read_ruleset_as_stored`'s default, read and both `Rules` builds, the
import, the legacy pop's pop, `appended_since`'s `47 | 48 => 0` and `49 =>
1`, W11's footing `after` (`49.. => 15`), the 21 rest-as-recorded restores
and the two as-flown closures, G9's and G10's tests (their recordings decode
Every; G10's no-value offset), `FIXTURE_FINGERPRINT` `0x0154_00a3_3c07_45f6`,
the version's own test); `mercs-shell` `ruleset.rs` (`Overrides`); the
client's `campaign.rs` (`FlightRules`, the lever, `flight_rules_over`, the
twenty strip counts +1, a test), `preset_restart.rs`, `standard_run.rs` (two
literals) and `main.rs` (the runtime's field and its load-log line);
`mercs-sim` `mission_runtime.rs` (the field and the selection's gate).
Section 2 is drawing only: `mercs_app::held_craft`, the client's
`held_craft`, `main.rs`'s world and target-view draws.

## Consequences

- spa2's fighters fight as aircraft at the station and live until killed;
  the mission is won when they die, as authored, and not by their ramming
  each other. Both presets.
- buz1's DropShip appears as it starts down, 181 s in. Both presets.
- The soak's fingerprint does not move (`0xd6e4b94567691382`: no non-Mech
  on lut4 attacks a target that is not an actor), the eleven standard-run
  recordings and the owner's three stage 8 spa2 flights replay as recorded,
  and `mission_fight` holds. Brought to version 49, two of his three spa2
  flights still match every checkpoint (he killed both fighters before they
  reached the station); the third drifts at 191 s, past their arrival.

## Verification

`mercs_sim::manoeuvre_gate`'s test; `mercs_campaign`'s version test and
both presets' column test; the client's lever test; the archive tests
`spa2_fighters` (both rules: the manoeuvres, the deaths and their credit,
the command centre), `buz1_dropship` (the hold, the static's flags, the
target keys; since 2026-12-08 a row of `the_held_dropships_hold_until_their_tasks_move_them`) and the census `path_task_holds`; frame sequences of both on
the share.
