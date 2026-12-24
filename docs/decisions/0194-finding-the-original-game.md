# ADR 0194: Finding the original game, the first-run setup

- Status: **Built**, 2026-11-12, item 1 of the next ten,
  the first-run setup. The client's start only: no `RULE` version, nothing
  the simulation reads, no wire change. A self-test, a review, a probe and
  a `--make` start exactly as before. Unflown.
- Related: [ADR 0193](0193-what-a-game-played-draws-by-default.md) (item 1's
  defaults); [ADR 0159](0159-the-dedicated-server-in-a-window.md) (the other
  window that is a process of its own); [the census of the launcher's
  levers](../LAUNCHER_LEVERS_CENSUS.md), whose last row this is;
  [ADR 0341](0341-finding-the-original-game-without-its-installer.md) (the
  launcher's own look, for discs and images too).

## Context

`mercs-client` read the original game's archive from `MERCS_PRJ` and
nothing else. Without it the client printed one line to a console and
left:

    MERCS_PRJ is not set; point it at an original MW2.PRJ

A player who double-clicks the exe sees a console flash and nothing more.
The census of the launcher's levers found this the one lever of 96 that
stops the exe starting at all, and item 1 cannot be called done while it
stands: nobody but the owner can play.

OpenMercs ships none of the original's files, so it has to find the
player's own copy, and say plainly what it found.

## Decision

**A start takes the archive's path from four places, in order**
(`install.rs`):

1. `MERCS_PRJ`, as ever. It wins over everything.
2. The path **remembered** from an earlier start, in `install.json` beside
   the saves (`%APPDATA%\Mercs\install.json`; `MERCS_INSTALL` names
   another file). Never in the install.
3. A **search**: beside the client and one folder up, then on each drive
   that is there the folders the original installs itself into (`Program
   Files\Activision\Mercenaries Titanium`, its `(x86)` twin,
   `Activision\Mercenaries Titanium`, `Games\Mercenaries Titanium`,
   `MERCS`). Off Windows a drive is the C: drive of a Wine prefix:
   `WINEPREFIX`, `~/.wine`, and each prefix Lutris (`~/Games`) and
   Bottles keep; the folders match there whatever their case. The first
   usable install is remembered and the log says where it was found.
4. **The player**, asked in a window.

**A run with nobody at it takes `MERCS_PRJ` alone** and stops without it,
as before: a self-test, a review, a probe, a `--compare` and a `--make`.
What such a run reads never depends on what a machine remembers.

**What "usable" means** (`install::check`): the archive is there, scans as
a MechWarrior 2 archive, and is read whole. Its SHA-256 and size are
compared with the Titanium edition's, the one every check of this project
runs against (`1F4410C0...78985`, 51,841,737 bytes). A match is said to be
the tested edition. Another archive that scans is used and said to be
untested. Five loose files and folders beside the archive are looked for,
whatever the case of their names, and each missing one is named with what
is lost without it. None of them stops a start:

| Beside the archive | What it holds | Without it |
| --- | --- | --- |
| `SKYGND.PAR` | the skies' and the grounds' colours | every sky is black |
| `MW2SHELL.DLL` | the random contracts' catalogue | a career plays, and offers no random contracts |
| `DATABASE.MW2` | the menus' sounds | the menus are silent |
| `SMK` | the videos | no briefing or story video plays |
| `Missions` | the MercNet maps | multiplayer has only the campaign's scenes |

**The window** (`install_window.rs`, drawn by `install_page.rs`) says what
OpenMercs needs and why, takes the game's folder typed, pasted or dropped
on it (a folder means the `MW2.PRJ` inside it), and shows what the check
found, a row a file, green where it is well, amber where something is
lost, red where the game cannot start. Before any check it lists where the
search looked. CHECK, CONTINUE and QUIT stand together under the field.
CONTINUE lights once the archive is usable; it remembers the path and the
game starts. QUIT, or closing the window, leaves without one.

- **The window is a process of its own**, `mercs-client --install-setup`,
  which a start that finds no game runs as its child and waits for. A
  process opens one event loop, and the game's window is the one a start
  opens; the dedicated server's window is built the same way.
- Where `MERCS_PRJ` names a path that is not there, the window opens with
  that path in its field and what is wrong with it shown.
- No new crate: there is no native folder dialog, so the folder is typed,
  pasted or dropped.

**Whatever reads a file beside the archive reads it beside the one being
played**: the menus' sounds and the videos took their folder from
`MERCS_PRJ`, and now take it from the start's own archive
(`install::start_archive`), however the start came by it.

## Checked

- `install`'s tests: a folder naming the archive inside it whatever its
  case; a check of an empty folder, of a file that is no archive and of a
  folder with some of the loose files; the search's order (beside the
  client, one folder up, then each drive's install folders) and its
  finding nothing where a file is no archive; the path remembered, read
  back and not read from a broken file; the order a start looks in, a
  lever naming nothing not passed over. With the archive suites'
  environment: the real archive known by its hash with every loose file
  found, its folder found by the search, and one changed byte making it an
  untested archive that is still used.
- `install_window`'s tests: nothing typed checking nothing, quotes and
  spaces taken off a pasted path, CONTINUE dark for a folder with no
  archive, a named path checked as the window opens; and with the real
  archive, CONTINUE remembering it and a path that cannot be kept saying
  why.
- Stills from the shell's self-test: `shell-install-setup.png` (nothing
  found, the folders looked in) and `shell-install-setup-checked.png`
  (this machine's install checked: the tested edition, all five found).
- **The real window**, run from the release client with nobody at the
  desk, its remembered path and its input both in a scratch folder so
  nothing of the owner's was read or written
  (`<lane-scratch>\menus\setup-run.ps1`, its captures in
  `<lane-scratch>\menus\setup-run\`): it opened listing the folders
  it had looked in on C:, D:, X: and Z:, took this machine's install
  folder typed into its field, checked it at Enter (the tested edition,
  all five found), lit CONTINUE, and at a click remembered the archive in
  the scratch `install.json` and left by itself.

## Consequences

- A packaged client needs no launcher and no lever on a machine where the
  game is installed where its installer put it; elsewhere it asks once.
- The search can be slow on a drive letter that points at a network share
  that does not answer. It runs only when nothing is remembered.
- Editions other than Titanium are untested, and the window says so. If
  one turns out not to play, its hash is the thing to record.
- Still to do in item 1: a log and crash bundle a tester can send, and
  the Mac's and Linux's packages.

## After the owner's flight (checklist 17, 2026-11-12)

His note at the window: "Pasting into the field doesn't work. Additionally,
we should add a file browser for this function rather than expecting the
user to just copy and paste the path here. Remaining steps can't be reached
as a result."

**Pasting.** The toolkit's text field inserts what a paste event carries,
but reading the system's clipboard is the integration's work, and the
client's own (`ui::UiHost`, which turns window events into the toolkit's)
never did it: Ctrl+V reached no field anywhere in the game, the server
window's address and password fields included. The host now reads the
clipboard on Ctrl+V or Shift+Insert while a field has the focus and hands
the field a paste, and writes what Ctrl+C or Ctrl+X copied
(`clipboard.rs`: `user32`'s clipboard as Unicode text on Windows, `pbpaste`
and `pbcopy` on a Mac, `wl-paste`, `xclip` or `xsel` elsewhere; no new
dependency). Windows also hands Ctrl+V's "v" over as typed text, which left
a "v" after the pasted path in the first live run, so a key pressed with
Ctrl (and not Alt, which with Ctrl is AltGr and types) is no longer typing.

**BROWSE.** A button before CHECK opens the system's own folder dialog
(`folder_dialog.rs`): on Windows Explorer's folder picker (`IFileOpenDialog`
with `FOS_PICKFOLDERS`, through COM calls written in the file as the client's
other Windows calls are), owned by the setup's window, titled "Where is
MechWarrior 2: Mercenaries installed?", opening in the folder the field
names or the nearest folder above it that is there. It runs on a thread of
its own and answers on a channel, so the window's event loop never waits
inside the dialog's; BROWSE is greyed and the note under the keys says to
choose in the window that opened. The folder chosen fills the field and is
checked as a dropped folder is. A Mac uses the Finder's `choose folder`,
elsewhere `zenity` or `kdialog`; with neither the window says so and the
field and the drop still work.

**Checked** on this PC with the dev build of `fleet/answers`, run with its
remembered path and input in a scratch folder
(`<lane-scratch>\answers\setup-live\`): the field focused, the game's
path put on the clipboard and a real Ctrl+V sent to the window: the field
held the path and nothing after it. BROWSE opened Explorer's dialog over the
window (the window disabled while it was up) in `...\Activision`, the
nearest folder there; Escape closed it and the window came back with BROWSE
lit. A second BROWSE, the game's folder named in the dialog and Select
Folder: the field held the folder and the check found all six rows (MW2.PRJ
the Titanium edition's) with CONTINUE lit. Tests:
`browse_fills_the_field_from_the_dialog`, `the_clipboards_keys`, and
`text_put_on_the_clipboard_is_read_back` (it runs only with
`MERCS_TEST_CLIPBOARD` set, since it borrows the desktop's clipboard; it
passed here, and puts the desk's text back).
