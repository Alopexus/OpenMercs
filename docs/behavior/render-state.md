# Render state channel

Status: **channel shape and ids 0-4, 6, 9 and 15 confirmed; ids 5, 10 and 11
probable; five ids unenumerated. The simulation issues only one of them**

## Source identity

| Boundary | File | SHA-256 | Bytes |
| --- | --- | --- | ---: |
| Caller | `mercsw.dll` | `0E3D7CCCB004EB7DC9FF8F6E9935AE1A9A71DEE3A69E52DBFD1CF42543662376` | 732,672 |
| Device | `plugin/dx5draw.dll` | `2AD911C98A36B3A88CF072F62DB56DF6DAC3E7D40D3F0CDC4CA3E5A8C9500631` | 83,968 |
| Device | `plugin/zglide.dll` | `12748A4F0512F0AF47D017D101F6C2ABADFE7CC600C091D439227B270898CBEB` | 133,120 |
| Device | `plugin/zredline.dll` | `DBF9705A9A9B31C40EDD059DDE5B86A344301A61CD0F62C56391C14844BAF7A9` | 90,624 |

Evidence type: `static`. Addresses belong to exactly one of the four modules and
must never be combined across them; they remain in ignored local evidence. Only
structural offsets, constants, and counts are cited here.

## Channel shape

The renderer interface carries one state channel with the shape:

```text
set_state(state_id, value)
```

`state_id` is a small integer selecting a channel. `value` is interpreted
according to that id: for most ids it is a bit-flag word, and for at least one it
is a pointer to a small array. It is not a uniform scalar and cannot be modelled
as one.

## Recovered ids

| Id | Channel | Value encoding | Confidence |
| ---: | --- | --- | --- |
| 0 | shading mode | bit `0x00010000` set selects smooth shading; cleared selects flat | confirmed |
| 1 | fog enable | bit `0x00200000` | confirmed |
| 2 | texture address mode | bit `0x00080000` set selects clamp; cleared selects wrap | confirmed |
| 3 | texture filtering | bit `0x00020000` selects bilinear filtering | confirmed |
| 4 | blend mode | see the blend table below | confirmed |
| 5 | opaque scalar retained by the device | value word, meaning unrecovered | probable |
| 6 | colour-key / chroma enable | bit `0x00400000` | confirmed |
| 9 | clear or reset the device's drawing state | no value | confirmed |
| 10 | device-specific | value word, meaning unrecovered | probable |
| 11 | device-specific | value word, meaning unrecovered | probable |
| 15 | set the clip rectangle | pointer to `float[4]` | confirmed |

Ids 7, 8, 12, 13, and 14 were not observed on any traced path in any of the three
devices. They are unenumerated, which is not the same as unused: treat the id
space as open and reject unknown ids explicitly rather than falling through.

### Blend modes at id 4

| Value | Blend | What `dx5draw` issues |
| --- | --- | --- |
| `0x00040000` | alpha blend | `ALPHABLENDENABLE 1`, `SRCBLEND SRCALPHA`, `DESTBLEND INVSRCALPHA` |
| `0x00800000` | modulate with the destination colour | `ALPHABLENDENABLE 1`, `SRCBLEND DESTCOLOR`, `DESTBLEND ONE` |
| `0x01000000` | additive, with alpha | `ALPHABLENDENABLE 1`, `SRCBLEND SRCALPHA`, `DESTBLEND ONE` |
| `0` | opaque | `ALPHABLENDENABLE 0` |

The third column is the DirectDraw plugin's own state setter, read for the
sprite question in [the effect bindings](../formats/bwd-effect-bindings.md).
The other ids it issues the same way are shading (`SHADEMODE`, Gouraud or
flat), filtering (`TEXTUREMAG` and `TEXTUREMIN`, linear or nearest),
addressing (`TEXTUREADDRESS`, clamp or wrap), fog (`FOGENABLE`) and the colour
key (`COLORKEYENABLE`). Its per-mode setup for the two modes the model path
issues is then: **mode `0x02`** Gouraud, bilinear, wrap, opaque, and the
texture bound with the transparency flag off; **mode `0x08`** Gouraud,
bilinear, wrap, alpha blend, colour key enabled, and the texture bound with
the flag on. Whether a key colour is actually set on the surface depends on
the texture's format; see
[the texture handle](../formats/render-texture-handle.md), *Transparency*.

The four values are distinct bits rather than an enumeration, but the traced path
sets one at a time. Recording them as a small closed set of observed values is
the honest description; whether the device would accept a combination is not
established.

### The clip rectangle at id 15

The value is a pointer to four single-precision floats in a **permuted** order:

```text
rect[0] = x minimum
rect[1] = y maximum
rect[2] = x maximum
rect[3] = y minimum
```

The engine derives this array from an integer viewport record ordered
`[x0, y0, x1, y1]`, so a memberwise copy is wrong. The clipper's use of the
rectangle is specified in
[the render vertex record](../formats/render-vertex.md).

### Namespace warning

Render-state id 15 and submission mode `0x0F` are **different things that share a
value**. One selects the clip rectangle in this channel; the other selects an
untextured primitive family in the submission call. A single shared constant for
both would be a latent defect.

## Capability gating and silent drops

Inside one plugin, ids 0 through 4 and id 6 are gated on device capability. A
request for a state the device cannot honour is **silently dropped**: no error is
returned, no fallback is selected, and the caller learns nothing.

This matches the direction of adaptation across the whole renderer boundary,
described in
the renderer plugin interface:
the engine asks and the device quietly reduces, never the reverse. A backend that
reports unsupported state back to its caller is behaving better than the original
and is therefore making an Enhanced choice, not a Classic one.

## What the simulation actually issues

The simulation issues **only id 15**, the clip rectangle, and it issues it at each
camera or viewport change during the submission phase of a frame.

Id 2 is the sharpest illustration of why that matters. One device drives it from
its own per-mode setup and can select clamp; the other two cannot select clamp at
all. Reading id 2 as an engine-level switch would suggest the engine chooses its
addressing, and it does not — it chooses a mode, and every mode the model path
issues resolves to wrap on all three devices. The recovered mapping is in
the renderer plugin interface,
and a reimplementation that samples model geometry needs only its conclusion:
wrap, never clamp.

Every other channel in the table is driven **internally by the plugins**, as part
of their own per-mode setup when a primitive is submitted. The mode selector in
the submission call is thus the engine's real control over shading, filtering,
blending, and fog; the state channel is, from the engine's point of view, a
viewport channel and nothing else.

The consequence for a reimplementation is worth stating plainly. Reading the
recovered id table as an engine-level state machine would invert the design: the
engine has no such state machine. It has a per-primitive mode and a viewport.
Whatever renders these primitives owns the mapping from mode to blending and
filtering, and that mapping is device behaviour that the three plugins implement
independently and do not agree on in detail.

## Rejected interpretations

| Interpretation | Why it was rejected |
| --- | --- |
| the state channel is the engine's render-state machine | the engine issues one id; the rest are device-internal |
| the id space is dense and fully enumerated | five ids in the observed range have no recovered meaning |
| an unsupported state request produces an error or a fallback | capability-gated requests are dropped in silence |
| the clip rectangle mirrors the engine's viewport record layout | its component order is permuted relative to that record |

## Remaining unknowns

- the meaning of the opaque scalar at id 5;
- the meaning of ids 10 and 11, both device-specific;
- the five unenumerated ids;
- whether the campaign shell's independent copy of the binder issues state ids
  the simulation does not.

## Reimplementation consequence

Classic mode must preserve two properties that a conventional design would drop.
First, per-primitive mode selection is authoritative and the state channel is
not: state must not be hoisted into a persistent engine-side render state.
Second, unsupported state is dropped silently, so a Classic backend must not
substitute a fallback that the original device would not have produced.

## Deferred implementation

**Landed, 2026-09-08**, as `mercs_render::device::StateId`, a closed
enumeration of the recovered ids with the unenumerated ones retained, and
`device::ClipRect`, the id-15 rectangle in its permuted order built from a
pixel rectangle so the permutation cannot be re-made at a call site. The
paragraphs below are the position before it landed, kept as written.

The coordinator has deferred all renderer implementation. No code lands yet,
because this is an output ABI and where its enumerations belong depends on
whether an importer crate is created once the two concurrent asset investigations
return.

The deterministic boundary this document would eventually justify is small: a
closed enumeration of the recovered ids and their value encodings, retaining
unknown ids and unknown value words rather than discarding them, plus the
clip-rectangle predicate with its permuted component order. Both are pure data
and need no device.

Anything that produces GPU or window state stays out of the repository, and
nothing described here belongs in `mercs-sim`.

## Related specifications

- Renderer plugin interface
- [Render vertex record](../formats/render-vertex.md)
- [Render texture handle and device colour table](../formats/render-texture-handle.md)
