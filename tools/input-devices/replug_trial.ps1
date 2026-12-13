# The replug trial (PLAN_FLIGHT_DEVICES, *Phase 0's second trial*): what a
# census sees while every vJoy device is unplugged and plugged back, and
# whether each device's identity is the same afterwards. Run in an
# ADMINISTRATOR PowerShell (unplugging a device needs it):
#
#   powershell -ExecutionPolicy Bypass -File tools\input-devices\replug_trial.ps1 -Exe <sdl3-census.exe> -Out <folder>
#
# It lists the devices (before.txt), starts a 25 s census (census.log,
# input-census.txt), unplugs vJoy's node 4 s in, plugs it back 5 s later,
# waits for the census, and lists the devices again (after.txt). Nothing is
# fed; the census records the unplug and plug events. `-Exe` may be the
# client too (`mercs-client.exe`, its `--probe input-census`), but only the
# SDL3 census has `--list`.
param(
    [Parameter(Mandatory = $true)][string]$Exe,
    [Parameter(Mandatory = $true)][string]$Out
)

$principal = New-Object Security.Principal.WindowsPrincipal([Security.Principal.WindowsIdentity]::GetCurrent())
if (-not $principal.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)) {
    Write-Error "replug_trial: run this from an administrator PowerShell"
    exit 1
}
New-Item -ItemType Directory -Force $Out | Out-Null
$node = Get-PnpDevice -FriendlyName "vJoy Device" -ErrorAction Stop | Select-Object -First 1
"vJoy node $($node.InstanceId), status $($node.Status)" | Out-File -Encoding utf8 (Join-Path $Out "node.txt")

& $Exe --list | Out-File -Encoding utf8 (Join-Path $Out "before.txt")

$env:MERCS_CENSUS_SECONDS = "25"
$env:MERCS_CENSUS_OUT = (Join-Path $Out "input-census.txt")
$census = Start-Process -FilePath $Exe -ArgumentList "--probe", "input-census" -PassThru -NoNewWindow `
    -RedirectStandardOutput (Join-Path $Out "census.log") -RedirectStandardError (Join-Path $Out "census.err")
Start-Sleep -Seconds 4
Write-Output "replug_trial: unplugging $($node.InstanceId) for 5 s"
Disable-PnpDevice -InstanceId $node.InstanceId -Confirm:$false
Start-Sleep -Seconds 5
Enable-PnpDevice -InstanceId $node.InstanceId -Confirm:$false
Write-Output "replug_trial: plugged back; waiting for the census"
$census.WaitForExit()

& $Exe --list | Out-File -Encoding utf8 (Join-Path $Out "after.txt")
$diff = Compare-Object (Get-Content (Join-Path $Out "before.txt")) (Get-Content (Join-Path $Out "after.txt"))
$same = ($null -eq $diff)
Write-Output "replug_trial: census exit $($census.ExitCode); identities after the replug the same as before: $same"
Write-Output "replug_trial: files in $Out"
