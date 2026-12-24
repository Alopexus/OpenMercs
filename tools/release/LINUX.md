# Linux x64 package

Linux on x86_64 is a deployment target beside Windows, macOS and Android. It uses the same signed packs, the same launcher and the same updater as Windows. See [decision 0284](../../docs/decisions/0284-linux-x64-as-a-deployment-target.md).

## What a player needs

- A 64-bit x86 system with glibc 2.35 or later: Ubuntu 22.04, Debian 12, Fedora, Arch, SteamOS 3 and what follows them. Systems built on musl are not supported.
- A Vulkan graphics driver. Without one the menus draw in software; missions have not been tried that way.
- The libraries every desktop carries: ALSA (`libasound.so.2`), udev (`libudev.so.1`), and either the Wayland client library or X11 with `libxkbcommon-x11`.
- `/usr/bin/curl` for the setup's download and for updates. A fresh Ubuntu desktop has none: the setup says so, and so does an update check. `zenity` or `kdialog` for FIND MY GAME and the BROWSE buttons; pasting a path works without them.

The setup names anything it cannot find and installs regardless.

## What a release carries

| Asset | From |
| --- | --- |
| `linux-x64.json`, `linux-x64.sig`, `linux-x64-NNNN.pack` | `pack.py --target linux-x64`, signed with the release's update key |
| `OpenMercs-Setup-linux-x64.sh` | `linux.sh`: [linux-setup.sh](linux-setup.sh) with the icon and the verifier appended |
| `mercs-update-linux-x64` | `linux.sh`: the verifier from the packed runtime, byte for byte. The setup carries the same; the file is for checking a release |
| `OpenMercs-SDK-linux-x64.zip` | `tools/addons/bundle.py` |

A player downloads `OpenMercs-Setup-linux-x64.sh` alone and runs it with `bash`. It asks GitHub for the latest release, says how much there is to download and how much room it needs, and asks before it starts. With the packs, the `.json` and the `.sig` beside it, it installs from those and uses no network. With some of them it names the others, copies what is whole and offers to download the rest. See [decision 0342](../../docs/decisions/0342-one-file-to-download.md).

| Option | What it does |
| --- | --- |
| `--download` | Fetch the latest release and install it, no questions. For scripts: without a terminal the setup downloads only when told to. What is whole beside the setup, or in `--package`, is copied and not fetched again |
| `--package DIR` | Use the files in that folder, or in the folders directly in it, by what is in them. All there: no network. Some: only the rest is downloaded, after a question or with `--download` |
| `--dest DIR`, `--no-menu` | Another folder; no menu entry |
| `--forget` | Delete an unfinished download |
| `--repair`, `--remove` | Restore the installed version, from a package or with `--download`; take it away |

An unfinished download waits beside the destination, in `.OpenMercs-download`, after Ctrl-C, a broken connection or a restart. Running the setup again with the same destination carries on. It is deleted when the installation is done. The exit status is 0 only when everything asked for was done.

The setup writes the verifier it carries to a private folder, holds it to its digest, and has it download, check the signature and every file, and write the installation. The setup itself writes a menu entry, its icon and a copy of itself for `--remove` and `--repair`. Nothing needs root.

| Where | What |
| --- | --- |
| `~/.local/share/OpenMercs` | The program: the bootstrap `mercs-update`, `current.json` and one folder per installed version |
| `~/.local/share/applications/openmercs.desktop` | The menu entry. Its name is the windows' application id, so a dock shows the icon |
| `~/.local/share/icons/hicolor/scalable/apps/openmercs.svg` | The icon |
| `~/.local/share/Mercs` | Careers, settings and logs. Removal leaves them |
| `~/.cache/openmercs` | Caches the game rebuilds |

`XDG_DATA_HOME` and `XDG_CACHE_HOME` move these as usual.

`--remove` takes away every program file it can prove it installed and the menu entry. In the program's folder it leaves the marker `.openmercs-removed`, the copy of the setup, the bootstrap `mercs-update` (it ran the removal) and any program file the player changed. A setup refuses a folder with a live installation (`current.json`) whatever build it comes from: the launcher's Updates page moves an installation between versions. A setup of another build installs over a removed folder when it holds only what removal leaves (the marker, the setup, the bootstrap, a writer lock, each a plain file): it removes the old bootstrap and the verifier writes its own. If removal kept a changed file there, a setup of another build refuses and says to move out what to keep and delete the folder. See [decision 0313](../../docs/decisions/0313-a-setup-installs-over-what-removal-left.md).

## Building it

Build on the baseline, not on a newer system: a program built against a newer glibc will not start on an older one. The release workflow builds inside an `ubuntu:22.04` container. `linux.sh` then holds every program to glibc 2.35 and to the libraries listed above, and stops if one asks for more.

```sh
apt-get install cmake make g++ pkg-config libasound2-dev libudev-dev
cargo build --locked --offline --release -p mercs-client -p mercs-server -p mercs-launcher -p mercs-update -p mercs-addons
python3 tools/release/prepare.py --fixture-only target/release "$RUNTIME" "$(git rev-parse HEAD)"
bash tools/release/linux.sh "$RUNTIME" "$OUT"
```

A release build sets `MERCS_BUILD_ID`, `OPENMERCS_CHANNEL` and `OPENMERCS_UPDATE_KEYS` as the other desktop targets do, maps the build machine's paths out of the programs with `RUSTFLAGS` and `CFLAGS` as the workflow does, and prepares its runtime from the reviewed desktop assets, which are the same files on every desktop system.

`linux-rehearsal.sh <deliver> <scratch>` installs a delivered folder into a scratch home, starts the launcher without a window through the bootstrap, refuses a second install, repairs a damaged file, removes, and installs again, then has a setup of different bytes install over what removal left, refused by the live installation and by a removed folder that kept a changed file. It needs no display and touches nothing outside the scratch folder.

`download_rehearsal.py <updater> <package> <scratch> --setup <setup>` is the proof of the download: real processes against a feed on the loopback, the cases side by side, and the setup itself asked, told, stopped, cut off, without room and without `curl` (the last two in a user namespace, and named when that is not allowed). `--old <package>` adds the refusal of a release older than the setup.

`pair.py <work>` is the update's proof, the one Windows has: with `TARGET=linux-x64` it packs a predecessor from the same runtime, installs it, and serves the newer package from a loopback feed. A bad signature, a bad pack and a cut download are each refused; the update is offered, taken through the launcher, rolled back, and refused as a replay; then repair, removal and a second install, with a career file kept throughout.

## While a mission loads

A desktop asks each window's program whether it is alive (Wayland's ping, X11's `_NET_WM_PING`) and offers to close one that has not answered in about five seconds (GNOME: `org.gnome.mutter check-alive-timeout`). A mission is assembled and the graphics device filled on the window's own thread, which used to read nothing from the desktop for the whole load: 10 to 14 seconds for a career's mission, an Instant Action launch or a net game's join on a GTX 1050 Ti, and over 30 the first time a scene's world was built, long enough for GNOME to offer to force the game closed. The window's thread now turns its event loop between the pieces of the load, at most a tenth of a second apart where the load is cut, so it answers the desktop itself, as it does on every other screen ([decision 0315](../../docs/decisions/0315-a-linux-load-turns-the-window-loop.md)). On the same machine the slowest answer during a warm load is now under one second, and during a cold one (every cache empty, the driver's shader cache too) under two and a half seconds: one pipeline compiled by the driver for the first time cannot be cut. Nothing in winit or in how the connection is read changed. Each load writes a `loading:` line to the console and a `report:` line to the game's log (`~/.local/share/Mercs/logs`): how often the loop turned, the longest stay away from it by stage, and where in the code it began and ended. A flight's first frame, cold, can still hold the window for a few seconds (4.3 s for a net game's first frame here) while it makes the pipelines it draws with, and a flight named on the command line (a scene or a replay) fills its device inside the loop's first callback, as before. To meet the cold path again, start the launcher with `XDG_CACHE_HOME` naming an empty folder.

## Not qualified

- ARM, and any 32-bit system.
- VR. The OpenXR path compiles and has not been run on Linux.
- Flatpak, AppImage and distribution packages. The launcher's own updater replaces its installation in place, which a read-only image does not allow.
