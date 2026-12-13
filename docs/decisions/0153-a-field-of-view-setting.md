# ADR 0153: A field-of-view setting, the vertical angle, 45 to 80

- Status: **Built**, 2026-11-05, by the fleet's `fov` lane (round six).
  Drawing only: no `RULE` version, nothing the simulation reads, no wire
  change. Both presets. The default is the field drawn before it, so
  nothing moves until a player moves the row.
- Related: [ADR 0012](0012-cockpit-zoom.md) (the cockpit zoom, and *The
  canopy comes with the zoom*), [ADR 0145](0145-the-plume-pass-is-its-pixels.md)
  (the newest Graphics row before this one, the model for a setting saved,
  loaded and read in flight and in the shell).

## Context

The owner (2026-11-05): "Within the Options menu (in-game and shell) lets
add an FoV slider with a marker for the default point so that players can
easily return it to normal if they chose to later." He accepted this shape,
Enhanced and Classic too:

- A "Field of view" row on the Graphics page (the same page in flight and
  in the shell), on the menu's own slider.
- Stored and set as the **vertical angle, 45 to 80 degrees, default 60**
  (today's field). The row shows the vertical angle and the angle across at
  the window's present shape, "60° (91° across)".
- A mark on the track at the default, and a key on the row that returns
  it there.
- The cockpit view and the chase view take it; the cockpit zoom still
  multiplies it, the ordnance view keeps its own 2.0 zoom of it, a replay's
  scene camera keeps its own zoom of it. A headset ignores it.
- A wider window gets its width from the vertical angle by itself: no extra
  range for an ultrawide.

The field had been a constant, `FOV_Y_RADIANS` in `main.rs`, 60 degrees
vertical, labelled a host choice (the original's view block projects 90
degrees across, `+0x18` = 1.0; 60 vertical is 91.5 across at 16:9).

## Decision

**The setting.** `graphics_settings::Graphics::field_of_view`, whole degrees
vertical in `graphics.json` (a `u8`, so the file's struct keeps its `Eq`),
`FIELD_OF_VIEW_DEFAULT` 60, `FIELD_OF_VIEW_RANGE` (45, 80). A file from
before the row takes 60. `field_of_view_degrees()` reads the lever
`MERCS_FIELD_OF_VIEW` (degrees, any number) where it is set, else the
page's, and holds either inside the range; a self-test or a review reads
the lever only (the file is an interactive start's, as every Graphics
row's). It is read every frame, so a change on the page applies at once,
in a flight's Options too.

**The camera.** `field_y_radians()` in `main.rs` replaces the constant;
`Client::fov_y` takes it where it took the constant, in all four arms: a
replay's scene camera (`2 atan(tan(F/2) / zoom)`), the cockpit
(`F / COCKPIT_ZOOM_STEPS[step]`, the zoom's own linear form, unchanged),
the ordnance view (`2 atan(tan(F/2) / 2.0)`), and the chase camera (`F`).
`FOV_Y_RADIANS` stays as the default's name, for the tests and the
headset's fits.

**Every reader of the field**, and what each does now:

| Reader | Takes the setting? |
| --- | --- |
| The world's projection, desktop (`compose_world`, `compose_world_views`, `views::frame_views`, the stereo preview) | yes, through `fov_y` |
| The node cull (`Client::world`, `reach::Frustum::looking`) | yes, the same value, so what it keeps is what the projection shows |
| The cockpit's own pass (the archive shell and the Enhanced interior) | yes: it is drawn through the view's lens (ADR 0012's amendment); the canopy widens with the world |
| The HUD's projections: reticle, target brackets, lead marker, nav marks (`Client::reticle`, `target_screen`, `lead_screen`, `project`) | yes: they take the frame's `mvp`, made from the same view |
| The modern shadows' fit to the views, the sky's passes | yes, from the views |
| The probes (`target_review`, `static_box_review`, `actor_box_review`, `vr_box_review`'s desktop view, `reach_census`), the aim trace, the self-test's camera line | yes, through `fov_y` (a lever, `MERCS_FIELD_OF_VIEW`, sets it for them) |
| The weapon-view and target panes (`PANE_K` 2.0) | **no**: the original's own pane camera (`0x40000000` at every view arm), 53 degrees across whatever the main view |
| The Enhanced HUD's console pose (`CONSOLE_FIELD` 60) and `instrument::HUD_FIELD` | **no**: the HUD camera the console's lean was picked through (the owner's 82 degrees "on the 60-degree camera"); it is drawn on the frame, not on the world |
| The radar's view cone (`hud_original` 45 degrees half-angle, Enhanced's `CONE_HALF_ANGLE`) | **no**: recovered, the view block's K of 1; see *Questions* |
| A headset's eyes, its status HUD's fits (`vr_hud_box::desktop_focal`, `vr_hud_lean::DESKTOP_FIELD_DEGREES`) | **no**: the device gives each eye's field; the fits were measured at the default and stand |

**Nothing in play reads it.** The simulation, the AI and the targeting
(`TargetNearest`, `TargetNext`: `mercs-sim`) never see the camera; the
mouse's aim is in degrees of torso, not of screen; the meshes' chain
choice is not given the field; nothing on the wire carries it; a flight
record records the inputs, not the camera. So the 11 replays and the soak
stand whatever the setting, and the default draws the frame it drew.

**The row.** On the Graphics page, first in *Cockpit and HUD* (the page's
rows that apply at once): "Field of view", the menu's stepper with its
figure written as "60° (91° across)", the angle across worked out at the
window's present frame (`degrees_across`); a tick through the track at 60;
and a **DEFAULT** key on the row, left of the figure, lit and pressable
while the value is elsewhere and dim at the default. The menu has no
default key of its own; its convention is a RESET key beside what it
resets (the MechLab's, enabled only off the default), which this follows.
Left and right step it a degree while it has the focus, as every stepper.
A set lever is named on the row in amber, as a choice row names its.

## Consequences

- At 80 degrees on a 32:9 window the frame is 143 degrees across (2
  atan(tan 40 × 32/9)); the edges stretch as any rectilinear projection
  does. No extra range was added for it, as the owner asked.
- The cockpit zoom's steps are a share of the setting: at 80 the first
  step (×2) is 40, at 45 it is 22.5.
- The stills are below; what each extreme does to the cockpits and the
  HUDs is said there.

**In flight, the mission menu.** The in-flight Options page is the mission
menu's own list (`mission_menu`), not the Graphics page, so the field has
two rows there too, on the desktop only: *Field of view* ("60° (91°
across)", a short track with the default's mark and the angle's knob;
Enter widens it to the next multiple of five, past 80 back to 45; left and
right, or A and D, a degree) and *Field of view: default* (Enter returns it
to 60). A run that never read graphics.json (a command-line flight, a
self-test) holds the change for the run and writes nothing, as the headset
HUD's placement does.

**The hint at the narrow end** (the owner, 2026-11-05, on the stills at 45:
keep the range, "but perhaps suggest setting the full (quiet mode) HUD on
at 45 degrees or below"). `graphics_settings::dash_hint` holds the rule: a
field in effect (the lever's or the page's) at or below `DASH_HINT_FIELD`,
45, under the Enhanced HUD, in the Active cockpit mode, with the dash's
displays in view. Where it holds, the Graphics page says under its row, in
amber, "At this angle the dash's displays leave the view. The Quiet cockpit
(End in flight, or the next flight's mode below) puts every instrument on
the HUD." (the page reads the career's HUD and the mode the next flight
starts in), and the mission menu's *Field of view* row's note becomes
"Displays cut off: Quiet (End) puts all on the HUD" (the menu's
`Situation` gains `displays_in_view`: the cockpit camera on an interior,
which the chase camera and a chassis without one are not). It only
suggests: nothing switches the mode. No hint under Classic, under Quiet,
or in the chase view. Under the lever the hint takes the row's note before
the lever's, which the default's row below still carries, and under the
lever the mission menu's row shows the lever's angle (its figure and
knob), the one in effect. The flight self-test's menu situation now takes
the cockpit's row under the Enhanced HUD only and in the run's mode, as a
flight's menu does, so a Classic or Quiet run's `mission-menu-options.png`
shows no Enhanced hint.

## Stills

`<lane-scratch>\fov\stills\<preset>-<degrees>-<size>\`, each a
self-test on sig2scn1 (the launcher's -DryRun environment for the preset,
`MERCS_FIELD_OF_VIEW=<degrees>`, a hostile locked and pinned 100 m down
the aim): `client-Cockpit-hardware.png`, `client-Chase-hardware.png`.
Contact sheets: `<lane-scratch>\fov\sheet-cockpit-16x9.png`,
`sheet-chase-16x9.png` (45, 60, 80; Enhanced over Classic),
`sheet-enh-80-32x9.png`.

What they show, at 1920x1080:

- **The target's brackets stand on the target and the reticle on the
  world** at every angle, both presets (they are projected through the
  frame's own matrix).
- **Enhanced at 45**: the world is magnified a third and the dash with it;
  its three displays are cut by the frame's bottom (the centre's radar half
  shown, the side displays mostly off the frame). The 2D HUD is unchanged.
  **At 80**: the whole dash and its three displays in the lower third,
  smaller, and the canopy's struts at the sides.
- **Classic at 45**: the archive canopy's lower edge only; **at 80** its top
  bar comes into the frame. Its 2D HUD (the original's) is unchanged.
- **The chase view** at 45 brings the Mech closer on the frame, at 80
  farther; nothing misplaced.
- **Enhanced at 80 on 32:9** (143 degrees across): the canopy's posts fill
  the outer quarters; the edges stretch, as a rectilinear lens does.
- **Where the radar's display is first cut** (Enhanced, cockpit, the
  self-test's pose; `sheet-radar-sweep.png`: 45, 60, 64, 68, 72, 74, 76,
  80): the centre display is whole on the frame from about **74 to 76**
  up; below that its bottom row (the speed bar and the heat marks) goes
  under the frame's edge first. **At the default, 60, that row is already
  off** (about the display's lower fifth), at 68 the row's top, at 45 about
  half the display. The side displays go first. So the cut starts well
  above the hint's 45; 45 is where the cut takes the radar's middle and
  most of the side displays, which is what the owner saw.

**The thin red lines on a wide window are the lock-on flourish, frozen by
the self-test, and older than this setting.** Thin red lines crossed the
outer thirds of every 32:9 and 21:9 still, cockpit and chase, Enhanced and
Classic, at 45, 60 and 80 alike, and only the corners of the 16:9 stills
(`<lane-scratch>\fov\sheet-lockon-rings.png`: Enhanced at 60 on
32:9, Enhanced at 80 on 32:9 with the HUD off, Classic at 60 on 32:9).
Attributed by the pixels:

- With `MERCS_HUD=off` they are gone (the thin red outside the centred 16:9
  band falls from about 6,200 pixels to 0 in the cockpit still): the HUD
  draws them, not the world.
- Their ink is each HUD's own: `enhanced_hud::RED` (255, 59, 48) with the
  Enhanced pen's dark edge under the Enhanced HUD, the original palette's
  red (252, 12, 12) under Classic.
- Fitted as lines (`ringfit.py` in the scratch folder), they lie at
  exactly 30, 45, 60 and 75 degrees, multiples of the flourish's 15-degree
  spin, in parallel pairs each **2160 pixels apart** on a 3840x1080
  frame, twice its height, about the target's point on the frame.

That is `mercs_render::hud::LockOn`: three rectangles seeded at half-size
(the frame's width, the frame's height), spun 15 or 30 degrees a tick and
shrunk over `LOCK_ON_SECONDS` (0.42 s) onto a new target. The self-test
locks its hostile and never sets `Client::frame_seconds` (only the
windowed loop does), so the flourish's `closing` is zero and its rings
stay at their opening size in every still. On 16:9 the long edges of a
ring that size, 1080 from its centre, clip only the frame's corners (1101
away); on 32:9 the corners are 1994 away and the edges cross the outer
thirds. In flight the flourish closes in 0.42 s as before. Not the field
of view's, and not changed here; a self-test that wants clean wide stills
could advance it or seed it closed (a lane of its own).

**The other wide stills** (`<lane-scratch>\fov\sheet-wide-219.png`:
Enhanced at 21:9, 45 and 80, and Classic at 21:9 and 32:9;
`sheet-wide-classic.png`: Classic's cockpit at 60 on 16:9, 80 on 32:9 and
80 on 21:9):

- **Enhanced at 21:9** (3440x1440), 45 and 80, cockpit and chase: as at
  16:9, wider. At 45 the dash's displays are cut as at 16:9 (the cut is
  the vertical angle's). In the chase view at 45 the Mech is near enough
  that the HUD's radar, at the bottom centre, lies over its feet, at
  every shape.
- **Classic at 32:9 and 21:9**: the original HUD's element rectangles
  scale with the frame on each axis (`hud_original::Space`, recovered: x
  by width over 640, y by height over 480) while its art scales by height
  alone, so on a wide window its boxes stretch across (the target pane
  twice as wide for its height at 32:9, the radar's ellipse wider and
  fainter in the corner). Old and the shape's, at every angle; not this
  setting's.

**The menu rows drawn** (`<lane-scratch>\fov\sheet-menu-rows.png`;
the release build at `2252bdf4`):

- The mission menu's *Options* (the flight self-test's
  `mission-menu-options.png`, Enhanced at 60 without the lever, at 70 and
  45 through it, Quiet at 45, Classic at 45): "FIELD OF VIEW: 60° (91°
  ACROSS)" with its track, the default's mark and the knob, and its notes;
  at 45 under the Enhanced HUD in Active, the hint in its note. Under
  Quiet and under Classic, no hint (and Classic has no Cockpit row).
- The shell's Graphics page (`--selftest-shell`,
  `shell-options-graphics-rows.png`), Enhanced at the default, at 70 and
  45 through the lever, Classic at 45: the row with its DEFAULT key dim,
  the lever's badge in amber, the figure "60° (91° across)" (the page
  shows the file's value under a lever, as every row of the page does);
  the hint in amber under the row at 45 under Enhanced only. A moved
  value with DEFAULT lit is not in a still: the self-test reads no
  graphics.json, so only the lever moves the field there.
- **The degree sign draws in both fonts that show it**: Barlow Condensed
  (the rows' labels and the page's figure) and IBM Plex Mono (the mission
  menu's notes, "At the default, 60°"). The client's fonts are its own
  TrueType faces through egui (`ui.rs`), each of whose `cmap` carries
  U+00B0; neither menu uses the original's bitmap font or the HUD's glyph
  atlas.

## Questions

- The radar's view cone stays at the original's 45-degree half-angle (the
  view block's field) whatever the setting; at 60 vertical on 16:9 it
  matches the frame's 91 across. **Answered** (the owner, 2026-11-05): it
  stays as it is. Nothing changed.
- Enhanced at 45 (the dash's displays cut by the frame): **answered** (the
  owner, 2026-11-05): the range stays 45 to 80, with the hint above. Where
  the radar's display is first cut is under *Stills*, for whether 45 is the
  right threshold.
