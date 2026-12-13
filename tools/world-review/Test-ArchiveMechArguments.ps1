#requires -Version 5.1
# The launcher's -Mech archive (any archive configuration by -MechConfig,
# fla00std the Flashman with its flamer) against its dry run's argv, with the
# remade four's and the NARC Stalker's --mech unchanged beside it.
#   powershell -NoProfile -NonInteractive -File <absolute path of this script>
[CmdletBinding()]
param(
    [string]$Launcher='',
    [string]$Client=(Join-Path $env:SystemRoot 'System32\cmd.exe'),
    # The archive the launcher checks for (its MW2.PRJ).
    [Parameter(Mandatory=$true)][string]$Archive
)
$ErrorActionPreference='Stop'
# Beside this script unless named (PowerShell 5.1 leaves $PSScriptRoot empty in a param default here).
$here=Split-Path -Parent $MyInvocation.MyCommand.Path
if (!$Launcher) { $Launcher=Join-Path $here 'Launch-WorldReview.ps1' }
$mechRoot=Join-Path (Split-Path -Parent (Split-Path -Parent $here)) 'assets\remake'
function Get-Arguments([hashtable]$Extra) {
    $launch=@{ Client=$Client; Archive=$Archive; MechRoot=$mechRoot; Scene='bet1scn1'; Mode='Flight'; Assets='original'; Dressing='off'; Renderer='gpu'; Vr='off'; Output=(Join-Path $env:TEMP 'archive-mech-dry'); DryRun=$true }
    foreach ($key in $Extra.Keys) { $launch[$key]=$Extra[$key] }
    $text=(& $Launcher @launch | Out-String)
    $manifest=$text.Substring($text.IndexOf('{')) | ConvertFrom-Json
    @($manifest.arguments) -join ' '
}
$cases=[ordered]@{
    'archive fla00std'=@(@{ Mech='archive'; MechConfig='fla00std' }, 'bet1scn1 --mech fla00std')
    'archive fla50std'=@(@{ Mech='archive'; MechConfig='fla50std' }, 'bet1scn1 --mech fla50std')
    'narc'=@(@{ Mech='narc' }, 'bet1scn1 --mech stk01std')
    'timbrwlf tbr01std'=@(@{ Mech='timbrwlf'; MechConfig='tbr01std' }, 'bet1scn1 --mech tbr01std')
    'commando'=@(@{ Mech='commando' }, 'bet1scn1 --mech commando')
    'authored'=@(@{ Mech='authored' }, 'bet1scn1')
}
foreach ($case in $cases.Keys) {
    $got=Get-Arguments $cases[$case][0]
    if ($got -cne $cases[$case][1]) { throw "${case}: argv '$got', expected '$($cases[$case][1])'" }
    Write-Output "PASS argv: $case ($got)"
}
# -Mech archive names no configuration of its own: without -MechConfig it is refused.
$refused=$false
try { [void](Get-Arguments @{ Mech='archive' }) } catch { $refused=$_.Exception.Message -like '*-Mech archive needs -MechConfig*' }
if (!$refused) { throw 'archive without -MechConfig: not refused' }
Write-Output 'PASS refused: archive without -MechConfig'
