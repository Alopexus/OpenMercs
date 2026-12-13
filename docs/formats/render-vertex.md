# Render vertex record

Status: **36-byte layout confirmed three independent ways; colour arithmetic,
fan expansion, and the clipping contract confirmed; the depth reciprocal
constant is unresolved**

## Source identity

| Boundary | File | SHA-256 | Bytes |
| --- | --- | --- | ---: |
| Producer | `mercsw.dll` | `0E3D7CCCB004EB7DC9FF8F6E9935AE1A9A71DEE3A69E52DBFD1CF42543662376` | 732,672 |
| Consumer | `plugin/dx5draw.dll` | `2AD911C98A36B3A88CF072F62DB56DF6DAC3E7D40D3F0CDC4CA3E5A8C9500631` | 83,968 |
| Consumer | `plugin/zglide.dll` | `12748A4F0512F0AF47D017D101F6C2ABADFE7CC600C091D439227B270898CBEB` | 133,120 |
| Consumer | `plugin/zredline.dll` | `DBF9705A9A9B31C40EDD059DDE5B86A344301A61CD0F62C56391C14844BAF7A9` | 90,624 |

Evidence type: `static`. Addresses recovered for this subsystem belong to exactly
one of the four modules above and must never be combined across them; they remain
in ignored local evidence. This specification cites structural offsets,
constants, and counts only.

This record is **not** an archive format. It is the wire format of the engine's
own submission call, described in
the renderer plugin interface.
Nothing in the shipped archive is stored in this shape.

## Layout

The record is 36 bytes. The stride is confirmed three independent ways: the
caller constructs arrays with an explicit `0x24` stride, one plugin's
fixed-function transform path consumes it at that stride, and another plugin's
emitter walks it at that stride.

| Offset | Width | Type | Meaning |
| ---: | ---: | --- | --- |
| `+0x00` | 4 | `f32` | screen-space X in pixels |
| `+0x04` | 4 | `f32` | screen-space Y in pixels |
| `+0x08` | 4 | `f32` | depth |
| `+0x0C` | 4 | `f32` | reciprocal homogeneous W |
| `+0x10` | 4 | **`i32`** | light intensity, 0 through 255 |
| `+0x14` | 1 | `u8` | red |
| `+0x15` | 1 | `u8` | green |
| `+0x16` | 1 | `u8` | blue |
| `+0x17` | 1 | `u8` | alpha |
| `+0x18` | 4 | `u32` | specular/fog word; the high byte is the fog factor |
| `+0x1C` | 4 | `f32` | texture U, normalised |
| `+0x20` | 4 | `f32` | texture V, normalised |

**U and V are the archive's own per-vertex texel coordinates**, divided by the
bound image's dimensions at submission time. They come from the two trailing
halfwords of the `POLY` vertex record — `word_0c` and `word_0e` — carried through
the runtime unscaled and unbiased, and the chain is recovered instruction by
instruction in
[the POLY record](poly.md#the-trailing-halfwords-are-texel-coordinates). That
document previously held the opposite and the withdrawal is recorded there.

The normalisation has **two paths**, selected by the image's mode word:
`u / w` with `v` rebased to the polygon's minimum when the mode is nonzero, and
`u / (w - 1)`, `v / (h - 1)` when it is zero. The values routinely exceed one --
a face may tile its image hundreds of times -- so **the device wraps**, and a
consumer that clamps will smear roughly a third of the corpus. That the device
wraps is read out of all three plugins rather than inferred from the values; see
texture addressing.

## Coordinate space

Positions are **screen-space pixel coordinates in IEEE-754 single precision**.
They are not world space and they are not a fixed-point encoding.

This single fact fixes the division of labour across the whole renderer boundary.
The engine owns the camera, the transform, and the projection; the device owns
clipping, interpolation, and rasterisation. A modern backend that expects to
receive world-space geometry and a matrix is not reproducing this interface — it
is replacing it, and the projection arithmetic it would then own is engine
behaviour that would have to be recovered separately before it could be
reproduced faithfully.

The value at `+0x08` is a depth term rather than a third position component. The
clipper does not interpolate it linearly from the input: it recomputes it from
the reciprocal W at `+0x0C` for each generated vertex. The reciprocal constant
used in that recomputation is **not resolved**; see "Remaining unknowns".

## Colour composition

The intensity field at `+0x10` is an **integer**, confirmed at instruction level.
It is not a normalised float and not a fixed-point fraction. It modulates the
three colour channels and leaves alpha alone:

```text
r_out = (r * intensity) >> 8
g_out = (g * intensity) >> 8
b_out = (b * intensity) >> 8
a_out = a                        # unmodulated
```

The shift is a truncating integer shift, so full intensity is slightly under
unity:

```text
(255 * 255) >> 8 = 254
```

A vertex at maximum brightness therefore emits 254, not 255. This is a legacy
truncation, not an approximation to be tidied up. Classic mode must preserve the
shift exactly; an Enhanced mode may divide by 255 instead, but only behind an
explicit ruleset gate, because the difference is visible as a one-level ceiling
across every fully lit surface in the game.

### Byte-order trap

Vertex colour bytes and device colour-table entry bytes have **different byte
orders**. This is genuinely so, it is easy to conflate, and conflating it
produces a red/blue channel swap that looks like a plausible palette bug.

| Structure | Bytes in ascending memory order |
| --- | --- |
| vertex colour at `+0x14` | R, G, B, A |
| device colour-table entry | B, G, R, A |

The device colour table is specified in
[the render texture handle](render-texture-handle.md). Any shared helper that
packs or unpacks a colour must take the ordering as a parameter rather than
assuming one.

### Fog

The high byte of the word at `+0x18` is the fog factor. One plugin converts it to
a vertex alpha value as:

```text
alpha = 255 - fog
```

The remaining three bytes of that word carry the specular term and have no
recovered consumer on the traced path. Retain them rather than discarding them.

## Primitive assembly

The submission call has the shape:

```text
submit(mode, target, vertices, vertex_count, texture_handle)
```

An unclipped variant with the same parameters exists and has zero call sites in
the simulation.

Both the clipped and unclipped forms expand a run of `vertex_count` vertices into
a **convex triangle fan anchored at vertex 0**:

```text
triangle_count = vertex_count - 2
triangle i = (vertex 0, vertex i + 1, vertex i + 2)   for i in 0 .. triangle_count
```

Fewer than three vertices produces nothing at all for the polygon modes; it is
not an error and it is not a degenerate primitive.

Independent triangles and triangle strips were both considered and **rejected**:
two independently written emitters, in two different plugins, both fan from
vertex 0. The fan is a contract property, not a device convention.

The consequence for an importer is direct: source geometry that is not convex, or
whose vertex order does not fan correctly from its first vertex, will not
reproduce the original silhouette. Whatever produces these runs must guarantee
convexity, and a reimplementation should assert it rather than assume it.

## Mode selector

The mode argument spans `0x00` through `0x14` — 21 values — with the same meaning
in all three plugins.

| Mode range | Family |
| --- | --- |
| `0x00` – `0x0D` | textured and lit variants |
| `0x0E` – `0x11` | untextured, constant colour |
| `0x12` – `0x13` | lines |
| `0x14` | points |

The simulation was observed issuing only 7 of the 21:

```text
{ 0x02, 0x07, 0x08, 0x0F, 0x11, 0x12, 0x13 }
```

The other 14 are implemented by the devices but unexercised on the traced path.
They are not dead code by definition — the campaign shell contains its own copy
of the binder and has not been traced — but nothing in the simulation reaches
them. Record their full semantics as an open item rather than guessing from the
family ranges.

Mode `0x0F` is used for the full-screen overlay quad issued at the end of the
submission phase: four vertices, untextured, with a null texture handle.

### Namespace warning

Mode `0x0F` and render-state id 15 are **different things that share a value**.
One selects an untextured primitive family in the submission call; the other
selects the clip rectangle in the state channel, described in
[render state](../behavior/render-state.md). They live in separate namespaces and
a single shared constant for both would be a latent defect.

## Clipping

The clipped submission path performs a four-plane Sutherland–Hodgman polygon
clip against a rectangle supplied through the state channel as four
single-precision floats.

**It is the device's clip and it is not the only one**, which matters to anything
that touches texture coordinates. The engine clips in depth before it projects
and normalises; this one runs afterwards, on coordinates that have already been
divided. A reimplementation that owns both ends and does all its clipping in one
pass has to put the normalisation between the two groups of planes, or the
polygon-minimum rebasing of `0x10001081` path A will be taken over a corner list
the screen edges decided. See [POLY model geometry blocks](poly.md), *The
trailing halfwords are texel coordinates*.

The component order is **permuted**:

```text
rect[0] = x minimum
rect[1] = y maximum
rect[2] = x maximum
rect[3] = y minimum
```

The engine derives this rectangle from an integer viewport record whose members
are ordered `[x0, y0, x1, y1]`. The two orders are not the same arrangement, so a
memberwise copy from the viewport record into the float array is wrong. This is a
real trap: three of the four components look correct under a naive copy, and the
resulting error is a one-sided clip that only shows up when geometry crosses a
specific edge.

Texture coordinates are **pre-multiplied by the reciprocal W before clipping and
divided back afterwards**, which makes interpolation across the generated
vertices perspective-correct. A reimplementation that interpolates raw U and V
will produce visibly different texture warping on large near-field polygons.

One plugin adds a snap constant of `786432.0f` to X and Y immediately before
submitting to its device. This is a device-specific fixed-point rounding
technique belonging to that plugin, not part of the contract, and it must not be
reproduced in an engine-neutral vertex path.

## Rejected interpretations

| Interpretation | Why it was rejected |
| --- | --- |
| positions are world-space coordinates | the engine projects; the values submitted are pixels |
| positions are a fixed-point encoding | they are IEEE-754 single precision |
| the field at `+0x10` is a float | confirmed integer at instruction level |
| intensity modulates alpha as well as colour | alpha passes through unmodulated |
| vertex colour and colour-table entries share a byte order | they are R,G,B,A and B,G,R,A respectively |
| primitives are independent triangles | both emitters fan from vertex 0 |
| primitives are triangle strips | same evidence; the anchor vertex never advances |

## Remaining unknowns

- the reciprocal constant used when the clipper recomputes depth from the
  reciprocal W;
- the three low bytes of the specular/fog word, which have no traced consumer;
- the full semantics of the 14 modes the simulation never issues;
- whether any producer other than the simulation emits this record, in
  particular the campaign shell's independent copy of the binder.

## Deferred implementation

**Landed, 2026-09-08**, as `mercs_render::device::RenderVertex`: the
36-byte encode and decode preserving every field including the unnamed
specular bytes, the intensity modulation with its truncating shift and edge
tests at 0, 1, 254 and 255, fan expansion including the sub-three empty
result (`device::fan`), the clip-rectangle predicate with its permuted
component order (`device::ClipRect`), and the mode selector as a closed
enumeration (`device::Mode`). The record is the vocabulary of the seam
between this project's two renderers; what the devices consume is
`device::DeviceVertex`, the record with three intensities, and the
departures are listed in that module. The paragraphs below are the position
before it landed, kept as written.

The coordinator has deferred all renderer implementation. No code for this record
lands in the repository yet, because whether its codec belongs in a future
importer crate cannot be decided until the two concurrent asset investigations
return.

The deterministic, synthetically testable boundary this record would eventually
justify is: a fixed-size 36-byte encode and decode preserving every field
including the unnamed specular bytes; the intensity modulation with its exact
truncating shift, with edge tests at intensity 0, 1, 254, and 255; fan expansion
including the sub-three-vertex empty result; and the clip-rectangle predicate
with its permuted component order. All of it is pure arithmetic over plain data
and none of it needs a device.

Nothing that produces GPU or window state belongs in the repository, and nothing
described here belongs in `mercs-sim`.

## Related specifications

- Renderer plugin interface
- [Render texture handle and device colour table](render-texture-handle.md)
- [Render state channel](../behavior/render-state.md)
