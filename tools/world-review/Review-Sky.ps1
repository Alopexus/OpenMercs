#requires -Version 5.1
[CmdletBinding()]
param(
    [Parameter(Mandatory=$true)][string]$Client,
    [Parameter(Mandatory=$true)][string]$Archive,
    [Parameter(Mandatory=$true)][string]$MechRoot,
    [Parameter(Mandatory=$true)][string]$Output,
    [Parameter(Mandatory=$true)][ValidateSet('stage-a','current')][string]$Stage,
    [Parameter(Mandatory=$true)][string]$SourceRevision,
    [ValidateSet('sig2scn1','gra1scn1','mcc2scn1','buz1scn1')][string]$Scene='sig2scn1',
    [ValidateSet('off','1')][string]$Relief='off',
    [ValidateSet('focus','horizon')][string]$View='focus',
    [ValidateSet('linear','srgb')][string]$Light='linear',
    [ValidateSet('linear','nearest')][string]$Filter='linear',
    [ValidateRange(1,900)][int]$TimeoutSeconds=180,
    [switch]$DryRun
)
Set-StrictMode -Version Latest
$ErrorActionPreference='Stop'
$arguments=@((Join-Path $PSScriptRoot 'capture_sky_review.py'),
    '--client',$Client,'--archive',$Archive,'--mech-root',$MechRoot,'--output',$Output,
    '--stage',$Stage,'--source-revision',$SourceRevision,'--scene',$Scene,'--relief',$Relief,
    '--view',$View,'--light',$Light,'--filter',$Filter,'--timeout',[string]$TimeoutSeconds)
if($DryRun) { $arguments += '--dry-run' }
& python @arguments
if($LASTEXITCODE -ne 0) { throw 'Sky captures failed; preserve this folder and use a fresh output on retry.' }
if($DryRun) { return }
$crop=switch($Scene) {
    sig2scn1 { @(740,140,1024,324) }
    gra1scn1 { @(860,420,1160,700) }
    mcc2scn1 { @(850,440,1040,680) }
    buz1scn1 { @(760,150,1160,330) }
}
if($View -eq 'horizon') {
    $crop=switch($Scene) {
        gra1scn1 { @(780,360,1180,700) }
        mcc2scn1 { @(500,500,1050,740) }
        default { @(740,140,1024,324) }
    }
}
& python (Join-Path $PSScriptRoot 'compare_sky_review.py') --pair $Output --crop $crop --output (Join-Path $Output 'review')
if($LASTEXITCODE -ne 0) { throw 'Sky RGB/activation comparison failed; inspect the saved captures.' }
Write-Output "Review: $(Join-Path $Output 'review/index.html')"