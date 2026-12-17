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
