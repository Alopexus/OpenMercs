# ADR 0150: What is behind a helicopter's rotor disc stays seen: the disc writes the depth of its blades alone

- Status: **Built**, 2026-11-05, by the fleet's `rotor-see` lane (round
  six). Both presets. Drawing only: no `RULE` version, nothing the
  simulation reads, no wire change.
- Related: [ADR 0058](0058-splash-from-the-origin-a-wreck-s-fire-and-the-rotor.md)
  section 4 (the rotor drawn, V11),
  [ADR 0064](0064-the-rotor-spins-down-and-the-world-s-class-2-faces.md)
  (the spin-down, the world's class 2 faces), `crates/mercs-client/src/rotor.rs`.

## Context

The owner, round five's flight: "Helicopter blades currently cull anything
rendered behind them. We need them not to do that as they are
semi-transparent." "Effects (smoke, fire, weapon trails, etc) should also be
visible behind them. Enhanced and Classic too."

### The cause, from the code

A rotor disc's faces are textured with a mode-nonzero image, so
`carries_alpha` puts them in the world view's sorted translucent tail
(`compose_world_view`), drawn after the solid world, the backdrop, the
debris pieces and the remade Mechs. The stage submits them as any lit face,
`DepthPolicy::FACE`: tested **and written**. On the hardware device that is
the keyed pipeline (`PipelineKey::face(Kind::TexturedKeyed, 0)`: alpha
blending, depth write on, less-or-equal), whose shader discards only a texel
whose alpha is exactly 0; the software span is the same. So every texel not
wholly clear wrote the depth: under Enhanced the whole faint disc (the spun
image's `DISC_ALPHA`, 44 of 255, over the whole disc), under Classic every
texel the bilinear filter blurs about the flipbook's drawn texels. Whatever
is drawn after the tail behind the disc (the shadows, the water, the plumes,
the sprites, the particles and their trails, the glows) then failed the
depth test across the whole disc: the "cull".

### What the 8-bit build does (Classic's model)

The research (a background read of the 8-bit build, kept in the lane's
scratch `re8\`): **no depth buffer**. Its software rasteriser sorts each
root list's faces far to near (sort `0x1003F6B0`, comparator `0x1003F490`,
draw loop `0x1003F974`); a class 2 face is drawn keyed, the key texel
`0xFF` skipping the write (`0x1005A7A8`), with no blend; class 2 and 3
faces are exempt from the coverage cull (`0x1003F9A7`); the sprites (class
3), the lines (`0xA`) and the effects (class 8) are in the same sorted
list. So what is behind the disc shows through its clear texels, its drawn
texels cover it, and what is nearer draws over the whole disc. (A shading
pass re-shades the span's keyed pixels too, `0x1005AC6B`; inferred, a tint.)
The 16-bit build draws no class 2 face (ADR 0058).

## Decision

**A rotor disc's faces are drawn and tested wherever a texel is not wholly
clear, and write the depth only where the texel is at least
`ROTOR_BLADE_FLOOR` (200 of 255) opaque**, both presets. The blades and the
hub hide what is drawn after them behind them, the clear and faint parts
hide nothing, and what is nearer draws over the whole disc: the 8-bit
build's picture against a depth buffer.

**The floor, from the images.** Enhanced's spun image in flight carries 217
along each blade's chord (its cap, 0.85, over the disc), 235 at the hub, at
most 192 at the head of each blade's blur (0.7 over the disc) and 44 over
the disc; a stopped rotor's blades are whole (255). 200 parts the chord and
the hub from the blur (`the_blades_floor_parts_the_blades_from_the_blur`).
**Classic's floor is the same 200, from its frames.** The nine `A9HELE`
frames bound on `bet1scn1` (images 362 to 370, 64 by 64) hold every texel
either clear (2,601 to 3,234 of 4,096) or between 230 and 254 (862 to
1,494), and none between 1 and 229 (the self-test's trace, `c-tr`). The
8-bit build's key draws every texel that is not `0xFF` whole and covers
what is behind it; here such a texel is a 230-254 texel, so a floor
anywhere from 1 to 230 writes the depth of every drawn texel at the
frame's own size, and the clear ones write none. 200 is chosen over a
key-only rule (1) because the bilinear filter softens a rim about each
drawn texel, and 1 would write the depth over that rim, wider than the
8-bit build's drawn texel and enough, over a disc of scattered blur
texels, to close most of the gaps between them again. One floor then
serves both presets, and the depth-only key is the one issued key. Where
the disc is minified, the reduced levels (mips are on in both presets)
average the frame's texels with its clear ones below 200, and the disc
writes no depth at all there: what is behind it then shows through the
whole disc, its drawn texels' tint over it, where the 8-bit build would
cover about a quarter of its pixels. That is the price of drawing the
frame filtered; a far disc covers little either way.

**How.**

- `mercs_render::device::DepthPolicy::write_floor: u8`: with `write`, the
  least texel alpha whose fragment writes its depth; `0` writes every drawn
  fragment's, which every other policy keeps.
- `Stage::unwritten` (the images, by index: a chassis face's channel field
  does not carry the rotor's channel) and `Stage::unwritten_floor`: a face
  drawn with one of those images is submitted tested, written from the
  floor (`Stage::face_depth`). Filled at both `Stage::new` sites from
  `Rotors::unwritten` (the chassis discs' flipbook frames, spun levels and
  blur, `Rotors::images`, and the world's craft's,
  `WorldClass2::rotor_images`; never the towers') and `Rotors::floor`.
- The software device writes a fragment's depth only where its texel's
  alpha reaches the floor.
- The hardware device realises it as two draws of the one fan
  (`Hardware::floor_pass_of`): the colour, tested and leaving no depth,
  then a depth-only draw (no colour written) whose shader discards every
  texel below the floor (`PipelineKey::alpha_floor`, the shader's
  `ALPHA_FLOOR` override). Both keys are prebuilt with the probe (the
  issued set grows from 17 to 19).

**The lever**, `MERCS_ROTOR_DEPTH` (`rotor::DiscDepth`): unset, the
blades' floor; `written` (or `old`) every drawn texel writes the depth, as
before; `unwritten` (or `none`) no texel does, even the blades'. Said once
at load (`rotor: the discs ...`). A divergence row beside `MERCS_ROTOR`.

**The instruments** (self-test only, drawing only):
`MERCS_SELFTEST_ROTOR=<forward m>,<above m>,<eye m>[,<back m>]` stands the
first flying AI rotor craft `above` over a point down the player's aim
after the run and looks down from `eye` over the craft's **frame**
(`MERCS_SELFTEST_ROTOR_STAY` leaves the craft where the run left it).
`AIRCRFTA`'s model is authored 100 m over its frame (its disc about 105 m
over it), so `40,15,125` puts the eye about 20 m over the disc; the first
stills, at `40,15,25`, had the eye 80 m *under* the disc looking down, and
the craft was behind the camera. `MERCS_SELFTEST_ROTOR_FX=behind` or
`front[,<metres>]` sets off a death's explosion *before the run*, at the
ground under that point or that many metres (115) over it, and the run
steps it, so every system that draws an effect has seen it; the craft is
then stood over the same point. (Aging the pool after the run drew
nothing: the cards' registry clock and the client's plumes and debris are
stepped by the client's frame, not by the pool.)

## Evidence

Stills (both presets, `bet1scn1`, the Flashman, 1280 by 720, the dry-run
environment of each preset, the release client at this ADR's code; the
lane's scratch `<lane-scratch>\rotor-see\`):

- **Classic's frames, measured** (`c-tr`, the self-test's temporary trace
  of each rotor image's alpha): above.
- **The world behind the disc, all three choices, both presets**
  (`c-w-*`, `e-w-*`, `MERCS_SELFTEST_ROTOR=40,15,125`, 3 s): 0 pixels
  differ between the blades' floor, `written` and `unwritten`, hardware
  and software frames alike. As designed: the solid world is drawn before
  the sorted tail the disc is in, so no choice of the disc's depth reaches
  it; the disc tints it in all three.
- **An explosion behind the disc and one in front** (`c-b-*`, `c-f-*`,
  `e-b-*`, `e-f-*`, `MERCS_SELFTEST_ROTOR_FX=behind` / `front`): 0 pixels
  differ in every Classic frame and every software frame, and 45 / 556 in
  Enhanced's hardware frames, all in the heading strip at the top (the
  HUD), none at the disc. Under Classic the death explosion's fireball is
  a face in the sorted tail, drawn far to near with the disc (so no depth
  of the disc's touches it, as in the 8-bit build), and at 3 s only its
  light and a few thrown pieces are left. Under Enhanced the hardware
  frame draws the explosion whole (its pieces, their trails, the plumes)
  but **draws no helicopter at all** (below), so nothing of the disc is
  in front of it; the software frame draws the craft but not the plumes.
- So the stills show no case of an effect drawn after the disc behind it:
  the self-test frames cannot yet show the fix. The device-level evidence
  is the GPU test below.

Tests:

- `mercs_render` `an_image_left_unwritten_tests_the_depth_without_writing_it`,
  `a_floored_policy_writes_the_depth_of_its_opaque_texels_alone` (the
  software span).
- `hardware::tests::a_rotor_disc_hides_what_is_behind_its_blades_alone`
  (ignored; a GPU): the device's three choices over a quad drawn after the
  disc behind it.
- `rotor::tests::the_depth_lever_reads_its_three_choices`,
  `the_blades_floor_parts_the_blades_from_the_blur`.

### The helicopter the self-test's GPU frame does not draw

With the eye over the disc (`e-up*`, `c-up*`): Classic's hardware frame
draws the craft and its disc; **Enhanced's hardware frame draws neither
the body nor the disc, though the craft's modern shadow is cast on the
ground** and its two disc faces reach the stage's translucent tail in the
hardware compose (the trace). The software frame draws it in both. It is
not the relief (`MERCS_RELIEF=off`), the shadows (`MERCS_SHADOWS=off`),
the GPU world (`MERCS_WORLD_RENDERER=cpu`), the remade Mechs
(`MERCS_MECHS=archive`), the rotor's look (`MERCS_ROTOR=flipbook`), the
dressing (`MERCS_DRESSING=off`), the reach (`MERCS_WORLD_REACH=view`
`MERCS_SHEET_REACH=view`) or the fog (`MERCS_FOG_TUNING=legacy`). It
follows the presentation: Classic with `MERCS_EIGHT_BIT=off` draws none
either, and Enhanced with `MERCS_EIGHT_BIT=on` draws none; so it is a gate
of `dressing::classic_look` (Classic's preset with its 8-bit look), of
which `hardware::image_look::set_classic_images` and the world's
markings are the device's. The owner flew Enhanced when he saw the blades
cull, so his GPU frame draws helicopters: this is the self-test's own (a
state a flight reaches and the self-test frame does not), unresolved, and
it is what keeps an Enhanced hardware still from showing the fix. The
earlier bisects of the first two stills (relief, shadows, 8-bit, the craft
left where it was) were taken with the craft behind the camera and prove
nothing.

## Consequences

- A blade still hides what is behind it where it is near opaque, by
  design; the owner can choose `unwritten` if he wants even the blades to
  hide nothing (questions file).
- One more draw per rotor face on the hardware device (two faces a craft),
  of no measurable cost.
- A minified Classic disc writes no depth (its reduced levels average under
  the floor), so far away an effect behind it shows through the whole disc.
- **To fly**: a helicopter in front of smoke, fire or a beam, both
  presets; `MERCS_ROTOR_DEPTH=written` for the old disc to compare.
