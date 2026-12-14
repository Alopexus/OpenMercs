# Android arm64 runtime assets

Use a trusted offline host, Python 3.10 or later, a clean full source checkout and a local read-only store. Public pull requests and fixture jobs must have no store access. Keep the bake records, review logs and original media private. An approved content digest establishes byte identity. Rights, native signatures, update trust and device acceptance require separate evidence.

## Acquire a reviewed version

Use a new short output path under an existing private directory. The store has one directory per content SHA-256, containing `manifest.json` and `runtime/`. Inventory entries name their relative paths, sizes, hashes, provenance and licence status. Do not change inputs during verification. Abandon incomplete outputs if any step fails.

```powershell
python tools/release/android_assets.py acquire $androidStore $newRuntime
if ($LASTEXITCODE) { throw 'Android asset acquisition failed' }
python tools/release/android_assets.py verify $newRuntime
if ($LASTEXITCODE) { throw 'Android asset verification failed' }
```

The `verify` command checks the asset-only tree before adding an APK. Once native identity, version code, ABI, signature and trust have passed their own checks, put that exact APK at `OpenMercs.apk` in the runtime root. Pack the directory for `android-arm64`. The packer supplies `version.txt`. Only these two paths are excluded from the content lock. Do not include the store manifest, bake records, BC7 cache, player caches, archives or editable sources. The launcher selects the installed data directory under the app's private `files/media-*` path. The developer ADB helper bypasses signed update staging and cannot prove delivery.

## Review and populate a store

1. Acquire the [locked desktop inputs](WORLD.md) into `$desktop`. Retain the exact 39 ordered world roots and 243 SC15 files. Collect the same tracked remakes, IA sheets, audio and notices as the desktop from `$repo`. Include the font notices in the APK as well.
2. Supply `$worldBake` from the [Android ASTC bake](../android/README.md). The 108 scene records identify the encoder and settings. Only the 281 positively recorded ASTC maps and the tracing catalogue go into the runtime. The 156 excluded recipes must match desktop. ASTC and BC7 keys differ by design.
3. Bake the static room sidecars against `$desktop/shell-environments` with the same encoder and `room_astc_bake` in an isolated instrumented build. Supply its output as `$roomBake`. The four rooms use 129 sidecars beside their artist-authored SC15 maps. These source-format maps are independent of the player's original game media. Eleven 1×1 emission maps, dynamic displays and animated bases keep the source format. Retain all source-format room files for fallback, including on devices lacking ASTC HDR.
4. Run a read-only audit with the exact inputs. Independently review the result and rights before pinning the two-field inventory in `tools/release/android-assets.json`. The SHA-256 is over the sorted compact ASCII-escaped JSON mapping relative paths to file SHA-256 with no trailing newline. It differs from the bundle manifest hash. Missing or changed pins block acquisition and distribution packing. Never update a lock merely because a test fails.
5. Supply a new empty store directory and populate it once. Reacquire into fresh storage and retain both digests with the frozen revision. No command fetches, signs or publishes anything.

```powershell
python tools/release/android_assets.py audit $repo $desktop $worldBake $roomBake
if ($LASTEXITCODE) { throw 'Android input audit failed' }
# Continue only after independent review of the proposed pin.
python tools/release/android_assets.py create $repo $desktop $worldBake $roomBake $androidStore
if ($LASTEXITCODE) { throw 'Android store creation failed' }
```

## Acceptance

Run `python -m unittest discover -s tools/release -p test_android_assets.py`. On a physical arm64 device use a clean installation and an upgrade through the actual signed bundle path. Verify storage requirements, interrupted delivery and rollback, save retention, first launch with the player's own media, all four rooms including the roster, and Enhanced WOL, LUT and MCC scenes. Check remade model discovery, recipe cache hits for ASTC, room map counts and HDR fallback in local diagnostics with development overrides removed. Confirm Classic and original texture fallback separately. Host-side decode and checksum tests cannot establish GPU rendering or device performance.
