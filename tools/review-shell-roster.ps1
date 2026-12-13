param([switch]$SkipBuild, [int]$SoakSeconds = 120)
$ErrorActionPreference = 'Stop'
$projectRoot = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
Push-Location $projectRoot
$names = @('MERCS_PRJ','MERCS_SHELL_SCENES','MERCS_SHELL_ASSETS','MERCS_SHELL_REVIEW_WIDTH','MERCS_SHELL_REVIEW_HEIGHT','MERCS_SHELL_SOAK_SECONDS','MERCS_SHELL_REDUCED_MOTION','MERCS_SHELL_ROSTER_VARIANT','MERCS_SHELL_CENSUS_ONLY')
$previous = @{}
foreach ($name in $names) { $previous[$name] = [Environment]::GetEnvironmentVariable($name, 'Process') }
try {
    New-Item -ItemType Directory -Force -Path 'out/shell-roster/logs' | Out-Null
    if (!$env:MERCS_PRJ) { $env:MERCS_PRJ = (Resolve-Path 'ref_env/installed-tree/Program Files/Activision/Mercenaries Titanium/MW2.PRJ').Path }
    if (!$SkipBuild) { cargo build --release -p mercs-client; if ($LASTEXITCODE -ne 0) { throw 'Release build failed' } }
    $env:MERCS_SHELL_SCENES = '1'
    $env:MERCS_SHELL_ASSETS = Join-Path $projectRoot 'assets/shell-environments'
    $env:MERCS_SHELL_REDUCED_MOTION = '0'
    # The four-stand review exercises the derived layout explicitly.
    $env:MERCS_SHELL_ROSTER_VARIANT = '1'
    $env:MERCS_SHELL_CENSUS_ONLY = '0'
    foreach ($size in @(@(1920,1080),@(960,600),@(2560,1080))) {
        $env:MERCS_SHELL_REVIEW_WIDTH = [string]$size[0]
        $env:MERCS_SHELL_REVIEW_HEIGHT = [string]$size[1]
        $env:MERCS_SHELL_SOAK_SECONDS = if ($size[0] -eq 1920) { [string]$SoakSeconds } else { '0' }
        $log = Join-Path $projectRoot "out/shell-roster/logs/review-$($size[0]).log"
        $reviewProcess = Start-Process -FilePath (Join-Path $projectRoot 'target/release/mercs-client.exe') -ArgumentList '--selftest-shell-roster' -WindowStyle Hidden -Wait -PassThru -RedirectStandardOutput $log -RedirectStandardError "$log.stderr"
        if ($reviewProcess.ExitCode -ne 0) { throw "Roster review failed at $size; see $log.stderr" }
    }
    python tools/gallery-shell-roster.py
    if ($LASTEXITCODE -ne 0) { throw 'Gallery generation failed' }
    & tools/package-shell-deployment.ps1 -Output 'out/shell-roster/review-build' -Review 'docs/REVIEW_POPULATED_BAY.md' -SaveDirectory 'out/shell-roster/isolated-saves'
} finally {
    foreach ($name in $names) { [Environment]::SetEnvironmentVariable($name, $previous[$name], 'Process') }
    Pop-Location
}
