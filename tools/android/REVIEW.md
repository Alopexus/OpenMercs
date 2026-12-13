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
& "$kit/review-apk.ps1" -OutputDir "$PWD/out-rc1" -VersionName 1.0.0-rc.1 -VersionCode 1000001
```

For the predecessor use its exact revision and clean target, 1.0.0-rc.0, 1000000 and a fresh
output path. Keep the same package signing certificate and trusted public keys. Only
`OpenMercs.apk` from the output goes into the reviewed runtime. Inspect the script's final
SHA-256, v2/v3 signatures, launch activity, API 26–36 and arm64 checks. It checks 16 KiB ELF
LOAD alignment, ZIP alignment and native exports. Its explicit `-PackagingSmokeOnly` switch
permits an older native library solely to diagnose packaging. Never use that switch in CI.

## Local signed update and data

Use the integration tree's `tools/release/pack.py` with a fresh reviewed runtime containing
`OpenMercs.apk` and, optionally, approved data directories at its root. Include the required
notices. Never include originals, player tracks, saves, keys or unreviewed files. For example,
with the raw Ed25519 test signing key matching a pinned public key available to the operator only:

```powershell
python tools/release/pack.py --runtime runtime --out signed --revision $env:REVISION --version 1.0.0-rc.1 --sequence 1000001 --fixture-only --rules 140 --protocol 28 --target android-arm64 --channel local --key $env:FIXTURE_KEY
if ($LASTEXITCODE) {throw 'pack'}
```

Copy the signed folder to test storage without changing names. Choose it in Updates. The same
version and build imports a data pack. A newer signed version and code offers an APK install.
The app checks the signature, target, compatibility, part lengths and hashes, combined content,
file hashes, package name, signing certificate and versions. Part cache resumes after reselecting
the folder. Budget space for both cached parts and extracted files plus Android staging and
previous data. The verifier uses Android Ed25519 or the existing native verifier on older devices.
Local rehearsal has no remote feed. The review script also accepts 1.0.0 with code 1000002, using the same isolated application ID.

## Repeatable checks

From repo root with JDK 17+ and a fresh scratch output directory:

```powershell
$src='crates/mercs-client-android/java'
javac -encoding UTF-8 -d $env:CHECK_OUTPUT "$src/Media.java" "$src/Trust.java" tools/android/ReviewTests.java
if ($LASTEXITCODE) {throw 'host compile'}
java -cp $env:CHECK_OUTPUT com.openmercs.review.gl1.ReviewTests
if ($LASTEXITCODE) {throw 'host checks'}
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
4. Restore previous data from Updates if needed. A failed APK needs a corrective newer build
   with the same signing identity. Do not uninstall to roll back or overwrite saves. The review
   retains old copies, so check free space. Uninstalling deletes this app's private files.

The launcher has quality and music overrides, controller discovery and local diagnostics.
Detailed bindings, career choices, game rules and ADDONS editing remain game-side. There is
no removable destination, background service, full report export, automatic cleanup of old
validated copies, or automatic save migration/health-based rollback. SAF can read removable
sources. Imports write only inside the review app. A signed APK alone contains no Remade data.
This path has no store distribution or production credentials.
