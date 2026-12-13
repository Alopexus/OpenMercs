# Instant Action terrain and city review

## Portable install

Copy `assets/ia-sheets` to `ia-sheets` beside the executable. Android uses the same directory under the app's bundled folder. Each approved class has its own `<class>/packages` directory with four pairs of `model.glb` and `remake.json`. The GLBs contain no image data. The package keys bind to the player's installed assets.

In Enhanced, start a new Instant Action mission with RANDOM mission and RANDOM planet. Seed 15152 selects snow and 3248 selects dirt. The setup's resolved planet selects the class for drawing and collision. Check the load log for the selected directory, geometry matches and the installed collision. Classic keeps the original sheets on new flights. The planet weather and scatter settings are unchanged.

Use `MERCS_INSTANT_ACTION_SHEETS=off` to omit this root, or give an explicit replacement directory for a review. Other world roots remain available. A replay needs the matching collision digests and refuses a missing package. Restore the review root when replaying a preview. A server must explicitly select its package directories with `--packages`. The client matches the server's announced sheets using its own normal world package directories. Local Instant Action review directories never select a network match's ground.

## Rebuild and preview

Start with the [mesa pilot](instant-action-mesas.md). Use fresh output directories.

```powershell
python tools/remake/build_ia_sheets.py $pilot $approved
mercs-remake world-export $archive $export TL1LINEB TL1LINEC TL1STRPQ TL1STRPR TL1STRPS T_1ABTRA T_1ABTRB
python tools/remake/build_ia_sheets.py $pilot $review --preview $export
$env:MERCS_INSTANT_ACTION_SHEETS = $review
```

The first command stages snow and dirt only. It removes the local export path from provenance and adjusts conflicting vertex normals on steep faces without changing positions, indices or collision digests. The pilot uses representative floor materials. Check transitions on other dirt planets, especially the wall of G. The far alternatives still use the original models.

The optional SciPy preview includes all five classes and all eleven shapes in each class. Keep the export private. Only the generated class directories belong in a review install. The five runway pieces preserve the flat surface elevations and use tiled paving. They exclude scatter. One marking has a flat surface-word binding. The others bind by image key with a surface-word fallback. The terra pieces have rounded contours, smoothed shoulders and rims that meet the ground. Compare both approaches to each strip, the road edges and the terrain beside navigation points before promoting them.

## City placement

Enhanced dressing uses the placed buildings of `city1`, `city2` and `trancity`. It fits roof clutter to each building's top and places lamps, trees, benches and planters along the longer wall, rejecting candidates too close to nearby structures or other props. It uses the existing city prop library and biome planting rules. These are visual details and add no solid tiers or navigation obstacles. Objective buildings and ruined mounds stay as they were.

Use `MERCS_DRESSING_URBAN=off` to omit the city details or `MERCS_DRESSING_ROOFS=off` to omit only roof props. `MERCS_INSTANT_ACTION_DRESSING=off` removes the generated dressing. Check the closest walls for planting clearance, roof edges and prop visibility from the cockpit and outside.

## Local checks

The focused `generated_planet::tests::instant_action_sheet_review` test requires the installed archive and shell catalog. It assembles a host session and another from the serialized settings, installs the server's sheets explicitly, pins the same digests for the second assembly, pairs the client's drawn blocks and compares the state hashes after 120 idle ticks. It checks no sheets install from an empty server list and no local planet root leaks into network selection. This exercises the assembly and drawing data. It does not capture frames or use network transport.

Build the release client test binary with `cargo test --release --offline -j 2 -p mercs-client --bin mercs-client --no-run`. Run the binary with `instant_action_sheet_review --ignored --nocapture` under the GPU lock, both controller switches off, an isolated profile and `MERCS_WORLD_ASSETS_DIR` pointing to an empty directory. Place the approved root beside it. Repeat with `MERCS_INSTANT_ACTION_SHEETS` set to the preview root.

| Seed | Profile | Drawn placements from this root | 120-tick hash |
| --- | --- | ---: | --- |
| 15152 | Snow, approved and preview | 5 | `0xb7edf01982c30bab` |
| 3248 | Dirt, approved and preview | 5 | `0xf023c60e0d143fad` |
| 1 | Grass preview, terra A | 3 | `0x41e6e0cab8ca9a5f` |
| 5 | Grass preview, city | 0 | `0xf0dddb6411653fa6` |
| 6 | Grass preview, terra B | 3 | `0x0dda4ac13ec0daca` |
| 11 | Sand preview, airport | 6 | `0xc466d1181ead2d57` |

The hashes describe this local run before the release rules integration. Use pairwise equality as the test. The generated buildings in seed 5 produced 222 frontage candidates and 1,634 roof pieces on 28 lots before the final structure exclusions and drawing. Review those counts against performance, planting clearance and visual density. Rock still needs a runtime flight.

## Driving corridor review

Run `cargo test --release --offline -j 2 -p mercs-session --test scripted_ground recipe_12_lays_the_corridor_where_the_trucks_drive -- --ignored --nocapture` under the build lock with `MERCS_PRJ` set to the installed archive and both `MERCS_JOYSTICKS=off` and `MERCS_PAD=off`.

On `med1scn1` the current recipe 11 laid some route masks up to 8,000 m from the driven points. Peak tilt reached 55.3 degrees and peak lift reached 67.94 m. With `MERCS_RELIEF_RECIPE=12` all six driving routes matched and the test reported zero tilt, lift and displacement. The other mask inputs matched. The eight flying tasks on `lut2scn1` and three stationary driving tasks on `tra2scn1` kept their masks.

Leave recipe 11 as the default. Recipe 12 uses the placed coordinates of nonstationary driving tasks in `mask_inputs_under`. Moving a clearing changes physical ground, including the old corridor. The recording header carries the recipe while the network settings do not negotiate one. A possible solo-only trial would select 12 for a new unsealed `med1scn1` mission after checking the replay pin and any explicit override, with every network assembly still using 11. Before changing the default, replay both recorded recipes, exercise navigation and road-to-deck transitions on the affected routes and compare the server, prediction and presented ground in co-op. Restore `MERCS_RELIEF_RECIPE=11` or unset the variable after review.
