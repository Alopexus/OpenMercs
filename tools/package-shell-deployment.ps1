param([string]$Target = 'target', [string]$Output = 'out/shell-integration/review-build', [string]$Review = 'docs/REVIEW_SHELL_DEPLOYMENT.md', [string]$SaveDirectory = 'out/shell-integration/isolated-saves')
$ErrorActionPreference = 'Stop'
$projectRoot = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
Push-Location $projectRoot
try {
    & tools/smacker/package-native.ps1 -Target $Target -Output $Output -Review $Review
    $launcher = @'
param([string]$Project = (Join-Path $PSScriptRoot '../../..'), [string]$Archive, [switch]$ReducedMotion)
$ErrorActionPreference = 'Stop'
$projectRoot = (Resolve-Path -LiteralPath $Project).Path
$names = @('MERCS_PRJ','MERCS_SAVES','MERCS_SHELL_SCENES','MERCS_SHELL_ASSETS','MERCS_SHELL_REDUCED_MOTION','MERCS_SHELL_ROSTER_VARIANT')
$previous = @{}
foreach ($name in $names) { $previous[$name] = [Environment]::GetEnvironmentVariable($name, 'Process') }
try {
    if ($Archive) { $env:MERCS_PRJ = (Resolve-Path -LiteralPath $Archive).Path }
    elseif (!$env:MERCS_PRJ) { $env:MERCS_PRJ = (Resolve-Path -LiteralPath (Join-Path $projectRoot 'ref_env/installed-tree/Program Files/Activision/Mercenaries Titanium/MW2.PRJ')).Path }
    $env:MERCS_SAVES = Join-Path $projectRoot '__SAVE_DIRECTORY__'
    $env:MERCS_SHELL_ASSETS = Join-Path $projectRoot 'assets/shell-environments'
    $env:MERCS_SHELL_SCENES = '1'
    $env:MERCS_SHELL_ROSTER_VARIANT = '0'
    $env:MERCS_SHELL_REDUCED_MOTION = if ($ReducedMotion) { '1' } else { '0' }
    & (Join-Path $PSScriptRoot 'mercs-client.exe')
} finally {
    foreach ($name in $names) { [Environment]::SetEnvironmentVariable($name, $previous[$name], 'Process') }
}
'@
    $launcher = $launcher.Replace('__SAVE_DIRECTORY__', $SaveDirectory.Replace("'", "''"))
    Set-Content -LiteralPath (Join-Path $Output 'Run-Review.ps1') -Value $launcher -Encoding utf8
    $packageRoot = (Resolve-Path -LiteralPath $Output).Path
    $files = Get-ChildItem -LiteralPath $packageRoot -Recurse -File | Where-Object { $_.Name -ne 'package-hashes.json' }
    if ($files | Where-Object { $_.Extension.ToLowerInvariant() -in @('.smk','.mp4','.wav','.png','.jpg','.glb','.blend','.prj','.mercs') }) { throw 'Original media/captures/saves must stay outside this review package' }
    $files | ForEach-Object { @{ path = $_.FullName.Substring($packageRoot.Length + 1); sha256 = (Get-FileHash -LiteralPath $_.FullName -Algorithm SHA256).Hash.ToLowerInvariant() } } | ConvertTo-Json | Set-Content -LiteralPath (Join-Path $Output 'package-hashes.json') -Encoding utf8
} finally { Pop-Location }
