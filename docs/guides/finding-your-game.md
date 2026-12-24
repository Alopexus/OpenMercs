# Finding your copy of the game

OpenMercs plays *MechWarrior 2: Mercenaries* from your own copy. It contains none of the original's missions, Mechs or sounds, so it asks where your copy is the first time it starts.

This guide is also inside the launcher: every **NEED HELP?** opens the part that fits.

<a id="no-installer"></a>
## You do not need to install the original

Leave the original's installer alone. It was made for Windows 95 and 98, and often fails on a computer of today.

OpenMercs reads the game by itself. Give it one of these:

- **The CD.** Put it in the drive, press **FIND MY GAME**, open the drive in the window that comes, and press its Choose or Open button.
- **A disc image of your CD.** One large file, often ending in .iso, .bin, .img, .mdf or .cdr. The name does not matter: OpenMercs looks inside.
- **A ZIP, 7z or RAR file** with one of these in it. You do not need to unpack it.
- **A folder.** The game's folder if you installed it once, or a folder you copied the CD into. A folder above it works too.

If your disc image is several files, such as a .cue and one .bin for each track, choose any of them. Keep them together in one folder.

You can also drop any of them anywhere on the launcher's window.

**SEARCH FOR ME** looks in the likely places: the CD drives, the folders the old installer used, and your Downloads, Desktop and Documents. It does not search the rest of the computer, and you can stop it.

From a CD, an image or a packed file, OpenMercs copies the files it needs, about 160 MB, into its own folder. You can put the CD away after that. To open a packed file it needs some room for a moment, up to the size of the disc, and tells you how much. Your own files are never changed.

<a id="which-edition"></a>
## Which edition you need

**Mercenaries Titanium Edition, 1998, for Windows.** This is the one OpenMercs is made for, and everything works with it. The CD says "Titanium". If you put it in a computer, the disc is called TITAN_MERCS.

**The 3Dfx edition and an early Windows edition** can be played as a preview. Some graphics may be missing.

**The first release of 1996, for DOS and Windows 95**, cannot be played. Its disc is called MERCENARIES.

**MechWarrior 2: 31st Century Combat** and **Ghost Bear's Legacy** are other games. OpenMercs does not play them.

If you have several, press **SEARCH FOR ME**. OpenMercs tells them apart and offers the best one first.

<a id="make-a-disc-image"></a>
## How to make a disc image from your own CD

You only need one if the computer you play on has no CD drive, or to spare the CD. With a drive, choose the CD itself.

**Windows.** Windows has no tool of its own for this. Any CD burning program can do it: look for "Create image file from disc" and save it as ISO, or as BIN if the program says the disc holds music too.

**macOS.** Open Disk Utility and select the CD on the left. Choose File, New Image, Image from the CD, and the format "DVD/CD master". Keep the .cdr file you get, and choose it in the launcher.

**Linux.** Open Disks, select the CD drive, and choose "Create Disc Image" in its menu. In a terminal this does the same:

    dd if=/dev/sr0 of=mercenaries.iso bs=2048

The CD has music after the game, so a read error at the very end is normal. The file is still good.

Then copy the file to the computer you play on and drop it on the launcher.

<a id="on-a-phone"></a>
## On an Android phone

The phone takes the game's folder, or a ZIP of it. It does not read a CD, a disc image, a 7z or a RAR file.

The easy way is to let OpenMercs on a computer read your disc first. It keeps its copy in a folder called Media, and GAME FILES shows where. Copy the folder with the long name to the phone, then choose it there.

<a id="not-in-here"></a>
## The game is not in here

OpenMercs looked inside what you gave it and found no copy of Mercenaries.

- Choose the CD itself, not a file from it.
- If you chose a whole hard drive, choose the game's folder instead. OpenMercs looks only a few folders deep.
- If you have a disc image, choose the image file.

<a id="not-there"></a>
## That file or folder is not there

The place you chose is gone. This happens when a USB drive is unplugged, an image is closed in the program that opened it, or a file was moved. Find it again, then choose it from there.

<a id="dos-version"></a>
## This is the DOS version

You have the first release, from 1996, for DOS and Windows 95. Its missions and graphics are kept in another way, and OpenMercs cannot play it.

OpenMercs needs the Titanium Edition of 1998. If you have more than one box, look for a CD that says "Titanium", often in a box with other MechWarrior 2 games.

Nothing is wrong with your disc, and it still works in the programs you used it with.

<a id="half-of-titanium"></a>
## This is only half of the Titanium CD

You have the right CD. It holds the game twice: once with 256 colours and once with thousands. OpenMercs needs the second.

Choose the whole CD, or its disc image. OpenMercs then picks the right copy. An old installation can hold the copy with fewer colours as well, and then the CD is what you need.

<a id="unknown-version"></a>
## OpenMercs does not know this version

This looks like Mercenaries, but the main file is none that OpenMercs has seen. It may be a release for another country, or a copy another program has changed.

Use the Titanium Edition. If this is your Titanium Edition, choose the CD itself. If it is a release you would like OpenMercs to know, use **REPORT A PROBLEM** in the launcher.

<a id="mechwarrior-2"></a>
## This looks like another game: MechWarrior 2

*MechWarrior 2: 31st Century Combat*, about Clan Wolf and Clan Jade Falcon, came out in 1995. *Mercenaries* came a year later and is a game of its own. OpenMercs plays only *Mercenaries*.

The Titanium box holds a CD for each game. Look for the one that says "Mercenaries".

<a id="ghost-bears-legacy"></a>
## This looks like another game: Ghost Bear’s Legacy

*Ghost Bear's Legacy* adds missions to the first *MechWarrior 2*. OpenMercs plays only *Mercenaries*.

The Titanium box holds a CD for each game. Look for the one that says "Mercenaries".

<a id="changed-files"></a>
## Some of the game’s files were changed

OpenMercs needs the game's files as they are on the CD. Programs that make the old game run on a new Windows change some of them, and so do patches and mods.

Choose the CD or its disc image. OpenMercs makes its own copy and leaves your installed game as it is.

<a id="damaged-copy"></a>
## This copy is damaged

Part of the game could not be read correctly.

- **A CD:** wipe it from the middle to the edge with a soft cloth and try again. Another drive sometimes reads what the first could not.
- **A disc image:** make it again from the CD. If your copy came from a USB stick or another computer, copy it again first.

<a id="incomplete-image"></a>
## This disc image is not complete

The file is shorter than the disc it was made from. The copying was stopped, the drive it went to was full, or it is still going on.

Copy it again and wait until it is done. Compare its size with the one you copied from. A disc image of Mercenaries is several hundred megabytes.

<a id="only-music"></a>
## This file holds only music

The CD has the game first and music after it. Some programs save each part as a file of its own, and you chose a part with music.

Look in the same folder. The game is in the file with "Track 1" or "Track 01" in its name, or in the largest one.

<a id="not-a-disc-image"></a>
## OpenMercs cannot use this file

The file is neither a disc image nor a part of the game. Choose the CD, its disc image, or the game's folder.

<a id="packed-file"></a>
## This file has to be unpacked first

OpenMercs opens ZIP files on every computer. For 7z and RAR files it asks the computer:

- **Windows 11, and Windows 10 kept up to date,** open most of them. An older Windows 10 may not. OpenMercs also uses 7-Zip if you have it.
- **A Mac** opens most of them.
- **Linux** needs one of the packages libarchive-tools (bsdtar), 7zip or unrar.

Your computer could not open this one, or it is a kind of packed file that OpenMercs does not know. Unpack it with the program you use for such files. Then drop the folder or the disc image you get on the launcher.

<a id="locked-file"></a>
## This file is locked with a password

OpenMercs does not ask for passwords. Unpack the file yourself with its password, then drop the folder or the disc image you get on the launcher.

<a id="one-of-several-parts"></a>
## This is one part of several

The game is split over several files, with names such as .part1.rar and .part2.rar, .r00 and .r01, or .7z.001 and .7z.002. To join them, OpenMercs needs 7-Zip on Windows, or 7zip or unrar on Linux.

Without it, unpack the first part yourself. The program takes the other parts by itself if they are in the same folder. Then drop what you get on the launcher.

<a id="missing-part"></a>
## A part of this packed file is missing

Every part is needed, and the names have to be the ones they had. Look at the numbers: one between them is not there, or the first is not, or the last. Copy the missing one into the same folder, then choose the first part.

<a id="damaged-packed-file"></a>
## This packed file is damaged

Part of the file is missing or wrong, so the game in it is not complete. Most often the copying stopped before it was done.

Copy it again from where you keep it, and compare the sizes. If it still fails, make a new disc image from your CD.

<a id="too-much-in-it"></a>
## There is far too much in this file

OpenMercs opens a packed file with the game, or a disc of it. This one says that it holds more than 16 GB, or many thousands of files, and OpenMercs leaves such a file closed.

If the game is among other things in it, unpack it yourself and drop only the game's folder or its disc image on the launcher.

<a id="other-disc-image"></a>
## OpenMercs cannot open this kind of disc image

Some programs keep disc images in a way only they can read: .nrg, .cdi, .daa, .chd and .dmg files are often like that.

- Open the image with the program that made it, and save it as an .iso or .bin file.
- Or let that program show the image as a drive. Then press **FIND MY GAME**, open that drive in the window that comes, and press its Choose or Open button.

<a id="unfinished-install"></a>
## The old installer left an unfinished copy

The game's folder is there, but its main files are missing. This is what the original's installer leaves when it stops half way.

You do not need that installer, and you need not try it again. Choose the CD or its disc image, and OpenMercs reads it. You can delete the unfinished folder.

<a id="missing-large-file"></a>
## The large file that belongs to this one is missing

A disc image is sometimes two files: a large one with the disc's contents, and a small one that describes it (.cue, .ccd or .mds). You chose the small one, and the large one is not beside it.

Put both in the same folder. If you have only the large one, choose that: OpenMercs does not need the small one.

<a id="no-room"></a>
## There is not enough room on this computer

OpenMercs copies about 160 MB from a disc into its own folder, on the drive with your Windows account or home folder. Free some space there, then try again.

<a id="not-allowed"></a>
## This computer does not let OpenMercs read it

Another program may have the file open: a program that shows disc images as drives, a burning program, or one that is still copying. Close it and try again.

If the file belongs to another user of the computer, copy it to your own Documents and choose the copy. On a Mac, OpenMercs asks before it reads your Downloads, Desktop or Documents. If you said no, allow it in System Settings, under Privacy & Security, Files and Folders.

<a id="no-disc"></a>
## There is no disc in this drive

Put the CD in with the printed side up and wait until the drive is quiet. If it stays empty, clean the CD or try another drive.

<a id="not-copied"></a>
## OpenMercs could not copy the game’s files

The game was found, but its files could not be saved in OpenMercs' own folder. An antivirus program that holds new files for a moment can do this.

Try again. If it fails again, restart the computer. If it still fails, use **REPORT A PROBLEM** in the launcher: the report says what the system answered.
