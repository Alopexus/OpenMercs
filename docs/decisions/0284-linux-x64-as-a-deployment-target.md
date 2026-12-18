# 0284 · Linux x64 as a deployment target

18 December 2026

## Decision

Linux on x86_64 becomes a deployment target beside windows-x64, macos-arm64 and android-arm64. Its name in manifests and asset names is `linux-x64`. Until now Linux had build and test coverage only ([0279](0279-local-release-contract.md)).

The programs are built against glibc 2.35, the C library of Ubuntu 22.04, and run on that and everything newer: Debian 12, Fedora, Arch, SteamOS 3. Beyond the C library they link ALSA and udev alone. Windows, Vulkan and the keyboard map are loaded when a program starts. `tools/release/linux.sh` refuses a build that asks for more than this, so a build made on a newer system cannot ship by accident.

The package is the one Windows uses: the signed manifest and packs, installed and updated by `mercs-update`, with the launcher in front. A small setup script takes the place of the Windows setup program. It installs for one user under `~/.local/share/OpenMercs`, writes a menu entry and an icon, and needs no root. `tools/release/LINUX.md` has the layout and the build.

Every window carries the application id `openmercs`, the menu entry's name, so a Wayland dock shows the game's icon.

The release gate treats Linux as it treats the other desktops: its manifest, packs, setup, standalone verifier and SDK must be among a release's assets, and the signed test receipt needs a `linux` line.

## Why not an image or a distribution package

The updater stages a new version beside the running one and switches a pointer, keeping the previous version for rollback. An AppImage is a read-only image and a Flatpak is replaced by its own tool, so either would mean a second update path and no rollback. An AppImage also needs a FUSE library that current Ubuntu does not install. A Flatpak's sandbox hides the player's game folder from the folder dialog the launcher uses. `.deb` and `.rpm` serve one family each and want root.

A Flatpak remains the natural later step for the Steam Deck's store. It would carry the same programs with the updater switched off.

## What was checked

On an Ubuntu 22.04 build host, at the commits of this decision:

- The six programs build, and the whole workspace's tests pass, the server's included.
- The programs ask for glibc 2.35 at most and link only the libraries named above.
- The launcher opens and draws on Wayland and on X11. On X11 no window opens when `libxkbcommon-x11` is absent: the setup names that library when it is missing, and the launcher and the client say so when they start, in a message box when there is no terminal.
- The client reaches its title with no Vulkan driver and no sound device, drawing in software and saying that there is no output device.
- The client's mission self-test runs through Vulkan on Mesa's software driver. Its 182 simulation steps give the same fingerprint as the Windows build's, so the two systems step a mission alike.
- The setup's rehearsal passes: install into a folder with a space in its name, the launcher answering through the bootstrap, a second install refused, a damaged file repaired, removal, and installation again over what removal left.

## Not yet checked

All of the above ran under a Windows host's Linux subsystem. None of it is a Linux desktop with a graphics card. Before a release names Linux as supported, someone flies it on real hardware: a mission with sound, mouse look on X11 and on Wayland, fullscreen and a return from it, a gamepad and a stick, a match joined and a match hosted, an update taken through the launcher and rolled back, and a removal that leaves the careers.

The OpenXR path compiles for Linux and has not been run. ARM is not built.

## Known gaps

- Log file names carry UTC on Linux, where Windows uses local time.
- The original never installed itself on Linux. The search for it looks beside the program and in the C: drive of Wine's prefixes: `WINEPREFIX`, `~/.wine`, and the ones Lutris and Bottles keep. A copy anywhere else is named by the player.
- The rehearsal workflow's Linux job is written and has not run on a hosted runner.
