# The message bar

Status: the two slots, the poster's eviction rule, the durations and
priorities every caller uses, the layout and the draw confirmed; the fade the
`MSLIDE` art implies is not read

## Source identity

- Simulation module: `mercsw.dll`
- SHA-256:
  `0E3D7CCCB004EB7DC9FF8F6E9935AE1A9A71DEE3A69E52DBFD1CF42543662376`
- The poster: `0x10042D4E`
- The draw: `0x10042EBF`, called once a frame from `0x1001C1C8`
- The layout: `0x10042BD0`, called once from `0x1005B82A`
- The slot table: `0x1009C668`, two records of `0x24`
- Evidence type: `static`, plus archive inspection of `SHP` and `FONT`

Addresses apply only to the exact module hash above.

## Why nothing had found it

Four of this project's documents recorded the bar as unbuilt with the note
that *no blit of `MBAR`, `MSGBAR` or `MSLIDE` was found*. The search was for
the wrong thing: nothing in the module names a shape by string. The bar's
sprite is **`slot[+0x18] + [0x100E2968]`** — a base identifier of `0x34`, 52,
plus the resolution index — exactly the indirection every other HUD shape uses,
and 52 is `MSGBAR` in the archive's `SHP` symbols. The three consecutive
identifiers are the usual triple: `MSGBAR`, `MSGBAR6`, `MSGBARK`.

`MSGBKGD` (55) and `MSLIDE` (58) are authored and **not** fetched by this
path. Whatever uses them is not this.

## The slots

Two, and the loops that walk them stop at 2 (`0x10042E2A`, `0x10042ED7`). The
table at `0x1009C668` is statically initialised:

| Offset | Slot 0 | Slot 1 | Meaning |
| ---: | ---: | ---: | --- |
| `+0x00` | `0x10200540` | `0x10200440` | the text buffer |
| `+0x04` | `0x28F` | `0x28F` | the text's x across the bar, 16.16 |
| `+0x08` | 0 | 0 | the text's y, computed by the layout |
| `+0x0C` | 0 | 0 | live |
| `+0x10` | 0 | 0 | priority |
| `+0x14` | 1 | 1 | the `FONT` identifier — `BASE6X7` |
| `+0x18` | `0x34` | `0x34` | the `SHP` identifier — `MSGBAR` |
| `+0x1C` | 0 | 0 | the absolute tick it comes down on |
| `+0x20` | `0x1009C638` | `0x1009C650` | its rectangle |

Both rectangles open as the whole screen in normalised 16.16 — parent
`0x1025F060`, `(0, 0)`–`(1.0, 1.0)`.

## Posting

`0x10042D4E(text, font, duration, priority)`, answering whether the bar took
it. **Which slot is three rules in order:**

1. **A free slot wins outright** — `0x10042D87` tests `+0x0C` and the scan
   stops on the first clear one.
2. Otherwise only a slot whose priority is **not greater** than the new line's
   can be taken (`0x10042DB1`), and among those the **lowest** priority
   (`0x10042DC2`, against a ceiling of `0x29A`).
3. On a tie, the one with the **latest expiry** (`0x10042E0A`) — the line that
   would otherwise hold the bar longest.

A post that finds no slot is **dropped**. Nothing queues behind the bar.

The text is `strncpy`'d at `0xFF` bytes with the terminator forced
(`0x10042E58`–`0x10042E75`), the expiry is the clock plus the duration
(`0x10042E8F`), and a `font` argument of zero or less becomes `1`
(`0x10042EAE`).

### What every caller posts at

| Caller | Text | Duration | Priority |
| --- | --- | ---: | ---: |
| The computer's committer, `0x1001037A` and `0x1001054E` | the line's joined words | `0x712`, 10 s | `0x32` |
| The ending, `0x10026441` and `0x100264C9` | *Exiting Mission Area...* | `0x1536`, 30 s | `0x64` |
| The viewpoint hold, `0x1002656A` | *Press SPACEBAR to advance viewpoint, or CTRL-Q to exit.* | `0x58610` | `0x64` |
| The resource cache's failure arm, `0x100145D3` and `0x100145EB` | a diagnostic | `0x712` | `0x64` |
| The network's receive loop, `0x100208AB` and `0x10020B67` (a player left) | *'%s' exited the game.* | `0x712` | `0x50` |
| The network's `DA` handler, `0x10021376` | a remote Mech destroyed or resurrected | `0x712` | `0x50` |

**Higher is stronger.** A banner at `0x64` takes a slot a voice line at `0x32`
is holding; a voice line arriving at a bar holding two banners is dropped
outright.

**The ending shows both banners at once.** *Exiting Mission Area...* is posted
for thirty seconds and the mission is over two seconds later, so the viewpoint
line lands on the other slot rather than replacing it.

## The layout, from the sprite's own size

`0x10042BD0`, once, per slot:

```text
0x1004A7A0(screen, rect, rect)      /* the normalised rect into pixels */
sprite = fetch(SHP, slot[+0x18] + resolution)
0x1004AE02(rect, rect, sprite, 0)   /* shrink about the centre to the sprite */
d  = (slot == 0) ? -1 : +1
dx = -rect.x0
dy = d * rect.y0
rect += (dx, dy)                    /* both corners */
0x1004AA30(rect, slot[+4], slot[+4])          /* x = width * 0x28F >> 16 */
font = fetch(FONT, slot[+0x14] + resolution)
slot[+8] = ((rect.y1 - rect.y0 + 1) - height(font)) / 2
```

`0x1004AE02` divides the sprite's size by the rectangle's in 16.16
(`0x1002A160`) and hands the ratio to `0x1004ACE5`, which scales the rectangle
**about its own centre**. So the rectangle becomes the sprite's size, centred
on the frame; the translation then puts its left edge at `x = 0` and slot `0`'s
**top** at the top of the frame, slot `1`'s **bottom** at the bottom.

`MSGBAR` is **640×30** in the 640-wide variant — the full frame width — so the
bar is a full-width plate thirty pixels deep at each edge.

**And "the sprite's width" and "the frame's width" are the same thing in the
original**, because its display is always one of the three authored sizes.
They are not the same in a window this project can open: magnifying the art by
the height-driven scale leaves the plate ending short of the right edge — 88%
of the way across a 957×635 window, which is what the first flight showed. The
plate is stretched to the frame's width instead, and that is the one host
choice in this document.

The text sits `0x28F` of the bar's width in, which is **one per cent**, and
vertically centred on the plate.

## The draw

`0x10042EBF`, once a frame from `0x1001C1C8`. Per slot, when `+0x0C` is set:

- past its expiry (`0x10042F08`, `jge`) → clear `+0x0C` and draw nothing;
- otherwise fetch the font and the sprite, `0x1007DFD9(rect, sprite, 0, 0, 0)`
  to blit the plate, then `0x1007FBE4(rect, x, y, font, text, 0x10250C00)` for
  the words.

**It is not part of a draw set.** `0x100176CB` picks the HUD's set by the
player's lifecycle and this is not in any of them, which is why a line the
mission's ending posts is still on screen when the HUD itself has gone dark
for a dead Mech.

## What this project builds

`mercs_sim::message_bar` is the two slots, the eviction rule and the expiry.
`MissionRuntime::post_message` puts the computer's joined words on it beside
the clips it already asked for — the half this project queued and never drew —
and [`crate::mission_end`] posts the two banners. `mercs_render`'s
`hud_original::message_bar` draws it, before the lifecycle gates, from
`MSGBAR` at base 52 and the font the HUD already loads. **One line is the
client's own** (2026-09-08): when the hardware renderer's probe refuses
and the client flies the software rasteriser, `mercs-client` posts that
fact at the voice priority for the voice duration
(`post_renderer_fallback`), so a flight report can name its backend; the
reason stays on the console. At `0x32` a banner still takes the slot over
it and a bar two banners hold drops it, as the rules above have it.

**A net game's client steps its copy's bar itself** (ADR 0131,
2026-11-03): the copy is presented, not stepped, so `MissionRuntime::step`
never took its lines down, and *'Bot1' exited the game.* stayed for the
rest of a match. `NetPlay::present` now steps it at the copy's clock each
frame; the match's end and result hold it for the ending banner's thirty
seconds, past the window's ten-second hold.

Two things are read and not built:

- **The ending's voice flush.** `[0x100A7088]` is spent at `0x100263AE` on
  `0x100105C5(1)`, which advances the *computer's voice queue* rather than the
  bar. This project has no such queue — the clips go straight to the device —
  so what it does here is take the voice lines off the bar.
- **`MSGBKGD` and `MSLIDE`**, which are authored and reached by nothing this
  document traced.
