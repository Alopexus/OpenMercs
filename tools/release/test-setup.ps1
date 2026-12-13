# Supply a trusted local test-key mercs-update.exe beside its signed synthetic
# windows-x64 fixture. No real game payload, registry, shell links or launcher.
param([Parameter(Mandatory)][string]$Fixture,[Parameter(Mandatory)][string]$Scratch,[switch]$Distribution)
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
. "$PSScriptRoot/setup-build.ps1" -Out (Join-Path $scratchDir 'Setup.exe') -TestPolicy -Distribution:$Distribution
$test=Join-Path $scratchDir 'SetupFixture.exe'
& $compiler $defines /nologo /target:exe /platform:x64 /optimize+ /codepage:65001 /r:System.Windows.Forms.dll /r:System.Drawing.dll /r:Microsoft.CSharp.dll "/out:$test" @resources $file $fixtureCs /main:Fixture
if($LASTEXITCODE){throw 'Fixture compilation failed'}
& $test
if($LASTEXITCODE){throw 'Setup test failed'}
