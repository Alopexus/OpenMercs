# Desktop world assets

Use an offline trusted host and a clean checkout for complete desktop builds. Keep the private store, machine paths, author inputs, review logs and signing credentials outside the checkout and runtime. Never mount the store in a public pull request. The player supplies original media.

## Acquire the locked desktop bundle

Use Python 3.10 or later. The owner supplies an existing local store directory containing a folder named by the SHA-256 in `desktop-assets.json`. Choose new, short destination paths with existing parent directories. Stop on any error and abandon partial outputs.

```powershell
$revision = git rev-parse HEAD
python tools/release/asset_bundle.py acquire $store $newInputs
if ($LASTEXITCODE) { throw 'Desktop asset verification failed' }
python tools/release/prepare.py target/release $runtime $revision --desktop-assets $newInputs
if ($LASTEXITCODE) { throw 'Desktop runtime incomplete' }
```

Each version contains a canonical UTF-8 `manifest.json` with sorted paths, sizes, SHA-256, provenance and licence status. The digest covers that exact file, including its newline. The separately pinned SC15 `runtime-manifest.json` covers 243 files in four rooms. Preparation checks both manifests and the world lock again and installs only the runtime files. Signing and promotion verify the world and room inventories independently. Acquiring and creating refuse existing destinations, unexpected files, links and altered content. Do not modify source trees during verification. Never reuse a destination after an interrupted operation.

| Target | Asset route | Distribution decision |
| --- | --- | --- |
| Windows x64 and macOS arm64 | SC15, ordered models, BC7 and tracing catalogue | Local verification only pending derivative, artwork and model rights review |
| Android arm64 | [Android ASTC bundle](ANDROID_ASSETS.md) with shared world roots and SC15 | Requires independent content approval and device validation |
| Common artwork, audio, music, fonts | Source checkout and platform packaging, outside this external bundle | Check provenance and applicable terms for each work and include required notices |

The digest confirms identity. Redistribution still requires rights clearance. No network fetch or publishing is part of this tool.

## Populate a new store from approved inputs

Supply the private asset specification below and the SC15 root containing the reviewed manifest. Production cannot silently fall back to the tracked rooms. Keep any author files outside the three staged runtime subtrees.

```json
{
  "cache": "<absolute path to the reviewed BC7 bake>",
  "roots": ["<first package root>", "<second package root>"]
}
```

The roots are a JSON array in the flown order. Earlier directories win where a name and geometry key coincide. Preserve scene-specific packages and keep the Instant Action floor overrides separate. The input directory for each root holds individual package subdirectories. Keep the first 37 roots in order. Append the 24 WOL hills from `world-remake/wol-anew/lods-5/packages` as root 38 and the nine LUT crater models from `world-remake/lut-anew/lods-6b/packages` as root 39. MCC4 and MCC7 use structures already in root 35. The resulting inventory has 39 roots, 313 models, 301 matched terrain detail pairs, 281 non-original BC7 blocks and the tracing catalogue. Do not supply the player's texture cache. Three loose blocks without positive bake records are intentionally excluded. The client reconstructs the 156 original-derived blocks locally.

Run from a clean full checkout with the desktop binaries built and stamped for that exact revision. Supply a new runtime location.

```powershell
$revision = git rev-parse HEAD
python tools/release/prepare.py target/release $runtime $revision --world-inputs $privateSpec --shell-runtime $rooms
if ($LASTEXITCODE) { throw 'Desktop runtime incomplete' }
python tools/release/asset_bundle.py create $runtime (Join-Path $rooms runtime-manifest.json) $store
if ($LASTEXITCODE) { throw 'Desktop store creation failed' }
```

Preparing, signing and promotion all check the inventory locked in `world-lock.json`. The lock covers SHA-256 of canonical JSON mapping every relative world path to its SHA-256, including the numbered directory order. The signing check occurs before the manifest signature is written. Discard incomplete staging if a step fails. Only a local synthetic CI rehearsal may omit the external inputs via `--fixture-only`. Such output cannot satisfy the promotion check. Android uses its separate ASTC path.

When the content changes, use `python tools/release/world_payload.py $privateSpec $emptyFolder --audit-new-inputs` with an empty directory. Compare the proposed inventory to the approved input list independently before changing the lock. Inspect every new model and sidecar for provenance, rights and external references. Check the traced exclusions and all bake scene manifests. Run `python -m unittest discover -s tools/release -p test_world_payload.py`. Exercise an independent installation with World textures on Auto, no asset overrides, and no development paths. Confirm the ground recipes were read as BC7, world roots resolve beside the executable, and the terrain, collision and camera match the reference. Include Instant Action seeds 941905 and 530423 on Enhanced defaults.

Run `python -m unittest discover -s tools/release -p test_asset_bundle.py` to test the offline acquisition path. A release requires the tag, source, binaries, data and evidence to match its own frozen revision.
