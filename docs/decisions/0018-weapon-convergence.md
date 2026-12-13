# ADR 0018: Weapons converge on the crosshair, and the original's aim distance is the lever

- Status: **Accepted**, 2026-09-11, and **built and flown the same day**. Proposed
  2026-09-09 and amended the same day with the AI half. Every decision in it was
  the owner's and taken before anything was built, which is what let the building
  session spend its time on the mechanism.
- **Its premise was corrected 2026-09-19**: it was argued on a misread that
  the original fires parallel, and the original converges on its aim distance.
  What remains a departure is which point. See *Read this first*.
- **One part of it is a fix rather than a departure and is not gated**: an AI
  actor cannot currently aim up or down at all. See *The AI half*.
- Relates to [ADR 0014](0014-durability-scale.md), which is the other place a
  recovered rule was kept and a balance choice put on top of it.
- Relates to [ADR 0007](0007-classic-numerical-behaviour.md), which draws the
  line this crosses on purpose.

## Read this first: the premise was a misread (corrected 2026-09-19)

**This ADR was argued on the reading that the original fires parallel, and
it does not.** The direction helper `0x1006DE54` was taken for the whole of
a shot's aim; it is only the aim ray's direction. The projectile creator
takes the point **the aim distance along that ray** (`0x1006DD6D`, reading
`obj[+0xA0]`) and aims each projectile from its own muzzle at it, for every
firer. See *What the creator does* below.

**So the original converges, and what this project departs from is the
point, not the principle.** The aim distance is a ramp. It follows the
reticle ray onto an actor or a registered static within 0.2 s, never nearer
than 2,000 units, and drifts back out to 50,000 over 20 s when the ray is on
anything else. Against the shipped policy:

| | The original (`classic`) | The shipped policy |
| --- | --- | --- |
| On a Mech or a registered static | converges on its range, after a 0.2 s follow | converges on it at once |
| Swinging off a target | keeps the old range, drifting out over 20 s | converges on what the ray meets now |
| On the ground or unregistered scenery | the ramp's value, nearly parallel at rest | converges on the ground or the scenery |
| Nearer than 100 m | down to 20 m | held at 100 m (invented, `MERCS_CONVERGENCE_MINIMUM`) |
| Open sky | the ramp's value | 200,000 units, effectively parallel |

**The argument below is therefore much weaker than it reads.** Its case was
that under parallel fire the crosshair is right for no weapon at any range.
In the original the crosshair is right on a Mech once the ramp has followed,
which is most of what a fight asks of it. What the shipped policy still adds
is the instant follow, convergence on ground and unregistered scenery, and
no drift after swinging off a target. *Inference*: the owner's memory of arm
lasers landing wide up close and closing in with range fits the original's
fire at the ground or during the follow; it does not tell the two rules
apart. **Whether the departure is still worth keeping is the owner's call**,
and it has not been put to them since the correction.

The AI half is unaffected in kind. The vertical aim is a fix either way, the
closing aim is a departure either way, and since 2026-09-19 an AI's shots
take the original's point under either policy (*The lever and the AI*, at
the end).

## Context

*As first written, on the misread.* Every weapon left its muzzle **exactly
along the torso's aim**, measured at `0.000°` off by the aim diagnostic. That
was this project's build, not the original's: it took `0x1006DE54` for the
shot's direction and missed the creator's call to `0x1006DD6D`. A volley was
a bundle of parallel lines from scattered origins, and each shot's miss was
its muzzle's offset from the eye and nothing more. On a Timber Wolf: the arm
lasers 384 right or 376 left and 286 under, the side-torso mounts 235 across
and 209 above, the centre machine gun 179 under.

At 3,000 units that brackets the reticle by about **7° sideways**, closing to
about **1° at 20,000**. Nothing converged, ever.

**The reading behind that stopped one call short.** The owner flew it and
reported convergence "a bit off". Asked on 2026-09-11 whether the original's
arm lasers landed wide of the crosshair at close range and closed in with
range, the owner said they did, and that was taken as confirming parallel
fire. It was taken to close the question, and this was recorded as a
departure rather than a repair. Both conclusions were wrong; see above.

## The argument

*As first written.* **Parallel fire from an eight-metre-wide Mech is a miss
at the range you fight at.** The crosshair is the only aiming instrument the
cockpit gives, and under parallel fire it is correct for no weapon at any
range: the volley brackets it and closes with distance, so a pilot who puts
the reticle on a target hits either side of it.

*Corrected*: that is true of the parallel fire this project had built, and
not of the original, which converged on a Mech's range. The argument now
stands only for the cases in the table above.

**Against, and it is the usual argument**: this is a departure from
recovered behaviour. `MERCS_CONVERGENCE=classic` is what keeps that behaviour
runnable. It gave parallel fire until 2026-09-19 and gives the original's
rule since.

## Decision

**All weapons converge on the point the crosshair is over at the moment the
trigger is pulled, and `classic` restores parallel fire. Converged is the
default.** *Amended 2026-09-19*: `classic` restores the original's point, the
aim distance along the aim, and an AI actor takes that point under either
policy. See *The lever and the AI, decided 2026-09-19* at the end.

- **The convergence point is what the crosshair is on**: the aim ray cast from
  the pilot's eye until it meets an actor, a piece of scenery, or the ground —
  whatever object, surface or Mech it is pointing at. Where it meets nothing,
  a far point along the aim stands in.
- ~~**It is latched when the trigger is pulled, not recomputed per
  projectile.**~~ **Amended 2026-09-19: each projectile takes the point on
  the tick it leaves.** The original's creator casts the aim ray for every
  projectile (`0x1006C940` → `0x1006DD6D`), and held once per cycle every
  missile of an LRM 20 flew to where the first was aimed, so the owner saw a
  swept volley land in one place and its impacts crowd one another out of
  the effect pool. See *What the creator does* below.
- **Each shot's direction is then from its own muzzle toward that point**,
  replacing the parallel aim direction. The muzzle stays the authored node; only
  the direction changes.
- `StandIns::convergence` selects it and the client reads
  **`MERCS_CONVERGENCE=classic`** for the recovered path, in the shape
  `MERCS_LEG_LOSS` and `MERCS_ARMOUR_FACING` already have: parallel fire as
  first built, the original's aim-distance point since 2026-09-19.
- **The minimum convergence distance is `MERCS_CONVERGENCE_MINIMUM`**, added
  2026-09-11 at the owner's ask when question 5 was put to him: a hundred metres
  by default, a distance in world units to change it, `off` for no floor. It is
  behind its own switch rather than being a bare constant so it can be flown at
  several values.

## The AI half, decided 2026-09-09

Question 1 below was put to the owner and is answered, and answering it turned
up a gap that is not about convergence at all.

### The gap: an AI actor cannot aim up or down

An AI's aim is a **ground bearing** — `atan2` over `x` and `z` between the two
Mechs' *positions*, which are their feet — and **nothing anywhere in the
workspace ever sets an AI's torso tilt**. The only path into that field is the
player's own controller. So every AI shot leaves level, from whatever height its
muzzle sits at.

On flat ground against a similar chassis that roughly works, because a muzzle at
torso height fires into torso height. Against a shorter or taller Mech, up or
down a slope, or at anything jumping, it misses vertically and nothing corrects
it — and a weapon with the fall flag accelerates downward on top of that.

**This is unread rather than rejected.** The AI weapon decisions document
carries the ±10° window, the decision cadence and the per-actor modulus, and
says nothing about elevation. The owner's own memory is that the original's
actors did not tilt either, which is why this is a **fix and not a recovery**.

### Why converging the AI does not answer the balance question

The **±10° window dominates everything else**. Muzzle spread is about 7° at
3,000 units and shrinks with range, so for an AI the spread is noise beside its
own aim error; for a player aiming to a pixel the spread is the *whole* error.
Converging both therefore hands the player nearly all the benefit and the AI
almost none. The AI's accuracy is limited by its aim, not by its muzzles.

### The decision

**The vertical fix is unconditional. Everything else about the AI's aim rides
the convergence toggle.**

- **The vertical aim is a fix and is not gated.** An AI aims at its target's
  centre mass rather than at the ground under it, in elevation as well as
  bearing, and the firing window tests both. It goes in whether convergence is
  on or off, because a Mech that cannot shoot uphill is broken rather than
  faithful.
- **With convergence on, an AI's shots converge on its target** as the player's
  converge on the crosshair.
- **With convergence on, the AI's aim closes on its target over time** rather
  than being right or wrong at each opportunity. A stationary target, or one
  moving head-on, is hit by most or all of a volley. A target that circle-strafes
  correctly stays ahead of the closing aim and is hit by little of it, with the
  AI occasionally catching up. In the owner's words, the tutorial instructor's:
  *speed is life, you go slow, you die.*
- **The closing rate is the pilot's skill**, and the skill is authored — see
  below. A better pilot closes faster and catches up more often.

### What the archive authors, and the trap in it

The per-actor `GPS` record carries five things this can lean on, and the
campaign shell's difficulty ladder seeds all five running best to worst, which
is itself a check on the reading:

| Slot | What it is | Authored spread over 469 records |
| ---: | --- | --- |
| 4 | the **skill** byte, `1..=6`, **one is best** | `1` on 316, `2` on 82, `3` on 47, `4` on 18 |
| 0 | the fire-decision modulus; `1/N` is the chance at each opportunity | `1` on 313, `3` on 65, `2` on 57 |
| 1, 2, 3 | the engagement range bands, 100 m to 600 m | `500` and `400` commonest on each |
| 5 | the behaviour preset, three cases | `1` on 290, `0` on 173 |
| 6 | the pilot record index: heat tolerance, and which weapon-selection path | `4` on 199, `0` on 171 |

**The trap: the archive weights skill hard toward the best.** 316 of 469 records
author skill `1`, so a shipped scene will show almost none of the ladder. The
spread lives in the campaign's own difficulty progression rather than in the
missions, and a build tuned only on `lut4scn1` will be tuned against the best
pilots in the game.

**And skill currently drives nothing about gunnery.** It derives three flags and
all three are manoeuvre decisions: `skill < 4` gates a manoeuvre, `skill < 6`
gates the torso-pan limit — so a **skill-6 pilot cannot twist its torso at
all** — and `skill < 2` gates a withdrawal. Hanging the aim's closing rate on
skill is new use of an authored field, not a reinterpretation of one.

### One thing that has to be invented, and labelled

**There is no authored torso *tilt* limit.** The pan limit is a real `MGEO`
field carried per chassis; the tilt has no counterpart, and the player's own
range is `DEFAULT_TORSO_TILT_RANGE`, a 90° constant in `mercs-app`. So whatever
bounds an AI's elevation is a stand-in and its constant must say so. Using the
player's own range is the obvious choice and keeps one invented number rather
than two.

### The other subtlety

The presentation pitch is **halved**: `classic_torso_articulation` returns
`tilt / 2` and `MechState::aim_direction` reads the halved value. So an AI that
wants to aim at pitch `p` has to ask its input for `2p`. Getting this wrong
halves every elevation and would read as the fix not working.

## What the building session settled

All five, on 2026-09-11.

1. ~~**Does the AI converge too?**~~ — **yes**, and the vertical fix goes in
   ungated beside it. The durability scale of ADR 0014 still wants re-flying
   afterwards, because between the vertical fix, the AI's converged shots and
   the closing aim this is the fourth, fifth and sixth thing to make shots land.
2. ~~**Where is the ray cast from?**~~ — **from the aim node, and there is no
   parallax to accept.** The `EYEO` marker names one node per chassis; the
   loader stores it on the actor's object at `+0x44`, the direction helper reads
   every shot's facing off it, and the view fill positions the cockpit camera at
   the same node's world matrix. The eye and the fire's centre line *are* one
   node, which `mercs_app::geometry::CockpitEye` already said. So it reaches
   `mercs-sim` on `FireOrigins::aim_origin`, composed through the torso exactly
   as a torso-hung muzzle is, and the ray is cast from where the crosshair
   looks.
3. ~~**What does the ray test against?**~~ — **exactly what a shot tests
   against.** The candidate set came out of the step as
   `MissionRuntime::world_targets` and both callers use it, through the
   `projectiles::segment_hit` that was made public for this kind of reuse; the
   firer is excluded as the sweep excludes it. What is added is the **ground
   plane**, because the pool does not carry it as a candidate either — it asks
   the support what is under a shot that has dropped below the test height,
   which a ray cannot do without marching. Raised ground is already among the
   candidates as a polygonal collider, so the plane is the whole of what is
   left.

   **The hot path was real and the profile found it.** The point is latched when
   a cycle *opens* and thrown away on every other tick, so a first build that
   cast whenever the trigger was *held* cast against two hundred candidates for
   nothing on fifty-nine ticks out of sixty: the thirty-minute soak went from
   7.9 seconds to 14.6. Gated on `MissionRuntime::a_cycle_could_open` it casts
   **21 rays over 327,630 ticks** with the fingerprint unchanged, and
   `StepReport::aim_casts` counts them so the next reader can see it rather than
   measure it.
4. ~~**What happens beyond the convergence point?**~~ — **they cross and open
   out again**, as expected, and it is harmless: a round past its point is aimed
   inward of parallel by the angle it was toed in at, which is a degree or two.
   It is worth one look in the `MERCS_HITBOXES` view and has not had one.
5. ~~**The minimum range.**~~ — **a hundred metres, behind its own switch.** The
   owner was asked and chose the floor with a lever rather than a bare constant.
   `convergence::MINIMUM_CONVERGENCE_DISTANCE` is 10,000 units and
   `MERCS_CONVERGENCE_MINIMUM` takes a distance or `off`. It is invented and
   says so; the only anchor it has is that a hundred metres is the low end of
   the engagement bands the `GPS` record authors.

## What was built, 2026-09-11

- **`mercs_sim::convergence`**: the point, the per-muzzle direction, the
  velocity turned rather than rescaled, the `Convergence` lever, the invented
  minimum, and the AI's `ClosingAim`.
- **The latch**: `WeaponSlot::latched_aim_point`, written beside
  `latched_target` at the two places a cycle opens **and refreshed on every
  tick a shot leaves** (2026-09-19), carried on `FiredShot` and applied at the
  spawn where the muzzle is known. The ray is cast on those ticks too
  (`a_cycle_could_open` admits a firing slot whose next shot leaves), so each
  shot goes where the aim is as it leaves.
- **The player's ray**: `MissionRuntime::player_aim_origin`, `aim_reach` and
  `player_convergence_point`, gated by `a_cycle_could_open`.
- **The AI's vertical aim, ungated**: it aims at its target's **centre mass**
  (`centre_mass`) from its own aim node, the torso tilt is commanded — doubled,
  because the presentation pitch is halved — and the firing window tests
  elevation as well as bearing. Both states that shoot take it, `attack` and the
  generic `target`.
- **The AI's closing aim, gated**: the error opens by the target's own movement
  and closes by a fraction the authored skill byte decides.

### The one thing the build got wrong first, and the soak found it

The closing aim's error was opened by the **change in bearing** tick over tick.
That is wrong and it is wrong in a way that is easy to miss: an actor circling
its own target changes the bearing to it as fast as the target ever could, so
every actor that manoeuvred spoiled its own aim. **The AI's fire fell from 221
shots over the soak to 40.** Both angles are now measured from the actor's aim
node *as it stands now*, to where the target is now and to where it was, so only
the target's movement opens the error. The AI fires 136 over the same run, with
the vertical fix alone giving 304 — which is the honest shape of the cost.

### What it measures

At thirty metres a second, a crossing target leaves the **best** pilot in the
game a residual of `9.5°` at thirty metres and `0.7°` at four hundred, against a
ten-degree firing window; the worst pilot is left `4.3°` at four hundred metres,
which is the ladder's own ratio of about six. So *speed is life* is real at
knife range against skill 1 and real at every range against skill 6 — and the
trap this ADR named is the one that decides how much of that a player ever sees,
because 316 of the archive's 469 records author skill 1.

## Consequences

- **A fourth thing that makes shots land**, after the recovered hit volume, the
  authored muzzles and the leg rule. Question 1 above is where that is
  reckoned with.
- **The aim diagnostic's assertion changes.** It currently asserts every weapon
  leaves at `0.000°` off the aim, which is exactly what this stops being true;
  it should assert the angle each muzzle needs to reach the point instead.
- **The recovered path stays runnable**, tested, and is what
  `MERCS_CONVERGENCE=classic` gives.
- ~~**The question about the original is closed**: the owner says it fired
  parallel, so this is a departure and stays one.~~ **Reopened and
  answered 2026-09-19 by the reading**: it converged on its aim distance.
  See *Read this first*.
- **The aim diagnostic takes the lever.** It measured `0.000°` off the aim for
  every weapon, which is what convergence stops being true;
  `MERCS_CONVERGENCE=classic` is its default so that column still reads as it
  did, and `MERCS_CONVERGENCE=converged` runs it on the shipped policy, where
  the angle each muzzle needs to reach the point is the thing to read.
- **The soak moved**, `0xe6fa3b9a626c71d4` to `0x36b13780c2768702`, which a
  change to where shots land had to do.

## What the creator does, read 2026-09-19

**The parallel reading above was short of one call.** The projectile creator (the pool walk from `0x1006C7D7`) aims every
projectile it makes, as it makes it:

- `0x1006C940` calls `0x1006DD6D(obj, &dx, &dy, &dz)`, its only caller;
- `0x1006DD6D` builds the aim ray (`0x1006DDD8`, from the `+0x44` aim node
  along `0x1006DE54`), takes the point **`(float)obj[+0xA0]` along it**
  (`0x1006DD5F`, `0x10051A46`), and returns that point less the muzzle
  (`0x1006DEFD`, the `+0x48` node);
- `0x1004640B` normalises it and the class's speed scales it
  (`0x1006C954`–`0x1006C97D`), and the same direction goes to `0x1006DF73`,
  which scatters a missile's start by one draw of ±100.

`0x1006DE54`, which this ADR took for the whole of it, has one caller, and it
is `0x1006DDD8`: it is the ray's direction, not the shot's. `+0xA0` is the
aim-distance ramp this project already models as `mech.aim_distance`: it
follows the reticle ray to an actor or a static within 0.2 s (at least
2,000), and drifts back to 50,000 over 20 s otherwise.

**So the original converges**, on a point at the aim distance along the aim.
*Inference*: at the ground, where the ramp rests near 50,000, close-range fire
is nearly parallel, which is the owner's "wide, closing in with range"; on a
Mech it closes on the Mech's range. `MERCS_CONVERGENCE=classic`'s parallel
fire is therefore not the original's either. **Not changed**: the shipped
policy (the crosshair's ray) is the owner's decision and stands; whether the
lever should become the aim-distance rule is put to the owner.

**Built from it, 2026-09-19**: each shot is aimed on its own tick (above),
and the player's missiles take the ±100 scatter about their converged
direction, as the AI's already did.

## The lever and the AI, decided 2026-09-19

With the creator read, two questions went to the owner the same day, and both
answers are built.

- **`MERCS_CONVERGENCE=classic` is the original's rule**, not parallel fire:
  every shot is aimed from its muzzle at the aim distance along the aim, taken
  on the tick it leaves (`MissionRuntime::aim_distance_point`). The player's
  reticle ray, cast earlier in the same update, has already stepped the
  distance, so no ray is cast for it. No invented floor applies; the ramp's
  own is 2,000. The shipped default is unchanged. The shell's setting is
  `WeaponFire::AimDistance` (was `Parallel`; the saved value is the same).
- **An AI actor's shots converge on the original's point under either
  policy.** The build of 2026-09-11 latched the target's centre mass for the
  AI and never applied it at the spawn, so the AI fired parallel. Applying
  it as latched would have undone the closing aim: the torso is aimed off by
  the closing error, and every shot would have been turned back onto the
  target. The aim-distance point is on the AI's own aim, so the error carries
  through: a volley bunches where the pilot is aiming, which is on the target
  once the pilot has caught up. The AI's distance follows its own ray, cast
  after each shot is placed (`cast_ai_aim_ray`), as the original's creator
  does. Missiles scatter about the converged direction, as the player's do.

The bullet above that reads *With convergence on, an AI's shots converge on its
target* stands in that sense: on its target as far as its aim is.
