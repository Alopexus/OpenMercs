# ADR 0341: Finding the original game without its installer

- Status: **Built**, 2026-12-24. Desktop launcher, with the phone's words and the
  game's own setup window brought into line. No `RULE`, protocol or save change.
- Related: [ADR 0194](0194-finding-the-original-game.md) (the first setup, and what
  a usable copy is), [ADR 0195](0195-a-log-and-a-crash-report-a-tester-can-send.md),
  [ADR 0338](0338-a-message-in-the-launcher.md) (where a link may lead).

## Context

Players ran the original's installer on a computer of today, got stuck in it, and
did not know that OpenMercs reads the disc itself. Others had images under names
the launcher did not take, or archives, and were told of an "ISO 9660 data track".
An image was known by its name alone (`.iso`, `.mdf`); anything else was taken for
a folder; a folder had to be the very one with `MW2.PRJ` in it; and there were two
buttons to choose between before anything was explained.

## Decision

1. **The first screen says that the original need not be installed**, in its title.
   One button, **FIND MY GAME**, and a drop anywhere on the window take a folder, a
   drive or a file. What is given is looked at, copied where it has to be, and
   checked, with no further question.
2. **What is inside decides, never the name** (`disc.rs`). The volume's description
   is searched for in the first megabyte. That gives the sector's length and where
   the track begins, so `.iso`, `.bin`, `.img`, `.mdf` and `.cdr` are one thing,
   with or without the bytes a CD keeps around its data. A small file that describes
   an image (`.cue`, `.ccd`, `.mds`) leads to the large one in its own folder and
   nowhere else, whatever it names.
3. **A disc is a tree**, in an image or as files. A CD in a drive, a mounted image
   and a disc copied into a folder are read by the same code. The game is copied
   from them, because the videos are not beside the archive and the disc may be gone
   tomorrow. An installed copy is still read where it is. A folder a few levels
   above or below the right one works.
4. **The best copy is chosen**: Titanium's CD holds the game twice, and a disc of
   one's own making may hold more. The archive's SHA-256 names the edition, two
   that cannot be played among them: the first release of 1996, and Titanium's
   half with fewer colours.
5. **The launcher looks by itself** at the first start and by a button
   (`find.rs`): the CD drives, the old installer's folders, and the player's
   Downloads, Desktop and Documents, two folders deep. It never reads a whole disk,
   follows no link and opens no file that is only in the cloud, it can be stopped,
   and it shows what it found with its edition, the best first. An unfinished
   installation is told as one. A Mac asks its owner about each of his folders, so
   there they are looked in only when he presses the button.
6. **One table of failures** (`trouble.rs`), twenty of them: a heading, what is the
   matter, what to do next, and a place in the guide. No term of a format is in it,
   and a test holds it to that. The technical line is behind DETAILS and in
   `game-search.log` beside `launcher.json`, which a problem report carries.
7. **The guide is one text** (`docs/guides/finding-your-game.md`), built into the
   launcher. **NEED HELP?** asks the project's site for it (`trouble::GUIDE`) and
   opens the browser at the failure's place if the page is there with that place in
   it. Otherwise the launcher shows its own copy. Nothing is asked before the button
   is pressed. The guide is for a player's own discs and names no place to get the
   game.
8. **Packed files and other programs' images are recognised and not opened** (ZIP,
   7z, RAR and others; NRG, CDI, CHD, DMG and others). The words say what to do.
   ZIP, 7z and RAR are opened since [ADR 0343](0343-the-launcher-opens-packed-files.md).

## What an image cannot do

Only the archive, three files beside it and the names allowed in three folders are
ever written, below the import's own folder, which is named by what is in it.
Lengths, positions, depth, the count of folders and the whole size are bounded. A
record that does not read is passed over, one that is needed is a failure. A copy
someone has changed is left alone, and a good one is made beside it.

## Consequences

- An image whose end is missing is refused only if part of the game was in it.
- Windows has no dialog that takes a file or a folder. Explorer's is asked for a
  file, and its name box left at "Use this folder" stands for the folder that is
  open. On Linux any file in the folder stands for it, and the title says so.
- The phone still takes a folder or a ZIP and no disc. It says so, and that a
  computer's copy can be brought over.
- The site has to serve the guide at its exact address, without a redirect, with
  the places as `id`s.
