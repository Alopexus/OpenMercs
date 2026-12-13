# The loadable scenes

Status: **the loadable set and every figure below are measured by this
project's own readers over the shipped archive; what the campaign calls each
family of scenes is not recovered here**

Measured against `MW2.PRJ` SHA-256
`1F4410C0B80F5AB62BFF64F1919B44E9123D8822365C4E77FD0D10A7FA178985`
(51,841,737 bytes) and `SKYGND.PAR` SHA-256
`D5BE35E065DD70D755661573FD8C351FB3912D39B5CAA0DFDE7BFF032E71A9F1`, both
opened read-only. No original content is reproduced; resource symbols, counts
and measurements only. Every number here regenerates from one test run, which
the last section describes.

## What makes a scene loadable

A name is not the test. `mercs_assets::mission_runtime::mission_scenes` calls a
BWD resource a candidate mission when it carries a `STAR` chunk, because that
chunk is what declares the teams and their formations. Of the 2,569 BWD
resources in the archive, **108 carry one**, and those 108 are the whole
loadable set.

The client takes one of those names as its first bare argument. With no
argument it walks the same list and flies the first that assembles.

```powershell
$env:MERCS_PRJ = "...\MW2.PRJ"
cargo run -p mercs-client --release -- lut4scn1
```

The diagnostic tests take the same names through `MERCS_SCENE`.

Naming a scene loads its closure: `bwd_graph::build` follows the includes from
the scene root and pulls in everything reachable. Closures here run from 11
resources (every `mis` scene) to 73 (`wol1scn1`).

## What a closure holds

Every closure is built the same way, and the roles below are read from the
chunk families each resource carries rather than from its name. The name
patterns are an authoring convention that happens to agree with the chunks in
all 108 cases; the loader never reads them.

| Name pattern | Resources | Chunks | Role |
| --- | ---: | --- | --- |
| `*scn1` | 108 | `INCL`, `MUSI`, `CAMO`, `STAR`, `MTBL` | The scene root. Includes, music selection, the camouflage table, the team/formation table, and the mission tables that hold the objectives. Four roots carry no `MUSI` |
| `*plt1` | 68 | `PLNT`, `CLIM`, `LITE`, `INIT`, `VIEW`, `HRZM`, `HTXT`, `LTBL`, `INCL` | Per-map environment settings, specified in [bwd-environment-records.md](formats/bwd-environment-records.md). It also includes the palette, the image registry and the skydome |
| `*map1` | 68 | `BMPJ`, `BMID`, `BSEC`, `CAMO` | The image registry the world's faces bind against |
| `*wld1` | 67 | `INCL`, sometimes `BLKX` | A bare include list naming the areas. This is what makes "which resources are the world" answerable |
| `*are*` | 168 | `BLK.`, `OBJ.`, `GT..`, `PTBL`, `TSK.`, `MON.`, `ENDB` | The placed geometry. `GT\0\0` records are the destructible contacts the mission stands up as statics |
| `*ens*` | 266 | `GPS.` | Spawn records. These sit under opposing groups |
| `*usr*` | 41 | `GPS.` | Spawn records under player-aligned groups |
| `*st01`…`*stN1` | 392 | `NAVP` | The objective target points each star's records bind to |
| `*nav*`, `*goe*`, `*gou*`, `*lve*` | 511 | `NAVP` | Navigation markers and further objective points |
| `*brf1`, `*dbff`, `*dbfs` | 204 | `ORDR` | Briefing and the two debrief branches |
| `*brf2` | 67 | `SDSC`, `SUPS` | The briefing family this project reads as a bounded negative; see the environment-records document |
| `*scri` | 9 | `SCRG`, `OBJ.`, `TSK.` | A scripted block, in the `sol` and `wol` families only |

Six scenes place another mission's areas rather than authoring their own:
`bet3scn1` and `bet5scn1` both stand on `bet2are1` and `bet2are4`, `bet4scn1`
borrows `bet1are2`, `lut5scn1` reuses all three of `lut2`'s areas, `mcc7scn1`
reuses four of `mcc4`'s, and `spa2scn1` places `spa1star`. 182 distinct
resources cover the 66 worlds, 165 of them named `*are*` and the rest carrying
suffixes of their own.

## Three kinds of scene

The 108 split cleanly by what they put in the world, and the split matters more
than the family prefixes do.

- **68 assemble terrain.** These are the missions with a map to stand on.
  Until 2026-09-23 this read 66 and counted `sig3scn1` and `sig4scn1` as
  backdrop only; that was the world assembler misclassifying their areas.
  See *The `sig` canyon scenes* below.
- **40 assemble no world at all.** The whole `mis0`–`mis9` family. See below.

Across all 108: 572 actors placed from 70 distinct chassis, 1,469 static
contacts, 1,064 navigation markers, 533 stars and 3,231 objective records.

That 533 is worth pausing on. `mercs_sim::mission::kind::BOOTSTRAP` was
documented from the disassembly as "533 shipped records", one per star, and
the star count reached from these 108 scene closures lands on the same number.
The other kind counts match the recovered figures exactly too: 219, 190 and 48
for the three timed orders, 158 protect records, 8 actor-position records. So
the loadable set is not a sample of the archive's missions. It reaches all of
them.

## Reading the tables

- **Distances are metres**, converted at the 100 units per metre that
  `mercs_sim::audio::UNITS_PER_METRE` fixes. Span is the larger of the X and Z
  extents of the solid world geometry, so it measures the authored map, not the
  ground quad, which is unbounded.
- **Triangles** are the solid world only. The backdrop is counted apart. Three
  skydomes are authored and the count identifies which: 38 triangles for
  `skydome` in 57 scenes, 40 for `skydomf` in the five `wol` scenes, 14 for
  `skydom1` in `spa1scn1` and `spa2scn1`. `spa3scn1` has no backdrop at all.
- **Actors** are the spawns the assembler placed. Where every one belongs to
  raw actor class 1 the column is a plain count; otherwise it breaks the mix
  out, `c3` being buildings, SAM sites and turrets, `c4` the tracked-vehicle
  names, and `c2`, `c5` and `c8` the aircraft and DropShip names. These are
  callback families rather than public labels, and class 1 holds a few
  non-Mechs; [non-mech-movement-classes.md](behavior/non-mech-movement-classes.md)
  has the full assignment.
- **Statics** are the `GT\0\0` contacts placed, **Nav** the navigation markers,
  **Stars** the `MTBL` groups, and **Objectives** the records across them.
- **A world resource listed twice is placed twice.** The legacy loader ingests
  a closure depth-first without de-duplication, so a resource reached by two
  paths is opened and processed again, and `bwd_graph` reproduces that. All 108
  closures repeat some resource; three repeat a *world* resource, and the
  geometry lands once per open: `med1are8` four times in `med1scn1`,
  `rec1are2` four times in `rec1scn1`, `spa1star` twice in `spa1scn1`. The
  triangle counts include every copy, which is what the original draws.
- **Sky** is the mission's `sky` key from `SKYGND.PAR`. 68 scenes have a
  record and all 68 author a sky; the 40 without one are drawn against black,
  which is what the original does with a missing record.

## The 66 scenes with terrain

| Scene | World resources | Triangles | Span | Sky | Actors | Statics | Nav | Stars | Objectives |
| --- | --- | ---: | ---: | --- | ---: | ---: | ---: | ---: | ---: |
| `bet1scn1` | `bet1are1` `bet1are2` | 4,622 | 1,520 m | #4040FF | 7 (4&nbsp;c1, 2&nbsp;c4, 1&nbsp;c5) | 20 | 15 | 6 | 36 |
| `bet2scn1` | `bet2are1` `bet2are2` `bet2are3` `bet2are4` + `bet2star` (points only) | 5,190 | 1,520 m | #00000F | 9 (2&nbsp;c1, 6&nbsp;c4, 1&nbsp;c5) | 4 | 14 | 6 | 33 |
| `bet3scn1` | `bet2are1` `bet2are4` | 4,460 | 1,520 m | #4040FF | 8 (5&nbsp;c1, 3&nbsp;c4) | 0 | 16 | 8 | 39 |
| `bet4scn1` | `bet4are1` `bet4are2` `bet1are2` + `bet4star` (points only) | 4,936 | 1,520 m | #00000F | 8 (2&nbsp;c1, 2&nbsp;c3, 4&nbsp;c4) | 22 | 10 | 5 | 26 |
| `bet5scn1` | `bet2are1` `bet2are4` | 4,460 | 1,520 m | #4040FF | 11 (5&nbsp;c1, 3&nbsp;c4, 3&nbsp;c5) | 0 | 13 | 7 | 31 |
| `big1scn1` | `big1are1` `big1are2` | 3,316 | 948 m | #4040FF | 7 (4&nbsp;c1, 3&nbsp;c8) | 30 | 21 | 7 | 32 |
| `buz1scn1` | `buz1are1` `buz1are2` `buz1are3` `buz1are4` `buz1are5` `buz1are6` `buz1are7` `buz1are8` | 4,047 | 1,948 m | #4040FF | 5 (1&nbsp;c1, 4&nbsp;c2) | 22 | 9 | 5 | 63 |
| `dom1scn1` | `dom1are1` `dom1are2` `dom1are3` + `dom1star` (points only) | 4,792 | 2,798 m | #4040FF | 8 | 8 | 15 | 7 | 87 |
| `dou1scn1` | `dou1are1` `dou1are2` | 4,254 | 2,553 m | #4040FF | 5 | 86 | 9 | 7 | 27 |
| `dow2scn1` | `dow2are1` | 391 | 502 m | #4040FF | 6 (5&nbsp;c1, 1&nbsp;c8) | 2 | 11 | 6 | 30 |
| `gra1scn1` | `gra1are1` `gra1are2` `gra1are3` | 4,074 | 1,918 m | #FB712D | 9 (6&nbsp;c1, 3&nbsp;c4) | 44 | 10 | 5 | 34 |
| `gra2scn1` | `gra2are1` | 239 | 3,966 m | #070501 | 7 (6&nbsp;c1, 1&nbsp;c8) | 0 | 15 | 7 | 39 |
| `gra3scn1` | `gra3are1` `gra3are2` | 1,188 | 1,670 m | #FB712D | 6 | 2 | 12 | 4 | 31 |
| `gra4scn1` | `gra4are1` `gra4are2` | 1,222 | 3,966 m | #FB712D | 5 | 2 | 7 | 3 | 12 |
| `gra5scn1` | `gra5are1` `gra5are2` | 1,382 | 1,670 m | #070501 | 4 | 4 | 6 | 2 | 16 |
| `iva1scn1` | `iva1are1` `iva1are2` | 4,821 | 5,439 m | #4040FF | 11 (9&nbsp;c1, 2&nbsp;c3) | 45 | 24 | 5 | 57 |
| `iva2scn1` | `iva2are1` `iva2are2` `iva2are3` `iva2are4` | 3,368 | 2,811 m | #4040FF | 9 (7&nbsp;c1, 2&nbsp;c5) | 20 | 20 | 6 | 33 |
| `iva3scn1` | `iva3are1` | 1,833 | 5,593 m | #4040FF | 8 (7&nbsp;c1, 1&nbsp;c2) | 10 | 16 | 6 | 29 |
| `iva4scn1` | `iva4are1` `iva4are2` `iva4are3` `iva4are4` | 3,368 | 2,811 m | #4040FF | 9 (7&nbsp;c1, 2&nbsp;c5) | 20 | 20 | 6 | 27 |
| `iva5scn1` | `iva5are1` | 1,833 | 5,593 m | #4040FF | 10 (9&nbsp;c1, 1&nbsp;c2) | 10 | 16 | 6 | 27 |
| `lut1scn1` | `lut1are1` | 3,787 | 1,678 m | #4040FF | 17 | 0 | 18 | 12 | 51 |
| `lut2scn1` | `lut2are1` `lut2are2` `lut2are3` | 2,826 | 2,114 m | #4040FF | 8 | 7 | 15 | 6 | 30 |
| `lut3scn1` | `lut3are1` `lut3are2` | 2,740 | 4,635 m | #4040FF | 10 (7&nbsp;c1, 3&nbsp;c3) | 14 | 13 | 7 | 31 |
| `lut4scn1` | `lut4are1` `lut4are2` `lut4are3` | 4,602 | 4,635 m | #4040FF | 12 | 98 | 9 | 5 | 25 |
| `lut5scn1` | `lut2are1` `lut2are2` `lut2are3` | 2,826 | 2,114 m | #4040FF | 5 | 7 | 15 | 6 | 30 |
| `lut6scn1` | `lut6are1` `lut6are2` | 2,740 | 4,635 m | #4040FF | 9 (6&nbsp;c1, 3&nbsp;c3) | 14 | 13 | 7 | 31 |
| `mcc1scn1` | `mcc1are1` `mcc1are2` `mcc1are3` `mcc1are4` `mcc1are5` `mcc1are6` `mcc1smo1` | 9,291 | 2,942 m | #4040FF | 9 | 57 | 21 | 10 | 60 |
| `mcc2scn1` | `mcc2are1` `mcc2are2` `mcc2are3` `mcc2are4` + `mcc2star` (points only) | 1,960 | 6,002 m | #000014 | 12 (6&nbsp;c1, 6&nbsp;c3) | 18 | 19 | 7 | 47 |
| `mcc3scn1` | `mcc3are1` | 149 | 3,197 m | #4040FF | 10 (7&nbsp;c1, 3&nbsp;c3) | 0 | 15 | 6 | 32 |
| `mcc4scn1` | `mcc4are1` `mcc4are2` `mcc4are4` `mcc4are5` | 12,456 | 2,472 m | #4040FF | 12 (9&nbsp;c1, 1&nbsp;c3, 2&nbsp;c4) | 76 | 22 | 9 | 56 |
| `mcc5scn1` | `mcc5are1` `mcc5are2` `mcc5are4` | 12,254 | 2,942 m | #4040FF | 6 (4&nbsp;c1, 1&nbsp;c2, 1&nbsp;c4) | 72 | 19 | 7 | 24 |
| `mcc6scn1` | `mcc6are1` | 149 | 3,197 m | #4040FF | 10 (7&nbsp;c1, 3&nbsp;c4) | 0 | 15 | 6 | 27 |
| `mcc7scn1` | `mcc4are1` `mcc4are2` `mcc4are4` `mcc4are5` | 12,456 | 2,472 m | #4040FF | 13 (8&nbsp;c1, 1&nbsp;c3, 4&nbsp;c4) | 76 | 21 | 9 | 53 |
| `med1scn1` | `med1are1` `med1are2` `med1are3` `med1are4` `med1are5` `med1are6` `med1are7` `med1are8` `med1are8` `med1are8` `med1are8` | 6,896 | 6,106 m | #4040FF | 6 | 44 | 7 | 3 | 28 |
| `mou1scn1` | `mou1are1` | 1,871 | 2,728 m | #4040FF | 6 | 12 | 6 | 5 | 28 |
| `myb1scn1` | `myb1are1` | 3,930 | 3,298 m | #4040FF | 6 | 0 | 17 | 4 | 31 |
| `out1scn1` | `out1are1` `out1are2` `out1are3` `out1are4` `out1are5` `out1are6` + `out1star` (points only) | 20,506 | 5,696 m | #4040FF | 10 | 61 | 18 | 5 | 42 |
| `out2scn1` | `out2are1` `out2are5` `out2are6` | 16,135 | 5,696 m | #4040FF | 12 (8&nbsp;c1, 4&nbsp;c8) | 2 | 16 | 8 | 23 |
| `out3scn1` | `out3are1` `out3are3` `out3are5` | 16,135 | 5,696 m | #00000F | 11 (10&nbsp;c1, 1&nbsp;c3) | 2 | 11 | 6 | 26 |
| `out4scn1` | `out4are1` + `out4star` (points only) | 15,114 | 5,696 m | #4040FF | 5 (4&nbsp;c1, 1&nbsp;c3) | 0 | 12 | 4 | 18 |
| `rec1scn1` | `rec1are1` `rec1are2` `rec1are2` `rec1are2` `rec1are2` `rec1are3` `rec1are4` | 3,527 | 2,825 m | #4040FF | 10 | 25 | 13 | 10 | 47 |
| `rec2scn1` | `rec2are1` `rec2are2` `rec2are3` `rec2are4` `rec2are5` `rec2are6` + `rec2star` (points only) | 5,766 | 2,553 m | #4040FF | 5 | 10 | 5 | 3 | 17 |
| `rev1scn1` | `rev1are1` | 2,829 | 394 m | #4040FF | 6 (5&nbsp;c1, 1&nbsp;c2) | 26 | 7 | 3 | 12 |
| `rog1scn1` | `rog1are1` `rog1are2` | 5,850 | 2,658 m | #4040FF | 5 | 23 | 15 | 3 | 34 |
| `sig1scn1` | `sig1are1` `sig1are2` `sig1are3` | 5,700 | 6,642 m | #4040FF | 12 (10&nbsp;c1, 2&nbsp;c2) | 18 | 20 | 7 | 45 |
| `sig2scn1` | `sig2are1` `sig2are2` (see *The `sig` canyon scenes*) | 6,324 | 9,075 m | #4040FF | 12 (10&nbsp;c1, 2&nbsp;c3) | 64 | 19 | 9 | 45 |
| `sol1scn1` | `sol1are1` `sol1are2` `sol1are3` `sol1are4` `sol1scri` | 246 | 642 m | #4040FF | 4 | 0 | 4 | 4 | 17 |
| `sol2scn1` | `sol2are2` `sol2scri` | 182 | 1,145 m | #4040FF | 4 | 0 | 4 | 4 | 17 |
| `sol3scn1` | `sol3are1` `sol3scri` | 375 | 986 m | #00000F | 4 | 0 | 6 | 6 | 23 |
| `sol4scn1` | `sol4are1` `sol4are2` `sol4are3` `sol4are4` `sol4scri` | 608 | 856 m | #4040FF | 4 | 0 | 4 | 4 | 17 |
| `sol5scn1` | `sol5are1` | 471 | 986 m | #4040FF | 4 | 0 | 4 | 4 | 17 |
| `sol6scn1` | `sol6are1` | 471 | 986 m | #4040FF | 4 | 0 | 4 | 4 | 17 |
| `spa1scn1` | `spa1star` `spa1are1` `spa1are2` `spa1star` `spa1str2` `spa1str3` | 1,435 | 1,968 m | #000000 | 7 (1&nbsp;c1, 6&nbsp;c2) | 12 | 7 | 5 | 27 |
| `spa2scn1` | `spa1star` `spa2are1` `spa2are2` `spa2are3` `spa2are4` `spa2are5` `spa2star` `spa2str2` `spa2str3` | 2,650 | 1,968 m | #000000 | 6 (4&nbsp;c1, 2&nbsp;c2) | 18 | 8 | 5 | 26 |
| `spa3scn1` | `spa3are1` `spa3star` | 685 | 1,900 m | #000000 | 6 | 0 | 9 | 6 | 22 |
| `sur1scn1` | `sur1are1` `sur1are2` | 2,623 | 3,302 m | #4040FF | 8 (6&nbsp;c1, 2&nbsp;c5) | 16 | 7 | 5 | 23 |
| `tra1scn1` | `tra1are1` `tra1are2` | 3,520 | 3,721 m | #4040FF | 5 | 6 | 16 | 3 | 35 |
| `tra2scn1` | `tra2are1` `tra2are2` `tra2are3` `tra2are4` `tra2are5` | 4,744 | 3,721 m | #4040FF | 3 (2&nbsp;c1, 1&nbsp;c3) | 12 | 12 | 3 | 44 |
| `tra3scn1` | `tra3are1` `tra3are2` `tra3are3` `tra3are4` + `tra3star` (points only) | 5,045 | 2,433 m | #00000F | 3 | 14 | 13 | 3 | 45 |
| `tra4scn1` | `tra4are1` `tra4are2` | 3,317 | 2,433 m | #4040FF | 4 | 2 | 14 | 4 | 46 |
| `wol1scn1` | `wol1are1` `wol1are2` `wol1are3` `wol1are4` `wol1are5` `wol1scri` | 5,376 | 1,925 m | #615E3B | 11 (10&nbsp;c1, 1&nbsp;c8) | 27 | 32 | 7 | 52 |
| `wol2scn1` | `wol2are1` `wol2are2` `wol2scri` | 13,352 | 1,923 m | #615E3B | 10 (7&nbsp;c1, 1&nbsp;c3, 2&nbsp;c8) | 48 | 11 | 7 | 44 |
| `wol3scn1` | `wol3are1` `wol3are2` `wol3scri` | 6,302 | 1,999 m | #615E3B | 11 | 29 | 13 | 6 | 35 |
| `wol4scn1` | `wol4are1` `wol4are2` `wol4scri` | 13,352 | 1,923 m | #615E3B | 6 | 48 | 10 | 5 | 24 |
| `wol5scn1` | `wol5are1` `wol5are2` `wol5scri` | 13,864 | 2,103 m | #615E3B | 11 | 72 | 13 | 6 | 33 |
| `wou1scn1` | `wou1are1` | 2,101 | 2,848 m | #4040FF | 7 | 0 | 15 | 7 | 36 |

## The `sig` canyon scenes

**Corrected 2026-09-23.** `sig2are1`, `sig3are1` and `sig4are1` share a
canyon's landscape sheets (`tl1sigca` through `tl1sigcg`, node kind 5, flag
`0x800`), two of which reach about 590,000 units out. The world assembler
used to class any resource reaching past 500,000 as the backdrop, so these
three areas were re-centred on the camera with the sky dome: `sig3scn1` and
`sig4scn1` read as backdrop-only, and `sig2scn1`'s compound walls and
buildings slid along with the player. The original re-centres only the
object named `tl1skyd*` or `tl1star*` (`0x10073D2F`; `docs/formats/poly.md`,
*Which object is the backdrop*), and these are ground. `sig2scn1`'s row in
the table above is re-measured; the table has no row for the other two.

`sig4scn1` is one of the four scenes that authors a player Mech other than
the default, a `victor` on `vic00std`. `sig2scn1` is the **only scene in the
archive that seats an actor beside the player**, one wingman at formation
slot 1, which is why the client's lance work uses it.

## The 40 template scenes

`mis0`–`mis9`, each with `scn1` through `scn4`. None assembles any world
geometry. Each closure holds eleven resources: the scene root, `formatns`,
`userstar` and its `timbrwlf` chassis, a `misNstp0` point set, `randlve1` and
`randlve2`, one nav resource, and the shared shot and explosion effects. Every
one places exactly one actor, the player.

The structure is regular enough to read off the table. The archetype digit
picks the objective mix and the scene digit picks the size: `scnK` declares
`K+1` stars, of which one is the player's and `K` are opposing groups with no
members authored. Objectives scale with it, 14 to 16 records at `scn1` and 26
to 39 at `scn4`, and the deadline is 235 seconds in all forty.

So these are skeletons, and the pieces that fill them sit outside the archive.
The install root ships 18 loose BWD files that never appear in `MW2.PRJ`:
`randwld1`, whose include list names `bet1plt1`, `mis8are1`, `mis8are2`,
`randnav1` and `randnav2` alongside `en01star` and `en02star`; the five
`en0Nstar` spawn resources; `mis8are1/2` and `mis9are1/2`; a `ran0scn1` scene
root of its own; and a `userstar` that pairs the player with `catapult` rather
than the archive's `timbrwlf`. **This project's loader reads only the archive,
so none of those are loadable through it today**, and the forty templates
therefore assemble as the empty skeletons the table describes.

| Scene | Groups declared | Stars | Objectives | Mandatory | Visible |
| --- | ---: | ---: | ---: | ---: | ---: |
| `mis0scn1` | 2 | 2 | 16 | 3 | 5 |
| `mis0scn2` | 3 | 3 | 23 | 4 | 9 |
| `mis0scn3` | 4 | 4 | 30 | 5 | 13 |
| `mis0scn4` | 5 | 5 | 32 | 6 | 17 |
| `mis1scn1` | 2 | 2 | 14 | 3 | 5 |
| `mis1scn2` | 3 | 3 | 20 | 4 | 9 |
| `mis1scn3` | 4 | 4 | 26 | 5 | 13 |
| `mis1scn4` | 5 | 5 | 32 | 6 | 17 |
| `mis2scn1` | 2 | 2 | 15 | 3 | 5 |
| `mis2scn2` | 3 | 3 | 23 | 4 | 10 |
| `mis2scn3` | 4 | 4 | 31 | 5 | 15 |
| `mis2scn4` | 5 | 5 | 39 | 6 | 20 |
| `mis3scn1` | 2 | 2 | 16 | 3 | 5 |
| `mis3scn2` | 3 | 3 | 23 | 4 | 9 |
| `mis3scn3` | 4 | 4 | 30 | 5 | 13 |
| `mis3scn4` | 5 | 5 | 32 | 6 | 17 |
| `mis4scn1` | 2 | 2 | 14 | 3 | 5 |
| `mis4scn2` | 3 | 3 | 18 | 3 | 8 |
| `mis4scn3` | 4 | 4 | 22 | 3 | 11 |
| `mis4scn4` | 5 | 5 | 26 | 3 | 14 |
| `mis5scn1` | 2 | 2 | 15 | 3 | 5 |
| `mis5scn2` | 3 | 3 | 19 | 3 | 8 |
| `mis5scn3` | 4 | 4 | 23 | 3 | 11 |
| `mis5scn4` | 5 | 5 | 27 | 3 | 14 |
| `mis6scn1` | 2 | 2 | 16 | 3 | 5 |
| `mis6scn2` | 3 | 3 | 20 | 3 | 8 |
| `mis6scn3` | 4 | 4 | 24 | 3 | 11 |
| `mis6scn4` | 5 | 5 | 26 | 3 | 14 |
| `mis7scn1` | 2 | 2 | 16 | 3 | 5 |
| `mis7scn2` | 3 | 3 | 20 | 3 | 8 |
| `mis7scn3` | 4 | 4 | 24 | 3 | 11 |
| `mis7scn4` | 5 | 5 | 26 | 3 | 14 |
| `mis8scn1` | 2 | 2 | 14 | 3 | 5 |
| `mis8scn2` | 3 | 3 | 20 | 4 | 9 |
| `mis8scn3` | 4 | 4 | 26 | 5 | 13 |
| `mis8scn4` | 5 | 5 | 32 | 6 | 17 |
| `mis9scn1` | 2 | 2 | 15 | 3 | 5 |
| `mis9scn2` | 3 | 3 | 23 | 4 | 10 |
| `mis9scn3` | 4 | 4 | 31 | 5 | 15 |
| `mis9scn4` | 5 | 5 | 39 | 6 | 20 |

## Environment, per scene

The record comes from `SKYGND.PAR` beside the archive, keyed by the mission
prefix rather than the scene name, so the 40 template scenes have none. Fog
reads "off" where the record authors `0,0,0`, which is 21 of the 68. Sky scroll
is the `skyAnim` pair in units per tick, and only `buz1scn1` authors none.

| Scene | Sky | Fog | Ambient | Sky scroll | Ground tile |
| --- | --- | --- | --- | --- | ---: |
| `bet1scn1` | #4040FF | #C8C8C8 | #1E1E23 | 0.01, 0.05 | 15,000 |
| `bet2scn1` | #00000F | off | #00000A | 0.01, 0.05 | 15,000 |
| `bet3scn1` | #4040FF | #C8C8C8 | #1E1E23 | 0.01, 0.05 | 15,000 |
| `bet4scn1` | #00000F | off | #00000A | 0.01, 0.05 | 15,000 |
| `bet5scn1` | #4040FF | #C8C8C8 | #1E1E23 | 0.01, 0.05 | 15,000 |
| `big1scn1` | #4040FF | #C8C8C8 | #1E1E23 | 0.01, 0.05 | 15,000 |
| `buz1scn1` | #4040FF | off | #1E1E23 | still | 15,000 |
| `dom1scn1` | #4040FF | #C8C8C8 | #1E1E23 | 0.01, 0.05 | 15,000 |
| `dou1scn1` | #4040FF | #C8C8C8 | #1E1E23 | 0.01, 0.05 | 15,000 |
| `dow2scn1` | #4040FF | #C8C8C8 | #1E1E23 | 0.01, 0.05 | 7,000 |
| `gra1scn1` | #FB712D | off | #1E1E23 | 0.01, 0.05 | 15,000 |
| `gra2scn1` | #070501 | off | #000000 | 0.01, 0.05 | 15,000 |
| `gra3scn1` | #FB712D | off | #1E1E23 | 0.01, 0.05 | 15,000 |
| `gra4scn1` | #FB712D | off | #1E1E23 | 0.01, 0.05 | 15,000 |
| `gra5scn1` | #070501 | off | #000000 | 0.01, 0.05 | 15,000 |
| `iva1scn1` | #4040FF | #E6E6FF | #46465A | 0.01, 0.05 | 15,000 |
| `iva2scn1` | #4040FF | #E6E6FF | #46465A | 0.01, 0.05 | 15,000 |
| `iva3scn1` | #4040FF | #E6E6FF | #46465A | 0.01, 0.05 | 15,000 |
| `iva4scn1` | #4040FF | #E6E6FF | #46465A | 0.01, 0.05 | 15,000 |
| `iva5scn1` | #4040FF | #E6E6FF | #46465A | 0.01, 0.05 | 15,000 |
| `lut1scn1` | #4040FF | #323232 | #1E1E23 | 0.01, 0.05 | 15,000 |
| `lut2scn1` | #4040FF | #191919 | #1E1E23 | 0.01, 0.05 | 15,000 |
| `lut3scn1` | #4040FF | #280500 | #0F0A05 | 0.01, 0.05 | 15,000 |
| `lut4scn1` | #4040FF | #280500 | #0F0A05 | 0.01, 0.05 | 15,000 |
| `lut5scn1` | #4040FF | #323232 | #1E1E23 | 0.01, 0.05 | 15,000 |
| `lut6scn1` | #4040FF | #280500 | #0F0A05 | 0.01, 0.05 | 15,000 |
| `mcc1scn1` | #4040FF | #EAD5C1 | #1E1E28 | 0.01, 0.05 | 7,000 |
| `mcc2scn1` | #000014 | #00000A | #0A0A0A | 0.01, 0.05 | 7,000 |
| `mcc3scn1` | #4040FF | #86715D | #0A0A14 | 0.01, 0.05 | 7,000 |
| `mcc4scn1` | #4040FF | #86715D | #0A0A14 | 0.01, 0.05 | 7,000 |
| `mcc5scn1` | #4040FF | off | #323214 | 0.01, 0.05 | 7,000 |
| `mcc6scn1` | #4040FF | #86715D | #0A0A14 | 0.01, 0.05 | 7,000 |
| `mcc7scn1` | #4040FF | #86715D | #0A0A14 | 0.01, 0.05 | 7,000 |
| `med1scn1` | #4040FF | #C8C8C8 | #1E1E23 | 0.01, 0.05 | 15,000 |
| `mis0scn1` | — | off | — | still | — |
| `mis0scn2` | — | off | — | still | — |
| `mis0scn3` | — | off | — | still | — |
| `mis0scn4` | — | off | — | still | — |
| `mis1scn1` | — | off | — | still | — |
| `mis1scn2` | — | off | — | still | — |
| `mis1scn3` | — | off | — | still | — |
| `mis1scn4` | — | off | — | still | — |
| `mis2scn1` | — | off | — | still | — |
| `mis2scn2` | — | off | — | still | — |
| `mis2scn3` | — | off | — | still | — |
| `mis2scn4` | — | off | — | still | — |
| `mis3scn1` | — | off | — | still | — |
| `mis3scn2` | — | off | — | still | — |
| `mis3scn3` | — | off | — | still | — |
| `mis3scn4` | — | off | — | still | — |
| `mis4scn1` | — | off | — | still | — |
| `mis4scn2` | — | off | — | still | — |
| `mis4scn3` | — | off | — | still | — |
| `mis4scn4` | — | off | — | still | — |
| `mis5scn1` | — | off | — | still | — |
| `mis5scn2` | — | off | — | still | — |
| `mis5scn3` | — | off | — | still | — |
| `mis5scn4` | — | off | — | still | — |
| `mis6scn1` | — | off | — | still | — |
| `mis6scn2` | — | off | — | still | — |
| `mis6scn3` | — | off | — | still | — |
| `mis6scn4` | — | off | — | still | — |
| `mis7scn1` | — | off | — | still | — |
| `mis7scn2` | — | off | — | still | — |
| `mis7scn3` | — | off | — | still | — |
| `mis7scn4` | — | off | — | still | — |
| `mis8scn1` | — | off | — | still | — |
| `mis8scn2` | — | off | — | still | — |
| `mis8scn3` | — | off | — | still | — |
| `mis8scn4` | — | off | — | still | — |
| `mis9scn1` | — | off | — | still | — |
| `mis9scn2` | — | off | — | still | — |
| `mis9scn3` | — | off | — | still | — |
| `mis9scn4` | — | off | — | still | — |
| `mou1scn1` | #4040FF | #C8C8C8 | #1E1E23 | 0.01, 0.05 | 15,000 |
| `myb1scn1` | #4040FF | #C8C8C8 | #1E1E23 | 0.01, 0.05 | 15,000 |
| `out1scn1` | #4040FF | off | #1E1E23 | 0.01, 0.05 | 15,000 |
| `out2scn1` | #4040FF | off | #1E1E23 | 0.01, 0.05 | 15,000 |
| `out3scn1` | #00000F | off | #000000 | 0.01, 0.05 | 15,000 |
| `out4scn1` | #4040FF | off | #1E1E23 | 0.01, 0.05 | 15,000 |
| `rec1scn1` | #4040FF | #C8C8C8 | #1E1E23 | 0.01, 0.05 | 15,000 |
| `rec2scn1` | #4040FF | #C8C8C8 | #1E1E23 | 0.01, 0.05 | 15,000 |
| `rev1scn1` | #4040FF | #C8C8C8 | #1E1E23 | 0.01, 0.05 | 15,000 |
| `rog1scn1` | #4040FF | #C8C8C8 | #1E1E23 | 0.01, 0.05 | 15,000 |
| `sig1scn1` | #4040FF | #FAC896 | #323214 | 0.01, 0.05 | 15,000 |
| `sig2scn1` | #4040FF | #FAC896 | #323214 | 0.01, 0.05 | 15,000 |
| `sig3scn1` | #4040FF | #FAC896 | #323214 | 0.01, 0.05 | 15,000 |
| `sig4scn1` | #4040FF | #FAC896 | #323214 | 0.01, 0.05 | 15,000 |
| `sol1scn1` | #4040FF | #FF0000 | #1E1E23 | 0.01, 0.05 | 15,000 |
| `sol2scn1` | #4040FF | off | #1E1E23 | 0.01, 0.05 | 15,000 |
| `sol3scn1` | #00000F | off | #000000 | 0.01, 0.05 | 15,000 |
| `sol4scn1` | #4040FF | off | #1E1E23 | 0.01, 0.05 | 15,000 |
| `sol5scn1` | #4040FF | off | #1E1E23 | 0.01, 0.05 | 15,000 |
| `sol6scn1` | #4040FF | off | #1E1E23 | 0.01, 0.05 | 15,000 |
| `spa1scn1` | #000000 | off | #1E1E1E | 0.0, 0.0 | 15,000 |
| `spa2scn1` | #000000 | off | #1E1E1E | 0.0, 0.0 | 15,000 |
| `spa3scn1` | #000000 | #FFFFFF | #282832 | 0.01, 0.05 | 15,000 |
| `sur1scn1` | #4040FF | #C8C8C8 | #1E1E23 | 0.01, 0.05 | 15,000 |
| `tra1scn1` | #4040FF | #FAC896 | #323214 | 0.01, 0.05 | 15,000 |
| `tra2scn1` | #4040FF | #FAC896 | #323214 | 0.01, 0.05 | 15,000 |
| `tra3scn1` | #00000F | off | #00000A | 0.01, 0.05 | 15,000 |
| `tra4scn1` | #4040FF | #FAC896 | #323214 | 0.01, 0.05 | 15,000 |
| `wol1scn1` | #615E3B | #7E884E | #544B11 | 0.01, 0.05 | 15,000 |
| `wol2scn1` | #615E3B | #7E884E | #544B11 | 0.01, 0.05 | 15,000 |
| `wol3scn1` | #615E3B | #7E884E | #544B11 | 0.01, 0.05 | 15,000 |
| `wol4scn1` | #615E3B | #7E884E | #544B11 | 0.01, 0.05 | 15,000 |
| `wol5scn1` | #615E3B | #7E884E | #544B11 | 0.01, 0.05 | 15,000 |
| `wou1scn1` | #4040FF | #C8C8C8 | #1E1E23 | 0.01, 0.05 | 15,000 |

## Forces, per scene

The player chassis is what the scene's own `userstar` pairs: `timbrwlf` on
`tbr00std` in 104 of the 108. Four scenes author something else, and since a
mission is the only thing in the archive that pairs a chassis with a
configuration, those four are the only places it states a different intent:
`mcc4scn1` a `stalker`, `out3scn1` a `kodiak`, `sig2scn1` a `pegasus`, and
`sig4scn1` a `victor`. The client's `--mech` flag overrides any of them from
the archive's own authored pairs.

| Scene | Player chassis | Actors placed |
| --- | --- | --- |
| `bet1scn1` | `timbrwlf` / `tbr00std` | `aircrfta`, `commando`, `crab`, `sentinel`, `tankb`&nbsp;×2, `timbrwlf` |
| `bet2scn1` | `timbrwlf` / `tbr00std` | `aircrfta`, `isjenner`, `tanka`&nbsp;×3, `tankb`&nbsp;×3, `timbrwlf` |
| `bet3scn1` | `timbrwlf` / `tbr00std` | `crab`, `isjenner`, `panther`, `sentinel`, `tankc`&nbsp;×3, `timbrwlf` |
| `bet4scn1` | `timbrwlf` / `tbr00std` | `crab`, `samsite`&nbsp;×2, `tankb`&nbsp;×3, `tankc`, `timbrwlf` |
| `bet5scn1` | `timbrwlf` / `tbr00std` | `aircrfta`&nbsp;×3, `crab`, `mongoose`, `panther`, `sentinel`, `tankc`&nbsp;×3, `timbrwlf` |
| `big1scn1` | `timbrwlf` / `tbr00std` | `aircrftc`&nbsp;×3, `atlas`, `isjenner`, `timbrwlf`, `vindicat` |
| `buz1scn1` | `timbrwlf` / `tbr00std` | `aircrftq`&nbsp;×4, `timbrwlf` |
| `dom1scn1` | `timbrwlf` / `tbr00std` | `firemoth`, `isjenner`, `kitfox`, `phantom`, `quikdraw`, `timbrwlf`&nbsp;×2, `trebuche` |
| `dou1scn1` | `timbrwlf` / `tbr00std` | `flashman`, `panther`&nbsp;×2, `timbrwlf`, `urbanmec` |
| `dow2scn1` | `timbrwlf` / `tbr00std` | `aircrftc`, `phantom`&nbsp;×2, `strmcrow`, `timbrwlf`&nbsp;×2 |
| `gra1scn1` | `timbrwlf` / `tbr00std` | `assassin`, `catapult`, `crab`, `hnchback`, `sentinel`, `tanke`&nbsp;×3, `timbrwlf` |
| `gra2scn1` | `timbrwlf` / `tbr00std` | `catapult`, `centurio`, `dropz`, `hnchback`, `isjenner`, `thug`, `timbrwlf` |
| `gra3scn1` | `timbrwlf` / `tbr00std` | `centurio`, `crab`, `dragon`, `flashman`, `thug`, `timbrwlf` |
| `gra4scn1` | `timbrwlf` / `tbr00std` | `assassin`, `cicada`, `isjenner`&nbsp;×2, `timbrwlf` |
| `gra5scn1` | `timbrwlf` / `tbr00std` | `centurio`, `crab`, `flashman`, `timbrwlf` |
| `iva1scn1` | `timbrwlf` / `tbr00std` | `assassin`, `mongoose`, `panther`, `savanna`&nbsp;×4, `sentinel`, `timbrwlf`, `turretb`&nbsp;×2 |
| `iva2scn1` | `timbrwlf` / `tbr00std` | `aircrfta`&nbsp;×2, `centurio`, `flashman`, `sentinel`, `stalker`, `timbrwlf`, `vehiclei`&nbsp;×2 |
| `iva3scn1` | `timbrwlf` / `tbr00std` | `assassin`, `crab`, `dropa`, `isjenner`, `mongoose`, `thug`, `timbrwlf`, `zeus` |
| `iva4scn1` | `timbrwlf` / `tbr00std` | `aircrfta`&nbsp;×2, `catapult`, `centurio`, `dragon`, `thug`, `timbrwlf`, `vehiclei`&nbsp;×2 |
| `iva5scn1` | `timbrwlf` / `tbr00std` | `catapult`, `cicada`, `clint`, `dropa`, `isjenner`, `thug`, `timbrwlf`, `victor`, `vindicat`, `zeus` |
| `lut1scn1` | `timbrwlf` / `tbr00std` | `atlas`&nbsp;×2, `bodyarmr`&nbsp;×4, `dumbfuck`&nbsp;×4, `executnr`, `hellbrgr`, `lineback`, `summoner`, `timbrwlf`, `warhawk`&nbsp;×2 |
| `lut2scn1` | `timbrwlf` / `tbr00std` | `kitfox`, `lineback`, `mauler`, `nova`, `strmcrow`, `timbrwlf`&nbsp;×2, `warhawk` |
| `lut3scn1` | `timbrwlf` / `tbr00std` | `cauldron`, `kitfox`, `lineback`, `naga`, `nova`, `summoner`, `timbrwlf`, `turreti`&nbsp;×3 |
| `lut4scn1` | `timbrwlf` / `tbr00std` | `bodyarmr`&nbsp;×3, `cauldron`&nbsp;×2, `hellbrgr`&nbsp;×2, `maddog`, `strmcrow`, `timbrwlf`&nbsp;×2, `warhawk` |
| `lut5scn1` | `timbrwlf` / `tbr00std` | `lineback`, `nova`, `strmcrow`, `timbrwlf`, `warhawk` |
| `lut6scn1` | `timbrwlf` / `tbr00std` | `cauldron`, `kitfox`, `lineback`, `nova`, `summoner`, `timbrwlf`, `turreti`&nbsp;×3 |
| `mcc1scn1` | `timbrwlf` / `tbr00std` | `assassin`, `awesome`, `commando`, `isjenner`&nbsp;×2, `javelin`&nbsp;×2, `timbrwlf`, `vehiclei` |
| `mcc2scn1` | `timbrwlf` / `tbr00std` | `centurio`, `javelin`, `panther`, `timbrwlf`, `trebuche`, `turretb`&nbsp;×6, `vindicat` |
| `mcc3scn1` | `timbrwlf` / `tbr00std` | `atlas`, `awesome`, `centurio`, `commando`, `dragon`, `sentinel`, `timbrwlf`, `turreti`&nbsp;×3 |
| `mcc4scn1` | `stalker` / `stk00std` | `atlas`, `building`, `javelin`, `orion`, `panther`, `stalker`, `tanka`, `tanke`, `urbanmec`&nbsp;×2, `vehiclei`&nbsp;×2 |
| `mcc5scn1` | `timbrwlf` / `tbr00std` | `crab`, `mongoose`, `panther`, `stuka`, `tanka`, `timbrwlf` |
| `mcc6scn1` | `timbrwlf` / `tbr00std` | `atlas`, `awesome`, `centurio`, `commando`, `dragon`, `javelin`, `tanke`&nbsp;×3, `timbrwlf` |
| `mcc7scn1` | `timbrwlf` / `tbr00std` | `atlas`, `building`, `commando`, `javelin`&nbsp;×2, `orion`, `panther`, `tanka`, `tankb`, `tankc`, `tanke`, `timbrwlf`, `urbanmec` |
| `med1scn1` | `timbrwlf` / `tbr00std` | `assassin`, `clint`, `dumbfuck`&nbsp;×2, `sentinel`, `timbrwlf` |
| `mis0scn1` | `timbrwlf` / `tbr00std` | `timbrwlf` |
| `mis0scn2` | `timbrwlf` / `tbr00std` | `timbrwlf` |
| `mis0scn3` | `timbrwlf` / `tbr00std` | `timbrwlf` |
| `mis0scn4` | `timbrwlf` / `tbr00std` | `timbrwlf` |
| `mis1scn1` | `timbrwlf` / `tbr00std` | `timbrwlf` |
| `mis1scn2` | `timbrwlf` / `tbr00std` | `timbrwlf` |
| `mis1scn3` | `timbrwlf` / `tbr00std` | `timbrwlf` |
| `mis1scn4` | `timbrwlf` / `tbr00std` | `timbrwlf` |
| `mis2scn1` | `timbrwlf` / `tbr00std` | `timbrwlf` |
| `mis2scn2` | `timbrwlf` / `tbr00std` | `timbrwlf` |
| `mis2scn3` | `timbrwlf` / `tbr00std` | `timbrwlf` |
| `mis2scn4` | `timbrwlf` / `tbr00std` | `timbrwlf` |
| `mis3scn1` | `timbrwlf` / `tbr00std` | `timbrwlf` |
| `mis3scn2` | `timbrwlf` / `tbr00std` | `timbrwlf` |
| `mis3scn3` | `timbrwlf` / `tbr00std` | `timbrwlf` |
| `mis3scn4` | `timbrwlf` / `tbr00std` | `timbrwlf` |
| `mis4scn1` | `timbrwlf` / `tbr00std` | `timbrwlf` |
| `mis4scn2` | `timbrwlf` / `tbr00std` | `timbrwlf` |
| `mis4scn3` | `timbrwlf` / `tbr00std` | `timbrwlf` |
| `mis4scn4` | `timbrwlf` / `tbr00std` | `timbrwlf` |
| `mis5scn1` | `timbrwlf` / `tbr00std` | `timbrwlf` |
| `mis5scn2` | `timbrwlf` / `tbr00std` | `timbrwlf` |
| `mis5scn3` | `timbrwlf` / `tbr00std` | `timbrwlf` |
| `mis5scn4` | `timbrwlf` / `tbr00std` | `timbrwlf` |
| `mis6scn1` | `timbrwlf` / `tbr00std` | `timbrwlf` |
| `mis6scn2` | `timbrwlf` / `tbr00std` | `timbrwlf` |
| `mis6scn3` | `timbrwlf` / `tbr00std` | `timbrwlf` |
| `mis6scn4` | `timbrwlf` / `tbr00std` | `timbrwlf` |
| `mis7scn1` | `timbrwlf` / `tbr00std` | `timbrwlf` |
| `mis7scn2` | `timbrwlf` / `tbr00std` | `timbrwlf` |
| `mis7scn3` | `timbrwlf` / `tbr00std` | `timbrwlf` |
| `mis7scn4` | `timbrwlf` / `tbr00std` | `timbrwlf` |
| `mis8scn1` | `timbrwlf` / `tbr00std` | `timbrwlf` |
| `mis8scn2` | `timbrwlf` / `tbr00std` | `timbrwlf` |
| `mis8scn3` | `timbrwlf` / `tbr00std` | `timbrwlf` |
| `mis8scn4` | `timbrwlf` / `tbr00std` | `timbrwlf` |
| `mis9scn1` | `timbrwlf` / `tbr00std` | `timbrwlf` |
| `mis9scn2` | `timbrwlf` / `tbr00std` | `timbrwlf` |
| `mis9scn3` | `timbrwlf` / `tbr00std` | `timbrwlf` |
| `mis9scn4` | `timbrwlf` / `tbr00std` | `timbrwlf` |
| `mou1scn1` | `timbrwlf` / `tbr00std` | `clint`, `timbrwlf`, `trebuche`&nbsp;×2, `urbanmec`, `vindicat` |
| `myb1scn1` | `timbrwlf` / `tbr00std` | `dragon`, `isjenner`, `jagermec`, `timbrwlf`, `whitwort`&nbsp;×2 |
| `out1scn1` | `timbrwlf` / `tbr00std` | `executnr`, `firemoth`&nbsp;×2, `gargoyle`, `grizzly`, `kodiak`&nbsp;×2, `lineback`, `maddog`, `timbrwlf` |
| `out2scn1` | `timbrwlf` / `tbr00std` | `aircrftc`&nbsp;×4, `executnr`, `firemoth`&nbsp;×2, `grizzly`, `kodiak`&nbsp;×2, `lineback`, `timbrwlf` |
| `out3scn1` | `kodiak` / `kdk00std` | `atlas`, `firemoth`&nbsp;×2, `grizzly`, `hnchback`, `kodiak`&nbsp;×3, `lineback`, `maddog`, `turrete` |
| `out4scn1` | `timbrwlf` / `tbr00std` | `executnr`, `gargoyle`, `maddog`, `timbrwlf`, `turrete` |
| `rec1scn1` | `timbrwlf` / `tbr00std` | `assassin`, `centurio`, `cicada`, `clint`, `commando`, `isjenner`, `javelin`, `timbrwlf`, `urbanmec`, `whitwort` |
| `rec2scn1` | `timbrwlf` / `tbr00std` | `assassin`, `isjenner`, `panther`, `quikdraw`, `timbrwlf` |
| `rev1scn1` | `timbrwlf` / `tbr00std` | `catapult`, `clint`, `dropa`, `timbrwlf`, `trebuche`, `whitwort` |
| `rog1scn1` | `timbrwlf` / `tbr00std` | `commando`, `javelin`, `panther`, `thug`, `timbrwlf` |
| `sig1scn1` | `timbrwlf` / `tbr00std` | `catapult`, `dropa`&nbsp;×2, `gargoyle`, `hellbrgr`, `nova`, `orion`, `panther`, `strmcrow`, `summoner`, `timbrwlf`&nbsp;×2 |
| `sig2scn1` | `pegasus` / `peg00std` | `dumbfuck`&nbsp;×4, `firemoth`, `kitfox`&nbsp;×2, `pegasus`, `phantom`, `turretb`&nbsp;×2, `vehiclei` |
| `sig3scn1` | `timbrwlf` / `tbr00std` | `dropz`, `flashman`, `kitfox`, `naga`, `nova`&nbsp;×2, `strmcrow`, `summoner`, `timbrwlf`, `warhawk` |
| `sig4scn1` | `victor` / `vic00std` | `dropz`, `flashman`, `kitfox`, `naga`, `nova`, `strmcrow`, `summoner`, `timbrwlf`, `victor` |
| `sol1scn1` | `timbrwlf` / `tbr00std` | `awesome`, `bombader`, `timbrwlf`, `victor` |
| `sol2scn1` | `timbrwlf` / `tbr00std` | `atlas`, `stalker`, `thug`, `timbrwlf` |
| `sol3scn1` | `timbrwlf` / `tbr00std` | `atlas`, `stalker`, `timbrwlf`, `victor` |
| `sol4scn1` | `timbrwlf` / `tbr00std` | `centurio`, `dragon`, `timbrwlf`, `zeus` |
| `sol5scn1` | `timbrwlf` / `tbr00std` | `assassin`, `flashman`, `thug`, `timbrwlf` |
| `sol6scn1` | `timbrwlf` / `tbr00std` | `panther`, `timbrwlf`, `urbanmec`, `vindicat` |
| `spa1scn1` | `timbrwlf` / `tbr00std` | `chippewb`&nbsp;×2, `shilonea`&nbsp;×3, `stingrab`, `timbrwlf` |
| `spa2scn1` | `timbrwlf` / `tbr00std` | `clint`, `crab`, `flashman`, `shilonea`, `stingrab`, `timbrwlf` |
| `spa3scn1` | `timbrwlf` / `tbr00std` | `commando`, `crab`, `dumbfuck`&nbsp;×2, `flashman`, `timbrwlf` |
| `sur1scn1` | `timbrwlf` / `tbr00std` | `aircrfta`&nbsp;×2, `clint`, `commando`, `panther`, `timbrwlf`, `vindicat`, `whitwort` |
| `tra1scn1` | `timbrwlf` / `tbr00std` | `bombader`, `catapult`, `panther`, `thug`, `timbrwlf` |
| `tra2scn1` | `timbrwlf` / `tbr00std` | `catapult`, `timbrwlf`, `turreti` |
| `tra3scn1` | `timbrwlf` / `tbr00std` | `catapult`&nbsp;×2, `timbrwlf` |
| `tra4scn1` | `timbrwlf` / `tbr00std` | `catapult`, `javelin`, `panther`, `timbrwlf` |
| `wol1scn1` | `timbrwlf` / `tbr00std` | `dropz`, `dumbfuck`&nbsp;×4, `kitfox`, `nova`, `summoner`, `timbrwlf`&nbsp;×2, `warhawk` |
| `wol2scn1` | `timbrwlf` / `tbr00std` | `aircrftc`&nbsp;×2, `firemoth`, `kitfox`&nbsp;×2, `maddog`, `nova`, `samsite`, `timbrwlf`&nbsp;×2 |
| `wol3scn1` | `timbrwlf` / `tbr00std` | `bodyarmr`&nbsp;×5, `executnr`, `kitfox`&nbsp;×2, `summoner`, `timbrwlf`, `warhawk` |
| `wol4scn1` | `timbrwlf` / `tbr00std` | `firemoth`, `kitfox`&nbsp;×2, `timbrwlf`&nbsp;×2, `warhawk` |
| `wol5scn1` | `timbrwlf` / `tbr00std` | `bodyarmr`&nbsp;×5, `executnr`, `kitfox`&nbsp;×2, `summoner`, `timbrwlf`, `warhawk` |
| `wou1scn1` | `timbrwlf` / `tbr00std` | `catapult`, `dragon`, `hnchback`, `maddog`, `naga`, `timbrwlf`&nbsp;×2 |

## Anomalies

Three, all reported rather than asserted, and none of them fatal to a load.

- `gra1scn1` places one geometry identifier that resolves to nothing. It is
  the only hole in the 66 worlds; the other 65 resolve every placement.
- `mcc6scn1` and `sig1scn1` are the two scenes whose mission-table read is not
  clean. Every other scene's tables parse without an anomaly.
- `dom1scn1` and `dou1scn1` put one spawn of eight and one of five over
  assembled ground. This is not a frame error. A map is a set of placed models
  and not a lattice, so terrain coverage is not uniform, and `mercs_app::world`
  records the four candidate frames that were measured against it.

## How this was measured

The tables came from a throwaway integration test in `crates/mercs-app/tests`
that walks `mission_scenes`, takes each closure, and reports the group
assembly, the mission assembly, the objective specs and the assembled world.
It was deleted after the run; nothing in the tree depends on it. To rebuild the
numbers, write a test that calls, per scene:

- `mercs_assets::mission_runtime::{bwd_resources, mission_scenes, closure_of}`
  for the set and the closures,
- `mercs_assets::groups::assemble` and
  `mercs_assets::mission_runtime::assemble` for the groups, the actors and the
  statics,
- the `MTBL` chunks of the closure through
  `mercs_assets::mission::mission_from_tables` for the objectives,
- `mercs_app::world::assemble` for the triangles, the areas and the extents,
- `mercs_app::environment::read_beside` for the sky and fog.
