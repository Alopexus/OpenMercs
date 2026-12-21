# ADR 0313: A setup installs over what removal left

- Status: **built** (2026-12-21). Windows and Linux setups only. No change to the updater, the package format,
  signing or trust keys, play, protocol (31), ruleset (146), save, design-file or recording format.
- Related: `tools/release/Setup.cs` (`Preflight`, `CheckDestination`, `Leftover`, `ClearLeftovers`, `CheckKey`),
  `tools/release/linux-setup.sh` (`removed_state`), `crates/mercs-update/src/main.rs` (`install`, `remove`),
  `tools/release/SetupFixture.cs`, `setup-build.ps1`, `linux-rehearsal.sh`, `LINUX.md`, `WINDOWS_TRUST.md`,
  decision 0284.

## Context

A player who removed one build and ran the next build's setup into the same folder was refused. On Windows:
"Setup file differs. Use the installed repair option or the original setup." On Linux: "old setup differs; choose
a new folder". Removal leaves three files in the folder: the marker `.openmercs-removed` (content
`OpenMercs review 1`), the installed setup and the bootstrap `mercs-update`, which ran the removal and cannot delete
itself. Every build's setup and bootstrap have different bytes, and `Preflight` (Windows) and the verifier's
`install` (Linux, reached through the setup) refused any setup or bootstrap whose bytes differ from the ones left
there. So removal followed by a newer build's setup into the same folder always failed, and neither message says
to delete the folder. The first public update to meet this is 1.0.1, after Community Preview 1 is removed.

## What the refusal protects

A live installation (`current.json` present) is moved between versions only by the launcher's update, through the
installed bootstrap: it holds the trusted update keys and the channel, and `current.json` holds the highest release
sequence the installation has seen, below which nothing is accepted (`newer`: no replay, no downgrade). The
installed setup is what the registration names for removal and repair. A different build's setup let loose on a
live installation could put another bootstrap in place (another trust root, another channel), restore or register
another version outside the updater's order (a rollback or a sideways move), or leave the registration naming a
setup that does not match what is installed. The refusal keeps all of that out, and it stays exactly as it was.

Removal takes away what those dangers act on. It retires every slot the journal owns, deletes the journal and
`current.json` (so the sequence floor goes with it), and deletes the registration and shortcuts (Windows) or the
menu entry (Linux). What survives:

- The leftover bootstrap. With no `current.json` it can start, update, roll back or repair nothing, and no shortcut,
  menu entry or registration points at it. It is no trust anchor: a setup installing anywhere else uses its own
  package's verifier and keys, and so does one installing here.
- The sequence floor does not survive. A new folder never had one, so refusing the old folder protected nothing a
  new folder did not already allow.
- The leftover setup. Nothing registered names it after removal.
- **Files the player changed or added.** Removal keeps them on purpose. These still need protecting, so the
  removed state below excludes any folder that holds them.
- An interrupted removal's registration (Windows): `CheckKey` is unchanged and still refuses a registration that
  does not name this folder and this product.

## Decision

1. **The removed state, exactly.** A plain folder (not a link) holding the marker with exactly the bytes
   `OpenMercs review 1`, and no entry but the marker, the setup (`OpenMercs-Setup.exe`, or
   `OpenMercs-Setup-linux-x64.sh`), the bootstrap (`mercs-update.exe`, or `mercs-update`) and `writer.lock`, each a
   plain file. That leaves no `current.json` and no version folder. On Windows the registration must also be
   absent or the one an interrupted removal leaves for this folder (`CheckKey`, unchanged). In code:
   `Setup.Leftover` and `removed_state` in `linux-setup.sh`.
2. **In that state a setup of another build installs.** It deletes the leftover setup and bootstrap whose bytes
   differ from its own, then installs as into a new folder: the verifier writes its own bootstrap and the setup
   copies itself. While `writer.lock` stands it deletes nothing and the verifier's own lock refuses. An interruption
   at any point leaves the folder in the removed state or in a resumable installation.
3. **Anything else stays refused.** A live installation refuses every other build's setup (Windows:
   `Preflight`; Linux: the `current.json` check, before the verifier is copied). A link, a directory under one of
   those names, a kept or added file, or a version folder refuses as before. On Windows `CheckDestination` already
   refused any such folder with "Use a new folder. Setup leaves added files in place." On Linux the verifier used to
   install alongside kept files when its bootstrap matched and still does; with a different bootstrap the setup now
   refuses before the verifier runs.
4. **Messages.** Windows, live installation: was "Setup file differs. Use the installed repair option or the
   original setup.", is "Another version of OpenMercs is installed here: update it from the launcher, or remove it
   before running this setup." Linux, live installation: unchanged ("OpenMercs is already in DIR. Its Updates page
   installs new versions; --repair restores it and --remove takes it away."). Linux, a removed folder with kept files
   and a different bootstrap: was "old setup differs; choose a new folder", is "DIR holds files the removal kept:
   move out what you want to keep and delete the folder, or install into another with --dest".

## Checks

- `test-setup.ps1` (the fixture, `-TestPolicy`, mock registration and shortcuts in a scratch folder): setup A is
  installed and removed; A's leftovers are stood in for by a setup built separately from the same source and the
  bootstrap with one byte added; setup B is refused while a directory stands where the setup was; B then installs,
  and the folder holds B's setup and bootstrap and verifies; A's setup against B's live installation is refused with
  the new message and leaves `current.json` unchanged; B's own setup resumes. `setup-build.ps1 -TestPolicy` also
  rejects a directory named like the setup in a removed folder.
- `linux-rehearsal.sh`: after the existing steps, a setup of different bytes installs over a removed folder whose
  bootstrap differs, and then holds its setup and the package's verifier; the live installation refuses the other
  setup; a removed folder with a kept changed file refuses another build's setup and keeps the file.
