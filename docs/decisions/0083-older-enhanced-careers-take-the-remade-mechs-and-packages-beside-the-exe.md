# ADR 0083: Older Enhanced careers take the remade Mechs on load, and the remade Mechs are found beside the executable

- Status: **Built**, 2026-10-22, wave 5's B14; unflown. The number is a
  placeholder until integration. **No `RULE` byte and no `RULE` version**:
  the move on load reads the version a save already stores (51, B13's).
  Both decisions are the owner's: his Q22 and Q26 of stage 9.
- **Amended 2026-10-25 by wave 5's B15** (his Q18 of stage 10; unflown, no
  `RULE` byte): every folder the exe reads at run time is found beside it
  the same way, and a packaging step copies them there (*Amendment* below).
- **Amends [ADR 0071](0071-enhanced-flies-the-remade-mechs-and-the-thermal-glow-at-1-5.md)**
  (its decision 1.2, "a career saved before it keeps what it stored", and
  its *Where packages are found*) and
  **[ADR 0043](0043-remade-mechs.md)'s section 3** (where the client reads
  a package from).

## Context

His Q22 of stage 9 asked: an Enhanced career saved before `RULE` 51 stored
the original Mechs and keeps them, so it now shows as a Custom
presentation. Should those careers move to the remade Mechs when they load,
as careers moved to the relief? His answer: "yes."

His Q26 asked: without the launcher, the client finds the remade Mechs only
through a path built into the exe. Should it look beside the exe too, so a
copied build finds them? His answer: "yes, in a later lane."

**What was read before building:**

- **Which careers qualify.** Version 9 stores `Presentation::mech_models`,
  0 for the archive's and 1 for the remade. Until version 51 both columns
  were the archive's (ADR 0043's answer 2), so an Enhanced career saved at
  9 to 50 stored 0. B13 kept what it stored, so such a career now reads as
  a Custom presentation. A setting a save predates already takes its
  preset's column (`read_ruleset_as_stored`). Each later correction is
  applied in `take_corrections`, so the presentation such a career loads
  with is Enhanced's column in every setting except its Mech models. B13's
  test shows this at 50, 41, 22 and 9, with the byte written as an old
  build wrote it.
- **How careers moved to the relief** (`RULE` version 29, ADR 0048,
  *Enhanced on at 20*). `save::take_corrections` puts the relief at 20 into
  a career saved before 29 when it stored what both columns had then (off
  at 1) and its rules are not Classic's. A career that set the relief
  itself keeps it. A recording is not corrected (`decode_ruleset` reads it
  as stored). The same function holds the other column moves (21, 36, 39,
  40).
- **The owner's saves** (`%APPDATA%\Mercs\saves`, read from a copy). Of
  eight, `Catapult_Cockpit.mercs` (version 10) and `autosave.mercs`
  (version 11) store the byte, as 0, with every other presentation byte
  Enhanced's. The other six are versions 1 and 6, which store no byte and
  already take Enhanced's column.
- **Where packages were found** (`remake::root`, ADR 0071). `MERCS_REMAKE`
  where set, otherwise the build tree's `assets/remake`, baked in by
  `CARGO_MANIFEST_DIR`. An exe copied away from a deleted tree drew the
  archive's everywhere. The only sign was each chassis's
  `remake: <chassis> draws the archive's model: it has no package` (the
  memory note *a kept exe needs its source tree*). Every reader of a
  package goes through `root()`: the Mech packages, the cockpits, the
  schemes, the digits, the coatings and the insignia.

## 1. An older Enhanced career moves to the remade Mechs on load

1. **The rule.** A career saved before `RULE` version 51 whose
   presentation, as loaded, is `Presentation::ENHANCED` in every setting
   except `mech_models == Archive` takes `MechModels::Remade`. It then reads
   as Enhanced again (`save::remade_as_enhanced`, called first in
   `take_corrections`; `ENHANCED_REMADE_MECHS_VERSION` is 51).
2. **The presentation answers for itself**, as the Options page's two
   presets do and as `read_ruleset_as_stored` already chooses a predated
   setting's column. So the rules do not enter: a career with the
   original's rules under Enhanced's picture moves too, because its
   Mechs were Enhanced's picture's column when it was saved. This is
   wider than the relief's move, which asked only that the rules not be
   Classic's. Both ask whether the career stood on the column that moved.
3. **These keep what they stored:**
   - a presentation with any other setting moved (Custom when it was
     saved, for example the view's pitch level), since its player had left
     the column;
   - a Classic presentation, whose column is the archive's;
   - anything saved at version 51 or later, where the archive's under an
     otherwise Enhanced picture could only have been chosen.

   A save older than version 9 stored nothing and already took its
   preset's column.
4. **A recording is not moved.** `decode_ruleset` reads a recording as
   stored, and a recording made before version 9 replays with the
   archive's (unchanged from B13). The Mech models are drawing only, so
   no replay's checkpoint depends on them.
5. **Nothing new is stored.** The moved career is written at the current
   version with version 9's byte as 1 the next time it is saved. The
   fixture's fingerprint does not move.

## 2. The remade Mechs found beside the executable

1. **`remake::root`'s order:**
   1. `MERCS_REMAKE` where set and not empty (the review launcher's
      `-MechRoot`), taken as given;
   2. otherwise **`remake`** beside the running executable
      (`remake::BESIDE_EXE`), where it is a folder;
   3. otherwise the build tree's `assets/remake`, baked in at compile time.
2. **The folder's layout is the repository's**: `remake/<chassis>/` as
   `assets/remake/<chassis>/`, with `schemes.json`, `digits.png` and
   `visors.json` (the coatings) beside the chassis folders, 51 MB today.
   Copying `assets/remake` beside the exe as `remake` is the whole step. It sits
   beside `texture-cache-bc7`, the shipped textures' folder (ADR 0047,
   *Read first from the shipped cache*).
3. **It says which, once.** The first call logs one of these, and logs
   again only if the answer changes:
   - `remake: packages from MERCS_REMAKE, <path>`
   - `remake: packages from beside the executable, <path>`
   - `remake: packages from the build tree, <path> (MERCS_REMAKE unset, no <exe dir>\remake)`
   - `remake: no packages found (MERCS_REMAKE unset, no <exe dir>\remake, the build tree's <path> gone): every chassis draws the archive's`

   Each chassis's own line follows as before.
4. **An empty `MERCS_REMAKE` counts as unset.** Before this change it
   named the working directory.
5. **A normal build is unchanged.** Cargo's `target/<profile>/` holds no
   `remake` folder, so a build in its tree and the launcher's flights
   (`MERCS_REMAKE` set) find what they found before.

## Consequences

- The owner's two Enhanced careers saved at versions 10 and 11 load as
  Enhanced with the remade Mechs. Any Enhanced career saved by a build from
  before B13 (stage 9) does the same. A deliberately Custom one does not.
- A build copied elsewhere with `assets/remake` beside it as `remake` draws
  the remade Mechs and the Catapult's cockpit with no launcher and no
  source tree. Without the folder it draws the archive's and says why.
- The shell's rooms (`MERCS_SHELL_ASSETS`, the build tree's
  `assets/shell-environments`) are still found only through the build tree.
  The same step for them is not built (a question for him). *Built by B15:
  see the amendment.*

## Amendment, 2026-10-25 (wave 5's B15, no `RULE` byte): everything the exe reads travels with it

His Q18 of stage 10, on a copied build that found the remade Mechs beside
it but the shell's rooms only through the source tree or
`MERCS_SHELL_ASSETS`: "We'll want to bundle the shell's rooms assets
properly. they're required by the exe." **Decided then:** a copied build
carries the shell's rooms as it carries the remade Mechs, found beside the
exe, and the build's packaging copies them there.

**The census, before building.** Every run-time path the client takes from
the source tree was found by grepping the crates for `CARGO_MANIFEST_DIR`,
`env!(`, `concat!(` and relative `assets/`, `imports/` and `tools/` paths,
and reading each hit for whether a player's run reaches it. Then the base
build (`305fb34b`) was copied alone to an empty folder outside every
worktree, with its tree's folders and its built media helper renamed away,
and started with only `MERCS_PRJ` set (`tools/check-client-package.ps1`):

| What | Tree folder | Lever | Size | The copied exe without the tree |
|---|---|---|---|---|
| The remade Mechs (B14) | `assets/remake` | `MERCS_REMAKE` | 50.5 MiB | `remake: no packages found ...`: every Mech and the cockpit the archive's |
| The shell's rooms | each room's `runtime` in `assets/shell-environments` | `MERCS_SHELL_ASSETS` | 1,480.7 MiB of 1.6 GB | `Shell scene spaceport: <tree>\assets/shell-environments\spaceport\runtime\scene.json: The system cannot find the path specified`: the shell falls back to its flat presentation (the review stops at its first screen) |
| The shell's music | `assets/shell-music` | `MERCS_SHELL_MUSIC` | 22.7 MiB | silent: `no music in <tree>\assets/shell-music` |
| The remade mission soundtrack | `assets/soundtrack` | `MERCS_MISSION_MUSIC` | 61.5 MiB | silent: `music: wol1scn1 remade track 11 is not in <tree>\assets/soundtrack` |
| The project's own sounds: the thunder and the tree fall (moved from `assets/thunder` in item 10) | `assets/sounds` | `MERCS_SOUNDS` (was `MERCS_THUNDER_SOUNDS`) | 2.0 MiB | `thunder: none: the sounds could not be read from ...` |
| The remade world packages | `imports/remake/world/packages` | `MERCS_WORLD_ASSETS_DIR` | 528.2 MiB (stage 12b's three roots) | read only under `MERCS_WORLD_ASSETS=remade`; a worktree has no `imports`, so the launcher always names the roots |
| The media helper (ADR 0026) | the build's `OUT_DIR` | `MERCS_SMACKER_HELPER` | 0.1 MiB | already found beside the exe first; without it the takeoff movie does not play |
| The shipped textures (ADR 0047) | none | `MERCS_TEXTURE_COMPRESSION_SHIPPED` | 885.3 MiB (p11's) | already found only beside the exe |

Nothing else a run reads comes from the tree: the shaders, fonts, the
title's planes and the HUD's and pad's art are compiled in
(`include_bytes!`, `include_str!`); the original's files come from the
player's install (`MERCS_PRJ`, and its `SMK` folder for the movies); saves
live in `%APPDATA%` and the caches in `%LOCALAPPDATA%`; the OpenXR loader is
SteamVR's or beside the exe. The other `CARGO_MANIFEST_DIR` uses are tests
and review tools (the `--selftest-shell-*` reviews' `out/` folders, the
replay tests' `tools/perf/standard-run`).

**The rule.** `crates/mercs-client/src/bundled.rs` names each folder once
and finds it in section 2's order: (1) its lever where set and not empty,
taken as given; (2) a folder of its name beside the running executable;
(3) the build tree's, baked in at compile time. `remake::root` asks the same
function and keeps its lines (section 2.3); its build tree's path no longer
shows `..`. Each other folder logs once, and again only if the answer
changes:
- `bundled: <what> from <LEVER>, <path>`
- `bundled: <what> from beside the executable, <path>`
- `bundled: <what> from the build tree, <path> (<LEVER> unset, no <exe dir>\<folder>)`
- `bundled: <what> not found (<LEVER> unset, no <exe dir>\<folder>, the build tree's <path> gone)`

| Beside the exe | What | Lever over it |
|---|---|---|
| `remake/` | the remade Mechs (section 2) | `MERCS_REMAKE` |
| `shell-environments/<room>/runtime/` | the shell's rooms, each its exact authored package | `MERCS_SHELL_ASSETS` |
| `shell-music/` | the shell's music (ADR 0030) | `MERCS_SHELL_MUSIC` |
| `soundtrack/` | the remade mission soundtrack | `MERCS_MISSION_MUSIC` |
| `sounds/` | the project's own sounds: the thunder and the tree fall (`thunder/` until item 10) | `MERCS_SOUNDS` |
| `world-packages/` | the remade world (ADR 0049): one package root, or `NN-<name>/` roots read in their names' order, as the lever's list would be | `MERCS_WORLD_ASSETS_DIR` |
| `texture-cache-bc7/` | the shipped maps (ADR 0047, unchanged) | `MERCS_TEXTURE_COMPRESSION_SHIPPED` |
| `mercs-smacker.exe` | the media helper (ADR 0026, unchanged) | `MERCS_SMACKER_HELPER` |

The world is drawn remade only under `MERCS_WORLD_ASSETS=remade`, and the
shipped maps read only under `MERCS_TEXTURES=remade`, as before. A build in
its tree is unchanged: Cargo's `target/release` holds none of these folders,
and the launcher names the Mechs and the world roots by lever.

**The packaging.** `tools/package-client.ps1 -Output <new folder> -Target
<target dir> [-Exe <a renamed copy>] [-ShippedTextures <bake>] [-WorldRoots
'<root>;...']` copies the exe, the media helper it was built with (its path
is baked into the exe), every folder above from its tree, the shipped maps
and the world roots given, `licences/` (libsmacker's source and licence as
ADR 0026 packages them, libopus's licence), and `package.json` (what came
from where, file counts and bytes). It refuses an archive, movie or save.
Stage 12b's flight set comes to 887 files, 3,074.5 MiB.
`tools/check-client-package.ps1` starts the packaged exe with only the
archive set: the shell's deployment review (every screen docked and
deployed, so the four rooms load through the shell's own loader, and the
takeoff movie plays through the helper), the shell's music, and a self-test
of `wol1scn1` (rain) and `sig2scn1` (the remade canyon) with the shipped
maps and the remade world on. It fails when any folder came from anywhere
but beside the exe.

**Shown.** The same check of the base exe copied alone failed 13 of 21
checks (the lines in the table). The packaged folder from the head, with
the tree's folders and the built helper renamed away, passed all 33:
every folder from beside the executable, all four rooms drawn, the takeoff
movie played, the shell's music in each room, the Catapult and its cockpit
from their packages, both missions' remade tracks, the thunder, 58 of
sig2scn1's 67 maps from the shipped folder and 93 of its blocks remade.
Without `mercs-smacker.exe` beside it, the same package's takeoff movie
did not play (`Native video helper unavailable: The system cannot find the
file specified`), the rest as before.

## Related

[ADR 0019](0019-the-ruleset-switch.md) (version 51's paragraph),
[ADR 0043](0043-remade-mechs.md), [ADR 0048](0048-ground-relief.md) (the
relief's move on load), [ADR 0047](0047-remade-textures.md) (the shipped
folder beside the executable), [ADR
0071](0071-enhanced-flies-the-remade-mechs-and-the-thermal-glow-at-1-5.md).
