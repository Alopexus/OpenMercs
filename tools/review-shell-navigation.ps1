param([switch]$SkipBuild, [string]$Target = 'out/shell-navigation/target')
$ErrorActionPreference = 'Stop'
$projectRoot = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
Push-Location $projectRoot
$names = @('MERCS_PRJ','MERCS_SHELL_SCENES','MERCS_SHELL_ASSETS','MERCS_SHELL_REVIEW_WIDTH','MERCS_SHELL_REVIEW_HEIGHT','MERCS_SHELL_REDUCED_MOTION','MERCS_SHELL_ROSTER_VARIANT')
$previous = @{}
foreach ($name in $names) { $previous[$name] = [Environment]::GetEnvironmentVariable($name, 'Process') }
try {
    New-Item -ItemType Directory -Force -Path 'out/shell-navigation' | Out-Null
    if (!$env:MERCS_PRJ) { $env:MERCS_PRJ = (Resolve-Path 'ref_env/installed-tree/Program Files/Activision/Mercenaries Titanium/MW2.PRJ').Path }
    if (!$SkipBuild) {
        cargo build --release -p mercs-client --target-dir $Target
        if ($LASTEXITCODE -ne 0) { throw 'Release build failed' }
    }
    $env:MERCS_SHELL_SCENES = '1'
    $env:MERCS_SHELL_ASSETS = Join-Path $projectRoot 'assets/shell-environments'
    $env:MERCS_SHELL_REDUCED_MOTION = '0'
    $env:MERCS_SHELL_ROSTER_VARIANT = '0'
    foreach ($size in @(@(1920,1080),@(960,600),@(2560,1080))) {
        $env:MERCS_SHELL_REVIEW_WIDTH = [string]$size[0]
        $env:MERCS_SHELL_REVIEW_HEIGHT = [string]$size[1]
        $log = Join-Path $projectRoot "out/shell-navigation/review-$($size[0]).log"
        $reviewProcess = Start-Process -FilePath (Join-Path $projectRoot "$Target/release/mercs-client.exe") -ArgumentList '--selftest-shell-navigation' -WindowStyle Hidden -Wait -PassThru -RedirectStandardOutput $log -RedirectStandardError "$log.stderr"
        if ($reviewProcess.ExitCode -ne 0) { throw "Navigation review failed at $size; see $log.stderr" }
    }
    & tools/package-shell-deployment.ps1 -Target $Target -Output 'out/shell-navigation/review-build' -Review 'docs/REVIEW_SHELL_NAVIGATION.md' -SaveDirectory 'out/shell-roster/isolated-saves'
} finally {
    foreach ($name in $names) { [Environment]::SetEnvironmentVariable($name, $previous[$name], 'Process') }
    Pop-Location
}
