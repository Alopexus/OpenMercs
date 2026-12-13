#requires -Version 5.1
# B15: check that a folder tools/package-client.ps1 made runs on what it
# carries. The packaged exe is started for each step, each time with no
# inherited MERCS_ variable but the archive (as a player without the
# launcher starts it) and a lever or two that make it read every folder:
#
#   shell    --selftest-shell-deployment: the live shell environment walks
#            every screen docked and deployed, so each room (spaceport,
#            office, mechbay, dropship) loads through its real loader, and
#            the takeoff movie plays through the media helper; a frame of
#            every screen.
#   music    --selftest-music: the shell's music in each room.
#   mission  --selftest <scene> --mech catapult under Enhanced, once for each
#            of -Scenes: the remade Catapult and its cockpit, the mission's
#            remade track, the thunder where it rains (wol1scn1), and with
#            the package's texture-cache-bc7 and world-packages the shipped
#            maps (MERCS_TEXTURES=remade) and the remade world
#            (MERCS_WORLD_ASSETS=remade; sig2scn1's canyon is remade).
#
# Each log must say every folder came from beside the executable
# ("bundled: <what> from beside the executable", "remake: packages from
# beside the executable"), never from the build tree, and must not report an
# error or panic. A beside-the-exe folder is asked for before the build tree,
# so a pass shows the package is enough even where the tree still exists; hide
# the tree as well for the strict proof. Every run is a GPU client: start
# this only when no other GPU evidence process runs (it waits, bounded, for
# processes named mercs-client* or mercs-xr*).
#
#   powershell -NoProfile -File tools/check-client-package.ps1 -Package D:\builds\stage13 `
#       -Archive '...\Mercenaries Titanium\MW2.PRJ' -Output D:\builds\stage13-check
#
# Lists (-Steps, -Scenes) take ';' between items: -File passes a list as one
# string.
[CmdletBinding()]
param(
    [Parameter(Mandatory=$true)][string]$Package,
    [Parameter(Mandatory=$true)][string]$Archive,
    # A NEW folder for the logs, frames and checks.json.
    [Parameter(Mandatory=$true)][string]$Output,
    [string]$Name = 'mercs-client.exe',
    [string]$Scenes = 'wol1scn1;sig2scn1',
    [string]$Steps = 'shell;music;mission',
    [ValidateRange(60,7200)][int]$TimeoutSeconds = 900,
    # Wait up to this many minutes for another GPU client to finish first.
    [ValidateRange(0,600)][int]$WaitMinutes = 120
)
$ErrorActionPreference = 'Stop'
$sceneList = @($Scenes -split ';' | ForEach-Object { $_.Trim() } | Where-Object { $_ })
$stepList = @($Steps -split ';' | ForEach-Object { $_.Trim() } | Where-Object { $_ })
foreach ($s in $sceneList) { if ($s -notmatch '^[a-z0-9]+$') { throw "Not a scene name: $s" } }
foreach ($s in $stepList) { if ($s -notin @('shell','music','mission')) { throw "Not a step: $s (shell, music, mission)" } }
$Package = [IO.Path]::GetFullPath($Package)
$Output = [IO.Path]::GetFullPath($Output)
$client = Join-Path $Package $Name
if (!(Test-Path -LiteralPath $client -PathType Leaf)) { throw "No $Name in $Package" }
if (!(Test-Path -LiteralPath $Archive -PathType Leaf)) { throw "No archive at $Archive" }
if (Test-Path -LiteralPath $Output) { throw "Choose a NEW output folder: $Output" }
New-Item -ItemType Directory -Force -Path $Output | Out-Null
$has = @{}
foreach ($folder in @('remake','shell-environments','shell-music','soundtrack','sounds','texture-cache-bc7','world-packages')) {
    $has[$folder] = Test-Path -LiteralPath (Join-Path $Package $folder) -PathType Container
}
function Write-Json($value, [string]$path) {
    [IO.File]::WriteAllText($path, ($value | ConvertTo-Json -Depth 6))
}

function Wait-Gpu {
    $deadline = (Get-Date).AddMinutes($WaitMinutes)
    while ($true) {
        $others = @(Get-Process -ErrorAction SilentlyContinue | Where-Object { $_.ProcessName -match '^mercs[-_]?(client|xr)' })
        if (!$others.Count) { return }
        if ((Get-Date) -gt $deadline) { throw "Another GPU client is still running: $($others[0].ProcessName) ($($others[0].Id))" }
        Write-Host "waiting for $($others[0].ProcessName) ($($others[0].Id)) to finish"
        Start-Sleep -Seconds 60
    }
}

function Run-Step([string]$step, [string[]]$arguments, [hashtable]$levers) {
    $dir = Join-Path $Output $step
    New-Item -ItemType Directory -Force -Path $dir | Out-Null
    Wait-Gpu
    $info = New-Object Diagnostics.ProcessStartInfo
    $info.FileName = $client
    $info.Arguments = ($arguments | ForEach-Object { if ($_ -match '\s') { '"' + $_ + '"' } else { $_ } }) -join ' '
    # A neutral working directory: nothing may be found through it.
    $info.WorkingDirectory = $dir
    $info.UseShellExecute = $false
    $info.RedirectStandardOutput = $true
    $info.RedirectStandardError = $true
    foreach ($key in @($info.EnvironmentVariables.Keys)) { if ($key -like 'MERCS_*') { $info.EnvironmentVariables.Remove($key) } }
    $envs = [ordered]@{ MERCS_PRJ = $Archive; MERCS_RENDER_OUT = $dir; MERCS_LOG = (Join-Path $dir 'client.log') }
    foreach ($key in $levers.Keys) { $envs[$key] = $levers[$key] }
    foreach ($key in $envs.Keys) { $info.EnvironmentVariables[$key] = [string]$envs[$key] }
    Write-Json $envs (Join-Path $dir 'levers.json')
    $process = [Diagnostics.Process]::Start($info)
    $out = $process.StandardOutput.ReadToEndAsync()
    $err = $process.StandardError.ReadToEndAsync()
    $finished = $process.WaitForExit($TimeoutSeconds * 1000)
    if (!$finished) { try { $process.Kill() } catch {} ; $process.WaitForExit() }
    $text = $out.GetAwaiter().GetResult() + $err.GetAwaiter().GetResult()
    [IO.File]::WriteAllText((Join-Path $dir 'process.log'), $text)
    $log = Join-Path $dir 'client.log'
    if (Test-Path -LiteralPath $log) { $text += [IO.File]::ReadAllText($log) }
    [ordered]@{ step = $step; arguments = $arguments; exit = $(if ($finished) { $process.ExitCode } else { 'timeout' }); text = $text; dir = $dir }
}

$checks = New-Object Collections.ArrayList
function Check([string]$step, [string]$what, [bool]$passed, [string]$detail = '') {
    [void]$checks.Add([ordered]@{ step = $step; check = $what; passed = $passed; detail = $detail })
    Write-Host ('{0} {1}: {2}{3}' -f $(if ($passed) { 'PASS' } else { 'FAIL' }), $step, $what, $(if ($detail) { " ($detail)" } else { '' }))
}
function Common($run) {
    $t = $run.text
    Check $run.step 'exited 0' ($run.exit -eq 0) "exit $($run.exit)"
    Check $run.step 'no panic' (!($t -match 'panicked at'))
    Check $run.step 'nothing reported an error' (!($t -match 'reported an error'))
    $tree = @([regex]::Matches($t, 'bundled: [^\r\n]* (from the build tree|not found)[^\r\n]*') | ForEach-Object { $_.Value })
    $tree += @([regex]::Matches($t, 'remake: (packages from the build tree|no packages found)[^\r\n]*') | ForEach-Object { $_.Value })
    Check $run.step 'no folder from the build tree or missing' ($tree.Count -eq 0) ($tree | Select-Object -First 1)
}
function Beside($run, [string]$what) {
    $line = if ($what -eq 'remake') { 'remake: packages from beside the executable' } else { "bundled: $what from beside the executable" }
    Check $run.step "$what from beside the executable" ($run.text.Contains($line))
}

if ('shell' -in $stepList) {
    $run = Run-Step 'shell' @('--selftest-shell-deployment') @{ MERCS_SHELL_REVIEW_WIDTH = '1920'; MERCS_SHELL_REVIEW_HEIGHT = '1080' }
    Common $run
    Beside $run 'shell rooms'
    $review = Join-Path $run.dir 'review-1920x1080.json'
    if (Test-Path -LiteralPath $review) {
        # As an argument, not piped: PowerShell 5.1 pipes a JSON array as one object.
        $evidence = @(ConvertFrom-Json (Get-Content -LiteralPath $review -Raw) | ForEach-Object { $_ })
        $drawn = @($evidence | Where-Object { $_.capture } | ForEach-Object { $_.scene } | Sort-Object -Unique)
        Check $run.step 'every room drawn' ((@('dropship','mechbay','office','spaceport') | Where-Object { $_ -notin $drawn }).Count -eq 0) ($drawn -join ', ')
        $takeoff = @($evidence | Where-Object { $_.takeoff })
        Check $run.step 'the takeoff movie played through the helper' ($takeoff.Count -eq 1 -and $takeoff[0].successful) ''
    } else {
        Check $run.step 'every room drawn' $false "no $review"
    }
}
if ('music' -in $stepList) {
    $run = Run-Step 'music' @('--selftest-music') @{}
    Common $run
    Beside $run 'shell music'
    Check $run.step 'music to play' (!($run.text -match 'selftest-music: nothing to play'))
}
if ('mission' -in $stepList) {
    foreach ($scene in $sceneList) {
        $levers = @{ MERCS_FALLS = 'modern' }
        if ($has['texture-cache-bc7']) { $levers.MERCS_TEXTURES = 'remade'; $levers.MERCS_TEXTURES_WAIT = '1' }
        if ($has['world-packages']) { $levers.MERCS_WORLD_ASSETS = 'remade'; $levers.MERCS_WORLD_RENDERER = 'gpu' }
        $run = Run-Step "mission-$scene" @('--selftest', $scene, '--mech', 'catapult') $levers
        Common $run
        Beside $run 'remake'
        Check $run.step 'catapult drawn from its package' ($run.text.Contains('catapult drawn from its package'))
        Beside $run 'mission soundtrack'
        Check $run.step 'the mission has its remade track' (!($run.text -match 'remade track \d+ is not in'))
        if ($run.text -match 'thunder: ') { Beside $run 'sounds'; Check $run.step 'thunder loaded' (!($run.text -match 'thunder: none')) }
        if ($has['world-packages']) { Beside $run 'world packages' }
    }
}
$failed = @($checks | Where-Object { !$_.passed })
Write-Json ([ordered]@{ package = $Package; client = $client; scenes = $sceneList; passed = ($failed.Count -eq 0); checks = $checks }) (Join-Path $Output 'checks.json')
Write-Host ("{0} of {1} checks passed; {2}" -f ($checks.Count - $failed.Count), $checks.Count, (Join-Path $Output 'checks.json'))
if ($failed.Count) { exit 1 }
