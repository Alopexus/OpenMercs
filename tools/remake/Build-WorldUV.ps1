param(
    [Parameter(Mandatory=$true)][string]$Output,
    # W3S's and W3's packages, for example <imports>/remake/world/w3s/detail-2026-10-03a/packages
    [Parameter(Mandatory=$true)][string]$SheetSource,
    [Parameter(Mandatory=$true)][string]$StructureSource
)
$ErrorActionPreference = 'Stop'
$blender = 'C:/Program Files/Blender Foundation/Blender 5.2/blender.exe'
$timeout = 'C:/Program Files/Git/usr/bin/timeout.exe'
$generator = Join-Path $PSScriptRoot 'world_uv_unwrap.py'
if (Test-Path -LiteralPath $Output) { throw "Output must be fresh: $Output" }
$root = New-Item -ItemType Directory -Path $Output
$packages = New-Item -ItemType Directory -Path (Join-Path $root.FullName 'packages')
$reports = @()
foreach ($source in @($SheetSource, $StructureSource)) {
    foreach ($package in Get-ChildItem -LiteralPath $source -Directory | Sort-Object Name) {
        $manifest = Get-Content -LiteralPath (Join-Path $package.FullName 'remake.json') -Raw | ConvertFrom-Json
        $memory = Get-CimInstance Win32_PerfFormattedData_PerfOS_Memory
        $headroom = ($memory.CommitLimit - $memory.CommittedBytes) / 1GB
        if ($headroom -lt 12) { throw "Less than12GiB commit headroom before $($manifest.poly): $headroom" }
        $run = Join-Path $root.FullName $manifest.poly.ToLowerInvariant()
        $log = "$run.log"
        # Native stderr must reach the log before exit/sentinel classification.
        $ErrorActionPreference = 'Continue'
        & $timeout 1200 $blender -b --factory-startup -t 2 --python $generator -- $source $run --only $manifest.poly *> $log
        $ErrorActionPreference = 'Stop'
        if ($LASTEXITCODE -ne 0) { throw "Blender failed: $log" }
        if (-not (Select-String -LiteralPath $log -SimpleMatch 'world_uv_unwrap: 1 packages, all checked' -Quiet)) {
            throw "Missing completion sentinel: $log"
        }
        $report = @(Get-Content -LiteralPath (Join-Path $run 'manifest.json') -Raw | ConvertFrom-Json)[0]
        $destination = Join-Path $packages.FullName $package.Name
        Copy-Item -LiteralPath $report.package -Destination $destination -Recurse
        $report | Add-Member -NotePropertyName consolidated_package -NotePropertyValue $destination
        $report | Add-Member -NotePropertyName launch_commit_headroom_gib -NotePropertyValue $headroom
        $reports += $report
        $reports | ConvertTo-Json -Depth 30 | Set-Content -LiteralPath (Join-Path $root.FullName 'manifest.json') -Encoding utf8
        Write-Output "$($manifest.poly): checked, collision $($report.collision_digest_after), headroom $headroom GiB"
    }
}
Write-Output "world_uv_batch: $($reports.Count) packages, all checked"
