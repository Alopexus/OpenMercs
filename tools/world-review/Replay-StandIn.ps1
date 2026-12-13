#requires -Version 5.1
# A stand-in headset flight that replays the standard run, with the frame
# trace on, so each frame's CPU phases can be read per frame. The environment
# is the review launcher's (the owner's flight settings), taken by -DryRun.
param(
    [Parameter(Mandatory=$true)][string]$Client,
    [Parameter(Mandatory=$true)][string]$Out,
    [string[]]$Lever = @(),
    [Parameter(Mandatory=$true)][string]$Archive,
    [Parameter(Mandatory=$true)][string[]]$WorldRoots,
    [string]$Flight = (Join-Path $PSScriptRoot '..\perf\standard-run\enhanced.flight.json'),
    [string]$Eye = '2364x2364',
    [int]$Seconds = 80
)
$ErrorActionPreference = 'Stop'
if (Test-Path -LiteralPath $Out) { throw "$Out exists" }
$launch = @{
    Client        = $Client
    Archive       = $Archive
    MechRoot      = (Join-Path $PSScriptRoot '..\..\assets\remake')
    WorldRoots    = $WorldRoots
    Output        = $Out
    Mode          = 'Flight'
    Vr            = 'stand-in'
    VrEye         = $Eye
    VrSeconds     = $Seconds
    VrTrace       = 'on'
    GpuTimers     = 'parts'
    Assets        = 'remade'
    Textures      = 'remade'
    Dressing      = 'on'
    Relief        = '20'
    Renderer      = 'gpu'
    DryRun        = $true
}
$json = & (Join-Path $PSScriptRoot 'Launch-WorldReview.ps1') @launch | Out-String
$manifest = $json | ConvertFrom-Json
New-Item -ItemType Directory -Path $Out -Force | Out-Null
$info = New-Object Diagnostics.ProcessStartInfo
$info.FileName = $Client
$info.Arguments = "sig2scn1 --mech catapult --replay `"$Flight`""
$info.WorkingDirectory = Split-Path -Parent $Client
$info.UseShellExecute = $false; $info.CreateNoWindow = $true
$info.RedirectStandardOutput = $true; $info.RedirectStandardError = $true
foreach ($key in @($info.EnvironmentVariables.Keys)) {
    if ($key -like 'MERCS_*') { $info.EnvironmentVariables.Remove($key) }
}
foreach ($p in $manifest.environment.PSObject.Properties) {
    $info.EnvironmentVariables[$p.Name] = [string]$p.Value
}
$info.EnvironmentVariables['MERCS_RENDER_OUT'] = $Out
$info.EnvironmentVariables['MERCS_LOG'] = (Join-Path $Out 'client.log')
foreach ($pair in $Lever) {
    $name, $value = $pair -split '=', 2
    $info.EnvironmentVariables[$name] = $value
}
$levers = @{}
foreach ($k in $info.EnvironmentVariables.Keys) { if ($k -like 'MERCS_*') { $levers[$k] = $info.EnvironmentVariables[$k] } }
[IO.File]::WriteAllText((Join-Path $Out 'levers.json'), ($levers | ConvertTo-Json))
$process = [Diagnostics.Process]::Start($info)
$stdout = $process.StandardOutput.ReadToEndAsync(); $stderr = $process.StandardError.ReadToEndAsync()
if (!$process.WaitForExit(($Seconds + 240) * 1000)) { $process.Kill(); $process.WaitForExit(); Write-Host 'timed out' }
[IO.File]::WriteAllText((Join-Path $Out 'stdout.log'), $stdout.GetAwaiter().GetResult())
[IO.File]::WriteAllText((Join-Path $Out 'stderr.log'), $stderr.GetAwaiter().GetResult())
Write-Host "exit $($process.ExitCode) -> $Out"
