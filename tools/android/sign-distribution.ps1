# Run under a dedicated signing account, from a reviewed copy of this file.
# No source tree, build scripts, Python, classpath, network or shell wrappers required.
[CmdletBinding()]
param([Parameter(Mandatory)][string]$InputDir,[Parameter(Mandatory)][string]$OutputDir)
$ErrorActionPreference='Stop'
$ErrorView='CategoryView'
if ($env:OPENMERCS_CHANNEL -cne 'stable' -or $env:OPENMERCS_ANDROID_ID -cne 'com.openmercs.game' -or
    $env:MERCS_BUILD_ID -cnotmatch '^[0-9a-f]{10}$' -or
    $env:OPENMERCS_UPDATE_KEYS -cnotmatch '^[a-f0-9]{64}(,[a-f0-9]{64})*$' -or
    $env:OPENMERCS_ANDROID_CERT_SHA256 -notmatch '^[a-f0-9]{64}$' -or
    $env:OPENMERCS_ANDROID_UNSIGNED_SHA256 -notmatch '^[a-f0-9]{64}$' -or
    $env:OPENMERCS_ANDROID_VERSION -cnotmatch '^[0-9]+\.[0-9]+\.[0-9]+$' -or
    $env:OPENMERCS_ANDROID_VERSION_CODE -cnotmatch '^[1-9][0-9]{6}$' -or
    $env:OPENMERCS_ANDROID_ALIAS -cnotmatch '^[A-Za-z0-9][A-Za-z0-9_.-]*$' -or
    !$env:OPENMERCS_ANDROID_STORE_PASSWORD -or !$env:OPENMERCS_ANDROID_KEY_PASSWORD -or
    $env:MERCS_REVIEW_KEYSTORE -or $env:MERCS_REVIEW_PASSWORD -or (Test-Path -LiteralPath $OutputDir)) {
    throw 'Missing or invalid stable signing inputs'
}
foreach ($path in @($env:JAVA_HOME,$env:ANDROID_HOME,$env:OPENMERCS_ANDROID_KEYSTORE,$InputDir,$OutputDir)) {
    if ($path -notmatch '^[A-Za-z]:[\\/]' -or $path -match '["\r\n]') { throw 'Absolute local paths required' }
}
$java=Join-Path $env:JAVA_HOME 'bin/java.exe'
$keytool=Join-Path $env:JAVA_HOME 'bin/keytool.exe'
$tools=Join-Path $env:ANDROID_HOME 'build-tools/36.0.0'
$jar=Join-Path $tools 'lib/apksigner.jar'
$keyStore=$env:OPENMERCS_ANDROID_KEYSTORE
$aliasName=$env:OPENMERCS_ANDROID_ALIAS
$pin=$env:OPENMERCS_ANDROID_CERT_SHA256.ToLowerInvariant()
$apk=Join-Path $InputDir 'aligned.apk'
if ((Get-FileHash -LiteralPath $apk -Algorithm SHA256).Hash -ne $env:OPENMERCS_ANDROID_UNSIGNED_SHA256) {
    throw 'Unsigned APK digest mismatch'
}

function Invoke-AndroidTool([string]$Program,[string[]]$Arguments,[switch]$NeedsStore,[switch]$NeedsKey) {
    $start=New-Object System.Diagnostics.ProcessStartInfo
    $start.FileName=$Program
    $start.WorkingDirectory=$env:SystemRoot
    $start.UseShellExecute=$false
    $start.CreateNoWindow=$true
    $start.RedirectStandardOutput=$true
    $start.RedirectStandardError=$true
    $start.RedirectStandardInput=$true
    $start.EnvironmentVariables.Clear()
    foreach ($name in 'SystemRoot','TEMP','TMP','USERPROFILE') {
        $start.EnvironmentVariables[$name]=[Environment]::GetEnvironmentVariable($name)
    }
    if ($NeedsStore) { $start.EnvironmentVariables['KS_PASSWORD']=$env:OPENMERCS_ANDROID_STORE_PASSWORD }
    if ($NeedsKey) { $start.EnvironmentVariables['KEY_PASSWORD']=$env:OPENMERCS_ANDROID_KEY_PASSWORD }
    $start.Arguments=($Arguments | ForEach-Object {
        if ($_ -match '["\r\n]') { throw 'Invalid tool argument' }
        '"'+$_+'"'
    }) -join ' '
    $process=[Diagnostics.Process]::Start($start)
    try {
        $process.StandardInput.Close()
        $stdout=$process.StandardOutput.ReadToEndAsync()
        $stderr=$process.StandardError.ReadToEndAsync()
        if (!$process.WaitForExit(120000)) { $process.Kill(); throw 'Android tool timed out' }
        if ($process.ExitCode -ne 0) { throw ('Android tool failed: '+[IO.Path]::GetFileName($Program)) }
        return $stdout.Result
    } finally { $process.Dispose() }
}

function Assert-DistributionApk([string]$File) {
    $badging=Invoke-AndroidTool "$tools/aapt2.exe" @('dump','badging',$File)
    foreach ($token in @("package: name='com.openmercs.game' versionCode='$env:OPENMERCS_ANDROID_VERSION_CODE' versionName='$env:OPENMERCS_ANDROID_VERSION'",
        "application: label='OpenMercs'","launchable-activity: name='com.openmercs.review.gl1.Launcher'",
        "minSdkVersion:'26'","targetSdkVersion:'36'")) {
        if (!$badging.Contains($token)) { throw 'Wrong Android distribution identity' }
    }
    if ($badging -cmatch 'application-debuggable' -or $badging -cnotmatch "(?m)^native-code: 'arm64-v8a'\r?$") {
        throw 'Wrong Android ABI or debuggable build'
    }
    $tree=Invoke-AndroidTool "$tools/aapt2.exe" @('dump','xmltree',$File,'--file','AndroidManifest.xml')
    foreach ($name in 'Launcher','Game','InstallResult') {
        if (!$tree.Contains(':name(0x01010003)="com.openmercs.review.gl1.'+$name+'"')) { throw 'Wrong activity' }
    }
    [void](Invoke-AndroidTool "$tools/zipalign.exe" @('-c','-P','16','4',$File))
    $archive=[IO.Compression.ZipFile]::OpenRead($File)
    try {
        $dex=$archive.GetEntry('classes.dex')
        if (!$dex -or $dex.Length -gt 16777216) { throw 'Missing or unexpected Java code' }
        $reader=New-Object IO.BinaryReader($dex.Open())
        try { $text=[Text.Encoding]::ASCII.GetString($reader.ReadBytes([int]$dex.Length)) }
        finally { $reader.Dispose() }
        foreach ($value in @('stable','com.openmercs.game',$env:MERCS_BUILD_ID,$env:OPENMERCS_UPDATE_KEYS)) {
            if (!$text.Contains($value+[char]0)) { throw 'Unexpected Java release configuration' }
        }
    } finally { $archive.Dispose() }
}

Add-Type -AssemblyName System.IO.Compression.FileSystem
$dir=(New-Item -ItemType Directory -Path $OutputDir).FullName
# Hold the checked file read-only until signing finishes. Do not duplicate unsigned
# bytes in the deliverable directory.
$copy=$apk
$lease=[IO.File]::Open($copy,[IO.FileMode]::Open,[IO.FileAccess]::Read,[IO.FileShare]::Read)
try {
    if ((Get-FileHash -LiteralPath $copy -Algorithm SHA256).Hash -ne $env:OPENMERCS_ANDROID_UNSIGNED_SHA256) {
        throw 'Approved APK changed'
    }
    Assert-DistributionApk $copy
    $pem=Invoke-AndroidTool $keytool @('-exportcert','-rfc','-storetype','PKCS12','-keystore',$keyStore,
        '-alias',$aliasName,'-storepass:env','KS_PASSWORD') -NeedsStore
    if ($pem -notmatch '(?s)-----BEGIN CERTIFICATE-----(.+?)-----END CERTIFICATE-----') { throw 'Certificate unavailable' }
    $der=[Convert]::FromBase64String($Matches[1])
    $certHash=[BitConverter]::ToString([Security.Cryptography.SHA256]::Create().ComputeHash($der)).Replace('-','')
    if ($certHash -ne $pin) { throw 'Unapproved signing certificate' }
    $candidate=Join-Path $dir 'candidate.apk'
    [void](Invoke-AndroidTool $java @('-jar',$jar,'sign','--ks-type','PKCS12','--ks',$keyStore,
        '--ks-key-alias',$aliasName,'--ks-pass','env:KS_PASSWORD','--key-pass','env:KEY_PASSWORD',
        '--v4-signing-enabled','false','--out',$candidate,$copy) -NeedsStore -NeedsKey)
    $verified=Invoke-AndroidTool $java @('-jar',$jar,'verify','--verbose','--print-certs',$candidate)
    $certs=[regex]::Matches($verified,'(?m)^Signer #\d+ certificate SHA-256 digest: ([a-fA-F0-9]{64})\r?$')
    if ($certs.Count -ne 1 -or $certs[0].Groups[1].Value -ne $pin -or
        $verified -notmatch 'Verified using v2 scheme[^\r\n]*: true' -or
        $verified -notmatch 'Verified using v3 scheme[^\r\n]*: true') { throw 'Signature verification failed' }
    Assert-DistributionApk $candidate
    $result=Join-Path $dir 'OpenMercs.apk'
    Move-Item -LiteralPath $candidate -Destination $result
    (Get-FileHash -LiteralPath $result -Algorithm SHA256).Hash.ToLowerInvariant()
} finally { $lease.Dispose() }
