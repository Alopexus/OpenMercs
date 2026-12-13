# ADR 0041: Flying craft give way to the ground

- Status: **Accepted and built**, 2026-09-25. **Flown and confirmed by the
  owner** the same day: his `Wol1Cam1` flight on `a336570` saw the
  DropShips no longer crush Mechs beneath them. The owner called it a
  bug after `Wol1Cam1`'s flying DropShip killed him and then a lancemate. It
  is an Enhanced departure under [ADR 0019](0019-the-ruleset-switch.md), and
  Classic keeps the original.
- Answers open decision 3 of the the earlier project notes,
  "the DropShip that killed the owner".

## Context

`Wol1Cam1` has three DropShips. Two come down over the landing zones on
path tasks and never meet a Mech. The third is an actor: group 4's `DROPZ`,
labelled "Clan Drop Ship". It is raw class 8, with a collision radius
(`MGEO` field 6) of 3,200 and a field 0 of 7,500. It wakes near tick 21,900
and fights like an aircraft. In the owner's flights it came down on the lance
it was fighting. It struck the owner on 2026-09-24 and Fulton's Cyclops on
2026-09-25, and both died.

**Every step of that is the original's.**

- **The ship flies low enough.** Class 8's controller cruises between half
  of field 0 at full throttle and all of it at idle
  ([non-Mech movement classes](../behavior/non-mech-movement-classes.md)). So
  the ship's origin is 3,750 over the ground, less than its own radius.
- **Nothing skips it.** The actor sweep `0x10034973` has no class test.
  Its one actor-flag skip, `+0x14 & 0x4000`, is the multiplayer slot bit,
  set only at run time. The solver `0x10034470` runs for classes 1, 2, 4, 5
  and 8 alike. It runs the actor sweep before its zero-step arm, so a Mech
  standing still is swept too.
- **The push drives a Mech into the ground, and the landing charges for
  it.** A ship above a Mech makes the normal point down, so the push, which
  replaces the velocity, points down. After a collision, the physical update
  `0x1003880D` reloads its working velocity from `+0xE28`, where the solver
  stored the push. Its landing test then charges both legs on that velocity's
  vertical part, as it would for a fall.

Measured headless, the player stood on the ship's post in `wol1scn1`:

- a single pass at the ship's cruising speed pushes the Mech down at 23 units
  a tick, and the next tick costs each leg 11 armour at doubled durability;
- a ship parked on the Mech holds it 225 units into the ground and strikes it
  on 48 ticks in 6,500;
- the impact damage itself stays small, 0.2 to 0.6 a contact. A contact from
  above lands on the head, where the collision resolver multiplies it by
  twice the ratio of the masses (100 t against 75 t).

The runtime log could not say which blow killed Fulton. Its step counters
are scene-wide, and its lance ledger records totals. The owner saw the ship
come down on him, and his death names no killer, which weapons fire would
have. A collision names nobody.

## Decision

**Under Enhanced, a Mech or a vehicle passes under a flying craft
untouched.**

- **A flying craft** is a vehicle of the shared family (classes 2, 4, 5 and
  8) whose position rests above its support, `MechState::flies`. That covers
  every helicopter, fighter and DropShip the archive authors. A tank or a
  submarine rests on its support, and a Mech is not in the family.
  *Corrected by the V9 addendum below:* the rest height alone left out
  `AIRCRFTA`, whose frame rests on the ground; since `RULE` version 30 the
  class reads where the model is drawn.
- **A ground actor's sweep leaves every flyer out.** It is never pushed, never
  pressed into the ground, and never charged for the impact or the landing.
  The mutual arm is skipped with it, so a flyer that resolved against the
  Mech on its own pass does not pull the Mech in from the other side.
- **The flyer still meets the ground actor** on its own sweep and is pushed
  clear. So it cannot hover inside a Mech, and it keeps any impact damage the
  original gives it.
- **Only contact.** The ship's weapons, its height and its orders are
  unchanged. A ship parked over a Mech still shoots down at it.

## Consequences

- `Rules::flyer_contact`: `FlyerContact::Collides` for Classic, `GivesWay`
  for Enhanced. The setting also has an options-page checkbox, and
  `MERCS_FLYERS=classic` restores contact for a flight.
- **The career save's `RULE` chunk is version 7**, which appends the
  setting. Older versions take the column their other settings match, so no
  save changes preset on loading.
- **It lives above the recovery.** `classic_actor_sweep_outcome` is
  unchanged. The runtime's `sweep_actors` hands a ground mover the table
  without its flyers, which asks the original's sweep the same question of
  fewer candidates.
- `StandIns::flyers_give_way` is **off in every test harness**. The soak
  stays at `0x34f2504efea29458`, and `mission_fight` is unchanged.
- **Tests:**
  - `a_mover_that_passes_under_flyers_skips_them_and_a_flyer_does_not` in
    `mercs-sim`;
  - `a_flying_dropship_strikes_a_mech_below_it_only_without_the_flyer_rule`
    in `mercs-app`'s archive suite. Without the rule, the ship struck the
    player for 3.65 and pressed him 225 units down. With it, the player took
    nothing and stayed on the ground, and the ship still met him on 184
    ticks.
- **Found on the way, not built: the pair test's frame.** The original
  compares two actors' origins, and each origin is field 0 above the support.
  This project compares a Mech's feet and a vehicle's origin less its model
  root. So a flyer sits lower against a Mech than it should, by the
  difference of the two clearances: 565 units for this ship against a 75 t
  Mech (1,115 against 550). It is a repair, not a departure, but it would
  move the soak and every Mech-on-Mech contact by their own clearances, so it
  is left for its own change. *Built by the V9 addendum below*, which also
  found the figure too small for `AIRCRFTA`: its frame is on the ground and
  its origin 10,000 up, so the error there is the whole 10,000.

## Addendum: the nuke markers, a correction in both presets (C6, 2026-10-14)

- Status: **Accepted and built** on branch `world/c6-contact-trace`. `RULE`
  version 20 is a placeholder, numbered at integration. It is recorded here
  rather than as ADR 0055 because it is the same mechanism: the sweep wrapper
  leaves a class of candidates out.
- **Context.** The owner's `sig2scn1` headset flight was stopped by nothing.
  `MERCS_CONTACT_TRACE=1` named a `DUMBFUCK` actor with the HUD label *Boom*.
  It is a scripted nuke's invisible anchor: its model is one flat triangle
  and its collision radius is 100. The original's sweep has no skip that
  leaves it out, so the original has the same wall
  ([actor-collision.md](../behavior/actor-collision.md#an-invisible-actor-still-blocks)).
- **Decision.** The owner, 2026-10-14: "Yes, lets have mechs pass through the
  nuke markers in both classic and enhanced as a correction."
  `Rules::nuke_markers` is `PassThrough` in both columns. It is a rule only
  so a recording says which world it was flown in.
- **The key is the model, not the contact flags.**
  `mercs_app::geometry::is_flat_marker` picks a chassis model whose triangles
  all lie at one height; only `DUMBFUCK` is built that way. The hidden contact
  bit `0x0800` was the other candidate, together with being powered down. It
  is rejected because `spa2scn1`'s three hidden Merc Mechs (Crab, Flashman,
  Clint) carry the same `0x0C00`, and they are drawn and must stay solid. A
  census over every mission scene finds 16 markers, all of them Booms, and
  those three Mechs are not among them.
- **How it is built.** `measure_actors` fills `MissionRuntime::nuke_markers`.
  The client sets `MissionRuntime::nuke_markers_pass_through` from the
  flight's rules. `sweep_actors` then hands the recovered sweep the table
  without the markers, for every mover, player and AI, Mech and vehicle.
  The switch is a runtime field rather than a `StandIns` field. It is `false`
  until a caller sets it, so every harness keeps the original's sweep without
  editing any harness's stand-ins.
- **What is unchanged.** Nothing else reads either field. Shots, splash, the
  AI's line of fire, targeting, the radar and the scripted nuke's spawn at
  the marker's position all go on as before. A marker never moves either way.
- **Consequences.** A recording made before version 20 replays with the
  markers solid. The owner's `1791899093-sig2scn1` matches all 68 of its
  checkpoints at its own version. Rewritten to version 20, it drifts at
  22.0 s, the first checkpoint after the first Boom contact (tick 3902), and
  meets no actor at all. The 11 committed replays match. The soak and
  `mission_fight` are unchanged. `MERCS_NUKE_MARKERS=solid` restores the
  original's wall as the control, and the flight then reads Custom.
- **Tests:**
  - `every_mover_passes_through_a_nuke_marker` in `mercs-sim`;
  - `the_nuke_markers_are_the_sixteen_booms` and
    `a_mech_walks_through_a_nuke_marker_under_the_correction` in
    `mercs-app`'s archive suite. With the correction a Pegasus comes within
    5 units of actor 7's centre; without it, it is held at 700;
  - `the_nuke_markers_load_from_their_own_version` in `mercs-campaign`;
  - `the_nuke_markers_pass_through_unless_the_lever_or_the_recording_says_solid`
    in `mercs-client`.
  Since 2026-12-08 the first is a row of `every_rule_loads_from_its_own_version` and the
  second a row of `every_rule_by_preset_and_lever_words` and `every_rule_by_recording_version`.

## Addendum: the pair test's frame and the flyer class (V9, 2026-10-18)

- Status: **Built** on branch `world/v9-helicopters`, unflown. `RULE`
  version 30 is a placeholder, numbered at integration. Recorded here
  rather than as a new ADR because it finishes this ADR's *Found on the way*
  item and corrects its flyer class; the head kill's throw, built in the
  same version, is a recovery and lives in
  [damage resolution](../behavior/damage-resolution.md#section-destruction-cascade).
- **Context.** The owner, after his stage 4 flights (2026-10-18): "It's
  also possible to collide with a helicopter (bump into) when walking on the
  ground well beneath it. that needs to be fixed too." `AIRCRFTA`, the
  helicopter of `bet1`, `bet2`, `bet5`, `iva2`, `iva4` and `sur1`, authors
  `MGEO` field 0 as 10,000 and its root node at 10,000 too, so its rest
  height is 0: its model frame, this project's position for it, sits on the
  ground and the model is drawn 10,031 to 10,495 above it. The actor sweep
  compared that frame against a Mech's feet, so the helicopter's sphere
  (radius 1,000) sat on the ground under the craft. And this ADR's flyer
  class read the rest height alone, so `AIRCRFTA` was not a flyer and
  Enhanced's give-way kept it in a ground actor's table. A dead `AIRCRFTA`
  was worse: a Mech walking under it met the wreck's sphere and scattered it
  100 m up, which neither original build can do.
- **What both builds do (read 2026-10-18).** Both arms of the actor sweep
  read the other actor's object position (`+0x50..+0x58`) against the
  mover's candidate: the 16-bit mutual arm `0x10034A5D`-`0x10034A9B` and
  ordinary arm `0x10034BF4`-`0x10034C3B`, the 8-bit `0x100264F3`-`0x1002651E`
  and `0x1002643A`-`0x10026464`. The candidate is the mover's own object
  position plus its step (the solver's head, 16-bit `0x10034479`-
  `0x100344CB`, 8-bit `0x10025F42`-`0x10025F7B`). An object's position is
  its origin, field 0 over its support. So the original never meets
  `AIRCRFTA` from the ground: 10,000 against a Catapult's 654, radii summing
  to 1,640.
- **Decision 1, a recovery in both presets: a pair with a vehicle in it is
  compared at its two origins** (`Rules::pair_frame`, `PairFrame::Vehicles`
  in both columns, the narrow form; `mercs_sim::actor_pair_frame`).
  `step_collisions` lays the frame over the table per mover: a lifted pair's
  other actor moves by its own origin offset less the mover's, so the
  recovered `classic_actor_sweep_outcome` answers, unchanged, exactly what
  it answers of two origins, and its endpoint is already the mover's
  position. A vehicle's offset is its `origin_lift` straight up (the class 8
  pitch turns the model about the origin, it does not move it); a Mech's is
  `classic_origin`, which its topple carries round the arc as the original's
  object position is (the topple adds its arc to `+0x50..+0x58`,
  `0x10039E4F`-`0x10039E8B`, and writes field 0, `0x10039E46`). Two Mechs
  stay at their positions until the owner chooses the full form
  (`PairFrame::Origins`, `MERCS_PAIR_FRAME=origins`), both builds' rule for
  every pair; why, below.
- **The full form against the narrow one, per opportunity.** The narrow form
  lifts only a pair with a shared-family vehicle in it. Measured over all
  108 mission scenes, 3,000 ticks each with the player idle, every pair test
  asked of all three frames on the same state
  (`helicopters::the_pair_frame_census_per_opportunity`):
  - driven at the positions (the as-built world): 612,080 pair tests; the
    positions answer 32 contacts, the narrow form 31, the full form 80. The
    narrow form differs from the positions on **one** test, `sur1scn1`'s
    Whitworth under its `AIRCRFTA`, the owner's case. The full form differs
    on 72: that one and 71 between two Mechs, in five scenes, all at the
    edge of the radius sum. 61 of them are `sol1scn1`'s Bombardier and
    Victor standing at different heights, which the full form finds in
    contact on 66 tests where the positions find 7; the rest are pairs on
    flat ground pressed together, which the full form finds a few units
    apart.
  - driven at the origins: 610,201 tests; the full form 38 contacts, the
    narrow 1,187, the positions 1,251. Pairs pressing against each other
    settle on the full form's sphere, which the other two then read as just
    inside.
  So the two forms differ only on Mech pairs: at the margin, where two
  field 0s that differ by 38 to 265 units enter the approximate magnitude,
  and wherever a Mech has toppled, whose sphere the full form carries with
  its body some 500 units from its feet. **The full form moves three
  archive guards** that the narrow form leaves passing:
  `mission_collision`'s three feet-to-feet overlap tests on `bet3scn1`
  (658, 397 and 431 units against a bound of 250; the deepest is a Mech
  walking over a toppled lancemate's feet at pitch 81.6 degrees, which the
  original's frame allows, since the fallen body is elsewhere), and R8's
  `relief_ai::an_aware_ai_closes_on_a_crest_that_holds_its_fire`, whose one
  `sig2scn1` fight re-phases (AI world contacts 0 to 501, actor contacts 123
  to 5) and holds a run 13.6 s under Enhanced's rule against 2.5 s. The
  soak, `mission_fight` and every other suite run here pass under both.
  **The narrow form is the default**: it is both builds' rule wherever this
  project's frame was furthest out (the whole 10,000 for `AIRCRFTA`, 565 for
  `DROPZ`), it fixes the owner's report, and it moves no Mech pair, so R8's
  measured guard stands. The full form is the owner's choice
  (questions_for_owner in V9's report): adopting it needs
  `mission_collision`'s metric moved to the sweep's own frame and R8's
  guard re-measured per opportunity. A recording before version 30 replays
  as flown either way.
- **Decision 2, Enhanced: a flyer is a craft drawn off the ground**
  (`Rules::flyer_class`, `FlyerClass::Drawn` in both columns, read only by
  Enhanced's give-way). `MechState::flies` now asks the rest height plus the
  model's lowest vertex over its frame (`ChassisSpec::model_floor`, measured
  by `measure_actors`) against `FLYER_CLEARANCE`, one metre. Census of every
  placed shared-family chassis (`helicopters::the_flyers_are_the_craft_drawn_off_the_ground`):
  the nine flyers are drawn 4,359 (`STUKA`) to 212,866 clear of their
  support, `AIRCRFTA` at 10,031; the four tanks at 0. Every craft the rest
  height called a flyer still is one, and `AIRCRFTA` joins them, so this
  ADR's claim (every helicopter gives way) is true. With Decision 1 built it
  changes no contact on shipped data; it makes the claim and the contact
  trace's "(flies)" honest, and it is what keeps `AIRCRFTA` out of a ground
  actor's table under Enhanced if the pair frame lever is set back.
- **Measured, `bet1scn1`** (`helicopters::walking_under_a_hovering_helicopter_meets_it_only_at_the_positions`):
  the player walked 80 m under a hovering `AIRCRFTA` over 400 ticks met it
  on 155 ticks at the positions (with or without the old give-way) and its
  wreck came apart on the walk under it dead; at the narrow form, the full
  form, or the positions with the drawn class under the give-way, it met it
  on none and the wreck stayed whole. The client's
  `--probe helicopter-review bet1scn1` says the same with the contact trace
  on: 0 contacts alive or dead and the wreck whole under the rule; 164
  contacts and the wreck scattered on the walk under it dead under
  `MERCS_PAIR_FRAME=positions MERCS_FLYER_CLASS=rest`, each traced as
  `met actor 1; chassis "aircrfta" ... 1640 off (1640 across) ... rests 0
  up`.
- **Consequences.** A recording before version 30 replays at the positions,
  with the rest height's class and the head kept. `MERCS_PAIR_FRAME=positions`
  (or `origins`, the full form), `MERCS_FLYER_CLASS=rest` and `MERCS_HEAD_THROW=kept`
  restore the earlier rules for a flight, which then reads Custom. The
  runtime's defaults are the recoveries, so every harness flies them. The
  soak stays at `0x34f2504efea29458` (its runtime has no section lists, so
  no head is thrown in it, and no contact moved), `mission_fight` and the archive
  suites run beside it pass, and the 11 committed replays match all 70
  checkpoints each.
- **Tests:** `actor_pair_frame`'s two in `mercs-sim`; the three archive tests
  above and `the_head_tagged_parts_census` and
  `a_head_kill_on_an_archive_mech_throws_its_head` in `mercs-app`;
  `the_pair_frame_flyers_and_head_throw_load_from_their_own_version` in
  `mercs-campaign`;
  `the_pair_frame_flyers_and_head_follow_the_rules_unless_a_lever_or_the_recording_says`
  in `mercs-client` (since 2026-12-08 the two are rows of `every_rule_loads_from_its_own_version`
  and of `every_rule_by_preset_and_lever_words` and `every_rule_by_recording_version`).
  `--probe helicopter-review bet1scn1` walks under each
  flyer alive and dead with the contact trace and pictures.

## Addendum: two Mechs at their origins too, both presets (RULE 80, 2026-10-25)

The owner, taking up stage 5's Q16 ("We'll note it for a later lane"):
the full pair form becomes the default, "Classic too". **Every pair,
two Mechs included, is compared at its two origins** (`Rules::pair_frame`,
`PairFrame::Origins` in both columns; the runtime's default), as both
builds compare them. A recovery in both presets.

- **The collision guards measured at the feet.** `mission_collision`
  measured each pair's overlap between the two `MechState::position`s,
  whatever frame the sweep separated them in, so under the full form a
  Mech walking over a toppled lancemate's legs (the lancemate's sphere
  follows its body, `0x10039E5F`) read 658, 397 and 431 units on
  `bet3scn1` against the bound of 250. It now measures a pair the
  runtime's frame lifts at its two origins
  (`actor_pair_frame::Framing::of`, `lifts`), as the sweep compares it.
  Control at the narrow form, the new metric: 152, 35 and 0 between actors
  on the flat ground, all passing. Under the full form: 57, 68 and 0
  between actors, 33, 0 and 0 against the player; over the relief 45 to
  68. All four tests pass.
- **R8's guard, by run.** `relief_ai::an_aware_ai_closes_on_a_crest_that_holds_its_fire`
  pinned sig2's fight under both builds' attack mark as holding nothing
  (the actor woke late and crossed open ground). Under the full form one
  contact at the edge of reach re-phases that fight and it crosses the
  relief, so the pin failed while the rule held: the guard now runs that
  fight at the narrow form (still pinned at nothing, that frame's record)
  and at the full form, where it asserts the per-run properties. The
  recovered rules hold a run of 2,026 ticks and send nobody; the aware rule
  sends 25 closes, its longest ended run 542 ticks against the bound of
  `REGAIN_TICKS + 181` = 543. That run is no multiple of the 22-tick fire
  cadence, so it likely ended outside the attack state, where the rule does
  not act: one tick inside, noted in the test. The stand-in mark's case and
  lut1's control are unchanged.
- **Measured at the head** (`crates/mercs-app` integration, the archive):
  soak `0x59a0704d2ca632d2`, unchanged; `mission_fight` 5 of 5,
  `mission_collision` 4 of 4, `relief_ai`'s guard, `helicopters` 5 of 5;
  the 11 committed replays match (each stores its own frame); the workspace
  tests of `mercs-sim`, `mercs-campaign`, `mercs-client` and `mercs-app`
  pass. The full archive suites wait for the owner's combined flight.
- **Consequences.** `RULE` version 80 appends nothing (30's byte takes 2).
  A career saved before it that stored the narrow form, both columns' from
  30, takes the full one and keeps its preset; one that stored the
  positions keeps them; a recording made before it replays as flown.
  `MERCS_PAIR_FRAME=vehicles` (the narrow form) or `positions` makes a
  flight Custom. Tests:
  `the_full_pair_frame_takes_the_narrow_careers_and_keeps_their_recordings`
  in `mercs-campaign` (since 2026-12-08 a row of `every_older_career_keeps_its_recordings`), the preset
  test and the lever test updated.
