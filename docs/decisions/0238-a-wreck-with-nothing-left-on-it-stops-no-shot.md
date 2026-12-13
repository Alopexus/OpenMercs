# ADR 0238: A wreck with nothing left on it stops no shot (both presets)

- Status: **Accepted**, 2026-12-07, **built, unflown**; `RULE` version 117 (one
  byte after 116's). **A departure in both presets**, above the recovery: no
  `classic_*` function is touched; the target list is filtered in the
  runtime.
- The owner (his checklist of 2026-12-06, `rec1scn1`): "I did notice on this
  run that it seems the hitbox of a destroyed mech can still be present and
  block shots aimed at a mech behind the position of the destroyed mech,
  despite it being long gone. We might need to check and fix this as a
  separate task." Of the presets: "Yes, classic too for the destroyed mech's
  hit volume."

## Context

The diagnosis (lane d-wreck, `<lane-notes>\wr4-d-wreck.md`; his flight
`fleet-e-rec1scn1-20261206-150451` replayed with all 193 checkpoints matched),
checked in the code:

- Every shot, beam, the reticle's ray and its convergence (`aim_ray`,
  `aim_reach`), the AI's line test (`line_to_target_is_clear`), the net's hit
  views (`hit_pose_at`, `hit_poses`) and the HUD's incoming-missile sphere
  (`pilot_target`) meet a placed actor through one function,
  `MissionRuntime::actor_target`, which `world_targets_along` builds the list
  from. It gave `None` only for a **scattered** wreck; every other actor,
  dead or alive, was the box of `actor_volumes[index]`: the intact
  first-detail chassis bounds (`mercs_app::geometry`), pitched with the body.
- `scatter_wreck` is reached only when another actor runs into the wreck, or a
  wreck in the air meets something or lands hard. A Mech's sections throw
  their nodes as they go (`throw_section`, `thrown_nodes`), and the client
  hides a part once its section is gone (`hidden_of`), so a wreck stripped
  of every node is drawn as nothing while its whole box stays a target.
- In his flight nine AI Mechs died and none was scattered; 87 of his impacts
  landed on dead Mechs, 70 on a wreck with no node left. His case: the
  whitwort (actor 3, handle 515) died at tick 24530, was stripped at 25920,
  and took 63 shots at ages 3,705 to 6,189 ticks (20 to 34 s), stopped on its
  box's near face, with the live Commando 1,590 to 1,660 units behind it on
  the shots' line.
- By the project's documents (`ActorVolume`'s comment, `effect-records.md`)
  the original resolves a hit from the model node struck, and a thrown node is
  not there to be struck: so the whole box on a stripped wreck is this
  project's. Not read in the original's code.

## Decision

`Rules::stripped_wreck` (`StrippedWreck::{WholeBox, NoTarget}`), **NoTarget
in both columns**; `mercs_sim::stripped_wreck` (`wholly_thrown`),
`MissionRuntime::stripped_wreck` (default `WholeBox`, so harnesses and the soak
are unchanged) and `MissionRuntime::actor_stripped`.

**What it does.** Under `NoTarget` a **destroyed** actor whose **scatter list
is not empty and wholly thrown** (every node of `scatter_throws` in
`thrown_nodes`; a pilot's own lists for a pilot) is no target:
`actor_target` gives `None` for it, as for a scattered wreck. So:

- shots and beams pass it; the aim ray and the convergence do not land on it;
- the AI's line test is not blocked by it;
- the net's hit views (`hit_poses`) drop it, and the net client's prediction
  (`net_shots::others_volumes`) drops it too;
- `pilot_target` gives `None` for a pilot's stripped wreck.

**What does not move**: the movers' sweep and the AI's avoidance build their
own box (`ActorObstacles::actor_target`), so a stripped wreck still blocks a
Mech that walks into it and comes apart (`scatter_wreck`) as before; the splash
reaches it by its position; a live actor is never passed; a wreck with a node
still on it keeps its **whole** box; an actor the client gave no scatter list
(the soak) keeps its box.

**The moment, against the picture.** The instrument (a scratch copy of the
replay loop) took two ticks per wreck on his flight: when the simulation
counts the list wholly thrown, and when the client hides every part of the
model it draws (the `@wreck` second detail level; the intact one gave the
same). **They are the same tick for all nine wrecks**: cicada 10318 (at its
death), Centurion 21062 (death), UrbanMech 22944 (death), whitwort 25920
(1,390 ticks after death), javelin 26692 (1,012), assassin 27528 (776),
commando 32475 (108), Clint 34354 (death), isJenner 17522 (481). Both are
written by the same section's destruction: the runtime throws the section's
nodes (`throw_listed`) and the client hides the section's parts from its
structure at zero. The parts leave as thrown parts, each a target of its own
(`THROWN_PART_TARGET_BASE`); nothing of the wreck sinks or fades in the
client. So the rule never passes a wreck that is still drawn, and needs no
wait.

**A vehicle** dies as a Mech does (`non-mech-movement-classes.md`: the same
death path, its treads tagged as legs, its turret as the head or a torso, the
centre torso's loss throwing the hull and all on it), and it is an AI actor
with a scatter list, so it takes the same path and the rule takes it the same
way: a vehicle whose hull went with its centre torso is drawn as nothing and
is passed; one killed by its turret (the head, or a torso that leaves the hull
on) keeps its hull drawn and keeps its whole box. Not measured on a scene.

**Damage to the wreck.** A stripped wreck takes no more shot damage. Nothing
found reads it: the salvage record reads the sections at the death
(`sections_at_death`), the kill is credited once (`killed_by`), the pilot's
fate is latched (`record_pilot_fate`), and there is no hit or damage tally
(no `accuracy`, `shots_hit` or `damage_dealt` anywhere). A stripped wreck has
no node left to throw, so no later damage could change its picture either.
The splash still damages it, as before.

`MERCS_STRIPPED_WRECK=box` (or `original`, `off`) puts the whole box back and
makes a flight Custom. A recording made before 117 decodes the whole box and
replays as flown.

## Not done

**Shrinking the box to the nodes left** on a wreck that still carries some:
the hit resolver already sweeps each node's part box (`section_throws`, its
offset and half extents, with the twist and pitch); the target's box would be
rebuilt as the union of the part boxes not in `thrown_nodes` (of the drawn
`@wreck` model, whose parts differ from the intact model's the lists are
built on), recomputed as nodes go, and the resolver's fallback (the spread
over all eight sections when no part is on the line) would have to become no
hit. A rule of its own.

## The tests

- `mercs-sim`: `a_wreck_with_nothing_left_on_it_stops_no_shot` (a wreck W at
  12,000 and a live T at 13,600 on the line from the player: under the rule no
  target carries W's handle, the line stops on T's near face at 13,212, the
  aim ray converges there, the net's views hold two actors not three, and T's
  line test back to the player is clear; under the whole box the line stops on
  W's face at 11,612 and the line test is blocked; with one node left W's box
  is unchanged under the rule; a live actor and an empty list keep theirs),
  `a_pilots_stripped_wreck_is_no_target`, and `stripped_wreck`'s own.
- `mercs-campaign`: `a_stripped_wreck_is_no_target_in_both_columns`; the
  client's `a_stripped_wreck_is_no_target_unless_the_lever_or_the_recording_says`.
  Since 2026-12-08 both are rows of tables: `every_rule_has_its_column_values_and_moving_one_makes_custom` and
  `every_rule_by_preset_and_lever_words` and `every_rule_by_recording_version`.
- His flight: as flown, 193 of 193 checkpoints; moved to 117 with the whole
  box, 193 of 193; moved to 117 under the rule it drifts at 58.0 s, at the
  cicada's first hit after its death (it was stripped at death), so the later
  fight, his case included, is flown differently.
  **His case on his own inputs**: the rule switched on in the replay loop at
  tick 25920 (the whitwort's stripped instant; every earlier wreck's last hit
  came before it), so the flight is as flown up to it: every checkpoint
  matched to 156.0 s (155 of them), where the first shot that had stopped on
  the whitwort's box (tick 28235) flew on. After tick 26340, **no impact on
  handle 515** (63 as flown); his shots struck the Commando behind it from tick
  28240 (8 impacts), and **the Commando died at tick 28293 instead of 32367**,
  22.5 s sooner; it was stripped 548 ticks later, at the same tick the client
  hid its last part.
