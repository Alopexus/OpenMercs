# ADR 0231: The lance's radial command overlay (Enhanced)

- Status: **Proposed** (2026-12-05, lane `radial`, branch `fleet/radial` from `72d29639`). Built,
  on by default in Enhanced; unflown. The look's numbers (the ring's radius, the ground's alpha,
  the dead zone, the headset's scale) are levers for the owner to pick from stills and a flight.
  No `RULE`, no protocol: the orders are the Command Computer list's, sent by the same path.
- The plan: design notes, section 3, and the owner's answer ("Radial
  only, and only for enhanced mode. Hold B for the radial."). The look: his Claude Design board,
  `docs/design/radial-command/` (`radial-command-a.md` is the spec this follows).

## Context

The Command Computer (`b`, `STARMATE_MENU`) is the original's list: `COMMAND COMPUTER`, six rows
picked by number (Command All, Points 2 to 5, Change Formation), a point's six orders, Change
Formation's six names. Under the Enhanced HUD the recovered HUD's list was still drawn
(`hud_original::command_computer`, under the Enhanced HUD's layer); in a headset under the
Enhanced HUD **it was not drawn at all** (see *VR*). The pad walked it with the D-pad.

## Decision

**Enhanced only, radial only.** `Client::radial_on` is the Enhanced HUD's switch
(`enhanced_hud::enabled`) and `MERCS_RADIAL` not `off`. Classic's list, its `b` on a press, the
`CTRL+F` keys and the `ALT` shortcuts are untouched; with the radial on, `command_computer_state`
returns none, so the list is not drawn and the pad does not step it.

**The ring's levels are the list's.** The ring showing is `CommandMenu`'s level (the lance is the
root, a point's or Command All's orders, Change Formation's); a pick goes in through
`Client::command_menu_number`, the function the list's number keys call (`radial_command::Pick`,
`Level::number`), so the same orders reach `MissionRuntime::issue_order` and `change_formation`.

**Input** (`radial_command.rs`, `main.rs`):

- `B` down (a repeat is not a press) opens the lance ring, held; `B` up within 0.2 s leaves it
  open in tap mode; after longer, on a second ring the sector under the pointer is sent and on the
  lance ring it closes; in the dead zone nothing is sent. A press of `B` in tap mode closes it.
- The pointer is virtual: the mouse's motion moves it (0.25 px a count, kept within twice the
  dead zone) and not the torso; the sector is the one at its angle past the dead zone (40 px).
- A click (the left button) opens a point's ring, sends on a second ring, or takes BACK; no mouse
  button fires while it is open, and the keys' and buttons' fire groups are held off. `Esc` goes
  back to the lance ring, or closes.
- The second ring is seven sectors, BACK at the angle of the sector the pilot came from.
- The pad: its existing Command Computer binding (View + R3) opens the ring in tap mode; the right
  stick is the pointer (its whole travel twice the dead zone, so half its travel is the dead
  zone's edge); A opens or sends; B goes back or closes. While it is open the D-pad, A, B, Menu,
  the bumpers and the triggers and the right stick do not fly (`radial_command::PAD_BUTTONS`), and
  are swallowed until let go when it closes. No new binding.
- Requests act once: the picks are taken in the window's and the pad's own press edges, and an
  order is one `SimInput`, so the simulation's three steps a frame see it once.

**Unpickable** (unlit, a click or let-go sends nothing): a point nobody stands in; **a destroyed
lancemate (new)**; **Attack and Defend My Target with no target locked (new: NO TARGET)**; a
formation past the ones the mission loaded, or Change Formation with none; with no lancemates,
every sector (NO STAR MATES). What the list did: it offered a destroyed point's row and orders,
and `issue_order` refused each one silently (the death leaves the actor in state 12, which the
walk's refusals skip); it offered Attack and Defend with nothing locked, and `order_target`
refused them silently, with no report. The radial shows what the runtime already does.

**Drawing.** In the Enhanced HUD after the order mark, and in the headset's status HUD on the
head-locked centre plane (instances no element owns go to the centre), from the board's tokens
and geometry in px on a 1080-line frame scaled by height. Sectors are a new instrument shape,
`SECTOR` (an annular sector with parallel gaps, filled or stroked; CPU `instrument::coverage` and
`instrument.wgsl` alike): a thick arc's round ends cannot draw one, and quads side by side seam a
translucent fill. **Three text sizes** (`radial_command::Size`: 30, 24, 20, rounded at the
frame's height) through the shared glyph atlas, a lit sector changing fill and ink only. The
opening grows the shapes 0.9 to 1 in 0.1 s, the words after. Headset: ground 0.55, strokes 1 px
heavier, glow 12 at 0.35, a heavier rim, the picked sector lifted 6 px, a white spoke.

**Levers**: `MERCS_RADIAL=off` (the list in Enhanced, as before), `MERCS_RADIAL_OUTER` (130 to
170, 146), `MERCS_RADIAL_GROUND` (0 to 0.8; 0.43, 0.55 in the headset), `MERCS_RADIAL_DEAD_ZONE`
(20 to 56, 40), `MERCS_RADIAL_VR_SCALE` (0.75 to 1.5, 1).

**Keys.** `docs/divergences-from-the-original.md`'s key table records `B` held (the radial,
Enhanced) beside the original's `b` on a press (the list, Classic).

## VR

Under the Enhanced HUD a headset draws `enhanced_hud::draw_vr_placed` and nothing of the recovered
HUD (`vr_hud_classic::draw` returns at once under it), and the Enhanced HUD never drew the list:
**the list did not reach the headset under the Enhanced HUD**. Under Classic in a headset it does
(`vr_hud_classic` draws the recovered HUD's state, the list with it) and still does.

## Departures from the board

- The health arc's colour is the lance list's band (`enhanced_hud`'s armour colours: green from
  60 %, yellow from 25 %), as the spec says, not the board's 66 / 34 tokens.
- The pad's button names in the footer are drawn at S (20), not the board's 16, to keep three
  sizes.
- Footer words the board did not draw (tap mode, BACK under the pointer, Command All and Change
  Formation under the pointer) are this lane's, in the board's style.

## Consequences

- A new instrument shape kind (7) in the shader every instrument draw runs; not yet timed on the
  GTX 960.
- `CommandMenu` stays the one source of the level, so `ALT+1..3` open a point's ring (tap mode)
  and the number keys still pick while it is open.
