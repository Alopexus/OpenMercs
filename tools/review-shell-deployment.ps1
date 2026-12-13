param([switch]$SkipBuild, [switch]$MissingScenes, [string]$Target = 'target')
$ErrorActionPreference = 'Stop'
$projectRoot = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
Push-Location $projectRoot
$names = @('MERCS_PRJ','MERCS_SHELL_SCENES','MERCS_SHELL_REVIEW_WIDTH','MERCS_SHELL_REVIEW_HEIGHT','MERCS_SHELL_REVIEW_MISSING_SCENES','MERCS_SHELL_ASSETS')
$previous = @{}
foreach ($name in $names) { $previous[$name] = [Environment]::GetEnvironmentVariable($name, 'Process') }
try {
    New-Item -ItemType Directory -Force -Path 'out/shell-integration/logs' | Out-Null
    if (!$env:MERCS_PRJ) {
        $env:MERCS_PRJ = (Resolve-Path 'ref_env/installed-tree/Program Files/Activision/Mercenaries Titanium/MW2.PRJ').Path
    }
    if (!$SkipBuild) {
        cargo build --release -p mercs-client --target-dir $Target
        if ($LASTEXITCODE -ne 0) { throw 'Release build failed' }
    }
    $env:MERCS_SHELL_SCENES = '1'
    if ($MissingScenes) {
        $env:MERCS_SHELL_REVIEW_MISSING_SCENES = '1'
        $env:MERCS_SHELL_ASSETS = Join-Path $projectRoot 'out/shell-integration/intentionally-missing-assets'
        $sizes = ,@(960,600)
    } else {
        $env:MERCS_SHELL_REVIEW_MISSING_SCENES = '0'
        $env:MERCS_SHELL_ASSETS = Join-Path $projectRoot 'assets/shell-environments'
        $sizes = @(@(1920,1080),@(960,600),@(2560,1080))
    }
    foreach ($size in $sizes) {
        $env:MERCS_SHELL_REVIEW_WIDTH = [string]$size[0]
        $env:MERCS_SHELL_REVIEW_HEIGHT = [string]$size[1]
        $log = Join-Path $projectRoot "out/shell-integration/logs/review-$($size[0])-missing-$MissingScenes.log"
        $reviewProcess = Start-Process -FilePath (Join-Path $projectRoot "$Target/release/mercs-client.exe") -ArgumentList '--selftest-shell-deployment' -WindowStyle Hidden -Wait -PassThru -RedirectStandardOutput $log -RedirectStandardError "$log.stderr"
        if ($reviewProcess.ExitCode -ne 0) { throw "Native review failed at $size; see $log.stderr" }
    }
} finally {
    foreach ($name in $names) { [Environment]::SetEnvironmentVariable($name, $previous[$name], 'Process') }
    Pop-Location
}
