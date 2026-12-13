# ADR 0251: A net game collides with the remade sheets its server was started with, and the handshake names them

- Status: **Built, both sides**, 2026-12-08: the server's on branch `fleet/wr7-net-server`, the client's
  (section 5) on `fleet/wr8-net-client`, which carries both and merges with them (the owner's word on
  checklist 6, D19: "With the client's half"). **Unflown.** **Protocol 27**, unchanged by the client's
  half; no `RULE` version, no save fixture (a net game records no flight, and no campaign scene moves).
  **Nothing is a default**: with no folder named at the server's start, a net game is played on the
  archive's sheets exactly as before, on every client.
- The owner's word (flight checklist 4, D15, on how a net game should get remade terrain). The
  recommendation put to him was option (b) of the survey (`notes\wr5-survey-net.md`, section 4): **the
  server loads the packages from a folder named at its start, and the handshake carries their digest;
  BAS1 to BAS3 first**. His answer: **"Agree with recommendation."**
- Related: [ADR 0198](0198-the-mercnet-maps-join-the-world.md) (the MercNet maps' ground; its *Not yet:
  the uplift* named this as the uplift's first question); [ADR 0049](0049-world-assets-remade.md) section
  7 (a remade sheet's collision, `mercs_app::sheet_collision`); [ADR 0112](0112-the-network-layer.md) (the
  server simulates, the client predicts).

## Context

A remade terrain sheet's collision is simulation: under the ground relief rule a single-player flight
collides with the package's triangles in the original sheet's place (`sheet_collision::for_flight`), and
a recording pins the set by each sheet's collision digest. A net game could not: the reader of a package
(`world_assets::read_package`, glTF) lived in the client, the server held no packages, and the handshake's
package list (`PackageHash`, `ServerWelcome::packages`, `ClientReady::packages`,
`HandshakeTerms::check_ready`, `RefuseReason::Packages`) was a stub the server filled with nothing and the
client echoed back unread. Every net game collided with the archive's sheets.

## Decision

### 1. One reader of a package's triangles, in the session

The geometry half of the reader moved out of the client into `mercs_session::sheet_package` (the session
already has `serde_json` and `mercs-app`, and the server depends on it; the server's own dependencies, ADR
0154's list, do not change): the glb chunks and accessors, the root's and the blocks' checks, each triangle
primitive's positions and its triangles with area (`geometry_of`), the corners in the package's order and
winding (`corners`, `triangles_of`), the package's seat (`seat_of`), where packages are found
(`found_dirs`). **The client reads through it**: `read_package` takes the geometry from `geometry_of` and
adds only what it draws by (materials, texels, normals, wall tops, levels of detail), and
`sheet_collision::triangles_of` flattens through `corners`. So a server and a client cannot disagree about a
package's triangles. A server reads with `read_sheet` / `read_sheets`: `remake.json`'s role and seat and
`model.glb`'s geometry, no image, no texel, no normal, no level of detail.

### 2. The folder named at the server's start

`mercs-server --packages <folder>[;<folder>...]`, else `MERCS_SERVER_PACKAGES` (beside `MERCS_PRJ`; not the
client's single-player `MERCS_WORLD_ASSETS_DIR`, which a client's server window would otherwise inherit).
A folder is a package or holds packages one level down, as the client's roots are read; the first package of
a `POLY` and key wins.

After the match's assembly (a MercNet map's or a scene's) and before the relief is warmed, the server
installs (`mercs_session::net_sheets::install_sheets`), for each of the map's sheets a package pairs with
by `POLY` and geometry key, the package's triangles: the same `place` and `install_into` a single-player
flight uses, chunked at `CHUNK_TRIANGLES` (4,096), each package seated by its own seat (no machine's
`MERCS_SHEET_SEAT` moves a match). It logs a line per sheet the map places (remade at how many placements,
how many triangles, its collision digest; or "no package pairs; the archive's") and per package the map does
not place. Nothing is installed under rules with no ground relief (Classic's) or a Classic look, the two
refusals the single-player client already makes.

**With no folder named nothing is read, said or installed**, and the welcome names no package: the match is
the archive's, to the bit (*Checked*).

### 3. What the welcome names, and what is hashed

One `PackageHash` per sheet installed (`PackageHash::of_sheet`, `mercs-net`): name `<POLY>-<geometry key>`,
hash SHA-256 over the domain `openmercs-net-sheet/1`, the `POLY`, the key, the sheet's collision digest
(`geometry_key::collision_digest` over every block's triangles as the session's reader reads them, the
digest a recording pins), the seat its placements were moved to (none where none moved) and the triangles a
chunk holds. **That is what the simulation reads and nothing it only draws**: two packages that collide
alike agree whatever their images, texels, normals or levels of detail; two that differ in one corner's bits,
the seat or the chunking do not, and `check_ready` refuses the client with `RefuseReason::Packages`, naming
the sheet. A map places 6 to 44 sheets, under `MAX_PACKAGES` (64); a start that would name more is refused.

### 4. Protocol 27

No message layout changes; the welcome's list is now filled and must be honoured. A client before 27
echoes any list and predicts over the archive's sheets, and a server before 27 sends none; each is refused
at the hello by the version (`RefuseReason::Protocol`), as every bump is.

### 5. The client's half

**The ready names what the client installed, never an echo.** A client welcomed to a match whose welcome
names sheets reads its own package folders (`world_assets::roots()`: `MERCS_WORLD_ASSETS_DIR`, else the
bundled `world-packages`, as single player finds them) with the server's reader (`read_sheets`: each seated
by its own seat, the first of a `POLY` and key), keeps the sheets the welcome names by `<POLY>-<key>`,
installs them in the prediction's copy of the match by the server's own `install_sheets`, and names each
one installed by `of_sheet` in its `ClientReady`. One function does it for the windowed client and for
`mercs-bot --predict` (`mercs_server::launch::join_sheets`; the bot takes `--packages <folder>[;...]` of
its own, with `--predict`). **A welcome that names none installs nothing and reads nothing**, whatever the
client holds or its levers say: a server with no folder, and every co-op lobby (whose terms name none).

**A client without the server's take says so before its ready**, and leaves. Its notice, "Could not join
the match": "The match uses remade packages your copy does not have or that differ.", then "Not found
here: TL1SIGCB (fac2a2e1…), ..." or "Found here, but not the server's take: ...", the folders searched
and the lever, and "Name the host's packages folder first in MERCS_WORLD_ASSETS_DIR, or ask the host to
start the server without --packages." A client that sent a wrong list anyway (a bot) is refused by the
server's `check_ready`, `RefuseReason::Packages`, naming the sheet.

**The presentation copy collides with and draws the welcome's set alone.** Its build is pinned to the
prediction's records (`sheet_collision::pin`, as a replay pins its recording's), and the world assets are
told the net game's set (`world_assets::net_sheets`): `chosen()` is remade only for a non-empty set,
whatever `MERCS_WORLD_ASSETS` says, the sheets drawn are the ones collided with (the policy is
`relief`, whatever `MERCS_WORLD_ASSETS_SHEETS` says) and no remade structure is drawn. A flight that is not
a net game clears it. So `MERCS_WORLD_ASSETS=remade` on a client no longer makes its copy collide or draw
remade while server and prediction do not (the survey's item 1); with an empty welcome a client draws the
archive's world as a net game did by default before.

## BAS1 to BAS3

The launcher flies sig2scn1 with `world-remake-2\sig2-anew\lods-2\packages` (`Fly-Fleet.ps1`'s roots; no
root before it holds a `TL1SIG*` package): nine packages, `TL1SIGCA` to `CH` and `TL1WHAMO`. BAS1 to BAS3
place six of them, at sig2's places, and a server on each with that folder installs all six, read and
installed in 0.5 s:

| sheet | triangles | collision digest (first 16) |
|---|---|---|
| `TL1SIGCB` | 104,046 | `c9d621768a5565e3` |
| `TL1SIGCC` | 23,559 | `2ba746f31174e9da` |
| `TL1SIGCD` | 52,982 | `155cd312fc833704` |
| `TL1SIGCE` | 62,808 | `4c4185519d2b393c` |
| `TL1SIGCF` | 115,474 | `a85342fdf04769ad` |
| `TL1SIGCH` | 78,442 | `8205a4fa03134652` |

Six placements: the archive's 954 triangles out of the support and the scenery, 437,311 remade in, in
136 targets of at most 3,926 triangles. **Each digest is the one a single-player flight of sig2scn1 on
the flown build collides with**, bit for bit. `TL1SIGCA`, `CG` and `TL1WHAMO` are read and placed
nowhere, and the log says so. A probe on the walls' tableland, (2271.2, -1136.8) m: the package's surface
188.57 m up, where the archive has no surface within the support's band (a Mech there falls to the
floor); a Mech stood on it is still at 188.57 m two seconds later.

## Checked

All in release, on this branch (`3e4c69b65`, `d35904abb`).

- **Single player unchanged**: the client's whole suite, 1,909 passed, 0 failed; the 11 replays matched at
  every checkpoint and the soak's fingerprint is `0x59a0704d2ca632d2` (`fleet-checks2.sh ... sp`); a
  self-test of sig2scn1 as the launcher flies it (remade sheets) has the fingerprint `0xe19af3142c2a2b0e`
  on the flown build `wr6-1-b469ecce` and on this branch's client, with the nine sheets' collision
  digests and the drawn faces (787,116 in place of 2,467) equal.
- **No folder unchanged**: the archive test `mercnet_sheets` (BAS1 to BAS3, no `--packages`: the welcome
  names nothing and the scenery's collision is the assembly's to the bit); the whole `mercs-server` suite with the archive (`fleet-checks2.sh ... server`), exit 0, 137 passed, 0 failed.
- **The handshake**: `msg.rs`'s handshake test (the same collision agrees; another corner's digest,
  another seat or another chunk does not, and `check_ready` refuses with `Packages`, naming the sheet);
  the reader's unit test (`sheet_package`); the option census (`launch`, 40 options).
- **BAS1 to BAS3**: `mercnet_sheets` (above); a headless match of a minute on each (loopback, two
  `mercs-bot --predict`, `--end-after 60`) ran to its end, the bots welcomed, the mean step 0.10 to 0.16
  ms against 0.09 ms with no folder. FRE3 and FAL1 with the same folder install nothing and say so for
  each sheet.
- `cargo clippy --release --workspace --all-targets -- -D warnings`: clean.

- **The client's half** (`fleet/wr8-net-client`, `636c10a15`, after the session's branch was merged in):
  the loopback test `a_client_joins_with_the_servers_sheets_and_is_refused_with_another_take`
  (`mercnet_sheets`, 127.0.0.1, BAS1, a server and a `mercs-bot --predict`): (1) sig2's folder on both:
  welcomed, the ready names the welcome's six sheets hash for hash, and the client's copy's support at
  the probe (2271.2, -1136.8) m is 188.57 m, the server's to the bit, the archive's 0.00 m; (2) the
  earlier take on the client (`l12\lods-sig2-20261021\packages`: the same `POLY`s and keys, other
  triangles, no seat): refused, `Packages`, `TL1SIGCB-fac2a2e1...`; (3) no folder on the server:
  welcomed with an empty list, nothing read or installed, the copy's collision the archive's to the bit.
  Two matches of a minute on BAS1 (sig2's folder on the server and on two `mercs-bot --predict
  --packages` each): every bot installed the six, 0 corrections in 1,771 to 1,821 states compared
  (the bots stand idle: the walls' surface itself is the test's). The client's whole suite, 1,892
  passed, 0 failed; 11 of 11 replays and the soak `0x59a0704d2ca632d2`; a self-test of sig2scn1 as
  flown, fingerprint `0xe19af3142c2a2b0e`, the flown build's, the nine sheets' digests equal.

## What waits

- **A flight**: the owner's, on BAS1 with sig2's folder on the server and the client (*the checklist line*
  in `notes\wr8-net-client.md`); the lever for before is the server started without `--packages`.
- The bots' matches agreed with the server, but they stand idle and never climb the walls: no bot flight
  walks the remade surface.
- **BAS4, FRE3, FRE5, FRE7 and FRE8** share sheets with campaign scenes (wol, sig1, out1, dou1, sol): their
  packages pair the same way, but no map's markers and spawns were checked over them.
- **FAL1, FRE2, FREA and FREB** place sheets no campaign scene has: they need the exporter's input changed
  first and recipes of their own; with a folder named they keep the archive's sheets and the log says so.
- The cost to a server of 400,000 more collision triangles a map, in memory and tick, was not measured
  beyond the one-minute matches above.
