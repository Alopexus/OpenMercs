# Install the Android toolchain on the Android build PC, all of it under D:\android
# (the owner's go, 2026-11-26): a portable Temurin JDK 17, the SDK's
# command-line tools, platform-tools, platforms;android-36,
# build-tools;36.0.0, ndk;28.2.13676358, Rust's aarch64-linux-android target
# and cargo-ndk 4. Safe to run again: each step is skipped when its result
# is already there. Run: powershell -NoProfile -ExecutionPolicy Bypass -File <this>
# Not 'Stop': PowerShell 5.1 makes a native tool's redirected stderr line a
# terminating error under it (java -version writes to stderr). Each native
# step is checked by its exit code instead.
$ErrorActionPreference = 'Continue'
$PSDefaultParameterValues = @{ 'Expand-Archive:ErrorAction' = 'Stop'; 'Move-Item:ErrorAction' = 'Stop'; 'New-Item:ErrorAction' = 'Stop' }
$ProgressPreference = 'SilentlyContinue'
. "$PSScriptRoot\env.ps1"

function Step($text) { "[{0}] {1}" -f (Get-Date -Format 'HH:mm:ss'), $text }
function Check($what) { if ($LASTEXITCODE -ne 0) { throw "$what failed with exit $LASTEXITCODE" } }

$dl = "$AndroidRoot\dl"
New-Item -ItemType Directory -Force $AndroidRoot, $dl, "$AndroidRoot\jdk", $env:ANDROID_HOME, $env:CARGO_HOME | Out-Null

# 1. JDK 17 (sdkmanager, apksigner and keytool are Java).
if (-not $env:JAVA_HOME) {
    Step 'JDK 17: downloading Temurin'
    $zip = "$dl\temurin17.zip"
    curl.exe -sSfL -o $zip 'https://api.adoptium.net/v3/binary/latest/17/ga/windows/x64/jdk/hotspot/normal/eclipse?project=jdk'
    Check 'the JDK download'
    "    sha256 " + (Get-FileHash $zip -Algorithm SHA256).Hash
    Expand-Archive $zip -DestinationPath "$AndroidRoot\jdk" -Force
    . "$PSScriptRoot\env.ps1"
}
Step "JDK: $env:JAVA_HOME"
& "$env:JAVA_HOME\bin\java.exe" -version 2>&1 | ForEach-Object { "    $_" }

# 2. The SDK's command-line tools, the newest Windows archive Google's
#    repository lists.
$sdkmanager = "$env:ANDROID_HOME\cmdline-tools\latest\bin\sdkmanager.bat"
if (-not (Test-Path $sdkmanager)) {
    Step 'cmdline-tools: reading the repository'
    $xml = curl.exe -sSfL 'https://dl.google.com/android/repository/repository2-3.xml'
    Check 'the repository read'
    $builds = @([regex]::Matches(($xml -join "`n"), 'commandlinetools-win-(\d+)_latest\.zip') |
        ForEach-Object { [int64]$_.Groups[1].Value } | Sort-Object -Unique)
    if ($builds.Count -eq 0) { throw 'no Windows cmdline-tools archive in the repository' }
    $build = $builds[-1]
    $name = "commandlinetools-win-${build}_latest.zip"
    Step "cmdline-tools: downloading $name"
    curl.exe -sSfL -o "$dl\$name" "https://dl.google.com/android/repository/$name"
    Check 'the cmdline-tools download'
    "    sha256 " + (Get-FileHash "$dl\$name" -Algorithm SHA256).Hash
    $tmp = "$dl\cmdline-tools-unpacked"
    if (Test-Path $tmp) { Remove-Item -Recurse -Force $tmp }
    Expand-Archive "$dl\$name" -DestinationPath $tmp -Force
    New-Item -ItemType Directory -Force "$env:ANDROID_HOME\cmdline-tools" | Out-Null
    Move-Item "$tmp\cmdline-tools" "$env:ANDROID_HOME\cmdline-tools\latest"
    Remove-Item -Recurse -Force $tmp
}
Step 'sdkmanager version'
& $sdkmanager --version 2>&1 | ForEach-Object { "    $_" }

# 3. Licences, then the packages.
Step 'licences'
$yes = (1..40 | ForEach-Object { 'y' }) -join "`n"
$yes | & $sdkmanager --sdk_root=$env:ANDROID_HOME --licenses 2>&1 | Select-Object -Last 3 | ForEach-Object { "    $_" }
# cmdline-tools 23 (2026) made `sdkmanager` a deprecated wrapper over the
# "Android CLI" (`android sdk ...`), which names packages with a slash and
# installed only the first of several given to the wrapper: install them
# one at a time through `android sdk install`.
$android = "$env:ANDROID_HOME\cmdline-tools\latest\bin\android.exe"
$packages = @('platform-tools', 'platforms/android-36', 'build-tools/36.0.0', "ndk/$NdkVersion")
foreach ($package in $packages) {
    Step "package $package"
    & $android "--sdk=$env:ANDROID_HOME" sdk install $package 2>&1 | Where-Object { $_ -notmatch '\[#*\.*\]' } | Select-Object -Last 4 | ForEach-Object { "    $_" }
    Check "android sdk install $package"
}
& $android "--sdk=$env:ANDROID_HOME" sdk list 2>&1 | Select-Object -First 12 | ForEach-Object { "    $_" }

# 4. Rust's target and cargo-ndk.
Step 'rustup target add aarch64-linux-android'
rustup target add aarch64-linux-android 2>&1 | ForEach-Object { "    $_" }
Check 'rustup target add'
if (-not (Test-Path "$env:CARGO_HOME\bin\cargo-ndk.exe")) {
    Step 'cargo install cargo-ndk (major 4)'
    $env:CARGO_TARGET_DIR = "$AndroidRoot\targets\cargo-install"
    cargo install cargo-ndk --version '^4' --locked 2>&1 | Select-Object -Last 3 | ForEach-Object { "    $_" }
    Check 'cargo install cargo-ndk'
    Remove-Item Env:CARGO_TARGET_DIR
}
cargo ndk --version 2>&1 | ForEach-Object { "    $_" }

# 5. A debug keystore for the test APKs.
$ks = "$AndroidRoot\debug.keystore"
if (-not (Test-Path $ks)) {
    Step 'debug keystore'
    & "$env:JAVA_HOME\bin\keytool.exe" -genkeypair -keystore $ks -storepass android -alias androiddebugkey -keypass android -keyalg RSA -keysize 2048 -validity 10000 -dname 'CN=Android Debug,O=Android,C=US' 2>&1 | ForEach-Object { "    $_" }
    Check 'keytool'
}

Step 'done'
rustc --version
Get-PSDrive C, D | ForEach-Object { "{0}: free {1:N1} GB" -f $_.Name, ($_.Free / 1GB) }
