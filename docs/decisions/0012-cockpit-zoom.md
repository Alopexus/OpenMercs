# ADR 0012: The cockpit zoom is an enhancement, and there is nothing to recover

- Status: Accepted
- Date: 2026-09-06
- Relates to [ADR 0007](0007-classic-numerical-behaviour.md), which draws the
  line this one stands on: what the original does is reproduced, and what it
  does not do is labelled where it is added.
- Relates to [ADR 0011](0011-sound-device.md), the project's first deliberate
  departure from a recovered law. This is a different kind: not a departure
  from a law, but a behaviour where the original has none.

## The canopy comes with the zoom — amended 2026-09-06

The decision below was built with the world magnified and the **cockpit's own
pass left at the unmagnified field**, so the effect was "a gunsight looking
through a canopy rather than the canopy growing". The owner flew it and asked
for the opposite: the canopy should scale with the zoom.

That is their call to make — this whole feature is ours, so there is no law to
weigh against — and it is also the more coherent picture. The canopy is
geometry wrapped around the eye; drawing it through a different field from the
world it frames means the two disagree about where a panel edge falls against
what is behind it. The cockpit pass now takes `Client::fov_y(view)`, the same
field the world was drawn through, so one narrowing magnifies both.

The paragraph in *Decision* below that says the structure keeps the
unmagnified field no longer holds; everything else in this document does.

## Context

The project owner asked for a cockpit zoom on `Z`, with `CTRL+z` to return,
remembering it from the original. The keys were then read out of the shipped
`GAMEKEY.MAP` and the action table at `0x10095148`, and the memory is half
right in a way worth recording:

- **`CTRL+z` is** the original's `COCKPIT_RESET_ZOOM` (action 46, handler
  `0x10026E3F`). The binding is real.
- **Its handler sets `[0x100A7B70]` and nothing reads it.** That byte sits past
  the command block's request run, in the part the camera reads as globals, and
  the sweep for its consumers found only the write — unlike the four request
  bytes that looked write-only for the same reason and turned out not to be
  (see [the player's command block](../behavior/player-command-block.md)).
- **`COCKPIT_ZOOM_IN` (44) and `COCKPIT_ZOOM_OUT` (45) are not handled at
  all.** Both resolve through the byte-index table to case 105, which is the
  action switch's **default** arm at `0x10027640`, and the shipped map binds
  neither key.

So there is no cockpit zoom in this build. Whatever the owner remembers, it is
not in `mercsw.dll` — a different release, a different game, or a memory of the
key rather than of the effect. Reproducing it is not an option, because there
is nothing to reproduce.

That leaves two honest choices: bind the keys to nothing and say why, or build
a zoom and say that it is ours. A gunsight magnifier is the kind of thing a
pilot asks for and the kind of thing that, once built, a later reader will
assume was measured — which is exactly the failure ADR 0007 exists to prevent.

## Decision

**The cockpit zoom is built, and it is labelled an enhancement everywhere it
appears.**

- **`Z` steps the magnification and wraps; `SHIFT+Z` returns it to `1`.** The
  reset takes shift rather than control because Ctrl is this client's fire
  key — the same collision that already put `RESET_TARGETTING` on `SHIFT+t`.
  The original's binding is recorded in the behaviour document; the client's
  is a consequence of the client's own controls.
- **The magnifications are a named constant, `COCKPIT_ZOOM_STEPS`, and its
  doc comment says they are invented.** `1`, `2`, `4`, `8`. They carry no
  address, because there is no address to carry. A constant in this project
  that has no citation is either a stand-in or an enhancement, and this one
  says which.
- **It applies to the cockpit view alone**, and to the world rather than to the
  cockpit's structure. The structure is drawn in its own pass, wrapped around
  the eye; magnifying it would enlarge the canopy rather than what is seen
  through it. The world's projection and the node cull take the same magnified
  field, so what is culled is what is shown, which is the invariant
  `FOV_Y_RADIANS` already carries.
- **Nothing of it reaches `mercs-sim`.** It is a camera parameter in
  `mercs-client`, so the simulation cannot see it, the soak cannot move on it,
  and no recovered rule is asked to accommodate it.

## Consequences

The client gains a zoom the original does not have. A later session reading
`COCKPIT_ZOOM_STEPS`, the key handler's comment, or this document will find the
same three sentences: the key is the original's, the behaviour is not, and the
figures were chosen.

The risk this accepts is the one every enhancement accepts — that a flight
report describing the zoom will be read as a report about the original. The
mitigation is the label, in all three places, and the fact that the whole
feature is four lines and one constant: if the owner would rather the client
were bare here, removing it is a smaller change than this document.

**`[0x100A7B70]` stays recorded as genuinely write-only**, which is now a
narrow claim rather than a broad one: the four bytes beside it that carried the
same description turned out to have readers reached through `mech[+0x4C]`, and
this one was re-checked against that discovery rather than inherited from the
sweep that missed them.
