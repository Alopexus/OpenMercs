# OpenMercs player’s manual (draft)

This guide describes the Titanium Edition. See the [launcher guide](../crates/mercs-launcher/README.md) for setup and the opening controls.

## 1. What OpenMercs is, and what it is not

OpenMercs is a rebuilt engine for *MechWarrior 2: Mercenaries*. It flies the original game's missions and runs its campaign between them, on current systems, from a copy of the original game that you own.

It adds a second way to play. **Classic** plays by the original's rules and keeps its look. **Enhanced** keeps the same missions and adds corrections and a newer look, which section 4 lists.

What it is not:

- It is not the original game, and it does not contain the original game. You bring your own copy; OpenMercs reads it and never writes into it.
- It is not finished. Section 14 and the releases page say what is still open.

---

## 2. What you need

### 2.1 The original game's files

OpenMercs needs your own copy of *MechWarrior 2: Mercenaries*. The edition the project is tested with is the Titanium edition: its archive, `MW2.PRJ`, is 51,841,737 bytes. Another edition's archive is used if it reads as a MechWarrior 2 archive, and the setup window tells you it is untested. It may play, and it may not.

The program looks for these, in the folder that holds `MW2.PRJ`:

| In the game's folder | What it holds | Without it |
| --- | --- | --- |
| `MW2.PRJ` | the game's archive: its missions, Mechs, sounds and screens | the game does not start |
| `SKYGND.PAR` | the skies' and the grounds' colours | every sky is black |
| `MW2SHELL.DLL` | the random contracts' catalogue | a career plays, and offers no random contracts |
| `DATABASE.MW2` | the menus' sounds | the menus are silent |
| `SMK` (a folder) | the videos | no briefing or story video plays |
| `Missions` (a folder) | the MercNet maps | multiplayer has only the campaign's scenes |
| `KEATING` (a folder) | the training instructor's voice lines | the instructor is silent in training |

The upper-case or lower-case spelling of a name does not matter. The first six rows are the ones the setup window checks and shows. `KEATING` is read at start-up but is not one of the rows the window shows.

Where the program looks, in this order:

1. Beside the program, and one folder up from it.
2. On each drive, the folders the original's installer uses: `Program Files\Activision\Mercenaries Titanium`, `Program Files (x86)\Activision\Mercenaries Titanium`, `Activision\Mercenaries Titanium`, `Games\Mercenaries Titanium`, and `MERCS`. On Linux and macOS a drive is the C: drive of a Wine prefix: the one `WINEPREFIX` names, `~/.wine`, and the ones Lutris and Bottles keep.
3. The folder it remembered from an earlier start (it keeps this in `install.json`, beside your saves).
4. If it finds nothing, it asks you (section 3).

### 2.2 Your computer

- **Windows x64**, **macOS on Apple silicon**, **Android arm64** (Android 8 or later) or **Linux x64** (glibc 2.35 or later: Ubuntu 22.04, Debian 12 and newer). Linux is the newest and has been flown the least. [Linux package](../tools/release/LINUX.md) has its details.
- Graphics: a Vulkan driver on Linux and Android. The desktop game also has a software renderer in Options, GRAPHICS, ADVANCED. The slowest PC the project measures on has a GTX 960 at 1920 by 1080. The quality level and render scale in section 10 are for machines like it.
- Disk space: a desktop download is about 3.1 GB, and the Windows and Linux setups ask for twice that while they install.

### 2.3 Optional

- A game controller, or a stick and throttle (section 5).
- Your own copy of the original CD's music tracks, if you want Classic's missions to play them (section 11).

---

## 3. Installing, and the first run

On Windows and Linux you need one file from the [releases page](https://github.com/Alopexus/OpenMercs/releases), the setup. It downloads the rest itself. On macOS and Android, download every file listed for your system into one folder and keep their names.

- **Windows.** Run `OpenMercs-Setup.exe` and choose an installation folder. The setup says how much it will download and how much room it needs, then downloads the latest release, checks it and installs it. The programs have no publisher signature, so Windows may warn you.
- **macOS.** Open the `.dmg` with its `.dmgpart` beside it, and start **OpenMercs**. The app is not notarised, so macOS may refuse to open it. Leave your Mac's protections on.
- **Linux.** Run `bash OpenMercs-Setup-linux-x64.sh` as your normal user. It says the same and asks before it downloads; with `--download` it does not ask. It needs `curl`, and it adds a menu entry.
- **Android.** Install `OpenMercs.apk`, then see section 5.5.

**If the download stops.** A download that breaks off carries on where it stopped, also after a restart: start the setup again and choose the same folder. On Windows, **CANCEL** asks whether to keep what has arrived or delete it. On Linux, press Ctrl-C to stop; what has arrived is kept. It waits beside the installation folder, in `.OpenMercs-download`, and goes away when the installation is done. To get rid of it without installing, press **DELETE DOWNLOAD** in the Windows setup, run the Linux setup with `--forget`, or delete that folder.

**If you have the files already.** On Windows, press **I HAVE THE FILES** on the first page and choose their folder. On Linux, add `--package` and the folder. The folder above it will do too, and so will the names a browser gives a second download, such as `windows-x64-0003 (1).pack`. The setup checks what is in every file. If they are all there it installs from them and uses no network. If some are missing or damaged it names them, copies the ones that are whole and downloads only the rest. Your own files stay as they are; you can delete them afterwards.

**Without a network.** Download every file listed for your system on another computer and bring them over with the setup. Put them beside it, or choose their folder as above.

**The first run.** The launcher opens and asks for the original game.

You do not need to install the original. The launcher reads its CD, a disc image or a folder. You do not need to unpack it either: a ZIP, 7z or RAR with one of these in it will do.

1. At the first start it looks by itself: in the CD drives, in the folders the original's installer used, and in your Downloads, Desktop and Documents. Nowhere else, and **STOP LOOKING** ends it. On a Mac it leaves your own folders alone until you press **SEARCH FOR ME**.
2. If it finds copies, it shows them with their edition, the best first. Press **USE THIS ONE**.
3. If not, press **FIND MY GAME** and choose the disc image, or open the CD or the folder and press the button there. Or drop any of them anywhere on the window.
4. From a CD, an image or a packed file it copies what the game needs, about 160 MB, into its own folder. An installed copy is read where it is. It checks the files and says what is missing.
5. Press **CONTINUE**, choose the soundtrack, then **PLAY**.

ZIP files open on every computer. For 7z and RAR the launcher asks the computer: Windows 11, an up-to-date Windows 10 and macOS open most of them by themselves, Windows also with 7-Zip if you have it, and Linux needs `bsdtar` (libarchive-tools), `7zip` or `unrar`. While it opens a packed file, the launcher needs room for the disc image in it, tells you how much, and frees it again.

If a copy cannot be used, the launcher says why and what to do next, and **NEED HELP?** opens [the guide](guides/finding-your-game.md) at that place.

The launcher remembers the folder. Its other pages set the display, soundtrack, game rules, controls, add-ons and multiplayer, and **PLAY IN STEAMVR** starts the game in a headset. **GAME FILES** changes the folder later.

**Updates.** The launcher looks for a new version when it starts, unless you turn that off on its **UPDATES** page. It downloads and checks the update while you play, and **RESTART TO FINISH** installs it. Versions after 1.0.1 show the download's progress and let you pause, resume or cancel it. **ROLL BACK** returns to the version before, though an older version may not read newer saves. The launcher keeps the version you play and the one before it, about 3 GB each, and removes older ones by itself. You do not need a new setup for that, and a setup does not change an installed copy.

**Messages.** Under **PLAY** the launcher can show a short message from the OpenMercs team: news, or a known fault. The × puts it away. It asks `motd.openmercs.com` when it opens. That address sees your internet address, as any website does, and the launcher sends it nothing else about you or your computer. **Show messages from the OpenMercs team on Home**, on the **UPDATES** page, turns it off.

On Linux, **FIND MY GAME** and **BROWSE** need `zenity` or `kdialog` installed. Without one the window says so, and pasting or dropping still works.

When you plug in a stick, a throttle or pedals for the first time, the game asks, over the main menu, which setup it is. Answer with the device's own trigger, or with the keyboard: Enter applies the setup shown, and Esc is "not now". If you choose "not now", it asks again at the next start; an answer is remembered in `controls.json`.

**Where your files are kept.** Saves, `graphics.json`, `controls.json`, `install.json`, the sound settings and the logs are in a folder called `Mercs`. On Windows it is `%APPDATA%\Mercs`. Elsewhere the code uses `$XDG_DATA_HOME`, or `~/.local/share`.

**Removing it.** Use Windows' installed apps list, or run the Linux setup again with `--remove`. Your saves and settings stay. Delete the `Mercs` folder yourself if you want them gone too. Nothing is written into your copy of the original.

---

## 4. Classic and Enhanced

OpenMercs has two presets. The original game had one way to play. Classic is that way, with a few visible faults corrected. Enhanced is this project's way: the same missions, with fixes and a newer look.

Each preset is two things:

- **Rules** (how the game plays): Options, **GAMEPLAY** tab, **Preset**.
- **Presentation** (how it looks and sounds): Options, **PRESENTATION** tab, **Preset**. The preset also sets the soundtrack and its loop on the **SOUND** tab.

Each has **CLASSIC**, **ENHANCED** and **CUSTOM**. If you change any single option under a preset, the preset reads **CUSTOM**. You can mix: the original's rules with the modern look, or the reverse.

### How to choose

- When you found a career, the form asks for a **Ruleset**, CLASSIC or ENHANCED. "Options can change either later," the form says.
- The preset is kept with the career.
- The rules are fixed for a flight: nothing switches in the air. The mission menu (Esc) has a row, **Restart as Enhanced** or **Restart as Classic**, that ends the attempt and starts the same mission again from its start under the other preset.
- In a net game the host's server sets the rules. You do not.

### What differs

The two columns below are read from the code's two presets. Each row but the last is a switch you can set on its own in Options (the last is set by the preset alone).

**Rules.**

| Switch in Options (GAMEPLAY) | Classic | Enhanced |
| --- | --- | --- |
| A leg emptied of structure | goes on the per-hit draw | holds once, then goes |
| Armour facings follow | the legs | the torso |
| Weapons converge | on the aim distance, as the original | on the crosshair |
| Target at Reticle | the first press on a structure can fail | one press takes it |
| Missiles lock | only while a guided weapon is selected | with any launcher aboard |
| Locked missiles | steer at where the target is | lead the target |
| Launchers fired together | share one splash crowd | each splash in full |
| The AI's aim | fixed per opportunity | closes on its target |
| The AI fires | into a wall in the way | holds fire while a wall is in the way |
| An AI Mech | stands in a burning wreck's blast | keeps clear of burning wrecks |
| Flying craft | a DropShip can crush a Mech | pass over Mechs harmlessly |
| Ground | the original's flat floor | rolling ground and rocky unevenness |
| City roofs | bare | have raised tiers a Mech stands on |

Enhanced also changes more than the page lists (weapon timing and damage, how Mechs walk off a wall, how the AI steers round things). The project's register of departures, `docs/divergences-from-the-original.md`, lists each one.

**Presentation.**

| Look | Classic | Enhanced |
| --- | --- | --- |
| HUD | the original's | the Enhanced HUD, with the remade cockpit's own screens |
| Mechs | the archive's models | remade models, where a chassis has one |
| Sky | the original's dome | the modern sky: clouds, weather and distant spires |
| Rain, snow, ash | the original's | modern, with lightning on the rain maps |
| Cockpit view | level, the reticle riding the tilt | follows the aim, the reticle centred |
| Palette fades | the authored lookup | arithmetic |
| The eight-bit look | on | off |
| Smoke and fire cards | as the original's 8-bit build draws them | left out |
| Missile and explosion light | the original's box | fades with distance |
| Thermal view's filter | the whole picture | the cockpit glass |
| Helicopter rotors | a flipbook | spun |
| Mech legs | as recovered from the original | planted feet |
| Missions' music | your own copy of the CD tracks, from a folder you name | the remade soundtrack |
| A track at its end | to its end, then the disc's gap | loops with no gap |

Classic's picture keeps the original's artefacts that have not been corrected. The texture filter, the damage shade, the order of effects and the death card are corrected in Classic too.

Eighteen of the original's Mech chassis have remade models: Assassin, Atlas, Awesome, Catapult, Centurion, Commando, Crab, Flashman, Hunchback, IS Jenner, Javelin, Kit Fox, Nova, Panther, Stalker, Summoner, Timber Wolf and Warhawk. Every other chassis draws the archive's model in both presets.

---

## 5. Controls

### 5.1 Keyboard and mouse

These are the defaults. You can change every one of them (see 5.4).

**Mouse.**

<!-- BLOCK:mouse -->
| Mouse | Does |
| --- | --- |
| Moving the mouse | Aims the torso |
| Left button | Fire group 1 (held) |
| Right button | Fire group 2 (held) |
| Middle button (wheel click) | Fire group 3 (held) |
| Forward thumb button | Fire group 4 (held) |
| Back thumb button | Fire group 5 (held) |

<!-- /BLOCK -->

The left button is not the trigger. The trigger is `Left Ctrl`.

**Keyboard.** A `;` joins two keys of one row that do two things. "Classic HUD" and "Enhanced HUD" name the HUD you have chosen in section 4.

<!-- BLOCK:keyboard -->
| Group | Does | Key |
| --- | --- | --- |
| Moving | Turn the legs left, right | A, D |
| Moving | Full throttle while held; full-speed reverse while held | W; S |
| Moving | Throttle up, down | = and -, or keypad + and - |
| Moving | Reverse (a latch) | Backspace |
| Moving | Jump jets, straight up (held) | Space |
| Moving | Jump jets forward, back, left, right (Space held) | W, S, A, D |
| Moving | Power the reactor down, or up again | P |
| Moving | Override a shutdown | O |
| Moving | Eject | Alt+E |
| Moving | Autopilot to the nav point | H |
| Moving | MASC on, off (on a Mech that has it) | J |
| Aiming | Recentre the torso | Home |
| Aiming | Align legs to torso: turn the legs to where the torso faces | F |
| Aiming | Nudge the torso (keypad 0 not held) | Keypad 4, 6, 8, 2 |
| Aiming | Free look (held): the mouse turns the head | C |
| Aiming | Glance left, right (cockpit view) | Keypad 7, 9 |
| Targeting | Next target | T |
| Targeting | Previous target | R |
| Targeting | Nearest enemy | E |
| Targeting | Target at the reticle, friendly or not | Q |
| Targeting | Nearest friendly | not bound; assign it in Controls |
| Targeting | Clear the target | Shift+T |
| Targeting | Inspect the target | I |
| Targeting | Next, previous nav point | N; Shift+N |
| Weapons | Select weapon 1 to 9; none | 1 to 9; 0 |
| Weapons | Next weapon | Tab |
| Weapons | Put the selected weapon in group 1 to 5 | Shift+1 to Shift+5 |
| Weapons | The trigger: fire the selected weapon (held) | Left Ctrl |
| Weapons | Move over the weapon grid (Enhanced) | Arrow keys |
| Weapons | Put the weapon in the group, or take it out (Enhanced) | Right Ctrl |
| Weapons | Fire group 1, group 2 (held) | [ and ] |
| Weapons | Fire the current group (held) | ; |
| Weapons | Fire the current group and move on to the next group (held) | Shift+; |
| Weapons | Next weapon group | ' |
| Weapons | Toggle group fire | \ |
| Weapons | Alpha strike (every weapon) | G |
| Weapons | Anti-missile system on, off | Shift+G |
| Weapons | Jettison the selected weapon's ammunition | K |
| Views | Cockpit or chase view | V |
| Views | The free camera | Shift+V |
| Views | Cockpit zoom; reset it | Z; Shift+Z |
| Views | Show or hide the cockpit's structure | U |
| Views | Light amplification | L |
| Views | Searchlight (Enhanced; it needs shadows, so not on Low quality) | Shift+L |
| Views | Image enhancement (Clan Mechs only) | Y |
| Views | Hide, show the HUD | Page Up |
| Views | Fullscreen on, off | Alt+Enter |
| Radar and panes | Radar mode (Classic HUD) | F2 |
| Radar and panes | Radar map | F3 |
| Radar and panes | Radar zoom in, out | X; Shift+X |
| Radar and panes | Target display mode | F4 |
| Radar and panes | Cycle the lower-right pane | F1 |
| Radar and panes | Toggle panes (Classic HUD): damage wireframe, heat bars, rear view, down view, weapon display | F5, F6, F7, F8, F9 |
| Radar and panes | Cycle the other panes | Shift+F1 to Shift+F6 |
| Radar and panes | Ordnance view: the camera follows your newest missile | F10 (Shift+F10 under the Enhanced HUD) |
| Radar and panes | Step the dash's left, centre, right display (Enhanced HUD) | F9, F10, F11 |
| Radar and panes | Switch the cockpit's mode, Active and Quiet (Enhanced HUD) | End |
| Radar and panes | Objectives; reset the panes | F12; Shift+F12 |
| The lance | Command Computer (Classic: a list picked by number; Enhanced: a radial, hold B) | B |
| The lance | Address all points, point 2, point 3 | Alt+1, Alt+2, Alt+3 |
| The lance | Order the addressed point | Alt+A attack, Alt+D defend, Alt+J or Alt+R join, Alt+F disengage, Alt+W engage at will, Alt+S shut down |
| The lance | A hired aerotech: attack your target; come back | Alt+X; Alt+C |
| Game | Mission menu (pauses the mission) | Esc |
| Game | After the mission ends: next viewpoint; leave | Space; Ctrl+Q |
| Game | Recentre a tracked head (head tracking only) | Insert |
| Game | Recentre the headset (VR only) | Keypad 5 |

<!-- /BLOCK -->

Notes on the table:

- **Throttle.** `W` holds full throttle while it is down; let go and the throttle is the level `=` and `-` left. `S` held is full-speed reverse and wins over `W`; let go and the Mech stops. `=` and `-` move the lever; two seconds takes it from stop to full. `Backspace` latches reverse on and off.
- **Jump jets.** `Space` held fires them straight up. With `Space` held, `W`, `S`, `A` and `D` steer the jets forward, back, left and right, and neither turn the legs nor move the throttle.
- **MASC.** On a Mech fitted with it, `J` turns MASC on and off. **Under Enhanced** it adds 10 to 20 % to the top speed, by the Mech's weight and technology, and the Mech picks up, slows and turns faster. The speed bar's scale grows to match. A gauge beside the speed bar fills in ten seconds while MASC is on and drains in fifty while it is off. Past the mark at three quarters the gauge turns red and MASC damages both legs every half second until you turn it off. Your Mech's figure on the HUD shows it: its colours follow the armour or the structure under it, whichever is worse. Left on from empty, a leg gives way after 12 to 17 seconds, the Mech limps and MASC switches itself off. You can switch it on again, but that soon costs a leg. Losing a leg or any part of the MASC ends it. **In Classic** it is the original's: about a sixth more speed that surges with the stride, no gauge, and now and then a malfunction that switches it off and adds half of the heat the Mech carries. In both, the jump jets keep their fuel. A pad has an action for it in **Controls**, with no button set.
- **Weapon groups.** There are five groups. A weapon goes in a group with `Shift` and a number key, 1 to 5. Under Enhanced a weapon can be in several groups or none: the arrow keys move a cursor over the weapon grid, and `Right Ctrl` puts the weapon in that group or takes it out. The five mouse buttons fire groups 1 to 5. In a career you can also set a Mech's groups in the **MECHLAB**, where they are kept with the Mech.
- **The F-keys differ by HUD.** In Classic, `F5` to `F9` toggle the panes (damage wireframe, heat bars, rear view, down view, weapon display) and `F10` is the ordnance view. Under the Enhanced HUD, `F9`, `F10` and `F11` step the dash's left, centre and right displays through their pages, and the ordnance view moves to `Shift+F10`. The Enhanced HUD's radar is always on, so `F2` does nothing there.
- **The Command Computer.** In Classic, `B` opens a list that you pick by number. Under Enhanced, hold `B` for a radial menu: point at an order with the mouse and let go to send it. A quick tap leaves it open for a click.
- **After a mission ends,** `Space` walks the camera over the mission's actors, and `Ctrl+Q` leaves.
- **Outside camera.** With the chase view, keypad 0 held with other keypad keys moves the camera. Not listed above.

### 5.2 A controller

An Xbox, PlayStation or other standard controller works beside the keyboard and mouse, on Windows, macOS, Linux and Android.

**Sticks.** The left stick turns the legs (left and right) and sets the throttle: up and down move a lever that stays where you set it. The right stick aims the torso. Options, **CONTROLS**, has sensitivity, dead zone, trigger threshold, inverted aim, swapped sticks and rumble settings.

**Buttons.** Hold **View** (Xbox) or **Create** (PlayStation) for a second layer. Tap it for the autopilot. The table is the controller's default; each cell is the game's own name for the action.

<!-- BLOCK:pad -->
| Button (Xbox / PlayStation) | Pressed alone | With View (Create) held |
| --- | --- | --- |
| RT / R2 | Fire group 1 | Alpha strike |
| LT / L2 | Fire group 2 | Fire group 5 |
| RB / R1 | Fire group 3 | Next weapon group |
| LB / L1 | Fire group 4 | Fire selected weapon |
| A / Cross | Jump jets (stick steers) | Target nearest enemy |
| B / Circle | Next target | Previous target |
| X / Square | Target at reticle | Inspect target |
| Y / Triangle | Cockpit / chase view | Override shutdown |
| D-pad up | Next nav point | Previous nav point |
| D-pad down | Reverse | Cycle the lower-right pane |
| D-pad left | Next weapon | Cockpit zoom |
| D-pad right | Radar map | Toggle group fire |
| View / Create | tap: autopilot; hold: the second layer | - |
| Menu / Options | Mission menu | Objectives |
| L3 | Full stop | Jettison ammunition |
| R3 | Recentre torso | Command Computer |

<!-- /BLOCK -->

In menus, the D-pad or the left stick moves, **A** (**Cross**) takes and **B** (**Circle**) goes back. **LT** and **RT** jump between a page's panels, and **A** on a store item sets how many to buy or sell. In the MechLab, **LB** and **RB** change the section, **X** strips a part, **Y** fits one, **Menu** applies the work and **View** discards it. Pictures of the buttons appear on the controls they press. Options, **CONTROLS**, chooses the kind or turns them off.

### 5.3 A stick and a throttle

Flight devices (sticks, throttles, pedals, button panels) are read through SDL3. The first time a device appears the game asks which setup it is (section 3) and offers a default profile for the kind of device. Under Classic the offer is one of the original's four joystick presets; under Enhanced it is a profile written for this project. Both are listed below.

**One stick.**

<!-- BLOCK:stick -->
| Control | Classic flightstick | Enhanced stick (one stick alone) |
| --- | --- | --- |
| Stick X | turns the legs | aims the torso, left and right (at a rate) |
| Stick Y | torso tilt (absolute) | aims the torso, up and down (at a rate) |
| Twist | torso pan (absolute) | turns the legs |
| Lever | throttle (the bottom of its travel is a stop) | throttle (the bottom tenth of its travel is reverse) |
| Button 1 | Fire selected weapon | Fire group 1 |
| Button 2 | Next weapon | Fire group 2 |
| Button 3 | Target at reticle | Fire group 3 |
| Button 4 | Next target | Fire group 4 |
| Button 5 | - | Jump jets (stick steers) |
| Button 6 | - | Next target |
| Button 7 | - | Target at reticle |
| Button 8 | - | Target nearest enemy |
| Button 9 | - | Cockpit / chase view |
| Button 10 | - | Cockpit zoom |
| Button 11 | - | Next nav point |
| Button 12 | - | Fire group 5 |
| Hat 1 | glance up, down, left, right | look up, look down, look left, look right |
| Hat 2 | - | cockpit zoom, cockpit / chase view, previous nav point, next nav point (up, down, left, right) |

<!-- /BLOCK -->

The Classic flightstick's throttle is the fourth axis, and its twist the third, on a stick with four axes or more. On a stick with three, the third is the throttle and there is no twist binding. The original's four presets are a Flightstick Pro, a SideWinder, a Thrustmaster and a plain joystick; the game picks one by the device's name, then by its axes, buttons and hats.

**A stick with a separate throttle (Enhanced HOTAS).**

<!-- BLOCK:hotas -->
| Control | Enhanced HOTAS: the stick | Enhanced HOTAS: the throttle |
| --- | --- | --- |
| Axes | X and Y aim the torso, the twist turns the legs | first axis is the throttle (with a reverse zone) |
| Button 1 | Fire group 1 | Jump jets (stick steers) |
| Button 2 | Fire group 2 | Next target |
| Button 3 | Fire group 3 | Target at reticle |
| Button 4 | Fire group 4 | Target nearest enemy |
| Button 5 | Fire group 5 | Previous target |
| Hat 1 | look up, look down, look left, look right | cockpit zoom, cockpit / chase view, previous nav point, next nav point (up, down, left, right) |
| Hat 2 | cockpit zoom, cockpit / chase view, previous nav point, next nav point (up, down, left, right) | - |

<!-- /BLOCK -->

There are further Enhanced profiles for two sticks (the right stick aims and fires, the left walks and turns), for pedals (the rudder turns the legs, and optionally the toe brakes as throttle and full stop), and for a button panel (rows of eight buttons, the display cycles first).

A stick's hat looks around the cockpit: it pans under Enhanced and glances under Classic. Two identical sticks the system cannot tell apart are named on the main menu by pulling the left one's trigger.

### 5.4 Rebinding

Options, **CONTROLS**, rebinds every button of a controller, and each axis and button of a flight device, and saves the bindings in `controls.json`. It also loads, saves and exports a device's profile.

**The keyboard and mouse** are on the launcher's **CONTROLS** page and in Options, **CONTROLS**. Pick a binding, then press the key or button. `Shift` and `Alt` can be part of it, and the wheel can drive an action that is one press. `Esc` stops waiting. If another action has the key already, the row asks: **Keep both** leaves it on the two, and one press then does both; **Replace** moves it; **Cancel** changes nothing. **Toggle** makes a held action stay on until you press again. The sliders set the mouse's sensitivity. The launcher and the game share these settings.

**Decrease throttle also reverses** is a setting on the same page, off until you tick it. With it on, Decrease throttle slows you to a stop and waits there. Let go and press it again to back up; the longer you hold it, the faster you go. Increase throttle brings you back the same way: it stops at zero, and a second press goes ahead. Holding Forward or Reverse still takes over, and leaves you stopped when you let go. Full stop stops you. **Toggle reverse** turns you round at the speed you have.

### 5.5 Android and touch

**The first run.** Under **Game files**, choose your Titanium folder or a ZIP of it. The app copies what it needs into its own storage, about 170 MB, and leaves your files alone. Then open **Updates**, press **Choose release folder** and pick the folder with the manifest, signature and numbered packs. An update is the same two steps: the new APK first, then its data.

**In a flight.** The game is played in landscape.

| Control | Does |
| --- | --- |
| Press the drive area | The drive stick appears under your thumb: it turns the legs and sets the throttle |
| Drag on the look area | Aims the torso |
| FIRE, JUMP | Press; drag to keep aiming, or to steer the jets |
| MASC | Beside PAUSE, only on a Mech whose MASC works: tap for on and off. Under Enhanced the gauge is along its foot |
| NEXT | Tap for the next target, hold for the target at the reticle |
| OPTICS | Tap for the thermal view, hold for the searchlight |
| PAUSE | The mission menu |
| The tray | Nav points, objectives, view, recentre, lance orders, inspect, chat and the touch settings |

The touch settings change the hand, size, opacity and look speed.

**Typing.** A tap on a text field opens your phone's own keyboard. **Controllers**, **Typing** in the app switches to the game's built-in one. A controller or a flight stick works as on a computer.

---

### 5.6 A VR headset

**PLAY IN STEAMVR** in the launcher starts the game in the headset. Your head does the looking and the leaning; the weapons still go where the torso aims.

- **Sit as you mean to fly.** The game takes the way you sit as the pilot's seat a moment after the headset is on and still.
- **Keypad 5 recentres the view**, at any time. Look ahead when you press it: the way you face becomes ahead. You may look down to find the key.
- **Unpausing recentres it too.** Closing the mission menu takes the place your head is in. If you are looking well to the side at that moment, ahead stays where it was. Taking the headset off and putting it back on does the same, where the headset's software reports it.
- **The view goes dark when you lean into the cockpit's wall, canopy or dash.** Lean back and it clears. If it is dark while you sit normally, press keypad 5.

## 6. Flying a mission

### 6.1 The HUD

**Classic** draws the original's HUD, which is not changed. **Enhanced** draws the Enhanced HUD over it and replaces the elements it covers. You choose it on the PRESENTATION tab. Which of its parts show is set on Options, **GRAPHICS**, **HUD**: the lance, the compass, the centre, the target, your own Mech, the weapons and the console, and the lead marker.

### 6.2 Weapons and fire modes

- Select a weapon with `1` to `9`, or step with `Tab`. `0` selects none. Put the selected weapon in a group with `Shift+1` to `Shift+5`.
- **The trigger** (`Left Ctrl`) fires the selected weapon.
- **A group key** fires its group. `[` and `]` are groups 1 and 2; the five mouse buttons are groups 1 to 5. `;` fires the current group.
- **Chain fire and group fire.** Under chain fire a press fires one weapon of the group, then the next press fires the next. Under group fire a press fires every ready weapon of the group together. `\` toggles between them.
- **Alpha strike** (`G`) fires every weapon.
- **Range** (Enhanced). A shot does its full damage out to the range the weapons table lists, then less and less, down to nothing at twice that range. The table shows a weapon in yellow while your target is past its range, and its range in red where nothing would be left.

### 6.3 Heat

The weapons you fire, and some things that hit you, heat your Mech, and the heat bar fills. Past a limit the reactor shuts down; the bar's label reads Shutdown. `O` overrides a shutdown, and an override costs you: a Mech with no ammunition loses a third of its centre torso's structure for each episode of it, and a Mech carrying ammunition risks the ammunition bin. Powering down on purpose, and up again, is `P`.

### 6.4 The radar

In Classic, `F2` steps the radar through three modes, `F3` shows the radar map, and `X` and `Shift+X` zoom in and out. Under the Enhanced HUD the radar is always on.

### 6.5 Objectives

`F12` shows the mission's objectives (on a controller, hold View and press Menu). Some missions cannot be completed until you inspect a target: hold it as your target, come within about 274 metres, and press `I`. The target box then shows for two seconds what the thing carries or who flies it. Where the mission sends you to something known, the Enhanced HUD marks it NOT SCANNED from the start; where finding it is the task, inspect what you meet, and the right one is marked IDENTIFIED once you have.

### 6.6 Your lance

Up to three lancemates fly with you, the first assigned on **PERSONNEL**. Some missions take only one, and some none, the Solaris matches among them: the contract, the briefing and **PERSONNEL** say how many and who stays behind. In co-op the other players always fly.

Your lancemates take orders from the Command Computer (`B`). You can address all points together or one at a time, and give six orders:

| Order | Shortcut (Alt held) |
| --- | --- |
| Attack my target | `Alt+A` |
| Defend my target | `Alt+D` |
| Join formation | `Alt+J` or `Alt+R` |
| Disengage | `Alt+F` |
| Engage at will | `Alt+W` |
| Shut down | `Alt+S` |

`Alt+1`, `Alt+2` and `Alt+3` address all points, point 2 and point 3. The Command Computer also changes the formation: echelon left or right, line abreast, line astern, V and wedge.

**A hired aerotech** flies with you in single player. Hire him at a Starport on **PERSONNEL**, **SUPPORT**, and press **SELECT SUPPORT**. He joins from 2 km behind in the fighter his record names, circles you and holds his fire; under Enhanced rules he answers an aircraft or a DropShip that comes after him, and from anything else that shoots at him he climbs away, up to 800 m from you, until it stops; then he comes back. Sent at a target he stays at it and does not get away, so he is shot down sooner. `Alt+X` sends him at your target and `Alt+C` calls him back; in the Command Computer he is **Aerotech**, below your lancemates, and he takes those two orders and no other. On a touch screen: **ORDERS**, **AERO**, then **STRIKE** or **RECALL**. An order given to all is not for him. He comes on missions that allow three lancemates and on generated contracts. **PERSONNEL** and the briefing say whether he flies the next one, and a mission that bars him does not charge his salary. If he is shot down you lose him; if he comes home his fighter is whole again, free.

### 6.7 The mission menu

`Esc` pauses the mission. The menu offers Resume, Options (the same rows, in a flight), Controls, Restart as the other preset, Abort mission (it counts as a failed mission in a campaign, except under Enhanced on a contract whose loss would end the career: there you go back to before the mission and can fly it again), and Quit game. In co-op the commander's abort ends the mission for everyone; a guest who leaves ends it for himself alone. After a mission is over, Abort reads "Leave mission".

**Controls** shows what each button and key does, with your own bindings, and opens on whatever you used last:

- **CONTROLLER**: a drawing of your pad, Xbox or PlayStation, with what each button does. Under each action, in amber, is what it does with View (Create) held.
- **KEYS: MOVEMENT**, **KEYS: WEAPONS** and **KEYS: DISPLAYS**: every keyboard and mouse action with its keys, the lance's orders among the displays.
- **FLIGHT DEVICES**: a stick's, a throttle's or pedals' bindings, when one is connected or bound.
- **VR CONTROLLERS**, in a headset: what to press for each of a pad's buttons, and what that does.
- **TOUCH**, on a touch screen: the buttons on the screen, in the tray and in the orders.

Left and right (or `Q` and `E`) change the tab, and `Esc`, B or **BACK** goes back. The page only shows the bindings; change them in the main menu's Options, **CONTROLS**.

---

## 7. The career

The title offers:

- **MERCENARY COMMANDER**: run a company with its finances, a contract board, hiring and the MechLab.
- **MERCENARY**: fly a linear run of missions, with no books to keep. Its HANGAR and STORE are locked.
- **LOAD CAREER**.
- **BACK TO THE BRIDGE**, when a career is open.

A career has a company name, a commander's name and a ruleset (section 4), and one difficulty for the career: EASY, MEDIUM or HARD, on Options, **GAMEPLAY**. Medium is the default under both presets.

A career's screens are tabs along the top: **BRIDGE**, **MERCNET**, **CONTRACTS**, **PERSONNEL**, **MECHLAB**, **HANGAR**, **STORE**, **REPAIR** and **CO-OP**.

- **Contracts**: choose a contract, read its briefing and depart. The game picks none for you: after a load, or on a new board, **REVIEW DEPARTURE** is grey until you choose one, unless the board has only one.
- **HANGAR**: the Mech bay. The contract's Mechs for sale, and your own.
- **MECHLAB**: edit a Mech's loadout from your inventory. Copies of an item are one row with their count (× 4), and **Ammo** has its own tab beside the weapons'. Double-click a row (tap it twice on a touch screen) to fit it into the selected section, and a fitted part to take it off, or use **FIT** and **−**; what cannot be done says why in the bar. Anywhere on a section's card selects the section. **ALLOCATE REMAINING ARMOUR**, in the Whole Mech panel (on a touch screen, on the **ARMOUR SPACE** row), spreads all the armour the free tonnage still allows evenly over the front; rear armour stays as you set it. A fitted weapon and its ammunition say whether they are Clan or Inner Sphere, in the slots and in the weapon groups. A Mech's heat sinks are single or double, and the Whole Mech panel says which. Only the *Upgrade heat sinks* and *Downgrade heat sinks* kits change that: fitting one takes every heat sink off the Mech and returns them to your inventory, and you then fit sinks of the new kind that you own. A double takes three slots on an Inner Sphere Mech and two on a Clan Mech. In the Instant Action and multiplayer Mech lab, which has no kits, the Whole Mech panel has a switch that does the same, and two more beside it: the armour, standard or ferro-fibrous, and the internal structure, standard or endo steel (the ENGINE step on a touch screen). Each reserves the slots the *Ferro-fibrous armour* or *Endo steel* kit takes in a career, 14 on an Inner Sphere Mech and 7 on a Clan Mech: first in the centre torso, then the side torsos, the legs and the arms, never the head. A reserved slot is shown dimmed and marked "moves": fit a weapon, equipment or an XL engine into it and it moves to the next free slot, so it never blocks a part while the Mech has room. A part is refused only when the whole Mech lacks the slots, with the numbers, and a reserved slot comes out only by switching its kind back to standard. A career's Mech lab does the same with the kits: fitting the *Ferro-fibrous armour* or *Endo steel* kit reserves its slots at once, they move aside for parts in the same way, and **RETURN KIT** on the Whole Mech panel (the ENGINE step on a touch screen) takes the kind off and puts the kit back in your inventory. **WEAPON GROUPS** (the **GROUPS** step on a touch screen) puts each fitted weapon in one of the five groups and sets each group to chain fire or group fire. Both are part of the lab's work: **ACCEPT** keeps them with the Mech and the career's save, at no charge, and the Mech launches with them. You can set them between the missions of a contract too, while the rest of the Mech lab waits for a Starport, and what you change in flight stays with the Mech after the mission. Under Classic a weapon is in one group and the whole Mech has one fire-mode toggle, set in flight: a Classic mission leaves the shared groups and fire modes you set under Enhanced as they were.
- **STORE**: buy, sell and repair equipment. Under Enhanced, **SELL** and **REPAIR** act on the row you pick; under Classic, **SELL** takes a damaged copy first, as the original did.
- **REPAIR**: repair your Mechs, a section at a time or all in one press, for a price (free in Mercenary mode).
- **PERSONNEL**: the people you can hire, and the ones you have. **SUPPORT** is the aerotech pilot (section 6.6).
- **After a won mission**: the debrief, then salvage where there is some. A damaged part cannot be fitted until you repair it in the **STORE**, for 15% of its value. **STORE MECH** keeps a wreck as a Mech, its damaged parts still on it. A damaged weapon does not fire, a damaged heat sink does not cool and a damaged jump jet does not lift until **REPAIR** mends it on the Mech, also for 15%. Taken off in the **MECHLAB**, it goes to your stores damaged.
- **Saves**: the Save and Load screen.

Mission payment, salary, repairs and parts follow the original's rules; the project's specifications are in `docs/behavior/campaign-*.md`.

---

## 8. Instant Action

The title's **INSTANT ACTION** sets up a single mission, outside any career.

- **Your lance** and the **enemy lance** have three places each. The arrows step through a chassis's variants and then your saved designs, and **CHANGE MECH** opens the list to search. Any enemy can be random. Your lancemates' places and the second and third enemies' can be left empty.
- **EDIT A COPY IN MECHLAB** opens the MechLab on a copy: the loadout, armour, engine, heat sinks, weapon groups and paint. **SAVE AS** keeps it as a design you can pick here and in multiplayer.
- **The mission** is random, search and destroy, defend or recon, on a random or chosen planet, at EASY, MEDIUM or HARD, which sets the enemy pilots' skill.
- **The seed.** The same seed and settings give the same mission. **ROLL** makes a new one, and so does opening the page from the main menu. Coming back from the mission keeps the seed, so you can fly it again.
- **LAUNCH** flies it. You come back to this page when it ends.

---

## 9. The net game and co-op

### 9.1 Joining a net game

The title's **MULTIPLAYER** page:

1. Type a **Callsign**.
2. Pick a **Mech** (the server seats you in it where a seat is free; otherwise in its own choice, and the match's first line says so). The list holds the Mechs the campaign's missions field, 48 of them; the Elementals' armour, vehicles and turrets the missions also field are not offered.
3. Pick a game from **THIS NETWORK**, **INTERNET**, **FAVOURITES** or **RECENT**, or type **Direct connect**: a host, or `host:port` (47100 unless the host says).
4. If the host set a **Password**, type it. It is kept until you quit and never saved.
5. Press **JOIN**.

The first connection to an address records its server's certificate; a later one must present the same one. A refusal is shown on the page in red, with its reason; a game listed as another build or another protocol refuses yours. Under a failed join the page offers **TROUBLESHOOT** (the step that failed, what is known and what to try), **RETRY** (the same join again, the seat reviewed afresh) and **BACK** (the notice put away, your selection kept). In the troubleshooter, **CHECK AGAIN** asks the selected game's address once, for up to four seconds, and **COPY SUMMARY** copies a summary that leaves out addresses, names, passwords and keys; nothing is sent anywhere.

Games on your network answer within a few seconds. You must share the host's build.

### 9.2 Hosting a net game

**From the launcher, with the game beside it.** On **MULTIPLAYER** press **HOST A DEDICATED SERVER**. The server's window opens and the launcher stays. Set the server up there and press **START**. The launcher then says **Server running on port 47100** on **MULTIPLAYER** and under **PLAY**, with two buttons: **JOIN MY SERVER** starts the game and joins it, and **SHOW SERVER WINDOW** finds the window again. If you gave the server a password, type it beside **JOIN MY SERVER** first; the launcher forgets it when the server ends. **PLAY** and the settings stay ready while the server runs, and the server goes on when you leave the game. Stop it in its own window.

One game and one server can run at a time. Updates, repairs, texture preparation, changes to ADDONS and the choice of other game files wait until both are closed, and the launcher stays open until then. The game and the server share the computer's processor, so a slower machine does better with fewer pilots. A co-op lobby you host in the game uses port 47100 too: give the server another **Port** if you want both.

**By itself.** The dedicated server is a program of its own, `mercs-server`, or a window of the client: `mercs-client --server-window`. It takes the original's archive, a map, the rules (`--rules enhanced` or `classic`), a name, a password, and a number of pilots. By default it plays on UDP port 47100, answers LAN searches on 47199, and listens on every network the computer is on (`--bind 0.0.0.0`), so players on your network or the internet can join with no setting changed. It says the addresses to give your friends: the dedicated server prints them as it starts and under `status`, and its window shows them on the running page. The first time it starts, Windows asks whether to let it through the firewall: allow it, on private networks at least, or nobody else can join. To keep a server to this computer alone, give `--bind 127.0.0.1`; to one network adapter, its address. Its window has a settings page, a running page and an end report. The Mechs it offers (`--mech`, the window's chips) are Mechs alone; a server given one of the archive's configurations that is no Mech will not start and says which. A campaign scene's own seats fly what the scene fields (sig2scn1's first pilot flies its Pegasus). Both programs read the same options; run `mercs-server --help` for the list. `--custom-designs` lets players bring their own MechLab designs, `--no-clan` keeps Clan Mechs and weapons out, and `--master on` puts the server on the internet list.

### 9.3 Co-op

Co-op is a career with friends. The commander hosts the career, up to three players join as members of the crew, each flies a Mech of the commander's bay that the commander assigns, and may refit it within an allowance the commander sets. A player who has been given no Mech is lent a Savannah Master, a light hovercraft, for the mission: nobody keeps it, and losing it costs nothing. The commander chooses the contract and launches; the guests fly the lance.

- **Host**: in a career, open the **CO-OP** tab and press **HOST CO-OP**. The lobby listens on every network the computer is on, and the page says the addresses to give your friends; **LISTEN ON** picks one address of this computer instead, or **THIS COMPUTER ONLY**, and the choice is remembered. The first time you host, Windows asks whether to let the game through the firewall: allow it, or nobody else can join. Set a lobby password if you want one. **LIST ON THE INTERNET** puts the lobby on the master server's list while it forms. Players waiting to join appear with **ADMIT** and **TURN AWAY**; you assign each a Mech from your bay, set the allowance, and wait for each to mark Ready. **LAUNCH** is on the contract's briefing.
- **Join**: on the **MULTIPLAYER** page, pick the lobby (or type its address) and press **JOIN CO-OP**. A lobby on your network appears in the **THIS NETWORK** list as a **CO-OP LOBBY** row with its company, commander, contract and pilots; one hosted on **THIS COMPUTER ONLY** appears only on the host's own computer, and a lobby of an older build does not appear (type its address). A lobby that is full or has a mission in flight says so and cannot be joined until it has room or the mission is settled. A locked lobby asks for its password first.

---

## 10. The options that matter

**Options** has six tabs.

- **GAMEPLAY**: the preset, the difficulty, the combat, AI and ground switches (section 4).
- **PRESENTATION**: the preset, the Mechs, the picture, lightning's flashes, and the motion rig.
- **GRAPHICS**: this machine's settings, saved in `graphics.json` and not in a career. Six tabs of rows: **DISPLAY** (resolution, window mode, vertical sync, frame cap, render scale, anti-aliasing, bloom, field of view and others), **QUALITY**, **COCKPIT**, **HUD**, **VR** and **ADVANCED**. Each row has a line under it that says what it does and whether a change takes effect at once, at the next flight, or at the next start.
- **SOUND**: the volumes and the music (section 11), and the weapon and Mech sounds library (original or the remade one, Enhanced only).
- **CONTROLS**: section 5.
- **ABOUT**: the build, the credits and the licences.

**Quality.** A level (Low, Medium, High or Max; High on a fresh install) sets seven rows at once: the world's textures, the ground's variety, the sun's shadows, a blast's own shadows, the window glass, how often the dash's displays redraw, and how far the cockpit's own lights reach. Any of them can still be set by hand, and the page then shows no level. Beside the levels: **render scale** (the scene drawn at 50 to 100 percent of the window and scaled up; the HUD and the menus stay at the window's size), **anti-aliasing**, and the **remade textures' size** (2048, 1024 or 512), with a line saying what the choices take of the video memory. If the game runs slowly, lower the quality level, then the render scale.

**Dynamic scale**, on the DISPLAY tab, does that for you in a mission. While the graphics card cannot keep up with 60 frames a second, the scene is drawn a little smaller and sharpened back up, a step at a time and never under the size you choose there (67 percent on a fresh install). When the card has room again it returns to full size. The HUD stays sharp throughout. It is on by default on Windows, Linux and Android; choose OFF to keep the picture at one size. Classic's look never uses it. The menu rooms draw at 67 percent in the same way on a card that is too slow for them at full size, and on Android always.

Classic's look keeps the original's picture whatever the quality rows say, and those rows are greyed there.

`Alt+Enter` switches fullscreen.

**In a flight,** `Esc`, then Options, holds the same rows.

---

## 11. Sound and music

### 11.1 The volumes

Options, **SOUND**, **Volume**, each from off to full in steps of 5 percent:

| Volume | What it covers |
| --- | --- |
| **Master volume** | everything, over the volumes below and the films' own sound |
| **Effects** | weapons, engines, blasts, weather, and the menus' rooms and doors |
| **Speech** | your Mech's computer, your lance, briefings, the founding letter and the starport's announcements |
| **Music** | the missions' tracks and the menus' music |
| **Interface** | the menus' own sounds: the terminal's chime and a page writing itself in |

A change is heard at once, and a short sound of that kind plays when you let go. All start at full except the music, which starts at 55 percent. On the desktop, **DEFAULT** on a row you have moved puts it back; with a pad, **A** on the row does, there and in the touch layout. In a mission, `Esc`, Options, **SOUND** has the first four.

**Music in the menus** turns the menus' music off and leaves the missions' alone.

These are this machine's, kept in `sound.json`, and both presets use them.

### 11.2 The original soundtrack

The original game's music was CD audio. OpenMercs plays either the project's remade soundtrack or your own copy of the original's tracks. The remade set is the default under Enhanced. Classic plays your copy, from a folder you name; if no folder is set, a mission under Classic plays the remade set.

Options, **SOUND**, **Music**:

- The switch "Missions play the remade soundtrack" (off: your own copy, from the folder below).
- **Original soundtrack folder** (this machine): a folder of the original CD's tracks.
- A track's loop: with no gap, or to its end and on at the next poll (the disc's gap).

Your folder may hold Ogg Vorbis, FLAC, MP3, WAV or Opus files. The game numbers them by their track-number tag, else by the number the file's name opens with, else by the number after the word "Track" in its name. Numbered from 01, with 01 as Scalpel, makes it CD track 2: the data track is left out, so 01 plays for CD track 2 and 21 for CD track 22. A rip numbered 02 to 22, as the disc, is read as the disc. A collection numbered any other way is refused in the log rather than guessed, and two files claiming one number leave that number unplayed.

Each mission plays the CD track its scene names, as the original did; training is silent.

---

## 12. Reporting a problem

Every start keeps a log of what the program printed, in the `Mercs\logs` folder; the newest ten are kept. A crash leaves a `crash-<time>.txt` there that says what happened.

To send a report, use the launcher's **REPORT A PROBLEM** page and its **REVIEW AND SEND**, or press **REPORT A PROBLEM** at the foot of Options (any tab). Either makes one `report-<time>.zip` in the logs folder and opens a form over it: a title, what happened, a preview, and **SEND**. You need no account.

**Your title and text become public.** They open an issue at [github.com/Alopexus/OpenMercs](https://github.com/Alopexus/OpenMercs/issues), with the game's build and where you sent it from. Your user name, your computer's name, home folders, e-mail addresses and IP addresses are taken out first. The preview shows exactly what everyone will read, so leave out anything else you want kept private. **The zip is not public:** it goes to the project's server, and only the developers can open it.

To keep the report to yourself, use **EXPORT LOCALLY** in the launcher, or run `mercs-client --report`, which works even when the game will not start. Nothing is sent then.

**What the zip holds:**

- `system.txt`: the build, your operating system and its version, your processor and memory, your graphics card, driver and version, and what is in the zip.
- the newest three logs and the newest five crash reports. A log lists the start's command line and every developer setting that was set in the environment.
- `graphics.json`, `controls.json` and `install.json`. `install.json` holds the path of your game's folder.
- `game-search.log`: the copies of the game you chose or the launcher found, with their paths, and what was wrong with those it could not use.

Your Windows user name and your computer's name are replaced by `<user>` and `<computer>` in every file of the zip. The files on your disk are left as they are.

**Nothing is sent before you press SEND**, and a crash sends nothing by itself. If a report cannot be sent, the form says why, and the zip stays in the logs folder. If you attach it to an issue yourself, look through it first: whatever you attach there is public.

To turn sending off, set `MERCS_REPORT_RELAY=off`. **REPORT A PROBLEM** then only makes the zip.

---

## 13. Troubleshooting

Each fault below is one the project's own documents or messages name.

| What you see | Why, and what to do |
| --- | --- |
| The launcher asks where the original game is | The search found no usable copy. Section 3. |
| The setup says to choose the setup beside the complete signed package | You have the 1.0.1 setup or an older one, and some of the downloaded files are missing from its folder. Download them all, or use the newest setup, which downloads them itself. |
| The setup says that GitHub is refusing this connection for now | GitHub answers a limited number of requests an hour from one address, and others may share yours. Wait an hour and try again. |
| The setup says that a file or the release was refused | What arrived was not what OpenMercs signed. Nothing was installed. Try again later, and report it if it stays. Do not get the files from another place. |
| An update stops with "download failed or oversized" | In 1.0.0 and 1.0.1 each part of an update has five minutes to arrive, which needs about 15 Mbit/s. On a slower connection, download the files from the releases page, uninstall the old version and run the new setup. Your saves stay. |
| Every sky is black | `SKYGND.PAR` is not beside `MW2.PRJ`. |
| A career offers no random contracts | `MW2SHELL.DLL` is not beside `MW2.PRJ`. |
| The menus are silent | `DATABASE.MW2` is not beside `MW2.PRJ`. |
| No briefing or story video | the `SMK` folder is missing. |
| Multiplayer offers only the campaign's scenes | the `Missions` folder is missing. |
| The training instructor is silent | the `KEATING` folder is not beside `MW2.PRJ`. |
| The setup window says the archive is "not the edition this is tested with" | It may play, and it may not. The window still lets you continue. |
| The game says "No scene in the archive assembled." | The mission could not be built from your copy of the original. Report it (section 12). |
| Classic's missions play the remade soundtrack | No original-soundtrack folder is set, or its numbering was refused. Section 11. |
| A row in Options is greyed under Classic | Classic's look keeps the original's, whatever is chosen. |
| A row in Options names a setting and says it decides the row | A developer's setting is set in the environment. Remove it. |
| The game closes at the start | Send a report from the launcher (section 12). |
| Another player cannot join your co-op lobby | Check **LISTEN ON** on the CO-OP page: **EVERY ADDRESS** takes players from any network, **THIS COMPUTER ONLY** none. Give them an address the page says, and allow the game through the firewall. Section 9.3. |
| A join is refused "Another build" or "Another protocol" | The host and you run different builds. |
| A saved career from an older version | It loads in a newer one. The other way may not work, so keep a copy of your saves before you update. |

---

## 14. What is not finished

What is still open in this version:

- Eighteen of the original's Mech chassis are remade. The others fly with the original's models in both presets.
- Play over the internet has had few real matches. Everyone needs the same version.
- VR has not been tried on Linux.
- The Windows programs have no publisher signature, and the Mac app is not notarised.
- Nine missions play the original's own "NO DATA AVAILABLE" briefing clip, because no other exists.

The [releases page](https://github.com/Alopexus/OpenMercs/releases) lists each version's known limitations.

---

## 15. Credits

See the [credits and licences](../tools/release/NOTICE.txt) or open About in the game. They also roll once the story's last mission is over; press any key or button twice to skip them.
