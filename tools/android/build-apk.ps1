# Build a NativeActivity APK from a cdylib crate with cargo-ndk, no Gradle:
# cargo ndk -> aapt2 link (the manifest) -> the .so added stored -> zipalign
# (16 KB pages) -> apksigner (the debug keystore). On the Android build PC, after
# build-host\setup-toolchain.ps1.
#
#   powershell -NoProfile -ExecutionPolicy Bypass -File build-apk.ps1 `
#       -Crate <crate dir> -Name <apk name> [-BuildProfile release|dev] [-CargoArgs '...']
#
# The APK lands in D:\android\apk\<Name>\<Name>.apk.
param(
    [Parameter(Mandatory)] [string] $Crate,
    [Parameter(Mandatory)] [string] $Name,
    [string] $Manifest = '',
    [string] $BuildProfile = 'release',
    [string] $CargoArgs = '',
    [string] $TargetDir = '',
    [int] $Jobs = 8,
    # C++ in the library (cpal's Oboe): link the NDK's libc++_shared and
    # ship it beside libmain.so (without it, dlopen fails on
    # `__cxa_pure_virtual`).
    [switch] $LibCxxShared
)
$env:CARGO_BUILD_JOBS = "$Jobs"
$ErrorActionPreference = 'Continue'
$ProgressPreference = 'SilentlyContinue'
. "$PSScriptRoot\build-host\env.ps1"
function Step($text) { "[{0}] {1}" -f (Get-Date -Format 'HH:mm:ss'), $text }
function Check($what) { if ($LASTEXITCODE -ne 0) { Step "FAILED: $what (exit $LASTEXITCODE)"; exit 1 } }

$Crate = (Resolve-Path $Crate).Path
if (-not $Manifest) { $Manifest = "$Crate\AndroidManifest.xml" }
if (-not $TargetDir) { $TargetDir = "$AndroidRoot\targets\$Name" }
$env:CARGO_TARGET_DIR = $TargetDir
$out = "$AndroidRoot\apk\$Name"
New-Item -ItemType Directory -Force $out | Out-Null

# **winit with a pad's axes**: a crate whose manifest patches winit from
# `vendor/winit` gets winit 0.30.13 copied there from the registry and
# `winit-android-pad.patch` applied, whenever the patch differs from the one
# the copy was made with (`vendor/winit/.openmercs-patch` holds its hash).
if (Select-String -Path "$Crate\Cargo.toml" -Pattern 'vendor/winit' -Quiet) {
    $patch = "$PSScriptRoot\winit-android-pad.patch"
    $vendor = "$Crate\vendor\winit"
    $stamp = "$vendor\.openmercs-patch"
    $hash = (Get-FileHash $patch -Algorithm SHA256).Hash
    if (-not (Test-Path $stamp) -or (Get-Content $stamp) -ne $hash) {
        $source = Get-ChildItem "$env:CARGO_HOME\registry\src\*\winit-0.30.13" -Directory -ErrorAction SilentlyContinue |
            Select-Object -First 1
        if (-not $source) { Step "FAILED: winit 0.30.13 is not in $env:CARGO_HOME\registry\src"; exit 1 }
        Step "winit 0.30.13 from $($source.FullName) into $vendor, the pad patch applied"
        # Patched in a folder outside any repository (inside one, git apply
        # reads the patch's paths from the repository's root), then moved.
        $stage = "$AndroidRoot\tmp\winit-pad"
        Remove-Item -Recurse -Force $stage, $vendor -ErrorAction SilentlyContinue
        New-Item -ItemType Directory -Force (Split-Path $stage), (Split-Path $vendor) | Out-Null
        Copy-Item -Recurse $source.FullName $stage
        Push-Location $stage
        & git apply --whitespace=nowarn $patch 2>&1 | ForEach-Object { "    $_" }
        $code = $LASTEXITCODE
        Pop-Location
        if ($code -ne 0) { Step "FAILED: git apply $patch (exit $code)"; exit 1 }
        Move-Item $stage $vendor
        Set-Content -Path $stamp -Value $hash
    }
}

Step "cargo ndk ($BuildProfile) in $Crate, target $TargetDir"
Push-Location $Crate
$cargo = @('ndk', '-t', 'arm64-v8a', '-P', '26')
if ($LibCxxShared) { $cargo += '--link-libcxx-shared' }
$cargo += 'build'
if ($BuildProfile -eq 'release') { $cargo += '--release' }
if ($CargoArgs) { $cargo += $CargoArgs.Split(' ', [StringSplitOptions]::RemoveEmptyEntries) }
& cargo @cargo 2>&1 | ForEach-Object { "$_" }
$code = $LASTEXITCODE
Pop-Location
if ($code -ne 0) { Step "FAILED: cargo ndk build (exit $code)"; exit 1 }

$dir = if ($BuildProfile -eq 'release') { 'release' } else { 'debug' }
$so = "$TargetDir\aarch64-linux-android\$dir\libmain.so"
if (-not (Test-Path $so)) { Step "FAILED: no $so"; exit 1 }
"    libmain.so {0:N1} MB" -f ((Get-Item $so).Length / 1MB)

Step 'aapt2 link'
$unsigned = "$out\$Name-unsigned.apk"
$aligned = "$out\$Name-aligned.apk"
$apk = "$out\$Name.apk"
Remove-Item -Force $unsigned, $aligned, $apk -ErrorAction SilentlyContinue
& "$BuildTools\aapt2.exe" link --manifest $Manifest -I "$Platform\android.jar" --debug-mode -o $unsigned 2>&1 | ForEach-Object { "    $_" }
Check 'aapt2 link'

Step 'add libmain.so (stored)'
$libs = @($so)
if ($LibCxxShared) {
    $libs += "$env:ANDROID_NDK_HOME\toolchains\llvm\prebuilt\windows-x86_64\sysroot\usr\lib\aarch64-linux-android\libc++_shared.so"
}
# **ADR 0026's Smacker helper** (phase C): the client's build script compiles
# it for the target as `mercs-smacker` in its OUT_DIR. Android lets an app run
# a program only from its native library folder, and the installer extracts
# only `lib*.so` there (executable), so it goes in named as a library;
# `android.rs` points MERCS_SMACKER_HELPER at it.
$helper = Get-ChildItem "$TargetDir\aarch64-linux-android\$dir\build\*\out\mercs-smacker" -File -ErrorAction SilentlyContinue |
    Sort-Object LastWriteTime -Descending | Select-Object -First 1
if ($helper) {
    $named = "$out\libmercs_smacker.so"
    Copy-Item -Force $helper.FullName $named
    "    the Smacker helper {0} ({1:N0} KB) as libmercs_smacker.so" -f $helper.FullName, ($helper.Length / 1KB)
    $libs += $named
}
python -I "$PSScriptRoot\add_lib.py" $unsigned arm64-v8a @libs 2>&1 | ForEach-Object { "    $_" }
Check 'add_lib.py'

Step 'zipalign -P 16'
& "$BuildTools\zipalign.exe" -P 16 -f 4 $unsigned $aligned 2>&1 | ForEach-Object { "    $_" }
Check 'zipalign'
# Mandatory for every APK, including packaging smoke. Verify the exact bytes to be signed.
python -I "$PSScriptRoot/check_libc.py" $aligned --source $so --readelf "$env:ANDROID_NDK_HOME/toolchains/llvm/prebuilt/windows-x86_64/bin/llvm-readelf.exe"
Check 'Android libc linkage'

Step 'apksigner sign'
& "$BuildTools\apksigner.bat" sign --ks "$AndroidRoot\debug.keystore" --ks-pass pass:android --key-pass pass:android --out $apk $aligned 2>&1 | ForEach-Object { "    $_" }
Check 'apksigner sign'
& "$BuildTools\apksigner.bat" verify $apk 2>&1 | ForEach-Object { "    $_" }
Check 'apksigner verify'
Remove-Item -Force $unsigned, $aligned -ErrorAction SilentlyContinue
"{0} {1:N1} MB sha256 {2}" -f $apk, ((Get-Item $apk).Length / 1MB), (Get-FileHash $apk -Algorithm SHA256).Hash
Step 'done'
