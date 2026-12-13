# Windows release trust

Use this checklist with the existing `native_signatures` and Windows release checks. The public game update keys verify the release manifest, file hashes and rollback policy. Windows also checks executable publisher identity and file reputation. Neither mechanism guarantees an antivirus verdict.

## Before packaging

1. Produce a clean Windows runtime from the reviewed commit. Keep test fixtures, private credentials, development tools and debug symbols out of the runtime.
2. Use the approved publisher identity to Authenticode-sign and timestamp the setup executable, bootstrap, launcher, updater, game, server, bot and helper programs. Use SHA-256 for the file and timestamp digests. Keep signing credentials on the controlled signing service. [Microsoft SignTool guide](https://learn.microsoft.com/en-us/windows/win32/seccrypto/using-signtool-to-sign-a-file)
3. Pack and sign the update manifest **after** Authenticode signing. Changing a binary afterward invalidates its recorded digest. Keep the reviewed signer certificate SHA-256 independently of the candidate. Check the unpacked runtime and the two installer executables delivered beside the package.

## Private verification

Run on a clean, fully patched Windows test machine with current Defender intelligence, normal protections and an approved sample-submission policy. Use disposable copies for the scan because Defender may quarantine an item. Run from the repository root with the prepared paths and expected certificate fingerprint.

```powershell
.\tools\release\Test-WindowsRelease.ps1 -Runtime $runtime -Package $package -SignerSha256 $approvedCertificateSha256 -Scan -Verbose
```

Without `-Scan`, the script checks signatures, timestamps, signer identity and file stability only. Without a signer fingerprint, it lists signature evidence and fails closed. It does not run the candidate or change policy. The scan option invokes [Defender custom scans](https://learn.microsoft.com/en-us/powershell/module/defender/start-mpscan) only after every signature passes. Review Protection History and the Defender operational log, including any skipped files or scanning errors. A clean local scan cannot predict every cloud verdict or [SmartScreen reputation prompt](https://learn.microsoft.com/en-us/windows/apps/package-and-deploy/smartscreen-reputation).

Repeat the test on the final downloads and an unpacked installation. Verify launch, update notification, download, decline, explicit install, restart, rollback and repair. Include a standard non-administrator account. Retain artifact hashes, signer, timestamp, Windows version, Defender engine and intelligence versions, test results and any warning text with personal data removed.

## If Windows blocks a file

Pause distribution. Record the affected artifact, its original build provenance, hash when safely available, threat name, status, action and time. Keep the file isolated. Do not run, restore, exclude or repackage a suspect file to get past protection. A locally generated fixture and the deliverable setup may have different bytes and verdicts.

Reconcile the detection with the build inputs and investigate on an isolated test machine. If the reviewed artifact appears to be incorrectly classified, obtain authorization before sharing it through [Microsoft Security Intelligence](https://www.microsoft.com/en-us/wdsi/filesubmission) as a software developer. Never submit proprietary game data, a test profile or credentials. Retest the exact reviewed bytes after resolution. Keep release approval separate.
