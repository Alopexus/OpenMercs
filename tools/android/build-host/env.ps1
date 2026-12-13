# The Android toolchain's environment on the Android build PC, for this shell only
# (dot-source it: `. <checkout>\tools\android\build-host\env.ps1`).
# Nothing is set machine-wide. Everything bulky is on D: (C: is short).
$AndroidRoot = 'D:\android'
$env:ANDROID_HOME = "$AndroidRoot\sdk"
$env:ANDROID_SDK_ROOT = $env:ANDROID_HOME
$NdkVersion = '28.2.13676358'
$env:ANDROID_NDK_HOME = "$env:ANDROID_HOME\ndk\$NdkVersion"
$env:ANDROID_NDK_ROOT = $env:ANDROID_NDK_HOME
$BuildTools = "$env:ANDROID_HOME\build-tools\36.0.0"
$Platform = "$env:ANDROID_HOME\platforms\android-36"
# The crate registry and `cargo install`'s binaries on D:; rustup's own
# toolchains stay in %USERPROFILE%\.rustup.
$env:CARGO_HOME = "$AndroidRoot\cargo-home"
$jdk = Get-ChildItem "$AndroidRoot\jdk" -Directory -ErrorAction SilentlyContinue | Select-Object -First 1
if ($jdk) { $env:JAVA_HOME = $jdk.FullName }
$paths = @("$env:CARGO_HOME\bin", "$env:USERPROFILE\.cargo\bin", "$env:ANDROID_HOME\platform-tools",
           $BuildTools, "$env:ANDROID_HOME\cmdline-tools\latest\bin")
if ($env:JAVA_HOME) { $paths = @("$env:JAVA_HOME\bin") + $paths }
$env:PATH = ($paths -join ';') + ';' + $env:PATH
