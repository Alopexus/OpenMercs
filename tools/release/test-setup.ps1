# Supply a trusted local test-key mercs-update.exe beside its signed synthetic
# windows-x64 fixture. No real game payload, registry, shell links or launcher.
param([Parameter(Mandatory)][string]$Fixture,[Parameter(Mandatory)][string]$Scratch,[switch]$Distribution,[string]$Python='python')
$ErrorActionPreference='Stop'
if(Test-Path -LiteralPath $Scratch){throw 'Use a new test output directory'}
$scratchDir=[IO.Directory]::CreateDirectory($Scratch).FullName
foreach($name in 'APPDATA','LOCALAPPDATA','MERCS_SAVES','MERCS_ADDONS_ROOT','TEMP','TMP'){
    [Environment]::SetEnvironmentVariable($name,[IO.Directory]::CreateDirectory((Join-Path $scratchDir $name)).FullName)
}
$env:MERCS_JOYSTICKS='off'
$env:MERCS_PAD='off'
foreach($name in 'mercs-update.exe','windows-x64.json','windows-x64.sig'){
    Copy-Item -LiteralPath (Join-Path $Fixture $name) -Destination $scratchDir
}
Get-ChildItem -LiteralPath $Fixture -Filter 'windows-x64-*.pack' -File | Copy-Item -Destination $scratchDir
$fixtureCs=Join-Path $PSScriptRoot 'SetupFixture.cs'
. "$PSScriptRoot/setup-build.ps1" -Out (Join-Path $scratchDir 'Setup.exe') -Verifier (Join-Path $scratchDir 'mercs-update.exe') -FixtureVerifier -TestPolicy -Distribution:$Distribution
# The policy checks' made-up packs would be found one folder down.
Get-ChildItem -LiteralPath $scratchDir -Filter '*-package' -Directory | Remove-Item -Recurse
$test=Join-Path $scratchDir 'SetupFixture.exe'
& $compiler $defines /nologo /target:exe /platform:x64 /optimize+ /codepage:65001 /r:System.Windows.Forms.dll /r:System.Drawing.dll /r:Microsoft.CSharp.dll "/out:$test" @resources $file $fixtureCs /main:Fixture
if($LASTEXITCODE){throw 'Fixture compilation failed'}
& $test
if($LASTEXITCODE){throw 'Setup test failed'}
# The same setup alone in a folder, against a release feed on the loopback.
$aloneDir=[IO.Directory]::CreateDirectory((Join-Path $scratchDir 'alone')).FullName
Copy-Item -LiteralPath $test -Destination $aloneDir
$feed=New-Object Diagnostics.Process
$feed.StartInfo=New-Object Diagnostics.ProcessStartInfo($Python,"-I `"$PSScriptRoot/fixture.py`" --serve `"$scratchDir`"")
$feed.StartInfo.UseShellExecute=$false;$feed.StartInfo.RedirectStandardOutput=$true;$feed.StartInfo.RedirectStandardInput=$true
[void]$feed.Start()
try{
    $env:OPENMERCS_FIXTURE=$feed.StandardOutput.ReadLine()
    & (Join-Path $aloneDir 'SetupFixture.exe') --download
    if($LASTEXITCODE){throw 'Setup download test failed'}
}finally{
    Remove-Item Env:OPENMERCS_FIXTURE
    $feed.StandardInput.Close()
    if(!$feed.WaitForExit(5000)){$feed.Kill()}
}
