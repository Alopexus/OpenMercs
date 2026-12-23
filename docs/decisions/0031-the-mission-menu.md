# ADR 0031: The mission menu is ours, on `Esc`

- Status: **Accepted**, 2026-09-18, at the owner's direction the same day:
  an in-mission main menu of this project's own modern design rather than
  the original's, easy to use, taking over `Esc` and offering resume, abort
  and quit. Built in `crates/mercs-client/src/mission_menu.rs`; **not yet
  flown**.
- Amended 2026-09-29, at the owner's direction: **an Options row**, whose
  page carries the renderer switch that was `F10`, the first setting a
  mission can change from its menu (below).
- Amended 2026-10-18 (wave 5's X1; **a placeholder section until
  integration**), at the owner's direction (his Q28 of stage 4): **a row
  that restarts the mission as the other preset**, step (a) of the preset
  switch (*Restart as the other preset*, below).
- Amended 2026-11-12, at the owner's word ("Remove option to change
  renderer between hardware and software mid-flight"): **the renderer row
  is gone** from Options, and a flight keeps the renderer it started with;
  the title's Graphics page chooses it for the next start
  ([ADR 0192](0192-the-settings-rows.md)).
- Amended 2026-12-24: **a row that shows the controls**, *Controls*, after
  *Options* (*The controls at a glance*, below).
- Relates to [ADR 0012](0012-cockpit-zoom.md), the other host design that
  stands where the original has something different, and to
  [ADR 0021](0021-the-shell-ui-system.md), whose toolkit and token sheet it
  is drawn with.

## Context

The original's in-mission main menu is overlay 4, `MAIN_MENU` (action 74,
`Esc`; handler `0x10026F10`, opened through `0x1003BF5A(4)`; its records at
`0x1009C210[4]`). It offers *Abort Mission*, *Audio Ctrl* and *Combat
Variables* submenus, *Flee to Windows* and *Accept (Esc to cancel)*, drawn in
the period's bitmap faces over the running mission. The simulation reads one
thing from it: while it is up, the damaged satellite map draws undamaged
(`0x1003D2DB(4)`, [hud.md](../behavior/hud.md), *The map's damaged draw*).

This client had no menu. `Esc` left the mission outright: an abandoned
failure for a campaign mission still being flown, a plain exit otherwise.
One key press ended a mission with no way back, and there was no way to stop
the mission to think or to step away.

The owner asked for a menu of this project's own design: modern, and easy to
use. The original's submenus are not wanted. Audio and combat variables
belong to the shell's options page here, which already carries the rulesets
and switches.

## Decision

**`Esc` opens the mission menu. It holds the mission, frees the cursor and
offers three rows.**

| Row | Note under it | What it does |
| --- | --- | --- |
| **Resume** | *Back to the cockpit* | closes the menu; the mission goes on |
| **Options** | *The renderer* | opens the options page (amended 2026-09-29) |
| **Restart as Classic** or **Restart as Enhanced** | *From the start; this attempt is not recorded* (campaign), *The mission again from its start* | asks, then restarts the mission from its start under the other preset (amended 2026-10-18, X1; below) |
| **Abort mission** | *Counts as a failed mission* (campaign), *Back to the main menu* (instant action) | asks, then leaves the mission for the shell |
| **Quit game** | *Close the game* | asks, then closes the game |

- **It is a pause.** The session stops stepping while the menu is up, as the
  `P` key already could, and the time it was up is not owed to the
  simulation afterwards. A session already paused on `P` stays paused when
  the menu closes. **The sound holds with it** (amended 2026-09-18): every
  voice keeps its place and resumes where it stopped, on `P` as under the
  menu; this read "sounds already playing finish" until then. The menu is
  ours, as the owner asked; **the pause is the original's too** (corrected
  2026-10-13, wave 5 M5, read in both builds): menu 4 open pauses a
  single-player mission, its sounds and its CD track. The frame loop's
  pause block (16-bit `0x10047A1D`) pauses everything (`0x1000FD4B`) while
  overlay 4 is open (`0x1003D2DB(4)`), `PAUSE_GAME` has paused the mission
  (`[0x100AEA94]`) or the window is inactive (`[0x100AEA88]`), and resumes
  everything (`0x1000FD69`) when none holds; never in a network game
  (`[0x100A6C88]`). The 8-bit build's is the `pause_timer` block at
  `0x10034682`. The mission's track is held with it
  ([the mission-music ADR](0053-the-mission-music.md)).
- **Nothing ends a mission on one key.** *Abort* and *Quit* each open a
  question on its own page: a title, one sentence on what will happen, a
  red confirm button, and *Cancel*, which is chosen when the page opens.
  `Esc` on a question steps back to the rows. A careless `Enter, Enter` is
  back where it started.
- **The questions tell the truth about results.** Aborting a campaign
  mission still being flown records it as a failure and goes on to the
  debrief, as `Esc` used to. Quitting from one does the same and then
  closes the game. The result goes through the debrief's settlement, which
  autosaves, so a quit can neither leave a mission half settled nor undo a
  failure. After a mission has ended, at the viewpoint hold, *Abort mission*
  reads **Leave mission**, is not asked about, and keeps the mission's own
  result.
- **Nowhere to abort to, no row.** A mission started from the command line
  (`mercs-client <scene>`) has no shell behind it. It offers *Resume*,
  *Options* and *Quit* only.
- **Options take effect at once** (amended 2026-09-29). The page lists each
  setting with what it is now under it, then *Back*; `Esc` or *Back*
  returns to the rows with *Options* chosen. Its first setting is **the
  renderer**, the hardware device or the period's software rasteriser,
  which `F10` switched until the owner freed the F keys for the cockpit's
  displays (`F10` and `F11`, whose test nuke went with it;
  project notes, E6). `Enter` switches it
  and the menu stays on the page, so the frame behind shows the other
  renderer at once. The choice is kept in the machine's graphics settings
  (`graphics.json`, the shell's Graphics tab's) for the next start; a
  self-test writes nothing. Where the hardware device did not start, the
  row says so and does nothing. More settings join the page as they come:
  **the cockpit's mode**, under the Enhanced HUD, *Cockpit: active* or
  *quiet*, as `End` switches it (`cockpit_modes`; for the flight only
  until E8 keeps it).
- **Keys and the pointer drive it together.** Up and down, or `W` and `S`,
  move the choice and wrap. `Enter`, keypad `Enter` or `Space` takes it.
  Hovering a row makes it the choice, so `Enter` and a click never disagree,
  and a click takes it. The chosen row is amber, or red on a question's
  confirm, with a white bar at its left edge so the choice reads without
  colour. A line of key hints sits under the rows.
- **The look is the token sheet's.** A dark glass panel with an amber rule
  (red on a question) centred over the mission, which stays in view behind a
  heavy dim. It uses Barlow Condensed for titles and buttons and Barlow and
  Plex Mono for the lines under them, square corners, and the sheet's
  primary-button height. It is laid out at the spike's scale, one point a
  pixel up to 720 lines and growing above, so it stays readable in a small
  window.
- **What the original's menu did to the simulation, it does too.** While it
  is up the damaged map draws undamaged. `Client::map_frame` passes the
  menu to `DamagedMap::frame` as overlay 4.
- **Game input is held off, not lost.** While the menu is up, key and mouse
  presses are its own. A release still reaches the game, so a key held when
  the menu opened is not stuck when it closes. Mouse motion does not move
  the aim.
- The campaign's hold at a mission's end waits while the menu is up.
  `CTRL-Q` at the viewpoint hold is unchanged.

The model (`MissionMenu`, `Situation`, `Outcome`) has no toolkit in it and
is tested alone. `mission_menu::draw` paints it through `egui`, and the
self-test writes its pages over the cockpit frame as `mission-menu.png`,
`mission-menu-options.png` and `mission-menu-abort.png` under
`MERCS_RENDER_OUT`.

## Restart as the other preset (X1)

Proposed 2026-10-18, wave 5's X1; **a placeholder section until
integration**. The owner's Q28 of stage 4: "I'd like to be able to set up a
toggle between classic and enhanced either as a keybind or a pause menu
option". After the coordinator's three steps ((a) restart the mission under
the other preset, (b) a live switch of the look only, (c) the full live
switch after a design read): "Agreed, the rules are fixed per flight. ... I
think we pause for the switch and on desktop, perhaps have a "please wait,
switching..." indicator as it's happening (we'll make it a pause menu only
option, so this is fine) and as you suggested, in the headset we can have a
fade to black, run the load, then fade back in. ... the preset that the
mission launched with should drive that ruling [pay and score] I think."
This section is step (a). Built in `crates/mercs-client/src/preset_restart.rs`.

- **The row.** *Restart as Classic* on a flight on Enhanced's side, *Restart
  as Enhanced* on one on Classic's, after *Options*. It asks once on a page
  of its own, opening on *Cancel*, as *Abort mission* does; `Esc` steps
  back. Offered in instant action, a campaign contract and a mission from
  the command line (the launcher's flights), wherever the flight's caller
  can build the mission again; not at the viewpoint hold, and not in a
  replay or a scene.
- **Which side a flight is on**: the column its resolved ruleset reads on
  more of the settings where Classic's and Enhanced's differ, rules and
  presentation together (the relief's strength only while the relief is
  on); Enhanced's on a tie. A launcher flight is Custom by its levers (the
  remade Mechs, a flat floor at strength 20) and reads plainly as its side.
- **Taken, the mission restarts from its start**: the same scene, contract,
  lance and loadouts as it launched with (the launch is built again; the
  shell is not asked for another), a new flight with its own `Rules`. The
  flight that was flying ends: its recording is written and a new one starts
  with the restart's ruleset in its header (a recording is one flight, one
  ruleset; a second in the same second takes the next free name).
- **The weapon groups alone go on** (2026-12-23): a restart launches the
  player's Mech in the groups and fire modes the attempt before left it in,
  because they are kept with the Mech
  ([mechlab-weapon-groups.md](../behavior/mechlab-weapon-groups.md)).
- **What the restart flies**: the other preset's column, with every setting
  of the launch that departs from the launch preset's own column kept.
  **Levers the launch set are the owner's review tool and are kept unless
  that contradicts the other preset**: a lever that only restates the launch
  preset's column, where the other column differs, takes the other column's
  value; any other lever is kept. So a sky or a
  durability of its own, a filter both columns share survive a restart
  (and `MERCS_MECHS=remade` a restart as Enhanced, **but not one as
  Classic, which flies the archive's Mechs and cockpit**: B12, the owner's
  note 4 of stage 7, [ADR 0063](0063-classic-s-cockpit-and-the-thermal-view-through-the-glass.md),
  a placeholder); the
  review launcher's Classic block does not survive a restart as Enhanced,
  nor its Enhanced base levers (`MERCS_ENHANCED_HUD=1`, `MERCS_RELIEF=20`)
  a restart as Classic. A career's own Custom settings are read the same
  way. It is always computed from the launch's ruleset, never from the
  flight before, so restarting back to the launch preset flies exactly what
  the launch flew. The readers that lay a lever over the flight's
  presentation (the sky, the falls, the world's fan, the lights' law, and
  since B12 the Mech models and the thermal view) read
  the restarted flight's, whose ruleset already holds what it keeps; its
  sound's pan law is its rules' (hard over for Classic's, soft for
  Enhanced's, the centre instrument where `MERCS_AUDIO_PAN=centre` asks).
- **The switch is shown, then the load runs.** Confirmed, the menu stays up
  and the mission held on **"PLEASE WAIT"**, *Switching... the mission
  restarts from its beginning under* the restart's preset, every key
  waiting. On the desktop the flight ends after
  two frames of it, so it is on the glass, and the window keeps that frame
  while the mission loads (a window keeps its swapchain's last image; see
  the campaign's `ShellApp`). **In a headset** the comfort layer's black
  fades over both eyes in half a second (`vr_comfort`), one black frame is
  drawn, and the flight ends; the session is handed on to the new flight, so
  the runtime holds that black through the load; the restarted flight opens
  black and fades back in over three quarters of a second from its second
  frame (the first uploads the world), under the mission's own opening fade.
- **Pay and score follow the launch.** The launch's resolved ruleset rides
  through every restart into the mission's return
  (`MissionReturn::launched_under`), which the debrief and the settlement
  receive. No formula reads a preset today (`mercs-campaign`'s settlement),
  so pay and score do not change (`the_launch_ruleset_moves_no_pay_or_score`);
  the repair bill follows what happened, each flight's damage undone by its
  own durability as before. **In a campaign contract the abandoned attempt
  settles nothing**: no failure, no repair bill, the career as it stood at
  launch, the contract's mission still pending. A restart is free; whether
  it should cost anything (it can undo a losing fight) is the owner's
  question.
- `MERCS_PRESET_RESTART=<frame>[,<frames>]` is **a test hook, not a
  setting**: at that frame of a launched flight the switch is taken as if
  confirmed, and the restarted flight closes the client after `<frames>`
  frames (the evidence's frame sequences). The self-test writes the row, its
  question and the switch as `mission-menu-restart.png`,
  `mission-menu-restart-ask.png` and `mission-menu-switching.png`.

Steps (b), a live switch of the look alone, and (c), the full live switch,
are not built.

## The controls at a glance (2026-12-24)

A tester asked for the controller's mapping within reach of the pause menu.
**Controls** opens a page that shows every binding as this flight flies it
and changes none; changing them stays in the main menu's Options, where a
wait for a button has the whole input to itself.

- **A tab for each way of flying**: the controller, the keyboard and mouse
  in three (movement, weapons, displays with the lance's orders), flight
  devices where one is connected or bound, the headset's controllers in a
  headset, the screen's own controls on a touch screen. It opens on the tab
  of whatever was used last. No tab scrolls, at 960 by 600, 1280 by 720, a
  headset's canvas or the touch frame.
- **Both of the controller's layers show at once**, the second in amber
  under the first, so nothing has to be held to read it. On the touch frame,
  too low for the drawing with its lines, the controller is a table.
- **No second list of names.** The controller's words and drawing are the
  Options page's (`controls_page`, `pad_art`), the keyboard's its catalogue
  (`keyboard_mouse`), a device's its bindings' own, a VR controller's its
  scheme's tables (`mercs_xr::input::scheme`), and the touch deck's its
  buttons with the pad actions' and the orders' names.
- **The mission is held as the menu holds it**, and *Back* is to the same
  row. In a net game, which goes on, so does the page over it.

## Consequences

- `Esc` no longer leaves a mission in one press; it takes four (`Esc`,
  down twice, `Enter`, then up and `Enter` on the question) or two clicks. That
  is the point, and the rows are in reach of either hand.
- The original's menu 4 is not reproduced, and nothing here should be read
  as a recovery of it. Its *Combat Variables* are not offered in a mission.
  Of its *Audio Ctrl*, the **Music** level is (amended 2026-10-13): a row on
  the options page steps it, kept for the machine, zero off, as the
  original's slider (option 2, `[0x1008B8A4]`).
- There is no design canvas for this screen. The design is this document
  and the two self-test pictures; a later pass through Claude Design can
  replace both without touching the model.
- ~~No audio pause~~: built 2026-09-18 (`Mixer::set_paused`). A clip
  playing when the menu opens stops where it is and plays on when it
  closes.
