# ADR 0344: An installation keeps two versions

Status: built (2026-12-25).

Each update is installed into a folder of its own beside the last, and `current.json` names the one in use and the one
before it. Only a removal ever deleted such a folder, so every update left another 3 GB behind for good.

**Two are kept: the version in use and the one before it**, which is the way back when a new one does not start, and
ROLL BACK's. An update that waits to be installed is kept too. The rest go: older versions, a download a later one
replaced, and a version that was given up by a roll back.

- **Not before the new version has started well.** `mercs-update tidy` does nothing while the update is on trial. The
  launcher asks for it at each start, after it has reported a healthy one and before it looks for updates.
- **Only folders the updater made**, by the same step as a removal: a file goes when it is what that version's signed
  list says, and a file the player changed or added stays where it is.
- **A folder in use is left alone**, and so is one a security program holds. The next start tries again.
- **The installation is not held meanwhile.** The list is made under the writer's lock, which is let go before files are
  read and deleted: nothing returns to a stale version, so the launcher can be closed and started again at once.
- `install-inventory.json` keeps its form, because the version before reads it after a roll back.

The version that is updated to does the clearing, so an installation of 1.0.0 with 1.0.1 beside it comes down to two
with this release. An update still needs room for a third while it is installed.

Checked by `tools/release/slots_rehearsal.py`: five releases in a row with real processes on Windows and Linux, with an
old version in use, a player's own file in one, a waiting update and a roll back.
