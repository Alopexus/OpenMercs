# Shared unsigned assembly. Entry points select a mode and own signing policy.
function Assert-Tool([string]$Name) {
    if ($LASTEXITCODE) { throw "$Name failed ($LASTEXITCODE)" }
}

function Assert-ApkManifest([string]$apk) {
    $badging=& "$tools/aapt2.exe" dump badging $apk
    Assert-Tool badging
    if (!($badging -cmatch [regex]::Escape("package: name='$appId' versionCode='$VersionCode' versionName='$VersionName'")) -or
        !($badging -cmatch [regex]::Escape("application: label='$appLabel'")) -or
        !($badging -cmatch [regex]::Escape("launchable-activity: name='$javaPackage.Launcher'"))) {throw 'Android application identity mismatch'}
    if (!($badging -cmatch "^application: .*icon='res/mipmap/openmercs\.png'")) {throw 'Missing Android launcher icon'}
    if ($appId -cne $javaPackage) {
        $tree=& "$tools/aapt2.exe" dump xmltree $apk --file AndroidManifest.xml
        Assert-Tool xmltree
        foreach ($activity in $activities) {
            $qualified=[regex]::Escape($javaPackage+'.'+$activity)
            if (!($tree -cmatch (':name\(0x01010003\)="'+$qualified+'"'))) {throw 'Android activity mismatch'}
        }
    }
    if (!($badging -match "native-code: 'arm64-v8a'") -or ($badging -match 'application-debuggable')) {throw 'Manifest mismatch'}
}

function New-ApkInputs([ValidateSet('Review','RemadeReview','Stable')][string]$Mode) {
    $xml=(Get-Content "$source/ReviewManifest.xml" -Raw).Replace('@CODE@',"$VersionCode").Replace('@VERSION@',$VersionName)
    # Android application identity is independent of Java and JNI names.
    $javaPackage='com.openmercs.review.gl1'
    $appId=$javaPackage
    $appLabel='OpenMercs Review'
    $activities='Launcher','Game','InstallResult'
    $channel='local'
    if ($Mode -eq 'Stable') {
        $appId='com.openmercs.game'
        $appLabel='OpenMercs'
        $channel='stable'
    } elseif ($Mode -eq 'RemadeReview') {
        $appId='com.openmercs.review.remade'
        $appLabel='OpenMercs Remade Review'
    }
    if ($appId -cne $javaPackage) {
        $xml=$xml.Replace('package="com.openmercs.review.gl1"', ('package="'+$appId+'"'))
        $xml=$xml.Replace('android:label="OpenMercs Review"', ('android:label="'+$appLabel+'"'))
        foreach ($activity in $activities) {
            $xml=$xml.Replace(('android:name=".'+$activity+'"'), ('android:name="'+$javaPackage+'.'+$activity+'"'))
        }
    }
    return @{xml=$xml;appLabel=$appLabel;appId=$appId;javaPackage=$javaPackage;activities=$activities;channel=$channel}
}

# Dot-source inside each entry point so no identity option is exposed by the review command.
function New-UnsignedApk([ValidateSet('Review','RemadeReview','Stable')][string]$Mode,
                         [int]$VersionCode,[string]$VersionName,[string]$OutputDir,
                         [switch]$PackagingSmokeOnly) {
    if ($Mode -eq 'Stable' -and $PackagingSmokeOnly) { throw 'Stable packaging requires all checks' }
    if ($env:MERCS_BUILD_ID -cnotmatch '^[a-f0-9]{10}$' -or
        $env:OPENMERCS_UPDATE_KEYS -cnotmatch '^[a-f0-9]{64}(,[a-f0-9]{64})*$' -or
        (Test-Path -LiteralPath $OutputDir)) { throw 'Invalid build identity or reused output' }
    $tools="$env:ANDROID_HOME/build-tools/36.0.0"
    $jar="$env:ANDROID_HOME/platforms/android-36/android.jar"
    $release="$env:CARGO_TARGET_DIR/aarch64-linux-android/release"
    $llvm="$env:ANDROID_NDK_HOME/toolchains/llvm/prebuilt/windows-x86_64"
    $source=(Resolve-Path "$PSScriptRoot/../../crates/mercs-client-android").Path
    $dir=(New-Item -ItemType Directory -Path $OutputDir).FullName
    $classes=(New-Item -ItemType Directory -Path "$dir/classes").FullName
    $inputs=New-ApkInputs $Mode
    $xml=$inputs.xml
    $appLabel=$inputs.appLabel
    $appId=$inputs.appId
    $javaPackage=$inputs.javaPackage
    $activities=$inputs.activities
    $channel=$inputs.channel
    Set-Content "$dir/AndroidManifest.xml" $xml -Encoding Ascii
    Set-Content "$dir/Config.java" "package com.openmercs.review.gl1;
    final class Config {
        static final int CODE = $VersionCode;
        static final String BUILD = ""$env:MERCS_BUILD_ID"";
        static final String VERSION = ""$VersionName"";
        static final String CHANNEL = ""$channel"";
        static final String LABEL = ""$appLabel"";
        static final String APPLICATION_ID = ""$appId"";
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
    # Keep the launcher self-contained. These are the same project-owned
    # resources used by the desktop launcher, including the font notices.
    $art=New-Item -ItemType Directory -Path "$dir/launcher-assets"
    foreach($name in 'Menu_Background.png','OpenMercs_Wordmark_1200.png'){
        Copy-Item -LiteralPath "$source/../../assets/$name" -Destination $art.FullName
    }
    foreach($name in 'Barlow-Regular.ttf','BarlowCondensed-Bold.ttf','BarlowCondensed-SemiBold.ttf',
                     'IBMPlexMono-Regular.ttf','OFL-barlow.txt','OFL-barlowcondensed.txt','OFL-ibmplexmono.txt'){
        Copy-Item -LiteralPath "$source/../mercs-client/fonts/$name" -Destination $art.FullName
    }
    # Reuse the desktop silhouette byte for byte for both launcher icon shapes.
    $icons=New-Item -ItemType Directory -Path "$dir/res/mipmap" -Force
    Copy-Item -LiteralPath "$source/../../assets/OpenMercs_Icon_64.png" -Destination "$($icons.FullName)/openmercs.png"
    & "$tools/aapt2.exe" compile --no-crunch --dir "$dir/res" -o "$dir/icons.zip"
    Assert-Tool 'aapt2 icon'
    & "$tools/aapt2.exe" link --manifest "$dir/AndroidManifest.xml" -I $jar -A $art.FullName -o $unsigned "$dir/icons.zip"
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
    & "$tools/zipalign.exe" -c -P 16 4 $aligned
    Assert-Tool alignment
    Assert-ApkManifest $aligned
}
