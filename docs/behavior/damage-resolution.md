# Damage resolution and section destruction

Status: primary Mech damage arithmetic, breach critical selection, component
removal, section-destruction cascade, full-unit destruction and the
ammunition explosion with its transfer and CASE confirmed; the installed
equipment families' effects remain unbuilt

## Source identity

- Simulation module: `mercsw.dll`
- SHA-256:
  `0E3D7CCCB004EB7DC9FF8F6E9935AE1A9A71DEE3A69E52DBFD1CF42543662376`
- General damage dispatcher: preferred address `0x10037B59`
- Section destruction wrapper/handler: `0x100365B8` / `0x100365D3`
- Section component sweep: `0x1003655D`
- Critical damage handler: `0x10036AA9`
- Full-unit destruction: `0x10035EF6`
- Evidence type: `static`, independently written Rust edge-case tests

Addresses apply only to the exact module hash above.

## Dynamic confirmation of the location layout

Evidence type `dynamic`, confidence `confirmed`. Source: an instrumented
reference capture that logs all eight sections every frame, decoded by
`tools/telemetry-shim/decode.py`.

The static reading of rear armour — that `0x8000` selects a second float in the
same record, and only after resolution to a torso — is confirmed from the
opposite direction. **Rear armour is nonzero on exactly locations 2, 3 and 4 and
zero on every other location**, in a live Mech, with no code reading involved.

The initial values also carry the anatomy plainly, which is worth recording
because it fixes the location numbering against something observable:

| Location | Front armour | Rear armour | Internal |
| ---: | ---: | ---: | ---: |
| 1 | 36 | 0 | 3 |
| 2 | 128 | 40 | 21 |
| 3 | **160** | **60** | **31** |
| 4 | 128 | 40 | 21 |
| 5 | 128 | 0 | 17 |
| 6 | 128 | 0 | 17 |
| 7 | 136 | 0 | 21 |
| 8 | 136 | 0 | 21 |

Locations 2 and 4 are an identical pair, as are 5 and 6, and 7 and 8. Location 3
is the largest of the three rear-bearing sections and location 1 the smallest of
all. That is one chassis, so the absolute numbers are not general; the
**pattern** is what confirms the numbering.

### The area-effect weighting

Evidence type `dynamic`, confidence `confirmed`. Source: four discrete
self-inflicted splash events across two instrumented captures, on two different
chassis with different armour values.

A splash does not distribute damage evenly across the eight locations. It
distributes it in **fixed shares**, and the shares reproduce exactly:

| Location | Share |
| --- | ---: |
| 1, head | **0.5** |
| 2, 3, 4, the three torso sections | **3.0 between them** |
| 5, 6, arms | 1.0 each |
| 7, 8, legs | 1.0 each |
| **total** | **7.5** |

Measured ratios against the arm-and-leg share, over three events in one capture:

| Event | 1 | 2 | 3 | 4 | 5–8 | torso sum |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 0.500 | 1.311 | 0.328 | 1.361 | 1.000 | **3.000** |
| 2 | 0.500 | 1.243 | 0.384 | 1.374 | 1.000 | **3.001** |
| 3 | 0.500 | 1.306 | 0.358 | 1.336 | 1.000 | **3.000** |

Three things make this a mechanism rather than a coincidence. The head share is
**exactly one half** in every event. The four limb locations are identical to the
last representable digit in every event. And the three torso sections **sum to
exactly three** while their individual splits vary from event to event.

That last property is the important one, and it connects to something this
document already records from static analysis: **location code 3 resolves to
left, centre or right torso with equal RNG outcomes.** The torso does not receive
three separate shares — it receives three shares that are drawn across the three
sections, which is why the total is stable and the split is not.

Totals confirm the arithmetic: dividing each event's total loss by its
arm-and-leg share gives 7.499, 7.500 and 7.500. The earlier capture, on a
different chassis, gives 84.867 of torso loss against a limb share of 28.289 —
a ratio of 3.0000 — and a head share of 14.145, exactly half.

A reimplementation that spreads area damage evenly across eight locations will
be wrong on every location: it over-damages the head by a factor of two,
under-damages the torso by a third, and loses the random torso draw entirely.

## Dispatcher input and locations

The dispatcher receives an attacker identifier, target runtime state, `f32`
damage, and an encoded location word. Damage that is zero, negative, or
unordered is rejected by the legacy positive comparison.

Bit `0x8000` requests rear armor. Rear armor is selected only after resolution
to the left, center, or right torso; the same bit on a head, arm, or leg hit
still uses front armor.

| Code | Resolution |
| ---: | --- |
| 1 | head |
| 2 | left torso |
| 3 | random torso: left, center, or right with equal RNG outcomes |
| 4 | right torso |
| 5 | left arm |
| 6 | right arm |
| 7 | left leg |
| 8 | right leg |

Code 3 is therefore context-sensitive at the dispatcher boundary. Once its
three-way draw has occurred, center torso retains the ordinary runtime location
index 3. Values outside 1 through 8 are rejected after removing `0x8000`.

**The draw is the shared stream's** (read 2026-11-06, round nine's
vehicle-hits): `0x10037C61 push 3; call 0x1005169C`, the table random
(`table[cursor++] % 3` on the 127-entry table, `mercs_sim::random`), its
`0`, `1` and `2` written back as codes 2, 3 and 4 (`0x10037C94`-`0x10037CA6`).
It comes after the dispatcher's opening refusals (the damage master flag
`[0x100AD36C]` at `0x10037BE9`, the network gate, damage at or below zero
at `0x10037C15`, the code range at `0x10037C4A`), so a refused blow draws
nothing, and before any armour is read. A direct hit on a part tagged to
the centre torso and the splash sweep's third call both reach it.

**This project rolled it from a salt of the tick until `RULE` version 95**
(`mercs_sim::torso_draw`, ADR 0167, both presets): `(tick + ordinal) % 3`
for a direct hit, `(tick + effect + ordinal) % 3` for a splash, so shots
landing on ticks of one residue modulo 3, which is every laser's and
autocannon's recycle at a steady range and every SRM's spacing within a
volley, all struck one torso. On a vehicle whose body is its only torso
part (bet4's SRM Carrier and Armored Scout), fire that rolled a side torso
emptied it and then struck nothing that could kill: 400 medium laser shots
from each of eight bearings never killed the carrier
(`mercs-app` `vehicle_hits::a_fight_against_each_vehicle`).
`TorsoDraw::Drawn` is the dispatcher's draw; `TorsoDraw::Salted` the roll,
for every recording made before 95 and `MERCS_TORSO_DRAW=salted`.

## Which facing a projectile meets

Evidence type `static`, confidence `confirmed`. Read at `0x10011270`-`0x10011332`,
inside the projectile collision path.

**The rear flag is a question about the shot's course, not about where on the
target it landed.** The path builds the location word from the struck node's own
tag (`node+0x16`, the actor index beside it at `node+0x14`) and then decides the
facing from two quantities and nothing else:

```text
shot    = angle(projectile[+0x0C], projectile[+0x14])   /* 0x10045FD8, its x and z */
bearing = fmod(target[+0x60] - shot, 360.0)
if bearing >  180.0: bearing -= 360.0
if bearing < -180.0: bearing += 360.0
if -90.0 < bearing < 90.0:  location |= 0x8000
```

The impact point is never consulted, and neither is the shooter's position: a
missile that has curved is judged on the course it is flying when it lands. The
projectile's `y` velocity is not read either, so a round falling steeply onto a
Mech is judged by its ground track alone.

`target[+0x60]` is the **legs'** heading -- the yaw of the object's rotation
triple, which the map overlay adds to a torso-relative bearing (`0x1004F8C2`; see
[HUD](hud.md)). A torso twist therefore does not move a Mech's armour facings.
Turning the legs does.

`0x10045FD8` is the module's arctangent, a 513-entry table indexed by the ratio
of the smaller component to the larger with the quadrant folded in by sign. Its
axis cases are exact -- `(0, +z)` is `0`, `(0, -z)` is `180`, `(+x, 0)` is `90`,
`(-x, 0)` is `-90`, and a zero vector answers `45` -- and both comparisons above
are strict, so a round crossing exactly abeam meets front armour.

The arc's two constants are `[0x10087168]` and `[0x1008716C]`, `90.0` and
`-90.0`; the wrap reads `[0x1008715C]`, `[0x10087160]` and `[0x10087164]`,
`180.0`, `360.0` and `-180.0`.

**The area-effect path sets no rear flag.** `0x10012B59`'s eight dispatcher calls
pass the bare location codes, so a splash always meets front armour however the
target is standing.

**And it measures from the object's origin.** The sweep subtracts the burst from
the node's `+0x50..+0x58` (16-bit `0x10012BBE`-`0x10012BDF`; 8-bit `0x1000D0B0`,
`0x1000D104`-`0x1000D11D`, with its own approximate length at
`0x1000D139`-`0x1000D15F`) and compares with the effect's radius plus the
actor's `+0xE1C`: the origin, `MGEO` field 0 over the support, not the feet.
This project measured from the actor's position until `RULE` version 36 (wave
5's V11, both presets; `mercs_sim::splash_centre`, ADR 0058, placeholders):
a shot bursting on a Mech's torso missed it from its soles, and no burst on a
helicopter's model, 100 m over its frame, reached it.

**The radius is the effect model's stored sphere, measured from the burst's
point** (read 2026-10-20 in both builds, wave 5's D7). The effect update
hands the sweep the pool entry's `+0x08..+0x10`, the point the effect was
spawned at (16-bit `0x100128BB`-`0x100128D3`, 8-bit `0x1000CEAA`-
`0x1000CEB0`), its owner `+0x28`, and the radius three ways: 22 and 35 grow
with age, every other index takes `[[node]+0x6C]+0x40` (16-bit
`0x10012945`, 8-bit `0x1000CEC7`). That field is the bounding sphere the
loader builds once per model, after the placement's build scale is in the
vertices: the box round every vertex, its middle stored at `+0x34..+0x3C`,
and the farthest any vertex lies from that middle as the radius (16-bit
`0x10003EFA`, the halving at `0x10004023`, the root into `+0x40` at
`0x10004120`; 8-bit `0x100027A0`, the `sar 1` at `0x10002897`, the root at
`0x10002955`). So the sphere is about the model's box centre, but the sweep
measures it from the burst's point to the actor's origin, not from the box
centre. For effect 3, a missile's impact (`XPL0_0`-`_7`, at a build scale
of 4), the stored sphere is **564.3**; the farthest corner from the model's
origin, which this project used until `RULE` version 40 (D7, both presets;
`mercs_sim::splash_sphere`, ADR 0062, placeholders), is 892.6. The death
blast (13, `DEATH0_*`) stores 1,906.1 against 2,112.8. The static objects'
half of the sweep (`0x10012D1A`) takes the same radius against each
object's own sphere about its own box centre (`0x10003C5E`). **The eight
calls stay as built**: one per location each update, the damage times the
update's ticks (this project's update is one tick, so a breach critical is
rolled about 2.5 times as often as at the original's frame of 2.3 to 2.7
ticks). **The head's share differs between the builds**: the 16-bit build
halves it (`fdiv [0x1008719C]`, 2.0, at `0x10012C48`), the 8-bit build
quarters it (`sar 2` at `0x1000D18F`); this project keeps the 16-bit
build's half, which the instrumented captures measured. A wreck's damage
is doubled in both (16-bit `0x10012C3A`, 8-bit `shl 1` at `0x1000D189`).

**This project departs here, on purpose.** The module reads the legs while
everything else about a shot into a twisted torso uses the twisted torso -- the
section, the node thrown, the impact effect -- so a pilot tracking a target
across his front thins the armour that is pointing at it. The shipped rule
measures against the torso heading instead; `MERCS_ARMOUR_FACING=classic`
restores the reading above exactly, and a test holds both. See
[ADR 0016](../decisions/0016-armour-facing-follows-the-torso.md). Everything
else on this page is the module's and is what runs.

Confirmed callers include the projectile collision path at `0x10010F40`, an
area-effect path at `0x10012B59` that visits all eight locations, and impact
paths at `0x1003519E` and `0x100353AF`. The latter's fixed `50.0` two-leg branch
is the network/session-gated collision-category `0xB0` exception. It is fully
specified in [Collision damage and object categories](collision-damage.md),
but remains numerically named because the shipped object corpus contains no
category-`0xB0` record.

## Runtime section record

Mech construction converts each serialized 40-byte body record into a runtime
record of the same stride:

| Offset | Runtime field |
| ---: | --- |
| `0x00` | `f32` front armor |
| `0x04` | `f32` rear armor |
| `0x08` | `f32` internal structure |
| `0x0C` | twelve `u16` critical assignments |
| `0x24` | `i16` active critical count |
| `0x26` | packed `u16` location metadata/status |

The metadata word is initialized by the final word of the serialized body
record. Its two low nibbles are the **damage appearance's references**, front
and rear, and they are computed at spawn rather than authored — see *The
damage appearance* below, where the trap in reading them the other way is set
out. The high flags:

| Flag | Observed use |
| ---: | --- |
| `0x8000` | section was hit |
| `0x4000` | selected armor facing depleted/breached |
| `0x2000` | section destruction state |
| `0x0800` | the two reference nibbles have been computed |
| `0x0100` | participates in an ammunition/explosion transfer condition |

The meanings of the other serialized bits are not yet established.

## The damage appearance: a Mech's parts darken as their section is hurt

Evidence type `static`, confidence `confirmed`, closed 2026-09-10 at
`0x10021376`, `0x10030260`, `0x1005B367` and `0x1001AFB0`, with a full-corpus
measurement over the archive's 291 chassis beside it
(`mercs-assets/tests/integration/corpus_damage_appearance.rs`).

**A section's visual state is a four-bit level**, `0` untouched and `15`
stripped. It is computed per actor per frame, written into the descriptor of
every model node tagged to that section, and read back by the per-face surface
filter, which folds it into the light the face is drawn with.

### The reference is derived at spawn, not authored

This is the trap in the mechanism and it cost a wrong first reading. The level
divides by a four-bit **reference** per facing, held in the two low nibbles of
the section metadata word — the low nibble the front's, bits 4 through 7 the
rear's — and those nibbles look like authored data. They are not. Across the
archive's 2,328 body records **2,312 author zero in both**, which the level's
own guard treats as *skip this facing*; taking them as authored reproduces the
appearance on five per cent of the game and leaves it dead everywhere else.

`0x10030260`, in the spawn pass, fills them in:

```text
if (section[+0x26] & 0x0800) == 0:                  /* not already computed */
    section[+0x26] &= 0xFF00                        /* clear both nibbles   */
    section[+0x26] |= 0x0800                        /* mark it done         */
    front = (int)( (structure + front_armour) / 5.0 )    /* [0x10087E08] */
    front = front > 15 ? 15 : front < 1 ? 0 : front
    section[+0x26] |= front
    rear  = (int)( (structure + rear_armour)  / 5.0 )
    rear  = rear  > 15 ? 15 : rear  < 1 ? 0 : rear
    section[+0x26] |= rear << 4
```

So a reference is **the section as it was built, counted in fives and capped at
fifteen**, and the `0x0800` bit is the once-only mark. Sixteen of the archive's
sections carry that mark already and keep the nibbles they were authored with;
every other section is given its own at spawn.

**Corrected 2026-10-02: "built" is the Mech's first launch, not "at full".**
The teardown exporter writes the word back as `(word | 0x800) & 0xFFF`
(`0x10059244`; the 8-bit build's `0x1004291A`), and the shell reloads it into
the career's record word for word, so a career Mech's references are frozen at
the armour and structure it had at its first launch and kept from then on. For
a Mech bought or built whole that is its undamaged state; a salvaged Mech
inherits the stock words and takes its references from the damaged state it
first launched in. See *A Mech launched damaged* below.

A section under five points of armour and structure together computes below one
and the clamp sends it to **zero, not one** — so it has no reference and never
darkens at all. 168 of the 2,328 are in that state.

### The level

`0x10021376` runs per actor, gated on message `0x8D`, and for each of the eight
sections computes one level per facing. **Corrected 2026-10-02: that is the
network message's receiver.** In a single-player game the level is written per
hit, inside the damage dispatcher (`0x10037F1F`–`0x10037FCA`), for the facing
struck; the 16-bit build's start-of-mission sweep computes it and throws it
away (`0x1003872E`), so a Mech launched damaged looks clean until each section
is hit, where the 8-bit build applies it at spawn (`0x10029030`). The formula
is the same:

```text
front = (int)( 15.0 - (section[+0x00] / 4.0 + section[+0x08]) * 3.0 / (meta & 0x0F)      )
rear  = (int)( 15.0 - (section[+0x04] / 4.0 + section[+0x08]) * 3.0 / ((meta & 0xF0) >> 4) )
level = max(front, rear)
0x1005B367(actor->[+0x20]->[0]->[+0x40], level, section_index + 1)
```

`+0x00` is front armour, `+0x04` rear armour and `+0x08` internal structure. The
constants are `[0x10099FBC]`, `[0x1008723C] = 3.0` and `[0x10087240] = 15.0`,
and the cast truncates as `_ftol` does, so a section at or above its reference
gives a negative level rather than a rounded zero.

**The divide by four is not a weighting, and calling it one is the second
trap.** `[0x10099FBC]` is the multiplier the spawn pass has just applied to the
player's own armour — `0x1003038A` multiplies `+0x00` and `+0x04` by it — and
it is `4.0` at every one of the three difficulty settings. So the divide takes
the stored armour back to the points the reference was computed from, and the
level is exactly zero for a section at full. `0x1002FA3E`–`0x1002FA93` sets the
three multipliers from the difficulty byte at `[0x100AEA44] + 5`:

| Difficulty | player, `[0x10099FBC]` | lancemate | everyone else, `[0x10099FB8]` |
| ---: | ---: | ---: | ---: |
| 0 | 4.0 | 3 | 1.0 |
| 1 | 4.0 | 3 | 3.0 |
| 2 | 4.0 | 4 | 4.0 |

**Corrected 2026-10-19 (the stage 7 difficulty read, checked again by D6):
the per-hit level divides by two constants, not one.** The formula above, with
`/ 4.0` throughout, is the network receiver's. The single-player writer divides
the player's armour by `[0x10099FBC]` (`0x10037F4B`, after the index test at
`0x10037F34`) and **every other actor's by the enemy multiplier**
`[0x10099FB8]` (`0x10037F89`), not by that actor's own (8-bit
`0x10028AD8`/`0x10028AF5`, the same). So an enemy is measured correctly, and a
friendly actor on EASY (stored x3, divided by 1) looks less damaged than it is.
The earlier sentence here, that "an enemy Mech on the easier settings has its
armour counted at a quarter and is drawn part-way damaged from the start",
holds only for the network receiver `0x10021376`, and a network game forces
HARD, where every multiplier is 4, so it never shows.

This project stores armour multiplied by the level since D6 (ADR 0061, a
placeholder; `mercs_sim::difficulty`) and divides each actor's armour by its
own multiplier, structure by nothing (`damage_appearance_level_scaled`). The
friendly-on-EASY quirk is not reproduced; the owner has not ruled on it.

**A facing whose reference is zero is skipped**, which is the guard on each
branch, and the **rear facing is computed for the three torsos alone** — the
loop's arms test the section index plus one against 2, 3 and 4, and every other
section's rear level stays at the zero the loop head writes. **The worse of the
two facings is what shows.** A Mech with a stripped back and an intact front
looks damaged from every angle, which is a simplification the original makes
and not one to reproduce by accident.

Measured over the whole archive with the references derived: every one of the
2,328 sections is level zero at full, 2,160 reach fifteen when stripped and the
other 168 are the ones too small to have a reference. Most sections begin to
darken with between a tenth and a quarter of themselves gone.

### How it reaches the model

`0x1005B367(node, level, section_code)` walks the node tree and is the same
`OBJL` machinery the section thrower and this project's hit resolver already
read:

1. the node's descriptor is `node[+0x6C]`, and its **current** level is
   `0x10003BEA(descriptor) & 0xF0 >> 4`;
2. the new level is refused unless it is `> 0`, `< 16`, **and greater than the
   current one** — so a section's appearance only ever worsens, and repairing
   armour mid-mission would not undo it;
3. if the descriptor's `+0x16` — **the section tag**, the same field
   `docs/formats/bwd-model-states.md` records and the thrower compares — equals
   the section code, `0x10003BC4(descriptor, level << 4)` writes it;
4. the walk then recurses over the node's children, `node[+0x04]` chained
   through `+0x08`.

So the level lands in the **node descriptor's own flags**, on every node tagged
to that section, and it is a property of the drawn tree rather than of the Mech
record.

### What the draw does with it

**One consumer, and it is the per-face surface filter.** `0x1001AFB0` — the
same filter [the surface word](../formats/poly-surface-word.md) calls the
primary one — is installed into the filter slot `[0x1009E970]` at `0x1001BCCC`,
beside the class dispatcher at `[0x1009E974]`, and the model emitter runs it on
every face between the back-face cull and the display list. It has **no call
site**: the slot is how it is reached, which is why a scan for callers finds
none and why a byte-level scan for the relative encoding finds none either.

At `0x1001B588` it reads the level straight off the descriptor's first word,
`(word & 0xF0) >> 4`, for a node whose type word `+0x02` has bit `0x100` set or
whose `0xF0` field is `0x50`, and only when the level is above zero. Then, on
the face's computed light index `L` — a `0..15` figure `0x1002F543` produces
from the sun, the dynamic light pool and the fog, `15` being full brightness —
it takes one of two arms:

```text
PLNT +0x3C non-zero (21 maps):  L' = L + (int)( level * (15 - L) / 15.0 )     0x1001B5D4
PLNT +0x3C zero     (47 maps):  L' = (int)( (int)((16 - level) / 16.0) * L )  0x1001B657
```

and applies the same expression to the light level of every vertex in the
frame's vertex array (`[0x100E2B60]`, `+0x2C` per entry), which is what carries
the term onto a **textured** face. The flat shade then lands in the surface
word: bits 8 through 11 for classes 2, 5, 6 and 7, bits 0 through 3 otherwise,
where it is the low nibble of a palette index whose ramps run dark to bright —
measured over all 122 archived palettes, 1,656 of the 1,952 sixteen-entry ramps
rise in luminance from the low nibble to the high one and 187 fall.

**Which arm a map takes is what a flight sees, and it is the first thing to
check before calling the appearance broken.** The owner flew it on 2026-09-10
and reported that limbs never darken; both maps he was on — `sol4scn1` and
`lut4scn1` — author the brightening arm. He then found the split himself: parts
darken on `sol5scn1` and do not on `sol4scn1`, which is exactly what this field
does.

**This project no longer takes either arm by default.** A hurt section grades
down to black on every map, which the owner flew on 2026-09-11 and asked to
keep; `MERCS_DAMAGE_SHADE=classic` restores the module's own choice, arm for
arm. The specification below is the module's and stands whatever the default
is. See ADR 0019's presentation group and
[divergences](../divergences-from-the-original.md).

**The two arms do opposite things, and the darkening one has no gradient in
it.** `(16 - level) / 16` is under one for every level the consumer accepts and
`_ftol` throws the fraction away, so on the 47 maps that author zero a section
goes black on its first level and stays there; on the other 21 it is washed
towards full brightness in proportion. Both are read to the instruction. That
the first is plainly a truncation of an expression written to grade is an
observation about the arithmetic and not a licence to change it — see ADR 0019's
presentation group and `MERCS_DAMAGE_SHADE`.

Two further arms read the same nibble under the alternate render modes: mode 1
(`0x1001B192`) and mode 3 (`0x1001B245`) return one of three fixed palette
indices from it, which is the target pane's damage shading and is already built
as `mercs_render::hud_original::target_shade_colour`.

### What this project builds

`mercs_sim::damage::damage_appearance_level` is the level, with
`appearance_reference` for the spawn pass's derivation; ADR 0014's durability
multiplier is divided out of both, so a balance lever cannot change the picture.
`mercs_render::raster::DamageAppearance` is the fold, applied once in
`mercs_render::submit`'s face pass — **above the device seam**, which is where
the original applies it too, so the software rasteriser and the hardware device
take it from one expression rather than from two. Its three arms are the two
the module has and the graded darkening this project ships. The client carries the level
per part by its `OBJL` tag, the same route `hidden_parts_of` takes.

## Armor and internal arithmetic

For the selected facing, the core operation is equivalent to:

```text
armor = armor - damage
mark section hit

if armor <= 0:
    mark armor breached
    internal = internal + armor
    armor = 0

    if internal <= 0:
        destroy section
    else:
        run breach-critical attempts
```

Because the negative armor remainder is added to internal structure, it is the
overflow damage. An exact reduction to zero is still a breach but transfers
zero internal damage and can still initiate critical attempts. The dispatcher
does not clamp negative internal structure before entering section destruction;
the destruction handler later sets the section to zero.

The `mercs-sim` crate implements this deterministic core separately from RNG,
effects, and actor-state transitions. Tests preserve exact-zero, overflow, and
depletion edge cases.

## Breach critical attempts

The legacy loop compares its iteration counter against a newly drawn value in
`0..4` on every condition check. It does not visibly cache one attempt count.
Compatibility mode should preserve that unusual re-sampling unless dynamic
evidence disproves the decompiler interpretation.

On each attempt, a draw in `0..99` has these outcomes:

| Draw | Outcome |
| ---: | --- |
| 12 | destroy the section immediately |
| 0..19 except 12 | damage one randomly selected active critical assignment |
| 20..99 | no critical effect |

Thus a single attempted roll has a 1% immediate-destruction outcome, a 19%
component-critical outcome, and an 80% no-effect outcome. These are per-attempt
probabilities, not the probability for an entire armor breach.

Read to the instruction on 2026-09-05 (`0x10037E4B`–`0x10037F1A`, in the
dispatcher): a breach that leaves no structure destroys the section
(`0x100365B8`) and takes no attempts; otherwise `for (i = 0; i <
random_mod(5); i++)` draws `random_mod(100)`, and **below 20 with an active
assignment in the section** a 12 destroys the section and ends the loop and
anything else calls the critical handler on the assignment at
`random_mod(active count)`. Every draw is the 127-entry table random the AI
draws from, and which entry a draw reads depends on everything drawn before
it, so the 12 lands when the cursor happens to reach an entry at 12 modulo
100. `MissionRuntime::{deliver, breach_criticals}` build it on every damage
path — projectile, splash and collision.

## Critical assignment effects

The selected `u16` code follows the classes documented in
[mek.md](../formats/mek.md):

- A weapon hit disables the matching runtime weapon instance and removes every
  matching critical assignment across all eight sections.
- An ammunition hit reduces its linked ammunition pool and disables linked
  weapons when the pool is depleted, and **explodes a bin with rounds in
  it**; the arm, its transfer and CASE are read below.
- Installed equipment is resolved to its family and dispatched; **the arms are
  read to the instruction and built**, 2026-09-11. See *The installed-equipment
  arms* below. The summary that used to stand here — *confirmed consequences
  include actuator mobility reduction, heat-sink cooling reduction, and
  jump-jet reduction* — was right about those three and silent about the two
  families that **destroy the Mech**.
- The selected assignment is removed by shifting the remaining active prefix
  and decrementing its count.

When a section is destroyed, the component sweep repeatedly damages slot zero.
Since every call removes and shifts the active prefix, all critical assignments
in that section are processed.

**The sweep is `0x1003653C`–`0x100365B7`**, read 2026-09-06 after the owner
reported a Mech with both side torsos and both arms gone still firing all but
one of its weapons. It takes the section's active count once
(`word[section+0x24]`) and calls the handler that many times on slot **zero**,
and — the detail that matters — it passes the handler's fifth argument as
**`1`**. Of the handler's seven callers only three do: this one and
`0x10037316`/`0x1003734D`; the ordinary damage path, the ammunition
explosion's inward transfer and the overheating cook-off all pass `0`. So a
section going takes its bins with it and **does not cook them off**.

**This is why the firing path tests only the weapon's own destroyed flag.**
There is no test anywhere of a mount's location against its section's
structure: a section's weapons are disabled one at a time as the section
goes. A client that reproduces the predicate without the sweep gets exactly
what was reported.

**The sweep runs before the location-specific behaviour**, and the order is
visible: a leg that survives its own destruction on the 95-in-100 draw has
already lost whatever was mounted in it.

`MissionRuntime::sweep_components` builds it, and `critical_hit` carries the
fifth argument.


### The installed-equipment arms

Read to the instruction on 2026-09-11, `0x1003719E`–`0x100379C3`, and built as
`MissionRuntime::equipment_critical`. This replaces *not read in this pass*.

**The family is quantised by ten, not by fifty.** `0x100371A2` computes
`(code / 10) * 10` and every one of the seventeen cases is a multiple of fifty,
so only instances `0` through `9` of a family reach its arm and instance `15`
of the hip falls to the default. `mek.md` gives the family as `(code / 50) * 50`
and that is the **shell's** classifier at `0x1004A6C4`, not this one; the two
disagree and both readings are correct where they stand.

| Family | Names to the pilot | What it costs beyond the slot |
| ---: | --- | --- |
| 7,300 shoulder | `sensors` | the cockpit's own damage |
| 7,350 / 7,400 / 7,450 arm actuators | `arm` | the cockpit's own damage |
| 7,500 hip | `hip` | a tenth off the drive impairment |
| 7,550 upper leg | `hip` | a tenth |
| 7,600 lower leg | `leg` | a tenth |
| 7,650 foot | `hip` | a tenth |
| 7,700 sensors | `sensors` | the cockpit's own damage, at more than twice the rate |
| 7,750 cockpit | — | **full-unit destruction** |
| 7,800 gyro | `gyro` | a tenth, **and the whole jump** |
| 7,850 engine | `engine` | a tenth |
| 7,900 life support | `life-support` | full-unit destruction, gated per map |
| 8,000 heat sink | `heat-sink` | one point of the chassis's cooling |
| 8,500 jump jet | `jump-jet exhaust port` | one jet's share of the thrust, and one jet |
| 9,000 Endo Steel | — | **redirects** the hit and keeps its own slot |
| 9,500 Ferro-Fibrous | — | the same redirect |
| 7,000 MASC, 7,050 targeting computer, 7,100 ECM, 7,150 Artemis IV, 7,200 active probe, 7,250 TAG, 9,550 CASE | — | nothing; they reach no case (a pilot's MASC under Enhanced ends with any slot of it, `RULE` 148, ADR 0320) |

**Four things in that table are worth stating on their own.**

**Two arms kill and neither was on the old list.** The cockpit's
(`0x10037664`) has no message, no unforced gate and no state change: it calls
`0x10035EF6` for the local player, or for anybody in a game that is not
networked. Life support's (`0x10037504`) is the same call behind
`[0x100A6BC4]`, which the world loader writes as the **complement** of the
map's `PLNT +0x38` (`0x10070FBE`). **All sixty-eight shipped `PLNT` records
author `1`**, so that global is zero on every map and the life-support death
never fires — censused in `mercs-assets/tests/integration/corpus_planet_gates.rs`, which
exists because taking the field at face value would have made a life-support
critical fatal everywhere.

**The mobility cost is a tenth with a floor of four tenths.** Every arm that
does not return falls through the same tail (`0x1003798A`–`0x100379C3`), which
puts a non-zero impairment below `[0x10087F24]` back up to it. So mobility
criticals cost at most six tenths however many land, and the only routes to
zero are the leg arm's and the fall. **`0.2` is unreachable from equipment**,
which is what `MechState::impairment`'s note used to claim these arms produced.

**A heat-sink critical costs exactly one point of the chassis's authored
cooling.** `[0x10087F1C]` is `100 / 131072`, which is `dissipation_per_tick(1)`
— the same constant the cooling conversion is built on, met from the other
side.

**Endo Steel and Ferro-Fibrous are never consumed.** Their arm draws a slot in
the same section and re-enters the handler on it with the explosion suppressed,
then returns **past** the removal tail (`0x1003731E` jumps to the epilogue). So
the assignment stays and redirects every time it is drawn. The suppression is
also the recursion's bound: a redirect that lands on another Endo Steel takes
the forced path, which falls through to the removal.

**Built 2026-09-18**: `0x10017BD1`, the cockpit damage the sensors,
shoulder and arm-actuator arms cause. For the local player it walks the
thirty-four HUD elements at `0x1025F080` and, at `random_mod(10)` under `5` for
the sensors and under `2` for the others, steps each one state; see
`MissionRuntime::damage_hud_elements` and
[the HUD's element state](hud.md). With it every equipment family's arm is
built, and `StepReport::criticals_unbuilt` is gone.

### The critical handler, read to the instruction

`0x10036AA9(attacker, mech, location, slot, no_explosion)` on 2026-09-05. The
assignment's code is read from the section's active list (`+0xC + slot*2`,
`0x10036AED`) and its class is `code / 100`:

- **below 66, a weapon** (`0x10036B03`): the fourteen weapon instances at
  `mech+0x54` (stride `0x40`) are walked for the one whose `+0x2C` carries
  the code; for the local player it is named through a cue by class
  (`0x10036B7F`–`0x10036C96`); the instance is destroyed — its first word
  zeroed, `+8` set to `-1`, `+0x38` set (`0x10036C99`) — and every
  assignment with that code is removed from all eight sections
  (`0x10036CB6`–`0x10036D7B`), after which the handler returns. With no
  instance found it falls to the tail.

  **The naming is inside the walk, not before it**, and the order is
  load-bearing rather than incidental. `0x10036B4C` compares the slot's code
  against each mount's `+0x2C` and `0x10036B4F` skips everything below on a
  mismatch, so a code naming no mount reaches neither the unforced test at
  `0x10036B55` nor the local-player test nor the switch. That is what keeps an
  **empty** assignment quiet: a location carries twelve and a chassis fills
  only some of them — 8,194 of the 22,698 active slots in the archive hold
  nothing — and an empty code is zero, whose class is zero, which the switch
  names *LRM*. Announcing before the walk reports an LRM critical on any
  breached section with a spare slot, most often an arm, which holds twelve
  and mounts three or four.
- **7,000 to 9,999, installed equipment** (`0x1003719E`): the family
  `(code / 10) * 10` dispatches seventeen ways. **Read and built 2026-09-11**;
  see *The installed-equipment arms* below.
- **10,000 and above, ammunition** (`0x10036D93`–`0x10037199`): the bins at
  `mech+0x5C` (stride `0x20`, count `+0xDFC`) are walked for the one whose
  `+4` carries the code; the linked weapon record at `mech+0x1A4 +
  link*0xDA` loses the bin's rounds from its own count and its instances are
  disabled when that reaches zero (`0x10036E25`–`0x10036EA1`); then, with the
  fifth argument zero and **rounds in the bin** (`0x10036EA3`), the
  explosion: the local player hears `MECCHIN1` (SNDS `0xE1`, not placed)
  and `MECBACXX` (`0x100071C8(…, 0xCD)`, placed at the section), the
  computer says *internal ammo explosion detected* (`0x10010B01(1)`), and
  the palette dip's flag is set (`0x10036F29`; *What the player sees of a
  blow*, below; corrected 2026-10-02, it had read `0xE1` as a message),
  **effect 7** spawns at the node tagged for the section
  or, failing that, the centre torso's (`0x1005B2FC`, `0x10036F5D`), and
  **rounds × the bin's damage a round** (`+8`) comes straight off the
  section's structure (`0x10036FE0`). Structure below zero zeroes the
  section's armour and structure, clears the assignment, and destroys the
  section through the wrapper (`0x1003701C`–`0x10037052`); then, unless the
  section's `+0x26` carries `0x100` — **CASE** — the overflow, `fabs` of the
  structure, transfers inward by the table at `0x10037B3D` (left and right
  torso to the centre torso; each arm and leg to the side torso on its side;
  the centre torso and the head nowhere) and the handler is called on the
  target at `random_mod(its active count)`, the draw taken even when the
  count is zero (`0x1003706F`–`0x1003713B`). Then, with `[0x10099FB4]` set —
  `1` in the shipped data, an option toggled at `0x100271FA` and
  `0x1002722D` — for the local player or outside a network game, **the Mech
  is destroyed**: mode `+0xDD4 = 5` and full-unit destruction
  (`0x10037143`–`0x1003717F`). The bin's rounds are zeroed last
  (`0x10037182`). An emptied bin takes none of this.
- **The tail** (`0x100379C3`–`0x10037AD2`): for family `8,000` every
  assignment with the code is first purged from the section, shifting as it
  goes; then the assignment at `slot` is removed and the prefix shifted down
  by one — which, after a purge, removes whatever shifted into that slot.

The per-Mech update also reaches the handler at `0x1003A548`. This is not the
overheating cook-off, which is `0x10035915` ([heat.md](heat.md)). It is a
player-only critical on a section and slot picked by digit keys
(`[0x1009DA18]`/`[0x1009DA1C]`, written only in `0x10049AB8`), probably a
debug tool; that reading is inferred, not verified (2026-10-02). A wreck
still reaches this handler through splash; see
[mission-end.md](mission-end.md), *The pilot's status is written once*.
`MissionRuntime::{critical_hit,
ammunition_explosion, transfer_target}`, `CASE_BIT`,
`WeaponSlot::destroyed` and `ChassisSpec::{critical_slots, section_metadata}`
build the weapon and ammunition arms, the tail, the transfer, CASE and the
death; the equipment families are the lead.

## Section destruction cascade

The handler ignores location zero and a section already marked destroyed. It
sets internal structure to zero, marks the section, and performs the component
sweep before location-specific behavior:

- Left torso cascades to the left arm; right torso cascades to the right arm.
- Center torso cascades through both arms, both side torsos, and the head, then
  enters full-unit destruction.
- Arms enter detachment/presentation paths without directly destroying the
  entire Mech.
- A first leg loss has actor- and mode-dependent survival logic. In the common
  object-type branch, a draw below 95 restores internal structure to `1`, clears
  the destruction flag, and applies a `0.2` mobility scalar. Other contexts can
  retain destruction and zero mobility. Destruction of the other leg can
  cascade to center torso.
- Head destruction is also context-sensitive. One eligible local-actor branch
  reaches full destruction only on draws 0 through 19, and then throws the
  head's own nodes as the centre torso's tail throws its own (below);
  otherwise it restores internal structure to `1` and clears the destruction
  flag. Other actor contexts follow different gates.

Side-torso and survivor branches sometimes clear the same `0x2000` bit after
their cascade. This is documented as observed state behavior rather than named
as a permanent anatomical status until downstream consumers are traced.

**Which arms reach the thrower**, read on 2026-09-05 for the effects leg
(the thrown part). The
jump table at `0x10036A8D` dispatches on `location - 2`. Locations 2 and 4
take the side-torso arms (`0x1003665F`, `0x10036689`): destroy the arm on
that side, clear the section's own `0x2000` bit, throw nothing. Location 3
takes the centre torso's (`0x100368DE`): destroy 5, 2, 4, 6 and 1 in that
order, then fall into the tail at `0x10036A10`, which throws the section's
own nodes through `0x1005B528` when the fourth argument is zero (and
detaches them without a throw through `0x1005B4BE` otherwise) and enters
full-unit destruction (`0x10035EF6`) unless `+0xDD4` is 4 or 5, for the
local player or with `[0x100A6C3C]` zero. Locations 5 and 6 take the arms'
(`0x1003697E`, `0x10036947`): throw the section's nodes. Locations 7 and 8
take the legs' (`0x100366B3`, `0x100367C8`): with `+0xE40 & 0x20` clear
draw `0..99`, and on `< 95` with the fourth argument zero and the common
object type restore the leg to `1.0`, clear its `0x2000` bit and write `0.2`
to `+0xDE4`; otherwise throw the leg's nodes, write `0.0` to `+0xDE4`, set
`+0xE40 & 0x20` and, for the common type, `+0xE42 & 0x4` with a time at
`+0xE50`; with the bit already set, destroy the centre torso and then fall
into the same tail. Location 1 takes the default (`0x100369B5`): draw
`0..99`, and on `< 20` for the local player or with `[0x100A6C3C]` zero
enter full-unit destruction (`call 0x10035EF6` at `0x100369E9`) **and then
jump into the same tail** (`0x100369F1 jmp 0x10036A10`), else restore the
head to `1.0` and clear its bit (`0x100369F3`-`0x10036A0E`). The tail throws
the head's own nodes through `0x1005B528` at `0x10036A23` (or detaches them
through `0x1005B4BE` with the fourth argument set), and its own full-unit
destruction at `0x10036A42` finds `+0xDD4` already 4 and passes. **So a
head that kills the Mech throws its own nodes, and only the side torsos
never throw theirs.** The 8-bit build is the same: its head arm is the
dispatch's default too (`0x10027B04 cmp eax, 6; ja 0x10027CA6`), it enters
full-unit destruction at `0x10027CCE` (`call 0x10027650`) and runs straight
on to the throw, `0x10044040` at `0x10027CE5` (`0x10043FF0` at `0x10027CF2`
with the argument set), then the same lifecycle test at `0x10027CFE`.
Corrected 2026-10-18 (wave 5, V9): this paragraph had read the jump at
`0x100369F1` as the arm's end, and this project threw nothing on a head kill
until `RULE` version 30 (placeholder; `mercs_sim::head_throw`). Full-unit
destruction itself (`0x10035EF6`, read to its `ret` at `0x1003653C` the
same day) throws nothing, scatters nothing and writes no height: the kill
line, the tallies, the contact flags `|= 6`, `+0xDBC = 0`, the lifecycle 4
(or 5 for an ejected local player), the AI reset `0x10008330`, and
`0x1005C7D2` on `+0x140`; the 8-bit `0x10027650` writes the lifecycle and
calls neither thrower nor the scatter. The wrapper `0x100365B8` passes zero
as the fourth argument; `0x10038750` passes one.

### How many hits a leg takes, and why it reads as a fault

Asked on 2026-09-06, after the owner put about thirty clan ER large laser
shots into one leg of a Commando, watched it go yellow then red, and watched
the last twenty-six land without taking it off. **The path is not broken and
this project matches the module instruction for instruction**; the number is
the surprise.

The leg arm draws `0..99` through `0x1005169C` — `table[cursor++] % 100` on
the 127-entry uniform table — and `0x100366D7` compares it against `0x5F`,
taking the loss only on `>= 95`. Everything below restores the leg to **one
point** of structure (`0x100366F0`, `1.0f` into the section's `+0x08`),
clears its `0x2000` mark and writes `0.2` to `+0xDE4`. So:

- a restored leg is at one point with no armour, which is the deep red the
  owner saw, and **the next hit that lands on it empties it again** and draws
  again;
- the expected cost of taking a leg off is therefore about **twenty further
  hits** after the first one that empties it;
- the breach criticals' `12` is not a second route past the roll: `0x10037ED7`
  calls the handler through the wrapper `0x100365B8`, which passes zero as the
  fourth argument, so the survival draw still applies. The only caller that
  passes one is `0x10038750`, a call site inside the start-of-mission method
  `0x100380D0` that destroys a section already at zero — the launch path, not
  a weapon; see *A Mech launched damaged* below for what the `1` changes.

`MissionRuntime::a_leg_takes_about_twenty_hits_to_come_off_after_the_first`
measures this build against that: **153 of 200 legs come off inside thirty
hits, at a mean of fourteen**, so a run of twenty-six that does not is about a
one-in-four outcome. The test pins the rate so a later change cannot move it
quietly.

**The owner replaced the rule, and the replacement is the shipped one**
([ADR 0013](../decisions/0013-leg-loss-survival-roll.md), 2026-09-06). The
argument is that the draw is per *hit* and not per unit of damage, so it ranks
weapons by rate of fire: a twenty-missile volley, a machine-gun burst of twenty
rounds and twenty clan ER large laser shots all take a leg 64% of the time,
because the damage column does not appear in the rule at all.

**What the rule was reaching for is kept.** A leg should not fall off the
instant its structure crosses zero, and the `0.2` hobble the restore writes is
a state worth having — at one point of structure it could never last long
enough to be one. So `LegLoss::TwoStage`, the shipped rule, holds a leg
**once**: the first hit that empties it restores half the section's **own
authored** structure, drops the drive multiplier to the module's `0.2` and
marks the leg (`MechState::hobbled`); the next hit that empties it takes the
leg off through the module's loss arm unchanged. The cost of a leg is
therefore `armour + structure + half the structure`, **in damage, whatever
delivers it**.

`StandIns::leg_loss` selects the rule and `MERCS_LEG_LOSS=classic` restores the
module's exactly — the reading above, its addresses and its measurement all
stay live, and the `mercs-sim` test fixture keeps the module's law so the
measurement still runs against it. The forced path and the actor-type gate are
kept under both. Nothing else in the arm moves: the throw, the zeroed drive
multiplier, the topple and the second leg's cascade are the module's either
way, and **the head's own draw is untouched**.

The `mercs-sim` runtime builds the cascade — the side torsos taking their
arm, the centre torso taking the arms, side torsos and head, the second leg
lost taking the centre torso — the throws, the two rolls' draws and restores,
the leg arm's impairment and the fall it seeds (`+0xDE4`, `+0xE42 & 4`,
`+0xE50`; [Mech movement](mech-movement.md), *The topple*), in
`MissionRuntime::section_destroyed`, entered on the handler's own condition:
structure at or below zero with the section's `0x2000` mark clear
(`MechState::destroyed_marks`), the mark set on entry and cleared by a
restore or after a side torso's cascade, swept over every Mech after every
damage path. Full-unit destruction is the mark below, set by the centre
torso's tail and the head's draw below 20 and lit once by
`MissionRuntime::light_death`.

## A Mech launched damaged

Read 2026-10-02 from both builds, after this project was found treating a
career Mech's carried damage as its full state.

**The original builds the mission's Mech from the damaged configuration
alone.** At launch the shell writes each assigned Mech's live record to its
`…MER.MEK` (`0x10024A97` → `0x10048514`), section words unchanged
(`0x10048882`), and the simulation loads that one file per actor
(`0x1002F9E0`): the section array at `[mech+0x58]` and a raw copy at
`mech+0x60..0x19F` (`0x1002FFFF`, `0x10030017`), whose only readers are the
teardown exporter's (`0x10059278`, `0x1005947A`). **No undamaged record and no
per-section maximum reaches the mission** but the coarse reference nibbles in
each section's word (*The reference is derived at spawn* above), which are
frozen at the Mech's first launch. So:

- **The HUD's wireframe** divides by those nibbles every frame
  (`0x100610DD`–`0x1006119A`): a Mech launched damaged shows its damage from
  the first frame.
- **The HTAL bars** compare against a snapshot of the armour taken at mission
  start (`0x100380D0` → `0x10016ED7` → `0x10060920`, `0x10060EF2`): a Mech
  launched damaged reads full there.
- **The model's damage appearance** uses the nibbles, written per hit in the
  16-bit build and at spawn in the 8-bit build (*The level* above).
- **The leg's and head's restores** are the constant `1.0` (`0x100366F0`,
  `0x100369F6`), and **the heat override** reads no structure: the shares this
  project's own rules take (ADR 0013's half, the override's third) have no
  counterpart.

**A section already lost is lost from the start.** The Mech class's
start-of-mission method `0x100380D0` (slot 2 of `0x1008F400`), run for every
actor when the mission begins (`0x100157A0`, from `0x10046E3C`) and again on a
respawn (`0x10051DA0`), sweeps the eight sections of an actor **on the player's
side** (`[obj+8]`, `0x1003855C`) and, for one whose structure is exactly zero
(`0x10038731`; the exporter writes zero for every dead section), calls the
handler as `(-1, mech, location, 1)`. The `1` changes three things: a lost leg
is not restored (`0x100366DD`; the roll is still drawn, `0x100366CA`, so the
random stream advances), the section's own parts are detached rather than
thrown (`0x1005B4BE` in place of `0x1005B528`), and the centre torso's tail
does not destroy the Mech (`0x10036A42`). The component sweep still runs, with
no explosion (`0x1003655D`); the cascade passes `0`, so a side torso lost
before launch throws its arm as the mission starts (`0x1003666B`); and the
head's arm ignores the flag. **A leg lost before launch therefore takes the
drive and seeds the fall at mission start** (`+0xDE4 = 0`, `+0xE40 |= 0x20`,
`+0xE42 |= 4`, the rate drawn; the 8-bit build alike, its push of `1` at
`0x10029042`). A lost head or centre torso never launches: the shell writes
such a Mech off (`0x1004A391`). **The sweep says nothing** (read
2026-10-02, both builds): the exporter zeroes every slot of a dead section
(`0x10058F90`, codes put back only where structure is above zero,
`0x100593A0`), a code of `0` walks the weapon arm and matches no mount (every
mount's `+4` is `-1` until the loader fills it, `0x10058F30`, and the walk
skips those), and the component sweep `0x1003655D` calls the handler with its
**fifth** argument `1` anyway, which `0x10036B55` tests before any naming.
The section handler with its flag makes no message or cue of its own.

**What this project builds** (the owner's choices, 2026-10-02):

- `MechState::undamaged`, each section's armour and structure undamaged at the
  durability scale, set at launch from the career's repair levels or, without
  them, the archive's record of the configuration
  (`campaign::apply_launch`), as the shell's repair reference takes them.
  **"Full" is that, wherever this project measures damage**: the damage
  appearance's derived references (drawn from the first frame, the 8-bit
  build's way), the HUD's section shares, the cockpit displays' wear, and the
  shares of this project's own rules. Against the original's frozen nibbles
  it differs only for a salvaged Mech, which here reads its true wreck.
- `MissionRuntime::settle_launch_damage`, the start-of-mission sweep, with
  `MissionRuntime::destroy_section`'s `at_load` as the handler's flag. Before
  it, the first step's settle destroyed such a section as a shot would:
  thrown, rolled, and for a leg held on ADR 0013's half of nothing.

## Sections a loadout authors empty

Read 2026-10-15 from both builds (wave 5, A7), after the owner checked the
original: sig2scn1's two Clan turrets "remain until the player fires upon
them" (his Q24 of stage 2b). They fly `TURRETB` (class 3) on `TUR00MLA`,
which authors no armour, rear armour or structure in both side torsos and
both legs: `HD (15,0,8)`, `LT (0,0,0)`, `CT (15,0,8)`, `RT (0,0,0)`,
`LA (5,0,3)`, `RA (5,0,3)`, `LL (0,0,0)`, `RL (0,0,0)`. **They are the
only two of the 572 mission spawns whose loadout authors an empty section**,
and the only built actors that carry a section at or below zero structure
(the census `mercs-app/tests/integration/empty_sections.rs`); none of the
section words carries the destruction mark `0x2000`.

**Neither build has a sweep that would take such a section.** Every entry
to the section handler (16-bit `0x100365D3`, through the wrapper
`0x100365B8`; 8-bit `0x10027AB0`, through `0x10027A90`), found by the
call index and confirmed by a byte-level `E8` scan of each image:

| Caller | 16-bit | 8-bit |
| --- | --- | --- |
| the damage dispatcher, a breach leaving the struck section's structure at or below zero | `0x10037E6D` (the test at `0x10037E4B`) | `0x10028A36` (`0x10028A28`) |
| a breach critical's draw of 12 | `0x10037EE3` | `0x10028B3B` |
| an ammunition explosion | `0x10037052` | `0x100281D8` |
| the shared family's start-of-mission method, structure exactly zero, flag `1` | `0x10038750` in `0x100380D0` | `0x10029048` in `0x10028C20` |
| a network packet (`0x8D`) | `0x10021997` | `0x100178C4` |
| two cheat keys (attacker `-2`) | `0x10025EBD`, `0x1002754B` | `0x1001AAD2`, `0x1001BBCC` |

and the handler's own cascades. The start-of-mission method sweeps only an
actor on the player's side (`0x1003855C`; `0x10028EF8`), and it is the
shared family's slot 2: class 3's row of the actor-class table (16-bit
`0x1008F440`, 8-bit `0x1006E310`) installs `0x100587E0` (8-bit
`0x100422A0`) there, which calls no handler. So an opposing emplacement's
empty section is untouched until something strikes it:

- **A shot** on a part tagged to it breaches its armour of nothing and adds
  the whole damage to its structure, which goes below zero, and the
  dispatcher enters the handler then. A leg's arm draws its roll; on class 3
  (the restore asks for class 1, `0x100366E8`) the loss sticks, the leg's
  nodes are thrown, the
  drive is zeroed and the leg-lost bit `+0xE40 & 0x20` set; the **second**
  leg, finding that bit, takes the centre torso and the turret is destroyed.
  A side torso cascades into its arm.
- **A splash** strikes all eight locations (`0x10012B59`), so it takes both
  empty legs, the second taking the centre torso, in one blow.
- A shot on a part tagged to an armoured section (`TURRETB`'s parts are
  tagged to the head and the arms) takes that section as on any Mech: the
  head's arm draws `0..99` and below 20 destroys the turret.

**This project departed**: its catch-all settle
(`MissionRuntime::settle_every_mech`, after every step) runs the handler for
every section at or below zero structure with its mark clear, so on the
first tick it took both empty legs, the second leg the centre torso, and
the turrets were wrecks before the player saw them (`AI 9 destroyed,
credited to nobody` at tick 1, MC7). **Fixed in both presets**
(`mercs_sim::empty_sections`, `RULE` version 27, a placeholder): a section
whose undamaged figures are empty is marked unstruck at construction
(`MechState::unstruck_empty`); the settle passes it over while it is
unstruck, its structure still exactly zero; a damage path that takes its
structure below zero, or the handler reaching it by a cascade, ends that.
The second leg's test and the cascades ask the same thing, standing in for
the original's leg-lost bit and its mark. The shared family on the
player's side is left to the settle as before, since the original's start
sweep takes its empty sections at the mission's start (the player's own
career launch runs it, `settle_launch_damage`; no shipped spawn reaches
it). A recording from before version 27 replays with the sections lost;
`MERCS_EMPTY_SECTIONS=lost` is the control. Measured in
`empty_sections.rs`: both turrets live through 7,200 ticks of sig2scn1
with their four empty sections unstruck (the control wrecks both on tick
1); fired on through the part boxes they die to the head's draw, credited
to the player; mcc2scn1's and iva1scn1's armoured turrets, and everything
else in those missions, step to the same state under either rule. **Their
orders hold them dormant at first**: both enter `shutdown` (state 10, the
dormant bit `0x10`, which the player's validator refuses) on the first
tick and are released at tick 3,802 (about 21 s), after which they are held
as targets and fight; mcc2's and iva1's are awake from the start. In the
client (`--probe turret-review`), fired on with everything, one died to an
LRM salvo's splash (both empty legs, the second taking the centre torso)
and the other to the head's draw, each credited to the player.

## Full-unit destruction

Read to the instruction on 2026-09-05. `0x10035EF6(attacker, mech)` is the
death, and **it is a mark, not a section at zero**: nothing in it touches
the eight sections, and its callers decide when a Mech is dead — the
handler's centre-torso tail (`0x10036A81`, after the throw, unless
`+0xDD4` is already 4 or 5, for the local player or with `[0x100A6C3C]`
zero), the head arm's draw below 20 (`0x100369E9`, the same gate), the
critical-damage handler at three sites (`0x1003717A`, `0x1003752E`,
`0x10037685`), two sites in `0x10020760` and one each in `0x10021376`,
`0x10035915`, `0x10035A9B` and `0x10037FD6`.

**Two of those seven are read now**, both on 2026-09-11 and both in the heat
module's severe band: `0x10035A9B` is the band's not-overriding arm, twenty
seconds above `100`, and `0x10035915` is the **tail of the override's
lottery** — the walk for a live ammunition bin ends here when it finds none,
which is what makes overriding fatal to a laser boat rather than free. See
[heat.md](heat.md), *The severe band*. The other five are unread.

In order:

- `0x10035F00`: no world object, return. `0x10035F0F`–`0x10035F35`: for
  the local player (`[obj+4] == [0x100AEA48]`) with the byte at
  `[0x100AEA44]+1` set and `+0xDD4` not 7, return; the byte is not read
  further. **That byte is named now** (2026-09-11): byte `1` of the 23-byte
  `mw2dif.cfg` buffer, a **player-invulnerability cheat** whose other readers
  are this routine's caller in the severe band and the general damage
  dispatcher's own opening guard at `0x10037BC6`. It ships clear, so nothing
  here is skipped in a shipped game. See [heat.md](heat.md).
- `0x10035F3F`–`0x10035F5A`: **already dead, return** — `[obj+0x14] & 2`
  or `& 4`, the two lifecycle bits the sensors' actor validator rejects on
  (`ContactFlags::DESTRUCTION_A`, `DESTRUCTION_B`).
- `0x10035F5F`: the locked target at `[0x100B1954]` is cleared if it is
  this object.
- `0x10035FA5`: the attacker is written to `[obj+0x13C]`. The kill table
  at `0x101FD732` (`[attacker*16 + slot*2]`, a `u16`) is guarded by a
  comparison of the table's address with itself (`0x10035FAB`) and is
  never counted here; a second copy of the count at `0x1003608C` runs
  only with `[0x100A6C3C]` set.
- `0x10036002`–`0x100360BD`: a victim on the local player's side
  (`[obj+8]` equal to the player object's) bumps `0x101FD716` or
  `0x101FD714` by `+0xDD4 == 5` and calls `0x10059A10(mech)`; then
  `0x100410DC()`. **`0x10059A10` is named now** (2026-09-11): it links the
  dead Mech onto the salvage candidate list the mission's teardown writes
  to `salvage.mw2`, and it is called a third time below, on the relation
  `1` tally, so an enemy the player kills is a candidate too. See
  [campaign salvage](campaign-salvage.md).
- `0x100360C2`–`0x10036145`: the message byte `0x101FD6FD` (4, or 2 for
  `+0xDD4 == 5` with `[0x100A6BC4]` zero) and a cue through
  `0x10010AB9(0x20 or 0xC, -1)` for the local player.
- `0x10036145`–`0x1003625B`: **when the attacker is the local player**
  (`0x10036148` compares the first argument against `[0x100AEA48]`, the
  local player's actor index), the score `[0x100AD338]` and one of six
  `u16` tallies, chosen by the victim's class being `1` or not
  (`cmp dword [obj], 1` at `0x10036159`) and then by its relation
  (`0x1002A7C1`: 0, 1 or 2) — `0x101FD6EB`, `0x101FD6E7`, `0x101FD6E9`
  for a Mech and `0x101FD728`, `0x101FD724`, `0x101FD726` for anything
  else. The score goes **down** by one on relation 0 and up by one on 1
  and 2, and only for a victim of class `1`. The salvage candidate link
  `0x10059A10(mech)` is on one arm alone: class `1`, relation `1`.
- `0x1003625B`–`0x1003633E`: a **second** tally block, gated on
  `[obj+0x14] & 0x1400` and on nothing about the attacker, splitting the
  same two ways into six more counters — `0x101FD702`, `0x101FD6FE`,
  `0x101FD700` and `0x101FD72E`, `0x101FD72A`, `0x101FD72C`. Twelve
  tallies in total, and only the first six are behind the local-player
  gate.
- `0x1003633E`–`0x100363C9`: for a relation of 1 a cue by the victim's
  raw class (`[obj][0]`, 1 to 8) through an eight-entry table at
  `0x1003653D` — `0x10010AB9(0x15, 0x17, 0x19, 0x16, 0x17, 0x17; -1)`,
  with classes 6 and 7 posting nothing.

  **It is reached by every path**, which the ordering above hides: the
  local-player guard at `0x1003614E` jumps to `0x1003625B`, the second
  tally block, which is reached by falling through as well and which ends
  in `0x1003633E`. So the scoring is the player's kills and **the
  announcement is not** — the computer says
  an enemy has died whoever killed it, a lancemate included. The player's
  own death says nothing because the player's group is relation `0`, not
  because anything tests for the player. Built 2026-09-07 as
  `MissionRuntime::announce_kill`; the class-to-line table is
  `mercs_sim::messages::kill_line`.
- **`0x100363C9`: `[obj+0x14] |= 6` — the mark — and `+0xDBC = 0`**, the
  wreck's burn deadline the per-Mech update then arms on its first pass
  with effect 13 (`0x1003B677`; effect records).
- `0x100363EB`–`0x100364BD`: **`+0xDD4 = 4`**, the destroyed mode, kept
  at 5 only for the local player with `[0x100A6C3C]` zero; the AI reset
  `0x10008330(obj)`; and when the victim led its group (`0x1002A689(group)`
  is its slot) the next member takes the lead (`0x1000930C`,
  `0x10009417`) with a message formatted from `0x10099FC0` through
  `0x100315E2`.
  **Mode 5 is the pilot being out, not a second kind of destruction.** It is
  written before this handler runs — by the eject action through
  `0x10037FD6(mech, 1)`, which plays `MECBEJXX` (214), and by the ammunition
  explosion's auto-eject arm at `0x10037168` — so what this line preserves is
  an ejection, and only the player's. See
  [mission-end.md](mission-end.md), which is what the two modes then reach.
- `0x100364BD`: a member of the player's group lost, with `[0x100A6C3C]`
  zero, is reported through `0x10010985(6, [obj+0xC])` — the lancemate line
  *destroyed*, and **the player's own death is excluded from it**
  (`0x100364CE`). Nothing here ends the mission; the player's own death
  reaches a separate latch entirely, through the player-only pass in
  [mission-end.md](mission-end.md).
- `0x10036502`: `0x1001E9DF(slot, 1)`, `0x1005C7D2([obj+0x140])` and
  `[obj+0x140] = -1`. **`0x1001E9DF(slot, 1)` is the model state**, read
  2026-09-18: it rebuilds every one of the actor's parts in the model pool
  at `0x10250FA0` from its second `REPR` slot (`0x1001EB15`), skipping a
  part already thrown (category `0x50`, `0x1001EB6D`). The slots are detail
  levels, and the per-frame selector `0x1001F099` holds a destroyed actor
  (`+0x14 & 2`) at slot 1 wherever it is — the local player's at 0
  (`0x1001F1C9`–`0x1001F1FE`). So **a wreck is drawn at its second detail
  level**. The loader fills every unauthored slot with the last authored
  model (`0x1001E847`–`0x1001E890`), so for a chassis with one slot this
  changes nothing. Of the 124 tagged chassis, 18 author no second slot
  (`TANKB`, `SAMSITE`, the dropship `TURRETE` among them), 61 author one with
  the same triangle count (a `TANKA` 83 and 83, a Jenner 410 and 410), and 45
  one that differs (an Atlas 388 to 304). No chassis has a wreck model of its
  own. **Built** 2026-09-18 for the wreck alone (`Client::drawn_chassis`,
  `ThrownPart::wreck_model`): a destroyed AI actor is drawn at its second
  level, and so is a part thrown off it after its death, where what the
  killing blow throws keeps the first. The selector's distance levels for a
  live actor are not built; the owner kept every live actor at full
  detail.

So a dead Mech keeps whatever structure it had: a head kill leaves the
centre torso whole, and the sections go on taking damage — **twice over
under a splash**: the splash sweep doubles its damage, not its heat, for a
target whose `+0xDD4` is `4` (`0x10012C2E`–`0x10012C40`), and skips one the
scatter has taken (`0x10012BAC`). Built 2026-09-18
(`MissionRuntime::apply_splash`, `SPLASH_WRECK_SCALE`).

**What the runtime builds.** `MechState::destroyed`, set by


`section_destroyed`'s centre-torso tail and the head's draw below 20, and
`MissionRuntime::light_death` beside `settle_destroyed_sections`, which
once per Mech spawns effect 13, arms the wreck and sets both lifecycle
bits — so a splash, a collision or a landing that kills lights it as a
shot does. The head's kill throws nothing; the centre torso's still throws
everything. The statistics, the cues, the lead handover and the mode are
not built; the sensors already reject on the bits. A stand-in target with
no chassis keeps the damage-total death in the impact loop.

### Kill attribution

Read with the rest of the handler on 2026-09-05; stated as this project's own
rule on 2026-09-12, because [campaign salvage](campaign-salvage.md) needs *the
attacker is the local player* evaluated at the moment of death, on the victim,
with its class and relation still readable. The tally block was re-read to the
instruction on 2026-09-13 to settle a contradiction between this section and
the *Full-unit destruction* list above it; the list won on the shape of the
gate and both were wrong about its extent.

**The original carries the attacker into the death and keeps it.**
`0x10035EF6(attacker, mech)` takes it as its first argument, and every call
site listed above supplies one — the centre torso's tail (`0x10036A81`), the
head's draw below 20 (`0x100369E9`), the critical-damage handler's three
(`0x1003717A`, `0x1003752E`, `0x10037685`), the heat module's two
(`0x10035915`, `0x10035A9B`; see [heat.md](heat.md), *The severe band*) and
the ones the list above marks unread. At `0x10035FA5` it is written to
the victim, `[obj+0x13C]`. **That store is the only lasting record of who did it**:
nothing further in the handler reads it back.

**Two things beside that store are not the count, and both look like it.**

- The kill table at `0x101FD732` (`[attacker*16 + slot*2]`, a `u16`) is **dead
  code**. `0x10035FAB` guards it with a comparison of the table's own address
  against itself, so the branch is never taken; the second copy of the same
  count at `0x1003608C` runs only with `[0x100A6C3C]` set, which no shipped
  game does. Neither is reproduced here.
- `0x101FD714` and `0x101FD716`, the globals nearest it in memory, are bumped
  at `0x10036002` on the **victim** being on the local player's side, split by
  `+0xDD4 == 5` — the player's own Mech or a lancemate's. They are **losses**.
  Their address being near the mission handoff's kill offsets is a coincidence
  of layout.

**The real gate is `0x1003614E`, and it covers less than the address range
suggests.** Re-read to the instruction on 2026-09-13, because the *Full-unit
destruction* list above and an earlier draft of this section disagreed with the
paragraph between them. There are **two** tally blocks, not one:

- `0x10036145`–`0x1003625B`, **behind the gate**. `0x10036148` compares the
  handler's first argument — the attacker's actor index — against
  `[0x100AEA48]`, the local player's, and `0x1003614E` jumps past the whole
  block when they differ. Inside, `0x10036159` splits on the victim's class
  being `1`, and each half then splits on relation (`0x1002A7C1`: 0, 1, 2).
  Six `u16` counters, and the score `[0x100AD338]` on the class-`1` half only
  — down one for relation 0, up one for 1 and 2.
- `0x1003625B`–`0x1003633E`, **not behind it**. `0x10036260`–`0x1003626C`
  tests `[obj+0x14] & 0x1400` and nothing about the attacker; the same class
  and relation split gives six more `u16` counters. This block is reached both by
  the gate's jump and by falling through the gated one, so it runs for every
  death that gets this far.

Twelve tallies, six of them attacker-gated. **The ungated block is the
career handoff's**: its class-`1` relation-`1` counter is `0x101FD6FE`, the
handoff's `+0x1E`, and its other-class relation-`1` counter is `0x101FD72A`,
`+0x4A`. So the kill bonus counts every enemy destroyed, whoever killed it;
see [the mission result](campaign-mission-result.md), *Career handoff block*. **The salvage candidate link
`0x10059A10(mech)` is not one of them and does not follow their gate.** It has
three call sites in the image, all inside `0x10035EF6`: `0x1003603F` and
`0x1003605F` on the victim-is-on-the-player's-side arm above
(`0x10036014` compares `[obj+8]`, then `0x10036020` splits the player's own
Mech from a lancemate's by `+0xDD4 == 5`), and `0x100361D0` on the gated
block's class-`1`, relation-`1` arm. So the candidate rule is **two** tests,
not one, exactly as
[campaign salvage](campaign-salvage.md), *Which Mechs are candidates*, states:
the company's own wrecks are candidates however they died, and an enemy Mech is
a candidate only when the local player killed it. Reading the third site alone
loses every wreck the company brings home, which is the half of salvage the
player cares about most.
The announcement below both blocks is **not** gated on the attacker at all,
which is the trap `MissionRuntime::announce_kill` documents: the gate's jump to
`0x1003625B` reaches it, which is what makes a lancemate's kill speak.

**What this project threads.** `impact.source` — the handle a projectile is
attributed to, the firer's own world handle — used to stop at the Mech branch
of the impact loop, having already been spent on scenery damage. It is now
carried on as `by: Option<u32>` and reaches every site that can light a death
from a shot:

```text
the impact loop, by = Some(impact.source)
  |- deliver
  |    `- breach_criticals
  |         `- critical_hit
  |              |- equipment_critical, cockpit or life support
  |              |    `- settle_destroyed_sections -> light_death
  |              `- ammunition_explosion
  |                   `- section_destroyed -> sweep_components -> critical_hit ...
  `- settle_destroyed_sections
       |- section_destroyed -> sweep_components -> critical_hit ...
       `- light_death            <- the one place `by` is read as a value
```

Every one of those parameters is read. `light_death` is the only place the
value is *tested*; `equipment_critical`'s cockpit and life-support arms and
`ammunition_explosion`'s section destruction are the places it is *handed on*
to a death, and they are why `critical_hit` carries it at all. The heat
override's own episode is the one caller of `critical_hit` that supplies
`None`, because the severe band holds no attacker (below).

**The original's argument is an actor index and this one is a packed
`TargetHandle`** — the same identity in this project's own currency, compared
against `MissionRuntime::player_shot_source` where the original compares
against `[0x100AEA48]`.

**No branch on simulation state, and no draw.** Nothing threaded here is
tested by anything that decides what happens next: the one test is the tally's,
which reads the recorded attacker and writes only a counter. Nothing consults
`MissionRuntime::random`, so the shared cursor does not move, and nothing the
soak folds is touched — the tally itself *is* an `if`, in `light_death`, and
that `if` is the counter's own. Measured rather than assumed: the soak
reproduces `0x7ad0bacf2d499445` with the threading in place.

**What this project stores.** `light_death` writes it once per victim, at the
point the death is known to be new — after the `DESTRUCTION_B` guard and before
anything else — into `MissionRuntime::killed_by`, keyed by the victim's world
handle. That is the counterpart of `[obj+0x13C]`, and it is what the salvage
candidate rule reads: the victim, its relation and its class are all in hand at
that one place.

**What this project counts.** `MissionRuntime::confirmed_kills`, bumped
**after** the existing `announce_kill` call so nothing about the message path
moves, on two conditions and no more:

- the recorded attacker is the player's own shot source
  (`MissionRuntime::player_shot_source`) — the original's `0x1003614E`; and
- the victim's allegiance is `Opposing` — relation `1`, the same test
  `announce_kill` applies.

That is the original's gated block narrowed to the one count this project has a
consumer for. Precisely, it is the **sum** of the gated block's two relation-`1`
tallies — `0x101FD6E7` for a victim of class `1` and `0x101FD724` for every
other class — so an enemy vehicle the player kills counts here, where in the
original it counts separately, scores nothing and is not a salvage candidate.
The split by class, the six counters behind `[obj+0x14] & 0x1400`, the score
`[0x100AD338]` and the cues are not built, and the dead table is not
reproduced. A consumer that needs the original's narrower candidate rule takes
it from `MissionRuntime::killed_by` and the victim's class, not from this
number.

**What this project cannot answer.** `MissionRuntime::killer_of` has three
states, not the two its first draft named: `Some(Some(attacker))`,
`Some(None)` for a death with no attacker to name, and `None` — which is
*either* "not recorded dead" *or* "dead with no world handle to key the record
by". `light_death` writes the record only after the victim's handle and its
world flags both resolve, so a Mech destroyed while it holds no handle is dead,
unrecorded, and indistinguishable from a live one. For salvage the consequence
is one-way and safe — such a Mech is never a candidate — and it is retired by
the same change that retires the heat band's `None`: the `[obj+0x13C]` store
living on `MechState`, where the death and the record cannot come apart.

**What holds the chain together, and how it is held.** The gate can only be
trusted to report *nothing* once it has been shown to report *something*
through the real path, so
`a_kill_driven_through_the_impact_path_is_credited_to_the_shots_own_source`
fires a player shot at a hostile, kills it through the impact loop, and asks
for one credited kill and a record naming the firer — then does the same shot
from a third party's handle and asks for none. Measured on 2026-09-13: with the
impact loop's `Some(impact.source)` replaced by `None`, `mercs-sim` reported
925 passed and 1 failed, and the one was this test. The tests that call
`settle_destroyed_sections` with a hand-supplied attacker cannot see that cut at
all.
`a_cockpit_critical_is_attributed_to_the_attacker_that_caused_it` covers the
other end, the death that settles from inside `critical_hit`.

**Retired on 2026-09-13: the critical handler's two.** The cockpit and
life-support critical (`0x10037664`, `0x10037504`) and `ammunition_explosion`'s
death and section destruction used to pass `None` because `critical_hit` did
not carry an attacker. It carries one now, so a cockpit critical that kills is
credited to the shot that caused it even when no impact follows it into the
settle, and a section a cook-off takes is attributed to the shot that set the
bin off. The one caller that still supplies `None` is the heat override's
episode, for the reason the first entry below gives.

**Where the attacker is still `None`, and what would retire each.** Every
remaining death site that is not a shot passes `None`, labelled at the site:

- `heat_destruction`, and the override's structure route and its cook-off
  episode beside it — the one caller of `critical_hit` that has no attacker to
  pass. **Read again 2026-10-20 (wave 5's D8), correcting this entry:** the
  severe band credits **the Mech itself**, not an attacker it was handed. The
  band `0x10035A9B` takes the Mech alone and passes its own index,
  `[obj+4]`, both to the death (`0x10035CCB`-`0x10035CCF`) and to the
  override's tail `0x10035915` (`0x10035C9D`-`0x10035CA1`), which hands it
  on (`0x10035A8E`); the 8-bit build the same (`0x10027451` into
  `0x10027650` at `0x100274C2`; `0x1002749D` into its tail `0x100271F0`).
  So a heat death is the Mech's own kill in both builds, which no consumer
  this project builds tells from nobody's (the tally's gate wants the local
  player and an enemy; a Mech's own death is neither, or for the player his
  own side's), and this project's `None` stands.
- **A collision with another actor** (built 2026-10-02): the actor entry
  `0x100350FB` passes the other actor (`obj[0]+4`), through
  `deliver_collision`.
- **A collision with the world**, a wall, a building or the terrain's faces
  (corrected 2026-10-20, wave 5's D8, both presets; the owner's Q5 of stage
  8, "yes, for consistency with falls"): the world entry `0x100353AF` calls
  the resolver with no other actor (`push 0` at `0x100354C1`; 8-bit
  `0x10026F1E`) and the resolver takes `-2`, nobody (`0x100351B7`; 8-bit
  `0x10026CB4`); this project credits the last unit whose damage reached
  the Mech, else nobody, as a landing is credited
  (`mercs_sim::kill_credit::CollisionCredit::LastDamager`).
  `MERCS_COLLISION_CREDIT=nobody` restores the original's.
- **A landing** (corrected 2026-10-20, wave 5's D7, both presets): both
  builds pass the local player for every Mech's landing (16-bit
  `0x100396F0`, 8-bit `0x10029C47`); this project passes the last unit
  whose damage reached the Mech, `MechState::last_damaged_by`, written by
  `deliver` for every blow it applies with an attacker other than the Mech
  itself, and nobody when there was none (the owner's Q5 of stage 7).
  `MERCS_LANDING_CREDIT=player` restores the original's.

- **A wreck's blast and its pops** (recovered 2026-10-20, wave 5's D8, both
  presets): see below.
- `step_self_destruct`. Manoeuvre 6, `0x10037FD6(mech, 0)`: the Mech kills
  itself. **Read again 2026-10-20 (D8):** the original passes its own index,
  `[obj+4]` (`0x1003806C`), not nothing; the eject, `0x10037FD6(mech, 1)`,
  the same (8-bit `0x10028BCE` and `0x10028BA3`). As for heat, no consumer
  this project builds tells it from `None`, which stands. **Nothing retires
  this one**.
- `settle_every_mech`, the catch-all sweep for a section a path left at
  zero without settling it; a collision and a hard landing now settle their
  own with their attackers. Nothing that keeps the sweep's purpose retires
  it.
- ~~The splash sweep.~~ **Retired 2026-09-25: the original credits the
  effect's owner, and so does this project.** The effect update calls the
  sweep `0x10012B59` with the instance's `+0x28` as its first argument
  (`0x10012995`), and the sweep passes that argument to the dispatcher
  `0x10037B59` as the attacker (`0x10012C56`, and at each of the eight
  calls). The one other caller, the scripted nuke's pulse at `0x1001355C`,
  passes `-2`: nobody. So:
  - a weapon's impact effect, owned by the firer, credits the firer;
  - an ammunition explosion credits whoever's blow set the bin off
    (**recovered 2026-10-21, wave 5's G12, both presets**; the owner's Q7
    of stage 9: "Yes."; found by D8): both builds spawn its effect 7 with
    the critical handler's first argument, the attacker, as the owner,
    16-bit `0x10036FD4` (`push [ebp+8]` into `0x10011E0B`), 8-bit
    `0x1002818F` (`[esp+0x40]` six pushes over the body's frame, the first
    argument, into `0x1000C680`), so a neighbour the cook-off kills is the
    shooter's kill. Until G12 this project owned it by the victim, which is
    never the player. A heat override's cook-off passes the Mech's own
    index in both builds (`0x10035A4B`), and this project's override band
    carries no attacker, so its blast keeps the Mech's own handle
    (`mercs_sim::kill_credit::AmmunitionCredit`; `MERCS_AMMUNITION_CREDIT=victim`
    is the rule before);
  - a nuke credits no one.

  The owner found a Warhawk and a Thor he had finished with PPC splash
  missing from his salvage. `a_splash_kill_is_credited_to_the_splashs_owner`
  holds the rule.

**A wreck's blast and its pops carry its killer** (recovered 2026-10-20,
wave 5's D8, both presets; the owner's Q4 of stage 8, "yes, both
presets"). Read in both builds. The burn (16-bit `0x1003292E`, 8-bit
`0x100247B0`), which the destroyed arm of the per-Mech update calls on
every update (16-bit `0x1003B69C`, `0x1003B6D3`; 8-bit `0x1002AF8F`,
`0x1002AFBE`) and the class 3 arm of a dead emplacement too (16-bit
`0x10058DF1`), spawns the death blast (effect 13) and every pop (effect 3,
or the burst of four `0x10B`) with `[obj+0x13C]` as the owner (16-bit
`0x10032980`, `0x10032A01`, `0x10032A34` into `0x10011E0B`; 8-bit
`0x100247CE`, `0x1002482B`, `0x10024847` into `0x1000C680`); the spawner
writes it to the pool entry's `+0x28` (16-bit `0x100122FE`; 8-bit
`0x1000C92C`, the pool at `0x1017AA20`), and the effect update hands that
to the sweep (16-bit `0x10012995`; 8-bit `0x1000CF35`, as `[esi+0x20]` with
`esi` the entry plus 8), which hands it to the dispatcher as the attacker
(16-bit `0x10012C56`; 8-bit `0x1000D194`). **`[obj+0x13C]` is the killer**:
the death handler writes its first argument there once, behind the
lifecycle guard (16-bit `0x10035FA5`; 8-bit `0x100276C0`, after `test dl,
6` at `0x10027688`), and the only other writer is the network replication
handler (16-bit `0x100214A8` in `0x10021376`; 8-bit `0x1001766A` in
`0x10015C20`), which a single-player game never reaches; nothing in the
simulation reads it but the burn (and the replication). The dispatcher,
the section destruction and the critical handler only hand their attacker
on (16-bit `0x10037E69`, `0x10037EDF`, `0x10037F0E`; every read of the
argument in `0x100365D3` and `0x10036AA9` is a push), so no rule of the
fight reads the owner. **So a Mech a wreck's blast kills is the wreck's
killer's kill, its own `[obj+0x13C]` names him, and its own blast carries
him on: a chain credits the first killer all the way.** A wreck killed by
nobody (a wall's `-2`, a heat death's own index) blasts for the same.

This project's `light_death` ignited the burn with the victim's own handle
as the owner, the handle `EffectPool::burn_at` and `hold_burn` also found
the burn by, so such a kill was credited to the wreck, nobody's tally. Now
`effects::Wreck` keeps the two apart: `of`, the wreck's own handle, which
the burn rides by, and `owner`, the killer, which the blast and every pop
carry (`kill_credit::BlastCredit::Killer`). `MERCS_BLAST_CREDIT=wreck` is
the control. A stand-in target with no chassis blasts for the shot that
killed it. The credit feeds what a landing's does (*What the credit
feeds*, above); no `RULE` byte.
See [ADR 0069](../decisions/0069-a-wreck-s-blast-to-its-killer-a-wall-s-kill-to-the-last-to-damage-it.md)
(a placeholder) for the corpus census.

## What still runs for a destroyed Mech

Read to the instruction on 2026-09-05, for the report that dead Mechs
lived on as phantoms — invisible, firing and moving. The death above leaves
the object with `+0x14 & 6` set and `+0xDD4` at `4`, and **those two
marks are what the per-actor updates read**. *Corrected 2026-09-18*: this
said `5` for the local player outside a network game. `0x100363FB` writes
`4` for every victim except a local player **already** at `5`, and `5` is
the ejection, so a player who dies without ejecting is at `4` too
(`MissionRuntime::player_lifecycle` has it so):

- **The AI is reset at the death**, `0x10008330` from `0x10036427`. In
  order: `0x1000A44F` zeroes the two fire controls (`[obj+0x4C]+0x25`,
  `+0x27`) and runs the state's exit arm through the table at
  `0x1000A5CD` (indexed by state minus 2) — leaving `attack` calls the
  manoeuvre teardown `0x10063171` and zeroes the drive controls
  (`[obj+0x4C]+0x00`, `+0x04`, `+0x0C`); the other five arms are read in
  [ai-targeting-and-navigation.md](ai-targeting-and-navigation.md), *The exit
  arm*;
  then the working and persistent targets (`+0x178`, `+0x17A`) and
  `+0x17E` are zeroed, the state `+0x176` is set to **12** for an AI actor
  (`[obj+0x10] == 2`) and `0` otherwise, the three rule layers take the
  `-1` null profile (`0x1000BD9F(obj, i, -1, 0)`), the merged list head
  `[+0x144][0]`, `+0x16C`, `+0x170` and `+0x18E` are zeroed, the
  record-kind cache is reset (`0x1000CA28`) and the merged transition list
  rebuilt (`0x100086F6`). The dispatcher `0x10008407` guards its whole
  body on `state != 12` (`0x10008451`), and the record change `0x1000BA52`
  skips an actor carrying either lifecycle bit — so **nothing thinks for a
  dead actor again**: no transition pass, no work assignment, no steering,
  no fire decision. The last thing the death does is `0x1001E9DF(slot, 1)`
  and `0x1005C7D2([obj+0x140])` with `[obj+0x140] = -1`: the first walks the
  `0x48`-stride table at `0x10250FA0` for entries naming the slot; the
  second frees a `0x38`-stride record at `0x100D7B60` that a projectile
  also holds two of (`0x10011DA4`, at its death) — neither is attributed.
- **The control update `0x1003A449`** still runs, and gates itself: the
  weapon update `0x1006BC57` only in state `2` (`0x1003A4D1`); the whole
  pilot command block `0x1003A58B`–`0x1003AA92` — the throttle, reverse,
  turn, torso, jump and fire writes — only in state `2` (`0x1003A57E`);
  the AI dispatcher for every actor (`0x1003A560`), which returns at once
  for state 12; the footstep helper `0x10028ABB` unconditionally
  (`0x1003AA98`); the drive block at `0x1003AF9B` on `+0x14 & 1`, which
  the death does not set. So a wreck's ramp **targets hold** where the
  death found them, and nothing reads the input again. The lifecycle
  dispatch's arm for `4` (`0x1003B677`) is the burn: clear `+0x14 &
  0x2000`, light effect 13 once and arm `+0xDBC = now + 0x712`
  (`0x1003B69C`–`0x1003B6B3`), run the burn each update until the
  deadline, and then **set `+0xE40 |= 0x200`** (`0x1003B6E7`) — the bit
  the control update tests first (`0x1003A492`) and skips its whole body
  on. After the ten seconds, nothing in the control update runs for the
  wreck, the footstep helper included.

  **The arms for `5` and `6` are empty, and what follows them is the
  dispatch's tail** — corrected twice. This document first said arm `5` did
  nothing; 2026-09-06 said instead that arms `5` and `6` *are* the torso
  servo loop, because the table at `0x1003B7BD` points both of them at
  `0x1003B6F4`. **Both readings mistook a fall-through for a case.** Every
  one of the eight arms ends in `jmp 0x1003B6F4` — `0x1003B443`,
  `0x1003B553`, `0x1003B59E`, `0x1003B619`, `0x1003B675` and `0x1003B6DB`
  — so `0x1003B6F4` is the **common tail** of the whole dispatch, and arms
  `5` and `6` reach it by having no body at all.

  The tail is **the torso servo loop**, and it runs whatever the state:
  for the local player (`obj->[4] == [0x100AEA48]`, `0x1003B6FC`), while
  the torso-pan ramp's current is more than `2.0` from its target
  (`0x1003B70B`–`0x1003B738`, `0x10087F64`), and with `[0x100A6E48]`
  nonzero (`0x1003B73A`), it plays resource **`0x155` = 341, `TORSLOOP`**
  placed at the Mech relative to the camera (`0x100071C8`), with the view
  flag as the options word so the same flag that permits it halves it. So
  the pilot hears the torso motor whenever the torso is winding and silence
  when it has arrived, and a wreck is silent because its ramp has stopped
  rather than because its state was tested.

  **It is asked for every tick**, and that is not a defect: `TORSLOOP`'s
  descriptor is `(341, request 0, limit 1)`, so the concurrency gate refuses
  every request after the first while one is playing, and a request priority
  of `0` — one of only two zeroes in the 140-entry table — makes it the
  first thing stolen when the pool fills. Built 2026-09-07 as
  `MissionRuntime::step_torso_servo`.
- **The physical update `0x1003880D` returns at once** for mode `4` with
  the object supported (`0x1003884D`–`0x1003885F`: `+0xDD4 == 4` and
  `[obj+0x78] != 0`), and for any actor with `+0xE40 & 0x100`. No ramp
  advances, no drive, no integration, no fall, and no collision sweep of
  its own — the solver `0x10034470` is called only from inside it
  (`0x10039004`, `0x100390B0`). A dead Mech in the air keeps integrating
  until it lands, then freezes where it stands. Mode `5`, an ejected
  player's, does **not** take the exit: that wreck keeps its physical
  update, and with its ramp targets held it coasts at whatever throttle it
  died holding. Built for the player 2026-09-18: a player's wreck stops
  once supported unless the player ejected.

  **A flyer killed in the air is the case this freezes for good**: it rests
  on its support `MGEO` field 0 up and is supported on every tick (the
  support test at `0x10039594`; 8-bit `0x10029B62`), class 2 holds an
  absolute height and class 8 its throttle controller with no lifecycle test,
  so unless its centre torso's throw took the whole body it dies supported
  and hangs where it died, burning, in both builds. **This project corrects
  it in both presets** (wave 5's V10, the owner's Q14 of stage 5, `RULE`
  version 32 placeholder; `mercs_sim::flyer_wrecks`, ADR 0057): the wreck is
  let go once, rests by its wreck model's lowest vertex
  (`ChassisSpec::wreck_floor`, the second detail level), the class rules no
  longer hold it, and the original's own rules for a wreck still in the air
  take it from there: it falls by the map's gravity and comes apart where it
  lands or on whatever it meets. Its burn follows it down, as both builds'
  burn reads the object's position on each update (16-bit `0x1003B6D3` into
  `0x1003292E`, 8-bit `0x1002AFBE` into `0x100247B0`, each reading
  `+0x50..+0x58`). `MERCS_FLYER_WRECKS=hover` is both builds' rule, and every
  recording made before version 32 replays under it. Since `RULE` version 36
  (V11, ADR 0058) **every** wreck's burn follows it, as both builds' does, and
  a falling flyer's is held open until it lands or comes apart, then burns its
  own `0x712` ticks (the owner's Q2 of stage 6, a correction);
  `MERCS_WRECK_BURN=at-death` is V10's rule.
- **The wreck does not block**: corrected 2026-09-18. Both arms of the
  actor sweep test the candidate for lifecycle `4` and, for a wreck, call
  the scatter `0x1003551A` and answer nothing — the wreck comes apart and
  the mover goes through it. A wreck still in the air comes apart on what
  it meets or on a hard landing. See [actor collision](actor-collision.md),
  *A wreck in the sweep*.
- **Nobody targets it**: the death clears the locked target at
  `[0x100B1954]` when it names the victim (`0x10035F5F`), and the contact
  validator rejects an object carrying either lifecycle bit (`-9`; see
  [sensor contacts](sensor-contacts-and-target-lock.md)). The nine other
  readers of `+0x14 & 6` in the module (`0x10009377`, `0x1000A0A6`,
  `0x1002A74C`, `0x1002A7A3`, `0x10040A9E`, `0x10040D36`, `0x1004F614`,
  `0x100671CC`, `0x10068FD5`) all skip or refuse the object.

**Not read:** whether the animation task keeps ticking a wreck's frozen
gait through the ten-second burn — the gait selector inside the footstep
helper reads the throttle ramp's current (`[obj+0x20]+0x4C`), which the
skipped physical update leaves where it was — and what the other five AI
exit arms tear down.

**What the runtime builds.** `MechState::step_over_support` runs neither
the command block nor the weapon update for a Mech whose `destroyed` mark
is set, so the ramp targets hold and nothing fires, for the player and
the AI alike; `MissionRuntime::light_death` runs
`MissionRuntime::reset_ai_on_death` on an AI victim — state 12, targets,
order flags, pending event and rule layers cleared, the manoeuvre torn
down with its siege sector given back — and clears the player's attack
target when it names the victim; `MissionRuntime::step_ai_actor` runs no
think and no shots for a destroyed actor and integrates it only while it
is unsupported; `MissionRuntime::player_aimed_at` passes over a wreck; the
client advances no walk cycle for one, so no footstep comes from a wreck.
The player's wreck keeps integrating, as mode `5` does. The `+0xE40`
bits, the per-slot table walk and the `+0x140` record are not built.

## What the player sees of a blow

Read 2026-10-02 in both builds. **Beyond the HUD's panes, the original
answers a blow on the player three ways: the view's jolt, a palette dip and
two sounds.** There are no sparks, no smoke and no cockpit lamps changing
in either build, no force feedback, and no damage-state alarm (the 64
non-positional cue sites enumerated); the HUD's own reactions are
[hud.md](hud.md)'s (the sensor flicker, a blanked pane's static).

**The jolt** is a projectile's, a landing's or a collision's, the same
size whatever the damage: [external-camera.md](external-camera.md), *Mode
0: the hit jolt*.

**The palette dip: the only answer that grows with the punishment.** A
flag (16-bit `[0x100A66CC]`, 8-bit `[0x10083734]`) has exactly two setters
in each build:

- **the dispatcher's breach block** (`0x10037E41`, 8-bit `0x10028A1E`),
  reached when the facing's armour is at or below zero after the blow, and
  on every later blow once it is gone: the target the local player, the
  location **1 or 3 (the head or the centre torso**, a rear hit included),
  the lifecycle not 4, and the blow's damage over 2.0 (`[0x10087F28]`;
  8-bit `0x20000`);
- **the ammunition explosion** in the critical handler (`0x10036F29`,
  8-bit `0x100280E7`), for the local player, with no lifecycle test.

The player pass reads it once a pass, before the view gate (`0x10017C5C`
from `0x1001798D`; 8-bit `0x10010D70` from `0x10010B8E`): set, it steps a
counter (`[0x100A66DC]`, 8-bit `[0x10083744]`), hands three times the
counter to the dip and clears the flag. Several blows in one pass count
once, and the counter steps even when the fade is refused. **Nothing ever
resets the counter**; it opens at zero, and the DLL is loaded fresh for
every mission (project notes, *The host*), so the count is per mission. The dip (`0x10032872`, 8-bit
`0x10024700`, the same code):

```text
share = min(a / 15, 1)          // a = 3 × the counter
fade(slot, 362 × share, mode 1) // 16.16 in both builds
```

So the first dip is 72 ticks, then 145, 217, 290, and 362 (two seconds)
from the fifth on: **it lengthens with the count of such blows, not with
their damage**. Mode 1 halves the duration, fades to the slot and back
over the same count, and is refused while any fade runs, the day clock's
included ([palette.md](../formats/palette.md#the-request)). **The builds
differ in its colour**: the 16-bit fades to slot 16, PAL 99 `BLACK`; the
8-bit to slot 17, PAL 100 `ZAPPED`, red (63, 0, 0) in entries 0–239 with
the grey ramp in 240–255 kept. Slots 16 and 17 name those two palettes in
all 27 `PALG` chunks; a scene with none (40 of 108) gets no dip (inferred
from the loader zeroing the slots). The death's own fade
([mission-end.md](mission-end.md), `0x1003285C`) is the same dip at full
length, to slot 16 (8-bit `0x100246E0`, slot 17), and the 8-bit build's
last palette on leaving the mission is red when the player was destroyed
(`0x10024750`; the 16-bit `0x100328BE` compiles both branches to 16, the
red replaced by black, inferred).

**Missiles and PPCs mostly hide it** (inferred from the order): effects 3,
4 and 6, their impacts, carry the camera gate and a flash offset
(project notes), an invisible fade on shipped data
that is still a running fade, started at the impact, so the dip that
follows in the pass is refused. A laser's, a ballistic's and a machine
gun's dips show. The ammunition explosion's effect 7 has no gate, so its
dip shows. (The 8-bit build carries one more red fade, `0x10039E10`, 181
ticks when its helper returns over 60; nothing calls it, by all three
searches.)

**The sounds**, not placed and the player's only: `MECRDWA1` (SNDS 257,
`0x101`) at the **first breach of each section** (`0x10037DB6`, 8-bit
`0x100289D2`; once a section by `+0x26 & 0x4000`, in lifecycle 2), and
`MECCHIN1` (`0xE1`) at each of the critical handler's fourteen sites (in
lifecycle 2). Neither scales with the damage; the impacts' own sounds are
the effect records'.

The two arithmetic helpers, read to the instruction: `0x1002A160` divides
in 16.16 and truncates, `0x100076A0` multiplies and rounds on the last bit
it shifts out, so the second dip is 145 and not 144. The dispatcher's
breach block sets the section's `0x4000` bit on every breach, for any
Mech, and sounds `MECRDWA1` (volume 100, centred) only when it was clear,
for the player, in lifecycle 2. `MECCHIN1` follows a weapon critical's
class line whether or not the class names a component (`0x10036C6E`).

**What this project builds** (2026-10-02, all three). The jolt
([external-camera.md](external-camera.md)). **The dip**:
`MissionRuntime::player_breach` asks for it from `deliver`, the
ammunition explosion asks for it, and the player pass takes it at its
head, before the view gate (`palette_dips`, `palette_dip_ticks`,
`classic_palette_dip_ticks`); the client fades to `PALETTE_DIP_SLOT`, 16,
**black, the 16-bit build's (the owner's choice)**, in mode 1, after the
frame's pool flashes so an impact's own flash refuses it
(`Client::frame_palette`). The count is per mission, as the original's
is, and the pass runs a tick at a time here, so blows on two
ticks of one of the original's frames count twice. **The sounds**:
`BREACH_SOUND` by `player_breach`'s bit a section, `CRITICAL_SOUND` with
every critical announced for the player and with the ammunition
explosion, both in lifecycle 2.

**A hard landing passes the dispatcher** (read 2026-10-02 in both builds:
`0x100396A3`–`0x10039718`, 8-bit `0x10029C16`–`0x10029C66`). Below
`[0x10087F84]` (−16.15 a tick), with `mw2dif.cfg`'s byte `+3` set (it ships
as 1, and it gates the collision damage too), the amount
`(v + 16.15) / −32.31 · 50` goes to location 8 and then to 7, the whole
amount each. From there it is a shot's: the breach, `MECRDWA1` at the
player's first, the criticals, the section's destruction. It never dips the
palette, which only locations 1 and 3 ask for. The attacker passed is always
the local player's index (`0x100396F0`), whoever landed. Collision damage
passes it too (`0x1003519E`, `0x100353AF`). Built 2026-10-02 as
`MissionRuntime::step_landing_damage`, **with the player as the attacker
for every Mech's landing**, the original's rule, which the owner chose: an
enemy whose own landing destroys it is the player's kill. The legs it
empties are settled there with that attacker. Until then the Mech wrote
its own legs and sounded no breach. Collision damage passes the dispatcher
here too ([collision-damage.md](collision-damage.md)).

**Corrected 2026-10-20, both presets (wave 5's D7; the owner's Q5 of stage
7, "The last to damage it, else no one seems fair to me.")**: a landing is
credited to **the last unit whose damage reached the Mech**, else to
nobody (`mercs_sim::kill_credit`, `MechState::last_damaged_by`). Read again
in both builds first: the 8-bit build's landing pushes `[0x1008B9D0]`, its
local player's index, at `0x10029C47` and `0x10029C59` as the 16-bit
build's pushes `[0x100AEA48]` at `0x100396F0` and `0x1003970C`, and
neither build keeps a last attacker (the dispatcher hands its attacker on
to the section's destruction and the critical handler and stores it
nowhere), so the rule is this project's. G8 found it on spa2: the three
Merc Mechs carried up by their cages fell to their deaths, out of sight,
and were the owner's kills. `MERCS_LANDING_CREDIT=player` keeps the
original's rule, the control.

### The damage master flag

Read 2026-10-02 in both builds (the 8-bit build's in brackets; the flag is
`[0x100AD36C]` [`[0x1008A2DC]`]). Five references in all, by the three
searches:

- **Two readers**: the dispatcher `0x10037B59` refuses every blow while it
  is clear (`0x10037BE9` [`0x100288C5`]), and the override's cook-off
  `0x10035915` returns at once (`0x1003591C` [`0x100271F0`]), its death tail
  with it.
- **One setter**, `0x1003B58B`/`0x1003B594` [`0x1002AED1`]: the `STARTING`
  arm `0x1003B558` of the control update `0x1003A449`, as a start-up's timer
  expires (`+0xDD4 = 2`, `+0x14 |= 0x2000`), **with no test of whose Mech
  it is**. That update is the control slot of classes 1, 2, 4, 5, 6 and 8;
  every actor spawns at lifecycle `0` (`0x10038271`) and starts up in six
  to eight seconds, so in practice the first Mech whose roll expires opens
  it, often an AI's. An emplacement's switch (`0x10058B17`) and class 7's
  (`0x1001D4CD`) never set it.
- **One clear**, `0x1005206B` [`0x1003C258`], inside `0x10051DA0`, which
  resets and respawns one actor and clears the flag only for the local
  player: the end sequencer's respawn arm (`0x100266B4`, behind
  `mw2dif.cfg`'s byte `+8`, which ships as 0) and the network handler. Not a
  mission reset, and nothing clears it at a death, a shutdown or an
  ejection. The flag starts at zero in uninitialised `.data`.

So until the first Mech is running **no actor takes a shot, a splash, a
collision or a landing, and nothing cooks off**; a projectile still jolts the
view (its caller's). **Not gated**: static objects (`0x10013010`, from shots,
splashes and collisions alike), heat and the shutdown, the twenty-second heat
death `0x10035CCF`, and the full-unit destruction a self-destruct, an
ejection or a replication calls directly. That explains the insertion landing
that did no damage ([mech-movement.md](mech-movement.md)).

Built 2026-10-02 as `MissionRuntime::damage_live`: closed at the start, opened
where the runtime steps the start-ups (a `STARTING` to `RUNNING` step of any
actor but an emplacement or a class-7 one), and read at the head of `deliver`
and `override_episode`. There is no respawn here, so nothing closes it.
`open_damage_gate` is for a harness that puts a blow on a Mech before any
start-up.

Levers:
`MERCS_ARMOUR_STRIPPED=1` (the player's armour gone at launch, so the
first blows breach), `MERCS_PALETTE_TRACE=1` (each dip, started or
refused).

## Reimplementation consequence

Classic mode should keep location decoding, `f32` subtraction, exact-zero
breaches, critical-roll ordering, assignment shifting, and destruction
cascades deterministic under an injectable legacy-compatible RNG stream.
Enhanced mode can replace survivability, CASE, critical chance, and cascade
rules behind configuration without changing the shared damage event model.
Presentation and mission statistics should consume emitted events rather than
being embedded in the arithmetic kernel.
