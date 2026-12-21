# Offline Windows packaging of a separately built, locked arm64 release.
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$OutputDir,
    [Parameter(Mandatory)][int]$VersionCode,
    [Parameter(Mandatory)][string]$VersionName,
    [switch]$PackagingSmokeOnly,
    [switch]$RemadeReview
)
$ErrorActionPreference='Stop'
. "$PSScriptRoot/apk-common.ps1"
$codes=@{'1.0.0-rc.0'=1000000; '1.0.0-rc.1'=1000001; '1.0.0'=1000002; '1.0.1'=1000004}
if ($VersionName -cnotmatch '^1\.0\.(0(-rc\.[01])?|1)$' -or
    $VersionCode -ne $codes[$VersionName] -or
    $env:OPENMERCS_ANDROID_KEYSTORE -or $env:OPENMERCS_ANDROID_STORE_PASSWORD -or $env:OPENMERCS_ANDROID_KEY_PASSWORD -or
    !$env:MERCS_REVIEW_KEYSTORE -or !$env:MERCS_REVIEW_PASSWORD -or
    (Test-Path -LiteralPath $OutputDir)) { throw 'Invalid review inputs or reused directory' }
$mode=if($RemadeReview){'RemadeReview'}else{'Review'}
New-UnsignedApk -Mode $mode -VersionCode $VersionCode -VersionName $VersionName -OutputDir $OutputDir -PackagingSmokeOnly:$PackagingSmokeOnly
$tools="$env:ANDROID_HOME/build-tools/36.0.0"
$aligned=Join-Path $OutputDir 'aligned.apk'
$apk=Join-Path $OutputDir 'OpenMercs.apk'
& "$tools/apksigner.bat" sign --ks $env:MERCS_REVIEW_KEYSTORE --ks-pass env:MERCS_REVIEW_PASSWORD --key-pass env:MERCS_REVIEW_PASSWORD --out $apk $aligned
Assert-Tool signing
& "$tools/apksigner.bat" verify --verbose --print-certs $apk
Assert-Tool verification
& "$tools/zipalign.exe" -c -P 16 4 $apk
Assert-Tool alignment
$source=(Resolve-Path "$PSScriptRoot/../../crates/mercs-client-android").Path
$inputs=New-ApkInputs $mode
$appId=$inputs.appId
$appLabel=$inputs.appLabel
$javaPackage=$inputs.javaPackage
$activities=$inputs.activities
Assert-ApkManifest $apk
(Get-FileHash $apk).Hash.ToLowerInvariant()
