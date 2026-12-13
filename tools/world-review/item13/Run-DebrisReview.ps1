# Item 13's review runs (ADR 0104): `--probe debris-review` through
# Launch-WorldReview.ps1, once per preset, frames to
# <OutputRoot>\<Tag>\<scene>-<preset>\remade. The probe's
# own levers go in -Levers (MERCS_DEBRIS_REVIEW_TARGET, _CHASSIS, _KILL, _CODE,
# _SALVO, _RANGE, _OUT, _AT, _COST; see crates/mercs-client/src/probe/debris_review.rs).
# A video's frames take about 12 MB each at 1080p: encode them with
# make_video.py, copy the MP4 to the share, and clear the frames (with the
# owner's word) before D: fills.
param(
    [string]$Tag = 'v1',
    [string]$Scene = 'lut4scn1',
    [string[]]$Presets = @('Enhanced','Classic'),
    [hashtable]$Levers = @{},
    [int]$TimeoutSeconds = 600,
    [Parameter(Mandatory=$true)][string]$OutputRoot,
    [Parameter(Mandatory=$true)][string]$Archive,
    [Parameter(Mandatory=$true)][string[]]$WorldRoots,
    [string]$Client = (Join-Path $PSScriptRoot '..\..\..\target\release\mercs-client.exe')
)
$ErrorActionPreference = 'Stop'
$root = Join-Path $OutputRoot $Tag
foreach ($preset in $Presets) {
    $out = Join-Path $root "$Scene-$($preset.ToLower())"
    $launch = @{
        Client         = $Client
        Archive        = $Archive
        MechRoot       = (Join-Path $PSScriptRoot '..\..\..\assets\remake')
        WorldRoots     = $WorldRoots
        Output         = $out
        Scene          = $Scene
        Mode           = 'Probe'
        ProbeName      = 'debris-review'
        Assets         = 'remade'
        Textures       = 'remade'
        Dressing       = 'on'
        Renderer       = 'gpu'
        Preset         = $preset
        Vr             = 'off'
        TimeoutSeconds = $TimeoutSeconds
    }
    if ($Levers.Count) { $launch.Levers = $Levers }
    Write-Host "debris review $Tag, $preset on $Scene -> $out"
    try {
        & (Join-Path $PSScriptRoot '..\Launch-WorldReview.ps1') @launch
    } catch {
        Write-Host "launcher: $_"
    }
}
