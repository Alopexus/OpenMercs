# The Pegasus seat and its sideways drive

Tester feedback item 30 (`docs/PLAN_TESTER_FEEDBACK_03_2026-12-17.md`, *30 ·
Strafing in the Pegasus*). `sig2scn1` ("Freedom Fight", SIG2CAM1 and SIG5CAM1)
authors its own player seat, a ZEU-6S **Pegasus** hovertank (`pegasus` /
`peg00std`), and co-op seats the other players in more of them (ADR 0222).

## The seat as it is (30a, measured)

Measured by `mercs-session`'s archive instrument
`tests/pegasus_strafe.rs::the_pegasus_seat_as_it_is` (feature
`instruments`), flying the scene's own seat with nothing shooting it, after
the reactor is up. The numbers are the same under Classic and Enhanced.

| Quantity | Value |
| --- | --- |
| Actor class | 1, the Mech class: `PEGASUS` authors class 1 (`non-mech-movement-classes.md`), so it runs the Mech's movement law through `MechState` and nothing in the simulation knows it hovers |
| Tonnage, movement | 35 t, serialized movement 8 |
| Torso pan limit (`MGEO`) | **0 degrees**: it has no torso to twist |
| Collision radius, vertical extent | 600 and 197 units (1 m is 100 units) |
| Top speed, full throttle | 16.48 units a tick: 2,982 u/s, **29.8 m/s, 107 km/h**; 90 % of it 266 ticks (1.47 s) after the throttle opens (the throttle's ramp, then the drive's 90.5-tick response) |
| Full reverse | 8.24 units a tick, 14.9 m/s: half, as every Mech |
| Turn, A or D held | **90 degrees a second**, the class-1 yaw envelope, at rest (68.5 degrees in the first second, the yaw ramp) and at a run alike |
| Drift through a held turn at full throttle | the velocity trails the heading by **37.7 degrees** (10.27 along, 7.95 outward, units a tick): the drive's 0.5 s lag (`movement::classic_drive_acceleration`) |
| Sideways motion otherwise | none: 0.0000 units a tick across the heading at a straight run. There is no sideways drive in the simulation's input |

**Turn and torso pan on a chassis with no torso.** `turn` (A and D, the pad's
left stick across, a bound stick's twist) turns the hull at 90 degrees a
second. A torso pan input does nothing: the controller scales the pan axis
by the chassis's limit, so a full pan asks for 0 degrees, and the simulation
clamps its target to the limit as well; the pan ramp's target and current
stay 0 and the torso's heading is the hull's.

**What the camera and the HUD do with the pan.** The client's aim
(`main.rs`'s `Aim`) clamps the held pan to the limit, so the mouse's
horizontal, the keypad's 4 and 6 and the pad's right stick across move
nothing on the Pegasus today; the mouse's vertical still tilts. The cockpit
camera and the torso's aim are the hull's heading plus the pan ramp's
current value (`Client::view_subject`'s `torso_heading_degrees`, the eye
carried with the pan), so in the Pegasus the view is always the hull's. The
HUD's torso twist (`mercs_app::hud`'s `torso_twist_degrees`, the pan ramp's
current) reads 0.

So in the seat as it is, the look controls are dead across, and A and D are
the only way to turn.

## The sideways drive (30b, `RULE` 143, ADR 0283)

Enhanced's column; Classic has none, and every recording made before `RULE` 143 replays none. The law is
`mercs_sim::hover_strafe` and the drive in `MechState::step_over_sloped_support`; ADR 0283 has it whole.

- **Who.** A pilot seated in a hovercraft (`PEGASUS`, `SAVANNA`, `VEHICLEI`; `sig2scn1` seats the
  first, and a co-op player lent a Mech the second, ADR 0332), armed at
  `install_world` for single player, a co-op host, a net game's server and each client's prediction. No AI actor.
- **What.** `strafe`, a signed demand (left positive), builds a sideways command along the pilot's left to
  `side_share` of the full-throttle forward speed over `build_ticks`, and decays at the same rate. The drive
  carries the velocity to the forward command plus the sideways one, the sum held to `total_share` of full, over
  the forward drive's own 90.5-tick response. The heading is untouched. With the sideways command at zero the
  drive is the original's, bit for bit.
- **Walls, slopes, water.** The support at the landed point, the collision sweep and water read the velocity and
  position the drive leaves, whichever way it points; the sideways command takes the slope pull along its own
  direction as the forward command does along the heading. Water acts on this seat by its position (cooling),
  not by its direction of travel, so a strafe over water meets what a forward run does.

### The lever, and the owner's numbers

The owner flew the committed values on `sig2scn1` on 2026-12-18 and kept them as they are, with keypad 4 and 6 as the keys' turn. The table's "stand-in" column is those values.

| Variable | Means | Stand-in |
| --- | --- | --- |
| `MERCS_STRAFE_SPEED` | sideways top speed, a share of the full-throttle forward speed | `0.5` (8.24 units a tick, 14.9 m/s in the Pegasus) |
| `MERCS_STRAFE_BUILD` | seconds for the sideways command to build from rest to full, and to decay | `0.2486` (45 ticks, the throttle's ramp) |
| `MERCS_STRAFE_TOTAL` | forward and sideways together, a share of the full-throttle forward speed | `1.0` |
| `MERCS_HOVER_STRAFE` | the rule itself: `off`/`classic` none, `strafe`/`on` the drive | the column's |

Read once as a single-player mission is built (`mercs_session::levers::strafe_tuning_from`); a net game seals
them and flies the stand-ins. Not saved and not recorded: a recording flown with one set replays as flown only
with it set again. The client logs what it flies: `hover strafe: Strafe, pilots armed [0] ...`.

### Measured with the stand-ins (`mercs-session` `tests/hover_strafe.rs`, `sig2scn1`)

- A held, from rest: 8.216 units a tick to the pilot's left, 0.0000 along the heading, the heading unchanged to
  the bit; 90 % of the sideways top 231 ticks (1.28 s) after the key. Let go: 0.025 after three seconds. D: -8.216.
- W and D together: 14.736 along, 7.369 to the right, 16.476 in all against the total's 16.483.
- W alone: the forward run of the audit, unchanged.
- Into the canyon's wall from the spawn (heading 0): driving stopped 17.7 m on, strafing into it stopped at the
  same 17.7 m, the hull's heading unchanged.
- Classic, and Enhanced as a recording from `RULE` 142 replays it: a held strafe steps bit for bit as none.

### The controls (the client, that seat only)

`A` and `D` strafe and the pad's left stick across strafes; the look controls turn the hull (the mouse's
horizontal, keypad 4 and 6, the pad's right stick, a bound device's pan, the touch look area), as far as they
would have panned, at up to 90 degrees a second (`HullTurn`); `W`, `S`, the throttle keys and reverse drive as
before. `SPACE` with `A` or `D` is still the side jets. Keypad 4 and 6 are the keys' way to turn. The controls
page says so under *Movement and look*; the message bar says so in the cockpit's first seconds.

## Its jet, and the other bodies without leg sections

The archive's own spawns fit jets to three bodies with no part tagged as a leg: `PEGASUS`, `VEHICLEI` (the hover
truck, on `mcc1scn1`, `iva2scn1`, `iva4scn1` and `sig2scn1`) and `BODYARMR` (the Elementals, on `lut1scn1`, `lut4scn1`,
`wol3scn1` and `wol5scn1`).

`PEG00STD` authors jump 1 and movement 8. One jump jet pushes at 0.1184 x 1 / 8 = 0.0148 units a tick a tick and
`sig2scn1`'s gravity pulls at 0.0237, so the Pegasus **never leaves the ground**: held for 3.5 s straight up it stayed
at 0; held forward it slid, to 9.2 units a tick.

It authors its legs' fire origins all the same, at (-63, 71, -426) and (63, 71, -426): low under the stern, behind
the skirt (whose foot is at 55; the hull runs from 55 to 363 and 530 either way). The original's jet card (effect
`0x19`) stands there, and Classic draws it. Enhanced's two flames stood on `PS1_WHIP`, the whip aerial, 443 up beside
the turret: a Mech's jets are put on the back of the highest part tagged centre torso, which on this hull is the
aerial. It was `BA1WINSH`, the visor, on an Elemental and `VI1CARGO`, the cargo box, on the hover truck.

Now (`atmospherics.rs`, `section_marks`) such a body's flames stand at its authored leg origins, carried by its
largest part: under the Pegasus's stern, and on an Elemental's back at (-14, 144, -31) and (13, 144, -31).
`VEHICLEI` authors none and has them low on its stern. A hovercraft's point straight back, since a flame pointed down
from there would be in the ground, and its smoke leaves from between them; an Elemental's point down and back as a
Mech's do.
