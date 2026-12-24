# Release rehearsal and signing handoff

## The release's numbers

`release.json` holds the version, the sequence, the network protocol and the ruleset. The release
tools, the packaging scripts and the rehearsal read it. `settings.py` writes the files that cannot:
the crates, their lock files, the Android app's own check and two workflow lines.

~~~sh
python tools/release/settings.py set 1.0.2   # the next version, at the next sequence
python tools/release/settings.py sync        # after the game's protocol or ruleset changes
python tools/release/settings.py check
~~~

`gate.py` and the release tool tests refuse a tree where any of them disagree. The version examples
in these documents are written by hand.

## Hosted rehearsal

After approval, select **Release rehearsal** on the reviewed default branch with version
`v1.0.1`. Confirm the checked-out SHA against the approved revision before using results.
Keep `ENABLE_RELEASE_PROMOTION` unset or false. The workflow has no tag trigger, production
credentials or publishing job. It uses pinned actions, local update trust and disposable keys.
[Manual dispatch](https://docs.github.com/en/actions/how-tos/manage-workflow-runs/manually-run-a-workflow)
requires the workflow on the default branch. Follow the
[Actions security guidance](https://docs.github.com/en/actions/reference/security/secure-use)
when changing pins or permissions.

Inspect each rehearsal JSON and checksum file alongside its job result. Retain the runner
image, Rust and native tool versions and the exact workflow SHA. A local-channel manifest,
temporary public key or review installer is unsuitable for distribution. Never re-sign these
artifacts. The synthetic Windows predecessor uses the same compiled revision. Test a real
upgrade and save independently.

## Local Windows update identity

Keep the update signer separate from the Windows publisher certificate, Android app certificate,
catalogue keys and evidence keys. Never put a private key in Git, a working tree, a runtime,
a build environment variable or a hosted job. Work from a trusted and independently checked
copy of these tools on the signing host.

For Windows CurrentUser protection, prepare a private directory accessible only to your
signing account on a local volume outside source and build directories. Supply a new
absolute path ending in .dpapi. Use a unique basename. Creation refuses to replace an
existing pair. The public companion file ends in .pub and is the only build input.

~~~powershell
python -I tools/release/protected_key.py create $newKeyPath
if ($LASTEXITCODE) { throw 'Creation failed' }
python -I tools/release/protected_key.py verify $newKeyPath
if ($LASTEXITCODE) { throw 'Public key check failed' }
~~~

The protected file is bound to a Windows profile. Before relying on it, use the interactive
backup action with a separate encrypted offline destination and save the passphrase separately.
Confirm the recovery copy on a trusted host. Keep public key IDs in an independent trust register.
Do not rely on copying the .dpapi file to a different machine. All software running as the
signing account may be able to use its keys.

~~~powershell
python -I tools/release/protected_key.py backup $keyPath --destination $encryptedPem
if ($LASTEXITCODE) { throw 'Backup failed' }
~~~

The trusted packer accepts an absolute .dpapi path with --key and checks the matching
public file before use. The original raw seed interface remains available for isolated test
jobs and separate approved signers. A key ID check does not exercise live release discovery.
Use only a separate disposable pair in an offline rehearsal.

## Separate trusted build

1. Freeze one clean commit. Build from scratch on trusted machines using the locked
   dependencies and matching toolchain. Record SHA, version, protected previous sequence,
   next sequence, platform, compiler, asset digest, rights decision, signature details,
   checksums and test results per target. Serialize sequence allocation per update channel.
   Keep the first ten SHA characters in `MERCS_BUILD_ID`. Build client, launcher, server,
   bot, helper, updater and SDK together. Set `OPENMERCS_PACKAGED=1` on desktop.
2. For v1.0.1 compile with `OPENMERCS_CHANNEL=stable`,
   `OPENMERCS_REPOSITORY=Alopexus/OpenMercs` and only independently approved public
   verification keys in `OPENMERCS_UPDATE_KEYS`. Check the actual desktop updater with
   `python tools/release/check_updater.py UPDATER --revision SHA --version 1.0.1 --channel stable --key-id IDS`.
   Supply the full comma-separated set of approved IDs from the trust register.
   Repeat with a wrong ID, channel and changed SHA prefix and require failure.
3. On each desktop run `python tools/release/asset_bundle.py acquire STORE NEW_DIRECTORY`
   and `python tools/release/prepare.py TARGET RUNTIME SHA --desktop-assets NEW_DIRECTORY`.
   Review the content lock, approved room runtime, notices and all redistributed assets.
   Keep game media and player-derived caches out. Use no fixture switches.

| Target | Required production handoff |
| --- | --- |
| Windows x64 | Build Setup with `setup-build.ps1 -Distribution -TestPolicy -Verifier RUNTIME/mercs-update.exe -Out NEW_EXE`. Follow [Windows trust](WINDOWS_TRUST.md). Sign and timestamp the runtime before packing, build Setup from the signed verifier, then sign Setup. Check bootstrap and installed bytes, standard account shortcuts, upgrade, repair, removal and save recovery. |
| macOS arm64 | A separate issuer build is required. Keep `mac.sh` review-only. Approve a permanent bundle ID and increasing build number, entitlements and Developer ID identity. Sign nested binaries first, then the hardened app and disk image. Notarize, staple, verify and run a fresh Apple Silicon install. Ensure the packed executables match the signed bundle. |
| Android arm64 | A separate permanent app is required. Replace review identity consistently in manifest, Java, generated config and JNI. Require stable verification, increasing version code equal to sequence and the approved permanent signing certificate. Verify arm64 alignment, APK signature and fresh install, upgrade and save retention. Production packing and gating reject missing `android-assets.json`. Review ASTC, worlds, rooms, attribution and delivery before adding the lock. |

The Android lock records `files` and `sha256` of the sorted compact JSON mapping from
payload path to SHA-256, excluding the APK and version file. Review and pin it independently.
APK identity and signer remain mandatory external checks.

For Android, acquire the [locked mobile runtime](ANDROID_ASSETS.md) separately.
The trusted packaging and final verification hosts need absolute ANDROID_HOME and JAVA_HOME
paths, Android build tools 36.0.0, OPENMERCS_ANDROID_ID and OPENMERCS_ANDROID_CERT_SHA256
from the independent release record. Supply the certificate digest as 64 lowercase hex digits.
The APK must match this identity, the version and sequence, and pass apksigner verification.
The review package IDs cannot enter a production manifest even with a valid asset lock.

## Seal and verify

Use isolated signing infrastructure for update manifests only after native signing.
Generate each desktop SDK from the corresponding final CLI. Verify extraction, platform
installs and rollback using the exact signed bytes. Include corresponding source,
instructions, licences and checksums. Keep a flat immutable draft and hash every file.
The evidence owner signs the reviewed receipt independently of update signing.
Its body includes revision, tag, integer sequence, every gate and exact asset digest map.
Keep logs and the receipt private.

Run `python tools/release/gate.py v1.0.1 DRAFT` on a clean trusted checkout with
`PREVIOUS_RELEASE_SEQUENCE` from the protected stream ledger (zero only for an empty
stream), `EVIDENCE_PUBLIC_KEY`, `OPENMERCS_UPDATE_KEYS` and `PRIVATE_RUN_RECEIPT` supplied
privately. Without DRAFT this checks only source identifiers. Fail on any changed bytes,
open gate or stale sequence. Require independent owner approval for any transfer or release.
Recheck the sealed draft immediately before publication. Preserve the last healthy install,
original saves and prior signed release. If verification fails, stop distribution and restore
the tested healthy slot. A corrective distribution must advance the sequence.

## Local candidate builds

Run the existing Mac script on Apple Silicon with a fresh disposable full-content runtime,
a new output folder, 1.0.1, the full revision and --local-candidate. This checks the locked
rooms and terrain, uses com.openmercs.game, and copies the final ad-hoc signed executable
bytes back into this staging folder for packing. Use only a staging copy for that operation.
The resulting DMG is for local verification. It has no Developer ID signature or notarisation.

For Android, build the locked native library first with the API-level NDK stubs ahead of
generic system libraries. Set OPENMERCS_CHANNEL to stable and OPENMERCS_ANDROID_ID to
com.openmercs.game. Provide only the approved public update verifier at build time.
Run tools/android/distribution-apk.ps1 with -OutputDir set to a new path. Verify aligned.apk
independently and record its SHA-256. On the isolated signing host, supply the reviewed
digest as OPENMERCS_ANDROID_UNSIGNED_SHA256, and use tools/android/sign-distribution.ps1
with -InputDir and a fresh -OutputDir. Set OPENMERCS_ANDROID_VERSION and
OPENMERCS_ANDROID_VERSION_CODE to the reviewed version and sequence. The script refuses an APK
that names others. Supply the protected keystore and alias via
OPENMERCS_ANDROID_KEYSTORE and OPENMERCS_ANDROID_ALIAS. Provision the store and key
passwords to the signer process only, using OPENMERCS_ANDROID_STORE_PASSWORD and
OPENMERCS_ANDROID_KEY_PASSWORD. Do not place these values in command lines, logs or source.
Verify the output with the independent signer certificate, then pack the complete Android
content plus OpenMercs.apk at version 1.0.1 and sequence 1000004. Previous review apps
have independent storage and cannot update in place to this app.

A candidate signature alone does not qualify an artifact for promotion. The manual
[publishing workflow](PROMOTION.md) requires a separate existing sealed draft, independent
approval and all release checks. Keep it disabled while any condition remains open.
