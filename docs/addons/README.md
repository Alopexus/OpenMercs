# OpenMercs ADDONS developer kit 1.0.0

Use the matching release game and a separate directory under your user account. The kit contains no game data. Its original sample packages are dedicated to the public domain under CC0-1.0. You may alter and redistribute those samples. Check permissions for any other material you publish.

## Your first add-on in ten minutes

Run these commands from the extracted Windows kit in PowerShell. On macOS use the corresponding native executable and shell environment syntax. Choose new output names each time.

```powershell
$tool = ".\mercs-addons.exe"
$env:MERCS_ADDONS_ROOT = Join-Path $env:LOCALAPPDATA 'OpenMercs\sdk-trial'
$env:MERCS_ADDONS_PROFILE = "trial"
& $tool --version
& $tool scaffold studio.example.blue blue
& $tool validate blue
& $tool pack blue blue.zip
& $tool inspect blue.zip
& $tool activate $env:MERCS_ADDONS_ROOT trial blue.zip samples\chirp samples\ridge
& $tool snapshot
```

The scaffold contains a blue tint for remade Mechs. To edit it, change the three integers in blue/blue.json. Compute the new lowercase digest with `(Get-FileHash blue/blue.json -Algorithm SHA256).Hash.ToLowerInvariant()`. Replace the corresponding sha256 in addon.json, update the author, attribution and version, then validate and pack to a new file. Hash the saved bytes after any line-ending conversion.

Launch the matching game from the same shell so it inherits the two variables. Select Enhanced, remade models and the remade sound library. Open Instant Action. Ridge Relay supplies recon, medium difficulty, one enemy point and seed 271828 on first entry. Change any field before launching. Look for the blue livery and listen for the short rising chirp on your own cold start. To restore stock, close the game and run the following commands.

```powershell
& $tool activate $env:MERCS_ADDONS_ROOT trial
& $tool snapshot
```

An empty list and 64 zeroes mean vanilla. The next launch uses the original folders and save slots. To restore the last validated profile use `rollback ROOT trial`. To recover from a damaged profile set `MERCS_ADDONS_SAFE=1` for a launch. This bypasses the store without changing it. Unset the variable when finished.

## Support and compatibility

| Sample | Scope in API 1 | Constraints |
|---|---|---|
| aurora | mech.tint multiplies dressed remade albedo RGB, preserving alpha. world.tint overrides material tint on textured remade world substitutes. | RGB components 64–255. Requires the matching remade rendering paths. No geometry, collision or rig edits. |
| chirp | sound.reactor_cold_start_own replaces the player's own cold start. See the schema for all eleven one-shot event names. | Requires a loaded Enhanced library. Cockpit, exterior and other actors keep distinct event selection. No held loops or tails. |
| crosswind | map.zcwf and map.zcwt add two competitive arenas to the host window and dedicated server. | Requires local Missions files. See below. |
| keel | mech.variant adds a Custom variant to Instant Action. The server accepts the same alias where the base has a playable spawn pair. | Requires a matching profile and local base. Existing rig, cockpit and equipment. No new chassis or career shop entry. |
| ridge | instant.scenario seeds the editable setup. With career_offer enabled, appends a generated mission to eligible Enhanced boards on the first available random contract's terms. | The game generates resources locally. Career needs an open board with a working random offer and fewer than ten entries. The year and economic terms come from that board. Enemy count applies to Instant Action only. |
| endurance | rules.durability sets a Custom multiplier of 125–300 percent. | Use Enhanced Instant Action without conflicting rule overrides. Career missions and co-op cannot use it. Matching server support also requires the host to apply the override. |

No native plugins, raw map imports, new chassis, additional weapon records, arbitrary textures, dressing or executable logic are supported by these targets. Android can use the shared Rust reader when a host supplies a managed root. The SDK ships a desktop command-line tool. Platform builds and game flights require separate verification.

Only a standalone title.tint wordmark colour may differ online. The wordmark sample demonstrates it. Its only consumer draws the title artwork. A mixed package, a package with dependencies or conflicts, and any required provider contribute to the ordered gameplay digest. In-world colour changes and audio cues remain gameplay content even when a renderer or mode skips them. Cosmetic-only changes share vanilla saves. The profile itself retains every active package.

## Crosswind multiplayer maps

Activate the same profile on host and clients, including headless clients, before starting any of them. These examples use PowerShell with the SDK and release server, MERCS_PRJ pointing to your local archive and MERCS_ADDONS_ROOT set as above.

```powershell
$env:MERCS_ADDONS_PROFILE = "arenas"
& $tool activate $env:MERCS_ADDONS_ROOT arenas samples\crosswind
& $tool snapshot
.\mercs-server.exe --prj $env:MERCS_PRJ --map ZCWF --pilots 1 --ai-bots 2 --bind 127.0.0.1 --discovery-port 0
```

For two squads, use `--map ZCWT --pilots 2` and omit `--ai-bots 2`. The graphical host window offers Crosswind Ring and Crosswind Pass. Host and clients generate the world in memory. Each needs the same archive, gameplay profile and matching local MercNet mission file beside the archive in Missions. The map hash binds the four-character ID, template hash and gameplay digest. Keep the original files local.

* Use capability `map` and target `map.z` plus three lowercase letters or digits. The four characters after the dot form the server map ID. Choose unique IDs. Active definitions take priority over loose maps of the same ID. The profile's last provider of a target wins.
* Use whole metres in the authored X/Z plane from -3000 to 3000. Starts are `[x, z, heading]` with 0 degrees along positive Z and 90 along positive X. Use a title of up to 48 UTF-8 bytes.
* Eight starts and one `[x, z]` rally marker select free-for-all with the FRE2 mission logic. Each pilot competes individually. The rally is a navigation aid. Two starts and two markers select BAS1 base war. Squad A defends the first base and squad B the second. Destroy the opposing base or defeat the opposing squad. Team mode does not seat AI bots. Competitive layouts leave co-op missions unchanged.
* Place up to twelve scenery areas listed in schemas/map.schema.json. Keep clearance circles disjoint. Radii in metres are 60 per solo start, 320 per squad start, 40 for the rally, 400 per base and 500 per scenery centre. Leave 540 metres from scenery centres to straight routes from starts to the rally or opposing base. These checks approximate footprints. Playtest custom layouts with the intended pilot count. The game checks local resource references during map resolution.

To roll back, close the game and server, run `rollback ROOT arenas`, and restart. After a first activation the previous profile is empty.

## Try a Mech variant

Use the trial root from the first example and run `& $tool activate $env:MERCS_ADDONS_ROOT trial samples/keel`. Launch with that profile, open Instant Action and cycle the default chassis variant to TBRZKEEL. Look for Custom Keel in the preview. Try a wingmate or enemy too. For a network match, use the same package and order on every seat and select the alias where the host accepts configuration names. Test a fresh launch after disabling the sample to restore the original roster.

Each package ID owns one `mech.variant` entry with capability `mech`. Start with `samples/keel/variant.json`. Choose `tbr00std` or `atl00std` as the base and four lowercase letters or digits for `code`. The game appends `z` and the code to the three-letter chassis key. Duplicate aliases fail profile resolution. Archive names always take precedence. Keep the code and package ID stable when updating. Use a printable ASCII title up to 24 characters. Recompute the payload hash after editing.

The three `rear_shift` integers transfer existing front points to the rear of torso sections 1, 2 and 3 in file order. Each value ranges from -3 through 3, negative values reverse the transfer and at least one value must be nonzero. The variant inherits the local base geometry, animation, cockpit selection, equipment, engine, internal structure and section totals. The CLI validates the definition without private data. A missing base or an impossible transfer leaves the variant unavailable. The shell also checks MechLab tonnage and torso caps. This format provides no new career acquisition path or separate chassis art.

## Command reference

SOURCE is a folder with addon.json at its root or a supported ZIP. ROOT is an absolute path to a private managed directory. PROFILE is a lowercase segment of at most 32 characters, beginning with a letter, followed by letters, digits or hyphens, without a trailing hyphen. Avoid reserved device names. The default profile is default. An unset root or a new profile selects vanilla.

| Command | Result |
|---|---|
| scaffold ID NEW_DIR | Create a self-contained sample |
| validate SOURCE or inspect SOURCE | Check structure, payload and hashes. Return identity and manifest. Dependency availability is checked on activation. |
| pack SOURCE NEW_ZIP | Write a deterministic ZIP, then reopen and validate it |
| install ROOT SOURCE | Store a validated immutable object without activating it |
| activate ROOT PROFILE [SOURCE ...] | Import and pin the complete ordered selection. Omitting sources disables all. |
| enable ROOT PROFILE SOURCE | Append a package or update the same ID in place |
| disable ROOT PROFILE ID | Remove from the selection if no dependency breaks |
| status ROOT PROFILE | Revalidate and show the effective order, winners and digest |
| snapshot | Resolve the same environment as a fresh game process |
| rollback ROOT PROFILE | Restore the previous verified selection |
| forget-previous ROOT PROFILE | Explicitly release the rollback pins |
| remove ROOT DIGEST | Delete an installed object only after every current and previous profile releases it |

Use one management writer at a time. Updates replace the profile atomically after validation. Failed activation may leave inactive objects. Status identifies the effective winners. The game holds one immutable snapshot until exit. Safe launch does not repair a store. Restore missing objects by installing the exact original packages again. Quarantine corrupt objects before reinstalling. Profile switching never deletes saves. Keep a backup of packages needed for old careers and recordings.

## Package contract

The reference manifest is samples/aurora/addon.json. The JSON Schemas describe fields and bounds. The CLI also checks names, dependencies, file semantics and content hashes. Unknown fields fail validation. Use a dotted lowercase ID of at most 48 bytes made of at least two profile-style segments. Package versions use SemVer without build metadata, up to 32 bytes. Engine and API constraints use Rust semver VersionReq syntax. An RC requires an explicit prerelease comparator, for example =1.0.0-rc.1. API ^1 matches 1.0.0. The engine is the add-on compatibility line, not the release version: it stays 1.0.0 through the 1.0.x releases, so an add-on pinned to =1.0.0 keeps working after an update. It rises only when a change means add-ons must be revalidated and repacked; then revalidate and repack for the later engine. `mercs-addons --version` names the release. Existing stock libraries and asset directories remain separate.

The manifest lists each payload exactly once with a unique target, lowercase path and SHA-256. Capabilities must match the actual entries. For audio export canonical mono 16-bit PCM WAV with a single 16-byte fmt chunk followed by data. Use 11025, 22050, 44100 or 48000 Hz and at most ten seconds. Trim loops, tails and metadata before export. Scenario mission values 1, 2 and 3 select search and destroy, defend and recon. Difficulty 1–3 selects easy to hard. A rule description is required.

Limits are 64 KiB per JSON file, 64 payload files and 16 MiB total per package, 12 packages and 32 MiB per profile. Paths use ASCII lowercase letters, digits, underscore, hyphen and internal periods with forward slashes, at most six components and 128 bytes. No absolute paths, dot segments, device names, symbolic links or reparse points. Use SDK pack for portable archives. ZIP32 permits single-disk STORE and raw DEFLATE with matching local and central records, at most 200-fold expansion per file and 64 KiB total archive overhead above the package limit. Omit extra fields, directory entries, encryption, data descriptors and archive comments. Input is read into memory without extracting paths. Choose a trusted source directory and keep it stationary during import.

Dependencies load first. Among available packages the earliest requested wins the next position. The last provider of a target in the resulting order supplies its value. Missing providers, cycles, duplicate IDs and declared conflicts prevent activation. Reorder with activate. Package SHA-256 hashes the compact UTF-8 manifest in the reference field order with capabilities and conflicts sorted, dependencies sorted by id, and entries by target. Payload hashes bind exact bytes. The profile hashes ASCII OpenMercs ADDONS v1 followed by a zero byte and each ordered 64-byte lowercase package digest. Vanilla uses all zeroes. See golden.json for a complete example.

Active campaign saves live under addons/DIGEST inside the saves directory. The directory and each save record the required profile. A mismatched save cannot be opened or replaced through the save store. Recordings with content pins use flight format 5 and need the matching client profile. Older vanilla recordings keep their original layout. Use safe launch for old vanilla saves and replays.

## Offline verification

Run `python smoke.py` inside the kit with Python 3.10 or later. This stages temporary profiles, packs and rechecks the arena package, rolls it back, then checks four other examples using two independent ZIP implementations, checks the golden identities, handles failures, simulates a missing object, launches the CLI snapshot and removes the packages. It does not run a game or require an archive.

From a source checkout, build mercs-addons in release mode, then use `python tools/addons/bundle.py PATH_TO_RELEASE_CLI NEW_KIT.zip`. The script tests the extracted kit and prints its SHA-256. The versioned data registration interface is in plugin-api.md.

## Custom game variants

The prism sample supplies a named energy-beam variant through weapon.beam. It replaces the stock MLAS game record on the Enhanced Ranged balance setting for all pilots and AI. It shares the slot, model, shop price and visual effects of that record. The launcher SDK status displays the variant's name, game points, heat cost and cooldown in simulation ticks. The in-game HUD keeps the mount label. The match host advertises Custom for an Enhanced match using this variant. The package digest is mandatory online. Classic retains its recovered balance. See schemas/beam.schema.json for bounds and samples/prism for the complete package.

## Offline creator repository

From a verified extracted SDK, run python creator.py studio.example.blue NEW_DIRECTORY.
This opt-in template adds a sample, credits, ignore rules, a pinned check script and an inert
workflow example. Existing directories are refused. Run the generated check with the absolute
path to the same SDK executable, the release tag and any dependency ZIPs. Verify the kit
independently before trusting its local digest pin. Only the packed ZIP and candidate record
in dist are review outputs. No account, hosting or credentials are needed.
