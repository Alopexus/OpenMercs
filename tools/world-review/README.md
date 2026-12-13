# World review launcher

Run `Launch-WorldReview.ps1` with absolute paths. It creates a fresh child
process with all inherited `MERCS_*` variables removed, records `launch.json`,
checks requested package files before starting, saves stdout/stderr/client
logs and checks actual load evidence after exit. Missing assets, failed probes,
missing screenshots, renderer errors and timeouts fail the script. `-DryRun`
validates paths and prints the complete launch manifest without writing or
starting the client. Defaults use UNC world roots, never the mapped X: drive.
Use `-WorldRoots` to select a local cache or later asset iteration explicitly.

```powershell
$review = '<worktrees>\integration\tools\world-review\Launch-WorldReview.ps1'
$params = @{
    Client = '<worktrees>\target-integration\release\mercs-client.exe'
    Archive = '<repo>\ref_env\installed-tree\Program Files\Activision\Mercenaries Titanium\MW2.PRJ'
    MechRoot = '<worktrees>\integration\assets\remake'
    Output = '<worktrees>\scratch-review\sig2-ground-on-01'
    Scene = 'sig2scn1'
    Relief = '1'
    Compare = $true
}
& $review @params -DryRun
& $review @params
```

`-Compare` renders original then remade world geometry with all other choices
held fixed. Select `-Textures remade` independently to review world textures;
archive actor textures stay original. Use `-Relief off` for true ground-detail
off (`0` means the detailed rule with zero amplitude, not off), and `-Relief 1`
for on. **`-Relief` takes any strength** (N09): the Options row's number, not
metres; `-Relief 20` and `-Relief 30` are the owner's stronger ground.
`-ReliefRecipe 6` (the default, R9) is recipe 5 with real cliffs cut through
the play area: risers past the AI's 40 degrees in broken bands, none within a
clearing's reach; `-ReliefCliffs <height>,<frequency>,<steepness>` (defaults
`1,0.5,0.5`) shapes them, and `-Levers @{ MERCS_RELIEF_CLIFF_TEXTURING='relief' }`
textures them by T6's rule as the rest of the ground. `5` (R8) is recipe 4
with ridges, troughs and hills in the play area (`-ReliefFeatures`). `4` (T5)
is recipe 3 with the masks' rise held at
500 m at every strength and no relief in the Solaris arenas or on the space
stations. `3` (N16) varies the ground by region: plains,
rolling ground and steeper hills with soft borders, its rise widening with the strength. `2` broadens the forms past
the slope cap everywhere, as N09 did; `1` holds the amplitude at the cap, as
the reviewed wave 3 build did, where 20 and 30 draw the same ground. `-SlopeBand map` (the default) takes each material
pair's own steep band (Luthien's 15-30) on the **relief ground**; a band such as `5,12` overrides every
pair there (`MERCS_RELIEF_STEEP`). `-SheetBand` does the same for the archive's
faces and the authored and remade sheets (`MERCS_SHEET_STEEP`, T5); before T5 the
one band moved both, so a run that meant both now passes both. The flight's log line `relief: ...` names the amplitude asked, the one in
force, the cap, the breadth and the recipe. `-Mode Flight` launches the same case interactively; `-Mode Probe` runs
all probes. Every process has a timeout, default 900 seconds. A flight may use
`-TimeoutSeconds 3600`. The launcher changes no caller environment or settings.

`-Preset Classic` applies the Classic rule/presentation overrides, while the
explicit review choices (geometry, relief and renderer) still apply.
**Since B12 Classic flies the archive's Mechs and cockpit**
(`MERCS_MECHS=archive`; the owner's note 4 of stage 7): the remade interior
follows the remade Mech, so the archive's cockpit shell is drawn, and the
Catapult check asks for the archive Catapult (`flying ... (cat00std on
catapult)`) rather than its package; `-Levers @{ MERCS_MECHS='remade' }`
draws the remade under Classic for a comparison. **Since B13 Enhanced's own
column draws the remade Mechs** wherever a chassis has a package under
`-MechRoot`, and the archive's elsewhere (the owner's Q13 of stage 8), so
the launcher no longer sets `MERCS_MECHS` for an Enhanced flight: it flies
what a player without the launcher flies, and the Catapult check asks for
its package unless a lever says `archive` (`-Levers @{ MERCS_MECHS='archive' }`
for the archive's under Enhanced). **`-MechRoot` sets `MERCS_REMAKE`**,
which comes first; without it the client looks for a `remake` folder beside
its executable (a copy of `assets/remake`, since B14, ADR 0083), then the
build tree's `assets/remake`, and logs which (`remake: packages from ...`).
The shell's rooms, music, soundtrack, thunder and world packages are found
the same way since B15 (*A build that runs on its own*, below).
Classic also reads the
light amplification (`l`) back over the whole picture (`MERCS_THERMAL=whole`);
Enhanced reads it through the remade cockpit's glass, the interior glowing
at 1.5 since B13 (the owner's Q12 of stage 8; `-Levers @{ MERCS_THERMAL='whole' }`
for the original's, `@{ MERCS_THERMAL_GLOW='0.6' }` for B12's first glow, `0`
for none; ADR 0063, ADR 0071). Classic plays the original's walk cycle
(`MERCS_MECH_GAIT=classic`, `RULE` 83's Recovered; since round nine, before
which the block flew the default career's planted walk) and Enhanced plants
the feet (ADR 0109); `-Levers @{ MERCS_MECH_GAIT='planted' }` compares.
**Classic's rules are Classic's whole column since round eleven**: the block
sets the city roofs bare (`MERCS_ROOF_TIERS=classic`; before, it flew
Enhanced's raised tiers solid and undrawn), the weapons' pace, the walk-off,
the missiles' crawl, bet2's tank and the flat floor at Classic's strength
(`MERCS_RELIEF=classic`), so the client logs "the flight is Classic", not
Custom. `preset_restart`'s test resolves the block to `Rules::CLASSIC` and
names any column a later rule leaves out; a Classic flight whose log still
says Custom is warned of. Enhanced's raised tiers are drawn by the dressing
alone, so an Enhanced flight at the default `-Dressing off` stands them
solid and undrawn on bet1 to bet5: the launcher warns, and `-Dressing on`
draws them.
Classic's nearest filter keeps original world textures;
this is expected, not a load failure. Enhanced uses linear filtering. Defaults
pin mips on, sRGB lighting and dressing off. `-Sky` defaults to the preset's
sky (S7): the modern sky under Enhanced, where the mission has a planet's dome,
and the original's under Classic; `-Sky original`, `remade` or `modern` sets
it over the preset. Choose `-Mips`, `-Light` and `-Sky` explicitly for their
separate reviews. `-Falls` likewise defaults to the preset's (W7): the modern
near-field rain, snow and ash, and the rain maps' lightning, under Enhanced,
and the original's recovered falls under Classic; `-Falls none`, `recovered`
or `modern` sets them over it. `-Lightning off` turns the lightning off, and
`-LightningAt <seconds>` adds a stroke at that time for a review.

`-Renderer cpu` is diagnostic: the CPU stage draws original world faces even
where remade terrain-sheet collision is active. The client and launcher warn
about this mismatch. GPU is required for visual review of remade world assets.
With ground detail off the terrain sheets intentionally stay original; the
structures still draw remade. Logs identify actual package paths and matched
POLY names, as well as `catapult drawn from its package`.

The stage A default world path was the executable's compile-time worktree's
`imports/remake/world/packages`; the integration tree had no imports link.
That missing path could silently yield zero packages. No loader requires X:,
and a mapped-drive failure has not been established. These scripts avoid both
implicit worktree paths and mapped-drive assumptions.
Stage B adds `-Dressing on`, `-GrasslandMultiplier 4`,
`-PropTransitions on` and an optional absolute `-DressingCache`. The launcher
requires actual drawn-prop evidence for an Enhanced GPU flight. Grass x4 is
candidate density before the population cap, not a fourfold final count;
desert density stays x1. Use off/on pairs to inspect transitions and support.
N10: `-PropTransitions` takes `morph` (the default: the nested library's
geomorph), `dither` (D3b's blocks, the reviewed look) or `off`, and
`-PropScale` the grass tufts' and shrubs' drawn size (`1.3` by default;
the candidates are `1.15`, `1.3` and `1.5`; `1` is the reviewed size; or
`<grass>,<shrubs>`). `n10_approach.py` runs the client harness's
camera-approach review (`dressing::approach::stereo_lod_approach`) per
prop kind and transition at the stand-in's 2364-pixel eyes, summarises
its detached arrivals and builds side-by-side clips (off | dither | morph).
N21: `-PropSnags` takes `full` (the default: a dead snag draws its level 0
at every level), `kept` (its coarser levels keep every branch as cheaper
tubes) or `n10` (N10's levels, which drop the thinnest branches); it acts
under the morph only.
`n10_approach.py --kinds snag --scene lut4scn1 --modes off morph-n10
morph-kept morph-full` makes the snag's clips, and its summary adds what
each change of level adds over the whole level-only sequence (`emerged`).
Fog defaults to N11's 2.5 distance multiplier (1.25 km) with the `smooth`
ramp; `-FogCurve linear` or `haze` are the other candidates, `-FogTuning 1.5`
is wave 3's 750 m, `-FogTuning legacy` restores the prior distance and line,
and `-FogDistance` overrides the range. The far distance now reaches the
fog (`-FogFar fog`); `-FogFar record` keeps the far as before N11, which
16 scenes author short of 1.25 km. Lit night windows default to
`-WindowTints mixed` (warm yellow, harsh white, light cyan); `warm` is wave
3's one colour. Fly-Wave3B.ps1 keeps the frozen wave 3 build's 1.5. Window
materials, slope materials, smooth sheet normals and VR comfort controls
are explicit parameters. These are review candidates, not owner-approved looks.
Use Fly-Wave3B.ps1 -Case mission-sig2 for the mission's authored Pegasus.
Visual comparison cases explicitly select Catapult. Probe dispatch uses the
authored roster regardless of a --mech argument; the launcher records this.

Wave 4 (N04) adds a shading review. `-Mode Probe -ProbeName shading-review`
renders fixed cameras whatever the levers (overview, `along-left` and
`along-right` at a Mech's eye, G4b's `material-wall` and a 16-frame distance
sweep out from it through both sheet-level transitions), with the ground
detail off or on, and prints the frame's dynamic lights. `-ReviewViews
'name:ex,ey,ez,tx,ty,tz;...'` adds cameras in archive units; `-ReviewClip
'along-left,60,9'` renders that view 60 times, 9 ticks apart, as the mission
steps. `-ShadingDebug albedo|normal|bumped|mask|light|face|blend` draws one channel
of the Enhanced world and ground shaders instead of the scene (default
`off`). `-Lights off` removes the dynamic point lights (`MERCS_LIGHTS`), and
`-LightGate face` restores the per-face light box on remade sheets
(`MERCS_LIGHT_GATE`, default `mesh`). All four are pinned in every launch.

Wave 5 (D5) gates the archive's geometry too under `-LightGate mesh` (the
owner's Q9): every ordinary draw is lit by the lights that reach its mesh,
per fragment. `-LightGate sheets` keeps N04's gate on the remade sheets
alone; `face` neither. `-ReviewImpacts` stages lit impacts for the shading
review, `'x,y,z'` in archive units or `'material-wall@ahead,across,up'` in
metres from a view's target, `;` between (`MERCS_REVIEW_IMPACTS`). The
probe prints a census of the archive's faces it draws (by span, those a
light's box holds and those straddling its side), and with
`MERCS_LIGHT_GATE_STATS=1` the gate's figures for its views, with the
ordinary draws a light reaches.

Wave 4 (N18) adds `-Shadows modern|draped|off`: the shadow map from the
mission's key light (Enhanced's default), the original's footprint shadows
draped on the support (Classic's default, and Enhanced's control, which
draws the launch base's frame), or none. The default `preset` leaves
`MERCS_SHADOWS` unset so the flight's preset chooses. The map's shape has
levers of its own, unset by the launcher: `MERCS_SHADOW_CASCADES`,
`MERCS_SHADOW_SIZE`, `MERCS_SHADOW_DISTANCE` (metres), `MERCS_SHADOW_SPLIT`,
`MERCS_SHADOW_SOFTNESS` and `MERCS_SHADOW_PROPS` (ADR 0045, section 12).

`-MaterialBlend landform|noise|mask` turns on N12's material blend pilot
(`MERCS_MATERIAL_BLEND`, default `off`; ADR 0047 decision 22): on the SIG
maps a second ground material (ROG1GRO3's gravel) is blended into the
laterite where recipe 3's hills are (`landform`; `-MaterialBlendLandform
rolling|plains` for another landform), where a procedural noise says
(`noise`), or where an authored PNG's red channel says (`mask` with
`-MaterialBlendMask <png>`, stretched over 12.8 km about the start).
`-MaterialBlendEdge` (0-1, 0.5), `-MaterialBlendVariation` (0-1, 0.2),
`-MaterialBlendRepeat` (metres, 23), `-MaterialBlendTurn on|off` and
`-MaterialBlendPartner <recipe>` are its controls, all pinned in every
launch, and `-ShadingDebug blend` draws its weights. A requested blend on a
SIG map must print `material blend ready:` or the launch fails.

`-TerrainVariety on|off` is M8's relief-ground variety (`MERCS_TERRAIN_VARIETY`,
default `on`; ADR 0048 section 14): with ground detail on, the floor's
material varies by height (`-TerrainHeight`, valley floors take the family's
darker variant, high ground a paler tone), by shape (`-TerrainShape`, rock on
ridgelines, the variant and a darker tone in troughs) and in broad patches
(`-TerrainPatches`), each 0 (off) to 2 (1 by default), and its tiling is
broken by variants per cell (`-TerrainVariants <metres>|off`, 32: each cell
turned, mirrored and offset) and a slow drift of brightness and saturation
(`-TerrainMacro`, 0-2, 1). `-TerrainEdge` (0-1, 0.5) is how crisply the
layers' heights lead a join. `-TerrainVariety off` is the ground before M8.
`-TerrainVarietyDebug weights|ground|samples` draws the relief ground as the
parts' weights, in one colour, or as its texture samples. All are pinned in
every launch; a launch with the relief on warns when no `terrain variety
ready:` line is logged (a floor without a slope pair draws none).

`-SheetVariety on|off` is M9's (`MERCS_SHEET_VARIETY`, default `on`; ADR
0049's M9 section): the same variety on the remade terrain sheets alone
(sig2's canyon, the lut3/lut4/lut6 valley with L8's packages in
`-WorldRoots`), selected by the sheet's draw, never by its image, so the
archive's faces and sheets and every structure dressed in a ground image
draw as before. It draws where M8 does and takes M8's strengths; its height
and shape come from the sheets' own surface. `-SheetVariety off` is today's
sheets. `-TerrainVarietyDebug sheets` draws the remade sheets in one colour
(a mask), and `weights` and `samples` cover them too. A launch that draws
remade sheets warns when no `sheet variety: on` line is logged.

`-IceSheen off|<0-2>` is P9's (`MERCS_ICE_SHEEN`, default `1`; ADR 0048
section 14, *Ice its own family, and its slight sheen*): a slight sheen on
ice materials alone (`SPAICE1`, the space stations' floors and terrain),
the sky's colour at the horizon toward grazing angles and a soft highlight
about the sun's reflection; `off` is the look before. Each ice material
logs `ice sheen: SPAICE1 at <strength> ...`. Snow (`IVA1GROU`) and every
other material take none.

`-VrTrace on` (with `-Vr on` or `-Vr stand-in`) sets `MERCS_VR_TRACE` to
`vr-trace.csv` in the flight's output folder: one row a VR frame with its
pacing, the runtime's raw views and flags, each stage of their placing and
the simulation's steps (N07; ADR 0046, section 14). Summarise one with
`python vr_trace_report.py <folder>\vr-trace.csv`. Its pacing times are the
traced machine's wall clock, not a controlled benchmark. `-VrHead sway`
gives the stand-in a slow 5 cm, 3 degree sway for small-motion checks.
`-VrShot <frame>` moves the stand-in's eye check and PNGs from frame 90 (still
inside the opening fade) to a later frame, and `-VrRate <hz>` sets the
stand-in's rate (90 by default; a rate the client cannot keep is the
trace's positive control for skipped periods). Stand-in frames are not
reproducible from run to run (the sky scrolls and lamps blink with the
simulation's time): compare them within a run, not across runs.

## The modern sky prototype (N13)

`capture_sky_modern.py` runs matched `--selftest` captures with every lever
pinned, one run per scene, view (`sun`, `away`) and sky variant
(`original`, `remade`, `modern`, `march`, `storm`, `overcast`, `taps`,
`nodistant`, `nearest-modern`, ...), and checks each log for the package,
the sky's activation and renderer errors. `sky_modern_sheet.py` puts the
variants side by side with their RGB counts; `compare_runs_rgb.py` compares
two runs' frames in RGB (the lever-off and Classic controls);
`sky_taps_report.py` reads `MERCS_SKY_DEBUG=taps` frames into samples a
pixel; `clip_sky_modern.py` renders the shading review's fixed Mech's-eye
camera as a clip while the mission steps. See
[the sky and distant silhouettes](../../docs/world-assets/sky-and-distant-silhouettes.md).

## Headset flights: recorded, replayed and read (2026-10-12)

The owner's flights are launched by a `Fly-*.ps1` in
`..\scratch-owner-review\` with `-RecordFlights`, so each folder holds
`remade\vr-trace.csv` and `flights\<n>-<scene>.flight.json`.

- `Replay-StandIn.ps1 -Client <exe> -Out <new folder> -Flight <flight.json>
  [-Seconds 80] [-Eye 2364x2364] [-Lever NAME=value ...]` replays a recorded
  flight on the stand-in headset under the owner's settings (the launcher's
  environment, by `-DryRun`), with the frame trace on. Levers worth passing:
  `MERCS_LIT_SPLIT=<ms>` (the lit and cockpit phases by part),
  `MERCS_SHADOW_PROFILE=1`, `MERCS_COCKPIT_SCREEN_PROFILE=1`,
  `MERCS_LIGHT_GATE_STATS=1`. Its frames are paced by the wall clock, so
  compare figures, not pixels; pixel identity is the self-test's
  (`scratch-p1/selftest.sh`, five explosions staged).
- `flight_compare.py <trace.csv>...`: the GPU's busy time, missed frames,
  the step stalls and the particles, per flight.
- `flight_combat.py <trace.csv>...`: combat frames (particles over 0.5 ms)
  against quiet ones, each phase's mean: the table the flight record keeps.
- `flight_missed.py <trace.csv> [skip]`: each missed frame's cause and the
  misses per 10 s.
- `flight_window.py <trace.csv> <from> <to> <per>`: a window of frames
  aggregated, to read one fight.

A stall between frames (the trace's `end_done_ns` to the next
`wait_start_ns`) is outside what the trace times; the client logs it past
20 ms (`vr: ... between frame ... handed back`, `vr: the runtime's events
took ...`).

## The release's texture layout (P7, 2026-10-15; keyed by recipe, P8)

The remade world textures reach a player's device as BC7 blocks, from three
places, looked in this order (ADR 0047 decision 10):

**Every block is keyed by what made it** (P8, key layout 3, `MBC7` version
3): a remade map by its recipe's digest, the pixel key of the original it
remakes, the size and which map it is (albedo, normal, ORM, or a second
material's surface); a map no recipe made, by its texels. So a flight looks a
material's blocks up **before** it makes the texture: when every map is
held, nothing is generated and nothing is written to the texture cache
(`%LOCALAPPDATA%\OpenMercs\texture-cache`, which then holds only what a
flight with BC7 off, a device without BC, or the 1024 tier reads). A file of
an earlier layout never reads. A flight's lines say it: `textures: all N
handed to the device ..., K found as BC7 blocks by their recipe; G textures
generated in all, W bytes written to the texture cache`, and the BC7 line's
`F found by their recipe before any texture was made; E kept in the
player's cache (B bytes)`. A map not held is made from its recipe as
before, and a line names the recipe.

1. **The shipped folder**, `texture-cache-bc7` beside `mercs-client.exe`
   (`-ShippedTextures <dir>` / `MERCS_TEXTURE_COMPRESSION_SHIPPED` points
   elsewhere, `off` reads none). Read only. It holds:
   - `<key>.bc7z`, one a map: the 275 maps at 2048 that trace none of the
     original's pixels (P8's bake, 907,946,482 bytes; 56 of them M8's
     variants in their family's tone), each packed losslessly (deflate) and
     unpacked at load to the very blocks. A plain `<key>.bc7` reads too; a
     file of an earlier key layout (P6's and P7's bakes) does not.
   - `traced.json`: the 156 maps that trace the original's pixels (ADR 0047
     decision 7, the owner's Q20 option (b)). They are never shipped; the
     list names each one's key, recipe, slot, colour and keyed flags, size,
     the pixel key of its original and a scene whose world binds it.
   - `manifest/<scene>.json`: what each scene's bake found (kept for the
     record; the client does not read it).
2. **The player's cache**, `%LOCALAPPDATA%\OpenMercs\texture-cache-bc7`
   (`MERCS_TEXTURE_COMPRESSION_CACHE` elsewhere): plain `<key>.bc7` files.
   The traced maps are built into it once from the player's own archive: at
   the shell's start, with a bar along the foot of the screen, or by
   `mercs-client --prepare-textures` (a bar on the console), which
   `-PrepareTextures` runs before a review run. It skips maps already held,
   resumes after a quit, and stops while a mission flies.
   **Old files are pruned** (P9, ADR 0047 decision 10, *The old caches
   pruned*): at the shell's start, level 1, what nothing reads any more
   (older recipes' textures, earlier layouts' block files;
   `MERCS_TEXTURE_CACHE_PRUNE=off` skips it). `-PruneTextureCaches 1|2|3`
   runs `mercs-client --prune-texture-caches <N>` in place of the run: a dry
   run listing every file of both caches with its class into
   `prune-dryrun.log` and the totals on the console; `-PruneRemove` removes
   levels 1 to N after the listing (`prune-remove.log`). Level 2 adds what
   only a non-default lever reads (other variant tones, the window lever
   off), level 3 the textures only BC7 off reads, held back until the
   first-run build has finished. `sky/`, the 1024 textures, the current
   layout's block files and the shipped folder are never touched. Point it
   at another cache with `-Levers @{ MERCS_TEXTURE_CACHE='...';
   MERCS_TEXTURE_COMPRESSION_CACHE='...' }`.
3. **The encoder**, for anything in neither: today's path, kept in the
   player's cache. A traced map met here is named on the log.

Making the shipped folder: per scene, `-Mode Probe -ProbeName bc7-bake
-BakeOut <folder> -Dressing off` (or `mercs-client --probe bc7-bake <scene>`
with `MERCS_BC7_BAKE_OUT`) under the flight's levers. Each run bakes the
scene's untraced maps packed, lists its traced ones and seals the folder:
`traced.json` is rewritten from every manifest, and no traced map's blocks
stay. Copy the folder beside the executable as `texture-cache-bc7`
(`tools/package-client.ps1 -ShippedTextures` does, with everything else a
build run without the launcher needs: *A build that runs on its own*,
below). Re-bake
when a recipe, the generator, the encoder (`ENCODER_VERSION`), the levels'
rule (`CHAIN_VERSION`) or a default lever (window, slope, size, the
variety's tone) changes; a map the folder misses is made and encoded once on
the player's machine, which is safe but slow. P8's scripts (`bake-all.sh`,
`run_p8.py`, `bake_slots.py`) are on the share in `p8/tools`, and P9's
(the same with the owner's flight environment, both world roots, and
`compare_bakes.py`) in `p9/tools`; the bake's texture cache is a scratch
folder it fills and can be deleted after. The current shipped folder is
`p9/bake-2048-20261018` (275 maps, 865.7 MiB).

## A build that runs on its own (B15, 2026-10-25)

The owner's Q18 of stage 10: "We'll want to bundle the shell's rooms assets
properly. they're required by the exe." A copied `mercs-client.exe` finds
each folder it reads at run time in this order: its lever where set and not
empty; a folder of its name beside the executable; the build tree's,
baked in at compile time (`crates/mercs-client/src/bundled.rs`, ADR 0083's
amendment). Each logs where it found its folder once:
`bundled: <what> from beside the executable, <path>` (or `from <LEVER>`,
`from the build tree`, `not found`); the Mechs keep B14's
`remake: packages from ...`.

| Beside the exe | From the tree | Lever over it | Size |
|---|---|---|---|
| `remake/` | `assets/remake` | `MERCS_REMAKE` (`-MechRoot`) | 50.5 MiB |
| `shell-environments/<room>/runtime/` | each room's `runtime` in `assets/shell-environments` | `MERCS_SHELL_ASSETS` | 1,480.7 MiB |
| `shell-music/` | `assets/shell-music` | `MERCS_SHELL_MUSIC` | 22.7 MiB |
| `soundtrack/` | `assets/soundtrack` | `MERCS_MISSION_MUSIC` | 61.5 MiB |
| `sounds/` | `assets/sounds` (the thunder and the tree fall) | `MERCS_SOUNDS` | 2.0 MiB |
| `world-packages/NN-<name>/` | `-WorldRoots`, in order (the tree's `imports/remake/world/packages` otherwise) | `MERCS_WORLD_ASSETS_DIR` (`-WorldRoots`) | 528.2 MiB (stage 12b's three) |
| `texture-cache-bc7/` | `-ShippedTextures` | `MERCS_TEXTURE_COMPRESSION_SHIPPED` | 885.3 MiB (p11's) |
| `mercs-smacker.exe` | the build's `OUT_DIR` | `MERCS_SMACKER_HELPER` | 0.1 MiB |

The world is drawn remade only under `MERCS_WORLD_ASSETS=remade` and the
shipped maps read only under `MERCS_TEXTURES=remade`, as before; the
launcher still names the Mechs and the world roots by lever, so its flights
are unchanged.

**Packaging**: `tools/package-client.ps1 -Output <new folder> -Target
<cargo target dir> [-Exe <a renamed copy>] [-ShippedTextures <bake>]
[-WorldRoots '<root>;<root>;...']` copies the exe, the media helper it was
built with (its path is baked into the exe), every folder above from the
tree it lives in, the libsmacker source and licence and libopus's licence
(`licences/`), and writes `package.json` (what came from where, file
counts and bytes). Stage 12b's flight set comes to 887 files, 3,074.5 MiB.
From Git Bash name the share as `X:/...`. **Checking**:
`tools/check-client-package.ps1 -Package <folder> -Archive <MW2.PRJ>
-Output <new folder>` starts the packaged exe with only the archive set:
`--selftest-shell-deployment` (every screen docked and deployed, so the four
rooms load through the shell's loader, and the takeoff movie plays through
the helper), `--selftest-music`, and `--selftest <scene> --mech catapult`
for `wol1scn1` (rain: the thunder) and `sig2scn1` (the remade canyon). It
writes `checks.json` and exits 1 when any folder came from anywhere but
beside the exe. It is a GPU client: run it alone.

## Restart as the other preset (X1, 2026-10-18)

A `-Mode Flight` flight offers **Restart as Classic** (an Enhanced flight)
or **Restart as Enhanced** (a Classic one) on the mission menu, `Esc`
(ADR 0031, *Restart as the other preset*). Nothing in a flight script is
needed: the restarted flight keeps every lever the launch set except those
that only restate the launch preset's column, so `-Preset Classic`'s block
does not follow a restart as Enhanced, and `-Sky`,
`-Levers @{ MERCS_DURABILITY='3' }` and the like do. **A restart as Classic
flies the archive's Mechs and cockpit** (B12), so the Enhanced flight's
remade Mechs do not follow it; a restart from a Classic launch into
Enhanced draws the remade (Enhanced's column since B13; the archive's
before).
The window shows
"please wait, switching..." while the mission loads again; in a headset the
view fades to black and back in. A recording (`-RecordFlights`) closes with
the attempt and a new one starts. For frame evidence,
`-Levers @{ MERCS_PRESET_RESTART='<frame>,<frames>' }` takes the switch at
that frame as if confirmed and closes the restarted flight after
`<frames>` frames (a test hook, not a setting); with `MERCS_WINDOW_SHOT`
the restarted flight's frames are `window-restart1-<frame>.png`.
