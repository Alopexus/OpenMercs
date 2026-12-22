# Ephemeral hosted build only. Never use a device or a production key here.
if ($env:GITHUB_ACTIONS -ne 'true') { throw 'CI runner only' }
$ErrorActionPreference='Stop'
$env:CARGO_TARGET_DIR="$env:RUNNER_TEMP/android-target"
$env:MERCS_REVIEW_KEYSTORE="$env:RUNNER_TEMP/android-test.p12"
$env:MERCS_REVIEW_PASSWORD=[guid]::NewGuid().ToString('N')
$env:Path="$env:JAVA_HOME/bin;$env:Path"
& keytool -genkeypair -alias review -keyalg RSA -keysize 3072 -validity 7 -dname 'CN=Local Review' -keystore $env:MERCS_REVIEW_KEYSTORE -storetype PKCS12 -storepass:env MERCS_REVIEW_PASSWORD
if ($LASTEXITCODE){throw 'test signing key'}
$crate=(Resolve-Path 'crates/mercs-client-android').Path
# Test Android import checks on the host before compiling the native code.
$hostTests = Join-Path $env:RUNNER_TEMP 'android-host-tests'
New-Item -ItemType Directory -Path $hostTests | Out-Null
& "$env:JAVA_HOME/bin/javac.exe" -encoding UTF-8 --release 8 -d $hostTests "$crate/java/Media.java" "$crate/java/Trust.java" "$crate/java/RuntimeData.java" tools/android/ReviewTests.java tools/android/RuntimeDataTests.java
if ($LASTEXITCODE) {throw 'Java host tests did not compile'}
foreach ($suite in 'ReviewTests','RuntimeDataTests') {
    & "$env:JAVA_HOME/bin/java.exe" -cp $hostTests "com.openmercs.review.gl1.$suite"
    if ($LASTEXITCODE) {throw 'Java host test failed'}
}
# Apply the Android patch to the reviewed copy already pinned by this commit.
$vendor=New-Item -ItemType Directory -Path "$crate/vendor"
Copy-Item -Recurse -LiteralPath 'third_party/winit-0.30.13' -Destination "$vendor/winit"
git apply --directory=crates/mercs-client-android/vendor/winit --whitespace=nowarn tools/android/winit-android-pad.patch
if($LASTEXITCODE){throw 'winit patch'}
Push-Location $crate
cargo fetch --locked
if($LASTEXITCODE){throw 'Android dependencies'}
cargo ndk -t arm64-v8a -P 26 --link-libcxx-shared build --release --locked --offline -j 2
if($LASTEXITCODE){throw 'Android build'}
Pop-Location
$release=Get-Content -Raw tools/release/release.json | ConvertFrom-Json
& ./tools/android/review-apk.ps1 -OutputDir "$env:RUNNER_TEMP/package" -VersionCode $release.sequence -VersionName $env:TAG.Substring(1)
if($LASTEXITCODE){throw 'APK packaging'}
$apk=@(Get-ChildItem "$env:RUNNER_TEMP/package" -File -Filter '*.apk' | Where-Object {$_.Name -notmatch 'unsigned|aligned'})
if($apk.Count -ne 1){throw 'expected one signed APK'}
New-Item -ItemType Directory -Path "$env:RUNNER_TEMP/runtime" | Out-Null
Copy-Item -LiteralPath $apk[0].FullName -Destination "$env:RUNNER_TEMP/runtime/OpenMercs.apk"
Copy-Item -LiteralPath $apk[0].FullName -Destination deliver/OpenMercs.apk
