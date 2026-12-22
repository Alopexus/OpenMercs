# Offline unsigned assembly only. Supply public build settings, never a private keystore.
[CmdletBinding()]
param([Parameter(Mandatory)][string]$OutputDir)
$ErrorActionPreference='Stop'
if ($env:OPENMERCS_CHANNEL -cne 'stable' -or $env:OPENMERCS_ANDROID_ID -cne 'com.openmercs.game' -or
    $env:MERCS_REVIEW_KEYSTORE -or $env:MERCS_REVIEW_PASSWORD -or
    $env:OPENMERCS_ANDROID_KEYSTORE -or $env:OPENMERCS_ANDROID_KEY_PASSWORD -or $env:OPENMERCS_ANDROID_STORE_PASSWORD) {
    throw 'Unsigned stable build requires production application ID and no signing credentials'
}
. "$PSScriptRoot/apk-common.ps1"
$release=Get-Content -Raw "$PSScriptRoot/../release/release.json" | ConvertFrom-Json
New-UnsignedApk -Mode Stable -VersionName $release.version -VersionCode $release.sequence -OutputDir $OutputDir
(Get-FileHash -Algorithm SHA256 -LiteralPath (Join-Path $OutputDir 'aligned.apk')).Hash.ToLowerInvariant()
