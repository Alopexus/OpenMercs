# Instant Action mesa pilot

This is the historical pilot. See the [current install and review guide](instant-action-review.md) for approved profiles, the seven additional preview sheets and city dressing.

The pilot adds `TLBMESAA` and `TMBMESAE/F/G`. They cover the missing mesa sheet keys from mesa2 through mesa9 and would bring Instant Action sheet coverage from 17 to 21 of 28 keys when used with the existing roots. These four were the largest missing family in the Instant Action census. The two terra sheets and the five runway strips are still due.

The terrain synthesis recipe grows four independent bedded mesas. It uses the eight area resources' measured kind-5 placements. They have identity rotation, unit scale, zero vertical offset and no fixed spawns. In mesa3 the two placements' footprints are disjoint. `TMBMESAG` uses a wall fitted to its footprint. That changed its retained volume from 44% to 73% of the original. Across the final four meshes the footprint is 97–99% of the original and the summit is within 6 m. The builds write 50,677 triangles in total and report zero border edges off their synthesized outlines.

## Ground profiles

The 55 `random:<env>plt1` floor rows in `crates/mercs-terrain/data/ground-classes.csv` have five classes. Flat, lava and water are valid relief classes without any generated floor rows. Each profile below has the same geometry and collision digest for a given sheet, a representative floor image binding, and a slope band for the paired shallow and steep materials. The sample seeds are predictions from the Instant Action census generator with both Mission Type and Planet set to RANDOM. Each candidate contains all four mesa keys.

| Root subfolder | Floors in class | Representative floor image | Exact floor-key matches | Sample seed |
| --- | ---: | --- | ---: | ---: |
| dirt | 25 | SIG1GROU | 4 | 3248 |
| grass | 14 | GRASS00 | 6 | 2566 |
| rock | 6 | GRA1GRO1 | 5 | 3500 |
| sand | 5 | MCC1GROU | 4 | 4333 |
| snow | 5 | IVA1GROU | 5 | 15152 |

The representative is the actual floor key on 24 of the 55 environments. When its image key is absent, the client falls back to the placement's original image via the material's surface word. On the other 31 environments the exact floor texture can differ from the representative. Matching the whole class across its palettes still needs runtime material selection or more image variants, and review across environments.

## Build and review

Run from the repository root with the local owner archive and the usual terrain-synthesis Python environment. Both steps require fresh output directories.

```powershell
mercs-remake world-export $archive $export TLBMESAA TMBMESAE TMBMESAF TMBMESAG
python tools/remake/build_ia_mesas.py $export $pilot
```

For a new Enhanced Instant Action mission, set
`MERCS_INSTANT_ACTION_SHEETS` to the pilot output directory. The client
selects `<class>/packages` using the generated planet's actual floor row.
The same packages participate in drawing and collision. The review path
is cleared on the next mission and excluded from the network installation.
The normal roots remain in place for every other key. Omit the variable
to return to the previous sheets. A recording of a flight with remade
collision needs the same packages on replay.

For the owner's original dirt comparison use Enhanced, Kansu and seed 13275. The flight `fleet-title-e-bet1scn1-20261212-112420` logged `ran0scn1` on `sig1plt1` with mesa6 and mesa9. Those placements show `TMBMESAG` and `TMBMESAF`. With a replay of that flight, `MERCS_WORLD_ASSETS_SHEETS=always` presents the pilot geometry while collision stays pinned to the recording.

Two synthesis runs produced 40 byte-identical GLB and manifest files. The local package probe matched all 20 package keys to their exported archive geometry, verified finite vertex data, whole-centimetre positions and the collision digests, and compared buffer payloads across profiles. `world-sheet-check` cannot assemble loose area resources into missions. Generated mission collision and navigation, equivalent default frames across three scenes, and remade LOD sidecars still need review.

The local mesh comparison in the pilot scratch at `review/mesh-comparison.png` shows the archive shapes on the first row and the synthesized shapes below. It isolates the silhouettes and bedded walls from the ground materials. On the dirt replay the client logged five remade placements versus three in the control. The two new mesa placements took the package band of 22–42 degrees and bound their representative floor key.

The fixed outside replay shows G's new wall beds and a few dark vertical marks on the cliff. The welded edge check found 18,647 two-owner edges and 425 open edges, all exactly on the floor. All 12,573 faces have positive projected area and unit vertex normals, and no face opposes the average of its vertex normals. That rules out open mesh edges high on G; the shading cause remains unisolated. The other three also open only on the floor, but A, E and F have 22, 9 and 4 steep faces respectively where the averaged vertex normal opposes the face normal. Those need checking before release.

The seat and fixed outside replay comparisons are in `review/kansu-comparison.png` and the 1:1 cliff crop is in `review/kansu-outside-1-to-1.png`, beside the pilot. The cockpit catches G at the right edge before the turn completes. All four eight-second Vulkan probes exited successfully and produced the same 1,456-step replay fingerprint `0x7ced9950f6afd793` with the recording's pinned collision. The first short control stopped at the self-test's heading assertion because it ended before the recorded turn, so it was repeated at eight seconds.
