# ADR 0333: The view in a headset darkens at a wall, not before it, and the head is recentred on unpausing

- Status: **built, not tried in a headset** (2026-12-23). Presentation only: no `RULE`, no protocol, no save change,
  nothing the simulation or a recording reads. It replaces the lean volume and the boundary fade of
  [ADR 0046](0046-vr-through-openxr.md), sections 10 and 13.
- Both presets, wherever a remade cockpit is drawn. The archive's own cockpit shell is still not measured: there the
  head moves freely and the view never darkens.

## Context

Players on an Oculus Rift S found the view dark in the Commando with the head at rest, and clear when they looked down
at the console.

The room about the eye was a box kept 10 cm clear of every triangle of the cockpit's package, and the view went dark
with the head's distance outside it: half at 5 cm, black at 10. Two faults met there.

**Triangles of no width.** The Commando's package holds 266 triangles in one line, 10.0 cm behind the eye and 10.2 to
16.5 cm over it, each of them zero wide. They draw nothing. They left the head 0.0 cm to rise, so 5 cm over the
place it was recentred at was half dark. The Centurion's, the Jenner's and the Javelin's packages have the same kind of
line behind the seat: 3.5 cm of room to the back, where the real faces leave 20.

**The place it was recentred at.** The reference was the first pose the runtime located, whether or not the headset was
on yet, and a recentre took the eyes' place as it was. A head bent 40 degrees down to find keypad 5 has its eyes 7 cm
lower and 3 cm further ahead by the neck's turn alone. Upright again, it stood above and behind its reference.

And 10 cm of clearance is too much for ordinary movement by itself. With those triangles left out, it still gave the
Javelin 8.5 cm ahead and the Panther 11.

## Decision

**A triangle narrower than 0.1 mm is not a face** (`vr_head::FACE_WIDTH`).

**The room is the box about the eye with no face in it** (`LeanVolume::measure`). It starts 10 cm each way, grows first
to what ordinary movement takes, and then on, the side with least first, until each side meets a face or 70 cm.

**What is held inside it is what could be cut**: each eye with its near rectangle, 2 cm ahead of it, as the head is
turned, 5 mm off the faces. So no eye sees inside a wall, and the view follows the head to within about 3 cm of a face
ahead. A package whose eye is nearer than 10 cm to a face starts with a smaller box, down to none, and the view then
stays at the eye. Before, such a cockpit's lean was free, walls and all.

**The view darkens with how far the head's own eyes are past that box**, and never within ordinary seated movement:
10 cm to each side, up, down and back, 15 ahead (`ORDINARY`). Past both it is half dark at 5 cm and black at 10, as
before. The two were weighed against each other: the eyes' distance alone would still darken a cockpit with a strut
close by for a head that is only sitting up, and a least room alone would put the eyes in the strut.

**The first reference waits for the headset.** The first pose located is taken at once, so there is something to draw
against, and again when the runtime tracks both the head's place and its turn and the head has kept within 2 cm and 4
degrees for half a second. Five seconds end the wait. Every other recentre takes the first tracked pose, or the one
there is after a second.

**Every recentre takes the upright head's place** (`reference_of`): the eyes turned back about a neck 7.5 cm under them
and 8 behind, the figure the neck models of headsets without position tracking use. The heading is the head's, as it
was.

**Unpausing recentres the head** (`Recentre::Resume`): closing the mission menu that paused, at the first pose located
after it, so the step falls on the frame the menu goes. The mission menu is the one pause a player has. The end of a
played scene, which also holds the mission, asks nothing. The heading is taken only if the head looks within 45
degrees of ahead; a head looking further aside keeps the heading it had.

**So does putting the headset back on** (`Recentre::PutOn`), once the head has settled. The session leaves the runtime's
`VISIBLE` and `FOCUSED` states when the headset comes off. The runtime's own menu takes the focus and leaves the
session visible, so it is not taken for that. A runtime that keeps the session visible with the headset off is not
noticed.

`MERCS_VR_RECENTRE_ON_RESUME=on|off`, on by default, is the switch for both.

**The log answers the next report by itself.** It gives the room on each side when a flight first draws its cockpit, and
the first time in a flight that the view goes half dark: the side, how far the head is from its reference, how far an eye
is past the face, and when and why the reference was taken.

## Consequences

| Cockpit | Room before: up, ahead, back (cm) | Faces now: up, ahead, back (cm) |
| --- | --- | --- |
| Commando | 0.0, 24.0, 20.0 | 26.5, 25.0, 30.0 |
| Centurion | 17.0, 13.5, 3.5 | 27.0, 23.5, 30.0 |
| Jenner | 12.5, 12.0, 3.5 | 22.5, 22.0, 30.0 |
| Javelin | 17.0, 8.5, 3.5 | 27.0, 18.5, 31.0 |
| Panther | 19.0, 11.0, 20.0 | 29.0, 21.0, 30.0 |
| Catapult | 30.0, 30.0, 20.0 | 40.0, 40.0, 30.0 |

The first column was already 10 cm short of the faces; the second is to them.

In all 18 packages the view follows the whole of ordinary movement and nothing in it is dark.
`vr_head`'s `ordinary_movement_is_clear_in_every_cockpit` holds every package to that, those not made yet included: a
new cockpit with a face inside ordinary movement passes with the view held there, and one that darkens or shows the
inside of a wall fails.

The view now comes nearer to a surface the player leans at than it did: about 3 cm from the dash, where it stopped 7
short. That is the price of following a head for 15 cm in the Javelin.
