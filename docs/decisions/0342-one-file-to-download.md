# ADR 0342: One file to download

- Status: **Built**, 2026-12-24. The Windows and Linux setups, the updater and the release tools. No `RULE`,
  protocol, save or package change: releases made before and after are read alike.
- Related: `crates/mercs-update/src/fetch.rs`, `own.rs`, `tools/release/Setup.cs`, `linux-setup.sh`, `linux.sh`,
  `setup-build.ps1`, `gate.py`, `download_rehearsal.py`; [ADR 0284](0284-linux-x64-as-a-deployment-target.md),
  [ADR 0313](0313-a-setup-installs-over-what-removal-left.md).

## Context

A Windows player had to download ten files by hand into one folder before the setup would do anything, and a Linux
player as many. Several downloaded the setup alone and were told what was missing. The updater inside every
installation already finds the latest release, fetches its packs, resumes them, checks the signature and every file,
and unpacks.

## Decision

1. **The setup alone is enough.** With nothing of a package beside it, it asks GitHub for the latest release, says how
   much there is to fetch and how much room it takes, downloads, checks and installs. With the complete package beside
   it, it installs from that and uses no network, as before.
2. **The updater does it, not the setup.** Three commands are new: `latest` (which release, how large), `fetch DEST`
   (download, check, install) and `forget DEST` (throw an unfinished download away). They use the feed, the kept packs,
   the signature check and the unpacking that `check` and `install` use. The setups hold no network code.
3. **The setup carries the updater**, byte for byte the packed runtime's: a resource of the Windows program, a block of
   base64 with its SHA-256 at the end of the Linux script. Windows writes it to a new folder in the user's temporary
   folder, holds it open so that nothing can replace it, and compares it with the resource before it runs. Linux
   checks the digest, which also finds a setup that did not arrive whole. The updater beside a package is no longer
   run: what a player trusts is the setup.
4. **Nothing is checked less.** HTTPS alone, the repository compiled in, the signature first with the compiled-in keys,
   then every size and digest. Two refusals are new: a latest release older than the setup, which was withdrawn or put
   there by someone else, and a Windows setup built with a verifier of the wrong channel. A local or review build has no
   public feed.
5. **A download is kept beside the destination**, in `.OpenMercs-download` for a folder named `OpenMercs`, on the same
   drive. It survives a broken connection, a closed setup and a restart, and goes away when the installation is done or
   when the player deletes it. The packs stay until everything is installed, so a file that a security program holds
   does not cost the download. That needs room for the packs and the unpacked files together, which is checked first.
6. **A setup that closes stops.** The launcher's download goes on when the launcher closes; an installation nobody is
   watching should not. The setup's updater reads the end of its input as "keep it and stop". `curl` now ends with the
   updater on Windows and Linux, however that ends, so that two never write one file. This holds for the launcher too.
7. **An existing installation is not touched.** The setup points to its launcher, whose UPDATES page brings versions.
8. **An older setup may fetch a newer release.** That release's own updater becomes the installation's bootstrap, so it
   differs from the one the setup carries. The setup accepts it when the signed release in the folder names exactly
   those bytes (`vouch`), and refuses any other as before.
9. **A repair can download too**, since a player with one file has no package to repair from. It works for the latest
   release only: GitHub's feed offers no other.

10. **Files a player has downloaded already are used, wherever they are.** The first page offers **I HAVE THE FILES**
    beside the download, and so do the pages of a download that failed; on Linux it is `--package DIR`. `survey FOLDER`
    looks in that folder and in the folders directly in it, and says which release the files are and which packs are
    whole. All of them there: the setup installs from them with no network. Some of them: it names the others and
    `fetch DEST --from FOLDER` copies what is whole and downloads only the rest.
    - A pack is known by its digest in a list that carries OpenMercs' signature, never by its name or size. So a
      browser's "windows-x64-0003 (1).pack" is found, and a pack that was cut off or changed is not used. The copy is
      checked as it is written, since the file may have changed after it was looked at.
    - The player's files are read and copied. They are never changed, moved or deleted, and the copies are counted in
      the room that is asked for.
    - Without a signed list in the folder, the latest release's list says which packs belong to it. With lists of
      several releases, the one with the fewest packs missing counts, and of equals the newest.
    - The offline way keeps its rule for versions: a complete package is installed when it carries a compiled-in key and
      is for this channel and system, older or newer than the setup, unless it asks for a newer setup itself. The page
      says which version it is, and offers the latest release beside an older or newer one. Only a download refuses a
      release older than the setup: a player who chose a folder knows what he chose, a feed can be tampered with.

## What it costs

An unsigned program that carries another one and downloads files looks, to a security program, like something it should
look at closely. The setup asks nobody to switch a protection off, and says so when a file is blocked. See
[Windows trust](../../tools/release/WINDOWS_TRUST.md).

## Checks

- `download_rehearsal.py`: real processes against a feed on the loopback, each case with its own feed and folders. A
  clean install, a connection that breaks off three times, a killed download, a closed setup, a second setup, a deleted
  download, a changed pack (fetched, and among the kept ones), a wrong signature, a cut manifest, a missing file, an
  older release, a rate limit, no network, an existing installation, a repair. The player's own files: complete, a
  folder down, under a browser's names and with names exchanged, in part, with the right names and wrong contents, of
  another release, of two at once, and a copy that is stopped; each time his files are compared before and after. On Linux also the setup itself: asked,
  told, stopped with Ctrl-C, cut off, with part of a package, without room and without `curl`.
- `test-setup.ps1`: the pages with a complete package, then the same setup alone in a folder against such a feed.
- `gate.py` and `rehearsal.py` refuse a setup that does not carry the packed updater.
