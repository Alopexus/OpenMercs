# Android arm64 local rehearsal

The review packaging path uses a separate application ID `com.openmercs.review.gl1`, keystore,
private files and version sequence. The legacy debug APK and its adb scripts are independent.
Use only an isolated test profile and test signing material. Never install a smoke APK.

## Windows build

Use a fresh export of one verified SHA. Set JAVA_HOME (JDK 17), ANDROID_HOME (SDK 36,
build-tools 36.0.0), ANDROID_NDK_HOME (28.2.13676358), CARGO_HOME and CARGO_TARGET_DIR
(an isolated absolute path), and put their tools on PATH. Python 3, Git, cargo-ndk, the arm64
Rust Android target and the locked registry cache are prerequisites. The release operator
supplies REVISION (full lowercase SHA), OPENMERCS_UPDATE_KEYS (comma-separated raw Ed25519
public keys as lowercase hex), MERCS_REVIEW_KEYSTORE (absolute PKCS12 file with one key) and
MERCS_REVIEW_PASSWORD (same password for the store and key) via protected job environment.
Keep all private keys outside source, runtime folders, logs and uploaded artifacts.

Run from the export root in PowerShell. Stage the vendored winit copy once in a clean checkout.

```powershell
$ErrorActionPreference='Stop'
if ($env:REVISION -cnotmatch '^[a-f0-9]{40}$') {throw 'revision'}
$env:MERCS_BUILD_ID=$env:REVISION.Substring(0,10)
$env:CARGO_INCREMENTAL='0'
$env:CARGO_BUILD_JOBS='2'
$env:MERCS_JOYSTICKS='off'
$env:MERCS_PAD='off'
$env:MERCS_TEXTURE_CACHE_PRUNE='off'
$env:MERCS_COOP_STUN='off'
$env:MERCS_MASTER_URL='http://127.0.0.1:18791'
$env:OPENMERCS_CHANNEL='local'
$kit="$PWD/tools/android"
New-Item -ItemType Directory crates/mercs-client-android/vendor | Out-Null
Copy-Item -Recurse -LiteralPath third_party/winit-0.30.13 -Destination crates/mercs-client-android/vendor/winit
git apply --directory=crates/mercs-client-android/vendor/winit --whitespace=nowarn "$kit/winit-android-pad.patch"
if ($LASTEXITCODE) {throw 'patch'}
Push-Location crates/mercs-client-android
cargo ndk -t arm64-v8a -P 26 --link-libcxx-shared build --release --locked --offline -j 2
if ($LASTEXITCODE) {throw 'native'}
Pop-Location
& "$kit/review-apk.ps1" -OutputDir "$PWD/out-1.0.1" -VersionName 1.0.1 -VersionCode 1000004
```

For the predecessor use its exact revision and clean target, 1.0.0, 1000002 and a fresh
output path. Keep the same package signing certificate and trusted public keys. Only
`OpenMercs.apk` from the output goes into the reviewed runtime. Inspect the script's final
SHA-256, v2/v3 signatures, launch activity, API 26–36 and arm64 checks. It checks 16 KiB ELF
LOAD alignment, ZIP alignment and native exports. Its explicit `-PackagingSmokeOnly` switch
permits an older native library solely to diagnose packaging. Never use that switch in CI.

## Native linkage

Both APK builders require unstripped arm64 input. Before signing, even for a packaging
smoke test, they compare the embedded libmain.so against the build input and inspect both
ELF symbol tables. The app must import libc.so and must never embed static bionic.
A direct NDK linker must search the API-specific stub directory (26) before the generic
arm64 library directory. Changing linker flags requires rebuilding the Android target.

Recheck a signed APK offline with the matching NDK. This check is independent of signature,
alignment, JNI and physical-device launch tests.

~~~powershell
python -I tools/android/check_libc.py $apk --readelf "$env:ANDROID_NDK_HOME/toolchains/llvm/prebuilt/windows-x86_64/bin/llvm-readelf.exe"
if ($LASTEXITCODE) {throw 'Android libc linkage'}
~~~

## Side-by-side Remade review

Use the optional -RemadeReview switch with a disposable review certificate for
a separate install named OpenMercs Remade Review (com.openmercs.review.remade).
The default review ID remains com.openmercs.review.gl1. Both builds keep the
same Java classes and JNI entry points. A separate install has its own storage.
Import your Titanium files again in the new app. Keep the old app and its data.

## Local signed update and data

Use the integration tree's `tools/release/pack.py` with a fresh reviewed runtime containing
`OpenMercs.apk`. A local APK-only fixture exercises the installer without game data.
For remade gameplay, include the complete reviewed Android runtime, including notices,
all 39 world roots, 281 ASTC world maps and their tracing catalogue, and four SC15 rooms
with their 129 static ASTC sidecars and source-format room maps. Partial data is rejected.
Never include originals, player tracks, saves, keys or unreviewed files. For example,
with the raw Ed25519 test signing key matching a pinned public key available to the operator only:

```powershell
python tools/release/pack.py --runtime runtime --out signed --revision $env:REVISION --version 1.0.1 --sequence 1000004 --fixture-only --rules 146 --protocol 31 --target android-arm64 --channel local --key $env:FIXTURE_KEY
if ($LASTEXITCODE) {throw 'pack'}
```

Copy the signed folder to test storage without changing names. Choose it in Updates. The same
version and build imports a data pack. A newer signed version and code offers an APK install.
The app checks the signature, target, compatibility, part lengths and hashes, combined content,
file hashes, package name, signing certificate and versions. Part cache resumes after reselecting
the folder. Budget space for both cached parts and extracted files plus Android staging and
previous data. The verifier uses Android Ed25519 or the existing native verifier on older devices.
Local rehearsal has no remote feed. The review script also accepts the earlier 1.0.0-rc.0, 1.0.0-rc.1 and 1.0.0 with codes 1000000, 1000001 and 1000002, using the same isolated application ID. From 1.0.1 a version has one number in every channel: 1.0.1 is 1000004.

After importing the original game, open Updates and choose the folder containing
`android-arm64.json`, `android-arm64.sig` and every numbered `.pack` file. The app selects
only a completed private import for this version, version code and build. Earlier unmarked
copies and other builds' data are retained. Reimport matching signed data after upgrading.
Launcher-managed games ignore developer `env.txt` and manual `files/bundled` copies.
On dual-format Android devices the game requests ASTC first. Rooms keep source-format room maps
for devices without ASTC or ASTC HDR. The 156 excluded maps use the player's own data.

## Repeatable checks

From repo root with JDK 17+ and a fresh scratch output directory:

```powershell
$src='crates/mercs-client-android/java'
javac -encoding UTF-8 -d $env:CHECK_OUTPUT "$src/Media.java" "$src/Trust.java" "$src/RuntimeData.java" tools/android/ReviewTests.java tools/android/RuntimeDataTests.java
if ($LASTEXITCODE) {throw 'host compile'}
java -cp $env:CHECK_OUTPUT com.openmercs.review.gl1.ReviewTests
if ($LASTEXITCODE) {throw 'host checks'}
java -cp $env:CHECK_OUTPUT com.openmercs.review.gl1.RuntimeDataTests
if ($LASTEXITCODE) {throw 'runtime checks'}
# Optional extra check on a complete Android runtime before packaging
java -cp $env:CHECK_OUTPUT com.openmercs.review.gl1.RuntimeDataTests runtime
if ($LASTEXITCODE) {throw 'runtime layout'}
# Optional extra check with one corresponding public key
java -cp $env:CHECK_OUTPUT com.openmercs.review.gl1.ReviewTests signed $env:ONE_PUBLIC_KEY
if ($LASTEXITCODE) {throw 'signed fixture'}
```

Physical review still required on an authorised clean test device:

1. Install the predecessor. Rotate and navigate with touch and pad. Import a read-only
   Mercenaries folder and then its ZIP, including non-ASCII parent names. Check all six rows.
   Repeat with missing or damaged files, interrupted import, storage pressure and cancellation.
   A completed copy resumes at validation. Interrupted source transfers restart on reselection.
   Verify old choices survive rejected copies. Use separate numbered audio files for Soundtrack.
2. Import approved Remade data through Updates. Play in landscape, change the career soundtrack,
   save a test career, background, return, quit, relaunch. Check native process death separately.
   The game runs in a private secondary process because its normal quit exits the process.
3. Try a damaged part, wrong key, replay, wrong certificate, denial of unknown-source access
   and cancellation at Android's confirmation. Check that the old version and career remain.
   Accept the real update and reload the same career. Verify controller, keyboard, touch,
   Vulkan/ASTC fallback, memory, thermals and local multiplayer separately.
4. Restore previous data from Updates if compatible with the installed build. A failed APK needs a corrective newer build
   with the same signing identity. Do not uninstall to roll back or overwrite saves. The review
   retains old copies, so check free space. Uninstalling deletes this app's private files.

The launcher has quality and music overrides, controller discovery and local diagnostics.
Detailed bindings, career choices, game rules and ADDONS editing remain game-side. There is
no removable destination, background service, full report export, automatic cleanup of old
validated copies, or automatic save migration/health-based rollback. SAF can read removable
sources. Imports write only inside the review app. A signed APK alone contains no Remade data.
This path has no store distribution or production credentials.
