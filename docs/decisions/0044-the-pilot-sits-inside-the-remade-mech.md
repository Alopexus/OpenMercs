# ADR 0044: The pilot sits inside the remade Mech

- Status: **Accepted**, 2026-09-27: proposed and answered the same day
  (*The owner's answers*, folded into the decision). Nothing is built; the
  tilt comes first.
- Would amend [ADR 0043](0043-remade-mechs.md)'s section 2, *the
  first-person cockpit stays the archive's*, for the Enhanced ruleset with
  remade Mechs on, and extend its package (section 3) with an interior.
- Would add two keys, which the original does not have (ADR 0019's
  Enhanced group; the keybind rule: record the original binding, here
  none).

## Context

**The owner's requirements** (2026-09-27): two keys to glance out of the
left and right of the cockpit, with the Mech's arms visible when glancing;
and later VR, where the pilot looks round the cockpit freely and sees the
rest of the Mech from inside it.

**Corrected 2026-10-01: the original has a glance**, on keypad 7 and 9,
held, 70 degrees, eased with a 0.2 s time constant, the camera alone
turning ([external-camera.md](../behavior/external-camera.md), *Mode 0:
the glance*). Its keys are in `INPUTW.MAP`, which this ADR did not read;
the paragraph below is kept as it was decided. The glance moved to keypad
7 and 9 at the owner's word the same day (`,` and `.` freed).

**The original has no glance.** The shipped `GAMEKEY.MAP` lists every action
the game binds, and none turns the main view: the nearest are
`TOGGLE_REAR_VIEW` (`F7`) and `TOGGLE_DOWN_VIEW` (`F8`), which show a
rear or a down view in an HUD pane with the player's own model hidden
([hud.md](../behavior/hud.md), *the rear view*, *the down view*).

**What the cockpit view draws today** (measured,
`imports/remake/cockpit1/`, `tra1scn1`, straight ahead): the player's
chassis at detail level 5, the subtree under its cockpit node, flat
palette colour with no shade term
([cockpit.md](../behavior/cockpit.md)). Drawn part by part against a frame
with none, **only the head's shell is ever on screen**: the Commando's
struts and dashboard, 11.8% of the frame; the Catapult's dashboard outline
and a bar across the top, 6 to 10%. The arms, pods, insignia plates and
canopy in the same subtree change no pixel ahead. **The camera stays level
while the shell follows the torso's tilt** (`tilt-sheet.png`): tilted up,
the shell covers most of the frame. The view's share of the tilt is a
stand-in of 0 in the cockpit document, not recovered.

**What the remade Mech gives from the archive's eye** (the simulation keeps
that eye, ADR 0043 section 1), rendered in Blender at a 90-degree field of
view with back faces culled as the engine culls them
(`imports/remake/<chassis>/eye1/`), and measured by rays from the eye:

| | Catapult | Commando |
| --- | --- | --- |
| The eye | in the glass bubble on the head's deck: the deck 40 units below, the glass 66 to 82 above, ahead and left, the hull 46 behind | enclosed by the head: every ray from inside but the floor, 68 below |
| From inside, culled | the deck in camouflage below, the sky through the glass (not drawn from inside) | the floor and floating shards of the head's own inner surfaces |
| Arms at a 90-degree glance, the head left out | only the pods' front corners, at the frame's edge: the pods sit about 40 degrees behind the side | the shoulders and guns, whole |
| Looking down | the deck | the floor; without the head, the arms and hips |

So **the remade head is not an interior**: on the Commando it is a closed
shell that vanishes from inside, and on the Catapult a deck under glass.
**The arms are visible from the eye on the Commando at 90 degrees and on the
Catapult only at about 120 or more.**

## Decision

1. **The cockpit view draws the player's own remade Mech, except the part
   that carries the eye** (the head; its canopy), posed as the chase view
   poses it, with the cockpit pass's near plane and depth slice. The arms
   and legs a glance or a look down meets are then the remade ones, as
   everyone else sees them. Section hiding and thrown parts carry over.
2. **Each remade chassis gets an interior**, a cockpit asset made
   separately to match its head (the remade head has no inside), fitted
   round the eye: a floor, bulkheads, a frame along the glass's edges,
   consoles and a seat under the eye, **from one shared kit, with details
   unique to each chassis** (the same kit, a different cockpit per Mech),
   placed per chassis by a new pipeline stage, and packaged with the chassis (`cockpit.glb` and its
   maps in `assets/remake/<chassis>/`). It replaces the level-5 shell. **The
   glass is drawn from inside too**, as glass. The requirement it must meet:
   **from the eye, every direction reaches an authored surface or the
   outside**, never the inside of the head, so that VR's free look holds.
3. **Two glance keys**: while held, the view turns about the eye **90
   degrees** to that side, eased in and out; one angle for every chassis
   (`MERCS_GLANCE_DEGREES` to tune it in flight). **The HUD stays.**
   **Enhanced only, unless the archive's cockpits hold up under a glance**:
   render them glanced first, and where they do, both rulesets have it.
4. **Classic keeps the archive's cockpit**, and the software device draws
   the archive's, as for the Mechs themselves.
5. **First, the tilt**: **recover** how much of the torso's tilt the
   original's view takes, and measure it in the client against the
   original's pictures. It decides where the frame sits in every view above and is
   the same work with or without the rest.

VR itself is not proposed here; this is what it would stand on.

## The interior works (the owner's requirement, 2026-09-27)

**The enhanced cockpit is diegetic as well as detailed**: richly modelled
and textured surfaces throughout, and **instruments that carry the game's
state**, beside the HUD, which stays (and gets its own enhanced overhaul).
The owner's list, to be planned in full before the interior is built:

- **Displays and indicators mapped to the game**: the radar, the current
  target's view, the HTAL armour status (head, torso, arms, legs), speed, heat
  level, jump jet fuel, on MFDs, dials and indicator lights.
- **Heat**: a red glow through the cockpit when overheating.
- **Power**: every screen goes dark when the Mech shuts down, with a
  power-up sequence as they come back on start-up.
- **Damage**: sparks in the cockpit and visible flicker on the displays on a
  significant hit, recovering after; **once badly damaged** (a part lost,
  criticals hit) the flicker and glitching stay until the Mech is repaired.

**The reference** the owner gave as the gold standard: MechWarrior 5:
Mercenaries' Timber Wolf cockpit (a canopy of struts over a dense console of
lit MFDs, gauges and switches). The screenshot is kept locally, not
committed, as `imports/remake/cockpit-reference/mw5-timber-wolf-goldstar.png`.

The simulation already carries each of these states (heat, the shutdown
and start-up, damage and criticals, jump fuel, the radar and target
panes); the instruments are presentation over them, as the HUD is, and
must not feed back into the simulation.

## What it costs

- A per-chassis stage with a hand check (the interior fitted to each head),
  and a kit to author once.
- The cockpit pass grows from 80 to 214 flat faces to a remade Mech's
  20,000 to 40,000 triangles plus an interior, at the near plane.
- ADR 0043's line that the cockpit is the archive's moves, and its package
  format gains optional files (the validation and the architecture test with
  it).

## The owner's answers

Given 2026-09-27, to the proposal and its six questions. The proposal's
five points: agreed, the tilt "will need to be measured". The questions:

1. **How far a glance turns**: one angle for every chassis, 90 degrees to
   either side (the Catapult's pods then show only at the frame's edge;
   kept, with a lever to tune it). **Changed 2026-10-01 to the original's
   70 degrees and its ease, in both rulesets**, the owner's call once the
   original's glance was read.
2. **Held and eased.**
3. **Enhanced only if the original cockpits do not visibly support it
   well**; if they do, the original's too. **They do** (2026-09-28): glances
   in both rulesets.
4. **A shared kit fitted per head, with individual unique details**: the
   same kit, a unique cockpit per chassis.
5. **The HUD stays** during a glance.
6. **Recover the original's** tilt.

## Build order

1. **The tilt**, recovered from the original and measured in the client.
   **Done 2026-09-27, as two options** (the owner's call after flying a
   build that took the binary's reading and kept the reticle centred):
   Classic keeps the original's level view, the reticle riding the tilt;
   **Enhanced follows the aim, the reticle centred**, the modern way, a
   presentation entry (`ViewPitch`, `RULE` version 10,
   `MERCS_VIEW_PITCH`). The binary's `+0x68` and the owner's knowledge of
   the original are not reconciled ([cockpit.md](../behavior/cockpit.md));
   `imports/remake/cockpit3/view-pitch-options.png`.
2. **The glances** on the archive's cockpit, and the archive's cockpits
   rendered glanced, to settle question 3. **Built 2026-09-27**: `,` and
   `.` held, 90 degrees in 0.3 s with a smoothstep (since 2026-10-01
   keypad 7 and 9, 70 degrees, the original's 0.2 s time constant), stepped with the
   simulation and presentation only (`Client::glance`,
   `ViewSubject::glance_degrees`); the view's pitch fades out toward a
   full side glance. `MERCS_GLANCE_DEGREES`, `MERCS_GLANCE_HOLD`. **In both
   rulesets**: the owner saw the archive's cockpits glanced
   (`imports/remake/glance1/glance-sheet.png`) and kept them in Classic
   (question 3, answered 2026-09-28).
3. **The player's remade Mech in the cockpit view**, the head left out.
   **Built 2026-09-28**: from the cockpit the player's own remade Mech is
   drawn in the world pass (near plane 100, sorted against the world) less
   the parts on the chassis's cockpit node and its glass
   (`cockpit_own_parts`), and the original's cockpit pass keeps only its
   shell while it is (the arms it reaches through the mount nodes are the
   remade Mech's now). **The body rides the camera**: the draw is moved by
   where the walk carries the eye against the camera's eye
   (`Mission::anchor`), as the shell is turned about the eye and never
   shifted. Measured (`MERCS_COCKPIT_TRACE`): standing, the remade eye sits
   0.1 units (Commando) and 0.4 (Catapult) from the camera's; walking,
   unanchored, 67 and 270, the Catapult's stride lifting its body 2.7 m. The
   cost: looking steeply down mid-stride, the legs move against the ground
   rather than the view bobbing. The Commando's arms show in a glance; the
   Catapult's pods sit about 40 degrees behind the side and do not at 90.
   `imports/remake/cockpit-remade2/` (`commando-sheet.png`,
   `catapult-sheet.png`).
4. **The kit and the first interior** (the Commando or the Catapult), then
   one per remade chassis as the roster is remade. **Planned** in
   project notes (2026-09-28): the
   kit and fitting, the interior pipeline, each state's behaviour, a ten-step
   build order and seven questions for the owner.

## Related

- [ADR 0043](0043-remade-mechs.md), [ADR 0022](0022-authored-geometry-for-the-shell.md),
  [ADR 0012](0012-cockpit-zoom.md) (the cockpit zoom), [ADR 0019](0019-the-ruleset-switch.md).
- [cockpit.md](../behavior/cockpit.md), [hud.md](../behavior/hud.md),
  the earlier project notes.
