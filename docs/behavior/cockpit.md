# The three-dimensional cockpit

Status: **what the cockpit is, where it comes from, how the frame draws it
and how the view and the aim pitch apart are recovered; the first is
corpus-complete. Two things are not: what makes the canopy glass — the
field that separates it from the shell it is set into is identified and its
consumer is not — and how much of the torso's tilt the view takes, where
the binary and the owner's knowledge of the original disagree (below).** Read 2026-09-06 for item 1 of
the cockpit goal.

## Source identity

- Simulation module: `mercsw.dll`, SHA-256
  `0E3D7CCCB004EB7DC9FF8F6E9935AE1A9A71DEE3A69E52DBFD1CF42543662376`,
  image base `0x10000000`
- Archive: `MW2.PRJ`, SHA-256
  `1F4410C0B80F5AB62BFF64F1919B44E9123D8822365C4E77FD0D10A7FA178985`
- Load-time scan `0x1001BD1E`; frame pass 7 `0x1001C0E0`–`0x1001C172`;
  tree pass `0x10056349`; tree walk `0x10056204`; pass-7 cull `0x1006B180`;
  ordinary cull `0x1006AD7B`; near setter `0x1006AA90`; class-4 dispatcher
  arms `0x10053392` and `0x100534B9`; primary surface filter `0x1001AFB0`
- View fill `0x100235E1`; point carry `0x10031730`; angle extract
  `0x1003232A` through `0x1005A70F`; node origin `0x1005A74F`; aim ray
  `0x1006DDD8` and its direction `0x1006DE54`; reticle projection
  `0x10033E16`; the seat-height block's loader `0x10072287`
- Evidence type: `static`, with a read-only walk of the archive's `BWD` and
  `POLY` groups. No listing, payload or original string is stored here.

## The cockpit is the player's own chassis, in its fifth model state

Stated first because every wrong turn on this question starts somewhere
else. **There is no cockpit resource.** A raw scan of the archive finds the
strings `CPTTABLE` and `COCKPIT`, and neither is it: `CPTTABLE` is the
`CPIT` group's index table, in the same family as `HUDTABLE` and
`ANIMTABL`, and the `CPIT` group holds one symbol, `MW2MECH`, which is the
two-dimensional layout record whose cockpit-frame rectangles are all zero in
Titanium. `COCKPIT` is a `CEL` image. **And no scene places one**: the
client censuses the collision categories a mission's placements carry and
`lut4scn1` places `0x00` and `0x01` only.

What the frame draws is the one placement of collision category `0xA0`
(`OBJ\0 +0x34 & 0xF0`, reaching the runtime descriptor's `+0x02`), and the
archive holds **65** of them. Every one is in a chassis, one per chassis,
and every one is a placement in that chassis's **fifth** `REPR` slot:

| | Count |
| --- | ---: |
| Category-`0xA0` objects in the archive | 65 |
| …in a chassis's fifth model state | **65** |
| …on the state's `_HEAD` part | 61 |
| …on its `_BODY` part | 2 |
| …on its `_MAIN` part | 2 |

This table is complete over the archive and is asserted by
`mercs-assets/tests/integration/corpus_cockpit.rs`.

So the fifth model state — the last of the five slots
[the model-state record](../formats/bwd-model-states.md) describes — is the
Mech **as its own pilot sees it**, and the part that is a head from outside
is the cockpit from inside. The state is otherwise a whole Mech: hips, legs,
arms and canopy, differing from the first state only in the head and in the
category nibble.

**That is why the shell reads as flat panels.** Over the 65 chassis the
cockpit nodes carry **5,308 faces, 3,715 of them class 4** — untextured,
coloured from a palette entry — where the first state's heads are textured
throughout. The Atlas's is 80 faces and all of them class 4.

## How the frame finds it

The load-time scan `0x1001BD1E` walks the world list — the roots the gather
`0x10048053` collects into `0x101FD440`, and each root's `+0x08` chain —
and reads each descriptor's `+0x02`, masked to `0xF0`:

```text
0x90  ->  [0x100A674C] = descriptor->[0x18]      /* the far scenery   */
0xA0  ->  [0x100A6750] = descriptor->[0x18]      /* the cockpit       */
0x70  ->  0x10049335, 0x100492B6                 /* the throwables    */
```

`descriptor->[0x18]` is the descriptor's **scene node**, installed by
`0x1005AEBA`; see
who reads a scene node's world matrix.
So `[0x100A6750]` is a node and the pass hands it to a tree pass.

## The pass

Pass 7, `0x1001C0E0`–`0x1001C172`, runs when the cockpit view
(`[0x100A6E48]`) is on, a cockpit node was found, and `TOGGLE_COCKPIT`'s
flag `[0x1008FCF4]` is set. It:

1. saves the view block's near distance and sets it to **8.0**
   (`0x1006AA90(view, 0x41000000)`);
2. switches the node cull to `0x1006B180` — **the hidden bit alone**, no
   frustum and no distance test;
3. clears the fog, `[0x1008FCF0] = 0`;
4. walks the node with the sorted tree pass `0x10056349`;
5. sets the fog again, restores the near distance and restores the cull.

**The reach is the node's whole subtree.** The walk `0x10056204` submits a
node's payload if the cull keeps it and then recurses over `+0x04` and
`+0x08` **unconditionally** — a rejected node never prunes its children. So
the pass draws the cockpit shell, the canopy, the decals and, through the
bare mount nodes, the arms. How many parts that is, across the archive:

| Parts the walk reaches | 1 | 3 | 4 | 5 | 6 | 7 | 8 | 18 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Chassis | 4 | 2 | 20 | 14 | 17 | 5 | 2 | 1 |

**The shell is drawn there and only there.** The ordinary cull
`0x1006AD7B` returns 1 for a descriptor of category `0xA0` while the cockpit
view is on (`0x1006AD81`–`0x1006ADA1`), so the grid pass skips it. It does
**not** skip the subtree: the canopy, the decals and the arms are drawn by
the ordinary pass as well, with the mission's near distance and the fog.

## The near distance is 8, and it is the pass's own

Every shipped planet resource authors 64 for the `VIEW` record's near
(see the frame's draw reach),
and the cockpit stands within a few tens of units of the eye — the aim node
the camera sits on is *inside* the shell — so the pass lowers it for the
duration and puts it back. Nothing else in the frame moves it.

## What colours a panel

A cockpit panel is a class-4 face, and both branches of the class-4
dispatcher arm agree on what that means:

```text
index = ftol(vertex->[0x1C])                  /* the vertex's texture U   */
r,g,b = float_palette[index * 0x0C + 0/4/8]   /* 0x102880C0               */
alpha = 0xFF
```

`0x100533CC`–`0x10053419` on the `[0x100B0090]` branch and
`0x100534DA`–`0x10053527` on the other. Three things follow.

- **The index is the vertex's `U`**, `+0x1C` in
  [the render vertex](../formats/render-vertex.md), not its `V` and not the
  surface word's low byte. Measured over the archive's cockpit subtrees:
  of the 3,994 class-4 faces there, 12,594 corners carry a non-zero `U` and
  770 a non-zero `V`, and the three surface words those faces use all end in
  `0xF0`. The `U` values concentrate in **64 through 79**, one sixteen-entry
  ramp, which is what makes the original's cockpit read as grey.
- **The panel is not shaded.** The palette's three channels are written
  straight into the vertex's colour with no shade level in the term; the
  primary filter `0x1001AFB0` substitutes a computed shade level for classes
  2, 5, 6 and 7 and class 4 is not among them. The lighting pass's own
  contribution still reaches it, as it reaches every drawn model.
- **The panel is opaque.** Both branches write `0xFF`.

## The canopy is a class-4 variant, and its consumer is not recovered

Fifty-nine of the 65 chassis carry a `WINSH` part in the cockpit subtree.
Its faces are class 4 like the shell's, but with the authored **mid-nibble
`7`** where the shell's carry 4 or 6 — `0x47F0` against `0x44F0`. For class
4 the mid-nibble survives the primary filter, which overwrites it only for
classes 2, 5, 6 and 7; class 4 falls to the arm at `0x1001B480`, which
returns the word.

The discriminator is exact. Across the 65 cockpit subtrees, a part whose
faces are **all** class 4 with mid-nibble 7 is that chassis's canopy, all 59
of them, and no other part is one.

**What reads it was not found.** The dispatcher's class-4 arm takes the
word's low byte and nothing else, and both branches write an opaque alpha —
so as the code was read, the canopy is drawn as an opaque flat colour. Its
geometry encloses the eye (a Timber Wolf's spans the aim node on all three
axes), so drawn that way it fills the upper half of the view and the pilot
cannot see out. Something makes it glass; the mid-nibble is the only field
that distinguishes it, and it is where to look.

### Three things it is not — read 2026-09-12

The owner asked for the canopy to be recovered rather than approximated.
It is not recovered, and the search is narrower by three closed doors.

**The per-face filter does fold the mid-nibble into an alpha field**, which
this document did not say. `0x1001B6C7`, the filter's tail, writes
`(word & 0x0F00) >> 4` into the output word's `0x00F0` field for every class
except 2, 5, 6 and 7 — and the alternative, forcing that field to `0xF0`, is
gated on `[0x1009E950]`, which has **three references in `.text`, all reads,
and is zero-initialised**, so the authored nibble always wins. So a canopy
face leaves the filter carrying `0x70` where the shell's carries `0x40` or
`0x60`. The earlier statement that *both branches write an opaque alpha* is
about the **dispatcher**, not the filter, and the two are different stages.

**The class-4 early-return bit is authored on no cockpit node.** The filter's
class-4 arm at `0x1001B480` reads the drawn node's descriptor halfword and
returns the surface word untouched when bit `0x400` is set — which would have
been an elegant mechanism, the shell returning early and opaque while the
canopy fell through and took an alpha. It does not happen: across the 65
cockpit subtrees, **0 of 59 canopies and 0 of 26 other class-4 parts** carry
the bit, every canopy node's descriptor reading `0x00` and the others `0x00`
or `0xA0`. Both reach the tail, so on a plain reading of the field the shell
at 4 would be *glassier* than the canopy at 7, which cannot be the intent.
`corpus_cockpit`'s `the_cockpit_parts_early_return_bit_is_censused` is the
measurement.

**And the dispatcher discards the field anyway.** `0x1005341F` writes the
vertex's `+0x10` intensity word as a literal `0xFF` on every corner of every
class-4 face, after filling `+0x14`/`+0x15`/`+0x16` from the float palette at
`0x102880C0` by the vertex's `U`. Nothing on that arm reads `0x00F0`.

So the mid-nibble reaches the drawn word and is then overwritten, and what
makes a canopy glass is **not on the model draw path at all**. The open lead
that remains is this document's own: *the class `0x4000` flag byte reaches an
untextured submission and its use is not traced*. That submission, and the
device state it sets, is where to look next.

## What makes a Mech's windscreen glass — recovered 2026-09-12

**It is not translucency. It is the sky.**

A Mech seen from outside carries its canopy as a part named `WINSH`, and that
part is **class 5 on texture channel `0x8C`**. Channel `0x8C` is hard-coded in
the textured submission `0x10001081`: matching it skips the polygon-minimum
rebase, adds a per-frame scroll offset to both texture coordinates, and rotates
the pair about the image's centre by the camera's own heading. The canopy is
texture-mapped with the sky's own cloud sheet, sliding and turning as the
viewer moves. That is the whole mechanism, and there is no alpha in it.

The three sessions that looked for a transparency were looking on the right
face and at the wrong field.

**The census is one-to-one and it is `corpus_cockpit`'s
`the_windscreen_is_the_animated_sky_channel`.**

| | external model, level 1 | the pilot's own, level 5 |
| --- | --- | --- |
| class-5 faces in the corpus | 284 | 0 |
| of them on a `WINSH` part | 284 of 284 | — |
| of them on channel `0x8C` | 284 of 284 | — |
| chassis carrying one | 63 of 65 | — |
| what `WINSH` is instead | — | class 4, 264 faces |

No other part of any chassis authors class 5, and no other part authors
channel `0x8C`. The two other chassis author an external `WINSH` in class 4,
13 faces between them.

### Why the earlier reading found nothing

The census that answered *"the external model carries no glass part at all,
by name or by class"* asked the **cockpit subtree's** question of a model that
does not author its glass that way: a part all of whose faces are class 4 with
mid-nibble 7, and skipping every part the cockpit tree walk claims — which at
level 1 includes `WINSH` itself. Two filters, each individually reasonable,
and between them the answer was zero. The test is kept and re-pointed at what
it does establish; see
`the_external_model_carries_no_part_in_the_cockpits_own_authoring`.

### What separates class 5 from class 6

The dispatcher `0x10053040` gives the two classes the same submission — same
callee, same seven arguments, the channel in the low byte — and differs by one
statement. Class 6 saves `[0x1009E95C]`, forces it to **1** for the duration
and restores it; class 5 leaves it alone.

`[0x1009E95C]` lives in the render-state block at `0x1009E910`, offset `0x4C`.
`0x1003F152`, which snapshots that block, resets it to **0**; `0x10054DC9`,
the 2D screen quad, forces it to 0 around its own submission and restores it.
Its only consumer is `0x1004EC06`, a predicate reached through a data table at
`0x1009C28C`, which answers true when `[0x100A1100] == 1` **or**
`[0x1009E95C] == 0`. So 0 is the regime a 2D quad and a windscreen draw under
and 1 is the regime ordinary plating forces. **What the predicate gates is not
recovered**, and it is not needed for the picture: the animation is selected by
the channel, not by the class.

### Where the constants are

| Address | What |
| --- | --- |
| `0x10001081` | the textured submission; `channel == 0x8C` at its head sets the flag |
| `0x100B009C` / `0x100B00A0` | the scroll offsets, in normalised texture space |
| `0x100B0094` / `0x100B0098` | their rates, out of `SKYGND.PAR`, per tick |
| `0x100555CD`–`0x10055647` | the per-frame accumulator, wrapping at `1.0` (`0x1008821C`) |
| `0x10001000` | the rotation, about `(0.5, 0.5)` (`0x10087000`) |
| view record `+0x0C` | the angle, in degrees, negated; `π` at `0x10087004`, `180.0` at `0x10087008` |

All of it was already recovered in
[the surface word](../formats/poly-surface-word.md) and
[poly.md](../formats/poly.md) — **as the sky's**, because a `skydome`'s cloud
sheet was believed to be the only thing naming the channel. It is not.

### What the client does with it now

`mercs_render::texture::SkyAnimation::reflecting` carries both terms, and the
world's Mech passes take it where they used to take `STILL`. The animation is
applied on the animated sky channel and nowhere else, so handing it to a pass
that draws a whole map touches the windscreens and nothing besides.

**The rotation is fed here and still withheld from the backdrop**, which is
not a contradiction. `SkyAnimation::heading_degrees` records the measurement
that holds it back from a dome this project draws as world geometry. A canopy
is world geometry in the original too, and a reflection on one is meant to
swing as the viewer turns.

### The sheet is a layer, and a canopy has to supply its own sky

**Flown 2026-09-12 and twice wrong before it was right**, which is worth
recording because each wrong answer is a defensible reading of the data.

The cloud sheet is 64 by 64, mode 3, and on `tra1scn1` **two thirds of it is
fully clear**; on `bet1scn1` a further four fifths is partial. Everywhere the
engine draws it there is something behind for the gaps to show — the mission's
own `background`, painted flat before anything else, which the skydome's stack
of shells (`SKYD1`, `SKYDF`, `SKYDM`, `STARD`, `_SUN`, one face each) is
composited over. A windscreen names the same sheet and has the hull behind it.

- **Drawn as the sheet asks**, the gaps showed the head plating. The owner
  flew it: *"mostly transparent except for a few blotches… gives visibility
  into the back-facing tris inside of the mech"*. Dropping the canopy from the
  frame proves the plating is there — `MERCS_INSPECT_CANOPY=off` — so this was
  a window onto the Mech's own structure, not a hole, but it is not glass.
- **Drawn opaque**, the gaps showed the sheet's own stored colour. The alpha
  is straight rather than premultiplied, so a clear texel keeps whatever
  colour it was authored with, and on this sheet that averages `21, 22, 22` —
  near black. The owner flew that too: *"what should be sky blue on the canopy
  is currently black"*.
- **Composited onto the mission's background**, once, at load, the canopy
  shows the sky it is reflecting with the cloud where the cloud is. On the
  training ground the background is `64, 64, 255`.

So the client builds one derived image per mission —
`Texture::flattened_over`, appended to the same list every face indexes — and
points the windscreen faces at it. Both devices upload and sample it as they
do any other image, and the seam gains nothing. `MERCS_CANOPY=keyed` restores
the sheet as authored, which is the first of the three.

**Which of the three the original draws is not settled.** The submission mode
is chosen from the image's mode word alone (`0x10001081` sends mode 8 for a
mode-3 image whatever the class), so on a plain reading the original keys it
and shows the plating. Against that stands the class: the dispatcher's class-6
arm forces `[0x1009E95C]` to 1 around its submission and class 5 — the
windscreen's, the sky's, the sun's — leaves the ambient 0, which is the same
state two other quad drawers hold explicitly. What that global gates is
untraced, and until it is read the picture decides. See
`docs/divergences-from-the-original.md`.

**Still open**: the pilot's own canopy, from inside. Model state 5 authors no
class-5 face at all — its `WINSH` is class 4 with mid-nibble 7, the untextured
arm — so the inside of the glass is a different mechanism, and the three
closed doors above are about that one.

## The key

`TOGGLE_COCKPIT` is **`u`** in the shipped `GAMEKEY.MAP`. Its handler
`0x10026CE4` toggles `[0x1008FCF4]`, which is the flag pass 7 tests first.
It hides the cockpit structure, not the cockpit view: `COCKPIT_VIEW` is `c`
and `COCKPIT_RESET_ZOOM` is `CTRL+z`.

## What the pilot sees move, and what they do not

The cockpit view fill `0x100235E1` writes six values — three angles, then a
position — from the viewer object `[0x100A6E50]` and its aim node `+0x44`:

```text
position = node->world x (0, mech[+0xE04], 0)        /* 0x10031730 */
angles   = extract(node->world)                      /* 0x1003232A, via 0x1005A70F */
  [0x100AD360]:  pitch, yaw, roll = those angles
  otherwise:     pitch = viewer[+0x5C] + viewer[+0x68]
                 yaw   = viewer[+0x60] + viewer[+0x6C]
                 roll  = node_roll / [0x10087264]     /* 2.0 */
```

`[0x100AD360]` is cleared at mission start (`0x10052057`) and set only by two
action handlers, so the second arm is the one a pilot flies. Three things
follow, and together they are exactly what a pilot reports.

- **The camera carries every translation the node takes.** Its position is
  the node's own origin, raised by `mech[+0xE04]` along the node's up axis —
  a seat height, from the same `+0xE00..+0xE1C` block that carries the
  chassis extent `+0xE1C` (`0x10072287`). So the walk cycle moves the
  cockpit and the camera together and **the cockpit never shifts in the
  view**.
- **The camera does not carry the node's turn.** Its pitch and yaw come from
  the *actor's* angles plus offsets, not from the node's. So whatever the
  walk cycle turns the node through, the pilot sees: the cockpit rocks a
  little each step.
- **The camera takes half the node's roll**, `[0x10087264]` being `2.0`
  exactly. So the cockpit keeps the other half, and a torso twist that rolls
  the node rolls the cockpit a little in the frame.

**This client composes the eye rather than reading a posed node**, so it has
to reproduce that split by construction. `mercs_app::geometry::CockpitEye`
carries the authored aim origin through the torso's pan and tilt about the
torso pivot; `CockpitEye::carry` applies the same composition to every
cockpit vertex, which fixes the position; and the walk cycle is then applied
to the cockpit alone as a **turn about the eye**
(`mercs_assets::pose::Pose::turn_about`), which is the term the camera does
not follow.

**Applying the pose whole is what bounced it.** Drawing the cockpit as an
actor's body — the pose's translation, and the animated feet lift with it —
swung the first drawn corner 130 units across the eye and 53 up and down it
over one stride, because neither term reaches this client's camera. Turning
it about the eye instead leaves the distance from the eye fixed to two
decimal places over 483 frames and swings the corner about 2.5 degrees a
stride. `MERCS_COCKPIT_TRACE=1` prints both.

**And the bob, 2026-09-30.** The owner flew it and found no bob: the
client's camera carried none of the walk's translation, on the reading
that the cockpit and the camera moving together make it invisible from
inside. A first cut put the camera on the drawn body's eye, so the whole
view bobbed with the cockpit; **the owner, from flying the original: the
pilot's eyes float smoothly and the cockpit bounces around them.** That is
not what this document's reading of the view fill says (the camera on the
aim node's origin, carrying its translation), and the owner's account of
the original's look rules the presentation: the camera keeps the authored
eye, and the shell, the interior and the remade arms are moved by the
drawn body's eye (`Client::eye_bob`: the remade pose about its hinges,
lifted onto its soles, `RemadeMission::posed_point`). Whether the view
fill's camera is smoothed somewhere this reading missed is open. The raw pose is the wrong term: the gaits' root channel carries an
authored vertical bias (a Catapult's run loop +51 to +301), which the
contact lift cancels for every drawn Mech; without it the eye swept 0.3 to
3 metres a stride. With it, measured over a Catapult's run, the eye still
rises and falls about 2.7 metres a stride at full throttle, the run loop's
authored swing, which the original's camera took whole (it has no lift),
and less at a walk; the throttle's wind-down is the settle. There is no
landing segment and no recovered camera spring. `MERCS_COCKPIT_BOB=<share>`
scales it for comfort (`off` none).

**The torso's pan and tilt must not reach it twice.** They are already in
`CockpitEye::carry`, so the cockpit takes the walk cycle *without* the
articulation — `ChassisAnimation::pose` rather than `pose_articulated`.

## The view and the aim pitch apart, and that is what moves the reticle

The aim ray `0x1006DDD8` is built from the aim node too, and **not the same
way**:

```text
origin    = node origin (0x1005A74F), y += mech[+0xE04]
direction = rotate (0,0,1) by (pitch', node_yaw, node_roll)   /* 0x1006DE54 */
  pitch'  = mech[+0x1C], plus the node's pitch when (mech->[0x20])[+0xE42] & 4
reach     = 150,000
```

So the aim's **yaw and roll are the node's** — the reticle stays horizontally
centred — while its **pitch is a separate field**, the object's `+0x1C`,
which is nothing the view fill reads. The reticle is then *projected*
(`0x10033E16` carries the ray's point through the same `0x1006ABCD` the
target boxes use) rather than pinned, and the HUD's overlay pass draws it
only **with the aim on screen** — a test that could never fail if the view
looked along the aim. The crosshair rides up and down the frame as the pilot
tilts.

**The share: what the binary says, and what the owner knows.** The viewer
is the player's actor, and `viewer[+0x68]` is written by the physical
update's posing of the first aim node
([non-mech-movement-classes.md](non-mech-movement-classes.md), *The two aim
nodes*), read to the instruction 2026-09-27: `pitch = mech[+0x1C] /
[0x10087F64]` (`2.0`, `0x1003A1D0`), then `actor[+0x68] = pitch` when
`+0xE40 & 0x2000` (`0x1003A398`) and `actor[+0x6C] = ` the pan. That says
the original's view takes some share of the tilt. **The owner, who knows the
original, says its view stays level and only the reticle moves**, and a
build that took the reading (a share of one on this client's halved field)
kept the reticle centred in flight, which the owner reported as not the
original. The two are not reconciled: whether the flag is set on the
player's Mech when the view is filled, and the units the client's tilt takes
against `+0x1C` (an inference, *The topple arm*), are the open terms. **A
capture of the original tilting would settle it.**

**What is built** (ADR 0044's presentation entry, the owner's call): Classic
keeps the view level, `CLASSIC_VIEW_PITCH_SHARE` zero, the whole tilt as the
reticle's travel; Enhanced follows the aim, `CENTRED_VIEW_PITCH_SHARE` one
(the client's aim is built on the same halved tilt), the reticle centred.
`MERCS_VIEW_PITCH=level|centred` for a flight
(`imports/remake/cockpit3/view-pitch-options.png`).

## What this project builds

`mercs_assets::chassis_model::COCKPIT_DETAIL_LEVEL` and
`ChassisModel::cockpit_node` / `cockpit_parts` carry the reading;
`mercs-client`'s `Cockpit` decodes the player's chassis a second time at
that level, binds its faces to the mission's registry and colours its flat
ones from the mission's base palette, and the frame draws them after the
world and before the HUD, posed and placed exactly as the chase view places
the same body. `U` toggles it.

Three departures, all labelled where they are made:

- **The share of the torso's tilt the view takes** is the owner's knowledge
  of the original in Classic, against a reading that says otherwise; see
  above.

- **The canopy is not drawn**, for the reason above.
  `MERCS_COCKPIT_PARTS=all` puts it back and
  `MERCS_COCKPIT_PARTS=a,b,c` draws named parts, which is how the canopy was
  identified in a picture.
- **The pass clears the depth buffer.** The original's devices order by the
  reciprocal of the view depth, which does not move when a pass changes its
  near distance, so its pass 7 shares one buffer with the world. This
  rasteriser stores the projection's normalised depth, and a near of 8
  crushes it: a panel 500 units out lands at 0.97 where ground 5,000 units
  out lands at 0.96 under a near of 100, so the world would draw over the
  cockpit. The clear is exact for what the cockpit is — geometry wrapped
  around the eye, with nothing of the world in front of it.

**The remade cockpit's dash radar** (Enhanced; no original counterpart).
The remade Catapult's interior carries displays whose pages the instrument
canvas draws into the interior's screen atlas (`cockpit_instruments`,
`hardware/instrument.rs`); the centre display's is the Enhanced HUD's
console page, the radar over the whole 512 x 384 screen
(`enhanced_hud::console_page`), drawn every frame. Since K8 (ADR 0090's
amendment) its page's black and the field's ground are kept in a still
canvas and copied under the rest, every arc, outline and long line and the
contours' map are drawn only over the tiles they reach, and the map's two
channels are one instance (`MERCS_RADAR_CANVAS`; `off` draws the page as
before, `still,tiles` the same pixels exactly): about 0.4 M pixels shaded a
frame in flight against 2.1 M. Without the Enhanced HUD the display shows a
labelled stand-in; the original's radar is the recovered HUD's, in
[the cockpit HUD](hud.md).

## Related specifications

- The frame's draw reach, pass 7
- [BWD model-state records](../formats/bwd-model-states.md), the five slots
- [The POLY surface word](../formats/poly-surface-word.md), the mid-nibble
- [The render vertex](../formats/render-vertex.md), `+0x1C`
- [The cockpit HUD](hud.md), which draws over this
