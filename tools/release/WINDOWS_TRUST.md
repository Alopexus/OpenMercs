# Windows release trust

Use this checklist with the existing `native_signatures` and Windows release checks. The public game update keys verify the release manifest, file hashes and rollback policy. Windows also checks executable publisher identity and file reputation. Neither mechanism guarantees an antivirus verdict.

## Before packaging

1. Produce a clean Windows runtime from the reviewed commit. Keep test fixtures, private credentials, development tools and debug symbols out of the runtime.
2. Use the approved publisher identity to Authenticode-sign and timestamp the setup executable, bootstrap, launcher, updater, game, server, bot and helper programs. Use SHA-256 for the file and timestamp digests. Keep signing credentials on the controlled signing service. [Microsoft SignTool guide](https://learn.microsoft.com/en-us/windows/win32/seccrypto/using-signtool-to-sign-a-file)
3. Keep this order, since each step holds the bytes of the one before: sign `mercs-update.exe` and the other runtime programs; build the setup with `setup-build.ps1 -Verifier` naming that very `mercs-update.exe`; sign the setup. A verifier signed after the setup was built is another file, and `gate.py` refuses the release.
4. Pack and sign the update manifest **after** Authenticode signing. Changing a binary afterward invalidates its recorded digest. Keep the reviewed signer certificate SHA-256 independently of the candidate. Check the unpacked runtime and the two installer executables delivered beside the package.

## Private verification

Run on a clean, fully patched Windows test machine with current Defender intelligence, normal protections and an approved sample-submission policy. Use disposable copies for the scan because Defender may quarantine an item. Run from the repository root with the prepared paths and expected certificate fingerprint.

```powershell
.\tools\release\Test-WindowsRelease.ps1 -Runtime $runtime -Package $package -SignerSha256 $approvedCertificateSha256 -Scan -Verbose
```

Without `-Scan`, the script checks signatures, timestamps, signer identity and file stability only. Without a signer fingerprint, it lists signature evidence and fails closed. It does not run the candidate or change policy. The scan option invokes [Defender custom scans](https://learn.microsoft.com/en-us/powershell/module/defender/start-mpscan) only after every signature passes. Review Protection History and the Defender operational log, including any skipped files or scanning errors. A clean local scan cannot predict every cloud verdict or [SmartScreen reputation prompt](https://learn.microsoft.com/en-us/windows/apps/package-and-deploy/smartscreen-reputation).

Repeat the test on the final downloads and an unpacked installation. Verify launch, update notification, download, decline, explicit install, restart, rollback and repair, and removal of the previous release followed by this release's setup into the same folder. Include a standard non-administrator account.

## What the setup refuses

A setup alone downloads the latest release ([decision 0342](../../docs/decisions/0342-one-file-to-download.md)). It refuses, before anything is installed, a release that is not signed with the compiled-in keys, does not match its manifest, is of another channel or platform, or is older than the setup. **I HAVE THE FILES** takes a folder instead, and a setup with part of its package beside it looks there by itself. The verifier goes by the signature of the list and the digest of every pack, not by names: it says which release the files are and names the packs that are missing or not whole. **DOWNLOAD THE REST** copies the whole ones, each checked as it is written, and fetches the others. The player's files are only read. A complete older release may be installed from a folder, as before; the page says that it is older. A pack of the right size and the wrong bytes is named when the verifier has refused the package. Nothing is installed by then. `setup-build.ps1 -TestPolicy` checks the words with a made-up package, `test-setup.ps1` the pages with a signed test package.

Removal deletes the verified program files, the registration and the shortcuts, and leaves in the folder the marker `.openmercs-removed`, the installed `OpenMercs-Setup.exe`, the bootstrap `mercs-update.exe` and any file the player changed or added. A setup of another build refuses a live installation ("Another version of OpenMercs is installed here: update it from the launcher, or remove it before running this setup."), since only the launcher's update moves an installation between versions under the installed keys, channel and release order. It installs over a removed folder that holds nothing but what removal leaves, each a plain file, replacing the old setup and bootstrap with its own. A folder that also holds anything else, a link, or a directory under one of those names is refused as before. `test-setup.ps1` checks both with a setup and bootstrap of different bytes. See [decision 0313](../../docs/decisions/0313-a-setup-installs-over-what-removal-left.md). Retain artifact hashes, signer, timestamp, Windows version, Defender engine and intelligence versions, test results and any warning text with personal data removed.

## What a security program sees

The setup carries `mercs-update.exe`, writes it to a new folder named `OpenMercs-Setup-` and a random number in the user's temporary folder, runs it from there and deletes it at the end. The verifier starts Windows' own `curl.exe`, writes the packs and unpacks programs from them. Without a publisher signature that is a pattern some products stop or ask about. Test the finished setup alone in a folder, not beside its package, on the clean machine described above, and record any prompt. The setup never asks for a protection to be switched off or for an exclusion. A blocked file is reported as "Windows security blocked a file. Check Protection History before retrying. Keep antivirus protection on.", a file still being scanned as one to wait for, and the download is kept in both cases.

## If Windows blocks a file

Pause distribution. Record the affected artifact, its original build provenance, hash when safely available, threat name, status, action and time. Keep the file isolated. Do not run, restore, exclude or repackage a suspect file to get past protection. A locally generated fixture and the deliverable setup may have different bytes and verdicts.

Reconcile the detection with the build inputs and investigate on an isolated test machine. If the reviewed artifact appears to be incorrectly classified, obtain authorization before sharing it through [Microsoft Security Intelligence](https://www.microsoft.com/en-us/wdsi/filesubmission) as a software developer. Never submit proprietary game data, a test profile or credentials. Retest the exact reviewed bytes after resolution. Keep release approval separate.
