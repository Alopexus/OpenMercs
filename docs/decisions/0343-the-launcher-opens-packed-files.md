# ADR 0343: The launcher opens packed files

- Status: **Built**, 2026-12-25. Desktop launcher. No `RULE`, protocol or save change.
- Related: [ADR 0341](0341-finding-the-original-game-without-its-installer.md), whose
  point 8 this replaces for ZIP, 7z and RAR.

## Context

Players keep their disc as people keep discs: a ZIP, 7z or RAR with a CUE and a BIN
for each track, or an image, or a copied folder. The launcher knew such a file and
told them to unpack it, one step more on the way to playing.

## Decision

1. **A ZIP, 7z or RAR is a place to look like any other**: chosen, dropped, pasted or
   found. In it, the game's folder at any depth the folder search goes to, a disc's
   files, or a disc image, known by its contents. A packed file inside a packed file
   is opened too, and no deeper.
2. **A ZIP is read by the launcher** (`packed.rs`, with `flate2` for its one common
   packing), so it opens on every system with nothing installed. It keeps large ZIPs'
   longer numbers.
3. **For 7z and RAR a program of the computer is asked**: `tar.exe` in Windows' own
   folder and `/usr/bin/bsdtar` on a Mac, both libarchive, then 7-Zip where it is
   installed; on Linux `bsdtar`, `7zz`, `7z`, `7za` or `unrar`. Each by its whole path.
   Whether it can read a file is found out by asking it, not by its version. UnRAR's
   source is under terms that do not go with the GPL, so none of it is in here; a
   player's own `unrar` is a program he has, started beside ours.
4. **A program gives everything to a pipe** (`-xO`, `e -so`, `p`), in the order of the
   list it gave before, and the lengths in the list tell where each thing ends. It
   writes nothing, and no name from the packed file is ever given to it. The file
   itself is `bsdtar`'s input and not an argument: Windows' build cannot open a path
   outside the system's code page. What is wanted goes to a file with a number for a
   name in a folder of the launcher's own.
5. **Only what can be the game is written**: the archive, the files and media beside
   it, and a file that shows a disc's description within its first megabyte. Music
   tracks are read past. The rest is ADR 0341's: the same judgement, the same copy.
6. **The room is told and checked first**, the page shows how far it is, and STOP ends
   the program and clears the folder. The folder holds a lock; one left by a launcher
   that was ended is cleared at the next start and before the next file is opened.
7. **The search reads the list and no more.** A packed copy is offered where the names
   in it or its own speak of the game, with the room that opening it takes. Its
   edition is known then only if the list has the archive's sum.
8. **Six ways to fail have words**: a kind this computer cannot open, a password, one
   part of several, a part missing, damaged, and far too much in it. An edition that
   does not play is told as it is from a disc.

## What a packed file cannot do

Names are never paths of ours: one that climbs (`..`), begins at a root, names a drive
or holds a control character is passed over, a link too, and a name that begins like an
option reaches no program. At most 20,000 entries, 16 GB by the list, 2 GB for one
image, 30 seconds for a list and 30 minutes for the whole. A thing longer or shorter
than its list says, or with another sum, is a damaged file. Passwords are not asked for.

## Consequences

- Files split in parts need 7-Zip, `7z` or `unrar`: what Windows and macOS have of
  their own cannot join them.
- `bsdtar` on Windows passes over names the system's language has no letters for. Such
  a file is given to 7-Zip where that is installed; without it, and with nothing found
  among the names that can be read, the player is asked to unpack it.
- The phone still takes a ZIP of the folder only. A disc image or a 7z there needs this
  reader in the game's own library, and a place of up to 700 MB in the app's storage.
- `flate2` was in the lock file already. A build without a network needs nothing new.

## CUE and BIN

Proven with the Titanium disc as one BIN for the whole disc and as a BIN for each
track. Two things were mended: a track of music that is chosen leads to the game's
track by the CUE beside it, and a CUE whose BIN was renamed takes the only disc image
in its folder.
