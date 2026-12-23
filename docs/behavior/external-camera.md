# The outside camera, and what a death does to it

Read 2026-10-01 from `mercsw.dll` (headless Ghidra and a capstone index,
kept local). This is the original's **camera mode 1**, the camera its
`COCKPIT_VIEW` key (`c`, action 20) toggles to in flight and the one a
player's death forces. The key file calls its controls *track*.

## Where the mode lives

- **The camera's mode is `[0x100A6E40]`**, written only by the setter
  `0x10023385`. `[0x10090300]` is **not** the mode: it holds the mode the
  camera ran last frame, which each mode's function compares against to
  know its first frame.
- **After the death latch `[0x100AD360]` the setter ignores what it is
  asked for** and uses `[0x1009030C]`, which starts at −1 and is set to 1
  the first time; nothing else writes it. So from the death on the camera
  stays in mode 1, and neither the keys, the ordnance view nor the ejection
  hold can move it. **The substitution needs a call, and an ejection makes
  none** (corrected 2026-10-01): the ejected arm only sets the latch once
  its five seconds are out, and none of the setter's fifteen callers runs
  for a dead player each frame (`COCKPIT_VIEW` is refused for a destroyed
  Mech), so an ejected pilot's camera stays in mode 4 (*Mode 4*, below).
  Only `F10` with a live projectile would reach mode 1.
- **Each frame** (`0x100465AE`) runs the player pass (whose destroyed arm,
  `0x1003B876`, asks for mode 1), then the camera update `0x100230D9`,
  which switches on the mode (mode 1 is `0x100237C0`), then the ending's
  sequencer `0x10026391`. The sequencer's `0x1002351E(0, 1)` makes the
  player the camera's subject and sets `[0x10090300]` to −1, so mode 1
  starts again next frame **from wherever the camera already is**: there is
  no jump.
- Entering mode 1 alive posts computer line 17, *External camera engaged*;
  a death does not. **Built 2026-10-01** (`Client::step_outside_camera`):
  the outside camera stops while another camera holds the view, so coming
  back to it is its first frame again, line 17 and the ease out with it.

## Mode 1, each frame

All in world units (a centimetre) and on the simulation's clock: a rate is
the frame's tick count (`[0x100A6644]`) times its per-second figure over
181, so the camera does not depend on the frame rate.

- **The subject point is the subject's aim node** (its `EYEO`), the
  cockpit's eye. Once the subject is dead its angles come from that node
  too.
- **The distance `[0x100A6E2C]`** is set once, while it is still zero, to
  **five times the collision radius** (`+0xE1C`) of object-table entry 0,
  40.5 m for an Atlas (radius 810). It is kept for the rest of the mission
  (the DLL is loaded fresh for each one; see project notes, *The
  host*), between toggles, and changes only by `track_distance_delta` (3600 a
  second either way), held between a 1.75th of it and four times it.
- **The height** starts at **an eighth of the distance** over the subject
  point, changes only by `track_height_delta` (3600 a second), held between
  minus the Mech's `MGEO` field 0 and four distances. The camera's goal is
  also raised until it stands **5 m above the ground under it, or 2 m
  where that ground is at or below zero**.
- **The orbit angle `[0x100902F4]`** starts at 180 and wraps at 360; only
  mode 1 touches it, so it keeps its value between uses. The camera's
  bearing from the subject is the subject's yaw less the orbit angle, and
  its goal is the distance along that bearing (in the movement code's
  forward basis), so 180 is **directly behind**.
- **The orbit's rate** comes from `eyepoint_pan_delta` (72 a second either
  way) in life. **Dead, and before the viewpoint banner
  (`[0x100A6E4C]` clear), it is forced to a quarter of a degree a tick**,
  45.25 a second, a turn in about eight seconds. The banner comes 0x16A
  ticks (2.0 s) after the death, so the forced orbit turns it about 90
  degrees; after that the pan input has it again.
- **Every axis eases**: each update closes the ticks elapsed over a time
  constant of the gap to its goal, and lands on it where that would pass
  it. Across (x, z) **0.5 s**, up (y) **0.7 s**, the look's yaw and pitch
  **0.2 s** (wrapped at 360). What eases is the camera's offset from the
  subject point, and its first frame starts from the camera's last position
  less that point: **out of the cockpit, from nothing, which is the camera
  emerging from the Mech**, 63% of the way out after 0.5 s and 95% after
  1.5 s. Orbiting at the death's rate the lag holds it at about 0.93 of the
  distance, some 21 degrees behind its goal (computed from the rates, not
  measured).
- **It looks at the subject point**, the yaw and pitch of the line from the
  camera to it, the pitch lowered by half of `eyepoint_tilt` (±16).
- **Its zoom is 1.0**, set on its first frame (`0x1002395A`, read
  2026-10-01; the ordnance view sets 2.0).
- **SPACEBAR** at the viewpoint banner (`0x1002351E(1, 0)`) moves the
  subject to the next actor; the same easing carries the camera across to
  it at the same distance.

Nothing grows the distance by itself: a camera that seems to draw away from
a wreck is the ease out, the eye point falling with the wreck, or the
player's own keys.

## The other modes, as far as seen

- **0 and 6** (`0x10023C23`, both through the table at `0x10023318`): the
  cockpit, with its look keys (*Mode 0: the glance*, below); 6 is set
  briefly around a render call (`0x1004F9C5`, `0x1004FCAF`).
- **2** (`0x10023EE7`): the free camera, a developer's (*Mode 2: the free
  camera*, below).
- **3** (`0x1002372F`): the ordnance view (*Mode 3: the ordnance view*,
  below).
- **4** (`0x10023E24`): the ejection view (*Mode 4: the ejection*,
  below).
- `TRACK_VIEW` (action 22) does nothing; `F7` and `F8` are the cockpit's
  look directions (field `+0x30` of `[0x1025F088]`), not camera modes.

## Which key file the game reads

**The shipped game reads `INPUTW.MAP`**, by that fixed name (`0x1002BD90`,
its `fopen` at `0x1002BDA4`), then a `GIDDIWIN\<device>.std` per active
device, neither of which binds a look or camera input. `INPUTW.MAP` is the
shell's (*mw2shell CockPit Config generated map file*). **`KEYBOARD.MAP`
and the other 1995 MAP files are never read**: no shipped DLL or EXE names
them. Read 2026-10-01; a player's own `giddiwin\configNN.cpc` could rebind.

`INPUTW.MAP` binds each cockpit look control together with its outside
camera twin, the camera's mode deciding which acts:

| Keys | In the cockpit (mode 0) | Outside (mode 1) |
| --- | --- | --- |
| keypad 7 / 9 (`Home` / `PageUp`) | `glance_left` / `glance_right` | `eyepoint_pan_minus` / `_plus` |
| Ctrl + grey left / right | `pilot_pan_minus` / `_plus` | `eyepoint_pan_minus` / `_plus` |
| Ctrl + grey down / up | `pilot_tilt_minus` / `_plus` | `track_height_minus` / `_plus` |
| `z` / Shift + `z` | `zoom_factor_plus` / `_minus` | `track_distance_minus` / `_plus` |
| keypad 5 | pilot and torso pan and tilt reset | — |

Nothing needs `Insert`. **The keypad-0 chords this client binds come from
`KEYBOARD.MAP`**, which the game never loads; the owner flew them and kept
them (2026-10-01). `glance_up` and `glance_down` are bound in no shipped
file the game reads.

## Mode 0: the glance

**The original has a cockpit glance** (read 2026-10-01; ADR 0044 had said
it has none, from `GAMEKEY.MAP` alone). The inputs are the 0x59-row table
at `0x10094628`; the glance flags are the bytes `0x100A7B5E` to
`0x100A7B61`, the pilot's tilt a float at `0x100A7B38` and its pan at
`0x100A7B3C`.

- **A glance replaces the pilot's pan** (`0x10023C7D`–`0x10023CCD`): left
  sets it to −70, right to +70, up sets the tilt to −50, down to +40, in
  degrees (the ease wraps at 360). One glance at a time, in that order; the
  pilot's tilt still applies during a left or right one.
- **Held** (measured): the glance inputs are not edge-triggered
  (`0x1002B8CE`), and each poll (`0x1002C516`) sets the flag from the key's
  state. On the first frame with none held after one, both pilot floats are
  zeroed (`[0x100A6E68]`, `0x10023CD9`–`0x10023D37`), so the view returns
  to the pilot's pan and tilt, normally ahead.
- **Eased** (`0x100253ED`): pan and tilt each close **elapsed ticks over
  36.2 of the gap** (a 0.2 s time constant, `0x10022F95`), snapping where
  that would overshoot: about 63% of the way at 0.2 s, 95% at 0.6 s
  (computed). Both eases restart from ahead on mode 0's first frame
  (`0x10023C27`–`0x10023C50`).
- **The camera alone turns** (`0x10023DC6`–`0x10023E14`): the eased pan
  is added to the camera's yaw and the tilt to its pitch, over the eye's
  pose; not after the death latch. A hit's jolt (*Mode 0: the hit jolt*,
  below) is added over the glance, which keeps easing through it.
  The aim does not turn; the HUD and the cockpit stay drawn (inferred:
  nothing else reads the values).
- **The pilot's pan and tilt** (`pilot_pan_*`, `pilot_tilt_*`, from
  `0x1002C266`) are a **latched** head turn: held, it accelerates to its
  stop at ±70 (pan) or ±60 (tilt) in about 0.2 to 0.3 s, and stays where
  released. `RESET_INPUTS` (`/`, `0x10027452`), keypad 5, and every return
  to the cockpit view (`0x10026D34`, `0x100266E8`) put it back ahead.

## Mode 0: the hit jolt

Read 2026-10-02 in both builds (16-bit `0x10032CFB`, 8-bit `0x10024A70`).
**A blow jolts the cockpit view: one fixed three-key sequence, never a
random shake.** The view moves along the blow's direction and its pitch is
kicked. Its size follows the direction alone: the damage, the heat, the
section and the weapon do not change it. `0x10022B1A` (6 ramps), taken
earlier for "a scripted camera path" (`mech-movement.md`), is its playback;
`0x10032CFB` is the only loader of its keys.

**Its three triggers**, all for the local player only, and the only three
callers in each build (a byte-level `E8`/`E9` scan, a packed-address search
of the file and the instruction index agree):

| Trigger | 16-bit | 8-bit | The vector |
| --- | --- | --- | --- |
| a projectile striking the player, after the damage dispatch | `0x10011625` | `0x1000BFEA` | the projectile's own velocity that tick (`+0xC/+0x10/+0x14`) |
| the landing helper, under its gate (an impact below −5.38 a tick, beside `MECMTNHD` / `MECMTNSF`) | `0x10032C4E` | `0x100249F0` | `(0, −vy, 0)`, so always straight up |
| running into something solid, in the physical update | `0x100394CE` | `0x10029AFC` | the contact's normal (`[0x100A66FC..704]`) |

The collision's gate: the player, in the cockpit (`[0x100A6E48]`), a
once-a-contact latch clear (`[0x100AD340]`, 8-bit `[0x1008A2B0]`, cleared
by an update with no contact), the speed estimate `(4·max + mid + min) / 4`
of `+0xE34..+0xE3C` over 2.0 (8-bit 3.05), and a contact that is not the
ground (a normal steeper than 45 degrees up with the feet less than
1,000 units over the ground under the Mech, `0x1003933A`, is ground).
Climbing onto an actor plays `0x105` and does not jolt **in a network game
only** (below); in single play that contact is ground or the ordinary arm.
Nothing in the jets' or an airborne Mech's state gates the arm, the latch
or the loader (read 2026-10-02, both builds). **A
splash, an effect's damage and a critical never jolt**, and the damage
dispatcher and the critical handler write none of the subject's angles
(`+0x5C..+0x6C`, swept whole): there is no kick to the aim.

**The keys** (`0x10032CFB`). Nothing is done if the player's object is
destroyed (object table `+0x14 & 2`) or a jolt is already running
(`[0x100A6E28]`, read by `0x10022F11`; 8-bit `[0x10083DA0]`): a blow inside
a jolt's 0.9 s adds nothing. The vector is normalised to `n`, then:

- the **pitch** kick `p` is `30·ny` degrees when `nx` and `nz` are both
  exactly zero, otherwise `5·(ny − nz)`, in the world's axes and not the
  Mech's: a shot along the world's `x` kicks no pitch at all;
- the **position** kick is `d = k·n`, `k` −10 units in the 16-bit build
  (`[0x10087E80]`) and −25 in the 8-bit (a 16.16 multiply by `0xFFFFFFE7`);
- yaw and roll are zero in every key.

The keys, as (position, pitch) over seconds: `(d, p)` over 0.2, then
`(−d/2, −p/2)` over 0.5, then zero over 0.2. Each duration is truncated to
whole ticks, **36, 90 and 36**.

**The playback** (`0x10022B1A`, key load `0x10022C9F`; 8-bit `0x100185C0`,
`0x10018740`) runs only from the cockpit's handler (`0x10023D3D`). While a
jolt runs it takes the place of the plain fill: it calls the fill and the
glance (`0x10023D89`) itself, then adds six ramps onto the view block's x,
y, z, pitch, yaw and roll. Each frame adds the frame's ticks to an
accumulator and loads the next key when it reaches the key's ticks; after
the third the flag clears and what is left snaps to zero. **Each ramp is
the glance's ease** (`0x100253ED`): it closes elapsed ticks over the key's
ticks of the gap and snaps where that would overshoot, so it is a lag, not
a line (the 8-bit build in integers, truncating). The first key starts from
the current view less a fresh fill; the later ones from where the ramp
stands. Re-entering the cockpit from another view resets it (`0x10022E55`),
so a jolt begun outside the cockpit is dropped.

**Its envelope** (computed at the original's ~2.5 ticks a frame): the
offset peaks at **0.63 of the first key** at about tick 35, swings to
−0.09 at about tick 125 and snaps from −0.03 at tick 162. Positive pitch is
down (the ejection's 90 looks straight down), so **a landing dips the nose
about 19 degrees** and the eye 6 units (16 in the 8-bit build) and is level
again inside a second; a level shot along the world's `z` tips it about 3
degrees. Units are centimetres (the ejection's climb), so the position kick
is a few centimetres.

**The collision's sound** (read 2026-10-02, `0x10039386`–`0x100394B7`):
the same arm plays a non-placed cue before the jolt, by what was met:
`MECSEXX1` (SNDS 261) for an actor, `MECBLDC1` (217) for a node flagged
`0x200`, a static a `GT\0\0` record names, and `MECMTNHD` (250) for the
world's own geometry; its volume the speed estimate held to 150, times 200
over 150 (`[0x10087F6C]`, `[0x10087F70]`), so 16 at 12 units a tick. **The
8-bit build's law is louder** (`0x10029AE5`, 16.16): the speed held to
`1500000` raw (22.9 units a tick), times 200 over that, so a Catapult's
bump at full run, about 10 units a tick, is 87 where the 16-bit build's is
13. The speed is the Mech's own velocity a tick, in both builds, not the
closing speed. The volume goes to the mixer times the effects level, on
the caller's scale of 100 (every other non-placed cue passes 100). **This
project follows the 8-bit build's law**, the owner's choice of 2026-10-02
([divergences](../divergences-from-the-original.md)). The
latch is set before the speed is tested, so a slow contact holds off a
fast one until an update meets nothing; the ground's arm neither sets nor
clears it. The arm before it (`0x10039245`), an actor met from above,
sounds `MECSEXX1` and does not jolt, but runs only with `[0x100A6C3C]` set,
which ordinary play leaves clear ([command-computer.md](command-computer.md)).

**What this project builds** (2026-10-02): the simulation asks
(`MissionRuntime::player_jolts`, `PlayerJolt`): a projectile's after its
impact settles, the landing's from `request_body_sounds`, the collision's
with its sound and latch from the actor pass and the world sweep
(`player_struck_solid`); none for a destroyed player. The client plays it
(`hit_jolt`, `Client::step_jolt`), a tick at a time where the original
plays a frame's ticks at once (the envelope the same within a hundredth),
only in the cockpit view and dropped outside it; the pitch and yaw turn
the view, the shift moves the eye, and the interior, drawn about the eye,
is moved back so it stays with the Mech. **Under the Enhanced HUD a shot's
kick is sized and turned, the cockpit thrown so the view moves toward the
shot** (the divergences register). Levers:
`MERCS_COCKPIT_JOLT=<degrees>,<units>` (the Enhanced full blow) or `off`;
`MERCS_COCKPIT_JOLT_SENSE=head` (the head thrown, away from the shot);
render-only `MERCS_SELFTEST_JOLT=<ticks>[,landing|wall|front|behind|left|right]`.

**Settled 2026-10-02, both builds** (the 8-bit build's addresses in
brackets):

- **The collision's normal points from the obstacle to the Mech.** All
  four contact sources in the sweep `0x10034470` publish it that way into
  `[0x100A66FC..704]` [`[0x10083764..6C]`]:
  - an actor's is the candidate less the other's position (`0x10034ABC`,
    `0x10034C96` [`0x10026585`]);
  - a static sphere's is the candidate less the centre (`0x10035007`
    [`0x10026A92`]);
  - a face's is its plane normal (`0x10019109`), taken only when the
    segment's origin lies strictly on its positive side
    (`0x100191BB`–`0x100191CC` [`0x10011ED4`]);
  - with no normal, the unit vector from the collider's centre to the
    segment's end (`0x100347A7`–`0x100347E3` [`0x10026150`]); and
    `(0, 0, 1)` for coincident actors.

  The arm pushes it unchanged (`0x100394BA`–`0x100394CE` [`0x10029AE5`]).
  So **running into a wall moves the eye toward the wall**, a lurch, by
  `−10·n` (16-bit) or `−25·n` (8-bit), and the pitch is the world's, as a
  shot's is. Facing world `+z` it is `+5`, nose down; facing `−z`, `−5`;
  along `x`, none. This project's normals already point this way
  (`collision::classic_contact_is_ground` reads `+y` as the ground under
  the Mech), and `MERCS_SELFTEST_JOLT=…,wall` is `−facing`, which is the
  original's for a Mech walking forward.
- **The projectile's kick moves the eye back toward the shooter.** The
  vector is the round's velocity after this tick's integration
  (`0x1001110D`–`0x10011625` [`0x1000BD08`–`0x1000BFEA`]), normalised only
  by the loader and never negated, so `d = k·n̂` with `k` negative lies
  against its travel. A guided or falling round's is its heading at the
  hit, not the line from the shooter (inferred).
- **Every weapon but cAMS and AMS is a pool projectile**: 64 of the 66
  class records fire through the pool creator (`0x1006C554` [`0x10060BD0`]),
  every laser and PPC included. Only a direct hit jolts (`0x10010F40` →
  the dispatcher at `0x100114FF` [`0x1000BF9C`]), and it jolts even when
  the dispatcher refuses the damage. A splash or area pulse, a critical
  and an ammunition explosion do not.
- **The 8-bit loader normalises with the approximate magnitude**
  (`0x100348D0`), so its unit vector runs up to about 13 per cent long;
  the 16-bit takes a true square root (`0x10046464`). The landing helper
  calls the loader unconditionally for the player [`0x10024A11`]; the
  `−5.38` gate is its caller's.

## Mode 2: the free camera

Read 2026-10-01 (`0x10023EE7`). **A developer's camera**: it never looks at
the subject, starts wherever the camera is, stays in the world, and moves
fast.

- **How it is reached.** `FREEEYE_VIEW` (action 21) is bound in no shipped
  map, and that is not why it does nothing: its only handler (`0x10049AF1`)
  is in the debug action switch `0x10049AB8` (with `TRACK_NEXT`,
  `TRACK_PREV`, `JUMP_DEBUGGER`), which `0x10027640` runs only when
  `[0x100A709C]` is set, by the sim's `-D`, `-M` or `-X` switches
  (`0x10016200`). **The other way in is a cheat**: the code-match handler
  `0x10025CE4`, run by the sequencer outside a network game, keeps a
  63-character history of keys pressed with modifier byte `0x07` (Ctrl,
  Alt and Shift, inferred) against sixteen codes stored XOR `0x0A`; every
  shipped code is two letters, the free camera's **"be"** (stored "ho"),
  its banner "fr" (stored "lx"). The cheat asks for mode 2 and sets
  `[0x101087B4]`, which makes both render passes (`0x1004F8DB`,
  `0x1004FBB8`) centre the world on the camera rather than the Mech, and
  is never cleared. **The fallback** (`0x10023109`–`0x10023158`): with no
  actors at all it sets mode 2 for good; a null subject in another mode
  runs mode 2's function for that frame only.
- **How it is left.** `COCKPIT_VIEW` from mode 2 goes to the **cockpit**
  (mode 0), not mode 1, resetting the pilot's pan, tilt and zoom, and does
  nothing for a destroyed Mech (`0x10026D13`–`0x10026D42`); `F10` saves
  and restores it about the ordnance view (`0x10023741`,
  `0x1002379F`–`0x100237B4`); a death's latch forces mode 1, an ejection
  asks for 4. It never leaves by itself.
- **Its first frame** (`[0x10090300]` not 2): the pose is the view block's
  as it stands (normally the cockpit eye and any glance); only under the
  death latch does it step back by mode 1's distance. Its roll is zeroed,
  the forward ease restarts at rest, and the zoom is frozen at the current
  `zoom_factor`.
- **Each frame**, in order, the sines from the pose the frame starts with,
  T the frame's ticks: **slide** (`eyepoint_slide_delta`, ±3600 a second)
  along (cos yaw, −sin yaw); **tilt** (`eyepoint_tilt`, its sign only) 45
  degrees a second, held within ±90, `_plus` looking up, the input reset
  every frame (`0x100232DE`) so it acts only while held; **height**
  (`track_height_delta`) eight times it, **288 m a second**; **forward and
  back** (`track_distance_delta`) through an ease whose goal is 32 times
  it (about **1152 m a second**) on a **one-second** time constant,
  skipping a frame's step under 32 units, over the horizontal only
  (`cos pitch`), `_plus` away from the view; **pan**
  (`eyepoint_pan_delta`) 72 degrees a second; then the **floor**, 5 m over
  the ground under it (2 m where the ground is at or below zero). No other
  collision. The `_delta` inputs ramp to full in about 0.1 s and drop to
  nothing on release (`0x1002C266`).
- **Its keys in `INPUTW.MAP`**: pan on Ctrl with grey left / right and
  keypad 7 / 9, height on Ctrl with grey down / up, forward on `z`, back on
  Shift+`z`; **slide and tilt are unbound**.
- **What is drawn**: the in-cockpit flag clear (no cockpit, sounds placed
  against the camera); the HUD's pass tests the lifecycle and its toggle,
  not the mode, so the HUD is drawn (inferred). No computer line.

**What this project builds** (`camera::Free`, the owner's calls of
2026-10-01): **a player's camera**, not a developer's, at the original's
rates (the `_delta` inputs' 0.1 s ramp left out). `Shift+V` enters it from
wherever the camera stands; `V` returns to the cockpit; the Mech's death
ends it. **The keypad drives it while it runs** (and not the torso): 4 / 6
turn, 8 / 2 forward and back, 7 / 1 up and down, 9 / 3 tilt, 0 held with
4 / 6 slides. Its tilt stops at ±89.9 for the world's-up basis. **No
re-centring** is needed: this renderer culls from the camera's own
placement, and a camera 420 m out still sees the world
(`imports/remake/catapult/free2/far`). A self-test renders it with
`MERCS_SELFTEST_FREE=<turn>,<tilt>,<rise>,<forward>,<slide>`.

## Mode 3: the ordnance view

Read 2026-10-01 (`0x1002372F`). **A level camera on the player's newest
missile**, no offset and no easing, at zoom 2.0, ending the frame the
missile dies. The original also shows it on a pane: **pane mode 7, the
weapon view**, the same record at the same zoom.

- **The key** (`ORDINANCE_VIEW`, action 37, `F10`; arm `0x10026D66`) runs
  the acquire `0x10012E37` and, if it takes one, asks for mode 3; nothing
  said or played when it does not, no destroyed or mode test. **What it
  takes**: the entry in `[0x1008EB70]`, only when above 0, live (`+0x48`)
  and the player's (`+0x50`); it sets the tracked entry `[0x1008EB74]` and
  the entry's camera flag `+0x5C`, or `[0x1008EB74]` to −1. **The creator
  writes `[0x1008EB70]` for the player's shots only** (`0x1006CC2D`–
  `0x1006CC70`): the entry for a missile (types 3, 4, 9, 10, 12: SRM and
  streak, LRM, torpedo, Arrow IV, NARC), **−1 for any other**, so `F10`
  works only while the player's newest shot is a live missile. Pressing it
  again re-points at a newer missile or does nothing; it never leaves the
  view. After the death latch the setter swaps 3 for 1.
- **Its first frame** (`0x10023733`–`0x1002376B`) saves the mode it left
  (`[0x10090304]`) and the view block's pose (`0x10250D00`), and writes the
  zoom 2.0 (`[0x100902FC]`, `0x100233C1(0)`, playing `VIEWZOOM`, SNDS 347,
  when it changes): a 90-degree horizontal field narrowed to 53.
- **Each frame** the record `0x100A65C8` (getter `0x10012E05`, valid while
  `[0x1008EB74]` is set and its entry flagged) is copied into the view
  block (`0x100234B1`): **the shot's position after its move, the heading
  of its velocity** (`atan2(vx, vz)`), **pitch and roll 0, level even as
  it climbs or dives** (the pool update, `0x100118A4`–`0x100118FC`, for
  every flagged entry, so the highest flagged entry holds it). No ground
  clearance.
- **It ends** when the death routine (`0x10011D40`) clears `[0x1008EB74]`,
  at impact or expiry, with no hold on the explosion: the next pass finds
  no record and asks for the saved mode, putting the pose back only for the
  free camera (`0x1002379F`–`0x100237B4`). Back in mode 1 its first frame
  runs again (line 17, the zoom back to 1.0, the ease out from the
  missile). `V` goes to the cockpit and drops the saved mode
  (`0x10026D13`); a death forces mode 1, an ejection asks for 4.
- **What is drawn**: the in-cockpit flag clear (no cockpit, its drone and
  the lock tones muted), the HUD as usual (inferred), the player's Mech.
- **The weapon-view pane** (`0x1003EBED`) calls the getter and, with no
  record, the acquire itself: it follows the player's missiles without
  `F10`, at `K` 2.0 with the player's model hidden.

**What this project builds** (`MissionRuntime::acquire_ordnance`,
`ordnance_view`, `Projectile::ordnance_camera`, `Client::request_ordnance_view`):
the latch as the original's; the view in the outside view's place at the
zoom's field, back to the view it left when the missile is gone (the free
camera keeps its pose, unstepped, under it); `F10` in Classic, **`Shift+F10`
under the Enhanced HUD** (the owner, 2026-10-01; `F10` steps the centre
display there). **The Classic weapon-view pane now shares the latch**: it
had taken the youngest live missile every frame. **Built since** (2026-10-01): `VIEWZOOM`
and line 17 on the way back (*The view's zoom and line 17*, below).
`MERCS_SELFTEST_ORDNANCE` renders it. **Under the Enhanced HUD the same
picture is the centre dash display's ORDNANCE page** (the owner's,
2026-10-01; design plan, E6), taking a missile itself as
the original's pane does; `MERCS_DASH_STEPS=0,1,0` puts it up for a
render. **After the owner's flight (2026-10-01)**: the ridden missile's
own model is not drawn, in the full-screen view, the page and the Classic
weapon-view pane (`Client::ridden_shot`, `world_seen`'s `hidden_shot`;
its trail, glow and light stay); and under the Enhanced HUD the
full-screen view and the page are drawn in the **image enhancement view**
(`Client::enhancing`, `ViewLook`), Classic keeping the original's
picture. The Mechs in it stay the archive's.

## Mode 4: the ejection

Read 2026-10-01 (`0x10023E24`, 195 bytes). **The camera shoots straight up
out of the cockpit, looking straight down, and the picture spins faster and
faster.** The camera's pose is the view block `[0x1009E90C]`: `+0` x, `+4`
y (up), `+8` z, `+0xC` yaw, `+0x10` pitch, `+0x14` roll, `+0x18` zoom.

- **Its first frame** (`[0x10090300]` not 4): the vertical velocity
  `[0x100A6E60]` to zero, the pitch to **90** (straight down), the tick
  `[0x100A6E64]`, and the zoom (`0x100233C1(0)`, 1.0 unless the ordnance
  view left it at 2.0). The ejected arm's first pass only arms the
  deadline, so mode 4 begins a pass later.
- **Across, it stands on the subject's eye point** every frame
  (`0x100235E1`: the aim node plus the eye's lift, `MGEO` field 1, zero in
  every record; it is not a shake), its x and z only, no
  easing: it follows the wreck's eye. There is no seat or pilot object.
- **Up, it climbs** from wherever the camera was (out of the cockpit, the
  eye) under a constant acceleration, **0.2368 units a tick a tick**
  (`[0x10090310]`), integrated exactly by `0x100060A0`, so at any frame
  rate the height is **y₀ + 0.1184 T²** for T ticks: 38.8 m at one second,
  155 m at two, 970 m at five (388 m/s by then).
- **Its yaw starts from the cockpit's** (the subject's heading, the torso
  twist and any glance) and **adds 0.007 × T degrees each frame**
  (`[0x100872A4]`), not scaled by the frame's ticks, never capped or
  wrapped: the spin depends on the frame rate. At the original's measured
  ~2.5 ticks a frame it turns 92 degrees a second at one second and 459 at
  five, about 1150 degrees in all by five seconds (computed).
- **Roll** is never written, so it keeps the cockpit's (about level).
- **The in-cockpit flag `[0x100A6E48]` is clear**, so the cockpit is not
  drawn, its drone is muted and the Mech's own sounds are placed against
  the rising camera; **the HUD pass leaves early in lifecycle 5**
  (`0x1001773D`, after element 20): no radar, no panes. The wreck is drawn
  below.
- **It starts again, never ends.** The sequencer's death arm
  (`0x10026469`, `0x1002351E(0, 1)`) sets `[0x10090300]` to −1 on the
  frame after the latch, five seconds in, and each `SPACEBAR` at the
  viewpoint banner does the same over the next actor's eye: the velocity
  and the spin go back to rest, the height and yaw are kept, and the climb
  and spin build again, without limit. The ground falls out of view.

**The eject action** (`0x10037FD6(mech, 1)`, from `EJECT`'s key handler
`0x100271B8`) does nothing to a Mech already destroyed or ejected;
otherwise, under a breathable atmosphere it puts the lifecycle at 5 and
plays `MECBEJXX` (`0xD6`), under a hostile one it says *Ejection aborted*
(line 32); either way full-unit destruction `0x10035EF6` follows, which for
an ejected player says *Ejecting* (line 12, or line 32 under a hostile
atmosphere) and writes the pilot's status for the shell. The auto-eject
(`0x10037168`) skips the action, so it has the line but not `MECBEJXX`.

**What this project builds** (`camera::Ejection`,
`Client::step_outside_camera`): the climb in its closed form, the spin a
tick at a time at 0.007 / 2.5 of the ticks since it started (the
original's at its measured frame rate), restarted at the latch and at each
viewpoint walk; the pitch **89.9**, a tenth short, because the view and the
cull build their axes against the world's up and straight down has none to
spin about. **It starts where the camera leaves the cockpit**: at once in
Classic, after the Enhanced HUD's 1.8 s hold (the owner, 2026-10-01), the
failure playing out first. `EJECT` is **Alt+E** (the owner; `CTRL+ALT+e`'s
Ctrl fires here), and `V` is refused once the Mech is destroyed, as the
original's `COCKPIT_VIEW` arm tests the destroyed bit. A self-test renders
it with `MERCS_SELFTEST_EJECT=<seconds before the run's end>`.

## The view's zoom and line 17

**`VIEWZOOM` plays whenever the view's zoom changes** (read 2026-10-01):
`0x100233C1` writes the view block's zoom (`+0x18`) from the cockpit's
`[0x100902F8]` in mode 0 and from `[0x100902FC]` in any other, and plays
SNDS 347 (`0x10007134(0x15B, 100, 0x40, 5, 0x50)`) when that differs from
what the view held. The camera update `0x100230D9` copies the pilot's
`zoom_factor` into `[0x100902F8]` and calls it every frame
(`0x100230E4`–`0x100230EB`), so the cockpit's zoom key plays it; modes 1,
2, 3 and 4 call it on their first frames (`0x10023966`, `0x10023FC4`,
`0x10023766`, `0x10023E77`). This client compares the drawn view's zoom
with the last frame's (`Client::view_zoom`, `sound_view_zoom`): the
cockpit's step, the ordnance view's 2.0, otherwise 1.0.

**Line 17**, *External camera engaged*, is posted on mode 1's first frame
while the Mech lives (*Mode 1*, above), which coming back from the
ordnance view is.

## Open

- Whether the original draws the ridden missile's own model around the
  ordnance camera (this client does: its fins show near the centre).
- Whether the projection, and not only the cull, takes the view's `+0x18`
  zoom (the ordnance view's narrower field is built on the assumption).
- Which way the ejection's spin turns on screen (this client adds the yaw
  as the original does; unflown).
- Mode 1's pitch "lowered by half of `eyepoint_tilt`" (above): the free
  camera's reader found that argument unused in `0x100237C0`; unchecked.
- Whether the cheat's modifier byte `0x07` is Ctrl, Alt and Shift, and
  whether the shell ever launches the sim with a debug switch.
- ~~A second ejection in one session~~: settled 2026-10-02. The DLL is
  loaded fresh for every mission, so the latch `[0x100AD37C]` starts clear
  each time and every mission's ejection enters mode 4.
- Whether the reticle leaves the screen at a 70-degree glance, which
  depends on the cockpit's field of view.
- The sign of the glance's pitch on screen (inferred from the key names).
- `TOGGLE_COCKPIT` (`u`) is unread.
- The distance is sized from object-table entry 0, not from the subject;
  that is the player only if entry 0 is the player in single play, which
  was not checked.
- ~~Whether the DLL is reloaded per mission~~: it is (2026-10-02), so the
  distance and the orbit angle (180) start afresh each mission, as this
  client's do.
- The orbit's direction on screen depends on the renderer's handedness
  (flown 2026-10-01: in this client `_minus` must raise the angle).

## What this project builds

`mercs_render::camera::Track` is mode 1, and the client's outside view
(`V`, `ViewMode::Chase`) uses it, with the easing, the distance from the
player's extent, the height, the ground clearance and the orbit angle kept
between uses; `Client::step_outside_camera` steps it once a frame by the
ticks elapsed. **A death forces the orbit for 2.0 s from the moment the
camera leaves the cockpit**: at once without the Enhanced HUD, as the
original; under it after the cockpit's 1.8 s hold, which would otherwise
leave 0.2 s of it (the owner's call, 2026-10-01; the register). **Its keys
are built as the original binds them on the keypad** (`KEYBOARD.MAP`,
*Free eye/track view controls on the keypad (w/ Insert)*, `Insert` being
keypad 0): with keypad 0 held, 4 and 6 turn the orbit, 8 and 2 the
distance, 1 and 7 the height; 7 and 9 alone turn the orbit
(`Keys::camera`, `Track::steer`; the height's floor is the extent, which
`MGEO` field 0 sits within a few units of). **The orbit turns the other
way from the code's literal reading** (`_minus` lowers the orbit angle):
the owner flew both 4 / 6 and 7 / 9 backwards on it (2026-10-01), so
`_minus` raises the angle here. **Keypad 7 and 9 glance in the
cockpit** (`Keys::glance`), as `INPUTW.MAP` binds them: held, 70 degrees,
the original's ease a tick at a time (`GLANCE_EASE_TICKS`), in both
rulesets (the owner, 2026-10-01; ADR 0044); they glance only in the
cockpit view, and leaving it puts the glance back ahead.
**Not built**: the tilt (its rate is not recovered), the `z` and
Ctrl-arrow pairs (this client's zoom and trigger). The hit jolt is built
(2026-10-02, *Mode 0: the hit jolt*). The free camera's
mode 2, the ordnance view's mode 3 and the ejection's mode 4 are built
(above).

**While the Mech lives the camera follows the pilot's aim** (`Track::step_aim`,
both presets; `MERCS_CHASE_AIM=off` puts mode 1's own easing back). It stands
behind the aim at mode 1's distance and height, and looks at what the sight
is on. This is this project's own: the original's mode 1 orbits the body's
heading, and nothing in it tests the scenery, so its camera goes into walls.
A death, a scene and the viewpoint walk use mode 1 as recovered.

## The follow camera beside walls

The boom, the line from the Mech's eye point to the camera, is cast against
the scenery the simulation's shots meet (`chase::obstruction`), and the camera
stands a metre short of what it meets.

**What was wrong.** The camera was put short of the wall and then, on the next
frame, eased back out toward its whole distance from there. Whether that step
crossed the metre's margin depended on the frame's length: at a high frame
rate it crept out for a few frames and was thrown back, over and over, beside
any wall. Anything that crossed the boom for a moment, a mast a metre wide
among them, threw it in and let it straight out again. And a roof under the
camera's place threw it up onto the roof in one frame.

**What it does** (`mercs_render::camera::Boom`):

- **The place it would stand with nothing in the way eases on its own**, and
  the boom's length is kept apart from it, so the two no longer fight.
- **In at once** where the wall is on the boom now: the camera never stands
  behind one. It has usually come in already: the line to where the camera is
  *swinging* is cast too, and the boom closes on that with a time constant of
  0.05 s. What that line met is remembered for 0.25 s, since a thing a metre
  or two wide leaves it again before the boom gets there.
- **Out slowly**: only once more has been clear for 0.4 s, on a critically
  damped spring of 2.5 rad/s, which starts and ends gently (95 % of the way
  in 1.9 s). A way that comes and goes leaves it in.
- **A narrow thing does not shorten it** (`chase::NARROW`: 2.5 m across or
  less, either way): a pole, a mast, a post. The camera comes in only where it
  would stand in one or just behind it. `wol1scn1`'s fences are 2 m high and
  the boom passes over them.
- **The height it keeps over the ground eases too** (up 0.1 s, down 0.5 s), so
  a ledge lifts it. A roof or a hillside higher than both the camera and the
  Mech's eye is no ground to climb to: the boom stops short of it instead.
- **All of it by time**, so 60 and 180 frames a second give the same path.

**Measured** (`chase_motion_tests`): a Mech set beside 26 buildings and masts of
`bet2scn1`, `med1scn1` and `gra1scn1`, walked past each for five seconds, turned
about in place for six and walked away turning, the camera flown over the same
walk at 60 and at 180 frames a second. A reversal is its distance from the Mech
turning from growing to shrinking, or back, by more than 2 cm a frame.

| All 26 walks | 60 a second, before | after | 180 a second, before | after |
| --- | ---: | ---: | ---: | ---: |
| Reversals | 797 | 74 | 7,340 | 74 |
| Furthest in, in one frame | 24.6 m | 4.0 m | 31.9 m | 3.3 m |
| Furthest out, in one frame | 9.9 m | 0.42 m | 11.9 m | 0.14 m |
| Frames in or behind geometry | 0 | 0 | 0 | 0 |

In the open, the control, it stands as still as it did on `med1scn1` and
`gra1scn1`; on `bet2scn1` its distance now moves by up to 6 cm a frame.
