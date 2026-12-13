# Phase 2's compile census: `cargo ndk check` for aarch64-linux-android, a
# crate at a time, in the brief's order (the simulation crates first, the
# client last with its `sdl3` feature off). No code changes. Each crate's
# whole log in D:\android\logs\census\<crate>.log; a summary line each in
# D:\android\logs\census\summary.txt.
#
#   powershell -NoProfile -ExecutionPolicy Bypass -File census.ps1 [-Jobs 8] [-Only mercs-sim,mercs-app]
param(
    [int] $Jobs = 8,
    [string[]] $Only = @()
)
$ErrorActionPreference = 'Continue'
. "$PSScriptRoot\env.ps1"
$repo = (Resolve-Path "$PSScriptRoot\..\..\..").Path
$env:CARGO_TARGET_DIR = "$AndroidRoot\targets\workspace"
$env:CARGO_BUILD_JOBS = "$Jobs"
$logs = "$AndroidRoot\logs\census"
New-Item -ItemType Directory -Force $logs | Out-Null

$crates = @(
    'mercs-formats', 'mercs-sim', 'mercs-terrain', 'mercs-app', 'mercs-session', 'mercs-assets',
    'mercs-campaign', 'mercs-render', 'mercs-audio', 'mercs-net', 'mercs-netclient', 'mercs-master',
    'mercs-server', 'mercs-shell', 'mercs-texgen', 'mercs-dressing', 'mercs-remake', 'mercs-tool',
    'mercs-xr', 'mercs-client'
)
if ($Only.Count -gt 0) { $crates = $crates | Where-Object { $Only -contains $_ } }

Push-Location $repo
$summary = "$logs\summary.txt"
if ($Only.Count -eq 0) { Remove-Item -Force $summary -ErrorAction SilentlyContinue }
"census at $(git rev-parse --short HEAD), $(rustc --version), NDK $NdkVersion, $(Get-Date -Format 'yyyy-MM-dd HH:mm')" | Out-File -Encoding utf8 -Append $summary
foreach ($crate in $crates) {
    # No --message-format: cargo-ndk 4 passes its own.
    $cargoArgs = @('ndk', '-t', 'arm64-v8a', '-P', '26', 'check', '-p', $crate)
    if ($crate -eq 'mercs-client') { $cargoArgs += '--no-default-features' }
    $log = "$logs\$crate.log"
    $started = Get-Date
    & cargo @cargoArgs *>&1 | ForEach-Object { "$_" } | Out-File -Encoding utf8 $log
    $code = $LASTEXITCODE
    $seconds = [int]((Get-Date) - $started).TotalSeconds
    $text = Get-Content $log
    # rustc's own form: `error[E0425]: ...` then `  --> path:line:col`.
    $errors = @($text | Where-Object { $_ -match '^\s*error(\[E\d+\])?: ' -and $_ -notmatch 'could not compile|aborting due to' })
    $located = @()
    for ($i = 0; $i -lt $text.Count; $i++) {
        if ($text[$i] -match '^\s*error(\[E\d+\])?: ' -and $text[$i] -notmatch 'could not compile|aborting due to') {
            $where = if ($i + 1 -lt $text.Count -and $text[$i + 1] -match '-->') { ' @ ' + $text[$i + 1].Trim().TrimStart('-', '>', ' ') } else { '' }
            $located += ($text[$i].Trim() + $where)
        }
    }
    $buildFail = @($text | Where-Object { $_ -match 'failed to run custom build command|could not compile|error occurred in cc-rs|linking with' })
    $line = "{0,-16} exit {1}  errors {2,4}  {3,4} s" -f $crate, $code, $errors.Count, $seconds
    $line
    $line | Out-File -Encoding utf8 -Append $summary
    if ($code -ne 0) {
        $first = @($located | Select-Object -First 14) + @($buildFail | Select-Object -First 4)
        if ($first.Count -eq 0) { $first = $text | Select-Object -Last 15 }
        $indented = $first | ForEach-Object { "    $_" }
        $indented
        $indented | Out-File -Encoding utf8 -Append $summary
    }
}
Pop-Location
