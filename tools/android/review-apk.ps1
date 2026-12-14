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
function Assert-Tool([string]$Name) {
    if ($LASTEXITCODE) { throw "$Name failed ($LASTEXITCODE)" }
}
$codes=@{'1.0.0-rc.0'=1000000; '1.0.0-rc.1'=1000001; '1.0.0'=1000002}
if ($VersionName -cnotmatch '^1\.0\.0(-rc\.[01])?$' -or
    $VersionCode -ne $codes[$VersionName] -or
    $env:MERCS_BUILD_ID -cnotmatch '^[a-f0-9]{10}$' -or
    $env:OPENMERCS_UPDATE_KEYS -cnotmatch '^[a-f0-9]{64}(,[a-f0-9]{64})*$' -or
    !$env:MERCS_REVIEW_KEYSTORE -or !$env:MERCS_REVIEW_PASSWORD -or
    (Test-Path -LiteralPath $OutputDir)) { throw 'Invalid review inputs or reused directory' }
$tools="$env:ANDROID_HOME/build-tools/36.0.0"
$jar="$env:ANDROID_HOME/platforms/android-36/android.jar"
$release="$env:CARGO_TARGET_DIR/aarch64-linux-android/release"
$llvm="$env:ANDROID_NDK_HOME/toolchains/llvm/prebuilt/windows-x86_64"
$source=(Resolve-Path "$PSScriptRoot/../../crates/mercs-client-android").Path
$dir=(New-Item -ItemType Directory -Path $OutputDir).FullName
$classes=(New-Item -ItemType Directory -Path "$dir/classes").FullName
$xml=(Get-Content "$source/ReviewManifest.xml" -Raw).Replace('@CODE@',"$VersionCode").Replace('@VERSION@',$VersionName)
# Android application identity is independent of Java and JNI names.
$javaPackage='com.openmercs.review.gl1'
$appId=$javaPackage
$appLabel='OpenMercs Review'
$activities='Launcher','Game','InstallResult'
if ($RemadeReview) {
    $appId='com.openmercs.review.remade'
    $appLabel='OpenMercs Remade Review'
    $xml=$xml.Replace('package="com.openmercs.review.gl1"', ('package="'+$appId+'"'))
    $xml=$xml.Replace('android:label="OpenMercs Review"', ('android:label="'+$appLabel+'"'))
    foreach ($activity in $activities) {
        $xml=$xml.Replace(('android:name=".'+$activity+'"'), ('android:name="'+$javaPackage+'.'+$activity+'"'))
    }
}
Set-Content "$dir/AndroidManifest.xml" $xml -Encoding Ascii
Set-Content "$dir/Config.java" "package com.openmercs.review.gl1;
final class Config {
    static final int CODE = $VersionCode;
    static final String BUILD = ""$env:MERCS_BUILD_ID"";
    static final String VERSION = ""$VersionName"";
    static final String KEYS = ""$env:OPENMERCS_UPDATE_KEYS"";
}" -Encoding Ascii
$files=(Get-ChildItem "$source/java/*.java").FullName
& "$env:JAVA_HOME/bin/javac.exe" -encoding UTF-8 --release 8 -classpath $jar -d $classes "$dir/Config.java" @files
Assert-Tool javac
$bytecode=(Get-ChildItem $classes -Recurse -Filter '*.class').FullName
& "$tools/d8.bat" --release --min-api 26 --lib $jar --output $dir @bytecode
Assert-Tool d8
$unsigned="$dir/unsigned.apk"
$aligned="$dir/aligned.apk"
$apk="$dir/OpenMercs.apk"
# Keep the review launcher self-contained. These are the same project-owned
# resources used by the desktop launcher, including the font notices.
$art=New-Item -ItemType Directory -Path "$dir/launcher-assets"
foreach($name in 'Menu_Background.png','OpenMercs_Wordmark_1200.png'){
    Copy-Item -LiteralPath "$source/../../assets/$name" -Destination $art.FullName
}
foreach($name in 'Barlow-Regular.ttf','BarlowCondensed-Bold.ttf','BarlowCondensed-SemiBold.ttf',
                 'IBMPlexMono-Regular.ttf','OFL-barlow.txt','OFL-barlowcondensed.txt','OFL-ibmplexmono.txt'){
    Copy-Item -LiteralPath "$source/../mercs-client/fonts/$name" -Destination $art.FullName
}
& "$tools/aapt2.exe" link --manifest "$dir/AndroidManifest.xml" -I $jar -A $art.FullName -o $unsigned
Assert-Tool aapt2
$helper=@(Get-ChildItem "$release/build/mercs-client-android-*/out/mercs-smacker" -File)
if ($helper.Count -ne 1) { throw 'Need exactly one Smacker helper in isolated target' }
Copy-Item -LiteralPath $helper[0].FullName -Destination "$dir/libmercs_smacker.so"
$libs=@("$release/libmain.so","$llvm/sysroot/usr/lib/aarch64-linux-android/libc++_shared.so","$dir/libmercs_smacker.so")
foreach ($lib in $libs) {
    $headers=& "$llvm/bin/llvm-readelf.exe" -W -h -l $lib
    Assert-Tool readelf
    $segments=@($headers | Where-Object { $_ -match '^\s*LOAD\s' })
    if (!($headers -match 'Machine:\s+AArch64') -or !$segments.Count) { throw "Invalid arm64 $lib" }
    foreach ($segment in $segments) {
        if ([int](($segment.Trim() -split '\s+')[-1]) -lt 16384) { throw "ELF alignment $lib" }
    }
}
if (!$PackagingSmokeOnly) {
    $symbols=& "$llvm/bin/llvm-nm.exe" -D $libs[0]
    Assert-Tool nm
    if (!($symbols -match 'Java_com_openmercs_review_gl1_Launcher_validate$') -or
        !($symbols -match 'Java_com_openmercs_review_gl1_Trust_verifyNative$') -or
        !($symbols -match 'mercs_activity_on_create$')) { throw 'Missing release entry points' }
} else { Write-Warning 'Smoke only, native entry validation skipped. Do not install.' }
python -I "$PSScriptRoot/add_lib.py" $unsigned arm64-v8a @libs
Assert-Tool libraries
& "$env:JAVA_HOME/bin/jar.exe" uf $unsigned -C $dir classes.dex
Assert-Tool dex
& "$tools/zipalign.exe" -P 16 4 $unsigned $aligned
Assert-Tool zipalign
# Mandatory for every APK, including packaging smoke. Verify the exact bytes to be signed.
python -I "$PSScriptRoot/check_libc.py" $aligned --source $libs[0] --readelf "$llvm/bin/llvm-readelf.exe"
Assert-Tool 'Android libc linkage'
& "$tools/apksigner.bat" sign --ks $env:MERCS_REVIEW_KEYSTORE --ks-pass env:MERCS_REVIEW_PASSWORD --key-pass env:MERCS_REVIEW_PASSWORD --out $apk $aligned
Assert-Tool signing
& "$tools/apksigner.bat" verify --verbose --print-certs $apk
Assert-Tool verification
& "$tools/zipalign.exe" -c -P 16 4 $apk
Assert-Tool alignment
$badging=& "$tools/aapt2.exe" dump badging $apk
Assert-Tool badging
if (!($badging -cmatch [regex]::Escape("package: name='$appId' versionCode='$VersionCode' versionName='$VersionName'")) -or
    !($badging -cmatch [regex]::Escape("application: label='$appLabel'")) -or
    !($badging -cmatch [regex]::Escape("launchable-activity: name='$javaPackage.Launcher'"))) {throw 'Review application identity mismatch'}
if ($RemadeReview) {
    $tree=& "$tools/aapt2.exe" dump xmltree $apk --file AndroidManifest.xml
    Assert-Tool xmltree
    foreach ($activity in $activities) {
        $qualified=[regex]::Escape($javaPackage+'.'+$activity)
        if (!($tree -cmatch (':name\(0x01010003\)="'+$qualified+'"'))) {throw 'Review activity mismatch'}
    }
}
if (!($badging -match "native-code: 'arm64-v8a'") -or ($badging -match 'application-debuggable')) {throw 'Manifest mismatch'}
$badging
(Get-FileHash $apk).Hash.ToLowerInvariant()
