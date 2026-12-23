# The cockpit HUD

Status: **the element table, its art, its layout and its draw order are
recovered to the instruction; the readouts' arithmetic is recovered where
the readout is built; the radar's contact pass is recovered and its
top-down world render, the six panes' camera views, the start-up and death
draw sets and the altitude tape's consumer are not read.** The message bar
**is** — [message-bar.md](message-bar.md), 2026-09-07; it is fetched by base
identifier like every other shape, which is why a search for a blit naming
`MSGBAR` had found nothing.
Read 2026-09-05 for item 2 of the HUD goal.

## Source identity

- Simulation module: `mercsw.dll`, SHA-256
  `0E3D7CCCB004EB7DC9FF8F6E9935AE1A9A71DEE3A69E52DBFD1CF42543662376`
- Archive: `MW2.PRJ`, SHA-256
  `1F4410C0B80F5AB62BFF64F1919B44E9123D8822365C4E77FD0D10A7FA178985`
- Element constructor `0x10016ED7`; weapon-column builder `0x10016803`;
  gauge geometry `0x1002912C`; layout apply `0x10060920`; per-frame draw
  `0x100176CB`; overlay pass `0x10032F05`; reticle `0x100333E1`; target
  boxes `0x100338D9`, `0x10033594`, `0x10033E92`, `0x100340EF`; compass
  `0x10033A56`, `0x10033CB7`; radar `0x1004F56D`–`0x10050A00`
- `HUDF` loader `0x10024696`; `CPTF` loader `0x100248C1`; resource fetch
  `0x10014554`; sprite blit `0x1007DFD9`; text `0x1007FBE4`; line
  `0x1007D4FB`; filled bar `0x10029FCB`; outline `0x1004AF13`; fill
  `0x1007E639`
- Evidence type: `static`, with a read-only walk of the archive's `HUD`,
  `CPIT`, `SHP`, `FONT` and `PAL` groups

Addresses apply only to the module hash above.

## The whole picture

The HUD is **thirty-four element objects**, built once at mission start,
each with a rectangle in a 320×200 design space, a text origin, a refresh
period and up to four draw callbacks — one per lifecycle state of the
player's Mech. Every frame the control update walks the table and calls
the callback for the current state, then an overlay pass draws the
compass, the reticle and the target boxes over everything, and the radar
draws itself from its own state machine. The art is the archive's `SHP`
group — the `DATABASE.MW2` sprite format, 248 resources in **three
resolution variants** per shape — and its text is the `FONT` group's 6×7
font, in the same three variants. Colours are palette indices: the
mission palette's entries 0–15 and 240–255 are the HUD block.

In Titanium there is no cockpit frame: the `CPTF` record's five cockpit
rectangles are all zero, and the HUD is drawn straight over the 3D view.

## The art

**`SHP` is the sprite format** recorded in [sprite.md](../formats/sprite.md):
signature `1.10`, a frame table, inclusive bounds, row RLE. The frame
header's first packed word is the extent (`right − left`, `bottom − top`, as
`x << 16 | y`) and its second is the **hotspot**, x in the high half
(`RETICLE` is 17×16 with the hotspot at 8,8 and bounds −8..8, so a blit at a
point centres it; the measured relations are in sprite.md). The 248 resources come in threes: a
plain 320×200 shape, a `6` variant for 640×480 and a `K` variant for
1024×768, at consecutive identifiers. `0x1005B5DA` picks the **resolution
index** `[0x100E2968]` (0, 1, 2) as the last row of the table at
`0x1009EEC0` — `(319,199)`, `(639,479)`, `(1023,767)` — that the display
still equals or exceeds; a second index `[0x100E2960]` is forced to 0 for
a display of 400 or fewer columns. Every fetch adds the index to a base
identifier, so a reader that opens `RETICLE` at 640×480 opens `RETICLE6`.

**`FONT` is the font format** in [font.md](../formats/font.md). `BASE6X7`
(1), `BASE6X76` (2) and `BASE6X7K` (3) are the HUD's font by resolution;
`COMP`, `MEDIUM` and `STANDARD` are the shell's. Glyph pixels are `0x0E`
on `0xFF`.

**Text goes through a translation table.** The glyph blit `0x1007FA67`
runs each pixel through `xlat` on the 256-byte record at `0x10250C00`,
skips `0xFF`, and writes the device colour `0x100A4630[t]`. The table is
identity, so a glyph's `0x0E` lands in entry 14 — which is why every
element sets its text colour by writing the byte at **`0x10250C0E`** and
restores `0x0E` after. `0x100A4630` is the 256-entry device colour table,
filled from the palette by the device layer; sprites are blitted through
it directly.

**The HUD palette block.** Sprites use indices 9–15 and 240–254 (the
reticle 13–15, the target corners 9–11, the wireframe 240–253), and text
uses 3, 6, 7, 8, 11, 14 and 15. Over all 122 `PAL` resources entries 0–15
are a fixed ramp of amber (1–3), blue (4–7), red (8–11) and green (12–15)
and 240–255 a grey ramp, in nine near-identical variants (three palettes
are solid black, red and white test blocks). The build takes the mission
palette's own entries.

## The layout resources

**`HUD`/`MW2HUD`** (292 bytes; `BILL` is byte-identical) is what the
chassis's `HUDF` record names. `0x10024696` reads it as five pairs into
`0x10099F68`, three scalars into `0x100B7780` and fifteen rectangles,
each component zeroed with its fellows outside 0–100, replicated into
eight slots at `0x100B6964 + slot*0x140 + i*0x14`:

| Part | Values | Meaning |
| --- | --- | --- |
| pairs | (128,26) (13,26) (10,63) (295,37) (150,61) | read by `0x10032E92`, `0x10033312`, `0x1005B777`; not attributed |
| scalars | 238, 0, 0 | the first is the `SHP` identifier of `WIREDM`, the damage wireframe, to which the resolution index is added |
| rectangles | (16,6,2,7) (15,3,4,3) (15,8,4,11) (19,0,5,17) (20,9,5,5) (10,0,5,17) (9,9,5,5) (25,3,7,7) (27,10,7,10) (2,3,7,7) (0,10,7,10) (19,17,8,6) (18,23,16,14) (7,17,8,6) (0,23,16,14) | the wireframe's **section overlays**, `x y w h` as percent of the wireframe sprite |

The fifteen rectangles map to sections through `0x1009FC80`:
`1 3 3 2 2 4 4 5 5 6 6 7 7 8 8` — head, then centre torso twice (front
and rear), left torso twice, right torso twice, and one each of the arms
and legs twice — so seven sections have a front and a rear overlay and the
head one. (The table has a sixteenth entry, `0`, and the apply loop runs
sixteen; the sixteenth rectangle is never authored.) The eight slots are
the eight damage-display panes: the layout apply (`0x10060920`) centres a
wireframe-sized frame in each pane's rectangle (slot `k` in the pane whose
`+0xC` is `k`, through the table at `0x10060F77`), keeping `(−x, −y)` per
rectangle at `0x100B7380`.

**The overlay values are pixels of the base 320×200 wireframe, not
percentages** (corrected 2026-09-06). `0x10060920` opens the wireframe
**twice**: once at its bare identifier `[0x100B7780]` (`0x1006095C`),
whose width and height are kept only as divisors, and once at
`[0x100B7780] + [0x100E2960]` (`0x100609BD`), the variant actually drawn,
whose size centres the frame. Each overlay component then becomes a 16.16
fraction as `round(value / base_dimension × 65536 + 0.5)`
(`0x10060B90`–`0x10060C38`, with `65536.0` at `0x100882B8` and `0.5` at
`0x100882C0`), the right and bottom are `x + w − 1` and `y + h − 1` in that
fraction space, and `0x1004AA30` multiplies the four by the drawn frame's
size. So a value travels from the small figure's own grid to whichever
variant is on screen. Read as percentages — divided by 100 — every
overlay comes out at about a third of its size in the top-left corner of
the figure, which is what this project drew until the owner reported it.

**The wireframe takes the second resolution index**, `[0x100E2960]`
(`0x1005B628`), and it is a different rule from the one the shapes and
fonts use: zero at 400 columns or fewer, and otherwise the **first** row
of `0x1009EEC0` at least as wide as the frame, taken and broken out of. At
960 columns that is 2 where the shapes' index is 1, so the wireframe is
drawn from the 1024×768 variant on a frame the rest of the HUD draws at
640×480. Above the last row the loop selects nothing and the index stays
where it was, which no display the original could open would reach.

**`CPIT`/`MW2MECH`** (196 bytes) is what the `CPTF` record names:
five rectangles (all zero — no cockpit frame in Titanium), nineteen
rectangles as `i16 x y w h` and one pair, read by `0x100248C1` into
`0x1009E160`, `0x1008F598` and `0x1009E27C`. The nineteen **override
elements 0–18's rectangles** (below); the remaining fifteen elements keep
the compiled table.

## The element table

`0x10016ED7` allocates 34 objects of 0x100 bytes into `0x1025F080[i]`,
each through the base constructor `0x10014820`, which installs the
setters (`+0xC4` period, `+0xC8` slot, `+0xCC` label into the 32-byte text
at `+0x10`, `+0xD0` rectangle, `+0xD4` mode, `+0xD8` text origin, `+0xDC`
link, `+0xE4` phase, `+0xE8`/`+0xEC` enable and disable) and clears the
four draw callbacks `+0xF0` (start-up), `+0xF4` (running), `+0xF8`
(dead) and `+0xFC`. Then per element: the period from `0x1008FA68`, the
rectangle from `0x1008F598` (0x14-byte records: left, top, right, bottom
at `+4..+0x10`), the text origin from `0x1008F840` as **16.16 fractions
of the rectangle** (the weapon slots 0.07, 0.13; the panes 0/0.25,
0.2/0.2, 0/0.5, 0.2/0.25), the link from `0x1008F9E0`, mode 0, and the
enable flag from `0x1025F120` (all set, then elements 1, 24 and 25
cleared, and 17 cleared **in a network game** whose difficulty record's
`+9` is clear, `0x10016F23`–`0x10016F3B`; single-player forces `+9` to 1, so
the target pane is enabled there). The link is the element's
**transition** (*The transitions*). Rectangles are in the 320×200 space and are scaled by
`(width−1)/319` and `(height−1)/199` in 16.16 (`0x1004AB26`,
`0x1004A7A0`).

| # | Rectangle (320×200) | Period | Running draw | What it is |
| ---: | --- | ---: | --- | --- |
| 0 | (13,10)–(80,60) | 362 | none | the radar's home; drawn by the radar state machine, not the table |
| 1 | (260,145)–(312,197) | 181 | none | disabled |
| 2 | (258,145)–(309,179) | 181 | `0x1003E925` | pane, slot 5, opens in mode 1 |
| 3–9 | (213,5+10k)–(264,12+10k) | 543+30k | `0x1006B8A0` | left weapon column, locations 5, 3, 7 |
| 10–16 | (263,5+10k)–(314,12+10k) | 814, 784, 754, 724, 693, 723, 753 | `0x1006B8A0` | right weapon column, locations 4, 1, 6 |
| 17 | (10,145)–(61,179) | 181 | `0x1003E925` | pane, slot 7, opens in mode 8; its own start-up and death draws |
| 18 | (10,183)–(109,199) | 181 | `0x10065990` | target readout |
| 19 | (30,70)–(300,170) | 181 | `0x10068A01` | mission objectives |
| 20 | (30,70)–(300,170) | 181 | `0x10068F04` | tracking and communications |
| 21 | (55,190)–(120,199) | 181 | `0x100695DF` | `AUTOPILOT` |
| 22 | (258,95)–(309,129) | 181 | `0x1003E925` | pane, slot 6, opens in mode 9 |
| 23 | (250,188)–(273,199) | 181 | `0x10069897` | `MASC` |
| 24 | (122,130)–(199,194) | 181 | `0x1006994C` | heat bar, disabled |
| 25 | (144,136)–(177,188) | 181 | `0x10069BCE` | `dH/dT`, disabled |
| 26 | (10,95)–(61,129) | 181 | `0x1003E925` | pane, slot 4, opens in mode 10 |
| 27 | (5,74)–(80,84) | 181 | none | measured for the altitude tape; no draw found |
| 28 | (115,1)–(205,35) | 181 | none | the compass strip's home, drawn by the overlay pass |
| 29 | (10,136)–(70,145) | 181 | `0x10069512` | `Kills: %i` |
| 30 | (0,0)–(20,20) | 181 | none | the heat dial's tick anchor |
| 31 | (71,145)–(122,179) | 181 | `0x1003E925` | pane, slot 3, opens blank |
| 32 | (132,145)–(183,179) | 181 | `0x1003E925` | pane, slot 2, opens in mode 12 |
| 33 | (193,145)–(244,179) | 181 | `0x1003E925` | pane, slot 1, opens in mode 13 |

Rectangles 0–18 are the `CPTF` overrides; the compiled defaults differ
only in the weapon columns (214–256 and 268–319, from y 15). The
"period" is the tick count `+0xC4` stores; the weapon draw compares it
against the clock to blink.

**The weapon columns** (`0x10016803`): the fourteen slot records at
`mech+0x54`, 0x40 bytes each, are assigned to elements 3–9 when their
location `+0x28` is 5, 3 or 7 and to 10–16 when it is 4, 1 or 6, in slot
order, and the element's label is the class name from the catalog record
`0x1009A098 + class*0x68` with the slot index stored at `+0xC`. The panes
2, 17, 22, 26, 31, 32, 33 get `+0xC` 5, 7, 6, 4, 3, 2, 1 and their opening
modes 1, 8, 9, 10, 0, 12, 13; elements 19–25 and 29 get their draws; and
`0x10060920` applies the layout.

## The draw order

`0x100176CB(mech)` runs for the player's actor when the HUD is on
(`[0x10099F98]`). It is reached from the frame's tail — `0x1001591A`, after
the frame function (`0x100473CD`) and before the frame's end (`0x1001C1C3`) —
through the player's class method `+0x38` (`0x1003BB66`, the sixth entry of
each class record at `0x1008F400`). It records the lifecycle state, and
for a state other than 2 draws element 20 first (the tracking text; see
*Element 20*). States 4 and 5 — the dead Mech — draw
nothing more. Otherwise it computes the heading, the torso twist and the
pitch, plays the lock sounds (`0x10017C5C`: `0xE0` on gaining a lock with
`+0xE40 & 0x40`, `0x113` for a missile lock with `& 0x80`, `0xDF`/`0x10B`
on the lifecycle state changing), and by state (`0x1001799E`): **2** the
radar (`0x1004F56D`), every element's `+0xF4`, then the overlay pass
`0x10032F05` and `0x1003FB0E`; **1** the radar's `0x100511FC`, every
`+0xF0` and `0x1003FA00`; **every other state** — 0 off, 3 shutting down,
6, 7 self-destructing; the compare against 4 at `0x100179AE` jumps to the
same arm as the default — the radar's `0x100514FE`, every `+0xF8` and
`0x1003FBBE`. So the `+0xF8` set is the **shutdown** set, not the death set:
4 and 5 never reach it. Both sets are read in *The start-up and shutdown
sets* below. `0x1003FA00`, `0x1003FB0E` and `0x1003FBBE` are not draws; see
*The cockpit drone* there.

The overlay pass `0x10032F05(mech, heading, dx, dy, twist, pitch, dist,
onscreen)`: with the compass on (`[0x10099FA4]`) the strip
`0x10033CB7` and the markers `0x10033A56`; with targeting on
(`[0x10099F9C]`) and the aim on screen, the reticle `0x100333E1`, and the
lead marker `0x10033319` **only while `[0x100AD32C]` is set, which a
typed cheat code alone sets** (see *The lead marker*); with the target box
on (`[0x10099FA0]`), the boxes `0x100338D9`.

## The panes

`0x1003E925` dispatches on the pane's mode `+0x30` through the table at
`0x1003F11A`:

| Mode | Draws |
| ---: | --- |
| 0 | nothing |
| 1 | the damage wireframe `0x10060F93` for slot `+0xC` |
| 2 | the damage bars `0x10061260`, the `HTAL` display |
| 3 | the rear view (`VP_RER` label without 3D acceleration) |
| 4 | a camera view from the player's own eye |
| 5 | the down view (`VP_DWN`) |
| 6 | the map in the pane, `0x1004FAE4(rect)` — the radar's plan north-up at mode 4's descriptor — when the session record's byte `[0x100AEA44]+9` is set; the label `0x1004AF13(rect, 6)` without acceleration |
| 7 | the weapon view (`VP_WPN`): the ordnance camera, on the player's newest missile in flight |
| 8 | the target pane `0x1006606E` |
| 9 | speed `0x100696CB` |
| 10 | altitude and jets `0x10069C8A` |
| 11 | the heat bar `0x1006994C` |
| 12 | the heat dial `0x10069A8F` |
| 13 | `dH/dT` `0x10069BCE` |

Modes 3, 4, 5 and 7 render the scene into the pane through the plugin's
clip channel (`[0x1025EFC0](15, rect)`) and `0x100325C9` while the render
is open (`[0x100A6670]`, set from `0x10047392` to `0x10047413`; the HUD's
in-render pass is `0x10017574`), and draw the label sprite `VP_RER` (214),
`VP_DWN` (211) or `VP_WPN` (217) in an outlined pane from the
two-dimensional pass otherwise. **Read in full on 2026-09-06 and built
the same day.** A pane in state 1 (start-up) blinks its content in with
`random_mod(10)` draws.

**Client shortcuts (2026-09-15).** `F12` toggles objectives;
`O` requests shutdown override; `Shift+F12` resets the panes. The
modifier variants are resolved together, once per physical press. Previously
an earlier shutdown handler swallowed `O`, and the objective handler also
swallowed `Shift+F12`.

**The keys.** The action table at `0x10095148` (190 five-byte records: a
name pointer and an action byte) is bound by the shipped `GAMEKEY.MAP`
and dispatched by the switch at `0x100267C0` (a byte table at
`0x1002781E` maps the action to one of 106 cases at `0x10027676`). The
pane actions, each with a click (`0x10007134(0xF0, 0x64, 0x40, n, 0x32)`
when the player's object carries flag `0x2000`):

| Action | Key | Handler | What it does |
| --- | --- | --- | --- |
| `MFD_CYCLE` | `F1` | `0x10026A1B` | element 2's mode steps by one, wrapping at 14 (`0x1003E654`) |
| `MFD_CYCLE_A`..`F` | `SHIFT+F1`..`F6` | `0x100269D9`, `0x10026889`, `0x100268CD`, `0x10026910`, `0x10026996`, `0x10026952` | the same step on elements 17, 31, 32, 33, 26 and 22 |
| `MFDS_RESET` | `SHIFT+F12` | `0x1003E67B` | every pane to its opening mode through its `+0xD4` method, the weapon columns and the compass on, the radar to mode 1 |
| `TOGGLE_DAMAGE_DISPLAY` | `F5` | `0x10026C45` | element 2 to mode 1 unless it is 1, then 0 |
| `TOGGLE_HTAL` | `F6` | `0x10026B09` | element 2 to 2, or 0 from 2 |
| `TOGGLE_REAR_VIEW` | `F7` | `0x10026B58` | element 2 to 3, or 0 from 3 |
| `TOGGLE_DOWN_VIEW` | `F8` | `0x10026BA7` | element 2 to 5, or 0 from 5 |
| `TOGGLE_WEAPON_DISPLAY` | `F9` | `0x10026BF6` | element 2 to 7, or 0 from 7 |
| `TOGGLE_TARGET_DISPLAY` | `F4` | `0x10026C90` | `[0x100A0544]` steps 0, 1, 2: the target pane's interior mode, unread |
| `TOGGLE_COCKPIT` | `u` | `0x10026CE4` | `[0x1008FCF4]`, the cockpit frame's draw |
| `SAVE_HUD` | — | `0x1003E3C0` | the pane modes saved to `0x1023C8D0`.., restored by `0x1003E5C0` |
| `ORDINANCE_VIEW` | `F10` | `0x10026D66` | acquires the ordnance camera (`0x10012E37`) and, if it has one, sets camera mode 3 — the main view from the missile |

So element 2, the bottom-right pane, is the multi-function display the
toggles switch; any pane reaches any mode by cycling.

**The four views** each build a six-word view (position, heading, pitch,
roll, as the view block holds them) and hand it to `0x100325C9(slot, K,
view, 0)`, with **`K` at 2.0** (`0x40000000` at every arm: one over the
tangent of the horizontal half-angle, a 53-degree field) after
`0x1003F152` saved the renderer's option block (`0x68` bytes at
`0x1009E910`) and cleared its `+0x08`, `+0x18`, `+0x4C`, `+0x50` and bit 2
of `+0x10`, with `+0x04` and `+0x0C` set, and after **the player's own
model was hidden** — `0x1005AB7F` sets bit `0x1000` on the object's node
tree, `0x1005ABC7` clears it after (`0x10049335`, `0x1004938D`):

- **the rear view** (mode 3, `0x1003EE4B`): the view block's own six words
  (`0x10023447`), the heading replaced by the player's `+0x60` plus
  `180.0` (`0x10087FF0`; or plus `+0x6C` under `[0x1023C860]`, which
  nothing writes) and the pitch cleared — the cockpit's eye turned about;
- **the player's own view** (mode 4, `0x1003EFA4`): the view fill
  `0x100235E1`, the cockpit camera itself, rendered by `0x100325E8` with
  the player's object as a fifth argument it does not read in the passes;
- **the down view** (mode 5, `0x1003ED16`): the view block's words with the
  position replaced by the subject's own `+0x50/+0x54/+0x58` and the pitch
  set to `45.0` (`0x42340000`, down), the heading kept;
- **the weapon view** (mode 7, `0x1003EBED`): the ordnance camera's record
  `0x100A65C8` from `0x10012E05`, acquired through `0x10012E37` when none
  is active; with none the pane is filled black on a software device
  (`0x1007E639(rect, 0)`) and left alone on an accelerated one. The
  record is the projectile pool's tracking entry: the projectile creator
  points `[0x1008EB70]` at the local player's newest shot of **types 3,
  4, 9, 10 and 12** — the missile types — (`0x1006CC3B`–`0x1006CC69`) and
  the ordnance update `0x10010F40` fills the record each frame from the
  shot's position, a heading from `0x10045FD8` (an `atan` in degrees) of
  two velocity terms, pitch and roll 0 (`0x100118B8`–`0x100118FC`),
  while the entry's `+0x5C` says it flies. A missile camera, level.

**Mode 6** (`0x1003EB04`) is the map in the pane: `0x1004FAE4(rect)`, the
radar's plan north-up at the map descriptor's range, when the session
record's byte `[0x100AEA44]+9` is set, else nothing.

**The viewport render `0x100325E8(slot, K, view, object, subject)`**,
while the render is open: saves `K` (`+0x18`) and `[0x100B1940]`, copies
the view block (`0x10023447`), sets the viewport from the slot
(`0x1006B244`), writes `K` and copies the six words in (`0x100234B1`),
runs the view set-up (`0x1006A86A`, `0x1006AAC2`, `0x1006A310`), then —
when the ground gate (`0x1009E92C`, `0x1009E930`) allows and `[0x1009E944]`
is 0 — **fills the pane's rectangle in the clear colour** (`0x10004DBA`
with `0x102EB57C..84`) and draws **the ground quad** (`0x1005559A`); then
**the sky** with the far lifted (`0x1006AAA9`, `0x100562CC`) when the
backdrop is bound; then, with the cull `0x1006AD7B` installed, **the whole
world** through the grid gather and pass (`0x10048150`, `0x100560BF`) —
or, with `object` given, that object's tree alone through `0x10056349` —
and `0x10002199`; then the view block, `K` and the renderer's function
table are restored (`0x1001C1B4`, `0x100234B1`, the set-up again), the
clip channel reset and `0x1006B46F`. The fog flag is left as the frame
had it, on. So a pane view is the main frame's own passes at the pane's
size, unlit by nothing the frame has, from a second camera.

**Built by this project since 2026-09-06**: `HudState::pane_modes` holds
each pane's mode; the client cycles and toggles them on the original's
keys; `Client::render_pane` renders modes 3, 4, 5 and 7 through
`Client::render_view` — the main frame's passes for the view's camera
with `K` 2.0, the player hidden, without the trails and the glows, which
are the main frame's own — and mode 6 through the radar's plan, and
blits each into its pane before the HUD draws. The weapon view takes
its heading from the missile's velocity and its pitch as read, level.

**The damage wireframe** (`0x10060F93(mech, rect, slot)`): the `WIREDM`
sprite at the slot's frame, then for each of the sixteen overlays with a
positive width the section's armour and structure — `+0x26 & 0x2000`
destroyed → colour `0xF3`; else level `15 − round((armour/4 +
structure) * 3 / count)` clamped to 0–15, from the front armour for
even-indexed overlays and the rear (`+4`) for odd, with the count the
section's **reference nibble** in the low or high nibble of `+0x26` (corrected
2026-10-02: not a critical count, but the armour and structure the section had
at the Mech's first launch, in fives; `damage-resolution.md`, *A Mech launched
damaged*);
`> 11` → colour 11, `> 0` → 3, else 6, and 6 (the overlay untouched) is
skipped. The overlay is drawn as a sprite frame of `WIREDM` offset by the
rectangle's `(−x, −y)` through `0x1007DFA0`'s palette swap, and a
`[0x100B0E20]` debug flag outlines every overlay in 14.

**The damage bars** (`0x10061260`): the labels `H`, `T`, `A`, `L` at 0.117,
0.313, 0.588 and 0.824 of the pane's width, then eight bars at
`0x100B0C98` (x fractions 0.137, 0.451, 0.352, 0.254, 0.667, 0.569, 0.882,
0.784; y 0.333) each `0x1414` wide, with the armour's share of the
pane's half height (`0x8000`) over the section's maximum (`0x1009FCE0`
is the largest maximum of the eight): colour 11 above a quarter, 3 below,
`0xF3` for a destroyed section, the structure bar (from `+4`) drawn beside
it for sections 1–3.

**The heat bar** (`0x10029747`): a bar of the pane's width from
`+0xDCC` over 100, smoothed by `0x100256B5`; **11** filled to the reading
when it reaches the full width, 7 when at zero, and otherwise three
segments — the reading's half in 3, the remainder in 7 below half and 11
above. Its label is `Heat`, or `Shutdown...`/`Overridden` by `+0xE40 & 4`
and `& 8`, in colour 11.

**Which is the *latch*, not the shutdown** — noted 2026-09-07 after the owner
flew it and reported the indicator not reacting past the overheat threshold.
`+0xE40 & 4` is taken the moment the heat crosses `0x10087F00` = `80.0`
(`0x10035D20`), which is six seconds before the Mech actually goes; `& 8` is
the pilot's override. So the label is the *warning*, and the pilot sees
`Shutdown...` for the whole window they have to answer it in. This client
keyed it off `HeatState::shut_down` until that flight, so the label only
appeared once it was too late and `Overridden` never appeared at all;
`mercs_render::hud::HeatWarning` is the two bits now.

**The heat dial** (`0x10029521`): ticks every 15° around the pane's
centre from `−90°` to `heat * 65536 * count / 100` smoothed, colour 14
below 120°, 3 to 270°, 10 beyond, drawn through `0x10029332` at element
30's rectangle.

**`dH/dT`** (`0x100298FB`): the difference `+0xDC4 − delta * +0xDD0`, in
1024ths, 7/7 below 1, 3/7 below 768, 11/3 above with 768 subtracted, as a
bar and its remainder.

**Speed** (`0x100696CB` and the gauge `0x10029A91`): `Speed:` then
`%d kph` from the velocity's magnitude through the recovered conversion
in [mech-movement.md](mech-movement.md) (`* 63356 / 10002 * 1.5`), negated
and in colour 6 when the signed speed `+0x2C` is below zero, else 14; the
gauge is a box `+0x3C..+0x48` (the pane less a `0x1E7A`×`0x8DC9` fraction
inset) with a needle at `+0x38 * throttle / (1/64)` — the pilot command
block's throttle axis `[[mech+0x4C]+8]`, not the speed — smoothed, halved
and negated in reverse, colour 15, or 7 in reverse (*The speed and jets
gauges* below).

**Altitude and jets** (`0x10069C8A` and `0x10029C9C`): `Alt:` then
`%.2f m` from `(y − +0xE00) * 1000 / 65536`; with jump jets (`+0xDF4 ≥
0`) the label `Jets` and a box `+0x64..+0x70` filled by `+0xDF4 / 1810`.

**The target pane** (`0x1006606E`, mode 8), read in full on 2026-09-06.
It draws nothing with `[0x100A0544]` at 0 and the element disabled, and
otherwise reads the target through the player's targeting record
(`player->+0x20`, whose first word is the target info record): the kind
`+0xDC & 0xF00` (0 none, `0x100` a Mech, `0x200`, `0x400` a static
object), the index `+0xDC & 0xFF`, the flag `+0xDC & 0x1000`, the
position `+0xC8/+0xCC/+0xD0` and the bearing `+0xD4`. **On a software
device** (the two-dimensional pass): no target, or the `0x1000` flag —
a black fill and an 8-outline; a **navigation marker** — the sprite
`VTGT_NP` (220), or `VTGT_NR` (223) when the marker table
`0x102460A4[index * 0x54].flags & 0x20`, centred in the pane
(`0x100343DB` at half the rectangle's width and height) and outlined in
8, **and nothing else** — the arm returns, so a nav point never reaches
the wireframe or its `NULLOBJ` (61) / `NULLSEG` (64) placeholders;
kind `0x200` — `0x1001E9DF`; an object with no node (`+0x6C`) — its
sprite through `0x10014554`/`0x10014525`.

**A correction, 2026-09-06.** The paragraph above said kind `0x100` was
*a Mech* and `0x102460A4` a *chassis* table. Both are wrong and are the
same mistake: `0x100` is the **navigation marker** family everywhere
else in this document and in the identification step, and
`0x102460A4` with its `0x54` stride is the **marker** table — the very
word the arrival arm sets `0x20` on at `0x100677B6`. The bit the pane
tests is therefore *has this navigation point been reached*, which is
what the two sprite names say. The owner flew a nav point on 2026-09-06
and reported *Null Object!* in the targeting window; that is what this
client drew from the wrong reading. **On an accelerated device,
inside the render** (`0x100664D6`–`0x100666D9`): the view block is
saved and the option block reset as the pane views do (`0x10023447`,
`0x1003F152`), the target's object is resolved (`0x10067AF0`), a size is
taken as **`3.0` (`0x10088388`) times the target's extent** — the
object's node extent through `0x10003C5E` for kind `0x400`, the
movement record's `+0xE1C` for a Mech — and a camera is built **that
size short of the target along the bearing**: `x = tx − sin(b) × size`,
`y = ty`, `z = tz − sin(b + 90) × size` (`0x10045ED6`, sine in degrees;
`0x1008838C` is `90.0`), heading `b`, pitch and roll 0. The renderer's
mode word `[0x1009E944]` is set to 3 when `[0x100A0544]` is 1 (the
lighting pass reads 3 as no dynamic lights, `0x1002F1A5`; the model draw
treats it as mode 0) and to 0 otherwise, the ground gates `0x1009E92C`
and `0x1009E930` are cleared, **the pane is filled black**
(`0x10004DBA(rect, 0, 0, 0)`), and — while the element's state is 2 —
the clip channel is set and **the target's object alone is rendered**
through `0x100325C9(slot, 2.0, view, object)`, whose fourth argument
draws that tree through the sorted pass in place of the world. The
two-dimensional pass then outlines the pane in 8 (`0x100666DB`).
`TOGGLE_TARGET_DISPLAY` (`F4`) steps `[0x100A0544]` 0, 1, 2; at 0 the
sibling draws `0x10066735` and `0x10066830` — which swap the pane's
rectangle for another (`0x1004C2F5`, the viewport table's `0x100B66EC`)
and draw the pane there — are skipped; what 2 changes past the lighting
is not read. **Built by this project since 2026-09-06** as
`Client::render_target_view`: the target actor alone on black from the
bearing camera at three extents, `K` 2.0, the dynamic lights off at
display mode 1, outlined by the HUD.

**The static arm, read 2026-09-18.** `0x10003C5E(node, &x, &y, &z)` is an
accessor: it writes the node's `+0x34`, `+0x38`, `+0x3C` into the three
out-parameters and returns `+0x40` — the node's bounding sphere, centre and
radius, in world space. The pane passes the object's node `+0x6C` and the
three locals the camera is then built around (`[ebp−0xB4]`, `[ebp−0xB8]`,
`[ebp−0xBC]`), so **a static's camera looks at its sphere's centre from
three radii away**, where an actor's looks at its record position from three
`+0xE1C`. This client drew every static as the `NULLOBJ` placeholder until
then, because it looked the held handle up among the actors only. It now
draws the static's standing subtree — through the path task's carried
transform when one moves it — around the placement's sphere
(`MissionWorld::bodies`, the midpoint of the vertex box and the furthest
vertex, `0x10003EFA`'s rule).

**How display mode 1 colours a static, read 2026-09-18** after the owner
reported the fighters textured where the original shades them. Render mode 3's
colour callback (`0x1001AFB0`, installed at `0x1001BCCC`, called per face at
`0x1005746D`) reads `[face+0x20]` — the face's **node** — and its word at `+2`,
the same word the static damage path (`0x10013010`), the projectile path
(`0x100111A8`) and the reticle ray test: `0x200` gives **7**, `0x400` gives 11,
`0x100` the damage band from the word at `+0` (`& 0xF0 >> 4`), anything else 8
(`0x1001B20B`–`0x1001B29C`). The loader's registration marks a static placement
(`0x1005F27B`: the placement entry's `+0xC |= 0x400`, `+0x10 |= 0x200`), and the
node build writes that `+0x10` word down the **whole subtree** of such a
placement (`0x1005FB15`–`0x1005FB48` → `0x1005ACFD`, with the slot through
`0x1005AD48`); an ordinary placement sets its own node alone (`0x10003BFE`).
`0x400` on a subtree is the projectile-binding loader's (`0x10072808`). So **a
static draws solid 7, the blue ramp's brightest, whatever its hit points**:
nothing in the arm reads them. Built as `Client::push_static_target`'s shade,
with `hud_original::TARGET_SHADE_STATIC`.

**The extent is the collider's own constant, and that is a finding now
rather than a reading.** The actor arm of the identification step
`0x10067668` takes the actor object's `+0x20` to that actor's movement
object and adds the float at `+0xE1C`, which is `MGEO` field 6 — the
collision sweep's authored half-width, decoded here as
`ChassisSpec::collision_radius`. See
[sensor contacts and target lock](sensor-contacts-and-target-lock.md),
*Identification*. **The world record carries it for a placed actor since
2026-09-12**, because `measure_actors` writes each actor's own
`collision_radius` into its contact; the zero that left the box at its
eight-pixel floor is gone.

**What is a stand-in is the fallback**, reached where no `collision_radius`
exists to carry: an actor contact this project builds no Mech for, which
is every spawn whose class is not 1. That one takes half the chassis
model's own height (`(max_y − min_y) / 2`; the model measures 1,155 on a
Timber Wolf) — a different quantity from a half-width — and is labelled at
`Client::chassis_extent`.

**The draw sets by lifecycle** (`0x100176CB`): the player's `+0xDD4` is
copied to `[0x1025F1A8]`; 4 and 5 (dead) draw nothing; 2 draws the running
set; 1 the start-up set; **every other state the shutdown set**. The two
non-running sets were read on 2026-09-18 and are in *The start-up and
shutdown sets* below; until then this client drew nothing for a Mech that was
not running, which the owner's report — the HUD going dark through a heat
shutdown and coming back with the reactor — had shown to be nearer than
drawing the running set.

**The element state, and the flicker the goal took for a blink-in.**
Each element carries a state word at `+6` (set through its `+0xE4`
method, `0x10014A85`; 0 at creation, `0x10017537`). The pane dispatch
and the target pane read it: **1** blinks — a table-random draw
(`0x1005169C(10)`) a frame, the pane's blink flag (`[0x100AD388]`, the
target pane's `[0x100B18B8]`) set on a draw under 3 and cleared on one
under 7, the frame drawing only the blank (`0x1003F218`) while the
flag is set — **2 or less** draws normally, **3 and above** draws the
blank alone (`0x1003EA50`); the readout modes (1, 2, 9–13) never blink.
The blank is **static**, not an outline: see *What a blank pane shows*
below. The state
advances in `0x10017BD1(mech, severe)`: for the local player, every one
of the 34 elements draws `0x1005169C(10)` and steps its state by one on
a draw under 2 (under 5 when `severe`). It is called from three arms of
**the critical handler** `0x10036AA9`: the sensors' (`0x100376D9`,
code 7,700, severe), the shoulder's (`0x10037982`, 7,300) and the three
arm actuators' (`0x10037931`, 7,350–7,450). Each posts a HUD message
first (`0x10010B01`, entry 9 "sensors" or 12 "arm" of the table at
`0x1008CD78`) on the unforced path, with a sound (`0xE1`) **only while
the lifecycle is 2**; the call itself is not gated on either, and the
routine's own first test is the local player. So the flicker is **sensor
damage**: a critical hit drives a fifth of the HUD's elements one step
each, from steady to flickering to steady to dark. The setter
(`0x10014A85`) stores the new word and clamps nothing.

**Who reads it**, 2026-09-18: the pane dispatch and the target pane (above;
the target pane blinks again on its own flag at `0x100660A5` when the
dispatch lets it draw, and its blank is `0x100666F3`); and element 0, the
radar, in four places — the day clock switches light amplification off at 1
or more (`0x1001F596`), light amplification refuses to engage at 1 or more
(`0x1001F753`), the developer key `TOGGLE_RADAR_DAMAGE` flips it between 0
and 1 (`0x1004A199`), and the radar's frame takes a damaged draw
`0x10051403` when it is not 0 (`0x1004F7EC`). That draw is the normal one
plus, while a flag the state drives is set, the descriptor's `+0x78`
sprite — which is −1 on every shipped descriptor, so **the radar itself
shows nothing of it**; the map, mode 4, takes `0x100512B8` instead — see
*The map's damaged draw* below.

**What a blank pane shows**, read 2026-09-18. The blank (`0x1003F218` for
every pane, `0x100666F3` for the target pane) runs only outside the render
(`[0x100A6670]` clear), records the lifecycle in the element's `+0xB0`, and
calls `0x10017DD0(surface, 0, 0, 0)` → `0x10025987(surface, 0, 0, 0)`:
entry 0 of `0x102508E0`, blitted at the element surface's corner. It draws
no outline. `0x102508E0` is a table of up to seven **two-dimensional
animations**, `anim_2d` in the authoring language: each `ANM2` command in
a loaded world file registers the next entry (`0x100736C4` →
`0x10025812(flags, ticks_per_frame, type, &shape)`; type must be 1). An entry
holds its state, its frame count, its ticks a frame, its start tick, its
flags and its shape. The blit (`0x10025987`) fetches the shape on first use
at the identifier **plus the second resolution index** `[0x100E2960]` (the
wireframe's rule, `0x100259DB`), stamps the start tick, and draws frame
`(now − start) / ticks_per_frame`: modulo the count without flag 1; with it
clamped, ending at the last frame with flag 2 or stopping without, and flag
8 releasing the entry when it stops.

The shipped archive has **one** `ANM2`, in `MW2PIT.BWD` (the cockpit's
world file, loaded in every mission; `MW2.PRJ` offset `0x2A28`): flags 0,
18 ticks a frame, type 1, shape **148, `SNOWCLR`**. It is entry 0. So a
blanked pane shows `SNOWCLR` looping: ten frames, about ten a second
(181 ÷ 18), a loop a second. The three variants are exactly pane-sized —
52×34, 101×78 and 163×126, hotspot at the corner, every pixel opaque — in
the HUD palette's 0 and 4 to 13, a coloured static. The start tick is the
entry's, so every pane and the target pane show the same frame. This
answers `SNOWCLR` in *Not read*.

**Built 2026-09-18**: `MissionRuntime::hud_element_states` and
`damage_hud_elements`, with the draws taken off the shared stream (the soak
held); `Client::pane_blanks`, the blink with its two flags, on a stream of
the presentation's own rather than the shared one, which the original ties
to the frame rate; light amplification's two gates; and, later the same
day, the blank's `SNOWCLR`, the map's damaged draw and the two
non-running draw sets (*What the runtime builds*).

### The map's damaged draw, `0x100512B8`

Read 2026-09-18. The map's frame (`0x1004F7DF`, installed as the frame
function while the map is up) runs the stepper and then, with the radar
element's state not 0, `0x10051403`, which for mode 4 calls `0x100512B8`:

```text
d   = radar_descriptors[4]              ; 0x1009E6D8
obj = d+0x14                            ; the map's transition, below
if main_menu_open() or [0x101087B8]:    ; 0x1003D2DB(4); the flag has no writer
    [0x101087B8] = 0; normal frame; return
switch phase [0x100AF96C]:
  0: quiet_until [0x100AF960] = now + rand(duration); phase = 1   ; falls into 1
  1: if now < quiet_until: normal frame; return
     phase = 2; static_until [0x100AF964] = now + rand(duration)
     start(obj)                                                   ; falls into 2
  2: [0x10099F98] = 0                   ; the HUD is off for the rest of this frame
     obj.elapsed = rand(duration − frame_ticks − 1)
     0x10051139(1, d, obj, 1)           ; the map drawn into the transition's rectangle
     if now > static_until: phase = 0
```

`rand` is the shared table-random `0x1005169C`; `now` the mission clock
`[0x100A663C]`; `frame_ticks` `[0x100A6644]`; the duration the transition's
own, 543 ticks. `0x1003D2DB(4)` asks whether overlay 4 of the list at
`0x1023C8E4` is up, and overlay 4 is **`MAIN_MENU`** (action 74, whose handler
`0x10026F10` opens it through `0x1003BF5A(4)`): while the in-mission menu is
open the map draws undamaged.

**`0x10051139(dir, d, obj, publish)`** steps the transition (below) and, while
it yields a rectangle, saves the descriptor's live rectangle `[d]` into
`[d+4]`, puts the transition's in its place, runs the normal frame
`0x1004F802` — which copies it into the viewport slot and renders the plan and
its overlay there — and restores it. With `publish` it also copies the
rectangle over the screen's own record `0x1025F040` and sets `[0x1025EFF4]`;
the frame's end (`0x1001C1DC`) then calls the display's `RefreshDisplay`
(the plug-in's export, `0x1001CE5F`, through the mission state's `+0x20`,
which ignores the rectangle it is handed), restores `0x1025F040` from its
copy at `0x100A6720`, and restores the HUD flag from `[0x1009E128]` — the
value the map saved on entry (`0x1004F6FC`). So the HUD, which the frame's
tail draws after the frame function (*The draw order*), is **absent on every
static frame** and back on the next quiet one; the message bar, drawn at the
frame's end, is not affected.

**The rectangle.** The map's transition runs from `(0.35, 0.35)–(0.65, 0.65)`
to `(0, 0)–(1, 1)` of the screen as authored, but its records are converted
at load (`0x1004F396`–`0x1004F423`) by `0x1004AA8B` and `0x1004AC3E`, not by
the radar's rule: `0x1004AA8B` scales the two x fractions by 319 — the
320-wide design space, **not the display** — and sets **both** the top and
the bottom to `ftol(pixel_aspect × 0.8333)`, which is 0 on a 4:3 display;
`0x1004AC3E` then centres the result on the screen. So the two ends are
horizontal lines **one pixel high** through the screen's middle, 96 and 320
pixels wide — at 640×480 `(271, 238)–(366, 238)` and `(159, 238)–(478, 238)` —
and a static frame draws the map, plan and overlay, into a line between them
of random width. The rest of the screen is the frame's clear
(`0x10004DBA(0x1025F040, …)` at `0x100473C5`, before the frame function).

**What it looks like**, then, derived: after a sensor critical, the map shows
normally for a random stretch of up to three seconds; then for up to three
seconds every frame is the screen's clear colour with a thin line of map
across the middle, a different width each frame, and no HUD; and so on. Two
things in it read as unintended — the 320-unit widths and the zero height
look like a conversion written for a different record — and are followed as
compiled.

### The HUD over the map

Read 2026-09-18. **The HUD draws over the map.** Entering it (`0x1004F6AD`)
saves targeting `[0x10099F9C]` and the target box `[0x10099FA0]` and clears
both, and saves the HUD flag `[0x10099F98]` **without** clearing it; leaving
restores the two (`0x1004F5D5`–`0x1004F5E5`). The map's frame function draws
the plan and the radar's overlay (*The radar*), and the frame's tail then runs
the HUD pass (`0x1001591A` → `0x100176CB`) with the flag still on: every
element's draw — the weapon columns, the panes, the readouts — and the overlay
pass, whose compass `[0x10099FA4]` is untouched and whose reticle and boxes
are off. The in-render pass renders the camera panes over the map as ever.
The radar is drawn once: the pass's `0x1004F56D` only steps the machine in
mode 4. The damaged map's static frames clear the HUD flag for the frame
(*The map's damaged draw*), so they show the line and the message bar alone.

**Built 2026-09-18**: `compose_map` draws the overlay and then the HUD with
`HudState::targeting` and `target_box` off, and `hud_on` off on a static
frame; the pane views are rendered over the plan as in flight.

### Element 20

Read 2026-09-18. Element 20's draw, `0x10068F04`, runs in every set — first in
the non-running ones (`0x10017707`), among the elements in the running one —
and draws only while the ending's phase `[0x100A70B4]` or the communication
menu `[0x100B18F8]` is set. It carries **no start-up messages**, which this
document had said. At its text origin, in the HUD font:

| Phase | Line |
| ---: | --- |
| 1, the viewpoint hold | `Tracking: %s %s` — the tracked actor `[0x100A6E54]`'s name (`+0x110`) and `(dead)` when its `+0x14 & 6`, else an empty string; colour 11 when `0x1002A7C1` gives a relation other than 0 (friendly), 14 otherwise |
| 2 | *Press SPACEBAR to regenerate, or CTRL-Q to exit.* in 6 (`[0x100AEA44]+8` set; network) |
| 3 | *Waiting for remote players...* in 14 (`0x100472CE`; network) |

and then, with `[0x100B18F8]` set by the network communication keys, the
*Communication* menu below it. The tracked actor is the player from the
mission's load (`0x100230BC`) and again from the player's death
(`0x1002351E(0, 1)`), and `SPACEBAR` at the hold steps it (*mission-end.md*,
*The two keys the viewpoint banner offers*). So after any ending the hold
reads `Tracking: <the player's label>`, with `(dead)` if the player died, and
each `SPACEBAR` moves the camera and the line to the next actor.

**Built 2026-09-18**: the phase-1 line (`TrackingLine`,
`mercs_app::hud::tracking_line`) and the walk (`next_viewpoint`,
`Client::advance_viewpoint`), the camera following the tracked actor's world
record. **Stand-ins**: the walk switches to the chase view, where the original
keeps its view mode; the network lines and the menu are not built.

### The transitions

Read 2026-09-18. The radar's descriptors (`+0x14`) and the elements' links
(`+0xAC`, set through `+0xDC` from the table `0x1008F9E0`) point at a
**transition**: a state `{active, was_active, elapsed}` and parameters
`{duration, from, to, out}`, the three rectangles five-word records
`{surface, left, top, right, bottom}`. `0x1004C0E0` starts one (`active = 1,
was_active = 0`). Two steppers take a direction — 0 runs `from → to`, 1
`to → from` — and return `out`, or null once it has finished:

- **`0x1004C1E3`, straight.** On the first frame after a start `out` is the
  start and `elapsed = 0`; after that `elapsed += [0x100A6644]` (the frame's
  ticks) and `t = elapsed / duration` in 16.16; at `t ≥ 1` `out` is the end
  and the transition stops (so the end is returned once and then null);
  below it all four edges are lerped (`0x1004C118`, mode 0).
- **`0x1004C2F5`, two stages.** The same clock; for `t ≤ ½` `out` is the
  start with **one pair** of edges lerped at `2t` — left and right going
  forward, top and bottom going back — and for `t > ½` `out` is the end with
  **the other pair** lerped from the start at `2t − 1`. A picture that opens
  this way widens from a point to a line and then opens into the rectangle,
  like a tube warming; closing, it narrows to a line and then to a point.

Both write `was_active = active` last, so a start is noticed on the next call
**by whoever makes it**: a transition shared by several callers is advanced
by each of them.

**The records, as converted at load.** Every record is authored in 16.16
fractions and converted in place once a mission (`mercsw.dll` is loaded
fresh for each):

| Transition | Users | Duration | Converted by | Result |
| --- | --- | ---: | --- | --- |
| `0x1009E4D8`, `0x1009E520` | radar modes 1, 2 (one state, `0x100AF9D8`) | 181 | `0x1004A818` at `0x1004F3D5` | `(w/2, h/2)` point → `(0, 0)–(w, h)` |
| `0x1009E568` | the map | 543 | `0x1004AA8B`, `0x1004AC3E` | a 96-unit line → a 320-unit line, one pixel high, centred (*The map's damaged draw*) |
| `0x1008F990` | element 17, the target pane | 181 | `0x1004A818` at `0x10016E88` | `(w/2, h/2)` point → `(0, 0)–(w, h)` |
| `0x1008F9D8` | elements 2, 22, 26, 29, 30, 31 (state `0x100A6688`) | 181 | `0x1004A818`, **six times** | all zero |

`0x1004A818(rect, src, dst)` multiplies the fractions by the rectangle's
`right − left` and `bottom − top` and **adds no offset**, so every converted
record is in the element's own coordinates while the rectangles it replaces
are the screen's: a transition draws its element **at the screen's top-left
corner**, the element's size, and then the element jumps to its place. The
shared object is converted once for each of the six elements linked to it
(`0x10016DDC`, from `SetRes()` at `0x1005B825`), the second conversion
multiplying pixel counts as if they were fractions; simulated over
640×480, 800×600, 1024×768, 1280×1024 and 1600×1200, all four of its
records are zero from the second conversion on, but for a stray 1 at the two
largest. Elements 32 and 33 have **no link**.

### The start-up and shutdown sets

Read 2026-09-18. **Start-up, state 1** (`0x10017A6C`):

- **Element 20**, first, as in every state but 2.
- **The radar**, `0x100511FC` (gated as the running radar is, on
  `[0x100AEA44]+9` or a non-network game). In modes 1 and 2 it steps the
  mode machine, notes the set in `[0x101087AC] = 1`, starts the radar's
  transition when that changed, and calls `0x10051139(0, d, obj, 0)`; once
  the transition ends it runs the normal frame `0x1004F7DF`. So the radar,
  rim, cone, icon and blips, **grows from a point to its full size in one
  second**, drawn at the screen's corner, and then takes its place — for mode
  1, `(0.02, 0.02)` of the screen from the corner, a small jump; for mode 2,
  0.13 of the screen's width. The range readout's position was converted
  into the live rectangle at load and does not move with it. In the map
  (mode 4) it only steps the machine out when asked; the map's own frame
  function draws the map throughout.
- **Every element's `+0xF0`**, which only these have:
  - **the weapon slots**, 3–16, `0x1006BAE9`: the slot's **label alone** —
    the class name at `+0x10`, at the element's corner, through the identity
    text table so in colour 14 — once the mission clock `[0x100A663C]`
    passes the element's `+8`, the "period" of *The element table*. No
    rounds, no phase colour, no selection outline. At a mission's start the
    names appear one at a time over a second and a half: the left column top
    to bottom from 3.0 to 4.0 seconds, the right column's top four bottom to
    top from 4.0 to 4.5 and its last three top to bottom from 3.8 to 4.2 (the
    table at `0x1008FA68` as it is, `0x100174D1`); on a restart later in a
    mission they are all there at once;
  - **the panes**, 2, 22, 26, 31, 32, 33, `0x1003F2B7`: nothing in modes 0, 1
    and 2 or without a link; otherwise, on the pane's first start-up frame
    (its `+0xB0` not 1) a restart of the shared transition, then
    `0x1004C2F5(0)` and, while it yields a rectangle, the pane dispatch
    `0x1003E925` drawn with the viewport slot and the surface swapped for
    it, and after it the dispatch as the running set draws it. With the
    shared records zero, **a pane shows nothing while the transition runs**;
    and since each pane's call advances it, two panes finish it in half a
    second. By the opening modes: pane 22 (speed, 9) and 26 (altitude, 10)
    are blank for about half a second and then draw; pane 2 (the wireframe,
    mode 1), 31 (off), 32 and 33 (no link) draw nothing until the Mech runs;
  - **the target pane**, 17, `0x10066734`, gated on the target display
    `[0x100A0544]`: the same with its own transition, which is not zero —
    **the pane opens like a tube over one second at the screen's top-left
    corner**, its own size, then takes its place and draws there;
  - nothing else: the readout 18, the objectives, the autopilot, `MASC`, the
    kills, the compass, the reticle and the target boxes are the running
    set's alone.
- `0x1003FA00`, *The cockpit drone*.

The in-render pass (`0x10017574`) returns at `0x1001763D` for any state but
2, so **no pane view is rendered** outside the running set: the camera panes,
the map pane and the target pane's picture are two-dimensional draws only.

**Shutdown, every other state but 4 and 5** (`0x10017ADA`): element 20; the
radar's `0x100514FE`, which starts the transition backwards
(`[0x101087AC] = 3`) and draws the radar **shrinking to a point over a
second**, and after it nothing; `+0xF8` — the panes' `0x1003F3E6` and the
target pane's `0x1006682F`, the start-up's draws run backwards (a restart
when the element's last recorded lifecycle was not 0, 3 or 4) and **nothing
after them**, so the target pane closes like a tube at the corner and the
other panes are simply gone; the weapons have no `+0xF8`. Then
`0x1003FBBE`. So a heat shutdown's HUD goes dark within a second, which is
the owner's report, and it comes back with the reactor's **start-up**, not
its running: six to eight seconds before the Mech can move.

**The cockpit drone.** `0x1003FA00`, `0x1003FB0E` and `0x1003FBBE` are not
draws. The `XMIDI` driver `[0x100AD38C]` is opened by the mission's audio set-up
(`0x1000FBD6` → `0x1003F69F`, through the middleware's MIDI-out open on the
mapper and then device 0; `[0x100AD394]` records it), so on an ordinary
machine it is there. `0x1003FA00` locks a channel (`[0x102EC778]`, kept in
`[0x1009C54C]`) and sends it controller 114 — `XMIDI`'s patch bank select — 0,
program 3, a pitch bend of `0x30 << 7`, pan 64, **volume 0**, and **note 38,
velocity 127** (`[0x102EC774]`, `AIL_send_channel_voice_message`). The running
set's `0x1003FB0E(ftol(mech+0x4C))` bends the pitch by `argument × 4 + 0x2000`
and sets the volume to the effects mixer's level `[0x1008B89C]` × 100 (100 at
full); the shutdown's `0x1003FBBE` sends the note off and releases the
channel; `0x1003FC16`, outside the cockpit view, sets the volume to 0.

**The argument is a pointer.** `mech` here is the movement object, and its
`+0x4C` is the command-block pointer (*The speed and jets gauges* reads
`[[mech+0x4C]+8]`; [boost-timer.md](boost-timer.md)) — `0x100A7AE8` for the
local player, which read as a float is about `2.7 × 10⁻²⁹` and truncates to
0. So the bend never moves: the drone follows nothing. What the start-up does is
strike note 38 on program 3 **at volume 0**, and what reaching running does is
raise the channel's volume six to eight seconds later. **The owner hears no
such sound** (2026-09-18): the reactor's start-up is a whole powering-up
sample, built, and the HUD's return is a sequence of beeps — `MECBSYRX`, the
running cue (*The player pass's own sounds*), also built. An earlier version
of this paragraph called the drone "a low piano D"; that was an inference from
the General MIDI instrument table, which names program 3 a honky-tonk piano,
and not anything the module says. By ear the channel is not heard at all.
**Not built, and not to be.**

### The damage displays

Read in full 2026-09-06, after the owner reported both as wrong.

**The wireframe** (`0x10060F93`) blits the shape once into the centred
frame and then, for each overlay whose width is positive, **blits the
same shape again** clipped to that overlay's rectangle and offset back by
its origin, with the device's palette entry 6 — the shape's own ink —
remapped to the damage colour around the blit (`0x1007DFA0` either side,
`0x100611D9`–`0x10061237`). The colour is `0` for a section whose
`+0x26 & 0x2000` is set, `11` above level 11, `3` above 0, and the
repaint is **skipped entirely** at level 0, which is what leaves an
undamaged section in the silhouette's own ink.

The level (`0x100610DD`–`0x1006119A`) is computed twice, from the front
armour `+0x00` and the rear `+0x04`, each as
`15 − ftol((armour / 4 + structure) × 3 / criticals)` clamped to `0..15`
— `4.0` at `0x10099FBC`, `3.0` at `0x100882C8`, the criticals being the
low and high nibbles of `+0x26` — with a side whose count is zero left at
0, and the **larger** of the two colours **both** of the section's
overlays. The parity of the overlay does not enter.

**The HTAL bars** (`0x10061260`). The four labels are drawn in colour 6
at their own 16.16 pairs of the element (`0x1009FCC0`, x `0x1E1E`,
`0x5050`, `0x9697`, `0xD2D3`, all at y `0x199A`). The eight bars take
their x from `0x100B0C98`'s fractions — `0x2323 0x7373 0x5A5A 0x4141
0xAAAB 0x9192 0xE1E2 0xC8C9`, the dispatcher's section order — all at y
`0x5555`, with a width of `0x1414` of the element and a full height of
`0x8000` of it (`0x10060D7E`, `0x10060EA6`), each pair through
`0x1004AA30`.

**Every bar is on one scale.** The layout takes each section's front and
rear armour as it is at mission start (a snapshot, `0x100380D0` →
`0x10016ED7` → `0x10060920`, so a Mech launched damaged reads full here;
corrected 2026-10-02) into `0x100B0CD8` and `0x100B0CDC` and the largest of
the eight fronts into `0x1009FCE0` (`0x10060EF2`–`0x10060F69`); a bar's
pixel height is `armour × full_height / that maximum`. So the eight bars
read as a profile of the Mech rather than as eight equal columns, which is
what this project drew. **The three torsos carry two bars**: their width
is halved (`0x1006138F`, indices 1 to 3) and the rear armour is drawn from
the same base immediately to the right (`0x10061495`); nothing else has a
rear. Each bar is the armour it still has in **15** from the base down
(`0x10061424`) and what it has lost above that (`0x10061459`) in **11**
when the armour is at or under a quarter of what it was built with, **3**
above that, and **`0xF3`** for a destroyed section — which is not the
wireframe's `0`; the two displays do not agree and each is followed.

## The readouts

- **The heat readouts' label** (`0x100699AF`–`0x10069A26`): `Heat` in
  **14**, the ordinary text colour, and only a Mech that has shut down
  takes 11 — `[mech+0xE40] & 4` gives `Shutdown...` and `& 8` gives
  `Overridden`, both in 11, with the byte restored to `0x0E` after. Drawn
  in 11 unconditionally by this project until 2026-09-06, which is why the
  label read red when nothing was wrong.
- **Weapon slot** (`0x1006B8A0`): skipped when the display toggle
  `[0x1008F590]` is off or the slot has no class. Colour by the slot's
  state `+0x08`: `−1` → 8; `0` → 11; `1` (ready) → by its group `+0x0C`
  0–4: 14, `0xFE`, 3, 5, 7; `2` → 14; else 11. Text `%s` for an energy
  weapon (`+0x20 == 9999`) or `%s %d` with the bin's rounds
  (`mech+0x1A6 + bin*0xDA`), at the text origin; the selected slot
  (`mech+0xDE0`) is outlined in the same colour. The refresh (`0x1006BAE9`)
  redraws the name at the rectangle's origin once its period has elapsed.
- **Target readout** (`0x10065990`), **re-read in full 2026-09-18**: the
  target `[mech]+0xDC` — low byte the index, `& 0xF00` the family (`0x100`
  nav point, `0x200` actor, `0x400` static), `& 0x1000` none. The readout
  has **one line of text**, the element's `+0x10` buffer, which its `+0xCC`
  method fills with a single `strncpy(+0x10, s, 0x20)` (`0x10014991`); every
  arm below *replaces* it, and the draw at `0x10065F9D` prints the buffer and
  then the range after a newline.

  ```text
  if [0x100B18B4] != target word:  [0x100B18B0] = 0        /* 0x10065A13 */
  if [0x100B18C8] == 2:                                    /* out of range */
      [0x100B18B0] = clock + 0x16A
      text = "Out of range";  0x10010AB9(0x14, -1)         /* BET74, spoken */
  elif [0x100B18C8] != 0:                                  /* 1 new, 3 already */
      [0x100B18B0] = clock + 0x16A
      text = 0x102460BE+i*0x54 | static +0x2A | actor +0x126 | [0x100B18BC]
      0x10007134(0xF0, 100, 0x40, 5, 0x32)                 /* MECHUDON */
      if text is empty: text = "Contents unknown"
  if [0x100B18B0] == 0 or clock > [0x100B18B0]:            /* 0x10065B83 */
      [0x100B18B0] = 0
      nav point: +0x100 without +0x20 -> "Unknown"; else 0x102460A8+i*0x54,
                 or "Nav Point"
      static:    +0x100 without +0x20 -> "Unknown"; else +0x14, or "Installation"
                 then, under [0x100B18AC], 0x10010AB9(0xF/0x10/0xE by side)
      actor:     +0x100 without +0x20 -> "Unknown"; else +0x110, or "Mech"
                 then the same speech under [0x100B18AC]
      else:      [0x100B18C0]
  colour by family and side; draw text; draw "\n%3ldm" or "\n%2.2fk"
  [0x100B18B4] = target word
  ```

  `[0x100B18C8]` is the identification step's result, cleared on every step
  that holds a valid target (`0x1006783D`), so it is a one-tick pulse and the
  362-tick timer is what holds the swap on the screen — two seconds.
  **`[0x100B18AC]` has no writer**: every reference in `.text` is a test or a
  store of zero, and no pointer to it exists in the image, so the three
  *target identified* lines behind it are dead in this build.

  **Three things this document had wrong until 2026-09-18**, all from
  reading the block as though each push drew a line:

  - **the 362-tick block is inspection, not target change.** It is gated on
    `[0x100B18C8] != 0` (`0x10065A66`), which only `INSPECT_TARGET` makes
    nonzero; the name arms run whenever that timer is not running. This
    document said a new target showed its name with the `0xF0` sound for 362
    ticks.
  - **`+0x2A` is a static's contents and `+0x14` its name.** The old bullet
    had the name at `0x1025F40A` (`+0x2A`); the name arm reads `0x1025F3F4`.
    The shipped pairs make the roles plain: *FC Hovertruck* carrying
    *Supplies*, *Industrial Plant* carrying *Industrial Supplies*, *Antenna*
    carrying *Nothing*. 1,680 of 1,826 records leave the second empty, which
    reads *Contents unknown*.
  - **an actor's pilot is not a standing second line.** `+0x126` is pushed
    only in the inspection arm, and the buffer is replaced rather than
    appended to, so the pilot the owner remembered on a lance mate is what
    `I` shows for two seconds in place of the unit's name. The section below
    that argued for two lines (written 2026-09-12) is withdrawn; the client
    drew the pilot above the name from then until this re-read.

  **Nothing in the module speaks *Inspection successful*.** `COMPUTER[19]`
  (`BET73`) has no caller; the success arm's only sound is resource `0xF0`,
  `MECHUDON`. `BET73` is a 3 KB clip against `BET74`'s 20 KB, which is the
  "beep" the owner heard when this project posted line 19 on inspection.

  Built as `mercs_app::hud::readout_line`, with the swap as
  `MissionRuntime::inspection_readout` (set by the identification step,
  dropped on a change of target) and the static's two strings carried on
  `PlacedStatic::name` and `PlacedStatic::contents`. Every string is drawn
  as authored: the loaders copy them with `strncpy` and nothing changes
  their case, so this client's upper-casing of actor names (a leftover from
  when it printed chassis resource names) is gone.

  **The names by family, in detail.** An actor has two authored strings,
  both from the spawn record: `+0x110` from its `+0x36` and `+0x126` from its
  `+0x4C` (`0x100733E4`, `0x10073413`). `+0x110` is the unit's display name
  and `+0x126` the pilot: `bodyarmr` authors `SJ Elemental` and `MechWarrior
  Lania`, `timbrwlf` `SJ Mad Cat` and `Star Commander Lane`, and **239 of
  the 469 shipped records leave the pilot empty** — which inspecting shows
  as *Contents unknown*. On the five scenes `mission_world` walks, 15 actors
  author one and 35 do not.

  **The readout never reads the `MEK` configuration**, so a turret or a
  vehicle the archive builds on a Mech's loadout reads its own label in
  both builds: iva1's two `TURRETB` on `pnt00std` read *FC Turret*, mcc1's
  `VEHICLEI` on `asa00std` *Hover Truck* (the label copy at 16-bit
  `0x100733D2`–`0x10073429`, 8-bit `0x100655B1`–`0x100655E4`; the actor arm
  at `0x10065D7C`–`0x10065E17` and `0x1004B624`–`0x1004B664`; the
  coordinator's stage 6 research, section 3). **The Enhanced HUD's Mech
  card** (an addition with no counterpart) names an actor the same way
  since W11 (`designations::of_actor`): by the chassis it is, found from its
  chassis resource through the campaign catalog's stems, with the
  designation its weapons make on that chassis; a chassis with no catalog
  entry (turrets, vehicles, aircraft, DropShips) by its authored label with
  no designation; a Mech on another chassis's loadout (big1's *Pirate
  Atlas* on a Centurion's) by its own chassis, `CUSTOM`. Before W11 it took
  the chassis from the configuration's first three letters, and the
  thirteen such spawns read *PANTHER*, *ASSASSIN*, *CENTURION* and the like.

  **A unit labelled `Unknown` reads that label on its card too**, with no
  variant code (`designations::card_name`). The archive labels sixteen
  actors so, all in missions flown before the campaign names the Clans:
  five on `dom1scn1`, eight on `sig1scn1` and three on `med1scn1` (the last
  a Clint, an Assassin and a Sentinel). Both originals' readout shows the
  label and nothing else names the Mech; the card named fourteen of them by
  their chassis (`TIMBER WOLF PRIME`, `CLNT-2-3T`) beside a readout that
  said *Unknown Mech*. Every page, panel and line that names a target by its
  card takes the one name: the HUD's target panel and VR's, the cockpit's
  target page, status page and scratchpad, and the combat log. The Clan
  displays' cards and pages draw the readout's own text, which was right
  already, as was Classic's; the touch screen's own controls name no target.
  The silhouette and the 3D model stay: they are what the pilot sees through
  the glass.

  **A unit whose model authors no muzzle lists no weapons** (`card_of`): the
  eight trucks (`VEHICLEI` on `iva2scn1`, `iva4scn1`, `mcc1scn1`, `mcc4scn1`
  and `sig2scn1`) and the scripted nukes' markers (`DUMBFUCK`). The archive
  builds them on another unit's loadout; `sig2scn1`'s *Hover Truck* is on
  the Pegasus hovertank's (`peg00std`) and listed its two SRM 6 and medium
  laser once scanned. In the original a weapon with no muzzle never fires
  ([weapons without a muzzle](weapons-without-a-muzzle.md)). An armed
  vehicle, a helicopter and a turret author one and keep their lists.

  **The colours, re-read 2026-09-06** (`0x10065E8C`–`0x10065F40`). This
  document had them as *14, 6 or 10 by relation (friendly, enemy,
  neutral)*, and the middle two are the wrong way round: the arms are
  relation 0 → 14 (`0x10065EFF`), relation 1 → **10** (`0x10065F11`) and
  relation 2 → **6** (`0x10065F08`). Which code is which is pinned by the
  target box's art rather than by any name — relation 1 draws the `E`
  corner set `TGTGP1E` and the `TGTOFFE` edge marker, relation 2 the `N`
  set and `TGTOFFN` (`0x10033F90`, `0x10033F00`) — so **an enemy is 10 and
  a neutral 6**. A nav point ignores relation and takes 2, or **1 once its
  `0x20` bit is set** (`0x10065F29`): the only place in the HUD where
  being identified moves a colour rather than a shape.

  **And the name a marker is drawn by is `marker +0x28`**, not `+0x3E`.
  The loader copies `0x15` bytes of the `NAVP` record's `+0x24` to `+0x28`
  and forces a terminator at `+0x3D` (`0x10072B4C`–`0x10072B71`); the
  *held* arms read exactly that (`0x10065C18`, `0x10065C48`). The
  new-target arm at `0x10065AB1` reads `0x102460BE`, one byte **past** that
  terminator, and nothing in the module writes there — an oddity of the
  original left recorded rather than reproduced. The shipped names are
  `Nav Alpha`, `Nav Beta`, `Nav Gamma` and so on.
- **Tracking** (`0x10068F04`): `Tracking: %s %s` with the object's name
  and `(dead)` for a destroyed one, colour 11 for an enemy — see *Element
  20* below; `Kills: %i`
  (`0x10069512`, `[0x100AD338]`, network only); `AUTOPILOT` from
  `+0xDF0` (`0x100695DF`); `MASC` while `[0x100AD350]` (`0x10069897`).
- **Mission objectives** (`0x10068A01`): under `[0x100B18FC]` — 1 shows
  `MISSION OBJECTIVES` (6), the primary and secondaries through
  `0x1006842B`, then `Time Remaining: %s` or `Elapsed Time: %s` from the
  table's fields at 181 ticks a second, `Completed at`, `Out of time at`
  or `Incompleted at`; any other value lists every live actor's name with
  its `%s: %i` score.
  The client now joins authored MTBL descriptions to the player's group and
  visible live objective states. It no longer lists each group's internal
  current work-record index. See the correction review.

### The speed and jets gauges

Read 2026-09-06, after the owner's flight found them drawn as wide flat
boxes. Both are **tall, narrow columns standing on their element's outer
edge**, and their geometry is laid out once, in the element's own
coordinates, by a pair of functions that mirror each other.

`0x10028F68` lays the **speed** gauge out in element 22. It stores
`0x1E7A` and `0x8DC9` at `+0x34`/`+0x38` and puts the pair through
`0x1004AA30`, which turns them into pixels as fractions of the element's
rectangle: a **gauge width of about a twelfth of the element's width**
and a **gauge height of 55% of its height**. Then, with the element's
own width and height at `+0xB8`/`+0xBA`:

| Field | Value | What it is |
| --- | --- | --- |
| `+0x3C` | `width − gauge_width − 1` | the box's left — **flush with the element's right edge** |
| `+0x40` | `height − (gauge_height + gauge_height/2) − 3` | the box's top |
| `+0x44` | `width − 1` | the box's right |
| `+0x48` | `height − 1` | the box's bottom |
| `+0x4C` | `+0x3C + 1` | the needle's column |
| `+0x50` | `height − gauge_height/2 − 2` | **the needle's zero**, a third up the box |

`0x10029A91` draws it: four lines through `0x1007D4FB` in colour 10 — two
vertical at `+0x3C` and `+0x44`, two horizontal at `+0x40` and `+0x48` —
then the needle through `0x10029E41`, the standing bar, at `+0x4C`/`+0x50`
with width `+0x34 − 1`. **The needle is the throttle, not the speed**
(corrected 2026-11-09, round fourteen, after the owner reported the green
bar not filling at full throttle): `0x10029B8A` takes the viewed Mech's
movement object's `+0x4C`, the **pilot command block** (`0x100A7AE8` for
the player, whose `+0x30` the drive reads as the reverse command; see
project notes), and reads its `+0x08`, the **throttle
axis** — `0x100A7AF0`, the field the `THROTTLE_STOP`…`THROTTLE_FULL` keys
write `step × 1/576` to and `throttle_plus`/`_minus` ramp (see
[mech-movement.md](mech-movement.md)) — as a float, multiplies the
gauge's height `+0x38` by it and divides by `[0x1008731C]` = `1/64`, the
axis's full scale, then truncates (`0x100865DC`). So the needle is the
throttle's share of the height, the speed nowhere in it, and the same on
every chassis. In reverse (`+0x30` of the same block, the
`REVERSE_DIRECTION` byte) it is halved toward zero and negated. The
length is then eased, in 16.16, through `0x100256B5` with the state at
`0x10090668` (current, target, and a shift of **1** at `0x10090670`: half
the remaining gap per draw). After the ease a forward length is capped at
`height − 1`; a reverse one is negated back, capped at `height / 2`,
added to the base row and drawn in colour 7 instead of 15; and either is
**increased by one** (`0x10029C72`) before `0x10029E41` draws it. So a
full throttle fills the box from the zero row to the row under its top
line, a full reverse from the row over the zero to the row over its
floor, and a standing Mech with its throttle closed shows a two-row tick
low in the box. The jets' fill below is handed over without that `+1`.

Read to the instruction on 2026-11-09 (round fifteen), three details of
the ease and the draw:

- **The ease** (`0x100256B5`) is `current += (target − current) >> shift`
  on 16.16 integers, an arithmetic shift that rounds down. Rising, the
  gap goes 2, 1, 1, 1…, so the needle **stops one unit short** of a
  target above it and draws one row less (`>> 16` is a floor); falling,
  the gap goes −2, −1, 0 and it **lands exactly**. So at a half throttle
  on a gauge 102 rows high the original draws 51 rows risen from closed
  and 52 fallen from full. The state starts at zero and is one global,
  read by whichever Mech the HUD views.
- **The branch is the reverse byte's**, tested again after the ease
  (`0x10029C18`), not the eased length's sign. A needle still above the
  zero when the reverse key goes down is negated into a height under
  one, and `0x10029E41` returns at once for a height of zero or less
  (`0x10029E78`): the needle disappears while it eases across the zero,
  then grows below it. The same happens the other way.
- **The throttle the gauge reads is the pilot's lever**, the command
  block's `+0x08`, before the drive ramp: `0x1003AA34` reads it into the
  ramp's target times the impairment. So the needle stands at the lever
  whatever the legs do and whether or not the reactor runs.

An earlier reading of this paragraph called `[[mech+0x4C]+8]` "the
chassis's top speed", and the client drew the needle as the speed over a
stand-in full scale of 200 kph: a Catapult at full throttle (62 kph)
filled 32 of the 103 rows above the zero. Round fourteen drew it from the
HUD state's throttle, the drive ramp's current (the lever times the leg
actuators' impairment, approached by 1/45 of the gap a tick), with no
ease: right at a settled throttle on whole legs, but about 1.2 s to the
top after a step to full, and two fifths or a fifth of the box at full on
impaired legs.

**This client (round fifteen; the owner, after flying round fourteen:
"Yes, from the lever, as the original")** draws the needle from the
pilot's lever and eases it (`HudState::speed_needle`; ADR 0185). The lever
is the throttle and reverse of the actions the last step took, through the
controller's clamp (`mercs_app::hud::speed_needle_lever`), with the
autopilot's latched write in their place while it stands
(`ThrottleLatch`), as the step substitutes it: the simulation keeps no
copy of the lever, so the client hands it in, a replay's in a replay and
a net game's pilot's own. The ease halves the gap every **2.5 ticks**,
the original's draws' measured spacing, whatever this client's frame
rate (`hud_original::NEEDLE_HALF_GAP_TICKS`), and keeps the original's
rise-short, fall-exact rows and its blank across the zero. On a gauge 102
rows high (1920x1080), closed to full reaches the top in 17 ticks, 93 ms
(six frames at 60 Hz, 100 ms), where the original's arithmetic takes 7
draws, 17.5 ticks, 96 ms; full to half settles in 15 ticks, 82 ms (its 6
draws, 82 ms); called once every 2.5 ticks the ease draws the original's
16.16 rows draw for draw (a unit test). In the client (measured
2026-11-09, the Catapult on `bet1scn1` from a standing start, the
self-test's stills at 1920x1080): on the first frame the HUD shows (tick
9, 0.05 s) a full lever's needle covers 95 of its 103 rows where the
ramp's covered 20, and all 103 by tick 24 where the ramp's took about a
second; a half lever's covers 52 from tick 15 (the ramp's 46 at half a
second); a full reverse's reaches the row over the floor, 53 rows, where
the ramp's stopped a row short; the Enhanced HUD's frames are the same to
the pixel before and after. Not carried: the autopilot's
avoidance pass writes the lever for its own update inside the step, and
the needle does not show those writes; the Enhanced HUD, the cockpit's
instruments and the minimum HUD still read the drive ramp's throttle.

`0x10029037` lays the **jets** gauge out in element 26, mirrored: the
same two fractions at `+0x5C`/`+0x60`, then `+0x64 = 0` (the box's left,
**flush with the element's left edge**), `+0x68` the same top expression,
`+0x6C = +0x5C` (the right), `+0x70 = height − 1` (the bottom), `+0x54 = 1`
and `+0x58 = height − 2` for the column, and finally `+0x60` overwritten
with `+0x70 − +0x68 − 2`, the box's inside. `0x10029C9C` draws the box in
10 and fills it upward from `+0x58` in **colour 11** by the fuel
(`[mech+0xDF4]` over `[0x10087320] = 1810.0`), capped at `+0x60`.

`0x10029E41` itself runs each of its lines from `y` **up** to `y − h`, so
the bar it draws stands on the base row it is given.

## The overlay pass

**The compass** (`0x10033CB7(0x73, 0x10, heading, twist)`): the `COMPASS`
strip (25) at `centre − round(heading * width / 360)` and its wrapped copy
a strip away, a filled band from the centre of `twist` pixels in colour 15
(`0x10029FCB`), and `CMPMKR3` (19) at the centre. The markers
(`0x10033A56`): in the start-up state nothing; with a
target and a pitch beyond `±3.0` (`0x30000` in 16.16) `CRTUP` (37) or
`CRTDOWN` (28) at the centre; `CMPMKR2` (16) at the centre when the twist
is zero else `CMPMKR1` (13) at `centre + twist * width / 360`;
`CMPMKR4` (22) at the centre; beyond `±3` degrees of twist `CRTRGHT` (34)
or `CRTLFT` (31) at the strip's ends, doubled past `±90`.

**Every one of those draws is into element 28's own surface, and clipped
by it** (read 2026-09-06). The two arguments `0x73` and `0x10` are dead —
`0x10033CCB` copies each over itself and nothing reads them again. The
position comes from the element's surface `+0xA4`, which the set-up
`0x100330E8` takes and which every blit (`0x100343DB`, `0x10034440`) and
fill (`0x10029FCB`) here is passed as its destination: the strip's centre
is `0.5` of that rectangle's width and its baseline `0.4` of its height,
the pair at `0x10099EE8` — `(0x8000, 0x6666)` in the image — put through
`0x1004AA30` as 16.16 fractions of the rectangle's size. The pixels a
degree, `[0x100AD31C]` at `0x10033173`, are the `COMPASS` shape's **own
width over 360**, so the art is a full turn of strip; at 640×480 it is
about 358 pixels against a rectangle of 180, and the rectangle is the
window through which a quadrant of it is seen. `[0x100AD320]` and
`[0x100AD328]` (`0x100331E5`) are `CMPMKR3`'s ink above and below the
baseline, and they set the twist band's height and the pitch arrows'
offsets, with `[0x100AD300]`/`[0x100AD304]` (`0x10033250`) `CRTUP`'s width
and height. **The band's width is `ftol(twist)` itself** — the angle
passed straight as a pixel count — while `CMPMKR1`'s offset is the angle
in pixels a degree; the two are not the same scale in the original
either.

**Open: which yaw the strip turns with** (2026-09-25). The owner, who
plays the original, reports the strip turning with the **torso** and the
green band pointing at the **legs**. The reading above says the opposite:
`0x100176CB` computes the strip's `heading` as
`fmod(fmod([[mech]+0x60], 360) + 360, 360)` (`0x1001775E`-`0x1001778B`) and
the band's `twist` as `fmod([mech+0x0C], 360)`, the pan ramp
(`0x10017798`-`0x100177AC`), and hands them to `0x10033CB7` at
`0x10032F2B`. This project had taken the actor's `+0x60` for the legs'
yaw. By the rule that an owner's account of the original outranks a
reading it contradicts, the client draws what he describes: the strip
from the legs' heading plus the twist, and the band and the twist-keyed
markers from the twist's negative, where the legs lie from the torso
(`hud_original::compass`). What is unread is which it is that `+0x60`
holds, or what step between the node and the strip this reading is
short of. The same disassembly finds `0x10033A56`'s markers keyed on the
target's bearing and not the twist (`CMPMKR1` at `centre + ftol([0x100AD31C]
* M)`, `M` the target's bearing from the legs or the torso), and nothing
drawn there without a target; the paragraph above and the client both
still key them on the twist. Neither has been flown against the original
side by side.

**The strip reads a bearing, the heading's negative** (fixed 2026-09-28, the
owner: facing north, the torso turned 90 degrees left read east). The
strip's labels rise to the right, `N`, `03`, `06`, `E`, as a compass's do,
and this client's headings rise to the pilot's left, so the client places
the strip at `−(legs + twist)` (`hud_original::compass_bearing`) and the band
and the twist-keyed markers at `+twist`, where the legs lie on that strip.
Before, a left turn read toward east and the band pointed away from the
legs (`imports/remake/compass1/compass-sheet.png` has the corrected
strip, standing and turned each way).

**The reticle** (`0x100333E1`): the selected slot's class record
(`0x1009A038 + class*0x68`). Not ready → `RCLINOP` (76). Ready: a class
with `+0x10 == 3` uses `RCLLOCK` (79) / `RCLNOLK` (82), any other
`RETICLE` (91) / `RCLTGT` (88). A direct-fire class (`+0x28 == 0`) shows
the second when a target is held and not unidentified, the distance is
inside the class's band `+0x4C..+0x50`, and the aim is within three of the
target in both axes; a lock class shows `RCLGLOC` (70) with `+0xE40 &
`0x80`, `RCLPLOC` (85) with `& 0x8000`, else `RCLNOLK`. The sprite is
centred where `0x10033E16` projects the aim. The lead marker is a cheat's,
off in the shipped game: see *The lead marker* (corrected 2026-10-01; this
line first said it drew for a ready lock-class weapon).

## The lead marker

Read 2026-10-01 from `mercsw.dll`. **Off in the shipped game**: the
overlay calls `0x10033319` only while `[0x100AD32C]` is set, a BSS word
(so zero at start) with four references in the whole file: three in the
cheat-code handler `0x10025CE4` (`0x1002600E`-`0x1002603E`, which flips
it and prints one of two messages; record 14 of the XOR-`0xA` table at
`0x10090360`, its stored strings two characters long in this build) and
the overlay's read. So the Classic HUD drawing none is the original.

**When the cheat is on**, it draws for an **actor** target (the target
handle's family `& 0xF00 == 0x200`, without `0x1000`) while the
**selected** weapon slot is ready (`+8 == 1`); **no class test** (not
lock-class, not direct-fire), no relation, identification or lock test.

**Where**: `0x10005CAA`, the AI's own lead routine (shared with
`0x100053AF`). With `c` the selected class's projectile speed (`+0x3C`,
units a tick), `v` the target's world velocity (movement `+0xE28`..
`+0xE30`, units a tick, the integrator's own), `d` the target's origin
less the shooter's: nothing if the target is still (every component under
1e-7); `s = |v|`, negative where `d·v` is (closing), the whole speed, not
its radial part; the flight time `t = R / (c - s)` (2.0 where `|s| == c`),
`R` the shooter's slant range to the target (`+0xC4`, refreshed each
update); only where `0 < t`, `t <= ` the class's lifetime (`+0x5C`, ticks)
and `t >` this frame's ticks; **the point is the target's position plus
`v` times `t` truncated**, no gravity, no iteration, the shooter's own
motion ignored. Where no point is written the routine leaves its outputs
unset, and the marker projects stale stack values (about the world's
origin).

**How**: projected by `0x1006ABCD`, nothing drawn off screen (no edge
marker), then shape `93 + [0x100E2968]` (the resolution index) at the
point, frame 0, no remap. **93 is `RETICLEK`**, the third of the
`RETICLE` triple (a 33 by 33 reticle, colours 13 to 15), and 94 and 95
are the radar's `RGPE` and `RGPE6`: so at 640 by 480 the marker is **one
pixel of colour 10**, at 320 by 200 a copy of the high-resolution reticle,
at 1024 by 768 a 2 by 2 dot. A developer's leftover, not an authored
marker. (`mercs_assets::hud_art::SHAPES_DRAWN` lists 93 among the
reticle's bases, which it is not; nothing here draws it.)

**What this project builds** (2026-10-01): the Classic HUD draws none, as
the shipped game. **The Enhanced HUD draws one, on by default** (the
owner's call; its own switch on the Graphics tab): the prediction above,
ported as `mercs_sim::lead::predict`, for the held actor target and the
selected weapon while ready and **unguided** (a guided weapon homes, so a
lead would mislead: this client's filter, not the original's), drawn at
the target's middle as its box is, a small ring in the target's colour
(`enhanced_hud::lead_marker`).

**The three lock bits are three different quantities**, recovered
2026-09-06 and specified in
[weapons and projectiles](weapons-and-projectiles.md), *The lock's
lifecycle*: `0x8000` is the aim inside the +/-16 degree cone **this
instant**, `0x40` is the two-second dwell running, and `0x80` is the lock
itself. So `RCLPLOC` is not a weaker lock than `RCLGLOC` — it is the
reticle for an aim that is on the target with the dwell still to run.
**The target boxes** (`0x100338D9` for the target, `0x10033594` for the
second target at `[mech]+0x104`): an actor through `0x10033E92(actor,
relation)`, a static through `0x100340EF`, a nav point at `0x10033994`
with `TGTNP` (196) on screen and **`TGTOFFF` (202) off it** — the marker
arm loads that pair outright at `0x10033994`/`0x1003399B` and never calls
`0x1002A7C1` for a relation, so a nav point past the edge draws the
*friendly* arrow whatever else is on the frame. `TGTOFFP` (208), the
fourth off-screen shape, is authored and unread. An actor's box: its
position projected
through `0x1006ABCD`; **off screen**, clamped to the edge and marked with
`TGTOFFF` (202), `TGTOFFN` (205) or `TGTOFFE` (199) by relation 0, 2 or
other; **on screen**, half-size `camera+0x94 * chassis extent (+0xE1C) /
depth`, unbounded and unfloored (corrected 2026-10-15, A7: an earlier
reading said "at least `camera+0x84 / 2`"; the bound is the static arm's,
and an upper one), with the four corners `TGTGP1..4`
(151, 160, 169, 178) for a friendly, the `N` set (157, 166, 175, 184) for
a neutral and the `E` set (154, 163, 172, 181) otherwise, at the box's
corners. `0x10033783` runs a **lock-on animation** when the target
changes — three rectangles spun 15° and 30° a tick and shrunk from the
screen — whose draw `0x10033779` is an empty function in this build.

**A nav point under the Enhanced HUD (19 December 2026).** The game gives a
navigation marker no side (`mercs_app::hud`'s `relation_of(None)`, the
original's own fall-through), so the Enhanced HUD's target box drew a held
nav point with an enemy's four red corners and its name in red. On a
tester's ask, with the owner's word, a nav point is marked there in the
HUD's yellow instead: a diamond with its letter, doubled when it is the
one held, its name over it in yellow and its range under it; off the
frame a yellow chevron; on the compass, the dash radar and the cockpit's
map the same diamond, doubled when held, dimmed once reached. A box's
corners stay with the things one fights. Classic keeps the original's
`TGTNP` (the green "NAV" sprite over its ringed mark) and `TGTOFFF`, as
above. Neither HUD marks a nav point on the frame while it is not the one
held; only the compass and the radar show the others. Presentation only
(`enhanced_hud::nav_mark`, `nav_box`).

**The full-screen map under the Enhanced HUD (20 December 2026).** The map
(`F3`, radar mode 4) is the recovered radar's drawing in both presets, and
under the Enhanced HUD its own nav lists stay empty (*The radar*), so it
showed no nav point at all. On the owner's word it now carries the HUD's:
`compose_map` lays the Enhanced HUD's own list, `HudState::nav_points` (the
one the compass and the radar draw, so the map and the HUD cannot
disagree), over the overlay, each as `nav_mark` draws it, the yellow
diamond with its letter, doubled when held and dimmed once reached.
Each stands where the recovered map stands a contact: the pane the whole
frame, its range across the frame's width, north up, the player at the
middle. One past the frame is pinned a little inside its edge along its
bearing, as the HUD's radar pins one at its rim; at the map's widest range
(1,000 m across) most of a mission's nav points are. The list keeps what
the HUD's list keeps, an actor's temporary markers included (item 65's
reading; the owner kept that difference). Not drawn on the damaged map's
static frames, whose HUD is off, nor on a dead Mech's. Classic's map is
unchanged. Presentation only (`enhanced_hud::map_nav_places`,
`map_nav_points`).

**The corners close in, in both builds (read 2026-10-16, wave 5 B8).** The
16-bit arm computes the half-size in floating point
(`0x10033F67`–`0x10033F87`) and blits each corner shape at the point `±`
it, rounded by `_ftol` (`0x1003402B`–`0x100340E3`, through `0x10034376`);
the 8-bit arm takes the half in integers (`0x10025B38`–`0x10025B67`, kept
in `esi`) and blits the four corners at `x ± esi`, `y ± esi`
(`0x10025BEE`–`0x10025C40`, through `0x10025E40`). Neither compares it with
anything, so a far target's four corners meet at its point. This client
held the half at eight pixels (`target_anchor::screen_by`) and the
original HUD's drawing at two (`hud_original::target_box`). Since B8 (the
owner's Q16 of stage 3: "we'll follow the original under classic") the
floor follows the HUD the flight draws: **none under the original's HUD**
(Classic's column), and this client's eight under the Enhanced HUD, whose
brackets are held at 22 to 60 pixels anyway (`target_anchor::Floor`,
`MERCS_TARGET_BOX_FLOOR=8|none` for a flight). The drawing's two-pixel hold
is gone. Presentation only: the box reaches no recording.

**In a headset** the Enhanced HUD's box, its lock and the lead marker are
drawn in each eye at the eye's own projection of the target (the half-size
above, in that eye's pixels), and since B8 sized by angle
(`vr_hud_place::target_marks`): by default at the head HUD's own scale,
0.76 of the desktop's angle at the HUD's 55 degrees, where they drew 2.5
times the desktop's angle on the owner's Steam Frame before (the eye's
height over 1,080 lines); the aim mark over the reticle with them. The
original's HUD is not drawn in a headset.

**What an actor's box is centred on, read in both builds (2026-10-05,
wave 4 N03).** The actor arm projects the object's own
`+0x50/+0x54/+0x58` (`0x10033E98`–`0x10033EB0`; the 8-bit build's
`0x10025A90` reads the same three fields) with nothing added; the
half-size reads the movement record's `+0xE1C` through the object's `+0x20`
(`0x10033F6A`; 8-bit `0x10025B38`). That position is the origin the
physical update installs (`0x1003984D`–`0x10039866`; 8-bit
`0x10029D43`–`0x10029D5E`): the support plus field 0 (`+0xE00`), replaced
by field 0 for class 2 and lowered by the class 8 throttle, which is where
the model's root is drawn. So **a hovering helicopter's box is on the
helicopter in the original**, in both builds. The static arm
(`0x100340EF`) takes its node's world sphere through `0x10003C5E`, centre
and radius, for both the point and the size.

This client centred every actor's box half an extent (`+0xE1C`) above its
position, which is right for a Mech, whose position is its feet. A vehicle's
position is its model's frame, the root's authored height below the origin
(`ChassisSpec::rest_height`). `AIRCRFTA`, the helicopter of `bet1`, `bet2`,
`bet5`, `iva2`, `iva4` and `sur1` (eleven actors), authors field 0 and its
root both at 10,000: its frame rests on the support and its model spans
10,031..10,495 above it, so its box sat on the ground with the helicopter
100 m over it, in the Classic HUD, the Enhanced HUD and each VR eye alike.
The owner reported it on 2026-10-05. Since then a vehicle of raw class 2, 4,
5 or 8 is centred on its origin, `MechState::origin_lift` over its position
(`mercs-client/src/target_anchor.rs`), in every preset: the box, the target
pane's camera and the Enhanced lead marker's height. A Mech keeps half its
extent above its feet (field 0 would be the original's; not changed here).
The census (`mercs-app/tests/integration/airborne_targets.rs`) finds 74
vehicles in the shipped missions: the old centre's box missed the eleven
`AIRCRFTA` and held the rest, the origin's holds all 74; the tanks', the
DropShips' and the fighters' boxes move down to their origins (a `TANKB`'s
from 1,500 over its position to 290). `MERCS_TARGET_ANCHOR=middle` restores
the old centre. **A static's box is not changed**: it is still centred
half an extent over its placement's origin, with the extent of whichever
actor shares its slot number (`Client::chassis_extent`), where the original
takes its sphere; 254 of 1,468 statics with a sphere have their contact
position outside it. The two helicopters authored as statics (`wol1scn1`,
`bet4scn1`) are within their spheres.

**The three box rules measured (2026-10-12, wave 5 A5; the owner's Q5-Q7)**,
in `mercs-app/tests/integration/box_rules.rs`, tables in
[box-rules/](../world-assets/box-rules/):

- **Vehicles, the original's rule kept for every one (Q5).** All 74
  placements of 13 chassis in every scene that places them: the box on the
  origin holds the model's middle and covers its whole height for every
  one; no outlier. Some boxes are generous for their model (a DropShip's
  40 m half-size over a 23 m model), which is the original's `+0xE1C`.
- **Statics, the sphere rule measured, not adopted (Q6).** Of 1,467
  statics with a drawn standing model, the client's box (half an extent
  over the contact position, the slot-sharing actor's extent for 375 and
  the 900 stand-in for 1,092) holds the model's middle for 988 (67%) and
  covers it whole for 311 (21%); it is too small for 27% and too big for
  16%. The sphere's box holds and covers all but four, at a mean half-size
  1.2 times the model's.
- **Mechs, field 0 not adopted (Q7: "If it's a regression over what we
  currently have, we'll disregard it").** Over 51 chassis at standing, the
  run cycle's lowest and tallest, jumping and fallen at 66 and 82 degrees,
  field 0 is no worse in 51 of 306 cases; its centre sits a median 10 cm
  over the current one, it covers up to 0.10 less of the model and loses
  the model's middle in five fallen cases while gaining two. The current
  rule stays.

**The static arm read whole, in both builds (2026-10-14, wave 5 A6).** The
16-bit arm (`0x100340EF`) projects the sphere's centre, takes the half-size
`camera+0x94 x radius / depth` (`0x100341D8`-`0x100341EA`) and **holds it
to at most `camera+0x84 / 2`** (`0x100341ED`-`0x10034211`: the box is
replaced by the bound only when it is larger); `+0x84` is half the view's
width (`0x1006A8E2`-`0x1006A915`, `(right - left + 1) / 2`), so a static's
box is at most half the view across. The actor arm (`0x10033E92`) has no
such bound. The 8-bit build's static arm, `0x10025C50`, reads the same
sphere through its accessor `0x10002510` (`+0x34..+0x3C`, `+0x40`), holds
the box to the same bound (`0x10025D43`-`0x10025D4F`) and **halves the
radius first** (`sar esi, 1`, `0x10025D16`); its sphere is the same
quantity as the 16-bit's (`0x100027A0`: the middle of the vertex box and
the furthest vertex's distance, `fsqrt` at `0x1000294E`). So the 8-bit
build draws a static's box about 0.6 times the model's size, inside it
(the census's third row: the middle held for 1,462 of 1,467, the whole for
none). **The sphere rule is Classic's recovery, Titanium's 16-bit
build**; this client's placement box is a stand-in. It is still the
default in every preset until the owner has seen the side by side renders
(`--probe static-box-review`, `MERCS_STATIC_BOX_REVIEW`):
`MERCS_STATIC_BOX=sphere` draws the 16-bit box (with its bound),
`sphere8` the 8-bit one, in the desktop HUD, the Enhanced HUD and each VR
eye alike (`mercs-client/src/static_box.rs`). The target pane already draws
a static from its sphere (*The static arm*, above).

**An actor's box is the same size from every bearing, in both builds (read
2026-10-15, wave 5, A7).** The 16-bit actor arm (`0x10033E92`) copies the
object's `+0x50..+0x58` and hands them to `0x1006ABCD`, which subtracts the
eye (`0x100B6844..0x100B684C`), turns the difference by the view's three
rows and writes the third, **the view depth**, back into `z`
(`0x1006AC54`-`0x1006AC7C`); the box's half-size is then
`camera+0x94 x +0xE1C / z` (`0x10033F67`-`0x10033F87`), and the corners go
at `x +/- half`, `y +/- half` (`0x1003402B`-`0x100340E3`) with no bound and
no floor. The 8-bit arm (`0x10025A90`) projects through `0x1005F550`,
which likewise writes the depth into its third argument
(`0x1005F649`), and takes `camera+0x94 x +0xE1C` (`imul`, `shrd 8`) over
it (`idiv`, `sar 6`, `0x10025B38`-`0x10025B67`): the sequence its own
static arm uses (`0x10025D24`-`0x10025D38`) without that arm's halving
(`sar esi, 1`) or its bound, so **the 8-bit build sizes an actor's box as
the 16-bit does** (unlike a static's). The box is the target's extent over
its depth, whatever the bearing.

This client measured it by projecting the point moved along **world `x`**
(`target_anchor::screen`), so a target due east or west of the eye, where
that step runs along the line of sight, drew the eight-pixel floor whatever
its size or range (found by A6). The owner, Q23 of stage 2b: "Yes, fix it
in both presets." Since A7 the point is moved along the eye's horizontal
right, which leaves its depth unchanged (`target_anchor::depth_half`, the
measure A6 built for the statics' sphere), so the half-size is
`focal x extent / depth` from every bearing, pitch and head roll: the
desktop HUDs and each headset eye, every preset. `MERCS_ACTOR_BOX=axis`
draws the old rule as the control; `--probe actor-box-review`
(`MERCS_ACTOR_BOX_REVIEW=CHASSIS[:metres]`,
`MERCS_ACTOR_BOX_REVIEW_BEARINGS`) draws the cockpit at four bearings under
each. **The eight-pixel floor is this client's**: neither arm has one (the
Classic HUD's corner sprites would close onto each other); the Enhanced HUD
holds its brackets between 22 and 60 pixels at 1080 lines whatever it is
given. A census of what else sizes by a world axis: the static box (the
eye's right since A6), the lead marker, the reticle and the shot marks
(points, no size), the radar and the map (drawn in their own plan), the
target pane (a camera three extents out), the falls (moved across the ray)
and the headset HUD's placement (the eye's own axes) carry no such step.

**Read to the instruction on 2026-09-12**, after the owner reported the
flourish as present in the original game and this project as not having
it. The mechanism, whole:

- three ten-dword records — the current rectangle at `0x10099EF0`, last
  tick's at `0x10099F18`, the tick before at `0x10099F40` — and each tick
  copies the chain along by one with two `rep movsd`, so the three are the
  same rectangle at three ages;
- each is spun and handed to the draw: the newest and the middle by
  **15°** (`add eax, 0xF` at `0x1003381F` and `0x1003387E`) and the oldest
  by **30°** (`add eax, 0x1E` at `0x100338A5`), all against `idiv 0x168`;
- the newest also shrinks, its `+0x08` and `+0x0C` each reduced by
  `+0x10 × [0x100A6644] >> 16`, and the animation runs while that `+0x0C`
  is above zero (`0x10033803`, `0x10033870`, `0x1003389C`);
- a target change seeds it: `0x10033790` compares the handle against
  `[0x10099F14]` and on a difference loads the rectangle from
  `[0x1025F058]` and `[0x1025F05C]` and sets `[0x10099F10]`. Both of those
  are **BSS** — written at video initialisation rather than compiled in —
  which is what *shrunk from the screen* means: it starts at the display's
  own size;
- the newest record's `+0x00`/`+0x04` are refreshed from the caller's
  `[ebp+0x10]`/`[ebp+0x14]` every tick, so it closes onto where the target
  **is**, not onto where it was when the lock was taken.

**And the draw really is empty.** `0x10033779` is `push ebp; mov ebp, esp;
sub esp, 8; mov esp, ebp; pop ebp; ret` — six instructions, the argument
untouched. So Mercenaries Titanium computes this animation every frame and
draws none of it. The owner is the authority on what he has seen, and the
reference build is the one that cannot be showing it to him; the likeliest
reading is that the draw was live in an earlier release and stubbed for
this one.

`mercs_render::hud::LockOn` reproduces the geometry and this project
supplies the pixels, because there are no pixels here to reproduce.

### The target pane's shading

Read 2026-09-06, after the owner reported the pane drawing its target
fully textured where the original's is shaded by damage.

`0x100665E4`: when the pane's display mode `[0x100A0544]` is **1**, the
render mode `[0x1009E944]` is set to **3** (and `[0x1009E948]`, the
dynamic lights, to 0); any other display mode leaves the render mode 0.
**`[0x100A0544]` is 1 in the image**, so the pane opens shaded, which is
what the owner's screenshot of the original shows.

Render mode 3 reaches a different colour path in the face submission
(`0x1001B1FE`–`0x1001B2A1`): instead of the face's image it takes a flat
palette index from the node's own flags and damage — `& 0x200` gives 7,
`& 0x400` gives 11, and `& 0x100` takes the node's damage level, the high
nibble of `[object+0x20][0]`, and yields `4 + 3` below level 1, `0 + 3`
below 12 and `8 + 3` otherwise, with `0x1000` set in the high half as the
flat-colour marker. A node with none of those flags is 8.

So a section is **7** while untouched — the blue ramp's brightest, which
is why the original's pane shows a solid blue Mech — **3**, amber, once
damaged, and **11**, red, when badly damaged: the same three bands the
wireframe's overlays use, with blue where the wireframe leaves its own
ink alone. **Not read**: which node flags `0x200` and `0x400` are, and
where `[object+0x20][0]`'s nibble is written.

## The target keys

Read 2026-09-06. The action table at `0x10095148` names ten targeting
actions and the shipped `GAMEKEY.MAP` binds six of them:

| Action | Id | Key | Handler |
| --- | ---: | --- | --- |
| `NEXT_TARGET` | 100 | `t` | `0x100273C8` |
| `PREV_TARGET` | 101 | `r` | `0x100273D4` |
| `RESET_TARGET` | 102 | — | `0x100273E0` |
| `TARGET_NEAREST_ENEMY` | 104 | `e` | `0x100273EC` |
| `TARGET_FRIENDLY` | 105 | `f` | `0x10027404` |
| `TARGET_AT_RETICLE` | 106 | `q` | `0x1002741C` |
| `TARGET_LAST_SHOT` | 107 | — | `0x100273F8` |
| `RESET_TARGETTING` | 62 | `CTRL+t` | `0x10026E7D` |
| `INSPECT_TARGET` | 41 | `i` | `0x10026D8D` |
| `TOGGLE_TARGET_DISPLAY` | 18 | `F4` | `0x10026C90` |

**Each handler only raises a request byte**, in the block at
`0x100A7B00`: `+0x1C` next, `+0x1D` previous, `+0x1E` reset, `+0x1F` at
the reticle, `+0x20` friendly, `+0x21` nearest enemy, `+0x22` last shot.
The control update packs those into the command word at
`[0x100A6C68]+7` as `0x10`, `0x20`, `0x40`, `0x80`, `0x100` and `0x200`
(`0x100211F9`–`0x100212AA`), which is the network path. **What consumes
those flags to move the lock is not read**, so the order `NEXT_TARGET`
walks is not recovered; this project cycles the live placed actors in
world slot order, which is the only ordering a mission has, and says so
at `MissionRuntime::target_candidates`.

**The original binds no key to the torso at all** — it is driven from the
mouse and the joystick — so `Q`, `E`, `R` and `F`, which this client had
used for panning and tilting, are free for the targeting keys they are
in the original; the client's keyboard torso nudge moved to the keypad.

## The radar

`0x1004F56D` steps a mode machine `[0x101087A8]` (0 off; 1 and 2 the
two radar sizes; 4 the map) toward the requested `[0x101087B0]`, with
the descriptors at `0x1009E768[mode]`. Each descriptor carries the
radar's rectangle as 16.16 fractions of the screen — mode 1
`(0.02, 0.02)` to `(0.26, 0.34)`, mode 2 `(0.13, 0)` to `(0.87, 1)`, the
map the whole screen — its range `+0x18` (200 000 units, zoomed between
50 000 and 400 000; the map 100 000), a sprite table at `+0x70` and a
colour table at `+0x74`. Read in full on 2026-09-06; built the same day.

**The keys.** `NEXT_RADAR_MODE` (`0x10050AF8`) requests `(mode + 1) mod
3`, and nothing while the map is up; the map toggle (`0x10050BA6`)
requests 3 from a radar mode and 5 from the map. The stepper's arms
(`0x1004F7C7`): 0, 1 and 2 set the mode; 3 enters the map — saves the
frame function `[0x1009E964]`, installs the map's (`0x1004F7DF`), plays
a sound and requests 4; 4 sets the mode and restores three view words
(`0x1009E124`, `+0x128`, `+0x12C`) it had saved; 5 leaves — restores the
frame function and requests the mode the map was entered from
(`[0x101087A0]`). A destroyed player (`+0x14 & 6`) leaves the map at once
(`0x1004F61F`). The zoom keys (`RADAR_ZOOM_*`) are not read. **The
keys themselves** are in the shipped `GAMEKEY.MAP`, which binds the
action names of the table at `0x10095148` (190 five-byte records: a
name pointer and an action byte): `NEXT_RADAR_MODE` `F2`,
`RADAR_MAP_TOGGLE` `F3`, `RADAR_ZOOM_IN` `x`, `RADAR_ZOOM_OUT` `SHIFT+x`.

**The plan is the map's alone**, `0x1004F986` (read 2026-09-06, after
the owner reported that the original's HUD radar carries no plan and its
`F3` satellite link does). The radar's frame sets the plan projection up
for **every** mode — `0x1004C4A0` at `0x1004F97E`, which the blips need,
because `0x1004CA17` projects them through the same camera rows — and
then:

```text
1004F986  cmp [0x101087A8], 4        ; the mode
1004F98D  jne 0x1004FA4D             ; not the map: straight to the overlay
          ...                        ; the map: clear the fog, install its
          ...                        ; three functions, fill the screen
1004FA45  call 0x1004C64C            ; the plan render
1004FA4D  ...                        ; the cone, the blips, the rim, the range
```

So for the two radar modes the frame renders **nothing**: the pane keeps
whatever the main view left in it and the two-dimensional half draws the
rim, the cone, the icon, the blips and the range over it. There is no
setting involved and no mission in which the HUD's radar carries a plan.

**A correction to an earlier entry here.** The in-render HUD pass
`0x10017574` does gate its call on `[0x100AEA44]+9` at
`0x10017642`–`0x10017659`, and a first reading of this section took that
for the reason the HUD's radar is bare. It is not. `[0x100AEA44]` is the
**difficulty record**: `0x10046987` loads `MW2NET.CFG` into it for a
network game (`[0x100A6C3C]`, from the session's `+6`, and
`FirstNetwork()` is logged two calls later) and **`mw2dif.cfg`** for
single-player, both through `0x10024CF0`, which allocates 23 bytes and
reads the file over them. The shipped `mw2dif.cfg` is exactly those 23
bytes, and single-player then **forces** `+9`, `+2` and `+3` to 1
(`0x10024DA9`–`0x10024DC3`). So `+9` is *set* in ordinary play; what it
gates is the **map pane** (mode 6, `0x1003EB67`), the radar's **zoom**
(`0x10050C05`) and the in-render pass's call, all of which are therefore
on. The mode test at `0x1004F98D` is what keeps the plan off the radar.

**The in-render pass also renders the panes**, and only some of them:
after the radar it walks all thirty-four elements and calls the running
draw of each whose mode `+0x30` is **3 to 8** (`0x10017686`), which is
the four camera views, the map pane and the target pane — the modes
that need a second camera. The rest are two-dimensional only.

**The frame, `0x1004F802`,** runs twice a frame from the radar
element's draw (`0x10051403`): once inside the render — `[0x100A6670]`
is 1 from `0x10047392` to `0x10047413`, and the in-render HUD pass
`0x10017574` is called at `0x10047405`, *after* the frame function —
where it renders the world's plan, and once from the two-dimensional
pass (`0x100176CB`), where it draws the cone and the overlay. Mode 0, or
no descriptor, draws nothing. Otherwise it copies the descriptor's
rectangle into the viewport table `0x100B6660` at the descriptor's slot
(`+0x08`: 8, 9, 10; stride `0x14`, five dwords) and builds the plan
camera's view, six words at `0x1004F888`–`0x1004F942`:

- **position** `(x, range, z)`: the player's node origin (`0x1005A74F`
  off the object's `+0x44` node, its `+0x60/+0x64/+0x68`) for `x` and
  `z`, and **the range itself for the height** — the camera sits `range`
  units above `y = 0`, not above the Mech (`0x1004F94B`: the range as a
  float into the view's `+0x04`); with the debug command `lx`
  (`0x10025F6F`, `[0x101087B4]`) the view block's own `x` and `z`;
- **angles** heading, pitch and roll at `+0x0C`, `+0x10`, `+0x14`: the
  heading is the player's `+0x60` (the yaw of the rotation triple) in
  the two radar modes and **0 in the map**, north-up; pitch `90.0`
  (`0x42B40000`, straight down); roll 0;
- **the far distance**: the range, less `[0x100AF974]` when that is
  negative — `PLNT +0x30` less a thousand (`0x10071055`, `0x1004F548`),
  the height the plan reaches below zero. Zero or positive leaves the
  far at the range, which is the depth of `y = 0`.

`0x1004C4A0(view, slot, range, far)` sets the plan projection: units a
pixel `[0x101FD3B8] = range / (right − left + 1)`; the slabs
`[0x101FD3A0/A4] = ∓range / 2` and `[0x101FD3A8/AC] = ±(bottom − top +
1) × units_a_pixel / 2`; near `0` and the far into `[0x101FD3B4]`,
whence the view block's `+0x40`; the view block saved (`0x39` words to
`0x101FD2A0`) and the camera copied in; `0x1006B244(slot)` sets the
block's viewport to `(0, 0, w, h)` and the screen rectangle at
`0x1025F040`; the function table `0x1009E910` saved (`0x1A` words to
`0x101FD3C0`) with the cull replaced by `0x1004C734` and the vertex
emitter by `0x1004C8C6`; then the view set-up `0x1006A86A`,
`0x1006AAC2`, `0x1006A310`. `0x1004C6C3` restores all of it after.

**The projection is orthographic.** The emitter maps a transformed
vertex's view-space `x` and `y` to pixels as `ftol(v) / units_a_pixel +
centre` (`0x1004CBA0`), `y` from the viewport's bottom, and never
divides by depth; it writes the four clip bits against the viewport's
edges. The contact projection `0x1004CA17` runs the same arithmetic on
a world point through the camera's rows at `0x100B67FC`, so a blip lands
on the body it marks. **The cull** `0x1004C734` rejects a node whose
hidden bit is set (1), whose sphere lies before the near (`depth + r <
near`, 4) or past the far by depth (`depth − r > far`, 5) — no
straight-line far test — or beyond either slab: `|side| − range/2 > r`
(6) and `|up| − h/2 > r` (7). So the plan is a box `range` units wide
and `range × h / w` deep about the camera's axis, at `range / w` units a
pixel, its top the heading's forward and its right the camera's right.

**What it draws.** The frame driver `0x1004C64C(0)`: no ground quad
(the `flags & 1` arm is skipped), the grid gather `0x10048150` — the
whole world list — and the grid pass `0x100560BF` over each bucket
through the ordinary model draw, so every placed node the slabs keep,
the actors, the projectiles and the effects; then `0x10002199`. **No
backdrop, and no fill for the two radar modes**: nothing paints the pane
before the plan, so the models are drawn over whatever the main view
left there. **The map fills the screen first** (`0x1004FA29`, four
vertices through `0x10004DBA` in the float palette's entry `0xD0` at
`0x102880C0`), clears the fog flag `[0x1008FCF0]` for its plan
(`0x1004F993`), installs three functions of its own (`0x1009E968` =
`0x10050CB6`, `+0x970` = `0x10050D4F`, `+0x974` = `0x1005100A`, unread)
and holds the camera mode at 6 around `0x1001F099` (unread). **The two
radar modes draw with the fog flag as the main frame leaves it, on**
(`0x1001C144`; the render sets it again at `0x1004741D`, after the HUD's
in-render pass). The view set-up recomputes the fog scale for the camera
height, which is the range, and at that height every vertex lies about
`range` deep: on `lut4` the byte is 1 of 255 and the plan is drawn in the
fog colour.

**`[0x100A6670]` is the in-render flag, not the device.** It is written
in exactly two places — set at `0x10047392` and cleared at `0x10047413` —
and every one of its twenty-nine readers is a test of *which of the two
passes am I in*. An earlier reading here took it for an acceleration
flag and said the sprite and rim below were the software path's; they
are not, they are what the two-dimensional pass always draws. The same
correction applies to the pane arms (`0x1003EB04` and its siblings),
whose label sprite is likewise the two-dimensional pass's and not a
software fallback.

**The rim and the range readout** (`0x1004FA8E`–`0x1004FAD6`, the
two-dimensional pass only). The descriptor's `+0x7C`..`+0x88` hold small
integers in the image, `2 4 6 8` for the radar modes and `0 3 5 7` for
the map; `0x1004F457`–`0x1004F4BE` replaces each with
`0x1009E138[value]` at set-up, which is why a scan for writers to those
fields finds none. The two sets are a **circle** family and a
**rectangle** family of the same four operations:

| Field | Radar modes | The map | What it does |
| --- | --- | --- | --- |
| `+0x7C` | `0x1004BB40` | none | draws the boundary |
| `+0x80` | `0x1004BC7A` | none | is this point inside it |
| `+0x84` | `0x1004BD21` | `0x1004B71F` | clamp this point onto it |
| `+0x88` | `0x1004BE21` | `0x1004B7D9` | the point on it at this angle |

`0x1004BB40(rect, colour)` draws the boundary as an **ellipse inscribed
in the pane's width**: centred at the pane's own centre, `width/2 − 1`
across and that times `[0x1009E90C]+0x44` down, through `0x1007E722`, in
the colour table's entry 12, which is 2 on every descriptor. So the two
radar modes are circles and the map is the screen's rectangle.
`0x1004BC7A` is the matching inside test, `dx² + (dy / aspect)² ≤ r²`, and
`0x1004FE80` — the blip draw — **returns without drawing when it fails**,
so a contact in the pane's corner is not on the radar at all; only the
target's off-boundary marker is drawn, clamped on with `+0x84`
(`0x100503B4`).

**`[0x1009E90C]+0x44` is the display's pixel aspect**, `0x1005B5B0`:
`height × 4/3 / width` of the display mode, so 1 at 640×480 on a 4:3
screen. `0x1006A993` folds it into the vertical `K` and `0x1001C615`
into the target box's half-height, and it is what keeps the radar's
circle round and inside its pane at any resolution.

`0x10050909` writes the **range readout**: `sprintf("%s%3.1lf%s")` with
the descriptor's prefix `+0x3C`, **half the range** — the radius the rim
stands for — and `+0x54` `km` when that is at least 100,000 units or
`+0x50` `m` below it, drawn at `+0x60`/`+0x64`, which `0x1004F2B0` has
turned from 16.16 fractions of the pane's size into pixels inside it
through `0x1004AA30`. The shipped prefixes are `R: ` for the two radar
modes and `Range: ` for the map, so the default radar reads **`R: 1.0km`**
— 200,000 units across, a kilometre of radius.

**The overlay**, in the two-dimensional pass (`0x1004FA4D`–`0x1004FA89`):
the cone `0x10050677(descriptor, bearing)` — two lines from the
rectangle's centre to its rim (`descriptor+0x88`, so **onto the circle**,
not into the pane's corner) at `bearing ± atan(1 / K)`, 45° for the view
block's `K` of 1, in the colour table's entry 11, which is 1 on every
descriptor. The bearing is turned to the screen's convention first,
`90 − bearing` (`0x1005070C`, `[0x100881D8] = 90.0`). The bearing is `player->+0x20->+0xC`,
an angle relative to the legs — the radar modes take it as it is and the
map adds the legs' `+0x60` (`0x1004F8C2`) — read as the torso's twist;
a destroyed player (`+0x14 & 0x16`) draws no cone in the map. Then
`0x1004FD8C`: the player's icon `RUSERGP` (145, the table's first entry)
at the centre, then every object with `+0x14 & 0x1400` set and `& 0x800`,
`& 0x4000` and `& 0x16` clear (`0x1004FF5A`) projected through
`0x1004CA17` and drawn by relation and kind from the table — `RGPF`/
`RGPE`/`RGPN` (97, 94, 100) for group members, `RTGTGPF/E/N` (118, 115,
121) and `RTGTGTF/E/N` (127, 124, 130) for the current target,
`RTGTNP`, `RRTGTNP`, `RNP`, `RRNP` (133, 109, 103, 106) for nav points and
`RTGTOFF/E/N` (139, 136, 142) for a target past the rim — the only
contact drawn outside the boundary. The two-dimensional pass then draws
a sprite from `descriptor+0x78` (−1, none, on every shipped descriptor)
while the element blinks, and the rim `descriptor+0x7C(rect, colour 12)`
and the range readout after; see above for both.

**The nav points on the radar** (read 19 December 2026, `0x1004FD8C` to
`0x10050676`). The overlay's order is: `0x100504B4`, the **marker loop**;
then, unless the mode is 4, the icon and `0x1004FF5A`'s actor and static
loops; then `0x10050131`, the **target draw**, in every mode. The sprite
table at `descriptor+0x70` (`0x1009E310`, `0x1009E368`, `0x1009E3C0`, the
same 21 entries on all three) is seven rows of three, a row's entry chosen
by relation or by *reached*: `145 145 145`, `97 94 100`, `118 115 121`,
`127 124 130`, `133 109 133`, `103 106 103`, `139 136 142`.

- **The marker loop** walks the marker table (`0x10246080`, stride
  `0x54`) to its live count `[0x100B18C4]` and takes a marker whose group
  `+0xC` is the local player's (`[0x10090698]`), whose `+0` is set (in
  use), and whose flag word `+0x24` has **bit 0 clear** — an actor's
  temporary marker is skipped. Its position is its node's (`+4`, through
  `0x1005A74F`) when it has one, else `+0x18`..`+0x20`; projected through
  `0x1004CA17` and **drawn only inside the boundary** (`[descriptor+0x80]`),
  in table `+0x30` — entry 12, **`RTGTNP` (133)** — or `+0x34`, entry 13,
  **`RRTGTNP` (109)**, when `0x100500F1` says reached. `0x100500F1(marker,
  [0x10090698])` is `+0x24 & 0x20` and then `(1 << group) | +0x26`, which
  is never zero, so it is *reached* alone. Every nav point of the player's
  group is drawn, the held one too; one past the rim is not drawn.
- **The target draw**, for a held marker (the targeting record's kind
  `0x100`, position `+0xC8`..`+0xD0`), takes row 5: inside the boundary
  entry 15, **`RNP` (103)**, or 16, **`RRNP` (106)**, once reached, drawn
  over the loop's blip; **past it, row 6's first entry, `RTGTOFF` (139)**,
  the friendly's off-rim mark (the marker arm sets no relation), clamped
  onto the boundary through `[descriptor+0x84]` at `0x100503B4`. It tests
  neither the marker's group nor its bit 0.
- **On the map** (mode 4) the marker loop and the target draw run as in the
  radar modes, through the map descriptor's rectangle; the icon and the
  actor and static loops are skipped there in this function. Whether the
  map's own three functions (`0x10050CB6`, `0x10050D4F`, `0x1005100A`) draw
  contacts is not read.

So the names say *target* for the shape every nav point wears and plain for
the held one's; the table, not the name, is what is drawn. **Built 19
December 2026**: `mercs_app::hud::radar_nav_in` lists the loop's markers and
the held one (`HudState::radar_nav_points`, `radar_nav_target`), and
`hud_original::radar` draws them in that order, in the radar modes and the
map, under the Classic HUD. The Enhanced HUD's map, which is this drawing,
keeps its own nav marks and does not draw these. Not reproduced: a marker
with a node is placed where its marker record says, the only position this
project keeps. The radar's actor target is drawn in row 3's shapes here
(`RTGTGT*`) and not over a row 1 blip; the original's target draw takes row
2 (`RTGTGP*`) for an actor or static with `0x1400` and without `0x800`, and
row 3 otherwise — not changed by this entry.

**The map's frame** (`0x1004F7DF`) is the mode step and the radar
element's draw alone; whether the two-dimensional pass draws the other
elements over the map is not read.

**Built by this project since 2026-09-06.** `mercs-client`'s
`Client::radar_plan` renders the plan into a pane-sized framebuffer —
the camera above, `Mat4::orthographic`, the slab cull as a `Frustum`
variant, the world through `world_seen`, the far the range less the
`PLNT` floor, the fog folded to the range — and blits it where the HUD
draws the radar; `hud_original::radar` draws the cone and the blips over
it, the cone at the twist; the map, on `F3` as the shipped `GAMEKEY.MAP`
binds `RADAR_MAP_TOGGLE` (and `NEXT_RADAR_MODE` on `F2`), replaces the
frame. The large mode's plan is drawn at a step of 2 (`MERCS_RADAR_STEP`). **The pane's right is the pilot's right**: the plan's camera is
the cockpit's pitched down, so its right is `−X` when facing `+Z`, and
the blips are projected in the same frame (`mercs_app::hud::radar_frame`);
an earlier build had them mirrored. `hud_original::radar` draws the rim, the range readout, the
cone onto the rim and the blips the rim's inside test keeps (2026-09-06,
after the owner's flight found the first two missing and the last
ungated), and `pixel_aspect` is `[0x1009E90C]+0x44`. **The plan is rendered for the map alone**, as
`0x1004F986` has it, and the map pane (mode 6) draws it too.
`MERCS_RADAR_FILL=black` and `MERCS_RADAR_FOG=off` bear on the map's
plan; `MERCS_RADAR_MODE` opens the radar in a mode, for the self-test.

## The unbuilt keys, resolved

Read 2026-09-06, at the owner's ask, for `INSPECT_TARGET`, the nav-point
keys, `JETTISON_AMMO` and the two zooms. Each action name is resolved
through the table at `0x10095148` to an action byte, then the byte-index
table at `0x1002781E` to a case, then the jump table at `0x10027676` to a
handler — the two-stage switch, so a case is not an action id.

| Action | Key | Id | Handler | What it does |
| --- | --- | ---: | --- | --- |
| `INSPECT_TARGET` | `i` | 41 | `0x10026D8D` | `[0x100A7B23] = 1`, which is the identification step's trigger |
| `JETTISON_AMMO` | `k` | 43 | `0x10026E30` | `[0x100AD348] = 1` |
| `COCKPIT_ZOOM_IN` | — | 44 | **the default arm** | nothing |
| `COCKPIT_ZOOM_OUT` | — | 45 | **the default arm** | nothing |
| `COCKPIT_RESET_ZOOM` | `CTRL+z` | 46 | `0x10026E3F` | `[0x100A7B70] = 1` |
| `NEXT_NAVPOINT` | `n` | 63 | `0x10026E87` | `[0x100A7B19] = 1`, the contact cycle over markers |
| `PREV_NAVPOINT` | `SHIFT+n` | 64 | `0x10026E93` | `[0x100A7B1A] = 1`, the same backwards |
| `RESET_NAVPOINT` | — | 65 | `0x10026E9F` | `[0x100A7B1B] = 1`, the same restarting |
| `RADAR_ZOOM_IN` | `x` | 70 | `0x10026ED9` | `0x10050BE5(1)` |
| `RADAR_ZOOM_OUT` | `SHIFT+x` | 71 | `0x10026EE8` | `0x10050BE5(2)` |
| `RADAR_RESET_ZOOM` | — | 72 | `0x10026EF7` | `0x10050BE5(0)` |

**Four of the five "write-only" flags have a reader after all**, found
2026-09-06 and withdrawing the paragraph that stood here. `[0x100A7B19]`,
`[0x100A7B1A]`, `[0x100A7B1B]` and `[0x100A7B23]` look unreferenced only
because no reader names them: the block based at `0x100A7AE8` is the local
player's **command block**, the thing every Mech carries a pointer to at
`+0x4C`, and every reader reaches these bytes as `mech[+0x4C] + 0x31`,
`+0x32`, `+0x33` and `+0x3B`. The per-Mech update `0x1003A449` spends the
first three on the nav-point cycler `0x10067E4C`; the identification step
`0x10067668` spends the fourth. The same correction retires the "packed
into the command word for the network path" reading recorded against the
targeting request flags — those are `+0x34`..`+0x39` of the same block. See
[the player's command block](player-command-block.md), which carries the
whole offset map.

`[0x100A7B70]`, the cockpit zoom's reset, is the one that really is
write-only: it is past the request bytes, in the part of the block the
camera reads as globals, and nothing reads it.

**The cockpit zoom's in and out are not handled at all.** Both resolve to
case 105, which is the switch's default arm (`0x10027640`: it tests
`[0x100A709C]` and hands the action word to `0x10049AB8`). The shipped
`GAMEKEY.MAP` binds neither, and binds only the reset — whose flag nothing
reads. **There is no cockpit zoom in this build**, and a client that offers
one is adding a feature rather than recovering it.

`[0x100A7B70]` is the one flag on this page that really is write-only, and
the claim was re-checked on 2026-09-06 against the discovery that the four
beside it are not: it sits past the command block's request run, in the
part the camera reads as globals, and `mech[+0x4C] + 0x88` reaches nothing.
This client builds a zoom anyway, at the owner's ask and labelled an
enhancement in [ADR 0012](../decisions/0012-cockpit-zoom.md).

### `COLLISION_WIREFRAME`, action 156

Read 2026-09-18. The handler (`0x10049EF8`) steps `[0x1009E948]` 0 → 1 → 2 → 0;
the target pane's render clears it (`0x100665F7`). Its only readers are the
surface colour callback `0x1001AFB0`, and only under a render mode
`[0x1009E944]` other than 0 — the image enhancement and the target pane's flat
shade. **1** colours each face by its descriptor's `+0x24` (0 to 7 → 13, 3, 6,
2, 8, 7, 15, 0xFF past that, the table at `0x1001B733`); **2** by the
category word `+0x00 & 0x10F` (`0x1001B060`). A developer's colouring of the
scene by descriptor, not a wireframe of its own. **Not built**: this project's
`MERCS_HITBOXES` answers the same question, and no shipped key map binds the
action.

### The radar's zoom, `0x10050BE5(mode)`

Recovered and buildable, unlike the rest.

```text
d = radar_descriptors[[0x101087A8]]        /* the current mode's descriptor */
if d is null:                       return
if byte[[0x100AEA44] + 9] == 0:     return  /* the session gate, as for the map */
switch mode:
  0:  d[+0x18] = d[+0x20]                   /* reset to the default range */
  1:  d[+0x18] /= 2                          /* in  */
      if d[+0x18] < d[+0x24]:  d[+0x18] = d[+0x28]
  2:  d[+0x18] /= 2                          /* out */
      if d[+0x18] > d[+0x28]:  d[+0x18] = d[+0x24]
```

`+0x18` is the range the plan already uses; `+0x20` is its default, and
`+0x24` and `+0x28` bound it. **All four are 32-bit integers**, the halving
included, and the three descriptors' authored values are:

| Descriptor | Modes | `+0x18`/`+0x20` | `+0x24` | `+0x28` |
| --- | --- | ---: | ---: | ---: |
| `0x1009E588` | 1, the small radar | 200,000 | 50,000 | 400,000 |
| `0x1009E630` | 2, the large radar | 200,000 | 50,000 | 400,000 |
| `0x1009E6D8` | 4, the map | 100,000 | 12,500 | 100,000 |

The map's maximum **is** its default, so its in key wraps straight back to
where it started after three presses; the two radar descriptors are
identical to each other and each keeps its own range, so zooming the small
radar does not move the map.

**There is a tail every arm falls through**, and the earlier reading
stopped short of it:

```text
d[+0x2c] = (float)(d[+0x20] / d[+0x18])    /* integer divide, then convert */
```

A magnification: 1 at the default, 2 zoomed once, 4 twice — and **0** at
the wrap, because 200,000 over 400,000 is zero in integer arithmetic. Its
consumer was not found and it is not built. It matters for one reason: the
divide is by the range, and the out key's halving reaches zero.

**Both arms halve.** `0x10050C47` and `0x10050C74` are the same
`cdq; sub; sar 1` — a signed halving — so `RADAR_ZOOM_OUT` shrinks the
range exactly as `RADAR_ZOOM_IN` does and the two differ only in which
bound they wrap at: in wraps to `+0x28` on falling below `+0x24`, out wraps
to `+0x24` on exceeding `+0x28`, which a halving cannot reach. So the
zoom **cycles inward on either key** and only the in key ever wraps. That is
the code as read and it is recorded rather than corrected; a client that
doubles on the out key is choosing, and should say so.

**And the out key does not merely fail to widen — it runs out of range.**
From 200,000 the halving reaches zero on the eighteenth press, and the tail
above then divides by it. In the original that is an integer divide by
zero, which on x86 is a fault rather than an infinity, so eighteen presses
of `SHIFT+x` end the mission. The shipped `GAMEKEY.MAP` binds the key, so
this is reachable in ordinary play and was presumably never held down. The
client reproduces the range arithmetic exactly, including reaching zero,
and does not build `+0x2C`, so nothing divides by it there.

### `JETTISON_AMMO`, `0x1006D162`

`0x1003B95D` in the per-Mech update tests `[0x100AD348]`, clears it, and
calls `0x1006D162(mech)`. That takes the **selected** weapon
(`mech[+0xDE0]`, `-1` for none), finds its slot at
`mech[+0x54] + slot*0x40`, and reaches the bin at
`mech + 0x1A4 + slot[+0x20]*0xDA` when `slot[+0x20]` is inside
`mech[+0x1A0]`. So it dumps **the selected weapon's own bin**, not every
bin.

Read to its end, 2026-09-06 — an earlier revision stopped at
`0x1006D1CD`. Four refusals and five effects:

```text
if mech[+0xDE0] == -1:                       return 0    /* nothing selected */
slot = mech[+0x54] + mech[+0xDE0] * 0x40
bin  = slot[+0x20] < mech[+0x1A0]
       ? mech + 0x1A4 + slot[+0x20] * 0xDA : null
if bin == null:                              return 0
if catalog[slot[+0x04]] +0x2C <= 0:          return 0    /* cycle count */
if bin[+0x02] (i32) <= 0:                    return 0    /* rounds */

0x10007134(0xA7, 100, 0x40, 5, 0x50)                     /* the cue, twice */
0x10007134(0xA7, 100, 0x40, 5, 0x32)
0x10010AB9(0x22, -1)                                     /* the message */

for i in 0..14:                                          /* every weapon slot */
    s = mech[+0x54] + i * 0x40
    if s[+0x3C] / 100 == bin.word[0]:  s[+0x08] = -1
for i in 0..bin[+0x06]:                                  /* its ammunition records */
    mech[+0x5C][ bin.dword[0x0E + i*4] * 0x20 + 2 ] = 0
bin[+0x02] = 0
return 1
```

**The third refusal reads the wrong-looking field**, and it is recorded as
read: `catalog +0x2C` is the projectiles in one firing cycle, not the
ammunition per ton, so the guard asks whether the class fires anything at
all rather than whether it uses rounds. The bin resolution above it is
what actually keeps an energy weapon out.

**The cue is asked for twice.** `0x1006D1F8` and `0x1006D20D` are the same
non-positional call with the same resource and the same volume, differing
only in the priority — `0x50` then `0x32`. Both are made.

**And the weapon goes with the ammunition.** `slot[+0x08]` is the slot
state, whose values are `1` ready, `2` firing and `3` auto-repeat recycle;
`-1` is outside the machine, so every weapon of the bin's class is dead for
the rest of the mission. It is the same field and the same value a critical
hit writes at `0x10036C99`. Jettisoning is not a reload — it throws the
guns away with the rounds.

## The player pass's own sounds, read 2026-09-07

The pass calls `0x10017C5C` at `0x1001798D`, between the shutdown override's
arm and the draw-set dispatch that reads `[0x1025F1A8]`. It makes three
non-positional requests and nothing else, and the owner's *"short sequence of
beeps when the HUD comes back"* is the first of them.

**Everything in it is behind the view flag.** `0x10017C92` tests
`[0x100A6E48]` — set in the cockpit view — and jumps to `0x10017DBD` when it
is clear, over all three requests. The jump lands *before* the state store at
`0x10017DC6`, so the lifecycle latch is kept up to date either way and a change
made in an external view is not announced on returning to the cockpit.

| Cue | Where | Resource | Name | When | Pan |
| --- | --- | ---: | --- | --- | ---: |
| lifecycle reached `2` | `0x10017D91` | `0xDF` 223 | `MECBSYRX` | `mech[+0xDD4]` differs from `[0x100A66D0]` and the new value is `2` | `0x2F` |
| lifecycle reached `0` or `4` | `0x10017DA8` | `0x10B` 267 | `MECTRDXX` | as above, for those two values | `0x40` |
| the lock made | `0x10017CF9` | `0x113` 275 | `MECXLOCK` | `+0xE40 & 0x80` — the missile lock the projectile creator reads — with the **selected slot ready**, `mech[+0x54][mech[+0xDE0] * 0x40 + 8] == 1`, and the lifecycle `2`; latched in `[0x100A66D4]` and re-armed when the bit clears | `0x5F` |
| the dwell running | `0x10017D4C` | `0xE0` 224 | `MECBYHLX` | otherwise, `+0xE40 & 0x40` set with the lifecycle `2`, latched in `[0x100A66D8]` | `0x1F` |

**The two lock arms are exclusive, and that is not cosmetic.** `0x10017D01`
jumps clear of the dwell arm whenever the lock bit is set, and the dwell arm is
reached only from `0x10017D03`, the path that clears `[0x100A66D4]`. So a made
lock leaves `[0x100A66D8]` exactly as it stood rather than clearing it — the
dwell tone does not sound again when a lock drops back to a live dwell, only
when the aim has left the cone long enough for `0x40` itself to clear.

**Both bits are read in full elsewhere**, in
[weapons-and-projectiles.md](weapons-and-projectiles.md), *The lock's
lifecycle*: `0x40` is the dwell being live, `0x80` the lock being made, and the
dwell is 362 ticks — two seconds — counting down inside the ±16° cone and back
up outside it. So the pilot hears `MECBYHLX` as the reticle enters the cone and
`MECXLOCK` two seconds later, and the second tone additionally waits for the
selected weapon to be out of its firing cycle.

Each is `0x10007134(resource, 100, pan, 5, 0x32)`. **The third argument is the
pan, and these four are the reason it is worth stating**: almost every other
non-positional caller passes the centre `0x40`, and three of these do not — the
running cue sits a little left, the two lock tones wide left and wide right.

**States `1` (starting) and `3` (shutting down) fall to the switch's default
and are silent.** The start-up's own cue belongs to the lifecycle dispatch's
`OFF` arm instead (`0x1003B539`), with the computer's line beside it; see
[computer-messages.md](computer-messages.md).

**State `0` cannot be seen through a heat restart.** The heat update writes
`+0xDD4 = 0` at `0x10035E42` and the lifecycle dispatch that turns it into `1`
is the same update — `0x1003B3FD` calls the heat update and `0x1003B408`
dispatches on what it left — so the pass, which runs later in the frame, sees
`1`. `MECTRDXX` is the death's cue in practice, and a spawn's.

**`[0x100A66D0]` opens at zero**, which matters because it means a mission
*opens* on the running cue: the address is in the uninitialised tail of
`.data` (virtual size `0x2629B0` against `0x1D200` of raw) and the module gives
it no initialiser, only the read at `0x10017D63` and the store at
`0x10017DC6`.

**Built by this project 2026-09-07** as
`MissionRuntime::step_player_pass_cues`: all four cues with their pans, the
view gate over the body, the lifecycle latch's opening zero and the lock arms'
exclusivity. The two lock bits come from `target_lock::TargetLock`, which
already modelled them, and the slot's readiness from `weapons::SlotPhase`.

**What the helper still does not carry** is its head, `0x10017C60`–`0x10017C88`:
a counter at `[0x100A66DC]` stepped whenever `[0x100A66CC]` is set — by the
critical handler at `0x10036F29` and by `0x10037E41` — and handed three times
over to `0x10032872`, which drives `0x1006B46F(0x10, …)` through up to a
`0x16A` duration. **It is the palette dip on a blow** (read 2026-10-02; this
had called it force feedback, and `0x1006B46F` is the palette fade), built
2026-10-02 at the head of `step_player_pass_cues`:
[damage-resolution.md](damage-resolution.md), *What the player sees of a
blow*.

## Not read

- what the target display's mode 2 changes;
- of the radar, its zoom keys, the three functions the map installs,
  what `0x1001F099` does under camera mode 6; of the
  panes, the session byte that enables the map pane, the two velocity
  terms the ordnance camera's heading is taken from, and the ordnance
  update `0x10010F40` beyond its fill of the record;
- the target pane's interior past its placeholders, for an actor or a
  static; the **marker** arm is read to its end;
- who draws the altitude tape (`ALTTAPE`, `ALTMKR*`, `ALTTOP`), `MBAR`,
  `MSGBKGD`, `MSLIDE`, `WESC*` and `PAUSED` (fetched by
  `0x10049880`); the first three are measured by `0x10032FA2` and no blit of
  them was found. **`MSGBAR` is answered**: it is the message bar's plate,
  fetched by base identifier `0x34` at `0x10042C21` and blitted at
  `0x10042F79` — see [message-bar.md](message-bar.md), and note that the
  search which had failed was for a blit *naming* the shape, which nothing in
  the module ever does. `MBAR`, `MSGBKGD` and `MSLIDE` are still unreached.
  **`VTGT_NP` and `VTGT_NR` are answered**: they are the target pane's two
  navigation-marker sprites, `0x10066250` and `0x1006625C`. **`SNOWCLR` is
  answered**: it is the blank pane's static, reached by no identifier in the
  module but through the cockpit world's `ANM2` (*What a blank pane shows*);
- the five `HUDF` pairs' consumers;
- the multiplayer communication overlay in element 20.

## What the runtime builds

`mercs_formats::hud_layout` reads the `HUD` and `CPIT` resources;
`mercs_assets::hud_art` opens the fonts, the shapes and the palette
block by the frame's resolution index; `mercs_render::hud` draws the
table — the weapon columns, the panes in their opening modes, the
readouts, the compass, the reticle, the target boxes and the radar's
cone and blips over the world's plan the client renders into the pane —
from a `HudState` the client fills from the recovered sources, at the
recovered rectangles scaled to the frame. The
host-designed overlay this replaced stays behind `MERCS_HUD=host`, and
the shot marks stay an instrument on `M`.

**The blank, the damaged map and the non-running sets**, built 2026-09-18.
`HudArt::snow` holds `SNOWCLR`'s ten frames by the second resolution index
and the blank blits the one `Client::snow_frame` picks. The transitions, the
damaged map and the two sets are `mercs_app::hud_transitions`: `Transition`
is `0x1004C1E3` and `0x1004C2F5` over the original's fixed point,
`corner_records` and `map_records` the load-time conversions, `DamagedMap`
`0x100512B8`, and `DrawSets` the start-up and shutdown sets in the pass's
order, with the shared pane transition advanced by each pane that calls it.
The client steps them once a stepped frame with the frame's ticks
(`Client::set_frame`, `Client::map_frame`), draws from the presentation's own
random stream as the blink does, and hands the renderer a draw per element
(`HudState::radar_draw`, `pane_draws`, `weapon_labels`). No pane view is
rendered outside the running set. **Stand-ins**: the shared pane records are
taken as the zero they convert to and the panes drawn into them as nothing;
the map's static line is drawn over the client's background, which is this
project's frame clear; the in-mission menu that lets the map draw undamaged
is this project's own (ADR 0031), not the original's menu 4, and passes as
overlay 4 while it is up; element 20 is built for the viewpoint hold alone; the cockpit drone is not
built. **The player spawns powered down** (2026-09-18), as the original's
does, so the start-up set is seen at every mission's start as well as after
a heat shutdown; it used to spawn running, and the set was seen only after a
shutdown.
