#requires -Version 5.1
# OpenMercs: the GTX 960's frame census (lane frame960, fleet round five).
# Written by Claude. Runs ordinary flights on the fleet's flight build
# (fleet-8b2d6dc8.exe, -Exe) at 1920x1080 and keeps every run's logs; the analysis
# is done from the logs (census960.py on the PC that sent this).
#
#   .\census960.ps1 -Cases city,sig2-win -Variants 'base|noshadow:MERCS_SHADOWS=off'
#   .\census960.ps1 -List
#
# Kinds of case:
#   selftest  --selftest <scene> (or --selftest <scene> --replay <flight>)
#             under MERCS_SELFTEST_PROFILE with the GPU's timers a row a
#             pass, the hold off (so the CPU's phases and the whole frames
#             are the frame's, the GPU idle gaps one row, `between`).
#             Always the cockpit view (the profile composes it).
#   window    the windowed client playing a scripted scene (--scene: a
#             standard-run flight replayed, the camera in the cockpit or
#             outside) with MERCS_GPU_TIMERS=parts, MERCS_VSYNC=off and
#             MERCS_FRAME_LOG: the flight's own loop, which never waits on
#             the GPU, so a frame's interval is the slower of the CPU's and
#             the GPU's.
#             **The relief ground** (flight6, 2026-11-04): a replay builds
#             its mission under the recording's own ruleset and relief
#             recipe (`campaign::pin_ruleset`, `relief_recipe::pin`), never
#             the environment's, so a standard-run flight (recorded before
#             N09 with the relief off) draws the flat floor however
#             MERCS_RELIEF_* are set: the owner's desk census of
#             2026-11-04 13:04 read ground 0.00 in every bet1 window run.
#             The bet1 scenes now replay bet1scn1-relief.flight.json, a
#             flight of the owner's on the fleet's build (Enhanced, the
#             Catapult, relief recipe 7, roof tiers 2), which builds the
#             ground a flight draws. The lut4 and sig2 scenes and the
#             *-replay self-tests replay the standard run's script recorded
#             again with the relief (<map>-standard-relief.flight.json,
#             record_relief.py, lane cpu960); the *-replay-flat cases keep
#             round five's flat recordings. sig2's is its -portable twin: the
#             same inputs, with the checkpoints of the portable maths (ADR
#             0317), which moved that flight alone from 59 s on. A run that draws no relief says
#             so (`NO RELIEF GROUND`).
#
# The census folder's `flights\` (on the test PC,
# <Root>\census960\flights) holds tools/perf/standard-run's
# recordings and tools/perf/census960/flights' relief ones.
#   net       a loopback server on FRE2 (127.0.0.1 only), three bots and the
#             windowed client flying a recorded flight through the network
#             path, the client timed as a window case. FRE2 is an arena
#             with no floor ("relief: none under fre2scn1: the scene draws
#             no floor"): its ground row is 0 in a flight too.
#   probe     --probe debris-review bet1scn1 with the cost run's levers (the
#             staged heavy fight; time960-fleet.ps1's recipe).
#
# -Variants 'label:K=V;K=V|label2:K=V': each case once per variant; with
# -Repeats 2 the second pass runs the variants and the cases in reverse
# order. 'base' (no levers) is the control. -Exe names the client in the
# package's folder; a variant's EXE=<file> runs another one.
param(
    [string]$Cases = 'city',
    [string]$Variants = 'base',
    [int]$Repeats = 2,
    [int]$Seconds = 20,
    [ValidatePattern('^[0-9]+x[0-9]+$')][string]$Resolution = '1920x1080',
    [string]$Tag = '',
    # The client to time, in the package's folder (another lane's build
    # beside the flight build, e.g. fleet-light-cull-<sha8>.exe), or a
    # rooted path.
    [string]$Exe = 'fleet-8b2d6dc8.exe',
    # The fleet build's folder: its server, bots and remake packages.
    [string]$Fleet = 'C:\OpenMercs\fleet-8b2d6dc8',
    # The package (the archive, the city's props, the shipped textures),
    # the census folder (scenes, flights, results; default <Root>\census960)
    # and the remade Mechs (default <Fleet>\remake): another PC's copies,
    # e.g. this census run on the PC that sent it (lane cpu960).
    [string]$Root = 'C:\OpenMercs\package',
    [string]$Here = '',
    [string]$Remake = '',
    [switch]$List
)
$censusDir = if ($Here) { $Here } else { Join-Path $Root 'census960' }
$remakeDir = if ($Remake) { $Remake } else { Join-Path $Fleet 'remake' }
$stamp = Get-Date -Format 'yyyyMMdd-HHmmss'
$results = Join-Path $censusDir "results\$stamp$(if ($Tag) { "-$Tag" })"
New-Item -ItemType Directory -Force -Path $results | Out-Null
Start-Transcript -LiteralPath (Join-Path $results 'console.txt') | Out-Null
$ErrorActionPreference = 'Stop'
$started = Get-Date
# Not `$exe`: PowerShell's names ignore case, so that overwrote -Exe. A
# rooted -Exe (a lane's build in its own folder) is taken as it is.
$exePath = if ([IO.Path]::IsPathRooted($Exe)) { $Exe } else { Join-Path $root $Exe }
$prj = "$root\game\Program Files\Activision\Mercenaries Titanium\MW2.PRJ"
$flights = Join-Path $censusDir 'flights'

# The launcher's Enhanced flight (as time960-fleet.ps1, checked against
# Launch-WorldReview.ps1 -DryRun at a82db743), this build's Mechs. The
# grassland's eight passes since round twenty-two (the owner's dense meadow,
# ADR 0201), its budget the client's default (1,600,000 there); a variant
# MERCS_DRESSING_GRASS_GRASSLAND=4,MERCS_DRESSING_GRASS_BUDGET=400000 flies
# the meadow as it was.
$base = [ordered]@{
    MERCS_COCKPIT_MODE = 'active'; MERCS_DRAPE_LOCAL = 'on'; MERCS_DRESSING = 'on'
    MERCS_DRESSING_BUDGET = '2000000'; MERCS_DRESSING_GRASS_BURNT_FOREST = '1'; MERCS_DRESSING_GRASS_DESERT = '1'
    MERCS_DRESSING_GRASS_GRASSLAND = '8'; MERCS_DRESSING_SCALE = '1.5'; MERCS_DRESSING_SNAGS = 'kept'
    MERCS_DRESSING_TRANSITIONS = 'morph'; MERCS_DRESSING_WAIT = '1'; MERCS_EIGHT_BIT = 'off'
    MERCS_EMISSION = 'on'; MERCS_EMISSION_FOG = 'fogged'; MERCS_ENHANCED_HUD = '1'
    MERCS_FOG_CURVE = 'smooth'; MERCS_FOG_FAR = 'fog'; MERCS_FOG_TUNING = '2.5'
    MERCS_ICE_SHEEN = '1'; MERCS_LIGHTS = 'on'; MERCS_LIGHT_EXPOSURE = '0'; MERCS_LIGHT_GATE = 'mesh'
    MERCS_LIGHT_SPACE = 'srgb'; MERCS_MATERIAL_BLEND = 'off'; MERCS_MATERIAL_BLEND_EDGE = '0.5'
    MERCS_MATERIAL_BLEND_LANDFORM = 'hills'; MERCS_MATERIAL_BLEND_REPEAT = '23'; MERCS_MATERIAL_BLEND_TURN = 'on'
    MERCS_MATERIAL_BLEND_VARIATION = '0.2'; MERCS_OPENING_FADE = 'on'; MERCS_OPENING_FADE_PACE = 'even'
    MERCS_RELIEF_GROUND = 'on'; MERCS_RELIEF_RECIPE = '11'; MERCS_RELIEF_STEEP = 'map'
    MERCS_RELIEF_TEXTURING = '5'; MERCS_SCENE_LIGHTS = 'authored'
    MERCS_SHADING_DEBUG = 'off'
    MERCS_SHEET_NORMALS = 'smooth'; MERCS_SHEET_STEEP = 'map'; MERCS_SHEET_VARIETY = 'on'
    MERCS_SLOPE_MATERIALS = 'on'; MERCS_SLOPE_REPEAT = '16'; MERCS_SLOPE_SEAM = 'smooth'; MERCS_SLOPE_SEAM_WIDTH = '25'
    MERCS_TERRAIN_EDGE = '0.5'; MERCS_TERRAIN_HEIGHT_MATERIALS = '1'; MERCS_TERRAIN_MACRO = '1'
    MERCS_TERRAIN_PATCHES = '1'; MERCS_TERRAIN_SHAPE_MATERIALS = '1'; MERCS_TERRAIN_VARIANTS = '32'
    MERCS_TERRAIN_VARIANT_TONE = 'family'; MERCS_TERRAIN_VARIETY = 'on'; MERCS_TERRAIN_VARIETY_DEBUG = 'off'
    MERCS_TEXTURES = 'remade'; MERCS_TEXTURES_ACTORS = 'off'; MERCS_TEXTURES_BUDGET = '3072'
    MERCS_TEXTURES_SIZE = '2048'; MERCS_TEXTURES_WAIT = '1'; MERCS_TEXTURE_FILTER = 'linear'; MERCS_TEXTURE_MIPS = 'on'
    MERCS_VIEW_PITCH = 'centred'; MERCS_VR = 'off'; MERCS_WINDOWS = 'on'; MERCS_WINDOW_TINTS = 'mixed'
    MERCS_WORLD_ASSETS = 'original'; MERCS_WORLD_ASSETS_SHEETS = 'relief'; MERCS_WORLD_FAN = 'faces'
    MERCS_WORLD_RENDERER = 'gpu'; MERCS_WORLD_SHEET_LOD = 'on'
    MERCS_PRJ = $prj
    MERCS_REMAKE = $remakeDir
    MERCS_DRESSING_URBAN = "$root\city1\props-20261028"
    MERCS_DRESSING_ROOFS = "$root\city1\roofs-20261028"
    MERCS_TEXTURE_COMPRESSION_SHIPPED = "$root\shipped-bake-2048"
}
# The launcher's Classic preset's presentation (its dry run's difference
# from Enhanced) and, since round eleven, its rules: the self-test and the
# window flights are not recordings and pinned nothing, so city-classic and
# bet1-classic flew Enhanced's rules under Classic's look before, bet1's
# 331 raised roof tiers solid and undrawn among them (a recorded flight
# still pins its own).
$classic = @{
    MERCS_EIGHT_BIT = 'on'; MERCS_ENHANCED_HUD = '0'; MERCS_FADES = 'classic'; MERCS_CORNER_MARKS = 'classic'
    MERCS_DEATH_CARD = 'classic'; MERCS_LIGHT_FALLOFF = 'off'; MERCS_MECHS = 'archive'; MERCS_ROTOR = 'flipbook'
    MERCS_SKY = 'original'; MERCS_THERMAL = 'whole'; MERCS_VIEW_PITCH = 'level'; MERCS_WORLD_EFFECT_CARDS = 'recovered'
    MERCS_WORLD_FAN = 'original'; MERCS_FALLS = 'recovered'; MERCS_RELIEF = 'classic'
    MERCS_MECH_GAIT = 'classic'
    MERCS_ROOF_TIERS = 'classic'; MERCS_WEAPON_PACE = 'classic'; MERCS_WALKOFF_PUSH = 'classic'
    MERCS_MISSILE_LET_GO = 'classic'; MERCS_MISSILE_LEAD = 'classic'; MERCS_SPLASH_CROWD = 'classic'; MERCS_SHOT_GROUND = 'classic'; MERCS_ACTOR_GROUND = 'classic'; MERCS_TANK_DRIVE = 'classic'; MERCS_TANK_ARMOUR = 'classic'
    MERCS_LEG_LOSS = 'classic'; MERCS_ARMOUR_FACING = 'classic'; MERCS_CONVERGENCE = 'classic'
    MERCS_AI_LINE_OF_FIRE = 'classic'; MERCS_AI_WRECKS = 'classic'; MERCS_FLYERS = 'classic'
    MERCS_RETICLE = 'classic'; MERCS_MISSILE_LOCK = 'classic'; MERCS_DISABLE_ON_LEG = 'classic'
    MERCS_MISSILE_AIM = 'classic'; MERCS_RELIEF_AI = 'classic'; MERCS_AI_PROBE = 'classic'
    MERCS_AI_STEERING = 'classic'
}
# The self-test's own levers (fly960.ps1's), for selftest and probe cases.
$selftestLevers = @{
    MERCS_SELFTEST_DAMAGE = '1'; MERCS_SELFTEST_EXPLOSION = '0,0,-100000'; MERCS_SELFTEST_LOCK = 'scanned'
    MERCS_SELFTEST_PROFILE = '1'; MERCS_SELFTEST_PROFILE_GPU = 'on'; MERCS_SELFTEST_PROFILE_HOLD = '0'
    MERCS_LIT_SPLIT = '1000'; MERCS_SELFTEST_SECONDS = "$Seconds"
}
# The CPU frame's split in every kind of run (lane cpu960): `lit split:`
# lines of each part's mean every 900 frames, and the cockpit's screens'
# own CPU times (census960.py reads both; nothing printed a frame).
$cpuSplit = @{ MERCS_LIT_SPLIT = '1000'; MERCS_COCKPIT_SCREEN_PROFILE = '1' }
# The cost run draws 360 frames: its CPU split a line every 120.
$cost = @{ MERCS_DEBRIS_REVIEW_COST = '1'; MERCS_DEBRIS_REVIEW_COST_FIRE = '1'; MERCS_LIT_SPLIT_EVERY = '120' }
function Flight($name) { Join-Path $flights "$name.flight.json" }
function Scene($name) { Join-Path $censusDir "scene-$name.json" }
$table = [ordered]@{
    # Self-tests: the default held walk (throttle 1, turn 0.25, torso 0.5,
    # firing), cockpit.
    'city'        = @{ Kind = 'selftest'; Arguments = @('--selftest', 'bet1scn1', '--mech', 'catapult') }
    # bet2scn1 under its authored night: the street lamps and the masts'
    # beacons lit (lane bloom, ADR 0230).
    'city-night'  = @{ Kind = 'selftest'; Arguments = @('--selftest', 'bet2scn1', '--mech', 'catapult') }
    'city-classic'= @{ Kind = 'selftest'; Arguments = @('--selftest', 'bet1scn1', '--mech', 'catapult'); Preset = 'classic' }
    'desert'      = @{ Kind = 'selftest'; Arguments = @('--selftest', 'gra3scn1', '--mech', 'catapult') }
    'dunes'       = @{ Kind = 'selftest'; Arguments = @('--selftest', 'tra1scn1', '--mech', 'catapult') }
    'hills'       = @{ Kind = 'selftest'; Arguments = @('--selftest', 'dou1scn1', '--mech', 'catapult') }
    'canyon'      = @{ Kind = 'selftest'; Arguments = @('--selftest', 'sig2scn1', '--mech', 'catapult') }
    'base'        = @{ Kind = 'selftest'; Arguments = @('--selftest', 'lut4scn1', '--mech', 'catapult') }
    # Standard runs replayed under the profile (70 s, cockpit): the script
    # recorded again with the relief (record_relief.py, lane cpu960), and
    # round five's flat-floor recordings (`-flat`, tools/perf/standard-run).
    'city-replay' = @{ Kind = 'selftest'; Arguments = @('--selftest', 'bet1scn1', '--replay', (Flight 'bet1scn1-standard-relief')) }
    'sig2-replay' = @{ Kind = 'selftest'; Arguments = @('--selftest', 'sig2scn1', '--replay', (Flight 'sig2scn1-standard-relief-portable')) }
    'lut4-replay' = @{ Kind = 'selftest'; Arguments = @('--selftest', 'lut4scn1', '--replay', (Flight 'lut4scn1-standard-relief')) }
    'city-replay-flat' = @{ Kind = 'selftest'; Arguments = @('--selftest', 'bet1scn1', '--replay', (Flight 'bet1scn1-enhanced')) }
    'sig2-replay-flat' = @{ Kind = 'selftest'; Arguments = @('--selftest', 'sig2scn1', '--replay', (Flight 'enhanced')) }
    'lut4-replay-flat' = @{ Kind = 'selftest'; Arguments = @('--selftest', 'lut4scn1', '--replay', (Flight 'lut4scn1-enhanced')) }
    # The owner's own relief flight (97 s, its walk into the city from
    # about 35 s), replayed under the profile, cockpit (lane city-gpu).
    # Run it with -Seconds 97 to reach its end.
    'city-flight' = @{ Kind = 'selftest'; Arguments = @('--selftest', 'bet1scn1', '--replay', (Flight 'bet1scn1-relief')) }
    # The windowed flight loop on a scene, 60 s of a standard run.
    'bet1-cockpit'= @{ Kind = 'window'; Arguments = @('--scene', (Scene 'bet1-cockpit')) }
    'bet1-chase'  = @{ Kind = 'window'; Arguments = @('--scene', (Scene 'bet1-chase')) }
    'bet1-classic'= @{ Kind = 'window'; Arguments = @('--scene', (Scene 'bet1-classic')); Preset = 'classic' }
    'sig2-cockpit'= @{ Kind = 'window'; Arguments = @('--scene', (Scene 'sig2-cockpit')) }
    'sig2-chase'  = @{ Kind = 'window'; Arguments = @('--scene', (Scene 'sig2-chase')) }
    'lut4-cockpit'= @{ Kind = 'window'; Arguments = @('--scene', (Scene 'lut4-cockpit')) }
    'lut4-chase'  = @{ Kind = 'window'; Arguments = @('--scene', (Scene 'lut4-chase')) }
    # A net game's client on FRE2.
    'net-fre2'    = @{ Kind = 'net'; Arguments = @() }
    # The staged heavy fight (the debris review's cost run).
    'fight'       = @{ Kind = 'probe'; Arguments = @('--probe', 'debris-review', 'bet1scn1'); Levers = $cost }
}
$chosen = @($Cases -split ',' | Where-Object { $_ })
foreach ($c in $chosen) { if (-not $table.Contains($c)) { throw "no case $c (cases: $($table.Keys -join ', '))" } }
$variantList = @()
foreach ($v in ($Variants -split '\|' | Where-Object { $_ })) {
    $label, $rest = $v -split ':', 2
    $levers = @{}
    foreach ($pair in (($rest -split ';') | Where-Object { $_ })) { $kv = $pair -split '=', 2; $levers[$kv[0]] = $kv[1] }
    $variantList += ,@{ Label = $label; Levers = $levers }
}
$plan = @()
for ($r = 1; $r -le $Repeats; $r++) {
    $cs = [object[]]@($chosen)
    $vs = [object[]]@($variantList)
    if (-not ($r % 2)) { [array]::Reverse($cs); [array]::Reverse($vs) }
    foreach ($c in $cs) { foreach ($v in $vs) { $plan += ,@{ Case = $c; Variant = $v; Repeat = $r } } }
}
foreach ($p in $plan) { Write-Host "plan: $($p.Case) $($p.Variant.Label) repeat $($p.Repeat)" }
if ($List) { Stop-Transcript | Out-Null; return }

function Set-RunEnvironment([hashtable]$environment, [string]$dir) {
    foreach ($item in @(Get-ChildItem env: | Where-Object { $_.Name -like 'MERCS_*' })) { Remove-Item -LiteralPath "env:$($item.Name)" }
    foreach ($k in $environment.Keys) { if ($environment[$k] -ne '') { Set-Item -LiteralPath "env:$k" -Value $environment[$k] } }
    ($environment.GetEnumerator() | Sort-Object Name | ForEach-Object { "$($_.Name)=$($_.Value)" }) -join "`r`n" |
        Set-Content -Encoding utf8 (Join-Path $dir 'environment.txt')
}
# **A program's output into files, through pipes** (lane census-redirect,
# round seven): its standard output and error land in the same files with
# the bytes it wrote (UTF-8), but each through a pipe that .NET's thread pool
# copies into an ordinary file, as the launcher reads a flight's output
# (Launch-WorldReview.ps1). Start-Process's -RedirectStandardOutput, which
# the census used to start the server, the bots and the client, hands the
# program a file that is written through to the disk: on the R2 every line
# printed held the printing thread about 25 ms (round six, lanes cpu960 and
# print-stall: a frame of 25 ms or more at each line), where a pipe costs it
# 0.05 ms. The process returned is the program itself (its exit code, its
# tree for taskkill); Close-Logged finishes its copies once it has stopped.
$copiesOf = @{}
function Start-Logged([string]$program, [object[]]$arguments, [string]$out, [string]$err, [string]$workingDirectory = '') {
    $info = New-Object System.Diagnostics.ProcessStartInfo
    $info.FileName = $program
    # Joined with spaces, as Start-Process joins -ArgumentList (the census
    # quotes its own paths that may hold spaces).
    $info.Arguments = ($arguments -join ' ')
    $info.UseShellExecute = $false
    $info.RedirectStandardOutput = $true
    $info.RedirectStandardError = $true
    $info.WorkingDirectory = if ($workingDirectory) { $workingDirectory } else { (Get-Location).ProviderPath }
    # Unbuffered (1): each piece the pipe gives is in the file at once, as
    # it was with Start-Process's file, for a look at a run still going.
    $files = @($out, $err | ForEach-Object { [IO.FileStream]::new($_, [IO.FileMode]::Create, [IO.FileAccess]::Write, [IO.FileShare]::ReadWrite, 1) })
    try { $process = [Diagnostics.Process]::Start($info) } catch { foreach ($f in $files) { $f.Dispose() }; throw }
    $copiesOf[$process.Id] = @(
        @{ File = $files[0]; Task = $process.StandardOutput.BaseStream.CopyToAsync($files[0]) },
        @{ File = $files[1]; Task = $process.StandardError.BaseStream.CopyToAsync($files[1]) })
    $process
}
# The copies of a stopped program's output finished (its pipes end when it
# and anything that inherited them have exited) and its files closed.
function Close-Logged($process) {
    $copies = $copiesOf[$process.Id]
    if (-not $copies) { return }
    $copiesOf.Remove($process.Id)
    foreach ($c in $copies) {
        try { if (-not $c.Task.Wait(30000)) { Write-Host "   $($process.Id)'s output still open after 30 s: its file closed" } }
        catch { Write-Host "   $($process.Id)'s output: $($_.Exception.InnerException.Message)" }
        $c.File.Dispose()
    }
}
function Wait-Or-Kill($process, [int]$limit, [string]$what) {
    if (-not $process.WaitForExit($limit * 1000)) {
        Write-Host "   $what still running after $limit s: stopped"
        & taskkill.exe /T /F /PID $process.Id | Out-Null
    }
}
$saved = @{}
# Every process this census started, stopped at the end if still running:
# only its own (another lane's server or bots on the same PC are left be).
$startedHere = New-Object System.Collections.ArrayList
foreach ($item in @(Get-ChildItem env: | Where-Object { $_.Name -like 'MERCS_*' })) { $saved[$item.Name] = $item.Value }
$n = 0
try {
    foreach ($p in $plan) {
        $n++
        $e = $table[$p.Case]
        $dir = Join-Path $results ("{0:D2}-{1}-{2}-r{3}" -f $n, $p.Case, $p.Variant.Label, $p.Repeat)
        New-Item -ItemType Directory -Force $dir | Out-Null
        $environment = @{}
        foreach ($k in $base.Keys) { $environment[$k] = $base[$k] }
        if ($e.Preset -eq 'classic') { foreach ($k in $classic.Keys) { $environment[$k] = $classic[$k] } }
        if ($e.Kind -in @('selftest', 'probe')) { foreach ($k in $selftestLevers.Keys) { $environment[$k] = $selftestLevers[$k] } }
        else {
            $environment['MERCS_GPU_TIMERS'] = 'parts'; $environment['MERCS_VSYNC'] = 'off'
            $environment['MERCS_FRAME_LOG'] = Join-Path $dir 'frames.csv'
        }
        foreach ($k in $cpuSplit.Keys) { $environment[$k] = $cpuSplit[$k] }
        if ($e.Levers) { foreach ($k in $e.Levers.Keys) { $environment[$k] = $e.Levers[$k] } }
        $environment['MERCS_RESOLUTION'] = $Resolution
        # A variant's `EXE=<file>` runs that client of the package's folder
        # instead (a build against its base in one invocation).
        $runExe = $exePath
        foreach ($k in $p.Variant.Levers.Keys) {
            if ($k -eq 'EXE') { $runExe = Join-Path $root $p.Variant.Levers[$k] } else { $environment[$k] = $p.Variant.Levers[$k] }
        }
        # Every self-test frame's GPU rows (`profile.csv`, one line a frame,
        # frame / 60 the run's second); a variant's MERCS_GROUND_TALLY=run
        # writes the tally's lines (the device's counts with
        # MERCS_GROUND_TALLY_GPU=1) into the run's folder (lane city-gpu).
        if ($e.Kind -in @('selftest', 'probe')) { $environment['MERCS_SELFTEST_PROFILE_CSV'] = Join-Path $dir 'profile.csv' }
        if ($environment['MERCS_GROUND_TALLY'] -eq 'run') { $environment['MERCS_GROUND_TALLY'] = Join-Path $dir 'tally.jsonl' }
        $environment['MERCS_LOG'] = Join-Path $dir 'client.log'
        $environment['MERCS_RENDER_OUT'] = $dir
        Write-Host "== $n of $($plan.Count): $($p.Case) [$($p.Variant.Label)] repeat $($p.Repeat), $([int]((Get-Date) - $started).TotalSeconds) s in -> $dir"
        $others = @()
        $arguments = $e.Arguments
        if ($e.Kind -eq 'net') {
            # The server and three bots, loopback only, each with the archive.
            $port = 47150
            $serverEnv = @{ MERCS_PRJ = $prj }
            Set-RunEnvironment $serverEnv $dir
            $others += Start-Logged "$fleet\mercs-server.exe" `
                @('--prj', "`"$prj`"", '--map', 'FRE2', '--pilots', '4', '--regeneration', '--rules', 'enhanced',
                    '--bind', '127.0.0.1', '--port', $port, '--discovery-port', '0', '--seconds', '150', '--name', 'census960') `
                (Join-Path $dir 'server.log') (Join-Path $dir 'server.err')
            Start-Sleep -Seconds 4
            $botFlights = @('bet1scn1-classic-rules', 'bet1scn1-classic', 'enhanced')
            for ($b = 1; $b -le 3; $b++) {
                $others += Start-Logged "$fleet\mercs-bot.exe" `
                    @('--server', "127.0.0.1:$port", '--prj', "`"$prj`"", '--flight', "`"$(Flight $botFlights[$b - 1])`"",
                        '--seconds', '110', '--name', "Bot$b", '--predict', '--regenerate') `
                    (Join-Path $dir "bot$b.log") (Join-Path $dir "bot$b.err")
            }
            Start-Sleep -Seconds 3
            $arguments = @('--connect', "127.0.0.1:$port", '--name', 'Census', '--net-flight', "`"$(Flight 'bet1scn1-enhanced')`"",
                '--net-seek', '--net-seconds', '60', '--net-regenerate')
        }
        foreach ($o in $others) { [void]$startedHere.Add($o) }
        Set-RunEnvironment $environment $dir
        $run = Start-Logged $runExe $arguments (Join-Path $dir 'stdout.log') (Join-Path $dir 'stderr.log') $root
        [void]$startedHere.Add($run)
        $limit = if ($e.Kind -eq 'selftest') { 400 } else { 200 }
        Wait-Or-Kill $run $limit $p.Case
        foreach ($o in $others) { if (-not $o.HasExited) { & taskkill.exe /T /F /PID $o.Id | Out-Null } }
        foreach ($o in @($run) + $others) { Close-Logged $o }
        $rows = @(Select-String -LiteralPath (Join-Path $dir 'stdout.log') -Pattern 'gpu row "|gpu timers: \d+ frames|frame log' -ErrorAction SilentlyContinue).Count
        Write-Host "   exit $($run.ExitCode), $rows timer lines"
        # A replay pins its recording's ground: say when it drew none.
        if ($e.Kind -ne 'net' -and $e.Preset -ne 'classic' -and
            (Select-String -LiteralPath (Join-Path $dir 'stdout.log') -Pattern 'no relief, so no relief ground' -Quiet -ErrorAction SilentlyContinue)) {
            Write-Host "   NO RELIEF GROUND: the flight's recorded ruleset pins the flat floor (not what a flight draws)"
        }
        if (-not $rows) {
            Get-Content -LiteralPath (Join-Path $dir 'stderr.log') -ErrorAction SilentlyContinue | Select-Object -Last 5 | ForEach-Object { Write-Host "     $_" }
        }
    }
} finally {
    foreach ($item in @(Get-ChildItem env: | Where-Object { $_.Name -like 'MERCS_*' })) { Remove-Item -LiteralPath "env:$($item.Name)" }
    foreach ($k in $saved.Keys) { Set-Item -LiteralPath "env:$k" -Value $saved[$k] }
    foreach ($o in $startedHere) {
        if (-not $o.HasExited) { Write-Host "   left running: $($o.ProcessName) $($o.Id): stopped"; & taskkill.exe /T /F /PID $o.Id | Out-Null }
        Close-Logged $o
    }
    Write-Host "done in $([int]((Get-Date) - $started).TotalSeconds) s: $results"
    Stop-Transcript | Out-Null
}
