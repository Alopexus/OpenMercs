# Item 1's census on the R2: the cockpit self-test flown with every lever the
# launcher sets, then once more for each lever with that one left out. A run
# whose stills are the base's to the byte shows the exe's own default is the
# launcher's value there; one that differs shows a default that is not.
#   loo.ps1 -Exe <client> -EnvFile <env.json> -Out <folder> [-Scene bet1scn1]
#           [-Seconds 3] [-Only NAME,NAME]
# Writes <Out>\hashes.tsv (run, exit code, still, SHA-256) and each run's
# stdout.log; keeps the stills of the base and of the runs that differ.
param(
    [Parameter(Mandatory)][string]$Exe,
    [Parameter(Mandatory)][string]$EnvFile,
    [Parameter(Mandatory)][string]$Out,
    [string]$Scene = 'bet1scn1',
    [int]$Seconds = 3,
    [string]$Only = ''
)
$ErrorActionPreference = 'Stop'
$base = Get-Content -Raw -LiteralPath $EnvFile | ConvertFrom-Json
$environment = @{}
foreach ($p in $base.PSObject.Properties) { $environment[$p.Name] = [string]$p.Value }
# The timing run's own levers are not the launcher's.
foreach ($k in 'MERCS_SELFTEST_PROFILE','MERCS_SELFTEST_PROFILE_CSV','MERCS_SELFTEST_PROFILE_GPU','MERCS_SELFTEST_PROFILE_HOLD',
               'MERCS_LIT_SPLIT','MERCS_COCKPIT_SCREEN_PROFILE','MERCS_LOG','MERCS_RENDER_OUT') { $environment.Remove($k) }
$environment['MERCS_SELFTEST_SECONDS'] = "$Seconds"
$never = @('MERCS_PRJ','MERCS_SELFTEST_SECONDS','MERCS_SELFTEST_DAMAGE','MERCS_SELFTEST_EXPLOSION','MERCS_SELFTEST_LOCK')
$names = @('base','base-again') + @($environment.Keys | Where-Object { $_ -notin $never } | Sort-Object)
if ($Only) { $wanted = $Only -split ','; $names = @('base') + @($names | Where-Object { $_ -in $wanted }) }
New-Item -ItemType Directory -Force -Path $Out | Out-Null
$table = Join-Path $Out 'hashes.tsv'
if (-not (Test-Path $table)) { Set-Content -Encoding utf8 -LiteralPath $table -Value "run`texit`tstill`tsha256" }
$baseHashes = $null
$n = 0
foreach ($name in $names) {
    $n++
    $dir = Join-Path $Out $name
    if (Test-Path (Join-Path $dir 'done.txt')) { Write-Host "$n of $($names.Count): $name already done"; continue }
    if (Test-Path $dir) { Remove-Item -Recurse -Force -LiteralPath $dir }
    New-Item -ItemType Directory -Force -Path $dir | Out-Null
    foreach ($item in @(Get-ChildItem env: | Where-Object { $_.Name -like 'MERCS_*' })) { Remove-Item -LiteralPath "env:$($item.Name)" }
    foreach ($k in $environment.Keys) {
        if ($k -eq $name -or $environment[$k] -eq '') { continue }
        Set-Item -LiteralPath "env:$k" -Value $environment[$k]
    }
    Set-Item -LiteralPath 'env:MERCS_RENDER_OUT' -Value $dir
    $info = New-Object System.Diagnostics.ProcessStartInfo
    $info.FileName = $Exe
    $info.Arguments = "--selftest $Scene --mech catapult"
    $info.UseShellExecute = $false
    $info.RedirectStandardOutput = $true
    $info.RedirectStandardError = $true
    $info.WorkingDirectory = Split-Path -Parent $Exe
    $started = Get-Date
    $process = [Diagnostics.Process]::Start($info)
    $o = $process.StandardOutput.ReadToEndAsync()
    $e = $process.StandardError.ReadToEndAsync()
    $code = 'timeout'
    if ($process.WaitForExit(420000)) { $process.WaitForExit(); $code = $process.ExitCode }
    else { & taskkill /F /T /PID $process.Id | Out-Null; $process.WaitForExit(10000) | Out-Null }
    [IO.File]::WriteAllText((Join-Path $dir 'stdout.log'), $o.GetAwaiter().GetResult())
    [IO.File]::WriteAllText((Join-Path $dir 'stderr.log'), $e.GetAwaiter().GetResult())
    $hashes = @{}
    foreach ($png in @(Get-ChildItem -LiteralPath $dir -Filter *.png | Sort-Object Name)) {
        $h = (Get-FileHash -Algorithm SHA256 -LiteralPath $png.FullName).Hash
        $hashes[$png.Name] = $h
        Add-Content -Encoding utf8 -LiteralPath $table -Value "$name`t$code`t$($png.Name)`t$h"
    }
    if (-not $hashes.Count) { Add-Content -Encoding utf8 -LiteralPath $table -Value "$name`t$code`t(no stills)`t" }
    $same = $false
    if ($name -eq 'base') { $baseHashes = $hashes }
    elseif ($baseHashes -and $hashes.Count -eq $baseHashes.Count) {
        $same = $true
        foreach ($k in $baseHashes.Keys) { if ($hashes[$k] -ne $baseHashes[$k]) { $same = $false } }
    }
    # Only the base's stills and a differing run's are worth the disk.
    if ($same) { Get-ChildItem -LiteralPath $dir -Filter *.png | Remove-Item -Force }
    Set-Content -Encoding utf8 -LiteralPath (Join-Path $dir 'done.txt') -Value "$code $same"
    $took = [int]((Get-Date) - $started).TotalSeconds
    Write-Host "$n of $($names.Count): $name exit $code, $($hashes.Count) stills, $(if ($name -eq 'base') { 'the base' } elseif ($same) { 'same as the base' } else { 'DIFFERS' }), $took s"
}
Write-Host 'LOO-DONE'
