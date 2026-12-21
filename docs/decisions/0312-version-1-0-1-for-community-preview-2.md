# ADR 0312: Version 1.0.1 for Community Preview 2

- Status: **built** (2026-12-21). Release tooling, version numbers, the add-on engine number and the Android app's data check. No change to
  play, no `RULE`, no protocol (31), ruleset (146), save, design-file or recording change.
- Related: `crates/mercs-update/src/main.rs` (`Feed::select`, `Feed::fetch`, `manifest`, `newer`),
  `crates/mercs-client-android/java/Release.java` (`stage`), `tools/release/` (`gate.py`, `pack.py`, `pair.py`,
  `rehearsal.py`, `mac.sh`, `SIGNING.md`, `PROMOTION.md`), `tools/android/`, `docs/addons/README.md`.

## Context

Community Preview 1 is installed as **version 1.0.0** on the stable channel, at **release sequence 1000003**
(the Android version code is the same number). Its updater cannot be changed now. Its four rules decide what the
next release must be:

1. **The stable feed** reads the repository's latest release, refuses one marked prerelease, and wants its tag to
   be `v` followed by the manifest's version (`Feed::select`, `Feed::fetch`).
2. **A manifest's version** must be plain or `-rc.N`: a version such as `1.0.0-community.2` is refused
   (`manifest`). The stable channel also refuses `-rc.N`.
3. **Newer** means both a sequence above the highest the installation has seen and a version above the installed
   one (`newer`; on Android, `Release.stage` asks the same of the version and the version code).
4. **The manifest's `minimum_launcher`** must not exceed the installed updater's own version, 1.0.0.

## Decision

1. **The next release is version 1.0.1, tag `v1.0.1`, stable sequence 1000004.** "Community Preview 2" is its
   title, not its version: a preview title written into the version would be refused by rule 2 or, as an `-rc`,
   by the stable feed. The four crates whose version is the release's (`mercs-net`, whose version is in the
   network handshake's build string, `mercs-update`, `mercs-launcher`, `mercs-addons`) are 1.0.1.
2. **One sequence a version from 1.0.1 on, in every channel.** 1.0.1 is 1000004 for the stable packages, the
   Android distribution APK's version code, the Mac local candidate's build number, and the local review and
   hosted rehearsal packages (which were 1000002). 1000003 is never used again. A review install of 1.0.0
   (1000002) still updates to a review 1.0.1.
3. **`minimum_launcher` stays `1.0.0-rc.0`**, so the installed 1.0.0 updater accepts the manifest.
4. **The add-on engine number is the add-on compatibility line, not the release version.** It was the
   `mercs-addons` crate's version, and the first preview's SDK pinned every add-on it made, and the eight shipped
   samples, to `=1.0.0`. Raising it with the release would have refused them all after the update (measured: 9 of
   14 `mercs-addons` tests failed with "requires =1.0.0, found 1.0.1"), and the launcher's catalogue would have
   hidden them. `ENGINE` is now a fixed `1.0.0`, kept through 1.0.x; it rises only when a change means add-ons
   must be repacked. The launcher's catalogue writes the same number out, and a test holds the two together.
   `mercs-addons --version` still names the release.
5. **The Android app's data check takes the tree's own numbers.** `RuntimeData.compatibility` had kept the first
   release's protocol 28 and ruleset 140 since 14 December, so the app refused every data pack built since
   ("Remade data is incomplete or incompatible", seen on a phone with packs at protocol 31 and ruleset 146). It
   now requires 31 and 146 (and still `previous-healthy`), and the release gate pins that line beside the
   protocol and ruleset constants, so it cannot fall behind them again.

## Checks

- `mercs-update`: a stable manifest of this tree's version at 1000004 is newer than an installed 1.0.0 at
  1000003; the same content at 1000003, or versioned 1.0.0, is refused; the version is plain, its
  `minimum_launcher` is met by a 1.0.0 updater, and a stable release tagged `v` + version is selected.
- `tools/release`: the gate accepts `v1.0.1` against the tree; 1.0.1 packs and rehearses at 1000004 with a
  `minimum_launcher` at or below 1.0.0; the update pair goes from 1.0.0 to 1.0.1.
- `mercs-addons` and the launcher: the samples and an add-on pinned `=1.0.0` stay valid and listed.
- Android host suites (`ReviewTests`, `RuntimeDataTests`): a pack at 31 and 146 is accepted; 30, 145 and a
  wrong rollback are refused.
