# ADR 0236: A guided missile leads a walker up and down a slope (Enhanced)

- Status: **Accepted**, 2026-12-06, **built, unflown**; `RULE` version 115 (one
  byte after 114's). **A correction of a departure, Enhanced only**: Classic's
  seeker is the original's pursuit, which reads no velocity, and is unchanged
  to the bit.
- The owner (his checklist of 2026-12-06, `mou1scn1`): "our Missile trackers
  don't properly compensate for targets that are traversing up or down a slope
  and so the seeking behaviour either over or undershoots targets in this
  scenario, we should fix this as a separate task." Of the presets: "The
  missile tracking might actually be ok in classic as I believe it still
  follows the classic system's rules there which may not have this issue
  (probe and check, if it needs a fix, we'll fix that too)."

## Context

Enhanced's seeker steers a guided shot at where its target will be when it
arrives (`RULE` 100, ADR 0199): the point it steers at plus the target's
velocity times the shot's time to go (`mercs_sim::missile_lead::led`). The
velocity is the target's integration's (`MissionRuntime::seek_velocity`),
the triple the HUD's lead marker also reads.

**A Mech walking on the ground has no vertical velocity.** The physical
update zeroes a supported actor's vertical acceleration
(`movement::classic_vertical_acceleration_is_suppressed`) and the snap onto
the surface it touches writes its vertical velocity back to zero every update
(`MechState::snap_to`; `jump_lift::velocity_after_snap` keeps only a lifting
jet's climb). Its height follows the ground by position alone. So the lead
covered `x` and `z` and steered at the height the walker stood at: the
missile met a climber's line under him and a descender's over him. `RULE`
111's damping (ADR 0226; the pull times 0.35 in the last second, pitch and yaw
alike) then weakens the late correction, which is all pitch, so Enhanced as
built was worse on a slope than Classic's plain pursuit.

The diagnosis (lane d-seeker, `<lane-notes>\wr4-d-seeker.md`, a
transcription of the seeker: a missile at 100 units a tick launched level with
the target's feet from 400 m, a 35-degree plane, a walker at 4 / 6 / 8 units a
tick, the body about 11.5 m tall): Enhanced missed by 5.2 / 8.0 / 11.2 m
uphill and 5.1 / 7.7 / 10.3 m downhill; with the ground's rise in the lead
0.6 to 1.6 m; **Classic's pursuit lags 2.6 / 3.7 / 4.8 m uphill and 3.0 /
4.5 / 6.3 m downhill**, the original's own (it lags a crossing target the same
way); on the flat every row 0.1 to 0.9 m. At 20 degrees Enhanced as built
missed 2.7 to 5.4 m, Classic 1.3 to 3.1. The owner's recorded flight
(`fleet-e-mou1scn1-20261206-204134`, replayed 193 of 193) holds no slope miss:
its slope shots were at 16 degrees or close in, and the shots that fell short
of the Vindicator met the hill in the way, not the seeker.

## Decision

`Rules::lead_rise` (`LeadRise::{Level, Ground}`), **Level in Classic's
column, Ground in Enhanced's**; `mercs_sim::lead_rise`,
`MissionRuntime::lead_rise`, read by `MissionRuntime::lead_velocity`, which
`seek_velocity` returns for an actor.

**What "Ground" means.** An actor on the ground is led by the rise of the face
it walks on: its horizontal velocity carried along that face,
`-(n.x * v.x + n.z * v.z) / n.y`, `n` the upward unit normal
`SupportSurface::normal_at` answers at `MechState::support_query` (the face
the drive's slope pull, `RULE` 99, reads; a placed polygon or the relief's
triangle; nothing on a level face). The rise is held to the steepest descent
the ground-follow band follows (`walk_off::steepest_followed`, 45 degrees)
times the horizontal speed, so a steep face caught in the band never leads a
walker by more than his own pace. **Not the change of his position over the
last update**: a step up a kerb or a ledge would read as a climb as fast as
the kerb is tall, multiplied by the whole time to go.

**On the ground** (`lead_rise::on_the_ground`): supported, the vertical
velocity the snap's zero, not a flyer (a craft stands on the air over its
ground; the slope pull excludes it the same way) and not a craft whose class
sets its height (raw classes 2 and 8, `actor_rest::height_pinned`). A Mech
walking, standing or skating after a landing; a tank or any vehicle on the
integrated rule, which is the same code path and the same fault. A Mech in
the air (jumping, falling, a lifting jet's climb the snap keeps under ADR
0124), a flyer and a pinned craft keep their integration's vertical velocity,
which is real.

**Who reads it.** Every guided shot the runtime steers under `RULE` 100: the
player's, an AI's at him, another pilot's on the server. **A net game's
client** leads its drawn copies of others' missiles through the same
`seek_velocity` (`net_shots::seek_of`); there a puppet's velocity is the
wire's, the server's measure of its position's change over a step, so a
walker's already carries his climb and is not standing on the copy's ground:
the copy leads by it under either rule, as the server leads by the rise. The
wire and the protocol are unchanged; the rule travels in the welcome's
ruleset. **The Enhanced HUD's lead marker** (`Client::lead_screen`, drawing
only, for the selected unguided weapon) read the same triple and drew the
point a walker's height under or over where he would be; it now draws by
`lead_velocity` too.

**Classic.** Its seeker is pursuit (`MissileLead::Pursuit`): `seek_velocity`
is never asked, and the rule has nothing to change. Its lag on a slope is the
original's, as its lag on a crossing target is, and is left (the owner: "if it
needs a fix, we'll fix that too": it does not need one to match the original;
it is listed below for his word).

## The flown case (in the runtime, `mercs-sim`'s `a_guided_missile_meets_a_walker_on_a_slope_under_rule_115`)

The player walking a 35-degree plane of placed polygons (the support's and a
shot's), measured as an 11.5 m body; held at a throttle until settled; an
LRM 20's shot (100 units a tick, 724 ticks of life) launched 400 m back along
the fall line, level with his feet, carrying his handle; the runtime's own
step under each preset's missile columns (aim, let-go, lead, agility). The
miss is the closest approach to the body's middle; a missile that ends on the
body comes within about 2.5 to 4 m of it (the box's face).

| walk | pace (units a tick) | Enhanced before | **Enhanced, RULE 115** | Classic |
| --- | --- | --- | --- | --- |
| uphill, away | 3.8 | 6.2 m, 5.6 under; clips the feet | **2.9 m, on the body** | 3.2 m, on the body |
| uphill, away | 6.3 | 10.6 m, 9.3 under; the slope | **3.0 m, on the body** | 4.3 m, on the body |
| uphill, away | 8.9 | 17.9 m, 13.6 under; the slope | **3.1 m, on the body** | 5.6 m, on the body |
| downhill, toward | 6.3 | 7.8 m, 7.8 over; the slope behind | **2.7 m, on the body** | 6.5 m, 6.4 over; the slope |
| downhill, toward | 8.8 | 11.1 m, 11.1 over; the slope behind | **3.5 m, on the body** | 8.7 m, 8.5 over; the slope |
| downhill, toward | 11.3 | 14.5 m, 14.4 over; the slope behind | **3.9 m, on the body** | 11.0 m, 10.9 over; the slope |
| level | 5.0 to 10.1 | 2.6 to 3.2 m, on the body | **the same to the bit** | 3.3 to 3.9 m, on the body |

Classic with the rule forced on flies every tick of every row the same to
the bit. `seek_velocity`'s `y` for the player held at 6 units a tick on the
plane: 0 before (both ways), **+4.20 up and -4.20 down** after, 0 across the
plane and on the level (`a_walkers_lead_takes_the_grounds_rise_under_rule_115`).
A jumping target: every tick in the air its lead is the same under either
rule, and a missile at a walker jumping on the level flies the same to the
bit (`a_jumping_target_is_led_as_before_under_rule_115`).

**Classic's downhill row is the original's pursuit overshooting**, the missile
ending on the slope behind a descender walking toward it from 6 units a tick
(6.5 to 11 m over); uphill it still reaches the climber. That is both builds'
seeker and is not this rule's to change.

## The other readers of the velocity

- **The AI's gun aim reads no velocity at all.** `aim_and_fire_at` aims the
  torso at the target's centre mass where it stands now (under Enhanced's
  closing aim, an error that closes on it); the original's AI lead routine
  `0x10005CAA` is ported only as `mercs_sim::lead::predict`, which only the
  client's HUD marker calls. So in this build an AI's direct fire has no
  lead in either preset, horizontal or vertical (**corrected 2026-12-07**:
  that is this project's gap, not the original's; the original's AI pilots
  of records 6 and 8 lead through `0x100053AF`, which `RULE` 118 recovers in
  both presets, ADR 0240; every other pilot's fire has none, in the original
  too), and the slope adds nothing of its own: a
  shot at a walker climbing a 35-degree slope away from it at 6 units a tick
  from 400 m passes under him by his rise over its flight, `4.2 * R / (c - 6)`:
  **PPC (88 a tick) about 20 m, Gauss (150) 11.7 m, autocannon (240) 7.2 m,
  lasers (280) 6.1 m**, against 29, 16.7, 10.3 and 8.8 m across the line for
  the same walker crossing it (computed from the speeds, not flown). Left as
  it is: not this rule's (the brief: do not widen it).
- **The AI's guided missiles** are steered by the pool as the player's are,
  so they take the rule (an AI's LRMs at a player walking a slope).
- **The HUD's lead marker** had the same gap and is mended under the rule
  (above): for the same walker at 400 m the marker drew the point **20.5 m
  (PPC), 11.7 m (Gauss), 7.2 m (autocannon) or 6.1 m (lasers)** under where
  his body would be; now at it (computed by `lead::predict`'s formula).

## Consequences

- Classic, every recording made before `RULE` 115 and `MERCS_LEAD_RISE=level`
  keep the integration's velocity. `MERCS_LEAD_RISE=ground` in Classic makes
  the flight Custom and changes nothing a Classic seeker does (pursuit reads
  no velocity) but the HUD's marker, which Classic's HUD does not draw.
- The 11 standard replays decode `RULE` 115 as level and replay as flown, the
  soak's fingerprint unchanged (`0x59a0704d2ca632d2`).
- A Mech walking across a slope is led as before (the rise across a face is
  nothing); one standing still on a slope is not led at all.
- Not measured: a flight by the owner; a vehicle on a slope in the runtime
  (the same code path, not flown here); the relief's triangles (the flown
  case stands on placed polygons; `normal_at` answers the relief's triangle
  the same way, the slope pull's tests cover it); a net game's drawn copies
  against the server's in a real match (the client test poses a climbing
  puppet only).
