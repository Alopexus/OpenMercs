# OpenMercs on Android: building and running

The plan is design plan. Builds run on the Android build PC, the owner's other PC (`ssh <android-build-pc>`, a cmd
shell), where the toolchain lives under `D:\android`. The phone is plugged into the main PC, which has adb.

## Files

| File | What |
|---|---|
| `build-host/env.ps1` | The toolchain's environment for one PowerShell (dot-source it). Nothing machine-wide |
| `build-host/setup-toolchain.ps1` | Installs the JDK, the SDK packages through the Android CLI, the NDK, Rust's target and cargo-ndk. Safe to run again |
| `build-host/census.ps1` | `cargo ndk check` crate by crate; logs in `D:\android\logs\census` |
| `build-apk.ps1` | cargo-ndk, then `aapt2 link`, the libraries added uncompressed, zipalign, apksigner (debug key) |
| `add_lib.py` | Adds `.so` files to an APK, stored |
| `run-on-phone.sh` | Installs an APK, pushes a test file, launches it, saves logcat and a screenshot |
| `push-game-data.sh` | Copies the install tree (the folder with `MW2.PRJ`) into the client's internal storage |
| `push-bundled.sh` | Copies the project's own run-time folders (the remade Mechs, the shell's rooms, the shell music, the soundtrack, the sounds, the remade world packages; about 2.4 GB) into the client's `files/bundled` (phase C) |
| `lifecycle-test.sh` | The title launched, then home and back, screen off and on, a screenshot after each |
| `flight-lifecycle-test.sh` | A mission launched, home and back mid-flight, the client's log captured live |
| `keys-test.sh` | Key events (`input keyevent`) on the title, a screenshot after each, levers after `--` |
| `winit-android-pad.patch` | winit 0.30.13's Android backend: a pad's motion as `DeviceEvent::Motion` per axis (see below) |
| `probe/` | The proof app: winit, wgpu, a frame, the client's `shell_post.wgsl` on the device |
| `../perf/census-phone/census_phone.py` | The phone's frame census: self-test and window cases, each against its control, the phone's temperatures, current and clocks beside each run (`docs/perf/PHONE_FRAME_CENSUS.md`) |

**Measuring on the phone**: every pad off during a run (a never-focused self-test window and a pad's
motion events raise "isn't responding"), and the screen kept awake between runs
(`<lane-scratch>\android\keep-awake.sh <hours>`, a Shift key only while the client is not running).
Measure frame rates in the window case: MediaTek's frame governor sets the clocks from presented frames.
**Read the phone's battery before every block** (`<lane-scratch>\mali-perf\battery.sh`): this PC's
port charges it at 500 mA, a flight draws about 1.4 A, and under about 20 % it throttles and its runs are
worthless. A heavy fight that presents frames is staged by `MERCS_STAGE_FIGHT=8,3` on a `city-win`
variant (`mali-perf\humps3.py --fight 9-27`).
**Read a window block by the flight's quiet and fight seconds, not its minute's mean**
(`<lane-scratch>\mali-perf\humps2.py <block>`; `docs/perf/MALI_REMADE_WORLD.md`, *The Mali session's
findings*, has the fight taken apart, Android's cockpit and plume defaults and their levers, and *How to
measure* the session's scripts).

**What a frame's GPU time is made of** (session 4). Mali times whole render passes only, so the parts of
the world's pass are found three ways, all in `tools/perf/census-phone/`:

| Tool | What it gives |
|---|---|
| `humps.py <block>` | A window block's variants read in the replayed flight's smoke seconds and its quiet seconds (the flight is the same every run, so a second is the same view in each); the minute's mean hides the smoke |
| `by_second.py <frames.csv>` | One run's GPU busy, second by second |
| `counters-run.sh <tag> <runner args>` | **Mali's hardware counters** beside a block: Android's `gpu_counter_producer` copied to `/data/local/tmp` (only there may it load `/vendor/lib64/mt6993/libgpudataproducer.so`), a Perfetto trace of the 27 counters in `gpu-counters.pbtxt` at 4 ms, pulled into the block's folder. No root, no AGI |
| `counters_read.py <run>` | That trace per second and per frame, aligned to the run's frames by the main phase's cycles: geometry (position shader invocations, primitives, binning) against fill (main-phase cycles, fragment threads, shaded quads, the units' utilisation) |
| `gpu_specs.py`, `gpu-counters.txt` | The 419 counters Mali G1 offers here, ids and names, decoded from `perfetto --query-raw` |
| the client's ignored test `shader_dump` | `MERCS_SHADER_DUMP=<folder>`: the shaders as SPIR-V as wgpu's Vulkan backend writes them, for Arm's Mali Offline Compiler: `malioc -c "Mali G1" --fragment --spirv <file>` (Arm Performance Studio, `D:\Programs\Arm Performance Studio 2026.6`) |
| `still_diff.py`, `diff_crops.py` | Two runs' stills compared in RGB; the densest differing places enlarged, side by side |
| `desk-selftest.sh`, `desk-fight.sh` | The desktop's exactness pairs: the bet1scn1 self-test's stills, the staged fight's stills, one run a set of levers (through the lock helper's GPU slot) |

The client's Android library is `crates/mercs-client-android` (outside the workspace; its library root is
`crates/mercs-client/src/main.rs`). Its entry is `crates/mercs-client/src/android.rs`.

## Getting the source to the Android build PC

The clone at `D:\android\src\openmercs` is a build copy, never edited there. From the main PC, after a
commit, send what changed:

```sh
cd <worktrees>/android
git diff --name-only <last-sent-sha> HEAD > <lane-scratch>/android/sync-list.txt
tar -cf - -T <lane-scratch>/android/sync-list.txt | ssh <android-build-pc> "tar -xf - -C D:/android/src/openmercs"
```

or a fresh `git bundle` copied over with scp and fetched there.

## Building the client

```sh
ssh <android-build-pc> "powershell -NoProfile -ExecutionPolicy Bypass -File D:\android\src\openmercs\tools\android\build-apk.ps1 -Crate D:\android\src\openmercs\crates\mercs-client-android -Name client -Jobs 12 -LibCxxShared"
scp <android-build-pc>:D:/android/apk/client/client.apk <lane-scratch>/android/apk/client.apk
```

**winit is patched for the Android build.** Stock winit 0.30.13 turns a pad's motion into a touch and
loses every axis but the left stick's. The Android crate patches crates.io's winit to
`crates/mercs-client-android/vendor/winit` (git-ignored), and `build-apk.ps1` makes that folder: winit
0.30.13 copied from the Android build PC's registry, `winit-android-pad.patch` applied, remade whenever the patch
changes. A cargo command on the Android crate needs that folder in place, so run `build-apk.ps1` first.

`-LibCxxShared` is required: cpal's Oboe is C++. cargo-ndk's `--link-libcxx-shared` does not change cargo's
fingerprint, so the first build with it needs a touched source to relink. Check with
`llvm-readelf -d libmain.so` that `libc++_shared.so` is NEEDED.

## Running on the phone

From Git Bash on the main PC (the serial is pinned; an offline emulator also shows in `adb devices`):

```sh
tools/android/push-game-data.sh "<your Titanium installation>"
tools/android/run-on-phone.sh <lane-scratch>/android/apk/client.apk com.openmercs.client mercs-client <lane-scratch>/android/run-N 30
```

Levers and arguments go in `env.txt`, one `NAME=value` a line, pushed to
`/sdcard/Android/data/com.openmercs.client/files/env.txt`. `MERCS_ARGS` is the command line:

```text
MERCS_ARGS=--selftest bet1scn1
MERCS_SELFTEST_SECONDS=20
MERCS_SELFTEST_DEVICE=real
```

`MERCS_INPUT_LOG=1` prints every key, touch and focus change the shell and the flight receive.

The client's console is in logcat: `adb logcat -s mercs-client`. Capture it live from the launch
(`adb logcat -v time -s mercs-client:I > file`, started as `adb.exe` itself so `kill` stops it): on a busy
phone the buffer rolls over before a later `logcat -d` reads it. Use `MSYS_NO_PATHCONV=1` for adb paths
starting with `/` under Git Bash, and give adb local files as Windows paths (`cygpath -w`).

`push-game-data.sh` exists because `adb push` into `/sdcard/Android/data/<package>/files` makes a folder the
shell user owns, which the app could not read on the owner's LineageOS 23.2. Files pushed straight into the
`files` folder itself (like `env.txt`) are readable.

## The system bars (immersive sticky, 2026-12-04)

The client hides the navigation bar and the status bar (`android::hide_system_bars`): at the start, on a
new window and whenever the window regains its focus. A swipe in from an edge shows them for a moment over
the game; they hide again by themselves. The calls run on the activity's UI thread through
android-activity's `run_on_java_main_thread` (plain JNI, no Java in the APK): API 30+ the window's
`WindowInsetsController`, API 26-29 the decor view's immersive sticky flags. `MERCS_ANDROID_BARS` in
`env.txt`: `hide` (the default), `legacy` (the API 26-29 flags on any level), `off` (the bars as the theme
leaves them). The client's log says `android: system bars hidden on ...` each time.

**What the owner's phone (PMB110, Android 16, gesture navigation) gives the game**: `wm size` 1272x2772,
`wm density` 480 (3.0); landscape rotation 90, the surface **2772x1272 with the bar shown or hidden**
(targetSdk 36 lays every window out edge to edge, `layoutInDisplayCutoutMode=always`; the bar was drawn
over the game's bottom 72 px). The camera cutout: 141 px deep from the left edge, y 597 to 675 (78 px
tall), drawn under (on the right edge when the phone is turned the other way). The gesture bar is
`[0,1200][2772,1272]` in landscape, the status bar `[0,0][2772,141]`.

**Back is the game's** (the back-pause lane, `d9c9df67`, flown on the phone 2026-12-05 with
`client-bp-1.apk`). The manifest opts out of predictive back (`enableOnBackInvokedCallback=false`), so the
gesture reaches the client as the back key, and the client consumes it: the activity never finishes on back.
In a flight back is `Escape`: the mission menu opens, back again resumes, and on a sub-page (OPTIONS) it goes
up to the rows. In the shell back closes the page beside the title (Options, Load Career, Multiplayer); on a
new career's page the first back leaves the name field and the second closes the page; on the title it does
nothing. The career's own pages take the pad's B (`Shell::back`); not flown, as the phone's shell takes no
touch yet and its keys cannot reach a save. With the bars hidden **one** back swipe only shows the bars; a
second **while they show** (about 3 s) is back; a slower second swipe shows them again.

**A destroyed activity ends the process** (`mercs_activity_on_create`, android-activity's entry with
`onDestroy` replaced): android-activity's own `onDestroy` held the Java main thread until `android_main`
returned, which winit never let happen, so a relaunch into the live process hung. Now the client's log says
`android: the activity was destroyed under the client ...` and the process ends; the next launch starts
afresh. Flown: Quit from the mission menu then the icon; Developer options > *Don't keep activities* then
Home and the icon, twice (`settings put global always_finish_activities 1` alone does not reach the activity
manager: use the switch); the app swiped away from recents then the icon. No "isn't responding" in any.
Still open: a second `NativeActivity` started into a live process (an intent that does not match the task's,
e.g. `am start -n` while the icon's launch runs, or `am start -R`) panics winit (`RecreationAttempt`); the
process ends and the system starts it again, a crash report written. Evidence:
`<lane-scratch>\back-pause\runs\`.

## The remade data and the briefings' videos (phase C)

The client reads the project's own folders (`crates/mercs-client/src/bundled.rs`: `remake`,
`shell-environments`, `shell-music`, `soundtrack`, `sounds`, `world-packages`) by its lever, then beside its
executable, then from the build tree. On Android the executable is the system's `app_process64`, so the second
step looks in the app's `files/bundled` instead (`bundled::launch_exe`, named by `android.rs`). Fill it with
the names a packaged desktop build carries (`tools/package-client.ps1`):

```sh
tools/android/push-bundled.sh "$PWD/assets" <flight-builds>/390cfee8-package/world-packages \
    "<imports-share>/remake/world/world-remake/wol-anew/lods-5/packages"
```

The second argument is a package's numbered world roots (or `-`); each later one is added as the next root.
`ONLY="remake sounds"` pushes just those folders. The log says `bundled: <what> from the app's bundled folder`.

**The Smacker helper** (ADR 0026's separate process) is in the APK as `lib/arm64-v8a/libmercs_smacker.so`:
`build-apk.ps1` takes the build script's aarch64 `mercs-smacker` from its `OUT_DIR`. The installer extracts
`lib*.so` files executable into the app's native library folder, the one place an app may run a program
from, and `android.rs` sets `MERCS_SMACKER_HELPER` to it (`ApplicationInfo.nativeLibraryDir` through JNI).
On Android the helper bounds its memory with `RLIMIT_DATA`: Android's allocator reserves more address space
than the desktop's 256 MiB `RLIMIT_AS` allows, and the helper aborted at its first allocation.

**Each run on the window's loop starts resumed** (`RunOnScreen::run_app_on_screen`): winit's Android backend
says `resumed` only when the activity's window arrives, so the shell after the title's, and a flight after
the shell, never attached to the window until `android::ResumeAtStart` gave them their `resumed`.

**The phone's own keyboard** (ADR 0316, 2026-12-21): a finger's tap on a text field of the touch shell opens
a text entry of the game's activity, so the phone's keyboard types it; the game's own keyboard (`osk.rs`) stays
for the pad's A and whenever the entry cannot be had. The Java beside `Game.java`:

| File | What |
|---|---|
| `java/TextEntry.java` | The entry: a `Dialog` docked at the top with the field's label, one `EditText` and the field's last key; its changes and its end wait in an inbox. Dismissed in `Game.onPause` and `onDestroy`, and by itself when the client stops taking the inbox for 3 s |
| `java/TextEntryRules.java` | What needs no device: each kind's input type and IME options, the last key, the inbox, the launcher's setting as an extra |
| `java/Game.java` | `textEntryOpen`, `textEntryTake`, `textEntryClose`: the client calls them by name through JNI (`android.rs`, `SystemEntry`); nothing in the game's process calls the client |

`MERCS_ANDROID_KEYBOARD=own` (the launcher's Controllers page, *Built-in keyboard*, or `env.txt`) keeps the game's
own keyboard. The log says `osk: the phone's keyboard on <FIELD> (<kind>, <last key>)` at each entry and
`osk: the phone's keyboard did not open on <FIELD> (<why>); the game's own keys instead` when it falls back; a
field's text is never logged. The rules' host test, against the SDK's `android.jar`:

```powershell
javac -encoding UTF-8 --release 8 -classpath $env:ANDROID_HOME/platforms/android-36/android.jar -d <out> crates/mercs-client-android/java/TextEntryRules.java tools/android/TextEntryTests.java
java -cp <out> com.openmercs.review.gl1.TextEntryTests
```

**Driving the shell by keys**: a first arrow focuses the first control; `adb shell input text <word>` types
into a field; Tab follows egui's order (the top bar, then the bottom bar, then the page). `input
keycombination` with Shift and Tab moved forward, not back. Touch is not read yet (phase E).

## ASTC on the phone (phase D)

Mali samples no BC7, so on a device that takes ASTC and not BC the client reads ASTC 4x4 instead
(`hardware/compression.rs`, `compression::Blocks`; ADR 0047's *Decision 27*). The desktop is unchanged: it
asks its device for the same features and reads the same BC7 folder. The client encodes no ASTC; the files
are baked on the PC by Arm's `astcenc`, pinned at `D:\Programs\astcenc\5.7.1\bin\astcenc-avx2.exe`
(sha256 `7fd10738...ee46`, the release zip's matching Arm's list), and nothing enters either `Cargo.lock`.

**The world's materials (D1)**: `texture-cache-astc`, the twin of the BC7 folder, read from the app's
`files/bundled` (`bundled::launch_exe`). Baked per scene by `--probe astc-bake`, bc7-bake's plan with the
encoder swapped (`MERCS_ASTC_BAKE_OUT=<folder>`, `MERCS_ASTCENC=<exe>`; `MERCS_ASTC_BAKE_CHECK=<folder>` also
writes each map's first level as source, BC7 and ASTC PNGs with their PSNRs). The 108 scenes under P11's
bake environment, as `<lane-scratch>\android\s8\astc_bake.py` runs them, take about 15 minutes:
281 maps, 963 MB, p11's set to the map. The traced maps (156) are never shipped; on Android they are made at
1024 and go up uncompressed. Push it with:

```sh
ONLY=texture-cache-astc ASTC=<lane-scratch>/android/s8/astc-2048 tools/android/push-bundled.sh - -
```

A flight's log: `renderer: materials: N maps as ASTC ..., N from the shipped cache (.../texture-cache-astc)`
and `found as ASTC blocks by their recipe`.

**The shell rooms (D3)**: each map's `<map>.astcz` beside it (keyed by the SHA-256 of the source file), the
half-float light and emission maps in ASTC's HDR profile. A flipbook's frames and a screen's base stay
uncompressed (written texel by texel as they play). Baked by the ignored test `room_astc_bake`:

```sh
MERCS_ASTCENC=D:/Programs/astcenc/5.7.1/bin/astcenc-avx2.exe MERCS_ROOMS_ASTC_OUT=<lane-scratch>/android/s8/rooms-astc \
  <lane-tools>/with-lock.sh build -- cargo test -p mercs-client --bin mercs-client -- \
  --ignored --exact hardware::shell_world::scene::room_astc::room_astc_bake --nocapture
ONLY=rooms-astc ROOMS_ASTC=<lane-scratch>/android/s8/rooms-astc tools/android/push-bundled.sh - -
```

The four rooms' 132 maps take 156 MB of files (2.75 GB uncompressed with their levels on the device). The
log says `shell rooms: <room>: N of M maps as ASTC from beside them`.

**Measuring a room**: no frame log runs in the shell. `<lane-scratch>\android\s8\room_run.sh` rests the
phone (the CPU under 40 C), founds a company by keys (the founding cinematic, then the starport), settles
and holds it, and `room_sample.sh` reads the app layer's presented frames (`dumpsys SurfaceFlinger
--latency`), the thermal HAL's current temperatures and `dumpsys meminfo`'s graphics memory. Read the
temperatures from the dump's *Current temperatures from HAL* block: one SOC sensor outside it reads a
constant 60.6 C.
