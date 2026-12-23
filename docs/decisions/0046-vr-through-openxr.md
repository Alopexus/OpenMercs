# ADR 0046: VR through OpenXR, seated in the cockpit, missions first, the head presentation only

- Status: **Proposed**, 2026-10-03, drafted with tasks V6b and V2 of
  the Enhanced world and VR plan
  (stream V). Built so far: the OpenXR session on `wgpu`'s Vulkan device
  (V1, whose colour in each eye the owner saw on the Steam Frame through
  SteamVR), the controllers as a pad (V6) wired to the session with their
  schemes (V6b), the frame loop, the late head pose and the interpolation
  (V2), and the world in each eye on the session's device (V3, section 9).
  The owner flew V3 on the Steam Frame through SteamVR (2026-10-03):
  playable, the stereo right, and the untracked head jarring. **The head
  in the cockpit (V4, section 10) was flown in stage A**, confirming its
  head, clamp and recentre policy. V5 (section 12) is built for review;
  V7 and V8 remain to be built.
- The direction is the owner's (*The owner's answers*, 2026-10-02,
  answers 2 to 7: OpenXR through SteamVR as the target runtime; seated, in
  the cockpit, missions first; a standalone build later, so nothing
  Windows-, SteamVR- or vendor-only; 90 Hz per eye on the RTX 3090; the
  jolts move the cockpit round the head, never the view; the outside
  cameras on the centre display, the player never leaving the seat), and
  his answers to wave 1, 2026-10-03: 8 (be creative with the controllers),
  9 (the runtime may be switched per session) and 14 (`mercs-xr`'s GPU
  dependency is agreed).
- Beside [ADR 0034](0034-game-controllers.md), whose pad seam the
  controllers fill, and [ADR 0045](0045-the-resident-world-renderer.md),
  which VR needs so the world is not staged on the CPU twice a frame.

## Context

**The owner wants the game in a headset**, seated, in the cockpit, missions
first; the shell later, its menus floating as windows over its 3D rooms
(V8). He tests on a Valve Index, a Steam Frame, a Quest Pro, a Quest 2, a
Quest 1, a Pico 4, a Rift S and his own headset through ALVR, and switches
between Virtual Desktop and SteamVR often. **A standalone build is a later
aim**, so nothing may tie the VR code to Windows or to one runtime.

**Nothing in the project drew to a headset.** The client draws one view
through wgpu 26 on Vulkan, its frame loop is `Poll` plus `Fifo` and draws
the last completed simulation step, and the simulation steps at about
182 Hz (5,494 µs, [the simulation clock](../behavior/simulation-clock.md)).
The plan's survey (*What the game gives today*) found the seams: `pad.rs`
for input, the camera's `Placement` for the view, and none for the GPU.

**The original has no VR, and its simulation must not learn of it.**
Replays, checkpoints and the soak fingerprint rest on the simulation
stepping the same inputs to the same state: a desktop flight and a VR
flight of the same inputs have to give the same mission, and a recorded
flight has to replay exactly. The simulation already takes one
presentation input, the effects' viewer (the missile trails spawn within
its reach, `EffectPool::set_viewer`; the original's trail test at
`0x1004E4BA`), and records it in a replay; a head pose fed there would
make a VR flight and a desktop flight of the same controls differ.

**The client has one gamepad seam.** `pad.rs` fills a `PadState` and
everything after it (the bindings in `controls.json`, the menus, the
Command Computer) reads only that ([ADR 0034](0034-game-controllers.md)).

## Decision

### 1. OpenXR only, through SteamVR on the desktop

- **The API is OpenXR**: no OpenVR, no vendor SDK, no Windows-only or
  SteamVR-only call. Input through OpenXR action sets and interaction
  profiles. Instance version 1.0 (`session::API_VERSION`), which every
  runtime the owner flies offers. The Android lines (the loader's
  initialisation, the instance extension) are `cfg`'d and marked.
- **The runtime is the system's active one**, or `XR_RUNTIME_JSON` for one
  process. SteamVR is the target; Virtual Desktop and the others work
  through the same calls. A session may switch the system runtime as needed
  (the owner, answer 9).
- **The Khronos loader is opened at run time** (the `openxr` crate's
  `loaded` feature): `openxr_loader.dll` beside the executable or on `PATH`,
  or the file `MERCS_OPENXR_LOADER` names. No C++ build in the workspace;
  a missing loader is a clean stage-1 error, not a process that will not
  start. An Android build ships the same loader in its package.

### 2. OpenXR creates the Vulkan device, `wgpu` adopts it (V1)

`XR_KHR_vulkan_enable2` (`session/mod.rs`): the runtime creates the
instance and the device from create-infos carrying what `wgpu-hal` would
ask for, names the GPU the headset is driven from, and `wgpu` adopts them
through its hal interop. The runtime adds what it needs, picks the GPU the
headset is on, and it is the path the standalone runtimes take; the
reasons in full are in `mercs_xr::session`'s module docs. The cost is that
`session/vulkan.rs` repeats part of `wgpu-hal`'s device creation and must
follow a `wgpu` upgrade.

### 3. `mercs-xr` is a second crate with a GPU dependency

`crates/mercs-xr` holds the session, its frame loop and the controllers'
action set, with `wgpu`, `ash` and `openxr`. Until it, the client was the
only crate allowed a GPU dependency ([ADR 0015](0015-hardware-rendering.md)
and the architecture test's reason: nothing below the client can reach a
driver, so determinism is provable headless). **Only the client depends on
`mercs-xr`**, so nothing below the client can reach a GPU through it; the
architecture test (`crates/mercs-app/tests/integration/architecture.rs`)
pins both the crate's dependencies and that it has no other dependant.
Agreed by the owner, 2026-10-03 (answer 14).

**Its waits on the GPU end by a deadline** (wave 3, H2), as the client's
do (`hardware::gpu_wait`, H1): `mercs_xr::gpu_wait` bounds the stand-in's
read-backs and the waits before a swapchain's images are destroyed, with
the client's lever (`MERCS_GPU_DEADLINE`, 30 s by default) and its way out
(a line saying what was waited for, then exit status 3). The crate cannot
depend on the client, so it keeps a bound of its own rather than take the
client's in. The stand-in's per-frame `poll(Poll)` does not wait.

### 4. The runtime paces the frame (V2)

`MERCS_VR=1` runs the client's window frames paced by `xrWaitFrame`
(`mercs_xr::session::frame_loop`, `crates/mercs-client/src/vr_frames.rs`).
A frame is: the runtime's events; the wait, which blocks until the runtime
wants the next frame; the simulation's steps for the time since the last
frame, **measured on the runtime's predicted display times**, so the steps
follow the headset's clock; the eyes located; the world composed; the eyes
drawn; `xrEndFrame` with the poses the eyes were drawn for. Until the
session is ready, or after the runtime ends it, the window flies as it does
without a headset. **Off by default**; while off, nothing of it runs.

The window keeps drawing as a mirror. **While the session runs, the
window presents without waiting for its monitor** (V3,
`Hardware::set_present_unpaced`: `wgpu`'s `AutoNoVsync`, the mode
`MERCS_VSYNC=off` picks), so a 60 Hz monitor no longer holds a 90 Hz
headset to 60; the window may tear, which a mirror can afford. Its own
setting comes back when the session stops. V2 only advised
`MERCS_VSYNC=off`; it is no longer needed.

`MERCS_VR=stand-in` runs the same path with no runtime or headset: a timer
for the wait, a scripted head, plain Vulkan for the device. It is how the
loop is tested on a machine without one.

### 5. The head is located late, and is presentation only (V2, V4)

The eyes are located for the frame's predicted display time **just before
the world is composed**, after the steps, the effects' viewer and the
cameras, as late as the frame can ask; the same views go back to the runtime
with the frame, so the compositor reprojects from the pose the image was
drawn for. **They are kept in `vr_frames` and handed to nothing else**: not
the simulation, not its effects viewer (which stays the untracked cockpit
eye, as on the desktop, plan V4), not the replay, not the window's camera.
A VR flight and a desktop flight of the same inputs step identically, and a
replay stays exact. The jolts move the cockpit round the head, never the
head (the owner, answer 7; V4 builds it, section 10); the outside cameras
show on the centre display and the player stays in the seat (V5 and V7
build these).

V3 draws the world in each eye from the located views (section 9). Where
it cannot (the window's device is not the session's, the runtime's eyes
will not fit one frame, the eyes' image format is not the frame's), each
eye shows V2's world-locked horizon (`mercs_xr::session::horizon`): if
the pose drawn and the pose submitted agree, it stays put in the world as
the head turns. On the stand-in the eyes are read back at
`MERCS_VR_SHOT`'s frame and checked: the world against the frame it was
copied from, or the horizon's row against the located pose.

### 6. Frames drawn between the last two steps (V2)

At 90 Hz against 182 the steps per frame beat between one and three, which
judders. **The frame is drawn at `previous + alpha × (current − previous)`**,
`alpha` being how far real time has run into the next step
(`mercs_app::session::Session::interpolation_alpha`, which existed unused).
It moves every Mech's place, heading, body pitch and torso, the world's
actor records, and the client's eased chase heading and glance; the camera
follows. The blended poses are written over the live ones just before the
world is composed and the live ones written back bit for bit after it, so
the simulation, the effects' viewer and the checkpoints see the steps alone
(`crates/mercs-client/src/interpolation.rs`). Not yet moved: projectiles,
effects, thrown parts and moving placements, whose state is private to
`mercs-sim` (stream G's crate), and the walk cycle's key.

**On under VR, off on the desktop by default** (`MERCS_INTERPOLATE=1|0`
either way), so a desktop frame and a replay are drawn as before. It is a
departure from the original, which draws the state of a whole tick:
[divergences](../divergences-from-the-original.md), *Frames drawn between
two steps*.

### 7. The controllers are a pad (V6, V6b)

- **One action set**, `gamepad` (`input/actions.rs`): one action per pad
  control, and one for each control a VR controller has that a pad has not
  (the grips, the Steam Frame's shoulder buttons, the Index's trackpad
  presses). SteamVR's binding screen lists them by those names.
- **Suggested bindings per interaction profile** (`input/profiles.rs`) for
  every controller the owner has, each path checked by a test against the
  Khronos registry (the Frame's against Valve's published table), and the
  simple controller as the fallback. A table is suggested only where the
  instance knows its profile; a table the runtime refuses is reported and
  the rest still serve (`session/controllers.rs`).
- **A scheme turns a controller's controls into the pad's sixteen
  buttons** (`input/scheme.rs`), per family of controllers, as data: plain
  binds, chords (two face buttons together are View) and one overlay (a
  control held makes the left stick a D-pad). Three schemes, `grip` (the
  default: the left grip raises the overlay), `stick-click` and `pad`
  (each control to its namesake), so they can be tried in flight; the owner
  asked for exactly that (answer 8: "be creative, I will play with it").
  The Steam Frame's map is the owner's: its shoulders the bumpers, its
  D-pad the D-pad. The tables, the reach of each, and what to try are in
  [vr-controllers.md](../vr-controllers.md).
- **Nothing in `mercs-xr` decides what a button does in the game.** The
  pad's layout and the player's `controls.json` do, through
  `pad_bindings.rs`, for a pad and the controllers alike. No key moves; the
  original's keys for every pad action the schemes reach are recorded in
  [vr-controllers.md](../vr-controllers.md), as the keybind register asks.
- **The session is read once a frame** at `pad::poll`'s seam:
  `SessionReader` syncs the set, reads every action, and reads disconnected
  while the session is not focused. It reads only while the frame loop has
  the session running (`OpenXrLoop::attach_controllers` gates it on the
  loop's state), so no action call is made before `xrBeginSession` or
  after `xrEndSession`.
- **A VR flight installs them** as its session is created
  (`vr_frames.rs`: `pad::set_second_source` over `pad::XrPad`, the tables
  taken or refused logged) and takes them away before the session goes.
  The stand-in has none. **An XR session with the input focus counts as
  the window's focus** for the pad and the rumble, since in the headset
  the window is seldom in front.

### 8. Missions first, seated

The first VR pass is missions, seated, in the cockpit (the owner, answer
4), at the runtime's recommended size per eye, against 90 Hz on the RTX 3090
(answer 3). The shell stays on the desktop until V8.

### 9. Stereo: each eye drawn through F5, on one device (V3)

- **One device.** With `MERCS_VR` on, the session starts as the flight's
  window is attached, before the window's hardware device, and that device
  is opened on the session's (`VrFrames::window_device`,
  `Hardware::open_on`): the Vulkan instance and device OpenXR created
  (or the stand-in's), the window's surface made on that instance. A VR
  flight has one Vulkan device where V2's had two. The session's device
  asks for what the client's own asks (`DeviceRequest::optional_features`:
  the profile's GPU timers where the GPU has them; and since wave 3, H2,
  `DeviceRequest::adapter_buffer_limits`: the adapter's own ceilings on a
  buffer and a storage binding, as W4 raised the window's, so the remade
  world assets are held in the headset rather than falling back to the
  originals at `wgpu`'s 256 MB default). If the window cannot
  draw on it, the window opens its own and the eyes show the horizon. With
  VR off, nothing of this runs: the window opens its device as before.
- **The frame is the two eyes side by side** while the session runs
  (`VrFrames::eye_frame`): each at the runtime's recommended size
  (`Pacer::eye_extent`), so the frame is `2 × width` by `height`
  (`Hardware::resize_frame`; the window's surface keeps its own size,
  `Hardware::resize_surface`). Back to the window's size when the session
  stops.
- **The eyes' views** (`VrFrames::eye_views`): the located eyes placed in
  the cockpit by F5's `views::eye_views`, against the head
  `views::Pose::between` the two eyes, each in its half of the frame
  (`views::side_by_side`). **The head is presentation only**: each view's
  eye is the untracked cockpit eye moved by that eye's offset from the
  head, and turned by its orientation against the head's; the simulation,
  the effects viewer and the gather's frame eye never see the pose. **V4
  replaces this composition** with the tracked head (section 10): each eye
  against a recentred reference, so the head turns the view within the
  cockpit and the world stays put.
- **Composed once, through F5** (`compose_hardware_views`, ADR 0045,
  section 7): the world, the remade Mechs, the cockpit interior and the
  dash's screens drawn for each eye's view into its rectangle; the HUD's
  tail once over the whole frame.
- **Copied into the eyes' image** (`VrFrames::end`): each eye's rectangle
  of the finished frame copied into its layer of the swapchain image
  (`Hardware::copy_view`), byte for byte, and each layer then left as a
  colour target, the layout OpenXR wants an image released in. The
  swapchain is made with `TRANSFER_DST` for it, and its format is **8-bit
  sRGB RGBA where the runtime offers it** (`choose_format`): the frame's
  own layout, its bytes the picture as displayed, which an sRGB image
  takes as they are. A runtime that offers only BGRA gets the horizon, said
  once (a swizzling blit would serve it; none of the owner's runtimes is
  known to need one).
- **The window mirrors the frame**: both eyes side by side, fitted to the
  window with their aspect kept (`hardware::mirror`), and presented
  without waiting for the monitor (section 4). A frame the window's own
  size reaches it texel for texel, as ever. For a recorded flight
  (2026-11-02, the owner's demo videos) `MERCS_VR_MIRROR=left` or `right`
  shows one eye filling the window instead: the largest rectangle of the
  window's shape inside that eye, centred on the point it looks straight
  ahead at (where its field's tangents are 0, so an off-axis eye's crop is
  not the rectangle's middle) and moved in where it would leave the eye,
  at the eye's own resolution. The same pass draws it, the whole frame
  placed so only the crop lands in the window (`mirror::placed`); the
  headset menu's pointer maps back through the same placing.
- **What the headset shows of the HUD**: the HUD is laid over the two
  eyes' frame as over one wide window, so its left elements (the status
  block) are in the left eye only, its right elements (the weapons list)
  in the right, and the compass is split across the seam; its marks placed
  by the projection (the reticle, the lead, the target's box) are placed by
  the left eye's projection over the whole frame, so they fall near the
  seam rather than on the aim. The heat's red edge darkens the pair's outer
  edges, not each eye's. **It is not usable in the headset**: V5 floats it.
  **So it is off in the headset** until then (the owner's answer 11 to wave
  2; built in V4): while the eyes take the frame the HUD is not drawn over
  it, and the window's mirror shows the eyes clean too; `MERCS_VR_HUD=on`
  lays it over them as V3 did. `MERCS_HUD=off` leaves the eyes clean
  anywhere; the cockpit's own screens still draw. The mission menu is laid
  over the frame too, and the mouse does
  not reach it in the window (its pointer is the window's, the menu the
  frame's); the keys and the pad do.
- **Measured** on the stand-in (`vr_frames`' tests, *Verification*): each
  eye's image is its rectangle of the frame in every pixel, and each eye
  is a single-view render of its camera within F5's tolerance.

### 10. The head in the cockpit, tracked and world-locked (V4)

The owner's first headset flight (V3, the Steam Frame) was playable and
jarring: V3 divided the head's own orientation back out of each eye, so
the whole view turned with the head and nothing stayed put
(`crates/mercs-client/src/vr_head.rs` holds what replaces it).

- **The reference.** The head's located pose in the session's seated
  (`LOCAL`) space when it was last recentred: its place, and **its heading
  alone**, so gravity stays down whatever the head's pitch and roll then
  (`vr_head::reference_of`). Each eye's located pose is taken against it
  (`vr_head::compose`): its turn turns the eye **within the cockpit's own
  frame**, its place moves the eye, metres to world units at 100 a metre
  as `views` scales them. Turn the head and the cockpit's side comes into
  view; look down and the dash does; the world stays where it is.
- **The cockpit's own frame** is the desktop camera's
  (`Client::head_frames`): the torso's facing at the untracked cockpit eye,
  with the world's up. A frame's eye, `Client::placement`'s, stays the
  simulation's effects viewer and the gather's apex; every view is that eye
  plus an offset carried as a small vector, never two world points
  subtracted. Out of the cockpit (the outside cameras, a review or an
  inspection camera) the frame is that camera's, the head turning within
  it.
- **A full orientation.** `camera::Placement` gains an up vector
  (`Placement::oriented`, `Placement::up`; forward still stored, never
  derived); every existing camera keeps the world's up, so its view matrix
  is the one it was, to the bit. A headset's eye rolls: each view carries
  its up (`views::View::up`) into the view matrix.
- **The glance and free look under VR** (`MERCS_VR_GLANCE`): `replace`,
  the default, leaves them out of the cockpit's frame and the head does
  the looking; `add` turns the frame by them with the head on top. The
  choice is the owner's (*Open questions*).
- **The lean is held inside the cockpit** (replaced by
  [ADR 0333](0333-the-view-in-a-headset-darkens-at-a-wall-not-before-it.md),
  2026-12-23, with the first pose and the recentre's place below)
  (`vr_head::LeanVolume`): a box
  about the eye in the cockpit's own axes, **measured from the remade
  cockpit's package** when the flight first draws it (`LeanVolume::measure`:
  grown from the eye a 5 mm step at a time on each side while the box,
  10 cm larger each way, meets none of the package's triangles, the glass
  included; 36 ms for the Catapult's 69,096). The head's middle is clamped
  into it and both eyes moved by as much. **The Catapult's**: 42.5 cm to
  the left, 38 to the right, 30 up, 21 down, 30 ahead, 20 back. So the head
  keeps 10 cm (`HEAD_CLEARANCE`) from the canopy, the seat and the dash, and
  each eye, 3.2 cm off the middle, keeps 6.8. A cockpit with no remade
  interior (the archive's shell) is not measured and its lean is free.
  `MERCS_VR_LEAN=free` lifts the clamp.
- **The near plane.** A headset's eye draws the cockpit's pass with a near
  distance of 2 cm (`VR_COCKPIT_NEAR`), where the desktop keeps the
  original's 8: a point 6.8 cm from an eye is at least 2.9 cm deep within
  65 degrees of its axis, wider than any of the owner's headsets' corners,
  so nothing the clamp lets an eye come near is cut. The pass has its own
  sliver of the depth range, so the world's depth is untouched.
- **Recentre** (`vr_head::Recentre`): at the session's first located pose;
  on the runtime's own recentre (`XrEventDataReferenceSpaceChangePending`
  for `LOCAL`, `Pacer::take_reference_change`); on **keypad 5**
  (`vr_head::RECENTRE_KEY`; free in this client, and in the original's
  `INPUTW.MAP` the pilot's look and the torso set straight, which keeps its
  sense; in [divergences](../divergences-from-the-original.md)'s key
  table); and on the controllers' **`recentre` action**, added to the
  action set and **unbound by default** (`profiles::Gap::Unbound`): the
  runtime's binding screen lists it, and a scheme may give it a control
  (`scheme::Layout::recentre`, none yet; the Frame's right grip is the
  owner's call with the schemes' revisit). The key and the action ask on
  their press (`vr_head::request_recentre`); the recentre happens at the
  next located pose.
- **The jolts move the cockpit round the head, never the view** (the
  owner's rule, answer 7; plan V7, built here because the head's
  composition decides it). Each eye carries **two frames**
  (`views::View::cockpit`, an `Aim`): the world is seen from the still
  cockpit eye, the jolt left out; the cockpit's pass (the interior, the
  dash, the canopy, the archive's shell) and the player's own remade body
  are drawn from the desktop's jolted camera, the head on both. So the
  cockpit is thrown exactly as the desktop shows it, and the world's
  direction does not move. `MERCS_VR_JOLT=view` puts the jolt on the view,
  the desktop's way.
- **The walk's bob** already bounces the cockpit about a smooth eye on the
  desktop (`Client::eye_bob`, the owner's call of 2026-09-30), so under VR
  it is the same rule as the jolt's with nothing to add.
  `MERCS_VR_BOB=eye` moves the eye with the cockpit instead, so the world
  bobs. A question for the owner.
- **Presentation only.** Nothing of the head reaches the simulation, its
  effects viewer, a replay or a checkpoint; with VR off nothing of it runs
  and the desktop's frames are the base build's in every pixel.
- **The gather** encloses every view (`views::enclosing_frustum`, F5): a
  view more than a right angle off the frame's forward widens it to nearly
  a half-space, which a head turned 90 degrees or looking over a shoulder
  reaches. Its cost is measured (*Verification*).
- **The stand-in's head is scripted** (`MERCS_VR_HEAD`): V2's swing by
  default, `still`, `tour` (ahead, 45 and 90 degrees left, 35 down, a 15 cm
  lean, a 20 degree roll, 90 right leaning 10 cm left, two seconds each) or
  `pose:<yaw>,<pitch>,<roll>[,<x>,<y>,<z>]`.

### 11. Still to decide, as the plan builds them

- **V5** is implemented in section 12; headset review remains for the
  canopy panel, scene-depth aim, menu and satellite-map window.
- **V7**: comfort (a turning vignette, outside views on the centre
  display; the jolts' rule is built, section 10).
- **V8**: the shell in the headset.

## Levers

| Set this | To get |
| --- | --- |
| `MERCS_VR=1\|on\|openxr` | the client's flight paced by an OpenXR session; off by default |
| `MERCS_VR=stand-in` | the same path with no runtime or headset |
| `MERCS_VR_SECONDS=<s>` | after that many seconds of frames shown, end the session and leave the flight |
| `MERCS_VR_MIRROR=left\|right\|both` | the window shows that eye alone, cropped to the window about where it looks ahead; both fitted side by side by default |
| `MERCS_VR_RATE=<hz>` | the stand-in's rate; 90 by default |
| `MERCS_VR_EYE=<width>x<height>` | the stand-in's eye size; 512 square by default (a headset's, say `2016x2240`, for its frame cost) |
| `MERCS_VR_SHOT=<frame>` | the stand-in's eyes written to `MERCS_RENDER_OUT` at that frame, each checked against its rectangle of the frame (or the horizon measured) |
| `MERCS_INTERPOLATE=1\|0` | frames drawn between two steps; on under VR, off on the desktop by default |
| `MERCS_VSYNC=off` | the window's present never waits for its monitor; under VR it does not while the session runs, whatever this says |
| `MERCS_HUD=off` | no HUD on desktop or in VR; mission menu remains usable |
| `MERCS_VR_SCHEME=grip\|stick-click\|pad` | the controllers' scheme; `grip` by default |
| `MERCS_VR_CHORD_MS=10..250` | how close together a chord's buttons must go down; 60 by default |
| `MERCS_OPENXR_LOADER=<path>` | the OpenXR loader to open, in place of the platform's search |
| `XR_RUNTIME_JSON=<path>` | the standard OpenXR override of the active runtime, for one process |
| `MERCS_VR_GLANCE=replace\|add` | under VR the head replaces the glance and free look in the cockpit's frame (`replace`, the default) or adds to them (section 10) |
| `MERCS_VR_JOLT=cockpit\|view` | under VR a jolt throws the cockpit round the head (`cockpit`, the default, the owner's rule) or the view, as on the desktop |
| `MERCS_VR_BOB=cockpit\|eye` | under VR the walk's bob bounces the cockpit about a smooth eye (`cockpit`, the default, the desktop's) or the eye with it |
| `MERCS_VR_LEAN=clamp\|free` | the head's lean held inside the cockpit's measured volume (`clamp`, the default) or not |
| `MERCS_VR_RECENTRE_ON_RESUME=on\|off` | the head recentred when the mission menu that paused closes and when the headset is put back on (`on`, the default) or not (ADR 0333) |
| `MERCS_VR_HUD=off\|on` | V5 canopy HUD and scene-depth reticle, on by default; off keeps the floating menu usable |
| `MERCS_VR_HUD_ANCHOR=head\|cockpit` | the status HUD placed in the head's axes (`head`, the default, N06) or on the cockpit as V5 placed it (section 15) |
| `MERCS_VR_HUD_DISTANCE=<metres>` | the status HUD's distance ahead, over the saved setting (2 by default; held within 0.5 to 10) |
| `MERCS_VR_HUD_SIZE=<degrees>` | the status HUD's width across, over the saved setting (55 by default since N15, 80 under the cockpit anchor; held within 20 to 100; section 17) |
| `MERCS_VR_HUD_DASH=hide\|keep` | the status HUD faded out on a glance down at the dash and back on looking up (`hide`, also `on`), or kept (`keep`, also `off`), over the saved setting; hidden by default since B5, against the dash's edge where the head looks, the centre alone in a layout (sections 17 and 20) |
| `MERCS_VR_HUD_LAYOUT=pilot\|helmet\|horizon\|cockpit\|single` | the status HUD's elements laid out for a headset (sections 18 and 20): the compass fixed in the cockpit over the reticle and the panels as `horizon`'s (`pilot`, the default since B5; since B7 the owner's placement, section 22); the compass upright and the panels beside the brackets, head-locked (`helmet`); the compass and panels held at one height against the horizon (`horizon`); the panels fixed in the cockpit (`cockpit`); or N06's single plane (`single`); over the saved setting |
| `MERCS_VR_HUD_LEAN=owner\|on\|corner\|off` | the panels in a layout leaned as the owner's placement gives them (`owner`, the default since B7, section 22; a layout with no placement leans as `on`), as the desktop's fitted planes are, read for where the layout places them (`on`, B6's, section 21), as B5 read them at the desktop's corners (`corner`), or flat facing the eye as N20 drew them (`off`, the control; section 20) |
| `MERCS_VR_HUD_PLACEMENT=<file>` | a `vr-hud-placement/1` file (the HUD placer's export) for the pilot's layout, over the owner's approved placement compiled in; a file that does not read is said and the approved one stays (section 22) |
| `MERCS_VR_COMPASS_PITCH=<degrees>` | the compass's height over the reticle's rest (`pilot`) or the horizon (`horizon`, `cockpit`), over the saved setting (20 by default since B7) and a placement file's; held within 12 to 30 (sections 21 and 22) |
| `MERCS_VR_HUD_LIFT=<degrees>` | fixed in the cockpit, how far the weapons table and the own Mech's card stand over the pilot's places (8 by default, clear of the Catapult's displays; 0 to 20; section 24) |
| `MERCS_VR_HUD_CONSOLE_LIFT=<degrees>` | fixed in the cockpit, how far the Quiet cockpit's console (speed bar, radar, heat bar) stands over the pilot's place (9 by default since B11, its foot on the centre display's bezel; 11.5, B10's, clears it; 0 to 20; sections 25 and 26) |
| `MERCS_VR_HUD_CONSOLE_TILT=<degrees>` | fixed in the cockpit, how far the Quiet cockpit's console's face tilts up, its top away from the eye, about its foot (40 by default since B12, his flown value; 24 was B11's; 16 is the placement's, the control; 0 to 60; sections 26 and 27) |
| `MERCS_VR_CLASSIC_HUD=cockpit\|horizon\|off` | Classic's HUD on one plane fixed in the cockpit (the default) or held to the horizon, over the saved setting; `off` draws the aim cross alone (section 24) |
| `MERCS_VR_CLASSIC_PANES=on\|off` | the panes' pictures (the target's, a camera pane's) rendered into Classic's plane (`on`, the default since B10) or left out, as B9 drew it (section 25) |
| `MERCS_VR_HEAD=swing\|still\|tour\|sway\|nod\|roam\|glance:<yaw>\|pose:<yaw>,<pitch>,<roll>[,<x>,<y>,<z>]` | the stand-in's head: V2's swing by default, held still, a tour of V4's poses, N07's slow 5 cm and 3 degree sway, N15's nod to 35 degrees down and back every 6 s, N20's `roam` (turned 45 each way, pitched 30 down and rolled 20 each way, smoothly, every 12 s), B5's `glance` (level for 2 s, turned to the yaw, left positive, over 1 s, held 2 s, then the nod at that yaw), or one pose (degrees, metres) |
| `MERCS_VR_TRACE=<file>` | one CSV row a VR frame: its pacing, the runtime's raw views and flags, each stage of their placing, and the simulation's steps (section 14); since B7 each frame's interval split into the event loop, the controller read, the runtime's wait and the rest, with the page faults over it, and a stall over 100 ms named in the log (section 22); since B10 the tail (after the frame is handed back) split by phase, the thread's CPU time over it, and the machine's free memory and commit (section 25); since B11 the rows written by a thread of their own, never waited for, and the rows dropped and the frames written without their GPU timings counted in its last line (section 26); off by default |
| `MERCS_VR_TRACE_WRITER=thread\|inline` | the trace's rows written by a thread of their own (`thread`, the default since B11) or on the window's thread, as before (`inline`, the control; section 26) |
| `MERCS_GPU_TIMERS=parts\|frame\|off` | per-pass GPU timers in the flight's own loop, read back without waiting, each row split by eye in a stereo frame, into the VR trace and a log line every 5 s (section 16); off by default |
| `MERCS_DRAPE_LOCAL=off` | the Mechs' draped shadows ask the whole support, as before N08 (section 16); on by default, the same heights |
| `MERCS_VR_HUD_ONCE=off` | the headset's status HUD laid out per eye, as before N08 (section 16); on by default, the same pixels |
| keypad 5 | recentre the head (V4), at its upright place (ADR 0333); without a headset nothing |

## Consequences

- **A VR flight has one Vulkan device**, the session's (V3); the window's
  surface is made on its instance. If the runtime ends the session, the
  window flies on, on the same device (the window's hardware device holds
  its own share of it), with its own frame size and present again.
- **The frame is the two eyes'** while the session runs, so the window
  shows both eyes fitted, the mission menu and the HUD laid over both
  (section 9); the window's own size returns when the session stops.
- **The two eyes side by side must fit one texture**: at `wgpu`'s default
  limit, 8,192 texels across, so up to 4,096 an eye. A runtime asking for
  more (a high supersampling setting) gets the horizon, said once.
- **What a VR frame costs** (`vr_frames`' `a_stand_in_vr_frame_costs`,
  under load, interleaved in one process): see
  [docs/perf/world-renderer.md](../perf/world-renderer.md), *V3*.
- `MERCS_VR` off and `MERCS_INTERPOLATE` unset leave the window's frame as
  it was: the stepping is the client's own, and the swap does nothing. V3
  keeps it so: the device is opened as before, the frame is the window's,
  its present follows its setting, and self-test frames are the base
  build's in every pixel.
- A frame slower than the runtime's period makes the runtime wait a period
  more (a runtime with motion smoothing then runs the application at half
  its rate); the client's VR report says how long frames waited and how
  many a second reached the runtime. The Enhanced cockpit's CPU phase
  (handover, *Performance*) is the frame's cost, and the larger VR risk.
- **A chord costs its buttons 60 ms.** Under `grip` and `stick-click` a
  face button on a controller without View waits for its partner before it
  counts alone, the jets on A included. A quick tap still counts, and a
  button whose partner is already held counts at once. The window is a
  lever, for the owner's flights.
- **Under `grip` the left grip is no bumper** on Touch and the Index: the
  fourth fire group is the left grip and trigger together. `stick-click`
  keeps the grips as the bumpers at the price of L3's full stop coming on
  the release.
- **One `wgpu` upgrade touches two crates**, the client and `mercs-xr`
  (section 2's device creation).
- **No headset run in the test suite.** Everything that can be tested
  without a runtime is (*Verification*). Creating the actions on a live
  instance and reading them, and the frame loop on a real runtime, are
  checked in the headset: `xr_clear --controllers` and a VR flight.

## Verification

- `mercs-xr`: the loop's lifecycle rule, the stand-in head, the eye views'
  round trip through OpenXR's types, the horizon's row; the action set,
  every table's paths and types, which tables an instance suggests, the
  schemes (with a search of every gesture two hands can make); `xr_clear`
  on the loop, the stand-in bridge reading back each eye's colour.
- The client: an archive test steps a mission through the interpolation's
  stepping and plainly, the two hashing alike; the blended poses draw a
  different frame; restored, the state hashes and draws as before. The
  controllers' seam end to end through a scripted reader.
- A stand-in VR flight of the standard run's recording in the window: every
  checkpoint matched, the horizon drawn at the located pose's row, and the
  horizontal eye motion's frame-to-frame change in speed down from 3.8% to
  0.1% on the straight walk.
- **V3** (`vr_frames`' `eye_tests`, archive and GPU):
  `the_stand_ins_eyes_are_each_eye_drawn_alone` flies `sig2scn1` from the
  remade Catapult's cockpit on the stand-in at 2016×2240 an eye, its device
  shared with a hardware device as a flight shares the session's, under
  both presets and both world renderers. Each eye's image in the stand-in
  is its rectangle of the frame in every pixel, the HUD included; with the
  HUD off, each is the eye drawn alone in its rectangle in every pixel, and
  a single-view render of its camera in a frame of its own within F5's
  tolerance (50 pixels in 100,000, 8 by more than two levels: the left eye
  in every pixel, the right within 483 to 2,096 of its 4,515,840, F5's
  viewport offset). The stand-in's head is read at rest, not by the clock:
  a turned head changes the eyes' views only by their rounding, and in a
  third of its poses that rounding moved a 140-pixel edge in the right eye
  across pixel centres, 142 pixels far against the 8 allowed, so the test
  passed or failed by how long its set-up took. The interior is drawn and
  the dash's screens are in
  view; the two eyes differ (the control). `hardware::mirror`'s test draws
  a frame fitted into a window of another size. A stand-in VR flight of the
  standard run's recording in the window: every checkpoint matched, the
  eyes checked against the frame at `MERCS_VR_SHOT`.
- **V4** (`vr_head`'s tests, `vr_frames`' `eye_tests`):
  - *The world stays put* (`the_world_stays_put_as_the_head_turns`,
    archive and GPU, both presets and both world renderers, 2016×2240 an
    eye, the HUD off): the stand-in's head held ahead, turned 45 and 90
    degrees left, pitched 35 down, leaned 15 cm forward and 5 down, rolled
    20 right, and turned 90 right leaning 10 left. Each eye's image is its
    own camera drawn alone in its rectangle in every pixel, and a
    world-locked camera built apart from `vr_head` (the cockpit's still
    frame turned by rotation matrices where `vr_head` composes
    quaternions) drawn alone at the origin within rounding: the two
    cameras within 6×10⁻⁶ degrees and 10⁻⁶ units of each other, at most
    3,049 of 4,515,840 pixels by more than two levels (the dash's glyphs,
    looking down) and 44,715 at all. The control: V3's composition turns
    the 45 and 90 degree eyes not at all, where V4's differ from the eye
    ahead in 98 to 99% of the pixels. No step runs between poses.
    `vr_head::tests::the_world_stays_put_as_the_head_turns` checks the same
    without a device: a kilometre-off point's direction from each eye is
    the head's turn undone, for six poses.
  - *The lean* (`the_lean_is_held_inside_the_catapults_cockpit`, archive):
    leans of 40 to 60 cm each way, at three headings, are each held to the
    Catapult's volume (30 cm ahead, 20 back, 38 right, 42.5 left, 30 up,
    21 down), and each eye is then 6.8 cm clear of every one of the
    package's triangles; `vr_head`'s tests measure a box room's volume to
    the step, hold a lean in a cockpit facing another way, and move a dash
    point 0.047 of the half-field against a kilometre-off point's 0.00004
    for a 15 cm lean (parallax).
  - *The jolt* (`a_jolt_throws_the_cockpit_not_the_world`, archive and
    GPU, both world renderers): an Enhanced side hit held 30 ticks in.
    The eyes' world views turn 0 degrees and move 0 units; the cockpit's
    aim turns 3.36 degrees. With the cockpit shown the frame differs in
    1,749,186 of 4,515,840 pixels by more than two levels; with it hidden
    in 1 (CPU world) and 0 (GPU world), the frame's eye having moved with
    the jolt and the view's offset back by as much (193,000 to 223,000
    pixels round a level or two). The control, `MERCS_VR_JOLT=view`: the
    view turns 3.36 degrees and 4,171,413 pixels move.
  - *Recentre* (`every_trigger_recentres_the_head`, a device, no archive):
    each trigger recentres once (the first pose, the runtime's announced
    change, the key's ask, the action's ask), a head held where it was
    recentred looks along the cockpit's frame, one turned since looks that
    far off it; `pad`'s `the_recentre_action_asks_once_a_press` asks once a
    press under every scheme, pressing no pad button.
  - *Nothing reaches the simulation*: the standard run's eleven recordings
    (three presets, both ground-detail states, three maps) replayed in the
    window on the stand-in with its head touring the cockpit
    (`MERCS_VR_HEAD=tour`, 512² an eye, GPU world), every one of the 70
    checkpoints matched in each; with VR off, the self-test's frames are
    the base build's in every pixel under both presets and world renderers.
  - *A turned head's cost* (`a_turned_head_costs`, under load,
    interleaved; [world-renderer.md](../perf/world-renderer.md), *V4*): at
    2016×2240 an eye the CPU's frame with the head turned 90 degrees is
    0.67 to 0.78 of the frame looking ahead (5.6 against 7.1 ms Enhanced,
    GPU world), the gather keeping 86 objects against 57; inside the
    11.1 ms budget. The GPU's share wants a quiet window.
- At review: the owner's runs on the Steam Frame, `xr_clear --controllers`
  and a VR flight with a scheme; V3's world in each eye, its scale and
  stereo, and the window's rate under the headset's; V4's head in the
  cockpit.

## Alternatives not taken

- **OpenVR, or a vendor SDK**: SteamVR-only or headset-only, and no
  standalone path.
- **`wgpu` creating the device and OpenXR told** (`XR_KHR_vulkan_enable`):
  the application parses extension strings, cannot learn of required
  features, and may land on another GPU (V1).
- **`XR_EXT_dpad_binding` for the D-pad**: the runtime turns a stick or a
  trackpad into four D-pad paths at the binding, always. It cannot be held
  back while a stick walks the Mech, needs a second action set to layer it,
  and is not offered by every runtime the owner flies; the overlay does the
  same in a few lines the tests can reach.
- **Mapping each controller to a fixed pad with buttons left out**
  (V6's map, kept as `pad`): it leaves Touch without View or a D-pad, so
  the second layer and the Command Computer out of reach.

## Open questions

1. The window under VR: V3 mirrors the frame, both eyes side by side fitted
   to the window, presented without waiting for the monitor. Keep that, or
   show one eye, the desktop's own camera (a second world composed, about
   one eye's cost again), or nothing?
2. The interpolation on the desktop: off by default, as built, or on under
   Enhanced presentation once flown?
3. Which scheme is the default, and the chord window, after the owner's
   flights of each controller ([vr-controllers.md](../vr-controllers.md),
   *What to try*).
4. On the Index, Menu on the left trackpad and View on the right, or the
   other way round.
5. The Steam Frame's right grip is spare under every scheme.
6. Shipping the Khronos loader beside the executable (V1's question 9; the
   owner's answer covered the runtime, not the loader).
7. ~~Until V5 floats the HUD: keep it over the eyes, or off in the
   headset?~~ Answered (wave 2, answer 11): off in the headset; built in
   V4 (`MERCS_VR_HUD=on` puts V3's back).
8. **The glance and free look under VR** (V4): the head replaces them
   (`MERCS_VR_GLANCE=replace`, the default as built: the keypad's glance
   and `C`'s free look then turn nothing in the headset), or they turn the
   cockpit's frame with the head on top (`add`)?
9. **The walk's bob under VR** (V4): the cockpit bounces about a smooth
   eye, the desktop's way and the jolt's rule (the default as built), or
   the eye bounces with it and the world bobs (`MERCS_VR_BOB=eye`)?
10. **Past the cockpit's walls** (V4): the head is clamped 10 cm inside
    them, so a lean past a wall stops the view while the head goes on. A
    fade to black past the wall (the common alternative, kinder to some
    stomachs) would be V7's, with the vignette. Clamp, fade, or both?
11. **A control for the recentre** (V4): keypad 5 and the runtime's own
    recentre serve today, and the `recentre` action is unbound. The Steam
    Frame's right grip (question 5), or another control per scheme?

### 12. V5: the canopy HUD, scene-depth aim and floating mission menu

Proposed, 2026-10-04. The owner requested a floating Enhanced HUD and retained
Active instruments on the physical dash. VR's tail now draws the existing
Enhanced vector instruments through a cockpit-anchored plane, 2.0 metres from
the untracked eye, 80 degrees wide (1280 by 1080 logical pixels). The menu is
a separate cached surface at 1.5 metres, 60 degrees wide. The side tables have
their own row below the compass; the Active weapon table clears the heat readout.
These are initial review distances, not recovered constants or headset approval.

The reticle is separate from the canopy. `presentation_aim_ray` reads the
simulation's existing aim origin, direction and nearest collider/ground hit,
without stepping it or materialising terrain. Each eye projects that point
through its own off-axis lens and tracked pose. A ray with no hit is displayed
1500 metres along its direction, near infinity; this fallback never enters
weapon convergence. The existing desktop reticle remains unchanged.

The canopy reuses the vector canvas and composes its element homographies
with each eye's plane projection. Each instance is clipped to its eye; an
instance crossing the 5 cm near plane is omitted to prevent inversion at the
eye. The menu shader intersects the same plane and rejects points behind the
eye, nearer than 5 cm, or outside its logical rectangle. Panels are readable
virtual overlays, not world surfaces occluded by the canopy model. Headset
comfort and legibility need the owner's flight.

`MERCS_VR_HUD=on` is now the VR default; `off` hides canopy and reticle while
keeping the mission menu usable. The existing Active/Quiet placement and
per-element policy still decides what remains on the physical dash. Classic
VR gets the scene-depth reticle; the floating Enhanced instrument design
requires the existing Enhanced HUD switch. No recovered Classic routine or
desktop composition changes. Head tracking still replaces glance/free look;
keypad 5 and the runtime recentre remain, with no new controller binding.

The mission menu remains its existing keyboard/controller model. Mouse
positions invert the last drawn eye's plane through the actual mirror fit;
points outside the panel do not hover or click a row. A small white pointer
is projected into both eyes. The world is visible around the window.

V7's seam is `vr_hud::Plane` and the VR-only tail after `compose_world_views`;
`Hardware::vr_panel` takes a cached premultiplied surface and inverse eye
homography. V7 can add comfort masks and camera feeds without touching the
simulation. Outside-camera policy remains V7's responsibility.

Verification is recorded in earlier test records. The owner launcher
accepts `-Vr on` or `-Vr stand-in` with `-Mode Flight`, pins all VR policy
switches, bounds the process, and requires the log to confirm world-in-eyes
and V5 composition. A self-test is not silently treated as a VR flight.

The satellite-map control also uses a floating 1024 by 576 surface, reusing
`compose_map` through the existing software device. It refreshes at a new
simulation tick or map zoom; a paused, unchanged map reuses its upload while
head motion changes only projection. Opening the menu temporarily replaces
the map window; closing the map restores the ordinary cockpit HUD. V5's
stand-in test requires that restored frame to match the pre-map RGB pixels.

### 13. VR comfort and seated camera feeds (V7)

The owner's stage-A decisions D1-D3 remain in force: the head replaces
cockpit glance/free look, the measured head clamp stays, and SteamVR owns
controller recentre. Keypad 5 remains; no new grip/controller binding is
added. This is VR presentation policy, not a recovered original behaviour.
The prior recovery is in `docs/behavior/external-camera.md`; its outside,
free and ordnance camera updates and return rules remain unchanged.

`MERCS_VR_FADE=on|off` defaults on. *What darkens the view since 2026-12-23 is
[ADR 0333](0333-the-view-in-a-headset-darkens-at-a-wall-not-before-it.md)'s; the
fade's own curve below stands.* The clamp's distance from the physical,
unclamped head to the held position drives a smoothstep black fade: zero
at the measured boundary, half at 5 cm beyond it, full at 10 cm. Both eyes
use the same strength, including the HUD/menu. Returning to the safe volume
fully restores the image without a temporal latch. Archive cockpits still
have no fabricated volume, so no measured boundary fade there; the existing
`MERCS_VR_LEAN=free` diagnostic disables both the clamp and its fade.

`MERCS_VR_VIGNETTE=on|off` defaults off. Cockpit heading speed, excluding
physical head rotation, drives a circular peripheral mask. It starts at
10 degrees/second, reaches full strength at 75, enters over an 80 ms time
constant and releases over 200 ms. The central half-radius remains clear.
These are reviewable comfort parameters of this project, not recovered
constants; comfort and field coverage remain for the owner's headset flight.
The mask is a cached 128-square premultiplied alpha surface composed through
V5's panel seam, once per eye, with no readback or new GPU waits.

With eyes active, the selected outside/free/ordnance camera renders through
the full world renderer into the centre dash display's atlas rectangle;
the headset's world and cockpit continue to use the cockpit head frames.
The override is scoped to composition. Instrument page selections are not
changed; the overwritten centre texture is invalidated so it redraws on
exit even if simulation time is paused. A cockpit without a remade centre
display uses a centred 1.5 m virtual panel through V5's compositor, with
no invented cockpit geometry or measured volume; its headset stays seated.
Simulation camera state, effects viewer, weapon aim, inputs, replay records,
and the desktop rendering path stay unchanged. Bob and jolts keep V4's
approved cockpit-around-steady-view defaults.

Functional verification and known limitations are recorded in the V7 worker
report. No stand-in evidence establishes headset comfort or controller
usability, and no performance figure is inferred from functional runs.

### 14. The frame trace and the tracked view's arithmetic (N07)

The owner flew wave 3 on a Steam Frame (SteamVR 2.17.10 through OpenXR,
2364x2364 an eye at 90 Hz) and reported the head tracking as jittery, "like
it's shifting between positions as integers". That is his impression, not
a diagnosis. Four causes predict it, and they call for different fixes:
rounding at large world coordinates, poses sampled at the simulation's rate
rather than each frame's, frames the runtime repeated or reprojected, and
frames handed back late. A smoothing filter would hide all four and fix
none, so none is added.

**`MERCS_VR_TRACE=<file>`** (`crates/mercs-client/src/vr_trace.rs`) writes
one CSV row for every frame the runtime paces. Each row has:

- the wall clock as `xrWaitFrame` was entered and returned, as the views
  were located, and as the frame was handed back and `xrEndFrame` returned;
- the predicted display time, the period, and how far the display time
  moved on from the last frame's. Two periods or more means the runtime
  showed a frame twice;
- `xrLocateViews`' raw `f32` poses and fields, and its view-state flags
  (`Pacer::view_flags`, which `mercs-xr` now keeps);
- the recentred reference, each eye against it (turn and place, metres;
  `vr_head::Lean::eyes`), each eye in the cockpit's frame (forward, up, offset
  in world units, and the cockpit pass's own offset), the frame's eye, and
  each eye's absolute place in `f32` and `f64`;
- the view matrix's translation and the relief ground's whole-unit rebasing;
- the frame's simulation steps, the interpolation's alpha and the tick.

Values print in Rust's shortest round-trip form, so each one reads back to
the bit. `tools/world-review/vr_trace_report.py` summarises a trace: display
advance in periods, steps a frame, the flags, and for each stage how finely
the head's motion survives and its residual against the exact `f64` value.
The launcher takes `-VrTrace on` and writes `vr-trace.csv` beside the
flight's log. The trace reads what the frame has already computed. Nothing
it records reaches the simulation, a replay or the picture, and with the
lever unset nothing of it runs.

The stand-in's `MERCS_VR_HEAD=sway` moves the head 5 cm each way along its
`x` and turns it 3 degrees each way once every 8 seconds, computed in `f64`
from the clock. Each frame's step therefore runs from nothing up to about
0.4 mm, which tests whether small motion survives the client's path.

**What the stand-in rules out** (the owner's headset trace decides the
rest). At `sig2scn1` the frame's eye stands at (44,447, 791, 85,500) world
units. Two 20-second sway traces at 2364x2364 an eye, with ground detail off
and on, gave:

- **Rounding.** Every stage moved on every frame the raw head moved: the
  reference, the world-unit offsets and the `f64` eye, with a smallest step
  of 0.0002 mm. Only the `f32` absolute eye held still on some frames (62 and
  65 of about 1,715), which shows the instrument sees quantisation where it
  exists. Its residual against the exact value is at most 0.08 mm. The view
  matrix's `f32` translation is within 0.17 mm, and the relief ground's
  rebasing within 0.05 mm. Nothing the eyes are drawn from is derived by
  subtracting two world points; the offsets are carried.
- **The drawn picture.** `a_creeping_head_moves_the_picture_on_every_frame`
  draws both eyes through the world's passes for a head creeping 0.2 mm
  and 0.004 degrees a frame. Under both presets and both world renderers,
  all 39 frame changes altered the picture. Its controls: a held head drew 39 of 39
  identical frames, and the same creep snapped to whole world units
  (centimetres) left 37 of 39 unchanged.
- **Simulation-rate sampling.** The head moved on every frame. In a 400 Hz
  stand-in run it moved on all 213 and 136 frames that ran no simulation
  step. Its frame-to-frame second difference was the same on frames of two
  steps as on frames of three.
- **Repeated frames.** At 90 Hz, after the first load hitch, the display
  time advanced one period every frame. The 400 Hz control asks for more
  frames than the client can draw, and there 1,150 and 1,361 frames followed
  a skipped period. The trace's display advance therefore detects repeated
  frames. Skipped periods also raise the head's median second difference
  from 0.003 mm to between 0.005 and 0.33 mm, depending on the frame's
  steps, because each frame is drawn for an irregular display time.

The stand-in has no compositor, so it cannot show reprojection or late
submission. Those are the remaining hypotheses. The owner reports about
15 ms of GPU time against a 11.1 ms period. If the frames miss their period,
SteamVR shows each one twice with rotation-only reprojection, and the head's
translation then steps at half rate. That is a hypothesis until a headset
trace shows the display advance and the work against the period.

**The pose seam** (for N06's head-following HUD): `VrFrames::locate` holds
the runtime's raw views for the frame. `vr_head::Head::views` composes them
through `vr_head::compose`, which gives each eye's `views::View` (forward,
up, offset from the frame's eye) and a `Lean` with each eye's turn and
place against the recentred reference (`Lean::eyes`). A head-locked layer
can be placed from those per-eye stages. It needs no new pose path and no
second locate.

### 15. The status HUD follows the head (N06)

Proposed, 2026-10-05. The owner flew V5's canopy HUD (section 12) and asked:
"The HUD should be attached to the player's head as they look around, and
positioned a sensible distance from their view, but overlayed on top of
everything else (like a real fighter pilot HUD system works)." On the
reviewed build the HUD's plane is fixed to the cockpit. Holding the
stand-in's head 90 degrees left or right takes the HUD out of view, and
rolling or pitching the head leaves it rolled or pitched in the eye. The
frozen-build reproduction is in the N06 report.

**The plane is placed in the head's axes** (`vr_hud_place`, `Anchor::Head`,
the default). Its middle is the placement's distance straight ahead of the
head's middle, which is the mean of the two drawn eyes' offsets. Its axes
are the mean of the eyes' forwards and ups, so it rolls with the head. It
is the same 1280-by-1080 logical canvas, and its width is the placement's
angle across. The plane is one plane in the world, and each eye projects
it through its own lens (`Plane::projection`, unchanged). Both eyes
therefore see it at its distance: the disparity is the eye's focal length
times the eyes' separation, over the distance. The plane is placed about
the eyes as they are drawn, so it holds its place in each eye through
turns, leans and a recentre. Past V7's clamp, the clamp holds the eyes and
the plane is placed about the held eyes. Nothing new is located: the
plane comes from the frame's own `views::View`s.

**Drawn over everything.** The HUD's instances are recorded after the
world's passes and the cockpit's tail. They have no depth attachment
(`Hardware::record_instruments`), so no scenery or cockpit part covers
them. That was already true of V5's plane; only its anchoring changes.

**What does not follow the head.** The reticle stays at the simulation's
aim hit, and the target box and the lead marker at the actors' places,
each projected per eye as section 12 has them. Head-relative status
symbology does not make the weapons follow the gaze. The dash keeps its
instruments. The mission menu, the satellite map and V7's camera panel
stay on the cockpit (their pointer inversion needs a fixed plane), and
they are drawn after the HUD. V7's boundary fade is drawn after the HUD
too, so past the clamp the HUD fades with the world. That order is
unchanged and is a question for the owner.

**The setting.** `graphics_settings::Graphics::vr_hud` keeps the distance
in whole centimetres and the width in whole degrees in `graphics.json`. A
file from before it takes V5's 2 m and 80 degrees, so the default draws
V5's plane when the head is at its reference. The setting is held within
0.5 to 10 m and 20 to 100 degrees. In a headset, the mission menu's Options
page has *HUD distance* and *HUD size* rows that step through 0.75, 1,
1.5, 2, 3, 5 and 10 m and through 40 to 90 degrees. The Graphics tab has a
*VR* section with the same steps. A self-test or probe keeps a stepped
value for its flight only. `MERCS_VR_HUD_DISTANCE` (metres) and
`MERCS_VR_HUD_SIZE` (degrees) win while they are set. A value out of
bounds is held inside them, and a word that does not read leaves the
setting; either way the log says so. `MERCS_VR_HUD_ANCHOR=cockpit` restores
V5's placement as the control. These are review candidates, not recovered
constants and not comfort figures measured on the owner's headset.

**The trace** (section 14) gains the HUD's stage: `hud_anchor`,
`hud_distance_m` and `hud_size_deg` a frame. For each eye it adds the HUD's
middle in the eye's own axes (`hud_x/y/z`, metres) and its pixel
(`hud_px/py`), and the aim's pixel (`aim_px/py`). The report's
`status_hud` section gives their spread in each eye. A HUD that follows
the head holds still in the eye while the aim moves with the head.

Presentation only: nothing reaches the simulation, its effects viewer, a
replay or the desktop's frame. Verification is recorded in the N06 worker
report.

### 16. The frame budget, timed in the flight (N08)

The owner flew wave 3 on the Steam Frame at 90 Hz and 120% (SteamVR
recommends 2364x2364 an eye) and saw about 15 ms of GPU time in fpsVR.
His own client log answers part of it: in 41 of its 47 five-second
report lines the runtime's predicted display period is **22.22 ms**, not
11.11. SteamVR ran the flight at 45 Hz, which is what it does when an
application misses 90 Hz with motion smoothing on: each frame is shown
twice, reprojected, so head translation steps at half rate. The same
lines put the client's own work from the wait's return to the frame
handed back at 12 to 18 ms a frame. What fpsVR's "GPU" figure measures
inside that is the runtime's, not this client's, so it is not read as
the client's busy time.

**`MERCS_GPU_TIMERS=parts`** (`hardware::gpu_timer`) runs B1's per-pass
timestamps in the window's own loop, a headset's included. The profile
waits for the device every frame; a flight must not, so each frame's
timestamps go into one of four query sets and are read when the device
has mapped them, a frame or more later. The hold is off, so a gap
between submissions is the GPU waiting for the CPU (`between`), and a
frame's *busy* time is its span less those gaps. Three spans are kept:
the frame's whole span from its start mark, its *work span* from its
first submission (what a compositor timing an application's first
command would see), and its busy time. Every interval is tagged with the
eye whose rectangle its pass drew, so a stereo frame's duplicated work
shows per eye. The window mirror, the eyes' copy into the swapchain and
the VR panels have rows of their own. A pass's CPU uploads, recording
and submission are summed, and the VR trace (section 14) adds the
frame's CPU moments (steps done, composition begun and ended, present
returned) and the composition's phases (`FrameProfile`). A row waits
for its frame's timers, at most eight frames. `vr_trace_report.py`
gives it all as `frame_budget`; the launcher's `-GpuTimers parts`
pins it. Nothing here changes a pixel or the simulation.

**What it attributed** on the stand-in at 2364x2364 an eye (sig2scn1,
the remade Catapult, the reviewed packages, ground detail on; figures
taken under background load, engineering and not acceptance): the GPU
was busy about 4.6 ms a frame (the world 2.8, split 1.4 and 1.4 by eye;
the interior's lit opaque pass 1.4, 0.7 an eye; the eye copy 0.07; the
mirror 0.03), while the CPU took about 7.7 ms to compose the frame and
the GPU's span stretched to about 9 ms around those gaps. The frame was
CPU-bound. Of the composition, 2.1 ms was the Mechs' draped shadows
asking the support under the remade terrain sheets (1.38 million
triangles, 81 samples an actor), and 1.0 ms was the status HUD laid out
a second time for the second eye. N07's untested lead, the mirror
presented before the eyes are copied, measured 0.03 ms of GPU time and
0.13 ms of CPU: not a bottleneck on the stand-in.

**Two corrections, neither a departure, each with a control lever:**

- **The drape asks the footprint's own support**
  (`SupportSurface::local`, `MERCS_DRAPE_LOCAL=off` for the control).
  The heights are the support's own, by the index's argument; on the
  stand-in 4.4 million samples were compared and none differed. Nothing
  in the simulation calls it.
- **The status HUD is laid out once a frame** and each eye reprojects a
  copy (`MERCS_VR_HUD_ONCE=off` for the control). The same pixels: N06's
  stand-in eye test draws the same PNGs either way.

Interleaved, three runs each, ground detail on: the composition fell
from about 7.7 to 4.7 ms a frame (p50), the wait-to-handed-back from
8.3 to 5.3 ms (p99 13.5 to 8.5), the GPU's span from 9.1 to 7.1 ms
(p99 13.1 to 9.5), and frames whose work outran the period from about
140 to 5 of 2,270. The GPU's busy time did not move (4.6 ms). The
figures are the stand-in's; the owner's headset flight with
`-GpuTimers parts -VrTrace on` is what says where SteamVR's own time
goes. No resolution, foveation or reprojection is involved.

**Left for later work, measured:** the cockpit instruments' update (about
1 ms a frame, once), the status HUD's single layout (about 1 ms), the
stage's lit faces (0.8 ms for two eyes), the device passes' recording
(0.7 ms); on the GPU, the world (2.8 ms) and the interior's lit pass
(1.4 ms), both per eye by nature. The simulation's own support queries
walk the same coarse 48 by 48 index under the remade sheets; a finer one
would answer the same and cost less, and is the simulation's to decide.

### 17. The status HUD's default width, and hidden on a glance at the dash (N15)

Proposed, 2026-10-05. The owner answered N06's questions: keep the HUD's
distance and size configurable, default to the worker's suggestion of 50
to 60 degrees and adjust to taste later, and make hiding the status HUD
on a glance down at the dash an option.

**The default width is 55 degrees** (`vr_hud_place::DEFAULT_SIZE_DEGREES`),
the middle of that range; the distance stays 2 m, the bounds 0.5 to 10 m
and 20 to 100 degrees, and the menus' steps gain 55. Head-locked, V5's
80 put the side panels about 35 degrees off the axis; at 55 they sit
within about 24. A `graphics.json` without the field takes 55. A file
written by an N06 build names the 80 it was written with, and keeps it,
since nothing in the file says whether the 80 was chosen.

**The cockpit anchor keeps V5's own placement.** `MERCS_VR_HUD_ANCHOR=cockpit`
now resolves to 2 m and 80 degrees whatever the default or the file says
(`Placement::v5`, `Resolved::control`), so the control still draws V5's
canopy plane bit for bit; a distance or size lever set beside it still
wins.

**Hidden on a glance at the dash** (`Placement::dash_hide`, saved beside
the distance and the width; off by default). In a headset the mission
menu's Options page has a *HUD on a dash glance* row, and the Graphics
tab's *VR* section a *Kept* or *Hidden* choice; `MERCS_VR_HUD_DASH`
wins while it is set. With it on:

- The head's pitch is read against the cockpit's own level, the plane of
  its forward and its right, from the eyes as they are drawn
  (`vr_hud_place::pitch_down_degrees`). The dash is fixed in the
  cockpit, so a torso that pitches the cockpit carries the thresholds
  with it. Yaw is not read: looking down to the side passes over the
  side consoles.
- The HUD starts to fade out once the head is more than 20 degrees below
  that level and starts back once it is less than 14 below. The Catapult's
  package, measured about the eye: the coaming straight ahead is 15.0
  degrees down, the large centre display spans 15.6 to 36.4 degrees down,
  the side displays 14.8 to 31.1, and the speed and heat gauges 28.4 to
  32.7. At 20 the gaze is past the coaming and inside the centre display;
  14 is just above the coaming, so the HUD is back as the gaze clears the
  dash. The 6 degrees between them keep a head resting at either edge from
  flickering it. These are measured from one chassis and applied to every
  chassis; another cockpit's dash may sit higher or lower.
- The fade takes 0.25 s each way along a smoothstep, stepped by the wall
  clock between drawn frames, a frame's step held to 0.05 s so a stall
  cannot pop it. Each instance's alpha is scaled; at nothing shown the
  status HUD's canvas records no instances, so its pass is skipped in both
  eyes. Switched off while hidden, it fades back in.
- Only the status HUD's canvas fades. The reticle at the aim's scene depth,
  the target box and the lead marker are drawn on their own canvas and never
  hide, and the dash keeps its instruments, the mission menu, the map and
  V7's camera panel as they were.

**The trace** (section 14) gains three frame columns: `hud_dash_hide`
(`on` or `off`), `hud_pitch_down_deg` and `hud_hide` (0 shown, 1 hidden).
The report's `status_hud.glance` gives frames hidden and fading, the
pitch's range and the largest step the hide took between two frames.

Off, and at the cockpit anchor, nothing draws differently: the share shown
is exactly 1 and the instances are left as they were. Presentation only:
nothing reaches the simulation, a replay or the desktop's frame.
Verification is recorded in the N15 worker report.

### 18. The status HUD laid out for a headset (N20)

Proposed, 2026-10-06. The owner flew the head-following HUD (sections 15
and 17) in his Steam Frame: "The hud could be better arranged for VR, the
placement of each part of the hud doesn't work very well in VR I feel.
Probably want to lock the compass to a vertical position and position the
weapon panel and lance panels a bit more appropriately for easy viewing in
VR."

**What was wrong, measured.** On N06's single plane at 2 m and 55 degrees
every element keeps the place the desktop gives it on a 1080-line frame.
Seen from the head (`vr_hud_layout_tests`, the populated HUD on the
stand-in's 100-degree eye): the compass 19.5 to 23 degrees above the view
axis, the weapons table 11 to 26 degrees right and 9 to 18 up, the lance
list 12 to 26 left and 11 to 17 up; and all of them roll with the head,
so a 20-degree roll leans the compass 20 degrees against the horizon.
Head-locked, a head movement cannot bring them nearer: only the eyes can,
turning up by 10 to 23 degrees, past the 10 to 15 an upward glance takes
comfortably.

**A layout places each element on a plane of its own**
(`vr_hud_place::layout`): a lock (what the plane follows) and the direction
of the element's pin from the lock's forward, yaw right and pitch up.
The locks:

- *head*: the head's axes, as N06's plane; turns, pitches and rolls with it;
- *upright*: the head's forward with the roll taken out (its right level,
  its up in the plane of the forward and the vertical);
- *horizon*: the head's heading only, its height held against the horizon,
  upright;
- *cockpit*: the cockpit's axes about the cockpit's eye.

Each plane is at the saved distance, drawn at the saved width's scale (a
canvas pixel the same angle on every plane), faces the eye along its
direction, and is drawn over the scene with no depth test, as before. The
pins are fixed canvas points (`enhanced_hud::vr_pivot`): the compass's
strip's middle, the weapons table's top left, the lance list's top left;
fixed so an element never slides as its rows come and go, and so the
start-up's tubes and the destroyed Mech's tear still play within each
element. The layouts' angles are for the default 55 degrees; at another
width each spot's yaw and pitch scale as a point of the single plane would
(by the ratio of the half-angles' tangents), so a wider HUD grows as a
whole and the panels stay clear of the brackets.

**The side panels are drawn flat in a layout.** On the desktop the weapons
table and the lance list lie on planes leaned toward the eye, fitted to the
owner's reference (the "3D effect"). A layout already turns each panel's
plane to face the eye, so the lean would be applied twice; while a layout
draws, the panels lie on flat planes, one canvas pixel a unit, their first
row where the fitted plane puts it (`enhanced_hud::FLAT_SIDES`, set only by
`draw_vr_grouped`). The desktop and the single plane keep the lean.

**The candidates** (`Layout`; the default is the helmet). The centre (the
brackets, their boxes, the fire groups and the warnings) is head-locked on
the view axis in every one, so it draws where N06 drew it:

| Layout | Compass | Weapons table (top left) | Lance list (top left) |
| --- | --- | --- | --- |
| `helmet` | upright, 14 up | head, 13.5 right, 1 up | head, 27.5 left, 1 up |
| `horizon` | horizon, 12 up | horizon, 13.5 right, 2 down | horizon, 27.5 left, 2 down |
| `cockpit` | horizon, 12 up | cockpit, 13.5 right, 2 down | cockpit, 27.5 left, 2 down |
| `single` | N06's one plane, the control | | |

Looking ahead, measured on the populated HUD: in the helmet the compass
stands 11 to 15 degrees up, the weapons table 13.4 to 29.1 right and 7.5
down to 1 up, the lance list 14.6 to 27.8 left and 3 down to 1 up; the
horizon and cockpit layouts put the panels 2 to 10.5 down and the compass 9
to 13 up. The brackets stand about 11 either side, so the panels clear them
by 2.5. Every element stays inside 30 degrees of the axis and 16 above it.

- **"Lock the compass to a vertical position"** is read as *it does not
  roll with the head*: the helmet's compass is upright and still follows
  the gaze up and down. The other reading, a compass held at one height,
  is the horizon and cockpit layouts' compass.
- **The panels sit level with the view axis, beside the brackets**, read
  with a sideways glance rather than an upward one. Below the brackets
  they would cover the coaming and the dash's displays (15 degrees down on
  the Catapult); above, they are where they were.
- **The horizon and cockpit layouts leave the panels and the compass behind
  when the head pitches down**: looking 30 degrees down into the dash they
  stand 16 to 27 degrees above the gaze (the compass about 40), so the dash
  is clear without the glance hide. The cockpit's panels also stay in the
  cockpit as the head turns: 45 degrees left, the weapons table is 59 to 75
  degrees right of the gaze and the lance list 16 to 30 right.

**The text's size** at the default width (the atlas's cap heights, at the
middle of the stand-in's 2364-pixel, 100-degree eye): the weapons rows and
the lance names 0.61 degrees (10.5 pixels), the pilots and the heading 0.56
(9.7), the objectives 0.51 (8.9), the compass's numbers 0.42 (7.3). The HUD
size steps scale all of it.

**The setting**: `graphics.json`'s `vr_hud.layout` (`helmet`, `horizon`,
`cockpit` or `single`), beside the distance, the width and the dash-glance
hide; a file from before it takes the helmet. In a headset the mission
menu's Options page has a *HUD layout* row (Enter steps), and the Graphics
tab's *VR* section a choice; `MERCS_VR_HUD_LAYOUT` wins while it is set.
`MERCS_VR_HUD_ANCHOR=cockpit` (V5's placement) draws the single plane
whatever the layout says.

**The trace** (section 14) gains ten frame columns: `hud_layout`, and for
the compass, the weapons table and the lance list `<element>_yaw_deg`,
`<element>_pitch_deg` (the pin seen from the head's middle in the head's
axes) and `<element>_tilt_deg` (the plane's horizontal against level);
empty for the single plane. N06's `hud_*` eye columns still give the
centre's plane, which is the single plane.

**Unchanged**: the reticle at the aim's scene depth, the target box and the
lead marker, projected per eye from the simulation's aim and the actors;
the dash's instruments; the mission menu, the map and V7's camera panel;
the dash-glance hide, which fades every element. The same instances are
drawn, through the same one record per eye; each element's panels are
copied once per plane (a few more panel rows, no new pass). Presentation
only: nothing reaches the simulation, a replay or the desktop's frame.
Verification is recorded in the N20 worker report.

### 19. The status HUD's default distance is 10 m (2026-10-12)

The owner flew `falloff-lights.exe` and stepped the head HUD through 0.75,
1, 1.5, 2, 3, 5 and 10 m in the headset: "the hud distance at 10 meters is
my preference" (the wave 4 review's Q14). **The default distance is now
10 m** (`vr_hud_place::DEFAULT_DISTANCE_CM`), the top of the bounds, which
are unchanged (section 17). A `graphics.json` that names a distance keeps
it; one without the field takes 10 m. The cockpit anchor keeps V5's 2 m
(`Placement::v5`), so the control is unchanged. The width stays 55 degrees.

### 20. The pilot's layout, the dash glance per cockpit and the map on the centre display (B5)

Proposed, 2026-10-13. The owner answered the wave 4 review
(design review notes, N06, N15 and N20). His words:
"I want the compass locked to a fixed position in the cockpit above the
crosshair" (Q77); "The horizon result from the roam-4up.gif is what I want
for the lancemates and weapons rows HUD elements" (Q80); "I want a real
leaned panel in VR" (Q78); "Fade out the status HUD to blank below the head
pitch please, and as the head raises back up, fade it back in" (Q15);
"Probably set per cockpit package to be safe. A sideways glance down should
count too" (Q50); "It should apply only to the centre" (Q82); "The
Satellite map can occupy the centre MFD while it's active please" (Q17).

**The pilot's layout is the default** (`Layout::Pilot`, `pilot`; the
helmet, horizon, cockpit and single layouts stay selectable under
`MERCS_VR_HUD_LAYOUT`, the Options page and the Graphics tab):

| Element | Lock | Where |
| --- | --- | --- |
| compass | cockpit | 12 degrees over the cockpit's forward, the reticle's rest |
| weapons table (top left) | horizon | 13.5 right, 2 down (the horizon layout's) |
| lance list (top left) | horizon | 27.5 left, 2 down (the horizon layout's) |
| centre | head | on the view axis, as N06 drew it |

- **The reticle's rest is the cockpit's forward.** The aim's ray from the
  aim node, met at its reach, stands at the middle of each eye when the
  head looks along the cockpit (the stand-in's still head: 0.1 pixel off
  the eye's middle at 2364 a side); under either view pitch the reticle is
  there with the torso level. The compass at the HUD's distance and scale
  (10 m and 55 degrees by default), its strip from 9 to 13 degrees over
  the reticle, over the boxes on the centre's brackets (about 8.5 up) as
  the head looks ahead. It stays in the cockpit: turned 45 degrees it is
  45 to the side of the gaze, pitched 30 down it is 42 above it, and it
  never rolls.

**The side panels lean** in every layout but the single plane
(`vr_hud_place::lean`, `MERCS_VR_HUD_LEAN=off` the control). The lean is
taken out of each panel's fitted homography (`enhanced_hud::fitted_plane`)
through the desktop's own camera, centred on the 1920 by 1080 frame with
the cockpit's 60 degree vertical field: `K^-1 H` gives the plane's two axes
in the camera's right, down and ahead. The fits are an artist's
reference, not a rigid camera's (the target panel's axes 76 degrees apart,
the lance list's 99), so they are squared symmetrically, the nearest turn
in their own plane. The panel is still drawn flat (`FLAT_SIDES`) on a
plane placed facing the eye at its spot, as N20 placed it; that plane is
then turned about the panel's pin by the lean, its axes taking the lean's
in its own right, down and ahead, as the desktop's frame shows the panel
against the screen. So the lean is applied once, as geometry.

| Panel | Lean from facing | Its normal | Roll |
| --- | --- | --- | --- |
| weapons table, Active (top right, on the target panel's plane) | 37.3 | 33.5 right, 20.7 up | 0.6 |
| weapons table, Quiet (bottom right) | 30.2 | 22.6 right, 22.1 down | -0.3 |
| lance list | 14.3 | 0.6 right, 14.3 up | 6.8 |

**At 10 m the lean reads by perspective, not by stereo depth.** The Active
weapons table's far end stands 1.96 m nearer than its pin; the two eyes
see the pin 6.53 pixels apart and the far end 8.18 (the stand-in's 2364
pixel, 100 degree eye), a difference of 1.65 pixels. What shows is the
rows running toward a vanishing point and the far end growing: a 13 pixel
cap is 0.58 degrees at the pin's end and 0.65 at the far end (0.61 and
0.59 facing). At 2 m the same lean would part the two eyes by about 8
pixels more.

**The dash glance is on by default and measured per cockpit package**
(`vr_hud_place::glance`). For each yaw from 90 left to 90 right every 2.5
degrees, the package's opaque interior (the glass left out) is cut by the
yaw's vertical half-plane through the eye; a cut segment sweeps its
pitches in order, so its two ends give every pitch a line of sight at
that yaw meets it at, and **the dash's top edge** is the highest of them
below level. A yaw whose line of sight 3 degrees over level meets a face
has no window there (a canopy pillar, the cockpit's wall) and takes the
deeper edge of its nearest windowed neighbours, so a pillar never hides
the HUD sooner than the dash beside it. The gaze is the head's forward in
the cockpit model's own axes (`Client::cockpit_rotation`), its yaw and its
depth below level; **the HUD fades out once the gaze is 5 degrees below the
edge at its yaw and back once it is within 1 of it** (N15's margins), over
N15's 0.25 s smoothstep, a frame's step held to 0.05 s.

- **The Catapult's edge**, from its committed package: 6.8 degrees down
  straight ahead (the windscreen's lower frame; the large display's bezel
  begins at about 12.5 and its screen at 16.5), 9 to 10 at 20 to 40 either
  side, 17.5 to 20 at 45 to 80 (the side consoles), the pillars near 70 and
  the walls past 82.5 windowless; 61 of 73 yaws windowed. So it hides at
  11.8 degrees down ahead and shows above 5.8; 14.3 and 8.3 at 30 either
  side; 24.6 and 18.6 at 60 to the left, 24.0 and 18.0 to the right.
- **N15's 20 and 14 were measured from vertices.** Its 15.0 for the
  coaming was the highest vertex within 15 degrees of ahead; the
  windscreen frame's long triangles have their corners at 16.3 degrees,
  outside that window, so it read the bezel instead.
- **A cockpit without a package** (the archive's shell) has no interior to
  measure and keeps N15's 20 and 14 below the cockpit's level at every
  yaw.
- **Only the centre fades in a layout** (Q82): the brackets, their boxes,
  the fire groups, the warnings and what goes with the centre. The compass
  and the side panels stay. The single plane fades whole, as N15's did.
  The reticle, the target box and the lead marker never hide.
- A `graphics.json` naming `dash_hide` keeps it (the owner's names `true`).

**The satellite map is drawn on the centre display while it is up**
(`vr_hud::map_mfd`), where the cockpit has one: the existing renderer
(`compose_map`, redrawn on a tick or a zoom) at 1024 pixels across and the
display's shape (the Catapult's 32 by 24 cm, so 1024 by 768), on the
display's page rectangle fitted from the screen faces on the package's
`dash_centre/display_large` channel against their decal coordinates
(`SCREEN_dash_centre`), turned with the cockpit and seen from each eye's
cockpit pass. The page underneath is untouched and shows again the moment
the map closes. With the map on the display the status HUD stays up and
is drawn over it, as it is over the dash. A cockpit without a centre
display floats the map as V5 did and hides the HUD under it. The mission
menu stays fixed in the cockpit as it was.

**V5's untouched pair is moved once** (the coordinator's call on Q51,
`Placement::settled`, `Placement::stamp`): a `graphics.json` without the
stamp naming exactly 200 cm and 80 degrees (which N06's and N15's builds
wrote whether or not anyone chose them) reads at the current defaults, 10 m
and 55 degrees, and is written back at once stamped; every file read is
stamped, so a 2 m and 80 chosen afterwards stays. Any other pair stays.

**The trace** (section 14) gains ten frame columns, by name after
`lance_tilt_deg`: `hud_gaze_yaw_deg`, `hud_gaze_below_deg`,
`hud_dash_edge_deg` (empty without a package), `hud_hide_below_deg`,
`hud_show_above_deg`, `hud_hide_scope` (`centre` or `all`),
`compass_lean_deg`, `weapons_lean_deg`, `lance_lean_deg` (the plane against
facing the head along its pin) and `map_on_display`. The stand-in gains
`MERCS_VR_HEAD=glance:<yaw>`: level for 2 s, turned to the yaw over 1 s,
held 2 s, then N15's nod at that yaw.

**Unchanged**: the desktop's HUD and map; the reticle, target box and lead
marker; the mission menu; the dash's own pages. The same instances in the
same one record per eye; each leaned panel is one more plane's copy, no
new pass; the map on the display is one panel draw an eye, as the
floating map was. Presentation only: nothing reaches the simulation, a
replay or the desktop's frame. Verification is recorded in the B5 worker
report.

### 21. Each panel leaned for its place, what is fixed in the cockpit rides it, and the compass's height (B6)

Proposed, 2026-10-14. The owner flew B5's layouts in the headset
(design review notes, 2026-10-14) and re-flew them in the pilot's
layout: "pilot layout doesn't resolve any of my complaints and they still
need to be addressed." His words: "The leaned panels look to be leaned
correctly for if the cockpit was in passive mode (radar on HUD) but in the
default active mode, they are angled incorrectly for where they are placed
currently" (Q2); the map on the centre display "doesn't remain aligned
with the MFD screen in sync with the bobbing of the cockpit (in response
to the mech's footsteps)" (Q3); "Compass needs to be pushed further up in
VR."

**Each side panel is leaned for where the headset places it**
(`vr_hud_place::lean::Rule::Placed`, `Lean::placed`). B5 read a panel's
lean through the desktop's camera with the panel where the desktop draws
it, and gave it to a plane already facing the eye at the headset's place
(section 20). But a lean read through a camera holds the panel's place on
the frame. Through the desktop's 60 degree camera:

| Panel | Where the desktop draws it (its middle) | Its plane against the line of sight there | B5's lean |
| --- | --- | --- | --- |
| weapons table, Active | top right, 38.7 right, 18.9 up | within 5 to 6 degrees of facing | 37.3 |
| weapons table, Quiet | bottom right, 36.3 right, 19.4 down | 5 to 13 | 30.2 |
| lance list | top left, 37.3 left, 20.6 up | 37 to 43 | 14.3 |

So most of B5's lean is the view angle to the frame's corner. Given again
to a plane facing the eye 13.5 degrees right and 2 down, the Active table's
top came toward the eye below the horizon. The eye then saw its rows run
down to the right, top edge -1.1 degrees and bottom -7.6, as the
desktop's *Quiet* table's do (-1.7 and -4.6), where its own rise (+6.3 and
+2.7): the owner's "leaned correctly for passive mode". His two traces
show he saw only the Active table (`weapons_lean_deg` 37.2 on every frame).

**The rule**: the fitted homography is carried across the desktop's
frame, unchanged, until the panel's pin (`enhanced_hud::vr_pivot`,
carried through the fit) stands where the headset's direction for it
meets the frame through the desktop's camera; the lean is read from it as
B5 read it; and it is expressed in the axes of the plane that faces the
eye along that direction (right level, down in the plane of the direction
and the vertical), which `lean::leaned` turns about the pin. The panel
then shows the eye at its place the shape the desktop shows: the same
slope of its rows, the same edges' ratio.

| At the horizon's spots (pilot, horizon, cockpit) | Lean | Normal | Roll | Rows, top / bottom (desktop) | Right over left edge (desktop) |
| --- | --- | --- | --- | --- | --- |
| weapons table, Active | 18.9 | 11.2 right, 15.6 up | -5.8 | +5.2 / +1.7 (+6.3 / +2.7) | 1.132 (1.156) |
| weapons table, Quiet | 15.1 | 4.2 right, 14.6 down | +3.3 | -1.2 / -3.6 (-1.7 / -4.6) | 1.096 (1.147) |
| lance list | 31.4 | 28.2 right, 16.2 up | +4.9 | -3.4 / -3.4 (-2.2 / -2.2) | 0.994 (0.998) |

The helmet's spots (1 degree up) give nearly the same. A wider or narrower
HUD moves the spots (section 18) and the leans with them. At 10 m the
Active table's far end now stands about half a metre nearer than its pin
(B5's 1.96 m). `MERCS_VR_HUD_LEAN=on|corner|off`: `corner` keeps B5's lean,
read at the desktop's corner, for comparison; `off` faces the panels to
the eye as N20 drew them.

**What is fixed in the cockpit rides the cockpit drawn that frame.** The
interior is drawn turned by `Client::cockpit_rotation`, moved by the
footstep's bounce less the hit jolt's shift (`interior_parts`, `main.rs`:
`eye_bob_world - jolt_shift`), and seen through each eye's cockpit pass,
whose camera the jolt throws (section 10). B5 placed the map on the
centre display with the turn and the cockpit pass but not the move: at 63
cm a centimetre of bounce is about a degree. The pilot's compass and the
cockpit layout's panels (`Lock::Cockpit`) took neither: they were placed
about the frame's eye along the still forward and seen through the eye, so
they held still while the cockpit bounced and swung under a jolt. Now:

- the map's plane is moved by the same amount (`vr_hud::map_mfd::ride`);
- an element fixed in the cockpit is placed about that same point, along
  the still forward, and drawn through each eye's cockpit pass
  (`layout::Planes::riding`, `layout::reproject`).

Elements that are not fixed in the cockpit keep their frames: the head-,
upright- and horizon-locked ones, the centre, the reticle, the target box
and the lead marker (on the aim and the actors). Also unchanged: the
mission menu (the owner, 2026-10-12: "The mission menu should stay fixed
in the cockpit as it currently is"), the floating map in a cockpit
without a display, and V5's cockpit anchor (the control); each is placed
about the frame's eye, 1.5 to 2 m out, as before.

**The trace** (section 14) gains five frame columns after
`map_on_display`: `cockpit_ride_cm` (how far the interior moved that
frame), `map_drift_px` (how far, in the first eye's pixels, B5's map would
have stood off the display: its largest corner's move), and
`compass_drift_px`, `weapons_drift_px`, `lance_drift_px` (for an element
fixed in the cockpit, how far its pin stands from where B5 put it). Over
the owner's flight of 2026-10-13 replayed on the stand-in with the map up
(2364 pixel eyes, 11,650 frames, every one of 130 checkpoints matched): the
cockpit moved 1.4 cm in the median frame and 8.2 cm at most; B5's map
would have stood 25 pixels off the display in the median frame, 49 at the
95th percentile and 126 at the landing's jolt (tick 13649), and off by
more than 2 pixels on 9,864 frames; the pilot's compass 1.5 pixels in the
median frame and 432 at that jolt.

**The compass's height is a setting** (`Placement::compass_pitch`,
`vr_hud.compass_pitch` in `graphics.json`; `MERCS_VR_COMPASS_PITCH`; the
Options page's *Compass height* in the headset and the Graphics tab),
degrees over the reticle's rest in the pilot's layout and over the horizon
in the horizon and cockpit layouts, where B5 fixed 12. Held within 12 to
30; the menus step 12, 14, 16, 18, 20, 22, 24. The helmet's compass,
head-locked 14 degrees over the view axis, is unchanged. **The default is
18 degrees** (`DEFAULT_COMPASS_PITCH`), a proposal for the owner to fly:
its strip runs from 15 to 19 degrees up, clear of the boxes on the
centre's brackets (about 8.5) by six degrees where B5's 12 touched them.
What a higher compass trades is the eyes' reach: an upward glance takes 10
to 15 degrees comfortably (section 18), so 18's top stands 4 past it and
24's 10. A file from before B6 takes the default. The Catapult's window
top frame, measured from its package as the dash's edge is (section 20,
`glance::frame_above`), stands 55.1 degrees over the eye ahead and no
lower than 52.8 within 22.5 either side, so no setting reaches it; the log
says it once a flight.

**The landing's long frame is not changed here** (the owner's "single bad
frame-time upon landing after a long distance jump with the jump jets").
His trace of 2026-10-13 23:50 has one: the landing at tick 13613 (frame
4986), five ordinary frames, then 249 ms between frame 4990 handed back
and the next one begun, where the trace times nothing, and 358 ms more in
frame 4991's simulation steps (37 ticks); the display skipped about 55
periods. Replayed (every one of 75 checkpoints matched) and counted a tick
at a time, those ticks do ordinary work: at most 3 relief tiles ensured
(1,536 triangles) in a tick, no shots, about 40 effects. The same flight
stalls 290 ms between frames standing (tick 13860), and the other flight
347 and 288 ms with no landing near; the sixth flight of 2026-10-12 had
three such gaps while jumping (`docs/perf/owner-flight-2026-10-11.md`). So
the stall lies outside the frame's own work and is not the landing's;
`vr_trace::landing_census` keeps the count for the next flight.

Presentation only: nothing reaches the simulation, a replay or the
desktop's frame. Verification is recorded in the B6 worker report.

### 22. The owner's own placement, the compass at 20, and the stall instrument (B7)

Proposed, 2026-10-14 (section number a placeholder for the coordinator).
After three readings of the side panels' lean (B5's corner lean, B6's
placed lean, section 21) the owner, 2026-10-14 evening
(design review notes): "I still don't like it. Lets build a
simple web-based test tool that enables me to view and place them, rotate
them and then move the camera around so that I can give you my exact
preferences" (Q7); and of the compass, "20 is good. Lets lock that in as
default." (Q6). He placed every panel in that tool, which draws the
Catapult's `cockpit.glb` from the eye with the Pilot layout's panels and
ports `vr_hud_lean`; after the coordinator's tidy and his last two answers
("perhaps we should just have the one weapon table", and the console's
"Face tilted up" of -32: "With that, I think it's ready.") **the approved
layout is `docs/wave5/vr-hud-placement-final.json`** (`vr-hud-placement/1`).

**The placement is data** (`vr_hud_place::placement`): per element its
lock, its pin's direction (yaw right and pitch up from the lock's forward),
its distance, its size (1 the drawn size at the HUD's 55 degrees) and its
lean, the tool's `across`, `down` and `normal` taken verbatim as
`vr_hud_lean::Lean` axes in the axes of the plane facing the eye there.
Nothing is derived from the desktop's fitted planes. The approved file is
compiled in (`placement::APPROVED`), and a test parses the committed file
and holds the two equal; it also reads each lean's degrees from facing,
its normal's turn and its roll back through `Lean::degrees` and
`Lean::angles` within the file's rounding, so the tool's axes and the
client's mean the same thing.

| Element | Lock | Pin (yaw, pitch) | Pinned by | Lean from facing |
| --- | --- | --- | --- | --- |
| compass | cockpit | 0, +20 | the strip's middle | none, facing the eye |
| weapons table (one, Quiet's, both modes) | horizon | +21, -20 | its foot's left; it grows upward | 18.8 (normal 18.8 right, 1.2 down; roll +7.1) |
| lance list | horizon | -33.41, +16.61 | its top left | 19.2 (19.1 left, 1.0 up; +5.9) |
| target's card (Quiet) | horizon | +37, +17.29 | its ground's top right | 19.1 (19.1 right, 1.0 up; -6.2) |
| own Mech's card (Quiet) | horizon | -36.46, -22.78 | its ground's bottom left | 18.4 (18.4 left, 1.3 down; -8.0) |
| console (Quiet) | horizon | 0, -22.8 | its foot's middle | 32, its face tilted up |

The centre (the brackets, their boxes, the fire groups, the warnings)
stays head-locked as N06 put it. **The pilot's layout draws it**
(`vr_hud_layout`): `Layout::table` takes the placement's spots;
`planes` gives each element its own distance and size and, under the new
default lean rule, its own lean. Every side panel follows the horizon and
is turned about 20 degrees toward the centre about the vertical, so its
rows stay level with the horizon: measured from the head at rest, turned
30 degrees and pitched 15 down, and rolled 20, each side panel's rows lie
within 0.01 degrees of level.

**One weapons table in a headset, Quiet's, in both modes**
(`layout::drawn_places`, `quiet_weapons`): under the placement the Active
mode's top right table is drawn as the Quiet table (the bottom right's
plane, flat, pinned by its foot's left), on the desktop and in every other
layout as before.

**The Quiet cockpit's target card, own Mech card and console stand on
planes of their own** (`layout::CARDS`, `Planes::cards`, pinned at
`enhanced_hud::vr_pivot`'s new points) instead of the head-locked centre's,
where they rode at their desktop places before. **Drawn flat**
(`enhanced_hud::draw_vr_placed`, `FLAT_CARDS`): the cards without their
fitted homographies (one canvas pixel a unit at the fit's origin, as
`FLAT_SIDES` draws the weapons table and the lance list), the console
without its 82 degree pose (`flat_pose`: the bars at full height, the
radar between the bars' rows as before), so the placement's lean is their
only one. They are placed elements: the dash glance's fade takes the centre
alone, not them.

**The lean rule** (`vr_hud_lean::Rule::Owner`, word `owner`, the
default): the placement's leans. Every older word keeps its meaning: `on`
is B6's rule (the desktop's fitted plane read for where the layout places
it), `corner` B5's, `off` N20's flat panels; under the pilot's layout the
controls lean the weapons table and the lance list as they read Quiet's
and the lance list's fitted planes at the placement's spots, and leave the
cards and the console facing the eye (they have no fitted plane). A layout
with no placement (helmet, horizon, cockpit) leans as `on` under `owner`.

**The placement file lever**, `MERCS_VR_HUD_PLACEMENT=<path>` (the review
launcher's `-VrHudPlacement <file>`): a `vr-hud-placement/1` file, the
tool's export, read once a flight; a file naming `weapons_active` and
`weapons_quiet` instead of `weapons` takes the Quiet one. The log says which
placement is in force and where from (`vr: the headset HUD placed as ...`).
A file that cannot be read, is not JSON, names another format, lacks a
panel, puts a number outside its bounds (yaw within 90, pitch within 80,
distance 0.5 to 10 m, size 0.25 to 4) or gives a lean that is not a turn
(axes not square unit vectors to 0.01, the normal not across times down,
or facing away) is said and the approved placement stays. The
compass's height is `MERCS_VR_COMPASS_PITCH`'s where set, else a placement
file's, else the setting's.

**At another distance or width** the placement moves and scales as every
layout does (section 18): each panel's distance is its own times the
setting's over 10 m, its width its own size times the setting's degrees,
and its direction's tangents scale by the widths' half-angle tangents. At
the defaults (10 m, 55 degrees) it draws as the file says.

**The compass at 20 by default** (`DEFAULT_COMPASS_PITCH`), the Options
and Graphics rows stepping it as before (12 to 24). A `graphics.json`
stamped before B7 (`COMPASS_STAMP`, 2) that names B6's untouched 18, which
B6's build wrote into every file it saved, moves once to 20 and is written
back; any other height stays (the precedent of B5's Q51 move, which keeps
applying to files stamped before 1 only).

**The real panels against the tool's.** The tool drew stand-ins at its
`tool_sizes_px`, and its pins were solved for them against the rule the
owner approved: inner edges at 21 degrees either side, the top row's inner
tops at 15, the bottom row's inner feet at -20, the console's foot at
-22.8, the compass strip's ends 21 either side. The client's own panels,
drawn flat (the populated Quiet HUD with both cards), measured from the
head at rest with the pins as given (`layout::tests::the_owners_placement_measured_against_his_rule`);
the tool's stand-ins, placed the same way, land on the rule to the
hundredth of a degree (the compass's ends at 20.92, the tool's 940
pixels), the measurement's control:

| Panel | The tool's size | The real size | Real inner edge, row (rule) | Residual |
| --- | --- | --- | --- | --- |
| weapons table | 340 x 182 | 346 x 184 | +20.85, -20.11 (+21, -20) | -0.15, -0.11 |
| lance list | 300 x 150 | 288 x 89 | -21.63, +15.35 (-21, +15) | -0.63, +0.35 |
| target's card | 400 x 239 | 385 x 228 | +21.57, +15.19 (+21, +15) | +0.57, +0.19 |
| own Mech's card | 371 x 237 | 377 x 217 | -20.83, -20.09 (-21, -20) | +0.17, -0.09 |
| console (its foot's middle) | 580 x 252 | 554 x 263 | +0.25, -23.00 (0, -22.8) | +0.25, -0.20 |
| compass (its ends from its middle) | 940 x 92 | 946 x 94 | -21.04, +21.04 (-21, +21) | -0.04, +0.04 |

Two residuals pass half a degree, both the real panel narrower than the
tool's stand-in, so its inner edge stands further out: the lance list
(whose width follows its pilots' names) and the target's card. Their pins
are not re-solved here; the pins that would land them on the rule, the
lean held, are the lance list's -32.76, +16.25 (from -33.41, +16.61) and
the target card's +36.42, +17.09 (from +37, +17.29), for the owner.

**The stall instrument** (`vr_stall`; the owner's Q10, "yes", to B6's
question). B6 found the headset's 250 to 350 ms stalls outside the frame's
own work: in the event loop or the controller read between frames, or
paging. Each VR trace row now splits the frame's interval, from the last
frame handed back to this one handed back, into 18 phases (`split_<phase>_ms`):
the rest of the last redraw after its hand-back (`tail`); the window's
events and the mouse's device events between redraws, timed and counted;
`about_to_wait`; the event loop's own time between redraws (winit and the
operating system's message pump, waiting included); the redraw's head up to
the runtime's frame; the runtime's events and checks (`pump`,
`xrPollEvent`); its wait (`xrWaitFrame`, `xrBeginFrame`); following its
frame; the pad's read, `gilrs` and the headset's controllers
(`xrSyncActions` behind `pad::XrPad`) apart; the aim and the rest before the
steps; the steps; and the composition, present and hand-back the trace
stamped before. Beside them `interval_ms`, `stall_phase`, the events'
counts, the process's page faults over the interval (`GetProcessMemoryInfo`,
soft and hard together; Windows only) and its working set and committed
memory. A frame whose interval passes 100 ms is named in the log
(`vr: a <n> ms stall to frame <f> handed back, the most of it in <phase>`)
as in `stall_phase`. `tools/world-review/vr_stalls.py` reads a trace's
stalls and each phase's spread. The marks cost a clock read each and run
only with the trace on; the trace's older columns keep their names, so
`b6_verify.py` and the landing census read it as before. Its control, on
the stand-in: C5's hook (`MERCS_OPENING_STALL_MS=300`), which sleeps in
the redraw before the runtime's frame, is named `redraw_head` (300.7 of
321 ms); an eye shot written after a hand-back is named `tail` (about 520
ms and 167,600 page faults each). The owner's flight of 2026-10-14 19:35
replayed on the stand-in (209 checkpoints matched, 28,959 frames) stalls
only at its nine shots: his stalls do not reproduce there, so the
instrument waits for his next headset flight.

Presentation only: nothing reaches the simulation, a replay or the
desktop's frame; the desktop draws exactly as before. Verification is
recorded in the B7 worker report.

### 23. The closer placement, the same placement fixed in the cockpit, and the target's marks sized by angle (B8)

Proposed, 2026-10-16 (section number a placeholder for the coordinator).
The owner flew the closer layout the coordinator made for his stage 2b Q18
and Q19 (`-Case H` of `wave5-stage3.exe`, the file
`scratch-owner-review/vr-hud-placement-closer.json`) and answered stage 3's
Q20: "Excellent result. Your changes are much better than what I had set
up. This is perfectly usable now. I would suggest that Pilot HUD mode
should be the default, but we should probably also have an option that
locks the hud elements to their positions inside of the cockpit so the
user can glance directly at them instead as well if they prefer that
approach (rather than the default horizon head tracking). We'll keep the
center square tracking to the head in either scenario however, that's fine
in all cases. One last thing that I noticed on my last run is that target
square overlays are a bit too large in VR currently, we can probably
reduce them quite a bit for headset view, scaled correctly for what they
should more sensibly be when viewed through the VR lenses." He sent no
other placement from the placer.

**The closer placement is the approved one** (`placement::APPROVED`,
compiled in from `docs/wave5/vr-hud-placement-closer.json`, the flown file
with only its `approved` line rewritten). It keeps section 22's rule (each
side panel facing the eye at its pin, turned 20 degrees about the vertical
toward the centre, the pin solved so the inner corner lands on its line)
with the inner edges at 13 degrees for the top row (the lance list, the
target's card; inner tops at 15) and 14.5 for the bottom row (the weapons
table, the own Mech's card; inner feet at -18, clear of the console's
ends), the console where it was with its face tilted up 16, and the lance
list and target card solved at the client's own widths:

| Element | Lock | Pin (yaw, pitch) | Lean from facing |
| --- | --- | --- | --- |
| compass | cockpit | 0, +20 | none |
| weapons table (one, Quiet's, both modes) | horizon | +14.5, -18 | 19.0 (normal 19.0 right, 1.1 down; roll +6.4) |
| lance list | horizon | -24.77, +16.5 | 19.2 (19.1 left, 1.0 up; +5.9) |
| target's card (Quiet) | horizon | +28.42, +17.17 | 19.1 (19.1 right, 1.0 up; -6.1) |
| own Mech's card (Quiet) | horizon | -29.75, -20.5 | 18.7 (18.7 left, 1.2 down; -7.3) |
| console (Quiet) | horizon | 0, -22.8 | 16, its face tilted up |

Measured as section 22 measured the final one (`the_owners_placement_measured_against_his_rule`,
now both placements, each against its own rule and stand-ins): the
placer's stand-ins land on the closer rule to 0.01 degree, and the
client's own panels within 0.25 (weapons -0.15/-0.12, lance +0.01/+0.25,
target 0.00/+0.08, own +0.17/-0.09, console foot +0.25/-0.22), so the two
panels that stood half a degree off the final rule no longer do. The
2026-10-14 placement stays compiled in as `placement::FINAL`, the control
(`MERCS_VR_HUD_PLACEMENT=final`, the launcher's `-VrHudPlacement final`;
`closer` names the approved one). On the stand-in the client's log lines
for the layout and the leans (every pin, lock, lean and roll) are those of
his flight's log, character for character, with the placement compiled in
and with his file, on this build and on the base.

**Pilot stays the default layout**, and a `graphics.json` stamped before
`LAYOUT_STAMP` (3) that names the single plane moves once to `pilot` and
is written back, said in the log (the coordinator's call: the owner's own
file has named `single`, the control, since 17:40 on 2026-10-16, and the
launcher's lever overrode it in his flight). Every other saved layout
stays; stamped since, a single plane chosen again stays.

**The cockpit layout is that placement fixed in the cockpit**
(`layout::fixed_in_cockpit`; `Layout::Cockpit` re-pointed, its saved word
`cockpit` kept; "Pilot (fixed in the cockpit)" in the menus beside "Pilot
(follows the horizon)"). Every element (the compass, the weapons table,
the lance list and the Quiet cockpit's cards and console) takes
`Lock::Cockpit` at the same yaw and pitch from the cockpit's forward, with
its own distance, size and lean. With the head and the cockpit facing
ahead each stands exactly where the pilot's layout puts it, to 0.01 degree
in pin, lean and row level, in both cockpit modes; it rides the cockpit's
bounce and jolt (section 21) by exactly the cockpit's move; turned 30 or
60 either way, or pitched 20 up or down, it stays where it is in the
cockpit; the centre stays head-locked
(`the_cockpit_layout_is_the_placement_fixed_in_the_cockpit`). N20's
cockpit layout (the horizon layout's side panels fixed in the cockpit, the
compass on the horizon) is gone: no flight of the owner's chose it, and one
cockpit-fixed choice is clearer than two. Its compass now stands over the
reticle's rest as the pilot's does.

**The target's marks sized by angle** (`vr_hud_place::target_marks`). In
each eye the Enhanced HUD's target box, its name, armour and range, the
lock's ring or diamond and the lead marker were drawn with a pen of the
eye's height over the desktop's 1,080 lines, so every mark subtended 2.50
times the desktop's angle on his Steam Frame (his trace's tangents: about
818 pixels a radian at the eye's middle, against the desktop's 935) and
2.06 on the stand-in's 100-degree eye; the brackets' 22-pixel floor stood
3.37 degrees off the target's middle against the desktop's 1.35. The box's
own half-size was already the original's angle in each eye (the extent
over the depth, through the eye's own projection). The rule now: the pen
is the eye's own pixels a radian times the angle wanted. **The default is
the head HUD's own scale** (`hud`): a pixel of the marks subtends what a
pixel of the status HUD's canvas does, 1,280 pixels over the HUD's 55
degrees, 0.76 of the desktop's angle, so the box's name reads at the size
of the HUD's own words; the HUD's width setting carries it. `desktop` is
the desktop's angle, a number a multiple of it (0.25 to 4), and `eye` the
old rule, the control (`MERCS_VR_TARGET_BOX_SCALE`, the launcher's
`-VrTargetBoxScale`). Measured (`the_marks_measured_in_each_eye`), the
brackets' clamp and a Mech's drawn box (sig2scn1's Kitfox, half extent
6.0 m):

| Eye | Rule | Times the desktop's angle | Brackets (degrees off the middle) | Lead ring | Box at 100 / 400 / 1,000 m |
| --- | --- | --- | --- | --- | --- |
| desktop 1920x1080, 60 degrees | | 1 | 1.35 to 3.67 | 0.55 | 3.43 / 1.35 / 1.35 |
| Steam Frame left eye, 2364 | eye (before) | 2.50 | 3.37 to 9.13 | 1.38 | 3.43 / 3.37 / 3.37 |
| Steam Frame left eye, 2364 | 1.4 | 1.40 | 1.89 to 5.13 | 0.77 | 3.43 / 1.89 / 1.89 |
| Steam Frame left eye, 2364 | desktop | 1.00 | 1.35 to 3.67 | 0.55 | 3.43 / 1.35 / 1.35 |
| Steam Frame left eye, 2364 | hud (default) | 0.76 | 1.03 to 2.79 | 0.42 | 2.79 / 1.03 / 1.03 |

Under `hud` the brackets' 60-pixel ceiling (2.79 degrees) is below a Mech's
own 3.4 degrees at 100 m, so a near Mech's box is held smaller than the
Mech, as the desktop's is from about 95 m in; `desktop` keeps the
desktop's ceiling. **The scene-depth aim mark** over the reticle in each
eye (four strokes 9 to 22 pixels out, 1.4 to 3.4 degrees on the Frame
before) takes the same pen, so it keeps the desktop's proportion to the
box: at `hud` 0.4 to 1.0 degrees. Not changed: the desktop and the status
HUD's planes. The original's HUD is not drawn in a headset at all: a
Classic flight in a headset shows the aim mark alone.

`--probe vr-box-review` draws the desktop's frame and a headset eye
through the frame's own path (`compose_hardware_views` with the eye as its
one view, the Frame's left lens at 2,364 pixels) at 100, 400 and 1,000 m
from sig2scn1's Kitfox under each rule, from one state; its `boxes.json`
reads the drawn halves as the table does (95 m: the desktop's box 3.61
degrees, the eye's 3.64 under `eye`, `1.4` and `desktop`, 2.79 under
`hud`; 395 and 995 m: 1.35 on the desktop, 3.37 / 1.89 / 1.35 / 1.03 in
the eye).

**Classic's box has no floor** (the owner's Q16 of stage 3, "we'll follow
the original under classic"; recorded in [hud.md](../behavior/hud.md),
*The target boxes*, and ADR 0019's presentation row): neither build floors
an actor's box, so `target_anchor::Floor` follows the HUD the flight draws,
none under the original's HUD, this client's eight under the Enhanced HUD,
whose brackets never reach it; `MERCS_TARGET_BOX_FLOOR=none|8` for a
flight. A desktop matter: the original's HUD is not drawn in a headset.

Presentation only: nothing reaches the simulation, a replay or the
desktop's frame (but for Classic's floor, which is the desktop's original
HUD). Verification is recorded in the B8 worker report.

### 24. The cockpit-fixed layout the default, its lower panels clear of the displays, and Classic's HUD in a headset (B9)

Proposed, 2026-10-18 (section number a placeholder for the coordinator).
The owner flew stage 4 (`wave5-stage4-r8.exe`, three headset flights, two
on Pilot and one on the cockpit layout) and answered its Q5: "Alright, the
cockpit layout might actually be the better default. I think we should
keep pilot (follows the horizon) as an option, but Pilot (fixed in the
cockpit) can be the default option. With that said, we may want to raise
the positions of the two lower hud elements (weapon list and own mech
damage status) up a bit to ensure that they're clear of the MFDs when
running in 'fixed in the cockpit' mode." Of his own `graphics.json`
(B8's stamp 3, naming `horizon` since 2026-10-17 23:45): "yes, the saved
layout can be fixed up to correctly set the cockpit default." And Q4,
Classic in a headset, after the coordinator's two cautions (the box at
the world's depth, the plane locked): "The target box should be drawn per
eye at the world's depth, I agree, and I agree that the plane should be
locked as well. I think fixed should probably be the default with an
option to enable horizon as well."

**The cockpit-fixed layout is the default** (`Layout::Cockpit`, "Pilot
(fixed in the cockpit)", first in the menus, "Pilot (follows the horizon)"
beside it). A `graphics.json` stamped before `CHOICE_STAMP` (4) moves once
to `cockpit`, whatever layout it names (B8's single plane among them),
stamped and written back, the log saying what moved; one already naming
`cockpit` is stamped and not written; every layout chosen after the stamp
stays (`a_saved_layout_moves_once_to_the_cockpit`; a copy of his own file
in `the_owners_saved_layout_moves_once_to_the_cockpit` (since 2026-12-08 a block of
`the_saved_head_hud_moves_once_by_its_stamp`): `horizon` at stamp
3 reads at `cockpit` and stamp 4, nothing else of his moved, and read
again nothing is written). His file itself is touched by neither the
build nor its evidence; his first launch of a build with this stamp moves
it.

**The lower panels clear the displays.** Fixed in the cockpit, the weapons
table and the own Mech's card stand `lift` degrees higher than the pilot's
layout puts them (`layout::lifted`, their yaw, distance, size and lean
kept); the pilot's layout, following the horizon, is unchanged. The lift
is measured as the client draws it
(`the_cockpit_layouts_lower_panels_clear_the_displays`): the Catapult's
package (the one cockpit with displays; the archive's shells have none)
about its eye in the model's axes; the dash's three displays found from
their screen faces and decal rectangles (`map_mfd::Display::of_channel`),
each display's housing the screen and bezel triangles within its page's
slab; the cockpit-fixed planes at the default distance and width in the
same axes; each panel's real extent (the populated Quiet HUD); and along
each panel's lower edge its pitch from the reference eye against the
housing's top at that yaw (the highest line of sight at that yaw meeting
it), degrees:

| Display | Middle (yaw) | Screen's top corners | Housing's top ahead of it |
| --- | --- | --- | --- |
| left (medium) | -35.6 | -14.8, -17.4 | -13.0 |
| centre (large) | 0 | -15.6, -15.6 | -12.8 |
| right (medium) | +35.6 | -17.4, -14.8 | -13.0 |

| Lift | Weapons table's foot over the displays (its lowest point) | Own Mech's card's (its lowest point) |
| --- | --- | --- |
| 0 (B8's, the pilot's places) | -6.13 (-19.19) | -6.78 (-20.64) |
| 8 (the default) | +1.87 (-11.53) | +1.22 (-12.64) |

Unlifted, both feet stand over a display, the weapons table's over the
right one and the own card's over the left (the control). The default,
`DEFAULT_LIFT_DEGREES` 8, is the least half degree that clears both by
the margin, `LIFT_MARGIN_DEGREES` 1 (about a bezel's height seen from the
eye). One lift serves every cockpit the client draws, since only the
Catapult's has displays. `MERCS_VR_HUD_LIFT=<degrees>` (0 to 20; 0 is
B8's places, the control) and the launcher's `-VrHudLift` step it; the
log says the lift once a flight.

**Classic's HUD in a headset** (`vr_hud_place::classic`). Under the
original's HUD a headset drew no HUD, only the green aim cross: the
original's HUD is a desktop overlay in the frame's own pixels. Now it is
drawn on one plane ahead, N06's single plane at the head HUD's distance
and width (10 m and 55 degrees by default, his wave 4 Q14): the recovered
drawing (`hud_original::draw_on`, as the desktop composes it, with its
start-up and shutdown sets and its palette) into a canvas of the
original's own largest frame, 1024 by 768, whose art variant it draws one
to one; the canvas is seen on the plane through each eye, with no depth
test, as the menu is (`Hardware::vr_panel`). On the stand-in's 100-degree
eye a canvas pixel is 1.008 eye pixels at 55 degrees; the log gives the
eye's figure and the font's height in eye pixels each flight.

**Legibility at 55 degrees**: the art's font is 14 canvas pixels tall, so
in the stand-in's 2,364-pixel eye 14.1 pixels (the review's frames read
cleanly: weapon names, altitude, speed, the compass's numbers), in the
owner's Steam Frame (818 pixels a radian at 2,364, his trace's tangents)
0.83 eye pixels a canvas pixel and 11.6 pixels tall, and in a 1,182-pixel
stand-in eye 7.1 pixels, where the radar's one-pixel lines grow faint
under the panel's linear filter (no reduced levels). 55 degrees is the
recommended start; about 64 would draw the canvas one to one on the
Frame. The plane is 42.6 degrees tall, so its lower edge stands 21.3
below the cockpit's forward: with the Catapult's cockpit the original's
bottom row (the panes, the heat bars, the wireframe) lies over the dash
and the tops of its displays, as on the desktop it lies over the frame's
foot.

- **Locked, never rolling with the head**: fixed in the cockpit by default
  (ahead of the cockpit's eye along its forward; it rides the cockpit's
  bounce and jolt as what else is fixed in it does, section 21, and is
  seen through each eye's cockpit pass), or held to the horizon (it turns
  with the head's heading and stays level at the eye's height). With the
  head turned 30 either way or pitched 20 up or down, the fixed plane's
  middle stays on the cockpit's forward to 0.01 degree and the held one's
  on the head's heading, level; neither rolls
  (`each_lock_holds_the_plane_where_it_says`). The setting is
  `graphics.json`'s `vr_hud.classic` (`cockpit` or `horizon`): the mission
  menu's *HUD layout* row under the original's HUD and the Graphics tab's
  *Classic's HUD in a headset*. `MERCS_VR_CLASSIC_HUD=cockpit|horizon|off`
  wins over it (`off` draws what a headset drew before, the control), and
  the launcher's `-VrClassicHud` sets it.
- **What marks the world stays off the plane.** On the stand-in's eye the
  two eyes see a point of the plane 10 m out 6.3 pixels apart (6.4 cm at
  10 m) and a target 0.63 pixels apart at 100 m, 0.06 at 1,000 m, so a box
  drawn on the plane would stand about 3 pixels (0.18 degrees) off its
  target in each eye, in opposite directions, and fuse at 10 m rather than
  on the target (`a_mark_on_the_plane_would_stand_off_its_target_in_each_eye`).
  The census of what `draw_on` draws, sorted:

| Drawn | Where | Why |
| --- | --- | --- |
| message bar, Command Computer, tracking line | plane | placed by the frame |
| weapon columns and labels, the six panes, target readout, objectives, AUTOPILOT, MASC | plane | placed by the frame |
| compass, radar and its blips | plane | instruments placed by the frame (the blips are the radar's own plan) |
| target's edge marker (the target off the plane) | plane, at its edge | a direction at the HUD's edge, not a place: the target projected against the plane as a screen (`classic::screen_view`), as the desktop projects it against its frame |
| reticle | per eye | at the aim; the original's own reticle in place of the green cross |
| target box's corners, a nav point's shape | per eye | round the target, each eye's own projection and half-size |
| lock-on flourish | per eye | closing onto the target: stepped against the plane as a screen, each ring moved to where the eye sees the target, at the eye's scale |
| shot marks (an instrument, off by default) | per eye | at each shot |

- Each eye's marks are drawn by `hud_original::draw_marks_on` (the same
  gates and order as `draw_on`, clipped to the eye) at the plane's own
  scale in that eye, so they keep the desktop's proportion to the panels;
  `MERCS_VR_TARGET_BOX_SCALE` (the Enhanced marks') does not reach them.
  The plane's state is `draw_on`'s with those marks left out
  (`classic::panels_of`); `the_marks_alone_are_the_full_draws_marks`
  holds the panels then the marks to the whole draw's pixels.
- **Not drawn on the plane**: the pictures the desktop renders into its
  frame under the HUD: the target pane's view of the target (mode 8),
  whose black ground and readout the plane shows, and a pane set to a
  camera view (modes 3 to 7), empty on the plane (none opens in one).
- Classic's desktop frames and the Enhanced HUD in a headset are
  untouched; none of it runs on the desktop or under the Enhanced HUD.

`--probe vr-classic-review` draws the two eyes side by side through the
headset's path at 100, 400 and 1,000 m from a chassis it locks, under
each lock and five looks (ahead, 30 either way, 20 up and down), and
writes where each eye projects the target and the plane's middle
(`marks.json`).

Presentation only: nothing reaches the simulation, a recording, a replay
or the desktop's frame. The Classic lock and the lift are the machine's
(`graphics.json` and a lever), not the career's, so no `RULE` version
stores them; which HUD a flight draws is already stored
(`Presentation::hud`, `RULE` 11). Verification is recorded in the B9
worker report.

### 25. Quiet's console clear of the centre display, the panes' pictures on Classic's plane, and the tail split (B10)

Proposed, 2026-10-18 (section number a placeholder for the coordinator).
The owner flew stage 5 (`wave5-stage5-w10.exe`; his headset flights
`wave5-stage5-h-sig2scn1-20261018-164418`, Enhanced, and
`wave5-stage5-k-sig2scn1-20261018-164749`, Classic) and answered its Q6:
"Yes, I think they can probably come up a bit too, just enough to clear
the top of the centre MFD should be good enough", and its Q8: "I didn't
actually see it in the headset on the run, I got the 2D paper doll graphic
for my own damage condition and my target's damage condition. I would like
to render the target's picture into the plane though".

**The console clears the centre display.** Fixed in the cockpit, the Quiet
cockpit's console (the speed bar, the radar and the heat bar) stands
`console_lift` degrees higher than the pilot's layout puts it
(`layout::console_lifted`, its yaw, distance, size and lean kept); nothing
else moves, and the pilot's layout, following the horizon, is unchanged.
Measured as section 24 measured the lower panels
(`the_cockpit_layouts_console_clears_the_centre_display`): the Catapult's
package about its eye, the centre display's housing (screen and bezel,
`map_mfd::Display::of_channel`), the cockpit-fixed planes at the default
distance and width, the console's real extent in the populated Quiet HUD,
and along its lower edge its pitch from the reference eye against the
housing's top at that yaw, degrees:

| Console lift | Its foot over the centre display's housing | The console's span (pitch) |
| --- | --- | --- |
| 0 (B9's, the pilot's place) | -10.22 | -23.02 to -11.74 |
| 11.5 (the default) | +1.25 | -11.52 to -0.49 |

The housing's top ahead is -12.81 (the screen's top corners -15.55). The
foot runs from -13.5 to +14.0 of yaw and crosses no side display.
`DEFAULT_CONSOLE_LIFT_DEGREES`, 11.5, is the least half degree that clears
it by section 24's margin, `LIFT_MARGIN_DEGREES` 1 (at 11 the foot clears
by 0.76). **The consequence**: the lifted console's top stands half a
degree under the reticle's rest, over the lower 7 degrees of the
head-locked centre square (whose lowest drawn point is -7.6 at rest), and
level with the lifted weapons table and own Mech's card beside it (their
feet at -10.1 and -10.4). `MERCS_VR_HUD_CONSOLE_LIFT=<degrees>` (0 to 20; 0
is B9's place, the control) steps it; the log says it once a flight.

**What his Classic flight drew in the target pane.** The plane's state is
`Client::hud_original`'s, whose `target_pane_rendered` only the desktop's
pane pass (`render_view_panes`) sets; B9's plane never ran that pass, so
the recovered drawing took the target pane's software path
(`hud_original::target_pane`): the target's wireframe where its damage is
known, `NULLOBJ` where it is not, the black ground and outline with no
target. His Classic flight replayed on the stand-in with the panes' lever
off (B9's plane; the full replay with them on matched 143 of 143
checkpoints) shows
both: before his first target, the black, outlined square B9 described;
from his first `TargetNext` on, the target's wireframe in the pane's
damage colours over the world, with no black ground (the paper doll he
saw).

**The panes' pictures on the plane** (`classic::render_panes`): before the
panels are drawn into the plane's canvas, the desktop's own pass
(`render_view_panes`: the frame's blanks decided, each pane in a picture
mode rendered into its rectangle, `target_pane_rendered` set) runs on the
software rasteriser over the canvas, which it writes opaque, so the panels
then outline the target pane over its picture as on the desktop, and a
camera pane (modes 3 to 7: the rear, own and down views, the map pane, the
weapon view) shows its view. The target's picture is the desktop's: its
object alone, from three chassis extents along the bearing, `K` 2.0, in
the pane's black. The software rasteriser's nearest fetch against the
desktop device's linear filter is the one difference of look.
`MERCS_VR_CLASSIC_PANES=off` leaves them out (B9's plane, the control).

**The stutter: the tail split.** His stage 4 and 5 headset traces
(B7's instrument, `vr_stalls.py`) hold 32 frames over 100 ms in five
flights, 29 of them 85 to 99% in `tail`, the rest of the window's redraw
after `xrEndFrame` returned, up to 1,663 ms of 1,676; four while paused
(the simulation held), 18 of the 29 with no page fault, none with a window
or device event. Normally the tail is 0.2 ms (p50) of an 11 ms frame. A
stall that landed on the thread at random would land where the frame
spends its time, so the tail is not chance: something in it waits or works.
What runs there is the trace's own row (the process's counters read, the
row formatted and written to its file), the rest of `VrFrames::end` (an
eye shot, the five-second report line), the GPU timers' frame end (their
timestamps resolved and submitted on the queue, a map asked for, the device
polled, what came back harvested and, every five seconds, two log lines),
the trace taking those timers (held rows written), and the redraw's end.
**It is the stretch of the frame in which the window's thread writes its
files and its log.**

So `vr_stall` now **splits the tail** by `Tail`'s marks into
`TAIL_PHASES` (`memory`, `row`, `end_rest`, `timer_submit`, `timer_poll`,
`timer_harvest`, `trace_gpu`, `rest`), reads **the thread's CPU time over
it** (`GetThreadTimes`, kernel and user: a tail the thread spent off the
processor is a wait, on a lock, the file system, a pipe or the driver; one
it spent running is work), and reads **the machine's memory** beside the
process's (`GlobalMemoryStatusEx`: available physical memory and commit
left), for the paging hypothesis. The trace gains `tail_phase`,
`tail_kernel_ms`, `tail_user_ms`, `available_physical_mb`,
`commit_left_mb` and `tail_<phase>_ms`; the stall line names the tail's
largest phase and the thread's time; `vr_stalls.py` prints them. The GPU
timers' moments come back in their frame (`FlightFrame::moments`) so the
hardware module stays free of the instrument.

**Its controls on the stand-in**: a stdout pipe its reader stops draining
for 30 s stalls the loop 9.36 s, named `tail` (100%), of the tail
`end_rest` (the five-second report's line waiting on the pipe), the thread
running 15.6 ms of it, 0 in the kernel: a wait. Each eye shot the
stand-in writes stalls it 0.54 to 0.65 s, named `tail`, `end_rest`, the
thread running 484 to 578 ms of it, 140,000 to 168,000 page faults: work.
His two stage 5 flights replayed on the stand-in in their own environments
(143 of 143 and 168 of 168 checkpoints, 14,339 and 17,917 frames, the GPU
timers on, the output read as the launcher reads it) stall nowhere but at
their eye shots: the stutter does not reproduce here, as B6 and B7 found.

**The hypotheses** his next headset flight with the trace on decides
between, by the tail's phase and the thread's time: (1) the thread waits
on a write, the trace's own rows to its file (`row`, `trace_gpu`) or the
log's lines to the launcher's pipe (`end_rest`, `timer_harvest`), the
tail being where the window's thread does its writing and the pipe
control's signature being his (the tail, no event, no fault, paused or
not); (2) it waits in the driver on the GPU timers' submit or poll
(`timer_submit`, `timer_poll`) after the runtime's compositor has the GPU;
(3) paging, which 18 of the 29 with no fault argue against, now read
beside the machine's free memory and commit. Nothing is fixed: the cause
is not demonstrated.

Presentation and instrument only: nothing reaches the simulation, a
recording, a replay or the desktop's frame; the console lift and the panes'
lever are the machine's, not the career's, so no `RULE` version stores
them. Verification is recorded in the B10 worker report.

### 26. The trace's rows written off the window's thread, the GPU timers shown not to wait, and Quiet's console lower and pitched forward (B11)

Proposed, 2026-10-19 (section number a placeholder for the coordinator).
The owner flew stage 6 (`wave5-stage6.exe`; his headset flights
`wave5-stage6-h-sig2scn1-20261019-023504`, Enhanced, and
`wave5-stage6-k-sig2scn1-20261019-023723`, Classic) and answered its Q7,
the stutter: "Flown once in H and once in K, so you should have the data you
need. I think I noticed one stutter in K", and its Q5, Quiet's console at
section 25's 11.5 degrees: "It's an improvement, however it is much too
close to the reticle now. I'm inclied to say that we lower it a bit
(-ConsoleLift 9) and pitch it forward a little more to give us a bit more
vertical space to work with there. I think that it will still read alright
in VR with that change."

**What his traces say.** Section 25's tail split finds one frame over
100 ms in each flight: 139.6 ms (H, tick 14816) and 272.2 ms (K, tick
10558, the one he felt), 92% and 95% of each in the tail, and of the tail
128.1 and 259.3 ms in `trace_gpu`, the thread running none of it
(`GetThreadTimes` 0.0 ms, whose resolution is the 15.6 ms clock tick): a
wait. `trace_gpu` is not the GPU timers' wait. It runs from the timers'
frame end's return to the end of `Trace::gpu`: the trace matching the
timings that came back to its held rows, and **writing the rows that are
done to its file**. It makes no call on the GPU. The timers' own frame end
(`GpuTimer::end_flight`) resolves the frame's timestamps and submits the
copy, asks for the map, polls the device without a wait
(`PollType::Poll`) and harvests what is mapped, leaving the rest for a
later frame; those are the tail's `timer_submit`, `timer_poll` and
`timer_harvest`, at most 0.92, 0.34 and 0.54 ms in his two flights. A
frame begun while every one of the four query sets is still in flight goes
untimed and is counted.

**The file write, demonstrated.** The trace wrote through `std`'s
`BufWriter` of 8 KiB, which calls the file system only when the next piece
of a row does not fit (the rows are about 2.2 KB, so about every third row)
and at every 90th row's flush. Replaying that buffer over the bytes of his
trace files says which frames' tails called the file system
(`scratch` scripts `writes.py`, `lagfit.py`, `census_writes.py`; evidence in
the B11 report):

- the phase's own time follows the writes: in both stage 6 flights
  `trace_gpu`'s median is 0.038 ms on a frame whose tail wrote and 0.014 on
  one that did not (90th percentile 0.072 and 0.060 against 0.020), at that
  offset only (a frame's tail writes the row of the frame before it, whose
  timings have just come back), and the tail's `row`, which writes nothing
  while the timers run, shows no difference at any offset;
- **every one of the 34 frames over 100 ms** in his seven traced headset
  flights of stages 4 to 6 (section 25's 32 and stage 6's two) fell on a
  frame whose tail called the file system. The calls come every third row,
  so one in three would by chance; 34 of 34 is not chance. 31 of the 34
  stalled in the tail itself; the other three (76 ms in the composition with
  as long a GPU frame, 1.24 s in the frame's end with as long a GPU frame,
  471 ms in the simulation's steps) stalled later in a frame whose tail had
  written, and how is not shown.

Why his machine's file system holds a write for 0.1 to 1.7 s (a scanner,
the cache manager, the disk) is not shown, and the fix does not need it:
**the window's thread no longer writes the trace.** `vr_trace::writer`
hands each formatted row to a writer thread over a bounded queue
(`QUEUE_ROWS`, 4,096 rows, some 45 s at 90 Hz) with `try_send`, so the
frame never waits on the file; a row the queue has no room for is dropped
and counted. The writer flushes every 90 rows, as before, into a buffer of
1 MiB. `MERCS_VR_TRACE_WRITER=inline` writes on the window's thread as
before (the control). The trace's last log line now counts the rows
written, the rows dropped, and the frames whose GPU timings were not taken
(every set in flight) or were not back within `GPU_LAG` (8) frames, which
are written without them, as before.

**The controls.** Over a file system that holds every call 60 ms (a test
double), 200 frames' tails as the flight runs them with the GPU timers on
(`the_trace_never_waits_on_its_file`): written on the window's thread, 10
of the 200 tails waited the hold (the longest 78 ms); on the writer's
thread none did (the longest 0.4 ms), though the writer called the held
file system three times as the frames ran, and every row reached the file
in order after the header. Twenty rows behind a queue of two and a file
system holding each call 300 ms: none waits (the longest hand-over 3
microseconds), two are written and 18 dropped and counted. **The GPU
timers**, on a GPU held 267 ms a frame by the profile's hold triangles
(`a_flights_timers_never_wait_on_a_busy_gpu`): six flight frames' begins
and ends took 0.0 to 0.7 ms each (0 waits a frame), no frame's timings came
back at its own end, the first four's (the ring's sets) came back at a
later end once the GPU was done, and the last two, finding every set in
flight, went untimed and counted; the control, the frame end's poll waiting
on the device, took 281 to 296 ms at every end (one wait a frame) and took
each frame's timings at its own end.

Whether a flight without the trace stutters at all is not answered by
these traces (every traced flight wrote the file); after this change a
traced flight's frames do not wait on the file, so his next traced flight
answers it: a stall left is something else's, and the split names it.

**Quiet's console lower and pitched forward.** Fixed in the cockpit, the
console (the speed bar, the radar and the heat bar) now stands
`DEFAULT_CONSOLE_LIFT_DEGREES` = 9 degrees over the pilot's place (his
`-ConsoleLift 9`; section 25's 11.5 is kept as
`CLEARING_CONSOLE_LIFT_DEGREES`, the least that clears the centre display),
and its face tilts up `DEFAULT_CONSOLE_TILT_DEGREES` = 24 degrees
(`layout::console_tilted`: turned about its own across axis, which it
keeps, standing on its foot, its pin; the approved placement's 16, his Q19
of stage 2b, "a little more": halfway back to the 32 he first placed and
found to flatten the radar). Measured as section 25 measured it, from the
Catapult's reference eye, degrees, the text in the stand-in's eye of 2364
pixels:

| Lift, tilt | Its foot over the centre display's housing | Its span (pitch) | Its top under the reticle's rest | Its text, least and median (px an eye) |
| --- | --- | --- | --- | --- |
| 11.5, 16 (section 25, flown) | +1.25 | -11.52 to -0.49 | 0.49 | 6.0, 7.4 |
| 9, 16 (the lift alone) | -1.22 | -14.02 to -2.94 | 2.94 | 6.1, 7.4 |
| 9, 20 | -1.21 | -14.02 to -3.30 | 3.30 | 5.8, 7.1 |
| **9, 24 (the default)** | -1.21 | -14.01 to -3.70 | 3.70 | 5.5, 6.7 |
| 9, 28 | -1.20 | -14.01 to -4.14 | 4.14 | 5.2, 6.4 |
| 9, 32 | -1.19 | -14.00 to -4.61 | 4.61 | 4.9, 6.0 |

At 9 the console's foot stands 1.2 degrees into the housing's top, on the
bezel, about 1.5 over the screen's own top edge (-15.55), as he chose; the
tilt turns it about that foot (its clearance unchanged to 0.03). Its top
now stands 3.7 degrees under the reticle's rest, 3.2 more room than
section 25's; it still reaches 3.9 degrees into the head-locked centre
square (whose foot is at -7.6), as section 25's reached 7.1. Its text
keeps 92% of section 25's least height and 91% of its median (the test
holds it to 85%); the weapons table and the own Mech's card beside it are
unchanged (their feet at -10.1 and -10.4).

`MERCS_VR_HUD_CONSOLE_TILT=<degrees>` (0 to 60; 16 is the placement's,
the control) steps the tilt and `MERCS_VR_HUD_CONSOLE_LIFT` the lift; each
is said once a flight. The pilot's layout, following the horizon, is
unchanged; nothing else moves.

Presentation and instrument only: nothing reaches the simulation, a
recording, a replay or the desktop's frame; the console's tilt and the
trace's writer are the machine's, not the career's, so no `RULE` version
stores them. Verification is recorded in the B11 worker report.

### 27. Quiet's console tilted 40 degrees, the tilt he flew (B12)

The owner's Q10 of stage 7, after flying section 26's levers in the headset
over several sessions: "I tested it at several levels across multiple
sessions just now and have decided that -ConsoleTilt 40 is good in VR. Lets
use that." Fixed in the cockpit, the Quiet console's face now tilts up
`DEFAULT_CONSOLE_TILT_DEGREES` = 40 degrees by default; the lift stays 9.
Measured as sections 25 and 26 measured it (the Catapult's reference eye,
degrees; the text in the stand-in's 2364-pixel eye):

| Lift, tilt | Its foot over the centre display's housing | Its span (pitch) | Its top under the reticle's rest | Its text, least and median (px an eye) |
| --- | --- | --- | --- | --- |
| 9, 24 (section 26, flown) | -1.21 | -14.01 to -3.70 | 3.70 | 5.5, 6.7 |
| 9, 36 | -1.18 | -13.99 to -5.10 | 5.10 | 4.6, 5.6 |
| **9, 40 (the default)** | -1.17 | -13.98 to -5.63 | 5.63 | 4.3, 5.3 |
| 9, 44 | -1.16 | -13.97 to -6.17 | 6.17 | 4.0, 4.9 |

The tilt turns the console about its foot, so the foot stays on the
centre display's bezel (its clearance unchanged to 0.04) and off the side
displays. Its top now stands 5.6 degrees under the reticle's rest, 1.9 more
than section 26's; it reaches 2.0 degrees into the head-locked centre
square (whose foot is at -7.6), where section 26's reached 3.9. The
weapons table and the own Mech's card beside it are unchanged (their feet
at -10.1 and -10.4). Nothing newly clips or overlaps. Its text keeps 78% of
section 26's height (least and median), 71% of section 25's; the owner
judged it in the headset, so the measure prints the height and no longer
floors it (section 26's 85% floor is asserted for 24).
`MERCS_VR_HUD_CONSOLE_TILT=24` gives section 26's console back to the
pixel. Presentation only, the machine's: no `RULE` version. Verification is
recorded in the B12 worker report.

### 28. The centre square at the eyes' middle (round nine, the fleet's `vr-box` lane)

The owner, flying round eight's net game in the headset (`-Case H`,
`FLIGHT_CHECKLIST_8.md`): "when looking directly at the crosshair, there
is a clear vertical offset of the HUD box that tracks with the head
position, the bottom of the box is vertically aligned with the crosshair
while the crosshair is centred on the headset's screens ... so the box
needs to be lowered vertically to correctly align there."

**Which box.** The one that tracks the head is the Enhanced HUD's centre,
the square he named in B8 ("we'll keep the center square tracking to the
head"): the two tall brackets about the crosshair, with the speed and heat
boxes over them, the fire groups' lines and the target's range beside
them. In every layout it stands head-locked on N06's spot ([`CENTRE`] in
`vr_hud_layout.rs`: yaw 0, pitch 0), its canvas's middle on the head's
axis, the mean of the eyes' forwards (`vr_hud_place::head_frame`). The
brackets run from canvas row 388 to 700 about the middle at 540, 7.05
degrees over it and 7.41 under at the default 55 degrees. The crosshair is
not on that plane: `vr_hud::draw` projects it per eye from the
simulation's aim, so it moves in view as the head moves, as the target's
box and the lead do.

**Why its foot met the crosshair.** The head's axis is not the middle of
what a headset's eye sees. OpenXR gives each eye's field as four angles
about its pose's forward, and the owner's Steam Frame's (round eight's
`vr-trace.csv`, `e0_fov_*` and `e1_fov_*`, the same in every frame) are
49.7 degrees up and 59.7 down in both eyes (58.9 out and 50.5 in): ten
degrees more below the axis than above. Both eyes alike, so the two views
do not cancel it as they cancel the eyes' outward lean. The trace's own
columns show it: the HUD's middle at row 963 of the eye's 2,364, the
frame's middle row 1,182. Where the eye sees the middle of its field
depends on the lens; the middle of the field's angles stands 5.0 degrees
under the axis, the middle of its tangents (the rendered frame's middle
row) 15.0. With the crosshair "centred on the screens", the square's
middle stood 5 to 15 degrees over it, and its foot, 7.4 under its middle,
on or near the crosshair. The desktop and a symmetric eye (the stand-in's
50 each way) have their middle on the axis, so nothing showed it there.

**The rule.** The centre's plane is pitched down, in the head's own axes,
from the head's axis to **the eyes' own vertical middle**: each eye's
field halfway between its top and bottom angles, the two eyes' mean
(`vr_hud_place::lens_middle_degrees`; 4.95 degrees on the Steam Frame).
The angles' middle, not the tangents': it is the middle of the field as
the eye measures it, and the nearer of the two to his report (the foot
on the crosshair is 7.4 under the axis; the tangents' middle would put the
crosshair a whole half-square under the foot). Everything that goes with
the centre goes with it (in the Active cockpit the cards and the console,
CRITICAL DAMAGE, the mode's indicator); the placed elements (the compass,
the weapons table, the lance list and Quiet's cards) keep their places,
and the dash glance still fades the centre where it did. The drop is an
angle of the eyes, so a wider HUD does not spread it as it spreads the
placed spots (`vr_hud_layout::centre_plane`).

**A setting, because a look is not a derivation.** The eye's sense of
"centred" is the lens's, which no angle in the runtime's report pins down.
So the drop is `graphics.json`'s `vr_hud.centre_drop`: absent or `null`
for the eyes' middle (every file from before it), or whole degrees under
the head's axis. The mission menu's Options page in a headset steps it
(*Centre height*: the eyes' middle, then 0, 3, 5, 7, 9, 12 degrees), as
does the Graphics tab's VR rows (*The centre's height, degrees down*:
EYES, 0, 3, 5, 7, 9, 12). `MERCS_VR_HUD_CENTRE_DROP` wins while set:
`lens`, `axis` (0, the control: what round eight drew, to the bit) or
whole degrees, 0 to 20. The log says once a flight where the centre stood
and the eye's field it was measured against; the trace's `hud_px` and
`hud_py` are now the drawn centre's middle (they were N06's single
plane's, which a layout does not draw).

**Not changed.** The single plane (`Layout::Single`, N06's and N15's, and
V5's cockpit anchor) stays on the head's axis, the control. Classic's HUD
in a headset (section 24) is fixed in the cockpit or held to the horizon,
never pitched with the head, and its marks are per eye in the world: it
does not show the fault and nothing of it moves. The crosshair, the
target's box and the lead stay per eye on the aim and the actors. The
desktop never runs any of this. Presentation only, the machine's: no
`RULE` version, nothing the simulation reads.

**Evidence.** `vr_hud_layout_tests::the_centre_stands_at_the_eyes_middle_through_an_asymmetric_lens`
(CPU): through the Steam Frame's angles, at rest and at two turned and
rolled heads, the centre's middle stands at the eyes' middle in each eye
to within 0.1 degree and the brackets about it evenly (their top 7.13 and
6.97 degrees over the middle in the two eyes, their foot 7.34 and 7.49
under it: the brackets' own 152 and 160 rows, and the eyes' middles 0.15
apart); the control (`centre_drop` 0) puts the middle 4.95 degrees over
it, the brackets' top 12.07 over it and their foot only 2.39 under it,
the owner's "bottom of the box" on the crosshair. On the stand-in's
symmetric eyes the default is the axis, as before. The GPU stills,
`vr_frames::eye_tests::r9_the_centre_square_stands_about_the_crosshair_through_his_lenses`
(the archive's `sig2scn1` from the remade Catapult, the stand-in's device,
each eye 1024 square through his lenses): the aim at rest stands on the
head's axis, 4.95 degrees over the eyes' middle, so the head is pitched
up 4.95 degrees to bring the crosshair to the middle, as he did. There,
before, the centre's middle stands 30.6 rows (eye 0) and 30.7 (eye 1) over
the crosshair, the brackets' foot about 15 rows under it; after, 0.0 rows in
both, the brackets evenly about it. The stills, and a crop of eye 0 before
over after at three times, are in `<lane-scratch>\vr-box\r9-stills\`
(`views\r9-<before|after|bare>-eye<k>.png`, `r9-sheet-eye0.png`).

**A consequence to look at.** Section 27 measured Quiet's console, fixed
in the cockpit under the reticle's rest, reaching 2.0 degrees into the
centre square with the head level. With the head level the square now
stands 4.95 degrees lower (its foot at -12.4 against the cockpit's
forward), so the console's top reaches about 6.8 degrees into it. With the
crosshair centred as he flies, the head about 5 degrees up, the square
stands where section 27 measured it, and the overlap is its 2.0.
