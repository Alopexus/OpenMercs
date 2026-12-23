# Desktop launcher

Build `mercs-launcher` and `mercs-client` together, and ship them as siblings.
The software-only launcher uses the client's egui host, embedded fonts, folder
picker and clipboard. It asks its sibling for one JSON operation at a time
before controller, window, audio or renderer startup. Only **Detect** enumerates
graphics adapters. The client owns validation, migration, settings edits,
archive checks, soundtrack decoding and scrubbed report generation.

The launcher needs no login. On first launch select the original Mercenaries
folder, check the edition and missing files, then choose **Use this copy**.
For your own CD music select its folder under **Soundtrack**, check and save
the folder, then select **Original CD**. The numbered tracks must identify
the disc ordering unambiguously.

Start SteamVR and connect the headset before choosing **Play in SteamVR**.
On Windows, the button and `--steamvr` find SteamVR through its OpenVR
registration or the default Steam library. They select its 64-bit OpenXR
runtime and loader for this game only. The desktop window mirrors the headset.
Explicit absolute paths in `XR_RUNTIME_JSON` and `MERCS_OPENXR_LOADER` take
precedence. On other platforms, make SteamVR the active OpenXR runtime first.

## Opening

Play shows the OpenMercs logo once before the main menu. Click or tap,
press Escape, Space or Enter, or use the controller's confirm, back or
menu button to skip. Controls and Multiplayer shortcuts and reduced motion
(`MERCS_SHELL_REDUCED_MOTION=1`) bypass the opening.

The opening plays track 20 from the bundled soundtrack at the player's
music level. Kh0rnz's footsteps and pulses follow the shell sound level.
Missing music leaves the visuals intact.

In Options → About, seven clicks or taps on Alopex during one visit
play the interactive fox. Move the pointer to turn the skull and part
the particles. Click once to scatter them, then again to return to About.
The embedded fox geometry can be refreshed from the website checkout with
`node tools/bake-opening.mjs ../Alopex_Website/site` at the repository root.

## Local release checks

Run the following commands separately in a throwaway profile. Set
`APPDATA` and `LOCALAPPDATA` on Windows or `XDG_DATA_HOME` elsewhere. Clear
any overrides that name real player settings. Set `MERCS_JOYSTICKS=off` and
`MERCS_PAD=off` for unattended tests.

```text
mercs-launcher --version
mercs-launcher --setup "<original folder>" --classic --remade --seamless
mercs-launcher --check
mercs-launcher --play
mercs-launcher --setup "<original folder>" --enhanced --original "<CD music folder>" --disc
mercs-launcher --steamvr
```

`--play` and `--steamvr` wait for the game and return its exit code.
Append `--` followed by client arguments for scripted checks. Exit 72
indicates that neither graphics presentation path could open.
`--snapshot home.png` renders Home with sample data. Use `home960.png`
for the compact layout. Neither snapshot starts the game.
`--snapshot home.png v1.json` draws Home with a message file as well
(`tools/motd/README.md`), or says what is wrong with it. `MERCS_MOTD_URL`
names another address for the message.

In a versioned install `--check` acknowledges health after validating the
original and reading settings. `--update` explicitly authorizes checking and
applying an available update and exits without restarting. The desktop UI
checks in the background, asks before changes and restarts through the
parent bootstrap. Use **Game Files** to find local data and **Updates** for
verification, repair and rollback. Save compatibility can limit rollback.

## Settings

Open **Controls** in the launcher or **Options → Controls → Keyboard & Mouse**
in the desktop game. Select a binding, then press a key or mouse button.
Shift and Alt can be combined with a key or button. Scroll to bind a wheel
direction to a single-press action. Escape cancels capture. Use **Toggle**
on a held action to keep it active until the next press.

The two editors share `controls.keyboard.json` next to `controls.json`.
The mouse sliders are multipliers. A value of 1.00 keeps the default rate.
The launcher reloads these settings when the game closes.

`launcher.json` schema 1 lives beside `install.json`, `graphics.json`,
`sound.json` and `controls.json`. `MERCS_LAUNCHER` selects another path.
The profile lease prevents another launcher writer. The game inherits
the launcher choices at the title. Saved careers retain their own rules.
Named client environment overrides still win. `MERCS_ADAPTER` selects
the exact adapter name and falls back to automatic selection if missing.
`MERCS_START_PAGE` accepts `controls` or `multiplayer`.

## The server beside the game

**Multiplayer** starts the dedicated server's window
(`mercs-client --server-window`) as a second child, under `host.lock`. The
game keeps `game.lock`. The window writes how it stands to the file
`MERCS_SERVER_STATE` names, `launcher.server.json` beside `launcher.json`,
and comes to the front at the line `show` on its standard input
([ADR 0340](../../docs/decisions/0340-a-server-and-the-game-from-one-launcher.md)).

The optional sibling executables are `mercs-addons` for local packages
and `mercs-update` for signed releases. Report export is local only.
Review the ZIP and description before sharing them.
