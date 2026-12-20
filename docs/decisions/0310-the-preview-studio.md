# ADR 0310: The preview studio: Instant Action's and the multiplayer page's Mech drawn by the device

Status: on by default wherever there is a device, in the `bay` look (the owner's word, 2026-12-20; built 2026-12-21), unflown. Presentation only: no `RULE`, save, protocol,
design-file or recording change; Classic and Enhanced alike. Step 1 of the hardware previews' proposal
(`docs/PROPOSAL_HARDWARE_MECH_PREVIEWS_2026-12-20.md`, option A). Carries out, for these two pages, the sentence
of [ADR 0021](0021-the-shell-ui-system.md) and the plan's section 2.3: "The 3D in a screen is never the toolkit's.
The game's own renderer draws a Mech into a rectangle the screen reserves, through the seam … The toolkit paints
the controls over it."

## The owner's words

20 December 2026: the Mech previews are to be drawn by the hardware renderer, not the software rasteriser ("those
software frametimes are too long"); "Step 0 now, then steps 1 to 3"; for the look, "Sheets of both, then I
choose"; in Classic the studio draws "As the Mech bay's room does"; the software preview stays as the fallback for
a machine with no device, frozen at item 35's quality.

## What was wrong

The two pages' preview was rasterised on the processor (item 35's worker), handed to the toolkit as a texture,
resampled into the interface's picture and uploaded whole with it. Step 0 measured what each new picture cost the
main thread: 28 to 29 ms of repaint at 1920x1080 and 50 to 53 ms at 2560x1440 on the RTX 3090, 36 to 37 ms on the
GTX 960's machine, so a turning preview held the page near 27 frames a second at 1080p and 15 to 17 at 1440p. The
Mech bay's room draws the same Mech on the GTX 960 for about 3 ms of GPU a frame.

## The rule

1. **The renderer** (`hardware::shell_world`). A second `World` is the studio's holder, made by `World::studio`
   with its own anti-aliasing (4x multisampling by default, `MERCS_PREVIEW_STUDIO_MSAA=1` for one; never the
   rooms' temporal pass, which would trail a turning Mech and has no coverage to give its edge), a one-texel cached
   shadow (no room casts one), and targets at the lane's pixel size. Chosen over a split of `World::render` because
   the code allows it cleanly: two worlds already coexist on one device (step 0's trial), the Mech's upload binds to
   the world that made it, and the room's code path is unchanged in behaviour. `World::render` is split into the
   passes both share (`encode`) and its post chain; `World::render_studio` runs the same passes cleared to nothing
   rather than black, then the bloom, then one pass into the frame at the lane (viewport and scissor), loading what
   is there: the interface's underlay first, then the Mech by its coverage, premultiplied. It is not the frame's
   first pass and moves nothing of the frame's own passes. The studio's resolve keeps each pixel's coverage
   (`shell_studio_resolve.wgsl`); its display is the room's (exposure, the room's display transform, bloom) on the
   Mech's own colour, laid by the coverage after it (`shell_studio.wgsl`). The GPU's timers carry three rows of its
   own: `studio: uploads`, `studio: the Mech (shadow, colour, resolve)`, `studio: bloom, display and underlay into
   the frame`.
2. **What lies under the lane.** On both pages the interface draws, under the Mech, in the lane's rectangle: the
   page's panel glass (`layout_b::panel`, ink at 0.80 over the whole board), the title's scrim (black at 140 to 0
   across the left of the screen), the title's still where its live backdrop is not up, and whatever of the page's
   own heading, strap, rule and lance rows the lane reaches; over the Mech: the chips, the name and its lines, the
   weapons list, the buttons' dark glass and the buttons. A page that hands its lane over marks it where its
   picture of the Mech would have been painted (`ui::mark_studio_lane`). Everything the toolkit drew before the
   mark is painted, clipped to the lane, into the lane's **underlay** (`UiPaint::paint_underlay`, only when a shape
   under the lane changed), which the device lays under the Mech; the interface's own layer leaves the lane clear of
   those shapes (they are drawn round it), and keeps everything drawn after the mark over the Mech. So the order is
   today's exactly, whatever the page draws: no frame or label had to be classed by hand.
3. **The turn.** The page hands the studio its preview clock's state (turn, speed, pause, the drag's hold) at the
   toolkit's time; the studio turns the Mech on from there each frame, as the page's next pass would. The page no
   longer asks for a pass to turn it: the interface is not laid out, repainted or uploaded while the Mech turns. A
   drag and the right stick still turn it through the page's own passes, which input causes anyway.
4. **The Mech** is the one the Mech bay's room draws: built as the room builds it (`MechPreview::build`, not the
   software preview's `build_archive`), uploaded by `shell_model::Model::upload`: the remade Mech in its livery
   (a design's camouflage, number and coating, ADR 0287) where the package has one and the presentation asks for
   remade Mechs, else the archive's with flat normals. **Classic** therefore draws what the bay draws in Classic,
   whose presentation's Mech models are the archive's (`Presentation::CLASSIC`). The wear is the page's (none on
   these two pages).
5. **Two looks**, `MERCS_PREVIEW_STUDIO_LOOK=rig|bay` (default `rig`, the proposal's recommendation, until the
   owner chooses). Either way the Mech stands on the Mech bay's hall stand at the bay's scale (0.68), framed as the
   software preview frames it (back 2.4 heights, 3.6 radii for a wide remade Mech; the eye at 0.58 of the height
   looking at its middle; 38 degrees), so it fills the lane as before; the bay's reflection probe, display
   transform (AgX), exposure and bloom. `rig`: item 35's ambient, key, fill and rim (`hangar::preview_light`, every
   lever kept), the key as the frame's light casting the Mech's shadow on itself, the fill and the rim as far point
   lights whose diffuse on a square face is their intensity, no fog. `bay`: the bay's own 79 practical lights and
   its sun, its ambient (the probe's mean at 0.3) and its fog, as they stand at rest. The light is read from the
   bay's package alone (`scene::RoomLight`), its meshes and maps left unread.
6. **The levers.** `MERCS_PREVIEW_STUDIO=on` (or `1`) gives the studio on Instant Action and the multiplayer page,
   desktop and touch. Unset or anything else, the pages draw today's software preview through today's code: no lane
   is marked, so the interface paints exactly as before. The default moves only on the owner's word after a flight.
7. **When the device cannot.** No device: the studio never stands, and the pages draw the software preview,
   frozen at item 35's quality. A studio that fails (its world, the bay's light, the Mech's upload) says so once on
   standard error, stands down for the process and the pages draw the software preview again. A lost device drops
   the studio's device state beside the room's (`recover_device`); a reopened device makes it again on the next
   frame that shows the page.

## What stays in software

The software previews as the fallback with no device or with the lever off (these two pages', and since the dated
section below the Hangar's, Repair's, the desktop Mechlab's and the touch Hangar's lane), the touch Mechlab's lane
(`mechlab_screen::touch_lane`, not yet brought to the studio), the Store's displays, and the whole interface (ADR 0021's
processor painter; the launcher builds `ui.rs` by path, and the new code there is the toolkit's and the
rasteriser's alone).

## Measured

On this PC (RTX 3090), `--selftest-preview-cost`, Instant Action's page, 600 frames after it settled, its preview
turning, the lever off and on (main-thread milliseconds a frame, means; GPU rows under `MERCS_SELFTEST_PROFILE`):

| Frame | Mech | Off: new software pictures | Off: repaint | Off: hand-over | On: pictures, repaints, uploads | On: repaint | On: hand-over | On: GPU, the Mech | On: GPU, placing | On: GPU, uploads |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 1920x1080 | archive | 600 of 600 | 28.29 | 0.65 | 0, 0, 0 | 0.021 | 0.069 | 0.119 | 0.032 | 0.018 |
| 1920x1080 | remade | 600 of 600 | 28.69 | 0.55 | 0, 0, 0 | 0.019 | 0.066 | 0.115 | 0.032 | 0.019 |
| 2560x1440 | archive | 600 of 600 | 50.76 | 1.03 | 0, 0, 0 | 0.018 | 0.057 | 0.155 | 0.045 | 0.018 |
| 2560x1440 | remade | | | | 0, 0, 0 | 0.021 | 0.071 | 0.156 | 0.045 | 0.022 |
| 5120x1440 | archive | 600 of 600 | 44.07 | 1.89 | 0, 0, 0 | 0.017 | 0.055 | 0.153 | 0.044 | 0.022 |
| 5120x1440 | remade | | | | 0, 0, 0 | 0.023 | 0.074 | 0.154 | 0.045 | 0.023 |

With the lever on the page asked for no pass of the toolkit on any of the 600 frames (off: all 600). The studio's
GPU time a frame is about 0.17 ms at 1920x1080 and 0.22 ms at 2560x1440 and 5120x1440 (the lane is the frame's
height's: 1283 px at 1440). The studio redraws every frame the shell presents, at rest as turning, so its cost at
rest is the same. Its device memory: 81 MB with the lane at 962 px, 131 MB at 1283 px (its targets at 4x samples
and its 2048 shadow map). The GTX 960 and the phone are not measured here; the instrument is ready for them.

**The rooms' frames are unchanged**: the five rooms' stills (`--selftest-shell-world`) of the build before this
change against this one, beside two runs of each: under temporal anti-aliasing they differ run to run by the
rooms' movies and clock-driven turns, and new against base differs inside those masks; under `MERCS_SHELL_AA=msaa`
the Bridge's and the MechLab's stills are byte-equal base against new, and the rest differ only where two runs of
one build do, but for at most 129 pixels by one level.

## 20 December 2026, later: the bay's fallbacks (step 2)

The same studio, under the same lever (still off by default), now draws the Mech of the bay's three software
fallbacks. Presentation only, as above; Classic and Enhanced alike.

**When each is drawn at all** (read in `shell_environment::route` and `begin_ui`, and proved by the tests below):
the desktop Hangar's and Repair's preview (`bay_detail::preview`, one function), the desktop Mechlab's
(`mechlab_screen::draw`) and the touch Hangar's lane (`shell_touch` through `bay_detail::turn_lane`) are drawn by
the Mech bay's room wherever it stands (`shell_environment::active`: the packages installed, `MERCS_SHELL_SCENES`
not `off`, the room loaded, or a room being waited for). The route does not depend on the frame, so the touch
Hangar's lane is the room's on the touch frame too, and on a phone that carries the rooms in its bundled folder
(`tools/android/push-bundled.sh` pushes `shell-environments`); its software rig draws only where no room stands.
Measured with the rooms off, at 1920x1080 and 2560x1440 (pixels): the Hangar's lane 640x569 and 853x759 with an owned
Mech, 640x717 and 853x956 with one on the market; Repair's 640x717 and 853x956; the Mechlab's 672x880 and 896x1173;
the touch Hangar's lane 589x609 on the 2400x1080 touch frame. Today's software: the Hangar and Repair a 480-wide
one-sample picture made on the frame under the hall's light, a new one for every turn of the clock, the owned Mech
the archive's (with the crest), one on the market remade where `remade_soft` has it, the wear drawn; the Mechlab a
672x880 one-sample picture on the frame, always the archive's geometry, its chosen section tinted, a section map for
the click, its turn quantised to 1/24 radian and moved only by a drag or the stick; the touch lane item 35's
worker picture at the lane's pixels under the three-light rig.

**The rule, added to the above.**

8. **The bay's fallbacks.** Where the studio stands and no room does (`bay_detail::studio_stands`), the Hangar's and
   Repair's preview, the touch Hangar's lane and the Mechlab hand their Mech to the studio and mark their lane, as
   Instant Action does. A lane offered to the studio where a room stands goes to the room (`turn_lane_dressed` now
   asks too), so a room and the studio never draw one page's Mech. The Mech is the room's for the page
   (`MechPreview::build`): **the owned Mech on the Hangar, Repair and the touch lane, and the Mechlab's Mech, are
   remade where the package has them in Enhanced**, where the software preview drew the archive's; in Classic the
   archive's, as the bay draws. The wear is the page's, by section. The Hangar's turn is its clock's, PAUSE ROTATION
   asking the one pass that hands the paused clock over; the Mechlab's Mech holds still but for a drag or the stick.
9. **The Mechlab's section.** The request carries the chosen section, marked as the room marks it, and a click on
   the Mech. The studio reads the section under a click from its own picking target after it draws
   (`Studio::pick`, lane pixels: the targets are at the lane's size), without waiting; the answer, kept only if the
   same Mech is still shown and the click was on it, is handed by the host to the shell as the room's is
   (`select_lab_section`). The studio keeps asking for frames while a click waits.
10. **The studio's Mech carries its sections**, uploaded as the room's (`Model::upload(.., true)`). Before, every
   vertex carried no section: the wear and the chosen section would not have been drawn, nor a click read (the
   studio's picking target held 0 section pixels). Instant Action's and the multiplayer page's pictures are unmoved
   by it: they hand no wear and no section.
11. **One studio, one lane.** Each of these pages shows one preview: one lane marked a pass (a test counts them).
   The studio's targets follow the lane's size from page to page.

**Measured on this PC (RTX 3090)**, `--selftest-preview-cost` with `MERCS_PREVIEW_COST_PAGE`, 600 frames after the
page settled, the archive's Mechs; main-thread means in milliseconds; the Mechlab turned as a slow drag (0.02 radians
a frame) would turn it:

| Page | Frame | Off: new pictures | Off: layout | Off: repaint | Off: hand-over | On: pictures, repaints, uploads | On: repaint | On: GPU, the Mech | On: GPU, placing | On: GPU, uploads | On: device memory |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Hangar | 1920x1080 | 600 of 600 | 1.28 | 2.05 | 0.43 | 0, 0, 0 | 0.012 | 0.068 | 0.023 | 0.017 | 42.1 MB |
| Hangar | 2560x1440 | 600 of 600 | 1.39 | 3.73 | 0.81 | 0, 0, 0 | 0.012 | 0.081 | 0.027 | 0.017 | 61.8 MB |
| Repair | 1920x1080 | 600 of 600 | 2.47 | 3.38 | 0.46 | 0, 0, 0 | 0.014 | 0.078 | 0.025 | 0.017 | 48.7 MB |
| Repair | 2560x1440 | 600 of 600 | 3.16 | 6.94 | 0.91 | 0, 0, 0 | 0.013 | 0.103 | 0.031 | 0.017 | 73.5 MB |
| Mechlab | 1920x1080 | 288 of 600 | 7.07 | 19.21 | 0.49 | 0, 0, 0 | 0.027 | 0.091 | 0.026 | 0.022 | 57.9 MB |
| Mechlab | 2560x1440 | 288 of 600 | 7.32 | 34.27 | 0.90 | 0, 0, 0 | 0.022 | 0.108 | 0.036 | 0.016 | 89.8 MB |
| Touch Hangar | 2400x1080 | 556 of 600 | 0.75 | 2.47 | 0.80 | 0, 0, 0 | 0.014 | 0.068 | 0.022 | 0.017 | 41.7 MB |

The off columns are frames with a new picture (the Mechlab's layout holds its picture's rasterising, the Hangar's
and Repair's theirs). With the lever on no page asked for a pass of the toolkit on any frame (off: the Hangar, Repair
and the touch lane on all 600; the Mechlab, which turns only by a drag, on none). Remade Mechs under the lever cost
the same to within 0.01 ms (the Mech's passes 0.066 to 0.104 ms, the placing 0.022 to 0.034).

**Unchanged where a room stands**: with the lever on, `--selftest-shell-world` (which now stands the studio as the
host does) shows no page handing the studio a Mech or marking a lane on any of 80 passes in any of the five rooms,
the room drawing its own Mech; under `MERCS_SHELL_AA=msaa` the MechLab's stills are byte-equal against the build
before, the lever on and off, and the other rooms' differ from it only where two runs of one build do (at most 73
pixels by one level outside those masks; the Hangar's, whose Mech turns by the clock, by up to 780).

## 21 December 2026: the default, the look, the levers, the fallback (step 3)

**The owner's words**, shown the sheets of item 93 on 20 December: the look **"bay"** (the Mech bay's own light,
told that its sun shines unshadowed in the studio), and the default **"On by default now"**.

**The default.** The studio is on wherever the shell has a device (`preview_studio::stands`: a device, and the
studio not stood down), on every page that hands it a Mech: Instant Action and the multiplayer page, desktop and
touch; the desktop Hangar's, Repair's and Mechlab's previews and the touch Hangar's lane where no room stands; and
now **the touch Mechlab's lane** (`mechlab_screen::touch_lane`), which hands its Mech, its chosen section and a tap
to the studio as the desktop's `studio_view` does, the tap read off the studio's picking target and handed to the
shell by the host. Its look is **`bay`**. A room standing still draws its own Mech: nothing about the rooms moved.

**The levers**, each read once at start:

| Lever | Words | Gives |
| --- | --- | --- |
| `MERCS_PREVIEW_STUDIO` | unset or anything else; `off`, `0`, `none`, `false` | the studio where there is a device; the software previews, as they were |
| `MERCS_PREVIEW_STUDIO_LOOK` | unset or anything else; `rig` | the Mech bay's own light; item 35's three lights on the bay's materials |
| `MERCS_PREVIEW_STUDIO_SUN` | unset or anything else; `shadowed` | the bay's sun open, as the owner chose; the sun only where the Mech bay's walls, roof and floor let it through |
| `MERCS_PREVIEW_STUDIO_MSAA` | unset; `1` or `off` | 4x multisampling; one sample |

**The shadowed sun** is offered for the owner's eye and is not the default. The bay's one sun ("V13 directional red
sky", colour 1, 0.035, 0.006 at energy 2) is the room's only red-orange light, and in the room its cached shadow is
cast by the room's own baked batches (`floor-far`, `floor-near`, `room-far`, `room-near`, 20.5 MB of geometry). Under
the lever the studio reads those four batches' meshes from the bay's package (`scene::room_casters`, geometry only,
each under a texel of white), draws them once into a 2048-texel cached shadow of its own (`World::set_room_casters`)
in the room's own shadow projection (centred on the bay's preview camera's target, `RoomLight::shadow_centre`), and
never into its picture. The Mech then takes the room's sun where the room lets it through and nowhere else.
Measured against the Mech bay's close-up below.

**The fallback.** With no device (none opened, or none after `REOPEN_TRIES` failed reopenings and the shell on
`softbuffer`), the studio does not stand and the pages draw **the software preview, frozen at item 35's quality**:
built and tested (`bay_detail::tests`, `preview_light`, `design_bay::tests` and the archive tests item 35 named, all
drawing the software path, since no host stands the studio in them), with no further work. A studio that fails on a
device stands down for the process and the pages draw the software preview again. **A draw that fails on a device
already lost is the loss, not the studio's failure**: its device state goes and the reopened device makes it again
(before, it would have stood the studio down for the process, so the software preview would have stayed after the
device came back).

**The phone.** The rooms draw at 0.67 of the frame on Android (`ANDROID_SCALE`, the owner's word of 2026-11-29: they
were bound by their pixels, the starport at 40 frames a second at 2772x1272 and 70 at 0.67, and 0.67 ran the SoC at
52 C against 67 at full size), brought to the frame by FSR. The studio follows the same rule on Android
(`shell_world::studio_scale`): its picture at 0.67 of the lane, read bilinearly across the lane by its own placing
pass (`place_mech_scaled`; the desktop's `place_mech` is untouched), and `MERCS_SHELL_RENDER_SCALE` overrides it as
it does the rooms'. Never above 1 (its own 4x multisampling is its anti-aliasing), and not the rooms' macOS rule
(one pixel a point), which would halve a Retina lane nobody has seen. The shell's 30-frame cap on Android applies
to the studio's frames as to the rooms'.

**Measured: the studio against the Mech bay's own close-up** (`--selftest-preview-studio-bay`, 1920x1080). The
Hangar's close-up is drawn by the room; the same Mech is then drawn by the studio from the room's own camera and
pose, so the two pictures meet pixel for pixel: the two picking targets agree on 0.984 to 0.998 of the Mech's
pixels. "Lit" is where the open sun adds more than 6 levels over no sun; means in sRGB levels (R, G, B):

| Mech, turn | Faces | The room | Studio, sun open (as built) | Studio, sun shadowed | Studio, no sun |
| --- | --- | --- | --- | --- | --- |
| Timber Wolf (archive), pi + 0.75 | lit | 43.8 19.7 16.0 | 50.8 20.0 15.6 | 43.8 19.8 16.1 | 33.8 19.4 16.6 |
| | shaded | 26.6 13.1 9.7 | 26.8 13.0 9.7 | 26.4 13.0 9.7 | 25.5 13.0 9.7 |
| Atlas (remade), pi + 0.75 | lit | 118.3 56.7 31.0 | 130.7 58.0 30.5 | 118.4 56.8 31.2 | 98.4 55.2 32.3 |
| | shaded | 40.1 23.3 17.6 | 40.1 23.3 17.6 | 39.9 23.3 17.6 | 39.0 23.2 17.7 |
| Commando (remade), pi + 0.75 | lit | 92.7 40.9 21.0 | 107.6 41.9 19.4 | 93.0 41.0 21.1 | 72.6 39.8 23.2 |
| | shaded | 40.1 21.3 13.5 | 40.3 21.2 13.4 | 39.9 21.2 13.4 | 39.0 21.2 13.4 |

So the room's walls and roof take part of its red sun off the Mech: on the faces the sun lights, the studio as built
is 10 to 16 per cent redder than the Mech bay's close-up (11 to 18 per cent at the Mechlab's turn, pi + 0.2), and
the shaded faces are the same. Shadowed by the room's own casters, the studio meets the room within 0.5 of a level
on every channel. The room's close-up camera looks down 6.16 degrees; the studio keeps the software preview's
framing, 1.91 degrees: 4.25 degrees flatter, as item 93 estimated. The look is the owner's: the shadowed sun is a
lever for his eye (the sheet: the room, the studio as built, shadowed, and `rig`, cropped 1:1; Instant Action's
lane as built and shadowed). It costs 37.3 MB more of device memory (a 16.8 MB cached shadow and 20.5 MB of the
room's geometry) and the casters' one draw into the cached shadow on the studio's first frame.

**Measured: the default on each page** (`--selftest-preview-cost`, this PC, RTX 3090, 1920x1080, 120 frames, the
lever unset and then `off`): Instant Action, the Hangar, Repair, the Mechlab and the touch Hangar's lane each drew
the studio's Mech by default with 0 software pictures, 0 repaints and 0 interface uploads (the studio's Mech 0.17 to
0.40 ms of GPU a frame in the `bay` look, its picture the lane's: 962 square, 640x569, 640x717, 672x880, 480x696);
with the lever `off` each drew its software preview again (Instant Action, the Hangar, Repair and the touch lane a
new picture on every frame they turned, the Mechlab on the frames a drag turned it). The `bay` look's own cost on
Instant Action's lane is 0.40 ms against `rig`'s 0.12 ms measured in December: the bay's 79 practical lights.

**Measured on the GTX 960** (the R2, over SSH, Instant Action's page with its Mech turning, 600 frames after it
settled, two runs each, the studio on and off; main-thread milliseconds and the GPU's own rows):

| Frame | Mechs | Off: new pictures | Off: repaint a picture | Off: layout | On: pictures, repaints, uploads | On: repaint | On: GPU, the Mech | On: GPU, placing | On: GPU, uploads | On: device memory |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 1920x1080 | archive | 600 of 600 | 36.37, 36.57 | 2.30 | 0, 0, 0 | 0.07 to 0.09 | 4.62, 4.61 | 0.20 | 0.32 | 81.1 MB |
| 1920x1080 | remade | 600 of 600 | 36.48, 36.52 | 2.26 to 2.30 | 0, 0, 0 | 0.07 | 4.60, 4.62 | 0.20 | 0.31 | 81.1 MB |
| 1280x720 | archive | 146 of 600 | 16.27, 16.31 | 1.07 to 1.11 | 0, 0, 0 | 0.07 to 0.09 | 2.72, 2.72 | 0.12 | 0.34 to 0.36 | 45.4 MB |
| 1280x720 | remade | 145, 147 of 600 | 16.45, 16.37 | 1.09 | 0, 0, 0 | 0.08 to 0.09 | 2.72, 2.73 | 0.12 | 0.34 to 0.36 | 45.4 MB |

On the 960 the studio's Mech costs the device about 5.1 ms a frame at 1080p and 3.2 ms at 720p, every frame the
shell presents; the software preview cost the main thread 36.5 ms a picture at 1080p (one on every frame) and 16.3
ms at 720p (a picture on about one frame in four, the worker's pace). Item 92's estimate for the studio was 3 to 4
ms at 1080p.

**A lost device**, as far as it is tested without a real loss: a test loses a headless device on purpose with
Instant Action's Mech on it (`gpu_a_lost_device_brings_the_studio_back_with_its_mech`): a draw on the lost device
with the studio's state held returns as drawn, and one after the state was let go failed on the lost device ("Texture
with 'shell hard shadow' label is invalid") and stood the studio down for the process before this section's fix; it
stands now, and on a new device the same Mech at the same turn is drawn to the same pixels (182,769 lit in the lane
before and after, none differing by more than 8 levels). And the shell's own recovery, flown in a window with the
device lost on purpose (`--selftest-campaign` with `MERCS_REVIEW_ARRIVAL=instant-action` and
`MERCS_SHELL_LOSE_DEVICE=4`): the device dropped, a new one opened, the studio had drawn 410 frames before and drew
489 after, and still stands. A real driver loss, and a device that will not reopen (the shell falls back to
`softbuffer`, where the studio cannot stand by the rule above), are not exercised.

**The headset.** The panel draws the shell's frame (`Hardware::shell_view`), which the studio draws into: on the
stand-in (no runtime, no headset), Instant Action's panel source differs by the studio's Mech in its lane (406,047
pixels; 21 outside it, the page's own clock) and each eye shows it (`the_headsets_panel_shows_the_studios_mech`).

**Stills.** The studio's stills are the same to the byte run to run (27 of 27 of Instant Action's sheet, two runs),
and Instant Action's and the multiplayer page's stills are those of item 93 to the byte (the studio's Mech now
carries its sections, item 94's fix, and moved nothing there; one software still differs by one pixel by one level,
the software worker). The self-tests that draw a page with no device (`--selftest-shell`'s Instant Action pages,
`--selftest-net-shell`) draw the software preview as before; `--selftest-preview-cost`'s still is now the studio's
by default; the rooms' `--selftest-shell-world` hands the studio nothing in any room (0 of 80 passes, five rooms).

**Two doubts, measured.** (1) No section of the left or right torso (sections 1 and 3) can be picked by a click on
the Mech, in the studio or in the room alike: none of the three Mechs measured (the Timber Wolf, the Atlas, the
Commando, the archive's and the remade) has a triangle tagged 1 or 3, and the room's picking target holds no pixel of
either; the side torsos are chosen from the list. That is the models' tagging, not the studio's, and it is left as
it is. (2) The light-grey facet at the Classic Commando's right hip under `rig` is one flat face of the archive's
model that `rig`'s fill (from the viewer's right) catches: 1.29 times the leg below it under `rig`, against 1.00 in
the room and 0.69 under `bay`. Left as it is.
