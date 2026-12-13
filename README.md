# OpenMercs

OpenMercs is an independent engine for playing *MechWarrior 2: Mercenaries* on modern systems. It reads missions and campaign data from your own **Titanium Edition** installation. You can play a career, set up an Instant Action mission or host a match with players on the same build.

## Before you play

Keep your original installation and back up your careers, controls and local add-ons before trying a new build. Run the launcher and select the folder containing `MW2.PRJ`. Keep the rest of the installation together so the engine can find the companion files and movies. Original CD music is optional.

Start with **Play**. Click or press Escape to skip the opening. You can choose Classic or Enhanced presentation in the game. For multiplayer, use matching versions and gameplay packages. See the [launcher guide](crates/mercs-launcher/README.md), [player’s manual draft](docs/PLAYER_MANUAL_DRAFT.md) and [local add-on guide](docs/addons/README.md).

## Build from source

Use Rust 1.95.0, a native C/C++ toolchain and CMake. On Windows install MSVC Build Tools and the Windows SDK. If your CMake installation differs from the workspace setting, set `CMAKE_x86_64_pc_windows_msvc` to the full path of `cmake.exe`. On macOS install the Xcode command line tools. On Debian or Ubuntu install `build-essential cmake libasound2-dev libudev-dev pkg-config`.

From the repository root, fetch the locked dependencies once, then build and run the ordinary tests offline.

```sh
cargo fetch --locked
cargo build --locked --offline --release -p mercs-launcher -p mercs-client -p mercs-server -p mercs-update -p mercs-addons
cargo test --locked --offline --workspace --exclude mercs-server
cargo test --locked --offline -p mercs-server -- --test-threads=1
```

Run `mercs-launcher` from `target/release`. Keep the source tree available for a development build. A complete desktop package also needs the [reviewed room and world inputs](tools/release/WORLD.md). The source build alone does not recreate those packages. Tests that need original media are separate from ordinary tests.

## Contributing

Read the [research protocol](docs/research-protocol.md) before submitting observations or patches. Use synthetic test data. Keep your game files, saves, crash reports and local paths out of submissions. Review any diagnostic archive before sharing it.

## Credits and licence

Created and directed by Rhys Jones (Alopex). Sound library by Kh0rnz. Soundtrack produced by Alopex based on original compositions by Jeehun Hwang.

OpenMercs engine source is licensed under [GPL-3.0-only](COPYING). Game media, music and third-party works have separate terms. See the [distribution notices](tools/release/NOTICE.txt) and the licences in [third_party](third_party).

Based on *MechWarrior 2: Mercenaries* © Activision / FASA. This independent project is unaffiliated with its rights holders.
