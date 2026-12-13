# Release rehearsal and signing handoff

## Hosted rehearsal

After approval, select **Release rehearsal** on the reviewed default branch with version
`v1.0.0`. Confirm the checked-out SHA against the approved revision before using results.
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

## Separate trusted build

1. Freeze one clean commit. Build from scratch on trusted machines using the locked
   dependencies and matching toolchain. Record SHA, version, protected previous sequence,
   next sequence, platform, compiler, asset digest, rights decision, signature details,
   checksums and test results per target. Serialize sequence allocation per update channel.
   Keep the first ten SHA characters in `MERCS_BUILD_ID`. Build client, launcher, server,
   bot, helper, updater and SDK together. Set `OPENMERCS_PACKAGED=1` on desktop.
2. For v1.0.0 compile with `OPENMERCS_CHANNEL=stable`,
   `OPENMERCS_REPOSITORY=Alopexus/OpenMercs` and only independently approved public
   verification keys in `OPENMERCS_UPDATE_KEYS`. Check the actual desktop updater with
   `python tools/release/check_updater.py UPDATER --revision SHA --version 1.0.0 --channel stable --key-id IDS`.
   Supply the full comma-separated set of approved IDs from the trust register.
   Repeat with a wrong ID, channel and changed SHA prefix and require failure.
3. On each desktop run `python tools/release/asset_bundle.py acquire STORE NEW_DIRECTORY`
   and `python tools/release/prepare.py TARGET RUNTIME SHA --desktop-assets NEW_DIRECTORY`.
   Review the content lock, approved room runtime, notices and all redistributed assets.
   Keep game media and player-derived caches out. Use no fixture switches.

| Target | Required production handoff |
| --- | --- |
| Windows x64 | Build Setup with `setup-build.ps1 -Distribution -TestPolicy -Out NEW_EXE`. Follow [Windows trust](WINDOWS_TRUST.md). Sign and timestamp all executables before packing. Check bootstrap and installed bytes, standard account shortcuts, upgrade, repair, removal and save recovery. |
| macOS arm64 | A separate issuer build is required. Keep `mac.sh` review-only. Approve a permanent bundle ID and increasing build number, entitlements and Developer ID identity. Sign nested binaries first, then the hardened app and disk image. Notarize, staple, verify and run a fresh Apple Silicon install. Ensure the packed executables match the signed bundle. |
| Android arm64 | A separate permanent app is required. Replace review identity consistently in manifest, Java, generated config and JNI. Require stable verification, increasing version code equal to sequence and the approved permanent signing certificate. Verify arm64 alignment, APK signature and fresh install, upgrade and save retention. Production packing and gating reject missing `android-assets.json`. Review ASTC, worlds, rooms, attribution and delivery before adding the lock. |

The Android lock records `files` and `sha256` of the sorted compact JSON mapping from
payload path to SHA-256, excluding the APK and version file. Review and pin it independently.
APK identity and signer remain mandatory external checks.

## Seal and verify

Use isolated signing infrastructure for update manifests only after native signing.
Generate each desktop SDK from the corresponding final CLI. Verify extraction, platform
installs and rollback using the exact signed bytes. Include corresponding source,
instructions, licences and checksums. Keep a flat immutable draft and hash every file.
The evidence owner signs the reviewed receipt independently of update signing.
Its body includes revision, tag, integer sequence, every gate and exact asset digest map.
Keep logs and the receipt private.

Run `python tools/release/gate.py v1.0.0 DRAFT` on a clean trusted checkout with
`PREVIOUS_RELEASE_SEQUENCE` from the protected stream ledger (zero only for an empty
stream), `EVIDENCE_PUBLIC_KEY`, `OPENMERCS_UPDATE_KEYS` and `PRIVATE_RUN_RECEIPT` supplied
privately. Without DRAFT this checks only source identifiers. Fail on any changed bytes,
open gate or stale sequence. Require independent owner approval for any transfer or release.
Recheck the sealed draft immediately before publication. Preserve the last healthy install,
original saves and prior signed release. If verification fails, stop distribution and restore
the tested healthy slot. A corrective distribution must advance the sequence.
