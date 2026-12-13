#requires -Version 5.1
[CmdletBinding()]
param(
    [string]$FlightScript=(Join-Path $PSScriptRoot 'Fly-Wave3B.ps1'),
    [string]$ManifestOutput=''
)
$ErrorActionPreference='Stop'
$cases=[ordered]@{
    'mission-sig2'='sig2scn1'; 'sig2-ground-off'='sig2scn1'; 'sig2-ground-on'='sig2scn1'
    'lut4-ground-off'='lut4scn1'; 'lut4-ground-on'='lut4scn1'
    'grass'='bet1scn1'; 'night'='bet2scn1'; 'sky'='sig2scn1'; 'vr'='sig2scn1'
}
if ($ManifestOutput) { $null=New-Item -ItemType Directory -Path $ManifestOutput -ErrorAction Stop }
foreach ($case in $cases.Keys) {
    $raw=& $FlightScript -Case $case -DryRun
    $manifest=$raw | ConvertFrom-Json
    $expected=@($cases[$case])
    if ($case -ne 'mission-sig2') { $expected += @('--mech','catapult') }
    if ($manifest.arguments -is [string] -or $manifest.arguments.Count -ne $expected.Count) {
        throw "${case}: arguments must remain an array of $($expected.Count) entries"
    }
    for ($index=0; $index -lt $expected.Count; $index++) {
        if ($manifest.arguments[$index] -cne $expected[$index]) { throw "${case}: incorrect argv entry $index" }
    }
    if (($manifest.arguments -join ' ') -cne ($expected -join ' ')) { throw "${case}: incorrect process command line" }
    if ($case -eq 'vr') {
        if ($manifest.environment.MERCS_VR -ne 'on') { throw 'VR case did not request OpenXR' }
        if (!$manifest.environment.MERCS_OPENXR_LOADER -or !(Test-Path -LiteralPath $manifest.environment.MERCS_OPENXR_LOADER -PathType Leaf)) { throw 'VR case did not resolve an OpenXR loader' }
        if (!$manifest.environment.XR_RUNTIME_JSON -or !(Test-Path -LiteralPath $manifest.environment.XR_RUNTIME_JSON -PathType Leaf) -or [IO.Path]::GetFileName($manifest.environment.XR_RUNTIME_JSON) -ne 'steamxr_win64.json') { throw 'VR case did not select the requested SteamVR runtime' }
        if ($manifest.environment.PSObject.Properties.Name -contains 'MERCS_VR_SECONDS') { throw 'Owner VR flight must not inherit the stand-in test timer' }
    } elseif ($manifest.environment.MERCS_VR -ne 'off') { throw "${case}: desktop case unexpectedly enabled VR" }
    if ($ManifestOutput) { [IO.File]::WriteAllText((Join-Path $ManifestOutput ($case+'.json')),($manifest | ConvertTo-Json -Depth 8)) }
    Write-Output "PASS argv: $case"
}
